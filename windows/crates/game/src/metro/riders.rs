//! Passengers, after `people.js`: they wait on the platform, get in when the doors open, ride along, get out and leave by the stairs.
//! Every game has its own; they are not sent over the network.

use super::{Aboard, Here, Rides};
use crate::city::{Eye, Town};
use crate::look::{Level, Quality};
use crate::people::{Dice, Moves, People, Person, body::{Mode, Pace, STREET, Want}, crowd, hero::Me, looks::{FOLK, Looks, WHO}, spawn};
use bevy::math::DVec3;
use bevy::prelude::*;
use shared::metro::{CARS, DOORS, Hold, Metro, Part, Place, SEAT_X, SEATS, Station, Train};
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Does { Wait, In, Ride, Out }
#[derive(Component)]
struct Rider { does: Does, station: usize, side: f64, path: VecDeque<[f64; 2]>, limit: f32, pace: f32, act: usize, stops: i32, seen: bool, asked: Option<usize>, gone: f32 }

#[derive(Resource)]
struct Folk { dice: Dice, looks: Vec<u8>, since: f32, station: Option<usize>, alone: f32, full: Option<(usize, usize)>, filled: bool, n: u32 }

pub fn plugin(app: &mut App) {
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |t| t.subsec_nanos());
    app.insert_resource(Folk { dice: Dice::new(seed), looks: Vec::new(), since: 0.0, station: None, alone: 0.0, full: None, filled: false, n: 0 })
        .add_systems(Update, (come, think).chain().in_set(People::Think));
}

fn doors(t: &Train, e: f64) -> impl Iterator<Item = f64> + '_ { (0..CARS).flat_map(move |i| DOORS.map(|d| t.along(i, e) + d)) }

fn come(mut commands: Commands, time: Res<Time>, town: Res<Town>, here: Res<Here>, eye: Res<Eye>, quality: Res<Quality>, camera: Query<&Transform, With<Camera3d>>, moves: Res<Moves>, mut looks: ResMut<Looks>, me: Option<Res<Me>>, mut f: ResMut<Folk>, mut aboard: ResMut<Aboard>, all: Query<(Entity, &Rider, &Person)>, others: Query<&Person, Without<Rider>>) {
    let dt = time.delta_secs();
    let m = &town.metro;
    let place = here.place.filter(|_| me.is_some());
    let (station, car) = match place { Some(Place::Floor(s, ..)) => (Some(s), None), Some(Place::Car(l, t, c)) => (m.trains[l][t].station, Some((l, t, c))), None => (None, None) };
    let Some(hero) = here.at.filter(|_| place.is_some()) else {
        f.alone += dt;
        if f.alone > 4.0 || me.is_none() { for (e, ..) in &all { commands.entity(e).despawn(); } }
        f.station = None;
        return;
    };
    f.alone = 0.0;
    f.since += dt;
    if station.is_some() && station != f.station { (f.station, f.since, f.filled) = (station, 0.0, false); }
    for (e, r, p) in &all { if p.body.place.distance(hero) > 140.0 || r.gone > 40.0 || r.does == Does::Wait && station.is_some_and(|s| s != r.station) { commands.entity(e).despawn(); } }
    if f.looks.is_empty() { for i in 0..8 { let woman = i % 2 == 1; let Folk { dice, looks, .. } = &mut *f; let l = (0..300).map(|_| 1 + dice.below(*FOLK - 1)).find(|l| WHO[*l].woman() == woman && !looks.contains(&(*l as u8))).unwrap_or(1); looks.push(l as u8); } }
    for l in &f.looks { looks.get(*l, false); } // stay at hand as long as the player is down here
    let most = match quality.0 { Level::Low => 5, Level::Medium => 10, _ => 14 };
    let ahead = camera.single().map_or(Vec3::Z, |t| *t.forward());
    let seen = |p: DVec3| { let d = p.as_vec3() + Vec3::Y - eye.0; d.length() < 60.0 && d.dot(ahead) > d.length() * 0.5 };
    let clear = |p: DVec3, r: f64| all.iter().map(|a| a.2).chain(&others).all(|o| o.body.place.distance(p) > r);
    let mut put = |f: &mut Folk, at: DVec3, heading: f32, r: Rider| -> Option<Entity> {
        let look = f.looks[f.dice.below(f.looks.len())];
        let model = looks.get(look, false)?;
        f.n += 1;
        let e = spawn(&mut commands, &moves, model, look, crowd::size(look, f.n as u16), STREET, f.n * 31 + 5, at, heading);
        commands.entity(e).insert(r);
        Some(e)
    };
    let new = |f: &mut Folk, does: Does, station: usize, side: f64, stops: i32| Rider { does, station, side, path: default(), limit: 0.0, pace: f.dice.between(0.85, 1.05), act: f.dice.below(4), stops, seen: false, asked: None, gone: 0.0 };
    // on the platform
    if let Some(i) = station {
        let s = &m.stations[i];
        let n = all.iter().filter(|a| a.1.station == i && matches!(a.1.does, Does::Wait | Does::In)).count();
        // quickly while the player is still on the way down, later only out of sight
        let first = !matches!(place, Some(Place::Floor(_, k, _)) if matches!(s.floors[k].part, Part::Platform | Part::Stairs)) || f.since < 2.0;
        f.filled |= n >= most;
        if n < most && f.dice.roll() < dt * if !f.filled { 12.0 } else { 0.4 } {
            let side = if f.dice.roll() < 0.5 { -1.0 } else { 1.0 };
            let (x, z) = (side * f.dice.between(3.45, 3.75) as f64, f.dice.between(-38.0, 36.0) as f64);
            // more of them where the player is, so that a long platform does not look empty
            let z = if f.n % 2 == 0 { z } else { (s.local(hero.x, hero.z)[1].clamp(-20.0, 18.0) + z * 0.5).clamp(-38.0, 36.0) };
            let [wx, wz] = s.world(x, z);
            let at = DVec3::new(wx, s.y, wz);
            if clear(at, 1.6) && (first || !seen(at) || at.distance(hero) > 45.0) { let r = new(&mut f, Does::Wait, i, side, 0); let h = s.turn as f32 + side as f32 * 1.57 + f.dice.between(-0.6, 0.6); put(&mut f, at, h, r); }
        }
    }
    // in the player's car, and in a train that is coming in
    let into = |f: &mut Folk, l: usize, t: usize, c: usize, stops: i32, put: &mut dyn FnMut(&mut Folk, DVec3, f32, Rider) -> Option<Entity>, aboard: &mut Aboard| {
        let k = &m.trains[l][t].cars[c];
        let sits = stops > 0 && f.dice.roll() < 0.7;
        let side = if f.dice.roll() < 0.5 { -1.0 } else { 1.0 };
        let (x, z) = if sits { let [a, b] = SEATS[f.dice.below(3)]; (side * SEAT_X, f.dice.between(a as f32, b as f32) as f64) } else { (side * 0.5, f.dice.between(-7.0, 7.0) as f64) };
        let [wx, wz] = k.world(x, z);
        let at = DVec3::new(wx, k.floor, wz);
        if !clear(at, if sits { 0.62 } else { 0.9 }) { return; }
        let heading = k.turn as f32 - side as f32 * if sits { 1.571 } else { f.dice.between(-2.0, 2.0) };
        let r = new(f, Does::Ride, usize::MAX, side, stops);
        if let Some(e) = put(f, at, heading, r) { aboard.0.insert(e, Rides { hold: Hold { line: l, train: t, car: c, x, y: 0.0, z, turn: k.turn }, seat: sits.then_some(side) }); }
    };
    if let Some((l, t, c)) = car {
        let new_train = f.full != Some((l, t));
        f.full = Some((l, t));
        let riding = all.iter().filter(|a| a.1.does == Does::Ride).count();
        if riding < if quality.0 == Level::Low { 2 } else { 5 } && (new_train || m.trains[l][t].run.v < 0.1) && f.dice.roll() < dt * 2.0 { let stops = 1 + f.dice.below(3) as i32; into(&mut f, l, t, c, stops, &mut put, &mut aboard); }
    } else if let Some(i) = station && let Some(t) = m.all().find(|t| t.run.station.is_none() && m.lines[t.line].stations[t.run.next] == i && t.run.left < 14.0 && t.run.left > 4.0) {
        let c = [1, 2, 1 + (f.n % 2) as usize][f.dice.below(3)];
        if all.iter().filter(|a| a.1.does == Does::Ride).count() < most / 2 && f.dice.roll() < dt * 1.2 { let stops = if f.dice.roll() < 0.6 { 0 } else { 2 }; into(&mut f, t.line, t.run.i, c, stops, &mut put, &mut aboard); }
    }
}

/// The way through the closest open door of a train
fn board(s: &Station, t: &Train, z: f64, dice: &mut Dice) -> Option<VecDeque<[f64; 2]>> {
    let d = doors(t, s.e).filter(|d| (d - z).abs() < 9.0).min_by(|a, b| (a - z).abs().total_cmp(&(b - z).abs()))?;
    let (k, off, on) = (t.side.signum(), dice.between(-0.25, 0.25) as f64, if dice.roll() < 0.5 { -1.0 } else { 1.0 });
    Some([[k * 4.0, d + off], [k * 6.0, d + off], [k * 6.1 + dice.between(-0.3, 0.3) as f64, d + on * dice.between(0.9, 1.9) as f64]].map(|p| s.world(p[0], p[1])).into())
}
/// Out of the train, up the stairs and through the gates
fn leave(s: &Station, t: &Train, z: f64) -> VecDeque<[f64; 2]> {
    let d = doors(t, s.e).min_by(|a, b| (a - z).abs().total_cmp(&(b - z).abs())).unwrap_or(0.0);
    let k = t.side.signum();
    let top = s.floors.iter().find(|f| f.part == Part::Stairs).map_or(57.0, |f| f.z[1]);
    [[k * 6.1, d], [k * 3.9, d], [k * 3.6, 40.0], [k * 1.2, 45.0], [k * 1.2, top + 0.8], [-1.47, s.gate - 1.6], [-1.47, s.gate + 2.5]].map(|p| s.world(p[0], p[1])).into()
}

fn think(mut commands: Commands, time: Res<Time>, town: Res<Town>, moves: Res<Moves>, me: Option<Res<Me>>, mut f: ResMut<Folk>, mut aboard: ResMut<Aboard>, mut all: Query<(Entity, &mut Rider, &mut Person)>, others: Query<&Person, Without<Rider>>) {
    let Some(me) = me else { return };
    let hero = others.get(me.hero).ok().map(|h| (h.body.place, h.body.mode == Mode::Walk));
    let (dt, m): (f32, &Metro) = (time.delta_secs(), &town.metro);
    for (e, mut r, mut p) in &mut all {
        let (r, p) = (&mut *r, &mut *p);
        if !p.body.alive { r.gone += dt; }
        let at = p.body.place;
        let held = aboard.0.get(&e).copied();
        let train = held.map(|h| &m.trains[h.hold.line][h.hold.train]);
        if r.does == Does::Wait {
            let s = &m.stations[r.station];
            let t = m.all().find(|t| t.station == Some(r.station) && t.run.open > 0.9 && t.side.signum() == r.side && t.run.left > 6.5);
            match t {
                Some(t) if r.asked != Some(t.run.i) => { r.asked = Some(t.run.i); if f.dice.roll() < 0.7 && let Some(w) = board(s, t, s.local(at.x, at.z)[1], &mut f.dice) { (r.path, r.does, r.limit) = (w, Does::In, 13.0); } }
                None => r.asked = None,
                _ => {}
            }
        }
        if r.does == Does::Ride && let Some(t) = train {
            if t.run.open > 0.9 && !r.seen {
                r.seen = true;
                r.stops -= 1;
                if r.stops < 0 && let Some(i) = t.station { let s = &m.stations[i]; (r.path, r.does, r.limit, r.station) = (leave(s, t, s.local(at.x, at.z)[1]), Does::Out, 80.0, i); }
            }
            if t.run.open < 0.1 { r.seen = false; }
        }
        let sits = held.is_some_and(|h| h.seat.is_some());
        if sits && !p.body.pinned && r.path.is_empty() && p.body.alive { let h = held.unwrap(); aboard.sit(e, p, &moves, m, h.hold, h.seat.unwrap(), h.hold.z); } // just came
        if sits && (!r.path.is_empty() || !p.body.alive) { aboard.stand(e, p, m); }
        let mut want = Want { pace: Pace::Walk, ..default() };
        if let Some(to) = r.path.front().copied() && p.body.alive {
            let d = Vec2::new((to[0] - at.x) as f32, (to[1] - at.z) as f32);
            r.limit -= dt;
            if d.length() < 0.35 {
                r.path.pop_front();
                if r.path.is_empty() { if r.does == Does::In { (r.does, r.stops, r.seen) = (Does::Ride, 1 + f.dice.below(3) as i32, true); } else { commands.entity(e).despawn(); continue; } }
            } else { want.go = d.normalize() * (0.4 + d.length()).min(1.0) * r.pace; }
            let shut = r.does == Does::In && held.is_none() && !m.all().any(|t| t.station == Some(r.station) && t.run.open > 0.6);
            if r.limit < 0.0 || shut { r.path.clear(); match r.does { Does::In => { r.does = if held.is_some() { Does::Ride } else { Does::Wait }; r.stops = 2; } _ => { commands.entity(e).despawn(); continue; } } }
        }
        let acts = &moves.0.acts[WHO[p.look as usize % WHO.len()].woman() as usize];
        let seated = aboard.0.get(&e).is_some_and(|h| h.seat.is_some());
        p.body.act = if want.go != Vec2::ZERO || !p.body.alive { None } else if seated { Some(moves.0.sit) } else { Some(match r.act { 0 => acts.phone[0], 1 => acts.phone[1], _ => acts.alone[0].0 }) };
        // steps aside for the player instead of standing inside them
        if !seated && p.body.mode == Mode::Walk && let Some((h, true)) = hero {
            let d = (at - h).with_y(0.0);
            let l = d.length();
            if l < 0.5 && l > 0.01 && (at.y - h.y).abs() < 1.2 { if r.path.is_empty() { want.go = Vec2::new(d.x as f32, d.z as f32) / l as f32 * 0.5; } let q = d / l * (0.46 - l).max(0.0); p.body.place += q; }
        }
        p.want = want;
    }
}
