//! Short sounds of the missions, worked out from notes as in `missions/sound.js` of the browser game.

use bevy::audio::{ChannelCount, Decodable, SampleRate, Source};
use bevy::prelude::*;
use std::f32::consts::TAU;
use std::sync::Arc;
use std::time::Duration;

const SR: u32 = 48000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tune { Line, Start, Point, Win, Fail, Tick, Count, Go, Warn, Phone, Shutter, /// for the garage
    Tap, No, Cash, Spray, Wrench }

#[derive(Clone, Copy, PartialEq)]
enum Shape { Sine, Triangle, Square }
use Shape::*;

struct Sheet(Vec<f32>);
impl Sheet {
    fn note(&mut self, f: f32, at: f32, len: f32, vol: f32, shape: Shape, to: f32) {
        let (a, n) = ((at * SR as f32) as usize, ((len + 0.03) * SR as f32) as usize);
        if self.0.len() < a + n { self.0.resize(a + n, 0.0); }
        let mut p = 0.0f32;
        for (i, o) in self.0[a..a + n].iter_mut().enumerate() {
            let t = i as f32 / SR as f32;
            p = (p + f * (to / f).powf((t / len).min(1.0)) / SR as f32).fract();
            let wave = match shape { Sine => (p * TAU).sin(), Triangle => 1.0 - 4.0 * (p - 0.5).abs(), Square => if p < 0.5 { 1.0 } else { -1.0 } };
            *o += wave * if t < 0.012 { vol * t / 0.012 } else { vol * (1e-4f32 / vol).powf(((t - 0.012) / (len - 0.012)).min(1.0)) };
        }
    }
    fn plain(&mut self, f: f32, at: f32, len: f32, vol: f32) { self.note(f, at, len, vol, Triangle, f); }
    fn hiss(&mut self, at: f32, len: f32, vol: f32) {
        let (a, n) = ((at * SR as f32) as usize, (len * SR as f32) as usize);
        if self.0.len() < a + n { self.0.resize(a + n, 0.0); }
        let (mut r, mut low) = (0x2545_f491u32, 0.0);
        for (i, o) in self.0[a..a + n].iter_mut().enumerate() { r ^= r << 13; r ^= r >> 17; r ^= r << 5; let v = r as f32 / u32::MAX as f32 * 2.0 - 1.0; low += (v - low) * 0.3; *o += (v - low) * vol * (1.0 - i as f32 / n as f32).powi(3); }
    }
}

fn play(t: Tune) -> Vec<f32> {
    let mut s = Sheet(Vec::new());
    match t {
        Tune::Line => s.note(520.0, 0.0, 0.07, 0.05, Sine, 520.0),
        Tune::Start => for (i, f) in [392.0, 523.0, 659.0].into_iter().enumerate() { s.plain(f, i as f32 * 0.11, 0.3, 0.12); },
        Tune::Point => { s.plain(740.0, 0.0, 0.13, 0.12); s.plain(988.0, 0.09, 0.28, 0.12); }
        Tune::Win => { // a rising phrase in the hijaz mode, with a beat like a doira's under it
            for (i, f) in [294.0, 311.0, 370.0, 392.0, 440.0, 587.0].into_iter().enumerate() { let (at, last) = (i as f32 * 0.13, i == 5); s.plain(f, at, if last { 1.3 } else { 0.32 }, 0.13); s.note(f * 2.0, at, if last { 1.0 } else { 0.22 }, 0.04, Sine, f * 2.0); }
            for (i, at) in [0.0, 0.26, 0.39, 0.65].into_iter().enumerate() { s.note(if i % 2 == 1 { 190.0 } else { 110.0 }, at, 0.16, 0.22, Sine, 60.0); }
            for f in [294.0, 370.0, 440.0] { s.plain(f, 0.78, 1.5, 0.05); }
        }
        Tune::Fail => for (i, f) in [196.0, 185.0, 155.5, 147.0].into_iter().enumerate() { s.plain(f, i as f32 * 0.2, if i == 3 { 1.1 } else { 0.3 }, 0.16); },
        Tune::Tick => s.note(1050.0, 0.0, 0.05, 0.07, Square, 1050.0),
        Tune::Count => s.note(440.0, 0.0, 0.18, 0.15, Square, 440.0),
        Tune::Go => s.note(880.0, 0.0, 0.5, 0.15, Square, 880.0),
        Tune::Warn => for at in [0.0, 0.18] { s.note(330.0, at, 0.12, 0.12, Square, 330.0); },
        Tune::Phone => for i in 0..8 { let f = if i % 2 == 1 { 1175.0 } else { 988.0 }; s.note(f, (i / 4) as f32 * 0.75 + (i % 4) as f32 * 0.09, 0.09, 0.06, Sine, f); },
        Tune::Tap => s.note(880.0, 0.0, 0.05, 0.05, Triangle, 880.0),
        Tune::No => { s.plain(220.0, 0.0, 0.16, 0.12); s.plain(175.0, 0.12, 0.22, 0.12); }
        Tune::Cash => { s.plain(1320.0, 0.0, 0.12, 0.09); s.plain(1980.0, 0.09, 0.4, 0.09); s.hiss(0.0, 0.08, 0.1); }
        Tune::Spray => { s.hiss(0.0, 0.6, 0.22); s.hiss(0.62, 0.8, 0.22); }
        Tune::Wrench => for i in 0..9 { let at = i as f32 * 0.045; s.hiss(at, 0.03, 0.3); s.note(1500.0 + (i % 2) as f32 * 300.0, at, 0.03, 0.04, Square, 1500.0); },
        Tune::Shutter => { s.hiss(0.0, 0.04, 0.5); s.hiss(0.07, 0.06, 0.4); }
    }
    s.0
}

#[derive(Asset, TypePath, Clone)]
pub struct Chime(Arc<Vec<f32>>);
pub struct Playing(Arc<Vec<f32>>, usize);
impl Iterator for Playing { type Item = f32; fn next(&mut self) -> Option<f32> { self.1 += 1; self.0.get(self.1 - 1).copied() } }
impl Source for Playing {
    fn current_span_len(&self) -> Option<usize> { None }
    fn channels(&self) -> ChannelCount { ChannelCount::MIN }
    fn sample_rate(&self) -> SampleRate { SampleRate::new(SR).unwrap() }
    fn total_duration(&self) -> Option<Duration> { Some(Duration::from_secs_f32(self.0.len() as f32 / SR as f32)) }
}
impl Decodable for Chime { type Decoder = Playing; fn decoder(&self) -> Playing { Playing(self.0.clone(), 0) } }

/// Sounds asked for in this step
#[derive(Resource, Default)]
pub struct Chimes(pub Vec<Tune>);

pub fn ring(mut commands: Commands, mut asked: ResMut<Chimes>, mut all: ResMut<Assets<Chime>>, settings: Res<crate::ui::Settings>) {
    if asked.0.is_empty() { return; }
    for t in asked.0.drain(..) {
        commands.spawn((AudioPlayer(all.add(Chime(Arc::new(play(t))))), PlaybackSettings::DESPAWN.with_volume(bevy::audio::Volume::Linear(settings.volume as f32 / 100.0 * 1.4))));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tunes_are_not_too_loud() {
        for t in [Tune::Line, Tune::Start, Tune::Point, Tune::Win, Tune::Fail, Tune::Tick, Tune::Count, Tune::Go, Tune::Warn, Tune::Phone, Tune::Shutter, Tune::Tap, Tune::No, Tune::Cash, Tune::Spray, Tune::Wrench] {
            let s = play(t);
            let most = s.iter().fold(0.0f32, |a, v| a.max(v.abs()));
            assert!((0.02..0.7).contains(&most) && s.last().unwrap().abs() < 0.01, "{t:?} {most} {}", s.last().unwrap());
        }
    }
}
