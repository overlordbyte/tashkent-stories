//! Weapons on the stage: read in the background when somebody first holds one, drawn in the hand with their moving parts.

use super::hold::Hold;
use super::kinds::{Grip, arm};
use crate::look::{Solid, solid, with_mips};
use crate::pak;
use crate::people::{People, Person};
use crate::city::Eye;
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use std::collections::HashMap;

/// A part of the model and what moves it
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Node { Body, Slide, Bolt, Pump, Cylinder, Mag, Lever, Ring }
impl Node { fn of(name: &str) -> Node { match name { "slide" => Node::Slide, "bolt" => Node::Bolt, "pump" => Node::Pump, "cylinder" => Node::Cylinder, "mag" => Node::Mag, "lever" => Node::Lever, "ring" => Node::Ring, _ => Node::Body } } }

struct Raw { parts: Vec<(Node, Vec3, Mesh)>, colour: Image, normal: Image, rough: Image }
struct Model { parts: Vec<(Node, Vec3, Handle<Mesh>)>, material: Handle<Solid> }

#[derive(Resource, Default)]
pub struct Models { ready: HashMap<u8, Model>, coming: HashMap<u8, Task<Raw>>, /// the one taken last stands last
    order: Vec<u8> }
/// Pictures of a weapon take up to 16 MB on the graphics card, so those not used for the longest time are let go
const KEEP: usize = 6;
impl Models {
    /// Fetches it in the background, so that it is there when it is wanted
    pub fn fetch(&mut self, id: u8) { if !arm(id).file.is_empty() && !self.ready.contains_key(&id) { self.coming.entry(id).or_insert_with(|| AsyncComputeTaskPool::get().spawn(async move { read(arm(id).file) })); } }
    /// The weapon as a thing in the world, if it is there already. `bare`: a grenade in the air, without lever and ring
    pub fn put(&mut self, commands: &mut Commands, id: u8, at: Transform, bare: bool) -> Option<Entity> {
        self.fetch(id);
        let m = self.ready.get(&id)?;
        self.order.retain(|o| *o != id);
        self.order.push(id);
        let root = commands.spawn((at, Visibility::default())).id();
        for (node, home, mesh) in m.parts.iter().filter(|p| !bare || !matches!(p.0, Node::Lever | Node::Ring)) { commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(m.material.clone()), Transform::from_translation(*home), Moving { node: *node, home: *home }, ChildOf(root))); }
        Some(root)
    }
}

#[derive(Component)]
pub struct Moving { pub node: Node, home: Vec3 }
/// A weapon in somebody's hand
#[derive(Component)]
struct Held { who: Entity, id: u8 }

pub fn plugin(app: &mut App) { app.init_resource::<Models>().add_systems(Update, arrive.before(People::Think)).add_systems(Update, show.in_set(People::After).after(People::Move)); }

fn arrive(mut models: ResMut<Models>, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut store: ResMut<Assets<Solid>>) {
    let Some((id, raw)) = models.coming.iter_mut().find_map(|(k, t)| block_on(poll_once(t)).map(|r| (*k, r))) else { return };
    models.coming.remove(&id);
    let rough = images.add(raw.rough);
    let material = StandardMaterial { base_color_texture: Some(images.add(raw.colour)), normal_map_texture: Some(images.add(raw.normal)), metallic_roughness_texture: Some(rough.clone()), occlusion_texture: Some(rough), perceptual_roughness: 1.0, metallic: 1.0, double_sided: true, cull_mode: None, ..default() };
    let model = Model { parts: raw.parts.into_iter().map(|(n, h, m)| (n, h, meshes.add(m))).collect(), material: store.add(solid(material)) };
    models.ready.insert(id, model);
    if !models.order.contains(&id) { models.order.push(id); }
    while models.order.len() > KEEP { let old = models.order.remove(0); models.ready.remove(&old); }
}

fn show(mut commands: Commands, hand: Res<super::Hand>, me: Option<Res<crate::people::hero::Me>>, eye: Res<Eye>, mut models: ResMut<Models>, people: Query<(Entity, &Person)>, mut held: Query<(Entity, &Held, &mut Transform, &mut Visibility, &Children)>, mut parts: Query<(&Moving, &mut Transform, &mut Visibility), Without<Held>>) {
    let wants = |p: &Person| p.body.hold.as_ref().filter(|h| h.arm().grip.is_some() && p.body.place.as_vec3().distance(eye.0) < 150.0).map(|h| h.id);
    let mut have = Vec::new();
    for (e, h, mut at, mut seen, children) in &mut held {
        let Some(p) = people.get(h.who).ok().map(|p| p.1).filter(|p| wants(p) == Some(h.id)) else { commands.entity(e).despawn(); continue };
        have.push(h.who);
        let hold = p.body.hold.as_ref().unwrap();
        let (place, turn) = p.body.root;
        *at = Transform::from_translation((place + (turn * hold.pos).as_dvec3()).as_vec3()).with_rotation(turn * hold.quat);
        let shown = hold.visible && !(hand.lens.is_some() && me.as_ref().is_some_and(|m| m.hero == h.who));
        let on = if shown { Visibility::Inherited } else { Visibility::Hidden };
        if *seen != on { *seen = on; }
        if !shown { continue; }
        for c in children { if let Ok((m, mut t, mut seen)) = parts.get_mut(*c) { let (to, on) = place_of(m, hold); if *t != to { *t = to; } let v = if on { Visibility::Inherited } else { Visibility::Hidden }; if *seen != v { *seen = v; } } }
    }
    for (who, p) in &people {
        let Some(id) = wants(p).filter(|_| !have.contains(&who)) else { continue };
        if let Some(e) = models.put(&mut commands, id, Transform::IDENTITY, false) { commands.entity(e).insert((Held { who, id }, Visibility::Hidden)); }
    }
}

fn place_of(m: &Moving, hold: &Hold) -> (Transform, bool) {
    let (p, w, z) = (&hold.parts, hold.arm(), |z: f32| Transform::from_translation(m.home + Vec3::Z * z));
    match m.node {
        Node::Slide => (z(-0.034 * p.jump), true),
        Node::Bolt if w.cycle => { let (q, pivot) = (Quat::from_rotation_z(-p.turn * 1.05), Vec3::new(0.0, 0.07, m.home.z)); (Transform::from_translation(q * (m.home - pivot) + pivot - Vec3::Z * p.out * 0.085).with_rotation(q), true) }
        Node::Bolt => (z(-0.05 * p.jump), true),
        Node::Pump => (z(-0.095 * p.pump), true),
        Node::Cylinder => (Transform::from_translation(m.home).with_rotation(Quat::from_rotation_z(p.cylinder + hold.loading())), true),
        Node::Mag => (Transform::from_translation(m.home - Vec3::new(0.0, 0.17, if w.grip == Some(Grip::Pistol) { 0.03 } else { 0.0 }) * p.away), p.away < 0.98),
        _ => (z(0.0), true),
    }
}

// ---------- reading

fn picture(file: &[u8], gamma: bool) -> Image {
    let p = image::load_from_memory(file).expect("a picture of a weapon").into_rgba8();
    let (w, h) = p.dimensions();
    let mut data = Vec::with_capacity((w * h * 16 / 3) as usize);
    let mips = with_mips(&p, w, h, gamma, &mut data);
    let mut im = Image::new_uninit(Extent3d { width: w, height: h, depth_or_array_layers: 1 }, TextureDimension::D2, if gamma { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm }, RenderAssetUsages::RENDER_WORLD);
    im.data = Some(data);
    im.texture_descriptor.mip_level_count = mips;
    im.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { mipmap_filter: ImageFilterMode::Linear, anisotropy_clamp: 4, address_mode_u: ImageAddressMode::Repeat, address_mode_v: ImageAddressMode::Repeat, ..ImageSamplerDescriptor::linear() });
    crate::bc::press(&mut im, 1, false);
    im
}

/// The numbers of one accessor of a GLB file, `n` for each point
pub fn numbers(j: &serde_json::Value, data: &[u8], i: &serde_json::Value, n: usize) -> Vec<f32> {
    let int = |v: &serde_json::Value| v.as_u64().unwrap_or(0) as usize;
    let a = &j["accessors"][int(i)];
    let v = &j["bufferViews"][int(&a["bufferView"])];
    let (d, step) = (&data[int(&v["byteOffset"])..][..int(&v["byteLength"])], int(&v["byteStride"]));
    let (kind, share, start) = (int(&a["componentType"]), a["normalized"] == true, int(&a["byteOffset"]));
    let size = match kind { 5120 | 5121 => 1, 5122 | 5123 => 2, _ => 4 };
    let step = if step == 0 { n * size } else { step };
    (0..int(&a["count"]) * n).map(|k| {
        let b = &d[start + k / n * step + k % n * size..];
        let (x, most) = match kind {
            5120 => (b[0] as i8 as f32, 127.0), 5121 => (b[0] as f32, 255.0), 5122 => (i16::from_le_bytes([b[0], b[1]]) as f32, 32767.0), 5123 => (u16::from_le_bytes([b[0], b[1]]) as f32, 65535.0),
            5125 => (u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32, 1.0), _ => (f32::from_le_bytes([b[0], b[1], b[2], b[3]]), 1.0),
        };
        if share { (x / most).max(-1.0) } else { x }
    }).collect()
}

fn read(name: &str) -> Raw {
    use serde_json::Value;
    let file = pak::read(&format!("arms/{name}.glb"));
    let len = u32::from_le_bytes(file[12..16].try_into().unwrap()) as usize;
    let j: Value = serde_json::from_slice(&file[20..20 + len]).expect("description of a weapon");
    let data = &file[20 + len + 8..];
    let int = |v: &Value| v.as_u64().unwrap_or(0) as usize;
    let vec = |v: &Value, or: f32| Vec3::from_array(std::array::from_fn(|i| v[i].as_f64().map_or(or, |a| a as f32)));
    let view = |i: usize| { let v = &j["bufferViews"][i]; &data[int(&v["byteOffset"])..][..int(&v["byteLength"])] };
    let read = |i: &Value, n: usize| numbers(&j, data, i, n);
    let parts = j["nodes"].as_array().expect("parts").iter().filter(|n| n.get("mesh").is_some()).map(|n| {
        let p = &j["meshes"][int(&n["mesh"])]["primitives"][0];
        let (scale, a) = (vec(&n["scale"], 1.0), &p["attributes"]);
        let places: Vec<Vec3> = read(&a["POSITION"], 3).chunks_exact(3).map(|v| Vec3::from_slice(v) * scale).collect();
        let normals: Vec<Vec3> = read(&a["NORMAL"], 3).chunks_exact(3).map(|v| Vec3::from_slice(v).normalize_or(Vec3::Y)).collect();
        let uv: Vec<Vec2> = read(&a["TEXCOORD_0"], 2).chunks_exact(2).map(Vec2::from_slice).collect();
        let index: Vec<u32> = read(&p["indices"], 1).into_iter().map(|i| i as u32).collect();
        (Node::of(n["name"].as_str().unwrap_or("")), vec(&n["translation"], 0.0), mesh(places, normals, uv, index))
    }).collect();
    let m = &j["materials"][0];
    let image = |t: &Value, gamma: bool| { let t = &j["textures"][int(&t["index"])]; let source = int(t["extensions"]["EXT_texture_webp"].get("source").unwrap_or(&t["source"])); picture(view(int(&j["images"][source]["bufferView"])), gamma) };
    Raw { parts, colour: image(&m["pbrMetallicRoughness"]["baseColorTexture"], true), normal: image(&m["normalTexture"], false), rough: image(&m["pbrMetallicRoughness"]["metallicRoughnessTexture"], false) }
}

fn mesh(places: Vec<Vec3>, normals: Vec<Vec3>, uv: Vec<Vec2>, index: Vec<u32>) -> Mesh {
    // which way the picture runs along the surface, for its relief
    let (mut along, mut down) = (vec![Vec3::ZERO; places.len()], vec![Vec3::ZERO; places.len()]);
    for t in index.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|k| t[k] as usize);
        let (e, f, u, v) = (places[b] - places[a], places[c] - places[a], uv[b] - uv[a], uv[c] - uv[a]);
        let det = u.perp_dot(v);
        if det.abs() < 1e-12 { continue; }
        let (x, y) = ((e * v.y - f * u.y) * det.signum(), (f * u.x - e * v.x) * det.signum());
        for k in [a, b, c] { along[k] += x; down[k] += y; }
    }
    let tangents: Vec<[f32; 4]> = normals.iter().zip(along.iter().zip(&down)).map(|(n, (x, y))| { let x = (*x - *n * n.dot(*x)).normalize_or(n.any_orthonormal_vector()); x.extend(if n.cross(x).dot(*y) < 0.0 { 1.0 } else { -1.0 }).to_array() }).collect();
    let flat = |v: Vec<Vec3>| v.into_iter().map(|p| p.to_array()).collect::<Vec<_>>();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, flat(places)).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, flat(normals)).with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tangents)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv.into_iter().map(|p| p.to_array()).collect::<Vec<_>>()).with_inserted_indices(Indices::U32(index))
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::kinds::ARMS;

    #[test]
    fn every_weapon_has_its_model() {
        for w in ARMS.iter().filter(|w| !w.file.is_empty()) {
            let r = read(w.file);
            assert!(r.parts.iter().any(|p| p.0 == Node::Body), "{}", w.file);
            println!("{}: {:?}", w.file, r.parts.iter().map(|p| p.0).collect::<Vec<_>>());
        }
    }
}
