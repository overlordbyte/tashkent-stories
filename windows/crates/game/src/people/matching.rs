//! Motion matching: of all recorded moments of walking, running, starting, stopping and turning, the one is played whose feet stand most like now
//! and whose way goes on most like the wanted one. Looked for anew several times a second; between two moments the body glides over (`Glide`).

use super::motion::{Clip, ClipId, Motion, N, Pose, bone::{side as of, *}, lerp, turn_of};
use super::moves::{Gait, Gaits};
use super::rig::{Rig, Shape};
use bevy::prelude::*;

/// Numbers that describe a moment: place and speed of both feet, speed of the hips, the way ahead and where the body will face
pub const WIDE: usize = 27;
pub type Moment = [f32; WIDE];
const FPS: f32 = 30.0;
/// The way ahead is compared after so many pictures of the recording
pub const AHEAD: [usize; 3] = [10, 20, 30];
/// What is how important: feet, their speed, the hips, the way, the facing
const WEIGHT: [(usize, f32); 5] = [(6, 0.9), (6, 0.8), (3, 1.0), (6, 1.25), (6, 1.1)];
/// Recordings are looked through in boxes of so many moments
const BOX: usize = 16;

/// A recording as it is searched: perhaps mirrored, faster or with longer strides
#[derive(Clone, Copy)]
pub struct Take { pub clip: ClipId, pub mirror: bool, /// times as fast, and strides so many times as long
    pub rate: f32, pub stretch: f32, first: usize, n: usize, /// 0: everybody's, else one of the ways of walking
    style: u8, bias: f32, /// Straight on at one speed, made from the walking recordings
    pub steady: bool }

/// Of one moment: the root's speed (ahead, to the left) and turning, and which feet carry
#[derive(Clone, Copy, Default)]
struct Root { at: Vec2, yaw: f32 }

pub struct Track { roots: Vec<Root>, down: Vec<u8> }

/// A recorded jump: when it leaves the ground and comes down
#[derive(Clone, Copy)]
pub struct Leap { pub take: Take, pub up: f32, pub down: f32, pub kind: LeapKind }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum LeapKind { Run, Stand, Drop }

pub struct Book { pub leaps: Vec<Leap>, tracks: Vec<Option<Track>>, takes: [Vec<Take>; 2], moments: Vec<Moment>, boxes: Vec<(Moment, Moment)>, mid: Moment, scale: Moment }

/// Where in the recordings somebody is
#[derive(Clone, Copy)]
pub struct Spot { pub take: u16, pub f: f32 }

fn spin(v: Vec2, a: f32) -> Vec2 { let (s, c) = a.sin_cos(); Vec2::new(v.x * c + v.y * s, v.y * c - v.x * s) } // x and z turned round y

impl Book {
    /// `lib`: the ways of walking of men and women
    pub fn new(m: &mut Motion, rig: &Rig, gaits: &Gaits) -> Book {
        let mut b = Book { leaps: Vec::new(), tracks: Vec::new(), takes: [Vec::new(), Vec::new()], moments: Vec::new(), boxes: Vec::new(), mid: [0.0; WIDE], scale: [1.0; WIDE] };
        // the recordings of single movements
        let list: Vec<ClipId> = (0..m.clips.len()).filter(|c| !m.clips[*c].tags.is_empty() && !m.clips[*c].down.is_empty()).collect();
        for c in list {
            let clip = &m.clips[c];
            if clip.cyclic { continue; }
            let has = |t: &str| clip.tags.iter().any(|x| x == t);
            if let Some([up, down]) = clip.air {
                if clip.both { continue; } // comes down on both feet, but wants to run on
                if ["over", "far", "stop"].into_iter().any(|t| has(t) && !has("run")) || has("stop") { continue; }
                if has("small") { continue; }
                let kind = if has("run") { LeapKind::Run } else if has("drop") { LeapKind::Drop } else { LeapKind::Stand };
                b.track(m, c, clip.down.clone());
                for mirror in [false, true] { b.leaps.push(Leap { take: Take { clip: c, mirror, rate: 1.0, stretch: 1.0, first: 0, n: 0, style: 0, bias: 0.0, steady: false }, up, down, kind }); }
                continue;
            }
            if ["roll", "stairs", "climb", "over", "getup", "stumble"].into_iter().any(|t| has(t)) { continue; }
            let (sex, run, side) = (clip.sex, has("run") || has("sprint"), has("side") || has("back"));
            let turns = !side && (has("curve") || has("corner"));
            let down = clip.down.clone();
            b.track(m, c, down);
            let mut ways = vec![(1.0, 1.0)];
            if run { ways.extend([(1.1, 1.13), (1.22, 1.3), (1.38, 1.52)]); if has("stop") || has("pivot") || has("corner") { ways.push((1.5, 1.85)); } } else if turns || has("stop") { ways.push((1.12, 1.12)); }
            for sex in [0, 1].into_iter().filter(|s| sex.is_none_or(|x| x == *s)) {
                for mirror in [false, true] { for (rate, stretch) in &ways {
                    let bias = 0.5 + 4.0 * (stretch - 1.0) + if side { 0.6 } else { 0.0 };
                    b.take(m, rig, sex, Take { clip: c, mirror, rate: *rate, stretch: *stretch, first: 0, n: 0, style: 0, bias, steady: false });
                } }
            }
        }
        // steady walking and running at many speeds
        for sex in 0..2 {
            for (style, own) in gaits.walks[sex].iter().enumerate() {
                let mut g = gaits.gaits[sex];
                g[own.0] = own.1;
                for s in [0.45, 0.7, 0.95, 1.2, 1.4, 1.65, 1.95, 2.3] { b.steady(m, rig, gaits, &g, sex, s, style as u8 + 1); }
            }
            for s in [2.7, 3.05, 3.5, 4.1, 4.7, 5.3, 6.0, 6.7, 7.4, 8.0] { b.steady(m, rig, gaits, &gaits.gaits[sex], sex, s, 0); }
        }
        b.finish();
        b
    }

    /// Recordings of standing still, so that a stop ends there
    fn track(&mut self, m: &Motion, c: ClipId, down: Vec<u8>) {
        let clip = &m.clips[c];
        let n = clip.frames;
        let hips: Vec<Vec2> = clip.hips.iter().map(|h| Vec2::new(h.x, h.z)).collect();
        // which way the body faces: hips and chest together
        let mut face = Vec::with_capacity(n);
        let mut p = Pose::default();
        for i in 0..n {
            m.frame(c, i as f32, 1.0, &mut p, false);
            let q = p.turn[HIPS];
            let chest = q * p.turn[SPINE] * p.turn[SPINE1] * p.turn[SPINE2];
            let d = (q * Vec3::Z).with_y(0.0).normalize_or_zero() + (chest * Vec3::Z).with_y(0.0).normalize_or_zero();
            let mut a = d.x.atan2(d.z);
            if let Some(l) = face.last() { a = l + turn_of(a - l); }
            face.push(a);
        }
        let ends = |v: &dyn Fn(usize) -> Vec2, i: i64| -> Vec2 { // beyond its ends a recording goes on as it began or ended
            let k = 6.min(n - 1);
            if i < 0 { v(0) + (v(k) - v(0)) / k as f32 * i as f32 } else if i as usize >= n { v(n - 1) + (v(n - 1) - v(n - 1 - k)) / k as f32 * (i as usize + 1 - n) as f32 } else { v(i as usize) }
        };
        let calm = |v: &dyn Fn(usize) -> Vec2, wide: f32| -> Vec<Vec2> { (0..n as i64).map(|i| { let r = (wide * 2.6) as i64; let (mut s, mut w) = (Vec2::ZERO, 0.0); for k in -r..=r { let g = (-(k * k) as f32 / (2.0 * wide * wide)).exp(); s += ends(v, i + k) * g; w += g; } s / w }).collect() };
        let at = calm(&|i| hips[i], 3.6);
        let yaw = calm(&|i| Vec2::new(face[i], 0.0), 4.5);
        if self.tracks.len() <= c { self.tracks.resize_with(c + 1, || None); }
        self.tracks[c] = Some(Track { roots: at.into_iter().zip(yaw).map(|(at, y)| Root { at, yaw: y.x }).collect(), down });
    }

    fn steady(&mut self, m: &mut Motion, rig: &Rig, lib: &Gaits, g: &[Gait; 5], sex: usize, s: f32, style: u8) {
        const LEN: usize = 100;
        let (mut hips, mut turns, mut down) = (Vec::new(), Vec::new(), Vec::new());
        let mut p = Pose::default();
        let mut phase = 0.0;
        for i in 0..LEN {
            let (blend, len) = lib.gait(m, g, s, phase, 1.0, &mut p);
            hips.push(p.hips + Vec3::Z * (s * i as f32 / FPS));
            turns.extend(p.turn.map(|q| Vec4::from(q).to_array().map(|v| (v * 32767.0).round() as i16)));
            down.push((0..2).map(|k| (lib.carries(blend, k, phase.rem_euclid(1.0)) as u8) << k).sum());
            phase += s / FPS / len;
        }
        let c = m.add(Clip { frames: LEN, length: (LEN - 1) as f32 / FPS, fps: FPS, speed: s, strides: 0.0, phase: 0.0, hips, turns, tags: Vec::new(), cyclic: false, sex: Some(sex), down: down.clone(), air: None, both: false });
        self.track(m, c, down);
        // straight on: neither the smoothing nor a sway of the shoulders bends the way
        for (i, r) in self.tracks[c].as_mut().unwrap().roots.iter_mut().enumerate() { *r = Root { at: Vec2::new(0.0, s * i as f32 / FPS), yaw: 0.0 }; }
        self.take(m, rig, sex, Take { clip: c, mirror: false, rate: 1.0, stretch: 1.0, first: 0, n: 0, style, bias: 0.0, steady: true });
    }

    /// Root at a moment, also beyond the end
    fn root(&self, t: &Take, f: f32) -> Root {
        let r = &self.tracks[t.clip].as_ref().unwrap().roots;
        let n = r.len();
        let f = f * 1.0;
        let i = (f.max(0.0) as usize).min(n - 2);
        let u = f - i as f32;
        let (a, b) = (r[i], r[i + 1]);
        let mut o = if f <= (n - 1) as f32 { Root { at: a.at.lerp(b.at, u), yaw: lerp(a.yaw, b.yaw, u) } } else {
            let k = 6;
            let over = f - (n - 1) as f32;
            let (e, s) = (r[n - 1], r[n - 1 - k]);
            Root { at: e.at + (e.at - s.at) / k as f32 * over, yaw: e.yaw + (e.yaw - s.yaw) / k as f32 * over * (1.0 - over / 90.0).max(0.4) }
        };
        if t.mirror { (o.at.x, o.yaw) = (-o.at.x, -o.yaw); }
        o
    }

    /// The pose of a moment in the space of its root
    pub fn pose(&self, m: &Motion, t: &Take, f: f32, scale: f32, out: &mut Pose) {
        m.frame(t.clip, f, scale, out, t.mirror);
        let r = self.root(t, f.clamp(0.0, (m.clips[t.clip].frames - 1) as f32));
        let q = Quat::from_rotation_y(-r.yaw);
        out.hips = q * (out.hips - Vec3::new(r.at.x, 0.0, r.at.y) * scale);
        out.turn[HIPS] = q * out.turn[HIPS];
    }

    /// How the root moves at a moment, in its own space a second: to the left and ahead, and turning
    pub fn drift(&self, t: &Take, f: f32) -> (Vec2, f32) {
        let (a, b) = (self.root(t, f - 0.5), self.root(t, f + 0.5));
        let k = FPS * t.rate;
        (spin(b.at - a.at, -(a.yaw + b.yaw) / 2.0) * k * t.stretch, (b.yaw - a.yaw) * k)
    }

    pub fn down(&self, t: &Take, f: f32, s: usize) -> bool {
        let d = &self.tracks[t.clip].as_ref().unwrap().down;
        d[(f.round().max(0.0) as usize).min(d.len() - 1)] >> if t.mirror { 1 - s } else { s } & 1 != 0
    }

    fn take(&mut self, m: &Motion, rig: &Rig, sex: usize, mut t: Take) {
        let n = m.clips[t.clip].frames;
        let last = if t.steady { n - 34 } else { n - 8 }; // the very end is only ever played to
        let (mut p, mut s) = (Pose::default(), Shape::default());
        let mut feet: Vec<[Vec3; 3]> = Vec::with_capacity(n);
        for i in 0..n {
            self.pose(m, &t, i as f32, 1.0, &mut p);
            rig.work_out(&p, &mut s);
            let way = self.drift(&t, i as f32).0.normalize_or_zero();
            let far = |v: Vec3| { let d = Vec2::new(v.x - p.hips.x, v.z - p.hips.z).dot(way) * (t.stretch - 1.0); v + Vec3::new(way.x, 0.0, way.y) * d };
            feet.push([far(s.p[FOOT]), far(s.p[of(FOOT, 1)]), p.hips]);
        }
        t.first = self.moments.len();
        t.n = last;
        let k = FPS * t.rate;
        for i in 0..last {
            let (a, b) = (i.max(1) - 1, (i + 1).min(n - 1));
            let (v, w) = self.drift(&t, i as f32);
            // speeds as seen from outside, in the space of the root
            let speed = |j: usize| { let d = (feet[b][j] - feet[a][j]) * k / (b - a) as f32; let at = feet[i][j]; d + Vec3::new(v.x, 0.0, v.y) + Vec3::Y.cross(at) * w };
            let r = self.root(&t, i as f32);
            let mut q = [0.0; WIDE];
            for j in 0..2 { q[j * 3..j * 3 + 3].copy_from_slice(&feet[i][j].to_array()); q[6 + j * 3..9 + j * 3].copy_from_slice(&speed(j).to_array()); }
            q[12..15].copy_from_slice(&speed(2).to_array());
            for (j, a) in AHEAD.iter().enumerate() {
                let e = self.root(&t, i as f32 + *a as f32 * t.rate);
                let d = spin(e.at - r.at, -r.yaw) * t.stretch;
                q[15 + j * 2..17 + j * 2].copy_from_slice(&d.to_array());
                let y = e.yaw - r.yaw;
                q[21 + j * 2..23 + j * 2].copy_from_slice(&[y.sin(), y.cos()]);
            }
            self.moments.push(q);
        }
        self.takes[sex].push(t);
    }

    fn finish(&mut self) {
        let n = self.moments.len() as f32;
        for k in 0..WIDE { self.mid[k] = self.moments.iter().map(|m| m[k]).sum::<f32>() / n; }
        let mut at = 0;
        for (wide, weight) in WEIGHT { // a group of numbers keeps its proportions
            let e = (at..at + wide).map(|k| self.moments.iter().map(|m| (m[k] - self.mid[k]).powi(2)).sum::<f32>() / n).sum::<f32>() / wide as f32;
            for k in at..at + wide { self.scale[k] = weight / e.sqrt().max(1e-3); }
            at += wide;
        }
        // later parts of the way matter less exactly
        for (k, w) in [(15, 1.6), (16, 1.6), (17, 1.15), (18, 1.15), (19, 0.8), (20, 0.8)] { self.scale[k] *= w; }
        for q in &mut self.moments { for k in 0..WIDE { q[k] = (q[k] - self.mid[k]) * self.scale[k]; } }
        self.boxes = self.moments.chunks(BOX).map(|c| { let (mut lo, mut hi) = (c[0], c[0]); for q in c { for k in 0..WIDE { lo[k] = lo[k].min(q[k]); hi[k] = hi[k].max(q[k]); } } (lo, hi) }).collect();
    }

    /// The numbers of a moment as they were before they were made comparable
    pub fn moment(&self, sex: usize, s: &Spot) -> Moment {
        let t = self.at(sex, s);
        let m = &self.moments[t.first + (s.f.round() as usize).min(t.n - 1)];
        std::array::from_fn(|k| m[k] / self.scale[k] + self.mid[k])
    }
    pub fn size(&self) -> (usize, usize) { (self.takes[0].len() + self.takes[1].len(), self.moments.len()) }
    pub fn at(&self, sex: usize, s: &Spot) -> &Take { &self.takes[sex][s.take as usize] }
    pub fn frames(&self, t: &Take) -> f32 { (self.tracks[t.clip].as_ref().unwrap().roots.len() - 1) as f32 }

    /// `steady`: only walking straight on at one speed.
    /// The best moment for `q`. `now`: where the person is; going on there costs a little less than a jump
    pub fn find(&self, sex: usize, q: &Moment, style: u8, now: Option<Spot>, steady: bool) -> (Spot, f32) {
        let mut v = [0.0; WIDE];
        for k in 0..WIDE { v[k] = (q[k] - self.mid[k]) * self.scale[k]; }
        let cost = |m: &Moment| { let mut c = 0.0; for k in 0..WIDE { let d = v[k] - m[k]; c += d * d; } c };
        let (mut best, mut low) = (Spot { take: 0, f: 0.0 }, f32::MAX);
        if let Some(s) = now.filter(|s| !steady || self.at(sex, s).steady) {
            let t = self.at(sex, &s);
            let i = s.f.round() as usize;
            if i < t.n { (best, low) = (s, cost(&self.moments[t.first + i]) + t.bias - 0.35); }
        }
        for (k, t) in self.takes[sex].iter().enumerate() {
            if t.style != 0 && t.style != style || steady && !t.steady || t.bias >= low { continue; }
            let (mut i, end) = (t.first, t.first + t.n);
            while i < end {
                let b = i / BOX;
                let stop = ((b + 1) * BOX).min(end);
                let (lo, hi) = &self.boxes[b];
                let mut c = t.bias;
                for k in 0..WIDE { let d = (lo[k] - v[k]).max(v[k] - hi[k]).max(0.0); c += d * d; }
                if c < low {
                    for (j, m) in self.moments[i..stop].iter().enumerate() {
                        let c = cost(m) + t.bias;
                        if c < low { low = c; best = Spot { take: k as u16, f: (i + j - t.first) as f32 }; }
                    }
                }
                i = stop;
            }
        }
        (best, low)
    }
}

/// What is left of the movement before: the difference to the new one, which dies away together with its speed
#[derive(Clone)]
pub struct Glide { turn: [Vec3; N], turn_v: [Vec3; N], hips: Vec3, hips_v: Vec3, slow: [f32; N], on: bool, half: f32 }
impl Default for Glide { fn default() -> Self { Glide { turn: [Vec3::ZERO; N], turn_v: [Vec3::ZERO; N], hips: Vec3::ZERO, hips_v: Vec3::ZERO, slow: [1.0; N], on: false, half: 0.1 } } }

pub fn between(a: Quat, b: Quat) -> Vec3 { let d = a * b.inverse(); (if d.w < 0.0 { -d } else { d }).to_scaled_axis() }
/// Springs back to nothing without swinging; `half`: seconds until half is gone
fn die(x: &mut Vec3, v: &mut Vec3, half: f32, dt: f32) {
    let y = 2.0 * std::f32::consts::LN_2 / half;
    let j = *v + *x * y;
    let e = (-y * dt).exp();
    *x = e * (*x + j * dt);
    *v = e * (*v - j * y * dt);
}

impl Glide {
    /// `was`, `before`: the last two poses as they were shown, `h` seconds apart; `to`, `next`: the first two of the new movement, `k` seconds apart
    pub fn cut(&mut self, was: &Pose, before: &Pose, h: f32, to: &Pose, next: &Pose, k: f32, half: f32) {
        for b in 0..N {
            self.turn[b] = between(was.turn[b], to.turn[b]);
            self.turn_v[b] = ((if h > 0.0 { between(was.turn[b], before.turn[b]) / h } else { Vec3::ZERO }) - if k > 0.0 { between(next.turn[b], to.turn[b]) / k } else { Vec3::ZERO }).clamp_length_max(12.0);
            // a limb that has far to go takes longer, or it would set off with a jerk
            let y = 2.0 * std::f32::consts::LN_2 / half;
            self.slow[b] = ((self.turn[b] * y * y + self.turn_v[b] * 2.0 * y).length() / 150.0).sqrt().clamp(1.0, 1.6);
        }
        self.hips = was.hips - to.hips;
        self.hips_v = ((if h > 0.0 { (was.hips - before.hips) / h } else { Vec3::ZERO }) - if k > 0.0 { (next.hips - to.hips) / k } else { Vec3::ZERO }).clamp_length_max(9.0);
        (self.on, self.half) = (true, half);
    }
    pub fn stop(&mut self) { self.on = false; }
    pub fn runs(&self) -> bool { self.on }
    pub fn apply(&mut self, dt: f32, p: &mut Pose) {
        if !self.on { return; }
        let mut most = 0.0f32;
        for b in 0..N {
            die(&mut self.turn[b], &mut self.turn_v[b], self.half * self.slow[b], dt);
            p.turn[b] = Quat::from_scaled_axis(self.turn[b]) * p.turn[b];
            most = most.max(self.turn[b].abs().max_element() + self.turn_v[b].abs().max_element() * 0.05);
        }
        die(&mut self.hips, &mut self.hips_v, self.half, dt);
        p.hips += self.hips;
        if most + self.hips.abs().max_element() * 5.0 + self.hips_v.abs().max_element() < 0.002 { self.on = false; }
    }
}

/// The phase of the breath and so on are the body's; this only is the way of one person through the recordings
#[derive(Clone)]
pub struct Walker { pub spot: Spot, pub wait: f32, pub cost: f32, pub found: u32 }
impl Default for Walker { fn default() -> Self { Walker { spot: Spot { take: 0, f: 0.0 }, wait: 0.0, cost: 0.0, found: 0 } } }
