//! The small sounds: handle, latch and slam of a door, belt, key, handbrake and gear lever, clothes, steps on whatever is under the shoe, the shutter of a garage,
//! and the air of the city with its birds. Recordings that are all CC0, cut and mixed by `tools/sounds.py` into `assets/foley.ogg`; wind and far traffic are worked out here.
//!
//! A door sounds when the door that is *seen* leaves its lock and falls into it, whoever moves it. A source of its own beside `sound.rs`, which has engines, tyres and crashes.

use crate::car::{Mine, Paused, Ride};
use crate::city::{Eye, Town};
use crate::garage::Shown;
use crate::people::{Dice, Happened, Person, body::{Event, Mode as Does}, hero::Me};
use crate::ui::{Mode, Settings};
use rodio::{ChannelCount, SampleRate, Source};
use bevy::prelude::*;
use shared::physics::{Surface, World as _};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

const SR: f32 = 48000.0;
const BLOCK: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Small { Handle, Open, Stop, Shut, Air, Belt, Unbelt, Key, Brake, Unbrake, Gear, Tick, Tock, Cloth, Clothes, Asphalt, Paving, Grass, Land, Scuff, Shutter, Menu, Bird, Crickets }
/// The same in foley.json
const NAMES: [&str; 24] = ["handle", "open", "stop", "shut", "air", "belt", "unbelt", "key", "brake", "unbrake", "gear", "tick", "tock", "cloth", "clothes", "asphalt", "paving", "grass", "land", "scuff", "shutter", "menu", "bird", "crickets"];

struct Bank { all: Vec<f32>, takes: Vec<Vec<[usize; 2]>> }
static BANK: OnceLock<Bank> = OnceLock::new();
fn bank() -> Bank {
    let index: HashMap<String, Vec<[usize; 2]>> = serde_json::from_slice(include_bytes!("../../../assets/foley.json")).unwrap();
    let mut file = lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(&include_bytes!("../../../assets/foley.ogg")[..])).unwrap();
    let mut all = Vec::new();
    while let Ok(Some(p)) = file.read_dec_packet_itl() { all.extend(p.iter().map(|v| *v as f32 / 32768.0)); }
    Bank { all, takes: NAMES.iter().map(|n| index[*n].clone()).collect() }
}

// ---------- playing them

/// `wait`: seconds until it begins; `dull`: Hz above which the distance has swallowed it
#[derive(Clone, Copy)]
struct Order { what: Small, wait: f32, gain: f32, pan: f32, fast: f32, dull: f32 }
#[derive(Default)]
struct Orders { list: Vec<Order>, volume: f32, wind: f32, hum: f32 }
struct Voice { take: [usize; 2], at: f32, wait: f32, fast: f32, gain: [f32; 2], dull: f32, low: f32 }

/// Noise between two pitches that swells and falls, a little different in each ear
struct Breeze { low: [f32; 2], high: [f32; 2], k: [f32; 2], swell: [f32; 3], at: f32, level: f32 }
impl Breeze {
    fn new(lo: f32, hi: f32, swell: [f32; 3]) -> Breeze { Breeze { low: [0.0; 2], high: [0.0; 2], k: [hi, lo].map(|f| 1.0 - (-TAU * f / SR).exp()), swell, at: 0.0, level: 0.0 } }
    fn add(&mut self, to: f32, dice: &mut Dice, out: &mut [[f32; 2]]) {
        self.at += BLOCK as f32 / SR;
        let s = 0.62 + 0.38 * self.swell.iter().enumerate().map(|(i, f)| (self.at * f * TAU + i as f32 * 2.1).sin()).sum::<f32>() / 3.0;
        for o in out {
            self.level += (to * s - self.level) * 0.00008;
            for c in 0..2 {
                self.low[c] += self.k[0] * (dice.roll() * 2.0 - 1.0 - self.low[c]);
                self.high[c] += self.k[1] * (self.low[c] - self.high[c]);
                o[c] += (self.low[c] - self.high[c]) * self.level;
            }
        }
    }
}

struct Foley(Arc<Mutex<Orders>>);
struct Playing { orders: Arc<Mutex<Orders>>, voices: Vec<Voice>, wind: Breeze, hum: Breeze, echo: Vec<f32>, e: usize, block: [[f32; 2]; BLOCK], i: usize, volume: f32, turn: usize, dice: Dice }
impl Foley {
    fn decoder(&self) -> Playing { Playing { orders: self.0.clone(), voices: Vec::new(), wind: Breeze::new(380.0, 2100.0, [0.071, 0.13, 0.29]), hum: Breeze::new(140.0, 620.0, [0.031, 0.083, 0.17]), echo: vec![0.0; 8192], e: 0, block: [[0.0; 2]; BLOCK], i: BLOCK * 2, volume: 0.0, turn: 0, dice: Dice::new(77) } }
}
impl Playing {
    fn fill(&mut self) {
        let (list, volume, wind, hum) = { let mut o = self.orders.lock().unwrap_or_else(|e| e.into_inner()); (std::mem::take(&mut o.list), o.volume, o.wind, o.hum) };
        self.block = [[0.0; 2]; BLOCK];
        let Some(bank) = BANK.get() else { return };
        for o in list {
            if self.voices.len() >= 40 { self.voices.remove(0); }
            self.turn = self.turn.wrapping_add(1);
            let takes = &bank.takes[o.what as usize];
            self.voices.push(Voice { take: takes[self.turn % takes.len()], at: 0.0, wait: o.wait * SR, fast: o.fast, gain: [o.gain * (1.0 - o.pan.max(0.0) * 0.7), o.gain * (1.0 + o.pan.min(0.0) * 0.7)], dull: 1.0 - (-TAU * o.dull.min(18000.0) / SR).exp(), low: 0.0 });
        }
        if volume == 0.0 && self.volume < 1e-4 { self.voices.clear(); return; }
        for v in &mut self.voices {
            for o in &mut self.block {
                if v.wait > 0.0 { v.wait -= 1.0; continue; }
                let j = v.at as usize;
                if j + 1 >= v.take[1] { break; }
                let (a, b) = (bank.all[v.take[0] + j], bank.all[v.take[0] + j + 1]);
                v.low += (a + (b - a) * v.at.fract() - v.low) * v.dull;
                o[0] += v.low * v.gain[0];
                o[1] += v.low * v.gain[1];
                v.at += v.fast;
            }
        }
        self.voices.retain(|v| v.at as usize + 1 < v.take[1]);
        let n = self.echo.len();
        for o in &mut self.block { // the wall across the street
            let e = |ms: f32| self.echo[(self.e + n - (ms * 48.0) as usize) % n];
            let (l, r) = (e(23.0) * 0.5 - e(61.0) * 0.4, e(31.0) * 0.5 - e(79.0) * 0.4);
            self.echo[self.e] = (o[0] + o[1]) * 0.5 + e(97.0) * 0.2;
            self.e = (self.e + 1) % n;
            *o = [o[0] + l * 0.13, o[1] + r * 0.13];
        }
        self.wind.add(wind, &mut self.dice, &mut self.block);
        self.hum.add(hum, &mut self.dice, &mut self.block);
        for o in &mut self.block { self.volume += (volume - self.volume) * 0.0004; *o = o.map(|v| (v * self.volume).tanh()); }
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

// ---------- the ear

/// Says what is to be heard and where
#[derive(Resource)]
pub struct Little { orders: Arc<Mutex<Orders>>, eye: Vec3, right: Vec3, dice: Dice }
impl Little {
    pub fn say(&mut self, what: Small, at: Vec3, gain: f32) { self.later(what, at, gain, 1.0, 0.0); }
    /// `fast`: how much faster and higher than recorded, `wait`: seconds from now
    pub fn later(&mut self, what: Small, at: Vec3, gain: f32, fast: f32, wait: f32) {
        let d = (at.distance(self.eye) - 5.0).max(0.0);
        // the ground is between the street and somebody in the metro
        let under = ((-1.5 - at.y.min(self.eye.y)) / 4.0).min((at.y - self.eye.y).abs() / 4.0).clamp(0.0, 1.0);
        let gain = gain / (1.0 + d / 9.0) * (1.0 - 0.97 * under);
        if gain < 0.02 { return; }
        let pan = (at - self.eye).normalize_or_zero().dot(self.right) * (d / 10.0).min(1.0);
        self.order(Order { what, wait, gain, pan, fast, dull: 18000.0 / (1.0 + d / 35.0) });
    }
    /// In the cabin or on the screen: always close
    pub fn close(&mut self, what: Small, gain: f32, wait: f32) { self.order(Order { what, wait, gain, pan: 0.0, fast: 1.0, dull: 18000.0 }); }
    fn order(&mut self, o: Order) {
        debug!("{:?} {:.2} in {:.2} s", o.what, o.gain, o.wait);
        let fast = o.fast * self.dice.between(0.96, 1.04);
        let mut l = self.orders.lock().unwrap_or_else(|e| e.into_inner());
        if l.volume > 0.0 && l.list.len() < 48 { l.list.push(Order { fast, ..o }); }
    }
}

/// Whether the engine of a car runs. It is started when the driver sits and turned off when they get out; a car that was taken while it ran runs on
#[derive(Default)]
struct Engine { runs: bool, starts: f32, alone: f32 }
/// Seconds of the starter
const START: f32 = 0.5;
#[derive(Resource, Default)]
pub struct Engines(HashMap<Entity, Engine>);
impl Engines {
    /// For the engine's voice: runs, and the starter turns it
    pub fn of(&self, e: Entity) -> (f64, f64) { self.0.get(&e).map_or((1.0, 0.0), |e| if e.runs { (1.0, 0.0) } else { (0.0, (e.starts > 0.0) as u8 as f64) }) }
}
impl Engine {
    /// What the driver does; none is a driver of the street, who is only drawn, or nobody at all
    fn step(&mut self, dt: f32, driver: Option<Does>, on: bool, electric: bool) {
        self.alone = if driver.is_some() || on { 0.0 } else { self.alone + dt };
        match driver {
            Some(Does::Seat) if !self.runs => { self.starts += dt; if self.starts > START || electric { (self.runs, self.starts) = (true, 0.0); } }
            Some(Does::Exit) => (self.runs, self.starts) = (false, 0.0),
            None if on => self.runs = true,
            None if self.alone > 2.5 => (self.runs, self.starts) = (false, 0.0), // while a driver is dragged out nobody sits there for a moment
            _ => {}
        }
    }
}

pub struct FoleyPlugin;
impl Plugin for FoleyPlugin {
    fn build(&self, app: &mut App) {
        let orders = Arc::new(Mutex::new(Orders::default()));
        std::thread::Builder::new().name("small sounds".into()).spawn(|| { BANK.get_or_init(bank); }).ok();
        let mine = Foley(orders.clone());
        app.world_mut().get_resource_or_init::<crate::speaker::Speaker>().always(move || mine.decoder());
        app.insert_resource(Little { orders: orders.clone(), eye: Vec3::ZERO, right: Vec3::X, dice: Dice::new(5) }).init_resource::<Engines>()
            .add_systems(PreUpdate, hear)
            .add_systems(PostUpdate, (cars, folk, cabin, air, shutter).chain().in_set(Heard).run_if(in_state(Mode::Playing)).run_if(resource_exists::<Me>));
    }
}
/// Before `sound.rs` listens
#[derive(SystemSet, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Heard;

fn hear(mut ears: ResMut<Little>, mode: Res<State<Mode>>, paused: Res<Paused>, settings: Res<Settings>, eye: Res<Eye>, camera: Query<&Transform, With<Camera3d>>) {
    let volume = if *mode.get() == Mode::Playing { settings.volume as f32 * settings.effects as f32 / 1e4 * if paused.0 { 0.25 } else { 1.0 } } else { 0.0 };
    { let mut o = ears.orders.lock().unwrap_or_else(|e| e.into_inner()); o.volume = volume; if volume == 0.0 { (o.wind, o.hum) = (0.0, 0.0); o.list.clear(); } }
    ears.eye = eye.0;
    if let Ok(t) = camera.single() { ears.right = *t.right(); }
}

/// Bigger cars have deeper doors
fn pitch(mass: f64) -> f32 { ((1180.0 / mass) as f32).powf(0.13).clamp(0.74, 1.14) }
fn heavy(r: &Ride) -> bool { r.spec().mass > 5500.0 }

/// Doors and engines, by what is seen of them
fn cars(time: Res<Time>, mut ears: ResMut<Little>, mut engines: ResMut<Engines>, people: Query<&Person>, mut rides: Query<(Entity, &Ride, &Shown, Option<&mut Mine>)>, mut was: Local<HashMap<Entity, f32>>) {
    engines.0.retain(|e, _| rides.contains(*e));
    was.retain(|e, _| rides.contains(*e));
    for (e, r, s, mine) in &mut rides {
        let driver = r.driver().or(r.at_wheel).and_then(|p| people.get(p).ok()).map(|p| p.body.mode);
        // whoever is first seen with somebody at the wheel has been driving already
        let new = !engines.0.contains_key(&e);
        let engine = engines.0.entry(e).or_default();
        if new && r.rpm > 0.0 && matches!(driver, None | Some(Does::Seat)) { engine.runs = true; }
        engine.step(time.delta_secs(), driver, r.rpm > 0.0, r.voice().cylinders == 0);
        let old = was.insert(e, s.opened).unwrap_or(s.opened);
        if old == s.opened { continue; }
        let (at, k) = (r.vehicle.outside(r.cabin.door(0) * Vec3::new(0.8, 0.0, 1.0) + Vec3::Y * 0.8).as_vec3(), pitch(r.spec().mass));
        if old < 0.012 && s.opened >= 0.012 { ears.later(Small::Open, at, 0.95, k, 0.0); if heavy(r) { ears.later(Small::Air, at, 0.6, 1.0, 0.05); } }
        if old < 0.95 && s.opened >= 0.95 { ears.later(Small::Stop, at, 0.9, k, 0.0); }
        if old > 0.012 && s.opened <= 0.012 {
            ears.later(Small::Shut, at, 0.9, k, 0.0);
            // the slam goes through the whole body: about 25 kg at 2 m/s
            if let Some(mut m) = mine && r.driver().is_some() { let (j, a) = (r.turn * Vec3::new(-50.0, -12.0, 0.0), r.turn * Vec3::new(r.cabin.size.x / 2.0, 0.5, 0.0)); m.car.kick(j.to_array().map(f64::from), a.to_array().map(f64::from)); }
        }
    }
}

/// What people do with hands, feet and clothes
fn folk(town: Res<Town>, me: Res<Me>, mut ears: ResMut<Little>, people: Query<(Entity, &Person)>, rides: Query<(&Ride, Option<&Shown>)>, mut told: MessageReader<Happened>, mut was: Local<HashMap<Entity, (Does, Option<u8>)>>) {
    was.retain(|e, _| people.contains(*e));
    for h in told.read() {
        let d = h.at.distance(ears.eye);
        if d > 60.0 { continue; }
        let own = h.who == me.hero;
        match h.what {
            Event::Foot(v) => {
                let (x, y, z) = (h.at.x as f64, h.at.y as f64 - 0.9, h.at.z as f64);
                let ground = if y < -2.0 { Small::Paving } else { match town.city.surface_at(x, z, y) { Surface::Asphalt => Small::Asphalt, Surface::Paving => Small::Paving, _ => Small::Grass } };
                let loud = (0.2 + v * 0.13).min(1.15) * if own { 1.0 } else { 0.8 };
                ears.say(ground, h.at, loud);
                if v > 2.6 && (own || d < 7.0) { ears.later(Small::Cloth, h.at, 0.28 + v * 0.05, 1.0, 0.03); }
            }
            Event::Jump => { ears.say(Small::Clothes, h.at, 0.7); ears.say(Small::Scuff, h.at, 0.8); }
            Event::Thud(v) if v > 2.0 => { ears.later(Small::Clothes, h.at, (v / 7.0).min(1.0), 0.95, 0.0); ears.later(Small::Scuff, h.at, (v / 8.0).min(1.0), 0.9, 0.06); }
            // only the driver's door is a part of its own, the others are heard
            Event::Door(open) if was.get(&h.who).and_then(|w| w.1).is_some_and(|n| n > 0) => ears.say(if open { Small::Open } else { Small::Shut }, h.at, 0.85),
            _ => {}
        }
        if let Event::Foot(v) = h.what && v > 3.6 && people.get(h.who).is_ok_and(|p| p.1.body.speed < 3.0) { ears.say(Small::Land, h.at, (v / 6.0).min(1.0)); }
    }
    for (e, p) in &people {
        let (now, seat) = (p.body.mode, p.body.seat);
        let old = was.insert(e, (now, seat.map(|s| s.n)));
        let Some((before, _)) = old else { continue };
        if before == now { continue; }
        let at = p.body.chest().as_vec3();
        if at.distance(ears.eye) > 30.0 { continue; }
        let ride = seat.and_then(|s| rides.get(s.car).ok());
        let k = ride.map_or(1.0, |r| pitch(r.0.spec().mass));
        let own = e == me.hero;
        let bike = ride.is_some_and(|r| r.0.cabin.bike.is_some());
        match (before, now) {
            (Does::ToCar | Does::Walk, Does::Enter) if bike => for (w, t) in [(Small::Clothes, 0.25), (Small::Cloth, 0.9)] { ears.later(w, at, 0.8, 0.95, t); }, // no door, no belt
            (Does::Enter, Does::Seat) if bike => {}
            (Does::Seat, Does::Exit) if bike => ears.later(Small::Clothes, at, 0.8, 1.0, 0.3),
            (Does::ToCar | Does::Walk, Does::Enter | Does::Pull) => { ears.later(Small::Handle, at, 0.9, k, 0.06); if now == Does::Enter { sits(&mut ears, at); } else { ears.later(Small::Clothes, at, 1.0, 1.0, 0.45); } }
            (Does::Pull, Does::Enter) => sits(&mut ears, at),
            (Does::Seat, Does::Pulled) => { ears.say(Small::Unbelt, at, 0.7); ears.later(Small::Clothes, at, 1.0, 1.05, 0.05); }
            (Does::Enter, Does::Seat) if own => ears.close(Small::Belt, 0.8, 0.62),
            (Does::Seat, Does::Exit) => { if own { ears.close(Small::Unbelt, 0.8, 0.0); } ears.later(Small::Clothes, at, 0.8, 1.0, 0.3); ears.later(Small::Cloth, at, 0.8, 0.9, 0.72); }
            (Does::Fall, Does::Rise) => for (w, t, g) in [(Small::Scuff, 0.05, 0.9), (Small::Clothes, 0.15, 0.9), (Small::Cloth, 0.7, 0.8), (Small::Scuff, 0.85, 0.7), (Small::Clothes, 1.25, 0.7)] { ears.later(w, at, g, 0.95, t); },
            _ => {}
        }
    }
}
/// Slides into the seat
fn sits(ears: &mut Little, at: Vec3) { ears.later(Small::Clothes, at, 0.85, 0.95, 0.5); ears.later(Small::Cloth, at, 0.9, 0.85, 0.95); }

/// What the hands of the player do at the wheel
#[derive(Default)]
struct Hands { car: Option<Entity>, brake: bool, gear: i32, flash: bool }
fn cabin(time: Res<Time>, me: Res<Me>, paused: Res<Paused>, mut ears: ResMut<Little>, engines: Res<Engines>, rides: Query<(&Ride, &Mine)>, mut h: Local<Hands>) {
    let Some((e, (r, m))) = me.drives.and_then(|e| Some((e, rides.get(e).ok()?))) else { h.car = None; return };
    if paused.0 { return; }
    let runs = engines.0.get(&e).is_none_or(|x| x.runs);
    if h.car != Some(e) { *h = Hands { car: Some(e), brake: true, gear: m.car.gear, flash: false }; if !runs { ears.close(Small::Key, 0.8, 0.0); } }
    let brake = m.controls.handbrake > 0.5;
    if brake != h.brake {
        h.brake = brake;
        if heavy(r) { ears.close(Small::Air, if brake { 0.8 } else { 0.6 }, if !runs { 0.7 } else { 0.0 }); } else { ears.close(if brake { Small::Brake } else { Small::Unbrake }, 0.75, if !runs { 0.7 } else { 0.0 }); }
    }
    if m.car.gear != h.gear && r.voice().cylinders > 0 { ears.close(Small::Gear, if h.gear.signum() != m.car.gear.signum() { 0.95 } else if heavy(r) { 0.8 } else { 0.5 }, 0.0); }
    h.gear = m.car.gear;
    let flash = r.blink != 0 && time.elapsed_secs() % 0.76 < 0.4;
    if flash != h.flash { h.flash = flash; ears.close(if flash { Small::Tick } else { Small::Tock }, 0.8, 0.0); }
}

/// The garage opens and closes behind the dark screen
fn shutter(visit: Res<crate::tuning::Visit>, mut ears: ResMut<Little>, mut was: Local<bool>) { let now = visit.moves(); if now && !*was { ears.close(Small::Shutter, 0.8, 0.0); } *was = now; }

/// Wind and birds where it is green, far traffic near big streets. Nothing of it below the ground
fn air(time: Res<Time>, day: Res<crate::day::Day>, town: Res<Town>, me: Res<Me>, mut ears: ResMut<Little>, rides: Query<&Ride>, mut next: Local<(f32, f32, f32)>) {
    let at = ears.eye;
    let out = at.y > -2.0;
    let (green, street, since) = &mut *next;
    *since -= time.delta_secs();
    // eight looks around are enough, and now and then is often enough
    if *green == 0.0 || (time.elapsed_secs() * 2.0).fract() < time.delta_secs() * 2.0 {
        let look = |r: f32, i: i32| { let a = i as f32 * TAU / 8.0; (at.x as f64 + (a.sin() * r) as f64, at.z as f64 + (a.cos() * r) as f64) };
        *green = 0.08 + (0..8).filter(|i| { let (x, z) = look(22.0, *i); town.city.surface_at(x, z, 0.0) == Surface::Grass }).count() as f32 / 8.0;
        *street = town.city.road_at(at.x as f64, at.z as f64, 0.0).map_or(0.0, |(r, d)| (r.rank.max(0) as f32 / 5.0).min(1.0) / (1.0 + d as f32 / 30.0));
    }
    let speed = me.rides.and_then(|e| rides.get(e).ok()).map_or(0.0, |r| r.vehicle.speed.length());
    let quiet = out as u8 as f32 / (1.0 + speed / 12.0);
    { let mut o = ears.orders.lock().unwrap_or_else(|e| e.into_inner()); (o.wind, o.hum) = ((0.05 + 0.09 * green.min(1.0)) * quiet, (0.07 + 0.12 * *street) * quiet); }
    if *since > 0.0 { return; }
    *since = ears.dice.between(0.5, 5.5) / (0.35 + *green);
    if !out || speed > 14.0 || day.light.night > 0.4 || day.rain > 0.2 { return; }
    let (a, d, h) = (ears.dice.between(0.0, TAU), ears.dice.between(9.0, 34.0), ears.dice.between(3.0, 8.0));
    let fast = ears.dice.between(0.9, 1.12);
    ears.later(Small::Bird, at + Vec3::new(a.sin() * d, h, a.cos() * d), 0.9, fast, 0.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn above(x: &[f32]) -> f32 { // the loudest 50 ms of what a small speaker gives
        let (k, mut l, mut m) = (1.0 - (-TAU * 300.0 / SR).exp(), [0.0f32; 2], 0.0f32);
        let y: Vec<f32> = x.iter().map(|v| { l[0] += k * (v - l[0]); let h = v - l[0]; l[1] += k * (h - l[1]); h - l[1] }).collect();
        for c in y.chunks(2400) { m = m.max((c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()); }
        m
    }

    /// Everything is there, can be heard on a laptop and ends; FOLEY=/tmp/foley.raw writes it all one after another, 48 kHz, two channels
    #[test]
    fn everything_can_be_heard() {
        let b = BANK.get_or_init(bank);
        for (n, t) in NAMES.iter().zip(&b.takes) { assert!(!t.is_empty() && t.iter().all(|t| t[0] + t[1] <= b.all.len()), "{n}"); }
        let orders = Arc::new(Mutex::new(Orders { volume: 1.0, ..default() }));
        let mut p = Foley(orders.clone()).decoder();
        let mut out: Vec<f32> = p.by_ref().take(SR as usize).collect();
        for (i, n) in NAMES.iter().enumerate() {
            let what = [Small::Handle, Small::Open, Small::Stop, Small::Shut, Small::Air, Small::Belt, Small::Unbelt, Small::Key, Small::Brake, Small::Unbrake, Small::Gear, Small::Tick, Small::Tock, Small::Cloth, Small::Clothes, Small::Asphalt, Small::Paving, Small::Grass, Small::Land, Small::Scuff, Small::Shutter, Small::Menu, Small::Bird, Small::Crickets][i];
            assert_eq!(what as usize, i);
            orders.lock().unwrap().list.push(Order { what, wait: 0.0, gain: 1.0, pan: 0.0, fast: 1.0, dull: 18000.0 });
            let part: Vec<f32> = p.by_ref().take(SR as usize * 2 * 11).collect();
            let left: Vec<f32> = part.iter().step_by(2).copied().collect();
            assert!(above(&left) > 0.02 && left.iter().all(|v| v.abs() < 1.0), "{n}: {}", above(&left));
            assert!(left[left.len() - 2000..].iter().all(|v| v.abs() < 1e-3), "{n} does not end");
            out.extend(part.iter().take(SR as usize * 4));
        }
        orders.lock().unwrap().wind = 0.14;
        orders.lock().unwrap().hum = 0.19;
        let calm: Vec<f32> = p.take(SR as usize * 2 * 8).skip(SR as usize * 6).step_by(2).collect();
        assert!((0.002..0.05).contains(&above(&calm)), "the air: {}", above(&calm));
        if let Ok(p) = std::env::var("FOLEY") { std::fs::write(p, out.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()).unwrap(); }
    }

    #[test]
    fn engines_start_and_stop() {
        let mut e = Engine::default();
        let run = |e: &mut Engine, d, on, s: f32| for _ in 0..(s * 60.0) as i32 { e.step(1.0 / 60.0, d, on, false); };
        run(&mut e, Some(Does::Enter), true, 1.4);
        assert!(!e.runs && e.starts == 0.0, "nobody is at the key yet");
        run(&mut e, Some(Does::Seat), true, 0.3);
        assert!(!e.runs && e.starts > 0.0);
        run(&mut e, Some(Does::Seat), true, 0.3);
        assert!(e.runs);
        run(&mut e, Some(Does::Exit), true, 0.1);
        assert!(!e.runs);
        // taken from somebody of the street while it runs
        run(&mut e, None, true, 0.1);
        run(&mut e, None, false, 0.6);
        run(&mut e, Some(Does::Enter), true, 1.0);
        assert!(e.runs && e.starts == 0.0);
    }
}
