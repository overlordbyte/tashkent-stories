//! People and cars with a part in a mission: they wait, turn to the player, walk up to a car, ride in it, run off, drive.

use super::chime::{Chimes, Tune};
use crate::car::{self, Auto, Mine, MissionCar, Numbers, Paused, Ride, Robot};
use crate::city::Town;
use crate::people::body::{Mode, Pace, STREET, Seat, Want};
use crate::people::{Moves, Person, crowd::{self, Passer}, hero::Me, looks::{Looks, WHO}, spawn};
use crate::view::Chase;
use bevy::ecs::system::SystemParam;
use bevy::math::DVec3;
use bevy::prelude::*;
use shared::nav::{Nav, Route};
use shared::physics::{Controls, World as _};
use shared::pilot::{Do, Other, Own, Pilot};

/// What the missions reach of the game
#[derive(SystemParam)]
pub struct Stage<'w, 's> {
    pub commands: Commands<'w, 's>, pub time: Res<'w, Time>, pub keys: ResMut<'w, ButtonInput<KeyCode>>, pub mouse: Res<'w, ButtonInput<MouseButton>>, pub pads: Query<'w, 's, &'static Gamepad>,
    pub town: ResMut<'w, Town>, pub me: Option<ResMut<'w, Me>>, pub paused: Res<'w, Paused>, auto: ResMut<'w, Auto>, looks: ResMut<'w, Looks>, moves: Res<'w, Moves>, pub numbers: ResMut<'w, Numbers>,
    pub chase: ResMut<'w, Chase>, pub people: Query<'w, 's, &'static mut Person, Without<Passer>>, pub crowd: Query<'w, 's, (&'static Person, &'static mut Visibility), With<Passer>>,
    pub rides: Query<'w, 's, (Entity, &'static Ride, Option<&'static mut Mine>)>, robots: Query<'w, 's, &'static mut Robot>, pub camera: Query<'w, 's, &'static Transform, With<Camera3d>>, pub chimes: ResMut<'w, Chimes>, pub cover: Res<'w, crate::ui::Cover>, pub holding: ResMut<'w, crate::ui::Holding>,
}

/// Which way somebody at `a` sees `b`
pub fn toward(a: DVec3, b: DVec3) -> f32 { ((b.x - a.x) as f32).atan2((b.z - a.z) as f32) }
pub fn flat(a: DVec3, b: DVec3) -> f64 { (a.x - b.x).hypot(a.z - b.z) }

struct Goal { x: f64, z: f64, pace: Pace, limit: f32, t: f32 }

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Speech { #[default] None, Talk, Listen }

pub struct Actor {
    look: u8, seed: u32, home: DVec3, heading: f32, pub body: Option<Entity>, /// where they are now
    pub at: DVec3, pub mode: Mode, pub alive: bool, /// on the stage and moving
    pub ok: bool, pub facing: Option<DVec3>, pub speech: Speech,
    goal: Option<Goal>, /// set once at the end of a walk or of getting in: whether it worked
    pub arrived: Option<bool>, boarding: Option<(Seat, f32)>, sit: Option<Seat>, pub out: bool, down: f32, /// the vehicle they sit in
    pub ride: Option<Entity>,
}
impl Actor {
    pub fn new(look: u8, home: DVec3, heading: f32) -> Actor {
        Actor { look, seed: (home.x * 7.0 + home.z * 13.0) as i64 as u32 ^ look as u32, home, heading, body: None, at: home, mode: Mode::Walk, alive: true, ok: false, facing: None, speech: Speech::None, goal: None, arrived: None, boarding: None, sit: None, out: false, down: 0.0, ride: None }
    }
    pub fn seated(look: u8, home: DVec3, seat: Seat) -> Actor { Actor { sit: Some(seat), ..Actor::new(look, home, 0.0) } }
    pub fn go(&mut self, x: f64, z: f64, pace: Pace, limit: f32) { (self.goal, self.arrived) = (Some(Goal { x, z, pace, limit, t: 0.0 }), None); }
    pub fn board(&mut self, seat: Seat) { (self.boarding, self.goal, self.arrived, self.facing) = (Some((seat, 0.0)), None, None, None); }
    pub fn stop(&mut self) { (self.goal, self.boarding) = (None, None); }
    pub fn riding(&self) -> bool { self.mode == Mode::Seat }
    pub fn busy(&self) -> bool { self.goal.is_some() || self.boarding.is_some() || self.out || self.sit.is_some() }
}

/// A car with somebody of the missions at the wheel
pub struct Drone {
    pub car: Entity, pub pilot: Pilot, pub man: Actor, put: Option<[f64; 3]>, pub wait: bool, /// on the stage, with its driver
    pub ok: bool, pub at: DVec3, pub heading: f64, pub speed: f64, pub flipped: bool, /// 100 is whole, 0 a wreck
    pub health: f64, blow: Blow,
}

/// What a crash costs, by the rules of the browser game's `physics.js`. One crash is many contacts in a row: they are added up as one blow.
#[derive(Default, Clone, Copy)]
pub struct Blow { t: f64, dv: f64 }
impl Blow {
    pub fn hit(&mut self, dv: f64, now: f64) -> f64 {
        let loss = |dv: f64| 0.028 * (dv - 7.0).max(0.0).powi(2);
        if now - self.t > 0.7 { self.dv = 0.0; }
        let old = self.dv;
        (self.t, self.dv) = (now, old.hypot(dv));
        loss(self.dv) - loss(old)
    }
}

impl Stage<'_, '_> {
    pub fn tune(&mut self, t: Tune) { self.chimes.0.push(t); }
    /// The ground at a place, seen from the street
    pub fn ground(&self, x: f64, z: f64) -> DVec3 { DVec3::new(x, self.town.city.height_at(x, z, 0.5), z) }

    /// Somebody whom another part of the game leads by itself; None while their pictures are still being read
    pub fn person(&mut self, look: u8, paces: crate::people::body::Paces, seed: u32, place: DVec3, heading: f32) -> Option<Entity> {
        let model = self.looks.get(look, true)?;
        Some(spawn(&mut self.commands, &self.moves, model, look, crowd::size(look, seed as u16), paces, seed, place, heading))
    }

    pub fn act(&mut self, a: &mut Actor, dt: f32) {
        let Some(e) = a.body else {
            let Some(model) = self.looks.get(a.look, true) else { return };
            let place = self.ground(a.home.x, a.home.z);
            (a.home, a.at) = (place, place);
            a.body = Some(spawn(&mut self.commands, &self.moves, model, a.look, crowd::size(a.look, a.seed as u16), STREET, a.seed, place, a.heading));
            return;
        };
        let Ok(mut p) = self.people.get_mut(e) else { a.ok = false; return };
        let p = &mut *p;
        let woman = WHO[a.look as usize % WHO.len()].woman() as usize;
        let b = &mut p.body;
        a.ok = true;
        if let Some(s) = a.sit { if let Ok((_, r, _)) = self.rides.get(s.car) { a.sit = None; b.sit(s); b.place = r.vehicle.outside(r.cabin.seats[s.n as usize].with_y(0.0)); b.root.0 = b.place; } }
        (a.at, a.mode, a.alive, a.ride) = (b.place, b.mode, b.alive, b.seat.map(|s| s.car));
        if !b.alive { a.down += dt; if a.down > 9.0 && !b.in_car() { a.down = 0.0; b.stand(a.home, a.heading); } return; }
        a.down = 0.0;
        let acts = &self.moves.0.acts[woman];
        b.act = match a.speech { Speech::None => None, Speech::Talk => Some(acts.talk[a.seed as usize % 2]), Speech::Listen => Some(acts.listen) };
        let mut want = Want { pace: Pace::Walk, ..default() };
        if a.out { match (b.mode, b.seat.and_then(|s| self.rides.get(s.car).ok())) { (Mode::Seat, Some((_, r, _))) => { b.leave(r); } (Mode::Exit, _) => {} _ => a.out = false } }
        else if let Some((seat, t)) = &mut a.boarding {
            *t += dt;
            match self.rides.get(seat.car) {
                Ok((_, r, _)) => match b.mode {
                    Mode::Seat => (a.boarding, a.arrived) = (None, Some(true)),
                    Mode::Walk if *t > 14.0 => b.board(*seat, r), // something is in the way: straight in
                    Mode::Walk => {
                        let door = r.vehicle.outside(r.cabin.door(seat.n));
                        if flat(door, b.place) < 5.4 && b.enter(*seat, r) {} else { let d = (door - b.place).as_vec3().xz(); want = Want { go: d.normalize_or_zero(), pace: Pace::Run, ..default() }; }
                    }
                    _ => {}
                },
                Err(_) => (a.boarding, a.arrived) = (None, Some(false)),
            }
        } else if b.mode != Mode::Walk {}
        else if let Some(g) = &mut a.goal {
            let d = Vec2::new((g.x - b.place.x) as f32, (g.z - b.place.z) as f32);
            let l = d.length();
            g.t += dt;
            if l < 0.35 || g.t > g.limit { (a.goal, a.arrived) = (None, Some(l < 0.8)); }
            else {
                let mut go = d / l;
                if let Some(w) = self.town.city.collide(b.place.x + go.x as f64 * 0.7, b.place.z + go.y as f64 * 0.7, 0.3, b.place.y + 0.9) { go = (go + Vec2::new(w.nx as f32, w.nz as f32) * 1.2).normalize_or(go); }
                want = Want { go: go * (0.45 + l).min(1.0), pace: if l < 1.6 && g.pace != Pace::Sprint { Pace::Walk } else { g.pace }, ..default() };
            }
        } else if let Some(f) = a.facing {
            if flat(f, b.place) > 0.1 { want.face = Some(toward(b.place, f)); }
            want.look_at = Some(f + DVec3::Y * 1.6);
        }
        p.want = want;
    }

    /// The player does not walk through them
    pub fn keep_apart(&mut self, a: &Actor, hero: Entity) {
        if !a.ok || !a.alive || a.mode != Mode::Walk { return; }
        let Ok(mut h) = self.people.get_mut(hero) else { return };
        let b = &mut h.body;
        let (dx, dz) = (b.place.x - a.at.x, b.place.z - a.at.z);
        let l = dx.hypot(dz);
        if b.mode == Mode::Walk && l < 0.5 && l > 0.01 { b.place.x += dx / l * (0.5 - l); b.place.z += dz / l * (0.5 - l); }
    }

    pub fn dismiss(&mut self, a: Actor) { if let Some(e) = a.body { self.commands.entity(e).try_despawn(); } }

    // ---------- cars

    pub fn drone(&mut self, kind: &str, colour: u8, look: u8, mut pilot: Pilot, s: f64) -> Drone {
        let put = pilot.place(s);
        let (car, _) = car::put(&mut self.commands, &self.town, &mut self.numbers, car::kind(kind), colour, crate::plate::of_name(&format!("{kind} {colour} {look}")), put);
        self.commands.entity(car).insert((Robot(STAND), MissionCar));
        let at = DVec3::new(put[0], 0.0, put[1]);
        Drone { car, pilot, man: Actor::seated(look, at, Seat { car, n: 0 }), put: Some(put), wait: false, ok: false, at, heading: put[2], speed: 0.0, flipped: false, health: 100.0, blow: default() }
    }

    pub fn drive(&mut self, d: &mut Drone, dt: f32) {
        self.act(&mut d.man, dt);
        let now = self.time.elapsed_secs_f64();
        let eye = self.camera.single().map(|t| (t.translation, *t.forward())).unwrap_or_default();
        let others: Vec<Other> = self.rides.iter().filter(|r| r.0 != d.car && r.1.vehicle.place.distance_squared(d.at) < 8000.0).map(|(_, r, _)| Other { at: [r.vehicle.place.x, r.vehicle.place.z], speed: [r.vehicle.speed.x as f64, r.vehicle.speed.z as f64] }).collect();
        let (Ok((_, r, Some(mut m))), Ok(mut robot)) = (self.rides.get_mut(d.car), self.robots.get_mut(d.car)) else { return };
        for dv in &m.crash { d.health -= d.blow.hit(*dv as f64, now); }
        if let Some([x, z, h]) = d.put.take() { m.car.reset(&self.town.city, x, z, h, 0.5); }
        let v = r.vehicle;
        (d.at, d.heading, d.speed, d.flipped) = (v.place, m.car.heading(), m.car.speed(), m.car.upside_down());
        d.ok = d.man.ok && d.man.riding() || d.ok;
        if !d.ok || d.wait || !d.man.riding() { robot.0 = Controls { brake: if d.speed.abs() > 0.8 { 0.8 } else { 0.0 }, ..STAND }; return; }
        let to = d.at.as_vec3() - eye.0;
        let seen = to.length() < 90.0 && to.dot(eye.1) > to.length() * 0.4;
        let own = Own { at: [v.place.x, v.place.z], heading: d.heading, speed: d.speed, lock: m.car.spec.steer_lock, flipped: d.flipped };
        match d.pilot.step(dt as f64, own, &others, seen) { Do::Drive(c) => robot.0 = c, Do::Put(p) => d.put = Some(p) }
    }
    /// While the game is paused they stand
    pub fn hold(&mut self, d: &Drone) { if let Ok(mut r) = self.robots.get_mut(d.car) { r.0 = Controls { brake: if d.speed.abs() > 0.8 { 0.8 } else { 0.0 }, ..STAND }; } }
    /// The player's own car, for trying the missions out
    pub fn steer(&mut self, c: Option<Controls>) { let plan = c.map(|c| vec![(0.0, c)]); if plan.is_some() || self.auto.0.is_some() { self.auto.0 = plan; } }
    pub fn scrap(&mut self, d: Drone) { self.commands.entity(d.car).try_despawn(); self.dismiss(d.man); }

    // ---------- places

    /// The right-hand edge of the main street nearest to a place
    pub fn kerb(&self, nav: &Nav, x: f64, z: f64) -> Kerb {
        let Some(s) = nav.snap(x, z, 3, None).or_else(|| nav.snap(x, z, 0, None)) else { return Kerb { x, z, heading: 0.0, width: 7.0 } };
        let o = (s.width / 2.0 - 1.9).max(0.0);
        Kerb { x: s.x - s.heading.cos() * o, z: s.z + s.heading.sin() * o, heading: s.heading, width: s.width }
    }
    /// Where a person can wait beside it: off the road, not in a wall or on a bridge
    pub fn stand(&self, k: Kerb) -> (DVec3, f32) {
        let city = &self.town.city;
        let (mut best, mut low) = (None, f64::MAX);
        for i in 0..30 { for a in 0..18 {
            let (d, a) = (1.5 + i as f64 * 1.1, a as f64 * 0.349);
            let (x, z) = (k.x + a.sin() * d, k.z + a.cos() * d);
            let e = city.road_at(x, z, 0.0).map_or(9.0, |(r, d)| d - r.width as f64 / 2.0);
            let cost = d + (e - 4.0).max(0.0) * 0.5;
            if e < 1.7 || cost >= low || city.collide(x, z, 0.9, 0.9).is_some() || city.height_at(x, z, 0.5) > 0.4 { continue; }
            (best, low) = (Some((x, z)), cost);
        } }
        let (x, z) = best.unwrap_or((k.x - k.heading.cos() * 6.0, k.z + k.heading.sin() * 6.0));
        (self.ground(x, z), (k.x - x).atan2(k.z - z) as f32)
    }
}
const STAND: Controls = Controls { throttle: 0.0, brake: 0.0, steer: 0.0, handbrake: 1.0 };

#[derive(Clone, Copy, Default, Debug)]
pub struct Kerb { pub x: f64, pub z: f64, pub heading: f64, pub width: f64 }
impl Kerb { pub fn at(&self) -> DVec3 { DVec3::new(self.x, 0.0, self.z) } }

/// One way after another through these places
pub fn chain(nav: &Nav, mut from: [f64; 2], mut heading: Option<f64>, places: &[[f64; 2]]) -> Vec<Route> {
    let mut all = Vec::new();
    for p in places {
        let Some(r) = nav.route(from, heading, *p, 3) else { continue };
        let e = r.at(r.length());
        (from, heading) = ([e.x, e.z], Some(e.heading));
        all.push(r);
    }
    all
}
