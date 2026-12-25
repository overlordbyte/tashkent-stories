//! Puts the tiles of the city on the stage: those near the player are opened on other threads and handed to the graphics card a few at a time;
//! those left behind go again. The haze hides where the city ends for the time being.

use crate::look::{CityMaterial, Look, Quality, Solid, solid};
use crate::metro::holes::Holes;
use crate::pak::{self, Parts};
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::mesh::{MeshTag, PrimitiveTopology};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use serde::Deserialize;
use shared::water::Water;
use shared::city::Block;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Arc;

#[derive(Deserialize)]
struct Meta { ts: f32, tiles: Vec<String>, names: Vec<String>, landmarks: usize, alone: Vec<Alone> }
/// A model that stands by itself, as the TV tower does. `solid`: places and radii of its legs
#[derive(Deserialize)]
struct Alone { id: String, parts: Vec<Piece>, solid: Vec<[f32; 3]> }
/// `pictures`: has one of its colour, one of its own light
#[derive(Deserialize)]
struct Piece { colour: [f32; 3], rough: f32, metal: f32, glow: [f32; 3], pictures: [bool; 2] }

#[derive(Deserialize)]
struct Tile { meshes: Vec<Part>, dress: Vec<[f32; 3]>, wires: usize }
#[derive(Deserialize)]
struct Part { mat: String, far: f32, at: usize }

/// The model of a tree, a lamp or a pole as plain numbers
pub struct Model { places: Vec<[f32; 3]>, normals: Vec<u8>, colours: Vec<u8>, uv: Vec<f32>, index: Vec<u16> }
impl Model {
    pub fn open(name: &str) -> Self {
        let p = Parts::<()>::open_plain(name);
        Model { places: p.floats(0).as_chunks().0.to_vec(), normals: p.bytes(1).to_vec(), colours: p.bytes(2).to_vec(), uv: p.floats(3), index: bytemuck::pod_collect_to_vec(p.bytes(4)) }
    }
    /// The inside of a crown is a few closed balls of 80 triangles, the last ones of the model. From below they look like
    /// balls, so a spray of leaves grows out of each triangle and hides the round edge
    fn leafy(mut self, balls: usize) -> (Mesh, Aabb) {
        let from = self.index.len() - balls * 240;
        for ball in self.index[from..].to_vec().chunks(240) {
            let at = |s: &Model, i: u16| Vec3::from(s.places[i as usize]);
            let middle = ball.iter().map(|i| at(&self, *i)).sum::<Vec3>() / 240.0;
            for (k, t) in ball.chunks(3).enumerate() {
                let [a, b, c] = [0, 1, 2].map(|j| at(&self, t[j]));
                let (foot, size) = ((a + b + c) / 3.0, (a - b).length() * 0.85);
                let out = (foot - middle).normalize_or(Vec3::Y);
                let (sin, cos) = (k as f32 * 2.4).sin_cos();
                let along = out.any_orthonormal_vector();
                let side = along * cos + out.cross(along) * sin;
                let up = (out + out.cross(side) * 0.8 - Vec3::Y * 0.25).normalize();
                let cell = |v: f32| if v < 0.5 { 0.0 } else { 0.5 };
                let uv = [cell(self.uv[t[0] as usize * 2]), cell(self.uv[t[0] as usize * 2 + 1])];
                let first = self.places.len() as u16;
                for [x, y] in [[-1.0f32, 0.0f32], [1.0, 0.0], [1.0, 1.0], [-1.0, 1.0]] {
                    self.places.push((foot - out * 0.15 * size + side * x * size * 0.6 + up * y * size * 1.2).to_array());
                    let i = t[0] as usize * 4;
                    let (n, c) = ([self.normals[i], self.normals[i + 1], self.normals[i + 2], self.normals[i + 3]], [0, 1, 2, 3].map(|j| self.colours[i + j]));
                    self.normals.extend(n);
                    self.colours.extend([0, 1, 2].map(|j| (c[j] as f32 * (0.9 + 0.35 * y)).min(255.0) as u8).into_iter().chain([c[3]]));
                    self.uv.extend([uv[0] + (x * 0.49 + 0.5) * 0.5, uv[1] + (0.01 + 0.98 * y) * 0.5]);
                }
                self.index.extend([0, 1, 2, 0, 2, 3].map(|j| first + j));
            }
            for i in ball { let p = &mut self.places[*i as usize]; *p = middle.lerp(Vec3::from(*p), 0.88).to_array(); }
        }
        pak::build(self.places, &self.normals, &self.colours, self.uv, self.index.into_iter().map(u32::from).collect())
    }
}

/// Many copies of models as one mesh
#[derive(Default)]
pub struct Pile { places: Vec<[f32; 3]>, normals: Vec<u8>, colours: Vec<u8>, uv: Vec<f32>, index: Vec<u32> }
impl Pile {
    pub fn put(&mut self, m: &Model, at: [f32; 3], turn: f32, scale: Vec3, colour: [u8; 3], uv: impl Fn([f32; 2]) -> [f32; 2]) {
        let start = self.places.len() as u32;
        let (s, c) = turn.sin_cos();
        for p in &m.places { let (x, z) = (p[0] * scale.x, p[2] * scale.z); self.places.push([at[0] + x * c + z * s, at[1] + p[1] * scale.y, at[2] - x * s + z * c]); }
        for n in m.normals.as_chunks::<4>().0 {
            let (x, z) = (n[0] as i8 as f32, n[2] as i8 as f32);
            self.normals.extend([(x * c + z * s).clamp(-127.0, 127.0) as i8 as u8, n[1], (z * c - x * s).clamp(-127.0, 127.0) as i8 as u8, 0]);
        }
        for q in m.colours.as_chunks::<4>().0 { self.colours.extend([0, 1, 2].map(|k| (q[k] as u32 * colour[k] as u32 / 255) as u8)); self.colours.push(255); }
        for q in m.uv.as_chunks::<2>().0 { self.uv.extend(uv(*q)); }
        self.index.extend(m.index.iter().map(|i| start + *i as u32));
    }
    pub fn mesh(self) -> (Mesh, Aabb) { pak::build(self.places, &self.normals, &self.colours, self.uv, self.index) }
}

pub struct Tree { pub at: [f32; 2], pub turn: f32, pub scale: Vec3, pub kind: usize, pub tint: u32 }
impl Tree {
    fn of(t: &[f32; 11]) -> Tree { let [r, g, b] = tint(t); Tree { at: [t[0], t[1]], turn: t[2], scale: Vec3::new(t[3], t[4], t[3]), kind: t[5] as usize, tint: u32::from_le_bytes([r, g, b, 255]) } }
}
fn tint(t: &[f32; 11]) -> [u8; 3] { [t[6], t[7], t[8]].map(|v| (v / 1.3 * 255.0).clamp(1.0, 255.0) as u8) }
/// Models of lamps, tall lamps and wire poles, and their colour
pub const ROWS: [(&str, [u8; 3]); 3] = [("model/lamp", [116, 121, 123]), ("model/mast", [116, 121, 123]), ("model/post", [70, 65, 55])];
/// Lamps or poles that are one mesh: place in the tile, turn and height of the street of each. `first`: the number of the first one among the posts of the city
#[derive(Component)]
pub struct Row { pub kind: usize, pub first: u32, pub items: Vec<[f32; 4]> }

/// A mesh of signs, boards, benches and so on, whose pieces can be broken off
#[derive(Component)]
pub struct Furniture { /// these are the names of the streets
    pub names: bool }

/// Trees of one square: all as full models when close, otherwise all as pictures in one mesh
struct Grove { far: (Mesh, Aabb), trees: Vec<Tree> }

/// What is felt of a tile and what stands on it: the part that a car needs before it can stand there
struct Land { at: Vec3, block: Block, lawn: Vec<u8>, /// street lamps: place, turn, 1 for the tall ones with two arms, height of the street
    lamps: Vec<[f32; 5]>,
    /// lamps and poles of one square: which model, the number of the first one, places
    rows: Vec<(usize, u32, Vec<[f32; 4]>)>,
    /// trees of one square: the number of the first one, and what tiles.js tells of each
    trees: Vec<(u32, Vec<[f32; 11]>)> }
#[derive(Deserialize)]
struct Where { x: f32, z: f32 }
impl Land {
    /// `n`: the number of its block
    fn open(name: &str, n: usize) -> Land {
        let p = Parts::<Where>::open(&format!("land/{name}"));
        let at = Vec3::new(p.head.x, 0.0, p.head.z);
        let list = |i: usize| p.floats(i).as_chunks::<4>().0.to_vec();
        let mut posts = Vec::new();
        let mut rows = Vec::new();
        for kind in 0..3 { for items in squares(&list(2 + kind), 300.0) {
            rows.push((kind, shared::city::first(n) + posts.len() as u32, items.clone()));
            posts.extend(items.iter().map(|l| crate::posts::pole(kind, at.x + l[0], at.z + l[1], l[3])));
        } }
        let trees = squares(p.floats(5).as_chunks::<11>().0, GROVE).into_iter().map(|cell| {
            let first = shared::city::first(n) + posts.len() as u32;
            posts.extend(cell.iter().map(|t| crate::posts::tree(&Tree::of(t), at)));
            (first, cell)
        }).collect();
        let lamps = (0..2).flat_map(|k| list(2 + k).into_iter().map(move |l| [l[0] + at.x, l[1] + at.z, l[2], k as f32, l[3]])).collect();
        posts.extend(p.floats(7).as_chunks().0.iter().map(crate::posts::thing));
        Land { at, block: Block::new(&p.floats(0), &p.floats(1), &posts), lawn: p.bytes(6).to_vec(), lamps, rows, trees }
    }
}

struct Opened {
    land: Option<Land>,
    at: Vec3,
    parts: Vec<(String, f32, Mesh, Aabb)>,
    /// the names of its streets
    names: Option<Image>,
    street: Vec<((Mesh, Aabb), Row)>,
    wires: Option<(Mesh, Aabb)>, /// wires as lines, for whoever flies
    lines: Vec<[f32; 3]>,
    groves: Vec<(Grove, u32)>,
    dress: Vec<(String, Vec3, f32)>,
}

const GROVE: f32 = 125.0;

/// Always in the same order, because the numbers of the posts follow from it
fn squares<const N: usize>(list: &[[f32; N]], size: f32) -> Vec<Vec<[f32; N]>> {
    let mut by: BTreeMap<(i32, i32), Vec<[f32; N]>> = BTreeMap::new();
    for t in list { by.entry(((t[0] / size).floor() as i32, (t[1] / size).floor() as i32)).or_default().push(*t); }
    by.into_values().collect()
}

/// The models that the rows and far trees of a tile are made of
struct Molds { rows: [Model; 3], card: Model }

/// `holes`: where stairs lead down to the metro
fn open(name: &str, n: usize, holes: &Holes, molds: &Molds) -> Opened {
    let land = Land::open(name, n);
    let at = land.at;
    let p = Parts::<Tile>::open(&format!("tile/{name}"));
    let t = &p.head;
    let parts = t.meshes.iter().map(|m| { let mut s = p.town(m.at); if !["walls", "deck", "street", "tea"].contains(&m.mat.as_str()) { holes.cut(&mut s, [at.x, at.z]); } let (mut mesh, b) = s.mesh(); if m.mat == "street" || m.mat == "names" { mesh.asset_usage |= bevy::asset::RenderAssetUsages::MAIN_WORLD; } (m.mat.clone(), m.far, mesh, b) }).collect();
    let names = t.meshes.iter().any(|m| m.mat == "names").then(|| crate::look::picture(&pak::read(&format!("names/{name}.webp"))));
    let street = land.rows.iter().map(|(kind, first, items)| {
        let mut o = Pile::default();
        for l in items { o.put(&molds.rows[*kind], [l[0], l[3], l[1]], l[2], Vec3::ONE, ROWS[*kind].1, |uv| uv); }
        (o.mesh(), Row { kind: *kind, first: *first, items: items.clone() })
    }).collect();
    let w: Vec<[f32; 3]> = p.floats(t.wires).as_chunks().0.to_vec();
    let lines = w.iter().map(|q| [q[0] + at.x, q[1], q[2] + at.z]).collect();
    let wires = (!w.is_empty()).then(|| {
        let b = pak::bounds(&w);
        (Mesh::new(PrimitiveTopology::LineList, bevy::asset::RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, w), b)
    });
    let groves = land.trees.iter().map(|(first, cell)| {
        let mut far = Pile::default();
        for t in cell { let k = t[5]; far.put(&molds.card, [t[0], 0.0, t[1]], t[2], Vec3::new(t[3] * t[9], t[4] * t[10], t[3] * t[9]), tint(t), |uv| [(uv[0] + k) * 0.25, uv[1]]); }
        (Grove { far: far.mesh(), trees: cell.iter().map(Tree::of).collect() }, *first)
    }).collect();
    let dress = t.dress.iter().enumerate().map(|(i, d)| (format!("dress/{name}/{i}"), Vec3::new(at.x + d[0], 0.0, at.z + d[1]), d[2])).collect();
    Opened { land: Some(land), at, parts, names, street, wires, lines, groves, dress }
}

// ---------- on the stage

/// The ground, streets and walls near the player as the cars feel them, and the names of the streets
#[derive(Resource)]
pub struct Town { pub city: shared::city::City, pub names: Vec<String>, pub metro: shared::metro::Metro, /// street lamps by tile: place, turn, 1 for the tall ones with two arms, height of the street
    pub lamps: HashMap<usize, Vec<[f32; 5]>>, /// where grass grows, by tile: a bit for each of 600 x 600 squares
    lawns: HashMap<(i32, i32), Vec<u8>>, /// what stands in the way of whoever flies
    pub air: shared::craft::Aloft, tiles: Vec<Site>, /// the hall of the bank
    pub vault: shared::vault::Vault }
/// A tile of the city: its name and its corner; `n` of it is its block among `Town::city`
struct Site { name: String, at: Vec2 }
impl Site {
    /// How far it is from a point
    fn away(&self, p: Vec2) -> f32 { (p - p.clamp(self.at, self.at + SIZE)).length() }
}
/// Side of a tile, metres
const SIZE: f32 = 1500.0;
impl Town {
    pub fn new(city: shared::city::City) -> Town { Town { city, names: Vec::new(), metro: default(), lamps: default(), lawns: default(), air: default(), tiles: Vec::new(), vault: default() } }
    /// Streets, stairs, halls and trains, as somebody on foot feels them
    pub fn ground(&self) -> shared::metro::Ground<'_> { shared::metro::Ground { city: &self.city, metro: &self.metro, vault: &self.vault } }
    /// Walls and floors for bullets and what is thrown: of the hall of the bank, or of the streets
    pub fn wall(&self, x: f64, z: f64, r: f64, y: f64) -> Option<shared::physics::Hit> { use shared::physics::World as _; if self.vault.has(x, z, y) { self.vault.collide(x, z, r, y) } else { self.city.collide(x, z, r, y.min(2.45)) } }
    pub fn level(&self, x: f64, z: f64, y: f64) -> f64 { use shared::physics::World as _; if self.vault.has(x, z, y) { shared::vault::DEEP } else { self.city.height_at(x, z, y) } }
    /// A number for walls that belong to no tile
    pub fn spare(&self) -> usize { self.tiles.len() + 5 }
    /// Call it before anybody is put down far away: streets and walls round there are ready when it comes back
    pub fn need(&mut self, x: f64, z: f64) {
        for i in 0..self.tiles.len() {
            let s = &self.tiles[i];
            if s.away(Vec2::new(x as f32, z as f32)) < 250.0 && !self.city.has(i + 1) { let l = Land::open(&s.name, i + 1); self.settle(i, l); }
        }
    }
    fn settle(&mut self, i: usize, l: Land) {
        if self.city.has(i + 1) { return; }
        self.city.put(i + 1, l.block);
        self.air.add(&l.lamps, &[], l.trees.iter().flat_map(|t| &t.1).map(|t| [t[0] + l.at.x, t[1] + l.at.z, t[3] * t[9], t[4] * t[10]]));
        self.lamps.insert(i, l.lamps);
        self.lawns.insert(((l.at.x / SIZE).round() as i32, (l.at.z / SIZE).round() as i32), l.lawn);
    }
}

#[derive(Default)]
enum State { #[default] Away, Opening(Task<Opened>), Here { all: Vec<Entity>, waits: usize } }

#[derive(Resource)]
pub struct Loading { states: Vec<State>, queue: VecDeque<Waiting>, holes: Arc<Holes>, molds: Arc<Molds>, /// the water of the whole city, while it is worked out
    bed: Option<Task<Water>>, /// the place where the game begins, until the player is there
    begin: Option<Vec2>, share: f32, begun: bool, /// where the camera was, how fast it goes, and for how long streets close by have been missing
    seen: Vec2, drift: Vec2, rush: bool, late: f32 }
impl Loading {
    /// 0 to 1
    pub fn share(&self) -> f32 { self.share }
    /// All that is seen at the beginning is there. It stays so while the city comes and goes around the player
    pub fn done(&self) -> bool { self.begun }
    /// Everything that stands within `r` metres of a point can be seen
    pub fn ready(&self, town: &Town, p: Vec2, r: f32) -> bool { town.tiles.iter().zip(&self.states).all(|(t, s)| t.away(p) > r || matches!(s, State::Here { waits: 0, .. })) }
}

/// Meshes that wait for their turn to be sent to the graphics card
struct Waiting { tile: usize, mesh: Mesh, aabb: Aabb, at: Vec3, what: What }
enum What { Part(String, f32), Names(Handle<Solid>), Street(Row), Wires, Far(Vec<Tree>, u32), }

/// How far a thing can be seen at the "high" level; 0: up to the edge of view
#[derive(Component)]
struct Far(f32);

#[derive(Component)]
pub struct GroveHere { centre: Vec3, pub trees: Vec<Tree>, /// two for each tree: from near and from further off
    pub near: Vec<Entity>, pub first: u32 }

#[derive(Resource, Default)]
struct Dress { tiles: HashMap<usize, Vec<DressCell>>, tasks: Vec<([usize; 2], Task<[Option<(Mesh, Aabb)>; 2]>)> }
#[derive(Deserialize)]
struct Front { walls: bool, sign: bool }
struct DressCell { name: String, centre: Vec3, r: f32, tile: Vec3, here: Option<Entity>, asked: bool }

#[derive(Resource)]
pub struct TreeModels(pub [[Handle<Mesh>; 4]; 2], [[Aabb; 4]; 2]);

/// Where the player looks from; set by the camera
#[derive(Resource, Default)]
pub struct Eye(pub Vec3);

pub struct CityPlugin;
impl Plugin for CityPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Eye>().init_resource::<Dress>()
            .add_systems(Startup, start.after(crate::look::setup))
            .add_systems(Update, (stream, receive, place, ranges.run_if(resource_changed::<Quality>), groves, dress, mow).chain());
    }
}

pub fn start(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut store: ResMut<Assets<Solid>>, look: Res<Look>, quality: Res<Quality>, begin: Option<Res<crate::ui::At>>) {
    let meta: Meta = serde_json::from_slice(&pak::read("meta")).expect("meta");
    assert!(meta.ts == SIZE);
    let tiles: Vec<Site> = meta.tiles.into_iter().map(|name| {
        let (a, b) = name.split_once('_').expect("name of a tile");
        let at = Vec2::from([a, b].map(|v| v.parse::<f32>().expect("name of a tile") * SIZE));
        Site { name, at }
    }).collect();
    let [low, high] = edge(&tiles);
    let metro = crate::metro::open(low, high);
    let holes = Arc::new(Holes::of(&metro));
    let mut city = shared::city::City::new(low, high);
    city.floors = shared::city::Floor::all();
    for s in metro.stations.iter().filter(|s| s.open) { city.add(&s.walls(), &[]); }
    // open ground under everything
    commands.spawn((Mesh3d(meshes.add(holes.ground(36000.0, 72))), MeshMaterial3d(look.bare.clone()), NotShadowCaster, Transform::default()));
    let molds = Arc::new(Molds { rows: ROWS.map(|r| Model::open(r.0)), card: Model::open("model/tree_far") });
    commands.insert_resource(Loading { states: tiles.iter().map(|_| State::Away).collect(), queue: default(), holes, molds, bed: Some(AsyncComputeTaskPool::get().spawn(async { water() })), begin: Some(begin.and_then(|b| b.0).map_or(Vec2::ZERO, |[x, z]| Vec2::new(x as f32, z as f32))), share: 0.0, begun: false, seen: Vec2::ZERO, drift: Vec2::ZERO, rush: false, late: 0.0 });
    for i in 0..meta.landmarks { // the famous buildings
        let (mesh, aabb) = Parts::<()>::open_plain(&format!("landmark/{i}")).model();
        city.domes.extend(dome(&mesh, &aabb));
        commands.spawn((Mesh3d(meshes.add(mesh)), aabb, MeshMaterial3d(look.landmark.clone()), Transform::default(), range(0.0, &aabb, *quality), Far(0.0)));
    }
    for a in &meta.alone {
        for (i, p) in a.parts.iter().enumerate() {
            let (mesh, aabb) = Parts::<()>::open_plain(&format!("alone/{}/{i}", a.id)).model();
            let mut picture = |k: usize| p.pictures[k].then(|| images.add(crate::look::picture(&pak::read(&format!("alone/{}/{i}_{}.webp", a.id, ["c", "e"][k])))));
            let base = StandardMaterial { base_color: Color::linear_rgb(p.colour[0], p.colour[1], p.colour[2]), base_color_texture: picture(0), emissive: LinearRgba::rgb(p.glow[0], p.glow[1], p.glow[2]), emissive_texture: picture(1), perceptual_roughness: p.rough, metallic: p.metal, cull_mode: None, double_sided: true, ..default() };
            commands.spawn((Mesh3d(meshes.add(mesh)), aabb, MeshMaterial3d(store.add(solid(base))), Transform::default(), range(0.0, &aabb, *quality), Far(0.0)));
        }
        for [x, z, r] in &a.solid { // the legs as walls round about
            let c = |i: usize| { let (s, c) = (i as f32 * std::f32::consts::TAU / 12.0).sin_cos(); [x + c * r, z + s * r] };
            city.add(&(0..12).flat_map(|i| { let ([a, b], [c, d]) = (c(i), c(i + 1)); [a, b, c, d, 30.0] }).collect::<Vec<_>>(), &[]);
        }
    }
    commands.insert_resource(Town { tiles, metro, names: meta.names.into_iter().map(|n| n.replace(['ʻ', 'ʼ'], "‘")).collect(), ..Town::new(city) }); // the font has no letter turned comma
    let trees = [0, 1].map(|l| [0, 1, 2, 3].map(|k| { let name = format!("model/tree_{l}_{k}"); if l == 0 { Model::open(&name).leafy(if k == 2 { 5 } else { 4 }) } else { Parts::<()>::open_plain(&name).model() } }));
    let boxes = [0, 1].map(|l| [0, 1, 2, 3].map(|k| trees[l][k].1));
    commands.insert_resource(TreeModels(trees.map(|l| l.map(|(m, _)| meshes.add(m))), boxes));
}
/// All water of the city. It is kept whole: canals go on from tile to tile
fn water() -> Water { Water::new(pak::names("wet/").into_iter().flat_map(|n| Parts::<()>::open(n).floats(0).as_chunks::<3>().0.to_vec())) }
/// Beyond this nobody can go
fn edge(tiles: &[Site]) -> [[f64; 2]; 2] {
    let (low, high) = tiles.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), t| (a.min(t.at), b.max(t.at + SIZE)));
    [(low + 40.0).as_dvec2().to_array(), (high - 40.0).as_dvec2().to_array()]
}

/// So much earlier than it can be seen a tile is opened, and so much later it goes: one can turn back without opening it again
const AHEAD: f32 = 350.0;

/// Which tiles come and which go
fn stream(mut commands: Commands, time: Res<Time<Real>>, eye: Res<Eye>, quality: Res<Quality>, me: Option<Res<crate::people::hero::Me>>, people: Query<&crate::people::Person>, groves: Query<&GroveHere>, mut loading: ResMut<Loading>, mut town: ResMut<Town>, mut dress: ResMut<Dress>) {
    let (view, l) = (quality.0.values().view * crate::memory::sight(), &mut *loading);
    if me.is_some() { l.begin = None; }
    // the camera can be somewhere else than the player, and what is under the player's feet stays in any case
    let here = eye.0.xz();
    // where the player will be in four seconds is opened too, so that nobody drives faster than the streets come
    let fast = (here - l.seen) / time.delta_secs().max(0.001);
    l.seen = here;
    l.drift = if fast.length() < 250.0 { l.drift.lerp(fast, (time.delta_secs() * 3.0).min(1.0)) } else { Vec2::ZERO };
    let at = [Some(here), Some(here + l.drift * 4.0), me.and_then(|m| people.get(m.hero).ok()).map(|p| p.body.place.as_vec3().xz()), l.begin];
    let away = |s: &Site| at.iter().flatten().map(|p| s.away(*p)).fold(f32::MAX, f32::min);
    let (mut want, mut all, mut ready, mut busy) = (Vec::new(), 0, 0, 0);
    for (i, s) in town.tiles.iter().enumerate() {
        let d = away(s);
        if d < view { all += 1; }
        match &mut l.states[i] {
            State::Away => if d < view + AHEAD { want.push((d, i)); },
            State::Here { waits, .. } if d < view && *waits == 0 => ready += 1,
            State::Opening(_) => busy += 1,
            _ => {}
        }
    }
    if !l.begun { l.share = ready as f32 / all.max(1) as f32; l.begun = all > 0 && ready == all && l.queue.is_empty() && l.bed.is_none(); if l.begun { crate::bc::calm(); } }
    // the ground close by is missing after a leap across the city: then it comes at once, however long the picture takes
    let bare = town.tiles.iter().zip(&l.states).filter(|(t, s)| t.away(here) < view * 0.5 && !matches!(s, State::Here { waits: 0, .. })).count();
    l.rush = l.begun && bare > 0;
    if l.rush { l.late += time.delta_secs(); } else if l.late > 0.0 { info!("streets within {:.0} m were missing for {:.1} s at {:.0} km/h", view * 0.5, l.late, l.drift.length() * 3.6); l.late = 0.0; }
    // two at a time while the game goes on, more if they should be there already
    want.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (d, i) in want {
        if l.begun && busy >= if d < view * 0.5 { 6 } else { 2 } { break; }
        busy += 1;
        let (name, holes, molds) = (town.tiles[i].name.clone(), l.holes.clone(), l.molds.clone());
        l.states[i] = State::Opening(AsyncComputeTaskPool::get().spawn(async move { open(&name, i + 1, &holes, &molds) }));
    }
    for i in 0..town.tiles.len() {
        let gone = away(&town.tiles[i]) > view + crate::memory::behind();
        if !gone { continue; }
        if let State::Here { all, .. } = std::mem::take(&mut l.states[i]) {
            for e in all {
                if let Ok(g) = groves.get(e) { for t in &g.near { commands.entity(*t).try_despawn(); } }
                commands.entity(e).try_despawn();
            }
            l.queue.retain(|w| w.tile != i);
            for c in dress.tiles.remove(&i).into_iter().flatten() { if let Some(e) = c.here { commands.entity(e).try_despawn(); } }
        }
        if town.city.has(i + 1) {
            let b = town.city.take(i + 1);
            town.lamps.remove(&i);
            let at = town.tiles[i].at;
            town.air.clear(at.x as f64, at.y as f64, SIZE as f64);
            let at = at / SIZE;
            let lawn = town.lawns.remove(&(at.x.round() as i32, at.y.round() as i32));
            AsyncComputeTaskPool::get().spawn(async move { drop((b, lawn)); }).detach(); // so many small lists take a while
        }
    }
}

fn receive(mut loading: ResMut<Loading>, mut town: ResMut<Town>, mut dress: ResMut<Dress>, look: Res<Look>, mut images: ResMut<Assets<Image>>, mut store: ResMut<Assets<Solid>>) {
    let Loading { states, queue, begun, bed, rush, .. } = &mut *loading;
    if let Some(t) = bed && let Some(w) = block_on(poll_once(t)) { info!("water: {} m2", w.area()); town.city.water = w; *bed = None; }
    for (tile, state) in states.iter_mut().enumerate() {
        let State::Opening(t) = state else { continue };
        let Some(mut o) = block_on(poll_once(t)) else { continue };
        town.settle(tile, o.land.take().expect("land"));
        town.air.add(&[], &o.lines, std::iter::empty());
        let (at, before) = (o.at, queue.len());
        let names = o.names.map(|i| { let mut m = store.get(&look.plate).expect("plate").clone(); m.base.base_color_texture = Some(images.add(i)); store.add(m) });
        for (mat, far, mesh, aabb) in o.parts {
            let what = match &names { Some(n) if mat == "names" => What::Names(n.clone()), _ => What::Part(mat, far) };
            queue.push_back(Waiting { tile, mesh, aabb, at, what });
        }
        for ((mesh, aabb), row) in o.street { queue.push_back(Waiting { tile, mesh, aabb, at, what: What::Street(row) }); }
        if let Some((mesh, aabb)) = o.wires { queue.push_back(Waiting { tile, mesh, aabb, at, what: What::Wires }); }
        for (g, first) in o.groves { queue.push_back(Waiting { tile, mesh: g.far.0, aabb: g.far.1, at, what: What::Far(g.trees, first) }); }
        dress.tiles.insert(tile, o.dress.into_iter().map(|(name, centre, r)| DressCell { name, centre, r, tile: at, here: None, asked: false }).collect());
        *state = State::Here { all: Vec::new(), waits: queue.len() - before };
        if *begun && !*rush { break; } // one in a picture is enough
    }
}

fn range(far: f32, aabb: &Aabb, quality: Quality) -> VisibilityRange {
    let v = quality.0.values();
    let r = Vec3::from(aabb.half_extents).xz().length();
    let end = if far > 0.0 { (far * v.fine).min(v.view) } else { v.view } + r;
    VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(0.0, (end / 50.0).ceil() * 50.0) }
}

fn place(mut commands: Commands, mut loading: ResMut<Loading>, look: Res<Look>, sea: Res<crate::water::Sheet>, quality: Res<Quality>, mut meshes: ResMut<Assets<Mesh>>) {
    let Loading { states, queue, begun, rush, .. } = &mut *loading;
    let (mut count, mut points) = (0, 0);
    // while the game goes on only as much as nobody notices; behind the loading screen much more
    let (most, many) = if *rush { (120, 400_000) } else if *begun { (24, 50_000) } else { (400, usize::MAX) };
    while count < most && points < many && let Some(w) = queue.pop_front() {
        count += 1;
        points += w.mesh.count_vertices();
        let far = match &w.what { What::Names(_) => 130.0, What::Part(_, f) => *f, What::Street(_) => 520.0, What::Wires => 260.0, What::Far(..) => 0.0 };
        let mut e = commands.spawn((Mesh3d(meshes.add(w.mesh)), w.aabb, Transform::from_translation(w.at), range(far, &w.aabb, *quality), Far(far)));
        if let State::Here { all, waits } = &mut states[w.tile] { all.push(e.id()); *waits -= 1; }
        match w.what {
            What::Names(m) => { e.insert((MeshMaterial3d(m), NotShadowCaster, Furniture { names: true })); }
            What::Part(mat, _) => match mat.as_str() {
                "walls" => { e.insert(MeshMaterial3d::<CityMaterial>(look.walls.clone())); }
                "water" => { e.insert((MeshMaterial3d(sea.0.clone()), NotShadowCaster)); }
                "plate" => { e.insert((MeshMaterial3d(look.plate.clone()), NotShadowCaster)); }
                "tea" => { e.insert(MeshMaterial3d(look.tea.clone())); }
                "street" => { e.insert((MeshMaterial3d(look.street.clone()), Furniture { names: false })); }
                "deck" => { e.insert(MeshMaterial3d(look.deck.clone())); }
                _ => { e.insert((MeshMaterial3d(look.ground.clone()), NotShadowCaster)); }
            },
            What::Street(row) => { e.insert((MeshMaterial3d(look.metal.clone()), row)); }
            What::Wires => { e.insert((MeshMaterial3d(look.wire.clone()), NotShadowCaster)); }
            What::Far(trees, first) => { e.insert((MeshMaterial3d(look.leaf_far.clone()), NotShadowCaster, MeshTag::new(u32::MAX), GroveHere { centre: w.at + Vec3::from(w.aabb.center), trees, near: Vec::new(), first })); }
        }
    }
}

fn ranges(quality: Res<Quality>, mut all: Query<(&Far, &Aabb, &mut VisibilityRange)>) {
    for (far, aabb, mut r) in &mut all { *r = range(far.0, aabb, *quality); }
}

/// Full models of trees around the player, pictures of trees further off
fn groves(mut commands: Commands, town: Res<Town>, eye: Res<Eye>, quality: Res<Quality>, models: Res<TreeModels>, look: Res<Look>, mut all: Query<(&mut GroveHere, &Transform, &mut Visibility)>) {
    if !eye.is_changed() && !quality.is_changed() { return; }
    let v = quality.0.values();
    let fine = v.trees * 0.35;
    for (mut g, at, mut seen) in &mut all {
        let d = g.centre.xz().distance(eye.0.xz()) - GROVE * 0.7;
        if g.near.is_empty() && d < v.trees {
            let near = g.trees.iter().zip(g.first..).flat_map(|(t, id)| [0, 1].map(|lod| {
                let up = if town.city.stands(id) { Visibility::Inherited } else { Visibility::Hidden };
                commands.spawn((up, Mesh3d(models.0[lod][t.kind].clone()), models.1[lod][t.kind], MeshMaterial3d(look.leaf.clone()), MeshTag::new(t.tint),
                    if lod == 0 { VisibilityRange::abrupt(0.0, fine) } else { VisibilityRange::abrupt(fine, 5000.0) },
                    Transform { translation: at.translation + Vec3::new(t.at[0], 0.0, t.at[1]), rotation: Quat::from_rotation_y(t.turn), scale: t.scale })).id()
            })).collect();
            g.near = near;
            *seen = Visibility::Hidden;
        } else if !g.near.is_empty() && d > v.trees + 25.0 {
            for e in g.near.drain(..) { commands.entity(e).despawn(); }
            *seen = Visibility::Inherited;
        }
    }
}

/// Balconies, pipes, air conditioners and shop signs: opened only near the player
fn dress(mut commands: Commands, eye: Res<Eye>, quality: Res<Quality>, look: Res<Look>, mut dress: ResMut<Dress>, mut meshes: ResMut<Assets<Mesh>>) {
    let far = quality.0.values().dress;
    let Dress { tiles, tasks } = &mut *dress;
    for (n, i, c) in tiles.iter_mut().flat_map(|(n, l)| l.iter_mut().enumerate().map(move |(i, c)| (*n, i, c))) {
        let d = c.centre.xz().distance(eye.0.xz()) - c.r;
        if !c.asked && d < far && tasks.len() < 6 {
            c.asked = true;
            let name = c.name.clone();
            tasks.push(([n, i], AsyncComputeTaskPool::get().spawn(async move {
                let p = Parts::<Front>::open(&name);
                [p.head.walls.then(|| p.town(0).mesh()), p.head.sign.then(|| p.town(if p.head.walls { 5 } else { 0 }).mesh())]
            })));
        } else if d > far + 60.0 && let Some(e) = c.here.take() { commands.entity(e).despawn(); c.asked = false; }
    }
    tasks.retain_mut(|(i, t)| {
        let Some([walls, sign]) = block_on(poll_once(t)) else { return true };
        let Some(c) = tiles.get_mut(&i[0]).map(|l| &mut l[i[1]]).filter(|c| c.asked && c.here.is_none()) else { return false }; // its tile is gone
        let here = commands.spawn((Transform::from_translation(c.tile), Visibility::default())).id();
        if let Some((mesh, aabb)) = walls { commands.spawn((ChildOf(here), Mesh3d(meshes.add(mesh)), aabb, MeshMaterial3d(look.walls.clone()), NotShadowCaster)); }
        if let Some((mesh, aabb)) = sign { commands.spawn((ChildOf(here), Mesh3d(meshes.add(mesh)), aabb, MeshMaterial3d(look.sign.clone()), NotShadowCaster)); }
        c.here = Some(here);
        false
    });
}

// ---------- grass, after detail.js

impl Town {
    fn green(&self, x: f32, z: f32) -> bool {
        let (i, j) = ((x / SIZE).floor(), (z / SIZE).floor());
        let Some(t) = self.lawns.get(&(i as i32, j as i32)) else { return false };
        let at = |v: f32, k: f32| (((v - k * SIZE) * 600.0 / SIZE) as usize).min(599);
        let n = at(z, j) * 600 + at(x, i);
        t[n >> 3] >> (n & 7) & 1 == 1
    }
}

const TUFT: f32 = 0.76;
/// Tufts along the side of a square that comes and goes as one
const PATCH: i32 = 10;

/// 0 to 1, the same for the same place
fn chance(a: i32, b: i32, c: i32) -> f32 {
    let h = a.wrapping_mul(374761393).wrapping_add(b.wrapping_mul(668265263)).wrapping_add(c.wrapping_mul(2147483647));
    let h = (h ^ (h as u32 >> 13) as i32).wrapping_mul(1274126177);
    (h as u32 ^ (h as u32 >> 16)) as f32 / 4294967296.0
}

/// What the game lays on the lawn itself: the pads of the helicopters, the ramps, the asphalt before the garages and the grounds of the ball games
fn paved(x: f64, z: f64) -> bool {
    let near = |a: f64, b: f64, r: f64| (a - x).hypot(b - z) < r;
    crate::craft::places::PADS.iter().any(|p| near(p.x, p.z, 7.5)) || crate::tuning::places::ALL.iter().any(|p| near(p.x + p.heading.sin() * 2.4, p.z + p.heading.cos() * 2.4, 5.8))
        || crate::feats::spots::RAMPS.iter().any(|r| { let a = r.along(); let (dx, dz) = (x - r.x, z - r.z); (-0.3..6.0).contains(&(dx * a[0] + dz * a[1])) && (dx * a[1] - dz * a[0]).abs() < 2.6 })
        || crate::balls::spots::ALL.iter().any(|s| s.on(x, z, 0.1))
}

fn patch(town: &Town, holes: &Holes, i0: i32, j0: i32) -> Option<(Mesh, Aabb)> {
    let (mut places, mut uv, mut index) = (Vec::new(), Vec::new(), Vec::new());
    for (i, j) in (0..PATCH * PATCH).map(|k| (i0 * PATCH + k % PATCH, j0 * PATCH + k / PATCH)) {
        let (x, z) = ((i as f32 + chance(i, j, 1)) * TUFT, (j as f32 + chance(i, j, 2)) * TUFT);
        if !town.green(x, z) || holes.near(x, z, 0.5) || paved(x as f64, z as f64) { continue; }
        let (high, turn) = ((0.55 + chance(i, j, 3) * 0.75) * 0.3, chance(i, j, 4) * 6.3);
        for k in 0..3 {
            let (s, c) = (k as f32 * 1.047 + turn).sin_cos();
            let (dx, dz, o) = (c * 0.42, s * 0.42, places.len() as u32);
            places.extend([[x - dx, 0.0, z - dz], [x + dx, 0.0, z + dz], [x + dx, high, z + dz], [x - dx, high, z - dz]]);
            uv.extend([0.0f32, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0]);
            index.extend([o, o + 1, o + 2, o, o + 2, o + 3]);
        }
    }
    let n = places.len();
    (n > 0).then(|| pak::build(places, &[0, 127, 0, 0].repeat(n), &[255, 255, 255, 255].repeat(n), uv, index))
}

/// Keeps tufts of grass around the player; the shader lets them grow out of the ground at the edge
fn mow(mut commands: Commands, eye: Res<Eye>, quality: Res<Quality>, loading: Res<Loading>, town: Res<Town>, look: Res<Look>, mut meshes: ResMut<Assets<Mesh>>, mut here: Local<HashMap<(i32, i32), Option<Entity>>>) {
    if !loading.done() { return; }
    let (far, side) = (quality.0.values().grass, TUFT * PATCH as f32);
    let away = |(i, j): (i32, i32)| ((i as f32 + 0.5) * side - eye.0.x).hypot((j as f32 + 0.5) * side - eye.0.z) - side * 0.75;
    here.retain(|k, e| { let keep = away(*k) < far + side; if !keep && let Some(e) = e { commands.entity(*e).despawn(); } keep });
    if far == 0.0 { return; }
    let (i, j, r) = ((eye.0.x / side).floor() as i32, (eye.0.z / side).floor() as i32, (far / side).ceil() as i32 + 1);
    let mut left = 12; // a few at a time
    for k in (-r..=r).flat_map(|a| (-r..=r).map(move |b| (i + a, j + b))) {
        if left == 0 || away(k) > far || here.contains_key(&k) { continue; }
        left -= 1;
        here.insert(k, patch(&town, &loading.holes, k.0, k.1).map(|(mesh, aabb)| commands.spawn((Mesh3d(meshes.add(mesh)), aabb, MeshMaterial3d(look.grass.clone()), Transform::default(), NotShadowCaster)).id()));
    }
}

/// For tests: the walls and streets of the whole city, the places of its trees, lamps and poles, and the names of the streets
#[cfg(test)]
pub fn ground() -> (shared::city::City, Vec<[f64; 2]>, Vec<String>) {
    let meta: Meta = serde_json::from_slice(&pak::read("meta")).expect("meta");
    let tiles: Vec<Site> = meta.tiles.iter().map(|n| { let (a, b) = n.split_once('_').unwrap(); Site { name: n.clone(), at: Vec2::new(a.parse().unwrap(), b.parse().unwrap()) * SIZE } }).collect();
    let [low, high] = edge(&tiles);
    let (mut city, mut things) = (shared::city::City::new(low, high), Vec::new());
    for (i, t) in tiles.iter().enumerate() {
        let l = Land::open(&t.name, i + 1);
        things.extend(l.rows.iter().flat_map(|r| &r.2).map(|p| [p[0], p[1]]).chain(l.trees.iter().flat_map(|t| &t.1).map(|t| [t[0], t[1]])).map(|p| [(p[0] + l.at.x) as f64, (p[1] + l.at.z) as f64]));
        city.put(i + 1, l.block);
    }
    city.water = water();
    for i in 0..meta.landmarks { let (m, b) = Parts::<()>::open_plain(&format!("landmark/{i}")).model(); city.domes.extend(dome(&m, &b)); }
    city.floors = shared::city::Floor::all();
    (city, things, meta.names)
}
/// Heights of a famous building over its ground
fn dome(mesh: &Mesh, b: &Aabb) -> Option<shared::city::Dome> {
    let (Some(bevy::mesh::VertexAttributeValues::Float32x3(p)), Some(i)) = (mesh.attribute(Mesh::ATTRIBUTE_POSITION), mesh.indices()) else { return None };
    let i: Vec<usize> = i.iter().collect();
    let (c, h) = (b.center, b.half_extents);
    Some(shared::city::Dome::new([c.x - h.x, c.z - h.z], [c.x + h.x, c.z + h.z], i.chunks_exact(3).map(|t| [p[t[0]], p[t[1]], p[t[2]]])))
}

/// For tests: middle and half size of a famous building
#[cfg(test)]
pub fn landmark(i: usize) -> (Vec3, Vec3) { let b = Parts::<()>::open_plain(&format!("landmark/{i}")).model().1; (b.center.into(), b.half_extents.into()) }

#[cfg(test)]
mod tests {
    use super::*;
    use shared::lanes::{Network, Way};
    use shared::physics::{Car, car};

    /// Every tile opens, is felt where it lies, and nothing in it is out of proportion: cargo test every_tile -- --nocapture tells how long each takes
    #[test]
    fn every_tile_opens() {
        let meta: Meta = serde_json::from_slice(&pak::read("meta")).expect("meta");
        let holes = Holes::of(&crate::metro::open([-10460.0; 2], [10460.0; 2]));
        let molds = Molds { rows: ROWS.map(|r| Model::open(r.0)), card: Model::open("model/tree_far") };
        let (mut most, mut all) = ((0.0, String::new()), 0.0);
        for (n, name) in meta.tiles.iter().enumerate() {
            let start = std::time::Instant::now();
            let o = open(name, n + 1, &holes, &molds);
            let t = start.elapsed().as_secs_f32();
            if t > 0.5 { println!("{name} takes {t:.2} s"); }
            let points: usize = o.parts.iter().map(|p| p.2.count_vertices()).sum();
            all += t;
            if t > most.0 { most = (t, format!("{name}, {points} points")); }
            assert!(points < 1_000_000, "{name}: {points} points");
            for (mat, _, m, b) in &o.parts { assert!(b.half_extents.max_element() < 1500.0 && m.count_vertices() > 2, "{name} {mat}: {b:?}"); }
        }
        println!("{} tiles in {all:.1} s, the slowest {most:?}", meta.tiles.len());
    }

    /// All streets of the drivers are free and at the right height: where tiles meet as well as elsewhere
    #[test]
    fn streets_go_on_from_tile_to_tile() {
        let (c, _, _) = ground();
        let mut net = shared::lanes::Network::default();
        for n in pak::names("nav/") {
            let at = n["nav/".len()..n.len() - 5].split('_').map(|v| v.parse().unwrap()).collect::<Vec<i32>>();
            net.add([at[0], at[1]], &pak::read(n), c.low, c.high).unwrap();
        }
        // points, walls in the way, wrong heights: near the edge of a tile, and elsewhere
        let mut sums = [[0usize; 3]; 2];
        for e in 0..net.edges.len() {
            let l = net.lane(e, 1, 0);
            let mut s = 4.0;
            while s < l.line.length - 4.0 {
                let o = l.line.at(s);
                let edge = [o.x, o.z].iter().any(|v| (v.rem_euclid(SIZE as f64) - 750.0).abs() > 742.0);
                let n = &mut sums[!edge as usize];
                n[0] += 1;
                n[1] += shared::physics::World::collide(&c, o.x, o.z, 0.9, o.h + 0.1).is_some() as usize;
                n[2] += ((shared::physics::World::height_at(&c, o.x, o.z, o.h) - o.h).abs() > 0.6) as usize;
                s += 5.0;
            }
        }
        let part = |n: [usize; 3], k: usize| n[k] as f64 / n[0] as f64;
        println!("edges {:?}, elsewhere {:?}", sums[0], sums[1]);
        assert!(sums[0][0] > 1000 && (1..3).all(|k| part(sums[0], k) < part(sums[1], k) * 1.5 + 0.005 && part(sums[1], k) < 0.05), "{sums:?}");
    }

    /// A Cobalt drives along every lane that climbs a bridge and on for 150 m: it stays at the height of the lane, never sticks and hits nothing
    #[test]
    #[ignore = "needs assets/city.pak and half a minute; cargo test --release bridges_can_be_driven -- --ignored --nocapture"]
    fn bridges_can_be_driven() {
        let (city, _, _) = ground();
        let mut net = Network::default();
        for (i, j) in [(-1, -1), (-1, 0), (0, -1), (0, 0)] { net.add([i, j], &crate::pak::read(&format!("nav/{i}_{j}.json")), city.low, city.high).unwrap(); }
        let spec = &car("cobalt").spec;
        let (mut drives, mut bad) = (0, Vec::new());
        for e in 0..net.edges.len() {
            for dir in [1, -1] {
                if dir < 0 && net.edges[e].one_way { continue; }
                let mut lane = net.lane(e, dir, 0);
                if lane.line.points.iter().all(|p| p[2] < 0.3) { continue; }
                let mut ways = vec![Way::Lane(lane.clone())];
                let mut more = 150.0;
                while more > 0.0 {
                    let Some((n, d, _)) = net.options(&lane).into_iter().filter(|o| o.2.abs() < 1.2).min_by(|a, b| a.2.abs().total_cmp(&b.2.abs())) else { break };
                    let next = net.lane(n, d, 0);
                    ways.push(Way::Turn(net.turn(&lane, &next, None)));
                    ways.push(Way::Lane(next.clone()));
                    more -= next.line.length;
                    lane = next;
                }
                let s = ways[0].line().at(1.5); // the first centimetres of a lane may point backwards where the cut falls beside a bend
                let limit = 30.0 + ways.iter().map(|w| w.line().length).sum::<f64>() / 4.0;
                let mut c = Car::new(&city, spec, s.x, s.z, s.dx.atan2(s.dz));
                c.reset(&city, s.x, s.z, s.dx.atan2(s.dz), s.h + 0.3);
                c.launch(8.0);
                let (mut k, mut slow, mut last, mut t) = (0, 0.0, 8.0, 0.0);
                let fault = loop {
                    let line = ways[k].line();
                    let (at, _, off) = line.project(c.p[0], c.p[2]);
                    if at > line.length - 0.3 { k += 1; if k == ways.len() { break None; } continue; }
                    let (mut to, mut n) = (at + 3.0 + c.speed().max(0.0) * 0.3, k);
                    while to > ways[n].line().length && n + 1 < ways.len() { to -= ways[n].line().length; n += 1; }
                    let aim = ways[n].line().at(to);
                    let mut top = 60.0f64 / 3.6;
                    let (mut from, mut reach) = (at, 35.0);
                    for w in &ways[k..] { // the bends ahead
                        let l = w.line();
                        for (s, cap) in l.s.iter().zip(&l.cap) { if *s > from && *s < from + reach { top = top.min((cap * cap + 6.0 * (s - from).max(0.0) + 6.0 * (35.0 - reach)).sqrt()); } }
                        reach -= l.length - from;
                        from = 0.0;
                        if reach <= 0.0 { break; }
                    }
                    let a = shared::lanes::wrap((aim.x - c.p[0]).atan2(aim.z - c.p[2]) - c.heading());
                    let v = c.speed();
                    c.step(&city, 1.0 / 60.0, &shared::physics::Controls { throttle: if v < top { 0.7 } else { 0.0 }, brake: if v > top + 1.0 { 0.6 } else { 0.0 }, steer: (a * 2.2).clamp(-1.0, 1.0), handbrake: 0.0 });
                    t += 1.0 / 60.0;
                    let h = line.at(at).h;
                    if (c.origin()[1] - h).abs() > 1.2 { break Some(format!("height {:.1} instead of {h:.1}", c.origin()[1])); }
                    if off > 6.0 { break Some("left the lane".into()); }
                    if (last - c.speed()).abs() > 1.6 { break Some(format!("hit something, {:.0} km/h", last * 3.6)); }
                    last = c.speed();
                    slow = if v < 1.0 { slow + 1.0 / 60.0 } else { 0.0 };
                    if slow > 2.0 || t > limit { break Some("stuck".into()); }
                };
                drives += 1;
                if let Some(f) = fault { bad.push(format!("{} {dir} at {:.0}, {:.0}: {f}", net.edges[e].id, c.p[0], c.p[2])); }
            }
        }
        println!("{drives} drives, {} with a fault\n{}", bad.len(), bad.join("\n"));
        assert!(drives > 20 && bad.len() * 20 < drives);
    }
}
