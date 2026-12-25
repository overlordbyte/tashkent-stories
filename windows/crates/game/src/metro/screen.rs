//! What is written while somebody is in the metro: the strip with the station, and the plan of the lines, where a station can be picked and reached after a moment.

use super::{Aboard, Clock, HEAD, Here, sound::Noises, stage::Stage};
use crate::car::Paused;
use crate::city::{Loading, Town};
use crate::missions::hud::Show;
use crate::pak;
use crate::people::{Person, body::Mode as Body, hero::Me};
use crate::ui::{self, ACCENT, DIM, Mode, PANEL};
use crate::view::Chase;
use bevy::asset::RenderAssetUsages;
use bevy::math::DVec3;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::text::FontSource;
use bevy::window::PrimaryWindow;
use shared::metro::{Part, Place};

/// The plan of the lines is on the screen. `pick`: from here every station can be reached; otherwise it is only shown
#[derive(Resource, Default)]
pub struct Chart { pub open: bool, /// wished for from outside: the big map has a button for it
    pub ask: bool, pick: bool, chosen: usize, here: usize }

/// On the way to a picked station behind a dark screen
#[derive(Resource, Default)]
struct Trip(Option<(usize, f32, bool)>);

#[derive(Component, Clone, Copy, PartialEq)]
enum Word { Strip, Panel, Dot, Small, Big, Bar, Dark, DarkBig, DarkSmall, Chart, ChartTitle, ChartNote, Spot(usize), Close }

pub fn plugin(app: &mut App) {
    app.add_systems(PreUpdate, shut.after(bevy::input::InputSystems)).init_resource::<Chart>().init_resource::<Trip>().add_systems(Startup, setup.after(ui::setup))
        .add_systems(Update, (keys, trip, strip).chain().after(super::here).in_set(crate::people::People::After));
}

fn setup(mut commands: Commands, top: Res<ui::Top>, face: Res<ui::Face>, mut fonts: ResMut<Assets<Font>>, mut images: ResMut<Assets<Image>>) {
    let title = fonts.add(Font::from_bytes(include_bytes!("../../../../assets/Unbounded.ttf").to_vec()));
    let bold = fonts.add(Font::from_bytes(include_bytes!("../../../../assets/Oswald.ttf").to_vec()));
    let font = |h: &Handle<Font>, size: f32| TextFont { font: FontSource::Handle(h.clone()), font_size: FontSize::Px(size), ..default() };
    let golos = |size: f32| ui::font(&face, size);
    let plan = image::load_from_memory_with_format(&pak::read("metro/map.webp"), image::ImageFormat::WebP).expect("the plan of the metro").to_rgba8();
    let size = Extent3d { width: plan.width(), height: plan.height(), depth_or_array_layers: 1 };
    let plan = images.add(Image::new(size, TextureDimension::D2, plan.into_raw(), TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD));
    let full = || Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, row_gap: px(12), ..default() };
    commands.spawn((Word::Strip, ChildOf(top.strip), Visibility::Hidden, Node { display: Display::None, margin: UiRect::bottom(px(10)), ..default() })).with_children(|p| {
        p.spawn((Word::Panel, BackgroundColor(PANEL), Node { align_items: AlignItems::Center, column_gap: px(16), padding: UiRect::axes(px(22), px(11)), border_radius: BorderRadius::all(px(3)), overflow: Overflow::clip(), ..default() })).with_children(|p| {
            p.spawn((Word::Dot, BackgroundColor(Color::WHITE), Node { width: px(14), height: px(14), border_radius: BorderRadius::MAX, ..default() }));
            p.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|p| {
                p.spawn((Word::Small, Text::new(""), golos(17.0), TextColor(DIM)));
                p.spawn((Word::Big, Text::new(""), font(&bold, 25.0)));
            });
            p.spawn((Word::Bar, BackgroundColor(Color::WHITE), Node { position_type: PositionType::Absolute, left: px(0), bottom: px(0), height: px(3), width: percent(0), ..default() }));
        });
    });
    commands.spawn((Word::Chart, Visibility::Hidden, GlobalZIndex(20), BackgroundColor(Color::srgba(0.024, 0.031, 0.043, 0.94)), full())).with_children(|p| {
        p.spawn((Word::ChartTitle, Text::new(""), font(&title, 27.0)));
        p.spawn((Word::ChartNote, Text::new(""), golos(17.0), TextColor(DIM)));
        let [w, h] = HEAD.map.size;
        p.spawn((ImageNode::new(plan), Node { width: px(1160), height: px(1160.0 * h / w), ..default() })).with_children(|p| {
            for (i, [_, _, a, b, c, d]) in HEAD.map.spots.iter().enumerate() {
                let share = |v: f32, of: f32| percent(v / of * 100.0);
                p.spawn((Word::Spot(i), BackgroundColor(Color::NONE), BorderColor::all(Color::NONE), Node { position_type: PositionType::Absolute, left: share(a - 6.0, w), top: share(b - 4.0, h), width: share(c - a + 12.0, w), height: share(d - b + 8.0, h), border: UiRect::all(px(2)), border_radius: BorderRadius::all(px(4)), ..default() }));
            }
        });
        p.spawn((Word::Close, BackgroundColor(ACCENT), Node { padding: UiRect::axes(px(30), px(10)), border_radius: BorderRadius::all(px(3)), ..default() })).with_children(|p| { p.spawn((Text::new("Yopish"), golos(17.0), TextColor(Color::srgb(0.08, 0.086, 0.11)))); });
    });
    commands.spawn((Word::Dark, Visibility::Hidden, GlobalZIndex(21), BackgroundColor(Color::srgba(0.02, 0.027, 0.039, 0.0)), full())).with_children(|p| {
        p.spawn((Word::DarkBig, Text::new(""), font(&title, 52.0), TextColor(Color::WHITE)));
        p.spawn((Word::DarkSmall, Text::new(""), golos(17.0), TextColor(DIM)));
    });
}

/// The station where the player is: of the platform, or the one where their train stands or arrives next. True: they are past the gates
fn station(town: &Town, here: &Here) -> Option<(usize, bool)> {
    let m = &town.metro;
    match here.place? {
        Place::Car(l, t, _) => { let r = &m.trains[l][t].run; Some((m.lines[l].stations[r.station.unwrap_or(r.next)], true)) }
        Place::Floor(s, f, [_, z]) => { let s_ = &m.stations[s]; let p = s_.floors[f].part; Some((s, matches!(p, Part::Platform | Part::Stairs) || p == Part::Hall && z < s_.gate)) }
    }
}

/// Before the menu sees it: Escape closes the plan and does not open the menu
fn shut(mut chart: ResMut<Chart>, mut keys: ResMut<ButtonInput<KeyCode>>) { if chart.open && keys.clear_just_pressed(KeyCode::Escape) { chart.open = false; } }

fn keys((mut keys, pads, mouse, window): (ResMut<ButtonInput<KeyCode>>, Query<&Gamepad>, Res<ButtonInput<MouseButton>>, Query<&Window, With<PrimaryWindow>>), mode: Res<State<Mode>>, (paused, cover): (Res<Paused>, Res<ui::Cover>), town: Res<Town>, here: Res<Here>, me: Option<Res<Me>>, people: Query<&Person>, mut chart: ResMut<Chart>, mut trip: ResMut<Trip>,
    mut words: Query<(&Word, &ComputedNode, &UiGlobalTransform, &mut BackgroundColor, &mut BorderColor)>, mut texts: Query<(&Word, &mut Text)>, mut seen: Query<(&Word, &mut Visibility)>, mut was: Local<bool>, mut paid: Local<Option<bool>>, noises: Res<Noises>) {
    let hero = me.and_then(|m| people.get(m.hero).ok());
    let at = station(&town, &here);
    // the gates click once on the way in
    let now = at.map(|a| a.1);
    if now == Some(true) && *paid == Some(false) { noises.gate(); }
    *paid = now;
    let able = *mode.get() == Mode::Playing && !paused.0 && !cover.0 && trip.0.is_none() && hero.is_some_and(|p| p.body.alive);
    let pad = |b: GamepadButton| pads.iter().any(|g| g.just_pressed(b));
    let ask = keys.just_pressed(KeyCode::KeyE) || pad(GamepadButton::DPadRight);
    let (look, wish) = (keys.just_pressed(KeyCode::KeyM), std::mem::take(&mut chart.ask));
    let m = &town.metro;
    if !able { chart.open = false; } else if !chart.open {
        let pick = at.is_some_and(|a| a.1) && hero.is_some_and(|p| p.body.mode == Body::Walk);
        if ask && pick || wish {
            let p = hero.unwrap().body.place;
            let near = m.stations.iter().enumerate().filter(|s| s.1.open).flat_map(|(i, s)| s.exits.iter().map(move |q| (i, q.top))).min_by(|a, b| { let d = |q: [f64; 2]| (q[0] - p.x).hypot(q[1] - p.z); d(a.1).total_cmp(&d(b.1)) });
            let Some((close, top)) = near else { return };
            let i = at.map_or(close, |a| a.0);
            (chart.open, chart.pick, chart.chosen, chart.here) = (true, pick, i, i);
            let note = if pick { format!("Siz hozir: {}. Tanlash: sichqoncha yoki strelkalar va Enter. Yopish: E. Shahar xaritasi: Tab", m.stations[i].name) } else if at.is_some() { format!("Siz {} bekatidasiz. Bekat tanlash uchun turniketdan o‘ting. Shahar xaritasi: Tab", m.stations[i].name) } else {
                let (x, z) = (top[0] - p.x, top[1] - p.z);
                // z grows to the south
                let way = ["shimolda", "shimoli-sharqda", "sharqda", "janubi-sharqda", "janubda", "janubi-g‘arbda", "g‘arbda", "shimoli-g‘arbda"][((x.atan2(-z) / std::f64::consts::FRAC_PI_4).round() as i32).rem_euclid(8) as usize];
                format!("Eng yaqin kirish: {} bekati, {} m, {way}. Yopish: M. Shahar xaritasi: Tab", m.stations[i].name, (x.hypot(z) / 10.0).round() * 10.0)
            };
            for (w, mut t) in &mut texts { match w { Word::ChartTitle => t.0 = if pick { "Qaysi bekatga boramiz?".into() } else { "Toshkent metrosi".into() }, Word::ChartNote => t.0 = note.clone(), _ => {} } }
        }
    } else {
        let point = window.single().ok().and_then(Window::physical_cursor_position);
        let click = mouse.just_pressed(MouseButton::Left);
        let mut go = keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) || pad(GamepadButton::South);
        let mut close = keys.just_pressed(KeyCode::KeyE) || look || keys.just_pressed(KeyCode::Escape) || pad(GamepadButton::East);
        if let Some(p) = point && (mouse.is_changed() || click) { for (w, node, place, ..) in &words { if node.contains_point(*place, p) { match w { Word::Spot(i) => { chart.chosen = *i; go |= click; } Word::Close => close |= click, _ => {} } } } }
        let s = &m.stations[chart.chosen];
        let (up, down) = (keys.any_just_pressed([KeyCode::ArrowUp, KeyCode::KeyW]) || pad(GamepadButton::DPadUp), keys.any_just_pressed([KeyCode::ArrowDown, KeyCode::KeyS]) || pad(GamepadButton::DPadDown));
        let (left, right) = (keys.any_just_pressed([KeyCode::ArrowLeft, KeyCode::KeyA]) || pad(GamepadButton::DPadLeft), keys.any_just_pressed([KeyCode::ArrowRight, KeyCode::KeyD]) || pad(GamepadButton::DPadRight));
        if up || down { let l = &m.lines[s.line].stations; chart.chosen = l[(s.k + if down { 1 } else { l.len() - 1 }) % l.len()]; }
        else if left || right { let l = &m.lines[(s.line + if right { 1 } else { m.lines.len() - 1 }) % m.lines.len()].stations; chart.chosen = l[s.k.min(l.len() - 1)]; }
        if keys.just_pressed(KeyCode::Escape) { keys.clear_just_pressed(KeyCode::Escape); }
        if go && chart.pick && !close { trip.0 = Some((chart.chosen, 0.0, false)); }
        if close || go && chart.pick { chart.open = false; }
    }
    if *was != chart.open { *was = chart.open; for (w, mut v) in &mut seen { if *w == Word::Chart { *v = if chart.open { Visibility::Inherited } else { Visibility::Hidden }; } } }
    if chart.open { for (w, _, _, mut b, mut e) in &mut words { if let Word::Spot(i) = w {
        let (fill, edge) = if *i == chart.chosen && chart.pick { (ACCENT.with_alpha(0.28), ACCENT) } else if *i == chart.here { (ACCENT.with_alpha(0.2), Color::NONE) } else { (Color::NONE, Color::NONE) };
        if b.0 != fill { b.0 = fill; *e = BorderColor::all(edge); }
    } } }
}

/// The screen goes dark, and the player stands on the platform of the station they picked
fn trip(time: Res<Time<Real>>, town: Res<Town>, stage: Res<Stage>, clock: Res<Clock>, here: Res<Here>, me: Option<Res<Me>>, mut trip: ResMut<Trip>, mut aboard: ResMut<Aboard>, mut chase: ResMut<Chase>, mut people: Query<&mut Person>, mut words: Query<(&Word, Option<&mut Text>, Option<&mut BackgroundColor>, &mut Visibility)>, mut texts: Query<(&Word, &mut TextColor)>, mut from: Local<usize>) {
    let Some((s, t, done)) = &mut trip.0 else { return };
    let m = &town.metro;
    let to = &m.stations[*s];
    if *t == 0.0 { *from = station(&town, &here).map_or(*s, |a| a.0); }
    // the time waits until the station stands there
    if !*done || stage.ready(*s) || *t < 1.2 || *t > 12.0 { *t += time.delta_secs().min(0.05); } else { *t += time.delta_secs().min(0.05) * 0.02; }
    if !*done && *t > 0.6 {
        *done = true;
        if let Some(me) = me && let Ok(mut p) = people.get_mut(me.hero) {
            aboard.stand(me.hero, &mut p, m);
            aboard.0.remove(&me.hero);
            let side = if clock.0 as u64 % 2 == 0 { 1.9 } else { -1.9 };
            let [x, z] = to.world(side, 8.0 + clock.0.fract() * 9.0);
            let health = p.body.health;
            let heading = (to.turn + std::f64::consts::PI) as f32;
            p.body.stand(DVec3::new(x, to.y, z), heading);
            p.body.health = health;
            chase.behind(heading);
        }
    }
    let over = *t > 1.8;
    let k = if over { 0.0 } else { (*t / 0.45).min(1.0) * ((1.8 - *t) / 0.4).clamp(0.0, 1.0) };
    let mins = { let f = &m.stations[*from]; (((f.x - to.x).hypot(f.z - to.z) / 620.0).round() as i32 + 2).max(3) };
    let small = if *from == *s { m.lines[to.line].name.clone() } else { format!("{mins} daqiqalik yo‘l") };
    for (w, text, back, mut v) in &mut words {
        match (w, text, back) {
            (Word::Dark, _, Some(mut b)) => { b.0.set_alpha(k); *v = if over { Visibility::Hidden } else { Visibility::Inherited }; }
            (Word::DarkBig, Some(mut t), _) => if t.0 != to.name { t.0 = to.name.clone(); },
            (Word::DarkSmall, Some(mut t), _) => if t.0 != small { t.0 = small.clone(); },
            _ => {}
        }
    }
    for (w, mut c) in &mut texts { match w { Word::DarkBig => c.0.set_alpha(k), Word::DarkSmall => c.0.set_alpha(k * 0.62), _ => {} } }
    if over { trip.0 = None; }
}

fn strip(town: Res<Town>, here: Res<Here>, mut show: ResMut<Show>, mode: Res<State<Mode>>, (paused, cover): (Res<Paused>, Res<ui::Cover>), chart: Res<Chart>, me: Option<ResMut<Me>>, loading: Res<Loading>, mut words: Query<(&Word, Option<&mut Text>, Option<&mut TextColor>, Option<&mut BackgroundColor>, Option<&mut Node>, &mut Visibility)>) {
    let m = &town.metro;
    let playing = *mode.get() == Mode::Playing && !paused.0 && !chart.open && !cover.0 && loading.done();
    let below = here.place.is_some() && here.at.is_some_and(|p| p.y < -1.0);
    if show.below != below { show.below = below; }
    let mut warn = false;
    let mut share = 0.0;
    let say = match here.place.filter(|_| playing) {
        Some(Place::Car(l, t, _)) => {
            let (line, r) = (&m.lines[l], &m.trains[l][t].run);
            let next = &m.stations[line.stations[r.next]];
            let end = next.k == 0 || next.k == line.stations.len() - 1;
            Some((line, if r.chime { warn = true; ("Ehtiyot bo‘ling, eshiklar yopiladi".into(), format!("Keyingi bekat: {}", next.name)) } else if let Some(k) = r.station {
                let s = &m.stations[line.stations[k]];
                (if r.last { "Oxirgi bekat, poyezd orqaga qaytadi".into() } else if let Some(c) = s.change { let c = &m.stations[c]; format!("Bekat. {}ga o‘tish: {}", m.lines[c.line].name, c.name) } else { "Bekat".into() }, s.name.clone())
            } else { share = r.way; (if end { "Keyingi bekat (oxirgi)".into() } else { String::from("Keyingi bekat") }, next.name.clone()) }))
        }
        Some(Place::Floor(s, f, _)) if m.stations[s].floors[f].part == Part::Platform => { let s = &m.stations[s]; Some((&m.lines[s.line], (m.lines[s.line].name.clone(), s.name.clone()))) }
        _ => None,
    };
    // on the street beside the stairs, and on the platform
    if let Some(mut me) = me && me.hint.is_none() && playing {
        if station(&town, &here).is_some_and(|a| a.1) { me.hint = Some("E: metro sxemasi, tez borish"); }
        else if let (None, Some(p), None) = (here.place, here.at, me.rides) && p.y > -0.5 && m.stations.iter().any(|s| s.open && (s.x - p.x).hypot(s.z - p.z) < 200.0 && s.exits.iter().any(|q| (q.top[0] - p.x).hypot(q.top[1] - p.z) < 6.0)) { me.hint = Some("Metro: zinadan pastga tushing"); }
    }
    for (w, text, colour, back, node, mut v) in &mut words {
        let dark = Color::srgb(0.08, 0.09, 0.11);
        match (w, &say) {
            (Word::Strip, s) => {
                v.set_if_neq(if s.is_some() { Visibility::Inherited } else { Visibility::Hidden });
                if let Some(mut n) = node { let d = if s.is_some() { Display::Flex } else { Display::None }; if n.display != d { n.display = d; } }
            }
            (Word::Panel, Some(_)) => if let Some(mut b) = back { b.set_if_neq(BackgroundColor(if warn { Color::srgba(1.0, 0.776, 0.361, 0.95) } else { PANEL })); },
            (Word::Dot | Word::Bar, Some((l, _))) => {
                let [r, g, b] = l.colour;
                if let Some(mut c) = back { c.set_if_neq(BackgroundColor(Color::srgb_u8(r, g, b))); }
                if *w == Word::Bar && let Some(mut n) = node { let to = percent((share * 200.0).round() as f32 / 2.0); if n.width != to { n.width = to; } }
            }
            (Word::Small | Word::Big, Some((_, (small, big)))) => {
                let to = if *w == Word::Small { small } else { big };
                if let Some(mut t) = text && t.0 != *to { t.0 = to.clone(); }
                if let Some(mut c) = colour { c.set_if_neq(TextColor(if warn { dark } else if *w == Word::Small { DIM } else { Color::WHITE })); }
            }
            _ => {}
        }
    }
}
