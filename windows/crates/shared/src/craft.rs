//! How a small helicopter, a propeller plane and a motor boat move: easy to steer rather than exact, but with weight, wind and damage.

use crate::city::City;
use crate::physics::{Hit, World as _};
use crate::water::Water;
use std::collections::HashMap;

type V3 = [f64; 3];
const G: f64 = 9.81;

/// Trees, poles and wires, for whoever flies among them
#[derive(Default)]
pub struct Aloft { /// x, z, half its width, height
    trees: HashMap<(i32, i32), Vec<[f32; 4]>>, posts: HashMap<(i32, i32), Vec<[f32; 2]>>, wires: HashMap<(i32, i32), Vec<[[f32; 3]; 2]>> }
const CELL: f64 = 20.0;
fn cell(x: f64, z: f64) -> (i32, i32) { ((x / CELL).floor() as i32, (z / CELL).floor() as i32) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Snag { Tree, Post, Wire }
impl Aloft {
    /// `lamps`: place first; `lines`: two points each; `trees`: place, width, height
    pub fn add(&mut self, lamps: &[[f32; 5]], lines: &[[f32; 3]], trees: impl Iterator<Item = [f32; 4]>) {
        for l in lamps { self.posts.entry(cell(l[0] as f64, l[1] as f64)).or_default().push([l[0], l[1]]); }
        for w in lines.as_chunks::<2>().0 { self.wires.entry(cell((w[0][0] + w[1][0]) as f64 / 2.0, (w[0][2] + w[1][2]) as f64 / 2.0)).or_default().push(*w); }
        for t in trees { self.trees.entry(cell(t[0] as f64, t[1] as f64)).or_default().push([t[0], t[1], t[2] * 0.5, t[3]]); }
    }
    /// A tile goes: its corner and its side
    pub fn clear(&mut self, x: f64, z: f64, side: f64) {
        let ((i, j), n) = (cell(x + 1.0, z + 1.0), (side / CELL) as i32);
        for k in (i..i + n).flat_map(|a| (j..j + n).map(move |b| (a, b))) { self.trees.remove(&k); self.posts.remove(&k); self.wires.remove(&k); }
    }
    /// How many trees stand within about so many metres
    pub fn trees(&self, x: f64, z: f64, r: f64) -> usize { let n = (r / CELL).round() as i32; let (i, j) = cell(x, z); (i - n..=i + n).flat_map(|a| (j - n..=j + n).map(move |b| (a, b))).filter_map(|k| self.trees.get(&k)).map(Vec::len).sum() }
    /// What a ball touches
    pub fn touches(&self, [x, y, z]: V3, r: f64) -> Option<(Snag, V3)> {
        let (i, j) = cell(x, z);
        for k in (i - 1..=i + 1).flat_map(|a| (j - 1..=j + 1).map(move |b| (a, b))) {
            for w in self.wires.get(&k).into_iter().flatten() {
                let [a, b] = w.map(|p| p.map(f64::from));
                let d: V3 = std::array::from_fn(|i| b[i] - a[i]);
                let u = (((x - a[0]) * d[0] + (y - a[1]) * d[1] + (z - a[2]) * d[2]) / d.iter().map(|v| v * v).sum::<f64>().max(1e-6)).clamp(0.0, 1.0);
                let q: V3 = std::array::from_fn(|i| a[i] + d[i] * u);
                if (x - q[0]).powi(2) + (y - q[1]).powi(2) + (z - q[2]).powi(2) < r * r { return Some((Snag::Wire, q)); }
            }
            for p in self.posts.get(&k).into_iter().flatten() { if y < 9.6 + r * 0.5 && (x - p[0] as f64).hypot(z - p[1] as f64) < r + 0.1 { return Some((Snag::Post, [p[0] as f64, y.min(9.4), p[1] as f64])); } }
            for t in self.trees.get(&k).into_iter().flatten() {
                let h = t[3] as f64;
                // a crown like an egg, the trunk below it
                let (w, e) = (t[2] as f64 * 0.8, (y - h * 0.6) / (h * 0.4 + r * 0.6));
                if e.abs() < 1.0 && (x - t[0] as f64).hypot(z - t[1] as f64) < w * (1.0 - e * e).sqrt() + r * 0.7 { return Some((Snag::Tree, [t[0] as f64, y, t[1] as f64])); }
            }
        }
        None
    }
    /// Free of trees, poles and wires up to this far
    pub fn open(&self, x: f64, z: f64, r: f64) -> bool { let n = (r / CELL).ceil() as i32; let (i, j) = cell(x, z); (i - n..=i + n).flat_map(|a| (j - n..=j + n).map(move |b| (a, b))).all(|k| self.trees.get(&k).into_iter().flatten().all(|t| (t[0] as f64 - x).hypot(t[1] as f64 - z) > r + t[2] as f64 * 0.6) && self.posts.get(&k).into_iter().flatten().all(|t| (t[0] as f64 - x).hypot(t[1] as f64 - z) > r) && self.wires.get(&k).into_iter().flatten().flatten().all(|t| (t[0] as f64 - x).hypot(t[2] as f64 - z) > r)) }
}

/// What a helicopter meets
pub trait Sky {
    /// Highest ground, roof or water that is not above `y`; and whether it is water
    fn floor(&self, x: f64, z: f64, y: f64) -> (f64, bool);
    fn wall(&self, x: f64, z: f64, r: f64, y: f64) -> Option<Hit>;
    /// How deep somebody is in the last stretch before the end of the city, towards its middle
    fn edge(&self, _x: f64, _z: f64) -> [f64; 2] { [0.0; 2] }
    fn snag(&self, p: V3, r: f64) -> Option<(Snag, V3)>;
}
impl Sky for (&City, &Aloft) {
    fn floor(&self, x: f64, z: f64, y: f64) -> (f64, bool) {
        let h = self.0.height_at(x, z, y);
        let r = if y > 1.0 { self.0.roof_at(x, z) } else { 0.0 };
        let r = if r <= y + 0.6 { r } else { 0.0 };
        if h.max(r) <= 0.0 && self.0.water.depth(x, z) > 0.5 { (0.0, true) } else { (h.max(r).max(0.0), false) }
    }
    fn wall(&self, x: f64, z: f64, r: f64, y: f64) -> Option<Hit> {
        self.0.wall_at(x, z, r, y)
    }
    fn edge(&self, x: f64, z: f64) -> [f64; 2] { let of = |v: f64, lo: f64, hi: f64| (lo + RIM - v).max(0.0) - (v - hi + RIM).max(0.0); [of(x, self.0.low[0], self.0.high[0]), of(z, self.0.low[1], self.0.high[1])] }
    fn snag(&self, p: V3, r: f64) -> Option<(Snag, V3)> { self.1.touches(p, r) }
}

/// What the pilot asks for, each -1 to 1: up, nose to the left, ahead, to the right
#[derive(Clone, Copy, Default, Debug)]
pub struct Stick { pub up: f64, pub yaw: f64, pub ahead: f64, pub side: f64 }

/// Metres a second that the skids take without harm
pub const SOFT: f64 = 3.2;
/// So far before the end of the city whoever flies is pushed back
const RIM: f64 = 130.0;
/// Nothing flies higher
pub const CEILING: f64 = 420.0;

/// Where it struck, and how hard: m/s
#[derive(Clone, Copy, Debug)]
pub struct Knock { pub at: V3, pub power: f64, pub snag: Option<Snag> }

#[derive(Clone, Debug)]
pub struct Heli {
    /// between the skids on the ground
    pub p: V3, pub v: V3, /// heading, nose down, right side down
    pub yaw: f64, pub pitch: f64, pub roll: f64, spin: [f64; 3],
    /// speed of the rotor, 0 to 1
    pub rotor: f64, pub health: f64, pub ground: bool, pub wet: bool, pub wreck: bool, pub knocks: Vec<Knock>, time: f64, rest: f64, wait: f64,
    /// height above whatever is below, and how hard the rotor works, for the ears
    pub above: f64, pub load: f64,
}
impl Heli {
    pub fn new(p: V3, yaw: f64) -> Heli { Heli { p, v: [0.0; 3], yaw, pitch: 0.0, roll: 0.0, spin: [0.0; 3], rotor: 0.0, health: 100.0, ground: true, wet: false, wreck: false, knocks: Vec::new(), time: 0.0, rest: 0.0, wait: 0.0, above: 0.0, load: 0.0 } }
    pub fn spin(&self) -> f64 { self.spin[0] }
    pub fn flat(&self) -> f64 { self.v[0].hypot(self.v[2]) }
    fn hurt(&mut self, at: V3, power: f64, harm: f64, snag: Option<Snag>) { self.health = (self.health - harm).max(0.0); self.knocks.push(Knock { at, power, snag }); }

    /// `manned`: somebody holds the stick; otherwise the engine stops
    pub fn step(&mut self, sky: &dyn Sky, dt: f64, stick: Option<Stick>) {
        self.rest = (self.rest + dt).min(0.5);
        const H: f64 = 1.0 / 120.0;
        while self.rest >= H { self.rest -= H; self.tick(sky, H, stick); }
    }

    fn tick(&mut self, sky: &dyn Sky, dt: f64, stick: Option<Stick>) {
        self.time += dt;
        self.wait -= dt;
        if self.wreck { self.rotor = (self.rotor - dt * 0.5).max(0.0); }
        let on = stick.is_some() && !self.wreck && self.health > 0.0 && !self.wet;
        self.rotor = (self.rotor + if on { dt / 3.2 } else { -dt / 8.0 }).clamp(0.0, 1.0);
        let s = stick.filter(|_| on).unwrap_or_default();
        let lift = ((self.rotor - 0.7) / 0.25).clamp(0.0, 1.0);
        let (floor, wet) = sky.floor(self.p[0], self.p[2], self.p[1]);
        let h = self.p[1] - floor;
        self.above = h;
        let (sn, cs) = self.yaw.sin_cos();
        let (ahead, right) = (self.v[0] * sn + self.v[2] * cs, -self.v[0] * cs + self.v[2] * sn);

        // tilt. With the stick let go it brings itself to a standstill
        let auto = |v: f64| (-v * 0.055).clamp(-0.24, 0.24);
        let (mut pitch, mut roll) = (if s.ahead == 0.0 { auto(ahead) } else { s.ahead * 0.4 }, if s.side == 0.0 { auto(right) } else { s.side * 0.42 });
        let low = (h / 2.5).clamp(0.0, 1.0); // near the ground the nose may not dig in
        if self.ground || !on { (pitch, roll) = if self.ground { (0.0, 0.0) } else { (0.12, 0.25) }; } else { pitch *= 0.45 + 0.55 * low; roll *= 0.45 + 0.55 * low; }
        for (a, w, to) in [(&mut self.pitch, 1, pitch), (&mut self.roll, 2, roll)] { self.spin[w] += ((to - *a) * 11.0 - self.spin[w] * 5.6) * dt; *a += self.spin[w] * dt; }
        let fast = (ahead / 12.0).clamp(0.0, 1.0);
        let turn = if on { s.yaw * 1.35 * (1.0 - 0.35 * fast) - self.roll.tan() * G / ahead.max(12.0) * fast } else if self.wreck && !self.ground { 2.4 } else { 0.0 };
        self.spin[0] += (turn * (if self.ground { lift * 0.3 } else { 1.0 }) - self.spin[0]) * dt * 3.0;
        self.yaw += self.spin[0] * dt;

        // up and down: the key asks for a speed; the air under the rotor carries near the ground
        let climb = if s.up > 0.0 { s.up * 9.0 * ((CEILING - self.p[1]) / 40.0).clamp(0.0, 1.0) } else { (s.up * 7.5).max(-(3.7 + h * 0.8)) };
        let free = -G - 0.055 * self.v[1] * self.v[1].abs() * self.rotor; // an engine that is off lets it down like a falling leaf, and still too fast
        let ay = ((climb - self.v[1]) * 2.6).clamp(-7.0, 7.5) * lift + free * (1.0 - lift);
        let up = (G + ay).max(0.0) * lift;
        self.load = (0.45 + ay * 0.05 + self.flat() * 0.004).clamp(0.1, 1.0) * self.rotor;
        let (tp, tr) = (self.pitch.clamp(-0.7, 0.7).tan(), self.roll.clamp(-0.7, 0.7).tan());
        let (fa, fr) = if self.ground { (0.0, 0.0) } else { (up * tp, up * tr) };
        let drag = 0.012 + 0.0012 * self.flat();
        // gusts, stronger higher up
        let gust = |a: f64, b: f64| ((self.time * a).sin() + (self.time * b + 1.7).sin()) * 0.16 * (self.p[1] / 40.0).clamp(0.0, 1.5);
        let (wx, wz) = if self.ground { (0.0, 0.0) } else { (gust(0.37, 0.83), gust(0.29, 0.71)) };
        self.v[0] += (fa * sn - fr * cs - self.v[0] * drag + wx) * dt;
        self.v[2] += (fa * cs + fr * sn - self.v[2] * drag + wz) * dt;
        self.v[1] += ay * dt;
        // the city ends: a wind that nobody flies against brings everything back
        let e = sky.edge(self.p[0], self.p[2]);
        for (i, e) in [(0, e[0]), (2, e[1])] { if e != 0.0 { self.v[i] += (e * 0.32 - if e * self.v[i] > 0.0 { self.v[i] * 0.5 } else { 0.0 }) * dt; } }
        for i in 0..3 { self.p[i] += self.v[i] * dt; }

        // houses: the rotor reaches 4 m to every side
        for (r, y) in [(4.3, 2.6), (1.7, 0.8)] {
            let Some(w) = sky.wall(self.p[0], self.p[2], r, self.p[1] + y) else { continue };
            let into = -(self.v[0] * w.nx + self.v[2] * w.nz);
            (self.p[0], self.p[2]) = (w.x, w.z);
            if into > 0.0 { self.v[0] += w.nx * into * 1.3; self.v[2] += w.nz * into * 1.3; }
            if self.wait <= 0.0 && into > 0.6 { self.wait = 0.25; let at = [self.p[0] - w.nx * r, self.p[1] + y, self.p[2] - w.nz * r]; self.hurt(at, into, if r > 3.0 { 3.0 } else { 0.0 } + into * into * 0.7, None); }
        }
        if !self.ground && let Some((what, at)) = sky.snag([self.p[0], self.p[1] + 1.8, self.p[2]], 2.6) {
            let speed = self.v.iter().map(|v| v * v).sum::<f64>().sqrt();
            let k = match what { Snag::Tree => 1.6, Snag::Post => 6.0, Snag::Wire => 2.5 };
            for v in &mut self.v { *v *= 1.0 - (k * dt).min(0.5); }
            if self.wait <= 0.0 { self.wait = 0.35; self.hurt(at, speed.max(1.0), match what { Snag::Tree => 2.0 + speed * 0.7, Snag::Post => 8.0 + speed * 1.8, Snag::Wire => 14.0 + speed * 0.8 }, Some(what)); }
        }
        // the ground, a roof, the water
        let (floor, _) = sky.floor(self.p[0], self.p[2], self.p[1].max(floor)); // not through a thin roof
        if self.p[1] <= floor {
            self.p[1] = floor;
            let down = -self.v[1];
            if !self.ground {
                let slide = (self.flat() - 5.0).max(0.0);
                let hard = (down - SOFT).max(0.0) + slide * 0.5;
                if hard > 0.0 { self.hurt(self.p, down + slide * 0.5, hard * hard * 4.5 + slide * 1.2, None); } else if down > 0.4 { self.knocks.push(Knock { at: self.p, power: 0.3, snag: None }); }
            }
            self.v[1] = self.v[1].max(0.0);
            self.ground = climb <= 0.05 || lift < 1.0;
            let k = 1.0 - (dt * 3.0).min(1.0);
            if self.ground { self.v[0] *= k; self.v[2] *= k; }
            if wet { self.wet = true; }
        } else if self.p[1] > floor + 0.08 { self.ground = false; self.wet = false; }
        if self.wet { self.health = (self.health - dt * 9.0).max(0.0); }
        if self.health < 20.0 && !self.wreck { self.health = (self.health - dt * 1.8).max(0.0); }
        if self.health <= 0.0 && !self.wreck { self.wreck = true; }
    }
}

/// Metres a second: slower than that the wing of the plane carries nothing
pub const STALL: f64 = 22.0;
/// Sinking that its wheels take without harm
pub const WHEELS: f64 = 3.4;
const LIFT: f64 = 0.01308;
const PULL: f64 = 4.2;
const FASTEST: f64 = 83.7;

/// A propeller plane: whoever lets go of the stick flies level, at 90 km/h it takes off, too slow with the nose up it stalls. The same numbers as in physics.js of the site
#[derive(Clone, Debug)]
pub struct Plane {
    /// on the ground between the wheels
    pub p: V3, pub v: V3, /// heading, nose down, right side down
    pub yaw: f64, pub pitch: f64, pub roll: f64, spin: [f64; 3],
    /// throttle, and the speed of the propeller, 0 to 1
    pub gas: f64, pub rotor: f64, pub health: f64, pub ground: bool, pub wet: bool, pub wreck: bool, /// the wing has let go
    pub stall: bool, /// the end of the city turns it round
    pub turns: bool, pub knocks: Vec<Knock>, time: f64, rest: f64, wait: f64, pub above: f64, pub load: f64,
}
impl Plane {
    pub fn new(p: V3, yaw: f64) -> Plane { Plane { p, v: [0.0; 3], yaw, pitch: 0.0, roll: 0.0, spin: [0.0; 3], gas: 0.0, rotor: 0.0, health: 100.0, ground: true, wet: false, wreck: false, stall: false, turns: false, knocks: Vec::new(), time: 0.0, rest: 0.0, wait: 0.0, above: 0.0, load: 0.0 } }
    pub fn spin(&self) -> f64 { self.spin[0] }
    pub fn flat(&self) -> f64 { self.v[0].hypot(self.v[2]) }
    fn hurt(&mut self, at: V3, power: f64, harm: f64, snag: Option<Snag>) { self.health = (self.health - harm).max(0.0); self.knocks.push(Knock { at, power, snag }); }

    /// `up`: throttle and brakes, `yaw` and `side`: turn, `ahead`: nose down. None: nobody holds the stick and the engine stops
    pub fn step(&mut self, sky: &dyn Sky, dt: f64, stick: Option<Stick>) {
        self.rest = (self.rest + dt).min(0.5);
        const H: f64 = 1.0 / 120.0;
        while self.rest >= H { self.rest -= H; self.tick(sky, H, stick); }
    }

    fn tick(&mut self, sky: &dyn Sky, dt: f64, stick: Option<Stick>) {
        self.time += dt;
        self.wait -= dt;
        let on = stick.is_some() && !self.wreck && self.health > 0.0 && !self.wet;
        let s = stick.filter(|_| on).unwrap_or_default();
        self.gas = if on { (self.gas + s.up * dt * 0.55).clamp(0.0, 1.0) } else { 0.0 };
        self.rotor += (if on { 0.25 + 0.75 * self.gas } else { 0.0 } - self.rotor) * dt * if on { 1.6 } else { 0.6 };
        let power = if on { self.gas.min(((self.rotor - 0.2) / 0.8).clamp(0.0, 1.0)) } else { 0.0 };
        let (under, wet) = sky.floor(self.p[0], self.p[2], self.p[1]);
        let h = self.p[1] - under;
        let near = (1.0 - h / 7.0).clamp(0.0, 1.0);
        self.above = h;
        let (sn, cs) = self.yaw.sin_cos();
        let (mut ahead, mut side) = (self.v[0] * sn + self.v[2] * cs, -self.v[0] * cs + self.v[2] * sn);

        // the wing
        let up = -self.pitch;
        let path = self.v[1].atan2(ahead.max(1.0));
        let at = (up - path).clamp(-0.6, 0.6) * (ahead / 8.0).clamp(0.0, 1.0);
        let q = ahead.max(0.0).powi(2);
        let cr = self.roll.cos();
        if !self.stall { self.stall = !self.ground && (at > 0.25 || ahead < STALL); } else if self.ground || ahead > 26.0 && at < 0.2 { self.stall = false; }
        let mut cl = (0.35 + 5.0 * at).clamp(-0.8, 1.6);
        if self.stall { cl = cl.min(0.9); }
        let lift = (LIFT * q * cl * (1.0 + 0.15 * near)).clamp(-12.0, 34.0);
        let drag = q * (3.92e-4 + 1.09e-3 * cl * cl * (1.0 - 0.45 * near));
        let pull = PULL * power * (1.0 - ahead / FASTEST).max(0.0);
        self.load = power;

        // what the nose and the wings are to do. Hands off: level, and with little gas a slope on which it does not get too slow
        let room = ((CEILING - self.p[1]) / 60.0).clamp(0.0, 1.0);
        let need = ((G / (LIFT * q.max(300.0) * cr.max(0.5)) - 0.35) / 5.0).clamp(-0.1, 0.2);
        let hand = -s.ahead;
        let mut nose: f64;
        let mut bank: f64 = 0.0;
        if self.ground { nose = if hand > 0.0 { 0.2 * hand * ((ahead - 12.0) / 10.0).clamp(0.0, 1.0) } else if ahead > 29.0 && hand == 0.0 { 0.09 } else { 0.0 }; }
        else {
            if self.stall { nose = -0.28; }
            else if hand > 0.0 { nose = 0.32 * hand * room; if self.gas > 0.5 { nose = nose.min(path + 0.2); } }
            else if hand < 0.0 { nose = 0.35 * hand * (0.3 + 0.7 * (h / 30.0).clamp(0.0, 1.0)); }
            else {
                let mut to = if self.gas > 0.55 && h < 40.0 { 2.5 * room } else { 0.0 } / ahead.max(10.0) - ((33.0 - ahead) * 0.025).clamp(0.0, 0.16) * (1.0 - 0.9 * power);
                if h < 5.0 && self.v[1] < -1.0 { to = to.max(-1.2 / ahead.max(10.0)); }
                nose = (need + to + (to - path).clamp(-0.15, 0.15) * 0.6).min(path + 0.2);
            }
            let hold = (ahead / 24.0).clamp(0.0, 1.0).powi(2);
            nose = nose * hold - 0.35 * (1.0 - hold);
            bank = (s.side - s.yaw).clamp(-1.0, 1.0) * 0.9 * (0.3 + 0.7 * (h / 6.0).clamp(0.0, 1.0));
            if !on { nose = nose.min(-0.25); bank = 0.12; }
        }
        if self.wet { nose = -0.06; bank = 0.1; }
        // the city ends: seven seconds ahead of that it turns round by itself
        let e = if on && !self.ground { sky.edge(self.p[0] + self.v[0] * 7.0, self.p[2] + self.v[2] * 7.0) } else { [0.0; 2] };
        self.turns = e != [0.0; 2];
        if self.turns { let (s, c) = (e[0].atan2(e[1]) - self.yaw).sin_cos(); let off = s.atan2(c); bank = if off.abs() > 2.4 { if self.roll < 0.0 { -0.9 } else { 0.9 } } else { (-off * 1.6).clamp(-0.9, 0.9) }; }
        if self.stall { bank *= 0.5; }
        self.spin[1] += ((-nose - self.pitch) * 9.0 - self.spin[1] * 5.4) * dt;
        self.pitch += self.spin[1] * dt;
        self.spin[2] += ((bank - self.roll) * 8.0 - self.spin[2] * 5.0) * dt;
        self.roll += self.spin[2] * dt;
        let turn = if self.ground { (s.yaw - s.side).clamp(-1.0, 1.0) * (ahead / 5.0).clamp(-0.5, 1.0) * 0.9 / (1.0 + ahead.max(0.0) * 0.06) } else { -1.3 * G * self.roll.clamp(-1.1, 1.1).tan() / ahead.max(20.0) };
        self.spin[0] += (turn - self.spin[0]) * dt * 3.0;
        self.yaw += self.spin[0] * dt;

        // forces: along the nose, aside, up
        let (sp, cp) = path.sin_cos();
        ahead += (pull * up.cos() - drag * cp - lift * cr * sp) * dt;
        self.v[1] += (lift * cr * cp + pull * up.sin() - drag * sp - G) * dt;
        side *= 1.0 - (dt * if self.ground { 6.0 } else { 2.2 }).min(1.0);
        if self.ground { // S: brakes, and then it is pushed back slowly
            let back = s.up < 0.0 && self.gas <= 0.0;
            if back && ahead < 0.5 { ahead += (-1.6 - ahead) * dt * 0.8; } else { let f = (0.3 + if back { 5.0 } else if on { 0.0 } else { 3.0 }) * dt; ahead = if ahead.abs() <= f { 0.0 } else { ahead - ahead.signum() * f }; }
        }
        if self.wet { let k = 1.0 - (dt * 1.8).min(1.0); ahead *= k; side *= k; }
        let (sn, cs) = self.yaw.sin_cos();
        (self.v[0], self.v[2]) = (sn * ahead - cs * side, cs * ahead + sn * side);
        if !self.ground { let b = sky.edge(self.p[0], self.p[2]); self.v[0] += b[0] * 0.05 * dt; self.v[2] += b[1] * 0.05 * dt; }
        for i in 0..3 { self.p[i] += self.v[i] * dt; }

        // houses: the wings, and then the body
        for (r, y) in [(5.2, 2.1), (1.5, 1.1)] {
            let Some(w) = sky.wall(self.p[0], self.p[2], r, self.p[1] + y) else { continue };
            let into = -(self.v[0] * w.nx + self.v[2] * w.nz);
            (self.p[0], self.p[2]) = (w.x, w.z);
            if into > 0.0 { self.v[0] += w.nx * into * 1.2; self.v[2] += w.nz * into * 1.2; }
            if self.wait <= 0.0 && into > 0.6 { self.wait = 0.25; let at = [self.p[0] - w.nx * r, self.p[1] + y, self.p[2] - w.nz * r]; self.hurt(at, into, if r > 3.0 { 3.0 } else { 0.0 } + into * into * 0.7, None); }
        }
        let speed = self.v.iter().map(|v| v * v).sum::<f64>().sqrt();
        if speed > 1.0 { for (x, z, r) in [(0.0, 2.4, 1.6), (4.2, 0.4, 0.9), (-4.2, 0.4, 0.9)] {
            let Some((what, at)) = sky.snag([self.p[0] + cs * x + sn * z, self.p[1] + 1.7 + self.roll.sin() * x, self.p[2] - sn * x + cs * z], r) else { continue };
            let k = match what { Snag::Tree => 1.6, Snag::Post => 6.0, Snag::Wire => 2.5 };
            for v in &mut self.v { *v *= 1.0 - (k * dt * 1.5).min(0.5); }
            if self.wait <= 0.0 { self.wait = 0.35; self.hurt(at, speed.max(1.0), match what { Snag::Tree => 2.0 + speed * 1.1, Snag::Post => 4.0 + speed * 2.0, Snag::Wire => 10.0 + speed }, Some(what)); }
            break;
        } }
        // the ground, a roof, the water
        let (floor, _) = sky.floor(self.p[0], self.p[2], self.p[1].max(under));
        if self.p[1] <= floor {
            self.p[1] = floor;
            let down = -self.v[1];
            if !self.ground {
                let harm = (down - WHEELS).max(0.0).powi(2) * 4.5 + (self.roll.abs() - 0.3).max(0.0) * 60.0 + (self.pitch - 0.16).max(0.0) * 6.0 * ahead.max(0.0) + if wet { (ahead - 20.0).max(0.0) * 1.2 } else { 0.0 };
                if harm > 0.0 { self.hurt(self.p, (down + harm * 0.1).max(1.0), harm, None); } else if down > 0.3 || wet { self.knocks.push(Knock { at: self.p, power: if wet { 2.0 } else { 0.3 }, snag: None }); }
            }
            self.v[1] = self.v[1].max(0.0);
            self.ground = true;
            if wet { self.wet = true; }
        } else if self.p[1] > floor + 0.08 { self.ground = false; self.wet = false; }
        if self.wet { self.health = (self.health - dt * 9.0).max(0.0); }
        if self.health < 20.0 && !self.wreck { self.health = (self.health - dt * 1.8).max(0.0); }
        if self.health <= 0.0 { self.wreck = true; }
    }
}

/// Length and half width of the boat's hull
pub const HULL: [f64; 2] = [5.2, 0.95];
#[derive(Clone, Debug, Default)]
pub struct Boat { pub p: V3, pub v: [f64; 2], pub yaw: f64, pub spin: f64, pub pitch: f64, pub roll: f64, pub gas: f64, pub steer: f64, time: f64, rest: f64, pub knocks: Vec<Knock>, was: f64 }
impl Boat {
    pub fn new(p: V3, yaw: f64) -> Boat { Boat { p, yaw, ..Default::default() } }
    /// Metres a second ahead
    pub fn speed(&self) -> f64 { self.v[0] * self.yaw.sin() + self.v[1] * self.yaw.cos() }
    /// `gas` and `steer`: -1 to 1, left is positive
    pub fn step(&mut self, water: &Water, dt: f64, gas: f64, steer: f64) {
        self.rest = (self.rest + dt).min(0.5);
        const H: f64 = 1.0 / 120.0;
        while self.rest >= H { self.rest -= H; self.tick(water, H, gas, steer); }
    }
    fn tick(&mut self, water: &Water, dt: f64, gas: f64, steer: f64) {
        self.time += dt;
        self.gas += (gas - self.gas) * (dt * 2.5).min(1.0);
        self.steer += (steer - self.steer) * (dt * 4.0).min(1.0);
        let (sn, cs) = self.yaw.sin_cos();
        let (mut u, mut s) = (self.speed(), self.v[0] * cs - self.v[1] * sn);
        u += (if self.gas > 0.0 { self.gas * 6.2 } else { self.gas * 2.6 } - u * (0.08 + 0.026 * u.abs())) * dt;
        s *= 1.0 - (dt * 1.9).min(1.0);
        let turn = self.steer * (u / 5.0).clamp(-0.6, 1.0) * 1.15 / (1.0 + u.abs() * 0.045) + self.steer * self.gas.max(0.0) * 0.25;
        self.spin += (turn - self.spin) * dt * 2.6;
        self.yaw += self.spin * dt;
        self.v = [sn * u + cs * s, cs * u - sn * s];
        self.p[0] += self.v[0] * dt;
        self.p[2] += self.v[1] * dt;
        // the hull meets the bank: pushed out, and most of the speed towards it is gone
        for (a, b) in [(HULL[0] * 0.5, 0.0), (HULL[0] * 0.25, 1.0), (HULL[0] * 0.25, -1.0), (-HULL[0] * 0.45, 1.0), (-HULL[0] * 0.45, -1.0), (0.0, 0.0)] {
            let (x, z) = (self.p[0] + sn * a + cs * b * HULL[1], self.p[2] + cs * a - sn * b * HULL[1]);
            let off = water.off(x, z) as f64;
            if off >= 0.7 { continue; }
            let Some(g) = water.ashore(x, z).or_else(|| water.ashore(self.p[0], self.p[2])) else { let l = a.hypot(b).max(0.1); self.p[0] -= sn * a / l * 0.05; self.p[2] -= cs * a / l * 0.05; self.v = self.v.map(|v| v * 0.9); continue };
            let into = self.v[0] * g[0] + self.v[1] * g[1];
            for (i, k) in [(0, 0), (2, 1)] { self.p[i] -= g[k] * (0.7 - off).min(0.12); }
            if into > 0.0 {
                self.v[0] -= g[0] * into * 1.25;
                self.v[1] -= g[1] * into * 1.25;
                self.spin += (g[0] * cs - g[1] * sn) * a * into * -0.05;
                if into > 0.8 && self.time - self.was > 0.4 { self.was = self.time; self.knocks.push(Knock { at: [x, 0.2, z], power: into, snag: None }); }
            }
        }
        // the bow comes up when it pulls away and goes down again once it skims
        let up = self.gas.max(0.0) * 0.1 + 0.09 * (-((u - 5.5) / 3.5).powi(2)).exp() + (u / 14.0).clamp(0.0, 1.0) * 0.035;
        self.pitch += (-up - self.pitch) * dt * 2.4;
        self.roll += (-self.spin * u.abs() * 0.028 - self.roll) * dt * 3.0; // leans into the turn
        let t = self.time;
        self.p[1] = (t * 1.7).sin() * 0.02 + (t * (2.0 + u.abs() * 0.7)).sin() * 0.018 * (u.abs() / 6.0).min(1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A field with one house of 20 m between x 30 and 60
    struct Field;
    impl Sky for Field {
        fn floor(&self, x: f64, _: f64, y: f64) -> (f64, bool) { (if (30.0..60.0).contains(&x) && y > 19.4 { 20.0 } else { 0.0 }, false) }
        fn wall(&self, x: f64, z: f64, r: f64, y: f64) -> Option<Hit> { (y < 20.0 && x > 30.0 - r && x < 45.0).then(|| Hit { x: 30.0 - r, z, nx: -1.0, nz: 0.0 }) }
        fn snag(&self, _: V3, _: f64) -> Option<(Snag, V3)> { None }
    }
    const DT: f64 = 1.0 / 60.0;
    fn fly(h: &mut Heli, s: Stick, seconds: f64) { for _ in 0..(seconds / DT) as usize { h.step(&Field, DT, Some(s)); assert!(h.p.iter().chain(&h.v).chain([&h.yaw, &h.pitch, &h.roll]).all(|v| v.is_finite()) && h.pitch.abs() < 1.2 && h.roll.abs() < 1.2, "{h:?}"); } }
    fn risen(y: f64) -> Heli { let mut h = Heli::new([0.0; 3], 0.0); fly(&mut h, Stick::default(), 3.5); while h.p[1] < y { fly(&mut h, Stick { up: 1.0, ..Default::default() }, 0.1); } fly(&mut h, Stick::default(), 3.0); h }

    /// At full speed against the end of the world: turned round softly, nothing breaks
    #[test]
    fn city_ends_softly() {
        let city = City::new([-1000.0; 2], [1000.0; 2]);
        let mut h = risen(80.0);
        let air = Aloft::default();
        for i in 0..60 * 60 { h.step(&(&city, &air), DT, Some(Stick { ahead: 1.0, ..Default::default() })); assert!(h.p[2] < 990.0 && h.health == 100.0, "{i} {:?}", h.p); }
    }
    #[test]
    fn hovers_without_hands() {
        let mut h = risen(50.0);
        let from = h.p;
        fly(&mut h, Stick::default(), 60.0);
        let far = (h.p[0] - from[0]).hypot(h.p[2] - from[2]);
        println!("in a minute of wind: {far:.1} m aside, {:.2} m up or down, {:.2} m/s", h.p[1] - from[1], h.flat());
        assert!(far < 12.0 && (h.p[1] - from[1]).abs() < 0.5 && h.flat() < 1.0 && h.pitch.abs() < 0.08 && h.roll.abs() < 0.08);
    }
    #[test]
    fn flies_ahead_and_stops() {
        let mut h = risen(60.0);
        let y = h.p[1]; fly(&mut h, Stick { ahead: 1.0, ..Default::default() }, 25.0);
        let v = h.v[2];
        assert!((42.0..62.0).contains(&v) && h.v[0].abs() < 4.0 && (h.p[1] - y).abs() < 6.0, "{h:?}");
        fly(&mut h, Stick::default(), 25.0);
        println!("{:.0} km/h, afterwards {:.1} m/s", v * 3.6, h.flat());
        assert!(h.flat() < 1.5);
        let yaw = h.yaw;
        fly(&mut h, Stick { yaw: 1.0, ..Default::default() }, 1.0);
        assert!(h.yaw > yaw + 0.5);
        let mut r = risen(60.0);
        fly(&mut r, Stick { side: 1.0, ..Default::default() }, 3.0);
        assert!(r.p[0] < -5.0 && r.roll > 0.2, "to the right is -x when looking along +z: {r:?}");
    }
    #[test]
    fn soft_and_hard_landings() {
        // the key only tapped near the ground: nothing breaks
        let mut h = risen(12.0);
        for _ in 0..60 * 30 { let s = if h.ground { 0.0 } else if h.above > 6.0 { -1.0 } else { -0.3 }; h.step(&Field, DT, Some(Stick { up: s, ..Default::default() })); }
        assert!(h.ground && h.health == 100.0, "{h:?}");
        // held down all the way: scratches, but it stays whole
        let mut h = risen(40.0);
        fly(&mut h, Stick { up: -1.0, ..Default::default() }, 15.0);
        println!("held down: health {:.0}", h.health);
        assert!(h.ground && (60.0..99.0).contains(&h.health), "{h:?}");
        // nobody at the stick at 60 m: a wreck
        let mut h = risen(60.0);
        for _ in 0..60 * 20 { h.step(&Field, DT, None); }
        assert!(h.wreck && h.p[1] == 0.0, "{h:?}");
    }
    #[test]
    fn a_house_stops_it_and_a_roof_carries_it() {
        let mut h = risen(8.0);
        h.yaw = std::f64::consts::FRAC_PI_2;
        fly(&mut h, Stick { ahead: 1.0, ..Default::default() }, 12.0);
        println!("against the wall: health {:.0} at {:.1}", h.health, h.p[0]);
        assert!(h.health < 90.0 && h.p[0] < 27.0);
        let mut h = risen(30.0);
        h.p[0] = 40.0;
        for _ in 0..60 * 25 { let s = if h.ground { 0.0 } else { -0.3 }; h.step(&Field, DT, Some(Stick { up: s, ..Default::default() })); }
        assert!(h.ground && h.p[1] == 20.0 && h.health == 100.0, "{h:?}");
    }
    fn soar(k: &mut Plane, s: Stick, seconds: f64, until: impl Fn(&Plane) -> bool) -> f64 {
        for i in 0..(seconds / DT) as usize { k.step(&Field, DT, Some(s)); assert!(k.p.iter().chain(&k.v).chain([&k.yaw, &k.pitch, &k.roll]).all(|v| v.is_finite()) && k.pitch.abs() < 1.2 && k.roll.abs() < 1.2, "{k:?}"); if until(k) { return i as f64 * DT; } }
        seconds
    }
    const GAS: Stick = Stick { up: 1.0, yaw: 0.0, ahead: 0.0, side: 0.0 };
    const REST: Stick = Stick { up: 0.0, yaw: 0.0, ahead: 0.0, side: 0.0 };
    const RAISE: Stick = Stick { up: 0.0, yaw: 0.0, ahead: -1.0, side: 0.0 };
    fn aloft() -> Plane { let mut k = Plane::new([0.0; 3], 0.0); soar(&mut k, GAS, 30.0, |k| k.flat() > 24.0); soar(&mut k, Stick { up: 1.0, ..RAISE }, 60.0, |k| k.p[1] > 150.0); soar(&mut k, REST, 15.0, |_| false); k }
    /// The take-off run, the climb, and full speed; without a hand on the stick it takes off too, a little later
    #[test]
    fn a_plane_takes_off() {
        let mut k = Plane::new([0.0; 3], 0.0);
        soar(&mut k, GAS, 30.0, |k| k.flat() > 23.0);
        soar(&mut k, Stick { up: 1.0, ..RAISE }, 20.0, |k| k.p[1] > 1.0);
        println!("in the air after {:.0} m with {:.0} km/h", k.p[2], k.flat() * 3.6);
        assert!((90.0..200.0).contains(&k.p[2]) && (80.0..105.0).contains(&(k.flat() * 3.6)) && k.health == 100.0);
        let y = k.p[1]; soar(&mut k, Stick { up: 1.0, ..RAISE }, 20.0, |k| { assert!(!k.stall, "full gas does not stall"); false });
        assert!((60.0..140.0).contains(&(k.p[1] - y)), "{k:?}");
        soar(&mut k, REST, 40.0, |_| false);
        println!("full speed {:.0} km/h", k.flat() * 3.6);
        assert!((185.0..210.0).contains(&(k.flat() * 3.6)) && k.v[1].abs() < 0.3 && k.roll.abs() < 0.02);
        let mut k = Plane::new([0.0; 3], 0.0);
        soar(&mut k, GAS, 40.0, |k| k.p[1] > 1.0);
        assert!(k.p[2] < 250.0 && k.p[1] > 1.0, "{k:?}");
    }
    #[test]
    fn a_plane_stalls_and_recovers() {
        let mut k = aloft();
        soar(&mut k, Stick { up: -1.0, ..REST }, 2.0, |_| false);
        let t = soar(&mut k, RAISE, 60.0, |k| k.stall);
        let (y, v) = (k.p[1], k.flat() * 3.6);
        assert!(k.stall && (65.0..95.0).contains(&v), "{t} {k:?}");
        soar(&mut k, REST, 20.0, |k| !k.stall);
        soar(&mut k, REST, 8.0, |k| { assert!(!k.stall); false });
        println!("stalled after {t:.0} s at {v:.0} km/h, lost {:.0} m", y - k.p[1]);
        assert!(y - k.p[1] < 90.0 && k.health == 100.0);
    }
    /// From a steep turn: hands off, and the wings are level again; without the engine it glides down and lands by itself
    #[test]
    fn a_plane_levels_out_and_lands() {
        let mut k = aloft();
        let yaw = k.yaw; soar(&mut k, Stick { side: 1.0, ..REST }, 6.0, |_| false);
        assert!(k.roll > 0.6 && k.yaw < yaw - 0.8, "to the right: {k:?}");
        soar(&mut k, REST, 8.0, |_| false);
        assert!(k.roll.abs() < 0.03 && k.v[1].abs() < 0.8 && k.flat() > 45.0, "{k:?}");
        k.p[0] = -900.0; (k.yaw, k.v) = (0.0, [0.0, 0.0, k.flat()]); // beside the house
        soar(&mut k, Stick { up: -1.0, ..REST }, 3.0, |_| false);
        let t = soar(&mut k, REST, 200.0, |k| k.ground);
        println!("glided for {t:.0} s, health {:.0}, {:.0} km/h", k.health, k.flat() * 3.6);
        assert!(k.ground && k.health == 100.0);
        let z = k.p[2]; soar(&mut k, Stick { up: -1.0, ..REST }, 20.0, |k| k.flat() < 0.4);
        assert!(k.flat() < 0.5 && k.p[2] - z < 120.0, "brakes: {k:?}");
    }
    #[test]
    fn a_plane_breaks() {
        let mut k = aloft(); k.p = [-900.0, 60.0, 0.0];
        soar(&mut k, Stick { ahead: 1.0, ..REST }, 30.0, |k| k.wreck);
        assert!(k.wreck, "a dive into the ground: {k:?}");
        let mut k = aloft(); k.p = [0.0, 8.0, 0.0]; k.yaw = std::f64::consts::FRAC_PI_2; k.v = [45.0, 0.0, 0.0];
        soar(&mut k, REST, 3.0, |k| k.wreck);
        assert!(k.wreck && k.p[0] < 30.0, "into a house: {k:?}");
        let mut k = aloft(); k.p[0] = -900.0;
        for _ in 0..60 * 90 { k.step(&Field, DT, None); }
        assert!(k.wreck && k.ground, "nobody at the stick: {k:?}");
    }
    #[test]
    fn a_plane_turns_at_the_end_of_the_city() {
        let (city, air) = (City::new([-3000.0; 2], [3000.0; 2]), Aloft::default());
        for yaw in [0.0, 0.7, 2.3, 4.0] {
            let mut k = aloft(); k.p = [0.0, 200.0, 0.0]; k.yaw = yaw; let v = k.flat(); k.v = [v * yaw.sin(), 0.0, v * yaw.cos()];
            let mut far = 0.0f64;
            for _ in 0..60 * 180 { k.step(&(&city, &air), DT, Some(GAS)); far = far.max(k.p[0].abs()).max(k.p[2].abs()); }
            println!("heading {yaw}: {far:.0} of 3000 m");
            assert!(far < 2990.0 && k.health == 100.0, "{k:?}");
        }
    }
    #[test]
    fn a_boat_stays_in_the_water() {
        let w = Water::new((0..=600).map(|z| [z as f32, 0.0, 40.0]));
        let mut b = Boat::new([20.0, 0.0, 30.0], 0.0);
        let mut top = 0.0f64;
        for _ in 0..60 * 18 { b.step(&w, DT, 1.0, 0.0); top = top.max(b.speed()); }
        println!("boat: {:.0} km/h", top * 3.6);
        assert!((11.0..18.0).contains(&top));
        for i in 0..60 * 120 { b.step(&w, DT, 1.0, (i as f64 * 0.011).sin()); assert!(w.off(b.p[0], b.p[2]) > 0.3 && b.p.iter().all(|v| v.is_finite()) && b.speed().abs() < 18.0, "{b:?}"); }
        // backs off from the bank it stands against
        let mut b = Boat::new([20.0, 0.0, 300.0], std::f64::consts::FRAC_PI_2);
        for _ in 0..600 { b.step(&w, DT, 1.0, 0.0); }
        assert!(b.p[0] < 39.0 && b.speed().abs() < 2.0, "{b:?}");
        for _ in 0..600 { b.step(&w, DT, -1.0, 0.0); }
        assert!(b.p[0] < 30.0, "{b:?}");
    }
}
