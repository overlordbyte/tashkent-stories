//! Everything that is heard: the engines (`synth.rs`), and crashes and falls carried over from `oneshots.js` of the browser game.
//! One source mixes everything: the player's car, the closest three others, crashes, and the falls of people. Steps, doors and all that is small: `foley.rs`.

use crate::car::{KINDS, Mine, Paused, Ride};
use crate::people::{Happened, body::Event, hero::Me};
use crate::city::Eye;
use crate::damage::{Bang, Damage, Noises};
use shared::damage::STEAM;
use crate::synth::{self, BLOCK, CarSynth, Low, Params, Siren, Voice, Wail};
use crate::ui::{Mode, Settings};
use rodio::{ChannelCount, SampleRate, Source};
use bevy::prelude::*;
use shared::physics::Surface;
use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SR: f32 = synth::SR as f32;

/// One vehicle to be heard: which one, its engine, and its loudness, side and dullness for the ear
#[derive(Clone, Copy)]
struct Heard { who: Entity, voice: Voice, p: Params, gain: f32, pan: f32, muffle: f32, /// a bicycle
    legs: Option<Pedalled> }
/// What is heard of a bicycle: clicks of the freewheel and links of the chain a second, and the bell while its key is down
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Pedalled { clicks: f32, links: f32, bell: bool }
/// Chain, freewheel and bell, made as they are played
struct Chain { click: f32, link: f32, tick: f32, chain: f32, rung: f32, was: bool, loud: [f32; 2], low: f32, r: u32 }
impl Default for Chain { fn default() -> Self { Chain { click: 0.0, link: 0.0, tick: 0.0, chain: 0.0, rung: 9.0, was: false, loud: [0.0; 2], low: 0.0, r: 7 } } }
impl Chain {
    fn add(&mut self, k: &Pedalled, out: &mut [[f64; 2]]) {
        if k.bell && !self.was { self.rung = 0.0; }
        self.was = k.bell;
        let (fade, ring) = ((-1.0 / (0.0018 * SR)).exp(), (-1.0 / (0.004 * SR)).exp());
        for o in out {
            self.r = self.r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let n = (self.r >> 8) as f32 / 8_388_608.0 - 1.0;
            self.low += 0.3 * (n - self.low);
            for (v, on) in self.loud.iter_mut().zip([k.clicks > 0.0, k.links > 0.0]) { *v += (on as u8 as f32 - *v) * 0.0005; }
            self.click += k.clicks / SR;
            self.link += k.links / SR * (1.0 + 0.4 * self.low);
            if self.click >= 1.0 { (self.click, self.tick) = (self.click % 1.0, 1.0); }
            if self.link >= 1.0 { (self.link, self.chain) = (self.link % 1.0, 0.6 + 0.4 * n.abs()); }
            self.tick *= fade;
            self.chain *= ring;
            let mut v = (n - self.low) * (self.tick * 0.10 * self.loud[0] + self.chain * 0.05 * self.loud[1]) + self.low * 0.012 * self.loud[1];
            if self.rung < 1.7 {
                for (at, a) in [(0.0, 1.0), (0.13, 0.8)] { let t = self.rung - at; if t >= 0.0 { for (f, d, q) in [(2140.0, 0.30, 0.34), (2163.0, 0.26, 0.2), (4310.0, 0.16, 0.2), (6420.0, 0.07, 0.12), (5480.0, 0.10, 0.1)] { v += (TAU * (f * t).fract()).sin() * q * a * (-t / d).exp() * (t * 900.0).min(1.0) * 0.3; } } }
                self.rung += 1.0 / SR;
            }
            for c in o { *c += v as f64; }
        }
    }
}

/// The sound of one vehicle for as long as it is near
struct Singer { who: Entity, synth: CarSynth, p: Params, legs: Option<Pedalled>, chain: Chain, gain: [f32; 2], pan: [f32; 2], muffle: [f32; 2], air: [Low; 2] }
impl Singer {
    fn add(&mut self, out: &mut [[f32; 2]; BLOCK]) {
        let mut own = [[0.0; 2]; BLOCK];
        self.synth.render(&self.p, &mut own);
        if let Some(k) = &self.legs { self.chain.add(k, &mut own); }
        for a in &mut self.air { a.set(self.muffle[0].clamp(900.0, 18000.0) as f64); }
        for (o, w) in out.iter_mut().zip(own) {
            for v in [&mut self.gain, &mut self.pan, &mut self.muffle] { v[0] += (v[1] - v[0]) * 0.0004; } // about 50 ms
            for c in 0..2 { o[c] += self.air[c].run(w[c]) as f32 * self.gain[0] * (1.0 - (if c == 0 { self.pan[0] } else { -self.pan[0] }).max(0.0) * 0.7); }
        }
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
/// A window goes out
fn panes() -> Vec<f32> { let mut s = Shot::new(1.6, 77); s.glass(0.0, 1.5, 1.0); s.finish(0.8, 0.7) }
/// A wheel over a kerb; played faster, a tyre that bursts
fn thump() -> Vec<f32> {
    let mut s = Shot::new(0.32, 5);
    s.drop(120.0, 62.0, 0.035, 1.0);
    s.burst(0.0, 0.02, 1.3, 50.0, 420.0);
    s.mode(0.0, 240.0, 0.02, 0.25, 0.0);
    s.mode(0.0, 610.0, 0.012, 0.10, 0.0);
    s.finish(0.8, 0.7)
}
/// The tank goes up
fn boom() -> Vec<f32> {
    let mut s = Shot::new(4.2, 13);
    s.drop(95.0, 31.0, 0.55, 2.2);
    for (at, d, a, lo, hi) in [(0.0, 0.015, 4.0, 300.0, 9000.0), (0.0, 0.30, 4.0, 30.0, 700.0), (0.02, 0.75, 5.0, 20.0, 210.0), (0.01, 0.12, 2.0, 400.0, 4000.0)] { s.burst(at, d, a, lo, hi); }
    for _ in 0..120 { // what comes down again
        let t = 0.1 + s.roll().powf(1.6) * 3.0;
        let (a, f, d) = (0.5 * s.roll().powi(2) * (-t * 0.8).exp(), 300.0 + 3200.0 * s.roll(), 0.01 + 0.05 * s.roll());
        s.mode(t, f, d, a, 0.0);
        s.burst(t, 0.006, a * 1.2, 400.0, 6000.0);
    }
    s.finish(1.1, 0.98)
}

// ---------- everything together

#[derive(Default)]
struct Orders { cars: Vec<Heard>, sirens: Vec<(Entity, Wail)>, /// falls and the like: which one, loudness, side, how much faster it is played
    shots: Vec<(Noise, f32, f32, f32)>, volume: f32, /// shares of the engines and of everything else
    engines: f32, effects: f32 }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Noise { Thud, Car(Bang) }

struct Mixer(Arc<Mutex<Orders>>);
struct Playing { orders: Arc<Mutex<Orders>>, cars: Vec<Singer>, sirens: Vec<(Entity, Siren, Wail)>, bank: Vec<Vec<f32>>, shots: Vec<(usize, f32, f32, f32, f32)>, echo: Vec<f32>, at: usize, block: [[f32; 2]; BLOCK], i: usize, volume: f32, loud: f32, turn: usize, step: usize }

impl Mixer {
    fn decoder(&self) -> Playing {
        let bank = [0.08, 0.16, 0.22, 0.42, 0.5, 0.58, 0.9, 1.0, 1.0].iter().enumerate().map(|(i, p)| crash(*p, i as u32 + 1)).chain((0..3).map(thud)).chain([panes(), thump(), boom()]).collect();
        Playing { orders: self.0.clone(), cars: Vec::new(), sirens: Vec::new(), bank, shots: Vec::new(), echo: vec![0.0; 16384], at: 0, block: [[0.0; 2]; BLOCK], i: BLOCK * 2, volume: 0.0, loud: 0.0, turn: 0, step: 0 }
    }
}

impl Playing {
    fn fill(&mut self) {
        let (cars, sirens, volume, engines, effects) = {
            let mut o = self.orders.lock().unwrap_or_else(|e| e.into_inner());
            for (noise, loud, pan, fast) in o.shots.drain(..) {
                self.step = (self.step + 1) % 12;
                let n = match noise { Noise::Thud => 9 + self.step % 3, Noise::Car(Bang::Glass) => 12, Noise::Car(Bang::Thump) => 13, Noise::Car(Bang::Boom) => 14,
                    Noise::Car(Bang::Crash(p)) => { self.turn = (self.turn + 1) % 3; self.turn + if p < 0.2 { 0 } else if p < 0.55 { 3 } else { 6 } } };
                if self.shots.len() < 20 { self.shots.push((n, 0.0, loud, pan, fast)); }
            }
            (o.cars.clone(), o.sirens.clone(), o.volume, o.engines, o.effects)
        };
        self.block = [[0.0; 2]; BLOCK];
        for c in &mut self.cars { c.gain[1] = 0.0; }
        for h in &cars {
            let new = !self.cars.iter().any(|c| c.who == h.who && c.synth.voice == h.voice);
            if new { self.cars.push(Singer { who: h.who, synth: CarSynth::new(h.voice, h.who.index_u32() as i32 * 7919 + 12345), p: h.p, legs: h.legs, chain: Chain::default(), gain: [0.0; 2], pan: [h.pan; 2], muffle: [h.muffle; 2], air: [Low::new(18000.0), Low::new(18000.0)] }); }
            for c in self.cars.iter_mut().filter(|c| c.who == h.who && c.synth.voice == h.voice) { (c.p, c.legs) = (h.p, h.legs); (c.gain[1], c.pan[1], c.muffle[1]) = (h.gain, h.pan, h.muffle); }
        }
        self.cars.retain(|c| c.gain[0].max(c.gain[1]) > 0.002); // those that drove away fade out first
        for c in &mut self.cars { c.add(&mut self.block); }
        for o in &mut self.block { *o = o.map(|v| v * engines); }
        for s in &mut self.sirens { s.2.gain = 0.0; }
        for (who, w) in sirens { if let Some(s) = self.sirens.iter_mut().find(|s| s.0 == who) { s.2 = w; } else { self.sirens.push((who, Siren::new(who.index_u32()), w)); } }
        for (_, s, w) in &mut self.sirens { s.add(w, &mut self.block); }
        self.sirens.retain(|s| s.2.gain > 0.0 || !s.1.silent());
        for s in &mut self.shots {
            let b = &self.bank[s.0];
            for o in &mut self.block {
                let j = s.1 as usize;
                let Some(v) = b.get(j) else { break };
                let v = (v + (b.get(j + 1).unwrap_or(&0.0) - v) * s.1.fract()) * s.2 * effects;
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
        let mixer = Mixer(orders.clone());
        app.world_mut().get_resource_or_init::<crate::speaker::Speaker>().always(move || mixer.decoder());
        app.insert_resource(Sound(orders))
            .add_systems(PostUpdate, listen.after(crate::foley::Heard));
    }
}

fn listen(sound: Res<Sound>, mode: Res<State<Mode>>, (paused, map): (Res<Paused>, Res<crate::atlas::Atlas>), settings: Res<Settings>, me: Option<Res<Me>>, (eye, engines): (Res<Eye>, Res<crate::foley::Engines>), mut noises: ResMut<Noises>, camera: Query<&Transform, With<Camera3d>>, mut cars: Query<(Entity, &Ride, Option<&mut Mine>, &Damage)>, mut told: MessageReader<Happened>, mut dice: Local<u32>, tracks: Res<crate::tracks::Tracks>) {
    let mut o = sound.0.lock().unwrap_or_else(|e| e.into_inner());
    o.volume = if *mode.get() == Mode::Playing { settings.volume as f32 / 100.0 * if paused.0 || map.open { 0.25 } else { 1.0 } } else { 0.0 };
    (o.engines, o.effects) = (settings.engines as f32 / 100.0, settings.effects as f32 / 100.0);
    let (Some(me), Ok(cam)) = (me, camera.single()) else { told.clear(); noises.0.clear(); o.cars.clear(); o.sirens.clear(); return };
    let place = |at: Vec3| { // loudness, side and dullness of a sound at some distance
        let d = (at.distance(eye.0) - 5.0).max(0.0);
        let side = (at - eye.0).normalize_or_zero().dot(*cam.right());
        // the ground is between the street and somebody in the metro
        let under = ((-1.5 - at.y.min(eye.0.y)) / 4.0).min((at.y - eye.0.y).abs() / 4.0).clamp(0.0, 1.0);
        (1.0 / (1.0 + d / 9.0) * (1.0 - 0.97 * under), side * (d / 10.0).min(1.0), 18000.0 / (1.0 + d / 35.0) * (1.0 - 0.95 * under))
    };
    let mut near: Vec<(f32, Heard)> = Vec::new();
    let mut sirens: Vec<(Entity, Wail)> = Vec::new();
    for (e, r, mine, damage) in &mut cars {
        let at = r.vehicle.place.as_vec3();
        let speed = r.vehicle.speed.length();
        let (gain, pan, muffle) = place(at + Vec3::Y);
        let far = at.distance(eye.0);
        if r.wail && r.rpm > 0.0 && far < 420.0 {
            let way = (at - eye.0).normalize_or_zero();
            sirens.push((e, Wail { ambulance: KINDS[r.kind as usize].entry.ambulance(), d: far as f64, away: r.vehicle.speed.dot(way) as f64, gain: 0.3 / (1.0 + far as f64 / 22.0), pan: way.dot(*cam.right()).clamp(-0.8, 0.8) as f64 }));
        }
        let (runs, crank) = engines.of(e); // the driver sits first, then turns the key
        let on = (r.rpm > 0.0) as u8 as f64 * runs;
        let mut p = Params { rpm: r.rpm as f64, load: r.load as f64, throttle: r.load as f64, on, crank, speed: speed as f64, gear_hz: speed as f64 * 24.0, roll: 1.0, wind: 1.0, horn: r.horn as u8 as f64, ..default() };
        let wear = &damage.wear;
        if wear.burning { p.fire = wear.fire as f64; }
        if !wear.wrecked && wear.health < STEAM { p.steam = 0.5; }
        let flat = wear.flat.iter().copied().fold(0.0, f32::max) as f64;
        p.wheel_hz = speed as f64 / (std::f64::consts::TAU * r.spec().wheel_radius);
        if wear.rim.contains(&true) { p.rim = (speed as f64 / 14.0).min(0.8); } else { p.flat = flat * flat * (speed as f64 / 8.0).min(1.0); }
        let slid = tracks.slide(e) as f64;
        if slid > 0.05 { (p.skid_r, p.slide_r) = (slid, slid * 7.0); } // another player's drift
        if let Some(mut m) = mine {
            m.crash.clear(); // `damage.rs` says what is heard of it
            let car = &m.car;
            let (mut skid, mut slide, mut loose) = ([0f64; 2], [0f64; 2], 0.0);
            for w in &car.wheels {
                let a = !w.front as usize;
                if !w.contact { continue; }
                if matches!(w.surface, Surface::Dirt | Surface::Grass) { loose += 0.25; }
                let s = crate::tracks::skid(w.slip, w.slip_speed, w.load) as f64;
                skid[a] = skid[a].max(s.min(1.0));
                slide[a] = slide[a].max(w.slip_speed);
            }
            p = Params { throttle: car.throttle, gear_hz: car.speed().abs() * 24.0 * if car.gear < 0 { 1.8 } else { 1.0 }, skid_f: skid[0], skid_r: skid[1], slide_f: slide[0], slide_r: slide[1], loose, roll: car.grounded as f64 / 4.0, scrape: if car.scrape > 0.05 { car.scrape } else { 0.0 }, misfire: car.misfire, hiss_air: car.wheels.iter().map(|w| (1.0 - w.flat) * (w.leak * 3.0).min(1.0)).fold(0.0, f64::max), ..p };
        }
        let own = me.rides == Some(e);
        let legs = r.pedals().map(|l| {
            // no engine and no horn; thin tyres are hardly heard
            (p.throttle, p.load, p.gear_hz, p.horn, p.misfire) = (0.0, 0.0, 0.0, 0.0, 0.0);
            p.roll *= 0.25;
            let turns = if speed > 0.7 { speed / (TAU * r.spec().wheel_radius as f32) } else { 0.0 };
            if r.load > 0.02 || r.driver().is_some() && !own { Pedalled { clicks: 0.0, links: turns / l.ratio as f32 * 46.0, bell: r.horn } } else { Pedalled { clicks: turns * 20.0, links: 0.0, bell: r.horn } }
        });
        if own || on > 0.0 || speed > 0.5 || p.fire > 0.0 || p.hiss_air > 0.02 { near.push((if own { -1.0 } else { at.distance_squared(eye.0) }, Heard { who: e, voice: KINDS[r.kind as usize].voice, p, gain, pan, muffle, legs })); }
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    o.cars.clear();
    o.cars.extend(near.iter().take(4).map(|n| n.1)); // the own one and the closest others
    for (n, at, loud, fast) in noises.0.drain(..) {
        let (gain, pan, _) = place(at);
        let gain = loud * if n == Bang::Boom { gain.sqrt() } else { gain }; // that one carries far
        if gain > 0.02 && o.shots.len() < 16 { o.shots.push((Noise::Car(n), gain, pan, fast)); }
    }
    // two at most, the second one softer
    sirens.sort_by(|a, b| a.1.d.total_cmp(&b.1.d));
    sirens.truncate(2);
    if let Some(s) = sirens.get_mut(1) { s.1.gain *= 0.6; }
    o.sirens = sirens;
    for h in told.read() {
        *dice = dice.wrapping_mul(1_103_515_245).wrapping_add(12345);
        let any = 0.92 + (*dice >> 16) as f32 / 65536.0 * 0.16;
        let (gain, pan, _) = place(h.at);
        let (noise, loud) = match h.what {
            Event::Thud(v) => (Noise::Thud, (v / 9.0).min(1.0) * 0.9),
            _ => continue,
        };
        if gain > 0.06 && o.shots.len() < 16 { o.shots.push((noise, loud * gain, pan, any)); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crashes_end_quietly() {
        for (i, p) in [0.1, 0.5, 1.0].iter().enumerate() { let c = crash(*p, i as u32 + 1); assert!(c.iter().all(|v| v.abs() <= 1.0) && c.last().unwrap().abs() < 0.01); }
    }
}
