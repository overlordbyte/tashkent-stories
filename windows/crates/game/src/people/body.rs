//! A person: walking and running, jumping, falling and getting up, getting into a car and out of it. The rules of `character.js` of the browser game,
//! which moves its people the same way. Nothing here knows about the screen: `step` moves the person, `shape` then holds the bones.

mod care;
mod saddle;
pub use care::{Bed, Care, REACH, Task};

use super::doors;
use super::fall::{Fall, Muscle};
use super::matching::{AHEAD, Glide, Leap, LeapKind, Moment, Take, WIDE, Walker};
use super::moves::{Gait, Library};
use super::motion::{ClipId, N, Pose, bone::{side as of, *}, lerp, ss, swap, turn_of};
use super::rig::{Rig, Shape};
use super::{Dice, Ride, Vehicle};
use crate::arms::hold::{Bones, Hold};
#[path = "swim.rs"]
pub mod swim;
#[path = "table.rs"]
pub mod table;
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
/// How fast a jump leaves the ground, metres a second
const LEAP: f32 = 2.9;
/// Moving over to the next seat, when a wall stands before the own door
const OVER: f32 = 0.5;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Mode { #[default] Walk, ToCar, Enter, Seat, Exit, Fall, Rise, /// at the open door, dragging the driver out
    Pull, /// being dragged out
    Pulled, /// no ground under the feet in deep water; at the seat of a boat or a helicopter; falling from high up or hanging under a parachute: swim.rs
    Swim, Craft, Glide, /// cross-legged at the low table of a choyxona, with tea and osh: table.rs
    Table }
impl Mode { pub const ALL: [Mode; 13] = [Mode::Walk, Mode::ToCar, Mode::Enter, Mode::Seat, Mode::Exit, Mode::Fall, Mode::Rise, Mode::Pull, Mode::Pulled, Mode::Swim, Mode::Craft, Mode::Glide, Mode::Table]; }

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
struct Tug { held: bool, at: Option<f32>, last: Option<Grip>, hold: f32 }

/// Speed and facing, as they follow what is wanted: starting, braking and turning take a body with weight some time
#[derive(Clone, Copy, Default)]
struct Motor { v: Vec2, a: Vec2, yaw: f32, spin: f32 }
impl Motor {
    /// `go`: the wanted speed, `goal`: the wanted facing; `quick`: 1 in the street; `aim`: faces something, whatever way it goes
    fn step(&mut self, go: Vec2, goal: f32, quick: f32, aim: bool, dt: f32) {
        let s = self.v.length();
        // who turns back at a run first brakes, half turned, and pivots over the planted foot when the speed is gone
        let mut goal = goal;
        if !aim && s > 0.5 && go.length() > 0.3 {
            let way = self.v.x.atan2(self.v.y);
            if turn_of(go.x.atan2(go.y) - way).abs() > 1.9 { goal = way + turn_of(goal - self.yaw).signum() * lerp(1.25, 0.15, ss(0.7, 3.2, s)); }
        }
        let diff = turn_of(goal - self.yaw);
        // from standing the body first turns, then goes
        let go = if aim { go } else { go * lerp(1.0, lerp(0.22, 1.0, ss(0.4, 1.6, s)), ss(0.6, 1.9, diff.abs())) };
        let d = go - self.v;
        let dir = if s > 0.2 { self.v / s } else { d.normalize_or_zero() };
        let along = d.dot(dir);
        let across = d - dir * along;
        let to = dir * (along * 7.0).clamp(-lerp(4.6, 8.6, ss(1.0, 5.0, s)), lerp(4.4, 2.9, ss(1.0, 6.0, s)) * quick) + (across * 7.0).clamp_length_max(lerp(4.5, 9.5, ss(1.0, 5.0, s)));
        self.a += (to - self.a) * (dt * 14.0).min(1.0);
        self.v += self.a * dt;
        if (go - self.v).length() < 0.02 && self.a.length() < 0.5 { (self.v, self.a) = (go, Vec2::ZERO); }
        let most = if aim { 9.0 } else { lerp(4.2, 5.0, ss(0.3, 2.5, s)) * quick.sqrt() };
        self.spin += ((diff * 7.0).clamp(-most, most) - self.spin) * (dt * 12.0).min(1.0);
        self.yaw = turn_of(self.yaw + self.spin * dt);
    }
}

/// Where the pose comes from: a recording of standing, the best moment of all recordings, or a stride that may go sideways while the chest looks ahead
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Source { Stand, Match, Stride, /// a jump, from the crouch until the landing is over
    Leap }

struct GetUp { clip: ClipId, mirror: bool, t: f32, rate: f32, fresh: bool }

pub struct Body {
    lib: Arc<Library>, pub rig: Rig, woman: bool, gaits: [Gait; 5], idle: ClipId, pub paces: Paces,
    pub place: DVec3, pub heading: f32, pub speed: f32, pub velocity: Vec3, pub up_speed: f32, pub grounded: bool, pub mode: Mode, pub seat: Option<Seat>,
    pub health: f32, pub alive: bool, /// 0 closed, 1 open: the door this person is using
    pub door: f32, /// the seat whose door that is: a wall may stand before the own one
    pub by: u8, pub events: Vec<Event>, /// Another recording for standing still: talking, a telephone
    pub act: Option<ClipId>, /// Close enough for the finer details of the feet
    pub near: bool, /// On a seat that is not a car's: stays there
    pub pinned: bool, /// what a police officer carries
    pub tablet: Option<Box<super::tablet::Tablet>>, /// what somebody of the ambulance is busy with
    pub care: Option<Box<Care>>, /// lies on a stretcher
    pub bed: Option<Bed>, /// too badly hurt to get up without help
    pub waits: bool,
    pose: Pose, pub shape: Shape, /// Where the body is and how it leans, in the world
    pub root: (DVec3, Quat),
    t: f32, dice: Dice, goal_turn: f32, stride: f32, idle_t: f32, idling: ClipId, idle_next: f32, breath: f32, effort: f32,
    drop: f32, drop_v: f32, turn_v: f32, acc: f32, lean: Vec2, flinch: Vec3, flinch_v: Vec3, foot_h: [f32; 2], tilt: [f32; 2], slope: f32, aims: bool, look: Vec2, sway: Vec2,
    dir: f32, leg_yaw: f32, back: bool, act_w: f32, act_t: f32, act_now: Option<ClipId>, plant: [Plant; 2], calm: f32, push: f32, bump: f32, held: bool,
    snap: Pose, feet: [Vec3; 2], rising: Glide, fresh: f32, /// the last two poses in the space of the new mode, so that it begins with the movement of the old one: seconds between them, and how long half of it lasts
    balls: [DVec2; 2], leans: f32, cutting: Option<Box<(Pose, Pose, f32, f32)>>, shut: bool, pub(super) fall: Option<Fall>, fell: (DVec3, f32, f32, Option<f32>), up: Option<GetUp>, car_v: Option<Vec3>, regain: f32, join: f32, tug: Option<Tug>,
    /// The jump that is going on, and how far its recording has got
    leap: Option<(Leap, f32)>,
    pub source: Source, pub walker: Walker, glide: Glide, shown: [Pose; 2], shown_dt: f32, style: u8, accel: Vec2, was_go: Vec2, settle: f32, down: [bool; 2], down_t: [f32; 2],
    /// How far the body is from `place`, and turned away from `heading`: recorded steps do not go exactly where the player wants
    off: Vec2, off_yaw: f32,
    /// What the hands do with a weapon
    pub hold: Option<Box<Hold>>, /// a place in the world that the right hand is held to, with a telephone
    pub reach: Option<DVec3>, /// both hands in the air, 0 to 1, and no weapon touches them: somebody who sells things
    pub yields: f32, /// kicks, throws or keeps a goal (balls/poses.rs)
    pub play: Option<crate::balls::poses::Play>, pub spared: bool, /// the way the last blow went
    pub blow: Vec3,
    /// The person in the seat that this one walks to, if they may be pulled out; set anew before every step (theft.rs)
    pub grip: Option<Grip>, /// somebody is certainly in there, but not on the stage yet
    pub soon: bool,
    saddle: saddle::Saddle, pub swim: swim::Swim, pub table: table::Table, /// the place at the floor of a boat or a helicopter where this person sits, and where the hands are, seen from there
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
        let mut gaits = lib.ways.gaits[woman as usize];
        if let Some((i, g)) = walk { gaits[i] = g; }
        let style = walk.and_then(|(i, g)| lib.ways.walks[woman as usize].iter().position(|w| w.0 == i && w.1.clip == g.clip)).unwrap_or(0) as u8 + 1;
        let idle = lib.idle[woman as usize];
        let mut dice = Dice::new(seed);
        let (idle_t, breath) = (dice.between(0.0, 8.0), dice.roll());
        let mut b = Body {
            lib: lib.clone(), rig, woman, gaits, idle, paces, place: DVec3::ZERO, heading: 0.0, speed: 0.0, velocity: Vec3::ZERO, up_speed: 0.0, grounded: true, mode: Mode::Walk, seat: None, health: 100.0, alive: true, door: 0.0, by: 0, events: Vec::new(), act: None, near: true, pinned: false, tablet: None, care: None, bed: None, waits: false,
            pose: default(), shape: default(), root: (DVec3::ZERO, Quat::IDENTITY), t: 0.0, dice, goal_turn: 0.0, stride: 0.0, idle_t, idling: idle, idle_next: 6.0, breath, effort: 0.0,
            drop: 0.0, drop_v: 0.0, turn_v: 0.0, acc: 0.0, lean: Vec2::ZERO, flinch: Vec3::ZERO, flinch_v: Vec3::ZERO, foot_h: [0.0; 2], tilt: [0.0; 2], slope: 0.0, aims: false, look: Vec2::ZERO, sway: Vec2::ZERO, dir: 0.0, leg_yaw: 0.0, back: false,
            act_w: 0.0, act_t: 0.0, act_now: None, plant: [PLANT; 2], calm: 0.0, push: 0.0, bump: 0.0, held: false, snap: default(), feet: default(), rising: default(), fresh: 0.0, balls: default(), leans: 1.0, cutting: None, shut: false, fall: None, fell: default(), up: None, car_v: None, regain: 0.0, join: 9.0, tug: None, grip: None, soon: false, saddle: default(), leap: None, source: Source::Stand, walker: default(), glide: default(), shown: default(), shown_dt: 0.0, style, accel: Vec2::ZERO, was_go: Vec2::ZERO, settle: 0.0, down: [true; 2], down_t: [0.0; 2], off: Vec2::ZERO, off_yaw: 0.0, hold: None, swim: default(), table: default(), carry: None, grips: None, reach: None, yields: 0.0, play: None, spared: false, blow: Vec3::ZERO,
        };
        b.standing(0.0);
        b.shown = [b.pose.clone(), b.pose.clone()];
        b.rig.work_out(&b.pose, &mut b.shape);
        b
    }

    /// Puts the person somewhere, whole and standing
    #[cfg(test)] pub fn lib_size(&self) -> (usize, usize) { self.lib.book.size() }
    pub fn stand(&mut self, place: DVec3, heading: f32) {
        (self.place, self.heading, self.dir) = (place, heading, heading);
        (self.speed, self.velocity, self.up_speed, self.grounded) = (0.0, Vec3::ZERO, 0.0, true);
        (self.health, self.alive, self.seat, self.fall, self.up, self.door, self.tug) = (100.0, true, None, None, None, 0.0, None);
        (self.bed, self.waits) = (None, false);
        (self.drop, self.drop_v, self.flinch, self.flinch_v, self.fresh, self.plant, self.leg_yaw) = (0.0, 0.0, Vec3::ZERO, Vec3::ZERO, 0.0, [PLANT; 2], 0.0);
        self.leap = None;
        (self.swim, self.carry, self.grips) = (default(), None, None);
        (self.cutting, self.shut) = (None, false);
        (self.source, self.accel, self.down) = (Source::Stand, Vec2::ZERO, [true; 2]);
        (self.off, self.off_yaw) = (Vec2::ZERO, 0.0);
        self.glide.stop();
        self.set(Mode::Walk);
        self.root = (place, ry(heading));
    }
    /// Puts the person somewhere else as they are
    pub fn moved(&mut self, place: DVec3, heading: f32) { let (h, a) = (self.health, self.alive); self.stand(place, heading); (self.health, self.alive) = (h, a); }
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
    pub fn sit(&mut self, seat: Seat) { (self.seat, self.car_v, self.fall, self.door, self.shut, self.cutting) = (Some(seat), None, None, 0.0, false, None); self.set(Mode::Seat); }

    fn set(&mut self, m: Mode) {
        (self.mode, self.t) = (m, 0.0);
        if !matches!(m, Mode::Walk | Mode::ToCar) { (self.off, self.off_yaw, self.source, self.accel) = (Vec2::ZERO, 0.0, Source::Stand, Vec2::ZERO); self.glide.stop(); }
    }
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
        if self.bed.is_some() { return self.lie(dt); }
        match (self.mode, ride) {
            (Mode::Swim, _) => self.swim(dt, want, city),
            (Mode::Craft, _) => self.aboard(dt),
            (Mode::Glide, _) => self.glide(dt, want, city),
            (Mode::Table, _) => self.supper(dt, want),
            (Mode::Walk, _) => self.walk(dt, want, city, cars, None),
            (Mode::ToCar, Some(r)) => self.walk(dt, want, city, cars, Some(r)),
            (Mode::Fall, _) => self.tumble(dt, city, cars),
            (Mode::Rise, _) => self.rise(dt, city, cars),
            (_, Some(r)) => self.in_cabin(dt, want, city, r),
            (_, None) => { let (p, h) = (self.place, self.heading); let w = (self.health, self.alive); self.stand(p, h); (self.health, self.alive) = w; } // the car is gone
        }
        if let Some(p) = self.reach && self.mode == Mode::Walk { let to = self.root.1.inverse() * (p - self.root.0).as_vec3(); self.hand(1, to, 1.0, None); }
        if self.yields > 0.0 && self.mode == Mode::Walk { let w = ss(0.0, 1.0, self.yields); for s in 0..2 { let x = if s == 0 { 0.27 } else { -0.27 }; let to = self.shape.p[HEAD] + self.shape.d[SPINE2] * Vec3::new(x, 0.13 * w, 0.12); self.hand(s, to, w, None); } }
        if let Some(p) = &mut self.play && self.mode == Mode::Walk && self.alive { p.layer(&self.rig, &mut self.pose, &mut self.shape); }
        let Some(mut h) = self.hold.take() else { return };
        let seat = self.seat.filter(|_| self.mode == Mode::Seat).map(|s| s.n);
        if matches!(self.mode, Mode::Walk | Mode::ToCar) || seat.is_some() && h.arm().short() {
            h.layer(dt, &mut Bones { rig: &self.rig, pose: &mut self.pose, s: &mut self.shape, motion: &self.lib.motion, root: self.root, speed: self.speed, able: self.alive && self.mode != Mode::ToCar, seat });
        } else { h.rest(&self.shape, self.in_car()); }
        self.hold = Some(h);
    }

    fn vitals(&mut self, dt: f32) {
        let moving = self.mode == Mode::Walk;
        let want = if moving && self.speed > 3.0 { 0.05 + 0.3 * ss(4.0, 8.0, self.speed) } else if self.mode == Mode::Seat { 0.5 * self.saddle.work } else { 0.0 };
        if moving { self.saddle.work = 0.0; self.swim.tire(dt / 25.0); }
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
            Mode::Walk | Mode::ToCar | Mode::Rise | Mode::Pull | Mode::Pulled | Mode::Swim | Mode::Craft | Mode::Glide | Mode::Table => { (self.carry, self.grips) = (None, None); (self.door, self.tug) = (0.0, None); self.seat = None; let (v, d, y) = (self.velocity, dir.with_y(0.0), self.place.y); let m = Muscle { legs: [self.dice.between(0.2, 0.5), self.dice.between(0.2, 0.5)], core: 0.7, brace: 0.0 }; self.fall_down(m, move |p| v + d * (((p.y - y) as f32 - 0.6) * 0.9).clamp(0.0, 0.9)); }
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
            if self.t <= dt { self.by = if self.grip.is_some() || self.soon { seat.n } else { self.door_free(r, seat.n, city).unwrap_or(seat.n) }; }
            let sd = c.side(self.by);
            let mut p = r.vehicle.inside(self.place);
            let mid = Vec3::Z * c.mid;
            p -= mid; // round the middle of the body
            let (hw, hl) = (c.size.x / 2.0, c.size.y / 2.0);
            let door = Vec3::new(c.door_x(), 0.0, c.door_z(self.by)) - mid;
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
                let d = ry(r.vehicle.heading) * d.normalize_or_zero() * if g == door { (far * 0.6).clamp(0.28, 1.0) } else { 1.0 };
                go = Vec2::new(d.x, d.z);
                pace = Pace::Run;
            }
        }
        let mag = go.length().min(1.0);
        let mut target = if self.alive && !self.pinned { mag * self.paces.0[pace as usize] } else { 0.0 };
        if self.swim.depth > 0.1 { target = target.min(lerp(5.0, 1.5, ss(0.2, 1.0, self.swim.depth))); } // wading
        let aim = if self.mode == Mode::Walk { face } else { None };
        self.aims = aim.is_some();
        let way = (mag > 0.05).then(|| go.x.atan2(go.y));
        let goal = aim.or(way).unwrap_or(self.heading);
        let diff = turn_of(goal - self.heading);
        self.goal_turn = diff;
        if aim.is_some() && let Some(w) = way { // backwards nobody runs
            let a = turn_of(w - self.heading).abs();
            target = target.min(2.5 - 0.7 * ss(0.9, 2.6, a));
        }
        // who walks straight into a car stands still; at an angle the walk goes on along its side
        if target > 0.0 && self.mode == Mode::Walk && let Some(w) = way {
            for n in cars.iter().filter_map(|c| c.blocks(self.place)) { let into = -toward(w).dot(n); if into > 0.0 { let along = (1.0 - into * into).max(0.0).sqrt(); target *= if along < 0.35 { 0.0 } else { along }; } }
        }
        let go = way.map_or(Vec2::ZERO, |w| Vec2::new(w.sin(), w.cos()) * target);
        let quick = (self.paces.0[1] / 3.05).powf(0.7);
        let mut motor = Motor { v: Vec2::new(self.dir.sin(), self.dir.cos()) * self.speed, a: self.accel, yaw: self.heading, spin: self.turn_v };
        let was = self.speed;
        if self.grounded { motor.step(go, goal, quick, aim.is_some(), dt); }
        (self.accel, self.heading, self.turn_v, self.speed) = (motor.a, motor.yaw, motor.spin, motor.v.length());
        if self.speed > 0.05 { self.dir = motor.v.x.atan2(motor.v.y); } else if aim.is_none() { self.dir = self.heading; }
        self.acc += ((self.speed - was) / dt - self.acc) * (dt * 7.0).min(1.0);
        let a = turn_of(self.dir - self.heading);
        self.back = if self.back { a.abs() > 1.65 } else { a.abs() > 1.95 };
        let b = if self.speed > 0.1 { if self.back { turn_of(a + PI) } else { a } } else { 0.0 };
        self.leg_yaw += ((b - self.leg_yaw) * (dt * 10.0).min(1.0)).clamp(-dt * 9.0, dt * 9.0);
        self.push = (self.push - dt).max(0.0);
        self.bump = (self.bump - dt).max(0.0);
        let own = toward(self.dir) * self.speed;
        if self.push > 0.0 { self.velocity = self.velocity.lerp(own, (dt * 7.0).min(1.0)); } else if self.grounded { self.velocity = own; }
        let from = self.place;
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
        // nothing puts anybody through a wall: neither a long picture nor a car that shoves
        if !self.pinned && city.crosses([from.x, from.z], [self.place.x, self.place.z], self.place.y + 0.9) { (self.place.x, self.place.z, self.speed) = (from.x, from.z, self.speed * 0.5); }
        // leans into turns and into speeding up
        let sideways = 1.0 - ss(0.3, 1.4, self.leg_yaw.abs());
        let to = Vec2::new((self.acc / 9.81 * 0.55).clamp(-0.16, 0.2) + 0.075 * ss(2.8, 7.5, self.speed) * sideways, -(self.speed * self.turn_v / 9.81).tanh() * lerp(0.022, 0.066, ss(1.2, 7.0, self.speed)));
        self.lean.x += (to.x - self.lean.x) * (dt * 7.0).min(1.0);
        self.lean.y += (to.y - self.lean.y) * (dt * 5.0).min(1.0);
        let mut l = Vec2::new((diff * 0.5 + self.turn_v * 0.05).clamp(-0.85, 0.85), 0.0);
        if let Some(at) = want.look_at && self.speed < 3.5 {
            let d = (at - self.place).as_vec3();
            let a = turn_of(d.x.atan2(d.z) - self.heading);
            if a.abs() < 1.9 { l = Vec2::new(a.clamp(-1.1, 1.1), (d.y - 1.6).atan2(d.x.hypot(d.z)).clamp(-0.5, 0.4)); }
        }
        self.look.x += (l.x - self.look.x) * (dt * 7.0).min(1.0);
        self.look.y += (l.y - self.look.y) * (dt * 5.0).min(1.0);
        self.acting(dt);
        // who looks another way than they go takes plain strides; everything else is searched
        let to = if self.leap.is_some() { Source::Leap } else if aim.is_some() && (self.speed > 0.05 || target > 0.0) { Source::Stride }
            else if target > 0.0 || self.speed > 0.05 || diff.abs() > 0.9 && self.hold.is_none() || self.source == Source::Match && self.settle < 0.12 { Source::Match } else { Source::Stand };
        self.source(to, dt, motor, go, goal, quick);
        self.leans += (if self.source == Source::Match { 0.45 } else { 1.0 } - self.leans) * (dt * 8.0).min(1.0); // recordings lean by themselves already
        let lean = self.lean * self.leans;
        self.root = (self.place + DVec3::new(self.off.x as f64, 0.0, self.off.y as f64), ry(self.heading + self.off_yaw) * Quat::from_euler(EulerRot::XYZ, lean.x, 0.0, lean.y));
        self.overlay();
        self.feet(dt, city);
        if let Some(t) = &mut self.tablet { t.layer(dt, self.speed, &self.rig, &mut self.pose, &mut self.shape); }
        if let Some(c) = &mut self.care { c.layer(dt, self.speed, &self.rig, &mut self.pose, &mut self.shape); }
    }

    /// Steps, falls and jumps
    fn vertical(&mut self, dt: f32, want: &Want, city: &dyn City) {
        let g = city.height_at(self.place.x, self.place.z, self.place.y);
        if want.jump && self.grounded && self.leap.is_none() && self.mode == Mode::Walk && self.alive && !self.pinned { self.leap = Some(self.choose_leap(if self.speed > 1.8 { LeapKind::Run } else { LeapKind::Stand })); }
        if let Some((l, f)) = &mut self.leap && self.grounded {
            *f += dt * 30.0 * if l.kind == LeapKind::Stand && *f < l.up { 1.35 } else { 1.0 };
            if *f >= l.up && *f < l.down { (*f, self.up_speed, self.grounded) = (l.up, if l.kind == LeapKind::Run { LEAP - 0.3 } else { LEAP }, false); self.events.push(Event::Jump); }
        }
        if self.grounded {
            if g < self.place.y - 0.45 { (self.grounded, self.up_speed) = (false, 0.0); let l = self.choose_leap(LeapKind::Drop); self.leap = Some((l.0, lerp(l.0.up, l.0.down, 0.4))); } else { self.place.y += (g - self.place.y) * (dt as f64 * 18.0).min(1.0); }
        } else {
            self.up_speed -= 9.81 * dt;
            self.place.y += (self.up_speed * dt) as f64;
            // the flight of the recording is as long as the real one: by the speed left, and close to the ground by the height
            if let Some((l, f)) = &mut self.leap {
                let left = (self.up_speed + (self.up_speed.powi(2) + 19.62 * (self.place.y - g).max(0.0) as f32).sqrt()) / 9.81;
                let to = l.down - 0.01;
                if left > dt { *f += ((to - *f) * dt / left).min(dt * 45.0); } else { *f = to; }
            }
            if self.place.y <= g && self.up_speed < 0.0 {
                let v = -self.up_speed;
                (self.place.y, self.grounded, self.up_speed) = (g, true, 0.0);
                if let Some((l, f)) = &mut self.leap { *f = l.down; }
                self.events.push(Event::Foot(3.0 + v * 0.6));
                self.drop_v += ((v - 3.0) * 0.62).clamp(0.0, 3.0); // the recorded landing bends the knees for a jump, more height bends them more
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
        (self.grounded, self.leap) = (true, None);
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
        let rises = self.alive && !self.waits && (f.still > wait || f.time > 7.0 && f.energy < 1.5) && mid.y - g < 0.6;
        self.fall = Some(f);
        if rises { self.begin_rise(mid, city); }
    }

    /// Getting up: the recording that starts the way the body lies
    /// The recorded way of getting up, and the moment in it, in which a body is most like this one lies. Whoever is on hands and knees already goes on from there
    fn find_rise(&self) -> (ClipId, bool, f32) {
        const LYING: [usize; 10] = [NECK, HEAD, FOREARM, FOREARM + 23, HAND, HAND + 23, CALF, CALF + 23, FOOT, FOOT + 23];
        let o = self.shape.p[HIPS];
        let at = LYING.map(|b| self.shape.p[b] - o.with_y(0.0));
        let way = at[0].x.atan2(at[0].z);
        let (mut best, mut low) = ((self.lib.ups[0], false, 0.0), f32::MAX);
        let (mut p, mut s) = (Pose::default(), Shape::default());
        for clip in self.lib.ups {
            let steps = (self.lib.motion.clips[clip].length * 0.45 / 0.12) as usize;
            for mirror in [false, true] { for i in 0..=steps {
                let t = i as f32 * 0.12;
                self.lib.motion.sample(clip, t, self.rig.scale, &mut p, false, mirror);
                self.rig.work_out(&p, &mut s);
                let h = s.p[HIPS];
                let n = s.p[NECK] - h;
                let q = ry(way - n.x.atan2(n.z));
                let mut d = 3.0 * (h.y - o.y).powi(2) + t * 0.06;
                for (b, a) in LYING.iter().zip(&at) { let e = q * (s.p[*b] - h.with_y(0.0)) - *a; d += e.x * e.x + e.y * e.y * 1.5 + e.z * e.z; }
                if d < low { (low, best) = (d, (clip, mirror, t)); }
            } }
        }
        best
    }

    fn begin_rise(&mut self, o: DVec3, city: &dyn City) {
        let f = self.fall.take().unwrap();
        let d = (f.neck() - o).as_vec3();
        let (clip, mirror, t) = self.find_rise();
        let (mut p, mut s) = (Pose::default(), Shape::default());
        self.lib.motion.sample(clip, t, self.rig.scale, &mut p, false, mirror);
        self.rig.work_out(&p, &mut s);
        let n = s.p[NECK] - p.hips;
        let yaw = turn_of(d.x.atan2(d.z) - n.x.atan2(n.z));
        let mut at = o - (ry(yaw) * p.hips.with_y(0.0)).as_dvec3();
        if let Some(w) = city.collide(at.x, at.z, 0.27, o.y + 0.9) { (at.x, at.z) = (w.x, w.z); }
        if city.crosses([o.x, o.z], [at.x, at.z], o.y + 0.9) { (at.x, at.z) = (o.x, o.z); if let Some(w) = city.collide(at.x, at.z, 0.27, o.y + 0.9) { (at.x, at.z) = (w.x, w.z); } }
        at.y = city.height_at(at.x, at.z, o.y);
        (self.heading, self.place) = (yaw, at);
        self.root = (at, ry(yaw));
        f.pose(&self.rig, at, yaw, &mut self.pose, &mut self.shape);
        self.snap = self.pose.clone();
        self.up = Some(GetUp { clip, mirror, t, fresh: true, rate: 1.2 / (1.0 + (1.0 - self.health / 100.0) * 0.6) });
        self.set(Mode::Rise);
    }

    fn rise(&mut self, dt: f32, city: &dyn City, cars: &[Vehicle]) {
        let Some(u) = &mut self.up else { self.set(Mode::Walk); return };
        let fresh = std::mem::take(&mut u.fresh);
        u.t += dt * u.rate * ss(0.05, 0.6, self.t);
        let (clip, t, mirror) = (u.clip, u.t, u.mirror);
        let length = self.lib.motion.clips[clip].length;
        self.lib.motion.sample(clip, t, self.rig.scale, &mut self.pose, false, mirror);
        // the way they lay melts away; a blend could swing an arm the other way round in between
        if fresh { self.rising.cut(&self.snap, &self.snap, 0.0, &self.pose, &self.pose, 0.0, 0.2); }
        self.rising.apply(dt, &mut self.pose);
        self.rig.work_out(&self.pose, &mut self.shape);
        self.keep_above();
        if t >= length - 0.05 {
            (self.idling, self.idle_t, self.drop, self.drop_v) = (self.idle, 0.0, 0.0, 0.0);
            self.fresh = 0.17;
            self.shown = [self.pose.clone(), self.pose.clone()];
            (self.plant, self.dir, self.leg_yaw, self.up) = ([PLANT; 2], self.heading, 0.0, None);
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
            if f.y < 0.07 { // the knee stays on the side where it is
                let p = &self.shape.p;
                let bent = p[of(CALF, s)] - (p[of(THIGH, s)] + f) * 0.5;
                let pole = if bent.length() > 0.015 { bent * 8.0 } else { self.knee(s) };
                self.foot(s, f.with_y(0.07), 1.0, Some(pole));
            }
            let h = self.shape.p[of(HAND, s)];
            if h.y < 0.05 { // and so does the elbow
                let p = &self.shape.p;
                let bent = p[of(FOREARM, s)] - (p[of(UPPER_ARM, s)] + h) * 0.5;
                self.hand(s, h.with_y(0.05), 1.0, (bent.length() > 0.015).then_some(bent * 8.0));
            }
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
        // a gesture is played from its beginning, and only once the person stands; the others are recordings that go round
        let (stands, clips) = (self.source == Source::Stand, &self.lib.motion.clips);
        if let Some(a) = self.act && self.act_now != Some(a) && (self.act_w < 0.02 || stands) {
            if self.act_w >= 0.02 { self.fresh = 0.16; } // from one gesture straight to the next
            self.act_now = Some(a);
            self.act_t = if clips[a].tags.is_empty() { self.dice.roll() * clips[a].length } else { 0.0 };
        }
        self.act_t += dt;
        if let Some(a) = self.act_now && !clips[a].tags.is_empty() {
            if !stands { self.act_t = 0.0; } else if self.act_t > clips[a].length - 0.04 { self.act_t = 0.0; self.fresh = 0.2; }
        }
        let on = self.act.is_some() && self.act == self.act_now;
        self.act_w = (self.act_w + if on { dt } else { -dt } * 2.2).clamp(0.0, 1.0);
    }

    /// Seconds until the gesture is over
    pub fn act_left(&self) -> f32 { self.act.map_or(0.0, |a| { let l = self.lib.motion.clips[a].length; if self.act_now == Some(a) { l - self.act_t.rem_euclid(l) } else { l } }) }

    /// The pose of this moment, before breath and looks. From one source to another it glides
    fn source(&mut self, to: Source, dt: f32, motor: Motor, go: Vec2, goal: f32, quick: f32) {
        let half = std::mem::take(&mut self.fresh); // just stood up or got out of a car
        let new = to != self.source || half > 0.0;
        if new {
            if to == Source::Match { self.walker = default(); self.settle = 0.0; }
            if to == Source::Stride { self.find_phase(); }
            if to == Source::Stand { (self.idling, self.idle_t) = (self.idle, self.idle_t % 2.0); }
        }
        self.source = to;
        if to == Source::Match { self.matched(dt, motor, go, goal, quick, new); } else {
            let k = (-dt * 6.0).exp();
            (self.off, self.off_yaw) = (self.off * k, self.off_yaw * k);
            match to { Source::Leap => self.leaping(new), Source::Stand => self.standing(dt), _ => self.striding(dt) }
            if new { let p = self.pose.clone(); self.glide.cut(&self.shown[0], &self.shown[1], self.shown_dt, &p, &p, 0.0, if half > 0.0 { half } else { 0.11 }); }
        }
        if self.shown[0].hips == Vec3::ZERO && half == 0.0 { self.glide.stop(); } // the first pose of all comes from nowhere
        self.glide.apply(dt, &mut self.pose);
        self.shown.swap(0, 1);
        self.shown[0] = self.pose.clone();
        self.shown_dt = dt;
        if self.act_w > 0.001 && to != Source::Stand && let Some(c) = self.act_now && self.lib.phones.contains(&c) { // a telephone stays at the ear while walking
            let mut p = Pose::default();
            self.lib.motion.sample(c, self.act_t, self.rig.scale, &mut p, true, false);
            let w = self.act_w * ss(0.2, 0.9, self.speed);
            for k in (CLAVICLE + 23..=HAND + 23).chain(37..N) { self.pose.turn[k] = self.pose.turn[k].slerp(p.turn[k], w); }
            for k in [NECK, HEAD] { self.pose.turn[k] = self.pose.turn[k].slerp(p.turn[k], w * 0.7); }
        }
    }

    /// What is played, for looking into the movement
    #[cfg(test)]
    pub fn what(&self) -> String {
        if self.source != Source::Match { return format!("/{:?}", self.source); }
        let t = self.lib.book.at(self.woman as usize, &self.walker.spot);
        format!("/{}{}*{:.2}*{:.2}@{:.0}/{:.2}/off{:.2}", self.lib.motion.name(t.clip), if t.mirror { "'" } else { "" }, t.rate, t.stretch, self.walker.spot.f, self.walker.cost, self.off.length())
    }

    /// The stride whose feet stand most like now
    fn find_phase(&mut self) {
        let (lib, scale) = (self.lib.clone(), self.rig.scale);
        let (mut p, mut s) = (Pose::default(), Shape::default());
        let mut low = f32::MAX;
        for i in 0..20 {
            let u = i as f32 / 20.0;
            lib.ways.gait(&lib.motion, &self.gaits, self.speed.max(0.8), u, scale, &mut p);
            self.rig.work_out(&p, &mut s);
            let d = [FOOT, FOOT + 23].iter().map(|f| { let d = s.p[*f] - self.shape.p[*f]; d.z * d.z + d.y * d.y * 2.0 }).sum::<f32>();
            if d < low { low = d; self.stride = u; }
        }
    }

    /// The best recorded moment for where the person is and wants to go
    fn matched(&mut self, dt: f32, motor: Motor, go: Vec2, goal: f32, quick: f32, new: bool) {
        let lib = self.lib.clone();
        let (book, scale, sex) = (&lib.book, self.rig.scale, self.woman as usize);
        let turned = |v: Vec2, a: f32| { let (s, c) = a.sin_cos(); Vec2::new(v.x * c + v.y * s, v.y * c - v.x * s) };
        self.walker.wait -= dt;
        let sudden = (go - self.was_go).length() > 0.5 && self.paces.0[1] > 4.0; // the street follows a moment later, not all in the same picture
        let end = !new && { let t = book.at(sex, &self.walker.spot); self.walker.spot.f + 2.0 >= book.frames(t) };
        if new || sudden || end || self.walker.wait <= 0.0 {
            self.was_go = go;
            self.walker.wait = if self.near { 0.1 } else { 0.25 } * if self.paces.0[1] > 4.0 { 1.0 } else { self.dice.between(0.8, 1.4) };
            let mut q: Moment = [0.0; WIDE];
            if !new { q = book.moment(sex, &self.walker.spot); } else if self.shown_dt > 0.0 { // so far something else was played: measured on the body
                let (mut a, mut b) = (Shape::default(), Shape::default());
                self.rig.work_out(&self.shown[0], &mut a);
                self.rig.work_out(&self.shown[1], &mut b);
                let go = turned(motor.v, -self.heading - self.off_yaw);
                for (j, k) in [FOOT, FOOT + 23, HIPS].into_iter().enumerate() {
                    let v = (a.p[k] - b.p[k]) / self.shown_dt + Vec3::new(go.x, 0.0, go.y);
                    q[6 + j * 3..9 + j * 3].copy_from_slice(&(v / scale).to_array());
                }
            }
            for (k, f) in [FOOT, FOOT + 23].iter().enumerate() { q[k * 3..k * 3 + 3].copy_from_slice(&(self.shape.p[*f] / scale).to_array()); }
            // the way ahead, as seen from the body
            let body = self.heading + self.off_yaw;
            let (mut f, mut at) = (motor, -self.off * 0.7);
            let mut k = 0;
            for i in 1..=AHEAD[2] / 2 {
                f.step(go, goal, quick, false, 2.0 / 30.0);
                at += f.v * (2.0 / 30.0);
                if i * 2 == AHEAD[k] {
                    q[15 + k * 2..17 + k * 2].copy_from_slice(&(turned(at, -body) / scale).to_array());
                    let y = turn_of(f.yaw - body);
                    q[21 + k * 2..23 + k * 2].copy_from_slice(&[y.sin(), y.cos()]);
                    k += 1;
                }
            }
            let now = self.walker.spot;
            let (to, cost) = book.find(sex, &q, self.style, (!new && !end).then_some(now), !new && go != Vec2::ZERO && (go - motor.v).length() < 0.25 && self.goal_turn.abs() < 0.12 && self.off_yaw.abs() < 0.25);
            self.walker.cost = cost;
            if new || to.take != now.take || (to.f - now.f).abs() > 4.0 {
                let (mut a, mut b) = (Pose::default(), Pose::default());
                let t = book.at(sex, &to);
                // with the strides and at the pace in which it is going to be played
                let (k, l) = (self.hurry(t, to.f), self.hurry(t, to.f + 0.5));
                self.stretched(t, to.f, k / k.sqrt(), &mut a);
                self.stretched(t, to.f + 0.5, l / l.sqrt(), &mut b);
                self.glide.cut(&self.shown[0], &self.shown[1], self.shown_dt, &a, &b, 0.5 / 30.0 / t.rate / k.sqrt(), if self.speed > 3.0 { 0.075 } else { 0.1 });
                self.walker.spot = to;
                self.walker.found += 1;
            }
        }
        let t = *book.at(sex, &self.walker.spot);
        let (v, w) = book.drift(&t, self.walker.spot.f);
        let (v, s) = (v * scale, self.speed);
        let ratio = self.hurry(&t, self.walker.spot.f);
        let rate = ratio.sqrt();
        let f = (self.walker.spot.f + dt * 30.0 * t.rate * rate).min(book.frames(&t));
        self.walker.spot.f = f;
        // the body goes as recorded; the difference to what is wanted melts away under the steps
        let body = self.heading + self.off_yaw;
        let mut off = self.off + turned(v * ratio, body + w * rate * dt * 0.5) * dt - motor.v * dt;
        off -= (off * (1.0 - (-dt * 5.0).exp())).clamp_length_max((0.35 * s + 0.12) * dt);
        self.off = off.clamp_length_max(lerp(0.16, 0.3, ss(1.0, 6.0, s)));
        let yaw = turn_of(self.off_yaw + (w * rate - motor.spin) * dt);
        self.off_yaw = (yaw * (-dt * 4.5).exp()).clamp(-1.0, 1.0);
        let mut p = std::mem::take(&mut self.pose);
        self.stretched(&t, f, ratio / rate, &mut p);
        self.pose = p;
        for k in 0..2 { // steps are heard when a foot comes to carry
            let on = book.down(&t, f, k);
            self.down_t[k] += dt;
            if on && !self.down[k] && self.down_t[k] > 0.16 && s > 0.2 && self.grounded { self.events.push(Event::Foot(s)); self.down_t[k] = 0.0; }
            self.down[k] = on;
        }
        let calm = go == Vec2::ZERO && s < 0.06 && self.goal_turn.abs() < 0.25;
        self.settle = if calm && (v.length() < 0.15 && w.abs() < 0.4 || self.settle > 0.0) { self.settle + dt } else { 0.0 };
    }

    /// How much faster than recorded a moment is played: half of it in the number of the steps, half in their length
    fn hurry(&self, t: &Take, f: f32) -> f32 {
        let v = self.lib.book.drift(t, f).0.length() * self.rig.scale;
        if v > 0.5 && self.speed > 0.5 { (self.speed / v).clamp(0.72, 1.4) } else { 1.0 }
    }
    /// A recorded moment with its strides made longer or shorter
    fn stretched(&self, t: &Take, f: f32, k: f32, p: &mut Pose) {
        let (book, k) = (&self.lib.book, k * t.stretch);
        book.pose(&self.lib.motion, t, f, self.rig.scale, p);
        if (k - 1.0).abs() < 0.02 { return; }
        let way = book.drift(t, f).0.normalize_or_zero();
        let way = Vec3::new(way.x, 0.0, way.y);
        let mut s = Shape::default();
        self.rig.work_out(p, &mut s);
        for b in [FOOT, FOOT + 23] {
            let to = s.p[b] + way * ((s.p[b] - p.hips).dot(way) * (k - 1.0));
            let pole = s.p[b - 1] - (s.p[b - 2] + s.p[b]) * 0.5 + s.d[HIPS] * Vec3::Z * 0.12;
            self.rig.reach([b - 2, b - 1, b], to, pole, 1.0, p, &mut s);
        }
    }

    /// Standing: a calm breathing loop, broken up now and then
    fn standing(&mut self, dt: f32) {
        let (lib, scale) = (self.lib.clone(), self.rig.scale);
        let m = &lib.motion;
        self.idle_t += dt;
        let length = m.clips[self.idling].length;
        if self.idle_t > length {
            self.idle_t -= length;
            self.idle_next -= length;
            if self.idling != self.idle { self.idling = self.idle; }
            else if self.idle_next < 0.0 && !self.woman { self.idle_next = self.dice.between(8.0, 22.0); self.idling = lib.breaks[self.dice.below(lib.breaks.len())]; }
        }
        let length = m.clips[self.idling].length;
        m.sample(self.idling, self.idle_t, scale, &mut self.pose, true, false);
        let mut tmp = Pose::default();
        let e = self.idle_t.min(length - self.idle_t);
        if e < 0.5 { m.sample(self.idle, 0.0, scale, &mut tmp, true, false); self.pose.blend(&tmp, 1.0 - ss(0.0, 0.5, e)); }
        if self.act_w > 0.001 && let Some(a) = self.act_now { m.sample(a, self.act_t, scale, &mut tmp, true, false); self.pose.blend(&tmp, ss(0.0, 1.0, self.act_w)); }
        self.down = [true; 2];
    }

    /// Plain strides at the speed of now
    fn striding(&mut self, dt: f32) {
        let (lib, scale, s) = (self.lib.clone(), self.rig.scale, self.speed);
        self.standing(dt);
        let mv = ss(0.02, 0.75, s);
        if mv <= 0.0 { return; }
        let mut out = Pose::default();
        let old = self.stride;
        let armed = lib.ways.armed(&self.gaits);
        let (blend, len) = lib.ways.gait(&lib.motion, if self.aims { &armed[..] } else { &self.gaits[..] }, s, old, scale, &mut out);
        self.stride += if self.back { -1.0 } else { 1.0 } * dt * s / len.max(0.5);
        if self.leg_yaw.abs() > 0.02 { self.sidestep(&mut out); }
        self.pose.blend(&out, mv);
        for k in 0..2 { self.down[k] = lib.ways.carries(blend, k, old.rem_euclid(1.0)); }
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

    /// The recorded jump that begins most like the person stands now, and the picture to begin with: the crouch or the last step before it
    fn choose_leap(&self, kind: LeapKind) -> (Leap, f32) {
        let book = &self.lib.book;
        let (mut p, mut s) = (Pose::default(), Shape::default());
        let mut best = None;
        let mut low = f32::MAX;
        for l in book.leaps.iter().filter(|l| l.kind == kind) {
            let (from, to) = match kind { LeapKind::Run => (l.up - 7.0, l.up - 3.0), LeapKind::Stand => (l.up - 11.0, l.up - 9.0), LeapKind::Drop => (l.up, l.up + 1.0) };
            let mut f = from.max(0.0);
            while f <= to {
                book.pose(&self.lib.motion, &l.take, f, self.rig.scale, &mut p);
                self.rig.work_out(&p, &mut s);
                let d = [FOOT, FOOT + 23].iter().map(|k| { let d = s.p[*k] - self.shape.p[*k]; d.with_y(d.y * 1.5).length_squared() }).sum::<f32>() + (l.up - f) * 0.004;
                if d < low { low = d; best = Some((*l, f)); }
                f += 1.0;
            }
        }
        best.expect("a recorded jump")
    }

    fn leaping(&mut self, _new: bool) {
        let Some((l, f)) = self.leap else { return };
        let lib = self.lib.clone();
        let (book, s) = (&lib.book, self.speed);
        let v = book.drift(&l.take, f).0.length() * self.rig.scale;
        let k = if v > 0.5 && s > 0.5 { (s / v).clamp(0.7, 1.7) } else { 1.0 };
        let mut p = std::mem::take(&mut self.pose);
        self.stretched(&l.take, f, k, &mut p);
        if f > l.up && f < l.down { let (t, all) = ((f - l.up) / 30.0, (l.down - l.up) / 30.0); p.hips.y -= 4.905 * t * (all - t) * self.rig.scale; } // the height is the game's
        self.pose = p;
        for k in 0..2 { self.down[k] = self.grounded && book.down(&l.take, f, k); }
        // the landing is over when the feet carry again: who wants to go on goes on at once
        let after = f - l.down;
        let done = if s > 0.5 || self.goal_turn.abs() > 0.5 { after > 5.0 } else { after > 16.0 };
        if self.grounded && done || f + 1.0 >= book.frames(&l.take) { self.leap = None; }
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
        let mut to = [0, 1].map(|s| self.shape.p[of(FOOT, s)]);
        let mut rot = [0.0f32; 2];
        let yaw = self.heading + self.off_yaw;
        let at0 = self.root.0;
        let (sn, cs) = yaw.sin_cos();
        let on = dt > 0.0 && self.grounded && self.near;
        let still = self.source == Source::Stand;
        let mut moved = false;
        for s in 0..2 {
            let ball = self.shape.p[of(TOE, s)];
            let at = DVec2::new(at0.x + (ball.x * cs + ball.z * sn) as f64, at0.z + (ball.z * cs - ball.x * sn) as f64);
            // a foot that still swings, because one recording goes over into another, does not stop in the air
            let pace = if dt > 0.0 { at.distance(self.balls[s]) as f32 / dt } else { 0.0 };
            self.balls[s] = at;
            let weight = on && (still || self.down[s] && (self.plant[s].on || pace < 2.0 + self.speed * 0.15));
            let q = self.plant[1 - s];
            let p = &mut self.plant[s];
            if dt <= 0.0 || !self.near || p.on && p.at.distance(at) > 0.9 { *p = PLANT; continue; } // put down somewhere else: starts afresh
            if !on { (p.on, p.step) = (false, -1.0); } // off the ground: comes back to the recording little by little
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
                    if !p.on { p.on = true; p.at = at + p.off.as_dvec2(); p.yaw = yaw + p.turn; }
                    p.off = (p.at - at).as_vec2();
                    p.turn = turn_of(p.yaw - yaw);
                    let d = p.off.length();
                    if still {
                        let far = d > 0.13 || p.turn.abs() > 0.5;
                        if q.step < 0.0 && (far || d > 0.045 && self.calm > 0.35) && q.off.length() + q.turn.abs() * 0.25 <= d + p.turn.abs() * 0.25 + 0.01 {
                            let big = (d / 0.3 + p.turn.abs() / 1.6).min(1.0);
                            (p.step, p.from, p.from_turn, p.last, p.lift) = (0.0, p.off, p.turn, lerp(0.34, 0.24, big), lerp(0.035, 0.085, big));
                        }
                        if d > 0.34 { p.at = at + (p.off * 0.34 / d).as_dvec2(); }
                        if p.turn.abs() > 1.05 { p.yaw = yaw + p.turn.signum() * 1.05; }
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
        let mut axis = [None; 2];
        // a street that climbs: both feet follow its slope at once, only kerbs and steps are smoothed
        let up = if self.grounded { let a = |m: f64| city.height_at(at0.x + sn as f64 * m, at0.z + cs as f64 * m, self.place.y); ((a(0.4) - a(-0.4)) / 0.8) as f32 } else { 0.0 };
        self.slope += (up.clamp(-0.5, 0.5) - self.slope) * (dt * 10.0).min(1.0);
        for s in 0..2 {
            let (mut h, mut tilt) = (0.0, 0.0);
            let plane = self.slope * to[s].z;
            if w > 0.0 {
                let p = at0 + (ry(yaw) * to[s]).as_dvec3();
                let g = city.height_at(p.x, p.z, self.place.y);
                h = ((g - self.place.y) as f32 - plane).clamp(-0.32, 0.32) * w;
                // the sole lies on the slope
                let t = (self.shape.p[of(TOE, s)] - self.shape.p[of(FOOT, s)]).with_y(0.0);
                let (l, n) = (t.length(), ry(yaw) * t);
                let e = (city.height_at(p.x + n.x as f64, p.z + n.z as f64, self.place.y) - g) as f32;
                if e.abs() < 0.6 * l { tilt = e.atan2(l) * w * (1.0 - ss(0.17, 0.3, to[s].y)); }
                axis[s] = Vec3::new(-t.z, 0.0, t.x).try_normalize();
            }
            self.tilt[s] += (tilt - self.tilt[s]) * (dt * 14.0).min(1.0);
            if self.tilt[s].abs() < 0.01 { axis[s] = None; } else if axis[s].is_some() { moved = true; }
            self.foot_h[s] += (h - self.foot_h[s]) * (dt * 16.0).min(1.0);
            if plane.abs() > 0.002 { moved = true; }
            to[s].y += self.foot_h[s] + plane;
            low = low.min(self.foot_h[s] + plane);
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
            if let Some(a) = axis[s] {
                let sole = Quat::from_axis_angle(a, self.tilt[s]) * self.shape.d[of(FOOT, s)];
                self.rig.set(of(FOOT, s), sole, &mut self.pose, &mut self.shape);
                self.rig.work_out(&self.pose, &mut self.shape);
            }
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
        self.by = u8::MAX;
        self.set(Mode::Exit);
        true
    }
    /// A blow to the car that this person sits in: at 50 km/h it hurts a little, near 140 it kills
    pub fn crash(&mut self, dv: f32) {
        if self.mode != Mode::Seat { return; }
        self.flinch_v.x += (dv * 1.1).clamp(0.0, 9.0);
        self.hurt((dv - 5.0).max(0.0).powi(2) * 0.08, Vec3::NEG_Z);
    }

    /// The door to use for a seat: its own one, or the next that no wall stands before
    fn door_free(&self, r: &Ride, n: u8, city: &dyn City) -> Option<u8> {
        let y = r.vehicle.place.y + 0.9;
        let free = |m: &u8| {
            let (d, c) = (r.vehicle.outside(r.cabin.door(*m)), r.vehicle.outside(Vec3::Z * r.cabin.door_z(*m)));
            !city.crosses([c.x, c.z], [d.x, d.z], y) && city.collide(d.x, d.z, 0.27, y).is_none_or(|h| (h.x - d.x).hypot(h.z - d.z) < 0.12)
        };
        let seats = r.cabin.seats.len().min(4) as u8;
        [n, n ^ 1, n ^ 2, n ^ 3].into_iter().filter(|m| *m < seats.max(n + 1)).find(free)
    }

    /// At the door already
    pub fn board(&mut self, seat: Seat, r: &Ride) { (self.seat, self.by) = (Some(seat), seat.n); self.begin_enter(r); }
    /// Gets out whatever the car does: another player's game has decided it
    pub fn climb_out(&mut self) { self.by = u8::MAX; self.set(Mode::Exit); }

    /// At the door already, with somebody at the wheel
    pub fn board_full(&mut self, seat: Seat, r: &Ride) { (self.seat, self.by) = (Some(seat), seat.n); self.begin_pull(r); }
    fn begin_pull(&mut self, r: &Ride) { self.begin_enter(r); self.tug = Some(Tug { held: true, ..default() }); self.set(Mode::Pull); }
    /// Has hold of the driver, who has to come out now
    pub fn tears(&self) -> bool { self.mode == Mode::Pull && self.t > GRAB && self.grip.is_some() && self.tug.as_ref().is_some_and(|t| t.at.is_none() && t.hold >= 1.0) }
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
        self.saddle = default();
        let q = ry(-r.vehicle.heading) * self.root.1;
        self.snap = self.pose.clone();
        self.snap.hips = q * self.snap.hips + r.vehicle.inside(self.root.0);
        self.snap.turn[HIPS] = q * self.snap.turn[HIPS];
        // how it was a moment before, to go on with that speed
        let h = 1.0 / 60.0;
        let mut was = self.snap.clone();
        if self.shown_dt > 0.0 { for b in 0..N { was.turn[b] = Quat::from_scaled_axis(super::matching::between(self.shown[1].turn[b], self.shown[0].turn[b]) * (h / self.shown_dt)) * was.turn[b]; } }
        was.hips -= ry(-r.vehicle.heading) * (self.velocity - r.vehicle.speed) * h;
        self.cutting = Some(Box::new((self.snap.clone(), was, h, 0.09)));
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
        if let Some(k) = r.cabin.bike { return self.astride(dt, want, city, r, k); }
        match self.mode {
            Mode::Pull => { self.by = n; self.pull(dt, want, city, r, n) },
            Mode::Pulled => self.dragged(r, n),
            Mode::Enter => {
                let m = if self.by < 4 { self.by } else { n };
                if self.t > IN && m != n { // in by the other side: over to the own seat
                    self.doors(0.0);
                    let w = (self.t - IN) / OVER;
                    self.over(r, m, n, w);
                    if w >= 1.0 { self.by = n; self.events.push(Event::Seated); self.set(Mode::Seat); }
                    return;
                }
                let (n, over) = (m, m != n);
                let t = self.t / IN;
                let u = ((t - 0.26) / 0.56).clamp(0.0, 1.0);
                self.doors(if t < 0.86 { doors::open((t - 0.1) / 0.18) } else { doors::shut((t - 0.86) / 0.12) });
                self.cabin(r, n, u, (ss(0.02, 0.1, t) * (1.0 - ss(0.3, 0.42, t)), 1.0 - ss(0.1, 0.28, t)), ss(0.78, 0.87, t));
                self.step_up(dt, if r.cabin.side(n) < 0.0 { 0 } else { 1 });
                if t >= 1.0 && !over { self.doors(0.0); self.events.push(Event::Seated); self.set(Mode::Seat); self.shut = true; }
            }
            Mode::Exit => {
                if self.by == u8::MAX {
                    match self.door_free(r, n, city) { Some(m) => { self.by = m; if m != n { self.t = -OVER; } } None => { self.by = n; self.cabin(r, n, 1.0, (0.0, 0.0), 0.0); return self.set(Mode::Seat); } }
                }
                if self.t < 0.0 { let w = 1.0 + self.t / OVER; return self.over(r, n, self.by, w); }
                let n = self.by;
                let t = self.t / OUT;
                let u = 1.0 - ((t - 0.16) / 0.6).clamp(0.0, 1.0);
                self.doors(if t < 0.8 { doors::open((t - 0.05) / 0.15) } else { doors::shut((t - 0.82) / 0.15) });
                self.cabin(r, n, u, (ss(0.76, 0.84, t) * (1.0 - ss(0.96, 1.0, t)), 1.0 - ss(0.84, 0.97, t)), ss(0.0, 0.11, t) * (1.0 - ss(0.2, 0.32, t)));
                if t >= 1.0 || t > 0.8 && want.go.length() > 0.3 { self.step_out(r, n, city); }
            }
            _ => { // the hand comes from the door to the wheel
                let k = if self.shut { 1.0 - ss(0.0, 0.3, self.t) } else { 0.0 };
                if k <= 0.0 { self.shut = false; }
                self.cabin(r, n, 1.0, (0.0, 0.0), k);
            }
        }
    }

    /// From one seat to another; `w` 0 to 1
    fn over(&mut self, r: &Ride, from: u8, to: u8, w: f32) {
        self.cabin(r, to, 1.0, (0.0, 0.0), 0.0);
        let end = self.pose.clone();
        self.cabin(r, from, 1.0, (0.0, 0.0), 0.0);
        let (w, k) = (ss(0.0, 1.0, w), (PI * w.clamp(0.0, 1.0)).sin());
        self.pose.blend(&end, w);
        self.pose.hips.y += 0.09 * k; // over the lever between the seats
        for b in [SPINE, SPINE1] { self.pose.add(b, rx(0.16 * k)); }
        self.rig.work_out(&self.pose, &mut self.shape);
    }

    /// The last two steps to the door: each foot is lifted and put down where it is needed, `first` before the other, for it is the first to go in
    fn step_up(&mut self, dt: f32, first: usize) {
        if let Some(c) = &self.cutting {
            let mut was = Shape::default();
            self.rig.work_out(&c.0, &mut was);
            self.feet = [0, 1].map(|s| was.p[of(FOOT, s)]);
        }
        let to = [0, 1].map(|s| self.shape.p[of(FOOT, s)]);
        self.glided(dt);
        if self.join > 0.5 && !self.glide.runs() { return; }
        for s in 0..2 {
            let (a, b) = (self.feet[s], to[s]);
            let k = ((self.join - if s == first { 0.0 } else { 0.14 }) / 0.2).clamp(0.0, 1.0);
            let e = ss(0.0, 1.0, k);
            let l = (b - a).with_y(0.0).length();
            self.foot(s, Vec3::new(lerp(a.x, b.x, e), lerp(a.y, b.y, k) + (PI * k).sin() * (l * 0.3).min(0.09), lerp(a.z, b.z, e)), 1.0, None);
        }
        self.rig.work_out(&self.pose, &mut self.shape);
    }

    /// The pose of a new mode, reached from the old one without a jump
    fn glided(&mut self, dt: f32) {
        if let Some(c) = self.cutting.take() { let p = self.pose.clone(); self.glide.cut(&c.0, &c.1, c.2, &p, &p, 0.0, c.3); }
        self.glide.apply(dt, &mut self.pose);
        self.rig.work_out(&self.pose, &mut self.shape);
    }

    /// Opens the door, takes the driver by arm and chest with both hands, leans back and throws him past
    fn pull(&mut self, dt: f32, want: &Want, city: &dyn City, r: &Ride, n: u8) {
        let Some(mut q) = self.tug.take() else { return self.set(Mode::Enter) };
        let (t, k) = (self.t, self.rig.scale);
        let push = want.go.length() > 0.5;
        if !push { q.held = false; }
        if q.at.is_none() {
            if push && !q.held || r.vehicle.speed.length() > 2.0 { return self.step_out(r, n, city); } // thought better of it, or the car drives off
            if self.grip.is_none() && (!self.soon || t > 1.6) { self.cutting = Some(Box::new((self.pose.clone(), self.pose.clone(), 0.0, 0.1))); (self.t, self.join, self.mode) = (0.2 * IN, 0.0, Mode::Enter); return; } // nobody there after all
        }
        if self.grip.is_some() { q.last = self.grip; q.hold = (q.hold + dt / 0.25).min(1.0); } // a driver who turns up late is taken hold of first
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
        let hold = g * ss(0.0, 1.0, q.hold);
        if hold > 0.0 && let Some([arm, fore, chest]) = q.last {
            self.hand(1, arm.lerp(chest, 0.35) + Vec3::new(0.05, 0.07, 0.06), hold, Some(Vec3::new(0.4, -0.7, -0.5)));
            self.hand(0, arm.lerp(fore, 0.6) + Vec3::new(0.05, 0.02, 0.02), hold, Some(Vec3::new(0.5, -0.7, 0.3)));
            for (s, m) in [(0, -1.0), (1, 1.0)] { for b in INDEX..INDEX + 12 { self.pose.add(of(b, s), rz(m * 0.6 * hold)); } }
        }
        self.step_up(dt, 1);
        let w = if q.at.is_none() { ss(0.0, 0.1, t) * (1.0 - ss(0.26, 0.36, t)) } else { 0.0 };
        if w > 0.0 { self.hand(1, Vec3::new(lerp(r.cabin.size.x / 2.0 + 0.03, x0 - 0.15, ss(0.05, 0.26, t)), 0.88, z0 - 0.13), w, Some(Vec3::new(-0.2, -0.8, -0.6))); self.rig.work_out(&self.pose, &mut self.shape); }
        if e > CLEAR { self.cutting = Some(Box::new((self.pose.clone(), self.pose.clone(), 0.0, 0.1))); (self.t, self.join, self.mode) = (0.24 * IN, 0.0, Mode::Enter); return; }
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
        let mut p = r.vehicle.outside(d);
        let y = r.vehicle.place.y + 0.9;
        let walled = |p: DVec3| { let c = r.vehicle.place; city.crosses([c.x, c.z], [p.x, p.z], y) };
        if walled(p) { // the car has been pushed against a wall meanwhile
            let (m, l) = (r.cabin.mid, r.cabin.size.y / 2.0 + 0.5);
            if let Some(q) = [d * Vec3::new(-1.0, 1.0, 1.0), Vec3::Z * (m - l), Vec3::Z * (m + l)].map(|d| r.vehicle.outside(d)).into_iter().find(|q| !walled(*q)) { p = q; }
        }
        self.snap = self.pose.clone();
        self.snap.hips -= d;
        self.place = DVec3::new(p.x, city.height_at(p.x, p.z, p.y + 0.3), p.z);
        (self.heading, self.dir, self.seat) = (r.vehicle.heading, r.vehicle.heading, None);
        (self.fresh, self.shown) = (0.09, [self.snap.clone(), self.snap.clone()]);
        (self.idling, self.plant, self.velocity, self.speed, self.grounded) = (self.idle, [PLANT; 2], Vec3::ZERO, 0.0, true);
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
