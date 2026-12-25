//! What both shooting modes share: the things of `props.glb`, weapons on the ground, how the player falls, watching the others, and news of who fell.

use super::{Ctx, Word};
use crate::arms::{Fighter, all, kinds::{ARMS, FISTS, arm}, models::numbers, trace::world};
use crate::look::{Solid, solid};
use crate::missions::{actors::flat, marks::{BLUE, Mark}};
use crate::people::body::{Body, Mode as Moving};
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::math::DVec3;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use shared::arena::{AMMO, CHARGE, Fall, GEAR, GROUND, HELMET, Item, MED, Said, TEA, VEST, ZONE, solid as size_of};
use shared::physics::World as _;
use shared::safe::{DEAD, HURT};
use std::collections::HashMap;

// ---------- the things

/// Kinds of surface: dull, metal, glowing
const KINDS: usize = 3;
struct Raw { name: String, home: Vec3, meshes: Vec<(usize, Mesh)>, children: Vec<String> }
#[derive(Resource, Default)]
pub struct Props { task: Option<Task<Vec<Raw>>>, parts: HashMap<String, (Vec3, Vec<(usize, Handle<Mesh>)>, Vec<String>)>, looks: Vec<Handle<Solid>>, sheet: Handle<Mesh>, fence: Handle<Solid> }
/// One of them on the stage, with the parts that move by themselves
pub struct Thing { pub root: Entity, pub parts: Vec<(Entity, Vec3)> }

pub fn plugin(app: &mut App) { app.init_resource::<Props>().add_systems(Startup, |mut p: ResMut<Props>| p.task = Some(AsyncComputeTaskPool::get().spawn(async { read() }))).add_systems(Update, arrive); }

fn read() -> Vec<Raw> {
    let file = crate::pak::read("arms/props.glb");
    let len = u32::from_le_bytes(file[12..16].try_into().unwrap()) as usize;
    let j: serde_json::Value = serde_json::from_slice(&file[20..20 + len]).expect("description of the props");
    let data = &file[20 + len + 8..];
    let nodes = j["nodes"].as_array().expect("props");
    let name = |n: &serde_json::Value| n["name"].as_str().unwrap_or("").to_string();
    nodes.iter().map(|n| {
        let mut sorts: [(Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 4]>, Vec<u32>); KINDS] = default();
        for p in j["meshes"][n["mesh"].as_u64().unwrap_or(0) as usize]["primitives"].as_array().into_iter().flatten() {
            let m = &j["materials"][p["material"].as_u64().unwrap_or(0) as usize];
            let paint: [f32; 4] = std::array::from_fn(|i| m["pbrMetallicRoughness"]["baseColorFactor"][i].as_f64().unwrap_or(1.0) as f32);
            let kind = match m["name"].as_str() { Some("metall") => 1, Some("chiroq") => 2, _ => 0 };
            let (a, o) = (&p["attributes"], &mut sorts[kind]);
            let first = o.0.len() as u32;
            o.0.extend(numbers(&j, data, &a["POSITION"], 3).chunks_exact(3).map(|v| [v[0], v[1], v[2]]));
            o.1.extend(numbers(&j, data, &a["NORMAL"], 3).chunks_exact(3).map(|v| [v[0], v[1], v[2]]));
            o.2.extend(numbers(&j, data, &a["COLOR_0"], 4).chunks_exact(4).map(|v| std::array::from_fn(|i| v[i] * paint[i])));
            o.3.extend(numbers(&j, data, &p["indices"], 1).into_iter().map(|i| first + i as u32));
        }
        let meshes = sorts.into_iter().enumerate().filter(|s| !s.1.0.is_empty()).map(|(k, (p, n, c, i))| (k, Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, n).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, c).with_inserted_indices(Indices::U32(i)))).collect();
        Raw { name: name(n), home: Vec3::from_array(std::array::from_fn(|i| n["translation"][i].as_f64().unwrap_or(0.0) as f32)), meshes, children: n["children"].as_array().into_iter().flatten().filter_map(|c| nodes.get(c.as_u64()? as usize)).map(name).collect() }
    }).collect()
}
fn arrive(mut p: ResMut<Props>, mut meshes: ResMut<Assets<Mesh>>, mut store: ResMut<Assets<Solid>>) {
    let Some(all) = p.task.as_mut().and_then(|t| block_on(poll_once(t))) else { return };
    p.task = None;
    p.looks = [(0.0, 0.75, LinearRgba::BLACK), (0.75, 0.42, LinearRgba::BLACK), (0.0, 0.3, LinearRgba::rgb(3.0, 0.08, 0.03))].map(|(metallic, perceptual_roughness, emissive)| store.add(solid(StandardMaterial { metallic, perceptual_roughness, emissive, double_sided: true, cull_mode: None, ..default() }))).to_vec();
    // a sheet of light, bright below, for the edge of the field
    let (c, n) = (|a: f32| [1.0f32, 1.0, 1.0, a], [0.0f32, 1.0, 0.0]);
    p.sheet = meshes.add(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [0.0, 1.0, 1.0]]).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![n; 4])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![c(0.55), c(0.55), c(0.0), c(0.0)]).with_inserted_indices(Indices::U32(vec![0, 1, 2, 2, 1, 3])));
    p.fence = store.add(solid(StandardMaterial { base_color: Color::srgb(1.0, 0.72, 0.2), unlit: true, double_sided: true, cull_mode: None, alpha_mode: AlphaMode::Blend, ..default() }));
    p.parts = all.into_iter().map(|r| (r.name, (r.home, r.meshes.into_iter().map(|(k, m)| (k, meshes.add(m))).collect(), r.children))).collect();
}
impl Props {
    pub fn ready(&self) -> bool { !self.parts.is_empty() }
    pub fn put(&self, commands: &mut Commands, name: &str, at: Transform) -> Thing {
        let root = commands.spawn((at, Visibility::default())).id();
        let mut parts = Vec::new();
        let Some((_, meshes, children)) = self.parts.get(name) else { return Thing { root, parts } };
        let dress = |commands: &mut Commands, e: Entity, meshes: &[(usize, Handle<Mesh>)]| for (k, m) in meshes { commands.spawn((Mesh3d(m.clone()), MeshMaterial3d(self.looks[*k].clone()), ChildOf(e))); };
        dress(commands, root, meshes);
        for c in children { if let Some((home, meshes, _)) = self.parts.get(c) { let e = commands.spawn((Transform::from_translation(*home), Visibility::default(), ChildOf(root))).id(); dress(commands, e, meshes); parts.push((e, *home)); } }
        Thing { root, parts }
    }
    /// A low wall of light along the edge of a field
    pub fn fence(&self, commands: &mut Commands, [x0, z0, x1, z1]: [f64; 4], ground: impl Fn(f64, f64) -> f64) -> Vec<Entity> {
        [([x0, z0], [x1, z0]), ([x1, z0], [x1, z1]), ([x1, z1], [x0, z1]), ([x0, z1], [x0, z0])].into_iter().flat_map(|(a, b)| (0..8).map(move |i| (a, b, i as f64 / 8.0))).map(|(a, b, u)| {
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let (x, z) = (a[0] + dx * u, a[1] + dz * u);
            commands.spawn((Mesh3d(self.sheet.clone()), MeshMaterial3d(self.fence.clone()), NotShadowCaster, Transform::from_xyz(x as f32, ground(x, z) as f32, z as f32).with_rotation(Quat::from_rotation_y(dx.atan2(dz) as f32)).with_scale(Vec3::new(1.0, 1.5, (dx.hypot(dz) / 8.0) as f32)))).id()
        }).collect()
    }
}

// ---------- the bag

pub fn is_gun(id: u8) -> bool { (id as usize) < ARMS.len() && arm(id).gun() }
/// Which of the places in the bag it takes: 0 blade or bat, 1 pistol, 2 long gun, 3 grenades
pub fn group(id: u8) -> u8 { match arm(id).slot { 1 => 0, 2 => 1, 3..=5 => 2, _ => 3 } }
/// Knife and pistol, as everybody begins
pub fn plain(c: &mut Ctx, pistol: Option<u16>) {
    let Some(f) = &mut c.bag else { return };
    **f = Fighter::default();
    f.give(1);
    if let Some(spare) = pistol { f.give(3); if let Some(l) = &mut f.bag[3] { l.spare = spare; } }
    draw(c, if pistol.is_some() { 3 } else { FISTS });
}
/// Takes it in hand
pub fn draw(c: &mut Ctx, id: u8) {
    let (Some(f), Ok(mut p)) = (&mut c.bag, c.s.people.get_mut(c.now.hero)) else { return };
    if id == FISTS { c.hand.away(f, &mut p.body); } else { c.hand.pick(f, &mut p.body, id); }
}
/// What is in the hands now
pub fn held(c: &Ctx) -> u8 { c.bag.as_ref().map_or(FISTS, |f| f.id) }
/// Weapons of one group that are carried
pub fn carried(c: &Ctx, g: u8) -> Vec<u8> { c.bag.as_ref().map_or(Vec::new(), |f| (1..ARMS.len() as u8).filter(|k| group(*k) == g && f.bag[*k as usize].is_some()).collect()) }
/// A weapon out of the bag, as a word for the referee
pub fn lay(c: &mut Ctx, id: u8) -> Option<i32> { let l = c.bag.as_mut()?.bag[id as usize].take()?; Some(shared::arena::Drops::word(id, l.mag, l.spare)) }
/// A weapon from the ground, with what is in it
pub fn pick_up(c: &mut Ctx, i: &Item) {
    if let Some(f) = &mut c.bag { let l = crate::arms::Load { mag: i.mag, spare: i.spare }; match &mut f.bag[i.id as usize] { Some(o) => { o.spare += l.mag + l.spare; } o => *o = Some(l) } }
    if i.id != 0 && group(i.id) != 3 { draw(c, i.id); }
}
pub fn name(id: u8) -> &'static str { GEAR.iter().find(|g| g.0 == id).map_or_else(|| if (id as usize) < ARMS.len() { arm(id).name } else { "Buyum" }, |g| g.1) }
/// Everything back as the free city has it
pub fn undress(c: &mut Ctx) {
    (c.post.armour, c.post.helmet, c.hand.strict) = (0.0, false, false);
    c.post.wounds.clear();
    if let Some(f) = &mut c.bag { **f = all(); }
    draw(c, FISTS);
}

// ---------- the player's life

/// How the player is, and how they fell. Health does not come back by itself
pub struct Life { pub health: f32, last: Option<(Fall, f64)>, /// has fallen, and the referee has heard of it
    pub down: Option<bool>, tell: f32, fall: Fall, at: [f32; 3] }
impl Life {
    pub fn new() -> Life { Life { health: 100.0, last: None, down: None, tell: 0.0, fall: Fall::default(), at: [0.0; 3] } }
    pub fn of(health: f32) -> Life { Life { health, ..Life::new() } }
    /// Stands again, with this much health
    pub fn rise(&mut self, c: &mut Ctx, at: DVec3, heading: f32, health: f32) { *self = Life::of(health); c.post.wounds.clear(); c.stand(at, heading); if let Ok(mut p) = c.s.people.get_mut(c.now.hero) { p.body.health = health; } }
    pub fn heal(&mut self, c: &mut Ctx, by: f32) { self.health = (self.health + by).min(100.0); if let Ok(mut p) = c.s.people.get_mut(c.now.hero) { p.body.health = self.health; } }
    /// Harm that no weapon does
    pub fn harm(&mut self, c: &mut Ctx, much: f32, how: u8, by: i32) { self.last = Some((Fall { by, weapon: how, head: false }, c.t())); if let Ok(mut p) = c.s.people.get_mut(c.now.hero) { p.body.wound(much, Vec3::Y); } }
    /// True in the moment of the fall. `known`: alive, as the referee says; `mark` goes with the word
    pub fn step(&mut self, c: &mut Ctx, known: bool, mark: i32) -> bool {
        let t = c.t();
        for (by, weapon, head, much) in std::mem::take(&mut c.post.wounds) {
            self.last = Some((Fall { by, weapon, head }, t));
            if by >= 0 && by != c.me as i32 { c.tell(HURT, by | (much as i32) << 8, [0.0; 3]); }
        }
        let Ok(mut p) = c.s.people.get_mut(c.now.hero) else { return false };
        let b = &mut p.body;
        if b.alive { b.health = b.health.min(self.health); self.health = b.health; return false; }
        let first = self.down.is_none();
        if first {
            self.fall = self.last.filter(|l| t - l.1 < 7.0).map_or(Fall { by: -1, weapon: GROUND, head: false }, |l| l.0);
            (self.down, self.health, self.tell, self.at) = (Some(false), 0.0, 0.0, b.place.as_vec3().to_array());
        }
        if self.down == Some(false) {
            if !known { self.down = Some(true); } else { self.tell -= c.now.dt; if self.tell <= 0.0 { self.tell = 2.5; c.tell(DEAD, self.fall.word() | mark, self.at); } }
        }
        first
    }
}

/// Who fell by whom, shown for some seconds
#[derive(Default)]
pub struct Feed { lines: Vec<(super::Line, f32)>, alive: HashMap<u8, bool> }
impl Feed {
    /// The answer: who has fallen now
    pub fn step(&mut self, c: &Ctx, men: impl Iterator<Item = (u8, bool, Fall)>) -> Vec<(u8, Fall)> {
        for l in &mut self.lines { l.1 -= c.now.dt; }
        self.lines.retain(|l| l.1 > 0.0);
        let mut fell = Vec::new();
        for (id, alive, f) in men {
            if self.alive.insert(id, alive) != Some(true) || alive { continue; }
            fell.push((id, f));
            let how = match f.weapon { GROUND => "yiqildi", CHARGE => "zaryad", ZONE => "hudud", w if (w as usize) < ARMS.len() => arm(w).name, _ => "" };
            let who = c.m.name(id);
            let name = if f.by >= 0 && f.by != id as i32 { format!("{} > {who}", c.m.name(f.by as u8)) } else { who.to_string() };
            self.lines.push((super::Line { name, text: format!("{how}{}", if f.head { ", boshga" } else { "" }), on: id == c.me || f.by == c.me as i32, pay: 0 }, 6.0));
            if self.lines.len() > 6 { self.lines.remove(0); }
        }
        fell
    }
    pub fn list(&self) -> Vec<super::Line> { self.lines.iter().map(|l| l.0.clone()).collect() }
}

/// Looks over the shoulder of somebody who still plays
#[derive(Default)]
pub struct Watch { t: f32, who: usize, turn: f32, at: Vec3 }
impl Watch {
    pub fn stop(&mut self, c: &mut Ctx) { if self.t > 0.0 { self.t = 0.0; c.s.chase.scene = None; } }
    /// The answer: who is watched
    pub fn step(&mut self, c: &mut Ctx, who: &[u8]) -> Option<u8> {
        self.t += c.now.dt;
        if self.t < 3.0 { return None; }
        if c.s.mouse.just_pressed(MouseButton::Left) || c.s.pads.iter().any(|p| p.just_pressed(GamepadButton::South)) { self.who += 1; }
        let list: Vec<(u8, Entity)> = who.iter().filter_map(|w| Some((*w, *c.others.get(w)?))).collect();
        let (id, e) = *list.get(self.who % list.len().max(1))?;
        let p = c.s.people.get(e).ok()?;
        let (place, h) = (p.body.place.as_vec3(), p.body.heading);
        if self.at.distance(place) > 12.0 { (self.at, self.turn) = (place, h); }
        let k = 1.0 - (-c.now.dt * 7.0).exp();
        self.at += (place - self.at) * k;
        self.turn += (h - self.turn).sin().atan2((h - self.turn).cos()) * k;
        let (head, back) = (self.at + Vec3::Y * 1.7, Quat::from_rotation_y(self.turn) * Vec3::new(-0.6, 0.35, -3.4));
        let far = back.length();
        let free = world(&c.s.town, head, back / far, far).map_or(far, |m| (m.t - 0.25).max(0.4));
        c.s.chase.scene = Some(Transform::from_translation(head + back / far * free).looking_at(head + Quat::from_rotation_y(self.turn) * Vec3::Z * 6.0, Vec3::Y));
        Some(id)
    }
}

// ---------- things that lie on the ground

/// `key`: the same as long as it lies there
#[derive(Clone, Copy)]
pub struct Lying { pub key: u32, pub id: u8, pub at: Vec3 }
#[derive(Default)]
pub struct Ground { shown: HashMap<u32, Entity> }
impl Ground {
    /// Shows those that are near, and answers with the nearest within reach
    pub fn step(&mut self, c: &mut Ctx, all: &[Lying]) -> Option<Lying> {
        let at = if c.now.alive { c.now.at.as_vec3() } else { c.s.camera.single().map_or(Vec3::ZERO, |t| t.translation) };
        let mut near: Vec<(f32, &Lying)> = all.iter().map(|l| (l.at.xz().distance(at.xz()), l)).filter(|l| l.0 < 48.0).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.truncate(34);
        self.shown.retain(|k, e| { let on = near.iter().any(|n| n.1.key == *k); if !on { c.s.commands.entity(*e).try_despawn(); } on });
        for (_, l) in &near {
            if self.shown.contains_key(&l.key) { continue; }
            let turn = Quat::from_rotation_y(l.key as f32 * 2.4);
            let e = match GEAR.iter().find(|g| g.0 == l.id) {
                Some(g) => c.props.put(&mut c.s.commands, g.2, Transform::from_translation(l.at).with_rotation(turn)).root,
                None => { let Some(e) = c.models.put(&mut c.s.commands, l.id, Transform::from_translation(l.at + Vec3::Y * 0.05).with_rotation(turn * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)), false) else { continue }; e }
            };
            self.shown.insert(l.key, e);
        }
        if !c.now.alive || c.now.mode != Moving::Walk { return None; }
        near.first().filter(|n| n.0 < 1.9 && (n.1.at.y - at.y).abs() < 1.6).map(|n| *n.1)
    }
    pub fn clear(&mut self, c: &mut Ctx) { for (_, e) in self.shown.drain() { c.s.commands.entity(e).try_despawn(); } }
}

// ---------- mates

/// A small sign over everybody of the same side, seen on the small map too
#[derive(Default)]
pub struct Signs(HashMap<u8, (Entity, Entity)>);
impl Signs {
    pub fn step(&mut self, c: &mut Ctx, who: &[u8]) {
        let want: Vec<(u8, Entity)> = who.iter().filter(|w| **w != c.me).filter_map(|w| Some((*w, *c.others.get(w)?))).collect();
        self.0.retain(|id, (e, on)| { let keep = want.contains(&(*id, *on)); if !keep { c.s.commands.entity(*e).try_despawn(); } keep });
        for (id, on) in want { self.0.entry(id).or_insert_with(|| (c.s.commands.spawn((Mark::sign(Vec2::ZERO, 2.35, BLUE).on(Some(on)), Transform::from_scale(Vec3::ZERO), Visibility::default())).id(), on)); }
    }
    pub fn clear(&mut self, c: &mut Ctx) { for (_, (e, _)) in self.0.drain() { c.s.commands.entity(e).try_despawn(); } }
}

/// For trying it out: goes to somebody of the other side and shoots
pub fn duel(c: &mut Ctx, foes: &[u8]) {
    let Some(p) = foes.iter().filter_map(|f| c.others.get(f)).filter_map(|e| c.s.people.get(*e).ok()).find(|p| p.body.alive).map(|p| p.body.chest()) else { return };
    let to = p - (c.now.at + DVec3::Y * 1.5);
    let clear = to.length() < 14.0 && world(&c.s.town, c.now.at.as_vec3() + Vec3::Y * 1.5, to.as_vec3().normalize_or(Vec3::Z), to.length() as f32 - 0.3).is_none();
    if !clear {
        let Some((x, z)) = (0..48).map(|i| { let (a, r) = (i as f64 * 0.785, 9.0 - (i / 8) as f64); (p.x + a.sin() * r, p.z + a.cos() * r) }).find(|q| c.s.town.city.collide(q.0, q.1, 0.5, 0.9).is_none() && !c.s.town.city.inside(q.0, q.1) && { let o = on_ground(c, q.0, q.1) + Vec3::Y * 1.5; let d = p.as_vec3() - o; world(&c.s.town, o, d.normalize_or(Vec3::Z), d.length() - 0.3).is_none() }) else { return };
        let at = on_ground(c, x, z).as_dvec3();
        c.stand(at, (p.x - x).atan2(p.z - z) as f32);
        return;
    }
    let eye = c.s.camera.single().map_or(c.now.at.as_vec3() + Vec3::Y * 1.6, |t| t.translation);
    let d = p.as_vec3() - eye;
    c.s.chase.look(d.x.atan2(d.z), (-d.y).atan2(d.xz().length()));
    if let Some(f) = &mut c.bag { f.trigger = true; }
}
/// Holding E, or doing it by itself for trying the game out
pub fn holds(c: &Ctx) -> bool { c.itself || c.s.keys.pressed(KeyCode::KeyE) || c.s.pads.iter().any(|p| p.pressed(GamepadButton::DPadRight)) }
pub fn asks(c: &Ctx) -> bool { c.s.keys.just_pressed(KeyCode::KeyE) || c.s.pads.iter().any(|p| p.just_pressed(GamepadButton::DPadRight)) }
pub fn said(w: &Word) -> Said { Said { from: w.from, what: w.what, n: w.n, at: w.at } }
/// Where the others stand, for the referee
pub fn place(c: &Ctx, id: u8) -> Option<DVec3> { if id == c.me { return Some(c.now.at); } c.others.get(&id).and_then(|e| c.s.people.get(*e).ok()).map(|p| p.body.place) }
/// Nearer than this, on the flat
pub fn within(a: DVec3, x: f64, z: f64, r: f64) -> bool { flat(a, DVec3::new(x, a.y, z)) < r }
/// The walls of what stands in the way, for `Block::new`
pub fn walls<'a>(things: impl Iterator<Item = (&'a str, f64, f64, f64)>) -> Vec<f32> { things.filter_map(|(k, x, z, r)| Some(shared::arena::walls(size_of(k)?, x, z, r))).flatten().flatten().collect() }
pub fn on_ground(c: &Ctx, x: f64, z: f64) -> Vec3 { Vec3::new(x as f32, c.s.town.city.height_at(x, z, 1.0) as f32, z as f32) }
/// Fast through the bag of heals: which prop belongs to which key
pub const HEALS: [(u8, KeyCode, f32, f32); 2] = [(MED, KeyCode::Digit7, 4.0, 75.0), (TEA, KeyCode::Digit8, 2.0, 25.0)];
/// More rounds for every gun that is carried
pub fn rounds(c: &mut Ctx) { if let Some(f) = &mut c.bag { for (i, w) in ARMS.iter().enumerate().filter(|w| w.1.gun()) { if let Some(l) = &mut f.bag[i] { l.spare = (l.spare + w.mag).min(w.spare.max(w.mag) * 2); } } } }
/// Things that are worn or used: whether there is still a place for one
pub fn wears(c: &Ctx, id: u8) -> bool { match id { VEST => c.post.armour < 99.5, HELMET => !c.post.helmet, AMMO => c.bag.as_ref().is_some_and(|f| (0..ARMS.len()).any(|i| is_gun(i as u8) && f.bag[i].is_some())), _ => true } }
pub fn free(b: &Body) -> bool { b.alive && b.mode == Moving::Walk }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_props_are_there() {
        let all = read();
        for n in ["quti", "quti2", "beton", "bochka", "seyf", "zaryad", "samolyot", "sumka"].into_iter().chain(GEAR.iter().map(|g| g.2)) { assert!(all.iter().any(|r| r.name == n && !r.meshes.is_empty()), "{n}"); }
        assert_eq!(all.iter().find(|r| r.name == "samolyot").unwrap().children.len(), 2);
        assert_eq!(all.iter().find(|r| r.name == "seyf").unwrap().children, ["seyf_eshik"]);
    }

    /// Nobody who stands where the matches want them counts as being in a building: `freed` would carry them off
    #[test]
    #[ignore]
    fn the_yards_are_outside() {
        let (c, ..) = crate::city::ground();
        let mut bad = 0;
        for n in 0..3 {
            let y = shared::arena::Yard::new(n);
            let walls = super::walls(y.cover.iter().map(|(k, x, z, r)| (k.as_str(), *x, *z, *r)));
            for (what, p) in y.safes.iter().map(|p| ("safe", *p)).chain(y.starts.iter().flatten().map(|p| ("start", *p))) {
                for i in 0..13 {
                    let (a, r) = (i as f64 * 0.5236, if i == 12 { 0.0 } else { 2.0 });
                    let (x, z) = (p[0] + a.sin() * r, p[1] + a.cos() * r);
                    if c.inside(x, z) { bad += 1; println!("{n} {what} {x:.1} {z:.1}: inside, wall near: {}", c.collide(x, z, 0.4, 0.9).is_some()); }
                }
            }
            assert!(!walls.is_empty());
        }
        assert_eq!(bad, 0);
    }
}
