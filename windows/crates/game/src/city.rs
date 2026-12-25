//! Puts the tiles of the city on the stage: opened on other threads, handed to the graphics card a few at a time.

use crate::look::{CityMaterial, Look, Quality};
use crate::metro::holes::Holes;
use crate::pak::{self, Parts};
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::mesh::{MeshTag, PrimitiveTopology};
use bevy::math::Vec3A;
use bevy::prelude::*;
use shared::water::{Water, Wet};
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use serde::Deserialize;
use std::collections::{HashMap, VecDeque};

#[derive(Deserialize)]
struct Meta { ts: f64, tiles: Vec<String>, names: Vec<String>, landmarks: usize }

#[derive(Deserialize)]
struct Tile { x: f32, z: f32, meshes: Vec<Part>, dress: Vec<[f32; 3]>, lamps: usize, posts: usize, masts: usize, wires: usize, trees: usize, walls: usize, roads: usize, lawn: usize }
#[derive(Deserialize)]
struct Part { mat: String, far: f32, at: usize }

/// The model of a tree, a lamp or a pole as plain numbers
pub struct Model { places: Vec<[f32; 3]>, normals: Vec<u8>, colours: Vec<u8>, uv: Vec<f32>, index: Vec<u16> }
impl Model {
    pub fn open(name: &str) -> Self {
        let p = Parts::<()>::open_plain(name);
        Model { places: p.floats(0).as_chunks().0.to_vec(), normals: p.bytes(1).to_vec(), colours: p.bytes(2).to_vec(), uv: p.floats(3), index: bytemuck::pod_collect_to_vec(p.bytes(4)) }
    }
}

/// Many copies of models as one mesh
#[derive(Default)]
pub struct Pile { places: Vec<[f32; 3]>, normals: Vec<u8>, colours: Vec<u8>, uv: Vec<f32>, index: Vec<u32> }
impl Pile {
    pub fn put(&mut self, m: &Model, at: [f32; 2], turn: f32, scale: Vec3, colour: [u8; 3], uv: impl Fn([f32; 2]) -> [f32; 2]) {
        let start = self.places.len() as u32;
        let (s, c) = turn.sin_cos();
        for p in &m.places { let (x, z) = (p[0] * scale.x, p[2] * scale.z); self.places.push([at[0] + x * c + z * s, p[1] * scale.y, at[1] - x * s + z * c]); }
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

pub struct Tree { pub size: [f32; 2], pub at: [f32; 2], pub turn: f32, pub scale: Vec3, pub kind: usize, pub tint: u32 }
/// Models of lamps, tall lamps and wire poles, and their colour
pub const ROWS: [(&str, [u8; 3]); 3] = [("model/lamp", [116, 121, 123]), ("model/mast", [116, 121, 123]), ("model/post", [70, 65, 55])];
/// Lamps or poles that are one mesh: place in the tile and turn of each. `first`: the number of the first one among the posts of the city
#[derive(Component)]
pub struct Row { pub kind: usize, pub first: u32, pub items: Vec<[f32; 3]> }

/// Trees of one square: all as full models when close, otherwise all as pictures in one mesh
struct Grove { far: (Mesh, Aabb), trees: Vec<Tree> }

struct Opened {
    at: Vec3,
    parts: Vec<(String, f32, Mesh, Aabb)>,
    street: Vec<((Mesh, Aabb), Row)>,
    wires: Option<(Mesh, Aabb)>,
    groves: Vec<Grove>,
    dress: Vec<(String, Vec3, f32)>,
    walls: Vec<f32>,
    roads: Vec<f32>,
    lawn: Vec<u8>,
    /// street lamps: place, turn, and 1 for the tall ones with two arms
    lamps: Vec<[f32; 4]>,
    wet: Wet, /// wires as lines, for whoever flies
    lines: Vec<[f32; 3]>,
}

/// The water of a tile, without what streets cover
fn wet(p: &Parts<Tile>) -> Wet {
    let (t, roads) = (&p.head, p.floats(p.head.roads));
    let flat: Vec<&[f32]> = roads.chunks_exact(10).filter(|r| r[2] < 0.3 || r[5] < 0.3).collect();
    let mut all = Wet::default();
    for m in t.meshes.iter().filter(|m| m.mat == "water") {
        let s = p.shape(m.at);
        let b = pak::bounds(&s.places);
        let (c, h) = (b.center + Vec3A::new(t.x, 0.0, t.z), b.half_extents + 20.0);
        let near: Vec<_> = flat.iter().filter(|r| r[0].min(r[3]) < c.x + h.x && r[0].max(r[3]) > c.x - h.x && r[1].min(r[4]) < c.z + h.z && r[1].max(r[4]) > c.z - h.z).collect();
        all.0.extend(Wet::of(&s.places, &s.index, [t.x, t.z], |x, z| near.iter().any(|r| {
            let (a, b, q) = (Vec2::new(r[0], r[1]), Vec2::new(r[3], r[4]), Vec2::new(x, z));
            let u = ((q - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
            r[2] + (r[5] - r[2]) * u < 0.3 && q.distance(a.lerp(b, u)) < r[6] / 2.0 + if (3.0..6.0).contains(&r[7]) { 2.8 } else { 0.4 }
        })).0);
    }
    all
}

const GROVE: f32 = 125.0;

fn squares(list: &[f32], n: usize, size: f32) -> Vec<Vec<&[f32]>> {
    let mut by: HashMap<(i32, i32), Vec<&[f32]>> = HashMap::new();
    for t in list.chunks_exact(n) { by.entry(((t[0] / size).floor() as i32, (t[1] / size).floor() as i32)).or_default().push(t); }
    by.into_values().collect()
}

/// `holes`: where stairs lead down to the metro
fn open(name: &str, holes: &Holes) -> Opened {
    let p = Parts::<Tile>::open(&format!("tile/{name}"));
    let t = &p.head;
    let parts = t.meshes.iter().map(|m| { let mut s = p.shape(m.at); if !["walls", "deck", "street", "tea"].contains(&m.mat.as_str()) { holes.cut(&mut s, [t.x, t.z]); } let (mesh, b) = s.mesh(); (m.mat.clone(), m.far, mesh, b) }).collect();

    let [lamp, mast, post, card] = ["model/lamp", "model/mast", "model/post", "model/tree_far"].map(Model::open);
    let mut street = Vec::new();
    for (kind, list, model) in [(0, p.floats(t.lamps), &lamp), (1, p.floats(t.masts), &mast), (2, p.floats(t.posts), &post)] {
        for cell in squares(&list, 3, 300.0) {
            let mut o = Pile::default();
            for l in &cell { o.put(model, [l[0], l[1]], l[2], Vec3::ONE, ROWS[kind].1, |uv| uv); }
            street.push((o.mesh(), Row { kind, first: 0, items: cell.into_iter().map(|l| [l[0], l[1], l[2]]).collect() }));
        }
    }
    let w: Vec<[f32; 3]> = p.floats(t.wires).as_chunks().0.to_vec();
    let lines = w.iter().map(|q| [q[0] + t.x, q[1], q[2] + t.z]).collect();
    let wires = (!w.is_empty()).then(|| {
        let b = pak::bounds(&w);
        (Mesh::new(PrimitiveTopology::LineList, bevy::asset::RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, w), b)
    });
    let groves = squares(&p.floats(t.trees), 11, GROVE).into_iter().map(|cell| {
        let mut far = Pile::default();
        let trees = cell.into_iter().map(|t| {
            let tint = [t[6], t[7], t[8]].map(|v| (v / 1.3 * 255.0).clamp(1.0, 255.0) as u8);
            let k = t[5];
            far.put(&card, [t[0], t[1]], t[2], Vec3::new(t[3] * t[9], t[4] * t[10], t[3] * t[9]), tint, |uv| [(uv[0] + k) * 0.25, uv[1]]);
            Tree { size: [t[3] * t[9], t[4] * t[10]], at: [t[0], t[1]], turn: t[2], scale: Vec3::new(t[3], t[4], t[3]), kind: k as usize, tint: u32::from_le_bytes([tint[0], tint[1], tint[2], 255]) }
        }).collect();
        Grove { far: far.mesh(), trees }
    }).collect();
    let dress = t.dress.iter().enumerate().map(|(i, d)| (format!("dress/{name}/{i}"), Vec3::new(t.x + d[0], 0.0, t.z + d[1]), d[2])).collect();
    Opened { wet: wet(&p), lines, at: Vec3::new(t.x, 0.0, t.z), parts, street, wires, groves, dress, walls: p.floats(t.walls), roads: p.floats(t.roads), lawn: p.bytes(t.lawn).to_vec(), lamps: [(t.lamps, 0.0), (t.masts, 1.0)].iter().flat_map(|(at, k)| p.floats(*at).as_chunks::<3>().0.iter().map(|l| [l[0] + t.x, l[1] + t.z, l[2], *k]).collect::<Vec<_>>()).collect() }
}

// ---------- on the stage

/// The ground, streets and walls as the cars feel them, and the names of the streets
#[derive(Resource)]
pub struct Town { pub city: shared::city::City, pub names: Vec<String>, pub metro: shared::metro::Metro, /// street lamps: place, turn, and 1 for the tall ones with two arms
    pub lamps: Vec<[f32; 4]>, /// how many trees stand in each square of 40 m
    pub trees: HashMap<(i32, i32), u16>, /// what stands in the way of whoever flies
    pub air: crate::craft::Aloft }
impl Town {
    /// Streets, stairs, halls and trains, as somebody on foot feels them
    pub fn ground(&self) -> shared::metro::Ground<'_> { shared::metro::Ground { city: &self.city, metro: &self.metro } }
}

#[derive(Resource)]
pub struct Loading { tasks: Vec<Task<Opened>>, all: usize, open: usize, queue: VecDeque<Waiting> }
impl Loading {
    /// 0 to 1
    pub fn share(&self) -> f32 { self.open as f32 / self.all as f32 }
    pub fn done(&self) -> bool { self.open == self.all && self.queue.is_empty() }
}

/// Meshes that wait for their turn to be sent to the graphics card
struct Waiting { mesh: Mesh, aabb: Aabb, at: Vec3, what: What }
enum What { Part(String, f32), Street(Row), Wires, Far(Vec<Tree>, u32), }

/// How far a thing can be seen at the "high" level; 0: up to the edge of view
#[derive(Component)]
struct Far(f32);

#[derive(Component)]
pub struct GroveHere { centre: Vec3, pub trees: Vec<Tree>, /// two for each tree: from near and from further off
    pub near: Vec<Entity>, pub first: u32 }

#[derive(Resource, Default)]
struct Dress { list: Vec<DressCell>, tasks: Vec<(usize, Task<[Option<(Mesh, Aabb)>; 2]>)> }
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
            .add_systems(Update, (receive, place, ranges.run_if(resource_changed::<Quality>), groves, dress, mow).chain());
    }
}

pub fn start(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, look: Res<Look>, quality: Res<Quality>) {
    let meta: Meta = serde_json::from_slice(&pak::read("meta")).expect("meta");
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    for t in &meta.tiles {
        let (a, b) = t.split_once('_').expect("name of a tile");
        for (k, v) in [a, b].into_iter().enumerate() { let v: f64 = v.parse().expect("name of a tile"); low[k] = low[k].min(v * meta.ts); high[k] = high[k].max((v + 1.0) * meta.ts); }
    }
    let (low, high) = ([low[0] + 40.0, low[1] + 40.0], [high[0] - 40.0, high[1] - 40.0]);
    let metro = crate::metro::open(low, high);
    let holes = std::sync::Arc::new(Holes::of(&metro));
    let mut city = shared::city::City::new(low, high);
    for s in metro.stations.iter().filter(|s| s.open) { city.add(&s.walls(), &[]); }
    commands.insert_resource(Lawns { size: meta.ts as f32, tiles: default(), holes: holes.clone() });
    let pool = AsyncComputeTaskPool::get();
    let tasks: Vec<_> = meta.tiles.iter().cloned().map(|t| { let holes = holes.clone(); pool.spawn(async move { open(&t, &holes) }) }).collect();
    commands.insert_resource(Loading { all: tasks.len(), tasks, open: 0, queue: default() });
    let mut domes = Vec::new();
    for i in 0..meta.landmarks { // the famous buildings
        let (mesh, aabb) = Parts::<()>::open_plain(&format!("landmark/{i}")).model();
        domes.extend(dome(&mesh, &aabb));
        commands.spawn((Mesh3d(meshes.add(mesh)), aabb, MeshMaterial3d(look.landmark.clone()), Transform::default(), range(0.0, &aabb, *quality), Far(0.0)));
    }
    city.domes = domes;
    commands.insert_resource(Town { city, metro, lamps: Vec::new(), trees: default(), air: default(), names: meta.names.into_iter().map(|n| n.replace(['ʻ', 'ʼ'], "‘")).collect() }); // the font has no letter turned comma
    let trees = [0, 1].map(|l| [0, 1, 2, 3].map(|k| Parts::<()>::open_plain(&format!("model/tree_{l}_{k}")).model()));
    let boxes = [0, 1].map(|l| [0, 1, 2, 3].map(|k| trees[l][k].1));
    commands.insert_resource(TreeModels(trees.map(|l| l.map(|(m, _)| meshes.add(m))), boxes));
}

fn receive(mut commands: Commands, mut loading: ResMut<Loading>, mut town: ResMut<Town>, mut dress: ResMut<Dress>, mut lawns: ResMut<Lawns>, look: Res<Look>, mut meshes: ResMut<Assets<Mesh>>, mut bare: Local<bool>, (mut wets, mut bed): (Local<Vec<Wet>>, Local<Option<Task<Water>>>)) {
    if !*bare { // open ground under everything
        *bare = true;
        commands.spawn((Mesh3d(meshes.add(lawns.holes.ground(12000.0, 25))), MeshMaterial3d(look.bare.clone()), NotShadowCaster, Transform::default()));
    }
    if let Some(t) = &mut *bed && let Some(w) = block_on(poll_once(t)) { info!("water: {} m2", w.area()); town.city.water = w; *bed = None; }
    let Loading { tasks, open, queue, all } = &mut *loading;
    tasks.retain_mut(|t| {
        let Some(o) = block_on(poll_once(t)) else { return true };
        *open += 1;
        town.city.add(&o.walls, &o.roads);
        town.lamps.extend(&o.lamps);
        wets.push(o.wet);
        town.air.add(&o.lamps, &o.lines, o.groves.iter().flat_map(|g| &g.trees).map(|t| [t.at[0] + o.at.x, t.at[1] + o.at.z, t.size[0], t.size[1]]));
        for t in o.groves.iter().flat_map(|g| &g.trees) { *town.trees.entry([t.at[0] + o.at.x, t.at[1] + o.at.z].map(|v| (v / 40.0).floor() as i32).into()).or_default() += 1; }
        let size = lawns.size;
        lawns.tiles.insert(((o.at.x / size).round() as i32, (o.at.z / size).round() as i32), o.lawn);
        let at = o.at;
        for (mat, far, mesh, aabb) in o.parts { queue.push_back(Waiting { mesh, aabb, at, what: What::Part(mat, far) }); }
        for ((mesh, aabb), mut row) in o.street {
            row.first = town.city.plant(&row.items.iter().map(|l| crate::posts::pole(row.kind, at.x + l[0], at.z + l[1])).collect::<Vec<_>>());
            queue.push_back(Waiting { mesh, aabb, at, what: What::Street(row) });
        }
        if let Some((mesh, aabb)) = o.wires { queue.push_back(Waiting { mesh, aabb, at, what: What::Wires }); }
        for g in o.groves {
            let first = town.city.plant(&g.trees.iter().map(|t| crate::posts::tree(t, at)).collect::<Vec<_>>());
            queue.push_back(Waiting { mesh: g.far.0, aabb: g.far.1, at, what: What::Far(g.trees, first) });
        }
        if *open == *all { let w = std::mem::take(&mut *wets); *bed = Some(AsyncComputeTaskPool::get().spawn(async move { Water::new(w) })); }
        dress.list.extend(o.dress.into_iter().map(|(name, centre, r)| DressCell { name, centre, r, tile: at, here: None, asked: false }));
        false
    });
}

fn range(far: f32, aabb: &Aabb, quality: Quality) -> VisibilityRange {
    let v = quality.0.values();
    let r = Vec3::from(aabb.half_extents).xz().length();
    let end = if far > 0.0 { (far * v.fine).min(v.view) } else { v.view } + r;
    VisibilityRange { use_aabb: true, ..VisibilityRange::abrupt(0.0, (end / 50.0).ceil() * 50.0) }
}

fn place(mut commands: Commands, mut loading: ResMut<Loading>, look: Res<Look>, sea: Res<crate::water::Sheet>, quality: Res<Quality>, mut meshes: ResMut<Assets<Mesh>>) {
    let n = loading.queue.len().min(400);
    for w in loading.queue.drain(..n) {
        let far = match &w.what { What::Part(_, f) => *f, What::Street(_) => 520.0, What::Wires => 260.0, What::Far(..) => 0.0 };
        let mut e = commands.spawn((Mesh3d(meshes.add(w.mesh)), w.aabb, Transform::from_translation(w.at), range(far, &w.aabb, *quality), Far(far)));
        match w.what {
            What::Part(mat, _) => match mat.as_str() {
                "walls" => { e.insert(MeshMaterial3d::<CityMaterial>(look.walls.clone())); }
                "water" => { e.insert((MeshMaterial3d(sea.0.clone()), NotShadowCaster)); }
                "plate" => { e.insert((MeshMaterial3d(look.plate.clone()), NotShadowCaster)); }
                "tea" => { e.insert(MeshMaterial3d(look.tea.clone())); }
                "street" => { e.insert(MeshMaterial3d(look.street.clone())); }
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
    let Dress { list, tasks } = &mut *dress;
    for (i, c) in list.iter_mut().enumerate() {
        let d = c.centre.xz().distance(eye.0.xz()) - c.r;
        if !c.asked && d < far && tasks.len() < 6 {
            c.asked = true;
            let name = c.name.clone();
            tasks.push((i, AsyncComputeTaskPool::get().spawn(async move {
                let p = Parts::<Front>::open(&name);
                [p.head.walls.then(|| p.mesh(0)), p.head.sign.then(|| p.mesh(if p.head.walls { 5 } else { 0 }))]
            })));
        } else if d > far + 60.0 && let Some(e) = c.here.take() { commands.entity(e).despawn(); c.asked = false; }
    }
    tasks.retain_mut(|(i, t)| {
        let Some([walls, sign]) = block_on(poll_once(t)) else { return true };
        let c = &mut list[*i];
        let here = commands.spawn((Transform::from_translation(c.tile), Visibility::default())).id();
        if let Some((mesh, aabb)) = walls { commands.spawn((ChildOf(here), Mesh3d(meshes.add(mesh)), aabb, MeshMaterial3d(look.walls.clone()), NotShadowCaster)); }
        if let Some((mesh, aabb)) = sign { commands.spawn((ChildOf(here), Mesh3d(meshes.add(mesh)), aabb, MeshMaterial3d(look.sign.clone()), NotShadowCaster)); }
        c.here = Some(here);
        false
    });
}

// ---------- grass, after detail.js

/// Where grass grows: a bit for each of 600 x 600 squares of a tile
#[derive(Resource)]
struct Lawns { size: f32, tiles: HashMap<(i32, i32), Vec<u8>>, holes: std::sync::Arc<Holes> }
impl Lawns {
    fn green(&self, x: f32, z: f32) -> bool {
        let (i, j) = ((x / self.size).floor(), (z / self.size).floor());
        let Some(t) = self.tiles.get(&(i as i32, j as i32)) else { return false };
        let at = |v: f32, k: f32| (((v - k * self.size) * 600.0 / self.size) as usize).min(599);
        let n = at(z, j) * 600 + at(x, i);
        t[n >> 3] >> (n & 7) & 1 == 1 && !self.holes.near(x, z, 0.5)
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

fn patch(lawns: &Lawns, i0: i32, j0: i32) -> Option<(Mesh, Aabb)> {
    let (mut places, mut uv, mut index) = (Vec::new(), Vec::new(), Vec::new());
    for (i, j) in (0..PATCH * PATCH).map(|k| (i0 * PATCH + k % PATCH, j0 * PATCH + k / PATCH)) {
        let (x, z) = ((i as f32 + chance(i, j, 1)) * TUFT, (j as f32 + chance(i, j, 2)) * TUFT);
        if !lawns.green(x, z) { continue; }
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
fn mow(mut commands: Commands, eye: Res<Eye>, quality: Res<Quality>, loading: Option<Res<Loading>>, lawns: Res<Lawns>, look: Res<Look>, mut meshes: ResMut<Assets<Mesh>>, mut here: Local<HashMap<(i32, i32), Option<Entity>>>) {
    if !loading.is_some_and(|l| l.done()) { return; }
    let (far, side) = (quality.0.values().grass, TUFT * PATCH as f32);
    let away = |(i, j): (i32, i32)| ((i as f32 + 0.5) * side - eye.0.x).hypot((j as f32 + 0.5) * side - eye.0.z) - side * 0.75;
    here.retain(|k, e| { let keep = away(*k) < far + side; if !keep && let Some(e) = e { commands.entity(*e).despawn(); } keep });
    if far == 0.0 { return; }
    let (i, j, r) = ((eye.0.x / side).floor() as i32, (eye.0.z / side).floor() as i32, (far / side).ceil() as i32 + 1);
    let mut left = 12; // a few at a time
    for k in (-r..=r).flat_map(|a| (-r..=r).map(move |b| (i + a, j + b))) {
        if left == 0 || away(k) > far || here.contains_key(&k) { continue; }
        left -= 1;
        here.insert(k, patch(&lawns, k.0, k.1).map(|(mesh, aabb)| commands.spawn((Mesh3d(meshes.add(mesh)), aabb, MeshMaterial3d(look.grass.clone()), Transform::default(), NotShadowCaster)).id()));
    }
}

/// For tests: the walls and streets of the whole city, the places of its trees, lamps and poles, and the names of the streets
#[cfg(test)]
pub fn ground() -> (shared::city::City, Vec<[f64; 2]>, Vec<String>) {
    let meta: Meta = serde_json::from_slice(&pak::read("meta")).expect("meta");
    let mut wets = Vec::new();
    let (mut city, mut things) = (shared::city::City::new([-3000.0; 2], [3000.0; 2]), Vec::new());
    for name in &meta.tiles {
        let p = Parts::<Tile>::open(&format!("tile/{name}"));
        let t = &p.head;
        city.add(&p.floats(t.walls), &p.floats(t.roads));
        wets.push(wet(&p));
        for (at, n) in [(t.trees, 11), (t.lamps, 3), (t.masts, 3), (t.posts, 3)] { things.extend(p.floats(at).chunks_exact(n).map(|v| [(v[0] + t.x) as f64, (v[1] + t.z) as f64])); }
    }
    city.water = Water::new(wets);
    for i in 0..meta.landmarks { let (m, b) = Parts::<()>::open_plain(&format!("landmark/{i}")).model(); city.domes.extend(dome(&m, &b)); }
    (city, things, meta.names)
}

fn dome(mesh: &Mesh, b: &Aabb) -> Option<shared::city::Dome> {
    let (Some(bevy::mesh::VertexAttributeValues::Float32x3(p)), Some(i)) = (mesh.attribute(Mesh::ATTRIBUTE_POSITION), mesh.indices()) else { return None };
    let i: Vec<usize> = i.iter().collect();
    let (c, h) = (b.center, b.half_extents);
    Some(shared::city::Dome::new([c.x - h.x, c.z - h.z], [c.x + h.x, c.z + h.z], i.chunks_exact(3).map(|t| [p[t[0]], p[t[1]], p[t[2]]])))
}

/// For tests: middle and half size of a famous building
#[cfg(test)]
pub fn landmark(i: usize) -> (Vec3, Vec3) { let b = Parts::<()>::open_plain(&format!("landmark/{i}")).model().1; (b.center.into(), b.half_extents.into()) }
