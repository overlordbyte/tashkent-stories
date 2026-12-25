//! The metro: halls and trains, riding along, the plan of the lines. Where trains are and what can be stood on is worked out in `shared::metro`;
//! `stage` draws it, `riders` are the other passengers, `screen` what is written, `sound` what is heard.

pub mod holes;
mod riders;
mod screen;
mod sound;
mod stage;
mod tour;

pub use screen::Chart;
pub use tour::Tour;

use crate::car::{Driving, Paused};
use crate::city::Town;
use crate::lan::{Guest, Net};
use crate::pak::Parts;
use crate::people::{Moves, People, Person, body::Mode, hero::Me};
use crate::view::Chase;
use bevy::math::DVec3;
use bevy::prelude::*;
use serde::Deserialize;
use shared::metro::{Along, Floor, Hold, Line, Metro, Part, Place, SEAT_X, SEATS, Station};
use std::collections::HashMap;
use shared::net::RideState;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::LazyLock;

// ---------- from the pack

#[derive(Deserialize)]
struct Head { lines: Vec<LineHead>, stations: Vec<StationHead>, map: Sheet, #[cfg(test)] tests: Vec<[f64; 14]> }
#[derive(Deserialize)]
struct LineHead { name: String, color: String, ds: f64, points: usize, heights: usize, #[serde(skip)] track: (Vec<[f64; 2]>, Vec<f64>) }
#[derive(Deserialize)]
struct StationHead { name: String, line: usize, s: f64, e: f64, change: i32, x: f64, z: f64, turn: f64, y: f64, hall: f64, z0: f64, gate: f64, floors: Vec<FloorHead>, exits: Vec<ExitHead>, blocks: Vec<[f64; 6]>, posts: Vec<[f64; 5]>, light: Lights }
#[derive(Deserialize)]
struct FloorHead { id: String, x: [f64; 2], z: [f64; 2], y: [f64; 2], along: String, high: f64, open: [f64; 4] }
#[derive(Deserialize)]
struct ExitHead { floor: usize, out: [f64; 2] }
/// The lamps of a platform: x, height, z, strength; they repeat every 6.4 m
#[derive(Deserialize)]
struct Lights { lamps: Vec<[f32; 4]>, warm: f32, dim: f32, y: f32, post: [f32; 2], z0: f32, green: bool, /// where the entrance hall begins
    #[serde(skip)] hall_z: f32 }
/// The drawn plan of the lines: its size, and of each station the point and the box of its name
#[derive(Deserialize)]
struct Sheet { size: [f32; 2], spots: Vec<[f32; 6]> }

/// The font has no letter turned comma
fn plain(s: &str) -> String { s.replace(['ʻ', 'ʼ'], "‘") }

static HEAD: LazyLock<Head> = LazyLock::new(|| {
    let mut p = Parts::<Head>::open("metro/net");
    for i in 0..p.head.lines.len() {
        let l = &p.head.lines[i];
        let track = (p.floats(l.points).as_chunks::<2>().0.iter().map(|a| a.map(f64::from)).collect(), p.floats(l.heights).into_iter().map(f64::from).collect());
        p.head.lines[i].track = track;
        p.head.lines[i].name = plain(&p.head.lines[i].name);
    }
    for s in &mut p.head.stations { s.light.hall_z = s.z0 as f32; s.name = plain(&s.name); }
    p.head
});

/// All of it. Stairs that would come out beyond the edge of the city (`low` to `high`) are shut.
pub fn open(low: [f64; 2], high: [f64; 2]) -> Metro {
    let h = &*HEAD;
    let stations: Vec<Station> = h.stations.iter().map(|s| {
        let floors = s.floors.iter().map(|f| Floor {
            part: match f.id.as_str() { "platform" => Part::Platform, "stairs" => Part::Stairs, "hall" => Part::Hall, "corridor" => Part::Corridor, "exit" => Part::Exit, n => panic!("a floor called {n}") },
            x: f.x, z: f.z, y: f.y, along: match f.along.as_str() { "x" => Along::X, "z" => Along::Z, _ => Along::Flat }, high: f.high, open: f.open,
        }).collect();
        let mut o = Station::new(s.name.clone(), s.line, usize::try_from(s.change).ok(), s.e, [s.x, s.z], s.turn, s.y, s.hall, s.gate, floors, s.exits.iter().map(|q| (q.floor, q.out)).collect(), s.blocks.clone(), s.posts.clone());
        o.open = o.exits.iter().all(|q| [q.mid, q.top].iter().all(|p| (0..2).all(|k| p[k] > low[k] + 25.0 && p[k] < high[k] - 25.0)));
        o
    }).collect();
    let lines = h.lines.iter().enumerate().map(|(i, l)| {
        let mut own: Vec<(usize, f64)> = h.stations.iter().enumerate().filter(|s| s.1.line == i).map(|(k, s)| (k, s.s)).collect();
        own.sort_by(|a, b| a.1.total_cmp(&b.1));
        let colour = u32::from_str_radix(l.color.trim_start_matches('#'), 16).expect("colour of a line");
        Line::new(l.name.clone(), [(colour >> 16) as u8, (colour >> 8) as u8, colour as u8], l.ds, l.track.0.clone(), l.track.1.clone(), own.iter().map(|s| s.0).collect(), own.iter().map(|s| s.1).collect())
    }).collect();
    Metro::new(lines, stations)
}

// ---------- the clock and riding along

/// The seconds that the timetable goes by; the same in every game of a network
#[derive(Resource)]
pub struct Clock(pub f64);
const MORNING: f64 = 36000.0;
/// Below this height the street cannot be seen: the halls with the gates are above it, the platforms below
pub const DEEP: f64 = -6.0;
/// The light of the metro is set
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Lit;
/// How far the daylight is gone at this height: 0 in the street, 1 in a hall. The garage below the city has its own light
pub fn depth(y: f32) -> f32 { if y < GARAGE as f32 { 0.0 } else { stage::smooth(-0.7, -4.2, y) } }

/// Where the player looks at the metro from, and in which part of it they are
#[derive(Resource, Default)]
struct Here { at: Option<DVec3>, place: Option<Place> }

/// Somebody in a train. `seat`: on a bench, at which side of the car
#[derive(Clone, Copy)]
pub struct Rides { hold: Hold, seat: Option<f64> }
/// Everybody in trains
#[derive(Resource, Default)]
pub struct Aboard(HashMap<Entity, Rides>);

impl Aboard {
    /// The free place on a bench next to a point of a car
    fn bench(&self, h: &Hold) -> Option<(f64, f64)> {
        let side = if h.x < 0.0 { -1.0 } else { 1.0 };
        // guests from the network have no seat of their own here, they are just as far out as one who sits
        let taken = |z: f64| self.0.values().any(|r| (r.seat == Some(side) || r.seat.is_none() && (r.hold.x - side * SEAT_X).abs() < 0.04) && (r.hold.line, r.hold.train, r.hold.car) == (h.line, h.train, h.car) && (r.hold.z - z).abs() < 0.55);
        SEATS.iter().filter(|[a, b]| h.z > a - 0.35 && h.z < b + 0.35).find_map(|[a, b]| [0.0, 0.55, -0.55, 1.1, -1.1].iter().map(|o| (h.z + o).clamp(*a, *b)).find(|z| !taken(*z))).map(|z| (side, z))
    }
    fn sit(&mut self, e: Entity, p: &mut Person, moves: &Moves, metro: &Metro, h: Hold, side: f64, z: f64) {
        let hold = Hold { x: side * SEAT_X, y: 0.0, z, ..h };
        self.0.insert(e, Rides { hold, seat: Some(side) });
        (p.body.pinned, p.body.act) = (true, Some(moves.0.sit));
        (p.body.speed, p.body.velocity) = (0.0, Vec3::ZERO);
        seated(p, metro, &hold, side);
    }
    fn stand(&mut self, e: Entity, p: &mut Person, metro: &Metro) {
        (p.body.pinned, p.body.act) = (false, None);
        let Some(r) = self.0.get_mut(&e) else { return };
        let Some(side) = r.seat.take() else { return };
        r.hold.x = side * 0.3;
        let [x, y, z] = metro.carry(&r.hold).0;
        p.body.place = DVec3::new(x, y, z);
    }
}
/// On a bench: the back to the wall
fn seated(p: &mut Person, metro: &Metro, h: &Hold, side: f64) {
    let ([x, y, z], _) = metro.carry(h);
    p.body.place = DVec3::new(x, y, z);
    p.body.heading = metro.trains[h.line][h.train].cars[h.car].turn as f32 - side as f32 * FRAC_PI_2;
}

/// What the network is told about somebody in a train
pub fn told(aboard: &Aboard, e: Entity, heading: f32) -> Option<RideState> {
    let r = aboard.0.get(&e)?;
    let h = &r.hold;
    Some(RideState { line: h.line as u8, train: h.train as u8, car: h.car as u8, at: [h.x as f32, h.y as f32, h.z as f32], heading: turn_of(heading - h.turn as f32), sits: r.seat.is_some() })
}
/// And where that is now: place, heading
pub fn guest(metro: &Metro, r: &RideState) -> Option<(DVec3, f32)> {
    let (line, train, car) = (r.line as usize, r.train as usize, r.car as usize);
    let turn = metro.trains.get(line)?.get(train)?.cars.get(car)?.turn;
    let [x, y, z] = r.at.map(f64::from);
    Some((DVec3::from_array(metro.carry(&Hold { line, train, car, x, y, z, turn }).0), turn_of(turn as f32 + r.heading)))
}
fn turn_of(a: f32) -> f32 { (a + PI).rem_euclid(TAU) - PI }

/// It is known who stands in which car
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Gripped;

pub struct MetroPlugin;
impl Plugin for MetroPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Clock(MORNING)).init_resource::<Here>().init_resource::<Aboard>()
            .add_systems(Update, run.after(Driving).before(People::Think))
            .add_systems(Update, sit.run_if(resource_exists::<Me>).after(People::Think).before(People::Move))
            .add_systems(Update, (grip.in_set(Gripped), here).chain().in_set(People::After).before(stage::Drawn));
        stage::plugin(app);
        riders::plugin(app);
        screen::plugin(app);
        sound::plugin(app);
        tour::plugin(app);
    }
}

/// All trains go on, and everybody in them with them
fn run(time: Res<Time>, net: Res<Net>, mut clock: ResMut<Clock>, mut town: ResMut<Town>, mut aboard: ResMut<Aboard>, me: Option<Res<Me>>, mut chase: ResMut<Chase>, mut people: Query<&mut Person>) {
    let dt = time.delta_secs_f64();
    clock.0 += dt;
    if let Some(told) = net.clock() {
        let off = MORNING + told - clock.0;
        clock.0 += if off.abs() > 1.5 { off } else { off * (dt * 1.5).min(1.0) };
    }
    town.metro.run(clock.0);
    let metro = &town.metro;
    aboard.0.retain(|e, r| {
        let Ok(mut p) = people.get_mut(*e) else { return false };
        let (to, turn) = metro.carry(&r.hold);
        let to = DVec3::from_array(to);
        if me.as_ref().is_some_and(|m| m.hero == *e) { chase.carried((to - p.body.place).as_vec3(), turn as f32); }
        p.body.carried(to, turn as f32);
        r.hold.turn = metro.trains[r.hold.line][r.hold.train].cars[r.hold.car].turn;
        true
    });
}

/// After everybody moved: who stands in which car, and where in it
fn grip(town: Res<Town>, mut aboard: ResMut<Aboard>, mut people: Query<(Entity, &mut Person)>) {
    let metro = &town.metro;
    for (e, mut p) in &mut people {
        if p.body.place.y > -3.0 || p.body.in_car() { if aboard.0.remove(&e).is_some_and(|r| r.seat.is_some()) { (p.body.pinned, p.body.act) = (false, None); } continue; }
        if let Some(r) = aboard.0.get(&e) && let Some(side) = r.seat {
            if p.body.mode == Mode::Walk && p.body.alive { seated(&mut p, metro, &r.hold, side); continue; }
            aboard.stand(e, &mut p, metro);
        }
        match metro.hold(p.body.place.to_array()) { Some(hold) => { aboard.0.insert(e, Rides { hold, seat: None }); } None => { aboard.0.remove(&e); } }
    }
}

/// The hall of the garage is far below this height, and no part of the metro
pub const GARAGE: f64 = -200.0;

fn here(town: Res<Town>, me: Option<Res<Me>>, chase: Res<Chase>, people: Query<&Person>, mut here: ResMut<Here>) {
    let p = me.and_then(|m| people.get(m.hero).ok()).map(|p| (p.body.place, p.body.in_car()));
    here.at = p.map(|p| chase.post.first().map_or(p.0, |e| DVec3::new(e[0] as f64, e[1] as f64 - 1.5, e[2] as f64)));
    if let Some(p) = &mut here.at && p.y < GARAGE { p.y = 0.0; }
    here.place = p.filter(|p| !p.1).and_then(|(p, _)| town.metro.place(p.x, p.y, p.z));
}

/// F takes the free place on the bench next to the player, and gets up again; walking gets up as well
fn sit(time: Res<Time>, town: Res<Town>, moves: Res<Moves>, paused: Res<Paused>, chart: Res<Chart>, mut me: ResMut<Me>, mut aboard: ResMut<Aboard>, mut chase: ResMut<Chase>, mut people: Query<&mut Person, Without<Guest>>, mut since: Local<f32>) {
    let hero = me.hero;
    let (Ok(mut p), Some(r)) = (people.get_mut(hero), aboard.0.get(&hero).copied()) else { return };
    let still = paused.0 || chart.open;
    *since += time.delta_secs();
    if r.seat.is_some() {
        if me.act || *since > 0.6 && !still && (p.want.go.length() > 0.1 || p.want.jump) { aboard.stand(hero, &mut p, &town.metro); return; }
        p.want = default();
        me.hint = Some("F: turish     E: metro sxemasi");
        return;
    }
    if !p.body.free() { return; }
    let Some((side, z)) = aboard.bench(&r.hold) else { me.hint = Some("E: metro sxemasi"); return };
    me.hint = Some("F: o‘tirish     E: metro sxemasi");
    if !me.act { return; }
    aboard.sit(hero, &mut p, &moves, &town.metro, r.hold, side, z);
    p.want = default();
    *since = 0.0;
    chase.look(p.body.heading + 2.45, 0.1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::physics::World as _;

    fn all() -> Metro { open([-7460.0; 2], [7460.0; 2]) }

    /// The same trains at the same time as on the site
    #[test]
    fn runs_by_the_timetable_of_the_site() {
        let m = all();
        assert!(HEAD.tests.len() >= 100);
        for t in &HEAD.tests {
            let [line, i, now, s, dir, v, open, left, next, side, x, y, z, wait] = *t;
            let l = &m.lines[line as usize];
            let r = l.train(i as usize, now);
            let p = l.on(&r, r.s);
            for (what, a, b, much) in [("s", r.s, s, 0.05), ("way", r.dir, dir, 0.0), ("speed", r.v, v, 0.01), ("doors", r.open, open, 0.01), ("left", r.left, left, 0.02), ("next", r.next as f64, next, 0.0), ("side", r.side, side, 0.0), ("x", p.x, x, 0.1), ("y", p.y, y, 0.05), ("z", p.z, z, 0.1)] { assert!((a - b).abs() <= much, "{what}: {a}, on the site {b}, in {t:?}"); }
            let k = ((now - 1000.0) / 37.31).round() as usize;
            let w = l.wait(k % l.stations.len(), if k % 2 == 1 { 1.0 } else { -1.0 }, now);
            assert!(if wait > 1e8 { w.is_none() } else { w.is_some_and(|w| (w - wait).abs() < 0.02) }, "waits {w:?}, on the site {wait}");
        }
    }

    /// From the pavement over every exit of every station down to the platform, step by step, and nothing stops the walk
    #[test]
    fn every_stairway_leads_to_its_platform() {
        let m = all();
        let city = shared::city::City::new([-7460.0; 2], [7460.0; 2]);
        let g = shared::metro::Ground { city: &city, metro: &m, vault: &shared::vault::Vault::default() };
        println!("{} stations open", m.stations.iter().filter(|s| s.open).count());
        assert_eq!(m.stations.iter().filter(|s| s.open).count(), 31);
        for (i, s) in m.stations.iter().enumerate().filter(|s| s.1.open) {
            for e in 0..s.exits.len() {
                let way = tour::way_down(&m, i, e);
                let (mut p, mut y) = (DVec3::new(way[0][0], 0.0, way[0][1]), 0.0);
                for (n, to) in way.iter().enumerate() {
                    let mut t = 0;
                    while (p.x - to[0]).hypot(p.z - to[1]) > 0.35 {
                        t += 1;
                        assert!(t < 4000, "{} exit {e}: stuck at {:?} y {y:.1} on the way to {n} {:?}, {way:?}", s.name, s.local(p.x, p.z), s.local(to[0], to[1]));
                        let d = DVec3::new(to[0] - p.x, 0.0, to[1] - p.z).normalize() * 0.05;
                        p += d;
                        if let Some(h) = g.collide(p.x, p.z, 0.27, y + 0.9) { (p.x, p.z) = (h.x, h.z); }
                        let now = g.height_at(p.x, p.z, y);
                        assert!((now - y).abs() < 0.45, "{} exit {e}: a step of {:.2} m at {:?}", s.name, now - y, s.local(p.x, p.z));
                        y = now;
                    }
                }
                assert!((y - s.y).abs() < 0.05, "{} exit {e}: ends at {y}", s.name);
            }
        }
    }

    /// Who stands in a car stays in the same place of it for a whole round of the train
    #[test]
    fn nobody_shifts_in_a_moving_train() {
        let mut m = all();
        m.run(5000.0);
        let c = m.trains[1][2].cars[1];
        let [x, z] = c.world(0.4, 2.0);
        let mut p = [x, c.floor, z];
        for i in 0..60 * 400 {
            let h = m.hold(p).unwrap_or_else(|| panic!("fell out after {i} pictures"));
            assert!((h.x - 0.4).abs() < 1e-3 && (h.z - 2.0).abs() < 1e-3, "{h:?}");
            m.run(5000.0 + i as f64 / 60.0);
            p = m.carry(&h).0;
        }
    }
}
