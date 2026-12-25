//! Taking a car that somebody drives, as on the site: the hero opens the door, drags the driver out onto the road and drives off. Near the player the drawn
//! figure at the wheel of a car in the street becomes a real person, who falls, gets up and then runs away, calls somebody or comes back for the car.
//!
//! For others: `Stolen` tells of every driver who was dragged out. A `Ride` with `Crew` has a driver with that look, whom nothing here leads afterwards;
//! one with `Locked` cannot be taken. A person with `Folk` is told to the other players like those in the street.

use super::body::{Mode, Pace, STREET, Seat, Want};
use super::crowd::{self, Passer, Street};
use super::looks::{Looks, WHO};
use super::{Dice, Moves, People, Person, Ride, hero::Me, spawn};
use crate::car::{Mine, Numbers};
use crate::lan::{Guest, Net, Remote};
use crate::police::Beat;
use crate::minds::{Mind, Minds};
use crate::traffic::{Borrowed, Passing, Streets};

use bevy::prelude::*;
use shared::net::Key;
use std::collections::HashMap;

/// A driver has just lost hold of the wheel. Every game that sees it says so, whoever the thief is; the thief can also be a driver who takes the car back
#[derive(Message, Clone, Copy, Debug)]
pub struct Stolen { pub car: Entity, pub thief: Entity, pub driver: Option<Entity> }
/// Who drives this vehicle: the place in `WHO`
#[derive(Component, Clone, Copy, Debug)]
pub struct Crew { pub look: u8 }
/// Nobody can take this vehicle; the text is shown to whoever stands beside it
#[derive(Component, Clone, Copy, Debug)]
pub struct Locked(pub &'static str);
/// Not a player and not one of the walkers either, but moved by this game: the number under which the others know them
#[derive(Component, Clone, Copy, Debug)]
pub struct Folk(pub u16);

/// Sits at the wheel of a vehicle in the street
#[derive(Component)]
pub struct Chauffeur;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood { Runs, Calls, Angry }
/// Was dragged out of this car
#[derive(Component)]
pub struct Robbed { car: Entity, mood: Mood, t: f32, talk: usize }
impl Robbed {
    /// Got out by themselves and wants to drive on now
    pub fn back(car: Entity) -> Robbed { Robbed { car, mood: Mood::Angry, t: 0.0, talk: 0 } }
    /// Leaves the car behind and runs
    pub fn runs(car: Entity) -> Robbed { Robbed { car, mood: Mood::Runs, t: 0.0, talk: 0 } }
}

/// Seconds since a real driver was last seen at the wheel of a vehicle. When two games tell each other, one of them may have dragged the driver out already
/// while the other still reaches for him: the seat is empty then, and nobody new sits in it
#[derive(Resource, Default)]
struct Lately(HashMap<Entity, f32>);
impl Lately { fn left(&self, car: Entity) -> bool { self.0.get(&car).is_some_and(|t| *t > 0.0) } }

/// Metres from a player at which drivers become real people, and at which they turn into figures again
const NEAR: f64 = 13.0;
const FAR: f64 = 20.0;

pub fn plugin(app: &mut App) {
    app.add_message::<Stolen>().init_resource::<Lately>()
        .add_systems(Update, (drivers, robbed).chain().after(crowd::Think).after(crate::minds::Walk).in_set(People::Think))
        .add_systems(Update, hands.in_set(People::Move).before(super::step))
        .add_systems(Update, lost.in_set(People::After).after(People::Move));
}

impl Ride {
    /// A driver of the street sits in it, as a person or only drawn
    pub fn manned(&self) -> bool { self.driver().is_none() && (self.rpm > 0.0 || self.at_wheel.is_some()) }
    /// Its door can be opened and its driver reached
    pub fn reachable(&self) -> bool { self.cabin.bike.is_none() && !crate::car::KINDS[self.kind as usize].entry.street.as_ref().is_some_and(|s| s.bus) }
}
/// Whether this is somebody who plays, not somebody of the street
pub fn plays(me: &Me, e: Entity, guest: Option<&Guest>) -> bool { e == me.hero || guest.is_some_and(|g| !g.name.is_empty()) }

/// Drivers near a player become people, and figures again when nobody is near
fn drivers(mut commands: Commands, time: Res<Time>, mut lately: ResMut<Lately>, me: Option<Res<Me>>, moves: Res<Moves>, mut looks: ResMut<Looks>, mut street: ResMut<Street>, mut numbers: ResMut<Numbers>, minds: Res<Minds>,
    people: Query<(Entity, &Person, Option<&Guest>, Has<Chauffeur>)>, rides: Query<(Entity, &Ride, Option<&Crew>, Has<Remote>, Has<Beat>)>, passing: Query<&Passing>) {
    let Some(me) = me else { for (e, .., c) in &people { if c { commands.entity(e).despawn(); } } return };
    let players: Vec<_> = people.iter().filter(|p| plays(&me, p.0, p.2)).map(|p| p.1.body.place).collect();
    let near = |r: &Ride| players.iter().map(|p| p.distance(r.vehicle.place)).fold(f64::MAX, f64::min);
    // when a car changes hands, both games can have put somebody in it for a moment: the one of its new owner stays
    let told: Vec<_> = people.iter().filter(|p| p.2.is_some_and(|g| g.name.is_empty()) && p.1.body.mode == Mode::Seat).filter_map(|p| p.1.body.seat).filter(|s| s.n == 0).map(|s| s.car).collect();
    for (e, p, _, _) in people.iter().filter(|p| p.3) {
        let Some(seat) = p.body.seat else { continue };
        if rides.get(seat.car).map_or(true, |r| p.body.mode == Mode::Seat && (near(r.1) > FAR || r.3 && told.contains(&seat.car))) { commands.entity(e).despawn(); }
    }
    lately.0.retain(|_, t| { *t += time.delta_secs(); *t < 4.0 });
    for (e, r, ..) in &rides { if r.at_wheel.is_some() { lately.0.insert(e, 0.0); } }
    let bare = |r: &Ride| r.manned() && r.at_wheel.is_none() && r.reachable() && r.vehicle.speed.length() < 5.0;
    let next = rides.iter().filter(|(e, r, _, remote, beat)| !remote && !beat && /* police/beat.rs seats its officers itself */ bare(r) && !lately.left(*e)).map(|(e, r, c, ..)| (near(r), e, r, c)).filter(|r| r.0 < NEAR).min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, car, ride, crew)) = next else { return };
    let number = numbers.next();
    // of today's people somebody whose pictures are there already
    let look = crew.map_or_else(|| { crowd::today(&mut street, 12); let n = street.looks.len(); let k = street.dice.below(n); 
        let woman = passing.get(car).ok().and_then(|p| minds.woman_at(p.driver));
        let fits: Vec<u8> = (0..n).map(|i| street.looks[(i + k) % n]).filter(|l| looks.get(*l, false).is_some()).collect();
        fits.iter().copied().find(|l| woman == Some(WHO[*l as usize % WHO.len()].woman())).or(fits.first().copied()) }, |c| Some(c.look));
    let Some((look, model)) = look.and_then(|l| Some((l, looks.get(l, false)?))) else { return };
    let e = spawn(&mut commands, &moves, model, look, crowd::size(look, number), STREET, number as u32, ride.vehicle.place, ride.vehicle.heading);
    commands.entity(e).insert((Chauffeur, Folk(number))).entry::<Person>().and_modify(move |mut p| p.body.sit(Seat { car, n: 0 }));
}

/// Whoever stands at the door of a full car takes hold of its driver, and the driver has to follow
fn hands(me: Option<Res<Me>>, lately: Res<Lately>, rides: Query<&Ride>, mut people: Query<(Entity, &mut Person, Option<&Guest>)>, mut told: MessageWriter<Stolen>) {
    let Some(me) = me else { return };
    let mut sitting: Vec<_> = people.iter().filter_map(|(e, p, g)| { let s = p.body.seat.filter(|s| s.n == 0 && matches!(p.body.mode, Mode::Seat | Mode::Pulled))?; Some((s.car, e, plays(&me, e, g), p.body.mode, p.body.grasp())) }).collect();
    sitting.sort_by_key(|m| people.get(m.1).is_ok_and(|p| p.2.is_some())); // the own ones first
    let mut out = Vec::new();
    for (e, mut p, guest) in &mut people {
        let b = &mut p.body;
        let Some(seat) = b.seat.filter(|s| s.n == 0 && matches!(b.mode, Mode::ToCar | Mode::Pull | Mode::Enter)) else { continue };
        let player = plays(&me, e, guest);
        // friends do not throw each other out
        let man = sitting.iter().find(|m| m.0 == seat.car && m.1 != e && !(player && m.2));
        (b.grip, b.soon) = (man.map(|m| m.4), man.is_none() && player && !lately.left(seat.car) && rides.get(seat.car).is_ok_and(|r| r.manned() && r.reachable()));
        if man.is_none() && player && lately.left(seat.car) && b.grasps() { b.torn(); out.push(Stolen { car: seat.car, thief: e, driver: None }); }
        let Some(man) = man.filter(|m| m.3 == Mode::Seat) else { continue };
        if b.tears() { b.torn(); } else if b.mode != Mode::Enter { continue; }
        out.push(Stolen { car: seat.car, thief: e, driver: Some(man.1) });
    }
    for s in out {
        if let Some(Ok((_, mut p, _))) = s.driver.map(|d| people.get_mut(d)) { p.body.pulled(); }
        info!("{} drags the driver out", if s.thief == me.hero { "the player" } else { "somebody" });
        told.write(s);
    }
}

/// What the driver makes of it
fn lost(mut commands: Commands, mut told: MessageReader<Stolen>, me: Option<Res<Me>>, mut minds: ResMut<Minds>, drivers: Query<(&Folk, Option<&Mind>), With<Chauffeur>>, crews: Query<(), With<Crew>>, rides: Query<&Ride>, mut others: Query<(&mut Passer, &mut Person)>) {
    for s in told.read() {
        // half of the people close by do not want to be next
        if me.as_ref().is_some_and(|m| m.hero == s.thief) && let Ok(r) = rides.get(s.car) { for (mut w, mut p) in &mut others { w.shy(&mut p, r.vehicle.place); } }
        let Some((d, (Folk(number), mind))) = s.driver.and_then(|d| Some((d, drivers.get(d).ok()?))) else { continue };
        commands.entity(d).remove::<Chauffeur>();
        if crews.contains(s.car) { continue; }
        let number = *number;
        let mut dice = Dice::new(number as u32 * 31 + 5);
        let brave = dice.roll();
        let mood = if let Some(m) = mind { minds.robbed(d, m, me.as_ref().is_some_and(|m| m.hero == s.thief)) } else if brave < 0.3 { Mood::Runs } else if brave < 0.45 { Mood::Calls } else { Mood::Angry };
        debug!("the driver {number} was dragged out: {mood:?}");
        commands.entity(d).remove::<Folk>().insert((Passer::new(number, 1.8), Robbed { car: s.car, mood, t: 0.0, talk: dice.below(2) }));
    }
}

/// On their feet again: away from here, to the telephone or after the car
fn robbed(mut commands: Commands, time: Res<Time>, me: Option<Res<Me>>, moves: Res<Moves>, net: Res<Net>, mut streets: ResMut<Streets>, mut numbers: ResMut<Numbers>, mut rides: Query<(&mut Ride, Has<Passing>)>, mut people: Query<(Entity, &mut Robbed, &mut Passer, &mut Person)>) {
    if me.is_none() { return; }
    for (e, mut r, mut w, mut p) in &mut people {
        let r = &mut *r;
        let acts = &moves.0.acts[WHO[p.look as usize % WHO.len()].woman() as usize];
        let p = &mut *p;
        let b = &mut p.body;
        let ride = rides.get_mut(r.car).ok();
        if !b.alive { commands.entity(e).remove::<Robbed>(); continue; }
        if b.mode == Mode::Seat { // has the car back: drives on as if nothing had been
            let Some((mut ride, false)) = ride else { continue };
            let v = ride.vehicle;
            if v.speed.length() > 1.5 { continue; }
            commands.entity(e).remove::<Robbed>();
            let Some(d) = streets.traffic.adopt(ride.kind, v.place.to_array(), v.heading as f64, 0.0) else { b.leave(&ride); continue }; // no lane here: leaves it
            let (number, was) = (numbers.next(), Some(ride.key));
            ride.key = Key { owner: net.id(), number };
            commands.entity(r.car).remove::<(Mine, Remote, Borrowed)>().insert(Passing::new(d, number, was));
            streets.put(d, r.car);
            debug!("{} drives on in their own car", w.number);
            commands.entity(e).remove::<Passer>().insert((Chauffeur, Folk(w.number)));
            continue;
        }
        w.stop = 0.5; // the walk along the street waits
        if matches!(b.mode, Mode::ToCar | Mode::Pull | Mode::Enter) { p.want = default(); w.flee = 0.0; } // busy with both hands, any step would let go
        if b.mode != Mode::Walk { continue; }
        r.t += time.delta_secs();
        if w.flee > 0.0 { continue; } // a car comes at them
        let Some((ride, _)) = ride else { commands.entity(e).remove::<Robbed>(); continue };
        let to = (ride.vehicle.outside(ride.cabin.door(0)) - b.place).as_vec3().xz();
        let (far, way) = (to.length(), to.normalize_or_zero());
        let look_at = Some(ride.vehicle.place + bevy::math::DVec3::Y);
        let face = Some(way.x.atan2(way.y));
        match r.mood {
            Mood::Runs => { p.want = Want { go: -way, pace: Pace::Sprint, ..default() }; if r.t > 6.0 || far > 45.0 { commands.entity(e).remove::<Robbed>(); w.stop = 0.0; } }
            Mood::Calls => { b.act = Some(acts.phone[0]); p.want = Want { face, look_at, ..default() }; if r.t > 12.0 { b.act = None; w.stop = 0.0; commands.entity(e).remove::<Robbed>(); } }
            Mood::Angry => {
                let slow = ride.vehicle.speed.length() < 1.0;
                if slow && far < 5.0 && !ride.manned() { b.act = None; if b.enter(Seat { car: r.car, n: 0 }, &ride) { continue; } }
                if r.t < 7.0 && far < 60.0 || slow && far < 25.0 && r.t < 20.0 { b.act = None; p.want = Want { go: way, pace: if far > 4.0 { Pace::Sprint } else { Pace::Run }, look_at, ..default() }; }
                else if r.t < 7.0 { r.t = 7.0; }
                else { // out of reach: shakes a fist after it, then calls
                    b.act = Some(acts.talk[r.talk]);
                    p.want = Want { face, look_at, ..default() };
                    if r.t > 26.0 || far > 60.0 && r.t > 11.0 { (r.mood, r.t) = (Mood::Calls, 0.0); }
                }
            }
        }
    }
}
