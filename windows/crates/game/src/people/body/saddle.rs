//! Two wheels: getting on and off, riding, setting the machine up again and leaving the saddle the hard way. `onBike` and `bikePose` of character.js.

use super::*;
use shared::physics::Bike;

/// Seconds from standing beside it to sitting in the saddle, and back; and for lifting one that lies on the road
const ON: f32 = 1.3;
const OFF: f32 = 1.2;
const LIFT: f32 = 1.4;

#[derive(Default)]
pub struct Saddle { /// seconds of lifting it so far
    lift: f32, picked: bool, /// whoever moves the machine has to set it up now
    asks: bool, /// 1 while the left foot stands on the road
    prop: f32, /// a bicycle: how hard its rider pedals and stands up for it, 0 to 1, and for how long they have ridden
    pub work: f32, rise: f32, rode: f32 }

/// A smooth way through some places, `t` 0 to 1
fn bend(p: &[Vec3], t: f32) -> Vec3 {
    let n = p.len() - 1;
    let f = t.clamp(0.0, 1.0) * n as f32;
    let i = (f as usize).min(n - 1);
    let v = f - i as f32;
    let (a, b, d, e) = (p[i.max(1) - 1], p[i], p[i + 1], p[(i + 2).min(n)]);
    0.5 * (2.0 * b + (d - a) * v + (2.0 * a - 5.0 * b + 4.0 * d - e) * v * v + (3.0 * b - a - 3.0 * d + e) * v.powi(3))
}

impl Body {
    /// Too tired to sprint on a bicycle
    pub fn spent(&self) -> bool { self.swim.spent() }
    /// What to tell whoever rides a bicycle
    pub fn pedal_tip(&self) -> Option<&'static str> {
        if self.swim.spent() { Some("Charchadingiz, sekinroq haydang") } else if (0.01..7.0).contains(&self.saddle.rode) { Some("W: pedal, Shift: tez haydash, Bo‘sh joy: keskin tormoz, H: qo‘ng‘iroq") } else { None }
    }

    /// The machine lies on the road and the hands have hold of it: true once
    pub fn picks_up(&mut self) -> bool { std::mem::take(&mut self.saddle.asks) }
    /// Off the seat for so long already that the machine is on its own
    pub fn off_saddle(&self) -> bool { self.mode == Mode::Exit && self.t > 0.15 }

    /// Flies out of the saddle with the speed `v`
    pub fn thrown(&mut self, r: &Ride, v: Vec3) {
        if !self.in_car() { return; }
        let v = v + Vec3::new(self.dice.between(-0.2, 0.2), 0.3, self.dice.between(-0.2, 0.2));
        (self.seat, self.door, self.velocity) = (None, 0.0, v);
        let m = self.awake();
        self.events.push(Event::Left);
        let up = r.vehicle.place.y;
        // the head goes on faster than the legs, which the machine still holds
        self.fall_down(m, move |p| v * lerp(0.8, 1.06, (((p.y - up) / 1.4) as f32).clamp(0.0, 1.0)));
        if let Some(f) = &mut self.fall { f.inside = [true; crate::people::fall::J]; }
    }

    pub(super) fn astride(&mut self, dt: f32, want: &Want, city: &dyn City, r: &Ride, k: &Bike) {
        self.by = 0;
        self.door = 0.0;
        match self.mode {
            Mode::Exit => {
                let t = self.t / OFF;
                self.ridden(dt, r, k, 1.0 - ss(0.0, 1.0, t));
                if t >= 1.0 || t > 0.9 && want.go.length() > 0.3 { self.step_out(r, 0, city); }
            }
            Mode::Seat => self.ridden(dt, r, k, 1.0),
            _ => {
                self.mode = Mode::Enter;
                if r.lies() && !self.saddle.picked || self.saddle.lift > 0.0 { return self.lifting(dt, r, k, city); }
                let t = self.t / ON;
                self.ridden(dt, r, k, ss(0.0, 1.0, t));
                self.step_up(dt, 0);
                if t >= 1.0 { self.events.push(Event::Seated); self.set(Mode::Seat); }
            }
        }
    }

    /// Squats beside it, takes the handlebar and stands up with it
    fn lifting(&mut self, dt: f32, r: &Ride, k: &Bike, city: &dyn City) {
        self.saddle.lift += dt;
        self.t = 0.0;
        let u = self.saddle.lift / LIFT;
        self.root = (r.vehicle.place, ry(r.vehicle.heading));
        let (deep, scale) = (ss(0.0, 0.42, u) * (1.0 - ss(0.42, 1.0, u)), self.rig.scale);
        let (x, z) = (r.cabin.door_x() + 0.22 * (1.0 - ss(0.5, 1.0, u)), lerp(r.cabin.door_z(0) + 0.3, r.cabin.door_z(0), ss(0.5, 1.0, u)));
        let p = &mut self.pose;
        self.lib.motion.sample(self.idle, self.idle_t, scale, p, true, false);
        p.hips = Vec3::new(x + 0.12 * deep, p.hips.y - 0.42 * deep, z - 0.05);
        p.add(HIPS, rx(0.45 * deep) * ry(-0.55 * (1.0 - ss(0.6, 1.0, u))));
        for (b, w) in [(SPINE, 0.45), (SPINE1, 0.3), (SPINE2, 0.15)] { p.add(b, rx(w * deep)); }
        p.add(NECK, rx(-0.2 * deep));
        self.rig.work_out(&self.pose, &mut self.shape);
        for (s, a) in [(0, 0.16), (1, -0.15)] { self.foot(s, Vec3::new(x + a, 0.1 * scale, z + if s == 0 { 0.1 } else { -0.06 }), 1.0, Some(Vec3::new(a * 1.5, 0.5, 1.0))); }
        self.rig.work_out(&self.pose, &mut self.shape);
        // where the left grip and the saddle are just now
        let to = self.root.1.inverse() * r.turn;
        let (head, q) = r.bars(k);
        let grip = Vec3::from_array(k.grip.map(|v| v as f32));
        let w = ss(0.18, 0.4, u) * (1.0 - 0.6 * ss(0.9, 1.0, u));
        for (s, at) in [(0, head + q * (grip - head)), (1, Vec3::new(0.12, 0.74, r.cabin.seats[0].z - 0.12))] {
            let mut g = to * at + Vec3::new(0.02, 0.04, -0.06);
            g.y = g.y.max(0.12);
            self.hand(s, g, w, Some(Vec3::new(if s == 0 { 0.5 } else { -0.4 }, -0.6, -0.5)));
        }
        self.rig.work_out(&self.pose, &mut self.shape);
        self.step_up(dt, 0);
        if u >= 0.4 && !self.saddle.picked { (self.saddle.picked, self.saddle.asks) = (true, true); }
        if u >= 1.0 {
            self.cutting = Some(Box::new((self.pose.clone(), self.pose.clone(), 0.0, 0.1)));
            (self.saddle.lift, self.join) = (0.0, 0.0);
            if r.lies() { self.step_out(r, 0, city); } // it slipped out of the hands
        }
    }

    /// `u`: 0 beside it on the left, 1 in the saddle. The body leaves the upright and takes on the lean of the machine as it sits down
    fn ridden(&mut self, dt: f32, r: &Ride, bike: &Bike, u: f32) {
        let (k, seat) = (self.rig.scale, r.cabin.seats[0]);
        let mut s = Vec3::new(seat.x, seat.y + 0.105 * k, seat.z + 0.02);
        let legs = bike.legs.as_ref();
        if legs.is_some() { // sprinting tires, and is done standing on the pedals
            let hard = if self.mode == Mode::Seat && self.alive { ((r.load - 0.2) / 0.8).max(0.0) } else { 0.0 };
            self.saddle.work = if self.mode == Mode::Seat { r.load } else { 0.0 };
            self.saddle.rode = if self.mode == Mode::Seat { self.saddle.rode + dt } else { 0.0 };
            self.swim.tire(if hard > 0.05 { -hard / 16.7 } else { 0.025 } * dt);
            let rise = self.saddle.rise + (hard * (1.0 - self.saddle.prop) - self.saddle.rise) * (dt * 3.0).min(1.0);
            self.saddle.rise = rise;
            s += Vec3::new(0.035 * r.crank.sin(), 0.05, 0.17) * rise;
        }
        let v = r.vehicle.speed.length();
        let (up, tuck) = (ss(0.55, 1.0, u), if legs.is_some() { 0.5 } else { ss(6.0, 30.0, v) * 0.16 });
        let upright = ry(r.vehicle.heading);
        let turn = upright.slerp(r.turn, up);
        self.root = (r.vehicle.place, turn);
        let to = turn.inverse() * r.turn; // from the machine's space into the body's
        let flat = turn.inverse() * upright;
        let p = &mut self.pose;
        self.lib.motion.sample(self.idle, self.idle_t, k, p, true, false);
        let mut sit = Pose::default();
        self.lib.motion.sample(self.lib.sit, self.idle_t % 6.0, k, &mut sit, true, false);
        let down = self.saddle.prop.max(1.0 - ss(0.8, 1.0, u));
        let stand = p.hips.y;
        p.blend(&sit, ss(0.3, 1.0, u) * 0.85);
        p.turn[HIPS] = p.turn[HIPS].slerp(Quat::IDENTITY, ss(0.2, 0.8, u));
        let way = bend(&[Vec3::new(r.cabin.door_x(), stand, s.z), Vec3::new(0.42, stand - 0.03, s.z + 0.02), Vec3::new(0.17, stand.max(s.y + 0.06), s.z - 0.02), s], u);
        p.hips = way.lerp(to * s, up);
        let slide = down * ss(0.7, 1.0, u); // sits a little to the left to reach the road
        p.hips += if legs.is_some() { Vec3::new(0.08, -0.085, 0.07) } else { Vec3::new(0.05, -0.035, 0.0) } * slide; // off the high saddle of a bicycle
        p.add(HIPS, rz(-0.14 * slide));
        p.add(SPINE, rz(0.12 * slide));
        let half = (PI * (u * 1.02).min(1.0)).sin();
        let (pitch, back) = (0.1 * up + tuck * 0.6 + 0.3 * half, -0.06 * up + tuck * 0.5 + 0.16 * half);
        let lean = { let d = upright.inverse() * (r.turn * Vec3::Y); d.x.atan2(d.y) };
        let tilt = lean * up * (v / 4.0).clamp(0.25, 1.0);
        let (sw, f, slump) = (self.sway, self.flinch, if self.alive { 0.0 } else { 0.4 });
        p.add(HIPS, rx(pitch) * rz(-0.22 * half));
        p.add(SPINE, rx(back + sw.x * 0.5) * rz(tilt * 0.12));
        p.add(SPINE1, rx(back * 0.9 + sw.x * 0.4) * rz(tilt * 0.12 + sw.y * 0.3));
        p.add(SPINE2, rx(back * 0.5 - (self.breath * TAU).sin() * (0.01 + 0.03 * self.effort)) * rz(tilt * 0.06));
        p.add(NECK, rx(-(pitch + back) * 0.42 - 0.14 * up + f.x + slump) * ry(self.look.x * 0.5) * rz(tilt * 0.3));
        p.add(HEAD, rx(-(pitch + back) * 0.42 - 0.12 * up + f.x * 0.6) * ry(self.look.x * 0.6) * rz(tilt * 0.35));
        self.rig.work_out(&self.pose, &mut self.shape);
        // the right leg swings over the back; the left one stays on the road until the machine rolls
        let stands = (1.0 - (v - 0.5).max(0.0) / 1.6).clamp(0.0, 1.0);
        self.saddle.prop += (stands - self.saddle.prop) * (dt * 9.0).min(1.0);
        let ankle = 0.1 * k;
        // the pedals go round and the feet with them, the toes down where the pedal is low
        let pedal = |side: f32| legs.map(|l| { let (sin, cos) = r.crank.sin_cos(); Vec3::new(side * l.x as f32, l.at[1] as f32 - side * sin * l.arm as f32, l.at[2] as f32 + side * cos * l.arm as f32) });
        let peg = |side: f32| to * pedal(side).map_or(Vec3::new(side * (bike.peg[0] as f32 + 0.03), bike.peg[1] as f32 + ankle * 0.82, bike.peg[2] as f32 - 0.05), |p| p + Vec3::new(0.0, ankle * 1.05 + 0.35 * (0.29 - p.y).max(0.0), -0.11));
        let toe = |side: f32| pedal(side).map_or(0.1, |p| 0.12 + 0.9 * (0.29 - p.y));
        let (wide, open, out) = if legs.is_some() { (Vec2::new(0.08, 0.3), 0.08, 0.03) } else { (Vec2::new(0.35, 0.1), 0.5, 0.12) };
        let ground = flat * Vec3::new(lerp(r.cabin.door_x() + 0.1, 0.27, ss(0.0, 0.4, u)), ankle + 0.02 * ss(0.7, 1.0, u), s.z + 0.16);
        let left = peg(1.0).lerp(ground, down) + Vec3::Y * (PI * down).sin() * 0.03;
        self.foot(0, left, 1.0, Some(flat * Vec3::new(wide.x + wide.y * down, 0.45, 1.0)));
        let over = bend(&[Vec3::new(0.5, ankle, s.z - 0.12), Vec3::new(0.48, 0.42, s.z - 0.5), Vec3::new(0.22, 0.98, s.z - 0.6), Vec3::new(-0.2, 0.95, s.z - 0.42), Vec3::new(-0.34, 0.5, s.z - 0.05), peg(-1.0)], ss(0.16, 0.95, u));
        self.foot(1, over, 1.0, Some(flat * Vec3::new(-open - 0.5 * (PI * ((u - 0.2) / 0.7).clamp(0.0, 1.0)).sin(), 0.45, 1.0)));
        self.rig.set(of(FOOT, 0), flat.slerp(to, 1.0 - down) * ry(out) * rx(toe(1.0) * (1.0 - down)), &mut self.pose, &mut self.shape);
        self.rig.set(of(FOOT, 1), to * ry(-out) * rx(toe(-1.0) + 0.7 * (PI * ((u - 0.16) / 0.8).clamp(0.0, 1.0)).sin()), &mut self.pose, &mut self.shape);
        self.rig.work_out(&self.pose, &mut self.shape);
        // the hands go with the handlebar
        let (head, q) = r.bars(bike);
        for (n, m, w) in [(0, 1.0, ss(0.04, 0.22, u)), (1, -1.0, ss(0.14, 0.36, u))] {
            let w = if self.alive { w } else { w * 0.6 };
            let grip = Vec3::new(m * bike.grip[0] as f32, bike.grip[1] as f32, bike.grip[2] as f32);
            self.hand(n, to * (head + q * (grip - head)) + Vec3::new(m * 0.005, 0.045, -0.085), w, Some(Vec3::new(m * 0.75, -0.55, -0.35)));
            if w > 0.4 { for b in INDEX..INDEX + 12 { self.pose.add(of(b, n), rz(-m * 0.55 * w)); } }
        }
        self.rig.work_out(&self.pose, &mut self.shape);
    }
}
