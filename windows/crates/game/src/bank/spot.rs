//! Where the bank stands: a wide front with columns that leans on a tall house. The same as public/city/bank/spot.js.

use crate::places::spots::{Kind, Spot};
use std::f32::consts::PI;

pub const NAME: &str = "Yostiq bank";
/// Of the front: width, depth behind the wall, height, and how far the porch with its columns reaches out
pub const SIZE: [f64; 4] = [12.6, 0.8, 7.0, 2.2];
/// The ring is so far in front of the door
pub const PAD: f64 = 3.6;
/// Of the columns: how far from the middle, how thick, and how far before the wall
pub const COLUMNS: ([f64; 6], f64, f64) = ([-5.7, -3.75, -1.8, 1.8, 3.75, 5.7], 0.34, 1.75);
pub const AT: Spot = Spot { kind: Kind::Firm, n: 9, name: NAME, x: 608.86, z: -389.32, heading: 0.535 };

/// Behind the door: where one stands after coming in, and before the door of the vault. Side and ahead, as all that follows
pub const INSIDE: [f64; 2] = [0.0, -1.7];
pub const SAFE: [f64; 2] = [7.0, -17.9];
/// Who is in the hall: model, side, ahead, where they look (0: to the street)
type One = (&'static str, f64, f64, f32);
pub const CLERKS: [One; 3] = [("f16", -7.6, -12.3, 0.0), ("f5", -3.5, -12.3, 0.0), ("f15", 0.6, -12.3, 0.0)];
pub const GUARDS: [One; 2] = [("m19", -2.4, -1.5, 2.9), ("m20", 5.4, -12.4, 0.5)];
pub const GUESTS: [One; 5] = [("m2", -7.5, -9.7, PI), ("f1", -3.4, -9.75, PI), ("m13", 0.7, -9.7, PI), ("f7", -8.7, -8.2, 0.6), ("m5", 7.3, -6.1, PI)];
/// Two officers come in by the door
pub const ENTRY: [[f64; 2]; 2] = [[-0.7, -1.2], [0.7, -1.2]];
/// Somebody who walks from one part to another goes through these
pub const WAY: [[f64; 2]; 5] = [[4.6, -9.6], [6.6, -11.2], [7.0, -14.6], [7.0, -18.6], [7.0, -20.4]];

/// The walls that keep people out of the house and its columns, as the city keeps them
pub fn walls() -> Vec<f32> {
    let [w, d, h, _] = SIZE;
    let mut all = Vec::new();
    let mut round = |side: [f64; 2], ahead: [f64; 2]| { let c = [[side[0], ahead[1]], [side[1], ahead[1]], [side[1], ahead[0]], [side[0], ahead[0]]].map(|p| AT.point(p[0], p[1])); for i in 0..4 { let (a, b) = (c[i], c[(i + 1) % 4]); all.extend([a[0] as f32, a[1] as f32, b[0] as f32, b[1] as f32, h as f32]); } };
    round([-w / 2.0, w / 2.0], [-d, 0.0]);
    let (sides, r, ahead) = COLUMNS;
    for s in sides { round([s - r, s + r], [ahead - r, ahead + r]); }
    all
}

/// How far somebody is from the way between the ring and the door
pub fn reach(x: f64, z: f64) -> f64 { let ((s, c), dx, dz) = (AT.heading.sin_cos(), x - AT.x, z - AT.z); let ahead = dx * s + dz * c; (dx * c - dz * s).hypot(ahead - ahead.clamp(0.0, PAD)) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::places::spots::tests::Tall;
    use shared::{city::City, physics::World};

    /// Nothing stands where the bank and its yard are, the house behind is higher, and a street is near: the tests of the shops, for a wider front
    fn trouble(c: &City, things: &[[f64; 2]], tall: &Tall, p: &Spot) -> Option<String> {
        let ([w, d, h, _], steps) = (SIZE, |a: f64, b: f64, n: usize| (0..=n).map(move |i| a + (b - a) * i as f64 / n as f64));
        let half = w / 2.0;
        for side in steps(-half - 0.2, half + 0.2, 26) {
            let [x, z] = p.point(side.clamp(-half + 0.1, half - 0.1), -d);
            let t = tall.at(x, z);
            if t < h as f32 + 0.3 { return Some(format!("no house behind at {side:.1}: {t:.1} m")); }
            for ahead in steps(0.55 - d, 7.0, 15) {
                let [x, z] = p.point(side, ahead);
                if c.collide(x, z, 0.32, 1.0).is_some() { return Some(format!("a wall at {side:.1}, {ahead:.1}")); }
                if c.height_at(x, z, 0.0).abs() > 0.05 { return Some("not level".into()); }
                if ahead < 4.5 && c.road_at(x, z, 0.0).is_some_and(|(r, d)| d < r.width as f64 / 2.0 + if r.rank >= 2 { 0.5 } else { 0.0 }) { return Some(format!("a street at {side:.1}, {ahead:.1}")); }
            }
        }
        for t in things {
            let ((s, k), dx, dz) = (p.heading.sin_cos(), t[0] - p.x, t[1] - p.z);
            let (side, ahead) = (dx * k - dz * s, dx * s + dz * k);
            if side.abs() < half + 0.9 && ahead > -d - 0.6 && ahead < 6.0 { return Some(format!("a tree or a lamp at {side:.1}, {ahead:.1}")); }
        }
        let near = (4..34).any(|a| { let [x, z] = p.point(0.0, a as f64); c.road_at(x, z, 0.0).is_some_and(|(r, d)| r.rank >= 2 && r.a[2] == 0.0 && r.b[2] == 0.0 && d < r.width as f64 / 2.0) });
        (!near).then(|| "no street in front".into())
    }

    #[test]
    fn the_bank_stands_on_free_ground() {
        let (c, things, _) = crate::city::ground();
        assert!(AT.inside(&c));
        assert_eq!(trouble(&c, &things, &Tall::read(), &AT), None);
        for p in &crate::places::spots::ALL { assert!((AT.x - p.x).hypot(AT.z - p.z) > 40.0, "{}", p.name); }
        for g in &crate::tuning::places::ALL { assert!((AT.x - g.x).hypot(AT.z - g.z) > 40.0, "{}", g.name); }
    }

    /// Looks for free places: cargo test find_bank -- --ignored --nocapture
    #[test]
    #[ignore]
    fn find_bank() {
        let (c, things, names) = crate::city::ground();
        let (tall, mut good) = (Tall::read(), Vec::new());
        for (i, j) in (-340..=340).flat_map(|i| (-340..=340).map(move |j| (i, j))) {
            let (x, z) = (i as f64 * 6.0, j as f64 * 6.0);
            let Some((r, _)) = c.road_at(x, z, 0.0) else { continue };
            if r.rank < 2 || r.a[2] != 0.0 || r.b[2] != 0.0 { continue; }
            let (dx, dz) = ((r.b[0] - r.a[0]) as f64, (r.b[1] - r.a[1]) as f64);
            let l = dx.hypot(dz);
            let u = (((x - r.a[0] as f64) * dx + (z - r.a[1] as f64) * dz) / (l * l)).clamp(0.0, 1.0);
            let (px, pz) = (r.a[0] as f64 + dx * u, r.a[1] as f64 + dz * u);
            for s in [-1.0, 1.0] {
                let (nx, nz) = (-dz / l * s, dx / l * s);
                let Some(h) = (0..90).find_map(|k| { let o = r.width as f64 / 2.0 + 4.0 + k as f64 * 0.25; c.collide(px + nx * o, pz + nz * o, 0.5, 1.0) }) else { continue };
                let p = Spot { x: h.x + h.nx * (SIZE[1] - 0.5), z: h.z + h.nz * (SIZE[1] - 0.5), heading: h.nx.atan2(h.nz), ..AT };
                if trouble(&c, &things, &tall, &p).is_none() { good.push((p.x.hypot(p.z), p, tall.at(p.point(0.0, -SIZE[1])[0], p.point(0.0, -SIZE[1])[1]), usize::try_from(r.name).ok().and_then(|n| names.get(n)).cloned().unwrap_or_default(), r.rank)); }
            }
        }
        good.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut seen: Vec<Spot> = Vec::new();
        for (_, p, h, n, k) in good { if seen.iter().any(|q| (q.x - p.x).hypot(q.z - p.z) < 25.0) { continue; } seen.push(p); println!("[{:.2}, {:.2}, {:.3}], // house {h:.1} {n} {k}", p.x, p.z, p.heading); }
    }
}
