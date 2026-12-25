//! «Seyf»: two sides, two safes, one charge. The rules are in shared/safe.rs; here are the field, the shop, and what the player does.

use super::arena::{self, Feed, Ground, Life, Lying, Signs, Thing, Watch, asks, holds, on_ground, place, said, within};
use super::{Ctx, Line, Play, Word};
use crate::arms::{kinds::{ARMS, arm}, throws::Flying};
use crate::missions::{chime::Tune, hud::Bar, marks::{AMBER, Mark, RED}};
use bevy::math::DVec3;
use bevy::prelude::*;
use shared::arena::{CHARGE, HELMET, VEST, Yard};
use shared::games::{Match, Phase};
use shared::physics::World as _;
use shared::safe::*;

/// What the shop has, with prices; numbers of ARMS, then what is worn
const GOODS: [(u8, i32); 17] = [(3, 300), (4, 700), (5, 1200), (6, 1700), (7, 1300), (8, 2000), (9, 2700), (10, 3100), (11, 2900), (12, 3500), (13, 4700), (14, 4200), (15, 300), (16, 300), (17, 200), (VEST, 650), (HELMET, 1000)];
const KIT: i32 = 400;
const REACH: f64 = 2.7;
const LETTERS: [&str; 2] = ["A", "B"];

pub struct Seyf {
    yard: Yard, safes: Vec<Thing>, cover: Vec<Thing>, fence: Vec<Entity>, block: usize, marks: Vec<Entity>, charge: Option<Thing>, /// only the referee's game has it
    game: Option<Safe>, round: i32, spent: i32, life: Life, feed: Feed, watch: Watch, ground: Ground, signs: Signs, /// row of the shop, while it is open
    shop: Option<usize>, kit: bool, /// seconds that E has been held, and for what
    job: (f32, u8), was: Stage, beep: f64, open: [f32; 2], blown: bool, half: bool, asked: (i32, f64), got: Vec<u16>, t: f32, seen: Vec<(u8, [f32; 3])>,
}

impl Seyf {
    pub fn new(m: &Match) -> Seyf { Seyf { yard: Yard::new(m.choice(0) as usize), safes: Vec::new(), cover: Vec::new(), fence: Vec::new(), block: 0, marks: Vec::new(), charge: None, game: None, round: 0, spent: 0, life: Life::new(), feed: default(), watch: default(), ground: default(), signs: default(), shop: None, kit: false, job: (0.0, 0), was: Stage::End, beep: 0.0, open: [0.0; 2], blown: false, half: false, asked: (0, 0.0), got: Vec::new(), t: 0.0, seen: Vec::new() } }
    /// Where this player begins: raiders and guards each have their corner
    fn spot(&self, c: &Ctx, side: u8) -> (DVec3, f32) {
        let mut team: Vec<u8> = c.m.members.iter().filter(|m| m.team == c.m.team(c.me)).map(|m| m.id).collect();
        team.sort_unstable();
        let list = &self.yard.starts[side as usize];
        let [x, z] = list[team.iter().position(|m| *m == c.me).unwrap_or(0) % list.len()];
        (on_ground(c, x, z).as_dvec3(), self.yard.inward(x, z) as f32)
    }
    fn money(&mut self, s: &Safe, me: u8) -> i32 { let e = s.man(me).map_or(0, |m| m.earned); self.spent = self.spent.max(e - MOST); (e - self.spent).max(0) }

    /// Rows of the shop: number, price now, and why not
    fn goods(&self, c: &Ctx, side: u8) -> Vec<(u8, i32, Option<&'static str>)> {
        let has = |id: u8| c.bag.as_ref().and_then(|f| f.bag[id as usize]);
        let mut v: Vec<_> = GOODS.iter().map(|&(id, p)| match id {
            VEST => (id, p, (c.post.armour > 99.5).then_some("bor")),
            HELMET => (id, if c.post.armour > 99.5 { 350 } else { p }, (c.post.armour > 99.5 && c.post.helmet).then_some("bor")),
            _ => (id, p, has(id).filter(|l| arm(id).gun() || l.mag >= if id == 17 { 2 } else { 1 }).map(|_| "bor")),
        }).collect();
        if side == GUARD { v.push((KEY, KIT, self.kit.then_some("bor"))); }
        v
    }
    fn buy(&mut self, c: &mut Ctx, side: u8, cash: i32, row: usize) {
        let Some(&(id, price, no)) = self.goods(c, side).get(row) else { return };
        if no.is_some() || cash < price { c.s.tune(Tune::No); return; }
        self.spent += price;
        c.s.tune(Tune::Cash);
        match id {
            KEY => self.kit = true,
            VEST => c.post.armour = 100.0,
            HELMET => (c.post.armour, c.post.helmet) = (100.0, true),
            _ => {
                let g = arena::group(id);
                if g != 3 { for old in arena::carried(c, g) { self.drop(c, old); } }
                if let Some(f) = &mut c.bag { f.give(id); if g == 3 { f.bag[id as usize].as_mut().unwrap().mag = f.bag[id as usize].unwrap().mag.min(if id == 17 { 2 } else { 1 }); } }
                if g != 3 { arena::draw(c, id); }
            }
        }
    }
    fn drop(&self, c: &mut Ctx, id: u8) { let at = c.now.at.as_vec3() + Quat::from_rotation_y(id as f32 * 1.7) * Vec3::Z * 0.7; if let Some(w) = arena::lay(c, id) { c.tell(DROP, w, at.to_array()); } }

    fn shopping(&mut self, c: &mut Ctx, s: &Safe, side: u8, t: f64) {
        let cash = self.money(s, c.me);
        c.show.money = cash as u64;
        let (x, z) = { let p = self.spot(c, side).0; (p.x, p.z) };
        let may = s.shop(t) && c.now.alive && within(c.now.at, x, z, 14.0);
        let [toggle, down, up, ok] = [GamepadButton::Select, GamepadButton::DPadDown, GamepadButton::DPadUp, GamepadButton::South].map(|b| c.s.pads.iter().any(|p| p.just_pressed(b)));
        if c.s.keys.just_pressed(KeyCode::KeyB) || toggle { if self.shop.is_some() { self.shop = None; } else if may { self.shop = Some(0); } else { c.board.say("Xarid faqat raund boshida, o‘z joyingizda", Some(false)); } }
        if !may { self.shop = None; }
        let Some(row) = self.shop else { c.board.shop = None; return };
        c.hold = true;
        let goods = self.goods(c, side);
        let by = (c.s.keys.any_just_pressed([KeyCode::ArrowDown, KeyCode::KeyS]) || down) as i32 - (c.s.keys.any_just_pressed([KeyCode::ArrowUp, KeyCode::KeyW]) || up) as i32;
        let row = (row as i32 + by).rem_euclid(goods.len() as i32) as usize;
        self.shop = Some(row);
        if by != 0 { c.s.tune(Tune::Tap); }
        if c.s.keys.any_just_pressed([KeyCode::Enter, KeyCode::Space]) || c.s.keys.just_pressed(KeyCode::KeyE) || ok { self.buy(c, side, cash, row); }
        c.board.shop = Some((format!("Do‘kon: {} so‘m      W va S: tanlash      E: olish      B: yopish", self.money(s, c.me)), self.goods(c, side).iter().enumerate().map(|(i, (id, p, no))| Line { name: match *id { KEY => "Zararsizlantirish asbobi".into(), HELMET => "Zirh va dubulg‘a".into(), id => arena::name(id).to_string() }, text: no.map_or_else(|| p.to_string(), str::to_string), on: i == row, pay: 0 }).collect()));
    }

    /// A new round: everybody stands at their corner again
    fn begin(&mut self, c: &mut Ctx, s: &Safe, side: u8) {
        let kept = self.round > 0 && self.life.down.is_none() && c.now.alive;
        let half = s.round == s.target && s.target > 1 && self.round != 0;
        (self.round, self.job, self.blown, self.beep, self.open) = (s.round, (0.0, 0), false, 0.0, [0.0; 2]);
        if half { self.spent = 0; }
        let (at, heading) = self.spot(c, side);
        self.life.rise(c, at, heading, 100.0);
        self.watch.stop(c);
        for q in &mut c.throws.flying { q.gone = Some(0.0); }
        if !kept || half { (c.post.armour, c.post.helmet, self.kit) = (0.0, false, false); arena::plain(c, Some(24)); }
        else if let Some(f) = &mut c.bag { for (i, w) in ARMS.iter().enumerate().filter(|w| w.1.gun()) { if let Some(l) = &mut f.bag[i] { (l.mag, l.spare) = (w.mag, l.spare.max(w.spare)); } } }
        self.shop = Some(0);
        if half { c.board.say("Tomonlar almashdi", None); }
    }

    /// Planting, defusing, taking what lies there
    fn work(&mut self, c: &mut Ctx, s: &Safe, side: u8, t: f64) -> Option<Bar> {
        let mine = s.charge.as_ref().filter(|q| q.by == c.me as i32);
        let near = self.yard.safes.iter().position(|p| within(c.now.at, p[0], p[1], REACH));
        let set = s.charge.as_ref().filter(|q| q.safe >= 0 && s.stage == Stage::Planted);
        let free = c.now.alive && c.s.people.get(c.now.hero).is_ok_and(|p| arena::free(&p.body));
        let (what, need, text) = match (mine, near, set) {
            (Some(_), Some(n), _) if s.stage == Stage::Live && free => (1 + n as u8, PLANT, "Zaryad o‘rnatish"),
            (_, _, Some(q)) if side == GUARD && free && within(c.now.at, q.at[0] as f64, q.at[2] as f64, REACH) => (3, if self.kit { DEFUSE_KIT } else { DEFUSE }, "Zararsizlantirish"),
            _ => (0, 1.0, ""),
        };
        if what == 0 || what != self.job.1 { self.job = (0.0, what); }
        if what > 0 {
            c.show.act = format!("{text}: ushlab turing");
            if holds(c) { self.job.0 += c.now.dt; c.hold = true; } else { self.job.0 = 0.0; }
            if self.job.0 >= need {
                self.job.0 = 0.0;
                let at = c.now.at.as_vec3().to_array();
                if what < 3 { c.tell(PLANTED, what as i32 - 1, at); } else { c.tell(DEFUSED, 0, at); }
            }
            return (self.job.0 > 0.0).then(|| Bar { label: text.into(), value: self.job.0 / need, colour: AMBER });
        }
        if let Some(q) = &s.charge && q.by < 0 && q.safe < 0 && side == RAID && free && s.running() && within(c.now.at, q.at[0] as f64, q.at[2] as f64, 1.6) && t > self.asked.1 { self.asked = (-1, t + 0.7); c.tell(PICK, 0, [0.0; 3]); }
        None
    }

    fn lying(&mut self, c: &mut Ctx, s: &Safe, t: f64) {
        let list: Vec<Lying> = s.drops.list.iter().filter(|i| i.to < 0 && (i.id as usize) < ARMS.len()).map(|i| Lying { key: i.no as u32, id: i.id, at: i.at.into() }).collect();
        for i in &s.drops.list { if i.to == c.me as i32 && !self.got.contains(&i.no) && c.now.alive {
            self.got.push(i.no);
            let g = arena::group(i.id);
            if g != 3 { for old in arena::carried(c, g) { if old != i.id { self.drop(c, old); } } }
            arena::pick_up(c, i);
            c.s.tune(Tune::Tap);
        } }
        if let Some(l) = self.ground.step(c, &list) && c.show.act.is_empty() {
            c.show.act = format!("{}ni olish", arena::name(l.id));
            if asks(c) && (self.asked.0 != l.key as i32 || t > self.asked.1) { self.asked = (l.key as i32, t + 1.0); c.tell(GRAB, l.key as i32, [0.0; 3]); }
        }
    }

    /// The charge on somebody's back, on the ground or at a safe, its beep and its end
    fn show_charge(&mut self, c: &mut Ctx, s: &Safe, side: u8, t: f64) {
        let Some(q) = &s.charge else { if let Some(o) = self.charge.take() { c.s.commands.entity(o.root).try_despawn(); } return };
        let at = if q.by >= 0 {
            let e = if q.by == c.me as i32 { Some(c.now.hero) } else { c.others.get(&(q.by as u8)).copied() };
            e.and_then(|e| c.s.people.get(e).ok()).filter(|p| p.body.alive).map(|p| { let turn = Quat::from_rotation_y(p.body.heading); Transform::from_translation(p.body.place.as_vec3() + turn * Vec3::new(0.0, 1.2, -0.2)).with_rotation(turn * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)) })
        } else { Some(Transform::from_translation(on_ground(c, q.at[0] as f64, q.at[2] as f64).with_y(q.at[1]))) };
        let gone = self.blown || at.is_none();
        let to = at.unwrap_or_default().with_scale(Vec3::splat(if gone { 0.0 } else { 1.0 }));
        match &self.charge { Some(o) => { c.s.commands.entity(o.root).try_insert(to); } None => self.charge = Some(c.props.put(&mut c.s.commands, "zaryad", to)) }
        let place = Vec3::from_array(q.at);
        if s.stage == Stage::Planted && q.safe >= 0 {
            let left = q.boom as f64 - t;
            if t > self.beep && left > 0.0 { self.beep = t + (left / 40.0).clamp(0.12, 1.0); if place.distance(c.now.at.as_vec3()) < 40.0 { c.s.tune(Tune::Tick); } }
        }
        if s.stage == Stage::Over && !self.blown && q.safe >= 0 && s.last.is_some_and(|l| l.2 == Why::Boom) {
            self.blown = true;
            for i in 0..3 { c.throws.flying.push(Flying::new(None, 15, place + Vec3::new((i as f32 - 1.0) * 0.9, 0.3 + i as f32 * 0.4, 0.0), Vec3::Y, 0.02 + i as f32 * 0.07, Vec3::ZERO, true)); }
            let d = c.now.at.as_vec3().distance(place);
            if d < 15.0 && c.now.alive { self.life.harm(c, 150.0 * (1.0 - d / 15.0).powf(1.2), CHARGE, -1); }
        }
        if self.blown && q.safe >= 0 { let n = q.safe as usize; self.open[n] = (self.open[n] + c.now.dt * 1.6).min(1.0); if let Some((e, home)) = self.safes.get(n).and_then(|s| s.parts.first()) { c.s.commands.entity(*e).try_insert(Transform::from_translation(*home).with_rotation(Quat::from_rotation_y(-1.9 * self.open[n]))); } }
        else if self.was == Stage::Buy { for s in &self.safes { if let Some((e, home)) = s.parts.first() { c.s.commands.entity(*e).try_insert(Transform::from_translation(*home)); } } }
        let _ = side;
    }

    /// For trying it out: the carrier goes to a safe, a guard to the charge in every other round
    fn itself(&mut self, c: &mut Ctx, s: &Safe, side: u8, t: f64) {
        if s.stage == Stage::Buy && self.shop.is_some() && s.round > 1 && side == GUARD && self.asked.0 != -s.round - 1 { self.asked.0 = -s.round - 1; let cash = self.money(s, c.me); self.buy(c, side, cash, 3); self.buy(c, side, cash - 1700, 16); }
        if !c.now.alive || !s.running() { return; }
        let since = t - (s.until as f64 - if s.stage == Stage::Planted { FUSE } else { LIVE });
        if s.round % 2 == 0 && since > 4.0 && side == GUARD { let foes: Vec<u8> = s.men.iter().filter(|m| m.alive && s.side_of(m.team) != side).map(|m| m.id).collect(); arena::duel(c, &foes); return; }
        let [x, z] = self.yard.safes[s.round as usize % 2];
        let to = match &s.charge { Some(q) if q.by == c.me as i32 && since > 6.0 => Some([x, z]), Some(q) if q.safe >= 0 && side == GUARD && since > 10.0 && s.round % 2 == 0 => Some([q.at[0] as f64, q.at[2] as f64]), _ => None };
        if let Some([x, z]) = to && !within(c.now.at, x, z, REACH) {
            let spot = (0..40).map(|i| (x + (i as f64 * 0.52).sin() * 1.9, z + (i as f64 * 0.52).cos() * 1.9)).find(|p| c.s.town.city.collide(p.0, p.1, 0.4, 0.9).is_none() && !c.s.town.city.inside(p.0, p.1)).unwrap_or((x + 1.9, z));
            let at = on_ground(c, spot.0, spot.1).as_dvec3();
            c.stand(at, (x - spot.0).atan2(z - spot.1) as f32);
        }
    }
}
/// The tool of the guards, a number of the shop
const KEY: u8 = 110;

impl Play for Seyf {
    fn load(&mut self, c: &mut Ctx) -> bool {
        self.t += c.now.dt;
        if self.safes.is_empty() && c.props.ready() {
            let side = c.m.team(c.me).min(1);
            let [x, z] = self.yard.starts[side as usize][0];
            c.s.town.need(x, z);
            for p in self.yard.safes { c.s.town.need(p[0], p[1]); }
            let put = |c: &mut Ctx, kind: &str, x: f64, z: f64, r: f64| { let at = on_ground(c, x, z); c.props.put(&mut c.s.commands, kind, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(r as f32))) };
            let turns = self.yard.safes.map(|p| self.yard.inward(p[0], p[1]));
            for (p, r) in self.yard.safes.iter().zip(turns) { let o = put(c, "seyf", p[0], p[1], r); self.safes.push(o); }
            for (k, x, z, r) in &self.yard.cover { let o = put(c, k, *x, *z, *r); self.cover.push(o); }
            let town = &c.s.town;
            self.fence = c.props.fence(&mut c.s.commands, self.yard.r#box, |x, z| town.city.height_at(x, z, 1.0));
            self.block = c.s.town.spare();
            let walls = arena::walls(self.yard.cover.iter().map(|(k, x, z, r)| (k.as_str(), *x, *z, *r)).chain(self.yard.safes.iter().zip(turns).map(|(p, r)| ("seyf", p[0], p[1], r))));
            c.s.town.city.put(self.block, shared::city::Block::new(&walls, &[], &[]));
            for p in self.yard.safes { let m = Mark::ring(Vec2::new(p[0] as f32, p[1] as f32), 2.4, 0.7, AMBER); self.marks.push(c.mark(m)); }
            let (at, heading) = self.spot(c, side);
            self.life.rise(c, at, heading, 100.0);
            c.hand.strict = true;
            arena::plain(c, Some(24));
        }
        if let Some(me) = &mut c.s.me { (me.tied, me.peace, me.fated) = (true, false, true); }
        c.truce = true;
        c.show.goal = Some((format!("Seyf: {}", self.yard.name), "Do‘stlaringiz tayyorlanmoqda".into(), true));
        !self.safes.is_empty() && self.t > 1.5
    }

    fn step(&mut self, c: &mut Ctx) {
        let t = c.t();
        let Some(s) = Safe::read(&c.m.data) else { c.truce = true; return };
        let Some(side) = s.side(c.me) else { return };
        let me = s.man(c.me).unwrap().clone();
        c.truce = !s.running();
        c.show.act.clear();
        if c.m.phase == Phase::End { (c.show.goal, c.show.clock, c.show.bar) = (None, None, None); (c.show.count, c.show.tip) = default(); self.watch.stop(c); c.board.shop = None; c.truce = true; return; }
        if s.round != self.round { self.begin(c, &s, side); }
        if s.stage != self.was {
            let own = |t: u8| if t == me.team { "sizning jamoangiz" } else { "raqiblar" };
            match s.stage {
                Stage::Buy => c.board.say(if side == RAID { "Siz qaroqchisiz: seyflardan birini portlatib oching" } else { "Siz qo‘riqchisiz: ikkala seyfni himoya qiling" }, None),
                Stage::Live => { self.shop = None; c.s.tune(Tune::Go); }
                Stage::Planted => { c.board.say(format!("Zaryad {} seyfga o‘rnatildi", LETTERS[s.charge.as_ref().map_or(0, |q| q.safe.max(0)) as usize]), Some(side == RAID)); c.s.tune(Tune::Warn); }
                Stage::Over => if let Some((team, _, why, star)) = s.last {
                    let why = match why { Why::Wiped => "Raqiblar qolmadi", Why::Time => "Vaqt tugadi", Why::Boom => "Seyf ochildi", Why::Defuse => "Zaryad zararsizlantirildi" };
                    c.board.say(format!("{why}. Raundni {} yutdi{}", own(team), if star >= 0 { format!(". Yulduz: {}", c.m.name(star as u8)) } else { String::new() }), Some(team == me.team));
                    c.s.tune(if team == me.team { Tune::Win } else { Tune::Fail });
                },
                Stage::End => {}
            }
            self.was = s.stage;
        }
        if s.stage == Stage::Buy { c.hold = true; }
        // nobody leaves the field
        let b = self.yard.r#box;
        if let Ok(mut p) = c.s.people.get_mut(c.now.hero) && p.body.alive { let q = &mut p.body.place; (q.x, q.z) = (q.x.clamp(b[0] + 0.4, b[2] - 0.4), q.z.clamp(b[1] + 0.4, b[3] - 0.4)); }
        if c.itself { self.itself(c, &s, side, t); }
        self.show_charge(c, &s, side, t);
        if self.life.step(c, me.alive, s.round << 20) {
            for g in [2, 1] { if let Some(id) = arena::carried(c, g).first().copied() && (g == 2 || id != 3) { self.drop(c, id); break; } }
            if let Some(f) = &mut c.bag { f.bag = default(); f.give(0); }
            (self.kit, self.shop, c.post.armour, c.post.helmet) = (false, None, 0.0, false);
        }
        self.shopping(c, &s, side, t);
        let bar = self.work(c, &s, side, t);
        self.lying(c, &s, t);
        let fell = self.feed.step(c, s.men.iter().filter(|m| m.here).map(|m| (m.id, m.alive, m.fall)));
        if fell.iter().any(|f| f.1.by == c.me as i32 && f.0 != c.me) { c.s.tune(Tune::Point); }
        let mates: Vec<u8> = s.men.iter().filter(|m| m.here && m.alive && m.team == me.team).map(|m| m.id).collect();
        self.signs.step(c, &mates);
        let mut words = String::new();
        if !c.now.alive { let list = if mates.is_empty() { s.men.iter().filter(|m| m.here && m.alive).map(|m| m.id).collect() } else { mates }; if let Some(w) = self.watch.step(c, &list) { words = format!("Kuzatuv: {}", c.m.name(w)); } } else { self.watch.stop(c); }

        let score = [s.score[me.team as usize], s.score[1 - me.team as usize]];
        let carries = s.charge.as_ref().is_some_and(|q| q.by == c.me as i32);
        c.show.goal = Some((format!("Seyf: {}, {}-raund", SIDES[side as usize], s.round), match s.stage {
            Stage::Buy => "Xarid vaqti".into(), Stage::Planted => if side == RAID { "**Zaryadni qo‘riqlang**".into() } else { "**Zaryadni zararsizlantiring**".to_string() },
            _ if carries => "**Zaryad sizda**, seyfga olib boring".into(), _ if side == RAID => "Seyfni oching".into(), _ => "Seyflarni qo‘riqlang".into() }, true));
        let left = (s.until as f64 - t).max(0.0);
        c.show.clock = Some((format!("{}:{:02}", left.ceil() as i32 / 60, left.ceil() as i32 % 60), s.stage == Stage::Planted || s.stage == Stage::Live && left < 15.0));
        c.show.count = format!("Hisob {} : {}      Tirik {} : {}", score[0], score[1], s.standing(side), s.standing(1 - side));
        c.show.bar = bar;
        c.show.tip = if !words.is_empty() { words } else if s.shop(t) && c.now.alive && self.shop.is_none() { "B: do‘kon      Tab: jadval".into() } else if self.kit { "Zararsizlantirish asbobi bor".into() } else { String::new() };
        c.board.list = if c.s.keys.pressed(KeyCode::Tab) || s.stage == Stage::Over { let mut men: Vec<&Man> = s.men.iter().collect(); men.sort_by_key(|m| (m.team != me.team, -m.kills, m.deaths)); men.iter().map(|m| Line { name: format!("{}{}", c.m.name(m.id), if m.alive { "" } else { " (halok)" }), text: format!("{} / {} / {}", m.kills, m.deaths, m.helps), on: m.team == me.team, pay: 0 }).collect() } else { self.feed.list() };
        if self.job.0 == 0.0 && s.stage == Stage::Over { c.show.tip = "O‘ldirdi / halok bo‘ldi / yordam".into(); }
        let _ = RED;
    }

    fn judge(&mut self, c: &mut Ctx, words: &[Word]) {
        let t = c.t();
        let target = c.m.choice(1);
        let g = self.game.get_or_insert_with(|| Safe::new(&c.m.members, target));
        for w in words { if g.act(&said(w), t, &self.yard.safes) { c.changed = true; } }
        for m in &c.m.members { if c.m.plays(m.id) { if let Some(p) = place(c, m.id) { let at = p.as_vec3().to_array(); match self.seen.iter_mut().find(|s| s.0 == m.id) { Some(s) => s.1 = at, None => self.seen.push((m.id, at)) } } } else if g.man(m.id).is_some_and(|m| m.here) { g.left(m.id, self.seen.iter().find(|s| s.0 == m.id).map_or([0.0; 3], |s| s.1)); c.changed = true; } }
        c.changed |= g.step(t);
        c.m.data = g.write();
        if g.stage == Stage::End { let w = g.winner(); let title = format!("{} yutdi, {} : {}", c.m.kind().teams.map_or("Jamoa", |t| t[w as usize]), g.score[w as usize], g.score[1 - w as usize]); let rows = g.rows(); c.finish(title, rows); }
    }

    fn stop(&mut self, c: &mut Ctx) {
        for o in self.safes.drain(..).chain(self.cover.drain(..)).chain(self.charge.take()) { c.s.commands.entity(o.root).try_despawn(); }
        for e in self.fence.drain(..).chain(self.marks.drain(..)) { c.s.commands.entity(e).try_despawn(); }
        if self.block > 0 { c.s.town.city.take(self.block); }
        self.ground.clear(c);
        self.signs.clear(c);
        self.watch.stop(c);
        arena::undress(c);
    }
}
