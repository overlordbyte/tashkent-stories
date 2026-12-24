//! A falling body: 15 joints whose bones keep their length and whose limbs keep their limits, 240 steps a second. The rules of `ragdoll.js` of the browser game.
//! Everything is worked out near an origin of its own, because small numbers are more exact.

use super::Vehicle;
use super::motion::{N, Pose, bone::{side as of, *}, ss};
use super::rig::{Rig, Shape};
use bevy::math::DVec3;
use bevy::prelude::*;
use shared::physics::World as City;

const MID: usize = 0;
const HIP: usize = 1; // the right one follows each left one
const NECK_: usize = 3;
const SHOULDER: usize = 4;
const HEAD_: usize = 6;
const ELBOW: usize = 7;
const PALM: usize = 9;
const KNEE: usize = 11;
const ANKLE: usize = 13;
pub(super) const J: usize = 15;
const BONE: [(usize, usize); J] = [(SPINE1, 0), (THIGH, 0), (THIGH, 1), (NECK, 0), (UPPER_ARM, 0), (UPPER_ARM, 1), (HEAD, 0), (FOREARM, 0), (FOREARM, 1), (HAND, 0), (HAND, 1), (CALF, 0), (CALF, 1), (FOOT, 0), (FOOT, 1)];
const ROUND: [f32; J] = [0.13, 0.11, 0.11, 0.09, 0.09, 0.09, 0.115, 0.05, 0.05, 0.045, 0.045, 0.065, 0.065, 0.06, 0.06];
const MASS: [f32; J] = [18.0, 9.0, 9.0, 9.0, 6.0, 6.0, 5.5, 2.2, 2.2, 1.3, 1.3, 6.0, 6.0, 2.6, 2.6];
const H: f32 = 1.0 / 240.0;

/// How the body still works while it falls. `legs`: seconds each one carries weight, `core`: seconds the back stays straight,
/// `brace`: 1 puts the hands out against the ground and keeps the head off it
#[derive(Clone, Copy, Debug)]
pub struct Muscle { pub legs: [f32; 2], pub core: f32, pub brace: f32 }

struct Tie { a: usize, b: usize, lo: f32, hi: f32, k: f32 }

pub struct Knock { pub head: bool, pub speed: f32 }

pub struct Fall {
    x: [Vec3; J], was: [Vec3; J], ground: [f32; J], rest: [Vec3; J], ties: Vec<Tie>,
    sides: [usize; 2], arms: [usize; 2], legs: [usize; 2], side_len: f32, arm_len: [f32; 2], leg_len: f32, stance: [f32; 2],
    muscle: Muscle, pull: [(Vec3, f32); 2], neck: (Vec3, f32),
    origin: DVec3, left: f32, pub time: f32, pub still: f32, pub energy: f32, pub knocks: Vec<Knock>,
    /// These joints still are inside the car that the person was dragged out of: they slide out of its door side instead of being thrown out
    pub inside: [bool; J],
    /// Where each joint was last found on the right side of the walls
    seen: [[f64; 2]; J],
}

impl Fall {
    /// `at`: the joints in the world, `head`: middle of the head; `speed(joint height, place)`: how fast each part begins
    pub fn new(rig: &Rig, at: &[DVec3; N], head: DVec3, muscle: Muscle, speed: impl Fn(DVec3) -> Vec3) -> Fall {
        let mut rest: [Vec3; J] = BONE.map(|(b, s)| rig.rest[of(b, s)]);
        rest[HEAD_] = rig.rest[HEAD] + Vec3::new(0.0, 0.11, 0.02) * rig.size;
        let l = |a: usize, b: usize| rest[a].distance(rest[b]);
        let mut ties = Vec::new();
        for (a, b) in [(HIP, HIP + 1), (MID, HIP), (MID, HIP + 1), (SHOULDER, SHOULDER + 1), (MID, NECK_), (NECK_, SHOULDER), (NECK_, SHOULDER + 1), (MID, SHOULDER), (MID, SHOULDER + 1), (NECK_, HEAD_)] { ties.push(Tie { a, b, lo: l(a, b), hi: l(a, b), k: 1.0 }); }
        let (mut sides, mut arms, mut legs, mut arm_len) = ([0; 2], [0; 2], [0; 2], [0.0; 2]);
        let leg_len = l(HIP, KNEE) + l(KNEE, ANKLE);
        for s in 0..2 {
            let o = 1 - s;
            for (a, b) in [(SHOULDER, ELBOW), (ELBOW, PALM), (HIP, KNEE), (KNEE, ANKLE)] { ties.push(Tie { a: a + s, b: b + s, lo: l(a, b), hi: l(a, b), k: 1.0 }); }
            let mut range = |a, b, lo, hi| { ties.push(Tie { a, b, lo, hi, k: 0.6 }); ties.len() - 1 };
            sides[s] = range(HIP + s, SHOULDER + s, l(HIP, SHOULDER) * 0.72, l(HIP, SHOULDER) * 1.06);
            range(HIP + s, SHOULDER + o, l(HIP, SHOULDER + 1) * 0.76, l(HIP, SHOULDER + 1) * 1.05);
            range(HEAD_, SHOULDER + s, l(HEAD_, SHOULDER) * 0.72, l(HEAD_, SHOULDER) * 1.2);
            arm_len[s] = l(SHOULDER, ELBOW) + l(ELBOW, PALM);
            arms[s] = range(SHOULDER + s, PALM + s, arm_len[s] * 0.34, arm_len[s]);
            legs[s] = range(HIP + s, ANKLE + s, leg_len * 0.38, leg_len * 0.995);
            range(KNEE + s, MID, 0.3, 9.0);
            range(KNEE + s, NECK_, 0.42, 9.0);
            range(ELBOW + s, MID, 0.2, 9.0);
            range(PALM + s, MID, 0.17, 9.0);
            range(PALM + s, NECK_, 0.17, 9.0);
            range(KNEE + s, HIP + o, 0.36, l(KNEE, HIP + 1) * 1.12);
        }
        for (a, b, lo, hi) in [(KNEE, KNEE + 1, 0.13, 0.95), (ANKLE, ANKLE + 1, 0.12, 1.5), (HEAD_, MID, l(HEAD_, MID) * 0.85, 9.0)] { ties.push(Tie { a, b, lo, hi, k: 0.6 }); }
        let origin = DVec3::new(at[0].x.round(), 0.0, at[0].z.round());
        let place = |j: usize| if j == HEAD_ { head } else { at[of(BONE[j].0, BONE[j].1)] };
        let x: [Vec3; J] = std::array::from_fn(|j| (place(j) - origin).as_vec3());
        let was = std::array::from_fn(|j| x[j] - speed(place(j)) * H);
        let stance = [0, 1].map(|s| x[HIP + s].distance(x[ANKLE + s]));
        Fall { x, was, ground: [0.0; J], side_len: l(HIP, SHOULDER), rest, ties, sides, arms, legs, arm_len, leg_len, stance, muscle, pull: [(Vec3::ZERO, 0.0); 2], neck: (Vec3::ZERO, 0.0), origin, left: 0.0, time: 0.0, still: 0.0, energy: 0.0, knocks: Vec::new(), inside: [false; J], seen: [[at[0].x, at[0].z]; J] }
    }

    /// A blow on the body: the nearest joints take it
    pub fn push(&mut self, dir: Vec3, at: DVec3, push: f32) {
        let at = (at - self.origin).as_vec3();
        for j in 0..J { let k = (-self.x[j].distance_squared(at) * 14.0).exp(); if k > 0.03 { self.was[j] -= dir * push / MASS[j] * k * H * 0.55; } }
        self.still = 0.0;
    }
    pub fn joints(&self) -> [DVec3; J] { self.x.map(|p| p.as_dvec3() + self.origin) }

    /// No strength is left to protect the head
    pub fn let_go(&mut self) { self.muscle.brace = 0.0; }
    /// Between the hips, in the world
    pub fn centre(&self) -> DVec3 { ((self.x[HIP] + self.x[HIP + 1]) * 0.5).as_dvec3() + self.origin }
    pub fn chest(&self) -> DVec3 { self.x[MID].as_dvec3() + self.origin }
    pub fn neck(&self) -> DVec3 { self.x[NECK_].as_dvec3() + self.origin }

    /// The ground under the body moved: `along` says where a place of the world is now
    pub fn carried(&mut self, along: impl Fn(DVec3) -> DVec3, turn: Quat) {
        for (x, was) in self.x.iter_mut().zip(&mut self.was) { let v = turn * (*x - *was); *x = (along(x.as_dvec3() + self.origin) - self.origin).as_vec3(); *was = *x - v; }
        for s in &mut self.seen { let p = along(DVec3::new(s[0], 0.0, s[1])); *s = [p.x, p.z]; }
    }

    pub fn step(&mut self, dt: f32, city: &dyn City, cars: &[Vehicle]) {
        self.time += dt;
        self.left = (self.left + dt).min(0.06);
        for j in 0..J { let p = self.x[j].as_dvec3() + self.origin; self.ground[j] = city.height_at(p.x, p.z, p.y) as f32; }
        self.tense();
        let mut first = true;
        while self.left >= H {
            self.left -= H;
            // once the blow is over, a limb caught in an odd bend straightens without a jerk
            let mean = (0..J).map(|j| self.x[j] - self.was[j]).sum::<Vec3>() / J as f32;
            let jerk = if self.time > 0.6 { 4.5 * H } else { f32::MAX };
            for j in 0..J {
                let v = (mean + (self.x[j] - self.was[j] - mean).clamp_length_max(jerk)) * 0.9994;
                self.was[j] = self.x[j];
                self.x[j] += v - Vec3::Y * 9.81 * H * H;
            }
            self.act();
            for i in 0..6 { self.solve(); if i % 2 == 1 { self.hinges(); } }
            for j in 0..J { self.touch(j, city, cars, first); }
            first = false;
        }
        let e = (0..J).map(|j| self.x[j].distance_squared(self.was[j])).sum::<f32>() / (H * H) / J as f32;
        self.energy = e.sqrt();
        self.still = if self.energy < 0.35 { self.still + dt } else { 0.0 };
    }

    /// Once a picture: how strong everything still is, and where the hands want to go
    fn tense(&mut self) {
        let (t, m, x) = (self.time, self.muscle, self.x);
        let low = (x[HIP].y + x[HIP + 1].y) / 2.0 - self.ground[MID];
        for s in 0..2 {
            let hold = if m.legs[s] > 0.0 { 1.0 - ss(m.legs[s] * 0.45, m.legs[s], t) } else { 0.0 };
            let rest = if low < 0.3 { 0.26 * ss(0.9, 2.2, t) } else { 0.0 }; // on the ground a leg slides out again as far as it likes to lie
            let whole = if rest > 0.0 { self.leg_len } else { self.stance[s].min(self.leg_len * 0.97) };
            self.ties[self.legs[s]].lo = (self.leg_len * 0.38).max(whole * (0.4 + 0.58 * hold.max(rest * 2.0)));
            self.ties[self.sides[s]].lo = self.side_len * (0.72 + 0.24 * if m.core > 0.0 { 1.0 - ss(m.core * 0.5, m.core, t) } else { 0.0 });
        }
        let vel = (x[NECK_] - self.was[NECK_]) / H;
        let across = (x[SHOULDER] - x[SHOULDER + 1]).normalize_or(Vec3::X);
        let up = (x[NECK_] - x[MID]).normalize_or(Vec3::Y);
        let front = across.cross(up).normalize_or(Vec3::Z);
        let flat = Vec2::new(vel.x, vel.z).length();
        let fast = ((-vel.y / 1.2).max(0.0) + flat * 0.12).min(1.0);
        let b = m.brace * ss(0.06, 0.2, t) * (1.0 - ss(1.1, 1.8, t)) * (fast + if low < 0.55 { 0.5 } else { 0.0 }).min(1.0);
        for s in 0..2 {
            let w = if s == 0 { 1.0 } else { -1.0 };
            self.pull[s].1 = 0.0;
            self.ties[self.arms[s]].lo = self.arm_len[s] * (0.34 + 0.3 * b);
            if b > 0.02 { // towards the ground, ahead of the falling chest
                let mut at = x[SHOULDER + s] + across * 0.16 * w;
                if flat > 0.1 { let k = (0.18 + flat * 0.1).min(0.42) / flat; at.x += vel.x * k; at.z += vel.z * k; }
                at.y = (self.ground[PALM + s] + 0.05).max(x[SHOULDER + s].y - self.arm_len[s] * 0.88);
                self.pull[s] = (at, 0.022 * b);
            }
        }
        let awake = if t < 2.5 { m.brace } else { 0.0 };
        let straight = if m.core > 0.0 { 1.0 - ss(m.core * 0.5, m.core * 1.3, t) } else { 0.0 };
        let mut at = up * 0.2 + front * if m.brace > 0.0 && front.y < -0.2 { -0.05 } else { 0.045 };
        if awake > 0.0 { at.y += 0.06; }
        self.neck = (at, 0.004 + 0.02 * awake.max(straight));
    }

    /// Muscles move a joint and the body it hangs on against each other, so nothing is pushed out of nowhere
    fn act(&mut self) {
        let moves = [(PALM, SHOULDER, self.pull[0], 0.75), (PALM + 1, SHOULDER + 1, self.pull[1], 0.75), (HEAD_, NECK_, (self.x[NECK_] + self.neck.0, self.neck.1), 0.8)];
        for (q, by, (at, k), damp) in moves {
            if k <= 0.0 { continue; }
            let d = (at - self.x[q]).clamp_length_max(0.35) * k;
            let r = MASS[q] / MASS[by];
            self.x[q] += d;
            self.was[q] += d * damp;
            self.x[by] -= d * r;
            self.was[by] -= d * r * damp;
        }
        // nobody stays on their knees with the face on the ground: without strength the hips tip over to a side
        let low = (self.x[HIP].y + self.x[HIP + 1].y) / 2.0 - self.ground[MID];
        if self.time > 0.5 && self.muscle.brace == 0.0 && low > 0.2 && self.x[NECK_].y - self.ground[NECK_] < 0.6 {
            let across = (self.x[HIP] - self.x[HIP + 1]).with_y(0.0).normalize_or(Vec3::X);
            let mid = (self.x[KNEE] + self.x[KNEE + 1] + self.x[ANKLE] + self.x[ANKLE + 1]) * 0.25;
            let side = if (self.x[HIP] + self.x[HIP + 1] - mid * 2.0).dot(across) >= 0.0 { across } else { -across };
            let k = ss(0.2, 0.28, low) * (1.0 + self.time * 0.7).min(3.0) * H * H;
            for j in [HIP, HIP + 1, MID] { self.x[j] += side * 6.0 * k; }
            // and the knees slide away from under it
            for s in 0..2 { let back = (self.x[KNEE + s] - self.x[NECK_]).with_y(0.0).normalize_or(-across); for j in [KNEE + s, ANKLE + s] { self.x[j] += back * 9.0 * k; } }
        }
        // a body lying on the ground is not a ball: what little is left of the swing dies out
        for j in 0..J {
            if self.x[j].y - ROUND[j] - self.ground[j] < 0.03 {
                self.was[j].x += (self.x[j].x - self.was[j].x) * 0.012;
                self.was[j].z += (self.x[j].z - self.was[j].z) * 0.012;
            }
        }
    }

    fn solve(&mut self) {
        for c in &self.ties {
            let d = self.x[c.b] - self.x[c.a];
            let l = d.length().max(1e-6);
            let t = l.clamp(c.lo, c.hi.max(c.lo));
            if t == l { continue; }
            let (wa, wb) = (1.0 / MASS[c.a], 1.0 / MASS[c.b]);
            let d = d * ((l - t) / l * c.k / (wa + wb));
            self.x[c.a] += d * wa;
            self.x[c.b] -= d * wb;
        }
    }

    /// Knees only bend back and elbows only bend forward
    fn hinges(&mut self) {
        let x = &mut self.x;
        let bend = |x: &mut [Vec3; J], f: Vec3, r: usize, m: usize, e: usize, sign: f32, least: f32| {
            let c = (x[m] - x[r].lerp(x[e], 0.5)).dot(f);
            let need = least - c * sign;
            if need > 0.0 { let s = need * 0.35 * sign; x[m] += f * s; x[r] -= f * s * 0.25; x[e] -= f * s * 0.6; }
        };
        let f = (x[HIP] - x[HIP + 1]).cross(x[MID] - (x[HIP] + x[HIP + 1]) * 0.5).normalize_or(Vec3::Z);
        for s in 0..2 { bend(x, f, HIP + s, KNEE + s, ANKLE + s, 1.0, 0.012); }
        for s in 0..2 { // a thigh goes back only so far
            let (a, b) = (HIP + s, KNEE + s);
            let need = -0.13 - (x[b] - x[a]).dot(f);
            if need > 0.0 { let (wa, wb) = (1.0 / MASS[a], 1.0 / MASS[b]); let k = need * 0.4 / (wa + wb); x[b] += f * k * wb; x[a] -= f * k * wa; }
        }
        let f = (x[SHOULDER] - x[SHOULDER + 1]).cross(x[NECK_] - x[MID]).normalize_or(Vec3::Z);
        for s in 0..2 { bend(x, f, SHOULDER + s, ELBOW + s, PALM + s, -1.0, -0.09); }
    }

    fn touch(&mut self, j: usize, city: &dyn City, cars: &[Vehicle], first: bool) {
        let r = ROUND[j];
        let head = j == HEAD_;
        let gap = self.x[j].y - r - self.ground[j];
        if gap < 0.0 {
            let vn = (self.was[j].y - self.x[j].y) / H;
            if vn > 3.0 { self.knocks.push(Knock { head, speed: vn }); }
            self.x[j].y -= gap;
            let t = Vec2::new(self.x[j].x - self.was[j].x, self.x[j].z - self.was[j].z);
            let f = ((0.75 * -gap + 0.00006) / t.length().max(1e-9)).min(1.0);
            self.x[j].x -= t.x * f;
            self.x[j].z -= t.y * f;
            self.was[j].y = self.x[j].y - if vn > 1.5 { vn * H * 0.12 } else { 0.0 };
        }
        if first {
            let mut p = self.x[j].as_dvec3() + self.origin;
            if city.crosses(self.seen[j], [p.x, p.z], p.y) { // too fast for the wall
                (p.x, p.z) = (self.seen[j][0], self.seen[j][1]);
                let at = (p - self.origin).as_vec3();
                (self.x[j].x, self.x[j].z) = (at.x, at.z);
                (self.was[j].x, self.was[j].z) = (at.x, at.z);
            }
            self.seen[j] = [p.x, p.z];
            if let Some(c) = city.collide(p.x, p.z, r as f64, p.y) {
                let (nx, nz) = (c.nx as f32, c.nz as f32);
                let v = (self.x[j] - self.was[j]) / H;
                let vn = -(v.x * nx + v.z * nz);
                if vn > 3.0 { self.knocks.push(Knock { head, speed: vn }); }
                self.x[j].x = (c.x - self.origin.x) as f32;
                self.x[j].z = (c.z - self.origin.z) as f32;
                let k = vn.max(0.0) * H * 1.15;
                self.was[j].x = self.x[j].x - (v.x * H + nx * k) * 0.8;
                self.was[j].z = self.x[j].z - (v.z * H + nz * k) * 0.8;
            }
        }
        let mut caught = false;
        for c in cars {
            let at = (c.place - self.origin).as_vec3() - c.speed * self.left; // cars are given at the end of the picture
            let d = self.x[j] - at;
            if d.x * d.x + d.z * d.z > (c.size.y * 0.5 + 1.8).powi(2) { continue; }
            let turn = Quat::from_rotation_y(c.heading);
            let l = turn.inverse() * d;
            for (mid, half) in c.boxes() {
                let p = l - mid;
                let o = half + r - p.abs();
                if o.min_element() <= 0.0 { continue; }
                if self.inside[j] {
                    caught = true;
                    let out = turn * Vec3::X * p.x.signum() * o.x.min(0.004);
                    self.x[j] += out;
                    self.was[j] += out;
                    break;
                }
                let (n, deep) = if o.y < o.x && o.y < o.z && p.y > 0.0 { (Vec3::Y, o.y) } else if o.x < o.z { (Vec3::X * p.x.signum(), o.x) } else { (Vec3::Z * p.z.signum(), o.z) };
                let n = turn * n;
                let v = (self.x[j] - self.was[j]) / H - Vec3::new(c.speed.x, 0.0, c.speed.z);
                let vn = -v.dot(n);
                if vn > 2.5 { self.knocks.push(Knock { head, speed: vn }); }
                self.x[j] += n * deep.min(0.05);
                // leaves with the car's own speed and a little rebound, and loses some sliding speed
                self.was[j] = self.x[j] - (v * 0.97 + n * vn.max(0.0) * 1.12 + Vec3::new(c.speed.x, 0.0, c.speed.z)) * H;
                break;
            }
        }
        self.inside[j] &= caught;
    }

    /// The shape of the body as a pose, for somebody who stands at `at` and faces `heading`
    pub fn pose(&self, rig: &Rig, at: DVec3, heading: f32, pose: &mut Pose, s: &mut Shape) {
        let back = Quat::from_rotation_y(-heading);
        let off = (at - self.origin).as_vec3();
        let x = self.x.map(|p| back * (p - off));
        let rest = &self.rest;
        rig.work_out(pose, s);
        let basis = |side: Vec3, up: Vec3| { let a = side.normalize_or(Vec3::X); let f = a.cross(up).normalize_or(Vec3::Z); Quat::from_mat3(&Mat3::from_cols(a, f.cross(a), f)) };
        let low = |o: &[Vec3; J]| basis(o[HIP] - o[HIP + 1], o[MID] - (o[HIP] + o[HIP + 1]) * 0.5);
        let high = |o: &[Vec3; J]| basis(o[SHOULDER] - o[SHOULDER + 1], o[NECK_] - o[MID]);
        let dp = low(&x) * low(rest).inverse();
        let dc = high(&x) * high(rest).inverse();
        rig.set(HIPS, dp, pose, s);
        rig.set(SPINE, dp.slerp(dc, 0.35), pose, s);
        rig.set(SPINE1, dp.slerp(dc, 0.8), pose, s);
        rig.set(SPINE2, dc, pose, s);
        let dh = Quat::from_rotation_arc((dc * (rest[HEAD_] - rest[NECK_])).normalize(), (x[HEAD_] - x[NECK_]).normalize_or(Vec3::Y)) * dc;
        rig.set(NECK, dc.slerp(dh, 0.5), pose, s);
        rig.set(HEAD, dh, pose, s);
        for i in 0..2 {
            pose.turn[of(CLAVICLE, i)] = Quat::IDENTITY;
            s.d[of(CLAVICLE, i)] = dc;
            let arm = (rest[ELBOW + i] - rest[SHOULDER + i]).cross(Vec3::Z);
            for (j, b, base, axis, relax) in [([SHOULDER, ELBOW, PALM], [UPPER_ARM, FOREARM, HAND], dc, arm, Quat::IDENTITY), ([HIP, KNEE, ANKLE], [THIGH, CALF, FOOT], dp, Vec3::X, Quat::from_rotation_x(0.45))] {
                let [r, m, e] = j.map(|k| k + i);
                let (a, c) = ((x[m] - x[r]).normalize_or(Vec3::NEG_Y), (x[e] - x[m]).normalize_or(Vec3::NEG_Y));
                let (a0, c0) = ((rest[m] - rest[r]).normalize(), (rest[e] - rest[m]).normalize());
                let ax = (axis - a0 * axis.dot(a0)).normalize_or(Vec3::X);
                let mut q = Quat::from_rotation_arc(base * a0, a) * base;
                let hinge = a.cross(c);
                let bent = hinge.length();
                if bent > 0.05 {
                    let hinge = hinge / bent;
                    let cur = q * ax;
                    if cur.dot(hinge) >= -0.6 { // little by little, or the foot would flip over
                        q = q.slerp(Quat::from_rotation_arc(cur, hinge) * q, ((bent - 0.05) / 0.3).min(1.0) * ss(-0.6, 0.2, cur.dot(hinge)));
                        q = Quat::from_rotation_arc((q * a0).normalize(), a) * q;
                    }
                }
                let ql = Quat::from_rotation_arc((q * c0).normalize(), c) * q;
                rig.set(of(b[0], i), q.normalize(), pose, s);
                rig.set(of(b[1], i), ql.normalize(), pose, s);
                rig.set(of(b[2], i), (ql * relax).normalize(), pose, s);
            }
            pose.turn[of(TOE, i)] = Quat::IDENTITY;
        }
        pose.hips = (x[HIP] + x[HIP + 1]) * 0.5 - dp * ((rest[HIP] + rest[HIP + 1]) * 0.5 - rig.rest[HIPS]);
        rig.work_out(pose, s);
    }
}
