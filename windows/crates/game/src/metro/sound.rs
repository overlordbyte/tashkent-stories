//! Sounds of the metro, made by code after `sound.js`: wheels, motors, brakes, doors, the chime, the hum of a hall below the ground.

use super::Here;
use crate::car::Paused;
use crate::city::{Eye, Town};
use crate::synth::SR as RATE;
use crate::ui::{Mode, Settings};
use bevy::audio::{AddAudioSource, ChannelCount, Decodable, SampleRate, Source};
use bevy::prelude::*;
use shared::metro::Place;
use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SR: f32 = RATE as f32;

#[derive(Clone, Copy)]
enum Hit { /// from, to (Hz), seconds, loudness, seconds until it begins, soft or with overtones
    Tone(f32, f32, f32, f32, f32, bool), /// Hz, seconds, loudness, delay
    Puff(f32, f32, f32, f32) }
#[derive(Default)]
struct Orders { near: f32, v: f32, acc: f32, inside: bool, under: bool, volume: f32, hits: Vec<Hit> }

#[derive(Resource, Clone)]
pub struct Noises(Arc<Mutex<Orders>>);
impl Noises {
    fn hit(&self, all: &[Hit]) { let mut o = self.0.lock().unwrap_or_else(|e| e.into_inner()); if o.hits.len() < 24 { o.hits.extend(all); } }
    pub fn gate(&self) { self.hit(&[Hit::Tone(1320.0, 1318.0, 0.12, 0.06, 0.0, false), Hit::Tone(1760.0, 1757.0, 0.16, 0.05, 0.1, false)]); }
    fn chime(&self) { for (i, f) in [659.0, 523.0, 784.0].into_iter().enumerate() { self.hit(&[Hit::Tone(f, f * 0.998, 0.75, 0.05, i as f32 * 0.24, false)]); } }
    fn doors(&self, v: f32, open: bool) { self.hit(&[Hit::Puff(if open { 2400.0 } else { 1700.0 }, 0.5, 0.12 * v, 0.0), Hit::Tone(110.0, 55.0, 0.14, 0.16 * v, if open { 0.75 } else { 0.95 }, true)]); }
}

/// Low and band pass in one (state variable filter)
#[derive(Default, Clone, Copy)]
struct Filter { low: f32, band: f32 }
impl Filter {
    fn run(&mut self, x: f32, f: f32, q: f32) -> [f32; 2] {
        let k = (std::f32::consts::PI * f / SR).sin() * 2.0;
        self.low += k * self.band;
        let high = x - self.low - self.band / q;
        self.band += k * high;
        [self.low, self.band / q]
    }
}

#[derive(Asset, TypePath, Clone)]
struct Tracks(Noises);
struct Playing {
    orders: Noises, i: u32, side: Option<f32>, seed: u32, brown: f32, /// loudness of everything, echo, air, wheels, hiss, brakes, motor, whine; then Hz of wheels, motor, whine
    now: [f32; 11], to: [f32; 11], f: [Filter; 6], phase: [f32; 2], joint: f32, v: f32, near: f32, hits: Vec<(Hit, f32, f32, Filter)>, combs: [(Vec<f32>, usize, f32); 8], out: [f32; 2],
}
impl Decodable for Tracks {
    type Decoder = Playing;
    fn decoder(&self) -> Playing {
        let long = [1687, 1811, 1949, 2083, 1723, 1867, 1999, 2131].map(|n| (vec![0.0; n], 0, 0.0));
        Playing { orders: self.0.clone(), i: 0, side: None, seed: 7, brown: 0.0, now: [0.0; 11], to: [0.0; 11], f: default(), phase: [0.0; 2], joint: 0.0, v: 0.0, near: 0.0, hits: Vec::new(), combs: long, out: [0.0; 2] }
    }
}
impl Playing {
    fn ask(&mut self) {
        let mut o = self.orders.0.lock().unwrap_or_else(|e| e.into_inner());
        let on = o.under || o.near > 0.0;
        let (n, v, a) = (o.near, o.v, o.acc);
        let k = (v / 28.0).clamp(0.0, 1.0);
        let pull = if a > 0.0 { 1.0 } else if a < 0.0 { 0.6 } else { 0.16 };
        self.to = [if on { o.volume } else { 0.0 }, if o.under { if o.inside { 0.12 } else { 0.5 } } else { 0.03 }, if o.under { 0.1 } else { 0.0 }, n * k * if o.inside { 0.5 } else { 0.75 }, n * k * k * if o.inside { 0.05 } else { 0.14 },
            if a < 0.0 && v > 0.4 && v < 7.0 { n * 0.05 * (1.0 - v / 7.0) } else { 0.0 }, n * pull * (v / 2.0).min(1.0) * 0.028, n * pull * (v / 3.0).min(1.0) * 0.014, 130.0 + k * 330.0, 55.0 + v * 17.0, 210.0 + v * 62.0];
        for h in o.hits.drain(..) { self.hits.push((h, 0.0, 0.0, default())); }
        (self.v, self.near) = (v, n);
    }
    fn one(&mut self) -> [f32; 2] {
        if self.i.is_multiple_of(256) {
            self.ask();
            let dt = 256.0 / SR;
            if self.near > 0.05 && self.v > 2.0 { // wheels over a joint of the rails
                self.joint += self.v * dt;
                if self.joint > 25.0 { self.joint %= 25.0; let loud = 0.13 * self.near * (0.4 + (self.v / 28.0).min(1.0)); for a in [0.0, 2.1 / self.v, 6.5 / self.v] { self.hits.push((Hit::Tone(95.0, 48.0, 0.09, loud, a, false), 0.0, 0.0, default())); } }
            }
        }
        self.i = self.i.wrapping_add(1);
        for (a, b) in self.now.iter_mut().zip(self.to) { *a += (b - *a) * 0.00017; } // 0.12 s
        let [all, echo, air, roll, hiss, brake, motor, whine, fr, fm, fw] = self.now;
        if all < 1e-4 && self.hits.is_empty() { return [0.0; 2]; }
        self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5;
        let w = self.seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
        self.brown = self.brown * 0.97 + w * 0.03;
        let noise = w * 0.35 + self.brown * 5.0;
        let [f0, f1, f2, f3, f4, f5] = &mut self.f;
        let mut o = f0.run(noise, 140.0, 0.5)[0] * air + f1.run(noise, fr, 0.6)[0] * roll + f2.run(noise, 1500.0, 0.7)[1] * hiss + f3.run(noise, 2900.0, 14.0)[1] * brake;
        for (p, f) in self.phase.iter_mut().zip([fm, fw]) { *p = (*p + f / SR).fract(); }
        o += f4.run(self.phase[0] * 2.0 - 1.0, 1400.0, 0.8)[0] * motor + f5.run((self.phase[1] * 4.0 - 2.0).abs() - 1.0, 1400.0, 0.8)[0] * whine;
        for (h, t, p, f) in &mut self.hits {
            let (delay, long, loud) = match *h { Hit::Tone(_, _, l, v, d, _) => (d, l, v), Hit::Puff(_, l, v, d) => (d, l, v) };
            let u = *t - delay;
            *t += 1.0 / SR;
            if u < 0.0 || u > long { continue; }
            let up = if matches!(h, Hit::Puff(..)) { 0.05 } else { 0.012 };
            let e = if u < up { loud * u / up } else { loud * (1e-4 / loud.max(2e-4)).powf((u - up) / (long - up)) };
            o += e * match *h {
                Hit::Tone(a, b, l, _, _, rich) => { *p = (*p + a * (b / a).powf(u / l) / SR).fract(); if rich { 1.0 - 4.0 * (*p - 0.5).abs() } else { (*p * TAU).sin() } }
                Hit::Puff(hz, ..) => f.run(noise, hz, 0.8)[1],
            };
        }
        if self.i.is_multiple_of(4096) { self.hits.retain(|(h, t, ..)| *t < match *h { Hit::Tone(_, _, l, _, d, _) | Hit::Puff(_, l, _, d) => l + d }); }
        // the echo of a hall: four long delays for each ear that feed themselves and lose their brightness
        let mut wet = [0.0; 2];
        for (i, (line, at, dull)) in self.combs.iter_mut().enumerate() {
            let back = line[*at];
            *dull += (back - *dull) * 0.45;
            line[*at] = o + *dull * 0.8;
            *at = (*at + 1) % line.len();
            wet[i / 4] += back * 0.3;
        }
        wet.map(|w| ((o + w * echo) * all).tanh())
    }
}
impl Iterator for Playing {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(r) = self.side.take() { return Some(r); }
        self.out = self.one();
        self.side = Some(self.out[1]);
        Some(self.out[0])
    }
}
impl Source for Playing {
    fn current_span_len(&self) -> Option<usize> { None }
    fn channels(&self) -> ChannelCount { ChannelCount::new(2).unwrap() }
    fn sample_rate(&self) -> SampleRate { SampleRate::new(RATE as u32).unwrap() }
    fn total_duration(&self) -> Option<Duration> { None }
}

pub fn plugin(app: &mut App) {
    let noises = Noises(Arc::new(Mutex::new(Orders::default())));
    app.add_audio_source::<Tracks>().insert_resource(noises.clone())
        .add_systems(Startup, move |mut commands: Commands, mut all: ResMut<Assets<Tracks>>| { commands.spawn(AudioPlayer(all.add(Tracks(noises.clone())))); })
        .add_systems(PostUpdate, listen);
}

fn listen(noises: Res<Noises>, town: Res<Town>, here: Res<Here>, eye: Res<Eye>, mode: Res<State<Mode>>, (paused, map): (Res<Paused>, Res<crate::atlas::Atlas>), settings: Res<Settings>, mut was: Local<(Option<(usize, usize)>, bool, bool)>) {
    let below = here.at.filter(|p| p.y < -2.4 && *mode.get() == Mode::Playing);
    let own = match here.place { Some(Place::Car(l, t, _)) => Some((l, t)), _ => None };
    let best = below.and_then(|p| town.metro.all().map(|t| {
        let d = t.cars.iter().map(|c| (c.x - p.x).hypot(c.z - p.z) + (c.floor - eye.0.y as f64 - 1.5).abs().min(3.0)).fold(f64::MAX, f64::min);
        (if own == Some((t.line, t.run.i)) { 1.0 } else { (1.0 - d / 110.0).clamp(0.0, 1.0).powi(2) as f32 }, t)
    }).max_by(|a, b| a.0.total_cmp(&b.0)));
    {
        let mut o = noises.0.lock().unwrap_or_else(|e| e.into_inner());
        o.volume = settings.volume as f32 / 100.0 * if paused.0 || map.open { 0.25 } else { 1.0 };
        o.under = below.is_some();
        o.inside = own.is_some();
        (o.near, o.v, o.acc) = best.as_ref().map_or((0.0, 0.0, 0.0), |(n, t)| (*n, t.run.v as f32, t.run.acc as f32));
    }
    let Some((near, t)) = best else { *was = (None, false, false); return };
    let key = Some((t.line, t.run.i));
    let open = t.run.open > 0.04;
    if was.0 == key && was.1 != open && near > 0.1 { noises.doors(near, open); }
    let chime = own == key && t.run.chime;
    if chime && !was.2 { noises.chime(); }
    *was = (key, open, chime);
}
