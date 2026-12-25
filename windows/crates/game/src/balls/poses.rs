//! How a body kicks, throws and keeps the goal, laid over the walking and breathing of `people/body.rs`: a table of moments, smooth between them.
//! The same numbers as public/city/balls/poses.js. The person's own space: metres, up is y, ahead is z, x is to the left.

use super::rules::Guess;
use crate::people::motion::{Pose, bone::*, lerp, ss};
use crate::people::rig::{Rig, Shape};
use bevy::prelude::*;

/// A smooth way through the rows of a table, the first column is the time
pub fn along<const N: usize>(table: &[[f32; N]], t: f32) -> [f32; N] {
    let n = table.len();
    if t <= table[0][0] { return table[0]; }
    if t >= table[n - 1][0] { return table[n - 1]; }
    let i = table.windows(2).position(|w| t <= w[1][0]).unwrap_or(n - 2);
    let (a, b, z, y) = (table[i], table[i + 1], table[i.saturating_sub(1)], table[(i + 2).min(n - 1)]);
    let h = b[0] - a[0];
    let u = (t - a[0]) / h;
    std::array::from_fn(|k| {
        let m0 = if i > 0 { (b[k] - z[k]) / (b[0] - z[0]) * h } else { 0.0 };
        let m1 = if i + 2 < n { (y[k] - a[k]) / (y[0] - a[0]) * h } else { 0.0 };
        let w = u * u;
        let q = w * u;
        (2.0 * q - 3.0 * w + 1.0) * a[k] + (q - 2.0 * w + u) * m0 + (3.0 * w - 2.0 * q) * b[k] + (q - w) * m1
    })
}
/// The kick: seconds since the button was let go; hips x y z; left foot x y z; right foot x y z; right toes down; body forward, to the left; left hand x y z, right hand x y z from the neck; how much the hands do it
pub const KICK: [[f32; 20]; 11] = [
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.3, -0.5, 0.05, -0.3, -0.5, 0.05, 0.0],
    [0.16, 0.0, -0.03, 0.18, 0.0, 0.09, 0.4, 0.0, 0.09, -0.02, 0.4, 0.05, -0.2, 0.45, -0.22, 0.25, -0.36, -0.36, -0.2, 0.7],
    [0.27, 0.03, -0.07, 0.4, 0.02, 0.0, 0.62, -0.02, 0.36, -0.06, 0.95, -0.02, -0.34, 0.55, -0.1, 0.2, -0.38, -0.3, -0.3, 1.0],
    [0.36, 0.03, -0.05, 0.54, 0.02, 0.0, 0.62, 0.01, 0.05, 0.88, 0.6, 0.1, 0.1, 0.5, -0.12, -0.05, -0.36, -0.28, 0.05, 1.0],
    [0.5, 0.03, 0.0, 0.64, 0.02, 0.0, 0.62, 0.1, 0.55, 1.22, 0.25, 0.02, 0.3, 0.42, -0.25, -0.2, -0.3, -0.12, 0.32, 1.0],
    [0.74, 0.02, -0.02, 0.6, 0.02, 0.0, 0.62, 0.02, 0.16, 0.92, 0.1, 0.03, 0.1, 0.34, -0.42, 0.0, -0.32, -0.36, 0.14, 0.7],
    [0.96, 0.0, -0.02, 0.58, 0.02, 0.0, 0.62, 0.0, 0.0, 0.62, 0.0, 0.02, 0.0, 0.3, -0.5, 0.05, -0.3, -0.5, 0.05, 0.3],
    [1.2, 0.0, -0.02, 0.36, 0.01, 0.07, 0.3, 0.0, 0.0, 0.62, 0.0, 0.02, 0.0, 0.3, -0.5, 0.05, -0.3, -0.5, 0.05, 0.0],
    [1.42, 0.0, -0.02, 0.16, 0.0, 0.0, 0.0, 0.0, 0.02, 0.54, 0.1, 0.0, 0.0, 0.3, -0.5, 0.05, -0.3, -0.5, 0.05, 0.0],
    [1.6, 0.0, -0.01, 0.03, 0.0, 0.0, 0.0, 0.0, 0.07, 0.24, 0.0, 0.0, 0.0, 0.3, -0.5, 0.05, -0.3, -0.5, 0.05, 0.0],
    [1.8, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.3, -0.5, 0.05, -0.3, -0.5, 0.05, 0.0],
];
/// The foot meets the ball
pub const TOUCH: f32 = 0.36;
/// The throw: seconds since the button was let go; hips; heels up; body forward; between the hands: up and ahead of the neck; half the width between them
const THROW: [[f32; 7]; 5] = [[0.0, -0.1, 0.0, 0.1, 0.16, 0.27, 0.125], [0.13, 0.03, 0.07, -0.02, 0.6, 0.2, 0.125], [0.3, 0.02, 0.06, 0.0, 0.62, 0.32, 0.2], [0.5, 0.0, 0.01, 0.02, 0.4, 0.36, 0.22], [0.8, 0.0, 0.0, 0.0, -0.2, 0.3, 0.2]];
/// The ball leaves the hands
pub const LEAVE: f32 = 0.13;

/// The keeper in the air. `u`: how stretched, `down`: seconds since he was, `back`: how far he is up again, `shift`: how much of the way his feet have been moved after him
#[derive(Clone, Copy, Debug)]
pub struct Dive { pub guess: Guess, pub u: f32, pub down: f32, pub back: f32, pub shift: f32 }
/// What a body does in these games. `kick`, `throws`: seconds since it began; `hold`: ball in the hands, 0 to 1; `load`: bent before the throw; `ready`, `sway`: the keeper waits and gives himself away
#[derive(Clone, Copy, Debug, Default)]
pub struct Play { pub kick: Option<f32>, pub throws: Option<f32>, pub hold: f32, pub load: f32, pub ready: f32, pub sway: f32, pub dive: Option<Dive>, /// where the ball between the hands is, in the person's own space
    pub ball: Vec3 }

const LEG: [usize; 3] = [THIGH, CALF, FOOT];
const ARM: [usize; 3] = [UPPER_ARM, FOREARM, HAND];
struct Limbs<'a> { rig: &'a Rig, pose: &'a mut Pose, s: &'a mut Shape }
impl Limbs<'_> {
    fn spine(&mut self, q: impl Fn(f32) -> Quat, a: f32) { for b in [SPINE, SPINE1, SPINE2] { self.pose.add(b, q(a / 3.0)); } }
    fn work(&mut self) { self.rig.work_out(self.pose, self.s); }
    fn foot(&mut self, n: usize, to: Vec3, toes: f32) {
        self.rig.reach(LEG.map(|b| side(b, n)), to, Vec3::new(if n == 0 { 0.12 } else { -0.12 }, 0.0, 1.0), 1.0, self.pose, self.s);
        if toes != 0.0 { let i = side(FOOT, n); self.rig.set(i, Quat::from_rotation_x(toes) * self.s.d[i], self.pose, self.s); self.work(); }
    }
    fn hand(&mut self, n: usize, to: Vec3, w: f32, pole: Option<Vec3>) { self.rig.reach(ARM.map(|b| side(b, n)), to, pole.unwrap_or(Vec3::new(if n == 0 { 0.6 } else { -0.6 }, -0.7, -0.3)), w, self.pose, self.s); }
    fn feet(&self) -> [Vec3; 2] { [self.s.p[FOOT], self.s.p[side(FOOT, 1)]] }
}

impl Play {
    pub fn layer(&mut self, rig: &Rig, pose: &mut Pose, s: &mut Shape) {
        let mut l = Limbs { rig, pose, s };
        if let Some(t) = self.kick { kick(&mut l, t); }
        if self.hold > 0.001 { self.ball = hold(&mut l, ss(0.0, 1.0, self.hold), self.load, self.throws); }
        if self.ready > 0.001 { keep(&mut l, ss(0.0, 1.0, self.ready), self.sway, self.dive); }
    }
}

fn kick(l: &mut Limbs, t: f32) {
    let k = along(&KICK, t);
    let [fl, fr] = l.feet();
    l.pose.hips += Vec3::new(k[1], k[2], k[3]);
    l.spine(Quat::from_rotation_x, k[11]);
    l.spine(Quat::from_rotation_y, k[12]);
    l.pose.add(NECK, Quat::from_rotation_y(-k[12] * 0.7));
    l.pose.add(NECK, Quat::from_rotation_x(0.12 * k[18].min(1.0)));
    l.work();
    l.foot(0, Vec3::new(fl.x + k[4], fl.y + k[5].max(0.0), fl.z + k[6]), 0.0);
    l.foot(1, Vec3::new(fr.x + k[7], fr.y + k[8].max(0.0), fr.z + k[9]), k[10]);
    let (n, h) = (l.s.p[NECK], k[19].clamp(0.0, 1.0));
    l.hand(0, n + Vec3::new(k[13], k[14], k[15]), h, None);
    l.hand(1, n + Vec3::new(k[16], k[17], k[18]), h, None);
}

/// `up`: how much the hands are at the ball. Gives the place of the ball
fn hold(l: &mut Limbs, up: f32, load: f32, t: Option<f32>) -> Vec3 {
    let k = t.map_or([0.0, -0.1 * load, 0.0, 0.02 + 0.08 * load, lerp(-0.2, 0.16, load), lerp(0.33, 0.27, load), 0.125], |t| along(&THROW, t));
    let feet = l.feet();
    l.pose.hips.y += k[1] * up;
    l.pose.hips.z -= 0.05 * load * up;
    l.spine(Quat::from_rotation_x, k[3] * up);
    l.work();
    for (n, f) in feet.into_iter().enumerate() { l.foot(n, f + Vec3::Y * k[2] * up, k[2] * 6.0 * up); }
    let neck = l.s.p[NECK];
    for (n, m) in [(0, 1.0), (1, -1.0)] {
        l.hand(n, neck + Vec3::new(m * k[6], k[4] - 0.03, k[5] - 0.07), up, Some(Vec3::new(m * 0.9, -0.6, 0.1)));
        let i = side(HAND, n);
        let q = l.s.d[i].slerp(l.s.d[side(FOREARM, n)], up * 0.8);
        l.rig.set(i, q, l.pose, l.s);
    }
    l.work();
    (l.s.p[MIDDLE] + l.s.p[side(MIDDLE, 1)]) * 0.5
}

fn keep(l: &mut Limbs, ready: f32, sway: f32, d: Option<Dive>) {
    let [fl, fr] = l.feet();
    let (u, g, far, high) = d.map_or((0.0, 0.0, 0.0, 0.0), |d| (d.u, d.guess.side as f32, d.guess.far as f32, d.guess.high as f32));
    let w1 = d.map_or(1.0, |d| 1.0 - ss(0.0, 1.0, d.back));
    let wide = 0.13 * ready * w1;
    l.pose.hips.y -= 0.13 * ready * (1.0 - u * g.abs());
    l.pose.hips.x += sway * 0.2 * ready;
    l.spine(Quat::from_rotation_x, 0.3 * ready * (1.0 - u));
    l.pose.add(NECK, Quat::from_rotation_x(-0.2 * ready * (1.0 - u)));
    l.spine(Quat::from_rotation_z, -sway * 0.22 * ready);
    let hips = l.pose.hips;
    if let Some(d) = d.filter(|_| g != 0.0) { // through the air: from the middle to the hands, then down on the ground
        let down = 4.9 * d.down * d.down;
        let (mx, my) = (g * far * 0.42 * u - d.shift, (lerp(hips.y, high * 0.75, u) - down).max(0.2));
        let (hx, hy) = (g * far * u - d.shift, (lerp(1.25, high, u) - down).max(0.12));
        let roll = (hx - mx).atan2((hy - my).max(0.02)) * ss(0.0, 0.6, u) * w1;
        l.pose.hips = Vec3::new(lerp(hips.x, mx, u * w1), lerp(hips.y, my, (u * 1.5).min(1.0) * w1), hips.z);
        l.pose.add(HIPS, Quat::from_rotation_z(-roll));
        l.work();
        let ((ax, ay), fly, h) = (roll.sin_cos(), ss(0.25, 0.75, u) * w1, l.pose.hips);
        for (n, f, m) in [(0, fl, 1.0), (1, fr, -1.0)] {
            let to = Vec3::new(h.x - ax * 0.8 + ay * m * 0.13, (h.y - ay * 0.8 - ax * m * 0.13).max(0.09), h.z + if m == g { 0.16 } else { -0.12 });
            l.foot(n, Vec3::new(f.x + m * wide, f.y, f.z).lerp(to, fly), 0.5 * fly);
        }
        let k = ss(0.0, 0.45, u) * w1;
        for (n, m) in [(0, 1.0), (1, -1.0)] { l.hand(n, Vec3::new(hx + ay * m * 0.12, (hy - ax * m * 0.1).max(0.08), 0.16), k, Some(Vec3::new(m * 0.4, 0.2, -0.8))); }
        return;
    }
    l.work();
    l.foot(0, fl + Vec3::X * wide, 0.0);
    l.foot(1, fr - Vec3::X * wide, 0.0);
    let (neck, up) = (l.s.p[NECK], if d.is_some() { ss(0.0, 0.5, u) * w1 } else { 0.0 });
    for (n, m) in [(0, 1.0), (1, -1.0)] {
        let more = if sway * m > 0.0 { 0.16 * sway.abs() } else { 0.0 };
        l.hand(n, neck + Vec3::new(m * lerp(0.42 + more, 0.14, up), lerp(-0.3 + more, 0.02, up), lerp(0.3, 0.42, up)), ready, Some(Vec3::new(m * 0.8, -0.7, -0.2)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn poses_begin_and_end_at_rest() {
        assert!(KICK[0][1..13].iter().chain(&KICK[10][1..13]).all(|v| *v == 0.0) && KICK[0][19] == 0.0 && KICK[10][19] == 0.0);
        assert!((along(&KICK, 0.36)[9] - 0.88).abs() < 1e-5);
        for i in 0..1800 { let (a, b) = (along(&KICK, i as f32 * 0.001), along(&KICK, i as f32 * 0.001 + 0.001)); assert!((1..20).all(|k| (a[k] - b[k]).abs() < 0.03), "no jump at {i}"); }
    }
}
