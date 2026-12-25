//! How a robbery goes, without pictures: what is held, the drill, the money in the bag, when it counts. The same as public/city/bank/course.js

/// Seconds of the drill, bundles in the vault, seconds of play that the bank stays shut
pub const DRILL: f32 = 45.0;
pub const MOST: usize = 16;
pub const CLOSED: f64 = 1800.0;
/// Seconds a weapon must be pointed, and E held for each thing
const AIM: f32 = 0.7;
const SET: f32 = 2.0;
const FREE: f32 = 1.6;
const TAKE: f32 = 1.0;
/// When the officers come in: after the alarm, and then again after so long, so many times
const HELP: f32 = 95.0;
const AGAIN: f32 = 70.0;
pub const WAVES: u8 = 3;

/// What so many bundles bring: 150 000 for one, 600 000 for all
pub fn pay(n: usize) -> u64 { if n > 0 { 120_000 + 30_000 * n.min(MOST) as u64 } else { 0 } }
/// The bag is heavy: up to a fifth slower
pub fn slow(n: usize) -> f32 { 1.0 - 0.2 * n.min(MOST) as f32 / MOST as f32 }

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Phase { #[default] Calm, Alarm, Drill, Jam, Open }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Task { Set, Free, Take(usize) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum News { Alarm, Set, Jam, Freed, Open, Take, Help }
/// A weapon is pointed, somebody was hurt or shot at, E is down, by the vault door, number of the bundle in reach
#[derive(Clone, Copy, Default)]
pub struct Now { pub aims: bool, pub loud: bool, pub held: bool, pub vault: bool, pub bundle: Option<usize> }

#[derive(Clone, Debug, Default)]
pub struct Course { pub phase: Phase, aim: f32, pub drill: f32, jams: Vec<f32>, /// how far the thing that is held has come, 0 to 1
    pub work: f32, on: Option<Task>, pub taken: Vec<usize>, pub help: f32, pub waves: u8 }
impl Course {
    /// `dice`: two numbers from 0 to 1
    pub fn new(dice: [f32; 2]) -> Course { Course { jams: if dice[1] < 0.5 { vec![0.2 + 0.5 * dice[0]] } else { vec![0.18 + 0.2 * dice[0], 0.55 + 0.3 * dice[0]] }, help: HELP, ..Default::default() } }
    pub fn started(&self) -> bool { self.phase != Phase::Calm }
    /// What can be held now, when somebody stands at the vault door, or by a bundle that still lies there
    pub fn task(&self, vault: bool, bundle: Option<usize>) -> Option<Task> {
        match self.phase { Phase::Alarm if vault => Some(Task::Set), Phase::Jam if vault => Some(Task::Free), Phase::Open => bundle.filter(|b| !self.taken.contains(b)).map(Task::Take), _ => None }
    }
    pub fn step(&mut self, dt: f32, now: Now) -> Vec<News> {
        let mut news = Vec::new();
        if self.phase == Phase::Calm {
            self.aim = if now.aims { self.aim + dt } else { 0.0 };
            if !now.loud && self.aim < AIM { return news; }
            self.phase = Phase::Alarm;
            news.push(News::Alarm);
        }
        self.help -= dt;
        if self.help <= 0.0 && self.waves < WAVES { self.waves += 1; self.help = AGAIN; news.push(News::Help); }
        if self.phase == Phase::Drill {
            self.drill += dt / DRILL;
            if self.jams.first().is_some_and(|j| self.drill >= *j) { self.drill = self.jams.remove(0); self.phase = Phase::Jam; news.push(News::Jam); }
            else if self.drill >= 1.0 { self.drill = 1.0; self.phase = Phase::Open; news.push(News::Open); }
        }
        let job = if now.held { self.task(now.vault, now.bundle) } else { None };
        if job != self.on { (self.on, self.work) = (job, 0.0); }
        let Some(job) = job else { return news };
        self.work += dt / match job { Task::Set => SET, Task::Free => FREE, Task::Take(_) => TAKE };
        if self.work < 1.0 { return news; }
        (self.work, self.on) = (0.0, None);
        match job { Task::Set => { self.phase = Phase::Drill; news.push(News::Set); } Task::Free => { self.phase = Phase::Drill; news.push(News::Freed); } Task::Take(b) => { self.taken.push(b); news.push(News::Take); } }
        news
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Verdict { Lost, Paid }
/// Outside with a bag: lost, paid, or None while the police still look
pub fn verdict(alive: bool, held: bool, stars: u8) -> Option<Verdict> { if !alive || held { Some(Verdict::Lost) } else if stars > 0 { None } else { Some(Verdict::Paid) } }

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f32 = 0.05;
    fn run(c: &mut Course, sec: f32, now: Now) -> Vec<News> { (0..(sec / DT).round() as i32).flat_map(|_| c.step(DT, now)).collect() }
    const ON: Now = Now { aims: false, loud: false, held: true, vault: true, bundle: None };

    #[test]
    fn whoever_only_looks_is_a_customer() {
        let mut c = Course::new([0.5, 0.2]);
        assert!(run(&mut c, 300.0, Now { held: true, vault: true, bundle: Some(1), ..Now::default() }).is_empty());
        assert!(run(&mut c, 0.5, Now { aims: true, ..Now::default() }).is_empty() && run(&mut c, 0.1, Now::default()).is_empty() && run(&mut c, 0.5, Now { aims: true, ..Now::default() }).is_empty());
        assert!(!c.started() && c.help == HELP);
        assert_eq!(run(&mut c, 0.1, Now { loud: true, ..Now::default() }), [News::Alarm]);
        let mut c = Course::new([0.5, 0.2]);
        assert_eq!(run(&mut c, 1.0, Now { aims: true, ..Now::default() }), [News::Alarm]);
    }

    #[test]
    fn a_whole_robbery() {
        for dice in [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0], [0.4, 0.7]] {
            let mut c = Course::new(dice);
            c.step(DT, Now { loud: true, ..Now::default() });
            // letting go begins anew
            assert!(run(&mut c, 1.5, ON).is_empty() && run(&mut c, 0.1, Now::default()).is_empty() && c.work == 0.0);
            assert_eq!(run(&mut c, 2.1, ON), [News::Set]);
            let (mut jams, mut t) = (0, 0.0);
            while c.phase != Phase::Open { t += DT; for n in c.step(DT, ON) { jams += (n == News::Jam) as i32; } assert!(t < 60.0); }
            assert!(jams == if dice[1] < 0.5 { 1 } else { 2 } && t > DRILL, "{jams} jams, {t} s");
            for b in 0..MOST { assert_eq!(run(&mut c, 1.05, Now { held: true, bundle: Some(b), ..Now::default() }).iter().filter(|n| **n == News::Take).count(), 1); assert_eq!(c.task(false, Some(b)), None); }
            assert_eq!((c.taken.len(), pay(c.taken.len())), (16, 600_000));
        }
        assert_eq!((pay(0), pay(1), pay(2), pay(99)), (0, 150_000, 180_000, 600_000));
        assert!(slow(0) == 1.0 && (slow(16) - 0.8).abs() < 1e-6 && slow(8) == 0.9);
    }

    #[test]
    fn a_drill_that_jams_waits_and_help_comes() {
        let mut c = Course::new([0.0, 0.0]);
        c.step(DT, Now { loud: true, ..Now::default() });
        run(&mut c, 2.1, ON);
        let news = run(&mut c, 400.0, Now::default());
        assert_eq!((c.phase, news.iter().filter(|n| **n == News::Help).count(), c.waves), (Phase::Jam, 3, 3));
        assert_eq!(news[0], News::Jam);
        assert_eq!(run(&mut c, 1.7, ON), [News::Freed]);
    }

    /// Every way out with the money, and without
    #[test]
    fn the_bag_counts_when_the_stars_are_gone() {
        assert_eq!(verdict(true, false, 4), None);
        assert_eq!(verdict(true, false, 0), Some(Verdict::Paid));
        for (alive, held) in [(false, false), (true, true), (false, true)] { for stars in [0, 4] { assert_eq!(verdict(alive, held, stars), Some(Verdict::Lost)); } }
    }
}
