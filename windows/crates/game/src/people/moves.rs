//! What is worked out once from the recordings, for everybody: when each foot carries weight, and how to run faster than anybody ran in them.

use super::matching::Book;
use super::motion::{ClipId, Motion, N, Pose, bone::{side as of, *}, lerp, ss, turn_of};
use super::rig::{Rig, Shape};
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug)]
pub struct Gait { pub clip: ClipId, pub speed: f32 }

/// Of one way of walking. `stance`: from which part of the stride and for how long the left and the right foot carry weight
pub struct Facts { pub stance: [[f32; 2]; 2], middle: [Quat; N], lift: [f32; 40] }

pub struct Library {
    pub motion: Motion, pub ways: Gaits, /// starts, stops, turns and all steady walking, to be searched
    pub book: Book, pub idle: [ClipId; 2], pub breaks: [ClipId; 5], pub sit: ClipId, pub ups: [ClipId; 4], pub phones: Vec<ClipId>,
    /// What men and women do while they stand: talking, listening, alone, with a telephone
    pub acts: [Acts; 2],
}
/// Walking and running straight on
pub struct Gaits { facts: HashMap<ClipId, Facts>, pub gaits: [[Gait; 5]; 2],
    /// Ways of walking of men and women in the street: which gait it stands for, and the recording
    pub walks: [Vec<(usize, Gait)>; 2] }
pub struct Acts { pub talk: [ClipId; 2], pub listen: ClipId, pub alone: Vec<(ClipId, bool)>, pub phone: [ClipId; 2],
    /// Of two who talk: what the one who speaks does and what the other one does, in an ordinary, a merry and an angry talk
    pub says: [Vec<ClipId>; 3], pub hears: [Vec<ClipId>; 3], pub bye: ClipId }

const REF: f32 = 0.16;
/// Longer strides, higher knees and stronger arms, not just quicker feet
pub struct More;
impl More { pub fn reach(s: f32) -> f32 { 1.0 + 0.05 * ss(3.2, 4.8, s) + 0.11 * ss(5.4, 8.2, s) } }

/// Swings a joint further away from the middle of its swing
fn more(q: &mut Quat, mid: Quat, k: f32) {
    let d = mid.inverse() * *q;
    let d = if d.w < 0.0 { -d } else { d };
    let t = d.w.min(1.0).acos();
    let n = t.sin();
    if n < 1e-4 { return; }
    let f = (t * (1.0 + k)).sin() / n;
    *q = (mid * Quat::from_xyzw(d.x * f, d.y * f, d.z * f, (t * (1.0 + k)).cos())).normalize();
}
fn legs(p: &mut Pose, mid: impl Fn(usize) -> Quat, k: f32) {
    for s in 0..2 { for (b, w) in [(THIGH, 1.1), (CALF, 0.6)] { let b = of(b, s); more(&mut p.turn[b], mid(b), k * w); } }
}

impl Library {
    /// `rig`: anybody of the usual build
    pub fn new(mut motion: Motion, rig: &Rig) -> Library {
        let g = |v: [(&str, f32); 5]| v.map(|(n, speed)| Gait { clip: motion.id(n), speed });
        let gaits = [g([("walkSlow", 0.82), ("walk", 1.4), ("jog", 2.41), ("run", 3.07), ("sprint", 5.84)]), g([("fWalkSlow", 0.89), ("fWalk", 1.29), ("fJog", 2.27), ("fRun", 3.16), ("fSprint", 5.38)])];
        let w = |v: &[(usize, &str, f32)]| v.iter().map(|(i, n, speed)| (*i, Gait { clip: motion.id(n), speed: *speed })).collect::<Vec<_>>();
        let walks = [w(&[(1, "walk", 1.4), (1, "walkN2", 1.35), (1, "walkN3", 1.4), (1, "walkCool", 1.05), (0, "walkStroll", 0.69), (1, "walkFast2", 2.0)]), w(&[(1, "fWalk", 1.29), (1, "fWalkN1", 1.21), (1, "fWalkN2", 1.32), (1, "fWalkCool", 0.95), (0, "fWalkStroll", 0.85), (1, "fWalkSure", 1.15)])];
        let id = |n: &str| motion.id(n);
        let ids = |v: &[&str]| v.iter().map(|n| id(n)).collect::<Vec<_>>();
        let acts = [
            Acts { talk: [id("talk"), id("talk2")], listen: id("listen"), alone: vec![(id("wait"), false), (id("wait"), false), (id("scratch"), true), (id("stretch"), true), (id("shakeLeg"), true), (id("yawn1"), true), (id("cough2"), true), (id("look1"), true), (id("think1"), true), (id("nervous1"), true), (id("dust1"), true)], phone: [id("phone"), id("text")],
                says: [ids(&["talk", "talk2", "talkOpen", "talkRelaxed", "pointRight", "pointLeft", "shrug1", "think1"]), ids(&["talkExcited", "talk2", "talkOpen", "laughLow", "laughLoud", "clap1"]), ids(&["quarrel1", "quarrel2", "angry1", "deny2"])],
                hears: [ids(&["listen", "listen3", "listen3", "agree1", "agree2", "deny1", "shrug1"]), ids(&["laughLow", "laughLoud", "listen3", "agree1"]), ids(&["deny1", "deny2", "listen", "angry1", "shrug1"])], bye: id("wave1") },
            Acts { talk: [id("fTalk"), id("fTalk2")], listen: id("fListen"), alone: vec![(id("fWait"), false), (id("fWait"), false), (id("fLook"), true), (id("fHair"), true), (id("fLook2"), true), (id("fCough1"), true), (id("fThink1"), true), (id("fNervous1"), true)], phone: [id("fPhone"), id("fText")],
                says: [ids(&["fTalk", "fTalk2", "fTalkOpen", "fTalkRelaxed", "fPointRight", "fPointLeft", "fShrug1", "fThink1"]), ids(&["fTalkExcited", "fTalk2", "fTalkOpen", "fLaughLoud", "fCheer1"]), ids(&["fQuarrel1", "fQuarrel2", "fDeny2"])],
                hears: [ids(&["fListen", "fListen2", "fListen2", "fAgree1", "fAgree2", "fDeny1", "fShrug1"]), ids(&["fLaughLoud", "fListen2", "fAgree1", "fAgree2"]), ids(&["fDeny1", "fDeny2", "fListen", "fShrug1"])], bye: id("fWave1") },
        ];
        let facts = motion.walks().map(|c| (c, facts(&motion, rig, c))).collect();
        let phones = acts.iter().flat_map(|a| a.phone).collect();
        let (idle, breaks, sit, ups) = ([id("idle"), id("fIdle")], [id("look"), id("idle2"), id("look1"), id("dust1"), id("think1")], id("sit"), ["upBack2", "upSide2", "upProne3", "upProne"].map(id));
        let ways = Gaits { facts, gaits, walks };
        let book = Book::new(&mut motion, rig, &ways);
        Library { ways, book, idle, breaks, sit, ups, phones, acts, motion }
    }
}

impl Gaits {
    /// Behind a weapon nobody jogs: a quick walk, one foot always on the ground
    pub fn armed(&self, g: &[Gait; 5]) -> [Gait; 3] {
        let quick = self.walks[0].iter().map(|w| w.1).find(|w| w.speed > 1.9);
        [g[0], g[1], quick.unwrap_or(g[2])]
    }

    /// The pose of a stride at a speed, `phase` in strides. Gives between which gaits it is, and the length of the stride
    pub fn gait(&self, m: &Motion, g: &[Gait], s: f32, phase: f32, scale: f32, out: &mut Pose) -> ((ClipId, ClipId, f32), f32) {
        let mut i = 0;
        while i + 2 < g.len() && s > g[i + 1].speed { i += 1; }
        let u = ((s - g[i].speed) / (g[i + 1].speed - g[i].speed)).clamp(0.0, 1.0);
        let (a, b) = (g[i].clip, g[i + 1].clip);
        let ph = phase.rem_euclid(1.0);
        m.stride(a, ph, scale, out);
        if u > 0.0 { let mut p = Pose::default(); m.stride(b, ph, scale, &mut p); out.blend(&p, u); }
        if s > 3.15 { self.stronger(out, (a, b, u), s, ph, scale); }
        ((a, b, u), lerp(m.stride_length(a, scale), m.stride_length(b, scale), u) * More::reach(s))
    }

    pub fn facts(&self, c: ClipId) -> &Facts { &self.facts[&c] }

    /// Is the foot down at this part of the stride, between two gaits?
    pub fn carries(&self, (a, b, u): (ClipId, ClipId, f32), s: usize, phase: f32) -> bool {
        let (a, b) = (self.facts(a).stance[s], self.facts(b).stance[s]);
        let from = a[0] + turn_of((b[0] - a[0]) * TAU) / TAU * u;
        (phase - from).rem_euclid(1.0) < lerp(a[1], b[1], u)
    }

    pub fn stronger(&self, p: &mut Pose, (a, b, u): (ClipId, ClipId, f32), s: f32, phase: f32, scale: f32) {
        let (a, b) = (self.facts(a), self.facts(b));
        let leg = More::reach(s) - 1.0;
        let arm = 0.35 * ss(3.2, 4.8, s) * (1.0 - 0.6 * ss(5.0, 6.5, s)) + 0.12 * ss(6.0, 8.2, s);
        let mid = |k: usize| a.middle[k].slerp(b.middle[k], u);
        legs(p, mid, leg);
        for s in 0..2 { for (b, w) in [(UPPER_ARM, 1.0), (FOREARM, 0.7)] { let b = of(b, s); more(&mut p.turn[b], mid(b), arm * w); } }
        for b in [SPINE1, SPINE2] { more(&mut p.turn[b], mid(b), arm * 0.3); }
        let x = phase * 40.0;
        let (i, f) = (x as usize % 40, x.fract());
        let at = |r: &[f32; 40]| lerp(r[i], r[(i + 1) % 40], f);
        p.hips.y += lerp(at(&a.lift), at(&b.lift), u) * leg / REF * scale;
    }
}

fn facts(m: &Motion, rig: &Rig, c: ClipId) -> Facts {
    let scale = rig.scale;
    let (mut p, mut s) = (Pose::default(), Shape::default());
    // stance: the foot is low and moves back as fast as the body moves ahead
    const K: usize = 48;
    let clip = &m.clips[c];
    let v = clip.speed * scale;
    let h = m.stride_length(c, scale) / v / K as f32;
    let f: Vec<[[Vec3; 2]; 2]> = (0..=K).map(|i| { m.stride(c, i as f32 / K as f32, scale, &mut p); rig.work_out(&p, &mut s); [0, 1].map(|k| [s.p[of(TOE, k)], s.p[of(FOOT, k)]]) }).collect();
    let stance = [0, 1].map(|k| {
        let low = |j: usize| f.iter().map(|f| f[k][j].y).fold(9.0, f32::min);
        let (lt, la) = (low(0), low(1));
        let on: Vec<bool> = (0..K).map(|i| { let (a, b) = (f[i][k], f[i + 1][k]); let slow = |j: usize| ((b[j].z - a[j].z) / h + v).abs() < 0.3 * v + 0.12; a[0].y < lt + 0.03 && slow(0) || a[1].y < la + 0.025 && slow(1) }).collect();
        let (mut best, mut at) = (0, 0);
        for i in 0..K { let mut n = 0; while n < K && (on[(i + n) % K] || on[(i + n + 1) % K]) { n += 1; } if n > best { (best, at) = (n, i); } }
        [at as f32 / K as f32, best as f32 / K as f32]
    });
    // the middle of every joint's swing
    let mut sum = [Vec4::ZERO; N];
    for i in 0..24 { m.stride(c, i as f32 / 24.0, scale, &mut p); for (e, q) in sum.iter_mut().zip(&p.turn) { let q = Vec4::from(*q); *e += if e.dot(q) < 0.0 { -q } else { q }; } }
    let middle = sum.map(|e| Quat::from_vec4(e.normalize()));
    // how much the body has to rise or sink for legs that swing further; smooth, and exact where a foot carries weight
    let mut lowest = |p: &Pose| { rig.work_out(p, &mut s); [FOOT, TOE, FOOT + 23, TOE + 23].iter().map(|b| s.p[*b].y - m.rest[*b].y * scale).fold(9.0, f32::min) };
    let raw: Vec<[f32; 2]> = (0..40).map(|i| { m.stride(c, i as f32 / 40.0, scale, &mut p); let was = lowest(&p); legs(&mut p, |b| middle[b], REF); [was - lowest(&p), 0.04 + 1.0 - ss(0.02, 0.07, was)] }).collect();
    let lift = std::array::from_fn(|i| { let (mut v, mut w) = (0.0, 0.0); for k in 0..13 { let d = k as f32 - 6.0; let [x, y] = raw[(i + 34 + k) % 40]; let g = (-d * d / 5.0).exp() * y; v += x * g; w += g; } v / w / scale });
    Facts { stance, middle, lift }
}
