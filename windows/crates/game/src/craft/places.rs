//! Where the helicopters and boats wait, found once with the search below and written down.

use shared::city::Deck;

/// Middle of a round pad of 14 m, and which way the nose looks
#[derive(Clone, Copy, Debug)]
pub struct Pad { pub name: &'static str, pub x: f64, pub z: f64, pub heading: f64 }
pub const PADS: [Pad; 3] = [Pad { name: "Vertolyot: markaz", x: -12.0, z: 92.0, heading: 0.4 }, Pad { name: "Vertolyot: Anhor bo‘yi", x: -460.0, z: -2612.0, heading: 2.2 }, Pad { name: "Vertolyot: G‘arb", x: -2377.0, z: -528.0, heading: -1.2 }];

/// A runway of one of the two airfields of the city, where its map has nothing but open ground: middle, the way it points, and so far along from there a plane waits
#[derive(Clone, Copy, Debug)]
pub struct Field { pub name: &'static str, pub x: f64, pub z: f64, pub heading: f64, pub long: f64, pub stand: f64, pub numbers: [&'static str; 2] }
/// The runway of Tuzel ends before the city does, and leads away from there
pub const FIELDS: [Field; 2] = [Field { name: "Samolyot: aeroport", x: -151.0, z: 6109.0, heading: 1.7148, long: 2400.0, stand: -900.0, numbers: ["08", "26"] }, Field { name: "Samolyot: Tuzel", x: 9592.0, z: -193.0, heading: -1.4268, long: 1500.0, stand: -680.0, numbers: ["26", "08"] }];
/// Width of a runway
pub const WIDE: f64 = 40.0;
impl Field { pub fn at(&self, far: f64, side: f64) -> [f64; 2] { let (s, c) = self.heading.sin_cos(); [self.x + s * far + c * side, self.z + c * far - s * side] } }

/// A jetty: a point just off the bank, and the way to the land
#[derive(Clone, Copy, Debug)]
pub struct Pier { pub name: &'static str, pub at: [f64; 2], pub land: [f64; 2] }
pub const PIERS: [Pier; 2] = [Pier { name: "Qayiq: Anhor", at: [-538.0, -2589.0], land: [-0.862, -0.507] }, Pier { name: "Qayiq: ko‘l", at: [-2613.0, -579.0], land: [-0.282, -0.959] }];
impl Pier {
    fn out(&self, far: f64, side: f64) -> [f64; 2] { let [a, b] = self.land; [self.at[0] - a * far - b * side, self.at[1] - b * far + a * side] }
    pub fn deck(&self) -> Deck { Deck { at: self.out(1.6, 0.0), along: self.land, half: [3.0, 0.75], high: 0.3, low: 0.3, bend: 1.0 } }
    /// Where the boat lies, and which way it looks: out onto the water
    pub fn berth(&self) -> ([f64; 2], f64) { (self.out(4.4, 1.95), (-self.land[0]).atan2(-self.land[1])) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::physics::World;

    /// No wall, tree, lamp, street or water on a pad and around it, and the boats float with room to leave
    #[test]
    fn there_is_room() {
        let (city, things, _) = crate::city::ground();
        for p in PADS {
            assert!(city.wall_at(p.x, p.z, 12.0, 0.5).is_none() && city.roof_at(p.x, p.z) == 0.0 && city.height_at(p.x, p.z, 0.0) == 0.0, "{p:?}");
            assert!(things.iter().all(|t| (t[0] - p.x).hypot(t[1] - p.z) > 9.5), "{p:?}");
            assert!(city.road_at(p.x, p.z, 0.0).is_none_or(|(r, d)| d > r.width as f64 / 2.0 + 7.0), "{p:?}");
            assert!((0..8).all(|k| { let a = k as f64 * 0.785; city.water.off(p.x + a.sin() * 8.0, p.z + a.cos() * 8.0) == 0.0 }), "{p:?}");
            assert!(crate::tuning::places::ALL.iter().all(|g| (g.x - p.x).hypot(g.z - p.z) > 25.0), "{p:?}");
        }
        for f in FIELDS { // the whole of it
            let (low, high) = (-f.long / 2.0, f.long / 2.0);
            for e in [-0.5, 0.5] { let [x, z] = f.at(f.long * e, 0.0); assert!(x < city.high[0] - 50.0 && z < city.high[1] - 50.0 && x > city.low[0] && z > city.low[1], "{f:?}"); }
            for t in &things { let (dx, dz) = (t[0] - f.x, t[1] - f.z); let (s, c) = f.heading.sin_cos(); let (u, v) = (dx * s + dz * c, dx * c - dz * s); assert!(!(low..high).contains(&u) || v.abs() > 16.0, "{f:?} {u:.0} {v:.0}"); }
            let mut u = low;
            while u < high { for side in [-14.0, -7.0, 0.0, 7.0, 14.0] {
                let [x, z] = f.at(u, side);
                assert!(city.wall_at(x, z, 6.0, 0.5).is_none() && city.roof_at(x, z) == 0.0 && city.height_at(x, z, 1.0) == 0.0 && city.water.off(x, z) == 0.0, "{f:?} {u}");
                assert!(city.road_at(x, z, 0.0).is_none_or(|(r, d)| d > r.width as f64 / 2.0 + 2.0), "a street: {f:?} {u}");
            } u += 6.0; }
        }
        for p in PIERS {
            let ([x, z], h) = p.berth();
            for k in [-2.6, 0.0, 2.6, 6.0, 9.0] { assert!(city.water.off(x + h.sin() * k, z + h.cos() * k) > 0.8, "{p:?} {k}"); }
            let d = p.deck();
            assert!(city.water.off(d.at[0] + d.along[0] * 2.9, d.at[1] + d.along[1] * 2.9) == 0.0 && city.collide(d.at[0], d.at[1], 4.0, 0.5).is_none(), "{p:?}");
        }
    }

    /// How the places were found: prints the free ones nearest to some points
    #[test]
    #[ignore]
    fn find() {
        let (city, things, _) = crate::city::ground();
        for (n, tx, tz) in [("markaz", -12.0, 92.0), ("anhor", -460.0, -2612.0), ("g‘arb", -2377.0, -528.0)] {
            let mut found = Vec::new();
            for i in -70..=70 { for j in -70..=70 {
                let (x, z) = (tx + i as f64 * 4.0, tz + j as f64 * 4.0);
                if x.abs() > 9000.0 || z.abs() > 9000.0 || city.wall_at(x, z, 13.0, 0.5).is_some() || (0..8).any(|k| { let a = k as f64 * 0.785; city.water.off(x + a.sin() * 9.0, z + a.cos() * 9.0) > 0.0 }) || city.roof_at(x, z) > 0.0 { continue; }
                if crate::tuning::places::ALL.iter().any(|p| (p.x - x).hypot(p.z - z) < 45.0) { continue; }
                if things.iter().any(|t| (t[0] - x).hypot(t[1] - z) < 10.0) { continue; }
                let d = city.road_at(x, z, 0.0).map_or(99.0, |(r, d)| d - r.width as f64 / 2.0);
                if d < 9.0 || city.height_at(x, z, 0.0).abs() > 0.01 { continue; }
                found.push(((x - tx).hypot(z - tz) + d * 2.0, x, z, d));
            } }
            found.sort_by(|a, b| a.0.total_cmp(&b.0));
            println!("{n}: {} {:?}", found.len(), found.iter().take(4).map(|f| (f.1, f.2, f.3 as i32)).collect::<Vec<_>>());
        }
        for (n, tx, tz) in [("river", -540.0, -2590.0), ("pond", -2620.0, -600.0), ("south", -2800.0, 1350.0), ("mid", -1000.0, -900.0)] {
            let near = |p: &[f64; 2]| (p[0] - tx).hypot(p[1] - tz);
            let mut all: Vec<_> = city.water.points(0.1).filter(|p| city.water.off(p[0], p[1]) < 1.2 && near(p) < 300.0).filter_map(|p| {
                let g = city.water.ashore(p[0], p[1])?; let out = [p[0] - g[0] * 7.0, p[1] - g[1] * 7.0];
                let back = [p[0] + g[0] * 6.0, p[1] + g[1] * 6.0];
                (city.water.off(out[0], out[1]) > 6.0 && city.water.off(back[0], back[1]) <= 0.0 && city.wall_at(p[0], p[1], 7.0, 0.5).is_none() && city.wall_at(out[0], out[1], 9.0, 0.5).is_none() && things.iter().all(|t| (t[0] - p[0]).hypot(t[1] - p[1]) > 4.0)).then_some((near(&p), p, g))
            }).collect();
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            println!("{n}: {} {:?}", all.len(), all.iter().take(2).collect::<Vec<_>>());
        }
    }
}
