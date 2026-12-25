//! Where the golden piyolas are hidden and the ramps stand: found once with the search below and written down.

use shared::city::Deck;

/// x, height, z. The last ones are on roofs
pub const CUPS: [[f64; 3]; 50] = [
    [-163.0, 0.0, 4.0], [-807.0, 0.0, 293.0], [477.0, 0.0, 1970.0], [-446.0, 0.0, -450.0], [-2623.0, 0.0, -337.0], [-1655.0, 0.0, -314.0], [-866.0, 0.0, -1875.0], [-669.0, 0.0, 713.0], [252.0, 0.0, -1891.0], [-570.0, 0.0, 1129.0],
    [-2430.0, 0.0, 626.0], [-2459.0, 0.0, 836.0], [1070.0, 0.0, 118.0], [1249.0, 0.0, -271.0], [2246.0, 0.0, 778.0], [-1882.0, 0.0, 2218.0], [718.0, 0.0, -172.0], [499.0, 0.0, -697.0], [-154.0, 0.0, 2118.0], [-2414.0, 0.0, -898.0],
    [245.0, 0.0, 357.0], [529.0, 0.0, -1001.0], [1594.0, 0.0, -1838.0], [2577.0, 0.0, 876.0], [1103.0, 0.0, 1955.0], [-1328.0, 0.0, 2181.0], [-1024.0, 0.0, -2248.0], [14.0, 0.0, -332.0], [-466.0, 0.0, 288.0], [896.0, 0.0, 2105.0],
    [-628.0, 0.0, -573.0], [-2595.0, 0.0, -85.0], [-1273.0, 0.0, -615.0], [-1371.0, 0.0, -1977.0], [-5148.0, 0.0, -6390.0], [5595.0, 0.0, -4318.0], [-4190.0, 0.0, -537.0], [5733.0, 0.0, 1288.0], [4886.0, 0.0, 330.0], [-5189.0, 0.0, -2534.0],
    [7429.0, 0.0, -1273.0], [3135.0, 0.0, 2248.0], [-2775.0, 150.0, -150.0], [-2225.0, 119.0, -700.0], [200.0, 88.0, -475.0], [-1925.0, 75.0, 2475.0], [250.0, 65.9, 1575.0], [-775.0, 62.8, 0.0], [-1450.0, 56.6, -1875.0], [-1050.0, 56.6, 950.0],
];

/// The middle of the lower edge and the way up
#[derive(Clone, Copy, Debug)]
pub struct Ramp { pub name: &'static str, pub x: f64, pub z: f64, pub heading: f64, /// metres to fly for the prize
    pub goal: f64 }
pub const LONG: f64 = 10.0;
pub const WIDE: f64 = 4.6;
pub const HIGH: f64 = 1.9;
/// It begins flat, so that no tyre is pinched where the planks begin
pub const BEND: f64 = 1.8;
pub const RAMPS: [Ramp; 12] = [
    Ramp { name: "Mirzo Ulug‘bek", x: 1845.0, z: 1597.0, heading: 0.393, goal: 18.0 },
    Ramp { name: "Oqqurg‘on", x: 1932.0, z: -1691.0, heading: 0.0, goal: 24.0 },
    Ramp { name: "Moviy gumbazlar", x: -963.0, z: 304.0, heading: 0.0, goal: 28.0 },
    Ramp { name: "G‘arb", x: -2478.0, z: -1058.0, heading: 1.178, goal: 18.0 },
    Ramp { name: "Amir Temur xiyoboni", x: -236.0, z: -217.0, heading: 0.0, goal: 24.0 },
    Ramp { name: "Mirobod", x: -71.0, z: 2546.0, heading: 0.393, goal: 28.0 },
    Ramp { name: "Oloy bozori", x: 656.0, z: -747.0, heading: 2.356, goal: 18.0 },
    Ramp { name: "Navro‘z bog‘i", x: -504.0, z: -1463.0, heading: 2.749, goal: 24.0 },
    Ramp { name: "Paxtakor stadioni", x: -1220.0, z: -465.0, heading: 5.891, goal: 28.0 },
    Ramp { name: "Shimol", x: 2296.0, z: -2384.0, heading: 0.0, goal: 18.0 },
    Ramp { name: "Sharqiy chekka", x: 2755.0, z: -1785.0, heading: 4.32, goal: 24.0 },
    Ramp { name: "Ashxobod bog‘i", x: 1894.0, z: 767.0, heading: 0.785, goal: 28.0 },
];
impl Ramp {
    pub fn along(&self) -> [f64; 2] { [self.heading.sin(), self.heading.cos()] }
    pub fn deck(&self) -> Deck { let a = self.along(); Deck { at: [self.x + a[0] * LONG / 2.0, self.z + a[1] * LONG / 2.0], along: a, half: [LONG / 2.0, WIDE / 2.0], high: HIGH, low: 0.0, bend: BEND } }
    /// The sides and the back keep cars out from below. They are lower than the planks, so that nobody up there feels them
    pub fn walls(&self) -> Vec<f32> {
        let a = self.along();
        let at = |far: f64, side: f64| [(self.x + a[0] * far + a[1] * side) as f32, (self.z + a[1] * far - a[0] * side) as f32];
        let mut o = Vec::new();
        let n = LONG as usize;
        for k in 0..n { let h = ((k as f64 / LONG).powf(BEND) * HIGH - 0.9) as f32; if h > 0.35 { for s in [WIDE / 2.0, -WIDE / 2.0] { let (p, q) = (at(k as f64, s), at(k as f64 + 1.0, s)); o.extend([p[0], p[1], q[0], q[1], h]); } } }
        let (p, q) = (at(LONG - 0.1, WIDE / 2.0), at(LONG - 0.1, -WIDE / 2.0));
        o.extend([p[0], p[1], q[0], q[1], (HIGH - 0.9) as f32]);
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::city::City;
    use shared::physics::World;
    use std::collections::HashMap;

    type Things = HashMap<(i32, i32), Vec<[f64; 2]>>;
    fn sorted(things: &[[f64; 2]]) -> Things { let mut m = Things::new(); for t in things { m.entry(((t[0] / 20.0).floor() as i32, (t[1] / 20.0).floor() as i32)).or_default().push(*t); } m }
    fn thing(m: &Things, x: f64, z: f64, r: f64) -> bool { let (i, j) = ((x / 20.0).floor() as i32, (z / 20.0).floor() as i32); (-1..=1).any(|a| (-1..=1).any(|b| m.get(&(i + a, j + b)).is_some_and(|l| l.iter().any(|t| (t[0] - x).hypot(t[1] - z) < r)))) }
    fn edge(c: &City, x: f64, z: f64) -> f64 { c.road_at(x, z, 0.0).map_or(99.0, |(r, d)| d - r.width as f64 / 2.0) }
    fn clear(c: &City, m: &Things, x: f64, z: f64, r: f64) -> bool { c.height_at(x, z, 0.0).abs() < 0.01 && c.collide(x, z, r, 0.0).is_none() && !thing(m, x, z, r) }
    /// Nothing in the way for so far before the ramp, and so far behind it
    fn runs(c: &City, m: &Things, r: &Ramp) -> bool {
        let a = r.along();
        let p = |far: f64| (r.x + a[0] * far, r.z + a[1] * far);
        (-14..=16).all(|k| { let (x, z) = p(k as f64 * 5.0); clear(c, m, x, z, 3.2) }) && (0..=4).all(|k| { let (x, z) = p(k as f64 * 3.0); edge(c, x, z) > 4.0 && c.roof_at(x, z) == 0.0 })
    }
    fn anchors() -> Vec<[f64; 2]> { crate::phone::apps::FAMOUS.iter().chain(&crate::phone::apps::MARKETS).map(|s| [s.1, s.2]).chain(crate::tuning::places::ALL.iter().map(|p| [p.x, p.z])).collect() }

    #[test]
    fn everything_can_be_reached() {
        let (c, things, _) = crate::city::ground();
        let m = sorted(&things);
        assert_eq!((CUPS.len(), RAMPS.len()), (50, 12));
        for (i, [x, y, z]) in CUPS.into_iter().enumerate() {
            if y == 0.0 { assert!(clear(&c, &m, x, z, 0.8) && c.roof_at(x, z) == 0.0, "cup {i}"); } else { assert!((c.roof_at(x, z) - y).abs() < 0.5, "cup {i}: {}", c.roof_at(x, z)); }
            for o in &CUPS[..i] { assert!((o[0] - x).hypot(o[2] - z) > 60.0, "cup {i}"); }
        }
        for r in RAMPS { assert!(runs(&c, &m, &r), "{r:?}"); }
    }

    #[test]
    #[ignore = "prints new places"]
    fn find() {
        let (c, things, _) = crate::city::ground();
        let m = sorted(&things);
        let mut dice = 7u32;
        let mut roll = |n: f64| { dice ^= dice << 13; dice ^= dice >> 17; dice ^= dice << 5; dice as f64 / u32::MAX as f64 * n };
        let mut cups: Vec<[f64; 3]> = Vec::new();
        // behind houses: not to be seen from the street, but not far from it
        let list = anchors();
        let mut tries = 0;
        while cups.len() < 42 && tries < 400_000 {
            tries += 1;
            let (a, r) = (roll(6.283), 60.0 + roll(420.0));
            let k = list[cups.len() % list.len()];
            let (x, z) = if cups.len() < 34 { (k[0] + a.sin() * r, k[1] + a.cos() * r) } else { (roll(16000.0) - 8000.0, roll(16000.0) - 8000.0) };
            let (x, z) = (x.round(), z.round());
            let e = edge(&c, x, z);
            if !(9.0..70.0).contains(&e) || !clear(&c, &m, x, z, 0.8) || c.roof_at(x, z) > 0.0 || c.inside(x, z) || c.wall_at(x, z, 5.0, 0.5).is_none() || cups.iter().any(|o| (o[0] - x).hypot(o[2] - z) < 150.0) { continue; }
            cups.push([x, 0.0, z]);
        }
        println!("{} on the ground after {tries}", cups.len());
        // high flat roofs, wide enough to put a helicopter down
        let mut roofs: Vec<[f64; 3]> = Vec::new();
        for i in -120..=120 { for j in -120..=120 {
            let (x, z) = (i as f64 * 25.0, j as f64 * 25.0);
            let h = c.roof_at(x, z);
            if h < 24.0 || (0..8).any(|k| { let a = k as f64 * 0.785; (c.roof_at(x + a.sin() * 6.0, z + a.cos() * 6.0) - h).abs() > 0.1 }) { continue; }
            roofs.push([x, h, z]);
        } }
        roofs.sort_by(|a, b| b[1].total_cmp(&a[1]));
        for r in roofs { if cups.len() < 50 && cups.iter().all(|o| (o[0] - r[0]).hypot(o[2] - r[2]) > 700.0 || o[1] == 0.0 && (o[0] - r[0]).hypot(o[2] - r[2]) > 60.0) { cups.push(r); } }
        println!("{cups:?}");
        let mut ramps: Vec<Ramp> = Vec::new();
        for reach in [3000.0, 6000.0, 9500.0] {
            for _ in 0..600_000 {
                if ramps.len() >= 12 { break; }
                let (x, z) = ((roll(2.0) - 1.0) * reach, (roll(2.0) - 1.0) * reach);
                let e = edge(&c, x, z);
                if e < 5.0 || !clear(&c, &m, x, z, 4.0) || ramps.iter().any(|o| (o.x - x).hypot(o.z - z) < 700.0) { continue; }
                for k in 0..16 { let r = Ramp { name: "", x: x.round(), z: z.round(), heading: k as f64 * 0.3927, goal: 18.0 }; if runs(&c, &m, &r) { ramps.push(r); break; } }
            }
            println!("within {reach}: {}", ramps.len());
        }
        for r in ramps { let near = anchors().iter().enumerate().map(|(i, a)| (i, (a[0] - r.x).hypot(a[1] - r.z))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap(); println!("{}, {}, {:.3} near {} at {:.0}", r.x, r.z, r.heading, near.0, near.1); }
    }
}
