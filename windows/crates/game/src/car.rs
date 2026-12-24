//! Vehicles. Every one on the stage carries a `Ride`: where it is, how it moves and who sits in it, for people, camera, sound and network alike.
//! Those that this game moves also carry `Mine` with their physics; those that another player's game moves carry `Remote` (lan.rs).

use crate::synth::{self, Voice};
use crate::city::Town;
use crate::lan::Net;
use crate::look::{Solid, solid};
use crate::pak;
use crate::people::{People, Person, hero::Me};
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::math::DVec3;
use bevy::prelude::*;
use shared::net::{Bump, CarState, Client, Key, VehicleState};
use shared::physics::{COBALT, Car, Controls, Spec};
use std::collections::{BTreeMap, HashMap};

pub const COLOURS: [(&str, u32); 8] = [("Oq", 0xe9e9e6), ("Kumush", 0xa9adb0), ("Qora", 0x16171a), ("Qizil", 0x9c1414), ("Ko‘k", 0x1b3f8a), ("Yashil", 0x1f5a37), ("Sariq", 0xd8a312), ("Zangori", 0x2f8fa8)];

// ---------- the model

/// Where people sit, in the car's own space (x to the left, z ahead)
pub struct Cabin { /// width, length, height
    pub size: Vec3, /// the driver's first, then one on the right, one on the left and so on
    pub seats: &'static [Vec3], pub wheel: Vec3, pub wheel_r: f32, /// no roof
    pub open: bool }
impl Cabin {
    /// 1 on the left, -1 on the right
    pub fn side(&self, n: u8) -> f32 { self.seats.get(n as usize).map_or(1.0, |s| s.x.signum()) }
    /// The seat as if it were on the left
    pub fn place_of(&self, n: u8) -> Vec3 {
        let s = self.seats[(n as usize).min(self.seats.len() - 1)];
        Vec3::new(s.x.abs(), s.y, if n == 0 { (self.wheel.z - 0.62).min(s.z + 0.14).max(s.z) } else { s.z })
    }
    pub fn door_x(&self) -> f32 { self.size.x / 2.0 + 0.5 }
    pub fn door_z(&self, n: u8) -> f32 { self.place_of(n).z - 0.12 }
    /// Where to stand to get in
    pub fn door(&self, n: u8) -> Vec3 { Vec3::new(self.door_x() * self.side(n), 0.0, self.door_z(n)) }
}

/// A model of vehicle; its place in `KINDS` is what other computers are told, so new ones go to the end
pub struct Kind { file: &'static str, pub spec: &'static Spec, pub cabin: Cabin, pub voice: Voice }
pub static KINDS: [Kind; 1] = [Kind {
    file: "cobalt", spec: &COBALT,
    cabin: Cabin { size: Vec3::new(1.735, 4.48, 1.51), seats: &[Vec3::new(0.33, 0.47, -0.12), Vec3::new(-0.33, 0.47, -0.12), Vec3::new(0.31, 0.49, -0.92), Vec3::new(-0.31, 0.49, -0.92)], wheel: Vec3::new(0.286, 0.797, 0.657), wheel_r: 0.188, open: false },
    voice: synth::PLAIN,
}];

/// The outside of a vehicle for people: where it is and how fast it goes
#[derive(Clone, Copy, Debug)]
pub struct Vehicle { pub place: DVec3, pub heading: f32, pub speed: Vec3, /// width, length, height
    pub size: Vec3 }
impl Vehicle {
    pub fn inside(&self, p: DVec3) -> Vec3 { Quat::from_rotation_y(-self.heading) * (p - self.place).as_vec3() }
    pub fn outside(&self, p: Vec3) -> DVec3 { self.place + (Quat::from_rotation_y(self.heading) * p).as_dvec3() }
    /// Middle and half size of the body and of the cabin above it
    pub fn boxes(&self) -> [(Vec3, Vec3); 2] {
        let (w, l, h) = (self.size.x, self.size.y, self.size.z);
        [(Vec3::new(0.0, h * 0.39, 0.0), Vec3::new(w / 2.0, h * 0.24, l / 2.0)), (Vec3::new(0.0, h * 0.8, -l * 0.04), Vec3::new(w * 0.41, h * 0.2, l * 0.225))]
    }
    /// Which way the side faces that somebody at `p` stands against
    pub fn blocks(&self, p: DVec3) -> Option<Vec3> {
        let q = self.inside(p);
        let (x, z) = (self.size.x / 2.0 + 0.31 - q.x.abs(), self.size.y / 2.0 + 0.31 - q.z.abs());
        if x < 0.0 || z < 0.0 || q.y > self.size.z || q.y < -1.7 { return None; }
        Some(Quat::from_rotation_y(self.heading) * if z < x { Vec3::Z * q.z.signum() } else { Vec3::X * q.x.signum() })
    }
}

#[derive(Component, Clone)]
pub struct Ride {
    pub key: Key, pub kind: u8, pub colour: u8, pub vehicle: Vehicle, pub turn: Quat, pub spin: Vec3, pub cabin: &'static Cabin,
    /// -1 to 1, and the pedal from 0 to 1
    pub steer: f32, pub gas: f32,
    /// 0 while nobody drives
    pub rpm: f32, pub load: f32, pub braking: bool, pub horn: bool,
    /// Who sits on each seat or is just getting in or out
    pub people: [Option<Entity>; 4],
}
impl Ride {
    pub fn driver(&self) -> Option<Entity> { self.people[0] }
    fn at(key: Key, kind: u8, colour: u8, place: Vec3, turn: Quat) -> Ride {
        let cabin = &KINDS[kind as usize % KINDS.len()].cabin;
        let ahead = turn * Vec3::Z;
        Ride { key, kind, colour, vehicle: Vehicle { place: place.as_dvec3(), heading: ahead.x.atan2(ahead.z), speed: Vec3::ZERO, size: cabin.size }, turn, spin: Vec3::ZERO, cabin, steer: 0.0, gas: 0.0, rpm: 0.0, load: 0.0, braking: false, horn: false, people: [None; 4] }
    }
    #[cfg(test)]
    pub fn test(v: Vehicle) -> Ride { let mut r = Ride::at(Key::default(), 0, 0, v.place.as_vec3(), Quat::from_rotation_y(v.heading)); r.vehicle = v; r }
    pub fn spec(&self) -> &'static Spec { KINDS[self.kind as usize].spec }
}

/// A part that turns about a point of its own: the driver's door, the steering wheel
struct Hinged { at: Vec3, parts: Vec<(String, Handle<Mesh>)> }
/// Meshes of one level of detail by the name of their material
struct Detail { body: Vec<(String, Handle<Mesh>)>, wheel: Vec<(String, Handle<Mesh>)>, door: Hinged, steer: Hinged }
struct Model { details: Vec<Detail>, materials: HashMap<String, StandardMaterial>, shared: HashMap<String, Handle<Solid>> }
/// All vehicles, in the order of `KINDS`
#[derive(Resource)]
pub struct Garage(Vec<Model>);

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
    let mut sets: [BTreeMap<String, Raw>; 4] = default(); // body, wheel, door, steering wheel
    for n in j["nodes"].as_array().expect("nodes") {
        let Some(mesh) = n["mesh"].as_u64() else { continue };
        let (scale, at) = (vec(&n["scale"], 1.0), vec(&n["translation"], 0.0));
        let set = &mut sets[match n["name"].as_str() { Some("wheel") => 1, Some("doorFL") => 2, Some("steer") => 3, _ => 0 }];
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
    let around = |set: &BTreeMap<String, Raw>| { let all: Vec<_> = set.values().flat_map(|s| s.0.iter().copied()).collect(); if all.is_empty() { pak::bounds(&[[0.0; 3]]) } else { pak::bounds(&all) } };
    let hub = sets[1].get("rubber").map_or(Vec3::ZERO, |r| pak::bounds(&r.0).center.into());
    let (door, steer) = (around(&sets[2]), around(&sets[3]));
    let door = Vec3::new(door.min().x + 0.12, 0.0, door.max().z);
    let steer: Vec3 = steer.center.into();
    let mut done = |set: BTreeMap<String, Raw>, off: Vec3| set.into_iter().map(|(name, (mut p, n, i))| {
        for v in &mut p { *v = (Vec3::from_array(*v) - off).to_array(); }
        let k = p.len();
        (name, meshes.add(pak::build(p, &n, &vec![255; k * 4], vec![0.0; k * 2], i).0))
    }).collect();
    let [b, w, d, s] = sets;
    Detail { body: done(b, Vec3::ZERO), wheel: done(w, hub), door: Hinged { at: door, parts: done(d, door) }, steer: Hinged { at: steer, parts: done(s, steer) } }
}

fn load(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut store: ResMut<Assets<Solid>>) {
    let garage = KINDS.iter().map(|k| {
        let mut materials = HashMap::new();
        let details = (0..3).map(|i| glb(&pak::read(&format!("car/{}.lod{i}.glb", k.file)), &mut meshes, &mut materials)).collect();
        if let Some(m) = materials.get_mut("glass") { m.double_sided = true; m.cull_mode = None; }
        if let Some(m) = materials.get_mut("head") { m.emissive = LinearRgba::rgb(0.10, 0.095, 0.08); }
        let shared = materials.iter().filter(|(k, _)| !OWN.contains(&k.as_str())).map(|(k, m)| (k.clone(), store.add(solid(m.clone())))).collect();
        Model { details, materials, shared }
    }).collect();
    commands.insert_resource(Garage(garage));
}

/// Moving parts of a vehicle on the stage
#[derive(Component)]
pub struct Shown { wheels: [Entity; 4], /// the door and the steering wheel, and where they turn
    hinged: [(Entity, Vec3); 2], lamps: Vec<Handle<Solid>>, lit: bool, spin: f32, /// 0 closed, 1 open; `opened` follows
    pub door: f32, opened: f32 }

/// Puts a vehicle on the stage
pub fn show(commands: &mut Commands, garage: &Garage, store: &mut Assets<Solid>, ride: Ride) -> Entity {
    let model = &garage.0[ride.kind as usize % KINDS.len()];
    let mut own: HashMap<&str, Handle<Solid>> = HashMap::new();
    for k in OWN {
        let Some(mut m) = model.materials.get(k).cloned() else { continue };
        if k == "paint" { let c = COLOURS[ride.colour as usize % COLOURS.len()].1; m.base_color = Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8); }
        own.insert(k, store.add(solid(m)));
    }
    let material = |k: &str| own.get(k).unwrap_or_else(|| &model.shared[k]).clone();
    let root = commands.spawn((Transform::from_translation(ride.vehicle.place.as_vec3()).with_rotation(ride.turn), Visibility::default())).id();
    let mut part = |at: Vec3| commands.spawn((Transform::from_translation(at), Visibility::default(), ChildOf(root))).id();
    let wheels: [Entity; 4] = std::array::from_fn(|_| part(Vec3::ZERO));
    let hinged = [&model.details[0].door, &model.details[0].steer].map(|h| (part(h.at), h.at));
    let last = model.details.len() - 1;
    for (i, d) in model.details.iter().enumerate() {
        let range = VisibilityRange::abrupt([0.0, 28.0, 90.0][i], if i == last { 1500.0 } else { [28.0, 90.0][i] });
        let mut put = |k: &str, mesh: &Handle<Mesh>, to: Entity, turn: f32| {
            let mut e = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material(k)), Transform::from_rotation(Quat::from_rotation_y(turn)), range.clone(), ChildOf(to)));
            if !matches!(k, "paint" | "black" | "rubber" | "rim") { e.insert(NotShadowCaster); }
        };
        for (k, m) in &d.body { put(k, m, root, 0.0); }
        for (w, to) in wheels.iter().enumerate() { for (k, m) in &d.wheel { put(k, m, *to, if w % 2 == 0 { std::f32::consts::PI } else { 0.0 }); } }
        for (h, to) in [&d.door, &d.steer].into_iter().zip(hinged) { for (k, m) in &h.parts { put(k, m, to.0, 0.0); } }
    }
    let lamps = ["brake", "tailL", "tailR"].iter().filter_map(|k| own.get(k).cloned()).collect();
    commands.entity(root).insert((Shown { wheels, hinged, lamps, lit: false, spin: 0.0, door: 0.0, opened: 0.0 }, ride));
    root
}

fn lamps(s: &mut Shown, on: bool, store: &mut Assets<Solid>) {
    if s.lit == on { return; }
    s.lit = on;
    for h in &s.lamps { if let Some(mut m) = store.get_mut(h) { m.base.emissive = if on { LinearRgba::rgb(3.2, 0.05, 0.02) } else { LinearRgba::BLACK }; } }
}

/// Places everything on the stage as the rides say
fn stage(time: Res<Time>, mut cars: Query<(&Ride, Option<&Mine>, &mut Transform, &mut Shown)>, mut parts: Query<&mut Transform, Without<Shown>>, mut store: ResMut<Assets<Solid>>) {
    let dt = time.delta_secs();
    for (r, mine, mut t, mut s) in &mut cars {
        let c = r.spec();
        *t = Transform::from_translation(r.vehicle.place.as_vec3()).with_rotation(r.turn);
        s.spin = (s.spin + r.vehicle.speed.dot(r.turn * Vec3::Z) / c.wheel_radius as f32 * dt) % std::f32::consts::TAU;
        let angle = r.steer * c.steer_lock as f32;
        for i in 0..4 {
            let to = if let Some(m) = mine {
                let w = &m.car.wheels[i];
                (Vec3::from_array(m.car.wheel_centre(i).map(|v| v as f32)), w.steer as f32, (w.angle % std::f64::consts::TAU) as f32)
            } else {
                (Vec3::new(c.half_track as f32 * if i % 2 == 0 { 1.0 } else { -1.0 }, c.wheel_radius as f32, c.wheelbase as f32 / 2.0 * if i < 2 { 1.0 } else { -1.0 }), if i < 2 { angle } else { 0.0 }, s.spin)
            };
            if let Ok(mut w) = parts.get_mut(s.wheels[i]) { *w = Transform::from_translation(to.0).with_rotation(Quat::from_rotation_y(to.1) * Quat::from_rotation_x(to.2)); }
        }
        s.opened += (s.door - s.opened) * (dt * 16.0).min(1.0);
        let turns = [Quat::from_rotation_y(-s.opened * 1.12), Quat::from_axis_angle(Vec3::new(0.0, -TILT.sin(), TILT.cos()), -angle * 11.0)];
        for ((e, at), q) in s.hinged.into_iter().zip(turns) { if let Ok(mut p) = parts.get_mut(e) { *p = Transform::from_translation(at).with_rotation(q); } }
        lamps(&mut s, r.braking, &mut store);
    }
}
const TILT: f32 = 0.42;

// ---------- vehicles that this game moves

#[derive(Component)]
pub struct Mine {
    pub number: u16, /// what it was called before this player took it over
    pub was: Option<Key>, pub car: Car, pub controls: Controls, pub horn: bool,
    /// Blows since the last picture, metres a second
    pub crash: Vec<f32>, stuck: f32, still: f32, touched: HashMap<Entity, f64>,
}
impl Mine {
    pub fn new(number: u16, was: Option<Key>, car: Car) -> Mine { Mine { number, was, car, controls: PARKED, horn: false, crash: Vec::new(), stuck: 0.0, still: 0.0, touched: HashMap::new() } }
    /// Works on a physics body that takes over from what was seen of a vehicle
    pub fn from_ride(number: u16, town: &Town, r: &Ride) -> Mine {
        let v = &r.vehicle;
        let mut car = Car::new(&town.city, r.spec(), v.place.x, v.place.z, v.heading as f64);
        car.reset(&town.city, v.place.x, v.place.z, v.heading as f64, v.place.y + 0.5);
        car.v = v.speed.to_array().map(f64::from);
        Mine::new(number, Some(r.key), car)
    }
}
const PARKED: Controls = Controls { throttle: 0.0, brake: 0.0, steer: 0.0, handbrake: 1.0 };

/// Numbers for vehicles and people that this game puts into the city; never used twice
#[derive(Resource, Default)]
pub struct Numbers(u16);
impl Numbers { pub fn next(&mut self) -> u16 { self.0 = self.0.wrapping_add(1).max(1); self.0 } }

/// Set while a menu is over the game: the car brakes by itself
#[derive(Resource, Default)]
pub struct Paused(pub bool);
/// Drives by itself, for trying the game out: throttle, steer
#[derive(Resource, Default)]
pub struct Auto(pub Option<Vec<(f32, Controls)>>, pub f32);

pub struct CarPlugin;
impl Plugin for CarPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Paused>().init_resource::<Auto>().init_resource::<Numbers>()
            .add_systems(Startup, load)
            .add_systems(Update, (seats, controls, drive).chain().run_if(resource_exists::<Me>).in_set(Driving))
            .add_systems(Update, stage.after(People::Move).in_set(People::After));
    }
}
/// Moves all vehicles
#[derive(SystemSet, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Driving;

/// A vehicle of this game's own on the street nearest to a point
pub fn park(commands: &mut Commands, garage: &Garage, store: &mut Assets<Solid>, town: &Town, numbers: &mut Numbers, kind: u8, colour: u8, place: [f64; 2]) -> (Entity, Ride) {
    let [x, z, h] = town.city.place_on_road(place[0], place[1]).unwrap_or([place[0], place[1], 0.0]);
    let car = Car::new(&town.city, KINDS[kind as usize].spec, x, z, h);
    let number = numbers.next();
    let ride = Ride::at(Key { owner: 0, number }, kind, colour, Vec3::from_array(car.origin().map(|v| v as f32)), Quat::from_array(car.q.map(|v| v as f32)));
    let e = show(commands, garage, store, ride.clone());
    commands.entity(e).insert(Mine::new(number, None, car));
    (e, ride)
}
/// A vehicle that another player's game moves
pub fn remote(commands: &mut Commands, garage: &Garage, store: &mut Assets<Solid>, key: Key, v: &VehicleState) -> Entity { show(commands, garage, store, Ride::at(key, v.model, v.colour, v.car.place.into(), Quat::from_array(v.car.turn))) }

/// Who sits where
fn seats(people: Query<(Entity, &Person)>, mut rides: Query<&mut Ride>) {
    for mut r in &mut rides { r.people = [None; 4]; }
    for (e, p) in &people {
        if !p.body.in_car() { continue; }
        if let Some(s) = p.body.seat && let Ok(mut r) = rides.get_mut(s.car) && let Some(at) = r.people.get_mut(s.n as usize) { *at = Some(e); }
    }
}

/// Keys, wheel and pedals go to the vehicle that the player drives; all others stand with the handbrake on
fn controls(time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, pads: Query<&Gamepad>, paused: Res<Paused>, mut auto: ResMut<Auto>, town: Res<Town>, me: Res<Me>, mut cars: Query<(Entity, &mut Mine, &Ride)>) {
    let any = |a: KeyCode, b: KeyCode| keys.pressed(a) || keys.pressed(b);
    let mut c = Controls {
        throttle: any(KeyCode::KeyW, KeyCode::ArrowUp) as u8 as f64,
        brake: any(KeyCode::KeyS, KeyCode::ArrowDown) as u8 as f64,
        steer: any(KeyCode::KeyA, KeyCode::ArrowLeft) as i8 as f64 - any(KeyCode::KeyD, KeyCode::ArrowRight) as i8 as f64,
        handbrake: keys.pressed(KeyCode::Space) as u8 as f64,
    };
    let mut fix = keys.just_pressed(KeyCode::KeyR);
    let mut horn = keys.pressed(KeyCode::KeyH);
    for p in &pads {
        let pull = |b: GamepadButton| p.get(b).unwrap_or(0.0) as f64;
        c.throttle = c.throttle.max(pull(GamepadButton::RightTrigger2));
        c.brake = c.brake.max(pull(GamepadButton::LeftTrigger2));
        let s = p.left_stick().x as f64;
        if s.abs() > 0.08 { c.steer = -s * s.abs(); }
        c.handbrake = c.handbrake.max(p.pressed(GamepadButton::South) as u8 as f64);
        fix |= p.just_pressed(GamepadButton::DPadDown);
        horn |= p.pressed(GamepadButton::LeftThumb);
    }
    if let Auto(Some(plan), t) = &mut *auto { // the last line that has begun counts
        *t += time.delta_secs();
        if let Some((_, k)) = plan.iter().rev().find(|(at, _)| at <= t) { c = *k; }
    }
    for (e, mut m, r) in &mut cars {
        let driven = me.drives == Some(e);
        let v = m.car.speed();
        m.horn = driven && horn && !paused.0;
        m.controls = if !driven { if r.driver().is_some() { PARKED } else { Controls { brake: if v.abs() > 0.5 { 0.4 } else { 0.0 }, ..PARKED } } }
            else if paused.0 || me.leaving { Controls { brake: if v > 0.5 { if me.leaving { 1.0 } else { 0.6 } } else { 0.0 }, throttle: if v < -0.5 && me.leaving { 1.0 } else { 0.0 }, handbrake: (v.abs() < 2.0) as u8 as f64, ..default() } } else { c };
        // a car on its roof is set right after a moment
        m.stuck = if m.car.upside_down() { m.stuck + time.delta_secs() } else { 0.0 };
        if driven && fix && !paused.0 || m.stuck > 3.0 {
            let (p, h) = (m.car.p, m.car.heading());
            let to = town.city.place_on_road(p[0], p[2]).unwrap_or([p[0], p[2], h]);
            m.car.reset(&town.city, to[0], to[1], to[2], 1e3);
            m.stuck = 0.0;
        }
    }
}

/// What a blow between two vehicles needs to know about the other one
struct Body { e: Entity, key: Key, mine: bool, place: Vec3, ahead: DVec3, speed: Vec3, spin: Vec3, mass: f64, round: (f64, [f64; 3]) }

/// Vehicles of this game answer at once and never wait for the network
fn drive(time: Res<Time>, town: Res<Town>, mut net: ResMut<Net>, mut cars: Query<(Entity, &mut Ride, Option<&mut Mine>)>) {
    let (clock, dt) = (time.elapsed_secs_f64(), time.delta_secs_f64());
    let id = net.id();
    let all: Vec<Body> = cars.iter().map(|(e, r, m)| Body { e, key: r.key, mine: m.is_some(), place: r.vehicle.place.as_vec3(), ahead: (r.turn * Vec3::Z).as_dvec3(), speed: r.vehicle.speed, spin: r.spin, mass: r.spec().mass, round: r.spec().circles() }).collect();
    let blows: Vec<Bump> = net.client.as_ref().map_or(Vec::new(), Client::bumps);
    let mut back: Vec<(Entity, [f64; 3], Vec3)> = Vec::new(); // blows to other vehicles of this game
    for (e, ride, mine) in &mut cars {
        let Some(mut mine) = mine else { continue };
        let Mine { car, controls, crash, still, touched, number, .. } = &mut *mine;
        // blows that another game has noticed first
        for b in blows.iter().filter(|b| b.car == *number) {
            let seen = all.iter().any(|o| o.key.owner == b.from && !o.mine && touched.get(&o.e).is_some_and(|t| clock - t < 0.15));
            if seen || b.push.iter().any(|v| v.abs() > 90000.0) { continue; }
            let j = b.push.map(f64::from);
            car.kick(j, std::array::from_fn(|i| (b.at[i] as f64 - car.p[i]).clamp(-2.5, 2.5)));
            crash.push((j.iter().map(|v| v * v).sum::<f64>().sqrt() / car.spec.mass) as f32);
            *still = 0.0;
        }
        // whatever stands with nobody in it sleeps until something touches it
        *still = if ride.driver().is_none() && car.v.iter().chain(&car.w).all(|v| v.abs() < 0.03) { *still + dt as f32 } else { 0.0 };
        if *still < 1.5 { car.step(&town.city, dt, controls); }

        let (r, along) = car.circles();
        for o in &all {
            if o.e == e || o.mine && o.e < e { continue; }
            let (ox, oy, oz) = (o.place.x as f64, o.place.y as f64, o.place.z as f64);
            let me_at = car.origin();
            if (ox - me_at[0]).hypot(oz - me_at[2]) > along[0] + o.round.1[0] + r + o.round.0 || (oy - me_at[1]).abs() > 1.4 { continue; }
            let mut worst: Option<(f64, [f64; 3], [f64; 3])> = None; // depth, normal, arm
            let fwd = car.dir([0.0, 0.0, 1.0]);
            for a in along { for b in o.round.1 {
                let (dx, dz) = (me_at[0] + fwd[0] * a - ox - o.ahead.x * b, me_at[2] + fwd[2] * a - oz - o.ahead.z * b);
                let d = dx.hypot(dz);
                let depth = r + o.round.0 - d;
                if depth > 0.0 && worst.is_none_or(|w| depth > w.0) {
                    let n = if d > 1e-6 { [dx / d, 0.0, dz / d] } else { [1.0, 0.0, 0.0] };
                    worst = Some((depth, n, [me_at[0] + fwd[0] * a - n[0] * r - car.p[0], 0.0, me_at[2] + fwd[2] * a - n[2] * r - car.p[2]]));
                }
            } }
            let Some((depth, n, arm)) = worst else { continue };
            car.p[0] += n[0] * depth * 0.5;
            car.p[2] += n[2] * depth * 0.5;
            *still = 0.0;
            // speed of the other one at the place of the blow
            let at = Vec3::new((car.p[0] + arm[0]) as f32, (car.p[1] + arm[1]) as f32, (car.p[2] + arm[2]) as f32);
            let v = o.speed + o.spin.cross(at - o.place);
            let before = car.v;
            let hard = car.bounce(n, arm, 0.3, o.mass, v.to_array().map(f64::from));
            let push = std::array::from_fn(|i| (before[i] - car.v[i]) * car.spec.mass);
            if o.mine { back.push((o.e, push, at)); }
            else if hard > 0.4 && clock - touched.get(&o.e).copied().unwrap_or(-9.0) > 0.12 && let Some(c) = &mut net.client { c.bump(o.key, push.map(|v| v as f32), at.to_array()); }
            touched.insert(o.e, clock);
        }
        touched.retain(|_, t| clock - *t < 1.0);
        for i in car.impacts.drain(..) { crash.push(i.dv as f32); }
    }
    for (to, push, at) in back {
        let Ok((.., Some(mut m))) = cars.get_mut(to) else { continue };
        let arm = std::array::from_fn(|i| (at.to_array()[i] as f64 - m.car.p[i]).clamp(-2.5, 2.5));
        m.car.kick(push, arm);
        m.still = 0.0;
        let dv = push.iter().map(|v| v * v).sum::<f64>().sqrt() / m.car.spec.mass;
        m.crash.push(dv as f32);
    }
    for (_, mut r, m) in &mut cars {
        let Some(m) = m else { continue };
        let (car, on) = (&m.car, r.driver().is_some());
        r.key = Key { owner: id, number: m.number };
        r.vehicle.place = DVec3::from_array(car.origin());
        r.vehicle.heading = car.heading() as f32;
        r.vehicle.speed = Vec3::from_array(car.v.map(|v| v as f32));
        r.turn = Quat::from_array(car.q.map(|v| v as f32));
        r.spin = Vec3::from_array(car.w.map(|v| v as f32));
        r.steer = (car.steer_angle / car.spec.steer_lock) as f32;
        r.gas = car.throttle as f32;
        (r.rpm, r.load) = if on { (car.rpm as f32, car.engine_load as f32) } else { (0.0, 0.0) };
        r.braking = on && car.brake > 0.05;
        r.horn = m.horn;
    }
}

impl Ride {
    /// For the other players
    pub fn state(&self) -> CarState { CarState { place: self.vehicle.place.as_vec3().to_array(), turn: self.turn.to_array(), speed: self.vehicle.speed.to_array(), spin: self.spin.to_array(), steer: self.steer * self.spec().steer_lock as f32, rpm: self.rpm, load: self.load, braking: self.braking } }
}
