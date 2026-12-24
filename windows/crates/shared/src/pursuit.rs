//! Drives a police car, after `police/driver.js` of the browser game: along the player's own track when it has one, along streets otherwise, straight at the
//! player when close. Unlike `pilot.rs` the goal moves, so it is told a point and a speed every step.

use crate::nav::{Route, wrap};
use crate::physics::{Controls, World};

/// Something to drive along: x, z and heading so many metres from its start
pub trait Path { fn point(&self, s: f64) -> [f64; 3]; fn end(&self) -> f64; }
impl Path for Route { fn point(&self, s: f64) -> [f64; 3] { let p = self.at(s); [p.x, p.z, p.heading] } fn end(&self) -> f64 { self.length() } }

/// How fast the bends ahead allow
pub fn bend_speed(path: &impl Path, s: f64, v: f64, grip: f64) -> f64 {
    let (mut most, mut h, mut d) = (60.0f64, path.point(s + 2.0)[2], 9.0);
    let far = 14.0 + v * v / 11.0;
    while d < far && s + d < path.end() {
        let g = path.point(s + d)[2];
        let k = wrap(g - h).abs() / 7.0;
        h = g;
        if k > 0.012 { most = most.min((grip / k + 14.0 * (d - 9.0).max(0.0)).sqrt()); }
        d += 7.0;
    }
    most
}

/// The player's track while somebody sees it: a point every 3 m
#[derive(Default, Clone, Debug)]
pub struct Trail { points: std::collections::VecDeque<[f64; 2]>, /// how many points have been forgotten
    first: usize }
const STEP: f64 = 3.0;
const MOST: usize = 160;
impl Trail {
    pub fn len(&self) -> usize { self.points.len() }
    pub fn is_empty(&self) -> bool { self.points.is_empty() }
    pub fn clear(&mut self) { self.first += self.points.len(); self.points.clear(); }
    pub fn add(&mut self, x: f64, z: f64) {
        if let Some(l) = self.points.back().copied() {
            let d = (x - l[0]).hypot(z - l[1]);
            if d < STEP { return; }
            if d > 25.0 { self.clear(); self.points.push_back([x, z]); } else { let mut k = STEP; while k < d { self.points.push_back([l[0] + (x - l[0]) * k / d, l[1] + (z - l[1]) * k / d]); k += STEP; } }
        } else { self.points.push_back([x, z]); }
        while self.points.len() > MOST { self.points.pop_front(); self.first += 1; }
    }
    /// The newest place where the track passes within `r` of a point
    pub fn find(&self, x: f64, z: f64, r: f64) -> Option<f64> {
        let (mut best, mut low) = (None, r);
        for (i, p) in self.points.iter().enumerate().rev() {
            let d = (p[0] - x).hypot(p[1] - z);
            if d < low { low = d; best = Some(i); } else if best.is_some() && d > low + 12.0 { break; }
        }
        best.map(|i| (i + self.first) as f64 * STEP)
    }
}
impl Path for Trail {
    fn point(&self, s: f64) -> [f64; 3] {
        let n = self.points.len();
        if n < 2 { return self.points.front().map_or([0.0; 3], |p| [p[0], p[1], 0.0]); }
        let u = (s / STEP - self.first as f64).clamp(0.0, (n - 1) as f64);
        let i = (u as usize).min(n - 2);
        let (a, b, k) = (self.points[i], self.points[i + 1], u - i as f64);
        [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, (b[0] - a[0]).atan2(b[1] - a[1])]
    }
    fn end(&self) -> f64 { ((self.first + self.points.len()) as f64 - 1.0).max(0.0) * STEP }
}

/// Somebody or something to keep clear of
#[derive(Clone, Copy, Debug)]
pub struct Thing { pub at: [f64; 2], pub speed: [f64; 2], pub width: f64, pub length: f64, /// for a person it stops
    pub person: bool }
/// The car that is driven
#[derive(Clone, Copy, Debug)]
pub struct Car { pub at: [f64; 3], pub heading: f64, pub speed: f64, pub width: f64, pub length: f64 }

#[derive(Clone, Debug, Default)]
pub struct Chaser { stuck: f64, pub tries: u32, back: f64, side: f64, dodge: f64, tick: u32, wall: bool }

impl Chaser {
    /// `aim`: where to steer; `want`: metres a second. Those it means to touch are not in `others`
    pub fn step(&mut self, dt: f64, city: &dyn World, own: Car, aim: [f64; 2], mut want: f64, others: &[Thing]) -> Controls {
        let ([x, y, z], v, (fx, fz)) = (own.at, own.speed, own.heading.sin_cos());
        let mut i = Controls { throttle: 0.0, brake: 0.0, steer: 0.0, handbrake: 0.0 };
        if self.back > 0.0 { self.back -= dt; return Controls { brake: 1.0, steer: self.side, ..i }; }
        // round whatever stands or drives slower in front
        let mut off = 0.0;
        let look = 6.0 + v.abs() * 1.1;
        for o in others {
            let (dx, dz) = (o.at[0] - x, o.at[1] - z);
            let (a, side, w) = (dx * fx + dz * fz, dx * fz - dz * fx, (own.width + o.width) / 2.0 + 0.7);
            if a < 1.0 || a > look + 3.0 || side.abs() > w { continue; }
            let ov = o.speed[0] * fx + o.speed[1] * fz;
            if ov > v + 1.0 { continue; }
            let gap = a - (own.length + o.length) / 2.0;
            let way = if side > 0.0 { -1.0 } else { 1.0 };
            off = way * (w - side.abs() + 0.6);
            let q = side + way * w;
            if city.collide(x + fx * a + fz * q, z + fz * a - fx * q, 0.9, y).is_some() { off = -off; }
            if gap < (v - ov) * 0.9 + 1.5 { want = want.min((ov + gap * 0.7).max(2.5)); }
            if o.person { want = want.min((gap - 2.0).max(0.0) * 0.8); }
        }
        self.dodge += (off - self.dodge) * (dt * 5.0).min(1.0);
        let (ax, az) = (aim[0] + fz * self.dodge - x, aim[1] - fx * self.dodge - z);
        let (a, far) = (wrap(ax.atan2(az) - own.heading), ax.hypot(az));
        // a wall straight ahead: to the open side
        let mut turn = a;
        self.tick = self.tick.wrapping_add(1);
        if v > 3.0 && self.tick.is_multiple_of(3) { let d = 4.0 + v * 0.35; self.wall = city.collide(x + fx * d, z + fz * d, 0.8, y).is_some(); }
        if v > 3.0 && self.wall {
            let hit = |b: f64| city.collide(x + (own.heading + b).sin() * 8.0, z + (own.heading + b).cos() * 8.0, 0.8, y).is_some();
            let (l, r) = (hit(0.5), hit(-0.5));
            if l != r { turn = if l { a.min(-0.35) } else { a.max(0.35) }; }
            want = want.min((v * 0.8).max(5.0));
        }
        // the angle of the wheels that leads through the point
        let angle = (2.0 * 2.62 * turn.clamp(-1.5, 1.5).sin()).atan2(far.max(4.0));
        i.steer = (angle * (1.9 + v.abs() * 0.05) * if turn.abs() > 1.2 { 2.0 } else { 1.0 }).clamp(-1.0, 1.0);
        if a.abs() > 1.8 && v > 6.0 && far < 90.0 { return Controls { steer: a.signum(), handbrake: 1.0, ..i }; } // it went past: swings the tail round
        if a.abs() > 1.5 { want = want.min(4.5); }
        if a.abs() > 2.2 && far < 22.0 && v.abs() < 6.0 { self.back = 1.1; self.side = if a > 0.0 { -1.0 } else { 1.0 }; }
        let e = want - v;
        i.throttle = if want < 0.3 { 0.0 } else { (e * 0.45).clamp(0.0, 1.0) };
        i.brake = if want < 0.3 { (v > 0.3) as u8 as f64 } else if e < -1.2 { (-e * 0.16).clamp(0.0, 1.0) } else { 0.0 };
        if want < 0.3 && v.abs() < 0.6 { i.handbrake = 1.0; }
        if want > 2.0 && v.abs() < 0.9 {
            self.stuck += dt;
            if self.stuck > 1.1 { self.stuck = 0.0; self.tries += 1; self.back = 1.2 + (self.tries % 4) as f64 * 0.14; self.side = if self.tries.is_multiple_of(3) { 1.0 } else { -1.0 } * if a < 0.0 { -1.0 } else { 1.0 }; }
        } else { self.stuck = (self.stuck - dt).max(0.0); if v > 7.0 { self.tries = 0; } }
        i
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::{Car as Body, Hit, Surface, car};

    struct Open;
    impl World for Open {
        fn height_at(&self, _: f64, _: f64, _: f64) -> f64 { 0.0 }
        fn collide(&self, _: f64, _: f64, _: f64, _: f64) -> Option<Hit> { None }
        fn surface_at(&self, _: f64, _: f64, _: f64) -> Surface { Surface::Asphalt }
    }
    fn own(c: &Body) -> Car { let o = c.origin(); Car { at: o, heading: c.heading(), speed: c.speed(), width: 1.7, length: 4.5 } }

    #[test]
    fn a_track_is_found_again() {
        let mut t = Trail::default();
        for i in 0..2000 { let a = i as f64 / 60.0; t.add(a * 12.0, (a * 0.4).sin() * 40.0); }
        assert!(t.len() <= MOST);
        let s = t.end() - 60.0;
        let p = t.point(s);
        assert!((t.find(p[0], p[1], 9.0).unwrap() - s).abs() < 6.0);
        assert!((0..40).any(|k| bend_speed(&t, t.end() - 400.0 + k as f64 * 10.0, 20.0, 9.0) < 40.0));
        t.add(9e3, 0.0); // jumped to another place
        assert_eq!(t.len(), 1);
    }

    /// Follows a bent track and catches up, then stops behind a person
    #[test]
    fn follows_and_stops() {
        let (mut t, mut car, mut c) = (Trail::default(), Body::new(&Open, &car("ppx").spec, 0.0, -30.0, 0.0), Chaser::default());
        let dt = 1.0 / 60.0;
        let (mut x, mut z, mut h, mut near) = (0.0f64, 0.0f64, 0.0f64, 1e9f64);
        for i in 0..60 * 40 {
            h += (i as f64 / 200.0).sin() * 0.25 * dt;
            (x, z) = (x + h.sin() * 15.0 * dt, z + h.cos() * 15.0 * dt);
            t.add(x, z);
            let o = own(&car);
            let s = t.find(o.at[0], o.at[2], 11.0).unwrap_or(0.0);
            let p = t.point(s + 5.0 + o.speed * 0.55);
            let want = bend_speed(&t, s, o.speed, 9.0).min(24.0).min(if t.end() - s < 12.0 { 14.0 } else { 24.0 });
            car.step(&Open, dt, &c.step(dt, &Open, o, [p[0], p[1]], want, &[]));
            near = near.min((x - car.origin()[0]).hypot(z - car.origin()[2]));
        }
        assert!(near < 16.0, "{near}");
        let o = own(&car);
        let man = [o.at[0] + o.heading.sin() * 40.0, o.at[2] + o.heading.cos() * 40.0];
        for _ in 0..60 * 12 { let o = own(&car); car.step(&Open, dt, &c.step(dt, &Open, o, [man[0] + o.heading.sin() * 30.0, man[1] + o.heading.cos() * 30.0], 12.0, &[Thing { at: man, speed: [0.0; 2], width: 0.9, length: 0.9, person: true }])); }
        let o = own(&car);
        assert!((man[0] - o.at[0]).hypot(man[1] - o.at[2]) > 2.4 || (o.at[0] - man[0]).abs() > 1.0, "ran over");
    }
}
