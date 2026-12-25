//! What is seen of the places in the street: a front with a sign and a window, a stall, a porch, a gate. All of them are drawn from one picture, `assets/places.webp`, which tools/places.py makes.

use super::spots::{ALL, Kind, Spot};
use crate::look::{EXPOSURE, Solid, picture, solid};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// Parts of the picture: x, y, width, height
type Part = [f32; 4];
const CLOTHES: Part = [0.0, 1056.0, 512.0, 256.0];
const CHAIRS: Part = [512.0, 1056.0, 512.0, 256.0];
const DOOR: Part = [0.0, 1312.0, 192.0, 320.0];
const STEEL: Part = [192.0, 1312.0, 192.0, 320.0];
const GATE: Part = [384.0, 1312.0, 384.0, 320.0];
const TILES: Part = [768.0, 1312.0, 256.0, 320.0];
const FOOD: Part = [0.0, 1632.0, 512.0, 160.0];
const BREAD: Part = [512.0, 1632.0, 512.0, 160.0];
const FLOWERS: Part = [0.0, 1792.0, 512.0, 160.0];
const WASH: Part = [512.0, 1792.0, 512.0, 160.0];
const STRIPES: [Part; 2] = [[0.0, 1952.0, 256.0, 96.0], [256.0, 1952.0, 256.0, 96.0]];
const fn plain(i: usize) -> Part { [520.0 + i as f32 * 64.0, 1960.0, 48.0, 80.0] }
const CREAM: Part = plain(0);
const DARK: Part = plain(1);
const WOOD: Part = plain(2);
const STONE: Part = plain(3);
const BLACK: Part = plain(4);
const LAMP: Part = plain(5);
const BRICK: Part = plain(6);
fn sign(i: usize) -> Part { [(i % 2 * 512) as f32, (i / 2 * 88) as f32, 512.0, 88.0] }

#[derive(Default)]
struct Pile { places: Vec<[f32; 3]>, normals: Vec<[f32; 3]>, uv: Vec<[f32; 2]>, index: Vec<u32> }
impl Pile {
    /// Lower left, lower right, upper right, upper left, as one sees it
    fn quad(&mut self, q: [Vec3; 4], [x, y, w, h]: Part) {
        let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or(Vec3::Y);
        let k = self.places.len() as u32;
        let e = 1.0;
        for (p, uv) in q.into_iter().zip([[x + e, y + h - e], [x + w - e, y + h - e], [x + w - e, y + e], [x + e, y + e]]) { self.places.push(p.to_array()); self.normals.push(n.to_array()); self.uv.push([uv[0] / 1024.0, uv[1] / 2048.0]); }
        self.index.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
    }
    /// A picture on a wall that looks ahead: from, to
    fn face(&mut self, a: [f32; 2], b: [f32; 2], z: f32, p: Part) { self.quad([Vec3::new(a[0], a[1], z), Vec3::new(b[0], a[1], z), Vec3::new(b[0], b[1], z), Vec3::new(a[0], b[1], z)], p); }
    fn cube(&mut self, a: [f32; 3], b: [f32; 3], p: Part) {
        let ([x, y, z], [u, v, w]) = (a, b);
        let c = |i: usize| Vec3::new(if i & 1 > 0 { u } else { x }, if i & 2 > 0 { v } else { y }, if i & 4 > 0 { w } else { z });
        for q in [[4, 5, 7, 6], [1, 0, 2, 3], [5, 1, 3, 7], [0, 4, 6, 2], [6, 7, 3, 2], [0, 1, 5, 4]] { self.quad(q.map(c), p); }
    }
    /// A slanting roof of cloth, seen from above and from below
    fn cloth(&mut self, x: [f32; 2], high: [f32; 2], low: [f32; 2], p: Part) {
        let q = [Vec3::new(x[0], low[0], low[1]), Vec3::new(x[1], low[0], low[1]), Vec3::new(x[1], high[0], high[1]), Vec3::new(x[0], high[0], high[1])];
        self.quad(q, p);
        self.quad([q[1], q[0], q[3], q[2]], p);
        self.face([x[0], low[0] - 0.16], [x[1], low[0]], low[1], p);
    }
    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.places).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv).with_inserted_indices(Indices::U32(self.index))
    }
}

/// What the light falls on, and what is lit from inside
fn build(i: usize, s: &Spot) -> [Pile; 2] {
    let (mut a, mut g) = (Pile::default(), Pile::default());
    let [w, d, h] = s.kind.size().map(|v| v as f32);
    let x = w / 2.0;
    let name = |g: &mut Pile, wide: f32, y: f32, z: f32| g.face([-wide / 2.0, y], [wide / 2.0, y + wide * 88.0 / 512.0], z, sign(i));
    match s.kind {
        Kind::Food => {
            for (px, pz) in [(-x + 0.05, -0.05), (x - 0.05, -0.05), (-x + 0.05, -d + 0.05), (x - 0.05, -d + 0.05)] { a.cube([px - 0.045, 0.0, pz - 0.045], [px + 0.045, 2.35, pz + 0.045], DARK); }
            a.cube([-x + 0.05, 0.0, -d], [x - 0.05, 2.3, -d + 0.06], WOOD);
            a.face([-x + 0.1, 1.05], [x - 0.1, 2.25], -d + 0.07, TILES);
            // the counter with what there is to eat
            a.cube([-x, 0.0, -0.62], [x, 0.98, -0.04], if s.n % 2 == 0 { BRICK } else { WOOD });
            a.cube([-x - 0.05, 0.98, -0.68], [x + 0.05, 1.03, 0.03], CREAM);
            g.face([-x + 0.1, 0.12], [x - 0.1, 0.92], -0.03, FOOD);
            for k in 0..6 { let px = -x + 0.35 + k as f32 * 0.24; a.cube([px, 1.03, -0.4], [px + 0.15, 1.1, -0.25], [215.0, 1690.0, 6.0, 6.0]); } // somsa
            a.cube([0.95, 1.03, -0.55], [1.5, 1.22, -0.15], BLACK); // the pot
            a.cube([1.0, 1.22, -0.5], [1.45, 1.25, -0.2], [290.0, 1672.0, 70.0, 30.0]);
            a.cloth([-x - 0.15, x + 0.15], [2.78, -d - 0.1], [2.38, 0.75], STRIPES[s.n % 2]);
            a.cube([-x + 0.1, 2.4, 0.0], [x - 0.1, 3.02, 0.06], DARK);
            name(&mut g, w - 0.3, 2.43, 0.07);
            for px in [-1.0, 0.0, 1.0f32] { g.cube([px - 0.06, 2.18, -0.5], [px + 0.06, 2.3, -0.38], LAMP); }
        }
        Kind::Home if s.n >= 4 => { // a gate under a small roof
            a.cube([-x, 0.0, -d], [x, 2.75, 0.0], CREAM);
            for px in [-x + 0.3, x - 0.3] { a.cube([px - 0.3, 0.0, -0.1], [px + 0.3, 2.85, 0.16], BRICK); a.face([px - 0.24, 0.5], [px + 0.24, 2.6], 0.17, TILES); g.cube([px - 0.09, 2.86, -0.02], [px + 0.09, 3.08, 0.12], LAMP); }
            a.face([-1.55, 0.02], [1.55, 2.6], 0.02, GATE);
            a.cloth([-x - 0.1, x + 0.1], [3.4, -d], [2.78, 0.5], BRICK);
            a.cube([-1.75, 2.6, 0.0], [1.75, 2.74, 0.12], WOOD);
            name(&mut g, 3.0, 2.76, 0.53);
        }
        Kind::Home => { // the porch of a block of flats
            a.cube([-x, 0.0, -d], [x, h - 0.5, 0.0], [STONE, CREAM, BRICK, DARK][s.n % 4]);
            a.cube([-x - 0.2, h - 0.5, -d], [x + 0.2, h - 0.32, 1.15], STONE);
            for px in [-x, x - 0.16] { a.cube([px, 0.0, 0.9], [px + 0.16, h - 0.5, 1.06], STONE); }
            a.face([-0.1, 0.02], [1.35, 2.35], 0.02, STEEL);
            a.cube([-0.22, 0.0, 0.0], [-0.1, 2.47, 0.07], DARK);
            a.cube([1.35, 0.0, 0.0], [1.47, 2.47, 0.07], DARK);
            a.cube([-0.1, 2.35, 0.0], [1.35, 2.47, 0.07], DARK);
            a.face([-x + 0.25, 0.15], [-0.45, 2.45], 0.015, TILES);
            a.cube([-x + 0.3, 0.42, 0.15], [-0.6, 0.48, 0.5], WOOD); // where the neighbours sit
            for px in [-x + 0.4, -0.8] { a.cube([px, 0.0, 0.2], [px + 0.07, 0.42, 0.45], DARK); }
            g.cube([0.45, h - 0.58, 0.35], [0.85, h - 0.5, 0.6], LAMP);
            name(&mut g, 3.6, h - 0.3, 1.16);
            a.cube([-1.9, h - 0.32, 1.08], [1.9, h + 0.34, 1.15], DARK);
        }
        _ => {
            let (back, window, cloth) = match (s.kind, s.n) { (Kind::Barber, _) => (CREAM, CHAIRS, None), (Kind::Clothes, n) => ([STONE, BRICK, CREAM, DARK][n % 4], CLOTHES, Some(n % 2)), (_, 0 | 1) => (WOOD, BREAD, Some(s.n)), (_, 2) => (STONE, WASH, None), (_, 3) => (CREAM, FLOWERS, Some(1)), _ => (DARK, CLOTHES, Some(0)) };
            a.cube([-x, 0.0, -d], [x, h, 0.0], back);
            a.cube([-x - 0.06, 0.0, -d], [x + 0.06, 0.32, 0.08], DARK);
            a.cube([-x - 0.12, h - 0.06, -d], [x + 0.12, h + 0.08, 0.16], DARK);
            let edge = if s.kind == Kind::Barber { 0.75 } else { 1.35 };
            g.face([-x + 0.25, 0.42], [edge - 0.15, 2.5], 0.02, window);
            for (p, q) in [([-x + 0.17, 0.34], [edge - 0.07, 0.44]), ([-x + 0.17, 2.48], [edge - 0.07, 2.58])] { a.cube([p[0], p[1], 0.0], [q[0], q[1], 0.1], DARK); }
            for px in [-x + 0.17, edge - 0.17] { a.cube([px, 0.44, 0.0], [px + 0.1, 2.48, 0.1], DARK); }
            g.face([edge + 0.2, 0.05], [edge + 1.45, 2.45], 0.03, DOOR);
            a.cube([edge + 0.05, 0.0, 0.5], [edge + 1.6, 0.05, 1.0], DARK); // a mat
            let out = if s.kind == Kind::Firm && s.n == 2 { 1.5 } else { 0.1 }; // there is a balcony above the car wash
            a.cube([-2.5, h - 1.0, 0.0], [2.5, h - 0.1, out], DARK);
            name(&mut g, 4.8, h - 0.96, out + 0.01);
            if let Some(c) = cloth { a.cloth([-x + 0.1, edge], [2.68, 0.02], [2.4, 0.75], STRIPES[c]); }
            for k in 0..3 { let px = -1.6 + k as f32 * 1.6; a.cube([px - 0.02, h + 0.02, 0.0], [px + 0.02, h + 0.06, 0.5], DARK); g.cube([px - 0.1, h - 0.04, 0.42], [px + 0.1, h + 0.03, 0.56], LAMP); }
            if s.kind == Kind::Barber { // the turning post of barbers
                a.cube([-x + 0.02, 1.2, 0.1], [-x + 0.18, 1.28, 0.3], DARK);
                g.quad([Vec3::new(-x + 0.02, 1.28, 0.31), Vec3::new(-x + 0.18, 1.28, 0.31), Vec3::new(-x + 0.18, 2.1, 0.31), Vec3::new(-x + 0.02, 2.1, 0.31)], [0.0, 1952.0, 60.0, 96.0]);
                a.cube([-x + 0.02, 1.28, 0.1], [-x + 0.18, 2.1, 0.3], CREAM);
                a.cube([-x + 0.02, 2.1, 0.1], [-x + 0.18, 2.18, 0.3], DARK);
            }
        }
    }
    [a, g]
}

/// Whose sign stands there
#[derive(Component)]
pub struct Front;

pub fn spawn(commands: &mut Commands, meshes: &mut Assets<Mesh>, images: &mut Assets<Image>, store: &mut Assets<Solid>) {
    let all = images.add(picture(include_bytes!("../../../../assets/places.webp")));
    let paint = store.add(solid(StandardMaterial { base_color_texture: Some(all.clone()), perceptual_roughness: 0.8, ..default() }));
    let glow = store.add(solid(StandardMaterial { base_color_texture: Some(all.clone()), emissive: LinearRgba::gray(0.4 * EXPOSURE), emissive_texture: Some(all), perceptual_roughness: 0.6, ..default() }));
    for (i, s) in ALL.iter().enumerate() {
        let [a, g] = build(i, s);
        let at = Transform::from_xyz(s.x as f32, 0.0, s.z as f32).with_rotation(Quat::from_rotation_y(s.heading as f32));
        commands.spawn((Front, Mesh3d(meshes.add(a.mesh())), MeshMaterial3d(paint.clone()), at, VisibilityRange::abrupt(0.0, 420.0)));
        commands.spawn((Front, Mesh3d(meshes.add(g.mesh())), MeshMaterial3d(glow.clone()), at, VisibilityRange::abrupt(0.0, 420.0), NotShadowCaster));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fronts_are_light_and_end_inside_the_picture() {
        let mut all = 0;
        for (i, s) in ALL.iter().enumerate() {
            for p in build(i, s) { assert!(!p.index.is_empty() && p.uv.iter().flatten().all(|v| (0.0..=1.0).contains(v)), "{}", s.name); let n = p.index.len() / 3; assert!(n < 500, "{}: {n} triangles", s.name); all += n; }
        }
        println!("{all} triangles in {} meshes", ALL.len() * 2);
    }
}
