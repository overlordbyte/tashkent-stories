//! What there is to find and to boast about: fifty golden piyolas, ramps to jump from, what the player has done so far, and prizes for it. All of it is kept in the saved game (`feats`) and shown in the telephone, app «Yutuqlar».
//! `spots.rs` says where things are; the shapes are in `craft/model.rs`.

mod prizes;
pub mod spots;

use crate::atlas::{Pin, icons::Icon};
use crate::car::{Auto, Mine, Paused};
use crate::city::Town;
use crate::craft::{Crafts, model};
use crate::look::{Solid, solid};
use crate::missions::{chime::{Chimes, Tune}, hud::Show, metres, save::{Save, som}};
use crate::people::{People, Person, body::{Event, Mode as Moving, Seat}, hero::Me, theft::Stolen};
use crate::phone::{self, App as Tile, Page, Phone, Row};
use crate::police::Police;
use crate::ui::{Cover, Face, Mode, font};
use bevy::light::NotShadowCaster;
use bevy::math::DVec3;
use bevy::prelude::*;
use prizes::PRIZES;
use serde::{Deserialize, Serialize};
use shared::physics::Controls;
use spots::{BEND, CUPS, HIGH, LONG, RAMPS, WIDE};

/// For every piyola, and for all of them
const CUP: u64 = 25_000;
const ALL_CUPS: u64 = 10_000_000;
/// For the first good jump from a ramp
const JUMP: u64 = 100_000;

/// Metres, seconds and how often
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Kept {
    pub cups: Vec<u8>, /// the best jump from each ramp
    pub ramps: Vec<f32>, pub prizes: Vec<String>, pub time: f64, pub walked: f64, pub driven: f64, pub flown: f64, pub sailed: f64, pub swum: f64, pub glided: f64, pub metro: f64,
    /// how often got into a plane
    pub planes: u32,
    pub speed: f32, /// the longest jump in a car, the highest place
    pub leap: f32, pub height: f32, pub stolen: u32, pub robbed: u32, pub eaten: u32, pub died: u32, pub caught: u32, pub escaped: u32, pub stars: u8, pub earned: u64,
}
impl Kept { pub fn jumped(&self) -> usize { RAMPS.iter().zip(&self.ramps).filter(|(r, b)| **b as f64 >= r.goal).count() } }

/// For trying the game out: beside this piyola, before this ramp in a car, or a prize is shown
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq)]
pub enum Trial { #[default] None, Cup(usize), Ramp(usize), Show }
impl Trial {
    pub fn read(what: &str, n: usize) -> Trial { match what { "cup" => Trial::Cup(n.min(CUPS.len() - 1)), "ramp" => Trial::Ramp(n.min(RAMPS.len() - 1)), _ => Trial::Show } }
    pub fn start(&self) -> Option<[f64; 2]> { match self { Trial::Cup(n) => Some([CUPS[*n][0] + 6.0, CUPS[*n][2]]), Trial::Ramp(n) => { let r = RAMPS[*n]; let a = r.along(); Some([r.x - a[0] * 62.0, r.z - a[1] * 62.0]) } _ => None } }
}

/// A car in the air: where it left the ground, from which ramp, how high it was
struct Leap { from: DVec3, ramp: Option<usize>, t: f32 }
#[derive(Resource, Default)]
struct Feats { last: Option<DVec3>, leap: Option<Leap>, /// a jump that only counts when the car stays on its wheels
    landed: Option<(f32, Option<usize>, f32)>, was: (bool, bool, u8, u64, bool), save: f32, check: f32, news: Vec<(String, String)>, shown: Option<(String, String, f32)>, dirty: bool }
impl Feats { fn tell(&mut self, title: &str, text: String) { self.news.push((title.into(), text)); } }

#[derive(Component)]
struct Cup(usize);
#[derive(Component, Clone, Copy, PartialEq)]
enum Bit { Box, Title, Text }

const ID: &str = "yutuqlar";
const TILE: Tile = Tile { id: ID, name: "Yutuqlar", colour: 0xc08a1e, lines: &[&[[10.0, 6.0], [24.0, 6.0], [23.0, 15.0], [17.0, 19.0], [11.0, 15.0], [10.0, 6.0]], &[[10.0, 8.0], [5.5, 8.0], [6.5, 13.0], [11.0, 14.5]], &[[24.0, 8.0], [28.5, 8.0], [27.5, 13.0], [23.0, 14.5]], &[[17.0, 19.0], [17.0, 25.0]], &[[11.0, 27.0], [23.0, 27.0]]], rounds: &[] };

pub struct FeatsPlugin;
impl Plugin for FeatsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Feats>().init_resource::<Trial>()
            .add_systems(Startup, (|mut phone: ResMut<Phone>| phone.add(TILE), panel.after(crate::ui::setup)))
            .add_systems(Update, build.run_if(resource_added::<Town>))
            .add_systems(Update, (cups, jumps, count, give, toast).chain().after(People::After).run_if(resource_exists::<Me>).run_if(in_state(Mode::Playing)))
            .add_systems(Update, book.in_set(phone::Apps))
            .add_systems(Update, trial.before(crate::car::Driving).run_if(resource_exists::<Me>).run_if(in_state(Mode::Playing)))
            .add_systems(OnExit(Mode::Playing), |mut save: ResMut<Save>, f: Res<Feats>| if f.dirty { save.write(); })
            .add_systems(Last, |mut out: MessageReader<AppExit>, mut save: ResMut<Save>, f: Res<Feats>| if out.read().count() > 0 && f.dirty { save.write(); });
    }
}

fn build(mut commands: Commands, mut town: ResMut<Town>, mut meshes: ResMut<Assets<Mesh>>, mut store: ResMut<Assets<Solid>>, save: Res<Save>) {
    let gold = store.add(solid(StandardMaterial { base_color: Color::WHITE, metallic: 0.55, perceptual_roughness: 0.28, emissive: LinearRgba::rgb(0.16, 0.09, 0.012), cull_mode: None, ..default() }));
    let wood = store.add(solid(StandardMaterial { perceptual_roughness: 0.8, reflectance: 0.3, cull_mode: None, ..default() }));
    let cup = meshes.add(model::cup().mesh());
    let near = bevy::camera::visibility::VisibilityRange::abrupt(0.0, 160.0);
    for (i, c) in CUPS.iter().enumerate().filter(|(i, _)| !save.feats.cups.contains(&(*i as u8))) { commands.spawn((Cup(i), Mesh3d(cup.clone()), MeshMaterial3d(gold.clone()), Transform::from_xyz(c[0] as f32, c[1] as f32 + 0.6, c[2] as f32), NotShadowCaster, near.clone())); }
    let ramp = meshes.add(model::ramp(LONG as f32, WIDE as f32, HIGH as f32, BEND as f32).mesh());
    let far = bevy::camera::visibility::VisibilityRange::abrupt(0.0, 500.0);
    for r in &RAMPS {
        town.city.decks.push(r.deck());
        town.city.add_walls(&r.walls());
        commands.spawn((Mesh3d(ramp.clone()), MeshMaterial3d(wood.clone()), Transform::from_xyz(r.x as f32, 0.0, r.z as f32).with_rotation(Quat::from_rotation_y(r.heading as f32)), far.clone(), Pin { name: format!("Tramplin: {}", r.name), icon: Icon::Star, colour: 0xc08a1e, at: None }));
    }
}

/// They turn and float; whoever comes close has them
fn cups(mut commands: Commands, time: Res<Time>, me: Res<Me>, people: Query<&Person>, mut save: ResMut<Save>, mut f: ResMut<Feats>, mut show: ResMut<Show>, mut chimes: ResMut<Chimes>, mut all: Query<(Entity, &Cup, &mut Transform)>) {
    let Ok(p) = people.get(me.hero) else { return };
    let (at, t) = (p.body.place, time.elapsed_secs());
    let reach = if p.body.mode == Moving::Walk { 1.5 } else { 3.2 };
    for (e, c, mut tr) in &mut all {
        let [x, y, z] = CUPS[c.0];
        let far = (at.x - x).hypot(at.z - z);
        if far > 180.0 { continue; }
        tr.translation.y = y as f32 + 0.6 + (t * 1.7 + c.0 as f32).sin() * 0.08;
        tr.rotation = Quat::from_rotation_y(t * 1.4) * Quat::from_rotation_z(0.28);
        if far > reach || (at.y - y).abs() > 2.5 || !p.body.alive { continue; }
        commands.entity(e).despawn();
        save.feats.cups.push(c.0 as u8);
        let n = save.feats.cups.len();
        let pay = CUP + if n == CUPS.len() { ALL_CUPS } else { 0 };
        save.earn("piyola", pay, None);
        (show.money, show.plus) = (save.money, Some((pay, 4.0)));
        chimes.0.push(Tune::Point);
        info!("golden piyola {} found, {n} of {}", c.0, CUPS.len());
        f.tell("Oltin piyola", if n == CUPS.len() { "Hammasi topildi! Endi mehmonga choy quysa bo‘ladi.".into() } else { format!("{n} / {} topildi", CUPS.len()) });
    }
}

/// A car that leaves the ground, and how far it comes
fn jumps(time: Res<Time>, me: Res<Me>, cars: Query<&Mine>, mut save: ResMut<Save>, mut f: ResMut<Feats>, mut show: ResMut<Show>, mut chimes: ResMut<Chimes>) {
    let dt = time.delta_secs();
    let Some(m) = me.drives.and_then(|e| cars.get(e).ok()) else { (f.leap, f.landed) = (None, None); return };
    let at = DVec3::from_array(m.car.p);
    if let Some((far, ramp, t)) = f.landed.take() {
        if m.car.upside_down() { return; }
        if t < 0.8 { f.landed = Some((far, ramp, t + dt)); return; }
        let best = far > save.feats.leap;
        if best { save.feats.leap = far; f.dirty = true; }
        info!("a jump of {far:.1} m, ramp {ramp:?}");
        let Some(i) = ramp else { if best && far > 12.0 { f.tell("Eng uzun sakrash", metres(far as f64)); } return };
        if save.feats.ramps.len() < RAMPS.len() { save.feats.ramps.resize(RAMPS.len(), 0.0); }
        let (was, goal) = (save.feats.ramps[i], RAMPS[i].goal as f32);
        save.feats.ramps[i] = was.max(far);
        f.dirty = true;
        if far >= goal && was < goal {
            save.earn("tramplin", JUMP, None);
            (show.money, show.plus) = (save.money, Some((JUMP, 4.0)));
            chimes.0.push(Tune::Win);
            f.tell("Tramplin bajarildi", format!("{far:.0} m! {} / {}", save.feats.jumped(), RAMPS.len()));
        } else if far >= goal { f.tell("Sakrash", format!("{far:.0} m, eng yaxshisi {:.0} m", was.max(far))); }
        else { chimes.0.push(Tune::No); f.tell("Oz qoldi", format!("{far:.0} m. Kerak: {goal:.0} m, tezroq kiring")); }
        return;
    }
    if m.car.grounded == 0 {
        if f.leap.is_none() {
            let ramp = RAMPS.iter().position(|r| { let a = r.along(); let (dx, dz) = (at.x - r.x, at.z - r.z); let far = dx * a[0] + dz * a[1]; (LONG - 3.5..LONG + 5.0).contains(&far) && (dx * a[1] - dz * a[0]).abs() < WIDE / 2.0 + 0.5 });
            f.leap = Some(Leap { from: at, ramp, t: 0.0 });
        }
        if let Some(l) = &mut f.leap { l.t += dt; }
    } else if let Some(l) = f.leap.take() {
        let far = (at.x - l.from.x).hypot(at.z - l.from.z) as f32;
        // a car that is put back on the road has not flown
        if l.t > 0.35 && far < 40.0 + 100.0 * l.t && (l.ramp.is_some() || far > 8.0) { f.landed = Some((far, l.ramp, 0.0)); }
    }
}

fn count(time: Res<Time>, paused: Res<Paused>, me: Res<Me>, people: Query<&Person>, cars: Query<&Mine>, crafts: Option<Res<Crafts>>, police: Res<Police>, mut save: ResMut<Save>, mut f: ResMut<Feats>, mut told: MessageReader<crate::people::Happened>, mut stolen: MessageReader<Stolen>) {
    let dt = time.delta_secs();
    let (died, took) = (told.read().filter(|h| h.who == me.hero && matches!(h.what, Event::Died)).count(), stolen.read().filter(|s| s.thief == me.hero).count());
    let Ok(p) = people.get(me.hero) else { return };
    if paused.0 || dt <= 0.0 { return; }
    let at = p.body.place;
    let step = f.last.replace(at).map_or(0.0, |l| l.distance(at));
    let (held, stars, money) = (police.holds(), police.stars, save.money);
    let (sails, plane) = crafts.map_or((false, false), |c| (c.sails(), c.planes()));
    let (began, was_held, was_stars, was_money, was_plane) = std::mem::replace(&mut f.was, (true, held, stars, money, plane));
    let k = &mut save.feats;
    k.time += dt as f64;
    k.died += died as u32;
    k.planes += (plane && !was_plane) as u32;
    k.stolen += took as u32;
    // whoever is taken somewhere has not walked there
    if step < 130.0 * dt as f64 + 0.5 {
        match p.body.mode {
            Moving::Walk if at.y < -2.0 && step > 8.0 * dt as f64 => k.metro += step,
            Moving::Walk => k.walked += step, Moving::Seat if me.drives.is_some() => k.driven += step, Moving::Swim => k.swum += step, Moving::Glide => k.glided += step,
            Moving::Craft => if sails { k.sailed += step } else { k.flown += step }, _ => {}
        }
        if at.y < 1000.0 { k.height = k.height.max(at.y as f32); }
    }
    if let Some(m) = me.drives.and_then(|e| cars.get(e).ok()) && m.car.grounded > 1 { k.speed = k.speed.max(m.car.speed() as f32 * 3.6); }
    k.stars = k.stars.max(stars);
    if held && !was_held { k.caught += 1; }
    if stars == 0 && was_stars >= 2 && !held && !was_held && p.body.alive { k.escaped += 1; }
    if began { k.earned += money.saturating_sub(was_money); }
    f.dirty = true;
    f.save += dt;
    if f.save > 120.0 { f.save = 0.001; save.write(); f.dirty = false; }
}

fn give(time: Res<Time>, mut save: ResMut<Save>, mut f: ResMut<Feats>, mut show: ResMut<Show>, mut chimes: ResMut<Chimes>) {
    f.check += time.delta_secs();
    if f.check < 1.0 { return; }
    f.check = 0.0;
    // one at a time, so that each is seen
    if f.shown.is_some() || !f.news.is_empty() { return; }
    let Some(p) = PRIZES.iter().find(|p| !save.feats.prizes.iter().any(|q| q == p.id) && (p.now)(&save) >= p.goal) else { return };
    save.feats.prizes.push(p.id.into());
    save.earn("yutuq", p.pay, None);
    (show.money, show.plus) = (save.money, Some((p.pay, 4.0)));
    chimes.0.push(Tune::Win);
    info!("prize: {}", p.id);
    f.tell(&format!("Yutuq: {}", p.name), format!("{} +{}", p.text, som(p.pay)));
}

// ---------- on the screen

fn panel(mut commands: Commands, face: Res<Face>) {
    commands.spawn((Bit::Box, GlobalZIndex(7), BackgroundColor(Color::srgba(0.03, 0.035, 0.05, 0.86)), BorderColor::all(Color::srgb(0.93, 0.68, 0.2)),
        Node { display: Display::None, position_type: PositionType::Absolute, right: px(28), top: px(212), width: px(430), flex_direction: FlexDirection::Column, row_gap: px(3), padding: UiRect::axes(px(18), px(12)), border: UiRect::right(px(4)), border_radius: BorderRadius::all(px(6)), ..default() })).with_children(|p| {
        p.spawn((Bit::Title, Text::new(""), font(&face, 19.0), TextColor(Color::srgb(1.0, 0.78, 0.3))));
        p.spawn((Bit::Text, Text::new(""), font(&face, 16.0)));
    });
}
fn toast(time: Res<Time<Real>>, (paused, cover, show, phone): (Res<Paused>, Res<Cover>, Res<Show>, Res<Phone>), mut f: ResMut<Feats>, mut bits: Query<(&Bit, &mut Node, Option<&mut Text>)>) {
    if f.shown.is_none() && f.news.is_empty() { return; }
    let quiet = paused.0 || cover.0 || show.big.is_some() || show.talk.is_some();
    if !quiet {
        if let Some(s) = &mut f.shown { s.2 -= time.delta_secs().min(0.1); if s.2 <= 0.0 { f.shown = None; } }
        if f.shown.is_none() && !f.news.is_empty() { let (a, b) = f.news.remove(0); f.shown = Some((a, b, 5.0)); }
    }
    for (b, mut n, t) in &mut bits {
        if *b == Bit::Box { let d = if f.shown.is_some() && !quiet { Display::Flex } else { Display::None }; if n.display != d { n.display = d; }
            // beside the telephone, not behind it
            let right = px(if phone.is_open() { 440 } else { 28 });
            if n.right != right { n.right = right; } }
        if let (Some(mut t), Some(s)) = (t, &f.shown) { let w = if *b == Bit::Title { &s.0 } else { &s.1 }; if t.0 != *w { t.0.clone_from(w); } }
    }
}

// ---------- in the telephone

fn long(m: f64) -> String { if m < 1000.0 { format!("{m:.0} m") } else { format!("{:.1} km", m / 1000.0).replace('.', ",") } }
fn times(n: u32) -> String { format!("{n} marta") }
/// Which way something is, in words
fn whither(dx: f64, dz: f64) -> &'static str { ["shimolda", "shimoli-sharqda", "sharqda", "janubi-sharqda", "janubda", "janubi-g‘arbda", "g‘arbda", "shimoli-g‘arbda"][((dx.atan2(-dz) / std::f64::consts::FRAC_PI_4).round() as i32).rem_euclid(8) as usize] }

fn book(mut phone: ResMut<Phone>, save: Res<Save>, me: Option<Res<Me>>, people: Query<&Person>, mut atlas: ResMut<crate::atlas::Atlas>, mut way: ResMut<crate::way::Way>, missions: Option<Res<crate::missions::Missions>>) {
    if !phone.shows(ID) { return; }
    let at = me.and_then(|m| people.get(m.hero).ok()).map_or(DVec3::ZERO, |p| p.body.place);
    let far = |x: f64, z: f64| (x - at.x).hypot(z - at.z);
    let k = &save.feats;
    if phone.path().first() == Some(&3) && let (Some(n), Some(missions)) = (phone.picked(ID), &missions) && let Some(r) = RAMPS.get(n) { crate::atlas::mark(&mut atlas, &mut way, missions, Vec2::new(r.x as f32, r.z as f32), format!("Tramplin: {}", r.name)); phone.say("Xaritada belgilandi"); }
    if !phone.asks(ID) { return; }
    let page = match phone.path().first() {
        None => Page { title: "Yutuqlar".into(), note: format!("Umumiy natija: {:.0} %", share(&save) * 100.0), rows: vec![
            Row::new("Yutuqlar").right(format!("{} / {}", k.prizes.len(), PRIZES.len())).more(), Row::new("Statistika").more(),
            Row::new("Oltin piyolalar").right(format!("{} / {}", k.cups.len(), CUPS.len())).more(), Row::new("Tramplinlar").right(format!("{} / {}", k.jumped(), RAMPS.len())).more()] },
        Some(0) => {
            let mut all: Vec<_> = PRIZES.iter().map(|p| { let has = k.prizes.iter().any(|q| q == p.id); ((!has as u8, -((p.now)(&save) / p.goal)), Row::new(p.name).small(p.text).right(if has { "olindi".into() } else { format!("{:.0} %", ((p.now)(&save) / p.goal * 100.0).min(99.0).floor()) }).off()) }).collect();
            all.sort_by(|a, b| b.0.0.cmp(&a.0.0).then(a.0.1.total_cmp(&b.0.1)));
            Page { title: "Yutuqlar".into(), note: format!("Olindi: {} / {}", k.prizes.len(), PRIZES.len()), rows: all.into_iter().map(|r| r.1).collect() }
        }
        Some(1) => {
            let row = |a: &str, b: String| Row::new(a).right(b).off();
            let minutes = (k.time / 60.0) as u64;
            let done = prizes::story(&save);
            Page { title: "Statistika".into(), note: "Shu kompyuterdagi o‘yiningiz".into(), rows: vec![
                row("O‘yin vaqti", format!("{} soat {} daqiqa", minutes / 60, minutes % 60)), row("Topilgan pul", som(k.earned)), row("Topshiriqlar", done.to_string()), row("Piyoda", long(k.walked)), row("Mashinada", long(k.driven)), row("Metroda", long(k.metro)), row("Vertolyot va samolyotda", long(k.flown)), row("Samolyotda uchildi", times(k.planes)), row("Qayiqda", long(k.sailed)), row("Suzib", long(k.swum)),
                row("Eng katta tezlik", format!("{:.0} km/soat", k.speed)), row("Eng uzun sakrash", format!("{:.0} m", k.leap)), row("Eng baland joy", format!("{:.0} m", k.height)), row("Olib qochilgan mashina", k.stolen.to_string()), row("Tunalgan do‘kon", k.robbed.to_string()),
                row("Eng ko‘p yulduz", k.stars.to_string()), row("Politsiyadan qochildi", times(k.escaped)), row("Qo‘lga tushildi", times(k.caught)), row("Hushdan ketildi", times(k.died)), row("Yeyilgan somsa", format!("{} ta", k.eaten))] }
        }
        Some(2) => {
            let mut left: Vec<_> = CUPS.iter().enumerate().filter(|(i, _)| !k.cups.contains(&(*i as u8))).map(|(_, c)| (far(c[0], c[2]), *c)).collect();
            left.sort_by(|a, b| a.0.total_cmp(&b.0));
            // roughly: the last steps are for the player's own eyes
            let mut rows: Vec<Row> = left.iter().take(5).map(|(d, c)| Row::new(if *d < 60.0 { "Shu atrofda".into() } else { format!("{}, {} m chamasi", whither(c[0] - at.x, c[2] - at.z), ((d / 50.0).round() * 50.0) as u32) }).small(if c[1] > 0.0 { "tom ustida" } else { "uylar orasida" }).off()).collect();
            if rows.is_empty() { rows.push(Row::new("Hammasi topildi").off()); }
            Page { title: "Oltin piyolalar".into(), note: format!("Topildi: {} / {}. Eng yaqinlari:", k.cups.len(), CUPS.len()), rows }
        }
        _ => Page { title: "Tramplinlar".into(), note: "Enter: xaritada belgilash".into(), rows: RAMPS.iter().enumerate().map(|(i, r)| { let b = k.ramps.get(i).copied().unwrap_or(0.0); Row::new(r.name).small(format!("{} narida, kerak: {:.0} m", long(far(r.x, r.z)), r.goal)).right(if b as f64 >= r.goal { format!("bajarildi, {b:.0} m") } else if b > 0.0 { format!("{b:.0} m") } else { "—".into() }) }).collect() },
    };
    phone.page(page);
}
/// How much of everything there is has been done
fn share(save: &Save) -> f64 { let k = &save.feats; (k.prizes.len() as f64 / PRIZES.len() as f64 + k.cups.len() as f64 / CUPS.len() as f64 + k.jumped() as f64 / RAMPS.len() as f64) / 3.0 }

// ---------- by itself, for trying it out

fn trial(trial: Res<Trial>, time: Res<Time>, me: Res<Me>, town: Res<Town>, mut auto: ResMut<Auto>, mut f: ResMut<Feats>, mut people: Query<&mut Person>, mut cars: Query<(&crate::car::Ride, &mut Mine)>, mut t: Local<(f32, u8)>) {
    if *trial == Trial::None { return; }
    t.0 += time.delta_secs();
    let Ok(mut p) = people.get_mut(me.hero) else { return };
    match *trial {
        Trial::Show if t.1 == 0 && t.0 > 3.0 => { t.1 = 1; f.tell("Yutuq: Sinov", "Shu yozuv ekranda besh soniya turadi.".into()); }
        Trial::Cup(n) if t.1 == 0 && t.0 > 4.0 => { t.1 = 1; let [x, y, z] = CUPS[n]; p.body.stand(DVec3::new(x + 3.0, y, z), -1.57); }
        Trial::Cup(n) if t.1 == 1 && t.0 > 9.0 => { t.1 = 2; let [x, y, z] = CUPS[n]; p.body.stand(DVec3::new(x + 0.8, y, z), -1.57); }
        Trial::Ramp(n) => {
            let Ok((r, mut m)) = cars.get_mut(me.own) else { return };
            let k = RAMPS[n];
            let a = k.along();
            if t.1 == 0 && t.0 > 2.0 { t.1 = 1; m.car.reset(&town.city, k.x - a[0] * 66.0, k.z - a[1] * 66.0, k.heading, 0.1); }
            else if t.1 == 1 && t.0 > 2.5 { t.1 = 2; p.body.stand(r.vehicle.outside(r.cabin.door(0) * Vec3::new(1.3, 0.0, 1.0)), 0.0); }
            else if t.1 == 2 && t.0 > 3.0 { t.1 = 3; p.body.enter(Seat { car: me.own, n: 0 }, r); }
            else if t.1 == 3 && me.drives == Some(me.own) {
                // straight at the middle of it
                let (dx, dz) = (m.car.p[0] - k.x, m.car.p[2] - k.z);
                let (far, side) = (dx * a[0] + dz * a[1], dx * a[1] - dz * a[0]);
                let off = (m.car.heading() - k.heading + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
                let steer = if far < 0.0 { (-side * 0.12 - off * 1.6).clamp(-0.6, 0.6) } else { 0.0 };
                *auto = Auto(Some(vec![(0.0, if far < 25.0 { Controls { throttle: 1.0, steer, ..default() } } else if m.car.grounded == 0 { Controls::default() } else { Controls { brake: 0.8, ..default() } })]), 0.0);
                if far > -2.0 && far < 60.0 && t.0 > 0.0 { info!("ramp: {far:.1} m along, {side:.1} aside, {:.1} high, {:.0} km/h, {} wheels", m.car.p[1], m.car.speed() * 3.6, m.car.grounded); }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prizes_can_be_won() {
        let mut ids: Vec<_> = PRIZES.iter().map(|p| p.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), PRIZES.len());
        let mut s = Save::default();
        assert!(PRIZES.iter().all(|p| (p.now)(&s) < p.goal && p.goal > 0.0), "nothing is given for nothing: {:?}", PRIZES.iter().find(|p| (p.now)(&s) >= p.goal).map(|p| p.id));
        s.feats = Kept { cups: (0..CUPS.len() as u8).collect(), ramps: vec![90.0; RAMPS.len()], time: 1e6, walked: 1e6, driven: 1e7, flown: 1e6, sailed: 1e6, swum: 1e6, glided: 1e5, metro: 1e6, speed: 400.0, leap: 90.0, height: 900.0, stolen: 99, robbed: 99, eaten: 99, escaped: 99, stars: 5, earned: 1 << 40, ..default() };
        for p in PRIZES.iter().filter(|p| !["vazifa", "hikoya", "taksi", "kuryer", "boy", "uy", "biznes", "kiyim", "bank"].contains(&p.id)) { assert!((p.now)(&s) >= p.goal, "{}", p.id); }
        assert_eq!((whither(0.0, -5.0), whither(5.0, 0.0), whither(-5.0, 5.0)), ("shimolda", "sharqda", "janubi-g‘arbda"));
    }
}
