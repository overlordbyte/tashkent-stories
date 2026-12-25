//! How a body holds a weapon: aiming, recoil, reloading, guard, punches and swings, laid over walking and breathing. The rules of `body.js` of the browser game.
//! Everything here is in the person's own space: metres, up +Y, ahead +Z, their left +X.

use super::kinds::{Grip, Weapon, arm};
use crate::people::motion::{Motion, N, Pose, bone::{side as of, *}, ss};
use crate::people::rig::{Rig, Shape};
use bevy::math::DVec3;
use bevy::prelude::*;
use std::f32::consts::PI;

const RING: usize = 23;
const PINKY: usize = 26;
const R: usize = 1; // the right side
const L: usize = 0;
fn v(x: f32, y: f32, z: f32) -> Vec3 { Vec3::new(x, y, z) }
fn rx(a: f32) -> Quat { Quat::from_rotation_x(a) }
fn ry(a: f32) -> Quat { Quat::from_rotation_y(a) }
fn rz(a: f32) -> Quat { Quat::from_rotation_z(a) }
fn eul(x: f32, y: f32, z: f32) -> Quat { Quat::from_euler(EulerRot::YXZ, y, x, z) }
/// z along the palm, y towards the index finger
fn frame(f: Vec3, a: Vec3) -> Quat { let z = f.normalize(); let y = (a - z * a.dot(z)).normalize(); Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z)) }
/// The turn whose +Z looks along `d`
fn look(d: Vec3) -> Quat { eul(-d.y.clamp(-1.0, 1.0).asin(), d.x.atan2(d.z), 0.0) }

/// A hand's own axes at rest, from its knuckles
#[derive(Clone)]
struct Palm { inv: Quat, palm: Vec3, curl: Vec3, len: f32, sign: f32, /// the thumb round a handle, and folded over the fingers of a fist
    wrap: [Quat; 3], fist: [Quat; 3] }
impl Palm {
    fn new(rig: &Rig, s: usize) -> Palm {
        let p = |b: usize| rig.rest[of(b, s)];
        let (f, a, m) = (p(MIDDLE) - p(HAND), p(INDEX) - p(PINKY), if s == R { 1.0 } else { -1.0 });
        let palm = a.cross(f).normalize() * m;
        let (curl, ahead) = (a.normalize(), f.normalize());
        let sign = if (Quat::from_axis_angle(curl, 0.3) * ahead).dot(palm) > 0.0 { 1.0 } else { -1.0 };
        let mix = |x: f32, y: f32, z: f32| (ahead * x + palm * y + curl * z).normalize();
        let at = [0, 1, 2].map(|i| p(THUMB + i));
        let (d0, d1) = ((at[1] - at[0]).normalize(), (at[2] - at[1]).normalize());
        let pose = |goal: [Vec3; 3]| { let mut up = Quat::IDENTITY; let dir = [d0, d1, d1]; std::array::from_fn(|i| { let q = Quat::from_rotation_arc(dir[i], goal[i]); let n = up.inverse() * q; up = q; n }) };
        Palm { inv: frame(f, a).inverse(), palm, curl, len: f.length(), sign, wrap: pose([mix(0.62, 0.72, 0.35), mix(0.93, 0.38, 0.1), mix(0.97, 0.05, -0.1)]), fist: pose([mix(0.72, 0.68, 0.3), mix(0.62, 0.62, -0.35), mix(0.2, 0.35, -0.9)]) }
    }
    /// Where the hand is in the weapon's space when the palm lies `along`, its index finger towards `up`
    fn grip(&self, along: Vec3, up: Vec3) -> Placed { let q = frame(along, up) * self.inv; Placed { q, wrist: along.normalize() * (-self.len * 0.78) - (q * self.palm) * 0.03 } }
}
#[derive(Clone, Copy)]
struct Placed { q: Quat, wrist: Vec3 }
fn right(h: &Palm, g: Grip) -> Placed {
    match g {
        Grip::Pistol => h.grip(v(0.1, -0.1, 1.0), v(0.0, 1.0, 0.15)), Grip::Rifle => h.grip(v(0.12, -0.2, 1.0), v(0.0, 1.0, 0.25)), Grip::Shotgun => h.grip(v(0.1, -0.34, 1.0), v(0.0, 1.0, 0.35)),
        Grip::Bat | Grip::Knife => h.grip(v(0.85, -0.5, 0.1), Vec3::Z), Grip::Throw => h.grip(v(0.35, -0.1, 1.0), v(0.0, 1.0, 0.1)),
    }
}
fn left(h: &Palm, g: Grip) -> Placed {
    match g { Grip::Pistol => h.grip(v(-0.45, -0.2, 0.9), v(0.0, 1.0, 0.1)), Grip::Bat => h.grip(v(-0.6, -0.8, 0.1), Vec3::Z), _ => h.grip(v(-0.62, 0.28, 0.7), v(0.35, 0.25, 0.85)) }
}

/// A blow, a stab, a swing or a throw. `side`: the fist, or which way a knife goes
#[derive(Clone, Copy)]
pub struct Blow { pub t: f32, pub len: f32, pub at: f32, pub right: bool, pub point: Option<DVec3> }
/// Where the moving parts of a gun are
#[derive(Clone, Copy, Default)]
pub struct Parts { /// slide or bolt thrown back, 0 to 1
    pub jump: f32, pub pump: f32, /// a bolt worked by hand: turned up, drawn back
    pub turn: f32, pub out: f32, pub cylinder: f32, /// the magazine on its way to the belt
    pub away: f32 }

/// The bones of the person while the weapon is laid over them
pub struct Bones<'a> { pub rig: &'a Rig, pub pose: &'a mut Pose, pub s: &'a mut Shape, pub motion: &'a Motion, pub root: (DVec3, Quat), pub speed: f32, /// able to fight
    pub able: bool, /// the seat in a car, 0 drives
    pub seat: Option<u8> }
impl Bones<'_> {
    fn fk(&mut self) { self.rig.work_out(self.pose, self.s); }
    fn add(&mut self, b: usize, q: Quat) { self.pose.add(b, q); }
    fn spine(&mut self, q: impl Fn(f32) -> Quat) { for (b, k) in [(SPINE, 0.3), (SPINE1, 0.35), (SPINE2, 0.35)] { self.pose.add(b, q(k)); } }
    fn reach(&mut self, s: usize, to: Vec3, pole: Vec3, w: f32) { self.rig.reach([UPPER_ARM, FOREARM, HAND].map(|b| of(b, s)), to, pole, w, self.pose, self.s); }
    fn turn(&mut self, k: usize, q: Quat, w: f32) { let q = self.s.d[k].slerp(q, w); self.rig.set(k, q, self.pose, self.s); }
    fn place(&mut self, s: usize, g: Placed, pos: Vec3, quat: Quat, w: f32, pole: Vec3) {
        if w <= 0.0 { return; }
        self.reach(s, quat * g.wrist + pos, pole, w);
        self.turn(of(HAND, s), quat * g.q, w);
    }
    /// Feet stay where they were while the hips moved
    fn plant(&mut self, g: f32) {
        let feet = [0, 1].map(|s| self.s.p[of(FOOT, s)]);
        self.fk();
        for (s, f) in feet.into_iter().enumerate() { self.rig.reach([THIGH, CALF, FOOT].map(|b| of(b, s)), f, Vec3::Z, g, self.pose, self.s); }
        self.fk();
    }
    fn inside(&self, p: DVec3) -> Vec3 { self.root.1.inverse() * (p - self.root.0).as_vec3() }
}

/// Arms have weight: their movement builds up and dies down instead of starting at full speed
fn follow(x: &mut f32, pace: &mut f32, up: bool, w: f32, dt: f32) {
    let to = up as u8 as f32;
    let (d, e) = (*x - to, (-w * dt).exp());
    let j = *pace + d * w;
    (*x, *pace) = (to + (d + j * dt) * e, (*pace - j * w * dt) * e);
}

#[derive(Clone)]
pub struct Hold {
    pub id: u8, hands: [Palm; 2], right: Placed, left: Placed,
    pub aiming: bool, pub guarding: bool, /// what the weapon points at, in the world
    pub target: DVec3, /// still up for a while after a shot
    pub hot: f32, /// how far it is raised, 0 to 1
    pub aim: f32, pub blow: Option<Blow>, reload: Option<(f32, f32)>,
    /// The hand is empty: the grenade is on its way
    pub thrown: bool, /// just taken in hand: 0, then 1
    pub draw: f32, /// where the weapon is, in the person's space
    pub pos: Vec3, pub quat: Quat, pub visible: bool, pub parts: Parts,
    guard: f32, recoil: f32, recoil_v: f32, back: f32, back_v: f32, twist: f32, slide_t: f32, pump_t: f32, pump_in: f32, cycle_t: f32, cycle_in: f32, turns: f32, clock: f32, box_t: f32, wind: f32, /// how fast aim, guard and wind change
    pace: [f32; 3], /// where the arms point: the target, reached softly; the way there, how near it is, what is still missing and how fast that shrinks
    mark: DVec3, sight: Option<(Vec3, Vec3, f32)>, miss: Vec3, miss_v: Vec3, dice: u32,
}

impl Hold {
    pub fn new(rig: &Rig) -> Hold {
        let hands = [Palm::new(rig, L), Palm::new(rig, R)];
        let (r, l) = (right(&hands[R], Grip::Pistol), left(&hands[L], Grip::Pistol));
        Hold { id: 0, hands, right: r, left: l, aiming: false, guarding: false, target: DVec3::ZERO, hot: 0.0, aim: 0.0, blow: None, reload: None, thrown: false, draw: 1.0, pos: Vec3::ZERO, quat: Quat::IDENTITY, visible: false, parts: default(),
            guard: 0.0, recoil: 0.0, recoil_v: 0.0, back: 0.0, back_v: 0.0, twist: 0.0, slide_t: 0.0, pump_t: 0.0, pump_in: 0.0, cycle_t: 0.0, cycle_in: 0.0, turns: 0.0, clock: 0.0, box_t: 0.0, wind: 0.0, pace: [0.0; 3], mark: DVec3::ZERO, sight: None, miss: Vec3::ZERO, miss_v: Vec3::ZERO, dice: 77 }
    }
    pub fn arm(&self) -> &'static Weapon { arm(self.id) }
    pub fn take(&mut self, id: u8) {
        self.id = id;
        if let Some(g) = self.arm().grip { (self.right, self.left) = (right(&self.hands[R], g), left(&self.hands[L], g)); }
        (self.thrown, self.draw, self.reload, self.blow, self.pump_t, self.pump_in, self.cycle_t, self.cycle_in, self.wind) = (false, 0.0, None, None, 0.0, 0.0, 0.0, 0.0, 0.0);
    }
    pub fn load(&mut self, len: f32) { self.reload = Some((0.0, len)); }
    pub fn strike(&mut self, right: bool, len: f32, at: f32, point: Option<DVec3>) { self.blow = Some(Blow { t: 0.0, len, at, right, point }); }
    /// The shot throws the weapon back and up
    pub fn kick(&mut self, strength: f32) {
        let w = self.arm();
        self.dice = self.dice.wrapping_mul(1_103_515_245).wrapping_add(12345);
        self.back_v += 0.55 * strength + 0.25;
        self.recoil_v += 1.5 * strength;
        (self.twist, self.hot, self.slide_t) = ((self.dice >> 16) as f32 / 65536.0 * 0.8 - 0.4, 1.1, 0.1);
        self.turns += 1.0;
        if w.cycle { self.cycle_in = 0.26; }
        if w.pump { self.pump_in = 0.19; }
    }
    /// A point of the weapon in the world
    pub fn point(&self, root: (DVec3, Quat), p: Vec3) -> DVec3 { root.0 + (root.1 * (self.quat * p + self.pos)).as_dvec3() }
    pub fn direction(&self, root: (DVec3, Quat)) -> Vec3 { root.1 * self.quat * Vec3::Z }

    fn fingers(&self, b: &mut Bones, s: usize, w: f32, trigger: f32, tight: f32) {
        let h = &self.hands[s];
        for (f, k) in [(INDEX, if trigger > 0.0 { 0.45 + trigger * 0.25 } else { 1.0 }), (MIDDLE, 1.0), (RING, 1.0), (PINKY, 1.05)] {
            for (i, a) in [1.15, 1.5, 1.0].into_iter().enumerate() { let n = &mut b.pose.turn[of(f + i, s)]; *n = n.slerp(Quat::from_axis_angle(h.curl, h.sign * a * k * tight), w); }
        }
        let th = if self.arm().grip.is_some() { &h.wrap } else { &h.fist };
        for (i, q) in th.iter().enumerate() { let n = &mut b.pose.turn[of(THUMB + i, s)]; *n = n.slerp(*q, w); }
    }
    /// Where the weapon is when it just hangs from the right hand
    fn hang(&self, s: &Shape) -> (Vec3, Quat) { let k = of(HAND, R); let q = s.d[k] * self.right.q.inverse(); (s.p[k] - q * self.right.wrist, q) }

    /// Falling, climbing or dead: the weapon just stays in the hand
    pub fn rest(&mut self, s: &Shape, in_car: bool) {
        (self.aim, self.guard, self.blow, self.reload, self.wind) = (0.0, 0.0, None, None, 0.0);
        (self.pos, self.quat) = self.hang(s);
        self.pace = [0.0; 3];
        self.visible = !self.thrown && !in_car;
    }

    /// When the sight slips from something far to something close, or flies round, the arms swing over to it instead of jumping
    fn look(&mut self, dt: f32, place: DVec3) {
        let from = place + DVec3::Y * 1.45;
        let to = (self.target - from).as_vec3();
        let d = to.length().max(0.3);
        let n = to / d;
        if let Some((was, raw, near)) = self.sight && ((1.0 / d - near).abs() > 0.03 || raw.distance(n) > 0.15) { self.miss = was - n; }
        let e = (-20.0 * dt).exp();
        let j = self.miss_v + self.miss * 20.0;
        self.miss = (self.miss + j * dt) * e;
        self.miss_v = j * e - self.miss * 20.0;
        let now = (n + self.miss).normalize_or(n);
        self.sight = Some((now, n, 1.0 / d));
        self.mark = from + (now * d).as_dvec3();
    }

    pub fn layer(&mut self, dt: f32, b: &mut Bones) {
        let grip = self.arm().grip;
        let gun = grip.is_some_and(Grip::gun);
        self.look(dt, b.root.0);
        let dir = (b.inside(self.mark) - b.s.p[NECK]).normalize_or(Vec3::Z);
        self.clock += dt;
        self.hot = (self.hot - dt).max(0.0);
        follow(&mut self.aim, &mut self.pace[0], b.able && gun && (self.aiming || self.hot > 0.0), if self.aiming { 19.0 } else { 11.0 }, dt);
        follow(&mut self.guard, &mut self.pace[1], b.able && self.guarding && !gun && b.seat.is_none(), 16.0, dt);
        self.draw = (self.draw + dt * 3.2).min(1.0);
        let n = (dt / 0.012).ceil().max(1.0);
        for _ in 0..n as usize { let h = dt / n; self.back_v += (-self.back * 420.0 - self.back_v * 30.0) * h; self.back += self.back_v * h; self.recoil_v += (-self.recoil * 260.0 - self.recoil_v * 24.0) * h; self.recoil += self.recoil_v * h; }
        if let Some(a) = &mut self.blow { a.t += dt; if a.t > a.len { self.blow = None; } }
        if let Some(r) = &mut self.reload { r.0 += dt; if r.0 > r.1 { self.reload = None; } }
        if self.pump_in > 0.0 { self.pump_in -= dt; if self.pump_in <= 0.0 { self.pump_t = 0.42; } }
        if self.cycle_in > 0.0 { self.cycle_in -= dt; if self.cycle_in <= 0.0 { self.cycle_t = 0.72; } }
        self.visible = grip.is_some() && !self.thrown && (b.seat.is_none() || self.aim > 0.03);
        let a = if self.aim < 0.002 { 0.0 } else { self.aim };
        let long = grip.is_some_and(Grip::long);
        if a > 0.0 {
            let most = if b.seat.is_some() { 1.9 } else { 1.5 };
            let (yaw, pit) = (dir.x.atan2(dir.z).clamp(-most, most), dir.y.asin());
            let recoil = self.recoil;
            b.spine(|k| rx((-pit * 0.42 + 0.1 - recoil * 0.5) * a * k));
            b.spine(|k| ry((yaw * 0.85 + if long { -0.42 } else { -0.1 }) * a * k));
            b.add(NECK, ry((yaw * 0.1 + if long { 0.24 } else { 0.06 }) * a) * rx(-pit * 0.28 * a));
            b.add(HEAD, ry((yaw * 0.05 + if long { 0.18 } else { 0.04 }) * a) * rx((-pit * 0.3 - 0.04) * a) * rz(if long { -0.13 * a } else { 0.0 }));
            b.fk();
        }
        match grip {
            None => if self.guard > 0.01 || self.blow.is_some() { self.boxing(dt, dir, b); },
            Some(Grip::Bat) => self.swing(b),
            Some(Grip::Knife) => self.stab(b),
            Some(Grip::Throw) => self.lob(dt, b),
            Some(g) => self.guns(dt, dir, a, g, b),
        }
    }

    fn guns(&mut self, dt: f32, dir: Vec3, w: f32, grip: Grip, b: &mut Bones) {
        let long = grip.long();
        let seat = b.seat.is_some();
        let carry = if long && !seat { 1.0 } else { 0.0 };
        let chest = b.s.d[SPINE2];
        let neck = b.s.p[NECK];
        let arm = self.arm();
        let br = (self.clock * 1.6).sin() * 0.004 + (self.clock * 0.9).sin() * 0.003;
        // carried: a pistol hangs from the hand, a long gun rests across the chest
        let (cp, cq) = if carry > 0.0 {
            let run = ss(2.4, 5.0, b.speed);
            (chest * v(-0.13, -0.27 + run * 0.03, 0.2) + neck, chest * eul(0.62 - run * 0.95, 0.95, -0.25))
        } else if self.reload.is_some() { (chest * v(-0.07, -0.2, 0.33) + neck, chest * eul(-0.35, 0.35, 0.35)) } else { self.hang(b.s) };
        let eye = b.s.p[HEAD] + b.s.d[HEAD] * v(0.0, 0.1, 0.06);
        let mut ap = if long { b.s.p[of(UPPER_ARM, R)] + chest * v(0.035, 0.0, 0.0) + dir * 0.345 + Vec3::Y * 0.012 } else { eye + dir * 0.47 + v(0.0, -0.095, 0.0) + chest * v(-0.02, 0.0, 0.0) };
        if seat { ap += v((dir.x * 1.4).clamp(-1.0, 1.0) * 0.16, 0.05, 0.0); } // out of the window
        let mut aq = look((b.inside(self.mark) - ap).normalize_or(dir)) * eul(br - self.recoil, br * 1.3 + self.twist * self.recoil, 0.0);
        ap += dir * -self.back;
        ap.y += br * 0.6 + self.recoil * if long { 0.02 } else { 0.09 };
        let ru = self.reload.map_or(0.0, |r| r.0 / r.1);
        let tilt = if self.reload.is_some() { ss(0.0, 0.12, ru) * (1.0 - ss(0.86, 1.0, ru)) } else { 0.0 };
        if tilt > 0.0 { aq *= eul(-0.28 * tilt, 0.15 * tilt, 0.42 * tilt); ap += chest * v(0.03, -0.1, -0.09) * tilt; }
        self.pos = cp.lerp(ap, w);
        self.quat = cq.slerp(aq, w);
        let hold = w.max(carry).max(tilt);
        if self.draw < 1.0 { let belt = b.s.p[HIPS] + v(-0.2, 0.05, -0.02); self.pos = self.pos.lerp(belt, (1.0 - ss(0.0, 1.0, self.draw)) * 0.7); }
        b.place(R, self.right, self.pos, self.quat, hold * (2.0 - hold), chest * v(-0.55, -0.8, -0.25));
        self.fingers(b, R, 1.0, 0.6 + if self.back > 0.004 { 0.6 } else { 0.0 }, 1.0);
        b.fk();
        if hold < 1.0 { (self.pos, self.quat) = self.hang(b.s); }
        // the supporting hand; while reloading it fetches the magazine from the belt
        let slide = if self.pump_t > 0.0 { (PI * (1.0 - self.pump_t / 0.42).clamp(0.0, 1.0)).sin() } else { 0.0 };
        let mut sup = arm.support;
        if arm.pump { sup.z -= slide * 0.095; }
        self.pump_t = (self.pump_t - dt).max(0.0);
        self.moving(dt, slide, self.reload.map(|_| ru));
        let (pos, quat, wrist) = (self.pos, self.quat, self.quat * self.left.wrist);
        let at = |p: Vec3| quat * p + pos + wrist;
        let mut to = at(sup);
        if self.reload.is_some() {
            let belt = b.s.p[HIPS] + v(0.2, 0.06, 0.1);
            let mag = at(if grip == Grip::Pistol { v(0.005, -0.09, -0.02) } else if arm.shells { v(0.02, 0.0, 0.08) } else { v(0.0, -0.07, 0.13) });
            let one = [(0.0, to), (0.12, belt), (0.2, mag), (0.3, belt), (0.4, mag), (0.5, belt), (0.6, mag), (0.7, belt), (0.8, mag), (0.92, to), (1.0, to)];
            let (z0, z1) = if grip == Grip::Pistol { (-0.02, -0.05) } else { (0.1, 0.04) };
            let whole = [(0.0, to), (0.16, mag), (0.24, mag), (0.42, belt), (0.6, mag), (0.68, mag), (0.8, at(v(0.0, 0.09, z0))), (0.87, at(v(0.0, 0.09, z1))), (1.0, to)];
            let keys: &[(f32, Vec3)] = if arm.shells { &one } else { &whole };
            let i = keys.windows(2).position(|k| ru <= k[1].0).unwrap_or(keys.len() - 2);
            to = keys[i].1.lerp(keys[i + 1].1, ss(keys[i].0, keys[i + 1].0, ru));
        }
        // whoever drives keeps the left hand on the wheel
        let lw = if b.seat == Some(0) { tilt } else { w.max(carry).max(tilt) };
        if lw > 0.01 {
            b.reach(L, to, chest * v(0.65, -0.85, -0.1), lw);
            b.turn(of(HAND, L), quat * self.left.q, lw);
            self.fingers(b, L, lw, 0.0, if long { 0.62 } else { 0.9 });
        }
        b.fk();
    }

    /// Slide and bolt jump with the shot, the pump follows the hand, a cylinder turns on, the magazine leaves and comes back
    fn moving(&mut self, dt: f32, slide: f32, reload: Option<f32>) {
        self.slide_t = (self.slide_t - dt).max(0.0);
        self.cycle_t = (self.cycle_t - dt).max(0.0);
        let u = if self.cycle_t > 0.0 { 1.0 - self.cycle_t / 0.72 } else { 0.0 };
        let want = self.turns * PI / 3.0;
        let spun = self.parts.cylinder + (want - self.parts.cylinder) * (dt * 22.0).min(1.0);
        self.parts = Parts {
            jump: ((self.slide_t - 0.02).max(0.0) * 22.0).min(1.0), pump: slide, turn: ss(0.0, 0.18, u) * (1.0 - ss(0.82, 1.0, u)), out: ss(0.18, 0.45, u) * (1.0 - ss(0.55, 0.82, u)),
            cylinder: spun, away: reload.map_or(0.0, |u| if u < 0.4 { ss(0.17, 0.27, u) } else { 1.0 - ss(0.56, 0.66, u) }),
        };
    }
    /// How far a cylinder is turned by hand while it is loaded
    pub fn loading(&self) -> f32 { self.reload.map_or(0.0, |r| ss(0.15, 0.8, r.0 / r.1) * PI * 2.0) }

    /// Bare hands from recorded boxing: the guard loops, the jab (left) and the cross (right) play over it, the fist is steered onto the target
    fn boxing(&mut self, dt: f32, dir: Vec3, b: &mut Bones) {
        let (still, scale) = (1.0 - ss(0.4, 1.4, b.speed), b.rig.scale);
        self.box_t += dt;
        let g = self.guard.max(self.blow.map_or(0.0, |a| (a.t * 12.0).min(1.0)));
        let yaw = dir.x.atan2(dir.z).clamp(-0.9, 0.9);
        let mut clip = Pose::default();
        let put = |b: &mut Bones, from: &Pose, w: f32| {
            if w <= 0.0 { return; }
            for i in 0..N { let low = i == HIPS || (THIGH..=TOE).contains(&i) || (THIGH + 23..=TOE + 23).contains(&i); b.pose.turn[i] = b.pose.turn[i].slerp(from.turn[i], if low { w * still } else { w }); }
            b.pose.hips = b.pose.hips.lerp(from.hips, w * still);
        };
        b.motion.sample(b.motion.id("guard"), 0.66 + (self.box_t * 4.2).sin() * 0.07, scale, &mut clip, false, false);
        put(b, &clip, g);
        b.spine(|k| rx(0.27 * g * k));
        b.add(NECK, rx(-0.12 * g));
        b.add(HEAD, rx(-0.1 * g));
        b.spine(|k| ry(yaw * g * k));
        b.fk();
        let Some(a) = self.blow else { return };
        let (name, hit) = if a.right { ("punchCross", 0.3) } else { ("punchJab", 0.23) };
        let rate = hit / a.at;
        let t = if a.t < a.at { a.t * rate } else { hit + (a.t - a.at) * rate.min(1.45) };
        let w = ss(0.0, a.at * 0.5, a.t) * (1.0 - ss(a.at + (a.len - a.at) * 0.35, a.len, a.t));
        b.motion.sample(b.motion.id(name), t, scale, &mut clip, false, false);
        for (n, k) in [(SPINE, 0.3), (SPINE1, 0.35), (SPINE2, 0.35)] { clip.add(n, rx(0.27 * k)); clip.add(n, ry(yaw * k)); }
        put(b, &clip, w);
        b.fk();
        let near = ss(a.at * 0.5, a.at, a.t) * (1.0 - ss(a.at + 0.03, a.at + (a.len - a.at) * 0.45, a.t));
        if near > 0.01 && let Some(p) = a.point {
            let (s, m) = if a.right { (R, -1.0) } else { (L, 1.0) };
            let (from, hand, q) = (b.s.p[of(UPPER_ARM, s)], b.s.p[of(HAND, s)], b.s.d[of(HAND, s)]);
            let way = b.inside(p) - from;
            let to = from + way.normalize_or(Vec3::Z) * (way.length() - 0.09).clamp(0.3, 0.57);
            let pole = b.s.d[SPINE2] * v(m * 0.7, -0.6, -0.2);
            b.reach(s, hand.lerp(to, near), pole, 1.0);
            b.turn(of(HAND, s), q, 1.0);
            b.fk();
        }
    }

    /// One hand, set by key poses in the space of the chest
    fn one_hand(&mut self, keys: &[(Quat, Vec3)], e: f32, g: f32, elbow: Vec3, tight: f32, b: &mut Bones) {
        let chest = b.s.d[SPINE2];
        let (hp, hq) = self.hang(b.s);
        let i = (e as usize).min(keys.len() - 2);
        let f = e - i as f32;
        let q = chest * keys[i].0.slerp(keys[i + 1].0, f);
        let p = chest * keys[i].1.lerp(keys[i + 1].1, f) + b.s.p[NECK];
        (self.pos, self.quat) = (hp.lerp(p, g), hq.slerp(q, g));
        b.place(R, self.right, self.pos, self.quat, g, chest * elbow);
        self.fingers(b, R, 1.0, 0.0, tight);
        b.fk();
        if g < 1.0 { (self.pos, self.quat) = self.hang(b.s); }
    }
    fn guard_arm(&self, g: f32, b: &mut Bones) {
        let chest = b.s.d[SPINE2];
        b.reach(L, chest * v(0.12, -0.17, 0.3) + b.s.p[NECK], chest * v(0.7, -0.8, -0.1), g);
        let q = b.s.d[of(FOREARM, L)];
        b.turn(of(HAND, L), q, g);
        self.fingers(b, L, g, 0.0, 0.8);
        b.fk();
    }

    /// The knife: held low in front, a slash across and a thrust in turn
    fn stab(&mut self, b: &mut Bones) {
        let a = self.blow;
        let (u, hit) = a.map_or((0.0, 0.4), |a| (a.t / a.len, a.at / a.len));
        let g = if a.is_some() { 1.0 } else { self.guard };
        let (load, go, home) = if a.is_some() { (ss(0.0, hit * 0.6, u), ss(hit * 0.55, hit + 0.05, u), ss(0.62, 1.0, u)) } else { (0.0, 0.0, 0.0) };
        let slash = a.is_some_and(|a| !a.right);
        let s = go * (1.0 - home);
        b.spine(|k| ry((-0.22 - (load - go) * 0.3 * (1.0 - home) + s * if slash { 0.85 } else { 0.6 }) * g * k));
        b.spine(|k| rx((0.16 + s * 0.16) * g * k));
        b.add(NECK, ry((0.16 - s * 0.35) * g));
        b.pose.hips.z += s * 0.1 * g;
        b.pose.hips.y -= (0.04 + s * 0.03) * g;
        b.plant(g);
        if g < 0.01 { (self.pos, self.quat) = self.hang(b.s); self.fingers(b, R, 1.0, 0.0, 1.1); b.fk(); return; }
        let ready = (eul(-0.3, 0.3, 0.2), v(-0.17, -0.3, 0.3));
        let keys = if slash { [ready, (eul(-0.1, -0.7, 0.9), v(-0.34, -0.08, 0.2)), (eul(0.05, 0.9, 1.3), v(0.08, -0.13, 0.48)), ready] } else { [ready, (eul(0.1, 0.1, 0.0), v(-0.24, -0.26, 0.08)), (eul(0.02, 0.02, 0.0), v(-0.05, -0.1, 0.52)), ready] };
        self.one_hand(&keys, if home > 0.0 { 2.0 + home * 0.999 } else { load + go * 0.999 }, g, v(-0.7, -0.7, -0.2), 1.1, b);
        self.guard_arm(g * (1.0 - s * 0.5), b);
    }

    /// A grenade: the arm goes back while aiming, over the shoulder, and through
    fn lob(&mut self, dt: f32, b: &mut Bones) {
        let a = self.blow;
        let (u, hit) = a.map_or((0.0, 0.4), |a| (a.t / a.len, a.at / a.len));
        follow(&mut self.wind, &mut self.pace[2], self.aiming && b.able && a.is_none() && !self.thrown, 16.0, dt);
        let (back, go, home) = if a.is_some() { (self.wind.max(ss(0.0, hit * 0.62, u)), ss(hit * 0.62, hit + 0.16, u), ss(0.66, 1.0, u)) } else { (self.wind, 0.0, 0.0) };
        let g = if a.is_some() { 1.0 - home } else { back };
        if g < 0.01 { (self.pos, self.quat) = self.hang(b.s); self.fingers(b, R, 1.0, 0.0, 0.72); b.fk(); return; }
        let to = b.inside(self.target);
        let side = to.x.atan2(to.z).clamp(-1.0, 1.0);
        b.spine(|k| ry((side - back * 0.55 * (1.0 - go) + go * 0.45) * g * k));
        b.spine(|k| rx((-0.12 * back * (1.0 - go) + 0.28 * go) * g * k));
        b.add(NECK, ry((back * 0.4 * (1.0 - go) - go * 0.3) * g));
        b.fk();
        let e = back * (1.0 - ss(0.0, 0.02, go)) + if go > 0.0 { ss(0.0, 0.02, go) + go * 1.999 } else { 0.0 };
        self.one_hand(&[(eul(-0.6, 0.0, 0.0), v(-0.2, -0.3, 0.2)), (eul(-1.1, -0.2, 0.2), v(-0.3, 0.13, -0.16)), (eul(-0.2, 0.0, 0.0), v(-0.15, 0.2, 0.4)), (eul(0.9, 0.3, 0.0), v(0.04, -0.32, 0.38))], e.min(2.999), g, v(-0.8, -0.3, -0.4), 0.72, b);
        self.guard_arm(g * back * (1.0 - go) * 0.8, b);
    }

    /// Two hands on the bat: over the shoulder, across, and round behind the other side
    fn swing(&mut self, b: &mut Bones) {
        let a = self.blow;
        let (u, hit) = a.map_or((0.0, 0.45), |a| (a.t / a.len, a.at / a.len));
        let g = if a.is_some() { 1.0 } else { self.guard };
        let (w1, s) = if a.is_some() { (ss(0.0, hit * 0.55, u) * (1.0 - ss(hit * 0.55, hit, u)), (ss(hit * 0.55, hit, u) * 0.6 + ss(hit, (hit + 0.25).min(1.0), u) * 0.4) * (1.0 - ss(0.75, 1.0, u))) } else { (0.0, 0.0) };
        b.spine(|k| ry((-0.45 - w1 * 0.4 + s * 1.45) * g * k));
        b.spine(|k| rx((0.12 + s * 0.12) * g * k));
        b.add(NECK, ry((0.3 - s * 0.6) * g));
        b.add(HEAD, ry((0.2 - s * 0.4) * g));
        b.pose.hips.z += s * 0.08 * g;
        b.pose.hips.y -= 0.03 * g;
        b.plant(g);
        let chest = b.s.d[SPINE2];
        let (hp, hq) = self.hang(b.s);
        let keys = [(eul(-2.05, 0.35, 0.0), v(-0.17, -0.1, 0.24)), (eul(-0.1, 0.1, 0.0), v(-0.02, -0.24, 0.44)), (eul(-0.35, 1.75, 0.0), v(0.2, -0.08, 0.26))];
        let e = if s < 0.6 { s / 0.6 } else { 1.0 + (s - 0.6) / 0.4 };
        let i = (e as usize).min(1);
        let f = e - i as f32;
        let q = chest * keys[i].0.slerp(keys[i + 1].0, f) * eul(-0.35 * w1, 0.0, 0.0);
        let p = chest * keys[i].1.lerp(keys[i + 1].1, f) + b.s.p[NECK];
        (self.pos, self.quat) = (hp.lerp(p, g), hq.slerp(q, g));
        b.place(R, self.right, self.pos, self.quat, g, chest * v(-0.7, -0.7, -0.1));
        self.fingers(b, R, 1.0, 0.0, 1.15);
        b.fk();
        if g < 1.0 { (self.pos, self.quat) = self.hang(b.s); }
        b.place(L, self.left, self.quat * v(0.0, 0.0, -0.085) + self.pos, self.quat, g, chest * v(0.6, -0.8, 0.1));
        if g > 0.05 { self.fingers(b, L, g, 0.0, 1.15); }
        b.fk();
    }
}
