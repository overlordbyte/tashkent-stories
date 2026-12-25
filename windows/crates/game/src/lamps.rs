//! Street lamps and the lamps of vehicles at night.
//! The light of all street lamps on the ground, on walls, people and cars comes from one small picture seen from above, which moves along with the player:
//! a thousand lamps cost one look into a picture. Only the headlights of the closest cars are real lights.

use crate::car::Ride;
use crate::city::{Eye, Loading, Town};
use crate::day::Day;
use crate::look::{Level, Quality};
use crate::people::{People, hero::Me};
use bevy::asset::{RenderAssetUsages, embedded_asset, uuid_handle};
use bevy::camera::{primitives::Aabb, visibility::{NoFrustumCulling, VisibilityRange}};
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::*;
use bevy::shader::ShaderRef;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};

/// The picture of the light: `SIDE` points of `POINT` metres, going round and round over the city. Each point holds the root of the strength
pub const MAP: Handle<Image> = uuid_handle!("6e1b1c1e-4b0f-4f43-9d5a-7a3c5b1f2d10");
const SIDE: usize = 1024;
const POINT: f32 = 2.0;
/// Height of a lamp, its strength, and how far it reaches
const HIGH: f32 = 9.3;
const POWER: f32 = 46.0;
const REACH: f32 = 30.0;

/// Where the light comes from (x, z, height of the street): a lamp has its head over the road, a tall one has two on each side
fn heads(l: &[f32; 5]) -> impl Iterator<Item = [f32; 3]> {
    let ((s, c), [x, z, _, two, y]) = (l[2].sin_cos(), *l);
    let arms: &[f32] = if two > 0.0 { &[1.9, -1.9] } else { &[2.3] };
    arms.iter().map(move |a| [x + a * c, z - a * s, y])
}

fn paint(lamps: &[[f32; 5]], power: f32) -> Vec<u8> {
    let mut sum = vec![0f32; SIDE * SIDE];
    let n = (REACH / POINT) as i32;
    for h in lamps.iter().flat_map(heads) {
        let (i, j) = ((h[0] / POINT).floor() as i32, (h[1] / POINT).floor() as i32);
        for b in j - n..=j + n { for a in i - n..=i + n {
            let q = ((a as f32 + 0.5) * POINT - h[0]).powi(2) + ((b as f32 + 0.5) * POINT - h[1]).powi(2);
            if q > REACH * REACH { continue; }
            let d = (q + HIGH * HIGH).sqrt();
            sum[b.rem_euclid(SIDE as i32) as usize * SIDE + a.rem_euclid(SIDE as i32) as usize] += POWER * d.powf(-1.6) * HIGH / d * (1.0 - q / (REACH * REACH)).powi(2);
        } }
    }
    sum.into_iter().map(|v| ((v * 0.5 * power).min(1.0).sqrt() * 255.0) as u8).collect()
}

fn picture(data: Vec<u8>) -> Image {
    let mut im = Image::new(Extent3d { width: SIDE as u32, height: SIDE as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::R8Unorm, RenderAssetUsages::RENDER_WORLD);
    im.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: ImageAddressMode::Repeat, address_mode_v: ImageAddressMode::Repeat, ..ImageSamplerDescriptor::linear() });
    im
}

/// The picture is painted anew on another thread when the player has gone far enough, or the lamps grow brighter
#[derive(Default)]
struct Painted { at: Vec2, power: f32, /// how many lamps are in it
    lamps: usize, task: Option<Task<Vec<u8>>> }
fn map(day: Res<Day>, eye: Res<Eye>, town: Option<Res<Town>>, loading: Option<Res<Loading>>, mut images: ResMut<Assets<Image>>, mut p: Local<Painted>) {
    if let Some(t) = &mut p.task { if let Some(d) = block_on(poll_once(t)) { let _ = images.insert(&MAP, picture(d)); p.task = None; } return; }
    let (Some(town), true) = (town, loading.is_some_and(|l| l.done())) else { return };
    let (at, power) = (eye.0.xz(), day.lamps);
    let close = at.distance(p.at) < 90.0;
    if power == p.power && (power == 0.0 || close) && !town.is_changed() || (power - p.power).abs() < 0.03 && power != 0.0 && power != 1.0 && close { return; }
    let near: Vec<_> = town.lamps.values().flatten().filter(|l| Vec2::new(l[0], l[1]).distance(at) < 985.0 && power > 0.0).copied().collect();
    if power == p.power && close && near.len() == p.lamps { return; } // a tile came or went, but far from here
    (p.at, p.power, p.lamps) = (at, power, near.len());
    p.task = Some(AsyncComputeTaskPool::get().spawn(async move { paint(&near, power) }));
}

// ---------- the shine around a lamp

#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct GlowMaterial { #[uniform(0)] glow: Vec4 }
impl Material for GlowMaterial {
    fn vertex_shader() -> ShaderRef { "embedded://toshkent/glow.wesl".into() }
    fn fragment_shader() -> ShaderRef { "embedded://toshkent/glow.wesl".into() }
    fn alpha_mode(&self) -> AlphaMode { AlphaMode::Add }
    fn enable_prepass() -> bool { false }
    fn enable_shadows() -> bool { false }
    fn specialize(_: &bevy::pbr::MaterialPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: bevy::pbr::MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> { d.primitive.cull_mode = None; Ok(()) }
}

/// Points of light as one mesh
#[derive(Default)]
struct Points { places: Vec<[f32; 3]>, uv: Vec<[f32; 2]>, colours: Vec<[f32; 4]>, index: Vec<u32> }
impl Points {
    fn put(&mut self, at: Vec3, colour: [f32; 3], size: f32) {
        let n = self.places.len() as u32;
        for q in [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]] { self.places.push(at.to_array()); self.uv.push(q); self.colours.push([colour[0], colour[1], colour[2], size]); }
        self.index.extend([0, 1, 2, 0, 2, 3].map(|k| n + k));
    }
    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.places).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colours).with_inserted_indices(Indices::U32(self.index))
    }
}

const WARM: [f32; 3] = [1.0, 0.62, 0.30];
#[derive(Resource)]
struct Shine { street: Handle<GlowMaterial>, cars: Handle<Mesh> }
/// Dark by day
#[derive(Component)]
struct Night;
#[derive(Component)]
struct Beam;

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut meshes: ResMut<Assets<Mesh>>, mut store: ResMut<Assets<GlowMaterial>>) {
    let _ = images.insert(&MAP, picture(vec![0; SIDE * SIDE]));
    let street = store.add(GlowMaterial { glow: Vec4::ZERO });
    let mut one = Points::default();
    one.put(Vec3::ZERO, [0.0; 3], 0.0);
    let cars = meshes.add(one.mesh());
    commands.spawn((Mesh3d(cars.clone()), MeshMaterial3d(street.clone()), Transform::default(), NoFrustumCulling, NotShadowCaster, NotShadowReceiver));
    commands.insert_resource(Shine { street, cars });
    // the number of lights never changes, only their places
    for _ in 0..5 { commands.spawn((Beam, SpotLight { color: Color::srgb(1.0, 0.95, 0.86), intensity: 0.0, range: 62.0, radius: 0.1, shadow_maps_enabled: false, inner_angle: 0.16, outer_angle: 0.62, ..default() }, Transform::default())); }
}

/// The lamps of each tile in squares of 600 m; they come and go with it
fn hang(mut commands: Commands, day: Res<Day>, town: Res<Town>, shine: Res<Shine>, mut meshes: ResMut<Assets<Mesh>>, mut here: Local<std::collections::HashMap<usize, Vec<Entity>>>) {
    if !town.is_changed() { return; }
    here.retain(|tile, all| { let stay = town.lamps.contains_key(tile); if !stay { for e in all { commands.entity(*e).despawn(); } } stay });
    let Some((tile, lamps)) = town.lamps.iter().find(|t| !here.contains_key(t.0)) else { return };
    let all = here.entry(*tile).or_default();
    let mut cells: std::collections::HashMap<(i32, i32), Points> = Default::default();
    for l in lamps { for h in heads(l) { cells.entry(((h[0] / 600.0).floor() as i32, (h[1] / 600.0).floor() as i32)).or_default().put(Vec3::new(h[0], h[2] + HIGH - 0.05, h[1]), WARM, 0.95); } }
    for p in cells.into_values() {
        let b = crate::pak::bounds(&p.places);
        let aabb = Aabb { half_extents: b.half_extents + bevy::math::Vec3A::splat(2.0), ..b };
        all.push(commands.spawn((Night, Mesh3d(meshes.add(p.mesh())), aabb, MeshMaterial3d(shine.street.clone()), Transform::default(), if day.lamps > 0.0 { Visibility::Inherited } else { Visibility::Hidden }, NotShadowCaster, NotShadowReceiver, VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(0.0, 2400.0) })).id());
    }
}

fn switch(day: Res<Day>, shine: Res<Shine>, mut store: ResMut<Assets<GlowMaterial>>, mut all: Query<&mut Visibility, With<Night>>, mut was: Local<Vec4>) {
    let now = Vec4::new(day.lamps, day.rain, 0.0, 0.0);
    if now.distance(*was) < 0.01 && (now.x == was.x || now.x != 0.0 && now.x != 1.0) { return; }
    *was = now;
    if let Some(mut m) = store.get_mut(&shine.street) { m.glow = now; }
    let to = if now.x > 0.0 { Visibility::Inherited } else { Visibility::Hidden };
    for mut v in &mut all { if *v != to { *v = to; } }
}

/// Headlights and tail lamps: a shine for all of them, and real light on the road for the closest
fn drive(day: Res<Day>, eye: Res<Eye>, quality: Res<Quality>, me: Option<Res<Me>>, shine: Res<Shine>, cars: Query<(Entity, &Ride)>, mut meshes: ResMut<Assets<Mesh>>, mut beams: Query<(&mut SpotLight, &mut Transform), With<Beam>>, mut dark: Local<bool>) {
    let on = day.lamps;
    if on == 0.0 && *dark { return; }
    *dark = on == 0.0;
    let mut points = Points::default();
    points.put(Vec3::NEG_Y * 50.0, [0.0; 3], 0.0);
    let own = me.and_then(|m| m.rides);
    let mut near = Vec::new();
    for (e, r) in &cars {
        let at = r.vehicle.place.as_vec3();
        let d = at.distance(eye.0);
        if r.rpm <= 0.0 || on == 0.0 || d > 700.0 || at.y < -1.0 { continue; }
        let (size, mid) = (r.cabin.size, r.cabin.mid);
        let front = (size.z * 0.46).clamp(0.55, 0.95);
        let back = (size.z * 0.6).clamp(0.6, 1.1);
        for (y, z, way, colour, big) in [(front, mid + size.y / 2.0, 1.0, [0.95, 0.92, 0.82], 0.62), (back, mid - size.y / 2.0, -1.0, if r.braking { [1.0, 0.06, 0.03] } else { [0.5, 0.02, 0.01] }, 0.36)] {
            for x in if size.x < 1.0 { [0.0, f32::NAN] } else { [size.x * 0.36, -size.x * 0.36] } {
                if x.is_nan() { continue; }
                let p = at + r.turn * Vec3::new(x, y, z);
                let facing = (eye.0 - p).normalize_or_zero().dot(r.turn * Vec3::Z * way);
                if facing > 0.02 { points.put(p, colour.map(|c: f32| c * (0.25 + 0.75 * facing * facing) * (facing * 8.0).min(1.0)), big * (0.6 + 0.4 * facing)); }
            }
        }
        near.push((if own == Some(e) { -1.0 } else { d }, at + r.turn * Vec3::new(0.0, front + 0.1, mid + size.y / 2.0 + 0.05), r.turn, d));
    }
    if let Some(mut m) = meshes.get_mut(&shine.cars) { *m = points.mesh(); }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let most = match quality.0 { Level::Low => 1, Level::Medium => 3, _ => 5 };
    for (i, (mut l, mut t)) in beams.iter_mut().enumerate() {
        let car = near.get(i).filter(|_| i < most);
        let last = near.get(most).map_or(160.0, |n| n.3).min(160.0); // fades before another car takes the light
        l.intensity = car.map_or(0.0, |c| if c.0 < 0.0 { 1.0 } else { ((1.0 - c.3 / last) * 5.0).clamp(0.0, 1.0) } * on * 650.0 * 4.0 * std::f32::consts::PI);
        if let Some(c) = car { *t = Transform::from_translation(c.1).looking_to(c.2 * Vec3::new(0.0, -0.085, 1.0), Vec3::Y); }
    }
}

pub struct LampsPlugin;
impl Plugin for LampsPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "glow.wesl");
        app.add_plugins(MaterialPlugin::<GlowMaterial>::default()).add_systems(Startup, setup)
            .add_systems(Update, (map, hang.run_if(resource_exists::<Town>), switch).chain())
            .add_systems(Update, drive.after(People::After).after(crate::view::Chased));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn light_lies_under_the_head_of_a_lamp() {
        let p = paint(&[[-100.0, 50.0, 0.0, 0.0, 0.0]], 1.0);
        let at = |x: f32, z: f32| p[((z / POINT).floor() as i32).rem_euclid(SIDE as i32) as usize * SIDE + ((x / POINT).floor() as i32).rem_euclid(SIDE as i32) as usize];
        assert!(at(-97.7, 50.0) > 150 && at(-97.7, 62.0) < at(-97.7, 50.0) && at(-60.0, 50.0) == 0);
    }
}
