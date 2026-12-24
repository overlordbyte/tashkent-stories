//! What tuning puts on a vehicle: paints, rims and spoilers, after `look.js` of the browser game's garage. `garage.rs` asks for them when it gives a vehicle its body.

use crate::garage::{Heap, place};
use crate::look::{Own, Solid, solid};
use bevy::asset::embedded_asset;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;
use std::f32::consts::{PI, TAU};

pub const RIM_COLOURS: [(&str, u32); 8] = [("Kumush", 0xb9bcc1), ("Oq", 0xeceae4), ("Qora", 0x15161a), ("Grafit", 0x4a4e55), ("Oltin", 0xc79a3b), ("Bronza", 0x7d5531), ("Qizil", 0xa81818), ("Ko‘k", 0x1d4fa8)];
/// How much light the windows keep back; the factory's own glass stays as it is
pub const TINT: [f32; 4] = [0.0, 0.72, 0.87, 0.965];

pub fn rgb(c: u32) -> Color { Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8) }

// ---------- paint

#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct Shift { #[uniform(100)] coat: Vec4 }
impl MaterialExtension for Shift {
    fn fragment_shader() -> ShaderRef { "embedded://toshkent/tuning/coat.wesl".into() }
    fn specialize(p: &MaterialExtensionPipeline, d: &mut RenderPipelineDescriptor, l: &MeshVertexBufferLayoutRef, _: MaterialExtensionKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        let _ = (p, l);
        if let Some(f) = &mut d.fragment { f.shader_defs.retain(|s| *s != "LOAD_PREPASS_NORMALS".into()); }
        Ok(())
    }
}
pub type Coat = ExtendedMaterial<StandardMaterial, Shift>;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "coat.wesl");
    app.add_plugins(MaterialPlugin::<Coat>::default());
}

/// Glossy and matt paint are plain materials; metallic and chameleon paint need the shader above
#[derive(Clone, PartialEq)]
pub enum Paint { Plain(Handle<Solid>), Coat(Handle<Coat>) }
impl Paint {
    pub fn new(finish: u8, colour: Color, base: &StandardMaterial, plain: &mut Assets<Solid>, coats: &mut Assets<Coat>) -> Paint {
        let (metal, rough, coat) = [(0.05, 0.26, 1.0), (0.62, 0.32, 1.0), (0.08, 0.6, 0.0), (0.55, 0.24, 1.0)][finish as usize % 4];
        let m = StandardMaterial { base_color: colour, metallic: metal, perceptual_roughness: rough, clearcoat: coat, clearcoat_perceptual_roughness: 0.04, ..base.clone() };
        match finish { 1 | 3 => Paint::Coat(coats.add(Coat { base: m, extension: Shift { coat: if finish == 1 { Vec4::X } else { Vec4::Y } } })), _ => Paint::Plain(plain.add(solid(m))) }
    }
    pub fn put(&self, e: &mut EntityCommands) { match self { Paint::Plain(m) => e.insert(MeshMaterial3d(m.clone())), Paint::Coat(m) => e.insert(MeshMaterial3d(m.clone())) }; }
}

pub fn rim_metal(i: u8) -> Solid {
    let i = i as usize % RIM_COLOURS.len();
    ExtendedMaterial { base: StandardMaterial { base_color: rgb(RIM_COLOURS[i].1), metallic: if i == 1 { 0.2 } else { 0.85 }, perceptual_roughness: if i == 2 { 0.32 } else { 0.24 }, double_sided: true, cull_mode: None, ..default() }, extension: Own::default() }
}

/// The glass of a vehicle made darker
pub fn tinted(glass: &StandardMaterial, tint: u8) -> StandardMaterial {
    let c = glass.base_color.to_linear();
    StandardMaterial { base_color: LinearRgba::new(c.red * 0.3, c.green * 0.3, c.blue * 0.3, TINT[tint as usize % 4]).into(), alpha_mode: AlphaMode::Blend, ..glass.clone() }
}

// ---------- shapes

/// A surface through rows of points; every row has as many. The faces look to the side that `out` points to from the middle of each square
fn sheet(h: &mut Heap, rows: &[Vec<Vec3>], colour: [u8; 4], spot: [f32; 2], flip: bool) {
    let (n, m) = (rows.len(), rows[0].len());
    let from = h.p.len() as u32;
    for i in 0..n { for j in 0..m {
        let along = rows[(i + 1).min(n - 1)][j] - rows[i.max(1) - 1][j];
        let across = rows[i][(j + 1).min(m - 1)] - rows[i][j.max(1) - 1];
        let normal = across.cross(along) * if flip { -1.0 } else { 1.0 };
        h.point(rows[i][j], normal, colour, spot);
    } }
    for i in 0..n as u32 - 1 { for j in 0..m as u32 - 1 {
        let (a, b, c, d) = (from + i * m as u32 + j, from + i * m as u32 + j + 1, from + (i + 1) * m as u32 + j + 1, from + (i + 1) * m as u32 + j);
        h.i.extend(if flip { [a, c, b, a, d, c] } else { [a, b, c, a, c, d] });
    } }
}
/// Rows bent at every point: each strip between two neighbours is a surface of its own, so that edges stay sharp
fn folded(h: &mut Heap, rows: &[Vec<Vec3>], colour: [u8; 4], spot: [f32; 2], flip: bool) {
    for j in 0..rows[0].len() - 1 { let strip: Vec<Vec<Vec3>> = rows.iter().map(|r| r[j..j + 2].to_vec()).collect(); sheet(h, &strip, colour, spot, flip); }
}

const WHITE: [u8; 4] = [255; 4];

/// A drawn rim: a barrel with a lip, and spokes bent inwards. The axle runs along x and the outer side looks towards -x.
/// `r`: inner radius of the tyre, `w`: half its width; `fine`: for close by
pub fn rim(style: u8, r: f32, w: f32, fine: bool) -> Heap {
    let mut h = Heap::default();
    let seg = if fine { 44 } else { 20 };
    let deep_dish = style == 6;
    let (face, deep) = (-w * 0.86, match style { 6 => w * 1.05, 3 => w * 0.25, _ => w * 0.5 });
    let spot = [0.0; 2];
    let ring = |x: f32, q: f32| (0..=seg).map(|k| { let a = k as f32 / seg as f32 * TAU; Vec3::new(x, a.cos() * q, a.sin() * q) }).collect::<Vec<_>>();
    let barrel: Vec<Vec<Vec3>> = [(1.045, -0.9), (1.05, -1.0), (0.985, -1.02), (0.95, -0.94), (0.93, -0.6), (0.9, 0.2), (0.93, 0.9)].iter().map(|(q, x)| ring(x * w, q * r)).collect();
    for k in 0..barrel.len() - 1 { sheet(&mut h, &barrel[k..k + 2], WHITE, spot, true); }

    let thick = w * 0.3;
    let sink = |q: f32| { let u = ((0.95 - q / r) / 0.75).clamp(0.0, 1.0); face + deep * u * u * if deep_dish { 0.7 } else { 1.0 } + if deep_dish { w * 0.35 } else { 0.0 } };
    // a spoke is a band between two edges, each point as (how far out, how far to the side), in shares of r
    let mut spoke = |edges: &[[[f32; 2]; 2]], turns: usize| {
        let steps = if fine { 5 } else { 2 };
        let mut at = Vec::new();
        for e in edges.windows(2) { for k in 0..steps { let t = k as f32 / steps as f32; at.push([0, 1].map(|s| Vec2::from(e[0][s]).lerp(Vec2::from(e[1][s]), t))); } }
        at.push(edges[edges.len() - 1].map(Vec2::from));
        for i in 0..turns {
            let (s, c) = (i as f32 / turns as f32 * TAU).sin_cos();
            let p = |v: Vec2, x: f32| { let v = v * r; let (y, z) = (v.x * c - v.y * s, v.x * s + v.y * c); Vec3::new(sink(y.hypot(z)) + x, y, z) };
            let rows: Vec<Vec<Vec3>> = at.iter().map(|[a, b]| {
                let inward = (*b - *a).normalize_or_zero() * 0.02;
                if fine { vec![p(*a, thick), p(*a, 0.0), p(*a + inward, -r * 0.022), p(*b - inward, -r * 0.022), p(*b, 0.0), p(*b, thick)] } else { vec![p(*a, thick), p(*a, 0.0), p(*b, 0.0), p(*b, thick)] }
            }).collect();
            folded(&mut h, &rows, WHITE, spot, false);
        }
    };
    let bar = |a: f32, b: f32, q: f32| { let m = (a + b) / 2.0 * 0.92; [[[0.1, -a], [0.1, a]], [[(0.1 + q) / 2.0, -m], [(0.1 + q) / 2.0, m]], [[q, -b], [q, b]]] };
    match style {
        1 => spoke(&bar(0.13, 0.17, 0.965), 5), // five broad ones
        2 => spoke(&bar(0.045, 0.06, 0.965), 10), // ten slim ones
        3 => for s in [-1.0, 1.0] { let e = [[[0.1, 0.0], [0.1, s * 0.12]], [[0.52, s * 0.03], [0.55, s * 0.14]], [[0.965, s * 0.19], [0.965, s * 0.3]]]; spoke(&e.map(|[a, b]| if s > 0.0 { [a, b] } else { [b, a] }), 6); }, // a split star
        4 => for s in [-1.0, 1.0] { spoke(&[[[0.18, -0.03], [0.18, 0.03]], [[0.965, s * 0.3 - 0.035], [0.965, s * 0.3 + 0.035]]], 12); }, // a net
        5 => spoke(&[[[0.1, -0.1], [0.1, 0.06]], [[0.4, -0.02], [0.4, 0.12]], [[0.7, 0.13], [0.7, 0.27]], [[0.9, 0.29], [0.84, 0.45]]], 9), // a turbine
        _ => spoke(&bar(0.1, 0.12, 0.92), 6),
    }
    let mut hub = |q: f32, x: f32, d: f32, y: f32, z: f32, n: u32| h.add(&Cylinder::new(q * r, d).mesh().resolution(n).build(), Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_z(PI / 2.0)), WHITE, spot);
    let x = sink(0.0);
    let n = if fine { 24 } else { 12 };
    hub(0.23, x + thick * 0.5, thick * 1.1, 0.0, 0.0, n);
    hub(0.11, x - thick * 0.12, thick * 0.4, 0.0, 0.0, n);
    if fine { for i in 0..5 { let (s, c) = (i as f32 / 5.0 * TAU).sin_cos(); hub(0.028, x - thick * 0.06, thick * 0.3, c * r * 0.17, s * r * 0.17, 6); } }
    h
}

/// The parts of a spoiler that carry the paint, and the black ones. It stands on the rear edge of the boot; `wide`: how wide the car lets it be
pub fn wing(kind: u8, wide: f32) -> [Heap; 2] {
    let mut out = [Heap::default(), Heap::default()];
    let (black, gloss) = ([4u8, 4, 5, 255], place(0.42, 0.2));
    let look = |k: usize| if k == 0 { (WHITE, [0.0; 2]) } else { (black, gloss) };
    // a wing's cross-section: the leading edge looks ahead (+z), the upper side is bent up towards the back
    let mut foil = |k: usize, w: f32, chord: f32, t: f32, at: Vec3| {
        let curve = |a: Vec2, b: Vec2, c: Vec2, d: Vec2, u: f32| { let v = 1.0 - u; a * v * v * v + b * 3.0 * v * v * u + c * 3.0 * v * u * u + d * u * u * u };
        let v = |x: f32, y: f32| Vec2::new(x * chord, y * t);
        let top = (0..=8).map(|i| curve(v(0.0, 0.0), v(0.15, 1.4), v(0.55, 1.1), v(1.0, 0.9), i as f32 / 8.0));
        let low = (0..=8).map(|i| curve(v(1.0, 0.7), v(0.6, 0.0), v(0.2, -0.3), v(0.0, 0.0), i as f32 / 8.0));
        let edge: Vec<Vec2> = top.chain(low).collect();
        let row = |x: f32| edge.iter().map(|q| at + Vec3::new(x, q.y, -q.x)).collect::<Vec<_>>();
        let (c, s) = look(k);
        let rows = [row(-w / 2.0), row(w / 2.0)];
        for part in [0..9, 8..10, 9..18] { let r: Vec<Vec<Vec3>> = rows.iter().map(|r| r[part.clone()].to_vec()).collect(); sheet(&mut out[k], &r, c, s, false); }
        for (r, side) in rows.iter().zip([-1.0, 1.0]) { // the ends
            let from = out[k].p.len() as u32;
            for p in r { out[k].point(*p, Vec3::X * side, c, s); }
            for i in 1..r.len() as u32 - 1 { let t = [from, from + i, from + i + 1]; out[k].i.extend(if side < 0.0 { t } else { [t[0], t[2], t[1]] }); }
        }
    };
    match kind {
        1 => foil(0, wide, 0.13, 0.055, Vec3::new(0.0, -0.012, 0.075)),
        2 => foil(0, wide * 1.02, 0.2, 0.03, Vec3::new(0.0, 0.13, 0.12)),
        _ => foil(1, wide * 1.16, 0.28, 0.036, Vec3::new(0.0, 0.28, 0.16)),
    }
    let mut cube = |k: usize, size: Vec3, at: Vec3| { let (c, s) = look(k); out[k].add(&Cuboid::from_size(size).into(), Transform::from_translation(at), c, s); };
    for s in [-1.0, 1.0] {
        if kind == 2 { cube(1, Vec3::new(0.022, 0.17, 0.09), Vec3::new(s * wide * 0.36, 0.065, 0.02)); }
        if kind == 3 { cube(1, Vec3::new(0.022, 0.32, 0.12), Vec3::new(s * wide * 0.3, 0.14, 0.02)); cube(0, Vec3::new(0.014, 0.17, 0.32), Vec3::new(s * wide * 0.582, 0.29, 0.02)); }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shapes_are_whole_and_face_outwards() {
        for style in 1..7 { for fine in [true, false] {
            let h = rim(style, 0.2, 0.09, fine);
            println!("rim {style} {fine}: {} triangles", h.i.len() / 3);
            check(&h);
            assert!(h.p.iter().all(|p| p[1].hypot(p[2]) < 0.215 && p[0].abs() < 0.1), "rim {style} is larger than the tyre");
        } }
        for kind in 1..4 { for h in wing(kind, 1.2) { check(&h); } }
        // the face of a rim looks to the outside
        let h = rim(1, 0.2, 0.09, true);
        let out = h.n.as_chunks::<4>().0.iter().zip(&h.p).filter(|(n, p)| (n[0] as i8) < -90 && p[1].hypot(p[2]) < 0.17).count();
        assert!(out > 100);
    }
    /// Every triangle turns the way its points' normals say
    fn check(h: &Heap) {
        let mut wrong = 0;
        for t in h.i.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| Vec3::from(h.p[i as usize]));
            let n: Vec3 = t.iter().map(|i| { let n = &h.n[*i as usize * 4..]; Vec3::new(n[0] as i8 as f32, n[1] as i8 as f32, n[2] as i8 as f32) }).sum();
            let f = (b - a).cross(c - a);
            if f.length() > 1e-9 && f.dot(n) < 0.0 { wrong += 1; }
        }

        assert!(wrong * 100 <= h.i.len() / 3, "{wrong} of {}", h.i.len() / 3);
    }
}
