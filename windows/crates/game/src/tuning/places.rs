//! Where the garages stand: middle of the door, and which way it looks. The first is the site's own; the others are near the middle of the city, because the
//! Windows version ends there. The site's places outside of it come by themselves when the city grows.

use shared::city::City;

/// Of the building: width, depth, height
pub const SIZE: [f64; 3] = [9.6, 7.6, 4.4];
/// The car stands so far in front of the door
pub const PAD: f64 = 4.2;

#[derive(Clone, Copy, Debug)]
pub struct Place { pub name: &'static str, pub x: f64, pub z: f64, pub heading: f64 }
const fn at(name: &'static str, x: f64, z: f64, heading: f64) -> Place { Place { name, x, z, heading } }
pub const ALL: [Place; 8] = [
    at("Markaz", -2365.7, -650.6, -1.664), at("Istiqbol", 80.7, 150.3, 3.075), at("Usmon Nosir", 171.3, -823.2, -0.391), at("Oqqurg‘on", 1694.0, -1683.0, 2.98),
    at("Taraqqiyot", 2156.3, 963.9, 1.335), at("Qo‘shko‘prik", 1019.2, 2339.1, 0.708), at("Bog‘saroy", -1401.5, 1761.6, -0.782), at("Labzak", -1315.9, -1940.9, -1.364),
];

impl Place {
    /// A point measured from the door: to the left as one steps out, and ahead
    pub fn point(&self, side: f64, ahead: f64) -> [f64; 2] { let (s, c) = self.heading.sin_cos(); [self.x + side * c + ahead * s, self.z - side * s + ahead * c] }
    pub fn pad(&self) -> [f64; 3] { let [x, z] = self.point(0.0, PAD); [x, z, self.heading] }
    pub fn inside(&self, city: &City) -> bool { self.x > city.low[0] && self.x < city.high[0] && self.z > city.low[1] && self.z < city.high[1] }
    /// The four walls as the city keeps them
    pub fn walls(&self) -> Vec<f32> {
        let (w, d) = (SIZE[0] / 2.0, SIZE[1]);
        let c = [self.point(-w, 0.0), self.point(w, 0.0), self.point(w, -d), self.point(-w, -d)];
        (0..4).flat_map(|i| { let (a, b) = (c[i], c[(i + 1) % 4]); [a[0] as f32, a[1] as f32, b[0] as f32, b[1] as f32, SIZE[2] as f32] }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::physics::World;

    /// Nothing stands where the building and its yard are, and the yard ends at a street
    fn trouble(c: &City, things: &[[f64; 2]], p: &Place) -> Option<String> {
        let (w, d) = (SIZE[0] / 2.0 + 0.6, SIZE[1] + 0.6);
        let mut side = -w;
        while side <= w {
            let mut ahead = -d;
            while ahead <= 8.0 {
                let yard = ahead > 0.4;
                let [x, z] = p.point(side, ahead);
                if !yard || side.abs() < 3.2 {
                    if c.collide(x, z, 0.5, 1.0).is_some() { return Some(format!("a wall at {side:.1}, {ahead:.1}")); }
                    if !yard && c.road_at(x, z, 0.0).is_some_and(|(r, d)| d < r.width as f64 / 2.0 + 1.0) { return Some(format!("a street at {side:.1}, {ahead:.1}")); }
                    if c.height_at(x, z, 0.0).abs() > 0.05 { return Some("not level".into()); }
                }
                ahead += 0.8;
            }
            side += 0.8;
        }
        for t in things {
            let (dx, dz) = (t[0] - p.x, t[1] - p.z);
            let (s, k) = p.heading.sin_cos();
            let (side, ahead) = (dx * k - dz * s, dx * s + dz * k);
            if side.abs() < if ahead > 0.0 { 2.6 } else { w + 0.3 } && ahead > -d - 0.3 && ahead < 9.0 { return Some(format!("a tree or a lamp at {side:.1}, {ahead:.1}")); }
        }
        let near = (5..14).any(|a| { let [x, z] = p.point(0.0, a as f64); c.road_at(x, z, 0.0).is_some_and(|(r, d)| r.a[2] == 0.0 && r.b[2] == 0.0 && d < r.width as f64 / 2.0) });
        (!near).then(|| "no street in front".into())
    }

    #[test]
    fn garages_stand_on_free_ground() {
        let (c, things, _) = crate::city::ground();
        for p in ALL.iter().filter(|p| p.inside(&c)) { assert_eq!(trouble(&c, &things, p), None, "{}", p.name); }
        assert!(ALL.iter().filter(|p| p.inside(&c)).count() > 3);
    }

    /// Looks for free places: cargo test --release find_places -- --ignored --nocapture
    #[test]
    #[ignore]
    fn find_places() {
        let (c, things, names) = crate::city::ground();
        println!("site: {:?}", trouble(&c, &things, &ALL[0]));
        for (tx, tz) in [(0.0, 0.0), (-330.0, -330.0), (380.0, 330.0), (150.0, -900.0), (1700.0, -1700.0), (1900.0, 900.0), (900.0, 2200.0), (-1300.0, 1700.0), (-1300.0, -2000.0)] {
            let good = free(&c, &things, &names, [tx, tz]);
            println!("near {tx}, {tz}: {} places", good.len());
            for (far, p, rank, name) in good.iter().step_by(1 + good.len() / 400).take(8) { println!("  {far:.0} m: {:.1}, {:.1}, {:.3} rank {rank} {name}", p.x, p.z, p.heading); }
        }
    }

    /// After the city has changed: the nearest free places for those that no longer have room. cargo test mend -- --ignored --nocapture
    #[test]
    #[ignore]
    fn mend_garages() {
        let (c, things, names) = crate::city::ground();
        for p in ALL.iter().filter(|p| p.inside(&c)) {
            let Some(why) = trouble(&c, &things, p) else { continue };
            println!("{}: {why}", p.name);
            for (far, p, rank, name) in free(&c, &things, &names, [p.x, p.z]).iter().take(3) { println!("  {far:.0} m: {:.1}, {:.1}, {:.3} rank {rank} {name}", p.x, p.z, p.heading); }
        }
    }

    /// Free places near a point with the way to them, the rank and the name of the street
    fn free(c: &City, things: &[[f64; 2]], names: &[String], [tx, tz]: [f64; 2]) -> Vec<(f64, Place, i8, String)> {
        let mut good = Vec::new();
        for (i, z) in (-40..=40).flat_map(|i| (-40..=40).map(move |j| (i, j))) {
            let (x, z) = (tx + i as f64 * 20.0, tz + z as f64 * 20.0);
            let Some((r, _)) = c.road_at(x, z, 0.0) else { continue };
            if r.rank < 2 || r.a[2] != 0.0 || r.b[2] != 0.0 { continue; }
            let (dx, dz) = ((r.b[0] - r.a[0]) as f64, (r.b[1] - r.a[1]) as f64);
            let l = dx.hypot(dz);
            let u = (((x - r.a[0] as f64) * dx + (z - r.a[1] as f64) * dz) / (l * l)).clamp(0.0, 1.0);
            let (px, pz) = (r.a[0] as f64 + dx * u, r.a[1] as f64 + dz * u);
            for s in [-1.0, 1.0] { for back in [7.0, 8.0, 9.5, 11.0] {
                let o = r.width as f64 / 2.0 + back;
                let p = Place { name: "", x: px - dz / l * o * s, z: pz + dx / l * o * s, heading: (dz / l * s).atan2(-dx / l * s) };
                let far = (p.x - tx).hypot(p.z - tz);
                if far < 700.0 && r.name >= 0 && names.get(r.name as usize).is_none_or(|n| n != "Skver") && trouble(c, things, &p).is_none() { good.push((far, p, r.rank, usize::try_from(r.name).ok().and_then(|n| names.get(n)).cloned().unwrap_or_default())); }
            } }
        }
        good.sort_by(|a, b| a.0.total_cmp(&b.0));
        good
    }
}
