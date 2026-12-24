//! Sound of the cars, worked out from the physics sample by sample: carried over from `engine-worklet.js` and `oneshots.js` of the browser game.
//! One source mixes everything: the player's car, the closest three others, crashes, and the steps, doors and falls of people.

use crate::car::{Mine, Paused, Ride};
use crate::people::{Happened, People, body::Event, hero::Me};
use crate::city::Eye;
use crate::ui::{Mode, Settings};
use bevy::audio::{AddAudioSource, ChannelCount, Decodable, SampleRate, Source};
use bevy::prelude::*;
use shared::physics::Surface;
use std::f32::consts::{PI, TAU};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SR: f32 = 48000.0;
const BLOCK: usize = 256;

// ---------- filters

#[derive(Default)]
struct Band { a: f32, b: f32, g: f32, k: f32, d: f32 }
impl Band {
    fn new(f: f32, q: f32) -> Self { let mut b = Band::default(); b.set(f, q); b }
    fn set(&mut self, f: f32, q: f32) { self.g = (PI * f.min(SR * 0.45) / SR).tan(); self.k = 1.0 / q; self.d = 1.0 / (1.0 + self.g * (self.g + self.k)); }
    fn run(&mut self, x: f32) -> f32 { let v3 = x - self.b; let v1 = self.d * (self.a + self.g * v3); let v2 = self.b + self.g * v1; self.a = 2.0 * v1 - self.a; self.b = 2.0 * v2 - self.b; v1 * self.k }
}
#[derive(Default)]
struct Low { c: f32, y: f32 }
impl Low {
    fn new(f: f32) -> Self { let mut l = Low::default(); l.set(f); l }
    fn set(&mut self, f: f32) { self.c = 1.0 - (-TAU * f / SR).exp(); }
    fn run(&mut self, x: f32) -> f32 { self.y += self.c * (x - self.y); self.y }
}
/// Open-ended pipe: the wave travels, comes back upside down and loses its highs
struct Pipe { b: Vec<f32>, n: f32, i: usize, back: f32, lp: Low }
impl Pipe {
    fn new(seconds: f32, back: f32, damp: f32) -> Self { Pipe { b: vec![0.0; (SR * seconds).ceil() as usize + 2], n: SR * seconds, i: 0, back, lp: Low::new(damp) } }
    fn run(&mut self, x: f32) -> f32 {
        let len = self.b.len();
        let r = self.i as f32 - self.n + len as f32;
        let (j, f) = (r as usize, r.fract());
        let y = self.b[j % len] * (1.0 - f) + self.b[(j + 1) % len] * f;
        self.b[self.i] = x + self.lp.run(y) * self.back;
        self.i = (self.i + 1) % len;
        y
    }
}
struct Dice(i32);
impl Dice { fn roll(&mut self) -> f32 { self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223); self.0 as f32 / 2147483648.0 } }

// ---------- one car

/// What the physics tells the sound. The last three place it for the ear.
#[derive(Clone, Copy, Default)]
struct Params { rpm: f32, load: f32, throttle: f32, speed: f32, gear_hz: f32, skid: [f32; 2], slide: [f32; 2], loose: f32, roll: f32, scrape: f32, horn: f32, gain: f32, pan: f32, muffle: f32 }

const OFF: [f32; 4] = [0.0, 0.0035, -0.003, 0.002];
const GAIN: [f32; 4] = [1.0, 0.93, 1.05, 0.96];
const HEAD: [f32; 4] = [0.0021, 0.0024, 0.0023, 0.0026];
const HORN: [f32; 2] = [418.0, 522.0];

struct Cylinder { off: f32, amp: f32, last: f32, gain: f32, header: Pipe }
struct Side { road: Band, rumble: Low, rumble2: Low, grit: Band, wind: Low, wind2: Low, whistle: Band, gust: f32, dust: Band }
struct Squeal { ph: f32, ph2: f32, jit: f32, slow: f32, env: f32, f: f32, r: [Band; 3], n: Band, rough: Low }

struct CarSynth {
    p: Params, ph: f32, dice: Dice, cyl: [Cylinder; 4], pipe1: Pipe, pipe2: Pipe, muff: [Band; 4], muff_low: Low, muff_low2: Low, dc: Low, hiss: Band, intake: [Band; 3], in_noise: Band, block: [Band; 4],
    tick: f32, ex_low: Low, ex_band: Band, gear_ph: f32, pop: f32, sides: [Side; 2], sq: [Squeal; 2], sc: [Band; 6], sc_env: f32, horn_ph: [f32; 2], horn_b: Band, air: [Low; 2],
}

fn wrap(v: &mut f32, by: f32) -> f32 { *v += by; if *v >= 1.0 { *v -= 1.0; } *v }

impl CarSynth {
    fn new(seed: i32) -> Self {
        let side = |road: f32, grit: f32| Side { road: Band::new(road, 0.7), rumble: Low::new(110.0), rumble2: Low::new(160.0), grit: Band::new(grit, 1.1), wind: Low::new(500.0), wind2: Low::new(500.0), whistle: Band::new(1900.0, 3.0), gust: 0.0, dust: Band::new(700.0, 0.6) };
        CarSynth {
            p: default(), ph: 0.0, dice: Dice(seed),
            cyl: std::array::from_fn(|i| Cylinder { off: i as f32 / 4.0 + OFF[i], amp: 1.0, last: 0.0, gain: GAIN[i], header: Pipe::new(HEAD[i], -0.42, 3500.0) }),
            pipe1: Pipe::new(0.0061, -0.52, 1700.0), pipe2: Pipe::new(0.0113, -0.44, 1000.0),
            muff: [(92.0, 1.1), (205.0, 1.3), (430.0, 1.5), (880.0, 1.6)].map(|(f, q)| Band::new(f, q)), muff_low: Low::new(900.0), muff_low2: Low::new(1500.0), dc: Low::new(18.0), hiss: Band::new(1500.0, 0.7),
            intake: [(165.0, 1.6), (390.0, 2.2), (760.0, 2.6)].map(|(f, q)| Band::new(f, q)), in_noise: Band::new(950.0, 0.8),
            block: [(1050.0, 5.0), (1780.0, 6.0), (2650.0, 7.0), (4300.0, 6.0)].map(|(f, q)| Band::new(f, q)), tick: 0.0,
            ex_low: Low::new(260.0), ex_band: Band::new(620.0, 0.55), gear_ph: 0.0, pop: 0.0, sides: [side(850.0, 2600.0), side(930.0, 3100.0)],
            sq: [0.0, 1.0].map(|i| Squeal { ph: 0.0, ph2: 0.0, jit: 0.0, slow: 0.0, env: 0.0, f: 640.0, r: [Band::new(760.0 + i * 90.0, 5.0), Band::new(1520.0 + i * 170.0, 6.0), Band::new(2450.0 + i * 260.0, 6.0)], n: Band::new(1150.0, 1.2), rough: Low::new(90.0) }),
            sc: std::array::from_fn(|i| Band::new([540.0, 910.0, 1370.0, 2110.0, 2890.0, 3970.0][i], 9.0 + i as f32)), sc_env: 0.0, horn_ph: [0.0; 2], horn_b: Band::new(2100.0, 1.1), air: [Low::new(18000.0), Low::new(18000.0)],
        }
    }

    fn render(&mut self, t: &Params, out: &mut [[f32; 2]; BLOCK]) {
        let sm = 1.0 - (-1.0 / (SR * 0.012)).exp();
        let Self { p, dice, .. } = self;
        self.muff_low.set(1300.0 + 2300.0 * p.load + p.rpm * 0.25);
        self.muff_low2.set(2300.0 + 3600.0 * p.load);
        for s in &mut self.sides { let f = 160.0 + p.speed * 19.0; s.wind.set(f); s.wind2.set(f * 1.6); }
        for (i, s) in self.sq.iter_mut().enumerate() { s.f = (640.0 + i as f32 * 70.0) * (1.0 + 0.16 * (p.slide[i] / 14.0).min(1.0)); }
        for a in &mut self.air { a.set(p.muffle.clamp(900.0, 18000.0)); }
        let high = ((p.rpm - 2500.0) / 3500.0).clamp(0.0, 1.0);
        for o in out.iter_mut() {
            macro_rules! follow { ($($f:ident)*) => { $(p.$f += (t.$f - p.$f) * sm;)* } }
            follow!(rpm load throttle speed gear_hz loose roll scrape gain pan muffle);
            p.horn += (t.horn - p.horn) * sm * 3.0;
            for i in 0..2 { p.skid[i] += (t.skid[i] - p.skid[i]) * sm; p.slide[i] += (t.slide[i] - p.slide[i]) * sm; }
            let (w1, w2) = (dice.roll(), dice.roll());
            // ---------------- engine
            let mut eng = 0.0;
            if p.rpm > 20.0 {
                wrap(&mut self.ph, p.rpm / 120.0 / SR);
                let (mut col, mut suck, mut knock) = (0.0, 0.0, 0.0);
                for y in &mut self.cyl {
                    let mut a = self.ph - y.off;
                    a -= a.floor();
                    if a < y.last { y.amp = y.gain * (1.0 + dice.roll() * (0.05 + 0.10 * (1.0 - p.load))); } // a new cycle, never quite equal
                    y.last = a;
                    let force = (0.20 + 0.80 * p.load) * y.amp + 0.05;
                    let e = if a < 0.33 {
                        force * (a / 0.009).min(1.0) * (-a / (0.036 + 0.02 * high)).exp() + 0.20 * force * (PI * a / 0.33).sin() + w1 * 0.10 * force * p.load * (-a / 0.08).exp()
                    } else { 0.0 };
                    col += y.header.run(e);
                    let v = if a < 0.5 { a + 0.5 } else { a - 0.5 };
                    if v < 0.27 { suck -= (PI * v / 0.27).sin() * (0.25 + 0.75 * p.throttle) * y.amp; }
                    let f = if a < 0.74 { a + 0.26 } else { a - 0.74 };
                    if f < 0.02 { knock += y.amp * (0.25 + 0.75 * p.load) * (-f / 0.004).exp(); }
                }
                let g1 = self.pipe1.run(col);
                let g2 = self.pipe2.run(g1 + w2 * 0.02 * p.load * high);
                let x = self.muff_low.run(g2 * 0.55 + g1 * 0.45);
                let x = x - self.dc.run(x);
                let mut ex = self.muff_low2.run(x) * 0.55;
                for m in &mut self.muff { ex += m.run(x) * 0.55; }
                ex += self.hiss.run(w1 * x.abs()) * 0.5 * (0.2 + p.load);
                if p.throttle < 0.06 && p.rpm > 2600.0 && dice.roll() > 0.99993 { self.pop = 0.5 + 0.5 * dice.roll().abs(); } // small pops in the pipe when slowing down
                self.pop *= 0.996;
                ex += self.pop * w2 * 0.12;
                ex = (ex * 1.7).tanh() * 0.62;
                let flow = 0.15 + 0.85 * p.throttle;
                let mut it = 0.0;
                for m in &mut self.intake { it += m.run(suck); }
                it = it * 0.34 * flow + self.in_noise.run(w2 * suck.abs()) * 0.16 * flow * (0.3 + high);
                self.tick += p.rpm / 60.0 * 4.0 / SR;
                if self.tick >= 1.0 { self.tick -= 1.0; knock += 0.18 + 0.1 * dice.roll().abs(); }
                let mut me = 0.0;
                for m in &mut self.block { me += m.run(knock * (1.0 + w1 * 0.5)); }
                me *= 0.30 * (0.45 + 0.55 * high);
                let g = wrap(&mut self.gear_ph, p.gear_hz / SR);
                let whine = ((TAU * g).sin() + 0.4 * (TAU * 2.0 * g).sin()) * 0.010 * (0.3 + p.load.abs()) * (p.gear_hz / 300.0).min(1.0);
                eng = ex + it * 0.75 + me * 0.8 + whine;
                // small speakers drop the low notes; folding them over gives the overtones that the ear completes
                let low = self.ex_low.run(eng);
                let fold = self.ex_band.run(low.abs() * 1.6 + low.max(0.0));
                eng += fold * 2.2 + me * 0.5 * (1.0 - high);
                let quiet = 1.0 - (p.rpm / 4200.0).min(1.0);
                eng *= 1.05 + 1.35 * quiet * quiet;
            }
            // ---------------- tyres
            let v = p.speed;
            let (roll, loose) = ((v / 32.0).min(1.4).powf(1.55) * p.roll, p.loose * (v / 9.0).min(1.0));
            let mut sk = 0.0;
            for (s, q) in self.sq.iter_mut().enumerate() {
                let aim = p.skid[s];
                q.env += (aim - q.env) * if aim > q.env { 0.0012 } else { 0.0005 };
                if q.env < 0.002 { continue; }
                q.jit += (dice.roll() - q.jit) * 0.02;
                q.slow += (dice.roll() - q.slow) * 0.0009;
                let f = q.f * (1.0 + q.jit * 0.35 + q.slow * 1.4) * (0.90 + 0.16 * q.env);
                let (a, b) = (wrap(&mut q.ph, f / SR), wrap(&mut q.ph2, f * 1.013 / SR));
                // rubber sticks, then lets go: a skewed wave with a rough edge
                let saw = (if a < 0.82 { a / 0.82 } else { (1.0 - a) / 0.18 }) * 2.0 - 1.0;
                let saw2 = (if b < 0.8 { b / 0.8 } else { (1.0 - b) / 0.2 }) * 2.0 - 1.0;
                let src = (saw + 0.7 * saw2) * (1.0 + 2.2 * q.rough.run(dice.roll())) * (1.0 - p.loose);
                let y = q.r[0].run(src) * 0.55 + q.r[1].run(src) * 0.42 + q.r[2].run(src) * 0.22 + q.n.run(dice.roll()) * (0.42 + 0.6 * p.loose);
                sk += y * q.env * q.env * 0.34;
            }
            // ---------------- scraping and horn
            let mut sx = 0.0;
            if p.scrape > 0.004 {
                self.sc_env += ((if dice.roll().abs() > 0.6 { 1.0 } else { 0.25 }) - self.sc_env) * 0.004;
                let e = (w1 * 0.6 + if w2.abs() > 0.93 { w2 * 2.0 } else { 0.0 }) * p.scrape * self.sc_env;
                for m in &mut self.sc { sx += m.run(e) * 1.1; }
                sx = sx.tanh() * 0.6;
            }
            let mut hn = 0.0;
            if p.horn > 0.002 {
                for (ph, hz) in self.horn_ph.iter_mut().zip(HORN) { hn += (4.5 * (TAU * wrap(ph, hz / SR)).sin() + 1.2).tanh(); }
                hn = (self.horn_b.run(hn) * 0.8 + hn * 0.10) * p.horn * 0.30;
            }
            let mono = eng * 0.62 + sk + sx + hn;
            // ---------------- wind, road and gravel, different in each ear
            let wa = (v / 40.0).min(1.6).powf(2.1);
            for (c, s) in self.sides.iter_mut().enumerate() {
                let a = if c == 0 { w1 } else { w2 };
                s.gust += (dice.roll() - s.gust) * 0.00012;
                let mut y = s.road.run(a) * roll * 0.15 + s.rumble2.run(s.rumble.run(a)) * roll * 2.0;
                if loose > 0.01 {
                    let g = if dice.roll().abs() > 1.0 - 0.02 * (v / 14.0).min(1.0) { dice.roll() * 5.0 } else { 0.0 };
                    y += (s.grit.run(g) * 0.30 + s.dust.run(a) * 0.12) * loose;
                }
                y += s.wind2.run(s.wind.run(a)) * wa * 1.5 * (1.0 + s.gust * 14.0) + s.whistle.run(a) * wa * 0.018;
                let ear = 1.0 - (if c == 0 { p.pan } else { -p.pan }).max(0.0) * 0.7;
                o[c] += self.air[c].run(mono + y) * p.gain * ear;
            }
        }
        if !self.ph.is_finite() || !out[BLOCK - 1][0].is_finite() { *self = CarSynth::new(self.dice.0); out.fill([0.0; 2]); } // one broken number would silence the filters for good
    }
}

// ---------- crashes, made once at the start

struct Shot { o: Vec<f32>, r: u32 }
impl Shot {
    fn new(seconds: f32, seed: u32) -> Self { Shot { o: vec![0.0; (SR * seconds) as usize], r: seed } }
    fn roll(&mut self) -> f32 { self.r = self.r.wrapping_add(0x6D2B79F5); let mut t = (self.r ^ (self.r >> 15)).wrapping_mul(1 | self.r); t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t; (t ^ (t >> 14)) as f32 / 4294967296.0 }
    fn part(&mut self, at: f32, decay: f32) -> &mut [f32] { let a = ((at * SR) as usize).min(self.o.len()); let n = ((decay * 6.0 * SR) as usize).min(self.o.len() - a); &mut self.o[a..a + n] }
    fn mode(&mut self, at: f32, f: f32, decay: f32, amp: f32, ph: f32) {
        let (w, k, mut e) = (TAU * f / SR, (-1.0 / (decay * SR)).exp(), amp);
        for (i, o) in self.part(at, decay).iter_mut().enumerate() { *o += (w * i as f32 + ph).sin() * e * (i as f32 / 12.0).min(1.0); e *= k; }
    }
    fn burst(&mut self, at: f32, decay: f32, amp: f32, lo: f32, hi: f32) {
        let (k, c1, c2) = ((-1.0 / (decay * SR)).exp(), 1.0 - (-TAU * hi / SR).exp(), 1.0 - (-TAU * lo / SR).exp());
        let (mut e, mut l, mut h) = (amp, 0.0, 0.0);
        let n = self.part(at, decay).len();
        for i in 0..n { l += c1 * (self.roll() * 2.0 - 1.0 - l); h += c2 * (l - h); self.part(at, decay)[i] += (l - h) * e * (i as f32 / 8.0).min(1.0); e *= k; }
    }
    fn drop(&mut self, f0: f32, f1: f32, decay: f32, amp: f32) {
        let mut p = 0.0;
        for (i, o) in self.part(0.0, decay).iter_mut().enumerate() { let t = i as f32 / SR; p += TAU * (f1 + (f0 - f1) * (-t / 0.035).exp()) / SR; *o += p.sin() * amp * (-t / decay).exp() * (i as f32 / 20.0).min(1.0); }
    }
    fn glass(&mut self, at: f32, amount: f32, amp: f32) {
        self.burst(at, 0.012, amp * 1.6, 2500.0, 12000.0);
        for _ in 0..(90.0 * amount) as usize {
            let (t, f) = (at + 0.01 + self.roll().powf(2.2) * 1.1, 2600.0 + self.roll() * 7200.0);
            let a = amp * (0.05 + 0.22 * self.roll().powi(2)) * (-(t - at) * 1.6).exp();
            let (d1, m, d2) = (0.006 + self.roll() * 0.035, 1.47 + self.roll() * 0.3, 0.004 + self.roll() * 0.018);
            self.mode(t, f, d1, a, 0.0);
            self.mode(t, f * m, d2, a * 0.5, 0.0);
        }
    }
    fn finish(mut self, drive: f32, peak: f32) -> Vec<f32> {
        let (mut m, mut l) = (1e-9f32, 0.0);
        for o in &mut self.o { l += 0.003 * (*o - l); *o = ((*o - l * 0.2) * drive).tanh(); m = m.max(o.abs()); }
        let (f, n) = ((SR * 0.04) as usize, self.o.len());
        for (i, o) in self.o.iter_mut().enumerate() { *o *= peak / m; if i > n - f { *o *= (n - i) as f32 / f as f32; } }
        self.o
    }
}

/// power 0 to 1
fn crash(power: f32, seed: u32) -> Vec<f32> {
    let (mut s, long) = (Shot::new(0.7 + power * 1.5, seed * 7919 + 11), 0.05 + 0.30 * power);
    s.drop(150.0 - 50.0 * power, 58.0 - 16.0 * power, 0.05 + 0.09 * power, 1.1 + 0.9 * power);
    s.burst(0.0, 0.03 + 0.05 * power, 2.6, 40.0, 480.0);
    s.burst(0.0, 0.008, 1.2, 900.0, 7000.0);
    for _ in 0..(14.0 + 150.0 * power) as usize { // sheet metal folding: many short buckles, dense at first
        let t = s.roll().powf(1.9) * long * 1.9;
        let (a, b) = ((0.10 + 0.42 * s.roll().powi(2)) * (-t / long).exp(), 210.0 + 1500.0 * s.roll().powf(1.7));
        let (d, hi) = (0.004 + 0.012 * s.roll(), 2600.0 + 3000.0 * s.roll());
        s.burst(t, d, a * 1.5, 300.0, hi);
        for m in 0..4 { let m = m as f32; let (f, d, ph) = (b * (1.0 + m * (0.53 + 0.5 * s.roll())), (0.010 + 0.045 * s.roll()) / (1.0 + m * 0.4), s.roll() * TAU); s.mode(t, f, d, a * 0.45 / (1.0 + m), ph); }
    }
    for _ in 0..(6.0 + 10.0 * power) as usize { let (t, f, d, a, ph) = (s.roll() * 0.02, 180.0 + 2700.0 * s.roll().powf(1.5), 0.03 + 0.12 * s.roll() * (0.4 + power), 0.10 + 0.10 * s.roll(), s.roll() * TAU); s.mode(t, f, d, a, ph); }
    for _ in 0..(3.0 + 9.0 * power) as usize { let (t, d, a) = (s.roll() * long, 0.003 + 0.004 * s.roll(), 0.5 + 0.5 * s.roll()); s.burst(t, d, a, 1200.0, 9000.0); }
    if power > 0.45 { s.glass(0.02, (power - 0.3) * 1.1, 0.55); }
    let end = s.o.len() as f32 / SR - 0.6;
    for _ in 0..(power * 16.0) as usize { // parts falling back on the road
        let (t, f, a) = (0.35 + s.roll() * end, 500.0 + 3000.0 * s.roll(), 0.13 * s.roll() * power);
        let d = 0.02 + 0.04 * s.roll();
        s.mode(t, f, d, a, 0.0);
        s.mode(t, f * 1.62, 0.015, a * 0.6, 0.0);
        s.burst(t, 0.004, a * 2.0, 500.0, 5000.0);
    }
    s.finish(0.9 + 0.8 * power, 0.45 + 0.5 * power)
}

/// A shoe on asphalt: the heel, then the sole rolls off
fn step(n: u32) -> Vec<f32> {
    let mut s = Shot::new(0.4, n * 331 + 5);
    let (f, g) = (105.0 + s.roll() * 25.0, 0.10 + s.roll() * 0.03);
    s.drop(f, 48.0, 0.03, 0.42);
    s.burst(0.0, 0.020, 1.0, 60.0, 1700.0);
    s.burst(0.0, 0.016, 1.3, 480.0, 1000.0);
    s.burst(0.012, 0.012, 0.42, 1700.0, 3600.0);
    s.burst(g, 0.018, 0.5, 200.0, 1300.0);
    s.finish(1.0, 0.8)
}
/// A body on the ground
fn thud(n: u32) -> Vec<f32> {
    let mut s = Shot::new(0.7, n * 577 + 9);
    let f = 85.0 + s.roll() * 20.0;
    s.drop(f, 34.0, 0.07, 0.95);
    s.burst(0.0, 0.05, 1.2, 40.0, 900.0);
    s.burst(0.0, 0.04, 1.4, 380.0, 900.0);
    s.burst(0.02, 0.06, 0.4, 900.0, 2200.0);
    s.finish(1.2, 0.9)
}
/// The latch lets go, or the door falls shut
fn door(opens: bool) -> Vec<f32> {
    let mut s = Shot::new(0.6, 4242 + opens as u32);
    if opens {
        s.burst(0.0, 0.006, 1.6, 900.0, 5200.0);
        s.burst(0.05, 0.010, 1.1, 500.0, 3200.0);
        for (f, a) in [(310.0, 0.3), (740.0, 0.2), (1320.0, 0.12)] { s.mode(0.05, f, 0.03, a, 0.0); }
    } else {
        s.drop(128.0, 62.0, 0.075, 1.5);
        s.burst(0.0, 0.030, 1.6, 90.0, 1100.0);
        s.burst(0.004, 0.008, 0.9, 900.0, 4800.0);
        for (f, a) in [(176.0, 0.5), (395.0, 0.28), (860.0, 0.14)] { s.mode(0.0, f, 0.05, a, 0.0); }
        s.burst(0.045, 0.012, 0.35, 700.0, 3000.0);
    }
    s.finish(1.3, 0.85)
}

// ---------- everything together

#[derive(Default)]
struct Orders { cars: [Params; 4], crashes: Vec<(f32, f32)>, /// steps and the like: which one, loudness, side, how much faster it is played
    shots: Vec<(Noise, f32, f32, f32)>, volume: f32 }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Noise { Step, Thud, Open, Shut }

#[derive(Asset, TypePath, Clone)]
struct Mixer(Arc<Mutex<Orders>>);
struct Playing { orders: Arc<Mutex<Orders>>, cars: [CarSynth; 4], bank: Vec<Vec<f32>>, shots: Vec<(usize, f32, f32, f32, f32)>, echo: Vec<f32>, at: usize, block: [[f32; 2]; BLOCK], i: usize, volume: f32, loud: f32, turn: usize, step: usize }

impl Decodable for Mixer {
    type Decoder = Playing;
    fn decoder(&self) -> Playing {
        let bank = [0.08, 0.16, 0.22, 0.42, 0.5, 0.58, 0.9, 1.0, 1.0].iter().enumerate().map(|(i, p)| crash(*p, i as u32 + 1)).chain((0..4).map(step)).chain((0..3).map(thud)).chain([door(true), door(false)]).collect();
        Playing { orders: self.0.clone(), cars: [1, 2, 3, 4].map(|s| CarSynth::new(s * 12345)), bank, shots: Vec::new(), echo: vec![0.0; 16384], at: 0, block: [[0.0; 2]; BLOCK], i: BLOCK * 2, volume: 0.0, loud: 0.0, turn: 0, step: 0 }
    }
}

impl Playing {
    fn fill(&mut self) {
        let (cars, volume) = {
            let mut o = self.orders.lock().unwrap_or_else(|e| e.into_inner());
            for (power, pan) in o.crashes.drain(..) {
                self.turn = (self.turn + 1) % 3;
                let set = if power < 0.2 { 0 } else if power < 0.55 { 3 } else { 6 };
                if self.shots.len() < 12 { self.shots.push((set + self.turn, 0.0, 0.35 + 0.75 * power, pan, 1.0)); }
            }
            for (noise, loud, pan, fast) in o.shots.drain(..) {
                self.step = (self.step + 1) % 12;
                let n = match noise { Noise::Step => 9 + self.step % 4, Noise::Thud => 13 + self.step % 3, Noise::Open => 16, Noise::Shut => 17 };
                if self.shots.len() < 20 { self.shots.push((n, 0.0, loud, pan, fast)); }
            }
            (o.cars, o.volume)
        };
        self.block = [[0.0; 2]; BLOCK];
        for (c, p) in self.cars.iter_mut().zip(&cars) { if p.gain > 0.003 || c.p.gain > 0.003 { let mut own = [[0.0; 2]; BLOCK]; c.render(p, &mut own); for (o, w) in self.block.iter_mut().zip(own) { o[0] += w[0]; o[1] += w[1]; } } }
        for s in &mut self.shots {
            let b = &self.bank[s.0];
            for o in &mut self.block {
                let j = s.1 as usize;
                let Some(v) = b.get(j) else { break };
                let v = (v + (b.get(j + 1).unwrap_or(&0.0) - v) * s.1.fract()) * s.2;
                o[0] += v * (1.0 - s.3.max(0.0) * 0.7);
                o[1] += v * (1.0 + s.3.min(0.0) * 0.7);
                s.1 += s.4;
            }
        }
        self.shots.retain(|s| (s.1 as usize) < self.bank[s.0].len());
        let n = self.echo.len();
        for o in &mut self.block { // a few hard echoes of the houses, then gentle limiting
            let e = |ms: f32| self.echo[(self.at + n - (ms * 48.0) as usize) % n];
            let (l, r) = (e(23.0) * 0.5 - e(61.0) * 0.4 + e(127.0) * 0.3, e(31.0) * 0.5 - e(79.0) * 0.4 + e(149.0) * 0.3);
            self.echo[self.at] = (o[0] + o[1]) * 0.5 + (e(97.0) + e(171.0)) * 0.18;
            self.at = (self.at + 1) % n;
            self.volume += (volume - self.volume) * 0.0004;
            let (a, b) = (o[0] + l * 0.13, o[1] + r * 0.13);
            let peak = a.abs().max(b.abs());
            self.loud += (peak - self.loud) * if peak > self.loud { 0.005 } else { 0.0001 };
            let g = self.volume / (1.0 + (self.loud - 0.35).max(0.0) * 1.3);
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

#[derive(Resource)]
struct Sound(Arc<Mutex<Orders>>);

pub struct SoundPlugin;
impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        let orders = Arc::new(Mutex::new(Orders::default()));
        app.add_audio_source::<Mixer>().insert_resource(Sound(orders.clone()))
            .add_systems(Startup, move |mut commands: Commands, mut all: ResMut<Assets<Mixer>>| { commands.spawn(AudioPlayer(all.add(Mixer(orders.clone())))); })
            .add_systems(PostUpdate, listen.after(People::After));
    }
}

fn listen(sound: Res<Sound>, mode: Res<State<Mode>>, paused: Res<Paused>, settings: Res<Settings>, me: Option<Res<Me>>, eye: Res<Eye>, camera: Query<&Transform, With<Camera3d>>, mut cars: Query<(Entity, &Ride, Option<&mut Mine>)>, mut told: MessageReader<Happened>, mut dice: Local<u32>) {
    let mut o = sound.0.lock().unwrap_or_else(|e| e.into_inner());
    o.volume = if *mode.get() == Mode::Playing { settings.volume as f32 / 100.0 * if paused.0 { 0.25 } else { 1.0 } } else { 0.0 };
    let (Some(me), Ok(cam)) = (me, camera.single()) else { told.clear(); o.cars = default(); return };
    let place = |at: Vec3| { // loudness, side and dullness of a sound at some distance
        let d = (at.distance(eye.0) - 5.0).max(0.0);
        let side = (at - eye.0).normalize_or_zero().dot(*cam.right());
        (1.0 / (1.0 + d / 9.0), side * (d / 10.0).min(1.0), 18000.0 / (1.0 + d / 35.0))
    };
    o.cars[0] = Params::default();
    let mut near: Vec<(f32, Params)> = Vec::new();
    for (e, r, mine) in &mut cars {
        let at = r.vehicle.place.as_vec3();
        let speed = r.vehicle.speed.length();
        let (gain, pan, muffle) = place(at + Vec3::Y);
        let on = (r.rpm > 0.0) as u8 as f32;
        let mut p = Params { rpm: r.rpm.max(700.0), load: r.load, throttle: r.load, speed, gear_hz: speed * 24.0, roll: 1.0, gain: gain * on.max((speed / 3.0).min(1.0) * 0.5), pan, muffle, ..default() };
        if let Some(mut m) = mine {
            for dv in m.crash.drain(..) { if dv > 0.5 { o.crashes.push(((dv / 11.0).min(1.0), pan)); } }
            let car = &m.car;
            let (mut skid, mut slide, mut loose) = ([0f32; 2], [0f32; 2], 0.0);
            for w in &car.wheels {
                let a = !w.front as usize;
                if !w.contact { continue; }
                if matches!(w.surface, Surface::Dirt | Surface::Grass) { loose += 0.25; }
                let s = ((w.slip - 0.92) * 1.5).clamp(0.0, 1.0) * ((w.slip_speed - 0.7) / 3.2).clamp(0.0, 1.0) * (w.load / 2200.0).clamp(0.0, 1.2);
                skid[a] = skid[a].max(s.min(1.0) as f32);
                slide[a] = slide[a].max(w.slip_speed as f32);
            }
            p = Params { throttle: car.throttle as f32, gear_hz: car.speed().abs() as f32 * 24.0 * if car.gear < 0 { 1.8 } else { 1.0 }, skid, slide, loose, roll: car.grounded as f32 / 4.0, scrape: if car.scrape > 0.05 { car.scrape as f32 } else { 0.0 }, horn: r.horn as u8 as f32, ..p };
        }
        if me.rides == Some(e) { o.cars[0] = p; } else { near.push((at.distance_squared(eye.0), p)); }
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    for i in 0..3 { o.cars[i + 1] = near.get(i).map_or(Params::default(), |n| n.1); }
    for h in told.read() {
        *dice = dice.wrapping_mul(1_103_515_245).wrapping_add(12345);
        let any = 0.92 + (*dice >> 16) as f32 / 65536.0 * 0.16;
        let (gain, pan, _) = place(h.at);
        let (noise, loud) = match h.what {
            Event::Foot(v) => (Noise::Step, (0.16 + v * 0.12).min(1.0) * 0.32),
            Event::Thud(v) => (Noise::Thud, (v / 9.0).min(1.0) * 0.9),
            Event::Door(open) => (if open { Noise::Open } else { Noise::Shut }, 0.55),
            _ => continue,
        };
        if gain > 0.06 && o.shots.len() < 16 { o.shots.push((noise, loud * gain, pan, any)); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_is_heard_and_stays_whole() {
        let mut c = CarSynth::new(1);
        let run = |c: &mut CarSynth, p: Params| { let (mut sum, mut top) = (0.0f32, 0.0f32); for _ in 0..300 { let mut o = [[0.0; 2]; BLOCK]; c.render(&p, &mut o); for v in o { assert!(v[0].is_finite()); sum += v[0] * v[0]; top = top.max(v[0].abs()); } } ((sum / (300 * BLOCK) as f32).sqrt(), top) };
        let idle = Params { rpm: 780.0, load: 0.1, gain: 1.0, muffle: 18000.0, roll: 1.0, ..default() };
        let (quiet, _) = run(&mut c, idle);
        let (loud, top) = run(&mut c, Params { rpm: 5200.0, load: 1.0, throttle: 1.0, speed: 25.0, skid: [0.8; 2], horn: 1.0, ..idle });
        assert!(quiet > 0.01 && loud > quiet * 1.2 && top < 4.0, "{quiet} {loud} {top}");
    }

    #[test]
    fn crashes_end_quietly() {
        for (i, p) in [0.1, 0.5, 1.0].iter().enumerate() { let c = crash(*p, i as u32 + 1); assert!(c.iter().all(|v| v.abs() <= 1.0) && c.last().unwrap().abs() < 0.01); }
    }
}
