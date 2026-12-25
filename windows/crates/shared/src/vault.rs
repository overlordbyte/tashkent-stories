//! A hall with rooms far below the city, behind the door of a house: its floor and its walls, as people, bullets and the camera feel them.
//! The game puts one into its town; who is at this depth and between these walls has nothing to do with the streets above.

use crate::physics::Hit;

/// As deep as the hall of the garage, which is somewhere else
pub const DEEP: f64 = -1500.0;
/// Walls: from side to side, from ahead to ahead, and how high; measured from the door, `side` to the left of whoever steps out, `ahead` towards the street
pub type Wall = [f64; 5];

#[derive(Default, Clone, Debug)]
pub struct Vault { at: [f64; 2], turn: [f64; 2], pub walls: Vec<Wall>, /// the last of the walls: how it is while the round door is shut, and when it is open
    door: [Wall; 2], pub open: bool, /// how high the hall is, and the rooms behind `back`
    high: [f64; 2], back: f64, reach: [f64; 4] }
impl Vault {
    pub fn new(at: [f64; 2], heading: f64, walls: Vec<Wall>, door: [Wall; 2], high: [f64; 2], back: f64) -> Vault {
        let (s, c) = heading.sin_cos();
        let mut reach = [f64::MAX, f64::MIN, f64::MAX, f64::MIN];
        for w in &walls { reach = [reach[0].min(w[0]), reach[1].max(w[1]), reach[2].min(w[2]), reach[3].max(w[3])]; }
        Vault { at, turn: [s, c], walls, door, open: false, high, back, reach }
    }
    pub fn local(&self, x: f64, z: f64) -> [f64; 2] { let ([s, c], a, b) = (self.turn, x - self.at[0], z - self.at[1]); [a * c - b * s, a * s + b * c] }
    pub fn point(&self, side: f64, ahead: f64) -> [f64; 2] { let [s, c] = self.turn; [self.at[0] + side * c + ahead * s, self.at[1] - side * s + ahead * c] }
    pub fn has(&self, x: f64, z: f64, y: f64) -> bool {
        if self.walls.is_empty() || (y - DEEP).abs() > 30.0 { return false; }
        let ([a, b], r) = (self.local(x, z), self.reach);
        a > r[0] - 1.0 && a < r[1] + 1.0 && b > r[2] - 1.0 && b < r[3] + 1.0
    }
    fn all(&self) -> impl Iterator<Item = &Wall> { self.walls.iter().chain([&self.door[self.open as usize]]) }
    /// As `World::collide`: where a round thing of this size is pushed to
    pub fn collide(&self, x: f64, z: f64, r: f64, y: f64) -> Option<Hit> {
        let ([mut a, mut b], h) = (self.local(x, z), y - DEEP);
        let mut hit = None;
        for _ in 0..2 { for w in self.all() {
            if h > w[4] { continue; }
            let (u, v) = (a.clamp(w[0], w[1]), b.clamp(w[2], w[3]));
            let d = (a - u).hypot(b - v);
            if d >= r { continue; }
            if d > 1e-6 { let n = [(a - u) / d, (b - v) / d]; (a, b, hit) = (u + n[0] * r, v + n[1] * r, Some(n)); }
            else { // inside of it: out by the nearest side
                let (_, n, p) = [(a - w[0], [-1.0, 0.0], [w[0] - r, b]), (w[1] - a, [1.0, 0.0], [w[1] + r, b]), (b - w[2], [0.0, -1.0], [a, w[2] - r]), (w[3] - b, [0.0, 1.0], [a, w[3] + r])].into_iter().min_by(|p, q| p.0.total_cmp(&q.0)).unwrap();
                ([a, b], hit) = (p, Some(n));
            }
        } }
        let n = hit?;
        let ([x, z], [s, c]) = (self.point(a, b), self.turn);
        Some(Hit { x, z, nx: n[0] * c + n[1] * s, nz: -n[0] * s + n[1] * c })
    }
    /// May a camera be here
    pub fn room(&self, x: f64, y: f64, z: f64) -> bool {
        let ([a, b], h) = (self.local(x, z), y - DEEP);
        let top = self.high[(b < self.back) as usize] - 0.2;
        h > 0.15 && h < top && !self.all().any(|w| h < w[4] + 0.1 && a > w[0] - 0.22 && a < w[1] + 0.22 && b > w[2] - 0.22 && b < w[3] + 0.22)
    }
    /// Nothing between two people of this height
    pub fn sees(&self, a: [f64; 2], b: [f64; 2]) -> bool { self.open_way(a, b, 0.05, 1.4) }
    /// Somebody can walk straight there, past the counter too
    pub fn walks(&self, a: [f64; 2], b: [f64; 2]) -> bool { self.open_way(a, b, 0.25, 0.5) }
    fn open_way(&self, a: [f64; 2], b: [f64; 2], r: f64, y: f64) -> bool {
        let n = ((a[0] - b[0]).hypot(a[1] - b[1]) / 0.4).ceil() as i32;
        (1..n).all(|i| { let k = i as f64 / n as f64; self.collide(a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, r, DEEP + y).is_none() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rooms() -> Vault { Vault::new([600.0, -400.0], 0.5, vec![[-10.3, -10.0, -15.0, 0.0, 99.0], [10.0, 10.3, -15.0, 0.0, 99.0], [-10.0, 10.0, 0.0, 0.3, 99.0], [-10.0, 5.0, -15.3, -15.0, 99.0], [-10.0, 4.0, -11.5, -10.5, 1.1]], [[5.0, 10.0, -15.3, -15.0, 99.0], [9.9, 10.0, -15.0, -14.0, 99.0]], [5.0, 3.2], -15.0) }

    #[test]
    fn walls_hold_and_the_street_above_is_free() {
        let mut v = rooms();
        let [x, z] = v.point(0.0, -5.0);
        assert!(v.has(x, z, DEEP) && !v.has(x, z, 0.0) && !v.has(x + 90.0, z, DEEP) && !Vault::default().has(0.0, 0.0, DEEP));
        assert!(v.collide(x, z, 0.3, DEEP + 0.9).is_none());
        let [x, z] = v.point(9.9, -5.0);
        let h = v.collide(x, z, 0.3, DEEP + 0.9).unwrap();
        let [a, b] = v.local(h.x, h.z);
        assert!((a - 9.7).abs() < 1e-6 && (b + 5.0).abs() < 1e-6, "{a} {b}");
        // the counter stops legs, but neither eyes nor bullets
        let [x, z] = v.point(0.0, -11.0);
        assert!(v.collide(x, z, 0.3, DEEP + 0.9).is_some() && v.collide(x, z, 0.3, DEEP + 1.4).is_none());
        assert!(v.sees(v.point(0.0, -5.0), v.point(0.0, -14.0)) && !v.sees(v.point(7.0, -5.0), v.point(7.0, -18.0)));
        v.open = true;
        assert!(v.sees(v.point(7.0, -5.0), v.point(7.0, -18.0)));
    }
}
