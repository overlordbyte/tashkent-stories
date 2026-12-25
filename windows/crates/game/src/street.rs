//! The city around the player, all of it made by code after the sounds in `vibe.js` of the browser game: distant traffic by the hour, birds by day, crickets at night near trees,
//! wind high up, rain on the street, on a roof overhead and on the roof of the car, thunder after a flash, now and then a horn or a dog a few streets away.
//! `listen` tells how much of each there is, the sound card's thread makes it, slowly gliding from one to the other. What is not heard costs nothing.

use crate::car::{Mine, Paused};
use crate::city::{Eye, Town};
use crate::day::Day;
use crate::metro;
use crate::missions::hud::Show;
use crate::people::{Person, body::Mode as Body, hero::Me};
use crate::synth::{BLOCK, SR as RATE};
use crate::ui::{Cover, Mode, Settings};
use crate::view::{Bench, Chase};
use rodio::{ChannelCount, SampleRate, Source};
use bevy::prelude::*;
use shared::physics::World as _;
use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SR: f32 = RATE as f32;

#[derive(Clone)]
struct Noise(u32);
impl Noise {
    fn new(seed: u32) -> Noise { Noise(seed.wrapping_mul(0x9E37_79B1) | 1) }
    /// -1 to 1
    fn next(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; self.0 as i32 as f32 / 2147483648.0 }
    /// 0 to 1
    fn roll(&mut self) -> f32 { self.next(); self.0 as f32 / 4294967296.0 }
}
/// Low and band pass in one (state variable filter); good up to an eighth of the samples a second
#[derive(Clone, Copy)]
struct Svf { k: f32, damp: f32, low: f32, band: f32 }
impl Svf {
    fn new(f: f32, q: f32) -> Svf { let mut s = Svf { k: 0.0, damp: 1.0 / q, low: 0.0, band: 0.0 }; s.set(f, 48000.0); s }
    fn set(&mut self, f: f32, rate: f32) { self.k = 2.0 * (std::f32::consts::PI * f / rate).sin(); }
    /// low, band
    #[inline] fn run(&mut self, x: f32) -> [f32; 2] { self.low += self.k * self.band; let high = x - self.low - self.band * self.damp; self.band += self.k * high; [self.low, self.band * self.damp] }
}

/// How much there is of everything, 0 to 1
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Scene { all: f32, traffic: f32, birds: f32, crickets: f32, wind: f32, /// on the street, on something overhead, on the car
    rain: f32, roof: f32, car: f32, /// 1: from inside a car everything else is dull
    shut: f32 }
#[derive(Default)]
struct Orders { scene: Scene, /// how near each flash was, 0 to 1
    flashes: Vec<f32> }

/// Between the hours of the day, in a straight line
fn by_hour(table: &[(f32, f32)], hour: f32) -> f32 {
    let i = table.iter().rposition(|t| t.0 <= hour).unwrap_or(0).min(table.len() - 2);
    let (a, b) = (table[i], table[i + 1]);
    a.1 + (b.1 - a.1) * ((hour - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
}
/// Two rush hours, and the quiet before dawn
fn traffic(hour: f32) -> f32 { by_hour(&[(0.0, 0.36), (3.0, 0.2), (5.5, 0.32), (8.3, 1.0), (11.0, 0.78), (15.0, 0.8), (18.2, 1.0), (21.0, 0.68), (24.0, 0.36)], hour) }
/// Loudest at first light, silent in the dark
fn birds(hour: f32) -> f32 { by_hour(&[(0.0, 0.0), (4.7, 0.0), (5.6, 1.0), (8.5, 0.85), (12.0, 0.42), (16.0, 0.5), (18.6, 0.8), (19.6, 0.0), (24.0, 0.0)], hour) }
fn crickets(hour: f32) -> f32 { by_hour(&[(0.0, 1.0), (3.5, 0.8), (5.2, 0.0), (19.3, 0.0), (20.6, 1.0), (24.0, 1.0)], hour) }

// ---------- the sound card's side

#[derive(Clone, Copy, PartialEq)]
enum Wave { Pure, /// like a voice or a horn, rounded off at this many Hz
    Saw(f32) }
/// A short tone that glides from one pitch to another: a chirp, a coo, a horn, a bark
struct Call { wait: usize, i: usize, long: usize, f: f32, by: f32, phase: f32, loud: f32, pan: [f32; 2], wave: Wave, low: [f32; 2] }
impl Call {
    fn new(at: f32, f0: f32, f1: f32, long: f32, loud: f32, pan: f32, wave: Wave) -> Call {
        let n = (long * SR) as usize;
        let a = (pan + 1.0) * TAU / 8.0;
        Call { wait: (at * SR) as usize, i: 0, long: n, f: f0, by: (f1 / f0).powf(1.0 / n as f32), phase: 0.0, loud, pan: [a.cos(), a.sin()], wave, low: [0.0; 2] }
    }
    fn add(&mut self, out: &mut [[f32; 2]; BLOCK]) {
        let from = self.wait.min(BLOCK);
        self.wait -= from;
        let (up, hold) = ((0.03 * SR).min(self.long as f32 / 3.0), self.long as f32 * 0.6);
        for o in &mut out[from..] {
            if self.i >= self.long { return; }
            let t = self.i as f32;
            let e = if t < up { t / up } else if t < hold { 1.0 } else { let u = (self.long as f32 - t) / (self.long as f32 - hold); u * u };
            self.i += 1;
            self.f *= self.by;
            self.phase = (self.phase + self.f / SR).fract();
            let v = match self.wave { Wave::Pure => (self.phase * TAU).sin(), Wave::Saw(hz) => { let k = TAU * hz / SR; self.low[0] += (self.phase * 2.0 - 1.0 - self.low[0]) * k; self.low[1] += (self.low[0] - self.low[1]) * k; self.low[1] } } * e * self.loud;
            o[0] += v * self.pan[0];
            o[1] += v * self.pan[1];
        }
    }
}

/// Thunder on its way: seconds since it is heard, below zero while the sound still travels
struct Boom { t: f32, near: f32, low: [Svf; 2], roll: f32, aim: f32 }
/// Crickets of one side
struct Cricket { f: f32, phase: f32, t: f32, every: f32 }

struct Playing {
    orders: Arc<Mutex<Orders>>, now: Scene, dice: Noise, roar: [Svf; 2], hum: [Svf; 2], gust: [Svf; 2], air: [Svf; 2], hiss: [Svf; 2], soft: [f32; 2], patter: [Svf; 2], tin: [Svf; 2], drip: [Svf; 3], drum: Svf, swell: [[f32; 2]; 3], pass: (f32, f32, f32, Svf),
    crickets: [Cricket; 2], calls: Vec<Call>, booms: Vec<Boom>, next: f32, dull: [[f32; 2]; 2], echo: Vec<f32>, at: usize, block: [[f32; 2]; BLOCK], n: usize,
}
fn glide(a: f32, b: f32) -> impl Fn(usize) -> f32 { move |i| a + (b - a) * i as f32 / BLOCK as f32 }

impl Playing {
    fn new(orders: Arc<Mutex<Orders>>) -> Playing {
        let two = |f: f32, q: f32| [Svf::new(f, q), Svf::new(f * 1.06, q)];
        let cricket = |f: f32, every: f32| Cricket { f, phase: 0.0, t: 0.0, every };
        Playing { orders, now: default(), dice: Noise::new(2025), roar: two(210.0, 0.6), hum: two(520.0, 0.6), gust: two(360.0, 0.8), air: two(1100.0, 0.8), hiss: two(2300.0, 0.7), soft: [0.0; 2], patter: two(1150.0, 0.6), tin: two(620.0, 0.7), drip: [900.0, 1450.0, 2300.0].map(|f| Svf::new(f, 7.0)), drum: Svf::new(430.0, 0.8),
            swell: [[0.5; 2]; 3], pass: (0.0, 1.0, 0.0, Svf::new(500.0, 0.7)), crickets: [cricket(4350.0, 0.44), cricket(4720.0, 0.53)], calls: Vec::with_capacity(32), booms: Vec::new(), next: 2.0, dull: default(), echo: vec![0.0; 16384], at: 0, block: [[0.0; 2]; BLOCK], n: BLOCK * 2 }
    }

    fn fill(&mut self) {
        let (to, flashes) = { let mut o = self.orders.lock().unwrap_or_else(|e| e.into_inner()); (o.scene, std::mem::take(&mut o.flashes)) };
        let dt = BLOCK as f32 / SR;
        self.block = [[0.0; 2]; BLOCK];
        for near in flashes { // 0.3 s for lightning over the next houses, 6 s for the edge of the city
            if self.booms.len() < 3 { self.booms.push(Boom { t: -(0.3 + (1.0 - near) * 5.7), near, low: [Svf::new(200.0, 0.6), Svf::new(200.0, 0.6)], roll: 0.5, aim: 1.0 }); }
        }
        let was = self.now;
        let ease = |a: f32, b: f32, seconds: f32| { let v = a + (b - a) * (dt / seconds); if (v - b).abs() < 1e-4 { b } else { v } };
        self.now = Scene { all: ease(was.all, to.all, 0.25), traffic: ease(was.traffic, to.traffic, 1.5), birds: ease(was.birds, to.birds, 1.0), crickets: ease(was.crickets, to.crickets, 1.2), wind: ease(was.wind, to.wind, 1.2), rain: ease(was.rain, to.rain, 0.35), roof: ease(was.roof, to.roof, 0.35), car: ease(was.car, to.car, 0.35), shut: ease(was.shut, to.shut, 0.3) };
        let now = self.now;
        if now.all == 0.0 && was.all == 0.0 { self.calls.clear(); for b in &mut self.booms { b.t += dt; } self.booms.retain(|b| b.t < 9.0); return; }

        // slow breathing of the city, the wind and the rain, different in each ear
        for s in &mut self.swell { for v in s { *v = (*v + self.dice.next() * 0.012 + (0.5 - *v) * 0.0012).clamp(0.0, 1.0); } }
        let mut noise = [[0.0f32; BLOCK]; 2];
        for c in &mut noise { for v in c { *v = self.dice.next(); } }

        if was.traffic + now.traffic > 0.0 {
            let g = glide(was.traffic, now.traffic);
            // a single car somewhere, from one side to the other
            let (t, long, side, f) = &mut self.pass;
            *t += dt;
            if *t > *long { let r = self.dice.roll(); (*t, *long, *side) = (0.0, 4.0 + 7.0 * r / now.traffic.max(0.2), if self.dice.next() > 0.0 { 1.0 } else { -1.0 }); f.set(380.0 + 320.0 * self.dice.roll(), SR); }
            let u = (*t / 5.0).min(1.0);
            let (rush, pan) = ((u * std::f32::consts::PI).sin().powi(2) * 0.11, *side * (u * 1.6 - 0.8));
            for c in 0..2 {
                let (deep, mid) = (0.48 * (0.55 + 0.9 * self.swell[0][c]), 0.07 * (0.5 + self.swell[0][1 - c]));
                for (i, (o, w)) in self.block.iter_mut().zip(noise[c]).enumerate() { o[c] += (self.roar[c].run(w)[0] * deep + self.hum[c].run(w)[1] * mid) * g(i); }
            }
            if rush > 1e-4 { for (i, (o, w)) in self.block.iter_mut().zip(noise[0]).enumerate() { let v = f.run(w)[1] * rush * g(i); o[0] += v * (1.0 - pan); o[1] += v * (1.0 + pan); } }
        }
        if was.wind + now.wind > 0.0 {
            let g = glide(was.wind, now.wind);
            for c in 0..2 {
                let s = self.swell[1][c];
                self.gust[c].set(240.0 + 420.0 * s, SR);
                for (i, (o, w)) in self.block.iter_mut().zip(noise[1 - c]).enumerate() { o[c] += (self.gust[c].run(w)[0] * 0.5 * (0.15 + s * s * 1.5) + self.air[c].run(w)[1] * 0.05 * s * s) * g(i); }
            }
        }
        if was.rain + now.rain > 0.0 { // the hiss of all the drops together, and those close by on the asphalt
            let g = glide(was.rain, now.rain);
            for c in 0..2 {
                let k = 0.095 * (0.8 + 0.4 * self.swell[2][c]);
                for (i, (o, w)) in self.block.iter_mut().zip(noise[c]).enumerate() { let low = self.hiss[c].run(w)[0]; self.soft[c] += (w - low - self.soft[c]) * 0.55; o[c] += (self.soft[c] * k + self.patter[c].run(w)[1] * 0.045) * g(i); }
            }
        }
        if was.roof + now.roof > 0.0 { // dull and wide from outside, and single drops that fall from the edge
            let g = glide(was.roof, now.roof);
            for c in 0..2 { for (i, (o, w)) in self.block.iter_mut().zip(noise[c]).enumerate() { o[c] += self.tin[c].run(w)[0] * 0.12 * g(i); } }
            if self.dice.roll() < 0.012 * now.roof && self.calls.len() < 28 { let (f, pan) = (1100.0 + 1500.0 * self.dice.roll(), self.dice.next() * 0.8); self.calls.push(Call::new(0.0, f, f * 1.5, 0.035, 0.02 + 0.03 * self.dice.roll(), pan, Wave::Pure)); }
        }
        if was.car + now.car > 0.0 { // drops drum on sheet metal over the head
            let g = glide(was.car, now.car);
            let often = 0.0035 * now.car;
            for (i, o) in self.block.iter_mut().enumerate() {
                let hit = if self.dice.roll() < often { let r = self.dice.next(); r * r * r * 5.5 } else { 0.0 };
                let [a, b, d] = &mut self.drip;
                let (a, b, d) = (a.run(hit)[1], b.run(hit)[1], d.run(hit)[1]);
                let bed = self.drum.run(noise[0][i])[1] * 0.13;
                let (l, r) = (a + b * 0.4 + d * 0.5, a * 0.5 + b + d * 0.3);
                o[0] += (l * 0.5 + bed) * g(i);
                o[1] += (r * 0.5 + bed) * g(i);
            }
        }
        if was.crickets + now.crickets > 0.0 {
            let g = glide(was.crickets, now.crickets);
            for (c, k) in self.crickets.iter_mut().enumerate() {
                for (i, o) in self.block.iter_mut().enumerate() {
                    k.t += 1.0 / SR;
                    if k.t > k.every { k.t = 0.0; k.every = (0.36 + 0.3 * self.dice.roll()) * if self.dice.roll() > 0.93 { 4.0 } else { 1.0 }; }
                    // three strokes of the wings
                    let u = k.t / 0.034;
                    if u >= 3.0 { continue; }
                    k.phase = (k.phase + k.f / SR).fract();
                    let v = (k.phase * TAU).sin() * (u.fract() * std::f32::consts::PI).sin().powi(2) * 0.014 * g(i);
                    o[c] += v;
                    o[1 - c] += v * 0.35;
                }
            }
        }

        self.next -= dt;
        if self.next < 0.0 { self.call(now); }
        let mut far = [[0.0f32; 2]; BLOCK];
        for c in &mut self.calls { c.add(&mut far); }
        self.calls.retain(|c| c.i < c.long);
        for b in &mut self.booms { b.add(dt, &noise, &mut self.dice, &mut far); }
        self.booms.retain(|b| b.t < 9.0);

        // what is far away comes back from the houses; a car shuts most of it out
        let (level, shut) = (glide(was.all, now.all), now.shut);
        let k = 1.0 - (-TAU * (18000.0 * (1.0 - shut) + 1300.0 * shut) / SR).exp();
        let n = self.echo.len();
        for (i, (o, f)) in self.block.iter_mut().zip(far).enumerate() {
            let e = |ms: f32| self.echo[(self.at + n - (ms * 48.0) as usize) % n];
            let back = [e(83.0) * 0.32 + e(197.0) * 0.2, e(109.0) * 0.32 + e(231.0) * 0.2];
            self.echo[self.at] = (f[0] + f[1]) * 0.5 + e(271.0) * 0.3;
            self.at = (self.at + 1) % n;
            for c in 0..2 {
                let [a, b] = &mut self.dull[c];
                let v = o[c] + f[c] + back[c];
                *a += (v - *a) * k;
                *b += (*a - *b) * k;
                o[c] = (*b * level(i)).tanh();
            }
        }
    }

    /// Birds by day; a horn or a dog a few streets away
    fn call(&mut self, s: Scene) {
        self.next = 0.7 + self.dice.roll() * 3.0;
        if self.calls.len() > 10 { return; }
        let d = &mut self.dice;
        let (pan, r, loud) = (d.next() * 0.85, d.roll(), 0.4 + 0.6 * d.roll());
        let calls = &mut self.calls;
        if d.roll() < s.birds {
            if r < 0.62 { // sparrows
                let n = 2 + (d.roll() * 6.0) as usize;
                for i in 0..n { calls.push(Call::new(i as f32 * (0.11 + d.roll() * 0.06), 2600.0 + d.roll() * 1500.0, 3300.0 + d.roll() * 1200.0, 0.05 + 0.04 * d.roll(), 0.016 * loud, pan, Wave::Pure)); }
            } else if r < 0.84 { // a myna: two or three turns, up and down
                let f = 1500.0 + d.roll() * 700.0;
                for i in 0..2 + (d.roll() * 2.0) as usize { let t = i as f32 * 0.34; calls.push(Call::new(t, f, f * 1.45, 0.14, 0.014 * loud, pan, Wave::Pure)); calls.push(Call::new(t + 0.15, f * 1.5, f * 0.9, 0.12, 0.012 * loud, pan, Wave::Pure)); }
            } else { // the laughing dove of every Tashkent yard: ku-ku-kuu-ku-ku
                let f = 510.0 + d.roll() * 60.0;
                for (t, up, long) in [(0.0, 1.0, 0.13), (0.2, 1.05, 0.13), (0.42, 1.16, 0.26), (0.78, 1.05, 0.14), (1.0, 0.98, 0.17)] { calls.push(Call::new(t, f * up, f * up * 0.96, long, 0.026 * loud, pan, Wave::Pure)); }
            }
        } else if r < 0.05 * s.traffic { // a horn
            for i in 0..1 + (d.roll() * 2.0) as usize { let long = 0.2 + d.roll() * 0.2; for f in [392.0, 494.0] { calls.push(Call::new(i as f32 * 0.36, f, f * 0.995, long, 0.028 * loud, pan, Wave::Saw(700.0))); } }
        } else if s.crickets > 0.0 && r > 0.95 { // a dog
            for i in 0..2 + (d.roll() * 3.0) as usize { calls.push(Call::new(i as f32 * 0.36 + d.roll() * 0.05, 520.0, 270.0, 0.12, 0.05 * loud, pan, Wave::Saw(900.0))); }
        }
    }
}

impl Boom {
    fn add(&mut self, dt: f32, noise: &[[f32; BLOCK]; 2], dice: &mut Noise, out: &mut [[f32; 2]; BLOCK]) {
        let (from, near) = (self.t, self.near);
        self.t += dt;
        if self.t <= 0.0 { return; }
        let t = self.t;
        // rolls on in waves; the farther, the longer, the lower and the later it swells
        if dice.roll() < dt * 5.0 { self.aim = 0.25 + dice.roll() * 1.1; }
        self.roll += (self.aim - self.roll) * dt * 5.0;
        let (up, long) = (0.05 + 0.5 * (1.0 - near), 1.3 + 0.9 * (1.0 - near));
        let e = (t / up).min(1.0) * (-(t - up).max(0.0) / long).exp() * ((8.8 - t) / 1.0).clamp(0.0, 1.0);
        let k = e * self.roll * (1.5 + 2.0 * near * near);
        let hz = (90.0 + 520.0 * near * near) * (-t * 0.55).exp() + 55.0;
        // the sky tears right overhead
        let crack = ((near - 0.6) / 0.4).max(0.0) * 0.45;
        for c in 0..2 {
            self.low[c].set(hz * if c == 0 { 1.0 } else { 1.1 }, SR);
            for (i, (o, w)) in out.iter_mut().zip(noise[c]).enumerate() {
                let s = from + i as f32 / SR;
                if s < 0.0 { continue; }
                o[c] += self.low[c].run(w)[0] * k * 1.7 + if crack > 0.0 && s < 0.7 { w * crack * (s / 0.004).min(1.0) * ((-s / 0.03).exp() + 0.3 * (-s / 0.14).exp() * self.roll) } else { 0.0 };
            }
        }
    }
}

impl Iterator for Playing {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.n >= BLOCK * 2 { self.fill(); self.n = 0; }
        let v = self.block[self.n / 2][self.n % 2];
        self.n += 1;
        Some(v)
    }
}
impl Source for Playing {
    fn current_span_len(&self) -> Option<usize> { None }
    fn channels(&self) -> ChannelCount { ChannelCount::new(2).unwrap() }
    fn sample_rate(&self) -> SampleRate { SampleRate::new(RATE as u32).unwrap() }
    fn total_duration(&self) -> Option<Duration> { None }
}

// ---------- the game's side

#[derive(Resource)]
struct Street(Arc<Mutex<Orders>>);

pub fn plugin(app: &mut App) {
    let orders = Arc::new(Mutex::new(Orders::default()));
    let mine = orders.clone();
    app.world_mut().get_resource_or_init::<crate::speaker::Speaker>().always(move || Playing::new(mine.clone()));
    app.insert_resource(Street(orders))
        .add_systems(PostUpdate, listen);
}

/// What is heard at this moment; foley.rs adds birds in the trees close by. `trees`, `high`, `roof` 0 to 1; `inn`: 0 on foot, 0.45 behind the own car, 1 inside it
fn scene(hour: f32, rain: f32, trees: f32, high: f32, roof: f32, inn: f32, speed: f32) -> Scene {
    let calm = (1.0 - rain * 4.0).clamp(0.0, 1.0) / (1.0 + speed / 9.0) * (1.0 - 0.7 * inn);
    Scene {
        all: 1.0, traffic: traffic(hour) * (1.0 - 0.35 * inn), birds: birds(hour) * 0.5 * (0.18 + 0.82 * trees) * calm * (1.0 - high * 0.7), crickets: crickets(hour) * trees * calm * (1.0 - high),
        wind: (high + rain * 0.18) * (1.0 - 0.7 * inn), rain: rain * (1.0 - roof) * (1.0 - 0.72 * inn), roof: rain * roof * (1.0 - 0.6 * inn), car: rain * inn * (1.0 - roof), shut: ((inn - 0.45) / 0.55).max(0.0) * 0.85,
    }
}

fn listen(street: Res<Street>, time: Res<Time>, day: Res<Day>, mode: Res<State<Mode>>, (paused, cover, bench, settings, chase, show): (Res<Paused>, Res<Cover>, Res<Bench>, Res<Settings>, Res<Chase>, Res<Show>), eye: Res<Eye>, town: Option<Res<Town>>, me: Option<Res<Me>>, people: Query<&Person>, cars: Query<&Mine>, mut was: Local<(u32, f32, f32, f32)>) {
    let (Some(town), p) = (town, eye.0) else { return };
    let (flashes, wait, trees, roof) = &mut *was;
    *wait -= time.delta_secs();
    if *wait < 0.0 { // the surroundings change slowly
        *wait = 0.25;
        let (i, j) = ((p.x / 40.0).floor() as i32, (p.z / 40.0).floor() as i32);
        let n: u32 = (-1..=1).flat_map(|a| (-1..=1).map(move |b| (i + a, j + b))).filter_map(|k| town.trees.get(&k)).map(|n| *n as u32).sum();
        *trees = (n as f32 / 30.0).min(1.0);
        *roof = (town.city.height_at(p.x as f64, p.z as f64, 40.0) as f32 > p.y + 1.0) as u8 as f32;
    }
    let under = if p.y < metro::GARAGE as f32 { 1.0 } else { metro::depth(p.y) };
    let on = *mode.get() == Mode::Playing && !paused.0 && !cover.0 && !bench.on;
    let ride = me.as_ref().filter(|m| people.get(m.hero).is_ok_and(|q| q.body.mode == Body::Seat)).and_then(|m| m.rides);
    let speed = ride.and_then(|e| cars.get(e).ok()).map_or(0.0, |m| m.car.speed().abs() as f32);
    let high = ((p.y - 9.0) / 50.0).clamp(0.0, 1.0);
    let mut s = scene(day.hour as f32, day.rain, *trees, high, *roof, if ride.is_none() { 0.0 } else if chase.inside() { 1.0 } else { 0.45 }, speed);
    s.all = if on { settings.volume as f32 * settings.effects as f32 / 1e4 * (1.0 - under) * if show.talk.is_some() { 0.5 } else { 1.0 } } else { 0.0 };
    let mut o = street.0.lock().unwrap_or_else(|e| e.into_inner());
    o.scene = s;
    if day.flashes != *flashes { if on && *flashes < day.flashes && o.flashes.len() < 3 { o.flashes.push(day.near); } *flashes = day.flashes; }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loudness(name: &str, all: &[[f32; 2]]) -> (f32, f32, f32) {
        assert!(all.iter().flatten().all(|v| v.is_finite() && v.abs() <= 1.0), "{name}");
        let power = all.iter().flatten().map(|v| (*v as f64).powi(2)).sum::<f64>() / all.len() as f64 / 2.0;
        let peak = all.iter().flatten().fold(0.0f32, |a, v| a.max(v.abs()));
        let bright = all.windows(2).filter(|w| w[0][0] * w[1][0] < 0.0).count() as f32 / all.len() as f32 * 24000.0;
        let db = 10.0 * power.max(1e-12).log10() as f32;
        println!("{name:<28} {db:>6.1} dB   peak {peak:.3}   {bright:>6.0} Hz");
        (db, peak, bright)
    }
    /// With RADIO_WAV=folder the sound is written there, to be looked at or listened to
    fn keep(name: &str, all: &[[f32; 2]]) {
        let Some(dir) = std::env::var_os("RADIO_WAV") else { return };
        let n = all.len() as u32 * 4;
        let mut b = Vec::with_capacity(n as usize + 44);
        for part in [&b"RIFF"[..], &(n + 36).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &1u16.to_le_bytes(), &2u16.to_le_bytes(), &48000u32.to_le_bytes(), &192000u32.to_le_bytes(), &4u16.to_le_bytes(), &16u16.to_le_bytes(), b"data", &n.to_le_bytes()] { b.extend(part); }
        for v in all.iter().flatten() { b.extend(((v * 32767.0) as i16).to_le_bytes()); }
        std::fs::write(std::path::Path::new(&dir).join(format!("{}.wav", name.replace([' ', ','], "_"))), b).unwrap();
    }

    fn play(to: Scene, flashes: Vec<f32>, seconds: f32) -> Vec<[f32; 2]> {
        let orders = Arc::new(Mutex::new(Orders { scene: to, flashes }));
        let mut p = Playing::new(orders);
        (0..(seconds * SR) as usize / BLOCK).flat_map(|_| { p.fill(); p.block }).collect()
    }
    /// Every place and hour: whole numbers, never too loud, and in a sensible order of loudness. `--nocapture` writes the table, RADIO_WAV=folder the sounds
    #[test]
    fn the_city_sounds_as_it_should() {
        let mut had = std::collections::HashMap::new();
        for (name, s, flashes) in [
            ("tong, daraxtlar", scene(6.5, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0), vec![]), ("kunduzi", scene(13.0, 0.0, 0.3, 0.0, 0.0, 0.0, 0.0), vec![]), ("tigiz payt", scene(18.2, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0), vec![]),
            ("tun, daraxtlar", scene(23.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0), vec![]), ("tun, kocha", scene(3.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0), vec![]), ("balandda", scene(13.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0), vec![]),
            ("yomgir", scene(13.0, 0.9, 0.3, 0.0, 0.0, 0.0, 0.0), vec![]), ("yomgir, tom", scene(13.0, 0.9, 0.3, 0.0, 1.0, 0.0, 0.0), vec![]), ("yomgir, mashina orqasi", scene(13.0, 0.9, 0.3, 0.0, 0.0, 0.45, 0.0), vec![]), ("yomgir, mashina ichi", scene(13.0, 0.9, 0.3, 0.0, 0.0, 1.0, 0.0), vec![]),
            ("momaqaldiroq yaqin", scene(13.0, 0.9, 0.3, 0.0, 0.0, 0.0, 0.0), vec![1.0]), ("momaqaldiroq uzoq", scene(13.0, 0.9, 0.3, 0.0, 0.0, 0.0, 0.0), vec![0.1]), ("faqat yaqin chaqmoq", Scene { all: 1.0, ..default() }, vec![1.0]), ("faqat uzoq chaqmoq", Scene { all: 1.0, ..default() }, vec![0.1]),
        ] {
            let mut s = s;
            s.all = 1.0;
            let from = if flashes.is_empty() { 3.0 } else if flashes[0] > 0.5 { 0.3 } else { 5.0 };
            let out = play(s, flashes, 20.0);
            keep(name, &out);
            had.insert(name, loudness(name, &out[(from * SR) as usize..((from + if from == 3.0 { 17.0 } else { 3.0 }) * SR) as usize]));
        }
        let db = |n: &str| had[n].0;
        assert!(db("tigiz payt") > db("tun, kocha") + 8.0);
        assert!(db("yomgir") > db("kunduzi") + 3.0);
        assert!(had["yomgir"].2 > had["yomgir, tom"].2 * 2.0 && had["yomgir"].2 > had["yomgir, mashina ichi"].2 * 2.0, "rain is duller under a roof");
        assert!((-50.0..-24.0).contains(&db("kunduzi")));
        assert!(had["momaqaldiroq yaqin"].1 > had["yomgir"].1 * 1.5);
    }
    /// Far thunder comes later; silence costs nothing and is silence
    #[test]
    fn thunder_travels() {
        let begins = |near: f32| play(Scene { all: 1.0, ..default() }, vec![near], 10.0).iter().position(|v| v[0].abs() > 0.01).unwrap() as f32 / SR;
        let (a, b, c) = (begins(1.0), begins(0.5), begins(0.05));
        assert!(a < 0.4 && b > 2.5 && c > 5.0 && c < 8.0, "{a} {b} {c}");
        assert!(play(Scene::default(), vec![1.0], 3.0).iter().all(|v| *v == [0.0; 2]));
    }
    /// A change of place is a glide, not a click
    #[test]
    fn changes_are_smooth() {
        let orders = Arc::new(Mutex::new(Orders { scene: scene(13.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0), ..default() }));
        let mut p = Playing::new(orders.clone());
        let mut level = Vec::new();
        for i in 0..3000 {
            if i == 1500 { orders.lock().unwrap().scene = Scene { all: 0.0, ..scene(13.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0) }; }
            p.fill();
            level.push(p.now.all);
        }
        assert!(level.windows(2).all(|w| (w[1] - w[0]).abs() < 0.02) && level[1400] == 1.0 && *level.last().unwrap() == 0.0 && p.block == [[0.0; 2]; BLOCK]);
    }
    /// cargo test --release -p toshkent cost_of_the_city -- --ignored --nocapture
    #[test]
    #[ignore]
    fn cost_of_the_city() {
        for (name, mut s) in [("day", scene(8.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0)), ("night", scene(23.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0)), ("rain in the car", scene(13.0, 1.0, 1.0, 0.5, 0.0, 0.45, 0.0)), ("off", Scene::default())] {
            s.all = (name != "off") as u8 as f32;
            let mut p = Playing::new(Arc::new(Mutex::new(Orders { scene: s, flashes: vec![1.0] })));
            for _ in 0..2000 { p.fill(); }
            let t = std::time::Instant::now();
            for _ in 0..20000 { p.fill(); }
            println!("{name}: {:.1} us a block of {:.0} us", t.elapsed().as_secs_f64() / 20000.0 * 1e6, BLOCK as f64 / RATE * 1e6);
        }
    }
}
