//! The bank that can be robbed, again and again: a front with columns in the city, and behind its door a hall with people and a vault, far below the streets.
//! The same as public/city/bank/ of the site. `spot.rs`: where things are, `course.rs`: how it goes, `build.rs`: what is seen, `words.rs`: what is said, `sound.rs`: bell and drill.
//! Kept is only until when the bank is shut (`Save::bank`). Whatever happens inside, the player comes out on the street: dying, arrest, leaving the game.

mod build;
pub mod course;
mod sound;
pub mod spot;
mod words;

use crate::arms::{Control, Fighter, Hand, Violence, hold_of, kinds::PISTOL};
use crate::atlas::{Pin, icons::Icon};
use crate::city::Town;
use crate::look::{Solid, SkyLight, Sun};
use crate::missions::{Missions, actors::{Stage, flat, toward}, chime::Tune, hud::{Bar, Show}, marks::{AMBER, Mark}, mmss, save::{Save, som}};
use crate::people::{People, body::{Mode as Moving, OFFICER as COP, Pace, STREET, Want}, crowd::Passer, looks::{FOLK, OFFICER, WHO}};
use crate::phone::{Phone, Voice};
use crate::police::Police;
use crate::speaker::Speaker;
use crate::ui::Mode;
use bevy::ecs::system::SystemParam;
use bevy::math::DVec3;
use bevy::prelude::*;
use build::{Part, Shine};
use course::{CLOSED, Course, MOST, News, Now, Phase, Task, Verdict, WAVES};
use serde::{Deserialize, Serialize};
use shared::vault::DEEP;
use spot::{AT, CLERKS, ENTRY, GUARDS, GUESTS, INSIDE, NAME, PAD, SAFE, WAY};
use std::f32::consts::PI;

/// What is kept: until when the bank is shut, in seconds of play as `Save::shops` counts them
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Kept { until: f64 }
impl Kept {
    /// A clock that stands before the robbery is one of an older saved game: nobody waits longer than half an hour
    pub fn shut(&self, clock: f64) -> f64 { let left = self.until - clock; if left.is_finite() { left.clamp(0.0, CLOSED) } else { 0.0 } }
    fn close(&mut self, clock: f64) { self.until = clock + CLOSED; }
}

/// For trying the game out: walks in and does it by itself, one of the ways it can go
#[derive(Resource, Default, Clone, Copy, PartialEq, Debug)]
pub enum Trial { #[default] None, /// only stands before the door
    Stand, /// looks around, talks, and goes
    Look, /// all of it, and gets away
    Rob, /// stops in the middle and goes without a bag
    Leave, /// is shot by the guards
    Die, /// with the bag, and waits for the police
    Caught }
impl Trial { pub fn read(t: &str) -> Trial { match t { "look" => Trial::Look, "rob" => Trial::Rob, "leave" => Trial::Leave, "die" => Trial::Die, "caught" => Trial::Caught, _ => Trial::Stand } } }

#[derive(Clone, Copy, PartialEq)]
enum What { Clerk, Guard, Guest, Cop }
struct One { what: What, body: Option<Entity>, look: u8, at: DVec3, turn: f32, seed: u32, wait: f32, /// one shot wide of the player, then the next
    aside: DVec3, up: f32, grab: f32, /// an officer who has come in
    here: bool }
struct Fade { t: f32, done: bool, out: bool }

#[derive(Resource, Default)]
pub struct Bank {
    course: Option<Course>, /// bundles that were carried out and do not count yet
    bag: usize, fade: Option<Fade>, crew: Vec<One>, plan: Vec<[f64; 3]>, say: Option<(&'static str, f32)>, talk: usize, dice: u32, look: f32, wide: f32, ring: Option<Entity>, paces: Option<[f32; 3]>, shown: bool, loops: sound::Loops, tried: Tried,
}
#[derive(Default)]
struct Tried { t: f32, step: usize, begun: bool }
impl Bank {
    fn roll(&mut self) -> f32 { self.dice = self.dice.wrapping_mul(1664525).wrapping_add(1013904223); (self.dice >> 8) as f32 / 16777216.0 }
    fn between(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.roll() }
}

pub struct BankPlugin;
impl Plugin for BankPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Bank>().init_resource::<Trial>()
            .add_systems(Startup, build::begin)
            .add_systems(Update, build::made.run_if(resource_exists::<build::Making>))
            .add_systems(Update, found.run_if(resource_added::<Town>))
            .add_systems(Update, work.run_if(resource_exists::<Missions>).after(People::Think).after(crate::missions::play).before(People::Move).before(Control));
    }
}

fn found(mut commands: Commands, mut town: ResMut<Town>, mut bank: ResMut<Bank>, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut store: ResMut<Assets<Solid>>) {
    if !AT.inside(&town.city) { return; }
    let plan = build::plan();
    town.city.add_walls(&spot::walls());
    town.vault = build::vault(&plan);
    build::spawn(&mut commands, &plan, &mut meshes, &mut images, &mut store);
    bank.plan = plan.bundles;
    commands.spawn(Pin { name: NAME.into(), icon: Icon::Bank, colour: Icon::Bank.colour(), at: Some(Vec2::new(AT.x as f32, AT.z as f32)) });
}

type Rest<'w> = (Res<'w, State<Mode>>, Res<'w, Missions>, Res<'w, crate::phone::jobs::Jobs>, Res<'w, Speaker>, Res<'w, crate::ui::Settings>, Option<Res<'w, Shine>>, Res<'w, SkyLight>, Res<'w, crate::warm::Warm>);
/// What the bank changes of the game beside the people
#[derive(SystemParam)]
struct Desk<'w, 's> {
    save: ResMut<'w, Save>, show: ResMut<'w, Show>, voice: ResMut<'w, Voice>, police: ResMut<'w, Police>, phone: ResMut<'w, Phone>, hand: ResMut<'w, Hand>, trial: Res<'w, Trial>, violence: MessageReader<'w, 's, Violence>, fighters: Query<'w, 's, &'static mut Fighter>, eye: Query<'w, 's, Entity, With<Camera3d>>,
    parts: Query<'w, 's, (&'static Part, &'static mut Transform, &'static mut Visibility), (Without<Camera3d>, Without<Passer>, Without<Sun>)>, sun: Query<'w, 's, &'static mut Visibility, (With<Sun>, Without<Passer>, Without<Part>)>,
}

const DARK: f32 = 0.42;
/// Officers who have not come in yet are so high above the floor, over the ceiling
const WAIT: f64 = 14.0;
/// People in the hall are fetched when the player is so near
const CALL: f64 = 45.0;

fn who(id: &str) -> u8 { WHO.iter().position(|w| w.id == id && !w.police && !w.medic && w.age >= 18).unwrap_or(0).min(*FOLK - 1) as u8 }
fn inside_hall(at: DVec3) -> bool { at.y < DEEP + 30.0 }
fn deep([side, ahead]: [f64; 2]) -> DVec3 { let [x, z] = AT.point(side, ahead); DVec3::new(x, DEEP, z) }

fn work(mut s: Stage, mut bank: ResMut<Bank>, mut d: Desk, rest: Rest) {
    let (mode, missions, jobs, speaker, settings, shine, sky, warm) = &rest;
    let v = &mut *bank;
    let playing = *mode.get() == Mode::Playing;
    let hero = s.me.as_ref().map(|m| m.hero).filter(|_| playing);
    let person = hero.and_then(|h| s.people.get(h).ok().map(|p| (p.body.place, p.body.mode, p.body.alive, p.body.pinned)));
    let (Some(hero), Some((at, moving, alive, pinned))) = (hero, person) else { // the city was left
        if v.course.is_some() { v.quit(&mut s, &mut d, sky); }
        v.dismiss(&mut s);
        if let Some(e) = v.ring.take() { s.commands.entity(e).try_despawn(); }
        if v.fade.take().is_some() { d.show.fade = false; }
        (v.bag, v.paces) = (0, None);
        return;
    };
    let dt = s.time.delta_secs().min(0.1);
    if s.paused.0 || dt <= 0.0 { v.loops.set(speaker, [0.0; 2]); return; }
    if v.plan.is_empty() { return; } // a piece of the city without the bank
    v.dice ^= (dt * 1e6) as u32;
    let near = spot::reach(at.x, at.z);
    if let Some((_, t)) = &mut v.say { *t -= dt; if *t < 0.0 { v.say = None; } }

    // ---------- taken away from the hall by something else: death, arrest
    if v.course.is_some() && !inside_hall(at) {
        info!("bank: taken out of the hall");
        let lost = v.course.as_ref().is_some_and(|c| !c.taken.is_empty());
        v.quit(&mut s, &mut d, sky);
        if v.fade.take().is_some() { d.show.fade = false; }
        if lost { d.voice.tip(&mut d.show, "Xalta bankda qoldi. Pul o‘z yostig‘iga qaytdi", 5.0); }
    }

    // ---------- the dark picture in the door
    if let Some(f) = &mut v.fade {
        f.t += dt;
        let ready = f.out || shine.is_some() && v.crew.iter().filter(|q| q.what != What::Cop).all(|q| q.body.is_some()) || f.t > 9.0;
        if !f.done && !alive { v.fade = None; d.show.fade = false; }
        else if !f.done && f.t > DARK && ready {
            let out = f.out;
            (f.done, f.t) = (true, 0.0);
            if out { v.leave(&mut s, &mut d, sky, hero); } else { v.enter(&mut s, &mut d, shine.as_deref(), hero); }
            if let Ok(mut p) = s.people.get_mut(hero) { p.want = default(); }
            return;
        } else { // the first picture of the hall may take a moment
            let long = f.done && f.t > 0.25 && (warm.waiting() == 0 || f.t > 4.0);
            d.show.fade = !long;
            if long { v.fade = None; }
        }
        if let Ok(mut p) = s.people.get_mut(hero) { p.want = default(); }
        for k in [KeyCode::KeyE, KeyCode::KeyF] { s.keys.clear_just_pressed(k); }
    }

    let inside = v.course.is_some();
    let shut = d.save.bank.shut(d.save.shops.clock());
    let above = at.y > -1.0 && at.y < 3.0;
    let away = (at.x - AT.x).hypot(at.z - AT.z);

    // ---------- who is there, and the ring at the door
    v.look -= dt;
    if v.look <= 0.0 && !inside && v.fade.is_none() {
        v.look = 0.3;
        if v.crew.is_empty() && above && away < CALL && shut == 0.0 && d.police.stars == 0 { v.hire(); }
        else if !v.crew.is_empty() && away > CALL + 30.0 { v.dismiss(&mut s); }
        let ring = above && away < 90.0 && !missions.busy() && v.bag == 0;
        if ring && v.ring.is_none() { let [x, z] = AT.point(0.0, PAD); v.ring = Some(s.commands.spawn((Mark { blip: false, ..Mark::ring(Vec2::new(x as f32, z as f32), 0.95, 0.6, AMBER) }, Transform::default(), Visibility::default())).id()); }
        else if !ring && let Some(e) = v.ring.take() { s.commands.entity(e).try_despawn(); }
    }
    for q in &mut v.crew { if q.body.is_none() { // they wait for the player where they stand, far below
        q.body = s.person(q.look, if q.what == What::Cop { COP } else { STREET }, q.seed, q.at, q.turn);
        break;
    } }

    let mut keys = s.keys.just_pressed(KeyCode::KeyE) || s.pads.iter().any(|g| g.just_pressed(GamepadButton::DPadRight));
    let mut held = s.keys.pressed(KeyCode::KeyE) || s.pads.iter().any(|g| g.pressed(GamepadButton::DPadRight));
    if *d.trial != Trial::None && v.fade.is_none() && alive { (keys, held) = v.drill(dt, &mut s, &mut d, hero, at); }
    let walks = alive && moving == Moving::Walk && !pinned;

    // ---------- the door in the street
    let free = !s.cover.0 && !d.phone.is_open() && d.show.talk.is_none() && d.show.big.is_none() && v.fade.is_none() && !d.show.fade;
    if !inside && above && walks && free && near < 1.35 {
        let no = if missions.busy() { Some("Missiya vaqtida bank ishlamaydi") } else if jobs.on() { Some("Avval ishni tugating") } else if d.police.stars > 0 || d.police.holds() { Some("Eshik ichidan qulflandi: ortingizda politsiya") } else if v.bag > 0 { Some("Xaltangiz to‘la. Bir kunda ikki marta emas!") } else if shut > 0.0 { Some("Bank yopiq: pul sanalyapti") } else { None };
        if keys {
            s.keys.clear_just_pressed(KeyCode::KeyE);
            if let Some(t) = no { v.say = Some((t, 3.5)); s.tune(Tune::No); if shut > 0.0 { d.voice.tip(&mut d.show, &format!("Yana {} daqiqadan keyin keling", (shut / 60.0).ceil()), 3.5); } }
            else { if v.crew.is_empty() { v.hire(); } v.fade = Some(Fade { t: 0.0, done: false, out: false }); d.show.fade = true; s.tune(Tune::Shutter); }
        }
        if let Some(me) = &mut s.me { me.hint = Some(v.say.map_or("E: bankka kirish", |t| t.0)); }
    }

    // ---------- inside
    let mut volume = [0.0; 2];
    if inside {
        let loud = d.violence.read().filter(|f| f.by == hero).count() > 0;
        let mut ask = None;
        if walks && v.fade.is_none() { ask = v.ask(at); }
        if let Some((text, _)) = &ask && let Some(me) = &mut s.me { me.hint = Some(v.say.map_or(*text, |t| t.0)); }
        if keys { s.keys.clear_just_pressed(KeyCode::KeyE); }
        match ask.as_ref().map(|a| a.1) {
            Some(Do::Leave) if keys => { v.fade = Some(Fade { t: 0.0, done: false, out: true }); d.show.fade = true; s.tune(Tune::Shutter); }
            Some(Do::Clerk) if keys => { d.voice.say(&mut d.show, "Kassir", words::CLERK[v.talk % 7], 5.0); v.talk += 1; s.tune(Tune::Line); }
            Some(Do::Guard) if keys => { d.voice.say(&mut d.show, "Qorovul", words::GUARD[v.talk % 3], 5.0); v.talk += 1; s.tune(Tune::Line); }
            Some(Do::Safe) if keys => { d.voice.say(&mut d.show, "Siz", words::DOOR, 5.0); s.tune(Tune::Line); }
            _ => {}
        }
        if alive && v.fade.is_none() {
            let mut now = Now { aims: v.aims(&s, &d, hero), loud, held: held && walks, ..default() };
            (now.vault, now.bundle) = v.reach(at);
            let news = v.course.as_mut().unwrap().step(dt, now);
            for n in news { v.news(n, &mut s, &mut d, hero); }
        }
        v.people(dt, &mut s, &mut d, hero);
        let c = v.course.as_ref().unwrap();
        if c.phase == Phase::Open && v.wide < 1.0 { v.wide = (v.wide + dt / 1.8).min(1.0); s.town.vault.open = v.wide > 0.5; }
        for (part, mut t, mut seen) in &mut d.parts {
            let to = match part { Part::Door => { let to = build::door(v.wide); if *t != to { *t = to; } true } Part::Drill => { let to = build::drill(c.drill); if *t != to { *t = to; } matches!(c.phase, Phase::Drill | Phase::Jam) } Part::Bundle(i) => !c.taken.contains(i), Part::Hall => true };
            seen.set_if_neq(if !to { Visibility::Hidden } else if *part == Part::Hall { Visibility::Visible } else { Visibility::Inherited });
        }
        if c.started() && alive {
            let safe = deep(SAFE);
            volume = [0.05, if c.phase == Phase::Drill { 0.16 * (1.2 - flat(at, safe) as f32 / 26.0).clamp(0.25, 1.0) } else { 0.0 }];
            if let Some(t) = c.task(v.reach(at).0, v.reach(at).1) && c.work > 0.0 { s.holding.show(match t { Task::Set => "Parma o‘rnatilyapti", Task::Free => "Parma bo‘shatilyapti", Task::Take(_) => "Pul olinyapti" }, c.work); }
            // what is to be done, the clock and the bar
            let here = v.crew.iter().any(|q| q.what == What::Cop && q.here && q.body.and_then(|e| s.people.get(e).ok()).is_some_and(|p| p.body.alive));
            let n = c.taken.len();
            let text = match c.phase { Phase::Drill => "Parma ishlayapti".into(), Phase::Jam => "**Parma tiqilib qoldi!** E ni bosib turing".into(), Phase::Open if n >= MOST => "Xalta to‘la. **Eshikka yuguring!**".into(), Phase::Open => format!("Xaltada **{n} / {MOST}** bog‘lam"), _ => "Seyf eshigini **parmalang**".to_string() };
            let title = if here { "Politsiya ichkarida" } else if c.waves < WAVES { "Politsiya kirishiga" } else { "Politsiya tashqarida kutyapti" };
            d.show.goal = Some((title.into(), text, true));
            d.show.clock = (!here && c.waves < WAVES).then(|| (mmss(c.help), c.help < 15.0));
            d.show.bar = match c.phase { Phase::Alarm => None, Phase::Open => Some(Bar { label: "Xalta".into(), value: n as f32 / MOST as f32, colour: AMBER }), p => Some(Bar { label: "Parma".into(), value: c.drill, colour: if p == Phase::Jam { 0xff6a55 } else { AMBER } }) };
            v.shown = true;
        }
    } else {
        d.violence.clear();
        if v.bag > 0 && v.fade.is_none() {
            d.show.goal = Some(("Yulduzlar o‘chsa, pul sizniki".into(), format!("Xaltada **{} ta** bog‘lam", v.bag), true));
            v.shown = true;
            match course::verdict(alive, d.police.holds(), d.police.stars) {
                None => {}
                Some(Verdict::Lost) => { info!("bank: the bag is lost"); v.bag = 0; v.pace(&mut s, hero, 1.0); d.voice.tip(&mut d.show, if alive { "Xalta politsiyada qoldi. Dalil deb yozib qo‘yishdi" } else { "Xalta tushib qoldi" }, 5.0); }
                Some(Verdict::Paid) => {
                    let sum = course::pay(std::mem::take(&mut v.bag));
                    v.pace(&mut s, hero, 1.0);
                    d.save.feats.robbed += 1;
                    d.save.phone.book("Bankdan yechildi", sum as i64);
                    d.save.earn("bank", sum, None);
                    (d.show.money, d.show.plus) = (d.save.money, Some((sum, 5.0)));
                    s.tune(Tune::Cash);
                    d.voice.tip(&mut d.show, "Bank tunaldi", 5.0);
                    let k = (v.roll() * 4.0) as usize % 4;
                    d.phone.letter(NAME, words::LETTERS[k].replace("{}", &som(sum)));
                    info!("bank: paid {sum}");
                }
            }
            if v.bag > 0 { v.pace(&mut s, hero, course::slow(v.bag)); }
        }
    }
    if v.shown && v.bag == 0 && !v.course.as_ref().is_some_and(|c| c.started() && alive) { v.shown = false; (d.show.goal, d.show.clock, d.show.bar) = (None, None, None); }
    let k = settings.volume as f32 * settings.effects as f32 / 1e4;
    v.loops.set(speaker, volume.map(|x| x * k));
}

#[derive(Clone, Copy, PartialEq)]
enum Do { Leave, Clerk, Guard, Safe, Hold }

impl Bank {
    fn hire(&mut self) {
        let base = AT.heading as f32;
        for (what, list) in [(What::Clerk, &CLERKS[..]), (What::Guard, &GUARDS[..]), (What::Guest, &GUESTS[..])] {
            for q in list { let wait = self.between(0.0, 0.5); self.crew.push(One { what, body: None, look: who(q.0), at: deep([q.1, q.2]), turn: base + q.3, seed: self.crew.len() as u32 * 7 + 3, wait, aside: DVec3::ZERO, up: 0.0, grab: 0.0, here: true }); }
        }
    }
    fn dismiss(&mut self, s: &mut Stage) { for q in self.crew.drain(..) { if let Some(e) = q.body { s.commands.entity(e).try_despawn(); } } }
    fn pace(&mut self, s: &mut Stage, hero: Entity, k: f32) {
        let Ok(mut p) = s.people.get_mut(hero) else { return };
        if k == 1.0 { if let Some(was) = self.paces.take() { p.body.paces.0 = was; } return; }
        let was = *self.paces.get_or_insert(p.body.paces.0);
        p.body.paces.0 = [was[0], was[1] * k, was[2] * k];
    }

    /// Behind the dark picture: down into the hall
    fn enter(&mut self, s: &mut Stage, d: &mut Desk, shine: Option<&Shine>, hero: Entity) {
        let dice = [self.roll(), self.roll()];
        (self.course, self.wide, self.look) = (Some(Course::new(dice)), 0.0, 0.0);
        self.talk = (self.roll() * 21.0) as usize;
        s.town.vault.open = false;
        d.violence.clear();
        let face = AT.heading as f32 + PI;
        if let (Ok(mut f), Ok(mut p)) = (d.fighters.get_mut(hero), s.people.get_mut(hero)) { if d.hand.armed { d.hand.away(&mut f, &mut p.body); d.hand.list = 0.0; } }
        if let Ok(mut p) = s.people.get_mut(hero) { p.body.moved(deep(INSIDE), face); p.want = default(); }
        s.chase.behind(face);
        d.phone.close();
        d.phone.barred = Some("Bank ichida taksi ham, yangi ish ham yo‘q. Navbat bor, xolos.");
        d.police.sealed = true;
        if let (Ok(c), Some(l)) = (d.eye.single(), shine) { s.commands.entity(c).insert(l.0.clone()); }
        for mut v in &mut d.sun { *v = Visibility::Hidden; }
        d.voice.tip(&mut d.show, "E: kassir bilan gaplashish. Chiqish eshikdan", 5.0);
        if let Some(e) = self.ring.take() { s.commands.entity(e).try_despawn(); }
        info!("bank: inside, {} people", self.crew.len());
    }
    /// Nothing of the hall stays behind, however it was left
    fn quit(&mut self, s: &mut Stage, d: &mut Desk, sky: &SkyLight) {
        self.course = None;
        self.dismiss(s);
        s.town.vault.open = false;
        d.phone.barred = None;
        d.police.sealed = false;
        d.police.siege.clear();
        for (part, _, mut seen) in &mut d.parts { if *part == Part::Hall { seen.set_if_neq(Visibility::Hidden); } }
        if let Ok(c) = d.eye.single() { s.commands.entity(c).insert(sky.0.clone()); }
        for mut v in &mut d.sun { *v = Visibility::Inherited; }
        if let Some(h) = s.me.as_ref().map(|m| m.hero) { self.pace(s, h, 1.0); }
    }
    /// Out by the door. With money in the bag the chase begins, else it is simply over
    fn leave(&mut self, s: &mut Stage, d: &mut Desk, sky: &SkyLight, hero: Entity) {
        let Some(c) = &self.course else { return };
        let (n, was) = (c.taken.len(), c.started());
        let siege = posts(s);
        self.quit(s, d, sky);
        let [x, z] = AT.point(0.0, PAD - 0.4);
        let to = s.ground(x, z);
        if let Ok(mut p) = s.people.get_mut(hero) { p.body.moved(to, AT.heading as f32); p.want = default(); }
        s.chase.behind(AT.heading as f32);
        info!("bank: out with {n} bundles, the alarm {}", if was { "rang" } else { "was silent" });
        if n == 0 { return d.voice.tip(&mut d.show, if was { "Xaltasiz chiqdingiz. Bank buni maqtadi" } else { "Yana keling! Navbatingiz saqlanmaydi" }, 4.0); }
        self.bag = n;
        d.police.alarm(4, &format!("Xaltada {n} ta bog‘lam. Politsiyadan qutulsangiz, sizniki"));
        (d.police.siege, d.police.gather) = (siege, true);
    }

    /// By the door of the vault, and the nearest bundle that still lies there
    fn reach(&self, at: DVec3) -> (bool, Option<usize>) {
        let taken = self.course.as_ref().map_or(&[][..], |c| &c.taken);
        let gap = |i: usize| { let [x, z] = AT.point(self.plan[i][0], self.plan[i][2]); (x - at.x).hypot(z - at.z) };
        (flat(deep(SAFE), at) < 1.5, (0..self.plan.len()).filter(|i| !taken.contains(i) && gap(*i) < 1.35).min_by(|a, b| gap(*a).total_cmp(&gap(*b))))
    }
    /// What E does here
    fn ask(&self, at: DVec3) -> Option<(&'static str, Do)> {
        let c = self.course.as_ref()?;
        let (vault, bundle) = self.reach(at);
        if let Some(t) = c.task(vault, bundle) { return Some((match t { Task::Set => "E ni bosib turing: parmani o‘rnatish", Task::Free => "E ni bosib turing: parmani bo‘shatish", Task::Take(_) => "E ni bosib turing: pulni olish" }, Do::Hold)); }
        if flat(deep([0.0, 0.0]), at) < 2.3 { return Some((if c.taken.is_empty() { "E: chiqish" } else { "E: xalta bilan qochish" }, Do::Leave)); }
        if c.started() { return None; }
        if CLERKS.iter().any(|q| flat(deep([q.1, -9.9]), at) < 1.5) { return Some(("E: kassir bilan gaplashish", Do::Clerk)); }
        if GUARDS.iter().any(|q| flat(deep([q.1, q.2]), at) < 1.9) { return Some(("E: qorovul bilan gaplashish", Do::Guard)); }
        vault.then_some(("E: seyfga qarash", Do::Safe))
    }
    /// A weapon that is pointed while somebody is before it
    fn aims(&self, s: &Stage, d: &Desk, hero: Entity) -> bool {
        if !d.hand.armed || !d.fighters.get(hero).is_ok_and(|f| f.arm().grip.is_some_and(|g| g.gun())) || !s.people.get(hero).is_ok_and(|p| p.body.hold.as_ref().is_some_and(|h| h.aiming)) { return false; }
        let ahead = d.hand.ahead.normalize_or(Vec3::Z);
        self.crew.iter().filter_map(|q| s.people.get(q.body?).ok()).any(|p| p.body.alive && { let to = (p.body.place + DVec3::Y * 1.2).as_vec3() - d.hand.eye; to.dot(ahead) > 0.8 * to.length() })
    }

    fn news(&mut self, n: News, s: &mut Stage, d: &mut Desk, hero: Entity) {
        info!("bank: {n:?}");
        match n {
            News::Alarm => {
                let clock = d.save.shops.clock();
                d.save.bank.close(clock);
                d.save.write();
                d.police.alarm(3, "Signalizatsiya! Politsiya bankni o‘rayapti");
                d.police.siege = posts(s);
                let k = (self.roll() * 3.0) as usize % 3;
                d.voice.say(&mut d.show, "Kassir", words::ALARM[k], 4.0);
                s.tune(Tune::Warn);
                for i in 0..self.crew.len() { let w = if self.crew[i].what == What::Guard { self.between(1.4, 2.2) + (i % 2) as f32 * 0.9 } else { self.between(0.0, 0.5) }; self.crew[i].wait = w; }
                for i in 0..2 { self.crew.push(One { what: What::Cop, body: None, look: *OFFICER, at: deep(ENTRY[i]) + DVec3::Y * WAIT, turn: AT.heading as f32 + PI, seed: 90 + i as u32, wait: 1.0, aside: DVec3::ZERO, up: 0.0, grab: 0.0, here: false }); }
            }
            News::Set => { s.tune(Tune::Wrench); d.voice.tip(&mut d.show, "Parma tiqilib qolsa, E bilan bo‘shating", 5.0); }
            News::Jam => s.tune(Tune::No),
            News::Freed => s.tune(Tune::Wrench),
            News::Open => { s.tune(Tune::Shutter); s.tune(Tune::Point); d.voice.tip(&mut d.show, "Seyf ochildi! Pul bog‘lamlarini oling", 4.0); }
            News::Take => {
                let n = self.course.as_ref().map_or(0, |c| c.taken.len());
                s.tune(Tune::Tick);
                self.pace(s, hero, course::slow(n));
                if n == 1 { d.voice.tip(&mut d.show, "Xalta to‘lgan sari sekinroq yugurasiz", 4.0); }
            }
            News::Help => { // two officers by the door; again when the first lie on the floor
                let mut came = false;
                for i in 0..self.crew.len() {
                    if self.crew[i].what != What::Cop { continue; }
                    let Some(e) = self.crew[i].body else { continue };
                    let wait = self.between(0.8, 1.5);
                    let Ok(mut p) = s.people.get_mut(e) else { continue };
                    if self.crew[i].here && p.body.alive { continue; }
                    p.body.stand(deep(ENTRY[self.crew[i].seed as usize % 2]), AT.heading as f32 + PI);
                    let q = &mut self.crew[i];
                    (q.here, q.wait, q.grab) = (true, wait, 0.0);
                    came = true;
                }
                if came { d.voice.tip(&mut d.show, "Politsiyachilar ichkariga kirdi!", 4.0); s.tune(Tune::Shutter); } else if let Some(c) = &mut self.course { c.help = c.help.min(4.0); c.waves -= 1; } // not there yet: a little later
            }
        }
    }

    fn people(&mut self, dt: f32, s: &mut Stage, d: &mut Desk, hero: Entity) {
        let Ok(h) = s.people.get(hero) else { return };
        let (at, alive, chest, armed, caught) = (h.body.place, h.body.alive, h.body.chest(), d.hand.armed, d.police.holds());
        let on = self.course.as_ref().is_some_and(Course::started);
        for i in 0..self.crew.len() {
            let (roll, wild) = ([self.roll(), self.roll(), self.roll(), self.roll()], self.between(0.9, 1.6));
            let q = &mut self.crew[i];
            let Some(e) = q.body else { continue };
            let Ok(mut p) = s.people.get_mut(e) else { continue };
            let p = &mut *p;
            p.want = Want { pace: Pace::Walk, ..default() };
            let b = &mut p.body;
            if q.what == What::Cop && !q.here { (b.pinned, b.place.y, b.up_speed) = (true, DEEP + WAIT, 0.0); continue; } // they wait above the ceiling
            if q.what == What::Cop { b.pinned = false; }
            if !b.alive || b.mode != Moving::Walk { if let Ok(mut f) = d.fighters.get_mut(e) { f.face = None; hold_of(b).aiming = false; } continue; }
            let place = b.place;
            let gap = flat(place, at);
            let eyes = Some(at + DVec3::Y * 1.55);
            if !matches!(q.what, What::Guard | What::Cop) || !on { // an ordinary day, or hands up
                q.wait -= dt;
                if on && q.wait < 0.0 { q.up = (q.up + dt * 3.0).min(1.0); }
                b.yields = q.up;
                (p.want.face, p.want.look_at) = (Some(q.turn), if gap < 2.6 || on { eyes } else { None });
                continue;
            }
            // somebody with a pistol
            let Ok(mut f) = d.fighters.get_mut(e) else { s.commands.entity(e).try_insert(Fighter::default()); b.health = b.health.max(100.0); continue };
            if f.id != PISTOL { f.equip(PISTOL); }
            let sees = alive && !caught && s.town.vault.sees([place.x, place.z], [at.x, at.z]);
            let shoots = sees && gap < 24.0 && (q.what == What::Guard || armed && gap < 16.0);
            let stop = if q.what == What::Guard { if shoots { 99.0 } else { 5.0 } } else if shoots { 9.0 } else { 1.2 };
            hold_of(b).aiming = shoots;
            if shoots {
                hold_of(b).target = chest + q.aside;
                f.face = Some(toward(place, at));
                f.bag[PISTOL as usize] = f.bag[PISTOL as usize].map(|l| crate::arms::Load { spare: 60, ..l });
                q.wait -= dt;
                if q.wait <= 0.0 && !f.loading() { // most of it goes past the shoulder
                    f.trigger = true;
                    let good = if q.what == What::Guard { 0.24 } else { 0.27 } * (1.25 - gap as f32 / 26.0).clamp(0.35, 1.0);
                    let (side, up) = (if roll[1] < 0.5 { -1.0 } else { 1.0 } * (0.75 + 0.55 * roll[2]) as f64, (0.8 * roll[3] - 0.1) as f64);
                    let way = (at - place) / gap.max(0.1);
                    // where the next one goes
                    q.aside = if roll[0] < good { DVec3::ZERO } else { DVec3::new(way.z * side, up, -way.x * side) };
                    q.wait = wild;
                }
            } else { f.face = None; if q.wait < 0.6 { q.wait = 0.6; } }
            if alive && !caught && gap > stop { p.want.go = way_to(&s.town.vault, place, at); p.want.pace = Pace::Run; }
            else if !shoots { p.want.face = Some(toward(place, at)); }
            p.want.look_at = eyes;
            if q.what == What::Cop && alive && gap < 1.7 && sees && !armed { q.grab += dt; if q.grab > 1.0 { q.grab = -3.0; d.police.sealed = false; d.police.nab = true; } } else { q.grab = q.grab.min(0.0); }
        }
        // nobody walks through them
        let all: Vec<DVec3> = self.crew.iter().filter(|q| q.here).filter_map(|q| s.people.get(q.body?).ok()).filter(|p| p.body.alive && p.body.mode == Moving::Walk).map(|p| p.body.place).collect();
        if let Ok(mut h) = s.people.get_mut(hero) && h.body.mode == Moving::Walk { for a in all { let b = &mut h.body; let (x, z) = (b.place.x - a.x, b.place.z - a.z); let l = x.hypot(z); if l < 0.5 && l > 0.01 { b.place.x += x / l * (0.5 - l); b.place.z += z / l * (0.5 - l); } } }
    }

    /// Plays by itself: E just pressed, and held
    fn drill(&mut self, dt: f32, s: &mut Stage, d: &mut Desk, hero: Entity, at: DVec3) -> (bool, bool) {
        let what = *d.trial;
        if what == Trial::Stand { return (false, false); }
        let t = &mut self.tried;
        t.t += dt;
        if (what == Trial::Rob || what != Trial::Die && inside_hall(at)) && let Ok(mut p) = s.people.get_mut(hero) { p.body.health = 100.0; } // it plays with few pictures a second
        let began = t.t;
        let next = |t: &mut Tried| { info!("bank: the trial goes on to step {} after {began:.1} s", t.step + 1); t.step += 1; t.t = 0.0; };
        let street = |p: [f64; 2]| { let [x, z] = AT.point(p[0], p[1]); DVec3::new(x, 0.0, z) };
        let inside = self.course.is_some();
        let phase = self.course.as_ref().map_or(Phase::Calm, |c| c.phase);
        let (mut go, mut tap, mut hold, mut run) = (None, false, false, false);
        match (inside, t.step) {
            (false, 0) => { if !t.begun { t.begun = true; s.chase.behind(AT.heading as f32 + PI); if let Ok(mut p) = s.people.get_mut(hero) { p.body.stand(street([0.0, 9.0]), AT.heading as f32 + PI); } if d.save.money == 0 { d.save.trial(1000); } } go = Some(street([0.0, 0.8])); if flat(at, street([0.0, 0.8])) < 0.5 { tap = true; } }
            (true, 0) => next(t),
            (true, 1) => { if what == Trial::Look { go = Some(deep([0.6, -9.7])); if flat(at, deep([0.6, -9.7])) < 0.9 { tap = t.t % 3.0 < dt; if t.t > 11.0 { next(t); t.step = 9; } } } else { go = Some(deep([0.0, -4.0])); if flat(at, deep([0.0, -4.0])) < 0.5 { next(t); } } }
            (true, 2) => { // the guards
                let foe = self.crew.iter().filter(|q| matches!(q.what, What::Guard | What::Cop) && q.here).filter_map(|q| s.people.get(q.body?).ok()).filter(|p| p.body.alive).map(|p| p.body.chest()).min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)));
                let lazy = what == Trial::Die && phase != Phase::Calm;
                let done = foe.is_none();
                if let (Some(foe), Ok(mut p), Ok(mut f)) = (foe.filter(|_| !lazy), s.people.get_mut(hero), d.fighters.get_mut(hero)) {
                    d.hand.armed = true;
                    if f.id != PISTOL { f.equip(PISTOL); }
                    let way = foe - at;
                    f.face = Some((way.x as f32).atan2(way.z as f32));
                    let to = foe - d.hand.eye.as_dvec3(); // the crosshair of the camera on the chest
                    s.chase.look((to.x as f32).atan2(to.z as f32), -(to.y as f32).atan2(to.xz().length() as f32));
                    if t.t % 5.0 < dt { f.give(PISTOL); }
                    let h = hold_of(&mut p.body);
                    (h.target, h.aiming) = (foe, true);
                    f.trigger = t.t > 1.2 && t.t % 0.35 < dt;
                }
                if done { if let (Ok(mut p), Ok(mut f)) = (s.people.get_mut(hero), d.fighters.get_mut(hero)) { hold_of(&mut p.body).aiming = false; f.face = None; } next(t); if what == Trial::Leave { t.step = 9; } }
            }
            (true, k @ 3..=6) => { let to = deep([WAY[0], WAY[1], WAY[2], SAFE][k - 3]); go = Some(to); run = k < 6; if flat(at, to) < 0.5 { next(t); } }
            (true, 7) => { hold = matches!(phase, Phase::Alarm | Phase::Jam); if phase == Phase::Open && self.wide >= 1.0 { next(t); } }
            (true, 8) => { // the bundles, the nearest first
                let c = self.course.as_ref().unwrap();
                let left = (0..self.plan.len()).filter(|i| !c.taken.contains(i)).map(|i| { let p = self.plan[i]; let p = [if p[0] < 3.0 { p[0] + 1.0 } else if p[0] > 11.0 { p[0] - 1.0 } else { p[0] }, if p[2] < -27.0 { p[2] + 1.0 } else { p[2] }]; deep(p) }).min_by(|a, b| flat(*a, at).total_cmp(&flat(*b, at)));
                let some = c.taken.len() >= if what == Trial::Rob { MOST } else { 4 };
                match left { Some(to) if !some => { let to = if s.town.vault.local(at.x, at.z)[1] > -19.9 { deep(WAY[4]) } else { to }; hold = self.reach(at).1.is_some(); if !hold { go = Some(to); } } _ => next(t) }
            }
            (true, _) => { // back to the door
                let to = deep([0.0, -1.3]);
                go = Some(if s.town.vault.sees([at.x, at.z], [to.x, to.z]) && s.town.vault.local(at.x, at.z)[1] > -10.4 { to } else { at + { let w = way_to(&s.town.vault, at, to); DVec3::new(w.x as f64, 0.0, w.y as f64) } * 2.0 });
                run = true;
                if flat(at, to) < 0.7 { tap = t.t % 1.0 < dt; }
            }
            (false, _) => { // a robber who gets away is one whom the trial lets go after a while
                if self.bag > 0 && what == Trial::Rob && t.step < 90 { t.step = 90; t.t = 0.0; }
                if t.step == 90 { go = Some(street([14.0, 16.0])); run = true; if t.t > 9.0 { t.step = 91; info!("bank: the trial calls the police off, {} stars", d.police.stars); d.police.clear(); } }
                if self.bag > 0 && what == Trial::Caught && let (Ok(mut p), Ok(mut f)) = (s.people.get_mut(hero), d.fighters.get_mut(hero)) && d.hand.armed { d.hand.away(&mut f, &mut p.body); }
            }
        }
        if let (Some(to), Ok(mut p)) = (go, s.people.get_mut(hero)) { let w = (to - at).as_vec3().xz(); p.want.go = w.normalize_or_zero(); p.want.pace = if run { Pace::Run } else { Pace::Walk }; if inside && !d.hand.armed || !inside { s.chase.behind(w.x.atan2(w.y)); } }
        (tap, hold)
    }
}

/// Straight to a place, or to the next of the points between two rooms
fn way_to(v: &shared::vault::Vault, from: DVec3, to: DVec3) -> Vec2 {
    let mut goal = to;
    if !v.sees([from.x, from.z], [to.x, to.z]) {
        let (a, b) = (v.local(from.x, from.z)[1], v.local(to.x, to.z)[1]);
        let down = b < a;
        let next = |w: &&[f64; 2]| (w[1] - a) * if down { -1.0 } else { 1.0 } > 0.5 && flat(deep(**w), from) > 0.5;
        if let Some(w) = if down { WAY.iter().find(next) } else { WAY.iter().rev().find(next) } { goal = deep(*w); }
    }
    (goal - from).as_vec3().xz().normalize_or_zero()
}

/// Places for the police cars in the street before the bank: x, z, heading
fn posts(s: &Stage) -> Vec<[f64; 3]> {
    let [x, z] = AT.point(0.0, 9.0);
    let Some([x, z, h]) = s.town.city.place_on_road(x, z) else { return Vec::new() };
    let (sn, cs) = h.sin_cos();
    [-9.0, 8.0, -18.0, 17.0].iter().enumerate().map(|(i, k)| { let side = if i % 2 == 1 { 1.0 } else { -1.0 } * 1.6; [x + sn * k + cs * side, z + cs * k - sn * side, h + if i % 2 == 1 { 0.9 } else { -0.9 }] }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bank_is_shut_for_half_an_hour_and_old_games_open_it() {
        let mut k = Kept::default();
        assert_eq!(k.shut(0.0), 0.0);
        k.close(500.0);
        assert_eq!((k.shut(500.0), k.shut(1400.0), k.shut(2400.0)), (1800.0, 900.0, 0.0));
        assert_eq!(k.shut(0.0), 1800.0);
        let s: Save = serde_json::from_str(r#"{"money": 7}"#).unwrap();
        assert_eq!(s.bank, Kept::default());
        let s: Save = serde_json::from_str(r#"{"money": 7, "bank": "?"}"#).unwrap();
        assert_eq!((s.money, s.bank), (7, Kept::default()));
        let mut s = Save::default();
        s.bank.close(20.0);
        assert_eq!(serde_json::from_slice::<Save>(&serde_json::to_vec(&s).unwrap()).unwrap().bank, s.bank);
    }

    /// From every corner of the bank one comes to every other one
    #[test]
    fn whoever_walks_finds_the_way() {
        let mut v = build::vault(&build::plan());
        v.open = true;
        let ends = [INSIDE, ENTRY[0], [-7.0, -5.0], [8.6, -5.0], SAFE, [6.0, -21.0], [10.8, -26.0], [2.8, -24.0]];
        for a in ends { for b in ends {
            let (mut p, to, mut n) = (deep(a), deep(b), 0);
            while flat(p, to) > 1.2 && n < 4000 {
                n += 1;
                let w = way_to(&v, p, to);
                p += DVec3::new(w.x as f64, 0.0, w.y as f64) * 0.03;
                if let Some(h) = v.collide(p.x, p.z, 0.27, DEEP + 0.9) { (p.x, p.z) = (h.x, h.z); }
            }
            assert!(n < 4000, "{a:?} to {b:?}: stuck at {:?}", v.local(p.x, p.z));
        } }
    }
}
