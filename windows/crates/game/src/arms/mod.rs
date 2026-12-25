//! Weapons and fighting, by the rules of `combat.js` of the browser game. Anybody may hold a weapon: put a `Fighter` on their `Person`.
//! The order in a picture: `control` (the player's keys, before people move), the people move with their weapons (`hold.rs`), `fight` (shots, blows, grenades and what
//! they do), then the camera, then what is seen of it (`fx.rs`).

mod blood;
mod control;
mod ears;
pub mod fx;
pub mod hold;
mod hud;
pub mod kinds;
pub mod link;
pub mod models;
mod paint;
pub mod throws;
pub mod trace;

pub use control::{Drill, Hand, all};

use crate::car::{Mine, Ride};
use crate::city::Town;
use crate::lan::{Guest, Net};
use crate::people::{Dice, Happened, People, Person, body::{Body, Event, Mode, Pace}, crowd::Passer, hero::Me, looks::WHO};
use bevy::ecs::system::SystemParam;
use bevy::math::DVec3;
use bevy::prelude::*;
use blood::Blood;
use ears::{Ears, Say};
use fx::{Fx, Things};
use hold::Hold;
use kinds::{ARMS, FISTS, Grip, Thrown, Weapon, arm};
use models::Models;
use shared::net::{Deed, Key};
use std::f32::consts::TAU;
use throws::{Flying, Throws};
use trace::{Field, Met, Part, Shells, Skin, What, chest, floor, world};

/// A person was hurt by somebody's weapon or fists
#[derive(Message, Clone, Copy, Debug)]
pub struct Harm { pub who: Entity, pub by: Entity, pub much: f32, pub fists: bool }
/// A shot or a blast that everybody within `far` metres hears
#[derive(Message, Clone, Copy, Debug)]
pub struct Bang { pub at: Vec3, pub far: f32 }

pub struct ArmsPlugin;
impl Plugin for ArmsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Violence>().add_message::<Harm>().add_message::<Bang>().init_resource::<Shells>().init_resource::<Blood>().init_resource::<Throws>()
            .configure_sets(Update, (Control.after(People::Think).before(People::Move), Fight.in_set(People::After).after(People::Move).before(crate::view::Chased)))
            .add_systems(Update, (brawl, faces).chain().in_set(Control))
            .add_systems(Update, fight.in_set(Fight)).add_systems(Update, warm);
        fx::plugin(app);
        ears::plugin(app);
        models::plugin(app);
        control::plugin(app);
        link::plugin(app);
        hud::plugin(app);
    }
}
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Control;
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Fight;

/// Somebody fires a gun (`to` is None) or hurts somebody else: the police want to know
#[derive(Message, Clone, Copy, Debug)]
pub struct Violence { pub by: Entity, pub to: Option<Entity>, pub dead: bool }

/// What is left in a weapon, and beside it
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Load { pub mag: u16, pub spare: u16 }
#[derive(Clone, Copy)]
enum Later { Say(Say), Brass }
struct Blow { t: f32, high: bool, aim: Option<Entity> }

/// Somebody who can fight: what they carry and what they are doing with it. The weapon in the hands themselves is `Body::hold`.
#[derive(Component)]
pub struct Fighter {
    pub id: u8, pub bag: [Option<Load>; ARMS.len()], cool: f32, bloom: f32, /// how much worse than the weapon they shoot
    pub spread: f32, scoped: bool, right: bool, /// which way to look, while there is a reason
    pub face: Option<f32>, wait: f32, queued: bool, toss: f32, empty: f32, blow: Option<Blow>, turning: f32, calm: f32, /// keeps the guard up
    pub stay: bool, later: Vec<(f32, u8, Later)>,
    /// Shoot, strike or throw now, with whatever is in the hand
    pub trigger: bool, /// strike with the hands even if there is nobody near
    pub punch: Option<Option<Entity>>, pub load: bool, put: Option<u8>, /// weapons taken in hand last by somebody angry
    angry: Option<(f32, f32)>,
}
impl Default for Fighter { fn default() -> Self { let mut bag = [None; ARMS.len()]; bag[0] = Some(Load { mag: 0, spare: 0 }); Fighter { id: FISTS, bag, cool: 0.0, bloom: 0.0, spread: 1.0, scoped: false, right: false, face: None, wait: 0.0, queued: false, toss: 0.0, empty: 0.0, blow: None, turning: 0.0, calm: 0.0, stay: false, later: Vec::new(), trigger: false, punch: None, load: false, put: None, angry: None } } }
impl Fighter {
    pub fn arm(&self) -> &'static Weapon { arm(self.id) }
    pub fn loading(&self) -> bool { self.wait > 0.0 }
    /// Seconds until the next blow, and whether one is on its way
    pub fn blows(&self) -> (f32, bool) { (self.cool.max(0.0), self.blow.is_some()) }
    /// Fights the player for so many seconds
    pub fn anger(&mut self, seconds: f32) { self.angry = Some((seconds, 0.6)); }
    pub fn angry(&self) -> bool { self.angry.is_some() }
    pub fn calm_down(&mut self, b: &mut Body) { (self.angry, self.stay, self.face) = (None, false, None); hold_of(b).guarding = false; }
    fn left(&self) -> Load { self.bag[self.id as usize].unwrap_or(Load { mag: 0, spare: 0 }) }
    pub fn give(&mut self, id: u8) { let w = arm(id); match &mut self.bag[id as usize] { Some(l) if w.throws.is_some() => l.mag += 1, Some(l) => l.spare += w.mag, l => *l = Some(Load { mag: w.mag, spare: w.spare }) } }
    /// Takes a weapon in hand; it must be in the bag
    pub fn equip(&mut self, id: u8) { if self.bag[id as usize].is_none() { self.give(id); } self.put = Some(id); }
    fn ready(&self, b: &Body) -> bool { b.alive && (b.mode == Mode::Walk || b.mode == Mode::Seat && self.arm().short()) }
    fn can(&self, b: &Body) -> bool { self.ready(b) && self.cool <= 0.0 && self.wait <= 0.0 }
}
/// Behind the loading screen a weapon and the marks on vehicles stand before the camera, so that the first shot does not wait for its shaders
fn warm(mut things: Things, mut models: ResMut<Models>, screen: Res<State<crate::ui::Mode>>, camera: Query<&Transform, With<Camera3d>>, mut shown: Local<Vec<Entity>>) {
    if *screen.get() != crate::ui::Mode::Loading { for e in shown.drain(..) { things.commands.entity(e).despawn(); } return; }
    let Ok(c) = camera.single() else { return };
    if !shown.is_empty() { return; }
    let at = Transform::from_translation(c.translation + c.forward() * 2.0).with_rotation(c.rotation);
    if let Some(e) = models.put(&mut things.commands, kinds::PISTOL, at, false) { shown.push(e); shown.extend(things.samples(at)); }
}
fn turn_of(a: f32) -> f32 { a.sin().atan2(a.cos()) }
pub fn hold_of(b: &mut Body) -> &mut Hold { if b.hold.is_none() { b.hold = Some(Box::new(Hold::new(&b.rig))); } b.hold.as_mut().unwrap() }

/// Whoever aims looks there and walks slowly
fn faces(mut people: Query<(&mut Person, &Fighter)>) {
    for (mut p, f) in &mut people {
        if p.remote { continue; }
        let Some(face) = f.face else { continue };
        let aiming = p.body.hold.as_ref().is_some_and(|h| h.aiming);
        p.want.face = Some(face);
        if aiming && p.want.go != Vec2::ZERO { p.want.pace = Pace::Walk; }
    }
}

/// People in the street who hit back: they come close, keep the guard up and strike now and then
fn brawl(time: Res<Time>, me: Option<Res<Me>>, mut people: Query<(Entity, &mut Person, &mut Fighter, &mut Passer)>, all: Query<&Person, Without<Passer>>, mut dice: Local<Option<Dice>>) {
    let Some(hero) = me.and_then(|m| all.get(m.hero).ok().map(|p| (m.hero, p))) else { return };
    let (dt, dice) = (time.delta_secs(), dice.get_or_insert_with(|| Dice::new(31)));
    for (_, mut p, mut f, mut w) in &mut people {
        let Some((mut left, mut wait)) = f.angry.filter(|_| !w.minded) else { continue }; // minds/fight.rs leads those with a mind
        let (p, f) = (&mut *p, &mut *f);
        let d = (hero.1.body.place - p.body.place).as_vec3().with_y(0.0);
        let l = d.length();
        left -= dt;
        if left < 0.0 || !p.body.alive || !hero.1.body.alive || l > 22.0 || hero.1.body.in_car() || p.body.health < 28.0 {
            (f.angry, f.stay, f.face) = (None, false, None);
            hold_of(&mut p.body).guarding = false;
            if p.body.alive { w.run_from(p, hero.1.body.place, 5.0); }
            continue;
        }
        let way = d / l.max(1e-3);
        f.stay = true;
        f.face = Some(way.x.atan2(way.z));
        let h = hold_of(&mut p.body);
        (h.guarding, h.target) = (true, hero.1.body.place + DVec3::Y * 1.4);
        p.body.act = None;
        p.want = default();
        p.want.go = if l > 0.98 { Vec2::new(way.x, way.z) } else { Vec2::ZERO };
        p.want.pace = if l > 3.0 { Pace::Run } else { Pace::Walk };
        if p.body.mode == Mode::Walk && l < 1.2 { wait -= dt; if wait < 0.0 { wait = dice.between(0.7, 1.7); f.punch = Some(Some(hero.0)); } }
        f.angry = Some((left, wait));
    }
}

/// Everything that a shot or a blow can touch
#[derive(SystemParam)]
struct Stage<'w, 's> {
    fx: ResMut<'w, Fx>, blood: ResMut<'w, Blood>, ears: ResMut<'w, Ears>, models: ResMut<'w, Models>, things: Things<'w, 's>, hand: ResMut<'w, Hand>, post: ResMut<'w, link::Post>,
    streets: ResMut<'w, crate::traffic::Streets>, blows: ResMut<'w, crate::damage::Blows>, me: Option<Res<'w, Me>>, net: ResMut<'w, Net>, games: Res<'w, crate::games::Games>,
    people: Query<'w, 's, (Entity, &'static mut Person, Option<&'static mut Fighter>, Option<&'static mut Passer>, Option<&'static Guest>)>,
    rides: Query<'w, 's, (Entity, &'static Ride, Option<&'static mut Mine>)>, violence: MessageWriter<'w, Violence>, harm: MessageWriter<'w, Harm>, bangs: MessageWriter<'w, Bang>,
}

enum Do { Say(Say), Brass, Shoot, Toss, Land(Blow) }

fn fight(time: Res<Time>, town: Res<Town>, settings: Res<crate::ui::Settings>, mut shells: ResMut<Shells>, mut throws: ResMut<Throws>, mut told: MessageReader<Happened>, mut s: Stage) {
    let dt = time.delta_secs();
    let hurt: Vec<(Entity, f32)> = told.read().filter_map(|h| if let Event::Hurt(k) = h.what { Some((h.who, k)) } else { None }).collect();
    if s.me.is_none() { throws.flying.clear(); s.post.clear(); return; }
    let hero = s.me.as_ref().unwrap().hero;
    if s.me.as_ref().unwrap().armed { for r in &s.rides { shells.fetch(r.1.kind); } }
    // whoever fights for the first time gets hands that know how
    for (_, mut p, f, ..) in &mut s.people { if let Some(f) = f && f.id != hold_of(&mut p.body).id && f.put.is_none() { let id = f.id; hold_of(&mut p.body).take(id); } }
    let busy: Vec<Entity> = s.people.iter().filter(|p| p.2.is_some()).map(|p| p.0).collect();
    let field = Field::new(&town, &shells, s.people.iter().map(|p| (p.0, p.1)), s.rides.iter().map(|r| (r.0, r.1)));
    s.news(&field, &mut throws);
    for who in &busy { for a in s.step(*who, dt, &field) { s.act(*who, a, &field, &mut throws); } }
    s.fly(dt, &field, &mut throws);

    // blood of falls, crashes and cars; that of shots is drawn where they land
    for (who, k) in hurt {
        let Ok((_, p, ..)) = s.people.get(who) else { continue };
        if k < 9.0 || trace::child(p.look) || p.body.spared || p.body.in_car() { continue; }
        let (at, d, dead) = (p.body.chest().as_vec3() + Vec3::Y * if p.body.lying().is_some() { 0.0 } else { 0.3 }, p.body.blow, !p.body.alive);
        s.blood.hit(&mut s.fx, &town, at, d.normalize_or(Vec3::Y), (k / 32.0).min(2.0));
        if k > 22.0 { s.blood.drip(who, at, k.min(100.0)); }
        if dead { s.blood.dying(who, k.min(60.0)); }
    }
    let people = &s.people;
    s.blood.step(dt, &mut s.fx, &town, !settings.blood, |e| people.get(e).ok().map(|p| p.1));
    for (p, big) in std::mem::take(&mut s.fx.rang) { s.ears.say(if big { Say::Hull } else { Say::Casing }, p); }
    // a person who looks at the city without a body cannot be hit
    if let Ok((_, p, ..)) = s.people.get(hero) && !p.body.alive { s.hand.connect = 0; }
}

impl Stage<'_, '_> {
    fn hero(&self) -> Option<Entity> { self.me.as_ref().map(|m| m.hero) }

    /// Clocks of one fighter, and what is due now
    fn step(&mut self, who: Entity, dt: f32, field: &Field) -> Vec<Do> {
        let (mut due, hero) = (Vec::new(), self.hero());
        let Ok((_, mut p, Some(mut f), _, _)) = self.people.get_mut(who) else { return due };
        let hero = Some(who) == hero;
        let (remote, f, b) = (p.remote, &mut *f, &mut p.body);
        if let Some(id) = f.put.take() && f.bag[id as usize].is_some() && (id != f.id || hold_of(b).id != id) {
            (f.id, f.wait, f.bloom, f.cool, f.queued, f.toss, f.empty) = (id, 0.0, 0.0, 0.35, false, 0.0, 0.0);
            f.later.clear();
            hold_of(b).take(id);
            if id != FISTS { due.push(Do::Say(Say::Draw)); }
        }
        self.models.fetch(f.id);
        let w = f.arm();
        if std::mem::take(&mut f.load) { due.extend(reload(f, b)); }
        if std::mem::take(&mut f.trigger) {
            if w.melee() { f.punch = f.punch.or(Some(None)); } else if f.can(b) {
                if w.throws.is_some() {
                    if f.left().mag > 0 { (f.cool, f.toss) = (1.05, 0.3); hold_of(b).strike(true, 0.85, 0.3, None); due.push(Do::Say(Say::Swish)); }
                } else if f.left().mag == 0 { f.cool = 0.25; due.push(Do::Say(Say::Dry)); due.extend(reload(f, b)); } else {
                    let h = hold_of(b);
                    h.hot = 1.1;
                    if h.aim < 0.75 { f.queued = true; } else { f.cool = 1.0 / w.rate; f.bag[f.id as usize].as_mut().unwrap().mag -= 1; due.push(Do::Shoot); }
                }
            }
        }
        if let Some(aim) = f.punch.take() && w.melee() && b.alive && b.mode == Mode::Walk && f.cool <= 0.0 {
            let len = 1.0 / w.rate;
            let at = len * if w.grip.is_some() { 0.46 } else { 0.36 };
            (f.cool, f.calm, f.right) = (len * 0.92, 3.0, !f.right);
            let aim = aim.or_else(|| nearest(field, who, b, w.reach + 0.75, 1.0));
            let high = self.fx.dice.roll() < 0.55;
            let mut point = None;
            let h_aiming = b.hold.as_ref().is_some_and(|h| h.aiming);
            let ahead = (Quat::from_rotation_y(b.heading) * Vec3::new(0.0, 1.35, 4.0)).as_dvec3() + b.place;
            let target = if let Some(a) = aim.and_then(|a| field.figure(a)) {
                let d = a.place - b.place.as_vec3();
                if !h_aiming { f.face = Some(d.x.atan2(d.z)); f.turning = len; }
                if w.grip.is_none() { point = Some(a.part(if high { Part::Head } else { Part::Torso }).as_dvec3()); }
                (a.place + Vec3::Y * 1.32).as_dvec3()
            } else { ahead };
            let h = hold_of(b);
            (h.guarding, h.target) = (true, target);
            h.strike(f.right, len, at, point);
            f.blow = Some(Blow { t: at, high, aim });
            if hero { self.post.tell(None, Deed::Strike { right: f.right }); }
            due.push(Do::Say(if w.grip.is_some() { Say::Swish } else { Say::Swing }));
        }

        f.cool -= dt;
        f.bloom = (f.bloom - dt * 0.055).max(0.0);
        let ok = b.mode == Mode::Walk || b.mode == Mode::Seat;
        if f.turning > 0.0 { f.turning -= dt; if f.turning <= 0.0 && !hold_of(b).aiming { f.face = None; } }
        if f.calm > 0.0 { f.calm -= dt; if f.calm <= 0.0 && !f.stay && !remote { hold_of(b).guarding = false; } }
        let id = f.id;
        f.later.retain_mut(|(t, i, what)| { *t -= dt; if *t > 0.0 { return true; } if *i == id { due.push(match what { Later::Say(s) => Do::Say(*s), Later::Brass => Do::Brass }); } false });
        if f.wait > 0.0 {
            if !ok || !b.alive { f.wait = 0.0; f.later.clear(); } else {
                f.wait -= dt;
                if f.wait <= 0.0 { let l = f.bag[id as usize].as_mut().unwrap(); let n = (w.mag - l.mag).min(l.spare); l.mag += n; l.spare -= n; }
            }
        }
        if f.toss > 0.0 { f.toss -= dt; if f.toss <= 0.0 && b.mode == Mode::Walk && b.alive && f.left().mag > 0 && w.throws.is_some() { f.bag[id as usize].as_mut().unwrap().mag -= 1; f.empty = 0.55; due.push(Do::Toss); } }
        if f.empty > 0.0 {
            f.empty -= dt;
            if f.empty <= 0.0 { if f.left().mag > 0 { let h = hold_of(b); (h.thrown, h.draw) = (false, 0.0); } else { f.bag[id as usize] = None; f.put = Some((0..ARMS.len() as u8).find(|k| arm(*k).slot == w.slot && f.bag[*k as usize].is_some_and(|l| l.mag > 0)).unwrap_or(FISTS)); } }
        }
        if f.queued {
            let h = hold_of(b);
            if !ok || f.wait > 0.0 || !w.gun() { f.queued = false; } else if h.aim >= 0.8 { f.queued = false; if f.left().mag > 0 { f.bag[id as usize].as_mut().unwrap().mag -= 1; f.cool = 1.0 / w.rate; due.push(Do::Shoot); } } else { h.hot = 1.1; }
        }
        if let Some(a) = &mut f.blow { a.t -= dt; if a.t <= 0.0 { let a = f.blow.take().unwrap(); if b.mode == Mode::Walk && b.alive && !remote { due.push(Do::Land(a)); } } }
        due
    }

    fn act(&mut self, who: Entity, a: Do, field: &Field, throws: &mut Throws) {
        match a {
            Do::Say(s) => if let Ok((_, p, ..)) = self.people.get(who) { self.ears.say(s, chest(&p.body)); },
            Do::Shoot => self.shoot(who, None, field),
            Do::Brass => self.brass(who),
            Do::Toss => self.toss(who, field, throws),
            Do::Land(b) => self.land(who, b, field),
        }
    }

    fn brass(&mut self, who: Entity) {
        let Ok((_, p, Some(f), ..)) = self.people.get(who) else { return };
        let (Some(h), w) = (p.body.hold.as_ref(), f.arm()) else { return };
        let Some(shell) = w.shell else { return };
        let (from, dir) = (h.point(p.body.root, w.eject).as_vec3(), h.direction(p.body.root));
        let fx = &mut *self.fx;
        let v = dir.cross(Vec3::Y).normalize_or(Vec3::X) * fx.r(1.4, 2.4) + Vec3::Y * fx.r(1.2, 2.2) + dir * fx.r(-0.6, 0.2) + p.body.velocity;
        self.things.casing(fx, from, v, shell);
    }

    /// One shot. `told`: it was fired in another player's game, and only looks and sounds here
    fn shoot(&mut self, who: Entity, told: Option<(u8, Vec3, Vec3, u32)>, field: &Field) {
        let hero = self.hero();
        let Ok((_, mut p, Some(mut f), ..)) = self.people.get_mut(who) else { return };
        let (p, f) = (&mut *p, &mut *f);
        let id = told.map_or(f.id, |t| t.0);
        let w = arm(id);
        let (root, body) = (p.body.root, chest(&p.body));
        let (speed, place, mine) = (p.body.speed, body, Some(who) == hero);
        let h = hold_of(&mut p.body);
        let (from, dir) = if let Some((_, o, d, _)) = told { (o, d) } else { let m = h.point(root, w.muzzle).as_vec3(); let d = h.target.as_vec3() - m; (m, if d.length_squared() < 0.3 { h.direction(root) } else { d }) };
        let dir = dir.normalize_or(Vec3::Z);
        // no shooting through a wall that the barrel pokes into
        let way = from - body;
        let start = if told.is_none() && world(field.town, body, way.normalize_or(dir), way.length()).is_some() { body } else { from };
        h.kick(w.kick / 0.017 * if w.grip == Some(Grip::Pistol) { 1.0 } else { 0.75 });
        self.fx.muzzle(from, dir, w.flash);
        self.ears.say(Say::Shot(id), from);
        if told.is_none() { self.violence.write(Violence { by: who, to: None, dead: false }); }
        if w.pump { f.later.extend([(0.23, id, Later::Say(Say::Slide)), (0.3, id, Later::Brass)]); } else if w.cycle { f.later.extend([(0.52, id, Later::Say(Say::Slide)), (0.52, id, Later::Brass)]); } else if w.shell.is_some() { f.later.push((0.0, id, Later::Brass)); }
        let wide = (w.spread + if w.hip > 0.0 && !f.scoped && mine { w.hip } else { 0.0 } + f.bloom + (speed * 0.006).min(0.03)) * f.spread;
        let seed = told.map_or_else(|| (self.fx.dice.roll() * 16777215.0) as u32 | 1, |t| t.3);
        if told.is_none() { f.bloom = (f.bloom + w.bloom).min(0.06); }
        let mut dice = Dice::new(seed);
        let right = dir.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = right.cross(dir);
        let mut best = 0u8;
        for i in 0..w.pellets {
            let (a, r) = (dice.roll() * TAU, dice.roll().sqrt() * wide);
            let d = (dir + right * a.cos() * r + up * a.sin() * r).normalize();
            let met = field.trace(start, d, w.range, Some(who));
            if i % 2 == 0 { self.fx.tracer(from, met.map_or(start + d * w.range, |m| m.point)); }
            let far = met.map_or(w.range, |m| m.t);
            // past the ear
            let ear = self.ears.nearest(start, d, far);
            if !mine && ear.0 < 2.2 && ear.1 > 2.0 { self.ears.close(Say::Whizz, ear.0, 1.0); }
            let Some(m) = met else { continue };
            let fall = (1.0 - (m.t - w.near) / (w.range - w.near) * 0.65).clamp(0.35, 1.0);
            best = best.max(self.impact(field.town, who, &m, d, w, id, w.damage * fall, told.is_some()));
            if let What::Car(car, Skin::Glass) = m.what { // through the window, at whoever sits there
                let on = m.point + d * 0.06;
                let hit = field.people.iter().filter(|q| q.who != who && q.car == Some(car)).find_map(|q| q.meets(on, d, 2.6).map(|(t, part)| Met { t: m.t + t, what: What::Person(q.who, part), point: on + d * t, normal: -d }));
                if let Some(m) = hit { best = best.max(self.impact(field.town, who, &m, d, w, id, w.damage * fall * 0.85, told.is_some())); }
            }
        }
        if told.is_some() { return; }
        if mine { self.hand.connect = self.hand.connect.max(best); self.hand.kick += w.kick; }
        if mine { self.post.tell(None, Deed::Shot { weapon: id, from: from.to_array(), dir: dir.to_array(), seed }); }
        self.scare(place, 42.0, 8.0);
    }

    /// A bullet lands. The answer: 0 nobody, 1 somebody is hit, 2 it was their last
    fn impact(&mut self, town: &Town, by: Entity, m: &Met, d: Vec3, w: &Weapon, id: u8, damage: f32, told: bool) -> u8 {
        match m.what {
            What::Person(who, part) => {
                self.blood.hit(&mut self.fx, town, m.point, d, if w.pellets > 1 { 0.35 } else { (0.35 + damage * part.factor() / 60.0).clamp(0.5, 2.0) });
                self.ears.say(Say::Flesh, m.point);
                if told { 0 } else { self.strike(by, who, part, m.point, damage * part.factor(), d, w.push, id) }
            }
            What::Ground | What::Wall => {
                let ground = m.what == What::Ground;
                self.fx.dust(town, m.point, m.normal, if ground { 0x8b8478 } else { 0xb5a78f }, if w.pellets > 1 { 0.6 } else { 1.0 });
                self.fx.hole(m.point, m.normal, if ground { 0.06 } else { 0.08 });
                if self.fx.dice.roll() < 0.25 { self.fx.sparks(town, m.point, m.normal, 0.5); }
                self.ears.say(Say::Stone, m.point);
                0
            }
            What::Car(car, skin) => {
                let glass = skin == Skin::Glass;
                if skin != Skin::Tyre && let Ok((_, r, _)) = self.rides.get(car) { let at = (r.vehicle.place.as_vec3(), r.turn); self.things.on_car(&mut self.fx, car, at, m.point, m.normal, glass); }
                if glass { self.fx.glass(town, m.point, m.normal); } else { self.fx.sparks(town, m.point, m.normal, 1.0); }
                self.ears.say(match skin { Skin::Glass => Say::Glass, Skin::Metal => Say::Metal, Skin::Tyre => Say::Stone }, m.point);
                self.blows.0.push(crate::damage::Blow { car, at: m.point, normal: m.normal, told, how: crate::damage::How::Bullet { joules: kinds::joules(id), skin } });
                0
            }
        }
    }

    /// Somebody takes a hit. A person of another player's game is hurt there, by a message
    fn strike(&mut self, by: Entity, who: Entity, part: Part, at: Vec3, damage: f32, d: Vec3, push: f32, id: u8) -> u8 {
        let damage = (damage.min(100.0) * 10.0).round() / 10.0;
        if let Ok((_, p, _, _, Some(g))) = self.people.get(who) {
            if !p.body.alive { return 0; }
            if by != who { self.violence.write(Violence { by, to: Some(who), dead: false }); }
            self.post.tell(Some(g.key.owner), Deed::Hit { to: g.key.number, part: part as u8, weapon: id, damage, push, dir: d.to_array(), at: at.to_array() });
            return 1;
        }
        self.wound(by, who, part, at, damage, d, push, id)
    }
    fn wound(&mut self, by: Entity, who: Entity, part: Part, at: Vec3, damage: f32, d: Vec3, push: f32, id: u8) -> u8 {
        let hero = self.hero();
        let owner = if Some(by) == hero { self.net.id() as i32 } else { self.people.get(by).ok().and_then(|p| p.4.map(|g| g.key.owner as i32)).unwrap_or(-1) };
        let Ok((e, mut p, f, passer, _)) = self.people.get_mut(who) else { return 0 };
        let damage = if Some(who) == hero && p.body.alive { self.post.wounded(owner, id, part, damage) } else { damage };
        let (w, p) = (arm(id), &mut *p);
        if trace::child(p.look) { return 0; }
        if !p.body.alive { p.body.hit(d, at.as_dvec3(), push); return 0; }
        let bleeds = !w.melee() || w.cuts;
        p.body.wound(damage, d);
        p.body.hit(d, at.as_dvec3(), push);
        if bleeds { self.blood.drip(who, at, damage); }
        let dead = !p.body.alive;
        if by != who { self.violence.write(Violence { by, to: Some(who), dead }); }
        self.harm.write(Harm { who, by, much: damage, fists: w.melee() });
        if dead { if bleeds { self.blood.dying(who, 60.0); } return 2; }
        if p.body.mode == Mode::Walk {
            if w.throws.is_some() { let k = push / w.push; if k > 0.25 { p.body.knock(d * 5.0 * k); } }
            else if !w.melee() && (p.body.health < 22.0 || part == Part::Leg && p.body.speed > 3.5 && self.fx.dice.roll() < 0.7) { p.body.knock(d * 1.2); }
        }
        // some hit back, the others run
        if w.melee() && let Some(mut passer) = passer && !passer.minded {
            let brave = if Some(by) != hero { 0.0 } else if WHO[p.look as usize % WHO.len()].woman() { 0.25 } else { 0.7 };
            match f {
                Some(mut f) if f.angry.is_some() => f.angry.as_mut().unwrap().0 = 14.0,
                Some(_) => passer.run_from(p, (at - d).as_dvec3(), 5.0),
                None => { let mut f = Fighter::default(); if self.fx.dice.roll() < brave { f.angry = Some((14.0, self.fx.dice.between(0.5, 1.0))); } else { passer.run_from(p, (at - d).as_dvec3(), 5.0); } self.things.commands.entity(e).try_insert(f); }
            }
        }
        1
    }

    fn scare(&mut self, at: Vec3, far: f32, seconds: f32) {
        self.bangs.write(Bang { at, far });
        for (_, mut p, f, w, _) in &mut self.people {
            let Some(mut w) = w else { continue };
            if w.minded || !p.body.alive || p.body.place.as_vec3().distance(at) > far || f.is_some_and(|f| f.angry.is_some()) { continue; }
            let k = self.fx.dice.between(0.6, 1.0);
            w.run_from(&mut p, at.as_dvec3(), seconds * k);
        }
    }

    /// A fist, a blade or a bat arrives
    fn land(&mut self, who: Entity, b: Blow, field: &Field) {
        let Ok((_, p, Some(f), ..)) = self.people.get(who) else { return };
        let (w, id, body) = (f.arm(), f.id, &p.body);
        let place = body.place.as_vec3();
        let q = b.aim.and_then(|a| field.figure(a)).filter(|a| a.place.distance(place) < w.reach + 0.35).or_else(|| nearest(field, who, body, w.reach, 0.8).and_then(|a| field.figure(a)));
        let ahead = Quat::from_rotation_y(body.heading) * Vec3::Z;
        let heavy = w.grip.is_some();
        let hero = Some(who) == self.hero();
        if let Some(q) = q {
            let d = (q.place - place).with_y(0.0).normalize_or(ahead);
            let part = if b.high { Part::Head } else { Part::Torso };
            let at = q.part(part);
            let health = self.people.get(q.who).map_or(100.0, |p| p.1.body.health);
            self.fx.dust(field.town, at - d * 0.1, -d, 0x9b8f80, 0.18);
            if heavy || b.high && (health < 60.0 || self.fx.dice.roll() < 0.35) { self.blood.hit(&mut self.fx, field.town, at, d, if w.cuts { 0.8 } else if heavy { 0.55 } else { 0.22 }); }
            self.ears.say(if heavy { Say::Whack } else { Say::Punch }, at);
            let weak = health < 45.0 && self.fx.dice.roll() < 0.45;
            let push = if w.push > 0.0 { w.push } else if heavy { 190.0 } else if weak { 185.0 } else { 72.0 };
            let damage = w.damage * if b.high { 1.25 } else { 1.0 } * self.fx.r(0.85, 1.15);
            self.strike(who, q.who, part, at, damage, d, push, id);
            if hero { self.hand.connect = 1; }
            return;
        }
        let o = chest(body);
        if let Some(m) = field.trace(o, ahead, w.reach + 0.2, Some(who)) && let What::Car(car, skin) = m.what {
            self.ears.say(Say::Metal, m.point);
            self.push_car(car, ahead * if heavy { 90.0 } else { 30.0 }, m.point);
            if heavy { self.blows.0.push(crate::damage::Blow { car, at: m.point, normal: m.normal, told: false, how: crate::damage::How::Bat { glass: skin == Skin::Glass } }); }
            if heavy && skin == Skin::Glass { self.fx.glass(field.town, m.point, m.normal); self.ears.say(Say::Glass, m.point); }
        }
    }

    /// A push on a vehicle, N s. One of another player's is pushed by a message
    fn push_car(&mut self, car: Entity, j: Vec3, at: Vec3) {
        let Ok((_, r, mine)) = self.rides.get_mut(car) else { return };
        if let Some(mut m) = mine {
            let v = |v: Vec3| [v.x as f64, v.y as f64, v.z as f64];
            let o = m.car.origin();
            m.car.kick(v(j), v(at - Vec3::new(o[0] as f32, o[1] as f32, o[2] as f32)));
        } else if r.key.owner == self.net.id() || r.key.owner == crate::traffic::KERB {
            // on rails or at the kerb: a blow that is hard enough makes it a full car
            if j.length() / r.spec().mass as f32 > 0.35 { self.streets.jolts.push((car, j, at)); }
        } else if let Some(c) = &mut self.net.client { c.bump(r.key, j.to_array(), at.to_array()); }
    }

    fn toss(&mut self, who: Entity, field: &Field, throws: &mut Throws) {
        let hero = self.hero();
        let Ok((_, mut p, Some(f), ..)) = self.people.get_mut(who) else { return };
        let (id, w) = (f.id, f.arm());
        let b = &mut p.body;
        let (root, body, own) = (b.root, chest(b), Quat::from_rotation_y(b.heading) * Vec3::Z * b.speed.min(3.0) * 0.5);
        let h = hold_of(b);
        h.thrown = true;
        let hand = h.point(root, w.muzzle).as_vec3();
        let way = hand - body;
        let from = if world(field.town, body, way.normalize_or(Vec3::Y), way.length()).is_some() { body } else { hand };
        let v = (throws::aim(from, h.target.as_vec3()) + own).clamp_length_max(21.5);
        let spin = Vec3::new(self.fx.r(-9.0, 9.0), self.fx.r(-4.0, 4.0), self.fx.r(-9.0, 9.0));
        throws.flying.push(Flying::new(Some(who), id, from, v, w.fuse, spin, false));
        if Some(who) == hero { self.post.tell(None, Deed::Throw { weapon: id, from: from.to_array(), speed: v.to_array(), fuse: w.fuse }); }
    }

    /// Grenades in the air, and what they do
    fn fly(&mut self, dt: f32, field: &Field, throws: &mut Throws) {
        let mut bangs = Vec::new();
        for q in &mut throws.flying {
            let (hit, done) = q.step(dt, field.town, &field.cars);
            if hit > 1.2 { self.ears.louder(Say::Clink, q.p, (hit / 7.0).min(1.0)); }
            let at = Transform::from_translation(q.p).with_rotation(q.turn);
            match q.model { Some(e) => { self.things.commands.entity(e).try_insert(at); } None => q.model = self.models.put(&mut self.things.commands, q.id, at, true) }
            if done { bangs.push((q.by, q.id, q.p, q.ghost)); }
            if q.gone.is_some_and(|g| g <= 0.0) && let Some(e) = q.model { self.things.commands.entity(e).try_despawn(); }
        }
        throws.flying.retain(|q| q.gone.is_none_or(|g| g > 0.0));
        for (by, id, p, ghost) in bangs {
            let w = arm(id);
            match w.throws {
                Some(Thrown::Smoke) => { self.fx.smoke(p.with_y(floor(field.town, p + Vec3::Y * 0.4)), w); self.ears.say(Say::Hiss, p); }
                Some(Thrown::Flash) => { self.fx.flash(p); self.ears.louder(Say::Bang, p, 0.7); self.dazzle(p, w, field); self.scare(p, w.radius * 1.5, 7.0); }
                _ => {
                    self.fx.blast(field.town, p);
                    let size = self.fx.r(2.6, 3.4);
                    blood::burn(&mut self.fx, field.town, p, size);
                    self.ears.louder(Say::Bang, p, 1.25);
                    let far = self.ears.far(p);
                    self.hand.jolt((1.0 - far / 32.0).clamp(0.0, 1.0).powi(2), &mut self.fx.dice);
                    self.scare(p, 60.0, 10.0);
                    self.shake(p, w.radius, field);
                    if !ghost { self.blast(by, p, w, id, field); }
                }
            }
        }
    }
    fn dazzle(&mut self, p: Vec3, w: &Weapon, field: &Field) {
        let Some(Ok((_, me, ..))) = self.hero().map(|h| self.people.get(h)) else { return };
        let (eye, ahead) = (self.hand.eye, self.hand.ahead);
        let (to, d) = (p - eye, p.distance(eye));
        if !me.body.alive || d > w.radius || world(field.town, p + Vec3::Y * 0.15, -to / d.max(1e-3), d - 0.4).is_some() { return; }
        let k = (1.0 - d / w.radius).powf(0.6) * if to.dot(ahead) / d.max(1e-3) > 0.35 { 1.0 } else { 0.35 };
        self.hand.dazzle = self.hand.dazzle.max(k);
        self.ears.close(Say::Ringing, 0.0, k);
    }
    /// A grenade damages vehicles in the game that moves them, whoever has thrown it
    fn shake(&mut self, p: Vec3, r: f32, field: &Field) {
        for c in &field.cars {
            let mid = c.place + Vec3::Y * 0.6;
            let d = (mid.distance(p + Vec3::Y * 0.25) - 1.3).max(0.0);
            if d > r * 0.75 { continue; }
            let dir = (mid - p).with_y(0.0).normalize_or_zero();
            self.blows.0.push(crate::damage::Blow { car: c.car, at: mid - dir * 0.8, normal: -dir, told: false, how: crate::damage::How::Blast((1.0 - d / (r * 0.75)).powf(1.3)) });
        }
    }
    fn blast(&mut self, by: Option<Entity>, p: Vec3, w: &Weapon, id: u8, field: &Field) {
        let (at, r) = (p + Vec3::Y * 0.25, w.radius);
        let clear = |to: Vec3| { let d = to - at; let l = d.length(); l < 0.6 || world(field.town, at, d / l, l - 0.35).is_none() };
        let by = by.unwrap_or(Entity::PLACEHOLDER);
        for q in &field.people {
            let Ok((_, body, ..)) = self.people.get(q.who) else { continue };
            let c = chest(&body.body);
            let d = c.distance(at);
            if d > r || !clear(c) { continue; }
            let k = (1.0 - d / r).powf(1.4);
            let dir = ((c - at).with_y(0.0).normalize_or_zero() + Vec3::Y * 0.45).normalize();
            let damage = w.damage * k * if q.car.is_some() { 0.45 } else { 1.0 };
            if damage < 1.0 { continue; }
            if damage > 12.0 { self.blood.hit(&mut self.fx, field.town, c, dir, damage / 45.0); }
            let hit = self.strike(by, q.who, Part::Torso, c, damage, dir, w.push * k, id);
            if Some(by) == self.hero() && q.who != by { self.hand.connect = self.hand.connect.max(hit); }
        }
        for c in &field.cars {
            let mid = c.place + Vec3::Y * 0.6;
            let d = (mid.distance(at) - 1.3).max(0.0);
            if d > r * 0.75 { continue; }
            let f = (1.0 - d / (r * 0.75)).powf(1.3);
            let dir = (mid - at).with_y(0.0).normalize_or_zero();
            self.push_car(c.car, dir * 5200.0 * f + Vec3::Y * 1800.0 * f, mid - dir * 0.8);
        }
    }

    /// What other players' games have told since the last picture
    fn news(&mut self, field: &Field, throws: &mut Throws) {
        for (from, deed) in std::mem::take(&mut self.post.inbox) {
            let sender = self.people.iter().find(|p| p.4.is_some_and(|g| g.key == Key { owner: from, number: 0 })).map(|p| p.0);
            match deed {
                Deed::Shot { weapon, from: o, dir, seed } => if let Some(e) = sender && arm(weapon).gun() && (weapon as usize) < ARMS.len() { self.shoot(e, Some((weapon, o.into(), Vec3::from_array(dir), seed)), field); },
                Deed::Strike { right } => if let Some(e) = sender && let Ok((_, mut p, Some(f), ..)) = self.people.get_mut(e) && f.arm().melee() {
                    let (len, heavy) = (1.0 / f.arm().rate, f.arm().grip.is_some());
                    hold_of(&mut p.body).strike(right, len, len * if heavy { 0.46 } else { 0.36 }, None);
                    self.ears.say(if heavy { Say::Swish } else { Say::Swing }, chest(&p.body));
                },
                Deed::Throw { weapon, from: o, speed, fuse } => if arm(weapon).throws.is_some() && Vec3::from_array(speed).length() < 25.0 {
                    if let Some(e) = sender && let Ok((_, mut p, Some(_), ..)) = self.people.get_mut(e) { hold_of(&mut p.body).strike(true, 0.6, 0.05, None); }
                    throws.flying.push(Flying::new(sender, weapon, o.into(), speed.into(), fuse.clamp(0.2, 5.0), Vec3::new(5.0, 2.0, -4.0), true));
                },
                Deed::Hit { to, part, weapon, damage, push, dir, at } => {
                    let who = if to == 0 { self.hero() } else { self.people.iter().find(|p| p.3.is_some_and(|w| w.number == to)).map(|p| p.0) };
                    let (Some(who), Some(part)) = (who, Part::ALL.get(part as usize)) else { continue };
                    if to == 0 && (self.post.safe > 0.0 || !self.games.hurts(from, self.net.id())) || !(0.0..=100.0).contains(&damage) || !(0.0..=400.0).contains(&push) { continue; }
                    let (at, d) = (Vec3::from_array(at), Vec3::from_array(dir).normalize_or(Vec3::Z));
                    // blood is drawn at the shot itself; a blow of the hand tells of it only here
                    let w = arm(weapon);
                    if w.melee() { self.ears.say(if w.grip.is_some() { Say::Whack } else { Say::Punch }, at); if w.grip.is_some() { self.blood.hit(&mut self.fx, field.town, at, d, if w.cuts { 0.8 } else { 0.55 }); } }
                    if self.wound(sender.unwrap_or(Entity::PLACEHOLDER), who, *part, at, damage, d, push, weapon) == 2 { self.post.tell(Some(from), Deed::Down { who: to }); }
                }
                Deed::Down { .. } => self.hand.connect = 2,
                Deed::Word { .. } => {}
            }
        }
    }
}

fn reload(f: &mut Fighter, b: &mut Body) -> Option<Do> {
    let (w, l) = (f.arm(), f.left());
    if !w.gun() || f.wait > 0.0 || l.mag >= w.mag || l.spare == 0 || !f.ready(b) { return None; }
    f.wait = w.reload;
    hold_of(b).load(w.reload);
    let steps: &[(f32, Say)] = if w.shells { &[(0.2, Say::ShellIn), (0.4, Say::ShellIn), (0.6, Say::ShellIn), (0.8, Say::ShellIn), (0.92, Say::Slide)] } else { &[(0.2, Say::MagOut), (0.62, Say::MagIn), (0.85, Say::Slide)] };
    let id = f.id;
    f.later.extend(steps.iter().map(|(u, s)| (w.reload * u, id, Later::Say(*s))));
    None
}

/// Whoever stands closest in front, for a blow
fn nearest(field: &Field, who: Entity, b: &Body, reach: f32, cone: f32) -> Option<Entity> {
    let place = b.place.as_vec3();
    let ahead = b.hold.as_ref().filter(|h| h.aiming).map_or(b.heading, |h| { let d = (h.target - b.place).as_vec3(); d.x.atan2(d.z) });
    let mut best = None;
    let mut low = f32::MAX;
    for q in &field.people {
        if q.who == who || !q.alive || q.car.is_some() || (q.place.y - place.y).abs() > 1.0 { continue; }
        let d = (q.place - place).with_y(0.0);
        let (l, a) = (d.length(), turn_of(d.x.atan2(d.z) - ahead).abs());
        if l > reach || a > cone * 1.2 { continue; }
        if l + a * 0.6 < low { low = l + a * 0.6; best = Some(q.who); }
    }
    best
}
