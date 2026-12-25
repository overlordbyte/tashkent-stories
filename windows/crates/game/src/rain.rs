//! Drops of rain in front of the camera. How hard it rains stands in `Day`; the wet street is in city.wesl, the sound in radio's neighbour `street.rs`.

use crate::city::{Eye, Town};
use crate::day::Day;
use crate::look::{Level, Quality};
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::*;
use bevy::shader::ShaderRef;
use shared::physics::World as _;

#[derive(Clone, ShaderType, Default)]
struct Numbers { at: Vec4, speed: Vec4, colour: Vec4 }
#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct RainMaterial { #[uniform(0)] rain: Numbers }
impl Material for RainMaterial {
    fn vertex_shader() -> ShaderRef { "embedded://toshkent/rain.wesl".into() }
    fn fragment_shader() -> ShaderRef { "embedded://toshkent/rain.wesl".into() }
    fn alpha_mode(&self) -> AlphaMode { AlphaMode::Blend }
    fn enable_prepass() -> bool { false }
    fn enable_shadows() -> bool { false }
    fn specialize(_: &bevy::pbr::MaterialPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: bevy::pbr::MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> { d.primitive.cull_mode = None; Ok(()) }
}

#[derive(Component)]
struct Drops;

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut store: ResMut<Assets<RainMaterial>>) {
    let mut dice = crate::people::Dice::new(77);
    let (mut places, mut uv, mut index) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..2200u32 {
        let p = [dice.roll(), dice.roll(), dice.roll()];
        for q in [[0.0f32, -1.0f32], [0.0, 1.0], [1.0, 1.0], [1.0, -1.0]] { places.push(p); uv.push(q); }
        index.extend([0, 1, 2, 0, 2, 3].map(|k| i * 4 + k));
    }
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv).with_inserted_indices(Indices::U32(index));
    commands.spawn((Drops, Mesh3d(meshes.add(mesh)), MeshMaterial3d(store.add(RainMaterial { rain: default() })), Transform::default(), NoFrustumCulling, NotShadowCaster, NotShadowReceiver));
}

/// `dry`: 1 with a roof over the eye
fn fall(time: Res<Time>, day: Res<Day>, eye: Res<Eye>, quality: Res<Quality>, town: Option<Res<Town>>, mut drops: Query<(&mut Visibility, &MeshMaterial3d<RainMaterial>), With<Drops>>, mut store: ResMut<Assets<RainMaterial>>, mut was: Local<(Vec3, Vec3, f32)>) {
    let Ok((mut seen, m)) = drops.single_mut() else { return };
    let (dt, at) = (time.delta_secs(), eye.0);
    let (before, mut speed, t) = *was;
    if dt > 0.0 { let v = (at - before) / dt; speed += (if v.length() > 90.0 { Vec3::ZERO } else { v } - speed) * (1.0 - (-dt * 8.0).exp()); }
    *was = (at, speed, (t + dt) % 600.0);
    // under a bridge it is dry
    let roof = town.is_some_and(|t| t.city.height_at(at.x as f64, at.z as f64, 40.0) as f32 > at.y + 1.0);
    let on = day.rain > 0.02 && at.y > -0.6 && !roof;
    let to = if on || t == 0.0 { Visibility::Inherited } else { Visibility::Hidden };
    if *seen != to { *seen = to; }
    if !on { return; }
    let l = &day.light;
    if let Some(mut m) = store.get_mut(&m.0) {
        let c = l.low * 0.7 + Vec3::splat(0.32 + (0.13 - 0.32) * l.night) + Vec3::new(0.10, 0.07, 0.04) * day.lamps;
        m.rain = Numbers { at: at.extend(was.2), speed: speed.extend(day.rain * if quality.0 == Level::Low { 0.4 } else { 1.0 }), colour: c.extend(0.42) };
    }
}

pub struct RainPlugin;
impl Plugin for RainPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "rain.wesl");
        app.add_plugins(MaterialPlugin::<RainMaterial>::default()).add_systems(Startup, setup).add_systems(Update, fall.after(crate::view::Chased));
    }
}
