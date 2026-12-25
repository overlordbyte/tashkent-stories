//! Vehicles. Every one on the stage carries a `Ride`: where it is, how it moves and who sits in it, for people, camera, sound and network alike.
//! Those that this game moves also carry `Mine` with their physics; those that another player's game moves carry `Remote` (lan.rs).

use crate::synth::{self, Voice};
use crate::city::Town;
use crate::lan::Net;
use crate::damage::Damage;
use crate::garage::{self, Garage, Shown};
use crate::look::Solid;
use crate::tuning::keep::Own;
use crate::people::{Dice, People, Person, body::Mode, crowd::Passer, hero::Me, theft};
use bevy::math::DVec3;
use bevy::prelude::*;
use shared::net::{Bump, CarState, Client, Key, VehicleState};
use shared::style::{self, Style};
use shared::physics::{CALM, CARS, World, Car, Circles, Controls, Entry, Impact, Spec};
use std::collections::HashMap;
use std::sync::LazyLock;

/// What the player can choose; the last one is the vehicle's own colour
pub const COLOURS: [(&str, u32); 8] = [("Oq", 0xe9e9e6), ("Kumush", 0xa9adb0), ("Qora", 0x16171a), ("Qizil", 0x9c1414), ("Ko‘k", 0x1b3f8a), ("Yashil", 0x1f5a37), ("Sariq", 0xd8a312), ("Zangori", 0x2f8fa8)];
pub const OWN_COLOUR: u8 = 255;
fn hex(s: &str) -> u32 { u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0xffffff) }
/// Every colour that a vehicle in the street can have; other computers are told the place in this list
static PAINTS: LazyLock<Vec<u32>> = LazyLock::new(|| {
    let mut all: Vec<u32> = CARS.iter().filter_map(|c| c.street.as_ref()).flat_map(|s| &s.paints).chain(&[STREET[0].1, STREET[1].1, STREET[2].1, STREET[3].1].concat().iter().map(|s| s.to_string()).collect::<Vec<_>>()).map(|s| hex(s)).chain(crate::traffic::PAINT.iter().map(|p| p.0)).collect();
    all.sort_unstable();
    all.dedup();
    let list: Vec<u32> = COLOURS.iter().map(|c| c.1).chain(all).collect();
    assert!(list.len() < OWN_COLOUR as usize);
    list
});
/// Colours as on the streets of Tashkent: about two of three cars are white, then black, grey and silver; a coloured one now and then
const STREET: [(f32, &[&str]); 4] = [(64.0, &["#ececea", "#f1f1ee", "#e4e4e0"]), (77.0, &["#121417", "#1a1c1f"]), (87.0, &["#4c5358", "#3a3d40", "#6f757a"]), (96.0, &["#c9ccce", "#a9adb0"])];
pub fn colour(kind: u8, n: u8) -> u32 {
    PAINTS.get(n as usize).copied().unwrap_or_else(|| { let e = KINDS[kind as usize % KINDS.len()].entry; e.paint.as_deref().map_or(COLOURS[0].1, hex) })
}
/// The place in the list of a colour that is certainly in it
pub fn shade(c: u32) -> u8 { PAINTS.iter().position(|p| *p == c).unwrap_or(0) as u8 }
/// A colour for a new vehicle in the street. Buses, lorries and sports cars keep to their own
pub fn paint_of(kind: u8, dice: &mut Dice) -> u8 {
    let Some(s) = &KINDS[kind as usize].entry.street else { return OWN_COLOUR };
    let bright = |c: &&String| { let v = hex(c).to_be_bytes(); v[1].max(v[2]).max(v[3]) - v[1].min(v[2]).min(v[3]) > 24 };
    let r = dice.between(0.0, 100.0);
    let own: Vec<&String> = s.paints.iter().filter(bright).collect();
    let c = if s.own { hex(&s.paints[dice.below(s.paints.len())]) } else if let Some((_, list)) = STREET.iter().find(|l| r < l.0) { hex(list[dice.below(list.len())]) } else if own.is_empty() { hex(STREET[0].1[0]) } else { hex(own[dice.below(own.len())]) };
    PAINTS.iter().skip(COLOURS.len()).position(|p| *p == c).map_or(0, |i| (i + COLOURS.len()) as u8)
}

// ---------- the model

/// Where people sit, in the car's own space (x to the left, z ahead)
pub struct Cabin { /// width, length, height
    pub size: Vec3, /// how far the middle of the body is ahead of the middle between the axles
    pub mid: f32, /// the driver's first, then one on the right, one on the left and so on
    pub seats: &'static [Vec3], pub wheel: Vec3, pub wheel_r: f32, /// how far the steering wheel leans back
    pub tilt: f32, /// no roof
    pub open: bool, /// two wheels: where its rider holds on
    pub bike: Option<&'static shared::physics::Bike> }
impl Cabin {
    /// 1 on the left, -1 on the right
    pub fn side(&self, n: u8) -> f32 { self.seats.get(n as usize).map_or(1.0, |s| s.x.signum()) }
    /// The seat as if it were on the left
    pub fn place_of(&self, n: u8) -> Vec3 {
        let s = self.seats[(n as usize).min(self.seats.len() - 1)];
        if self.bike.is_some() { return s; }
        Vec3::new(s.x.abs(), s.y, if n == 0 { (self.wheel.z - 0.62).min(s.z + 0.14).max(s.z) } else { s.z })
    }
    pub fn door_x(&self) -> f32 { if self.bike.is_some() { 0.62 } else { self.size.x / 2.0 + 0.5 } }
    pub fn door_z(&self, n: u8) -> f32 { self.place_of(n).z + if self.bike.is_some() { 0.02 } else { -0.12 } }
    /// Where to stand to get in
    pub fn door(&self, n: u8) -> Vec3 { Vec3::new(self.door_x() * self.side(n), 0.0, self.door_z(n)) }
}

/// A model of vehicle; its place in `KINDS` is what other computers are told, so new ones go to the end
pub struct Kind { pub entry: &'static Entry, pub spec: &'static Spec, pub cabin: Cabin, pub voice: Voice }
pub static KINDS: LazyLock<Vec<Kind>> = LazyLock::new(|| CARS.iter().map(|e| {
    let (v, p) = (&e.voice, synth::PLAIN);
    Kind { entry: e, spec: &e.spec, cabin: garage::cabin(e), voice: Voice {
        cylinders: v.cylinders, two_stroke: v.two_stroke, tone: v.tone.unwrap_or(p.tone), rough: v.rough.unwrap_or(p.rough), horn: v.horn.unwrap_or(p.horn), whine: v.whine.unwrap_or(p.whine),
        diesel: v.diesel.unwrap_or(p.diesel), turbo: v.turbo.unwrap_or(p.turbo), burble: v.burble.unwrap_or(p.burble), top: v.top.unwrap_or(p.top),
    } }
}).collect());
/// The number of a model by its name in cars.json, such as "nexia"
pub fn kind(id: &str) -> u8 { KINDS.iter().position(|k| k.entry.id == id).unwrap_or_else(|| panic!("no vehicle {id}")) as u8 }

/// The outside of a vehicle for people: where it is and how fast it goes
#[derive(Clone, Copy, Debug)]
pub struct Vehicle { pub place: DVec3, pub heading: f32, pub speed: Vec3, /// width, length, height
    pub size: Vec3, /// how far the middle of the body is ahead of `place`
    pub mid: f32 }
impl Vehicle {
    pub fn inside(&self, p: DVec3) -> Vec3 { Quat::from_rotation_y(-self.heading) * (p - self.place).as_vec3() }
    pub fn outside(&self, p: Vec3) -> DVec3 { self.place + (Quat::from_rotation_y(self.heading) * p).as_dvec3() }
    /// Middle and half size of the body and of the cabin above it
    pub fn boxes(&self) -> [(Vec3, Vec3); 2] {
        let (w, l, h) = (self.size.x, self.size.y, self.size.z);
        let m = self.mid;
        // buses, vans and lorries are as tall behind as in front
        if l > 5.9 && h > 2.2 { return [(Vec3::new(0.0, h * 0.35, m), Vec3::new(w / 2.0, h * 0.2, l / 2.0)), (Vec3::new(0.0, h * 0.77, m), Vec3::new(w * 0.49, h * 0.23, l * 0.49))]; }
        [(Vec3::new(0.0, h * 0.39, m), Vec3::new(w / 2.0, h * 0.24, l / 2.0)), (Vec3::new(0.0, h * 0.8, m - l * 0.04), Vec3::new(w * 0.41, h * 0.2, l * 0.225))]
    }
    /// Which way the side faces that somebody at `p` stands against
    pub fn blocks(&self, p: DVec3) -> Option<Vec3> {
        let q = self.inside(p) - Vec3::Z * self.mid;
        let (x, z) = (self.size.x / 2.0 + 0.31 - q.x.abs(), self.size.y / 2.0 + 0.31 - q.z.abs());
        if x < 0.0 || z < 0.0 || q.y > self.size.z || q.y < -1.7 { return None; }
        Some(Quat::from_rotation_y(self.heading) * if z < x { Vec3::Z * q.z.signum() } else { Vec3::X * q.x.signum() })
    }
}

#[derive(Component, Clone)]
pub struct Ride {
    pub key: Key, pub kind: u8, pub colour: u8, /// what its number plate is made from
    pub plate: u32, /// what its owner has had done to it in the garage
    pub style: Option<Style>, pub vehicle: Vehicle, pub turn: Quat, pub spin: Vec3, pub cabin: &'static Cabin,
    /// -1 to 1, and the pedal from 0 to 1
    pub steer: f32, pub gas: f32, /// how far the pedals of a bicycle have turned
    pub crank: f32,
    /// 0 while nobody drives
    pub rpm: f32, pub load: f32, pub braking: bool, pub horn: bool, /// indicators: 1 left, 2 right, 3 both
    pub blink: u8,
    /// siren and lights of a patrol car
    pub siren: bool, /// and whether the siren is heard
    pub wail: bool, /// Who sits on each seat or is just getting in or out
    pub people: [Option<Entity>; 4], /// A driver of the street or an officer as a real person; everybody else at the wheel is in `people`
    pub at_wheel: Option<Entity>,
}
impl Ride {
    /// What a bicycle has in place of an engine
    pub fn pedals(&self) -> Option<&'static shared::physics::Legs> { self.cabin.bike.and_then(|b| b.legs.as_ref()) }
    /// A motorcycle that has fallen over
    pub fn lies(&self) -> bool { self.cabin.bike.is_some() && (self.turn * Vec3::Y).y < 0.5 }
    /// What people walk and fall against is lower while it lies
    pub fn settle(&mut self) { if self.cabin.bike.is_some() { self.vehicle.size = if self.lies() { Vec3::new(0.6, self.cabin.size.y, 0.5) } else { self.cabin.size }; } }
    /// How a motorcycle turns its handlebars and front wheel: about the slanting head of the fork
    pub fn bars(&self, k: &shared::physics::Bike) -> (Vec3, Quat) { let (s, c) = (k.rake as f32).sin_cos(); (Vec3::from_array(k.head.map(|v| v as f32)), Quat::from_axis_angle(Vec3::new(0.0, c, -s), self.steer * self.spec().steer_lock as f32)) }
    pub fn driver(&self) -> Option<Entity> { self.people[0] }
    pub fn at(key: Key, kind: u8, colour: u8, plate: u32, place: Vec3, turn: Quat) -> Ride {
        let kind = (kind as usize % KINDS.len()) as u8; // whatever another computer says
        let cabin = &KINDS[kind as usize].cabin;
        let ahead = turn * Vec3::Z;
        Ride { key, kind, colour, plate, style: None, vehicle: Vehicle { place: place.as_dvec3(), heading: ahead.x.atan2(ahead.z), speed: Vec3::ZERO, size: cabin.size, mid: cabin.mid }, turn, spin: Vec3::ZERO, cabin, steer: 0.0, gas: 0.0, crank: 0.0, rpm: 0.0, load: 0.0, braking: false, horn: false, blink: 0, siren: false, wail: false, people: [None; 4], at_wheel: None }
    }
    #[cfg(test)]
    pub fn test(v: Vehicle, kind: u8) -> Ride { let mut r = Ride::at(Key::default(), kind, 0, 0, v.place.as_vec3(), Quat::from_rotation_y(v.heading)); r.vehicle = v; r }
    pub fn voice(&self) -> &'static Voice { &KINDS[self.kind as usize].voice }
    pub fn spec(&self) -> &'static Spec { KINDS[self.kind as usize].spec }
    /// How this very vehicle drives, with a stronger engine and better tyres if it has them
    pub fn tuned(&self) -> &'static Spec { self.style.as_ref().map_or(self.spec(), |s| style::tuned(KINDS[self.kind as usize].entry, s)) }
}

/// Puts a vehicle on the stage; it gets its body as soon as its model has been read
pub fn show(commands: &mut Commands, ride: Ride) -> Entity {
    commands.spawn((Transform::from_translation(ride.vehicle.place.as_vec3()).with_rotation(ride.turn), Visibility::default(), Shown::default(), Damage::default(), ride)).id()
}

/// Places everything on the stage as the rides say
fn stage(time: Res<Time>, garage: Res<Garage>, mut cars: Query<(&Ride, Option<&Mine>, &mut Transform, &mut Shown)>, mut parts: Query<&mut Transform, Without<Shown>>, mut skins: Query<&mut MeshMaterial3d<Solid>>, mut sights: Query<&mut Visibility>) {
    let dt = time.delta_secs();
    let flash = time.elapsed_secs() % 0.76 < 0.4;
    for (r, mine, mut t, mut s) in &mut cars {
        let (c, e) = (r.spec(), KINDS[r.kind as usize].entry);
        let to = Transform::from_translation(r.vehicle.place.as_vec3()).with_rotation(r.turn);
        if *t != to { *t = to; }
        if !s.dressed { continue; }
        s.spin = (s.spin + r.vehicle.speed.dot(r.turn * Vec3::Z) / c.wheel_radius as f32 * dt) % std::f32::consts::TAU;
        let angle = r.steer * c.steer_lock as f32;
        let drop = r.style.as_ref().map_or(0.0, Style::drop); // a lowered body: the wheels stand higher in it
        let mut put = |e: Entity, to: Transform| if let Ok(mut p) = parts.get_mut(e) && *p != to { *p = to; };
        for (i, w) in s.wheels.iter().enumerate() {
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let (at, turn, spin, up) = if i > 3 {
                let a = &e.axles[(i - 4) / 2];
                (Vec3::new(a.x as f32 * side, c.wheel_radius as f32 + drop, a.z as f32), angle * a.turn.unwrap_or(0.0) as f32, mine.map_or(s.spin, |m| (m.car.wheels[if a.rear == Some(false) { 0 } else { 2 } + i % 2].angle % std::f64::consts::TAU) as f32), 0.0)
            } else if let Some(m) = mine {
                let w = &m.car.wheels[i];
                (Vec3::from_array(m.car.wheel_centre(i).map(|v| v as f32)), w.steer as f32, (w.angle % std::f64::consts::TAU) as f32, w.y.max(0.0) as f32)
            } else {
                let half = if i < 2 { c.half_track } else { c.half_track_rear } as f32;
                (Vec3::new(half * side, c.wheel_radius as f32 + drop, c.wheelbase as f32 / 2.0 * if i < 2 { 1.0 } else { -1.0 }), if i < 2 { angle } else { 0.0 }, s.spin, 0.0)
            };
            if let Some(k) = r.cabin.bike {
                let (head, q) = if i == 0 { r.bars(k) } else { (Vec3::ZERO, Quat::IDENTITY) };
                put(*w, Transform::from_translation(head + q * (at - head)).with_rotation(q * Quat::from_rotation_x(spin)));
                continue;
            }
            put(*w, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn) * Quat::from_rotation_z(-side * (0.012 + up * 0.35)) * Quat::from_rotation_x(spin)));
        }
        let manned = r.cabin.bike.is_none() && r.rpm > 0.0 && r.driver().is_none() && r.at_wheel.is_none();
        if let Some((e, seen)) = &mut s.figure && *seen != manned && let Ok(mut v) = sights.get_mut(*e) { *seen = manned; *v = if manned { Visibility::Inherited } else { Visibility::Hidden }; }
        { let s = &mut *s; crate::people::doors::follow(&mut s.opened, &mut s.swing, s.door, dt); }
        let turns = [Quat::from_rotation_y(-s.opened * 1.12), Quat::from_axis_angle(Vec3::new(0.0, -r.cabin.tilt.sin(), r.cabin.tilt.cos()), -angle * 11.0)];
        let turns = r.cabin.bike.map_or(turns, |k| [Quat::from_rotation_x(r.crank), r.bars(k).1]);
        for ((e, at), q) in s.hinged.iter().zip(turns) { put(*e, Transform::from_translation(*at).with_rotation(q)); }
        garage::lamps(&mut s, &garage, r.rpm > 0.0 || r.pedals().is_some() && r.driver().is_some(), r.braking, flash && r.blink & 1 != 0, flash && r.blink & 2 != 0, &mut skins);
    }
}

// ---------- vehicles that this game moves

#[derive(Component)]
pub struct Mine {
    pub number: u16, /// what it was called before this player took it over
    pub was: Option<Key>, pub car: Car, pub controls: Controls, pub horn: bool,
    /// Blows since the last picture, metres a second
    pub crash: Vec<f32>, /// the hardest of them, for whoever looks before the next step
    blow: f32, stuck: f32, pub still: f32, touched: HashMap<Entity, f64>,
    /// The same blows for the bodywork: where and which way. `damage.rs` takes them
    pub hits: Vec<Impact>, /// to be made as new, with a burning engine nobody drives on
    pub mend: bool, pub halt: bool,
}
impl Mine {
    pub fn new(number: u16, was: Option<Key>, car: Car) -> Mine { Mine { number, was, car, controls: PARKED, horn: false, crash: Vec::new(), blow: 0.0, stuck: 0.0, still: 0.0, touched: HashMap::new(), hits: Vec::new(), mend: false, halt: false } }
    /// Another game knows this vehicle by that name
    pub fn instead_of(self, was: Option<Key>) -> Mine { Mine { was, ..self } }
    /// A blow from outside, N s, that is also heard and felt by the driver
    pub fn jolt(&mut self, push: Vec3, at: Vec3) {
        self.pushed(push.to_array().map(f64::from), at.to_array().map(f64::from));
    }
    fn pushed(&mut self, push: [f64; 3], at: [f64; 3]) {
        let car = &mut self.car;
        let before = car.v;
        car.kick(push, std::array::from_fn(|i| (at[i] - car.p[i]).clamp(-2.5, 2.5)));
        let l = push.iter().map(|v| v * v).sum::<f64>().sqrt();
        let (dv, o) = (l / car.spec.mass, car.origin());
        car.unseat(before, dv);
        self.crash.push(dv as f32);
        self.still = 0.0;
        // whoever gave the blow is heard already, so this one has no speed
        if dv > 0.7 && self.hits.len() < 16 { self.hits.push(Impact { dv, speed: 0.0, point: car.local(std::array::from_fn(|i| at[i] - o[i])), dir: car.local(push.map(|v| v / l)), ground: false }); }
    }
    /// Whether a blow was felt in the last step
    pub fn struck(&self) -> bool { self.blow > 0.3 }
    /// Vehicles that it touches at this moment
    pub fn touches(&self, clock: f64) -> impl Iterator<Item = Entity> + '_ { self.touched.iter().filter(move |t| *t.1 >= clock).map(|t| *t.0) }
    /// Already on the way with so many metres a second
    pub fn launch(&mut self, v: f64) {
        self.car.v = self.car.dir([0.0, 0.0, v]);
        for w in &mut self.car.wheels { w.omega = v / self.car.spec.wheel_radius; }
    }
    /// The hardest blow of the last step, m/s
    pub fn blow(&self) -> f32 { self.blow }
    /// Touched that vehicle in the last moment; only one of the two remembers it
    pub fn met(&self, e: Entity) -> bool { self.touched.contains_key(&e) }
    /// Works on a physics body that takes over from what was seen of a vehicle
    pub fn from_ride(number: u16, town: &Town, r: &Ride) -> Mine {
        let v = &r.vehicle;
        let mut car = Car::new(&town.city, r.tuned(), v.place.x, v.place.z, v.heading as f64);
        car.reset(&town.city, v.place.x, v.place.z, v.heading as f64, v.place.y + 0.5);
        if car.is_bike() { // whoever wants to ride it still has to sit down
            car.ride(false);
            car.laid(&town.city, v.place.to_array(), r.turn.to_array().map(f64::from));
        }
        car.v = v.speed.to_array().map(f64::from);
        car.w[1] = r.spin.y as f64;
        let roll = v.speed.dot(r.turn * Vec3::Z) as f64 / car.spec.wheel_radius;
        for w in &mut car.wheels { w.omega = roll; }
        Mine::new(number, Some(r.key), car)
    }
}
/// Somebody or something other than the player drives: what it wants the vehicle to do. A vehicle of this game with this obeys it
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Robot(pub Controls);
const PARKED: Controls = Controls { throttle: 0.0, brake: 0.0, steer: 0.0, handbrake: 1.0 };
const WRECK: Controls = Controls { handbrake: 0.4, ..PARKED };

/// A car of a mission. It is not told to the others, because they would keep it when the mission ends
#[derive(Component)]
pub struct MissionCar;

/// Numbers for vehicles and people that this game puts into the city; never used twice. They begin anywhere, because the others may still
/// remember those from before this player left and came again
#[derive(Resource)]
pub struct Numbers(u16);
impl Default for Numbers { fn default() -> Self { use std::hash::{BuildHasher, Hasher}; Numbers(std::collections::hash_map::RandomState::new().build_hasher().finish() as u16) } }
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
            .add_systems(Startup, |mut commands: Commands, mut store: ResMut<Assets<Solid>>, mut images: ResMut<Assets<Image>>, mut meshes: ResMut<Assets<Mesh>>, save: Res<crate::missions::save::Save>| { let mut g = Garage::new(&mut store, &mut images, &mut meshes); g.get(save.garage.own().kind()); commands.insert_resource(g); })
            .add_systems(Update, fleet.run_if(resource_exists::<Fleet>).run_if(in_state(crate::ui::Mode::Playing)))
            .add_systems(PreUpdate, (garage::arrive, garage::dress, garage::warm).chain())
            .add_systems(Update, (seats, controls, crate::traffic::run, crate::water::cars, drive, crate::damage::work).chain().run_if(resource_exists::<Me>).in_set(Driving))
            .add_systems(Update, (stage, garage::beacons).chain().after(People::Move).in_set(People::After));
    }
}
/// Moves all vehicles
#[derive(SystemSet, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Driving;

/// A vehicle of this game's own exactly here: x, z, heading
pub fn put(commands: &mut Commands, town: &Town, numbers: &mut Numbers, kind: u8, colour: u8, plate: u32, at: [f64; 3]) -> (Entity, Ride) { place(commands, town, numbers, (kind, colour, plate, None), at) }
/// One of the player's own, as it left the garage
pub fn put_own(commands: &mut Commands, town: &Town, numbers: &mut Numbers, own: &Own, at: [f64; 3]) -> (Entity, Ride) { place(commands, town, numbers, (own.kind(), OWN_COLOUR, 0, Some(own.style())), at) }
fn place(commands: &mut Commands, town: &Town, numbers: &mut Numbers, (kind, colour, plate, style): (u8, u8, u32, Option<Style>), [x, z, h]: [f64; 3]) -> (Entity, Ride) {
    let mut car = Car::new(&town.city, style.as_ref().map_or(KINDS[kind as usize].spec, |s| style::tuned(KINDS[kind as usize].entry, s)), x, z, h);
    car.ride(false); // a motorcycle waits on its stand
    let number = numbers.next();
    let mut ride = Ride::at(Key { owner: 0, number }, kind, colour, plate, Vec3::from_array(car.origin().map(|v| v as f32)), Quat::from_array(car.q.map(|v| v as f32)));
    ride.style = style;
    let e = show(commands, ride.clone());
    commands.entity(e).insert(Mine::new(number, None, car));
    (e, ride)
}
/// A vehicle that another player's game moves
pub fn remote(commands: &mut Commands, key: Key, v: &VehicleState) -> Entity {
    let mut ride = Ride::at(key, v.model, v.colour, v.plate, v.car.place.into(), Quat::from_array(v.car.turn));
    ride.style = v.style;
    show(commands, ride)
}

/// For trying the game out: every vehicle there is, in rows on the next open ground
#[derive(Resource)]
pub struct Fleet(pub [f64; 2]);
fn fleet(mut commands: Commands, town: Res<Town>, at: Res<Fleet>) {
    commands.remove_resource::<Fleet>();
    let spot = |i: usize, [x, z]: [f64; 2]| [x + (i % 13) as f64 * 5.0 - 30.0, z + (i / 13) as f64 * 14.0 - 21.0];
    let free = |c: [f64; 2]| (0..KINDS.len()).all(|i| { let [x, z] = spot(i, c); town.city.collide(x, z, 3.0, 0.5).is_none() && town.city.collide(x, z + 5.0, 3.0, 0.5).is_none() });
    let Some(c) = (0..6000).map(|n| { let (a, r) = (n as f64 * 2.4, (n as f64).sqrt() * 9.0); [at.0[0] + a.cos() * r, at.0[1] + a.sin() * r] }).find(|c| free(*c)) else { warn!("no room for the fleet"); return };
    info!("the fleet stands at {:.0},{:.0}", c[0], c[1]);
    for i in 0..KINDS.len() {
        let [x, z] = spot(i, c);
        let y = Car::new(&town.city, KINDS[i].spec, x, z, 0.0).origin()[1] as f32;
        show(&mut commands, Ride::at(Key { owner: 99, number: i as u16 }, i as u8, OWN_COLOUR, crate::plate::of_name(&KINDS[i].entry.id), Vec3::new(x as f32, y, z as f32), Quat::IDENTITY));
    }
}

/// Who sits where
fn seats(people: Query<(Entity, &Person, Option<&crate::lan::Guest>, Has<theft::Chauffeur>, Has<Passer>, Has<crate::police::Officer>)>, mut rides: Query<&mut Ride>) {
    for mut r in &mut rides { (r.people, r.at_wheel) = ([None; 4], None); }
    for (e, p, g, drives, walks, officer) in &people {
        // whoever is being dragged out has lost the seat, whoever does it has it once the hands have closed
        if !p.body.in_car() || p.body.mode == Mode::Pulled || p.body.mode == Mode::Pull && !p.body.has_won() { continue; }
        if (drives || walks || officer || g.is_some_and(|g| g.name.is_empty())) && p.body.seat.is_some_and(|s| s.n == 0) { if let Some(Ok(mut r)) = p.body.seat.map(|s| rides.get_mut(s.car)) { r.at_wheel = Some(e); } continue; }
        if let Some(s) = p.body.seat && let Ok(mut r) = rides.get_mut(s.car) && let Some(at) = r.people.get_mut(s.n as usize) { *at = Some(e); }
    }
}

/// Keys, wheel and pedals go to the vehicle that the player drives; all others stand with the handbrake on
fn controls(time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, pads: Query<&Gamepad>, (paused, chart): (Res<Paused>, Res<crate::metro::Chart>), (mut holding, mut held): (ResMut<crate::ui::Holding>, Local<f32>), mut auto: ResMut<Auto>, town: Res<Town>, me: Res<Me>, people: Query<&Person>, mut cars: Query<(Entity, &mut Mine, &Ride, Option<&Robot>)>) {
    let any = |a: KeyCode, b: KeyCode| keys.pressed(a) || keys.pressed(b);
    let mut c = Controls {
        throttle: any(KeyCode::KeyW, KeyCode::ArrowUp) as u8 as f64,
        brake: any(KeyCode::KeyS, KeyCode::ArrowDown) as u8 as f64,
        steer: any(KeyCode::KeyA, KeyCode::ArrowLeft) as i8 as f64 - any(KeyCode::KeyD, KeyCode::ArrowRight) as i8 as f64,
        handbrake: keys.pressed(KeyCode::Space) as u8 as f64,
    };
    let away = paused.0 || chart.open;
    // a bicycle: calmly, with Shift as fast as the legs can, and a trigger does both
    let keyed = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) { c.throttle } else { c.throttle * CALM };
    let mut push = keyed;
    let mut fix = keys.pressed(KeyCode::KeyR);
    let mut horn = keys.pressed(KeyCode::KeyH);
    for p in &pads {
        let pull = |b: GamepadButton| p.get(b).unwrap_or(0.0) as f64;
        c.throttle = c.throttle.max(pull(GamepadButton::RightTrigger2));
        push = push.max(pull(GamepadButton::RightTrigger2));
        c.brake = c.brake.max(pull(GamepadButton::LeftTrigger2));
        let s = p.left_stick().x as f64;
        if s.abs() > 0.08 { c.steer = -s * s.abs(); }
        c.handbrake = c.handbrake.max(p.pressed(GamepadButton::South) as u8 as f64);
        fix |= p.pressed(GamepadButton::DPadDown);
        horn |= p.pressed(GamepadButton::LeftThumb);
    }
    // back to the road only when held, so that a slip costs nothing; with a gun out R loads it
    fix &= me.drives.is_some() && !me.armed && !me.tied && !me.afoot && !me.hold && !me.caught && !away;
    let before = *held;
    *held = if fix { *held + time.delta_secs() } else { 0.0 };
    if fix && before < 0.8 { holding.show("R ni bosib turing: yo‘lga qaytish", *held / 0.8); }
    let fix = before < 0.8 && *held >= 0.8;
    if let Auto(Some(plan), t) = &mut *auto { // the last line that has begun counts
        *t += time.delta_secs();
        if let Some((_, k)) = plan.iter().rev().find(|(at, _)| at <= t) { c = *k; push = k.throttle; }
    }
    if people.get(me.hero).is_ok_and(|p| p.body.spent()) { push = push.min(CALM); }
    for (e, mut m, r, robot) in &mut cars {
        let driven = me.drives == Some(e);
        let v = m.car.speed();
        m.horn = driven && horn && !away && !KINDS[r.kind as usize].entry.rescue(); // there H is the siren (police/mod.rs, medics/mod.rs)
        m.controls = if let (false, Some(robot)) = (driven, robot) { robot.0 } else if !driven { if r.driver().is_some() { PARKED } else { Controls { brake: if v.abs() > 0.5 { 0.4 } else { 0.0 }, ..PARKED } } }
            else if away || me.leaving || me.hold || me.caught { Controls { brake: if v > 0.5 { if me.leaving { 1.0 } else { 0.6 } } else { 0.0 }, throttle: if v < -0.5 && me.leaving { 1.0 } else { 0.0 }, handbrake: (v.abs() < 2.0) as u8 as f64, ..default() } } else if r.pedals().is_some() { Controls { throttle: push, ..c } } else { c };
        if driven && r.pedals().is_some() && let Auto(Some(_), t) = &*auto && *t % 2.0 < time.delta_secs() { info!("{t:.0} s: bicycle at {:.0?}, {:.1} km/h, leaning {:.2}, pushed {:.1}, on wheels {}", m.car.origin(), v * 3.6, m.car.leans(), m.controls.throttle, m.car.grounded); }
        // a car on its roof is set right after a moment
        m.stuck = if m.car.upside_down() { m.stuck + time.delta_secs() } else { 0.0 };
        if driven && fix && !away && !me.caught || m.stuck > 3.0 {
            let (p, h) = (m.car.p, m.car.heading());
            let to = town.city.place_on_road(p[0], p[2]).unwrap_or([p[0], p[2], h]);
            m.car.reset(&town.city, to[0], to[1], to[2], 1e3);
            m.mend |= driven && fix;
            m.stuck = 0.0;
        }
    }
}

/// What a blow between two vehicles needs to know about the other one
struct Body { e: Entity, key: Key, mine: bool, place: Vec3, ahead: DVec3, speed: Vec3, spin: Vec3, mass: f64, round: Circles }

/// Vehicles of this game answer at once and never wait for the network
fn drive(time: Res<Time>, town: Res<Town>, mut net: ResMut<Net>, mut streets: ResMut<crate::traffic::Streets>, mut cars: Query<(Entity, &mut Ride, Option<&mut Mine>, Has<Robot>)>) {
    let (clock, dt) = (time.elapsed_secs_f64(), time.delta_secs_f64());
    let id = net.id();
    let all: Vec<Body> = cars.iter().map(|(e, r, m, _)| Body { e, key: r.key, mine: m.is_some(), place: r.vehicle.place.as_vec3(), ahead: (r.turn * Vec3::Z).as_dvec3(), speed: r.vehicle.speed, spin: r.spin, mass: r.spec().mass, round: r.spec().circles() }).collect();
    let blows: Vec<Bump> = net.client.as_ref().map_or(Vec::new(), Client::bumps);
    // one that still runs on rails becomes a full car first
    for b in &blows { if b.push.iter().all(|v| v.abs() < 90000.0) && let Some(o) = all.iter().find(|o| !o.mine && o.key == Key { owner: id, number: b.car }) { streets.jolts.push((o.e, b.push.into(), b.at.into())); } }
    let mut back: Vec<(Entity, Entity, [f64; 3], Vec3)> = Vec::new(); // blows to other vehicles of this game
    for (e, ride, mine, robot) in &mut cars {
        let Some(mut mine) = mine else { continue };
        // blows that another game has noticed first
        let number = mine.number;
        for b in blows.iter().filter(|b| b.car == number) {
            let seen = all.iter().any(|o| o.key.owner == b.from && !o.mine && mine.touched.get(&o.e).is_some_and(|t| clock - t < 0.15));
            if seen || b.push.iter().any(|v| v.abs() > 90000.0) { continue; }
            let j = b.push.map(f64::from);
            mine.pushed(j, b.at.map(f64::from));
        }
        let halt = if !mine.car.alive { Some(WRECK) } else if mine.halt && robot { Some(Controls { brake: if mine.car.speed() > 0.5 { 1.0 } else { 0.0 }, ..PARKED }) } else { None };
        let Mine { car, controls, crash, still, touched, hits, .. } = &mut *mine;
        // whatever stands with nobody in it sleeps until something touches it
        *still = if ride.driver().is_none() && car.v.iter().chain(&car.w).all(|v| v.abs() < 0.03) { *still + dt as f32 } else { 0.0 };
        if *still < 1.5 { car.step(&town.city, dt, halt.as_ref().unwrap_or(controls)); }

        let round = car.circles();
        let r = round.r;
        for o in &all {
            if o.e == e || o.mine && o.e < e { continue; }
            let (ox, oy, oz) = (o.place.x as f64, o.place.y as f64, o.place.z as f64);
            let me_at = car.origin();
            if (ox - me_at[0]).hypot(oz - me_at[2]) > round.reach + round.mid.abs() + o.round.reach + o.round.mid.abs() + round.r + o.round.r || (oy - me_at[1]).abs() > 1.4 { continue; }
            let mut worst: Option<(f64, [f64; 3], [f64; 3])> = None; // depth, normal, arm
            let fwd = car.dir([0.0, 0.0, 1.0]);
            for a in round.along() { for b in o.round.along() {
                let (dx, dz) = (me_at[0] + fwd[0] * a - ox - o.ahead.x * b, me_at[2] + fwd[2] * a - oz - o.ahead.z * b);
                let d = dx.hypot(dz);
                let depth = r + o.round.r - d;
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
            let push: [f64; 3] = std::array::from_fn(|i| (before[i] - car.v[i]) * car.spec.mass);
            car.unseat(before, hard);
            if o.mine { back.push((o.e, e, push, at)); }
            else if o.key.owner != id && hard > 0.4 && clock - touched.get(&o.e).copied().unwrap_or(-9.0) > 0.12 && let Some(c) = &mut net.client { c.bump(o.key, push.map(|v| v as f32), at.to_array()); }
            touched.insert(o.e, clock);
        }
        touched.retain(|_, t| clock - *t < 1.0);
        for i in car.impacts.drain(..) { crash.push(i.dv as f32); hits.push(i); }
    }
    for (to, from, push, at) in back {
        let Ok((_, _, Some(mut m), _)) = cars.get_mut(to) else { continue };
        m.pushed(push, at.to_array().map(f64::from));
        m.touched.insert(from, clock);
    }
    for (_, mut r, m, robot) in &mut cars {
        let Some(mut m) = m else {
            // the pedals of a bicycle that another game moves
            if let Some(l) = r.pedals() && r.vehicle.speed.length() > 0.7 && r.driver().is_some() { r.crank = (r.crank + r.vehicle.speed.length() / (r.spec().wheel_radius * l.ratio) as f32 * dt as f32) % std::f32::consts::TAU; }
            continue
        };
        m.blow = m.crash.iter().copied().fold(0.0, f32::max);
        let (car, on) = (&m.car, m.car.alive && (robot || r.driver().is_some()));
        r.key = Key { owner: id, number: m.number };
        r.vehicle.place = DVec3::from_array(car.origin());
        r.vehicle.heading = car.heading() as f32;
        r.vehicle.speed = Vec3::from_array(car.v.map(|v| v as f32));
        r.turn = Quat::from_array(car.q.map(|v| v as f32));
        r.settle();
        r.spin = Vec3::from_array(car.w.map(|v| v as f32));
        r.steer = (car.steer_angle / car.spec.steer_lock) as f32;
        r.gas = car.throttle as f32;
        (r.rpm, r.load) = if on { (car.rpm as f32, car.engine_load as f32) } else { (0.0, 0.0) };
        if r.pedals().is_some() { (r.crank, r.rpm, r.load) = (car.crank() as f32, 0.0, if on { car.effort() as f32 } else { 0.0 }); }
        r.braking = on && car.brake > 0.05;
        r.horn = m.horn;
    }
}

impl Ride {
    /// For the other players
    pub fn state(&self) -> CarState { CarState { place: self.vehicle.place.as_vec3().to_array(), turn: self.turn.to_array(), speed: self.vehicle.speed.to_array(), spin: self.spin.to_array(), steer: self.steer * self.spec().steer_lock as f32, rpm: self.rpm, load: self.load, braking: self.braking, horn: self.horn, blink: self.blink, siren: self.siren, wail: self.wail } }
    pub fn told(&self, number: u16, was: Option<Key>) -> VehicleState { VehicleState { number, model: self.kind, colour: self.colour, plate: self.plate, car: self.state(), was, style: self.style } }
}
