//! Boats, helicopters and planes: three pads with a helicopter each, two jetties with a motor boat, two runways with a propeller plane. F gets in and out, anybody may take them.
//!
//! How they move is `shared/src/craft.rs`, how they look `model.rs`, where they wait `places.rs`, what is heard `sound.rs`. The pilot's body is in `Mode::Craft` (`people/swim.rs`) and gets its seat
//! from here every picture. What is left in the air falls; what is broken stands at its place again after a while, and a plane that was left far away too.
//!
//! Between computers a craft travels as a vehicle of a `model` that no car has (from `MODEL` on), so that the messages stay as they are: `told` and `hear`.

pub mod model;
pub mod places;
mod sound;

use crate::arms::fx::Fx;
use crate::arms::trace::child;
use crate::atlas::{Pin, icons::Icon};
use crate::car::Paused;
use crate::city::{Eye, Town};
use crate::damage::{Bang, Noises};
use crate::day::Day;
use crate::lan::Net;
use crate::look::{Solid, solid};
use crate::people::{People, Person, body::{Body, Mode as Does}, hero::Me};
use crate::ui::{Edge, Face, Mode, PILL, SOFT, Settings, font};
use crate::view::{Chase, Chased};
use crate::water::{Ear, Splashes};
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::light::NotShadowCaster;
use bevy::math::DVec3;
use bevy::prelude::*;
use shared::craft::{Boat, Heli, Knock, Plane, Snag, Stick};
use shared::net::{CarState, VehicleState};
use shared::physics::World as _;
use std::f32::consts::{PI, TAU};
use std::time::Instant;

/// The first number that is no car: a helicopter, and after it a boat and a plane
pub const MODEL: u8 = 200;
/// Their numbers begin here
const NUMBER: u16 = 60_000;
/// Drawn up to so far
const FAR: f32 = 1300.0;
/// A broken one is back after so many seconds
const BACK: f32 = 50.0;
/// So long nobody sits in a plane or sees it, and it is back too
const LEFT: f32 = 90.0;

enum Ship { Heli(Heli), Boat(Boat), Plane(Plane) }
impl Ship {
    /// 0 a helicopter, 1 a boat, 2 a plane
    fn new(sort: u8, p: [f64; 3], yaw: f64) -> Ship { match sort { 0 => Ship::Heli(Heli::new(p, yaw)), 1 => Ship::Boat(Boat::new(p, yaw)), _ => Ship::Plane(Plane::new(p, yaw)) } }
    fn sort(&self) -> u8 { match self { Ship::Heli(_) => 0, Ship::Boat(_) => 1, Ship::Plane(_) => 2 } }
}
struct Craft { ship: Ship, home: (DVec3, f64), /// this player flew it last and tells the others
    own: bool, /// another player sits in it: their number, and when that was heard
    guest: Option<(u8, Instant)>, news: Option<(CarState, Instant)>, /// seconds since it broke, how deep it has sunk
    broken: f32, sunk: f32, seen: bool, burnt: bool, turn: [f32; 2], smoke: f32, wake: f32, /// how long a plane has stood somewhere unseen
    idle: f32, root: Entity, parts: Parts }
/// The things that change: rotors and what blurs, lamps, glass and everything that burns black
struct Parts { spin: Option<[Entity; 4]>, lamps: Entity, blink: Entity, glass: Entity, body: [Entity; 2] }
struct Shape { wet: bool, wreck: bool, health: f64, above: f64, flat: f64 }
impl Craft {
    fn place(&self) -> DVec3 { DVec3::from_array(match &self.ship { Ship::Heli(h) => h.p, Ship::Boat(b) => b.p, Ship::Plane(a) => a.p }) - DVec3::Y * self.sunk as f64 }
    fn turn(&self) -> Quat { let (y, p, r) = match &self.ship { Ship::Heli(h) => (h.yaw, h.pitch, h.roll), Ship::Boat(b) => (b.yaw, b.pitch, b.roll), Ship::Plane(a) => (a.yaw, a.pitch, a.roll) }; Quat::from_rotation_y(y as f32) * Quat::from_rotation_x(p as f32) * Quat::from_rotation_z(r as f32) }
    fn speed(&self) -> Vec3 { match &self.ship { Ship::Heli(h) => DVec3::from_array(h.v).as_vec3(), Ship::Boat(b) => Vec3::new(b.v[0] as f32, 0.0, b.v[1] as f32), Ship::Plane(a) => DVec3::from_array(a.v).as_vec3() } }
    fn wreck(&self) -> bool { self.state().is_some_and(|s| s.wreck) }
    /// Of what flies
    fn state(&self) -> Option<Shape> { match &self.ship { Ship::Heli(h) => Some(Shape { wet: h.wet, wreck: h.wreck, health: h.health, above: h.above, flat: h.flat() }), Ship::Plane(a) => Some(Shape { wet: a.wet, wreck: a.wreck, health: a.health, above: a.above, flat: a.flat() }), Ship::Boat(_) => None } }
    fn flown(&self) -> bool { self.guest.is_some_and(|g| g.1.elapsed().as_secs_f32() < 1.0) }
    fn reset(&mut self) {
        let (p, yaw) = self.home;
        self.ship = Ship::new(self.ship.sort(), p.to_array(), yaw);
        (self.broken, self.sunk, self.own, self.guest, self.news, self.smoke, self.idle) = (0.0, 0.0, false, None, None, 0.0, 0.0);
    }
    /// The seat of the pilot: floor under it and the way it looks, and what the hands hold
    fn seat(&self) -> ((DVec3, Quat), [Vec3; 2]) {
        let (p, q) = (self.place(), self.turn());
        let (s, hands) = match &self.ship { Ship::Heli(h) => (model::SEAT, [model::LEVER + Vec3::Y * h.v[1].clamp(-4.0, 4.0) as f32 * 0.02, model::STICK + Vec3::new(-h.roll as f32 * 0.25, 0.0, h.pitch as f32 * 0.25)]), Ship::Boat(b) => (model::HELM, [1.0f32, -1.0].map(|s| { let (sn, cs) = (-b.steer as f32 * 0.9).sin_cos(); model::WHEEL + Vec3::new(s * cs, s * sn, s * sn * 0.4) * 0.17 })),
            Ship::Plane(a) => { let (sn, cs) = (a.roll as f32 * 0.7).sin_cos(); (model::CHAIR, [model::YOKE + Vec3::new(0.155 * cs + 0.06 * sn, 0.06 * cs - 0.155 * sn, 0.0), model::GAS + Vec3::Z * a.gas as f32 * 0.05]) } };
        ((p + (q * s).as_dvec3(), q), hands.map(|h| p.as_vec3() + q * h))
    }
}

#[derive(Resource)]
pub struct Crafts { list: Vec<Craft>, /// the one that the player sits in
    mine: Option<usize>, view: View, stick: Vec2, hint: f32, /// the pilot died in this one: seen from here for so many seconds more
    end: Option<(usize, Vec3, f32)>, burnt: Handle<Solid>, skin: [Handle<Solid>; 2] }
/// Where the player looks around it: aside and down from straight ahead, how long the mouse has been still, and which camera
#[derive(Default)]
struct View { yaw: f32, pitch: f32, still: f32, kind: u8, away: f32, head: Option<f32>, high: f32, wide: f32 }
impl Crafts {
    /// The player sits in a boat, not in a helicopter
    pub fn sails(&self) -> bool { self.mine.is_some_and(|n| matches!(self.list[n].ship, Ship::Boat(_))) }
    pub fn planes(&self) -> bool { self.mine.is_some_and(|n| matches!(self.list[n].ship, Ship::Plane(_))) }
    /// What the others have to know: of the one that is flown, and of those that this player left somewhere
    pub fn told(&self) -> impl Iterator<Item = VehicleState> + '_ {
        self.list.iter().enumerate().filter(|(n, c)| c.own || self.mine == Some(*n)).map(|(n, c)| {
            let q = c.turn();
            let (kind, health, rotor, load, spin) = match &c.ship { Ship::Heli(h) => (0, h.health, h.rotor, h.load, h.spin()), Ship::Boat(b) => (1, 100.0, b.gas, b.steer, b.spin), Ship::Plane(a) => (2, a.health, a.rotor, a.load, a.spin()) };
            VehicleState { number: NUMBER + n as u16, model: MODEL + kind, colour: 0, plate: 0, was: None, style: None, car: CarState { place: c.place().as_vec3().to_array(), turn: q.to_array(), speed: c.speed().to_array(), spin: [0.0, spin as f32, 0.0],
                steer: health as f32 / 100.0, load: load as f32, rpm: rotor as f32 * 1000.0, braking: c.wreck(), horn: self.mine == Some(n), blink: 0, siren: false, wail: false } }
        })
    }
}
/// What has been heard of them: who said it, what, and when
#[derive(Resource, Default)]
pub struct Told(pub Vec<(u8, VehicleState, Instant)>);

/// Flies by itself, for trying it out: which one, and from second .. on: up, turn, ahead, aside; or `use`, `jump`
#[derive(Resource, Default)]
pub struct Trial { on: Option<usize>, plan: Vec<(f32, Step)>, t: f32, next: usize, said: f32, now: Stick }
#[derive(Clone, Copy)]
enum Step { Fly(Stick), Use, Jump, View, /// puts a plane into the air there: x, height, z, heading
    Put([f64; 4]) }
impl Trial {
    /// "auto", "land", "jump", "crash", "boat" or an own plan "1:1,0,0,0 9:0,0,1,0 20:use"; `n`: which one; "5:put,X,HEIGHT,Z,HEADING" begins a plane in the air
    pub fn read(s: &str) -> Trial { Trial::plan(s, None) }
    /// The same for the plane at the airport, or 1/ the one at Tuzel: "fly", "land", "jump", "crash", "stall", "tour" or an own plan
    pub fn plane(s: &str) -> Trial { Trial::plan(s, Some(places::PADS.len() + places::PIERS.len())) }
    fn plan(s: &str, first: Option<usize>) -> Trial {
        let (n, s) = s.split_once('/').map_or((None, s), |(n, s)| (n.parse().ok(), s));
        let plan = if first.is_some() { match s {
            "fly" => "0:1,0,0,0 16:1,0,-0.5,0 28:0,0,0,0 34:0,1,0,0 42:0,0,0,0 46:view 50:view 58:view",
            "land" => "0:1,0,0,0 16:-1,0,0,0 18:0,0,0,0 40:-1,0,0,0 58:0,0,0,0 60:use",
            "jump" => "0:1,0,0,0 14:1,0,-0.6,0 34:0,0,0,0 36:use 38:jump",
            "crash" => "0:1,0,0,0 14:1,0,-0.5,0 26:1,0,1,0",
            "stall" => "0:1,0,0,0 14:1,0,-0.6,0 34:-1,0,-1,0 50:1,0,0,0",
            "tour" => "0:1,0,0,0 14:1,0,-0.6,0 24:0,0,0,0 26:0,1,0,0 31:0,0,0,0",
            s => s,
        } } else { match s {
            "auto" => "0:0,0,0,0 4:1,0,0,0 18:0.6,0,1,0 34:0,0.5,0.8,0 42:0,0,1,-0.6 50:0,0,0,0 58:view 62:0,0,1,0",
            "land" => "0:0,0,0,0 4:1,0,0,0 10:0,0,0,0 14:-1,0,0,0 26:use",
            "jump" => "0:0,0,0,0 4:1,0,0,0 22:0,0,1,0 28:use 31:jump",
            "crash" => "0:0,0,0,0 4:1,0,0,0 9:0,0,1,0 24:-1,0,1,0",
            "boat" => "0:0,0,0,0 2:0.5,0,0,0 6:1,0.6,0,0 9:1,0,0,0 20:1,-0.5,0,0 23:1,0,0,0 30:0,0,0,0 36:use",
            s => s,
        } };
        Trial { on: Some(first.map_or(n, |f| Some(f + n.unwrap_or(0))).unwrap_or(if s == "boat" { places::PADS.len() } else { 1 })), plan: plan.split_whitespace().filter_map(|p| {
            let (t, k) = p.split_once(':')?;
            let v: Vec<f64> = k.split(',').filter_map(|v| v.parse().ok()).collect();
            Some((t.parse().ok()?, match k { "use" => Step::Use, "jump" => Step::Jump, "view" => Step::View, _ if k.starts_with("put,") => Step::Put([*v.first()?, *v.get(1)?, *v.get(2)?, *v.get(3)?]), _ => Step::Fly(Stick { up: *v.first()?, yaw: *v.get(1)?, ahead: *v.get(2)?, side: *v.get(3)? }) }))
        }).collect(), ..default() }
    }
}

pub struct CraftPlugin;
impl Plugin for CraftPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Told>().init_resource::<Trial>()
            .add_systems(Startup, setup.after(crate::look::setup).after(crate::city::start))
            .add_systems(PostStartup, hud_setup)
            .add_systems(OnExit(Mode::Loading), |mut commands: Commands, all: Query<Entity, With<Sample>>| for e in &all { commands.entity(e).despawn(); })
            .add_systems(Update, (before_eye.run_if(in_state(Mode::Loading)), hear.run_if(resource_exists::<Crafts>), (board.after(crate::people::hero::command), fly, seats).chain().in_set(People::Think).run_if(resource_exists::<Me>)))
            .add_systems(Update, (look.before(Chased).after(People::Move), (stage, canopies, hud).after(Chased)).run_if(resource_exists::<Me>));
    }
}

// ---------- making them

/// Stands before the camera behind the loading screen, so that no shader is built when the first one comes into view
#[derive(Component)]
struct Sample;
/// Over somebody under a parachute
#[derive(Component)]
struct Canopy;
#[derive(Resource)]
struct Cloth(Handle<Mesh>, Handle<Solid>);

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut store: ResMut<Assets<Solid>>, mut town: ResMut<Town>, speaker: Res<crate::speaker::Speaker>) {
    let hum = sound::Hum::default();
    { let h = hum.clone(); speaker.always(move || h.play()); }
    commands.insert_resource(Voice(hum));
    let open = |m: StandardMaterial| solid(StandardMaterial { cull_mode: None, ..m });
    let paint = store.add(open(StandardMaterial { perceptual_roughness: 0.28, reflectance: 0.5, ..default() }));
    let dull = store.add(open(StandardMaterial { perceptual_roughness: 0.75, reflectance: 0.35, ..default() }));
    let clear = store.add(open(StandardMaterial { perceptual_roughness: 0.06, reflectance: 0.6, alpha_mode: AlphaMode::Blend, ..default() }));
    let blur = store.add(open(StandardMaterial { perceptual_roughness: 0.9, reflectance: 0.1, alpha_mode: AlphaMode::Blend, ..default() }));
    let glow = store.add(solid(StandardMaterial { base_color: Color::linear_rgb(2.2, 2.2, 2.2), unlit: true, ..default() }));
    let burnt = store.add(open(StandardMaterial { base_color: Color::linear_rgb(0.05, 0.045, 0.04), perceptual_roughness: 0.95, ..default() }));
    let ground = store.add(solid(StandardMaterial { perceptual_roughness: 0.9, reflectance: 0.3, ..default() }));
    // the same shapes for all of a kind
    let kinds = [model::heli(), model::boat(), model::plane()].map(|p| [p.paint, p.dull, p.glass, p.lamps, p.blink, p.spin, p.tail, p.disc, p.blur].map(|c| (c.triangles() > 0).then(|| meshes.add(c.mesh()))));
    let mut list = Vec::new();
    let homes: Vec<(u8, DVec3, f64)> = places::PADS.iter().map(|p| (0, DVec3::new(p.x, 0.0, p.z), p.heading)).chain(places::PIERS.iter().map(|p| { let ([x, z], h) = p.berth(); (1, DVec3::new(x, 0.0, z), h) }))
        .chain(places::FIELDS.iter().map(|f| { let [x, z] = f.at(f.stand, 0.0); (2, DVec3::new(x, 0.0, z), f.heading) })).collect(); // the others know them by their numbers: new ones at the end
    for (sort, at, yaw) in homes {
        let m = &kinds[sort as usize];
        let root = commands.spawn((Transform::from_translation(at.as_vec3()).with_rotation(Quat::from_rotation_y(yaw as f32)), Visibility::Inherited)).id();
        let mut part = |k: usize, what: &Handle<Solid>, at: Vec3| { let mut e = commands.spawn((ChildOf(root), Transform::from_translation(at), Visibility::Inherited)); if let Some(m) = &m[k] { e.insert((Mesh3d(m.clone()), MeshMaterial3d(what.clone()))); } if k > 1 && k < 5 || k > 6 { e.insert(NotShadowCaster); } e.id() };
        let parts = Parts { body: [part(0, &paint, Vec3::ZERO), part(1, &dull, Vec3::ZERO)], glass: part(2, &clear, Vec3::ZERO), lamps: part(3, &glow, Vec3::ZERO), blink: part(4, &glow, Vec3::ZERO),
            spin: (sort != 1).then(|| { let tail = if sort == 2 { model::PROP.1 } else { model::TAIL.1 }; [part(5, &dull, model::ROTOR.1), part(6, &dull, tail), part(7, &blur, model::ROTOR.1), part(8, &blur, tail)] }) };
        let ship = Ship::new(sort, at.to_array(), yaw);
        list.push(Craft { ship, home: (at, yaw), own: false, guest: None, news: None, broken: 0.0, sunk: 0.0, seen: true, burnt: false, turn: [0.0; 2], smoke: 0.0, wake: 0.0, idle: 0.0, root, parts });
    }
    let (pad, ring) = model::pad();
    let (pad, ring) = (meshes.add(pad.mesh()), meshes.add(ring.mesh()));
    let near = bevy::camera::visibility::VisibilityRange::abrupt(0.0, 700.0);
    for p in places::PADS {
        let at = Transform::from_xyz(p.x as f32, 0.0, p.z as f32).with_rotation(Quat::from_rotation_y(p.heading as f32));
        commands.spawn((Mesh3d(pad.clone()), MeshMaterial3d(ground.clone()), at, NotShadowCaster, near.clone(), Pin { name: p.name.into(), icon: Icon::Star, colour: 0x2f8fd0, at: None }));
        commands.spawn((Mesh3d(ring.clone()), MeshMaterial3d(glow.clone()), at, NotShadowCaster, near.clone(), Ring));
    }
    for (f, n) in places::FIELDS.iter().zip([["08", "26"]; 2]) {
        let (tar, lamps) = model::runway(places::RUN[0] as f32, places::RUN[1] as f32, n);
        let at = Transform::from_xyz(f.x as f32, 0.0, f.z as f32).with_rotation(Quat::from_rotation_y(f.heading as f32));
        let near = bevy::camera::visibility::VisibilityRange::abrupt(0.0, 2600.0);
        commands.spawn((Mesh3d(meshes.add(tar.mesh())), MeshMaterial3d(ground.clone()), at, NotShadowCaster, near.clone()));
        commands.spawn((Mesh3d(meshes.add(lamps.mesh())), MeshMaterial3d(glow.clone()), at, NotShadowCaster, near, Ring));
        let [x, z] = f.at(f.stand, 0.0);
        commands.spawn((Transform::from_xyz(x as f32, 0.0, z as f32), Pin { name: f.name.into(), icon: Icon::Star, colour: 0xe08a1e, at: None }));
    }
    for p in places::PIERS {
        let d = p.deck();
        town.city.decks.push(d);
        commands.spawn((Mesh3d(meshes.add(model::jetty(d.half[0] as f32, d.half[1] as f32, d.high as f32).mesh())), MeshMaterial3d(ground.clone()), Transform::from_xyz(d.at[0] as f32, 0.0, d.at[1] as f32).with_rotation(Quat::from_rotation_y((-p.land[0]).atan2(-p.land[1]) as f32)), near.clone(), Pin { name: p.name.into(), icon: Icon::Star, colour: 0x2a9d9a, at: None }));
    }
    let silk = meshes.add(model::canopy().mesh());
    let cloth = store.add(open(StandardMaterial { perceptual_roughness: 0.85, reflectance: 0.25, ..default() }));
    let sheets: Vec<_> = [(0, &paint), (1, &dull), (2, &clear), (3, &glow), (7, &blur), (0, &burnt)].into_iter().filter_map(|(k, m)| kinds[0][k].clone().map(|x| (x, m.clone()))).chain([(silk.clone(), cloth.clone())]).collect();
    for (m, s) in sheets { commands.spawn((Sample, Mesh3d(m), MeshMaterial3d(s), Transform::from_scale(Vec3::splat(1e-3)), bevy::camera::visibility::NoFrustumCulling)); }
    commands.insert_resource(Cloth(silk, cloth));
    commands.insert_resource(Crafts { list, mine: None, view: View::default(), stick: Vec2::ZERO, hint: 0.0, end: None, burnt, skin: [paint, dull] });
}
/// The lamps around a pad
#[derive(Component)]
struct Ring;

#[cfg(test)]
mod tests {
    #[test]
    fn famous_buildings_are_solid_to_the_top() {
        let (city, ..) = crate::city::ground();
        for i in 0..18 {
            let (c, h) = crate::city::landmark(i);
            let mut top = 0.0f64; let mut n = 0;
            for a in -4..=4 { for b in -4..=4 { let r = city.roof_at((c.x + h.x * a as f32 / 5.0) as f64, (c.z + h.z * b as f32 / 5.0) as f64); top = top.max(r); n += (r > 0.0) as i32; } }
if c.x.abs() < 2950.0 && c.z.abs() < 2950.0 { println!("landmark {i}: {:.0} m high, felt as {top:.0} m, {n} of 81", c.y + h.y); assert!(top > (c.y + h.y) as f64 * 0.6, "{i}"); }
        }
    }
}

fn before_eye(camera: Query<&Transform, (With<Camera3d>, Without<Sample>)>, mut all: Query<&mut Transform, With<Sample>>) { if let Ok(c) = camera.single() { for mut t in &mut all { t.translation = c.translation + c.forward() * 2.0; } } }

// ---------- getting in and out

/// Where somebody stands who gets out: on firm ground or a jetty close by
fn ashore(town: &Town, at: DVec3, from: f64, to: f64) -> Option<DVec3> {
    let mut r = from;
    while r <= to {
        for k in 0..16 {
            let a = k as f64 / 16.0 * std::f64::consts::TAU + std::f64::consts::PI;
            let (x, z) = (at.x + a.sin() * r, at.z + a.cos() * r);
            let y = town.city.height_at(x, z, at.y + 0.4);
            if (y - at.y).abs() < 0.8 && y > -0.35 && town.city.collide(x, z, 0.4, y + 0.9).is_none() { return Some(DVec3::new(x, y, z)); }
        }
        r += 0.5;
    }
    None
}

fn board(time: Res<Time>, town: Res<Town>, keys: Res<ButtonInput<KeyCode>>, pads: Query<&Gamepad>, paused: Res<Paused>, mut crafts: ResMut<Crafts>, mut trial: ResMut<Trial>, mut chase: ResMut<Chase>, mut me: ResMut<Me>, mut people: Query<&mut Person>) {
    let Ok(mut p) = people.get_mut(me.hero) else { return };
    let c = &mut *crafts;
    let b = &mut p.body;
    c.hint -= time.delta_secs();
    let mut act = me.act;
    if let Some(n) = trial.on && !paused.0 && c.list.len() > n { // the drill
        if trial.t == 0.0 && c.mine.is_none() && !town.city.water.is_empty() { let k = &c.list[n]; let at = ashore(&town, k.place() + DVec3::Y * 0.1, 2.2, 6.0).unwrap_or(k.place()); b.stand(at, 0.0); act = true; info!("tries craft {n} at {:.0}, {:.0}", at.x, at.z); }
        if c.mine.is_some() || trial.t > 0.0 { trial.t += time.delta_secs(); }
        while let Some((_, s)) = trial.plan.get(trial.next).copied().filter(|s| s.0 < trial.t) { trial.next += 1; match s { Step::Fly(s) => trial.now = s, Step::Use => act = true, Step::Jump => p.want.jump = true, Step::View => c.view.kind = (c.view.kind + 1) % 3,
            Step::Put([x, y, z, h]) => if let Ship::Plane(a) = &mut c.list[n].ship { *a = Plane::new([x, y, z], h); (a.v, a.gas, a.rotor, a.ground) = ([h.sin() * 45.0, 0.0, h.cos() * 45.0], 1.0, 1.0, false); } } }
        let b = &p.body;
        if trial.t > trial.said { trial.said += 2.0; info!("{:.0} s: {:?} at {:.0}, {:.1}, {:.0}, {:.1} m/s, up {:.1}, health {:.0}, {}", trial.t, b.mode, b.place.x, b.place.y, b.place.z, c.mine.map_or(b.speed, |n| c.list[n].speed().with_y(0.0).length()), c.mine.map_or(b.up_speed, |n| c.list[n].speed().y), b.health, match &c.list[n].ship { Ship::Heli(h) => format!("helicopter {:.0} %, rotor {:.2}, wreck {}, {:.1} m up", h.health, h.rotor, h.wreck, h.above), Ship::Boat(b) => format!("boat {:.1} m/s", b.speed()), Ship::Plane(a) => format!("plane {:.0} %, gas {:.1}, wreck {}, {:.1} m up, nose {:.2}, bank {:.2}{}{}", a.health, a.gas, a.wreck, a.above, -a.pitch, a.roll, if a.stall { ", STALL" } else { "" }, if a.turns { ", turns back" } else { "" }) }); }
    }
    let b = &mut p.body;
    // somebody else moved them: arrested, brought elsewhere by a mission, dead
    if let Some(n) = c.mine && (b.mode != Does::Craft || !b.alive) {
        let from = chase.scene.map(|s| s.translation);
        leave(c, &mut chase);
        if let (false, Some(from), true) = (b.alive, from, c.list[n].wreck()) { c.end = Some((n, if c.view.kind == 2 { from + Vec3::new(9.0, 5.0, 9.0) } else { from }, 3.6)); }
        if b.mode == Does::Craft { let at = b.place; b.quit_craft(at, Vec3::ZERO); } return; }
    let Some(n) = c.mine else {
        if !matches!(b.mode, Does::Walk | Does::Swim) || !b.alive || me.hold || me.caught || b.pinned || paused.0 { return; }
        let Some((n, k)) = c.list.iter().enumerate().filter(|(_, k)| !k.wreck() && k.broken == 0.0 && !k.flown() && k.speed().length() < 2.0).map(|(n, k)| {
            let to = k.turn().inverse() * (b.place - k.place()).as_vec3();
            (n, k, match k.ship { Ship::Heli(_) | Ship::Plane(_) => Vec3::new((to.x.abs() - 0.9).max(0.0), (to.y.abs() - 1.0).max(0.0), (to.z.abs() - 1.6).max(0.0)), Ship::Boat(_) => Vec3::new((to.x.abs() - 0.9).max(0.0), (to.y.abs() - 1.6).max(0.0), (to.z.abs() - 2.4).max(0.0)) }.length())
        }).filter(|k| k.2 < 1.9).min_by(|a, b| a.2.total_cmp(&b.2)).map(|k| (k.0, k.1)) else { return };
        if me.hint.is_none() || b.swims() { me.hint = Some(match k.ship { Ship::Heli(_) => "F: vertolyotga o‘tirish", Ship::Boat(_) => "F: qayiqqa o‘tirish", Ship::Plane(_) => "F: samolyotga o‘tirish" }); }
        if !act { return; }
        me.act = false;
        b.board_craft();
        let k = &mut c.list[n];
        (k.own, k.guest, k.news) = (true, None, None);
        let ((at, q), hands) = k.seat();
        (b.carry, b.grips) = (Some((at, q)), Some(hands));
        let heading = (q * Vec3::Z).x.atan2((q * Vec3::Z).z);
        c.view = View { yaw: (chase.yaw() - heading + PI).rem_euclid(TAU) - PI, pitch: 0.2, still: 9.0, kind: c.view.kind.min(1), away: 3.0, head: None, high: at.y as f32 + 1.5, wide: 0.0 };
        (c.mine, c.hint, c.stick) = (Some(n), if matches!(c.list[n].ship, Ship::Plane(_)) { 22.0 } else { 9.0 }, Vec2::ZERO);
        return;
    };
    if !paused.0 && (keys.any_just_pressed([KeyCode::KeyV, KeyCode::KeyC]) || pads.iter().any(|g| g.just_pressed(GamepadButton::Select))) { c.view.kind = (c.view.kind + 1) % 3; }
    let k = &c.list[n];
    let air = k.state();
    if me.hint.is_none() { me.hint = match &k.ship {
        _ if air.as_ref().is_some_and(|s| s.wet) => Some("Suvga tushdik! F: suzib chiqish"),
        _ if air.as_ref().is_some_and(|s| s.health < 20.0) => Some("Yonyapti! Tezroq qo‘ning yoki F: sakrash"),
        Ship::Heli(_) if c.hint > 0.0 => Some("W / S: yuqori, past    A / D: burilish    Strelkalar yoki 8\u{a0}2\u{a0}4\u{a0}6: oldinga, yonga    F: chiqish"),
        Ship::Plane(a) if a.stall => Some("Tezlik yetmayapti! W: gaz, tumshuqni tushiring"),
        Ship::Plane(a) if a.turns => Some("Shahar chegarasi: samolyot ortga burilyapti"),
        Ship::Plane(a) if c.hint > 0.0 && a.ground => Some("W / S: gaz, tormoz    A / D: burilish    90 km/soatda pastga strelka: ko‘tarilish    F: chiqish"),
        Ship::Plane(_) if c.hint > 0.0 => Some("Pastga, yuqoriga strelka: tumshuq    A / D: burilish    Qo‘nish: S bilan gazni kamaytiring    F: sakrash"),
        Ship::Boat(_) if c.hint > 0.0 => Some("W / S: gaz, orqaga    A / D: rul    F: chiqish"),
        _ => None,
    }; }
    if !act { return; }
    me.act = false;
    let (p, v, q) = (k.place(), k.speed(), k.turn());
    let (at, v, pack) = match &air {
        Some(s) if s.above < 0.8 && s.flat < 3.0 && !s.wet => (ashore(&town, p, 1.9, 4.5).unwrap_or(p + (q * Vec3::new(-1.7, 0.0, 0.5)).as_dvec3()), Vec3::ZERO, false),
        Some(s) => (p + (q * Vec3::new(-1.7, if s.wet { 0.0 } else { -0.6 }, 0.6)).as_dvec3(), v + q * Vec3::NEG_X * 2.0, !s.wet),
        None => (ashore(&town, p, 1.4, 4.6).unwrap_or(p + (q * Vec3::new(-1.6, -0.9, -0.3)).as_dvec3()), Vec3::ZERO, false),
    };
    b.quit_craft(at, v);
    b.swim.pack = pack;
    if !pack { b.grounded = town.city.height_at(at.x, at.z, at.y) > -0.4; }
    leave(c, &mut chase);
    if pack { c.hint = 8.0; } else { let to = p - at; chase.look(to.x.atan2(to.z) as f32 + 0.35, 0.2); } // looks back at it, and not out of its inside
}

fn leave(c: &mut Crafts, chase: &mut Chase) {
    if let Some(n) = c.mine.take() { let y = (c.list[n].turn() * Vec3::Z).x.atan2((c.list[n].turn() * Vec3::Z).z); chase.look(y + c.view.yaw, c.view.pitch.clamp(-0.2, 0.6)); }
    (chase.scene, chase.field) = (None, None);
}

// ---------- flying

fn fly(time: Res<Time>, town: Res<Town>, keys: Res<ButtonInput<KeyCode>>, buttons: Res<ButtonInput<MouseButton>>, mouse: Res<AccumulatedMouseMotion>, pads: Query<&Gamepad>, (paused, trial, chart, cover, eye): (Res<Paused>, Res<Trial>, Res<crate::metro::Chart>, Res<crate::ui::Cover>, Res<Eye>),
    mut crafts: ResMut<Crafts>, mut splashes: ResMut<Splashes>, mut noises: ResMut<Noises>, mut fx: ResMut<Fx>, me: Res<Me>, mut people: Query<(Entity, &mut Person)>) {
    let dt = time.delta_secs();
    if dt <= 0.0 { return; }
    let c = &mut *crafts;
    let mut stick = Stick::default();
    let free = !paused.0 && !chart.open && !cover.0;
    if c.mine.is_some() && free {
        let of = |a: &[KeyCode], b: &[KeyCode]| (keys.any_pressed(a.iter().copied()) as i8 - keys.any_pressed(b.iter().copied()) as i8) as f64;
        use KeyCode::*;
        stick = Stick { up: of(&[KeyW], &[KeyS]), yaw: of(&[KeyA], &[KeyD]), ahead: of(&[ArrowUp, Numpad8], &[ArrowDown, Numpad2, Numpad5]), side: of(&[ArrowRight, Numpad6], &[ArrowLeft, Numpad4]) };
        // with the left button held the mouse is the stick
        c.stick = if buttons.pressed(MouseButton::Left) { (c.stick + mouse.delta * 0.006).clamp_length_max(1.0) } else { c.stick * (-dt * 9.0).exp() };
        if c.stick.length() > 0.04 { stick.ahead = (stick.ahead - c.stick.y as f64).clamp(-1.0, 1.0); stick.side = (stick.side + c.stick.x as f64).clamp(-1.0, 1.0); }
        for g in &pads {
            let s = g.left_stick();
            if s.length() > 0.14 { (stick.side, stick.ahead) = (s.x as f64, s.y as f64); }
            let t = g.get(GamepadButton::RightTrigger2).unwrap_or(0.0) - g.get(GamepadButton::LeftTrigger2).unwrap_or(0.0);
            if t.abs() > 0.08 { stick.up = t as f64; }
            let y = g.pressed(GamepadButton::LeftTrigger) as i8 - g.pressed(GamepadButton::RightTrigger) as i8;
            if y != 0 { stick.yaw = y as f64; }
        }
        if !trial.plan.is_empty() { stick = trial.now; } // an empty plan only gets in: "0/"
    }
    let sky = (&town.city, &town.air);
    for n in 0..c.list.len() {
        let manned = c.mine == Some(n);
        let k = &mut c.list[n];
        let told = !manned && k.flown();
        if told { follow(k, dt); }
        let was = k.wreck();
        let (at, v) = (k.place().as_vec3(), k.speed());
        let knocks = match &mut k.ship {
            Ship::Heli(h) => { if manned { h.step(&sky, dt as f64, Some(stick)); } else if !told && (!h.ground || h.rotor > 0.0 || h.wet && !h.wreck) { h.step(&sky, dt as f64, None); } std::mem::take(&mut h.knocks) }
            Ship::Plane(a) => { if manned { a.step(&sky, dt as f64, Some(stick)); } else if !told && (!a.ground || a.rotor > 0.02 || a.flat() > 0.01 || a.wet && !a.wreck) { a.step(&sky, dt as f64, None); } std::mem::take(&mut a.knocks) }
            Ship::Boat(_) => Vec::new(),
        };
        let wet = k.state().is_some_and(|s| s.wet);
        match &mut k.ship {
            Ship::Heli(Heli { wreck, .. }) | Ship::Plane(Plane { wreck, .. }) => {
                for Knock { at: p, power, snag } in knocks {
                    let (p, power) = (DVec3::from_array(p).as_vec3(), power as f32);
                    if power < 0.5 { noises.0.push((Bang::Thump, p, 0.4, 1.4)); continue; }
                    if wet { splashes.0.push((p, (power / 8.0).clamp(0.3, 1.0))); continue; }
                    noises.0.push((Bang::Crash((power / 14.0).min(1.0)), p, 0.35 + (power / 20.0).min(0.7), if matches!(snag, Some(Snag::Tree)) { 1.5 } else { 1.0 }));
                    if p.distance(eye.0) < 200.0 { let away = (p - at).with_y(0.0).normalize_or_zero() * -1.0; for i in 0..(power * 3.0).clamp(4.0, 30.0) as usize { fx.spark(p, v, away); if i % 3 == 0 { fx.chip(p, v, if matches!(snag, Some(Snag::Tree)) { 0.1 } else { 0.3 }, at.y); } } }
                }
                if wet { k.sunk = (k.sunk + dt * if k.sunk > 0.9 { 0.35 } else { 0.15 }).min(2.6); if k.sunk > 1.6 && !*wreck { *wreck = true; k.burnt = true; } } // drowned, without a fire
            }
            Ship::Boat(b) => {
                if manned { b.step(&town.city.water, dt as f64, stick.up, stick.yaw); } else if !told && (b.speed().abs() > 0.02 || at.distance(eye.0) < 150.0) { b.step(&town.city.water, dt as f64, 0.0, 0.0); }
                for Knock { at: p, power, .. } in std::mem::take(&mut b.knocks) { let p = DVec3::from_array(p).as_vec3(); noises.0.push((if power > 4.0 { Bang::Crash((power / 25.0).min(0.6) as f32) } else { Bang::Thump }, p, (0.3 + power * 0.06).min(1.0) as f32, 0.8)); splashes.0.push((p, 0.3)); }
                k.wake -= dt * (1.0 + v.length() * 0.35);
                if k.wake < 0.0 && v.length() > 1.2 {
                    k.wake = 0.62;
                    let q = Quat::from_rotation_y(b.yaw as f32);
                    let s = (v.length() / 14.0).min(1.0);
                    splashes.0.push(((at + q * model::SCREW).with_y(0.0), 0.2 + 0.12 * s)); // small enough for a quiet sound
                    if v.length() > 5.0 && at.distance(eye.0) < 120.0 { for x in [0.8f32, -0.8] { for i in 0..12 { let w = q * Vec3::new(x * 3.6, 1.6, 1.0) * s + v * 0.5; let z = fx.r(0.2, 1.8); fx.shard(at + q * Vec3::new(x, 0.1, z), w, -0.02); if i % 6 == 0 { fx.steam(at + q * Vec3::new(x, 0.05, z), w * 0.5, 0.16 * s); } } } for i in 0..10 { let w = q * Vec3::new(fx.r(-1.5, 1.5), 2.6, -3.0) * s + v * 0.3; fx.shard(at + q * model::SCREW, w, -0.02); if i % 5 == 0 { fx.steam(at + q * model::SCREW, w * 0.4, 0.2 * s); } } }
                }
            }
        }
        // it breaks: fire and thunder
        if k.wreck() && !was && !k.burnt {
            let mid = k.place().as_vec3() + Vec3::Y * 1.3;
            noises.0.push((Bang::Boom, mid, 1.5, 1.0));
            if mid.distance(eye.0) < 500.0 {
                for _ in 0..70 { let a = Vec3::new(fx.r(-9.0, 9.0), fx.r(0.0, 8.0), fx.r(-9.0, 9.0)); fx.flame(mid + a * 0.15, a * 0.8, 3.6); }
                for _ in 0..34 { let a = Vec3::new(fx.r(-7.0, 7.0), 0.0, fx.r(-7.0, 7.0)); fx.fume(mid + a * 0.15 + Vec3::Y, a, 1.0); }
                for _ in 0..60 { let a = Vec3::new(fx.r(-5.0, 5.0), 0.0, fx.r(-5.0, 5.0)); fx.spark(mid, a, a.normalize_or_zero()); }
                fx.lit(mid + Vec3::Y, 0.35, 32.0);
            }
            for (e, mut p) in &mut people {
                let d = p.body.place.as_vec3().distance(mid);
                let sits = manned && e == me.hero;
                if !p.body.alive || p.remote || child(p.look) || d > 9.0 && !sits { continue; }
                let dir = (p.body.place.as_vec3() - mid).with_y(0.4).normalize_or(Vec3::Y);
                p.body.hurt(if sits { 1000.0 } else { 130.0 * (1.0 - d / 9.0) }, dir);
            }
        }
        if let Ship::Plane(a) = &k.ship {
            let home = k.home.0.as_vec3();
            if manned || told || a.wreck || !a.ground || home.distance(at) < 30.0 || at.distance(eye.0) < 300.0 { k.idle = 0.0; } else { k.idle += dt; if k.idle > LEFT && home.distance(eye.0) > 25.0 { k.reset(); } }
        }
        if k.wreck() || k.sunk > 0.0 {
            k.broken += dt;
            if k.broken > BACK && !manned && (k.place().as_vec3().distance(eye.0) > 60.0 || k.broken > BACK * 2.0) && k.home.0.as_vec3().distance(eye.0) > 25.0 { k.reset(); }
        }
        // left somewhere: smoke
        if let Some(h) = k.state() && h.health < 45.0 && k.sunk < 0.5 && k.broken < 40.0 && at.distance(eye.0) < 700.0 {
            k.smoke -= dt;
            if k.smoke < 0.0 {
                k.smoke = if h.health < 20.0 { 0.035 } else { 0.09 };
                let p = at + k.turn() * if matches!(k.ship, Ship::Plane(_)) { Vec3::new(0.0, 1.6, 1.9) } else { Vec3::new(0.0, 2.3, -1.2) };
                let dark = if h.health < 20.0 { 1.0 } else { 0.5 };
                fx.fume(p, v * 0.6 + Vec3::Y, dark);
                if h.health < 20.0 || h.wreck { let w = v * 0.8 + Vec3::Y * 1.5; fx.flame(p, w, 1.2); fx.glow(p, 6.0); }
            }
        }
    }
    // the pilot was thrown around: a hard landing is felt
    if let Some(n) = c.mine && let Some(h) = c.list[n].state() && h.wet && h.wreck && let Ok((_, mut p)) = people.get_mut(me.hero) { p.body.hurt(12.0 * dt, Vec3::Y); }
}

/// The body of the pilot, of this player and of the others, is where the seat is
fn seats(crafts: Res<Crafts>, me: Res<Me>, mut people: Query<(Entity, &mut Person)>) {
    // nobody walks through a machine
    if crafts.mine.is_none() && let Ok((_, mut p)) = people.get_mut(me.hero) && p.body.mode == Does::Walk {
        for k in &crafts.list {
            let d = (p.body.place - k.place()).as_vec3();
            if d.xz().length() > 5.5 || d.y.abs() > 1.5 { continue; }
            let to = k.turn().inverse() * d;
            let (w, a, b) = match k.ship { Ship::Heli(_) => (1.15, -1.6, 2.5), Ship::Boat(_) => (1.15, -2.7, 2.5), Ship::Plane(_) => (0.95, -4.9, 3.0) };
            if to.x.abs() >= w || to.z <= a || to.z >= b { continue; }
            let out = [Vec3::X * (to.x.signum() * w - to.x), Vec3::Z * (a - to.z), Vec3::Z * (b - to.z)].into_iter().min_by(|a, b| a.length().total_cmp(&b.length())).unwrap();
            let by = (k.turn() * out).with_y(0.0).as_dvec3();
            p.body.place += by;
        }
    }
    if crafts.mine.is_none() && !crafts.list.iter().any(Craft::flown) { return; }
    for (e, mut p) in &mut people {
        if p.body.mode != Does::Craft { continue; }
        let k = if e == me.hero { crafts.mine.map(|n| &crafts.list[n]) } else { crafts.list.iter().filter(|k| k.flown()).min_by(|a, b| a.place().distance(p.body.place).total_cmp(&b.place().distance(p.body.place))).filter(|k| k.place().distance(p.body.place) < 12.0) };
        let Some(k) = k else { continue };
        let (seat, hands) = k.seat();
        let b: &mut Body = &mut p.body;
        (b.carry, b.grips) = (Some(seat), Some(hands));
        b.velocity = k.speed();
    }
}

// ---------- the others

/// What the other players say about them
fn hear(net: Res<Net>, mut told: ResMut<Told>, mut crafts: ResMut<Crafts>, mut chase: ResMut<Chase>, me: Option<Res<Me>>, mut people: Query<&mut Person>) {
    if told.0.is_empty() { return; }
    let c = &mut *crafts;
    for (who, v, at) in told.0.drain(..) {
        let n = v.number.wrapping_sub(NUMBER) as usize;
        let Some(k) = c.list.get_mut(n) else { continue };
        if MODEL + k.ship.sort() != v.model { continue; }
        let manned = v.car.horn;
        if c.mine == Some(n) {
            // both got in at the same moment: the lower number keeps it
            if manned && who < net.id() { if let Some(me) = &me && let Ok(mut p) = people.get_mut(me.hero) { let at = p.body.place + DVec3::X * 2.0; p.body.quit_craft(at, Vec3::ZERO); } leave(c, &mut chase); }
            continue;
        }
        // of two who left it somewhere the one who flew it last is right, which is whoever is still heard as its pilot
        if !manned && k.own { continue; }
        k.own = false;
        if k.news.as_ref().is_some_and(|w| w.1 == at) { continue; }
        k.news = Some((v.car, at));
        k.guest = Some((who, Instant::now()));
    }
}

/// Goes along with the news about it, a little ahead of them, without jumps
fn follow(k: &mut Craft, dt: f32) {
    let Some((s, at)) = &k.news else { return };
    let age = at.elapsed().as_secs_f32().min(0.35);
    let to = Vec3::from_array(s.place) + Vec3::from_array(s.speed) * age;
    let q = Quat::from_array(s.turn).normalize() ;
    let q = Quat::from_rotation_y(s.spin[1] * age) * q;
    let (yaw, pitch, roll) = q.to_euler(EulerRot::YXZ);
    let sunk = k.sunk as f64;
    let blend = |p: &mut [f64; 3], v: Vec3| { let d = DVec3::from_array(*p); let to = to.as_dvec3() + DVec3::Y * sunk; let e = 1.0 - (-dt as f64 * 8.0).exp(); *p = if d.distance(to) > 12.0 { to } else { let d = d + v.as_dvec3() * dt as f64; d + (to - d) * e }.to_array(); };
    let turn = |a: &mut f64, b: f32| { let d = (b as f64 - *a + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI; *a += d * (1.0 - (-dt as f64 * 10.0).exp()); };
    let v = Vec3::from_array(s.speed);
    match &mut k.ship {
        Ship::Heli(h) => {
            blend(&mut h.p, v);
            for (a, b) in [(&mut h.yaw, yaw), (&mut h.pitch, pitch), (&mut h.roll, roll)] { turn(a, b); }
            (h.v, h.rotor, h.load, h.health, h.wreck) = (v.as_dvec3().to_array(), s.rpm as f64 / 1000.0, s.load as f64, s.steer as f64 * 100.0, s.braking);
            h.ground = v.length() < 0.1;
        }
        Ship::Plane(a) => {
            blend(&mut a.p, v);
            for (a, b) in [(&mut a.yaw, yaw), (&mut a.pitch, pitch), (&mut a.roll, roll)] { turn(a, b); }
            (a.v, a.rotor, a.load, a.gas, a.health, a.wreck) = (v.as_dvec3().to_array(), s.rpm as f64 / 1000.0, s.load as f64, s.load as f64, s.steer as f64 * 100.0, s.braking);
            a.ground = v.length() < 0.1;
        }
        Ship::Boat(b) => {
            blend(&mut b.p, v);
            for (a, c) in [(&mut b.yaw, yaw), (&mut b.pitch, pitch), (&mut b.roll, roll)] { turn(a, c); }
            (b.v, b.gas, b.steer) = ([v.x as f64, v.z as f64], s.rpm as f64 / 1000.0, s.load as f64);
        }
    }
}

// ---------- the camera

/// Behind the craft, further behind, or from the seat. It swings back behind the tail when the mouse rests
fn look(time: Res<Time>, town: Res<Town>, settings: Res<Settings>, buttons: Res<ButtonInput<MouseButton>>, mouse: Res<AccumulatedMouseMotion>, pads: Query<&Gamepad>, (paused, chart, cover): (Res<Paused>, Res<crate::metro::Chart>, Res<crate::ui::Cover>), mut crafts: ResMut<Crafts>, mut chase: ResMut<Chase>) {
    let c = &mut *crafts;
    if let Some((n, from, t)) = &mut c.end {
        *t -= time.delta_secs();
        chase.scene = (*t > 0.0 && c.mine.is_none()).then(|| Transform::from_translation(*from).looking_at(c.list[*n].place().as_vec3() + Vec3::Y * 1.5, Vec3::Y));
        if chase.scene.is_none() { c.end = None; }
    }
    let Some(n) = c.mine else { return };
    let (k, w) = (&c.list[n], &mut c.view);
    let dt = time.delta_secs();
    let ease = |k: f32| 1.0 - (-dt * k).exp();
    let mut by = Vec2::ZERO;
    if !paused.0 && !chart.open && !cover.0 {
        if !buttons.pressed(MouseButton::Left) { by = mouse.delta * 0.0025 * settings.mouse as f32 / 100.0; }
        for g in &pads { let s = g.right_stick(); if s.length() > 0.12 { by += Vec2::new(s.x, -s.y) * dt * 2.4 * settings.pad as f32 / 100.0; } }
    }
    if by.length() > 0.0005 { w.still = 0.0; } else { w.still += dt; }
    let (p, q, v) = (k.place().as_vec3(), k.turn(), k.speed());
    let nose = q * Vec3::Z;
    let heading = nose.x.atan2(nose.z);
    let turn = |a: f32| (a + PI).rem_euclid(TAU) - PI;
    let (heli, plane) = (!matches!(k.ship, Ship::Boat(_)), matches!(k.ship, Ship::Plane(_))); // `heli`: it flies
    let rest = if heli { 0.22 } else { 0.16 };
    w.yaw -= by.x;
    w.pitch = (w.pitch + by.y * if settings.invert { -1.0 } else { 1.0 }).clamp(-0.5, 1.3);
    let fixed = chase.fixed;
    if let Some([y, a]) = fixed { (w.yaw, w.pitch) = (y, a); }
    let far = w.kind != 2;
    // outside, the camera follows a turn of the nose a little later
    let head = w.head.map_or(heading, |h| h + turn(heading - h) * if far { ease(3.2) } else { 1.0 });
    w.head = Some(head);
    if w.still > 1.6 && fixed.is_none() { w.yaw = turn(w.yaw) * (1.0 - ease(1.8)); w.pitch += (rest - w.pitch) * ease(1.5); }
    let speed = v.length();
    w.wide += ((speed * 0.2).min(11.0) - w.wide) * ease(2.0);
    chase.field = Some(settings.fov.clamp(50, 75) as f32 + w.wide * if far { 1.0 } else { 0.4 });
    if !far { // the eyes of the pilot; the horizon tilts with the machine
        let eye = if plane { model::CHAIR + Vec3::new(0.0, 1.12, 0.12) } else if heli { model::SEAT + Vec3::new(0.0, 1.22, 0.12) } else { model::HELM + Vec3::new(0.0, 1.3, 0.1) };
        let (y, a) = (w.yaw.clamp(-2.2, 2.2), w.pitch - rest);
        chase.scene = Some(Transform::from_translation(p + q * eye).looking_to(q * (Quat::from_rotation_y(y) * Quat::from_rotation_x(a) * Vec3::Z), q * Vec3::Y));
        w.high = p.y + 2.0;
        return;
    }
    let up = if heli { 2.3 } else { 1.5 };
    w.high += v.y * dt + (p.y + up - w.high) * ease(6.0);
    if (w.high - p.y - up).abs() > 6.0 { w.high = p.y + up; }
    let focus = Vec3::new(p.x, w.high, p.z);
    let yaw = head + w.yaw;
    let back = -Vec3::new(yaw.sin() * w.pitch.cos(), -w.pitch.sin(), yaw.cos() * w.pitch.cos());
    let want = if plane { [12.5, 21.0] } else if heli { [11.5, 19.0] } else { [7.2, 12.0] }[w.kind.min(1) as usize] + speed * 0.05;
    let mut free = want;
    let mut d = 3.0;
    while d < want { let a = focus + back * d; if a.y < 60.0 && (a.y < 16.0 && heli && town.air.touches(a.as_dvec3().to_array(), 2.6).is_some_and(|s| s.0 == Snag::Tree) || town.city.roof_at(a.x as f64, a.z as f64) as f32 + 0.3 > a.y || town.city.wall_at(a.x as f64, a.z as f64, 0.35, a.y as f64).is_some()) { free = (d - 0.6).max(2.5); break; } d += 0.8; }
    w.away = if free < w.away { free } else { w.away + (free - w.away) * ease(2.5) };
    let mut at = focus + back * w.away;
    at.y = at.y.max(town.city.top_at(at.x as f64, at.z as f64, at.y as f64) as f32 + 0.45);
    chase.scene = Some(Transform::from_translation(at).looking_at(focus + nose.with_y(0.0) * (speed * 0.03), Vec3::Y));
}

// ---------- what is seen and heard

#[derive(Resource)]
struct Voice(sound::Hum);

fn stage(time: Res<Time>, day: Res<Day>, eye: Res<Eye>, voice: Res<Voice>, ear: Ear, me: Res<Me>, people: Query<&Person>, mut crafts: ResMut<Crafts>, mut all: Query<(&mut Transform, &mut Visibility), (Without<Camera3d>, Without<Person>, Without<Ring>)>, mut skins: Query<&mut MeshMaterial3d<Solid>>, mut rings: Query<&mut Visibility, With<Ring>>, mut say: Local<sound::Say>) {
    let (dt, now) = (time.delta_secs(), time.elapsed_secs());
    let c = &mut *crafts;
    let dark = day.lamps > 0.3 || day.rain > 0.6;
    for mut v in &mut rings { v.set_if_neq(if day.lamps > 0.05 { Visibility::Inherited } else { Visibility::Hidden }); }
    let (mut best, mut near) = ([0.0f32; 3], sound::Say::default());
    let first = c.view.kind == 2;
    for n in 0..c.list.len() {
        let mine = c.mine == Some(n);
        let k = &mut c.list[n];
        let (p, q) = (k.place().as_vec3(), k.turn());
        let d = p.distance(eye.0);
        let seen = d < FAR && k.sunk < 2.5;
        if seen || k.seen { if let Ok((mut t, mut v)) = all.get_mut(k.root) { let to = Transform::from_translation(p).with_rotation(q); if *t != to { *t = to; } v.set_if_neq(if seen { Visibility::Inherited } else { Visibility::Hidden }); } }
        k.seen = seen;
        let volume = ear.volume();
        let (gain, pan) = if volume > 0.0 { ear.of(p + Vec3::Y, if matches!(k.ship, Ship::Boat(_)) { 12.0 } else { 26.0 }) } else { (0.0, 0.0) };
        let sides = |g: f32| { let g = g * volume; if mine { [g; 2] } else { [g * (1.0 - pan.max(0.0) * 0.6), g * (1.0 + pan.min(0.0) * 0.6)] } };
        let show = |v: bool| if v { Visibility::Inherited } else { Visibility::Hidden };
        let mut set = |e: Entity, on: bool| if let Ok((_, mut v)) = all.get_mut(e) { v.set_if_neq(show(on)); };
        let lit = |rotor: f64| dark && rotor > 0.02;
        match &k.ship {
            Ship::Heli(h) => {
                let r = h.rotor as f32;
                if r > 0.0 && gain * r > best[0] { best[0] = gain * r; (near.heli, near.dull, near.rotor, near.load) = (sides(if mine && first { 0.42 } else { 0.62 } * gain), (d / 260.0).min(1.0), r, h.load as f32); }
                if seen {
                    let [spin, tail, disc, blur] = k.parts.spin.unwrap();
                    set(k.parts.lamps, lit(h.rotor) && !h.wreck);
                    set(k.parts.blink, r > 0.05 && !h.wreck && (now * 1.1 + n as f32 * 0.37).fract() < 0.09);
                    set(k.parts.glass, !h.wreck || k.sunk > 0.0);
                    let fast = r > 0.62 && !h.wreck;
                    set(disc, fast); set(blur, r > 0.45 && !h.wreck);
                    set(spin, r < 0.8 || h.wreck); set(tail, r < 0.5 || h.wreck);
                    if r > 0.0 {
                        k.turn[0] = (k.turn[0] + dt * r * 38.0).rem_euclid(TAU);
                        k.turn[1] = (k.turn[1] + dt * r * 90.0).rem_euclid(TAU);
                        for (e, a) in [(spin, Quat::from_rotation_y(k.turn[0])), (disc, Quat::from_rotation_y(now * -2.3)), (tail, Quat::from_rotation_x(k.turn[1])), (blur, Quat::from_rotation_x(now * 3.1))] { if let Ok((mut t, _)) = all.get_mut(e) { t.rotation = a; } }
                    }
                }
            }
            Ship::Plane(a) => {
                let r = a.rotor as f32;
                if r > 0.02 && gain * r > best[2] { best[2] = gain * r; (near.plane, near.far, near.prop, near.work) = (sides(if mine && first { 0.4 } else { 0.55 } * gain * (r * 5.0).min(1.0)), (d / 320.0).min(1.0), r, a.load as f32); }
                if seen {
                    let [_, tail, _, blur] = k.parts.spin.unwrap();
                    set(k.parts.lamps, lit(a.rotor) && !a.wreck);
                    set(k.parts.blink, r > 0.05 && !a.wreck && (now * 1.1 + n as f32 * 0.37).fract() < 0.09);
                    set(k.parts.glass, !a.wreck || k.sunk > 0.0);
                    set(blur, r > 0.2 && !a.wreck);
                    set(tail, r < 0.6 || a.wreck);
                    if r > 0.001 {
                        k.turn[1] = (k.turn[1] + dt * r * 60.0).rem_euclid(TAU);
                        for (e, a) in [(tail, k.turn[1]), (blur, (now * 2.7).rem_euclid(TAU))] { if let Ok((mut t, _)) = all.get_mut(e) { t.rotation = Quat::from_rotation_z(a); } }
                    }
                }
            }
            Ship::Boat(b) => {
                let on = mine || k.flown();
                if on && gain > best[1] { best[1] = gain; (near.boat, near.gas, near.fast) = (sides(0.5 * gain), b.gas.abs() as f32, (b.speed().abs() / 14.0).min(1.0) as f32); }
                if seen { set(k.parts.lamps, dark && on); }
            }
        }
        if k.burnt != k.wreck() { // black after the fire, new again at home
            k.burnt = k.wreck();
            for (e, own) in k.parts.body.iter().zip(&c.skin) { if let Ok(mut m) = skins.get_mut(*e) { m.0 = if k.burnt && k.sunk == 0.0 { c.burnt.clone() } else { own.clone() }; } }
        }
    }
    // the last one keeps its tone while it fades
    if best[0] == 0.0 { (near.rotor, near.load, near.dull) = (say.rotor, say.load, say.dull); }
    if best[2] == 0.0 { (near.prop, near.work, near.far) = (say.prop, say.work, say.far); }
    if best[1] == 0.0 { (near.gas, near.fast) = (say.gas, say.fast); }
    if let Ok(p) = people.get(me.hero) && p.body.mode == Does::Glide { near.wind = ear.volume() * ((p.body.up_speed.powi(2) + p.body.speed.powi(2)).sqrt() / 45.0).clamp(0.05, 1.0) * 0.8; }
    else if let Some(n) = c.mine { near.wind = ear.volume() * (c.list[n].speed().length() / 50.0 - 0.15).clamp(0.0, 1.0) * 0.35; }
    *say = near;
    voice.0.say(near);
}

/// A canopy over everybody who hangs under one
fn canopies(mut commands: Commands, cloth: Res<Cloth>, people: Query<(Entity, &Person)>, mut all: Query<(Entity, &mut Transform, &Holder), With<Canopy>>) {
    for (e, mut t, of) in &mut all {
        let Some(b) = people.get(of.0).ok().map(|p| &p.1.body).filter(|b| b.mode == Does::Glide && b.swim.chute > 0.0) else { commands.entity(e).despawn(); continue };
        *t = over(b);
    }
    for (e, p) in &people { if p.body.mode == Does::Glide && p.body.swim.chute > 0.0 && all.iter().all(|a| a.2.0 != e) { commands.spawn((Canopy, Holder(e), Mesh3d(cloth.0.clone()), MeshMaterial3d(cloth.1.clone()), over(&p.body))); } }
}
#[derive(Component)]
struct Holder(Entity);
fn over(b: &Body) -> Transform {
    let c = b.swim.chute.clamp(0.02, 1.0);
    let wide = c * c * (3.0 - 2.0 * c);
    Transform::from_translation(b.root.0.as_vec3()).with_rotation(b.root.1).with_scale(Vec3::new(0.12 + 0.88 * wide, 0.5 + 0.5 * c, 0.2 + 0.8 * wide))
}

// ---------- the signs

#[derive(Component, Clone, Copy, PartialEq)]
enum Sign { Box, High, Unit, Fast, Whole }

fn hud_setup(mut commands: Commands, face: Res<Face>) {
    let shadow = TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.7) };
    commands.spawn((Sign::Box, Visibility::Hidden, GlobalZIndex(5), Edge::Right(24.0), BackgroundColor(PILL), Node { position_type: PositionType::Absolute, bottom: px(24), flex_direction: FlexDirection::Column, align_items: AlignItems::End, padding: UiRect::axes(px(16), px(10)), border_radius: BorderRadius::all(px(8)), ..default() })).with_children(|p| {
        p.spawn(Node { align_items: AlignItems::Baseline, column_gap: px(8), ..default() }).with_children(|p| { p.spawn((Sign::High, Text::new("0"), font(&face, 54.0), shadow)); p.spawn((Sign::Unit, Text::new("m"), font(&face, 17.0), TextColor(SOFT), shadow)); });
        p.spawn((Sign::Fast, Text::new(""), font(&face, 20.0), shadow));
        p.spawn(Node { width: px(150), height: px(5), margin: UiRect::top(px(7)), border_radius: BorderRadius::all(px(3)), ..default() }).insert(BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.18))).with_children(|p| { p.spawn((Sign::Whole, Node { width: percent(100), height: percent(100), border_radius: BorderRadius::all(px(3)), ..default() }, BackgroundColor(Color::srgb(0.35, 0.8, 0.5)))); });
    });
}

fn hud(crafts: Res<Crafts>, mut me: ResMut<Me>, people: Query<&Person>, mode: Res<State<Mode>>, (cover, bench): (Res<crate::ui::Cover>, Res<crate::view::Bench>), mut signs: Query<(&Sign, &mut Visibility, Option<&mut Text>, &mut Node, &mut BackgroundColor)>, mut was: Local<(i32, i32, i32, i32)>) {
    let ship = crafts.mine.map(|n| &crafts.list[n].ship);
    let show = ship.is_some() && *mode.get() == Mode::Playing && !cover.0 && !bench.on;
    if let Ok(p) = people.get(me.hero) && p.body.mode == Does::Glide && p.body.alive && me.hint.is_none() { me.hint = if p.body.swim.pack { Some("Bo‘sh joy: parashyutni ochish!") } else if p.body.swim.chute > 0.0 && crafts.hint > 0.0 { Some("W A S D: uchish. Endi shoshmang, manzara bepul") } else { None }; }
    let now = match ship { Some(Ship::Heli(h)) => (h.above.round() as i32, (h.flat() * 3.6).round() as i32, h.health.ceil() as i32, -1), Some(Ship::Plane(a)) => (a.above.max(0.0).round() as i32, (a.flat() * 3.6).round() as i32, a.health.ceil() as i32, (a.gas * 20.0).round() as i32 * 5), Some(Ship::Boat(b)) => (-1, (b.speed().abs() * 3.6).round() as i32, 100, -1), None => *was };
    let change = now != *was;
    *was = now;
    for (s, mut v, text, mut node, mut back) in &mut signs {
        if *s == Sign::Box { v.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden }); }
        if !change { continue; }
        match (s, text) {
            (Sign::High, Some(mut t)) => t.0 = if now.0 < 0 { now.1.to_string() } else { now.0.to_string() },
            (Sign::Unit, Some(mut t)) => t.0 = if now.0 < 0 { "km/soat".into() } else { "m balandlik".into() },
            (Sign::Fast, Some(mut t)) => t.0 = if now.0 < 0 { "Motorli qayiq".into() } else if now.3 < 0 { format!("{} km/soat", now.1) } else { format!("{} km/soat, gaz {} %", now.1, now.3) },
            (Sign::Whole, _) => { node.width = percent(now.2.clamp(0, 100)); back.0 = if now.2 < 20 { Color::srgb(0.9, 0.2, 0.15) } else if now.2 < 45 { Color::srgb(0.95, 0.65, 0.15) } else { Color::srgb(0.35, 0.8, 0.5) }; }
            _ => {}
        }
    }
}
