//! The skeleton of one person: how a pose becomes places and turns of the bones, and how hands and feet reach for something.

use super::motion::{Motion, N, NO_PARENT, Pose, bone::*};
use bevy::prelude::*;

/// The bones of a person of their own size, in the person's own space: metres, feet on the ground, facing +Z
#[derive(Clone)]
pub struct Rig {
    parent: [usize; N],
    /// From the parent's joint to this one, in the recording's rest pose
    off: [Vec3; N],
    /// From the model's rest limb to the recording's: one may stand with arms out, the other with arms down
    align: [Quat; N],
    /// Joints in the recording's rest pose
    pub rest: [Vec3; N],
    /// Height of the hips compared to the recording's person
    pub scale: f32,
    /// Size compared to the model
    pub size: f32,
}

/// A pose worked out: turn and place of every bone in the person's own space
#[derive(Clone)]
pub struct Shape { pub d: [Quat; N], pub p: [Vec3; N] }
impl Default for Shape { fn default() -> Self { Shape { d: [Quat::IDENTITY; N], p: [Vec3::ZERO; N] } } }

impl Rig {
    /// `model`: the joints of the model at 1.78 m
    pub fn new(motion: &Motion, model: &[Vec3; N], size: f32) -> Rig {
        let rest = &motion.rest;
        let model = model.map(|p| p * size);
        let mut align = [Quat::IDENTITY; N];
        for s in 0..2 {
            for (a, b) in [(UPPER_ARM, FOREARM), (FOREARM, HAND), (HAND, MIDDLE), (THIGH, CALF), (CALF, FOOT)] {
                let (i, j) = (side(a, s), side(b, s));
                align[i] = Quat::from_rotation_arc((model[j] - model[i]).normalize(), (rest[j] - rest[i]).normalize());
            }
            for f in THUMB..THUMB + 15 { align[side(f, s)] = align[side(HAND, s)]; }
        }
        let mut off = [Vec3::ZERO; N];
        let mut stand = [Vec3::ZERO; N];
        for k in 0..N {
            let p = motion.parent[k];
            (off[k], stand[k]) = if p == NO_PARENT { (model[k], model[k]) } else { let o = align[p] * (model[k] - model[p]); (o, stand[p] + o) };
        }
        Rig { parent: motion.parent, off, align, rest: stand, scale: model[HIPS].y / rest[HIPS].y, size }
    }

    pub fn work_out(&self, pose: &Pose, out: &mut Shape) {
        for k in 0..N {
            let p = self.parent[k];
            if p == NO_PARENT { (out.d[k], out.p[k]) = (pose.turn[k], pose.hips); }
            else { (out.d[k], out.p[k]) = (out.d[p] * pose.turn[k], out.p[p] + out.d[p] * self.off[k]); }
        }
    }

    /// Gives a bone a turn in the person's space; the pose stays the only truth
    pub fn set(&self, k: usize, q: Quat, pose: &mut Pose, s: &mut Shape) {
        let p = self.parent[k];
        pose.turn[k] = if p == NO_PARENT { q } else { s.d[p].inverse() * q };
        s.d[k] = q;
    }

    /// Two bones reach for a point. `pole`: the way the knee or elbow points
    pub fn reach(&self, [u, l, e]: [usize; 3], target: Vec3, pole: Vec3, w: f32, pose: &mut Pose, s: &mut Shape) {
        if w <= 0.0 { return; }
        let (a, l1, l2) = (s.p[u], self.off[l].length(), self.off[e].length());
        let t = s.p[e].lerp(target, w);
        let far = (t - a).length();
        if far < 1e-4 { return; }
        let dir = (t - a) / far;
        // a limb never quite stretches: near its full length the knee would snap to and fro
        let (full, soft) = ((l1 + l2) * 0.9985, (l1 + l2) * 0.02);
        let d = if far > full - soft { full - soft * (-(far - full + soft) / soft).exp() } else { far.max((l1 - l2).abs() + 0.02) };
        let ca = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0);
        let sa = (1.0 - ca * ca).sqrt();
        let cur = (s.p[l] - a).normalize_or(Vec3::NEG_Y);
        let po = cur * (0.5 * (1.0 - w)) + pole * (w + 1e-3);
        let po = po - dir * po.dot(dir);
        if po.length_squared() < 1e-8 { return; }
        let knee = a + dir * (ca * l1) + po.normalize() * (sa * l1);
        let end = a + dir * d;
        let q = Quat::from_rotation_arc(cur, (knee - a).normalize()) * s.d[u];
        let lower = s.d[u].inverse() * s.d[l]; // the lower bone as it was, seen from the upper one
        let ql = Quat::from_rotation_arc((q * lower * self.off[e]).normalize(), (end - knee).normalize()) * q * lower;
        let keep = s.d[e];
        self.set(u, q.normalize(), pose, s);
        self.set(l, ql.normalize(), pose, s);
        self.set(e, keep, pose, s);
        self.work_out(pose, s);
    }

    /// Where a bone of the drawn model goes, for the graphics card
    pub fn joint(&self, k: usize, s: &Shape) -> Transform { Transform { translation: s.p[k], rotation: s.d[k] * self.align[k], scale: Vec3::splat(self.size) } }
}
