//! The small round map: streets around the player, the way to go, and marks. It turns with the camera, so that ahead is up.

use super::hud::Show;
use super::marks::{Mark, WHITE, colour};
use crate::car::{Paused, Ride};
use crate::lan::Guest;
use crate::people::{Person, hero::Me};
use crate::ui::Mode;
use crate::view::{Bench, Chase};
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;
use shared::nav::Nav;

const SIDE: f32 = 210.0;
const BOTTOM: f32 = 92.0;
/// Its upper edge above the lower edge of the screen
pub const TOP: f32 = BOTTOM + SIDE;
const ROUTE: usize = 32;
const BLIPS: usize = 16;

#[derive(Clone, ShaderType)]
struct Numbers { /// middle x and z, which way is up, metres from the middle to the edge
    view: Vec4, /// corner and size of the picture of the streets
    town: Vec4, /// where the player looks, pieces of the way, marks, 1 while the way is shown
    me: Vec4, route: [Vec4; ROUTE], /// x, z, size
    blips: [Vec4; BLIPS], paint: [Vec4; BLIPS] }
#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct MapMaterial { #[uniform(0)] n: Numbers, #[texture(1)] #[sampler(2)] streets: Handle<Image> }
impl UiMaterial for MapMaterial { fn fragment_shader() -> ShaderRef { "embedded://toshkent/missions/minimap.wesl".into() } }

/// All streets as one picture, brighter where they are larger
#[derive(Resource)]
pub struct Streets { picture: Option<Image>, town: Vec4 }
impl Streets {
    pub fn draw(nav: &Nav, low: [f64; 2], high: [f64; 2]) -> Streets {
        const N: usize = 4096;
        let size = (high[0] - low[0]).max(high[1] - low[1]);
        let k = N as f64 / size;
        let mut data = vec![0u8; N * N];
        for (line, width, rank) in nav.streets() {
            let (r, shade) = ((width / 2.0 * k).max(1.0) as f32, [0.0, 0.0, 120.0, 165.0, 190.0, 215.0, 235.0, 235.0][rank as usize]);
            for w in line.windows(2) {
                let p = |q: [f64; 2]| Vec2::new(((q[0] - low[0]) * k) as f32, ((q[1] - low[1]) * k) as f32);
                let (a, b) = (p(w[0]), p(w[1]));
                let (lo, hi) = ((a.min(b) - r - 1.0).max(Vec2::ZERO), (a.max(b) + r + 1.0).min(Vec2::splat(N as f32 - 1.0)));
                for y in lo.y as usize..=hi.y as usize { for x in lo.x as usize..=hi.x as usize {
                    let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let u = ((q - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
                    let v = ((r - q.distance(a + (b - a) * u) + 0.5).clamp(0.0, 1.0) * shade) as u8;
                    let o = &mut data[y * N + x];
                    *o = v.max(*o);
                } }
            }
        }
        let mut picture = Image::new(Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::R8Unorm, RenderAssetUsages::RENDER_WORLD);
        picture.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { mag_filter: ImageFilterMode::Linear, min_filter: ImageFilterMode::Linear, ..default() });
        Streets { picture: Some(picture), town: Vec4::new(low[0] as f32, low[1] as f32, size as f32, size as f32) }
    }
}

#[derive(Component)]
struct Here;

pub struct MapPlugin;
impl Plugin for MapPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "minimap.wesl");
        app.add_plugins(UiMaterialPlugin::<MapMaterial>::default()).add_systems(Update, (put.run_if(resource_exists_and_changed::<Streets>), step.after(crate::people::People::After)));
    }
}

fn put(mut commands: Commands, mut streets: ResMut<Streets>, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<MapMaterial>>) {
    let Some(p) = streets.picture.take() else { return };
    let n = Numbers { view: Vec4::ONE, town: streets.town, me: Vec4::ZERO, route: [Vec4::ZERO; ROUTE], blips: [Vec4::ZERO; BLIPS], paint: [Vec4::ZERO; BLIPS] };
    commands.spawn((Here, crate::ui::Edge::Left(36.0), Visibility::Hidden, GlobalZIndex(5), MaterialNode(materials.add(MapMaterial { n, streets: images.add(p) })), Node { position_type: PositionType::Absolute, left: px(36), bottom: px(BOTTOM), width: px(SIDE), height: px(SIDE), ..default() }));
}

fn step(time: Res<Time>, mode: Res<State<Mode>>, paused: Res<Paused>, bench: Res<Bench>, (cover, visit): (Res<crate::ui::Cover>, Res<crate::tuning::Visit>), show: Res<Show>, me: Option<Res<Me>>, chase: Res<Chase>, people: Query<&Person>, guests: Query<(&Person, &Guest)>, rides: Query<&Ride>, marks: Query<&Mark>, mut here: Query<(&MaterialNode<MapMaterial>, &mut Visibility), With<Here>>, mut materials: ResMut<Assets<MapMaterial>>, mut wide: Local<f32>) {
    let Ok((node, mut seen)) = here.single_mut() else { return };
    let hero = me.as_ref().and_then(|m| people.get(m.hero).ok());
    let on = *mode.get() == Mode::Playing && !paused.0 && !bench.on && !cover.0 && show.talk.is_none() && !show.below && hero.is_some();
    let v = if on { Visibility::Inherited } else { Visibility::Hidden };
    if *seen != v { *seen = v; }
    let (true, Some(me), Some(hero), Some(mut m)) = (on, me, hero, materials.get_mut(&node.0)) else { return };
    let car = me.rides.and_then(|e| rides.get(e).ok());
    let (at, heading, speed) = car.map_or((hero.body.place.as_vec3().xz(), hero.body.heading, 0.0), |r| (r.vehicle.place.as_vec3().xz(), r.vehicle.heading, r.vehicle.speed.length()));
    let to = if car.is_some() { 170.0 + (speed * 5.0).min(170.0) } else { 110.0 };
    if *wide == 0.0 { *wide = to; }
    *wide += (to - *wide) * (time.delta_secs() * 1.5).min(1.0);
    let up = chase.yaw();
    let n = &mut m.n;
    n.view = Vec4::new(at.x, at.y, up, *wide);
    n.me.x = heading;
    let mut pieces = 0;
    for w in show.route.windows(2).take(ROUTE) { n.route[pieces] = Vec4::new(w[0].x, w[0].y, w[1].x, w[1].y); pieces += 1; }
    let mut count = 0;
    let mut blip = |p: Vec2, size: f32, c: u32| if count < BLIPS { n.blips[count] = Vec4::new(p.x, p.y, size, 0.0); n.paint[count] = colour(c).to_linear().to_vec4(); count += 1; };
    for k in &marks { if k.blip { blip(k.at, if k.r == 4.0 { 0.035 } else { 0.055 }, k.colour); } }
    if car.is_none() && let Ok(r) = rides.get(me.own) { blip(r.vehicle.place.as_vec3().xz(), 0.04, 0x9fc4ff); }
    for (p, near) in visit.map(at) { if near { blip(p, 0.05, 0x2fb2bd); } }
    // patrols with their lights on, red and blue in turn
    let flash = if time.elapsed_secs() % 0.6 < 0.3 { 0xff4a3d } else { 0x4d8dff };
    for r in &rides { if r.siren && Some(r.vehicle.place) != car.map(|c| c.vehicle.place) { blip(r.vehicle.place.as_vec3().xz(), 0.045, flash); } }
    for (g, who) in &guests { if !g.remote || who.name.is_empty() { continue; } blip(g.body.place.as_vec3().xz(), 0.045, WHITE); }
    (n.me.y, n.me.z) = (pieces as f32, count as f32);
}
