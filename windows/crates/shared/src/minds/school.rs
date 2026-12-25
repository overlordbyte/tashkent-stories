//! Practice in the background, on one processor core and only a part of it: a moment that went wrong in the game is repeated many times with small changes
//! until people do better at it. New weights are kept only if they help with the mistakes and ordinary situations have not become worse.

use super::gyms::{Actor, Lesson, Skill, test};
use super::net::{Learner, count};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

/// The trained networks that come with the game
static TRAINED: &str = include_str!("brains.json");
/// Weights of the three networks
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Brains { pub version: String, pub walker: Vec<f32>, pub driver: Vec<f32>, pub fighter: Vec<f32> }
impl Default for Brains { fn default() -> Self { serde_json::from_str(TRAINED).expect("brains.json") } }
impl Brains {
    pub fn of(&self, s: Skill) -> &Vec<f32> { match s { Skill::Walker => &self.walker, Skill::Driver => &self.driver, Skill::Fighter => &self.fighter } }
    pub fn of_mut(&mut self, s: Skill) -> &mut Vec<f32> { match s { Skill::Walker => &mut self.walker, Skill::Driver => &mut self.driver, Skill::Fighter => &mut self.fighter } }
    /// Read from a file that an older version may have written, or that was damaged
    pub fn sound(&self) -> bool { self.version == Brains::default().version && Skill::ALL.iter().all(|s| self.of(*s).len() == count(s.sizes()) && self.of(*s).iter().all(|v| v.is_finite())) }
}

/// How a lesson ended. `before` and `after`: how often the mistakes went wrong, 0 to 1
#[derive(Clone, Debug)]
pub struct Report { pub skill: Skill, pub better: Option<Vec<f32>>, pub before: f32, pub after: f32 }

/// One practice session. `pause` is told how long the last piece of work took
pub fn practise(skill: Skill, now: &[f32], first: &[f32], lessons: &[Lesson], seed: u32, mut pause: impl FnMut(Duration) -> bool) -> Option<Report> {
    let mut l = Learner::new(now, 0.05, 0.02, seed);
    for g in 0..if skill == Skill::Fighter { 4 } else { 28 } {
        let mut scores = Vec::new();
        for w in l.ask(12) {
            let t = Instant::now();
            scores.push(test(skill, Actor::Net(&w), 40, seed.wrapping_mul(100).wrapping_add(g), lessons, 0.5).score);
            if !pause(t.elapsed()) { return None; }
        }
        l.tell(&scores);
    }
    let s = seed.wrapping_add(555);
    let mut look = |w: &[f32], n, lessons: &[Lesson], share| { let t = Instant::now(); let r = test(skill, Actor::Net(w), n, s, lessons, share); pause(t.elapsed()); r };
    let (a, b, c) = (look(now, 500, &[], 0.0), look(&l.weights, 500, &[], 0.0), look(first, 500, &[], 0.0));
    let (before, after) = (look(now, 300, lessons, 1.0), look(&l.weights, 300, lessons, 1.0));
    let room = 0.02 * c.score.abs().max(0.3);
    let ok = after.score > before.score && b.score > a.score - room && b.score > c.score - 2.0 * room;
    Some(Report { skill, better: ok.then_some(l.weights), before: before.fail, after: after.fail })
}

/// Learns on its own thread; ends with the game
pub struct School { to: Sender<Lesson>, from: std::sync::Mutex<Receiver<Report>> }
impl School {
    /// `duty`: which part of one core it may use
    pub fn open(brains: Brains, old: Vec<Lesson>, duty: f32) -> Option<School> {
        let (to, lessons) = channel::<Lesson>();
        let (tell, from) = channel();
        std::thread::Builder::new().name("school".into()).spawn(move || {
            let (first, mut now) = (Brains::default(), brains);
            let mut kept: HashMap<Skill, Vec<Lesson>> = HashMap::new();
            for l in old { keep(kept.entry(l.skill()).or_default(), l); }
            let mut round = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |t| t.subsec_nanos());
            while let Ok(l) = lessons.recv() {
                let mut due = vec![l.skill()];
                for l in std::iter::once(l).chain(lessons.try_iter().collect::<Vec<_>>()) { let s = l.skill(); if !due.contains(&s) { due.push(s); } keep(kept.entry(s).or_default(), l); }
                for s in due {
                    round = round.wrapping_add(31);
                    let pause = |t: Duration| { std::thread::sleep(t.mul_f32(1.0 / duty - 1.0).min(Duration::from_millis(500))); true };
                    let Some(r) = practise(s, now.of(s), first.of(s), &kept[&s], round, pause) else { return };
                    if let Some(w) = &r.better { now.of_mut(s).clone_from(w); }
                    if tell.send(r).is_err() { return; }
                }
            }
        }).ok()?;
        Some(School { to, from: from.into() })
    }
    pub fn teach(&self, l: Lesson) { let _ = self.to.send(l); }
    pub fn news(&self) -> Option<Report> { self.from.lock().ok()?.try_recv().ok() }
}
/// The last mistakes of each kind
pub const KEPT: usize = 24;
pub fn keep(list: &mut Vec<Lesson>, l: Lesson) { list.push(l); if list.len() > KEPT { list.remove(0); } }

#[cfg(test)]
mod tests {
    use super::*;
    /// They do better than the plain rules of the game, and every network does its work
    #[test]
    fn trained_people_beat_the_rules() {
        let b = Brains::default();
        assert!(b.sound());
        for s in Skill::ALL {
            let (net, rule) = (test(s, Actor::Net(b.of(s)), 1500, 9, &[], 0.0), test(s, Actor::Rule, 1500, 9, &[], 0.0));
            println!("{s:?}: score {:.3} (rule {:.3}), goes wrong {:.1} % (rule {:.1} %), good {:.2} (rule {:.2})", net.score, rule.score, net.fail * 100.0, rule.fail * 100.0, net.good, rule.good);
            assert!(net.score > rule.score && net.fail <= rule.fail);
        }
    }
    /// A mistake that keeps happening is made less often after practice
    #[test]
    fn learns_from_mistakes() {
        use crate::minds::gyms::{Car, Habits};
        let b = Brains::default();
        for l in [Lesson::Walker { v: 17.0, along: 15.0, side: 0.3, h: 0.1, speed: 1.4, kerb: 1.0, mode: Car::Chase }, Lesson::Driver { limit: 14.0, speed: 14.0, gap: 11.0, lead: 3.0 }, Lesson::Fighter { habits: Habits { rush: 1.0, rate: 1.0, back: 0.0, side: 0.0, range: 1.0 }, bat: false }] {
            let (s, first) = (l.skill(), b.clone());
            let mut now = b.of(s).clone();
            let (mut start, mut end) = (None, 0.0);
            for round in 0..if s == Skill::Fighter { 2 } else { 4 } {
                let r = practise(s, &now, first.of(s), std::slice::from_ref(&l), 7 + round, |_| true).unwrap();
                start.get_or_insert(r.before);
                end = if r.better.is_some() { r.after } else { r.before };
                if let Some(w) = r.better { now = w; }
            }
            println!("{s:?}: goes wrong {:.0} % at first, {:.0} % after practice", start.unwrap() * 100.0, end * 100.0);
            assert!(end <= start.unwrap() + 0.03);
        }
    }
}
