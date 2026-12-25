//! The big map of the city (M): streets, names, places and people, the way there, and a mark that the player puts on it.
//! `data.rs` opens the file, `sheet.rs` draws it on the graphics card, `names.rs` finds room for names, `page.rs` writes them, `icons.rs` are the symbols.
//! Whoever has something to show spawns a `Pin`, or a `missions::marks::Mark` that is seen on the small map.

mod data;
pub mod icons;
mod names;
mod page;
mod sheet;

use crate::car::{Paused, Ride};
use crate::city::{Loading, Town};
use crate::day::Day;
use crate::lan::{Guest, Net};
use crate::metro::Chart;
use crate::missions::{Missions, chime::{Chimes, Tune}, hud::Show, marks::{AMBER, Mark}, metres};
use crate::people::{People, Person, hero::Me};
use crate::tuning::{Doors, Visit, places};
use crate::ui::{Cover, Mode};
use crate::view::{Bench, ScreenMaterial};
use crate::way::Way;
use bevy::ecs::system::SystemParam;
use bevy::input::{InputSystems, mouse::AccumulatedMouseScroll};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use bevy::window::PrimaryWindow;
use data::{Lines, Opened, Street, WAY};
use icons::Icon;
use names::{Put, Sight, Spot};
use page::{Knob, Page, Panel, Row, Say};
use sheet::{Drawn, Sheet, SheetMaterial};
use std::sync::Arc;

/// A symbol on the big map, for any other part of the game: put it on an entity, and it is there as long as the entity is.
/// It stays at `at` (x and z), or goes with the `Transform` of its entity. `colour` like 0x3f6fe0; `icon.colour()` is the usual one.
#[derive(Component, Clone, Debug)]
pub struct Pin { pub name: String, pub icon: Icon, pub colour: u32, pub at: Option<Vec2> }

/// For trying the game out: middle and zoom of the map it begins with, and a mark
#[derive(Resource, Default)]
pub struct Trial { pub view: Option<[f32; 3]>, pub mark: Option<[f64; 2]> }

#[derive(Resource, Default)]
pub struct Atlas {
    pub open: bool, /// set to true from outside: opens as soon as that is possible
    pub wish: bool,
    /// middle in metres, points of the interface for a metre, where the zoom goes to
    mid: Vec2, s: f32, to: f32, /// this place of the city stays under this point of the screen while the zoom changes
    hold: Option<(Vec2, Vec2)>, /// the button is down since here, and whether the map was moved with it
    grip: Option<(Vec2, bool)>, mouse: Option<Vec2>, moved: bool,
    spots: Vec<Spot>, /// these go with somebody
    follow: Vec<Entity>, put: Put, placed: Option<Sight>, fresh: bool, wait: f32, near: Option<usize>,
    /// name of the marked place, and the closest point of a street
    name: String, end: Option<[f64; 2]>, flag: Option<([f64; 2], Entity)>, ways: Vec<(u8, Option<[f64; 2]>)>, text: [String; 3],
}

#[derive(Resource)]
struct Names { streets: Vec<Street>, places: Vec<data::Known> }
#[derive(Resource)]
struct Opening(Task<Opened>);

const NEAR: f32 = 4.0;
/// The mark is reached
const THERE: f64 = 15.0;

pub struct AtlasPlugin;
impl Plugin for AtlasPlugin {
    fn build(&self, app: &mut App) {
        sheet::plugin(app);
        app.init_resource::<Atlas>().init_resource::<Trial>()
            .add_systems(Startup, (|mut commands: Commands| commands.insert_resource(Opening(AsyncComputeTaskPool::get().spawn(async { data::open() }))), page::setup))
            .add_systems(PreUpdate, (hands.after(InputSystems).before(Doors), cover.after(Doors)).run_if(resource_exists::<Sheet>))
            .add_systems(Update, spread.run_if(resource_exists::<Opening>).run_if(resource_exists::<Town>))
            .add_systems(Update, (flag, (shown, gather, ways, draw).chain()).after(People::After).run_if(resource_exists::<Sheet>));
    }
}

fn spread(mut commands: Commands, mut o: ResMut<Opening>, town: Res<Town>, mut meshes: ResMut<Assets<Mesh>>, mut store: ResMut<Assets<SheetMaterial>>) {
    let Some(mut o) = block_on(poll_once(&mut o.0)) else { return };
    commands.insert_resource(Names { streets: std::mem::take(&mut o.streets), places: std::mem::take(&mut o.places) });
    sheet::spread(&mut commands, &mut meshes, &mut store, o, &town.metro);
    commands.remove_resource::<Opening>();
}

/// What the keys and the mouse do. It comes before everything else that listens to keys, and leaves nothing for the game while the map is open
#[derive(SystemParam)]
struct Hands<'w, 's> { keys: ResMut<'w, ButtonInput<KeyCode>>, mouse: ResMut<'w, ButtonInput<MouseButton>>, wheel: ResMut<'w, AccumulatedMouseScroll>, pads: Query<'w, 's, &'static Gamepad>, window: Query<'w, 's, &'static Window, With<PrimaryWindow>>, scale: Res<'w, UiScale> }

fn hands(mut h: Hands, clock: Res<Time<Real>>, mut time: ResMut<Time<Virtual>>, mode: Res<State<Mode>>, (paused, cover, visit, show, bench, loading, net): (Res<Paused>, Res<Cover>, Res<Visit>, Res<Show>, Res<Bench>, Res<Loading>, Res<Net>), (me, town, missions): (Option<Res<Me>>, Res<Town>, Option<Res<Missions>>), people: Query<&Person>,
    mut a: ResMut<Atlas>, mut trial: ResMut<Trial>, mut chart: ResMut<Chart>, mut way: ResMut<Way>, mut chimes: ResMut<Chimes>, panels: Query<(&ComputedNode, &UiGlobalTransform), With<Panel>>, mut knobs: Query<(&Knob, &ComputedNode, &UiGlobalTransform, &mut BackgroundColor)>) {
    let a = &mut *a;
    let hero = me.and_then(|m| people.get(m.hero).ok()).map(|p| &p.body);
    let playing = *mode.get() == Mode::Playing;
    if !playing { (way.mark, a.wish) = (None, false); }
    let able = playing && !paused.0 && !bench.on && loading.done() && hero.is_some_and(|b| b.alive) && visit.shut();
    let pad = |b: GamepadButton| h.pads.iter().any(|g| g.just_pressed(b));
    let shut = |a: &mut Atlas, time: &mut Time<Virtual>| { a.open = false; a.grip = None; time.unpause(); };
    if !a.open {
        let tab = chart.open && h.keys.just_pressed(KeyCode::Tab);
        let ask = std::mem::take(&mut a.wish) || tab || !chart.open && h.keys.just_pressed(KeyCode::KeyM) || trial.view.is_some();
        if !ask || !able || cover.0 || show.talk.is_some() || show.fade || missions.is_none() { return; }
        let b = hero.unwrap();
        chart.open = false;
        (a.open, a.mid, a.hold, a.placed, a.fresh, a.wait, a.moved) = (true, b.place.as_vec3().xz(), None, None, true, 0.0, false);
        if a.s == 0.0 { a.s = 0.9; }
        a.to = a.s;
        if let Some(m) = trial.mark.take() { mark(a, &mut way, missions.as_ref().unwrap(), Vec2::new(m[0] as f32, m[1] as f32), String::new()); }
        if let Some([x, z, s]) = trial.view.take() { (a.mid, a.s, a.to) = (Vec2::new(x, z), s, s); }
        if net.client.is_none() { time.pause(); }
        chimes.0.push(Tune::Tap);
        h.keys.clear_just_pressed(KeyCode::KeyM);
        h.keys.clear_just_pressed(KeyCode::Tab);
    }
    if !able { shut(a, &mut time); return; }
    let Ok(w) = h.window.single() else { return };
    let (k, size) = (h.scale.0, Vec2::new(w.width(), w.height()) / h.scale.0);
    let dt = clock.delta_secs().min(0.1);
    let press = |k: KeyCode| h.keys.just_pressed(k);
    let point = w.physical_cursor_position();
    let mouse = w.cursor_position().map(|p| p / k - size / 2.0);
    let over = point.is_some_and(|p| panels.iter().any(|(n, t)| n.contains_point(*t, p)));
    let click = h.mouse.just_pressed(MouseButton::Left);
    let (mut close, mut metro) = (press(KeyCode::KeyM) || press(KeyCode::Escape) || pad(GamepadButton::East), press(KeyCode::Tab) || pad(GamepadButton::North));
    for (knob, n, t, mut back) in &mut knobs { let on = point.is_some_and(|p| n.contains_point(*t, p)); page::hover(&mut back, on); if on && click { match knob { Knob::Close => close = true, Knob::Metro => metro = true } } }

    // the zoom goes towards what is under the mouse
    let least = (size / (Vec2::new((town.city.high[0] - town.city.low[0]) as f32, (town.city.high[1] - town.city.low[1]) as f32) + 80.0)).min_element().min(0.3);
    let mut by = if over { 0.0 } else { h.wheel.delta.y.clamp(-1.0, 1.0) };
    let mut slow = 0.0;
    for g in &h.pads { slow += g.get(GamepadButton::RightTrigger2).unwrap_or(0.0) - g.get(GamepadButton::LeftTrigger2).unwrap_or(0.0); }
    for (key, v) in [(KeyCode::Equal, 1.0), (KeyCode::NumpadAdd, 1.0), (KeyCode::Minus, -1.0), (KeyCode::NumpadSubtract, -1.0)] { if h.keys.pressed(key) { slow += v; } }
    by += slow * dt * 7.0;
    if by != 0.0 {
        a.to = (a.to * 1.25f32.powf(by)).clamp(least, NEAR);
        let p = if slow != 0.0 { Vec2::ZERO } else { mouse.unwrap_or_default() };
        a.hold = Some((p, a.mid + p / a.s));
    }
    a.to = a.to.max(least);
    if a.s != a.to {
        a.s *= (a.to / a.s).powf(1.0 - (-dt * 14.0).exp());
        if (a.s / a.to - 1.0).abs() < 0.002 { a.s = a.to; }
        if let Some((p, w)) = a.hold { a.mid = w - p / a.s; }
    } else { a.hold = None; }

    // moving: keys, stick, the edges, and the map itself with the button down
    let on = |x: KeyCode, y: KeyCode| (h.keys.pressed(x) || h.keys.pressed(y)) as i8 as f32;
    let mut go = Vec2::new(on(KeyCode::KeyD, KeyCode::ArrowRight) - on(KeyCode::KeyA, KeyCode::ArrowLeft), on(KeyCode::KeyS, KeyCode::ArrowDown) - on(KeyCode::KeyW, KeyCode::ArrowUp));
    for g in &h.pads { let s = g.left_stick() + g.right_stick(); if s.length() > 0.15 { go += Vec2::new(s.x, -s.y); } }
    if a.mouse.is_some() && mouse != a.mouse { a.moved = true; }
    if let Some(m) = mouse && a.moved && w.focused && a.grip.is_none() && !over { let e = size / 2.0 - m.abs(); if e.x < 7.0 { go.x += m.x.signum(); } if e.y < 7.0 { go.y += m.y.signum(); } }
    let mut by = go.clamp_length_max(1.0) * dt * 900.0 * if h.keys.pressed(KeyCode::ShiftLeft) { 2.0 } else { 1.0 };
    if click && !over { a.grip = mouse.map(|m| (m, false)); }
    let mut put = press(KeyCode::Enter) || press(KeyCode::NumpadEnter);
    let mut middle = pad(GamepadButton::South);
    if let (Some((from, moving)), Some(m)) = (&mut a.grip, mouse) {
        if !*moving && from.distance(m) > 5.0 { *moving = true; }
        if *moving { by -= m - *from; *from = m; }
    }
    if !h.mouse.pressed(MouseButton::Left) && let Some((_, moving)) = a.grip.take() { put |= !moving; }
    let by = by / a.s;
    a.mid += by;
    if let Some((_, w)) = &mut a.hold { *w += by; }
    if press(KeyCode::Space) { a.mid = hero.unwrap().place.as_vec3().xz(); a.hold = None; }
    let edge = |v: [f64; 2]| Vec2::new(v[0] as f32, v[1] as f32);
    a.mid = a.mid.clamp(edge(town.city.low), edge(town.city.high));
    a.mouse = mouse;

    // what is under the mouse, and the mark
    let v = Sight { mid: a.mid, s: a.s, half: size / 2.0 };
    a.near = mouse.filter(|_| !over).and_then(|m| a.put.spots.iter().map(|p| (p.0, v.on(a.spots[p.0].at).distance(m))).filter(|p| p.1 < 13.0 && a.spots[p.0].icon != Icon::Me).min_by(|p, q| p.1.total_cmp(&q.1))).map(|p| p.0);
    middle &= !put;
    if let Some(m) = if middle { Some(Vec2::ZERO) } else { mouse.filter(|_| put && !over) } && let Some(missions) = &missions {
        let old = way.mark.map(|q| v.on(Vec2::new(q[0] as f32, q[1] as f32)).distance(m) < 15.0);
        let near = a.near.filter(|_| !middle);
        if old == Some(true) { way.mark = None; chimes.0.push(Tune::Tap); }
        else {
            let (at, name) = near.map_or_else(|| (a.mid + m / a.s, String::new()), |i| (a.spots[i].at, a.spots[i].name.clone()));
            mark(a, &mut way, missions, at.clamp(edge(town.city.low), edge(town.city.high)), name);
            chimes.0.push(Tune::Point);
        }
        a.fresh = true;
    }
    if h.mouse.just_pressed(MouseButton::Right) && way.mark.is_some() { way.mark = None; a.fresh = true; chimes.0.push(Tune::Tap); }
    if metro { chart.ask = true; }
    if close || metro { shut(a, &mut time); chimes.0.push(Tune::Tap); }
    // nothing of this reaches the game
    let pressed: Vec<KeyCode> = h.keys.get_just_pressed().copied().filter(|k| !matches!(k, KeyCode::F11 | KeyCode::F3)).collect();
    for k in pressed { h.keys.clear_just_pressed(k); }
    h.mouse.clear();
    h.wheel.delta = Vec2::ZERO;
}

/// Puts the player's mark somewhere
pub fn mark(a: &mut Atlas, way: &mut Way, missions: &Missions, at: Vec2, name: String) {
    let at = at.as_dvec2().to_array();
    (way.mark, a.name) = (Some(at), name);
    a.end = missions.nav().snap(at[0], at[1], 2, None).map(|s| [s.x, s.z]).filter(|e| (e[0] - at[0]).hypot(e[1] - at[1]) < 60.0);
}

/// The signs of the street are hidden and the player stands still, as in the garage
fn cover(a: Res<Atlas>, mut cover: ResMut<Cover>, me: Option<ResMut<Me>>, mut was: Local<bool>) {
    if !a.open && !*was { return; }
    *was = a.open;
    if cover.0 != a.open { cover.0 = a.open; }
    if let Some(mut me) = me && me.hold != a.open { me.hold = a.open; }
}

/// The mark stands in the city as a tall light, until the player is there
fn flag(mut commands: Commands, mut a: ResMut<Atlas>, mut way: ResMut<Way>, me: Option<Res<Me>>, people: Query<&Person>, mut chimes: ResMut<Chimes>) {
    if way.mark.is_none() && a.flag.is_none() { return; }
    if let (Some(m), Some(p)) = (way.mark, me.and_then(|m| people.get(m.hero).ok()).map(|p| p.body.place)) && !a.open && p.y > -1.0 {
        let d = |q: [f64; 2]| (q[0] - p.x).hypot(q[1] - p.z);
        if d(m).min(a.end.map_or(f64::MAX, d)) < THERE { way.mark = None; chimes.0.push(Tune::Point); }
    }
    if a.flag.map(|f| f.0) == way.mark { return; }
    if let Some((_, e)) = a.flag.take() { commands.entity(e).try_despawn(); }
    if let Some(m) = way.mark { a.flag = Some((m, commands.spawn((Mark::ring(Vec2::new(m[0] as f32, m[1] as f32), 1.1, 60.0, Icon::Mark.colour()), Transform::from_xyz(m[0] as f32, 0.0, m[1] as f32), Visibility::default())).id())); }
}

/// The picture of the city rests while the map lies over it
fn shown(mut commands: Commands, a: Res<Atlas>, mode: Res<State<Mode>>, page: Res<Page>, mut nodes: Query<&mut Node>, mut drawn: Query<&mut Visibility, With<Drawn>>, screen: Query<Entity, With<MaterialNode<ScreenMaterial>>>, mut far: Query<&mut Camera, With<Camera3d>>, mut flat: Query<&mut Camera, (With<Camera2d>, Without<Camera3d>)>, mut was: Local<Option<(bool, bool)>>) {
    // behind the loading screen the sheet is drawn, too, so that its shaders are ready
    let now = (a.open, a.open || *mode.get() == Mode::Loading);
    if *was == Some(now) { return; }
    if was.map(|w| w.0) != Some(now.0) {
        page.open(a.open, &mut nodes);
        for e in &screen { commands.entity(e).insert(if a.open { Visibility::Hidden } else { Visibility::Inherited }); }
        for mut c in &mut far { c.is_active = !a.open; }
        for mut c in &mut flat { c.clear_color = if a.open { ClearColorConfig::Custom(Color::srgb_u8(0x0d, 0x11, 0x17)) } else { ClearColorConfig::Default }; }
    }
    for mut v in &mut drawn { *v = if now.1 { Visibility::Inherited } else { Visibility::Hidden }; }
    *was = Some(now);
}

/// Everything that has a symbol. While others play along the world goes on, so that this is looked at again every second
fn gather(clock: Res<Time<Real>>, mut a: ResMut<Atlas>, me: Option<Res<Me>>, (town, names, missions, way, games): (Res<Town>, Res<Names>, Option<Res<Missions>>, Res<Way>, Res<crate::games::Games>), people: Query<&Person>, rides: Query<&Ride>, guests: Query<(Entity, &Guest, &Person)>, pins: Query<(Entity, &Pin, Option<&GlobalTransform>)>, marks: Query<(Entity, &Mark)>) {
    let (Some(me), Some(missions), true) = (me, missions, a.open) else { return };
    let a = &mut *a;
    a.wait -= clock.delta_secs();
    let flat = |p: bevy::math::DVec3| p.as_vec3().xz();
    if a.fresh || a.wait <= 0.0 {
        (a.wait, a.fresh, a.placed) = (1.0, false, None);
        let mut all: Vec<Spot> = Vec::with_capacity(a.spots.len() + 8);
        a.follow.clear();
        let mut put = |at: Vec2, name: &str, icon: Icon, colour: u32| all.push(Spot { at, name: name.into(), icon, colour });
        // first those that go with somebody, in the order of `follow`
        put(Vec2::ZERO, "", Icon::Me, Icon::Me.colour());
        a.follow.push(me.hero);
        if me.rides != Some(me.own) && rides.contains(me.own) { put(Vec2::ZERO, "", Icon::Car, Icon::Car.colour()); a.follow.push(me.own); }
        for (e, g, _) in &guests { if !g.name.is_empty() && games.seen(g.key.owner) { put(Vec2::ZERO, &g.name, Icon::Friend, Icon::Friend.colour()); a.follow.push(e); } }
        for (e, p, t) in &pins { if p.at.is_none() && t.is_some() { put(Vec2::ZERO, &p.name, p.icon, p.colour); a.follow.push(e); } }
        for (_, p, _) in &pins { if let Some(at) = p.at { put(at, &p.name, p.icon, p.colour); } }
        let v2 = |p: [f64; 2]| Vec2::new(p[0] as f32, p[1] as f32);
        let mut taken = Vec::new();
        if let Some(m) = way.mark { put(v2(m), &a.name, Icon::Mark, Icon::Mark.colour()); taken.push(v2(m)); }
        if let Some(j) = way.job { put(v2(j), "", Icon::Job, Icon::Job.colour()); taken.push(v2(j)); }
        if missions.on() && let Some(g) = missions.goal() { put(v2(g), "", Icon::Goal, Icon::Goal.colour()); taken.push(v2(g)); }
        for (m, at) in missions.waiting_at() { put(flat(at), &format!("{}: {}", m.giver, m.title), Icon::Giver, Icon::Giver.colour()); taken.push(flat(at)); }
        for (_, m) in &marks { if m.blip && taken.iter().all(|t| t.distance(m.at) > 14.0) { put(m.at, "", if m.colour == AMBER { Icon::Goal } else { Icon::Star }, m.colour); } }
        for p in places::ALL.iter().filter(|p| p.inside(&town.city)) { put(v2([p.x, p.z]), &format!("{} garaji", p.name), Icon::Garage, Icon::Garage.colour()); }
        for s in town.metro.stations.iter().filter(|s| s.open) {
            put(v2([s.x, s.z]), &s.name, Icon::Metro, u32::from_be_bytes({ let [r, g, b] = town.metro.lines[s.line].colour; [0, r, g, b] }));
            for q in &s.exits { put(v2(q.top), "", Icon::Stairs, Icon::Stairs.colour()); }
        }
        for k in &names.places { put(k.at, &k.name, k.icon, k.icon.colour()); }
        a.spots = all;
    }
    for (s, e) in a.spots.iter_mut().zip(&a.follow) {
        if let Ok(p) = people.get(*e) { s.at = flat(p.body.place); } else if let Ok(r) = rides.get(*e) { s.at = flat(r.vehicle.place); } else if let Ok((_, _, Some(t))) = pins.get(*e) { s.at = t.translation().xz(); }
    }
}

/// The ways to the mark, to the job and to where the mission goes
fn ways(mut commands: Commands, clock: Res<Time<Real>>, mut a: ResMut<Atlas>, sheet: Res<Sheet>, mut meshes: ResMut<Assets<Mesh>>, missions: Option<Res<Missions>>, way: Res<Way>, (me, people, rides): (Option<Res<Me>>, Query<&Person>, Query<&Ride>), mut was: Local<(Vec2, f32)>) {
    let (Some(me), Some(missions), true) = (me, missions, a.open) else { return };
    let a = &mut *a;
    let Ok(at) = people.get(me.hero).map(|p| p.body.place) else { return };
    let (here, now) = (at.as_vec3().xz(), clock.elapsed_secs());
    let want = [(WAY + 1, missions.goal().filter(|_| missions.on() || way.wish().is_none())), (WAY + 2, way.job), (WAY, way.mark)];
    if a.ways == want && (was.0.distance(here) < 8.0 || now - was.1 < 2.0) { return; }
    a.ways = want.to_vec();
    *was = (here, now);
    let heading = me.rides.and_then(|e| rides.get(e).ok()).map(|r| r.vehicle.heading as f64);
    let mut l = Lines::default();
    for (i, (c, to)) in want.into_iter().enumerate() {
        a.text[i].clear();
        let Some(to) = to else { continue };
        let Some(r) = Arc::clone(missions.nav()).route([at.x, at.z], heading, to, 2) else { continue };
        let end = Vec2::new(to[0] as f32, to[1] as f32);
        // on foot nobody goes round three corners because the street is one-way
        let far = here.distance(end);
        if me.rides.is_none() && far < 400.0 && r.length() as f32 > far * 2.5 { l.put(if c == WAY { WAY - 1 } else { c }, 0, here, end); a.text[i] = format!("{}, piyoda", metres(far as f64)); continue; }
        let p: Vec<Vec2> = r.points.iter().map(|p| Vec2::new(p[0] as f32, p[1] as f32)).collect();
        l.all(c, 0, &p);
        if c == WAY && let Some(e) = p.last() && e.distance(end) > 8.0 { l.put(WAY - 1, 0, *e, end); }
        a.text[i] = format!("{}, mashinada {:.0} daqiqa", metres(r.length()), (r.seconds / 60.0).ceil().max(1.0));
    }
    sheet.ways(&mut commands, &mut meshes, l);
}

fn draw(mut a: ResMut<Atlas>, (names, sheet, town, day, show, way, scale): (Res<Names>, Res<Sheet>, Res<Town>, Res<Day>, Res<Show>, Res<Way>, Res<UiScale>), mut page: ResMut<Page>, mut store: ResMut<Assets<SheetMaterial>>, mut images: ResMut<Assets<Image>>, window: Query<&Window, With<PrimaryWindow>>, me: Option<Res<Me>>, people: Query<&Person>, rides: Query<&Ride>,
    mut bits: page::Bits, mut texts: page::Texts, mut pictures: page::Images, mut rows: Query<(&Row, &mut Node), Without<Say>>, mut says: Query<(&Say, &mut Text, &mut Node), Without<page::Bit>>, mut was: Local<Option<(Vec2, f32, Vec2, f32)>>) {
    let (Ok(w), Some(me), true) = (window.single(), me, a.open) else { *was = None; return };
    let a = &mut *a;
    let k = scale.0;
    let size = Vec2::new(w.width(), w.height());
    let v = Sight { mid: a.mid, s: a.s, half: size / k * 0.62 };
    let now = Some((a.mid, a.s, size, k));
    if *was != now { *was = now; sheet.show(&mut store, a.mid, a.s, k, size); }
    page.sharpen(k, &mut images, &mut pictures);
    let old = a.placed.is_none_or(|p| (p.mid - v.mid).abs().cmpgt(p.half / p.s * 0.16).any() || !(0.93..1.075).contains(&(p.s / v.s)) || p.s != v.s && a.s == a.to || p.half != v.half);
    if old {
        a.put = names::place(v, &a.spots, &names.streets, &a.put);
        a.placed = Some(v);
        page.fill(&a.put, &a.spots, &names.streets, &mut bits, &mut texts, &mut pictures, &mut rows);
    }
    let Ok(b) = people.get(me.hero).map(|p| &p.body) else { return };
    let heading = me.rides.and_then(|e| rides.get(e).ok()).map_or(b.heading, |r| r.vehicle.heading);
    page.lay(&v, k, &a.put, &a.spots, std::f32::consts::PI - heading, &mut bits, &mut pictures);

    let street = |p: Vec2, most: f64| town.city.road_at(p.x as f64, p.y as f64, 0.0).filter(|r| r.1 < most).and_then(|r| town.names.get(usize::try_from(r.0.name).ok()?)).map_or_else(|| named(&names.streets, p, most as f32), |s| s.as_str());
    let here = b.place.as_vec3().xz();
    for (s, mut t, mut n) in &mut says {
        let to = match s {
            Say::Clock => format!("{}, {}", day.clock(), weather(&day)),
            Say::Street => match street(here, 25.0) { "" => String::new(), s => format!("Siz: {s}") },
            Say::Goal => match &show.goal { Some((title, text, _)) => { let far = if a.text[0].is_empty() { String::new() } else { format!(" ({})", a.text[0]) }; format!("{title}. {}{far}", text.replace("**", "")) } None => String::new() },
            Say::Job => if way.job.is_some() { format!("Ish: {}", a.text[1]) } else { String::new() },
            Say::Mark => match way.mark { Some(m) => { let m = Vec2::new(m[0] as f32, m[1] as f32); let name = if a.name.is_empty() { street(m, 40.0) } else { &a.name }; format!("Nuqta: {}{}{}", name, if name.is_empty() || a.text[2].is_empty() { "" } else { ", " }, a.text[2]) } None => String::new() },
            Say::Over => a.near.and_then(|i| a.spots.get(i)).map(|s| if s.name.is_empty() { s.icon.name().to_string() } else { format!("{} ({})", s.name, s.icon.name().to_lowercase()) }).unwrap_or_else(|| a.mouse.map_or(String::new(), |m| street(a.mid + m / a.s, (14.0 / a.s as f64).max(6.0)).to_string())),
        };
        let d = if to.is_empty() && *s != Say::Over { Display::None } else { Display::Flex };
        if n.display != d { n.display = d; }
        if t.0 != to { t.0 = to; }
    }
}

/// The street of the map at a point, also where the ground is not loaded
fn named(streets: &[data::Street], p: Vec2, most: f32) -> &str {
    let (mut best, mut low) = ("", most.min(40.0));
    for s in streets { for l in s.lines.iter().filter(|l| p.cmpgt(l.low - 40.0).all() && p.cmplt(l.high + 40.0).all()) { for w in l.p.windows(2) {
        let d = p.distance(w[0].lerp(w[1], ((p - w[0]).dot(w[1] - w[0]) / w[0].distance_squared(w[1]).max(1e-4)).clamp(0.0, 1.0)));
        if d < low { (best, low) = (&s.name, d); }
    } } }
    best
}

fn weather(d: &Day) -> &'static str { if d.rain > 0.55 { "jala" } else if d.rain > 0.08 { "yomg‘ir" } else if d.wet > 0.35 { "yomg‘ir tindi" } else if d.light.night > 0.5 { "tun, osmon ochiq" } else { "havo ochiq" } }
