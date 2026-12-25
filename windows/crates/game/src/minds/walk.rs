//! On foot: getting out of the way of cars, crossing the road, taking fright, helping, and small talk.

use super::{Mind, Minds, Reported, Walk, drive::Out};
use crate::arms::{Bang, Fighter};
use crate::city::Town;
use crate::people::{Happened, Moves, People, Person, Ride, body::{Event, Mode, Pace, Want}, crowd::{Passer, part}, edge, hero::Me, looks::WHO, slope, theft::Robbed};
use bevy::math::DVec3;
use bevy::prelude::*;
use shared::minds::gyms::{Car, Danger, Gait, Lesson, Skill, see_car, step_aside};
use shared::minds::lines::{Context, Say};
use shared::minds::net::forward;
use shared::physics::World as _;
use std::collections::HashMap;

/// On the way to the other side
struct Cross { /// the last step of the pavement here, and the first one over there
    from: DVec3, to: DVec3, wide: f32, wait: f32, going: bool, gone: f32 }
#[derive(Default)]
pub struct State {
    /// seconds until the next look around, and how long a car has been coming at them
    look: f32, seen: f32, /// gets out of the way like this for so long
    dodge: f32, way: Vec2, gait: Option<Gait>, /// how the car came at them, how close it was and how fast, and whether the player drove it
    met: Option<(Lesson, bool)>, near: f32, fast: f32, cross: Option<Cross>, /// seconds until they think of crossing again, or of talking
    rest: f32, quiet: f32, stare: f32, /// goes to look at something, or to help
    visit: Option<(Vec3, f32)>, phones: bool, turned: f32,
}
/// How a car moved a moment ago
#[derive(Clone, Copy)]
pub struct Seen { speed: f32, accel: f32 }
/// A car as somebody on foot sees it
struct Coming { at: DVec3, way: Vec2, speed: f32, yaw: f32, accel: f32, half: f32, long: f32, player: bool, horn: bool }

pub fn plugin(app: &mut App) {
    app.add_systems(Update, walk.in_set(Walk).after(super::learn)).add_systems(Update, (shocked, frightened).chain().in_set(People::After).after(crate::arms::Fight));
}

/// The car that will be here first. In the net's own words, with metres from its side
fn worst<'a>(cars: &'a [Coming], at: DVec3) -> Option<(&'a Coming, f32, f32, f32)> {
    cars.iter().filter_map(|c| {
        let d = (at - c.at).as_vec3();
        if d.y.abs() > 2.5 { return None; }
        let (along, side) = (d.xz().dot(c.way), d.x * c.way.y - d.z * c.way.x);
        if along < -c.long / 2.0 - 1.0 || along > c.speed * 2.2 + 5.0 { return None; }
        let t = (along / c.speed).max(0.0);
        let drift = 0.5 * c.yaw * c.speed * t * t;
        // street drivers keep to their lane, the player may do anything
        let room = c.half + if c.player { 1.3 } else { 0.5 };
        ((side - drift).abs() < room || side.abs() < room).then_some((c, along, side, t))
    }).min_by(|a, b| a.3.total_cmp(&b.3))
}
/// Seconds until the next car is on this line across the road
fn quiet_for(cars: &[Coming], a: DVec3, b: DVec3) -> f32 {
    let mid = (a + b) / 2.0;
    let half = (b - a).length() as f32 / 2.0;
    cars.iter().filter(|c| c.speed > 1.0).filter_map(|c| {
        let d = (mid - c.at).as_vec3();
        let (along, side) = (d.xz().dot(c.way), d.x * c.way.y - d.z * c.way.x);
        if d.y.abs() > 2.5 || along < -c.long / 2.0 - 1.0 || side.abs() > half + 1.5 { return None; }
        // it brakes and will stand still before it gets here
        if c.accel < -0.8 && c.speed * c.speed / (2.0 * -c.accel) < along - c.long / 2.0 - 1.0 { return None; }
        Some(((along - c.long / 2.0) / c.speed).max(0.0))
    }).fold(f32::MAX, f32::min)
}

pub fn walk(time: Res<Time>, town: Res<Town>, moves: Res<Moves>, me: Option<Res<Me>>, mut minds: ResMut<Minds>, rides: Query<(Entity, &Ride)>, heroes: Query<(&Person, Option<&Fighter>), Without<Passer>>,
    mut people: Query<(Entity, &mut Mind, &mut Passer, &mut Person, Option<&Fighter>, Has<Robbed>, Has<Out>)>, mut before: Local<HashMap<Entity, Seen>>) {
    let Some(me) = me else { before.clear(); return };
    let Ok((hero, fighter)) = heroes.get(me.hero) else { return };
    let (dt, minds) = (time.delta_secs(), &mut *minds);
    if dt <= 0.0 { return; }
    let mut cars = Vec::new();
    let mut now = HashMap::with_capacity(rides.iter().len());
    for (e, r) in &rides {
        let v = r.vehicle.speed.xz();
        let speed = v.length();
        let was = before.get(&e).copied().unwrap_or(Seen { speed, accel: 0.0 });
        let accel = was.accel + ((speed - was.speed) / dt - was.accel) * (dt * 8.0).min(1.0);
        now.insert(e, Seen { speed, accel });
        if speed < 0.8 { continue; }
        let middle = r.vehicle.outside(Vec3::Z * r.vehicle.mid);
        cars.push(Coming { at: middle, way: v / speed, speed, yaw: r.spin.y, accel, half: r.vehicle.size.x / 2.0, long: r.vehicle.size.y, player: r.driver() == Some(me.hero), horn: r.horn });
    }
    *before = now;
    let foot = !hero.body.in_car() && hero.body.alive;
    let aims = foot && fighter.is_some_and(|f| f.arm().gun()) && hero.body.hold.as_ref().is_some_and(|h| h.aiming);
    for (e, mut mind, mut w, mut p, f, robbed, out) in &mut people {
        let (mind, w, p) = (&mut *mind, &mut *w, &mut *p);
        let who = mind.who;
        let s = &mut mind.walk;
        w.waits = false;
        if !p.body.alive || p.body.mode != Mode::Walk { (s.cross, s.visit, s.seen) = (None, None, 0.0); continue; }
        for t in [&mut s.rest, &mut s.quiet, &mut s.turned, &mut s.look, &mut s.dodge] { *t = (*t - dt).max(0.0); }
        let at = p.body.place;
        let t = minds.folk.all[who].traits;

        // ---------- a car comes
        let coming = worst(&cars, at);
        if let Some((c, along, side, _)) = &coming {
            s.seen += dt;
            let hull = (along.abs() - c.long / 2.0).max(0.0).hypot((side.abs() - c.half).max(0.0));
            if s.met.is_some() { (s.near, s.fast) = (s.near.min(hull), s.fast.max(c.speed)); s.met.as_mut().unwrap().1 |= c.player; }
            // whoever stares at a telephone notices it later, and a horn wakes everybody
            let wakes = if c.horn { 0.03 } else { 0.05 + 0.2 * (1.0 - t.care) + if p.body.act.is_some() { 0.2 } else { 0.0 } };
            if s.look <= 0.0 && s.seen > wakes && c.speed > 2.5 {
                s.look = 0.09 + 0.05 * minds.folk.rand.r();
                let g = slope(&town, at.x, at.z).unwrap_or([0.0; 2]);
                let e = edge(&town, at.x, at.z).unwrap_or(1.0) as f32;
                let kerb = if g[0] as f32 * c.way.y - g[1] as f32 * c.way.x < 0.0 { -1.0 } else { 1.0 };
                let (heading, v) = (c.way.x.atan2(c.way.y), p.body.velocity);
                let x = see_car(&Danger { at: [0.0; 2], v: [v.x, v.z], car: [(c.at.x - at.x) as f32, (c.at.z - at.z) as f32], heading, speed: c.speed, yaw: c.yaw, accel: c.accel, half: c.half, kerb, kerb_far: (-e).max(0.0), courage: t.courage });
                let mut o = [0.0; 3];
                forward(&minds.brains.walker, Skill::Walker.sizes(), &x, &mut o);
                let (way, gait) = step_aside(&o, heading);
                let mut way = Vec2::from(way);
                // not into a wall
                let free = |q: Vec2| town.city.collide(at.x + q.x as f64, at.z + q.y as f64, 0.35, at.y + 0.9).is_none();
                if !free(way) { way = [way.perp(), -way.perp()].into_iter().find(|q| free(*q)).unwrap_or(way); }
                if s.met.is_none() {
                    let mode = if c.accel < -2.5 { Car::Brake } else if c.yaw.abs() > 0.12 { if c.player { Car::Chase } else { Car::Bend } } else { Car::Straight };
                    let turned = p.body.heading - heading;
                    s.met = Some((Lesson::Walker { v: c.speed, along: *along, side: *side, h: turned.sin().atan2(turned.cos()), speed: p.body.speed, kerb, mode }, c.player));
                    (s.near, s.fast) = (hull, c.speed);
                }
                // on the pavement one step may be all it takes, and standing still is no reason to stop talking
                if gait != Gait::Stand || side.abs() < c.half + 0.6 { (s.way, s.gait, s.dodge) = (way, Some(gait), 0.22); }
            }
        } else {
            s.seen = 0.0;
            if s.dodge <= 0.0 && let Some((_, player)) = s.met.take() && s.near < 0.9 && s.fast > 5.0 {
                minds.stats.near += 1;
                let c = Context { close: s.near < 0.3, fast: s.fast > 14.0, zebra: s.cross.is_some(), ..default() };
                if player { minds.folk.suffer(who, (0.06 + s.fast / 200.0_f32).min(0.2)); }
                if player || minds.roll() < 0.3 { minds.say(e, who, Some(p.look), at.as_vec3(), Say::Near, c); }
                s.quiet = s.quiet.max(6.0);
            }
        }
        if s.dodge > 0.0 {
            part(w, p);
            (w.flee, w.stop, s.visit) = (0.2, 0.0, None);
            p.body.act = None;
            p.want = match s.gait { Some(Gait::Stand) | None => default(), Some(g) => Want { go: s.way, pace: if g == Gait::Walk { Pace::Walk } else { Pace::Sprint }, ..default() } };
            continue;
        }
        if robbed || out || w.flee > 0.0 || f.is_some_and(Fighter::angry) { (s.cross, s.visit) = (None, None); continue; }

        // ---------- the player
        let to = (hero.body.place - at).as_vec3();
        let far = to.length();
        if foot && far < 18.0 && to.y.abs() < 2.0 {
            let hand = hero.body.heading.sin() * -to.x + hero.body.heading.cos() * -to.z;
            if aims && hand > far * 0.978 && s.quiet <= 0.0 {
                s.quiet = 8.0;
                minds.folk.suffer(who, 0.25);
                minds.say(e, who, Some(p.look), at.as_vec3(), Say::Gun, default());
                let long = 5.0 + 4.0 * minds.roll();
                w.run_from(p, hero.body.place, long);
                continue;
            }
            if far < 2.4 && s.quiet <= 0.0 && s.cross.is_none() && w.stop <= 0.0 { talk(e, minds, s, w, p, who, far, hero, dt); }
            if far > 3.0 { s.stare = 0.0; }
        }

        // ---------- goes to look, or to help
        if let Some((spot, left)) = &mut s.visit {
            *left -= dt;
            let d = (*spot - at.as_vec3()).xz();
            let l = d.length();
            if *left <= 0.0 || l > 30.0 { s.visit = None; p.body.act = None; w.stop = 0.0; } else {
                w.stop = 0.5;
                let phone = moves.0.acts[WHO[p.look as usize % WHO.len()].woman() as usize].phone[0];
                let face = Some(d.x.atan2(d.y));
                let there = l < 2.3 + (who % 5) as f32 * 0.25;
                p.body.act = (there && s.phones).then_some(phone);
                p.want = if there { Want { face, look_at: Some(spot.as_dvec3() + DVec3::Y * 0.3), ..default() } } else { Want { go: d / l, pace: Pace::Run, ..default() } };
                continue;
            }
        }

        // ---------- the road
        if let Some(c) = &mut s.cross {
            w.stop = 0.5; // the walk along the street waits
            let goal = if c.going { c.to } else { c.from };
            let d = (goal - at).as_vec3().xz();
            let l = d.length();
            c.gone += dt;
            if c.gone > 60.0 { s.cross = None; w.stop = 0.0; continue; }
            if c.going {
                if l < 0.5 { minds.stats.crossed += 1; minds.gap = (minds.gap - 0.01).max(1.0); (s.cross, s.rest) = (None, 40.0); w.stop = 0.0; if minds.roll() < 0.5 { w.dir = -w.dir; } continue; }
                // hurries once a car is in sight
                let late = quiet_for(&cars, at, c.to) < l / 1.4 + 1.0;
                p.want = Want { go: d / l, pace: if late { Pace::Run } else { Pace::Walk }, ..default() };
                continue;
            }
            if l > 0.35 { p.want = Want { go: d / l, pace: Pace::Walk, ..default() }; continue; }
            c.wait += dt;
            w.waits = true;
            let over = (c.to - at).as_vec3().xz();
            // looks left, then right, then left again
            let side = if (c.wait * 0.7) as i32 % 2 == 0 { 1.0 } else { -1.0 };
            let see = at + DVec3::new((over.x + over.y * side) as f64, 1.5, (over.y - over.x * side) as f64);
            p.want = Want { face: Some(over.x.atan2(over.y)), look_at: Some(see), ..default() };
            let need = c.wide / 1.35 + minds.gap * (0.7 + 0.6 * t.care) - 0.6 * t.hurry - (c.wait * 0.03).min(0.5);
            if c.wait > 0.8 + 1.5 * t.care && quiet_for(&cars, at, c.to) > need { c.going = true; }
            else if c.wait > 15.0 + 25.0 * t.patience { (s.cross, s.rest) = (None, 30.0); w.stop = 0.0; }
            continue;
        }
        if w.stop > 0.0 || p.body.speed < 0.4 { continue; }
        let bad = minds.danger_at(at.as_vec3());
        if bad > 0.8 && s.turned <= 0.0 { s.turned = 25.0; if minds.roll() < bad * 0.4 * (0.5 + t.care) { w.dir = -w.dir; } } // somebody was run over here
        if s.rest <= 0.0 {
            s.rest = 1.0;
            if bad < 0.8 && minds.roll() < 0.05 { s.cross = across(&town, at); if s.cross.is_none() { s.rest = 5.0; } }
        }
    }
}

/// Straight over the road that somebody walks along, if there is a pavement on the other side
fn across(town: &Town, at: DVec3) -> Option<Cross> {
    let (road, _) = town.city.road_at(at.x, at.z, at.y)?;
    let (e, g) = (edge(town, at.x, at.z)?, slope(town, at.x, at.z)?);
    let wide = road.width as f64;
    if !(0.3..4.0).contains(&e) || !(3.0..17.0).contains(&wide) { return None; }
    let on = |d: f64| DVec3::new(at.x - g[0] * d, at.y, at.z - g[1] * d);
    let (from, to) = (on(e - 0.45), on(e + wide + 1.1));
    let free = |q: DVec3| town.city.collide(q.x, q.z, 0.4, q.y + 0.9).is_none();
    if !edge(town, to.x, to.z).is_some_and(|e| e > 0.5) || (town.city.height_at(to.x, to.z, at.y) - at.y).abs() > 0.4 { return None; }
    (0..=8).all(|i| free(from.lerp(to, i as f64 / 8.0))).then_some(Cross { from, to, wide: (from - to).length() as f32, wait: 0.0, going: false, gone: 0.0 })
}

/// The player is within reach of a word
#[allow(clippy::too_many_arguments)]
fn talk(e: Entity, minds: &mut Minds, s: &mut State, w: &mut Passer, p: &mut Person, who: usize, far: f32, hero: &Person, dt: f32) {
    let (t, k, at) = (minds.folk.all[who].traits, minds.folk.all[who].memory, p.body.place.as_vec3());
    let fast = hero.body.speed;
    let greeted = minds.clock - minds.folk.all[who].greeted;
    let say = if k.grudge > 0.3 && greeted > 90.0 { if t.courage < 0.4 || k.fear > 0.4 { w.run_from(p, hero.body.place, 4.0); Say::Flee } else { Say::Again } }
        else if fast > 4.0 { if far < 1.1 { Say::Way } else if t.curious > 0.5 { Say::Jog } else { s.quiet = 4.0; return } }
        else if fast < 0.4 { s.stare += dt; if s.stare < 3.5 { return; } if t.kind < 0.45 { Say::Stare } else { Say::Ask } }
        else if greeted > 180.0 && t.kind + k.like > 0.5 { Say::Hello }
        else { s.quiet = 3.0; return };
    (s.quiet, s.stare) = (12.0, 0.0);
    if !minds.say(e, who, Some(p.look), at, say, Context { rare: true, ..default() }) { return; }
    let r = &mut minds.folk.all[who];
    r.greeted = minds.clock;
    r.memory.met += 1;
    if say == Say::Hello { r.memory.like = (r.memory.like + 0.08).min(1.0); }
    minds.folk.dirty = true;
    if w.flee > 0.0 { return; }
    // stops for a word
    let d = hero.body.place - p.body.place;
    if fast < 2.0 { w.stop = 2.5; p.body.act = None; w.face = Some((d.x as f32).atan2(d.z as f32)); }
}

/// Somebody was run over: they learn from it, and those around help, stare, call or run
fn shocked(mut told: MessageReader<Happened>, me: Option<Res<Me>>, mut minds: ResMut<Minds>, rides: Query<&Ride>, mut people: Query<(Entity, &mut Mind, Option<&mut Passer>, &mut Person)>, mut calls: MessageWriter<Reported>) {
    let minds = &mut *minds;
    for h in told.read() {
        let speed = match h.what { Event::Struck(v) => v, Event::Died => 0.0, _ => continue };
        let Some(me) = &me else { continue };
        let player = rides.iter().any(|r| r.driver() == Some(me.hero) && r.vehicle.place.as_vec3().distance(h.at) < r.vehicle.size.y / 2.0 + 3.5);
        if speed > 0.0 && let Ok((_, mut m, _, p)) = people.get_mut(h.who) {
            minds.stats.struck += 1;
            *minds.places.entry(Minds::square(h.at)).or_default() += 1.0;
            let crossing = m.walk.cross.take().is_some();
            if crossing { minds.gap = (minds.gap + 0.4).min(4.0); }
            debug!("{} was run over at {speed:.0} m/s; crossing {crossing}, gap {:.1} s", minds.folk.all[m.who].name, minds.gap);
            if let Some((l, _)) = m.walk.met.take() { minds.teach(l); }
            if player && p.body.alive { m.wronged(minds, (speed / 10.0).clamp(0.3, 1.0)); }
        }
        let mut called = false;
        let mut helpers = 0;
        for (e, mut m, w, mut p) in &mut people {
            let Some(mut w) = w else { continue };
            let d = p.body.place.as_vec3().distance(h.at);
            if e == h.who || d > 18.0 || !p.body.alive || p.body.mode != Mode::Walk || w.flee > 0.0 || m.walk.visit.is_some() { continue; }
            let t = minds.folk.all[m.who].traits;
            let r = minds.roll();
            if r > t.courage + 0.35 { let long = 2.5 + 2.0 * minds.roll(); w.run_from(&mut p, h.at.as_dvec3(), long); if minds.roll() < 0.3 { minds.say(e, m.who, Some(p.look), p.body.place.as_vec3(), Say::Flee, default()); } }
            else if helpers < 4 && t.kind.max(t.curious) > 0.4 {
                helpers += 1;
                part(&mut w, &mut p);
                let phones = !called && t.care > 0.35;
                (m.walk.visit, m.walk.phones, m.walk.cross) = (Some((h.at, 10.0 + 10.0 * r)), phones, None);
                if phones { called = true; if player { calls.write(Reported { by: e, at: h.at }); minds.say(e, m.who, Some(p.look), p.body.place.as_vec3(), Say::Police, default()); } }
            }
        }
    }
}

/// Shots and blasts
fn frightened(mut bangs: MessageReader<Bang>, mut minds: ResMut<Minds>, me: Option<Res<Me>>, mut people: Query<(Entity, &mut Mind, &mut Passer, &mut Person, Option<&mut Fighter>)>) {
    let heard: Vec<Bang> = bangs.read().copied().collect();
    let Some(b) = heard.last() else { return };
    let minds = &mut *minds;
    let gun = me.is_some();
    for (e, mut m, mut w, mut p, f) in &mut people {
        let d = p.body.place.as_vec3().distance(b.at);
        if !gun || d > b.far || !p.body.alive || p.body.mode != Mode::Walk { continue; }
        let t = minds.folk.all[m.who].traits;
        // even the bravest stop fighting somebody who shoots
        if let Some(mut f) = f && f.angry() { f.calm_down(&mut p.body); m.bout = None; }
        if w.flee > 1.5 { continue; }
        let mood = &mut minds.folk.all[m.who].mood;
        mood.fear = (mood.fear + 0.35 * (1.2 - t.courage)).min(1.0);
        (m.walk.cross, m.walk.visit) = (None, None);
        // from far away the curious only look
        if d > b.far * 0.6 && t.courage + t.curious > 1.1 { part(&mut w, &mut p); w.stop = 4.0; let v = b.at - p.body.place.as_vec3(); w.face = Some(v.x.atan2(v.z)); continue; }
        let long = 5.0 + 5.0 * (1.0 - t.courage) + 2.0 * minds.roll();
        w.run_from(&mut p, b.at.as_dvec3(), long);
        if minds.roll() < 0.25 { minds.say(e, m.who, Some(p.look), p.body.place.as_vec3(), Say::Shots, default()); }
    }
}
