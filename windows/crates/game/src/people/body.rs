//! A person: walking and running, jumping, falling and getting up, getting into a car and out of it. The rules of `character.js` of the browser game,
//! which moves its people the same way. Nothing here knows about the screen: `step` moves the person, `shape` then holds the bones.

use super::doors;
use super::fall::{Fall, Muscle};
use super::moves::{Gait, Library, More};
use super::motion::{ClipId, N, Pose, bone::{side as of, *}, lerp, ss, swap, turn_of};
use super::rig::{Rig, Shape};
use super::{Dice, Ride, Vehicle};
use crate::arms::hold::{Bones, Hold};
#[path = "swim.rs"]
pub mod swim;
use bevy::math::{DVec2, DVec3};
use bevy::prelude::*;
use shared::physics::World as City;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

/// Seconds from standing at the door to sitting with it shut, and back
pub const IN: f32 = 1.4;
pub const OUT: f32 = 1.4;
/// Pulling a driver out: seconds until both hands have hold of him, from then until he is out, and until he is out of the way
const GRAB: f32 = 0.5;
const DRAG: f32 = 0.45;
const CLEAR: f32 = 0.62;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Mode { #[default] Walk, ToCar, Enter, Seat, Exit, Fall, Rise, /// at the open door, dragging the driver out
    Pull, /// being dragged out
    Pulled, /// no ground under the feet in deep water; at the seat of a boat or a helicopter; falling from high up or hanging under a parachute: swim.rs
    Swim, Craft, Glide }
impl Mode { pub const ALL: [Mode; 12] = [Mode::Walk, Mode::ToCar, Mode::Enter, Mode::Seat, Mode::Exit, Mode::Fall, Mode::Rise, Mode::Pull, Mode::Pulled, Mode::Swim, Mode::Craft, Mode::Glide]; }

/// What the person wants to do now
#[derive(Clone, Copy, Debug, Default)]
pub struct Want { /// Where to go, world axes, length 0 to 1
    pub go: Vec2, pub pace: Pace, pub jump: bool, /// Which way to look while standing or going somewhere
    pub face: Option<f32>, pub look_at: Option<DVec3> }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Pace { Walk, #[default] Run, Sprint }
/// How fast somebody walks, runs and sprints, metres a second
#[derive(Clone, Copy, Debug)]
pub struct Paces(pub [f32; 3]);
pub const HERO: Paces = Paces([1.4, 4.7, 8.0]);
pub const STREET: Paces = Paces([1.4, 3.05, 6.0]);
pub const OFFICER: Paces = Paces([1.45, 4.4, 7.4]);

/// What happened during a step, for the ears and for the game
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event { Foot(f32), Thud(f32), Jump, Door(bool), Seated, Left, Struck(f32), Died, /// a fall, a crash or a car took this much health
    Hurt(f32) }

#[derive(Clone, Copy, Default)]
struct Plant { on: bool, at: DVec2, yaw: f32, off: Vec2, turn: f32, step: f32, last: f32, from: Vec2, from_turn: f32, lift: f32 }
const PLANT: Plant = Plant { on: false, at: DVec2::ZERO, yaw: 0.0, off: Vec2::ZERO, turn: 0.0, step: -1.0, last: 0.3, from: Vec2::ZERO, from_turn: 0.0, lift: 0.0 };

/// Which car, and which seat: 0 drives
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Seat { pub car: Entity, pub n: u8 }

/// Where the driver can be taken hold of, in the car's space: upper arm, forearm, chest
pub type Grip = [Vec3; 3];
/// `held`: a key was held already when it began; `at`: when the driver let go of the wheel
#[derive(Default)]
struct Tug { held: bool, at: Option<f32>, last: Option<Grip> }

struct GetUp { clip: ClipId, mirror: bool, t: f32, rate: f32 }

pub struct Body {
    lib: Arc<Library>, pub rig: Rig, woman: bool, gaits: [Gait; 5], idle: ClipId, paces: Paces,
    pub place: DVec3, pub heading: f32, pub speed: f32, pub velocity: Vec3, pub up_speed: f32, pub grounded: bool, pub mode: Mode, pub seat: Option<Seat>,
    pub health: f32, pub alive: bool, /// 0 closed, 1 open: the door this person is using
    pub door: f32, pub events: Vec<Event>, /// Another recording for standing still: talking, a telephone
    pub act: Option<ClipId>, /// Close enough for the finer details of the feet
    pub near: bool, /// On a seat that is not a car's: stays there
    pub pinned: bool, /// what a police officer carries
    pub tablet: Option<Box<super::tablet::Tablet>>,
    pose: Pose, pub shape: Shape, /// Where the body is and how it leans, in the world
    pub root: (DVec3, Quat),
    t: f32, dice: Dice, a: f32, rest: bool, blend: (ClipId, ClipId, f32), goal_turn: f32, stride: f32, idle_t: f32, idling: ClipId, idle_next: f32, breath: f32, effort: f32,
    drop: f32, drop_v: f32, turn_v: f32, acc: f32, lean: Vec2, flinch: Vec3, flinch_v: Vec3, air: f32, jump_t: f32, jumped: bool, lead: f32, foot_h: [f32; 2], look: Vec2, sway: Vec2,
    dir: f32, leg_yaw: f32, back: bool, act_w: f32, act_t: f32, act_now: Option<ClipId>, plant: [Plant; 2], calm: f32, push: f32, bump: f32, held: bool,
    snap: Pose, mix: (f32, f32), pub(super) fall: Option<Fall>, fell: (DVec3, f32, f32, Option<f32>), up: Option<GetUp>, car_v: Option<Vec3>, regain: f32, join: f32, tug: Option<Tug>,
    /// What the hands do with a weapon
    pub hold: Option<Box<Hold>>, /// a place in the world that the right hand is held to, with a telephone
    pub reach: Option<DVec3>, /// both hands in the air, 0 to 1, and no weapon touches them: somebody who sells things
    pub yields: f32, pub spared: bool, /// the way the last blow went
    pub blow: Vec3,
    /// The person in the seat that this one walks to, if they may be pulled out; set anew before every step (theft.rs)
    pub grip: Option<Grip>, /// somebody is certainly in there, but not on the stage yet
    pub soon: bool,
    pub swim: swim::Swim, /// the place at the floor of a boat or a helicopter where this person sits, and where the hands are, seen from there
    pub carry: Option<(DVec3, Quat)>, pub grips: Option<[Vec3; 2]>,
}

fn rx(a: f32) -> Quat { Quat::from_rotation_x(a) }
fn ry(a: f32) -> Quat { Quat::from_rotation_y(a) }
fn rz(a: f32) -> Quat { Quat::from_rotation_z(a) }
fn toward(a: f32) -> Vec3 { Vec3::new(a.sin(), 0.0, a.cos()) }
const LEG: [usize; 3] = [THIGH, CALF, FOOT];
const ARM: [usize; 3] = [UPPER_ARM, FOREARM, HAND];

impl Body {
    /// `walk`: a recording of this person's own way of walking and its speed
    pub fn new(lib: &Arc<Library>, rig: Rig, woman: bool, walk: Option<(usize, Gait)>, paces: Paces, seed: u32) -> Body {
        let mut gaits = lib.gaits[woman as usize];
        if let Some((i, g)) = walk { gaits[i] = g; }
        let idle = lib.idle[woman as usize];
        let mut dice = Dice::new(seed);
        let (idle_t, breath) = (dice.between(0.0, 8.0), dice.roll());
        let mut b = Body {
            lib: lib.clone(), rig, woman, gaits, idle, paces, place: DVec3::ZERO, heading: 0.0, speed: 0.0, velocity: Vec3::ZERO, up_speed: 0.0, grounded: true, mode: Mode::Walk, seat: None, health: 100.0, alive: true, door: 0.0, events: Vec::new(), act: None, near: true, pinned: false, tablet: None,
            pose: default(), shape: default(), root: (DVec3::ZERO, Quat::IDENTITY), t: 0.0, dice, a: 0.0, rest: true, blend: (gaits[1].clip, gaits[1].clip, 0.0), goal_turn: 0.0, stride: 0.0, idle_t, idling: idle, idle_next: 6.0, breath, effort: 0.0,
            drop: 0.0, drop_v: 0.0, turn_v: 0.0, acc: 0.0, lean: Vec2::ZERO, flinch: Vec3::ZERO, flinch_v: Vec3::ZERO, air: 0.0, jump_t: -1.0, jumped: false, lead: 0.0, foot_h: [0.0; 2], look: Vec2::ZERO, sway: Vec2::ZERO, dir: 0.0, leg_yaw: 0.0, back: false,
            act_w: 0.0, act_t: 0.0, act_now: None, plant: [PLANT; 2], calm: 0.0, push: 0.0, bump: 0.0, held: false, snap: default(), mix: (0.0, 1.0), fall: None, fell: default(), up: None, car_v: None, regain: 0.0, join: 9.0, tug: None, grip: None, soon: false, swim: default(), carry: None, grips: None, hold: None, reach: None, yields: 0.0, spared: false, blow: Vec3::ZERO,
        };
        b.locomotion(0.0);
        b.rig.work_out(&b.pose, &mut b.shape);
        b
    }

    /// Puts the person somewhere, whole and standing
    pub fn stand(&mut self, place: DVec3, heading: f32) {
        (self.place, self.heading, self.dir) = (place, heading, heading);
        (self.speed, self.velocity, self.up_speed, self.grounded, self.a, self.rest) = (0.0, Vec3::ZERO, 0.0, true, 0.0, true);
        (self.health, self.alive, self.seat, self.fall, self.up, self.door, self.tug) = (100.0, true, None, None, None, 0.0, None);
        (self.drop, self.drop_v, self.flinch, self.flinch_v, self.mix, self.plant, self.leg_yaw) = (0.0, 0.0, Vec3::ZERO, Vec3::ZERO, (0.0, 1.0), [PLANT; 2], 0.0);
        (self.swim, self.carry, self.grips) = (default(), None, None);
        self.set(Mode::Walk);
        self.root = (place, ry(heading));
    }
    /// The ground under somebody moved along with them, a train for example: from their place to another, and turned.
    /// All that remembers places and ways of the world goes along, so that the steps do not notice.
    pub fn carried(&mut self, to: DVec3, turn: f32) {
        let (from, q) = (self.place, ry(turn));
        let along = |p: DVec3| to + (q * (p - from).as_vec3()).as_dvec3();
        for p in &mut self.plant { let at = along(DVec3::new(p.at.x, from.y, p.at.y)); (p.at, p.yaw) = (DVec2::new(at.x, at.z), p.yaw + turn); }
        self.root = (along(self.root.0), q * self.root.1);
        self.place = to;
        (self.heading, self.dir, self.velocity) = (turn_of(self.heading + turn), turn_of(self.dir + turn), q * self.velocity);
        if let Some(f) = &mut self.fall { f.carried(along, q); }
    }
    /// Sits in a car already
    pub fn sit(&mut self, seat: Seat) { (self.seat, self.car_v, self.fall, self.door) = (Some(seat), None, None, 0.0); self.set(Mode::Seat); }

    fn set(&mut self, m: Mode) { self.mode = m; self.t = 0.0; }
    /// On their feet and able to do what they want
    pub fn free(&self) -> bool { self.alive && self.mode == Mode::Walk && self.grounded }
    pub fn in_car(&self) -> bool { matches!(self.mode, Mode::Enter | Mode::Seat | Mode::Exit | Mode::Pull | Mode::Pulled) }
    pub fn chest(&self) -> DVec3 { self.fall.as_ref().map_or(self.place + DVec3::Y * 0.96, Fall::chest) }

    // ---------- one step

    /// `cars`: vehicles close by; `ride`: the car this person sits in or walks to
    pub fn step(&mut self, dt: f32, want: &Want, city: &dyn City, cars: &[Vehicle], ride: Option<&Ride>) {
        if dt <= 0.0 { return; }
        let dt = dt.min(0.1);
        self.t += dt;
        if let Some(t) = &mut self.tablet { t.at = None; }
        self.vitals(dt);
        if matches!(self.mode, Mode::Walk | Mode::ToCar | Mode::Rise) { self.leaves_ground(city); }
        match (self.mode, ride) {
            (Mode::Swim, _) => self.swim(dt, want, city),
            (Mode::Craft, _) => self.aboard(dt),
            (Mode::Glide, _) => self.glide(dt, want, city),
            (Mode::Walk, _) => self.walk(dt, want, city, cars, None),
            (Mode::ToCar, Some(r)) => self.walk(dt, want, city, cars, Some(r)),
            (Mode::Fall, _) => self.tumble(dt, city, cars),
            (Mode::Rise, _) => self.rise(dt, city, cars),
            (_, Some(r)) => self.in_cabin(dt, want, city, r),
            (_, None) => { let (p, h) = (self.place, self.heading); let w = (self.health, self.alive); self.stand(p, h); (self.health, self.alive) = w; } // the car is gone
        }
        if let Some(p) = self.reach && self.mode == Mode::Walk { let to = self.root.1.inverse() * (p - self.root.0).as_vec3(); self.hand(1, to, 1.0, None); }
        if self.yields > 0.0 && self.mode == Mode::Walk { let w = ss(0.0, 1.0, self.yields); for s in 0..2 { let x = if s == 0 { 0.27 } else { -0.27 }; let to = self.shape.p[HEAD] + self.shape.d[SPINE2] * Vec3::new(x, 0.13 * w, 0.12); self.hand(s, to, w, None); } }
        let Some(mut h) = self.hold.take() else { return };
        let seat = self.seat.filter(|_| self.mode == Mode::Seat).map(|s| s.n);
        if matches!(self.mode, Mode::Walk | Mode::ToCar) || seat.is_some() && h.arm().short() {
            h.layer(dt, &mut Bones { rig: &self.rig, pose: &mut self.pose, s: &mut self.shape, motion: &self.lib.motion, root: self.root, speed: self.speed, able: self.alive && self.mode != Mode::ToCar, seat });
        } else { h.rest(&self.shape, self.in_car()); }
        self.hold = Some(h);
    }

    fn vitals(&mut self, dt: f32) {
        let moving = self.mode == Mode::Walk;
        let want = if moving && self.speed > 3.0 { 0.05 + 0.3 * ss(4.0, 8.0, self.speed) } else { 0.0 };
        self.effort += (want - self.effort) * (dt * 0.9).min(1.0);
        self.breath = (self.breath + dt * lerp(0.24, 0.78, self.effort) * self.alive as u8 as f32) % 1.0;
        if self.alive { self.regain += dt; if self.regain > 0.0 && self.health < 100.0 { self.health = (self.health + dt * if self.health < 60.0 { 1.4 } else { 0.7 }).min(100.0); } }
        self.flinch_v += (self.flinch * -90.0 - self.flinch_v * 11.0) * dt;
        self.flinch = (self.flinch + self.flinch_v * dt).clamp(Vec3::splat(-0.9), Vec3::splat(0.9));
    }

    /// Takes health away. `dir`: the way the blow goes
    pub fn hurt(&mut self, amount: f32, dir: Vec3) {
        if !self.alive || amount <= 0.0 { return; }
        if amount > 5.0 { self.blow = dir; self.events.push(Event::Hurt(amount)); }
        self.wound(amount, dir);
    }
    /// The same from a weapon, which tells about it itself
    pub fn wound(&mut self, amount: f32, dir: Vec3) {
        if !self.alive || amount <= 0.0 { return; }
        self.health = (self.health - amount).max(0.0);
        self.regain = -8.0;
        if amount > 5.0 && self.mode == Mode::Walk { let l = ry(-self.heading) * dir; self.flinch_v.x += l.z * 2.2; self.flinch_v.z -= l.x * 2.0; }
        if self.health > 0.0 { return; }
        self.alive = false;
        self.events.push(Event::Died);
        match self.mode {
            Mode::Walk | Mode::ToCar | Mode::Rise | Mode::Pull | Mode::Pulled | Mode::Swim | Mode::Craft | Mode::Glide => { (self.carry, self.grips) = (None, None); (self.door, self.tug) = (0.0, None); self.seat = None; let (v, d, y) = (self.velocity, dir.with_y(0.0), self.place.y); let m = Muscle { legs: [self.dice.between(0.2, 0.5), self.dice.between(0.2, 0.5)], core: 0.7, brace: 0.0 }; self.fall_down(m, move |p| v + d * (((p.y - y) as f32 - 0.6) * 0.9).clamp(0.0, 0.9)); }
            Mode::Fall => if let Some(f) = &mut self.fall { f.let_go(); },
            _ => {}
        }
    }

    // ---------- on foot

    fn walk(&mut self, dt: f32, want: &Want, city: &dyn City, cars: &[Vehicle], ride: Option<&Ride>) {
        let (mut go, mut pace, mut face) = (want.go, want.pace, want.face);
        if let Some(r) = ride { // round to the door
            face = None;
            let (seat, c) = (self.seat.unwrap(), r.cabin);
            let sd = c.side(seat.n);
            let mut p = r.vehicle.inside(self.place);
            let mid = Vec3::Z * c.mid;
            p -= mid; // round the middle of the body
            let (hw, hl) = (c.size.x / 2.0, c.size.y / 2.0);
            let door = Vec3::new(c.door_x(), 0.0, c.door_z(seat.n)) - mid;
            p.x *= sd;
            let mut g = door;
            if p.x < hw + 0.12 { let e = p.z.signum() * (hl + 0.5); g = if p.z.abs() < hl + 0.25 { Vec3::new(p.x.min(-hw - 0.5), 0.0, e) } else { Vec3::new(hw + 0.55, 0.0, e) }; }
            let mut d = (g - p).with_y(0.0);
            let far = d.length();
            let push = go.length() > 0.5;
            if self.t < 0.05 { self.held = push; } else if !push { self.held = false; } // keys still held from before do not call it off
            let off = if push { !self.held && self.t > 0.3 } else { self.t > 9.0 };
            if off || r.vehicle.speed.length() > 2.0 { self.seat = None; self.set(Mode::Walk); }
            else if g == door && far < 0.42 { if self.grip.is_some() || self.soon { self.begin_pull(r); } else { self.begin_enter(r); } self.in_cabin(1e-4, want, city, r); return; }
            else {
                d.x *= sd;
                let d = ry(r.vehicle.heading) * d.normalize_or_zero() * if g == door { (far * 0.6).clamp(0.35, 1.0) } else { 1.0 };
                go = Vec2::new(d.x, d.z);
                pace = Pace::Run;
            }
        }
        let mag = go.length().min(1.0);
        let mut target = if self.alive && !self.pinned { mag * self.paces.0[pace as usize] } else { 0.0 };
        if self.swim.depth > 0.1 { target = target.min(lerp(5.0, 1.5, ss(0.2, 1.0, self.swim.depth))); } // wading
        // turns towards the wanted direction; quick turns are slower at speed, and a runner brakes before turning back
        let aim = if self.mode == Mode::Walk { face } else { None };
        let way = (mag > 0.05).then(|| go.x.atan2(go.y));
        let goal = aim.or(way).unwrap_or(self.heading);
        let diff = turn_of(goal - self.heading);
        let hero = self.paces.0[1] > 4.0;
        let most = lerp(if aim.is_some() { 9.0 } else if hero { 7.5 } else { 3.8 }, if hero { 4.2 } else { 2.9 }, ss(1.0, 5.5, self.speed));
        self.goal_turn = diff;
        if aim.is_some() {
            if let Some(w) = way {
                if self.speed < 0.25 { self.dir = w; } else { let t = turn_of(w - self.dir); if t.abs() > 2.0 { target = 0.0; } self.dir = turn_of(self.dir + (t * 9.0 * dt).clamp(-7.0 * dt, 7.0 * dt)); }
            }
            target = target.min(2.7 - 0.9 * ss(0.9, 2.6, turn_of(self.dir - self.heading).abs()));
        } else {
            if diff.abs() > 1.9 && self.speed > 2.0 { target = 0.0; } else { target *= lerp(1.0, if self.speed < 0.6 { 0.25 } else { 0.55 }, ss(0.5, 1.6, diff.abs())); }
            self.dir = turn_of(self.dir + turn_of(self.heading - self.dir) * (dt * 9.0).min(1.0));
        }
        let tw = (diff * 7.0).clamp(-most, most);
        self.turn_v += (tw - self.turn_v) * (dt * 11.0).min(1.0);
        self.heading = turn_of(self.heading + self.turn_v * dt);
        // who walks straight into a car stands still; at an angle the walk goes on along its side
        if target > 0.0 && self.mode == Mode::Walk && let Some(w) = way {
            for n in cars.iter().filter_map(|c| c.blocks(self.place)) { let into = -toward(w).dot(n); if into > 0.0 { let along = (1.0 - into * into).max(0.0).sqrt(); target *= if along < 0.35 { 0.0 } else { along }; } }
        }
        let up = lerp(4.2, 2.3, ss(1.0, 5.0, self.speed)) * (self.paces.0[1] / 3.05).powf(0.7);
        let rate = if target > self.speed { up } else { lerp(4.5, 6.5, ss(1.0, 5.0, self.speed)) + 1.5 * ss(5.0, 8.0, self.speed) };
        let was = self.speed;
        if self.grounded {
            self.a += (((target - self.speed) * 7.0).clamp(-rate, rate) - self.a) * (dt * 14.0).min(1.0);
            self.speed = (self.speed + self.a * dt).max(0.0);
            if (target - self.speed).abs() < 0.02 && self.a.abs() < 0.4 { (self.speed, self.a) = (target, 0.0); }
        }
        self.acc += ((self.speed - was) / dt - self.acc) * (dt * 7.0).min(1.0);
        if aim.is_none() && self.speed < 0.05 { self.dir = self.heading; }
        let a = turn_of(self.dir - self.heading);
        self.back = if self.back { a.abs() > 1.65 } else { a.abs() > 1.95 };
        let b = if self.speed > 0.1 { if self.back { turn_of(a + PI) } else { a } } else { 0.0 };
        self.leg_yaw += ((b - self.leg_yaw) * (dt * 10.0).min(1.0)).clamp(-dt * 9.0, dt * 9.0);
        self.push = (self.push - dt).max(0.0);
        self.bump = (self.bump - dt).max(0.0);
        let own = toward(self.dir) * self.speed;
        if self.push > 0.0 { self.velocity = self.velocity.lerp(own, (dt * 7.0).min(1.0)); } else if self.grounded { self.velocity = own; }
        self.place += DVec3::new(self.velocity.x as f64, 0.0, self.velocity.z as f64) * dt as f64;
        // the people of the street stay out of the water
        if self.speed > 0.0 && self.paces.0[2] < HERO.0[2] && !self.swim.told { let n = self.place + (toward(self.dir) * 0.7).as_dvec3(); let d = city.water_at(n.x, n.z, n.y); if d > 0.35 && d as f32 > self.swim.depth { let v = self.velocity * dt; self.place -= DVec3::new(v.x as f64, 0.0, v.z as f64); self.speed = 0.0; } }
        if !self.pinned && let Some(w) = city.collide(self.place.x, self.place.z, 0.27, self.place.y + 0.9).or_else(|| if self.grounded { None } else { city.side_at(self.place.x, self.place.z, 0.3, self.place.y + 0.7) }) {
            let n = Vec3::new(w.nx as f32, 0.0, w.nz as f32);
            let into = -self.velocity.dot(n);
            (self.place.x, self.place.z) = (w.x, w.z);
            if into > 0.3 { self.speed = (self.speed - into * dt * 8.0).max(0.0); }
        }
        self.vertical(dt, want, city);
        if self.mode == Mode::Fall { return self.tumble(dt, city, cars); }
        for c in cars { self.meets(c); if self.mode == Mode::Fall { return self.tumble(dt, city, cars); } }
        // leans into turns and into speeding up
        let sideways = 1.0 - ss(0.3, 1.4, self.leg_yaw.abs());
        let to = Vec2::new((self.acc / 9.81 * 0.55).clamp(-0.16, 0.2) + 0.075 * ss(2.8, 7.5, self.speed) * sideways, -(self.speed * self.turn_v / 9.81).tanh() * lerp(0.022, 0.066, ss(1.2, 7.0, self.speed)));
        self.lean.x += (to.x - self.lean.x) * (dt * 7.0).min(1.0);
        self.lean.y += (to.y - self.lean.y) * (dt * 5.0).min(1.0);
        self.root = (self.place, ry(self.heading) * Quat::from_euler(EulerRot::XYZ, self.lean.x, 0.0, self.lean.y));
        let mut l = Vec2::new((diff * 0.5 + self.turn_v * 0.05).clamp(-0.85, 0.85), 0.0);
        if let Some(at) = want.look_at && self.speed < 3.5 {
            let d = (at - self.place).as_vec3();
            let a = turn_of(d.x.atan2(d.z) - self.heading);
            if a.abs() < 1.9 { l = Vec2::new(a.clamp(-1.1, 1.1), (d.y - 1.6).atan2(d.x.hypot(d.z)).clamp(-0.5, 0.4)); }
        }
        self.look.x += (l.x - self.look.x) * (dt * 7.0).min(1.0);
        self.look.y += (l.y - self.look.y) * (dt * 5.0).min(1.0);
        self.acting(dt);
        self.locomotion(dt);
        self.fly(dt);
        self.overlay();
        self.feet(dt, city);
        if let Some(t) = &mut self.tablet { t.layer(dt, self.speed, &self.rig, &mut self.pose, &mut self.shape); }
        if self.mix.0 > 0.0 { self.mix.0 -= dt; self.pose.blend(&self.snap, ss(0.0, 1.0, self.mix.0 / self.mix.1)); self.rig.work_out(&self.pose, &mut self.shape); }
    }

    /// Steps, falls and jumps
    fn vertical(&mut self, dt: f32, want: &Want, city: &dyn City) {
        let g = city.height_at(self.place.x, self.place.z, self.place.y);
        if want.jump && self.grounded && self.jump_t < 0.0 && self.mode == Mode::Walk && self.alive { self.jump_t = 0.0; }
        if self.jump_t >= 0.0 {
            self.jump_t += dt;
            self.drop_v += dt * 26.0;
            if self.jump_t > if self.speed > 2.0 { 0.07 } else { 0.15 } { (self.jump_t, self.jumped, self.up_speed, self.grounded, self.drop_v) = (-1.0, true, 3.1, false, -1.5); self.events.push(Event::Jump); }
        }
        if self.grounded {
            if g < self.place.y - 0.45 { (self.grounded, self.jumped, self.up_speed) = (false, false, 0.0); } else { self.place.y += (g - self.place.y) * (dt as f64 * 18.0).min(1.0); }
        } else {
            self.up_speed -= 9.81 * dt;
            self.place.y += (self.up_speed * dt) as f64;
            if self.place.y <= g && self.up_speed < 0.0 {
                let v = -self.up_speed;
                (self.place.y, self.grounded, self.up_speed) = (g, true, 0.0);
                if self.lead != 0.0 { let f = &self.lib.flights[0]; self.stride = self.stride.floor() + if f.land * if f.lead == self.lead { 1.0 } else { -1.0 } > 0.0 { 0.06 } else { 0.56 }; }
                self.events.push(Event::Foot(3.0 + v * 0.6));
                self.drop_v += (v * 0.62).min(3.2);
                if v > 5.2 {
                    self.events.push(Event::Thud(v));
                    self.hurt((v - 4.8).powi(2) * 1.9, Vec3::Y);
                    if (v > 6.8 || !self.alive) && self.mode != Mode::Fall { let s = self.velocity; let m = self.awake(); self.fall_down(m, move |_| s - Vec3::Y * v * 0.4); }
                }
            }
        }
        self.drop_v = (self.drop_v - self.drop * 120.0 * dt) / (1.0 + 17.0 * dt + 120.0 * dt * dt); // calm also when pictures are slow
        self.drop = (self.drop + self.drop_v * dt).clamp(-0.03, 0.42);
    }

    /// Only the car's own speed can hurt: running into a parked car is a bump, a slow car shoves, a faster one knocks over
    fn meets(&mut self, c: &Vehicle) {
        const R: f32 = 0.27;
        let mut p = c.inside(self.place) - Vec3::Z * c.mid;
        let (hw, hl) = (c.size.x / 2.0 + R, c.size.y / 2.0 + R);
        if p.x.abs() > hw || p.z.abs() > hl || p.y > c.size.z || p.y < -1.7 { return; }
        let (ox, oz) = (hw - p.x.abs(), hl - p.z.abs());
        let rl = ry(-c.heading) * (c.speed - self.velocity);
        let frontal = rl.z.abs() > 1.5 && oz < rl.z.abs() * 0.12 + 0.3;
        let n = if frontal || oz < ox { Vec3::Z * p.z.signum() } else { Vec3::X * p.x.signum() };
        if n.z != 0.0 { p.z = n.z * hl; } else { p.x = n.x * hw; }
        let w = c.outside(p + Vec3::Z * c.mid);
        (self.place.x, self.place.z) = (w.x, w.z);
        let vn = rl.dot(n);
        let nw = ry(c.heading) * n;
        let (by, own) = (c.speed.dot(nw), (-self.velocity.dot(nw)).max(0.0));
        if by > 3.2 { return self.struck(nw, by + own.min(by) * 0.5); }
        let l = ry(-self.heading) * nw;
        if own > 0.3 {
            if self.bump <= 0.0 {
                if own > 2.0 { self.events.push(Event::Thud(own * 0.6)); self.flinch_v.x += l.z * own * 0.7; self.flinch_v.z -= l.x * own * 0.7; }
                self.speed = (self.speed - own * 0.85).max(0.0);
            }
            self.bump = 0.6;
            self.velocity += nw * own;
        }
        if by > 0.5 && vn > 0.5 { self.velocity += nw * (by - self.velocity.dot(nw)).max(0.0); self.push = 0.4; self.flinch_v.x += l.z * vn; self.flinch_v.z -= l.x * vn; }
    }

    /// The bumper takes the legs, the body folds over the bonnet
    fn struck(&mut self, n: Vec3, v: f32) {
        let (y, own) = (self.place.y, self.velocity * 0.5);
        self.seat = None;
        let m = Muscle { legs: [self.dice.between(0.1, 0.3), self.dice.between(0.1, 0.3)], core: 0.25, brace: if v < 9.0 { 1.0 } else { 0.35 } };
        self.fall_down(m, move |p| { let h = (p.y - y) as f32; let k = if h < 0.95 { 0.92 } else { lerp(0.72, 0.18, ((h - 0.95) / 0.75).clamp(0.0, 1.0)) }; own + n * v * k + Vec3::Y * if h < 0.95 { v * 0.1 } else { 0.0 } });
        self.hurt((v - 1.5).max(0.0).powi(2) * 0.42 * 0.65, n);
        self.events.push(Event::Thud(v * 1.2));
        self.events.push(Event::Struck(v));
    }

    /// Falls over with a push
    pub fn knock(&mut self, v: Vec3) { let (y, own) = (self.place.y, self.velocity); let m = Muscle { legs: [self.dice.between(0.2, 0.5), self.dice.between(0.2, 0.5)], core: 0.9, brace: self.alive as u8 as f32 }; self.fall_down(m, move |p| own + v * (0.5 + (p.y - y) as f32 * 0.5)); }

    /// A bullet or a fist at a point of the body: `push` in N s. Somebody who lies there is moved at the nearest joints, somebody who stands is shoved or thrown down.
    pub fn hit(&mut self, dir: Vec3, at: DVec3, push: f32) {
        if self.in_car() { return; }
        if let Some(f) = &mut self.fall { f.push(dir, at, push); return; }
        let dv = dir * push / 78.0;
        let (v, l) = (dv.length(), ry(-self.heading) * dv);
        self.flinch_v.x += l.z * 2.4;
        self.flinch_v.z -= l.x * 2.4;
        if v > 2.2 { let (y, own) = ((at.y - self.place.y) as f32, self.velocity); let y0 = self.place.y; let m = Muscle { legs: [self.dice.between(0.25, 0.5), self.dice.between(0.25, 0.5)], core: 0.9, brace: self.alive as u8 as f32 }; self.fall_down(m, move |p| own + dv * (0.5 + 0.9 * (-((p.y - y0) as f32 - y).powi(2) * 6.0).exp())); }
        else { self.velocity += dv.with_y(0.0); self.push = 0.45; }
    }
    /// Joints of the falling body in the world: middle, right and left hip, neck, shoulders, head, elbows, hands, knees, feet; none on their feet
    pub fn lying(&self) -> Option<[DVec3; 15]> { self.fall.as_ref().map(Fall::joints) }
    /// Seconds since the falling body came to rest
    pub fn still(&self) -> Option<f32> { self.fall.as_ref().map(|f| f.still) }
    /// A joint of somebody who stands or sits, in the world
    pub fn joint(&self, k: usize) -> DVec3 { self.root.0 + (self.root.1 * self.shape.p[k]).as_dvec3() }

    fn awake(&mut self) -> Muscle { Muscle { legs: [self.dice.between(0.1, 0.3), self.dice.between(0.1, 0.3)], core: if self.alive { 0.8 } else { 0.3 }, brace: self.alive as u8 as f32 } }

    fn fall_down(&mut self, m: Muscle, speed: impl Fn(DVec3) -> Vec3) {
        self.rig.work_out(&self.pose, &mut self.shape);
        let (at, turn) = self.root;
        let out = |p: Vec3| at + (turn * p).as_dvec3();
        let joints: [DVec3; N] = self.shape.p.map(out);
        let head = out(self.shape.p[HEAD] + self.shape.d[HEAD] * Vec3::new(0.0, 0.11, 0.02) * self.rig.size);
        let f = Fall::new(&self.rig, &joints, head, m, speed);
        self.fell = (f.centre(), 0.0, 0.0, None);
        self.fall = Some(f);
        (self.grounded, self.jump_t, self.air) = (true, -1.0, 0.0);
        self.set(Mode::Fall);
    }

    fn tumble(&mut self, dt: f32, city: &dyn City, cars: &[Vehicle]) {
        let Some(mut f) = self.fall.take() else { self.set(Mode::Walk); return };
        let near: Vec<Vehicle> = cars.iter().filter(|c| c.place.distance_squared(f.chest()) < 81.0 + (c.size.y as f64).powi(2)).copied().collect();
        if self.alive || f.still <= 1.5 || near.iter().any(|c| c.speed.length_squared() > 0.05) { f.step(dt, city, &near); }
        // one fall can only hurt as much as the speed the body really had: lying wedged against a car adds nothing
        let mid = f.centre();
        let pace = mid.distance(self.fell.0) as f32 / dt;
        self.fell.1 = self.fell.1.max(pace.min(self.fell.3.unwrap_or(pace)).min(60.0));
        (self.fell.0, self.fell.3) = (mid, Some(pace));
        let most = 2.0 + (self.fell.1 - 2.0).max(0.0).powi(2) * 0.55;
        self.fall = Some(f);
        for k in std::mem::take(&mut self.fall.as_mut().unwrap().knocks) {
            if k.speed > 2.0 && self.events.len() < 8 { self.events.push(Event::Thud(k.speed * 0.8)); }
            let least = if k.head { 3.6 } else { 4.6 };
            let harm = ((k.speed - least).powi(2) * if k.head { 0.8 } else { 0.45 } + 1.5).min(28.0).min(most - self.fell.2);
            if k.speed > least && harm > 0.0 && self.alive { self.fell.2 += harm; self.hurt(harm, Vec3::NEG_Y); }
        }
        let f = self.fall.take().unwrap();
        let g = city.height_at(mid.x, mid.z, mid.y);
        self.place = DVec3::new(mid.x, g, mid.z);
        (self.speed, self.velocity, self.lean) = (0.0, Vec3::ZERO, Vec2::ZERO);
        self.root = (self.place, ry(self.heading));
        f.pose(&self.rig, self.place, self.heading, &mut self.pose, &mut self.shape);
        let wait = 0.5 + (1.0 - self.health / 100.0) * 1.6;
        let rises = self.alive && (f.still > wait || f.time > 7.0 && f.energy < 1.5) && mid.y - g < 0.6;
        self.fall = Some(f);
        if rises { self.begin_rise(mid, city); }
    }

    /// Getting up: the recording that starts the way the body lies
    fn begin_rise(&mut self, o: DVec3, city: &dyn City) {
        let f = self.fall.take().unwrap();
        let (front, side) = (self.shape.d[SPINE2] * Vec3::Z, self.shape.d[SPINE2] * Vec3::X);
        let d = (f.neck() - o).as_vec3();
        let ups = self.lib.ups;
        let (clip, mirror) = if front.y > 0.45 { (ups[0], self.dice.roll() < 0.5) } else if front.y > -0.35 { (ups[1], side.y > 0.0) } else { (ups[2 + (self.dice.roll() < 0.5) as usize], self.dice.roll() < 0.5) };
        let (mut p, mut s) = (Pose::default(), Shape::default());
        self.lib.motion.sample(clip, 0.0, self.rig.scale, &mut p, false, mirror);
        self.rig.work_out(&p, &mut s);
        let n = s.p[NECK] - p.hips;
        let yaw = turn_of(d.x.atan2(d.z) - n.x.atan2(n.z));
        let mut at = o - (ry(yaw) * p.hips.with_y(0.0)).as_dvec3();
        if let Some(w) = city.collide(at.x, at.z, 0.27, o.y + 0.9) { (at.x, at.z) = (w.x, w.z); }
        at.y = city.height_at(at.x, at.z, o.y);
        (self.heading, self.place) = (yaw, at);
        self.root = (at, ry(yaw));
        f.pose(&self.rig, at, yaw, &mut self.pose, &mut self.shape);
        self.snap = self.pose.clone();
        self.up = Some(GetUp { clip, mirror, t: 0.0, rate: 1.2 / (1.0 + (1.0 - self.health / 100.0) * 0.6) });
        self.set(Mode::Rise);
    }

    fn rise(&mut self, dt: f32, city: &dyn City, cars: &[Vehicle]) {
        let Some(u) = &mut self.up else { self.set(Mode::Walk); return };
        u.t += dt * u.rate * ss(0.05, 0.6, self.t);
        let (clip, t, mirror) = (u.clip, u.t, u.mirror);
        let length = self.lib.motion.clips[clip].length;
        self.lib.motion.sample(clip, t, self.rig.scale, &mut self.pose, false, mirror);
        self.pose.blend(&self.snap, 1.0 - ss(0.0, 0.75, self.t));
        self.rig.work_out(&self.pose, &mut self.shape);
        self.keep_above();
        if t >= length - 0.05 {
            (self.snap, self.mix, self.idling, self.idle_t, self.drop, self.drop_v) = (self.pose.clone(), (0.7, 0.7), self.idle, 0.0, 0.0, 0.0);
            (self.plant, self.dir, self.leg_yaw, self.up, self.rest) = ([PLANT; 2], self.heading, 0.0, None, true);
            self.set(Mode::Walk);
            return;
        }
        for c in cars { if c.speed.length_squared() > 4.0 { self.meets(c); if self.mode == Mode::Fall { self.tumble(dt, city, cars); return; } } }
        self.root.0 = self.place;
    }

    /// Between two poses the body rests on the ground: neither in it nor above it
    fn keep_above(&mut self) {
        let mut low = 9.0f32;
        for k in (HIPS..=HEAD).chain(CLAVICLE..=TOE).chain(CLAVICLE + 23..=TOE + 23) { low = low.min(self.shape.p[k].y + match k { TOE | 36 => 0.07, HIPS..=SPINE2 => -0.05, _ => 0.0 }); }
        let e = if low < 0.045 { 0.045 - low } else if low > 0.1 { 0.1 - low } else { 0.0 };
        if e != 0.0 { self.pose.hips.y += e; self.rig.work_out(&self.pose, &mut self.shape); }
        for s in 0..2 {
            let f = self.shape.p[of(FOOT, s)];
            if f.y < 0.07 { self.foot(s, f.with_y(0.07), 1.0, None); }
            let h = self.shape.p[of(HAND, s)];
            if h.y < 0.05 { self.hand(s, h.with_y(0.05), 1.0, None); }
        }
    }

    // ---------- the pose

    fn knee(&self, s: usize) -> Vec3 {
        let p = &self.shape.p;
        p[of(CALF, s)] - (p[of(THIGH, s)] + p[of(FOOT, s)]) * 0.5 + self.shape.d[HIPS] * Vec3::new(if s == 0 { 0.02 } else { -0.02 }, 0.0, 0.12)
    }
    fn foot(&mut self, s: usize, to: Vec3, w: f32, pole: Option<Vec3>) { let pole = pole.unwrap_or_else(|| self.knee(s)); self.rig.reach(LEG.map(|b| of(b, s)), to, pole, w, &mut self.pose, &mut self.shape); }
    fn hand(&mut self, s: usize, to: Vec3, w: f32, pole: Option<Vec3>) {
        let pole = pole.unwrap_or_else(|| self.shape.d[SPINE2] * Vec3::new(if s == 0 { 0.5 } else { -0.5 }, -0.6, -0.6));
        self.rig.reach(ARM.map(|b| of(b, s)), to, pole, w, &mut self.pose, &mut self.shape);
    }

    /// A recording for standing still, faded in and out
    fn acting(&mut self, dt: f32) {
        if let Some(a) = self.act && self.act_now != Some(a) && self.act_w < 0.02 { self.act_now = Some(a); self.act_t = self.dice.roll() * self.lib.motion.clips[a].length; }
        self.act_t += dt;
        let on = self.act.is_some() && self.act == self.act_now;
        self.act_w = (self.act_w + if on { dt } else { -dt } * 2.2).clamp(0.0, 1.0);
    }

    fn locomotion(&mut self, dt: f32) {
        let (lib, scale, s) = (self.lib.clone(), self.rig.scale, self.speed);
        let m = &lib.motion;
        // standing: a calm breathing loop, broken up now and then
        self.idle_t += dt;
        let length = m.clips[self.idling].length;
        if self.idle_t > length {
            self.idle_t -= length;
            self.idle_next -= length;
            if self.idling != self.idle { self.idling = self.idle; }
            else if self.idle_next < 0.0 && !self.woman { self.idle_next = self.dice.between(8.0, 22.0); self.idling = lib.breaks[(self.dice.roll() < 0.5) as usize]; }
        }
        let length = m.clips[self.idling].length;
        m.sample(self.idling, self.idle_t, scale, &mut self.pose, true, false);
        let mut tmp = Pose::default();
        let e = self.idle_t.min(length - self.idle_t);
        if e < 0.5 { m.sample(self.idle, 0.0, scale, &mut tmp, true, false); self.pose.blend(&tmp, 1.0 - ss(0.0, 0.5, e)); }
        if self.act_w > 0.001 && let Some(a) = self.act_now { m.sample(a, self.act_t, scale, &mut tmp, true, false); self.pose.blend(&tmp, ss(0.0, 1.0, self.act_w)); }
        let mv = ss(0.02, 0.75, s);
        if mv <= 0.0 { self.rest = true; return; }
        let g = &self.gaits;
        let mut i = 0;
        while i < 3 && s > g[i + 1].speed { i += 1; }
        let u = ((s - g[i].speed) / (g[i + 1].speed - g[i].speed)).clamp(0.0, 1.0);
        let (a, b) = (g[i].clip, g[i + 1].clip);
        let len = lerp(m.stride_length(a, scale), m.stride_length(b, scale), u) * More::reach(s);
        self.blend = (a, b, u);
        // the first step from standing: the weight is on one foot, the other one goes. On the side of the turn first, otherwise the one behind
        if self.rest && dt > 0.0 {
            self.rest = false;
            let z = self.shape.p[of(FOOT, 0)].z - self.shape.p[of(FOOT, 1)].z;
            let right = if self.goal_turn.abs() > 0.35 { self.goal_turn > 0.0 } else if z.abs() > 0.04 { z < 0.0 } else { self.dice.roll() < 0.5 };
            let q = lib.facts(a).stance[right as usize]; // this foot carries
            self.stride = self.stride.floor() + (q[0] + q[1] * 0.5) % 1.0;
        }
        let old = self.stride;
        self.stride += if self.back { -1.0 } else { 1.0 } * dt * s / len.max(0.5);
        let ph = self.stride.rem_euclid(1.0);
        let mut out = Pose::default();
        m.stride(a, ph, scale, &mut out);
        if u > 0.0 { m.stride(b, ph, scale, &mut tmp); out.blend(&tmp, u); }
        if s > 3.15 { lib.stronger(&mut out, (a, b, u), s, ph, scale); }
        if self.leg_yaw.abs() > 0.02 { self.sidestep(&mut out); }
        self.pose.blend(&out, mv);
        if self.act_w > 0.001 && let Some(c) = self.act_now && lib.phones.contains(&c) { // a telephone stays at the ear while walking
            m.sample(c, self.act_t, scale, &mut tmp, true, false);
            for k in (CLAVICLE + 23..=HAND + 23).chain(37..N) { self.pose.turn[k] = self.pose.turn[k].slerp(tmp.turn[k], self.act_w * mv); }
            for k in [NECK, HEAD] { self.pose.turn[k] = self.pose.turn[k].slerp(tmp.turn[k], self.act_w * 0.7); }
        }
        for off in [0.06, 0.56] { if (old - off).floor() != (self.stride - off).floor() && s > 0.35 && self.grounded { self.events.push(Event::Foot(s)); } }
        if self.stride.abs() > 512.0 { self.stride = self.stride.rem_euclid(1.0); }
    }

    /// Sideways or backwards while the chest keeps facing ahead: the stride turns, the hips follow half way
    fn sidestep(&mut self, p: &mut Pose) {
        let (a, h2, rig) = (self.leg_yaw, self.leg_yaw * 0.5, &self.rig);
        let mut s = Shape::default();
        rig.work_out(p, &mut s);
        let h = p.hips;
        let to: [(Vec3, Quat); 2] = std::array::from_fn(|i| {
            let w = 0.1 * rig.scale * if i == 0 { 1.0 } else { -1.0 };
            (ry(a) * (s.p[of(FOOT, i)] - h - Vec3::X * w) + ry(h2) * Vec3::X * w + h, ry(h2) * s.d[of(FOOT, i)])
        });
        p.add(HIPS, ry(h2));
        for b in [SPINE, SPINE1] { p.add(b, ry(-h2 / 2.0)); }
        rig.work_out(p, &mut s);
        for i in 0..2 {
            let k = s.p[of(CALF, i)] - (s.p[of(THIGH, i)] + s.p[of(FOOT, i)]) * 0.5 + s.d[HIPS] * Vec3::new(if i == 0 { 0.02 } else { -0.02 }, 0.0, 0.12);
            rig.reach(LEG.map(|b| of(b, i)), to[i].0, k, 1.0, p, &mut s);
            rig.set(of(FOOT, i), to[i].1, p, &mut s);
            rig.work_out(p, &mut s);
        }
    }

    /// In the air: a recorded jump, its flight stretched to the real one. A plain drop uses the second half
    fn fly(&mut self, dt: f32) {
        self.air += (!self.grounded as u8 as f32 - self.air) * (dt * if self.grounded { 11.0 } else { 12.0 }).min(1.0);
        if self.air < 0.01 { self.lead = 0.0; return; }
        let lib = self.lib.clone();
        let k = ss(0.8, 2.4, self.speed);
        if self.lead == 0.0 { self.lead = if (self.stride * TAU + FRAC_PI_2).sin() >= 0.0 { 1.0 } else { -1.0 }; }
        let u = if self.grounded { 1.0 } else { ((3.1 - self.up_speed) / 6.2).clamp(if self.jumped { 0.0 } else { 0.45 }, 1.0) };
        let get = |n: usize| { let f = &lib.flights[n]; let mut p = Pose::default(); lib.motion.sample(f.clip, lerp(f.a, f.b, u), self.rig.scale, &mut p, false, n == 0 && f.lead != self.lead); p };
        let mut p = if k < 1.0 { let mut p = get(1); if k > 0.0 { p.blend(&get(0), k); } p } else { get(0) };
        p.hips = Vec3::Y * self.rig.rest[HIPS].y;
        self.pose.blend(&p, self.air * 0.95);
    }

    /// Breath, blows and looking around, on top of the recorded movement
    fn overlay(&mut self) {
        let b = (self.breath * TAU - FRAC_PI_2).sin() * 0.5 + 0.5;
        let (e, f, l) = (self.effort, self.flinch, self.look);
        let amp = 0.012 + 0.085 * e;
        let slump = e * 0.2 * (1.0 - ss(3.5, 5.5, self.speed)) + (1.0 - self.health / 100.0) * 0.1;
        let p = &mut self.pose;
        p.add(SPINE, rx(slump * 0.5 + f.x * 0.4));
        p.add(SPINE1, rx(slump * 0.45 - b * amp * 0.45 + f.x * 0.35) * rz(f.z * 0.4) * ry(f.y * 0.5 + l.x * 0.14));
        p.add(SPINE2, rx(slump * 0.25 - b * amp * 0.75 + f.x * 0.25) * rz(f.z * 0.3));
        for (s, k) in [(0, 1.0), (1, -1.0)] { p.add(of(CLAVICLE, s), rz(k * b * amp * 0.9)); p.add(of(UPPER_ARM, s), rz(k * b * amp * 0.35)); }
        p.add(NECK, rx(-slump * 0.45 + b * amp * 0.5 - f.x * 0.3 - l.y * 0.4) * ry(l.x * 0.45) * rz(-f.z * 0.3));
        p.add(HEAD, rx(-slump * 0.2 + b * amp * 0.35 - l.y * 0.5) * ry(l.x * 0.5));
    }

    /// A foot that carries weight stays where it was put; standing still, the feet are only moved by taking a step
    fn feet(&mut self, dt: f32, city: &dyn City) {
        self.rig.work_out(&self.pose, &mut self.shape);
        let lib = self.lib.clone();
        let mut to = [0, 1].map(|s| self.shape.p[of(FOOT, s)]);
        let mut rot = [0.0f32; 2];
        let (sn, cs) = self.heading.sin_cos();
        let on = dt > 0.0 && self.grounded && self.near;
        let still = self.speed < 0.25;
        let mut moved = false;
        for s in 0..2 {
            let ball = self.shape.p[of(TOE, s)];
            let at = DVec2::new(self.place.x + (ball.x * cs + ball.z * sn) as f64, self.place.z + (ball.z * cs - ball.x * sn) as f64);
            let weight = on && (still || lib.carries(self.blend, s, self.stride.rem_euclid(1.0)));
            let q = self.plant[1 - s];
            let p = &mut self.plant[s];
            if !on || p.on && p.at.distance(at) > 0.9 { *p = PLANT; continue; } // put down somewhere else: starts afresh
            let mut lift = 0.0;
            if p.step >= 0.0 { // a step on the spot
                p.step += dt / p.last;
                let u = p.step.min(1.0);
                let e = 1.0 - u * u * (3.0 - 2.0 * u);
                (p.off, p.turn, lift) = (p.from * e, p.from_turn * e, (PI * u).sin() * p.lift);
                if u >= 1.0 { p.step = -1.0; p.on = false; self.events.push(Event::Foot(0.5)); } else if !still { p.step = -1.0; p.on = false; }
            }
            if p.step < 0.0 {
                if weight {
                    if !p.on { p.on = true; p.at = at + p.off.as_dvec2(); p.yaw = self.heading + p.turn; }
                    p.off = (p.at - at).as_vec2();
                    p.turn = turn_of(p.yaw - self.heading);
                    let d = p.off.length();
                    if still {
                        let far = d > 0.13 || p.turn.abs() > 0.5;
                        if q.step < 0.0 && (far || d > 0.045 && self.calm > 0.35) && q.off.length() + q.turn.abs() * 0.25 <= d + p.turn.abs() * 0.25 + 0.01 {
                            let big = (d / 0.3 + p.turn.abs() / 1.6).min(1.0);
                            (p.step, p.from, p.from_turn, p.last, p.lift) = (0.0, p.off, p.turn, lerp(0.34, 0.24, big), lerp(0.035, 0.085, big));
                        }
                        if d > 0.34 { p.at = at + (p.off * 0.34 / d).as_dvec2(); }
                        if p.turn.abs() > 1.05 { p.yaw = self.heading + p.turn.signum() * 1.05; }
                    } else if d > 0.34 || p.turn.abs() > 0.9 { let k = (dt * 14.0).min(1.0); p.at -= (p.off * k).as_dvec2(); p.yaw -= p.turn * k; }
                } else { p.on = false; let k = (-dt * 11.0).exp(); p.off *= k; p.turn *= k; }
            }
            if p.off.x.abs() + p.off.y.abs() + p.turn.abs() + lift > 0.001 {
                moved = true;
                let f = &mut to[s];
                let (vx, vz) = (ball.x - f.x, ball.z - f.z);
                let (so, co) = p.turn.sin_cos();
                f.x += p.off.x * cs - p.off.y * sn + vx - (vx * co + vz * so);
                f.z += p.off.x * sn + p.off.y * cs + vz - (vz * co - vx * so);
                f.y += lift;
                rot[s] = p.turn;
            }
        }
        self.calm = if still && self.plant.iter().all(|p| p.step < 0.0) { self.calm + dt } else { 0.0 };
        let w = if self.grounded { 1.0 - ss(2.5, 5.0, self.speed) * 0.7 } else { 0.0 };
        let mut low = 0.0f32;
        for s in 0..2 {
            let mut h = 0.0;
            if w > 0.0 { let p = self.place + (ry(self.heading) * to[s]).as_dvec3(); h = ((city.height_at(p.x, p.z, self.place.y) - self.place.y) as f32).clamp(-0.32, 0.32) * w; }
            self.foot_h[s] += (h - self.foot_h[s]) * (dt * 16.0).min(1.0);
            to[s].y += self.foot_h[s];
            low = low.min(self.foot_h[s]);
        }
        let d = self.drop - low;
        if !moved && d.abs() < 0.002 && self.foot_h[0].abs() + self.foot_h[1].abs() < 0.002 { return; }
        // the weight moves over the standing foot during a step
        if still { for (s, m) in [(0, -1.0), (1, 1.0)] { if self.plant[s].step >= 0.0 { let k = (PI * self.plant[s].step.min(1.0)).sin(); self.pose.hips.x += m * 0.035 * k; self.pose.hips.y -= 0.012 * k; } } }
        self.pose.hips.y -= d;
        if self.drop > 0.02 { self.pose.add(HIPS, rx(self.drop * 0.9)); self.pose.hips.z -= self.drop * 0.28; }
        self.rig.work_out(&self.pose, &mut self.shape);
        for s in 0..2 {
            if rot[s] != 0.0 {
                let turned = ry(rot[s]) * self.shape.d[of(FOOT, s)];
                let pole = ry(rot[s] * 0.6) * self.knee(s);
                self.foot(s, to[s], 1.0, Some(pole));
                self.rig.set(of(FOOT, s), turned, &mut self.pose, &mut self.shape);
                self.rig.work_out(&self.pose, &mut self.shape);
            } else { self.foot(s, to[s], 1.0, None); }
        }
    }

    // ---------- cars

    /// Walks to the door of a car and gets in
    pub fn enter(&mut self, seat: Seat, r: &Ride) -> bool {
        if !self.free() || r.vehicle.speed.length() > 1.5 || r.vehicle.outside(r.cabin.door(seat.n)).distance(self.place) > 6.0 { return false; }
        self.seat = Some(seat);
        self.set(Mode::ToCar);
        true
    }
    pub fn leave(&mut self, r: &Ride) -> bool {
        if self.mode != Mode::Seat || !self.alive || r.vehicle.speed.length() > 1.5 { return false; }
        self.set(Mode::Exit);
        true
    }
    /// A blow to the car that this person sits in: at 50 km/h it hurts a little, near 140 it kills
    pub fn crash(&mut self, dv: f32) {
        if self.mode != Mode::Seat { return; }
        self.flinch_v.x += (dv * 1.1).clamp(0.0, 9.0);
        self.hurt((dv - 5.0).max(0.0).powi(2) * 0.08, Vec3::NEG_Z);
    }

    /// At the door already
    pub fn board(&mut self, seat: Seat, r: &Ride) { self.seat = Some(seat); self.begin_enter(r); }
    /// Gets out whatever the car does: another player's game has decided it
    pub fn climb_out(&mut self) { self.set(Mode::Exit); }

    /// At the door already, with somebody at the wheel
    pub fn board_full(&mut self, seat: Seat, r: &Ride) { self.seat = Some(seat); self.begin_pull(r); }
    fn begin_pull(&mut self, r: &Ride) { self.begin_enter(r); self.tug = Some(Tug { held: true, ..default() }); self.set(Mode::Pull); }
    /// Has hold of the driver, who has to come out now
    pub fn tears(&self) -> bool { self.mode == Mode::Pull && self.t > GRAB && self.grip.is_some() && self.tug.as_ref().is_some_and(|t| t.at.is_none()) }
    /// Reaches into an empty seat
    pub fn grasps(&self) -> bool { self.mode == Mode::Pull && self.grip.is_none() && self.tug.as_ref().is_some_and(|t| t.at.is_none()) }
    /// He comes: from now on the car is as good as taken
    pub fn torn(&mut self) { let t = self.t; if let Some(q) = &mut self.tug { q.at = Some(t); } }
    /// The driver is out of the seat, or there was none
    pub fn has_won(&self) -> bool { match self.mode { Mode::Pull => self.tug.as_ref().is_some_and(|t| t.at.is_some()), Mode::Enter | Mode::Seat => true, _ => false } }
    /// Somebody drags this person out of the seat
    pub fn pulled(&mut self) -> bool { if self.mode != Mode::Seat { return false; } self.set(Mode::Pulled); true }
    /// What a hand can take hold of, in the car's space
    pub fn grasp(&self) -> Grip { [UPPER_ARM, FOREARM, SPINE2].map(|b| self.shape.p[b]) }

    fn begin_enter(&mut self, r: &Ride) {
        let yaw = turn_of(self.heading - r.vehicle.heading);
        self.snap = self.pose.clone();
        self.snap.hips = ry(yaw) * self.snap.hips + r.vehicle.inside(self.place);
        self.snap.turn[HIPS] = ry(yaw) * self.snap.turn[HIPS];
        (self.speed, self.velocity, self.car_v, self.join) = (0.0, Vec3::ZERO, None, 0.0);
        self.set(Mode::Enter);
    }

    fn doors(&mut self, to: f32) {
        if self.door < 0.5 && to >= 0.5 { self.events.push(Event::Door(true)); } else if self.door > 0.05 && to <= 0.05 { self.events.push(Event::Door(false)); }
        self.door = to;
    }

    fn in_cabin(&mut self, dt: f32, want: &Want, city: &dyn City, r: &Ride) {
        let n = self.seat.map_or(0, |s| s.n);
        let v = r.vehicle.speed;
        self.root = (r.vehicle.place, r.turn);
        self.place = r.vehicle.place;
        self.heading = r.vehicle.heading;
        self.lean = Vec2::ZERO;
        let a = (ry(-r.vehicle.heading) * (v - self.car_v.unwrap_or(v)) / dt.max(1e-3)).clamp_length_max(60.0);
        self.car_v = Some(v);
        let k = (dt * 6.0).min(1.0);
        self.sway.x += ((-a.z * 0.012).clamp(-0.2, 0.35) + if self.alive { 0.0 } else { 0.75 } - self.sway.x) * k;
        self.sway.y += ((a.x * 0.022).clamp(-0.3, 0.3) - self.sway.y) * k;
        self.look.x += (r.steer * 0.45 * self.alive as u8 as f32 - self.look.x) * (dt * 4.0).min(1.0);
        self.idle_t += dt;
        self.join += dt;
        match self.mode {
            Mode::Pull => self.pull(want, city, r, n),
            Mode::Pulled => self.dragged(r, n),
            Mode::Enter => {
                let t = self.t / IN;
                let u = ((t - 0.26) / 0.56).clamp(0.0, 1.0);
                self.doors(if t < 0.86 { doors::open((t - 0.1) / 0.18) } else { doors::shut((t - 0.86) / 0.12) });
                self.cabin(r, n, u, (ss(0.02, 0.1, t) * (1.0 - ss(0.3, 0.42, t)), 1.0 - ss(0.1, 0.28, t)), ss(0.8, 0.87, t) * (1.0 - ss(0.96, 1.0, t)));
                if self.join < 0.3 { self.pose.blend(&self.snap, 1.0 - ss(0.0, 0.3, self.join)); self.rig.work_out(&self.pose, &mut self.shape); }
                if t >= 1.0 { self.doors(0.0); self.events.push(Event::Seated); self.set(Mode::Seat); }
            }
            Mode::Exit => {
                let t = self.t / OUT;
                let u = 1.0 - ((t - 0.16) / 0.6).clamp(0.0, 1.0);
                self.doors(if t < 0.8 { doors::open((t - 0.05) / 0.15) } else { doors::shut((t - 0.82) / 0.15) });
                self.cabin(r, n, u, (ss(0.76, 0.84, t) * (1.0 - ss(0.96, 1.0, t)), 1.0 - ss(0.84, 0.97, t)), ss(0.0, 0.06, t) * (1.0 - ss(0.2, 0.32, t)));
                if t >= 1.0 || t > 0.8 && want.go.length() > 0.3 { self.step_out(r, n, city); }
            }
            _ => self.cabin(r, n, 1.0, (0.0, 0.0), 0.0),
        }
    }

    /// Opens the door, takes the driver by arm and chest with both hands, leans back and throws him past
    fn pull(&mut self, want: &Want, city: &dyn City, r: &Ride, n: u8) {
        let Some(mut q) = self.tug.take() else { return self.set(Mode::Enter) };
        let (t, k) = (self.t, self.rig.scale);
        let push = want.go.length() > 0.5;
        if !push { q.held = false; }
        if q.at.is_none() {
            if push && !q.held || r.vehicle.speed.length() > 2.0 { return self.step_out(r, n, city); } // thought better of it, or the car drives off
            if self.grip.is_none() && (!self.soon || t > 1.6) { (self.t, self.join, self.mode) = (0.2 * IN, 0.15, Mode::Enter); return; } // nobody there after all
        }
        if self.grip.is_some() { q.last = self.grip; }
        let e = q.at.map_or(0.0, |at| t - at);
        let (x0, z0) = (r.cabin.door_x(), r.cabin.door_z(n));
        let g = ss(0.26, GRAB, t) * (1.0 - ss(DRAG - 0.03, DRAG + 0.12, e));
        let back = ss(0.02, DRAG, e);
        let give = back * (1.0 - ss(DRAG, CLEAR, e));
        self.doors(doors::open((t - 0.03) / 0.23));
        let p = &mut self.pose;
        self.lib.motion.sample(self.idle, self.idle_t, k, p, true, false);
        p.hips = Vec3::new(x0 + 0.04 + 0.2 * give - 0.14 * g * (1.0 - back), p.hips.y - 0.1 * g - 0.05 * give, z0 - 0.36);
        p.add(HIPS, ry(-lerp(0.7, 1.15, g) + give * 0.75));
        let lean = 0.5 * g * (1.0 - back) - 0.22 * give;
        for (b, w) in [(SPINE, 0.45), (SPINE1, 0.35), (SPINE2, 0.2)] { p.add(b, rx(lean * w * 1.6) * ry(0.35 * give * w)); }
        p.add(NECK, rx(0.12 * g));
        self.rig.work_out(&self.pose, &mut self.shape);
        // wide, bent legs take the weight; the feet stay where they were put
        let foot = |x: f32, z: f32| ry(-1.0) * Vec3::new(x, 0.0, z) + Vec3::new(x0 + 0.06, 0.1 * k, z0 - 0.36);
        self.foot(0, foot(0.13, 0.2 - 0.02 * back), 1.0, None);
        self.foot(1, foot(-0.15, -0.2), 1.0, None);
        self.rig.set(of(FOOT, 0), ry(-0.8), &mut self.pose, &mut self.shape);
        self.rig.set(of(FOOT, 1), ry(-1.35), &mut self.pose, &mut self.shape);
        self.rig.work_out(&self.pose, &mut self.shape);
        if g > 0.0 && let Some([arm, fore, chest]) = q.last {
            self.hand(1, arm.lerp(chest, 0.35) + Vec3::new(0.05, 0.07, 0.06), g, Some(Vec3::new(0.4, -0.7, -0.5)));
            self.hand(0, arm.lerp(fore, 0.6) + Vec3::new(0.05, 0.02, 0.02), g, Some(Vec3::new(0.5, -0.7, 0.3)));
            for (s, m) in [(0, -1.0), (1, 1.0)] { for b in INDEX..INDEX + 12 { self.pose.add(of(b, s), rz(m * 0.6 * g)); } }
        }
        self.pose.blend(&self.snap, 1.0 - ss(0.0, 0.22, t));
        self.rig.work_out(&self.pose, &mut self.shape);
        let w = if q.at.is_none() { ss(0.0, 0.1, t) * (1.0 - ss(0.26, 0.36, t)) } else { 0.0 };
        if w > 0.0 { self.hand(1, Vec3::new(lerp(r.cabin.size.x / 2.0 + 0.03, x0 - 0.15, ss(0.05, 0.26, t)), 0.88, z0 - 0.13), w, Some(Vec3::new(-0.2, -0.8, -0.6))); self.rig.work_out(&self.pose, &mut self.shape); }
        if e > CLEAR { self.snap = self.pose.clone(); (self.t, self.join, self.mode) = (0.24 * IN, 0.0, Mode::Enter); return; }
        self.tug = Some(q);
    }

    /// Half a second in somebody's hands, then onto the road
    fn dragged(&mut self, r: &Ride, n: u8) {
        let u = self.t / DRAG;
        let (k, fly) = (ss(0.0, 0.9, u), ss(0.0, 0.4, u));
        self.cabin(r, n, 1.0 - 0.66 * k, (0.0, 0.0), 0.0);
        self.pose.add(SPINE, rz(-0.35 * fly));
        self.pose.add(SPINE1, rz(-0.25 * fly) * rx(-0.15 * fly));
        self.pose.add(HEAD, rz(0.3 * fly));
        self.rig.work_out(&self.pose, &mut self.shape);
        let h = self.shape.p[SPINE2];
        self.hand(0, h + Vec3::new(0.5, 0.12 + 0.1 * (u * 9.0).sin(), 0.12), fly, None);
        self.hand(1, h + Vec3::new(-0.22 + 0.4 * k, 0.3 + 0.08 * (u * 11.0 + 1.0).sin(), 0.34), fly, None);
        self.rig.work_out(&self.pose, &mut self.shape);
        if u < 1.0 { return; }
        let v = ry(r.vehicle.heading) * Vec3::new(2.5, 0.25, -0.55) + r.vehicle.speed;
        let up = r.vehicle.place.y;
        (self.seat, self.door) = (None, 0.0);
        self.velocity = v;
        let m = self.awake();
        self.events.push(Event::Left);
        self.fall_down(m, move |p| v * lerp(0.5, 1.12, (((p.y - up) / 1.2) as f32).clamp(0.0, 1.0)));
        if let Some(f) = &mut self.fall { f.inside = [true; super::fall::J]; }
        self.hurt(4.0, Vec3::NEG_Y);
    }

    /// From the car's space back into the world, beside the door
    fn step_out(&mut self, r: &Ride, n: u8, city: &dyn City) {
        self.doors(0.0);
        let d = r.cabin.door(n);
        let p = r.vehicle.outside(d);
        self.snap = self.pose.clone();
        self.snap.hips -= d;
        self.place = DVec3::new(p.x, city.height_at(p.x, p.z, p.y + 0.3), p.z);
        (self.heading, self.dir, self.seat, self.mix) = (r.vehicle.heading, r.vehicle.heading, None, (0.35, 0.35));
        (self.idling, self.plant, self.rest, self.velocity, self.speed, self.grounded, self.a) = (self.idle, [PLANT; 2], true, Vec3::ZERO, 0.0, true, 0.0);
        self.root = (self.place, ry(self.heading));
        self.pose = self.snap.clone();
        self.rig.work_out(&self.pose, &mut self.shape);
        self.events.push(Event::Left);
        self.set(Mode::Walk);
    }

    /// The body in the car's space. `u`: 0 standing by the door, 1 seated; `h`: hand on the handle and how far the door is from it; `close`: pulling the door shut
    fn cabin(&mut self, r: &Ride, n: u8, u: f32, h: (f32, f32), close: f32) {
        let (c, m, k) = (r.cabin, &self.lib.motion, self.rig.scale);
        let guest = n > 0;
        let back = n > 1;
        let s = c.place_of(n);
        let (x0, z0) = (c.door_x(), c.door_z(n));
        let w = ss(0.1, 0.75, u);
        let p = &mut self.pose;
        m.sample(self.idle, self.idle_t, k, p, true, false);
        let mut sit = Pose::default();
        m.sample(self.lib.sit, self.idle_t % 6.0, k, &mut sit, true, false);
        let stand = p.hips.y;
        p.blend(&sit, w);
        p.turn[HIPS] = p.turn[HIPS].slerp(Quat::IDENTITY, w);
        let (a, b, e) = (ss(0.0, 0.45, u), ss(0.25, 0.8, u), ss(0.6, 1.0, u));
        p.hips = Vec3::new(lerp(lerp(x0, s.x + 0.42, a), s.x, b), lerp(lerp(stand, 0.72, a), s.y, ss(0.35, 0.9, u)), lerp(z0, s.z, ss(0.0, 0.6, u)));
        // the seat of a lorry is high: climbs up first, then in
        let high = if guest { 0.0 } else { ((s.y - 0.85) / 0.5).clamp(0.0, 1.0) };
        if high > 0.0 {
            p.hips.y = lerp(p.hips.y, lerp(stand, s.y, ss(0.0, 0.62, u)) + 0.1 * (PI * (u / 0.9).min(1.0)).sin(), high);
            p.hips.x = lerp(p.hips.x, lerp(lerp(x0, c.size.x / 2.0 + 0.12, ss(0.0, 0.35, u)), s.x, ss(0.42, 0.86, u)), high);
        }
        if e > 0.0 && !c.open { p.hips.y -= e * (s.y + 0.98 - (c.size.z - 0.17)).clamp(0.0, 0.15); } // a low roof: sits deeper
        let duck = (PI * (u * 1.05).min(1.0)).sin() * (1.0 - 0.65 * high);
        let rec = -0.3 * e;
        let (sw, f) = (self.sway, self.flinch);
        p.add(HIPS, rx(rec * 0.8 + duck * 0.3));
        p.add(SPINE, rx(duck * 0.3 + sw.x * 0.5) * rz(duck * 0.16));
        p.add(SPINE1, rx(duck * 0.3 + rec * 0.15 + sw.x * 0.5) * rz(sw.y * 0.7 + duck * 0.12));
        p.add(NECK, rx(duck * 0.25 - rec * 0.1 + f.x) * rz(-sw.y * 0.6));
        p.add(HEAD, rx(-rec * 0.05 + duck * 0.1 + f.x * 0.8) * ry(self.look.x * 0.6));
        p.add(SPINE2, rx(-(self.breath * TAU).sin() * (0.01 + 0.04 * self.effort)));
        self.rig.work_out(&self.pose, &mut self.shape);
        // the right leg goes first, then the left one follows the body in
        let arc = |a: Vec3, b: Vec3, t: f32, lift: f32| a.lerp(b, ss(0.0, 1.0, t)) + Vec3::Y * (PI * t.clamp(0.0, 1.0)).sin() * lift;
        let fy = (s.y - 0.3).max(0.34);
        let reach = if back { -0.16 } else { 0.0 };
        let z1 = z0 + 0.02;
        let gas = if guest { 0.0 } else { r.gas.clamp(0.0, 1.0) * 0.03 };
        let (r0, r1) = (Vec3::new(x0 - 0.1, 0.1 * k, z1), Vec3::new(s.x - 0.1, fy, s.z + 0.66 + reach + gas));
        let l0 = arc(Vec3::new(x0 + 0.1, 0.1 * k, z1), Vec3::new(c.size.x / 2.0 + 0.2, lerp(0.1 * k, s.y - 0.75, high), z1 + 0.12), ((u - 0.3 + 0.18 * high) / 0.2).clamp(0.0, 1.0), 0.05);
        let l1 = Vec3::new(s.x + 0.12, fy - 0.02, s.z + 0.6 + reach);
        let (tr, tl) = (((u - 0.06) / 0.44).clamp(0.0, 1.0), ((u - 0.52) / 0.44).clamp(0.0, 1.0));
        self.foot(1, arc(r0, r1, tr, 0.26), 1.0, Some(Vec3::new(-0.1, 0.8, 0.7)));
        self.foot(0, arc(l0, l1, tl, 0.3), 1.0, Some(Vec3::new(0.15 + 0.4 * (PI * tl).sin(), 0.8, 0.7)));
        self.rig.set(of(FOOT, 1), rx(-0.5 * tr), &mut self.pose, &mut self.shape);
        self.rig.set(of(FOOT, 0), rx(-0.35 * tl), &mut self.pose, &mut self.shape);
        self.rig.work_out(&self.pose, &mut self.shape);
        // hands: the door, then the wheel. The wrist sits behind the rim, the palm on it
        let g = (r.steer * 1.35).clamp(-1.15, 1.15);
        let wheel = |sg: f32| if guest { s + Vec3::new(sg * 0.12, 0.19, if back { 0.3 } else { 0.34 }) } else { let a = sg * 1.6 + g; c.wheel + Vec3::new(a.sin() * c.wheel_r, a.cos() * c.wheel_r * 0.9 + 0.02, a.cos() * c.wheel_r * c.tilt.tan().min(1.4) * 0.94 - 0.1) };
        let door = Vec3::new(lerp(c.size.x / 2.0 + 0.03, x0 - 0.2, 1.0 - h.1), 0.88, z0 - 0.13);
        if h.0 > 0.0 { self.hand(1, door, h.0, Some(Vec3::new(-0.2, -0.8, -0.6))); }
        self.hand(1, wheel(-1.0), ss(0.3, 0.75, u), Some(Vec3::new(-0.6, -0.8, -0.1)));
        self.hand(0, wheel(1.0), ss(0.65, 0.95, u) * (1.0 - close), Some(Vec3::new(0.6, -0.8, -0.1)));
        if close > 0.0 { self.hand(0, Vec3::new(c.size.x / 2.0 - 0.09, 0.75, s.z + 0.28), close, Some(Vec3::new(0.5, -0.8, -0.2))); }
        if u > 0.75 {
            for (q, m) in [(0, 1.0), (1, -1.0)] {
                let grip = ss(0.75, 1.0, u) * if q == 0 { 1.0 - close } else { 1.0 };
                for b in INDEX..INDEX + 12 { self.pose.add(of(b, q), rz(-m * if guest { 0.16 } else { 0.45 } * grip)); }
            }
        }
        if c.side(n) < 0.0 { // everything is worked out on the left and mirrored at the end
            let old = self.pose.turn;
            for k in 0..N { let q = old[swap(k)]; self.pose.turn[k] = Quat::from_xyzw(q.x, -q.y, -q.z, q.w); }
            self.pose.hips.x = -self.pose.hips.x;
        }
        self.rig.work_out(&self.pose, &mut self.shape);
    }
}
