//! The gate, the hoop, their grounds and the balls, all from code, the same shapes as public/city/balls/shapes.js. Colours are linear. Side is x, ahead is z.

use super::rules::{BALL, BOARD, BOARD_HALF, BOARD_HIGH, BOARD_LOW, DEEP, FROM, HALF, HBALL, HIGH, MARK, POST, RIM, RIM_A, RIM_Y, TUBE};
use super::spots::Kind;
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

type C = [f32; 3];
const WHITE: C = [0.75, 0.76, 0.75];
const STEEL: C = [0.16, 0.18, 0.21];
const RED: C = [0.6, 0.05, 0.03];
const EARTH: C = [0.09, 0.125, 0.075];
const CLAY: C = [0.2, 0.07, 0.045];
const BLUE: C = [0.03, 0.09, 0.22];
const WOOD: C = [0.5, 0.5, 0.48];
const ORANGE: C = [0.85, 0.16, 0.02];
const SPOT: C = [0.85, 0.5, 0.05];

fn v(x: f64, y: f64, z: f64) -> Vec3 { Vec3::new(x as f32, y as f32, z as f32) }

#[derive(Default)]
struct Clay { p: Vec<[f32; 3]>, n: Vec<[f32; 3]>, c: Vec<[f32; 4]>, i: Vec<u32> }
impl Clay {
    fn corner(&mut self, p: Vec3, n: Vec3, c: C) -> u32 { self.p.push(p.to_array()); self.n.push(n.to_array()); self.c.push([c[0], c[1], c[2], 1.0]); self.p.len() as u32 - 1 }
    /// Four corners around, seen from the side where they go against the clock
    fn quad(&mut self, q: [Vec3; 4], c: C) { let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or(Vec3::Y); let k = q.map(|p| self.corner(p, n, c)); self.i.extend([k[0], k[1], k[2], k[0], k[2], k[3]]); }
    /// A box: its middle and half of its size
    fn slab(&mut self, m: Vec3, h: Vec3, c: C) {
        for (a, b, n) in [(Vec3::X, Vec3::Y, Vec3::Z), (Vec3::Y, Vec3::Z, Vec3::X), (Vec3::Z, Vec3::X, Vec3::Y)] { for s in [1.0, -1.0] { let at = |u: f32, w: f32| m + (a * u * s + b * w + n * s) * h; self.quad([at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)], c); } }
    }
    /// A round bar along some points
    fn tube(&mut self, line: &[Vec3], r: f32, c: C, sides: u32) {
        for w in line.windows(2) {
            let (q, first) = (Quat::from_rotation_arc(Vec3::Y, (w[1] - w[0]).normalize()), self.p.len() as u32);
            for k in 0..=sides { let (s, o) = (k as f32 / sides as f32 * TAU).sin_cos(); let n = q * Vec3::new(o, 0.0, s); for p in w { self.corner(*p + n * r, n, c); } }
            for k in 0..sides { let o = first + k * 2; self.i.extend([o, o + 1, o + 2, o + 1, o + 3, o + 2]); }
        }
    }
    /// Flat on the ground: from [side, ahead] to [side, ahead]
    fn flat(&mut self, [a, b]: [f32; 2], [c, d]: [f32; 2], y: f32, col: C) { self.quad([Vec3::new(a, y, d), Vec3::new(c, y, d), Vec3::new(c, y, b), Vec3::new(a, y, b)], col); }
    fn arc(&mut self, [x, a]: [f32; 2], r: f32, [from, to]: [f32; 2], wide: f32, y: f32, col: C) {
        let n = (((to - from).abs() * r * 2.2).ceil() as usize).max(8);
        let at = |u: f32, q: f32| Vec3::new(x + u.sin() * q, y, a + u.cos() * q);
        for i in 0..n { let (u, w) = (from + (to - from) * i as f32 / n as f32, from + (to - from) * (i + 1) as f32 / n as f32); self.quad([at(u, r + wide), at(w, r + wide), at(w, r), at(u, r)], col); }
    }
    fn mesh(self) -> Mesh {
        let uv = vec![[0.0f32; 2]; self.p.len()];
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.p).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.n)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.c).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv).with_inserted_indices(Indices::U32(self.i))
    }
}

pub fn court(kind: Kind) -> Mesh {
    let mut o = Clay::default();
    let [w, from, to] = kind.court().map(|k| k as f32);
    let (y, l) = (0.045, 0.06);
    o.flat([-w, from], [w, to], 0.03, if kind == Kind::Gate { EARTH } else { CLAY });
    for s in [-1.0, 1.0] { o.flat([s * (w - 0.12) - l / 2.0, from + 0.1], [s * (w - 0.12) + l / 2.0, to - 0.1], y, WHITE); }
    o.flat([-w + 0.12, to - 0.16], [w - 0.12, to - 0.1], y, WHITE);
    o.flat([-w + 0.12, from + 0.1], [w - 0.12, from + 0.16], y, WHITE);
    if kind == Kind::Gate {
        o.flat([-w + 0.12, -l / 2.0], [w - 0.12, l / 2.0], y, WHITE);
        o.arc([0.0, MARK as f32], 0.0, [0.0, TAU], 0.11, y, WHITE);
        o.flat([-3.4, 0.0], [-3.34, 5.5], y, WHITE);
        o.flat([3.34, 0.0], [3.4, 5.5], y, WHITE);
        o.flat([-3.4, 5.44], [3.4, 5.5], y, WHITE);
        o.arc([0.0, 5.5], 1.4, [-FRAC_PI_2, FRAC_PI_2], l, y, WHITE);
    } else {
        o.arc([0.0, RIM_A as f32], 4.4, [-FRAC_PI_2, FRAC_PI_2], 0.08, y, WHITE);
        o.flat([-1.2, from + 0.16], [1.2, 3.4], 0.038, BLUE);
        o.arc([0.0, 3.4], 1.2, [-FRAC_PI_2, FRAC_PI_2], l, y, WHITE);
        for (i, f) in FROM.iter().enumerate() { // as many dots as points
            let at = f.at.map(|k| k as f32);
            o.arc(at, 0.34, [0.0, TAU], 0.07, 0.052, SPOT);
            for k in 0..=i { o.arc([at[0] + (k as f32 - i as f32 / 2.0) * 0.17, at[1]], 0.0, [0.0, TAU], 0.055, 0.052, SPOT); }
        }
    }
    o.mesh()
}

pub fn frame(kind: Kind) -> Mesh {
    let mut o = Clay::default();
    if kind == Kind::Gate {
        let (x, y, p) = (HALF + POST, HIGH + POST, POST as f32);
        for s in [-x, x] { o.tube(&[v(s, 0.0, 0.0), v(s, y, 0.0)], p, WHITE, 12); o.tube(&[v(s, y, 0.0), v(s, 1.85, -DEEP), v(s, 0.03, -DEEP)], 0.025, STEEL, 6); }
        o.tube(&[v(-x - POST, y, 0.0), v(x + POST, y, 0.0)], p, WHITE, 12);
        for h in [1.85, 0.03] { o.tube(&[v(-x, h, -DEEP), v(x, h, -DEEP)], 0.025, STEEL, 6); }
        return o.mesh();
    }
    let m = (BOARD_LOW + BOARD_HIGH) / 2.0;
    o.tube(&[v(0.0, 0.0, 0.0), v(0.0, 2.7, 0.0), v(0.0, 3.2, BOARD - 0.25), v(0.0, m, BOARD - 0.06)], 0.07, STEEL, 10);
    o.tube(&[v(0.0, 2.1, 0.0), v(0.0, BOARD_LOW + 0.1, BOARD - 0.06)], 0.035, STEEL, 6);
    o.slab(v(0.0, 0.06, 0.0), v(0.3, 0.06, 0.3), STEEL);
    o.slab(v(0.0, m, BOARD - 0.025), v(BOARD_HALF, (BOARD_HIGH - BOARD_LOW) / 2.0, 0.025), WOOD);
    let z = BOARD + 0.004;
    for (h, l, t, k) in [(BOARD_HALF, BOARD_LOW, BOARD_HIGH, 0.05), (0.3, 3.08, 3.5, 0.04)] {
        for [x0, y0, x1, y1] in [[-h, l, h, l + k], [-h, t - k, h, t], [-h, l, -h + k, t], [h - k, l, h, t]] { o.quad([v(x0, y0, z), v(x1, y0, z), v(x1, y1, z), v(x0, y1, z)], RED); }
    }
    let ring: Vec<Vec3> = (0..=28).map(|i| { let (s, c) = (i as f64 / 28.0 * std::f64::consts::TAU).sin_cos(); v(s * RIM, RIM_Y, RIM_A + c * RIM) }).collect();
    o.tube(&ring, TUBE as f32, ORANGE, 6);
    o.slab(v(0.0, RIM_Y - 0.02, (BOARD + RIM_A - RIM) / 2.0), v(0.07, 0.02, (RIM_A - RIM - BOARD) / 2.0), ORANGE);
    o.mesh()
}

/// The net: a sheet of small squares that can be pushed, and where its corners are when nobody shoots
pub fn net(kind: Kind) -> (Mesh, Vec<[f32; 3]>) {
    let (mut p, mut uv, mut ix): (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) = default();
    let mut sheet = |n: u32, m: u32, k: f32, at: &dyn Fn(f64, f64) -> Vec3| {
        let f = p.len() as u32;
        for j in 0..=m { for i in 0..=n { p.push(at(i as f64 / n as f64, j as f64 / m as f64).to_array()); uv.push([i as f32 * k, j as f32 * k]); } }
        for j in 0..m { for i in 0..n { let a = f + j * (n + 1) + i; ix.extend([a, a + 1, a + n + 2, a, a + n + 2, a + n + 1]); } }
    };
    if kind == Kind::Gate {
        let back = 1.85;
        sheet(20, 8, 2.0, &|u, w| v(-HALF + 2.0 * HALF * u, back * w, -DEEP));
        sheet(20, 4, 2.0, &|u, w| v(-HALF + 2.0 * HALF * u, back + (HIGH - back) * w, -DEEP + DEEP * w));
        for s in [-HALF, HALF] { sheet(4, 8, 2.0, &|u, w| v(s, (HIGH + (back - HIGH) * u) * w, -DEEP * u)); }
    } else { sheet(16, 5, 1.0, &|u, w| { let (r, (s, c)) = (RIM * (1.0 - 0.42 * w.powf(0.7)), (u * std::f64::consts::TAU).sin_cos()); v(s * r, RIM_Y - 0.42 * w, RIM_A + c * r) }); }
    let rest = p.clone();
    let m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv).with_inserted_indices(Indices::U32(ix)).with_computed_smooth_normals();
    (m, rest)
}
/// The net gives way where the ball is: for a gate [side, height, ahead, how deep]
pub fn pushed_gate(rest: &[[f32; 3]], to: &mut [[f32; 3]], [x, y, z, k]: [f64; 4]) {
    let (back, flank) = (z < -DEEP * 0.75, x.abs() > HALF - 0.25);
    let (x, y, z) = (x as f32, y as f32, z as f32);
    for (r, t) in rest.iter().zip(to) {
        let d = (Vec3::from(*r) - Vec3::new(x, y, z)).length_squared();
        let w = (k as f32 + 0.06).min(0.55) * (-d * 1.6).exp();
        *t = [r[0] + if flank && !back { x.signum() * w } else { 0.0 }, r[1] + if !flank && !back { w } else { 0.0 }, r[2] - if back { w } else { 0.0 }];
    }
}
/// The same for the net of the hoop: `t` seconds after the ball fell through
pub fn pushed_hoop(rest: &[[f32; 3]], to: &mut [[f32; 3]], t: f32) {
    let k = (-t * 4.5).exp() * ((t * 9.0).min(1.0) * 1.57).sin();
    for (r, o) in rest.iter().zip(to) {
        let w = (RIM_Y as f32 - r[1]) / 0.42;
        let (m, sway) = (1.0 + k * w * (1.0 - w), k * (t * 15.0).sin() * 0.07 * w * w);
        *o = [r[0] * m + sway, r[1] + k * (t * 13.0).cos() * 0.09 * w, RIM_A as f32 + (r[2] - RIM_A as f32) * m];
    }
}

/// The square of a net, a rope along two edges, and smaller and smaller copies of it, so that it fades far away instead of flickering
pub fn rope() -> Image {
    let n = 32u32;
    let mut level: Vec<f32> = (0..n * n).map(|i| if i % n < 3 || i / n < 3 { 1.0 } else { 0.0 }).collect();
    let (mut data, mut w, mut levels) = (Vec::new(), n, 0);
    loop {
        for a in &level { data.extend([236u8, 238, 236, (a * 255.0) as u8]); }
        levels += 1;
        if w == 1 { break; }
        let h = w / 2;
        level = (0..h * h).map(|i| { let (x, y) = (i % h * 2, i / h * 2); (level[(y * w + x) as usize] + level[(y * w + x + 1) as usize] + level[((y + 1) * w + x) as usize] + level[((y + 1) * w + x + 1) as usize]) / 4.0 }).collect();
        w = h;
    }
    let mut i = Image::new_uninit(Extent3d { width: n, height: n, depth_or_array_layers: 1 }, TextureDimension::D2, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    i.texture_descriptor.mip_level_count = levels;
    i.data = Some(data);
    i.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: ImageAddressMode::Repeat, address_mode_v: ImageAddressMode::Repeat, mag_filter: ImageFilterMode::Linear, min_filter: ImageFilterMode::Linear, mipmap_filter: ImageFilterMode::Linear, anisotropy_clamp: 4, ..default() });
    i
}

/// A ball, painted corner by corner: black patches on white, or dark seams on orange
pub fn ball(kind: Kind) -> Mesh {
    let f = (1.0 + 5f32.sqrt()) / 2.0;
    let twelve: Vec<Vec3> = [[0.0, 1.0, f], [0.0, -1.0, f], [0.0, 1.0, -f], [0.0, -1.0, -f], [1.0, f, 0.0], [-1.0, f, 0.0], [1.0, -f, 0.0], [-1.0, -f, 0.0], [f, 0.0, 1.0], [-f, 0.0, 1.0], [f, 0.0, -1.0], [-f, 0.0, -1.0]].map(|p| Vec3::from(p).normalize()).to_vec();
    let (mut o, n, m) = (Clay::default(), 40u32, 28u32);
    let r = if kind == Kind::Gate { BALL } else { HBALL } as f32;
    for j in 0..=m { for i in 0..=n {
        let ((sa, ca), (sb, cb)) = ((j as f32 / m as f32 * PI).sin_cos(), (i as f32 / n as f32 * TAU).sin_cos());
        let d = Vec3::new(sa * cb, ca, sa * sb);
        let c = if kind == Kind::Gate { if twelve.iter().any(|t| t.dot(d) > 0.935) { [0.02, 0.02, 0.025] } else { [0.8, 0.8, 0.78] } }
            else if d.x.abs().min(d.y.abs()).min((d.y.hypot(d.z - d.z.signum() * 0.95) - 0.62).abs()) < 0.045 { [0.03, 0.02, 0.015] } else { [0.62, 0.2, 0.04] };
        o.corner(d * r, d, c);
    } }
    for j in 0..m { for i in 0..n { let a = j * (n + 1) + i; o.i.extend([a, a + 1, a + n + 1, a + 1, a + n + 2, a + n + 1]); } }
    o.mesh()
}
/// Where the shot goes: a thin circle
pub fn sight() -> Mesh { Annulus::new(0.15, 0.2).mesh().resolution(28).build() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nets_give_way_and_come_back() {
        for kind in [Kind::Gate, Kind::Hoop] {
            let (_, rest) = net(kind);
            let mut to = rest.clone();
            if kind == Kind::Gate { pushed_gate(&rest, &mut to, [0.5, 1.0, -1.2, 0.3]); } else { pushed_hoop(&rest, &mut to, 0.1); }
            let most = rest.iter().zip(&to).map(|(a, b)| Vec3::from(*a).distance(Vec3::from(*b))).fold(0.0f32, f32::max);
            assert!((0.03..0.6).contains(&most), "{kind:?} {most}");
            if kind == Kind::Hoop { pushed_hoop(&rest, &mut to, 3.0); assert!(rest.iter().zip(&to).all(|(a, b)| Vec3::from(*a).distance(Vec3::from(*b)) < 0.001)); }
        }
    }
}
