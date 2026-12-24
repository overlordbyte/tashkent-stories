//! Pictures of flashes, smoke, blood and bullet marks, painted at the start: nothing to download. One sheet of 8 x 4 squares.

use crate::people::Dice;
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::TAU;

const S: usize = 128;
const ACROSS: usize = 8;
const DOWN: usize = 4;
pub const SPLASH: usize = 0; // six thrown along +Y
pub const DROP: usize = 6; // three
pub const POOL: usize = 9; // four
pub const BURN: usize = 13; // three
pub const SOFT: usize = 16;
pub const DOT: usize = 17;
pub const STAR: usize = 18;
pub const JET: usize = 19;
pub const HOLE: usize = 20;
pub const DENT: usize = 21;
pub const CRACK: usize = 22;
pub const PUFF: usize = 23;
pub const PLAIN: usize = 24;

/// Left, top, right, bottom of a square in the sheet, a little inside of it
pub fn cell(n: usize) -> [f32; 4] {
    let (x, y) = ((n % ACROSS) as f32, (n / ACROSS) as f32);
    let e = 1.5 / S as f32;
    [(x + e) / ACROSS as f32, (y + e) / DOWN as f32, (x + 1.0 - e) / ACROSS as f32, (y + 1.0 - e) / DOWN as f32]
}

/// One square, colours from 0 to 1 as on a screen
struct Sheet { o: Vec<[f32; 4]>, dice: Dice }
const M: f32 = S as f32 / 2.0;
impl Sheet {
    fn new(seed: u32) -> Sheet { Sheet { o: vec![[0.0; 4]; S * S], dice: Dice::new(seed) } }
    fn r(&mut self, a: f32, b: f32) -> f32 { self.dice.between(a, b) }
    /// Lays a colour over what is there
    fn over(&mut self, i: usize, c: [f32; 3], a: f32) {
        if a <= 0.0 { return; }
        let q = &mut self.o[i];
        let k = a + q[3] * (1.0 - a);
        for (x, y) in q.iter_mut().zip(c) { *x = (y * a + *x * q_alpha(k, a)) / k.max(1e-6); }
        q[3] = k;
        fn q_alpha(k: f32, a: f32) -> f32 { k - a }
    }
    fn fill(&mut self, f: impl Fn(f32, f32) -> ([f32; 3], f32)) { for i in 0..S * S { let (c, a) = f((i % S) as f32 + 0.5, (i / S) as f32 + 0.5); self.over(i, c, a.clamp(0.0, 1.0)); } }
    fn glow(&mut self, x: f32, y: f32, r: f32, stops: &[(f32, [f32; 4])]) { self.fill(|px, py| { let c = stop(stops, (px - x).hypot(py - y) / r); ([c[0], c[1], c[2]], c[3]) }); }
    /// A spot with an uneven edge
    fn blob(&mut self, x: f32, y: f32, r: f32, rough: f32, a: f32) {
        let k: Vec<f32> = (0..18).map(|_| self.r(1.0 - rough, 1.0 + rough) * r).collect();
        self.fill(|px, py| {
            let (dx, dy) = (px - x, py - y);
            let t = (dy.atan2(dx).rem_euclid(TAU)) / TAU * 18.0;
            let (i, f) = (t as usize % 18, t.fract());
            let f = f * f * (3.0 - 2.0 * f);
            let edge = k[i] * (1.0 - f) + k[(i + 1) % 18] * f;
            ([1.0; 3], a * (edge - dx.hypot(dy) + 0.5).clamp(0.0, 1.0))
        });
    }
    fn line(&mut self, a: Vec2, b: Vec2, w: f32, c: [f32; 3], alpha: f32) {
        let u = b - a;
        self.fill(|x, y| { let p = Vec2::new(x, y); let t = ((p - a).dot(u) / u.length_squared().max(1e-6)).clamp(0.0, 1.0); (c, alpha * (w / 2.0 - p.distance(a + u * t) + 0.5).clamp(0.0, 1.0)) });
    }
    fn oval(&mut self, at: Vec2, r: Vec2, turn: f32, a: f32) {
        let (s, k) = turn.sin_cos();
        self.fill(|x, y| { let p = Vec2::new(x, y) - at; let q = Vec2::new(p.x * k + p.y * s, p.y * k - p.x * s) / r; ([1.0; 3], a * ((1.0 - q.length()) * r.min_element() + 0.5).clamp(0.0, 1.0)) });
    }
}
fn stop(stops: &[(f32, [f32; 4])], t: f32) -> [f32; 4] {
    let i = stops.iter().position(|s| t <= s.0).unwrap_or(stops.len());
    if i == 0 { return stops[0].1; }
    if i == stops.len() { return stops[i - 1].1; }
    let (a, b) = (stops[i - 1], stops[i]);
    let f = (t - a.0) / (b.0 - a.0).max(1e-6);
    std::array::from_fn(|k| a.1[k] + (b.1[k] - a.1[k]) * f)
}

fn square(n: usize) -> Vec<[f32; 4]> {
    let mut s = Sheet::new(n as u32 * 31 + 5);
    let f = S as f32;
    match n {
        0..6 => {
            let from = Vec2::new(M, M + f * 0.17);
            let (r, _) = (s.r(0.08, 0.13), ());
            s.blob(from.x, from.y, f * r, 0.35, 0.95);
            for i in 0..26 {
                let a = s.r(-0.75, 0.75) * s.r(0.3, 1.0);
                let d = f * s.r(0.08, 0.58);
                let r = f * s.r(0.008, 0.03) * (1.25 - d / f);
                let p = from + Vec2::new(a.sin(), -a.cos()) * d;
                let long = s.r(1.3, 3.4);
                s.oval(p, Vec2::new(r, r * long), a, 0.95);
                if i < 6 { s.line(from, p, r * 1.2, [1.0; 3], 0.95); }
            }
        }
        6..9 => {
            let r = f * s.r(0.2, 0.28);
            s.blob(M, M, r, 0.12, 0.95);
            for _ in 0..7 { let (a, d, r) = (s.r(0.0, TAU), f * s.r(0.3, 0.42), f * s.r(0.012, 0.035)); s.blob(M + a.cos() * d, M + a.sin() * d, r, 0.2, 0.95); }
        }
        9..13 => for _ in 0..16 { let (a, d, r) = (s.r(0.0, TAU), f * s.r(0.0, 0.2), f * s.r(0.1, 0.2)); s.blob(M + a.cos() * d, M + a.sin() * d, r, 0.16, 0.95); },
        13..16 => {
            s.glow(M, M, f * 0.48, &[(0.0, [1.0, 1.0, 1.0, 0.95]), (0.35, [1.0, 1.0, 1.0, 0.7]), (1.0, [1.0, 1.0, 1.0, 0.0])]);
            for _ in 0..40 { let (a, d, alpha, w) = (s.r(0.0, TAU), f * s.r(0.25, 0.48), s.r(0.15, 0.6), s.r(1.0, 4.0)); s.line(Vec2::splat(M), Vec2::new(M + a.cos() * d, M + a.sin() * d), w, [1.0; 3], alpha); }
        }
        SOFT => for _ in 0..26 { let (a, d, r) = (s.r(0.0, TAU), f * s.r(0.0, 0.2), f * s.r(0.12, 0.29)); s.glow(M + a.cos() * d, M + a.sin() * d, r, &[(0.0, [1.0, 1.0, 1.0, 0.2]), (1.0, [1.0, 1.0, 1.0, 0.0])]); },
        DOT => s.glow(M, M, M * 0.96, &[(0.35, [1.0; 4]), (1.0, [1.0, 1.0, 1.0, 0.0])]),
        STAR => {
            for i in 0..9 {
                let a = i as f32 * 0.698 + s.r(-0.2, 0.2);
                let l = s.r(0.55, 1.0) * f * 0.49;
                let (si, co) = a.sin_cos();
                s.fill(|x, y| {
                    let (dx, dy) = (x - M, y - M);
                    let (u, v) = (dx * co + dy * si, dy * co - dx * si);
                    if u < 0.0 || u > l { return ([0.0; 3], 0.0); }
                    let c = stop(&[(0.0, [1.0, 0.957, 0.804, 0.95]), (0.4, [1.0, 0.7, 0.275, 0.6]), (1.0, [1.0, 0.353, 0.04, 0.0])], u / l);
                    ([c[0], c[1], c[2]], c[3] * (f * 0.05 * (1.0 - (u / l).powi(2)) - v.abs() + 0.5).clamp(0.0, 1.0))
                });
            }
            s.glow(M, M, f * 0.22, &[(0.0, [1.0, 0.985, 0.91, 1.0]), (1.0, [1.0, 0.745, 0.353, 0.0])]);
        }
        JET => s.fill(|x, y| {
            let c = stop(&[(0.0, [1.0, 0.973, 0.863, 1.0]), (0.3, [1.0, 0.745, 0.333, 0.8]), (1.0, [1.0, 0.353, 0.04, 0.0])], (x - f * 0.2).hypot(y - M) / (f * 0.72));
            let u = x / f;
            ([c[0], c[1], c[2]], c[3] * ((0.62 * u.sqrt() * (1.0 - u) * f * 0.42) - (y - M).abs() + 0.5).clamp(0.0, 1.0))
        }),
        HOLE => {
            s.glow(M, M, M, &[(0.0, [0.118, 0.11, 0.1, 0.75]), (0.45, [0.47, 0.45, 0.424, 0.55]), (1.0, [0.588, 0.569, 0.54, 0.0])]);
            let before = s.o.clone();
            s.o = vec![[0.0; 4]; S * S];
            s.blob(M, M, 15.5, 0.2, 0.96);
            let hole: Vec<f32> = s.o.iter().map(|p| p[3]).collect();
            s.o = before;
            for (i, a) in hole.into_iter().enumerate() { s.over(i, [0.047, 0.043, 0.04], a); }
        }
        DENT => {
            s.glow(M, M, M * 0.8, &[(0.12, [0.8, 0.816, 0.83, 1.0]), (0.55, [0.47, 0.486, 0.5, 0.75]), (1.0, [0.235, 0.235, 0.235, 0.0])]);
            s.glow(M, M, 17.0, &[(0.93, [0.02, 0.02, 0.02, 1.0]), (1.0, [0.02, 0.02, 0.02, 0.0])]);
        }
        CRACK => {
            for i in 0..15 {
                let mut a = i as f32 / 15.0 * TAU + s.r(-0.15, 0.15);
                let (mut p, w, l) = (Vec2::splat(M), s.r(0.6, 1.5), s.r(0.5, 1.0) * M * 0.95);
                for _ in 0..(l / 9.0).ceil() as usize { a += s.r(-0.18, 0.18); let q = p + Vec2::new(a.cos(), a.sin()) * 9.0; if q.distance(Vec2::splat(M)) > M - 2.0 { break; } s.line(p, q, w, [0.92, 0.96, 0.98], 0.85); p = q; }
            }
            for r in [12.0, 21.0, 33.0] {
                let ring: Vec<Vec2> = (0..15).map(|i| { let a = i as f32 / 15.0 * TAU; Vec2::splat(M) + Vec2::new(a.cos(), a.sin()) * r * s.r(0.8, 1.15) }).collect();
                for i in 0..15 { s.line(ring[i], ring[(i + 1) % 15], 0.8, [0.92, 0.96, 0.98], 0.85); }
            }
            s.glow(M, M, 4.8, &[(0.85, [0.04, 0.047, 0.05, 1.0]), (1.0, [0.04, 0.047, 0.05, 0.0])]);
        }
        PUFF => for _ in 0..40 { let (a, d, r) = (s.r(0.0, TAU), s.r(0.0, 30.0), s.r(14.0, 32.0)); s.glow(M + a.cos() * d, M + a.sin() * d, r, &[(0.0, [1.0, 1.0, 1.0, 0.17]), (1.0, [1.0, 1.0, 1.0, 0.0])]); },
        _ => s.o = vec![[1.0; 4]; S * S],
    }
    s.o
}

pub fn sheet() -> Image {
    let (w, h) = (S * ACROSS, S * DOWN);
    let mut data = vec![0u8; w * h * 4];
    let all: Vec<_> = std::thread::scope(|t| (0..=PLAIN).map(|n| t.spawn(move || square(n))).collect::<Vec<_>>().into_iter().map(|j| j.join().unwrap()).collect());
    for (n, s) in all.into_iter().enumerate() {
        // the colour of what is see-through goes on under its edge, or edges would turn dark
        let white = !(HOLE..=CRACK).contains(&n);
        for (i, p) in s.into_iter().enumerate() {
            let at = ((n / ACROSS * S + i / S) * w + n % ACROSS * S + i % S) * 4;
            let p = if p[3] < 0.004 && white { [1.0, 1.0, 1.0, 0.0] } else { p };
            for k in 0..4 { data[at + k] = (p[k] * 255.0).round().clamp(0.0, 255.0) as u8; }
        }
    }
    let mut out = Vec::new();
    let mips = crate::look::with_mips(&data, w as u32, h as u32, true, &mut out).min(5); // smaller ones would mix the squares
    let keep: usize = (0..mips).map(|i| (w >> i) * (h >> i) * 4).sum();
    out.truncate(keep);
    let mut im = Image::new_uninit(Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 }, TextureDimension::D2, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    im.data = Some(out);
    im.texture_descriptor.mip_level_count = mips;
    im.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { mipmap_filter: ImageFilterMode::Linear, anisotropy_clamp: 4, ..ImageSamplerDescriptor::linear() });
    im
}
#[cfg(test)]
mod tests {
    /// Written as a picture, to look at: ARMS_SHEET=/tmp/sheet.raw
    #[test]
    fn paints() {
        let im = super::sheet();
        if let Ok(p) = std::env::var("ARMS_SHEET") { std::fs::write(p, &im.data.unwrap()[..1024 * 512 * 4]).unwrap(); }
    }
}
