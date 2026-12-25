//! What a straight line meets: the ground, walls, people limb by limb and vehicles by their real outside.

use crate::car::{KINDS, Ride};
use crate::city::Town;
use crate::pak;
use crate::people::body::{Body, Mode};
use crate::people::looks::WHO;
use crate::people::motion::bone::{side as of, *};
use crate::people::Person;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use shared::physics::World as _;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part { Head, Torso, Arm, Leg }
impl Part {
    /// How much a hit there counts
    pub fn factor(self) -> f32 { match self { Part::Head => 4.2, Part::Torso => 1.0, Part::Arm => 0.5, Part::Leg => 0.6 } }
    pub const ALL: [Part; 4] = [Part::Head, Part::Torso, Part::Arm, Part::Leg];
}

/// Nobody in the game can hurt a child or aim at one
pub fn child(look: u8) -> bool { WHO[look as usize % WHO.len()].age < 18 }

/// A person as a few capsules in the world
pub struct Figure { pub who: Entity, pub car: Option<Entity>, pub alive: bool, pub place: Vec3, mid: Vec3, limbs: Vec<(Vec3, Vec3, f32, Part)> }
impl Figure {
    pub fn new(who: Entity, p: &Person) -> Figure {
        let b = &p.body;
        let limbs = if let Some(j) = b.lying() {
            let j = j.map(|p| p.as_vec3());
            // middle, hips, neck, shoulders, head, elbows, hands, knees, feet
            let mut l = vec![(j[1], j[0], 0.16, Part::Torso), (j[2], j[0], 0.16, Part::Torso), (j[0], j[3], 0.17, Part::Torso), (j[3], j[6], 0.12, Part::Head)];
            for s in 0..2 { l.extend([(j[4 + s], j[7 + s], 0.06, Part::Arm), (j[7 + s], j[9 + s], 0.055, Part::Arm), (j[1 + s], j[11 + s], 0.095, Part::Leg), (j[11 + s], j[13 + s], 0.07, Part::Leg)]); }
            l
        } else {
            let at = |k: usize| b.joint(k).as_vec3();
            let head = at(HEAD);
            let mut l = vec![(head, head + b.root.1 * b.shape.d[HEAD] * Vec3::new(0.0, 0.11, 0.02), 0.105, Part::Head), (at(HIPS), at(SPINE1), 0.17, Part::Torso), (at(SPINE1), at(NECK), 0.18, Part::Torso)];
            for s in 0..2 { let j = |k: usize| at(of(k, s)); l.extend([(j(UPPER_ARM), j(FOREARM), 0.06, Part::Arm), (j(FOREARM), j(HAND), 0.055, Part::Arm), (j(THIGH), j(CALF), 0.095, Part::Leg), (j(CALF), j(FOOT), 0.07, Part::Leg)]); }
            l
        };
        let mid = limbs.iter().find(|l| l.3 == Part::Torso).unwrap().1;
        Figure { who, car: b.seat.filter(|_| b.in_car()).map(|s| s.car), alive: b.alive, place: b.place.as_vec3(), mid, limbs }
    }
    /// Where a blow at the head or the chest lands
    pub fn part(&self, part: Part) -> Vec3 { self.limbs.iter().rev().find(|l| l.3 == part).map_or(self.mid, |l| if part == Part::Head { (l.0 + l.1) / 2.0 } else { l.0.lerp(l.1, 0.4) }) }
    /// The nearest limb on the way
    pub fn meets(&self, o: Vec3, d: Vec3, max: f32) -> Option<(f32, Part)> {
        let along = (self.mid - o).dot(d).clamp(0.0, max);
        if self.mid.distance_squared(o + d * along) > 2.4 { return None; }
        let mut best: Option<(f32, Part)> = None;
        for (a, b, r, part) in &self.limbs { if let Some(t) = capsule(o, d, best.map_or(max, |b| b.0), *a, *b, *r) { best = Some((t, *part)); } }
        best
    }
}

/// A straight line against a capsule: how far away it is met
fn capsule(o: Vec3, d: Vec3, max: f32, a: Vec3, b: Vec3, r: f32) -> Option<f32> {
    let (u, w) = (b - a, o - a);
    let (k, c, dw, e) = (d.dot(u), u.dot(u), d.dot(w), u.dot(w));
    let den = c - k * k;
    let s = if den > 1e-6 { ((e - k * dw) / den).clamp(0.0, 1.0) } else { 0.0 };
    let t = k * s - dw;
    if t < 0.0 { return None; }
    let off = (a + u * s).distance_squared(o + d * t);
    if off > r * r { return None; }
    let t = t - (r * r - off).sqrt();
    (t > 0.0 && t < max).then_some(t)
}

// ---------- vehicles

/// The outside of every kind of vehicle as triangles, read in the background when the first shot is fired; until then two boxes stand for it
#[derive(Resource, Default)]
pub struct Shells { ready: Vec<Option<Vec<Triangle>>>, coming: Vec<Option<Task<Vec<Triangle>>>> }
struct Triangle { a: Vec3, u: Vec3, v: Vec3, glass: bool }
impl Shells {
    pub fn fetch(&mut self, kind: u8) {
        let k = kind as usize % KINDS.len();
        if self.ready.len() < KINDS.len() { self.ready.resize_with(KINDS.len(), || None); self.coming.resize_with(KINDS.len(), || None); }
        if self.ready[k].is_some() { return; }
        let t = self.coming[k].get_or_insert_with(|| AsyncComputeTaskPool::get().spawn(async move { triangles(KINDS[k].entry.file()) }));
        if let Some(s) = block_on(poll_once(t)) { (self.ready[k], self.coming[k]) = (Some(s), None); }
    }
}

/// Body and door of the second level of detail; glass is told by the name of its material
fn triangles(file: &str) -> Vec<Triangle> {
    use serde_json::Value;
    let file = pak::read(&format!("car/{file}.lod1.glb"));
    let len = u32::from_le_bytes(file[12..16].try_into().unwrap()) as usize;
    let j: Value = serde_json::from_slice(&file[20..20 + len]).expect("the car's description");
    let data = &file[20 + len + 8..];
    let mut out = Vec::new();
    for n in j["nodes"].as_array().expect("nodes") {
        let Some(m) = n["mesh"].as_u64() else { continue };
        if matches!(n["name"].as_str(), Some("wheel" | "wheelF" | "wheelR" | "steer" | "fork")) { continue; }
        let vec = |v: &Value, or: f32| Vec3::from_array(std::array::from_fn(|i| v[i].as_f64().map_or(or, |a| a as f32)));
        let (scale, at) = (vec(&n["scale"], 1.0), vec(&n["translation"], 0.0));
        for p in j["meshes"][m as usize]["primitives"].as_array().expect("primitives") {
            let glass = j["materials"][p["material"].as_u64().unwrap_or(0) as usize]["name"].as_str().is_some_and(|n| n.contains("glass"));
            let places: Vec<Vec3> = super::models::numbers(&j, data, &p["attributes"]["POSITION"], 3).chunks_exact(3).map(|v| Vec3::from_slice(v) * scale + at).collect();
            for t in super::models::numbers(&j, data, &p["indices"], 1).chunks_exact(3) { let [a, b, c] = [0, 1, 2].map(|k| places[t[k] as usize]); out.push(Triangle { a, u: b - a, v: c - a, glass }); }
        }
    }
    out
}

pub struct Hull { pub car: Entity, kind: u8, pub place: Vec3, pub turn: Quat, pub size: Vec3, wheels: [Vec3; 4], round: f32, boxes: [(Vec3, Vec3); 2] }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Skin { Metal, Glass, Tyre }
impl Hull {
    fn new(car: Entity, r: &Ride) -> Hull {
        let (c, v) = (r.spec(), &r.vehicle);
        Hull { car, kind: r.kind, place: v.place.as_vec3(), turn: r.turn, size: v.size, boxes: v.boxes(), round: c.wheel_radius as f32,
            wheels: std::array::from_fn(|i| Vec3::new(if i < 2 { c.half_track } else { c.half_track_rear } as f32 * if i % 2 == 0 { 1.0 } else { -1.0 }, c.wheel_radius as f32, c.wheelbase as f32 / 2.0 * if i < 2 { 1.0 } else { -1.0 })) }
    }
    fn meets(&self, shells: &Shells, o: Vec3, d: Vec3, max: f32) -> Option<(f32, Vec3, Skin)> {
        let mid = self.place + Vec3::Y * self.size.z / 2.0;
        let along = (mid - o).dot(d).clamp(0.0, max);
        if mid.distance(o + d * along) > self.size.length() / 2.0 + 0.2 { return None; }
        let back = self.turn.inverse();
        let (o, d) = (back * (o - self.place), back * d);
        let mut best: Option<(f32, Vec3, Skin)> = None;
        let far = |b: &Option<(f32, Vec3, Skin)>| b.map_or(max, |b| b.0);
        if let Some(Some(list)) = shells.ready.get(self.kind as usize % KINDS.len()) {
            for t in list {
                let q = d.cross(t.v);
                let det = t.u.dot(q);
                if det.abs() < 1e-9 { continue; }
                let w = o - t.a;
                let a = w.dot(q) / det;
                if !(0.0..=1.0).contains(&a) { continue; }
                let r = w.cross(t.u);
                let b = d.dot(r) / det;
                if b < 0.0 || a + b > 1.0 { continue; }
                let l = t.v.dot(r) / det;
                if l > 0.0 && l < far(&best) { best = Some((l, t.u.cross(t.v).normalize_or(Vec3::Y), if t.glass { Skin::Glass } else { Skin::Metal })); }
            }
        } else {
            for (i, (m, h)) in self.boxes.iter().enumerate() { if let Some((l, n)) = cuboid(o - *m, d, *h, far(&best)) { best = Some((l, n, if i == 1 && n.y == 0.0 { Skin::Glass } else { Skin::Metal })); } }
        }
        // a wheel is a short cylinder that turns about x
        for w in &self.wheels {
            let q = o - *w;
            let (a, b, c) = (d.y * d.y + d.z * d.z, q.y * d.y + q.z * d.z, q.y * q.y + q.z * q.z - self.round * self.round);
            let mut test = |l: f32, n: Vec3| if l > 0.0 && l < far(&best) { best = Some((l, n, Skin::Tyre)); };
            let e = b * b - a * c;
            if a > 1e-9 && e > 0.0 { let l = (-b - e.sqrt()) / a; let p = q + d * l; if p.x.abs() < 0.1 { test(l, p.with_x(0.0).normalize_or(Vec3::Y)); } }
            if d.x.abs() > 1e-6 { let l = (-0.1 * d.x.signum() - q.x) / d.x; let p = q + d * l; if p.y.hypot(p.z) < self.round { test(l, Vec3::X * -d.x.signum()); } }
        }
        best.map(|(l, n, s)| (l, self.turn * if n.dot(d) > 0.0 { -n } else { n }, s))
    }
}
fn cuboid(o: Vec3, d: Vec3, h: Vec3, max: f32) -> Option<(f32, Vec3)> {
    let (mut near, mut far, mut n) = (0.0f32, max, Vec3::ZERO);
    for k in 0..3 {
        if d[k].abs() < 1e-7 { if o[k].abs() > h[k] { return None; } continue; }
        let (a, b) = ((-h[k] * d[k].signum() - o[k]) / d[k], (h[k] * d[k].signum() - o[k]) / d[k]);
        if a > near { near = a; n = Vec3::ZERO; n[k] = -d[k].signum(); }
        far = far.min(b);
    }
    (near > 0.0 && near < far).then_some((near, n))
}

// ---------- everything together

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What { Ground, Wall, Person(Entity, Part), Car(Entity, Skin) }
#[derive(Clone, Copy, Debug)]
pub struct Met { pub t: f32, pub what: What, pub point: Vec3, pub normal: Vec3 }

/// Who and what stands around in this moment
pub struct Field<'a> { pub town: &'a Town, pub shells: &'a Shells, pub people: Vec<Figure>, pub cars: Vec<Hull> }
impl<'a> Field<'a> {
    pub fn new<'b>(town: &'a Town, shells: &'a Shells, people: impl Iterator<Item = (Entity, &'b Person)>, cars: impl Iterator<Item = (Entity, &'b Ride)>) -> Field<'a> {
        Field { town, shells, people: people.filter(|(_, p)| !child(p.look) && !p.body.spared).map(|(e, p)| Figure::new(e, p)).collect(), cars: cars.map(|(e, r)| Hull::new(e, r)).collect() }
    }
    /// The first thing on the way, leaving out one person and the vehicle they sit in
    pub fn trace(&self, o: Vec3, d: Vec3, max: f32, skip: Option<Entity>) -> Option<Met> {
        let mut best = world(self.town, o, d, max);
        let own = skip.and_then(|s| self.people.iter().find(|p| p.who == s)).and_then(|p| p.car);
        for c in &self.cars {
            if Some(c.car) == own { continue; }
            if let Some((t, normal, skin)) = c.meets(self.shells, o, d, best.map_or(max, |b| b.t)) { best = Some(Met { t, what: What::Car(c.car, skin), point: o + d * t, normal }); }
        }
        for p in &self.people {
            if Some(p.who) == skip { continue; }
            if let Some((t, part)) = p.meets(o, d, best.map_or(max, |b| b.t)) { best = Some(Met { t, what: What::Person(p.who, part), point: o + d * t, normal: -d }); }
        }
        best
    }
    pub fn figure(&self, who: Entity) -> Option<&Figure> { self.people.iter().find(|p| p.who == who) }
}
pub fn floor(town: &Town, at: Vec3) -> f32 { town.city.height_at(at.x as f64, at.z as f64, at.y as f64) as f32 }

/// Ground and walls: long steps first, short ones near something
pub fn world(town: &Town, o: Vec3, d: Vec3, max: f32) -> Option<Met> {
    let under = |p: Vec3| p.y <= floor(town, p + Vec3::Y * 0.05);
    let near = |a: f32, b: f32| -> Option<Met> {
        let mut t = (a - 0.05).max(0.0);
        while t <= b {
            let p = o + d * t;
            if let Some(c) = town.city.collide(p.x as f64, p.z as f64, 0.045, p.y.min(2.45) as f64).filter(|_| p.y < 60.0) {
                let n = Vec3::new(c.nx as f32, 0.0, c.nz as f32);
                let n = if n.dot(d) > 0.0 { -n } else { n };
                return Some(Met { t, what: What::Wall, point: Vec3::new(c.x as f32, p.y, c.z as f32) - n * 0.043, normal: n });
            }
            t += 0.05;
        }
        None
    };
    let (mut before, mut t) = (0.0, 0.2);
    while t < max {
        let p = o + d * t;
        if under(p) {
            let (mut a, mut b) = (before, t);
            for _ in 0..9 { let m = (a + b) / 2.0; if under(o + d * m) { b = m; } else { a = m; } }
            return near(before, b).or(Some(Met { t: b, what: What::Ground, point: o + d * b, normal: Vec3::Y }));
        }
        if p.y < 60.0 && town.city.collide(p.x as f64, p.z as f64, 0.42, p.y.min(2.45) as f64).is_some() && let Some(w) = near(before, t + 0.8) { return Some(w); }
        before = t;
        t += 0.75;
    }
    None
}

/// The middle of the chest, for aiming and for blows
pub fn chest(b: &Body) -> Vec3 { if matches!(b.mode, Mode::Walk | Mode::ToCar) { b.place.as_vec3() + Vec3::Y * 1.32 } else { b.lying().map_or_else(|| b.joint(SPINE2).as_vec3(), |j| j[0].as_vec3()) } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_meets_limbs_and_vehicles() {
        assert_eq!(capsule(Vec3::new(0.0, 1.0, -5.0), Vec3::Z, 50.0, Vec3::ZERO, Vec3::Y * 2.0, 0.1), Some(4.9));
        assert_eq!(capsule(Vec3::new(0.2, 1.0, -5.0), Vec3::Z, 50.0, Vec3::ZERO, Vec3::Y * 2.0, 0.1), None);
        assert_eq!(cuboid(Vec3::new(0.0, 0.0, -5.0), Vec3::Z, Vec3::ONE, 50.0), Some((4.0, -Vec3::Z)));
        for k in KINDS.iter() {
            let list = triangles(k.entry.file());
            assert!(list.len() > 500 && (k.entry.file() == "boron" || k.cabin.bike.is_some() || list.iter().any(|t| t.glass)), // the open Boron has no windows
                 "{}: {} triangles", k.entry.file(), list.len());
            let high = list.iter().map(|t| t.a.y).fold(0.0, f32::max);
            assert!((high - k.cabin.size.z).abs() < 0.2, "{} is {high} m high", k.entry.file());
        }
    }
}
