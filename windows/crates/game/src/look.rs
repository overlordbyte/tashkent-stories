//! How the city looks: pictures, materials, sky, sunlight, and the quality levels. After `look.js` of the browser game.

use crate::day::{Day, Light};
use crate::{bc, pak};
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster, NotShadowReceiver};
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline};
use bevy::prelude::*;
use bevy::render::render_resource::*;
use bevy::shader::ShaderRef;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use serde::{Deserialize, Serialize};

// ---------- quality

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Level { Low, #[default] Medium, High, Ultra }

impl Level {
    pub const ALL: [Level; 4] = [Level::Low, Level::Medium, Level::High, Level::Ultra];
    pub fn name(self) -> &'static str { ["Past", "O‘rta", "Yuqori", "Eng yuqori"][self as usize] }
    pub fn values(self) -> &'static Values { &VALUES[self as usize] }
}

pub struct Values {
    /// How far one sees, and up to where trees are full models, metres
    pub view: f32,
    pub trees: f32,
    /// Balconies and pipes
    pub dress: f32,
    /// Tufts of grass
    pub grass: f32,
    /// Share of the distances written in the tiles for small things (kerbs, road marks)
    pub fine: f32,
    /// Side of a facade picture
    pub facade: u32,
    pub shadow_map: usize,
    pub cascades: usize,
    pub shadow: f32,
    /// The sharpest of the shadow maps reaches this far
    pub near: f32,
    /// Relief of walls, relief of the ground, rooms behind windows: up to how many metres
    pub relief: [f32; 3],
}

static VALUES: [Values; 4] = [
    Values { view: 1000.0, trees: 90.0, dress: 80.0, grass: 0.0, fine: 0.45, facade: 512, shadow_map: 1024, cascades: 2, near: 16.0, shadow: 60.0, relief: [1.0, 1.0, 0.0] },
    Values { view: 1500.0, trees: 170.0, dress: 130.0, grass: 28.0, fine: 0.7, facade: 1024, shadow_map: 2048, cascades: 3, near: 14.0, shadow: 120.0, relief: [130.0, 60.0, 90.0] },
    Values { view: 2200.0, trees: 260.0, dress: 190.0, grass: 45.0, fine: 1.0, facade: 1024, shadow_map: 2048, cascades: 3, near: 18.0, shadow: 200.0, relief: [180.0, 90.0, 140.0] },
    Values { view: 3200.0, trees: 400.0, dress: 260.0, grass: 60.0, fine: 1.6, facade: 1024, shadow_map: 4096, cascades: 3, near: 24.0, shadow: 280.0, relief: [260.0, 140.0, 220.0] },
];

// ---------- light. What it is at each hour stands in day.rs

pub fn srgb(hex: u32) -> Vec3 { Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8).to_linear().to_vec3() }
/// The browser's tone curve is the same one with the picture made 1/0.6 times brighter first
/// (0.8: then the street is as bright on the screen as in the film of Tashkent that the look follows)
pub const EXPOSURE: f32 = 0.8 / 0.6;
/// `by`: 1 in clear daylight, 2 at night
pub fn exposure(by: f32) -> bevy::camera::Exposure { bevy::camera::Exposure { ev100: -(EXPOSURE * by * 1.2).log2() } }

/// Air thickens slowly with the distance, sooner in the rain, and hides the end of the drawn city. The metro mixes it with its own
pub fn fog(view: f32, l: &Light) -> DistanceFog {
    let c = l.low * EXPOSURE * l.exp * l.bright;
    DistanceFog { color: LinearRgba::rgb(c.x, c.y, c.z).into(), falloff: haze(view * (1.0 - l.rain * 0.4)), ..default() }
}
/// 1.75: at the end of the view 5 % of a house is left, at a third of it 71 %
pub fn haze(view: f32) -> FogFalloff { FogFalloff::ExponentialSquared { density: 1.75 / (view * 0.99) } }

/// The sky without its sharp parts, for the light it throws on everything
pub fn sky(v: Vec3, l: &Light) -> Vec3 {
    let y = v.y.max(0.0);
    let m = v.dot(l.dir).max(0.0);
    let c = l.low.lerp(l.top, 1.0 - (-y * 4.2).exp());
    let c = c.lerp(l.low * 1.12, (-y * 16.0).exp() * 0.6) + l.sun * (m.powi(6) * 0.035 + m.powi(60) * 0.09) * (1.0 - l.night * 0.8);
    let cloud = (y * 5.0).min(1.0) * (0.32 + (l.cloud - 0.3).max(0.0) * 0.8).min(0.8);
    let c = c.lerp((l.low * 0.6 + l.sun * 0.18) * (1.0 - 0.72 * l.night * l.night), cloud);
    // near and below the horizon there are houses and asphalt, not sky
    let street = (Vec3::new(0.16, 0.145, 0.12) * (l.sun * 0.16 + l.low * 0.5)).lerp(l.low * 0.4, 0.25) * (1.0 - 0.65 * l.night);
    let c = street.lerp(c, ((v.y - 0.06) / 0.08).clamp(0.0, 1.0));
    Vec3::splat(c.dot(Vec3::new(0.2126, 0.7152, 0.0722))).lerp(c, 0.24 + 0.66 * l.night) // a camera takes the blue out of the shade
}

/// The surrounding of a room underground
pub fn cube_light(images: &mut Assets<Image>, sky: &dyn Fn(Vec3) -> Vec3, intensity: f32) -> EnvironmentMapLight { lit(images, light_of(64, 64, sky), intensity) }
fn sky_light(images: &mut Assets<Image>, l: &Light) -> EnvironmentMapLight { lit(images, sky_pair(l), l.env) }

/// What paint and glass show: the sky, a street of houses with trees before them, and asphalt. As bright as `sky` on the whole
fn mirror(v: Vec3, l: &Light) -> Vec3 {
    let hash = |i: f32| ((i * 127.1).sin() * 43758.547).rem_euclid(1.0);
    let (sun, low, grey) = (l.sun, l.low, |c: Vec3, k: f32| Vec3::splat(c.dot(Vec3::new(0.2126, 0.7152, 0.0722))).lerp(c, k));
    let (turn, rise) = (v.z.atan2(v.x) / std::f32::consts::TAU + 0.5, v.y);
    let lit = |n: Vec3| sun * (n.dot(l.dir).max(0.0) / std::f32::consts::PI) + low * 0.45;
    if rise < 0.0 { return Vec3::new(0.115, 0.11, 0.105) * lit(Vec3::Y) * (0.8 + 0.2 * (-rise * 6.0).min(1.0)); }
    let block = (turn * 26.0).floor();
    let roof = 0.10 + 0.17 * hash(block) * if hash(block + 40.0) > 0.25 { 1.0 } else { 0.0 };
    let t = turn * 58.0;
    let round = 1.0 - ((t.fract() - 0.5) * 2.0).powi(2);
    let crown = (0.06 + 0.13 * hash(t.floor() + 7.0)) * round.max(0.0).sqrt();
    if rise < crown && rise > 0.025 { return Vec3::new(0.05, 0.075, 0.022) * lit(Vec3::new(-v.x, 1.0, -v.z).normalize()) * (0.5 + rise / crown); }
    if rise < roof {
        let wall = Vec3::new(0.42, 0.37, 0.3) * (0.65 + 0.5 * hash(block + 11.0));
        let window = (turn * 416.0).fract() > 0.45 && (rise * 42.0).fract() > 0.45;
        let home = Vec3::new(1.0, 0.72, 0.42) * if window && hash((turn * 416.0).floor() + (rise * 42.0).floor() * 13.0) > 0.6 { 0.5 * l.night } else { 0.0 }; // somebody is in
        return wall * lit(Vec3::new(-v.x, 0.0, -v.z).normalize_or_zero()) * if window { 0.35 } else { 1.0 } + home;
    }
    let m = v.dot(l.dir).max(0.0);
    let c = low.lerp(l.top, 1.0 - (-rise * 4.2).exp());
    let c = c.lerp(low * 1.12, (-rise * 16.0).exp() * 0.6) + sun * (m.powi(6) * 0.035 + m.powi(60) * 0.09);
    grey(c.lerp(low * 0.6 + sun * 0.18, (rise * 5.0).min(1.0) * 0.32), 0.6)
}
/// The soft light of the sky and what is mirrored, for the material of every surface
pub fn sky_pair(l: &Light) -> [Image; 2] {
    let mean = |f: &dyn Fn(Vec3) -> Vec3| (0..4096).map(|i| { let (y, a) = (1.0 - (i as f32 + 0.5) / 2048.0, i as f32 * 2.399_963); let r = (1.0 - y * y).sqrt(); f(Vec3::new(r * a.cos(), y, r * a.sin())).dot(Vec3::new(0.2126, 0.7152, 0.0722)) }).sum::<f32>();
    let even = mean(&|v| sky(v, l)) / mean(&|v| mirror(v, l)).max(1e-4);
    light_from(128, 48, &|v| sky(v, l), &|v| mirror(v, l) * even)
}
pub fn lit(images: &mut Assets<Image>, [soft, sharp]: [Image; 2], intensity: f32) -> EnvironmentMapLight {
    EnvironmentMapLight { diffuse_map: images.add(soft), specular_map: images.add(sharp), intensity, rotation: Quat::IDENTITY, affects_lightmapped_mesh_diffuse: true }
}

/// Blurred pictures of a surrounding for every roughness, worked out once instead of every picture on the graphics card
/// `size`: side of the sharpest one; `rays`: more of them where small lamps are bright
pub fn light_of(size: u32, rays: usize, sky: &dyn Fn(Vec3) -> Vec3) -> [Image; 2] { light_from(size, rays, sky, sky) }
/// What smooth things show may differ from the light that rough ones get
fn light_from(size: u32, rays: usize, sky: &dyn Fn(Vec3) -> Vec3, clear: &dyn Fn(Vec3) -> Vec3) -> [Image; 2] {
    use std::f32::consts::{PI, TAU};
    let cube = |size: u32, mips: u32, f: &dyn Fn(Vec3, u32) -> Vec3| {
        let mut data = Vec::new();
        for face in 0..6 {
            for mip in 0..mips {
                let n = size >> mip;
                for i in 0..n * n {
                    let (a, b) = ((((i % n) as f32 + 0.5) / n as f32) * 2.0 - 1.0, (((i / n) as f32 + 0.5) / n as f32) * 2.0 - 1.0);
                    let v = [Vec3::new(1.0, -b, -a), Vec3::new(-1.0, -b, a), Vec3::new(a, 1.0, b), Vec3::new(a, -1.0, -b), Vec3::new(a, -b, 1.0), Vec3::new(-a, -b, -1.0)][face];
                    let c = f(Vec3::new(v.x, v.y, -v.z).normalize(), mip); // cube maps are left-handed
                    for x in [c.x, c.y, c.z, 1.0] { data.extend(half::f16::from_f32(x).to_le_bytes()); }
                }
            }
        }
        let mut im = Image::new_uninit(Extent3d { width: size, height: size, depth_or_array_layers: 6 }, TextureDimension::D2, TextureFormat::Rgba16Float, RenderAssetUsages::RENDER_WORLD);
        im.data = Some(data);
        im.texture_descriptor.mip_level_count = mips;
        im.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
        im.sampler = ImageSampler::linear();
        im
    };
    let spiral = |i: usize, n: usize| ((i as f32 + 0.5) / n as f32, i as f32 * 2.399_963);
    let around = |n: Vec3, cos: f32, turn: f32| { let (a, b) = n.any_orthonormal_pair(); let s = (1.0 - cos * cos).max(0.0).sqrt(); a * (s * turn.cos()) + b * (s * turn.sin()) + n * cos };
    let diffuse = cube(8, 1, &|n, _| (0..512).map(|i| { let (u, t) = spiral(i, 512); sky(around(n, (1.0 - u).sqrt(), t % TAU)) }).sum::<Vec3>() / 512.0);
    let mips = size.ilog2() + 1;
    let specular = cube(size, mips, &|n, mip| {
        if mip == 0 { return clear(n); }
        let part = mip as f32 / (mips - 1) as f32;
        let (rough, dull) = (part.powi(2), { let k = ((part - 0.35) / 0.35).clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) });
        let (mut sum, mut all) = (Vec3::ZERO, 0.0);
        for i in 0..rays {
            let (u, t) = spiral(i, rays);
            let h = around(n, ((1.0 - u) / (1.0 + (rough * rough - 1.0) * u)).sqrt(), t % (2.0 * PI));
            let l = 2.0 * n.dot(h) * h - n;
            let w = n.dot(l);
            if w > 0.0 { sum += (if dull < 1.0 { clear(l) * (1.0 - dull) } else { Vec3::ZERO } + if dull > 0.0 { sky(l) * dull } else { Vec3::ZERO }) * w; all += w; }
        }
        sum / all.max(1e-6)
    });
    [diffuse, specular]
}

// ---------- materials

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Kind { Walls, Ground, Bare, Leaf }

#[derive(Clone, Debug, ShaderType)]
pub struct Numbers { mean: [Vec4; 8], sun: Vec4, sun_dir: Vec4, far: Vec4, top: Vec4, low: Vec4 }

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
#[bind_group_data(Kind)]
pub struct CityExt {
    #[uniform(100)]
    look: Numbers,
    #[texture(101, dimension = "2d_array")]
    surf_c: Handle<Image>,
    #[texture(102, dimension = "2d_array")]
    surf_n: Handle<Image>,
    #[texture(103, dimension = "2d_array")]
    #[sampler(106)]
    wall_c: Handle<Image>,
    #[texture(104, dimension = "2d_array")]
    wall_n: Handle<Image>,
    #[texture(105)]
    #[sampler(108)]
    noise: Handle<Image>,
    #[texture(107)]
    lamps: Handle<Image>,
    kind: Kind,
}
impl CityExt {
    /// The numbers of the shader for this hour
    pub fn lit(&mut self, l: &Light) { let n = &mut self.look; (n.sun, n.sun_dir, n.top, n.low) = (l.sun.extend(l.night), l.dir.extend(l.rain), l.top.extend(l.wet), l.low.extend(1.0)); }
}
impl From<&CityExt> for Kind { fn from(m: &CityExt) -> Kind { m.kind } }

impl MaterialExtension for CityExt {
    fn fragment_shader() -> ShaderRef { "embedded://toshkent/city.wesl".into() }
    fn prepass_fragment_shader() -> ShaderRef { "embedded://toshkent/city.wesl".into() }
    fn specialize(_: &MaterialExtensionPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, key: MaterialExtensionKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        let name = match key.bind_group_data { Kind::Walls => "WALLS", Kind::Ground => "GROUND", Kind::Bare => "BARE", Kind::Leaf => "LEAF" };
        if let Some(f) = &mut d.fragment { f.shader_defs.push(name.into()); }
        // the depth pass has cut the leaves out already: only what is seen gets coloured, and nothing has to be thrown away here
        let has = |s: &'static str| d.vertex.shader_defs.contains(&s.into());
        let after = has("DEPTH_PREPASS") && !has("PREPASS_PIPELINE");
        if after && key.bind_group_data == Kind::Leaf && let Some(z) = &mut d.depth_stencil { (z.depth_compare, z.depth_write_enabled) = (Some(CompareFunction::Equal), Some(false)); }
        Ok(())
    }
}
pub type CityMaterial = ExtendedMaterial<StandardMaterial, CityExt>;

/// Cars, posts and wires. With the soft shade on, Bevy takes the direction of a surface from the depth pass; that pass knows
/// neither clear coat nor what is see-through, so paint lost its gloss and windows vanished. These use their own direction.
#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Own { #[uniform(100)] unused: Vec4, /// light of the street lamps, see lamps.rs
    #[texture(101)] #[sampler(102)] lamps: Handle<Image> }
impl Default for Own { fn default() -> Self { Own { unused: Vec4::ZERO, lamps: crate::lamps::MAP } } }
impl MaterialExtension for Own {
    fn fragment_shader() -> ShaderRef { "embedded://toshkent/solid.wesl".into() }
    fn specialize(_: &MaterialExtensionPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialExtensionKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(f) = &mut d.fragment { f.shader_defs.retain(|s| *s != "LOAD_PREPASS_NORMALS".into()); }
        Ok(())
    }
}
pub type Solid = ExtendedMaterial<StandardMaterial, Own>;
pub fn solid(base: StandardMaterial) -> Solid { Solid { base, extension: Own::default() } }

/// Tufts of grass. They stay out of the depth pass, which would not know where the shader cuts them off.
#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct Blades { #[uniform(100)] far: Vec4 }
impl MaterialExtension for Blades {
    fn fragment_shader() -> ShaderRef { "embedded://toshkent/grass.wesl".into() }
    fn enable_prepass() -> bool { false }
    fn enable_shadows() -> bool { false }
}
pub type Grass = ExtendedMaterial<StandardMaterial, Blades>;

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct SkyMaterial {
    #[uniform(0)]
    sky: SkyNumbers,
    #[texture(1)]
    #[sampler(2)]
    noise: Handle<Image>,
}
#[derive(Clone, ShaderType)]
struct SkyNumbers { top: Vec4, low: Vec4, sun: Vec4, dir: Vec4, /// night, time, lightning
    more: Vec4 }
impl SkyMaterial {
    pub fn show(&mut self, l: &Light, time: f32, flash: f32) { self.sky = SkyNumbers { top: l.top.extend(l.bright), low: l.low.extend(1.0), sun: l.sun.extend(1.0), dir: l.dir.extend(l.cloud), more: Vec4::new(l.night, time, flash, l.rain) }; }
}

impl Material for SkyMaterial {
    fn fragment_shader() -> ShaderRef { "embedded://toshkent/sky.wesl".into() }
    /// Nothing is cut out of the sky, but these are drawn after everything solid, and then only where the sky is seen
    fn alpha_mode(&self) -> AlphaMode { AlphaMode::Mask(0.0) }
    fn enable_prepass() -> bool { false }
    fn enable_shadows() -> bool { false }
    fn specialize(_: &bevy::pbr::MaterialPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: bevy::pbr::MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(Resource, Clone)]
pub struct Look {
    pub walls: Handle<CityMaterial>,
    pub ground: Handle<CityMaterial>,
    pub deck: Handle<CityMaterial>,
    pub bare: Handle<CityMaterial>,
    pub leaf: Handle<CityMaterial>,
    pub leaf_far: Handle<CityMaterial>,
    pub metal: Handle<Solid>,
    pub wire: Handle<Solid>,
    pub street: Handle<Solid>,
    pub landmark: Handle<Solid>,
    pub sign: Handle<Solid>,
    pub plate: Handle<Solid>,
    pub tea: Handle<Solid>,
    pub grass: Handle<Grass>,
}
impl Look { pub fn all(&self) -> [&Handle<CityMaterial>; 6] { [&self.walls, &self.ground, &self.deck, &self.bare, &self.leaf, &self.leaf_far] } }

/// The part of the sky that moves along with the camera
#[derive(Component)]
pub struct SkyDome;

// ---------- pictures

#[derive(Deserialize)]
struct Sheet { w: u32, h: u32, layers: u32 }

/// All smaller copies of a layer after the layer itself. `gamma`: the colours are sRGB and must be averaged as light.
pub fn with_mips(layer: &[u8], w: u32, h: u32, gamma: bool, out: &mut Vec<u8>) -> u32 {
    let light: Vec<u32> = (0..256).map(|i| (Color::srgb_u8(i as u8, 0, 0).to_linear().red * 65535.0 + 0.5) as u32).collect();
    let back: Vec<u8> = (0..4096).map(|i| (Color::linear_rgb((i as f32 + 0.5) / 4096.0, 0.0, 0.0).to_srgba().red * 255.0 + 0.5) as u8).collect();
    out.extend_from_slice(layer);
    let (mut was, mut w, mut h, mut mips) = (layer.to_vec(), w as usize, h as usize, 1);
    while w > 1 && h > 1 {
        let (nw, nh) = (w / 2, h / 2);
        let mut now = vec![0; nw * nh * 4];
        for y in 0..nh {
            for x in 0..nw {
                let at = [(y * 2 * w + x * 2) * 4, (y * 2 * w + x * 2 + 1) * 4, ((y * 2 + 1) * w + x * 2) * 4, ((y * 2 + 1) * w + x * 2 + 1) * 4];
                for c in 0..4 {
                    now[(y * nw + x) * 4 + c] = if gamma && c < 3 {
                        back[(at.iter().map(|a| light[was[a + c] as usize]).sum::<u32>() / 4 / 16).min(4095) as usize]
                    } else { ((at.iter().map(|a| was[a + c] as u32).sum::<u32>() + 2) / 4) as u8 };
                }
            }
        }
        out.extend_from_slice(&now);
        (was, w, h, mips) = (now, nw, nh, mips + 1);
    }
    mips
}

/// Layers of equal size as one picture. `shrink`: leave out this many of the largest sizes.
fn stack(layers: Vec<Vec<u8>>, w: u32, h: u32, gamma: bool, shrink: u32, array: bool, two: bool) -> Image {
    let n = layers.len() as u32;
    let done: Vec<(Vec<u8>, u32)> = std::thread::scope(|s| {
        let jobs: Vec<_> = layers.iter().map(|l| s.spawn(move || { let mut o = Vec::new(); let m = with_mips(l, w, h, gamma, &mut o); (o, m) })).collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    let skip: usize = (0..shrink).map(|i| ((w >> i) * (h >> i) * 4) as usize).sum();
    let mips = done[0].1 - shrink;
    let size = Extent3d { width: w >> shrink, height: h >> shrink, depth_or_array_layers: n };
    let format = if gamma { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm };
    let mut im = Image::new_uninit(size, TextureDimension::D2, format, RenderAssetUsages::RENDER_WORLD);
    im.data = Some(done.into_iter().flat_map(|(d, _)| d.into_iter().skip(skip)).collect());
    im.texture_descriptor.mip_level_count = mips;
    if array { im.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..default() }); }
    im.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat, address_mode_v: ImageAddressMode::Repeat, mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear, mipmap_filter: ImageFilterMode::Linear, anisotropy_clamp: 8, ..default()
    });
    bc::press(&mut im, std::thread::available_parallelism().map_or(4, |n| n.get()), two);
    im
}

/// Only one channel of the clouds of light and dark is read, and never at a flat angle that would need more than smooth steps
fn noise() -> Image {
    let p = photo("tex/noise.jpg");
    let ((w, h), mut all) = (p.dimensions(), Vec::new());
    let mips = with_mips(p.as_raw(), w, h, false, &mut all);
    let mut im = Image::new_uninit(Extent3d { width: w, height: h, depth_or_array_layers: 1 }, TextureDimension::D2, TextureFormat::R8Unorm, RenderAssetUsages::RENDER_WORLD);
    im.data = Some(all.into_iter().step_by(4).collect());
    im.texture_descriptor.mip_level_count = mips;
    im.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: ImageAddressMode::Repeat, address_mode_v: ImageAddressMode::Repeat, mipmap_filter: ImageFilterMode::Linear, ..ImageSamplerDescriptor::linear() });
    im
}

fn sheet(name: &str, gamma: bool, most: u32, array: bool, two: bool) -> Image {
    let p = pak::Parts::<Sheet>::open(name);
    let Sheet { w, h, layers } = p.head;
    let one = (w * h * 4) as usize;
    let list = p.bytes(0).chunks_exact(one).map(<[u8]>::to_vec).collect::<Vec<_>>();
    assert_eq!(list.len() as u32, layers);
    stack(list, w, h, gamma, (w / most).max(1).ilog2(), array, two)
}

const SURFACES: [&str; 8] = ["asphalt", "paving", "grass", "soil", "concrete", "plaster", "roof", "bitumen"];

fn photo(name: &str) -> image::RgbaImage {
    image::load_from_memory_with_format(&pak::read(name), image::ImageFormat::Jpeg).unwrap_or_else(|e| panic!("{name}: {e}")).to_rgba8()
}

fn webp(name: &str) -> image::RgbaImage {
    image::load_from_memory_with_format(&pak::read(name), image::ImageFormat::WebP).unwrap_or_else(|e| panic!("{name}: {e}")).to_rgba8()
}
/// A picture from its file, with its smaller copies
pub fn picture(file: &[u8]) -> Image {
    let p = image::load_from_memory_with_format(file, image::ImageFormat::WebP).expect("a whole picture").to_rgba8();
    let (w, h) = p.dimensions();
    stack(vec![p.into_raw()], w, h, true, 0, false, false)
}
/// Branches and bark: the left half of the picture is the colour, the right half says what is solid
fn leaves() -> Image {
    let p = webp("tex/leaves.webp");
    let (w, h) = (p.width() / 2, p.height());
    let row = w as usize * 4;
    let mut out = Vec::with_capacity(row * h as usize);
    for line in p.as_raw().chunks_exact(row * 2) {
        let (colour, solid) = line.split_at(row);
        for (c, s) in colour.as_chunks::<4>().0.iter().zip(solid.as_chunks::<4>().0) { out.extend([c[0], c[1], c[2], s[0]]); }
    }
    stack(vec![out], w, h, true, 0, false, false)
}
/// Colours of the famous buildings, and how rough they are: what is a little see-through in the picture is glass
fn landmarks() -> [Image; 2] {
    let p = webp("tex/landmarks.webp");
    let (w, h) = p.dimensions();
    let rough = p.as_raw().as_chunks::<4>().0.iter().flat_map(|c| { let glass = (2.0 - c[3] as f32 / 127.5).clamp(0.0, 1.0); [0, ((0.82 - 0.66 * glass) * 255.0) as u8, 0, 255] }).collect();
    let mut colour = p.into_raw();
    for c in colour.as_chunks_mut::<4>().0 { c[3] = 255; }
    [stack(vec![colour], w, h, true, 0, false, false), stack(vec![rough], w, h, false, 0, false, false)]
}

struct Pictures { surf_c: Image, surf_n: Image, wall_c: Image, wall_n: Image, noise: Image, leaf: Image, leaf_far: Image, street: Image, sign: Image, plate: Image, tea: Image, grass: Image, landmark: [Image; 2], mean: [Vec4; 8] }

fn pictures(facade: u32) -> Pictures {
    std::thread::scope(|s| {
        let surfaces = |end: &'static str, gamma: bool| move || {
            let list: Vec<_> = std::thread::scope(|s| SURFACES.map(|n| s.spawn(move || photo(&format!("tex/{n}_{end}.jpg")))).map(|j| j.join().unwrap()).into());
            let size = list.iter().map(|p| p.width()).max().unwrap();
            let list = list.into_iter().map(|p| if p.width() == size { p } else { image::imageops::resize(&p, size, size, image::imageops::FilterType::Triangle) }.into_raw()).collect::<Vec<_>>();
            let mean = std::array::from_fn(|i| {
                let mut a = [0.0f64; 3];
                for p in list[i].chunks_exact(4) { for c in 0..3 { a[c] += (p[c] as f64 / 255.0).powf(2.2); } }
                let n = (list[i].len() / 4) as f64;
                Vec4::new((a[0] / n) as f32, (a[1] / n) as f32, (a[2] / n) as f32, 1.0).max(Vec4::splat(0.004))
            });
            (stack(list, size, size, gamma, 0, true, false), mean)
        };
        let (c, n) = (s.spawn(surfaces("c", true)), s.spawn(surfaces("n", false)));
        let (wc, wn) = (s.spawn(move || sheet("tex/wall_c", true, facade, true, false)), s.spawn(move || sheet("tex/wall_n", false, facade, true, true)));
        let (l, f) = (s.spawn(leaves), s.spawn(|| sheet("tex/leaf_far", true, 1024, false, false)));
        let marks = s.spawn(landmarks);
        let [street, sign, plate] = ["street", "sign", "plate"].map(|n| s.spawn(move || { let p = webp(&format!("tex/{n}.webp")); let (w, h) = p.dimensions(); stack(vec![p.into_raw()], w, h, true, 0, false, false) }));
        let (surf_c, mean) = c.join().unwrap();
        Pictures { surf_c, mean, surf_n: n.join().unwrap().0, wall_c: wc.join().unwrap(), wall_n: wn.join().unwrap(), leaf: l.join().unwrap(), leaf_far: f.join().unwrap(), street: street.join().unwrap(), sign: sign.join().unwrap(), plate: plate.join().unwrap(), tea: sheet("tex/tea", true, 1024, false, false), grass: sheet("tex/grass", true, 1024, false, false), landmark: marks.join().unwrap(), noise: noise() }
    })
}

/// The picture of the leaves was taken in the shade
const LEAF: Color = Color::linear_rgb(1.75, 1.6, 2.1);

#[derive(Resource)]
struct Painting(Task<Pictures>);
/// True once the pictures are on their way to the graphics card
#[derive(Resource, Default)]
pub struct Painted(pub bool);

/// The quality in use. Changing it takes effect at once.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Default)]
pub struct Quality(pub Level);

#[derive(Component)]
pub struct Sun;

pub struct LookPlugin;
impl Plugin for LookPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "city.wesl");
        embedded_asset!(app, "sky.wesl");
        embedded_asset!(app, "solid.wesl");
        embedded_asset!(app, "grass.wesl");
        app.add_plugins((MaterialPlugin::<CityMaterial>::default(), MaterialPlugin::<Solid>::default(), MaterialPlugin::<Grass>::default(), MaterialPlugin::<SkyMaterial>::default()))
            .init_resource::<Painted>()
            .add_systems(Startup, setup)
            .add_systems(Update, (finish.run_if(resource_exists::<Painting>), change.run_if(resource_changed::<Quality>)))
            .add_systems(PostUpdate, sky_follows.before(TransformSystems::Propagate));
    }
}

fn numbers(level: Level, mean: [Vec4; 8], l: &Light) -> Numbers {
    let r = level.values().relief;
    Numbers { mean, sun: l.sun.extend(l.night), sun_dir: l.dir.extend(l.rain), far: Vec4::new(r[0], r[1], r[2], 1024.0), top: l.top.extend(l.wet), low: l.low.extend(l.bright) }
}

pub fn setup(mut commands: Commands, quality: Res<Quality>, day: Res<Day>, mut images: ResMut<Assets<Image>>, mut city: ResMut<Assets<CityMaterial>>, mut std_: ResMut<Assets<Solid>>, mut blades: ResMut<Assets<Grass>>,
    mut skies: ResMut<Assets<SkyMaterial>>, mut meshes: ResMut<Assets<Mesh>>) {
    let grey = images.add(Image::new(Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }, TextureDimension::D2, vec![128; 4], TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD));
    let greys = {
        let mut im = Image::new(Extent3d { width: 1, height: 1, depth_or_array_layers: 2 }, TextureDimension::D2, vec![128; 8], TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
        im.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..default() });
        images.add(im)
    };
    let noise = grey.clone();
    let mut make = |kind, base: StandardMaterial| city.add(CityMaterial { base, extension: CityExt {
        look: numbers(quality.0, [Vec4::splat(0.5); 8], &day.light), surf_c: greys.clone(), surf_n: greys.clone(), wall_c: greys.clone(), wall_n: greys.clone(), noise: grey.clone(), lamps: crate::lamps::MAP, kind,
    } });
    let plain = || StandardMaterial { perceptual_roughness: 1.0, reflectance: 0.5, ..default() };
    let leaf = || StandardMaterial { alpha_mode: AlphaMode::Mask(0.45), cull_mode: None, double_sided: true, perceptual_roughness: 0.85, reflectance: 0.0, base_color: LEAF, ..default() };
    commands.insert_resource(Look {
        walls: make(Kind::Walls, plain()),
        ground: make(Kind::Ground, plain()),
        deck: make(Kind::Ground, StandardMaterial { cull_mode: None, double_sided: true, ..plain() }),
        bare: make(Kind::Bare, StandardMaterial { base_color: Color::srgb_u8(0x8c, 0x84, 0x72), ..plain() }),
        leaf: make(Kind::Leaf, leaf()),
        leaf_far: make(Kind::Leaf, StandardMaterial { alpha_mode: AlphaMode::Mask(0.4), perceptual_roughness: 0.9, ..leaf() }),
        metal: std_.add(solid(StandardMaterial { perceptual_roughness: 0.6, metallic: 0.3, ..default() })),
        wire: std_.add(solid(StandardMaterial { base_color: Color::srgb_u8(0x1d, 0x1d, 0x1f), unlit: true, ..default() })),
        landmark: std_.add(solid(StandardMaterial { perceptual_roughness: 1.0, ..default() })),
        street: std_.add(solid(StandardMaterial { alpha_mode: AlphaMode::Mask(0.4), cull_mode: None, double_sided: true, perceptual_roughness: 0.8, reflectance: 0.25, ..default() })),
        sign: std_.add(solid(StandardMaterial { perceptual_roughness: 0.5, ..default() })),
        plate: std_.add(solid(StandardMaterial { alpha_mode: AlphaMode::Mask(0.4), perceptual_roughness: 0.42, ..default() })),
        tea: std_.add(solid(StandardMaterial { alpha_mode: AlphaMode::Mask(0.4), cull_mode: None, double_sided: true, perceptual_roughness: 0.72, ..default() })),
        grass: blades.add(Grass { base: StandardMaterial { alpha_mode: AlphaMode::Mask(0.4), cull_mode: None, double_sided: true, perceptual_roughness: 0.9, ..default() }, extension: Blades { far: Vec4::splat(quality.0.values().grass) } }),
    });
    let facade = quality.0.values().facade;
    commands.insert_resource(Painting(AsyncComputeTaskPool::get().spawn(async move { pictures(facade) })));

    commands.spawn((Sun, DirectionalLight { color: Color::WHITE, illuminance: 1.0, shadow_maps_enabled: true, ..default() },
        Transform::default().looking_to(-day.light.dir, Vec3::Y)));
    commands.spawn((SkyDome, Mesh3d(meshes.add(Sphere::new(1.0).mesh().ico(4).unwrap())), NotShadowCaster, NotShadowReceiver, bevy::camera::visibility::NoFrustumCulling,
        MeshMaterial3d(skies.add(SkyMaterial { noise, sky: SkyNumbers { top: Vec4::ONE, low: Vec4::ONE, sun: Vec4::ONE, dir: Vec4::Y, more: Vec4::ZERO } })),
        Transform::from_scale(Vec3::splat(6000.0))));
    let light = sky_light(&mut images, &day.light);
    commands.insert_resource(SkyLight(light));
}

/// Given to the camera
#[derive(Resource)]
pub struct SkyLight(pub EnvironmentMapLight);

fn finish(mut commands: Commands, mut task: ResMut<Painting>, day: Res<Day>, look: Res<Look>, quality: Res<Quality>, mut images: ResMut<Assets<Image>>, mut city: ResMut<Assets<CityMaterial>>,
    mut skies: ResMut<Assets<SkyMaterial>>, mut solids: ResMut<Assets<Solid>>, mut blades: ResMut<Assets<Grass>>, mut painted: ResMut<Painted>) {
    let Some(p) = block_on(poll_once(&mut task.0)) else { return };
    commands.remove_resource::<Painting>();
    painted.0 = true;
    debug!("the pictures of the city are there");
    let [surf_c, surf_n, wall_c, wall_n, noise, leaf, leaf_far] = [p.surf_c, p.surf_n, p.wall_c, p.wall_n, p.noise, p.leaf, p.leaf_far].map(|i| images.add(i));
    for h in look.all() {
        let Some(mut m) = city.get_mut(h) else { continue };
        let size = m.extension.look.far.w;
        m.extension.look = numbers(quality.0, p.mean, &day.light);
        m.extension.look.far.w = size;
        let e = &mut m.extension;
        (e.surf_c, e.surf_n, e.wall_c, e.wall_n, e.noise) = (surf_c.clone(), surf_n.clone(), wall_c.clone(), wall_n.clone(), noise.clone());
        if h == &look.leaf { m.extension.look.far.w = 2048.0; m.base.base_color_texture = Some(leaf.clone()); }
        if h == &look.leaf_far { m.base.base_color_texture = Some(leaf_far.clone()); m.extension.look.far.w = 512.0; }
    }
    for (h, i) in [(&look.street, p.street), (&look.sign, p.sign), (&look.plate, p.plate), (&look.tea, p.tea)] { if let Some(mut m) = solids.get_mut(h) { let i = images.add(i); if h == &look.street || h == &look.sign { m.base.emissive_texture = Some(i.clone()); } m.base.base_color_texture = Some(i); } }
    if let Some(mut m) = blades.get_mut(&look.grass) { m.base.base_color_texture = Some(images.add(p.grass)); }
    if let Some(mut m) = solids.get_mut(&look.landmark) { let [c, r] = p.landmark.map(|i| images.add(i)); m.base.emissive_texture = Some(c.clone()); (m.base.base_color_texture, m.base.metallic_roughness_texture) = (Some(c), Some(r)); }
    for (_, m) in skies.iter_mut() { m.noise = noise.clone(); }
}

fn change(mut commands: Commands, quality: Res<Quality>, look: Option<Res<Look>>, mut city: ResMut<Assets<CityMaterial>>, mut blades: ResMut<Assets<Grass>>, sun: Query<Entity, With<Sun>>, mut facade: Local<u32>) {
    let v = quality.0.values();
    let Some(look) = look else { return };
    let size = std::mem::replace(&mut *facade, v.facade);
    if size != 0 && size != v.facade { commands.insert_resource(Painting(AsyncComputeTaskPool::get().spawn({ let f = v.facade; async move { pictures(f) } }))); }
    for h in look.all() { if let Some(mut m) = city.get_mut(h) { let w = m.extension.look.far.w; m.extension.look.far = Vec4::new(v.relief[0], v.relief[1], v.relief[2], w); } }
    if let Some(mut m) = blades.get_mut(&look.grass) { m.extension.far = Vec4::splat(v.grass); }
    commands.insert_resource(DirectionalLightShadowMap { size: v.shadow_map });
    for e in &sun {
        commands.entity(e).insert(CascadeShadowConfigBuilder { num_cascades: v.cascades, minimum_distance: 0.3, maximum_distance: v.shadow, first_cascade_far_bound: v.near, overlap_proportion: 0.12 }.build());
    }
}

fn sky_follows(camera: Query<&Transform, (With<Camera3d>, Without<SkyDome>)>, mut dome: Query<&mut Transform, With<SkyDome>>) {
    if let (Ok(c), Ok(mut d)) = (camera.single(), dome.single_mut()) { d.translation = c.translation; }
}
