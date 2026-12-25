//! The helicopter and the boat, made of a few bent sheets, tubes and boxes; colours are in the corners of the triangles, so that each needs few materials.
//! x to the left, y up, z ahead; the helicopter's origin is on the ground between its skids, the boat's on the water in the middle.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

type C = [f32; 3];
const WHITE: C = [0.78, 0.8, 0.8];
const BLUE: C = [0.012, 0.13, 0.33];
const AMBER: C = [0.85, 0.42, 0.03];
const DARK: C = [0.018, 0.019, 0.021];
const GREY: C = [0.2, 0.21, 0.22];
const STEEL: C = [0.45, 0.46, 0.47];
const LEATHER: C = [0.16, 0.075, 0.035];
const WOOD: C = [0.23, 0.13, 0.065];

/// Rotor blades reach so far, and turn at this height; the small one behind
pub const ROTOR: (f32, Vec3) = (4.4, Vec3::new(0.0, 2.86, 0.0));
pub const TAIL: (f32, Vec3) = (0.72, Vec3::new(0.24, 2.0, -4.62));
/// Floor under the feet of the pilot, who sits on the right
pub const SEAT: Vec3 = Vec3::new(-0.4, 0.74, 0.62);
pub const STICK: Vec3 = Vec3::new(-0.4, 1.32, 1.08);
pub const LEVER: Vec3 = Vec3::new(-0.06, 1.2, 0.78);
pub const HELM: Vec3 = Vec3::new(-0.36, 0.22, -0.35);
pub const WHEEL: Vec3 = Vec3::new(-0.36, 0.98, 0.18);
/// Where the outboard engine meets the water
pub const SCREW: Vec3 = Vec3::new(0.0, 0.0, -2.75);

#[derive(Default)]
pub struct Clay { p: Vec<[f32; 3]>, n: Vec<[f32; 3]>, c: Vec<[f32; 4]>, i: Vec<u32> }
impl Clay {
    fn corner(&mut self, p: Vec3, n: Vec3, c: C, a: f32) -> u32 { self.p.push(p.to_array()); self.n.push(n.normalize_or(Vec3::Y).to_array()); self.c.push([c[0], c[1], c[2], a]); self.p.len() as u32 - 1 }
    fn quad(&mut self, q: [Vec3; 4], c: C) { let n = (q[2] - q[0]).cross(q[3] - q[1]); let k = q.map(|p| self.corner(p, n, c, 1.0)); self.i.extend([k[0], k[1], k[2], k[0], k[2], k[3]]); }
    /// A box with its middle at `m`, turned, `h` half its size
    fn slab(&mut self, m: Vec3, turn: Quat, h: Vec3, c: C) {
        for (a, b, n) in [(Vec3::X, Vec3::Y, Vec3::Z), (Vec3::Y, Vec3::Z, Vec3::X), (Vec3::Z, Vec3::X, Vec3::Y)] { for s in [1.0, -1.0] {
            let at = |u: f32, v: f32| m + turn * ((a * u * s + b * v + n * s) * h);
            self.quad([at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)], c);
        } }
    }
    fn tube(&mut self, path: &[Vec3], r: f32, c: C, sides: usize) {
        let first = self.p.len() as u32;
        for (k, p) in path.iter().enumerate() {
            let d = (path[(k + 1).min(path.len() - 1)] - path[k.saturating_sub(1)]).normalize();
            let a = d.cross(if d.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }).normalize();
            let b = d.cross(a);
            for s in 0..=sides { let (sn, cs) = (s as f32 / sides as f32 * TAU).sin_cos(); self.corner(*p + (a * cs + b * sn) * r, a * cs + b * sn, c, 1.0); }
        }
        let w = sides as u32 + 1;
        for k in 0..path.len() as u32 - 1 { for s in 0..sides as u32 { let o = first + k * w + s; self.i.extend([o, o + 1, o + w, o + 1, o + w + 1, o + w]); } }
        for (k, s) in [(0, -1.0), (path.len() - 1, 1.0)] {
            let d = (path[(k + 1).min(path.len() - 1)] - path[k.saturating_sub(1)]).normalize() * s;
            let m = self.corner(path[k], d, c, 1.0);
            for j in 0..sides as u32 { let o = first + k as u32 * w + j; if s > 0.0 { self.i.extend([m, o, o + 1]); } else { self.i.extend([m, o + 1, o]); } }
        }
    }
    /// A flat ring, `alpha` inside and outside; `streaks` make it brighter in places
    fn ring(&mut self, m: Vec3, axis: Vec3, r: [f32; 2], alpha: [f32; 2], c: C, streaks: usize) {
        let a = axis.any_orthonormal_vector();
        let b = axis.cross(a);
        const N: u32 = 72;
        let first = self.p.len() as u32;
        for k in 0..=N {
            let t = k as f32 / N as f32 * TAU;
            let s = if streaks > 0 { 0.55 + 0.9 * (0.5 + 0.5 * (t * streaks as f32).cos()).powi(3) } else { 1.0 };
            for j in 0..2 { self.corner(m + (a * t.cos() + b * t.sin()) * r[j], axis, c, alpha[j] * s); }
        }
        for k in 0..N { let o = first + k * 2; self.i.extend([o, o + 1, o + 2, o + 1, o + 3, o + 2]); }
    }
    pub fn triangles(&self) -> usize { self.i.len() / 3 }
    pub fn mesh(self) -> Mesh {
        let uv = vec![[0.0f32; 2]; self.p.len()];
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.p).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.n)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.c).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv).with_inserted_indices(Indices::U32(self.i))
    }
}

/// All that belongs to one craft. `paint` shines, `dull` does not, `lamps` shine by themselves, `spin` and `tail` turn around their own middle, `disc` and `blur` are what is seen of them when they are fast
#[derive(Default)]
pub struct Parts { pub paint: Clay, pub dull: Clay, pub glass: Clay, pub lamps: Clay, pub blink: Clay, pub spin: Clay, pub tail: Clay, pub disc: Clay, pub blur: Clay }
#[cfg(test)]
impl Parts { pub fn triangles(&self) -> usize { [&self.paint, &self.dull, &self.glass, &self.lamps, &self.blink, &self.spin, &self.tail, &self.disc, &self.blur].iter().map(|c| c.triangles()).sum() } }

/// Sections of the hull from the tail to the nose: z, height of the middle, half width, half height above and below it
const SKIN: [[f32; 5]; 12] = [[-4.75, 1.98, 0.09, 0.1, 0.1], [-3.6, 1.88, 0.13, 0.14, 0.14], [-2.4, 1.76, 0.2, 0.21, 0.22], [-1.75, 1.66, 0.36, 0.36, 0.42], [-1.15, 1.54, 0.64, 0.6, 0.72], [-0.5, 1.46, 0.82, 0.8, 0.86], [0.2, 1.42, 0.87, 0.88, 0.88], [0.85, 1.36, 0.86, 0.88, 0.84], [1.4, 1.26, 0.78, 0.76, 0.74], [1.85, 1.14, 0.62, 0.55, 0.58], [2.2, 1.03, 0.38, 0.32, 0.38], [2.42, 0.98, 0.04, 0.04, 0.05]];
fn skin(z: f32) -> [f32; 4] {
    let i = SKIN.iter().rposition(|s| s[0] <= z).unwrap_or(0).min(SKIN.len() - 2);
    let u = ((z - SKIN[i][0]) / (SKIN[i + 1][0] - SKIN[i][0])).clamp(0.0, 1.0);
    let at = |k: isize| SKIN[(i as isize + k).clamp(0, SKIN.len() as isize - 1) as usize];
    let (a, b, c, d) = (at(-1), at(0), at(1), at(2));
    std::array::from_fn(|k| {
        let k = k + 1;
        let slope = |p: [f32; 5], q: [f32; 5]| if q[0] > p[0] { (q[k] - p[k]) / (q[0] - p[0]) } else { 0.0 };
        let (h, m, n) = (c[0] - b[0], slope(a, c), slope(b, d));
        let (u2, u3) = (u * u, u * u * u);
        (2.0 * u3 - 3.0 * u2 + 1.0) * b[k] + (u3 - 2.0 * u2 + u) * h * m + (3.0 * u2 - 2.0 * u3) * c[k] + (u3 - u2) * h * n
    })
}
/// `t`: 0 on the top, half a turn at the bottom, over the left side
fn on_skin(z: f32, t: f32) -> Vec3 {
    let [y, w, up, down] = skin(z);
    let (s, c) = t.sin_cos();
    let soft = |v: f32| v.signum() * v.abs().powf(0.82); // a little squarer than an egg
    Vec3::new(soft(s) * w, y + soft(c) * if c > 0.0 { up } else { down }, z)
}

pub fn heli() -> Parts {
    let mut o = Parts::default();
    // ---- the hull; its windows are left out of the paint and put into the glass
    const ROUND: usize = 40;
    let mut zs: Vec<f32> = (0..=12).map(|k| -4.75 + k as f32 * 0.25).collect();
    zs.extend([-1.6, -1.45, -1.3, -1.15, -1.0, -0.85, -0.7, -0.55, -0.4, -0.25, -0.1, 0.05, 0.12, 0.25, 0.4, 0.55, 0.7, 0.85, 1.0, 1.08, 1.16, 1.3, 1.45, 1.6, 1.75, 1.9, 2.0, 2.1, 2.2, 2.3, 2.37, 2.42]);
    for (k, z) in zs.windows(2).enumerate() {
        for r in 0..ROUND {
            let t = [r, r + 1].map(|r| r as f32 / ROUND as f32 * TAU);
            let (mid, m) = ((z[0] + z[1]) / 2.0, (t[0] + t[1]) / 2.0);
            let off = m.min(TAU - m).to_degrees(); // from the top
            let side = (30.0..100.0).contains(&off);
            let glass = side && (-0.7..0.05).contains(&mid) || side && (0.12..1.08).contains(&mid) || (9.0..if mid > 1.75 { 84.0 } else { 108.0 }).contains(&off) && (1.16..2.1).contains(&mid) || off < 27.0 && off > 9.0 && (0.4..1.0).contains(&mid);
            let y = on_skin(mid, m).y;
            let c = if (y - 1.17 - (mid - 1.0) * -0.03).abs() < 0.05 && mid > -1.6 { AMBER } else if y < 1.2 && mid > -1.7 || mid < -3.9 || (-2.75..-2.5).contains(&mid) { BLUE } else { WHITE };
            let to = if glass { &mut o.glass } else { &mut o.paint };
            let corners = [(z[0], t[0]), (z[1], t[0]), (z[1], t[1]), (z[0], t[1])].map(|(z, t)| {
                let p = on_skin(z, t);
                let (a, b) = (on_skin((z + 0.02).min(2.42), t) - on_skin((z - 0.02).max(-4.75), t), on_skin(z, t + 0.03) - on_skin(z, t - 0.03));
                let n = a.cross(b);
                let away = p - Vec3::new(0.0, skin(z)[0], z);
                to.corner(p, if n.dot(away) < 0.0 { -n } else { n }, if glass { [0.03, 0.045, 0.05] } else { c }, if glass { 0.3 } else { 1.0 })
            });
            to.i.extend([corners[0], corners[1], corners[2], corners[0], corners[2], corners[3]]);
            if !glass && mid > -0.9 { // the lining, as the pilot sees it
                let q = [(z[0], t[0]), (z[1], t[0]), (z[1], t[1]), (z[0], t[1])].map(|(z, t)| { let m = Vec3::new(0.0, skin(z)[0], z); m + (on_skin(z, t) - m) * 0.975 });
                let n = (q[2] - q[0]).cross(q[3] - q[1]);
                o.dull.quad(if n.dot(q[0] - Vec3::new(0.0, skin(mid)[0], mid)) > 0.0 { [q[3], q[2], q[1], q[0]] } else { q }, [0.1, 0.104, 0.112]);
            }
        }
        let _ = k;
    }
    // ---- engine housing, mast, exhaust
    let q = Quat::IDENTITY;
    let hump = [(-2.0f32, 0.05f32, 2.0f32), (-1.7, 0.27, 2.2), (-1.0, 0.36, 2.44), (-0.2, 0.36, 2.52), (0.25, 0.28, 2.46), (0.5, 0.05, 2.26)];
    for w in hump.windows(2) { for (x0, x1, a, b) in [(-1.0f32, 1.0f32, 0.0f32, 0.0f32), (1.0, 1.15, 0.0, 1.0), (-1.15, -1.0, 1.0, 0.0)] {
        let p = |s: (f32, f32, f32), x: f32, low: f32| Vec3::new(x * s.1, s.2 - low * 0.55, s.0);
        o.paint.quad([p(w[0], x0, a), p(w[1], x0, a), p(w[1], x1, b), p(w[0], x1, b)], if a + b > 0.0 { BLUE } else { WHITE });
    } }
    for s in [1.0, -1.0] {
        o.dull.slab(Vec3::new(s * 0.4, 2.2, 0.12), Quat::from_rotation_y(s * 0.1), Vec3::new(0.02, 0.09, 0.2), DARK); // air for the engine
        o.dull.tube(&[Vec3::new(s * 0.2, 2.2, -1.5), Vec3::new(s * 0.24, 2.34, -1.95)], 0.085, GREY, 10);
    }
    o.dull.tube(&[Vec3::new(0.0, 2.35, 0.0), ROTOR.1 - Vec3::Y * 0.08], 0.075, STEEL, 12);
    // ---- fins
    for (m, t, h, c) in [(Vec3::new(0.0, 2.42, -4.72), -0.45, Vec3::new(0.03, 0.56, 0.2), BLUE), (Vec3::new(0.0, 1.6, -4.66), 0.4, Vec3::new(0.025, 0.36, 0.14), WHITE)] { o.paint.slab(m, Quat::from_rotation_x(t), h, c); }
    o.paint.slab(Vec3::new(0.0, 1.88, -3.55), q, Vec3::new(0.95, 0.022, 0.19), WHITE);
    for s in [1.0, -1.0] { o.paint.slab(Vec3::new(s * 0.95, 1.95, -3.6), q, Vec3::new(0.02, 0.26, 0.21), AMBER); }
    o.dull.tube(&[Vec3::new(0.0, 2.0, -4.62), Vec3::new(TAIL.1.x + 0.04, 2.0, -4.62)], 0.05, STEEL, 8);
    o.dull.tube(&[Vec3::new(0.0, 1.32, -4.55), Vec3::new(0.0, 1.18, -4.8), Vec3::new(0.0, 1.2, -5.0)], 0.018, STEEL, 6);
    // ---- skids
    for s in [1.0f32, -1.0] {
        o.dull.tube(&[Vec3::new(s * 0.98, 0.05, -1.35), Vec3::new(s * 0.98, 0.045, 1.35), Vec3::new(s * 0.98, 0.09, 1.62), Vec3::new(s * 0.98, 0.24, 1.86)], 0.045, GREY, 10);
        for z in [-0.75, 0.95] { o.dull.tube(&[Vec3::new(s * 0.98, 0.06, z), Vec3::new(s * 0.86, 0.36, z), Vec3::new(s * 0.62, 0.56, z), Vec3::new(0.0, 0.62, z)], 0.036, GREY, 8); }
        o.dull.slab(Vec3::new(s * 0.94, 0.4, 0.4), q, Vec3::new(0.09, 0.012, 0.35), DARK); // step
    }
    // ---- inside: floor, seats, panel, sticks
    o.dull.slab(Vec3::new(0.0, 0.7, 0.35), q, Vec3::new(0.62, 0.03, 1.15), GREY);
    for (x, z) in [(-0.4, 0.42), (0.4, 0.42), (-0.4, -0.52), (0.4, -0.52)] {
        o.dull.slab(Vec3::new(x, 0.96, z), q, Vec3::new(0.23, 0.17, 0.23), DARK);
        o.dull.slab(Vec3::new(x, 1.15, z), q, Vec3::new(0.24, 0.045, 0.25), LEATHER);
        o.dull.slab(Vec3::new(x, 1.5, z - 0.29), Quat::from_rotation_x(-0.13), Vec3::new(0.22, 0.36, 0.045), LEATHER);
    }
    o.dull.slab(Vec3::new(0.0, 1.14, 1.55), Quat::from_rotation_x(0.35), Vec3::new(0.46, 0.17, 0.09), DARK);
    o.dull.slab(Vec3::new(0.0, 0.9, 1.45), q, Vec3::new(0.11, 0.2, 0.14), DARK);
    for k in 0..6 { o.lamps.slab(Vec3::new(-0.34 + k as f32 * 0.136, 1.17, 1.455), Quat::from_rotation_x(0.35), Vec3::new(0.045, 0.045, 0.006), [0.08, 0.22, 0.2]); }
    for s in [0.4, -0.4] { o.dull.tube(&[Vec3::new(s, 0.72, 1.16), Vec3::new(s, 1.1, 1.13), Vec3::new(s, 1.34, 1.08)], 0.014, STEEL, 6); }
    o.dull.tube(&[Vec3::new(-0.06, 0.95, 0.5), LEVER], 0.016, STEEL, 6);
    // ---- lamps: red on the left, green on the right, white behind, and the one that blinks
    o.lamps.slab(Vec3::new(0.98, 2.0, -3.4), q, Vec3::splat(0.035), [1.0, 0.05, 0.03]);
    o.lamps.slab(Vec3::new(-0.98, 2.0, -3.4), q, Vec3::splat(0.035), [0.04, 0.9, 0.25]);
    o.lamps.slab(Vec3::new(0.0, 0.62, 2.12), Quat::from_rotation_x(0.6), Vec3::new(0.11, 0.05, 0.05), [1.0, 0.95, 0.85]);
    o.blink.slab(Vec3::new(0.0, 3.0, -4.95), q, Vec3::splat(0.06), [1.0, 0.08, 0.05]);
    o.blink.slab(Vec3::new(0.0, 0.53, -0.1), q, Vec3::new(0.07, 0.03, 0.07), [1.0, 0.08, 0.05]);
    // ---- rotors, around their own middle
    o.spin.tube(&[Vec3::Y * -0.1, Vec3::Y * 0.1], 0.13, STEEL, 12);
    for k in 0..3 {
        let turn = Quat::from_rotation_y(k as f32 / 3.0 * TAU);
        o.spin.slab(turn * Vec3::new(0.0, 0.02, 0.4), turn, Vec3::new(0.05, 0.03, 0.34), GREY);
        for (from, to, c) in [(0.6, 2.4, DARK), (2.4, 4.1, DARK), (4.1, ROTOR.0, AMBER)] {
            let droop = |r: f32| -0.012 * r * r * 0.5;
            let (a, b, t) = (droop(from), droop(to), turn);
            let n = Vec3::new(0.135, 0.0, 0.0);
            for s in [0.014, -0.014] { let p = |x: f32, r: f32, y: f32| t * (n * x + Vec3::new(0.0, y + s + x * 0.02, r)); if s > 0.0 { o.spin.quad([p(-1.0, from, a), p(-1.0, to, b), p(1.0, to, b), p(1.0, from, a)], c); } else { o.spin.quad([p(1.0, from, a), p(1.0, to, b), p(-1.0, to, b), p(-1.0, from, a)], c); } }
        }
    }
    o.disc.ring(Vec3::ZERO, Vec3::Y, [0.35, 4.1], [0.2, 0.17], DARK, 3);
    o.disc.ring(Vec3::ZERO, Vec3::Y, [4.1, ROTOR.0], [0.17, 0.2], AMBER, 0);
    for k in 0..2 { o.tail.slab(Vec3::ZERO, Quat::from_rotation_x(k as f32 * PI / 2.0), Vec3::new(0.012, TAIL.0, 0.05), DARK); }
    o.blur.ring(Vec3::ZERO, Vec3::X, [0.06, TAIL.0], [0.22, 0.24], DARK, 2);
    o
}

/// An open motor boat for four
pub fn boat() -> Parts {
    let mut o = Parts::default();
    // half width, height of the edge, depth of the keel along the hull
    let form = |z: f32| { let u = ((z + 2.6) / 5.2).clamp(0.0, 1.0); let bow = ((u - 0.45) / 0.55).max(0.0); (0.94 * (1.0 - bow.powf(2.3)).max(0.0).sqrt() + 0.012, 0.52 + 0.24 * bow * bow, -0.3 + 0.62 * bow.powi(4)) };
    let at = |z: f32, k: usize| { // from the edge down to the keel
        let (w, top, keel) = form(z);
        let chine = keel.max(-0.3) * 0.35 + 0.02 + (top - 0.5) * 0.3;
        match k { 0 => Vec3::new(w, top, z), 1 => Vec3::new(w * 0.99, top - 0.16, z), 2 => Vec3::new(w * 0.965, top - 0.22, z), 3 => Vec3::new(w * 0.88, chine, z), _ => Vec3::new(0.0, keel, z) }
    };
    const N: usize = 26;
    let z = |k: usize| -2.6 + 5.2 * (1.0 - (1.0 - k as f32 / N as f32).powf(1.35));
    for k in 0..N { for j in 0..4 { for s in [1.0f32, -1.0] {
        let side = |v: Vec3| Vec3::new(v.x * s, v.y, v.z);
        let q = [at(z(k), j), at(z(k), j + 1), at(z(k + 1), j + 1), at(z(k + 1), j)].map(side);
        let q = if s > 0.0 { q } else { [q[3], q[2], q[1], q[0]] };
        o.paint.quad(q, [WHITE, AMBER, WHITE, BLUE][j]);
    } } }
    let inner = |z: f32| { let (w, top, _) = form(z); ((w - 0.09).max(0.0), top) };
    for k in 0..N { for s in [1.0f32, -1.0] {
        let ((a, ay), (b, by)) = (inner(z(k)), inner(z(k + 1)));
        let ((c, _, _), (d, _, _)) = (form(z(k)), form(z(k + 1)));
        let (u, v) = (z(k), z(k + 1));
        let deck = u > 1.05; // closed at the bow
        let p = |x: f32, y: f32, z: f32| Vec3::new(x * s, y, z);
        let put = |c: &mut Clay, q: [Vec3; 4], col: C| c.quad(if s > 0.0 { q } else { [q[3], q[2], q[1], q[0]] }, col);
        put(&mut o.paint, [p(a, ay, u), p(c, ay, u), p(d, by, v), p(b, by, v)], WHITE);
        if deck { put(&mut o.paint, [p(0.0, ay + 0.05, u), p(a, ay, u), p(b, by, v), p(0.0, by + 0.05, v)], WHITE); }
        else { put(&mut o.dull, [p(a, 0.2, u), p(a, ay, u), p(b, by, v), p(b, 0.2, v)], GREY); put(&mut o.dull, [p(0.0, 0.2, u), p(a, 0.2, u), p(b, 0.2, v), p(0.0, 0.2, v)], WOOD); }
    } }
    let q = Quat::IDENTITY;
    let (w, top, keel) = form(-2.6);
    o.paint.quad([Vec3::new(w, top, -2.6), Vec3::new(-w, top, -2.6), Vec3::new(-w * 0.9, 0.0, -2.6), Vec3::new(w * 0.9, 0.0, -2.6)], WHITE);
    o.paint.quad([Vec3::new(w * 0.9, 0.0, -2.6), Vec3::new(-w * 0.9, 0.0, -2.6), Vec3::new(-0.1, keel, -2.6), Vec3::new(0.1, keel, -2.6)], BLUE);
    o.paint.slab(Vec3::new(0.0, 0.36, -2.52), q, Vec3::new(0.84, 0.16, 0.05), WHITE);
    // seats, console, wheel, windscreen, rail
    for (x, z, w) in [(-0.36, -0.55, 0.25), (0.36, -0.55, 0.25), (0.0, -1.75, 0.72)] {
        o.dull.slab(Vec3::new(x, 0.4, z), q, Vec3::new(w * 0.9, 0.2, 0.2), DARK);
        o.dull.slab(Vec3::new(x, 0.64, z), q, Vec3::new(w, 0.05, 0.24), LEATHER);
        o.dull.slab(Vec3::new(x, 0.92, z - 0.26), Quat::from_rotation_x(-0.14), Vec3::new(w, 0.25, 0.04), LEATHER);
    }
    o.paint.slab(Vec3::new(-0.36, 0.55, 0.52), Quat::from_rotation_x(0.2), Vec3::new(0.36, 0.36, 0.14), WHITE);
    o.dull.slab(Vec3::new(-0.36, 0.86, 0.4), Quat::from_rotation_x(0.5), Vec3::new(0.3, 0.09, 0.03), DARK);
    let face = Quat::from_rotation_x(-0.5);
    let rim: Vec<Vec3> = (0..=16).map(|k| { let (s, c) = (k as f32 / 16.0 * TAU).sin_cos(); WHEEL + face * Vec3::new(s * 0.18, c * 0.18, 0.0) }).collect();
    o.dull.tube(&rim, 0.015, DARK, 6);
    o.dull.tube(&[WHEEL, WHEEL + Vec3::new(0.0, -0.12, 0.22)], 0.02, STEEL, 6);
    for (a, b) in [(0.0, 1.0), (0.94, 0.55), (-0.94, 0.55)] { let _ = b; if a == 0.0 { o.glass.quad([Vec3::new(-0.72, 0.62, 1.0), Vec3::new(0.72, 0.62, 1.0), Vec3::new(0.6, 1.08, 0.72), Vec3::new(-0.6, 1.08, 0.72)], [0.05, 0.08, 0.09]); } else { let s: f32 = if a > 0.0 { 1.0 } else { -1.0 }; o.glass.quad([Vec3::new(s * 0.72, 0.62, 1.0), Vec3::new(s * 0.84, 0.56, 0.35), Vec3::new(s * 0.76, 0.9, 0.3), Vec3::new(s * 0.6, 1.08, 0.72)], [0.05, 0.08, 0.09]); } }
    for c in &mut o.glass.c { c[3] = 0.4; }
    o.dull.tube(&[Vec3::new(-0.72, 0.62, 1.0), Vec3::new(-0.6, 1.08, 0.72), Vec3::new(0.6, 1.08, 0.72), Vec3::new(0.72, 0.62, 1.0)], 0.016, STEEL, 6);
    o.dull.tube(&[Vec3::new(-0.5, 0.66, 1.35), Vec3::new(-0.45, 0.86, 1.6), Vec3::new(0.0, 0.98, 2.4), Vec3::new(0.45, 0.86, 1.6), Vec3::new(0.5, 0.66, 1.35)], 0.017, STEEL, 6);
    // the engine at the stern
    o.dull.slab(Vec3::new(0.0, 0.8, -2.78), Quat::from_rotation_x(-0.08), Vec3::new(0.17, 0.24, 0.23), DARK);
    o.paint.slab(Vec3::new(0.0, 0.93, -2.78), Quat::from_rotation_x(-0.08), Vec3::new(0.175, 0.03, 0.235), AMBER);
    o.dull.slab(Vec3::new(0.0, 0.2, -2.78), q, Vec3::new(0.05, 0.42, 0.11), GREY);
    // lamps
    o.lamps.slab(Vec3::new(0.12, 0.84, 2.25), q, Vec3::splat(0.03), [1.0, 0.05, 0.03]);
    o.lamps.slab(Vec3::new(-0.12, 0.84, 2.25), q, Vec3::splat(0.03), [0.04, 0.9, 0.25]);
    o.lamps.slab(Vec3::new(0.0, 1.6, -2.45), q, Vec3::splat(0.04), [1.0, 0.95, 0.85]);
    o.dull.tube(&[Vec3::new(0.0, 0.4, -2.45), Vec3::new(0.0, 1.57, -2.45)], 0.012, STEEL, 6);
    o
}

/// A canopy of nine cells over somebody at the origin, who hangs with the shoulders at 1.4 m, and its lines
pub fn canopy() -> Clay {
    let mut o = Clay::default();
    let at = |k: f32, u: f32, y: f32| { let a = (k / 9.0 - 0.5) * 1.75; Vec3::new(a.sin() * 4.3, 1.5 + a.cos() * 4.9 + y, 0.95 - u * 2.5 - (a / 0.875).powi(2) * 0.35) };
    for k in 0..9 {
        let c = [AMBER, WHITE, BLUE][k % 3];
        const M: usize = 7;
        for low in [false, true] { for i in 0..M { for h in 0..4 {
            let p = |i: usize, h: usize| { let (u, v) = (i as f32 / M as f32, h as f32 / 4.0); let bulge = 0.09 * (v * PI).sin(); at(k as f32 + v, u, if low { -bulge * 0.4 } else { 0.42 * (u.max(0.0).sqrt() * (1.0 - u)) * 1.6 + bulge + 0.03 }) };
            let q = [p(i, h), p(i, h + 1), p(i + 1, h + 1), p(i + 1, h)];
            let n = |q: [Vec3; 4]| (q[2] - q[0]).cross(q[3] - q[1]);
            o.quad(if (n(q).y > 0.0) != low { q } else { [q[3], q[2], q[1], q[0]] }, c);
        } } }
    }
    for k in [0.0, 2.0, 4.0, 5.0, 7.0, 9.0] { for u in [0.12, 0.62] { let s = if k < 4.5 { -0.16 } else { 0.16 }; o.tube(&[Vec3::new(s, 1.48, 0.0), at(k, u, 0.0)], 0.007, GREY, 3); } }
    o
}

/// A round pad with a white ring and an H, 14 m across, hardly above the grass; and the red lamps around it
pub fn pad() -> (Clay, Clay) {
    let (mut o, mut l) = (Clay::default(), Clay::default());
    for (r, c, y) in [([0.0, 7.0], [0.075, 0.077, 0.08], 0.03), ([5.3, 5.75], [0.62, 0.62, 0.6], 0.042), ([6.75, 7.0], [0.62, 0.45, 0.06], 0.042)] { o.ring(Vec3::Y * y, Vec3::Y, r, [1.0; 2], c, 0); }
    for (x, z, w, d) in [(-1.25, 0.0, 0.3, 2.1), (1.25, 0.0, 0.3, 2.1), (0.0, 0.0, 0.96, 0.3)] { let p = |a: f32, b: f32| Vec3::new(x + a * w, 0.045, z + b * d); o.quad([p(-1.0, 1.0), p(1.0, 1.0), p(1.0, -1.0), p(-1.0, -1.0)], [0.62, 0.62, 0.6]); }
    for k in 0..12 { let a = k as f32 / 12.0 * TAU; let p = Vec3::new(a.sin() * 6.87, 0.07, a.cos() * 6.87); o.slab(p, Quat::from_rotation_y(a), Vec3::new(0.09, 0.05, 0.09), GREY); l.slab(p + Vec3::Y * 0.065, Quat::from_rotation_y(a), Vec3::new(0.06, 0.025, 0.06), [1.0, 0.55, 0.1]); }
    (o, l)
}

/// Planks on posts, along z from -`half` to `half`
pub fn jetty(half: f32, wide: f32, high: f32) -> Clay {
    let mut o = Clay::default();
    let n = (half * 2.0 / 0.2) as usize;
    for k in 0..n { let z = -half + (k as f32 + 0.5) * half * 2.0 / n as f32; let t = 0.8 + 0.35 * ((k * 7919 % 13) as f32 / 13.0); o.slab(Vec3::new(0.0, high - 0.025, z), Quat::IDENTITY, Vec3::new(wide, 0.025, half / n as f32 - 0.008), WOOD.map(|v| v * t)); }
    for s in [1.0, -1.0] { o.slab(Vec3::new(s * (wide - 0.12), high - 0.1, 0.0), Quat::IDENTITY, Vec3::new(0.05, 0.06, half - 0.05), WOOD.map(|v| v * 0.6)); for z in [half - 0.15, 0.0] { o.tube(&[Vec3::new(s * wide, -1.5, z), Vec3::new(s * wide, high + 0.45, z)], 0.07, WOOD.map(|v| v * 0.7), 8); } }
    o
}

/// A ramp of planks on a steel frame: it begins at the origin and climbs along z
pub fn ramp(long: f32, wide: f32, high: f32, bend: f32) -> Clay {
    let mut o = Clay::default();
    let h = |t: f32| high * t.max(0.0).powf(bend);
    let n = (long.hypot(high) / 0.3) as usize;
    for k in 0..n {
        let t = (k as f32 + 0.5) / n as f32;
        // yellow and black near the lip, planks before it
        let c = if t > 0.86 { if k % 2 == 0 { AMBER } else { DARK } } else { WOOD.map(|v| v * (0.85 + 0.35 * ((k * 7919 % 13) as f32 / 13.0))) };
        let (a, b) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
        let (dy, dz) = (h(b) - h(a), long * (b - a));
        o.slab(Vec3::new(0.0, (h(a) + h(b)) / 2.0 - 0.03, long * t), Quat::from_rotation_x(-dy.atan2(dz)), Vec3::new(wide / 2.0, 0.03, dy.hypot(dz) / 2.0 - 0.008), c);
    }
    for s in [1.0f32, -1.0] {
        let x = s * (wide / 2.0 - 0.06);
        o.tube(&(0..9).map(|k| { let t = 0.2 + 0.79 * k as f32 / 8.0; Vec3::new(x, h(t) - 0.1, long * t) }).collect::<Vec<_>>(), 0.05, STEEL, 8);
        for t in [0.35f32, 0.6, 0.8, 0.99] { o.tube(&[Vec3::new(x, 0.0, long * t), Vec3::new(x, h(t) - 0.1, long * t)], 0.045, STEEL, 8); }
        for (a, b) in [(0.35f32, 0.6f32), (0.6, 0.8), (0.8, 0.99)] { o.tube(&[Vec3::new(x, 0.05, long * a), Vec3::new(x, h(b) - 0.12, long * b)], 0.03, STEEL, 6); }
        // an arrow on each side of the way up
        for k in 0..2 { let z = long * (0.3 + 0.25 * k as f32); let y = |z: f32| h(z / long) + 0.015; let q = |x: f32, z: f32| Vec3::new(x, y(z), z); if s > 0.0 { o.quad([q(0.0, z + 0.9), q(0.7, z), q(0.7, z - 0.4), q(0.0, z + 0.5)], WHITE); } else { o.quad([q(0.0, z + 0.5), q(-0.7, z - 0.4), q(-0.7, z), q(0.0, z + 0.9)], WHITE); } }
    }
    for t in [0.6f32, 0.99] { o.tube(&[Vec3::new(-wide / 2.0, h(t) - 0.12, long * t), Vec3::new(wide / 2.0, h(t) - 0.12, long * t)], 0.045, STEEL, 8); }
    o
}

/// A piyola, half a metre across so that it is seen: its outline turned around y
pub fn cup() -> Clay {
    const LINE: [[f32; 2]; 13] = [[0.0, 0.0], [0.115, 0.0], [0.12, 0.035], [0.1, 0.05], [0.17, 0.085], [0.225, 0.15], [0.25, 0.23], [0.262, 0.29], [0.25, 0.292], [0.238, 0.23], [0.212, 0.155], [0.15, 0.1], [0.0, 0.085]];
    const N: u32 = 40;
    let mut o = Clay::default();
    for k in 0..LINE.len() - 1 {
        let (a, b) = (LINE[k], LINE[k + 1]);
        let n = Vec2::new(b[1] - a[1], a[0] - b[0]).normalize();
        let first = o.p.len() as u32;
        // a painted belt outside, as on the blue ones
        let c = if k == 5 { [0.02, 0.1, 0.42] } else { [1.0, 0.66, 0.16] };
        for s in 0..=N { let (sn, cs) = (s as f32 / N as f32 * TAU).sin_cos(); for p in [a, b] { o.corner(Vec3::new(p[0] * sn, p[1], p[0] * cs), Vec3::new(n.x * sn, n.y, n.x * cs), c, 1.0); } }
        for s in 0..N { let q = first + s * 2; o.i.extend([q, q + 2, q + 1, q + 1, q + 2, q + 3]); }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_whole() {
        let (h, b, c) = (heli(), boat(), canopy());
        println!("helicopter {} triangles, boat {}, canopy {}", h.triangles(), b.triangles(), c.triangles());
        assert!((3000..8000).contains(&h.triangles()) && b.triangles() < 3000 && c.triangles() < 3000);
        let (r, k) = (ramp(10.0, 4.6, 1.9, 1.8), cup());
        for m in [&r, &k, &h.paint, &h.dull, &h.glass, &h.spin, &h.disc, &b.paint, &b.dull, &c] { assert!(m.p.iter().flatten().chain(m.n.iter().flatten()).all(|v| v.is_finite()) && m.i.iter().all(|i| (*i as usize) < m.p.len())); }
        // the skids stand on the ground, nothing hangs lower
        let low = [&h.paint, &h.dull].iter().flat_map(|m| &m.p).fold(9.0f32, |a, p| a.min(p[1]));
        assert!(low.abs() < 0.02, "{low}");
    }
}
