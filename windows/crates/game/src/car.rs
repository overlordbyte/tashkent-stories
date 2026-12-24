//! The player's car, the cars of the others, and blows between them.

use crate::city::Town;
use crate::pak;
use crate::plate::Owner;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use shared::net::{Bump, CarState, Client, Host};
use shared::physics::{COBALT, Car, Controls};
use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

pub const COLOURS: [(&str, u32); 8] = [("Oq", 0xe9e9e6), ("Kumush", 0xa9adb0), ("Qora", 0x16171a), ("Qizil", 0x9c1414), ("Ko‘k", 0x1b3f8a), ("Yashil", 0x1f5a37), ("Sariq", 0xd8a312), ("Zangori", 0x2f8fa8)];

// ---------- the model

/// Meshes of one level of detail by the name of their material, the wheel apart
struct Detail { body: Vec<(String, Handle<Mesh>)>, wheel: Vec<(String, Handle<Mesh>)> }
#[derive(Resource)]
pub struct Cobalt { details: Vec<Detail>, materials: HashMap<String, StandardMaterial>, shared: HashMap<String, Handle<StandardMaterial>> }

/// Materials that belong to one car alone, because they change: its paint and its lamps
const OWN: [&str; 4] = ["paint", "brake", "tailL", "tailR"];

fn glb(bytes: &[u8], meshes: &mut Assets<Mesh>, materials: &mut HashMap<String, StandardMaterial>) -> Detail {
    use serde_json::Value;
    let len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let j: Value = serde_json::from_slice(&bytes[20..20 + len]).expect("the car's description");
    let data = &bytes[20 + len + 8..];
    let num = |v: &Value, or: f64| v.as_f64().unwrap_or(or);
    let vec = |v: &Value, or: f32| Vec3::from_array(std::array::from_fn(|i| v[i].as_f64().map_or(or, |a| a as f32)));
    for m in j["materials"].as_array().expect("materials") {
        let p = &m["pbrMetallicRoughness"];
        let c: [f32; 4] = std::array::from_fn(|i| num(&p["baseColorFactor"][i], 1.0) as f32);
        let coat = &m["extensions"]["KHR_materials_clearcoat"];
        materials.entry(m["name"].as_str().unwrap_or("").into()).or_insert_with(|| StandardMaterial {
            base_color: LinearRgba::from_f32_array(c).into(),
            perceptual_roughness: num(&p["roughnessFactor"], 1.0) as f32,
            metallic: num(&p["metallicFactor"], 1.0) as f32,
            clearcoat: num(&coat["clearcoatFactor"], 0.0) as f32,
            clearcoat_perceptual_roughness: num(&coat["clearcoatRoughnessFactor"], 0.0) as f32,
            alpha_mode: if m["alphaMode"] == "BLEND" { AlphaMode::Blend } else { AlphaMode::Opaque },
            ..default()
        });
    }
    let read = |i: usize| -> Vec<f32> {
        let (a, n) = (&j["accessors"][i], if j["accessors"][i]["type"] == "SCALAR" { 1 } else { 3 });
        let v = &j["bufferViews"][a["bufferView"].as_u64().unwrap() as usize];
        let (kind, whole) = (a["componentType"].as_u64().unwrap(), a["normalized"] == true);
        let size = match kind { 5120 | 5121 => 1, 5122 | 5123 => 2, _ => 4 };
        let start = (num(&v["byteOffset"], 0.0) + num(&a["byteOffset"], 0.0)) as usize;
        let step = num(&v["byteStride"], (n * size) as f64) as usize;
        let mut out = Vec::new();
        for k in 0..a["count"].as_u64().unwrap() as usize {
            for c in 0..n {
                let b = &data[start + k * step + c * size..];
                let (x, most) = match kind {
                    5120 => (b[0] as i8 as f32, 127.0), 5121 => (b[0] as f32, 255.0),
                    5122 => (i16::from_le_bytes([b[0], b[1]]) as f32, 32767.0), 5123 => (u16::from_le_bytes([b[0], b[1]]) as f32, 65535.0),
                    5125 => (u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32, 1.0), _ => (f32::from_le_bytes([b[0], b[1], b[2], b[3]]), 1.0),
                };
                out.push(if whole { (x / most).max(-1.0) } else { x });
            }
        }
        out
    };
    type Raw = (Vec<[f32; 3]>, Vec<u8>, Vec<u32>);
    let (mut body, mut wheel): (BTreeMap<String, Raw>, BTreeMap<String, Raw>) = default();
    let mut hub = Vec3::ZERO;
    for n in j["nodes"].as_array().expect("nodes") {
        let Some(mesh) = n["mesh"].as_u64() else { continue };
        let (scale, at) = (vec(&n["scale"], 1.0), vec(&n["translation"], 0.0));
        let is_wheel = n["name"] == "wheel";
        let set = if is_wheel { &mut wheel } else { &mut body };
        for p in j["meshes"][mesh as usize]["primitives"].as_array().expect("primitives") {
            let index = read(p["indices"].as_u64().unwrap() as usize);
            if index.is_empty() { continue; }
            let name = j["materials"][p["material"].as_u64().unwrap() as usize]["name"].as_str().unwrap_or("");
            let o = set.entry(name.into()).or_default();
            let start = o.0.len() as u32;
            o.0.extend(read(p["attributes"]["POSITION"].as_u64().unwrap() as usize).chunks_exact(3).map(|v| (Vec3::from_slice(v) * scale + at).to_array()));
            for v in read(p["attributes"]["NORMAL"].as_u64().unwrap() as usize).chunks_exact(3) {
                let v = (Vec3::from_slice(v) / scale).normalize_or(Vec3::Y) * 127.0;
                o.1.extend([v.x as i8 as u8, v.y as i8 as u8, v.z as i8 as u8, 0]);
            }
            o.2.extend(index.iter().map(|i| start + *i as u32));
        }
    }
    if let Some((places, ..)) = wheel.get("rubber") { let b = pak::bounds(places); hub = b.center.into(); }
    let mut done = |set: BTreeMap<String, Raw>, off: Vec3| set.into_iter().map(|(name, (mut p, n, i))| {
        for v in &mut p { *v = (Vec3::from_array(*v) - off).to_array(); }
        let k = p.len();
        (name, meshes.add(pak::build(p, &n, &vec![255; k * 4], vec![0.0; k * 2], i).0))
    }).collect();
    Detail { body: done(body, Vec3::ZERO), wheel: done(wheel, hub) }
}

fn load(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut store: ResMut<Assets<StandardMaterial>>) {
    let mut materials = HashMap::new();
    let details = (0..3).map(|i| glb(&pak::read(&format!("car/cobalt.lod{i}.glb")), &mut meshes, &mut materials)).collect();
    if let Some(m) = materials.get_mut("glass") { m.double_sided = true; m.cull_mode = None; }
    if let Some(m) = materials.get_mut("head") { m.emissive = LinearRgba::rgb(0.10, 0.095, 0.08); }
    let shared = materials.iter().filter(|(k, _)| !OWN.contains(&k.as_str())).map(|(k, m)| (k.clone(), store.add(m.clone()))).collect();
    commands.insert_resource(Cobalt { details, materials, shared });
}

/// A car on the stage; its wheels turn on their own
#[derive(Component)]
pub struct Shown { wheels: [Entity; 4], lamps: Vec<Handle<StandardMaterial>>, lit: bool, spin: f32 }

pub fn show(commands: &mut Commands, cobalt: &Cobalt, store: &mut Assets<StandardMaterial>, colour: u8) -> Entity {
    let mut own: HashMap<&str, Handle<StandardMaterial>> = HashMap::new();
    for k in OWN {
        let mut m = cobalt.materials[k].clone();
        if k == "paint" { let c = COLOURS[colour as usize % COLOURS.len()].1; m.base_color = Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8); }
        own.insert(k, store.add(m));
    }
    let material = |k: &str| own.get(k).unwrap_or_else(|| &cobalt.shared[k]).clone();
    let root = commands.spawn((Transform::default(), Visibility::default())).id();
    let wheels: [Entity; 4] = std::array::from_fn(|_| commands.spawn((Transform::default(), Visibility::default(), ChildOf(root))).id());
    let last = cobalt.details.len() - 1;
    for (i, d) in cobalt.details.iter().enumerate() {
        let range = VisibilityRange::abrupt([0.0, 28.0, 90.0][i], if i == last { 1500.0 } else { [28.0, 90.0][i] });
        let mut put = |k: &str, mesh: &Handle<Mesh>, to: Entity, turn: f32| {
            let mut e = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material(k)), Transform::from_rotation(Quat::from_rotation_y(turn)), range.clone(), ChildOf(to)));
            if !matches!(k, "paint" | "black" | "rubber" | "rim") { e.insert(NotShadowCaster); }
        };
        for (k, m) in &d.body { put(k, m, root, 0.0); }
        for (w, to) in wheels.iter().enumerate() { for (k, m) in &d.wheel { put(k, m, *to, if w % 2 == 0 { std::f32::consts::PI } else { 0.0 }); } }
    }
    let lamps = ["brake", "tailL", "tailR"].iter().map(|k| own[k].clone()).collect();
    commands.entity(root).insert(Shown { wheels, lamps, lit: false, spin: 0.0 });
    root
}

fn lamps(s: &mut Shown, on: bool, store: &mut Assets<StandardMaterial>) {
    if s.lit == on { return; }
    s.lit = on;
    for h in &s.lamps { if let Some(mut m) = store.get_mut(h) { m.emissive = if on { LinearRgba::rgb(3.2, 0.05, 0.02) } else { LinearRgba::BLACK }; } }
}

// ---------- the player

#[derive(Resource)]
pub struct Me { pub car: Car, pub entity: Entity, pub controls: Controls, pub horn: bool, pub crash: Vec<f32>, stuck: f32 }

/// The game over the network; without one the player drives alone
#[derive(Resource, Default)]
pub struct Net { pub host: Option<Host>, pub client: Option<Client>, pub sent: Option<Instant> }

/// Another player's car
#[derive(Component)]
pub struct Rival { pub id: u8, pub name: String, colour: u8, at: Instant, pub state: CarState, off: Vec3, off_turn: Quat, pub place: Vec3, touched: f64 }

/// Set while a menu is over the game: the car brakes by itself
#[derive(Resource, Default)]
pub struct Paused(pub bool);
/// Drives by itself, for trying the game out: throttle, steer
#[derive(Resource, Default)]
pub struct Auto(pub Option<Vec<(f32, Controls)>>, pub f32);

pub struct CarPlugin;
impl Plugin for CarPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Net>().init_resource::<Paused>().init_resource::<Auto>()
            .add_systems(Startup, load)
            .add_systems(Update, (controls, news, drive, others).chain().run_if(resource_exists::<Me>).in_set(Driving));
    }
}
#[derive(SystemSet, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Driving;

/// Puts the car on a street. `n`: how many players came before, so that nobody starts inside another
pub fn enter(commands: &mut Commands, cobalt: &Cobalt, store: &mut Assets<StandardMaterial>, town: &Town, colour: u8, name: &str, place: [f64; 2]) {
    let [x, z, h] = town.city.place_on_road(place[0], place[1]).unwrap_or([place[0], place[1], 0.0]);
    info!("starts at {x:.1}, {z:.1}, heading {h:.2}");
    let entity = show(commands, cobalt, store, colour);
    commands.entity(entity).insert(Owner(shared::net::clean_name(name)));
    commands.insert_resource(Me { car: Car::new(&town.city, &COBALT, x, z, h), entity, controls: default(), horn: false, crash: Vec::new(), stuck: 0.0 });
}

fn controls(time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, pads: Query<&Gamepad>, paused: Res<Paused>, mut auto: ResMut<Auto>, town: Res<Town>, mut me: ResMut<Me>) {
    let any = |a: KeyCode, b: KeyCode| keys.pressed(a) || keys.pressed(b);
    let mut c = Controls {
        throttle: any(KeyCode::KeyW, KeyCode::ArrowUp) as u8 as f64,
        brake: any(KeyCode::KeyS, KeyCode::ArrowDown) as u8 as f64,
        steer: any(KeyCode::KeyA, KeyCode::ArrowLeft) as i8 as f64 - any(KeyCode::KeyD, KeyCode::ArrowRight) as i8 as f64,
        handbrake: keys.pressed(KeyCode::Space) as u8 as f64,
    };
    let mut fix = keys.just_pressed(KeyCode::KeyR);
    me.horn = keys.pressed(KeyCode::KeyH) && !paused.0;
    for p in &pads {
        let pull = |b: GamepadButton| p.get(b).unwrap_or(0.0) as f64;
        c.throttle = c.throttle.max(pull(GamepadButton::RightTrigger2));
        c.brake = c.brake.max(pull(GamepadButton::LeftTrigger2));
        let s = p.left_stick().x as f64;
        if s.abs() > 0.08 { c.steer = -s * s.abs(); }
        c.handbrake = c.handbrake.max(p.pressed(GamepadButton::South) as u8 as f64);
        fix |= p.just_pressed(GamepadButton::North);
        me.horn |= p.pressed(GamepadButton::LeftThumb);
    }
    if let Auto(Some(plan), t) = &mut *auto { // the last line that has begun counts
        *t += time.delta_secs();
        if let Some((_, k)) = plan.iter().rev().find(|(at, _)| at <= t) { c = *k; }
    }
    if paused.0 { c = Controls { brake: if me.car.speed() > 0.5 { 0.6 } else { 0.0 }, handbrake: (me.car.speed().abs() < 2.0) as u8 as f64, ..default() }; fix = false; }
    me.controls = c;
    // a car on its roof is set right after a moment
    me.stuck = if me.car.upside_down() { me.stuck + time.delta_secs() } else { 0.0 };
    if fix || me.stuck > 3.0 {
        let (p, h) = (me.car.p, me.car.heading());
        let to = town.city.place_on_road(p[0], p[2]).unwrap_or([p[0], p[2], h]);
        me.car.reset(&town.city, to[0], to[1], to[2], 1e3);
        me.stuck = 0.0;
    }
}

const AHEAD: f32 = 0.25; // seconds that a car is moved on without news

/// Where a car is now, judged by its last news
fn now(s: &CarState, at: Instant, ping: f32) -> (Vec3, Quat) {
    let t = (at.elapsed().as_secs_f32() + ping / 2000.0).min(AHEAD);
    let spin = Vec3::from_array(s.spin);
    (Vec3::from_array(s.place) + Vec3::from_array(s.speed) * t, Quat::from_scaled_axis(spin * t) * Quat::from_array(s.turn))
}

/// Takes in what the network thread has received
fn news(mut commands: Commands, net: Res<Net>, cobalt: Res<Cobalt>, mut store: ResMut<Assets<StandardMaterial>>, mut rivals: Query<(Entity, &mut Rival)>) {
    let Some(client) = &net.client else { for (e, _) in &rivals { commands.entity(e).despawn(); } return };
    let ping = client.ping();
    let mut list: HashMap<u8, _> = client.others().into_iter().filter_map(|(id, o)| Some((id, (o.state?, o)))).collect();
    for (e, mut r) in &mut rivals {
        match list.remove(&r.id) {
            Some((s, o)) if o.colour == r.colour => {
                if o.at != r.at { // the new truth differs a little from what was shown; the difference melts away
                    let (was, was_turn) = now(&r.state, r.at, ping);
                    let (p, q) = now(&s, o.at, ping);
                    r.off += was - p;
                    r.off_turn = r.off_turn * was_turn * q.inverse();
                    if r.off.length() > 8.0 { r.off = Vec3::ZERO; r.off_turn = Quat::IDENTITY; }
                    (r.state, r.at) = (s, o.at);
                }
                r.name = o.name;
            }
            _ => commands.entity(e).despawn(),
        }
    }
    for (id, (state, o)) in list {
        let e = show(&mut commands, &cobalt, &mut store, o.colour);
        commands.entity(e).insert(Owner(o.name.clone())).insert(Rival { id, name: o.name, colour: o.colour, at: o.at, state, off: Vec3::ZERO, off_turn: Quat::IDENTITY, place: Vec3::from_array(state.place), touched: -9.0 });
    }
}

const MASS: f64 = 1180.0;

/// The player's own car: answers at once, never waits for the network
fn drive(time: Res<Time>, town: Res<Town>, mut me: ResMut<Me>, mut net: ResMut<Net>, mut rivals: Query<&mut Rival>, mut shown: Query<(&mut Transform, &mut Shown)>, mut wheels: Query<&mut Transform, Without<Shown>>, mut store: ResMut<Assets<StandardMaterial>>) {
    let clock = time.elapsed_secs_f64();
    let Me { car, controls, crash, entity, .. } = &mut *me;
    car.step(&town.city, time.delta_secs_f64(), controls);

    // blows between cars: each game works out its own car's part and tells the other, in case it has not noticed
    let ping = net.client.as_ref().map_or(0.0, Client::ping);
    let blows: Vec<Bump> = net.client.as_ref().map_or(Vec::new(), Client::bumps);
    for b in blows {
        let Some(r) = rivals.iter().find(|r| r.id == b.from) else { continue };
        if clock - r.touched < 0.15 || b.push.iter().any(|v| v.abs() > 90000.0) { continue; }
        let j = b.push.map(f64::from);
        let arm = std::array::from_fn(|i| (b.at[i] as f64 - car.p[i]).clamp(-2.5, 2.5));
        car.kick(j, arm);
        crash.push((j.iter().map(|v| v * v).sum::<f64>().sqrt() / MASS) as f32);
    }
    let (r, along) = car.circles();
    for mut rival in &mut rivals {
        let (place, turn) = now(&rival.state, rival.at, ping);
        let (place, turn) = (place + rival.off, rival.off_turn * turn);
        let ahead = (turn * Vec3::Z).as_dvec3();
        let (ox, oy, oz) = (place.x as f64, place.y as f64, place.z as f64);
        let me_at = car.origin();
        if (ox - me_at[0]).hypot(oz - me_at[2]) > 6.0 || (oy - me_at[1]).abs() > 1.4 { continue; }
        let mut worst: Option<(f64, [f64; 3], [f64; 3])> = None; // depth, normal, arm
        let fwd = car.dir([0.0, 0.0, 1.0]);
        for a in along { for b in along {
            let (dx, dz) = (me_at[0] + fwd[0] * a - ox - ahead.x * b, me_at[2] + fwd[2] * a - oz - ahead.z * b);
            let d = dx.hypot(dz);
            let depth = 2.0 * r - d;
            if depth > 0.0 && worst.is_none_or(|w| depth > w.0) {
                let n = if d > 1e-6 { [dx / d, 0.0, dz / d] } else { [1.0, 0.0, 0.0] };
                worst = Some((depth, n, [me_at[0] + fwd[0] * a - n[0] * r - car.p[0], 0.0, me_at[2] + fwd[2] * a - n[2] * r - car.p[2]]));
            }
        } }
        let Some((depth, n, arm)) = worst else { continue };
        car.p[0] += n[0] * depth * 0.5;
        car.p[2] += n[2] * depth * 0.5;
        // speed of the other car at the place of the blow
        let at = Vec3::new((car.p[0] + arm[0]) as f32, (car.p[1] + arm[1]) as f32, (car.p[2] + arm[2]) as f32);
        let v = Vec3::from_array(rival.state.speed) + Vec3::from_array(rival.state.spin).cross(at - place);
        let before = car.v;
        let hard = car.bounce(n, arm, 0.3, MASS, v.to_array().map(f64::from));
        if hard > 0.4 && clock - rival.touched > 0.12 && let Some(c) = &mut net.client {
            let push = std::array::from_fn(|i| ((before[i] - car.v[i]) * MASS) as f32);
            c.bump(rival.id, push, at.to_array());
        }
        rival.touched = clock;
    }
    for i in car.impacts.drain(..) { crash.push(i.dv as f32); }

    // on the stage
    let o = car.origin().map(|v| v as f32);
    let q = car.q.map(|v| v as f32);
    if let Ok((mut t, mut s)) = shown.get_mut(*entity) {
        *t = Transform::from_translation(o.into()).with_rotation(Quat::from_array(q));
        for i in 0..4 {
            if let Ok(mut w) = wheels.get_mut(s.wheels[i]) {
                *w = Transform::from_translation(Vec3::from_array(car.wheel_centre(i).map(|v| v as f32)))
                    .with_rotation(Quat::from_rotation_y(car.wheels[i].steer as f32) * Quat::from_rotation_x((car.wheels[i].angle % std::f64::consts::TAU) as f32));
            }
        }
        lamps(&mut s, car.brake > 0.05, &mut store);
    }
    let due = net.sent.is_none_or(|t| t.elapsed().as_secs_f64() > 1.0 / shared::net::RATE - 0.0005);
    if due && let Net { client: Some(c), sent, .. } = &mut *net {
        *sent = Some(Instant::now());
        c.send(&CarState { place: o, turn: q, speed: car.v.map(|v| v as f32), spin: car.w.map(|v| v as f32), steer: car.steer_angle as f32, rpm: car.rpm as f32, load: car.engine_load as f32, braking: car.brake > 0.05 });
    }
}

fn others(time: Res<Time>, net: Res<Net>, mut rivals: Query<(&mut Rival, &mut Transform, &mut Shown)>, mut wheels: Query<&mut Transform, Without<Shown>>, mut store: ResMut<Assets<StandardMaterial>>) {
    let ping = net.client.as_ref().map_or(0.0, Client::ping);
    let (dt, c) = (time.delta_secs(), &COBALT);
    for (mut r, mut t, mut s) in &mut rivals {
        let melt = (-dt / 0.06).exp();
        r.off *= melt;
        r.off_turn = Quat::IDENTITY.slerp(r.off_turn, melt);
        let (p, q) = now(&r.state, r.at, ping);
        r.place = p + r.off;
        *t = Transform::from_translation(r.place).with_rotation((r.off_turn * q).normalize());
        s.spin = (s.spin + Vec3::from_array(r.state.speed).dot(t.rotation * Vec3::Z) / c.wheel_radius as f32 * dt) % std::f32::consts::TAU;
        for i in 0..4 {
            let (x, z) = (c.half_track as f32 * if i % 2 == 0 { 1.0 } else { -1.0 }, c.wheelbase as f32 / 2.0 * if i < 2 { 1.0 } else { -1.0 });
            if let Ok(mut w) = wheels.get_mut(s.wheels[i]) {
                *w = Transform::from_xyz(x, c.wheel_radius as f32, z).with_rotation(Quat::from_rotation_y(if i < 2 { r.state.steer } else { 0.0 }) * Quat::from_rotation_x(s.spin));
            }
        }
        lamps(&mut s, r.state.braking, &mut store);
    }
}
