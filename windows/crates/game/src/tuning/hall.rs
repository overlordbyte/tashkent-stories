//! The garage itself, after `room.js` of the browser game: the building in the street, and the hall where a car stands under the lights.
//! The hall lies far under the city and exists only while somebody is in it.

use super::places::{Place, SIZE};
use crate::look::{EXPOSURE, Solid, light_of, lit, picture, solid};
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use std::f32::consts::{PI, TAU};

/// Width, depth, height
pub const HALL: Vec3 = Vec3::new(17.0, 15.0, 4.6);
/// So deep that nothing of the city is seen from it
pub const DEEP: f32 = -1500.0;
/// The browser game shows its hall a little brighter than its streets
const LIGHT: f32 = 0.92 / 0.8;

fn rgb(c: u32) -> Color { super::dress::rgb(c) }
fn light(c: u32) -> Vec3 { rgb(c).to_linear().to_vec3() }

/// Shapes with the same look become one, so that the hall takes few drawing commands
struct Piles(Vec<(Handle<Solid>, Option<Mesh>, bool)>);
impl Piles {
    fn new(&mut self, m: Handle<Solid>, shadow: bool) -> usize { self.0.push((m, None, shadow)); self.0.len() - 1 }
    fn add(&mut self, k: usize, m: impl Into<Mesh>, t: Transform) {
        let m = m.into().transformed_by(t);
        match &mut self.0[k].1 { Some(all) => all.merge(&m).expect("shapes of one kind"), one => *one = Some(m) }
    }
    fn cube(&mut self, k: usize, size: [f32; 3], at: [f32; 3], turn: f32) { self.add(k, Cuboid::from_size(size.into()), Transform::from_translation(at.into()).with_rotation(Quat::from_rotation_y(turn))); }
    /// Upright, looking to +z before it is turned
    fn wall(&mut self, k: usize, w: f32, h: f32, at: [f32; 3], turn: f32) { self.add(k, Rectangle::new(w, h), Transform::from_translation(at.into()).with_rotation(Quat::from_rotation_y(turn))); }
    fn floor(&mut self, k: usize, w: f32, d: f32, at: [f32; 3], turn: f32) { self.add(k, Rectangle::new(w, d), Transform::from_translation(at.into()).with_rotation(Quat::from_rotation_y(turn) * Quat::from_rotation_x(-PI / 2.0))); }
    fn spawn(self, commands: &mut Commands, root: Entity, meshes: &mut Assets<Mesh>) {
        for (m, mesh, shadow) in self.0 {
            let Some(mesh) = mesh else { continue };
            let mut e = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(m), Transform::default(), ChildOf(root)));
            if !shadow { e.insert(NotShadowCaster); }
        }
    }
}

/// Pictures and lights that stay once they have been made
#[derive(Resource)]
pub struct Decor { floor: Handle<Image>, bay: Handle<Image>, panel: Handle<Image>, frieze: Handle<Image>, name: Handle<Image>, shade: Handle<Image>, pub mirror: EnvironmentMapLight }

fn lamps() -> impl Iterator<Item = Vec2> { (-1..=1).flat_map(|i| (-1..=1).map(move |j| Vec2::new(i as f32 * 2.08, j as f32 * 2.4 + if i != 0 { 1.2 } else { 0.0 }))) }
const HEX: f32 = 1.32;

/// What the paint sees in every direction: the lamps, the frieze, the strips along the floor
fn around(v: Vec3) -> Vec3 {
    let eye = Vec3::new(0.0, 0.95, 0.0);
    let (w, d) = (HALL.x / 2.0, HALL.y / 2.0);
    let far = |v: f32, lo: f32, hi: f32| if v > 1e-5 { hi / v } else if v < -1e-5 { lo / v } else { f32::MAX };
    let (tx, ty, tz) = (far(v.x, -w, w), far(v.y, -eye.y, HALL.z - eye.y), far(v.z, -d, d));
    let t = tx.min(ty).min(tz);
    let p = eye + v * t;
    let c = if t == ty && v.y > 0.0 {
        let q = p.xz();
        let near = lamps().map(|c| { // to the closest side of a hexagon
            let o = q - c;
            let a = (o.y.atan2(o.x).rem_euclid(TAU / 6.0)) - TAU / 12.0;
            (o.length() * a.cos() - HEX * 0.866).abs()
        }).fold(f32::MAX, f32::min);
        if near < 0.075 { light(0xfff4e0) * 14.0 } else { light(0x101114) * 0.6 }
    } else if t == ty { light(0x56585c) * 0.55 }
    else if (p.y - (HALL.z - 0.75)).abs() < 0.3 { light(0x2fb2bd) * 1.4 }
    else if p.y < 0.14 { light(0xffb547) * 5.0 }
    else if t == tx && (p.z - 3.6 * v.x.signum()).abs() < 0.5 && (0.85..3.05).contains(&p.y) { Vec3::splat(2.4) }
    else { light(0x24262b) * 0.5 };
    // the light that the browser game adds from above and below
    let fill = light(0x3b3d44).lerp(light(0xfff4e2), v.y * 0.5 + 0.5) * 0.9 / 0.85 / PI;
    (c + fill) * LIGHT * 0.85
}

/// Made beside the game while the city loads
#[derive(Resource)]
pub struct Making(Task<([Image; 6], [Image; 2])>);
pub fn begin(mut commands: Commands) {
    commands.insert_resource(Making(AsyncComputeTaskPool::get().spawn(async {
        let (w, h) = (64u32, 64u32); // the darkness under a car
        let data = (0..w * h).flat_map(|i| {
            let e = |v: u32| (1.0 - ((v as f32 + 0.5) / 32.0 - 1.0).abs()).clamp(0.0, 1.0);
            let s = |v: f32| { let v = (v * 3.0).min(1.0); v * v * (3.0 - 2.0 * v) };
            [0, 0, 0, (s(e(i % w)) * s(e(i / w) * 1.7) * 225.0) as u8]
        }).collect();
        let mut shade = Image::new(Extent3d { width: w, height: h, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
        shade.sampler = ImageSampler::linear();
        ([picture(include_bytes!("../../../../assets/garage/floor.webp")), picture(include_bytes!("../../../../assets/garage/bay.webp")), picture(include_bytes!("../../../../assets/garage/panel.webp")), picture(include_bytes!("../../../../assets/garage/frieze.webp")), picture(include_bytes!("../../../../assets/garage/name.webp")), shade], light_of(128, 384, &around))
    })));
}
pub fn made(mut commands: Commands, mut task: ResMut<Making>, mut images: ResMut<Assets<Image>>) {
    let Some((all, light)) = block_on(poll_once(&mut task.0)) else { return };
    let [floor, bay, panel, frieze, name, shade] = all.map(|i| images.add(i));
    commands.insert_resource(Decor { floor, bay, panel, frieze, name, shade, mirror: lit(&mut images, light, 1.0) });
    commands.remove_resource::<Making>();
}

/// How large the hall is for a car of that length: a bus needs a larger one
pub fn stretch(length: f32) -> f32 { (length / 5.8).clamp(1.0, 2.2) }

/// The hall and what stands in it; its middle is at `at`. The dark patch under the car is a part of its own
pub fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, store: &mut Assets<Solid>, decor: &Decor, at: Vec3, shadows: bool) -> (Entity, Entity) {
    let root = commands.spawn((Transform::from_translation(at), Visibility::default())).id();
    let Vec3 { x: w, y: d, z: h } = HALL;
    let mut piles = Piles(Vec::new());
    let plain = StandardMaterial::default;
    let mut look = |m: StandardMaterial| store.add(solid(m));
    let repeat = |x: f32, y: f32| bevy::math::Affine2::from_scale(Vec2::new(x, y));
    let paint = |c: u32, metallic: f32, perceptual_roughness: f32| StandardMaterial { base_color: rgb(c), metallic, perceptual_roughness, ..plain() };
    let glow = |c: Vec3| StandardMaterial { base_color: LinearRgba::from_vec3(c * EXPOSURE * LIGHT).into(), unlit: true, fog_enabled: false, ..plain() };

    let floor = piles.new(look(StandardMaterial { base_color_texture: Some(decor.floor.clone()), uv_transform: repeat(1.4, 1.2), perceptual_roughness: 0.34, metallic: 0.05, ..plain() }), false);
    piles.floor(floor, w, d, [0.0; 3], 0.0);
    let bay = piles.new(look(StandardMaterial { base_color_texture: Some(decor.bay.clone()), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.7, depth_bias: 10.0, ..plain() }), false);
    piles.floor(bay, 3.5, 7.0, [0.0, 0.004, 0.0], 0.0);
    let wall = piles.new(look(StandardMaterial { base_color_texture: Some(decor.panel.clone()), uv_transform: repeat(3.0, 1.0), perceptual_roughness: 0.62, metallic: 0.25, ..plain() }), false);
    let frieze = piles.new(look(StandardMaterial { base_color_texture: Some(decor.frieze.clone()), ..glow(light(0x8a8a8a)) }), false);
    let name = piles.new(look(StandardMaterial { base_color_texture: Some(decor.name.clone()), alpha_mode: AlphaMode::Blend, ..glow(Vec3::ONE) }), false);
    for (x, z, turn, l) in [(0.0, -d / 2.0, 0.0, w), (0.0, d / 2.0, PI, w), (-w / 2.0, 0.0, PI / 2.0, d), (w / 2.0, 0.0, -PI / 2.0, d)] {
        piles.wall(wall, l, h, [x, h / 2.0, z], turn);
        let q = 1.0 - 0.02 / (l / 2.0);
        piles.wall(frieze, l, 0.62, [x * q, h - 0.75, z * q], turn);
        if x == 0.0 { piles.wall(name, 5.6, 1.4, [0.0, 2.45, z * 0.993], turn); }
    }
    let roof = piles.new(look(paint(0x101114, 0.0, 0.95)), false);
    piles.add(roof, Rectangle::new(w, d), Transform::from_xyz(0.0, h, 0.0).with_rotation(Quat::from_rotation_x(PI / 2.0)));
    let beam = piles.new(look(paint(0x1b1d21, 0.0, 0.8)), false);
    for i in -3..=3 { piles.cube(beam, [0.14, 0.24, d], [i as f32 * 2.4, h - 0.13, 0.0], 0.0); }

    // long lamps in hexagons: they are what shines in the paint
    let tube = piles.new(look(glow(light(0xfff6e6) * 3.2)), false);
    for c in lamps() { for i in 0..6 {
        let [a, b] = [i, i + 1].map(|k| c + Vec2::from_angle(k as f32 / 6.0 * TAU) * HEX);
        let (m, v) = ((a + b) / 2.0, b - a);
        piles.cube(tube, [v.length() - 0.06, 0.05, 0.07], [m.x, h - 0.32, m.y], -v.y.atan2(v.x));
    } }
    let strip = piles.new(look(glow(light(0xffb547) * 1.9)), false);
    for s in [-1.0, 1.0] { piles.cube(strip, [0.05, 0.05, d - 0.4], [s * (w / 2.0 - 0.06), 0.1, 0.0], 0.0); piles.cube(strip, [w - 0.4, 0.05, 0.05], [0.0, 0.1, s * (d / 2.0 - 0.06)], 0.0); }

    // tool chests, a bench, tyres and barrels along the walls
    let [red, steel, dark, rubber, wood, blue] = [paint(0x9c1d1d, 0.35, 0.38), paint(0x9aa0a8, 0.85, 0.35), paint(0x1a1b1e, 0.0, 0.75), paint(0x0d0d0e, 0.0, 0.92), paint(0x6b4527, 0.0, 0.65), paint(0x1b4f8f, 0.4, 0.45)].map(|m| piles.new(look(m), true));
    for (x, z, turn) in [(-w / 2.0 + 0.42, -3.4, PI / 2.0), (-w / 2.0 + 0.42, -1.9, PI / 2.0), (w / 2.0 - 0.42, 2.4, -PI / 2.0)] {
        let s = f32::sin(turn);
        piles.cube(red, [1.3, 1.05, 0.62], [x, 0.62, z], turn);
        piles.cube(dark, [1.34, 0.05, 0.66], [x, 1.17, z], turn);
        for i in 0..5 { piles.cube(steel, [1.12, 0.02, 0.02], [x + s * 0.325, 0.28 + i as f32 * 0.19, z], turn); }
    }
    piles.cube(wood, [3.2, 0.08, 0.8], [w / 2.0 - 0.5, 0.95, -2.6], -PI / 2.0);
    for z in [-4.0, -1.2] { piles.cube(steel, [0.08, 0.92, 0.7], [w / 2.0 - 0.5, 0.46, z], -PI / 2.0); }
    piles.cube(steel, [0.5, 0.34, 0.4], [w / 2.0 - 0.55, 1.16, -3.4], 0.0);
    piles.cube(red, [0.3, 0.18, 0.26], [w / 2.0 - 0.5, 1.08, -2.2], 0.4);
    let ring = Torus { minor_radius: 0.1, major_radius: 0.25 }.mesh().minor_resolution(10).major_resolution(22).build();
    for (x, z, n) in [(-6.9, 5.9, 5), (-6.15, 6.3, 3), (6.8, -6.3, 4), (6.0, 6.4, 2)] { for i in 0..n { let o = f32::sin(i as f32 * 7.3 + x) * 0.03; piles.add(rubber, ring.clone(), Transform::from_xyz(x + o, 0.11 + i as f32 * 0.205, z - o)); } }
    for k in 0..2 {
        let y = k as f32 * 0.95;
        piles.cube(steel, [0.06, 0.06, 3.4], [-w / 2.0 + 0.35, 1.1 + y, 2.2], 0.0);
        for i in 0..6 { piles.add(rubber, ring.clone(), Transform::from_xyz(-w / 2.0 + 0.35, 1.43 + y, 0.78 + i as f32 * 0.57).with_rotation(Quat::from_rotation_x(PI / 2.0))); }
    }
    for (x, z, m) in [(2.6, -6.6, red), (3.1, -6.7, blue)] { piles.add(m, Cylinder::new(0.29, 0.88), Transform::from_xyz(x, 0.44, z)); }
    piles.spawn(commands, root, meshes);

    // soft light from above, a warm and a cool edge
    let all = 4.0 * PI * LIGHT;
    commands.spawn((Lamp(130.0 * all, 14.0), SpotLight { color: rgb(0xfff1dc), intensity: 130.0 * all, range: 14.0, outer_angle: 0.85, inner_angle: 0.1, radius: 0.0, shadow_maps_enabled: shadows, ..default() }, Transform::from_xyz(1.4, 4.2, 2.6).looking_at(Vec3::Y * 0.4, Vec3::Y), ChildOf(root)));
    for (c, k, at) in [(0xffa63f, 16.0, Vec3::new(-5.4, 1.5, -3.4)), (0x48c7e8, 14.0, Vec3::new(5.6, 1.9, -4.2))] { commands.spawn((Lamp(k * all, 12.0), PointLight { color: rgb(c), intensity: k * all, range: 12.0, ..default() }, Transform::from_translation(at), ChildOf(root))); }
    let patch = commands.spawn((Mesh3d(meshes.add(Rectangle::new(1.0, 1.0).mesh().build().rotated_by(Quat::from_rotation_x(-PI / 2.0)))), MeshMaterial3d(look(StandardMaterial { base_color_texture: Some(decor.shade.clone()), alpha_mode: AlphaMode::Blend, unlit: true, fog_enabled: false, depth_bias: 20.0, ..plain() })), NotShadowCaster, NotShadowReceiver, Visibility::Hidden, Transform::from_translation(at + Vec3::Y * 0.009))).id();
    (root, patch)
}

/// Brightness and reach in a hall of the usual size
#[derive(Component)]
pub struct Lamp(f32, f32);
pub fn resize(k: f32, root: &mut Transform, spots: &mut Query<(&Lamp, Option<&mut SpotLight>, Option<&mut PointLight>)>) {
    let to = Vec3::new(k, 1.0 + (k - 1.0) * 0.6, k);
    if root.scale == to { return; }
    root.scale = to;
    for (l, s, p) in spots {
        let (i, r) = (l.0 * k.powf(1.6), l.1 * k);
        if let Some(mut s) = s { (s.intensity, s.range) = (i, r); }
        if let Some(mut p) = p { (p.intensity, p.range) = (i, r); }
    }
}

/// The buildings in the street
pub fn fronts(commands: &mut Commands, meshes: &mut Assets<Mesh>, images: &mut Assets<Image>, store: &mut Assets<Solid>, places: impl Iterator<Item = (Place, f64)>) {
    let [w, d, h] = SIZE.map(|v| v as f32);
    let [brick, door, board] = [&include_bytes!("../../../../assets/garage/brick.webp")[..], include_bytes!("../../../../assets/garage/door.webp"), include_bytes!("../../../../assets/garage/board.webp")].map(|b| images.add(picture(b)));
    let plain = StandardMaterial::default;
    let mut look = |m: StandardMaterial| store.add(solid(m));
    let bricks = |x: f32| StandardMaterial { base_color_texture: Some(brick.clone()), uv_transform: bevy::math::Affine2::from_scale(Vec2::new(x, 1.6)), perceptual_roughness: 0.85, ..plain() };
    let mut p = Piles(Vec::new());
    let (wall, flank) = (p.new(look(bricks(3.0)), true), p.new(look(bricks(2.6)), true));
    let grey = p.new(look(StandardMaterial { base_color: rgb(0x3a3d42), perceptual_roughness: 0.8, ..plain() }), true);
    let roll = p.new(look(StandardMaterial { base_color_texture: Some(door), metallic: 0.4, perceptual_roughness: 0.5, ..plain() }), false);
    let sign = p.new(look(StandardMaterial { base_color_texture: Some(board.clone()), emissive: LinearRgba::gray(0.55 * EXPOSURE), emissive_texture: Some(board), perceptual_roughness: 0.6, ..plain() }), false);
    let lamp = p.new(look(StandardMaterial { base_color: rgb(0xffe2ad), unlit: true, ..plain() }), false);
    let pad = p.new(look(StandardMaterial { base_color: rgb(0x5c5b59), perceptual_roughness: 0.95, depth_bias: 40.0, ..plain() }), false);
    for (z, turn) in [(0.0, 0.0), (-d, PI)] { p.wall(wall, w, h, [0.0, h / 2.0 - 0.15, z], turn); }
    for s in [-1.0, 1.0] { p.wall(flank, d, h, [s * w / 2.0, h / 2.0 - 0.15, -d / 2.0], s * PI / 2.0); }
    p.cube(grey, [w + 0.3, 0.22, d + 0.3], [0.0, h - 0.08, -d / 2.0], 0.0);
    p.wall(roll, 4.4, 3.1, [0.0, 1.55, 0.03], 0.0);
    p.cube(grey, [4.8, 0.2, 0.18], [0.0, 3.18, 0.05], 0.0);
    for s in [-1.0, 1.0] { p.cube(grey, [0.2, 3.2, 0.18], [s * 2.3, 1.6, 0.05], 0.0); p.cube(lamp, [0.5, 0.07, 0.14], [s * 3.4, 2.75, 0.08], 0.0); }
    p.cube(grey, [6.7, 1.03, 0.12], [0.0, 3.8, 0.05], 0.0);
    p.wall(sign, 6.6, 0.95, [0.0, 3.8, 0.12], 0.0);
    p.floor(pad, 5.0, 4.6, [0.0, 0.03, 2.4], 0.0);
    let parts: Vec<_> = p.0.into_iter().filter_map(|(m, mesh, shadow)| Some((m, meshes.add(mesh?), shadow))).collect();
    for (at, y) in places {
        let root = commands.spawn((Transform::from_xyz(at.x as f32, y as f32, at.z as f32).with_rotation(Quat::from_rotation_y(at.heading as f32)), Visibility::default())).id();
        for (m, mesh, shadow) in &parts {
            let mut e = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(m.clone()), Transform::default(), bevy::camera::visibility::VisibilityRange::abrupt(0.0, 700.0), ChildOf(root)));
            if !shadow { e.insert(NotShadowCaster); }
        }
    }
}
