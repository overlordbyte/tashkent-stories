//! Where the yard gates and the basketball posts stand, the same places as in the browser game (public/city/balls/spots.js). `find_grounds` below looks for new ones.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { /// five penalties
    Gate, /// a minute of throws
    Hoop }
impl Kind {
    /// The painted ground: half its width, and from where to where it goes in front of the gate or the post
    pub fn court(self) -> [f64; 3] { match self { Kind::Gate => [4.2, -1.5, 12.6], Kind::Hoop => [5.0, -1.2, 11.2] } }
}

/// Middle of the line between the posts of a gate, or the foot of a basketball post, and which way it looks
#[derive(Clone, Copy, Debug)]
pub struct Spot { pub kind: Kind, pub name: &'static str, pub x: f64, pub z: f64, pub heading: f64 }

const fn at(kind: Kind, name: &'static str, x: f64, z: f64, heading: f64) -> Spot { Spot { kind, name, x, z, heading } }
pub const ALL: [Spot; 6] = [
    at(Kind::Gate, "Olmazor ko‘chasi hovlisi", -2189.0, -601.0, 3.1416),
    at(Kind::Gate, "Skver ortidagi hovli", 160.0, -144.0, 2.3562),
    at(Kind::Gate, "Nukus ko‘chasi hovlisi", 844.0, 1232.0, 5.4978),
    at(Kind::Hoop, "Botir Zokirov ko‘chasi maydonchasi", -2045.0, -537.0, 0.7854),
    at(Kind::Hoop, "Amir Temur ko‘chasi maydonchasi", -48.0, 144.0, 3.927),
    at(Kind::Hoop, "Moshtabib hovlisi", 764.0, 1240.0, 1.5708),
];

impl Spot {
    /// A point measured from it: to the right of somebody who stands before it and looks at it, and ahead of it
    pub fn point(&self, side: f64, ahead: f64) -> [f64; 2] { let (s, c) = self.heading.sin_cos(); [self.x + side * c + ahead * s, self.z - side * s + ahead * c] }
    /// The other way round
    pub fn seen(&self, x: f64, z: f64) -> [f64; 2] { let ((s, c), dx, dz) = (self.heading.sin_cos(), x - self.x, z - self.z); [dx * c - dz * s, dx * s + dz * c] }
    /// Here one asks for a game
    pub fn pad(&self) -> [f64; 2] { match self.kind { Kind::Gate => self.point(3.0, 11.2), Kind::Hoop => self.point(4.0, 9.8) } }
    /// Is this on the painted ground?
    pub fn on(&self, x: f64, z: f64, more: f64) -> bool { let ([s, a], [w, from, to]) = (self.seen(x, z), self.kind.court()); s.abs() < w + more && a > from - more && a < to + more }
    /// What cars and people run against, as the city keeps walls: the posts and the net of a gate, the post of a hoop
    pub fn walls(&self) -> Vec<f32> {
        let line = |a: [f64; 2], b: [f64; 2], h: f64| { let (a, b) = (self.point(a[0], a[1]), self.point(b[0], b[1])); [a[0] as f32, a[1] as f32, b[0] as f32, b[1] as f32, h as f32] };
        match self.kind {
            Kind::Gate => [line([-2.5, 0.0], [-2.5, -1.1], 2.2), line([2.5, 0.0], [2.5, -1.1], 2.2), line([-2.5, -1.1], [2.5, -1.1], 1.9)].concat(),
            Kind::Hoop => (0..4).flat_map(|i| { let c = [[-0.1, -0.1], [0.1, -0.1], [0.1, 0.1], [-0.1, 0.1]]; line(c[i], c[(i + 1) % 4], 3.0) }).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::city::City;
    use shared::physics::World as _;

    /// How far from the kerb
    fn edge(c: &City, x: f64, z: f64) -> f64 { c.road_at(x, z, 0.0).map_or(99.0, |(r, d)| d - r.width as f64 / 2.0) }
    fn trouble(c: &City, things: &[[f64; 2]], p: &Spot) -> Option<String> {
        let [w, from, to] = p.kind.court();
        for i in 0..=11 { for j in 0..=16 {
            let (side, ahead) = ((i as f64 / 5.5 - 1.0) * (w + 0.4), from - 0.4 + (to - from + 1.4) * j as f64 / 16.0);
            let [x, z] = p.point(side, ahead);
            if c.collide(x, z, 0.75, 0.0).is_some() || c.roof_at(x, z) > 0.0 { return Some(format!("a wall at {side:.1}, {ahead:.1}")); }
            if c.height_at(x, z, 0.0).abs() > 0.02 { return Some("not level".into()); }
            if edge(c, x, z) < 1.2 { return Some(format!("a street at {side:.1}, {ahead:.1}")); }
        } }
        things.iter().find(|t| p.on(t[0], t[1], 0.7)).map(|t| format!("a tree or a lamp at {:?}", p.seen(t[0], t[1])))
    }
    /// Slow: goes through all walls of the city
    fn indoors(c: &City, p: &Spot) -> bool { [0.0, 5.0, 11.0].iter().any(|a| { let [x, z] = p.point(0.0, *a); c.inside(x, z) }) }
    /// How far other things of the game are
    fn others(x: f64, z: f64) -> f64 {
        use crate::{craft::places::{PADS, PIERS}, feats::spots::{CUPS, RAMPS}, places, tuning};
        let far = |a: f64, b: f64| (a - x).hypot(b - z);
        places::spots::ALL.iter().map(|p| far(p.x, p.z)).chain(tuning::places::ALL.iter().map(|p| far(p.x, p.z) - 6.0)).chain(PADS.iter().map(|p| far(p.x, p.z) - 15.0)).chain(PIERS.iter().map(|p| far(p.at[0], p.at[1])))
            .chain(CUPS.iter().map(|c| far(c[0], c[2]) + 12.0)).chain(RAMPS.iter().flat_map(|r| { let a = r.along(); (-12..14).map(move |k| far(r.x + a[0] * k as f64 * 5.0, r.z + a[1] * k as f64 * 5.0)) })).fold(1e9, f64::min)
    }

    #[test]
    fn grounds_are_free() {
        let (c, things, _) = crate::city::ground();
        for (i, p) in ALL.iter().enumerate() {
            assert_eq!(trouble(&c, &things, p), None, "{}", p.name);
            assert!(!indoors(&c, p), "{} is in a house", p.name);
            assert!(others(p.x, p.z) > 25.0, "{}: {}", p.name, others(p.x, p.z));
            for q in &ALL[..i] { assert!((p.x - q.x).hypot(p.z - q.z) > 20.0); }
        }
    }

    /// Looks for free yards: cargo test find_grounds -- --ignored --nocapture
    #[test]
    #[ignore]
    fn find_grounds() {
        let (c, things, names) = crate::city::ground();
        for (tx, tz) in [(-2157.0, -585.0), (0.0, 0.0), (900.0, 1200.0)] {
            let things: Vec<_> = things.iter().filter(|t| (t[0] - tx).hypot(t[1] - tz) < 270.0).copied().collect();
            for kind in [Kind::Gate, Kind::Hoop] {
                let mut good = Vec::new();
                for (i, j) in (-30..=30).flat_map(|i| (-30..=30).map(move |j| (i, j))) {
                    let (x, z) = (tx + i as f64 * 8.0, tz + j as f64 * 8.0);
                    let far = (x - tx).hypot(z - tz);
                    if far > 240.0 || edge(&c, x, z) < 2.0 || c.collide(x, z, 3.0, 0.0).is_some() || others(x, z) < 32.0 { continue; }
                    let near: Vec<_> = things.iter().filter(|t| (t[0] - x).hypot(t[1] - z) < 16.0).copied().collect();
                    for k in 0..8 {
                        let p = Spot { kind, name: "", x, z, heading: k as f64 * 0.7854 };
                        let m = p.point(0.0, 5.5);
                        if edge(&c, m[0], m[1]) > 45.0 || c.collide(m[0], m[1], 4.0, 0.0).is_some() || trouble(&c, &near, &p).is_some() { continue; }
                        // a yard: houses around, a street not far
                        let walls = (0..12).filter(|a| { let (s, k) = (*a as f64 * 0.5236).sin_cos(); (4..16).any(|r| c.collide(m[0] + s * r as f64 * 3.0, m[1] + k * r as f64 * 3.0, 1.5, 0.0).is_some()) }).count();
                        if walls < 5 { continue; }
                        good.push((far - walls as f64 * 25.0, far, walls, p));
                        break;
                    }
                }
                good.sort_by(|a, b| a.0.total_cmp(&b.0));
                println!("{kind:?} near {tx}, {tz}: {}", good.len());
                for (_, far, walls, p) in good.iter().step_by(1 + good.len() / 12).filter(|g| !indoors(&c, &g.3)).take(6) { println!("  {far:.0} m, {walls} walls: {:.1}, {:.1}, {:.4}  {:?}", p.x, p.z, p.heading, c.road_at(p.x, p.z, 0.0).and_then(|r| names.get(r.0.name as usize))); }
            }
        }
    }
}
