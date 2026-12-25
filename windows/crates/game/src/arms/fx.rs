//! Flash, smoke, tracers, sparks, dust, brass and marks, as in `fx.js` of the browser game. Everything of one kind is one mesh, rebuilt while there is something to see.

use super::kinds::Weapon;
use super::paint::{self, *};
use super::trace::floor;
use crate::city::{Eye, Town};
use crate::look::{Solid, solid};
use crate::people::Dice;
use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// A small thing in the air: size and how much it hides change over its life
#[derive(Clone, Copy)]
struct Bit { p: Vec3, v: Vec3, c: Vec3, cell: usize, glow: bool, t: f32, life: f32, s0: f32, s1: f32, a: f32, fade: f32, drag: f32, fall: f32, floor: f32, /// how it is turned and turns; a fire grows darker as it rises
    turn: f32, spin: f32, cools: bool }
const BIT: Bit = Bit { p: Vec3::ZERO, v: Vec3::ZERO, c: Vec3::ONE, cell: SOFT, glow: false, t: 0.0, life: 1.0, s0: 0.02, s1: 0.02, a: 1.0, fade: 1.0, drag: 1.0, fall: 0.0, floor: -1e9, turn: 0.0, spin: 0.0, cools: false };
const MOST: usize = 1000;

struct Tracer { a: Vec3, d: Vec3, len: f32, s: f32 }
struct Flash { p: Vec3, d: Vec3, size: f32, turn: f32, t: f32 }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Blood, Burn, Hole }
/// A picture on the ground or a wall. `up`: the way its upper edge points
pub struct Mark { pub kind: Kind, pub cell: usize, pub p: Vec3, pub n: Vec3, pub up: Vec3, pub size: f32, pub most: f32, pub grow: f32, pub wide: f32, pub alpha: f32, pub t: f32, pub life: f32 }

struct Brass { e: Entity, p: Vec3, v: Vec3, spin: Vec3, q: Quat, size: Vec3, left: f32, hits: u8, big: bool }

/// Marks on vehicles go with them
struct Stuck { e: Entity, car: Entity }

/// A cloud of smoke
pub struct Cloud { pub p: Vec3, pub t: f32, pub r: f32, pub life: f32, puffs: Vec<[f32; 7]> }
impl Cloud {
    fn big(&self) -> f32 { (1.0 - (-self.t * 1.5).exp()) * self.r }
    fn thick(&self) -> f32 { (self.t * 1.2).min(1.0) * ((self.life - self.t) / 4.0).clamp(0.0, 1.0) }
}

#[derive(Resource)]
pub struct Fx {
    bits: Vec<Bit>, tracers: Vec<Tracer>, flashes: Vec<Flash>, pub marks: Vec<Mark>, brass: Vec<Brass>, stuck: Vec<Stuck>, pub clouds: Vec<Cloud>,
    /// where the grenade in the hand would go, and where it would land
    pub path: Vec<Vec3>, light: (Vec3, f32, f32), pub dice: Dice, tick: f32, changed: bool,
    /// brass that has just touched the ground
    pub rang: Vec<(Vec3, bool)>,
}
impl Default for Fx { fn default() -> Self { Fx { bits: Vec::new(), tracers: Vec::new(), flashes: Vec::new(), marks: Vec::new(), brass: Vec::new(), stuck: Vec::new(), clouds: Vec::new(), path: Vec::new(), light: (Vec3::ZERO, 0.0, 0.0), dice: Dice::new(4711), tick: 0.0, changed: false, rang: Vec::new() } } }

#[derive(Component, Clone, Copy, PartialEq, Debug)]
enum Layer { Wet, Dry, Smoke, Air, Glow }
/// Things that all of it is made of
#[derive(Resource)]
struct Kit { shell: Handle<Mesh>, brass: Vec<(u32, Handle<Solid>)>, marks: [Handle<Mesh>; 2], mark: [Handle<Solid>; 2] }
/// What marks on the ground are made of, for tyre tracks
#[derive(Resource)]
pub struct Ground(pub Handle<Solid>);
#[derive(Component)]
struct Light;

pub fn plugin(app: &mut App) { app.init_resource::<Fx>().add_systems(Startup, setup.after(crate::look::setup)).add_systems(Update, draw.after(crate::view::Chased)); }

fn hex(c: u32) -> Vec3 { Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8).to_linear().to_vec3() }
/// Smaller than a pixel far away, so it is drawn only by day: a lamp of `k` times 15 candela
const CANDELA: f32 = 15.0 * 4.0 * PI;

pub fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut meshes: ResMut<Assets<Mesh>>, mut store: ResMut<Assets<Solid>>) {
    let sheet = images.add(paint::sheet());
    let base = StandardMaterial { base_color_texture: Some(sheet.clone()), alpha_mode: AlphaMode::Blend, reflectance: 0.35, ..default() };
    for layer in [Layer::Wet, Layer::Dry, Layer::Smoke, Layer::Air, Layer::Glow] {
        let m = match layer {
            Layer::Wet => StandardMaterial { perceptual_roughness: 0.16, reflectance: 0.5, depth_bias: -300.0, ..base.clone() },
            Layer::Dry => StandardMaterial { perceptual_roughness: 0.92, depth_bias: -300.0, ..base.clone() },
            Layer::Smoke => StandardMaterial { perceptual_roughness: 1.0, reflectance: 0.0, double_sided: true, cull_mode: None, depth_bias: -0.4, ..base.clone() },
            Layer::Air => StandardMaterial { unlit: true, cull_mode: None, ..base.clone() },
            Layer::Glow => StandardMaterial { unlit: true, cull_mode: None, alpha_mode: AlphaMode::Add, fog_enabled: false, depth_bias: 0.4, ..base.clone() },
        };
        let m = store.add(solid(m));
        if layer == Layer::Dry { commands.insert_resource(Ground(m.clone())); }
        let mut e = commands.spawn((layer, Mesh3d(meshes.add(Quads::default().mesh())), MeshMaterial3d(m), Transform::default(), Visibility::Visible, NotShadowCaster, NoFrustumCulling, Aabb::default()));
        if matches!(layer, Layer::Air | Layer::Glow | Layer::Smoke) { e.insert(NotShadowReceiver); }
    }
    commands.spawn((Light, PointLight { color: Color::srgb_u8(255, 178, 90), intensity: 0.0, range: 14.0, shadow_maps_enabled: false, ..default() }, Transform::default(), Visibility::Hidden));
    let brass = super::kinds::ARMS.iter().filter_map(|w| w.shell).map(|s| s.2).collect::<std::collections::BTreeSet<_>>();
    let brass = brass.into_iter().map(|c| (c, store.add(solid(StandardMaterial { base_color: Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8), metallic: 0.9, perceptual_roughness: 0.3, ..default() })))).collect();
    let on_car = |n: usize, rough: f32| { let mut q = Quads::default(); q.flat(Vec3::ZERO, Vec3::X * 0.5, Vec3::Y * 0.5, Vec3::Z, cell(n), Vec4::ONE); (q.mesh(), solid(StandardMaterial { perceptual_roughness: rough, depth_bias: 8.0, ..base.clone() })) };
    let (dent, crack) = (on_car(DENT, 0.35), on_car(CRACK, 0.2));
    commands.insert_resource(Kit { shell: meshes.add(Cylinder { radius: 1.0, half_height: 0.5 }.mesh().resolution(10)), brass, marks: [meshes.add(dent.0), meshes.add(crack.0)], mark: [store.add(dent.1), store.add(crack.1)] });
}

/// Four corners at a time
#[derive(Default)]
pub struct Quads { p: Vec<[f32; 3]>, n: Vec<[f32; 3]>, uv: Vec<[f32; 2]>, c: Vec<[f32; 4]>, i: Vec<u32> }
impl Quads {
    fn corners(&mut self, at: [Vec3; 4], n: Vec3, [l, t, r, b]: [f32; 4], c: [Vec4; 4]) {
        let s = self.p.len() as u32;
        self.p.extend(at.map(|p| p.to_array()));
        self.n.extend([n.to_array(); 4]);
        self.uv.extend([[l, b], [r, b], [r, t], [l, t]]);
        self.c.extend(c.map(|c| c.to_array()));
        self.i.extend([s, s + 1, s + 2, s, s + 2, s + 3]);
    }
    /// `x` and `y`: half of its width and height
    fn flat(&mut self, at: Vec3, x: Vec3, y: Vec3, n: Vec3, uv: [f32; 4], c: Vec4) { self.corners([at - x - y, at + x - y, at + x + y, at - x + y], n, uv, [c; 4]); }
    pub fn plain(&mut self, at: [Vec3; 4], c: [Vec4; 4]) { self.corners(at, Vec3::Y, cell(PLAIN), c); }
    pub fn mesh(mut self) -> Mesh {
        if self.p.is_empty() { self.flat(Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, Vec3::Y, [0.0; 4], Vec4::ZERO); }
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.p).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.n)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.c).with_inserted_indices(Indices::U32(self.i))
    }
}

impl Fx {
    pub fn r(&mut self, a: f32, b: f32) -> f32 { self.dice.between(a, b) }
    fn away(&mut self, n: Vec3, k: f32) -> Vec3 { n + Vec3::new(self.r(-k, k), self.r(-k, k), self.r(-k, k)) }
    fn put(&mut self, b: Bit) { if self.bits.len() >= MOST { let i = self.dice.below(MOST); self.bits[i] = b; } else { self.bits.push(b); } }

    pub fn muzzle(&mut self, p: Vec3, d: Vec3, k: f32) {
        let (size, turn) = (k * self.r(0.2, 0.3), self.r(0.0, TAU));
        if self.flashes.len() > 7 { self.flashes.remove(0); }
        self.flashes.push(Flash { p, d, size, turn, t: 0.045 });
        self.light = (p + d * 0.25, 0.055, k);
        for _ in 0..4 {
            let v = d * self.r(0.8, 3.4) * k + Vec3::new(self.r(-0.25, 0.25), self.r(0.0, 0.35), self.r(-0.25, 0.25));
            let (life, s1) = (self.r(0.5, 1.1), self.r(0.35, 0.6) * k);
            self.put(Bit { p, v, c: Vec3::new(0.52, 0.5, 0.48), life, s0: 0.05, s1, a: 0.22, drag: 5.0, fall: -0.35, ..BIT });
        }
    }
    pub fn tracer(&mut self, a: Vec3, b: Vec3) { let len = a.distance(b); if len > 3.0 { self.tracers.push(Tracer { a, d: (b - a) / len, len, s: 1.0 }); } }
    pub fn dust(&mut self, town: &Town, p: Vec3, n: Vec3, c: u32, k: f32) {
        let q = hex(c);
        for _ in 0..5 { let (v, life, s1) = (self.away(n, 0.5) * self.r(0.5, 2.0) * k, self.r(0.5, 1.2), self.r(0.3, 0.7) * k); self.put(Bit { p, v, c: q, life, s0: 0.05, s1, a: 0.42, drag: 4.0, fall: 0.4, ..BIT }); }
        let floor = floor(town, p) + 0.01;
        for _ in 0..9 { let (v, c, life, s0) = (self.away(n, 0.8) * self.r(1.0, 4.2), q * self.r(0.5, 1.0), self.r(0.4, 0.9), self.r(0.008, 0.024)); self.put(Bit { p, v, c, cell: DOT, life, s0, s1: 0.008, fall: 9.8, drag: 0.4, floor, fade: 0.4, ..BIT }); }
    }
    pub fn sparks(&mut self, town: &Town, p: Vec3, n: Vec3, k: f32) {
        let floor = floor(town, p) + 0.01;
        for _ in 0..(12.0 * k) as usize { let (v, c, life, s0) = (self.away(n, 0.9) * self.r(1.5, 7.0), Vec3::new(1.0, self.r(0.45, 0.8), 0.18), self.r(0.12, 0.45), self.r(0.012, 0.026)); self.put(Bit { p, v, c, cell: DOT, glow: true, life, s0, s1: 0.005, fall: 9.8, drag: 1.2, floor, ..BIT }); }
    }
    pub fn glass(&mut self, town: &Town, p: Vec3, n: Vec3) {
        let floor = floor(town, p) + 0.01;
        for _ in 0..16 { let (v, life, s0) = (self.away(n, 0.9) * self.r(0.6, 3.0), self.r(0.5, 1.0), self.r(0.008, 0.02)); self.put(Bit { p, v, c: Vec3::new(0.75, 0.88, 0.9), cell: DOT, life, s0, s1: 0.008, fall: 9.8, drag: 0.4, floor, fade: 0.3, ..BIT }); }
    }
    /// The spray itself; what it leaves on the ground is `blood.rs`
    pub fn spray(&mut self, town: &Town, p: Vec3, d: Vec3, k: f32) {
        let c = Vec3::new(0.15, 0.005, 0.004);
        for _ in 0..(2.0 + 3.0 * k) as usize { let (v, life, s1) = (d * self.r(0.4, 2.2) + self.away(Vec3::ZERO, 0.35), self.r(0.18, 0.42), self.r(0.14, 0.3) * (0.6 + k * 0.4)); self.put(Bit { p, v, c, life, s0: 0.03, s1, a: 0.5, drag: 5.0, fall: 1.5, ..BIT }); }
        let floor = floor(town, p) + 0.012;
        for _ in 0..(6.0 + 16.0 * k) as usize { let (v, life, s0, s1) = (d * self.r(0.4, 3.8) * k.sqrt() + self.away(Vec3::Y * 0.45, 0.8), self.r(0.5, 1.1), self.r(0.006, 0.02), self.r(0.006, 0.014)); self.put(Bit { p, v, c, cell: DOT, life, s0, s1, fall: 9.8, drag: 0.3, floor, fade: 0.25, ..BIT }); }
    }
    pub fn blast(&mut self, town: &Town, p: Vec3) {
        let q = p + Vec3::Y * 0.25;
        for _ in 0..20 { let v = Vec3::new(self.r(-1.0, 1.0), self.r(-0.1, 1.2), self.r(-1.0, 1.0)) * self.r(2.0, 11.0); let (c, life, s1) = (Vec3::new(1.0, self.r(0.38, 0.66), self.r(0.08, 0.22)), self.r(0.14, 0.38), self.r(1.3, 2.8)); self.put(Bit { p: q, v, c, glow: true, life, s0: 0.5, s1, a: 0.85, drag: 7.0, ..BIT }); }
        for i in 0..44 { let v = Vec3::new(self.r(-1.0, 1.0), self.r(0.0, 1.2), self.r(-1.0, 1.0)) * self.r(1.5, 9.0); let (life, s1) = (self.r(1.4, 4.0), self.r(2.6, 4.6)); self.put(Bit { p: q, v, c: hex([0x55504a, 0x77706a, 0x8f877c][i % 3]), life, s0: 1.2, s1, a: 0.34, drag: 3.2, fall: -0.35, ..BIT }); }
        let floor = floor(town, q) + 0.01;
        for _ in 0..60 { let v = Vec3::new(self.r(-1.0, 1.0), self.r(0.2, 1.7), self.r(-1.0, 1.0)) * self.r(3.0, 11.0); let (life, s0) = (self.r(0.8, 1.7), self.r(0.02, 0.07)); self.put(Bit { p: q, v, c: Vec3::new(0.09, 0.08, 0.07), cell: DOT, life, s0, s1: 0.02, fall: 9.8, drag: 0.5, floor, fade: 0.3, ..BIT }); }
        self.sparks(town, q, Vec3::Y, 3.0);
        self.light = (q + Vec3::Y * 0.7, 0.16, 12.0);
    }
    pub fn flash(&mut self, p: Vec3) {
        for _ in 0..6 { let s1 = self.r(2.0, 4.0); self.put(Bit { p, glow: true, life: 0.16, s0: 0.6, s1, ..BIT }); }
        for _ in 0..8 { let (v, life, s1) = (self.away(Vec3::Y * 0.4, 1.0), self.r(0.8, 1.8), self.r(0.7, 1.4)); self.put(Bit { p, v, c: Vec3::splat(0.7), life, s0: 0.2, s1, a: 0.35, drag: 3.0, fall: -0.3, ..BIT }); }
        self.light = (p + Vec3::Y * 0.5, 0.14, 16.0);
    }
    pub fn smoke(&mut self, p: Vec3, w: &Weapon) {
        if self.clouds.len() >= 4 { self.clouds.remove(0); }
        let puffs = (0..34).map(|_| { let (a, d) = (self.r(0.0, TAU), self.r(0.0, 1.0).sqrt()); [a.cos() * d * 0.78, self.r(0.08, 0.62) * (1.15 - d * 0.5), a.sin() * d * 0.78, self.r(0.75, 1.15), self.r(0.0, TAU), self.r(-0.12, 0.12), self.r(0.72, 1.12)] }).collect();
        self.clouds.push(Cloud { p, t: 0.0, r: w.radius, life: w.lasts, puffs });
    }
    /// How much smoke lies between two points, 0 to 1
    pub fn smoky(&self, a: Vec3, b: Vec3) -> f32 {
        let l = a.distance(b).max(1e-3);
        self.clouds.iter().map(|c| { let m = c.p + Vec3::Y * c.r * 0.3; let t = (m - a).dot((b - a) / l).clamp(0.0, l); c.thick() * ((c.big() - (a + (b - a) / l * t).distance(m)) / 1.2).clamp(0.0, 1.0) }).fold(0.0, f32::max)
    }

    pub fn mark(&mut self, m: Mark) {
        let hole = m.kind == Kind::Hole;
        let most = if hole { 80 } else { 200 };
        if self.marks.iter().filter(|o| (o.kind == Kind::Hole) == hole).count() >= most { let i = self.marks.iter().position(|o| (o.kind == Kind::Hole) == hole).unwrap(); self.marks.remove(i); }
        self.marks.push(m);
        self.changed = true;
    }
    pub fn hole(&mut self, p: Vec3, n: Vec3, size: f32) {
        let (up, size) = (self.across(n), size * self.r(0.8, 1.2));
        self.mark(Mark { kind: Kind::Hole, cell: HOLE, p: p + n * 0.006, n, up, size, most: size, grow: 0.0, wide: 1.0, alpha: 1.0, t: 0.0, life: 1e9 });
    }
    /// Any direction along a surface
    pub fn across(&mut self, n: Vec3) -> Vec3 { let v = Vec3::new(self.r(-1.0, 1.0), self.r(-1.0, 1.0), self.r(-1.0, 1.0)); (v - n * v.dot(n)).normalize_or(n.any_orthonormal_vector()) }

    // ---------- vehicles, after `effects.js` of the browser game. `v`: how fast the vehicle goes

    fn soft(&mut self, p: Vec3, v: Vec3, c: Vec3, a: f32, (s0, grow, life): (f32, f32, f32), lift: f32) {
        let (turn, spin) = (self.r(0.01, TAU), self.r(-1.0, 1.0));
        self.put(Bit { p, v, c, cell: PUFF, life, s0, s1: s0 + grow * life, a, fall: -lift, turn, spin, ..BIT });
    }
    fn near(&mut self, x: f32, y: f32, z: f32) -> Vec3 { Vec3::new(self.r(-x, x), self.r(-y, y), self.r(-z, z)) }
    pub fn steam(&mut self, p: Vec3, v: Vec3, k: f32) { let (d, w) = (self.near(0.25, 0.0, 0.15), v * 0.5 + self.near(0.3, 0.5, 0.3) + Vec3::Y * 1.5); self.soft(p + d, w.with_y(w.y - v.y * 0.5), Vec3::new(0.86, 0.88, 0.9), 0.3 * k, (0.25, 1.5, 1.3), 0.6); }
    pub fn fume(&mut self, p: Vec3, v: Vec3, dark: f32) {
        let (d, w, c) = (self.near(0.22, 0.0, 0.2), v.with_y(0.0) * 0.4 + self.near(0.4, 0.5, 0.4) + Vec3::Y * 1.8, 0.3 - 0.27 * dark);
        self.soft(p + d, w, Vec3::new(c, c, c * 1.03), 0.34 + 0.36 * dark, (0.45, 1.9, 2.6 + dark * 1.6), 0.9);
    }
    pub fn flame(&mut self, p: Vec3, v: Vec3, k: f32) {
        let (d, w, green, life, turn, spin) = (self.near(0.34 * k, 0.05, 0.3 * k), v.with_y(0.0) * 0.5 + self.near(0.3, 0.6, 0.3) + Vec3::Y * 1.7, self.r(0.33, 0.57), self.r(0.45, 0.85), self.r(0.01, TAU), self.r(-1.0, 1.0));
        self.put(Bit { p: p + d, v: w, c: Vec3::new(1.7, green, 0.025), cell: PUFF, glow: true, life, s0: 0.85 * k, s1: (0.75 * k - 0.6 * life).max(0.05), a: 0.55, fall: -2.0, turn, spin, cools: true, ..BIT });
    }
    pub fn rubber(&mut self, p: Vec3, v: Vec3, k: f32) { let (d, w) = (self.near(0.1, 0.0, 0.1) + Vec3::Y * 0.1, v.with_y(0.0) * 0.18 + self.near(0.5, 0.25, 0.5) + Vec3::Y * 0.65); self.soft(p + d, w, Vec3::new(0.8, 0.8, 0.82), 0.1 + 0.24 * k, (0.35, 2.3, 1.1 + k), 0.25); }
    pub fn dirt(&mut self, p: Vec3, v: Vec3, k: f32) { let (d, w) = (self.near(0.15, 0.0, 0.15) + Vec3::Y * 0.1, v.with_y(0.0) * 0.25 + self.near(0.6, 0.4, 0.6) + Vec3::Y * 0.9); self.soft(p + d, w, Vec3::new(0.55, 0.45, 0.33), 0.1 + 0.22 * k, (0.4, 2.2, 1.6), 0.1); }
    pub fn spark(&mut self, p: Vec3, v: Vec3, n: Vec3) { let (w, life) = (v.with_y(0.0) * 0.6 + n.with_y(0.0) * 3.0 + self.near(3.0, 1.5, 3.0) + Vec3::Y * 2.5, self.r(0.35, 0.85)); self.put(Bit { p, v: w, c: Vec3::new(1.6, 0.85, 0.3), cell: DOT, glow: true, life, s0: 0.035, s1: 0.03, fall: 9.8, drag: 0.5, ..BIT }); }
    /// Bits of a window
    pub fn shard(&mut self, p: Vec3, v: Vec3, floor: f32) { let (d, w, s0) = (self.near(0.4, 0.2, 0.4), v.with_y(0.0) * 0.7 + self.near(2.5, 1.5, 2.5) + Vec3::Y * 1.5, self.r(0.02, 0.05)); self.put(Bit { p: p + d, v: w, c: Vec3::new(0.72, 0.84, 0.84), cell: DOT, life: 1.6, s0, s1: s0, a: 0.85, fall: 9.8, drag: 0.3, floor: floor + 0.02, fade: 0.4, ..BIT }); }
    /// Bits of paint and plastic
    pub fn chip(&mut self, p: Vec3, v: Vec3, c: f32, floor: f32) { let (d, w, s0) = (self.near(0.3, 0.2, 0.3), v.with_y(0.0) * 0.5 + self.near(3.0, 1.5, 3.0) + Vec3::Y * 2.5, self.r(0.03, 0.09)); self.put(Bit { p: p + d, v: w, c: Vec3::splat(c), cell: DOT, life: 1.8, s0, s1: s0, fall: 9.8, drag: 0.3, floor: floor + 0.02, fade: 0.4, ..BIT }); }
    /// The bullet marks of a vehicle that has been repaired
    pub fn clean(&mut self, commands: &mut Commands, car: Entity) { self.stuck.retain(|s| s.car != car || { commands.entity(s.e).try_despawn(); false }); }
    /// A fire that burns on; a flash is brighter
    pub fn glow(&mut self, p: Vec3, k: f32) { if self.light.1 < 0.021 { self.light = (p, 0.02, k); } }
    pub fn lit(&mut self, p: Vec3, seconds: f32, k: f32) { self.light = (p, seconds, k); }
    pub fn no_blood(&mut self) { self.marks.retain(|m| m.kind != Kind::Blood); self.changed = true; }
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct Things<'w, 's> { pub commands: Commands<'w, 's>, kit: Option<Res<'w, Kit>> }
impl Things<'_, '_> {
    /// One mark of each kind, for the loading screen
    pub fn samples(&mut self, at: Transform) -> Vec<Entity> { let Some(kit) = &self.kit else { return Vec::new() }; (0..2).map(|i| self.commands.spawn((Mesh3d(kit.marks[i].clone()), MeshMaterial3d(kit.mark[i].clone()), at.with_scale(Vec3::splat(0.1)), NotShadowCaster)).id()).collect() }
    /// A mark on a vehicle. `place` and `turn`: where the vehicle is
    pub fn on_car(&mut self, fx: &mut Fx, car: Entity, (place, turn): (Vec3, Quat), p: Vec3, n: Vec3, glass: bool) {
        let Some(kit) = &self.kit else { return };
        let size = if glass { fx.r(0.2, 0.32) } else { fx.r(0.045, 0.06) };
        let (back, spin) = (turn.inverse(), fx.r(0.0, TAU));
        let at = Transform::from_translation(back * (p + n * 0.004 - place)).with_rotation(back * Quat::from_rotation_arc(Vec3::Z, n) * Quat::from_rotation_z(spin)).with_scale(Vec3::splat(size));
        let e = self.commands.spawn((Mesh3d(kit.marks[glass as usize].clone()), MeshMaterial3d(kit.mark[glass as usize].clone()), at, NotShadowCaster, ChildOf(car))).id();
        fx.stuck.push(Stuck { e, car });
        if fx.stuck.len() > 60 { let old = fx.stuck.remove(0); self.commands.entity(old.e).try_despawn(); }
    }
    pub fn casing(&mut self, fx: &mut Fx, p: Vec3, v: Vec3, (r, l, c): (f32, f32, u32)) {
        let Some(kit) = &self.kit else { return };
        let Some((_, m)) = kit.brass.iter().find(|b| b.0 == c) else { return };
        let (spin, q) = (Vec3::new(fx.r(-30.0, 30.0), fx.r(-30.0, 30.0), fx.r(-30.0, 30.0)), Quat::from_euler(EulerRot::XYZ, fx.r(0.0, TAU), fx.r(0.0, TAU), 0.0));
        let e = self.commands.spawn((Mesh3d(kit.shell.clone()), MeshMaterial3d(m.clone()), Transform::from_translation(p).with_rotation(q).with_scale(Vec3::new(r, l, r)))).id();
        fx.brass.push(Brass { e, p, v, spin, q, size: Vec3::new(r, l, r), left: 6.0, hits: 0, big: r > 0.008 });
        if fx.brass.len() > 40 { let old = fx.brass.remove(0); self.commands.entity(old.e).try_despawn(); }
    }
}

/// The light of the hour on smoke and dust, which have no shader of their own for it: 1 at noon
fn hour(l: &crate::day::Light) -> Vec3 {
    let of = |l: &crate::day::Light| (l.low * 0.5 + l.top * 0.5 + l.sun * 0.12) * l.exp * l.bright;
    let noon = of(&crate::day::Light::at(12.0, 0.0, 0.0)).element_sum() / 3.0;
    // mostly its strength: a cloud in the red of the evening would look like a fire
    let now = of(l) / noon;
    (now * 0.25 + Vec3::splat(now.element_sum() / 3.0 * 0.75)).clamp(Vec3::splat(0.03), Vec3::ONE)
}

fn draw(mut commands: Commands, day: Res<crate::day::Day>, screen: Res<State<crate::ui::Mode>>, time: Res<Time>, town: Res<Town>, eye: Res<Eye>, mut fx: ResMut<Fx>, mut meshes: ResMut<Assets<Mesh>>, camera: Query<&Transform, (With<Camera3d>, Without<Layer>, Without<Light>)>,
    mut layers: Query<(&Layer, &Mesh3d, &mut Transform, &mut Visibility)>, mut light: Query<(&mut PointLight, &mut Transform, &mut Visibility), (With<Light>, Without<Layer>)>, mut others: Query<&mut Transform, (Without<Layer>, Without<Light>, Without<Camera3d>)>) {
    let Ok(cam) = camera.single() else { return };
    if *screen.get() == crate::ui::Mode::Loading { return; } // the empty layers are seen, so that their shaders are ready
    let (dt, eye, fx) = (time.delta_secs(), eye.0, &mut *fx);
    let (right, up) = (*cam.right(), *cam.up());

    // ---- brass
    for b in &mut fx.brass {
        b.left -= dt;
        if b.hits >= 4 { continue; }
        b.v.y -= 9.8 * dt;
        b.p += b.v * dt;
        b.q = (b.q * Quat::from_euler(EulerRot::XYZ, b.spin.x * dt, b.spin.y * dt, b.spin.z * dt)).normalize();
        let g = floor(&town, b.p) + b.size.x;
        if b.p.y < g {
            b.p.y = g;
            if b.hits == 0 { fx.rang.push((b.p, b.big)); }
            b.hits += 1;
            b.v *= Vec3::new(0.55, -0.35, 0.55);
            b.spin *= 0.5;
            if b.hits >= 4 { let a = b.spin.x * 7.0; b.q = Quat::from_rotation_arc(Vec3::Y, Vec3::new(a.cos(), 0.0, a.sin())); }
        }
        if let Ok(mut t) = others.get_mut(b.e) { (t.translation, t.rotation) = (b.p, b.q); }
    }
    fx.brass.retain(|b| b.left > 0.0 || { commands.entity(b.e).try_despawn(); false });

    // ---- air and glow
    let (mut air, mut glow, light_now) = (Quads::default(), Quads::default(), hour(&day.light));
    for b in &mut fx.bits {
        b.t += dt;
        let (u, k) = ((b.t / b.life).min(1.0), (-b.drag * dt).exp());
        b.v.y -= b.fall * dt;
        b.v *= k;
        b.p += b.v * dt;
        if b.p.y < b.floor { b.p.y = b.floor; b.v *= Vec3::new(0.5, -0.3, 0.5); }
        let s = (b.s0 + (b.s1 - b.s0) * u.sqrt()) / 2.0;
        let a = b.a * (1.0 - u).powf(b.fade) * (u * 14.0 + 0.35).min(1.0) * if b.turn == 0.0 { 1.0 } else { ((b.p.distance(eye) - s) / 2.5).clamp(0.0, 1.0) }; // nobody looks out of a cloud
        let q = if b.glow { &mut glow } else { &mut air };
        let c = if b.cools { b.c * Vec3::new(1.0, 1.0 - 0.6 * u, 1.0) } else if b.glow { b.c } else { b.c * light_now };
        if b.turn == 0.0 { q.flat(b.p - eye, right * s, up * s, Vec3::Y, cell(b.cell), c.extend(a)); continue; }
        let (k, l) = (b.turn + b.spin * b.t).sin_cos();
        q.flat(b.p - eye, (right * l + up * k) * s, (up * l - right * k) * s, Vec3::Y, cell(b.cell), c.extend(a));
    }
    fx.bits.retain(|b| b.t < b.life);
    for f in &mut fx.flashes {
        f.t -= dt;
        let q = Quat::from_rotation_arc(Vec3::Z, f.d) * Quat::from_rotation_z(f.turn);
        let (x, y, z, at) = (q * Vec3::X * f.size, q * Vec3::Y * f.size, f.d * f.size, f.p - eye);
        glow.flat(at, x / 2.0, y / 2.0, Vec3::Y, cell(STAR), Vec4::ONE);
        for a in [0.0f32, 1.05, 2.1] { glow.flat(at + z * 0.72, z * 0.75, (x * a.cos() + y * a.sin()) * 0.275, Vec3::Y, cell(JET), Vec4::ONE); }
    }
    fx.flashes.retain(|f| f.t > 0.0);
    for t in &mut fx.tracers {
        let (a, b) = (t.a + t.d * t.s - eye, t.a + t.d * t.len.min(t.s + 7.0) - eye);
        let w = |p: Vec3| p.cross(t.d).normalize_or(up) * (p.length() * 0.0008).max(0.004);
        let (wa, wb) = (w(a), w(b));
        let [l, top, r, bottom] = cell(PLAIN);
        let (dark, bright) = (Vec4::new(0.1, 0.05, 0.02, 1.0), Vec4::new(0.9, 0.62, 0.3, 1.0));
        glow.corners([a - wa, b - wb, b + wb, a + wa], Vec3::Y, [l, top, r, bottom], [dark, bright, bright, dark]);
        t.s += dt * 330.0;
    }
    fx.tracers.retain(|t| t.s < t.len);
    for (i, p) in fx.path.iter().enumerate() {
        let (at, last) = (*p - eye, i + 1 == fx.path.len());
        let s = at.length() * 0.0022;
        air.flat(at, right * s, up * s, Vec3::Y, cell(DOT), hex(0xffe2a0).extend(0.85));
        if last { for k in 0..24 { let (a, b) = (k as f32 / 24.0 * TAU, (k + 1) as f32 / 24.0 * TAU); let d = |a: f32, r: f32| at + Vec3::new(a.cos() * r, 0.015, a.sin() * r); air.corners([d(a, 0.2), d(b, 0.2), d(b, 0.27), d(a, 0.27)], Vec3::Y, cell(PLAIN), [hex(0xffc65c).extend(0.8); 4]); } }
    }

    // ---- marks
    fx.tick += dt;
    let slow = fx.tick > 0.2;
    for m in &mut fx.marks { if m.grow > 0.0 && m.size < m.most { m.size += dt * m.grow * m.most * (1.08 - m.size / m.most); fx.changed = true; } if slow { m.t += fx.tick; } }
    if slow { fx.tick = 0.0; let n = fx.marks.len(); fx.marks.retain(|m| m.t < m.life); fx.changed |= n != fx.marks.len() || fx.marks.iter().any(|m| m.kind != Kind::Hole); }
    let marks = std::mem::take(&mut fx.changed).then(|| {
        let (mut wet, mut dry) = (Quads::default(), Quads::default());
        for (i, m) in fx.marks.iter().enumerate() {
            let (x, a) = (m.up.cross(m.n), m.alpha * ((m.life - m.t) / 12.0).clamp(0.0, 1.0));
            let at = m.p + m.n * ((i % 12) as f32 * 0.0006) - eye;
            let put = |to: &mut Quads, c: Vec3, a: f32| if a > 0.004 { to.flat(at, x * m.size * m.wide / 2.0, m.up * m.size / 2.0, m.n, cell(m.cell), c.extend(a)) };
            match m.kind {
                Kind::Hole => put(&mut dry, Vec3::ONE, a),
                Kind::Burn => put(&mut dry, Vec3::new(0.012, 0.011, 0.01), a),
                Kind::Blood => { let d = (m.t / 40.0).min(1.0); put(&mut wet, Vec3::new(0.115, 0.004, 0.004).lerp(Vec3::new(0.042, 0.009, 0.007), d), a * (1.0 - d)); put(&mut dry, Vec3::new(0.05, 0.008, 0.006), a * d); }
            }
        }
        (wet, dry)
    });
    let (wet, dry) = marks.map_or((None, None), |(a, b)| (Some(a), Some(b)));

    // ---- clouds: soft cards that face the camera, in light from above, thinner at the ground and close to the eye
    let mut smoke = Quads::default();
    for c in &mut fx.clouds {
        c.t += dt;
        let (b, a) = (c.big(), c.thick());
        for [x, y, z, s, turn, spin, shade] in &c.puffs {
            let at = c.p + Vec3::new(x * b + (c.t * 0.25 + turn).sin() * 0.15, y * b + c.t * 0.02, z * b) - eye;
            let (r, half) = (turn + spin * c.t, b * s / 2.0);
            let near = ((at.length() - 0.4) / 1.6).clamp(0.12, 1.0);
            let (ax, ay) = (right * r.cos() + up * r.sin(), up * r.cos() - right * r.sin());
            let [l, t, rr, bb] = cell(PUFF);
            const N: usize = 4;
            for i in 0..N { for j in 0..N {
                let f = |i: usize, j: usize| { let (u, v) = (i as f32 / N as f32, j as f32 / N as f32); at + ax * (u * 2.0 - 1.0) * half + ay * (v * 2.0 - 1.0) * half };
                let q = [f(i, j), f(i + 1, j), f(i + 1, j + 1), f(i, j + 1)];
                let col = q.map(|p| { let h = ((p.y + eye.y - c.p.y) / 0.6).clamp(0.0, 1.0); (hex(0xb9bcbd) * shade).extend(a * near * h * h * (3.0 - 2.0 * h)) });
                let uv = |i: usize, j: usize| [l + (rr - l) * i as f32 / N as f32, bb + (t - bb) * j as f32 / N as f32];
                let ([u0, v0], [u1, v1]) = (uv(i, j), uv(i + 1, j + 1));
                smoke.corners(q, Vec3::Y, [u0, v1, u1, v0], col);
            } }
        }
    }
    fx.clouds.retain(|c| c.t < c.life);

    let mut all = [(Layer::Wet, wet), (Layer::Dry, dry), (Layer::Smoke, Some(smoke)), (Layer::Air, Some(air)), (Layer::Glow, Some(glow))];
    for (layer, mesh, mut at, mut seen) in &mut layers {
        let Some(q) = all.iter_mut().find(|a| a.0 == *layer).and_then(|a| a.1.take()) else { continue };
        let on = !q.p.is_empty();
        let v = if on { Visibility::Visible } else { Visibility::Hidden };
        if *seen != v { *seen = v; }
        if !on { continue; }
        at.translation = eye; // everything is told from the eye, which keeps the numbers small
        let _ = meshes.insert(&mesh.0, q.mesh());
    }
    let (p, t, k) = &mut fx.light;
    if let Ok((mut l, mut at, mut seen)) = light.single_mut() {
        let on = *t > 0.0;
        if on { l.intensity = CANDELA * *k; l.range = if *k > 5.0 { 40.0 } else { 14.0 }; at.translation = *p; }
        let v = if on { Visibility::Visible } else { Visibility::Hidden };
        if *seen != v { *seen = v; }
    }
    *t -= dt;
}
