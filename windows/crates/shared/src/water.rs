//! Where there is water and how deep it is. The map of the city only says where canals and ponds lie on flat ground; the bed is made up here:
//! it slopes down from the bank, so that one can wade in and out everywhere, and the middle of anything wider than about 4 m is deep enough to swim.
//! The surface is always at height 0. Where a street crosses at ground level there is ground.

use std::collections::{HashMap, VecDeque};

/// Side of a block in points; the points are a metre apart
const SIDE: i32 = 32;
/// Deepest bed, metres
pub const DEEPEST: f32 = 2.7;
/// From here on feet lose the ground
pub const SWIM: f64 = 1.3;
/// Farthest distance to the bank that is kept, in tenths of a metre
const MOST: u16 = 250;

fn block(x: i32, z: i32) -> ((i32, i32), usize) { ((x.div_euclid(SIDE), z.div_euclid(SIDE)), (z.rem_euclid(SIDE) * SIDE + x.rem_euclid(SIDE)) as usize) }

#[derive(Default)]
pub struct Water { /// tenths of a metre to the bank, 0 on land
    blocks: HashMap<(i32, i32), Box<[u8; (SIDE * SIDE) as usize]>> }

impl Water {
    /// Rows of points under water, three numbers each: z, x of the first one and of the last one. `pack-page.js` finds them, without what streets at ground level cover
    pub fn new(rows: impl IntoIterator<Item = [f32; 3]>) -> Water {
        let mut w = Water::default();
        for p in rows.into_iter().map(|r| r.map(|v| v as i32)).flat_map(|[z, a, e]| (a..=e).map(move |x| [x, z])) { let (b, i) = block(p[0], p[1]); w.blocks.entry(b).or_insert_with(|| Box::new([0; (SIDE * SIDE) as usize]))[i] = 255; }
        // from the bank inwards; steps along and across cost 10 and 14
        let mut next: VecDeque<([i32; 2], u16)> = VecDeque::new();
        for (b, d) in &w.blocks { for i in 0..SIDE * SIDE { if d[i as usize] == 0 { continue; } let p = [b.0 * SIDE + i % SIDE, b.1 * SIDE + i / SIDE]; if AROUND[..4].iter().any(|s| w.get(p[0] + s.0, p[1] + s.1) == 0) { next.push_back((p, 5)); } } }
        while let Some((p, d)) = next.pop_front() {
            if d > MOST { continue; }
            let (b, i) = block(p[0], p[1]);
            let Some(v) = w.blocks.get_mut(&b) else { continue };
            if v[i] as u16 <= d { continue; }
            v[i] = d as u8;
            for (k, s) in AROUND.iter().enumerate() { let to = d + if k < 4 { 10 } else { 14 }; if w.get(p[0] + s.0, p[1] + s.1) as u16 > to { next.push_back(([p[0] + s.0, p[1] + s.1], to)); } }
        }
        w
    }
    fn get(&self, x: i32, z: i32) -> u8 { let (b, i) = block(x, z); self.blocks.get(&b).map_or(0, |v| v[i]) }
    pub fn is_empty(&self) -> bool { self.blocks.is_empty() }
    /// Square metres
    pub fn area(&self) -> usize { self.blocks.values().map(|b| b.iter().filter(|v| **v > 0).count()).sum() }
    /// All points that are at least so many metres from the bank
    pub fn points(&self, off: f32) -> impl Iterator<Item = [f64; 2]> + '_ { self.blocks.iter().flat_map(move |(b, v)| (0..SIDE * SIDE).filter(move |i| v[*i as usize] as f32 >= off * 10.0 && v[*i as usize] > 0).map(move |i| [(b.0 * SIDE + i % SIDE) as f64, (b.1 * SIDE + i / SIDE) as f64])) }

    /// Metres from the bank, 0 on land
    pub fn off(&self, x: f64, z: f64) -> f32 {
        let (i, j) = (x.floor(), z.floor());
        let (u, v) = ((x - i) as f32, (z - j) as f32);
        let (i, j) = (i as i32, j as i32);
        if !self.blocks.contains_key(&block(i, j).0) && !self.blocks.contains_key(&block(i + 1, j + 1).0) && !self.blocks.contains_key(&block(i + 1, j).0) && !self.blocks.contains_key(&block(i, j + 1).0) { return 0.0; }
        let g = |a, b| self.get(i + a, j + b) as f32 * 0.1;
        (g(0, 0) * (1.0 - u) + g(1, 0) * u) * (1.0 - v) + (g(0, 1) * (1.0 - u) + g(1, 1) * u) * v
    }
    /// Depth of the bed below the surface
    pub fn depth(&self, x: f64, z: f64) -> f32 { let d = self.off(x, z); if d <= 0.3 { 0.0 } else { ((d - 0.3) * 0.85).min(DEEPEST) } }
    /// The way that leads to the bank quickest; none on land and far from every bank
    pub fn ashore(&self, x: f64, z: f64) -> Option<[f64; 2]> {
        if self.off(x, z) <= 0.0 { return None; }
        for r in [1.5, 4.0, 9.0] {
            let (gx, gz) = ((self.off(x - r, z) - self.off(x + r, z)) as f64, (self.off(x, z - r) - self.off(x, z + r)) as f64);
            let l = gx.hypot(gz);
            if l > 0.35 { return Some([gx / l, gz / l]); }
        }
        // in the very middle one side is as good as the other: the first bank in sight
        (1..80).flat_map(|r| (0..16).map(move |a| (r as f64, a as f64 * std::f64::consts::TAU / 16.0))).find(|(r, a)| self.off(x + a.sin() * r, z + a.cos() * r) <= 0.0).map(|(_, a)| [a.sin(), a.cos()])
    }
}
const AROUND: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

#[cfg(test)]
mod tests {
    use super::*;
    /// A canal of 20 m by 100 m with a street across it
    pub fn canal() -> Water {
        Water::new((0..=100).filter(|z| (z - 70i32).abs() >= 6).map(|z| [z as f32, -10.0, 10.0]))
    }
    #[test]
    fn depth_grows_from_the_bank() {
        let w = canal();
        assert_eq!((w.depth(-12.0, 30.0), w.depth(0.0, -3.0), w.depth(0.0, 70.0)), (0.0, 0.0, 0.0));
        let mut was = 0.0;
        for i in 0..20 { let d = w.depth(-10.0 + i as f64 * 0.5, 30.0); assert!(d >= was - 1e-4 && d - was < 0.6, "{i}: {was} {d}"); was = d; }
        assert!((was - DEEPEST).abs() < 0.01, "{was}");
        assert!(w.depth(0.0, 70.0 + 7.0) < 1.1);
    }
    #[test]
    fn the_bank_is_found_from_everywhere() {
        let w = canal();
        for p in w.points(0.0) {
            let [mut x, mut z] = p;
            let mut n = 0;
            while w.depth(x, z) > 0.2 { let g = w.ashore(x, z).expect("a way"); x += g[0] * 0.3; z += g[1] * 0.3; n += 1; assert!(n < 100, "from {p:?} to {x} {z}"); }
        }
    }
}
