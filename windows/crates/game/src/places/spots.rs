//! Where the places stand: middle of the front, and which way it looks. Fronts lean on a wall of a real house, stalls stand free beside the pavement.
//! `find_spots` below looks for new ones.

use shared::city::City;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Clothes, Barber, Food, Home, Firm }
impl Kind {
    /// Of the building: width, depth, height
    pub fn size(self) -> [f64; 3] { match self { Kind::Clothes => [7.0, 0.8, 3.7], Kind::Barber => [5.0, 0.8, 3.5], Kind::Food => [3.6, 2.0, 2.75], Kind::Home => [4.6, 1.2, 3.4], Kind::Firm => [7.0, 0.8, 3.7] } }
    /// Stands by itself
    pub fn free(self) -> bool { self == Kind::Food }
}

/// `n`: the number among its own kind
#[derive(Clone, Copy, Debug)]
pub struct Spot { pub kind: Kind, pub n: usize, pub name: &'static str, pub x: f64, pub z: f64, pub heading: f64 }
/// The player stands so far in front of the door
pub const PAD: f64 = 1.9;
/// So much in front of it is free
#[cfg(test)]
const YARD: f64 = 5.2;

const fn at(kind: Kind, n: usize, name: &'static str, x: f64, z: f64, heading: f64) -> Spot { Spot { kind, n, name, x, z, heading } }
/// In the order of the signs in tools/places.py
pub const ALL: [Spot; 23] = [
    at(Kind::Clothes, 0, "Kiyinib ol", 133.77, 209.42, 2.225), at(Kind::Clothes, 1, "Bozordan arzon", -1294.28, -1008.22, 3.058), at(Kind::Clothes, 2, "Kelinposhsha didi", 268.90, -1464.78, -2.081), at(Kind::Clothes, 3, "Katta o‘lcham ham bor", -607.59, 1788.56, -0.050),
    at(Kind::Barber, 0, "Qaychi aka", -331.77, 272.73, -1.889), at(Kind::Barber, 1, "Kal bo‘lmaysiz", 1107.17, -886.64, 1.204), at(Kind::Barber, 2, "Boshingiz bizda", -684.02, 1526.79, -2.418),
    at(Kind::Food, 0, "Kuyib qolgan somsa", 136.55, -45.57, 1.808), at(Kind::Food, 1, "Osh damda", -598.90, 805.44, -0.300), at(Kind::Food, 2, "Cho‘zma lag‘mon", 313.20, -992.38, 3.000), at(Kind::Food, 3, "Choy tekin emas", 881.02, 1879.39, -2.397), at(Kind::Food, 4, "Tutuni bizdan", -2171.73, 287.35, 2.176),
    at(Kind::Home, 0, "Panel uydagi kvartira", 751.84, 738.71, 0.938), at(Kind::Home, 1, "Qo‘shnisi jim kvartira", -1775.21, 943.34, 1.969), at(Kind::Home, 2, "Balkonli kvartira", -944.25, 2442.68, 0.605), at(Kind::Home, 3, "Yevroremontli kvartira", 634.23, -446.09, 2.285), at(Kind::Home, 4, "Tandirli hovli", -2383.57, 1500.31, 1.796), at(Kind::Home, 5, "Dala hovli", 1699.28, -1322.36, 2.970),
    at(Kind::Firm, 0, "Sabr choyxonasi", 860.67, 1128.04, -0.946), at(Kind::Firm, 1, "Tandir aka", -1110.52, 1897.64, -2.568), at(Kind::Firm, 2, "Yaltir-yultur", 693.88, -1989.18, -0.150), at(Kind::Firm, 3, "Kechir, jonim", -2303.84, -335.98, 3.054), at(Kind::Firm, 4, "Qaynona ma’qulladi", -772.63, -67.68, -1.921),
];

impl Spot {
    /// A point measured from the front: to the left as one steps out, and ahead
    pub fn point(&self, side: f64, ahead: f64) -> [f64; 2] { let (s, c) = self.heading.sin_cos(); [self.x + side * c + ahead * s, self.z - side * s + ahead * c] }
    pub fn pad(&self) -> [f64; 2] { self.point(0.0, PAD) }
    /// How far a point is from the way between the ring and the door: right at the door counts as well
    pub fn reach(&self, x: f64, z: f64) -> f64 { let ((s, c), dx, dz) = (self.heading.sin_cos(), x - self.x, z - self.z); let ahead = dx * s + dz * c; (dx * c - dz * s).hypot(ahead - ahead.clamp(0.0, PAD)) }
    /// Whoever sells here stands there, and looks that way too
    pub fn seller(&self) -> [f64; 2] { if self.kind.free() { self.point(-0.6, -1.1) } else { self.point(1.5, 0.75) } }
    pub fn inside(&self, city: &City) -> bool { self.x > city.low[0] && self.x < city.high[0] && self.z > city.low[1] && self.z < city.high[1] }
    /// The walls as the city keeps them
    pub fn walls(&self) -> Vec<f32> {
        let [w, d, h] = self.kind.size();
        let w = w / 2.0;
        let c = [self.point(-w, 0.0), self.point(w, 0.0), self.point(w, -d), self.point(-w, -d)];
        (0..4).flat_map(|i| { let (a, b) = (c[i], c[(i + 1) % 4]); [a[0] as f32, a[1] as f32, b[0] as f32, b[1] as f32, h as f32] }).collect()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use shared::physics::World;

    /// The highest wall that this point leans on
    pub struct Tall(std::collections::HashMap<(i32, i32), Vec<[f32; 5]>>);
    impl Tall {
        pub fn read() -> Tall {
            #[derive(serde::Deserialize)]
            struct Meta { tiles: Vec<String> }
            let meta: Meta = serde_json::from_slice(&crate::pak::read("meta")).unwrap();
            let mut m = Tall(Default::default());
            for t in &meta.tiles {
                let p = crate::pak::Parts::<()>::open(&format!("land/{t}"));
                for w in p.floats(0).as_chunks::<6>().0.iter().filter(|w| w[5] == 0.0).map(|w| w.first_chunk::<5>().unwrap()) { let n = ((w[2] - w[0]).hypot(w[3] - w[1]) / 8.0).ceil() as i32; for i in 0..=n { let u = i as f32 / n.max(1) as f32; let k = (((w[0] + (w[2] - w[0]) * u) / 20.0).floor() as i32, ((w[1] + (w[3] - w[1]) * u) / 20.0).floor() as i32); let l = m.0.entry(k).or_default(); if l.last() != Some(w) { l.push(*w); } } }
            }
            m
        }
        pub fn at(&self, x: f64, z: f64) -> f32 {
            let (i, j) = ((x / 20.0).floor() as i32, (z / 20.0).floor() as i32);
            let mut best = 0.0f32;
            for a in -1..=1 { for b in -1..=1 { for w in self.0.get(&(i + a, j + b)).into_iter().flatten() {
                let (dx, dz) = ((w[2] - w[0]) as f64, (w[3] - w[1]) as f64);
                let u = (((x - w[0] as f64) * dx + (z - w[1] as f64) * dz) / (dx * dx + dz * dz).max(1e-6)).clamp(0.0, 1.0);
                if (x - w[0] as f64 - dx * u).hypot(z - w[1] as f64 - dz * u) < 0.35 { best = best.max(w[4]); }
            } } }
            best
        }
    }

    /// Nothing stands where the place and its yard are; a front leans on a high enough house, and a street is near
    fn trouble(c: &City, things: &[[f64; 2]], tall: &Tall, p: &Spot) -> Option<String> {
        let [w, d, h] = p.kind.size();
        let half = w / 2.0;
        let steps = |a: f64, b: f64, n: usize| (0..=n).map(move |i| a + (b - a) * i as f64 / n as f64);
        for side in steps(-half - 0.2, half + 0.2, 14) {
            if !p.kind.free() { let [x, z] = p.point(side.clamp(-half + 0.1, half - 0.1), -d); let t = tall.at(x, z); if t < h as f32 + 0.3 { return Some(format!("no house behind at {side:.1}: {t:.1} m")); } }
            for ahead in steps(if p.kind.free() { -d - 0.5 } else { 0.2 - d + 0.35 }, YARD, 12) {
                let [x, z] = p.point(side, ahead);
                if c.collide(x, z, 0.32, 1.0).is_some() { return Some(format!("a wall at {side:.1}, {ahead:.1}")); }
                if c.height_at(x, z, 0.0).abs() > 0.05 { return Some("not level".into()); }
                if ahead < 3.0 && c.road_at(x, z, 0.0).is_some_and(|(r, d)| d < r.width as f64 / 2.0 + if r.rank >= 2 { 0.5 } else { 0.0 }) { return Some(format!("a street at {side:.1}, {ahead:.1}")); }
            }
        }
        for t in things {
            let (dx, dz) = (t[0] - p.x, t[1] - p.z);
            let (s, k) = p.heading.sin_cos();
            let (side, ahead) = (dx * k - dz * s, dx * s + dz * k);
            if side.abs() < half + 0.9 && ahead > -d - 0.6 && ahead < 4.6 { return Some(format!("a tree or a lamp at {side:.1}, {ahead:.1}")); }
        }
        let near = (3..24).any(|a| { let [x, z] = p.point(0.0, a as f64); c.road_at(x, z, 0.0).is_some_and(|(r, d)| r.rank >= 2 && r.a[2] == 0.0 && r.b[2] == 0.0 && d < r.width as f64 / 2.0) });
        (!near).then(|| "no street in front".into())
    }

    #[test]
    fn the_door_is_near_as_well_as_the_ring() {
        for p in &ALL {
            for ahead in [0.0, 0.4, PAD] { let [x, z] = p.point(0.5, ahead); assert!((p.reach(x, z) - 0.5).abs() < 1e-9, "{}", p.name); }
            for (side, ahead) in [(0.0, PAD + 1.5), (1.5, 1.0)] { let [x, z] = p.point(side, ahead); assert!((p.reach(x, z) - 1.5).abs() < 1e-9, "{}", p.name); }
        }
    }
    #[test]
    fn places_stand_on_free_ground() {
        let (c, things, _) = crate::city::ground();
        let tall = Tall::read();
        for p in &ALL { assert!(p.inside(&c), "{}", p.name); assert_eq!(trouble(&c, &things, &tall, p), None, "{}", p.name); }
        for (i, a) in ALL.iter().enumerate() {
            for b in &ALL[..i] { assert!((a.x - b.x).hypot(a.z - b.z) > 30.0, "{} and {}", a.name, b.name); assert!(a.kind != b.kind || a.n != b.n); }
            for g in &crate::tuning::places::ALL { assert!((a.x - g.x).hypot(a.z - g.z) > 25.0, "{} and the garage {}", a.name, g.name); }
        }
    }

    /// Looks for free places: cargo test find_spots -- --ignored --nocapture
    #[test]
    #[ignore]
    fn find_spots() {
        let (c, things, names) = crate::city::ground();
        let tall = Tall::read();
        // what is looked for: kind, height of the house from, to, and near where
        let wish: [(&str, Kind, f32, f32, [(f64, f64); 6]); 6] = [
            ("clothes", Kind::Clothes, 5.0, 60.0, [(100.0, 250.0), (-1300.0, -900.0), (1500.0, 1300.0), (300.0, -1500.0), (-1800.0, 1600.0), (-600.0, 1700.0)]),
            ("barber", Kind::Barber, 5.0, 60.0, [(-250.0, 300.0), (1100.0, -900.0), (-700.0, 1500.0), (-2200.0, -1500.0), (2000.0, 100.0), (500.0, 2300.0)]),
            ("food", Kind::Food, 0.0, 99.0, [(150.0, -50.0), (-600.0, 800.0), (300.0, -900.0), (900.0, 1900.0), (-2200.0, 300.0), (2000.0, -700.0)]),
            ("flat", Kind::Home, 11.0, 60.0, [(700.0, 700.0), (-1700.0, 900.0), (-400.0, -1900.0), (1900.0, 1900.0), (-900.0, 2400.0), (600.0, -400.0)]),
            ("hovli", Kind::Home, 3.7, 7.5, [(1800.0, -1300.0), (-2000.0, -2100.0), (-2400.0, 1500.0), (1000.0, 200.0), (2300.0, 800.0), (-1500.0, -300.0)]),
            ("firm", Kind::Firm, 5.0, 60.0, [(-900.0, -200.0), (900.0, 1100.0), (-1100.0, 1900.0), (700.0, -2000.0), (-2500.0, -500.0), (1900.0, 500.0)]),
        ];
        for (what, kind, low, high, near) in wish { for (tx, tz) in near {
            let good = free(&c, &things, &tall, &names, kind, low..high, [tx, tz]);
            println!("{what} near {tx}, {tz}: {} places", good.len());
            for (far, p, h, name) in good.iter().step_by(1 + good.len() / 3).take(3) { println!("  {far:.0} m: {:.2}, {:.2}, {:.3}  house {h:.1}  {name}", p.x, p.z, p.heading); }
        } }
    }

    /// After the city has changed: the nearest free places for those that no longer have room. cargo test mend -- --ignored --nocapture
    #[test]
    #[ignore]
    fn mend_places() {
        let (c, things, names) = crate::city::ground();
        let tall = Tall::read();
        for p in &ALL {
            let Some(why) = trouble(&c, &things, &tall, p) else { continue };
            println!("{}: {why}", p.name);
            let high = match p.kind { Kind::Food => 0.0..99.0, Kind::Home if p.name.ends_with("hovli") => 3.7..7.5, Kind::Home => 11.0..60.0, _ => 5.0..60.0 };
            for (far, p, h, name) in free(&c, &things, &tall, &names, p.kind, high, [p.x, p.z]).iter().take(3) { println!("  {far:.0} m: {:.2}, {:.2}, {:.3}  house {h:.1}  {name}", p.x, p.z, p.heading); }
        }
    }

    /// Free places near a point with the way to them, the height of the house and the name of the street
    #[allow(clippy::too_many_arguments)]
    fn free(c: &City, things: &[[f64; 2]], tall: &Tall, names: &[String], kind: Kind, house_high: std::ops::Range<f32>, [tx, tz]: [f64; 2]) -> Vec<(f64, Spot, f32, String)> {
        let mut good = Vec::new();
        for (i, j) in (-50..=50).flat_map(|i| (-50..=50).map(move |j| (i, j))) {
            let (x, z) = (tx + i as f64 * 9.0, tz + j as f64 * 9.0);
            let Some((r, _)) = c.road_at(x, z, 0.0) else { continue };
            if r.rank < 2 || r.a[2] != 0.0 || r.b[2] != 0.0 { continue; }
            let (dx, dz) = ((r.b[0] - r.a[0]) as f64, (r.b[1] - r.a[1]) as f64);
            let l = dx.hypot(dz);
            let u = (((x - r.a[0] as f64) * dx + (z - r.a[1] as f64) * dz) / (l * l)).clamp(0.0, 1.0);
            let (px, pz) = (r.a[0] as f64 + dx * u, r.a[1] as f64 + dz * u);
            for s in [-1.0, 1.0] {
                let (nx, nz) = (-dz / l * s, dx / l * s);
                let mut spot = None;
                if kind.free() { let o = r.width as f64 / 2.0 + 5.5; spot = Some((px + nx * o, pz + nz * o, (-nx).atan2(-nz))); }
                else { for k in 0..60 { let o = r.width as f64 / 2.0 + 3.0 + k as f64 * 0.25; if let Some(h) = c.collide(px + nx * o, pz + nz * o, 0.5, 1.0) { let d = kind.size()[1] - 0.5; spot = Some((h.x + h.nx * d, h.z + h.nz * d, h.nx.atan2(h.nz))); break; } } }
                let Some((x, z, heading)) = spot else { continue };
                let p = Spot { kind, n: 0, name: "", x, z, heading };
                let far = (x - tx).hypot(z - tz);
                let house = { let [x, z] = p.point(0.0, -kind.size()[1]); tall.at(x, z) };
                if far < 450.0 && (kind.free() || house_high.contains(&house)) && trouble(c, things, tall, &p).is_none() { good.push((far, p, house, usize::try_from(r.name).ok().and_then(|n| names.get(n)).cloned().unwrap_or_default())); }
            }
        }
        good.sort_by(|a, b| a.0.total_cmp(&b.0));
        good
    }
}
