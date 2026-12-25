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

/// A jetty or a ramp: its middle, the way it points, half its length and width, height at that end and at the other one. `bend`: 1 is straight, more begins flat and gets steeper
#[derive(Clone, Copy, Debug)]
pub struct Deck { pub at: [f64; 2], pub along: [f64; 2], pub half: [f64; 2], pub high: f64, pub low: f64, pub bend: f64 }

#[derive(Clone, Copy, Debug)]
struct Wall { a: [f32; 2], b: [f32; 2], h: f32, /// a wall that hangs in the air begins here: the edge of a bridge, the railing on it. 0: it stands on the ground
    low: f32 }

/// Things sorted into squares, so that only those close by are looked at
struct Grid { size: f32, cells: HashMap<(i32, i32), Vec<u32>>, /// the squares from the first to the last one that hold something
    low: [i32; 2], high: [i32; 2] }

impl Grid {
    fn new(size: f32) -> Self { Grid { size, cells: HashMap::new(), low: [i32::MAX; 2], high: [i32::MIN; 2] } }
    fn put(&mut self, a: [f32; 2], b: [f32; 2], pad: f32, id: u32) {
        let c = |v: f32| (v / self.size).floor() as i32;
        let [from, to] = [[0, 1].map(|k| c(a[k].min(b[k]) - pad)), [0, 1].map(|k| c(a[k].max(b[k]) + pad))];
        for k in 0..2 { (self.low[k], self.high[k]) = (self.low[k].min(from[k]), self.high[k].max(to[k])); }
        for i in from[0]..=to[0] { for j in from[1]..=to[1] { self.cells.entry((i, j)).or_default().push(id); } }
    }
    fn at(&self, x: f64, z: f64) -> &[u32] {
        let c = |v: f64| (v / self.size as f64).floor() as i32;
        let (i, j) = (c(x), c(z));
        if i < self.low[0] || i > self.high[0] || j < self.low[1] || j > self.high[1] { return &[]; }
        self.cells.get(&(i, j)).map_or(&[], |v| v)
    }
}

/// What stands on one square of the city. It is sorted on another thread, and comes and goes as one
pub struct Block { walls: Vec<Wall>, roads: Vec<Road>, wall_grid: Grid, road_grid: Grid, /// trees, lamps, signs and so on, and which of them lie on the ground
    posts: Vec<Post>, down: Vec<bool>, post_grid: Grid }
impl Block {
    /// `walls`: 6 numbers each (ends, height, where it begins); `roads`: 10 numbers each, as `tiles.js` writes them
    pub fn new(walls: &[f32], roads: &[f32], posts: &[Post]) -> Block {
        let mut b = Block { walls: Vec::new(), roads: Vec::new(), wall_grid: Grid::new(30.0), road_grid: Grid::new(60.0), posts: Vec::new(), down: Vec::new(), post_grid: Grid::new(12.0) };
        b.add(walls.as_chunks().0.iter().copied(), roads);
        b.plant(posts);
        b
    }
    fn add(&mut self, walls: impl Iterator<Item = [f32; 6]>, roads: &[f32]) {
        for w in walls {
            let wall = Wall { a: [w[0], w[1]], b: [w[2], w[3]], h: w[4], low: w[5] };
            self.wall_grid.put(wall.a, wall.b, 3.0, self.walls.len() as u32);
            self.walls.push(wall);
        }
        for r in roads.chunks_exact(10) {
            let road = Road { a: [r[0], r[1], r[2]], b: [r[3], r[4], r[5]], width: r[6], rank: r[7] as i8, name: r[8] as i32, one_way: r[9] != 0.0 };
            self.road_grid.put([r[0], r[1]], [r[3], r[4]], road.width / 2.0 + 12.0, self.roads.len() as u32);
            self.roads.push(road);
        }
    }
    /// The place of the first one
    fn plant(&mut self, posts: &[Post]) -> u32 {
        let start = self.posts.len() as u32;
        for p in posts {
            let at = [p.x as f32, p.z as f32];
            self.post_grid.put(at, at, 10.0, self.posts.len() as u32);
            self.posts.push(*p);
            self.down.push(false);
        }
        assert!(self.posts.len() < 1 << BITS);
        start
    }
}
/// The number of a post is the number of its block, then its place in there
const BITS: u32 = 20;
const REST: u32 = (1 << BITS) - 1;
/// The number of the first post of a block
pub const fn first(block: usize) -> u32 { (block as u32) << BITS }

pub struct City {
    /// The first one is for what always stays
    blocks: Vec<Option<Block>>,
    /// The part of the city that is in the game: beyond it an invisible wall holds the car
    pub low: [f64; 2],
    pub high: [f64; 2],
    pub water: crate::water::Water, pub decks: Vec<Deck>, pub domes: Vec<Dome>, pub floors: Vec<Floor>,
}

/// The two wide wooden seats of a choyxona, as `teaFloor` in `city.js` has them: whoever jumps up stands on them
pub struct Floor { x: f64, z: f64, cos: f64, sin: f64 }
impl Floor {
    /// Half their size, and how high they are
    const HALF: f64 = 1.35;
    const HIGH: f64 = 0.45;
    pub fn all() -> Vec<Floor> {
        #[derive(serde::Deserialize)]
        struct Tea { x: f64, z: f64, heading: f64 }
        let all: Vec<Tea> = serde_json::from_str(include_str!("../../../../public/city/choyxona.json")).expect("choyxona.json");
        all.into_iter().map(|t| Floor { x: t.x, z: t.z, cos: t.heading.cos(), sin: t.heading.sin() }).collect()
    }
    /// Where somebody sits at the low table on it, the way they look there, and the middle of the table's top
    pub fn seat(&self) -> ([f64; 3], f64, [f64; 3]) { let at = |r: f64, y: f64| [self.x + self.sin * r, y, self.z + self.cos * r]; (at(-0.8, Self::HIGH), self.sin.atan2(self.cos), at(0.0, 0.78)) }
    fn under(&self, x: f64, z: f64) -> bool {
        let (dx, dz) = (x - self.x, z - self.z);
        let (x, z) = (dx * self.cos - dz * self.sin, dx * self.sin + dz * self.cos);
        x.abs().max(z.abs()) < Self::HALF || (x - 3.7).abs().max((z - 0.2).abs()) < Self::HALF
    }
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
        City { blocks: vec![Some(Block::new(&[], &[], &[]))], low, high, water: Default::default(), decks: Vec::new(), domes: Vec::new(), floors: Vec::new() }
    }
    fn here(&self) -> impl Iterator<Item = &Block> { self.blocks.iter().flatten() }
    fn stays(&mut self) -> &mut Block { self.blocks[0].as_mut().unwrap() }

    /// Walls and roads that stay. `walls`: 5 numbers each (ends, height), all from the ground up; `roads` as in a block
    pub fn add(&mut self, walls: &[f32], roads: &[f32]) { self.stays().add(walls.as_chunks::<5>().0.iter().map(|w| [w[0], w[1], w[2], w[3], w[4], 0.0]), roads); }
    /// Walls that stand on the ground, 5 numbers each: ends, height
    pub fn add_walls(&mut self, walls: &[f32]) { self.add(walls, &[]); }
    /// Posts that stay: the number of the first one
    pub fn plant(&mut self, posts: &[Post]) -> u32 { self.stays().plant(posts) }

    /// Puts a block from 1 on in its place
    pub fn put(&mut self, n: usize, block: Block) {
        if self.blocks.len() <= n { self.blocks.resize_with(n + 1, || None); }
        self.blocks[n] = Some(block);
    }
    pub fn has(&self, n: usize) -> bool { self.blocks.get(n).is_some_and(Option::is_some) }
    pub fn take(&mut self, n: usize) -> Option<Block> { self.blocks.get_mut(n)?.take() }

    fn block(&self, id: u32) -> Option<&Block> { self.blocks.get((id >> BITS) as usize)?.as_ref() }
    fn lies(&mut self, id: u32) -> Option<&mut bool> { self.blocks.get_mut((id >> BITS) as usize)?.as_mut()?.down.get_mut((id & REST) as usize) }
    /// Only for one that is there
    pub fn post(&self, id: u32) -> Post { self.block(id).expect("the block of a post").posts[(id & REST) as usize] }
    /// One whose block is not there stands
    pub fn stands(&self, id: u32) -> bool { !self.block(id).and_then(|b| b.down.get((id & REST) as usize)).is_some_and(|d| *d) }
    /// False if it lay already
    pub fn fell(&mut self, id: u32) -> bool { self.lies(id).is_some_and(|d| !std::mem::replace(d, true)) }
    pub fn stand(&mut self, id: u32) { if let Some(d) = self.lies(id) { *d = false; } }

    /// Calls `f` with each street near a point: the street, distance from its middle, height there
    fn near(&self, x: f64, z: f64, mut f: impl FnMut(&Road, f64, f64)) {
        for (b, i) in self.here().flat_map(|b| b.road_grid.at(x, z).iter().map(move |i| (b, *i))) {
            let r = &b.roads[i as usize];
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
        for r in self.here().flat_map(|b| &b.roads) {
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

    /// Is a point inside a building? A ray that leaves one crosses its walls an odd number of times; a few open or missing walls do not matter
    pub fn inside(&self, x: f64, z: f64) -> bool {
        let mut odd = [false; 8];
        let way = [0, 1, 2, 3, 4, 5, 6, 7].map(|i| { let a = 0.2137 + i as f64 * std::f64::consts::FRAC_PI_4; (a.cos(), a.sin()) });
        for w in self.here().flat_map(|b| &b.walls).filter(|w| w.h > 2.0 && w.low == 0.0) {
            let (ax, az, bx, bz) = (w.a[0] as f64 - x, w.a[1] as f64 - z, w.b[0] as f64 - x, w.b[1] as f64 - z);
            for (o, (cx, cz)) in odd.iter_mut().zip(way) {
                let (sa, sb) = (cx * az - cz * ax, cx * bz - cz * bx);
                if (sa > 0.0) == (sb > 0.0) { continue; }
                let u = sa / (sa - sb);
                if (ax + (bx - ax) * u) * cx + (az + (bz - az) * u) * cz > 0.0 { *o = !*o; }
            }
        }
        odd.iter().filter(|o| **o).count() >= 7
    }
    /// The closest free place outside of a building, for somebody who is in one
    pub fn way_out(&self, x: f64, z: f64) -> Option<[f64; 2]> {
        (1..=80).flat_map(|r| (0..24).map(move |a| (r as f64 * 0.75, a as f64 * std::f64::consts::TAU / 24.0))).map(|(r, a)| [x + a.sin() * r, z + a.cos() * r]).filter(|p| self.collide(p[0], p[1], 0.35, 0.9).is_none()).find(|p| !self.inside(p[0], p[1]))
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
        let mut seen: Vec<(usize, u32)> = Vec::new();
        for way in 0..4 {
            seen.clear();
            let s = if way % 2 == 0 { 1.0 } else { -1.0 };
            for i in 0..REACH {
                let by = i as f64 * 30.0 * s;
                for (n, b) in self.here().enumerate() { for &id in if way < 2 { b.wall_grid.at(x + by, z) } else { b.wall_grid.at(x, z + by) } {
                    let (w, id) = (&b.walls[id as usize], (n, id));
                    if w.h < 2.0 || w.low > 0.0 { continue; } // a fence, or the edge of a bridge
                    let ([a, b], [p, q]) = if way < 2 { ([w.a, w.b], [x, z]) } else { ([[w.a[1], w.a[0]], [w.b[1], w.b[0]]], [z, x]) };
                    let (a, b) = ([a[0] as f64, a[1] as f64], [b[0] as f64, b[1] as f64]);
                    if (a[1] > q) == (b[1] > q) || (a[0] + (b[0] - a[0]) * (q - a[1]) / (b[1] - a[1]) - p) * s <= 0.0 || seen.contains(&id) { continue; }
                    seen.push(id);
                    let h = w.h.to_bits();
                    match votes.iter_mut().find(|o| o.0 == h) { Some(o) => o.1 ^= 1, None => votes.push((h, 1, 0)) }
                } }
            }
            for v in &mut votes { v.2 += v.1; v.1 = 0; }
        }
        votes.iter().filter(|o| o.2 >= 3).map(|o| f32::from_bits(o.0) as f64).fold(self.dome(x, z), f64::max)
    }
    fn dome(&self, x: f64, z: f64) -> f64 { self.domes.iter().map(|d| d.at(x, z)).fold(0.0, f64::max) }
    /// A wall at any height, for whoever flies
    pub fn wall_at(&self, x: f64, z: f64, r: f64, y: f64) -> Option<Hit> {
        let mut best: Option<(f64, Hit)> = None;
        for w in self.here().flat_map(|b| b.wall_grid.at(x, z).iter().map(|i| &b.walls[*i as usize])) {
            if (w.h as f64) < y || w.low as f64 > y + 2.0 { continue; }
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

    /// Planks over the water or up a ramp: height, if there are some
    fn deck(&self, x: f64, z: f64) -> Option<f64> {
        self.decks.iter().find_map(|d| {
            let (dx, dz) = (x - d.at[0], z - d.at[1]);
            let far = dx * d.along[0] + dz * d.along[1];
            (far.abs() < d.half[0] && (dx * d.along[1] - dz * d.along[0]).abs() < d.half[1]).then(|| d.low + (d.high - d.low) * ((far / d.half[0] + 1.0) / 2.0).powf(d.bend))
        })
    }

    pub fn counts(&self) -> (usize, usize) { self.here().fold((0, 0), |(w, r), b| (w + b.walls.len(), r + b.roads.len())) }
    /// A trunk or another thick post that hides what is behind it stands here, up to the height `y` above the ground at its foot
    pub fn trunk(&self, x: f64, z: f64, r: f64, y: f64) -> bool { let mut yes = false; self.posts(x, z, r, &mut |_, p| yes |= matches!(p.kind, 0 | 1) && p.r > 0.09 && p.h > y); yes }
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
            if w > 0.0 && h > 0.0 && h <= y + 1.3 && n < hits.len() {
                hits[n] = (h, w);
                n += 1;
                top = top.max(h);
            }
        });
        if n == 0 && y > 3.0 { let r = self.roof_at(x, z); if r > 2.0 && r <= y + 0.6 && y < r + 6.0 { top = r; } }
        if n == 0 && top == 0.0 && !self.decks.is_empty() && let Some(h) = self.deck(x, z) { return h; }
        if n == 0 && top == 0.0 && y > 0.2 && y < 3.0 && self.floors.iter().any(|f| f.under(x, z)) { return Floor::HIGH; }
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
        for (n, b) in self.blocks.iter().enumerate() {
            let Some(b) = b else { continue };
            for &i in b.post_grid.at(x, z) {
                let p = &b.posts[i as usize];
                if !b.down[i as usize] && (p.x - x).hypot(p.z - z) < r + p.r { f(first(n) + i, p); }
            }
        }
    }

    fn collide(&self, x: f64, z: f64, r: f64, y: f64) -> Option<Hit> {
        let (mut px, mut pz) = (x, z);
        let mut hit = None;
        for _ in 0..2 {
            // the lists of the place where this round begins
            let (sx, sz) = (px, pz);
            for (b, i) in self.here().flat_map(|b| b.wall_grid.at(sx, sz).iter().map(move |i| (b, *i))) {
                let w = &b.walls[i as usize];
                if (w.h as f64) < y + 0.3 || if w.low > 0.0 { w.low as f64 > y + 1.5 } else { y > 2.5 } { continue; }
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

    fn crosses(&self, a: [f64; 2], b: [f64; 2], y: f64) -> bool {
        if y > 2.5 { return false; }
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        self.here().flat_map(|k| k.wall_grid.at(a[0], a[1]).iter().chain(k.wall_grid.at(b[0], b[1])).map(move |i| &k.walls[*i as usize])).any(|w| {
            if (w.h as f64) < y + 0.3 || w.low as f64 > y + 1.5 { return false; }
            let (px, pz, ex, ez) = (w.a[0] as f64 - a[0], w.a[1] as f64 - a[1], (w.b[0] - w.a[0]) as f64, (w.b[1] - w.a[1]) as f64);
            let k = dx * ez - dz * ex;
            if k.abs() < 1e-9 { return false; }
            let (t, u) = ((px * ez - pz * ex) / k, (px * dz - pz * dx) / k);
            (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)
        })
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
        c.add(&[-50.0, 20.0, 50.0, 20.0, 9.0, 0.0, 194.0, 0.0, 194.0, 100.0, 6.8, 5.0], &[-100.0, 0.0, 0.0, 100.0, 0.0, 0.0, 12.0, 4.0, 0.0, 0.0, 200.0, 0.0, 0.0, 200.0, 100.0, 6.0, 8.0, 5.0, 1.0, 1.0]);
        c
    }

    #[test]
    fn a_house_is_left_again() {
        let mut c = City::new([-500.0; 2], [500.0; 2]);
        c.add(&[10.0, 10.0, 30.0, 10.0, 9.0, 30.0, 10.0, 30.0, 30.0, 9.0, 30.0, 30.0, 10.0, 30.0, 9.0, 10.0, 30.0, 10.0, 10.0, 9.0], &[]);
        assert!(c.inside(20.0, 20.0) && c.inside(11.0, 29.0) && !c.inside(9.0, 20.0) && !c.inside(200.0, 20.0));
        assert!(c.crosses([9.0, 20.0], [11.0, 20.0], 0.9) && !c.crosses([7.0, 20.0], [9.0, 20.0], 0.9));
        let p = c.way_out(28.0, 20.0).unwrap();
        assert!(!c.inside(p[0], p[1]) && p[0] > 30.0 && p[0] < 32.0, "{p:?}");
    }

    #[test]
    fn walls_push_out() {
        let h = city().collide(0.0, 19.5, 1.0, 0.0).unwrap();
        assert!((h.z - 19.0).abs() < 1e-6 && h.nz < 0.0);
        assert!(city().collide(0.0, 10.0, 1.0, 0.0).is_none());
        assert!(city().collide(499.9, 100.0, 1.0, 0.0).unwrap().x <= 499.0);
    }

    #[test]
    fn blocks_come_and_go() {
        let mut c = city();
        let post = Post { x: 5.0, z: 5.0, r: 0.2, h: 8.0, kind: 1 };
        let count = |c: &City| { let mut n = 0; c.posts(5.0, 5.0, 1.0, &mut |_, _| n += 1); n };
        for _ in 0..2 {
            c.put(7, Block::new(&[-50.0, 30.0, 50.0, 30.0, 9.0, 0.0], &[0.0, -40.0, 0.0, 90.0, -40.0, 0.0, 8.0, 3.0, 0.0, 0.0], &[post]));
            let id = first(7);
            assert_eq!((c.has(7), count(&c), c.counts()), (true, 1, (3, 3)));
            assert!(c.stands(id) && c.fell(id) && !c.fell(id) && count(&c) == 0);
            assert!(c.collide(0.0, 29.5, 1.0, 0.0).is_some() && c.surface_at(50.0, -40.0, 0.0) == Surface::Asphalt);
            assert!(c.take(7).is_some());
            assert!(!c.has(7) && c.stands(id) && !c.fell(id) && count(&c) == 0);
            assert!(c.collide(0.0, 29.5, 1.0, 0.0).is_none() && c.surface_at(50.0, -40.0, 0.0) == Surface::Grass);
            assert!(c.collide(0.0, 19.5, 1.0, 0.0).is_some(), "the rest stays");
        }
    }

    #[test]
    fn railings_hold_on_the_bridge_only() {
        let mut c = City::new([-500.0; 2], [500.0; 2]);
        c.put(1, Block::new(&[-50.0, 0.0, 50.0, 0.0, 6.8, 5.5], &[], &[]));
        assert!(c.collide(0.0, 0.5, 1.0, 6.0).is_some());
        assert!(c.collide(0.0, 0.5, 1.0, 0.0).is_none(), "the street below the bridge is free");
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

    #[test]
    fn a_choyxona_has_a_floor() {
        let mut c = city();
        c.floors = Floor::all();
        assert!(c.floors.len() > 5);
        let (x, z, h) = (58.0, 159.0, -3.063f64); // the first of choyxona.json
        let at = |a: f64, b: f64| (x + a * h.cos() + b * h.sin(), z - a * h.sin() + b * h.cos());
        for (a, b, y, want) in [(0.0, 0.0, 0.5, 0.45), (1.2, -1.2, 0.5, 0.45), (3.7, 1.4, 0.5, 0.45), (0.0, 0.0, 0.0, 0.0), (2.0, 0.0, 0.5, 0.0), (0.0, 2.0, 0.5, 0.0), (0.0, 0.0, 5.0, 0.0)] { let (x, z) = at(a, b); assert_eq!(c.height_at(x, z, y), want, "{a} {b} {y}"); }
    }
}
