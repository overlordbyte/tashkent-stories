//! Work: driving a taxi and carrying food and parcels. Kitchens, customers and prices of the courier are those of the browser game (`courier/job.js`).
//! The people of a job are only on this player's own computer, as in the missions. A mission that begins ends the job politely.

use super::{Apps, Page, Phone, Row, Trial, Voice, apps::{FAMOUS, MARKETS, Spot}, words::{CLIENTS, CRASHES, FARES, JOLTS, SHOPS}};
use crate::car::Ride;
use crate::missions::{Missions, actors::{Actor, Blow, Kerb, Speech, Stage, flat}, chime::Tune, hud::{Bar, Show}, marks::{AMBER, BLUE, Mark, RED}, metres, mmss, save::{Save, som}};
use crate::people::{Dice, People, body::{Mode as Moving, Pace, Seat}, looks::WHO};
use crate::ui::Mode;
use crate::way::Way;
use bevy::math::DVec3;
use bevy::prelude::*;
use shared::nav::Nav;
use shared::pilot::{Do, Other, Own, Pilot};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Taxi, Courier }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Leg { /// nothing yet
    #[default] Seek, /// asked: yes or no
    Offer, /// to the passenger or the shop
    Fetch, /// with the passenger or the parcel
    Carry }

/// One order. `who`: number in FARES or SHOPS; `to_who`: in CLIENTS
struct Order { who: usize, to_who: usize, from: Kerb, to: Kerb, name: String, /// metres and seconds from the one to the other
    far: f64, par: f32, foot: bool }

#[derive(Resource)]
pub struct Jobs {
    kind: Option<Kind>, leg: Leg, t: f32, order: Option<Order>, /// orders without a loss, all of this job, and what they brought
    streak: u32, count: u32, sum: u64, /// 1 is whole: the mood of the passenger, or the food
    mood: f32, left: f32, late: bool, blow: Blow, speed: Vec3, push: f32, warned: f32, said: usize, away: f32, idle: f32, actor: Option<Actor>, going: Vec<(Actor, f32)>, marks: Vec<Entity>, goal: Option<(String, String, bool)>, old: Option<(String, String, bool)>, act: &'static str, last: Option<Entity>, dice: Dice, recent: [usize; 2], test: Tester,
    /// asked for in the telephone
    wish: Option<Wish>,
}
impl Default for Jobs { fn default() -> Self { Jobs { kind: None, leg: Leg::Seek, t: 0.0, order: None, streak: 0, count: 0, sum: 0, mood: 1.0, left: 0.0, late: false, blow: default(), speed: Vec3::ZERO, push: 0.0, warned: 0.0, said: 0, away: 0.0, idle: 0.0, actor: None, going: Vec::new(), marks: Vec::new(), goal: None, old: None, act: "", last: None, dice: Dice::new(5), recent: [99; 2], test: default(), wish: None } } }
impl Jobs { pub fn on(&self) -> bool { self.kind.is_some() } }
#[derive(Clone, Copy, PartialEq)]
enum Wish { Begin(Kind), Skip, End }

pub fn plugin(app: &mut App) { app.init_resource::<Jobs>().add_systems(Update, (page.in_set(Apps), work.after(Apps).after(crate::missions::play).before(People::Move).before(crate::arms::Control)).chain().run_if(resource_exists::<Missions>)); }

// ---------- what it brings

fn round(v: f64) -> u64 { ((v / 500.0).round() * 500.0).max(0.0) as u64 }
/// A ride: the whole pay, and the tip in it. `left`: share of the time that was left
pub fn fare(far: f64, mood: f32, left: f32, streak: u32) -> (u64, u64) {
    let road = (12000.0 + far * 17.0).max(24000.0);
    let tip = (mood * mood * 14000.0 + mood * left.clamp(0.0, 1.0) * 8000.0) as f64;
    let all = (road * (1.0 + 0.06 * streak.min(8) as f64) + tip).clamp(25000.0, 120000.0);
    (round(all), round(tip))
}
/// A delivery, after `payFor` of the browser game. `left`: seconds that were left
pub fn delivery(far: f64, whole: f32, left: f32, late: bool, streak: u32) -> (u64, u64) {
    let road = 14000.0 + far * 21.0;
    let tip = if late { 0.0 } else { round(whole as f64 * 12000.0 + (left.max(0.0) as f64 * 300.0).min(18000.0)) as f64 };
    let all = road * (0.55 + 0.45 * whole as f64) * if late { 0.6 } else { 1.0 + 0.05 * streak.min(8) as f64 } + tip;
    (round(all.clamp(10000.0, 90000.0)), tip as u64)
}

// ---------- the app

fn page(mut phone: ResMut<Phone>, mut jobs: ResMut<Jobs>, s: Stage, missions: Res<Missions>) {
    const ID: &str = "ish";
    if !phone.shows(ID) { return; }
    if phone.asks(ID) {
        let p = match jobs.kind {
            None => Page { title: "Ish".into(), note: "Bugun kim bo‘lamiz?".into(), rows: vec![Row::new("Taksi haydovchisi").small("Yo‘lovchilarni manziliga eltasiz. Yumshoq haydasangiz, choychaqa ham bor").right("25-120 ming"), Row::new("Kuryer").small("Taom, gul, kitob. Mashinada yoki yaqin joyga piyoda").right("25-90 ming")] },
            Some(k) => {
                let mut rows = vec![Row::new("Ishni tugatish").small("Pul hisobingizda qoladi")];
                if jobs.order.is_some() { rows.push(Row::new("Boshqa buyurtma").small("Bundan voz kechasiz, ketma-ketlik bonusi yo‘qoladi")); }
                Page { title: if k == Kind::Taxi { "Taksi haydovchisi" } else { "Kuryer" }.into(), note: format!("Bajarildi: {}, topildi: {}. Ketma-ket: {}", jobs.count, som(jobs.sum), jobs.streak), rows }
            }
        };
        phone.page(p);
    }
    let Some(i) = phone.picked(ID) else { return };
    if jobs.on() { jobs.wish = Some(if i == 0 { Wish::End } else { Wish::Skip }); phone.close(); return; }
    let kind = if i == 0 { Kind::Taxi } else { Kind::Courier };
    let Some(me) = &s.me else { return };
    if missions.busy() { phone.say("Avval topshiriqni bitiring. Ikki ish birga yurmaydi."); return; }
    if s.people.get(me.hero).is_ok_and(|p| p.body.place.y < -0.5) { phone.say("Yer ostida buyurtma yo‘q. Aloqa ham zo‘rg‘a yetyapti."); return; }
    if kind == Kind::Taxi {
        let seats = me.drives.and_then(|c| s.rides.get(c).ok()).map(|r| r.1.cabin.seats.len());
        if seats.is_none() { phone.say("Mashinasiz taksi, bu shunchaki piyoda odam. Avval rulga o‘tiring."); return; }
        if me.drives.and_then(|c| s.rides.get(c).ok()).is_some_and(|r| r.1.pedals().is_some()) { phone.say("Velosipedda taksi bo‘lmaydi. Mashina kerak."); return; }
        if seats < Some(2) { phone.say("Bu mashinada yo‘lovchi joyi yo‘q. Tomida o‘tirishga hech kim rozi emas."); return; }
    }
    jobs.wish = Some(Wish::Begin(kind));
    phone.close();
}

// ---------- the work itself

/// The player in this step
#[derive(Clone, Copy)]
struct Now { dt: f32, clock: f32, hero: Entity, at: DVec3, mode: Moving, alive: bool, seated: bool, car: Option<Wheels> }
#[derive(Clone, Copy)]
struct Wheels { e: Entity, at: DVec3, heading: f64, v: Vec3, speed: f64 }
struct Out<'a> { show: &'a mut Show, voice: &'a mut Voice, way: &'a mut Way, save: &'a mut Save }

fn work(mut s: Stage, mut jobs: ResMut<Jobs>, (mut show, mut voice, mut way, mut save): (ResMut<Show>, ResMut<Voice>, ResMut<Way>, ResMut<Save>), (missions, police): (Res<Missions>, Res<crate::police::Police>), mode: Res<State<Mode>>, trial: Res<Trial>) {
    let j = &mut *jobs;
    let mut o = Out { show: &mut show, voice: &mut voice, way: &mut way, save: &mut save };
    let Some((hero, drives)) = s.me.as_ref().map(|m| (m.hero, m.drives)) else {
        if j.on() || !j.going.is_empty() { j.finish(&mut s, &mut o); for (a, _) in std::mem::take(&mut j.going) { s.dismiss(a); } }
        return;
    };
    if *mode.get() != Mode::Playing || s.paused.0 { return; }
    let dt = s.time.delta_secs();
    if dt <= 0.0 { return; }
    if !j.going.is_empty() { j.leave(&mut s, hero, dt); }
    if !j.on() && j.wish.is_none() && trial.job.is_none() { return; }
    let Ok((at, moving, alive)) = s.people.get(hero).map(|p| (p.body.place, p.body.mode, p.body.alive)) else { return };
    if drives.is_some() { j.last = drives; }
    let own = s.me.as_ref().map(|m| m.own);
    let car = drives.or(j.last).filter(|c| s.rides.contains(*c)).or(own).and_then(|c| s.rides.get(c).ok()).map(|(e, r, _)| { let v = &r.vehicle; Wheels { e, at: v.place, heading: v.heading as f64, v: v.speed, speed: v.speed.dot(r.turn * Vec3::Z) as f64 } });
    let now = Now { dt, clock: s.time.elapsed_secs(), hero, at, mode: moving, alive, seated: drives.is_some() && moving == Moving::Seat, car };
    if let Some(t) = &trial.job { j.test(&mut s, now, &missions.nav, t); }
    match j.wish.take() {
        Some(Wish::Begin(k)) if !j.on() => j.begin(&mut s, &mut o, k, now),
        Some(Wish::End) if j.on() => { let t = j.total(); o.voice.tip(o.show, &t, 6.0); j.finish(&mut s, &mut o); }
        Some(Wish::Skip) if j.on() => j.lose(&mut s, &mut o, "Dispetcher", "Buyurtma bekor. Mayli, taomni o‘zimiz yeymiz.", "Buyurtma bekor. Yo‘lovchi piyoda ketdi, sog‘liqqa foydali."),
        _ => {}
    }
    if !j.on() { return; }
    if missions.busy() {
        let t = format!("Topshiriq muhimroq. {}", j.total());
        j.finish(&mut s, &mut o);
        if !o.show.tip.is_empty() { return; }
        o.voice.tip(o.show, &t, 5.0);
        return;
    }
    if police.holds() { let t = format!("Ish to‘xtadi, hozir politsiya bilan suhbat. {}", j.total()); o.voice.tip(o.show, &t, 6.0); j.finish(&mut s, &mut o); return; }
    if !alive { let t = format!("Ish to‘xtadi, avval sog‘ayib oling. {}", j.total()); o.voice.tip(o.show, &t, 6.0); j.finish(&mut s, &mut o); return; }
    j.step(&mut s, &mut o, now, &missions.nav);
}

/// The point beside a car that somebody at `from` comes to
fn beside(r: &Ride, from: DVec3) -> DVec3 {
    let q = r.vehicle.inside(from);
    let half = Vec2::new(r.cabin.size.x, r.cabin.size.y) / 2.0;
    r.vehicle.outside(if q.x.abs() - half.x > q.z.abs() - half.y { Vec3::new((half.x + 0.6) * q.x.signum(), 0.0, q.z.clamp(-half.y * 0.6, half.y * 0.6)) } else { Vec3::new(q.x.clamp(-half.x, half.x), 0.0, (half.y + 0.6) * q.z.signum()) })
}
fn look(id: &str) -> u8 { WHO.iter().position(|w| w.id == id).unwrap_or(0) as u8 }

impl Jobs {
    fn total(&self) -> String { if self.count == 0 { "Bugun hali hech narsa topilmadi, lekin tajriba oshdi.".into() } else { format!("Bajarildi: {} ta buyurtma, topildi: {}.", self.count, som(self.sum)) } }
    fn to(&mut self, l: Leg) { info!("job: {l:?}"); (self.leg, self.t) = (l, 0.0); }
    /// The words at the top are written anew only when they change
    fn goal(&mut self, o: &mut Out, title: &str, text: String) { let g = (title.to_string(), text, true); if self.goal.as_ref() != Some(&g) { o.show.goal = Some(g.clone()); self.goal = Some(g); } }
    fn clear_marks(&mut self, s: &mut Stage) { for e in self.marks.drain(..) { s.commands.entity(e).try_despawn(); } }
    fn mark(&mut self, s: &mut Stage, o: &mut Out, k: Kerb, colour: u32) {
        self.clear_marks(s);
        self.marks.push(s.commands.spawn((Mark::ring(Vec2::new(k.x as f32, k.z as f32), 4.2, 2.4, colour), Transform::from_xyz(k.x as f32, 0.0, k.z as f32), Visibility::default())).id());
        o.way.job = Some([k.x, k.z]);
    }

    fn begin(&mut self, s: &mut Stage, o: &mut Out, k: Kind, now: Now) {
        info!("job {k:?} begins");
        self.dice = Dice::new((now.at.x * 31.0 + now.clock as f64 * 977.0) as i64 as u32);
        (self.kind, self.streak, self.count, self.sum, self.idle, self.old, self.goal) = (Some(k), 0, 0, 0, 0.0, o.show.goal.take(), None);
        self.to(Leg::Seek);
        if !o.save.phone.sent.iter().any(|l| l == "ish") { o.save.phone.sent.push("ish".into()); } // no need to be told of it any more
        s.tune(Tune::Start);
        let line = if k == Kind::Taxi { "Xush kelibsiz! Qoida bitta: yo‘lovchi doim haq. Ikkinchisi: siyosat haqida gaplashmang." } else { "Xush kelibsiz! Qoida bitta: taomni yemang. Ikkinchisi: hidlasa bo‘ladi." };
        o.voice.say(o.show, "Dispetcher", line, 6.0);
    }
    /// The order is over, the job may go on
    fn drop(&mut self, s: &mut Stage, o: &mut Out) {
        self.clear_marks(s);
        if let Some(mut a) = self.actor.take() { a.stop(); a.speech = Speech::None; if a.riding() || a.mode == Moving::Enter { a.out = true; } self.going.push((a, 0.0)); }
        (self.order, self.act, o.way.job, o.show.clock, o.show.bar) = (None, "", None, None, None);
        o.show.count.clear();
    }
    fn finish(&mut self, s: &mut Stage, o: &mut Out) {
        info!("job ends: {} orders, {}", self.count, self.sum);
        self.drop(s, o);
        o.show.goal = self.old.take();
        (self.kind, self.goal, self.wish) = (None, None, None);
        if self.test.pilot.take().is_some() { s.steer(None); }
    }
    fn lose(&mut self, s: &mut Stage, o: &mut Out, who: &str, courier: &str, taxi: &str) {
        self.drop(s, o);
        self.streak = 0;
        s.tune(Tune::Fail);
        o.voice.say(o.show, who, if self.kind == Some(Kind::Taxi) { taxi } else { courier }, 6.0);
        self.to(Leg::Seek);
    }

    /// Those whose part is over walk off and go away once nobody looks
    fn leave(&mut self, s: &mut Stage, hero: Entity, dt: f32) {
        let at = s.people.get(hero).map(|p| p.body.place).unwrap_or_default();
        for (mut a, mut t) in std::mem::take(&mut self.going) {
            if !a.busy() && t > 3.0 { a.facing = None; a.speech = Speech::None; }
            s.act(&mut a, dt);
            s.keep_apart(&a, hero);
            t += dt;
            let d = flat(a.at, at);
            if d > 120.0 || t > 60.0 && d > 45.0 { s.dismiss(a); } else { self.going.push((a, t)); }
        }
    }

    /// A new order whose ends can be reached
    fn find(&mut self, s: &Stage, nav: &Nav, now: Now) -> Option<Order> {
        let kind = self.kind?;
        let from = now.car.filter(|_| now.seated).map_or(now.at, |c| c.at);
        let heading = now.car.filter(|_| now.seated).map(|c| c.heading);
        let foot = !now.seated;
        let (a, b) = match (kind, foot) { (Kind::Taxi, _) => ((160.0, 480.0), if self.test.begun { (300.0, 900.0) } else { (700.0, 2600.0) }), (_, false) => ((250.0, 650.0), (500.0, 1300.0)), _ => ((80.0, 200.0), (150.0, 400.0)) };
        let city = &s.town.city;
        let edge = |x: f64, z: f64| x > city.low[0] + 60.0 && x < city.high[0] - 60.0 && z > city.low[1] + 60.0 && z < city.high[1] - 60.0;
        for _ in 0..12 {
            let mut round = |c: DVec3, (lo, hi): (f64, f64)| { let (a, d) = (self.dice.roll() as f64 * 6.283, self.dice.between(lo as f32, hi as f32) as f64); [c.x + a.sin() * d, c.z + a.cos() * d] };
            let [x, z] = round(from, a);
            if !edge(x, z) { continue; }
            let k = s.kerb(nav, x, z);
            let far = flat(k.at(), from);
            if far < a.0 * 0.7 || far > a.1 * 1.3 { continue; }
            let Some(there) = nav.route([from.x, from.z], heading, [k.x, k.z], 2) else { continue };
            if there.length() > far * 2.6 + 250.0 { continue; }
            // passengers go to places everybody knows, parcels to somebody's door
            let (name, [x, z]) = if kind == Kind::Taxi {
                let l: Vec<&Spot> = MARKETS.iter().chain(&FAMOUS).filter(|p| { let d = (p.1 - k.x).hypot(p.2 - k.z); (b.0..b.1).contains(&d) && edge(p.1, p.2) }).collect();
                if l.is_empty() { continue; }
                let p = l[self.dice.below(l.len())];
                (p.0.to_string(), [p.1, p.2])
            } else { (String::new(), round(k.at(), b)) };
            if !edge(x, z) { continue; }
            let to = s.kerb(nav, x, z);
            let wide = flat(to.at(), k.at());
            if wide < b.0 * 0.7 || wide > b.1 * 1.3 { continue; }
            let Some(w) = nav.route([k.x, k.z], Some(k.heading), [to.x, to.z], 2) else { continue };
            let far = if foot && kind == Kind::Courier { wide * 1.35 } else { w.length() };
            if far > wide * 2.2 + 300.0 { continue; }
            let mut pick = |n: usize| (0..6).map(|_| self.dice.below(n)).find(|i| !self.recent.contains(i)).unwrap_or(0);
            let who = pick(if kind == Kind::Taxi { FARES.len() } else { SHOPS.len() });
            self.recent = [who, self.recent[0]];
            let food = SHOPS[who % SHOPS.len()].cargo == "Taom";
            let to_who = loop { let i = self.dice.below(CLIENTS.len()); if food || !CLIENTS[i].food { break i; } };
            let par = match (kind, foot) { (Kind::Taxi, _) => w.seconds * 1.3 + 15.0, (_, false) => w.seconds * 1.55 + 12.0, _ => far / 3.4 * 1.3 + 20.0 } as f32;
            return Some(Order { who, to_who, from: k, to, name, far, par, foot });
        }
        None
    }

    fn step(&mut self, s: &mut Stage, o: &mut Out, now: Now, nav: &Nav) {
        let kind = self.kind.unwrap();
        let taxi = kind == Kind::Taxi;
        let title = if taxi { "Taksi" } else { "Kuryer" };
        self.t += now.dt;
        let pad = |b: GamepadButton| s.pads.iter().any(|g| g.just_pressed(b));
        // somebody of the missions waits for the same key
        let mine = o.show.act.is_empty();
        let yes = mine && (s.keys.just_pressed(KeyCode::KeyE) || pad(GamepadButton::DPadRight)) || std::mem::take(&mut self.test.yes);
        let no = s.keys.just_pressed(KeyCode::KeyX) || pad(GamepadButton::DPadLeft) || std::mem::take(&mut self.test.no);
        if let Some(a) = &mut self.actor { s.act(a, now.dt); s.keep_apart(a, now.hero); }
        if no && self.leg != Leg::Offer {
            if self.order.is_some() { self.lose(s, o, "Dispetcher", "Buyurtma bekor. Mayli, taomni o‘zimiz yeymiz.", "Buyurtma bekor. Yo‘lovchi piyoda ketdi, sog‘liqqa foydali."); }
            else { let t = self.total(); o.voice.tip(o.show, &t, 6.0); self.finish(s, o); }
            return;
        }
        if self.order.is_none() { self.seek(s, o, now, nav, title); return; }
        let d = self.order.take().unwrap();
        let keep = self.order_step(s, o, now, &d, (taxi, title), (yes, no));
        if keep && self.on() { self.order = Some(d); }
        if self.act != "" && mine { o.show.act = self.act.into(); }
    }

    fn seek(&mut self, s: &mut Stage, o: &mut Out, now: Now, nav: &Nav, title: &str) {
        let ready = self.kind == Some(Kind::Courier) || now.seated;
        self.idle = if ready { 0.0 } else { self.idle + now.dt };
        if self.idle > 180.0 { let t = format!("Navbat tugadi. {}", self.total()); o.voice.tip(o.show, &t, 6.0); self.finish(s, o); return; }
        self.goal(o, title, if ready { "Buyurtma kutilmoqda. X: ishni tugatish".into() } else { "Mashinaga o‘tiring, chaqiruvlar o‘sha yerda keladi. X: ishni tugatish".into() });
        if !ready || self.t < 4.0 || !matches!(now.mode, Moving::Seat | Moving::Walk) || now.at.y < -0.5 { return; }
        self.t = 2.0; // tries again two seconds later when nothing was found
        let Some(d) = self.find(s, nav, now) else { return };
        info!("order: {:.0} m, {:.0} s, from {:.0}, {:.0} to {:.0}, {:.0} {}", d.far, d.par, d.from.x, d.from.z, d.to.x, d.to.z, d.name);
        s.tune(Tune::Phone);
        self.order = Some(d);
        self.to(Leg::Offer);
    }

    /// False when the order is over
    fn order_step(&mut self, s: &mut Stage, o: &mut Out, now: Now, d: &Order, (taxi, title): (bool, &str), (yes, no): (bool, bool)) -> bool {
        let (f, shop, client) = (&FARES[d.who % FARES.len()], &SHOPS[d.who % SHOPS.len()], &CLIENTS[d.to_who]);
        let whole = d.par.max(1.0);
        match self.leg {
            Leg::Seek => return false,
            Leg::Offer => {
                let about = if taxi { fare(d.far, 0.8, 0.3, self.streak).0 } else { delivery(d.far, 0.95, 15.0, false, self.streak).0 };
                let near = metres(flat(d.from.at(), now.at));
                if self.goal.as_ref().is_none_or(|g| g.0 != "Yangi buyurtma") {
                    let t = if taxi { format!("**{}** {near} narida, manzil: **{}**. Taxminan {}", f.name, d.name, som(about)) } else { format!("**{}** {}, {near} narida. Taxminan {}", shop.from, shop.what, som(about)) };
                    self.goal(o, "Yangi buyurtma", t);
                }
                self.act = "Qabul qilish      X: rad etish";
                if yes {
                    self.act = "";
                    s.tune(Tune::Point);
                    self.mark(s, o, d.from, AMBER);
                    (self.left, self.mood, self.late, self.said) = (150.0, 1.0, false, 0);
                    self.to(Leg::Fetch);
                } else if no || self.t > 15.0 {
                    if !no { o.voice.tip(o.show, "Buyurtmani boshqasi oldi. Shahar uxlamaydi.", 3.0); }
                    self.drop(s, o);
                    self.to(Leg::Seek);
                    return false;
                }
            }
            Leg::Fetch => {
                let to = d.from;
                let t = if taxi { format!("**{}** sizni kutyapti, yoniga borib to‘xtang", f.name) } else { format!("**{}** {} oling", shop.from, shop.what) };
                self.goal(o, title, t);
                self.left -= now.dt;
                if self.left < 45.0 { o.show.clock = Some((mmss(self.left), self.left < 15.0)); }
                if self.left <= 0.0 { self.lose(s, o, "Dispetcher", "Kutib-kutib, buyurtmani boshqasiga berishdi.", "Yo‘lovchi kutib charchadi. Endi u ham haydovchi bo‘lmoqchi."); return false; }
                let near = now.car.filter(|_| now.seated).map_or(now.at, |c| c.at);
                if self.actor.is_none() { if flat(to.at(), near) < 130.0 { let (q, h) = s.stand(to); self.actor = Some(Actor::new(look(if taxi { f.who } else { shop.who }), q, h)); } return true; }
                let a = self.actor.as_mut().unwrap();
                if !a.ok { return true; }
                if !a.alive || !matches!(a.mode, Moving::Walk | Moving::ToCar | Moving::Enter | Moving::Seat) { self.lose(s, o, "Dispetcher", "Xodimimizni yiqitibsiz. Buyurtma bekor, u hozir turadi.", "Yo‘lovchi fikridan qaytdi. Negaligini o‘zingiz ko‘rdingiz."); return false; }
                a.facing = Some(near);
                if taxi {
                    let Some(c) = now.car else { return true };
                    if a.riding() { o.show.clock = None; if now.seated { a.facing = None; self.aboard(s, o, d, f.name, &f.hi.replace("{}", &d.name)); } return true; }
                    if now.seated && c.speed.abs() < 1.5 && flat(a.at, c.at) < 14.0 {
                        if !a.busy() && let Ok((_, r, _)) = s.rides.get(c.e) {
                            match (1..r.cabin.seats.len().min(4)).find(|n| r.people[*n].is_none()) { Some(n) => a.board(Seat { car: c.e, n: n as u8 }), None => if self.warned < now.clock { self.warned = now.clock + 6.0; o.voice.tip(o.show, "Bu mashinada yo‘lovchiga joy yo‘q", 4.0); } }
                        }
                    } else if a.mode == Moving::Walk { a.stop(); }
                } else if self.meet(s, now, to) { self.aboard(s, o, d, shop.name, shop.line); }
            }
            Leg::Carry => {
                if !self.on_the_way(s, o, now, d, (taxi, title), whole) { return false; }
                if self.leg != Leg::Carry { return true; }
                if taxi {
                    let Some(c) = now.car.filter(|_| now.seated) else { return true };
                    if flat(c.at, d.to.at()) < 7.0 {
                        if c.speed.abs() >= 1.0 { return true; }
                        let (pay, tip) = fare(d.far, self.mood, self.left / whole, self.streak);
                        let good = self.mood > 0.45;
                        self.paid(s, o, "Taksi haydovchisi", pay);
                        o.voice.say(o.show, f.name, if good { f.good } else { f.bad }, 6.0);
                        if tip >= 15000 { o.voice.tip(o.show, &format!("Choychaqa: {}", som(tip)), 4.0); }
                        self.off(s, d.to);
                        return false;
                    }
                } else {
                    let near = now.car.filter(|_| now.seated).map_or(now.at, |c| c.at);
                    if self.actor.is_none() { if flat(d.to.at(), near) < 130.0 { let (q, h) = s.stand(d.to); self.actor = Some(Actor::new(look(client.who), q, h)); } return true; }
                    let a = self.actor.as_mut().unwrap();
                    if !a.ok { return true; }
                    if !a.alive || !matches!(a.mode, Moving::Walk) { self.lose(s, o, "Dispetcher", "Mijozni yiqitibsiz. Taom unga endi kerak emas.", ""); return false; }
                    a.facing = Some(near);
                    if self.meet(s, now, d.to) {
                        let (pay, tip) = delivery(d.far, self.mood, self.left * if d.foot { 0.4 } else { 1.0 }, self.late, self.streak);
                        self.paid(s, o, "Kuryer", pay);
                        o.voice.say(o.show, client.name, client.line, 5.0);
                        let t = if tip > 15000 && self.mood > 0.6 { format!("{}, choychaqasi zo‘r! Mijoz besh yulduz qo‘ydi, oltinchisini topolmadi.", som(pay)) } else if tip > 6000 && self.mood > 0.4 { format!("{} hisobingizda.", som(pay)) } else { format!("{}. Mijoz «{}» deb yozdi, lekin hammasini oldi.", som(pay), if self.late { "kech keldi" } else { "sal ezilgan ekan" }) };
                        o.voice.tip(o.show, &t, 6.0);
                        self.drop(s, o);
                        self.to(Leg::Seek);
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Whoever waits comes up to the car that stopped in the ring, or takes it from somebody on foot
    fn meet(&mut self, s: &mut Stage, now: Now, k: Kerb) -> bool {
        let Some(a) = &mut self.actor else { return false };
        if now.mode == Moving::Walk { if !a.busy() && a.arrived.is_some() { a.arrived = None; } return flat(a.at, now.at) < 2.8; }
        let Some(c) = now.car.filter(|_| now.seated) else { return false };
        if flat(c.at, k.at()) > 7.0 || c.speed.abs() > 1.0 { if a.busy() { a.stop(); } a.arrived = None; self.away = 0.0; return false; }
        self.away += now.dt;
        if a.arrived.is_some() || self.away > 12.0 { a.arrived = None; self.away = 0.0; return true; }
        if !a.busy() && let Ok((_, r, _)) = s.rides.get(c.e) { let p = beside(r, a.at); a.go(p.x, p.z, Pace::Run, 9.0); }
        false
    }

    /// The passenger sits, or the parcel lies in the car
    fn aboard(&mut self, s: &mut Stage, o: &mut Out, d: &Order, who: &str, line: &str) {
        if self.kind == Some(Kind::Courier) && let Some(mut a) = self.actor.take() { a.stop(); self.going.push((a, 0.0)); }
        s.tune(Tune::Point);
        o.voice.say(o.show, who, line, 6.0);
        self.mark(s, o, d.to, BLUE);
        (self.left, self.mood, self.late, self.said, self.push, self.speed, self.away, self.warned, self.blow) = (d.par, 1.0, false, 0, 0.0, Vec3::splat(f32::NAN), 0.0, 0.0, default());
        self.to(Leg::Carry);
    }

    /// Time, comfort and words on the way. False when the order is lost
    fn on_the_way(&mut self, s: &mut Stage, o: &mut Out, now: Now, d: &Order, (taxi, title): (bool, &str), whole: f32) -> bool {
        let (f, shop, client) = (&FARES[d.who % FARES.len()], &SHOPS[d.who % SHOPS.len()], &CLIENTS[d.to_who]);
        // the passenger or the parcel waits in the car it was put into
        let ride = self.actor.as_ref().filter(|_| taxi).and_then(|a| a.ride);
        if taxi && self.actor.as_ref().is_none_or(|a| !a.alive) { self.lose(s, o, "Dispetcher", "", "Yo‘lovchi doktorga ketdi. Haydovchini emas, doktorni maqtadi."); return false; }
        let there = !taxi || now.seated && now.car.is_some_and(|c| Some(c.e) == ride);
        if there {
            self.away = if taxi { 0.0 } else { self.away };
            self.goal(o, title, if taxi { format!("**{}** manzili: **{}**", f.name, d.name) } else if self.late { format!("**{}** hali ham kutyapti, endi umidi kamroq", client.name) } else if shop.cargo == "Taom" { format!("**{}** kutyapti, taom sovimasin", client.name) } else { format!("**{}** kutyapti: {}", client.name, shop.what) });
            o.show.count.clear();
        } else {
            self.away += now.dt;
            self.goal(o, title, format!("**{}** mashinada qoldi. Qaytib o‘tiring", f.name));
            o.show.count = format!("{:.0}", (40.0 - self.away).max(0.0));
            if self.away > 40.0 { self.lose(s, o, f.name, "", "Haydovchisiz mashina yaxshi, lekin yurmas ekan. Men tushdim."); return false; }
        }
        let was = self.left;
        self.left = (self.left - now.dt).max(0.0);
        if self.left < 10.0 && was.ceil() != self.left.ceil() { s.tune(Tune::Tick); }
        if self.left <= 0.0 && !self.late { self.late = true; if !taxi { o.voice.tip(o.show, if shop.cargo == "Taom" { "Taom sovidi. Baribir yetkazing, isitib yeydi." } else { "Kechikdingiz. Baribir yetkazing." }, 4.0); } }
        o.show.clock = Some((mmss(self.left + if self.left > 0.0 { 0.99 } else { 0.0 }), self.left < 15.0));
        if let Some(c) = now.car.filter(|_| now.seated && there) {
            // every hard push counts, a crash far more
            let a = if self.speed.is_nan() { 0.0 } else { ((c.v - self.speed) / now.dt.max(1e-3)).with_y(0.0).length() };
            self.speed = c.v;
            if a < 60.0 { self.push += (a - self.push) * (now.dt * 7.0).min(1.0); }
            let over = self.push - if taxi { 7.0 } else { 6.5 };
            if over > 0.0 { self.mood -= over * now.dt * if taxi { 0.022 } else { 0.03 }; }
            let time = s.time.elapsed_secs_f64();
            let mut hit = 0.0;
            if let Ok((_, _, Some(m))) = s.rides.get(c.e) { for dv in &m.crash { hit += self.blow.hit(*dv as f64, time) as f32 * 0.018; } }
            self.mood = (self.mood - hit).max(0.0);
            if (hit > 0.03 || over > 1.4) && self.warned < now.clock {
                self.warned = now.clock + 7.0;
                if taxi { let l = if hit > 0.03 { CRASHES[self.dice.below(CRASHES.len())] } else { JOLTS[self.dice.below(JOLTS.len())] }; o.voice.say(o.show, f.name, l, 3.5); }
                else { s.tune(Tune::Warn); o.voice.tip(o.show, shop.spill, 2.5); }
            }
        } else { self.speed = Vec3::splat(f32::NAN); if !taxi && now.mode == Moving::Fall { self.mood = (self.mood - now.dt * 0.2).max(0.0); } }
        o.show.bar = Some(Bar { label: if taxi { "Kayfiyat" } else { shop.cargo }.into(), value: self.mood, colour: if self.mood < 0.35 { RED } else { AMBER } });
        if !taxi && self.mood <= 0.0 { let l = format!("{} Keyingi buyurtmaga ehtiyot bo‘ling.", shop.lost); self.lose(s, o, "Dispetcher", &l, ""); return false; }
        // a little talk, when there was no reason to complain
        if taxi && there && self.said < 2 && self.warned < now.clock && now.car.is_some_and(|c| 1.0 - flat(c.at, d.to.at()) / flat(d.from.at(), d.to.at()).max(1.0) > [0.25, 0.6][self.said]) && self.t > 9.0 + 9.0 * self.said as f32 { self.said += 1; o.voice.say(o.show, f.name, f.talk[self.said - 1], 6.0); }
        self.t < whole * 8.0 || { self.lose(s, o, "Dispetcher", "Mijoz o‘zi pishirib oldi. Buyurtma bekor.", "Yo‘lovchi yo‘lda qarib qoldi. Buyurtma bekor."); false }
    }

    fn paid(&mut self, s: &mut Stage, o: &mut Out, name: &str, pay: u64) {
        o.save.earn(if self.kind == Some(Kind::Taxi) { "taksi" } else { "kuryer" }, pay, None);
        o.save.phone.book(name, pay as i64);
        (o.show.money, o.show.plus) = (o.save.money, Some((pay, 5.0)));
        (self.streak, self.count, self.sum) = (self.streak + 1, self.count + 1, self.sum + pay);
        s.tune(Tune::Cash);
        info!("job: {pay} paid, mood {:.2}, {:.0} s left, {} in a row, {} in all", self.mood, self.left, self.streak, o.save.money);
    }
    /// The passenger gets out and walks to the pavement
    fn off(&mut self, s: &mut Stage, k: Kerb) {
        if let Some(mut a) = self.actor.take() { let (q, _) = s.stand(k); a.out = true; a.go(q.x, q.z, Pace::Walk, 25.0); self.going.push((a, 0.0)); }
        self.clear_marks(s);
        self.to(Leg::Seek);
    }
}

// ---------- works by itself, for trying the jobs out

#[derive(Default)]
struct Tester { pilot: Option<(Pilot, [f64; 2])>, t: f32, told: f32, yes: bool, no: bool, wrong: bool, nth: usize, begun: bool, half: f64 }

impl Jobs {
    fn test(&mut self, s: &mut Stage, now: Now, nav: &Nav, how: &str) {
        let mut t = std::mem::take(&mut self.test);
        t.t += now.dt;
        if now.clock > t.told { t.told = now.clock + 10.0; info!("{:?} {:?}: {} at {:.0}, {:.0}, {:.0} km/h, mood {:.2}, {:.0} s", self.kind, self.leg, if now.seated { "drives" } else { "on foot" }, now.at.x, now.at.z, now.car.map_or(0.0, |c| c.speed * 3.6), self.mood, self.left); }
        self.tester(s, now, nav, how, &mut t);
        self.test = t;
    }
    fn tester(&mut self, s: &mut Stage, now: Now, nav: &Nav, how: &str, t: &mut Tester) {
        // what goes wrong half way with the first order, the second and so on
        let kind = how.split(',').next().unwrap_or("");
        let foot = how.ends_with(",foot");
        let wrong = how.split(',').nth(1 + t.nth).unwrap_or("");
        let Some(c) = now.car else { return };
        if t.t < 1.0 && self.kind.is_none() || !now.alive { return; }
        if !now.seated && !foot && !(t.wrong && self.order.is_some()) {
            if now.mode == Moving::Walk && t.t > 0.7 { t.t = 0.0; let Stage { rides, people, .. } = s; if let (Ok((_, r, _)), Ok(mut h)) = (rides.get(c.e), people.get_mut(now.hero)) { let d = r.cabin.door(0); if h.body.place.distance(r.vehicle.outside(d)) > 2.0 { let at = r.vehicle.outside(d * Vec3::new(1.3, 0.0, 1.0)); h.body.stand(at, 0.0); } else { h.body.enter(Seat { car: c.e, n: 0 }, r); } } }
            return;
        }
        if self.kind.is_none() { if !t.begun { t.begun = true; self.wish = Some(Wish::Begin(if kind == "taxi" { Kind::Taxi } else { Kind::Courier })); } return; }
        let Some(d) = &self.order else { if std::mem::take(&mut t.wrong) { t.nth += 1; } t.half = 0.0; if t.pilot.take().is_some() { s.steer(None); } return };
        if self.leg == Leg::Offer { if self.t > 2.5 { t.yes = true; } return; }
        let to = if self.leg == Leg::Carry { d.to } else { d.from };
        let far = flat(to.at(), now.at);
        if self.leg == Leg::Carry && !t.wrong && !wrong.is_empty() && !foot {
            if t.half == 0.0 { t.half = far * 0.6; }
            if far < t.half {
                info!("half way: {wrong}");
                t.wrong = true;
                match wrong { "cancel" => t.no = true, "die" => if let Ok(mut h) = s.people.get_mut(now.hero) { h.body.hurt(1000.0, Vec3::X); }, "end" => self.wish = Some(Wish::End), _ => { s.steer(None); t.pilot = None; if let Some(me) = &mut s.me { me.leaving = true; } } }
            }
        }
        if foot { // in long steps
            if now.mode != Moving::Walk || t.t < 0.5 { return; }
            t.t = 0.0;
            let goal = self.actor.as_ref().map_or(to.at(), |a| a.at);
            let v = (goal - now.at).with_y(0.0);
            if v.length() > 2.0 {
                // never into a building: over it instead
                let end = v.length() - 1.6;
                let step = (1..40).map(|i| (i as f64 * 6.0).min(end)).find(|d| { let q = now.at + v / v.length() * *d; *d == end || !s.town.city.inside(q.x, q.z) }).unwrap_or(end);
                let q = now.at + v / v.length() * step;
                let q = s.ground(q.x, q.z); if let Ok(mut h) = s.people.get_mut(now.hero) { h.body.stand(q, 0.0); }
            }
            return;
        }
        if !now.seated { return; }
        let goal = [to.x, to.z];
        if t.pilot.as_ref().is_none_or(|p| p.1 != goal) && let Some(w) = nav.route([c.at.x, c.at.z], Some(c.heading), goal, 2) { t.pilot = Some((Pilot::new(vec![w], if self.kind == Some(Kind::Taxi) { 16.0 } else { 13.0 }, 4.0, 1.0), goal)); }
        let Some((p, _)) = &mut t.pilot else { return };
        if p.left() < 90.0 { p.side = Some((to.width / 2.0 - 1.9).max(0.0)); }
        let Ok((_, _, Some(m))) = s.rides.get(c.e) else { return };
        let own = Own { at: [c.at.x, c.at.z], heading: c.heading, speed: c.speed, lock: m.car.spec.steer_lock, flipped: m.car.upside_down() };
        let others: Vec<Other> = s.rides.iter().filter(|r| r.0 != c.e && flat(r.1.vehicle.place, c.at) < 90.0).map(|(_, r, _)| Other { at: [r.vehicle.place.x, r.vehicle.place.z], speed: [r.vehicle.speed.x as f64, r.vehicle.speed.z as f64] }).collect();
        match p.step(now.dt as f64, own, &others, false) {
            Do::Drive(k) => s.steer(Some(k)),
            Do::Put([x, z, h]) => { warn!("the tester is stuck at {:.0}, {:.0}", c.at.x, c.at.z); let Stage { rides, town, .. } = s; if let Ok((_, _, Some(mut m))) = rides.get_mut(c.e) { m.car.reset(&town.city, x, z, h, 0.5); } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ride_pays_less_than_a_mission() {
        let (mut most, mut least) = (0, u64::MAX);
        for far in [300.0, 700.0, 1500.0, 2600.0, 6000.0] { for mood in [0.0, 0.5, 1.0] { for left in [0.0, 1.0] { for n in [0, 3, 50] {
            let (p, tip) = fare(far, mood, left, n);
            assert!((25000..=120000).contains(&p) && p % 500 == 0 && tip < p, "{far} {mood} {left} {n}: {p}");
            (most, least) = (most.max(p), least.min(p));
        } } } }
        assert_eq!((most, least), (120000, 25000));
        // gentle, quick and one after another: each brings more
        assert!(fare(1500.0, 1.0, 0.2, 0).0 > fare(1500.0, 0.4, 0.2, 0).0 && fare(1500.0, 1.0, 0.6, 0).0 > fare(1500.0, 1.0, 0.2, 0).0 && fare(1500.0, 1.0, 0.2, 4).0 > fare(1500.0, 1.0, 0.2, 0).0);
    }
    #[test]
    fn a_delivery_pays_as_in_the_browser() {
        assert_eq!(delivery(1000.0, 1.0, 20.0, false, 0), (53000, 18000));
        assert_eq!(delivery(1000.0, 1.0, 0.0, true, 5), (21000, 0));
        assert_eq!(delivery(5000.0, 1.0, 500.0, false, 9).0, 90000);
        assert!(delivery(400.0, 0.9, 10.0, false, 0).0 >= 25000);
    }
}
