//! Holes in the ground of the city where stairs lead down. They are cut into the shapes once, while loading, so that drawing the ground costs nothing more.

use crate::pak::{NORMAL, Shape};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use shared::metro::Metro;

/// Four corners, x and z
#[derive(Default)]
pub struct Holes(Vec<[Vec2; 4]>);

/// A corner of a triangle with all that belongs to it: place, direction, colour, picture
#[derive(Clone, Copy)]
struct Corner { p: Vec3, n: [f32; 4], c: [f32; 4], u: Vec2 }
impl Corner {
    fn of(s: &Shape, i: u32) -> Corner { let i = i as usize; Corner { p: s.places[i].into(), n: s.normals[i].map(|v| v as i8 as f32), c: s.colours[i].map(f32::from), u: s.uv[i].into() } }
    fn between(a: &Corner, b: &Corner, k: f32) -> Corner { let m = |a: [f32; 4], b: [f32; 4]| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k); Corner { p: a.p.lerp(b.p, k), n: m(a.n, b.n), c: m(a.c, b.c), u: a.u.lerp(b.u, k) } }
    fn put(&self, s: &mut Shape) -> u32 { s.places.push(self.p.into()); s.normals.push(self.n.map(|v| v.round() as i8 as u8)); s.colours.push(self.c.map(|v| v.round() as u8)); s.uv.push(self.u.into()); s.places.len() as u32 - 1 }
}

/// The parts of a flat shape on both sides of the line a..b
fn split(shape: &[Corner], a: Vec2, b: Vec2, side: f32) -> [Vec<Corner>; 2] {
    let (mut out, mut inside) = (Vec::new(), Vec::new());
    let far = |c: &Corner| (b - a).perp_dot(c.p.xz() - a) * side;
    for (i, c) in shape.iter().enumerate() {
        let next = &shape[(i + 1) % shape.len()];
        let (d, e) = (far(c), far(next));
        if d <= 0.0 { out.push(*c); }
        if d >= 0.0 { inside.push(*c); }
        if d * e < 0.0 { let m = Corner::between(c, next, d / (d - e)); out.push(m); inside.push(m); }
    }
    [out, inside]
}

impl Holes {
    pub fn of(metro: &Metro) -> Holes { Holes(metro.stations.iter().filter(|s| s.open).flat_map(|s| s.holes()).map(|h| h.map(|p| Vec2::new(p[0] as f32, p[1] as f32))).collect()) }

    /// Is a point in a hole or less than `m` beside it?
    pub fn near(&self, x: f32, z: f32, m: f32) -> bool {
        let p = Vec2::new(x, z);
        self.0.iter().any(|h| {
            let (o, u, v) = (p - h[0], h[1] - h[0], h[3] - h[0]);
            let (a, b) = (o.dot(u) / u.length(), o.dot(v) / v.length());
            a > -m && a < u.length() + m && b > -m && b < v.length() + m
        })
    }

    /// Takes the holes out of a shape whose own middle is at `at`; only what lies flat near the street is cut
    pub fn cut(&self, s: &mut Shape, at: [f32; 2]) {
        let at = Vec2::from(at);
        for hole in &self.0 {
            let h = hole.map(|p| p - at);
            let (low, high) = h.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
            let side = (h[1] - h[0]).perp_dot(h[2] - h[0]).signum();
            let index = std::mem::take(&mut s.index);
            for t in index.as_chunks::<3>().0 {
                let p = t.map(|i| s.places[i as usize]);
                let away = |k: usize, a: f32, b: f32| p.iter().all(|q| q[k] <= a) || p.iter().all(|q| q[k] >= b);
                if away(0, low.x, high.x) || away(2, low.y, high.y) || p.iter().any(|q| q[1].abs() > 0.4) { s.index.extend(t); continue; }
                let mut rest = t.map(|i| Corner::of(s, i)).to_vec();
                let mut kept = Vec::new();
                for k in 0..4 { let [out, inside] = split(&rest, h[k], h[(k + 1) % 4], side); kept.push(out); rest = inside; }
                if rest.len() < 3 { s.index.extend(t); continue; } // beside the hole after all
                for part in kept.iter().filter(|k| k.len() > 2) {
                    let first = part.iter().map(|c| c.put(s)).collect::<Vec<_>>()[0];
                    for i in 1..part.len() as u32 - 1 { s.index.extend([first, first + i, first + i + 1]); }
                }
            }
        }
    }

    /// The open ground under everything, in `n` squares along each side
    pub fn ground(&self, size: f32, n: u32) -> Mesh {
        let mut s = Shape::default();
        for i in 0..=n { for j in 0..=n { s.places.push([(i as f32 / n as f32 - 0.5) * size, 0.0, (j as f32 / n as f32 - 0.5) * size]); s.uv.push([i as f32 / n as f32, j as f32 / n as f32]); } }
        (s.normals, s.colours) = (vec![[0, 127, 0, 0]; s.places.len()], vec![[255; 4]; s.places.len()]);
        for i in 0..n { for j in 0..n { let a = i * (n + 1) + j; s.index.extend([a, a + 1, a + n + 2, a, a + n + 2, a + n + 1]); } }
        self.cut(&mut s, [0.0; 2]);
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, s.places)
            .with_inserted_attribute(NORMAL, VertexAttributeValues::Snorm8x4(s.normals.iter().map(|n| n.map(|v| v as i8)).collect())).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, s.uv).with_inserted_indices(Indices::U32(s.index))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(s: &Shape) -> f32 { s.index.as_chunks::<3>().0.iter().map(|t| { let [a, b, c] = t.map(|i| Vec3::from(s.places[i as usize])); (b - a).cross(c - a).y / 2.0 }).sum() }

    #[test]
    fn a_hole_takes_exactly_its_own_area() {
        let (u, v) = (Vec2::from_angle(0.7), Vec2::from_angle(0.7).perp());
        let o = Vec2::new(103.0, 51.0);
        let h = Holes(vec![[o, o + u * 3.0, o + u * 3.0 + v * 10.4, o + v * 10.4]]);
        let mut s = Shape::default();
        for (x, z) in [(0.0, 0.0), (0.0, 40.0), (40.0, 40.0), (40.0, 0.0)] { s.places.push([x, 0.0, z]); s.normals.push([0, 127, 0, 0]); s.colours.push([255; 4]); s.uv.push([x, z]); }
        s.index = vec![0, 1, 2, 0, 2, 3];
        let before = area(&s);
        h.cut(&mut s, [85.0, 35.0]);
        assert!((before - area(&s) - 31.2).abs() < 0.01, "{before} {}", area(&s));
        for (p, u) in s.places.iter().zip(&s.uv) { assert!((p[0] - u[0]).abs() + (p[2] - u[1]).abs() < 1e-3); }
        assert!(h.near(o.x + u.x + v.x, o.y + u.y + v.y, 0.0) && !h.near(o.x - 1.0, o.y - 1.0, 0.5));
    }
}
