//! Matches with friends over the local network: the app «Do‘stlar» on the telephone, the invitation, getting ready, a start that is the same for everybody,
//! the result, and back to where everybody was. What happens in between belongs to the modes (`Play`).
//!
//! The player who opened the game is the referee: only their game changes the `Match`, whether they take part or not. Everybody else hears of it several
//! times a second and sends the referee short words (`Ctx::tell`). Whoever plays without a network is their own referee.

mod arena;
mod last;
mod race;
mod safe;
mod screen;

pub use screen::{Board, Line};
use crate::arms::{Fighter, Hand, link::Post, models::Models, throws::Throws};
use crate::city::Loading;
use crate::damage::Damage;
use crate::lan::{Guest, Net};
use crate::medics::Medics;
use crate::missions::{Missions, actors::Stage, chime::Tune, hud::Show, save::{Save, som}};
use crate::people::{People, body::Mode as Moving, body::Seat, hero::Me};
use crate::phone::{App, Apps, Page, Phone, Row};
use crate::police::Police;
use crate::ui::Mode;
use bevy::math::DVec3;
use bevy::prelude::*;
use shared::games::{ASK, COUNT, KINDS, MOST_PAY, Match, Member, Phase, Reply, Rules, SHOW};
use shared::net::Deed;
use std::collections::HashMap;
use std::time::Instant;

/// What players tell the referee; those of the modes begin at `OWN`
const START: u8 = 0;
const YES: u8 = 1;
const NO: u8 = 2;
const READY: u8 = 3;
const LEAVE: u8 = 4;
pub const OWN: u8 = 10;

#[derive(Clone, Copy, Debug)]
pub struct Word { pub from: u8, pub game: u32, pub what: u8, pub n: i32, pub at: [f32; 3] }

/// For trying it out: which mode, with which choices
#[derive(Resource, Default)]
pub struct Trial { mode: Option<u8>, choices: Vec<u8>, t: f32 }
impl Trial { pub fn read(text: &str) -> Trial { let v: Vec<u8> = text.split(',').filter_map(|v| v.parse().ok()).collect(); Trial { mode: v.first().copied().filter(|m| (*m as usize) < KINDS.len()), choices: v.get(1..).unwrap_or_default().to_vec(), t: 0.0 } } }

/// The player in this step
#[derive(Clone, Copy)]
pub struct Now { pub dt: f32, pub hero: Entity, pub at: DVec3, pub mode: Moving, pub alive: bool }

/// What a mode reaches
pub struct Ctx<'a, 'w, 's> {
    pub s: &'a mut Stage<'w, 's>, pub show: &'a mut Show, pub board: &'a mut Board, /// only the referee's changes count
    pub m: &'a mut Match, pub me: u8, /// takes part
    /// seconds that are the same in every game
    pub clock: f64, pub now: Now, /// the other players on the stage
    pub others: &'a HashMap<u8, Entity>, /// vehicles that are damaged
    pub broken: &'a [Entity], /// the player stands still and so does their car
    pub hold: bool, /// nobody can hurt anybody
    pub truce: bool, /// what the player carries, wears and throws
    pub bag: Option<&'a mut Fighter>, pub hand: &'a mut Hand, pub post: &'a mut Post, pub throws: &'a mut Throws, pub models: &'a mut Models, pub props: &'a arena::Props, /// plays by itself, for trying it out
    pub itself: bool, words: &'a mut Vec<Word>, changed: bool,
}
impl Ctx<'_, '_, '_> {
    /// Seconds since the start, less than 0 before it
    pub fn t(&self) -> f64 { self.clock - self.m.start }
    /// To the referee
    pub fn tell(&mut self, what: u8, n: i32, at: [f32; 3]) { self.words.push(Word { from: self.me, game: self.m.game, what, n, at }); }
    /// Everybody is to hear of it at once
    pub fn urgent(&mut self) { self.changed = true; }
    /// The referee ends the match
    pub fn finish(&mut self, title: impl Into<String>, rows: Vec<shared::games::Row>) {
        if self.m.phase == Phase::End { return; }
        (self.m.phase, self.m.since, self.m.title, self.m.rows, self.changed) = (Phase::End, self.clock, title.into(), rows, true);
    }
    pub fn mark(&mut self, m: crate::missions::marks::Mark) -> Entity { self.s.commands.spawn((m, Transform::default(), Visibility::default())).id() }
    pub fn away(&mut self, e: &mut Option<Entity>) { if let Some(e) = e.take() { self.s.commands.entity(e).try_despawn(); } }
    /// The player is put down there, on foot
    pub fn stand(&mut self, at: DVec3, heading: f32) { self.s.town.need(at.x, at.z); if let Ok(mut p) = self.s.people.get_mut(self.now.hero) { p.body.stand(at, heading); } self.s.chase.behind(heading); }
    /// A vehicle for this match with the player at its wheel. It belongs to the mode, which takes it away again
    pub fn ride(&mut self, kind: u8, colour: u8, at: [f64; 3]) -> Entity {
        self.s.town.need(at[0], at[1]);
        let (e, r) = crate::car::put(&mut self.s.commands, &self.s.town, &mut self.s.numbers, kind, colour, crate::plate::of_name(&format!("{} {}", self.m.game, self.me)), at);
        if let Ok(mut p) = self.s.people.get_mut(self.now.hero) { p.body.stand(r.vehicle.outside(r.cabin.door(0)), at[2] as f32); p.body.sit(Seat { car: e, n: 0 }); }
        self.s.chase.behind(at[2] as f32);
        e
    }
}

/// A mode. Every game that takes part has one, and so has the referee's
pub trait Play: Send + Sync {
    /// Everybody gets to their place; true once this player is ready
    fn load(&mut self, c: &mut Ctx) -> bool;
    /// In every picture of the match and while the result is shown. Only for those who take part
    fn step(&mut self, c: &mut Ctx);
    /// The referee's part while the match is on: words of the players, and when it is over
    fn judge(&mut self, c: &mut Ctx, words: &[Word]);
    /// Everything that was put on the stage goes
    fn stop(&mut self, c: &mut Ctx);
}
fn begin(m: &Match) -> Box<dyn Play> { match m.mode { shared::games::SAFE => Box::new(safe::Seyf::new(m)), shared::games::LAST => Box::new(last::Oxirgi::new(m)), _ => Box::new(race::Race::new(m)) } }

/// Where the player was before
struct Back { at: DVec3, heading: f32, car: Option<Entity> }

#[derive(Resource, Default)]
pub struct Games {
    m: Option<Match>, id: u8, field: Option<Box<dyn Play>>, /// takes part since it was loaded
    inside: bool, back: Option<Back>, words: Vec<Word>, /// number of the last news, and when it came
    news: (u32, Option<Instant>), sent: Option<Instant>, count: i32, told: bool, near: f32, /// matches that this player has nothing to do with any more
    over: u32, asked: u32, paid: u32, draft: [Vec<u8>; KINDS.len()], wish: Option<u8>, leave: bool, last: u32, truce: bool, /// it is dark while the streets of the way back are fetched: for how long already
    home: Option<f32>,
}
impl Games {
    /// The player takes part in a match that has begun
    pub fn on(&self) -> bool { self.inside }
    pub fn rules(&self) -> Option<Rules> { self.m.as_ref().filter(|_| self.inside).map(|m| m.kind().rules) }
    /// Whether these two may hurt each other: nobody else is touched by a match, and nobody in it from outside
    pub fn hurts(&self, a: u8, b: u8) -> bool {
        let Some(m) = self.m.as_ref().filter(|m| m.phase != Phase::Ask) else { return true };
        match (m.plays(a), m.plays(b)) { (true, true) => m.kind().rules.fight && m.phase == Phase::Play && !self.truce && !m.mates(a, b), (false, false) => true, _ => false }
    }
    /// Whether the small map and the plan show this player: not the opponents in a fight
    pub fn seen(&self, id: u8) -> bool { self.m.as_ref().filter(|m| self.inside && m.kind().rules.fight).is_none_or(|m| m.mates(id, self.id)) }
    fn invited(&self) -> Option<&Match> { self.m.as_ref().filter(|m| m.phase == Phase::Ask && self.asked != m.game && m.member(self.id).is_some_and(|p| p.reply == Reply::Asked)) }
}

pub fn plugin(app: &mut bevy::app::App) {
    app.init_resource::<Games>().init_resource::<Trial>()
        .add_systems(Startup, |mut phone: ResMut<Phone>| phone.add(App { id: ID, name: "Do‘stlar", colour: 0x8e4bb0, lines: &[&[[4.0, 28.0], [4.0, 24.0], [8.0, 20.0], [16.0, 20.0], [20.0, 24.0], [20.0, 28.0]], &[[21.0, 19.5], [26.0, 19.5], [30.0, 23.0], [30.0, 27.0]]], rounds: &[[12.0, 12.0, 4.6], [23.5, 13.0, 3.6]] }))
        .add_systems(Update, answer.after(People::Think).before(crate::missions::play).run_if(resource_exists::<Me>))
        .add_systems(Update, (page.in_set(Apps), run.after(Apps).after(crate::missions::play).before(People::Move).before(crate::arms::Control)).chain().run_if(resource_exists::<Missions>));
    screen::plugin(app);
    arena::plugin(app);
}
const ID: &str = "dostlar";

/// E and X answer an invitation; whoever comes later in the picture does not see them
fn answer(mut keys: ResMut<ButtonInput<KeyCode>>, pads: Query<&Gamepad>, me: Res<Me>, people: Query<&crate::people::Person>, mut g: ResMut<Games>, mut phone: ResMut<Phone>, mut board: ResMut<Board>, trial: Res<Trial>) {
    let Some(game) = g.invited().map(|m| m.game) else { return };
    let pad = |b| pads.iter().any(|p| p.just_pressed(b));
    let (yes, no) = (keys.just_pressed(KeyCode::KeyE) || pad(GamepadButton::DPadRight) || trial.mode.is_some(), keys.just_pressed(KeyCode::KeyX) || pad(GamepadButton::DPadLeft));
    if !yes && !no { return; }
    for k in [KeyCode::KeyE, KeyCode::KeyX] { keys.clear_just_pressed(k); }
    let id = g.id;
    if yes && let Err(why) = able(&me, &people) { board.say(why, Some(false)); return; }
    g.asked = game;
    phone.close();
    g.words.push(Word { from: id, game, what: if yes { YES } else { NO }, n: 0, at: [0.0; 3] });
}
/// Somebody who swims, flies or sits in the metro cannot be fetched
fn able(me: &Me, people: &Query<&crate::people::Person>) -> Result<(), &'static str> {
    let Ok(p) = people.get(me.hero) else { return Err("Birozdan keyin urinib ko‘ring") };
    let b = &p.body;
    if !b.alive || me.caught { return Err("Avval o‘zingizga keling"); }
    if b.place.y < -3.0 { return Err("Avval ko‘chaga chiqing"); }
    if !matches!(b.mode, Moving::Walk | Moving::Seat) { return Err("Avval yerda to‘xtang"); }
    Ok(())
}

// ---------- the app

fn page(mut phone: ResMut<Phone>, mut g: ResMut<Games>, net: Res<Net>, me: Option<Res<Me>>, people: Query<&crate::people::Person>, mut voice: ResMut<crate::voice::Voice>) {
    if !phone.shows(ID) { return; }
    for (d, k) in g.draft.iter_mut().zip(&KINDS) { if d.len() != k.choices.len() { *d = k.choices.iter().map(|c| c.first).collect(); } }
    let friends = net.client.as_ref().map_or(0, |c| c.others().len());
    let path = phone.path().first().copied();
    let picked = phone.picked(ID);
    if g.m.is_some() {
        if picked == Some(0) && g.on() { g.leave = true; phone.close(); return; }
        if phone.asks(ID) { let row = if g.on() { Row::new("O‘yindan chiqish").small("Do‘stlaringiz sizsiz davom etadi") } else { Row::new("Hozir boshqa o‘yin ketyapti").small("Tugashi bilan yangisini boshlaysiz").off() }; phone.page(Page { title: "Do‘stlar bilan".into(), note: String::new(), rows: vec![row] }); }
        return;
    }
    let mut fresh = phone.asks(ID);
    let mut names: Vec<(u8, String)> = net.client.as_ref().map_or(Vec::new(), |c| c.others().into_iter().map(|(id, o)| (id, o.name)).collect());
    names.sort();
    // under the matches: the microphone, and whom not to hear
    if let (None, Some(i)) = (path, picked) && i >= KINDS.len() {
        if i == KINDS.len() { voice.press = true; phone.close(); return; }
        if let Some((id, _)) = names.get(i - KINDS.len() - 1) { if !voice.muted.remove(id) { voice.muted.insert(*id); } }
        fresh = true;
    }
    if let (Some(k), Some(i)) = (path, picked) {
        let kind = &KINDS[k];
        if i < kind.choices.len() { g.draft[k][i] = (g.draft[k][i] + 1) % kind.choices[i].values.len() as u8; fresh = true; }
        else if friends + 1 < kind.min { phone.say("Bu o‘yin uchun hech bo‘lmasa ikki kishi kerak. Do‘stingiz menyudan shu o‘yinga qo‘shilsin."); }
        else if let Some(Err(why)) = me.as_ref().map(|m| able(m, &people)) { phone.say(why); }
        else { g.wish = Some(k as u8); phone.close(); return; }
    }
    if !fresh { return; }
    let p = match path {
        None => Page { title: "Do‘stlar bilan".into(), note: if friends > 0 { format!("Tarmoqda siz bilan {friends} kishi") } else { "Hozircha yolg‘izsiz. Do‘stlaringiz bosh menyudan qo‘shiladi".into() }, rows: KINDS.iter().map(|k| Row::new(k.title).small(k.about).more()).chain((friends > 0).then(|| Row::new("Mikrofon").small("N tugmasi ham yoqadi va o‘chiradi").right(if voice.on() { "yoqiq" } else { "o‘chiq" }))).chain(names.iter().map(|(id, name)| Row::new(name).right(if voice.muted.contains(id) { "ovozi o‘chiq" } else { "eshitiladi" }))).collect() },
        Some(k) => {
            let kind = &KINDS[k];
            let mut rows: Vec<Row> = kind.choices.iter().zip(&g.draft[k]).map(|(c, v)| Row::new(c.label).right(c.values[*v as usize].1)).collect();
            rows.push(Row::new("Boshlash").small(if friends > 0 { "Hammaga taklif boradi" } else if kind.min > 1 { "Kamida ikki kishi kerak" } else { "Yolg‘iz, raqiblar bilan" }));
            Page { title: kind.title.into(), note: "Qatorni tanlasangiz, qiymati almashadi".into(), rows }
        }
    };
    phone.page(p);
}

// ---------- the match

#[derive(bevy::ecs::system::SystemParam)]
struct Out<'w> { show: ResMut<'w, Show>, board: ResMut<'w, Board>, save: ResMut<'w, Save>, police: ResMut<'w, Police>, medics: ResMut<'w, Medics>, phone: ResMut<'w, Phone> }
/// What the player fights with
#[derive(bevy::ecs::system::SystemParam)]
struct Gear<'w, 's> { bags: Query<'w, 's, &'static mut Fighter>, hand: ResMut<'w, Hand>, post: ResMut<'w, Post>, throws: ResMut<'w, Throws>, models: ResMut<'w, Models>, props: Res<'w, arena::Props> }

fn run(mut s: Stage, mut games: ResMut<Games>, mut o: Out, (mut net, mut gear, guests, worn): (ResMut<Net>, Gear, Query<(Entity, &Guest)>, Query<(Entity, &Damage)>), loading: Res<Loading>, mode: Res<State<Mode>>, mut trial: ResMut<Trial>, real: Res<Time<Real>>) {
    let g = &mut *games;
    let Some((hero, drives)) = s.me.as_ref().map(|m| (m.hero, m.drives)) else {
        if g.m.is_some() || g.field.is_some() { *g = Games { draft: std::mem::take(&mut g.draft), ..default() }; *o.board = default(); (o.police.enabled, o.medics.enabled) = (true, true); }
        return;
    };
    if *mode.get() != Mode::Playing { return; }
    let alone = net.client.is_none();
    let referee = alone || net.host.is_some();
    let Some(clock) = (if alone { Some(s.time.elapsed_secs_f64()) } else { net.clock() }) else { return };
    let Ok((at, moving, alive, heading)) = s.people.get(hero).map(|p| (p.body.place, p.body.mode, p.body.alive, p.body.heading)) else { return };
    let dt = s.time.delta_secs();
    let now = Now { dt, hero, at, mode: moving, alive };
    g.id = net.id();
    let me = g.id;
    o.board.step(real.delta_secs());

    // ---------- what the others say
    let mut heard: Vec<Word> = Vec::new();
    for (from, d) in std::mem::take(&mut gear.post.words) { if referee && let Deed::Word { game, what, n, at } = d && at.iter().all(|v| v.is_finite()) { heard.push(Word { from, game, what, n, at }); } }
    let names: Vec<(u8, String)> = net.client.as_ref().map_or(Vec::new(), |c| c.others().into_iter().map(|(id, o)| (id, o.name)).collect());
    if let Some(t) = trial.mode { trial.t += dt; if trial.t > 6.0 && referee && (alone || !names.is_empty() || trial.t > 60.0) && trial.t < 1e6 { trial.t = 1e9; g.wish = Some(t); g.draft[t as usize] = trial.choices.clone(); } }
    if let Some(mode) = g.wish.take() {
        let picks = g.draft[mode as usize].iter().enumerate().fold(mode as i32, |n, (i, v)| n | ((*v as i32) & 15) << (4 + 4 * i));
        g.words.push(Word { from: me, game: 0, what: START, n: picks, at: [0.0; 3] });
        if !alone { o.board.say("Taklif yuborildi", None); }
    }
    if std::mem::take(&mut g.leave) && let Some(m) = &g.m { g.words.push(Word { from: me, game: m.game, what: LEAVE, n: 0, at: [0.0; 3] }); g.over = m.game; }
    let mine = std::mem::take(&mut g.words);
    if referee { heard.extend(mine); } else { for w in mine { gear.post.tell(Some(0), Deed::Word { game: w.game, what: w.what, n: w.n, at: w.at }); } }

    // ---------- how the match stands
    let mut changed = false;
    if referee { changed = refer(g, &heard, clock, me, &o.board.own_name, &names); }
    else if let Some((n, bytes, at)) = net.client.as_ref().and_then(|c| c.game()) {
        if n != g.news.0 { g.news = (n, Some(at)); if let Some(m) = Match::read(&bytes) && (m.game != g.last || g.m.is_some()) { g.m = Some(m); } }
        let old = g.m.as_ref().is_some_and(|m| m.phase == Phase::End && clock > m.since + SHOW);
        let silent = g.m.is_some() && at.elapsed().as_secs_f32() > 7.0;
        if silent && g.inside { o.board.say("O‘yinni boshqarayotgan kompyuter bilan aloqa uzildi", Some(false)); }
        if (old || silent) && let Some(m) = g.m.take() { g.last = m.game; }
    } else { g.m = None; }

    let others: HashMap<u8, Entity> = guests.iter().filter(|(_, g)| g.key.number == 0).map(|(e, g)| (g.key.owner, e)).collect();
    let broken: Vec<Entity> = worn.iter().filter(|w| !w.1.fit()).map(|w| w.0).collect();
    let mut m = g.m.take();
    let part = m.as_ref().is_some_and(|m| m.phase != Phase::Ask && m.plays(me) && g.over != m.game && !(m.start == 0.0 && m.phase == Phase::End));
    // a match that never began
    if let Some(m) = &m && m.phase == Phase::End && m.start == 0.0 && g.over != m.game { g.over = m.game; if m.member(me).is_some() { o.board.say(&m.title, Some(false)); } }
    let mut field = g.field.take();
    let mut words = Vec::new();
    let mut empty = Match::default();
    if part && !g.inside {
        let m = m.as_ref().unwrap();
        info!("match {}: {} with {} players", m.game, m.kind().id, m.members.len());
        (g.inside, g.count, g.told, g.near) = (true, 99, false, 0.0);
        g.back = Some(Back { at, heading, car: drives });
        o.phone.close();
        o.show.money = o.save.money;
        o.police.clear();
        (o.police.enabled, o.medics.enabled) = (false, false);
    }
    {
        let mut bag = gear.bags.get_mut(hero).ok();
        let mut c = Ctx { bag: bag.as_deref_mut(), hand: &mut gear.hand, post: &mut gear.post, throws: &mut gear.throws, models: &mut gear.models, props: &gear.props, truce: false, s: &mut s, show: &mut o.show, board: &mut o.board, m: match &mut m { Some(m) => m, None => &mut empty }, me, clock, now, others: &others, broken: &broken, hold: false, itself: trial.mode.is_some(), words: &mut words, changed: false };
        if (part || referee && c.m.game != 0 && c.m.phase != Phase::Ask && c.m.start != 0.0) && field.is_none() && c.m.game != 0 { field = Some(begin(c.m)); }
        if let Some(f) = &mut field {
            if part { play(g, f.as_mut(), &mut c, &loading); }
            if referee && c.m.phase == Phase::Play { let own: Vec<Word> = heard.iter().filter(|w| w.what >= OWN && w.game == c.m.game && c.m.plays(w.from)).copied().collect(); f.judge(&mut c, &own); }
            if !part && g.inside { // the end, or the player has left
                f.stop(&mut c);
                g.inside = false;
                back(g.back.take(), &mut c);
                (c.show.goal, c.show.clock, c.show.bar, c.show.guide, c.show.big, c.show.fade) = (None, None, None, None, None, true);
                g.home = Some(0.0);
                (c.show.count, c.show.number, c.show.tip, c.show.act) = default();
                c.show.route.clear();
                c.board.clear();
                c.hold = false;
                if let Some(me) = &mut c.s.me { (me.tied, me.afoot, me.peace, me.fated, me.hold) = (false, false, false, false, false); }
                (o.police.enabled, o.medics.enabled) = (true, true);
            }
        }
        if g.inside { g.home = None; }
        if let Some(t) = &mut g.home {
            *t += dt;
            if *t > 0.4 && loading.ready(&c.s.town, c.now.at.as_vec3().xz(), 160.0) || *t > 6.0 { (g.home, c.show.fade) = (None, false); }
        }
        changed |= c.changed;
        g.truce = c.truce;
        let hold = c.hold || c.s.cover.0;
        if g.inside && let Some(me) = &mut c.s.me && me.hold != hold { me.hold = hold; }
    }
    if m.as_ref().is_none_or(|m| m.phase == Phase::Ask) || !part && !referee { field = None; }
    g.field = field;
    g.words.append(&mut words);

    // ---------- everybody hears of it
    if let Some(m) = &m {
        if part && m.phase == Phase::End && g.paid != m.game {
            g.paid = m.game;
            let pay = m.rows.iter().find(|r| r.id == me).map_or(0, |r| r.pay.min(MOST_PAY)) as u64;
            if pay > 0 && m.members.len() > 1 { o.save.earn("dostlar-oyini", pay, None); o.save.phone.book(m.kind().title, pay as i64); (o.show.money, o.show.plus) = (o.save.money, Some((pay, 6.0))); }
            info!("match {} is over: {}, {} for this player", m.game, m.title, som(pay));
        }
        if referee && let Some(c) = &mut net.client && (changed || g.sent.is_none_or(|t| t.elapsed().as_secs_f32() > 0.12)) { g.sent = Some(Instant::now()); c.send_game(&m.write()); }
    }
    g.m = m;
    let asks = g.invited().map(|m| (format!("{}: {}", m.kind().title, m.kind().about), m.choices.iter().zip(m.kind().choices).map(|(v, c)| format!("{}: {}", c.label, c.values[*v as usize % c.values.len()].1)).collect::<Vec<_>>().join("    "), m.since + ASK - clock));
    o.board.ask(asks);
}

/// The player's own part of a match
fn play(g: &mut Games, f: &mut dyn Play, c: &mut Ctx, loading: &Loading) {
    let mut fade = false;
    match c.m.phase {
        Phase::Load => {
            c.hold = true;
            let ready = f.load(c);
            // the dark screen goes when the streets are there
            g.near += c.now.dt;
            let here = g.near > 0.4 && loading.ready(&c.s.town, c.now.at.as_vec3().xz(), 160.0) || g.near > 9.0;
            fade = !here;
            if ready && here && !g.told { g.told = true; c.tell(READY, 0, [0.0; 3]); }
            if g.told { let (n, all) = (c.m.present().filter(|m| m.reply == Reply::Ready).count(), c.m.present().count()); if all > 1 { c.show.count = format!("Tayyor: {n} / {all}"); } }
        }
        Phase::Play => {
            let left = -c.t();
            c.hold = left > 0.0;
            let n = if left > 0.0 { left.ceil() as i32 } else if left > -1.2 { 0 } else { -1 };
            if n != g.count && n <= 3 { g.count = n; match n { 1..=3 => c.s.tune(Tune::Count), 0 => c.s.tune(Tune::Go), _ => {} } }
            c.show.number = match n { 1..=3 => n.to_string(), 0 => "Ketdik!".into(), _ => String::new() };
            c.show.count.clear();
            f.step(c);
        }
        Phase::End => {
            c.show.number.clear();
            c.hold = true;
            f.step(c);
            if g.count != -9 { g.count = -9; let won = c.m.rows.first().is_some_and(|r| c.m.mates(r.id, c.me)); c.s.tune(if won { Tune::Win } else { Tune::Point }); }
            let rows = c.m.rows.iter().map(|r| Line { name: if r.id == 255 { String::new() } else { c.m.name(r.id).into() }, text: r.text.clone(), on: r.id == c.me, pay: if c.m.members.len() > 1 { r.pay } else { 0 } }).collect();
            let left = (c.m.since + SHOW - c.clock).max(0.0);
            fade = left < 0.4;
            c.board.result(&c.m.title, rows, left);
        }
        Phase::Ask => {}
    }
    c.show.fade = fade;
}

fn back(to: Option<Back>, c: &mut Ctx) {
    let Some(b) = to else { return };
    c.s.chase.scene = None;
    c.stand(b.at, b.heading);
    let sits = b.car.filter(|e| c.s.rides.get(*e).is_ok_and(|r| r.1.driver().is_none() && r.1.at_wheel.is_none() && !r.1.lies()));
    if let (Some(car), Ok(mut p)) = (sits, c.s.people.get_mut(c.now.hero)) { p.body.sit(Seat { car, n: 0 }); }
}

/// The referee: who takes part, and how one phase follows the other. True when everybody should hear of it at once
fn refer(g: &mut Games, heard: &[Word], clock: f64, me: u8, own: &str, names: &[(u8, String)]) -> bool {
    let mut changed = false;
    for w in heard.iter().filter(|w| w.what == START) {
        let mode = (w.n & 15) as usize;
        if g.m.is_some() || mode >= KINDS.len() { continue; }
        let kind = &KINDS[mode];
        let seed = (clock * 1000.0) as u32 ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |t| t.subsec_nanos());
        let mut m = Match { game: seed.max(1), mode: mode as u8, phase: Phase::Ask, since: clock, seed, choices: kind.choices.iter().enumerate().map(|(i, c)| (w.n >> (4 + 4 * i) & 15) as u8 % c.values.len() as u8).collect(), ..default() };
        m.members = std::iter::once((me, own.to_string())).chain(names.iter().cloned()).map(|(id, name)| Member { id, name, reply: if id == w.from { Reply::Yes } else { Reply::Asked }, ..default() }).collect();
        m.members.sort_by_key(|p| (p.reply != Reply::Yes, p.id));
        info!("{} asks for {} {:?}", w.from, kind.id, m.choices);
        g.m = Some(m);
        changed = true;
    }
    let Some(m) = &mut g.m else { return changed };
    let (playing, game) = (m.phase != Phase::Ask, m.game);
    for w in heard.iter().filter(|w| w.game == game) {
        let Some(p) = m.member_mut(w.from) else { continue };
        let to = match w.what { YES if !playing => Reply::Yes, NO if !playing => Reply::Gone, LEAVE => Reply::Gone, READY if playing && p.reply == Reply::Yes => Reply::Ready, _ => continue };
        if p.reply != to { p.reply = to; changed = true; }
    }
    // whoever has left the network has left the match
    for p in &mut m.members { if p.id != me && p.reply != Reply::Gone && !names.iter().any(|n| n.0 == p.id) { p.reply = Reply::Gone; changed = true; } }
    let kind = m.kind();
    match m.phase {
        Phase::Ask => if m.members.iter().all(|p| p.reply != Reply::Asked) || clock > m.since + ASK {
            m.members.retain(|p| p.reply == Reply::Yes);
            m.members.truncate(kind.max);
            (m.since, changed) = (clock, true);
            if m.members.len() < kind.min { (m.phase, m.title) = (Phase::End, "Yetarli odam yig‘ilmadi".into()); m.members.push(Member { id: me, reply: Reply::Yes, ..default() }); }
            else { m.sides(); m.phase = Phase::Load; m.start = clock + 1e6; }
        },
        Phase::Load => if m.present().all(|p| p.reply == Reply::Ready) || clock > m.since + m.load_time() { (m.phase, m.since, m.start, changed) = (Phase::Play, clock, clock + COUNT, true); },
        _ => {}
    }
    if m.phase != Phase::Ask && m.present().next().is_none() || m.phase == Phase::End && clock > m.since + if m.start == 0.0 { 2.0 } else { SHOW } { g.m = None; }
    changed
}

/// «1:23,4»
pub fn clock(s: f64) -> String { let t = (s.max(0.0) * 10.0).round() as u32; format!("{}:{:02},{}", t / 600, t / 10 % 60, t % 10) }

#[cfg(test)]
mod tests {
    use super::*;
    fn word(from: u8, game: u32, what: u8, n: i32) -> Word { Word { from, game, what, n, at: [0.0; 3] } }
    #[test]
    fn a_match_goes_its_way() {
        let mut g = Games::default();
        let names = [(1, "Bir".to_string()), (2, "Ikki".to_string()), (3, "Uch".to_string())];
        assert!(refer(&mut g, &[word(2, 0, START, 0 | 1 << 4 | 2 << 8)], 10.0, 0, "Men", &names));
        let game = g.m.as_ref().unwrap().game;
        assert_eq!(g.m.as_ref().unwrap().choices[..2], [1, 2]);
        // one says yes, one says no, one says nothing
        refer(&mut g, &[word(0, game, YES, 0), word(1, game, NO, 0)], 12.0, 0, "Men", &names);
        assert_eq!(g.m.as_ref().unwrap().phase, Phase::Ask);
        refer(&mut g, &[], 10.0 + ASK + 0.1, 0, "Men", &names);
        let m = g.m.as_ref().unwrap();
        assert_eq!((m.phase, m.members.iter().map(|p| p.id).collect::<Vec<_>>()), (Phase::Load, vec![2, 0]));
        refer(&mut g, &[word(0, game, READY, 0), word(2, game, READY, 0)], 40.0, 0, "Men", &names);
        assert_eq!((g.m.as_ref().unwrap().phase, g.m.as_ref().unwrap().start), (Phase::Play, 40.0 + COUNT));
        // the other one loses the network, then this one leaves: nobody is there any more
        refer(&mut g, &[], 50.0, 0, "Men", &names[..1]);
        assert!(!g.m.as_ref().unwrap().plays(2) && g.m.as_ref().unwrap().plays(0));
        refer(&mut g, &[word(0, game, LEAVE, 0)], 51.0, 0, "Men", &names[..1]);
        assert!(g.m.is_none());
    }
    #[test]
    fn too_few_do_not_begin() {
        let mut g = Games::default();
        refer(&mut g, &[word(0, 0, START, shared::games::SAFE as i32)], 1.0, 0, "Men", &[(1, "Bir".into())]);
        let game = g.m.as_ref().unwrap().game;
        refer(&mut g, &[word(1, game, NO, 0)], 2.0, 0, "Men", &[(1, "Bir".into())]);
        assert_eq!((g.m.as_ref().unwrap().phase, g.m.as_ref().unwrap().start), (Phase::End, 0.0));
        refer(&mut g, &[], 5.0, 0, "Men", &[]);
        assert!(g.m.is_none());
        // alone in a mode that needs nobody else it begins at once
        refer(&mut g, &[word(0, 0, START, 0)], 6.0, 0, "Men", &[]);
        assert_eq!(g.m.as_ref().unwrap().phase, Phase::Load);
    }
}
