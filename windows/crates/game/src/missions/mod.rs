//! Missions: people who give tasks, the way there, clock, pay and saved progress, after `missions/missions.js` of the browser game.
//! They are each player's own, over the network too: the others see the player's car, not the people of the mission.
//! `play` decides what happens and writes it into `Show`; `hud.rs` puts that on the screen, `marks.rs` into the city, `minimap.rs` on the small map.

pub mod actors;
pub mod chime;
pub mod hud;
pub mod marks;
pub mod minimap;
pub mod save;
pub mod story;

use crate::city::Town;
use crate::people::body::{Mode as Moving, Pace, Seat};
use crate::people::People;
use crate::ui::Mode;
use actors::{Actor, Blow, Drone, Kerb, Speech, Stage, chain, flat, toward};
use bevy::math::DVec3;
use bevy::prelude::*;
use chime::{Chimes, Tune};
use hud::{Bar, Big, Guide, Show};
use marks::{AMBER, BLUE, Mark, RED, WHITE};
use save::{Save, som};
use shared::nav::{Along, Nav, Route, Side};
use shared::physics::World as _;
use shared::pilot::{Do, Other, Own, Pilot};
use std::sync::Arc;
use story::{Mission, Said, Story, What};

/// For trying the game out: which mission to begin with, and whether it plays itself
#[derive(Resource, Default)]
pub struct Trial { pub id: Option<String>, pub play: bool }

pub struct MissionsPlugin;
impl Plugin for MissionsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(minimap::MapPlugin).init_resource::<crate::speaker::Speaker>().init_resource::<Show>().init_resource::<Chimes>().init_resource::<Trial>().init_resource::<crate::way::Way>().insert_resource(Save::read(crate::ui::folder()))
            .add_systems(Startup, marks::setup)
            .add_systems(Update, begin.run_if(resource_added::<Town>))
            .add_systems(Update, play.run_if(resource_exists::<Missions>).after(People::Think).before(People::Move).before(crate::arms::Control))
            .add_systems(Update, marks::step.run_if(resource_exists::<Town>).after(People::Move).in_set(People::After))
            .add_systems(PostUpdate, chime::ring);
        hud::plugin(app);
    }
}

/// The streets, for whoever has to find a way
#[derive(Resource)]
pub struct Ways(pub Arc<Nav>);

fn begin(mut commands: Commands, town: Res<Town>) {
    let c = &town.city;
    let nav = Nav::new(include_bytes!("../../../../../public/city/missions/roads.bin"), c.low.map(|v| v + 8.0), c.high.map(|v| v - 8.0));
    let nav = Arc::new(nav);
    commands.insert_resource(minimap::Streets::new(nav.clone()));
    commands.insert_resource(Ways(nav.clone()));
    commands.insert_resource(Missions { story: Arc::new(Story::new(c.low, c.high)), nav, ..default() });
}

/// Somebody who waits with a task
struct Post { mission: Arc<Mission>, kerb: Kerb, spot: Option<(DVec3, f32)>, actor: Option<Actor>, mark: Option<Entity> }
impl Post { fn at(&self) -> DVec3 { self.spot.map_or(self.kerb.at(), |s| s.0) } }

struct Talk { lines: Vec<Said>, i: usize, t: f32, post: String }

/// What a step of a mission remembers
#[derive(Default)]
struct Memo { kerb: Kerb, length: f64, speed: Vec3, push: f32, warned: f32, got: u8, t: f32, actor: Option<usize>, told: bool, small: bool, tip: bool, boarding: bool, gates: Vec<[f64; 2]>, gone: Vec<f64>, gate: usize, phase: u8, n: i32, start: [f64; 3], press: f64, away: f32, held: f32, see: f32, hit: bool, total: f64 }

struct Run {
    m: Arc<Mission>, kerb: Kerb, i: usize, fresh: bool, t: f32, left: Option<f32>, frozen: bool, cargo: f32, blow: Blow, marks: Vec<Entity>, people: Vec<Actor>, drones: Vec<Drone>, rider: Option<Actor>, said: usize,
    /// at the wheel in the last step
    on: Option<bool>, /// a scene that must not be interrupted
    busy: bool, st: Memo,
}

/// After a failure: what went wrong is told once the player is on their feet again
struct Woke { text: String, id: String, t: f32, dead: bool }
enum Ask { Won(Arc<Mission>, bool), Again(String) }
/// Back at the giver, behind a dark screen
struct Retry { id: String, t: f32, moved: bool }
enum Off { Person(Actor, f32), Car(Drone, f32) }

/// The player in this step
#[derive(Clone, Copy)]
struct Now { dt: f32, clock: f32, hero: Entity, at: DVec3, mode: Moving, alive: bool, /// at the wheel
    seated: bool, car: Option<Wheels> }
#[derive(Clone, Copy)]
struct Wheels { e: Entity, at: DVec3, heading: f64, v: Vec3, speed: f64 }

enum Out { Stay, Next, Lose(&'static str) }
/// No car of the mission is there, which should not happen
const LOST: &str = "Mashina yo‘qolib qoldi.";

#[derive(Resource, Default)]
pub struct Missions {
    story: Arc<Story>, pub nav: Arc<Nav>, open: bool, posts: Vec<Post>, run: Option<Run>, talk: Option<Talk>, big: Option<(Ask, f32)>, woke: Option<Woke>, retry: Option<Retry>, leaving: Vec<Off>, next: Option<String>, last: Option<String>,
    goal: Option<[f64; 2]>, /// a place asked for from outside, see way.rs
    wish: Option<[f64; 2]>, way: Option<Route>, along: Option<Along>, off: f32, wait: f32, sub: f32, hint: f32, phone: f32, bark: bool, last_car: Option<Entity>, clock: f32, hidden: bool, dice: u32, pressed: f32, /// for how long the key for giving up is held
    quit: Option<f32>, trial: Tester, /// a match with friends is on: nobody waits with a task
    away: bool,
}
impl Default for Story { fn default() -> Self { Story { places: default(), missions: Vec::new() } } }

pub fn mmss(s: f32) -> String { let s = s.max(0.0) as u32; format!("{}:{:02}", s / 60, s % 60) }
pub fn metres(d: f64) -> String { if d > 950.0 { format!("{:.1} km", d / 1000.0).replace('.', ",") } else { format!("{:.0} m", ((d / 10.0).round() * 10.0).max(10.0)) } }

pub fn play(mut s: Stage, mut m: ResMut<Missions>, mut save: ResMut<Save>, mut show: ResMut<Show>, (mode, way, phone): (Res<State<Mode>>, Res<crate::way::Way>, Res<crate::phone::Phone>), mut trial: ResMut<Trial>, (police, games): (Res<crate::police::Police>, Res<crate::games::Games>)) {
    let m = &mut *m;
    if m.away != games.on() { if games.on() && m.open { m.close(&mut s, &mut show); } m.away = games.on(); }
    if m.away { return; }
    let Some((hero, drives, own, hold)) = s.me.as_ref().map(|me| (me.hero, me.drives, me.own, me.hold)) else { if m.open { m.close(&mut s, &mut show); } return };
    if *mode.get() != Mode::Playing { return; }
    let Ok((at, moving, alive)) = s.people.get(hero).map(|p| (p.body.place, p.body.mode, p.body.alive)) else { return };
    let dt = s.time.delta_secs();
    if drives.is_some_and(|e| s.rides.get(e).is_ok_and(|r| r.1.pedals().is_none())) { m.last_car = drives; } // a bicycle is no car
    let car = drives.or(m.last_car).filter(|c| s.rides.contains(*c)).unwrap_or(own);
    let car = s.rides.get(car).ok().map(|(e, r, _)| { let v = &r.vehicle; Wheels { e, at: v.place, heading: v.heading as f64, v: v.speed, speed: v.speed.dot(r.turn * Vec3::Z) as f64 } });
    let now = Now { dt, clock: m.clock, hero, at, mode: moving, alive, seated: drives.is_some_and(|e| s.rides.get(e).is_ok_and(|r| r.1.pedals().is_none())) && moving == Moving::Seat, car };
    if s.paused.0 || dt <= 0.0 { for d in m.run.iter().flat_map(|r| &r.drones) { s.hold(d); } m.board(&save, &mut show); return; }
    m.clock += dt;
    if !s.cover.0 && let Some(t) = save.note { save.note = None; m.tip(&mut show, t, 9.0); }
    if !m.open { m.open = true; show.money = save.money; m.givers(&mut s, &save, now, &mut show); if let Some(id) = &trial.id { m.retry = Some(Retry { id: id.clone(), t: 0.0, moved: false }); } }
    if let Some(r) = trial.id.take_if(|_| true) { info!("begins with mission {r}"); }
    m.input(&mut s, &mut save, now, &mut show, trial.play);
    m.speak(&mut s, &save, now, &mut show);
    // an arrest ends the mission; the panel waits until they have let go
    if police.holds() { m.lose(&mut s, &mut save, now, &mut show, "Politsiya sizni ushladi"); } else { m.after(&mut s, &save, now, &mut show); }
    m.waiting(&mut s, now, &mut show, way.job.is_some());
    m.leave(&mut s, now);
    m.step(&mut s, &mut save, now, &mut show);
    m.guide(&s.town, now, &way, &mut show);
    if trial.play { m.test(&mut s, now, &show); }
    let still = s.cover.0 || phone.still || m.talk.is_some() || m.retry.is_some() || m.run.as_ref().is_some_and(|r| r.busy);
    if hold != still && let Some(me) = &mut s.me { me.hold = still; }
}

/// The street at a point of the way, called what the screen calls it on the street itself
fn street(town: &Town, p: shared::nav::Place) -> Option<&str> {
    let (r, off) = town.city.road_at(p.x, p.z, 0.0)?;
    let n = town.names.get(usize::try_from(r.name).ok()?)?;
    (off < r.width as f64 / 2.0 + 3.0 && !n.is_empty() && !n.chars().any(|c| ('\u{400}'..'\u{530}').contains(&c))).then_some(n)
}

impl Missions {
    /// Somebody talks, or a mission is on
    pub fn busy(&self) -> bool { self.away || self.talk.is_some() || self.retry.is_some() || self.run.is_some() || self.big.is_some() }
    // for the big map
    pub fn on(&self) -> bool { self.run.is_some() }
    pub fn nav(&self) -> &Arc<Nav> { &self.nav }
    /// Where the mission goes now, or its next giver
    pub fn goal(&self) -> Option<[f64; 2]> { self.goal }
    /// Who waits with a task, and where
    pub fn waiting_at(&self) -> impl Iterator<Item = (&Mission, DVec3)> { self.posts.iter().filter(|_| self.run.is_none()).map(|p| (&*p.mission, p.at())) }
    // ---------- words

    fn say(&mut self, s: &mut Stage, show: &mut Show, l: &Said, t: f32) { show.sub = Some((l.0.clone(), l.1.clone())); self.sub = t; s.tune(Tune::Line); }
    fn tip(&mut self, show: &mut Show, t: &str, secs: f32) { show.tip = t.into(); self.hint = secs; }

    /// Keys for talking, taking part and giving up; whoever comes later in the frame does not see them
    fn input(&mut self, s: &mut Stage, save: &mut Save, now: Now, show: &mut Show, itself: bool) {
        self.pressed += now.dt;
        let pad = |b: GamepadButton| s.pads.iter().any(|g| g.just_pressed(b));
        let panel = self.talk.is_some() || self.big.is_some();
        let mut act = s.keys.just_pressed(KeyCode::KeyE) || pad(GamepadButton::DPadRight) || panel && pad(GamepadButton::South) || self.talk.is_some() && (s.keys.any_just_pressed([KeyCode::Space, KeyCode::Enter]) || s.mouse.just_pressed(MouseButton::Left));
        let away = s.keys.just_pressed(KeyCode::KeyX) || pad(GamepadButton::DPadLeft) || panel && pad(GamepadButton::East);
        self.giving_up(s, save, now, show, away && !panel);
        if itself && self.pressed > 1.6 && (self.talk.is_some() || self.big.is_some() || self.bark) { act = true; }
        if !act && !away { return; }
        self.pressed = 0.0;
        if self.talk.is_some() || self.big.is_some() || self.bark { s.keys.clear_just_pressed(KeyCode::KeyE); }
        if self.talk.is_some() { if away { self.hush(s, now, show, save); } else { self.further(s, now, show, save); } }
        else if self.big.is_some() { self.shut(s, save, now, show, act); }
        else if act && self.bark { self.bark = false; show.act.clear(); self.take(s, now, show); }
    }
    /// A mission is given up only by holding the key for a second
    fn giving_up(&mut self, s: &mut Stage, save: &mut Save, now: Now, show: &mut Show, begins: bool) {
        if begins { self.quit = Some(0.0); }
        let held = s.keys.pressed(KeyCode::KeyX) || s.pads.iter().any(|g| g.pressed(GamepadButton::DPadLeft));
        if !held || !self.run.as_ref().is_some_and(|r| !r.busy) { self.quit = None; }
        let Some(t) = &mut self.quit else { return };
        *t += now.dt;
        s.holding.show("X ni bosib turing: missiyani to‘xtatish", *t);
        if *t >= 1.0 { self.quit = None; self.lose(s, save, now, show, "Missiyani to‘xtatdingiz."); }
    }

    /// What the offered key does: talk to a giver, or the act of the present step
    fn take(&mut self, s: &mut Stage, now: Now, show: &mut Show) {
        if let Some(r) = &mut self.run { r.st.got = 9; return; }
        let Some(p) = self.posts.iter_mut().find(|p| p.actor.as_ref().is_some_and(|a| flat(a.at, now.at) < 3.2)) else { return };
        let a = p.actor.as_mut().unwrap();
        a.facing = Some(now.at);
        self.talk = Some(Talk { lines: p.mission.talk.clone(), i: 0, t: 0.0, post: p.mission.id.clone() });
        s.tune(Tune::Line);
        show.sub = None;
    }
    fn further(&mut self, s: &mut Stage, now: Now, show: &mut Show, save: &mut Save) {
        let Some(t) = &mut self.talk else { return };
        if t.t < 0.25 { return; }
        t.i += 1;
        t.t = 0.0;
        if t.i < t.lines.len() { s.tune(Tune::Line); } else { self.hush(s, now, show, save); }
    }
    fn hush(&mut self, s: &mut Stage, now: Now, show: &mut Show, save: &Save) {
        let Some(t) = self.talk.take() else { return };
        s.chase.scene = None;
        for p in &mut self.posts { if let Some(a) = &mut p.actor { a.speech = Speech::None; } }
        self.start(s, save, now, show, &t.post);
    }

    /// The talk goes on by itself; both look at each other, and the camera looks over the shoulder of whoever listens
    fn speak(&mut self, s: &mut Stage, save: &Save, now: Now, show: &mut Show) {
        if self.sub > 0.0 { self.sub -= now.dt; if self.sub <= 0.0 { show.sub = None; } }
        if self.hint > 0.0 { self.hint -= now.dt; if self.hint <= 0.0 { show.tip.clear(); } }
        if self.phone > 0.0 { self.phone -= now.dt; if self.phone <= 0.0 { s.tune(Tune::Phone); } }
        if let Some(t) = &mut self.talk {
            t.t += now.dt;
            if t.t > 2.2 + t.lines[t.i].1.chars().count() as f32 * 0.075 { t.t = 0.3; if t.i + 1 < t.lines.len() { t.i += 1; t.t = 0.0; s.tune(Tune::Line); } else { t.t = 1e3; } }
        }
        let done = self.talk.as_ref().is_some_and(|t| t.t >= 1e3);
        show.talk = self.talk.as_ref().map(|t| t.lines[t.i].clone());
        let mut middle = None;
        if let Some(t) = &self.talk && let Some(a) = self.posts.iter_mut().find(|p| p.mission.id == t.post).and_then(|p| p.actor.as_mut()) {
            let mine = t.lines[t.i].0 == "Siz";
            a.speech = if mine { Speech::Listen } else { Speech::Talk };
            a.facing = Some(now.at);
            if let Ok(mut h) = s.people.get_mut(now.hero) { h.want.go = Vec2::ZERO; h.want.face = Some(toward(now.at, a.at)); h.want.look_at = Some(a.at + DVec3::Y * 1.6); }
            let (f, o) = if mine { (now.at, a.at) } else { (a.at, now.at) };
            let d = (f - o).with_y(0.0);
            let u = d / d.length().max(0.3);
            let wide = t.i == 0 && t.t < 2.4;
            let spot = if wide { (f + o) * 0.5 + DVec3::new(-u.z, 0.0, u.x) * 3.6 } else { o - u * 0.85 + DVec3::new(-u.z, 0.0, u.x) * 0.62 };
            let (x, z) = s.town.city.collide(spot.x, spot.z, 0.3, f.y + 0.9).map_or((spot.x, spot.z), |w| (w.x, w.z));
            let y = (f.y + if wide { 1.5 } else { 1.66 }).max(s.town.city.height_at(x, z, f.y + 1.0) + 0.4);
            let to = if wide { ((f + o) * 0.5).with_y(f.y + 1.2) } else { f.with_y(f.y + 1.5) };
            s.chase.scene = Some(Transform::from_xyz(x as f32, y as f32, z as f32).looking_at(to.as_vec3(), Vec3::Y));
            middle = Some((f + o) * 0.5);
        }
        // nobody walks through the picture
        if middle.is_some() || self.hidden {
            for (p, mut v) in &mut s.crowd { let to = if middle.is_some_and(|c| flat(p.body.place, c) < 4.0) { Visibility::Hidden } else { Visibility::Inherited }; if *v != to { *v = to; } }
            self.hidden = middle.is_some();
        }
        if done { self.hush(s, now, show, save); }
    }

    // ---------- people who give missions

    fn offered(&self, save: &Save) -> Vec<Arc<Mission>> {
        let open: Vec<_> = self.story.missions.iter().filter(|m| !save.done.contains_key(&m.id) && m.needs.iter().all(|n| save.done.contains_key(n))).cloned().collect();
        if open.is_empty() { self.story.missions.clone() } else { open } // once all are done, each can be played again
    }
    fn place(&self, n: &str) -> [f64; 2] { self.story.places.get(n).copied().unwrap_or_default() }

    fn givers(&mut self, s: &mut Stage, save: &Save, now: Now, show: &mut Show) {
        let list = match &self.run { Some(r) => vec![r.m.clone()], None => self.offered(save) };
        let (keep, drop): (Vec<Post>, Vec<Post>) = std::mem::take(&mut self.posts).into_iter().partition(|p| list.iter().any(|m| m.id == p.mission.id));
        self.posts = keep;
        for p in drop { if let Some(a) = p.actor { s.dismiss(a); } if let Some(e) = p.mark { s.commands.entity(e).try_despawn(); } }
        for m in list { if !self.posts.iter().any(|p| p.mission.id == m.id) { let [x, z] = self.place(&m.at); self.posts.push(Post { kerb: s.kerb(&self.nav, x, z), mission: m, spot: None, actor: None, mark: None }); } }
        let busy = self.run.is_some();
        for p in &mut self.posts {
            if busy { if let Some(e) = p.mark.take() { s.commands.entity(e).try_despawn(); } }
            else if p.mark.is_none() { let at = p.at(); p.mark = Some(s.commands.spawn((Mark::sign(Vec2::new(at.x as f32, at.z as f32), 2.35, AMBER), Transform::default(), Visibility::default())).id()); }
        }
        if busy { return; }
        // the closest one is proposed, but not the one that was just played
        let last = self.last.take();
        let Some(p) = self.posts.iter().filter(|p| self.posts.len() == 1 || Some(&p.mission.id) != last.as_ref()).min_by(|a, b| flat(a.at(), now.at).total_cmp(&flat(b.at(), now.at))) else { return };
        self.next = Some(p.mission.id.clone());
        show.goal = Some(("Yangi topshiriq".into(), format!("**{}** sizni kutyapti: {}", p.mission.giver, p.mission.place), false));
        let to = [p.kerb.x, p.kerb.z];
        self.lead(Some(to));
    }

    fn waiting(&mut self, s: &mut Stage, now: Now, show: &mut Show, job: bool) {
        let free = self.run.is_none() && self.big.is_none() && self.woke.is_none() && self.retry.is_none() && self.talk.is_none();
        let (mut to, mut by_car) = (None, false);
        for p in &mut self.posts {
            let d = flat(p.at(), now.at);
            if d < 170.0 && p.actor.is_none() && !self.run.as_ref().is_some_and(|r| r.rider.is_some() || r.st.boarding) {
                let spot = *p.spot.get_or_insert_with(|| s.stand(p.kerb));
                if let Some(e) = p.mark { s.commands.entity(e).try_insert(Mark::sign(Vec2::new(spot.0.x as f32, spot.0.z as f32), 2.35, AMBER)); }
                p.actor = Some(Actor::new(p.mission.look(), spot.0, spot.1));
            } else if d > 260.0 && let Some(a) = p.actor.take() { s.dismiss(a); }
            let Some(a) = &mut p.actor else { continue };
            if self.talk.is_none() { a.facing = (d < 9.0 && now.alive).then_some(now.at); }
            s.act(a, now.dt);
            s.keep_apart(a, now.hero);
            // pushed away by a car: back to the place
            if a.ok && a.mode == Moving::Walk && a.alive && !a.busy() && self.talk.is_none() && let Some((h, _)) = p.spot && flat(a.at, h) > 1.5 { a.go(h.x, h.z, Pace::Walk, 15.0); }
            if !free || !a.ok || !a.alive || a.mode != Moving::Walk { continue; }
            let d = flat(a.at, now.at);
            if now.seated && d < 8.0 && now.car.is_some_and(|c| c.speed.abs() < 2.0) { by_car = true; }
            if now.mode == Moving::Walk && now.alive && d < 2.8 { to = Some(p.mission.giver.clone()); }
        }
        if self.run.is_some() { return; }
        self.bark = to.is_some() && free;
        let text = to.filter(|_| free).map_or(String::new(), |g| format!("{g} bilan gaplashish"));
        if show.act != text { show.act = text; }
        if by_car && !job && self.hint <= 0.0 { self.tip(show, "Gaplashish uchun mashinadan tushing", 6.0); }
        if free && self.goal.is_some() && let Some(p) = self.posts.iter().find(|p| Some(&p.mission.id) == self.next.as_ref()) && flat(p.at(), now.at) < 14.0 { self.lead(None); }
    }

    /// People and cars whose part is over go away once nobody looks
    fn leave(&mut self, s: &mut Stage, now: Now) {
        for mut o in std::mem::take(&mut self.leaving) {
            let (at, t) = match &mut o {
                Off::Person(a, t) => { if !a.busy() && *t > 3.0 { a.facing = None; } s.act(a, now.dt); (a.at, t) }
                Off::Car(d, t) => { d.pilot.limit = 12.0; if d.pilot.done { d.pilot.halt = true; } s.drive(d, now.dt); (d.at, t) }
            };
            *t += now.dt;
            let d = flat(at, now.at);
            if d > 120.0 || *t > 90.0 && d > 45.0 { match o { Off::Person(a, _) => s.dismiss(a), Off::Car(d, _) => s.scrap(d) } } else { self.leaving.push(o); }
        }
    }

    // ---------- the way

    fn lead(&mut self, to: Option<[f64; 2]>) { (self.goal, self.way, self.along, self.wait) = (to, None, None, 0.0); }

    fn guide(&mut self, town: &Town, now: Now, way: &crate::way::Way, show: &mut Show) {
        show.guide = None;
        show.route.clear();
        let wish = way.wish().filter(|_| self.run.is_none());
        if wish != self.wish { (self.wish, self.way, self.along, self.wait) = (wish, None, None, 0.0); }
        let Some(goal) = wish.or(self.goal) else { return };
        self.wait -= now.dt;
        let (at, heading) = match now.car.filter(|_| now.seated) { Some(c) => (c.at, Some(c.heading)), None => (now.at, None) };
        if (self.way.is_none() || self.off > 1.6) && self.wait <= 0.0 { (self.wait, self.off) = (1.5, 0.0); self.way = self.nav.route([at.x, at.z], heading, goal, 2); }
        let Some(w) = &mut self.way else { return };
        let q = w.locate(at.x, at.z);
        self.along = Some(q);
        self.off = if q.off > if now.seated { 24.0 } else { 45.0 } { self.off + now.dt } else { 0.0 };
        let start = w.at(q.s);
        show.route.push(Vec2::new(start.x as f32, start.z as f32));
        show.route.extend(w.points.iter().zip(&w.dist).filter(|(_, s)| **s > q.s && **s < q.s + 700.0).map(|(p, _)| Vec2::new(p[0] as f32, p[1] as f32)));
        if self.talk.is_some() || q.left < 12.0 { return; }
        show.guide = Some(match w.turn(q.s) {
            Some((t, d)) if t.s < w.length() - 3.0 => Guide { arrow: match t.side { Side::Left => 0, Side::Right => 1, Side::Back => 2 }, far: metres(d), text: match t.side { Side::Back => "Qayrilib oling".into(), s => { let o = if s == Side::Left { "Chapga" } else { "O‘ngga" }; street(town, w.at(t.s + 18.0)).map_or(o.into(), |n| format!("{o}, {n}")) } } },
            _ => Guide { arrow: if q.left < 60.0 { 4 } else { 3 }, far: metres(q.left), text: "Manzilgacha to‘g‘riga".into() },
        });
    }

    // ---------- a mission from beginning to end

    fn start(&mut self, s: &mut Stage, save: &Save, now: Now, show: &mut Show, id: &str) {
        let Some(p) = self.posts.iter().find(|p| p.mission.id == id) else { return };
        info!("mission {id} begins");
        self.run = Some(Run { m: p.mission.clone(), kerb: p.kerb, i: 0, fresh: true, t: 0.0, left: None, frozen: false, cargo: 100.0, blow: default(), marks: Vec::new(), people: Vec::new(), drones: Vec::new(), rider: None, said: 0, on: None, busy: false, st: default() });
        self.bark = false;
        show.act.clear();
        self.givers(s, save, now, show);
        self.lead(None);
        s.tune(Tune::Start);
    }

    /// Everybody and everything of the mission is let go
    fn tidy(&mut self, s: &mut Stage, show: &mut Show, mut r: Run) {
        for e in r.marks.drain(..) { s.commands.entity(e).try_despawn(); }
        self.leaving.extend(r.people.drain(..).map(|a| Off::Person(a, 0.0)));
        self.leaving.extend(r.drones.drain(..).map(|d| Off::Car(d, 0.0)));
        if let Some(mut a) = r.rider.take() {
            a.stop();
            if a.mode == Moving::Walk && let Some(p) = self.posts.iter_mut().find(|p| p.mission.id == r.m.id && p.actor.is_none()) { p.actor = Some(a); } else { a.out = true; self.leaving.push(Off::Person(a, 0.0)); }
        }
        self.bark = false;
        self.lead(None);
        (show.goal, show.clock, show.count, show.bar, show.number, show.fade) = (None, None, String::new(), None, String::new(), false);
        show.act.clear();
    }

    fn win(&mut self, s: &mut Stage, save: &mut Save, show: &mut Show) {
        let Some(r) = self.run.take() else { return };
        let (m, t) = (r.m.clone(), r.t);
        self.tidy(s, show, r);
        let first = !save.done.contains_key(&m.id);
        let pay = m.pay[!first as usize];
        save.earn(&m.id, pay, Some((t * 10.0).round() / 10.0));
        save.phone.book(&m.title, pay as i64);
        info!("mission {} done in {t:.1} s, {pay} paid, {} in all", m.id, save.money);
        (show.money, show.plus) = (save.money, Some((pay, 5.0)));
        s.tune(Tune::Win);
        show.big = Some(Big { bad: false, title: "Missiya bajarildi".into(), text: format!("{}. Vaqt: {}", m.title, mmss(t)), pay: format!("+{}", som(pay)), keys: String::new() });
        self.big = Some((Ask::Won(m, first), 5.5));
    }

    fn lose(&mut self, s: &mut Stage, save: &mut Save, now: Now, show: &mut Show, why: &str) {
        let Some(r) = self.run.take() else { return };
        let id = r.m.id.clone();
        info!("mission {id} failed at step {}: {why}", r.i);
        self.tidy(s, show, r);
        *save.failed.entry(id.clone()).or_default() += 1;
        save.write();
        s.tune(Tune::Fail);
        self.woke = Some(Woke { text: why.into(), id, t: 0.0, dead: !now.alive });
    }

    /// The panel after a mission, and going back to try it again
    fn after(&mut self, s: &mut Stage, save: &Save, now: Now, show: &mut Show) {
        if let Some(w) = &mut self.woke {
            w.t += now.dt;
            if !w.dead || now.alive && w.t > 0.5 && matches!(now.mode, Moving::Walk | Moving::Table) || w.t > 60.0 {
                let w = self.woke.take().unwrap();
                show.big = Some(Big { bad: true, title: "Missiya bajarilmadi".into(), text: w.text, pay: String::new(), keys: "E: qayta urinish      X: keyinroq".into() });
                self.big = Some((Ask::Again(w.id), f32::MAX));
            }
        }
        if let Some((_, t)) = &mut self.big { *t -= now.dt; if *t <= 0.0 { self.shut(s, save, now, show, false); } }
        let Some(r) = &mut self.retry else { return };
        r.t += now.dt;
        show.fade = true;
        if r.t < 0.4 { return; }
        let id = r.id.clone();
        if !r.moved { r.moved = true; r.t = 0.4; self.back(s, save, now, show, &id); return; }
        let ready = self.posts.iter().any(|p| p.mission.id == id && p.actor.as_ref().is_some_and(|a| a.ok));
        if !ready && r.t < 12.0 || r.t < 0.9 { return; }
        self.retry = None;
        show.fade = false;
        self.start(s, save, now, show, &id);
    }
    fn shut(&mut self, s: &mut Stage, save: &Save, now: Now, show: &mut Show, yes: bool) {
        let Some((ask, _)) = self.big.take() else { return };
        show.big = None;
        match ask {
            Ask::Won(m, first) => {
                if let Some(d) = &m.done { self.say(s, show, d, 6.0); }
                self.phone = 2.5;
                self.last = Some(m.id.clone());
                self.givers(s, save, now, show);
                if first && self.story.missions.iter().all(|m| save.done.contains_key(&m.id)) { self.say(s, show, &("Siz".into(), "Hamma ish bitdi. Istagan missiyani yana o‘ynasa bo‘ladi, haqi yarmi.".into()), 8.0); }
            }
            Ask::Again(id) if yes => self.retry = Some(Retry { id, t: 0.0, moved: false }),
            Ask::Again(_) => self.givers(s, save, now, show),
        }
    }
    /// The player and their car stand before the giver
    fn back(&mut self, s: &mut Stage, save: &Save, now: Now, show: &mut Show, id: &str) {
        for o in std::mem::take(&mut self.leaving) { match o { Off::Person(a, _) => s.dismiss(a), Off::Car(d, _) => s.scrap(d) } }
        let Some(m) = self.story.missions.iter().find(|m| m.id == id).cloned() else { self.retry = None; show.fade = false; return };
        let [x, z] = self.place(&m.at);
        s.town.need(x, z);
        self.givers(s, save, now, show);
        if !self.posts.iter().any(|p| p.mission.id == id) { self.posts.push(Post { kerb: s.kerb(&self.nav, x, z), mission: m, spot: None, actor: None, mark: None }); }
        let k = self.posts.iter().find(|p| p.mission.id == id).unwrap().kerb;
        let own = s.me.as_ref().map(|me| me.own);
        let Stage { rides, people, town, .. } = s;
        let mut beside = Vec3::new(1.4, 0.0, -1.6);
        // everybody else in it stays where they are, so it only comes when it is empty or the player's alone
        if let Some(Ok((_, r, Some(mut mine)))) = own.map(|e| rides.get_mut(e)) && r.people.iter().flatten().all(|e| *e == now.hero) { mine.car.reset(&town.city, k.x, k.z, k.heading, 0.5); let d = r.cabin.door(0); beside = Vec3::new(d.x + 0.4, 0.0, d.z); }
        let at = k.at() + (Quat::from_rotation_y(k.heading as f32) * beside).as_dvec3();
        if let Ok(mut h) = people.get_mut(now.hero) { h.body.stand(DVec3::new(at.x, town.city.height_at(at.x, at.z, 0.5), at.z), k.heading as f32); }
        s.chase.behind(k.heading as f32);
    }

    /// Everything goes when the player leaves the city
    fn close(&mut self, s: &mut Stage, show: &mut Show) {
        if let Some(r) = self.run.take() { self.tidy(s, show, r); }
        for o in std::mem::take(&mut self.leaving) { match o { Off::Person(a, _) => s.dismiss(a), Off::Car(d, _) => s.scrap(d) } }
        for p in std::mem::take(&mut self.posts) { if let Some(a) = p.actor { s.dismiss(a); } if let Some(e) = p.mark { s.commands.entity(e).try_despawn(); } }
        s.chase.scene = None;
        *self = Missions { story: self.story.clone(), nav: self.nav.clone(), ..default() };
        *show = Show::default();
    }

    fn step(&mut self, s: &mut Stage, save: &mut Save, now: Now, show: &mut Show) {
        let Some(mut r) = self.run.take() else { return };
        for d in &mut r.drones { s.drive(d, now.dt); }
        for a in &mut r.people { s.act(a, now.dt); s.keep_apart(a, now.hero); }
        if let Some(a) = &mut r.rider { s.act(a, now.dt); }
        let mut lost = (!now.alive).then_some("Halok bo‘ldingiz.");
        let m = r.m.clone();
        let step = &m.steps[r.i];
        if r.fresh {
            r.fresh = false;
            for e in r.marks.drain(..) { s.commands.entity(e).try_despawn(); }
            (r.st, r.said, r.on) = (default(), 0, None);
            (show.clock, show.count, show.bar) = (None, String::new(), None);
            show.goal = Some((m.title.clone(), step.text.clone(), true));
            info!("mission {} step {}: {}", m.id, r.i, step.text);
            self.open_step(s, now, show, &mut r, &step.what);
        }
        if !r.busy && lost.is_none() {
            r.t += now.dt;
            if let Some(left) = r.left.as_mut().filter(|_| !r.frozen) {
                let was = left.ceil();
                *left -= now.dt;
                if *left < 10.0 && was != left.ceil() { s.tune(Tune::Tick); }
                show.clock = Some((mmss(*left + 0.99), *left < 15.0));
                if *left <= 0.0 { lost = Some("Vaqt tugadi."); }
            }
        }
        let out = if let Some(why) = lost { Out::Lose(why) } else { self.do_step(s, now, show, &mut r, step) };
        match out {
            Out::Stay => { self.run = Some(r); }
            Out::Lose(why) => { self.run = Some(r); self.lose(s, save, now, show, why); }
            Out::Next => {
                self.bark = false;
                show.act.clear();
                (r.i, r.fresh, r.frozen, r.busy) = (r.i + 1, true, false, false);
                let over = r.i == m.steps.len();
                self.run = Some(r);
                if over { self.win(s, save, show); }
            }
        }
    }

    fn mark(s: &mut Stage, r: &mut Run, m: Mark) -> Entity { let e = s.commands.spawn((m, Transform::from_xyz(m.at.x, 0.0, m.at.y), Visibility::default())).id(); r.marks.push(e); e }

    fn open_step(&mut self, s: &mut Stage, now: Now, show: &mut Show, r: &mut Run, what: &What) {
        let nav = self.nav.clone();
        let from = now.car.map_or([now.at.x, now.at.z], |c| [c.at.x, c.at.z]);
        let heading = now.car.map(|c| c.heading);
        let v2 = |p: [f64; 2]| Vec2::new(p[0] as f32, p[1] as f32);
        match what {
            What::Seat { rider, time } => {
                r.left = time.or(r.left);
                if *rider { r.rider = self.posts.iter_mut().find(|p| p.mission.id == r.m.id).and_then(|p| p.actor.take()); r.st.boarding = true; }
            }
            What::Go { to, time, giver, cargo, .. } => {
                let [x, z] = self.place(to);
                let k = if *giver { r.kerb } else { s.kerb(&nav, x, z) };
                r.st.kerb = k;
                Self::mark(s, r, Mark::ring(v2([k.x, k.z]), 4.2, 2.4, AMBER));
                self.lead(Some([k.x, k.z]));
                let way = nav.route(from, heading, [k.x, k.z], 2);
                r.st.length = way.as_ref().map_or(1.0, |w| w.length());
                r.left = time.map(|t| (way.map_or(200.0, |w| w.seconds) * t + 12.0).round() as f32);
                if cargo.is_some() { r.st.speed = now.car.map_or(Vec3::ZERO, |c| c.v); }
            }
            What::Race { via, to, rival } => {
                (r.busy, r.left) = (true, None);
                let k = r.kerb;
                let places: Vec<_> = via.iter().chain([to]).map(|n| self.place(n)).collect();
                let routes = chain(&nav, [k.x, k.z], Some(k.heading), &places);
                let (n, mut start) = (routes.len(), 0.0);
                r.st.gone.push(0.0);
                for (i, w) in routes.iter().enumerate() {
                    let count = (w.length() / 650.0).round().max(1.0) as usize;
                    for j in 1..=count { let p = w.at(w.length() * j as f64 / count as f64 - if i + 1 == n && j == count { 0.0 } else { 0.5 }); r.st.gates.push([p.x, p.z]); r.st.gone.push(start + w.length() * j as f64 / count as f64); }
                    start += w.length();
                }
                r.st.total = routes.iter().map(Route::length).sum();
                // both cars side by side at the line
                let line = routes[0].at(7.0);
                let w = line.road.width;
                let wide = w > 10.0;
                let own = routes[0].at(if wide { 7.0 } else { 0.0 });
                let side = if wide { w / 4.0 + 1.9 } else { w / 4.0 };
                r.st.start = [own.x - own.heading.cos() * side, own.z + own.heading.sin() * side, own.heading];
                let mut pilot = Pilot::new(routes, 31.0, 6.2, 1.05);
                pilot.side = Some(w / 4.0 - if wide { 1.5 } else { 0.0 });
                let mut d = s.drone(&rival.car, rival.colour(), rival.look(), pilot, 7.0);
                d.wait = true;
                r.drones.push(d);
                show.fade = true;
            }
            What::Chase { who, flee, .. } => {
                let Some(way) = nav.route(from, heading, self.place(flee), 3) else { return };
                let s0 = (way.length() / 2.0).min(55.0);
                let mut pilot = Pilot::new(vec![way], 17.0, 4.6, 1.0);
                pilot.endless = true;
                let d = s.drone(&who.car, who.colour(), who.look(), pilot, s0);
                Self::mark(s, r, Mark::sign(Vec2::ZERO, 2.6, RED).on(Some(d.car)));
                r.drones.push(d);
                r.left = None;
                self.lead(None);
            }
            What::Search { .. } => if let Some(d) = r.drones.last() { let (at, car) = (d.at, d.car); Self::mark(s, r, Mark { sign: 2.6, follow: Some(car), ..Mark::ring(v2([at.x, at.z]), 3.4, 1.2, AMBER) }); },
            What::Tail { who, via, to } => {
                let places: Vec<_> = via.iter().chain([to]).map(|n| self.place(n)).collect();
                let routes = chain(&nav, from, heading, &places);
                if routes.is_empty() { return; }
                r.st.total = routes.iter().map(Route::length).sum();
                let s0 = (routes[0].length() / 2.0).min(75.0);
                let d = s.drone(&who.car, who.colour(), who.look(), Pilot::new(routes, 14.5, 3.4, 1.0), s0);
                Self::mark(s, r, Mark::sign(Vec2::ZERO, 2.8, BLUE).on(Some(d.car)));
                r.drones.push(d);
                r.left = None;
            }
            What::Photo { look, .. } => {
                let Some(d) = r.drones.last_mut() else { return };
                let k = Kerb { x: d.at.x, z: d.at.z, heading: d.heading, width: 7.0 };
                let (q, h) = s.stand(k);
                d.man.out = true;
                r.people.push(Actor::new(story::look(look), q, h));
                r.st.actor = Some(r.people.len() - 1);
                r.left = Some(75.0);
                Self::mark(s, r, Mark::sign(v2([q.x, q.z]), 2.5, BLUE));
            }
        }
    }

    /// What is said on the way
    fn chatter(&mut self, s: &mut Stage, show: &mut Show, r: &mut Run, lines: &[(f64, String, String)], part: f64) {
        while let Some(l) = lines.get(r.said).filter(|l| part >= l.0) { r.said += 1; self.say(s, show, &(l.1.clone(), l.2.clone()), 6.0); }
    }
    /// Outside the car the goal says to get in again
    fn need_car(now: Now, show: &mut Show, r: &mut Run, text: &str) -> bool {
        if r.on != Some(now.seated) { r.on = Some(now.seated); if let Some(g) = &mut show.goal { g.1 = if now.seated { text.into() } else { "Mashinaga qayting".into() }; } }
        now.seated
    }
    fn offer(&mut self, show: &mut Show, r: &mut Run, label: Option<&str>) -> bool {
        self.bark = label.is_some();
        let l = label.unwrap_or("");
        if show.act != l { show.act = l.into(); }
        let done = r.st.got == 9 && label.is_some();
        if r.st.got == 9 { r.st.got = 0; }
        done
    }
    fn gate(&mut self, s: &mut Stage, r: &mut Run) {
        for e in r.marks.drain(..) { s.commands.entity(e).try_despawn(); }
        let (g, next) = (r.st.gates[r.st.gate], r.st.gates.get(r.st.gate + 1).copied());
        let v = |p: [f64; 2]| Vec2::new(p[0] as f32, p[1] as f32);
        Self::mark(s, r, Mark::ring(v(g), 8.0, 5.0, if next.is_some() { AMBER } else { BLUE }));
        if let Some(n) = next { Self::mark(s, r, Mark::ring(v(n), 4.0, 2.5, WHITE)); }
        self.lead(Some(g));
    }

    fn do_step(&mut self, s: &mut Stage, now: Now, show: &mut Show, r: &mut Run, step: &story::Step) -> Out {
        let dt = now.dt;
        match &step.what {
            What::Seat { rider: false, .. } => if now.seated { return Out::Next; },
            What::Seat { .. } => {
                let Some(c) = now.car else { return Out::Stay };
                let Some(a) = &mut r.rider else { return Out::Lose("Yo‘lovchi yo‘qolib qoldi.") };
                if a.riding() { return if now.seated { Out::Next } else { Out::Stay }; }
                let d = flat(a.at, c.at);
                if s.rides.get(c.e).is_ok_and(|(_, ride, _)| ride.cabin.seats.len() < 2) { // a bus of the game has only the driver's seat
                    if let Some(g) = &mut show.goal { g.1 = "Bu mashinada yo‘lovchi joyi yo‘q, **boshqa mashina** toping".into(); }
                    a.stop();
                    r.st.told = false;
                    r.st.small = true;
                    return Out::Stay;
                }
                if r.st.small { r.st.small = false; if let Some(g) = &mut show.goal { g.1 = step.text.clone(); } }
                if now.seated && c.speed.abs() < 1.5 && d < 14.0 {
                    if !a.busy() && let Ok((_, ride, _)) = s.rides.get(c.e) && let Some(n) = (1..ride.cabin.seats.len().min(4)).find(|n| ride.people[*n].is_none()) { a.board(Seat { car: c.e, n: n as u8 }); }
                } else {
                    if d >= 14.0 || c.speed.abs() > 3.0 { a.stop(); }
                    a.facing = Some(now.at);
                    if now.seated && d >= 14.0 && !r.st.told { r.st.told = true; if let Some(g) = &mut show.goal { g.1 = format!("**{}** yoniga borib to‘xtang", r.m.giver); } }
                }
            }
            What::Go { meet, thanks, drop, cargo, giver, .. } => return self.go(s, now, show, r, step, (meet, thanks, *drop, cargo, *giver)),
            What::Race { .. } => return self.race(s, now, show, r, step),
            What::Chase { who, places, .. } => {
                Self::need_car(now, show, r, &step.text);
                let Some(c) = now.car else { return Out::Stay };
                let Some(d) = r.drones.last_mut() else { return Out::Lose(LOST) };
                if !d.ok { return Out::Stay; }
                if d.pilot.wants_more() {
                    let e = d.pilot.end();
                    let far: Vec<_> = places.iter().map(|n| self.story.places[n]).filter(|p| (1200.0..7500.0).contains(&(p[0] - e.x).hypot(p[1] - e.z))).collect();
                    self.dice = self.dice.wrapping_mul(1_103_515_245).wrapping_add(12345 + (self.clock * 1000.0) as u32);
                    let to = far.get((self.dice >> 16) as usize % far.len().max(1)).copied().unwrap_or_else(|| self.story.places["amir"]);
                    if let Some(w) = self.nav.route([e.x, e.z], Some(e.heading), to, 3) { d.pilot.add(w); }
                }
                let far = flat(d.at, c.at);
                // blows wear the thief down, and so does a car that stays right behind
                if far < 15.0 && now.seated { r.st.press += dt as f64 / 32.0; }
                let p = ((d.health - 45.0) / 55.0 - r.st.press).clamp(0.0, 1.0);
                d.pilot.limit = (20.5 - (far - 40.0).max(0.0) * 0.08).clamp(11.0, 20.5) * (0.7 + 0.3 * p);
                show.bar = Some(Bar { label: who.name.clone(), value: p as f32, colour: BLUE });
                r.st.away = if far > 330.0 { r.st.away + dt } else { 0.0 };
                show.count = if far > 220.0 { "Uzoqlashyapti!".into() } else { String::new() };
                if r.st.away > 7.0 { return Out::Lose("O‘g‘ri qochib ketdi."); }
                r.st.held = if d.speed.abs() < 1.6 && far < 11.0 { r.st.held + dt } else { 0.0 };
                if d.flipped || p <= 0.0 || r.st.held > 3.5 || d.pilot.halt {
                    d.pilot.halt = true;
                    if d.speed.abs() < 1.2 {
                        d.man.out = true;
                        s.tune(Tune::Point);
                        self.say(s, show, &("O‘g‘ri".into(), "Bo‘ldi, bo‘ldi! Olaver, faqat urma!".into()), 4.0);
                        return Out::Next;
                    }
                }
            }
            What::Search { button } => {
                let Some(d) = r.drones.last_mut() else { return Out::Lose(LOST) };
                if !d.man.busy() && d.man.mode == Moving::Walk && r.st.phase == 0 { r.st.phase = 1; let a = d.heading + 2.4; d.man.go(d.at.x + a.sin() * 160.0, d.at.z + a.cos() * 160.0, Pace::Sprint, 40.0); }
                let far = flat(d.at, now.at);
                if far > 400.0 { return Out::Lose("Telefonlar joyida qolib ketdi."); }
                let near = far < 3.8 && now.mode == Moving::Walk;
                if self.offer(show, r, near.then_some(button)) { s.tune(Tune::Point); return Out::Next; }
            }
            What::Tail { .. } => {
                Self::need_car(now, show, r, &step.text);
                let Some(c) = now.car else { return Out::Stay };
                let total = r.st.total;
                let Some(d) = r.drones.last_mut() else { return Out::Lose(LOST) };
                if !d.ok { return Out::Stay; }
                let far = flat(d.at, c.at) as f32;
                let part = 1.0 - d.pilot.left() / total;
                if d.pilot.done || d.pilot.left() < 8.0 { d.pilot.halt = true; if d.speed.abs() < 0.5 { s.tune(Tune::Point); return Out::Next; } return Out::Stay; }
                if d.health < 99.5 && far < 8.0 { r.st.hit = true; } // bumps from others are not the player's fault
                d.health = 100.0;
                let horn = now.seated && s.keys.pressed(KeyCode::KeyH) && far < 60.0;
                let v = if r.st.hit { 9.0 } else if far < 20.0 { (20.0 - far) * 0.022 + if horn { 0.3 } else { 0.0 } } else if horn { 0.3 } else { -0.07 };
                r.st.see = (r.st.see + v * dt).clamp(0.0, 1.0);
                r.st.away = if far > 190.0 { r.st.away + dt } else { (r.st.away - dt * 2.0).max(0.0) };
                show.bar = Some(Bar { label: "Shubha".into(), value: r.st.see, colour: if r.st.see > 0.6 { RED } else { BLUE } });
                show.count = if far > 150.0 { "Yo‘qotyapsiz, tezlashing!".into() } else { format!("Masofa {:.0} m", far) };
                self.chatter(s, show, r, &step.lines, part);
                if r.st.see >= 1.0 { return Out::Lose("Nexia haydovchisi sizni sezib qoldi."); }
                if r.st.away > 7.0 { return Out::Lose("Nexiani yo‘qotib qo‘ydingiz."); }
            }
            What::Photo { button, .. } => {
                r.st.t += dt;
                let b = r.st.actor.unwrap();
                let at = r.people[b].at;
                let Some(Drone { man, .. }) = r.drones.last_mut() else { return Out::Lose(LOST) };
                if r.st.phase == 0 && !man.busy() && man.mode == Moving::Walk { r.st.phase = 1; let to = at + (man.at - at).normalize_or_zero() * 1.3; man.go(to.x, to.z, Pace::Walk, 20.0); }
                if man.arrived.is_some() { man.facing = Some(at); man.speech = Speech::Talk; r.people[b].speech = Speech::Listen; }
                r.people[b].facing = Some(man.at);
                let whole = man.alive && r.people[b].alive;
                let far = flat(at, now.at);
                if (far < 7.0 || !whole) && r.st.t > 3.0 { return Out::Lose("Ular sizni ko‘rib qochib ketishdi."); }
                let seen = s.camera.single().is_ok_and(|t| (at.as_vec3() + Vec3::Y - t.translation).normalize_or_zero().dot(*t.forward()) > 0.72);
                show.count = if far > 38.0 { format!("{far:.0} m, yaqinroq boring") } else if seen { "Endi suratga oling".into() } else { "Kamerani ularga burang".into() };
                if self.offer(show, r, (far < 38.0 && seen && r.st.t > 2.0).then_some(button)) { show.flash = 1.0; s.tune(Tune::Shutter); return Out::Next; }
            }
        }
        Out::Stay
    }

    fn go(&mut self, s: &mut Stage, now: Now, show: &mut Show, r: &mut Run, step: &story::Step, (meet, thanks, drop, cargo, giver): (&Option<String>, &Option<Said>, bool, &Option<String>, bool)) -> Out {
        // the passenger waits in the car they got into, whatever the player drives now
        let away = r.rider.as_ref().and_then(|a| a.ride).is_some_and(|e| now.car.is_none_or(|c| c.e != e));
        let now = Now { seated: now.seated && !away, ..now };
        let on = Self::need_car(now, show, r, &step.text);
        let Some(c) = now.car.filter(|_| !away) else { return Out::Stay };
        let (k, dt) = (r.st.kerb, now.dt);
        let d = flat(c.at, k.at());
        if let Some(a) = self.along { let part = 1.0 - a.left / r.st.length; self.chatter(s, show, r, &step.lines, part); }
        if let Some(what) = cargo { // a tall cake: every hard push counts, a crash far more
            let a = ((c.v - r.st.speed) / dt.max(1e-3)).with_y(0.0).length();
            r.st.speed = c.v;
            if a < 60.0 { r.st.push += (a - r.st.push) * (dt * 7.0).min(1.0); }
            let over = r.st.push - 5.0;
            if over > 0.0 { r.cargo -= over * dt * 3.0; }
            let time = s.time.elapsed_secs_f64();
            if let Ok((_, _, Some(m))) = s.rides.get(c.e) { for dv in &m.crash { r.cargo -= r.blow.hit(*dv as f64, time) as f32 * 1.8; } }
            show.bar = Some(Bar { label: what.clone(), value: r.cargo / 100.0, colour: if r.cargo < 35.0 { RED } else { AMBER } });
            if over > 1.2 && r.st.warned < now.clock { r.st.warned = now.clock + 4.0; s.tune(Tune::Warn); self.tip(show, "Sekinroq, tort qiyshayyapti", 2.0); }
            if r.cargo <= 0.0 { return Out::Lose("Tort qulab tushdi. Burilish va tormozni yumshoqroq qiling."); }
        }
        if r.st.got == 1 || r.st.got == 2 {
            r.st.t += dt;
            if r.st.t > 12.0 || r.st.actor.is_some_and(|a| r.people[a].arrived.is_some()) { r.st.got = 2; }
            if r.st.got == 1 { return Out::Stay; }
            s.tune(Tune::Point);
            if let Some(t) = thanks { self.say(s, show, t, 5.0); }
            if drop && let Some(mut a) = r.rider.take() { let (q, _) = s.stand(k); a.out = true; a.go(q.x, q.z, Pace::Run, 20.0); r.people.push(a); }
            return Out::Next;
        }
        if let Some(look) = meet && r.st.actor.is_none() && d < 130.0 { let (q, h) = s.stand(k); r.people.push(Actor::new(story::look(look), q, h)); r.st.actor = Some(r.people.len() - 1); }
        if giver {
            let near = now.mode == Moving::Walk && self.posts.iter().any(|p| p.mission.id == r.m.id && p.actor.as_ref().is_some_and(|a| a.ok && flat(a.at, now.at) < 2.8));
            if self.offer(show, r, near.then_some("Telefonlarni berish")) { s.tune(Tune::Point); return Out::Next; }
            if d < 14.0 && now.seated && !r.st.tip { r.st.tip = true; let t = format!("Mashinadan tushib, {}ga bering", r.m.giver); self.tip(show, &t, 4.0); }
            if !on && let Some(g) = &mut show.goal { g.1 = step.text.clone(); r.on = None; }
            return Out::Stay;
        }
        if on && d < 6.0 {
            if c.speed.abs() >= 1.0 { if !r.st.told { r.st.told = true; self.tip(show, "Doira ichida to‘xtang", 3.0); } return Out::Stay; }
            (r.st.got, r.st.t, r.frozen) = (1, 0.0, true);
            // whoever waits comes up to the nearest side of the car
            let to = r.st.actor.filter(|a| r.people[*a].ok && r.people[*a].alive).and_then(|a| s.rides.get(c.e).ok().map(|(_, ride, _)| {
                let q = ride.vehicle.inside(r.people[a].at);
                let half = Vec2::new(ride.cabin.size.x, ride.cabin.size.y) / 2.0;
                let p = if q.x.abs() - half.x > q.z.abs() - half.y { Vec3::new((half.x + 0.6) * q.x.signum(), 0.0, q.z.clamp(-half.y * 0.6, half.y * 0.6)) } else { Vec3::new(q.x.clamp(-half.x, half.x), 0.0, (half.y + 0.6) * q.z.signum()) };
                (a, ride.vehicle.outside(p))
            }));
            match to { Some((a, p)) => { r.people[a].go(p.x, p.z, Pace::Run, 9.0); r.people[a].facing = Some(c.at); } None => r.st.got = 2 }
        }
        Out::Stay
    }

    fn race(&mut self, s: &mut Stage, now: Now, show: &mut Show, r: &mut Run, step: &story::Step) -> Out {
        if r.drones.is_empty() { return Out::Lose(LOST); }
        r.st.t += now.dt;
        if r.st.phase == 0 {
            if !r.drones[0].ok || r.st.t < 0.6 { return if r.st.t > 30.0 { Out::Lose("Raqib kelmadi.") } else { Out::Stay }; }
            let Some(c) = now.car.filter(|_| now.seated) else { return Out::Lose("Poyga mashinada bo‘ladi.") };
            let [x, z, h] = r.st.start;
            let Stage { rides, town, .. } = s;
            if let Ok((_, _, Some(mut m))) = rides.get_mut(c.e) { m.car.reset(&town.city, x, z, h, 0.5); }
            s.chase.behind(h as f32);
            show.fade = false;
            (r.st.phase, r.st.t, r.st.n) = (1, -0.8, 4);
            self.gate(s, r);
            return Out::Stay;
        }
        if r.st.phase == 1 {
            if r.st.t < 0.0 { return Out::Stay; }
            let n = 3 - r.st.t as i32;
            if n == r.st.n { return Out::Stay; }
            r.st.n = n;
            if n > 0 { show.number = n.to_string(); s.tune(Tune::Count); return Out::Stay; }
            show.number = "Ketdik!".into();
            s.tune(Tune::Go);
            (r.st.phase, r.st.t, r.busy, r.drones[0].wait) = (2, 0.0, false, false);
            return Out::Stay;
        }
        if r.st.t > 0.9 && !show.number.is_empty() { show.number.clear(); }
        if r.st.t > 5.0 { r.drones[0].pilot.side = None; }
        Self::need_car(now, show, r, &step.text);
        let Some(c) = now.car else { return Out::Stay };
        let g = r.st.gates[r.st.gate];
        if (c.at.x - g[0]).hypot(c.at.z - g[1]) < 15.0 && now.seated {
            r.st.gate += 1;
            s.tune(Tune::Point);
            if r.st.gate == r.st.gates.len() { return Out::Next; }
            self.gate(s, r);
        }
        let d = &mut r.drones[0];
        let gap = d.pilot.left() - d.pilot.left_from(r.st.gone[r.st.gate], c.at.x, c.at.z);
        d.pilot.limit = (26.0 + gap * 0.028).clamp(18.0, 34.0); // stays within reach: quicker when behind, easier when far ahead
        show.count = format!("{}-o‘rin, nuqta {}/{}", if gap > 0.0 { 1 } else { 2 }, r.st.gate, r.st.gates.len());
        if d.pilot.done || d.pilot.left() < 8.0 { return Out::Lose("Sardor marraga birinchi yetdi."); }
        Out::Stay
    }

    /// The list for the pause menu
    fn board(&self, save: &Save, show: &mut Show) {
        let mut b = Vec::new();
        for m in &self.story.missions {
            let open = m.needs.iter().all(|n| save.done.contains_key(n));
            let done = save.done.get(&m.id);
            b.push(if !open && done.is_none() { ("Hali ochilmagan".into(), "Avvalgi missiyalarni bajaring".into(), String::new(), 0) }
                else { (m.title.clone(), format!("{}, {}", m.giver, m.place), done.map_or_else(|| som(m.pay[0]), |d| format!("bajarilgan, {}", mmss(d.best.unwrap_or(0.0)))), if done.is_some() { 2 } else { 1 }) });
        }
        if show.board != b { show.board = b; }
    }
}

// ---------- playing by itself, for trying the missions out

#[derive(Default)]
struct Tester { pilot: Option<(Pilot, [f64; 2])>, t: f32, told: f32 }

impl Missions {
    fn test(&mut self, s: &mut Stage, now: Now, show: &Show) {
        let mut t = std::mem::take(&mut self.trial);
        t.t += now.dt;
        if now.clock > t.told {
            t.told = now.clock + 10.0;
            info!("{:.0} s: {} at {:.0}, {:.0}, {:.0} km/h, {:.0} m to go, {:?} {:?} {}", now.clock, if now.seated { "drives" } else { "on foot" }, now.at.x, now.at.z, now.car.map_or(0.0, |c| c.speed * 3.6), self.along.map_or(0.0, |a| a.left), show.clock.as_ref().map(|c| &c.0), show.bar.as_ref().map(|b| b.value), show.count);
        }
        self.tester(s, now, &mut t);
        self.trial = t;
    }
    fn tester(&mut self, s: &mut Stage, now: Now, t: &mut Tester) {
        let Some(c) = now.car else { return };
        let Some(r) = &self.run else { s.steer(None); t.pilot = None; if self.talk.is_none() && self.big.is_none() && self.retry.is_none() && self.woke.is_none() && now.seated && t.t > 3.0 { t.t = 0.0; if let Some(me) = &mut s.me { me.leaving = c.speed.abs() < 1.5; } } if !now.seated && t.t > 4.0 && self.big.is_none() && self.talk.is_none() && self.retry.is_none() && self.woke.is_none() && now.mode == Moving::Walk && let Some(n) = self.next.clone() { t.t = 0.0; self.retry = Some(Retry { id: n, t: 0.0, moved: false }); } return };
        let step = &r.m.steps[r.i].what;
        let (at, foot) = (r.drones.last().map(|d| d.at), matches!(step, What::Search { .. } | What::Photo { .. }));
        let giver = matches!(step, What::Go { giver: true, .. }) && flat(c.at, r.st.kerb.at()) < 8.0;
        if foot || giver {
            if now.seated { s.steer(None); if t.t > 1.0 && let Some(me) = &mut s.me && !me.leaving { t.t = 0.0; me.leaving = true; } return; }
            if now.mode != Moving::Walk || t.t < 1.0 { return; }
            // walks a little way off, or stands right beside whom it needs
            let to = match step { What::Photo { .. } => r.st.actor.map(|a| r.people[a].at + DVec3::new(9.0, 0.0, 9.0)), What::Search { .. } => at.map(|a| a + DVec3::new(2.0, 0.0, 2.0)), _ => self.posts.iter().find(|p| p.mission.id == r.m.id).and_then(|p| p.actor.as_ref()).map(|a| a.at + DVec3::new(1.2, 0.0, 0.6)) };
            if let Some(to) = to && flat(to, now.at) > 1.6 { t.t = 0.0; let to = s.ground(to.x, to.z); if let Ok(mut h) = s.people.get_mut(now.hero) { h.body.stand(to, 0.0); } if let What::Photo { .. } = step { s.chase.behind(3.9); } }
            return;
        }
        if !now.seated {
            if now.mode == Moving::Walk && t.t > 0.7 { t.t = 0.0; let Stage { rides, people, .. } = s; if let (Ok((_, ride, _)), Ok(mut h)) = (rides.get(c.e), people.get_mut(now.hero)) { let d = ride.cabin.door(0); if h.body.place.distance(ride.vehicle.outside(d)) > 2.0 { let at = ride.vehicle.outside(d * Vec3::new(1.3, 0.0, 1.0)); h.body.stand(at, 0.0); } else { h.body.enter(Seat { car: c.e, n: 0 }, ride); } } }
            return;
        }
        if r.busy || r.st.got == 1 || matches!(step, What::Seat { .. }) { s.steer(None); return; }
        // drives along the way that the player is shown, or after the car it follows
        let follow = matches!(step, What::Chase { .. } | What::Tail { .. });
        let to = if follow { let Some(a) = at else { return }; [a.x, a.z] } else if let Some(g) = self.goal { g } else { return };
        let (far, race) = ((to[0] - c.at.x).hypot(to[1] - c.at.z), matches!(step, What::Race { .. }));
        // the same streets as the car it follows
        if follow { if t.pilot.as_ref().is_none_or(|(p, _)| p.left() < 60.0) && let Some(d) = r.drones.last() { t.pilot = Some((d.pilot.trail(c.at.x, c.at.z), to)); } }
        else if t.pilot.as_ref().is_none_or(|(_, g)| (g[0] - to[0]).hypot(g[1] - to[1]) > 0.5) && let Some(w) = self.nav.route([c.at.x, c.at.z], Some(c.heading), to, 2) { t.pilot = Some((Pilot::new(vec![w], 20.0, 5.2, 1.0), to)); }
        let Some((p, _)) = &mut t.pilot else { return };
        p.limit = match step { What::Chase { .. } => (r.drones.last().map_or(0.0, |d| d.speed as f64) + (far - 9.0) * 0.3).clamp(3.0, 32.0), What::Tail { .. } => ((far - 32.0) * 0.5).clamp(0.0, 27.0), What::Race { .. } => 32.0, What::Go { cargo: Some(_), .. } => 11.0, _ => 20.0 };
        if race { p.endless = true; }
        let Ok((_, _, Some(m))) = s.rides.get(c.e) else { return };
        let own = Own { at: [c.at.x, c.at.z], heading: c.heading, speed: c.speed, lock: m.car.spec.steer_lock, flipped: m.car.upside_down() };
        // the ring is in the lane at the kerb
        if !race && !follow && p.left() < 90.0 { p.side = Some((r.st.kerb.width / 2.0 - 1.9).max(0.0)); }
        let shadow = r.drones.last().filter(|_| follow).map(|d| d.car);
        let others: Vec<Other> = s.rides.iter().filter(|o| o.0 != c.e && Some(o.0) != shadow && flat(o.1.vehicle.place, c.at) < 90.0).map(|(_, o, _)| Other { at: [o.vehicle.place.x, o.vehicle.place.z], speed: [o.vehicle.speed.x as f64, o.vehicle.speed.z as f64] }).collect();
        match p.step(now.dt as f64, own, &others, false) {
            Do::Drive(k) => s.steer(Some(k)),
            Do::Put([x, z, h]) => { warn!("the tester is stuck at {:.0}, {:.0}", c.at.x, c.at.z); let Stage { rides, town, .. } = s; if let Ok((_, _, Some(mut m))) = rides.get_mut(c.e) { m.car.reset(&town.city, x, z, h, 0.5); } }
        }
    }
}
