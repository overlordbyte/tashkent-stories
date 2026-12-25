//! Where the feet have no ground: swimming, falling from high up, hanging under a parachute, sitting in a boat or a helicopter.
//! The movements are made here on the skeleton: hands and feet are led along paths, the rest follows.

use super::*;
use shared::water::SWIM;

/// Falls faster than this are more than a jump, m/s
const PLUNGE: f32 = 8.0;
const TERMINAL: f32 = 52.0;
/// Height of the water on somebody of 1.78 m who treads it
const NECK_HIGH: f32 = 1.45;

pub struct Swim { /// depth of the water around the legs, whether it is deep or not
    pub depth: f32, /// breath for swimming fast, 1 to 0
    pub wind: f32, /// has a parachute on the back
    pub pack: bool, /// how far it is open, 0 to 1
    pub chute: f32, /// a hand has just gone in, or somebody fell in: how hard, 0 to 1
    pub splash: Option<f32>, /// moved by another game
    pub told: bool, /// seconds left of the change from the last pose, and how long it takes
    mix: (f32, f32), phase: f32, lying: f32, tired: bool, bank: f32 }
impl Swim {
    /// Too tired to go fast, until some breath has come back
    pub fn spent(&self) -> bool { self.tired }
    /// The same breath serves on a bicycle
    pub fn tire(&mut self, by: f32) { self.wind = (self.wind + by).clamp(0.0, 1.0); if self.wind <= 0.0 { self.tired = true; } else if self.wind > 0.32 { self.tired = false; } }
}
impl Default for Swim { fn default() -> Self { Swim { depth: 0.0, wind: 1.0, pack: false, chute: 0.0, splash: None, told: false, mix: (0.0, 1.0), phase: 0.0, lying: 0.0, tired: false, bank: 0.0 } } }

/// A hand or a foot: where it is from its shoulder or hip, and which way the elbow or knee points, both in the body's own directions (left, head, chest)
pub(super) type Limb = (Vec3, Vec3);

impl Body {
    pub fn swims(&self) -> bool { self.mode == Mode::Swim }
    fn player(&self) -> bool { self.paces.0[2] >= HERO.0[2] }

    /// Before a step on foot: does it end in the water, or in the air?
    pub(super) fn leaves_ground(&mut self, city: &dyn City) -> bool {
        self.swim.depth = if self.pinned { 0.0 } else { city.water_at(self.place.x, self.place.z, self.place.y) as f32 };
        let deep = self.swim.depth as f64 > SWIM && self.place.y < if self.grounded { -SWIM + 0.1 } else { -0.8 };
        if deep {
            if !self.grounded || self.mode == Mode::Rise { self.swim.splash = Some((-self.up_speed / 9.0).clamp(0.3, 1.0)); }
            self.begin(Mode::Swim, 0.45);
        } else if !self.grounded && self.up_speed < -PLUNGE { let v = self.up_speed; self.begin(Mode::Glide, 0.5); self.up_speed = v; }
        matches!(self.mode, Mode::Swim | Mode::Glide)
    }
    pub(super) fn begin(&mut self, m: Mode, soft: f32) {
        (self.snap, self.swim.mix, self.seat, self.up, self.leap, self.door, self.act) = (self.pose.clone(), (soft, soft), None, None, None, 0.0, None);
        (self.drop, self.drop_v, self.plant, self.leg_yaw, self.lean) = (0.0, 0.0, [PLANT; 2], 0.0, Vec2::ZERO);
        if m == Mode::Swim { self.grounded = true; }
        self.set(m);
    }
    pub(super) fn on_feet(&mut self) {
        (self.fresh, self.shown) = (0.2, [self.pose.clone(), self.pose.clone()]);
        (self.grounded, self.up_speed, self.dir, self.swim.chute) = (true, 0.0, self.heading, 0.0);
        self.set(Mode::Walk);
    }
    /// A seat of a boat or a helicopter
    pub fn board_craft(&mut self) { self.begin(Mode::Craft, 0.35); (self.speed, self.velocity) = (0.0, Vec3::ZERO); }
    /// Out of it: beside it on foot, into the water, or into the air with the speed it had
    pub fn quit_craft(&mut self, at: DVec3, v: Vec3) {
        (self.carry, self.grips) = (None, None);
        let heading = self.heading;
        (self.place, self.dir) = (at, heading);
        self.on_feet();
        (self.velocity, self.speed, self.up_speed, self.grounded) = (v.with_y(0.0), 0.0, v.y, false);
    }
    /// What another game says about somebody without ground under the feet
    pub fn borne(&mut self, mode: Mode, place: DVec3, heading: f32, v: Vec3, dt: f32) {
        if self.mode != mode { self.stand(place, heading); self.begin(mode, 0.4); }
        self.swim.told = true;
        let k = 1.0 - (-dt * 9.0).exp();
        if self.place.distance(place) > 5.0 { self.place = place; } else { self.place += (place - self.place) * k as f64; }
        self.heading = turn_of(self.heading + turn_of(heading - self.heading) * k);
        (self.velocity, self.up_speed, self.speed) = (v, v.y, v.with_y(0.0).length());
        if mode == Mode::Glide { self.swim.chute = (self.swim.chute + if v.y > -PLUNGE { dt * 1.4 } else { -dt * 3.0 }).clamp(0.0, 1.0); }
    }

    // ---------- in the water

    pub(super) fn swim(&mut self, dt: f32, want: &Want, city: &dyn City) {
        let at = |x: f64, z: f64| city.water_at(x, z, -0.5) as f32;
        let (x, z) = (self.place.x, self.place.z);
        self.swim.depth = at(x, z);
        let (mut go, mut pace) = (want.go, want.pace);
        if !self.player() { // who fell in wants out: where it gets shallower
            pace = Pace::Run;
            let g = Vec2::new(at(x - 2.5, z) - at(x + 2.5, z), at(x, z - 2.5) - at(x, z + 2.5));
            go = if g.length() > 0.1 { g.normalize() } else { Vec2::new(self.heading.sin(), self.heading.cos()) };
        }
        if !self.alive { go = Vec2::ZERO; }
        let mag = go.length().min(1.0);
        if !self.swim.told {
            let s = &mut self.swim;
            let fast = pace == Pace::Sprint && mag > 0.1 && !s.tired;
            s.wind = (s.wind + if fast { -dt / 13.0 } else { dt / 9.0 }).clamp(0.0, 1.0);
            if s.wind <= 0.0 { s.tired = true; } else if s.wind > 0.4 { s.tired = false; }
            let target = mag * if fast { 2.7 } else { [0.9, if s.tired { 1.2 } else { 1.7 }, 1.2][pace as usize] };
            let diff = if mag > 0.05 { turn_of(go.x.atan2(go.y) - self.heading) } else { 0.0 };
            // the water carries a body round slowly
            let tw = (diff * 3.0).clamp(-2.1, 2.1);
            self.turn_v += (tw - self.turn_v) * (dt * 4.0).min(1.0);
            self.heading = turn_of(self.heading + self.turn_v * dt);
            let target = target * (1.0 - 0.75 * ss(0.6, 2.2, diff.abs()));
            self.speed += (target - self.speed) * (dt * if target > self.speed { 1.7 } else { 1.1 }).min(1.0);
            let own = toward(self.heading) * self.speed;
            self.velocity = self.velocity.with_y(0.0).lerp(own, (dt * 3.0).min(1.0));
            self.place += (self.velocity * dt).as_dvec3();
            if let Some(w) = city.collide(self.place.x, self.place.z, 0.35, 0.0) { (self.place.x, self.place.z) = (w.x, w.z); self.speed *= 0.9; }
            // up from a dive, and floating; whoever falls in goes under first
            let float = -NECK_HIGH as f64 * self.rig.size as f64;
            self.up_speed += ((float - self.place.y) as f32 * 14.0 - self.up_speed * 4.5) * dt;
            self.up_speed = self.up_speed.clamp(-6.0, 2.5);
            self.place.y = (self.place.y + (self.up_speed * dt) as f64).max(-self.swim.depth as f64 - 0.4);
        }
        let v = self.speed;
        let bed = self.swim.depth as f64;
        if bed < SWIM - 0.12 && !self.swim.told { // ground under the feet again
            self.place.y = -bed;
            self.root = (self.place, ry(self.heading));
            return self.on_feet();
        }
        let lying = ss(0.25, 1.1, v) * self.alive as u8 as f32;
        self.swim.lying += (lying - self.swim.lying) * (dt * 2.6).min(1.0);
        let was = self.swim.phase;
        self.swim.phase += dt * lerp(0.62, 0.42 + v * 0.23, self.swim.lying);
        let ph = self.swim.phase;
        if self.swim.lying > 0.5 { for off in [0.0, 0.5] { if (was - off).floor() != (ph - off).floor() { self.swim.splash = Some(0.05 + 0.05 * v); } } }
        let l = self.swim.lying;
        let mut p = self.treading(ph);
        if l > 0.001 { let c = self.crawl(ph, v); p.blend(&c, l); }
        p.hips.y += (self.t * 1.9).sin() * 0.025;
        self.pose = p;
        self.root = (self.place, ry(self.heading) * rz(-self.turn_v * 0.12 * l));
        self.settle(dt);
    }

    /// Softens the change from one kind of moving to the other
    pub(super) fn settle(&mut self, dt: f32) {
        if self.swim.mix.0 > 0.0 { self.swim.mix.0 -= dt; self.pose.blend(&self.snap, ss(0.0, 1.0, self.swim.mix.0 / self.swim.mix.1)); }
        self.rig.work_out(&self.pose, &mut self.shape);
    }

    /// `hips`: from the feet of somebody standing; `q`: how the body lies; `bend`: back; `feet`: how far the toes are stretched
    pub(super) fn figure(&self, hips: Vec3, q: Quat, bend: f32, head: Quat, hands: [Limb; 2], feet: [Limb; 2], stretch: f32) -> Pose {
        let (mut p, mut s) = (Pose::default(), Shape::default());
        self.lib.motion.sample(self.idle, 0.0, self.rig.scale, &mut p, false, false);
        let k = self.rig.size;
        p.hips = hips;
        p.turn[HIPS] = q;
        for b in [SPINE, SPINE1, SPINE2] { p.turn[b] = rx(bend / 3.0); }
        p.turn[NECK] = Quat::IDENTITY.slerp(head, 0.5);
        p.turn[HEAD] = p.turn[NECK];
        self.rig.work_out(&p, &mut s);
        for i in 0..2 {
            let (d, (to, pole)) = (s.d[SPINE2], hands[i]);
            let at = s.p[of(UPPER_ARM, i)] + d * (to * k);
            self.rig.reach(ARM.map(|b| of(b, i)), at, d * pole, 1.0, &mut p, &mut s);
            p.turn[of(HAND, i)] = Quat::IDENTITY;
            let (to, pole) = feet[i];
            let at = s.p[of(THIGH, i)] + q * (to * k);
            self.rig.reach(LEG.map(|b| of(b, i)), at, q * pole, 1.0, &mut p, &mut s);
            let foot = s.d[of(CALF, i)] * rx(stretch);
            self.rig.set(of(FOOT, i), foot, &mut p, &mut s);
            self.rig.work_out(&p, &mut s);
        }
        p
    }

    /// Upright: hands stroke the water before the chest, legs go round like an egg beater
    fn treading(&self, ph: f32) -> Pose {
        let a = ph * TAU;
        let side = |i: usize| if i == 0 { 1.0 } else { -1.0 };
        let hands = [0, 1].map(|i| { let s = (a * 1.5).sin(); (Vec3::new(side(i) * (0.24 + 0.17 * s), -0.2 + 0.03 * (a * 3.0).cos(), 0.36 - 0.07 * s), Vec3::new(side(i) * 0.7, -0.6, -0.4)) });
        let feet = [0, 1].map(|i| { let b = a * side(i) + i as f32 * PI; (Vec3::new(side(i) * (0.17 + 0.1 * b.sin()), -0.67 + 0.06 * b.cos(), 0.1 + 0.13 * b.cos()), Vec3::new(side(i) * 0.6, 0.0, 1.0)) });
        self.figure(Vec3::Y * (self.rig.rest[HIPS].y + 0.02), rx(0.16), 0.06, rx(-0.16), hands, feet, 0.7)
    }

    /// Freestyle: one arm pulls under the body while the other comes forward over the water, the body rolls along, the legs beat
    fn crawl(&self, ph: f32, v: f32) -> Pose {
        let a = ph * TAU;
        let side = |i: usize| if i == 0 { 1.0 } else { -1.0 };
        let roll = a.sin() * 0.38;
        let q = rx(1.4 - 0.05 * v) * ry(roll);
        let hands = [0, 1].map(|i| {
            let b = (a + i as f32 * PI).rem_euclid(TAU);
            let (sn, cs) = b.sin_cos();
            // 0 stretched ahead, a quarter below the chest, half at the thigh, three quarters over the water
            let over = (-sn).max(0.0);
            let r = 0.56 - 0.1 * sn.max(0.0) - 0.12 * over;
            (Vec3::new(side(i) * (0.04 + 0.16 * over), cs * r, sn * r * if sn < 0.0 { 0.85 } else { 1.0 }), Vec3::new(side(i) * 0.9, 0.1, -0.2 - over))
        });
        let feet = [0, 1].map(|i| { let k = (a * 3.0 + i as f32 * PI).sin(); (Vec3::new(side(i) * 0.05, -0.8, 0.02 + k * 0.13), Vec3::Z) });
        // the face comes up for air to one side at every stroke
        let air = ss(0.3, 0.9, a.sin());
        self.figure(Vec3::Y * (NECK_HIGH * self.rig.size - 0.13), q, -0.12, rx(-0.42) * ry(0.75 * air), hands, feet, 1.1)
    }

    // ---------- in the air

    /// Falling, and hanging under the canopy once it is open
    pub(super) fn glide(&mut self, dt: f32, want: &Want, city: &dyn City) {
        let y = self.place.y;
        let g = city.height_at(self.place.x, self.place.z, y);
        let water = city.water_at(self.place.x, self.place.z, y.min(0.5)) as f32;
        let g = if water > 0.0 { g.max(0.0) } else { g };
        if !self.swim.told {
            if want.jump && self.swim.pack && self.alive && y - g > 6.0 && self.swim.chute == 0.0 { (self.swim.pack, self.swim.chute) = (false, 0.01); self.events.push(Event::Jump); }
            if self.swim.chute > 0.0 { self.swim.chute = (self.swim.chute + dt * 1.3).min(1.0); }
            let c = self.swim.chute;
            let mag = want.go.length().min(1.0);
            let diff = if mag > 0.1 { turn_of(want.go.x.atan2(want.go.y) - self.heading) } else { 0.0 };
            let to = diff.clamp(-1.0, 1.0) * lerp(1.5, 1.1, c);
            self.turn_v += (to - self.turn_v) * (dt * 2.2).min(1.0);
            self.heading = turn_of(self.heading + self.turn_v * dt);
            self.swim.bank += (-self.turn_v * 0.42 * c - self.swim.bank) * (dt * 2.5).min(1.0);
            // under the canopy it goes ahead by itself; without one a little can be steered
            let ahead = lerp(mag * 9.0, 3.4 + 3.4 * mag, c);
            let flat = self.velocity.with_y(0.0).lerp(toward(self.heading) * ahead, (dt * lerp(0.35, 1.1, c)).min(1.0));
            let low = 1.0 - ss(1.0, 6.0, (y - g) as f32); // pulls the lines just before the ground
            let sink = lerp(TERMINAL, 4.4 + self.turn_v.abs() * 1.3 - 2.2 * low, ss(0.05, 0.9, c));
            if -self.up_speed < sink { self.up_speed = (self.up_speed - 9.81 * dt * (1.0 - (self.up_speed / TERMINAL).powi(2)).max(0.0)).max(-sink); } else { self.up_speed += (-sink - self.up_speed) * (dt * 2.6 * c).min(1.0); }
            self.velocity = flat;
            self.speed = flat.length();
            self.place += DVec3::new(flat.x as f64, self.up_speed as f64, flat.z as f64) * dt as f64;
            if let Some(w) = city.side_at(self.place.x, self.place.z, 0.6, self.place.y + 0.7).or_else(|| city.collide(self.place.x, self.place.z, 0.35, self.place.y + 0.9)) {
                let n = Vec3::new(w.nx as f32, 0.0, w.nz as f32);
                (self.place.x, self.place.z) = (w.x, w.z);
                self.velocity -= n * self.velocity.dot(n).min(0.0) * 1.3;
            }
            if water > 1.2 && self.place.y < -0.3 { // into the water: soft from the height of a house, hard from far up
                let v = -self.up_speed;
                self.swim.chute = 0.0;
                self.begin(Mode::Swim, 0.3);
                (self.swim.splash, self.up_speed) = (Some(1.0), -v.min(6.0));
                if v > 17.0 { self.hurt((v - 17.0) * 4.5, Vec3::Y); }
                return;
            }
            let g = if water > 0.0 { g } else { city.height_at(self.place.x, self.place.z, self.place.y.max(y - 0.5)) };
            if self.place.y <= g && water <= 1.2 {
                let v = -self.up_speed;
                self.place.y = g;
                self.on_feet();
                self.events.push(Event::Foot(3.0 + v.min(9.0) * 0.5));
                self.drop_v += (v * 0.62).min(3.2);
                if v > 5.2 { let s = self.velocity; self.events.push(Event::Thud(v)); self.hurt((v - 4.8).powi(2) * 1.9, Vec3::Y); if self.mode != Mode::Fall { let m = self.awake(); self.fall_down(m, move |_| s - Vec3::Y * v * 0.4); } }
                else { self.speed = self.velocity.length().min(3.0); }
                return;
            }
        }
        let c = ss(0.0, 0.7, self.swim.chute);
        let side = |i: usize| if i == 0 { 1.0 } else { -1.0 };
        let w = (self.t * 5.0).sin() * 0.04;
        // face down with arms and legs apart
        let mut p = self.figure(Vec3::Y * self.rig.rest[HIPS].y, rx(1.25), -0.45, rx(-0.6), [0, 1].map(|i| (Vec3::new(side(i) * 0.47, 0.24 + w * side(i), -0.12), Vec3::new(side(i), -0.4, 0.3))), [0, 1].map(|i| (Vec3::new(side(i) * 0.27, -0.63, -0.26 - w), Vec3::new(side(i) * 0.4, -0.2, 1.0))), 0.9);
        if c > 0.0 {
            let swing = (self.t * 1.3).sin() * 0.05;
            let q = self.figure(Vec3::Y * self.rig.rest[HIPS].y, rx(-0.08 + swing), 0.05, rx(0.12), [0, 1].map(|i| (Vec3::new(side(i) * 0.12, 0.42 - 0.16 * (self.turn_v * side(i)).max(0.0), 0.16), Vec3::new(side(i), -0.5, 0.2))), [0, 1].map(|i| (Vec3::new(side(i) * 0.04, -0.76, 0.16 + swing * side(i)), Vec3::Z)), 0.5);
            p.blend(&q, c);
        }
        self.pose = p;
        self.root = (self.place, ry(self.heading) * rz(self.swim.bank));
        self.settle(dt);
    }

    /// In the seat of a boat or a helicopter, which says where that is
    pub(super) fn aboard(&mut self, dt: f32) {
        if let Some((p, q)) = self.carry {
            let f = q * Vec3::Z;
            (self.root, self.place, self.heading) = ((p, q), p, f.x.atan2(f.z));
        } else { self.root = (self.place, ry(self.heading)); }
        self.idle_t += dt;
        let lib = self.lib.clone();
        lib.motion.sample(lib.sit, self.idle_t, self.rig.scale, &mut self.pose, true, false);
        self.settle(dt);
        if let Some(g) = self.grips { let (p, q) = (self.root.0, self.root.1.inverse()); for (s, to) in g.into_iter().enumerate() { self.hand(s, q * (to.as_dvec3() - p).as_vec3(), 1.0, None); } self.rig.work_out(&self.pose, &mut self.shape); }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::somebody;
    use super::*;
    use shared::physics::{Hit, Surface};

    /// A canal 24 m wide along z; the bank is at x = 0, a house of 9 m stands far away
    struct Canal;
    impl City for Canal {
        fn height_at(&self, x: f64, z: f64, y: f64) -> f64 { -self.water_at(x, z, y) }
        fn collide(&self, _: f64, _: f64, _: f64, _: f64) -> Option<Hit> { None }
        fn surface_at(&self, _: f64, _: f64, _: f64) -> Surface { Surface::Grass }
        fn water_at(&self, x: f64, _: f64, _: f64) -> f64 { (x.min(24.0 - x) * 0.85).clamp(0.0, 2.7) }
    }
    const DT: f32 = 1.0 / 60.0;
    fn whole(b: &Body) { for (p, d) in b.shape.p.iter().zip(&b.shape.d) { assert!(p.is_finite() && p.length() < 6.0 && (d.length() - 1.0).abs() < 1e-3, "{p} {d} in {:?}", b.mode); } assert!(b.place.is_finite()); }

    #[test]
    fn wades_in_swims_across_and_climbs_out() {
        let mut b = somebody();
        b.stand(DVec3::new(-4.0, 0.0, 0.0), FRAC_PI_2);
        let (mut swam, mut t) = (0.0, 0.0);
        while b.place.x < 26.0 {
            b.step(DT, &Want { go: Vec2::X, ..default() }, &Canal, &[], None);
            whole(&b);
            if b.swims() { swam += DT; let head = b.joint(HEAD); assert!(swam < 1.0 || head.y > -0.35 && head.y < 0.6, "the head is at {:.2}", head.y); }
            t += DT;
            assert!(t < 40.0, "{:?} at {}", b.mode, b.place);
        }
        println!("swam {swam:.1} s of {t:.1} s");
        assert!(swam > 8.0 && b.mode == Mode::Walk && b.health == 100.0);
    }
    #[test]
    fn floats_still_and_grows_tired() {
        let mut b = somebody();
        b.stand(DVec3::new(12.0, 0.0, 0.0), 0.0);
        for _ in 0..240 { b.step(DT, &default(), &Canal, &[], None); whole(&b); }
        let at = b.place;
        assert!(b.swims() && (at.y + 1.45).abs() < 0.1 && b.joint(HEAD).y > 0.0, "{at} {}", b.joint(HEAD).y);
        let mut top = 0.0f32;
        for i in 0..60 * 20 { b.step(DT, &Want { go: Vec2::Y, pace: Pace::Sprint, ..default() }, &Canal, &[], None); if i < 600 { top = top.max(b.speed); } }
        assert!(top > 2.4 && b.speed < 2.75 && b.swim.wind < 0.45, "{top} {} {}", b.speed, b.swim.wind);
        b.hurt(1000.0, Vec3::X);
        for _ in 0..120 { b.step(DT, &default(), &Canal, &[], None); whole(&b); }
        assert!(!b.alive);
    }
    /// Water after a high fall, ground with and without a parachute
    #[test]
    fn falls_from_a_helicopter() {
        for (x, open, lives) in [(12.0, false, true), (-20.0, true, true), (-20.0, false, false)] {
            let mut b = somebody();
            b.stand(DVec3::new(x, 0.0, 0.0), 0.0);
            b.board_craft();
            b.quit_craft(DVec3::new(x, if x > 0.0 { 20.0 } else { 90.0 }, 0.0), Vec3::new(0.0, 1.0, 6.0));
            b.swim.pack = true;
            let (mut fast, mut t) = (0.0f32, 0.0);
            while t < 60.0 && (t < 1.0 || matches!(b.mode, Mode::Glide) || !b.grounded) {
                b.step(DT, &Want { jump: open && t > 2.5, ..default() }, &Canal, &[], None);
                whole(&b);
                fast = fast.max(-b.up_speed);
                t += DT;
            }
            println!("at {x}, parachute {open}: down after {t:.1} s, {fast:.0} m/s, {:?}, health {:.0}", b.mode, b.health);
            assert_eq!(b.alive, lives);
            if open { assert!(t > 12.0 && b.health > 99.0); }
        }
    }
}
