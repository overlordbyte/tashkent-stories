//! Places to spend money: clothes shops, barbers, stalls with food, homes and businesses, all in one way: a sign and a ring at the door, E, and a panel at the side while the camera looks at the player.
//! `spots.rs` says where they stand, `front.rs` builds what is seen of them, `keep.rs` has prices and what is kept in the saved game (one field, `shops`), `screen.rs` is the panel, `dress.rs` puts the clothes on.
//! Whoever wants to know what the player has reads `save.shops`: `owns`, `homes`, `wear`, `snacks`.

mod dress;
mod front;
pub mod keep;
mod screen;
pub mod spots;

use crate::arms::{Control, Fighter, Hand};
use crate::atlas::{Pin, icons::Icon};
use crate::car::{self, Paused};
use crate::city::Town;
use crate::day::Day;
use crate::lan::Net;
use crate::look::{Solid, solid};
use crate::missions::{Missions, actors::{Actor, Speech, Stage, flat}, chime::Tune, hud::Show, marks::{AMBER, Mark}, save::{Save, som}};
use crate::people::{People, Person, body::Mode as Moving, hero::Me, looks::{FOLK, WHO}, motion::bone};
use crate::phone::{self, App as Tile, Page as Sheet, Phone, Row as Line, Voice};
use crate::police::Police;
use crate::tuning::{Doors, Trial as Garaged};
use crate::ui::{Cover, Mode, Touch};
use bevy::input::{InputSystems, mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll}};
use bevy::math::DVec3;
use bevy::prelude::*;
use keep::{MENU, SNACK, TRADES};
use screen::{After, Desk, Do, Knob, Page, Panel};
use shared::physics::World as _;
use spots::{ALL, Kind, Spot};

/// For trying the game out: begins before this door, and buys or robs by itself. Nothing of it is written into the saved game
#[derive(Resource, Default)]
pub struct Trial { pub place: Option<usize>, pub what: Drill, t: f32, i: usize }
#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub enum Drill { #[default] None, /// goes in
    Open, Buy, Rob }

struct Eat { t: f32, good: f32 }
struct Rob { i: usize, t: f32, /// seconds since the money was handed over
    done: Option<f32> }
pub struct Open { i: usize, pub desk: Desk, turn: f32, /// where the camera looks and from how far
    sight: Vec2, page: Page, repeat: f32, sleep: Option<f32>, drags: bool }

#[derive(Resource, Default)]
pub struct Shops {
    pub open: Option<Open>, /// the door that the player stands at
    near: Option<usize>, say: Option<(&'static str, f32)>, sellers: Vec<(usize, Actor)>, rob: Option<Rob>, eat: Option<Eat>, ring: Option<(Entity, usize)>, hidden: bool, dice: u32, look: f32, after: Vec<After>, night: Option<Entity>,
}

pub struct PlacesPlugin;
impl Plugin for PlacesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Shops>().init_resource::<Trial>().init_resource::<dress::Dress>()
            .add_systems(Startup, (tiles, bite.after(crate::look::setup)))
            .add_systems(Update, build.run_if(resource_added::<Town>))
            .add_systems(PreUpdate, hands.after(InputSystems).after(Doors).before(phone::Keys).run_if(resource_exists::<Town>))
            .add_systems(Update, work.run_if(resource_exists::<Missions>).after(People::Think).after(crate::missions::play).before(People::Move).before(Control))
            .add_systems(Update, (earn, (business, bag).in_set(phone::Apps)))
            .add_systems(Update, (dress::step.run_if(resource_exists::<Me>), screen::draw).after(People::After))
            .add_systems(PostUpdate, in_hand.before(TransformSystems::Propagate))
            .add_systems(OnExit(Mode::Playing), |mut save: ResMut<Save>| if !save.shops.firms.is_empty() { save.write(); })
            .add_systems(Last, |mut out: MessageReader<AppExit>, mut save: ResMut<Save>| if out.read().count() > 0 && !save.shops.firms.is_empty() { save.write(); });
    }
}

fn build(mut commands: Commands, mut town: ResMut<Town>, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut store: ResMut<Assets<Solid>>) {
    front::spawn(&mut commands, &mut meshes, &mut images, &mut store);
    for s in ALL.iter().filter(|s| s.inside(&town.city)).collect::<Vec<_>>() {
        town.city.add(&s.walls(), &[]);
        let icon = match s.kind { Kind::Clothes => Icon::Shop, Kind::Barber => Icon::Barber, Kind::Food => Icon::Food, Kind::Home => Icon::Home, Kind::Firm => Icon::Firm };
        commands.spawn(Pin { name: if s.kind == Kind::Firm { format!("{} ({})", s.name, TRADES[s.n].what.to_lowercase()) } else { s.name.into() }, icon, colour: icon.colour(), at: Some(Vec2::new(s.x as f32, s.z as f32)) });
    }
}

/// Time played fills the tills
fn earn(time: Res<Time>, mode: Res<State<Mode>>, paused: Res<Paused>, mut save: ResMut<Save>, mut t: Local<f64>) {
    if *mode.get() != Mode::Playing || paused.0 { return; }
    *t += time.delta_secs_f64();
    if *t > 1.0 { let dt = std::mem::take(&mut *t); save.shops.pass(dt); }
}

// ---------- keys and mouse

#[derive(bevy::ecs::system::SystemParam)]
struct Hands<'w, 's> {
    keys: ResMut<'w, ButtonInput<KeyCode>>, mouse: ResMut<'w, ButtonInput<MouseButton>>, moved: Res<'w, AccumulatedMouseMotion>, wheel: ResMut<'w, AccumulatedMouseScroll>, pads: Query<'w, 's, &'static mut Gamepad>, window: Query<'w, 's, &'static Window, With<bevy::window::PrimaryWindow>>,
    panel: Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform), With<Panel>>, knobs: Query<'w, 's, (&'static Knob, &'static Touch), Changed<Touch>>,
}

/// Before the telephone and everything in the city; while the panel is open nothing is left for them
fn hands(time: Res<Time<Real>>, mode: Res<State<Mode>>, paused: Res<Paused>, mut h: Hands, mut shops: ResMut<Shops>, mut save: ResMut<Save>, mut show: ResMut<Show>, mut chimes: ResMut<crate::missions::chime::Chimes>, mut cover: ResMut<Cover>, mut me: Option<ResMut<Me>>, people: Query<&Person>, mut trial: ResMut<Trial>, mut was: Local<bool>) {
    let dt = time.delta_secs().min(0.1);
    let v = &mut *shops;
    let alive = *mode.get() == Mode::Playing && me.as_ref().and_then(|m| people.get(m.hero).ok()).is_some_and(|p| p.body.alive);
    if !alive && v.open.is_some() { v.open = None; show.fade = false; }
    if let Some(o) = &mut v.open && !paused.0 {
        let mut tunes = Vec::new();
        let mut after = After::Stay;
        o.desk.tick(dt);
        if o.sleep.is_none() {
            let d = &mut o.desk;
            let hit = |b: GamepadButton| h.pads.iter().any(|g| g.just_pressed(b));
            let way = [(KeyCode::ArrowUp, GamepadButton::DPadUp, -1), (KeyCode::ArrowDown, GamepadButton::DPadDown, 1)].into_iter().find(|w| h.keys.pressed(w.0) || h.pads.iter().any(|g| g.pressed(w.1)));
            if let Some((key, b, by)) = way {
                if h.keys.just_pressed(key) || hit(b) { o.repeat = 0.38; d.step(by, &mut save, &mut tunes); } else { o.repeat -= dt; if o.repeat <= 0.0 { o.repeat += 0.09; d.step(by, &mut save, &mut tunes); } }
            }
            if h.keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) || hit(GamepadButton::South) { after = d.press(&mut save, &mut tunes); }
            else if h.keys.any_just_pressed([KeyCode::Escape, KeyCode::Backspace]) || hit(GamepadButton::East) { after = d.back(&mut save, &mut tunes); }
            for (k, t) in &h.knobs { if *t == Touch::Pressed { after = d.click(k.0, &mut save, &mut tunes); break; } }
            // whoever tries it out presses the lines one after another
            if trial.what == Drill::Buy { trial.t += dt; if trial.t > 1.6 { trial.t = 0.0; let i = trial.i; trial.i += 1; match errand(ALL[o.i].kind, i, d) { Some(what) => { info!("the drill: {what:?}"); after = d.act(what, true, &mut save, &mut tunes); } None => { trial.what = Drill::None; info!("the drill is over, {} left", som(save.money)); } } } }
            let cursor = h.window.single().ok().and_then(Window::physical_cursor_position);
            let over = cursor.is_some_and(|c| h.panel.iter().any(|(n, t)| n.contains_point(*t, c)));
            if h.mouse.just_pressed(MouseButton::Left) { o.drags = !over; }
            if !h.mouse.pressed(MouseButton::Left) { o.drags = false; }
            if o.drags { o.turn += h.moved.delta.x * 0.009; }
            for g in &h.pads { let r = g.right_stick(); if r.x.abs() > 0.15 { o.turn += r.x * dt * 3.0; } }
            if over && h.wheel.delta.y != 0.0 { d.scroll(-h.wheel.delta.y.signum() as i32 * 2); }
        }
        if !tunes.is_empty() { show.money = save.money; chimes.0.extend(tunes); }
        if after != After::Stay { v.after.push(after); }
        for k in [KeyCode::KeyE, KeyCode::KeyX, KeyCode::KeyT, KeyCode::KeyM, KeyCode::KeyG, KeyCode::KeyF, KeyCode::KeyQ, KeyCode::KeyR, KeyCode::Escape, KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Backspace, KeyCode::Tab] { h.keys.clear_just_pressed(k); }
        for b in [MouseButton::Left, MouseButton::Right] { h.mouse.clear_just_pressed(b); }
        h.wheel.delta = Vec2::ZERO;
        for mut g in &mut h.pads { for b in [GamepadButton::DPadUp, GamepadButton::DPadDown, GamepadButton::DPadLeft, GamepadButton::DPadRight, GamepadButton::South, GamepadButton::East, GamepadButton::North, GamepadButton::West] { g.digital_mut().clear_just_pressed(b); } }
    }
    let on = v.open.is_some();
    if !on && !*was { return; }
    *was = on;
    if cover.0 != on { cover.0 = on; }
    if let Some(me) = &mut me && me.hold != on { me.hold = on; }
}

/// What the drill does in a place, one after another
fn errand(kind: Kind, i: usize, d: &Desk) -> Option<Do> {
    use keep::Slot::*;
    let shelf = |s, n: usize| if i % 2 == 0 { Do::Go(Page::Shelf(s)) } else { Do::Try(s, n) };
    let who = crate::people::attire::suits(d.look);
    Some(match (kind, i) {
        (Kind::Clothes, 0..12) => { let l = [(Hat, 4), (Glasses, 2), (Bag, 1), (Shirt, 4), (Trousers, 8), (Shoes, 1)]; let (s, n) = l[i / 2]; if s.suits(who) { shelf(s, n) } else { Do::Nothing } }
        (Kind::Barber, 0..4) => { let (s, n) = [(Hair, 4), (Beard, 3)][i / 2]; if s.suits(who) { shelf(s, n) } else { Do::Nothing } }
        (Kind::Food, 0) => Do::Pack, (Kind::Food, 1) => Do::Eat(ALL[d.i].n), (Kind::Home | Kind::Firm, 0) => Do::Settle, (Kind::Home, 1) => Do::Go(Page::Closet), (Kind::Home, 2) => Do::Go(Page::Front), (Kind::Home, 3) => Do::Begin, (Kind::Home, 4) => Do::Car, (Kind::Home, 5) => Do::Sleep, (Kind::Firm, 1..6) => Do::Nothing, (Kind::Firm, 6) => Do::Collect,
        _ => return None,
    })
}

// ---------- the city

/// Sellers are there when the player is so near
const CALL: f64 = 55.0;
fn seller(i: usize) -> Actor {
    let s = &ALL[i];
    // cooks behind the food, and nobody sells shirts in the clothes of another trade
    let (cook, trade) = (|k: u8| WHO[k as usize].about.starts_with("Oshpaz"), |k: u8| ["kiyimi", "xalati", "Uchuvchi", "Ishchi"].iter().any(|w| WHO[k as usize].about.contains(w)));
    let grown: Vec<u8> = (0..*FOLK as u8).filter(|k| (24..70).contains(&WHO[*k as usize].age) && if s.kind == Kind::Food && i % 2 == 0 { cook(*k) } else { !trade(*k) }).collect();
    let [x, z] = s.seller();
    Actor::new(grown[(i * 7 + 3) % grown.len()], DVec3::new(x, 0.0, z), s.heading as f32)
}
fn trades(i: usize) -> bool { ALL[i].kind != Kind::Home }
fn robbed(i: usize) -> bool { matches!(ALL[i].kind, Kind::Food | Kind::Clothes) }

type Rest<'w> = (Res<'w, State<Mode>>, Res<'w, Net>, Res<'w, Missions>, Res<'w, phone::jobs::Jobs>, Res<'w, Phone>, Res<'w, Garaged>);
fn work(mut s: Stage, mut shops: ResMut<Shops>, mut save: ResMut<Save>, mut show: ResMut<Show>, mut voice: ResMut<Voice>, mut police: ResMut<Police>, mut day: ResMut<Day>, mut hand: ResMut<Hand>, mut fighters: Query<&mut Fighter>, mut trial: ResMut<Trial>, (mode, net, missions, jobs, phone, garaged): Rest, mut lamps: Query<(&mut PointLight, &mut Transform, &mut Visibility), (Without<Camera3d>, Without<crate::people::crowd::Passer>)>) {
    let v = &mut *shops;
    if *mode.get() != Mode::Playing { // the city was left
        if v.open.take().is_some() || std::mem::take(&mut v.hidden) { s.chase.scene = None; show.fade = false; }
        for (_, a) in std::mem::take(&mut v.sellers) { s.dismiss(a); }
        if let Some((e, _)) = v.ring.take() { s.commands.entity(e).try_despawn(); }
        (v.rob, v.eat, v.near) = (None, None, None);
        return;
    }
    let (dt, Some(hero)) = (s.time.delta_secs().min(0.1), s.me.as_ref().map(|m| m.hero)) else { return };
    if s.paused.0 { return; }
    v.dice = v.dice.wrapping_mul(1664525).wrapping_add(1013904223 ^ (dt * 1e6) as u32);
    // the drill goes to its door
    if let Some(i) = trial.place.take() {
        let (at, face) = if trial.what == Drill::Rob { (ALL[i].point(if ALL[i].kind.free() { -0.6 } else { 1.5 }, 5.0), ALL[i].heading as f32 + std::f32::consts::PI) } else { (ALL[i].pad(), ALL[i].heading as f32) };
        s.town.need(at[0], at[1]);
        let to = s.ground(at[0], at[1]);
        if let Ok(mut p) = s.people.get_mut(hero) { p.body.stand(to, face); p.body.health = 40.0; }
        s.chase.behind(face);
        save.trial(60_000_000);
        show.money = save.money;
    }
    let Ok(p) = s.people.get(hero) else { return };
    let (at, walks, alive, hearth) = (p.body.place, p.body.mode == Moving::Walk && !p.body.pinned, p.body.alive, p.body.health);
    let gap = |i: usize| (ALL[i].x - at.x).hypot(ALL[i].z - at.z);
    if let Some((_, t)) = &mut v.say { *t -= dt; if *t < 0.0 { v.say = None; } }

    // who sells
    v.look -= dt;
    if v.look <= 0.0 {
        v.look = 0.4;
        for i in 0..ALL.len() { if trades(i) && gap(i) < CALL && at.y > -1.0 && save.shops.shut(i) == 0.0 && !v.sellers.iter().any(|s| s.0 == i) { v.sellers.push((i, seller(i))); } }
        let busy = v.rob.as_ref().map(|r| r.i);
        let (keep, go): (Vec<_>, Vec<_>) = std::mem::take(&mut v.sellers).into_iter().partition(|(i, _)| gap(*i) < CALL + 15.0 && at.y > -1.0 && (save.shops.shut(*i) == 0.0 || busy == Some(*i) || gap(*i) < 25.0));
        v.sellers = keep;
        for (_, a) in go { s.dismiss(a); }
        // and the ring at the closest door
        let next = (0..ALL.len()).filter(|i| gap(*i) < 90.0 && v.open.is_none() && at.y > -1.0).min_by(|a, b| gap(*a).total_cmp(&gap(*b)));
        if v.ring.map(|r| r.1) != next {
            if let Some((e, _)) = v.ring.take() { s.commands.entity(e).try_despawn(); }
            if let Some(i) = next { let [x, z] = ALL[i].pad(); v.ring = Some((s.commands.spawn((Mark { blip: false, ..Mark::ring(Vec2::new(x as f32, z as f32), 0.95, 0.6, AMBER) }, Transform::default(), Visibility::default())).id(), i)); }
        }
    }
    // the closest place has a lamp of its own at night, so that it is never too dark to choose
    let lit = v.open.as_ref().map(|o| o.i).or(v.ring.map(|r| r.1)).filter(|_| day.lamps > 0.02);
    if lit.is_some() || v.night.is_some() {
        let night = *v.night.get_or_insert_with(|| s.commands.spawn((PointLight { color: Color::srgb(1.0, 0.86, 0.68), intensity: 0.0, range: 10.0, ..default() }, Transform::default(), Visibility::Hidden)).id());
        if let Ok((mut l, mut t, mut seen)) = lamps.get_mut(night) {
            seen.set_if_neq(if lit.is_some() { Visibility::Visible } else { Visibility::Hidden });
            if let Some(i) = lit { let [x, z] = ALL[i].point(-0.9, 3.7); l.intensity = 14.0 * 4.0 * std::f32::consts::PI * day.lamps; t.translation = Vec3::new(x as f32, s.town.city.height_at(x, z, 0.5) as f32 + 2.8, z as f32); }
        }
    }
    let robbed_now = v.rob.as_ref().map(|r| (r.i, r.done));
    for (i, a) in &mut v.sellers {
        let here = v.open.as_ref().is_some_and(|o| o.i == *i);
        let threat = robbed_now.is_some_and(|r| r.0 == *i);
        a.facing = (here || threat || flat(a.at, at) < 6.0).then_some(at);
        a.speech = if here && v.eat.is_some() { Speech::Talk } else { Speech::None };
        s.act(a, dt);
        if a.ok && let Some(e) = a.body && let Ok(mut p) = s.people.get_mut(e) { let b = &mut p.body; b.spared = true; b.health = 100.0; b.yields = (b.yields + if threat { dt / 0.35 } else { -dt / 0.8 }).clamp(0.0, 1.0); }
        s.keep_apart(a, hero);
    }

    let why = |i: usize, police: &Police, save: &Save| if missions.busy() { Some("Missiya vaqtida savdo yo‘q") } else if jobs.on() { Some("Avval ishni tugating, keyin savdo") } else if police.stars > 0 || police.holds() { Some("Eshik ichidan qulflandi: ortingizda politsiya") } else if save.shops.shut(i) > 0.0 { Some("Yopiq. Sotuvchi hali o‘ziga kelgani yo‘q") } else { None };
    // a weapon that looks at the seller
    let gun = hand.armed && fighters.get(hero).is_ok_and(|f| f.arm().grip.is_some_and(|g| g.gun()) && !f.loading());
    let aims = s.people.get(hero).ok().and_then(|p| p.body.hold.as_ref().map(|h| h.aiming)).unwrap_or(false);
    if v.rob.is_none() && v.open.is_none() && gun && aims && alive && walks {
        let to = |a: &Actor| { let d = (a.at + DVec3::Y * 1.15).as_vec3() - hand.eye; let ahead = hand.ahead.normalize_or(Vec3::Z); d.dot(ahead) > 0.0 && (d - ahead * d.dot(ahead)).length() < 0.55 };
        if let Some((i, _)) = v.sellers.iter().find(|(i, a)| robbed(*i) && a.ok && a.alive && flat(a.at, at) < 11.0 && to(a)) {
            match why(*i, &police, &save) {
                Some(t) => if save.shops.shut(*i) == 0.0 { v.say = Some((t, 2.0)); },
                None => { v.rob = Some(Rob { i: *i, t: 0.0, done: None }); voice.say(&mut show, "Sotuvchi", ["Voy, otmang! Hozir, hozir... kassa qisilib qolgan!", "Aka, qo‘limda faqat cho‘mich! Mana, ko‘tardim!", "Bugun ham-a? Mayli, navbatga turing... hazillashdim!"][v.dice as usize / 7 % 3], 4.0); s.tune(Tune::Point); }
            }
        }
    }
    if let Some(r) = &mut v.rob {
        r.t += dt;
        let man = v.sellers.iter().find(|x| x.0 == r.i).map(|x| x.1.at);
        match (&mut r.done, man) {
            (_, None) => v.rob = None,
            (Some(t), _) => { *t += dt; if *t > 7.0 { v.rob = None; } }
            (None, Some(m)) => {
                let faces = { let d = (m + DVec3::Y * 1.15).as_vec3() - hand.eye; d.normalize_or_zero().dot(hand.ahead.normalize_or(Vec3::Z)) > 0.96 };
                if !gun || !aims || !faces || !alive || flat(m, at) > 13.0 { r.t -= dt * 2.5; } else { s.holding.show("Pulni kuting", (r.t / 3.2).min(1.0)); }
                if r.t < -0.6 { voice.say(&mut show, "Sotuvchi", "Hazil ekan-ku! Yuragim tovonimga tushdi...", 3.5); v.rob = None; }
                else if r.t > 3.2 {
                    let sum = 40_000 + (v.dice as u64 >> 8) % 111 * 1000;
                    save.rob(r.i, sum);
                    (show.money, show.plus) = (save.money, Some((sum, 4.0)));
                    s.tune(Tune::Cash);
                    voice.say(&mut show, "Sotuvchi", if sum > 110_000 { "Mana hammasi! Endi soliqqa nima deyman?" } else { "Bor-yo‘g‘i shu. Kechqurun kelsangiz, ko‘proq bo‘lardi..." }, 5.0);
                    police.crime(if sum > 100_000 { 3.0 } else { 2.0 }, if sum > 100_000 { 3 } else { 2 }, "Do‘kon tunaldi");
                    save.feats.robbed += 1;
                    info!("robbed {}: {sum}, {} stars", ALL[r.i].name, police.stars);
                    r.done = Some(0.0);
                }
            }
        }
    }

    // the door
    v.near = (0..ALL.len()).find(|i| { let [x, z] = ALL[*i].pad(); (x - at.x).hypot(z - at.z) < 1.35 }).filter(|_| walks && alive && v.open.is_none() && v.rob.is_none() && at.y.abs() < 2.0 && !s.cover.0 && !phone.is_open() && show.talk.is_none() && show.big.is_none() && !show.fade);
    if let Some(i) = v.near {
        let hint = match ALL[i].kind { Kind::Clothes => "E: kiyim tanlash", Kind::Barber => "E: sartaroshga o‘tirish", Kind::Food => "E: ovqat olish", Kind::Home if save.shops.owns(i) => "E: uyga kirish", Kind::Home => "E: uyni ko‘rish", Kind::Firm => "E: biznesni ko‘rish" };
        if let Some(me) = &mut s.me { me.hint = Some(v.say.map_or(hint, |t| t.0)); }
        let ask = s.keys.just_pressed(KeyCode::KeyE) || s.pads.iter().any(|g| g.just_pressed(GamepadButton::DPadRight)) || matches!(trial.what, Drill::Open | Drill::Buy) && trial.i == 0;
        if ask {
            s.keys.clear_just_pressed(KeyCode::KeyE);
            if let Some(t) = why(i, &police, &save) { v.say = Some((t, 3.5)); s.tune(Tune::No); } else {
                if hand.armed && let (Ok(mut f), Ok(mut p)) = (fighters.get_mut(hero), s.people.get_mut(hero)) { hand.away(&mut f, &mut p.body); hand.list = 0.0; }
                if trial.what == Drill::Open { trial.what = Drill::None; }
                let look = s.people.get(hero).map_or(0, |p| p.look);
                let to = { let [x, z] = ALL[i].pad(); s.ground(x, z) };
                if let Ok(mut p) = s.people.get_mut(hero) { p.body.stand(to, ALL[i].heading as f32); p.body.health = hearth; }
                v.open = Some(Open { i, desk: Desk::new(i, look, &save), turn: 0.0, sight: Vec2::new(0.95, 2.9), page: Page::Front, repeat: 0.0, sleep: None, drags: false });
                v.after.clear();
                s.tune(Tune::Tap);
                info!("at the door of {}", ALL[i].name);
            }
        }
    } else if let Some((t, _)) = v.say && let Some(me) = &mut s.me { me.hint = Some(t); }

    // a somsa on the way
    let fed = v.open.is_none() && s.keys.just_pressed(KeyCode::KeyG) && alive;
    if fed { munch(v, &mut save, &mut show, &mut voice, hearth); if v.eat.is_some() { s.tune(Tune::Tick); } }
    if let Some(e) = &mut v.eat {
        e.t += dt;
        let (t, good) = (e.t, e.good);
        if let Ok(mut p) = s.people.get_mut(hero) {
            let b = &mut p.body;
            let over = t > CHEW || !b.alive;
            b.reach = (!over && t > 0.25 && b.mode == Moving::Walk).then(|| mouth(b, t));
            if over { if b.alive { b.health = (b.health + good).min(100.0); } b.reach = None; v.eat = None; }
        }
    }

    // inside
    let mut leave = false;
    for a in std::mem::take(&mut v.after) {
        let Some(o) = &mut v.open else { break };
        match a {
            After::Stay => {}
            After::Leave => leave = true,
            After::Eat(i) => { v.eat = Some(Eat { t: 0.0, good: MENU[i].good }); o.desk.say(MENU[i].line); }
            After::Dressed | After::Bought => show.money = save.money,
            After::Sleep => o.sleep = Some(0.0),
            After::Car => { let ok = fetch(&mut s, &save, &garaged, o.i); if !ok { s.tune(Tune::No); } o.desk.say(if ok { "Mashina ko‘chada kutyapti. Kalitni yo‘qotmang" } else { "Mashinada kimdir o‘tiribdi, keltirib bo‘lmadi" }); }
        }
    }
    if let Some(o) = &mut v.open {
        let place: &Spot = &ALL[o.i];
        // the night goes by behind a dark screen
        if let Some(t) = &mut o.sleep {
            let was = *t;
            *t += dt;
            show.fade = *t < 1.5;
            if was < 0.8 && *t >= 0.8 {
                let alone = net.client.is_none();
                if alone { let h = (7.0 - day.hour).rem_euclid(24.0); day.pass(if h < 0.5 { 24.0 } else { h }); }
                if let Ok(mut p) = s.people.get_mut(hero) { p.body.health = 100.0; }
                fetch(&mut s, &save, &garaged, o.i);
                save.write();
                info!("slept at {}", place.name);
                o.desk.say(if alone { "Xayrli tong! O‘yin saqlandi, mashina eshik oldida" } else { "Mizg‘ib oldingiz. Do‘stlar bilan o‘yinda tong hammaga birga otadi" });
            }
            if *t > 1.9 { o.sleep = None; }
        }
        let health = s.people.get(hero).map_or(100.0, |p| p.body.health);
        if o.desk.health != health as u32 { o.desk.health = health as u32; if place.kind == Kind::Food { o.desk.fresh = true; } }
        // the player looks at the camera, and the camera at what is chosen
        let to = match o.desk.page { Page::Shelf(l) => { use keep::Slot::*; match l { Hat | Glasses | Hair | Beard => Vec2::new(1.62, 1.15), Shoes => Vec2::new(0.35, 1.7), Shirt => Vec2::new(1.25, 1.9), _ => Vec2::new(0.95, 2.9) } } _ => Vec2::new(0.98, 2.9) };
        o.sight += (to - o.sight) * (1.0 - (-dt * 5.0).exp());
        if o.page != o.desk.page { o.page = o.desk.page; o.turn = if o.page == Page::Shelf(keep::Slot::Bag) { 2.6 } else { 0.0 }; }
        let face = place.heading as f32 + o.turn;
        if let Ok(mut p) = s.people.get_mut(hero) { let eyes = p.body.place + (Quat::from_rotation_y(face) * Vec3::new(0.0, 1.62, 3.0)).as_dvec3(); (p.want.go, p.want.face, p.want.look_at) = (Vec2::ZERO, Some(face), Some(eyes)); }
        let [x, z] = place.pad();
        let y = s.town.city.height_at(x, z, 0.5) as f32;
        let ahead = Quat::from_rotation_y(place.heading as f32);
        let (up, far) = (o.sight.x, o.sight.y);
        let middle = Vec3::new(x as f32, y, z as f32) + ahead * Vec3::new(far * -0.21, 0.0, 0.0); // to the left of the player as the camera sees it, where the panel is
        s.chase.scene = Some(Transform::from_translation(middle + ahead * Vec3::new(0.0, up + far * 0.1, far)).looking_at(middle + Vec3::Y * up, Vec3::Y));
        // nobody walks through the picture
        for (p, mut w) in &mut s.crowd { let to = if (p.body.place.x - x).hypot(p.body.place.z - z) < 4.2 { Visibility::Hidden } else { Visibility::Inherited }; w.set_if_neq(to); }
        v.hidden = true;
        if leave {
            s.chase.scene = None;
            s.chase.behind(place.heading as f32);
            show.fade = false;
            v.open = None;
        }
    }
    if v.open.is_none() && v.hidden {
        v.hidden = false;
        for (_, mut w) in &mut s.crowd { w.set_if_neq(Visibility::Inherited); }
        s.chase.scene = None;
    }
}

/// The own car stands in the street before the home, if nobody sits in it
fn fetch(s: &mut Stage, save: &Save, garaged: &Garaged, i: usize) -> bool {
    let Some(own) = s.me.as_ref().map(|m| m.own) else { return false };
    if s.rides.get(own).is_ok_and(|r| r.1.people.iter().any(Option::is_some)) { return false; }
    let [x, z] = ALL[i].pad();
    let Some(to) = s.town.city.place_on_road(x, z) else { return false };
    s.commands.entity(own).try_despawn();
    let e = car::put_own(&mut s.commands, &s.town, &mut s.numbers, &garaged.own(save), to).0;
    if let Some(me) = &mut s.me { me.own = e; }
    true
}

// ---------- eating

const CHEW: f32 = 2.6;
fn munch(v: &mut Shops, save: &mut Save, show: &mut Show, voice: &mut Voice, health: f32) {
    if v.eat.is_some() { return; }
    if save.shops.snacks == 0 { voice.tip(show, "Xaltada yeydigan narsa yo‘q. Oshxonada yo‘lga somsa olish mumkin", 3.0); return; }
    if health >= 99.5 { voice.tip(show, "Qorin to‘q, somsa tursin", 2.5); return; }
    save.shops.snacks -= 1;
    save.feats.eaten += 1;
    save.write();
    v.eat = Some(Eat { t: 0.0, good: SNACK });
    voice.tip(show, &format!("Somsa yeyildi, xaltada yana {} ta", save.shops.snacks), 3.0);
}
/// The hand goes to the mouth and a little away again, three times
fn mouth(b: &crate::people::body::Body, t: f32) -> DVec3 {
    let up = ((t - 0.25) / 0.5).clamp(0.0, 1.0) * ((CHEW - t) / 0.35).clamp(0.0, 1.0);
    let bite = ((t - 0.75) * 5.5).sin().max(0.0) * 0.05;
    let head = b.shape.p[bone::HEAD];
    let to = head + Vec3::new(-0.05, 0.0 - (1.0 - up) * 0.45, 0.21 + (1.0 - up) * 0.08 - bite);
    b.root.0 + (b.root.1 * to).as_dvec3()
}
#[derive(Component)]
struct Bite;
fn bite(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut store: ResMut<Assets<Solid>>) {
    let crust = store.add(solid(StandardMaterial { base_color: Color::srgb(0.72, 0.4, 0.13), perceptual_roughness: 0.55, ..default() }));
    commands.spawn((Bite, Mesh3d(meshes.add(Cone { radius: 0.055, height: 0.055 }.mesh().resolution(3))), MeshMaterial3d(crust), Transform::default(), Visibility::Hidden));
}
fn in_hand(shops: Res<Shops>, me: Option<Res<Me>>, people: Query<&Person>, mut bite: Query<(&mut Transform, &mut Visibility), With<Bite>>) {
    let Ok((mut t, mut seen)) = bite.single_mut() else { return };
    let b = shops.eat.as_ref().filter(|e| e.t > 0.25 && e.t < CHEW - 0.2).and_then(|_| me.and_then(|m| people.get(m.hero).ok())).map(|p| &p.body).filter(|b| b.mode == Moving::Walk);
    seen.set_if_neq(if b.is_some() { Visibility::Visible } else { Visibility::Hidden });
    let (Some(b), Some(e)) = (b, &shops.eat) else { return };
    let (at, turn) = b.root;
    let p = |k: usize| at.as_vec3() + turn * b.shape.p[bone::side(k, 1)];
    let (wrist, knuckle) = (p(bone::HAND), p(bone::MIDDLE));
    *t = Transform::from_translation(knuckle + (knuckle - wrist).normalize_or(Vec3::Y) * 0.045).with_rotation(turn).with_scale(Vec3::splat(1.0 - 0.55 * (e.t / CHEW)));
}

// ---------- the telephone

const FIRMS: &str = "biznes";
const BAG: &str = "xalta";
fn tiles(mut phone: ResMut<Phone>) {
    phone.add(Tile { id: FIRMS, name: "Biznes", colour: 0x7a5cb8, lines: &[&[[5.0, 28.0], [5.0, 12.0], [29.0, 12.0], [29.0, 28.0], [5.0, 28.0]], &[[12.0, 12.0], [12.0, 7.0], [22.0, 7.0], [22.0, 12.0]], &[[5.0, 19.0], [29.0, 19.0]]], rounds: &[] });
    phone.add(Tile { id: BAG, name: "Xalta", colour: 0xc07a2c, lines: &[&[[17.0, 6.0], [30.0, 27.0], [4.0, 27.0], [17.0, 6.0]], &[[13.0, 21.0], [15.0, 18.0]], &[[19.0, 22.0], [21.0, 19.0]]], rounds: &[] });
}
fn business(mut phone: ResMut<Phone>, mut save: ResMut<Save>, mut show: ResMut<Show>, mut chimes: ResMut<crate::missions::chime::Chimes>, mut told: Local<f32>, time: Res<Time>) {
    *told -= time.delta_secs();
    if *told <= 0.0 { *told = 5.0; let n = save.shops.firms.iter().filter(|f| (f.n as usize) < TRADES.len() && f.till >= keep::full(f.n as usize) * 0.99).count(); phone.badge(FIRMS, n); }
    if !phone.shows(FIRMS) { return; }
    let mine: Vec<usize> = (0..TRADES.len()).filter(|n| save.shops.firms.iter().any(|f| f.n as usize == *n)).collect();
    if let Some(k) = phone.picked(FIRMS) && !mine.is_empty() {
        let sum: u64 = if k == 0 { mine.iter().map(|n| save.collect(*n)).sum() } else { mine.get(k - 1).map_or(0, |n| save.collect(*n)) };
        if sum > 0 { (show.money, show.plus) = (save.money, Some((sum, 3.0))); chimes.0.push(Tune::Cash); phone.say(format!("Olindi: {}", som(sum))); } else { chimes.0.push(Tune::No); phone.say("Kassa hozircha bo‘sh"); }
        *told = 0.0;
    } else if !phone.asks(FIRMS) { return; }
    let mut rows = Vec::new();
    if mine.is_empty() { for (n, t) in TRADES.iter().enumerate() { let s = ALL.iter().find(|s| s.kind == Kind::Firm && s.n == n).unwrap(); rows.push(Line::new(t.what).small(format!("«{}», xaritada bor", s.name)).right(som(t.price)).off()); } }
    else {
        rows.push(Line::new("Hammasini olish").right(som(mine.iter().map(|n| save.shops.till(*n)).sum())));
        for n in &mine { rows.push(Line::new(TRADES[*n].what).small(format!("{} / daqiqa", som((keep::income(*n) * 60.0).round() as u64))).right(som(save.shops.till(*n)))); }
    }
    phone.page(Sheet { title: "Biznes".into(), note: if mine.is_empty() { "Hali biznesingiz yo‘q. Eshigiga borib sotib olasiz.".into() } else { "Kassalar o‘yin vaqti bilan to‘ladi".into() }, rows });
}
fn bag(mut phone: ResMut<Phone>, mut shops: ResMut<Shops>, mut save: ResMut<Save>, mut show: ResMut<Show>, mut voice: ResMut<Voice>, me: Option<Res<Me>>, people: Query<&Person>) {
    if !phone.shows(BAG) { return; }
    if phone.picked(BAG) == Some(0) && let Some(p) = me.and_then(|m| people.get(m.hero).ok()) { phone.close(); munch(&mut shops, &mut save, &mut show, &mut voice, p.body.health); return; }
    if !phone.asks(BAG) { return; }
    let n = save.shops.snacks;
    let row = Line::new(if n > 0 { "Somsa yeyish" } else { "Bo‘sh. Faqat ushoq qolgan" }).small(format!("+{SNACK:.0} salomatlik")).right(format!("{n} ta"));
    phone.page(Sheet { title: "Xalta".into(), note: "G tugmasi ham shu ishni qiladi".into(), rows: vec![if n > 0 { row } else { row.off() }] });
}
