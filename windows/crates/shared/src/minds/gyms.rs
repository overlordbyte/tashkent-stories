//! Where people practise: small, fast copies of three situations of the game, with the game's own numbers: walking and turning from people/body.rs,
//! driving from traffic.rs, blows from arms/. The same exercises train them beforehand (examples/train.rs) and while the game is played (`school`).

use super::net::{Rand, Sizes, forward};
use super::{lerp, wrap};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Skill { Walker, Driver, Fighter }
impl Skill {
    pub const ALL: [Skill; 3] = [Skill::Walker, Skill::Driver, Skill::Fighter];
    pub const fn sizes(self) -> Sizes { match self { Skill::Walker => [10, 14, 3], Skill::Driver => [12, 14, 1], Skill::Fighter => [12, 14, 3] } }
}

/// Something that went wrong in the game, as it was a moment before
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Lesson {
    /// Speed of the car, where the walker was in front of it and beside it, which way they faced, how fast they were, where the pavement was
    Walker { v: f32, along: f32, side: f32, h: f32, speed: f32, kerb: f32, mode: Car },
    Driver { limit: f32, speed: f32, gap: f32, lead: f32 },
    Fighter { habits: Habits, bat: bool },
}
impl Lesson { pub fn skill(&self) -> Skill { match self { Lesson::Walker { .. } => Skill::Walker, Lesson::Driver { .. } => Skill::Driver, Lesson::Fighter { .. } => Skill::Fighter } } }
/// What the car does. `Chase`: a driver who aims at people
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Car { Straight, Bend, Brake, Weave, Chase }

/// Who acts: a trained network, or the plain rule that the game had before
#[derive(Clone, Copy)]
pub enum Actor<'a> { Net(&'a [f32]), Rule }
/// `fail`: run over, a crash, a lost fight
#[derive(Clone, Copy, Debug, Default)]
pub struct Score { pub score: f32, pub fail: f32, pub good: f32 }

pub fn run(skill: Skill, act: Actor, r: &mut Rand, lesson: Option<&Lesson>) -> Score { match skill { Skill::Walker => walk(act, r, lesson), Skill::Driver => drive(act, r, lesson), Skill::Fighter => fight(act, r, lesson) } }
/// Average over n exercises; `share`: how many of them repeat real mistakes
pub fn test(skill: Skill, act: Actor, n: usize, seed: u32, lessons: &[Lesson], share: f32) -> Score {
    let mut sum = Score::default();
    for i in 0..n {
        let mut r = Rand::new(seed.wrapping_mul(7919).wrapping_add(i as u32 * 104_729));
        let l = (!lessons.is_empty() && (i as f32) < n as f32 * share).then(|| &lessons[i % lessons.len()]);
        let q = run(skill, act, &mut r, l);
        sum = Score { score: sum.score + q.score, fail: sum.fail + q.fail, good: sum.good + q.good };
    }
    let k = 1.0 / n as f32;
    Score { score: sum.score * k, fail: sum.fail * k, good: sum.good * k }
}

// ---------- on foot: a car is coming

/// Everything about a car that matters to somebody on foot
#[derive(Clone, Copy, Debug)]
pub struct Danger { /// the walker: x, z and speed
    pub at: [f32; 2], pub v: [f32; 2], /// the car: x, z, heading, speed, how fast it turns and speeds up, half its width
    pub car: [f32; 2], pub heading: f32, pub speed: f32, pub yaw: f32, pub accel: f32, pub half: f32, /// on which side of the car's way the pavement is, and how far
    pub kerb: f32, pub kerb_far: f32, pub courage: f32 }
pub fn see_car(d: &Danger) -> [f32; 10] {
    let (s, k) = d.heading.sin_cos();
    let (dx, dz) = (d.at[0] - d.car[0], d.at[1] - d.car[1]);
    let along = dx * s + dz * k;
    let t = (along / d.speed.max(2.0)).clamp(0.0, 3.0);
    let drift = 0.5 * d.yaw * d.speed * t * t; // where a bend carries the car
    // beside a wide bus one has to go further: it looks as if one were nearer to its middle
    let near = |v: f32| v - v.signum() * (d.half - 0.88).max(0.0).min(v.abs());
    let side = dx * k - dz * s;
    [(along / 20.0).clamp(-0.5, 2.0), (near(side) / 3.0).clamp(-1.5, 1.5), d.speed / 15.0, t / 1.5 - 1.0, (near(side - drift) / 3.0).clamp(-1.5, 1.5), ((d.v[0] * s + d.v[1] * k) / 6.0).clamp(-1.0, 1.0), ((d.v[0] * k - d.v[1] * s) / 6.0).clamp(-1.0, 1.0),
        (d.accel / 8.0).clamp(-1.0, 1.0), d.kerb * (1.3 - d.kerb_far / 5.0).clamp(0.2, 1.0), d.courage * 2.0 - 1.0]
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gait { Stand, Walk, Sprint }
/// The answer: a direction on the ground and how fast
pub fn step_aside(o: &[f32], heading: f32) -> ([f32; 2], Gait) {
    let l = o[0].hypot(o[1]).max(1e-6);
    let ((s, k), a, b) = (heading.sin_cos(), o[1] / l, o[0] / l);
    ([a * s + b * k, a * k - b * s], if o[2] < -0.4 { Gait::Stand } else if o[2] < 0.1 { Gait::Walk } else { Gait::Sprint })
}
/// What people did before: straight away from the car's line, always at full speed
fn walk_rule(x: &[f32], o: &mut [f32]) {
    let m = if x[1] == 0.0 { 0.01 } else { x[1] };
    o[0] = if m.abs() * 3.0 > 1.9 || x[0] * 20.0 > x[2] * 15.0 * 1.5 + 3.0 { 0.0 } else { m.signum() };
    o[1] = 0.0;
    o[2] = if o[0] != 0.0 { 1.0 } else { -1.0 };
}

fn walk(act: Actor, r: &mut Rand, lesson: Option<&Lesson>) -> Score {
    const DT: f32 = 1.0 / 30.0;
    let ss = |a: f32, b: f32, v: f32| { let t = ((v - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let (mut px, mut pz, mut h) = (0.0f32, 0.0f32, r.r() * TAU);
    let mut sp = if r.r() < 0.35 { 0.0 } else { r.between(0.7, 1.6) };
    let mut cv = r.between(4.0, 23.0);
    let kind = r.r();
    let mut mode = if kind < 0.34 { Car::Straight } else if kind < 0.52 { Car::Bend } else if kind < 0.68 { Car::Brake } else if kind < 0.8 { Car::Weave } else { Car::Chase };
    let (mut from, mut cx) = (cv * r.between(0.9, 2.5), r.between(-2.2, 2.2));
    let mut kerb = if r.r() < 0.5 { 1.0 } else { -1.0 };
    let (half, long) = if r.r() < 0.12 { (1.25, 5.2) } else { (0.88, 2.3) }; // now and then a bus or a lorry
    if let Some(&Lesson::Walker { v, along, side, h: face, speed, kerb: k, mode: m }) = lesson {
        from = (along * r.between(0.85, 1.2)).clamp(6.0, 40.0);
        cx = -(side + r.between(-0.4, 0.4));
        cv = v * r.between(0.9, 1.12);
        (h, sp, kerb, mode) = (face + r.between(-0.3, 0.3), speed, k, m);
    }
    let mut cz = -from;
    let kd = r.between(0.4, 4.4);
    let wall = kd + r.between(1.2, 5.2);
    let (courage, bend, late, gasp) = (r.r(), r.between(-0.8, 0.8), r.between(0.05, 0.35), r.r() * 0.2);
    let (mut ch, mut yaw, mut turn, mut accel) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let (mut go, mut want, mut next, mut cost, mut near, mut hit, mut t) = ([h.sin(), h.cos()], sp, late + gasp, 0.0, 9.0f32, 0.0, 0.0);
    while t < 5.0 {
        let lim = 7.0 / cv.max(6.0);
        let mut ca = 0.0;
        match mode {
            Car::Straight => {}
            Car::Bend => yaw = bend.clamp(-lim, lim),
            Car::Weave => yaw = (t * 3.0 + bend * 4.0).sin() * lim * 0.8,
            Car::Brake => if t > 0.4 + late { ca = -6.5; },
            Car::Chase => { yaw = (wrap((px - cx).atan2(pz - cz) - ch) * 3.0).clamp(-lim, lim); if t < 1.5 { ca = 1.5; } }
        }
        cv = (cv + ca * DT).max(0.0);
        ch += yaw * DT;
        cx += ch.sin() * cv * DT;
        cz += ch.cos() * cv * DT;
        if t >= next {
            next += r.between(0.09, 0.14);
            let x = see_car(&Danger { at: [px, pz], v: [h.sin() * sp, h.cos() * sp], car: [cx, cz], heading: ch, speed: cv, yaw, accel: ca, half, kerb, kerb_far: (kd - px * kerb).max(0.0), courage });
            let mut o = [0.0; 3];
            match act { Actor::Net(w) => forward(w, Skill::Walker.sizes(), &x, &mut o), Actor::Rule => walk_rule(&x, &mut o) }
            let (g, gait) = step_aside(&o, ch);
            go = g;
            want = match gait { Gait::Stand => 0.0, Gait::Walk => 1.4, Gait::Sprint => 6.0 };
        }
        // the same body as in Body::walk
        let diff = wrap(go[0].atan2(go[1]) - h);
        let most = lerp(3.8, 2.9, ss(1.0, 5.5, sp));
        let mut w = want;
        if diff.abs() > 1.9 && sp > 2.0 { w = 0.0; } else { w *= lerp(1.0, if sp < 0.6 { 0.25 } else { 0.55 }, ss(0.5, 1.6, diff.abs())); }
        if want > 0.0 { turn += ((diff * 7.0).clamp(-most, most) - turn) * (DT * 11.0f32).min(1.0); } else { turn = 0.0; }
        h = wrap(h + turn * DT);
        let rate = if w > sp { lerp(4.2, 2.3, ss(1.0, 5.0, sp)) } else { lerp(4.5, 6.5, ss(1.0, 5.0, sp)) };
        accel += (((w - sp) * 7.0).clamp(-rate, rate) - accel) * (DT * 14.0f32).min(1.0);
        sp = (sp + accel * DT).max(0.0);
        px += h.sin() * sp * DT;
        pz += h.cos() * sp * DT;
        if px * kerb > wall { px = wall * kerb; }
        cost += sp * DT * 0.02;
        let ((s, k), dx, dz) = (ch.sin_cos(), px - cx, pz - cz);
        let (along, side) = (dx * s + dz * k, dx * k - dz * s);
        let d = (along.abs() - long).max(0.0).hypot((side.abs() - half).max(0.0));
        near = near.min(d);
        if d < 0.27 { if cv > 3.05 { hit = cv; break; } cost += DT; }
        if along < -long - 1.7 || cv < 0.3 { break; }
        t += DT;
    }
    let run_over = hit > 0.0;
    Score { score: -(if run_over { 1.0 + hit / 12.0 } else { 0.35 * (0.8 - near).max(0.0) }) - cost - if run_over || px * kerb > kd { 0.0 } else { 0.06 }, fail: run_over as u8 as f32, good: (px * kerb > kd) as u8 as f32 }
}

// ---------- at the wheel: how hard to press which pedal

/// What a driver notices; mood and character are part of what drives them
#[derive(Clone, Copy, Debug, Default)]
pub struct Sight { pub speed: f32, pub limit: f32, /// how far the next one is, and how fast; None when the way is free
    pub lead: Option<(f32, f32)>, pub accel: f32, pub hurry: f32, pub care: f32, pub fear: f32, pub anger: f32 }
pub fn see_road(d: &Sight) -> [f32; 12] {
    let lead = d.lead.filter(|l| l.0 < 80.0);
    let (gap, u) = lead.unwrap_or((80.0, 0.0));
    let close = d.speed - u;
    let ttc = if lead.is_some() && close > 0.1 { gap.max(0.0) / close } else { 9.0 };
    let on = |a: f32, b: f32| if lead.is_some() { a } else { b };
    [d.speed / 15.0, (d.limit - d.speed) / 8.0, on(1.0 - (gap.clamp(0.0, 80.0) / 80.0).sqrt() * 2.0, -1.0), on((close / 10.0).clamp(-1.0, 2.0), -0.3), on(u / 15.0, 1.0), 1.0 - ttc.clamp(0.0, 6.0) / 3.0,
        on(((gap - 2.0) / (d.speed * 1.4).max(2.0) - 1.0).clamp(-1.0, 1.5), 1.5), d.accel / 6.0, d.hurry * 2.0 - 1.0, d.care * 2.0 - 1.0, d.fear * 2.0 - 1.0, d.anger * 2.0 - 1.0]
}
/// Metres a second, squared. `pull`: how strongly this car can pull away
pub fn pedal(o: f32, pull: f32) -> f32 { if o > 0.0 { o * pull } else { o * 8.2 } }
/// The traffic's own formula
fn drive_rule(x: &[f32]) -> f32 {
    let v = x[0] * 15.0;
    let (l, g, close, pull) = ((v + x[1] * 8.0).max(0.1), 80.0 * ((1.0 - x[2]) / 2.0).powi(2), x[3] * 10.0, 2.0);
    let s = 1.9 + (v * 1.3 + v * close / (2.0 * (pull * 2.4f32).sqrt())).max(0.0);
    let mut a = if v > l { ((l - v) * 2.2).max(-3.4) } else { pull * (1.0 - (v / l).powi(4)) };
    if x[2] > -1.0 { a = a.min(if g < 0.5 { -8.0 } else { pull * (1.0 - (s / g.max(0.05)).powi(2)) }); }
    if a > 0.0 { a / pull } else { (a / 8.2).max(-1.0) }
}

fn drive(act: Actor, r: &mut Rand, lesson: Option<&Lesson>) -> Score {
    const DT: f32 = 1.0 / 20.0;
    #[derive(PartialEq)]
    enum Plan { Cruise, Brake, Cut, Person(Option<f32>), Free }
    let (hurry, care) = (r.r(), r.r());
    let mut some = || if r.r() < 0.7 { 0.0 } else { r.r() };
    let (fear, anger) = (some(), some());
    let pull = r.between(1.3, 2.4);
    let mut limit = r.between(5.0, 20.0);
    let mut v = limit * r.r();
    let mut gap = Some(r.between(8.0, 68.0));
    let mut u = limit * r.r();
    let (mut a, mut want, mut plan, mut plan_t, mut score, mut crash) = (0.0f32, u, Plan::Cruise, r.between(1.0, 4.0), 0.0, 0.0);
    let mut told = None;
    if let Some(&Lesson::Driver { limit: l, speed, gap: g, lead }) = lesson { limit = l.max(6.0); v = speed * r.between(0.9, 1.1); gap = None; plan_t = r.between(0.5, 1.5); told = Some((g, lead)); }
    let (mut t, mut look, mut act0, mut dist) = (0.0, 0.0, 0.0, 0.0);
    while t < 26.0 {
        plan_t -= DT;
        if plan_t < 0.0 { // what happens in front: ordinary driving, sudden braking, somebody cutting in, a person on the road, nobody
            if let Some((g, lead)) = told.take() { gap = Some((g * r.between(0.85, 1.2)).max(4.0)); (u, want, plan, plan_t) = (lead, lead, Plan::Cruise, 3.0); }
            else {
                plan_t = r.between(1.5, 6.5);
                let what = r.r();
                let far = gap.unwrap_or(1e9);
                if let Plan::Person(kept) = plan { gap = kept; u = limit * r.r(); (want, plan) = (u, Plan::Cruise); }
                else if what < 0.42 { plan = Plan::Cruise; want = limit * r.between(0.3, 1.2); if far > 90.0 { gap = Some(r.between(45.0, 85.0)); u = want; } }
                else if what < 0.6 { (plan, want, plan_t) = (Plan::Brake, 0.0, r.between(2.0, 5.0)); }
                else if what < 0.74 { plan = Plan::Cut; let g = r.between(4.0, 14.0) + ((v - limit * 0.6).powi(2) / 14.0).max(0.0); if g < far { gap = Some(g); u = (limit * 0.45).max(v - r.r() * 3.0); want = u + r.r() * 3.0; } }
                else if what < 0.86 { let g = v * v / 13.0 + v * 0.35 + r.between(3.0, 17.0); if g < far { plan = Plan::Person(None); gap = Some(g); (u, want, plan_t) = (0.0, 0.0, r.between(2.0, 5.0)); } }
                else { (plan, gap, u, want) = (Plan::Free, None, 0.0, 0.0); }
            }
        }
        let au = if plan == Plan::Brake { -7.5 } else { ((want - u) * 1.5).clamp(-3.0, 2.0) };
        let u0 = u;
        u = (u + au * DT).max(0.0);
        if let Some(g) = &mut gap { *g += ((u0 + u) / 2.0 - v) * DT; }
        look -= DT;
        if look <= 0.0 {
            look = 0.1;
            let x = see_road(&Sight { speed: v, limit, lead: gap.map(|g| (g, u)), accel: a, hurry, care, fear, anger });
            let mut o = [0.0];
            match act { Actor::Net(w) => forward(w, Skill::Driver.sizes(), &x, &mut o), Actor::Rule => o[0] = drive_rule(&x) }
            act0 = pedal(o[0], pull);
        }
        a += (act0 - a) * (DT * if act0 < -3.0 { 14.0 } else { 6.0f32 }).min(1.0);
        v = (v + a * DT).max(0.0);
        dist += v * DT;
        let cap = limit * (0.86 + 0.24 * hurry + 0.1 * anger - 0.12 * fear);
        let room = 2.0 + v * (0.75 + 0.9 * care + 0.7 * fear - 0.35 * anger);
        let g = gap.unwrap_or(1e9);
        score += DT * ((0.7 + 0.6 * hurry) * (v / cap).min(1.0) - 3.2 * (v / cap - 1.0).max(0.0) - 0.018 * (1.5 - hurry * 0.7) * a * a - (0.9 + care) * (1.0 - g / room).clamp(0.0, 1.0) - if g < 1.2 { 1.5 } else { 0.0 });
        if g < 0.0 { crash = 1.0; score -= 14.0 + 1.5 * (v - u).max(0.0); break; }
        t += DT;
    }
    Score { score: score / 10.0, fail: crash, good: dist / 26.0 }
}

// ---------- a fist fight: footwork and timing

/// A fist lands when the other one is this close at the moment of the blow
pub const REACH: f32 = 1.3;
#[derive(Clone, Copy, Debug, Default)]
pub struct Boxer { pub health: f32, /// seconds until the next blow, and whether one is on its way
    pub cool: f32, pub swing: bool, pub down: bool }
/// `closing`: how fast the two come together; `reach`: the other one's
pub fn see_foe(me: &Boxer, foe: &Boxer, d: f32, closing: f32, reach: f32, temper: f32) -> [f32; 12] {
    let sign = |b: bool| if b { 1.0 } else { -1.0 };
    [(d / 1.5 - 1.0).clamp(-1.0, 2.0), (closing / 3.0).clamp(-1.0, 1.0), me.health / 50.0 - 1.0, foe.health / 50.0 - 1.0, 1.0, 1.0, me.cool.clamp(0.0, 0.8) * 2.0 - 0.8, foe.cool.clamp(0.0, 0.8) * 2.0 - 0.8, sign(foe.swing), ((d - reach) * 2.0).clamp(-1.0, 1.5), sign(foe.down), temper * 2.0 - 1.0]
}
/// How a person at the keyboard fights. In the game these numbers are measured from the real player
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Habits { pub rush: f32, pub rate: f32, pub back: f32, pub side: f32, pub range: f32 }
impl Default for Habits { fn default() -> Self { Habits { rush: 0.8, rate: 0.7, back: 0.15, side: 0.1, range: 1.15 } } }

fn fight(act: Actor, r: &mut Rand, lesson: Option<&Lesson>) -> Score {
    const DT: f32 = 1.0 / 30.0;
    #[derive(Clone, Copy, Default)]
    struct B { hp: f32, cool: f32, swing: f32, down: f32, v: f32, push: f32 }
    let temper = r.r();
    let (h, bat) = if let Some(&Lesson::Fighter { habits: q, bat }) = lesson { let mut k = |v: f32| v * r.between(0.85, 1.15); (Habits { rush: k(q.rush), rate: k(q.rate), back: k(q.back), side: k(q.side), range: k(q.range) }, bat) }
        else { (Habits { rush: r.between(0.3, 1.0), rate: if r.r() < 0.12 { 0.0 } else { r.between(0.15, 1.0) }, back: if r.r() < 0.5 { 0.0 } else { r.r() * 0.7 }, side: r.r() * 0.5, range: r.between(0.95, 1.4) }, r.r() < 0.12) };
    let reach = if bat { 1.7 } else { REACH };
    let mut me = B { hp: r.between(55.0, 100.0), cool: r.r() * 0.4, ..Default::default() };
    let mut foe = B { hp: 100.0, cool: r.r() * 0.4, ..Default::default() };
    let late = (r.between(0.1, 0.25) / DT).round() as usize;
    let mut seen: Vec<(f32, bool)> = Vec::new();
    let (mut d, mut t, mut look, mut go, mut round, mut punch, mut mood, mut mood_t) = (r.between(1.2, 3.7), 0.0, 0.0, 0.0f32, 0.0f32, false, 0, 0.0);
    let (mut dealt, mut taken, mut idle, mut blows, mut landed) = (0.0, 0.0, 0.0, 0, 0);
    while t < 20.0 {
        seen.push((foe.cool, foe.swing > 0.0));
        let s = seen[seen.len().saturating_sub(1 + late)];
        look -= DT;
        if look <= 0.0 {
            look = 0.1;
            let x = see_foe(&Boxer { health: me.hp, cool: me.cool.max(0.0), ..Default::default() }, &Boxer { health: foe.hp, cool: s.0.max(0.0), swing: s.1, down: foe.down > 0.0 }, d, me.v + foe.v, reach, temper);
            let mut o = [0.0; 3];
            match act { Actor::Net(w) => forward(w, Skill::Fighter.sizes(), &x, &mut o), Actor::Rule => { o[0] = if d > 0.98 { 1.0 } else { 0.0 }; o[2] = if d < 1.2 && r.r() < 0.09 { 1.0 } else { -1.0 }; } }
            (go, round, punch) = (o[0], o[1], o[2] > 0.0);
        }
        mood_t -= DT;
        if mood_t <= 0.0 { mood_t = r.between(0.25, 0.85); mood = if r.r() < h.back { -1 } else if r.r() < h.rush { 1 } else { 0 }; }
        let foe_go = if mood > 0 { if d > h.range { 1.0 } else { 0.0 } } else { mood as f32 };
        for (q, w) in [(&mut me, go), (&mut foe, foe_go)] {
            q.cool -= DT;
            if q.down > 0.0 { q.down -= DT; q.v = 0.0; } else { q.v += (if w > 0.0 { w * 2.7 } else { w * 1.8 } - q.v).clamp(-4.6 * DT, 4.2 * DT); }
            if q.push > 0.0 { d += q.push * DT; q.push = (q.push - DT * 3.0).max(0.0); }
        }
        d = (d - (me.v + foe.v) * DT).max(0.55);
        if d <= 0.56 { (me.v, foe.v) = (me.v.min(0.0), foe.v.min(0.0)); }
        let slip = round.abs() * 0.12; // walking round somebody makes blows miss a little more often
        let strike = |t: &mut B, r: &mut Rand, reach: f32, bat: bool| -> f32 {
            if d >= reach { return 0.0; }
            let k = if bat { 34.0 } else { 11.0 } * if r.r() < 0.55 { 1.25 } else { 1.0 } * r.between(0.85, 1.15);
            let weak = t.hp < 45.0 && r.r() < 0.45;
            t.hp -= k;
            t.push = if bat { 2.4 } else if weak { 2.3 } else { 0.92 };
            if bat || weak { (t.down, t.swing) = (2.6, 0.0); }
            k
        };
        if me.swing > 0.0 { me.swing -= DT; if me.swing <= 0.0 { let k = strike(&mut foe, r, REACH, false); dealt += k; landed += (k > 0.0) as i32; } }
        if foe.swing > 0.0 { foe.swing -= DT; if foe.swing <= 0.0 && r.r() > slip { taken += strike(&mut me, r, reach, bat); } }
        let swing = |q: &mut B, rate: f32| { let len = 1.0 / rate; (q.cool, q.swing) = (len * 0.92, len * if rate < 2.0 { 0.46 } else { 0.36 }); };
        if punch && me.cool <= 0.0 && me.down <= 0.0 && me.swing <= 0.0 { swing(&mut me, 2.1); blows += 1; }
        if foe.cool <= 0.0 && foe.down <= 0.0 && foe.swing <= 0.0 && d < reach + 0.35 && r.r() < h.rate * DT * 9.0 { swing(&mut foe, if bat { 1.2 } else { 2.1 }); }
        idle += if d > 2.0 { DT } else if d < 0.78 { DT * 0.8 } else { 0.0 }; // nose to nose looks wrong and leaves no room to swing
        if me.hp <= 0.0 || foe.hp <= 0.0 { break; }
        t += DT;
    }
    let (won, lost) = ((foe.hp <= 0.0) as u8 as f32, (me.hp <= 0.0) as u8 as f32);
    Score { score: (dealt * (0.75 + 0.5 * temper) - taken * (1.25 - 0.5 * temper) + 25.0 * (won - lost) - idle * (1.5 + 2.0 * temper) - (blows - landed) as f32 * 0.35) / 50.0, fail: lost, good: won }
}
