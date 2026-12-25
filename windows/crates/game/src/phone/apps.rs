//! The small apps: calling a taxi, messages, bank and waiting. Jobs and camera have files of their own.

use super::{App, Apps, Letter, Page, Phone, Row, Voice, jobs::Jobs, words::{DRIVERS, LETTERS, POOR}};
use crate::city::{Loading, Town};
use crate::day::Day;
use crate::lan::Net;
use crate::missions::{Missions, actors::Stage, chime::{Chimes, Tune}, hud::Show, metres, save::{Save, som}};
use crate::people::{body::Mode as Moving, hero::Me};
use crate::tuning::places;
use crate::ui::Mode;
use crate::way::Way;
use bevy::math::DVec3;
use bevy::prelude::*;
use shared::nav::Nav;

/// Name, x, z
pub struct Spot(pub &'static str, pub f64, pub f64);
pub const MARKETS: [Spot; 2] = [Spot("Oloy bozori", 221.0, -810.0), Spot("Mirobod bozori", -404.0, 2233.0)];
pub const FAMOUS: [Spot; 17] = [
    Spot("Amir Temur xiyoboni", 65.0, 139.0), Spot("Navoiy teatri", -704.0, 239.0), Spot("Shimoliy vokzal", 625.0, 2117.0), Spot("Mustaqillik maydoni", -813.0, -450.0), Spot("Tashkent City", -2544.0, -39.0), Spot("Paxtakor stadioni", -1624.0, -483.0),
    Spot("Navro‘z bog‘i", -1091.0, -1619.0), Spot("Moviy gumbazlar", -1022.0, 525.0), Spot("Minor masjidi", 272.0, -1748.0), Spot("Oybek chorrahasi", -474.0, 1460.0), Spot("Humo arenasi", -2326.0, 353.0), Spot("Magic City", -2898.0, 837.0), Spot("Bobur bog‘i", 1323.0, 159.0),
    Spot("Markaziy bog‘", 1573.0, -146.0), Spot("Ashxobod bog‘i", 1847.0, 767.0), Spot("Seul bog‘i", -2274.0, 2373.0), Spot("Bolalar kutubxonasi", 842.0, -123.0),
];

pub fn plugin(app: &mut bevy::app::App) {
    app.init_resource::<Trip>().add_systems(Startup, |mut phone: ResMut<Phone>| for a in OWN { phone.add(a); })
        .add_systems(Update, (taxi, letters, bank, waiting, trip).chain().in_set(Apps).run_if(resource_exists::<Me>).run_if(resource_exists::<Missions>))
        .add_systems(Update, ledger);
}

const OWN: [App; 6] = [
    App { id: "taksi", name: "Taksi", colour: 0xe0a92c, lines: &[&[[5.0, 22.0], [5.0, 17.0], [9.0, 16.0], [12.0, 10.0], [22.0, 10.0], [25.0, 16.0], [29.0, 17.0], [29.0, 22.0], [5.0, 22.0]], &[[9.0, 16.0], [25.0, 16.0]], &[[15.0, 6.5], [19.0, 6.5]]], rounds: &[[10.5, 24.0, 2.6], [23.5, 24.0, 2.6]] },
    App { id: "ish", name: "Ish", colour: 0x2f8f83, lines: &[&[[6.0, 12.0], [28.0, 12.0], [28.0, 27.0], [6.0, 27.0], [6.0, 12.0]], &[[13.0, 12.0], [13.0, 8.0], [21.0, 8.0], [21.0, 12.0]], &[[6.0, 18.0], [28.0, 18.0]]], rounds: &[[17.0, 18.0, 1.6]] },
    App { id: "kamera", name: "Kamera", colour: 0x55606f, lines: &[&[[5.0, 12.0], [11.0, 12.0], [13.0, 8.0], [21.0, 8.0], [23.0, 12.0], [29.0, 12.0], [29.0, 26.0], [5.0, 26.0], [5.0, 12.0]]], rounds: &[[17.0, 18.5, 4.6]] },
    App { id: "xabarlar", name: "Xabarlar", colour: 0x3f7ecb, lines: &[&[[5.0, 8.0], [29.0, 8.0], [29.0, 23.0], [16.0, 23.0], [10.0, 28.0], [10.0, 23.0], [5.0, 23.0], [5.0, 8.0]], &[[11.0, 13.5], [23.0, 13.5]], &[[11.0, 18.0], [19.0, 18.0]]], rounds: &[] },
    App { id: "bank", name: "Bank", colour: 0x6b57b5, lines: &[&[[5.0, 13.0], [17.0, 6.0], [29.0, 13.0], [5.0, 13.0]], &[[9.0, 16.5], [9.0, 23.5]], &[[17.0, 16.5], [17.0, 23.5]], &[[25.0, 16.5], [25.0, 23.5]], &[[5.0, 27.5], [29.0, 27.5]]], rounds: &[] },
    App { id: "vaqt", name: "Vaqt", colour: 0xc2573f, lines: &[&[[17.0, 9.0], [17.0, 17.0], [22.0, 20.5]]], rounds: &[[17.0, 17.0, 12.0]] },
];

// ---------- away for a moment behind a dark screen: a ride in a taxi, or waiting

struct Going { name: String, to: Option<[f64; 2]>, price: u64, /// hours that pass
    hours: f64, t: f32, moved: bool }
#[derive(Resource, Default)]
pub struct Trip(Option<Going>, usize);

/// Why the player cannot go away for a while now
fn blocked(s: &Stage, me: &Me, phone: &Phone, missions: &Missions, jobs: &Jobs, ride: bool) -> Option<&'static str> {
    let b = &s.people.get(me.hero).ok()?.body;
    if let Some(w) = phone.barred { return Some(w); }
    if missions.busy() { return Some("Avval topshiriqni bitiring. Odamlar kutyapti."); }
    if jobs.on() { return Some("Ishdasiz. Avval «Ish» ilovasida ishni tugating."); }
    if b.place.y < -0.5 { return Some(if ride { "Yer ostiga taksi kirmaydi. Metro bor, o‘shanga ishoning." } else { "Metroda kutib bo‘lmaydi. Navbatchi «yopamiz» deyapti." }); }
    if ride && b.mode != Moving::Walk { return Some("Siz mashinada o‘tiribsiz. Taksichi sizga havas qilyapti."); }
    if !matches!(b.mode, Moving::Walk | Moving::Seat) || me.rides.and_then(|e| s.rides.get(e).ok()).is_some_and(|r| r.1.vehicle.speed.length() > 1.0) { return Some("Avval to‘xtang."); }
    None
}

pub fn price(far: f64) -> u64 { (((8000.0 + 3.2 * far) / 500.0).round() * 500.0) as u64 }
/// Hours on the city's clock: the taxi comes, and drives
fn hours(far: f64) -> f64 { (5.0 + far / 1000.0 * 3.0) / 60.0 }

/// The places of one page, the nearest first
fn places(kind: usize, at: DVec3, town: &Town) -> Vec<(String, [f64; 2])> {
    let list = |l: &[Spot]| l.iter().map(|s| (s.0.to_string(), [s.1, s.2])).collect::<Vec<_>>();
    let mut l = match kind {
        1 => list(&MARKETS), 2 => list(&FAMOUS),
        3 => town.metro.stations.iter().filter(|s| s.open).filter_map(|s| Some((format!("{} metrosi", s.name), s.exits.first()?.top))).collect(),
        _ => places::ALL.iter().filter(|p| p.inside(&town.city)).map(|p| { let [x, z, _] = p.pad(); (format!("{} garaji", p.name), [x, z]) }).collect(),
    };
    l.retain(|p| p.1[0] > town.city.low[0] && p.1[0] < town.city.high[0] && p.1[1] > town.city.low[1] && p.1[1] < town.city.high[1]);
    let far = |p: &[f64; 2]| (p[0] - at.x).hypot(p[1] - at.z);
    l.sort_by(|a, b| far(&a.1).total_cmp(&far(&b.1)));
    l
}

/// The list stays as it was when it was opened, although the player walks on
fn taxi(s: Stage, mut phone: ResMut<Phone>, (save, way, jobs, missions): (Res<Save>, Res<Way>, Res<Jobs>, Res<Missions>), mut trip: ResMut<Trip>, mut list: Local<Vec<(String, [f64; 2], u64)>>, mut nth: Local<usize>) {
    const ID: &str = "taksi";
    if !phone.shows(ID) { return; }
    let Some(me) = &s.me else { return };
    let Ok(at) = s.people.get(me.hero).map(|p| p.body.place) else { return };
    let pay = |p: [f64; 2]| price((p[0] - at.x).hypot(p[1] - at.z) * 1.3);
    if phone.path().is_empty() {
        if phone.asks(ID) {
            let mark = match way.mark { Some(m) => Row::new("Belgilangan joy").small("Xaritadagi belgingiz").right(som(pay(m))), None => Row::new("Belgilangan joy").small("Xaritada belgi yo‘q").off() };
            phone.page(Page { title: "Taksi".into(), note: format!("Qayerga boramiz? Hisobda {}", som(save.money)), rows: vec![mark, Row::new("Bozorlar").more(), Row::new("Mashhur joylar").more(), Row::new("Metro bekatlari").more(), Row::new("Garajlar").more()] });
        }
    } else if phone.fresh(ID) {
        *list = places(phone.path()[0], at, &s.town).into_iter().map(|(n, p)| (n, p, pay(p))).collect();
        let rows = list.iter().map(|(n, p, pay)| Row::new(n.clone()).small(metres((p[0] - at.x).hypot(p[1] - at.z))).right(som(*pay))).collect();
        let title = ["", "Bozorlar", "Mashhur joylar", "Metro bekatlari", "Garajlar"][phone.path()[0].min(4)].into();
        phone.page(Page { title, note: "Haydovchi kelishilgan narxda olib boradi".into(), rows });
    }
    let Some(i) = phone.picked(ID) else { return };
    let to = if phone.path().is_empty() { way.mark.map(|m| ("Belgilangan joy".into(), m, pay(m))) } else { list.get(i).cloned() };
    let Some((name, to, cost)) = to else { return };
    *nth += 1;
    if let Some(why) = blocked(&s, me, &phone, &missions, &jobs, true) { phone.say(why); return; }
    let far = (to[0] - at.x).hypot(to[1] - at.z);
    if far < 60.0 { phone.say("Shu yerning o‘zi-ku. Haydovchi sizga qo‘l silkiyapti."); return; }
    if save.money < cost { phone.say(POOR[*nth % POOR.len()].replace("{}", &som(save.money))); return; }
    trip.0 = Some(Going { name, to: Some(to), price: cost, hours: hours(far * 1.3), t: 0.0, moved: false });
    phone.close();
}

const TIMES: [(&str, &str, f64); 4] = [("Tonggacha", "Soat 07:00. Non hidi ko‘chaga chiqadi", 7.0), ("Tushgacha", "Soat 12:00. Osh ham aynan shu paytda", 12.0), ("Kechgacha", "Soat 19:30. Chiroqlar yonadi", 19.5), ("Yarim tungacha", "Soat 00:00. Onangiz bilib qolmasin", 0.0)];
/// At least a quarter of an hour ahead
fn until(hour: f64, to: f64) -> f64 { let h = (to - hour).rem_euclid(24.0); if h < 0.25 { h + 24.0 } else { h } }

fn waiting(s: Stage, mut phone: ResMut<Phone>, (day, net, jobs, missions): (Res<Day>, Res<Net>, Res<Jobs>, Res<Missions>), mut trip: ResMut<Trip>) {
    const ID: &str = "vaqt";
    if !phone.shows(ID) { return; }
    if phone.asks(ID) { phone.page(Page { title: "Vaqt".into(), note: format!("Hozir {}. Qachongacha kutamiz?", day.clock()), rows: TIMES.iter().map(|t| Row::new(t.0).small(t.1)).collect() }); }
    let (Some(i), Some(me)) = (phone.picked(ID), &s.me) else { return };
    if net.client.is_some() { phone.say("Do‘stlar bilan o‘ynayapsiz. Vaqt hammaniki, bir o‘zingiz tezlatolmaysiz."); return; }
    if let Some(why) = blocked(&s, me, &phone, &missions, &jobs, false) { phone.say(why); return; }
    trip.0 = Some(Going { name: String::new(), to: None, price: 0, hours: until(day.hour, TIMES[i.min(3)].2), t: 0.0, moved: false });
    phone.close();
}

/// Off the street near a place, whatever kind of street it is
fn kerb(s: &Stage, nav: &Nav, [x, z]: [f64; 2]) -> (DVec3, f32) {
    let k = match [3, 1, 0].into_iter().filter_map(|r| nav.snap(x, z, r, None)).find(|p| p.distance < 45.0) { Some(p) => { let o = (p.width / 2.0 - 1.9).max(0.0); crate::missions::actors::Kerb { x: p.x - p.heading.cos() * o, z: p.z + p.heading.sin() * o, heading: p.heading, width: p.width } } None => s.kerb(nav, x, z) };
    s.stand(k)
}

fn trip(mut s: Stage, mut trip: ResMut<Trip>, mut phone: ResMut<Phone>, mut show: ResMut<Show>, mut save: ResMut<Save>, mut day: ResMut<Day>, mut voice: ResMut<Voice>, (missions, loading, net, clock): (Res<Missions>, Res<Loading>, Res<Net>, Res<Time<Real>>)) {
    let Some(g) = &mut trip.0 else { return };
    if s.paused.0 { return; }
    let Some(me) = &s.me else { trip.0 = None; phone.still = false; return };
    let hero = me.hero;
    let alive = s.people.get(hero).is_ok_and(|p| p.body.alive);
    if !g.moved && (missions.busy() || !alive) { trip.0 = None; (phone.still, show.fade) = (false, false); return; }
    g.t += clock.delta_secs().min(0.1);
    (phone.still, show.fade) = (true, true);
    if g.t < 0.5 { return; }
    if !g.moved {
        g.moved = true;
        g.t = 0.5;
        if let Some(to) = g.to {
            if !save.spend(g.price) { trip.0 = None; (phone.still, show.fade) = (false, false); return; }
            save.phone.book("Taksi", -(g.price as i64));
            show.money = save.money;
            s.town.need(to[0], to[1]);
            let (at, heading) = kerb(&s, &missions.nav, to);
            if let Ok(mut p) = s.people.get_mut(hero) { let health = p.body.health; p.body.stand(at, heading); p.body.health = health; }
            s.chase.behind(heading);
            info!("a taxi to {} for {}, at {:.0}, {:.0}", g.name, g.price, at.x, at.z);
        }
        if net.client.is_none() { day.pass(g.hours); info!("{:.2} hours pass", g.hours); }
        return;
    }
    // the houses there come first
    if g.t < 1.4 || g.to.is_some() && !loading.done() && g.t < 10.0 { return; }
    let g = trip.0.take().unwrap();
    (phone.still, show.fade) = (false, false);
    if g.to.is_some() { trip.1 += 1; let line = DRIVERS[trip.1 % DRIVERS.len()]; voice.say(&mut show, "Taksichi", line, 5.0); s.tune(Tune::Cash); }
    else { voice.tip(&mut show, &format!("Soat {}", day.clock()), 4.0); }
}

// ---------- messages

/// Whether this one may come now
fn due(l: &[&str; 4], save: &Save, day: &Day) -> bool {
    !save.phone.sent.iter().any(|s| s == l[0]) && match l[1] { "" => true, "boy" => save.money >= 1_000_000, "yomgir" => day.rain > 0.3, "tun" => day.hour < 4.0 || day.hour >= 23.0, "surat" => save.phone.photos >= 3, id => save.done.contains_key(id) }
}
/// Those with a reason come before those that come anyway
fn next(save: &Save, day: &Day) -> Option<&'static [&'static str; 4]> { LETTERS.iter().filter(|l| due(l, save, day)).min_by_key(|l| l[1].is_empty() && !matches!(l[0], "salom" | "ish")) }

fn letters(time: Res<Time>, mode: Res<State<Mode>>, (day, missions, show, me): (Res<Day>, Res<Missions>, Res<Show>, Res<Me>), mut save: ResMut<Save>, mut phone: ResMut<Phone>, mut chimes: ResMut<Chimes>, mut wait: Local<Option<f32>>, mut wrote: Local<bool>) {
    const ID: &str = "xabarlar";
    if *mode.get() != Mode::Playing { return; }
    let quiet = me.dead == 0.0 && !missions.busy() && !phone.still && !show.fade;
    let left = wait.get_or_insert(35.0);
    *left -= time.delta_secs();
    if *left < 0.0 && quiet { *left = 170.0; if let Some(l) = next(&save, &day) { save.phone.sent.push(l[0].into()); phone.letter(l[2], l[3]); } }
    if quiet && !phone.post.is_empty() {
        let (who, text) = phone.post.remove(0);
        info!("a message from {who}");
        if phone.app == Some(ID) { match phone.path.first_mut() { Some(i) => { *i += 1; if let Some(w) = phone.was.first_mut() { *w += 1; } } None => phone.at += 1 } }
        phone.toast = Some((who.clone(), text.clone(), 6.0));
        save.phone.letters.insert(0, Letter { who, text, at: day.clock(), read: false });
        save.phone.letters.truncate(30);
        save.write();
        chimes.0.push(Tune::Phone);
        *wrote = true;
    }
    if *wrote || phone.badges.is_empty() { *wrote = false; let n = save.phone.unread(); phone.badge(ID, n); }
    if !phone.asks(ID) { return; }
    match phone.path().first().copied() {
        None => {
            let rows = save.phone.letters.iter().map(|l| { let short: String = l.text.chars().take(34).collect(); Row::new(if l.read { l.who.clone() } else { format!("• {}", l.who) }).small(if l.text.chars().count() > 34 { short + "..." } else { short }).right(l.at.clone()).more() }).collect::<Vec<_>>();
            let note = match (rows.len(), save.phone.unread()) { (0, _) => "Hali hech kim yozmadi. Tinchlik ham boylik.".into(), (_, 0) => "Hammasi o‘qilgan".into(), (_, n) => format!("O‘qilmagan: {n}") };
            phone.page(Page { title: "Xabarlar".into(), note, rows });
        }
        Some(i) => {
            let Some(l) = save.phone.letters.get(i).cloned() else { return };
            if !l.read { save.phone.letters[i].read = true; save.write(); *wrote = true; }
            phone.page(Page { title: l.who, note: format!("Soat {}", l.at), rows: vec![Row::new(l.text).off()] });
        }
    }
}

// ---------- bank

fn bank(save: Res<Save>, mut phone: ResMut<Phone>) {
    const ID: &str = "bank";
    if !phone.asks(ID) { return; }
    let rows = save.phone.book.iter().map(|e| Row::new(e.what.clone()).right(format!("{}{}", if e.sum < 0 { "-" } else { "+" }, som(e.sum.unsigned_abs())))).collect::<Vec<_>>();
    let note = if rows.is_empty() { "Hali harakat yo‘q. Pul ham, xarajat ham.".into() } else { "So‘nggi harakatlar".to_string() };
    phone.page(Page { title: som(save.money), note, rows });
}

/// What nobody gave a name still appears in the bank
fn ledger(mut save: ResMut<Save>, mut last: Local<Option<u64>>) {
    if *last == Some(save.money) { return; }
    let k = save.money;
    if let Some(b) = save.phone.balance && b != k { let d = k as i64 - b as i64; save.phone.book(if d > 0 { "Kirim" } else { "Xarajat" }, d); }
    save.phone.balance = Some(k);
    if last.is_some() { save.write(); }
    *last = Some(k);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_and_hours() {
        assert_eq!((price(0.0), price(1000.0), price(5000.0)), (8000, 11000, 24000));
        assert_eq!((until(22.0, 7.0), until(7.0, 7.0), until(6.9, 7.0) > 24.0), (9.0, 24.0, true));
        assert!((hours(5000.0) - 1.0 / 3.0).abs() < 1e-9);
    }
    #[test]
    fn every_place_is_beside_a_street() {
        let nav = Nav::new(include_bytes!("../../../../../public/city/missions/roads.bin"), [-3000.0; 2], [3000.0; 2]);
        for Spot(n, x, z) in MARKETS.iter().chain(&FAMOUS) { let p = nav.snap(*x, *z, 0, None).unwrap(); assert!(p.distance < 300.0, "{n}: {:.0} m", p.distance); }
    }
    #[test]
    fn messages_come_in_a_good_order() {
        let (mut save, day) = (Save::default(), Day::default());
        save.done.insert("issiq-non".into(), default());
        let mut order = Vec::new();
        while let Some(l) = next(&save, &day) { save.phone.sent.push(l[0].into()); order.push(l[0]); assert!(order.len() < 30); }
        assert_eq!(&order[..4], &["salom", "ish", "non", "ona"]);
        assert!(!order.contains(&"boy") && !order.contains(&"tort"));
        save.money = 2_000_000;
        assert_eq!(next(&save, &day).unwrap()[0], "boy");
    }
    #[test]
    fn money_that_nobody_named_is_seen() {
        let mut app = bevy::app::App::new();
        let mut s = Save::default();
        s.money = 500;
        app.insert_resource(s).add_systems(Update, ledger);
        app.update();
        { let mut s = app.world_mut().resource_mut::<Save>(); assert!(s.phone.book.is_empty()); s.money = 300; s.phone.book("Choy", -200); }
        app.update();
        app.world_mut().resource_mut::<Save>().money = 1300;
        app.update();
        let b: Vec<_> = app.world().resource::<Save>().phone.book.iter().map(|e| (e.what.clone(), e.sum)).collect();
        assert_eq!(b, [("Kirim".to_string(), 1000), ("Choy".into(), -200)]);
    }
}
