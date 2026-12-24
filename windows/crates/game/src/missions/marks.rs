//! Marks in the city: a glowing ring on the ground, and a sign that floats above somebody. The small map shows them too.

use crate::city::Town;
use crate::look::{Solid, solid};
use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use shared::physics::World as _;
use std::collections::HashMap;
use std::f32::consts::TAU;

pub const AMBER: u32 = 0xf5b83d;
pub const BLUE: u32 = 0x6fd0d6;
pub const RED: u32 = 0xff6b5e;
pub const WHITE: u32 = 0xffffff;

/// `r` and `h`: the ring, 0 for none; `sign`: height of the sign, 0 for none; `follow`: a car or a person it stays with; `blip`: seen on the small map
#[derive(Component, Clone, Copy)]
pub struct Mark { pub at: Vec2, pub r: f32, pub h: f32, pub sign: f32, pub colour: u32, pub follow: Option<Entity>, pub blip: bool }
impl Mark {
    pub fn ring(at: Vec2, r: f32, h: f32, colour: u32) -> Mark { Mark { at, r, h, sign: 0.0, colour, follow: None, blip: true } }
    pub fn sign(at: Vec2, sign: f32, colour: u32) -> Mark { Mark { at, r: 0.0, h: 0.0, sign, colour, follow: None, blip: true } }
    pub fn on(self, e: Option<Entity>) -> Mark { Mark { follow: e, ..self } }
}
#[derive(Component)]
pub enum Part { Ring, Sign }
#[derive(Resource)]
pub struct Shapes { ring: Handle<Mesh>, sign: Handle<Mesh>, paint: HashMap<(u32, bool), Handle<Solid>> }

pub fn colour(c: u32) -> Color { Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8) }

pub fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    const N: u32 = 40;
    // both sides of the wall, bright at the ground and gone at the top
    let (mut p, mut n, mut c, mut i) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for k in 0..=N {
        let (s, z) = (k as f32 / N as f32 * TAU).sin_cos();
        for (y, a) in [(0.0, 0.8f32), (0.35, 0.36), (1.0, 0.0)] { p.push([s, y, z]); n.push([0.0f32, 1.0, 0.0]); c.push([1.0, 1.0, 1.0, a]); }
        if k < N { for y in 0..2 { let a = k * 3 + y; i.extend([a, a + 1, a + 3, a + 1, a + 4, a + 3]); } }
    }
    let ring = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, n).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, c).with_inserted_indices(bevy::mesh::Indices::U32(i));
    let v = [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z].map(|v| v * 0.24);
    let tip = Vec3::Y * 0.36;
    let (mut p, mut n, mut c) = (Vec::new(), Vec::new(), Vec::new());
    for k in 0..4 { for t in [tip, -tip] {
        let (a, b) = if t.y > 0.0 { (v[(k + 1) % 4], v[k]) } else { (v[k], v[(k + 1) % 4]) };
        let normal = (b - a).cross(t - a).normalize();
        let shade = 0.72 + 0.28 * (normal.y * 0.6 + normal.x * 0.4).clamp(-1.0, 1.0); // its sides differ a little, although it glows
        for q in [a, b, t] { p.push(q.to_array()); n.push(normal.to_array()); c.push([shade, shade, shade, 1.0]); }
    } }
    let sign = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, n).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, c);
    commands.insert_resource(Shapes { ring: meshes.add(ring), sign: meshes.add(sign), paint: default() });
}

/// Puts new marks on the stage and moves all of them
pub fn step(mut commands: Commands, time: Res<Time>, town: Res<Town>, chase: Res<crate::view::Chase>, mut shapes: ResMut<Shapes>, mut store: ResMut<Assets<Solid>>, mut marks: Query<(Entity, &mut Mark, Option<&Children>, &mut Transform), Without<Part>>, mut parts: Query<(&Part, &mut Transform), Without<Mark>>, on: Query<&Transform, (Without<Mark>, Without<Part>)>) {
    let t = time.elapsed_secs();
    for (e, mut m, children, mut place) in &mut marks {
        let base = match m.follow.and_then(|f| on.get(f).ok()) { Some(f) => { m.at = f.translation.xz(); f.translation } None => Vec3::new(m.at.x, town.city.height_at(m.at.x as f64, m.at.y as f64, 0.5) as f32, m.at.y) };
        *place = Transform::from_translation(base).with_scale(Vec3::splat(if chase.scene.is_some() { 0.0 } else { 1.0 })); // not in the picture while somebody talks
        if let Some(list) = children {
            for c in list { if let Ok((p, mut to)) = parts.get_mut(*c) { *to = match p { Part::Ring => Transform::from_xyz(0.0, 0.03, 0.0).with_scale(Vec3::new(m.r, m.h * (0.92 + 0.12 * (t * 3.0).sin()), m.r)), Part::Sign => Transform::from_xyz(0.0, m.sign + (t * 2.4).sin() * 0.07, 0.0).with_rotation(Quat::from_rotation_y(t * 1.8)) }; } }
            continue;
        }
        let Shapes { ring, sign, paint } = &mut *shapes;
        for (part, mesh, on) in [(Part::Ring, ring, m.r > 0.0), (Part::Sign, sign, m.sign > 0.0)] {
            if !on { continue; }
            let clear = matches!(part, Part::Ring);
            let look = paint.entry((m.colour, clear)).or_insert_with(|| store.add(solid(StandardMaterial { base_color: colour(m.colour), unlit: true, fog_enabled: false, double_sided: clear, cull_mode: None, alpha_mode: if clear { AlphaMode::Blend } else { AlphaMode::Opaque }, ..default() })));
            commands.spawn((part, Mesh3d(mesh.clone()), MeshMaterial3d(look.clone()), Transform::default(), NotShadowCaster, NotShadowReceiver, ChildOf(e)));
        }
    }
}
