//! Police, by the rules of `public/city/police/police.js` of the browser game: stars for breaking the rules, patrols that chase, officers who write a fine on
//! their tablet or arrest, police cars that can be stolen. Every game looks after the patrols that follow its own player; the others see them over the network
//! like any other vehicle and person (`lan.rs`).
//! Other modules reach it as the resource `Police`: `stars`, `crime(points, at_least, text)`, `clear()`, `say(text, seconds)`.
//! `patrol` runs before the vehicles move, `officers` before the people do, `hear` after both: it finds out what the player did.

mod beat;
mod hud;
mod tour;
mod walk;

pub use tour::Tour;
pub use walk::Officer;
use crate::car::{self, KINDS, Mine, Numbers, OWN_COLOUR, Ride, Robot, Vehicle};
use crate::city::Town;
use crate::lan::{Guest, Net, Remote};
use crate::look::{Solid, solid};
use crate::arms::Violence;
use crate::missions::{Ways, hud::Show, save::{Save, som}};
use crate::people::{self, Dice, Moves, People, Person, Claimed, body::{self, Mode, Pace, Seat, Want}, hero::Me, looks::{Looks, OFFICER}, pavement, theft::Stolen};
use crate::traffic::{Borrowed, Streets};
use crate::view::Chase;
use bevy::camera::primitives::{Frustum, Sphere as Ball};
use bevy::ecs::system::SystemParam;
use bevy::math::DVec3;
use bevy::prelude::*;
use shared::lanes::{Light, Phase};
use shared::nav::{Nav, Route};
use shared::net::Key;
use shared::physics::{Controls, World as _};
use shared::pursuit::{Chaser, Trail};
use std::collections::{HashMap, HashSet};
use std::f32::consts::{PI, TAU};
pub(crate) use beat::along;
pub(crate) use walk::{flat, gap};

/// Patrols for each number of stars
const UNITS: [usize; 6] = [1, 1, 2, 3, 4, 5];
/// Seconds out of sight after which they give up
const HIDE: [f32; 6] = [0.0, 12.0, 18.0, 26.0, 36.0, 48.0];
/// So‘m for each star
const FINE: u64 = 150_000;
/// Seconds an officer needs to fill in the form
const WRITE: f32 = 4.5;
/// A patrol that sees the player faster than this gives a star, metres a second
const FAST: f32 = 90.0 / 3.6;
/// Officers on foot at the same time
const ON_FOOT: usize = 2;

pub(crate) fn wrap(a: f32) -> f32 { a.sin().atan2(a.cos()) }
pub(crate) fn ahead(h: f32) -> DVec3 { DVec3::new(h.sin() as f64, 0.0, h.cos() as f64) }
/// To the left of somebody who looks that way
pub(crate) fn left(h: f32) -> DVec3 { DVec3::new(h.cos() as f64, 0.0, -h.sin() as f64) }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Job { Patrol, Chase, Block, Leave }

/// The vehicle of a patrol of this game
#[derive(Component)]
pub struct Beat;

struct Unit {
    id: u32, car: Entity, job: Job, pilot: Chaser, route: Option<Route>, route_t: f32, slot: usize, age: f32,
    /// The officer who is on foot, and the one at the wheel; `out` once he has got out
    man: Option<Entity>, rider: Option<Entity>, out: bool,
    sight: bool, goal: Option<[f64; 2]>, goal_t: f32, lost: f32, ask: f32, held: f32, home: f32, grab: f32, by: f32, door: f32, gone: f32,
    /// as last seen
    at: Vehicle, speed: f32,
}
struct Ticket { unit: u32, t: f32 }
struct Bust { t: f32, side: f32, moved: bool, note: String }
struct Strip { e: Entity, at: DVec3, heading: f32, long: f32, t: f32, said: bool }
/// An officer whose car is gone
struct Stray { man: Entity, /// Who took it; None is the own player
    thief: Option<Entity>, t: f32, grab: f32, gone: f32 }
/// Where the player was seen last
#[derive(Clone, Copy, Default)]
struct Last { at: DVec3, heading: f32, speed: f32 }
/// A red light in front of the player
struct Line { at: DVec3, way: DVec3, light: Light, group: usize, before: bool }

#[derive(Resource)]
pub struct Police {
    pub stars: u8, /// not while a round of a game with friends goes on, for example
    pub enabled: bool,
    heat: f32, seen: bool, hidden: f32, chase: f32, clock: f32, look: f32, turn: usize, plan: f32, wait: f32, block: f32, frame: u32, ids: u32, dice: Dice,
    units: Vec<Unit>, strays: Vec<Stray>, trail: Trail, last: Last, prev: Option<DVec3>, ticket: Option<Ticket>, bust: Option<Bust>, strip: Option<Strip>,
    /// Police cars that the player has stolen
    stolen: Vec<Entity>, hint: f32,
    /// Out of this one the player has just dragged the officer, and when
    dragged: Option<(Entity, f32)>,
    /// The player can be blamed: alive, free, and not only a passenger. `driver`: stars of whoever drives them
    guilty: bool, driver: u8,
    fallen: HashMap<Entity, bool>, was: HashMap<Entity, Vec3>, hit: f32, line: Option<Line>, line_t: f32,
    text: (String, f32), pop: f32,
    /// The player is behind closed doors (bank/): nobody sees them, the stars stay, and what they do there is not counted
    pub sealed: bool, /// places before that door, with a heading, where the patrols drive to
    pub siege: Vec<[f64; 3]>, /// put them there at once
    pub gather: bool, /// an officer who is not one of the patrols has caught the player
    pub nab: bool,
    /// For trying the game out: so many seconds after the start so many stars
    pub trial: Option<(f32, u8)>,
}
impl Default for Police {
    fn default() -> Self {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |t| t.subsec_nanos());
        Police { stars: 0, enabled: true, heat: 0.0, seen: false, hidden: 0.0, chase: 0.0, clock: 0.0, look: 0.0, turn: 0, plan: 0.0, wait: 6.0, block: 20.0, frame: 0, ids: 0, dice: Dice::new(seed),
            units: Vec::new(), strays: Vec::new(), trail: Trail::default(), last: Last::default(), prev: None, ticket: None, bust: None, strip: None, stolen: Vec::new(), hint: 0.0, dragged: None, guilty: false, driver: 0,
            fallen: HashMap::new(), was: HashMap::new(), hit: 9.0, line: None, line_t: 0.0, text: (String::new(), 0.0), pop: 0.0, sealed: false, siege: Vec::new(), gather: false, nab: false, trial: None }
    }
}
impl Police {
    /// The player broke a rule. `points` add up to stars; there are at least `least` of them afterwards
    pub fn crime(&mut self, points: f32, least: u8, text: &str) {
        if !self.enabled || !self.guilty || self.sealed || self.bust.is_some() { return; }
        let was = self.stars;
        self.heat = (self.heat + points).max(least as f32).min(5.0);
        self.stars = self.stars.max((self.heat + 1e-4) as u8);
        self.hidden = 0.0;
        if self.stars > was {
            info!("police: {} stars, {text}", self.stars);
            if was == 0 { (self.chase, self.block, self.wait) = (0.0, 14.0, 0.0); }
            self.pop = 0.4;
            if !text.is_empty() { self.say(text, 3.5); }
        }
    }
    /// They let the player be
    pub fn clear(&mut self) {
        (self.ticket, self.heat, self.stars, self.hidden) = (None, 0.0, 0, 0.0);
        self.trail.clear();
        for u in &mut self.units { u.job = Job::Leave; }
    }
    pub fn say(&mut self, text: &str, seconds: f32) { self.text = (text.into(), seconds); }
    /// The player has been arrested and is not let go yet
    pub fn holds(&self) -> bool { self.bust.is_some() }
    /// The alarm of the bank: counts although the player is sealed off
    pub fn alarm(&mut self, least: u8, text: &str) { let was = std::mem::replace(&mut self.sealed, false); self.crime(0.0, least, text); self.sealed = was; }
    /// Somebody in this vehicle or on foot saw it happen
    fn watched(&self) -> bool { self.units.iter().any(|u| u.sight && u.age > 0.2) }
    /// What is told to the user about being chased
    fn searching(&self) -> bool { self.stars > 0 && self.hidden > 1.5 }
}

/// What a spike strip is drawn with
#[derive(Resource)]
struct Props { strip: Handle<Mesh>, teeth: Handle<Mesh>, black: Handle<Solid>, steel: Handle<Solid> }
const STRIP: f32 = 9.0;

pub struct PolicePlugin;
impl Plugin for PolicePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Police>().add_systems(Startup, setup.after(crate::look::setup).after(crate::city::start))
            .add_systems(Update, (beat::patrol, tour::tour.run_if(resource_exists::<Tour>)).chain().before(car::Driving))
            .add_systems(Update, beat::officers.in_set(People::Think))
            .add_systems(Update, hear.after(People::Move).after(crate::arms::Fight).in_set(People::After));
        hud::plugin(app);
    }
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut store: ResMut<Assets<Solid>>) {
    let mut teeth: Option<Mesh> = None;
    for i in 0..(STRIP / 0.12) as usize * 2 {
        let t = Mesh::from(Cone { radius: 0.022, height: 0.09 }.mesh().resolution(5)).translated_by(Vec3::new(-STRIP / 2.0 + 0.06 + (i / 2) as f32 * 0.12, 0.06, if i % 2 == 0 { -0.08 } else { 0.08 }));
        if let Some(m) = &mut teeth { m.merge(&t).unwrap(); } else { teeth = Some(t); }
    }
    commands.insert_resource(Props {
        strip: meshes.add(Cuboid::new(STRIP, 0.05, 0.34)), teeth: meshes.add(teeth.unwrap()),
        black: store.add(solid(StandardMaterial { base_color: Color::srgb_u8(0x1a, 0x1b, 0x1d), perceptual_roughness: 0.6, metallic: 0.5, ..default() })),
        steel: store.add(solid(StandardMaterial { base_color: Color::srgb_u8(0xc9, 0xce, 0xd3), perceptual_roughness: 0.3, metallic: 0.9, ..default() })),
    });
}

/// The player as the police see them
#[derive(Clone, Copy)]
struct Target { e: Entity, at: DVec3, heading: f32, /// along, and over the ground
    speed: f32, velocity: Vec3, car: Option<Entity>, drives: Option<Entity>, alive: bool, mode: Mode, width: f32 }
impl Target {
    fn of(me: &Me, p: &Person, ride: Option<&Ride>) -> Target {
        let b = &p.body;
        let car = me.rides.filter(|_| b.in_car() && ride.is_some());
        let (at, heading, velocity, width) = match ride { Some(r) if car.is_some() => (r.vehicle.place, r.vehicle.heading, r.vehicle.speed, r.vehicle.size.x), _ => (b.chest().with_y(b.place.y), b.heading, b.velocity, 0.6) };
        Target { e: me.hero, at, heading, speed: velocity.with_y(0.0).length(), velocity, car, drives: me.drives.filter(|_| car.is_some()), alive: b.alive, mode: b.mode, width }
    }
}

/// What the player has done in this step
fn hear(time: Res<Time>, mut fights: MessageReader<Violence>, me: Option<Res<Me>>, mut p: ResMut<Police>, mut streets: ResMut<Streets>, rides: Query<(Entity, &Ride, Option<&Mine>, Has<Remote>)>, people: Query<(Entity, &Person)>) {
    let p = &mut *p;
    let Some(me) = me else { return };
    let dt = time.delta_secs();
    p.hit += dt;
    let own = me.drives.and_then(|e| rides.get(e).ok());
    // ---------- shots and blows. A load of shot counts once
    let mut hurt: HashMap<Option<Entity>, bool> = HashMap::new();
    for v in fights.read().filter(|v| v.by == me.hero) { *hurt.entry(v.to).or_default() |= v.dead; }
    for (to, dead) in hurt {
        let Some(e) = to else { p.crime(0.15, 1, "O‘q ovozi eshitildi, politsiya yo‘lda"); continue };
        let cop = people.get(e).is_ok_and(|q| q.1.look == *OFFICER);
        if cop { // whoever is hit lets go, and the others keep back for a moment
            for u in &mut p.units { u.grab = if u.man == Some(e) { -2.5 } else { u.grab.min(0.0) - 1.0 }; }
            for s in &mut p.strays { s.grab = if s.man == e { -2.5 } else { s.grab.min(0.0) - 1.0 }; }
        }
        p.crime(if dead { 1.0 } else { 0.4 }, if cop { 3 } else if dead { 2 } else { 1 }, if cop && dead { "Politsiyachi halok bo‘ldi" } else if cop { "Politsiyachiga hujum qildingiz" } else { "Hujum qildingiz, politsiya yo‘lda" });
    }
    // ---------- somebody was run over
    let mut here = HashSet::new();
    for (e, q) in &people {
        let b = &q.body;
        if e == me.hero { continue; }
        here.insert(e);
        let down = !b.alive || b.mode == Mode::Fall;
        let cop = q.look == *OFFICER;
        match p.fallen.get(&e).copied() {
            None if down => {
                let by = own.is_some_and(|(_, r, ..)| { let v = &r.vehicle; let d = v.inside(b.chest()) - Vec3::Z * v.mid; let fast = v.speed.length().max(p.was.get(&me.drives.unwrap()).map_or(0.0, |s| s.length())); fast > 8.0 / 3.6 && d.x.abs() < v.size.x / 2.0 + 1.3 && d.z.abs() < v.size.y / 2.0 + 1.6 + fast * dt });
                if by && cop { p.crime(if b.alive { 0.4 } else { 1.0 }, if b.alive { 2 } else { 3 }, if b.alive { "Politsiyachiga hujum qildingiz" } else { "Politsiyachi halok bo‘ldi" }); }
                else if by { p.crime(if b.alive { 0.7 } else { 1.0 }, if b.alive { 1 } else { 2 }, if b.alive { "Piyodani urdingiz, politsiya qidiryapti" } else { "Odamni urib yubordingiz, politsiya qidiryapti" }); }
                p.fallen.insert(e, by && b.alive);
            }
            // did not survive it
            Some(true) if !b.alive => { p.fallen.insert(e, false); if cop { p.crime(0.6, 3, "Politsiyachi halok bo‘ldi"); } else { p.crime(0.3, 2, "Odamni urib yubordingiz, politsiya qidiryapti"); } }
            Some(_) if b.alive && b.mode == Mode::Walk => { p.fallen.remove(&e); }
            _ => {}
        }
    }
    p.fallen.retain(|e, _| here.contains(e));

    if let Some((e, r, Some(m), _)) = own {
        // ---------- another car was hit
        let was = p.was.get(&e).copied().unwrap_or(r.vehicle.speed);
        for o in m.touches(time.elapsed_secs_f64()) {
            let Ok((_, q, ..)) = rides.get(o) else { continue };
            let way = (q.vehicle.place - r.vehicle.place).as_vec3().normalize_or_zero();
            let (out, his) = (was.dot(way), -p.was.get(&o).copied().unwrap_or(q.vehicle.speed).dot(way));
            if KINDS[q.kind as usize].entry.police() { if p.hit > 1.5 && out > 2.5 && out > his && out + his > 3.5 && !p.stolen.contains(&o) { p.hit = 0.0; p.crime(0.34, 1, "Politsiya mashinasiga urildingiz"); } }
            else if p.hit > 3.0 && out > 4.0 && out > his && was.length() > 5.0 && p.watched() { p.hit = 0.0; p.crime(0.35, 1, "Mashinaga urildingiz, patrul ko‘rdi"); }
        }
        // ---------- a red light
        let v = &r.vehicle;
        let nose = v.place + ahead(v.heading) * 1.6;
        if let Some(l) = &mut p.line {
            let along = (nose - l.at).dot(l.way);
            let red = l.light.phase(streets.traffic.clock, l.group) == Phase::Red;
            if along > 0.0 && l.before {
                l.before = false;
                let beside = (nose - l.at - l.way * along).with_y(0.0).length();
                if red && r.pedals().is_none() && beside < 9.0 && v.speed.length() > 2.0 && p.watched() { p.crime(0.4, 1, "Qizil chiroqdan o‘tdingiz, patrul ko‘rdi"); }
            } else if along <= 0.0 { l.before = true; }
        }
        p.line_t -= dt;
        if p.line_t <= 0.0 && p.line.as_ref().is_none_or(|l| !l.before || (nose - l.at).length() > 60.0) {
            p.line_t = 0.15;
            p.line = streets.traffic.net.nearest(v.place.x, v.place.z, v.heading as f64, 6.0).and_then(|(lane, s, ..)| {
                let q = lane.stops.iter().filter(|q| q.s > s + 1.6 && q.s < s + 50.0).min_by(|a, b| a.s.total_cmp(&b.s))?;
                let o = lane.line.at(q.s);
                Some(Line { at: DVec3::new(o.x, 0.0, o.z), way: DVec3::new(o.dx, 0.0, o.dz), light: q.light, group: q.group, before: true })
            });
        }
    } else { p.line = None; }
    p.was = rides.iter().map(|(e, r, ..)| (e, r.vehicle.speed)).collect();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stars_add_up() {
        let mut p = Police { guilty: true, ..default() };
        p.crime(0.4, 1, "");
        assert_eq!(p.stars, 1);
        for _ in 0..5 { p.crime(0.4, 1, ""); }
        assert_eq!(p.stars, 3);
        p.crime(9.0, 1, "");
        assert_eq!(p.stars, 5);
        p.clear();
        assert_eq!((p.stars, p.heat), (0, 0.0));
        p.guilty = false;
        p.crime(1.0, 3, "");
        assert_eq!(p.stars, 0);
    }
}
