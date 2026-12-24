//! Gunshots, handling and blows, worked out at the start with the recipes of `sounds.js` of the browser game. A shot is a crack, a chest-high thump, the action
//! and the echo of the street; far ones come late, dull and mostly as echo. A source of its own beside `sound.rs`.

use super::kinds::{ARMS, Bark};
use crate::car::Paused;
use crate::city::Eye;
use crate::people::Dice;
use crate::ui::{Mode, Settings};
use bevy::audio::{AddAudioSource, ChannelCount, Decodable, SampleRate, Source};
use bevy::prelude::*;
use std::f32::consts::{PI, SQRT_2, TAU};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

const SR: f32 = 48000.0;
const BLOCK: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Say { Shot(u8), Action, Dry, Draw, MagOut, MagIn, Slide, ShellIn, Casing, Hull, Metal, Flesh, Glass, Stone, Clink, Hiss, Bang, Ringing, Whizz, Swing, Swish, Punch, Whack }
const OTHERS: [Say; 22] = [Say::Action, Say::Dry, Say::Draw, Say::MagOut, Say::MagIn, Say::Slide, Say::ShellIn, Say::Casing, Say::Hull, Say::Metal, Say::Flesh, Say::Glass, Say::Stone, Say::Clink, Say::Hiss, Say::Bang, Say::Ringing, Say::Whizz, Say::Swing, Say::Swish, Say::Punch, Say::Whack];

// ---------- making them

#[derive(Clone, Copy, PartialEq)]
enum Pass { Low, High, Band }
struct Cut { b: [f32; 3], a: [f32; 2], x: [f32; 2], y: [f32; 2] }
impl Cut {
    fn new() -> Cut { Cut { b: [1.0, 0.0, 0.0], a: [0.0; 2], x: [0.0; 2], y: [0.0; 2] } }
    /// The same numbers as a browser's filter: for low and high passes the peak is told in decibels
    fn set(&mut self, pass: Pass, f: f32, q: f32) {
        let (s, c) = (TAU * f.clamp(10.0, SR * 0.49) / SR).sin_cos();
        let alpha = s / 2.0 / if pass == Pass::Band { q } else { 10f32.powf(q / 20.0) };
        let b = match pass { Pass::Low => [(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], Pass::High => [(1.0 + c) / 2.0, -1.0 - c, (1.0 + c) / 2.0], Pass::Band => [alpha, 0.0, -alpha] };
        self.b = b.map(|v| v / (1.0 + alpha));
        self.a = [-2.0 * c / (1.0 + alpha), (1.0 - alpha) / (1.0 + alpha)];
    }
    fn run(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.b[1] * self.x[0] + self.b[2] * self.x[1] - self.a[0] * self.y[0] - self.a[1] * self.y[1];
        (self.x, self.y) = ([x, self.x[0]], [y, self.y[0]]);
        y
    }
}

struct Take { o: Vec<f32>, dice: Dice }
impl Take {
    fn new(seconds: f32, seed: u32) -> Take { Take { o: vec![0.0; (SR * seconds) as usize], dice: Dice::new(seed) } }
    fn r(&mut self, a: f32, b: f32) -> f32 { self.dice.between(a, b) }
    fn swell(t: f32, rise: f32, len: f32, g: f32) -> f32 { if t < rise { g * t / rise } else { g * (0.0002 / g).powf((t - rise) / (len - rise)) } }
    fn hiss(&mut self, at: f32, len: f32, pass: Pass, f0: f32, f1: f32, g: f32, q: f32) {
        let (start, n) = ((at * SR) as usize, (len * SR) as usize);
        let mut c = Cut::new();
        for i in 0..n.min(self.o.len().saturating_sub(start)) {
            if i % 16 == 0 { c.set(pass, f0 * (f1.max(20.0) / f0).powf(i as f32 / n as f32), q); }
            let x = c.run(self.dice.roll() * 2.0 - 1.0);
            self.o[start + i] += x * Take::swell(i as f32 / SR, 0.0012, len, g);
        }
    }
    fn tone(&mut self, at: f32, len: f32, f0: f32, f1: f32, g: f32, triangle: bool) {
        let (start, n, mut p) = ((at * SR) as usize, (len * SR) as usize, 0.0f32);
        for i in 0..n.min(self.o.len().saturating_sub(start)) {
            p = (p + f0 * (f1 / f0).powf(i as f32 / n as f32) / SR).fract();
            let x = if triangle { 1.0 - 4.0 * ((p + 0.25).fract() - 0.5).abs() } else { (p * TAU).sin() };
            self.o[start + i] += x * Take::swell(i as f32 / SR, 0.002, len, g);
        }
    }
    fn click(&mut self, at: f32, f: f32, g: f32) { self.hiss(at, 0.03, Pass::Band, f, f * 0.8, g, 4.0); self.tone(at, 0.02, f * 0.7, f * 0.5, g * 0.35, true); }
}

fn shot(b: Bark, seed: u32) -> Vec<f32> {
    let mut t = Take::new(b.tail + 0.05, seed);
    let v = t.r(0.95, 1.06);
    t.hiss(0.0, 0.014, Pass::High, 2600.0, 1800.0, 1.5, 0.7);
    t.hiss(0.0, b.len * 0.55, Pass::Band, 1900.0 * v, 500.0, 1.3, 0.5);
    t.hiss(0.001, b.len * 1.5, Pass::Low, 1500.0 * v, 110.0, 1.6, 0.7);
    t.tone(0.0, b.len, b.body * 1.9 * v, b.body * 0.42, 1.2, false);
    t.hiss(0.02, b.tail, Pass::Low, 700.0, 90.0, 0.3, 0.7);
    t.o
}

/// Loudness and the sound itself
fn make(s: Say, seed: u32) -> (f32, Vec<f32>) {
    use Pass::*;
    let q = 0.7;
    let long = match s { Say::Bang => 2.5, Say::Ringing => 3.45, Say::Hiss => 6.3, _ => 0.6 };
    let mut t = Take::new(long, seed);
    let t_ = &mut t;
    let gain = match s {
        Say::Shot(id) => return (ARMS[id as usize].bark.gain, shot(ARMS[id as usize].bark, seed)),
        Say::Action => { let v = t_.r(0.95, 1.06); t_.click(0.045, 3100.0 * v, 0.18); t_.click(0.075, 2300.0 * v, 0.14); 1.0 }
        Say::Dry => { t_.click(0.0, 2600.0, 0.5); 0.5 }
        Say::Draw => { t_.hiss(0.0, 0.16, Band, 900.0, 2400.0, 0.18, q); t_.click(0.13, 2100.0, 0.35); 0.4 }
        Say::MagOut => { t_.click(0.0, 1700.0, 0.5); t_.hiss(0.03, 0.12, Band, 1500.0, 900.0, 0.16, 2.0); 0.5 }
        Say::MagIn => { t_.hiss(0.0, 0.07, Band, 900.0, 1500.0, 0.15, 2.0); t_.click(0.07, 1300.0, 0.7); t_.tone(0.07, 0.05, 240.0, 130.0, 0.3, false); 0.6 }
        Say::Slide => { t_.click(0.0, 1900.0, 0.55); t_.hiss(0.01, 0.09, Band, 2600.0, 1700.0, 0.2, 2.0); t_.click(0.14, 2500.0, 0.7); 0.6 }
        Say::ShellIn => { t_.click(0.0, 1500.0, 0.4); t_.click(0.06, 2000.0, 0.45); 0.5 }
        Say::Casing | Say::Hull => {
            let big = s == Say::Hull;
            let (f, mut d) = (if big { 1250.0 } else { t_.r(3900.0, 5200.0) }, 0.0);
            for i in 1..5 { let v = t_.r(0.97, 1.03); t_.tone(d, if big { 0.03 } else { 0.09 }, f * v, f * 0.98, 0.5 / i as f32, big); d += 0.11 / i as f32; }
            0.16
        }
        Say::Metal => { let f = t_.r(900.0, 1500.0); t_.hiss(0.0, 0.02, High, 3000.0, 2000.0, 0.8, q); t_.tone(0.0, 0.16, f, f * 0.92, 0.35, true); t_.tone(0.0, 0.1, f * 2.7, f * 2.6, 0.18, false); 0.55 }
        Say::Flesh => { t_.hiss(0.0, 0.07, Low, 900.0, 160.0, 1.1, q); t_.tone(0.0, 0.06, 170.0, 70.0, 0.6, false); 0.55 }
        Say::Glass => { for _ in 0..9 { let (a, l, f, g) = (t_.r(0.0, 0.16), t_.r(0.04, 0.12), t_.r(2600.0, 7200.0), t_.r(2500.0, 6800.0)); t_.tone(a, l, f, g, 0.16, false); } t_.hiss(0.0, 0.16, High, 4200.0, 5200.0, 0.5, q); 0.55 }
        Say::Stone => { t_.hiss(0.0, 0.05, Band, 2300.0, 700.0, 0.8, q); t_.hiss(0.02, 0.18, High, 3000.0, 2000.0, 0.09, q); 0.55 }
        Say::Clink => { let f = t_.r(1500.0, 2100.0); t_.tone(0.0, 0.07, f, f * 0.9, 0.5, true); t_.hiss(0.0, 0.02, Band, 2600.0, 1500.0, 0.7, 2.0); t_.tone(0.0, 0.05, 240.0, 120.0, 0.4, false); 0.43 }
        Say::Hiss => { t_.hiss(0.0, 0.12, Band, 900.0, 2600.0, 0.8, 1.0); for i in 0..6 { let i = i as f32; t_.hiss(0.08 + i * 0.9, 1.6, Band, 3400.0 - i * 220.0, 2300.0, 0.3 * (1.0 - i / 8.0), 0.8); } 0.5 }
        Say::Bang => {
            t_.hiss(0.0, 0.03, High, 1800.0, 900.0, 1.6, q);
            t_.hiss(0.0, 0.5, Low, 2600.0, 70.0, 2.0, q);
            t_.tone(0.0, 0.6, 105.0, 28.0, 1.7, false);
            t_.tone(0.0, 0.16, 260.0, 60.0, 1.0, false);
            t_.hiss(0.05, 2.4, Low, 500.0, 60.0, 0.6, q);
            for _ in 0..12 { let (a, f) = (t_.r(0.35, 1.5), t_.r(1200.0, 4200.0)); t_.hiss(a, 0.03, Band, f, 900.0, 0.12, 3.0); }
            1.5
        }
        Say::Ringing => { t_.tone(0.0, 3.4, 3650.0, 3600.0, 0.5, false); t_.tone(0.0, 2.6, 5120.0, 5090.0, 0.18, false); 0.2 }
        Say::Whizz => { t_.hiss(0.0, 0.11, Band, 4800.0, 1500.0, 0.8, 5.0); 0.5 }
        Say::Swing => { t_.hiss(0.0, 0.15, Band, 420.0, 1800.0, 0.6, 1.4); 0.35 }
        Say::Swish => { t_.hiss(0.0, 0.26, Band, 420.0, 1300.0, 0.6, 1.4); 0.35 }
        Say::Punch | Say::Whack => {
            let hard = s == Say::Whack;
            t_.hiss(0.0, 0.03, Band, if hard { 1500.0 } else { 1100.0 }, 500.0, 1.0, q);
            t_.hiss(0.0, 0.09, Low, 700.0, 120.0, 1.2, q);
            t_.tone(0.0, 0.09, if hard { 210.0 } else { 165.0 }, 62.0, 0.9, false);
            if hard { t_.tone(0.0, 0.07, 640.0, 560.0, 0.35, true); }
            0.8
        }
    };
    let end = t.o.iter().rposition(|v| v.abs() > 1e-4).map_or(1, |i| i + 1);
    t.o.truncate(end);
    (gain, t.o)
}

/// How many of each, so that no two shots in a row are the same
const TAKES: usize = 3;
type Bank = Vec<(Say, f32, [Vec<f32>; TAKES])>;
static BANK: OnceLock<Bank> = OnceLock::new();
fn bank() -> Bank {
    let all: Vec<Say> = (0..ARMS.len() as u8).filter(|i| ARMS[*i as usize].gun()).map(Say::Shot).chain(OTHERS).collect();
    std::thread::scope(|s| {
        let jobs: Vec<_> = all.chunks(all.len().div_ceil(3)).map(|c| s.spawn(move || c.iter().enumerate().map(|(i, s)| { let g = make(*s, 1).0; (*s, g, std::array::from_fn(|k| make(*s, (i * 7 + k * 101 + 3) as u32).1)) }).collect::<Vec<_>>())).collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    })
}

// ---------- playing them

#[derive(Clone, Copy)]
struct Order { say: Say, gain: f32, far: f32, pan: f32, fast: f32 }
#[derive(Default)]
struct Orders { list: Vec<Order>, volume: f32 }

struct Voice { n: usize, take: usize, at: f32, wait: f32, fast: f32, gain: [f32; 2], send: f32, dull: f32, low: [f32; 2] }

/// Houses on both sides: a few separate slaps, then a dull wash that takes two seconds to go
struct Street { line: Vec<f32>, at: usize, wash: [Vec<f32>; 8], w: usize, damp: [f32; 8] }
const SLAPS: [(f32, f32); 5] = [(0.07, 0.8), (0.13, 0.55), (0.21, 0.5), (0.34, 0.3), (0.52, 0.18)];
const LONG: [usize; 8] = [1687, 2053, 2473, 2957, 3541, 4153, 4801, 5507];
impl Street {
    fn new() -> Street { Street { line: vec![0.0; 32768], at: 0, wash: LONG.map(|n| vec![0.0; n]), w: 0, damp: [0.0; 8] } }
    fn run(&mut self, x: f32) -> [f32; 2] {
        let n = self.line.len();
        self.line[self.at] = x;
        let mut o = [0.0f32; 2];
        for (t, g) in SLAPS { for (c, o) in o.iter_mut().enumerate() { for (k, m) in [(0, 0.6), (37, -0.42), (83, 0.3)] { *o += self.line[(self.at + n - ((t + c as f32 * 0.011) * SR) as usize - k) % n] * g * m * 0.16; } } }
        let into = self.line[(self.at + n - 1100) % n];
        self.at = (self.at + 1) % n;
        let mut d = [0.0; 8];
        for (k, d) in d.iter_mut().enumerate() { *d = self.wash[k][self.w % LONG[k]]; }
        let all = d.iter().sum::<f32>() * 0.25;
        for k in 0..8 {
            // each line loses as much as sound does in the time that it holds it
            let back = (d[k] - all) * (-3.1 * LONG[k] as f32 / SR).exp();
            self.damp[k] += (back - self.damp[k]) * 0.45;
            let i = self.w % LONG[k];
            self.wash[k][i] = self.damp[k] + into * 0.35;
        }
        self.w = self.w.wrapping_add(1);
        for k in 0..8 { o[k % 2] += d[k] * if k % 4 < 2 { 0.1 } else { -0.1 }; }
        o
    }
}

#[derive(Asset, TypePath, Clone)]
struct Guns(Arc<Mutex<Orders>>);
pub struct Playing { orders: Arc<Mutex<Orders>>, voices: Vec<Voice>, street: Street, block: [[f32; 2]; BLOCK], i: usize, volume: f32, loud: f32, turn: usize, quiet: usize }
impl Decodable for Guns {
    type Decoder = Playing;
    fn decoder(&self) -> Playing { Playing { orders: self.0.clone(), voices: Vec::new(), street: Street::new(), block: [[0.0; 2]; BLOCK], i: BLOCK * 2, volume: 0.0, loud: 0.0, turn: 0, quiet: 0 } }
}
impl Playing {
    fn fill(&mut self) {
        let (list, volume) = { let mut o = self.orders.lock().unwrap_or_else(|e| e.into_inner()); (std::mem::take(&mut o.list), o.volume) };
        self.block = [[0.0; 2]; BLOCK];
        let Some(bank) = BANK.get() else { return };
        for o in list {
            let Some(n) = bank.iter().position(|b| b.0 == o.say) else { continue };
            if self.voices.len() >= 56 { self.voices.remove(0); }
            self.turn = (self.turn + 1) % TAKES;
            let g = bank[n].1 * o.gain / (1.0 + o.far / 11.0);
            let a = (o.pan.clamp(-0.85, 0.85) + 1.0) * PI / 4.0;
            self.voices.push(Voice { n, take: self.turn, at: 0.0, wait: o.far / 343.0 * SR, fast: o.fast, gain: [a.cos() * g * SQRT_2 * 0.707, a.sin() * g * SQRT_2 * 0.707], send: (0.35 + o.far / 60.0).min(1.0) * 0.5, dull: 1.0 - (-TAU * (18000.0 / (1.0 + o.far / 28.0)).min(17000.0) / SR).exp(), low: [0.0; 2] });
        }
        // nothing to hear: nothing to work out
        if self.voices.is_empty() { self.quiet += 1; if self.quiet > 800 { return; } } else { self.quiet = 0; }
        let mut send = [0.0f32; BLOCK];
        for v in &mut self.voices {
            let b = &bank[v.n].2[v.take];
            for (o, s) in self.block.iter_mut().zip(&mut send) {
                if v.wait > 0.0 { v.wait -= 1.0; continue; }
                let j = v.at as usize;
                let Some(x) = b.get(j) else { break };
                let x = x + (b.get(j + 1).unwrap_or(&0.0) - x) * v.at.fract();
                v.low[0] += (x - v.low[0]) * v.dull;
                v.low[1] += (v.low[0] - v.low[1]) * v.dull;
                let x = v.low[1];
                o[0] += x * v.gain[0];
                o[1] += x * v.gain[1];
                *s += x * (v.gain[0] + v.gain[1]) * 0.5 * v.send;
                v.at += v.fast;
            }
        }
        self.voices.retain(|v| (v.at as usize) < bank[v.n].2[v.take].len());
        for (o, s) in self.block.iter_mut().zip(send) {
            let e = self.street.run(s);
            self.volume += (volume - self.volume) * 0.0004;
            let (a, b) = ((o[0] + e[0]) * 2.4, (o[1] + e[1]) * 2.4);
            // a hard limit from -9 dB on: quick to come, slower to go
            let peak = a.abs().max(b.abs());
            self.loud += (peak - self.loud) * if peak > self.loud { 0.02 } else { 0.00017 };
            let g = if self.loud > 0.355 { (self.loud / 0.355).powf(1.0 / 12.0 - 1.0) } else { 1.0 } * 1.6 * self.volume;
            *o = [(a * g).tanh(), (b * g).tanh()];
        }
    }
}
impl Iterator for Playing {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.i >= BLOCK * 2 { self.fill(); self.i = 0; }
        let v = self.block[self.i / 2][self.i % 2];
        self.i += 1;
        Some(v)
    }
}
impl Source for Playing {
    fn current_span_len(&self) -> Option<usize> { None }
    fn channels(&self) -> ChannelCount { ChannelCount::new(2).unwrap() }
    fn sample_rate(&self) -> SampleRate { SampleRate::new(SR as u32).unwrap() }
    fn total_duration(&self) -> Option<Duration> { None }
}

/// Says what is to be heard and where
#[derive(Resource)]
pub struct Ears { orders: Arc<Mutex<Orders>>, eye: Vec3, right: Vec3, dice: Dice }
impl Ears {
    pub fn far(&self, at: Vec3) -> f32 { at.distance(self.eye) }
    /// How close a line passes, and how far along it
    pub fn nearest(&self, o: Vec3, d: Vec3, max: f32) -> (f32, f32) { let t = (self.eye - o).dot(d).clamp(0.0, max); (self.eye.distance(o + d * t), t) }
    pub fn say(&mut self, say: Say, at: Vec3) { self.louder(say, at, 1.0); }
    pub fn louder(&mut self, say: Say, at: Vec3, gain: f32) {
        let d = at - self.eye;
        let far = d.length();
        if far > 700.0 { return; }
        let fast = self.dice.between(0.97, 1.03);
        self.order(Order { say, gain, far, pan: if far > 0.5 { d.dot(self.right) / far * 0.8 } else { 0.0 }, fast });
        if let Say::Shot(_) = say && far < 12.0 { self.order(Order { say: Say::Action, gain: 1.0, far, pan: 0.0, fast }); }
    }
    /// Past the ear, or in it
    pub fn close(&mut self, say: Say, far: f32, gain: f32) { let fast = self.dice.between(0.97, 1.03); self.order(Order { say, gain, far, pan: 0.0, fast }); }
    fn order(&mut self, o: Order) { let mut l = self.orders.lock().unwrap_or_else(|e| e.into_inner()); if l.list.len() < 64 { l.list.push(o); } }
}

pub fn plugin(app: &mut App) {
    let orders = Arc::new(Mutex::new(Orders::default()));
    std::thread::Builder::new().name("shots".into()).spawn(|| { BANK.get_or_init(bank); }).ok();
    app.add_audio_source::<Guns>().insert_resource(Ears { orders: orders.clone(), eye: Vec3::ZERO, right: Vec3::X, dice: Dice::new(99) })
        .add_systems(Startup, move |mut commands: Commands, mut all: ResMut<Assets<Guns>>| { commands.spawn(AudioPlayer(all.add(Guns(orders.clone())))); })
        .add_systems(PreUpdate, listen);
}
fn listen(mut ears: ResMut<Ears>, mode: Res<State<Mode>>, (paused, map): (Res<Paused>, Res<crate::atlas::Atlas>), settings: Res<Settings>, eye: Res<Eye>, camera: Query<&Transform, With<Camera3d>>) {
    let volume = if *mode.get() == Mode::Playing { settings.volume as f32 / 100.0 * if paused.0 || map.open { 0.25 } else { 1.0 } } else { 0.0 };
    { let mut o = ears.orders.lock().unwrap_or_else(|e| e.into_inner()); o.volume = volume; if volume == 0.0 { o.list.clear(); } }
    ears.eye = eye.0;
    if let Ok(t) = camera.single() { ears.right = *t.right(); }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing is silent, too loud or broken; ARMS_SOUND=/tmp/shots.raw writes everything one after another, to listen to
    #[test]
    fn everything_can_be_heard() {
        let b = BANK.get_or_init(bank);
        for (s, g, takes) in b { for t in takes { let m = t.iter().fold(0.0f32, |a, v| a.max(v.abs())); assert!(t.iter().all(|v| v.is_finite()) && m * g > 0.01 && m < 8.0, "{s:?}: {m}"); } }
        println!("{} sounds, {:.1} MB", b.len(), b.iter().flat_map(|b| &b.2).map(|t| t.len() * 4).sum::<usize>() as f32 / 1e6);
        let orders = Arc::new(Mutex::new(Orders { list: Vec::new(), volume: 1.0 }));
        let mut p = Guns(orders.clone()).decoder();
        let mut out = Vec::new();
        for (i, (s, ..)) in b.iter().enumerate() {
            orders.lock().unwrap().list.push(Order { say: *s, gain: 1.0, far: if i % 3 == 2 { 60.0 } else { 2.0 }, pan: 0.3, fast: 1.0 });
            let part: Vec<f32> = p.by_ref().take(SR as usize * 2 * 2).collect();
            let m = part.iter().fold(0.0f32, |a, v| a.max(v.abs()));
            assert!(m > 0.005 && m < 1.0, "{s:?} is heard at {m}");
            out.extend(part);
        }
        let end: f32 = p.by_ref().take(SR as usize * 2 * 8).skip(SR as usize * 2 * 7).map(f32::abs).fold(0.0, f32::max);
        assert!(end < 0.002, "the echo ends: {end}");
        if let Ok(p) = std::env::var("ARMS_SOUND") { std::fs::write(p, out.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()).unwrap(); }
    }
}
