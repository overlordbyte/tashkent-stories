//! Everybody in the street is somebody: a resident with a character, moods and a memory of the player (`shared::minds`). They walk, drive and fight with
//! small trained networks, and what goes wrong while the game is played is practised in the background, so that they get better at it. What they have learnt
//! and what they remember is kept in minds.json in the player's folder.
//!
//! `walk.rs`: on foot. `drive.rs`: at the wheel, and out of the car after a blow. `fight.rs`: with the fists. `bubbles.rs`: what they say.
//! Only people whom this game moves have a `Mind`; those of other players' games are led there.

mod bubbles;
mod drive;
mod fight;
pub mod trial;
mod walk;

use crate::people::{Person, crowd::{self, Passer}, hero::Me, looks::WHO, theft::{Chauffeur, Mood}};
use crate::traffic::{Passing, Streets};
use crate::ui::{Settings, folder};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use shared::minds::folk::{Chooser, Decision, Folk, Memory};
use shared::minds::gyms::{Lesson, Skill};
use shared::minds::lines::{Context, LINES, Say, Tongue};
use shared::minds::school::{Brains, School, keep};
use shared::traffic::Temper;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

/// People on foot make up their minds; after the crowd's own rules and before those who were robbed of a car
#[derive(SystemSet, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Walk;

/// Somebody calls the police, for whoever wants to send them
#[derive(Message, Clone, Copy, Debug)]
#[allow(dead_code)] // read by nobody yet
pub struct Reported { pub by: Entity, pub at: Vec3 }

/// Which resident this person is, and what they are up to
#[derive(Component)]
pub struct Mind { pub who: usize, walk: walk::State, bout: Option<fight::Bout>, /// how badly the player has just wronged them, until they have made up their mind about it
    upset: f32, /// what they did about it, how long ago, and how they were then
    since: Option<(Decision, f32, f32)> }
impl Mind {
    fn new(who: usize) -> Mind { Mind { who, walk: default(), bout: None, upset: 0.0, since: None } }
    fn wronged(&mut self, minds: &mut Minds, force: f32) { minds.folk.suffer(self.who, force); self.upset = self.upset.max(force); }
}

/// What the game keeps between two evenings
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept { brains: Option<Brains>, lessons: Vec<Lesson>, people: Vec<(usize, Memory)>, chooser: Chooser, stats: Stats, strength: f32, gap: f32, places: Vec<([i16; 2], f32)> }
/// How often something went wrong, and how much was learnt from it
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Stats { pub near: u32, pub struck: u32, pub crossed: u32, pub saved: u32, pub fights: u32, pub lost: u32, pub practised: u32, pub better: u32 }

#[derive(Resource)]
pub struct Minds {
    pub folk: Folk, chooser: Chooser, tongue: Tongue, brains: Brains, foot: Arc<Vec<f32>>, lessons: Vec<Lesson>, school: Option<School>, pub stats: Stats,
    /// how dangerous the player has been with the fists, 0 to 1
    strength: f32, /// how many seconds people leave between themselves and a car when they cross a road; they learn it
    gap: f32, /// where somebody was run over: squares of 12 m
    places: HashMap<[i16; 2], f32>, /// who drives which vehicle of the traffic
    wheel: HashMap<u32, usize>, bubbles: Vec<bubbles::Bubble>, clock: f64, save_t: f32, tidy_t: f32, swear: bool, ear: Vec3,
}

fn file() -> Option<PathBuf> { Some(folder()?.join("minds.json")) }
impl Minds {
    fn read() -> Minds {
        let kept: Kept = file().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Minds::from(kept)
    }
    fn from(k: Kept) -> Minds {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |t| t.subsec_nanos());
        let brains = k.brains.filter(Brains::sound).unwrap_or_default();
        Minds {
            folk: Folk::new(&k.people, seed), chooser: if k.chooser.sound() { k.chooser } else { default() }, tongue: default(), foot: Arc::new(brains.driver.clone()), brains, lessons: k.lessons, school: None, stats: k.stats,
            strength: k.strength.clamp(0.0, 1.0), gap: if (1.0..=4.0).contains(&k.gap) { k.gap } else { 1.6 }, places: k.places.into_iter().filter(|p| p.1.is_finite()).collect(), wheel: default(), bubbles: default(), clock: 0.0, save_t: 0.0, tidy_t: 0.0, swear: true, ear: Vec3::ZERO,
        }
    }
    fn kept(&self) -> Kept { Kept { brains: Some(self.brains.clone()), lessons: self.lessons.clone(), people: self.folk.kept(), chooser: self.chooser.clone(), stats: self.stats, strength: self.strength, gap: self.gap, places: self.places.iter().map(|p| (*p.0, *p.1)).collect() } }
    fn save(&mut self) {
        self.folk.dirty = false;
        let Some(f) = file() else { return };
        let text = serde_json::to_vec(&self.kept()).unwrap_or_default();
        // a half-written file would forget everything
        let part = f.with_extension("part");
        if let Err(e) = std::fs::write(&part, text).and_then(|()| std::fs::rename(&part, &f)) { warn!("what people have learnt could not be kept: {e}"); }
    }

    fn roll(&mut self) -> f32 { self.folk.rand.r() }
    /// Something went wrong: it is practised in the background
    fn teach(&mut self, l: Lesson) {
        debug!("a lesson: {l:?}");
        let skill = l.skill();
        let mut same: Vec<Lesson> = Vec::new();
        self.lessons.retain(|k| { if k.skill() == skill { same.push(k.clone()); false } else { true } });
        keep(&mut same, l.clone());
        self.lessons.extend(same);
        self.folk.dirty = true;
        if self.school.is_none() { self.school = School::open(self.brains.clone(), self.lessons.clone(), 0.25); }
        if let Some(s) = &self.school { s.teach(l); }
    }
    fn square(at: Vec3) -> [i16; 2] { [(at.x / 12.0).floor() as i16, (at.z / 12.0).floor() as i16] }
    fn danger_at(&self, at: Vec3) -> f32 { self.places.get(&Minds::square(at)).copied().unwrap_or(0.0) }

    /// Says something, if somebody is near enough to hear it. `rare`: rather nothing than something heard not long ago
    fn say(&mut self, e: Entity, who: usize, look: Option<u8>, at: Vec3, say: Say, c: Context) -> bool {
        if at.distance(self.ear) > bubbles::FAR || self.bubbles.iter().any(|b| b.who == e && b.t > 0.6) { return false; }
        let p = &self.folk.all[who];
        let child = look.is_some_and(|l| WHO[l as usize % WHO.len()].age < 18);
        let c = Context { woman: p.woman, age: if child { 10 } else { p.age }, kind: p.traits.kind, ..c };
        let Some(i) = self.tongue.pick(say, who, &c, self.swear, self.clock, &mut self.folk.rand) else { return false };
        debug!("{}, {}: {}", p.name, p.age, LINES[i].t);
        self.bubbles.retain(|b| b.who != e);
        self.bubbles.push(bubbles::Bubble::new(e, LINES[i].t));
        true
    }
    /// Whether a woman drives this vehicle of the traffic
    pub fn woman_at(&self, driver: u32) -> Option<bool> { self.wheel.get(&driver).map(|i| self.folk.all[*i].woman) }
    /// What a driver does who was dragged out of the car
    pub fn robbed(&mut self, _: Entity, m: &Mind, player: bool) -> Mood {
        if player { self.folk.suffer(m.who, 0.6); }
        let t = self.folk.all[m.who].traits;
        let fear = self.folk.all[m.who].mood.fear;
        let (angry, runs, calls) = (0.2 + 1.2 * t.courage * t.temper.max(0.3), 0.1 + 0.9 * (1.0 - t.courage) + 0.6 * fear, 0.1 + 0.5 * t.care);
        let r = self.roll() * (angry + runs + calls);
        if r < angry { Mood::Angry } else if r < angry + runs { Mood::Runs } else { Mood::Calls }
    }
    fn end(&mut self, d: &Decision, reward: f32) { self.chooser.learn(d, reward); self.folk.dirty = true; }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(Minds::read()).add_message::<Reported>().configure_sets(Update, Walk.in_set(crate::people::People::Think).after(crowd::Think))
        .add_systems(Update, (settle, learn).chain().in_set(Walk)).add_systems(Last, leave);
    walk::plugin(app);
    drive::plugin(app);
    fight::plugin(app);
    bubbles::plugin(app);
    trial::plugin(app);
}

/// Everybody new becomes a resident, and those who went away can come back later as somebody of the street again
fn settle(mut commands: Commands, time: Res<Time>, me: Option<Res<Me>>, settings: Res<Settings>, mut minds: ResMut<Minds>, mut streets: ResMut<Streets>, mut fresh: Query<(Entity, &Person, Option<&mut Passer>), (Without<Mind>, Or<(With<Passer>, With<Chauffeur>)>)>, all: Query<(&Mind, &Person)>, rides: Query<&Passing>) {
    let m = &mut *minds;
    m.clock += time.delta_secs_f64();
    m.swear = settings.swear;
    if me.is_none() { m.wheel.clear(); return; }
    m.folk.forget(time.delta_secs());
    for (e, p, passer) in &mut fresh {
        let w = &WHO[p.look as usize % WHO.len()];
        let driver = p.body.seat.filter(|s| s.n == 0 && p.body.mode != crate::people::body::Mode::Walk).and_then(|s| rides.get(s.car).ok()).map(|r| r.driver);
        // the one who has been driving this car all along, if they look like that
        let known = driver.and_then(|d| m.wheel.get(&d)).copied().filter(|i| m.folk.all[*i].woman == w.woman());
        let Some(who) = known.or_else(|| m.folk.pick(Some(w.woman()), Some(w.age), Some(p.look))) else { continue };
        if let Some(d) = driver { m.wheel.insert(d, who); }
        if let Some(mut w) = passer { w.minded = true; }
        commands.entity(e).insert(Mind::new(who));
    }
    // somebody got the car back and drives it under another number
    for (q, p) in &all { if let Some(r) = p.body.seat.filter(|s| s.n == 0 && p.body.mode == crate::people::body::Mode::Seat).and_then(|s| rides.get(s.car).ok()) { m.wheel.insert(r.driver, q.who); } }
    let traffic = &mut streets.traffic;
    if traffic.brain.as_ref().is_none_or(|b| !Arc::ptr_eq(b, &m.foot)) { traffic.brain = Some(m.foot.clone()); }
    for d in traffic.drivers.iter_mut().filter(|d| !d.gone) {
        if let std::collections::hash_map::Entry::Vacant(v) = m.wheel.entry(d.id) { if let Some(i) = m.folk.pick(None, None, None) { v.insert(i); } }
        if let Some(i) = m.wheel.get(&d.id) { let (t, q) = (m.folk.all[*i].traits, m.folk.all[*i].mood); d.mind = Some(Temper { hurry: t.hurry, care: t.care, kind: t.kind, fear: q.fear, anger: q.anger }); }
    }
    m.tidy_t -= time.delta_secs();
    if m.tidy_t > 0.0 { return; }
    m.tidy_t = 1.0;
    let mut here = vec![false; m.folk.all.len()];
    m.wheel.retain(|d, _| traffic.drivers.iter().any(|v| v.id == *d && !v.gone));
    for i in m.wheel.values().copied().chain(all.iter().map(|a| a.0.who)) { here[i] = true; }
    for (i, h) in here.into_iter().enumerate() { m.folk.all[i].busy = h; if h { m.folk.calm(i, 1.0); } }
    m.places.retain(|_, v| { *v *= (-1.0f32 / 1500.0).exp(); *v > 0.1 });
}

/// What the practice in the background brought
fn learn(time: Res<Time>, mut minds: ResMut<Minds>, mut streets: ResMut<Streets>) {
    let m = &mut *minds;
    if let Some(l) = streets.traffic.drivers.iter_mut().find_map(|d| d.mistake.take()) && m.roll() < 0.05 { m.teach(l); } // drivers make so many small ones that a few are enough
    while let Some(r) = m.school.as_ref().and_then(School::news) {
        m.stats.practised += 1;
        info!("{:?}: goes wrong {:.0} % before practice, {:.0} % after it{}", r.skill, r.before * 100.0, r.after * 100.0, if r.better.is_some() { "" } else { ", no better" });
        let Some(w) = r.better else { continue };
        m.stats.better += 1;
        m.brains.of_mut(r.skill).clone_from(&w);
        if r.skill == Skill::Driver { m.foot = Arc::new(w); }
        m.folk.dirty = true;
    }
    m.save_t += time.delta_secs();
    if m.save_t > 20.0 { m.save_t = 0.0; debug!("{:?}, {} at the wheel, gap {:.2} s", m.stats, m.wheel.len(), m.gap); if m.folk.dirty { m.save(); } }
}
fn leave(mut exit: MessageReader<AppExit>, mut minds: ResMut<Minds>) { if exit.read().next().is_some() && minds.folk.dirty { minds.save(); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_was_learnt_is_there_again_next_time() {
        let mut m = Minds::from(default());
        m.folk.suffer(4, 0.8);
        m.lessons.push(Lesson::Driver { limit: 14.0, speed: 12.0, gap: 9.0, lead: 2.0 });
        m.brains.walker[3] += 0.25;
        (m.gap, m.stats.struck) = (2.7, 3);
        m.places.insert([4, -7], 2.0);
        let text = serde_json::to_vec(&m.kept()).unwrap();
        let n = Minds::from(serde_json::from_slice(&text).unwrap());
        assert_eq!((n.folk.all[4].memory, n.gap, n.stats.struck, n.lessons.len()), (m.folk.all[4].memory, 2.7, 3, 1));
        assert_eq!((&n.brains, n.danger_at(Vec3::new(50.0, 0.0, -80.0))), (&m.brains, 2.0));
        // a damaged or an old file is no reason not to play
        let broken: Kept = serde_json::from_str(r#"{"brains":{"version":"x","walker":[1],"driver":[],"fighter":[]},"gap":99}"#).unwrap();
        assert!(Minds::from(broken).brains.sound());
    }
}
