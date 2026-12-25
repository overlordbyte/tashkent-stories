//! «Oxirgi qahramon», the rules of `shooting/last.js` and `zone.js` of the browser game: the last squad standing wins, a mate can help somebody up, and the
//! zone closes. Only the referee's game changes a `Last`. Times are seconds since the start of the match.

use crate::arena::{AMMO, Drops, Fall, HELMET, MED, Pack, Said, TEA, Unpack, VEST};
use crate::games::{Dice, Member, Row};

pub const FLY: f64 = 32.0;
pub const DOWN: f64 = 45.0;
pub const RAISE: f32 = 5.0;
const END: f64 = 4.0;

/// Words to the referee; the first four are those of «Seyf»
pub use crate::safe::{DEAD, DROP, GRAB, HURT};
pub const RAISED: u8 = 14;
pub const TAKE: u8 = 15;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Stage { #[default] Fly, Live, Over, End }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Man { pub id: u8, pub team: u8, pub here: bool, pub alive: bool, /// until then a mate may help them up; 0: not any more
    pub down: f32, pub place: i32, pub kills: i32, pub helps: i32, pub damage: i32, pub fall: Fall, pub at: [f32; 3] }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Last { pub stage: Stage, pub until: f32, pub winner: i32, pub men: Vec<Man>, pub drops: Drops, got: Vec<u32>, /// who has just been given what
    pub gave: Vec<(u16, u8)> }

impl Last {
    pub fn new(members: &[Member]) -> Last { Last { until: FLY as f32, winner: -1, men: members.iter().map(|m| Man { id: m.id, team: m.team, here: true, alive: true, fall: Fall { by: -1, ..Fall::default() }, ..Man::default() }).collect(), ..Last::default() } }
    pub fn man(&self, id: u8) -> Option<&Man> { self.men.iter().find(|m| m.id == id) }
    pub fn alive(&self) -> usize { self.men.iter().filter(|m| m.here && m.alive).count() }
    fn stands(&self, team: u8) -> bool { self.men.iter().any(|m| m.team == team && m.here && m.alive) }
    fn teams(&self) -> Vec<u8> { let mut t: Vec<u8> = self.men.iter().map(|m| m.team).collect(); t.sort_unstable(); t.dedup(); t }
    pub fn squads(&self) -> usize { self.teams().iter().filter(|t| self.stands(**t)).count() }
    pub fn taken(&self, n: usize) -> bool { self.got.get(n / 24).is_some_and(|b| b & 1 << (n % 24) != 0) }
    pub fn step(&mut self, t: f64) -> bool {
        if self.stage == Stage::End { return false; }
        self.drops.step(t);
        let mut c = false;
        if self.stage == Stage::Fly && t >= self.until as f64 { self.stage = Stage::Live; c = true; }
        for m in &mut self.men { if m.down > 0.0 && t >= m.down as f64 { m.down = 0.0; c = true; } }
        let left = self.squads() as i32;
        for team in self.teams() { if !self.stands(team) { for m in self.men.iter_mut().filter(|m| m.team == team && m.place == 0) { (m.place, m.down, c) = (left + 1, 0.0, true); } } }
        if self.stage == Stage::Over { if t >= self.until as f64 { self.stage = Stage::End; c = true; } }
        else if left <= 1 {
            let w = self.men.iter().find(|m| m.here && m.alive).or_else(|| self.men.iter().min_by_key(|m| m.place)).map_or(0, |m| m.team);
            for m in self.men.iter_mut().filter(|m| m.team == w) { m.place = 1; }
            (self.winner, self.stage, self.until, c) = (w as i32, Stage::Over, (t + END) as f32, true);
        }
        c
    }
    pub fn act(&mut self, w: &Said, t: f64) -> bool {
        let Some(i) = self.men.iter().position(|m| m.id == w.from) else { return false };
        let (alive, team) = (self.men[i].alive, self.men[i].team);
        match w.what {
            DEAD => {
                if !alive || matches!(self.stage, Stage::Over | Stage::End) { return false; }
                let f = Fall::read(w.n);
                (self.men[i].alive, self.men[i].fall, self.men[i].at) = (false, f, w.at);
                self.men[i].down = if self.stands(team) { (t + DOWN) as f32 } else { 0.0 };
                if let Some(k) = self.men.iter_mut().find(|m| m.id as i32 == f.by && m.team != team) { k.kills += 1; }
                true
            }
            HURT => {
                let (by, much, m) = (w.n & 255, (w.n >> 8).clamp(0, 200), &self.men[i]);
                let helped = !m.alive && m.fall.by != by && much >= 35;
                if let Some(k) = self.men.iter_mut().find(|m| m.id as i32 == by && m.team != team) { k.damage += much; k.helps += helped as i32; }
                false
            }
            RAISED => match self.men.iter_mut().find(|m| m.id as i32 == w.n) { Some(m) if alive && m.team == team && m.id != w.from && m.down > 0.0 && t <= m.down as f64 => { (m.alive, m.down) = (true, 0.0); true } _ => false },
            TAKE => {
                let n = w.n as usize;
                if !alive || !(0..1000).contains(&w.n) || self.taken(n) { return false; }
                if self.got.len() <= n / 24 { self.got.resize(n / 24 + 1, 0); }
                self.got[n / 24] |= 1 << (n % 24);
                self.gave.push((n as u16, w.from));
                if self.gave.len() > 16 { self.gave.remove(0); }
                true
            }
            DROP => { self.drops.add(w.n, w.at); true }
            GRAB => alive && self.drops.take(w.n, w.from, t),
            _ => false,
        }
    }
    pub fn left(&mut self, id: u8) { if let Some(m) = self.men.iter_mut().find(|m| m.id == id) { (m.here, m.alive) = (false, false); } }
    pub fn rows(&self) -> Vec<Row> {
        let mut men: Vec<&Man> = self.men.iter().collect();
        men.sort_by_key(|m| (m.place, m.team, -m.kills));
        men.iter().map(|m| Row { id: m.id, text: format!("{}-o‘rin, {} ta raqib, {} yordam, {} zarar", m.place, m.kills, m.helps, m.damage), pay: if m.here { [25000, 12000, 8000].get((m.place as usize).wrapping_sub(1)).copied().unwrap_or(4000) + m.kills.clamp(0, 15) as u32 * 1500 } else { 0 } }).collect()
    }
    pub fn write(&self) -> Vec<f32> {
        let mut p = Pack::default();
        p.put([self.stage as u8 as f32, self.until, self.winner as f32, self.men.len() as f32]);
        for m in &self.men { p.put([m.id as f32, m.team as f32, (m.here as u8 + 2 * m.alive as u8) as f32, m.down, m.place as f32, m.kills as f32, m.helps as f32, m.damage as f32, m.at[0], m.at[1], m.at[2]]); m.fall.put(&mut p); }
        p.put([self.got.len() as f32]);
        p.0.extend(self.got.iter().map(|b| *b as f32));
        p.put([self.gave.len() as f32]);
        for g in &self.gave { p.put([g.0 as f32, g.1 as f32]); }
        self.drops.put(&mut p);
        p.0
    }
    pub fn read(data: &[f32]) -> Option<Last> {
        if data.is_empty() { return None; }
        let p = &mut Unpack(data);
        let mut s = Last { stage: [Stage::Fly, Stage::Live, Stage::Over, Stage::End][p.int().clamp(0, 3) as usize], until: p.next(), winner: p.int(), ..Last::default() };
        let n = p.int().clamp(0, 16);
        s.men = (0..n).map(|_| { let (id, team, on) = (p.int() as u8, p.int() as u8, p.int()); Man { id, team, here: on & 1 != 0, alive: on & 2 != 0, down: p.next(), place: p.int(), kills: p.int(), helps: p.int(), damage: p.int(), at: p.place(), fall: Fall::take(p) } }).collect();
        let n = p.int().clamp(0, 50);
        s.got = (0..n).map(|_| p.next() as u32).collect();
        let n = p.int().clamp(0, 16);
        s.gave = (0..n).map(|_| (p.int() as u16, p.int() as u8)).collect();
        s.drops = Drops::read(p);
        Some(s)
    }
}

// ---------- the zone

/// Seconds of waiting, seconds of closing, size after it compared with before, harm a second outside
const PLAN: [(f64, f64, f64, f32); 6] = [(75.0, 55.0, 0.58, 0.8), (50.0, 45.0, 0.55, 1.6), (38.0, 36.0, 0.52, 3.0), (28.0, 30.0, 0.48, 5.5), (20.0, 26.0, 0.4, 9.0), (14.0, 26.0, 0.0, 14.0)];
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Circle { pub x: f64, pub z: f64, pub r: f64 }
struct Ring { start: f64, end: f64, a: Circle, b: Circle, harm: f32 }
/// Where it is follows from the seed and the clock, so nothing of it is sent
pub struct Zone(Vec<Ring>);
#[derive(Clone, Copy, Debug)]
pub struct Now { pub is: Circle, pub next: Circle, pub harm: f32, pub closing: bool, /// seconds until it closes, or until it has closed
    pub left: f64, pub stage: usize }
impl Zone {
    /// `pace`: 1 is as long as usual
    pub fn new(whole: Circle, seed: u32, pace: f64) -> Zone {
        let mut d = Dice(seed ^ 0x5eed);
        let (mut a, mut t) = (whole, FLY);
        Zone(PLAN.iter().map(|&(wait, close, k, harm)| {
            let r = a.r * k;
            let turn = d.roll() * std::f64::consts::TAU;
            let off = d.roll().sqrt() * (a.r - r) * 0.85;
            let b = Circle { x: a.x + turn.cos() * off, z: a.z + turn.sin() * off, r };
            let n = Ring { start: t + wait * pace, end: t + (wait + close) * pace, a, b, harm };
            (a, t) = (b, n.end);
            n
        }).collect())
    }
    pub fn at(&self, t: f64) -> Now {
        let i = self.0.iter().position(|q| t < q.end).unwrap_or(self.0.len() - 1);
        let q = &self.0[i];
        let u = ((t - q.start) / (q.end - q.start)).clamp(0.0, 1.0);
        let mix = |a: f64, b: f64| a + (b - a) * u;
        Now { is: Circle { x: mix(q.a.x, q.b.x), z: mix(q.a.z, q.b.z), r: mix(q.a.r, q.b.r) }, next: q.b, harm: q.harm, closing: u > 0.0 && u < 1.0, left: (if u > 0.0 { q.end } else { q.start } - t).max(0.0), stage: i }
    }
}

// ---------- what lies where, the same for everybody

/// Weight of each thing: weapons by their number, then the rest
const LOOT: [(u8, f64); 22] = [(3, 9.0), (4, 4.0), (6, 8.0), (5, 6.0), (7, 6.0), (8, 2.0), (9, 8.0), (10, 7.0), (11, 4.0), (12, 3.0), (13, 2.0), (14, 2.0), (1, 2.0), (2, 3.0), (AMMO, 22.0), (MED, 11.0), (TEA, 9.0), (VEST, 7.0), (HELMET, 6.0), (15, 5.0), (16, 4.0), (17, 3.0)];
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lies { pub id: u8, pub x: f64, pub z: f64 }
pub fn loot(points: &[[f64; 2]], seed: u32) -> Vec<Lies> {
    let mut d = Dice(seed ^ 0x100f);
    let all: f64 = LOOT.iter().map(|l| l.1).sum();
    let mut items = Vec::new();
    for [x, z] in points {
        if d.roll() < 0.12 { continue; }
        for i in 0..if d.roll() < 0.45 { 2 } else { 1 } {
            let mut r = d.roll() * all;
            let id = LOOT.iter().find(|l| { r -= l.1; r <= 0.0 }).map_or(3, |l| l.0);
            let a = d.roll() * std::f64::consts::TAU;
            let k = 0.9 * i as f64;
            items.push(Lies { id, x: x + a.cos() * k, z: z + a.sin() * k });
            if (3..=14).contains(&id) { items.push(Lies { id: AMMO, x: x + (a + 2.0).cos() * 0.8, z: z + (a + 2.0).sin() * 0.8 }); }
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::Area;
    fn say(from: u8, what: u8, n: i32) -> Said { Said { from, what, n, at: [1.0, 0.0, 1.0] } }
    fn game(n: u8, squad: u8) -> Last { Last::new(&(0..n).map(|i| Member { id: i, team: i / squad, ..Member::default() }).collect::<Vec<_>>()) }

    #[test]
    fn a_mate_helps_up_and_the_last_squad_wins() {
        let mut s = game(4, 2);
        s.step(33.0);
        let shot = |by| Fall { by, weapon: 9, head: false }.word();
        assert!(s.act(&say(0, DEAD, shot(2)), 40.0) && s.man(0).unwrap().down > 0.0 && s.man(2).unwrap().kills == 1);
        assert!(!s.act(&say(2, RAISED, 0), 41.0) && s.act(&say(1, RAISED, 0), 41.0) && s.man(0).unwrap().alive);
        s.act(&say(0, DEAD, shot(2)), 50.0);
        assert!(!s.act(&say(1, RAISED, 0), 96.0));
        assert!(!s.act(&say(1, HURT, 3 | 60 << 8), 96.0));
        s.act(&say(1, DEAD, shot(2)), 97.0);
        assert!(s.step(97.1) && s.stage == Stage::Over && s.winner == 1);
        assert!(s.step(102.0) && s.stage == Stage::End);
        let r = s.rows();
        assert_eq!((r[0].id, r[0].pay, r[3].pay), (2, 25000 + 4500, 12000));
    }
    #[test]
    fn the_zone_closes_inside_itself() {
        for seed in 0..50 {
            let z = Zone::new(Circle { x: 10.0, z: -20.0, r: 420.0 }, seed, 0.6);
            let mut old = z.at(0.0).is;
            for i in 0..700 { let n = z.at(i as f64); assert!(n.is.r <= old.r + 1e-9 && (n.next.x - n.is.x).hypot(n.next.z - n.is.z) <= n.is.r - n.next.r + 1e-6 || n.is.r < 1.0, "{seed} {i}"); old = n.is; }
            assert_eq!(z.at(3000.0).is.r, 0.0);
        }
    }
    #[test]
    fn things_are_the_same_for_all_and_fit() {
        for n in 0..2 {
            let a = Area::new(n);
            for seed in [1, 77, 123456] {
                let l = loot(&a.loot, seed);
                assert_eq!(l, loot(&a.loot, seed));
                assert!(l.len() > 200 && l.len() < 1000, "{}", l.len());
                let mut s = game(16, 4);
                for i in 0..l.len() as i32 { assert!(s.act(&say(3, TAKE, i), 40.0) && !s.act(&say(4, TAKE, i), 40.0)); }
                for _ in 0..60 { s.act(&say(3, DROP, Drops::word(9, 30, 90)), 40.0); }
                let v = s.write();
                assert!(v.len() <= crate::games::MOST_DATA, "{}", v.len());
                let r = Last::read(&v).unwrap();
                assert!((0..l.len()).all(|i| r.taken(i)) && r.gave == s.gave && r.men == s.men);
            }
        }
    }
}
