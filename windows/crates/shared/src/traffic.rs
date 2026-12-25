//! Street traffic that drives itself, by the rules of `traffic/traffic.js` of the browser game: vehicles exist only near the player, appear out of sight, follow
//! lanes, keep their distance, obey lights and right of way, brake for people and cars and go round what stands in the way. Here they run on rails: the front
//! axle follows the lane, the rear one is pulled along. When one is hit, the game gives it real physics and calls `rejoin` once it can drive on.

use crate::lanes::{Dice, Lane, Network, Phase, Spot, Way, angle, smooth, wrap};
use crate::lanes::Park;
use crate::minds::gyms::{Lesson, Sight, Skill, pedal, see_road};
use crate::minds::net::forward;
use crate::physics::{CARS, World};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

/// How much of the traffic a road of each rank gets
const BUSY: [f64; 7] = [0.0, 0.0, 0.3, 1.3, 2.2, 3.0, 3.2];
/// Spacing of the points a driver looks at along the path
const STEP: f64 = 2.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who { /// a vehicle of this traffic
    Driver(u32), Other(u64) }

/// Something that drivers must not run into
#[derive(Clone, Copy, Debug)]
pub struct Solid { pub who: Who, slot: usize, pub place: [f64; 3], sin: f64, cos: f64, /// half length and half width
    half: f64, r: f64, speed: [f64; 2], pub car: bool, /// will not move on by itself
    still: bool, stalled: bool, /// somebody at the kerb who wants to get across
    asks: bool }
impl Solid {
    /// `mid`: how far the middle of the body is ahead of the place
    pub fn car(who: Who, [x, y, z]: [f64; 3], heading: f64, [w, l, mid]: [f64; 3], speed: [f64; 2]) -> Solid {
        let (sin, cos) = heading.sin_cos();
        Solid { who, slot: usize::MAX, place: [x + sin * mid, y, z + cos * mid], sin, cos, half: l / 2.0, r: w / 2.0, speed, car: true, still: true, stalled: false, asks: false }
    }
    pub fn person(who: Who, place: [f64; 3], heading: f64, speed: f64) -> Solid {
        let (sin, cos) = heading.sin_cos();
        Solid { who, slot: usize::MAX, place, sin, cos, half: 0.3, r: 0.3, speed: [sin * speed, cos * speed], car: false, still: true, stalled: false, asks: false }
    }
    /// Somebody of another player's traffic is at the wheel: it will move on by itself
    pub fn driven(self) -> Solid { Solid { still: false, ..self } }
    pub fn waiting(self) -> Solid { Solid { asks: true, ..self } }
    /// The body as a row of circles
    fn circles(&self) -> impl Iterator<Item = [f64; 2]> + '_ {
        let n = if self.car { ((self.half / self.r).round() as usize).max(1) } else { 2 };
        (0..n).map(move |i| {
            let d = if !self.car { if i == 0 { 0.0 } else { (self.speed[0].hypot(self.speed[1]) * 0.8).min(2.4) } } else if n > 1 { -self.half + self.r + 2.0 * (self.half - self.r) * i as f64 / (n - 1) as f64 } else { 0.0 };
            [self.place[0] + self.sin * d, self.place[2] + self.cos * d]
        })
    }
}

#[derive(Clone, Copy, Debug)]
struct Lead { gap: f64, speed: f64, solid: Solid }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Hold { #[default] None, Red, Yield, Bus }
/// Sideways offset from the path: a smooth move, optionally held and undone
#[derive(Clone, Copy, Debug)]
struct Side { from: f64, to: f64, len: f64, hold: Option<f64>, done: f64 }
impl Default for Side { fn default() -> Self { Side { from: 0.0, to: 0.0, len: 1.0, hold: None, done: 0.0 } } }
impl Side {
    fn at(&self, d: f64) -> f64 {
        let x = self.done + d;
        match self.hold { Some(h) if x > h => self.to * (1.0 - smooth((x - h) / self.len)), _ => self.from + (self.to - self.from) * smooth(x / self.len) }
    }
}

/// Character and mood of whoever drives, each from 0 to 1 (minds/folk.rs)
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Temper { pub hurry: f32, pub care: f32, pub kind: f32, pub fear: f32, pub anger: f32 }

#[derive(Default, Debug)]
pub struct Driver {
    pub id: u32, pub kind: u8, pub speed: f64, pub accel: f64,
    path: VecDeque<Way>, s: f64, next: Option<(usize, i8, f64)>, end: bool, side: Side,
    /// x, z, height of the two axles
    pub front: [f64; 3], pub rear: [f64; 3], pub heading: f64, /// how fast it turns
    pub spin: f64, /// of the front wheels
    pub wheel: f64,
    length: f64, width: f64, base: f64, mid: f64, nose: f64, bus: bool, big: bool,
    temper: f64, pull: f64, headway: f64,
    ahead: Vec<[f64; 2]>, think: f64, lead: Option<Lead>, stop: f64, pub hold: Hold, wait: f64, pub stuck: f64, limit: f64, ignore: Option<Who>, ignore_t: f64, honk_t: f64, dwell: f64, served: Option<(usize, bool, i64)>,
    /// -1 left, 1 right
    pub blink: i8, blink_t: f64, aside: bool, alarm: f64,
    /// Sounds the horn for so many seconds
    pub honk: f64,
    /// False while its body is loose
    pub rails: bool, pub stalled: bool, pub seen: bool, pub far: f64, pub gone: bool, lost: u8,
    /// Without one everybody drives by the same rules
    pub mind: Option<Temper>, /// seconds of fear for their life: away from here, as fast as the bends allow
    pub panic: f64, /// had to be saved from a crash by the hard rules: something to practise
    pub mistake: Option<Lesson>, foot: f64, foot_t: f64, timid: f64, brace: f64, counted: bool, let_t: f64, lets: bool,
}
impl Driver {
    pub fn place(&self) -> [f64; 3] { [(self.front[0] + self.rear[0]) / 2.0, (self.front[2] + self.rear[2]) / 2.0, (self.front[1] + self.rear[1]) / 2.0] }
    /// Uphill is positive
    pub fn slope(&self) -> f64 { (self.front[2] - self.rear[2]).atan2(self.base) }
    /// Stays where it is for at least so many seconds, whatever the lights say
    pub fn wait(&mut self, seconds: f64) { self.dwell = self.dwell.max(seconds); }
    /// The next one on the way, metres to it, and its speed
    pub fn ahead_of(&self) -> Option<(Who, f64, f64)> { self.lead.map(|l| (l.solid.who, l.gap, l.speed)) }
    pub fn limit(&self) -> f64 { self.limit }
    /// Waits here for a reason: a light, somebody who goes first, a bus stop
    pub fn held(&self) -> bool { self.hold != Hold::None || self.dwell > 0.0 || self.end }
    pub fn braking(&self) -> bool { self.rails && !self.stalled && (self.accel < -0.7 || self.speed < 0.25) }
    pub fn lane(&self) -> Option<&Arc<Lane>> { self.path.front().and_then(Way::lane) }
    /// Where the game's physics has moved a loose one
    pub fn moved(&mut self, [x, y, z]: [f64; 3], heading: f64, speed: f64) {
        let (s, k, h) = (heading.sin(), heading.cos(), self.base / 2.0);
        (self.heading, self.speed) = (heading, speed);
        (self.front, self.rear) = ([x + s * h, z + k * h, y], [x - s * h, z - k * h, y]);
    }
    fn solid(&self, slot: usize) -> Solid {
        let (s, k) = self.heading.sin_cos();
        let mut o = Solid::car(Who::Driver(self.id), self.place(), self.heading, [self.width, self.length, self.mid], [s * self.speed, k * self.speed]);
        (o.slot, o.still, o.stalled) = (slot, self.stalled || !self.rails || self.dwell > 0.0, self.stalled);
        o
    }
    fn swerve(&mut self, from: f64, to: f64, len: f64, hold: Option<f64>) { self.side = Side { from, to, len, hold, done: 0.0 }; }
    fn path_at(&self, d: f64) -> Spot {
        let (mut s, mut i) = (self.s + d, 0);
        while i + 1 < self.path.len() && s > self.path[i].line().length { s -= self.path[i].line().length; i += 1; }
        let mut o = self.path[i].line().at(s);
        let k = self.side.at(d);
        if k != 0.0 { o.x -= o.dz * k; o.z += o.dx * k; }
        o
    }
    fn look(&self, far: f64) -> Vec<[f64; 2]> { (0..=(far / STEP).ceil() as usize).map(|i| { let o = self.path_at(i as f64 * STEP); [o.x, o.z] }).collect() }
    fn signal(&mut self, way: i8, t: f64) { (self.blink, self.blink_t) = (way, t); }
    /// Braking and pulling away behind something
    fn follow(&self, gap: f64, speed: f64, least: f64, time: f64) -> f64 {
        let want = least + (self.speed * time + self.speed * (self.speed - speed) / (2.0 * (self.pull * 2.4).sqrt())).max(0.0);
        self.pull * (1.0 - (want / gap.max(0.05)).powi(2))
    }
}

/// What the traffic must know from the game in every step
pub struct Around<'a> {
    pub centre: [f64; 2], pub city: &'a dyn World, /// how many vehicles there may be, and how far they reach
    pub count: usize, pub reach: f64,
    /// Everything else that stands or moves in the street
    pub others: &'a [Solid], /// x, z, heading of vehicles with a siren on
    pub sirens: &'a [[f64; 3]],
    /// Whether a kind of vehicle can be shown yet
    pub ready: &'a dyn Fn(usize) -> bool, /// whether the camera sees a ball
    pub sees: &'a dyn Fn([f64; 3], f64) -> bool, /// whether this game looks after that place, and not that of a closer player
    pub mine: &'a dyn Fn(f64, f64) -> bool,
}

pub struct Traffic { pub net: Network, pub drivers: Vec<Driver>, pub clock: f64, dice: Dice, ids: u32, near: Vec<(usize, f64)>, sum: f64, near_t: f64, spawn_t: f64, fresh: f64, centre: [f64; 2], solids: Vec<Solid>, /// the trained foot on the pedals
    pub brain: Option<Arc<Vec<f32>>>, /// streets where drivers were stuck or hit not long ago, by their number: whoever can, goes another way
    pub trouble: HashMap<u32, f64> }

fn lane_for(from: &Lane, n: usize, ang: f64, bus: bool, dice: &mut Dice) -> usize {
    if bus || ang > 0.6 && ang.abs() < 2.4 { n - 1 } else if ang < -0.6 { 0 } else if from.n == 1 { dice.below(n) } else { (from.i as f64 / (from.n - 1) as f64 * (n - 1) as f64).round() as usize }
}
/// The lane a turn has to be made from
fn need(l: &Lane, ang: f64) -> Option<usize> { if ang > 0.6 { Some(l.n - 1) } else if ang < -0.6 { Some(0) } else { None } }

impl Traffic {
    pub fn new(net: Network, seed: u32) -> Traffic { Traffic { net, drivers: Vec::new(), clock: 0.0, dice: Dice::new(seed), ids: 0, near: Vec::new(), sum: 0.0, near_t: 0.0, spawn_t: 0.0, fresh: 0.0, centre: [1e9; 2], solids: Vec::new(), brain: None, trouble: HashMap::new() } }
    pub fn clear(&mut self) { self.drivers.clear(); self.fresh = 0.0; self.near_t = 0.0; }
    pub fn find(&mut self, id: u32) -> Option<&mut Driver> { self.drivers.iter_mut().find(|d| d.id == id) }
    pub fn roll(&mut self) -> f64 { self.dice.roll() }

    // ---------- the path: lane, turn, lane, turn ...
    fn choose(&mut self, v: &Driver, l: &Lane) -> Option<(usize, i8, f64)> {
        let o = self.net.options(l);
        let w: Vec<f64> = o.iter().map(|&(e, _, a)| {
            let rank = self.net.edges[e].rank;
            let mut k = BUSY[rank as usize] * if a.abs() < 0.5 { 2.4 } else if a.abs() > 2.4 { 1e-5 } else if a > 0.0 { 1.0 } else { 0.7 };
            if let Some(want) = need(l, a) && want != l.i && l.line.length < 40.0 + 30.0 * want.abs_diff(l.i) as f64 { k *= 0.03; }
            if v.big && rank < 3 { k *= 1e-4; }
            k / (1.0 + 1.5 * self.trouble.get(&self.net.edges[e].id).copied().unwrap_or(0.0)).min(10.0)
        }).collect();
        let mut r = self.dice.roll() * w.iter().sum::<f64>();
        o.iter().zip(&w).find(|(_, w)| { r -= **w; r <= 0.0 }).map(|(o, _)| *o).or(o.last().copied())
    }
    fn extend(&mut self, v: &mut Driver) {
        let mut ahead = v.path.iter().map(|p| p.line().length).sum::<f64>() - v.s;
        v.end = false;
        while ahead < 100.0 && v.path.len() < 14 {
            let l = match v.path.back() { Some(Way::Lane(l)) => l.clone(), Some(Way::Turn(t)) => { let n = t.next.clone(); ahead += n.line.length; v.path.push_back(Way::Lane(n)); continue; } None => return };
            let one = v.path.len() == 1;
            let Some(n) = v.next.filter(|_| one).or_else(|| self.choose(v, &l)) else { v.end = true; return };
            if one { v.next = Some(n); }
            let i = lane_for(&l, self.net.edges[n.0].span.n, n.2, v.bus, &mut self.dice);
            let b = self.net.lane(n.0, n.1, i);
            let t = self.net.turn(&l, &b, need(&l, n.2));
            ahead += t.line.length + b.line.length;
            v.path.push_back(Way::Turn(t));
            v.path.push_back(Way::Lane(b));
        }
    }

    // ---------- coming and going
    fn make(&mut self, kind: usize, l: Arc<Lane>, s: f64, speed: f64) -> Driver {
        let e = &CARS[kind];
        let (c, t) = (&e.spec, e.street.as_ref());
        let (bus, big) = t.map_or((false, false), |t| (t.bus, t.bus || t.big));
        self.ids += 1;
        let d = &mut self.dice;
        let mut v = Driver { id: self.ids, kind: kind as u8, speed, s, length: c.length, width: c.width, base: c.wheelbase, mid: c.body_centre, nose: c.length / 2.0 + c.body_centre - c.wheelbase / 2.0, bus, big,
            temper: if big { d.between(0.72, 0.86) } else { d.between(0.8, 1.12) }, pull: if big { 1.1 } else { d.between(1.5, 2.3) }, headway: if big { 1.7 } else { d.between(1.0, 1.6) },
            think: d.roll() * 0.1, stop: 1e9, limit: 99.0, honk_t: d.between(2.5, 5.0), rails: true, far: 99.0, ..Default::default() };
        v.path.push_back(Way::Lane(l));
        self.extend(&mut v);
        let o = v.path_at(0.0);
        v.front = [o.x, o.z, o.h];
        v.rear = [o.x - o.dx * v.base, o.z - o.dz * v.base, o.h];
        v.heading = o.dx.atan2(o.dz);
        v
    }
    fn pick(&mut self, a: &Around, rank: u8) -> Option<usize> {
        let mut had = vec![0; CARS.len()];
        for v in &self.drivers { had[v.kind as usize] += 1; }
        let buses = self.drivers.iter().filter(|v| v.bus).count();
        // of the groups only so many types take part at a time in the browser; the same shares here, but any type may come
        let crowd = |g: &str| CARS.iter().filter(|c| c.street.as_ref().is_some_and(|s| s.group == g && !s.core)).count().max(1) as f64;
        let part = [("car", 5.0 / crowd("car")), ("super", 3.0 / crowd("super")), ("work", 2.0 / crowd("work"))];
        let list: Vec<(usize, f64)> = CARS.iter().enumerate().filter_map(|(k, c)| {
            let t = c.street.as_ref()?;
            if t.bus && (rank < 4 || buses >= (a.count / 9).max(1)) || t.big && rank < 3 || t.most > 0 && had[k] >= t.most { return None; }
            let w = t.share * if t.core { 1.0 } else { part.iter().find(|p| p.0 == t.group).map_or(0.2, |p| p.1) * if had[k] == 0 { 2.5 } else { 1.0 } };
            Some((k, w))
        }).collect();
        for _ in 0..4 { // a kind whose model is still being read comes the next time
            let mut r = self.dice.roll() * list.iter().map(|l| l.1).sum::<f64>();
            let k = list.iter().find(|l| { r -= l.1; r <= 0.0 })?.0;
            if (a.ready)(k) { return Some(k); }
        }
        None
    }
    fn spawn(&mut self, a: &Around, first: bool) -> bool {
        for _ in 0..8 {
            let mut r = self.dice.roll() * self.sum;
            let Some(e) = self.near.iter().find(|q| { r -= q.1; r <= 0.0 }).or(self.near.first()).map(|q| q.0) else { return false };
            let one = self.net.edges[e].one_way;
            let mut dir = if one || self.dice.roll() < 0.5 { 1 } else { -1 };
            let i = self.dice.below(self.net.edges[e].span.n);
            let mut l = self.net.lane(e, dir, i);
            if l.line.length < 14.0 { continue; }
            let mut s = self.dice.between(7.0, l.line.length - 3.0);
            let mut o = l.line.at(s);
            let away = |o: &Spot| [o.x - a.centre[0], o.z - a.centre[1]];
            let [x, z] = away(&o);
            let d = x.hypot(z);
            if d > a.reach || d < if first { 28.0 } else { 55.0 } || !(a.mine)(o.x, o.z) { continue; }
            // most come towards the player
            if !one && !first && x * o.dx + z * o.dz > 0.0 && self.dice.roll() < 0.6 { dir = -dir; l = self.net.lane(e, dir, 0); s = s.min(l.line.length - 3.0); o = l.line.at(s); }
            if !first && d < a.reach * 0.82 && (a.sees)([o.x, o.h + 1.0, o.z], 7.0) { continue; } // never pops up in view
            let Some(kind) = self.pick(a, l.rank) else { return false };
            let length = CARS[kind].spec.length;
            if self.solids.iter().any(|q| (q.place[0] - o.x).hypot(q.place[2] - o.z) < q.half + length / 2.0 + if first { 5.0 } else { 12.0 }) { continue; }
            if CARS[kind].street.as_ref().is_some_and(|t| t.bus) { l = self.net.lane(e, dir, l.n - 1); s = s.min(l.line.length - 3.0); }
            let mut speed = l.speed * if first { 0.5 } else { 0.75 };
            if let Some(q) = l.stops.iter().find(|q| q.s > s && q.light.phase(self.clock, q.group) != Phase::Green) { speed = speed.min((4.0 * (q.s - s - length).max(0.0)).sqrt()); }
            let v = self.make(kind, l, s, speed);
            self.solids.push(v.solid(self.drivers.len()));
            self.drivers.push(v);
            return true;
        }
        false
    }

    // ---------- what drivers see
    /// The nearest thing on the path
    fn scan(&self, v: &Driver, way: &[[f64; 2]], extra: f64) -> Option<Lead> {
        let (n, half) = (way.len() - 1, v.width / 2.0);
        let far = n as f64 * STEP + 8.0;
        let y = (v.front[2] + v.rear[2]) / 2.0;
        let mut best: Option<Lead> = None;
        for o in &self.solids {
            if o.who == Who::Driver(v.id) || (o.place[1] - y).abs() > 2.5 || v.ignore_t > 0.0 && v.ignore == Some(o.who) { continue; }
            if (o.place[0] - v.front[0]).powi(2) + (o.place[2] - v.front[1]).powi(2) > (o.half + far).powi(2) { continue; }
            let wide = half + o.r + if o.car { 0.22 } else { 0.4 } + extra;
            for [x, z] in o.circles() { for i in 0..n {
                let [ax, az] = way[i];
                let (dx, dz) = ((way[i + 1][0] - ax) / STEP, (way[i + 1][1] - az) / STEP);
                let (px, pz) = (x - ax, z - az);
                let along = px * dx + pz * dz;
                if along < if i > 0 { 0.0 } else { -0.6 } || along > STEP + if i == n - 1 { o.r } else { 0.05 } || (px * dz - pz * dx).abs() > wide { continue; }
                let gap = i as f64 * STEP + along - o.r - v.nose;
                if best.is_none_or(|b| gap < b.gap) { best = Some(Lead { gap, speed: o.speed[0] * dx + o.speed[1] * dz, solid: *o }); }
                break;
            } }
        }
        best
    }
    /// Is there room beside us, seen from the front axle
    fn free(&self, v: &Driver, [dx, dz]: [f64; 2], shift: f64) -> bool {
        self.solids.iter().filter(|o| o.car && o.who != Who::Driver(v.id)).all(|o| {
            let (px, pz) = (o.place[0] - v.front[0], o.place[2] - v.front[1]);
            let (along, side, speed, l) = (px * dx + pz * dz + v.base / 2.0, dx * pz - dz * px - shift, o.speed[0] * dx + o.speed[1] * dz, v.length / 2.0 + o.half + 1.5);
            side.abs() > v.width / 2.0 + o.r + 0.5 || along <= -l - (speed - v.speed).max(0.0) * 3.0 || along >= l + (v.speed - speed).max(0.0) * 2.0
        })
    }
    fn change_lane(&mut self, v: &mut Driver, i: usize) -> bool {
        let Some(l) = v.lane().cloned() else { return false };
        if i == l.i || i >= l.n || l.line.length - v.s < 14.0 + v.speed * 1.6 || v.side.at(0.0).abs() > 0.4 { return false; }
        let b = self.net.lane(l.edge, l.dir, i);
        let (s, side, _) = b.line.project(v.front[0], v.front[1]);
        let o = b.line.at(s);
        if s < 1.0 || s > b.line.length - 8.0 || !self.free(v, [o.dx, o.dz], -side) { return false; }
        v.path.clear();
        v.path.push_back(Way::Lane(b));
        v.s = s;
        v.swerve(side, 0.0, (v.speed * 2.6).clamp(10.0, 40.0), None);
        v.signal(if i > l.i { 1 } else { -1 }, 2.5);
        self.extend(v);
        true
    }
    /// Passes something that stands in the way, if nobody comes
    fn go_round(&mut self, a: &Around, v: &mut Driver, o: &Solid) -> bool {
        let Some(l) = v.lane().cloned() else { return false };
        if l.i > 0 && self.change_lane(v, l.i - 1) || self.change_lane(v, l.i + 1) { return true; }
        let (keep, reach) = (v.side, if l.one_way || l.rank >= 4 { 0.0 } else { l.width / 2.0 });
        let q = l.line.at(v.s);
        let (px, pz) = (o.place[0] - v.front[0], o.place[2] - v.front[1]);
        let (side, along, clear) = (q.dx * pz - q.dz * px, px * q.dx + pz * q.dz, v.width / 2.0 + o.r + 0.75);
        for to in [side - clear, side + clear] {
            if to.abs() > (reach + 1.2).max(2.2) + o.r { continue; }
            let hold = along + o.half + v.base + v.length * 0.35;
            if l.line.length - v.s < hold - 4.0 { continue; }
            v.swerve(keep.at(0.0), to, (along - o.half - v.nose + 2.5).clamp(4.5, 9.0), Some(hold));
            let way = v.look((hold + 8.0).min(34.0));
            let hit = self.scan(v, &way, 0.02);
            let coming = to < 0.0 && self.solids.iter().any(|w| {
                let (x, z) = (w.place[0] - v.front[0], w.place[2] - v.front[1]);
                w.car && w.who != o.who && w.who != Who::Driver(v.id) && w.speed[0] * q.dx + w.speed[1] * q.dz < -1.0 && x * q.dx + z * q.dz > 0.0 && x.hypot(z) < 55.0
            });
            let y = v.place()[1];
            if hit.is_none_or(|h| h.gap > 14.0) && !coming && !way.iter().step_by(2).any(|p| a.city.collide(p[0], p[1], v.width / 2.0, y).is_some()) { return true; }
            v.side = keep;
        }
        false
    }

    // ---------- right of way
    /// Whether somebody goes first over the junction that `v` is about to enter `far` metres ahead
    fn must_yield(&self, v: &Driver, t: &Arc<crate::lanes::Turn>, far: f64) -> bool {
        let left = |a: f64| a < -0.5;
        let way = &v.ahead;
        let (i0, i1) = (((far / STEP).floor().max(0.0)) as usize, (((far + t.line.length + 5.0) / STEP).ceil() as usize).min(way.len() - 1));
        let (lit, m) = (t.from.stops.iter().any(|q| q.end), t.from.line.way(true));
        let gap = if v.wait > 6.0 { 1.2 } else { 2.6 };
        for o in &self.solids {
            if !o.car || o.who == Who::Driver(v.id) || (o.place[0] - v.front[0]).hypot(o.place[2] - v.front[1]) > 65.0 { continue; }
            let sp = o.speed[0].hypot(o.speed[1]);
            let mut inside = false;
            let line: Vec<[f64; 2]>;
            let b: &[[f64; 2]] = match self.drivers.get(o.slot).filter(|u| u.rails && !u.stalled && !u.path.is_empty()) {
                Some(u) => {
                    let first = &u.path[0];
                    if u.ignore == Some(Who::Driver(v.id)) && u.ignore_t > 0.0 || matches!(first, Way::Lane(l) if Arc::ptr_eq(l, &t.from)) || matches!(first, Way::Turn(q) if Arc::ptr_eq(&q.from, &t.from)) { continue; }
                    inside = matches!(first, Way::Turn(q) if q.junction);
                    let Some(ut) = (if inside { first.turn() } else { u.path.get(1).and_then(Way::turn) }) else { continue };
                    if !inside {
                        let Some(ul) = first.lane() else { continue };
                        if u.dwell > 0.0 || u.hold == Hold::Red || ul.stops.iter().find(|q| q.end).is_some_and(|q| q.light.phase(self.clock, q.group) != Phase::Green) || u.hold != Hold::None && u.speed < 0.4 && v.wait > 1.5 { continue; }
                        let w = ul.line.way(true);
                        let wins = if !lit && ul.rank != t.from.rank { ul.rank > t.from.rank } else if left(t.angle) != left(ut.angle) { left(t.angle) } else { w[0] * m[1] - w[1] * m[0] > 0.35 }; // from the right
                        if !wins || v.wait > 15.0 { continue; }
                    } else if sp < 0.4 && v.wait > 5.0 { continue; }
                    &u.ahead
                }
                None => {
                    if sp < 2.0 { continue; }
                    line = (0..14).map(|k| [o.place[0] + o.speed[0] / sp * k as f64 * STEP, o.place[2] + o.speed[1] / sp * k as f64 * STEP]).collect();
                    &line
                }
            };
            let w = (v.width + o.r * 2.0) / 2.0 + 0.5;
            let meet = way[i0.min(way.len())..].iter().take((i1 + 1).saturating_sub(i0)).enumerate().find_map(|(i, p)| b.iter().position(|q| (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) <= w * w).map(|k| (i + i0, k)));
            if let Some((i, k)) = meet {
                let mine = i as f64 * STEP / v.speed.max(4.0);
                let theirs = (k as f64 * STEP - 2.0).max(0.0) / sp.max(if inside { 2.5 } else { 3.0 });
                if theirs < mine + gap && theirs > mine - 2.2 - o.half * 2.0 / sp.max(3.0) { return true; }
            }
        }
        false
    }

    /// Two whose ways come together, side by side in a bend or on a junction: the one with the longer way lets the other in, as one joins a queue.
    /// The place of the one ahead, or (second) how far to go before a way that is crossed
    fn blend(&self, v: &Driver) -> (Option<Lead>, Option<f64>) {
        let (mut lead, mut stop): (Option<Lead>, Option<f64>) = (None, None);
        let bends = |u: &Driver| u.path[0].turn().is_some() || u.path[0].line().length - u.s < 28.0;
        for (o, u) in self.solids.iter().filter_map(|o| Some((o, self.drivers.get(o.slot)?))) {
            if u.id == 0 || u.id == v.id || !u.rails || u.stalled || u.path.is_empty() || u.ahead.is_empty() || (o.place[0] - v.front[0]).hypot(o.place[2] - v.front[1]) > 45.0 || !bends(u) && !bends(v) || (o.place[1] - v.front[2]).abs() > 2.5 { continue; }
            let w = (v.width + u.width) / 2.0 + 0.3;
            let Some((i, k)) = v.ahead.iter().take(16).enumerate().find_map(|(i, p)| u.ahead.iter().take(16).position(|q| (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) < w * w).map(|k| (i, k))) else { continue };
            // only the way to the place where they meet counts, and what is left of the body behind the axle
            let (mine, theirs) = (i as f64 * STEP - v.nose, k as f64 * STEP - u.nose);
            if u.stop < 1e8 && u.stop < theirs - 1.0 || mine < theirs || mine == theirs && v.id < u.id { continue; }
            let way = |a: &[[f64; 2]], i: usize| { let i = i.min(a.len() - 2); [a[i + 1][0] - a[i][0], a[i + 1][1] - a[i][1]] };
            let across = angle(way(&v.ahead, i), way(&u.ahead, k)).abs();
            if across < 0.8 {
                let gap = i as f64 * STEP - v.nose - k as f64 * STEP - (u.length - u.nose);
                if lead.is_none_or(|l| gap < l.gap) { lead = Some(Lead { gap: gap.max(0.6), speed: u.speed, solid: *o }); }
            } else if v.wait < 8.0 && theirs / u.speed.max(2.0) < mine / v.speed.max(2.0) + 1.5 && mine > 0.5 { stop = Some(stop.unwrap_or(1e9).min((mine - 1.6).max(0.0))); }
        }
        (lead, stop)
    }

    // ---------- a driver decides, about ten times a second
    fn think(&mut self, a: &Around, v: &mut Driver, dt: f64) {
        self.extend(v);
        let far = (v.speed * v.speed / 4.4 + v.speed * 1.6 + 14.0).clamp(18.0, 92.0);
        v.ahead = v.look(far);
        v.lead = self.scan(v, &v.ahead, 0.0);
        (v.stop, v.hold) = (1e9, Hold::None);
        v.ignore_t -= dt;
        v.blink_t = (v.blink_t - dt).max(0.0);
        if v.blink_t == 0.0 { v.blink = 0; }
        // the speed that the road allows, looking ahead to bends
        let slow = if v.big { 0.8 } else { 1.0 };
        let temper = v.temper * if v.panic <= 0.0 { 1.0 } else if v.big { 1.1 } else { 1.45 };
        let mut lim = temper * match &v.path[0] { Way::Lane(l) => l.speed, Way::Turn(t) => t.from.speed.min(t.next.speed) };
        let mut base = -v.s;
        for p in &v.path {
            if base > far { break; }
            if let Way::Lane(l) = p && base > 0.0 { lim = lim.min(((l.speed * temper).powi(2) + 3.4 * base).sqrt()); }
            for (cap, s) in p.line().cap.iter().zip(&p.line().s) {
                let d = base + s;
                if *cap > 40.0 || d < -1.5 { continue; }
                if d > far { break; }
                lim = lim.min(((cap * slow).max(2.6).powi(2) + 3.4 * (d - 1.0).max(0.0)).sqrt());
            }
            base += p.line().length;
        }
        v.limit = lim;
        let (lead, stop) = self.blend(v);
        if let Some(l) = lead && v.lead.is_none_or(|b| l.gap < b.gap) { v.lead = Some(l); }
        // lights, junctions, bus stops
        let mut d = -v.s;
        let inside = v.path[0].turn().cloned();
        for i in 0..v.path.len() {
            if d >= far { break; }
            let p = v.path[i].clone();
            match &p {
                Way::Lane(l) => {
                    for q in &l.stops {
                        let g = d + q.s - v.nose - 0.4;
                        if g < -1.2 || g > far { continue; }
                        let red = match q.light.phase(self.clock, q.group) { Phase::Red => true, Phase::Yellow => g > 0.0 && v.speed * v.speed / (2.0 * g.max(0.1)) < 3.2, Phase::Green => false };
                        if red && g < v.stop { (v.stop, v.hold) = (g, Hold::Red); }
                    }
                    if v.bus && v.dwell <= 0.0 { for s in &l.bus {
                        let (g, key) = (d + s - v.nose, (l.edge, l.dir > 0, *s as i64));
                        if v.served == Some(key) || !(-3.0..=60.0).contains(&g) { continue; }
                        if g < 1.5 && v.speed < 0.4 { v.dwell = self.dice.between(6.0, 11.0); v.served = Some(key); } else if g < v.stop { (v.stop, v.hold) = (g.max(0.05), Hold::Bus); }
                        if g < 45.0 { v.signal(1, 0.5); }
                        break;
                    } }
                }
                Way::Turn(t) if i > 0 && t.junction && d < 34.0 => {
                    let g = d - v.nose - 0.5;
                    if g > -0.8 && g < v.stop {
                        // nobody enters a junction that they cannot leave
                        let full = v.wait < 18.0 && t.from.rank >= 3 && v.lead.is_some_and(|b| b.speed < 0.8 && b.gap > g + 1.0 && b.gap < g + t.line.length + v.length + 1.5);
                        if full || self.must_yield(v, t, d) { (v.stop, v.hold) = (g, Hold::Yield); }
                    }
                    if t.angle.abs() > 0.5 { v.signal(t.angle.signum() as i8, 0.5); }
                    break;
                }
                _ => {}
            }
            d += p.line().length;
        }
        if let Some(s) = stop && s < v.stop { (v.stop, v.hold) = (s, Hold::Yield); }
        if let Some(s) = self.lets_cross(v) && s < v.stop { (v.stop, v.hold) = (s, Hold::Yield); }
        if let Some(t) = &inside && t.angle.abs() > 0.5 { v.signal(t.angle.signum() as i8, 0.5); }
        v.wait = if v.hold == Hold::Yield && v.speed < 0.6 { v.wait + dt } else if v.speed > 1.5 { 0.0 } else { v.wait };
        // lanes: get ready for the next turn, or pass somebody slow
        if let Some(l) = v.lane().cloned() && l.n > 1 {
            let rest = l.line.length - v.s;
            let want = if v.bus { Some(l.n - 1) } else { v.path.get(1).and_then(Way::turn).and_then(|t| t.want) };
            match want.filter(|w| *w != l.i) {
                Some(w) => if rest < 170.0 || v.bus { self.change_lane(v, if w > l.i { l.i + 1 } else { l.i - 1 }); }
                None => if !v.bus && v.hold != Hold::Red && rest > 90.0 && v.lead.is_some_and(|b| b.solid.car && b.gap < 22.0 && b.speed >= 0.0 && b.speed < v.limit * 0.55) && self.dice.roll() < 0.05 {
                    let to = if self.dice.roll() < 0.6 && l.i > 0 { l.i - 1 } else { l.i + 1 };
                    self.change_lane(v, to);
                }
            }
        }
        // a siren behind: to the right and slowly until it has passed
        let ([x, _, z], (s, k)) = (v.place(), v.heading.sin_cos());
        let siren = a.sirens.iter().any(|c| { let (dx, dz) = (c[0] - x, c[1] - z); let al = dx * s + dz * k; al < 6.0 && al > -75.0 && (dx * k - dz * s).abs() < 12.0 && (c[2] - v.heading).cos() > 0.6 });
        if siren && inside.is_none() && let Some(l) = v.lane().cloned() {
            if l.i + 1 < l.n { self.change_lane(v, l.i + 1); } else if !v.aside && v.side.at(0.0) < 0.3 && l.line.length - v.s > 25.0 { v.aside = true; let now = v.side.at(0.0); v.swerve(now, (l.width * 0.08 + 0.3).min(1.0), 9.0, Some(60.0)); }
            v.limit = v.limit.min(5.0);
            v.signal(1, 0.5);
        } else if !siren { v.aside = false; }
        // stuck behind something
        match v.lead.filter(|b| b.gap < 7.0 && v.speed < 0.6 && v.hold != Hold::Red && v.dwell <= 0.0) {
            Some(b) => {
                v.stuck += dt;
                if v.stuck > 12.0 && !v.counted {
                    v.counted = true;
                    // a queue before a red light is no trouble
                    let mut q = self.drivers.get(b.solid.slot);
                    for _ in 0..12 { match q.filter(|d| d.hold != Hold::Red).and_then(|d| d.lead).filter(|l| l.gap < 9.0) { Some(l) => q = self.drivers.get(l.solid.slot), None => break } }
                    if !q.is_some_and(|d| d.hold == Hold::Red) && let Some(l) = v.lane() { *self.trouble.entry(self.net.edges[l.edge].id).or_default() += 1.0; } }
                v.honk_t -= dt;
                let o = b.solid;
                let other = self.drivers.get(o.slot);
                if o.still {
                    if other.is_none() && v.honk_t < 0.0 { v.honk = self.dice.between(0.2, 0.55); v.honk_t = self.dice.between(3.0, 8.0); }
                    if v.stuck > if o.car { 2.2 } else { 5.0 } && self.dice.roll() < 0.25 { self.go_round(a, v, &o); }
                    if o.stalled && v.stuck > 40.0 && !v.seen { v.gone = true; }
                } else if other.is_some_and(|c| c.lead.is_some_and(|l| l.solid.who == Who::Driver(v.id)) && v.stuck > 2.0 && v.id < c.id || v.stuck > 12.0 && (c.heading - v.heading).cos() < 0.75) { (v.ignore, v.ignore_t, v.stuck) = (Some(o.who), 3.5, 0.0); }
            }
            None => { v.stuck = (v.stuck - dt * 2.0).max(0.0); if v.stuck == 0.0 { v.counted = false; } }
        }
        if v.stuck > 25.0 && !v.seen && v.far > 60.0 { v.gone = true; }
        // sudden danger: a short horn
        if let Some(b) = v.lead && b.solid.slot == usize::MAX && b.gap < v.speed * 0.7 && v.speed > 5.0 && b.speed < v.speed * 0.5 && self.clock > v.alarm { v.alarm = self.clock + 4.0; v.honk = 0.7; }
        if v.mind.is_some() { self.watch_out(a, v); if v.side.to > 0.8 && v.side.hold.is_some() { v.limit = v.limit.min(5.0); } }
    }

    /// A kind driver lets somebody cross who waits at the kerb, for a while
    fn lets_cross(&self, v: &mut Driver) -> Option<f64> {
        if v.mind.is_none_or(|m| m.kind + m.care * 0.5 < 0.75 || m.fear > 0.5) || v.panic > 0.0 || v.path[0].turn().is_some() { return None; }
        let (s, k) = v.heading.sin_cos();
        let wide = v.lane()?.width / 2.0 + 3.0;
        let far = self.solids.iter().filter(|o| o.asks && (o.place[1] - v.front[2]).abs() < 1.5).filter_map(|o| {
            let (dx, dz) = (o.place[0] - v.front[0], o.place[2] - v.front[1]);
            let (along, side) = (dx * s + dz * k, dx * k - dz * s);
            // near enough to matter, far enough to stop gently
            (along - v.nose > if v.lets { v.speed * v.speed / 10.0 } else { v.speed * v.speed / 5.0 + 1.0 } && along < 75.0 && side.abs() < wide).then_some(along - v.nose - 2.6)
        }).fold(f64::MAX, f64::min);
        v.lets = far < f64::MAX;
        if !v.lets { v.let_t = (v.let_t - 0.05).max(0.0); return None; }
        if v.speed < 0.6 { v.let_t += 0.1; }
        (v.let_t < 6.0).then_some(far.max(0.1))
    }

    /// A car that will hit this one within two seconds, although nobody is to blame here: horn, brakes, and to the right if there is room
    fn watch_out(&mut self, a: &Around, v: &mut Driver) {
        if v.path[0].line().length < 1.0 { return; }
        let spots = [v.nose - v.width / 2.0, -v.base / 2.0, v.nose - v.length + v.width / 2.0];
        let mut worst: Option<(f64, bool)> = None;
        for o in &self.solids {
            // those of the traffic keep to their lanes, here and in other games
            let sp = o.speed[0].hypot(o.speed[1]);
            if o.slot != usize::MAX || !o.car || !o.still || sp < 3.0 || (o.place[1] - v.front[2]).abs() > 2.0 { continue; }
            let (dx, dz) = (o.place[0] - v.front[0], o.place[2] - v.front[1]);
            if dx.hypot(dz) > 12.0 + (sp + v.speed) * 2.2 || dx * o.speed[0] + dz * o.speed[1] > 0.0 { continue; } // far, or going away
            let (s, k) = v.heading.sin_cos();
            let same = (o.speed[0] * s + o.speed[1] * k) / sp;
            if same > 0.8 { continue; } // goes our way: keeping the distance is enough
            let near = v.width / 2.0 + o.r + 0.1;
            let hit = (1..=11).map(|i| i as f64 * 0.2).find(|t| spots.iter().any(|q| { let p = v.path_at(v.speed * t + q); o.circles().any(|[x, z]| (x + o.speed[0] * t - p.x).powi(2) + (z + o.speed[1] * t - p.z).powi(2) < near * near) }));
            if let Some(t) = hit && worst.is_none_or(|w| t < w.0) { worst = Some((t, same < -0.6)); }
        }
        let Some((_, ahead)) = worst else { return };
        v.brace = if v.side.to > 0.8 && v.side.hold.is_some() { 0.0 } else { 0.5 }; // already on the way to the side
        if self.clock > v.alarm { v.alarm = self.clock + 3.0; v.honk = 0.9; }
        let Some(l) = v.lane().cloned() else { return };
        let now = v.side.at(0.0);
        if !ahead || v.big || v.speed < 2.5 || now > 0.6 || l.i + 1 != l.n || self.net.parking(l.edge, l.dir) != Park::None || l.line.length - v.s < 16.0 { return; }
        let keep = v.side;
        v.swerve(now, now + 1.5, (v.speed * 0.9).clamp(5.0, 12.0), Some(v.speed * 2.0 + 8.0));
        let way = v.look((v.speed * 2.0).max(10.0));
        let y = v.place()[1];
        if way.iter().any(|p| a.city.collide(p[0], p[1], v.width / 2.0, y).is_some()) || self.scan(v, &way, 0.0).is_some_and(|h| h.solid.speed[0].hypot(h.solid.speed[1]) < 1.0 && h.gap < v.speed * 1.5 + 4.0) { v.side = keep; } else { v.brace = 0.0; v.limit = v.limit.min(4.0); }
    }

    /// The trained foot. Red lights, right of way and stops stay with the rules; the last lines keep every car able to stop
    fn foot(&self, v: &mut Driver, rule: f64, dt: f64) -> f64 {
        let (Some(m), Some(brain)) = (v.mind, &self.brain) else { return rule };
        let lead = v.lead.map(|l| (l.gap, l.speed.max(0.0)));
        v.foot_t -= dt;
        if v.foot_t <= 0.0 {
            v.foot_t = 0.1;
            let x = see_road(&Sight { speed: v.speed as f32, limit: v.limit as f32, lead: lead.map(|(g, u)| (g as f32, u as f32)), accel: v.accel as f32, hurry: m.hurry, care: m.care, fear: m.fear, anger: m.anger });
            let mut o = [0.0];
            forward(brain, Skill::Driver.sizes(), &x, &mut o);
            v.foot = pedal(o[0], v.pull as f32) as f64;
        }
        let mut a = v.foot;
        if v.speed > v.limit * 1.12 { a = a.min((v.limit * 1.12 - v.speed) * 2.2); }
        if v.held() { a = a.min(rule); }
        // too timid to start: the ordinary rule helps
        if v.speed < 0.6 && rule > 0.2 && a < 0.2 { v.timid += dt; if v.timid > 1.2 { a = rule; } } else { v.timid = (v.timid - dt).max(0.0); }
        if let Some((g, u)) = lead {
            if v.speed > u {
                let need = (v.speed * v.speed - u * u) / (2.0 * (g - 1.0).max(0.1));
                if need > 4.2 {
                    a = a.min(-need * 1.15);
                    if v.foot > -need * 0.6 && v.speed > 5.0 && need > 5.5 { v.mistake = Some(Lesson::Driver { limit: v.limit as f32, speed: v.speed as f32, gap: g as f32, lead: u as f32 }); }
                }
            }
            if g < 0.6 { a = a.min(-4.0); }
        }
        if a.is_finite() { a } else { rule }
    }
    /// Somebody drove from one place to another: over a stop line at red?
    pub fn over_red(&mut self, from: [f64; 2], to: [f64; 2], heading: f64) -> bool {
        let Some((l, s, ..)) = self.net.nearest(to[0], to[1], heading, 5.0) else { return false };
        let was = l.line.project(from[0], from[1]).0;
        l.stops.iter().any(|q| q.s > was && q.s <= s && s - was < 6.0 && [0.0, 0.6].iter().all(|t| q.light.phase(self.clock - t, q.group) == Phase::Red))
    }
    /// Close to a stop line, with green in front
    pub fn green_ahead(&self, d: &Driver) -> bool { d.lane().is_some_and(|l| l.line.length - d.s < 45.0 && l.stops.iter().any(|q| q.end && q.light.phase(self.clock, q.group) == Phase::Green)) }
    /// The street where this one was hit or got into a jam: others will rather take another one
    pub fn avoid(&mut self, id: u32, much: f64) { if let Some(e) = self.drivers.iter().find(|d| d.id == id).and_then(|d| d.lane()).map(|l| self.net.edges[l.edge].id) { *self.trouble.entry(e).or_default() += much; } }

    fn drive(&mut self, a: &Around, v: &mut Driver, dt: f64) {
        v.think -= dt;
        if v.think <= 0.0 {
            let every = if v.far > 110.0 && !v.seen { 0.2 } else { 0.1 };
            v.think = if v.think + every < -0.3 { 0.0 } else { v.think + every };
            self.think(a, v, every);
            if v.gone { return; }
        }
        v.dwell = (v.dwell - dt).max(0.0);
        (v.panic, v.brace) = ((v.panic - dt).max(0.0), (v.brace - dt).max(0.0));
        let mut f = if v.speed > v.limit { ((v.limit - v.speed) * 2.2).max(-3.4) } else { v.pull * (1.0 - (v.speed / v.limit.max(1.0)).powi(4)) };
        if let Some(b) = &mut v.lead { b.gap -= (v.speed - b.speed) * dt; }
        if let Some(b) = v.lead { f = f.min(if b.gap < 0.5 { -8.0 } else { v.follow(b.gap, b.speed.max(0.0), 1.9, v.headway) }); }
        if v.stop < 1e8 {
            v.stop -= v.speed * dt;
            f = f.min(if v.stop < 0.15 { -5.0 } else if v.stop < 2.5 && v.speed < 2.4 { ((v.stop * 0.9).min(2.2) - v.speed) * 3.0 } else { v.follow(v.stop + 0.6, 0.0, 0.6, 0.55) });
        }
        f = self.foot(v, f, dt);
        if v.brace > 0.0 { f = f.min(-6.5); }
        if v.dwell > 0.0 || v.end && v.path[0].line().length - v.s < 12.0 { f = -3.0; }
        let f = f.clamp(-8.2, v.pull);
        v.accel += (f - v.accel) * (dt * if f < -3.0 { 14.0 } else { 6.0 }).min(1.0);
        if v.accel > 0.0 && f < 0.0 { v.accel = 0.0; }
        v.speed = (v.speed + v.accel * dt).max(0.0);
        if v.speed < 0.04 && f <= 0.0 { v.speed = 0.0; }
        let ds = v.speed * dt;
        let was = v.heading;
        if ds > 0.0 {
            v.s += ds;
            v.side.done += ds;
            let q = v.side;
            if q.done > q.hold.unwrap_or(0.0) + q.len { let e = if q.hold.is_some() { 0.0 } else { q.to }; v.side = Side { from: e, to: e, ..default_side() }; }
            while v.path.len() > 1 && v.s > v.path[0].line().length {
                v.s -= v.path[0].line().length;
                v.path.pop_front();
                v.next = match (v.path.front(), v.path.get(1), v.path.get(2)) { (Some(Way::Lane(_)), Some(Way::Turn(t)), Some(Way::Lane(l))) => Some((l.edge, l.dir, t.angle)), _ => None };
            }
            let o = v.path_at(0.0);
            v.front = [o.x, o.z, o.h];
            let (dx, dz) = (o.x - v.rear[0], o.z - v.rear[1]);
            let l = dx.hypot(dz).max(1e-9);
            let (dx, dz) = (dx / l, dz / l);
            v.rear = [o.x - dx * v.base, o.z - dz * v.base, v.rear[2] + (o.h - v.rear[2]) * (ds / v.base).min(1.0)];
            // to the left is positive
            let turn = (-angle([dx, dz], [o.dx, o.dz])).clamp(-0.65, 0.65);
            v.wheel += (turn - v.wheel) * (dt * 9.0).min(1.0);
            v.heading = dx.atan2(dz);
        }
        v.spin = wrap(v.heading - was) / dt;
    }

    /// A loose vehicle can drive on: back to the nearest lane that leads roughly its way. False: there is none, or it has given up
    pub fn rejoin(&mut self, id: u32) -> bool {
        let Some(slot) = self.drivers.iter().position(|d| d.id == id) else { return false };
        let mut v = std::mem::take(&mut self.drivers[slot]);
        let found = self.net.nearest(v.front[0], v.front[1], v.heading, 9.0);
        match &found {
            Some((l, s, side, _)) => { let speed = v.speed.max(0.0); self.board(&mut v, l.clone(), *s, *side); v.speed = speed; v.side.len = (speed * 2.0).clamp(13.0, 30.0); }
            None => { v.lost += 1; if v.lost > 1 { v.stalled = true; } }
        }
        self.drivers[slot] = v;
        found.is_some()
    }
    fn board(&mut self, v: &mut Driver, l: Arc<Lane>, s: f64, side: f64) {
        v.path.clear();
        v.path.push_back(Way::Lane(l));
        (v.rails, v.s, v.next, v.accel, v.lead, v.think, v.stuck, v.stop) = (true, s, None, 0.0, None, 0.0, 0.0, 1e9);
        v.swerve(side, 0.0, 13.0, None);
        self.extend(v);
    }
    /// Takes in a vehicle that another game drove, or that somebody left on the street. None: no lane is near
    pub fn adopt(&mut self, kind: u8, place: [f64; 3], heading: f64, speed: f64) -> Option<u32> {
        let base = CARS[kind as usize].spec.wheelbase / 2.0;
        let (x, z) = (place[0] + heading.sin() * base, place[2] + heading.cos() * base);
        let (l, s, side, _) = self.net.nearest(x, z, heading, 9.0)?;
        let mut v = self.make(kind as usize, l.clone(), s, speed);
        v.moved(place, heading, speed);
        self.board(&mut v, l, s, side);
        v.side.len = (speed * 2.0).clamp(13.0, 30.0);
        let id = v.id;
        self.drivers.push(v);
        Some(id)
    }

    /// One picture's worth of traffic. Vehicles with `gone` are to be taken off the stage by the game; they are forgotten at the next step
    pub fn step(&mut self, dt: f64, a: &Around) {
        let dt = dt.min(0.05);
        self.drivers.retain(|d| !d.gone);
        let [x, z] = a.centre;
        if (x - self.centre[0]).hypot(z - self.centre[1]) > 260.0 { for d in &mut self.drivers { d.gone = true; } self.fresh = 0.0; self.near_t = 0.0; }
        self.centre = a.centre;
        self.near_t -= dt;
        if self.near_t <= 0.0 {
            self.near_t = 0.8;
            self.trouble.retain(|_, v| { *v = (*v * (-0.8f64 / 240.0).exp()).min(8.0); *v > 0.05 });
            let near: Vec<(usize, f64)> = self.net.around(x, z, a.reach).filter_map(|i| {
                let e = &self.net.edges[i];
                (e.length > 18.0 && e.points.iter().any(|p| (p[0] - x).hypot(p[1] - z) < a.reach + 60.0)).then(|| (i, BUSY[e.rank as usize] * e.length.min(300.0) * e.span.n as f64 * if e.one_way { 1.0 } else { 2.0 }))
            }).collect();
            self.sum = near.iter().map(|q| q.1).sum();
            self.near = near;
        }
        self.solids.clear();
        self.solids.extend(self.drivers.iter().enumerate().filter(|d| !d.1.gone).map(|(i, d)| d.solid(i)));
        self.solids.extend_from_slice(a.others);
        let target = a.count.min((self.sum / 85.0).ceil() as usize);
        if self.fresh < 1.5 && !self.near.is_empty() {
            self.fresh += dt;
            for _ in 0..6 { if self.drivers.len() < target { self.spawn(a, true); } }
        } else {
            self.spawn_t -= dt;
            if self.spawn_t <= 0.0 { self.spawn_t = 0.12; if self.drivers.len() < target { self.spawn(a, false); } }
        }
        for i in 0..self.drivers.len() {
            let mut v = std::mem::take(&mut self.drivers[i]);
            if !v.gone {
                v.honk = (v.honk - dt).max(0.0);
                if v.rails { self.drive(a, &mut v, dt); }
                let [px, py, pz] = v.place();
                v.far = (px - x).hypot(pz - z);
                v.seen = v.far < 420.0 && (a.sees)([px, py, pz], v.length * 0.6 + 1.0);
                if v.far > a.reach + 90.0 || !v.seen && (v.far > a.reach * 1.06 || v.stalled && v.far > 90.0 || v.end && v.speed < 1.0) { v.gone = true; }
            }
            self.drivers[i] = v;
        }
    }
}
fn default_side() -> Side { Side::default() }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::{Hit, Surface};
    use std::collections::HashMap;

    struct Flat;
    impl World for Flat {
        fn height_at(&self, _: f64, _: f64, _: f64) -> f64 { 0.0 }
        fn collide(&self, _: f64, _: f64, _: f64, _: f64) -> Option<Hit> { None }
        fn surface_at(&self, _: f64, _: f64, _: f64) -> Surface { Surface::Asphalt }
    }
    fn city() -> Network {
        let mut net = Network::default();
        for i in -2..2 { for j in -2..2 {
            let b = std::fs::read(format!("{}/../../../public/city/traffic/nav/{i}_{j}.json", env!("CARGO_MANIFEST_DIR"))).unwrap();
            net.add([i, j], &b, [-7460.0; 2], [7460.0; 2]).unwrap();
        } }
        net
    }

    /// Ten minutes in four places of the city: everybody drives, nobody runs into anybody or over red
    #[test]
    fn drives_through_the_city() { through_the_city(false); }
    /// The same with drivers who all have a character of their own and the trained foot
    #[test]
    fn people_with_minds_drive_through_the_city() { through_the_city(true); }
    fn through_the_city(minds: bool) {
        for (n, centre) in [[0.0, -300.0], [900.0, 700.0], [-1500.0, 400.0], [600.0, -1700.0], [-3740.0, -1650.0]].into_iter().enumerate() {
            let mut t = Traffic::new(city(), 5 + n as u32);
            if minds { t.brain = Some(Arc::new(crate::minds::school::Brains::default().driver)); }
            let (mut folk, mut mistakes) = (crate::minds::folk::Folk::new(&[], 7), 0);
            let (mut touching, mut red, mut most, mut km, mut slow, mut samples, mut waits) = (0, 0, 0, 0.0, 0, 0, 0.0f64);
            let mut before: HashMap<u32, Option<(usize, f64, usize)>> = HashMap::new();
            let mut hits: HashMap<(u32, u32), f64> = HashMap::new();
            let a = Around { centre, city: &Flat, count: 34, reach: 230.0, others: &[], sirens: &[], ready: &|_| true, sees: &|_, _| false, mine: &|_, _| true };
            let start = std::time::Instant::now();
            for f in 0..600 * 60 {
                t.clock += 1.0 / 60.0;
                t.step(1.0 / 60.0, &a);
                if minds { for d in t.drivers.iter_mut() { mistakes += d.mistake.take().is_some() as u32; if d.mind.is_none() { let q = folk.all[folk.rand.below(180)].traits; d.mind = Some(Temper { hurry: q.hurry, care: q.care, kind: q.kind, fear: 0.0, anger: 0.0 }); } } }
                most = most.max(t.drivers.len());
                for d in &t.drivers {
                    assert!(d.front.iter().chain(&d.rear).all(|v| v.is_finite()));
                    km += d.speed / 60.0 / 1000.0;
                    waits = waits.max(d.stuck);
                    // over a stop line at red
                    let now = d.lane().and_then(|l| l.stops.iter().position(|q| q.s > d.s + d.nose).map(|k| (l.edge, l.stops[k].s, k)));
                    if let Some(Some((e, s, k))) = before.insert(d.id, now) && let Some(l) = d.lane() && l.edge == e && d.s + d.nose >= s && l.stops.get(k).is_some_and(|q| q.s == s && q.light.phase(t.clock, q.group) == Phase::Red) { let ago = (0..100).take_while(|i| l.stops[k].light.phase(t.clock - *i as f64 * 0.1, l.stops[k].group) == Phase::Red).count(); if ago > 5 { red += 1; } }
                }
                if f % 30 == 0 && f > 600 {
                    samples += t.drivers.len();
                    slow += t.drivers.iter().filter(|d| d.speed < 0.3).count();
                    let s: Vec<Solid> = t.drivers.iter().enumerate().map(|(i, d)| d.solid(i)).collect();
                    for (i, p) in s.iter().enumerate() { for q in &s[..i] {
                        if (p.place[0] - q.place[0]).hypot(p.place[2] - q.place[2]) > p.half + q.half || (p.place[1] - q.place[1]).abs() > 2.5 { continue; }
                        let deep = p.circles().flat_map(|a| q.circles().map(move |b| p.r + q.r - (a[0] - b[0]).hypot(a[1] - b[1]))).fold(f64::MIN, f64::max);
                        if deep > 0.25 { let k = (t.drivers[i].id, t.drivers[q.slot].id); let h = hits.entry(k).or_insert_with(|| { touching += 1; 0.0 }); *h = h.max(deep); }
                    } }
                }
            }
            println!("at {centre:?}: {most} vehicles, {km:.0} km, {touching} touched, {red} over red, {:.0} % standing, longest stuck {waits:.0} s, {:.0} us a step, {mistakes} mistakes, {} streets avoided", slow as f64 / samples as f64 * 100.0, start.elapsed().as_secs_f64() / 36000.0 * 1e6, t.trouble.len());
            assert!(most > 15 && km > 40.0, "too little traffic");
            assert!(touching <= 40 && red <= 1, "{hits:?}");
        }
    }

    #[test]
    fn stops_for_people_and_drives_on_after_a_blow() {
        let mut t = Traffic::new(city(), 9);
        let mut a = Around { centre: [0.0, -300.0], city: &Flat, count: 1, reach: 230.0, others: &[], sirens: &[], ready: &|_| true, sees: &|_, _| true, mine: &|_, _| true };
        while t.drivers.first().is_none_or(|d| d.speed < 6.0 || d.hold != Hold::None || d.lane().is_none_or(|l| l.line.length - d.s < 60.0)) { t.clock += 0.02; t.step(0.02, &a); }
        let o = t.drivers[0].path_at(30.0);
        let man = [Solid::person(Who::Other(1), [o.x, o.h, o.z], 0.0, 0.0)];
        a.others = &man;
        for _ in 0..500 { t.clock += 0.02; t.step(0.02, &a); }
        let d = &t.drivers[0];
        let gap = (d.front[0] - o.x).hypot(d.front[1] - o.z) - d.nose;
        assert!(d.speed < 0.1 && gap > 0.8 && gap < 6.0, "speed {}, gap {gap}", d.speed);
        // pushed aside by a car
        a.others = &[];
        let (id, p, h) = (d.id, d.place(), d.heading);
        let v = t.find(id).unwrap();
        v.rails = false;
        v.moved([p[0] + 1.5, p[1], p[2] + 1.0], h + 0.4, 0.0);
        assert!(t.rejoin(id));
        for _ in 0..500 { t.clock += 0.02; t.step(0.02, &a); }
        assert!(t.find(id).is_none_or(|d| d.rails && d.side.at(0.0).abs() < 0.5));
    }

    /// Somebody comes the wrong way: this driver sounds the horn, brakes and makes room; one who drives by properly is left alone
    #[test]
    fn makes_room_for_a_car_on_the_wrong_side() {
        for (off, wrong) in [(0.0, true), (-3.6, false)] {
            let mut t = Traffic::new(city(), 9);
            t.brain = Some(Arc::new(crate::minds::school::Brains::default().driver));
            let quiet = Around { centre: [0.0, -300.0], city: &Flat, count: 1, reach: 230.0, others: &[], sirens: &[], ready: &|_| true, sees: &|_, _| true, mine: &|_, _| true };
            let ready = |t: &mut Traffic| { let Some((l, s, v)) = t.drivers.first_mut().and_then(|d| { d.mind = Some(Temper { hurry: 0.5, care: 0.5, ..Default::default() }); Some((d.lane()?.clone(), d.s, d.speed)) }) else { return false }; v > 7.0 && t.drivers[0].hold == Hold::None && l.line.length - s > 70.0 && l.i + 1 == l.n && t.net.parking(l.edge, l.dir) == Park::None };
            for _ in 0..200_000 { if ready(&mut t) { break; } t.clock += 0.02; t.step(0.02, &quiet); }
            let o = t.drivers[0].path_at(45.0);
            let (mut x, mut z) = (o.x - o.dz * off, o.z + o.dx * off);
            let (mut honked, mut least, mut slow) = (false, 99.0f64, 99.0f64); // least: sideways, once they are beside each other
            for _ in 0..150 {
                x -= o.dx * 11.0 * 0.02;
                z -= o.dz * 11.0 * 0.02;
                let car = [Solid::car(Who::Other(5), [x, o.h, z], (-o.dx).atan2(-o.dz), [1.7, 4.4, 0.0], [-o.dx * 11.0, -o.dz * 11.0])];
                t.clock += 0.02;
                t.step(0.02, &Around { others: &car, ..quiet });
                let d = &t.drivers[0];
                (honked, slow) = (honked | (d.honk > 0.0), slow.min(d.speed));
                if (d.place()[0] - x) * o.dx + (d.place()[2] - z) * o.dz > -3.0 { least = least.min(((d.place()[0] - x) * -o.dz + (d.place()[2] - z) * o.dx).abs()); }
            }
            println!("wrong side {wrong}: horn {honked}, slowest {slow:.1} m/s, {least:.1} m to the side when passing");
            assert!(honked == wrong && least > 1.2, "{honked} {least}");
        }
    }
    /// Drivers learn which streets to leave alone, and forget it again
    #[test]
    fn goes_another_way_after_trouble() {
        let mut t = Traffic::new(city(), 3);
        let l = (0..t.net.edges.len()).find_map(|e| { let l = t.net.lane(e, 1, 0); (l.rank >= 3 && t.net.options(&l).iter().filter(|o| o.2.abs() < 2.0).count() >= 3).then_some(l) }).unwrap();
        let v = t.make(0, l.clone(), 1.0, 5.0);
        let share = |t: &mut Traffic, e: usize| (0..400).filter(|_| t.choose(&v, &l).is_some_and(|c| c.0 == e)).count();
        let usual = { let mut n: HashMap<usize, usize> = HashMap::new(); for _ in 0..400 { *n.entry(t.choose(&v, &l).unwrap().0).or_default() += 1; } n.into_iter().max_by_key(|n| n.1).unwrap().0 };
        let before = share(&mut t, usual);
        let id = t.net.edges[usual].id;
        t.trouble.insert(id, 6.0);
        let after = share(&mut t, usual);
        println!("{before} of 400 took that street before, {after} after trouble");
        // the odds, not the share: a big road among lanes keeps most drivers even after trouble
        let odds = |n: usize| n as f64 / (400.0 - n as f64).max(1.0);
        assert!(odds(after) * 3.0 < odds(before));
    }
}
