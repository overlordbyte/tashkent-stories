//! What the ambulance adds to a person: kneeling beside somebody and working on them, carrying a case, pushing a stretcher, lying on one, and coming round.

use super::*;

/// What a medic does with the hands
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Task { #[default] None, /// kneels and looks after somebody
    Tend, /// kneels and presses the chest
    Press, /// both hands on the bar of the stretcher
    Push }

/// Carried by everybody of the ambulance; the others on the network are told of it by one number
#[derive(Clone, Debug, Default)]
pub struct Care { pub task: Task, /// has the case along
    pub case: bool, down: f32, push: f32, press: f32, clock: f32, /// where the case is in the person's own space, and whether it stands on the ground
    pub at: Vec3 }

/// Where the case stands beside a kneeling medic
const PUT: Vec3 = Vec3::new(0.52, 0.315, 0.16);
/// From the medic to the middle of the stretcher
pub const REACH: f32 = 1.42;

impl Care {
    /// 0 to 1: how much of a stretcher there is to see
    pub fn rolls(&self) -> bool { self.push > 0.05 }

    pub(super) fn layer(&mut self, dt: f32, speed: f32, rig: &Rig, pose: &mut Pose, s: &mut Shape) {
        self.clock += dt;
        let (c, z) = (self.clock, rig.size);
        let goes = |v: &mut f32, on: bool, rate: f32| *v = (*v + if on { dt } else { -dt } * rate).clamp(0.0, 1.0);
        goes(&mut self.down, matches!(self.task, Task::Tend | Task::Press) && speed < 0.4, 1.25);
        goes(&mut self.push, self.task == Task::Push, 3.0);
        goes(&mut self.press, self.task == Task::Press && self.down > 0.95, 2.0);
        let hand = |s: usize| [UPPER_ARM, FOREARM, HAND].map(|b| of(b, s));
        let curl = |pose: &mut Pose, h: usize, by: f32| { let k = if h == 0 { 1.0 } else { -1.0 }; for f in [INDEX, MIDDLE, MIDDLE + 3, MIDDLE + 6] { for i in 0..3 { pose.add(of(f + i, h), Quat::from_rotation_z(-k * by)); } } };
        if self.down > 0.001 {
            let w = ss(0.0, 1.0, self.down);
            // thirty presses, two breaths long pause: 1.8 a second
            let beat = if c % 12.0 < 9.5 { self.press * (0.5 - 0.5 * (c * 1.8 * TAU).cos()) } else { 0.0 };
            let stand = pose.hips;
            let hips = Vec3::new(0.0, 0.47 * z, -0.1);
            pose.hips = stand.lerp(hips, w) + Vec3::Z * (0.16 * (w * PI).sin());
            pose.turn[HIPS] = pose.turn[HIPS].slerp(rx(0.42 + 0.03 * beat), w);
            let bend = 0.2 + 0.1 * self.press + 0.035 * beat + 0.02 * (c * 0.7).sin();
            for b in [SPINE, SPINE1, SPINE2] { pose.turn[b] = pose.turn[b].slerp(rx(bend), w); }
            let look = 0.16 * (c * 0.53).sin() * (1.0 - self.press);
            pose.turn[NECK] = pose.turn[NECK].slerp(rx(0.05) * ry(look), w);
            pose.turn[HEAD] = pose.turn[HEAD].slerp(rx(0.12) * ry(look), w);
            rig.work_out(pose, s);
            for k in 0..2 { // on both knees, toes behind
                let x = if k == 0 { 0.13 } else { -0.13 };
                rig.reach([THIGH, CALF, FOOT].map(|b| of(b, k)), Vec3::new(x, 0.1, -0.33) * z, Vec3::new(x * 0.6, -0.5, 1.0), w, pose, s);
                let q = s.d[of(FOOT, k)].slerp(rx(1.05), w);
                rig.set(of(FOOT, k), q, pose, s);
                rig.work_out(pose, s);
            }
            // both hands on the chest, or one that feels while the other works
            let busy = |t: f32| Vec3::new(-0.13 + 0.1 * (t * 1.3).sin(), 0.26 + 0.035 * (t * 2.1).sin(), 0.55 + 0.05 * (t * 0.9).cos());
            let tend = [Vec3::new(0.16 + 0.03 * (c * 0.8).sin(), 0.25, 0.54), busy(c)];
            let press = [Vec3::new(0.02, 0.305 - 0.055 * beat, 0.55), Vec3::new(-0.02, 0.285 - 0.055 * beat, 0.53)];
            for k in 0..2 {
                let to = tend[k].lerp(press[k], self.press) * z;
                rig.reach(hand(k), to, Vec3::new(if k == 0 { 0.7 } else { -0.7 }, 0.1, -0.5), w, pose, s);
            }
            for k in 0..2 { curl(pose, k, lerp(0.22, 0.1, self.press) * w); }
            rig.work_out(pose, s);
        }
        if self.push > 0.001 {
            let w = ss(0.0, 1.0, self.push);
            for k in 0..2 { rig.reach(hand(k), Vec3::new(if k == 0 { 0.2 } else { -0.2 }, 0.93, 0.4), Vec3::new(if k == 0 { 0.6 } else { -0.6 }, -0.8, -0.4), w, pose, s); curl(pose, k, 0.7 * w); }
            rig.work_out(pose, s);
        } else if self.case && self.down < 0.3 { // the weight keeps the arm down, also at a run
            rig.reach(hand(0), Vec3::new(0.27, 0.8 + 0.015 * (c * 9.0).sin() * (speed / 4.0).min(1.0), 0.02) * z, Vec3::new(0.3, 0.0, -1.0), 1.0 - self.down / 0.3, pose, s);
            curl(pose, 0, 0.75);
            rig.work_out(pose, s);
        }
        let hangs = s.p[MIDDLE] + s.d[HAND] * Vec3::new(0.0, -0.045, 0.0);
        self.at = hangs.lerp(PUT * z, ss(0.25, 0.75, self.down));
    }
}

/// Lying on a stretcher, or on the way there
#[derive(Clone, Debug)]
pub struct Bed { /// the middle of the stretcher on the ground, and which way its foot end points
    pub place: DVec3, pub heading: f32, pub t: f32, from: Option<(DVec3, f32)> }
/// The back of the body on the mattress, and seconds until it lies there
const HIGH: f32 = 0.79;
const LIFT: f32 = 1.5;
impl Bed { pub fn new(place: DVec3, heading: f32) -> Bed { Bed { place, heading, t: 0.0, from: None } } }

impl Body {
    /// Carried over and then along with the stretcher
    pub(super) fn lie(&mut self, dt: f32) {
        let Some(mut bed) = self.bed.take() else { return };
        let (from, turn) = *bed.from.get_or_insert_with(|| { self.snap = self.pose.clone(); self.fall = None; (self.place, self.heading) });
        bed.t += dt;
        let k = ss(0.0, 1.0, bed.t / LIFT);
        // straight on the back, arms at the sides, the head at the end where the medic walks
        self.lib.motion.sample(self.idle, 0.0, self.rig.scale, &mut self.pose, true, false);
        let flat = rx(-FRAC_PI_2);
        self.pose.turn[HIPS] = flat * self.pose.turn[HIPS];
        self.pose.hips = flat * self.pose.hips + Vec3::new(0.0, HIGH, 0.86 * self.rig.size);
        self.pose.blend(&self.snap, 1.0 - k);
        self.pose.hips.y += (k * PI).sin() * 0.12;
        self.place = from.lerp(bed.place, k as f64);
        self.heading = turn_of(turn + turn_of(bed.heading - turn) * k);
        (self.speed, self.velocity, self.root) = (0.0, Vec3::ZERO, (self.place, ry(self.heading)));
        self.rig.work_out(&self.pose, &mut self.shape);
        self.bed = Some(bed);
    }

    /// Comes round and gets up
    pub fn revive(&mut self, health: f32, city: &dyn City) {
        (self.waits, self.alive, self.health, self.regain) = (false, true, health, 0.0);
        let Some(f) = &self.fall else { return };
        let mid = f.centre();
        self.begin_rise(mid, city);
    }

    /// One number that tells the others on the network what is special about this person
    pub fn note(&self) -> u8 {
        if let Some(t) = &self.tablet { return t.write.map_or(0, |w| 1 + (w * 250.0) as u8); }
        if let Some(c) = &self.care { return c.task as u8 | (c.case as u8) << 3; }
        self.bed.is_some() as u8
    }
    /// The other side of `note`; `at`: where the person is said to be
    pub fn noted(&mut self, n: u8, at: (DVec3, f32)) {
        if let Some(t) = &mut self.tablet { t.write = (n > 0).then(|| (n - 1) as f32 / 250.0); }
        else if let Some(c) = &mut self.care { (c.task, c.case) = ([Task::None, Task::Tend, Task::Press, Task::Push][n as usize & 3], n & 8 != 0); }
        else if n > 0 { let b = self.bed.get_or_insert_with(|| Bed::new(at.0, at.1)); (b.place, b.heading) = at; }
        else { self.bed = None; }
    }
}
