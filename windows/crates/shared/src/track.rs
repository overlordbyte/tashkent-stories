//! A race track: the middle line of real streets, from the browser game (public/city/racing/tracks.json). Distances are metres from the start line;
//! a circuit counts on over the laps, and behind the start line they are negative.

use crate::nav::Route;
use serde::Deserialize;

#[derive(Deserialize)]
struct Def { name: String, r#loop: bool, laps: u32, lead: usize, runs: Vec<[i32; 3]>, pts: Vec<i32> }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot { pub x: f64, pub z: f64, pub heading: f64, pub width: f64 }

pub struct Track { pub name: String, pub circuit: bool, pub lap: f64, pub laps: u32, pub total: f64, points: Vec<([f64; 2], f64)>, dist: Vec<f64>, zero: f64, /// checkpoints of one lap; the last one is the line
    pub gates: Vec<f64>, /// of one lap: where it begins, where it ends, 1 to the left and -1 to the right
    pub corners: Vec<(f64, f64, f64)> }

fn wrap(a: f64) -> f64 { a.sin().atan2(a.cos()) }
/// About so many metres between two checkpoints
const EVERY: f64 = 420.0;

/// Every track there is, in the order of the first choice of a race
fn defs() -> Vec<Def> { serde_json::from_str(include_str!("../../../../public/city/racing/tracks.json")).expect("tracks.json") }

impl Track {
    /// `laps`: 0 takes as many as suit the track
    pub fn new(n: usize, laps: u32) -> Track {
        let mut all = defs();
        let d = all.swap_remove(n % all.len());
        let widths = d.runs.iter().flat_map(|r| std::iter::repeat_n(r[1] as f64 / 10.0, r[0] as usize));
        let (mut x, mut z) = (0, 0);
        let mut points: Vec<([f64; 2], f64)> = d.pts.chunks_exact(2).zip(widths.chain(std::iter::repeat(8.0))).map(|(p, w)| { x += p[0]; z += p[1]; ([x as f64 / 10.0, z as f64 / 10.0], w) }).collect();
        if d.r#loop { points.push(points[0]); }
        let mut dist = vec![0.0; points.len()];
        for i in 1..points.len() { let (a, b) = (points[i - 1].0, points[i].0); dist[i] = dist[i - 1] + (b[0] - a[0]).hypot(b[1] - a[1]); }
        let end = dist[dist.len() - 1];
        let zero = dist[d.lead];
        let (lap, laps) = if d.r#loop { (end, if laps == 0 { d.laps } else { laps }) } else { (end - zero, 1) };
        let mut t = Track { name: d.name.replace(['ʻ', 'ʼ'], "‘"), circuit: d.r#loop, lap, laps, total: lap * laps as f64, points, dist, zero, gates: Vec::new(), corners: Vec::new() };
        t.corners = t.bends();
        t.gates = t.checkpoints();
        t
    }
    fn end(&self) -> f64 { self.dist[self.dist.len() - 1] }
    pub fn at(&self, s: f64) -> Spot { self.beside(s, 0.0) }
    /// `side`: metres to the right
    pub fn beside(&self, s: f64, side: f64) -> Spot {
        let s = s + self.zero;
        let d = if self.circuit { s.rem_euclid(self.lap) } else { s.clamp(0.0, self.end()) };
        let i = self.dist.partition_point(|q| *q < d).clamp(1, self.dist.len() - 1);
        let ((a, width), (b, _), l) = (self.points[i - 1], self.points[i], (self.dist[i] - self.dist[i - 1]).max(1e-6));
        let (u, tx, tz) = ((d - self.dist[i - 1]) / l, (b[0] - a[0]) / l, (b[1] - a[1]) / l);
        Spot { x: a[0] + tx * l * u - tz * side, z: a[1] + tz * l * u + tx * side, heading: tx.atan2(tz), width }
    }
    /// The closest place, looked for only around `near`, so that a street used twice is not confused: how far along and how far beside
    pub fn locate(&self, x: f64, z: f64, near: f64) -> (f64, f64) {
        let (mut best, mut low) = (near, f64::MAX);
        let mut s = near - 90.0;
        while s < near + 160.0 {
            if self.circuit || (0.0..self.end()).contains(&(s + self.zero)) {
                let (a, b) = (self.at(s), self.at(s + 6.0));
                let (dx, dz) = (b.x - a.x, b.z - a.z);
                let u = (((x - a.x) * dx + (z - a.z) * dz) / (dx * dx + dz * dz).max(1e-6)).clamp(0.0, 1.0);
                let d = (a.x + dx * u - x).hypot(a.z + dz * u - z);
                if d < low - 0.01 { (low, best) = (d, s + u * 6.0); }
            }
            s += 6.0;
        }
        (best, low)
    }
    /// Places where the direction changes by more than 35 degrees within a short way
    fn bends(&self) -> Vec<(f64, f64, f64)> {
        let mut corners: Vec<(f64, f64, f64)> = Vec::new();
        let mut s = 0.0;
        while s < self.lap {
            let a = wrap(self.at(s + 21.0).heading - self.at(s - 21.0).heading);
            if a.abs() >= 0.6 { match corners.last_mut() { Some(c) if s - c.1 < 24.0 && c.2 == a.signum() => c.1 = s, _ => corners.push((s, s, a.signum())) } }
            s += 6.0;
        }
        corners
    }
    /// The next corner after `s`: how far it is, and whether it goes to the left
    pub fn corner(&self, s: f64) -> Option<(f64, bool)> {
        let base = (s / self.lap).floor().max(0.0) * self.lap;
        (0..2).flat_map(|k| self.corners.iter().map(move |c| (base + k as f64 * self.lap + c.0 + 15.0 - s, c.2 > 0.0))).find(|c| c.0 > 0.0).filter(|c| s + c.0 < self.total)
    }
    /// Evenly spread, but never inside a corner
    fn checkpoints(&self) -> Vec<f64> {
        let count = ((self.lap / EVERY).round() as usize).max(3);
        let mut gates: Vec<f64> = Vec::new();
        for i in 1..count {
            let mut s = self.lap * i as f64 / count as f64;
            if let Some(c) = self.corners.iter().find(|c| s > c.0 - 35.0 && s < c.1 + 35.0) { s = c.1 + 45.0; }
            if s <= self.lap - 120.0 && s >= gates.last().copied().unwrap_or(0.0) + 120.0 { gates.push(s); }
        }
        gates.push(self.lap);
        gates
    }
    /// Checkpoints of the whole race
    pub fn all(&self) -> usize { self.gates.len() * self.laps as usize }
    /// How far checkpoint `k` is, counted over all laps from 0
    pub fn gate(&self, k: usize) -> f64 { (k / self.gates.len()) as f64 * self.lap + self.gates[k % self.gates.len()] }
    /// How far along the place number `k` of the starting grid is, and how far to the right: two columns, 0 is in front on the left
    pub fn slot(&self, k: usize) -> (f64, f64) {
        let side = (self.at(-8.0).width / 4.0).min(2.7);
        (-9.0 - (k / 2) as f64 * 9.0 - (k % 2) as f64 * 4.0, if k % 2 == 1 { side } else { -side })
    }
    /// The whole race as one way from `from`, for whoever drives by themselves
    pub fn road(&self, from: f64) -> Route {
        let n = ((self.total + 60.0 - from) / 3.0) as usize;
        let spots: Vec<Spot> = (0..n).map(|i| self.at(from + i as f64 * 3.0)).filter({ let mut was: Option<Spot> = None; move |p| { let new = was.is_none_or(|w| (w.x - p.x).hypot(w.z - p.z) > 0.5); if new { was = Some(*p); } new } }).collect();
        Route::line(spots.iter().map(|p| [p.x, p.z]).collect(), &spots.iter().map(|p| p.width).collect::<Vec<_>>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tracks_are_whole() {
        let names = crate::games::KINDS[crate::games::RACE as usize].choices[0].values;
        assert_eq!(defs().len(), names.len());
        for (i, (_, name)) in names.iter().enumerate() {
            let t = Track::new(i, 0);
            assert!(name.starts_with(&t.name), "{name} {}", t.name);
            assert!(t.gates.windows(2).all(|g| g[1] - g[0] >= 100.0) && t.gates.len() >= 3);
            assert_eq!(t.gate(t.all() - 1), t.total);
            // whoever drives along the line is always found, also over the start line
            let mut s = 0.0;
            for k in 0..(t.total / 20.0) as usize { let p = t.at(k as f64 * 20.0); let (q, off) = t.locate(p.x, p.z, s); assert!(off < 2.0 && (q - k as f64 * 20.0).abs() < 9.0, "{name} {k}: {q} {off}"); s = q; }
            // the grid is on the street, nobody stands in anybody
            let grid: Vec<Spot> = (0..8).map(|k| { let (s, side) = t.slot(k); t.beside(s, side) }).collect();
            for a in 0..8 { for b in 0..a { let d = (grid[a].x - grid[b].x).hypot(grid[a].z - grid[b].z); assert!(d > 3.0, "{name} {a} {b}: {d} {:?}", (grid[a], grid[b])); } }
            assert!((t.road(-20.0).length() - t.total - 78.0).abs() < 90.0);
        }
        assert_eq!(Track::new(7, 5).laps, 1);
    }
}
