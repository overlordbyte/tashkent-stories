//! At the low table of a choyxona: legs crossed, green tea and osh, after `table.js` of the browser game. Whoever has died wakes up here.

use super::swim::Limb;
use super::*;

/// What the right hand does: when, where it is from the shoulder, how far the body leans ahead, whether it holds the piyola, how far that is tilted
type Beat = (f32, Vec3, f32, bool, f32);
const REST: Vec3 = Vec3::new(-0.13, -0.36, 0.24);
const CUP: Vec3 = Vec3::new(-0.13, -0.25, 0.42);
const CHEST: Vec3 = Vec3::new(0.02, -0.2, 0.27);
const MOUTH: Vec3 = Vec3::new(0.05, 0.03, 0.25);
const OSH: Vec3 = Vec3::new(0.1, -0.2, 0.46);
const DRINK: [Beat; 12] = [(0.0, REST, 0.05, false, 0.0), (0.7, CUP, 0.16, false, 0.0), (1.0, CUP, 0.16, true, 0.0), (1.7, CHEST, 0.04, true, 0.0), (3.0, CHEST, 0.02, true, 0.0), (3.8, MOUTH, 0.05, true, 0.25), (4.2, MOUTH, 0.0, true, 0.75), (5.4, MOUTH, -0.03, true, 0.95), (5.8, MOUTH, 0.02, true, 0.2), (6.6, CHEST, 0.03, true, 0.0), (8.6, CUP, 0.16, true, 0.0), (9.6, REST, 0.05, false, 0.0)];
const EAT: [Beat; 6] = [(0.0, REST, 0.05, false, 0.0), (0.9, OSH, 0.42, false, 0.0), (1.6, OSH, 0.45, false, 0.0), (2.5, MOUTH, 0.18, false, 0.0), (2.8, MOUTH, 0.18, false, 0.0), (6.2, REST, 0.05, false, 0.0)];
/// Seconds of one round: tea, then osh twice
const ROUND: f32 = 9.6 + 2.0 * 6.2;
/// Seconds to get up
const UP: f32 = 1.1;

#[derive(Default)]
pub struct Table { /// how long already, and since when somebody gets up
    t: f32, up: Option<f32>, lean: f32, /// the piyola while it is in the hand: how far it is tilted
    pub cup: Option<f32> }

impl Body {
    pub fn sit_at_table(&mut self, at: DVec3, heading: f32) {
        self.stand(at, heading);
        self.begin(Mode::Table, 0.01);
        self.table = Table::default();
    }
    pub(super) fn supper(&mut self, dt: f32, want: &Want) {
        let mut s = std::mem::take(&mut self.table);
        s.t += dt;
        if !self.swim.told && s.up.is_none() && s.t > 1.0 && (want.go.length() > 0.3 || want.jump) { s.up = Some(0.0); }
        if let Some(u) = &mut s.up { *u += dt; }
        let up = s.up.map_or(0.0, |u| ss(0.0, 1.0, u / UP));
        // which movement, and how far it is
        let t = s.t % ROUND;
        let (beats, t): (&[Beat], f32) = if t < 9.6 { (&DRINK, t) } else { (&EAT, (t - 9.6) % 6.2) };
        let i = beats.iter().rposition(|b| b.0 <= t).unwrap_or(0).min(beats.len() - 2);
        let (a, b) = (beats[i], beats[i + 1]);
        let k = ss(0.0, 1.0, (t - a.0) / (b.0 - a.0));
        let mix = |x: f32, y: f32| x + (y - x) * k;
        s.cup = (a.3 && up == 0.0).then(|| mix(a.4, b.4));
        s.lean += (mix(a.2, b.2) - s.lean) * (dt * 7.0).min(1.0);
        let hand = a.1.lerp(b.1, k) + Vec3::Y * (PI * k).sin() * (a.1.distance(b.1) * 0.16).min(0.08);
        let chew = if beats.len() == EAT.len() && t > 2.7 { (t * 9.0).sin() * 0.014 * (1.0 - ss(5.0, 6.2, t)) } else { 0.0 };
        let down = if beats.len() == EAT.len() { 0.2 * ss(0.0, 0.6, t) * (1.0 - ss(1.9, 2.4, t)) } else { 0.0 };
        let breath = (self.breath * TAU).sin() * 0.012;

        let hands: [Limb; 2] = [(Vec3::new(0.13, -0.36, 0.24), Vec3::new(0.7, -0.5, -0.5)), (hand, Vec3::new(-0.75, -0.75, -0.15))];
        let feet: [Limb; 2] = [(Vec3::new(-0.2, -0.05, 0.2), Vec3::new(1.0, 0.24, 0.42)), (Vec3::new(0.2, -0.04, 0.31), Vec3::new(-1.0, 0.24, 0.42))];
        let mut p = self.figure(Vec3::Y * 0.145 * self.rig.size, rx(-0.1 + s.lean * 0.35), 0.26 + s.lean * 0.67 - breath, rx(0.08 - s.lean * 0.3 + chew + down), hands, feet, 0.6);
        if up > 0.0 {
            let mut idle = Pose::default();
            self.lib.motion.sample(self.idle, 0.0, self.rig.scale, &mut idle, false, false);
            p.blend(&idle, up);
        }
        self.pose = p;
        self.root = (self.place, ry(self.heading));
        self.settle(dt);
        let done = s.up.is_some_and(|u| u >= UP);
        self.table = s;
        if done { self.on_feet(); }
    }
    pub fn gets_up(&self) -> bool { self.table.up.is_some() }
}
