//! Menus, settings and what is written over the picture while driving.

use crate::garage::Garage;
use crate::car::{KINDS, Mine, Numbers, Paused, Ride};
use crate::city::{Loading, Town};
use crate::lan::{Guest, Net};
use crate::look::{Level, Painted, Quality, Solid};
use crate::missions::{hud::Show, save::{Save, som}};
use crate::tuning::Trial;
use crate::people::{Moves, Person, hero::{self, Me}, looks::{Looks, WHO}};
use crate::update::{self, State as News, Update as Newer};
use crate::view::{Bench, Chase, Pace};
use crate::warm::Warm;
use bevy::ecs::system::SystemParam;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::prelude::*;
use bevy::text::FontSource;
use bevy::window::{CursorGrabMode, CursorOptions, PresentMode, PrimaryWindow, WindowMode};
use serde::{Deserialize, Serialize};
use shared::net::{Client, Finder, Found, Host, Link, MAX_PLAYERS, PORT};
use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;

#[derive(States, Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Mode { #[default] Loading, Menu, Joining, Playing }

// ---------- what is remembered between games

#[derive(Resource, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings { pub name: String, pub colour: u8, /// which character
    pub look: u8, pub address: String, pub quality: Level, /// per cent of the window; 0 chooses by itself
    pub scale: u32, pub full_screen: bool, pub sync: bool, pub volume: u32, /// blood is shown
    pub blood: bool, /// the car radio: its loudness within the volume, and the station it is tuned to
    pub radio: u32, pub station: u8 }
impl Default for Settings {
    fn default() -> Self { Settings { name: "O‘yinchi".into(), colour: 0, look: 0, address: String::new(), quality: Level::Medium, scale: 0, full_screen: true, sync: false, volume: 80, blood: true, radio: 80, station: 0 } }
}
/// The player's own folder: %APPDATA% on Windows
pub fn folder() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    let dir = base.join("Tashkent Stories");
    let before = base.join("GTA in Tashkent"); // the name of 0.1.0: its player keeps name and settings
    if !dir.exists() && before.is_dir() { let _ = std::fs::rename(&before, &dir); }
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}
impl Settings {
    pub fn read() -> Self { folder().and_then(|d| std::fs::read(d.join("settings.json")).ok()).and_then(|b| serde_json::from_slice::<Settings>(&b).ok()).unwrap_or_default() }
    /// A full disk or a locked folder must not stop the game
    pub fn save(&self) {
        let Some(d) = folder() else { return };
        if let Ok(b) = serde_json::to_vec_pretty(self) && let Err(e) = std::fs::write(d.join("settings.json"), b) { warn!("settings were not saved: {e}"); }
    }
}

// ---------- menu

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page { Main, Cars, Settings, Missions, Report, Update }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Field { Name, Address }

#[derive(Component, Clone, PartialEq, Debug)]
enum Act { Alone, Host, Join(SocketAddr), JoinTyped, Cars, Car(String), Look, Edit(Field), Settings, Missions, Back, Resume, Leave, Quit, Quality, Scale, Full, Sync, Volume, Radio, Station, Blood, Bench, Update, Fetch, Stop }

#[derive(Resource)]
pub struct Menu { page: Page, edit: Option<Field>, note: String, fresh: bool, found: Vec<Found>, finder: Option<Finder>, since: f32, news: News, told: bool }

/// Something else fills the screen, such as the garage: the signs of the street are hidden, the mouse is free
#[derive(Resource, Default)]
pub struct Cover(pub bool);

/// What the mouse does with a button
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Touch { None, Over, Pressed }

fn touch(w: Query<&Window, With<PrimaryWindow>>, mouse: Res<ButtonInput<MouseButton>>, mut all: Query<(&ComputedNode, &UiGlobalTransform, &mut Touch)>) {
    let at = w.single().ok().and_then(Window::physical_cursor_position);
    for (node, place, mut t) in &mut all {
        let over = at.is_some_and(|p| node.contains_point(*place, p));
        let now = if !over { Touch::None } else if mouse.just_pressed(MouseButton::Left) { Touch::Pressed } else { Touch::Over };
        if *t != now { *t = now; }
    }
}

#[derive(Component)]
struct MenuRoot;
#[derive(Component)]
struct Bar;
#[derive(Component)]
struct LoadingRoot;

#[derive(Resource, Clone)]
pub struct Face(pub Handle<Font>);

pub const ACCENT: Color = Color::srgb(0.96, 0.74, 0.18);
pub const PANEL: Color = Color::srgba(0.03, 0.045, 0.07, 0.86);
const ROW: Color = Color::srgba(1.0, 1.0, 1.0, 0.075);
pub const DIM: Color = Color::srgba(1.0, 1.0, 1.0, 0.62);
const CREDITS: &str = "Xarita: © OpenStreetMap hissadorlari (ODbL), Overture Maps Foundation, Microsoft ML Buildings. Mashinalar: Chevrolet Cobalt LTZ, uzb_rx7; Daewoo Tico, Jamshidbek; Daewoo Nexia 2, Q.SARDOR; Ônibus elétrico Torino BYD, lael.eugenio (Sketchfab), CC BY 4.0; qolganlari o‘yin uchun chizilgan. Odamlar: Microsoft Rocketbox (MIT). Teksturalar: Poly Haven (CC0). Shriftlar: Golos Text, Oswald, Unbounded (OFL).";

pub fn short(name: &str) -> String { name.replace(['ʻ', 'ʼ'], "‘") }
fn about(k: &shared::physics::Entry) -> String { if k.top > 0.0 { format!("{}, eng yuqori tezlik {:.0} km/soat", k.r#type, k.top) } else { k.r#type.clone() } }
pub fn font(face: &Face, size: f32) -> TextFont { TextFont { font: FontSource::Handle(face.0.clone()), font_size: FontSize::Px(size), ..default() } }

pub struct UiPlugin;
impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<Mode>().init_resource::<Cover>()
            .insert_resource(Menu { page: Page::Main, edit: None, note: String::new(), fresh: true, found: Vec::new(), finder: None, since: 0.0, news: News::Nothing, told: false })
            .add_systems(Startup, (setup, hud_setup).chain())
            .add_systems(Update, (loading.run_if(in_state(Mode::Loading)), typing, keys, touch, clicks, news, search, joining.run_if(in_state(Mode::Joining)), link.run_if(in_state(Mode::Playing)), draw, hover).chain())
            .add_systems(Update, (window, cursor, hud, tags));
    }
}

pub fn setup(mut commands: Commands, mut fonts: ResMut<Assets<Font>>) {
    let face = Face(fonts.add(Font::from_bytes(include_bytes!("../../../assets/GolosText.ttf").to_vec())));
    commands.spawn((LoadingRoot, GlobalZIndex(50), BackgroundColor(Color::srgb(0.02, 0.03, 0.05)),
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, justify_content: JustifyContent::End, padding: UiRect::all(px(64)), row_gap: px(14), ..default() }))
        .with_children(|p| {
            p.spawn((Text::new("Abduraxmon Abduraimov taqdim etadi"), font(&face, 24.0), TextColor(ACCENT)));
            p.spawn((Text::new("Tashkent Stories"), font(&face, 64.0)));
            p.spawn((Text::new("Shahar yuklanmoqda"), font(&face, 20.0), TextColor(DIM)));
            p.spawn((Node { width: percent(100), height: px(4), ..default() }, BackgroundColor(ROW))).with_children(|p| { p.spawn((Bar, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(ACCENT))); });
            p.spawn((Text::new(CREDITS), font(&face, 13.0), TextColor(DIM)));
        });
    commands.insert_resource(face);
}

fn loading(mut commands: Commands, mut looks: ResMut<Looks>, loading: Res<Loading>, painted: Res<Painted>, warm: Res<Warm>, time: Res<Time<Real>>, root: Query<Entity, With<LoadingRoot>>, mut bar: Query<&mut Node, With<Bar>>, mut next: ResMut<NextState<Mode>>, mut calm: Local<f32>, mut waited: Local<f32>) {
    let ready = loading.done() && painted.0 && looks.begun();
    for mut b in &mut bar { b.width = percent(loading.share() * 85.0 + if ready { (*calm * 20.0).min(15.0) } else { 0.0 }); }
    // the first pictures are drawn behind this screen, so that every shader is ready before the player sees the city
    // a slow driver may need minutes for its first shaders: after one minute the rest is made while the game is on
    if ready { *waited += time.delta_secs().min(0.5); }
    if ready && (warm.waiting() == 0 || *waited > 60.0) { *calm += time.delta_secs().min(0.1); } else { *calm = 0.0; }
    if *calm < 0.75 { return; }
    for e in &root { commands.entity(e).despawn(); }
    next.set(Mode::Menu);
    crate::trouble::shown();
}

fn typing(mut events: MessageReader<KeyboardInput>, mut menu: ResMut<Menu>, mut settings: ResMut<Settings>, mode: Res<State<Mode>>) {
    let Some(field) = menu.edit else { events.clear(); return };
    for e in events.read().filter(|e| e.state.is_pressed()) {
        let (text, most) = match field { Field::Name => (&mut settings.name, 20), Field::Address => (&mut settings.address, 30) };
        match &e.logical_key {
            Key::Backspace => { text.pop(); }
            Key::Enter | Key::Escape | Key::Tab => menu.edit = None,
            Key::Space if field == Field::Name => text.push(' '),
            Key::Character(c) => for c in c.chars() { if !c.is_control() && text.chars().count() < most && (field == Field::Name || c.is_ascii_digit() || ".:".contains(c)) { text.push(c); } },
            _ => continue,
        }
        menu.fresh = true;
        if menu.edit.is_none() { settings.save(); break; }
    }
    if *mode.get() == Mode::Playing { menu.edit = None; }
}

fn keys(mut keys: ResMut<ButtonInput<KeyCode>>, pads: Query<&Gamepad>, mode: Res<State<Mode>>, mut paused: ResMut<Paused>, mut menu: ResMut<Menu>, mut settings: ResMut<Settings>) {
    if keys.just_pressed(KeyCode::F11) { settings.full_screen = !settings.full_screen; settings.save(); menu.fresh = true; }
    let fetching = matches!(menu.news, News::Fetching(_)) && menu.page == Page::Update;
    if !fetching && keys.just_pressed(KeyCode::Escape) || pads.iter().any(|p| p.just_pressed(GamepadButton::Start)) {
        keys.clear_just_pressed(KeyCode::Escape);
        if menu.page != Page::Main { menu.page = Page::Main; } else if *mode.get() == Mode::Playing { paused.0 = !paused.0; }
        menu.fresh = true;
    }
}

#[derive(SystemParam)]
struct Game<'w, 's> {
    commands: Commands<'w, 's>,
    menu: ResMut<'w, Menu>,
    settings: ResMut<'w, Settings>,
    quality: ResMut<'w, Quality>,
    net: ResMut<'w, Net>,
    paused: ResMut<'w, Paused>,
    next: ResMut<'w, NextState<Mode>>,
    me: Option<Res<'w, Me>>,
    town: Res<'w, Town>,
    garage: ResMut<'w, Garage>,
    save: ResMut<'w, Save>,
    trial: ResMut<'w, Trial>,
    numbers: ResMut<'w, Numbers>,
    moves: Res<'w, Moves>,
    looks: ResMut<'w, Looks>,
    meshes: ResMut<'w, Assets<Mesh>>,
    images: ResMut<'w, Assets<Image>>,
    binds: ResMut<'w, Assets<SkinnedMeshInverseBindposes>>,
    mine: Query<'w, 's, Entity, With<Mine>>,
    store: ResMut<'w, Assets<Solid>>,
    chase: ResMut<'w, Chase>,
    at: Res<'w, At>,
}

impl Game<'_, '_> {
    fn enter(&mut self, n: usize) {
        // every player gets a street corner of their own around the square
        let (a, r) = (n as f64 * 2.4 + 0.5, if n == 0 { 60.0 } else { 70.0 + n as f64 * 16.0 });
        let [x, z] = self.at.0.unwrap_or([a.sin() * r, a.cos() * r]);
        self.clear();
        let look = self.settings.look.min(WHO.len() as u8 - 1);
        let model = self.looks.now(look, &mut self.meshes, &mut self.images, &mut self.store, &mut self.binds);
        let heading = hero::enter(&mut self.commands, &self.town, &mut self.numbers, &self.moves, model, look, &self.trial.own(&self.save), [x, z]);
        self.paused.0 = false;
        self.menu.edit = None;
        self.menu.fresh = true;
        self.next.set(Mode::Playing);
        self.chase.behind(heading);
        self.settings.save();
    }
    /// The player and their vehicles leave the stage
    fn clear(&mut self) {
        if let Some(me) = &self.me { self.commands.entity(me.hero).despawn(); }
        for e in &self.mine { self.commands.entity(e).despawn(); }
        self.commands.remove_resource::<Me>();
    }
    fn leave(&mut self, note: &str) {
        *self.net = default();
        self.clear();
        self.paused.0 = false;
        (self.menu.page, self.menu.note, self.menu.fresh) = (Page::Main, note.into(), true);
        self.next.set(Mode::Menu);
    }
    fn join(&mut self, to: SocketAddr) {
        self.menu.fresh = true;
        match Client::join(to, &self.settings.name, self.settings.colour) {
            Ok(c) => { self.net.client = Some(c); self.menu.note = format!("Ulanmoqda: {to}"); self.menu.since = 0.0; self.next.set(Mode::Joining); }
            Err(e) => { *self.net = default(); self.menu.note = format!("Ulanib bo‘lmadi: {e}"); }
        }
    }
    fn host(&mut self) {
        match Host::start(&self.settings.name, PORT) {
            Ok(h) => { let port = h.port; self.net.host = Some(h); self.join((Ipv4Addr::LOCALHOST, port).into()); }
            Err(e) => { self.menu.note = format!("O‘yin ochilmadi: {PORT}-port band. Bu kompyuterda boshqa o‘yin ochiq bo‘lishi mumkin ({e})"); self.menu.fresh = true; }
        }
    }
}

/// Where to start, for trying the game out
#[derive(Resource)]
pub struct At(pub Option<[f64; 2]>);

/// Started from the command line: host, or an address to join
#[derive(Resource)]
pub enum Start { Alone, Host, Join(SocketAddr) }

fn clicks(mut g: Game, buttons: Query<(&Touch, &Act), Changed<Touch>>, mut bench: ResMut<Bench>, mut newer: ResMut<Newer>, start: Option<Res<Start>>, mode: Res<State<Mode>>, mut exit: MessageWriter<AppExit>) {
    if let (Some(s), Mode::Menu, false) = (&start, mode.get(), bench.on) {
        match **s { Start::Alone => g.enter(0), Start::Host => g.host(), Start::Join(a) => g.join(a) }
        g.commands.remove_resource::<Start>();
        return;
    }
    if bench.report.is_some() && g.menu.page != Page::Report && !bench.on && g.menu.note != "done" { g.menu.page = Page::Report; g.menu.note = "done".into(); g.menu.fresh = true; }
    for (i, act) in &buttons {
        if *i != Touch::Pressed { continue; }
        g.menu.fresh = true;
        if !matches!(act, Act::Edit(_)) { g.menu.edit = None; }
        if !matches!(act, Act::Join(_) | Act::JoinTyped | Act::Host) { g.menu.note.clear(); }
        match act {
            Act::Alone => g.enter(0),
            Act::Host => g.host(),
            Act::Join(a) => g.join(*a),
            Act::JoinTyped => match shared::net::parse_address(&g.settings.address) { Some(a) => { g.settings.save(); g.join(a) } None => g.menu.note = "Manzilni yozing, masalan 192.168.1.10".into() },
            Act::Cars => g.menu.page = Page::Cars,
            Act::Car(id) => { g.save.take(id); g.trial.car = None; let k = g.save.garage.own().kind(); g.garage.get(k); }
            Act::Look => { g.settings.look = (g.settings.look + 1) % WHO.len() as u8; let l = g.settings.look; g.looks.get(l, true); g.settings.save(); }
            Act::Edit(f) => g.menu.edit = Some(*f),
            Act::Settings => g.menu.page = Page::Settings,
            Act::Missions => g.menu.page = Page::Missions,
            Act::Update => g.menu.page = Page::Update,
            Act::Fetch => newer.fetch(),
            Act::Stop => newer.cancel(),
            Act::Back => { g.menu.page = Page::Main; bench.report = None; }
            Act::Resume => g.paused.0 = false,
            Act::Leave => g.leave(""),
            Act::Quit => { g.settings.save(); exit.write(AppExit::Success); }
            Act::Quality => { let q = Level::ALL[(g.settings.quality as usize + 1) % 4]; g.settings.quality = q; g.quality.0 = q; g.settings.save(); }
            Act::Scale => { const S: [u32; 6] = [0, 100, 85, 75, 65, 50]; let i = S.iter().position(|s| *s == g.settings.scale).unwrap_or(0); g.settings.scale = S[(i + 1) % S.len()]; g.settings.save(); }
            Act::Full => { g.settings.full_screen = !g.settings.full_screen; g.settings.save(); }
            Act::Sync => { g.settings.sync = !g.settings.sync; g.settings.save(); }
            Act::Volume => { g.settings.volume = if g.settings.volume >= 100 { 0 } else { g.settings.volume + 20 }; g.settings.save(); }
            Act::Radio => { g.settings.radio = if g.settings.radio >= 100 { 0 } else { g.settings.radio + 20 }; g.settings.save(); }
            Act::Station => { g.settings.station = crate::radio::next(g.settings.station, false); g.settings.save(); }
            Act::Blood => { g.settings.blood = !g.settings.blood; g.settings.save(); }
            Act::Bench => { bench.begin(); g.menu.page = Page::Main; }
        }
    }
}

/// Tells of a new version once, in the menu and never while driving
fn news(mode: Res<State<Mode>>, bench: Res<Bench>, newer: Res<Newer>, mut menu: ResMut<Menu>, settings: Res<Settings>, mut exit: MessageWriter<AppExit>) {
    if *mode.get() != Mode::Menu || bench.on { return; }
    let now = newer.state();
    if now == News::Found && !menu.told && menu.page == Page::Main && menu.edit.is_none() { (menu.told, menu.page, menu.fresh) = (true, Page::Update, true); }
    if now == News::Ready {
        settings.save();
        if let Err(e) = update::restart() { warn!("the new version did not start: {e}"); }
        exit.write(AppExit::Success);
    }
    // the bar moves in steps of a hundredth, not with every piece that arrives
    let step = |s: &News| if let News::Fetching(n) = s { n * 100 / newer.new().map_or(1, |n| n.size.max(1)) } else { 0 };
    if std::mem::discriminant(&now) != std::mem::discriminant(&menu.news) || step(&now) != step(&menu.news) { menu.news = now; menu.fresh |= menu.page == Page::Update; }
}

/// Looks for games on the network while the menu is open
fn search(mode: Res<State<Mode>>, mut menu: ResMut<Menu>) {
    if *mode.get() != Mode::Menu { if menu.finder.is_some() { menu.finder = None; } return; }
    if menu.finder.is_none() { menu.finder = Finder::start(PORT).ok(); }
    let Some(list) = menu.finder.as_ref().map(Finder::list) else { return };
    if list != menu.found { menu.found = list; menu.fresh = true; }
}

fn joining(mut g: Game, time: Res<Time<Real>>) {
    g.menu.since += time.delta_secs();
    let Some((link, id)) = g.net.client.as_ref().map(|c| (c.link(), c.id())) else { return };
    match link {
        Link::Playing => { g.menu.note.clear(); g.enter(id as usize) }
        Link::Full => g.leave("O‘yin to‘la"),
        Link::Closed => g.leave("O‘yin yopilgan"),
        _ if g.menu.since > 6.0 => g.leave("Javob yo‘q. Manzilni tekshiring; o‘yin ochgan kompyuterda Windows xavfsizlik devori (Firewall) ruxsat bergan bo‘lsin va ikkala o‘yin bir xil versiyada bo‘lsin"),
        _ => {}
    }
}

fn link(mut g: Game, time: Res<Time<Real>>) {
    let Some(link) = g.net.client.as_ref().map(Client::link) else { return };
    if link == Link::Playing { g.menu.since = 0.0; return; }
    g.menu.since += time.delta_secs();
    if link == Link::Closed { g.leave("O‘yin ochgan o‘yinchi chiqib ketdi"); } else if g.menu.since > 20.0 { g.leave("Aloqa uzildi"); }
}

fn draw(mut commands: Commands, mode: Res<State<Mode>>, mut menu: ResMut<Menu>, settings: Res<Settings>, paused: Res<Paused>, net: Res<Net>, bench: Res<Bench>, newer: Res<Newer>, missions: Res<Show>, save: Res<Save>, trial: Res<Trial>, face: Res<Face>, old: Query<Entity, With<MenuRoot>>, mut was: Local<(Option<Mode>, bool, bool)>) {
    let now = (Some(*mode.get()), paused.0, bench.on);
    if !menu.fresh && *was == now { return; }
    (*was, menu.fresh) = (now, false);
    for e in &old { commands.entity(e).despawn(); }
    let playing = *mode.get() == Mode::Playing;
    if *mode.get() == Mode::Loading || playing && !paused.0 || bench.on { return; }

    let button = |p: &mut ChildSpawnerCommands, act: Act, label: &str, value: Option<String>, strong: bool| {
        p.spawn((Touch::None, act, BackgroundColor(if strong { ACCENT } else { ROW }), Node { min_height: px(46), padding: UiRect::axes(px(18), px(10)), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, border_radius: BorderRadius::all(px(6)), column_gap: px(16), ..default() }))
            .with_children(|p| {
                p.spawn((Text::new(label), font(&face, 19.0), TextColor(if strong { Color::BLACK } else { Color::WHITE })));
                if let Some(v) = value { p.spawn((Text::new(v), font(&face, 17.0), TextColor(if strong { Color::BLACK } else { ACCENT }))); }
            });
    };
    let small = |p: &mut ChildSpawnerCommands, t: &str| { p.spawn((Text::new(t), font(&face, 15.0), TextColor(DIM))); };
    let entry = |p: &mut ChildSpawnerCommands, f: Field, hint: &str, text: &str| {
        let on = menu.edit == Some(f);
        let shown = if on { format!("{text}|") } else if text.is_empty() { hint.into() } else { text.to_string() };
        p.spawn((Touch::None, Act::Edit(f), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)), BorderColor::all(if on { ACCENT } else { ROW }),
            Node { height: px(46), flex_grow: 1.0, padding: UiRect::horizontal(px(16)), align_items: AlignItems::Center, border: UiRect::all(px(2)), border_radius: BorderRadius::all(px(6)), ..default() }))
            .with_children(|p| { p.spawn((Text::new(shown), font(&face, 19.0), TextColor(if text.is_empty() && !on { DIM } else { Color::WHITE }))); });
    };

    let own = trial.own(&save);
    let car = short(&KINDS[own.kind() as usize].entry.name);

    commands.spawn((MenuRoot, GlobalZIndex(20), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), align_items: AlignItems::Center, padding: UiRect::left(percent(6)), ..default() })).with_children(|p| {
        p.spawn((BackgroundColor(PANEL), Node { width: px(match menu.page { Page::Report => 640, Page::Cars => 760, _ => 500 }), max_height: percent(94), flex_direction: FlexDirection::Column, padding: UiRect::all(px(28)), row_gap: px(10), border_radius: BorderRadius::all(px(12)), overflow: Overflow::clip(), ..default() })).with_children(|p| {
            p.spawn((Text::new(match menu.page { Page::Settings => "Sozlamalar", Page::Missions => "Missiyalar", Page::Cars => "Mashinalarim", Page::Report => "Tezlik natijasi", Page::Update => "Yangi versiya", _ if playing => "Pauza", _ => "Tashkent Stories" }), font(&face, 38.0)));
            match menu.page {
                Page::Report => { small(p, bench.report.as_deref().unwrap_or("")); button(p, Act::Back, "Orqaga", None, true); }
                Page::Update => {
                    let new = newer.new();
                    let (v, size) = new.as_ref().map_or_else(Default::default, |n| (update::written(n.version), n.size));
                    p.spawn((Text::new(format!("Yangi versiya chiqdi: {v}. Sizda {}. O‘yinni yangilash kerak: tugmani bosing, qolganini o‘yin o‘zi qiladi.", update::written(update::mine()))), font(&face, 19.0)));
                    if let Some(n) = &new && !n.notes.is_empty() { small(p, &n.notes); }
                    match newer.state() {
                        News::Fetching(n) => {
                            let part = n as f32 / size.max(1) as f32 * 100.0;
                            small(p, &format!("Yuklanmoqda: {:.0} / {:.0} MB", n as f32 / 1e6, size as f32 / 1e6));
                            p.spawn((Node { width: percent(100), height: px(6), ..default() }, BackgroundColor(ROW))).with_children(|p| { p.spawn((Node { width: percent(part), height: percent(100), ..default() }, BackgroundColor(ACCENT))); });
                            button(p, Act::Stop, "To‘xtatish", None, false);
                        }
                        News::Ready => small(p, "Tayyor, o‘yin qayta ochilmoqda"),
                        s => {
                            if let News::Failed(e) = &s { p.spawn((Text::new(format!("Yangilanmadi. {e}")), font(&face, 16.0), TextColor(ACCENT))); }
                            button(p, Act::Fetch, if matches!(s, News::Failed(_)) { "Qayta urinish" } else { "Yangilash" }, Some(format!("{:.0} MB", size as f32 / 1e6)), true);
                            button(p, Act::Back, "Keyinroq", None, false);
                        }
                    }
                }
                Page::Cars => {
                    let k = KINDS[own.kind() as usize].entry;
                    small(p, &format!("Tanlangan: {}. {}. Raqami {}", short(&k.name), about(k), own.style().plate_spaced()));
                    p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(6), row_gap: px(6), ..default() }).with_children(|p| for c in &save.garage.cars {
                        let (on, s) = (c.id == own.id, c.style());
                        p.spawn((Touch::None, Act::Car(c.id.clone()), BackgroundColor(if on { ACCENT } else { ROW }), Node { height: px(36), padding: UiRect::horizontal(px(11)), align_items: AlignItems::Center, column_gap: px(9), border_radius: BorderRadius::all(px(6)), ..default() })).with_children(|p| {
                            p.spawn((BackgroundColor(Color::srgb_u8(s.colour[0], s.colour[1], s.colour[2])), BorderColor::all(Color::srgba(0.5, 0.5, 0.5, 0.6)), Node { width: px(18), height: px(18), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(3)), ..default() }));
                            p.spawn((Text::new(short(&KINDS[c.kind() as usize].entry.name)), font(&face, 16.0), TextColor(if on { Color::BLACK } else { Color::WHITE })));
                        });
                    });
                    small(p, "Tanlagan mashinangiz piyoda R tugmasi bilan chaqirganda keladi. Yangi mashina, rang va tyuning shahardagi garajlarda: kichik xaritada feruza nuqta, eshigi oldida E tugmasi.");
                    button(p, Act::Back, "Tayyor", None, true);
                }
                Page::Settings => {
                    button(p, Act::Quality, "Sifat", Some(settings.quality.name().into()), false);
                    button(p, Act::Scale, "Tasvir o‘lchami", Some(if settings.scale == 0 { "Avtomatik".into() } else { format!("{} %", settings.scale) }), false);
                    button(p, Act::Full, "To‘liq ekran (F11)", Some(if settings.full_screen { "Ha" } else { "Yo‘q" }.into()), false);
                    button(p, Act::Sync, "Ekran bilan bir maromda (VSync)", Some(if settings.sync { "Ha" } else { "Yo‘q" }.into()), false);
                    button(p, Act::Volume, "Ovoz", Some(format!("{} %", settings.volume)), false);
                    button(p, Act::Radio, "Mashina radiosi ovozi", Some(format!("{} %", settings.radio)), false);
                    button(p, Act::Station, "Radio stansiyasi (mashinada Q)", Some(short(crate::radio::name(settings.station))), false);
                    button(p, Act::Blood, "Qon", Some(if settings.blood { "Yoniq" } else { "O‘chiq" }.into()), false);
                    if !playing { button(p, Act::Bench, "Tezlikni o‘lchash", Some("1,5 daqiqa".into()), false); }
                    button(p, Act::Back, "Orqaga", None, true);
                }
                Page::Missions => {
                    small(p, &format!("Bajarilgan: {} / {}. Pul: {}. Missiyani X tugmasi to‘xtatadi.", missions.board.iter().filter(|b| b.3 == 2).count(), missions.board.len(), som(missions.money)));
                    for (title, who, right, state) in &missions.board {
                        p.spawn((BackgroundColor(ROW), Node { min_height: px(46), padding: UiRect::axes(px(16), px(7)), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, border_radius: BorderRadius::all(px(6)), column_gap: px(14), ..default() })).with_children(|p| {
                            p.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|p| { p.spawn((Text::new(title), font(&face, 18.0), TextColor(if *state == 0 { DIM } else { Color::WHITE }))); p.spawn((Text::new(who), font(&face, 14.0), TextColor(DIM))); });
                            p.spawn((Text::new(right), font(&face, 15.0), TextColor(if *state == 2 { DIM } else { ACCENT })));
                        });
                    }
                    button(p, Act::Back, "Orqaga", None, true);
                }
                Page::Main if playing => {
                    if net.host.is_some() {
                        let list: Vec<_> = shared::net::my_addresses().iter().map(|a| a.to_string()).collect();
                        small(p, &format!("Do‘stlaringiz o‘yinni ro‘yxatda ko‘radi yoki shu manzilni yozadi: {}", if list.is_empty() { "tarmoq topilmadi".into() } else { list.join(", ") }));
                    }
                    button(p, Act::Resume, "Davom etish", None, true);
                    button(p, Act::Cars, "Mashinalarim", Some(car.clone()), false);
                    button(p, Act::Missions, "Missiyalar", Some(som(missions.money)), false);
                    button(p, Act::Settings, "Sozlamalar", None, false);
                    button(p, Act::Leave, "Bosh menyu", None, false);
                    button(p, Act::Quit, "O‘yindan chiqish", None, false);
                    small(p, "Piyoda. W A S D: yurish. Shift: tez yugurish. Alt: sekin yurish. Bo‘sh joy: sakrash. F: mashinaga o‘tirish. R: mashinani chaqirish");
                    small(p, "Qurol. 1 dan 6 gacha yoki g‘ildirak: tanlash. Q: olish va yashirish. O‘ng tugma: nishonga olish. Chap tugma: otish, urish, uloqtirish. R: o‘qlash. E: musht");
                    small(p, "Mashinada. W A S D: haydash. Bo‘sh joy: qo‘l tormozi. H: signal. R: yo‘lga qaytish. F: tushish. Q: radio");
                    small(p, "Missiyalar. E: gaplashish va harakat. X: missiyani to‘xtatish");
                    small(p, "Garaj. E: eshigi oldida ichkariga kirish. Mashina sotib olish va tyuning o‘sha yerda");
                    small(p, "Sichqoncha: atrofga qarash. C: kamera. F3: tezlik ko‘rsatkichi");
                }
                Page::Main => {
                    let busy = *mode.get() == Mode::Joining;
                    small(p, "Ismingiz, qahramon va mashina");
                    entry(p, Field::Name, "Ism", &settings.name);
                    if !busy { let w = &WHO[settings.look as usize % WHO.len()]; button(p, Act::Look, "Qahramon", Some(format!("{}, {}", w.name.replace(['ʻ', 'ʼ'], "‘"), w.about.replace(['ʻ', 'ʼ'], "‘"))), false); }
                    if !busy { button(p, Act::Cars, "Mashinalarim", Some(car.clone()), false); }
                    if !busy {
                        if let Some(n) = newer.new() { button(p, Act::Update, "Yangi versiya chiqdi", Some(update::written(n.version)), false); }
                        button(p, Act::Host, "O‘yin ochish", Some("lokal tarmoq".into()), true);
                        button(p, Act::Alone, "Yakka o‘ynash", None, false);
                        small(p, if menu.found.is_empty() { "Tarmoqdagi o‘yinlar: hozircha topilmadi, qidirilmoqda" } else { "Tarmoqdagi o‘yinlar" });
                        for f in menu.found.iter().take(5) { button(p, Act::Join(f.addr), &f.name, Some(format!("{}/{}   {}", f.players, f.most, f.addr.ip())), false); }
                        p.spawn(Node { column_gap: px(8), ..default() }).with_children(|p| { entry(p, Field::Address, "IP manzil", &settings.address); button(p, Act::JoinTyped, "Qo‘shilish", None, false); });
                        p.spawn(Node { column_gap: px(8), ..default() }).with_children(|p| { button(p, Act::Settings, "Sozlamalar", None, false); button(p, Act::Quit, "Chiqish", None, false); });
                    } else { button(p, Act::Leave, "Bekor qilish", None, false); }
                    if !menu.note.is_empty() && menu.note != "done" { p.spawn((Text::new(menu.note.clone()), font(&face, 16.0), TextColor(ACCENT))); }
                    p.spawn((Text::new(format!("Windows sinov versiyasi {}. {CREDITS}", env!("CARGO_PKG_VERSION"))), font(&face, 11.0), TextColor(DIM)));
                }
            }
        });
    });
}

fn hover(mut all: Query<(&Touch, &Act, &mut BackgroundColor), Changed<Touch>>) {
    for (i, act, mut c) in &mut all {
        if matches!(act, Act::Edit(_)) || c.0 == ACCENT { continue; }
        c.0 = if *i == Touch::None { ROW } else { Color::srgba(1.0, 1.0, 1.0, 0.18) };
    }
}

fn window(settings: Res<Settings>, bench: Res<Bench>, mut w: Query<&mut Window, With<PrimaryWindow>>, mut scale: ResMut<UiScale>) {
    let Ok(mut w) = w.single_mut() else { return };
    let mode = if settings.full_screen { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed };
    if settings.is_changed() && w.mode != mode { w.mode = mode; }
    let sync = if settings.sync && !bench.on { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync };
    if w.present_mode != sync { w.present_mode = sync; }
    let s = (w.height() / 860.0).clamp(0.6, 3.0); // the same menu on every screen
    if (scale.0 - s).abs() > 0.01 { scale.0 = s; }
}

fn cursor(mode: Res<State<Mode>>, paused: Res<Paused>, chart: Res<crate::metro::Chart>, cover: Res<Cover>, w: Query<&Window, With<PrimaryWindow>>, mut c: Query<&mut CursorOptions, With<PrimaryWindow>>) {
    let Ok(mut c) = c.single_mut() else { return };
    let hold = *mode.get() == Mode::Playing && !paused.0 && !chart.open && !cover.0 && w.single().is_ok_and(|w| w.focused);
    if c.visible == hold { c.visible = !hold; c.grab_mode = if hold { CursorGrabMode::Locked } else { CursorGrabMode::None }; }
}

// ---------- while driving

/// Whether the speed of the pictures is written on the screen (F3)
#[derive(Resource)]
pub struct Stats(pub bool);

#[derive(Component)]
enum Hud { Root, Car, Speed, Gear, Rpm, Street, Stats, Hint, Life, Health, Dead }
#[derive(Component)]
struct Tag(Entity);

fn hud_setup(mut commands: Commands, face: Res<Face>) {
    let shadow = TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.7) };
    commands.spawn((Hud::Root, Visibility::Hidden, GlobalZIndex(5), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() })).with_children(|p| {
        p.spawn((Hud::Car, Visibility::Hidden, Node { position_type: PositionType::Absolute, right: px(36), bottom: px(30), flex_direction: FlexDirection::Column, align_items: AlignItems::End, ..default() })).with_children(|p| {
            p.spawn(Node { align_items: AlignItems::Baseline, column_gap: px(8), ..default() }).with_children(|p| {
                p.spawn((Hud::Speed, Text::new("0"), font(&face, 62.0), shadow));
                p.spawn((Text::new("km/soat"), font(&face, 17.0), TextColor(DIM), shadow));
            });
            p.spawn(Node { align_items: AlignItems::Center, column_gap: px(10), ..default() }).with_children(|p| {
                p.spawn((Hud::Gear, Text::new("1"), font(&face, 20.0), TextColor(ACCENT), shadow));
                p.spawn((Node { width: px(170), height: px(5), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)))).with_children(|p| { p.spawn((Hud::Rpm, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(ACCENT))); });
            });
        });
        p.spawn((Hud::Street, Text::new(""), font(&face, 24.0), shadow, Node { position_type: PositionType::Absolute, left: px(36), bottom: px(34), ..default() }));
        p.spawn((Hud::Life, Visibility::Hidden, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)), Node { position_type: PositionType::Absolute, left: px(36), bottom: px(76), width: px(180), height: px(6), ..default() })).with_children(|p| { p.spawn((Hud::Health, Node { width: percent(100), height: percent(100), ..default() }, BackgroundColor(Color::srgb(0.86, 0.22, 0.18)))); });
        p.spawn((Hud::Hint, Text::new(""), font(&face, 20.0), shadow, TextLayout::justify(Justify::Center), Node { position_type: PositionType::Absolute, width: percent(100), bottom: px(96), ..default() }));
        p.spawn((Hud::Dead, Visibility::Hidden, Text::new("Halok bo‘ldingiz"), font(&face, 54.0), shadow, TextLayout::justify(Justify::Center), Node { position_type: PositionType::Absolute, width: percent(100), top: percent(38), ..default() }));
    });
    commands.spawn((Hud::Stats, Visibility::Hidden, GlobalZIndex(60), Text::new(""), font(&face, 15.0), shadow, Node { position_type: PositionType::Absolute, left: px(16), top: px(12), ..default() }));
}

fn hud(time: Res<Time<Real>>, mode: Res<State<Mode>>, (paused, cover): (Res<Paused>, Res<Cover>), me: Option<Res<Me>>, net: Res<Net>, town: Res<Town>, bench: Res<Bench>, pace: Res<Pace>, quality: Res<Quality>, keys: Res<ButtonInput<KeyCode>>, guests: Query<&Guest>, people: Query<&Person>, cars: Query<(&Ride, Option<&Mine>)>,
    mut all: Query<(&Hud, Option<&mut Text>, Option<&mut Node>, &mut Visibility)>, mut stats: ResMut<Stats>, mut st: Local<(f32, u32, f32, f32, f32)>) {
    let stats = &mut stats.0;
    let (sum, n, worst, street, fps) = &mut *st;
    if keys.just_pressed(KeyCode::F3) { *stats = !*stats; }
    let dt = time.delta_secs();
    *sum += dt; *n += 1; *worst = worst.max(dt); *street += dt;
    let line = (*sum > 0.5).then(|| {
        *fps = *n as f32 / *sum;
        let mut t = format!("{:.0} fps, eng uzun kadr {:.1} ms, {} x {} ({}), {}", *fps, *worst * 1000.0, pace.size.x, pace.size.y, format_args!("{:.0} %", pace.scale * 100.0), quality.0.name());
        if let Some(c) = &net.client { t += &format!("\nping {:.1} ms, o‘yinchilar {}/{MAX_PLAYERS}", c.ping(), guests.iter().filter(|g| !g.name.is_empty()).count() + 1); }
        if bench.on { t = format!("Tezlik o‘lchanmoqda: {:.0} %\n{t}", bench.progress() * 100.0); }
        (*sum, *n, *worst) = (0.0, 0, 0.0);
        t
    });
    let playing = *mode.get() == Mode::Playing && !paused.0 && !bench.on && !cover.0;
    let hero = me.as_ref().and_then(|m| people.get(m.hero).ok()).map(|p| &p.body);
    let car = me.as_ref().and_then(|m| m.rides).and_then(|e| cars.get(e).ok());
    let mine = car.and_then(|c| c.1).map(|m| &m.car);
    let show = |on: bool, seen: &mut Mut<Visibility>| { let v = if on { Visibility::Inherited } else { Visibility::Hidden }; if **seen != v { **seen = v; } };
    let at_street = (std::mem::take(street) > 0.3).then(|| hero.and_then(|b| town.city.road_at(b.place.x, b.place.z, b.place.y))).map(|r| r.filter(|r| r.1 < r.0.width as f64 / 2.0 + 9.0 && hero.is_some_and(|b| b.place.y > -1.0)));
    if at_street.is_none() { *street += dt; }
    for (h, text, node, mut seen) in &mut all {
        match (h, text, node) {
            (Hud::Root, ..) => { let v = if playing { Visibility::Inherited } else { Visibility::Hidden }; if *seen != v { *seen = v; } }
            (Hud::Stats, Some(mut t), _) => { let v = if *stats || bench.on { Visibility::Inherited } else { Visibility::Hidden }; if *seen != v { *seen = v; } if let Some(l) = &line { t.0 = l.clone(); } }
            (Hud::Car, ..) => show(car.is_some() && hero.is_some_and(|b| b.mode == crate::people::body::Mode::Seat), &mut seen),
            (Hud::Life, ..) => show(hero.is_some_and(|b| b.health < 99.5), &mut seen),
            (Hud::Health, _, Some(mut n)) => if let Some(b) = hero { let w = percent(b.health.round()); if n.width != w { n.width = w; } },
            (Hud::Dead, ..) => show(me.as_ref().is_some_and(|m| m.dead > 1.0), &mut seen),
            (Hud::Hint, Some(mut t), _) => { let s = me.as_ref().and_then(|m| m.hint).unwrap_or(""); if t.0 != s { t.0 = s.into(); } }
            (Hud::Speed, Some(mut t), _) => if let Some((r, _)) = &car { let s = format!("{:.0}", (r.vehicle.speed.length() * 3.6).floor()); if t.0 != s { t.0 = s; } },
            (Hud::Gear, Some(mut t), _) => if car.is_some() { let s = mine.map_or(String::new(), |c| if c.gear < 0 { "R".into() } else { c.gear.to_string() }); if t.0 != s { t.0 = s; } },
            (Hud::Rpm, _, Some(mut n)) => if let Some((r, _)) = &car { n.width = percent((r.rpm / r.spec().cut as f32 * 100.0).clamp(0.0, 100.0)); },
            (Hud::Street, Some(mut t), _) => if let Some(r) = &at_street { let s = r.and_then(|r| town.names.get(usize::try_from(r.0.name).ok()?)).cloned().unwrap_or_default(); if t.0 != s { t.0 = s; } },
            _ => {}
        }
    }
}

/// Names over the heads of the others
fn tags(mut commands: Commands, face: Option<Res<Face>>, camera: Query<(&Camera, &GlobalTransform), With<Camera3d>>, w: Query<&Window, With<PrimaryWindow>>, scale: Res<UiScale>, guests: Query<(Entity, &Guest, &Person)>, mut tags: Query<(Entity, &Tag, &mut Node, &mut Text, &mut Visibility)>) {
    let (Some(face), Ok((camera, eye)), Ok(w)) = (face, camera.single(), w.single()) else { return };
    let mut without: Vec<Entity> = guests.iter().filter(|g| !g.1.name.is_empty()).map(|g| g.0).collect();
    for (e, tag, mut node, mut text, mut seen) in &mut tags {
        let Ok((_, r, person)) = guests.get(tag.0) else { commands.entity(e).despawn(); continue };
        without.retain(|x| *x != tag.0);
        let at = person.body.chest().as_vec3() + Vec3::Y * if person.body.in_car() { 1.1 } else { 1.05 };
        let far = eye.translation().distance(at);
        let p = camera.world_to_ndc(eye, at).filter(|p| p.z > 0.0 && p.z < 1.0 && p.x.abs() < 1.1 && p.y.abs() < 1.1 && far < 400.0);
        *seen = if p.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        let Some(p) = p else { continue };
        node.left = px((p.x * 0.5 + 0.5) * w.width() / scale.0 - 100.0);
        node.top = px((0.5 - p.y * 0.5) * w.height() / scale.0 - 24.0);
        let s = if far > 60.0 { format!("{}  {:.0} m", r.name, far) } else { r.name.clone() };
        if text.0 != s { text.0 = s; }
    }
    for e in without {
        commands.spawn((Tag(e), GlobalZIndex(4), Text::new(""), font(&face, 16.0), TextLayout::justify(Justify::Center), TextShadow { offset: Vec2::splat(1.0), color: Color::BLACK }, Visibility::Hidden, Node { position_type: PositionType::Absolute, width: px(200), ..default() }));
    }
}
