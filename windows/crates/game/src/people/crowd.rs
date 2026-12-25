//! People in the street, by the rules of `crowd.js` of the browser game: they walk along the kerb, stop, talk, get out of each other's way, run from cars and
//! panic when somebody is hit. They come and go out of sight around the player.

use super::body::{Event, Mode, Pace, STREET, Want};
use super::looks::{FOLK, Looks, OFFICER, WHO};
use super::{Dice, Happened, Moves, People, Person, Ride, edge, hero::Me, pavement, slope, spawn};
use crate::city::{Eye, Town};
use crate::lan::Guest;
use crate::look::{Level, Quality};
use bevy::math::DVec3;
use bevy::prelude::*;
use shared::physics::World as _;
use std::f64::consts::TAU;

/// Somebody in the street whom this game moves
#[derive(Component)]
pub struct Passer { pub number: u16, side: f64, pub dir: f64, pace: f32, dice: Dice, think: f32, pub stop: f32, pub flee: f32, away: Vec2, go: Vec2, stuck: f32, gone: f32, pair: Option<Entity>, speaks: bool, /// ordinary, merry or angry talk
    mood: usize, keep: bool, pub face: Option<f32>, curious: bool, /// somebody with a mind of their own (minds/): dodges cars, takes fright and strikes back by other rules
    pub minded: bool, /// stands at the kerb and wants to get across
    pub waits: bool }

const NEAR: f64 = 26.0;
const FAR: f64 = 75.0;

#[derive(Resource)]
pub(super) struct Street { pub(super) dice: Dice, wait: f32, since: f32, pub(super) looks: Vec<u8>, change: f32 }

impl Passer {
    pub fn new(number: u16, side: f64) -> Passer {
        let mut dice = Dice::new(number as u32 + 77);
        let (dir, pace, think) = (if dice.roll() < 0.5 { 1.0 } else { -1.0 }, dice.between(0.93, 1.07), dice.between(0.0, 0.3));
        Passer { number, side, dir, pace, dice, think, stop: 0.0, flee: 0.0, away: Vec2::ZERO, go: Vec2::ZERO, stuck: 0.0, gone: 0.0, pair: None, speaks: false, mood: 0, keep: false, face: None, curious: false, minded: false, waits: false }
    }
    /// Saw something ugly at this place: every second one runs from it
    pub(super) fn shy(&mut self, p: &mut Person, from: DVec3) {
        let d = (p.body.place - from).as_vec3().xz();
        let l = d.length();
        if self.minded || !(0.3..9.0).contains(&l) || self.dice.roll() < 0.5 { return; }
        (self.away, self.stop) = (d / l, 0.0);
        self.flee = self.dice.between(2.0, 4.0);
        part(self, p);
    }
}
/// What the people in the street make up their minds to do; whoever knows better for one of them comes after this
#[derive(SystemSet, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Think;

/// How many people are around the player
pub fn most(l: Level) -> usize { match l { Level::Low => 14, Level::Medium => 20, _ => 26 } }

pub fn plugin(app: &mut App) {
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |t| t.subsec_nanos() ^ t.as_secs() as u32);
    app.insert_resource(Street { dice: Dice::new(seed), wait: 0.0, since: 0.0, looks: Vec::new(), change: 0.0 })
        .add_systems(Update, (come_and_go, think).chain().in_set(Think).in_set(People::Think))
        .add_systems(Update, scare.in_set(People::After).after(People::Move));
}

/// Height as a share of 1.78 m; the same in every game
pub fn size(look: u8, number: u16) -> f32 {
    if look == *OFFICER { return 1.8 / 1.78; }
    let mut d = Dice::new(number as u32 * 7 + 3);
    if WHO[look as usize % WHO.len()].woman() { d.between(1.60, 1.72) / 1.78 } else { d.between(1.70, 1.86) / 1.78 }
}

/// Today's people: a few looks at a time, so that the graphics card holds few pictures; one of them changes now and then
pub(super) fn today(s: &mut Street, n: usize) {
    let pick = |s: &mut Street, i: usize| { let woman = i % 5 >= 3; for _ in 0..200 { let l = 1 + s.dice.below(*FOLK - 1); if WHO[l].woman() == woman && !s.looks.contains(&(l as u8)) { return l as u8; } } 1 };
    while s.looks.len() < n { let l = pick(s, s.looks.len()); s.looks.push(l); }
    if s.change > 45.0 { s.change = 0.0; let i = s.dice.below(n); let l = pick(s, i); s.looks[i] = l; }
}

fn come_and_go(mut commands: Commands, time: Res<Time>, town: Res<Town>, me: Option<Res<Me>>, eye: Res<Eye>, quality: Res<Quality>, camera: Query<&Transform, With<Camera3d>>, moves: Res<Moves>, mut looks: ResMut<Looks>, mut s: ResMut<Street>, (mut numbers, games): (ResMut<crate::car::Numbers>, Res<crate::games::Games>),
    mut people: Query<(Entity, &mut Passer, &Person, Has<super::Claimed>)>, guests: Query<&Person, (With<Guest>, Without<Passer>)>, hero: Query<&Person, (Without<Guest>, Without<Passer>)>) {
    let Some(me) = me.filter(|_| games.rules().is_none_or(|r| r.people)) else { for (e, ..) in &people { commands.entity(e).despawn(); } s.since = 0.0; return };
    let (Ok(hero), Ok(camera)) = (hero.get(me.hero), camera.single()) else { return };
    let (dt, center, ahead) = (time.delta_secs(), hero.body.place, *camera.forward());
    s.since += dt; s.change += dt;
    let seen = |p: DVec3| { let d = p.as_vec3() + Vec3::Y - eye.0; d.dot(ahead) > d.length() * 0.45 };
    let mut n = 0;
    for (e, mut w, p, claimed) in &mut people {
        let at = p.body.place;
        let d = at.distance(center);
        w.gone = if p.body.alive { 0.0 } else { w.gone + dt };
        if d > FAR * 1.25 || !claimed && (d > 30.0 && !seen(at) && (!p.body.alive || d > FAR) || w.gone > 60.0 && !seen(at)) { commands.entity(e).despawn(); } else { n += 1; }
    }
    // the others' people count too where the players are close together
    let around = n + guests.iter().filter(|g| g.body.place.distance(center) < FAR).count();
    let most = if center.y > crate::metro::DEEP { most(quality.0) } else { 0 }; // nobody new up there while the player is in the metro
    s.wait -= dt;
    if s.wait > 0.0 || around >= most || n >= shared::net::MAX_CROWD { return; }
    today(&mut s, 12);
    let first = s.since < 4.0;
    s.wait = if first { 0.03 } else { 0.35 };
    let free = |town: &Town, at: DVec3| people.iter().map(|p| p.2).chain(&guests).all(|p| p.body.place.distance(at) > 1.5) && town.city.collide(at.x, at.z, 0.5, at.y + 0.9).is_none() && town.city.water.off(at.x, at.z) <= 0.0;
    for _ in 0..14 {
        let s = &mut *s;
        let (a, d) = (s.dice.roll() as f64 * TAU, if first { s.dice.between(7.0, FAR as f32 * 0.8) } else { s.dice.between(NEAR as f32, FAR as f32 * 0.9) } as f64);
        let side = s.dice.between(1.1, 2.8) as f64;
        let Some(at) = pavement(&town, center.x + a.sin() * d, center.z + a.cos() * d, side) else { continue };
        let d = at.distance(center);
        if d > FAR || !first && d < 45.0 && seen(at) || !free(&town, at) || town.city.inside(at.x, at.z) { continue; }
        let mut put = |at: DVec3, heading: f32, look: u8| -> Option<Entity> {
            let model = looks.get(look, false)?;
            let number = numbers.next();
            let e = spawn(&mut commands, &moves, model, look, size(look, number), STREET, number as u32, at, heading);
            commands.entity(e).insert(Passer::new(number, side));
            Some(e)
        };
        let look = s.looks[s.dice.below(s.looks.len())];
        // sometimes a friend is standing there to talk to
        let a = s.dice.roll() as f64 * TAU;
        let there = at + DVec3::new(a.sin(), 0.0, a.cos()) * s.dice.between(0.95, 1.25) as f64;
        let two = s.dice.roll() < 0.3 && around + 1 < most && free(&town, there) && edge(&town, there.x, there.z).is_some_and(|e| e > 0.6);
        let heading = if two { a as f32 } else { s.dice.between(-3.0, 3.0) };
        let Some(e) = put(at, heading, look) else { return };
        if two {
            let look = s.looks[s.dice.below(s.looks.len())];
            if let Some(f) = put(there, a as f32 + std::f32::consts::PI, look) {
                let long = s.dice.between(25.0, 90.0);
                let mood = match s.dice.below(10) { 0 => 2, 1..=4 => 1, _ => 0 };
                for (e, f, speaks, face) in [(e, f, true, a as f32), (f, e, false, a as f32 + std::f32::consts::PI)] { commands.entity(e).entry::<Passer>().and_modify(move |mut w| { (w.pair, w.speaks, w.stop, w.face, w.mood) = (Some(f), speaks, long, Some(face), mood); }); }
            }
        }
        return;
    }
}

fn think(time: Res<Time>, town: Res<Town>, moves: Res<Moves>, me: Option<Res<Me>>, rides: Query<&Ride>, mut people: Query<(Entity, &mut Passer, &mut Person)>, others: Query<&Person, Without<Passer>>) {
    let Some(me) = me else { return };
    let dt = time.delta_secs();
    let cars: Vec<(DVec3, Vec3)> = rides.iter().map(|r| (r.vehicle.place, r.vehicle.speed)).filter(|c| c.1.length() > 3.0).collect();
    let hero = others.get(me.hero).ok().filter(|h| !h.body.in_car()).map(|h| h.body.place);
    let all: Vec<(Entity, DVec3, bool, bool)> = people.iter().map(|(e, w, p)| (e, p.body.place, p.body.alive && p.body.mode == Mode::Walk, w.speaks)).collect();
    let walkers: Vec<DVec3> = all.iter().filter(|a| a.2).map(|a| a.1).chain(others.iter().filter(|p| !p.body.in_car()).map(|p| p.body.place)).collect();
    for (_, mut w, mut p) in &mut people {
        let (w, p) = (&mut *w, &mut *p);
        w.stop = (w.stop - dt).max(0.0);
        w.flee = (w.flee - dt).max(0.0);
        w.think -= dt;
        if w.think < 0.0 && p.body.mode == Mode::Walk && p.body.alive { w.think = w.dice.between(0.18, 0.28); decide(w, p, &town, &moves, &cars, hero, &all, &walkers); }
        let b = &mut p.body;
        // steps aside for the player instead of standing inside them
        if let Some(h) = hero && b.mode == Mode::Walk { let d = (b.place - h).with_y(0.0); let l = d.length(); if l < 0.5 && l > 0.01 { let q = d / l * (0.5 - l); b.place.x += q.x; b.place.z += q.z; } }
        let look = p.want.look_at;
        p.want = if w.flee > 0.0 { b.act = None; w.keep = false; Want { go: w.away, pace: Pace::Sprint, ..default() } }
            else if w.stop <= 0.0 { Want { go: w.go * w.pace, pace: Pace::Walk, ..default() } }
            else { Want { face: w.face, look_at: look, pace: Pace::Walk, ..default() } };
    }
}

pub fn part(w: &mut Passer, p: &mut Person) { if w.pair.take().is_some() { w.stop = w.stop.min(w.dice.between(0.0, 1.5)); w.face = None; p.body.act = None; p.want.look_at = None; } }

fn decide(w: &mut Passer, p: &mut Person, town: &Town, moves: &Moves, cars: &[(DVec3, Vec3)], hero: Option<DVec3>, all: &[(Entity, DVec3, bool, bool)], walkers: &[DVec3]) {
    let at = p.body.place;
    let free = |x: f64, z: f64, r: f64| town.city.collide(x, z, r, at.y + 0.9).is_none() && town.city.water_at(x, z, at.y) < 0.1;
    // a car that will pass within arm's reach in the next moment and a half
    for (c, v) in cars.iter().filter(|_| !w.minded) {
        let (d, v) = ((at - *c).as_vec3().xz(), v.xz());
        let sp = v.length();
        let along = d.dot(v) / sp;
        if along < -1.0 || along > sp * 1.5 + 3.0 { continue; }
        let off = d - v / sp * along;
        let miss = off.length();
        if miss > 1.9 { continue; }
        w.away = if miss > 0.2 { off / miss } else { Vec2::new(v.y, -v.x) / sp };
        (w.flee, w.stop) = (1.1, 0.0);
        return part(w, p);
    }
    if w.flee > 0.0 { if !free(at.x + w.away.x as f64, at.z + w.away.y as f64, 0.4) { w.away = Vec2::new(w.away.y, -w.away.x); } return; }
    let acts = &moves.0.acts[WHO[p.look as usize % WHO.len()].woman() as usize];
    if let Some(q) = w.pair {
        let Some(q) = all.iter().find(|a| a.0 == q).filter(|q| q.2 && w.stop > 0.0) else {
            let bye = w.stop <= 0.0 && w.mood < 2 && w.dice.roll() < 0.6;
            part(w, p);
            if bye { (p.body.act, w.stop) = (Some(acts.bye), moves.0.motion.clips[acts.bye].length - 0.1); }
            return;
        };
        let over = p.body.act.is_none() || p.body.act_left() < 0.3;
        if w.speaks == q.3 { w.speaks = !w.speaks; } else if w.speaks && over && w.dice.roll() < 0.45 { w.speaks = false; }
        if over || p.body.act.is_some_and(|a| if w.speaks { !acts.says[w.mood].contains(&a) } else { !acts.hears[w.mood].contains(&a) }) && w.dice.roll() < 0.5 {
            let list = if w.speaks { &acts.says[w.mood] } else { &acts.hears[w.mood] };
            let n = w.dice.below(list.len());
            p.body.act = Some(if p.body.act == Some(list[n]) { list[(n + 1) % list.len()] } else { list[n] });
        }
        p.want.look_at = Some(q.1 + DVec3::Y * 1.55);
        return;
    }
    if w.stop > 0.0 { p.want.look_at = hero.filter(|h| w.curious && h.distance(at) < 4.0).map(|h| h + DVec3::Y * 1.55); return; }
    if p.body.act.is_some() && !w.keep { p.body.act = None; }
    if w.dice.roll() < 0.006 {
        (w.stop, w.face) = (w.dice.between(4.0, 14.0), None);
        w.curious = w.dice.roll() < 0.6;
        let n = w.dice.below(acts.alone.len() + 2);
        let (clip, once) = if n < 2 { (acts.phone[n], false) } else { acts.alone[n - 2] };
        p.body.act = Some(clip);
        w.keep = n < 2;
        if once { w.stop = moves.0.motion.clips[clip].length + if moves.0.motion.clips[clip].tags.is_empty() { 0.0 } else { 0.7 }; }
        return;
    }
    if w.keep && w.dice.roll() < 0.01 { w.keep = false; p.body.act = None; }
    let Some((e, g)) = edge(town, at.x, at.z).zip(slope(town, at.x, at.z)) else { if w.go == Vec2::ZERO { w.go = Vec2::new(p.body.heading.sin(), p.body.heading.cos()); } return };
    let k = ((w.side - e) * 0.7).clamp(-1.2, 1.2);
    let mut to = Vec2::new((-g[1] * w.dir + g[0] * k) as f32, (g[0] * w.dir + g[1] * k) as f32);
    // step round whoever is in front, keeping to the right
    for q in walkers {
        let d = (*q - at).as_vec3().xz();
        let l = d.length();
        if !(0.01..1.9).contains(&l) { continue; }
        if d.dot(to) / l > 0.4 { let k = (1.9 - l) * 0.9; to += Vec2::new(-to.y, to.x) * k; }
    }
    let to = to.normalize_or(Vec2::Y);
    if !free(at.x + to.x as f64 * 0.8, at.z + to.y as f64 * 0.8, 0.35) { w.stuck += 1.0; if w.stuck > 3.0 { w.dir = -w.dir; w.stuck = 0.0; } } else { w.stuck = (w.stuck - 0.2).max(0.0); }
    w.go = to;
}

impl Passer {
    /// Runs away from a place for so many seconds
    pub fn run_from(&mut self, p: &mut Person, at: DVec3, seconds: f32) {
        let d = (p.body.place - at).as_vec3().xz();
        self.away = d.try_normalize().unwrap_or(Vec2::Y);
        (self.flee, self.stop) = (seconds, 0.0);
        part(self, p);
    }
}

/// Everybody close by runs away from a place where somebody was struck
fn scare(mut told: MessageReader<Happened>, mut people: Query<(Entity, &mut Passer, &mut Person)>) {
    for h in told.read() {
        let Event::Struck(_) = h.what else { continue };
        for (e, mut w, mut p) in &mut people {
            if e == h.who || w.minded { continue; }
            let d = (p.body.place.as_vec3() - h.at).xz();
            let l = d.length();
            if !(0.3..16.0).contains(&l) { continue; }
            (w.away, w.stop) = (d / l, 0.0);
            w.flee = w.dice.between(3.0, 5.0);
            part(&mut w, &mut p);
        }
    }
}
