//! The game over the local network. Every game moves its own player, the vehicles they drove last and the people in the street around them, and tells the
//! others; here the others' things are put on the stage and kept in step with the news.

use crate::car::{self, Driving, Mine, MissionCar, Ride, Robot};
use crate::city::{Eye, Town};
use crate::damage::Damage;
use crate::metro;
use crate::traffic::{Parked, Passing, Streets};
use crate::police::{Officer, Police};
use crate::people::{self, Moves, People, Person, body::{Body, HERO, Mode, Pace, Paces, STREET, Seat, Want}, crowd::Passer, hero::Me, looks::Looks, theft::Folk};
use bevy::math::DVec3;
use bevy::prelude::*;
use shared::net::{CarState, Client, Host, Key, MAX_CROWD, MAX_VEHICLES, PersonState, PlayerState, RATE, RideState, VehicleState};
use std::collections::{HashMap, HashSet};
use std::time::Instant;

/// The game over the network; without one the player drives alone
#[derive(Resource, Default)]
pub struct Net { pub host: Option<Host>, pub client: Option<Client>, sent: Option<Instant>, crowd_sent: Option<Instant>, traffic_sent: Option<Instant> }
impl Net {
    /// The number of this player
    pub fn id(&self) -> u8 { self.client.as_ref().map_or(0, Client::id) }
    /// Seconds that are the same in every game that plays together, for the traffic lights and the like. None when playing alone
    pub fn clock(&self) -> Option<f64> { self.client.as_ref().and_then(Client::clock) }
    fn ping(&self) -> f32 { self.client.as_ref().map_or(0.0, Client::ping) }
}

/// A vehicle that another player's game moves
#[derive(Component)]
pub struct Remote { key: Key, state: CarState, at: Instant, off: Vec3, off_turn: Quat }
/// A person whom another player's game moves. `name` is empty for people in the street
#[derive(Component)]
pub struct Guest { pub key: Key, pub name: String, state: PersonState, /// their place in a train of the metro
    ride: Option<RideState>, at: Instant, apart: f32 }
impl Guest { /// How many stars the police give this player
    pub fn stars(&self) -> u8 { if self.name.is_empty() { 0 } else { self.state.note.min(5) } } }

pub struct LanPlugin;
impl Plugin for LanPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Net>()
            .add_systems(Update, (vehicles, follow).chain().before(Driving))
            .add_systems(Update, (guests, lead).chain().in_set(People::Think))
            .add_systems(Update, send.after(metro::Gripped).in_set(People::After));
    }
}

const AHEAD: f32 = 0.25; // seconds that something is moved on without news

/// Where a car is now, judged by its last news
fn now(s: &CarState, at: Instant, ping: f32) -> (Vec3, Quat) {
    let t = (at.elapsed().as_secs_f32() + ping / 2000.0).min(AHEAD);
    (Vec3::from_array(s.place) + Vec3::from_array(s.speed) * t, Quat::from_scaled_axis(Vec3::from_array(s.spin) * t) * Quat::from_array(s.turn))
}

/// Vehicles come, go and change hands. Whoever takes a vehicle over gives it a new name and says what it was called; everybody else then gives theirs the new name,
/// and the game that moved it lets go of it.
fn vehicles(mut commands: Commands, net: Res<Net>, eye: Res<Eye>, me: Option<ResMut<Me>>, (mut streets, mut flown): (ResMut<Streets>, ResMut<crate::craft::Told>), mut cars: Query<(Entity, &mut Ride, Option<&mut Remote>, Option<&Mine>, Option<&Passing>, Has<Parked>, &mut Damage)>) {
    let Some(client) = &net.client else { for (e, _, r, ..) in &cars { if r.is_some() { commands.entity(e).despawn(); } } return };
    let (ping, id) = (client.ping(), client.id());
    let mut news: HashMap<Key, (VehicleState, Instant)> = HashMap::new();
    let mut worn = HashMap::new();
    for (owner, mut o) in client.others() {
        // helicopters and boats go their own way
        if let Some(s) = &mut o.state { let at = o.at; s.vehicles.retain(|v| v.model < crate::craft::MODEL || { flown.0.push((owner, v.clone(), at)); false }); }
        for (number, w) in o.wears { worn.insert(Key { owner, number }, w); }
        for (v, at, _) in o.traffic.into_values() { if Vec3::from_array(v.car.place).distance(eye.0) < 340.0 { news.insert(Key { owner, number: v.number }, (v, at)); } }
        if let Some(s) = o.state { for v in s.vehicles { news.insert(Key { owner, number: v.number }, (v, o.at)); } }
    }
    let taken: HashMap<Key, Key> = news.iter().filter_map(|(k, (v, _))| v.was.map(|w| (w, *k))).collect();
    streets.taken = taken.keys().copied().collect();
    let mut had: HashSet<Key> = HashSet::new();
    for (e, mut ride, remote, mine, passing, parked, mut damage) in &mut cars {
        // vehicles of this game: those with physics, those on rails and those that stand at the kerb of every game
        let own = mine.map(|m| (m.number, m.was)).or(passing.map(|p| (p.number, p.was)));
        if own.is_some() || parked {
            // somebody took it over; of two who take the same one, the lower number keeps it
            let to = own.map_or_else(|| taken.get(&ride.key), |(number, was)| taken.get(&Key { owner: id, number }).or_else(|| was.and_then(|w| taken.get(&w)).filter(|k| k.owner < id)));
            let Some(to) = to else { continue };
            let (v, at) = &news[to];
            had.insert(*to);
            ride.key = *to;
            commands.entity(e).remove::<(Mine, Robot, Passing, Parked)>().insert(Remote { key: *to, state: v.car, at: *at, off: Vec3::ZERO, off_turn: Quat::IDENTITY });
            continue;
        }
        let Some(mut r) = remote else { continue };
        if let Some(to) = taken.get(&r.key) { r.key = *to; }
        // the same vehicle twice while it changes hands: one of them goes
        let Some((v, at)) = news.get(&r.key).filter(|_| had.insert(r.key)) else { commands.entity(e).despawn(); continue };
        ride.key = r.key;
        if let Some((w, seq)) = worn.get(&r.key) { damage.learn(r.key, w, *seq); }
        if *at != r.at { // the new truth differs a little from what was shown; the difference melts away
            let (was, was_turn) = now(&r.state, r.at, ping);
            let (p, q) = now(&v.car, *at, ping);
            r.off += was - p;
            r.off_turn = r.off_turn * was_turn * q.inverse();
            if r.off.length() > 8.0 { r.off = Vec3::ZERO; r.off_turn = Quat::IDENTITY; }
            (r.state, r.at) = (v.car, *at);
        }
    }
    let own: HashSet<Key> = cars.iter().filter_map(|c| c.3.and_then(|m| m.was).or(c.4.and_then(|p| p.was))).collect();
    if me.is_none() { return; }
    for (key, (v, at)) in news {
        // one that was just taken over by this player is still in the other's news for a moment
        if had.contains(&key) || own.contains(&key) || taken.contains_key(&key) { continue; }
        let e = car::remote(&mut commands, key, &v);
        commands.entity(e).insert(Remote { key, state: v.car, at, off: Vec3::ZERO, off_turn: Quat::IDENTITY });
    }
}

fn follow(time: Res<Time>, net: Res<Net>, mut cars: Query<(&mut Ride, &mut Remote)>) {
    let (ping, melt) = (net.ping(), (-time.delta_secs() / 0.06).exp());
    for (mut ride, mut r) in &mut cars {
        r.off *= melt;
        r.off_turn = Quat::IDENTITY.slerp(r.off_turn, melt);
        let (p, q) = now(&r.state, r.at, ping);
        let s = &r.state;
        let turn = (r.off_turn * q).normalize();
        let ahead = turn * Vec3::Z;
        (ride.vehicle.place, ride.vehicle.heading, ride.vehicle.speed) = ((p + r.off).as_dvec3(), ahead.x.atan2(ahead.z), s.speed.into());
        (ride.turn, ride.spin) = (turn, s.spin.into());
        ride.settle();
        (ride.steer, ride.gas, ride.rpm, ride.load, ride.braking, ride.horn, ride.blink, ride.siren, ride.wail) = (s.steer / ride.spec().steer_lock as f32, s.load, s.rpm, s.load, s.braking, s.horn, s.blink, s.siren, s.wail);
    }
}

/// The other players and the people around them come and go
fn guests(mut commands: Commands, net: Res<Net>, eye: Res<Eye>, me: Option<Res<Me>>, moves: Res<Moves>, mut looks: ResMut<Looks>, mut people: Query<(Entity, &mut Guest, &Person)>) {
    let mut news: HashMap<Key, (PersonState, Option<RideState>, Instant, String)> = HashMap::new();
    if let (Some(c), Some(_)) = (&net.client, me) {
        for (owner, o) in c.others() {
            let ride = o.ride();
            if let Some(s) = o.state { news.insert(Key { owner, number: 0 }, (s.person, ride, o.at, o.name)); }
            for (number, p) in o.crowd { if Vec3::from_array(p.place).distance(eye.0) < 130.0 { news.insert(Key { owner, number }, (p, None, o.crowd_at, String::new())); } }
        }
    }
    for (e, mut g, p) in &mut people {
        match news.remove(&g.key) {
            Some((s, ride, at, name)) if s.look == p.look => { (g.state, g.ride, g.at) = (s, ride, at); if g.name != name { g.name = name; } }
            _ => commands.entity(e).despawn(),
        }
    }
    for (key, (s, ride, at, name)) in news {
        let player = key.number == 0;
        let Some(model) = looks.get(s.look, player) else { continue };
        let size = if player { 1.0 } else { people::crowd::size(s.look, key.number) };
        let e = people::spawn(&mut commands, &moves, model, s.look, size, paces(s.look, player), key.number as u32 * 16 + key.owner as u32, Vec3::from_array(s.place).as_dvec3(), s.heading);
        commands.entity(e).insert(Guest { key, name, state: s, ride, at, apart: 0.0 });
    }
}

/// The bodies of the others do by themselves what the news says, so that their steps, falls and doors look like anybody's
fn lead(time: Res<Time>, net: Res<Net>, town: Res<Town>, moves: Res<Moves>, rides: Query<(Entity, &Ride)>, mut people: Query<(&mut Guest, &mut Person)>) {
    let (dt, ping) = (time.delta_secs(), net.ping());
    for (mut g, mut p) in &mut people {
        let p = &mut *p;
        p.remote = true;
        let b: &mut Body = &mut p.body;
        let s = &g.state;
        b.noted(s.note, (Vec3::from_array(s.place).as_dvec3(), s.heading));
        let speed = Vec3::from_array(s.speed);
        let t = (g.at.elapsed().as_secs_f32() + ping / 2000.0).min(AHEAD);
        let place = (Vec3::from_array(s.place) + speed.with_y(0.0) * t).as_dvec3();
        // in a moving train what counts is the place in the car
        let aboard = g.ride.and_then(|r| metro::guest(&town.metro, &r));
        let sits = s.alive && aboard.is_some() && g.ride.is_some_and(|r| r.sits);
        let (place, heading) = aboard.map_or((place, s.heading), |(p, h)| (p + (speed.with_y(0.0) * t).as_dvec3(), h));
        let mode = Mode::ALL.get(s.mode as usize).copied().unwrap_or_default();
        let seat = s.seat.and_then(|(k, n)| rides.iter().find(|(_, r)| r.key == k).map(|(e, r)| (Seat { car: e, n }, r)));
        p.want = Want::default();
        if b.alive && !s.alive { b.hurt(1000.0, speed.normalize_or_zero()); }
        if !b.alive && s.alive { b.stand(place, heading); }
        // without ground under the feet: there is nothing to walk on, they are shown where they are
        if s.alive && b.alive && matches!(mode, Mode::Swim | Mode::Craft | Mode::Glide | Mode::Table) { b.borne(mode, place, heading, speed, dt); g.apart = 0.0; continue; }
        match (mode, seat) {
            (Mode::Enter, Some((seat, r))) if !b.in_car() => { b.stand(r.vehicle.outside(r.cabin.door(seat.n)), s.heading); b.board(seat, r); }
            (Mode::Pull, Some((seat, r))) if !b.in_car() => { b.stand(r.vehicle.outside(r.cabin.door(seat.n)), s.heading); b.board_full(seat, r); }
            // here a driver may be out of the seat a moment before the game that moves them has heard of it
            (Mode::Seat, Some((seat, _))) if (!b.in_car() || b.seat != Some(seat)) && (b.mode != Mode::Fall || g.apart > 1.0) => b.sit(seat),
            (Mode::Pulled, Some(_)) => { b.pulled(); }
            (Mode::Fall, _) if b.mode == Mode::Seat && b.seat.and_then(|s| rides.get(s.car).ok()).is_some_and(|r| r.1.cabin.bike.is_some()) => { let r = rides.get(b.seat.unwrap().car).unwrap().1; b.thrown(r, speed); }
            (Mode::Fall, _) if b.mode == Mode::Seat && g.apart > 0.4 => { b.pulled(); }
            (Mode::Exit, Some((seat, _))) if b.mode == Mode::Seat && b.seat == Some(seat) => { b.climb_out(); }
            _ => {}
        }
        // how long what is shown has been different from what is told
        let outside = matches!(mode, Mode::Walk | Mode::ToCar);
        let same = b.mode == mode || outside && b.mode == Mode::Walk || !s.alive;
        g.apart = if same { 0.0 } else { g.apart + dt };
        let s = &g.state;
        if mode == Mode::Fall && b.alive && matches!(b.mode, Mode::Walk | Mode::ToCar | Mode::Rise) && g.apart < 0.5 { b.knock(speed); }
        if b.mode != Mode::Walk { if g.apart > if matches!(b.mode, Mode::Exit | Mode::Pull | Mode::Swim | Mode::Craft | Mode::Glide | Mode::Table) { 0.3 } else { 2.5 } && outside { b.stand(place, heading); } continue; }
        if b.pinned != sits { (b.pinned, b.act) = (sits, sits.then_some(moves.0.sit)); }
        if sits { (b.place, b.heading) = (place, heading); continue; }
        // on foot: walks as told, and what is left of the difference melts away
        let v = speed.with_y(0.0).length();
        let paces = paces(p.look, !g.name.is_empty());
        let pace = if v < paces.0[0] * 1.15 { 0 } else if v < paces.0[1] * 1.1 { 1 } else { 2 };
        let go = Vec2::new(speed.x, speed.z) / paces.0[pace];
        p.want = Want { go: if v > 0.1 && outside { go.clamp_length_max(1.0) } else { Vec2::ZERO }, pace: [Pace::Walk, Pace::Run, Pace::Sprint][pace], jump: !s.grounded && b.grounded && s.speed[1] > 1.0, face: (v < 0.1).then_some(heading), look_at: None };
        let off: DVec3 = place - b.place;
        if off.length() > 4.0 { b.stand(place, heading); } else { let k = (1.0 - (-dt * 7.0).exp()) as f64; b.place.x += off.x * k; b.place.z += off.z * k; if b.grounded { b.place.y += off.y * k; } }
    }
}

fn paces(look: u8, player: bool) -> Paces { if player { HERO } else if look == *people::looks::OFFICER || people::looks::medic(look) { people::body::OFFICER } else { STREET } }

fn state_of(p: &Person, rides: &Query<(Entity, &Ride, Option<&Mine>)>) -> PersonState {
    let b = &p.body;
    PersonState {
        place: b.place.as_vec3().to_array(), speed: b.velocity.with_y(if b.grounded { 0.0 } else { b.up_speed }).to_array(), heading: b.heading, mode: b.mode as u8, look: p.look, alive: b.alive, grounded: b.grounded,
        seat: b.seat.and_then(|s| rides.get(s.car).ok().map(|r| (r.1.key, s.n))), note: b.note(),
    }
}

/// Tells the others, up to 128 times a second; people in the street 20 times
fn send(mut net: ResMut<Net>, aboard: Res<metro::Aboard>, me: Option<Res<Me>>, people: Query<&Person>, (crowd, folk): (Query<(&Passer, &Person)>, Query<(&Folk, &Person)>), (police, crafts): (Res<Police>, Option<Res<crate::craft::Crafts>>), officers: Query<(&Officer, &Person)>, rides: Query<(Entity, &Ride, Option<&Mine>)>, street: Query<(&Ride, &Passing)>, own: Query<(Entity, &Ride, &Mine, Has<MissionCar>), Without<Passing>>) {
    let (Some(me), Net { client: Some(c), sent, crowd_sent, traffic_sent, .. }) = (me, &mut *net) else { return };
    let due = |t: &Option<Instant>, rate: f64| t.is_none_or(|t| t.elapsed().as_secs_f64() > 1.0 / rate - 0.0005);
    if due(sent, RATE) && let Ok(p) = people.get(me.hero) {
        *sent = Some(Instant::now());
        // the car they drive comes first, then the closest ones
        let mut near: Vec<_> = own.iter().filter(|(e, .., m)| !m || me.drives == Some(*e)).map(|(e, r, m, _)| (if me.drives == Some(e) { -1.0 } else { r.vehicle.place.distance_squared(p.body.place) }, r, m)).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let vehicles = crafts.iter().flat_map(|c| c.told()).chain(near.iter().map(|(_, r, m)| r.told(m.number, m.was))).take(MAX_VEHICLES).collect();
        c.send(&PlayerState { person: PersonState { note: police.stars, ..state_of(p, &rides) }, vehicles });
        if p.body.place.y < -3.0 { c.send_ride(metro::told(&aboard, me.hero, p.body.heading)); }
    }
    if due(traffic_sent, 25.0) {
        *traffic_sent = Some(Instant::now());
        let list: Vec<_> = street.iter().map(|(r, p)| r.told(p.number, p.was)).collect();
        c.send_traffic(&list);
    }
    if due(crowd_sent, 20.0) {
        *crowd_sent = Some(Instant::now());
        let list: Vec<_> = officers.iter().map(|(o, p)| (o.number, state_of(p, &rides))).chain(folk.iter().map(|(n, p)| (n.0, state_of(p, &rides)))).chain(crowd.iter().map(|(n, p)| (n.number, state_of(p, &rides)))).take(MAX_CROWD).collect();
        c.send_crowd(&list);
    }
}
