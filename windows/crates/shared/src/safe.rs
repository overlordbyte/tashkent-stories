//! «Seyf», the rules of `shooting/rounds.js` of the browser game: raiders open one of two safes with a charge, guards stop them. Only the referee's game
//! changes a `Safe`; the others read it out of the numbers of the match. Times are seconds since the start of the match.

use crate::arena::{Drops, Fall, Pack, Said, Unpack, far};
use crate::games::{Member, Row};

pub const RAID: u8 = 0;
pub const GUARD: u8 = 1;
pub const SIDES: [&str; 2] = ["Qaroqchilar", "Qo‘riqchilar"];
pub const BUY: f64 = 14.0;
pub const LIVE: f64 = 115.0;
pub const FUSE: f64 = 40.0;
const OVER: f64 = 6.0;
pub const PLANT: f32 = 3.2;
pub const DEFUSE: f32 = 7.0;
pub const DEFUSE_KIT: f32 = 4.0;
pub const START: i32 = 800;
pub const MOST: i32 = 12000;

/// Words to the referee
pub const DEAD: u8 = 10;
/// who hurt them, with how much, above it
pub const HURT: u8 = 11;
pub const DROP: u8 = 12;
pub const GRAB: u8 = 13;
pub const PICK: u8 = 14;
pub const PLANTED: u8 = 15;
pub const DEFUSED: u8 = 16;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Stage { #[default] Buy, Live, Planted, Over, End }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Why { #[default] Wiped, Time, Boom, Defuse }

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Man { pub id: u8, pub team: u8, pub here: bool, pub alive: bool, /// everything they have got since the start of this half; what they spend they count themselves
    pub earned: i32, pub kills: i32, pub deaths: i32, pub helps: i32, pub damage: i32, pub stars: i32, pub fall: Fall, streak: i32 }
/// Carried by somebody, on the ground, or at a safe
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Charge { pub by: i32, pub at: [f32; 3], pub safe: i32, pub boom: f32, hero: i32 }

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Safe { pub stage: Stage, pub until: f32, pub round: i32, pub target: i32, pub score: [i32; 2], lost: [i32; 2], /// the team that raids now
    pub raid: u8, pub charge: Option<Charge>, /// how the last round ended: team, side, why, who did most for it
    pub last: Option<(u8, u8, Why, i32)>, pub men: Vec<Man>, pub drops: Drops }

impl Safe {
    pub fn new(members: &[Member], target: i32) -> Safe {
        let mut s = Safe { target, men: members.iter().map(|m| Man { id: m.id, team: m.team, here: true, earned: START, fall: Fall { by: -1, ..Fall::default() }, ..Man::default() }).collect(), ..Safe::default() };
        s.next(0.0);
        s
    }
    pub fn man(&self, id: u8) -> Option<&Man> { self.men.iter().find(|m| m.id == id) }
    fn at(&self, id: u8) -> Option<usize> { self.men.iter().position(|m| m.id == id) }
    pub fn side_of(&self, team: u8) -> u8 { if team == self.raid { RAID } else { GUARD } }
    pub fn side(&self, id: u8) -> Option<u8> { self.man(id).map(|m| self.side_of(m.team)) }
    pub fn running(&self) -> bool { matches!(self.stage, Stage::Live | Stage::Planted) }
    /// Something may be bought: before the round and in its first seconds
    pub fn shop(&self, t: f64) -> bool { self.stage == Stage::Buy || self.stage == Stage::Live && t < self.until as f64 - LIVE + 15.0 }
    pub fn standing(&self, side: u8) -> usize { self.men.iter().filter(|m| m.here && m.alive && self.side_of(m.team) == side).count() }

    fn next(&mut self, t: f64) {
        self.round += 1;
        if self.round == self.target && self.target > 1 { // sides change once, half way
            (self.raid, self.lost) = (1 - self.raid, [0, 0]);
            for m in &mut self.men { m.earned = START; m.alive = false; }
        }
        (self.stage, self.until, self.last) = (Stage::Buy, (t + BUY) as f32, None);
        self.drops.clear();
        for m in &mut self.men { m.alive = m.here; m.streak = 0; }
        let raiders: Vec<u8> = self.men.iter().filter(|m| m.here && m.team == self.raid).map(|m| m.id).collect();
        self.charge = (!raiders.is_empty()).then(|| Charge { by: raiders[self.round as usize * 7 % raiders.len()] as i32, safe: -1, hero: -1, ..Charge::default() });
    }
    fn finish(&mut self, side: u8, why: Why, t: f64) {
        let team = if side == RAID { self.raid } else { 1 - self.raid };
        self.score[team as usize] += 1;
        self.lost[team as usize] = 0;
        self.lost[1 - team as usize] += 1;
        let planted = self.charge.as_ref().is_some_and(|c| c.safe >= 0);
        let done = matches!(why, Why::Boom | Why::Defuse);
        for m in &mut self.men { m.earned += if m.team == team { if done { 3300 } else { 3000 } } else { (1500 + (self.lost[1 - team as usize] - 1) * 450).min(3000) + if side == GUARD && planted { 600 } else { 0 } }; }
        let best = self.men.iter().filter(|m| m.team == team).max_by_key(|m| (m.streak, -(m.id as i32))).map_or(-1, |m| m.id as i32);
        let star = if done { self.charge.as_ref().map(|c| c.hero).filter(|h| *h >= 0).unwrap_or(best) } else { best };
        if let Some(m) = self.men.iter_mut().find(|m| m.id as i32 == star) { m.stars += 1; }
        (self.last, self.stage, self.until) = (Some((team, side, why, star)), Stage::Over, (t + OVER) as f32);
    }
    /// Goes on with the clock. True when everybody should hear of it at once
    pub fn step(&mut self, t: f64) -> bool {
        self.drops.step(t);
        let late = t >= self.until as f64;
        match self.stage {
            Stage::Buy if late => { (self.stage, self.until) = (Stage::Live, (t + LIVE) as f32); return true; }
            Stage::Over if late => { if self.score.iter().any(|n| *n >= self.target) { self.stage = Stage::End; } else { self.next(t); } return true; }
            Stage::Live | Stage::Planted => {
                let planted = self.stage == Stage::Planted;
                let end = if planted && late { Some((RAID, Why::Boom)) } else if self.standing(GUARD) == 0 { Some((RAID, Why::Wiped)) } else if self.standing(RAID) == 0 && !planted { Some((GUARD, Why::Wiped)) } else if late { Some((GUARD, Why::Time)) } else { None };
                if let Some((side, why)) = end { self.finish(side, why, t); return true; }
            }
            _ => {}
        }
        false
    }
    /// What a player tells. `safes`: where they stand
    pub fn act(&mut self, w: &Said, t: f64, safes: &[[f64; 2]; 2]) -> bool {
        let Some(i) = self.at(w.from) else { return false };
        let (alive, side, running) = (self.men[i].alive, self.side_of(self.men[i].team), self.running());
        match w.what {
            DEAD => {
                // a word that was on its way while the next round began: who fell then stands again
                let old = w.n >> 20 != 0 && w.n >> 20 != self.round;
                if !alive || old || self.stage == Stage::End { return false; }
                let f = Fall::read(w.n);
                let m = &mut self.men[i];
                (m.alive, m.fall, m.deaths) = (false, f, m.deaths + 1);
                let team = m.team;
                if f.by != w.from as i32 && let Some(k) = self.men.iter_mut().find(|m| m.id as i32 == f.by) {
                    if k.team != team { k.kills += 1; k.streak += 1; k.earned += bounty(f.weapon); } else { k.kills -= 1; k.earned -= 300; }
                }
                if let Some(c) = &mut self.charge && c.by == w.from as i32 { (c.by, c.at) = (-1, w.at); }
                true
            }
            HURT => {
                let (by, much, m) = (w.n & 255, (w.n >> 8).clamp(0, 200), &self.men[i]);
                let (team, helped) = (m.team, !m.alive && m.fall.by != by && much >= 35);
                if let Some(k) = self.men.iter_mut().find(|m| m.id as i32 == by && m.team != team) { k.damage += much; k.helps += helped as i32; }
                false
            }
            DROP => { self.drops.add(w.n, w.at); true }
            GRAB => alive && self.drops.take(w.n, w.from, t),
            PICK => match &mut self.charge { Some(c) if running && side == RAID && alive && c.by < 0 && c.safe < 0 => { c.by = w.from as i32; true } _ => false },
            PLANTED => match &mut self.charge {
                Some(c) if self.stage == Stage::Live && alive && c.by == w.from as i32 && (0..2).contains(&w.n) && far(w.at, [safes[w.n as usize][0] as f32, 0.0, safes[w.n as usize][1] as f32]) < 4.0 => {
                    *c = Charge { by: -1, at: w.at, safe: w.n, boom: (t + FUSE) as f32, hero: w.from as i32 };
                    (self.stage, self.until) = (Stage::Planted, c.boom);
                    self.men[i].earned += 300;
                    true
                }
                _ => false,
            },
            DEFUSED if self.stage == Stage::Planted && alive && side == GUARD => {
                self.men[i].earned += 300;
                self.charge.as_mut().unwrap().hero = w.from as i32;
                self.finish(GUARD, Why::Defuse, t);
                true
            }
            _ => false,
        }
    }
    /// Somebody is gone for good; a carried charge lies where they last were
    pub fn left(&mut self, id: u8, at: [f32; 3]) {
        let Some(i) = self.at(id) else { return };
        (self.men[i].here, self.men[i].alive) = (false, false);
        if let Some(c) = &mut self.charge && c.by == id as i32 { (c.by, c.at) = (-1, at); }
    }
    pub fn winner(&self) -> u8 { (self.score[1] > self.score[0]) as u8 }
    pub fn rows(&self) -> Vec<Row> {
        let mut men: Vec<&Man> = self.men.iter().collect();
        men.sort_by_key(|m| (m.team != self.winner(), -(m.kills * 2 + m.helps + m.stars * 2), m.id));
        men.iter().map(|m| Row { id: m.id, text: format!("{} ta raqib, {} yordam, {} zarar, {} yulduz", m.kills, m.helps, m.damage, m.stars), pay: if m.here { 5000 + if m.team == self.winner() { 10000 } else { 0 } + m.kills.clamp(0, 20) as u32 * 1000 } else { 0 } }).collect()
    }

    pub fn write(&self) -> Vec<f32> {
        let mut p = Pack::default();
        p.put([self.stage as u8 as f32, self.until, self.round as f32, self.target as f32, self.score[0] as f32, self.score[1] as f32, self.raid as f32]);
        p.flag(self.charge.is_some());
        if let Some(c) = &self.charge { p.put([c.by as f32, c.at[0], c.at[1], c.at[2], c.safe as f32, c.boom]); }
        p.flag(self.last.is_some());
        if let Some((team, side, why, star)) = self.last { p.put([team as f32, side as f32, why as u8 as f32, star as f32]); }
        p.put([self.men.len() as f32]);
        for m in &self.men { p.put([m.id as f32, m.team as f32, (m.here as u8 + 2 * m.alive as u8) as f32, m.earned as f32, m.kills as f32, m.deaths as f32, m.helps as f32, m.damage as f32, m.stars as f32]); m.fall.put(&mut p); }
        self.drops.put(&mut p);
        p.0
    }
    pub fn read(data: &[f32]) -> Option<Safe> {
        if data.is_empty() { return None; }
        let p = &mut Unpack(data);
        let stage = [Stage::Buy, Stage::Live, Stage::Planted, Stage::Over, Stage::End][p.int().clamp(0, 4) as usize];
        let mut s = Safe { stage, until: p.next(), round: p.int(), target: p.int(), score: [p.int(), p.int()], raid: p.int().clamp(0, 1) as u8, ..Safe::default() };
        if p.flag() { s.charge = Some(Charge { by: p.int(), at: p.place(), safe: p.int().clamp(-1, 1), boom: p.next(), hero: -1 }); }
        if p.flag() { s.last = Some((p.int().clamp(0, 1) as u8, p.int().clamp(0, 1) as u8, [Why::Wiped, Why::Time, Why::Boom, Why::Defuse][p.int().clamp(0, 3) as usize], p.int())); }
        let n = p.int().clamp(0, 16);
        s.men = (0..n).map(|_| { let (id, team, on) = (p.int() as u8, p.int().clamp(0, 1) as u8, p.int()); Man { id, team, here: on & 1 != 0, alive: on & 2 != 0, earned: p.int(), kills: p.int(), deaths: p.int(), helps: p.int(), damage: p.int(), stars: p.int(), fall: Fall::take(p), streak: 0 } }).collect();
        s.drops = Drops::read(p);
        Some(s)
    }
}
/// So‘m for a fallen opponent, by the number of the weapon
fn bounty(weapon: u8) -> i32 { match weapon { 0..=2 => 1000, 5 | 6 => 500, 7 | 8 => 700, 13 => 150, _ => 300 } }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::Dice;
    const SAFES: [[f64; 2]; 2] = [[0.0, 0.0], [50.0, 0.0]];
    fn say(from: u8, what: u8, n: i32) -> Said { Said { from, what, n, at: [1.0, 0.0, 1.0] } }
    fn game(n: u8, target: i32) -> Safe { Safe::new(&(0..n).map(|i| Member { id: i, team: i % 2, ..Member::default() }).collect::<Vec<_>>(), target) }

    #[test]
    fn a_charge_goes_off_or_is_made_safe() {
        let mut s = game(4, 5);
        assert!(s.shop(3.0) && !s.step(13.0) && s.step(14.1) && s.stage == Stage::Live);
        let by = s.charge.as_ref().unwrap().by as u8;
        assert_eq!(s.side(by), Some(RAID));
        // it cannot be put down far from a safe, nor by somebody else
        assert!(!s.act(&Said { at: [20.0, 0.0, 0.0], ..say(by, PLANTED, 0) }, 20.0, &SAFES) && !s.act(&say(by ^ 1, PLANTED, 0), 20.0, &SAFES));
        assert!(s.act(&say(by, PLANTED, 0), 20.0, &SAFES) && s.stage == Stage::Planted);
        assert!(!s.act(&say(by, DEFUSED, 0), 25.0, &SAFES));
        let mut other = s.clone();
        assert!(other.act(&say(by ^ 1, DEFUSED, 0), 30.0, &SAFES));
        assert_eq!((other.score, other.last.unwrap().2, other.last.unwrap().3), ([0, 1], Why::Defuse, (by ^ 1) as i32));
        assert!(s.step(60.1));
        assert_eq!((s.score, s.last.unwrap().2, s.last.unwrap().3), ([1, 0], Why::Boom, by as i32));
        assert!(s.step(67.0) && s.round == 2 && s.stage == Stage::Buy);
    }
    #[test]
    fn who_carries_the_charge_drops_it() {
        let mut s = game(4, 5);
        s.step(15.0);
        let by = s.charge.as_ref().unwrap().by as u8;
        let foe = by ^ 1;
        s.act(&Said { at: [7.0, 0.0, 8.0], ..say(by, DEAD, Fall { by: foe as i32, weapon: 9, head: true }.word()) }, 20.0, &SAFES);
        assert_eq!((s.charge.as_ref().unwrap().by, s.charge.as_ref().unwrap().at), (-1, [7.0, 0.0, 8.0]));
        assert_eq!((s.man(foe).unwrap().kills, s.man(foe).unwrap().earned, s.man(by).unwrap().alive), (1, START + 300, false));
        assert!(!s.act(&say(foe, PICK, 0), 21.0, &SAFES) && s.act(&say((by + 2) % 4, PICK, 0), 21.0, &SAFES));
        s.act(&say((by + 2) % 4, DEAD, Fall { by: foe as i32, weapon: 9, head: false }.word()), 22.0, &SAFES);
        assert!(s.step(22.1) && s.last.unwrap().1 == GUARD);
    }
    /// Whatever players tell, a match ends, and its numbers fit
    #[test]
    fn every_match_ends() {
        let mut d = Dice(3);
        for g in 0..60 {
            let n = 2 + d.below(15) as u8;
            let mut s = game(n, [3, 5, 7, 10][g % 4]);
            let mut t = 0.0;
            while s.stage != Stage::End {
                t += 0.5;
                assert!(t < 7000.0);
                if d.roll() < 0.08 { let (a, b) = (d.below(n as usize) as u8, d.below(n as usize) as i32); s.act(&say(a, DEAD, Fall { by: b, weapon: 9, head: false }.word()), t, &SAFES); for _ in 0..3 { s.act(&say(a, DROP, Drops::word(9, 30, 90)), t, &SAFES); } }
                if d.roll() < 0.05 { let a = d.below(n as usize) as u8; s.act(&say(a, 10 + d.below(7) as u8, d.below(300) as i32), t, &SAFES); }
                if d.roll() < 0.0005 { s.left(d.below(n as usize) as u8, [0.0; 3]); }
                s.step(t);
                let v = s.write();
                assert!(v.len() <= crate::games::MOST_DATA, "{}", v.len());
                let r = Safe::read(&v).unwrap();
                assert_eq!((r.stage, r.score, r.men.len(), r.drops.list.len(), r.until), (s.stage, s.score, s.men.len(), s.drops.list.len(), s.until));
            }
            assert_eq!(s.score.iter().max(), Some(&s.target));
            assert_eq!(s.rows().len(), n as usize);
        }
    }
}
