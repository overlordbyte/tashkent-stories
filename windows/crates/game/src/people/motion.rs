//! Recorded movements of people, the same files and rules as `rig.js` of the browser game.
//! A pose holds one turn per bone, relative to its parent (none = the rest pose), and the place of the hips.

use bevy::prelude::*;
use serde::Deserialize;
use std::collections::HashMap;

pub const N: usize = 52;
/// Every person has these bones, in this order. The left hand's and arm's come first, the right side mirrors them.
pub mod bone {
    pub const HIPS: usize = 0;
    pub const SPINE: usize = 1;
    pub const SPINE1: usize = 2;
    pub const SPINE2: usize = 3;
    pub const NECK: usize = 4;
    pub const HEAD: usize = 5;
    // the left one; `side` gives the same bone on the other side
    pub const CLAVICLE: usize = 6;
    pub const UPPER_ARM: usize = 7;
    pub const FOREARM: usize = 8;
    pub const HAND: usize = 9;
    pub const THIGH: usize = 10;
    pub const CALF: usize = 11;
    pub const FOOT: usize = 12;
    pub const TOE: usize = 13;
    pub const THUMB: usize = 14;
    pub const INDEX: usize = 17;
    pub const MIDDLE: usize = 20;
    /// The bone of the left side as it is, or the same one on the right
    pub const fn side(b: usize, s: usize) -> usize { if s == 0 { b } else { b + 23 } }
}
use bone::*;

#[derive(Clone, Debug)]
pub struct Pose { pub turn: [Quat; N], pub hips: Vec3 }
impl Default for Pose { fn default() -> Self { Pose { turn: [Quat::IDENTITY; N], hips: Vec3::ZERO } } }


impl Pose {
    pub fn blend(&mut self, to: &Pose, w: f32) {
        if w <= 0.0 { return; }
        if w >= 1.0 { *self = to.clone(); return; }
        for (a, b) in self.turn.iter_mut().zip(&to.turn) { *a = a.slerp(*b, w); }
        self.hips = self.hips.lerp(to.hips, w);
    }
    /// Turns a bone further, seen from its parent
    pub fn add(&mut self, b: usize, q: Quat) { self.turn[b] = q * self.turn[b]; }
}

pub struct Clip { pub frames: usize, pub length: f32, pub fps: f32, pub speed: f32, pub strides: f32, pub phase: f32, pub hips: Vec<Vec3>, pub turns: Vec<[i16; 4]>,
    /// Only those of `moves.json`, which keep the way through the room: what they show, man or woman (none: either), and which feet carry (bit 0 left, 1 right)
    pub tags: Vec<String>, pub cyclic: bool, pub sex: Option<usize>, pub down: Vec<u8>, /// a jump: the last picture with a foot on the ground, and the first after it
    pub air: Option<[f32; 2]>, /// a running jump that lands on both feet
    pub both: bool }

#[derive(Deserialize)]
struct ClipHead { o: usize, n: usize, dur: f32, fps: Option<f32>, speed: Option<f32>, strides: Option<f32>, phase: Option<f32>, #[serde(default)] tags: Vec<String>, #[serde(default)] cyclic: bool, sex: Option<String>, #[serde(default)] contacts: String, takeoff: Option<f32>, touch: Option<f32>, first: Option<String> }
#[derive(Deserialize)]
struct Head { #[serde(default)] names: Vec<String>, #[serde(default)] parent: Vec<i32>, #[serde(default)] rest: Vec<[f32; 3]>, fps: Option<f32>, clips: HashMap<String, ClipHead> }

/// The number of a recording in `Motion`
pub type ClipId = usize;

pub struct Motion { pub rest: [Vec3; N], pub parent: [usize; N], pub clips: Vec<Clip>, names: HashMap<String, ClipId> }

pub const NO_PARENT: usize = usize::MAX;

impl Motion {
    pub fn new(files: &[(Vec<u8>, Vec<u8>)]) -> Motion {
        let mut m = Motion { rest: [Vec3::ZERO; N], parent: [NO_PARENT; N], clips: Vec::new(), names: HashMap::new() };
        for (json, data) in files {
            let h: Head = serde_json::from_slice(json).expect("description of the movements");
            if !h.names.is_empty() {
                assert!(h.names.len() == N && h.names[THIGH] == "thighL" && h.names[side(THIGH, 1)] == "thighR" && h.names[side(HAND, 1)] == "handR" && h.names[side(INDEX, 1)] == "index1R", "the bones have another order");
                for i in 0..N { m.rest[i] = h.rest[i].into(); m.parent[i] = if h.parent[i] < 0 { NO_PARENT } else { h.parent[i] as usize }; }
            }
            let mut list: Vec<_> = h.clips.into_iter().collect();
            list.sort_by(|a, b| a.0.cmp(&b.0));
            for (name, c) in list {
                let f = |at: usize| f32::from_le_bytes(data[at..at + 4].try_into().unwrap());
                let i = |at: usize| i16::from_le_bytes([data[at], data[at + 1]]);
                let mut hips: Vec<Vec3> = (0..c.n).map(|k| Vec3::from_array(std::array::from_fn(|a| f(c.o + (k * 3 + a) * 4)))).collect();
                let q = c.o + c.n * 12;
                let turns = (0..c.n * N).map(|k| std::array::from_fn(|a| i(q + (k * 4 + a) * 2))).collect();
                if c.strides.is_some() { hips = smooth(&hips); }
                m.names.insert(name, m.clips.len());
                m.clips.push(Clip { frames: c.n, length: c.dur, fps: c.fps.or(h.fps).unwrap_or(30.0), speed: c.speed.unwrap_or(0.0), strides: c.strides.unwrap_or(0.0), phase: c.phase.unwrap_or(0.0), hips, turns, cyclic: c.cyclic, sex: match c.sex.as_deref() { Some("m") => Some(0), Some("f") => Some(1), _ => None }, down: letters(&c.contacts), both: c.first.as_deref() == Some("both") && c.tags.iter().any(|t| t == "run"), tags: c.tags, air: c.takeoff.zip(c.touch).map(|(a, b)| [a, b]) });
            }
        }
        m
    }
    #[cfg(test)]
    pub fn name(&self, id: ClipId) -> String { self.names.iter().find(|n| *n.1 == id).map_or_else(|| format!("steady{:.1}", self.clips[id].speed), |n| n.0.clone()) }
    pub fn add(&mut self, c: Clip) -> ClipId { self.clips.push(c); self.clips.len() - 1 }
    pub fn id(&self, name: &str) -> ClipId { *self.names.get(name).unwrap_or_else(|| panic!("there is no movement {name}")) }
    /// All recordings of walking and running
    pub fn walks(&self) -> impl Iterator<Item = ClipId> + '_ { (0..self.clips.len()).filter(|c| self.clips[*c].strides > 0.0) }

    /// `t` in seconds; `scale`: how tall the hips of this person are, compared to the recording
    pub fn sample(&self, id: ClipId, t: f32, scale: f32, out: &mut Pose, looped: bool, mirror: bool) {
        let c = &self.clips[id];
        self.at(c, t * c.fps, scale, out, looped, mirror);
    }
    /// The same by the number of the picture
    pub fn frame(&self, id: ClipId, f: f32, scale: f32, out: &mut Pose, mirror: bool) { self.at(&self.clips[id], f, scale, out, false, mirror); }
    fn at(&self, c: &Clip, f: f32, scale: f32, out: &mut Pose, looped: bool, mirror: bool) {
        let last = (c.frames - 1) as f32;
        let f = if looped { f.rem_euclid(last) } else { f.clamp(0.0, last - 1e-3) };
        let i = (f as usize).min(c.frames - 2);
        let u = f - i as f32;
        // a curve through four pictures: straight lines between them would shake the limbs thirty times a second
        let (l, wrap) = (c.frames - 1, c.strides > 0.0 && looped);
        let (i0, i3) = (if i > 0 { i - 1 } else if wrap { l - 1 } else { i }, if i + 2 <= l { i + 2 } else if wrap { 1 } else { i + 1 });
        let (u2, u3) = (u * u, u * u * u);
        let w = [-0.5 * u3 + u2 - 0.5 * u, 1.5 * u3 - 2.5 * u2 + 1.0, -1.5 * u3 + 2.0 * u2 + 0.5 * u, 0.5 * u3 - 0.5 * u2];
        for k in 0..N {
            let s = if mirror { swap(k) } else { k };
            let get = |f: usize| Vec4::from_array(c.turns[f * N + s].map(f32::from));
            let a = get(i);
            let near = |b: Vec4| if a.dot(b) < 0.0 { -b } else { b };
            let q = (near(get(i0)) * w[0] + a * w[1] + near(get(i + 1)) * w[2] + near(get(i3)) * w[3]).normalize();
            out.turn[k] = Quat::from_vec4(if mirror { Vec4::new(q.x, -q.y, -q.z, q.w) } else { q });
        }
        let mut h = c.hips[i0] * w[0] + c.hips[i] * w[1] + c.hips[i + 1] * w[2] + c.hips[i3] * w[3];
        if mirror { h.x = -h.x; }
        out.hips = h * scale;
    }
    /// `phase` of a stride, 0 = left foot furthest ahead; its whole part counts strides
    pub fn stride(&self, id: ClipId, phase: f32, scale: f32, out: &mut Pose) {
        let c = &self.clips[id];
        self.sample(id, (phase + c.phase) / c.strides * c.length, scale, out, true, false);
    }
    pub fn stride_length(&self, id: ClipId, scale: f32) -> f32 { let c = &self.clips[id]; c.speed * c.length / c.strides * scale }
}

/// Base64
fn letters(s: &str) -> Vec<u8> {
    let v: Vec<u32> = s.bytes().filter_map(|b| Some(match b { b'A'..=b'Z' => b - b'A', b'a'..=b'z' => b - b'a' + 26, b'0'..=b'9' => b - b'0' + 52, b'+' => 62, b'/' => 63, _ => return None } as u32)).collect();
    v.chunks(4).flat_map(|c| { let n = c.iter().fold(0, |n, d| n << 6 | d) << (6 * (4 - c.len())); (0..c.len() - 1).map(move |k| (n >> (16 - 8 * k)) as u8) }).collect()
}

/// The same bone on the other side of the body
pub const fn swap(k: usize) -> usize { match k { 6..=28 => k + 23, 29..=51 => k - 23, _ => k } }

/// The hips of a repeating movement without the recording's shake, and always over the same point
fn smooth(h: &[Vec3]) -> Vec<Vec3> {
    let l = h.len() - 1;
    let mut o: Vec<Vec3> = (0..=l).map(|i| { let k = i % l; h[k] * 0.5 + (h[(k + 1) % l] + h[(k + l - 1) % l]) * 0.25 }).collect();
    let z = o[..l].iter().map(|p| p.z).sum::<f32>() / l as f32;
    for p in &mut o { p.z -= z; }
    o
}

/// The movements that ship with the game
pub fn load() -> Motion { Motion::new(&[(crate::pak::read("person/motion.json"), crate::pak::read("person/motion.bin")), (crate::pak::read("person/people.json"), crate::pak::read("person/people.bin")), (crate::pak::read("person/moves.json"), crate::pak::read("person/moves.bin")), (crate::pak::read("person/jumps.json"), crate::pak::read("person/jumps.bin")), (crate::pak::read("person/acts.json"), crate::pak::read("person/acts.bin"))]) }

pub fn ss(a: f32, b: f32, v: f32) -> f32 { let t = ((v - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
pub fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
pub fn turn_of(a: f32) -> f32 { (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI }
