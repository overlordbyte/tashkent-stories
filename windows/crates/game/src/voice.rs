//! Talking to each other over the local network. N switches the microphone on and off; it is off at first. The voice goes as 20 ms pieces of 16 kHz in
//! mu-law, 16 kB a second, only while somebody really speaks. Everybody is heard everywhere, louder and from their side when they are near; in a
//! fight the other side is heard only from close by.

use crate::games::Games;
use crate::lan::{Guest, Net};
use crate::people::Person;
use crate::speaker::Speaker;
use crate::ui::{ACCENT, Cover, Face, Mode, PILL, Settings, font, pill};
use bevy::prelude::*;
use rodio::cpal::{SampleFormat, default_host, traits::{DeviceTrait, HostTrait, StreamTrait}};
use rodio::{ChannelCount, SampleRate, Source};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, atomic::{AtomicBool, AtomicU8, Ordering}};
use std::time::{Duration, Instant};

const RATE: u32 = 16_000;
const PIECE: usize = 320;
/// How far the other side is heard in a fight, m
const NEAR: f32 = 40.0;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

// ---------- one byte for each sample

pub fn press(v: f32) -> u8 {
    let s = (v.clamp(-1.0, 1.0) * 32635.0) as i32;
    let (sign, m) = (if s < 0 { 0x80u8 } else { 0 }, s.abs() + 132);
    let e = (31 - (m as u32).leading_zeros() as i32 - 7).clamp(0, 7);
    !(sign | (e as u8) << 4 | (m >> (e + 3) & 15) as u8)
}
pub fn unpress(b: u8) -> f32 {
    let b = !b;
    let (e, m) = ((b >> 4 & 7) as i32, (b & 15) as i32);
    let v = (((m << 3) + 132) << e) - 132;
    (if b & 0x80 != 0 { -v } else { v }) as f32 / 32768.0
}

// ---------- the microphone

/// From any rate down to ours, by the mean of what falls into each step
struct Rate { step: f32, at: f32, sum: f32, n: f32 }
impl Rate {
    fn new(from: u32) -> Rate { Rate { step: from as f32 / RATE as f32, at: 0.0, sum: 0.0, n: 0.0 } }
    fn push(&mut self, v: f32, out: &mut VecDeque<f32>) {
        self.sum += v; self.n += 1.0; self.at += 1.0;
        while self.at >= self.step { self.at -= self.step; out.push_back(if self.n > 0.0 { self.sum / self.n } else { v }); if self.at < 1.0 { (self.sum, self.n) = (0.0, 0.0); } }
    }
}
/// A thread that keeps the microphone open until this is dropped
struct Mic { heard: Arc<Mutex<VecDeque<f32>>>, stop: Arc<AtomicBool>, /// 0 not open yet, 1 open, 2 there is none
    state: Arc<AtomicU8> }
impl Mic {
    fn open() -> Mic {
        let m = Mic { heard: default(), stop: default(), state: default() };
        let (heard, stop, state) = (m.heard.clone(), m.stop.clone(), m.state.clone());
        let run = move || {
            let lost = Arc::new(AtomicBool::new(false));
            let stream = listen(heard, lost.clone());
            match &stream { Ok(_) => state.store(1, Ordering::Relaxed), Err(e) => { warn!("no microphone: {e}"); state.store(2, Ordering::Relaxed); return; } }
            while !stop.load(Ordering::Relaxed) { if lost.load(Ordering::Relaxed) { state.store(2, Ordering::Relaxed); return; } std::thread::sleep(Duration::from_millis(50)); }
        };
        if std::thread::Builder::new().name("microphone".into()).spawn(run).is_err() { m.state.store(2, Ordering::Relaxed); }
        m
    }
}
impl Drop for Mic { fn drop(&mut self) { self.stop.store(true, Ordering::Relaxed); } }

fn listen(heard: Arc<Mutex<VecDeque<f32>>>, lost: Arc<AtomicBool>) -> Result<rodio::cpal::Stream, String> {
    let device = default_host().default_input_device().ok_or("none is connected")?;
    let config = device.default_input_config().map_err(|e| e.to_string())?;
    let (channels, format) = (config.channels().max(1) as usize, config.sample_format());
    let config = config.config();
    let mut rate = Rate::new(config.sample_rate);
    let mut take = move |frames: &mut dyn Iterator<Item = f32>| {
        let mut q = lock(&heard);
        let (mut sum, mut n) = (0.0, 0);
        for v in frames { sum += v; n += 1; if n == channels { rate.push(sum / channels as f32, &mut q); (sum, n) = (0.0, 0); } }
        while q.len() > RATE as usize { q.pop_front(); }
    };
    let fail = move |e| { warn!("the microphone: {e}"); lost.store(true, Ordering::Relaxed); };
    let stream = match format {
        SampleFormat::F32 => device.build_input_stream(&config, move |d: &[f32], _: &_| take(&mut d.iter().copied()), fail, None),
        SampleFormat::I16 => device.build_input_stream(&config, move |d: &[i16], _: &_| take(&mut d.iter().map(|v| *v as f32 / 32768.0)), fail, None),
        SampleFormat::I32 => device.build_input_stream(&config, move |d: &[i32], _: &_| take(&mut d.iter().map(|v| *v as f32 / 2147483648.0)), fail, None),
        SampleFormat::U16 => device.build_input_stream(&config, move |d: &[u16], _: &_| take(&mut d.iter().map(|v| *v as f32 / 32768.0 - 1.0)), fail, None),
        f => return Err(format!("samples of a kind that is not known: {f}")),
    }.map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}
/// Whether somebody speaks: louder than the room, and for a moment after it
#[derive(Default)]
struct Gate { room: f32, open: u32 }
impl Gate {
    fn passes(&mut self, piece: &[f32]) -> bool {
        let loud = (piece.iter().map(|v| v * v).sum::<f32>() / piece.len() as f32).sqrt();
        self.room = if self.room == 0.0 { loud.min(0.01) } else if loud < self.room { self.room + (loud - self.room) * 0.1 } else { self.room + (loud - self.room) * 0.002 };
        if loud > (self.room * 2.6).max(0.006) { self.open = 15; } else { self.open = self.open.saturating_sub(1); }
        self.open > 0
    }
}

// ---------- what is heard

#[derive(Default)]
struct Stream { queue: VecDeque<f32>, plays: bool, ears: [f32; 2] }
impl Stream {
    /// Pieces come unevenly: it begins once a little has been gathered, and what is late is left out
    fn add(&mut self, sound: &[u8]) { self.queue.extend(sound.iter().map(|b| unpress(*b))); if self.queue.len() > 6400 { let n = self.queue.len() - 1600; self.queue.drain(..n); } if self.queue.len() >= 960 { self.plays = true; } }
    fn next(&mut self) -> f32 { if !self.plays { return 0.0; } match self.queue.pop_front() { Some(v) => v, None => { self.plays = false; 0.0 } } }
}
type Room = Arc<Mutex<HashMap<u8, Stream>>>;
struct Mouths { room: Room, block: VecDeque<f32> }
impl Iterator for Mouths {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.block.is_empty() {
            let mut r = lock(&self.room);
            for _ in 0..160 { let (mut a, mut b) = (0.0, 0.0); for s in r.values_mut() { let v = s.next(); a += v * s.ears[0]; b += v * s.ears[1]; } self.block.extend([a, b].map(|v: f32| v.clamp(-1.0, 1.0))); }
        }
        self.block.pop_front()
    }
}
impl Source for Mouths {
    fn current_span_len(&self) -> Option<usize> { None }
    fn channels(&self) -> ChannelCount { ChannelCount::new(2).unwrap() }
    fn sample_rate(&self) -> SampleRate { SampleRate::new(RATE).unwrap() }
    fn total_duration(&self) -> Option<Duration> { None }
}

// ---------- in the game

#[derive(Resource, Default)]
pub struct Voice { mic: Option<Mic>, gate: Gate, sends: Option<Instant>, room: Room, last: HashMap<u8, u32>, talks: HashMap<u8, Instant>, /// whom this player does not want to hear
    pub muted: HashSet<u8>, /// for trying it out: a tone in place of a microphone
    pub tone: bool, phase: f32, begun: bool, /// the key was pressed on the telephone
    pub press: bool, note: Option<(&'static str, f32)> }
impl Voice { pub fn on(&self) -> bool { self.mic.is_some() || self.tone } }

#[derive(Component)]
enum Bit { Box, Text }

pub fn plugin(app: &mut App) { app.init_resource::<Voice>().add_systems(PostStartup, setup).add_systems(Update, (talk, draw).chain().after(People)); }
use crate::people::People::After as People;

fn setup(mut commands: Commands, face: Res<Face>) {
    commands.spawn((Bit::Box, BackgroundColor(PILL), GlobalZIndex(7), Node { position_type: PositionType::Absolute, left: px(24), top: px(24), display: Display::None, ..pill() })).with_children(|p| { p.spawn((Bit::Text, Text::new(""), font(&face, 17.0), TextColor(ACCENT))); });
}

fn talk(time: Res<Time<Real>>, keys: Res<ButtonInput<KeyCode>>, mode: Res<State<Mode>>, settings: Res<Settings>, speaker: Res<Speaker>, games: Res<Games>, mut net: ResMut<Net>, mut v: ResMut<Voice>, camera: Query<&Transform, With<Camera3d>>, guests: Query<(&Guest, &Person)>) {
    let v = &mut *v;
    let dt = time.delta_secs();
    if let Some(n) = &mut v.note { n.1 -= dt; if n.1 <= 0.0 { v.note = None; } }
    let Some(client) = &mut net.client else { if v.mic.is_some() || !v.last.is_empty() { v.mic = None; v.last.clear(); v.talks.clear(); lock(&v.room).clear(); } v.press = false; return };
    if !v.begun { v.begun = true; let room = v.room.clone(); speaker.always(move || Mouths { room: room.clone(), block: VecDeque::new() }); }
    if (*mode.get() == Mode::Playing && keys.just_pressed(KeyCode::KeyN)) || std::mem::take(&mut v.press) {
        if v.mic.take().is_none() { v.mic = Some(Mic::open()); v.gate = default(); }
        v.note = Some((if v.mic.is_some() { "Mikrofon yoqildi" } else { "Mikrofon o‘chirildi" }, 2.5));
    }
    if v.mic.as_ref().is_some_and(|m| m.state.load(Ordering::Relaxed) == 2) { v.mic = None; v.note = Some((if cfg!(target_os = "macos") { "Mikrofon topilmadi. macOS sozlamalarida ruxsatni tekshiring" } else { "Mikrofon topilmadi. Windows sozlamalarida ruxsatni tekshiring" }, 6.0)); }

    // ---------- out
    if let Some(m) = &v.mic {
        loop {
            let piece: Vec<f32> = { let mut q = lock(&m.heard); if q.len() < PIECE { break; } q.drain(..PIECE).collect() };
            if v.gate.passes(&piece) { v.sends = Some(Instant::now()); client.speak(true, &piece.iter().map(|s| press(*s)).collect::<Vec<_>>()); }
        }
    }
    if v.tone { v.phase += dt.min(0.2); while v.phase > 0.02 { v.phase -= 0.02; v.sends = Some(Instant::now()); client.speak(true, &(0..PIECE).map(|i| press((i as f32 * 0.15).sin() * 0.2)).collect::<Vec<_>>()); } }

    // ---------- in
    let mut room = lock(&v.room);
    for s in client.voices() {
        let last = v.last.entry(s.from).or_insert(0);
        if s.seq <= *last && *last - s.seq < 1000 || v.muted.contains(&s.from) { continue; }
        if *last == 0 { info!("hears player {}", s.from); }
        *last = s.seq;
        room.entry(s.from).or_default().add(&s.sound);
        v.talks.insert(s.from, Instant::now());
    }
    v.talks.retain(|_, t| t.elapsed().as_secs_f32() < 0.4);
    let Ok(eye) = camera.single() else { return };
    let loud = settings.volume as f32 / 100.0 * settings.voice as f32 / 100.0 * 1.6;
    for (id, s) in room.iter_mut() {
        let at = guests.iter().find(|g| g.0.key.number == 0 && g.0.key.owner == *id).map(|g| g.1.body.place.as_vec3() + Vec3::Y * 1.6);
        s.ears = ears(at.map(|p| p - eye.translation), *eye.right(), games.seen(*id)).map(|e| e * loud);
        if v.muted.contains(id) { s.ears = [0.0; 2]; }
    }
}
/// How loud somebody is in the left and the right ear
fn ears(to: Option<Vec3>, right: Vec3, friend: bool) -> [f32; 2] {
    let Some(to) = to else { return if friend { [0.6; 2] } else { [0.0; 2] } };
    let d = to.length();
    let near = (1.0 - (d - 4.0).max(0.0) / (NEAR - 4.0)).clamp(0.0, 1.0);
    let k = if friend { 0.55 + 0.45 * near } else { near };
    let side = to.dot(right) / d.max(0.5) * near * 0.7;
    [k * (1.0 - side.max(0.0)), k * (1.0 + side.min(0.0))]
}

fn draw(v: Res<Voice>, net: Res<Net>, games: Res<Games>, mode: Res<State<Mode>>, cover: Res<Cover>, mut boxes: Query<(&Bit, &mut Node, Option<&mut Text>)>, mut texts: Query<&mut Text, Without<Bit>>) {
    let _ = &mut texts;
    let mut words = Vec::new();
    if let Some(n) = v.note { words.push(n.0.to_string()); } else if v.on() { words.push(if v.sends.is_some_and(|t| t.elapsed().as_secs_f32() < 0.3) { "Mikrofon: eshitilyapsiz".into() } else { "Mikrofon yoqiq".to_string() }); }
    if let Some(c) = net.client.as_ref().filter(|_| !v.talks.is_empty()) {
        let mut names: Vec<String> = c.others().into_iter().filter(|o| v.talks.contains_key(&o.0) && games.seen(o.0)).map(|o| o.1.name).collect();
        names.sort();
        if !names.is_empty() { words.push(format!("Gapiryapti: {}", names.join(", "))); }
    }
    let on = !words.is_empty() && *mode.get() == Mode::Playing && !cover.0;
    let words = words.join("      ");
    for (b, mut node, text) in &mut boxes {
        match (b, text) {
            (Bit::Box, _) => { let d = if on { Display::Flex } else { Display::None }; if node.display != d { node.display = d; } }
            (Bit::Text, Some(mut t)) => if on && t.0 != words { t.0 = words.clone(); },
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_voice_survives_the_way() {
        for i in -100..=100 { let v = i as f32 / 100.0; assert!((unpress(press(v)) - v).abs() < 0.012 + v.abs() * 0.04, "{v}: {}", unpress(press(v))); }
        for from in [16_000, 44_100, 48_000, 96_000, 8_000] {
            let (mut r, mut q) = (Rate::new(from), VecDeque::new());
            for i in 0..from { r.push((i as f32 / from as f32 * 440.0 * std::f32::consts::TAU).sin() * 0.5, &mut q); }
            assert!((q.len() as i32 - RATE as i32).abs() < 3, "{from}: {}", q.len());
            let loud = (q.iter().map(|v| v * v).sum::<f32>() / q.len() as f32).sqrt();
            assert!((loud - 0.353).abs() < 0.02, "{from}: {loud}");
        }
    }
    #[test]
    fn silence_is_not_sent() {
        let mut g = Gate::default();
        let hum: Vec<f32> = (0..PIECE).map(|i| (i as f32 * 0.3).sin() * 0.002).collect();
        let word: Vec<f32> = (0..PIECE).map(|i| (i as f32 * 0.3).sin() * 0.1).collect();
        assert!((0..100).all(|_| !g.passes(&hum)) && (0..200).all(|_| g.passes(&word)));
        assert!((0..40).filter(|_| g.passes(&hum)).count() < 20);
    }
    #[test]
    fn it_waits_for_a_little_and_leaves_out_what_is_late() {
        let mut s = Stream::default();
        s.add(&[press(0.5); PIECE]);
        assert_eq!(s.next(), 0.0);
        s.add(&[press(0.5); PIECE * 2]);
        assert!(s.next() > 0.4);
        for _ in 0..60 { s.add(&[press(0.5); PIECE]); }
        assert!(s.queue.len() <= 6400);
        while s.next() != 0.0 {}
        assert!(!s.plays);
        assert_eq!(ears(Some(Vec3::X * 60.0), Vec3::X, false), [0.0; 2]);
        let e = ears(Some(Vec3::X * 5.0), Vec3::X, true);
        assert!(e[1] > e[0] && ears(Some(Vec3::X * 900.0), Vec3::X, true)[0] > 0.4);
    }
}
