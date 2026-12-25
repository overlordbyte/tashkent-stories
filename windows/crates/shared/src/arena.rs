//! What both shooting modes share: what the players tell the referee, things that lie on the ground, the maps, and how all of it is packed into the numbers of a `Match`.

use crate::games::Dice;
use serde::Deserialize;

/// Numbers one after another
#[derive(Default)]
pub struct Pack(pub Vec<f32>);
impl Pack {
    pub fn put<const N: usize>(&mut self, v: [f32; N]) -> &mut Self { self.0.extend(v); self }
    pub fn flag(&mut self, v: bool) -> &mut Self { self.put([v as u8 as f32]) }
}
pub struct Unpack<'a>(pub &'a [f32]);
impl Unpack<'_> {
    pub fn next(&mut self) -> f32 { let Some((v, rest)) = self.0.split_first() else { return 0.0 }; self.0 = rest; *v }
    pub fn int(&mut self) -> i32 { self.next() as i32 }
    pub fn flag(&mut self) -> bool { self.next() != 0.0 }
    pub fn place(&mut self) -> [f32; 3] { [self.next(), self.next(), self.next()] }
}

/// How somebody fell: by whom (-1: nobody), with which weapon, in the head
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Fall { pub by: i32, pub weapon: u8, pub head: bool }
/// The weapon of a fall that no weapon has caused: the ground, the charge, the zone
pub const GROUND: u8 = 200;
pub const CHARGE: u8 = 201;
pub const ZONE: u8 = 202;
impl Fall {
    pub fn word(&self) -> i32 { (self.by + 1) & 255 | (self.weapon as i32) << 8 | (self.head as i32) << 16 }
    pub fn read(n: i32) -> Fall { Fall { by: (n & 255) - 1, weapon: (n >> 8) as u8, head: n >> 16 & 1 == 1 } }
    pub fn put(&self, p: &mut Pack) { p.put([self.word() as f32]); }
    pub fn take(p: &mut Unpack) -> Fall { Fall::read(p.int()) }
}

/// Something that lies on the ground: a weapon (its number), or one of `GEAR`. `to`: who has just been given it
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Item { pub no: u16, pub id: u8, pub mag: u16, pub spare: u16, pub at: [f32; 3], pub to: i32, pub t: f32 }
/// Numbers of things that are no weapons
pub const AMMO: u8 = 100;
pub const MED: u8 = 101;
pub const TEA: u8 = 102;
pub const VEST: u8 = 103;
pub const HELMET: u8 = 104;
pub const GEAR: [(u8, &str, &str); 5] = [(AMMO, "O‘qlar", "oq"), (MED, "Birinchi yordam", "dori"), (TEA, "Ko‘k choy", "choynak"), (VEST, "Zirh", "zirh"), (HELMET, "Dubulg‘a", "dubulgha")];

/// The things that fell from somebody. The oldest go when there are too many
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Drops { next: u16, pub list: Vec<Item> }
const MOST: usize = 40;
impl Drops {
    pub fn word(id: u8, mag: u16, spare: u16) -> i32 { id as i32 | (mag.min(255) as i32) << 8 | (spare.min(2047) as i32) << 16 }
    pub fn add(&mut self, n: i32, at: [f32; 3]) {
        if self.list.len() >= MOST { self.list.remove(0); }
        self.next += 1;
        self.list.push(Item { no: self.next, id: n as u8, mag: (n >> 8 & 255) as u16, spare: (n >> 16 & 2047) as u16, at, to: -1, t: 0.0 });
    }
    /// The first one to ask gets it
    pub fn take(&mut self, no: i32, who: u8, t: f64) -> bool { match self.list.iter_mut().find(|i| i.no as i32 == no && i.to < 0) { Some(i) => { (i.to, i.t) = (who as i32, t as f32); true } None => false } }
    /// What has been given away is forgotten once everybody has heard of it
    pub fn step(&mut self, t: f64) { self.list.retain(|i| i.to < 0 || (t as f32) < i.t + 5.0); }
    pub fn clear(&mut self) { self.list.clear(); }
    pub fn put(&self, p: &mut Pack) { p.put([self.next as f32, self.list.len() as f32]); for i in &self.list { p.put([i.no as f32, Drops::word(i.id, i.mag, 0) as f32, i.spare as f32, i.at[0], i.at[1], i.at[2], i.to as f32]); } }
    pub fn read(p: &mut Unpack) -> Drops {
        let next = p.int() as u16;
        let n = (p.int().max(0) as usize).min(MOST);
        Drops { next, list: (0..n).map(|_| { let (no, w, spare) = (p.int() as u16, p.int(), p.int() as u16); Item { no, id: w as u8, mag: (w >> 8 & 255) as u16, spare, at: p.place(), to: p.int(), t: 0.0 } }).collect() }
    }
}

/// A word from a player
#[derive(Clone, Copy, Debug)]
pub struct Said { pub from: u8, pub what: u8, pub n: i32, pub at: [f32; 3] }

pub fn far(a: [f32; 3], b: [f32; 3]) -> f32 { (a[0] - b[0]).hypot(a[2] - b[2]) }

// ---------- maps

#[derive(Deserialize)]
pub struct Yard { pub name: String, /// low x, low z, high x, high z
    pub r#box: [f64; 4], /// where the raiders begin, and the guards
    pub starts: [Vec<[f64; 2]>; 2], pub safes: [[f64; 2]; 2], pub cover: Vec<(String, f64, f64, f64)> }
impl Yard {
    pub fn new(n: usize) -> Yard { let mut all: Vec<Yard> = serde_json::from_str(include_str!("../../../../public/city/shooting/maps.json")).expect("maps.json"); let n = n % all.len(); all.swap_remove(n) }
    /// Which way somebody at this place looks at the middle
    pub fn inward(&self, x: f64, z: f64) -> f64 { let b = self.r#box; ((b[0] + b[2]) / 2.0 - x).atan2((b[1] + b[3]) / 2.0 - z) }
}
/// Half width, half depth and height of what stands on the maps
pub fn solid(kind: &str) -> Option<[f64; 3]> { Some(match kind { "quti" => [0.7, 0.7, 1.3], "quti2" => [0.72, 0.72, 2.3], "beton" => [1.3, 0.28, 0.95], "bochka" => [0.65, 0.35, 0.92], "seyf" => [0.65, 0.5, 1.5], _ => return None }) }
/// The four walls of a box as `Block::new` takes them
pub fn walls([w, d, h]: [f64; 3], x: f64, z: f64, turn: f64) -> [[f32; 6]; 4] {
    let (s, c) = turn.sin_cos();
    let p = [(w, d), (-w, d), (-w, -d), (w, -d)].map(|(a, b)| [(x + a * c + b * s) as f32, (z - a * s + b * c) as f32]);
    std::array::from_fn(|i| { let q = p[(i + 1) % 4]; [p[i][0], p[i][1], q[0], q[1], h as f32, 0.0] })
}

#[derive(Deserialize)]
struct Bits { n: usize, x: f64, z: f64, bits: String }
#[derive(Deserialize)]
struct Wide { name: String, x: f64, z: f64, r: f64, loot: Vec<[f64; 2]>, cars: Vec<[f64; 3]>, open: Bits }
/// The area of "Oxirgi qahramon", with squares of 4 m that somebody can stand on
pub struct Area { pub name: String, pub x: f64, pub z: f64, pub r: f64, pub loot: Vec<[f64; 2]>, pub cars: Vec<[f64; 3]>, n: i32, low: [f64; 2], open: Vec<u8> }
impl Area {
    pub fn new(n: usize) -> Area {
        let mut all: Vec<Wide> = serde_json::from_str(include_str!("../../../../public/city/shooting/last.json")).expect("last.json");
        let n = n % all.len();
        let w = all.swap_remove(n);
        let (mut open, mut hold, mut have) = (Vec::new(), 0u32, 0);
        for c in w.open.bits.bytes() {
            let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => continue };
            (hold, have) = (hold << 6 | v as u32, have + 6);
            if have >= 8 { have -= 8; open.push((hold >> have) as u8); }
        }
        Area { name: w.name, x: w.x, z: w.z, r: w.r, loot: w.loot, cars: w.cars, n: w.open.n as i32, low: [w.open.x, w.open.z], open }
    }
    fn cell(&self, i: i32, j: i32) -> bool { i >= 0 && j >= 0 && i < self.n && j < self.n && { let k = (j * self.n + i) as usize; self.open.get(k >> 3).is_some_and(|b| b & 1 << (k & 7) != 0) } }
    fn at(&self, x: f64, z: f64) -> (i32, i32) { (((x - self.low[0]) / 4.0).floor() as i32, ((z - self.low[1]) / 4.0).floor() as i32) }
    pub fn open(&self, x: f64, z: f64) -> bool { let (i, j) = self.at(x, z); self.cell(i, j) }
    /// The nearest place that somebody can stand on
    pub fn near(&self, x: f64, z: f64) -> [f64; 2] {
        let (a, b) = self.at(x, z);
        let mut best: Option<(f64, [f64; 2])> = None;
        for r in 0..90i32 {
            if best.is_some_and(|b| r as f64 * 4.0 > b.0 + 6.0) { break; }
            for i in -r..=r { let step = if i.abs() == r { 1 } else { 2 * r.max(1) }; let mut j = -r; while j <= r {
                if self.cell(a + i, b + j) {
                    let p = [self.low[0] + ((a + i) as f64 + 0.5) * 4.0, self.low[1] + ((b + j) as f64 + 0.5) * 4.0];
                    let d = (p[0] - x).hypot(p[1] - z);
                    if best.is_none_or(|b| d < b.0) { best = Some((d, p)); }
                }
                j += step;
            } }
        }
        best.map_or([self.x, self.z], |b| b.1)
    }
    /// The way of the plane, a little off the middle
    pub fn flight(&self, seed: u32) -> Flight {
        let mut d = Dice(seed ^ 0xf17e);
        let a = d.roll() * std::f64::consts::TAU;
        let o = (d.roll() - 0.5) * self.r * 0.7;
        Flight { heading: a, mid: [self.x + a.cos() * o, self.z - a.sin() * o], half: self.r * 1.25 }
    }
}
pub const HIGH: f64 = 320.0;
#[derive(Clone, Copy, Debug)]
pub struct Flight { pub heading: f64, mid: [f64; 2], half: f64 }
impl Flight {
    /// `u`: 0 at the beginning, 1 on the other side
    pub fn at(&self, u: f64) -> [f64; 3] { let k = self.half * (u.min(1.6) * 2.0 - 1.0); [self.mid[0] + self.heading.sin() * k, HIGH, self.mid[1] + self.heading.cos() * k] }
    /// Metres that it flies in all
    pub fn length(&self) -> f64 { self.half * 2.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maps_are_whole() {
        for n in 0..3 {
            let y = Yard::new(n);
            let b = y.r#box;
            let inside = |x: f64, z: f64| x > b[0] && x < b[2] && z > b[1] && z < b[3];
            assert!(y.starts.iter().all(|s| s.len() >= 8 && s.iter().all(|p| inside(p[0], p[1]))) && y.safes.iter().all(|p| inside(p[0], p[1])), "{}", y.name);
            assert!(y.cover.iter().all(|c| solid(&c.0).is_some() && inside(c.1, c.2)));
        }
        for n in 0..2 {
            let a = Area::new(n);
            assert!(a.loot.len() > 150 && a.loot.iter().filter(|p| a.open(p[0], p[1])).count() * 10 > a.loot.len() * 8, "{}: {} of {}", a.name, a.loot.iter().filter(|p| a.open(p[0], p[1])).count(), a.loot.len());
            let mut d = Dice(4);
            for _ in 0..200 { let (x, z) = (a.x + d.between(-a.r, a.r), a.z + d.between(-a.r, a.r)); let [p, q] = a.near(x, z); assert!(a.open(p, q) && (!a.open(x, z) || (p - x).hypot(q - z) < 3.0)); }
            let f = a.flight(9);
            assert!(f.length() > 2.0 * a.r && (f.at(0.5)[0] - a.x).hypot(f.at(0.5)[2] - a.z) <= a.r * 0.36);
        }
    }
    #[test]
    fn walls_turn_with_their_box() {
        let w = walls([2.0, 1.0, 1.0], 0.0, 0.0, std::f64::consts::FRAC_PI_2);
        assert!(w.iter().all(|w| w[0].abs() < 1.01 && w[1].abs() < 2.01) && w.iter().any(|w| w[1].abs() > 1.99));
    }
    #[test]
    fn things_go_to_the_first_who_asks() {
        let mut d = Drops::default();
        for i in 0..50 { d.add(Drops::word(9, 30, 120), [i as f32, 0.0, 1.0]); }
        assert_eq!(d.list.len(), MOST);
        let no = d.list[3].no as i32;
        assert!(d.take(no, 2, 10.0) && !d.take(no, 3, 10.1));
        let mut p = Pack::default();
        d.put(&mut p);
        let back = Drops::read(&mut Unpack(&p.0));
        assert_eq!((back.list[3].to, back.list[3].id, back.list[3].mag, back.list[3].spare), (2, 9, 30, 120));
        d.step(20.0);
        assert_eq!(d.list.len(), MOST - 1);
        let f = Fall { by: 15, weapon: ZONE, head: true };
        assert_eq!(Fall::read(f.word()), f);
        assert_eq!(Fall::read(Fall { by: -1, ..f }.word()).by, -1);
    }
}
