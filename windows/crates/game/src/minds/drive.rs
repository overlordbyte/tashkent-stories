//! At the wheel: what drivers say about the player's driving, what they do after a blow, and how they save themselves from shots.

use super::{Mind, Minds, Reported, Walk, fight, fight::armed};
use crate::arms::{Bang, Fighter};
use crate::car::{KINDS, Mine, Robot};
use crate::people::{Moves, People, Person, Ride, body::{Mode, Pace, Want}, crowd::Passer, hero::Me, looks::WHO, theft::{Chauffeur, Folk, Robbed}};
use crate::traffic::{Borrowed, Passing, Streets};
use bevy::math::DVec3;
use bevy::prelude::*;
use shared::minds::folk::{Choice, Decision};
use shared::minds::lines::{Context, Say};
use shared::traffic::Who;
use std::collections::HashMap;

/// Got out of this car to have it out with the player
#[derive(Component)]
pub struct Out { car: Entity, does: Choice, t: f32, there: f32, said: u8, decision: Option<Decision> }

/// The player's car has just hit somebody's, or theirs has hit the player's
struct Quarrel { t: f32, force: f32, fault: bool }
/// What a driver has to put up with from the player
#[derive(Default)]
struct Patience { led: bool, t: f32, quiet: f32, aimed: f32 }

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (blows, remarks, out).chain().in_set(Walk).before(super::walk::walk)).add_systems(Update, shots.in_set(People::After).after(crate::arms::Fight));
}

/// Somebody at the wheel gets out, and the car waits for them with its lights blinking
fn gets_out(commands: &mut Commands, streets: &mut Streets, car: Entity, r: &Ride, p: &Passing, e: Entity, person: &mut Person, number: u16) -> bool {
    if person.body.mode != Mode::Seat || !person.body.leave(r) { return false; }
    streets.release(p.driver);
    commands.entity(car).remove::<(Passing, Robot)>().insert(Borrowed);
    let mut w = Passer::new(number, 1.8);
    w.minded = true;
    commands.entity(e).remove::<(Chauffeur, Folk)>().insert(w);
    true
}

type Seated<'w, 's> = Query<'w, 's, (Entity, &'static Mind, &'static mut Person, &'static Folk), With<Chauffeur>>;

/// A crash with the player
fn blows(mut commands: Commands, time: Res<Time>, me: Option<Res<Me>>, mut minds: ResMut<Minds>, mut streets: ResMut<Streets>, mut rides: Query<(Entity, &mut Ride, Option<&mut Passing>, Option<&Mine>)>, heroes: Query<(&Person, Option<&Fighter>), Without<Chauffeur>>, mut seated: Seated, mut open: Local<HashMap<Entity, Quarrel>>, mut rest: Local<HashMap<Entity, f32>>, mut before: Local<HashMap<Entity, f32>>, mut calls: MessageWriter<Reported>) {
    let Some(me) = me else { open.clear(); return };
    let Ok((hero, gun)) = heroes.get(me.hero) else { return };
    let (dt, minds) = (time.delta_secs(), &mut *minds);
    rest.retain(|_, t| { *t -= dt; *t > 0.0 });
    if let Some(Ok((car, r, _, Some(mine)))) = me.drives.map(|c| rides.get(c)) {
        let fast = before.get(&car).copied().unwrap_or(r.vehicle.speed.length());
        for (e, _, p, m) in &rides {
            let (Some(p), Some(m)) = (p, m) else { continue };
            if e == car || !m.struck() || !(mine.met(e) || m.met(car)) || rest.contains_key(&e) || !minds.wheel.contains_key(&p.driver) { continue; }
            let own = before.get(&e).copied().unwrap_or(0.0);
            let q = open.entry(e).or_insert(Quarrel { t: 0.0, force: 0.0, fault: fast > own * 0.7 });
            q.force = q.force.max(m.blow());
        }
    }
    before.clear();
    before.extend(rides.iter().filter(|r| r.3.is_some()).map(|r| (r.0, r.1.vehicle.speed.length())));
    open.retain(|e, q| {
        let Ok((_, mut ride, Some(mut p), _)) = rides.get_mut(*e) else { return false };
        let Some(&who) = minds.wheel.get(&p.driver) else { return false };
        let at = ride.vehicle.place.as_vec3();
        let first = q.t == 0.0;
        q.t += dt;
        p.hold = p.hold.max(0.4);
        let voice = seated.iter().find(|s| s.2.body.seat.is_some_and(|s| s.car == *e)).map_or(*e, |s| s.0);
        if first {
            streets.traffic.avoid(p.driver, 1.0);
            let lame = ride.rpm <= 0.0;
            let c = Context { mine: KINDS[ride.kind as usize].entry.id.as_str(), hit: q.force, lame, ..default() };
            minds.say(voice, who, None, at, if q.fault { Say::Crash } else { Say::Sorry }, c);
            if q.fault { minds.folk.suffer(who, (q.force / 7.0).clamp(0.1, 1.0)); }
            debug!("{} was hit by the player: {:.1} m/s, the player's fault: {}", minds.folk.all[who].name, q.force, q.fault);
        }
        if q.t < 1.4 || ride.vehicle.speed.length() > 0.5 && q.t < 5.0 { return true; }
        rest.insert(*e, 6.0);
        p.hold = 0.0;
        let far = hero.body.place.as_vec3().distance(at);
        if !q.fault || far > 45.0 { return false; }
        let person = seated.iter_mut().find(|s| s.2.body.seat.is_some_and(|s| s.car == *e) && s.2.body.mode == Mode::Seat);
        let d = minds.chooser.choose(&minds.folk.all[who], armed(gun), minds.strength, &Choice::ALL, &mut minds.folk.rand);
        debug!("{}: {:?}", minds.folk.all[who].name, d.choice);
        match (d.choice, person) {
            (Choice::Go, _) => { if minds.roll() < 0.4 { minds.say(voice, who, None, at, Say::Leave, default()); } }
            (Choice::Flee, _) => { if let Some(v) = streets.traffic.find(p.driver) { v.panic = 8.0; } }
            (does, person) => {
                if let Some((man, _, mut person, folk)) = person && gets_out(&mut commands, &mut streets, *e, &ride, &p, man, &mut person, folk.0) {
                    ride.blink = 3;
                    commands.entity(man).insert(Out { car: *e, does, t: 0.0, there: 0.0, said: 0, decision: Some(d) });
                    return false;
                }
                // a bus driver stays in the seat
 p.hold = 3.0; if does == Choice::Police { calls.write(Reported { by: voice, at }); } minds.say(voice, who, None, at, if does == Choice::Police { Say::Police } else { Say::Shout }, default());
            }
        }
        false
    });
}

/// Out of the car: up to the player, and back again when all has been said
fn out(mut commands: Commands, time: Res<Time>, me: Option<Res<Me>>, moves: Res<Moves>, mut minds: ResMut<Minds>, rides: Query<&Ride>, heroes: Query<&Person, Without<Passer>>, mut people: Query<(Entity, &mut Out, &mut Mind, &mut Passer, &mut Person, Option<&mut Fighter>)>, mut calls: MessageWriter<Reported>) {
    let Some(Ok(hero)) = me.map(|m| heroes.get(m.hero)) else { return };
    let (dt, minds) = (time.delta_secs(), &mut *minds);
    for (e, mut o, mut m, mut w, mut p, mut f) in &mut people {
        let (o, m, w, p) = (&mut *o, &mut *m, &mut *w, &mut *p);
        w.stop = 0.5; // the walk along the street waits
        if !p.body.alive { commands.entity(e).remove::<Out>(); continue; }
        if p.body.mode != Mode::Walk || m.bout.is_some() { continue; }
        o.t += dt;
        if w.flee > 0.0 { continue; }
        let car = hero.body.seat.filter(|_| hero.body.in_car()).and_then(|s| Some((s.car, rides.get(s.car).ok()?)));
        // to the driver's window, or to the player themselves
        let goal = car.map_or(hero.body.place, |(_, r)| { let d = r.cabin.door(0); r.vehicle.outside(d + Vec3::X * d.x.signum() * 0.55) });
        let d = (goal - p.body.place).as_vec3();
        let (l, way) = (d.xz().length(), d.xz().normalize_or(Vec2::Y));
        let gone = car.is_some_and(|c| c.1.vehicle.speed.length() > 3.0) || l > 30.0 || d.y.abs() > 3.0 || !hero.body.alive;
        let at = p.body.chest().as_vec3();
        let to = hero.body.chest() - p.body.chest();
        let see = Want { face: Some((to.x as f32).atan2(to.z as f32)), look_at: Some(hero.body.chest() + DVec3::Y * 0.4), ..default() };
        let acts = &moves.0.acts[WHO[p.look as usize % WHO.len()].woman() as usize];
        let mut done = o.t > 24.0;
        if o.does == Choice::Police {
            if o.said == 0 { o.said = 1; calls.write(Reported { by: e, at }); minds.say(e, m.who, Some(p.look), at, Say::Police, default()); }
            (p.body.act, p.want) = (Some(acts.phone[0]), see);
            done |= o.t > 9.0;
        } else if gone {
            // shouts after them
            if o.said < 9 { (o.said, o.there) = (9, 0.0); minds.say(e, m.who, Some(p.look), at, Say::Shout, default()); }
            o.there += dt;
            (p.body.act, p.want) = (Some(acts.talk[m.who % 2]), see);
            done |= o.there > 3.0;
        } else if l > if car.is_some() { 0.45 } else { 1.5 } && o.there <= 0.0 || l > 3.0 {
            p.body.act = None;
            let q = round(p.body.place, goal, &rides, way);
            p.want = Want { go: q, pace: if l > 5.0 && o.does == Choice::Fight { Pace::Run } else { Pace::Walk }, look_at: see.look_at, ..default() };
            if o.said == 0 && l < 7.0 { o.said = 1; minds.say(e, m.who, Some(p.look), at, if car.is_some() { Say::Drag } else { Say::Shout }, default()); }
        } else {
            o.there += dt;
            if o.does == Choice::Fight && car.is_none() { fight::fight(&mut commands, minds, e, m, p, f.take(), o.decision.take()); o.does = Choice::Shout; o.there = 6.0; continue; }
            p.want = see;
            if o.does == Choice::Fight { // bangs on the car
                p.body.act = None;
                match &mut f { None => { commands.entity(e).try_insert(Fighter::default()); } Some(f) => if f.blows().0 <= 0.0 && o.there > 1.1 * (o.said as f32) { o.said += 1; f.punch = Some(None); } }
                if o.said == 4 { o.said = 5; minds.say(e, m.who, Some(p.look), at, Say::Drag, default()); }
                done |= o.there > 9.0;
            } else {
                p.body.act = Some(acts.talk[m.who % 2]);
                if o.said < 2 && o.there > 2.5 { o.said = 2; let kind = minds.folk.all[m.who].traits.kind > 0.55; minds.say(e, m.who, Some(p.look), at, if kind { Say::Settle } else { Say::Shout }, default()); }
                done |= o.there > 7.0;
            }
        }
        if done {
            p.body.act = None;
            if let Some(d) = o.decision.take() { m.since = Some((d, 0.0, p.body.health)); }
            commands.entity(e).remove::<Out>().insert(Robbed::back(o.car));
        }
    }
}
/// The way there, round a car that stands in between
fn round(at: DVec3, to: DVec3, rides: &Query<&Ride>, way: Vec2) -> Vec2 {
    for r in rides {
        let v = &r.vehicle;
        if v.place.distance_squared(at) > 64.0 { continue; }
        let (a, b) = (v.inside(at) - Vec3::Z * v.mid, v.inside(to) - Vec3::Z * v.mid);
        let (x, z) = (v.size.x / 2.0 + 0.4, v.size.y / 2.0 + 0.4);
        // does the straight line go through it?
        let hits = (1..16).any(|i| { let q = a.lerp(b, i as f32 / 16.0); q.x.abs() < x - 0.12 && q.z.abs() < z - 0.12 && q.xz().distance(a.xz()) < 5.0 });
        if !hits { continue; }
        // along the side one stands at until past the end that is nearer
        let end = if (a.z - z).abs() + (b.z - z).abs() < (a.z + z).abs() + (b.z + z).abs() { 1.0 } else { -1.0 };
        let corner = if a.z.abs() > z - 0.1 { Vec3::new(if b.x.abs() > 0.1 { b.x.signum() } else { 1.0 } * (x + 0.3), 0.0, a.z.signum() * (z + 0.25)) } else { Vec3::new(a.x.signum() * (x + 0.3), 0.0, end * (z + 0.3)) };
        let d = (v.outside(corner + Vec3::Z * v.mid) - at).as_vec3().xz();
        if d.length() > 0.2 { return d.normalize(); }
    }
    way
}

/// What drivers think of the player's driving, and of a barrel in the window
fn remarks(mut commands: Commands, time: Res<Time>, me: Option<Res<Me>>, mut minds: ResMut<Minds>, mut streets: ResMut<Streets>, rides: Query<(Entity, &Ride, Option<&Passing>)>, heroes: Query<(&Person, Option<&Fighter>), Without<Chauffeur>>, mut seated: Seated, mut all: Local<HashMap<u32, Patience>>, mut was: Local<Option<[f64; 2]>>, mut wait: Local<f32>) {
    let Some(me) = me else { all.clear(); return };
    *wait += time.delta_secs();
    if *wait < 0.2 { return; }
    let dt = std::mem::take(&mut *wait);
    let (minds, streets) = (&mut *minds, &mut *streets);
    let Ok((hero, gun)) = heroes.get(me.hero) else { return };
    let at = hero.body.place;
    let car = me.drives.and_then(|c| rides.get(c).ok());
    let here = [at.x, at.z];
    let red = car.is_some_and(|c| c.1.vehicle.speed.length() > 2.0) && was.replace(here).is_some_and(|w| (w[0] - here[0]).hypot(w[1] - here[1]) < 20.0 && streets.traffic.over_red(w, here, car.unwrap().1.vehicle.heading as f64));
    all.retain(|d, _| minds.wheel.contains_key(d));
    let aims = car.is_none() && armed(gun) && hero.body.alive && hero.body.hold.as_ref().is_some_and(|h| h.aiming);
    let ahead = hero.body.heading.sin_cos();
    let mut near: Vec<(f64, Entity, &Ride, &Passing)> = rides.iter().filter_map(|(e, r, p)| Some((r.vehicle.place.distance(at), e, r, p?))).filter(|r| r.0 < 34.0).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut told = false;
    for (far, e, r, p) in near {
        let Some(&who) = minds.wheel.get(&p.driver) else { continue };
        let green = streets.traffic.drivers.iter().find(|d| d.id == p.driver).is_some_and(|d| streets.traffic.green_ahead(d));
        let Some(d) = streets.traffic.find(p.driver) else { continue };
        let q = all.entry(p.driver).or_default();
        q.quiet -= dt;
        let t = minds.folk.all[who].traits;
        let place = r.vehicle.place.as_vec3();
        let to = (r.vehicle.place - at).as_vec3().xz();
        // ---------- a weapon points at them
        if aims && far < 15.0 && to.dot(Vec2::new(ahead.0, ahead.1)) > far as f32 * 0.985 {
            q.aimed += dt;
            if q.aimed > 0.25 && q.quiet <= 0.0 {
                q.quiet = 10.0;
                minds.folk.suffer(who, 0.4);
                let person = seated.iter_mut().find(|s| s.2.body.seat.is_some_and(|s| s.car == e));
                let voice = person.as_ref().map_or(e, |p| p.0);
                minds.say(voice, who, None, place, Say::Gun, default());
                runs(&mut commands, minds, streets, e, r, p, who, person.map(|s| (s.0, s.2, s.3.0)), t.courage < 0.65);
            }
            continue;
        }
        q.aimed = 0.0;
        let Some((mine, h, _)) = car else { continue };
        let v = h.vehicle.speed.length();
        let way = r.vehicle.outside(Vec3::Z) - r.vehicle.place;
        let front = (at - r.vehicle.place).dot(way);
        let leads = d.ahead_of().filter(|l| l.0 == Who::Other(mine.to_bits())).map(|l| l.1);
        let c = Context { target: KINDS[h.kind as usize].entry.id.as_str(), mine: KINDS[r.kind as usize].entry.id.as_str(), green, ..default() };
        let mut say = None;
        if let Some(gap) = leads {
            if !q.led && gap < d.speed * 0.55 + 1.0 && d.speed > 5.0 && v > 2.0 { say = Some(Say::Cut); }
            let (stands, slow) = (v < 0.5 && d.speed < 0.5 && gap < 9.0, v >= 0.5 && v < d.limit().min(17.0) as f32 * 0.45 && gap < 14.0);
            if stands || slow { q.t += dt; } else { q.t = 0.0; }
            if q.t > 3.0 + 6.0 * t.patience && !(d.held() && !green) { say = Some(if stands { Say::Jam } else { Say::Slow }); q.t = 0.0; }
        } else { q.t = 0.0; }
        q.led = leads.is_some();
        if h.horn && front < -2.0 && front > -18.0 && far < 18.0 && way.dot(h.vehicle.outside(Vec3::Z) - h.vehicle.place) > 0.7 { say = say.or(Some(Say::Honked)); }
        if red && !told && far < 30.0 { say = Some(Say::Red); }
        let Some(say) = say.filter(|_| q.quiet <= 0.0) else { continue };
        told = true;
        q.quiet = 9.0 + 8.0 * t.patience;
        if say != Say::Honked { d.honk = d.honk.max(0.5 + 0.7 * t.temper as f64); }
        let mood = &mut minds.folk.all[who].mood;
        mood.anger = (mood.anger + 0.12 * (0.4 + t.temper)).min(1.0);
        let voice = seated.iter().find(|s| s.2.body.seat.is_some_and(|s| s.car == e)).map_or(e, |s| s.0);
        minds.say(voice, who, None, place, say, c);
    }
}

/// Fear for their life: drives off, or leaves the car behind if that is quicker
#[allow(clippy::too_many_arguments)]
fn runs(commands: &mut Commands, minds: &mut Minds, streets: &mut Streets, car: Entity, r: &Ride, p: &Passing, who: usize, person: Option<(Entity, Mut<Person>, u16)>, leaves: bool) {
    let stuck = streets.traffic.find(p.driver).is_some_and(|d| d.held() || d.ahead_of().is_some_and(|l| l.1 < 6.0) || !d.rails);
    if (leaves || stuck) && let Some((e, mut b, number)) = person && gets_out(commands, streets, car, r, p, e, &mut b, number) {
        debug!("{} leaves the car and runs", minds.folk.all[who].name);
        commands.entity(e).insert(Robbed::runs(car));
        return;
    }
    if let Some(d) = streets.traffic.find(p.driver) { d.panic = 9.0; }
}

fn shots(mut commands: Commands, mut bangs: MessageReader<Bang>, mut minds: ResMut<Minds>, mut streets: ResMut<Streets>, rides: Query<(Entity, &Ride, &Passing)>, mut seated: Seated) {
    let Some(b) = bangs.read().last().copied() else { return };
    let (minds, streets) = (&mut *minds, &mut *streets);
    for (e, r, p) in &rides {
        let far = r.vehicle.place.as_vec3().distance(b.at);
        let Some(&who) = minds.wheel.get(&p.driver).filter(|_| far < b.far) else { continue };
        if streets.traffic.find(p.driver).is_none_or(|d| d.panic > 5.0) { continue; }
        let t = minds.folk.all[who].traits;
        let mood = &mut minds.folk.all[who].mood;
        mood.fear = (mood.fear + 0.4 * (1.2 - t.courage)).min(1.0);
        streets.traffic.avoid(p.driver, 0.5);
        let person = seated.iter_mut().find(|s| s.2.body.seat.is_some_and(|s| s.car == e));
        let leaves = far < 14.0 && t.courage < 0.3;
        let voice = person.as_ref().map_or(e, |p| p.0);
        if minds.roll() < 0.3 { minds.say(voice, who, None, r.vehicle.place.as_vec3(), Say::Shots, default()); }
        runs(&mut commands, minds, streets, e, r, p, who, person.map(|s| (s.0, s.2, s.3.0)), leaves);
    }
}
