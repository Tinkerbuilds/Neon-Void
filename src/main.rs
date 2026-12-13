#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]

use macroquad::prelude::*;
use macroquad::audio::{
    load_sound_from_bytes, play_sound, set_sound_volume, PlaySoundParams, Sound,
};
use macroquad::input::{
    is_key_down, is_key_pressed, is_mouse_button_down, is_mouse_button_pressed,
    is_mouse_button_released, mouse_position, touches, KeyCode, MouseButton, TouchPhase,
};

// ============================== KONSTANTA & PALET ==============================

const VW: f32 = 480.0;
const MIN_VH: f32 = 640.0;
const PI: f32 = std::f32::consts::PI;
const TAU: f32 = std::f32::consts::TAU;

const C_BG: Color = Color { r: 0.016, g: 0.008, b: 0.05, a: 1.0 };
const C_CYAN: Color = Color { r: 0.0, g: 0.94, b: 1.0, a: 1.0 };
const C_BLUE: Color = Color { r: 0.18, g: 0.42, b: 1.0, a: 1.0 };
const C_MAGENTA: Color = Color { r: 1.0, g: 0.18, b: 0.58, a: 1.0 };
const C_RED: Color = Color { r: 1.0, g: 0.23, b: 0.36, a: 1.0 };
const C_AMBER: Color = Color { r: 1.0, g: 0.85, b: 0.30, a: 1.0 };
const C_ORANGE: Color = Color { r: 1.0, g: 0.48, b: 0.10, a: 1.0 };
const C_VIOLET: Color = Color { r: 0.70, g: 0.29, b: 1.0, a: 1.0 };
const C_GREEN: Color = Color { r: 0.22, g: 1.0, b: 0.53, a: 1.0 };
const C_WHITE: Color = Color { r: 0.92, g: 0.97, b: 1.0, a: 1.0 };
const C_DIM: Color = Color { r: 0.55, g: 0.65, b: 0.80, a: 1.0 };
const C_PANEL: Color = Color { r: 0.05, g: 0.04, b: 0.12, a: 1.0 };

fn rgba(r: f32, g: f32, b: f32, a: f32) -> Color {
    Color::new(r / 255.0, g / 255.0, b / 255.0, a)
}
fn alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}
fn mixc(a: Color, b: Color, t: f32) -> Color {
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}
fn rotv(v: Vec2, a: f32) -> Vec2 {
    let (s, c) = a.sin_cos();
    vec2(v.x * c - v.y * s, v.x * s + v.y * c)
}
fn norm(v: Vec2) -> Vec2 {
    let l = v.length();
    if l > 0.0001 { v / l } else { vec2(0.0, 1.0) }
}

// ============================== RNG ==============================

#[derive(Clone, Copy)]
struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(if seed == 0 { 0x9E3779B97F4A7C15 } else { seed })
    }
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / 16777216.0
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
    fn pick(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

// ============================== AUDIO PROSEDURAL ==============================

const SR: f32 = 22050.0;

fn wav_bytes(samples: &[f32]) -> Vec<u8> {
    let n = samples.len();
    let data_len = (n * 2) as u32;
    let mut v = Vec::with_capacity(44 + n * 2);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + data_len).to_le_bytes());
    v.extend_from_slice(b"WAVE");
    v.extend_from_slice(b"fmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes()); // PCM
    v.extend_from_slice(&1u16.to_le_bytes()); // mono
    v.extend_from_slice(&(SR as u32).to_le_bytes());
    v.extend_from_slice(&(SR as u32 * 2).to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let x = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        v.extend_from_slice(&x.to_le_bytes());
    }
    v
}

struct Synth {
    buf: Vec<f32>,
    rng: Rng,
    wrap: bool,
}
impl Synth {
    fn new(dur: f32, wrap: bool) -> Synth {
        Synth {
            buf: vec![0.0; ((dur * SR) as usize).max(1)],
            rng: Rng::new(0xBEEF1234),
            wrap,
        }
    }
    // shape: 0 sine, 1 square, 2 saw, 3 noise, 4 lowpass-noise
    fn tone(&mut self, start: f32, dur: f32, f0: f32, f1: f32, vol: f32, shape: u8, decay: f32) {
        if dur <= 0.0 {
            return;
        }
        let n = (dur * SR) as usize;
        let s0 = (start * SR) as usize;
        let len = self.buf.len();
        let mut phase = 0.0f32;
        let mut lp = 0.0f32;
        for i in 0..n {
            let mut idx = s0 + i;
            if self.wrap {
                idx %= len;
            } else if idx >= len {
                break;
            }
            let t = i as f32 / n as f32;
            let f = f0 + (f1 - f0) * t;
            phase += f / SR;
            phase -= phase.floor();
            let s = match shape {
                0 => (phase * TAU).sin(),
                1 => {
                    if phase < 0.5 { 1.0 } else { -1.0 }
                }
                2 => phase * 2.0 - 1.0,
                3 => self.rng.range(-1.0, 1.0),
                _ => {
                    let w = self.rng.range(-1.0, 1.0);
                    lp += (w - lp) * 0.10;
                    lp * 3.0
                }
            };
            let atk = ((i as f32) / (0.004 * SR)).min(1.0);
            let rel = (((n - i) as f32) / (0.015 * SR)).min(1.0);
            let env = atk * rel * (-decay * (i as f32 / SR)).exp();
            self.buf[idx] += s * vol * env;
        }
    }
    fn norm(mut self, peak: f32) -> Vec<f32> {
        let m = self.buf.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        if m > 0.0001 {
            let k = peak / m;
            for x in self.buf.iter_mut() {
                *x *= k;
            }
        }
        self.buf
    }
}

fn s_shoot() -> Vec<f32> {
    let mut s = Synth::new(0.10, false);
    s.tone(0.0, 0.09, 950.0, 320.0, 0.6, 1, 30.0);
    s.tone(0.0, 0.05, 1500.0, 600.0, 0.3, 0, 34.0);
    s.norm(0.9)
}
fn s_hit() -> Vec<f32> {
    let mut s = Synth::new(0.08, false);
    s.tone(0.0, 0.07, 280.0, 90.0, 0.7, 0, 30.0);
    s.tone(0.0, 0.03, 0.0, 0.0, 0.3, 3, 40.0);
    s.norm(0.9)
}
fn s_boom() -> Vec<f32> {
    let mut s = Synth::new(0.5, false);
    s.tone(0.0, 0.45, 0.0, 0.0, 0.9, 4, 7.0);
    s.tone(0.0, 0.4, 170.0, 40.0, 0.8, 0, 6.0);
    s.tone(0.0, 0.08, 0.0, 0.0, 0.5, 3, 30.0);
    s.norm(0.95)
}
fn s_bigboom() -> Vec<f32> {
    let mut s = Synth::new(1.0, false);
    s.tone(0.0, 0.9, 0.0, 0.0, 1.0, 4, 4.0);
    s.tone(0.0, 0.85, 130.0, 26.0, 0.9, 0, 3.5);
    s.tone(0.05, 0.5, 60.0, 22.0, 0.6, 2, 4.0);
    s.norm(1.0)
}
fn s_hurt() -> Vec<f32> {
    let mut s = Synth::new(0.35, false);
    s.tone(0.0, 0.3, 340.0, 65.0, 0.7, 2, 9.0);
    s.tone(0.0, 0.28, 0.0, 0.0, 0.6, 4, 9.0);
    s.norm(0.95)
}
fn s_pickup() -> Vec<f32> {
    let mut s = Synth::new(0.2, false);
    s.tone(0.0, 0.09, 660.0, 660.0, 0.5, 0, 14.0);
    s.tone(0.07, 0.12, 990.0, 990.0, 0.5, 0, 12.0);
    s.norm(0.9)
}
fn s_gem() -> Vec<f32> {
    let mut s = Synth::new(0.12, false);
    s.tone(0.0, 0.06, 1320.0, 1320.0, 0.4, 0, 26.0);
    s.tone(0.045, 0.07, 1760.0, 1760.0, 0.4, 0, 24.0);
    s.norm(0.9)
}
fn s_power() -> Vec<f32> {
    let mut s = Synth::new(0.34, false);
    for (i, f) in [523.0, 659.0, 784.0, 1046.0].iter().enumerate() {
        s.tone(i as f32 * 0.06, 0.11, *f, *f, 0.5, 1, 11.0);
    }
    s.norm(0.9)
}
fn s_shield() -> Vec<f32> {
    let mut s = Synth::new(0.3, false);
    s.tone(0.0, 0.25, 440.0, 880.0, 0.5, 0, 8.0);
    s.tone(0.05, 0.2, 1320.0, 1760.0, 0.2, 0, 10.0);
    s.norm(0.9)
}
fn s_bomb() -> Vec<f32> {
    let mut s = Synth::new(0.85, false);
    s.tone(0.0, 0.8, 0.0, 0.0, 1.0, 4, 5.0);
    s.tone(0.0, 0.7, 480.0, 30.0, 0.8, 0, 4.5);
    s.tone(0.0, 0.5, 46.0, 30.0, 0.7, 0, 3.0);
    s.norm(1.0)
}
fn s_wave() -> Vec<f32> {
    let mut s = Synth::new(0.55, false);
    for (i, f) in [523.0, 659.0, 784.0].iter().enumerate() {
        s.tone(i as f32 * 0.09, 0.16, *f, *f, 0.5, 0, 8.0);
    }
    s.tone(0.27, 0.25, 1046.0, 1046.0, 0.45, 0, 6.0);
    s.norm(0.9)
}
fn s_alarm() -> Vec<f32> {
    let mut s = Synth::new(0.9, false);
    for i in 0..4 {
        let f = if i % 2 == 0 { 440.0 } else { 554.0 };
        s.tone(i as f32 * 0.22, 0.19, f, f, 0.4, 1, 5.0);
    }
    s.norm(0.85)
}
fn s_win() -> Vec<f32> {
    let mut s = Synth::new(1.5, false);
    let mel = [523.0, 659.0, 784.0, 1046.0, 784.0, 1046.0, 1318.0];
    for (i, f) in mel.iter().enumerate() {
        s.tone(i as f32 * 0.13, 0.2, *f, *f, 0.5, 1, 6.0);
    }
    for f in [261.6, 329.6, 392.0] {
        s.tone(0.0, 1.3, f, f, 0.2, 0, 1.2);
    }
    s.norm(0.9)
}
fn s_lose() -> Vec<f32> {
    let mut s = Synth::new(1.3, false);
    let mel = [392.0, 311.0, 262.0, 196.0];
    for (i, f) in mel.iter().enumerate() {
        s.tone(i as f32 * 0.24, 0.3, *f, *f * 0.97, 0.5, 2, 5.0);
    }
    s.tone(0.0, 1.1, 65.0, 40.0, 0.4, 0, 1.5);
    s.norm(0.9)
}
fn s_click() -> Vec<f32> {
    let mut s = Synth::new(0.06, false);
    s.tone(0.0, 0.05, 1150.0, 900.0, 0.5, 1, 40.0);
    s.norm(0.85)
}

fn build_music() -> Vec<f32> {
    let beat = 60.0 / 112.0;
    let mut s = Synth::new(beat * 16.0, true);
    let roots = [55.0f32, 43.65, 65.41, 49.0]; // Am F C G
    let chords = [
        [220.0f32, 261.63, 329.63],
        [174.61, 220.0, 261.63],
        [261.63, 329.63, 392.0],
        [196.0, 246.94, 293.66],
    ];
    for b in 0..16usize {
        let t = b as f32 * beat;
        let bar = b / 4;
        s.tone(t, 0.13, 125.0, 40.0, 0.6, 0, 16.0); // kick
        s.tone(t + beat * 0.5, 0.03, 0.0, 0.0, 0.10, 3, 45.0); // hat
        if b % 4 == 1 || b % 4 == 3 {
            s.tone(t, 0.11, 0.0, 0.0, 0.20, 3, 20.0); // snare
            s.tone(t, 0.07, 190.0, 120.0, 0.10, 0, 22.0);
        }
        let root = roots[bar];
        s.tone(t, beat * 0.42, root, root, 0.22, 2, 6.0);
        s.tone(t + beat * 0.5, beat * 0.40, root * 2.0, root * 2.0, 0.16, 2, 7.0);
        let ch = chords[bar];
        for k in 0..4usize {
            let at = t + k as f32 * beat * 0.25;
            let f = ch[k % 3] * if k == 3 { 2.0 } else { 1.0 };
            s.tone(at, beat * 0.22, f, f, 0.05, 1, 10.0);
            s.tone(at + beat * 0.75, beat * 0.22, f, f, 0.02, 1, 10.0); // echo
        }
        if b % 4 == 0 {
            for f in ch {
                s.tone(t, beat * 3.9, f * 0.5, f * 0.5, 0.035, 0, 0.9); // pad
            }
        }
    }
    s.norm(0.8)
}

struct Sounds {
    shoot: Option<Sound>,
    hit: Option<Sound>,
    boom: Option<Sound>,
    bigboom: Option<Sound>,
    hurt: Option<Sound>,
    pickup: Option<Sound>,
    gem: Option<Sound>,
    power: Option<Sound>,
    shield: Option<Sound>,
    bomb: Option<Sound>,
    wave: Option<Sound>,
    alarm: Option<Sound>,
    win: Option<Sound>,
    lose: Option<Sound>,
    click: Option<Sound>,
    music: Option<Sound>,
}
async fn load_wav(samples: Vec<f32>) -> Option<Sound> {
    let b = wav_bytes(&samples);
    load_sound_from_bytes(&b).await.ok()
}
impl Sounds {
    async fn load() -> Sounds {
        Sounds {
            shoot: load_wav(s_shoot()).await,
            hit: load_wav(s_hit()).await,
            boom: load_wav(s_boom()).await,
            bigboom: load_wav(s_bigboom()).await,
            hurt: load_wav(s_hurt()).await,
            pickup: load_wav(s_pickup()).await,
            gem: load_wav(s_gem()).await,
            power: load_wav(s_power()).await,
            shield: load_wav(s_shield()).await,
            bomb: load_wav(s_bomb()).await,
            wave: load_wav(s_wave()).await,
            alarm: load_wav(s_alarm()).await,
            win: load_wav(s_win()).await,
            lose: load_wav(s_lose()).await,
            click: load_wav(s_click()).await,
            music: load_wav(build_music()).await,
        }
    }
    fn play(&self, s: &Option<Sound>, vol: f32, muted: bool) {
        if muted {
            return;
        }
        if let Some(snd) = s {
            play_sound(snd, PlaySoundParams { looped: false, volume: vol });
        }
    }
    fn music_vol(&self, muted: bool) {
        if let Some(m) = &self.music {
            set_sound_volume(m, if muted { 0.0 } else { 0.40 });
        }
    }
}

// ============================== ENTITAS ==============================

#[derive(Clone, Copy, PartialEq)]
enum Scene { Menu, Playing, Paused, GameOver, Victory }

#[derive(Clone, Copy, PartialEq)]
enum EKind { Drone, Darter, Weaver, Tank, Boss }

#[derive(Clone, Copy, PartialEq)]
enum PKind { Gem, Power, Shield, Bomb, Heart }

#[derive(Clone, Copy)]
struct Bullet { pos: Vec2, vel: Vec2, r: f32, dmg: i32, col: Color, kind: u8 }

#[derive(Clone, Copy)]
struct Enemy {
    kind: EKind,
    pos: Vec2,
    vel: Vec2,
    hp: i32,
    max_hp: i32,
    r: f32,
    t: f32,
    seed: f32,
    base_x: f32,
    amp: f32,
    freq: f32,
    fire_cd: f32,
    fire_cd2: f32,
    spiral: f32,
    spawn_cd: f32,
    flash: f32,
    score: i32,
    entered: bool,
}

#[derive(Clone, Copy)]
struct Particle { pos: Vec2, vel: Vec2, life: f32, max: f32, size: f32, col: Color, drag: f32, grav: f32 }

#[derive(Clone, Copy)]
struct Ring { pos: Vec2, t: f32, max: f32, rmax: f32, col: Color, w: f32 }

struct Popup { pos: Vec2, text: String, life: f32, max: f32, col: Color, size: f32 }

#[derive(Clone, Copy)]
struct Pickup { kind: PKind, pos: Vec2, vel: Vec2, t: f32 }

#[derive(Clone, Copy)]
struct Star { x: f32, y: f32, z: f32, size: f32, tw: f32 }

#[derive(Clone, Copy)]
struct Player {
    pos: Vec2,
    target: Vec2,
    r: f32,
    lives: i32,
    weapon: u8,
    shield: bool,
    bombs: i32,
    inv: f32,
    fire: f32,
    tilt: f32,
    dead: bool,
    end_t: f32,
    trail: f32,
}

#[derive(Clone, Copy)]
struct DragState { id: u64, last: Vec2 }

#[derive(Clone, Copy)]
struct Ptr { id: u64, pos: Vec2, phase: u8 } // 0 mulai, 1 gerak, 2 lepas

#[derive(Clone, Copy)]
struct Diff { lives: i32, hp: f32, fire: f32, bspd: f32, drop: f32 }

fn diff_of(d: u8) -> Diff {
    match d {
        0 => Diff { lives: 4, hp: 0.8, fire: 1.35, bspd: 0.85, drop: 1.3 },
        2 => Diff { lives: 2, hp: 1.25, fire: 0.75, bspd: 1.15, drop: 0.85 },
        _ => Diff { lives: 3, hp: 1.0, fire: 1.0, bspd: 1.0, drop: 1.0 },
    }
}

fn ekind_col(k: EKind) -> Color {
    match k {
        EKind::Drone => C_MAGENTA,
        EKind::Darter => C_ORANGE,
        EKind::Weaver => C_VIOLET,
        EKind::Tank => C_RED,
        EKind::Boss => mixc(C_MAGENTA, C_RED, 0.5),
    }
}

fn wave_pal(w: usize) -> (Color, Color) {
    let i = w.saturating_sub(1) % 10;
    let p = [
        (rgba(30.0, 10.0, 80.0, 1.0), rgba(0.0, 90.0, 120.0, 1.0)),
        (rgba(60.0, 0.0, 100.0, 1.0), rgba(120.0, 0.0, 70.0, 1.0)),
        (rgba(0.0, 60.0, 110.0, 1.0), rgba(70.0, 0.0, 120.0, 1.0)),
        (rgba(90.0, 10.0, 60.0, 1.0), rgba(20.0, 40.0, 120.0, 1.0)),
        (rgba(120.0, 0.0, 50.0, 1.0), rgba(60.0, 0.0, 110.0, 1.0)),
        (rgba(0.0, 80.0, 90.0, 1.0), rgba(0.0, 40.0, 130.0, 1.0)),
        (rgba(70.0, 20.0, 110.0, 1.0), rgba(110.0, 30.0, 40.0, 1.0)),
        (rgba(20.0, 70.0, 60.0, 1.0), rgba(60.0, 10.0, 110.0, 1.0)),
        (rgba(100.0, 20.0, 70.0, 1.0), rgba(20.0, 60.0, 120.0, 1.0)),
        (rgba(120.0, 10.0, 30.0, 1.0), rgba(40.0, 0.0, 90.0, 1.0)),
    ];
    p[i]
}

const WAVE_SUB: [&str; 10] = [
    "Rasakan ritmenya. Geser dan hindari.",
    "Mereka mulai menyelam lebih cepat.",
    "Penenun muncul - waspadai tembakan terarah.",
    "Lapis baja datang. Fokuskan tembakanmu.",
    "Penjaga Void menghadang. Bertahanlah!",
    "Hujan penyergap! Jangan diam di tempat.",
    "Tiga benteng berjalan. Sabar dan presisi.",
    "Sarang penenun. Senjatamu harus maksimal.",
    "Segala yang mereka punya. Bersiaplah.",
    "Raja Void bangkit. Akhiri ini, pilot.",
];

fn wave_plan(w: usize) -> Vec<(f32, EKind, f32)> {
    let mut q: Vec<(f32, EKind, f32)> = vec![];
    let mut add = |t: f32, k: EKind, x: f32| q.push((t, k, x));
    match w {
        1 => {
            for i in 0..8 {
                let x = [0.2, 0.35, 0.5, 0.65, 0.8, 0.65, 0.5, 0.35][i];
                add(0.6 + i as f32 * 0.55, EKind::Drone, x);
            }
        }
        2 => {
            for i in 0..10 {
                let x = if i % 2 == 0 { 0.15 + i as f32 * 0.03 } else { 0.85 - i as f32 * 0.03 };
                add(0.5 + i as f32 * 0.45, EKind::Drone, x);
            }
            for i in 0..3 {
                add(5.0 + i as f32 * 0.7, EKind::Darter, 0.3 + i as f32 * 0.2);
            }
        }
        3 => {
            for i in 0..6 {
                add(0.5 + i as f32 * 0.5, EKind::Drone, 0.2 + i as f32 * 0.12);
            }
            for i in 0..4 {
                add(2.2 + i as f32 * 1.1, EKind::Weaver, [0.25, 0.75, 0.4, 0.6][i]);
            }
            for i in 0..3 {
                add(6.5 + i as f32 * 0.6, EKind::Darter, 0.25 + i as f32 * 0.25);
            }
        }
        4 => {
            add(1.0, EKind::Tank, 0.3);
            add(3.2, EKind::Tank, 0.7);
            for i in 0..8 {
                add(0.6 + i as f32 * 0.55, EKind::Drone, if i % 2 == 0 { 0.15 } else { 0.85 });
            }
            for i in 0..3 {
                add(4.5 + i as f32 * 1.2, EKind::Weaver, 0.5);
            }
        }
        5 => {
            add(1.2, EKind::Boss, 0.5);
            for i in 0..4 {
                add(7.0 + i as f32 * 3.0, EKind::Drone, if i % 2 == 0 { 0.2 } else { 0.8 });
            }
        }
        6 => {
            for i in 0..10 {
                add(0.5 + i as f32 * 0.5, EKind::Darter, [0.15, 0.85, 0.35, 0.65, 0.5][i % 5]);
            }
            for i in 0..4 {
                add(3.0 + i as f32 * 1.4, EKind::Weaver, [0.3, 0.7, 0.2, 0.8][i]);
            }
            for i in 0..4 {
                add(6.0 + i as f32 * 0.6, EKind::Drone, 0.5);
            }
        }
        7 => {
            for i in 0..3 {
                add(1.0 + i as f32 * 2.5, EKind::Tank, [0.25, 0.5, 0.75][i]);
            }
            for i in 0..10 {
                add(0.5 + i as f32 * 0.5, EKind::Drone, if i % 2 == 0 { 0.12 } else { 0.88 });
            }
            for i in 0..5 {
                add(5.0 + i as f32 * 0.55, EKind::Darter, 0.2 + i as f32 * 0.15);
            }
        }
        8 => {
            for i in 0..8 {
                add(0.6 + i as f32 * 0.9, EKind::Weaver, [0.2, 0.8, 0.35, 0.65, 0.5, 0.3, 0.7, 0.5][i]);
            }
            add(2.5, EKind::Tank, 0.5);
            add(6.0, EKind::Tank, 0.5);
            for i in 0..4 {
                add(8.0 + i as f32 * 0.5, EKind::Darter, 0.25 + i as f32 * 0.17);
            }
        }
        9 => {
            for i in 0..12 {
                add(0.4 + i as f32 * 0.45, EKind::Drone, [0.15, 0.85, 0.3, 0.7, 0.45, 0.55][i % 6]);
            }
            for i in 0..6 {
                add(2.0 + i as f32 * 1.0, EKind::Weaver, [0.25, 0.75, 0.5, 0.35, 0.65, 0.5][i]);
            }
            for i in 0..4 {
                add(3.0 + i as f32 * 2.2, EKind::Tank, [0.2, 0.8, 0.4, 0.6][i]);
            }
            for i in 0..6 {
                add(8.0 + i as f32 * 0.5, EKind::Darter, 0.15 + i as f32 * 0.14);
            }
        }
        _ => {
            add(1.2, EKind::Boss, 0.5);
        }
    }
    q
}

// ============================== SAVE ==============================

fn load_save() -> (i32, bool, u8) {
    let s = std::fs::read_to_string("neonvoid.sav").unwrap_or_default();
    let mut it = s.split(',');
    let best = it.next().and_then(|x| x.trim().parse::<i32>().ok()).unwrap_or(0);
    let muted = it.next().and_then(|x| x.trim().parse::<u8>().ok()).unwrap_or(0) != 0;
    let diff = it.next().and_then(|x| x.trim().parse::<u8>().ok()).unwrap_or(1).min(2);
    (best, muted, diff)
}

// ============================== GAME ==============================

struct Game {
    rng: Rng,
    snd: Sounds,
    t: f32,
    vh: f32,
    scene: Scene,
    diff_id: u8,
    diff: Diff,
    player: Player,
    bullets: Vec<Bullet>,
    ebullets: Vec<Bullet>,
    enemies: Vec<Enemy>,
    parts: Vec<Particle>,
    rings: Vec<Ring>,
    pops: Vec<Popup>,
    pickups: Vec<Pickup>,
    stars: Vec<Star>,
    neb_a: Color,
    neb_b: Color,
    wave: usize,
    wave_t: f32,
    spawn_q: Vec<(f32, EKind, f32)>,
    wave_banner: f32,
    between: f32,
    end_t: f32,
    score: i32,
    best: i32,
    new_best: bool,
    kills: i32,
    shots: i32,
    hits: i32,
    combo: i32,
    combo_heat: f32,
    mult: i32,
    trauma: f32,
    flash: f32,
    slowmo: f32,
    bomb_t: f32,
    bomb_pos: Vec2,
    muted: bool,
    drag: Option<DragState>,
    end_delay: f32,
    conf_t: f32,
    victory_bonus: i32,
}

impl Game {
    fn new(snd: Sounds) -> Game {
        let (best, muted, diff_id) = load_save();
        let mut rng = Rng::new((get_time() * 1000.0) as u64 ^ 0x9E3779B97F4A7C15);
        let mut stars = vec![];
        for _ in 0..90 {
            let z = [0.35f32, 0.6, 1.0][rng.pick(3)];
            stars.push(Star {
                x: rng.range(0.0, VW),
                y: rng.range(0.0, 1000.0),
                z,
                size: 0.8 + z * 1.6,
                tw: rng.range(1.0, 4.0),
            });
        }
        let (na, nb) = wave_pal(1);
        Game {
            rng, snd,
            t: 0.0, vh: 800.0,
            scene: Scene::Menu,
            diff_id, diff: diff_of(diff_id),
            player: Player {
                pos: vec2(VW * 0.5, 640.0), target: vec2(VW * 0.5, 640.0),
                r: 10.0, lives: 3, weapon: 1, shield: false, bombs: 1,
                inv: 0.0, fire: 0.0, tilt: 0.0, dead: false, end_t: 0.0, trail: 0.0,
            },
            bullets: vec![], ebullets: vec![], enemies: vec![],
            parts: vec![], rings: vec![], pops: vec![], pickups: vec![],
            stars, neb_a: na, neb_b: nb,
            wave: 1, wave_t: 0.0, spawn_q: vec![], wave_banner: 0.0, between: 0.0, end_t: 0.0,
            score: 0, best, new_best: false,
            kills: 0, shots: 0, hits: 0,
            combo: 0, combo_heat: 0.0, mult: 1,
            trauma: 0.0, flash: 0.0, slowmo: 0.0,
            bomb_t: 0.0, bomb_pos: vec2(0.0, 0.0),
            muted, drag: None, end_delay: 0.0, conf_t: 0.0, victory_bonus: 0,
        }
    }

    fn save(&self) {
        let _ = std::fs::write("neonvoid.sav", format!("{},{},{}", self.best, self.muted as u8, self.diff_id));
    }

    fn start_run(&mut self) {
        self.scene = Scene::Playing;
        let start = vec2(VW * 0.5, self.vh - 120.0);
        self.player = Player {
            pos: start, target: start, r: 10.0,
            lives: self.diff.lives, weapon: 1, shield: false, bombs: 1,
            inv: 1.2, fire: 0.3, tilt: 0.0, dead: false, end_t: 0.0, trail: 0.0,
        };
        self.bullets.clear();
        self.ebullets.clear();
        self.enemies.clear();
        self.pickups.clear();
        self.pops.clear();
        self.rings.clear();
        self.parts.clear();
        self.score = 0; self.kills = 0; self.shots = 0; self.hits = 0;
        self.combo = 0; self.mult = 1; self.combo_heat = 0.0;
        self.trauma = 0.0; self.flash = 0.0; self.slowmo = 0.0; self.bomb_t = 0.0;
        self.new_best = false; self.end_delay = 0.0; self.end_t = 0.0;
        self.drag = None; self.between = 0.0; self.victory_bonus = 0;
        self.start_wave(1);
        self.snd.play(&self.snd.click, 0.25, self.muted);
    }

    fn start_wave(&mut self, w: usize) {
        self.wave = w;
        self.wave_t = 0.0;
        self.between = 0.0;
        self.end_t = 0.0;
        self.spawn_q = wave_plan(w);
        self.wave_banner = 2.3;
        if w == 5 || w == 10 {
            self.snd.play(&self.snd.alarm, 0.3, self.muted);
        }
    }

    fn to_menu(&mut self) {
        self.scene = Scene::Menu;
        self.drag = None;
        self.bullets.clear();
        self.ebullets.clear();
        self.enemies.clear();
        self.pickups.clear();
        self.pops.clear();
        self.rings.clear();
        self.trauma = 0.0;
        self.flash = 0.0;
    }

    fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        self.snd.music_vol(self.muted);
        self.save();
        if !self.muted {
            self.snd.play(&self.snd.click, 0.2, false);
        }
    }

    fn finish_gameover(&mut self) {
        self.scene = Scene::GameOver;
        self.end_delay = 0.0;
        self.drag = None;
        self.save();
        self.snd.play(&self.snd.lose, 0.4, self.muted);
    }

    fn finish_victory(&mut self) {
        self.victory_bonus = self.player.lives * 1000 + self.player.bombs * 500;
        self.score += self.victory_bonus;
        if self.score > self.best {
            self.best = self.score;
            self.new_best = true;
        }
        self.scene = Scene::Victory;
        self.end_delay = 0.0;
        self.drag = None;
        self.save();
        self.snd.play(&self.snd.win, 0.4, self.muted);
        self.burst(vec2(VW * 0.5, self.vh * 0.3), C_GREEN, 40, 300.0);
    }

    // ---------- efek ----------

    fn spark(&mut self, pos: Vec2, col: Color, n: usize) {
        for _ in 0..n {
            if self.parts.len() >= 600 { break; }
            let a = self.rng.range(0.0, TAU);
            let sp = self.rng.range(40.0, 160.0);
            self.parts.push(Particle {
                pos, vel: vec2(a.cos(), a.sin()) * sp,
                life: 0.25, max: 0.25, size: self.rng.range(1.5, 3.0),
                col, drag: 3.0, grav: 0.0,
            });
        }
    }

    fn burst(&mut self, pos: Vec2, col: Color, n: usize, speed: f32) {
        for _ in 0..n {
            if self.parts.len() >= 600 { break; }
            let a = self.rng.range(0.0, TAU);
            let sp = self.rng.range(speed * 0.25, speed);
            let life = self.rng.range(0.35, 0.8);
            self.parts.push(Particle {
                pos, vel: vec2(a.cos(), a.sin()) * sp,
                life, max: life, size: self.rng.range(2.0, 5.0),
                col, drag: 2.2, grav: 30.0,
            });
        }
    }

    fn ring(&mut self, pos: Vec2, col: Color, rmax: f32) {
        if self.rings.len() < 24 {
            self.rings.push(Ring { pos, t: 0.0, max: 0.45, rmax, col, w: 3.0 });
        }
    }

    fn popup(&mut self, pos: Vec2, text: String, col: Color, size: f32) {
        if self.pops.len() < 30 {
            self.pops.push(Popup { pos, text, life: 0.9, max: 0.9, col, size });
        }
    }

    fn aim(&self, from: Vec2, to: Vec2) -> Vec2 {
        norm(to - from)
    }

    fn ebullet(&mut self, pos: Vec2, vel: Vec2, r: f32) {
        if self.ebullets.len() >= 240 { return; }
        self.ebullets.push(Bullet { pos, vel, r, dmg: 1, col: C_RED, kind: 1 });
    }

    fn pb(&mut self, pos: Vec2, ang: f32) {
        let v = rotv(vec2(0.0, -1.0), ang) * 640.0;
        self.bullets.push(Bullet { pos, vel: v, r: 5.0, dmg: 1, col: C_CYAN, kind: 0 });
        self.shots += 1;
    }

    fn fire_player(&mut self) {
        let pos = self.player.pos;
        match self.player.weapon {
            1 => self.pb(pos + vec2(0.0, -16.0), 0.0),
            2 => {
                self.pb(pos + vec2(-7.0, -12.0), 0.0);
                self.pb(pos + vec2(7.0, -12.0), 0.0);
            }
            3 => {
                self.pb(pos + vec2(0.0, -16.0), 0.0);
                self.pb(pos + vec2(-8.0, -10.0), -0.16);
                self.pb(pos + vec2(8.0, -10.0), 0.16);
            }
            _ => {
                self.pb(pos + vec2(-6.0, -14.0), 0.0);
                self.pb(pos + vec2(6.0, -14.0), 0.0);
                self.pb(pos + vec2(-12.0, -6.0), -0.24);
                self.pb(pos + vec2(12.0, -6.0), 0.24);
            }
        }
        self.spark(pos + vec2(0.0, -18.0), C_WHITE, 2);
    }

    // ---------- spawn & update musuh ----------

    fn spawn_enemy(&mut self, kind: EKind, xf: f32) {
        let x = 30.0 + xf.clamp(0.0, 1.0) * (VW - 60.0);
        let w = self.wave as f32;
        let d = self.diff;
        let mut e = Enemy {
            kind, pos: vec2(x, -40.0), vel: vec2(0.0, 0.0),
            hp: 1, max_hp: 1, r: 15.0, t: 0.0,
            seed: self.rng.range(0.0, TAU), base_x: x,
            amp: 40.0, freq: 2.0,
            fire_cd: self.rng.range(0.8, 2.0), fire_cd2: self.rng.range(0.5, 1.2),
            spiral: 0.0, spawn_cd: 5.0, flash: 0.0, score: 100, entered: false,
        };
        match kind {
            EKind::Drone => {
                e.hp = ((1.0 + (w - 1.0) * 0.13) * d.hp).round().max(1.0) as i32;
                e.r = 15.0;
                e.vel.y = 60.0 + w * 4.0;
                e.amp = self.rng.range(30.0, 75.0);
                e.freq = self.rng.range(1.4, 2.4);
                e.score = 100;
            }
            EKind::Darter => {
                e.hp = (2.0 * d.hp).round().max(1.0) as i32;
                e.r = 12.0;
                e.score = 150;
                let mut dir = self.aim(e.pos, self.player.pos);
                if dir.y < 0.5 {
                    dir.y = 0.5;
                    dir = norm(dir);
                }
                e.vel = dir * (230.0 + w * 7.0) * d.bspd;
            }
            EKind::Weaver => {
                e.hp = (3.0 * d.hp).round().max(2.0) as i32;
                e.r = 15.0;
                e.vel.y = 56.0;
                e.amp = 88.0;
                e.score = 200;
            }
            EKind::Tank => {
                e.hp = ((9.0 + w) * d.hp) as i32;
                e.r = 25.0;
                e.vel.y = 32.0;
                e.score = 400;
                e.fire_cd = 1.2;
            }
            EKind::Boss => {
                let fin = self.wave >= 10;
                e.hp = ((if fin { 340.0 } else { 160.0 }) * d.hp) as i32;
                e.r = if fin { 58.0 } else { 46.0 };
                e.pos = vec2(VW * 0.5, -90.0);
                e.score = if fin { 6000 } else { 2500 };
                e.fire_cd = 1.0;
                e.fire_cd2 = 0.8;
            }
        }
        e.max_hp = e.hp;
        self.enemies.push(e);
    }

    fn update_boss(&mut self, e: &mut Enemy, dt: f32) {
        let d = self.diff;
        let fin = self.wave >= 10;
        if !e.entered {
            e.pos.y += 70.0 * dt;
            if e.pos.y >= 150.0 {
                e.entered = true;
            }
            return;
        }
        let sway = if fin { 150.0 } else { 120.0 };
        e.pos.x = VW * 0.5 + (e.t * 0.45).sin() * sway;
        e.pos.y = 150.0 + (e.t * 0.9).sin() * 12.0;
        let frac = e.hp as f32 / e.max_hp as f32;
        let phase = if frac > 0.66 { 0 } else if frac > 0.33 { 1 } else { 2 };
        let spd = (if fin { 1.18 } else { 1.0 }) * d.bspd;
        let rate = (if fin { 0.8 } else { 1.0 }) * d.fire;
        let pp = self.player.pos;
        e.fire_cd -= dt;
        e.fire_cd2 -= dt;
        match phase {
            0 => {
                if e.fire_cd <= 0.0 {
                    e.fire_cd = 1.6 * rate;
                    let n = if fin { 12 } else { 10 };
                    let off = self.rng.range(0.0, TAU);
                    for k in 0..n {
                        let a = off + k as f32 * TAU / n as f32;
                        self.ebullet(e.pos, vec2(a.cos(), a.sin()) * 125.0 * spd, 5.0);
                    }
                }
                if e.fire_cd2 <= 0.0 {
                    e.fire_cd2 = 1.0 * rate;
                    let dir = self.aim(e.pos, pp);
                    for k in -1..=1 {
                        self.ebullet(e.pos, rotv(dir, k as f32 * 0.12) * 190.0 * spd, 4.5);
                    }
                }
            }
            1 => {
                if e.fire_cd <= 0.0 {
                    e.fire_cd = 0.10 * rate;
                    e.spiral += 0.42;
                    for k in 0..2 {
                        let aa = e.spiral + k as f32 * PI;
                        self.ebullet(e.pos, vec2(aa.cos(), aa.sin()) * 140.0 * spd, 4.5);
                    }
                }
                if e.fire_cd2 <= 0.0 {
                    e.fire_cd2 = 1.7 * rate;
                    let dir = self.aim(e.pos, pp);
                    for k in -2..=2 {
                        self.ebullet(e.pos, rotv(dir, k as f32 * 0.16) * 185.0 * spd, 4.5);
                    }
                }
                e.spawn_cd -= dt;
                if e.spawn_cd <= 0.0 {
                    e.spawn_cd = 6.5;
                    self.spawn_enemy(EKind::Drone, 0.25);
                    self.spawn_enemy(EKind::Drone, 0.75);
                }
            }
            _ => {
                if e.fire_cd <= 0.0 {
                    e.fire_cd = 1.15 * rate;
                    let dir = self.aim(e.pos, pp);
                    for k in -3..=3 {
                        self.ebullet(e.pos, rotv(dir, k as f32 * 0.15) * 200.0 * spd, 4.5);
                    }
                }
                if e.fire_cd2 <= 0.0 {
                    e.fire_cd2 = 2.3 * rate;
                    let n = if fin { 16 } else { 12 };
                    let off = self.rng.range(0.0, TAU);
                    for k in 0..n {
                        let a = off + k as f32 * TAU / n as f32;
                        self.ebullet(e.pos, vec2(a.cos(), a.sin()) * 135.0 * spd, 5.0);
                    }
                }
            }
        }
    }

    fn update_enemy(&mut self, i: usize, dt: f32) {
        let mut e = self.enemies[i];
        e.t += dt;
        e.flash = (e.flash - dt).max(0.0);
        let pp = self.player.pos;
        let vh = self.vh;
        let d = self.diff;
        match e.kind {
            EKind::Drone => {
                e.pos.y += e.vel.y * dt;
                e.pos.x = e.base_x + (e.t * e.freq + e.seed).sin() * e.amp;
                if self.wave >= 3 {
                    e.fire_cd -= dt;
                    if e.fire_cd <= 0.0 && e.pos.y > 30.0 && e.pos.y < vh * 0.6 {
                        e.fire_cd = self.rng.range(2.6, 4.0) * d.fire;
                        self.ebullet(e.pos + vec2(0.0, e.r), vec2(0.0, 150.0 * d.bspd), 4.5);
                    }
                }
            }
            EKind::Darter => {
                e.pos += e.vel * dt;
                if self.parts.len() < 560 && self.rng.chance(0.5) {
                    self.parts.push(Particle {
                        pos: e.pos,
                        vel: vec2(self.rng.range(-15.0, 15.0), -40.0),
                        life: 0.25, max: 0.25, size: 3.0,
                        col: C_ORANGE, drag: 2.0, grav: 0.0,
                    });
                }
            }
            EKind::Weaver => {
                e.pos.y += e.vel.y * dt;
                e.pos.x = (e.base_x + (e.t * 2.1 + e.seed).sin() * e.amp).clamp(26.0, VW - 26.0);
                e.fire_cd -= dt;
                if e.fire_cd <= 0.0 && e.pos.y > 20.0 && e.pos.y < vh * 0.7 {
                    e.fire_cd = self.rng.range(1.7, 2.3) * d.fire;
                    let dir = self.aim(e.pos, pp);
                    let n = if self.wave >= 8 { 3 } else { 1 };
                    for k in 0..n {
                        let a = (k as f32 - (n as f32 - 1.0) * 0.5) * 0.22;
                        self.ebullet(e.pos, rotv(dir, a) * (165.0 * d.bspd), 4.5);
                    }
                }
            }
            EKind::Tank => {
                let vy = if e.pos.y < vh * 0.30 { e.vel.y } else { 7.0 };
                e.pos.y += vy * dt;
                e.pos.x = e.base_x + (e.t * 0.7 + e.seed).sin() * 26.0;
                e.fire_cd -= dt;
                if e.fire_cd <= 0.0 && e.pos.y > 30.0 {
                    e.fire_cd = 2.3 * d.fire;
                    for k in -1..=1 {
                        let v = rotv(vec2(0.0, 1.0), k as f32 * 0.32) * (150.0 * d.bspd);
                        self.ebullet(e.pos + vec2(0.0, e.r * 0.6), v, 5.5);
                    }
                }
            }
            EKind::Boss => self.update_boss(&mut e, dt),
        }
        self.enemies[i] = e;
    }

    // ---------- player ----------

    fn update_player(&mut self, dt: f32, rdt: f32) {
        let mut p = self.player;
        if p.dead {
            self.player = p;
            return;
        }
        let mut kx: f32 = 0.0;
        let mut ky: f32 = 0.0;
        if is_key_down(KeyCode::Left) || is_key_down(KeyCode::A) { kx -= 1.0; }
        if is_key_down(KeyCode::Right) || is_key_down(KeyCode::D) { kx += 1.0; }
        if is_key_down(KeyCode::Up) || is_key_down(KeyCode::W) { ky -= 1.0; }
        if is_key_down(KeyCode::Down) || is_key_down(KeyCode::S) { ky += 1.0; }
        if kx != 0.0 || ky != 0.0 {
            let l = (kx * kx + ky * ky).sqrt();
            p.target += vec2(kx / l, ky / l) * 400.0 * dt;
        }
        p.target.x = p.target.x.clamp(22.0, VW - 22.0);
        p.target.y = p.target.y.clamp(80.0, self.vh - 34.0);
        let old = p.pos;
        let k = 1.0 - (-18.0 * dt).exp();
        p.pos += (p.target - p.pos) * k;
        let vx = (p.pos.x - old.x) / dt.max(0.0001);
        p.tilt += ((vx * 0.0011).clamp(-0.4, 0.4) - p.tilt) * (1.0 - (-12.0 * dt).exp());
        p.inv = (p.inv - rdt).max(0.0);
        p.trail -= dt;
        if p.trail <= 0.0 && self.parts.len() < 560 {
            p.trail = 0.02;
            self.parts.push(Particle {
                pos: p.pos + vec2(self.rng.range(-3.0, 3.0), 14.0),
                vel: vec2(self.rng.range(-12.0, 12.0), 120.0),
                life: 0.3, max: 0.3, size: self.rng.range(2.0, 4.5),
                col: if self.rng.chance(0.5) { C_CYAN } else { C_BLUE },
                drag: 1.5, grav: 0.0,
            });
        }
        p.fire -= dt;
        if p.fire <= 0.0 {
            p.fire = if p.weapon >= 4 { 0.13 } else { 0.155 };
            self.player = p;
            self.fire_player();
            self.snd.play(&self.snd.shoot, 0.10, self.muted);
            return;
        }
        self.player = p;
    }

    fn damage_player(&mut self) {
        let mut p = self.player;
        if p.dead || p.inv > 0.0 {
            return;
        }
        if p.shield {
            p.shield = false;
            p.inv = 1.2;
            self.player = p;
            self.ring(p.pos, C_CYAN, 60.0);
            self.spark(p.pos, C_CYAN, 14);
            self.trauma = (self.trauma + 0.35).min(1.0);
            self.snd.play(&self.snd.shield, 0.3, self.muted);
            self.popup(p.pos + vec2(0.0, -30.0), "PERISAI PECAH".to_string(), C_CYAN, 15.0);
            return;
        }
        p.lives -= 1;
        p.weapon = p.weapon.saturating_sub(1).max(1);
        p.inv = 2.2;
        self.combo = 0;
        self.mult = 1;
        self.combo_heat = 0.0;
        self.trauma = (self.trauma + 0.7).min(1.0);
        self.flash = 0.35;
        self.burst(p.pos, C_CYAN, 26, 240.0);
        self.burst(p.pos, C_WHITE, 10, 160.0);
        self.ring(p.pos, C_RED, 90.0);
        self.snd.play(&self.snd.hurt, 0.5, self.muted);
        if p.lives <= 0 {
            p.dead = true;
            p.end_t = 1.5;
            self.slowmo = 0.7;
            self.burst(p.pos, C_CYAN, 60, 340.0);
            self.burst(p.pos, C_MAGENTA, 30, 260.0);
            self.ring(p.pos, C_WHITE, 160.0);
            self.snd.play(&self.snd.bigboom, 0.6, self.muted);
        }
        self.player = p;
    }

    fn do_bomb(&mut self) {
        if self.scene != Scene::Playing || self.player.dead || self.player.bombs <= 0 {
            return;
        }
        self.player.bombs -= 1;
        self.player.inv = self.player.inv.max(0.9);
        self.bomb_t = 0.0001;
        self.bomb_pos = self.player.pos;
        let pts: Vec<Vec2> = self.ebullets.iter().map(|b| b.pos).collect();
        for p in pts {
            self.spark(p, C_AMBER, 2);
        }
        self.ebullets.clear();
        for i in 0..self.enemies.len() {
            let mut e = self.enemies[i];
            e.hp -= if e.kind == EKind::Boss { 30 } else { 14 };
            e.flash = 0.15;
            self.enemies[i] = e;
        }
        self.trauma = 1.0;
        self.flash = 0.45;
        self.slowmo = 0.25;
        self.snd.play(&self.snd.bomb, 0.6, self.muted);
        self.popup(self.player.pos + vec2(0.0, -50.0), "BOM!".to_string(), C_AMBER, 24.0);
    }

    // ---------- pickup ----------

    fn drop(&mut self, pos: Vec2, kind: PKind) {
        self.pickups.push(Pickup {
            kind, pos,
            vel: vec2(self.rng.range(-20.0, 20.0), 60.0),
            t: 0.0,
        });
    }

    fn update_pickups(&mut self, dt: f32) {
        let pp = self.player.pos;
        let dead = self.player.dead;
        let vh = self.vh;
        for i in (0..self.pickups.len()).rev() {
            let mut pk = self.pickups[i];
            pk.t += dt;
            let d = pp - pk.pos;
            let l = d.length();
            if l < 120.0 && !dead {
                pk.vel += (d / l.max(1.0)) * 900.0 * dt;
                let sp = pk.vel.length();
                if sp > 330.0 {
                    pk.vel = pk.vel / sp * 330.0;
                }
            } else {
                pk.vel.y = 60.0;
                pk.vel.x = (pk.t * 2.0).sin() * 24.0;
            }
            pk.pos += pk.vel * dt;
            if pk.pos.y > vh + 30.0 {
                self.pickups.swap_remove(i);
                continue;
            }
            self.pickups[i] = pk;
        }
    }

    fn collect(&mut self, k: PKind) {
        let p = self.player.pos;
        match k {
            PKind::Gem => {
                let g = 50 * self.mult;
                self.score += g;
                self.popup(p + vec2(0.0, -26.0), format!("+{}", g), C_AMBER, 14.0);
                self.snd.play(&self.snd.gem, 0.22, self.muted);
            }
            PKind::Power => {
                if self.player.weapon < 4 {
                    self.player.weapon += 1;
                    self.popup(p + vec2(0.0, -30.0), "SENJATA NAIK!".to_string(), C_CYAN, 18.0);
                } else {
                    self.score += 500;
                    self.popup(p + vec2(0.0, -30.0), "MAX +500".to_string(), C_CYAN, 16.0);
                }
                self.snd.play(&self.snd.power, 0.3, self.muted);
            }
            PKind::Shield => {
                self.player.shield = true;
                self.popup(p + vec2(0.0, -30.0), "PERISAI AKTIF".to_string(), C_BLUE, 16.0);
                self.ring(p, C_BLUE, 50.0);
                self.snd.play(&self.snd.shield, 0.3, self.muted);
            }
            PKind::Bomb => {
                if self.player.bombs < 3 {
                    self.player.bombs += 1;
                    self.popup(p + vec2(0.0, -30.0), "BOM +1".to_string(), C_ORANGE, 16.0);
                } else {
                    self.score += 300;
                    self.popup(p + vec2(0.0, -30.0), "+300".to_string(), C_ORANGE, 14.0);
                }
                self.snd.play(&self.snd.pickup, 0.3, self.muted);
            }
            PKind::Heart => {
                if self.player.lives < 5 {
                    self.player.lives += 1;
                    self.popup(p + vec2(0.0, -30.0), "NYAWA +1".to_string(), C_GREEN, 16.0);
                } else {
                    self.score += 300;
                    self.popup(p + vec2(0.0, -30.0), "+300".to_string(), C_GREEN, 14.0);
                }
                self.snd.play(&self.snd.pickup, 0.3, self.muted);
            }
        }
        self.spark(p, C_WHITE, 8);
    }

    // ---------- kematian & tabrakan ----------

    fn on_enemy_death(&mut self, i: usize) {
        let e = self.enemies[i];
        let pp = self.player.pos;
        let vh = self.vh;
        self.kills += 1;
        self.combo += 1;
        self.combo_heat = 2.2;
        let new_mult = 1 + (self.combo / 4).min(7);
        if new_mult > self.mult {
            self.popup(pp + vec2(0.0, -40.0), format!("COMBO x{}", new_mult), C_AMBER, 20.0);
        }
        self.mult = new_mult;
        let gain = e.score * self.mult;
        self.score += gain;
        self.popup(e.pos, format!("+{}", gain), C_WHITE, 16.0);
        let col = ekind_col(e.kind);
        self.burst(e.pos, col, (e.r * 0.9) as usize, 220.0);
        self.burst(e.pos, C_WHITE, 6, 140.0);
        self.ring(e.pos, col, e.r * 3.2);
        self.trauma = (self.trauma + if e.kind == EKind::Tank { 0.25 } else { 0.12 }).min(1.0);
        self.snd.play(&self.snd.boom, 0.35, self.muted);
        if e.kind == EKind::Boss {
            self.slowmo = 1.0;
            self.trauma = 1.0;
            self.flash = 0.5;
            self.snd.play(&self.snd.bigboom, 0.75, self.muted);
            for k in 0..5 {
                let ox = self.rng.range(-40.0, 40.0);
                let oy = self.rng.range(-40.0, 40.0);
                let c = if k % 2 == 0 { C_MAGENTA } else { C_AMBER };
                self.ring(e.pos + vec2(ox, oy), c, 120.0 + k as f32 * 30.0);
            }
            self.burst(e.pos, C_MAGENTA, 70, 380.0);
            self.burst(e.pos, C_AMBER, 40, 300.0);
            self.burst(e.pos, C_WHITE, 30, 220.0);
            self.drop(e.pos + vec2(-30.0, 0.0), PKind::Power);
            self.drop(e.pos + vec2(30.0, 0.0), PKind::Heart);
            self.drop(e.pos, PKind::Bomb);
            for _ in 0..4 {
                let gx = self.rng.range(-60.0, 60.0);
                let gy = self.rng.range(-20.0, 20.0);
                self.drop(e.pos + vec2(gx, gy), PKind::Gem);
            }
            let msg = if self.wave >= 10 {
                "RAJA VOID JATUH!".to_string()
            } else {
                "BOS DIHANCURKAN!".to_string()
            };
            self.popup(vec2(VW * 0.5, vh * 0.35), msg, C_GREEN, 26.0);
        } else {
            let chance = (if e.kind == EKind::Tank { 0.55 } else { 0.13 }) * self.diff.drop;
            if self.rng.chance(chance) {
                let r = self.rng.f();
                let kind = if r < 0.50 { PKind::Gem }
                    else if r < 0.70 { PKind::Power }
                    else if r < 0.82 { PKind::Shield }
                    else if r < 0.92 { PKind::Bomb }
                    else { PKind::Heart };
                self.drop(e.pos, kind);
            }
        }
    }
    fn collide(&mut self) {
        let mut hit_sfx = false;
        for bi in (0..self.bullets.len()).rev() {
            let b = self.bullets[bi];
            let mut hit = false;
            for ei in 0..self.enemies.len() {
                let mut e = self.enemies[ei];
                if e.hp <= 0 { continue; }
                let rr = e.r + b.r;
                if (b.pos - e.pos).length_squared() < rr * rr {
                    e.hp -= b.dmg;
                    e.flash = 0.09;
                    self.enemies[ei] = e;
                    self.hits += 1;
                    hit = true;
                    self.spark(b.pos, C_CYAN, 4);
                    if !hit_sfx {
                        self.snd.play(&self.snd.hit, 0.16, self.muted);
                        hit_sfx = true;
                    }
                    break;
                }
            }
            if hit {
                self.bullets.swap_remove(bi);
            }
        }
        if self.player.dead { return; }
        let p = self.player;
        if p.inv <= 0.0 {
            for bi in (0..self.ebullets.len()).rev() {
                let b = self.ebullets[bi];
                let rr = b.r + p.r;
                if (b.pos - p.pos).length_squared() < rr * rr {
                    self.ebullets.swap_remove(bi);
                    self.damage_player();
                    break;
                }
            }
        }
        if !self.player.dead && self.player.inv <= 0.0 {
            for ei in 0..self.enemies.len() {
                let mut e = self.enemies[ei];
                let rr = e.r + p.r;
                if (e.pos - p.pos).length_squared() < rr * rr {
                    e.hp -= if e.kind == EKind::Boss { 2 } else { 4 };
                    e.flash = 0.09;
                    self.enemies[ei] = e;
                    self.damage_player();
                    break;
                }
            }
        }
        for i in (0..self.pickups.len()).rev() {
            let pk = self.pickups[i];
            if (pk.pos - self.player.pos).length_squared() < 28.0 * 28.0 {
                self.pickups.swap_remove(i);
                self.collect(pk.kind);
            }
        }
    }

    // ---------- latar & fx ----------

    fn update_bg(&mut self, dt: f32) {
        let vh = self.vh;
        let spd = 1.0 + self.wave as f32 * 0.04;
        for s in &mut self.stars {
            s.y += (14.0 + s.z * 70.0) * spd * dt;
            if s.y > vh + 4.0 {
                s.y = -4.0;
                s.x = self.rng.range(0.0, VW);
            }
        }
        let (ta, tb) = wave_pal(self.wave);
        let k = (dt * 1.2).min(1.0);
        self.neb_a = mixc(self.neb_a, ta, k);
        self.neb_b = mixc(self.neb_b, tb, k);
    }

    fn update_fx(&mut self, dt: f32, rdt: f32) {
        for p in &mut self.parts {
            p.life -= dt;
            let dr = (1.0 - p.drag * dt).max(0.0);
            p.vel *= dr;
            p.vel.y += p.grav * dt;
            p.pos += p.vel * dt;
        }
        self.parts.retain(|p| p.life > 0.0);
        for r in &mut self.rings {
            r.t += dt;
        }
        self.rings.retain(|r| r.t < r.max);
        for p in &mut self.pops {
            p.life -= rdt;
            p.pos.y -= 34.0 * rdt;
        }
        self.pops.retain(|p| p.life > 0.0);
        if self.bomb_t > 0.0 {
            self.bomb_t += rdt;
            if self.bomb_t > 0.7 {
                self.bomb_t = 0.0;
            }
        }
    }

    // ---------- update utama ----------

    fn update(&mut self, rdt: f32) {
        match self.scene {
            Scene::Menu => {
                self.t += rdt;
                self.update_bg(rdt);
            }
            Scene::Playing => self.update_play(rdt),
            Scene::Paused => {
                self.trauma = (self.trauma - rdt * 1.7).max(0.0);
            }
            Scene::GameOver | Scene::Victory => {
                self.t += rdt;
                self.update_bg(rdt);
                self.update_fx(rdt, rdt);
                self.end_delay += rdt;
                self.trauma = (self.trauma - rdt * 1.7).max(0.0);
                self.flash = (self.flash - rdt * 2.2).max(0.0);
                if self.scene == Scene::Victory {
                    self.conf_t -= rdt;
                    if self.conf_t <= 0.0 && self.parts.len() < 500 {
                        self.conf_t = 0.05;
                        let cols = [C_CYAN, C_MAGENTA, C_AMBER, C_GREEN, C_VIOLET, C_WHITE];
                        let c = cols[self.rng.pick(6)];
                        self.parts.push(Particle {
                            pos: vec2(self.rng.range(0.0, VW), -10.0),
                            vel: vec2(self.rng.range(-40.0, 40.0), self.rng.range(70.0, 160.0)),
                            life: 3.0, max: 3.0, size: self.rng.range(2.0, 4.5),
                            col: c, drag: 0.2, grav: 40.0,
                        });
                    }
                }
            }
        }
    }

    fn update_play(&mut self, rdt: f32) {
        self.t += rdt;
        self.update_bg(rdt);
        self.trauma = (self.trauma - rdt * 1.7).max(0.0);
        self.flash = (self.flash - rdt * 2.2).max(0.0);
        self.wave_banner = (self.wave_banner - rdt).max(0.0);
        self.slowmo = (self.slowmo - rdt).max(0.0);
        let dt = rdt * if self.slowmo > 0.0 { 0.3 } else { 1.0 };

        self.update_player(dt, rdt);

        if !self.player.dead {
            if self.between > 0.0 {
                self.between -= rdt;
                if self.between <= 0.0 {
                    let w = self.wave + 1;
                    self.start_wave(w);
                }
            } else {
                self.wave_t += dt;
                while let Some(&(at, kind, xf)) = self.spawn_q.first() {
                    if at <= self.wave_t {
                        self.spawn_enemy(kind, xf);
                        self.spawn_q.remove(0);
                    } else {
                        break;
                    }
                }
            }
        }

        for i in 0..self.enemies.len() {
            self.update_enemy(i, dt);
        }
        let vh = self.vh;
        self.enemies.retain(|e| {
            e.kind == EKind::Boss || (e.pos.y < vh + 70.0 && e.pos.x > -90.0 && e.pos.x < VW + 90.0)
        });

        for b in &mut self.bullets {
            b.pos += b.vel * dt;
        }
        self.bullets.retain(|b| b.pos.y > -40.0 && b.pos.x > -40.0 && b.pos.x < VW + 40.0);
        for b in &mut self.ebullets {
            b.pos += b.vel * dt;
        }
        self.ebullets.retain(|b| {
            b.pos.y > -70.0 && b.pos.y < vh + 70.0 && b.pos.x > -70.0 && b.pos.x < VW + 70.0
        });

        self.update_pickups(dt);
        self.collide();

        for i in (0..self.enemies.len()).rev() {
            if self.enemies[i].hp <= 0 {
                self.on_enemy_death(i);
                self.enemies.swap_remove(i);
            }
        }

        self.update_fx(dt, rdt);

        if self.combo_heat > 0.0 {
            self.combo_heat -= rdt;
            if self.combo_heat <= 0.0 {
                self.combo = 0;
                self.mult = 1;
            }
        }

        if !self.player.dead && self.between <= 0.0 && self.spawn_q.is_empty() && self.enemies.is_empty() {
            if self.wave >= 10 {
                self.end_t += rdt;
                if self.end_t > 1.8 {
                    self.finish_victory();
                }
            } else {
                let bonus = 200 * self.wave as i32;
                self.score += bonus;
                self.popup(vec2(VW * 0.5, vh * 0.4), format!("BONUS +{}", bonus), C_AMBER, 22.0);
                self.snd.play(&self.snd.wave, 0.3, self.muted);
                self.between = 2.4;
            }
        }

        if self.player.dead {
            self.player.end_t -= rdt;
            if self.player.end_t <= 0.0 {
                self.finish_gameover();
            }
        }

        if self.score > self.best {
            self.best = self.score;
            self.new_best = true;
        }
    }

    // ---------- input ----------

    fn input(&mut self, ptrs: &[Ptr]) {
        let l = ui_rects(self.scene, self.vh);
        for p in ptrs {
            match p.phase {
                0 => {
                    if l.mute.contains(p.pos) {
                        self.toggle_mute();
                        continue;
                    }
                    match self.scene {
                        Scene::Menu => {
                            let mut used = false;
                            for k in 0..3 {
                                if l.diff[k].contains(p.pos) {
                                    self.diff_id = k as u8;
                                    self.diff = diff_of(self.diff_id);
                                    self.snd.play(&self.snd.click, 0.2, self.muted);
                                    self.save();
                                    used = true;
                                    break;
                                }
                            }
                            if used { continue; }
                            self.start_run();
                        }
                        Scene::Playing => {
                            if l.pause.contains(p.pos) {
                                self.scene = Scene::Paused;
                                self.drag = None;
                                self.snd.play(&self.snd.click, 0.2, self.muted);
                                continue;
                            }
                            if l.bomb.contains(p.pos) {
                                self.do_bomb();
                                continue;
                            }
                            if self.drag.is_none() && !self.player.dead {
                                self.drag = Some(DragState { id: p.id, last: p.pos });
                            }
                        }
                        Scene::Paused => {
                            if l.b1.contains(p.pos) {
                                self.scene = Scene::Playing;
                                self.snd.play(&self.snd.click, 0.2, self.muted);
                            } else if l.b2.contains(p.pos) {
                                self.start_run();
                            } else if l.b3.contains(p.pos) {
                                self.to_menu();
                                self.snd.play(&self.snd.click, 0.2, self.muted);
                            }
                        }
                        Scene::GameOver | Scene::Victory => {
                            if self.end_delay < 0.6 { continue; }
                            if l.b2.contains(p.pos) {
                                self.to_menu();
                                self.snd.play(&self.snd.click, 0.2, self.muted);
                            } else {
                                self.start_run();
                            }
                        }
                    }
                }
                1 => {
                    if self.scene == Scene::Playing {
                        if let Some(d) = &mut self.drag {
                            if d.id == p.id {
                                let delta = p.pos - d.last;
                                self.player.target += delta * 1.25;
                                d.last = p.pos;
                            }
                        }
                    }
                }
                _ => {
                    if let Some(d) = &self.drag {
                        if d.id == p.id {
                            self.drag = None;
                        }
                    }
                }
            }
        }
        if is_key_pressed(KeyCode::M) {
            self.toggle_mute();
        }
        match self.scene {
            Scene::Menu => {
                if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) {
                    self.start_run();
                }
                if is_key_pressed(KeyCode::Left) || is_key_pressed(KeyCode::A) {
                    self.diff_id = self.diff_id.saturating_sub(1);
                    self.diff = diff_of(self.diff_id);
                    self.save();
                }
                if is_key_pressed(KeyCode::Right) || is_key_pressed(KeyCode::D) {
                    self.diff_id = (self.diff_id + 1).min(2);
                    self.diff = diff_of(self.diff_id);
                    self.save();
                }
            }
            Scene::Playing => {
                if is_key_pressed(KeyCode::P) || is_key_pressed(KeyCode::Escape) {
                    self.scene = Scene::Paused;
                    self.drag = None;
                }
                if is_key_pressed(KeyCode::Space) {
                    self.do_bomb();
                }
                if is_key_pressed(KeyCode::R) {
                    self.start_run();
                }
            }
            Scene::Paused => {
                if is_key_pressed(KeyCode::P) || is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Enter) {
                    self.scene = Scene::Playing;
                }
                if is_key_pressed(KeyCode::R) {
                    self.start_run();
                }
            }
            Scene::GameOver | Scene::Victory => {
                if self.end_delay > 0.6
                    && (is_key_pressed(KeyCode::R) || is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space))
                {
                    self.start_run();
                }
                if is_key_pressed(KeyCode::Escape) {
                    self.to_menu();
                }
            }
        }
    }

    // ============================== RENDER ==============================

    fn draw_bg(&self, vis_w: f32) {
        let vh = self.vh;
        draw_rectangle((VW - vis_w) * 0.5 - 2.0, -2.0, vis_w + 4.0, vh + 4.0, C_BG);
        for k in 0..5 {
            let fx = [0.15, 0.85, 0.5, 0.25, 0.75][k];
            let fy = [0.2, 0.35, 0.6, 0.85, 0.1][k];
            let x = fx * VW + (self.t * 0.05 + k as f32 * 1.7).sin() * 30.0;
            let y = fy * vh + (self.t * 0.04 + k as f32 * 2.3).cos() * 40.0;
            let r = 130.0 + (k as f32 * 37.0) % 90.0;
            let col = if k % 2 == 0 { self.neb_a } else { self.neb_b };
            for j in 0..5 {
                let rr = r * (1.0 - j as f32 * 0.18);
                draw_circle(x, y, rr, alpha(col, 0.05 + j as f32 * 0.012));
            }
        }
        for s in &self.stars {
            let a = 0.35 + 0.5 * (0.5 + 0.5 * (self.t * s.tw + s.x).sin());
            draw_circle(s.x, s.y, s.size, alpha(C_WHITE, a * s.z));
        }
    }

    fn draw_ship(&self, c: Vec2, tilt: f32) {
        let r = |v: Vec2| rotv(v, tilt);
        draw_circle(c.x, c.y, 24.0, alpha(C_CYAN, 0.12));
        let fl = 10.0 + (self.t * 42.0).sin() * 3.0;
        draw_triangle(c + r(vec2(-4.5, 11.0)), c + r(vec2(4.5, 11.0)), c + r(vec2(0.0, 11.0 + fl)), alpha(C_CYAN, 0.85));
        draw_triangle(c + r(vec2(-2.5, 11.0)), c + r(vec2(2.5, 11.0)), c + r(vec2(0.0, 11.0 + fl * 0.6)), C_WHITE);
        draw_triangle(c + r(vec2(-6.0, 0.0)), c + r(vec2(-19.0, 13.0)), c + r(vec2(-5.0, 12.0)), alpha(C_BLUE, 0.95));
        draw_triangle(c + r(vec2(6.0, 0.0)), c + r(vec2(19.0, 13.0)), c + r(vec2(5.0, 12.0)), alpha(C_BLUE, 0.95));
        draw_triangle(c + r(vec2(0.0, -18.0)), c + r(vec2(-8.0, 11.0)), c + r(vec2(8.0, 11.0)), C_CYAN);
        draw_triangle(c + r(vec2(0.0, -18.0)), c + r(vec2(-3.5, 8.0)), c + r(vec2(3.5, 8.0)), alpha(C_WHITE, 0.9));
        draw_circle(c.x, c.y - 2.0, 2.6, C_WHITE);
    }

    fn draw_player(&self) {
        let p = self.player;
        if p.dead { return; }
        if p.shield {
            let a = 0.5 + (self.t * 5.0).sin() * 0.2;
            draw_circle(p.pos.x, p.pos.y, 26.0, alpha(C_BLUE, 0.08));
            draw_circle_lines(p.pos.x, p.pos.y, 26.0, 2.0, alpha(C_BLUE, a));
        }
        let blink = p.inv > 0.0 && ((self.t * 18.0) as i32) % 2 == 0;
        if blink { return; }
        self.draw_ship(p.pos, p.tilt);
    }

    fn draw_enemy(&self, e: &Enemy) {
        let col = ekind_col(e.kind);
        let p = e.pos;
        draw_circle(p.x, p.y, e.r * 1.9, alpha(col, 0.10));
        match e.kind {
            EKind::Drone => {
                draw_poly(p.x, p.y, 6, e.r, e.t * 40.0, alpha(col, 0.25));
                draw_poly(p.x, p.y, 6, e.r * 0.72, -e.t * 60.0, col);
                draw_circle(p.x, p.y, e.r * 0.25, C_WHITE);
            }
            EKind::Darter => {
                let dir = norm(e.vel);
                let n = dir * e.r * 1.4;
                let s1 = vec2(-dir.y, dir.x) * e.r * 0.8;
                draw_triangle(p + n, p - n * 0.6 + s1, p - n * 0.6 - s1, col);
                draw_circle(p.x, p.y, 3.0, C_WHITE);
            }
            EKind::Weaver => {
                draw_poly(p.x, p.y, 4, e.r, e.t * 90.0, col);
                draw_poly(p.x, p.y, 4, e.r * 0.55, -e.t * 90.0, alpha(C_WHITE, 0.85));
                for k in 0..2 {
                    let a = e.t * 3.0 + k as f32 * PI;
                    draw_circle(p.x + a.cos() * e.r * 1.3, p.y + a.sin() * e.r * 1.3, 3.0, alpha(col, 0.8));
                }
            }
            EKind::Tank => {
                draw_poly(p.x, p.y, 6, e.r, e.t * 15.0, alpha(col, 0.3));
                draw_poly(p.x, p.y, 6, e.r * 0.8, e.t * 15.0, col);
                draw_poly(p.x, p.y, 6, e.r * 0.5, -e.t * 25.0, alpha(C_BG, 0.9));
                draw_circle(p.x, p.y, e.r * 0.22, C_WHITE);
                let f = e.hp as f32 / e.max_hp as f32;
                draw_rectangle(p.x - e.r, p.y - e.r - 10.0, e.r * 2.0, 4.0, alpha(C_WHITE, 0.15));
                draw_rectangle(p.x - e.r, p.y - e.r - 10.0, e.r * 2.0 * f, 4.0, col);
            }
            EKind::Boss => {
                let rot = e.t * 20.0;
                draw_circle(p.x, p.y, e.r * 2.2, alpha(col, 0.10));
                draw_poly(p.x, p.y, 8, e.r, rot, alpha(col, 0.35));
                draw_poly(p.x, p.y, 8, e.r * 0.8, -rot * 1.4, col);
                draw_poly(p.x, p.y, 6, e.r * 0.55, rot * 2.0, alpha(C_WHITE, 0.9));
                draw_circle(p.x, p.y, e.r * 0.25 * (1.0 + (self.t * 6.0).sin() * 0.15), C_WHITE);
                for k in 0..3 {
                    let a = e.t * 1.2 + k as f32 * TAU / 3.0;
                    draw_circle(p.x + a.cos() * e.r * 1.25, p.y + a.sin() * e.r * 1.25, 5.0, C_AMBER);
                }
            }
        }
        if e.flash > 0.0 {
            let sides = match e.kind {
                EKind::Boss => 8,
                EKind::Darter => 3,
                EKind::Weaver => 4,
                _ => 6,
            };
            draw_poly(p.x, p.y, sides, e.r * 1.05, e.t * 40.0, alpha(C_WHITE, (e.flash / 0.09) * 0.75));
        }
    }

    fn draw_world(&self) {
        let vh = self.vh;
        for pk in &self.pickups {
            let col = match pk.kind {
                PKind::Gem => C_AMBER,
                PKind::Power => C_CYAN,
                PKind::Shield => C_BLUE,
                PKind::Bomb => C_ORANGE,
                PKind::Heart => C_GREEN,
            };
            let s = 1.0 + (pk.t * 5.0).sin() * 0.12;
            draw_circle(pk.pos.x, pk.pos.y, 20.0 * s, alpha(col, 0.15));
            if pk.kind == PKind::Gem {
                draw_poly(pk.pos.x, pk.pos.y, 4, 10.0 * s, pk.t * 120.0, col);
                draw_poly(pk.pos.x, pk.pos.y, 4, 5.0 * s, pk.t * 120.0, C_WHITE);
            } else if pk.kind == PKind::Heart {
                draw_poly(pk.pos.x, pk.pos.y, 6, 13.0 * s, 0.0, alpha(col, 0.3));
                heart(pk.pos.x, pk.pos.y, 1.0, col);
            } else {
                draw_poly(pk.pos.x, pk.pos.y, 6, 13.0 * s, 0.0, alpha(col, 0.3));
                draw_poly(pk.pos.x, pk.pos.y, 6, 10.0 * s, 0.0, col);
                let ch = match pk.kind {
                    PKind::Power => "P",
                    PKind::Shield => "S",
                    PKind::Bomb => "B",
                    _ => "",
                };
                text_c(ch, pk.pos.x, pk.pos.y + 5.0, 14.0, C_BG);
            }
        }
        for b in &self.ebullets {
            draw_circle(b.pos.x, b.pos.y, b.r * 2.2, alpha(C_RED, 0.22));
            draw_circle(b.pos.x, b.pos.y, b.r, C_RED);
            draw_circle(b.pos.x, b.pos.y, b.r * 0.45, alpha(C_WHITE, 0.9));
        }
        for e in &self.enemies {
            self.draw_enemy(e);
        }
        for b in &self.bullets {
            draw_circle(b.pos.x, b.pos.y, 7.0, alpha(C_CYAN, 0.22));
            draw_rectangle(b.pos.x - 2.0, b.pos.y - 9.0, 4.0, 16.0, C_CYAN);
            draw_rectangle(b.pos.x - 1.0, b.pos.y - 7.0, 2.0, 12.0, C_WHITE);
        }
        self.draw_player();
        for p in &self.parts {
            let a = (p.life / p.max).clamp(0.0, 1.0);
            let s = p.size * (0.4 + 0.6 * a);
            draw_circle(p.pos.x, p.pos.y, s * 2.0, alpha(p.col, a * 0.18));
            draw_circle(p.pos.x, p.pos.y, s, alpha(p.col, a * 0.9));
        }
        for r in &self.rings {
            let f = r.t / r.max;
            let rad = r.rmax * (1.0 - (1.0 - f) * (1.0 - f));
            draw_circle_lines(r.pos.x, r.pos.y, rad, r.w * (1.0 - f) + 1.0, alpha(r.col, (1.0 - f) * 0.8));
        }
        if self.bomb_t > 0.0 {
            let f = (self.bomb_t / 0.7).clamp(0.0, 1.0);
            let rad = (1.0 - (1.0 - f) * (1.0 - f)) * vh * 1.2;
            draw_circle(self.bomb_pos.x, self.bomb_pos.y, rad, alpha(C_WHITE, 0.06 * (1.0 - f)));
            draw_circle_lines(self.bomb_pos.x, self.bomb_pos.y, rad, 10.0 * (1.0 - f) + 2.0, alpha(C_WHITE, (1.0 - f) * 0.9));
            draw_circle_lines(self.bomb_pos.x, self.bomb_pos.y, rad * 0.85, 5.0 * (1.0 - f) + 1.0, alpha(C_AMBER, (1.0 - f) * 0.7));
        }
        for p in &self.pops {
            let a = (p.life / p.max).min(1.0);
            text_c(&p.text, p.pos.x + 1.5, p.pos.y + 1.5, p.size, alpha(C_BG, a * 0.8));
            text_c(&p.text, p.pos.x, p.pos.y, p.size, alpha(p.col, a));
        }
        // scanline CRT halus
        let mut y = 0.0;
        while y < vh {
            draw_rectangle(0.0, y, VW, 1.0, alpha(C_BG, 0.35));
            y += 4.0;
        }
        // vignette
        for i in 0..10 {
            let a = 0.028 * (10 - i) as f32 / 10.0;
            let t = 8.0;
            draw_rectangle(0.0, i as f32 * t, VW, t, alpha(BLACK, a));
            draw_rectangle(0.0, vh - (i as f32 + 1.0) * t, VW, t, alpha(BLACK, a));
            draw_rectangle(i as f32 * t, 0.0, t, vh, alpha(BLACK, a));
            draw_rectangle(VW - (i as f32 + 1.0) * t, 0.0, t, vh, alpha(BLACK, a));
        }
        if self.scene == Scene::Playing && self.player.lives == 1 && !self.player.dead {
            let a = 0.05 + 0.04 * (self.t * 5.0).sin();
            draw_rectangle_lines(0.0, 0.0, VW, vh, 14.0, alpha(C_RED, a));
        }
        if self.flash > 0.0 {
            draw_rectangle(0.0, 0.0, VW, vh, alpha(C_WHITE, self.flash * 0.8));
        }
    }

    fn draw_ui(&self, hover: Vec2) {
        if self.scene == Scene::Menu { return; }
        let vh = self.vh;
        let l = ui_rects(self.scene, vh);
        for i in 0..8 {
            draw_rectangle(0.0, i as f32 * 9.0, VW, 9.0, alpha(C_BG, 0.14 * (8 - i) as f32 / 8.0));
        }
        text_c("SKOR", VW * 0.5, 26.0, 12.0, C_DIM);
        text_c(&self.score.to_string(), VW * 0.5, 54.0, 30.0, C_WHITE);
        text_c(&format!("TERBAIK {}", self.best), VW * 0.5, 72.0, 11.0, alpha(C_AMBER, 0.75));
        text_c(&format!("GELOMBANG {}/10", self.wave), VW * 0.5, 90.0, 12.0, C_DIM);
        for i in 0..5 {
            heart(24.0 + i as f32 * 21.0, 110.0, 0.9,
                if i < self.player.lives { C_RED } else { alpha(C_WHITE, 0.10) });
        }
        for i in 0..4u8 {
            draw_rectangle(16.0 + i as f32 * 15.0, 122.0, 11.0, 5.0,
                if i < self.player.weapon { C_CYAN } else { alpha(C_WHITE, 0.12) });
        }
        if self.mult > 1 {
            text_c(&format!("x{}", self.mult), VW - 46.0, 112.0, 24.0, C_AMBER);
            draw_rectangle(VW - 80.0, 120.0, 64.0, 4.0, alpha(C_WHITE, 0.12));
            draw_rectangle(VW - 80.0, 120.0, 64.0 * (self.combo_heat / 2.2).clamp(0.0, 1.0), 4.0, C_AMBER);
        }
        if let Some(b) = self.enemies.iter().find(|e| e.kind == EKind::Boss) {
            let name = if self.wave >= 10 { "RAJA VOID" } else { "PENJAGA VOID" };
            text_c(name, VW * 0.5, 136.0, 13.0, alpha(C_RED, 0.9));
            let f = (b.hp as f32 / b.max_hp as f32).max(0.0);
            draw_rectangle(50.0, 142.0, VW - 100.0, 9.0, alpha(C_WHITE, 0.10));
            draw_rectangle(50.0, 142.0, (VW - 100.0) * f, 9.0, mixc(C_RED, C_MAGENTA, f));
            draw_rectangle_lines(50.0, 142.0, VW - 100.0, 9.0, 1.5, alpha(C_RED, 0.6));
        }
        // tombol jeda
        icon_panel(l.pause, l.pause.contains(hover), C_CYAN);
        draw_rectangle(l.pause.x + 14.0, l.pause.y + 13.0, 5.0, 18.0, C_WHITE);
        draw_rectangle(l.pause.x + 25.0, l.pause.y + 13.0, 5.0, 18.0, C_WHITE);
        // tombol bom
        if self.scene == Scene::Playing || self.scene == Scene::Paused {
            let r = l.bomb;
            let cx = r.x + r.w * 0.5;
            let cy = r.y + r.h * 0.5;
            let avail = self.player.bombs > 0;
            let col = if avail { C_ORANGE } else { alpha(C_WHITE, 0.25) };
            draw_circle(cx, cy, 34.0, alpha(C_PANEL, 0.75));
            if avail {
                draw_circle(cx, cy, 38.0, alpha(C_ORANGE, 0.10 + 0.05 * (self.t * 3.0).sin()));
            }
            draw_circle_lines(cx, cy, 34.0, 2.0, if r.contains(hover) { C_WHITE } else { alpha(col, 0.9) });
            draw_circle(cx, cy - 4.0, 9.0, col);
            draw_line(cx + 5.0, cy - 11.0, cx + 10.0, cy - 17.0, 2.0, col);
            draw_circle(cx + 11.0, cy - 18.0, 2.5, C_AMBER);
            text_c(&format!("x{}", self.player.bombs), cx, cy + 22.0, 15.0, col);
        }
        if self.wave == 1 && self.wave_t < 7.0 && self.between <= 0.0 && self.scene == Scene::Playing {
            let a = ((7.0 - self.wave_t) / 1.5).min(1.0);
            text_c("GESER JARI / WASD UNTUK GERAK - TEMBAK OTOMATIS", VW * 0.5, vh - 24.0, 12.0, alpha(C_WHITE, a * 0.7));
        }
        if self.between > 0.0 && self.scene == Scene::Playing {
            text_c(&format!("BERSIAP... {}", self.between.ceil() as i32), VW * 0.5, vh * 0.30, 16.0, alpha(C_DIM, 0.85));
        }
    }

    fn draw_overlay(&self, hover: Vec2) {
        let vh = self.vh;
        let l = ui_rects(self.scene, vh);
        match self.scene {
            Scene::Menu => {
                draw_circle(VW * 0.5, vh * 0.185, 150.0, alpha(C_CYAN, 0.06));
                draw_circle(VW * 0.5, vh * 0.185, 90.0, alpha(C_MAGENTA, 0.05));
                text_c("NEON VOID", VW * 0.5 + 3.0, vh * 0.20 + 3.0, 58.0, alpha(C_MAGENTA, 0.35));
                text_glow("NEON VOID", VW * 0.5, vh * 0.20, 58.0, C_WHITE, C_CYAN);
                text_c("SERBUAN NEON DI ANGKASA", VW * 0.5, vh * 0.20 + 30.0, 15.0, C_DIM);
                let bob = (self.t * 1.6).sin() * 8.0;
                self.draw_ship(vec2(VW * 0.5, vh * 0.40 + bob), (self.t * 0.9).sin() * 0.12);
                draw_poly(VW * 0.18, vh * 0.37 + (self.t * 1.1).cos() * 10.0, 6, 16.0, self.t * 50.0, alpha(C_MAGENTA, 0.8));
                draw_poly(VW * 0.82, vh * 0.36 + (self.t * 1.3).sin() * 10.0, 4, 15.0, self.t * 80.0, alpha(C_VIOLET, 0.8));
                text_c("KESULITAN", VW * 0.5, vh * 0.52, 14.0, C_DIM);
                let names = ["SANTAI", "NORMAL", "BRUTAL"];
                let cols = [C_GREEN, C_CYAN, C_RED];
                for k in 0..3 {
                    let sel = self.diff_id == k as u8;
                    draw_button(l.diff[k], names[k], cols[k], sel, l.diff[k].contains(hover), self.t);
                }
                draw_button(l.b1, "MULAI", C_CYAN, true, l.b1.contains(hover), self.t);
                let pa = 0.5 + 0.4 * (self.t * 2.5).sin();
                text_c("KETUK DI MANA SAJA UNTUK MULAI", VW * 0.5, l.b1.y + l.b1.h + 24.0, 13.0, alpha(C_WHITE, pa));
                text_c(&format!("REKOR: {}", self.best), VW * 0.5, vh * 0.82, 16.0, C_AMBER);
                text_c("GESER / WASD: GERAK - TEMBAK OTOMATIS", VW * 0.5, vh * 0.88, 12.0, C_DIM);
                text_c("SPASI: BOM - P: JEDA - M: SUARA", VW * 0.5, vh * 0.88 + 20.0, 12.0, C_DIM);
                text_c("DIBUAT DENGAN RUST + MACROQUAD", VW * 0.5, vh - 14.0, 11.0, alpha(C_DIM, 0.5));
            }
            Scene::Playing => {
                if self.wave_banner > 0.0 {
                    let a = (self.wave_banner / 0.5).min(1.0);
                    let boss = self.wave == 5 || self.wave == 10;
                    let title = if boss {
                        if self.wave == 10 { "RAJA VOID BANGKIT".to_string() } else { "AWAS! PENJAGA VOID".to_string() }
                    } else {
                        format!("GELOMBANG {}", self.wave)
                    };
                    let col = if boss { C_RED } else { C_CYAN };
                    let y = vh * 0.30;
                    let pulse = 1.0 + (self.t * 4.0).sin() * 0.02;
                    text_glow(&title, VW * 0.5, y, 38.0 * pulse, alpha(C_WHITE, a), alpha(col, a));
                    text_c(WAVE_SUB[(self.wave - 1).min(9)], VW * 0.5, y + 30.0, 15.0, alpha(C_DIM, a));
                    draw_line(VW * 0.5 - 150.0, y + 44.0, VW * 0.5 + 150.0, y + 44.0, 1.5, alpha(col, a * 0.5));
                }
            }
            Scene::Paused => {
                draw_rectangle(0.0, 0.0, VW, vh, alpha(C_BG, 0.66));
                draw_rectangle(VW * 0.5 - 150.0, vh * 0.5 - 160.0, 300.0, 320.0, alpha(C_PANEL, 0.92));
                draw_rectangle_lines(VW * 0.5 - 150.0, vh * 0.5 - 160.0, 300.0, 320.0, 2.0, alpha(C_CYAN, 0.6));
                text_glow("JEDA", VW * 0.5, vh * 0.5 - 110.0, 40.0, C_WHITE, C_CYAN);
                draw_button(l.b1, "LANJUT", C_CYAN, true, l.b1.contains(hover), self.t);
                draw_button(l.b2, "ULANG", C_AMBER, false, l.b2.contains(hover), self.t);
                draw_button(l.b3, "MENU", C_VIOLET, false, l.b3.contains(hover), self.t);
                text_c("P / ESC: LANJUT - M: SUARA", VW * 0.5, vh * 0.5 + 150.0, 12.0, C_DIM);
            }
            Scene::GameOver => {
                draw_rectangle(0.0, 0.0, VW, vh, alpha(C_BG, 0.72));
                text_glow("GAME OVER", VW * 0.5, vh * 0.24, 46.0, C_WHITE, C_RED);
                text_c("Void menelan pesawatmu...", VW * 0.5, vh * 0.24 + 28.0, 14.0, C_DIM);
                text_c("SKOR AKHIR", VW * 0.5, vh * 0.36, 14.0, C_DIM);
                text_c(&self.score.to_string(), VW * 0.5, vh * 0.42, 44.0, C_WHITE);
                if self.new_best {
                    text_c("REKOR BARU!", VW * 0.5, vh * 0.42 + 30.0, 18.0, alpha(C_AMBER, 0.7 + 0.3 * (self.t * 4.0).sin()));
                } else {
                    text_c(&format!("TERBAIK: {}", self.best), VW * 0.5, vh * 0.42 + 30.0, 15.0, C_AMBER);
                }
                let acc = if self.shots > 0 { (self.hits as f32 / self.shots as f32 * 100.0) as i32 } else { 0 };
                text_c(&format!("GELOMBANG DICAPAI: {}/10", self.wave), VW * 0.5, vh * 0.52, 14.0, C_DIM);
                text_c(&format!("MUSUH DIHANCURKAN: {}", self.kills), VW * 0.5, vh * 0.52 + 26.0, 14.0, C_DIM);
                text_c(&format!("AKURASI: {}%", acc), VW * 0.5, vh * 0.52 + 52.0, 14.0, C_DIM);
                draw_button(l.b1, "COBA LAGI", C_CYAN, true, l.b1.contains(hover), self.t);
                draw_button(l.b2, "MENU", C_VIOLET, false, l.b2.contains(hover), self.t);
                if self.end_delay > 0.6 {
                    let pa = 0.5 + 0.4 * (self.t * 2.5).sin();
                    text_c("KETUK DI MANA SAJA / R", VW * 0.5, l.b2.y + l.b2.h + 24.0, 12.0, alpha(C_WHITE, pa));
                }
            }
            Scene::Victory => {
                draw_rectangle(0.0, 0.0, VW, vh, alpha(C_BG, 0.6));
                text_glow("MISI SELESAI!", VW * 0.5, vh * 0.24, 44.0, C_WHITE, C_GREEN);
                text_c("10 gelombang dibersihkan. Kamu legenda, pilot.", VW * 0.5, vh * 0.24 + 28.0, 14.0, C_DIM);
                text_c("SKOR AKHIR", VW * 0.5, vh * 0.36, 14.0, C_DIM);
                text_c(&self.score.to_string(), VW * 0.5, vh * 0.42, 44.0, C_WHITE);
                text_c(&format!("BONUS AKHIR +{}", self.victory_bonus), VW * 0.5, vh * 0.42 + 28.0, 15.0, C_AMBER);
                if self.new_best {
                    text_c("REKOR BARU!", VW * 0.5, vh * 0.42 + 52.0, 18.0, alpha(C_AMBER, 0.7 + 0.3 * (self.t * 4.0).sin()));
                }
                let acc = if self.shots > 0 { (self.hits as f32 / self.shots as f32 * 100.0) as i32 } else { 0 };
                text_c(&format!("MUSUH DIHANCURKAN: {} - AKURASI: {}%", self.kills, acc), VW * 0.5, vh * 0.54, 14.0, C_DIM);
                draw_button(l.b1, "MAIN LAGI", C_GREEN, true, l.b1.contains(hover), self.t);
                draw_button(l.b2, "MENU", C_VIOLET, false, l.b2.contains(hover), self.t);
                if self.end_delay > 0.6 {
                    let pa = 0.5 + 0.4 * (self.t * 2.5).sin();
                    text_c("KETUK DI MANA SAJA / R", VW * 0.5, l.b2.y + l.b2.h + 24.0, 12.0, alpha(C_WHITE, pa));
                }
            }
        }
        // tombol suara (selalu terlihat, paling atas)
        icon_panel(l.mute, l.mute.contains(hover), C_CYAN);
        let x = l.mute.x;
        let y = l.mute.y;
        let col = if self.muted { alpha(C_WHITE, 0.5) } else { C_WHITE };
        draw_rectangle(x + 8.0, y + 17.0, 6.0, 10.0, col);
        draw_triangle(vec2(x + 14.0, y + 17.0), vec2(x + 14.0, y + 27.0), vec2(x + 23.0, y + 34.0), col);
        draw_triangle(vec2(x + 14.0, y + 17.0), vec2(x + 23.0, y + 10.0), vec2(x + 23.0, y + 34.0), col);
        if self.muted {
            draw_line(x + 27.0, y + 16.0, x + 36.0, y + 28.0, 2.5, C_RED);
            draw_line(x + 36.0, y + 16.0, x + 27.0, y + 28.0, 2.5, C_RED);
        } else {
            draw_line(x + 27.0, y + 15.0, x + 31.0, y + 11.0, 2.0, C_CYAN);
            draw_line(x + 28.0, y + 22.0, x + 33.0, y + 22.0, 2.0, C_CYAN);
            draw_line(x + 27.0, y + 29.0, x + 31.0, y + 33.0, 2.0, C_CYAN);
        }
    }
}

// ============================== UI HELPERS ==============================

struct UiRects {
    mute: Rect,
    pause: Rect,
    bomb: Rect,
    b1: Rect,
    b2: Rect,
    b3: Rect,
    diff: [Rect; 3],
}

fn ui_rects(scene: Scene, vh: f32) -> UiRects {
    let mute = Rect::new(VW - 56.0, 12.0, 44.0, 44.0);
    let pause = Rect::new(12.0, 12.0, 44.0, 44.0);
    let bomb = Rect::new(VW - 92.0, vh - 100.0, 80.0, 80.0);
    let zero = Rect::new(0.0, 0.0, 0.0, 0.0);
    let (b1, b2, b3) = match scene {
        Scene::Menu => (Rect::new(VW * 0.5 - 130.0, vh * 0.66, 260.0, 60.0), zero, zero),
        Scene::Paused => (
            Rect::new(VW * 0.5 - 120.0, vh * 0.5 - 60.0, 240.0, 54.0),
            Rect::new(VW * 0.5 - 120.0, vh * 0.5 + 6.0, 240.0, 54.0),
            Rect::new(VW * 0.5 - 120.0, vh * 0.5 + 72.0, 240.0, 54.0),
        ),
        _ => (
            Rect::new(VW * 0.5 - 130.0, vh * 0.68, 260.0, 56.0),
            Rect::new(VW * 0.5 - 130.0, vh * 0.68 + 70.0, 260.0, 56.0),
            zero,
        ),
    };
    let diff = [
        Rect::new(30.0, vh * 0.545, 132.0, 46.0),
        Rect::new(174.0, vh * 0.545, 132.0, 46.0),
        Rect::new(318.0, vh * 0.545, 132.0, 46.0),
    ];
    UiRects { mute, pause, bomb, b1, b2, b3, diff }
}

fn text_c(s: &str, cx: f32, y: f32, size: f32, col: Color) {
    let d = measure_text(s, None, size as u16, 1.0);
    draw_text(s, cx - d.width * 0.5, y, size, col);
}

fn text_glow(s: &str, cx: f32, y: f32, size: f32, col: Color, glow: Color) {
    text_c(s, cx + 2.0, y + 2.0, size, alpha(glow, 0.55));
    text_c(s, cx - 2.0, y - 2.0, size, alpha(glow, 0.35));
    text_c(s, cx, y, size, col);
}

fn heart(x: f32, y: f32, s: f32, col: Color) {
    draw_circle(x - 3.4 * s, y - 2.0 * s, 4.4 * s, col);
    draw_circle(x + 3.4 * s, y - 2.0 * s, 4.4 * s, col);
    draw_triangle(vec2(x - 7.6 * s, y - 0.4 * s), vec2(x + 7.6 * s, y - 0.4 * s), vec2(x, y + 8.5 * s), col);
}

fn icon_panel(r: Rect, hover: bool, accent: Color) {
    draw_rectangle(r.x, r.y, r.w, r.h, alpha(C_PANEL, 0.72));
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, alpha(if hover { C_WHITE } else { accent }, if hover { 1.0 } else { 0.55 }));
}

fn draw_button(r: Rect, label: &str, accent: Color, filled: bool, hover: bool, t: f32) {
    if r.w <= 0.0 { return; }
    let bg = if filled { alpha(accent, if hover { 1.0 } else { 0.9 }) } else { alpha(C_PANEL, 0.85) };
    if filled {
        draw_rectangle(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0, alpha(accent, 0.18 + 0.06 * (t * 3.0).sin()));
    }
    draw_rectangle(r.x, r.y, r.w, r.h, bg);
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, if hover { C_WHITE } else { alpha(accent, 0.9) });
    let tc = if filled { Color::new(0.02, 0.02, 0.06, 1.0) } else { C_WHITE };
    text_c(label, r.x + r.w * 0.5, r.y + r.h * 0.5 + 7.0, 20.0, tc);
}

// ============================== MAIN ==============================

fn window_conf() -> Conf {
    Conf {
        window_title: "NEON VOID".to_owned(),
        window_width: 480,
        window_height: 800,
        high_dpi: true,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let snd = Sounds::load().await;
    let mut game = Game::new(snd);
    if let Some(m) = &game.snd.music {
        play_sound(m, PlaySoundParams { looped: true, volume: if game.muted { 0.0 } else { 0.40 } });
    }
    let mut mouse_active = false;
    loop {
        let rdt = get_frame_time().min(0.05);
        let sw = screen_width();
        let sh = screen_height();
        let mut scale = sw / VW;
        let mut vh = sh / scale;
        if vh < MIN_VH {
            scale = sh / MIN_VH;
            vh = MIN_VH;
        }
        let vis_w = sw / scale;
        game.vh = vh;

        let to_w = |p: Vec2| {
            vec2((p.x - sw * 0.5) / scale + VW * 0.5, (p.y - sh * 0.5) / scale + vh * 0.5)
        };

        let mut ptrs: Vec<Ptr> = vec![];
        let ts = touches();
        for t in &ts {
            let ph = match t.phase {
                TouchPhase::Started => 0,
                TouchPhase::Ended | TouchPhase::Cancelled => 2,
                _ => 1,
            };
            ptrs.push(Ptr { id: t.id, pos: to_w(t.position), phase: ph });
        }
        if ts.is_empty() {
            let (mx, my) = mouse_position();
            let p = to_w(vec2(mx, my));
            if is_mouse_button_pressed(MouseButton::Left) {
                ptrs.push(Ptr { id: u64::MAX, pos: p, phase: 0 });
                mouse_active = true;
            } else if is_mouse_button_down(MouseButton::Left) && mouse_active {
                ptrs.push(Ptr { id: u64::MAX, pos: p, phase: 1 });
            } else if is_mouse_button_released(MouseButton::Left) && mouse_active {
                ptrs.push(Ptr { id: u64::MAX, pos: p, phase: 2 });
                mouse_active = false;
            }
        }

        game.input(&ptrs);
        game.update(rdt);

        let tr = game.trauma * game.trauma;
        let sx = tr * 13.0 * (game.t * 91.0).sin();
        let sy = tr * 13.0 * (game.t * 73.0 + 1.3).cos();
        clear_background(Color::new(0.008, 0.004, 0.02, 1.0));
        set_camera(&Camera2D {
            zoom: vec2(2.0 * scale / sw, -2.0 * scale / sh),
            target: vec2(VW * 0.5 + sx, vh * 0.5 + sy),
            ..Default::default()
        });

        game.draw_bg(vis_w);
        game.draw_world();
        let (mx, my) = mouse_position();
        let hover = to_w(vec2(mx, my));
        game.draw_ui(hover);
        game.draw_overlay(hover);

        if vis_w > VW + 1.0 {
            let x0 = (VW - vis_w) * 0.5 - 2.0;
            let x1 = (VW + vis_w) * 0.5 + 2.0;
            let bar = Color::new(0.004, 0.002, 0.012, 1.0);
            draw_rectangle(x0, -2.0, 0.0 - x0, vh + 4.0, bar);
            draw_rectangle(VW, -2.0, x1 - VW, vh + 4.0, bar);
            draw_line(0.0, 0.0, 0.0, vh, 1.5, alpha(C_CYAN, 0.18));
            draw_line(VW, 0.0, VW, vh, 1.5, alpha(C_CYAN, 0.18));
        }

        next_frame().await;
    }
         }
