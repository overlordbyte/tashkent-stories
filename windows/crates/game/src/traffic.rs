//! The traffic of the street on the stage: vehicles that `shared::traffic` drives, cars parked at the kerb and the lights at junctions, after traffic.js,
//! parked.js and lights.js of the browser game. While all goes well a vehicle runs on rails and costs next to nothing. As soon as one is touched it becomes a
//! full car with the same physics as the player's; its driver brakes, waits a moment and drives on. Over the network each game looks after the streets nearest
//! to its own player, and a vehicle that comes closer to another player changes hands.

use crate::car::{self, KINDS, Mine, Numbers, Robot};
use crate::damage::Damage;
use crate::city::{Eye, Town};
use crate::garage::Garage;
use crate::lan::{Guest, Net, Remote};
use crate::look::{Level, Quality, Solid as Skin, solid};
use crate::pak;
use crate::people::{Person, Ride, body::Mode, crowd::Passer, hero::Me};
use bevy::camera::{primitives::{Frustum, Sphere as Ball}, visibility::VisibilityRange};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use shared::lanes::{Dice, EDGE, Lane, Light, Network, Park, Phase, mix};
use shared::net::Key;
use shared::physics::{Controls, World as _};
use shared::traffic::{Around, Solid, Traffic, Who};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

const REACH: f64 = 230.0;
/// In names of parked cars this stands for the player: they are the same in every game, and nobody's until somebody touches one
pub const KERB: u8 = 250;

/// A vehicle of the street: `driver` is its number in the traffic, 0 when nobody drives it. It comes and goes with the street
#[derive(Component, Debug)]
pub struct Passing { pub driver: u32, pub number: u16, pub was: Option<Key>, rest: f32, calm: f32, /// seconds that the driver has something to say to somebody before driving on
    pub hold: f32 }
impl Passing { pub fn new(driver: u32, number: u16, was: Option<Key>) -> Passing { Passing { driver, number, was, rest: 0.0, calm: 0.0, hold: 0.0 } } }
/// Stands at the kerb, only drawn until something touches it
#[derive(Component)]
pub struct Parked;

/// Taken from the street by the player; it is forgotten once it is empty and far away
#[derive(Component)]
pub struct Borrowed;

#[derive(Resource)]
pub struct Streets { pub traffic: Traffic, stage: HashMap<u32, Entity>, rows: HashMap<usize, Vec<Spot>>, used: HashSet<u32>, look: f32, /// blows to vehicles that have no physics yet: which, N s, where
    pub jolts: Vec<(Entity, Vec3, Vec3)>, /// what other games say was taken from the kerb
    pub taken: HashSet<Key>, pub on: bool, /// bicycles in parks and yards
    yards: Vec<Yard> }
/// Somewhere near `at` waits a bicycle: `free` as for `Spot`
struct Yard { at: [f64; 2], turn: f64, free: Option<Option<[f64; 4]>>, here: Option<Entity>, used: bool }
/// One place at the kerb. `at` is None while it has not been looked at; `free` whether a car can stand there
struct Spot { gid: u32, kind: u8, colour: u8, lane: Arc<Lane>, s: f64, side: f64, turn: f64, at: [f64; 2], free: Option<Option<[f64; 4]>>, here: Option<Entity> }

impl Streets { /// This vehicle on the stage belongs to that driver of the traffic
    pub fn put(&mut self, driver: u32, e: Entity) { self.stage.insert(driver, e); }
    /// Nobody of the traffic drives it any more
    pub fn release(&mut self, driver: u32) { if let Some(d) = self.traffic.find(driver) { d.gone = true; } self.stage.remove(&driver); } }

pub fn most(l: Level) -> usize { match l { Level::Low => 22, Level::Medium => 34, _ => 44 } }

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, open.after(crate::city::start)).add_systems(Startup, lamps_made.after(crate::look::setup)).add_systems(Update, (kerb, posts, shine).chain().in_set(crate::people::People::After));
}

fn lanes(low: [f64; 2], high: [f64; 2]) -> Network {
    let mut net = Network::default();
    let mut squares: Vec<([i32; 2], &str)> = pak::names("nav/").into_iter().filter_map(|n| { let (i, j) = n.strip_prefix("nav/")?.strip_suffix(".json")?.split_once('_')?; Some(([i.parse().ok()?, j.parse().ok()?], n)) }).collect();
    squares.sort_unstable(); // the same numbers for the same roads in every game
    for ([i, j], name) in squares {
        let (x, z) = (i as f64 * 6000.0, j as f64 * 6000.0);
        if x > high[0] || x + 6000.0 < low[0] || z > high[1] || z + 6000.0 < low[1] { continue; }
        if let Err(e) = net.add([i, j], &pak::read(name), low.map(|v| v + 25.0), high.map(|v| v - 25.0)) { error!("the lanes {i} {j} cannot be read: {e}"); }
    }
    net
}
fn open(mut commands: Commands, town: Res<Town>) {
    let net = lanes(town.city.low, town.city.high);
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |t| t.subsec_nanos());
    commands.insert_resource(Streets { traffic: Traffic::new(net, seed), stage: HashMap::new(), rows: HashMap::new(), used: HashSet::new(), look: 0.0, jolts: Vec::new(), taken: HashSet::new(), on: true, yards: yards() });
}

fn body(who: Who, r: &Ride) -> Solid {
    let v = &r.vehicle;
    let s = Solid::car(who, v.place.to_array(), v.heading as f64, [v.size.x as f64, v.size.y as f64, v.mid as f64], [v.speed.x as f64, v.speed.z as f64]);
    if r.rpm > 0.0 && r.driver().is_none() { s.driven() } else { s }
}

/// Drives everybody one step on and settles who is touched, who can go on and who changes hands
pub fn run(mut commands: Commands, (time, games): (Res<Time>, Res<crate::games::Games>), town: Res<Town>, net: Res<Net>, me: Res<Me>, quality: Res<Quality>, mut streets: ResMut<Streets>, mut garage: ResMut<Garage>, mut numbers: ResMut<Numbers>, camera: Query<&Frustum, With<Camera3d>>,
    people: Query<(Entity, &Person, Option<&Guest>, Option<&Passer>)>, mut cars: Query<(Entity, &mut Ride, Option<&mut Passing>, Option<&Mine>, Option<&mut Robot>, Has<Remote>, Has<Parked>, &Damage)>) {
    let s = &mut *streets;
    let jolts = std::mem::take(&mut s.jolts);
    let (dt, id) = (time.delta_secs(), net.id());
    let Ok((_, hero, ..)) = people.get(me.hero) else { return };
    let Ok(frustum) = camera.single() else { return };
    let centre = hero.body.place;
    let players: Vec<[f64; 2]> = people.iter().filter(|p| p.2.is_some_and(|g| !g.name.is_empty())).map(|p| [p.1.body.place.x, p.1.body.place.z]).collect();

    // somebody is about to get in or drag the driver out: these stay where they are, and the player's own choice comes over from another game
    let wanted: HashSet<Entity> = people.iter().filter(|p| matches!(p.1.body.mode, Mode::ToCar | Mode::Pull)).filter_map(|p| p.1.body.seat).map(|s| s.car).collect();
    let chosen = hero.body.seat.filter(|s| s.n == 0 && matches!(hero.body.mode, Mode::ToCar | Mode::Pull)).map(|s| s.car);

    // ---------- what is loose, and what drivers must look out for
    let mut others: Vec<Solid> = Vec::new();
    let mut guests = 0;
    let movers: Vec<(Entity, Vec3, Vec3, shared::physics::Circles, f32)> = cars.iter().filter(|c| c.3.is_some()).map(|(e, r, ..)| (e, r.vehicle.place.as_vec3(), r.vehicle.speed, r.spec().circles(), r.vehicle.heading)).collect();
    for (e, mut ride, passing, mine, robot, remote, parked, damage) in &mut cars {
        let Some(mut p) = passing else {
            if remote && ride.rpm > 0.0 && ride.driver().is_none() && ride.vehicle.place.distance(centre) < REACH { guests += 1; }
            others.push(body(Who::Other(e.to_bits()), &ride));
            // somebody's car touches a parked one
            if parked && (jolts.iter().any(|j| j.0 == e) || touched(e, &ride, &movers, dt)) { let Some(spot) = s.rows.values_mut().flatten().find(|q| q.here == Some(e)) else { continue }; spot.here = None; s.used.insert(spot.gid); wake(&mut commands, &town, e, &ride, Passing::new(0, numbers.next(), Some(ride.key)), &jolts); }
            continue;
        };
        if ride.driver().is_some() { // a person took it: from now on it is a vehicle like the player's own
            if let Some(d) = s.traffic.find(p.driver) { d.gone = true; }
            s.stage.remove(&p.driver);
            commands.entity(e).remove::<(Passing, Robot)>().insert(Borrowed);
            ride.blink = 0;
            continue;
        }
        let Some(d) = s.traffic.find(p.driver) else {
            others.push(body(Who::Other(e.to_bits()), &ride));
            if ride.vehicle.place.distance(centre) > 120.0 && !frustum.intersects_sphere(&Ball { center: ride.vehicle.place.as_vec3().into(), radius: 4.0 }, false) { commands.entity(e).despawn(); }
            continue;
        };
        if d.rails {
            if wanted.contains(&e) || p.hold > 0.0 { d.wait(0.5); }
            p.hold = (p.hold - dt).max(0.0);
            if !jolts.iter().any(|j| j.0 == e) && !touched(e, &ride, &movers, dt) { continue; }
            d.rails = false;
            (p.rest, p.calm) = (0.0, 0.0);
            debug!("{} {} was touched", KINDS[ride.kind as usize].entry.id, d.id);
            let (number, was) = (p.number, p.was);
            commands.entity(e).insert((loose(number, &town, e, &ride, was, &jolts), Robot(Controls { throttle: 0.0, brake: 0.3, steer: 0.0, handbrake: 0.0 })));
            continue;
        }
        // loose: the driver brakes, looks around and drives on
        let v = &ride.vehicle;
        let speed = v.speed.dot(ride.turn * Vec3::Z);
        d.moved(v.place.to_array(), v.heading as f64, speed as f64);
        let struck = mine.is_some_and(Mine::struck);
        p.calm = if struck { 0.0 } else { p.calm + dt };
        let hit = struck || p.rest > 0.0;
        if hit { p.rest += dt; }
        if let Some(mut r) = robot { r.0 = Controls { throttle: 0.0, brake: if !hit { 0.0 } else if speed > 0.4 { 0.9 } else { 0.0 }, steer: 0.0, handbrake: if hit && speed.abs() < 1.0 { 1.0 } else { 0.0 } }; }
        let (id, stands) = (d.id, v.speed.length() < 0.3 && ride.turn.mul_vec3(Vec3::Y).y > 0.8);
        if !damage.fit() { d.stalled = true; }
        ride.blink = if hit || d.stalled { 3 } else { 0 };
        p.hold = (p.hold - dt).max(0.0);
        if !d.stalled && p.hold <= 0.0 && !wanted.contains(&e) && (!hit && p.calm > 0.3 || stands && p.rest > 2.0 && p.calm > 1.5) && !touched(e, &ride, &movers, dt) {
            if s.traffic.rejoin(id) { debug!("{id} drives on after {:.1} s", p.rest); commands.entity(e).remove::<(Mine, Robot)>(); } else { p.rest = 0.5; }
        }
    }
    for (e, p, _, w) in &people {
        let b = &p.body;
        if b.in_car() { continue; }
        let s = Solid::person(Who::Other(e.to_bits()), b.place.to_array(), b.heading as f64, b.velocity.with_y(0.0).length() as f64);
        others.push(if w.is_some_and(|w| w.waits) { s.waiting() } else { s });
    }

    // ---------- one step
    let closest = |x: f64, z: f64| { let own = (x - centre.x).hypot(z - centre.z); players.iter().all(|p| (x - p[0]).hypot(z - p[1]) >= own) };
    let sirens: Vec<[f64; 3]> = cars.iter().filter(|c| c.1.wail && c.1.rpm > 0.0).map(|c| [c.1.vehicle.place.x, c.1.vehicle.place.z, c.1.vehicle.heading as f64]).collect();
    let garage = RefCell::new(&mut *garage);
    s.traffic.clock = net.clock().unwrap_or(time.elapsed_secs_f64());
    // down in the metro the street need not be busy; it fills again on the way up
    let quiet = games.rules().is_some_and(|r| !r.traffic);
    if quiet { for d in &mut s.traffic.drivers { d.gone = true; } }
    let count = if s.on && !quiet && centre.y > crate::metro::DEEP { most(quality.0).saturating_sub(guests) } else { 0 };
    s.traffic.step(dt as f64, &Around {
        centre: [centre.x, centre.z], city: &town.city, count, reach: REACH, others: &others, sirens: &sirens,
        ready: &|k| garage.borrow_mut().get(k as u8).is_some(), mine: &closest,
        sees: &|p, r| frustum.intersects_sphere(&Ball { center: Vec3::from_array(p.map(|v| v as f32)).into(), radius: r as f32 }, false),
    });

    // ---------- the stage follows
    let mut dice = crate::people::Dice::new((s.traffic.roll() * 4e9) as u32);
    for d in &s.traffic.drivers {
        let Some(&e) = s.stage.get(&d.id) else {
            if d.gone { continue; }
            let number = numbers.next();
            let mut r = Ride::at(Key { owner: id, number }, d.kind, car::paint_of(d.kind, &mut dice), mix(number as u32, d.id ^ time.elapsed().subsec_nanos()), Vec3::ZERO, Quat::IDENTITY);
            place(&mut r, d, &town, 0.0, id, number);
            let e = car::show(&mut commands, r);
            commands.entity(e).insert(Passing::new(d.id, number, None));
            s.stage.insert(d.id, e);
            continue;
        };
        if d.gone { s.stage.remove(&d.id); if cars.get(e).is_ok_and(|c| c.2.is_some()) { commands.entity(e).despawn(); } continue; }
        if !d.rails { continue; }
        if let Ok((_, mut r, Some(p), ..)) = cars.get_mut(e) { place(&mut r, d, &town, dt, id, p.number); }
    }
    let lost: Vec<u32> = s.stage.iter().filter(|(_, e)| !cars.get(**e).is_ok_and(|c| c.2.is_some())).map(|(d, _)| *d).collect();
    for d in lost { if let Ok((_, r, ..)) = cars.get(s.stage[&d]) && r.key.owner == id { continue; } // was made in this step or belongs to another player now
        if cars.get(s.stage[&d]).is_ok() { s.stage.remove(&d); if let Some(d) = s.traffic.find(d) { d.gone = true; } } }

    // ---------- vehicles of other games that are nearer to this player
    if players.is_empty() { return; }
    for (e, mut r, passing, _, _, remote, _, damage) in &mut cars {
        if !remote || passing.is_some() || r.rpm <= 0.0 || KINDS[r.kind as usize].entry.police() || r.siren || r.driver().is_some() || !damage.fit() { continue; }
        let at = r.vehicle.place;
        let own = at.distance(centre);
        // clearly nearer, so that a vehicle between two players does not go to and fro
        if chosen != Some(e) && (own > 200.0 || !players.iter().all(|p| (at.x - p[0]).hypot(at.z - p[1]) > own + 25.0)) { continue; }
        let speed = r.vehicle.speed.dot(r.turn * Vec3::Z).max(0.0) as f64;
        let Some(d) = s.traffic.adopt(r.kind, at.to_array(), r.vehicle.heading as f64, speed) else { continue };
        let (number, was) = (numbers.next(), Some(r.key));
        r.key = Key { owner: id, number };
        debug!("vehicle {:?} is driven here now", was);
        commands.entity(e).remove::<Remote>().insert(Passing::new(d, number, was));
        s.stage.insert(d, e);
    }
}

/// The full car that takes over from one on rails or at the kerb, with the blows it got
fn loose(number: u16, town: &Town, e: Entity, r: &Ride, was: Option<Key>, jolts: &[(Entity, Vec3, Vec3)]) -> Mine {
    let mut m = Mine::from_ride(number, town, r).instead_of(was);
    for (_, push, at) in jolts.iter().filter(|j| j.0 == e) { m.jolt(*push, *at); }
    m
}
fn wake(commands: &mut Commands, town: &Town, e: Entity, r: &Ride, p: Passing, jolts: &[(Entity, Vec3, Vec3)]) {
    debug!("parked {} was touched", KINDS[r.kind as usize].entry.id);
    let mine = loose(p.number, town, e, r, p.was, jolts);
    commands.entity(e).remove::<Parked>().insert((mine, p));
}

/// Whether a vehicle with full physics is about to touch this one
fn touched(e: Entity, r: &Ride, movers: &[(Entity, Vec3, Vec3, shared::physics::Circles, f32)], dt: f32) -> bool {
    let (at, round) = (r.vehicle.place.as_vec3(), r.spec().circles());
    let ways = |h: f32| Vec3::new(h.sin(), 0.0, h.cos());
    movers.iter().any(|(o, place, speed, circles, heading)| {
        if *o == e || (at.y - place.y).abs() > 1.4 { return false; }
        let (near, ahead) = ((circles.r + round.r) as f32 + 0.04, dt.max(0.008) * 1.5);
        let way = (*speed - r.vehicle.speed).xz();
        if at.distance(*place) > near + way.length() * ahead + (circles.reach + round.reach + circles.mid.abs() + round.mid.abs()) as f32 { return false; }
        circles.along().any(|a| round.along().any(|b| {
            let p = (*place + ways(*heading) * a as f32 - at - ways(r.vehicle.heading) * b as f32).xz();
            let t = (-p.dot(way) / way.length_squared().max(1e-6)).clamp(0.0, ahead); // when they are closest
            (p + way * t).length() < near
        }))
    })
}

/// A vehicle on rails as everybody else sees it, with a body that nods and leans a little
fn place(r: &mut Ride, d: &shared::traffic::Driver, town: &Town, dt: f32, id: u8, number: u16) {
    let [x, y, z] = d.place();
    let y = town.city.height_at(x, z, y + 0.6);
    let big = r.vehicle.size.y > 6.0;
    let (soft, heading, speed) = (if big { 0.006 } else { 0.011 }, d.heading as f32, d.speed as f32);
    let (pitch, lean) = ((-d.accel as f32 * soft).clamp(-0.05, 0.07), (speed * d.spin as f32 * soft).clamp(-0.07, 0.07));
    let k = (dt * 5.0).min(1.0);
    let level = Quat::from_rotation_y(heading) * Quat::from_rotation_x(-d.slope() as f32);
    let was = (level.inverse() * r.turn).to_scaled_axis();
    let sway = if dt > 0.0 && was.length() < 0.3 { Vec3::new(was.x + (pitch - was.x) * k, 0.0, was.z + (lean - was.z) * k) } else { Vec3::ZERO };
    r.key = Key { owner: id, number };
    r.vehicle.place = bevy::math::DVec3::new(x, y, z);
    r.vehicle.heading = heading;
    r.vehicle.speed = level * Vec3::Z * speed;
    r.turn = level * Quat::from_scaled_axis(sway);
    r.spin = Vec3::Y * d.spin as f32;
    r.steer = d.wheel as f32 / r.spec().steer_lock as f32;
    let c = r.spec();
    let pull = d.accel > 0.3;
    // which gear a calm driver would have in, and how fast the engine turns in it
    let share = if speed < 5.0 { speed / 5.0 } else if speed < 11.0 { (speed - 2.0) / 9.0 } else { ((speed - 5.0) / 15.0).min(1.0) };
    let (idle, most) = (c.idle.max(600.0) as f32, c.redline.max(3000.0) as f32 * 0.45);
    let rpm = idle + (most - idle) * share + if pull { most * 0.14 } else { 0.0 };
    r.rpm = if d.stalled { 0.0 } else if dt > 0.0 && r.rpm > 0.0 { r.rpm + (rpm - r.rpm) * (dt * 6.0).min(1.0) } else { rpm };
    let load = if d.stalled { 0.0 } else if pull { 0.45 } else { 0.1 };
    r.load += (load - r.load) * (dt * 8.0).min(1.0);
    r.gas = r.load;
    (r.braking, r.horn, r.blink) = (d.braking(), d.honk > 0.0, match d.blink { -1 => 1, 1 => 2, _ => 0 });
}

// ---------- parked cars

const SEE: f64 = 180.0;
/// Few kinds, how common they are, and their colours
const KINDS_AT_KERB: [(&str, f64); 5] = [("cobalt", 31.0), ("nexia", 34.0), ("navroz", 16.0), ("sarbon", 14.0), ("tico", 5.0)];
pub const PAINT: [(u32, f64); 8] = [(0xe9e9e6, 40.0), (0xdcdcd8, 25.0), (0x16181b, 12.0), (0x8f9396, 9.0), (0xc0c4c6, 7.0), (0x27405c, 3.0), (0x6d1c1e, 2.0), (0x3c4f42, 2.0)];

fn pick(r: f64, w: impl Iterator<Item = f64> + Clone) -> usize { let mut r = r * w.clone().sum::<f64>(); w.into_iter().position(|w| { r -= w; r <= 0.0 }).unwrap_or(0) }

/// Every place along one side of a street, before looking at what stands there. The same dice as in the browser game, so the same cars
fn row(net: &mut Network, e: usize, dir: i8) -> Vec<Spot> {
    let kind = net.parking(e, dir);
    if kind == Park::None { return Vec::new(); }
    let id = net.edges[e].id;
    let l = net.lane(e, dir, usize::MAX);
    let mut dice = Dice::new(mix(id, (dir as i32 + 2) as u32));
    const GAP: f64 = 24.0;
    let (mut out, mut s, mut k, mut gap) = (Vec::new(), GAP + dice.roll() * 3.0, 0, 0);
    while s < l.line.length - GAP {
        let which = car::kind(KINDS_AT_KERB[pick(dice.roll(), KINDS_AT_KERB.iter().map(|k| k.1))].0);
        let len = KINDS[which as usize].spec.length;
        let r: [f64; 5] = std::array::from_fn(|_| dice.roll());
        let id_here = mix(mix(id, (dir as i32 + 7) as u32), k + 1).max(1);
        let bike = id_here % 12 == 5; // one place in twelve holds a motorcycle; the dice of the cars stay as they were
        k += 1;
        if gap > 0 { gap -= 1; } else if r[0] < if kind == Park::Full { 0.1 } else { 0.4 } { gap = if kind == Park::Full { (r[1] * 2.0) as i32 } else { 1 + (r[1] * 4.0) as i32 }; }
        else if !l.bus.iter().any(|b| s > b - 22.0 && s < b + 14.0) {
            let at = l.line.at(s + len / 2.0);
            out.push(Spot { gid: id_here, kind: if bike { car::kind("jawa") } else { which }, colour: if bike { car::OWN_COLOUR } else { car::shade(PAINT[pick(r[4], PAINT.iter().map(|p| p.1))].0) }, lane: l.clone(), s: s + len / 2.0, side: (r[2] - 0.5) * 0.18, turn: (r[3] - 0.5) * 0.05, at: [at.x, at.z], free: None, here: None });
        }
        s += len + 1.35 + r[1];
    }
    out
}
/// Only beside houses, and never in a wall, a tree, a side street or on a bridge: x, height, z, heading
fn look(net: &Network, city: &shared::city::City, p: &Spot) -> Option<[f64; 4]> {
    use shared::physics::World as _;
    let (o, half) = (p.lane.line.at(p.s), KINDS[p.kind as usize].spec.length / 2.0);
    let (rx, rz, q) = (-o.dz, o.dx, EDGE - 0.2 + p.side);
    let (x, z) = (o.x + rx * q, o.z + rz * q);
    let y = city.height_at(x, z, 1.0);
    if y.abs() > 0.15 || [-half + 0.6, 0.0, half - 0.6].iter().any(|d| city.collide(x + o.dx * d, z + o.dz * d, 0.75, 0.0).is_some()) { return None; }
    for e in net.around(x, z, 14.0).filter(|e| *e != p.lane.edge) {
        let e = &net.edges[e];
        for w in e.points.windows(2) {
            let (dx, dz) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let u = (((x - w[0][0]) * dx + (z - w[0][1]) * dz) / (dx * dx + dz * dz).max(1e-9)).clamp(0.0, 1.0);
            if (x - w[0][0] - dx * u).hypot(z - w[0][1] - dz * u) < e.width / 2.0 + half + 1.5 { return None; }
        }
    }
    (1..12).any(|i| { let d = i as f64 * 4.0; city.collide(x + rx * d, z + rz * d, 2.2, 0.5).is_some() }).then_some([x, y, z, o.dx.atan2(o.dz) + p.turn])
}

/// The places of velo.json, which the browser game has too
fn yards() -> Vec<Yard> {
    let all: Vec<[f64; 2]> = serde_json::from_str(include_str!("../../shared/src/velo.json")).expect("velo.json");
    all.into_iter().enumerate().map(|(i, at)| Yard { at, turn: i as f64 * 2.4 % std::f64::consts::TAU, free: None, here: None, used: false }).collect()
}
/// The first free spot around a place, wherever people walk: off the road, out of the water, clear of walls and trees
fn yard(city: &shared::city::City, at: [f64; 2], turn: f64) -> Option<[f64; 4]> {
    use shared::physics::World as _;
    (0..20).flat_map(|k| { let (r, n) = (k as f64 * 2.2, ((k as f64 * 3.5) as i32).max(1)); (0..n).map(move |i| { let a = turn + i as f64 * std::f64::consts::TAU / n as f64; [at[0] + a.sin() * r, at[1] + a.cos() * r] }) }).find_map(|[x, z]| {
        let y = city.height_at(x, z, 1.0);
        let road = city.road_at(x, z, y).is_some_and(|(r, d)| d < r.width as f64 / 2.0 + 1.2);
        (y.abs() < 0.6 && !road && city.depth_at(x, z, y) <= 0.0 && city.collide(x, z, 1.3, y).is_none()).then(|| {
            // the way ahead is free, if there is any
            let open = |h: &f64| [2.0, 4.0, 6.0, 8.0].iter().all(|d| city.collide(x + h.sin() * d, z + h.cos() * d, 0.7, y).is_none());
            [x, y, z, (0..8).map(|j| turn + j as f64 * 0.785).find(open).unwrap_or(turn)]
        })
    })
}
/// Bicycles come and go like the cars at the kerb
fn wheels(commands: &mut Commands, city: &shared::city::City, garage: &mut Garage, s: &mut Streets, x: f64, z: f64, parked: &Query<Entity, With<Parked>>) {
    const PAINTS: [u8; 6] = [7, 3, 4, 6, 5, 2]; // of `car::COLOURS`
    let kind = car::kind("chigirtka");
    for (i, p) in s.yards.iter_mut().enumerate() {
        let d = (p.at[0] - x).hypot(p.at[1] - z);
        let key = Key { owner: KERB, number: 0xE000 + i as u16 };
        if d > SEE + 60.0 { if let Some(e) = p.here.take() { commands.entity(e).try_despawn(); } p.used = false; continue; }
        if let Some(e) = p.here { if !parked.contains(e) { (p.here, p.used) = (None, true); } else if s.taken.contains(&key) { commands.entity(e).despawn(); p.here = None; } continue; }
        if p.used || d > SEE || s.taken.contains(&key) { continue; }
        let Yard { at, turn, .. } = *p;
        let Some([x, y, z, h]) = *p.free.get_or_insert_with(|| yard(city, at, turn)) else { continue };
        garage.get(kind);
        let mut r = Ride::at(key, kind, PAINTS[i * 5 % 6], i as u32, Vec3::new(x as f32, y as f32, z as f32), Quat::from_rotation_y(h as f32) * Quat::from_rotation_z(-0.17));
        r.steer = 0.3;
        debug!("a bicycle waits at {x:.0}, {z:.0}");
        let e = car::show(commands, r);
        commands.entity(e).insert(Parked);
        p.here = Some(e);
    }
}

fn kerb(mut commands: Commands, time: Res<Time>, town: Res<Town>, me: Option<Res<Me>>, eye: Res<Eye>, quality: Res<Quality>, mut streets: ResMut<Streets>, mut garage: ResMut<Garage>, parked: Query<Entity, With<Parked>>, passing: Query<Entity, With<Passing>>, borrowed: Query<(Entity, &Ride), (With<Borrowed>, With<Mine>)>) {
    let s = &mut *streets;
    if me.is_none() || !s.on {
        for e in parked.iter().chain(&passing) { commands.entity(e).despawn(); }
        (s.rows, s.used, s.stage) = default();
        for y in &mut s.yards { (y.here, y.used) = (None, false); }
        s.traffic.clear();
        return;
    }
    s.look -= time.delta_secs();
    if s.look > 0.0 { return; }
    s.look = 0.2;
    for (e, r) in &borrowed { if r.people.iter().all(Option::is_none) && r.vehicle.place.as_vec3().distance(eye.0) > 260.0 { commands.entity(e).despawn(); } }
    let (x, z) = (eye.0.x as f64, eye.0.z as f64);
    wheels(&mut commands, &town.city, &mut garage, s, x, z, &parked);
    let Streets { traffic, rows, used, taken, .. } = s;
    let net = &mut traffic.net;
    for e in net.around(x, z, SEE).collect::<Vec<_>>() { if !rows.contains_key(&e) { let mut all = row(net, e, 1); if !net.edges[e].one_way { all.extend(row(net, e, -1)); } rows.insert(e, all); } }
    rows.retain(|e, all| {
        let b = &net.edges[*e];
        let far = (b.low[0] - x).max(0.0).max(x - b.high[0]).hypot((b.low[1] - z).max(0.0).max(z - b.high[1]));
        if far < SEE + 60.0 { return true; }
        for p in all { if let Some(e) = p.here { commands.entity(e).try_despawn(); } used.remove(&p.gid); }
        false
    });
    let net = &traffic.net;
    let mut near: Vec<(f64, &mut Spot)> = rows.values_mut().flatten().map(|p| ((p.at[0] - x).hypot(p.at[1] - z), p)).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let most = match quality.0 { Level::Low => 24, _ => 40 };
    let (mut n, mut looked) = (0, 0);
    for (d, p) in near {
        let key = Key { owner: KERB, number: (p.gid ^ (p.gid >> 16)) as u16 };
        if used.contains(&p.gid) || taken.contains(&key) { used.insert(p.gid); if let Some(e) = p.here.take() && parked.contains(e) { commands.entity(e).despawn(); } continue; }
        if d > SEE || n >= most { if let Some(e) = p.here.take() { commands.entity(e).try_despawn(); } continue; }
        if p.free.is_none() { if looked > 24 { continue; } looked += 1; p.free = Some(look(net, &town.city, p)); }
        let Some(Some([x, y, z, h])) = p.free else { continue };
        n += 1;
        if let Some(e) = p.here { if parked.contains(e) { continue; } used.insert(p.gid); p.here = None; continue; } // somebody got in
        garage.get(p.kind);
        let mut r = Ride::at(key, p.kind, p.colour, p.gid, Vec3::new(x as f32, y as f32, z as f32), Quat::from_rotation_y(h as f32) * Quat::from_rotation_z(if KINDS[p.kind as usize].cabin.bike.is_some() { -0.17 } else { 0.0 })); // a motorcycle leans on its stand
        r.steer = ((p.gid >> 4) % 7) as f32 * 0.08 - 0.24;
        if r.cabin.bike.is_some() { debug!("a motorcycle waits at {x:.0}, {z:.0}"); }
        let e = car::show(&mut commands, r);
        commands.entity(e).insert(Parked);
        p.here = Some(e);
    }
}

// ---------- traffic lights

/// Metres at which poles, and the painted lines before them, are drawn
const POSTS: f32 = 330.0;
#[derive(Resource)]
struct Posts { poles: [Handle<Mesh>; 2], pole: Handle<Skin>, lamps: [Handle<Mesh>; 3], glow: [Handle<Skin>; 3], bar: Handle<Mesh>, paint: Handle<Skin>, at: Vec3, here: HashMap<(usize, i8, usize), Vec<Entity>>, /// their numbers among the posts of the city
    planted: HashMap<(usize, i8, usize), u32> }
#[derive(Component)]
pub struct Head { light: Light, group: usize, shows: usize }

/// Built facing +Z, towards the drivers; the arm reaches over the road, to +X, as the pole stands on the drivers' right
fn lamps_made(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut store: ResMut<Assets<Skin>>) {
    let tint = |m: Mesh, c: [f32; 3]| { let n = m.count_vertices(); m.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[c[0], c[1], c[2], 1.0]; n]) };
    let (grey, black) = ([0.205, 0.240, 0.263], [0.012, 0.016, 0.019]);
    let cube = |x: f32, y: f32, z: f32, s: [f32; 3], c| tint(Mesh::from(Cuboid::new(s[0], s[1], s[2])).translated_by(Vec3::new(x, y, z)), c);
    let rod = |r: f32, h: f32| tint(Mesh::from(ConicalFrustum { radius_top: r * 0.75, radius_bottom: r, height: h }.mesh().resolution(12)).translated_by(Vec3::Y * h / 2.0), grey);
    let head = |m: &mut Mesh, x: f32, y: f32| {
        m.merge(&cube(x, y, 0.16, [0.34, 1.02, 0.2], black)).unwrap();
        for d in [0.31, 0.0, -0.31] {
            m.merge(&cube(x, y + d + 0.14, 0.33, [0.27, 0.03, 0.16], black)).unwrap();
            m.merge(&tint(Mesh::from(Circle::new(0.115).mesh().resolution(18)).translated_by(Vec3::new(x, y + d, 0.265)), [0.02, 0.02, 0.02])).unwrap();
        }
    };
    let mut small = rod(0.08, 3.6);
    head(&mut small, 0.0, 3.0);
    let mut tall = rod(0.12, 6.4);
    tall.merge(&cube(2.6, 6.1, 0.0, [5.3, 0.1, 0.1], grey)).unwrap();
    head(&mut tall, 0.0, 3.0);
    head(&mut tall, 4.7, 5.9);
    let lamps = [0.31, 0.0, -0.31].map(|y| meshes.add(Mesh::from(Circle::new(0.115).mesh().resolution(18)).translated_by(Vec3::new(0.0, y, 0.275))));
    let glow = [[4.2, 0.12, 0.05], [4.0, 1.7, 0.06], [0.06, 3.6, 0.8]].map(|c| store.add(solid(StandardMaterial { base_color: Color::linear_rgb(c[0] * 0.2, c[1] * 0.2, c[2] * 0.2), emissive: LinearRgba::rgb(c[0], c[1], c[2]), ..default() })));
    commands.insert_resource(Posts {
        poles: [meshes.add(small), meshes.add(tall)], pole: store.add(solid(StandardMaterial { perceptual_roughness: 0.55, metallic: 0.2, ..default() })), lamps, glow,
        bar: meshes.add(Plane3d::default().mesh().size(1.0, 1.0)), paint: store.add(solid(StandardMaterial { base_color: Color::srgb_u8(0xe9, 0xe6, 0xde), perceptual_roughness: 0.9, ..default() })),
        at: Vec3::splat(1e9), here: HashMap::new(), planted: HashMap::new(),
    });
}

fn posts(mut commands: Commands, eye: Res<Eye>, mut streets: ResMut<Streets>, mut posts: ResMut<Posts>, mut town: ResMut<Town>) {
    let posts = &mut *posts;
    if eye.0.distance(posts.at) < 40.0 { return; }
    posts.at = eye.0;
    let (x, z) = (eye.0.x as f64, eye.0.z as f64);
    let net = &mut streets.traffic.net;
    let mut want = HashSet::new();
    for e in net.around(x, z, POSTS as f64).collect::<Vec<_>>() {
        for dir in [1, -1] {
            if dir < 0 && net.edges[e].one_way { continue; }
            let l = net.lane(e, dir, usize::MAX);
            for (k, q) in l.stops.iter().enumerate() {
                if q.s <= 0.0 || q.s > l.line.length { continue; }
                let o = l.line.at(q.s);
                if (o.x - x).hypot(o.z - z) > POSTS as f64 { continue; }
                want.insert((e, dir, k));
                if posts.here.contains_key(&(e, dir, k)) { continue; }
                let span = net.edges[e].span;
                let edge = span.r - net.offset(e, l.n - 1) + 0.75;
                let big = l.n > 1 && l.width > 8.0;
                let right = [-o.dz, o.dx];
                let spot = |r: f64, up: f64, on: f64| Vec3::new((o.x + right[0] * r + o.dx * on) as f32, (o.h + up) as f32, (o.z + right[1] * r + o.dz * on) as f32);
                let turn = Quat::from_rotation_y((-o.dx).atan2(-o.dz) as f32);
                let at = Transform::from_translation(spot(edge, 0.0, 0.8)).with_rotation(turn);
                let id = *posts.planted.entry((e, dir, k)).or_insert_with(|| town.city.plant(&[crate::posts::light(at.translation, big)]));
                let far = |m: f32| VisibilityRange::abrupt(0.0, m);
                let up = if town.city.stands(id) { Visibility::Inherited } else { Visibility::Hidden };
                let mut made = vec![commands.spawn((crate::posts::Lights(id), up, Mesh3d(posts.poles[big as usize].clone()), MeshMaterial3d(posts.pole.clone()), at, far(260.0))).id()];
                for (ax, y) in [(0.0, 3.0), (4.7, 5.9)].into_iter().take(1 + big as usize) {
                    made.push(commands.spawn((crate::posts::Lights(id), up, Head { light: q.light, group: q.group, shows: 9 }, Mesh3d(posts.lamps[0].clone()), MeshMaterial3d(posts.glow[0].clone()), at * Transform::from_xyz(ax, y, 0.0), NotShadowCaster, far(POSTS))).id());
                }
                let wide = span.all - if l.one_way { 0.8 } else { 0.4 };
                made.push(commands.spawn((Mesh3d(posts.bar.clone()), MeshMaterial3d(posts.paint.clone()), Transform::from_translation(spot(edge - 0.75 - span.all / 2.0, 0.018, 0.0)).with_rotation(turn).with_scale(Vec3::new(wide as f32, 1.0, 0.4)), NotShadowCaster, far(140.0))).id());
                posts.here.insert((e, dir, k), made);
            }
        }
    }
    posts.here.retain(|k, all| { let stay = want.contains(k); if !stay { for e in all { commands.entity(*e).despawn(); } } stay });
}

fn shine(streets: Res<Streets>, posts: Res<Posts>, mut heads: Query<(&mut Head, &mut Mesh3d, &mut MeshMaterial3d<Skin>)>) {
    for (mut h, mut mesh, mut skin) in &mut heads {
        let now = match h.light.phase(streets.traffic.clock, h.group) { Phase::Red => 0, Phase::Yellow => 1, Phase::Green => 2 };
        if h.shows != now { h.shows = now; mesh.0 = posts.lamps[now].clone(); skin.0 = posts.glow[now].clone(); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Motorcycles stand at the kerb among the cars, one of them not far from where everybody starts
    #[test]
    fn motorcycles_wait_at_the_kerb() {
        let (city, ..) = crate::city::ground();
        let mut net = lanes(city.low, city.high);
        let (mut cars, mut bikes) = (0, Vec::new());
        for e in net.around(8.8, 129.4, 1500.0).collect::<Vec<_>>() {
            for dir in [1, -1] { for p in row(&mut net, e, dir) {
                if look(&net, &city, &p).is_none() { continue; }
                if KINDS[p.kind as usize].cabin.bike.is_some() { bikes.push(((p.at[0] - 8.8).hypot(p.at[1] - 129.4), p.at, p.gid % 12)); } else { cars += 1; }
            } }
        }
        bikes.sort_by(|a, b| a.0.total_cmp(&b.0));
        println!("{cars} cars, {} motorcycles, the nearest {:.0?}", bikes.len(), &bikes[..bikes.len().min(6)]);
        assert!(bikes.len() * 30 > cars && bikes.len() * 6 < cars && bikes[0].0 < 400.0);
    }
    /// Nearly every place of the list has room for a bicycle, the first one close to where the game starts
    #[test]
    fn bicycles_wait_in_parks_and_yards() {
        let (city, ..) = crate::city::ground();
        let all: Vec<_> = yards().iter().map(|p| yard(&city, p.at, p.turn)).collect();
        let n = all.iter().flatten().count();
        println!("{n} of {}, the first at {:.1?}", all.len(), all[0]);
        assert!(all.len() > 200 && n * 10 > all.len() * 9 && all[0].is_some());
    }
}
