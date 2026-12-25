//! How vehicles look. A model is read from the packs the first time somebody needs it, on another thread, so that no picture waits for it.
//! After weld.js of the browser game: everything plain on a vehicle (trim, seats, chrome, tyres) is one mesh with one material that all vehicles share.
//! Its colour stands in the points; how rough and how metallic it is, in the place where a small table is read. What is left are paint, lamps, glass and pictures.

use crate::car::{Cabin, KINDS, Ride};
use crate::look::{Solid, solid, with_mips};
use crate::tuning::dress::{self, Coat, Paint};
use crate::pak;
use crate::ui::Mode;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use shared::physics::Entry;
use shared::style::{Part, Style};
use std::collections::{BTreeMap, HashMap};
use std::f32::consts::PI;
use std::sync::Arc;

/// Metres from the eye at which the lighter copies take over
pub const NEAR: [f32; 4] = [0.0, 28.0, 90.0, 700.0];
/// Seconds after which a model that nobody drives any more gives its memory back
const IDLE: f32 = 60.0;

/// What a mesh is covered with. The lamps are parted into left and right, for the indicators
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Skin { Plain, Paint, Tail(bool), Head(bool), Brake, Own(usize), /// a rim that was chosen in the garage
    Metal }

/// Parts that move by themselves: what stands still, the driver's door, the steering wheel, a front and a rear wheel
pub const BODY: usize = 0;
pub const DOOR: usize = 1;
const STEER: usize = 2;
pub const WHEEL: usize = 3;
const REAR: usize = 4;
/// The wheels once more in pieces, front and rear, for those who want other rims: tyre and brake disc, all but the rim, the rim alone in white
const TYRE: usize = 5;
const REST: usize = 7;
pub const RIM: usize = 9;
/// Bonnet, boot and bumpers by themselves, for a vehicle that has been in a crash; on a whole one they belong to the body
pub const LIDS: usize = 11;
pub const PARTS: usize = 15;

/// A mesh as plain numbers
#[derive(Default, Clone)]
pub struct Heap { pub p: Vec<[f32; 3]>, pub n: Vec<u8>, pub c: Vec<u8>, pub uv: Vec<f32>, pub i: Vec<u32>, /// how far each point gives way in a crash, of 255; only for `Apart`
    pub give: Vec<u8> }
impl Heap {
    pub fn point(&mut self, p: Vec3, n: Vec3, c: [u8; 4], uv: [f32; 2]) {
        let n = n.normalize_or(Vec3::Y) * 127.0;
        self.p.push(p.to_array());
        self.n.extend([n.x as i8 as u8, n.y as i8 as u8, n.z as i8 as u8, 0]);
        self.c.extend(c);
        self.uv.extend(uv);
    }
    /// Everything of another one
    pub fn join(&mut self, o: &Heap) {
        let from = self.p.len() as u32;
        self.p.extend(&o.p);
        self.n.extend(&o.n);
        self.c.extend(&o.c);
        self.uv.extend(&o.uv);
        self.give.extend(&o.give);
        self.i.extend(o.i.iter().map(|i| from + i));
    }
    /// One of Bevy's own shapes, in one colour
    pub fn add(&mut self, m: &Mesh, t: Transform, c: [u8; 4], uv: [f32; 2]) {
        let from = self.p.len() as u32;
        let (Some(VertexAttributeValues::Float32x3(p)), Some(VertexAttributeValues::Float32x3(n)), Some(i)) = (m.attribute(Mesh::ATTRIBUTE_POSITION), m.attribute(Mesh::ATTRIBUTE_NORMAL), m.indices()) else { return };
        for (p, n) in p.iter().zip(n) { self.point(t.transform_point(Vec3::from_array(*p)), t.rotation * (Vec3::from_array(*n) / t.scale), c, uv); }
        self.i.extend(i.iter().map(|i| from + i as u32));
    }
    pub fn mesh(self) -> Mesh { pak::build(self.p, &self.n, &self.c, self.uv, self.i).0 }
}

struct Lod<T> { parts: [Vec<(Skin, T)>; PARTS], /// where the door and the steering wheel turn
    hinge: [Vec3; 2] }
struct Raw { lods: Vec<Lod<Mesh>>, paint: StandardMaterial, paint_picture: Option<Image>, own: Vec<(StandardMaterial, Option<Image>)>, glass: Option<usize>, tyres: [Vec2; 2] }

/// The shape of a model for those who bend it: lids and bumpers by themselves, wheels without their rubber. Doors and lids are measured from the vehicle's origin, wheels from their middle
pub struct Apart { pub lods: Vec<[Vec<(Skin, Heap)>; PARTS]>, /// where the bonnet, the boot and the bumpers turn
    pub lids: [Vec3; 4], /// and the door, in each level of detail
    pub doors: Vec<Vec3>, pub glass: Option<usize> }

struct Detail { parts: [Vec<(Skin, Handle<Mesh>)>; PARTS] }
pub struct Model { details: Vec<Detail>, hinge: [Vec3; 2], paint: StandardMaterial, own: Vec<Handle<Solid>>, /// which of them the windows are
    glass: Option<usize>, /// inner radius and half width of the tyres, front and rear
    tyres: [Vec2; 2] }

/// All vehicles that have been needed so far, in the order of `KINDS`
#[derive(Resource)]
pub struct Garage {
    models: Vec<Option<Arc<Model>>>, /// seconds since a vehicle of this kind was last there
    idle: Vec<f32>, tasks: HashMap<usize, Task<Raw>>, aparts: HashMap<usize, Arc<Apart>>, taking: HashMap<usize, Task<Apart>>, /// what a burnt-out wreck is covered with
    pub burnt: Handle<Solid>,
    figures: [Handle<Mesh>; 2], plain: Handle<Solid>, /// off, on, braking, indicator
    tail: [Handle<Solid>; 5], head: [Handle<Solid>; 3], paints: HashMap<(usize, u32), Handle<Solid>>, same: HashMap<[u32; 9], Handle<Solid>>, bar: Bar,
    /// for tuned vehicles: paints by group, colour and finish, metals of the rims, dark glass, drawn rims by vehicle, axle, style and detail
    coats: HashMap<(usize, [u8; 3], u8), Paint>, metals: HashMap<u8, Handle<Solid>>, tints: HashMap<(usize, u8), Handle<Solid>>, rims: HashMap<(u8, usize, u8, usize), Handle<Mesh>>, wings: HashMap<(u8, u8), [Option<Handle<Mesh>>; 2]>,
}

// ---------- reading a model

const GLASS: [&str; 3] = ["glass", "lens", "redlens"];

/// Roughness and metalness as a place in the table
pub fn place(rough: f32, metal: f32) -> [f32; 2] { [rough, metal].map(|v| (v.clamp(0.0, 1.0) * 63.0 + 0.5) / 64.0) }
pub fn colour8(c: [f32; 4]) -> [u8; 4] { c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8) }

fn picture(bytes: &[u8], grey: Option<&[[f32; 2]]>) -> Image {
    let mut im = image::load_from_memory_with_format(bytes, image::ImageFormat::WebP).expect("a picture of a vehicle").into_rgba8();
    if let Some(uv) = grey { // the painted colour is taken out, so that the body can have any
        let luma = |p: &image::Rgba<u8>| { let c = Color::srgb_u8(p[0], p[1], p[2]).to_linear(); 0.21 * c.red + 0.72 * c.green + 0.07 * c.blue };
        let (w, h) = im.dimensions();
        let mut all: Vec<f32> = uv.iter().step_by(7).map(|u| luma(im.get_pixel(((u[0].rem_euclid(1.0) * w as f32) as u32).min(w - 1), ((u[1].rem_euclid(1.0) * h as f32) as u32).min(h - 1)))).collect();
        all.sort_by(f32::total_cmp);
        let top = all.get(all.len() * 6 / 10).copied().unwrap_or(1.0).max(0.01);
        for p in im.pixels_mut() { let v = (luma(p) / top).clamp(0.4, 1.0); let v = (Color::linear_rgb(v, v, v).to_srgba().red * 255.0) as u8; p.0 = [v, v, v, p[3]]; }
    }
    let (w, h) = im.dimensions();
    let mut data = Vec::new();
    let mips = with_mips(im.as_raw(), w, h, true, &mut data);
    let mut out = Image::new_uninit(Extent3d { width: w, height: h, depth_or_array_layers: 1 }, TextureDimension::D2, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    out.data = Some(data);
    out.texture_descriptor.mip_level_count = mips;
    out.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: ImageAddressMode::Repeat, address_mode_v: ImageAddressMode::Repeat, mipmap_filter: ImageFilterMode::Linear, anisotropy_clamp: 4, ..ImageSamplerDescriptor::linear() });
    crate::bc::press(&mut out, 1, false);
    out
}

/// Seats, floor, dashboard and steering wheel for models that came without them, as fitOut in car.js
fn fit_out(e: &Entry, parts: &mut [BTreeMap<Skin, Heap>; PARTS]) {
    let Some(fit) = &e.fit else { return };
    let v = |a: [f64; 3]| Vec3::from_array(a.map(|v| v as f32));
    let (cloth, dark) = (([0.024, 0.031, 0.040, 1.0], 0.9), ([0.0075, 0.0086, 0.0103, 1.0], 0.7));
    let mut put = |part: usize, mesh: Mesh, t: Transform, (c, rough): ([f32; 4], f32)| {
        parts[part].entry(Skin::Plain).or_default().add(&mesh, t, colour8(c), place(rough, 0.0));
    };
    let cube = |w: f32, h: f32, d: f32| Mesh::from(Cuboid::new(w, h, d));
    let at = |x: f32, y: f32, z: f32, tilt: f32| Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_x(tilt));
    if let Some([y, w, a, b]) = fit.floor.map(|f| f.map(|v| v as f32)) { put(BODY, cube(w, 0.04, b - a), at(0.0, y, (a + b) / 2.0, 0.0), dark); }
    for s in &fit.seats {
        let (x, y, z) = (s[0] as f32, s[1] as f32, s[2] as f32);
        put(BODY, cube(0.46, 0.12, 0.46), at(x, y - 0.04, z + 0.10, -0.10), cloth);
        put(BODY, cube(0.44, 0.54, 0.11), at(x, y + 0.24, z - 0.20, -0.20), cloth);
        put(BODY, cube(0.24, 0.15, 0.08), at(x, y + 0.60, z - 0.27, -0.12), cloth);
        if let Some(base) = s.get(3).map(|b| *b as f32) { put(BODY, cube(0.34, y - 0.1 - base, 0.34), at(x, (y - 0.1 + base) / 2.0, z + 0.08, 0.0), dark); }
    }
    let (hub, r, tilt) = (Vec3::new(e.wheel.x as f32, e.wheel.y as f32, e.wheel.z as f32), e.wheel.r as f32, e.steer_tilt as f32);
    if let Some(d) = fit.dash.map(v) { put(BODY, cube(d.x, 0.17, 0.30), at(0.0, d.y - 0.06, d.z, 0.12), dark); put(BODY, cube(0.36, 0.10, 0.05), at(hub.x, d.y + 0.04, d.z - 0.13, -0.35), dark); }
    let lean = Quat::from_rotation_x(tilt);
    let turned = |t: Transform| Transform { translation: hub + lean * t.translation, rotation: lean * t.rotation, scale: t.scale };
    let up = Quat::from_rotation_x(PI / 2.0); // a ring lies flat in Bevy and stands in three.js
    put(STEER, Torus { minor_radius: 0.014, major_radius: r }.mesh().minor_resolution(8).major_resolution(28).build(), turned(Transform::from_rotation(up)), dark);
    put(STEER, cube(r * 1.95, 0.03, 0.014), turned(Transform::IDENTITY), dark);
    put(STEER, cube(0.03, r, 0.014), turned(Transform::from_xyz(0.0, -r / 2.0, 0.0)), dark);
    put(STEER, Cylinder::new(0.045, 0.03).mesh().resolution(14).build(), turned(Transform::from_rotation(up)), dark);
    let column = Quat::from_rotation_x(PI / 2.0 + tilt);
    put(BODY, Cylinder::new(0.022, 0.34).mesh().resolution(8).build(), Transform { translation: hub + column * (Vec3::Y * 0.18), rotation: column, scale: Vec3::ONE }, dark);
}

fn read(e: &Entry) -> Raw {
    let (heaps, mut raw, off, _) = gather(e, false);
    raw.lods = heaps.into_iter().zip(off).map(|(l, off)| {
        let mut k = 0;
        Lod { hinge: l.hinge, parts: l.parts.map(|set| {
            let off = off[k];
            k += 1;
            set.into_iter().map(|(skin, mut h)| { for v in &mut h.p { *v = (Vec3::from_array(*v) - off).to_array(); } (skin, h.mesh()) }).collect()
        }) }
    }).collect();
    raw
}
/// The same once more in pieces; the pictures are left out
pub fn take_apart(e: &Entry) -> Apart {
    let (heaps, raw, off, lids) = gather(e, true);
    Apart { lids, glass: raw.glass, doors: off.iter().map(|o| o[DOOR]).collect(), lods: heaps.into_iter().zip(off).map(|(l, off)| {
        let mut parts = l.parts;
        for (k, set) in parts.iter_mut().enumerate().filter(|k| (WHEEL..LIDS).contains(&k.0)) { for v in set.iter_mut().flat_map(|h| &mut h.1.p) { *v = (Vec3::from_array(*v) - off[k]).to_array(); } }
        parts
    }).collect() }
}

/// Reads all levels of detail. Everything is still measured from the vehicle's origin; the third answer says from where each part should be
fn gather(e: &Entry, apart: bool) -> (Vec<Lod<Heap>>, Raw, Vec<[Vec3; PARTS]>, [Vec3; 4]) {
    use serde_json::Value;
    let num = |v: &Value, or: f64| v.as_f64().unwrap_or(or);
    let vec = |v: &Value, or: f32| Vec3::from_array(std::array::from_fn(|i| v[i].as_f64().map_or(or, |a| a as f32)));
    let mut out = Raw { lods: Vec::new(), paint: StandardMaterial::default(), paint_picture: None, own: Vec::new(), glass: None, tyres: [Vec2::ZERO; 2] };
    let mut names: Vec<String> = Vec::new(); // of `own`
    let mut painted = false;
    let (mut heaps, mut offs, mut lids) = (Vec::new(), Vec::new(), [Vec3::ZERO; 4]);
    for lod in 0..3 {
        let bytes = pak::read(&format!("car/{}.lod{lod}.glb", e.file()));
        let len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let j: Value = serde_json::from_slice(&bytes[20..20 + len]).expect("the description of a vehicle");
        let data = &bytes[20 + len + 8..];
        let view = |i: usize| { let v = &j["bufferViews"][i]; let at = num(&v["byteOffset"], 0.0) as usize; (at, num(&v["byteLength"], 0.0) as usize, v["byteStride"].as_u64()) };
        let read = |i: usize| -> Vec<f32> {
            let a = &j["accessors"][i];
            let n = match a["type"].as_str() { Some("SCALAR") => 1, Some("VEC2") => 2, _ => 3 };
            let (kind, whole) = (a["componentType"].as_u64().unwrap(), a["normalized"] == true);
            let size = match kind { 5120 | 5121 => 1, 5122 | 5123 => 2, _ => 4 };
            let (at, _, stride) = view(a["bufferView"].as_u64().unwrap() as usize);
            let (start, step) = (at + num(&a["byteOffset"], 0.0) as usize, stride.map_or(n * size, |s| s as usize));
            let count = a["count"].as_u64().unwrap() as usize;
            let mut out = Vec::with_capacity(count * n);
            for k in 0..count { for c in 0..n {
                let b = &data[start + k * step + c * size..];
                let (x, most) = match kind {
                    5120 => (b[0] as i8 as f32, 127.0), 5121 => (b[0] as f32, 255.0),
                    5122 => (i16::from_le_bytes([b[0], b[1]]) as f32, 32767.0), 5123 => (u16::from_le_bytes([b[0], b[1]]) as f32, 65535.0),
                    5125 => (u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32, 1.0), _ => (f32::from_le_bytes([b[0], b[1], b[2], b[3]]), 1.0),
                };
                out.push(if whole { (x / most).max(-1.0) } else { x });
            } }
            out
        };
        // material: skin, colour and place in the table; None is not drawn. A lamp's skin is settled triangle by triangle
        let mut sheets: Vec<(usize, Option<usize>)> = Vec::new(); // own skin (usize::MAX: the paint) and its picture
        let skins: Vec<Option<(Skin, [u8; 4], [f32; 2], bool)>> = j["materials"].as_array().expect("materials").iter().map(|m| {
            let name = m["name"].as_str().unwrap_or("");
            let p = &m["pbrMetallicRoughness"];
            let c: [f32; 4] = std::array::from_fn(|i| num(&p["baseColorFactor"][i], 1.0) as f32);
            let (rough, metal) = (num(&p["roughnessFactor"], 1.0) as f32, num(&p["metallicFactor"], 1.0) as f32);
            let coat = &m["extensions"]["KHR_materials_clearcoat"];
            let glass = GLASS.contains(&name);
            let texture = p["baseColorTexture"]["index"].as_u64().map(|t| { let t = &j["textures"][t as usize]; t["extensions"]["EXT_texture_webp"]["source"].as_u64().or(t["source"].as_u64()).unwrap() as usize });
            let made = || StandardMaterial {
                base_color: LinearRgba::from_f32_array(c).into(), perceptual_roughness: rough, metallic: metal,
                clearcoat: num(&coat["clearcoatFactor"], 0.0) as f32, clearcoat_perceptual_roughness: num(&coat["clearcoatRoughnessFactor"], 0.0) as f32,
                alpha_mode: if glass || m["alphaMode"] == "BLEND" { AlphaMode::Blend } else if m["alphaMode"] == "MASK" { AlphaMode::Mask(num(&m["alphaCutoff"], 0.5) as f32) } else { AlphaMode::Opaque },
                double_sided: true, cull_mode: None, ..default()
            };
            const WHITE: [u8; 4] = [255; 4];
            Some(match name {
                "lens" if lod > 0 => return None,
                "paint" => {
                    if !painted { painted = true; out.paint = made(); if let Some(t) = texture { sheets.push((usize::MAX, Some(t))); } }
                    (Skin::Paint, WHITE, [0.0; 2], texture.is_some())
                }
                "tail" | "tailL" | "tailR" | "lampsR" => (Skin::Tail(true), WHITE, [0.0; 2], false),
                "redlens" if lod > 0 => (Skin::Tail(true), WHITE, [0.0; 2], false),
                "head" | "lamps" => (Skin::Head(true), WHITE, [0.0; 2], false),
                "brake" => (Skin::Brake, WHITE, [0.0; 2], false),
                _ if !glass && texture.is_none() && num(&coat["clearcoatFactor"], 0.0) <= 0.05 && m["alphaMode"] != "BLEND" => (Skin::Plain, colour8(c), place(rough, metal), false),
                _ => {
                    let k = names.iter().position(|n| n == name).unwrap_or_else(|| { names.push(name.into()); out.own.push((made(), None)); if texture.is_some() { sheets.push((names.len() - 1, texture)); } names.len() - 1 });
                    (Skin::Own(k), WHITE, [0.0; 2], texture.is_some())
                }
            })
        }).collect();
        let mut parts: [BTreeMap<Skin, Heap>; PARTS] = default();
        let mut rubber: [Vec<Vec3>; 2] = default();
        let mut around = [(Vec3::MAX, Vec3::MIN); PARTS];
        for n in j["nodes"].as_array().expect("nodes") {
            let Some(mesh) = n["mesh"].as_u64() else { continue };
            let (scale, at) = (vec(&n["scale"], 1.0), vec(&n["translation"], 0.0));
            let part = match n["name"].as_str() { Some("wheel" | "wheelF") => WHEEL, Some("wheelR") => REAR, Some("doorFL" | "crank") => DOOR, Some("steer" | "fork") => STEER, Some("bonnet") if apart => LIDS, Some("boot") if apart => LIDS + 1, Some("bumpF") if apart => LIDS + 2, Some("bumpR") if apart => LIDS + 3, _ => BODY };
            let part = if lod == 2 && part == STEER && e.spec.bike.is_none() || lod == 2 && part == DOOR { BODY } else { part };
            for p in j["meshes"][mesh as usize]["primitives"].as_array().expect("primitives") {
                let m = p["material"].as_u64().unwrap() as usize;
                let Some((skin, colour, spot, textured)) = skins[m] else { continue };
                let index = read(p["indices"].as_u64().unwrap() as usize);
                if index.is_empty() { continue; }
                let name = j["materials"][m]["name"].as_str().unwrap_or("");
                if apart && name == "rubber" && (part == WHEEL || part == REAR) { continue; }
                let give = match name { "glass" => 204, "seat" | "trim" => 115, _ => 255 };
                let get = |k: &str| p["attributes"][k].as_u64().map(|a| read(a as usize));
                let (places, normals, uv) = (get("POSITION").unwrap(), get("NORMAL").unwrap(), get("TEXCOORD_0").filter(|_| textured));
                let places: Vec<Vec3> = places.chunks_exact(3).map(|v| Vec3::from_slice(v) * scale + at).collect();
                for v in &places { around[part] = (around[part].0.min(*v), around[part].1.max(*v)); }
                let mut add = |part: usize, skin: Skin, colour: [u8; 4], index: &mut dyn Iterator<Item = u32>| {
                    let o = parts[part].entry(skin).or_default();
                    let from = o.p.len() as u32;
                    for (i, (p, n)) in places.iter().zip(normals.chunks_exact(3)).enumerate() { o.point(*p, Vec3::from_slice(n) / scale, colour, uv.as_ref().map_or(spot, |u| [u[i * 2], u[i * 2 + 1]])); if apart { o.give.push(give); } }
                    o.i.extend(index.map(|i| from + i));
                };
                if let Skin::Tail(_) | Skin::Head(_) = skin { // front or back, left or right
                    let one = j["materials"][m]["name"] == "lamps";
                    let kind = |t: &[f32]| { let c = t.iter().map(|i| places[*i as usize]).sum::<Vec3>() / 3.0; if one { if c.z < 0.0 { Skin::Tail(c.x > 0.0) } else { Skin::Head(c.x > 0.0) } } else if let Skin::Tail(_) = skin { Skin::Tail(c.x > 0.0) } else { Skin::Head(c.x > 0.0) } };
                    for k in [Skin::Tail(true), Skin::Tail(false), Skin::Head(true), Skin::Head(false)] {
                        let some: Vec<u32> = index.chunks_exact(3).filter(|t| kind(t) == k).flatten().map(|i| *i as u32).collect();
                        if !some.is_empty() { add(part, k, colour, &mut some.into_iter()); }
                    }
                } else { add(part, skin, colour, &mut index.iter().map(|i| *i as u32)); }
                if lod < 2 && (part == WHEEL || part == REAR) {
                    let rear = part - WHEEL;
                    let mut also = |to: usize, colour: [u8; 4]| add(to + rear, skin, colour, &mut index.iter().map(|i| *i as u32));
                    if name == "rubber" || name == "disc" { also(TYRE, colour); }
                    if name.starts_with("rim") { also(RIM, [255; 4]); } else { also(REST, colour); }
                    if name == "rubber" && lod == 0 { rubber[rear].extend(&places); }
                }
            }
        }
        for (own, t) in sheets {
            if apart { break; }
            let Some((at, n, _)) = t.map(|t| view(j["images"][t]["bufferView"].as_u64().unwrap() as usize)) else { continue };
            if own == usize::MAX {
                let uv: Vec<[f32; 2]> = parts[BODY].get(&Skin::Paint).map_or(Vec::new(), |h| h.uv.as_chunks::<2>().0.to_vec());
                out.paint_picture = Some(picture(&data[at..at + n], (e.id != "bus").then_some(&uv[..])));
            } else { out.own[own].1 = Some(picture(&data[at..at + n], None)); }
        }
        if e.police() { for p in &mut parts { if let Some(h) = p.get_mut(&Skin::Paint) { livery(h); } } }
        let steering = around[STEER];
        if lod < 2 { fit_out(e, &mut parts); }
        if apart { for h in parts.iter_mut().flat_map(|p| p.values_mut()) { h.give.resize(h.p.len(), 255); } }
        let middle = |k: usize| (around[k].0 + around[k].1) / 2.0;
        let steer = if e.fit.is_some() || e.spec.bike.is_some() { Vec3::new(e.wheel.x as f32, e.wheel.y as f32, e.wheel.z as f32) } else if steering.0.x < 1e9 { middle(STEER) } else { Vec3::ZERO };
        let door = if let Some(l) = e.spec.bike.as_ref().and_then(|b| b.legs.as_ref()) { Vec3::from_array(l.at.map(|v| v as f32)) } else if around[DOOR].0.x < 1e9 { Vec3::new(around[DOOR].0.x + 0.12, 0.0, around[DOOR].1.z) } else { Vec3::ZERO };
        let axles = [middle(WHEEL), middle(REAR)];
        let off: [Vec3; PARTS] = std::array::from_fn(|k| match k { DOOR => door, STEER => steer, WHEEL..LIDS => axles[(k - WHEEL) % 2], _ => Vec3::ZERO });
        for (r, all) in rubber.iter().enumerate().filter(|r| !r.1.is_empty()) { // as `tyre` in look.js
            let (mut low, mut high, mut x) = (f32::MAX, 0f32, (f32::MAX, f32::MIN));
            for p in all { let p = *p - axles[r]; let d = p.y.hypot(p.z); (low, high, x) = (low.min(d), high.max(d), (x.0.min(p.x), x.1.max(p.x))); }
            out.tyres[r] = Vec2::new(if low > high * 0.5 && low < high * 0.86 { low } else { high * 0.68 }, ((x.1 - x.0) / 2.0).max(0.05));
        }
        if lod == 0 { for (i, l) in lids.iter_mut().enumerate() { let (a, b) = around[LIDS + i]; if a.x < 1e9 { *l = match i { 0 => Vec3::new(0.0, b.y, a.z), 1 => Vec3::new(0.0, b.y, b.z), _ => (a + b) / 2.0 }; } } }
        out.glass = names.iter().position(|n| n == "glass");
        heaps.push(Lod { parts: parts.map(|set| set.into_iter().collect()), hinge: [door, steer] });
        offs.push(off);
    }
    if e.police() { out.paint_picture = Some(picture(&pak::read("police/livery.webp"), None)); }
    (heaps, out, offs, lids)
}

/// Lays the police livery flat on the painted panels, as wrapPaint in cruiser.js: every triangle takes the side it faces most
fn livery(h: &mut Heap) {
    // the picture: 1024 x 1024, two sides of 312 lines with 4.6 m along them, and the top below
    const ROW: f32 = 312.0 / 1024.0;
    const LONG: f32 = 4.6;
    let (high, wide) = (LONG * ROW, LONG * (1.0 - 2.0 * ROW));
    let old = std::mem::take(h);
    let mut seen: HashMap<(u32, u8), u32> = HashMap::new();
    for t in old.i.chunks_exact(3) {
        let q = [0, 1, 2].map(|k| Vec3::from_array(old.p[t[k] as usize]));
        let n = (q[1] - q[0]).cross(q[2] - q[0]).normalize_or_zero();
        let a = n.abs();
        let face = if a.x > a.z * 0.62 && a.x > a.y * 0.8 { if n.x > 0.0 { 0 } else { 1 } } else if a.y > a.z * 0.9 && n.y > 0.0 { 2 } else { 3 };
        for (k, w) in t.iter().zip(q) {
            let id = *seen.entry((*k, face)).or_insert_with(|| {
                let i = *k as usize;
                let u = w.z / LONG + 0.5;
                let uv = match face { 0 => [1.0 - u, ROW * (2.0 - w.y / high)], 1 => [u, ROW * (1.0 - w.y / high)], 2 => [u, 2.0 * ROW + (0.5 - w.x / wide) * (1.0 - 2.0 * ROW)], _ => [0.5, 0.004] };
                h.p.push(old.p[i]);
                h.n.extend(&old.n[i * 4..i * 4 + 4]);
                h.c.extend(&old.c[i * 4..i * 4 + 4]);
                h.uv.extend(uv);
                h.p.len() as u32 - 1
            });
            h.i.push(id);
        }
    }
}

/// The lights on the roof of a patrol car
struct Bar { base: Handle<Mesh>, half: Handle<Mesh>, flare: Handle<Mesh>, dark: Handle<Solid>, /// red and blue, dark and lit
    lamp: [[Handle<Solid>; 2]; 2], glow: [Handle<Solid>; 2] }
impl Bar {
    fn new(store: &mut Assets<Solid>, images: &mut Assets<Image>, meshes: &mut Assets<Mesh>) -> Bar {
        let round = image::RgbaImage::from_fn(64, 64, |x, y| { // a soft spot
            let r = Vec2::new(x as f32 - 31.5, y as f32 - 31.5).length() / 32.0;
            let v = [(0.0, 1.0), (0.18, 0.55), (0.5, 0.13), (1.0, 0.0), (9.0, 0.0)].windows(2).find(|w| r <= w[1].0).map_or(0.0, |w| w[0].1 + (w[1].1 - w[0].1) * (r - w[0].0) / (w[1].0 - w[0].0));
            image::Rgba([255, 255, 255, (v * 255.0) as u8])
        });
        let round = images.add(Image::new(Extent3d { width: 64, height: 64, depth_or_array_layers: 1 }, TextureDimension::D2, round.into_raw(), TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD));
        let mut lamp = |c: [f32; 3], glow: [f32; 3]| store.add(solid(StandardMaterial { base_color: Color::linear_rgb(c[0], c[1], c[2]), perceptual_roughness: 0.25, emissive: LinearRgba::rgb(glow[0], glow[1], glow[2]), ..default() }));
        let lamp = [[lamp([0.22, 0.01, 0.01], [0.0; 3]), lamp([0.9, 0.05, 0.03], [5.0, 0.25, 0.15])], [lamp([0.01, 0.02, 0.24], [0.0; 3]), lamp([0.05, 0.12, 0.9], [0.3, 0.8, 5.5])]];
        let mut glow = |c: [f32; 3]| store.add(solid(StandardMaterial { base_color: Color::linear_rgba(c[0], c[1], c[2], 0.75), base_color_texture: Some(round.clone()), unlit: true, alpha_mode: AlphaMode::Add, fog_enabled: false, cull_mode: None, ..default() }));
        let glow = [glow([1.0, 0.05, 0.02]), glow([0.05, 0.16, 1.0])];
        Bar { base: meshes.add(Cuboid::new(1.06, 0.045, 0.2)), half: meshes.add(Cuboid::new(0.46, 0.085, 0.17)), flare: meshes.add(Rectangle::new(1.0, 1.0)), dark: store.add(solid(StandardMaterial { base_color: Color::srgb_u8(0x15, 0x18, 0x1c), perceptual_roughness: 0.5, ..default() })), lamp, glow }
    }
    /// The two lamps and the shine round them
    fn fit(&self, commands: &mut Commands, car: Entity, ambulance: bool) -> [Entity; 4] {
        let near = VisibilityRange::abrupt(0.0, 260.0);
        // the ambulance has a bar of its own; the lamps are put over its two red ends (tezyordam.json, beacon)
        let (mid, size) = if ambulance { (Vec3::new(0.466, 2.562, 0.66), Vec3::new(1.17, 1.42, 1.8)) } else { (Vec3::new(0.265, 1.545, -0.22), Vec3::ONE) };
        let at = |x: f32, y: f32, z: f32| Transform::from_xyz(x * mid.x, mid.y + y, mid.z + z).with_scale(size);
        if !ambulance { commands.spawn((Mesh3d(self.base.clone()), MeshMaterial3d(self.dark.clone()), at(0.0, -0.06, 0.0), near.clone(), ChildOf(car))); }
        let lamps = [0, 1].map(|i| commands.spawn((Mesh3d(self.half.clone()), MeshMaterial3d(self.lamp[if ambulance { 0 } else { i }][0].clone()), at(i as f32 * 2.0 - 1.0, 0.0, 0.0), near.clone(), ChildOf(car))).id());
        let flares = [0, 1].map(|i| commands.spawn((Mesh3d(self.flare.clone()), MeshMaterial3d(self.glow[if ambulance { 0 } else { i }].clone()), at(i as f32 * 2.0 - 1.0, 0.0, 0.0).with_scale(Vec3::ONE), Visibility::Hidden, NotShadowCaster, ChildOf(car))).id());
        [lamps[0], lamps[1], flares[0], flares[1]]
    }
}

/// Two quick red flashes, then two quick blue ones; on an ambulance both are red
pub fn beacons(time: Res<Time>, garage: Res<Garage>, camera: Query<&Transform, (With<Camera3d>, Without<Shown>)>, mut cars: Query<(&Ride, &mut Shown)>, mut lamps: Query<&mut MeshMaterial3d<Solid>>, mut flares: Query<(&mut Transform, &mut Visibility), (Without<Shown>, Without<Camera3d>)>) {
    let Ok(camera) = camera.single() else { return };
    let p = (time.elapsed_secs() * 2.1) % 1.0;
    let quick = |p: f32| (0.0..0.42).contains(&p) && p * 10.0 % 2.0 < 1.35;
    for (r, mut s) in &mut cars {
        let Some(bar) = s.bar else { continue };
        let now = if !r.siren { 0 } else if quick(p) { 1 } else if quick(p - 0.5) { 2 } else { 0 };
        if now > 0 && let Ok((mut t, _)) = flares.get_mut(bar[1 + now]) { t.rotation = r.turn.inverse() * camera.rotation; }
        if s.flash == now as u8 { continue; }
        s.flash = now as u8;
        for i in 0..2 {
            let on = now == i + 1;
            if let Ok(mut m) = lamps.get_mut(bar[i]) { m.0 = garage.bar.lamp[if KINDS[r.kind as usize].entry.ambulance() { 0 } else { i }][on as usize].clone(); }
            if let Ok((_, mut v)) = flares.get_mut(bar[2 + i]) { *v = if on { Visibility::Inherited } else { Visibility::Hidden }; }
        }
    }
}

/// A plain driver behind the glass, measured from the seat, as `person` in fleet.js
fn figure(bus: bool) -> Mesh {
    let mut h = Heap::default();
    let mut add = |m: Mesh, t: Transform, c: [f32; 3]| {
        h.add(&m, t, colour8([c[0], c[1], c[2], 1.0]), place(0.9, 0.0));
    };
    let (skin, hair, coat, sleeve) = ([0.42, 0.25, 0.17], [0.02, 0.016, 0.014], if bus { [0.05, 0.09, 0.2] } else { [0.1, 0.12, 0.15] }, Quat::from_rotation_x(1.25));
    let at = |x: f32, y: f32, z: f32, s: Vec3| Transform::from_xyz(x, y, z).with_scale(s);
    let ball = || Mesh::from(Sphere::new(0.105).mesh().uv(16, 12));
    let limb = |r: f32, l: f32| Mesh::from(Capsule3d::new(r, l).mesh().longitudes(10).latitudes(6));
    add(ball(), at(0.0, 0.67, -0.06, Vec3::new(0.86, 1.18, 0.98)), skin);
    add(ball(), at(0.0, 0.705, -0.085, Vec3::new(0.95, 1.08, 1.0)), hair);
    add(limb(0.05, 0.08), at(0.0, 0.54, -0.08, Vec3::ONE), skin);
    add(limb(0.15, 0.26), at(0.0, 0.27, -0.10, Vec3::new(1.25, 1.0, 0.8)), coat);
    for s in [-1.0, 1.0] {
        add(limb(0.048, 0.40), at(s * 0.2, 0.36, 0.13, Vec3::ONE).with_rotation(sleeve), coat);
        add(limb(0.035, 0.05), at(s * 0.17, 0.29, 0.37, Vec3::ONE).with_rotation(sleeve), skin);
        add(limb(0.075, 0.36), at(s * 0.1, 0.03, 0.18, Vec3::ONE).with_rotation(Quat::from_rotation_x(1.45)), [0.03, 0.035, 0.05]);
    }
    h.mesh()
}

// ---------- the garage

impl Garage {
    pub fn new(store: &mut Assets<Solid>, images: &mut Assets<Image>, meshes: &mut Assets<Mesh>) -> Garage {
        let table: Vec<u8> = (0..64u32 * 64).flat_map(|i| [255, ((i % 64) * 255 / 63) as u8, ((i / 64) * 255 / 63) as u8, 255]).collect();
        let mut table = Image::new(Extent3d { width: 64, height: 64, depth_or_array_layers: 1 }, TextureDimension::D2, table, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
        table.sampler = ImageSampler::linear();
        let two = StandardMaterial { double_sided: true, cull_mode: None, ..default() };
        let mut lamp = |c: [f32; 3], glow: [f32; 3]| store.add(solid(StandardMaterial { base_color: Color::linear_rgb(c[0], c[1], c[2]), perceptual_roughness: 0.22, emissive: LinearRgba::rgb(glow[0], glow[1], glow[2]), ..two.clone() }));
        let (red, white, orange) = ([0.5, 0.015, 0.009], [0.92, 0.93, 0.92], [3.2, 0.9, 0.02]);
        let tail = [lamp(red, [0.0; 3]), lamp(red, [0.6, 0.01, 0.005]), lamp(red, [3.2, 0.05, 0.02]), lamp(red, orange), lamp(red, [0.0; 3])];
        let head = [lamp(white, [0.10, 0.095, 0.08]), lamp(white, orange), lamp(white, [0.10, 0.095, 0.08])];
        let burnt = store.add(solid(StandardMaterial { base_color: Color::linear_rgb(0.045, 0.038, 0.033), perceptual_roughness: 0.95, reflectance: 0.2, ..two.clone() }));
        let plain = store.add(solid(StandardMaterial { perceptual_roughness: 1.0, metallic: 1.0, metallic_roughness_texture: Some(images.add(table)), ..two }));
        let bar = Bar::new(store, images, meshes);
        Garage { bar, burnt, aparts: HashMap::new(), taking: HashMap::new(), figures: [false, true].map(|bus| meshes.add(figure(bus))), models: KINDS.iter().map(|_| None).collect(), idle: vec![0.0; KINDS.len()], tasks: HashMap::new(), plain, tail, head, paints: HashMap::new(), same: HashMap::new(), coats: HashMap::new(), metals: HashMap::new(), tints: HashMap::new(), rims: HashMap::new(), wings: HashMap::new() }
    }
    /// The model, if it has been read; if not, it will be before long
    pub fn get(&mut self, kind: u8) -> Option<Arc<Model>> {
        let k = kind as usize % KINDS.len();
        if self.models[k].is_none() { self.tasks.entry(k).or_insert_with(|| AsyncComputeTaskPool::get().spawn(async move { read(KINDS[k].entry) })); }
        self.models[k].clone()
    }
    /// The pieces of a model, if they have been read; if not, they will be before long
    pub fn apart(&mut self, kind: u8) -> Option<Arc<Apart>> {
        let k = kind as usize % KINDS.len();
        if let Some(a) = self.aparts.get(&k) { return Some(a.clone()); }
        let t = self.taking.entry(k).or_insert_with(|| AsyncComputeTaskPool::get().spawn(async move { take_apart(KINDS[k].entry) }));
        let a = Arc::new(block_on(poll_once(t))?);
        self.taking.remove(&k);
        self.aparts.insert(k, a.clone());
        Some(a)
    }
    /// Shapes that no vehicle on the stage needs any more take up memory for nothing
    pub fn forget(&mut self, still: impl Fn(u8) -> bool) { self.aparts.retain(|k, _| still(*k as u8)); }
    fn paint(&mut self, kind: usize, model: &Model, colour: u32, store: &mut Assets<Solid>) -> Handle<Solid> {
        // models that differ in nothing but shape share their paint
        let group = if model.paint.base_color_texture.is_some() { kind } else { 1000 + (model.paint.perceptual_roughness * 100.0) as usize + (model.paint.metallic * 100.0) as usize * 1000 };
        self.paints.entry((group, colour)).or_insert_with(|| store.add(solid(StandardMaterial { base_color: Color::srgb_u8((colour >> 16) as u8, (colour >> 8) as u8, colour as u8), ..model.paint.clone() }))).clone()
    }
}

impl Garage {
    /// Meshes and pictures of a kind go with the last handle to them. What several kinds share (groups from 1000 on) stays
    fn release(&mut self, k: usize) {
        self.models[k] = None;
        self.paints.retain(|p, _| p.0 != k);
        self.coats.retain(|p, _| p.0 != k);
        self.tints.retain(|p, _| p.0 != k);
        self.rims.retain(|p, _| p.0 as usize != k);
        self.wings.retain(|p, _| p.0 as usize != k);
        debug!("{} is not needed any more", KINDS[k].entry.id);
    }
}

/// Behind the loading screen one vehicle of each make stands before the camera, so that no street has to wait for a shader:
/// a plain car, a bus, a car with pictures and the motorcycle with its cut out ones, and the paint and the rims that only a tuned one wears
#[derive(Component)]
pub struct Dummy;
pub fn warm(mut commands: Commands, mode: Res<State<Mode>>, mut garage: ResMut<Garage>, mut store: ResMut<Assets<Solid>>, mut coats: ResMut<Assets<Coat>>, camera: Query<&Transform, With<Camera3d>>, dummies: Query<Entity, With<Dummy>>, mut done: Local<u8>) {
    if *mode.get() != Mode::Loading { for e in &dummies { commands.entity(e).despawn(); } return; }
    let Ok(c) = camera.single() else { return };
    for (i, id) in ["cobalt", "bus", "tico", "jawa"].into_iter().enumerate() {
        if *done & 1 << i != 0 { continue; }
        let kind = KINDS.iter().position(|k| k.entry.id == id).unwrap_or(0);
        let Some(model) = garage.get(kind as u8) else { continue };
        *done |= 1 << i;
        let at = Transform::from_translation(c.translation + c.forward() * 16.0 + c.right() * (i as f32 * 4.0 - 4.0) - Vec3::Y);
        let mut put = |m: &Handle<Mesh>, k: Skin, p: &Paint| { let mut e = commands.spawn((Dummy, Mesh3d(m.clone()), at, VisibilityRange::abrupt(NEAR[0], NEAR[1]))); p.put(&mut e); if !matches!(k, Skin::Paint | Skin::Plain | Skin::Metal) { e.insert(NotShadowCaster); } };
        let paint = Paint::Plain(garage.paint(kind, &model, 0xffffff, &mut store));
        for (k, m) in model.details[0].parts.iter().flatten() {
            match k {
                Skin::Paint => { put(m, *k, &paint); if i == 0 { for f in 0..4 { put(m, *k, &Paint::new(f, Color::WHITE, &model.paint, &mut store, &mut coats)); } } }
                Skin::Plain => { put(m, *k, &Paint::Plain(garage.plain.clone())); if i == 0 { put(m, *k, &Paint::Plain(store.add(dress::rim_metal(0)))); } }
                Skin::Tail(_) | Skin::Brake => put(m, *k, &Paint::Plain(garage.tail[0].clone())),
                Skin::Head(_) => put(m, *k, &Paint::Plain(garage.head[0].clone())),
                Skin::Own(n) => put(m, *k, &Paint::Plain(model.own[*n].clone())),
                Skin::Metal => {}
            }
        }
    }
}

/// What a tuned vehicle wears in place of what came with it
struct Worn { paint: Paint, glass: Option<Handle<Solid>>, metal: Handle<Solid>, rims: [[Option<Handle<Mesh>>; 2]; 2], /// the painted and the black part of the spoiler
    wing: [Option<Handle<Mesh>>; 2] }
impl Garage {
    /// Tail lamps and headlights glow while the street lamps are on
    pub fn shine(&self, lamps: f32, store: &mut Assets<Solid>) {
        for (h, by) in [(&self.head[2], [0.10 + 2.6 * lamps, 0.095 + 2.4 * lamps, 0.08 + 2.0 * lamps]), (&self.tail[4], [0.5 * lamps, 0.008 * lamps, 0.004 * lamps])] { if let Some(mut m) = store.get_mut(h) { m.base.emissive = LinearRgba::rgb(by[0], by[1], by[2]); } }
    }
    fn worn(&mut self, kind: u8, model: &Model, s: &Style, store: &mut Assets<Solid>, coats: &mut Assets<Coat>, meshes: &mut Assets<Mesh>) -> Worn {
        let group = if model.paint.base_color_texture.is_some() { kind as usize } else { 1000 }; // the finish says how rough and metallic it is
        if self.coats.len() > 64 { self.coats.clear(); } // somebody tries out many colours; those in use stay with their vehicles
        let paint = self.coats.entry((group, s.colour, s[Part::Finish])).or_insert_with(|| Paint::new(s[Part::Finish], Color::srgb_u8(s.colour[0], s.colour[1], s.colour[2]), &model.paint, store, coats)).clone();
        let glass = model.glass.filter(|_| s[Part::Tint] > 0).and_then(|g| {
            let base = store.get(&model.own[g])?.base.clone();
            Some(self.tints.entry((kind as usize, s[Part::Tint])).or_insert_with(|| store.add(solid(dress::tinted(&base, s[Part::Tint])))).clone())
        });
        let metal = self.metals.entry(s[Part::RimColour]).or_insert_with(|| store.add(dress::rim_metal(s[Part::RimColour]))).clone();
        let rims = [0, 1].map(|axle| [0, 1].map(|lod| {
            let t = if model.tyres[axle].x > 0.0 { model.tyres[axle] } else { model.tyres[0] };
            (s[Part::Rim] > 0 && t.x > 0.0).then(|| self.rims.entry((kind, axle, s[Part::Rim], lod)).or_insert_with(|| meshes.add(dress::rim(s[Part::Rim], t.x, t.y, lod == 0).mesh())).clone())
        }));
        let wing = KINDS[kind as usize].entry.spoiler.filter(|_| s[Part::Spoiler] > 0).map_or([None, None], |at| self.wings.entry((kind, s[Part::Spoiler])).or_insert_with(|| {
            dress::wing(s[Part::Spoiler], at[3] as f32).map(|mut h| { for p in &mut h.p { for i in 0..3 { p[i] += at[i] as f32; } } (!h.i.is_empty()).then(|| meshes.add(h.mesh())) })
        }).clone());
        Worn { paint, glass, metal, rims, wing }
    }
}
/// Whether this model can carry such a part at all
pub fn fits(kind: u8, p: Part) -> bool { let e = KINDS[kind as usize].entry; if e.spec.bike.is_some() { return matches!(p, Part::Finish | Part::Engine | Part::Tyres | Part::Armour); } match p { Part::Spoiler => e.spoiler.is_some(), Part::Rim | Part::RimColour | Part::Tint | Part::Ride => e.id != "bus", _ => true } }

/// Models that have been read go to the graphics card, one in a picture
pub fn arrive(time: Res<Time<Real>>, mode: Res<State<Mode>>, rides: Query<&Ride>, mut garage: ResMut<Garage>, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut store: ResMut<Assets<Solid>>) {
    let g = &mut *garage;
    let playing = *mode.get() == Mode::Playing;
    for r in &rides { g.idle[r.kind as usize % KINDS.len()] = 0.0; }
    for k in 0..KINDS.len() {
        if g.models[k].is_none() || !playing { continue; }
        g.idle[k] += time.delta_secs();
        if g.idle[k] > IDLE { g.release(k); }
    }
    let Some((k, raw)) = g.tasks.iter_mut().find_map(|(k, t)| block_on(poll_once(t)).map(|r| (*k, r))) else { return };
    g.tasks.remove(&k);
    let own = raw.own.into_iter().map(|(mut m, im)| {
        if let Some(im) = im { m.base_color_texture = Some(images.add(im)); return store.add(solid(m)); }
        let c = m.base_color.to_linear();
        let key = [c.red, c.green, c.blue, c.alpha, m.perceptual_roughness, m.metallic, m.clearcoat, m.clearcoat_perceptual_roughness, (m.alpha_mode == AlphaMode::Blend) as u8 as f32].map(f32::to_bits);
        g.same.entry(key).or_insert_with(|| store.add(solid(m))).clone()
    }).collect();
    let mut paint = raw.paint;
    paint.base_color_texture = raw.paint_picture.map(|i| images.add(i));
    let hinge = raw.lods[0].hinge;
    let details = raw.lods.into_iter().map(|l| Detail { parts: l.parts.map(|p| p.into_iter().map(|(s, m)| (s, meshes.add(m))).collect()) }).collect();
    g.idle[k] = 0.0;
    g.models[k] = Some(Arc::new(Model { details, hinge, paint, own, glass: raw.glass, tyres: raw.tyres }));
}

/// Moving parts of a vehicle on the stage. Bare until its model has been read
#[derive(Component, Default)]
pub struct Shown {
    pub dressed: bool, /// four that roll, then those that are only drawn
    pub wheels: Vec<Entity>, /// the door and the steering wheel, and where they turn
    pub hinged: Vec<(Entity, Vec3)>, pub lamps: Vec<(Entity, Skin)>, pub lit: u8, pub spin: f32, /// 0 closed, 1 open; `opened` follows
    pub door: f32, pub opened: f32, pub swing: f32, /// the plain driver of the traffic, and whether they can be seen
    pub figure: Option<(Entity, bool)>,
    /// what it wears, and everything that was put on it
    style: Option<Style>, pub all: Vec<Entity>, /// what bends and burns
    pub pieces: Vec<Piece>, /// to be dressed anew at once: repaired
    pub again: bool, /// lamps and shine on the roof of a patrol car, and which of them is lit
    bar: Option<[Entity; 4]>, flash: u8,
}
/// One mesh of a dressed vehicle
pub struct Piece { pub e: Entity, pub part: usize, pub skin: Skin, pub lod: usize, /// for wheels: which one
    pub wheel: usize }

/// A window. It keeps its usual look here while somebody looks out through it
#[derive(Component, Default)]
pub struct Pane(Option<Handle<Solid>>);

/// From the seat the windows are clear; from outside they are dark, as before
pub fn see_through(chase: Res<crate::view::Chase>, me: Option<Res<crate::people::hero::Me>>, up: Query<&ChildOf>, mut panes: Query<(Entity, &mut Pane, &mut MeshMaterial3d<Solid>)>, mut store: ResMut<Assets<Solid>>, mut clear: Local<Option<Handle<Solid>>>, mut was: Local<Option<Entity>>) {
    let mine = me.filter(|_| chase.inside()).and_then(|m| m.rides);
    if mine.is_none() && was.is_none() { return; }
    *was = mine;
    let clear = clear.get_or_insert_with(|| store.add(solid(StandardMaterial { base_color: Color::srgba(0.03, 0.045, 0.05, 0.08), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.08, reflectance: 0.2, ..default() })));
    for (e, mut pane, mut worn) in &mut panes {
        let here = mine.is_some_and(|m| up.iter_ancestors(e).any(|a| a == m));
        if here && worn.0 != *clear { pane.0 = Some(std::mem::replace(&mut worn.0, clear.clone())); }
        else if !here && let Some(old) = pane.0.take() { worn.0 = old; }
    }
}

/// Gives vehicles their body as soon as it has been read; the closest first and few in one picture
pub fn dress(mut commands: Commands, mut garage: ResMut<Garage>, mut store: ResMut<Assets<Solid>>, mut coats: ResMut<Assets<Coat>>, mut meshes: ResMut<Assets<Mesh>>, eye: Res<crate::city::Eye>, plates: Query<&crate::plate::Plated>, mut cars: Query<(Entity, &Ride, &mut Shown)>) {
    for (e, ride, mut s) in &mut cars { // tuned anew: it is dressed again at once
        if !s.dressed || s.style == ride.style && !s.again { continue; }
        for c in s.all.drain(..).chain(plates.get(e).into_iter().flat_map(|p| p.0.into_iter().flatten())) { commands.entity(c).try_despawn(); }
        commands.entity(e).remove::<crate::plate::Plated>();
        *s = Shown { spin: s.spin, door: s.door, opened: s.opened, swing: s.swing, ..default() };
    }
    let mut bare: Vec<(f32, Entity)> = cars.iter().filter(|c| !c.2.dressed).map(|c| (c.1.vehicle.place.as_vec3().distance_squared(eye.0), c.0)).collect();
    if bare.is_empty() { return; }
    bare.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut left = 3;
    for (_, e) in bare {
        let Ok((_, ride, mut s)) = cars.get_mut(e) else { continue };
        let Some(model) = garage.get(ride.kind) else { continue };
        if left == 0 { break; }
        left -= 1;
        let kind = &KINDS[ride.kind as usize % KINDS.len()];
        let worn = ride.style.as_ref().map(|s| garage.worn(ride.kind, &model, s, &mut store, &mut coats, &mut meshes));
        let paint = worn.as_ref().map_or_else(|| Paint::Plain(garage.paint(ride.kind as usize % KINDS.len(), &model, crate::car::colour(ride.kind, ride.colour), &mut store)), |w| w.paint.clone());
        let glass = worn.as_ref().and_then(|w| w.glass.clone().zip(model.glass));
        let material = |k: Skin| match k { Skin::Plain => garage.plain.clone(), Skin::Tail(_) | Skin::Brake => garage.tail[0].clone(), Skin::Head(_) => garage.head[0].clone(), Skin::Own(i) => glass.as_ref().filter(|g| g.1 == i).map_or_else(|| model.own[i].clone(), |g| g.0.clone()), Skin::Metal | Skin::Paint => worn.as_ref().map_or_else(|| garage.plain.clone(), |w| w.metal.clone()) };
        let mut part = |at: Vec3| commands.spawn((Transform::from_translation(at), Visibility::default(), ChildOf(e))).id();
        s.wheels = (0..4 + kind.entry.axles.len() * 2).map(|_| part(Vec3::ZERO)).collect();
        s.hinged = model.hinge.iter().map(|h| (part(*h), *h)).collect();
        let bar = kind.entry.rescue().then(|| garage.bar.fit(&mut commands, e, kind.entry.ambulance()));
        s.dressed = true;
        s.bar = bar;
        let s = &mut *s;
        let seat = Vec3::from_array(kind.entry.seats[0].map(|v| v as f32));
        let mesh = garage.figures[kind.entry.street.as_ref().is_some_and(|t| t.bus) as usize].clone();
        s.figure = Some((commands.spawn((Mesh3d(mesh), MeshMaterial3d(garage.plain.clone()), Transform::from_translation(seat), Visibility::Hidden, VisibilityRange::abrupt(0.0, 70.0), NotShadowCaster, ChildOf(e))).id(), false));
        s.style = ride.style;
        s.all = s.wheels.iter().copied().chain(s.hinged.iter().map(|h| h.0)).chain(s.figure.iter().map(|f| f.0)).collect();
        let style = ride.style.unwrap_or_default();
        let (wheels, hinged, lamps, all) = (&s.wheels, &s.hinged, &mut s.lamps, &mut s.all);
        for (i, d) in model.details.iter().enumerate() {
            let range = VisibilityRange::abrupt(NEAR[i], NEAR[i + 1]);
            let pieces = &mut s.pieces;
            let mut put = |k: Skin, mesh: &Handle<Mesh>, to: Entity, turn: f32, part: usize, wheel: usize| {
                let mut c = commands.spawn((Mesh3d(mesh.clone()), Transform::from_rotation(Quat::from_rotation_y(turn)), range.clone(), ChildOf(to)));
                if k == Skin::Paint { paint.put(&mut c); } else { c.insert(MeshMaterial3d(material(k))); }
                if matches!(k, Skin::Own(i) if model.glass == Some(i)) { c.insert(Pane::default()); }
                if to == e { all.push(c.id()); }
                pieces.push(Piece { e: c.id(), part, skin: k, lod: i, wheel });
                if !matches!(k, Skin::Paint | Skin::Plain | Skin::Metal) { c.insert(NotShadowCaster); }
                if matches!(k, Skin::Tail(_) | Skin::Brake | Skin::Head(_)) { lamps.push((c.id(), k)); }
            };
            for (k, m) in &d.parts[BODY] { put(*k, m, e, 0.0, BODY, 0); }
            let bike = ride.cabin.bike.is_some();
            for (w, to) in wheels.iter().enumerate().filter(|w| !bike || w.0 % 2 == 0) {
                let rear = if w < 4 { w > 1 } else { kind.entry.axles[(w - 4) / 2].rear != Some(false) };
                let axle = (rear && !d.parts[REAR].is_empty()) as usize;
                let turn = if w % 2 == 0 && !bike { PI } else { 0.0 };
                let other = worn.as_ref().filter(|_| i < 2 && (style[Part::Rim] > 0 || style[Part::RimColour] > 0));
                let drawn = other.and_then(|o| o.rims[axle][i].clone());
                let set = if drawn.is_some() { TYRE } else if other.is_some() { REST } else { WHEEL } + axle;
                for (k, m) in &d.parts[set] { put(*k, m, *to, turn, set, w); }
                if let Some(m) = drawn { put(Skin::Metal, &m, *to, turn, RIM, w); } else if other.is_some() { for (_, m) in &d.parts[RIM + axle] { put(Skin::Metal, m, *to, turn, RIM, w); } }
            }
            if let Some(w) = &worn { for (m, k) in w.wing.iter().zip([Skin::Paint, Skin::Plain]) { if let Some(m) = m { put(k, m, e, 0.0, PARTS, 0); } } }
            for (n, h) in [DOOR, STEER].into_iter().zip(hinged) { for (k, m) in &d.parts[n] { put(*k, m, h.0, 0.0, n, 0); } }
        }
    }
}

/// What the lamps show: braking, indicator left and right just now
pub fn lamps(s: &mut Shown, garage: &Garage, on: bool, braking: bool, left: bool, right: bool, parts: &mut Query<&mut MeshMaterial3d<Solid>>) {
    let now = braking as u8 | (left as u8) << 1 | (right as u8) << 2 | (on as u8) << 3;
    if !s.dressed || s.lit == now { return; }
    s.lit = now;
    for (e, k) in &s.lamps {
        let turn = |l: bool| if l { left } else { right };
        let to = match *k {
            Skin::Tail(l) => &garage.tail[if turn(l) { 3 } else if braking { 2 } else if on { 4 } else { 0 }],
            Skin::Brake => &garage.tail[if braking { 2 } else if on { 4 } else { 0 }],
            Skin::Head(l) => &garage.head[if turn(l) { 1 } else if on { 2 } else { 0 }],
            _ => continue,
        };
        if let Ok(mut m) = parts.get_mut(*e) && m.0 != *to { m.0 = to.clone(); }
    }
}

/// Where people sit, from the browser game's list
pub fn cabin(e: &'static Entry) -> Cabin {
    let v = |a: [f64; 3]| Vec3::from_array(a.map(|v| v as f32));
    let seats: Vec<Vec3> = e.seats.iter().map(|s| v(*s)).collect();
    Cabin { size: Vec3::new(e.spec.width as f32, e.spec.length as f32, e.spec.height as f32), mid: e.spec.body_centre as f32, seats: seats.leak(), wheel: Vec3::new(e.wheel.x as f32, e.wheel.y as f32, e.wheel.z as f32), wheel_r: e.wheel.r as f32, tilt: e.steer_tilt as f32, open: !e.roof, bike: e.spec.bike.as_ref() }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Every model can be read, stands on its wheels and is about as large as its physics says
    #[test]
    fn all_models_can_be_read() {
        for k in KINDS.iter() {
            let t = std::time::Instant::now();
            let raw = read(k.entry);
            assert!(raw.lods.len() == 3);
            for (i, l) in raw.lods.iter().enumerate() {
                assert!(!l.parts[BODY].is_empty() && !l.parts[WHEEL].is_empty(), "{} {i}", k.entry.id);
                let has = |s: fn(&Skin) -> bool| l.parts.iter().flatten().any(|p| s(&p.0));
                assert!(has(|s| *s == Skin::Paint), "{} {i}: no paint", k.entry.id);
                if !has(|s| matches!(s, Skin::Tail(_) | Skin::Brake)) || !has(|s| matches!(s, Skin::Head(_))) { println!("{} {i}: lamps are missing", k.entry.id); }
            }
            println!("{}: {} skins of its own, {:.0} ms", k.entry.id, raw.own.len(), t.elapsed().as_secs_f32() * 1000.0);
        }
    }
}
