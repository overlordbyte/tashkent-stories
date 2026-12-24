//! What the big map draws: `city.bin`, written by tools/atlas.mjs, opened on another thread at the start, and the names with their places.

use super::icons::Icon;
use bevy::prelude::*;
use serde::Deserialize;
use std::io::Read;

#[derive(Deserialize)]
struct Head { tiles: Vec<[i32; 4]>, streets: Vec<(String, u8, Vec<Vec<f32>>)>, places: Vec<(String, char, f32, f32)>, arrays: Vec<usize> }

/// A street with a name: its lines, and for each point the metres from the start of its line
pub struct Street { pub name: String, pub rank: u8, pub lines: Vec<Way> }
pub struct Way { pub p: Vec<Vec2>, pub at: Vec<f32>, pub low: Vec2, pub high: Vec2 }
impl Way {
    pub fn new(p: Vec<Vec2>) -> Way {
        let mut at = vec![0.0];
        for w in p.windows(2) { at.push(at.last().unwrap() + w[0].distance(w[1])); }
        let (low, high) = p.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), q| (a.min(*q), b.max(*q)));
        Way { p, at, low, high }
    }
    pub fn length(&self) -> f32 { self.at.last().copied().unwrap_or(0.0) }
    pub fn on(&self, d: f32) -> Vec2 {
        if self.p.len() < 2 { return self.p.first().copied().unwrap_or_default(); }
        let i = self.at.partition_point(|a| *a < d).clamp(1, self.p.len() - 1);
        self.p[i - 1].lerp(self.p[i], ((d - self.at[i - 1]) / (self.at[i] - self.at[i - 1]).max(1e-4)).clamp(0.0, 1.0))
    }
}

/// Corners of plain surfaces, and lines
#[derive(Default)]
pub struct Ground { pub places: Vec<[i16; 2]>, pub kinds: Vec<[u8; 4]>, pub index: Vec<u32> }
#[derive(Default)]
pub struct Lines { pub ends: Vec<[i16; 4]>, pub kinds: Vec<[u8; 4]>, pub index: Vec<u32> }

/// Metres at the full range of the packed numbers
pub const RANGE: f32 = 3750.0;
/// Colours of the sheet: green, wood, squares, water, houses, land; then streets from rank -1 (railway) on, metro lines, ways
pub const WATER: u8 = 3;
pub const LAND: u8 = 5;
pub const STREET: u8 = 7;
pub const METRO: u8 = 15;
pub const WAY: u8 = 20;

pub fn pack(p: Vec2) -> [i16; 2] { (p / RANGE * 32767.0).round().clamp(Vec2::splat(-32767.0), Vec2::splat(32767.0)).as_i16vec2().to_array() }

impl Lines {
    /// `wide`: half metres
    pub fn put(&mut self, colour: u8, wide: u8, a: Vec2, b: Vec2) {
        if a.abs().max(b.abs()).max_element() > RANGE { return; }
        let ([ax, az], [bx, bz], n) = (pack(a), pack(b), self.ends.len() as u32);
        for corner in 0..4 { self.ends.push([ax, az, bx, bz]); self.kinds.push([colour, wide, corner, 0]); }
        self.index.extend([0, 1, 2, 0, 2, 3].map(|k| n + k));
    }
    pub fn all(&mut self, colour: u8, wide: u8, p: &[Vec2]) { for w in p.windows(2) { self.put(colour, wide, w[0], w[1]); } }
}

pub struct Known { pub name: String, pub icon: Icon, pub at: Vec2 }
pub struct Opened { pub ground: Ground, pub edges: Lines, pub roads: Lines, pub streets: Vec<Street>, pub places: Vec<Known>, pub low: Vec2, pub high: Vec2 }

/// The pieces of a line that are on the sheet
pub fn inside(p: &[Vec2], low: Vec2, high: Vec2) -> Vec<Vec<Vec2>> {
    p.split(|q| q.cmplt(low).any() || q.cmpgt(high).any()).filter(|l| l.len() > 1).map(<[Vec2]>::to_vec).collect()
}

pub fn open() -> Opened {
    let mut data = Vec::new();
    flate2::read::DeflateDecoder::new(&include_bytes!("city.bin")[..]).read_to_end(&mut data).expect("city.bin");
    let n = u32::from_le_bytes(data[..4].try_into().unwrap()) as usize;
    let head: Head = serde_json::from_slice(&data[4..4 + n]).expect("the head of city.bin");
    let mut at = 4 + n;
    let mut next = |i: usize| -> Vec<u16> { let n = head.arrays[i] * 2; at += n; data[at - n..at].as_chunks().0.iter().map(|b| u16::from_le_bytes(*b)).collect() };
    let (shapes, rings, points, index, roads, line) = (next(0), next(1), next(2), next(3), next(4), next(5));
    let point = |v: &[u16], i: usize, o: Vec2| o + Vec2::new(v[i * 2] as i16 as f32, v[i * 2 + 1] as i16 as f32) * 0.1;

    let (mut ground, mut edges, mut out) = (Ground::default(), Lines::default(), Lines::default());
    // everything lies on one sheet, a little lighter than what is beyond the edge of the city
    let (low, high) = head.tiles.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), t| { let o = Vec2::new(t[0] as f32, t[1] as f32); (a.min(o), b.max(o + 1500.0)) });
    ground.places.extend([low, Vec2::new(high.x, low.y), high, Vec2::new(low.x, high.y)].map(pack));
    ground.kinds.extend([[LAND, 0, 0, 0]; 4]);
    ground.index.extend([0, 1, 2, 0, 2, 3]);
    let (mut shape, mut ring, mut p, mut ix, mut road, mut l) = (0, 0, 0, 0, 0, 0);
    let mut by: [Vec<(Vec2, Vec2, u8)>; 8] = Default::default();
    for [x, z, many, streets] in &head.tiles {
        let o = Vec2::new(*x as f32, *z as f32);
        for _ in 0..*many {
            let (kind, count, tris) = (shapes[shape * 3] as u8, shapes[shape * 3 + 1] as usize, shapes[shape * 3 + 2] as usize);
            shape += 1;
            let start = ground.places.len() as u32;
            for _ in 0..count {
                let n = rings[ring] as usize;
                ring += 1;
                for i in 0..n {
                    let a = point(&points, p + i, o);
                    ground.places.push(pack(a));
                    ground.kinds.push([kind, 0, 0, 0]);
                    // smooth edges for what is large; houses are faint enough without
                    if kind <= WATER { edges.put(kind, 0, a, point(&points, p + (i + 1) % n, o)); }
                }
                p += n;
            }
            ground.index.extend(index[ix..ix + tris].iter().map(|i| start + *i as u32));
            ix += tris;
        }
        for _ in 0..*streets {
            let [rank, wide, n] = [roads[road * 3] as i16, roads[road * 3 + 1] as i16, roads[road * 3 + 2] as i16];
            road += 1;
            for i in 0..n as usize - 1 { by[(rank + 1) as usize].push((point(&line, l + i, o), point(&line, l + i + 1, o), wide as u8)); }
            l += n as usize;
        }
    }
    // larger streets lie over smaller ones
    for (i, list) in by.into_iter().enumerate() { for (a, b, w) in list { out.put(STREET + i as u8, w, a, b); } }
    let streets = head.streets.into_iter().map(|(name, rank, lines)| Street { name, rank, lines: lines.into_iter().flat_map(|l| inside(&l.as_chunks::<2>().0.iter().map(|p| Vec2::from(*p)).collect::<Vec<_>>(), low, high)).map(Way::new).collect() }).collect();
    let places = head.places.into_iter().map(|(name, k, x, z)| Known { name, at: Vec2::new(x, z), icon: match k { 'l' => Icon::Landmark, 'b' => Icon::Market, 's' => Icon::Stadium, 'r' => Icon::Train, 'j' => Icon::Mosque, 'p' => Icon::Park, _ => Icon::Study } }).collect();
    Opened { ground, edges, roads: out, streets, places, low, high }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_file_is_whole() {
        let o = open();
        assert!(o.ground.places.len() > 100_000 && o.roads.index.len() > 100_000 && o.streets.len() > 300 && o.places.len() > 20);
        assert!(o.ground.index.iter().all(|i| (*i as usize) < o.ground.places.len()) && o.ground.index.len() % 3 == 0);
        // the font has only one of the turned commas
        for n in o.streets.iter().map(|s| &s.name).chain(o.places.iter().map(|p| &p.name)) { assert!(!n.contains(['ʻ', 'ʼ', '`']), "{n}"); }
        println!("{:.1} MB for the graphics card", (o.ground.places.len() * 8 + o.ground.index.len() * 4 + (o.edges.ends.len() + o.roads.ends.len()) * 12 + (o.edges.index.len() + o.roads.index.len()) * 4) as f64 / 1e6);
    }
    /// The streets of the map are those the cars feel
    #[test]
    fn it_is_the_same_city() {
        let (o, (city, _, _)) = (open(), crate::city::ground());
        let named: Vec<_> = o.streets.iter().filter(|s| s.rank >= 4).flat_map(|s| &s.lines).flat_map(|l| &l.p).filter(|p| p.abs().max_element() < 2900.0).collect();
        let on = named.iter().filter(|p| city.road_at(p.x as f64, p.y as f64, 0.0).is_some_and(|r| r.1 < 6.0)).count();
        assert!(on * 100 > named.len() * 95, "{on} of {}", named.len());
    }
    #[test]
    fn only_what_is_on_the_sheet() {
        let p = [[-5.0, 0.0], [1.0, 0.0], [2.0, 0.0], [12.0, 0.0], [3.0, 0.0], [3.0, 11.0]].map(Vec2::from);
        assert_eq!(inside(&p, Vec2::ZERO, Vec2::splat(10.0)), [p[1..3].to_vec()]);
    }
    #[test]
    fn a_way_is_walked_along() {
        let w = Way::new(vec![Vec2::ZERO, Vec2::new(10.0, 0.0), Vec2::new(10.0, 10.0)]);
        assert_eq!((w.length(), w.on(5.0), w.on(15.0), w.on(99.0)), (20.0, Vec2::new(5.0, 0.0), Vec2::new(10.0, 5.0), Vec2::new(10.0, 10.0)));
    }
}
