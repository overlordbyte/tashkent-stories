//! How people look: 51 models in three levels of detail. They are read in the background and kept only while somebody in the street looks like that.

use super::motion::{N, bone::*};
use crate::look::{Solid, solid, with_mips};
use crate::pak::{self, NORMAL};
use bevy::asset::RenderAssetUsages;
use bevy::camera::{primitives::Aabb, visibility::{NoAutoAabb, VisibilityRange}};
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::mesh::{Indices, MeshVertexAttribute, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, VertexFormat};
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, LazyLock};

#[derive(Deserialize, Debug)]
pub struct Who { pub id: String, pub name: String, pub sex: String, pub age: u32, pub about: String, #[serde(default)] pub hat: bool, #[serde(default)] pub police: bool, #[serde(default)] pub medic: bool }
impl Who {
    pub fn woman(&self) -> bool { self.sex == "f" }
    /// Everybody with this look wears the same thing on the head: the hero always, others now and then
    pub(super) fn cap(&self, n: usize) -> bool { !self.hat && (n == 0 || (n * 37 + 11) % 100 < if self.woman() { 5 } else if self.age > 40 { 40 } else { 20 }) }
}
/// Everybody there is; 0 is the main character. The place in this list is what other computers are told.
pub static WHO: LazyLock<Vec<Who>> = LazyLock::new(|| serde_json::from_slice(&pak::read("person/list.json")).expect("the list of people"));

/// How many of them walk in the street and can be chosen; after them come the police officer and the ambulance crew
pub static FOLK: LazyLock<usize> = LazyLock::new(|| WHO.iter().filter(|w| !w.police && !w.medic).count());
/// The PPX officer
pub static OFFICER: LazyLock<u8> = LazyLock::new(|| WHO.iter().position(|w| w.police).expect("the officer") as u8);
/// The two of an ambulance: who drives and the doctor
pub static MEDICS: LazyLock<[u8; 2]> = LazyLock::new(|| { let mut all = WHO.iter().enumerate().filter(|w| w.1.medic).map(|w| w.0 as u8); [(); 2].map(|_| all.next().expect("the ambulance crew")) });
pub fn medic(look: u8) -> bool { MEDICS.contains(&look) }

const HEIGHT: f32 = 1.78;
const TANGENT: MeshVertexAttribute = MeshVertexAttribute::new("Vertex_Tangent", 4, VertexFormat::Snorm8x4);
pub(super) const WEIGHT: MeshVertexAttribute = MeshVertexAttribute::new("Vertex_JointWeight", 6, VertexFormat::Unorm8x4);
pub(super) const JOINT: MeshVertexAttribute = MeshVertexAttribute::new("Vertex_JointIndex", 7, VertexFormat::Uint8x4);

struct Part { mesh: Handle<Mesh>, material: Handle<Solid>, seen: VisibilityRange, shadow: bool }
/// One look, ready to be put on the stage
pub struct Model { /// Joints at 1.78 m, feet on the ground
    pub joints: [Vec3; N], bind: Handle<SkinnedMeshInverseBindposes>, parts: Vec<Part> }

/// The same before the graphics card has it
pub struct Raw { pub(super) joints: [Vec3; N], pub(super) lods: Vec<Vec<RawPart>> }
pub(super) struct RawPart { pub mesh: Mesh, pub base: Image, pub normal: Option<Image>, pub rough: f32, pub cut: bool }

/// A look, and whether with its finest level
type Name = (u8, bool);
#[derive(Resource, Default)]
pub struct Looks { ready: HashMap<Name, (Arc<Model>, f32)>, coming: HashMap<Name, Task<Raw>> }

impl Looks {
    /// The look if it is there; otherwise it is fetched in the background. `fine`: for somebody who is seen from close by, a player.
    pub fn get(&mut self, look: u8, fine: bool) -> Option<Arc<Model>> {
        let name = (look.min(WHO.len() as u8 - 1), fine);
        if let Some((m, unused)) = self.ready.get_mut(&name) { *unused = 0.0; return Some(m.clone()); }
        self.coming.entry(name).or_insert_with(|| AsyncComputeTaskPool::get().spawn(async move { read(name) }));
        None
    }
    /// Waits for it
    pub fn now(&mut self, look: u8, meshes: &mut Assets<Mesh>, images: &mut Assets<Image>, store: &mut Assets<Solid>, binds: &mut Assets<SkinnedMeshInverseBindposes>) -> Arc<Model> {
        if let Some(m) = self.get(look, true) { return m; }
        let name = (look.min(WHO.len() as u8 - 1), true);
        let raw = block_on(self.coming.remove(&name).unwrap());
        let m = Arc::new(finish(raw, true, meshes, images, store, binds));
        self.ready.insert(name, (m.clone(), 0.0));
        m
    }
}

/// Hands over what was read, one look a picture, and forgets looks that nobody has had for a while
pub fn arrive(time: Res<Time>, mut looks: ResMut<Looks>, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut store: ResMut<Assets<Solid>>, mut binds: ResMut<Assets<SkinnedMeshInverseBindposes>>) {
    let done = looks.coming.iter_mut().find_map(|(k, t)| block_on(poll_once(t)).map(|raw| (*k, raw)));
    if let Some((name, raw)) = done {
        looks.coming.remove(&name);
        let m = Arc::new(finish(raw, name.1, &mut meshes, &mut images, &mut store, &mut binds));
        looks.ready.insert(name, (m, 0.0));
    }
    let dt = time.delta_secs();
    looks.ready.retain(|name, (m, unused)| { if Arc::strong_count(m) > 1 { *unused = 0.0; } else { *unused += dt; } *unused < 40.0 || *name == (0, true) });
}

pub fn finish(raw: Raw, fine: bool, meshes: &mut Assets<Mesh>, images: &mut Assets<Image>, store: &mut Assets<Solid>, binds: &mut Assets<SkinnedMeshInverseBindposes>) -> Model {
    let from: &[f32] = if fine { &[0.0, 14.0, 45.0] } else { &[0.0, 16.0] };
    let mut parts = Vec::new();
    for (i, lod) in raw.lods.into_iter().enumerate() {
        let seen = VisibilityRange::abrupt(from[i], from.get(i + 1).copied().unwrap_or(260.0));
        for p in lod {
            let material = StandardMaterial { base_color_texture: Some(images.add(p.base)), normal_map_texture: p.normal.map(|n| images.add(n)), perceptual_roughness: p.rough, reflectance: 0.4,
                alpha_mode: if p.cut { AlphaMode::Mask(0.4) } else { AlphaMode::Opaque }, double_sided: p.cut, cull_mode: if p.cut { None } else { StandardMaterial::default().cull_mode }, ..default() };
            parts.push(Part { mesh: meshes.add(p.mesh), material: store.add(solid(material)), seen: seen.clone(), shadow: from[i] < 40.0 });
        }
    }
    Model { joints: raw.joints, bind: binds.add(raw.joints.map(|p| Mat4::from_translation(-p)).to_vec()), parts }
}

/// A piece of somebody's look
#[derive(Component)]
pub struct Worn;
/// Puts the meshes under a person whose bones are `joints`
pub fn wear(commands: &mut Commands, person: Entity, model: &Model, joints: &[Entity]) {
    let skin = SkinnedMesh { inverse_bindposes: model.bind.clone(), joints: joints.to_vec() };
    // arms and legs may be anywhere around the person, also while lying on the ground
    let room = Aabb::from_min_max(Vec3::new(-1.5, -0.8, -1.5), Vec3::new(1.5, 2.3, 1.5));
    for p in &model.parts {
        let mut e = commands.spawn((Worn, Mesh3d(p.mesh.clone()), MeshMaterial3d(p.material.clone()), Transform::IDENTITY, skin.clone(), (room, NoAutoAabb), p.seen.clone(), ChildOf(person)));
        if !p.shadow { e.insert(NotShadowCaster); }
    }
}

// ---------- reading

#[derive(Default)]
pub(super) struct Shape { pub places: Vec<Vec3>, pub normals: Vec<Vec3>, pub uv: Vec<Vec2>, pub joints: Vec<[u8; 4]>, pub weights: Vec<[u8; 4]>, pub index: Vec<u32> }
/// Changes a material's points and its picture on the way: name of the material, see attire.rs
pub(super) type Change<'a> = &'a mut dyn FnMut(&str, &mut Shape, &mut image::RgbaImage);

fn read((look, fine): Name) -> Raw {
    let who = &WHO[look as usize];
    let cap = who.cap(look as usize).then(|| pak::Parts::<CapHead>::open(&format!("person/{}.cap", who.id)));
    let mut joints = [Vec3::ZERO; N];
    let lods = (if fine { 0 } else { 1 }..3).map(|lod| {
        let mut parts = glb(&pak::read(&format!("person/{}.{lod}.glb", who.id)), &mut joints, cap.as_ref().map(|c| Vec4::from_array(c.head.plane)), None);
        if let Some(c) = &cap { parts.push(cap_part(c, &c.head.kind)); }
        if who.police || who.medic { parts.push(gear(&format!("person/{}.gear", who.id))); }
        parts
    }).collect();
    Raw { joints, lods }
}

#[derive(Deserialize)]
pub(super) struct CapHead { pub kind: String, pub plane: [f32; 4] }

pub(super) fn cap_part(c: &pak::Parts<CapHead>, kind: &str) -> RawPart {
    let n = c.floats(0).len() / 3;
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, c.floats(0).as_chunks::<3>().0.to_vec())
        .with_inserted_attribute(NORMAL, VertexAttributeValues::Snorm8x4(bytemuck::pod_collect_to_vec(c.bytes(1))))
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, c.floats(2).as_chunks::<2>().0.to_vec())
        .with_inserted_attribute(JOINT, VertexAttributeValues::Uint8x4(vec![[HEAD as u8, 0, 0, 0]; n]))
        .with_inserted_attribute(WEIGHT, VertexAttributeValues::Unorm8x4(vec![[255, 0, 0, 0]; n]))
        .with_inserted_indices(Indices::U16(bytemuck::pod_collect_to_vec(c.bytes(3))));
    RawPart { mesh, base: picture(&pak::read(&format!("person/cap.{kind}.webp")), true), normal: None, rough: 0.85, cut: false }
}

#[derive(Deserialize)]
struct GearHead { bones: Vec<String>, colours: Vec<[f32; 5]> }
/// What somebody wears over a uniform, cap, radio, badge and the like, each point fast to one bone. Its colours are a row of small squares
pub(super) fn gear(name: &str) -> RawPart {
    let g = pak::Parts::<GearHead>::open(name);
    let bones: Vec<u8> = g.head.bones.iter().map(|b| match b.as_str() { "head" => HEAD, "spine2" => SPINE2, _ => HIPS } as u8).collect();
    let n = g.floats(0).len() / 3;
    let all = g.head.colours.len() as u32;
    let colours = image::RgbaImage::from_fn(all * 4, 4, |x, _| { let c = g.head.colours[x as usize / 4]; let c = Color::linear_rgb(c[0], c[1], c[2]).to_srgba().to_u8_array(); image::Rgba(c) });
    let mut im = Image::new(Extent3d { width: all * 4, height: 4, depth_or_array_layers: 1 }, TextureDimension::D2, colours.into_raw(), TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    im.sampler = ImageSampler::nearest();
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, g.floats(0).as_chunks::<3>().0.to_vec())
        .with_inserted_attribute(NORMAL, VertexAttributeValues::Snorm8x4(bytemuck::pod_collect_to_vec(g.bytes(1))))
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, g.bytes(2).iter().map(|c| [(*c as f32 + 0.5) / all as f32, 0.5]).collect::<Vec<_>>())
        .with_inserted_attribute(JOINT, VertexAttributeValues::Uint8x4(g.bytes(3).iter().map(|b| [bones[*b as usize], 0, 0, 0]).collect()))
        .with_inserted_attribute(WEIGHT, VertexAttributeValues::Unorm8x4(vec![[255, 0, 0, 0]; n]))
        .with_inserted_indices(Indices::U16(bytemuck::pod_collect_to_vec(g.bytes(4))));
    RawPart { mesh, base: im, normal: None, rough: 0.6, cut: false }
}

/// Something that is carried or stands about, drawn the same way
pub fn thing(name: &str, meshes: &mut Assets<Mesh>, images: &mut Assets<Image>, store: &mut Assets<Solid>) -> (Handle<Mesh>, Handle<Solid>) {
    let mut p = gear(name);
    p.mesh.remove_attribute(JOINT);
    p.mesh.remove_attribute(WEIGHT);
    (meshes.add(p.mesh), store.add(solid(StandardMaterial { base_color_texture: Some(images.add(p.base)), perceptual_roughness: p.rough, reflectance: 0.4, ..default() })))
}

pub(super) fn picture(file: &[u8], gamma: bool) -> Image {
    mapped(&image::load_from_memory(file).expect("a picture of a person").into_rgba8(), gamma)
}
/// With all its smaller copies
pub(super) fn mapped(p: &image::RgbaImage, gamma: bool) -> Image {
    let (w, h) = p.dimensions();
    let mut data = Vec::with_capacity((w * h * 16 / 3) as usize);
    let mips = with_mips(p, w, h, gamma, &mut data);
    let mut im = Image::new_uninit(Extent3d { width: w, height: h, depth_or_array_layers: 1 }, TextureDimension::D2, if gamma { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm }, RenderAssetUsages::RENDER_WORLD);
    im.data = Some(data);
    im.texture_descriptor.mip_level_count = mips;
    im.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { mipmap_filter: ImageFilterMode::Linear, anisotropy_clamp: 4, address_mode_u: ImageAddressMode::Repeat, address_mode_v: ImageAddressMode::Repeat, ..ImageSamplerDescriptor::linear() });
    crate::bc::press(&mut im, 1, false);
    im
}

/// Head and foot of the recordings' person, to which every model is brought
struct Rest { span: f32, foot: f32 }
static REST: LazyLock<Rest> = LazyLock::new(|| {
    #[derive(Deserialize)]
    struct Head { rest: Vec<[f32; 3]> }
    let h: Head = serde_json::from_slice(&pak::read("person/motion.json")).expect("the recordings");
    Rest { span: h.rest[HEAD][1] - h.rest[FOOT][1], foot: h.rest[FOOT][1] }
});

/// The bone above the hips that some models have; it moves with them
const ROOT: usize = N;

/// Bip01_L_Finger12 -> index3L
fn bone(name: &str) -> Option<usize> {
    let s = name.strip_prefix("Bip01_")?;
    let (right, s) = if let Some(s) = s.strip_prefix("L_") { (0, s) } else if let Some(s) = s.strip_prefix("R_") { (1, s) } else {
        return Some(match s { "Pelvis" => HIPS, "Spine" => SPINE, "Spine1" => SPINE1, "Spine2" => SPINE2, "Neck" => NECK, "Head" => HEAD, _ => return None });
    };
    let b = match s {
        "Clavicle" => CLAVICLE, "UpperArm" => UPPER_ARM, "Forearm" => FOREARM, "Hand" => HAND, "Thigh" => THIGH, "Calf" => CALF, "Foot" => FOOT, "Toe0" => TOE,
        _ => { let f = s.strip_prefix("Finger")?.as_bytes(); THUMB + (f[0] - b'0') as usize * 3 + f.get(1).map_or(0, |d| (d - b'0') as usize) }
    };
    Some(side(b, right))
}

/// One level of detail, brought to 1.78 m, one mesh per material. What is above `under` lies under the cap and is cut off.
pub(super) fn glb(file: &[u8], joints: &mut [Vec3; N], under: Option<Vec4>, mut change: Option<Change>) -> Vec<RawPart> {
    let rest = &*REST;
    use serde_json::Value;
    let len = u32::from_le_bytes(file[12..16].try_into().unwrap()) as usize;
    let j: Value = serde_json::from_slice(&file[20..20 + len]).expect("description of a person");
    let data = &file[20 + len + 8..];
    let int = |v: &Value| v.as_u64().unwrap_or(0) as usize;
    let view = |i: usize| { let v = &j["bufferViews"][i]; (&data[int(&v["byteOffset"])..][..int(&v["byteLength"])], int(&v["byteStride"])) };
    // numbers as they stand in the file: 1 for one, 1 / most for whole numbers that stand for a share
    let read = |i: usize, n: usize| -> Vec<f32> {
        let a = &j["accessors"][i];
        let (d, step) = view(int(&a["bufferView"]));
        let (kind, share, start) = (int(&a["componentType"]), a["normalized"] == true, int(&a["byteOffset"]));
        let size = match kind { 5120 | 5121 => 1, 5122 | 5123 => 2, _ => 4 };
        let step = if step == 0 { n * size } else { step };
        let mut out = Vec::with_capacity(int(&a["count"]) * n);
        for k in 0..int(&a["count"]) { for c in 0..n {
            let b = &d[start + k * step + c * size..];
            let (x, most) = match kind {
                5120 => (b[0] as i8 as f32, 127.0), 5121 => (b[0] as f32, 255.0), 5122 => (i16::from_le_bytes([b[0], b[1]]) as f32, 32767.0), 5123 => (u16::from_le_bytes([b[0], b[1]]) as f32, 65535.0),
                5125 => (u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32, 1.0), _ => (f32::from_le_bytes([b[0], b[1], b[2], b[3]]), 1.0),
            };
            out.push(if share { (x / most).max(-1.0) } else { x });
        } }
        out
    };
    let skin = &j["skins"][0];
    let order: Vec<usize> = skin["joints"].as_array().expect("bones").iter().map(|n| j["nodes"][int(n)]["name"].as_str().unwrap_or("")).map(|name| if name == "Bip01" { ROOT } else { bone(name).unwrap_or_else(|| panic!("unknown bone {name}")) }).collect();
    let binds = read(int(&skin["inverseBindMatrices"]), 16);
    let mut at = [Vec3::ZERO; N];
    for (k, m) in order.iter().zip(binds.as_chunks::<16>().0) { if *k != ROOT { at[*k] = Mat4::from_cols_array(m).inverse().w_axis.truncate(); } }
    let unit = rest.span / (at[HEAD].y - at[FOOT].y);
    let ground = at[FOOT].y.min(at[side(FOOT, 1)].y) * unit - rest.foot;
    let place = |p: Vec3| p * unit - Vec3::Y * ground;
    debug_assert!(place(at[HEAD]).y < HEIGHT);
    *joints = at.map(place);

    let mut shapes: BTreeMap<usize, Shape> = BTreeMap::new();
    for p in j["meshes"][0]["primitives"].as_array().expect("a mesh") {
        let a = |k: &str| int(&p["attributes"][k]);
        let o = shapes.entry(int(&p["material"])).or_default();
        // primitives often share their points, so only those in use are taken
        let index = read(int(&p["indices"]), 1);
        let (pos, normal, uv, joint, weight) = (read(a("POSITION"), 3), read(a("NORMAL"), 3), read(a("TEXCOORD_0"), 2), read(a("JOINTS_0"), 4), read(a("WEIGHTS_0"), 4));
        let mut new: HashMap<usize, u32> = HashMap::new();
        for i in index {
            let i = i as usize;
            let n = *new.entry(i).or_insert_with(|| {
                o.places.push(place(Vec3::from_slice(&pos[i * 3..])));
                o.normals.push(Vec3::from_slice(&normal[i * 3..]).normalize_or(Vec3::Y));
                o.uv.push(Vec2::from_slice(&uv[i * 2..]));
                o.joints.push(std::array::from_fn(|c| (order[joint[i * 4 + c] as usize] % N) as u8));
                o.weights.push(std::array::from_fn(|c| (weight[i * 4 + c] * 255.0 + 0.5) as u8));
                o.places.len() as u32 - 1
            });
            o.index.push(n);
        }
    }
    let file = |t: &Value| -> Option<&[u8]> {
        let t = &j["textures"][t.get("index")?.as_u64()? as usize];
        let source = int(t["extensions"]["EXT_texture_webp"].get("source").unwrap_or(&t["source"]));
        Some(view(int(&j["images"][source]["bufferView"])).0)
    };
    shapes.into_iter().map(|(i, mut s)| {
        let m = &j["materials"][i];
        let base = file(&m["pbrMetallicRoughness"]["baseColorTexture"]).expect("a picture of a person");
        let base = match &mut change { Some(c) => { let mut p = image::load_from_memory(base).expect("a picture of a person").into_rgba8(); c(m["name"].as_str().unwrap_or(""), &mut s, &mut p); mapped(&p, true) } None => picture(base, true) };
        if let Some(plane) = under { s.cut(plane); }
        let normal = file(&m["normalTexture"]).map(|f| picture(f, false));
        RawPart { mesh: s.mesh(normal.is_some()), base, normal, rough: m["pbrMetallicRoughness"]["roughnessFactor"].as_f64().unwrap_or(0.8) as f32, cut: m["alphaMode"] == "MASK" }
    }).collect()
}

fn small(v: Vec3, w: f32) -> [i8; 4] { let v = v * 127.0; [v.x as i8, v.y as i8, v.z as i8, (w * 127.0) as i8] }

impl Shape {
    /// Cuts away what is above the plane
    fn cut(&mut self, plane: Vec4) {
        let height = |p: Vec3| plane.truncate().dot(p) + plane.w;
        let old = std::mem::take(&mut self.index);
        for t in old.chunks_exact(3) {
            let h = [0, 1, 2].map(|k| height(self.places[t[k] as usize]));
            if h.iter().all(|h| *h <= 0.0) { self.index.extend(t); continue; }
            let mut ring = Vec::with_capacity(4);
            for k in 0..3 {
                let (a, b) = (k, (k + 1) % 3);
                if h[a] <= 0.0 { ring.push(t[a]); }
                if (h[a] <= 0.0) != (h[b] <= 0.0) {
                    let u = h[a] / (h[a] - h[b]);
                    let (a, b) = (t[a] as usize, t[b] as usize);
                    let near = if u < 0.5 { a } else { b };
                    self.places.push(self.places[a].lerp(self.places[b], u));
                    self.normals.push(self.normals[a].lerp(self.normals[b], u).normalize_or(Vec3::Y));
                    self.uv.push(self.uv[a].lerp(self.uv[b], u));
                    self.joints.push(self.joints[near]);
                    self.weights.push(self.weights[near]);
                    ring.push(self.places.len() as u32 - 1);
                }
            }
            for k in 2..ring.len() { self.index.extend([ring[0], ring[k - 1], ring[k]]); }
        }
    }

    fn mesh(self, bumps: bool) -> Mesh {
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
        if bumps {
            let (mut along, mut down) = (vec![Vec3::ZERO; self.places.len()], vec![Vec3::ZERO; self.places.len()]);
            for t in self.index.chunks_exact(3) {
                let [a, b, c] = [0, 1, 2].map(|k| t[k] as usize);
                let (e, f, u, v) = (self.places[b] - self.places[a], self.places[c] - self.places[a], self.uv[b] - self.uv[a], self.uv[c] - self.uv[a]);
                let det = u.perp_dot(v);
                if det.abs() < 1e-12 { continue; }
                let (x, y) = ((e * v.y - f * u.y) / det.signum(), (f * u.x - e * v.x) / det.signum());
                for k in [a, b, c] { along[k] += x; down[k] += y; }
            }
            let t = self.normals.iter().zip(along.iter().zip(&down)).map(|(n, (x, y))| {
                let x = (*x - *n * n.dot(*x)).normalize_or(n.any_orthonormal_vector());
                small(x, if n.cross(x).dot(*y) < 0.0 { 1.0 } else { -1.0 })
            }).collect();
            m.insert_attribute(TANGENT, VertexAttributeValues::Snorm8x4(t));
        }
        let n = self.places.len();
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.places.iter().map(|p| p.to_array()).collect::<Vec<_>>());
        m.insert_attribute(NORMAL, VertexAttributeValues::Snorm8x4(self.normals.iter().map(|n| small(*n, 0.0)).collect()));
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv.iter().map(|p| p.to_array()).collect::<Vec<_>>());
        m.insert_attribute(JOINT, VertexAttributeValues::Uint8x4(self.joints));
        m.insert_attribute(WEIGHT, VertexAttributeValues::Unorm8x4(self.weights));
        m.insert_indices(if n > 65535 { Indices::U32(self.index) } else { Indices::U16(self.index.into_iter().map(|i| i as u16).collect()) });
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_has_a_whole_body() {
        for (i, who) in WHO.iter().enumerate() {
            let raw = read((i as u8, i == 0));
            let j = raw.joints;
            assert!((j[HEAD].y - 1.62).abs() < 0.08 && j[FOOT].y > 0.05 && j[FOOT].y < 0.16, "{}: head {} foot {}", who.id, j[HEAD].y, j[FOOT].y);
            assert!(j[HAND].x > 0.2 && j[side(HAND, 1)].x < -0.2 && j[TOE].z > j[FOOT].z, "{} looks the other way", who.id);
            assert_eq!(raw.lods.len(), if i == 0 { 3 } else { 2 });
        }
    }
}
