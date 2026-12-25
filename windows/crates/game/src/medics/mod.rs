//! The ambulance of the 103, as in GTA: whoever lies dead or badly hurt in a street gets help. A van with siren and lamps comes from out of sight, a feldsher and
//! a doctor get out, kneel down and work on the person. Those who can be helped stand up again, the others are taken away on a stretcher.
//! Every game looks after the people of its own streets; the others see van, crew and stretcher over the network like anybody else (`Body::note`).
//! The player is never fetched: they come back at the xontaxta. Children cannot be hurt at all, so they never need help.
//! `Claimed` keeps `people/crowd.rs` and `police/beat.rs` from taking somebody off the street before the crew is there.

mod crew;
mod props;

use crate::arms::Violence;
use crate::car::{self, KINDS, Mine, Numbers, OWN_COLOUR, Ride, Robot, Vehicle};
use crate::city::Town;
use crate::lan::{Guest, Remote};
use crate::missions::Ways;
use crate::people::{self, Claimed, Dice, Moves, People, Person, body::{self, Bed, Mode, Pace, REACH, Seat, Task}, crowd::Passer, hero::Me, looks::{Looks, MEDICS, medic}, motion::bone};
use crate::police::{Beat, Officer, Police, ahead, along, flat, gap, left, wrap};
use crate::traffic::Borrowed;
use bevy::camera::primitives::{Frustum, Sphere as Ball};
use bevy::ecs::system::SystemParam;
use bevy::math::DVec3;
use bevy::prelude::*;
use shared::nav::Route;
use shared::physics::{Controls, World as _};
use shared::pursuit::{Car as Own, Chaser, Thing};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

/// Metres from the player within which somebody who lies there is looked after
const NEAR: f32 = 110.0;
/// Seconds until somebody has called them
const CALL: f32 = 2.5;
/// Below this health nobody gets up by themselves
const WEAK: f32 = 34.0;
/// Seconds that somebody badly hurt lies there before they manage alone after all
const ALONE: f32 = 100.0;
/// How many of the dead come round
const SAVED: f32 = 0.55;
/// The crew does several people one after the other when they are this close to the van
const ROUND: f32 = 38.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Job { Come, Work, Leave }
/// What is being done for the present patient, and since when
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Step { Walk, Treat, Fetch, Roll, Lift, Back, /// done with everybody: into the van
    Home }

struct Unit {
    /// where along the way to stop
    halt: f64, car: Entity, at: Vehicle, speed: f32, job: Job, pilot: Chaser, route: Option<Route>, route_t: f32, age: f32, held: f32, lost: f32,
    /// at the wheel, and the doctor
    crew: [Option<Entity>; 2], step: Step, t: f32, patient: Option<Entity>, /// where they lie: chest, and the way from head to feet
    lies: (DVec3, f32), side: f32, save: bool, /// somebody shoots at them
    fear: f32, from: DVec3, near: f32, idle: f32,
}

#[derive(Resource)]
pub struct Medics { pub enabled: bool, /// for trying it out: after so many seconds two people nearby need help
    pub trial: Option<f32>, /// ... and what the player then does to the crew
    pub trick: Trick, /// ... and the camera watches
    pub film: bool, clock: f32, wait: f32, dice: Dice, down: HashMap<Entity, f32>, unit: Option<Unit>, /// without a van
    strays: Vec<(Entity, f32)>, }
impl Default for Medics {
    fn default() -> Self { let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |t| t.subsec_nanos()); Medics { enabled: true, trial: None, trick: Trick::None, film: false, clock: 0.0, wait: 0.0, dice: Dice::new(seed), down: HashMap::new(), unit: None, strays: Vec::new() } }
}

type Cars<'w, 's> = Query<'w, 's, (Entity, &'static mut Ride, Option<&'static mut Robot>, Has<Remote>)>;
type Folk<'w, 's> = Query<'w, 's, (Entity, &'static mut Person, Option<&'static mut Officer>, Option<&'static Guest>, Has<Claimed>, Has<Passer>)>;

/// What is needed to put a van and its crew into the street
#[derive(SystemParam)]
struct Base<'w, 's> { commands: Commands<'w, 's>, town: Res<'w, Town>, numbers: ResMut<'w, Numbers>, moves: Res<'w, Moves>, looks: ResMut<'w, Looks>, ways: Option<Res<'w, Ways>>, camera: Query<'w, 's, (&'static Frustum, &'static GlobalTransform), With<Camera3d>> }
impl Base<'_, '_> {
    fn on_screen(&self, at: DVec3) -> bool { self.camera.single().is_ok_and(|(f, _)| f.intersects_sphere(&Ball { center: (at.as_vec3() + Vec3::Y).into(), radius: 4.0 }, false)) }
    fn clear(&self, a: DVec3, b: DVec3) -> bool { let n = (gap(a, b) / 3.0).ceil() as i32; (1..n).all(|i| { let p = a.lerp(b, i as f64 / n as f64); self.town.city.collide(p.x, p.z, 0.2, (a.y + 1.0).max(1.0)).is_none() }) }
    fn shown(&self, at: DVec3) -> bool { let Ok(eye) = self.camera.single().map(|c| c.1.translation().as_dvec3()) else { return false }; self.on_screen(at) && gap(at, eye) < 260.0 && self.clear(at, eye) }
    /// A place in a street out of sight from which the van can drive to `to`, with the way there
    fn start(&self, dice: &mut Dice, to: DVec3, cars: &[Vehicle], (near, far): (f32, f32)) -> Option<([f64; 3], Route)> {
        let nav = &self.ways.as_ref()?.0;
        let goal = nav.snap(to.x, to.z, 1, None)?;
        let mut best: Option<(f32, [f64; 3], Route)> = None;
        for _ in 0..5 {
            let q = to + ahead(dice.between(0.0, TAU)) * dice.between(near, far) as f64;
            let Some(r) = nav.snap(q.x, q.z, 2, None).filter(|r| r.distance < 60.0) else { continue };
            let way = flat(to - DVec3::new(r.x, 0.0, r.z));
            let mut h = r.heading as f32;
            if !r.one_way && wrap(way.x.atan2(way.y) - h).abs() > PI / 2.0 { h = wrap(h + PI); }
            let at = DVec3::new(r.x, 0.0, r.z) - left(h) * if r.one_way { 0.0 } else { r.width * 0.25 };
            let d = gap(at, to.with_y(0.0));
            if d < near * 0.8 || cars.iter().any(|c| gap(c.place, at) < 10.0) || self.town.city.collide(at.x, at.z, 1.4, 0.8).is_some() || self.town.city.height_at(at.x, at.z, 3.0).abs() > 0.5 || self.shown(at) { continue; }
            let Some(way) = nav.route([at.x, at.z], Some(h as f64), [goal.x, goal.z], 1).filter(|w| w.length() < 600.0) else { continue };
            let cost = way.length() as f32;
            if best.as_ref().is_none_or(|b| cost < b.0) { best = Some((cost, [at.x, at.z, h as f64], way)); }
        }
        best.map(|b| (b.1, b.2))
    }
    fn medic(&mut self, i: usize, seat: Seat, at: DVec3, heading: f32) -> Option<Entity> {
        let model = self.looks.get(MEDICS[i], true)?;
        let number = self.numbers.next();
        let e = people::spawn(&mut self.commands, &self.moves, model, MEDICS[i], 1.0, body::OFFICER, number as u32, at, heading);
        self.commands.entity(e).insert(Officer::new(number)).entry::<Person>().and_modify(move |mut p| p.body.sit(seat));
        Some(e)
    }
}

pub struct MedicsPlugin;
impl Plugin for MedicsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Medics>()
            .add_systems(Update, drive.before(car::Driving))
            .add_systems(Update, crew::work.in_set(People::Think))
            .add_systems(Update, watch.in_set(People::After).after(People::Move).after(crate::arms::Fight));
        app.add_systems(Update, film.in_set(People::After).run_if(|m: Res<Medics>| m.film));
        app.add_systems(Update, play.before(People::Think).run_if(|m: Res<Medics>| m.trick != Trick::None));
        props::plugin(app);
    }
}

/// Who lies there, and for how long; somebody calls the 103
fn watch(time: Res<Time>, me: Option<Res<Me>>, mut m: ResMut<Medics>, mut base: Base, rides: Query<&Ride>, mut people: Folk) {
    let m = &mut *m;
    let Some(me) = me else { m.down.clear(); return };
    let Some(hero) = people.get(me.hero).ok().map(|q| q.1.body.place) else { return };
    let dt = time.delta_secs();
    m.clock += dt; m.wait -= dt;
    if m.trial.is_some_and(|t| m.clock > t) {
        m.trial = None;
        let mut near: Vec<_> = people.iter().filter(|q| q.5 && q.1.body.free()).map(|q| (gap(q.1.body.place, hero), q.0)).filter(|q| q.0 < 60.0).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (i, (d, e)) in near.into_iter().take(2).enumerate() { info!("medics: trial, person {i} falls {d:.0} m away"); let b = &mut people.get_mut(e).unwrap().1.body; if i == 1 { b.wound(82.0, Vec3::X); b.knock(Vec3::new(2.4, 0.6, 0.5)); } else { b.wound(200.0, Vec3::X); } }
    }
    let mut call = None;
    let mut here = Vec::new();
    let work = m.unit.as_ref().map(|u| (u.lies.0, u.patient));
    for (e, mut p, _, guest, claimed, passer) in &mut people {
        if e == me.hero || guest.is_some() || p.body.place.y < -3.0 { continue; }
        let b = &mut p.body;
        // nobody is taken off the street while help is on the way
        let keep = work.is_some_and(|(at, now)| now == Some(e) || gap(b.place, at) < 50.0 && (!b.alive || b.waits));
        if keep && !claimed { base.commands.entity(e).try_insert(Claimed); } else if claimed && !keep { base.commands.entity(e).try_remove::<Claimed>(); }
        if b.alive && !(passer && b.mode == Mode::Fall) || b.in_car() || b.bed.is_some() { continue; }
        here.insert(here.len(), e);
        let t = m.down.entry(e).or_default();
        *t += dt;
        if b.alive { b.waits = m.enabled && *t < ALONE && (b.waits || b.health < WEAK); if !b.waits { continue; } }
        let d = gap(b.place, hero);
        if *t > CALL && d < NEAR && b.still().is_some_and(|s| s > 0.4) && call.is_none_or(|(c, _)| d < c) { call = Some((d, b.chest())); }
    }
    m.down.retain(|e, _| here.contains(e));
    let Some((_, to)) = call.filter(|_| m.enabled && m.unit.is_none() && m.wait <= 0.0) else { return };
    // the pictures of the crew first
    if MEDICS.iter().map(|l| base.looks.get(*l, true)).filter(Option::is_none).count() > 0 { return; }
    m.wait = 0.7;
    let cars: Vec<Vehicle> = rides.iter().map(|r| r.vehicle).collect();
    let Some((at, way)) = base.start(&mut m.dice, to, &cars, (95.0, 190.0)) else { return };
    let plate = 0x9e37_79b9u32.wrapping_mul(m.dice.below(1 << 20) as u32 + 1);
    let (car, ride) = car::put(&mut base.commands, &base.town, &mut base.numbers, car::kind("tezyordam"), OWN_COLOUR, plate, at);
    base.commands.entity(car).insert((Beat, Robot::default())).entry::<Mine>().and_modify(|mut m| m.launch(12.0));
    let crew = [0, 1].map(|i| base.medic(i, Seat { car, n: i as u8 }, ride.vehicle.place, ride.vehicle.heading));
    info!("medics: an ambulance comes from {:.0} m along the streets", way.length());
    m.unit = Some(Unit { halt: halt(&way, to), car, at: ride.vehicle, speed: 12.0, job: Job::Come, pilot: Chaser::default(), route: Some(way), route_t: 6.0, age: 0.0, held: 0.0, lost: 0.0, crew, step: Step::Home, t: 0.0, patient: None, lies: (to, 0.0), side: 1.0, save: false, fear: 0.0, from: to, near: f32::MAX, idle: 0.0 });
}

/// For trying it out: what the player does while the crew is at work
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Trick { #[default] None, /// takes the van
    Steal, /// shoots the doctor at work
    Shoot, /// shoots the driver on the way
    Ambush }

fn play(mut m: ResMut<Medics>, me: Option<Res<Me>>, rides: Query<&Ride>, mut people: Folk, mut keys: ResMut<ButtonInput<KeyCode>>, mut fights: MessageWriter<Violence>) {
    let (Some(me), m) = (me, &mut *m) else { return };
    let Some(u) = &m.unit else { return };
    let (working, coming) = (u.job == Job::Work && u.step == Step::Treat && u.t > 2.0, u.job == Job::Come && u.age > 5.0);
    match m.trick {
        Trick::Steal if working && let Ok(r) = rides.get(u.car) && let Ok(mut q) = people.get_mut(me.hero) => {
            info!("medics: trial, the player takes the van");
            q.1.body.stand(r.vehicle.outside(r.cabin.door(0)), r.vehicle.heading);
            keys.press(KeyCode::KeyF);
            (m.trick, m.film) = (Trick::None, false);
        }
        Trick::Shoot | Trick::Ambush if if m.trick == Trick::Shoot { working } else { coming } => {
            let Some(e) = u.crew[working as usize] else { return };
            info!("medics: trial, {} is shot", if working { "the doctor" } else { "the driver" });
            if let Ok(mut q) = people.get_mut(e) { q.1.body.wound(200.0, Vec3::X); }
            fights.write(Violence { by: me.hero, to: Some(e), dead: true });
            m.trick = Trick::None;
        }
        _ => {}
    }
}

/// For trying it out: a camera beside whatever they are doing, also beside the crew of a friend's game
fn film(m: Res<Medics>, base: Base, people: Query<&Person, With<Guest>>, mut chase: ResMut<crate::view::Chase>) {
    let (axis, mid, far) = if let Some(u) = &m.unit {
        let (chest, axis) = u.lies;
        let (mid, far) = match (u.job, u.step) { (Job::Work, Step::Home | Step::Fetch | Step::Back) => (chest.lerp(u.at.place, 0.5), 7.0 + gap(chest, u.at.place) * 0.6), (Job::Work, _) => (chest, 4.2), _ => (u.at.place, 9.0) };
        (axis, mid, far)
    } else if let Some(p) = people.iter().find(|p| p.body.care.is_some()) { (p.body.heading, p.body.place, 7.0) } else { return };
    // from the side that is not behind a wall
    let Some(eye) = [0.9f32, -0.9, 2.2, -2.2, 0.0, PI].iter().map(|a| mid + ahead(axis + a) * far as f64 + DVec3::Y * (0.8 + far as f64 * 0.24)).find(|e| base.town.city.collide(e.x, e.z, 0.5, 1.0).is_none() && base.clear(*e, mid)) else { return };
    let (e, t) = (eye.as_vec3(), mid.as_vec3() + Vec3::Y * 0.6);
    chase.post = vec![[e.x, e.y, e.z, t.x, t.y, t.z]];
}

/// Where the way first comes close to the person, even across the street, rather than going round to the right side
fn halt(way: &Route, to: DVec3) -> f64 {
    let (mut best, mut near, mut s) = (way.length(), 32.0, 0.0);
    while s <= way.length() {
        let p = way.at(s);
        let d = (p.x - to.x).hypot(p.z - to.z);
        if d < near { (best, near) = (s, d); } else if near < 32.0 && d > near + 8.0 { break; }
        s += 4.0;
    }
    best
}

/// The van on its way; also the siren of one that the player drives
fn drive(time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, me: Option<Res<Me>>, mut m: ResMut<Medics>, mut police: ResMut<Police>, mut base: Base, mut cars: Cars, people: Folk) {
    let m = &mut *m;
    let Some(me) = me else { // back in the menu
        if let Some(u) = m.unit.take() { for e in [Some(u.car), u.crew[0], u.crew[1]].into_iter().flatten() { base.commands.entity(e).try_despawn(); } }
        for (e, _) in m.strays.drain(..) { base.commands.entity(e).try_despawn(); }
        (m.clock, m.wait) = (0.0, 0.0);
        return;
    };
    let dt = time.delta_secs();
    if dt <= 0.0 { return; }
    if let Some(Ok((_, mut r, ..))) = me.drives.map(|e| cars.get_mut(e)) && KINDS[r.kind as usize].entry.ambulance() && keys.just_pressed(KeyCode::KeyH) { r.siren = !r.siren; r.wail = r.siren; }
    let Some(hero) = people.get(me.hero).ok().map(|q| q.1.body.place) else { return };
    let Some(u) = &mut m.unit else { return };
    u.age += dt;
    let there = cars.get(u.car).ok().map(|c| (c.1.vehicle, c.1.vehicle.speed.dot(c.1.turn * Vec3::Z), c.3));
    if let Some((v, s, _)) = there { (u.at, u.speed) = (v, s); }
    // somebody at the wheel who does not belong there
    let taken = me.drives == Some(u.car) || people.iter().any(|q| u.crew[0] != Some(q.0) && u.crew[1] != Some(q.0) && q.1.body.seat.is_some_and(|s| s.car == u.car && s.n == 0) && q.1.body.mode == Mode::Seat);
    if there.is_none() && u.age > 0.5 || there.is_some_and(|c| c.2) || taken {
        let mut u = m.unit.take().unwrap();
        if me.drives == Some(u.car) { police.crime(1.0, 1, "Tez yordam mashinasini o‘g‘irladingiz"); police.say("H: sirena va chiroqlar", 5.0); }
        if there.is_some() { base.commands.entity(u.car).remove::<(Beat, Robot)>().insert(Borrowed); }
        for e in u.crew.iter_mut().filter_map(Option::take) { m.strays.push((e, 0.0)); }
        if let Some(p) = u.patient { base.commands.entity(p).try_remove::<Claimed>(); }
        return;
    }
    let (at, h, v) = (u.at.place, u.at.heading, u.speed);
    let to = u.lies.0;
    let (d, own) = (gap(at, to), Own { at: at.to_array(), heading: h as f64, speed: v as f64, width: u.at.size.x as f64, length: u.at.size.y as f64 });
    u.held = if v.abs() < 0.7 { u.held + dt } else { 0.0 };
    let mut keep = Controls { throttle: 0.0, brake: 0.0, steer: 0.0, handbrake: 1.0 };
    if u.job != Job::Work {
        let mut others: Vec<Thing> = cars.iter().filter(|c| c.0 != u.car && gap(c.1.vehicle.place, at) < 60.0).map(|c| { let v = &c.1.vehicle; let q = v.place + ahead(v.heading) * v.mid as f64; Thing { at: [q.x, q.z], speed: [v.speed.x as f64, v.speed.z as f64], width: v.size.x as f64, length: v.size.y as f64, person: false } }).collect();
        others.extend(people.iter().filter(|q| !q.1.body.in_car() && gap(q.1.body.place, at) < 40.0).map(|q| { let c = q.1.body.chest(); let w = if q.1.body.alive && q.1.body.mode == Mode::Walk { 0.9 } else { 1.9 }; Thing { at: [c.x, c.z], speed: [0.0; 2], width: w, length: w, person: true } }));
        let nose = at + ahead(h) * 9.0;
        let (mut aim, mut want) = ([nose.x, nose.z], 0.0f32);
        if u.job == Job::Leave && u.route.as_ref().is_none_or(|r| r.length() < 60.0) || u.route_t < 0.0 {
            u.route_t = 5.0;
            let goal = if u.job == Job::Come { to } else { at + ahead(h + m.dice.between(-0.7, 0.7)) * 320.0 };
            let nav = base.ways.as_ref().map(|w| &w.0);
            if let Some(r) = nav.and_then(|n| { let g = n.snap(goal.x, goal.z, 1, None)?; n.route([at.x, at.z], Some(h as f64), [g.x, g.z], 1) }).filter(|r| r.length() > 6.0) { u.halt = halt(&r, to); u.route = Some(r); }
        }
        if u.job == Job::Leave || u.route.is_none() { u.route_t -= dt; }
        let mut left_over = 99.0;
        if let Some(r) = &mut u.route {
            let l = r.locate(at.x, at.z);
            left_over = if u.job == Job::Come { (u.halt - l.s).max(0.0) } else { l.left } as f32;
            if l.off > 25.0 { u.route_t -= dt; }
            if u.job == Job::Leave && l.left < 40.0 { u.route_t = -1.0; }
            let road = r.at(l.s).road;
            let (a, w) = along(r, l.s, road.width * if road.one_way { 0.22 } else { 0.25 }, v);
            (aim, want) = (a, w.min(if u.job == Job::Come { 19.0 } else { 12.5 }));
        }
        if u.job == Job::Come {
            // comes to a stop a few metres before the person
            let rest = left_over.min((d - 8.5).max(0.0));
            want = want.min((rest * 4.4).sqrt());
            if rest < 0.6 { want = 0.0; }
            let stands = v.abs() < 0.5 && (rest < 1.6 || d < 13.0 || u.held > 5.0 && d < 45.0);
            if stands { info!("medics: there after {:.0} s, {d:.0} m from the patient", u.age); (u.job, u.step, u.t) = (Job::Work, Step::Home, 0.0); }
            // stuck somewhere: tries it from another street
            else if u.age > 50.0 && !base.shown(at) || u.age > 110.0 || gap(to, hero) > 260.0 {
                debug!("medics: gave up, {d:.0} m away");
                let u = m.unit.take().unwrap();
                for e in [Some(u.car), u.crew[0], u.crew[1]].into_iter().flatten() { base.commands.entity(e).try_despawn(); }
                return;
            }
        } else {
            let off = gap(at, hero);
            u.lost = if (off > 75.0 || u.age > 45.0) && !base.shown(at) || off > 300.0 { u.lost + dt } else { 0.0 };
            if u.lost > 0.6 {
                info!("medics: the ambulance has gone");
                let u = m.unit.take().unwrap();
                for e in [Some(u.car), u.crew[0], u.crew[1]].into_iter().flatten() { base.commands.entity(e).try_despawn(); }
                m.wait = 4.0;
                return;
            }
        }
        if u.job != Job::Work { keep = u.pilot.step(dt as f64, &base.town.city, own, aim, want as f64, &others); }
    }
    let Ok((_, mut r, robot, _)) = cars.get_mut(u.car) else { return };
    let (lights, wail) = (true, u.job == Job::Come && d > 14.0);
    if r.siren != lights { r.siren = lights; }
    if r.wail != wail { r.wail = wail; }
    match robot { Some(_) if u.job == Job::Work => { base.commands.entity(u.car).remove::<Robot>(); } Some(mut k) => k.0 = keep, None if u.job != Job::Work => { base.commands.entity(u.car).insert(Robot(keep)); } _ => {} }
}
