//! The ground, streets and walls of the city as the car feels them (the queries of the browser game's `city.js`).

use crate::physics::{Hit, Post, Surface, World};
use std::collections::HashMap;

/// A stretch of street: x, z, height at both ends, width, rank (-1 railway, 0 path .. 6 motorway), one way
#[derive(Clone, Copy, Debug)]
pub struct Road {
    pub a: [f32; 3],
    pub b: [f32; 3],
    pub width: f32,
    pub rank: i8,
    pub name: i32,
    pub one_way: bool,
}

/// How high a famous building is over every square of its ground: its walls are only those at the street, the domes and towers stand on them
#[derive(Clone, Debug)]
pub struct Dome { low: [f64; 2], wide: usize, tops: Vec<f32> }
impl Dome {
    const CELL: f64 = 1.5;
    /// From the triangles of its picture, corners x, y, z
    pub fn new(low: [f32; 2], high: [f32; 2], triangles: impl Iterator<Item = [[f32; 3]; 3]>) -> Dome {
        let low = low.map(|v| v as f64);
        let [wide, deep] = [0, 1].map(|i| ((high[i] as f64 - low[i]) / Self::CELL) as usize + 1);
        let mut d = Dome { low, wide, tops: vec![0.0; wide * deep] };
        for [a, b, c] in triangles {
            if a[1].max(b[1]).max(c[1]) < 3.0 { continue; }
            let len = |p: [f32; 3], q: [f32; 3]| ((p[0] - q[0]).powi(2) + (p[2] - q[2]).powi(2)).sqrt();
            let n = (len(a, b).max(len(b, c)).max(len(c, a)) / 0.9).ceil().max(1.0) as usize;
            for i in 0..=n { for j in 0..=n - i {
                let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
                let p: [f32; 3] = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * u + (c[k] - a[k]) * v);
                if let Some(k) = d.cell(p[0] as f64, p[2] as f64) { d.tops[k] = d.tops[k].max(p[1]); }
            } }
        }
        d
    }
    fn cell(&self, x: f64, z: f64) -> Option<usize> { let (i, j) = ((x - self.low[0]) / Self::CELL, (z - self.low[1]) / Self::CELL); if i < 0.0 || j < 0.0 || i as usize >= self.wide { return None; } let k = j as usize * self.wide + i as usize; (k < self.tops.len()).then_some(k) }
    fn at(&self, x: f64, z: f64) -> f64 { self.cell(x, z).map_or(0.0, |k| self.tops[k] as f64) }
}

/// A jetty: its middle, the way it points, half its length and width, height
#[derive(Clone, Copy, Debug)]
pub struct Deck { pub at: [f64; 2], pub along: [f64; 2], pub half: [f64; 2], pub high: f64 }

#[derive(Clone, Copy, Debug)]
struct Wall { a: [f32; 2], b: [f32; 2], h: f32 }

/// Things sorted into squares, so that only those close by are looked at
struct Grid { size: f32, cells: HashMap<(i32, i32), Vec<u32>> }

impl Grid {
    fn new(size: f32) -> Self { Grid { size, cells: HashMap::new() } }
    fn put(&mut self, a: [f32; 2], b: [f32; 2], pad: f32, id: u32) {
        let c = |v: f32| (v / self.size).floor() as i32;
        for i in c(a[0].min(b[0]) - pad)..=c(a[0].max(b[0]) + pad) {
            for j in c(a[1].min(b[1]) - pad)..=c(a[1].max(b[1]) + pad) { self.cells.entry((i, j)).or_default().push(id); }
        }
    }
    fn at(&self, x: f64, z: f64) -> &[u32] {
        let c = |v: f64| (v / self.size as f64).floor() as i32;
        self.cells.get(&(c(x), c(z))).map_or(&[], |v| v)
    }
}

pub struct City {
    walls: Vec<Wall>,
    roads: Vec<Road>,
    wall_grid: Grid,
    road_grid: Grid,
    /// Trees, lamps, signs and so on, and which of them lie on the ground
    posts: Vec<Post>,
    down: Vec<bool>,
    post_grid: Grid,
    /// The part of the city that is in the game: beyond it an invisible wall holds the car
    pub low: [f64; 2],
    pub high: [f64; 2],
    pub water: crate::water::Water, pub decks: Vec<Deck>, pub domes: Vec<Dome>,
}

/// Nearest point of a line to a point: share of the way along it, and the distance
fn nearest(x: f64, z: f64, a: [f32; 2], b: [f32; 2]) -> (f64, f64, f64) {
    let (ax, az, dx, dz) = (a[0] as f64, a[1] as f64, (b[0] - a[0]) as f64, (b[1] - a[1]) as f64);
    let q = dx * dx + dz * dz;
    let u = if q > 0.0 { (((x - ax) * dx + (z - az) * dz) / q).clamp(0.0, 1.0) } else { 0.0 };
    (u, x - ax - dx * u, z - az - dz * u)
}

impl City {
    pub fn new(low: [f64; 2], high: [f64; 2]) -> Self {
        City { walls: Vec::new(), roads: Vec::new(), wall_grid: Grid::new(30.0), road_grid: Grid::new(60.0), posts: Vec::new(), down: Vec::new(), post_grid: Grid::new(12.0), low, high, water: Default::default(), decks: Vec::new(), domes: Vec::new() }
    }

    /// `walls`: 5 numbers each (ends, height); `roads`: 10 numbers each, as `tiles.js` writes them
    pub fn add(&mut self, walls: &[f32], roads: &[f32]) {
        for w in walls.chunks_exact(5) {
            let wall = Wall { a: [w[0], w[1]], b: [w[2], w[3]], h: w[4] };
            self.wall_grid.put(wall.a, wall.b, 3.0, self.walls.len() as u32);
            self.walls.push(wall);
        }
        for r in roads.chunks_exact(10) {
            let road = Road { a: [r[0], r[1], r[2]], b: [r[3], r[4], r[5]], width: r[6], rank: r[7] as i8, name: r[8] as i32, one_way: r[9] != 0.0 };
            self.road_grid.put([r[0], r[1]], [r[3], r[4]], road.width / 2.0 + 12.0, self.roads.len() as u32);
            self.roads.push(road);
        }
    }

    /// The number of the first one
    pub fn plant(&mut self, posts: &[Post]) -> u32 {
        let first = self.posts.len() as u32;
        for p in posts {
            let at = [p.x as f32, p.z as f32];
            self.post_grid.put(at, at, 10.0, self.posts.len() as u32);
            self.posts.push(*p);
            self.down.push(false);
        }
        first
    }
    pub fn post(&self, id: u32) -> Post { self.posts[id as usize] }
    pub fn stands(&self, id: u32) -> bool { !self.down[id as usize] }
    /// False if it lay already
    pub fn fell(&mut self, id: u32) -> bool { !std::mem::replace(&mut self.down[id as usize], true) }
    pub fn stand(&mut self, id: u32) { self.down[id as usize] = false; }

    /// Calls `f` with each street near a point: the street, distance from its middle, height there
    fn near(&self, x: f64, z: f64, mut f: impl FnMut(&Road, f64, f64)) {
        for &i in self.road_grid.at(x, z) {
            let r = &self.roads[i as usize];
            let (u, dx, dz) = nearest(x, z, [r.a[0], r.a[1]], [r.b[0], r.b[1]]);
            f(r, dx.hypot(dz), r.a[2] as f64 + (r.b[2] - r.a[2]) as f64 * u);
        }
    }

    /// The street a point is on or closest to, and how far from its middle
    pub fn road_at(&self, x: f64, z: f64, y: f64) -> Option<(Road, f64)> {
        let mut best = None;
        let mut low = f64::MAX;
        self.near(x, z, |r, d, h| {
            let v = (d - r.width as f64 / 2.0).max(0.0) - r.rank as f64 * 0.01 + (h - y).abs() * 0.5;
            if r.rank > 0 && v < low { low = v; best = Some((*r, d)); }
        });
        best
    }

    /// A place to stand on the right-hand side of a proper street close to a point: x, z, heading
    pub fn place_on_road(&self, x: f64, z: f64) -> Option<[f64; 3]> {
        let mut best = None;
        let mut low = f64::MAX;
        for r in &self.roads {
            if r.rank < 2 || r.a[2] != 0.0 || r.b[2] != 0.0 { continue; }
            let (dx, dz) = ((r.b[0] - r.a[0]) as f64, (r.b[1] - r.a[1]) as f64);
            let l = dx.hypot(dz);
            if l < 10.0 { continue; }
            let u = (((x - r.a[0] as f64) * dx + (z - r.a[1] as f64) * dz) / (l * l)).clamp(0.1, 0.9);
            let (px, pz) = (r.a[0] as f64 + dx * u, r.a[1] as f64 + dz * u);
            let d = (px - x).hypot(pz - z);
            if d >= low { continue; }
            let side = if r.one_way { 0.0 } else { r.width as f64 / 4.0 / l };
            let at = [px - dz * side, pz + dx * side];
            if self.collide(at[0], at[1], 2.4, 0.0).is_some() { continue; }
            low = d;
            best = Some([at[0], at[1], dx.atan2(dz)]);
        }
        best
    }

    /// Water below the feet, not that under a bridge: metres
    pub fn depth_at(&self, x: f64, z: f64, y: f64) -> f64 { if self.water.is_empty() { 0.0 } else { (-self.height_at(x, z, y)).max(0.0) } }
    /// Ground, or the surface where there is water
    pub fn top_at(&self, x: f64, z: f64, y: f64) -> f64 { let h = self.height_at(x, z, y); if h < 0.0 && self.water.off(x, z) > 0.0 { 0.0 } else { h } }

    /// How high the houses are that stand over a point, 0 beside them: a line out of a house crosses its walls an odd number of times.
    /// Where houses touch, a wall between them is missing, so three of the four ways out have to agree
    pub fn roof_at(&self, x: f64, z: f64) -> f64 {
        const REACH: i32 = 6; // squares of the grid, 180 m
        let mut votes: Vec<(u32, u8, u8)> = Vec::new(); // height, crossings so far as bits, ways that say inside
        let mut seen: Vec<u32> = Vec::new();
        for way in 0..4 {
            seen.clear();
            let s = if way % 2 == 0 { 1.0 } else { -1.0 };
            for i in 0..REACH {
                let by = i as f64 * self.wall_grid.size as f64 * s;
                for &id in if way < 2 { self.wall_grid.at(x + by, z) } else { self.wall_grid.at(x, z + by) } {
                    let w = &self.walls[id as usize];
                    if w.h < 2.0 { continue; } // a fence
                    let ([a, b], [p, q]) = if way < 2 { ([w.a, w.b], [x, z]) } else { ([[w.a[1], w.a[0]], [w.b[1], w.b[0]]], [z, x]) };
                    let (a, b) = ([a[0] as f64, a[1] as f64], [b[0] as f64, b[1] as f64]);
                    if (a[1] > q) == (b[1] > q) || (a[0] + (b[0] - a[0]) * (q - a[1]) / (b[1] - a[1]) - p) * s <= 0.0 || seen.contains(&id) { continue; }
                    seen.push(id);
                    let h = w.h.to_bits();
                    match votes.iter_mut().find(|o| o.0 == h) { Some(o) => o.1 ^= 1, None => votes.push((h, 1, 0)) }
                }
            }
            for v in &mut votes { v.2 += v.1; v.1 = 0; }
        }
        votes.iter().filter(|o| o.2 >= 3).map(|o| f32::from_bits(o.0) as f64).fold(self.dome(x, z), f64::max)
    }
    fn dome(&self, x: f64, z: f64) -> f64 { self.domes.iter().map(|d| d.at(x, z)).fold(0.0, f64::max) }
    /// A wall at any height, for whoever flies
    pub fn wall_at(&self, x: f64, z: f64, r: f64, y: f64) -> Option<Hit> {
        let mut best: Option<(f64, Hit)> = None;
        for &i in self.wall_grid.at(x, z) {
            let w = &self.walls[i as usize];
            if (w.h as f64) < y { continue; }
            let (_, nx, nz) = nearest(x, z, w.a, w.b);
            let d = nx.hypot(nz);
            if d >= r || d < 1e-6 || best.is_some_and(|b| b.0 <= d) { continue; }
            best = Some((d, Hit { x: x + nx / d * (r - d), z: z + nz / d * (r - d), nx: nx / d, nz: nz / d }));
        }
        if best.is_none() && y > 2.0 && !self.domes.is_empty() { // the side of a dome: away from where it is higher than this
            let (mut gx, mut gz, mut n) = (0.0, 0.0, 0);
            for k in 0..12 { let (s, c) = (k as f64 * 0.5236).sin_cos(); if self.dome(x + s * r, z + c * r) > y { (gx, gz, n) = (gx - s, gz - c, n + 1); } }
            let l = f64::hypot(gx, gz);
            if n > 0 && l > 0.1 { let (nx, nz) = (gx / l, gz / l); return Some(Hit { x: x + nx * 0.12, z: z + nz * 0.12, nx, nz }); }
        }
        best.map(|b| b.1)
    }

    /// Planks over the water: height, if there are some
    fn deck(&self, x: f64, z: f64) -> Option<f64> { self.decks.iter().find(|d| { let (dx, dz) = (x - d.at[0], z - d.at[1]); (dx * d.along[0] + dz * d.along[1]).abs() < d.half[0] && (dx * d.along[1] - dz * d.along[0]).abs() < d.half[1] }).map(|d| d.high) }

    pub fn counts(&self) -> (usize, usize) { (self.walls.len(), self.roads.len()) }
}

impl World for City {
    fn water_at(&self, x: f64, z: f64, y: f64) -> f64 { self.depth_at(x, z, y) }
    fn side_at(&self, x: f64, z: f64, r: f64, y: f64) -> Option<Hit> { if y > 2.5 { self.wall_at(x, z, r, y) } else { None } }
    /// Roofs count only for somebody close above them: whoever asks from high up means the street. Where raised streets overlap their heights are blended: a step would throw the car.
    fn height_at(&self, x: f64, z: f64, y: f64) -> f64 {
        let mut hits = [(0.0f64, 0.0f64); 12];
        let (mut n, mut top) = (0, 0.0f64);
        self.near(x, z, |r, d, h| {
            let w = r.width as f64 / 2.0 + 0.4 - d;
            if r.rank != 0 && w > 0.0 && h > 0.0 && h <= y + 1.3 && n < hits.len() {
                hits[n] = (h, w);
                n += 1;
                top = top.max(h);
            }
        });
        if n == 0 && y > 3.0 { let r = self.roof_at(x, z); if r > 2.0 && r <= y + 0.6 && y < r + 6.0 { top = r; } }
        if n == 0 && top == 0.0 && !self.decks.is_empty() && let Some(h) = self.deck(x, z) { return h; }
        if n == 0 && top == 0.0 && y < 1.0 && !self.water.is_empty() { return -(self.water.depth(x, z) as f64); }
        if n < 2 { return top; }
        let (mut a, mut b) = (0.0, 0.0);
        for &(h, w) in &hits[..n] {
            if h > top - 1.4 {
                let k = w * ((h - top + 1.4) / 0.5).min(1.0);
                a += k * h;
                b += k;
            }
        }
        a / b
    }

    /// The kerbs that `tiles.js` draws beside every proper street on the ground: 13 cm high, open where another street joins
    fn kerb_at(&self, x: f64, z: f64, y: f64) -> f64 {
        if y > 1.6 { return 0.0; }
        let (mut edge, mut rank) = (f64::MAX, 0);
        self.near(x, z, |r, d, h| {
            let e = d - r.width as f64 / 2.0;
            if r.rank > 0 && h < 0.1 && (e < edge - 1e-6 || (e < edge + 1e-6 && r.rank > rank)) { (edge, rank) = (e, r.rank); }
        });
        if rank < 2 { 0.0 } else { 0.13 * ((0.36 - (edge - 0.13).abs()) / 0.2).clamp(0.0, 1.0) }
    }

    fn posts(&self, x: f64, z: f64, r: f64, f: &mut dyn FnMut(u32, &Post)) {
        for &i in self.post_grid.at(x, z) {
            let p = &self.posts[i as usize];
            if !self.down[i as usize] && (p.x - x).hypot(p.z - z) < r + p.r { f(i, p); }
        }
    }

    fn collide(&self, x: f64, z: f64, r: f64, y: f64) -> Option<Hit> {
        let (mut px, mut pz) = (x, z);
        let mut hit = None;
        for _ in 0..2 {
            for &i in self.wall_grid.at(px, pz) {
                let w = &self.walls[i as usize];
                if (w.h as f64) < y + 0.3 || y > 2.5 { continue; }
                let (_, nx, nz) = nearest(px, pz, w.a, w.b);
                let d = nx.hypot(nz);
                if d >= r || d < 1e-6 { continue; }
                let (nx, nz) = (nx / d, nz / d);
                px += nx * (r - d);
                pz += nz * (r - d);
                hit = Some(Hit { x: px, z: pz, nx, nz });
            }
        }
        let (cx, cz) = (px.clamp(self.low[0] + r, self.high[0] - r), pz.clamp(self.low[1] + r, self.high[1] - r));
        if cx != px || cz != pz {
            let l = (cx - px).hypot(cz - pz);
            hit = Some(Hit { x: cx, z: cz, nx: (cx - px) / l, nz: (cz - pz) / l });
        }
        hit
    }

    fn surface_at(&self, x: f64, z: f64, y: f64) -> Surface {
        match self.road_at(x, z, y) {
            Some((r, d)) if d < r.width as f64 / 2.0 + 0.3 => Surface::Asphalt,
            Some((r, d)) if d < r.width as f64 / 2.0 + 3.0 => Surface::Paving,
            _ => Surface::Grass,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn city() -> City {
        let mut c = City::new([-500.0; 2], [500.0; 2]);
        c.add(&[-50.0, 20.0, 50.0, 20.0, 9.0], &[-100.0, 0.0, 0.0, 100.0, 0.0, 0.0, 12.0, 4.0, 0.0, 0.0, 200.0, 0.0, 0.0, 200.0, 100.0, 6.0, 8.0, 5.0, 1.0, 1.0]);
        c
    }

    #[test]
    fn walls_push_out() {
        let h = city().collide(0.0, 19.5, 1.0, 0.0).unwrap();
        assert!((h.z - 19.0).abs() < 1e-6 && h.nz < 0.0);
        assert!(city().collide(0.0, 10.0, 1.0, 0.0).is_none());
        assert!(city().collide(499.9, 100.0, 1.0, 0.0).unwrap().x <= 499.0);
    }

    #[test]
    fn kerbs_stand_beside_the_street() {
        let mut c = City::new([-500.0; 2], [500.0; 2]);
        c.add(&[], &[-100.0, 0.0, 0.0, 100.0, 0.0, 0.0, 12.0, 4.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 80.0, 0.0, 6.0, 3.0, 0.0, 0.0]);
        assert_eq!(c.kerb_at(50.0, 3.0, 0.3), 0.0);
        assert_eq!(c.kerb_at(50.0, 6.13, 0.3), 0.13);
        assert_eq!(c.kerb_at(50.0, 8.0, 0.3), 0.0);
        assert_eq!(c.kerb_at(0.5, 6.13, 0.3), 0.0, "open where a street joins");
    }

    #[test]
    fn heights_and_surfaces() {
        let c = city();
        assert!((c.height_at(200.0, 50.0, 3.0) - 3.0).abs() < 1e-3);
        assert_eq!(c.height_at(200.0, 90.0, 0.0), 0.0); // the ground below the bridge
        assert_eq!(c.surface_at(0.0, 1.0, 0.0), Surface::Asphalt);
        assert_eq!(c.surface_at(0.0, 15.0, 0.0), Surface::Grass);
        let p = c.place_on_road(10.0, 5.0).unwrap();
        assert!((p[1] - 3.0).abs() < 1e-6, "right-hand side: {p:?}");
    }
}
