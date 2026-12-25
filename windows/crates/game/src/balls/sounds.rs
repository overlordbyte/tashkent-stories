//! The sounds of the ball games, made in code: a kick, the ground, wood, iron, the net and a few happy people. The same recipes as public/city/balls/sounds.js.

use crate::speaker::Speaker;
use rodio::{ChannelCount, SampleRate, Source};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Noise { Kick, Ground, Save, Post, Rim, Board, Net, Cheer, Aw, Whistle, Tick }
use Noise::*;

const SR: u32 = 48000;
struct Sheet(Vec<f32>, u32);
impl Sheet {
    fn room(&mut self, at: f32, len: f32) -> std::ops::Range<usize> { let (a, n) = ((at * SR as f32) as usize, (len * SR as f32) as usize); if self.0.len() < a + n { self.0.resize(a + n, 0.0); } a..a + n }
    fn dice(&mut self) -> f32 { let r = &mut self.1; *r ^= *r << 13; *r ^= *r >> 17; *r ^= *r << 5; *r as f32 / u32::MAX as f32 }
    /// A note that fades, from one height to another. `soft`: a triangle instead of a sine
    fn tone(&mut self, at: f32, len: f32, [from, to]: [f32; 2], vol: f32, soft: bool) {
        let (mut p, r) = (0.0f32, self.room(at, len));
        for (i, o) in self.0[r].iter_mut().enumerate() {
            let u = i as f32 / SR as f32 / len;
            p = (p + from * (to / from).powf(u) / SR as f32).fract();
            *o += if soft { 1.0 - 4.0 * (p - 0.5).abs() } else { (p * TAU).sin() } * vol * (1e-4 / vol).powf(u) * (i as f32 / 40.0).min(1.0);
        }
    }
    /// Noise around one height, `q`: how narrow
    fn hiss(&mut self, at: f32, len: f32, f: f32, q: f32, vol: f32, rise: f32) {
        let (sn, cs) = (TAU * f / SR as f32).sin_cos();
        let (al, r) = (sn / (2.0 * q), self.room(at, len));
        let (b, a1, a2) = (al / (1.0 + al), -2.0 * cs / (1.0 + al), (1.0 - al) / (1.0 + al));
        let (mut x, mut y) = ([0.0f32; 2], [0.0f32; 2]);
        for i in r.clone() {
            let v = self.dice() * 2.0 - 1.0;
            let out = b * (v - x[1]) - a1 * y[0] - a2 * y[1];
            (x, y) = ([v, x[0]], [out, y[0]]);
            let t = (i - r.start) as f32 / SR as f32;
            self.0[i] += out * if t < rise { vol * t / rise } else { vol * (1e-4 / vol).powf((t - rise) / (len - rise)) };
        }
    }
}

pub fn make(what: Noise, k: f32, seed: u32) -> Vec<f32> {
    let mut s = Sheet(Vec::new(), seed | 1);
    match what {
        Kick => { s.tone(0.0, 0.12, [170.0, 55.0], 0.5 * k, false); s.hiss(0.0, 0.035, 1900.0, 0.8, 0.4 * k, 0.003); }
        Ground => { s.tone(0.0, 0.11, [145.0, 78.0], 0.35 * k, false); s.hiss(0.0, 0.03, 900.0, 1.0, 0.12 * k, 0.003); }
        Save => { s.tone(0.0, 0.09, [210.0, 95.0], 0.35 * k, false); s.hiss(0.0, 0.06, 1100.0, 0.9, 0.35 * k, 0.003); }
        Post => { for (f, l, v) in [(410.0, 0.5, 0.2), (1130.0, 0.35, 0.1), (2260.0, 0.2, 0.05)] { s.tone(0.0, l, [f, f * 0.995], v * k, true); } s.hiss(0.0, 0.03, 2500.0, 1.0, 0.2 * k, 0.003); }
        Rim => { for (f, l, v) in [(620.0, 0.32, 0.13), (1540.0, 0.22, 0.08), (2870.0, 0.12, 0.05)] { s.tone(0.0, l, [f, f * 0.99], v * k, true); } s.tone(0.0, 0.06, [190.0, 110.0], 0.2 * k, false); }
        Board => { s.tone(0.0, 0.13, [235.0, 150.0], 0.35 * k, true); s.hiss(0.0, 0.05, 700.0, 1.4, 0.3 * k, 0.003); }
        Net => { s.hiss(0.0, 0.26, 3300.0, 0.7, 0.16 * k, 0.05); s.hiss(0.05, 0.2, 1700.0, 0.8, 0.1 * k, 0.04); }
        Cheer => { // hands and a few voices
            for _ in 0..16 { let (at, f) = (0.05 + s.dice() * 0.9, 1100.0 + s.dice() * 1300.0); s.hiss(at, 0.028, f, 1.6, 0.16 * k, 0.003); }
            for f in [290.0, 345.0, 405.0] { s.hiss(0.02, 0.95, f * 2.6, 6.0, 0.32 * k, 0.16); s.hiss(0.02, 0.8, f * 4.1, 8.0, 0.14 * k, 0.16); }
        }
        Aw => for f in [520.0, 610.0] { s.hiss(0.0, 0.7, f, 7.0, 0.4 * k, 0.12); },
        Whistle => for at in [0.0, 0.22] { s.tone(at, 0.18, [2350.0, 2300.0], 0.07 * k, true); s.hiss(at, 0.18, 2350.0, 9.0, 0.14 * k, 0.003); },
        Tick => s.tone(0.0, 0.05, [900.0, 880.0], 0.08 * k, true),
    }
    s.0
}

struct Playing(Vec<f32>, usize);
impl Iterator for Playing { type Item = f32; fn next(&mut self) -> Option<f32> { self.1 += 1; self.0.get(self.1 - 1).copied() } }
impl Source for Playing {
    fn current_span_len(&self) -> Option<usize> { None }
    fn channels(&self) -> ChannelCount { ChannelCount::MIN }
    fn sample_rate(&self) -> SampleRate { SampleRate::new(SR).unwrap() }
    fn total_duration(&self) -> Option<std::time::Duration> { Some(std::time::Duration::from_secs_f32(self.0.len() as f32 / SR as f32)) }
}
pub fn play(speaker: &Speaker, what: Noise, k: f32, volume: u32, seed: u32) { if volume > 0 { speaker.once(Playing(make(what, k.min(1.2), seed), 0).amplify(volume as f32 / 100.0 * 1.2)); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sounds_are_heard_and_never_too_loud() {
        for w in [Kick, Ground, Save, Post, Rim, Board, Net, Cheer, Aw, Whistle, Tick] { let l = make(w, 1.0, 77); let top = l.iter().fold(0.0f32, |a, v| a.max(v.abs())); assert!((0.02..1.0).contains(&top) && l.len() < 60000 && l[l.len() - 1].abs() < 0.01, "{w:?} {top}"); }
    }
}
