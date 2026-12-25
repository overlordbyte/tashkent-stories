//! The bell of the alarm and the drill: they go on until they are stopped. Made here, as `sound.js` of the site; the short sounds are those of the missions.

use crate::speaker::Speaker;
use rodio::{ChannelCount, SampleRate, Source};
use std::f32::consts::TAU;
use std::sync::{Arc, atomic::{AtomicU32, Ordering::Relaxed}};
use std::time::Duration;

const SR: u32 = 44100;
/// How loud a sound is wanted now, as bits; it ends once it has faded out
type Level = Arc<AtomicU32>;

struct Loop { level: Level, now: f32, t: u32, bell: bool, noise: u32, low: f32, band: [f32; 2] }
impl Iterator for Loop {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let to = f32::from_bits(self.level.load(Relaxed));
        self.now += (to - self.now) * 0.0006;
        if to == 0.0 && self.now < 1e-4 { return None; }
        self.t = self.t.wrapping_add(1);
        let t = (self.t % (SR * 60)) as f32 / SR as f32;
        let saw = |f: f32| (t * f).fract() * 2.0 - 1.0;
        let v = if self.bell { // high notes that hammer fourteen times a second, as an old school bell
            let on = 1.0 - (t * 14.0).fract();
            [(1870.0, 0.5), (2790.0, 0.3), (4130.0, 0.12)].iter().map(|(f, v)| (t * f * TAU).sin() * v).sum::<f32>() * on * on
        } else {
            self.noise ^= self.noise << 13; self.noise ^= self.noise >> 17; self.noise ^= self.noise << 5;
            let n = self.noise as f32 / u32::MAX as f32 * 2.0 - 1.0;
            // a narrow band of the noise around 2900 hertz
            let f = 2.0 * (std::f32::consts::PI * 2900.0 / SR as f32).sin();
            self.band[0] += f * self.band[1];
            self.band[1] += f * (n - self.band[0] - 0.7 * self.band[1]);
            self.low += (saw(96.0) * 0.4 + saw(193.0) * 0.25 + self.band[1] * 0.35 - self.low) * 0.28;
            self.low
        };
        Some(v * self.now)
    }
}
impl Source for Loop {
    fn current_span_len(&self) -> Option<usize> { None }
    fn channels(&self) -> ChannelCount { ChannelCount::MIN }
    fn sample_rate(&self) -> SampleRate { SampleRate::new(SR).unwrap() }
    fn total_duration(&self) -> Option<Duration> { None }
}

#[derive(Default)]
pub struct Loops([Option<Level>; 2]);
impl Loops {
    /// In every picture: how loud the bell and the drill are, 0 for silent
    pub fn set(&mut self, speaker: &Speaker, want: [f32; 2]) {
        for (k, (l, v)) in self.0.iter_mut().zip(want).enumerate() {
            if v <= 0.0 { if let Some(l) = l.take() { l.store(0, Relaxed); } continue; }
            if let Some(l) = l { l.store(v.to_bits(), Relaxed); continue; }
            let level = Arc::new(AtomicU32::new(v.to_bits()));
            speaker.once(Loop { level: level.clone(), now: 0.0, t: 0, bell: k == 0, noise: 0x2545_f491, low: 0.0, band: [0.0; 2] });
            *l = Some(level);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn they_are_heard_and_end() {
        for bell in [true, false] {
            let level = Arc::new(AtomicU32::new(0.2f32.to_bits()));
            let mut l = Loop { level: level.clone(), now: 0.0, t: 0, bell, noise: 9, low: 0.0, band: [0.0; 2] };
            let most = l.by_ref().take(SR as usize).fold(0.0f32, |a, v| a.max(v.abs()));
            assert!((0.04..0.4).contains(&most), "{bell} {most}");
            level.store(0, Relaxed);
            assert!(l.take(SR as usize * 2).count() < SR as usize);
        }
    }
}
