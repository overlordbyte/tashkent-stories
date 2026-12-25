//! What one person wears instead of what their model came with: other colours for shirt, trousers, shoes and hair, a beard, hats, glasses, a bag.
//! The models have one picture for the body and one for the head, laid out in the same way for everybody. Which point of the picture is cloth and which is skin
//! follows from the bones under it, from the pieces it is cut into, and from its colour; hats and glasses are made to the measure of the head.
//! Nothing here is drawn by hand for one of the models, so it works for all of them, and with nothing chosen nothing changes.

use super::looks::{self, CapHead, JOINT, Raw, RawPart, Shape, WEIGHT, WHO, cap_part, glb, mapped};
use super::motion::{N, bone::*, lerp, ss};
use crate::pak::{self, NORMAL};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use image::{Rgba, RgbaImage};
use std::f32::consts::{PI, TAU};

pub type Rgb = [u8; 3];
/// 0 is always what the model has itself
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Attire { /// 1 nothing, then HATS
    pub hat: u8, pub glasses: u8, pub bag: u8, pub beard: u8, pub shirt: Option<Rgb>, pub trousers: Option<Rgb>, pub shoes: Option<Rgb>, pub hair: Option<Rgb> }

// numbers of the hats
pub const BARE: u8 = 1;
const CAPS: [&str; 3] = ["doppi", "andijon", "iroqi"]; // 2, 3, 4
const PEAK: u8 = 5;
const KNIT: u8 = 6;
const FLAPS: u8 = 7;
const FUR: u8 = 8;
const STRAW: u8 = 9;

fn soft([r, g, b]: [f32; 3]) -> Vec3 { Vec3::new(r, g, b) }
fn light(c: u8) -> f32 { (c as f32 / 255.0).powf(2.2) }
fn paint(c: Rgb) -> Vec3 { soft(c.map(light)) }
fn at(p: &RgbaImage, x: u32, y: u32) -> Vec3 { let c = p.get_pixel(x, y).0; soft([c[0], c[1], c[2]].map(light)) }
fn put(p: &mut RgbaImage, x: u32, y: u32, c: Vec3) { let a = p.get_pixel(x, y).0[3]; let [r, g, b] = c.to_array().map(|v| (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0 + 0.5) as u8); p.put_pixel(x, y, Rgba([r, g, b, a])); }
fn lum(c: Vec3) -> f32 { c.dot(Vec3::new(0.3, 0.59, 0.11)) }
fn root(c: Vec3) -> Vec3 { c.max(Vec3::ZERO).powf(0.5) }
fn chroma(c: Vec3) -> Vec3 { c / (c.element_sum() + 0.004) }
fn middle(mut l: Vec<Vec3>) -> Vec3 { if l.is_empty() { return Vec3::ZERO; } std::array::from_fn::<f32, 3, _>(|k| { let n = l.len() / 2; l.select_nth_unstable_by(n, |a, b| a[k].total_cmp(&b[k])).1[k] }).into() }
/// Always the same chance for the same place
fn chance(x: i32, y: i32) -> f32 { let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77); h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D); h ^= h >> 13; (h & 0xffff) as f32 / 65535.0 }

/// What this person can wear at all: something on the head and another colour of hair (not whose hat is part of the model), a beard
pub fn suits(look: u8) -> [bool; 2] { let w = &WHO[look as usize % WHO.len()]; [!w.hat && !w.police, !w.woman()] }
/// The rest is left out
pub fn fitting(look: u8, a: Attire) -> Attire { let [head, beard] = suits(look); Attire { hat: if head && a.hat <= STRAW { a.hat } else { 0 }, hair: a.hair.filter(|_| head), beard: if beard && a.beard <= 4 { a.beard } else { 0 }, glasses: if a.glasses <= 4 { a.glasses } else { 0 }, bag: if a.bag <= 2 { a.bag } else { 0 }, ..a } }

/// A look with these things on
pub fn read(look: u8, a: &Attire) -> Raw {
    let who = &WHO[look as usize];
    let cap = (!who.hat && !who.police).then(|| pak::Parts::<CapHead>::open(&format!("person/{}.cap", who.id)));
    let on = cap.as_ref().filter(|_| a.hat > BARE || a.hat == 0 && who.cap(look as usize));
    let mut joints = [Vec3::ZERO; N];
    let lods = (0..3).map(|lod| {
        let (mut extra, mut face) = (Bits::default(), None);
        let mut change = |name: &str, s: &mut Shape, p: &mut RgbaImage| match name {
            "body" => { dye(s, p, a); if a.bag > 0 { bag(&mut extra, s, a.bag); } }
            "head" => { face = Face::of(s); shave(s, p, a, who.woman(), lod < 2); }
            "opacity" => if let Some(c) = a.hair { tint(p, c); },
            _ => {}
        };
        let mut parts = glb(&pak::read(&format!("person/{}.{lod}.glb", who.id)), &mut joints, on.map(|c| Vec4::from_array(c.head.plane)), Some(&mut change));
        if let Some(c) = on {
            match a.hat { 0 => parts.push(cap_part(c, &c.head.kind)), h if (h as usize) < 2 + CAPS.len() => parts.push(cap_part(c, CAPS[h as usize - 2])), h => hat(&mut extra, &Rim::of(c), h) }
        }
        if a.glasses > 0 && let Some(f) = &face { glasses(&mut extra, f, a.glasses); }
        if !extra.index.is_empty() { parts.push(extra.part()); }
        if who.police || who.medic { parts.push(looks::gear(&format!("person/{}.gear", who.id))); }
        parts
    }).collect();
    Raw { joints, lods }
}

// ---------- cloth

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Limb { Hand, Foot, Thigh, Calf, Hips, Waist, Forearm, Arm, Chest }
use Limb::*;
fn limb(b: u8) -> Limb {
    let b = b as usize;
    let b = if b >= CLAVICLE + 23 { b - 23 } else { b };
    match b { HIPS => Hips, SPINE => Waist, FOOT | TOE => Foot, THIGH => Thigh, CALF => Calf, UPPER_ARM => Arm, FOREARM => Forearm, b if b == HAND || b >= THUMB => Hand, _ => Chest }
}
/// The piece of the picture that each point belongs to: pieces are what hangs together in the net of triangles
fn pieces(s: &Shape) -> Vec<u32> {
    let mut up: Vec<u32> = (0..s.places.len() as u32).collect();
    fn top(up: &mut [u32], mut i: u32) -> u32 { while up[i as usize] != i { up[i as usize] = up[up[i as usize] as usize]; i = up[i as usize]; } i }
    for t in s.index.chunks_exact(3) { let a = top(&mut up, t[0]); for k in &t[1..] { let b = top(&mut up, *k); up[b as usize] = a; } }
    (0..up.len() as u32).map(|i| top(&mut up, i)).collect()
}
/// For every point of the picture the triangle that it is on, from 1 on
fn spread(s: &Shape, w: u32, h: u32) -> Vec<u32> {
    let mut on = vec![0u32; (w * h) as usize];
    let size = Vec2::new(w as f32, h as f32);
    for (n, t) in s.index.chunks_exact(3).enumerate() {
        let uv = [0, 1, 2].map(|k| s.uv[t[k] as usize]);
        let off = ((uv[0] + uv[1] + uv[2]) / 3.0).floor();
        let [a, b, c] = uv.map(|u| (u - off) * size - 0.5);
        let det = (b - a).perp_dot(c - a);
        if det.abs() < 1e-6 { continue; }
        let (lo, hi) = (a.min(b).min(c).floor(), a.max(b).max(c).ceil());
        for y in lo.y.max(0.0) as u32..=(hi.y.min(size.y - 1.0).max(0.0) as u32) { for x in lo.x.max(0.0) as u32..=(hi.x.min(size.x - 1.0).max(0.0) as u32) {
            let p = Vec2::new(x as f32, y as f32);
            let (v, u) = ((p - a).perp_dot(c - a) / det, (b - a).perp_dot(p - a) / det);
            // a little over the edge, because the graphics card mixes neighbours there
            let e = 3.0 / (det.abs().sqrt());
            let k = (y * w + x) as usize;
            if v >= 0.0 && u >= 0.0 && u + v <= 1.0 { on[k] = n as u32 + 1; } else if on[k] == 0 && v >= -e && u >= -e && u + v <= 1.0 + e { on[k] = n as u32 + 1; }
        } }
    }
    on
}

fn dye(s: &Shape, p: &mut RgbaImage, a: &Attire) {
    let wish = [a.shirt, a.trousers, a.shoes];
    if wish == [None; 3] { return; }
    let (w, h) = p.dimensions();
    let on = spread(s, w, h);
    let tris: Vec<Limb> = s.index.chunks_exact(3).map(|t| {
        let mut sum = [0u32; 9];
        for i in t { for k in 0..4 { sum[limb(s.joints[*i as usize][k]) as usize] += s.weights[*i as usize][k] as u32; } }
        [Hand, Foot, Thigh, Calf, Hips, Waist, Forearm, Arm, Chest][(0..9).max_by_key(|k| sum[*k]).unwrap()]
    }).collect();
    let colour: Vec<Vec3> = p.pixels().map(|c| soft([c.0[0], c.0[1], c.0[2]].map(light))).collect();
    let of = |k: usize| on[k].checked_sub(1).map(|n| tris[n as usize]);
    let all = |l: &[Limb], keep: &dyn Fn(usize) -> bool| (0..on.len()).step_by(3).filter(|k| of(*k).is_some_and(|b| l.contains(&b)) && keep(*k)).map(|k| colour[k]).collect::<Vec<_>>();
    let any: &dyn Fn(usize) -> bool = &|_| true;
    // like the hands, where cloth cannot be that colour by chance
    let hand = middle(all(&[Hand], any));
    let (tone, bright) = (chroma(hand), lum(hand));
    let near = |c: Vec3, k: f32| { let l = lum(c); chroma(c).distance(tone) < 0.07 * k && l > bright * 0.3 / k && l < bright * 2.0 * k };
    let like = |c: Vec3| near(c, 1.0);
    let share = |l: &[Limb]| { let v = all(l, any); v.iter().filter(|c| like(**c)).count() as f32 / v.len().max(1) as f32 };
    let (fore, chest) = (middle(all(&[Forearm], any)), middle(all(&[Chest, Waist], any)));
    let (arms, legs, neck) = (share(&[Forearm]) > 0.4 && fore.distance(chest) > fore.distance(hand), share(&[Thigh]) < 0.6, share(&[Chest]) < 0.3);
    let calves = legs && share(&[Calf]) > 0.3;
    let skin = |k: usize| match of(k) { Some(Hand) => true, Some(Foot) => like(colour[k]), Some(Forearm | Arm) => arms && near(colour[k], 1.5), Some(Thigh | Calf) => legs && near(colour[k], if calves { 1.8 } else { 1.0 }), Some(Chest) => neck && like(colour[k]), _ => false };
    let cloth: &dyn Fn(usize) -> bool = &|k| !skin(k);
    let shirt = middle(all(&[Chest, Arm], cloth));
    let leg = all(&[Thigh, Calf], cloth);
    let mids = [shirt, if leg.len() > 100 { middle(leg) } else { shirt }, middle(all(&[Foot], cloth))];
    // hips and waist: part of whichever has their colour; a hem over the shoe is still the trousers
    let mut sums = vec![(Vec3::ZERO, 0.0f32); tris.len()];
    for (k, n) in on.iter().enumerate() { if *n > 0 { let s = &mut sums[*n as usize - 1]; s.0 += colour[k]; s.1 += 1.0; } }
    let own = pieces(s);
    let mut chests = std::collections::HashMap::<u32, [u32; 2]>::new();
    for (n, l) in tris.iter().enumerate() { let e = chests.entry(own[s.index[n * 3] as usize]).or_default(); match l { Chest | Arm | Forearm => e[0] += 1, Thigh | Calf => e[1] += 1, _ => {} } }
    let differ = root(mids[0]).distance(root(mids[1])) > 0.12;
    let part: Vec<usize> = tris.iter().enumerate().map(|(n, l)| {
        let c = root(sums[n].0 / sums[n].1.max(1.0));
        let far = |k: usize| c.distance(root(mids[k]));
        let [up, down] = chests[&own[s.index[n * 3] as usize]];
        match l { Hand | Forearm | Arm | Chest => 0, Thigh | Calf => 1, Hips | Waist => if up > 0 { (differ && far(1) < far(0) * 0.6) as usize } else { (far(1) < far(0) + 0.05) as usize }, Foot => if down > 4 && far(1) < far(2) + 0.1 || far(1) < far(2) * 0.6 && s.index[n * 3..n * 3 + 3].iter().all(|i| s.places[*i as usize].y > 0.07) { 1 } else { 2 } }
    }).collect();
    for k in 0..on.len() {
        if on[k] == 0 || skin(k) { continue; }
        let n = part[on[k] as usize - 1];
        let Some(c) = wish[n] else { continue };
        put(p, k as u32 % w, k as u32 / w, shade(colour[k], mids[n], paint(c)));
    }
}
/// The folds stay, the colour is another
fn shade(old: Vec3, mid: Vec3, new: Vec3) -> Vec3 { let r = (lum(old) / lum(mid).max(0.004)).min(4.0); let r = if lum(mid) < 0.05 { r.powf(0.8) } else { r }; new * (0.25 + 0.75 * r).min(1.7) }

// ---------- the head. (0.5, 0.35) of its picture is the middle of the face, for everybody

fn tint(p: &mut RgbaImage, c: Rgb) {
    let mid = middle(p.pixels().step_by(3).filter(|q| q.0[3] > 128).map(|q| soft([q.0[0], q.0[1], q.0[2]].map(light))).filter(|c| lum(*c) > 0.0008).collect());
    let new = paint(c);
    for q in p.pixels_mut() { let old = soft([q.0[0], q.0[1], q.0[2]].map(light)); let [r, g, b] = shade(old, mid, new).to_array().map(|v| (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8); q.0 = [r, g, b, q.0[3]]; }
}
/// Mean colour of a part of the picture
fn area(p: &RgbaImage, [x0, y0, x1, y1]: [f32; 4]) -> Vec<Vec3> {
    let (w, h) = p.dimensions();
    (0..400).map(|i| { let (u, v) = ((i % 20) as f32 / 19.0, (i / 20) as f32 / 19.0); at(p, (lerp(x0, x1, u) * (w - 1) as f32) as u32, (lerp(y0, y1, v) * (h - 1) as f32) as u32) }).collect()
}

/// How thick the beard is there, 0 to 1
fn beard(kind: u8, u: f32, v: f32) -> f32 {
    let d = (u - 0.5).abs();
    let lips = 1.0 - ss(0.75, 1.15, ((d / 0.042).powi(2) + ((v - 0.402) / 0.013).powi(2)).sqrt());
    let line = |y: f32, half: f32| 1.0 - ss(half * 0.6, half * 1.15, (v - y).abs());
    let lash = line(0.3815 + (d - 0.028).max(0.0) * 0.55, 0.012) * (1.0 - ss(0.052, 0.07, d)) * lerp(0.75, 1.0, ss(0.0, 0.006, d));
    let chin = (1.0 - ss(0.028, 0.046, d)) * ss(0.418, 0.428, v) * (1.0 - ss(0.478, 0.505, v));
    let ring = (1.0 - ss(0.008, 0.015, (d - 0.054).abs())) * ss(0.385, 0.395, v) * (1.0 - ss(0.44, 0.46, v));
    let full = { let high = 0.418 - 0.125 * ((d - 0.035).max(0.0) / 0.15).powf(1.5); let low = 0.528 - d * 0.2 - 2.3 * d * d; ss(high - 0.016, high + 0.016, v) * (1.0 - ss(low - 0.025, low + 0.02, v)) * (1.0 - ss(0.185, 0.2, d)) }.max(ring);
    (match kind { 1 => lash, 2 => lash.max(chin).max(ring), 3 => lash.max(full), 4 => lash.max(full) * 0.45, _ => 0.0 }) * (1.0 - lips)
}

/// Hair of another colour, and a beard
fn shave(s: &mut Shape, p: &mut RgbaImage, a: &Attire, woman: bool, thick: bool) {
    let kind = if woman { 0 } else { a.beard };
    if a.hair.is_none() && kind == 0 { return; }
    let (w, h) = p.dimensions();
    let hair = { let mut l = area(p, [0.03, 0.1, 0.16, 0.24]); l.extend(area(p, [0.84, 0.1, 0.97, 0.24])); middle(l) };
    let skin = middle(area(p, [0.42, 0.325, 0.58, 0.355]));
    let (from, way) = (root(skin), root(hair) - root(skin));
    let mine = a.hair.map(paint);
    let bristle = mine.unwrap_or(hair) * 0.8;
    // plaits and the like are pieces of their own, in the lower part of the picture
    let (own, on) = if mine.is_some() { (pieces(s), spread(s, w, h)) } else { default() };
    let piece = |x: u32, y: u32| on[(y * w + x) as usize].checked_sub(1).map(|n| own[s.index[n as usize * 3] as usize]);
    let face = if mine.is_some() { piece(w / 2, h * 35 / 100) } else { None };
    for y in 0..h { for x in 0..w {
        let (u, v) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
        if v > 0.62 && !(u > 0.36 && v > 0.66) { continue; }
        let old = at(p, x, y);
        let mut c = old;
        if let Some(new) = mine {
            let k = if v > 0.62 { (piece(x, y).is_some_and(|p| Some(p) != face) && root(old).distance(root(hair)) < 0.3) as u8 as f32 } else {
                let face = ss(0.85, 1.15, (((u - 0.5) / 0.14).powi(2) + ((v - 0.35) / 0.15).powi(2)).sqrt());
                let like = (root(old) - from).dot(way) / way.length_squared().max(0.0004);
                let sure = if woman { 0.8 * ss(0.28, 0.33, (u - 0.5).abs()) * (1.0 - ss(0.26, 0.32, v)) } else { 0.0 };
                ss(0.42, 0.85, like).max(sure) * face * (1.0 - ss(0.44, 0.53, v))
            };
            if k > 0.0 { c = c.lerp(shade(old, hair, new), k); }
        }
        if kind > 0 && (0.3..0.7).contains(&u) && (0.32..0.56).contains(&v) {
            let k = beard(kind, u, v);
            if k > 0.0 {
                // hairs run down, a little to the side
                let hairs = chance(((u + (v - 0.42) * (u - 0.5) * 1.6) * 330.0) as i32, (v * 74.0) as i32) * 0.65 + chance((u * 512.0) as i32, (v * 190.0) as i32) * 0.35;
                let k = if kind == 4 { k * ss(0.35, 0.75, hairs) } else { (k * 1.5 - (1.0 - k) * hairs).clamp(0.0, 1.0) * (0.8 + 0.2 * hairs) };
                c = c.lerp(bristle * (0.35 + 1.25 * hairs), k.min(0.96));
            }
        }
        if c != old { put(p, x, y, c); }
    } }
    if thick && kind > 0 && kind < 4 { for i in 0..s.places.len() { let u = s.uv[i]; let k = beard(kind, u.x, u.y); if k > 0.0 { let n = s.normals[i]; s.places[i] += n * k * if kind == 1 || u.y < 0.4 { 0.004 } else { 0.008 }; } } }
}

/// Where things are on a head
struct Face { eyes: [Vec3; 2], ears: [Vec3; 2], front: f32 }
impl Face {
    fn of(s: &Shape) -> Option<Face> {
        let find = |u: f32, v: f32| -> Option<Vec3> {
            let p = Vec2::new(u, v);
            let near = |i: &usize| s.uv[*i].distance_squared(p);
            s.index.chunks_exact(3).find_map(|t| {
                let [a, b, c] = [0, 1, 2].map(|k| s.uv[t[k] as usize]);
                let det = (b - a).perp_dot(c - a);
                if det.abs() < 1e-9 { return None; }
                let (y, x) = ((p - a).perp_dot(c - a) / det, (b - a).perp_dot(p - a) / det);
                (y >= 0.0 && x >= 0.0 && x + y <= 1.0).then(|| s.places[t[0] as usize] * (1.0 - x - y) + s.places[t[1] as usize] * y + s.places[t[2] as usize] * x)
            }).or_else(|| (0..s.uv.len()).min_by(|a, b| near(a).total_cmp(&near(b))).map(|i| s.places[i]))
        };
        let mut eyes = [find(0.44, 0.28)?, find(0.56, 0.28)?];
        let mut ears = [find(0.3, 0.3)?, find(0.7, 0.3)?];
        if eyes[0].x > eyes[1].x { eyes.swap(0, 1); ears.swap(0, 1); }
        // the bridge of the nose and the brows
        let mid = (eyes[0] + eyes[1]) / 2.0;
        let front = s.places.iter().filter(|p| (p.y - mid.y).abs() < 0.014 && (p.x - mid.x).abs() < 0.05).map(|p| p.z).fold(mid.z, f32::max);
        Some(Face { eyes, ears, front })
    }
}

// ---------- small things: hats, glasses, bags

/// Colours of the small things, a square of the picture for each
const COLOURS: [u32; 12] = [0x16171a, 0xb01c22, 0x20406e, 0xd9a93f, 0x6a4a30, 0x9c7b56, 0xe8e2d2, 0xd8bf86, 0x3a3d42, 0x2d6b46, 0x0a0a0c, 0xb9bec4];
const BLACK: u8 = 0;
const RED: u8 = 1;
const BLUE: u8 = 2;
const GOLD: u8 = 3;
const BROWN: u8 = 4;
const WHITE: u8 = 6;
const STRAWS: u8 = 7;
const GREY: u8 = 8;
const GREEN: u8 = 9;
const GLASS: u8 = 10;
const CELL: u32 = 16;

#[derive(Default)]
struct Bits { places: Vec<Vec3>, normals: Vec<Vec3>, uv: Vec<[f32; 2]>, joints: Vec<u8>, index: Vec<u32> }
impl Bits {
    fn point(&mut self, p: Vec3, n: Vec3, c: u8, b: usize) -> u32 {
        let k = self.places.len() as i32;
        self.places.push(p);
        self.normals.push(n.normalize_or(Vec3::Y));
        // anywhere in the square, so that a thing is not all one colour
        self.uv.push([(c as f32 + 0.15 + 0.7 * chance(k, 3)) / COLOURS.len() as f32, 0.15 + 0.7 * chance(k, 5)]);
        self.joints.push(b as u8);
        k as u32
    }
    /// Seen from the side that the normal points to
    fn quad(&mut self, q: [Vec3; 4], c: u8, b: usize) {
        let n = (q[1] - q[0]).cross(q[3] - q[0]) + (q[3] - q[2]).cross(q[1] - q[2]);
        let i = q.map(|p| self.point(p, n, c, b));
        self.index.extend([i[0], i[1], i[2], i[0], i[2], i[3]]);
    }
    fn cube(&mut self, at: Vec3, half: Vec3, turn: Quat, c: u8, b: usize) {
        for (n, u) in [(Vec3::X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::Z, Vec3::X)] { for s in [1.0, -1.0] {
            let (n, v) = (n * s, n.cross(u));
            let q = [-u - v * s, u - v * s, u + v * s, -u + v * s].map(|c| at + turn * ((n + c) * half));
            self.quad(if (q[1] - q[0]).cross(q[3] - q[0]).dot(turn * n) > 0.0 { q } else { [q[3], q[2], q[1], q[0]] }, c, b);
        } }
    }
    /// A wire through these points; `flat`: its width across `side`, and its thickness
    fn wire(&mut self, l: &[Vec3], closed: bool, side: impl Fn(usize) -> Vec3, [wide, thick]: [f32; 2], c: u8, b: usize) {
        let n = l.len();
        let first = self.places.len() as u32;
        for i in 0..n {
            let (a, z) = if closed { (l[(i + n - 1) % n], l[(i + 1) % n]) } else { (l[i.saturating_sub(1)], l[(i + 1).min(n - 1)]) };
            let along = (z - a).normalize_or(Vec3::Z);
            let x = (side(i) - along * side(i).dot(along)).normalize_or(Vec3::X);
            let y = along.cross(x);
            for k in 0..6 { let (s, d) = (k as f32 / 6.0 * TAU).sin_cos(); self.point(l[i] + x * d * wide + y * s * thick, x * d * thick + y * s * wide, c, b); }
        }
        for i in 0..if closed { n } else { n - 1 } { for k in 0..6u32 { let (p, q) = (first + i as u32 * 6, first + ((i + 1) % n) as u32 * 6); let m = (k + 1) % 6; self.index.extend([p + k, p + m, q + m, p + k, q + m, q + k]); } }
    }
    /// A sheet of points, rows of `n`, going round if `closed`; the normals follow from its shape
    fn sheet(&mut self, rows: &[Vec<Vec3>], closed: bool, c: impl Fn(usize) -> u8, b: usize) {
        let (first, n) = (self.places.len() as u32, rows[0].len());
        for (r, row) in rows.iter().enumerate() { for (i, p) in row.iter().enumerate() {
            let (l, m) = if closed { ((i + n - 1) % n, (i + 1) % n) } else { (i.saturating_sub(1), (i + 1).min(n - 1)) };
            let (d, u) = (r.saturating_sub(1), (r + 1).min(rows.len() - 1));
            self.point(*p, (row[m] - row[l]).cross(rows[u][i] - rows[d][i]), c(r), b);
        } }
        for r in 0..rows.len() as u32 - 1 { for i in 0..(if closed { n } else { n - 1 }) as u32 { let j = (i + 1) % n as u32; let (p, q) = (first + r * n as u32, first + (r + 1) * n as u32); self.index.extend([p + i, p + j, q + j, p + i, q + j, q + i]); } }
    }
    fn part(self) -> RawPart {
        let n = self.places.len();
        let p = RgbaImage::from_fn(CELL * COLOURS.len() as u32, CELL, |x, y| { let c = COLOURS[(x / CELL) as usize].to_be_bytes(); let k = 0.78 + 0.44 * chance(x as i32, y as i32); Rgba([c[1], c[2], c[3]].map(|v| (v as f32 * k).min(255.0) as u8).into_iter().chain([255]).collect::<Vec<_>>().try_into().unwrap()) });
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.places.iter().map(|p| p.to_array()).collect::<Vec<_>>())
            .with_inserted_attribute(NORMAL, VertexAttributeValues::Snorm8x4(self.normals.iter().map(|n| { let n = *n * 127.0; [n.x as i8, n.y as i8, n.z as i8, 0] }).collect()))
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(JOINT, VertexAttributeValues::Uint8x4(self.joints.iter().map(|b| [*b, 0, 0, 0]).collect()))
            .with_inserted_attribute(WEIGHT, VertexAttributeValues::Unorm8x4(vec![[255, 0, 0, 0]; n]))
            .with_inserted_indices(Indices::U32(self.index));
        RawPart { mesh, base: mapped(&p, true), normal: None, rough: 0.7, cut: false }
    }
}

/// The edge of a cap on this head: the middle, two ways in its plane and up, and how far it is all around
const ROUND: usize = 40;
struct Rim { mid: Vec3, x: Vec3, z: Vec3, up: Vec3, r: [f32; ROUND], /// how high the head is above it
    top: f32 }
impl Rim {
    fn of(c: &pak::Parts<CapHead>) -> Rim {
        let [a, b, d, w] = c.head.plane;
        let up = Vec3::new(a, b, d).normalize();
        let z = (Vec3::Z - up * up.z).normalize();
        let x = up.cross(z);
        let all: Vec<Vec3> = c.floats(0).as_chunks::<3>().0.iter().map(|p| Vec3::from_array(*p)).collect();
        let high = |p: Vec3| up.dot(p) + w / Vec3::new(a, b, d).length();
        let low: Vec<Vec3> = all.iter().copied().filter(|p| high(*p) < 0.03).collect();
        let (lo, hi) = low.iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), p| { let q = Vec2::new(p.dot(x), p.dot(z)); (l.min(q), h.max(q)) });
        let m = (lo + hi) / 2.0;
        let mid = x * m.x + z * m.y - up * (w / Vec3::new(a, b, d).length());
        let mut r = [0.0f32; ROUND];
        for p in &low { let q = Vec2::new((*p - mid).dot(x), (*p - mid).dot(z)); let k = (q.x.atan2(q.y).rem_euclid(TAU) / TAU * ROUND as f32) as usize % ROUND; r[k] = r[k].max(q.length()); }
        let mean = r.iter().filter(|v| **v > 0.0).sum::<f32>() / r.iter().filter(|v| **v > 0.0).count().max(1) as f32;
        for k in 0..ROUND { if r[k] == 0.0 { r[k] = [1, ROUND - 1, 2, ROUND - 2].iter().map(|d| r[(k + d) % ROUND]).find(|v| *v > 0.0).unwrap_or(mean); } }
        let r = std::array::from_fn(|k| (r[k] * 2.0 + r[(k + 1) % ROUND] + r[(k + ROUND - 1) % ROUND]) / 4.0);
        Rim { mid, x, z, up, r, top: all.iter().map(|p| high(*p)).fold(0.0, f32::max) }
    }
    /// All around so high, so much wider than the edge; `f` changes the distance and the height by the angle, 0 is ahead
    fn ring(&self, high: f32, k: f32, out: f32, f: impl Fn(f32) -> [f32; 2]) -> Vec<Vec3> {
        (0..ROUND).map(|i| { let a = (i as f32 + 0.5) / ROUND as f32 * TAU; let [o, h] = f(a); let (s, c) = a.sin_cos(); self.mid + (self.x * s + self.z * c) * (self.r[i] * k + out + o) + self.up * (high + h) }).collect()
    }
}
/// From 1 at the front to 0 at the side
fn ahead(a: f32, half: f32) -> f32 { let d = (a + PI).rem_euclid(TAU) - PI; (1.0 - (d / half).powi(2)).max(0.0) }

fn hat(b: &mut Bits, r: &Rim, kind: u8) {
    let same = |_: f32| [0.0, 0.0];
    let dome = |b: &mut Bits, top: f32, low: f32, out: f32, c: u8, lumps: f32| {
        let rows: Vec<Vec<Vec3>> = (0..=9).map(|i| { let t = i as f32 / 9.0; let (s, k) = (t * PI / 2.0).sin_cos(); let j = i as i32; r.ring(low + (top - low) * s, k.max(0.02).powf(0.75), out * k, |a| { let n = (chance((a * 9.0) as i32, j + kind as i32 * 40) - 0.5) * lumps; [n, n * 0.6] }) }).collect();
        b.sheet(&rows, true, |_| c, HEAD);
    };
    match kind {
        PEAK => {
            dome(b, r.top + 0.022, -0.012, 0.004, BLUE, 0.0);
            // the peak: out over the eyes, above and below
            for under in [false, true] {
                let row = |k: f32| (0..15).map(|i| { let a = (i as f32 / 14.0 - 0.5) * 2.0; let ang = a * 1.12; let n = ((ang.rem_euclid(TAU)) / TAU * ROUND as f32) as usize % ROUND; let (s, c) = ang.sin_cos(); let e = (1.0 - a * a).max(0.0).sqrt(); r.mid + (r.x * s + r.z * c) * (r.r[n] + 0.003 + 0.078 * e * k) + r.up * (-0.008 - 0.018 * k * e - if under { 0.004 } else { 0.0 }) }).collect::<Vec<_>>();
                let mut rows = [row(0.0), row(0.5), row(1.0)];
                if !under { rows.reverse(); }
                b.sheet(&rows, false, |_| if under { BLACK } else { BLUE }, HEAD);
            }
            b.cube(r.mid + r.up * (r.top + 0.023), Vec3::new(0.008, 0.005, 0.008), Quat::IDENTITY, WHITE, HEAD);
        }
        KNIT => {
            dome(b, r.top + 0.026, 0.012, 0.007, RED, 0.002);
            let rows: Vec<_> = [(-0.022, 0.006), (-0.018, 0.013), (0.0, 0.015), (0.018, 0.014), (0.022, 0.006)].map(|(h, o)| r.ring(h, 1.0, o, |a| [((a * ROUND as f32 / 2.0).sin()) * 0.0016, 0.0])).to_vec();
            b.sheet(&rows, true, |_| WHITE, HEAD);
            // a ball of wool
            let top = r.mid + r.up * (r.top + 0.045);
            let ball: Vec<Vec<Vec3>> = (0..=6).map(|i| { let t = (i as f32 / 6.0 - 0.5) * PI; (0..12).map(|k| { let a = k as f32 / 12.0 * TAU; let d = 0.026 + (chance(i * 13 + k, 9) - 0.5) * 0.006; top + (r.x * a.sin() + r.z * a.cos()) * t.cos() * d + r.up * t.sin() * d }).collect() }).collect();
            b.sheet(&ball, true, |_| WHITE, HEAD);
        }
        FLAPS => {
            dome(b, r.top + 0.03, 0.02, 0.012, GREY, 0.0);
            let fur = |i: i32| move |a: f32| { let n = (chance((a * 7.0) as i32, i) - 0.5) * 0.009; [n, n] };
            // lower at the ears and the neck, turned up at the forehead
            let low = |a: f32| -0.012 - 0.062 * ss(0.12, 0.55, 1.0 - ahead(a, 1.9)) * (1.0 - 0.25 * ahead(a - PI, 1.0));
            let rows: Vec<_> = [(0.0, 0.004, 1), (0.0, 0.02, 2), (0.5, 0.024, 3), (1.0, 0.023, 4), (1.0, 0.006, 5)].map(|(t, o, i)| r.ring(0.0, 1.0, o, move |a| { let [x, y] = fur(i)(a); [x, lerp(low(a), 0.058, t) + y] })).to_vec();
            b.sheet(&rows, true, |_| BROWN, HEAD);
        }
        FUR => {
            let rows: Vec<_> = [(-0.016, 0.006), (-0.016, 0.026), (0.012, 0.036), (0.05, 0.04), (0.085, 0.036), (0.11, 0.024), (0.12, 0.0)].iter().enumerate().map(|(i, (h, o))| { let k = i as i32; r.ring(*h, 1.0, *o, move |a| { let n = (chance((a * 8.0) as i32, k + 77) - 0.5) * 0.014; [n, n * 0.7] }) }).collect();
            b.sheet(&rows, true, |_| BLACK, HEAD);
            b.sheet(&[r.ring(0.12, 1.0, 0.0, same), r.ring(0.128, 0.5, 0.0, same), r.ring(0.128, 0.02, 0.0, same)], true, |_| BLACK, HEAD);
        }
        STRAW => {
            let c = r.top.max(0.075) + 0.02;
            b.sheet(&[r.ring(-0.004, 1.0, 0.004, same), r.ring(0.026, 1.0, 0.004, same)], true, |_| BROWN, HEAD);
            b.sheet(&[r.ring(0.026, 1.0, 0.003, same), r.ring(c * 0.8, 0.95, 0.0, same), r.ring(c, 0.8, 0.0, same), r.ring(c + 0.003, 0.4, 0.0, same), r.ring(c - 0.004, 0.02, 0.0, same)], true, |_| STRAWS, HEAD);
            let bow = |k: f32| move |a: f32| [0.0, (a.sin().powi(2) * 0.026 - a.cos().powi(2) * 0.012) * k];
            let brim = |d: f32| [(0.095, 1.0), (0.05, 0.45), (0.0, 0.0)].map(|(o, k)| r.ring(-0.004 - d, 1.0, o + 0.004, bow(k)));
            b.sheet(&brim(0.0), true, |_| STRAWS, HEAD);
            let mut under = brim(0.004);
            under.reverse();
            b.sheet(&under, true, |_| STRAWS, HEAD);
        }
        _ => {}
    }
}

fn glasses(b: &mut Bits, f: &Face, kind: u8) {
    let gap = (f.eyes[1].x - f.eyes[0].x).max(0.05);
    let mid = (f.eyes[0] + f.eyes[1]) / 2.0;
    let front = f.front.max(mid.z + 0.012) + 0.004;
    // half width and height of a glass, how square it is, colour of the frame and its thickness, and whether it is dark
    let (w, h, square, frame, thick, dark) = match kind { 1 => (0.029, 0.021, 4.0, BLACK, 0.0024, true), 2 => (0.028, 0.025, 2.4, GOLD, 0.0011, true), 3 => (0.023, 0.023, 2.0, GOLD, 0.0013, false), _ => (0.028, 0.02, 3.4, RED, 0.0026, false) };
    let place = |s: usize, x: f32, y: f32| { let side = if s == 0 { -1.0 } else { 1.0 }; let cx = mid.x + side * gap * 0.5 + x; let out = ((cx - mid.x).abs() - 0.02).max(0.0); Vec3::new(cx, mid.y - 0.002 + y - if kind == 2 { 0.002 } else { 0.0 }, front - out * out * 3.2) };
    let edge = |s: usize, a: f32, k: f32| { let (n, c) = a.sin_cos(); let q = (c.abs().powf(square) + n.abs().powf(square)).powf(-1.0 / square); let drop = if kind == 2 { 1.0 - 0.12 * n } else { 1.0 }; place(s, c * q * w * k * drop, n * q * h * k) };
    for s in 0..2 {
        let side = if s == 0 { -1.0 } else { 1.0 };
        let ring: Vec<Vec3> = (0..22).map(|i| edge(s, i as f32 / 22.0 * TAU, 1.0)).collect();
        b.wire(&ring, true, |_| Vec3::Z, [thick * 0.9, thick], frame, HEAD);
        if dark { for back in [0.0, -0.0015] {
            let c = b.point(place(s, 0.0, 0.0) + Vec3::Z * (0.002 + back), Vec3::Z, GLASS, HEAD);
            let l: Vec<u32> = (0..22).map(|i| { let p = edge(s, i as f32 / 22.0 * TAU, 1.0); b.point(p + Vec3::Z * back, Vec3::Z + (p - mid) * 6.0, GLASS, HEAD) }).collect();
            for i in 0..22 { let j = (i + 1) % 22; b.index.extend([c, l[i], l[j]]); }
        } }
        // over the ear and down behind it
        let hinge = place(s, side * w, h * 0.35);
        let ear = f.ears[if (f.ears[0].x < f.ears[1].x) == (s == 0) { 0 } else { 1 }];
        let x = ear.x.abs().max(hinge.x.abs() - 0.004) + 0.004;
        let arm = [hinge, Vec3::new(lerp(hinge.x, side * x, 0.8), hinge.y, lerp(hinge.z, ear.z, 0.35)), Vec3::new(side * x, hinge.y, ear.z), Vec3::new(side * (x - 0.004), hinge.y - 0.028, ear.z - 0.022)];
        b.wire(&arm, false, |_| Vec3::Y, [thick * 1.3, thick * 0.8], frame, HEAD);
    }
    b.wire(&[place(0, w * 0.98, h * 0.25), Vec3::new(mid.x, mid.y + h * 0.5, front + 0.003), place(1, -w * 0.98, h * 0.25)], false, |_| Vec3::Z, [thick, thick], frame, HEAD);
}

/// A bag on the back, with straps that lie on whatever the person wears
fn bag(b: &mut Bits, s: &Shape, kind: u8) {
    let trunk: Vec<Vec3> = (0..s.places.len()).filter(|i| matches!(limb(s.joints[*i][0]), Chest | Waist) && s.places[*i].x.abs() < 0.2).map(|i| s.places[i]).collect();
    let back = |y: f32| trunk.iter().filter(|p| (p.y - y).abs() < 0.05 && p.x.abs() < 0.1).map(|p| p.z).fold(0.0f32, f32::min);
    let (high, z) = (1.4, back(1.3).min(back(1.2)));
    let (half, main, other) = if kind == 1 { (Vec3::new(0.15, 0.2, 0.065), GREEN, BLACK) } else { (Vec3::new(0.21, 0.22, 0.09), BLUE, RED) };
    let mid = Vec3::new(0.0, high - half.y, z - half.z - 0.005);
    if kind == 1 {
        b.cube(mid, half, Quat::IDENTITY, main, SPINE2);
        b.cube(mid + Vec3::new(0.0, half.y - 0.01, -0.006), Vec3::new(half.x * 1.03, 0.045, half.z * 1.02), Quat::IDENTITY, other, SPINE2);
        b.cube(mid + Vec3::new(0.0, -0.075, -half.z - 0.018), Vec3::new(0.105, 0.085, 0.022), Quat::IDENTITY, main, SPINE2);
        b.cube(mid + Vec3::new(0.0, 0.0, -half.z - 0.022), Vec3::new(0.107, 0.007, 0.02), Quat::IDENTITY, GOLD, SPINE2);
        for x in [-1.0, 1.0] { b.cube(mid + Vec3::new(x * (half.x + 0.02), -0.09, 0.0), Vec3::new(0.02, 0.07, 0.04), Quat::IDENTITY, other, SPINE2); }
    } else { // the chequered bag of every market
        const M: usize = 9;
        for (n, u, v) in [(Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y), (Vec3::X, Vec3::NEG_Z, Vec3::Y), (Vec3::NEG_X, Vec3::Z, Vec3::Y), (Vec3::Y, Vec3::X, Vec3::NEG_Z), (Vec3::Z, Vec3::X, Vec3::Y), (Vec3::NEG_Y, Vec3::X, Vec3::Z)] {
            for i in 0..M { for j in 0..M {
                let c = match (i % 3 == 1, j % 3 == 1) { (true, true) => other, (true, false) => main, (false, true) => main, _ => WHITE };
                let p = |a: usize, d: usize| mid + (n + u * (a as f32 / M as f32 * 2.0 - 1.0) + v * (d as f32 / M as f32 * 2.0 - 1.0)) * half;
                b.quad([p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)], c, SPINE2);
            } }
        }
    }
    for x in [-0.1f32, 0.1] {
        // a rubber band around this slice of the chest
        let slice: Vec<Vec2> = trunk.iter().filter(|p| (p.x - x).abs() < 0.03 && p.y > 1.1).map(|p| Vec2::new(p.z, p.y)).collect();
        if slice.len() < 4 { continue; }
        let c = slice.iter().sum::<Vec2>() / slice.len() as f32;
        let line: Vec<Vec3> = (0..=16).map(|i| { let a = lerp(PI * 1.02, -0.55, i as f32 / 16.0); let d = Vec2::from_angle(a); let far = slice.iter().map(|p| (*p - c).dot(d)).fold(0.0, f32::max); let q = c + d * (far * 0.99 + 0.007); Vec3::new(x, q.y, q.x) }).collect();
        b.wire(&line, false, |_| Vec3::X, [0.02, 0.005], other, SPINE2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything on everybody: nothing falls out of the picture or into a hole
    #[test]
    fn everybody_can_wear_everything() {
        for look in [0u8, 1, 15, 32, 38] {
            for a in [Attire { hat: PEAK, glasses: 1, bag: 1, beard: 3, shirt: Some([200, 30, 30]), trousers: Some([20, 20, 30]), shoes: Some([250; 3]), hair: Some([220, 190, 120]) }, Attire { hat: STRAW, glasses: 2, bag: 2, beard: 1, ..default() }] {
                let raw = read(look, &a);
                assert_eq!(raw.lods.len(), 3);
                for l in &raw.lods { for p in l {
                    let Some(VertexAttributeValues::Float32x3(v)) = p.mesh.try_attribute_option(Mesh::ATTRIBUTE_POSITION).ok().flatten() else { panic!("no points") };
                    assert!(v.iter().all(|p| p.iter().all(|c| c.is_finite() && c.abs() < 2.1)), "{look}");
                } }
            }
        }
    }

    /// For looking at: cargo test dyed_pictures -- --ignored writes /tmp/dyed-*.png
    #[test]
    #[ignore]
    fn dyed_pictures() {
        let a = Attire { beard: 3, shirt: Some([40, 90, 190]), trousers: Some([215, 200, 165]), shoes: Some([150, 25, 25]), hair: Some([190, 60, 30]), ..default() };
        let mut sheets = [RgbaImage::new(2560, 1280), RgbaImage::new(2560, 1280)];
        for look in 0..50u8 {
            let mut change = |name: &str, s: &mut Shape, p: &mut RgbaImage| {
                let i = match name { "body" => { dye(s, p, &a); 0 } "head" => { shave(s, p, &a, WHO[look as usize].woman(), true); 1 } _ => return };
                image::imageops::replace(&mut sheets[i], &image::imageops::thumbnail(p, 256, 256), (look % 10) as i64 * 256, (look / 10) as i64 * 256);
                if look == 1 && i == 1 { p.save("/tmp/dyed-head.png").unwrap(); }
            };
            glb(&pak::read(&format!("person/{}.0.glb", WHO[look as usize].id)), &mut [Vec3::ZERO; N], None, Some(&mut change));
        }
        for (i, s) in sheets.iter().enumerate() { s.save(format!("/tmp/dyed-{i}.png")).unwrap(); }
    }
}
