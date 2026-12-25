//! The dark place right under cars and people, too small and too soft for the shadow maps: without it they seem to float.

use crate::car::Ride;
use crate::city::{Eye, Town};
use crate::people::{Person, body::Mode as Body};
use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use shared::physics::World as _;

const CARS: f32 = 60.0;
const PEOPLE: f32 = 25.0;

#[derive(Component)]
struct Under(Entity);
#[derive(Resource)]
struct Soft(Handle<Mesh>, Handle<StandardMaterial>);

pub fn plugin(app: &mut App) { app.add_systems(Startup, setup).add_systems(PostUpdate, (lay, follow).chain().before(TransformSystems::Propagate)); }

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut meshes: ResMut<Assets<Mesh>>, mut store: ResMut<Assets<StandardMaterial>>) {
    const N: usize = 64;
    let data = (0..N * N).flat_map(|i| {
        let far = |k: usize| (((k as f32 + 0.5) / N as f32 * 2.0 - 1.0).abs() - 0.45).max(0.0) / 0.53;
        let d = 1.0 - far(i % N).hypot(far(i / N)).min(1.0);
        [0, 0, 0, (d * d * (3.0 - 2.0 * d) * 255.0) as u8]
    }).collect();
    let image = images.add(Image::new(Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD));
    commands.insert_resource(Soft(meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(0.5))), store.add(StandardMaterial { base_color: Color::BLACK.with_alpha(0.55), base_color_texture: Some(image), unlit: true, alpha_mode: AlphaMode::Blend, fog_enabled: false, ..default() })));
}

fn lay(mut commands: Commands, soft: Res<Soft>, new: Query<Entity, Or<(Added<Ride>, Added<Person>)>>) {
    for e in &new { commands.spawn((Under(e), Mesh3d(soft.0.clone()), MeshMaterial3d(soft.1.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster, NotShadowReceiver)); }
}

fn follow(mut commands: Commands, eye: Res<Eye>, town: Option<Res<Town>>, cars: Query<&Ride>, people: Query<&Person>, mut all: Query<(Entity, &Under, &mut Transform, &mut Visibility)>) {
    let Some(town) = town else { return };
    for (e, under, mut t, mut v) in &mut all {
        let at = if let Ok(r) = cars.get(under.0) {
            let c = &r.vehicle; let p = c.place.as_vec3();
            (p.distance_squared(eye.0) < CARS * CARS && c.place.y - town.ground().height_at(c.place.x, c.place.z, c.place.y + 0.5) < 0.3)
                .then(|| Transform { translation: p + r.turn * Vec3::new(0.0, 0.03, c.mid), rotation: r.turn, scale: Vec3::new(c.size.x * 1.25, 1.0, c.size.y * 1.12) })
        } else if let Ok(p) = people.get(under.0) {
            let b = &p.body; let at = b.place.as_vec3();
            (at.distance_squared(eye.0) < PEOPLE * PEOPLE && b.grounded && b.seat.is_none() && !b.pinned && !matches!(b.mode, Body::Fall | Body::Rise))
                .then(|| Transform { translation: at + Vec3::Y * 0.02, rotation: Quat::from_rotation_y(b.heading), scale: Vec3::new(0.8, 1.0, 0.7) })
        } else { commands.entity(e).despawn(); continue };
        v.set_if_neq(if at.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(to) = at { t.set_if_neq(to); }
    }
}
