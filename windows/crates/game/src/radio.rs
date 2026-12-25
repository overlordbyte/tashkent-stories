//! The car radio, after `public/city/vibe/radio.js` of the browser game: the same stations and songs, tuned with Q.
//! Every station runs on its own clock, so switching away and back does not begin a song again. Only the player hears it: nothing goes over the network.

use crate::car::{Paused, Ride};
use crate::speaker::Speaker;
use crate::people::{body, hero::Me, Person};
use crate::ui::{Cover, Face, Mode, Settings, font};
use rodio::{ChannelCount, Decoder, SampleRate, Source};
use std::io::Cursor;
use bevy::prelude::*;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

/// What it plays, in seconds taken from the file itself; all files are mp3 with a constant bit rate
struct Song { title: &'static str, by: &'static str, file: &'static [u8] }
pub struct Station { pub name: &'static str, kind: &'static str, songs: &'static [Song] }
macro_rules! song { ($file:literal, $title:literal, $by:literal) => { Song { title: $title, by: $by, file: include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../public/city/vibe/music/", $file, ".mp3")) } } }
static STATIONS: [Station; 4] = [
    Station { name: "Doʻppi FM", kind: "zamonaviy milliy", songs: &[
        song!("toyxona", "Toʻyga marhamat", "Tashkent Stories"), song!("tungi", "Tungi yoʻl", "Tashkent Stories"), song!("chorsu", "Chorsu bozori", "Tashkent Stories"), song!("choyxona", "Choyxonada", "Tashkent Stories"),
        song!("xorazm", "Xorazm shamoli", "Tashkent Stories"), song!("karvon", "Karvon", "Tashkent Stories"), song!("bahor", "Bahor keldi", "Tashkent Stories"), song!("registon", "Registon oqshomi", "Tashkent Stories")] },
    Station { name: "Chorsu Beat", kind: "hip-hop", songs: &[song!("jam", "CVP701 Jam", "omfgdude"), song!("tea", "A cup of tea", "TAD"), song!("chill", "Chill lofi inspired", "omfgdude"), song!("bartender", "Bartender", "TAD"), song!("lofi2", "Lofi hip hop", "omfgdude")] },
    Station { name: "Tungi Toshkent", kind: "sintveyv", songs: &[song!("mdrive", "Midnight Drive", "congusbongus"), song!("arab", "Arabic / Eastern Electronic Synth", "agent178"), song!("spacecity", "Space City", "MintoDog"), song!("slampe", "Slampe", "Fupi")] },
    Station { name: "Damas Funk", kind: "fank", songs: &[song!("cruiser", "Midnight Cruiser", "Zane Little Music"), song!("wed", "Wednesday Night", "Zane Little Music"), song!("disco", "Funky Disco Beats", "Fupi"), song!("factory", "Rhythm Factory", "Zane Little Music")] },
];

// ---------- mp3: where its frames begin, so that a song can begin in the middle without decoding all before it

/// Length in bytes and seconds of the frame that begins here (MPEG 1, layer 3)
fn frame(b: &[u8]) -> Option<(usize, f64)> {
    const KBPS: [usize; 16] = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0];
    let h = b.get(..4)?;
    if h[0] != 0xFF || h[1] & 0xFE != 0xFA { return None; }
    let (rate, hz) = (KBPS[(h[2] >> 4) as usize], *[44100, 48000, 32000].get((h[2] >> 2 & 3) as usize)?);
    (rate > 0).then(|| (144_000 * rate / hz + (h[2] >> 1 & 1) as usize, 1152.0 / hz as f64))
}
/// The first frame from `at` on; two more must follow it
fn sync(b: &[u8], at: usize) -> Option<usize> {
    (at..b.len()).find(|&i| { let mut j = i; (0..3).all(|_| frame(&b[j..]).is_some_and(|f| { j += f.0; j < b.len() })) })
}
/// Where the music begins (after the tags) and how long it is
fn measure(b: &[u8]) -> (usize, f64) {
    let tag = if b.starts_with(b"ID3") { 10 + b[6..10].iter().fold(0, |n, v| n << 7 | *v as usize) } else { 0 };
    let start = sync(b, tag).expect("a song of the radio is no mp3");
    let (mut i, mut t) = (start, 0.0);
    while let Some((n, s)) = frame(&b[i..]) { i += n; t += s; if i >= b.len() { break; } }
    (start, t)
}
/// First byte and seconds of every song
static SONGS: LazyLock<Vec<Vec<(usize, f64)>>> = LazyLock::new(|| STATIONS.iter().map(|s| s.songs.iter().map(|q| measure(q.file)).collect()).collect());

/// Which song a station plays at some time, and how many seconds of it have gone by
fn playing(station: usize, clock: f64) -> (usize, f64) {
    let all = &SONGS[station];
    let mut t = (clock + station as f64 * 47.0).rem_euclid(all.iter().map(|s| s.1).sum());
    for (i, s) in all.iter().enumerate() { if t < s.1 { return (i, t); } t -= s.1; }
    (0, 0.0)
}

// ---------- the sound: one song from some second on, swelling and dying away softly, as if from the loudspeakers of a car

/// What the game and the sound say to each other: how loud, that it shall stop, that it has ended
#[derive(Default)]
struct Wire { loud: AtomicU32, stop: AtomicBool, over: AtomicBool }
type Track = Decoder<Cursor<&'static [u8]>>;
fn song(bytes: &'static [u8]) -> Option<Track> { Decoder::new_mp3(Cursor::new(bytes)).inspect_err(|e| warn!("radio: {e}")).ok() }
struct Playing { inner: Track, wire: Arc<Wire>, rate: f32, loud: f32, low: [f32; 2], i: usize, noise: u32, hiss: f32 }
impl Playing {
    fn new(inner: Track, wire: Arc<Wire>) -> Self { let rate = inner.sample_rate().get() as f32; Playing { inner, wire, rate, loud: 0.0, low: [0.0; 2], i: 0, noise: 1, hiss: 1.0 } }
}
/// At its end, and also when the loudspeaker it played on is gone
impl Drop for Playing { fn drop(&mut self) { self.wire.over.store(true, Relaxed); } }
impl Iterator for Playing {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.wire.stop.load(Relaxed) { return None; }
        let v = self.inner.next()?;
        let side = self.i % self.inner.channels().get().min(2) as usize;
        self.i = self.i.wrapping_add(1);
        let step = 1.0 / (self.rate * 2.0);
        self.loud += (f32::from_bits(self.wire.loud.load(Relaxed)) - self.loud) * step / 0.12;
        self.hiss = (self.hiss - step / 0.35).max(0.0); // the short rush between stations
        self.noise = self.noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let rush = (self.noise >> 16) as f32 / 32768.0 - 1.0;
        self.low[side] += (v + rush * 0.16 * (self.hiss * std::f32::consts::PI).sin() - self.low[side]) * 0.72; // about 9 kHz
        Some(self.low[side] * self.loud)
    }
}
impl Source for Playing {
    fn current_span_len(&self) -> Option<usize> { self.inner.current_span_len() }
    fn channels(&self) -> ChannelCount { self.inner.channels() }
    fn sample_rate(&self) -> SampleRate { self.inner.sample_rate() }
    fn total_duration(&self) -> Option<Duration> { None }
}

// ---------- the game's side

/// The set in the car: the station it is tuned to and the song that is heard now
#[derive(Resource, Default)]
struct Radio { zero: f64, on: Option<(usize, usize, Arc<Wire>)>, /// when the last song was put on
    since: f64, /// the song whose name has been shown
    named: Option<(usize, usize)>, /// seconds the name still stands on the screen
    show: f32, seated: bool, /// seconds since the player got out: the song dies away first
    left: f32 }
/// Try-out: --radio 8,20 presses Q at these seconds
#[derive(Resource, Default)]
pub struct Tuner(pub Vec<f32>);

#[derive(Component)]
struct Sign;
#[derive(Component, Clone, Copy)]
enum Line { Kind, Name, Title }

pub struct RadioPlugin;
impl Plugin for RadioPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Radio>().init_resource::<Tuner>()
            .add_systems(Startup, sign)
            .add_systems(Update, listen);
    }
}

/// The name of the station, at the top in the middle as in the browser game
fn sign(mut commands: Commands, face: Res<Face>) {
    let shadow = TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.7) };
    commands.spawn((Sign, Visibility::Hidden, GlobalZIndex(6), Node { position_type: PositionType::Absolute, width: percent(100), top: px(106), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() })).with_children(|p| { p.spawn((BackgroundColor(crate::ui::PILL), Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..crate::ui::pill() })).with_children(|p| {
        p.spawn((Line::Kind, Text::new(""), font(&face, 15.0), TextColor(Color::srgb_u8(255, 198, 92)), shadow));
        p.spawn((Line::Name, Text::new(""), font(&face, 32.0), shadow));
        p.spawn((Line::Title, Text::new(""), font(&face, 17.0), shadow));
    }); });
}

/// Name of the station for the settings page
pub fn name(at: u8) -> &'static str { STATIONS.get(at as usize).map_or("O‘chiq", |s| s.name) }
/// The next one; after the last the radio is off
pub fn next(at: u8, back: bool) -> u8 { let n = STATIONS.len() as u8 + 1; if back { (at.min(n - 1) + n - 1) % n } else { (at + 1) % n } }

fn listen(speaker: Res<Speaker>, time: Res<Time<Real>>, keys: Res<ButtonInput<KeyCode>>, pads: Query<&Gamepad>, (mode, paused, cover): (Res<State<Mode>>, Res<Paused>, Res<Cover>), me: Option<Res<Me>>, people: Query<&Person>, rides: Query<&Ride>,
    mut settings: ResMut<Settings>, mut radio: ResMut<Radio>, mut tuner: ResMut<Tuner>, mut signs: Query<&mut Visibility, With<Sign>>, mut lines: Query<(&Line, &mut Text)>) {
    let radio = &mut *radio;
    let now = time.elapsed_secs_f64();
    if radio.zero == 0.0 { radio.zero = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1.0, |d| (d.as_secs() % 86_400) as f64) + 1.0; }
    let here = *mode.get() == Mode::Playing && !cover.0;
    let seated = here && me.as_ref().is_some_and(|m| m.rides.is_some_and(|e| rides.get(e).is_ok_and(|r| r.cabin.bike.is_none())) && people.get(m.hero).is_ok_and(|p| p.body.mode == body::Mode::Seat && p.body.alive));

    let mut turned = seated && !radio.seated;
    radio.seated = seated;
    if seated && !paused.0 {
        let trial = tuner.0.first().is_some_and(|t| *t <= time.elapsed_secs()) && { tuner.0.remove(0); true };
        if keys.just_pressed(KeyCode::KeyQ) || trial || pads.iter().any(|p| p.just_pressed(GamepadButton::DPadUp)) {
            settings.station = next(settings.station, keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]));
            settings.save();
            turned = true;
        }
    }

    // the volume follows by itself, softly; a song ends for good only when nobody has listened for a while
    let loud = if seated && !paused.0 { settings.volume as f32 / 100.0 * settings.radio as f32 / 100.0 * 0.62 } else { 0.0 };
    if let Some(o) = &radio.on { o.2.loud.store(loud.to_bits(), Relaxed); }
    radio.left = if seated { 0.0 } else { radio.left + time.delta_secs() };
    let want = (seated || radio.left < 0.7 && radio.on.is_some()).then_some(settings.station as usize).filter(|s| *s < STATIONS.len());
    let over = now - radio.since > 2.0 && radio.on.as_ref().is_some_and(|o| o.2.over.load(Relaxed)); // with no loudspeaker at all it is tried again now and then
    if radio.on.as_ref().map(|o| o.0) != want || over {
        if let Some((_, _, e)) = radio.on.take() { e.stop.store(true, Relaxed); }
        if let Some(s) = want {
            let (n, t) = playing(s, now + radio.zero);
            let (one, (start, long)) = (&STATIONS[s].songs[n], SONGS[s][n]);
            // from the frame of this second on, but never so late that nothing is left
            let at = sync(one.file, start + ((one.file.len() - start) as f64 * (t / long).min(0.995)) as usize).unwrap_or(start);
            let wire = Arc::new(Wire { loud: AtomicU32::new(loud.to_bits()), ..default() });
            if let Some(d) = song(&one.file[at..]) { speaker.once(Playing::new(d, wire.clone())); } else { wire.over.store(true, Relaxed); }
            (radio.on, radio.since) = (Some((s, n, wire)), now);
            if radio.named != Some((s, n)) { info!("radio: {}, {} from {t:.0} s", STATIONS[s].name, one.title); turned = true; }
            radio.named = Some((s, n));
        }
    }

    if turned {
        radio.show = 4.0;
        let on = radio.on.as_ref().map(|o| (&STATIONS[o.0], &STATIONS[o.0].songs[o.1]));
        for (l, mut t) in &mut lines {
            t.0 = match (l, on) { (Line::Kind, Some(s)) => s.0.kind.into(), (Line::Name, Some(s)) => s.0.name.into(), (Line::Title, Some(s)) => format!("{}: {}", s.1.by, s.1.title), (Line::Name, None) => "Radio oʻchiq".into(), _ => String::new() }.replace(['ʻ', 'ʼ'], "‘");
        }
    }
    radio.show -= time.delta_secs();
    let v = if radio.show > 0.0 && seated && !paused.0 { Visibility::Inherited } else { Visibility::Hidden };
    for mut s in &mut signs { if *s != v { *s = v; } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_song_plays_from_the_middle() {
        for (s, all) in STATIONS.iter().zip(SONGS.iter()) {
            for (q, (start, long)) in s.songs.iter().zip(all) {
                assert!((60.0..400.0).contains(long), "{}: {long} s", q.title);
                let at = sync(q.file, start + (q.file.len() - start) / 2).unwrap();
                let d = song(&q.file[at..]).unwrap();
                let (rate, channels) = (d.sample_rate().get() as f64, d.channels().get() as f64);
                let (n, sum) = d.fold((0u64, 0f64), |a, v| (a.0 + 1, a.1 + (v as f64).powi(2)));
                let sec = n as f64 / rate / channels;
                assert!((sec - long / 2.0).abs() < 1.0, "{}: {sec} s are left of {long}", q.title);
                assert!((sum / n as f64).sqrt() > 0.02, "{} is silent", q.title);
            }
        }
    }
    #[test]
    fn stations_run_on() {
        let (a, t) = playing(0, 10.0);
        let (b, u) = playing(0, 15.0);
        assert!(a != b || (u - t - 5.0).abs() < 1e-6);
        assert_eq!((next(4, false), next(0, true), next(0, false)), (0, 4, 1));
    }
}
