//! The sheet of the big map on the graphics card: a few meshes on the flat camera of the interface, drawn only while the map is open.

use super::data::{self, Ground, LAND, Lines, METRO, STREET, WATER, WAY};
use super::icons::Icon;
use crate::look;
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use bevy::render::render_resource::*;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, Material2dKey, Material2dPipeline, Material2dPlugin, MeshMaterial2d};

#[derive(Clone, ShaderType)]
pub struct Numbers { view: Vec4, size: Vec4, paint: [Vec4; 24], wide: [Vec4; 24] }
#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct SheetMaterial { #[uniform(0)] n: Numbers }

const PLACE: MeshVertexAttribute = MeshVertexAttribute::new("Sheet_Place", 7401, VertexFormat::Snorm16x2);
const ENDS: MeshVertexAttribute = MeshVertexAttribute::new("Sheet_Ends", 7402, VertexFormat::Snorm16x4);
const KIND: MeshVertexAttribute = MeshVertexAttribute::new("Sheet_Kind", 7403, VertexFormat::Uint8x4);

impl Material2d for SheetMaterial {
    fn vertex_shader() -> ShaderRef { "embedded://toshkent/atlas/atlas.wesl".into() }
    fn fragment_shader() -> ShaderRef { "embedded://toshkent/atlas/atlas.wesl".into() }
    fn alpha_mode(&self) -> AlphaMode2d { AlphaMode2d::Blend }
    fn specialize(_: &Material2dPipeline, d: &mut RenderPipelineDescriptor, layout: &MeshVertexBufferLayoutRef, _: Material2dKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        let lines = layout.0.contains(ENDS);
        d.vertex.buffers = vec![layout.0.get_layout(&[if lines { ENDS } else { PLACE }.at_shader_location(0), KIND.at_shader_location(1)])?];
        if lines { d.vertex.shader_defs.push("LINES".into()); if let Some(f) = &mut d.fragment { f.shader_defs.push("LINES".into()); } }
        d.primitive.cull_mode = None;
        Ok(())
    }
}

/// The two looks of the sheet, with and without the dark edges, and the ways, which change
#[derive(Resource)]
pub struct Sheet { looks: [Handle<SheetMaterial>; 2], ways: [Entity; 2] }
#[derive(Component)]
pub struct Drawn;

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "atlas.wesl");
    app.add_plugins(Material2dPlugin::<SheetMaterial>::default());
}

fn ground(g: Ground) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(PLACE, VertexAttributeValues::Snorm16x2(g.places)).with_inserted_attribute(KIND, VertexAttributeValues::Uint8x4(g.kinds)).with_inserted_indices(Indices::U32(g.index))
}
pub fn lines(l: Lines) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(ENDS, VertexAttributeValues::Snorm16x4(l.ends)).with_inserted_attribute(KIND, VertexAttributeValues::Uint8x4(l.kinds)).with_inserted_indices(Indices::U32(l.index))
}

/// The colours of the metro lines come from the plan of the metro
pub fn spread(commands: &mut Commands, meshes: &mut Assets<Mesh>, store: &mut Assets<SheetMaterial>, o: data::Opened, metro: &shared::metro::Metro) {
    let paint = |c: u32| look::srgb(c).extend(1.0);
    let mut n = Numbers { view: Vec4::new(0.0, 0.0, 1.0, 1.0), size: Vec4::new(1e7, 1e7, data::RANGE, 0.0), /* smaller than a point until it is shown */ paint: [Vec4::ZERO; 24], wide: [Vec4::ZERO; 24] };
    for (i, c) in [0x24403a, 0x1f3a34, 0x222a35, 0x1d5570, 0x2b3542, 0x19202a].into_iter().enumerate() { n.paint[i] = paint(c); }
    for (i, (c, w, edge)) in [(0x55606e, 1.0, 0.0), (0x3b4552, 1.0, 0.0), (0x3e4856, 1.0, 0.0), (0x465362, 1.1, 0.0), (0x516071, 1.8, 0.9), (0x5f7084, 2.4, 1.0), (0x6f8299, 3.0, 1.1), (0xa07c3c, 3.6, 1.2)].into_iter().enumerate() { n.paint[STREET as usize + i] = paint(c); n.wide[STREET as usize + i] = Vec4::new(w, edge, if i == 0 { 9.0 } else { 0.0 }, 0.0); }
    for (i, l) in metro.lines.iter().enumerate().take(4) { let [r, g, b] = l.colour; n.paint[METRO as usize + i] = paint(u32::from_be_bytes([0, r, g, b])); n.wide[METRO as usize + i] = Vec4::new(3.4, 1.2, 0.0, 0.0); }
    for (i, c) in [Icon::Mark, Icon::Goal, Icon::Job].into_iter().enumerate() { n.paint[WAY as usize + i] = paint(c.colour()); n.wide[WAY as usize + i] = Vec4::new(5.5, 1.6, 0.0, 0.0); }
    n.paint[WAY as usize - 1] = paint(Icon::Mark.colour()); // from the end of the street to the mark itself
    n.wide[WAY as usize - 1] = Vec4::new(2.6, 0.0, 10.0, 0.0);
    n.paint[23] = paint(0x0c1117);

    let mut rails = Lines::default();
    for (i, l) in metro.lines.iter().enumerate().take(4) { let p: Vec<Vec2> = (0..=(l.len / 25.0) as usize).map(|k| { let s = l.mid(k as f64 * 25.0); Vec2::new(s.x as f32, s.z as f32) }).collect(); for p in data::inside(&p, o.low, o.high) { rails.all(METRO + i as u8, 0, &p); } }
    let looks = [0.0, 1.0].map(|edge| { let mut n = n.clone(); n.size.w = edge; store.add(SheetMaterial { n }) });
    let (roads, rails) = (meshes.add(lines(o.roads)), meshes.add(lines(rails)));
    // a line of no length: the shaders are made ready with it, too
    let mut none = Lines::default();
    none.put(WAY, 0, Vec2::splat(3700.0), Vec2::splat(3700.0));
    let none = meshes.add(lines(none));
    let mut put = |mesh: Handle<Mesh>, edge: usize, z: f32| commands.spawn((Drawn, Mesh2d(mesh), MeshMaterial2d(looks[edge].clone()), Transform::from_xyz(0.0, 0.0, z), NoFrustumCulling)).id();
    put(meshes.add(ground(o.ground)), 0, 1.0);
    put(meshes.add(lines(o.edges)), 0, 2.0);
    put(roads.clone(), 1, 3.0);
    put(roads, 0, 4.0);
    put(rails.clone(), 1, 5.0);
    put(rails, 0, 6.0);
    let ways = [put(none.clone(), 1, 7.0), put(none, 0, 8.0)];
    commands.insert_resource(Sheet { looks, ways });
}

fn fade(z: f32, from: f32, to: f32) -> f32 { ((z - from) / (to - from)).clamp(0.0, 1.0) }

impl Sheet {
    /// `s`: points of the interface for a metre, `k`: points of the screen for one of the interface
    pub fn show(&self, store: &mut Assets<SheetMaterial>, mid: Vec2, s: f32, k: f32, size: Vec2) {
        for h in &self.looks {
            let Some(mut m) = store.get_mut(h) else { continue };
            let n = &mut m.n;
            n.view = Vec4::new(mid.x, mid.y, s * k, k);
            n.size = Vec4::new(size.x, size.y, data::RANGE, n.size.w);
            // small things only from near
            n.paint[WATER as usize + 1].w = fade(s, 0.22, 0.55);
            for (i, (a, b)) in [(0.14, 0.4), (0.7, 1.4), (0.35, 0.8), (0.1, 0.3)].into_iter().enumerate() { n.paint[STREET as usize + i].w = fade(s, a, b) * 0.85 + if i == 3 { 0.12 } else { 0.0 }; }
            for i in 0..4 { n.paint[METRO as usize + i].w = 0.85; }
        }
    }
    pub fn ways(&self, commands: &mut Commands, meshes: &mut Assets<Mesh>, mut l: Lines) {
        if l.ends.is_empty() { l.put(WAY, 0, Vec2::splat(3700.0), Vec2::splat(3700.0)); }
        let mesh = meshes.add(lines(l));
        for e in self.ways { commands.entity(e).insert(Mesh2d(mesh.clone())); }
    }
}
#[allow(dead_code)]
const _: () = assert!(LAND < STREET && STREET + 8 <= METRO && METRO + 4 < WAY && WAY + 3 <= 23);
