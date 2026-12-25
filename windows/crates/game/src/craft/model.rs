//! The helicopter, the propeller plane and the boat, made of a few bent sheets, tubes and boxes; colours are in the corners of the triangles, so that each needs few materials.
//! x to the left, y up, z ahead; the origin of the helicopter and the plane is on the ground between their skids or wheels, the boat's on the water in the middle.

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
const PANEL: C = [0.05, 0.053, 0.058];
const TEAL: C = [0.01, 0.2, 0.19];

/// Rotor blades reach so far, and turn at this height; the small one behind
pub const ROTOR: (f32, Vec3) = (4.4, Vec3::new(0.0, 2.86, 0.0));
pub const TAIL: (f32, Vec3) = (0.72, Vec3::new(0.24, 2.0, -4.62));
/// Floor under the feet of the pilot, who sits on the right
pub const SEAT: Vec3 = Vec3::new(-0.4, 0.74, 0.62);
pub const STICK: Vec3 = Vec3::new(-0.4, 1.32, 1.08);
pub const LEVER: Vec3 = Vec3::new(-0.06, 1.2, 0.78);
pub const HELM: Vec3 = Vec3::new(-0.36, 0.22, -0.35);
pub const WHEEL: Vec3 = Vec3::new(-0.36, 0.98, 0.18);
/// The plane: its propeller, floor under the pilot, who sits on the left, the wheel in the hands and the throttle
pub const PROP: (f32, Vec3) = (0.96, Vec3::new(0.0, 1.26, 2.84));
pub const CHAIR: Vec3 = Vec3::new(0.29, 0.76, 0.18);
pub const YOKE: Vec3 = Vec3::new(0.29, 1.42, 0.86);
pub const GAS: Vec3 = Vec3::new(0.0, 1.3, 0.98);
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
    /// An instrument on a panel whose face looks back along -z of `turn`: a light ring, a dark face, a hand
    fn dial(&mut self, m: Vec3, turn: Quat, r: f32, a: f32) {
        let at = |x: f32, y: f32, z: f32| m + turn * Vec3::new(x, y, z);
        for (r, z, c) in [(r, -0.004, STEEL), (r * 0.86, -0.006, DARK)] {
            let k = self.corner(at(0.0, 0.0, z), turn * Vec3::NEG_Z, c, 1.0);
            for i in 0..=14 { let (sn, cs) = (i as f32 / 14.0 * TAU).sin_cos(); self.corner(at(cs * r, sn * r, z), turn * Vec3::NEG_Z, c, 1.0); }
            for i in 1..=14 { self.i.extend([k, k + i + 1, k + i]); }
        }
        let w = r * 0.09;
        let mut bar = |a: f32, from: f32, to: f32, w: f32, z: f32, c: C| { let (s, k) = a.sin_cos(); let p = |u: f32, v: f32| at(s * u + k * v, k * u - s * v, z); self.quad([p(from, -w), p(from, w), p(to, w), p(to, -w)], c); };
        bar(a, -r * 0.2, r * 0.75, w, -0.009, AMBER);
        for i in 0..6 { bar(i as f32 * 0.9 - 2.25, r * 0.62, r * 0.8, w * 0.7, -0.008, WHITE); }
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
fn skin(z: f32) -> [f32; 4] { form(&SKIN, z) }
fn form(all: &[[f32; 5]], z: f32) -> [f32; 4] {
    let i = all.iter().rposition(|s| s[0] <= z).unwrap_or(0).min(all.len() - 2);
    let u = ((z - all[i][0]) / (all[i + 1][0] - all[i][0])).clamp(0.0, 1.0);
    let at = |k: isize| all[(i as isize + k).clamp(0, all.len() as isize - 1) as usize];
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
fn on_skin(z: f32, t: f32) -> Vec3 { on_form(&SKIN, 0.82, z, t) }
/// `square`: smaller is squarer
fn on_form(all: &[[f32; 5]], square: f32, z: f32, t: f32) -> Vec3 {
    let [y, w, up, down] = form(all, z);
    let (s, c) = t.sin_cos();
    let soft = |v: f32| v.signum() * v.abs().powf(square); // a little squarer than an egg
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
    let (face, foot) = (Quat::from_rotation_x(0.35), Vec3::new(-0.12, 1.46, 1.56));
    o.dull.slab(foot, face, Vec3::new(0.34, 0.19, 0.07), PANEL);
    o.dull.slab(Vec3::new(-0.12, 1.655, 1.6), Quat::from_rotation_x(0.2), Vec3::new(0.36, 0.014, 0.11), DARK);
    o.dull.slab(Vec3::new(-0.08, 1.06, 1.6), q, Vec3::new(0.14, 0.32, 0.14), DARK);
    for k in 0..6 { o.dull.dial(foot + face * Vec3::new((k % 3) as f32 * 0.2 - 0.2, 0.085 - (k / 3) as f32 * 0.17, -0.072), face, 0.074, 0.7 + k as f32 * 1.3); }
    for k in 0..6 { o.lamps.slab(foot + face * Vec3::new(-0.26 + k as f32 * 0.104, -0.002, -0.072), face, Vec3::new(0.034, 0.008, 0.006), [0.08, 0.22, 0.2]); }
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

/// Sections of the plane's body, as above
const BODY: [[f32; 5]; 11] = [[-5.0, 1.64, 0.05, 0.1, 0.1], [-3.6, 1.54, 0.17, 0.2, 0.22], [-2.2, 1.43, 0.36, 0.38, 0.42], [-1.2, 1.36, 0.56, 0.68, 0.6], [-0.4, 1.34, 0.62, 0.86, 0.64], [0.6, 1.34, 0.62, 0.87, 0.64], [1.1, 1.32, 0.59, 0.56, 0.62], [1.5, 1.28, 0.54, 0.34, 0.56], [2.2, 1.26, 0.45, 0.31, 0.44], [2.6, 1.26, 0.31, 0.24, 0.3], [2.72, 1.26, 0.12, 0.1, 0.12]];
/// A plane for four with its wing on top
pub fn plane() -> Parts {
    const ROUND: usize = 32;
    let mut o = Parts::default();
    let q = Quat::IDENTITY;
    let on = |z: f32, t: f32| on_form(&BODY, 0.66, z, t);
    let mid_of = |z: f32| Vec3::new(0.0, form(&BODY, z)[0], z);
    let zs = [-5.0f32, -4.6, -4.2, -3.8, -3.4, -3.0, -2.6, -2.2, -1.9, -1.6, -1.35, -1.12, -0.9, -0.6, -0.32, -0.2, 0.1, 0.4, 0.66, 0.74, 0.86, 1.0, 1.14, 1.28, 1.42, 1.5, 1.7, 1.9, 2.1, 2.3, 2.45, 2.6, 2.67, 2.72];
    for z in zs.windows(2) { for r in 0..ROUND {
        let t = [r, r + 1].map(|r| r as f32 / ROUND as f32 * TAU);
        let (mid, m) = ((z[0] + z[1]) / 2.0, (t[0] + t[1]) / 2.0);
        let off = m.min(TAU - m).to_degrees();
        let glass = (22.0..84.0).contains(&off) && ((-1.12..-0.32).contains(&mid) || (-0.2..0.66).contains(&mid)) || off < 72.0 && (0.74..1.42).contains(&mid);
        let (y, line) = (on(mid, m).y, 1.24 + (-mid).max(0.0) * 0.05);
        let c = if (y - line).abs() < 0.055 { AMBER } else if y < line || mid < -4.2 { TEAL } else { WHITE };
        let ends = [(z[0], t[0]), (z[1], t[0]), (z[1], t[1]), (z[0], t[1])];
        let to = if glass { &mut o.glass } else { &mut o.paint };
        let k = ends.map(|(z, t)| {
            let n = (on((z + 0.02).min(2.72), t) - on((z - 0.02).max(-5.0), t)).cross(on(z, t + 0.03) - on(z, t - 0.03));
            let p = on(z, t);
            to.corner(p, if n.dot(p - mid_of(z)) < 0.0 { -n } else { n }, if glass { [0.03, 0.045, 0.05] } else { c }, if glass { 0.26 } else { 1.0 })
        });
        to.i.extend([k[0], k[1], k[2], k[0], k[2], k[3]]);
        if !glass && (-1.6..1.5).contains(&mid) { // the lining
            let w = ends.map(|(z, t)| mid_of(z) + (on(z, t) - mid_of(z)) * 0.97);
            let n = (w[2] - w[0]).cross(w[3] - w[1]);
            o.dull.quad(if n.dot(w[0] - mid_of(mid)) > 0.0 { [w[3], w[2], w[1], w[0]] } else { w }, [0.16, 0.155, 0.145]);
        }
    } }
    // ---- wings, tail and fin: one outline of a wing, drawn out over rows of front edge and chord
    const FOIL: [[f32; 2]; 7] = [[0.0, 0.0], [0.08, 0.055], [0.3, 0.085], [0.65, 0.055], [1.0, 0.0], [0.6, -0.022], [0.1, -0.03]];
    let mut wing = |rows: &[(Vec3, f32)], up: Vec3, colours: &[C]| {
        let p = |s: (Vec3, f32), i: usize| s.0 + up * FOIL[i % 7][1] * s.1 - Vec3::Z * FOIL[i % 7][0] * s.1;
        for (k, r) in rows.windows(2).enumerate() { for j in 0..7 {
            let w = [p(r[0], j), p(r[1], j), p(r[1], j + 1), p(r[0], j + 1)];
            let away = (w[0] + w[2]) / 2.0 - (r[0].0 + r[1].0) / 2.0 + Vec3::Z * (r[0].1 + r[1].1) * 0.2;
            o.paint.quad(if (w[2] - w[0]).cross(w[3] - w[1]).dot(away) > 0.0 { w } else { [w[3], w[2], w[1], w[0]] }, colours[k]);
        } }
        let e = rows[rows.len() - 1];
        let c = e.0 - Vec3::Z * e.1 * 0.4;
        for j in 0..7 { o.paint.quad([c, p(e, j), p(e, j + 1), c], colours[colours.len() - 1]); }
    };
    let v = Vec3::new;
    for s in [1.0f32, -1.0] {
        wing(&[(v(0.0, 2.17, 1.0), 1.46), (v(s * 2.7, 2.2, 1.0), 1.46), (v(s * 4.6, 2.25, 0.9), 1.16), (v(s * 5.2, 2.28, 0.76), 0.86)], Vec3::Y, &[WHITE, WHITE, AMBER]);
        wing(&[(v(0.0, 1.66, -4.12), 0.8), (v(s * 1.35, 1.66, -4.22), 0.66), (v(s * 1.66, 1.66, -4.32), 0.5)], Vec3::Y, &[WHITE, AMBER]);
    }
    wing(&[(v(0.0, 1.7, -3.5), 1.5), (v(0.0, 2.2, -4.05), 1.02), (v(0.0, 2.86, -4.42), 0.68)], Vec3::X, &[TEAL, AMBER]);
    for s in [1.0f32, -1.0] {
        o.paint.tube(&[v(s * 0.58, 0.98, 0.42), v(s * 2.8, 2.16, 0.46)], 0.036, WHITE, 8); // strut
        o.dull.slab(v(s * 2.0, 2.165, -0.42), q, v(1.1, 0.012, 0.012), GREY);
    }
    // ---- wheels on springy legs, a fork ahead
    let mut wheel = |x: f32, y: f32, z: f32, r: f32, w: f32| { o.dull.tube(&[v(x - w, y, z), v(x + w, y, z)], r, DARK, 18); o.dull.tube(&[v(x - w - 0.012, y, z), v(x + w + 0.012, y, z)], r * 0.52, STEEL, 12); };
    for s in [1.0, -1.0] { wheel(s * 1.14, 0.23, -0.12, 0.23, 0.075); }
    wheel(0.0, 0.2, 1.92, 0.2, 0.06);
    for s in [1.0f32, -1.0] {
        o.paint.tube(&[v(s * 0.4, 0.82, 0.02), v(s * 0.8, 0.55, -0.06), v(s * 1.05, 0.25, -0.12)], 0.04, WHITE, 8);
        o.paint.slab(v(s * 1.14, 0.44, -0.16), q, v(0.1, 0.03, 0.26), TEAL);
        o.dull.tube(&[v(s * 0.085, 0.2, 1.92), v(s * 0.085, 0.5, 1.92), v(0.0, 0.56, 1.92)], 0.02, STEEL, 6);
        // mouth of the engine, step
        o.dull.slab(v(s * 0.2, 1.3, 2.62), Quat::from_rotation_y(s * 0.5), v(0.1, 0.07, 0.03), DARK);
        o.dull.slab(v(s * 0.66, 0.62, 0.3), q, v(0.08, 0.012, 0.13), DARK);
        o.dull.tube(&[v(s * 0.6, 0.62, 0.3), v(s * 0.5, 0.8, 0.3)], 0.014, STEEL, 6);
    }
    o.dull.tube(&[v(0.0, 0.54, 1.92), v(0.0, 0.95, 1.86)], 0.035, STEEL, 8);
    o.paint.slab(v(0.0, 0.43, 1.88), q, v(0.075, 0.03, 0.22), TEAL);
    o.dull.tube(&[v(-0.22, 0.86, 1.75), v(-0.25, 0.7, 1.6), v(-0.26, 0.68, 1.4)], 0.035, GREY, 8);
    o.dull.tube(&[v(0.0, 2.2, -0.75), v(0.0, 2.52, -0.95)], 0.008, STEEL, 5);
    // ---- inside: floor, the wall before the engine, seats, panel with its hood, two wheels, throttle
    o.dull.slab(v(0.0, 0.74, 0.0), q, v(0.5, 0.02, 1.3), GREY);
    o.dull.slab(v(0.0, 1.2, 1.36), q, v(0.52, 0.41, 0.012), GREY);
    o.dull.slab(v(0.0, 1.61, 1.38), q, v(0.33, 0.065, 0.012), GREY);
    for (x, z) in [(0.29, 0.02), (-0.29, 0.02), (0.29, -0.82), (-0.29, -0.82)] {
        o.dull.slab(v(x, 0.92, z), q, v(0.2, 0.15, 0.2), DARK);
        o.dull.slab(v(x, 1.12, z), q, v(0.22, 0.05, 0.24), LEATHER);
        o.dull.slab(v(x, 1.44, z - 0.27), Quat::from_rotation_x(-0.15), v(0.2, 0.32, 0.045), LEATHER);
    }
    let tilt = Quat::from_rotation_x(0.12);
    o.dull.slab(v(0.0, 1.42, 1.14), tilt, v(0.55, 0.19, 0.03), PANEL);
    o.dull.slab(v(0.0, 1.62, 1.12), Quat::from_rotation_x(0.1), v(0.56, 0.014, 0.1), DARK);
    for k in 0..6 { let low = (k / 3) as f32; o.dull.dial(v(0.16 + (k % 3) as f32 * 0.135, 1.5 - low * 0.14, 1.106 - low * 0.017), tilt, 0.058, 0.4 + k as f32 * 1.1); }
    for k in 0..4 { let low = (k / 2) as f32; o.dull.dial(v(-0.2 - (k % 2) as f32 * 0.13, 1.49 - low * 0.13, 1.105 - low * 0.015), tilt, 0.05, 1.0 + k as f32 * 0.9); }
    o.dull.slab(v(-0.02, 1.47, 1.105), tilt, v(0.075, 0.1, 0.012), [0.03, 0.07, 0.09]);
    for k in 0..3 { let k = k as f32; o.lamps.slab(v(-0.02, 1.53 - k * 0.05, 1.105 - k * 0.006), tilt, v(0.055, 0.008, 0.016), [0.08, 0.3, 0.26]); }
    for x in [0.29f32, -0.29] {
        let (y, z) = (YOKE.y, YOKE.z);
        o.dull.tube(&[v(x, 1.4, 1.12), v(x, y - 0.02, z + 0.02)], 0.014, STEEL, 6);
        o.dull.tube(&[v(x + 0.16, y + 0.09, z), v(x + 0.15, y - 0.03, z + 0.01), v(x, y - 0.05, z + 0.02), v(x - 0.15, y - 0.03, z + 0.01), v(x - 0.16, y + 0.09, z)], 0.015, DARK, 6);
    }
    o.dull.tube(&[v(0.0, 1.28, 1.12), GAS], 0.01, STEEL, 6);
    o.dull.slab(GAS, q, Vec3::splat(0.02), DARK);
    // ---- lamps: red on the left wing, green on the right one, white ahead and behind; on the fin the one that blinks
    o.lamps.slab(v(5.2, 2.29, 0.5), q, v(0.05, 0.035, 0.07), [1.0, 0.05, 0.03]);
    o.lamps.slab(v(-5.2, 2.29, 0.5), q, v(0.05, 0.035, 0.07), [0.04, 0.9, 0.25]);
    o.lamps.slab(v(0.0, 1.64, -5.03), q, Vec3::splat(0.03), [1.0, 0.95, 0.85]);
    o.lamps.slab(v(0.0, 1.0, 2.52), Quat::from_rotation_x(0.3), v(0.09, 0.05, 0.05), [1.0, 0.95, 0.85]);
    o.blink.slab(v(0.0, 2.9, -4.72), q, Vec3::splat(0.05), [1.0, 0.08, 0.05]);
    o.blink.slab(v(0.0, 0.7, 0.0), q, v(0.06, 0.03, 0.06), [1.0, 0.08, 0.05]);
    // ---- the propeller, around its own middle
    const NOSE: [[f32; 2]; 5] = [[0.17, -0.12], [0.165, 0.0], [0.13, 0.12], [0.07, 0.2], [0.01, 0.24]];
    for k in 0..4 { for s in 0..14 { let p = |i: usize, a: usize| { let (sn, cs) = (a as f32 / 14.0 * TAU).sin_cos(); PROP.1 + v(sn * NOSE[i][0], cs * NOSE[i][0], NOSE[i][1]) }; o.paint.quad([p(k, s + 1), p(k, s), p(k + 1, s), p(k + 1, s + 1)], AMBER); } }
    for s in [1.0f32, -1.0] { for (a, b, w, turn, c) in [(0.1, 0.45, 0.07, 0.6, DARK), (0.45, 0.82, 0.075, 0.38, DARK), (0.82, PROP.0, 0.06, 0.3, AMBER)] { o.tail.slab(v(0.0, s * (a + b) / 2.0, 0.0), Quat::from_rotation_y(turn * s), v(w, (b - a) / 2.0, 0.012), c); } }
    o.blur.ring(Vec3::ZERO, Vec3::Z, [0.16, 0.84], [0.2, 0.13], DARK, 2);
    o.blur.ring(Vec3::ZERO, Vec3::Z, [0.84, PROP.0], [0.16, 0.2], AMBER, 0);
    o
}

/// A runway along z, its middle in the origin: tar, edges, dashes, bars and the numbers at both ends; and its lamps
pub fn runway(long: f32, wide: f32, names: [&str; 2]) -> (Clay, Clay) {
    let (mut o, mut l) = (Clay::default(), Clay::default());
    const LINE: C = [0.62, 0.62, 0.6];
    let (h, w) = (long / 2.0, wide / 2.0);
    let mut flat = |x: f32, z: f32, w: f32, d: f32, y: f32, c: C| { let p = |a: f32, b: f32| Vec3::new(x + a * w, y, z + b * d); o.quad([p(-1.0, 1.0), p(1.0, 1.0), p(1.0, -1.0), p(-1.0, -1.0)], c); };
    for k in 0..(long / 100.0) as usize { let t = (k * 7 % 5) as f32 * 0.002; flat(0.0, -h + (k as f32 + 0.5) * 100.0, w, 50.0, 0.03, [0.072 + t, 0.074 + t, 0.078]); }
    for s in [1.0f32, -1.0] {
        flat(s * (w - 0.8), 0.0, 0.25, h, 0.045, LINE);
        for e in [1.0f32, -1.0] { for k in 0..4 { flat(s * (2.2 + k as f32 * 2.6), e * (h - 22.0), 0.85, 14.0, 0.045, LINE); } flat(s * 5.0, e * (h - 150.0), 1.5, 18.0, 0.045, LINE); }
    }
    let mut z = -h + 96.0;
    while z < h - 90.0 { flat(0.0, z + 12.0, 0.25, 12.0, 0.045, LINE); z += 50.0; }
    for (i, n) in names.iter().enumerate() { let e = if i == 0 { 1.0 } else { -1.0 }; for (k, c) in n.chars().enumerate() { // read by whoever lands
        for b in match c { '0' => "abcdef", '2' => "abged", '6' => "afgedc", _ => "abcdefg" }.chars() {
            let [x, y, w, d] = match b { 'a' => [0.0f32, 4.0f32, 1.5, 0.4], 'b' => [1.3, 2.0, 0.4, 2.2], 'c' => [1.3, -2.0, 0.4, 2.2], 'd' => [0.0, -4.0, 1.5, 0.4], 'e' => [-1.3, -2.0, 0.4, 2.2], 'f' => [-1.3, 2.0, 0.4, 2.2], _ => [0.0, 0.0, 1.5, 0.4] };
            flat(-e * (x + if k > 0 { 2.4 } else { -2.4 }), e * (-h + 54.0 + y), w, d, 0.046, LINE);
        }
    } }
    let n = (long / 60.0) as usize;
    for k in 0..=n { for s in [1.0f32, -1.0] { l.slab(Vec3::new(s * (w + 0.5), 0.15, -h + k as f32 * 60.0), Quat::IDENTITY, Vec3::new(0.16, 0.13, 0.16), if k == 0 || k == n { [1.0, 0.12, 0.06] } else { [1.0, 0.85, 0.55] }); } }
    (o, l)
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
        let (h, b, c, k) = (heli(), boat(), canopy(), plane());
        println!("plane {} triangles", k.triangles());
        assert!((3000..8000).contains(&k.triangles()));
        for p in [&k, &h] { let low = [&p.paint, &p.dull].iter().flat_map(|m| &m.p).fold(9.0f32, |a, p| a.min(p[1])); assert!(low.abs() < 0.02, "{low}"); }
        assert!(runway(2400.0, 40.0, ["08", "26"]).0.p.iter().flatten().all(|v| v.is_finite()));
        println!("helicopter {} triangles, boat {}, canopy {}", h.triangles(), b.triangles(), c.triangles());
        assert!((3000..8000).contains(&h.triangles()) && b.triangles() < 3000 && c.triangles() < 3000);
        let (r, k) = (ramp(10.0, 4.6, 1.9, 1.8), cup());
        for m in [&r, &k, &h.paint, &h.dull, &h.glass, &h.spin, &h.disc, &b.paint, &b.dull, &c] { assert!(m.p.iter().flatten().chain(m.n.iter().flatten()).all(|v| v.is_finite()) && m.i.iter().all(|i| (*i as usize) < m.p.len())); }
        // the skids stand on the ground, nothing hangs lower
        let low = [&h.paint, &h.dull].iter().flat_map(|m| &m.p).fold(9.0f32, |a, p| a.min(p[1]));
        assert!(low.abs() < 0.02, "{low}");
    }
}
