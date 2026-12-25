//! What is seen of the bank. bank.json holds every surface, bank.webp their picture and colours, both made by windows/tools/bank.py and shared with the site.

use super::spot::{AT, NAME};
use crate::look::{EXPOSURE, Solid, light_of, lit, picture, solid};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use serde::Deserialize;
use shared::vault::{DEEP, Vault};
use std::collections::HashMap;

#[derive(Deserialize)]
struct Sheet { paint: Vec<f32>, glow: Vec<f32> }
#[derive(Deserialize)]
pub struct Plan { rects: Vec<[f32; 4]>, parts: HashMap<String, Sheet>, boxes: Vec<[f64; 5]>, pub bundles: Vec<[f64; 3]> }
pub fn plan() -> Plan { serde_json::from_slice(include_bytes!("../../../../assets/bank.json")).expect("the plan of the bank") }

/// Where the round door turns: side, ahead
const HINGE: [f32; 2] = [8.0, -19.0];
/// The walls behind the door of the house
pub fn vault(p: &Plan) -> Vault {
    let tall = |w: &[f64; 5]| [w[0], w[1], w[2], w[3], if w[4] == 0.0 { 99.0 } else { w[4] }];
    Vault::new([AT.x, AT.z], AT.heading, p.boxes.iter().map(tall).collect(), [[6.0, 8.0, -19.6, -18.7, 99.0], [7.9, 8.5, -19.0, -16.9, 99.0]], [5.0, 3.2], -15.0)
}

/// Seventeen numbers for each surface: four corners in centimetres from the lower left one on, its place in the picture, and how light each corner is in percent
fn mesh(list: &[f32], rects: &[[f32; 4]]) -> Option<Mesh> {
    if list.is_empty() { return None; }
    let (mut p, mut n, mut uv, mut c, mut ix) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for q in list.as_chunks::<17>().0 {
        let at: [Vec3; 4] = std::array::from_fn(|k| Vec3::new(q[k * 3], q[k * 3 + 1], q[k * 3 + 2]) / 100.0);
        let up = [(1, 0, 3, 0), (1, 0, 2, 0), (2, 1, 3, 1)].iter().map(|(a, b, c, d)| (at[*a] - at[*b]).cross(at[*c] - at[*d])).find(|v| v.length_squared() > 1e-8).unwrap_or(Vec3::Y).normalize();
        let [x, y, w, h] = rects[q[12] as usize];
        let from = p.len() as u32;
        for (k, [u, v]) in [[x + 1.0, y + h - 1.0], [x + w - 1.0, y + h - 1.0], [x + w - 1.0, y + 1.0], [x + 1.0, y + 1.0]].into_iter().enumerate() {
            let s = (q[13 + k] / 100.0).powi(2);
            p.push(at[k].to_array()); n.push(up.to_array()); uv.push([u / 1024.0, v / 768.0]); c.push([s, s, s, 1.0]);
        }
        ix.extend([0, 1, 2, 0, 2, 3].map(|k| from + k));
    }
    Some(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, n).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, c).with_inserted_indices(Indices::U32(ix)))
}

/// What moves or is not always there below the city
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Part { Hall, Door, Drill, Bundle(usize) }
/// The round door, a little further open with `wide` from 0 to 1, and the drill that eats its way into it
pub fn door(wide: f32) -> Transform { Transform::from_xyz(HINGE[0], 0.0, HINGE[1]).with_rotation(Quat::from_rotation_y(-1.52 * wide * wide * (3.0 - 2.0 * wide))) }
pub fn drill(k: f32) -> Transform { Transform::from_xyz(7.0, 0.0, HINGE[1] - 0.16 * k) }

/// Light of the hall for everything that is not painted light: lamps above, stone below, green and brown around
#[derive(Resource)]
pub struct Shine(pub EnvironmentMapLight);
#[derive(Resource)]
pub struct Making(Task<[Image; 2]>);
fn around(v: Vec3) -> Vec3 {
    let wall = Vec3::new(0.62, 0.57, 0.48).lerp(Vec3::new(0.22, 0.24, 0.2), (0.25 - v.y * 2.0).clamp(0.0, 1.0));
    if v.y > 0.0 { wall.lerp(Vec3::new(1.55, 1.46, 1.28), (v.y * 1.6).min(1.0)) } else { wall.lerp(Vec3::new(0.52, 0.47, 0.4), (-v.y * 1.8).min(1.0)) }
}
pub fn begin(mut commands: Commands) { commands.insert_resource(Making(AsyncComputeTaskPool::get().spawn(async { light_of(32, 32, &around) }))); }
pub fn made(mut commands: Commands, mut task: ResMut<Making>, mut images: ResMut<Assets<Image>>) {
    let Some(l) = block_on(poll_once(&mut task.0)) else { return };
    commands.insert_resource(Shine(lit(&mut images, l, 1.0)));
    commands.remove_resource::<Making>();
}

/// The house in the street, and all that waits below, unseen until somebody comes in
pub fn spawn(commands: &mut Commands, plan: &Plan, meshes: &mut Assets<Mesh>, images: &mut Assets<Image>, store: &mut Assets<Solid>) {
    let all = images.add(picture(include_bytes!("../../../../assets/bank.webp")));
    let paint = store.add(solid(StandardMaterial { base_color_texture: Some(all.clone()), perceptual_roughness: 0.6, ..default() }));
    let glow = store.add(solid(StandardMaterial { base_color_texture: Some(all.clone()), emissive: LinearRgba::gray(0.55 * EXPOSURE), emissive_texture: Some(all), perceptual_roughness: 0.6, ..default() }));
    let mut put = |commands: &mut Commands, name: &str, root: Entity, street: bool| {
        let s = &plan.parts[name];
        for (list, look, shines) in [(&s.paint, &paint, false), (&s.glow, &glow, true)] {
            let Some(m) = mesh(list, &plan.rects) else { continue };
            let mut e = commands.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(look.clone()), Transform::default(), ChildOf(root)));
            if street { e.insert(VisibilityRange::abrupt(0.0, 420.0)); }
            if shines || !street { e.insert(NotShadowCaster); }
        }
    };
    let at = |y: f32| Transform::from_xyz(AT.x as f32, y, AT.z as f32).with_rotation(Quat::from_rotation_y(AT.heading as f32));
    let front = commands.spawn((Name::new(NAME), at(0.0), Visibility::default())).id();
    put(commands, "front", front, true);
    let hall = commands.spawn((Part::Hall, at(DEEP as f32), Visibility::Hidden)).id();
    put(commands, "hall", hall, false);
    for (name, part, t) in [("door", Part::Door, door(0.0)), ("drill", Part::Drill, drill(0.0))] { let e = commands.spawn((part, t, Visibility::Inherited, ChildOf(hall))).id(); put(commands, name, e, false); }
    let bundle = meshes.add(mesh(&plan.parts["bundle"].paint, &plan.rects).unwrap());
    for (i, b) in plan.bundles.iter().enumerate() {
        let t = Transform::from_xyz(b[0] as f32, b[1] as f32, b[2] as f32).with_rotation(Quat::from_rotation_y(if b[2] < -27.4 { 0.0 } else { std::f32::consts::FRAC_PI_2 }));
        commands.spawn((Part::Bundle(i), t, Visibility::Inherited, Mesh3d(bundle.clone()), MeshMaterial3d(paint.clone()), NotShadowCaster, ChildOf(hall)));
    }
}

#[cfg(test)]
mod tests {
    use super::super::spot::{CLERKS, ENTRY, GUARDS, GUESTS, INSIDE, SAFE, WAY};
    use super::*;

    #[test]
    fn the_plan_is_light_and_everybody_has_room() {
        let p = plan();
        for (name, s) in &p.parts { for l in [&s.paint, &s.glow] { assert!(l.len() % 17 == 0 && l.len() / 17 < 2500, "{name}"); if let Some(m) = mesh(l, &p.rects) { assert!(m.count_vertices() > 0); } } }
        assert_eq!(p.bundles.len(), super::super::course::MOST);
        let mut v = vault(&p);
        let free = |v: &Vault, [side, ahead]: [f64; 2], r: f64| { let [x, z] = v.point(side, ahead); v.has(x, z, DEEP) && v.collide(x, z, r, DEEP + 0.9).is_none() };
        for q in CLERKS.iter().chain(&GUARDS).chain(&GUESTS) { assert!(free(&v, [q.1, q.2], 0.27), "{} stands in a wall", q.0); }
        for q in ENTRY.iter().chain([&INSIDE, &SAFE]) { assert!(free(&v, *q, 0.27), "{q:?}"); }
        // the way to the vault is free once its door is open, and not before
        let way = |v: &Vault| { let mut from = INSIDE; let mut ok = true; for to in &WAY { for i in 0..=20 { let k = i as f64 / 20.0; ok &= free(v, [from[0] + (to[0] - from[0]) * k, from[1] + (to[1] - from[1]) * k], 0.27); } from = *to; } ok };
        assert!(!way(&v));
        v.open = true;
        assert!(way(&v));
        let walk = |from: [f64; 2], to: [f64; 2]| v.walks(v.point(from[0], from[1]), v.point(to[0], to[1]));
        assert!(walk(INSIDE, WAY[0]) && walk(WAY[0], WAY[1]) && !walk(INSIDE, SAFE), "nobody hangs on the corner of the counter");
        for b in &p.bundles { assert!((0..40).any(|i| { let a = i as f64 * 0.157; free(&v, [b[0] + a.sin(), b[2] + a.cos()], 0.27) }), "nobody reaches {b:?}"); }
    }
}
