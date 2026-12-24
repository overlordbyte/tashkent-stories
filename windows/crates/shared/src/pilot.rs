//! Drives a car along ways of `nav.rs`, after `missions/driver.js` of the browser game: keeps its lane, slows for bends and for whoever is in front, and frees itself when stuck.

use crate::nav::{Route, wrap};
use crate::physics::Controls;

/// Another car: where it is and how fast it goes, x and z
#[derive(Clone, Copy, Debug)]
pub struct Other { pub at: [f64; 2], pub speed: [f64; 2] }
/// The car that is driven
#[derive(Clone, Copy, Debug)]
pub struct Own { pub at: [f64; 2], pub heading: f64, pub speed: f64, pub lock: f64, pub flipped: bool }
/// What to do now. `Put` asks to be placed on the street again: x, z, heading
#[derive(Clone, Copy, Debug)]
pub enum Do { Drive(Controls), Put([f64; 3]) }

pub struct Pilot {
    routes: Vec<Route>, k: usize, s: f64, pub limit: f64, /// how hard it takes corners, m/s2, and a factor on top
    grip: f64, brave: f64, pub halt: bool, pub done: bool, passed: f64, /// metres to the right of the middle; none: its own lane
    pub side: Option<f64>, /// the way never ends: somebody adds to it in time
    pub endless: bool,
    mark: f64, idle: f64, stuck: f64, back: f64, tries: u8, dodge: f64, steer: f64, lost: f64,
}
const END: f64 = 7.0;
const DECEL: f64 = 5.5;
const STOP: Controls = Controls { throttle: 0.0, brake: 0.0, steer: 0.0, handbrake: 1.0 };

impl Pilot {
    pub fn new(routes: Vec<Route>, limit: f64, grip: f64, brave: f64) -> Pilot {
        Pilot { routes, k: 0, s: 0.0, limit, grip, brave, halt: false, done: false, passed: 0.0, side: None, endless: false, mark: 0.0, idle: 0.0, stuck: 0.0, back: 0.0, tries: 0, dodge: 0.0, steer: 0.0, lost: 0.0 }
    }
    /// Metres still to go
    pub fn left(&self) -> f64 { self.routes[self.k..].iter().map(Route::length).sum::<f64>() - self.s }
    /// Metres to go from a place beside the way, looked for from `gone` metres after the start: tells who is ahead in a race
    pub fn left_from(&self, gone: f64, x: f64, z: f64) -> f64 {
        let (mut best, mut low, mut start) = (gone, f64::MAX, 0.0);
        for r in &self.routes {
            let s = gone - start;
            if s < r.length() + 60.0 && s > -420.0 { let a = r.near(x, z, s.clamp(0.0, r.length())); if a.off < low { (best, low) = (start + a.s, a.off); } }
            start += r.length();
        }
        start - best
    }
    /// Somebody at this place who drives the same way after it
    pub fn trail(&self, x: f64, z: f64) -> Pilot {
        let (mut k, mut s, mut low) = (0, 0.0, f64::MAX);
        for i in self.k.saturating_sub(1)..=self.k { for j in 0..=(self.routes[i].length() / 400.0) as usize {
            let a = self.routes[i].near(x, z, j as f64 * 400.0);
            if a.off < low - 0.5 { (k, s, low) = (i, a.s, a.off); }
        } }
        let mut p = Pilot::new(self.routes.clone(), self.limit, 5.2, 1.0);
        (p.k, p.s, p.endless) = (k, s, true);
        p
    }
    /// True when an endless way needs another piece
    pub fn wants_more(&self) -> bool { self.endless && self.left() < 400.0 }
    pub fn end(&self) -> crate::nav::Place { let r = &self.routes[self.routes.len() - 1]; r.at(r.length()) }
    pub fn add(&mut self, r: Route) { self.routes.push(r); }
    /// Begins `s` metres along the way
    pub fn place(&mut self, s: f64) -> [f64; 3] { self.s = s; let p = self.point(s); [p.0, p.1, p.2] }

    fn point(&self, mut d: f64) -> (f64, f64, f64) {
        let mut k = self.k;
        while d > self.routes[k].length() && k + 1 < self.routes.len() { d -= self.routes[k].length(); k += 1; }
        let p = self.routes[k].at(d);
        let half = p.road.width / 2.0;
        let lane = self.side.unwrap_or(if p.road.one_way { 0.0 } else { half / 2.0 });
        let o = (lane + self.dodge).max(if p.road.one_way { 1.2 - half } else { -1.0 }).min(half - 1.1);
        (p.x - p.heading.cos() * o, p.z + p.heading.sin() * o, p.heading)
    }

    /// How fast the street ahead allows: every bend within braking distance counts
    fn pace(&self, v: f64) -> f64 {
        let mut top = self.limit;
        let far = 14.0 + v * v / (DECEL * 1.6);
        let (mut h, mut d) = (self.point(self.s + 2.0).2, 8.0);
        while d < far {
            let q = self.point(self.s + d).2;
            let bend = wrap(q - h).abs();
            h = q;
            if bend > 0.12 {
                let corner = ((self.grip * (9.0 / bend).clamp(5.0, 200.0)).sqrt() * self.brave).max(4.2);
                top = top.min((corner * corner + 2.0 * DECEL * (d - 6.0).max(0.0)).sqrt());
            }
            d += 6.0;
        }
        top
    }

    /// `seen`: the player looks at the car, so it must not jump to another place
    pub fn step(&mut self, dt: f64, own: Own, others: &[Other], seen: bool) -> Do {
        let ([x, z], v) = (own.at, own.speed);
        let at = self.routes[self.k].near(x, z, self.s);
        self.s = at.s.max(self.s - 4.0);
        if self.routes[self.k].length() - self.s < 6.0 && self.k + 1 < self.routes.len() { self.passed += self.routes[self.k].length(); self.k += 1; self.s = 0.0; }
        if self.left() < END && !self.endless { self.done = true; }
        if self.halt || self.done { return Do::Drive(Controls { brake: if v.abs() > 0.8 { 0.8 } else { 0.0 }, handbrake: (v.abs() < 1.0) as u8 as f64, ..STOP }); }
        let mut top = self.pace(v.max(0.0));
        if !self.endless && self.k == self.routes.len() - 1 { top = top.min((6.4 * (self.left() - END + 2.0).max(0.0)).sqrt() + 1.0); }
        // others in the way: pass on the free side, otherwise slow down behind them
        let (s, c) = own.heading.sin_cos();
        let mut want = 0.0;
        for o in others {
            let (dx, dz) = (o.at[0] - x, o.at[1] - z);
            let (f, l) = (dx * s + dz * c, dx * c - dz * s);
            if f < 1.0 || f > 10.0 + v * 1.7 || l.abs() > 2.6 { continue; }
            let ov = o.speed[0] * s + o.speed[1] * c;
            if ov > v + 1.0 { continue; }
            want = if l > 0.0 { 2.9 } else { -2.9 };
            if f < 6.0 + v * 0.7 && l.abs() < 1.9 { top = top.min((ov + (f - 6.0) * 0.5).max(2.5)); }
        }
        self.dodge += (want - self.dodge).clamp(-dt * 3.2, dt * 3.2);
        let look = self.point(self.s + 4.5 + v.max(0.0) * 0.55);
        let a = wrap((look.0 - x).atan2(look.1 - z) - own.heading);
        let reach = (look.0 - x).hypot(look.1 - z);
        if self.back > 0.0 { self.back -= dt; return Do::Drive(Controls { brake: 0.8, steer: -a.signum() * 0.8, handbrake: 0.0, ..STOP }); }
        let to = ((5.0 * a.sin()).atan2(reach.max(3.0)) / own.lock * 1.15).clamp(-1.0, 1.0);
        self.steer += (to - self.steer).clamp(-dt * 5.0, dt * 5.0);
        if a.abs() > 1.2 { top = top.min(5.0); }
        // stuck, going round in circles, or far off
        if v.abs() < 0.9 && top > 2.0 { self.stuck += dt; } else { self.stuck = (self.stuck - dt * 2.0).max(0.0); if v > 6.0 { self.tries = 0; } }
        let covered = self.passed + self.s;
        if covered > self.mark + 4.0 || covered < self.mark - 40.0 { (self.mark, self.idle) = (covered, 0.0); }
        else if top > 2.0 { self.idle += dt; if self.idle > 5.0 { (self.idle, self.stuck) = (1.0, 3.0); } }
        let mut again = false;
        if self.stuck > 2.2 { self.stuck = 0.0; self.tries += 1; if self.tries < 3 { self.back = 1.5; } else { again = true; } }
        if at.off > 45.0 || own.flipped { self.lost += dt; again |= self.lost > 3.0; } else if at.off < 20.0 { self.lost = 0.0; }
        if again {
            if seen { (self.back, self.tries) = (1.2, 2); }
            else { (self.tries, self.lost, self.steer) = (0, 0.0, 0.0); let s = (self.s + 6.0).min(self.routes[self.k].length()); return Do::Put(self.place(s)); }
        }
        let e = top - v;
        Do::Drive(Controls { throttle: if e > 0.0 { (0.25 + e * 0.35).clamp(0.0, 1.0) } else { 0.0 }, brake: if e < -1.0 { (-e * 0.16).clamp(0.0, 1.0) } else { 0.0 }, steer: self.steer, handbrake: 0.0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::tests::CENTRE;
    use crate::physics::{Car, car as model, Hit, Surface, World};

    struct Open;
    impl World for Open {
        fn height_at(&self, _: f64, _: f64, _: f64) -> f64 { 0.0 }
        fn collide(&self, _: f64, _: f64, _: f64, _: f64) -> Option<Hit> { None }
        fn surface_at(&self, _: f64, _: f64, _: f64) -> Surface { Surface::Asphalt }
    }

    /// Follows real streets to the end, in its lane, at a sensible pace
    #[test]
    fn drives_across_the_centre() {
        for (from, to) in [([58.0, 159.0], [626.0, 2110.0]), ([-1624.0, -483.0], [-404.0, 2233.0]), ([221.0, -810.0], [-2541.0, -44.0])] {
            let r = CENTRE.route(from, None, to, 3).unwrap();
            let (length, seconds) = (r.length(), r.seconds);
            let mut p = Pilot::new(vec![r.clone()], 22.0, 5.2, 1.0);
            let [x, z, h] = p.place(0.0);
            let mut car = Car::new(&Open, &model("cobalt").spec, x, z, h);
            let (mut t, mut worst, mut last) = (0.0, 0.0f64, 0.0);
            while !(p.done && car.speed().abs() < 0.5) {
                let o = car.origin();
                let own = Own { at: [o[0], o[2]], heading: car.heading(), speed: car.speed(), lock: car.spec.steer_lock, flipped: car.upside_down() };
                match p.step(1.0 / 60.0, own, &[], false) { Do::Drive(c) => car.step(&Open, 1.0 / 60.0, &c), Do::Put(_) => panic!("lost its way") }
                let on = r.near(o[0], o[2], last);
                (last, worst) = (on.s, worst.max(on.off));
                t += 1.0 / 60.0;
                assert!(t < seconds * 3.0 + 60.0, "still {:.0} m to go", p.left());
            }
            println!("{length:.0} m in {t:.0} s (planned {seconds:.0}), at most {worst:.1} m from the middle");
            assert!(worst < 16.0 && p.left() < 9.0);
        }
    }
}
