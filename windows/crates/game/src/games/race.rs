//! «Poyga»: up to eight friends on the streets of the city, or alone against three rivals. Every game times its own driver and tells the referee, who only
//! decides when it is over. Tracks, nitro, prizes and rules are those of the browser game (public/city/racing).

use super::{Ctx, Line, OWN, Play, Word, clock};
use crate::car::{COLOURS, KINDS, OWN_COLOUR};
use crate::missions::{actors::Drone, chime::Tune, hud::{Bar, Guide}, marks::{AMBER, BLUE, Mark, WHITE}, metres};
use crate::people::body::Mode as Moving;
use bevy::math::DVec3;
use bevy::prelude::*;
use shared::games::{Dice, Match, Phase, Row};
use shared::physics::World as _;
use shared::pilot::Pilot;
use shared::track::Track;

/// Words to the referee: which car; checkpoints passed with place, speed and best lap; the finish in thousandths of a second
const CAR: u8 = OWN;
const AT: u8 = OWN + 1;
const FIN: u8 = OWN + 2;
/// What is kept of each player: checkpoints, metres, speed, time at the finish, best lap, car; 0 for none. After all of them: when it ends at the latest
const EACH: usize = 6;
const POINTS: [u32; 8] = [10, 8, 6, 5, 4, 3, 2, 1];
const NAMES: [(&str, &str); 3] = [("Sardor", "m2"), ("Jahongir", "m1"), ("Malika", "f2")];

/// By the second choice but one: which types may race
fn types(class: i32) -> &'static [&'static str] {
    match class { 1 => &["superkar"], 2 => &["sport", "kabriolet"], 3 => &["sedan", "hetchbek", "universal"], 4 => &["jip", "krossover", "pikap"], 5 => &["avtobus", "yuk", "fura", "furgon", "miniven"], 6 => &["mototsikl"], _ => &[] }
}
fn pool(class: i32) -> Vec<u8> {
    let t = types(class);
    let power = |k: u8| { let e = KINDS[k as usize].entry; if e.top > 0.0 { e.top } else { 150.0 } };
    let mut all: Vec<u8> = (0..KINDS.len() as u8).filter(|k| { let e = KINDS[*k as usize].entry; !e.rescue() && e.r#type != "velosiped" && (t.is_empty() || t.contains(&e.r#type.as_str())) }).collect();
    all.sort_by(|a, b| power(*b).total_cmp(&power(*a)));
    all
}
/// So‘m for a place: longer races pay more
pub fn prize(total: f64, place: usize) -> u32 { (((total / 1000.0 * 2000.0 * POINTS.get(place).copied().unwrap_or(0) as f64 / 10.0 / 500.0).round() * 500.0) as u32 + 1000).min(60_000) }

/// Somebody in the race, as everybody sees them
#[derive(Clone, Debug, Default)]
struct Runner { id: u8, name: String, s: f64, fin: f64, best: f64, kind: u8, gone: bool }

struct Rival { d: Drone, name: &'static str, kind: u8, pace: f64, s: f64, next: usize, fin: f64 }

pub struct Race {
    track: Track, pool: Vec<u8>, pick: usize, colour: u8, car: Option<Entity>, /// place in the starting grid, how far along it is and how far to the right
    slot: (f64, f64), ready: bool, t: f32,
    /// heights along one lap, every 6 m, so that somebody brought back on a bridge stands on it
    levels: Vec<f64>, next: usize, s: f64, best: f64, lap_at: f64, fin: f64, before: Option<f64>, nitro: Option<f32>, boost: f32, wrong: f32, away: f32, bad: f32, cool: f32, stuck: f32, orbit: f32, tell: f32, list: f32,
    marks: [Option<Entity>; 2], aimed: usize, rivals: Vec<Rival>, seen: Vec<u8>, /// the referee's: when everybody was through
    done: Option<f64>, bots: usize, auto: Option<Pilot>, spun: bool,
}

impl Race {
    pub fn new(m: &Match) -> Race {
        let track = Track::new(m.choice(0) as usize, m.choice(1) as u32);
        let mut order: Vec<u8> = m.members.iter().map(|p| p.id).collect();
        let mut dice = Dice(m.seed);
        order.sort_unstable();
        for i in (1..order.len()).rev() { order.swap(i, dice.below(i + 1)); }
        Race { slot: (0.0, 0.0), pool: pool(m.choice(2)), pick: 0, colour: 0, car: None, ready: false, t: 0.0, levels: Vec::new(), next: 0, s: 0.0, best: 0.0, lap_at: 0.0, fin: 0.0, before: None, nitro: (m.choice(3) != 0).then_some(0.35), boost: 0.0,
            wrong: 0.0, away: 0.0, bad: 0.0, cool: 0.0, stuck: 0.0, orbit: 0.7, tell: 0.0, list: 0.0, marks: [None; 2], aimed: 99, rivals: Vec::new(), seen: order, done: None, bots: if m.members.len() == 1 { m.choice(4) as usize } else { 0 }, auto: None, spun: false, track }
    }
    fn level(&self, s: f64) -> f64 { let n = self.levels.len(); if n == 0 { return 0.0; } let i = (s / 6.0).round().max(0.0) as usize; self.levels[if self.track.circuit { i % n } else { i.min(n - 1) }] }
    fn put(&mut self, c: &mut Ctx) {
        c.away(&mut self.car);
        let p = self.track.beside(self.slot.0, self.slot.1);
        let kind = self.pool[self.pick];
        self.car = Some(c.ride(kind, if KINDS[kind as usize].cabin.bike.is_some() { OWN_COLOUR } else { self.colour }, [p.x, p.z, p.heading]));
        c.tell(CAR, kind as i32, [0.0; 3]);
    }
    /// On the street again, never further than the driver had got
    fn back(&mut self, c: &mut Ctx, asked: bool) {
        if self.cool > 0.0 { return; }
        (self.cool, self.away, self.bad, self.wrong, self.stuck, self.before) = (2.5, 0.0, 0.0, 0.0, 0.0, None);
        let last = if self.next > 0 { self.track.gate(self.next - 1) } else { -8.0 };
        let s = self.s.clamp(last, (self.track.gate(self.next.min(self.track.all() - 1)) - 20.0).max(last));
        let Some(car) = self.car else { return };
        let taken: Vec<DVec3> = c.s.rides.iter().filter(|r| r.0 != car).map(|r| r.1.vehicle.place).collect();
        let spot = [0.0, -9.0, -18.0, -27.0].iter().flat_map(|d| [1.8, -1.8].map(|e| (s + d, e))).map(|(s, e)| (s, self.track.beside(s, e))).find(|(s, p)| taken.iter().all(|t| (t.x - p.x).hypot(t.z - p.z) > 5.0) && c.s.town.city.collide(p.x, p.z, 1.2, self.level(*s) + 0.6).is_none());
        let (s, p) = spot.unwrap_or((s, self.track.at(s)));
        self.s = s;
        self.seat(c, p, s, 7.0);
        if !asked { c.board.say("Trassaga qaytarildingiz", None); }
    }
    fn seat(&mut self, c: &mut Ctx, p: shared::track::Spot, s: f64, roll: f64) {
        let Some(car) = self.car else { return };
        let y = self.level(s);
        let crate::missions::actors::Stage { rides, town, people, chase, .. } = &mut *c.s;
        if let Ok((_, r, Some(mut m))) = rides.get_mut(car) {
            m.car.reset(&town.city, p.x, p.z, p.heading, y + 0.5);
            m.mend = true;
            m.launch(roll);
            if let Ok(mut h) = people.get_mut(c.now.hero) && (h.body.mode != Moving::Seat || !h.body.alive) { h.body.stand(DVec3::new(p.x, y, p.z), p.heading as f32); h.body.sit(crate::people::body::Seat { car, n: 0 }); }
            let _ = r;
        }
        chase.behind(p.heading as f32);
    }
    /// Everybody in the order of the race
    fn table(&self, m: &Match, me: u8, t: f64) -> Vec<Runner> {
        let mut all: Vec<Runner> = m.members.iter().enumerate().map(|(i, p)| {
            let q = m.data.get(i * EACH..(i + 1) * EACH).map_or([0.0; EACH], |d| std::array::from_fn(|k| d[k]));
            let own = p.id == me && self.car.is_some();
            Runner { id: p.id, name: p.name.clone(), s: if own { self.s } else { q[1] as f64 }, fin: if own { self.fin } else { q[3] as f64 }, best: if own { self.best } else { q[4] as f64 }, kind: if own { self.pool[self.pick] } else { q[5] as u8 }, gone: !m.plays(p.id) }
        }).collect();
        all.extend(self.rivals.iter().map(|r| Runner { id: 255, name: r.name.into(), s: r.s, fin: r.fin, best: 0.0, kind: r.kind, gone: false }));
        let _ = t;
        all.sort_by(|a, b| { let f = |r: &Runner| if r.fin > 0.0 { r.fin } else { f64::MAX }; f(a).total_cmp(&f(b)).then(a.gone.cmp(&b.gone)).then(b.s.total_cmp(&a.s)) });
        all
    }
    fn passed(&mut self, c: &mut Ctx, t: f64) {
        self.next += 1;
        let laps = self.track.gates.len();
        let line = self.next % laps == 0;
        if line {
            let lap = t - self.lap_at;
            self.lap_at = t;
            let first = self.best == 0.0;
            let better = first || lap < self.best;
            if better { self.best = lap; }
            if self.track.laps > 1 && self.next < self.track.all() { let last = self.next / laps == self.track.laps as usize - 1; c.board.say(format!("Davra {}{}{}", clock(lap), if !first && better { ", eng tezi" } else { "" }, if last { ". Oxirgi davra!" } else { "" }), better.then_some(true)); }
        }
        c.s.tune(Tune::Point);
        if self.next == self.track.all() {
            (self.fin, self.s) = (t, self.track.total);
            c.tell(FIN, (t * 1000.0) as i32, [self.best as f32, 0.0, 0.0]);
            let n = self.table(c.m, c.me, t).iter().position(|r| r.id == c.me).unwrap_or(0) + 1;
            c.board.say(format!("{n}-o‘rin. Vaqt {}", clock(t)), Some(true));
            c.s.tune(Tune::Win);
        }
        self.tell = 0.0;
    }
    fn aim(&mut self, c: &mut Ctx) {
        if self.aimed == self.next { return; }
        self.aimed = self.next;
        for (i, m) in self.marks.iter_mut().enumerate() {
            c.away(m);
            let k = self.next + i;
            if k >= self.track.all() || self.fin > 0.0 { continue; }
            let p = self.track.at(self.track.gate(k));
            let last = k + 1 == self.track.all();
            let r = (p.width as f32 / 2.0 + 0.5).min(9.0);
            *m = Some(c.mark(Mark { sign: if i == 0 { 5.0 } else { 0.0 }, blip: i == 0, ..Mark::ring(Vec2::new(p.x as f32, p.z as f32), r, if i == 0 { 4.5 } else { 1.6 }, if last { WHITE } else if i == 0 { AMBER } else { BLUE }) }));
        }
    }
    /// The way ahead on the small map, and the next corner
    fn guide(&self, c: &mut Ctx) {
        c.show.route.clear();
        c.show.guide = None;
        if self.fin > 0.0 { return; }
        let end = if self.track.circuit { self.s + self.track.lap.min(1500.0) } else { (self.s + 1500.0).min(self.track.total) };
        let mut s = self.s;
        while s < end { let p = self.track.at(s); c.show.route.push(Vec2::new(p.x as f32, p.z as f32)); s += 25.0; }
        let left = self.track.total - self.s;
        c.show.guide = Some(match self.track.corner(self.s) {
            Some((d, side)) => Guide { arrow: !side as usize, far: metres(d), text: if side { "Chapga" } else { "O‘ngga" }.into() },
            None => Guide { arrow: if left < 60.0 { 4 } else { 3 }, far: metres(left), text: "Marra".into() },
        });
    }
    /// Shows the car from outside while it is chosen and after the finish
    fn around(&mut self, c: &mut Ctx) {
        self.orbit += c.now.dt * 0.25;
        let Some((_, r, _)) = self.car.and_then(|e| c.s.rides.get(e).ok()) else { return };
        let (v, size) = (&r.vehicle, r.cabin.size);
        // over the others on the grid, first from the front, and after the finish all around
        let a = v.heading + if self.fin > 0.0 { self.orbit } else { 0.75 * (self.orbit * 0.8).sin() };
        let far = size.y * 0.8 + 2.6;
        let p = v.place.as_vec3();
        let at = p + Vec3::new(a.sin() * far, size.z + if self.fin > 0.0 { 0.9 } else { 1.9 }, a.cos() * far);
        let ground = c.s.town.city.height_at(at.x as f64, at.z as f64, p.y as f64 + 2.0) as f32;
        c.s.chase.scene = Some(Transform::from_translation(at.with_y(at.y.max(ground + 0.5))).looking_at(p + Vec3::Y * size.z * 0.4, Vec3::Y));
    }
    fn drive_rivals(&mut self, c: &mut Ctx, t: f64) {
        let dt = c.now.dt;
        for (i, r) in self.rivals.iter_mut().enumerate() {
            let over = r.fin > 0.0;
            r.d.wait = t < 0.0;
            r.d.pilot.halt = over;
            // stays near: a little quicker when behind, easier when far ahead
            r.d.pilot.limit = (r.pace - (r.s - self.s) * 0.02).clamp(r.pace * 0.72, r.pace * 1.12);
            r.d.pilot.side = Some(if i % 2 == 0 { 2.2 } else { -2.2 } * if t < 6.0 { 1.0 } else { 0.55 });
            c.s.drive(&mut r.d, dt);
            if !r.d.ok || over || t < 0.0 { continue; }
            r.s = self.track.locate(r.d.at.x, r.d.at.z, r.s).0.max(r.s - 20.0).min(self.track.total + 5.0);
            while r.next < self.track.all() && r.s >= self.track.gate(r.next) - 1.0 { r.next += 1; }
            if r.next == self.track.all() { r.fin = t; }
            if c.broken.contains(&r.d.car) || r.d.flipped || r.d.at.y < -30.0 {
                let p = self.track.at(r.s);
                let crate::missions::actors::Stage { rides, town, .. } = &mut *c.s;
                if let Ok((_, _, Some(mut m))) = rides.get_mut(r.d.car) { m.mend = true; m.car.reset(&town.city, p.x, p.z, p.heading, self.levels.get((r.s.max(0.0) / 6.0) as usize % self.levels.len().max(1)).copied().unwrap_or(0.0) + 0.5); }
            }
        }
    }
    /// For trying it out: the car follows the line by itself
    fn itself(&mut self, c: &mut Ctx, t: f64) {
        if t < 0.0 || self.fin > 0.0 { c.s.steer(None); return; }
        let Some(car) = self.car else { return };
        let Ok((_, r, Some(m))) = c.s.rides.get(car) else { return };
        let own = shared::pilot::Own { at: [r.vehicle.place.x, r.vehicle.place.z], heading: m.car.heading(), speed: m.car.speed(), lock: m.car.spec.steer_lock, flipped: m.car.upside_down() };
        if self.auto.is_none() || self.cool > 2.4 { let mut p = Pilot::new(vec![self.track.road(self.s - 5.0)], 40.0, 6.4, 1.0); p.side = Some(0.0); self.auto = Some(p); }
        if let shared::pilot::Do::Drive(k) = self.auto.as_mut().unwrap().step(c.now.dt as f64, own, &[], true) { c.s.steer(Some(k)); }
    }
}

impl Play for Race {
    fn load(&mut self, c: &mut Ctx) -> bool {
        self.t += c.now.dt;
        if self.car.is_none() {
            let place = self.seen.iter().position(|p| *p == c.me).unwrap_or(0);
            self.slot = self.track.slot(place + self.bots);
            self.s = self.slot.0;
            let mut y = c.s.town.city.height_at(self.track.at(0.0).x, self.track.at(0.0).z, 0.5);
            for i in 0..=(self.track.lap / 3.0) as usize { let p = self.track.at(i as f64 * 3.0); y = c.s.town.city.height_at(p.x, p.z, y + 1.2); if i % 2 == 0 { self.levels.push(y); } }
            // the player's own kind of car if it may race here
            let own = c.s.me.as_ref().and_then(|m| c.s.rides.get(m.own).ok()).map(|r| r.1.kind);
            self.pick = self.pool.iter().position(|k| Some(*k) == own).or_else(|| self.pool.iter().position(|k| KINDS[*k as usize].cabin.bike.is_none())).unwrap_or(0);
            self.colour = (place % (COLOURS.len() - 1)) as u8 + 1;
            self.put(c);
            let mut dice = Dice(c.m.seed ^ 77);
            let quick: Vec<u8> = self.pool.iter().copied().filter(|k| { let k = &KINDS[*k as usize]; k.cabin.bike.is_none() && (k.entry.top == 0.0 || k.entry.top > 120.0) }).collect();
            let quick = if quick.is_empty() { self.pool.iter().copied().filter(|k| KINDS[*k as usize].cabin.bike.is_none()).collect() } else { quick };
            let quick = if quick.is_empty() { vec![crate::car::kind("nexia")] } else { quick };
            for i in 0..self.bots {
                let k = quick[dice.below(quick.len())];
                let (from, side) = self.track.slot(i);
                let e = KINDS[k as usize].entry;
                let pace = ((if e.top > 0.0 { e.top } else { 170.0 }) / 3.6 * 0.8).clamp(15.0, 46.0) * (0.94 + i as f64 * 0.03);
                let mut p = Pilot::new(vec![self.track.road(from)], pace, 6.4, 1.04);
                p.side = Some(side);
                let d = c.s.drone(&e.id, ((i * 3 + 2) % COLOURS.len()) as u8, crate::missions::story::look(NAMES[i].1), p, 0.0);
                self.rivals.push(Rival { d, name: NAMES[i].0, kind: k, pace, s: from, next: 0, fin: 0.0 });
            }
        }
        if let Some(me) = &mut c.s.me { (me.tied, me.peace, me.fated) = (true, true, true); }
        self.around(c);
        self.drive_rivals(c, -1.0);
        let press = |k: [KeyCode; 2]| c.s.keys.any_just_pressed(k);
        let pad = |b| c.s.pads.iter().any(|p| p.just_pressed(b));
        let side = (press([KeyCode::KeyD, KeyCode::ArrowRight]) || pad(GamepadButton::RightTrigger)) as i32 - (press([KeyCode::KeyA, KeyCode::ArrowLeft]) || pad(GamepadButton::LeftTrigger)) as i32;
        let up = (press([KeyCode::KeyW, KeyCode::ArrowUp]) || pad(GamepadButton::DPadUp)) as i32 - (press([KeyCode::KeyS, KeyCode::ArrowDown]) || pad(GamepadButton::DPadDown)) as i32;
        let ok = press([KeyCode::Enter, KeyCode::Space]) || c.s.keys.just_pressed(KeyCode::KeyE) || pad(GamepadButton::South) || c.itself && self.t > 6.0;
        if !self.ready && self.t > 0.6 {
            if side != 0 && self.pool.len() > 1 { self.pick = (self.pick as i32 + side).rem_euclid(self.pool.len() as i32) as usize; c.s.tune(Tune::Tap); self.put(c); }
            if up != 0 { self.colour = (self.colour as i32 + up).rem_euclid(COLOURS.len() as i32) as u8; c.s.tune(Tune::Tap); self.put(c); }
            if ok { self.ready = true; c.s.tune(Tune::Point); }
        }
        let e = KINDS[self.pool[self.pick] as usize].entry;
        let laps = if self.track.laps > 1 { format!("{} davra, ", self.track.laps) } else { String::new() };
        c.show.goal = Some((format!("Poyga: {}, {laps}{}", self.track.name, metres(self.track.total)), if self.ready { format!("**{}** tayyor", crate::ui::short(&e.name)) } else { format!("**{}**{}", crate::ui::short(&e.name), if e.top > 0.0 { format!(", {:.0} km/soat", e.top) } else { String::new() }) }, true));
        c.show.tip = if self.ready { String::new() } else { "A va D: mashina      W va S: rangi      Enter: tayyorman".into() };
        c.show.clock = Some((format!("{:.0}", (c.m.since + c.m.load_time() - c.clock).max(0.0)), false));
        self.ready
    }

    fn step(&mut self, c: &mut Ctx) {
        let (dt, t) = (c.now.dt, c.t());
        self.drive_rivals(c, t);
        if c.m.phase == Phase::End || self.fin > 0.0 { self.around(c); c.hold = true; } else if c.s.chase.scene.is_some() { c.s.chase.scene = None; if let Some((_, r, _)) = self.car.and_then(|e| c.s.rides.get(e).ok()) { let h = r.vehicle.heading; c.s.chase.behind(h); } }
        self.aim(c);
        let Some(car) = self.car else { return };
        if c.itself { self.itself(c, t); }
        // nobody dies in a race
        if let Ok(mut p) = c.s.people.get_mut(c.now.hero) && p.body.alive { p.body.health = 100.0; }
        let Ok((_, r, Some(m))) = c.s.rides.get(car) else { return };
        let (at, v, heading, flipped) = (r.vehicle.place, m.car.speed(), m.car.heading(), m.car.upside_down());
        let speed = r.vehicle.speed;
        self.cool = (self.cool - dt).max(0.0);
        if t >= 0.0 && self.fin == 0.0 && c.m.phase == Phase::Play {
            let gate = self.track.gate(self.next);
            let last = if self.next > 0 { self.track.gate(self.next - 1) } else { 0.0 };
            let (s, off) = self.track.locate(at.x, at.z, self.s);
            if off < 60.0 { self.s = s.clamp(last - 80.0, gate + 90.0); }
            let g = self.track.at(gate);
            let (sn, cs) = g.heading.sin_cos();
            let ahead = (at.x - g.x) * sn + (at.z - g.z) * cs;
            let side = ((at.x - g.x) * cs - (at.z - g.z) * sn).abs();
            match self.before {
                Some(b) if b < 0.0 && (0.0..40.0).contains(&ahead) && off < 60.0 && (self.s - gate).abs() < 60.0 => {
                    if side < g.width / 2.0 + 9.0 { let over = (ahead / (speed.length() as f64).max(1.0)).clamp(0.0, dt as f64); self.passed(c, t - over); } else { c.board.say("Nuqtadan o‘tmadingiz. R: qaytish", Some(false)); }
                    self.before = None;
                }
                _ => self.before = Some(ahead),
            }
            if self.fin > 0.0 { return; }
            // things that a race should not end with: fire, a car on its roof, the driver in the road, lost between houses
            let here = self.track.at(self.s);
            let turned = (heading - here.heading).sin().atan2((heading - here.heading).cos()).abs();
            self.wrong = if turned > 2.0 && v > 3.0 { self.wrong + dt } else { 0.0 };
            let low = off < 20.0 && at.y < self.level(self.s) - 2.5;
            self.away = if low || off > here.width / 2.0 + 45.0 { self.away + dt } else { 0.0 };
            let gas = c.s.keys.any_pressed([KeyCode::KeyW, KeyCode::ArrowUp]) || c.itself || c.s.pads.iter().any(|p| p.pressed(GamepadButton::RightTrigger2));
            self.stuck = if gas && v.abs() < 1.5 { self.stuck + dt } else { 0.0 };
            if self.stuck > 2.5 { if c.itself { self.back(c, false); } else { self.stuck = -6.0; c.board.say("Tiqilib qoldingizmi? R: trassaga qaytish", None); } }
            self.bad = if c.broken.contains(&car) && v.abs() < 8.0 || flipped && v.abs() < 3.0 || c.now.mode != Moving::Seat || !c.now.alive { self.bad + dt } else { 0.0 };
            let asked = c.s.keys.just_pressed(KeyCode::KeyR) || c.s.pads.iter().any(|p| p.just_pressed(GamepadButton::DPadDown));
            if asked || self.bad > 1.6 || self.away > 4.0 || at.y < -30.0 { self.back(c, asked); }
            self.push(c, car, v, gas);
        } else if self.fin > 0.0 && c.m.phase == Phase::Play { // fallen off behind the line: in the saddle again while the others arrive
            self.bad = if c.now.mode != Moving::Seat || flipped && v.abs() < 3.0 { self.bad + dt } else { 0.0 };
            if self.bad > 2.5 { self.back(c, false); }
        }
        self.tell -= dt;
        if self.tell <= 0.0 { self.tell = 0.25; if self.fin > 0.0 { c.tell(FIN, (self.fin * 1000.0) as i32, [self.best as f32, 0.0, 0.0]); } else { c.tell(AT, self.next as i32, [self.s as f32, v as f32, self.best as f32]); } }
        self.list -= dt;
        if self.list > 0.0 { return; }
        self.list = 0.1;
        self.write(c, t, v);
    }

    fn judge(&mut self, c: &mut Ctx, words: &[Word]) {
        let n = c.m.members.len();
        if c.m.data.len() != n * EACH + 1 { c.m.data = vec![0.0; n * EACH + 1]; }
        for w in words {
            let i = c.m.order(w.from) * EACH;
            let ok = |v: f32, top: f64| (v as f64).clamp(-200.0, top) as f32;
            match w.what {
                CAR => c.m.data[i + 5] = (w.n as usize % KINDS.len()) as f32,
                AT if c.m.data[i + 3] == 0.0 => { c.m.data[i] = w.n as f32; c.m.data[i + 1] = ok(w.at[0], self.track.total); c.m.data[i + 2] = ok(w.at[1], 200.0); c.m.data[i + 4] = ok(w.at[2], 3600.0); }
                FIN if w.n > 1000 => { let new = c.m.data[i + 3] == 0.0; c.m.data[i + 1] = self.track.total as f32; c.m.data[i + 3] = w.n as f32 / 1000.0; c.m.data[i + 4] = ok(w.at[0], 3600.0); if new { c.urgent(); } }
                _ => {}
            }
        }
        let t = c.t();
        let alone = n == 1;
        let fins: Vec<f32> = c.m.members.iter().enumerate().filter(|(_, p)| c.m.plays(p.id)).map(|(i, _)| c.m.data[i * EACH + 3]).collect();
        let (some, all) = (fins.iter().any(|f| *f > 0.0), fins.iter().all(|f| *f > 0.0));
        let end = n * EACH;
        if some && c.m.data[end] == 0.0 { c.m.data[end] = (t + (self.track.total / 130.0).clamp(35.0, 90.0)) as f32; c.urgent(); }
        if all && self.done.is_none() && (!alone || self.rivals.iter().all(|r| r.fin > 0.0) || t > fins[0] as f64 + 8.0) { self.done = Some(t + 3.0); }
        if !(self.done.is_some_and(|d| t > d) || c.m.data[end] > 0.0 && t > c.m.data[end] as f64 || t > 3600.0) { return; }
        let table = self.table(c.m, c.me, t);
        let rows = table.iter().enumerate().map(|(i, r)| Row { id: r.id, pay: if r.fin > 0.0 && r.id != 255 { prize(self.track.total, i) } else { 0 },
            text: format!("{}{}{}{}", if r.id == 255 { format!("{}, ", r.name) } else { String::new() }, if r.fin > 0.0 { format!("{}-o‘rin, {}", i + 1, clock(r.fin)) } else if r.gone { "chiqib ketdi".into() } else { "yetib kelmadi".into() }, if self.track.laps > 1 && r.best > 0.0 { format!(", davra {}", clock(r.best)) } else { String::new() }, format_args!(", {}", crate::ui::short(&KINDS[r.kind as usize % KINDS.len()].entry.name))) }).collect();
        c.finish(match table.first().filter(|r| r.fin > 0.0) { Some(r) => format!("G‘olib: {}", r.name), None => "Poyga tugadi".into() }, rows);
    }

    fn stop(&mut self, c: &mut Ctx) {
        for r in std::mem::take(&mut self.rivals) { c.s.scrap(r.d); }
        for m in &mut self.marks { c.away(m); }
        c.away(&mut self.car);
        c.s.chase.scene = None;
        if c.itself { c.s.steer(None); }
    }
}

impl Race {
    /// Nitro fills by itself, faster in a slide or right behind somebody
    fn push(&mut self, c: &mut Ctx, car: Entity, v: f64, gas: bool) {
        let dt = c.now.dt;
        let Ok((_, r, _)) = c.s.rides.get(car) else { return };
        let (at, ahead, speed) = (r.vehicle.place, r.turn * Vec3::Z, r.vehicle.speed);
        let behind = c.s.rides.iter().any(|(e, o, _)| {
            let d = (o.vehicle.place - at).as_vec3();
            let f = d.dot(ahead);
            e != car && f > 4.0 && f < 24.0 && (d - ahead * f).with_y(0.0).length() < 1.7 && o.vehicle.speed.length() > 12.0 && (o.turn * Vec3::Z).dot(ahead) > 0.9
        });
        let slide = v > 9.0 && speed.with_y(0.0).normalize_or_zero().dot(ahead) < 0.985;
        let wants = c.s.keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) || c.s.pads.iter().any(|p| p.pressed(GamepadButton::RightTrigger)) || c.itself && self.s as i64 % 700 < 200;
        let top = { let e = KINDS[self.pool[self.pick] as usize].entry; (if e.top > 0.0 { e.top } else { 150.0 }) / 3.6 * 1.14 };
        let mut push = if behind && v > 14.0 && gas { 1.1 } else { 0.0 };
        let mut on = false;
        if let Some(n) = &mut self.nitro {
            on = wants && gas && *n > 0.01 && v > 2.0;
            if on { *n = (*n - dt / 3.4).max(0.0); push += 5.2 * ((top - v) / 8.0).clamp(0.0, 1.0); } else { *n = (*n + dt * (0.04 + slide as u8 as f32 * 0.2 + behind as u8 as f32 * 0.18)).min(1.0); }
        }
        self.boost += (on as u8 as f32 - self.boost) * (dt * 8.0).min(1.0);
        if push == 0.0 { return; }
        if let Ok((_, _, Some(mut m))) = c.s.rides.get_mut(car) && !m.car.upside_down() { let j = m.car.spec.mass * push * dt as f64; m.car.kick([ahead.x as f64 * j, 0.0, ahead.z as f64 * j], [0.0; 3]); }
    }

    fn write(&mut self, c: &mut Ctx, t: f64, v: f64) {
        let table = self.table(c.m, c.me, t);
        let n = table.iter().position(|r| r.id == c.me).unwrap_or(0) + 1;
        let mine = v.max(8.0);
        for r in table.iter().filter(|r| r.fin > 0.0 && r.id != c.me && r.id != 255) { if !self.spun || !self.seen.contains(&(r.id | 128)) { self.spun = true; self.seen.push(r.id | 128); if self.fin == 0.0 { c.board.say(format!("{} marraga yetdi", r.name), None); } } }
        c.board.list = if table.len() > 1 { table.iter().enumerate().map(|(i, r)| Line { name: format!("{}. {}", i + 1, r.name), on: r.id == c.me, pay: 0,
            text: if r.fin > 0.0 { clock(r.fin) } else if r.gone { "chiqib ketdi".into() } else if r.id == c.me { String::new() } else if self.fin > 0.0 { format!("{:.0}%", (r.s / self.track.total).clamp(0.0, 1.0) * 100.0) } else { format!("{:+.1}", (self.s - r.s) / mine).replace('.', ",") } }).collect() } else { Vec::new() };
        if c.m.phase == Phase::End { (c.show.goal, c.show.clock, c.show.bar, c.show.guide) = (None, None, None, None); c.show.tip.clear(); c.show.count.clear(); c.show.route.clear(); return; }
        let words = if self.fin > 0.0 { "Boshqalar marraga kelmoqda".to_string() } else if self.wrong > 1.2 { "**Teskari ketyapsiz!** Orqaga qayting".into() } else if table.len() > 1 { format!("**{n}-o‘rin**, jami {}", table.len()) } else { "Vaqtga qarshi".into() };
        c.show.goal = Some((format!("Poyga: {}", self.track.name), words, true));
        c.show.clock = Some((clock(if self.fin > 0.0 { self.fin } else { t.max(0.0) }), false));
        c.show.count = if self.track.laps > 1 && t > 1.0 { format!("Davra {} / {}", (self.next / self.track.gates.len() + 1).min(self.track.laps as usize), self.track.laps) } else { String::new() };
        c.show.bar = self.nitro.filter(|_| self.fin == 0.0).map(|n| Bar { label: "Nitro".into(), value: n, colour: if self.boost > 0.3 { WHITE } else { BLUE } });
        c.show.tip = if (0.0..7.0).contains(&t) { "Shift: nitro      R: trassaga qaytish".into() } else { String::new() };
        self.guide(c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_class_has_cars_and_prizes_are_fair() {
        for (class, _) in shared::games::KINDS[0].choices[2].values { let p = pool(*class); assert!(!p.is_empty() && p.iter().all(|k| !KINDS[*k as usize].entry.rescue()), "{class}"); }
        assert_eq!((prize(8619.0, 0), prize(8619.0, 1), prize(1e6, 0)), (18000, 15000, 60000));
        assert!((0..7).all(|i| prize(5000.0, i) > prize(5000.0, i + 1)));
    }
}
