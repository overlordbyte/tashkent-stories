//! What is seen of the metro: stations are opened on other threads when the player comes close, tunnels are built piece by piece, trains are put on their tracks,
//! and below the ground the light of the lamps takes the place of the sky.

use super::{HEAD, Here, Lights};
use crate::city::Town;
use crate::look::{self, EXPOSURE, Level, Quality, SkyDome, SkyLight, Sun};
use crate::pak::{self, Parts, Shape};
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::RenderLayers;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::math::Affine2;
use bevy::mesh::{MeshVertexBufferLayoutRef, skinning::SkinnedMesh};
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline};
use bevy::prelude::*;
use bevy::render::render_resource::*;
use bevy::shader::ShaderRef;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use serde::Deserialize;
use shared::metro::{BOX, CARS, Line, Place, RAIL};
use std::collections::{HashMap, HashSet};
use std::f32::consts::PI;

/// The systems that put the metro on the stage
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Drawn;

// ---------- material

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct Lamps { at: [Vec4; 8], colour: Vec4, level: Vec4, post: Vec4, frame: Vec4 }

#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct LampLight { #[uniform(100)] pub lamps: Lamps }
impl MaterialExtension for LampLight {
    fn fragment_shader() -> ShaderRef { "embedded://toshkent/metro/metro.wesl".into() }
    fn specialize(_: &MaterialExtensionPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialExtensionKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(f) = &mut d.fragment { f.shader_defs.retain(|s| *s != "LOAD_PREPASS_NORMALS".into()); }
        Ok(())
    }
}
pub type Lit = ExtendedMaterial<StandardMaterial, LampLight>;

/// What a surface is; the numbers of `post.w` in the shader
#[derive(Clone, Copy, PartialEq)]
enum Kind { Hall, Glow, Outside, Inside }

fn lit(base: StandardMaterial, mut lamps: Lamps, kind: Kind, relief: f32) -> Lit {
    lamps.post.w = kind as u8 as f32;
    lamps.level.w = relief;
    Lit { base: StandardMaterial { cull_mode: None, reflectance: 0.5, ..base }, extension: LampLight { lamps } }
}

/// The lamps of a station as the shader takes them
fn lamps(l: &Lights, s: &shared::metro::Station) -> Lamps {
    let mut o = Lamps::default();
    for (to, [x, h, z, w]) in o.at.iter_mut().zip(&l.lamps) { *to = Vec4::new(*x, l.y + h, l.z0 + z, *w); }
    let c = Vec3::new(if l.green { 0.93 } else { 1.0 }, 0.985 - 0.14 * l.warm, 0.95 - 0.38 * l.warm) * 0.62 * l.dim;
    o.colour = c.extend(l.lamps.len() as f32);
    o.level = Vec4::new(s.y as f32, s.hall as f32, l.hall_z, 0.0);
    o.post = Vec4::new(l.post[0], l.post[1], l.z0, 0.0);
    o.frame = Vec4::new(s.x as f32, s.z as f32, s.turn.sin() as f32, s.turn.cos() as f32);
    o
}

// ---------- pictures

/// `size`: the longest side kept
fn picture(name: &str, repeat: bool, size: u32) -> Image {
    let format = if name.ends_with(".jpg") { image::ImageFormat::Jpeg } else { image::ImageFormat::WebP };
    let mut p = image::load_from_memory_with_format(&pak::read(name), format).unwrap_or_else(|e| panic!("{name}: {e}")).to_rgba8();
    while p.width().max(p.height()) > size { p = image::imageops::resize(&p, p.width() / 2, p.height() / 2, image::imageops::FilterType::Triangle); }
    let (w, h) = p.dimensions();
    let mut data = Vec::new();
    let mips = look::with_mips(p.as_raw(), w, h, true, &mut data);
    let mut im = Image::new_uninit(Extent3d { width: w, height: h, depth_or_array_layers: 1 }, TextureDimension::D2, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    im.data = Some(data);
    im.texture_descriptor.mip_level_count = mips;
    let edge = if repeat { ImageAddressMode::Repeat } else { ImageAddressMode::ClampToEdge };
    im.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: edge, address_mode_v: edge, mag_filter: ImageFilterMode::Linear, min_filter: ImageFilterMode::Linear, mipmap_filter: ImageFilterMode::Linear, anisotropy_clamp: 8, ..default() });
    crate::bc::press(&mut im, 1, false);
    im
}

// ---------- the parts that all stations and trains share

#[derive(Deserialize)]
struct Trains { kinds: [TrainKind; 2] }
#[derive(Deserialize)]
struct TrainKind { middle: HashMap<String, usize>, cab: HashMap<String, usize>, skin: String, nose: String, rough: f32, lamps: Vec<[f32; 5]>, dest: [f32; 7] }

struct CarModel { out: Solid, inside: Solid, glass: Solid, glow: Solid, face: Option<Solid>, leaves: [[Solid; 2]; 2] }
type Solid = (Handle<Mesh>, Aabb);
struct TrainModel { cars: [CarModel; 2], lamps: Vec<([f32; 5], Handle<Mesh>)>, dest: [f32; 7], paint: Handle<Lit>, inner: Handle<Lit>, nose: Handle<Lit> }

#[derive(Resource)]
struct Shared {
    trains: [TrainModel; 2], glass: Handle<Lit>, glow: Handle<Lit>, tunnel: Handle<Lit>, bars: Handle<Lit>, lamps: [Handle<Lit>; 2],
    stone: Handle<Image>, floor: Handle<Image>, conc: Handle<Image>, plan: Handle<Image>, clock: Handle<Image>, led: Handle<Image>, dest: Handle<Image>,
    plans: Vec<Handle<Mesh>>, board: Handle<Mesh>, dests: [Vec<Handle<Mesh>>; 2], room: EnvironmentMapLight,
}

/// An upright rectangle around the origin that looks to +z and shows a part of a picture: u, v, width, height
fn board(w: f32, h: f32, [u, v, a, b]: [f32; 4]) -> Mesh {
    let c = shade([1.0; 3]);
    Shape { places: vec![[-w / 2.0, -h / 2.0, 0.0], [w / 2.0, -h / 2.0, 0.0], [w / 2.0, h / 2.0, 0.0], [-w / 2.0, h / 2.0, 0.0]], normals: vec![[0, 0, 127, 0]; 4], colours: vec![c; 4], uv: vec![[u, v + b], [u + a, v + b], [u + a, v], [u, v]], index: vec![0, 1, 2, 0, 2, 3] }.mesh().0
}
fn disc(r: f32) -> Mesh {
    let mut s = Shape { places: vec![[0.0; 3]], ..default() };
    for i in 0..14 { let (y, x) = (i as f32 / 14.0 * 2.0 * PI).sin_cos(); s.places.push([x * r, y * r, 0.0]); s.index.extend([0, i + 1, (i + 1) % 14 + 1]); }
    let n = s.places.len();
    (s.normals, s.colours, s.uv) = (vec![[0, 0, 127, 0]; n], vec![shade([1.0; 3]); n], vec![[0.0; 2]; n]);
    s.mesh().0
}
/// A colour that may be brighter than 1, as the packs keep it
fn shade(c: [f32; 3]) -> [u8; 4] {
    let m = (c.iter().fold(0.0f32, |a, b| a.max(*b)) / 8.0 * 255.0).ceil().clamp(1.0, 255.0);
    let q = m / 255.0 * 8.0;
    [(c[0] / q * 255.0).min(255.0) as u8, (c[1] / q * 255.0).min(255.0) as u8, (c[2] / q * 255.0).min(255.0) as u8, m as u8]
}

/// What polished stone, glass and steel reflect below the ground: a long hall with lamps under its ceiling
fn room(v: Vec3) -> Vec3 {
    let far = |v: f32, a: f32, b: f32| if v > 1e-5 { b / v } else if v < -1e-5 { a / v } else { f32::MAX };
    let t = far(v.x, -8.0, 8.0).min(far(v.y, -2.5, 5.5)).min(far(v.z, -30.0, 30.0));
    let up = 4.95 / v.y;
    if v.y > 0.0 && up < t { let (x, z) = (v.x * up, v.z * up); if x.abs() < 1.5 && z.abs() < 24.7 && ((z / 6.0).round() * 6.0 - z).abs() < 0.7 { return Vec3::new(9.0, 8.0, 6.4); } }
    let side = 7.0 / v.x.abs().max(1e-5);
    if side < t && (v.z * side).abs() < 25.0 && (2.5..3.5).contains(&(v.y * side)) { return Vec3::new(1.6, 1.5, 1.3); }
    Vec3::new(0.153, 0.13, 0.102)
}

fn prepare(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut lits: ResMut<Assets<Lit>>, quality: Res<Quality>) {
    let most = if quality.0 == Level::Low { 1024 } else { 2048 };
    let names = ["tex/stone.jpg", "tex/floor.jpg", "tex/conc.jpg", "plan.webp", "clock.webp", "led.webp", "dest.webp", "bars.webp"];
    let head = Parts::<Trains>::open("metro/trains");
    let skins: Vec<String> = head.head.kinds.iter().flat_map(|k| [format!("pic/{}.webp", k.skin), format!("pic/{}.webp", k.nose)]).collect();
    let all: Vec<Image> = std::thread::scope(|s| {
        let jobs: Vec<_> = names.iter().map(|n| n.to_string()).chain(skins).map(|n| s.spawn(move || picture(&format!("metro/{n}"), n.starts_with("tex"), if n == "led.webp" { 4096 } else { most }))).collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    let mut all = all.into_iter().map(|i| images.add(i));
    let [stone, floor, conc, plan, clock, led, dest, bars] = std::array::from_fn(|_| all.next().unwrap());
    let skins: Vec<_> = all.collect();
    let none = Lamps::default();
    let mut glows = |base: StandardMaterial| lits.add(lit(base, none, Kind::Glow, 0.0));
    let glow = glows(default());
    let tunnel = glows(StandardMaterial { base_color_texture: Some(conc.clone()), uv_transform: Affine2::from_scale(Vec2::splat(0.3)), ..default() });
    let bars = glows(StandardMaterial { base_color: Color::srgb_u8(0xcf, 0xcf, 0xcf), base_color_texture: Some(bars), ..default() });
    let lamps = [[5.0, 4.8, 4.2], [4.0, 0.15, 0.08]].map(|c| glows(StandardMaterial { base_color: Color::linear_rgb(c[0], c[1], c[2]), ..default() }));
    let mut shape = |at: usize| { let (m, b) = head.mesh(at); (meshes.add(m), b) };
    let mut car = |k: &HashMap<String, usize>| CarModel { out: shape(k["out"]), inside: shape(k["ins"]), glass: shape(k["gl"]), glow: shape(k["glow"]), face: k.get("face").map(|f| shape(*f)), leaves: [0, 1].map(|s| [0, 1].map(|e| shape(k[&format!("leaf{s}{e}")]))) };
    let cars = head.head.kinds.each_ref().map(|k| [car(&k.middle), car(&k.cab)]);
    let mut n = 0;
    let trains = cars.map(|cars| {
        let k = &head.head.kinds[n];
        let mut skin = |i: usize, rough: f32, metal: f32, kind: Kind| lits.add(lit(StandardMaterial { base_color_texture: Some(skins[n * 2 + i].clone()), perceptual_roughness: rough, metallic: metal, ..default() }, none, kind, 0.0));
        let model = TrainModel { cars, lamps: k.lamps.iter().map(|l| (*l, meshes.add(disc(l[4])))).collect(), dest: k.dest, paint: skin(0, k.rough, 0.05, Kind::Outside), inner: skin(0, 0.5, 0.0, Kind::Inside), nose: skin(1, k.rough, 0.05, Kind::Outside) };
        n += 1;
        model
    });
    let glass = lits.add(lit(StandardMaterial { base_color: Color::srgb_u8(0x8f, 0xa3, 0xab).with_alpha(0.24), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.09, metallic: 0.3, ..default() }, none, Kind::Outside, 0.0));
    let lines = HEAD.lines.len();
    let ends = lines * 2;
    let dests = [0, 1].map(|k| { let d = head.head.kinds[k].dest; (0..ends).map(|i| meshes.add(board(d[5], d[6], [0.0, i as f32 / ends as f32, 1.0, 1.0 / ends as f32]))).collect() });
    commands.insert_resource(Shared {
        trains, glass, glow, tunnel, bars, lamps, stone, floor, conc, plan, clock, led, dest,
        plans: (0..lines).map(|i| meshes.add(board(1.24, 0.182, [0.0, i as f32 / lines as f32, 1.0, 1.0 / lines as f32]))).collect(),
        board: meshes.add(board(1.9, 0.178, [0.0, 0.0, 1.0, 1.0])), dests, room: look::cube_light(&mut images, &room, 0.8),
    });
}

// ---------- stations

#[derive(Deserialize)]
struct StationHead { meshes: Vec<Piece> }
#[derive(Deserialize, Clone)]
struct Piece { part: String, name: String, at: usize, pic: Option<String>, #[serde(default)] lit: bool, #[serde(default)] rough: f32, #[serde(default)] metal: f32, #[serde(default)] bump: f32, #[serde(default)] cut: f32, #[serde(default)] glow: Option<[f32; 3]>, #[serde(default)] repeat: bool }
struct Opened { pieces: Vec<(Piece, Mesh, Aabb)>, pictures: Vec<(String, Image)> }

/// A station on the stage. `clocks`: the boards for trains to the end of the line and to its beginning, and what they show
struct Built { top: Entity, deep: Entity, clocks: [Handle<Lit>; 2], shown: [u32; 2], pictures: Vec<String> }

/// All that stands around the player now
#[derive(Resource, Default)]
pub struct Stage { built: HashMap<usize, Built>, asked: HashMap<usize, Task<Opened>>, tunnels: HashMap<(usize, usize), Entity>, trains: HashMap<(usize, usize), TrainHere>, pictures: HashMap<String, Handle<Image>>, /// a station has gone, and perhaps its pictures with it
    stale: bool }
impl Stage {
    /// Stands everything there that somebody on this platform sees?
    pub fn ready(&self, station: usize) -> bool { self.built.contains_key(&station) }
}

/// Seen from below the ground, and from above
fn both() -> RenderLayers { RenderLayers::layer(0).with(1) }

fn stations(mut commands: Commands, town: Res<Town>, here: Res<Here>, quality: Res<Quality>, shared: Res<Shared>, mut stage: ResMut<Stage>, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut lits: ResMut<Assets<Lit>>, mut seen: Query<&mut Visibility>) {
    let Some(at) = here.at else { return };
    let below = at.y < -2.4;
    let far = |s: &shared::metro::Station| (s.x - at.x).hypot(s.z - at.z);
    let stage = &mut *stage;
    let gone: Vec<usize> = stage.built.keys().copied().filter(|i| far(&town.metro.stations[*i]) > 620.0).collect();
    stage.stale |= !gone.is_empty();
    for i in gone { let b = stage.built.remove(&i).unwrap(); for e in [b.top, b.deep] { commands.entity(e).despawn(); } }
    stage.asked.retain(|i, _| far(&town.metro.stations[*i]) < 700.0);
    // a station that is being read counts on the pictures that were there when it was asked for
    if stage.asked.is_empty() && std::mem::take(&mut stage.stale) { let used: HashSet<&String> = stage.built.values().flat_map(|b| &b.pictures).collect(); stage.pictures.retain(|k, _| used.contains(k)); }
    // one new station at a time, the closest first
    if stage.asked.is_empty() && let Some((i, _)) = town.metro.stations.iter().enumerate().filter(|(i, s)| !stage.built.contains_key(i) && far(s) < 460.0 && (s.open || below)).min_by(|a, b| far(a.1).total_cmp(&far(b.1))) {
        let have: HashSet<String> = stage.pictures.keys().cloned().collect();
        let most = [512, 1024, 2048, 2048][quality.0 as usize];
        stage.asked.insert(i, AsyncComputeTaskPool::get().spawn(async move {
            let p = Parts::<StationHead>::open(&format!("metro/station/{i}"));
            let mut names: Vec<(String, bool)> = p.head.meshes.iter().filter_map(|m| m.pic.clone().map(|n| (n, m.repeat))).filter(|n| !have.contains(&n.0)).collect();
            names.sort();
            names.dedup_by(|a, b| a.0 == b.0);
            Opened { pictures: names.into_iter().map(|(n, repeat)| { let im = picture(&format!("metro/pic/{n}.webp"), repeat, most); (n, im) }).collect(), pieces: p.head.meshes.iter().map(|m| { let (mesh, b) = p.mesh(m.at); (m.clone(), mesh, b) }).collect() }
        }));
    }
    let done: Vec<(usize, Opened)> = stage.asked.iter_mut().filter_map(|(i, t)| block_on(poll_once(t)).map(|o| (*i, o))).collect();
    for (i, o) in done {
        stage.asked.remove(&i);
        for (name, im) in o.pictures { stage.pictures.insert(name, images.add(im)); }
        let s = &town.metro.stations[i];
        let light = lamps(&HEAD.stations[i].light, s);
        let place = Transform::from_xyz(s.x as f32, 0.0, s.z as f32).with_rotation(Quat::from_rotation_y(s.turn as f32));
        let [top, deep] = [0, 1].map(|_| commands.spawn((place, Visibility::Hidden)).id());
        let clock = |lits: &mut Assets<Lit>| lits.add(lit(StandardMaterial { base_color_texture: Some(shared.clock.clone()), uv_transform: cell(0), ..default() }, light, Kind::Glow, 0.0));
        let clocks = [clock(&mut lits), clock(&mut lits)];
        let mut pictures = Vec::new();
        for (p, mesh, aabb) in o.pieces {
            if p.part == "top" && !s.open { continue; }
            let photo = |im: &Handle<Image>, scale: f32, rough: f32| (StandardMaterial { base_color_texture: Some(im.clone()), uv_transform: Affine2::from_scale(Vec2::splat(scale)), perceptual_roughness: rough, ..default() }, Kind::Hall);
            let plain = |rough: f32, metal: f32| (StandardMaterial { perceptual_roughness: rough, metallic: metal, ..default() }, Kind::Hall);
            let mut relief = 0.0;
            let (base, kind) = match p.name.as_str() {
                "clock+" | "clock-" => (default(), Kind::Glow),
                "stone" => photo(&shared.stone, 1.0, 0.34), // the scale is in the shape already
                "floor" => photo(&shared.floor, 1.0, 0.2),
                "conc" => photo(&shared.conc, 1.0, 0.92),
                "paint" => plain(0.75, 0.0),
                "metal" => plain(0.32, 0.85),
                "shine" => plain(0.09, 0.25),
                "glow" => (default(), Kind::Glow),
                "glass" => (StandardMaterial { base_color: Color::WHITE.with_alpha(0.3), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.09, metallic: 0.2, ..default() }, Kind::Hall),
                "plan" => (StandardMaterial { base_color_texture: Some(shared.plan.clone()), ..default() }, Kind::Glow),
                _ => {
                    relief = p.bump;
                    if let Some(n) = &p.pic { pictures.push(n.clone()); }
                    let glow = p.glow.unwrap_or_default();
                    (StandardMaterial { base_color_texture: p.pic.as_ref().map(|n| stage.pictures[n].clone()), perceptual_roughness: p.rough, metallic: p.metal, alpha_mode: if p.cut > 0.0 { AlphaMode::Mask(p.cut) } else { AlphaMode::Opaque },
                        emissive: LinearRgba::rgb(glow[0], glow[1], glow[2]) * EXPOSURE, ..default() }, if p.lit { Kind::Hall } else { Kind::Glow })
                }
            };
            let material = match p.name.as_str() { "clock+" => clocks[0].clone(), "clock-" => clocks[1].clone(), _ => lits.add(lit(base, light, kind, relief)) };
            let mut e = commands.spawn((ChildOf(if p.part == "top" { top } else { deep }), Mesh3d(meshes.add(mesh)), aabb, MeshMaterial3d(material), both(), Transform::default()));
            if p.part != "top" || kind == Kind::Glow { e.insert(NotShadowCaster); }
        }
        stage.built.insert(i, Built { top, deep, clocks, shown: [0; 2], pictures });
    }
    for (i, b) in &stage.built {
        let s = &town.metro.stations[*i];
        let near = s.open && at.y < 0.4 && far(s) < 260.0 && s.exits.iter().any(|q| (q.mid[0] - at.x).hypot(q.mid[1] - at.z) < 9.0);
        for (e, on) in [(b.top, !below || at.y > -9.0), (b.deep, below || near)] { if let Ok(mut v) = seen.get_mut(e) { v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden }); } }
    }
}

/// The part of the picture with all times where one of them stands; 0 is dark
fn cell(n: u32) -> Affine2 { Affine2::from_scale_angle_translation(Vec2::splat(0.1), 0.0, Vec2::new((n % 10) as f32, (n / 10) as f32) * 0.1) }

/// Seconds until the next train, on the boards over the platform
fn clocks(town: Res<Town>, here: Res<Here>, mut stage: ResMut<Stage>, mut lits: ResMut<Assets<Lit>>) {
    let Some(at) = here.at.filter(|p| p.y < -2.4) else { return };
    let m = &town.metro;
    for (i, b) in &mut stage.built {
        let s = &m.stations[*i];
        if (s.x - at.x).hypot(s.z - at.z) > 110.0 { continue; }
        let last = m.lines[s.line].stations.len() - 1;
        for (n, dir) in [1.0, -1.0].into_iter().enumerate() {
            // at the end of a line trains leave from the side where they came in
            let end = s.k == if dir > 0.0 { last } else { 0 };
            let first = (s.k == 0 || s.k == last) && !end;
            let show = if first { None } else { m.lines[s.line].wait(s.k, if end { -dir } else { dir }, m.now) }.map_or(0, |t| if t < 99.0 { t as u32 + 1 } else { 0 });
            if b.shown[n] != show && let Some(mut l) = lits.get_mut(&b.clocks[n]) { b.shown[n] = show; l.base.uv_transform = cell(show); }
        }
    }
}

// ---------- tunnels, after the part for below the ground of `piece()` in build.js

const PIECE: f64 = 120.0;

/// Brightness between lamps 16 m apart
fn bright(s: f64) -> f32 { let u = s.rem_euclid(16.0); let d = u.min(16.0 - u) as f32; 0.16 + 0.95 * (-d * d / 11.0).exp() }

fn tunnel(l: &Line, a: f64, b: f64) -> (Vec3, Shape, Shape) {
    struct At { s: f64, p: Vec3, n: Vec3, t: Vec3, wide: f32, bright: f32, gap: f64 }
    let c = l.mid((a + b) / 2.0);
    let origin = Vec3::new(c.x as f32, 0.0, c.z as f32);
    let steps = ((b - a) / 4.0).ceil().max(1.0) as usize;
    let at: Vec<At> = (0..=steps).map(|i| { let s = (a + i as f64 * 4.0).min(b); let q = l.mid(s); At { s, p: Vec3::new((q.x - c.x) as f32, q.y as f32, (q.z - c.z) as f32), n: Vec3::new(-q.tz as f32, 0.0, q.tx as f32), t: Vec3::new(q.tx as f32, 0.0, q.tz as f32), wide: l.wide(s) as f32, bright: bright(s), gap: l.gap(s) } }).collect();
    let (mut walls, mut glow) = (Shape::default(), Shape::default());
    fn quad(o: &mut Shape, p: [Vec3; 4], colour: [f32; 3], k: [f32; 4], uv: [[f32; 2]; 4]) {
        let n = (p[1] - p[0]).cross(p[3] - p[0]).normalize_or_zero() * 127.0;
        let i = o.places.len() as u32;
        for j in 0..4 { o.places.push(p[j].into()); o.normals.push([n.x as i8 as u8, n.y as i8 as u8, n.z as i8 as u8, 0]); o.colours.push(shade(colour.map(|c| c * k[j]))); o.uv.push(uv[j]); }
        o.index.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }
    let lin = |hex: u32| { let c = Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8).to_linear(); [c.red, c.green, c.blue] };
    let (stone, ground, pipe, tie, rail) = (lin(0x8f897e), lin(0x6b655c), lin(0x26241f), lin(0x9a948a), [0.42, 0.4, 0.38]);
    // from the right wall over the top to the left one
    const VAULT: [[f32; 2]; 13] = [[1.0, -0.45], [1.0, 1.3], [0.985, 2.6], [0.9, 3.55], [0.68, 4.2], [0.36, 4.5], [0.0, 4.6], [-0.36, 4.5], [-0.68, 4.2], [-0.9, 3.55], [-0.985, 2.6], [-1.0, 1.3], [-1.0, -0.45]];
    for w in at.windows(2) {
        let (p, q) = (&w[0], &w[1]);
        if p.gap.min(q.gap) < BOX - 0.5 { continue; }
        let (w0, w1) = (p.wide + 2.1, q.wide + 2.1);
        let v = |x: &At, o: f32, y: f32| x.p + x.n * o + Vec3::Y * y;
        let (s0, s1) = (p.s as f32, q.s as f32);
        let mut strip = |o: [[f32; 2]; 2], y: [f32; 2], c: [f32; 3], k: [f32; 2]| quad(&mut walls, [v(p, o[0][0], y[0]), v(q, o[0][1], y[0]), v(q, o[1][1], y[1]), v(p, o[1][0], y[1])], c, [p.bright * k[0], q.bright * k[0], q.bright * k[1], p.bright * k[1]], [[s0, 0.0], [s1, 0.0], [s1, 2.0], [s0, 2.0]]);
        for j in 1..VAULT.len() { let ([a, y], [b, z]) = (VAULT[j - 1], VAULT[j]); let k = |y: f32| 0.55 + 0.3 * (1.0 - (y - 2.0).abs() / 4.0); strip([[a * w0, a * w1], [b * w0, b * w1]], [y, z], stone, [k(y), k(z)]); }
        strip([[-w0, -w1], [w0, w1]], [-0.45, -0.45], ground, [0.5; 2]);
        for side in [-1.0, 1.0] {
            for y in [1.7, 2.0, 2.3] { strip([[side * (w0 - 0.1), side * (w1 - 0.1)]; 2], [y, y + 0.09], pipe, [0.8; 2]); }
            let (m0, m1) = (p.wide * side, q.wide * side);
            for o in [-0.76, 0.76] {
                strip([[m0 + o - 0.035, m1 + o - 0.035], [m0 + o + 0.035, m1 + o + 0.035]], [0.0, 0.0], rail, [1.0; 2]);
                for e in [-0.035, 0.035] { strip([[m0 + o + e, m1 + o + e]; 2], [-0.4, 0.0], rail, [0.4; 2]); }
            }
        }
        for side in [-1.0, 1.0] { for j in 0..5 {
            let u = (j as f32 + 0.5) / 5.0;
            let (mid, n, t) = (p.p.lerp(q.p, u) + p.n * side * (p.wide + (q.wide - p.wide) * u) - Vec3::Y * 0.3, p.n, p.t);
            let k = bright(p.s + (q.s - p.s) * u as f64) * 0.5;
            quad(&mut walls, [[-1.2, -0.13], [-1.2, 0.13], [1.2, 0.13], [1.2, -0.13]].map(|[e, d]| mid + n * e + t * d), tie, [k; 4], [[0.0, 0.0], [0.0, 0.3], [2.4, 0.3], [2.4, 0.0]]);
        } }
        if p.s.rem_euclid(16.0) < 0.01 || (p.s / 16.0).floor() != (q.s / 16.0).floor() { for side in [-1.0, 1.0] {
            let m = v(p, side * (w0 - 0.16), 3.06);
            let (i, x, z) = (glow.places.len() as u32, p.t * 0.2, p.n * 0.1);
            for y in [-0.06, 0.06] { for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] { glow.places.push((m + x * a + z * b + Vec3::Y * y).into()); glow.normals.push([0, 127, 0, 0]); glow.colours.push(shade([3.4, 2.9, 2.0])); glow.uv.push([0.0; 2]); } }
            for f in [[0, 1, 2, 3], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]] { glow.index.extend([f[0], f[1], f[2], f[0], f[2], f[3]].map(|k| i + k)); }
        } }
    }
    // a wall closes the end of the line
    for (s, on) in [(0.0, a < 1.0), (l.len, b > l.len - 1.0)] { if on {
        let q = l.mid(s.clamp(0.1, l.len - 0.1));
        let (m, n, w) = (Vec3::new((q.x - c.x) as f32, q.y as f32, (q.z - c.z) as f32), Vec3::new(-q.tz as f32, 0.0, q.tx as f32), l.wide(s) as f32 + 2.1);
        quad(&mut walls, [m - n * w - Vec3::Y * 0.45, m + n * w - Vec3::Y * 0.45, m + n * w + Vec3::Y * 4.6, m - n * w + Vec3::Y * 4.6], lin(0xb5b0a6), [0.3; 4], [[0.0, 0.0], [12.0, 0.0], [12.0, 5.0], [0.0, 5.0]]);
    } }
    (origin, walls, glow)
}

fn tunnels(mut commands: Commands, town: Res<Town>, here: Res<Here>, shared: Res<Shared>, mut stage: ResMut<Stage>, mut meshes: ResMut<Assets<Mesh>>) {
    let below = here.at.filter(|p| p.y < -2.4);
    let near = |k: &(usize, usize)| below.map_or(f64::MAX, |p| { let l = &town.metro.lines[k.0]; let m = l.mid((k.1 as f64 + 0.5) * PIECE); (m.x - p.x).hypot(m.z - p.z) });
    stage.tunnels.retain(|k, e| { let keep = near(k) < 440.0; if !keep { commands.entity(*e).despawn(); } keep });
    if below.is_none() { return; }
    let next = town.metro.lines.iter().enumerate().flat_map(|(i, l)| (0..(l.len / PIECE).ceil() as usize).map(move |k| (i, k))).filter(|k| !stage.tunnels.contains_key(k)).map(|k| (near(&k), k)).filter(|k| k.0 < 360.0).min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, k)) = next else { return };
    let l = &town.metro.lines[k.0];
    let (at, walls, glow) = tunnel(l, k.1 as f64 * PIECE, ((k.1 + 1) as f64 * PIECE).min(l.len));
    let e = commands.spawn((Transform::from_translation(at), Visibility::default())).id();
    for (shape, material) in [(walls, &shared.tunnel), (glow, &shared.glow)] { if !shape.index.is_empty() { let (m, b) = shape.mesh(); commands.spawn((ChildOf(e), Mesh3d(meshes.add(m)), b, MeshMaterial3d(material.clone()), NotShadowCaster, both())); } }
    stage.tunnels.insert(k, e);
}

// ---------- trains

struct TrainHere { root: Entity, led: Handle<Lit>, shown: usize }
#[derive(Component)]
struct Wagon { line: usize, train: usize, car: usize }
/// A half of all doors on one side of a car: which side, and which way it slides
#[derive(Component)]
struct Leaf { side: f64, way: f32 }
/// Seen only from close by
#[derive(Component)]
struct Fine(f32);
#[derive(Component)]
struct HeadLamp(f64);
#[derive(Component)]
struct Dest(f64);

fn turned(car: usize) -> f64 { if car == 0 { -1.0 } else { 1.0 } } // the first car looks backwards

fn trains(mut commands: Commands, town: Res<Town>, here: Res<Here>, shared: Res<Shared>, mut stage: ResMut<Stage>, mut lits: ResMut<Assets<Lit>>, mut wagons: Query<(&Wagon, &mut Transform)>) {
    let m = &town.metro;
    let mut near: Vec<(f64, (usize, usize))> = match here.at.filter(|p| p.y < -2.4) {
        Some(p) => m.all().map(|t| { let c = t.cars.iter().map(|c| (c.x - p.x).hypot(c.z - p.z)).fold(f64::MAX, f64::min); (c, (t.line, t.run.i)) }).filter(|t| t.0 < 380.0).collect(),
        None => Vec::new(),
    };
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(6);
    stage.trains.retain(|k, t| { let keep = near.iter().any(|n| n.1 == *k); if !keep { commands.entity(t.root).despawn(); } keep });
    for (_, k) in near {
        if stage.trains.contains_key(&k) { continue; }
        // mostly the new white trains, some of the old green ones
        let kind = &shared.trains[(k.1 % 3 == 1) as usize];
        let rows = 1 + m.stations.len() * 2;
        let led = lits.add(lit(StandardMaterial { base_color: Color::linear_rgb(1.6, 1.6, 1.6), base_color_texture: Some(shared.led.clone()), uv_transform: Affine2::from_scale(Vec2::new(1.0, 1.0 / rows as f32)), ..default() }, default(), Kind::Glow, 0.0));
        let dest = lits.add(lit(StandardMaterial { base_color: Color::linear_rgb(1.7, 1.7, 1.7), base_color_texture: Some(shared.dest.clone()), ..default() }, default(), Kind::Glow, 0.0));
        let root = commands.spawn((Transform::default(), Visibility::default())).id();
        for car in 0..CARS {
            let cab = car == 0 || car == 3;
            let model = &kind.cars[cab as usize];
            let turn = turned(car);
            let o = commands.spawn((ChildOf(root), Wagon { line: k.0, train: k.1, car }, place(&m.trains[k.0][k.1].cars[car], car), Visibility::default())).id();
            let mut put = |(mesh, aabb): &Solid, material: &Handle<Lit>, fine: f32| { let mut e = commands.spawn((ChildOf(o), Mesh3d(mesh.clone()), *aabb, MeshMaterial3d(material.clone()), NotShadowCaster, both(), Transform::default())); if fine > 0.0 { e.insert(Fine(fine)); } e.id() };
            put(&model.out, &kind.paint, 0.0);
            put(&model.inside, &kind.inner, 130.0);
            put(&model.glass, &shared.glass, 130.0);
            put(&model.glow, &shared.glow, 130.0);
            if let Some(f) = &model.face { put(f, &kind.nose, 0.0); }
            let leaves = [0, 1].map(|s| [0, 1].map(|e| put(&model.leaves[s][e], &kind.paint, 0.0)));
            for (s, pair) in leaves.into_iter().enumerate() { for (e, leaf) in pair.into_iter().enumerate() { commands.entity(leaf).insert(Leaf { side: if s == 1 { turn } else { -turn }, way: if e == 1 { 1.0 } else { -1.0 } }); } }
            let sign = |commands: &mut Commands, mesh: &Handle<Mesh>, material: &Handle<Lit>, at: Transform| commands.spawn((ChildOf(o), Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), NotShadowCaster, both(), at)).id();
            let mut fine = Vec::new();
            for x in [-1.21, 1.21f32] { for z in [-2.3, 2.3] { fine.push(sign(&mut commands, &shared.plans[k.0], &shared.bars, Transform::from_xyz(x, 3.0, z).with_rotation(Quat::from_rotation_y(-x.signum() * PI / 2.0)))); } }
            for e in [-1.0, 1.0f32] { fine.push(sign(&mut commands, &shared.board, &led, Transform::from_xyz(0.0, 3.06, if e > 0.0 && cab { 7.95 } else { e * 9.33 }).with_rotation(Quat::from_rotation_y(if e > 0.0 { PI } else { 0.0 })))); }
            if cab {
                for ([x, y, z, a, _], mesh) in &kind.lamps { let e = sign(&mut commands, mesh, &shared.lamps[0], Transform::from_xyz(*x, *y, *z).with_rotation(Quat::from_rotation_y(*a))); commands.entity(e).insert(HeadLamp(turn)); }
                let d = kind.dest;
                for (n, dir) in [1.0, -1.0].into_iter().enumerate() {
                    let e = sign(&mut commands, &shared.dests[(k.1 % 3 == 1) as usize][k.0 * 2 + n], &dest, Transform::from_xyz(d[0], d[1], d[2]).with_rotation(Quat::from_euler(EulerRot::YXZ, d[4], d[3], 0.0)));
                    if dir == turn { commands.entity(e).insert(Dest(dir)); } else { commands.entity(e).insert(Dest(9.0)); }
                }
            }
            for e in fine { commands.entity(e).insert(Fine(22.0)); }
        }
        stage.trains.insert(k, TrainHere { root, led, shown: usize::MAX });
    }
    for (w, mut t) in &mut wagons { *t = place(&m.trains[w.line][w.train].cars[w.car], w.car); }
    // running letters: the warning, "here is", "next is"
    let rows = 1 + m.stations.len() * 2;
    for ((line, i), t) in &mut stage.trains {
        let r = &m.trains[*line][*i].run;
        let show = if r.chime { 0 } else { let s = |k: usize| m.lines[*line].stations[k]; r.station.map_or(2 + s(r.next) * 2, |k| 1 + s(k) * 2) };
        if t.shown != show && let Some(mut l) = lits.get_mut(&t.led) { t.shown = show; l.base.uv_transform = Affine2::from_scale_angle_translation(Vec2::new(1.0, 1.0 / rows as f32), 0.0, Vec2::new(0.0, show as f32 / rows as f32)); }
    }
}

fn place(c: &shared::metro::Car, car: usize) -> Transform {
    let turn = turned(car);
    Transform::from_xyz(c.x as f32, (c.floor - RAIL) as f32, c.z as f32).with_rotation(Quat::from_euler(EulerRot::YXZ, c.turn as f32 + if turn < 0.0 { PI } else { 0.0 }, (-c.pitch * turn) as f32, 0.0))
}

/// Doors slide, lamps show the way a train goes, and small things are left out far away
fn details(town: Res<Town>, here: Res<Here>, shared: Res<Shared>, wagons: Query<(&Wagon, &Children)>, mut leaves: Query<(&Leaf, &mut Transform)>, mut fine: Query<(&Fine, &mut Visibility), (Without<HeadLamp>, Without<Dest>)>, mut lamps: Query<(&HeadLamp, &mut MeshMaterial3d<Lit>)>, mut dests: Query<(&Dest, &mut Visibility), Without<HeadLamp>>) {
    let Some(at) = here.at else { return };
    for (w, children) in &wagons {
        let t = &town.metro.trains[w.line][w.train];
        let c = &t.cars[w.car];
        let (d, open) = ((c.x - at.x).hypot(c.z - at.z), t.run.open as f32 * 0.62);
        for e in children {
            if let Ok((l, mut p)) = leaves.get_mut(*e) { let z = if l.side == c.door { open * l.way } else { 0.0 }; if p.translation.z != z { p.translation.z = z; } }
            if let Ok((f, mut v)) = fine.get_mut(*e) { v.set_if_neq(if d < f.0 as f64 { Visibility::Inherited } else { Visibility::Hidden }); }
            if let Ok((l, mut m)) = lamps.get_mut(*e) { let to = &shared.lamps[(l.0 != t.run.dir) as usize]; if m.0 != *to { m.0 = to.clone(); } }
            if let Ok((l, mut v)) = dests.get_mut(*e) { v.set_if_neq(if l.0 == t.run.dir { Visibility::Inherited } else { Visibility::Hidden }); }
        }
    }
}

// ---------- light

pub fn smooth(a: f32, b: f32, v: f32) -> f32 { let t = ((v - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }

/// Below the ground the sky fades, then the reflections of a hall take its place; the city is not drawn at all from there
fn light(mut commands: Commands, here: Res<Here>, day: Res<crate::day::Day>, sky: Res<SkyLight>, shared: Res<Shared>, quality: Res<Quality>, mut camera: Query<(Entity, &GlobalTransform, &Transform, &mut EnvironmentMapLight, &mut DistanceFog), With<Camera3d>>, mut sun: Query<(&mut DirectionalLight, &mut Transform), (With<Sun>, Without<Camera3d>)>, mut was: Local<Option<(bool, bool, bool, f32)>>) {
    let (Ok((e, _, t, mut env, mut fog)), Ok((mut sun, mut sun_at))) = (camera.single_mut(), sun.single_mut()) else { return };
    let y = if t.translation.y < super::GARAGE as f32 { 0.0 } else { t.translation.y }; // the garage has its own light
    let riding = matches!(here.place, Some(Place::Car(..)));
    let k = if here.place.is_some() || y < -1.5 { super::depth(y) } else { 0.0 };
    let now = Some((k > 0.5, k > 0.0 && y < -3.4 || riding, y < -6.6, k));
    let (deep, hidden, bottom, _) = now.unwrap();
    // on the stairs the hour of the city still counts
    if *was == now && (k == 0.0 || deep) { return; }
    // from a platform no stairs lead the eye to the sky: there it could only show through a gap beside a tunnel
    if was.is_none_or(|w| (w.1, w.2) != (hidden, bottom)) { commands.entity(e).insert(match (hidden, bottom) { (true, true) => RenderLayers::layer(1), (true, false) => RenderLayers::layer(1).with(2), _ => RenderLayers::layer(0) }); }
    *was = now;
    if deep { *env = shared.room.clone(); } else { *env = sky.0.clone(); env.intensity *= 1.0 - 0.8 * (k * 2.0).min(1.0); }
    // a weak light from above gives people below a shape
    (sun.illuminance, sun.shadow_maps_enabled) = (if deep { 0.9 } else { day.light.sun.max_element() * (1.0 - k) }, !deep);
    sun.color = LinearRgba::from_vec3(if deep { Vec3::new(1.0, 0.82, 0.62) } else { day.light.sun / day.light.sun.max_element().max(1e-4) }).into();
    *sun_at = Transform::default().looking_to(if deep { -Vec3::new(38.0, 120.0, 26.0).normalize() } else { -day.light.dir }, Vec3::Y);
    let day = look::fog(quality.0.values().view, &day.light);
    *fog = if k > 0.0 {
        let FogFalloff::Linear { start, end } = day.falloff else { return };
        let c = day.color.to_linear() * (1.0 - k) + Color::srgb_u8(0x0d, 0x0e, 0x10).to_linear() * k;
        DistanceFog { color: c.with_alpha(1.0).into(), falloff: FogFalloff::Linear { start: start + (60.0 - start) * k, end: end + (420.0 - end) * k }, ..day }
    } else { day };
}

/// People, the sun and the sky are there from below as well
fn layers(mut commands: Commands, new: Query<(Entity, Has<SkyDome>), (Or<(With<SkinnedMesh>, With<Sun>, With<SkyDome>)>, Without<RenderLayers>)>) { for (e, sky) in &new { commands.entity(e).insert(if sky { RenderLayers::layer(0).with(2) } else { both() }); } }

/// Behind the loading screen every kind of material of the metro is drawn once, so that nothing stops for a shader on the first way down
#[derive(Component)]
struct Dummy;
fn warm(mut commands: Commands, mode: Res<State<crate::ui::Mode>>, shared: Res<Shared>, camera: Query<&Transform, With<Camera3d>>, mut lits: ResMut<Assets<Lit>>, mut dummies: Query<(Entity, &mut Transform), (With<Dummy>, Without<Camera3d>)>) {
    if *mode.get() != crate::ui::Mode::Loading { for (e, _) in &dummies { commands.entity(e).despawn(); } return; }
    let Ok(t) = camera.single() else { return };
    let at = |i: usize| Transform::from_translation(t.translation + t.forward() * 6.0 + t.right() * (i as f32 - 4.0) * 0.3).with_rotation(t.rotation);
    if dummies.is_empty() {
        let cut = lits.add(lit(StandardMaterial { alpha_mode: AlphaMode::Mask(0.5), ..default() }, default(), Kind::Hall, 0.0));
        let clear = lits.add(lit(StandardMaterial { base_color: Color::WHITE.with_alpha(0.3), alpha_mode: AlphaMode::Blend, ..default() }, default(), Kind::Hall, 0.0));
        let train = &shared.trains[0];
        for (i, m) in [&train.paint, &train.inner, &train.nose, &shared.glow, &shared.tunnel, &shared.glass, &cut, &clear].into_iter().enumerate() { commands.spawn((Dummy, Mesh3d(shared.plans[0].clone()), MeshMaterial3d(m.clone()), both(), NotShadowReceiver, at(i))); }
    }
    for (i, (_, mut p)) in dummies.iter_mut().enumerate() { *p = at(i); }
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "metro.wesl");
    app.add_plugins(MaterialPlugin::<Lit>::default()).init_resource::<Stage>()
        .add_systems(Startup, prepare)
        .add_systems(Update, (stations, clocks.run_if(bevy::time::common_conditions::on_timer(std::time::Duration::from_millis(200))), tunnels, trains, details, layers, warm).chain().in_set(crate::people::People::After).in_set(Drawn))
        .add_systems(PostUpdate, light.in_set(super::Lit).before(TransformSystems::Propagate));
}
