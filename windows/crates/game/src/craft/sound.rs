//! What a rotor, its turbine, an outboard engine and the propeller of a plane sound like, worked out sample by sample. One of each kind is heard, the nearest.

use rodio::{ChannelCount, SampleRate, Source};
use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SR: f32 = 48000.0;
const BLOCK: usize = 256;

/// `gain`: left and right; `dull`: 0 close by, 1 far away; `rotor`, `gas`: speed 0 to 1; `load`: how hard it works; `plane`, `far`, `prop`, `work`: as for the helicopter; `wind`: past the ears of who falls or hangs under a parachute
#[derive(Clone, Copy, Default, Debug)]
pub struct Say { pub heli: [f32; 2], pub dull: f32, pub rotor: f32, pub load: f32, pub boat: [f32; 2], pub gas: f32, pub fast: f32, pub wind: f32, pub plane: [f32; 2], pub far: f32, pub prop: f32, pub work: f32 }

#[derive(Clone, Default)]
pub struct Hum(pub Arc<Mutex<Say>>);
impl Hum { pub fn say(&self, s: Say) { *self.0.lock().unwrap_or_else(|e| e.into_inner()) = s; } pub fn play(&self) -> Playing { Playing { say: self.0.clone(), now: Say::default(), to: Say::default(), i: 0, right: None, blade: 0.0, turn: [0.0; 4], piston: 0.0, seed: 77, crank: 0.0, low: [0.0; 12] } } }

pub struct Playing { say: Arc<Mutex<Say>>, now: Say, to: Say, i: usize, right: Option<f32>, blade: f32, turn: [f32; 4], piston: f32, seed: u32, crank: f32, low: [f32; 12] }
impl Playing {
    fn noise(&mut self) -> f32 { self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5; (self.seed >> 8) as f32 / (1 << 23) as f32 - 1.0 }
    fn soft(&mut self, k: usize, v: f32, hz: f32) -> f32 { self.low[k] += (1.0 - (-TAU * hz / SR).exp()) * (v - self.low[k]); self.low[k] }
    fn both(&mut self) -> [f32; 2] {
        if self.i == 0 { self.to = *self.say.lock().unwrap_or_else(|e| e.into_inner()); }
        self.i = (self.i + 1) % BLOCK;
        let (n, t) = (&mut self.now, &self.to);
        const K: f32 = 0.0006;
        for c in 0..2 { n.heli[c] += (t.heli[c] - n.heli[c]) * K; n.boat[c] += (t.boat[c] - n.boat[c]) * K; n.plane[c] += (t.plane[c] - n.plane[c]) * K; }
        for (a, b) in [(&mut n.dull, t.dull), (&mut n.rotor, t.rotor), (&mut n.load, t.load), (&mut n.gas, t.gas), (&mut n.fast, t.fast), (&mut n.wind, t.wind), (&mut n.far, t.far), (&mut n.prop, t.prop), (&mut n.work, t.work)] { *a += (b - *a) * K; }
        let s = self.now;
        let mut out = [0.0; 2];
        if s.heli[0] + s.heli[1] > 1e-4 {
            // three blades: each slaps the air as it comes round, harder under load
            self.blade = (self.blade + 19.5 * s.rotor / SR).fract();
            let b = self.blade;
            let slap = (-b * 13.0).exp() * (b * 60.0).min(1.0);
            let raw = self.noise();
            let (air, deep) = (self.soft(0, raw, 850.0), self.soft(1, raw, 190.0));
            let thump = (b * TAU * 3.1).sin() * (-b * 6.0).exp();
            let chop = (thump * 0.55 + deep * slap * 6.5 + (air - deep) * (0.10 + slap * (0.9 + s.load))) * s.rotor.powf(1.4) * (0.55 + 0.6 * s.load);
            let mut whine = 0.0;
            for (k, (hz, a)) in [(410.0, 0.05), (1240.0, 0.035), (2480.0, 0.03), (3710.0, 0.014)].into_iter().enumerate() { self.turn[k] = (self.turn[k] + hz * (0.18 + 0.82 * s.rotor) * (1.0 + 0.012 * s.load) / SR).fract(); whine += (self.turn[k] * TAU).sin() * a; }
            let hiss = raw - self.soft(2, raw, 2600.0);
            let jet = (whine + hiss * 0.045) * (s.rotor * 1.6).min(1.0) * (1.0 - s.dull * 0.92);
            let v = chop + jet;
            let v = self.soft(3, v, 9000.0 * (1.0 - s.dull) + 420.0);
            for c in 0..2 { out[c] += v * s.heli[c]; }
        }
        if s.boat[0] + s.boat[1] > 1e-4 {
            let hz = 21.0 + 74.0 * s.gas;
            self.piston = (self.piston + hz / SR).fract();
            let p = self.piston;
            let raw = self.noise();
            let burst = |p: f32, d: f32| (-p * d).exp() * (p * 45.0).min(1.0);
            let knock = burst(p, 9.0) + 0.8 * burst((p + 0.47).fract(), 10.0);
            let tone = (p * TAU).sin() * 0.3 + (p * TAU * 2.0 + 0.6).sin() * 0.26 + (p * TAU * 4.0 + 1.1).sin() * 0.12 * (0.4 + s.gas);
            let rough = self.soft(4, raw, 1100.0) * knock * 1.4;
            let v = self.soft(5, tone * (0.45 + 0.4 * knock) + rough, 700.0 + 2600.0 * s.gas) * (0.4 + 0.45 * s.gas);
            let wash = (self.soft(6, raw, 1900.0) - self.low[6] * 0.0 - self.low[4] * 0.5) * 0.5 * s.fast; // the bow in the water
            for c in 0..2 { out[c] += (v + wash) * s.boat[c]; }
        }
        if s.plane[0] + s.plane[1] > 1e-4 { // four cylinders on a short exhaust, and the two blades that go round with them
            self.crank = (self.crank + (6.0 + 38.0 * s.prop) / SR).fract();
            let (p, f, raw) = (self.crank, (self.crank * 2.0).fract(), self.noise());
            let bang = (-f * 7.0).exp() * (f * 40.0).min(1.0);
            let blade = (p * TAU * 2.0 + 0.9).sin() + 0.5 * (p * TAU * 4.0 + 0.3).sin() + 0.22 * (p * TAU * 6.0 + 2.0).sin();
            let engine = ((f * TAU * 2.2).sin() * bang * 0.8 + self.soft(10, raw, 900.0) * bang * 1.8) * if p < 0.5 { 1.0 } else { 0.86 } * (0.6 + 0.5 * s.work);
            let air = (raw - self.soft(11, raw, 1500.0)) * 0.03 * s.prop;
            let v = self.soft(9, engine + blade * 0.3 * s.prop * (0.5 + 0.6 * s.work) + air, 5200.0 * (1.0 - s.far) + 380.0) * 0.8;
            for c in 0..2 { out[c] += v * s.plane[c]; }
        }
        if s.wind > 1e-4 { let raw = self.noise(); let (a, b) = (self.soft(7, raw, 1300.0), self.soft(8, raw, 180.0)); let v = (a - b * 0.6) * 0.9 * s.wind; out[0] += v; out[1] += v * 0.93; }
        out.map(|v| (v * 0.9).tanh())
    }
}
impl Iterator for Playing {
    type Item = f32;
    fn next(&mut self) -> Option<f32> { if let Some(r) = self.right.take() { return Some(r); } let [l, r] = self.both(); self.right = Some(r); Some(l) }
}
impl Source for Playing {
    fn current_span_len(&self) -> Option<usize> { None }
    fn channels(&self) -> ChannelCount { ChannelCount::new(2).unwrap() }
    fn sample_rate(&self) -> SampleRate { SampleRate::new(SR as u32).unwrap() }
    fn total_duration(&self) -> Option<Duration> { None }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// CRAFT=/tmp/craft.raw writes it: the rotor speeds up and works, then the boat; 48 kHz, two channels
    #[test]
    fn engines_sound() {
        let hum = Hum::default();
        let mut p = hum.play();
        let mut all = Vec::new();
        for (s, lo, hi) in [(Say::default(), 0.0, 1e-3), (Say { heli: [0.6; 2], rotor: 0.4, ..Default::default() }, 0.01, 0.99), (Say { heli: [0.6; 2], rotor: 1.0, load: 0.5, ..Default::default() }, 0.05, 0.99), (Say { boat: [0.6; 2], gas: 0.1, ..Default::default() }, 0.03, 0.99), (Say { boat: [0.6; 2], gas: 1.0, fast: 1.0, ..Default::default() }, 0.05, 0.99), (Say { plane: [0.55; 2], prop: 0.25, ..Default::default() }, 0.03, 0.99), (Say { plane: [0.55; 2], prop: 1.0, work: 1.0, ..Default::default() }, 0.05, 0.99), (Say { wind: 0.6, ..Default::default() }, 0.03, 0.99), (Say::default(), 0.0, 1e-3)] {
            hum.say(s);
            let v: Vec<f32> = (&mut p).take(SR as usize * 4).collect();
            let top = v[v.len() / 2..].iter().fold(0.0f32, |m, v| m.max(v.abs()));
            println!("{s:?}: {top:.2}");
            assert!(v.iter().all(|v| v.is_finite()) && (lo..hi).contains(&top), "{top}");
            all.extend(v);
        }
        if let Ok(f) = std::env::var("CRAFT") { std::fs::write(f, all.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()).unwrap(); }
    }
}
