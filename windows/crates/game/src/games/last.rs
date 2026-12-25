//! «Oxirgi qahramon»: everybody jumps out of one plane, looks for weapons, and the zone closes. The rules are in shared/last.rs; what lies where and how
//! the zone closes follow from the seed, so every game knows it by itself.

use super::arena::{self, Feed, Ground, HEALS, Life, Lying, Signs, Thing, Watch, asks, holds, on_ground, said};
use super::{Ctx, Line, Play, Word};
use crate::arms::kinds::{ARMS, FISTS, arm};
use crate::missions::{chime::Tune, hud::{Bar, Guide}, marks::{AMBER, BLUE, Mark, WHITE}, metres};
use crate::people::body::Mode as Moving;
use bevy::math::DVec3;
use bevy::prelude::*;
use shared::arena::{AMMO, Area, Flight, HELMET, Item, MED, TEA, VEST, ZONE};
use shared::games::{Match, Phase};
use shared::last::{Circle, DROP, FLY, GRAB, Last, Lies, Man, Now, RAISE, RAISED, Stage, TAKE, Zone, loot};
use shared::physics::World as _;

/// Over this height the parachute is still shut
const OPENS: f64 = 88.0;
/// At most so many of the two heals
const POCKET: [u8; 2] = [4, 5];
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Way { Plane, Air, Ground }

pub struct Oxirgi {
    area: Area, flight: Flight, zone: Zone, loot: Vec<Lies>, plane: Option<Thing>, wall: Option<Entity>, aim: Option<Entity>, /// only the referee's game has it
    game: Option<Last>, way: Way, life: Life, feed: Feed, watch: Watch, ground: Ground, signs: Signs, pocket: [u8; 2], /// what is being used, and for how long already
    heal: Option<(usize, f32)>, raise: (f32, u8), got: Vec<u32>, asked: (u32, f64), tick: f32, t: f32, ready: bool, said: (usize, bool), was: Stage, heights: Vec<Option<f32>>, chute: bool,
}
impl Oxirgi {
    pub fn new(m: &Match) -> Oxirgi {
        let area = Area::new(m.choice(0) as usize);
        let (flight, zone, loot) = (area.flight(m.seed), Zone::new(Circle { x: area.x, z: area.z, r: area.r }, m.seed, m.choice(2) as f64 / 10.0), loot(&area.loot, m.seed));
        Oxirgi { heights: vec![None; loot.len()], area, flight, zone, loot, plane: None, wall: None, aim: None, game: None, way: Way::Plane, life: Life::new(), feed: default(), watch: default(), ground: default(), signs: default(), pocket: [0; 2], heal: None, raise: (0.0, 0), got: Vec::new(), asked: (0, 0.0), tick: 0.0, t: 0.0, ready: false, said: (99, false), was: Stage::Fly, chute: false }
    }
    /// The plane at this moment
    fn aloft(&self, t: f64) -> (DVec3, Quat) { (DVec3::from_array(self.flight.at((t / FLY).max(0.0))), Quat::from_rotation_y(self.flight.heading as f32)) }

    fn fly(&mut self, c: &mut Ctx, t: f64) {
        let (at, turn) = self.aloft(t);
        if t > FLY * 1.55 { if let Some(p) = self.plane.take() { c.s.commands.entity(p.root).try_despawn(); } }
        if self.plane.is_none() && t < FLY { self.plane = Some(c.props.put(&mut c.s.commands, "samolyot", Transform::default())); }
        if let Some(p) = &self.plane {
            c.s.commands.entity(p.root).try_insert(Transform::from_translation(at.as_vec3()).with_rotation(turn));
            for (e, home) in &p.parts { c.s.commands.entity(*e).try_insert(Transform::from_translation(*home).with_rotation(Quat::from_rotation_z((t * 23.0 % std::f64::consts::TAU) as f32))); }
        }
        if self.way == Way::Plane { self.seat(c, at, turn, t); }
        if self.way == Way::Air { self.fall(c); }
    }
    /// In the plane until the jump
    fn seat(&mut self, c: &mut Ctx, at: DVec3, turn: Quat, t: f64) {
        let place = c.m.order(c.me) as f32;
        let Ok(mut p) = c.s.people.get_mut(c.now.hero) else { return };
        let b = &mut p.body;
        if b.mode != Moving::Craft { b.stand(at, self.flight.heading as f32); b.board_craft(); }
        b.carry = Some((at + (turn * Vec3::new(if place as i32 % 2 == 0 { -0.6 } else { 0.6 }, 0.7, 2.0 - place * 0.35)).as_dvec3(), turn));
        b.velocity = Vec3::ZERO;
        // seen from outside, a little from the side
        let k = (t.max(-6.0) * 0.045) as f32;
        let eye = at.as_vec3() + turn * Vec3::new(17.0 * (0.9 + k).cos(), 8.0, -19.0 * (0.9 + k).sin());
        c.s.chase.scene = Some(Transform::from_translation(eye).looking_at(at.as_vec3() + turn * Vec3::Z * 3.0 - Vec3::Y * 2.0, Vec3::Y));
        let early = t < 2.0;
        let jump = c.s.keys.any_just_pressed([KeyCode::Space, KeyCode::KeyE, KeyCode::KeyF]) || c.s.pads.iter().any(|p| p.just_pressed(GamepadButton::South)) || c.itself && t > 11.0 + place as f64 * 0.6;
        c.show.act = if early { String::new() } else { "Sakrash".into() };
        if early || !jump && t < FLY - 1.0 { return; }
        let v = turn * Vec3::Z * (self.flight.length() / FLY) as f32;
        b.quit_craft(at + (turn * Vec3::new(3.4, -2.2, -3.0)).as_dvec3(), v * 0.6 - Vec3::Y * 9.0);
        b.swim.pack = true;
        self.way = Way::Air;
        c.show.act.clear();
        c.s.chase.scene = None;
        let h = self.flight.heading as f32;
        c.s.chase.behind(h);
        c.s.tune(Tune::Go);
    }
    /// The parachute opens by itself in time, and nobody comes down on a roof
    fn fall(&mut self, c: &mut Ctx) {
        let now = c.now.at;
        c.s.town.need(now.x, now.z);
        let ground = c.s.town.city.height_at(now.x, now.z, 1.0);
        let Ok(mut p) = c.s.people.get_mut(c.now.hero) else { return };
        let b = &mut p.body;
        let high = b.place.y - ground;
        if b.mode == Moving::Glide && b.swim.pack && high < OPENS && b.swim.chute == 0.0 { (b.swim.pack, b.swim.chute) = (false, 0.01); }
        if b.swim.chute > 0.0 && !self.chute { self.chute = true; c.board.say("Parashyut ochildi", None); }
        let open = self.area.open(b.place.x, b.place.z);
        if high < 45.0 && !open {
            let [x, z] = self.area.near(b.place.x, b.place.z);
            let d = DVec3::new(x - b.place.x, 0.0, z - b.place.z);
            b.place += d.clamp_length_max(9.0 * c.now.dt as f64);
        }
        let landed = b.mode == Moving::Walk && b.grounded && high < 30.0 || !matches!(b.mode, Moving::Glide | Moving::Walk);
        if !landed { return; }
        self.way = Way::Ground;
        b.swim.pack = false;
        let health = b.health.max(60.0);
        if c.s.town.city.inside(now.x, now.z) || now.y > ground + 2.5 { let [x, z] = self.area.near(now.x, now.z); let at = on_ground(c, x, z).as_dvec3(); c.stand(at, self.flight.heading as f32); }
        self.life = Life::of(health);
        self.life.heal(c, 0.0);
        c.board.say("Qurol toping: yerdagi buyumlarni E bilan olasiz", None);
        info!("landed at {:.0}, {:.0}", now.x, now.z);
    }

    fn room(&self, c: &Ctx, id: u8) -> bool { match id { MED => self.pocket[0] < POCKET[0], TEA => self.pocket[1] < POCKET[1], id => arena::wears(c, id) } }
    /// Something has just been given to this player
    fn receive(&mut self, c: &mut Ctx, i: Item) {
        c.s.tune(Tune::Tap);
        match i.id {
            MED => self.pocket[0] += 1, TEA => self.pocket[1] += 1, VEST => c.post.armour = 100.0, HELMET => c.post.helmet = true, AMMO => arena::rounds(c),
            id if (id as usize) < ARMS.len() => {
                let g = arena::group(id);
                let most = [1, 1, 2, 9][g as usize];
                let old: Vec<u8> = arena::carried(c, g).into_iter().filter(|o| *o != id).collect();
                if old.len() >= most { let now = arena::held(c); self.lay(c, if old.contains(&now) { now } else { old[0] }); }
                arena::pick_up(c, &i);
            }
            _ => {}
        }
        c.board.say(arena::name(i.id), None);
    }
    fn lay(&self, c: &mut Ctx, id: u8) { let at = c.now.at.as_vec3() + Quat::from_rotation_y(id as f32 * 1.7) * Vec3::Z * 0.8; if let Some(w) = arena::lay(c, id) { c.tell(DROP, w, at.to_array()); } }

    fn things(&mut self, c: &mut Ctx, s: &Last, t: f64) {
        let mut list = Vec::new();
        let eye = c.now.at;
        for (n, l) in self.loot.iter().enumerate() {
            if s.taken(n) || (l.x - eye.x).abs() > 60.0 || (l.z - eye.z).abs() > 60.0 { continue; }
            let y = *self.heights[n].get_or_insert_with(|| c.s.town.city.height_at(l.x, l.z, 1.0) as f32);
            list.push(Lying { key: n as u32, id: l.id, at: Vec3::new(l.x as f32, y, l.z as f32) });
        }
        list.extend(s.drops.list.iter().filter(|i| i.to < 0).map(|i| Lying { key: 10_000 + i.no as u32, id: i.id, at: i.at.into() }));
        for (n, who) in s.gave.clone() { if who == c.me && !self.got.contains(&(n as u32)) {
            self.got.push(n as u32);
            if let Some(l) = self.loot.get(n as usize) { let w = ((l.id as usize) < ARMS.len()).then(|| arm(l.id)); let i = Item { id: l.id, mag: w.map_or(1, |w| w.mag.max(1)), spare: w.map_or(0, |w| w.mag), ..Item::default() }; self.receive(c, i); }
        } }
        for i in s.drops.list.clone() { if i.to == c.me as i32 && !self.got.contains(&(10_000 + i.no as u32)) { self.got.push(10_000 + i.no as u32); self.receive(c, i); } }
        let Some(l) = self.ground.step(c, &list) else { return };
        if self.way != Way::Ground || !c.show.act.is_empty() { return; }
        if !self.room(c, l.id) { if c.show.tip.is_empty() { c.show.tip = format!("{}: endi sig‘maydi", arena::name(l.id)); } return; }
        c.show.act = format!("{}ni olish", arena::name(l.id));
        if (asks(c) || c.itself) && (self.asked.0 != l.key || t > self.asked.1) { self.asked = (l.key, t + 1.0); if l.key < 10_000 { c.tell(TAKE, l.key as i32, [0.0; 3]); } else { c.tell(GRAB, l.key as i32 - 10_000, [0.0; 3]); } }
    }

    /// Helping a mate up comes before everything else on the ground
    fn help(&mut self, c: &mut Ctx, s: &Last, team: u8, t: f64) -> Option<Bar> {
        let near = s.men.iter().find(|m| m.team == team && m.id != c.me && m.down as f64 > t && c.now.at.as_vec3().distance(Vec3::from_array(m.at)) < 2.2);
        let Some(m) = near.filter(|_| c.s.people.get(c.now.hero).is_ok_and(|p| arena::free(&p.body))) else { self.raise = (0.0, 0); return None };
        if self.raise.1 != m.id { self.raise = (0.0, m.id); }
        c.show.act = format!("{}ni turg‘izish: ushlab turing", c.m.name(m.id));
        if holds(c) { self.raise.0 += c.now.dt; c.hold = true; } else { self.raise.0 = 0.0; }
        if self.raise.0 >= RAISE { self.raise.0 = 0.0; c.tell(RAISED, m.id as i32, [0.0; 3]); }
        (self.raise.0 > 0.0).then(|| Bar { label: "Yordam".into(), value: self.raise.0 / RAISE, colour: AMBER })
    }
    fn heals(&mut self, c: &mut Ctx) -> Option<Bar> {
        for (i, (_, key, ..)) in HEALS.iter().enumerate() { if c.s.keys.just_pressed(*key) && c.now.alive { if self.pocket[i] == 0 { c.board.say(format!("{} yo‘q", arena::name(HEALS[i].0)), Some(false)); } else if self.life.health > 99.5 { c.board.say("Sog‘ligingiz joyida", None); } else { self.heal = Some((i, 0.0)); } } }
        let (i, was) = self.heal?;
        let now = was + c.now.dt;
        if !c.now.alive || c.s.mouse.pressed(MouseButton::Left) { self.heal = None; return None; }
        self.heal = Some((i, now));
        if now < HEALS[i].2 { return Some(Bar { label: arena::name(HEALS[i].0).into(), value: now / HEALS[i].2, colour: BLUE }); }
        self.heal = None;
        self.pocket[i] -= 1;
        self.life.heal(c, HEALS[i].3);
        c.s.tune(Tune::Point);
        None
    }

    /// For trying it out: from one thing to the next, and the first player goes for the others in the end
    fn itself(&mut self, c: &mut Ctx, s: &Last, team: u8, t: f64) {
        if t < 75.0 {
            if (t * 0.4) as i64 == ((t - c.now.dt as f64) * 0.4) as i64 { return; }
            let near = self.loot.iter().enumerate().filter(|(n, l)| !s.taken(*n) && self.room(c, l.id)).map(|(_, l)| (l, c.now.at.distance(DVec3::new(l.x, 0.0, l.z)) + if l.id < 100 { 0.0 } else { 60.0 })).min_by(|a, b| a.1.total_cmp(&b.1)); // guns first
            if let Some((l, _)) = near { let at = on_ground(c, l.x + 0.8, l.z).as_dvec3(); c.stand(at, -1.57); }
        } else if c.me == 0 { let foes: Vec<u8> = s.men.iter().filter(|m| m.alive && m.team != team).map(|m| m.id).collect(); arena::duel(c, &foes); }
    }

    /// The wall of light, the harm behind it, and the way inside
    fn close(&mut self, c: &mut Ctx, t: f64) -> Now {
        let z = self.zone.at(t);
        let at = c.now.at;
        self.tick -= c.now.dt;
        let show = |n: Circle, h: f32, colour: u32| Mark { blip: false, ..Mark::ring(Vec2::new(n.x as f32, n.z as f32), n.r.max(0.5) as f32, h, colour) };
        if self.wall.is_none() { self.wall = Some(c.mark(show(z.is, 70.0, BLUE))); self.aim = Some(c.mark(show(z.next, 5.0, WHITE))); }
        let out = (at.x - z.is.x).hypot(at.z - z.is.z) > z.is.r;
        if self.tick <= 0.0 {
            self.tick = 0.5;
            if let Some(e) = self.wall { c.s.commands.entity(e).try_insert(show(z.is, 70.0, BLUE)); }
            if let Some(e) = self.aim { c.s.commands.entity(e).try_insert(show(z.next, 5.0, WHITE)); }
            if out && self.way == Way::Ground && c.now.alive { self.life.harm(c, z.harm * 0.5, ZONE, -1); }
        }
        if self.said != (z.stage, z.closing) {
            self.said = (z.stage, z.closing);
            if z.closing { c.board.say("Hudud torayapti!", Some(false)); c.s.tune(Tune::Warn); }
        }
        c.show.route = (0..=30).map(|i| { let a = i as f32 / 30.0 * std::f32::consts::TAU; Vec2::new(z.is.x as f32 + a.sin() * z.is.r as f32, z.is.z as f32 + a.cos() * z.is.r as f32) }).collect();
        let (dx, dz) = (z.next.x - at.x, z.next.z - at.z);
        let far = dx.hypot(dz) - z.next.r;
        c.show.guide = (far > 0.0 && self.way == Way::Ground).then(|| { let a = (dx.atan2(dz) as f32 - c.s.chase.yaw()).sin().atan2((dx.atan2(dz) as f32 - c.s.chase.yaw()).cos()); Guide { arrow: if a > 0.6 { 1 } else if a < -0.6 { 0 } else { 3 }, far: metres(far), text: "Xavfsiz hudud".into() } });
        z
    }
}

impl Play for Oxirgi {
    fn load(&mut self, c: &mut Ctx) -> bool {
        self.t += c.now.dt;
        if !self.ready && c.props.ready() {
            self.ready = true;
            c.hand.strict = true;
            arena::plain(c, None);
            if let Some(f) = &mut c.bag { f.bag = default(); f.give(FISTS); }
            (c.post.armour, c.post.helmet) = (0.0, false);
        }
        if let Some(me) = &mut c.s.me { (me.tied, me.afoot, me.peace, me.fated) = (false, true, false, true); }
        c.truce = true;
        if self.ready { self.fly(c, 0.0); }
        c.show.act.clear();
        c.show.goal = Some((format!("Oxirgi qahramon: {}", self.area.name), "Samolyotga chiqilmoqda".into(), true));
        self.ready && self.t > 2.0
    }

    fn step(&mut self, c: &mut Ctx) {
        let t = c.t();
        c.show.act.clear();
        c.show.tip.clear();
        let Some(s) = Last::read(&c.m.data) else { c.truce = true; self.fly(c, t); return };
        let Some(me) = s.man(c.me).cloned() else { return };
        c.truce = s.stage != Stage::Live;
        if c.m.phase == Phase::End { (c.show.goal, c.show.clock, c.show.bar, c.show.guide) = (None, None, None, None); c.show.count.clear(); c.show.route.clear(); self.watch.stop(c); c.truce = true; return; }
        self.fly(c, t);
        if s.stage != self.was { self.was = s.stage; if s.stage == Stage::Over { let won = s.winner == me.team as i32; c.board.say(if won { "Siz oxirgi qahramonsiz!" } else { "O‘yin tugadi" }, Some(won)); } }
        let z = self.close(c, t);
        if c.itself && self.way == Way::Ground && c.now.alive { self.itself(c, &s, me.team, t); }
        // a mate has helped this player up
        if self.life.down == Some(true) && me.alive {
            let at = on_ground(c, me.at[0] as f64, me.at[2] as f64).as_dvec3();
            self.watch.stop(c);
            self.life.rise(c, at, c.s.chase.yaw(), 30.0);
            arena::plain(c, Some(15));
            c.board.say("Do‘stingiz sizni turg‘izdi", Some(true));
        }
        if self.life.step(c, me.alive, 0) {
            self.way = Way::Ground;
            for g in [2, 1] { for id in arena::carried(c, g) { self.lay(c, id); } }
            if let Some(f) = &mut c.bag { f.bag = default(); f.give(FISTS); }
            (self.heal, c.post.armour, c.post.helmet, self.pocket) = (None, 0.0, false, [0; 2]);
        }
        let mut bar = if self.way == Way::Ground { self.help(c, &s, me.team, t) } else { None };
        if self.way == Way::Ground { bar = bar.or(self.heals(c)); }
        self.things(c, &s, t);
        let fell = self.feed.step(c, s.men.iter().filter(|m| m.here).map(|m| (m.id, m.alive, m.fall)));
        if fell.iter().any(|f| f.1.by == c.me as i32 && f.0 != c.me) { c.s.tune(Tune::Point); }
        for f in &fell { if f.0 != c.me && c.m.mates(f.0, c.me) && s.man(f.0).is_some_and(|m| m.down as f64 > t) { c.board.say(format!("{} yiqildi, uni turg‘izing", c.m.name(f.0)), Some(false)); } }
        let mates: Vec<u8> = s.men.iter().filter(|m| m.here && m.team == me.team && (m.alive || m.down as f64 > t)).map(|m| m.id).collect();
        self.signs.step(c, &mates);
        let mut words = String::new();
        if !c.now.alive {
            let list: Vec<u8> = { let own: Vec<u8> = s.men.iter().filter(|m| m.here && m.alive && m.team == me.team).map(|m| m.id).collect(); if own.is_empty() { s.men.iter().filter(|m| m.here && m.alive).map(|m| m.id).collect() } else { own } };
            words = if me.down as f64 > t { format!("Do‘stingiz sizni {:.0} soniya ichida turg‘izishi mumkin", me.down as f64 - t) } else { String::new() };
            if let Some(w) = self.watch.step(c, &list) && words.is_empty() { words = format!("Kuzatuv: {}", c.m.name(w)); }
        } else if self.way == Way::Ground { self.watch.stop(c); }

        let out = (c.now.at.x - z.is.x).hypot(c.now.at.z - z.is.z) > z.is.r;
        c.show.goal = Some((format!("Oxirgi qahramon: {}", self.area.name), match self.way {
            Way::Plane => "Joy tanlab sakrang".into(), Way::Air => "Uchib boring: W A S D".into(),
            _ if out && c.now.alive => "**Hududdan tashqaridasiz!**".to_string(), _ if z.closing => "**Hudud torayapti**".into(), _ => "Hudud torayishigacha".into() }, true));
        let left = if self.way == Way::Plane { FLY - t } else { z.left }.max(0.0).ceil() as i32;
        c.show.clock = Some((format!("{}:{:02}", left / 60, left % 60), z.closing || out));
        c.show.count = format!("Tirik {}{}      O‘ldirdingiz {}", s.alive(), if c.m.members.iter().any(|m| c.m.members.iter().any(|o| o.id != m.id && o.team == m.team)) { format!("      Guruh {}", s.squads()) } else { String::new() }, me.kills);
        c.show.bar = bar;
        if !words.is_empty() { c.show.tip = words; } else if c.show.tip.is_empty() && self.way == Way::Ground && c.now.alive {
            let mut v = Vec::new();
            for (i, (id, ..)) in HEALS.iter().enumerate() { if self.pocket[i] > 0 { v.push(format!("{}: {} x{}", i + 7, arena::name(*id), self.pocket[i])); } }
            if c.post.helmet { v.push("Dubulg‘a bor".into()); }
            c.show.tip = v.join("      ");
        }
        c.board.list = if c.s.keys.pressed(KeyCode::Tab) || s.stage == Stage::Over { let mut men: Vec<&Man> = s.men.iter().collect(); men.sort_by_key(|m| (!m.alive, m.place, m.team, -m.kills)); men.iter().map(|m| Line { name: format!("{}{}", c.m.name(m.id), if m.alive { "" } else { " (halok)" }), text: format!("{} ta", m.kills), on: m.team == me.team, pay: 0 }).collect() } else { self.feed.list() };
    }

    fn judge(&mut self, c: &mut Ctx, words: &[Word]) {
        let t = c.t();
        let g = self.game.get_or_insert_with(|| Last::new(&c.m.members));
        for w in words { if g.act(&said(w), t) { c.changed = true; } }
        for m in &c.m.members { if !c.m.plays(m.id) && g.man(m.id).is_some_and(|m| m.here) { g.left(m.id); c.changed = true; } }
        c.changed |= g.step(t);
        c.m.data = g.write();
        if g.stage == Stage::End {
            let names: Vec<&str> = g.men.iter().filter(|m| m.team as i32 == g.winner).map(|m| c.m.name(m.id)).collect();
            let title = format!("Oxirgi qahramon{}: {}", if names.len() > 1 { "lar" } else { "" }, names.join(", "));
            let rows = g.rows();
            c.finish(title, rows);
        }
    }

    fn stop(&mut self, c: &mut Ctx) {
        if let Some(p) = self.plane.take() { c.s.commands.entity(p.root).try_despawn(); }
        c.away(&mut self.wall);
        c.away(&mut self.aim);
        self.ground.clear(c);
        self.signs.clear(c);
        self.watch.stop(c);
        c.s.chase.scene = None;
        arena::undress(c);
    }
}
