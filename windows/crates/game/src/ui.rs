//! Menus, settings and what is written over the picture while driving.

use crate::atlas::Atlas;
use crate::garage::Garage;
use crate::car::{KINDS, Mine, Numbers, Paused, Ride};
use crate::city::{Loading, Town};
use crate::lan::{Guest, Net};
use crate::look::{Level, Painted, Quality, Solid};
use crate::missions::{hud::Show, save::{Save, som}};
use crate::tuning::Trial;
use crate::people::{Moves, Person, hero::{self, Me}, looks::{FOLK, Looks, WHO}};
use crate::update::{self, State as News, Update as Newer};
use crate::view::{Bench, Chase, Pace};
use crate::warm::Warm;
use bevy::ecs::system::SystemParam;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::prelude::*;
use bevy::text::FontSource;
use bevy::window::{CursorGrabMode, CursorOptions, PresentMode, PrimaryWindow, WindowMode};
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use std::cell::Cell;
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
    pub blood: bool, /// people in the street swear
    pub swear: bool, /// speed of the mouse and of the stick, per cent; aiming multiplies both
    pub mouse: u32, pub aim: u32, pub pad: u32, /// up and down change places
    pub invert: bool, /// degrees from top to bottom
    pub fov: u32, /// shares of the total volume
    pub effects: u32, pub engines: u32, /// size of the signs while playing
    pub hud: u32, /// on a wide screen the signs stay in the middle 16:9
    pub middle: bool, /// the car radio: its loudness within the volume, and the station it is tuned to
    pub radio: u32, pub station: u8, /// how loud the friends are who talk
    pub voice: u32 }
impl Default for Settings {
    fn default() -> Self { Settings { name: "O‘yinchi".into(), colour: 0, look: 0, address: String::new(), quality: Level::Medium, scale: 0, full_screen: true, sync: false, volume: 80, blood: true, swear: true, mouse: 100, aim: 100, pad: 100, invert: false, fov: 58, effects: 100, engines: 100, hud: 100, middle: true, voice: 100, radio: 80, station: 0 } }
}
/// The player's own folder: %APPDATA% on Windows, ~/Library/Application Support on a Mac
pub fn folder() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(if cfg!(target_os = "macos") { "Library/Application Support" } else { ".config" })))?;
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
        if let Ok(b) = serde_json::to_vec_pretty(self) && let Err(e) = std::fs::write(d.join("settings.yangi"), b).and_then(|_| std::fs::rename(d.join("settings.yangi"), d.join("settings.json"))) { warn!("settings were not saved: {e}"); }
    }
}

/// The settings that are a number: least, most, step
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Knob { Volume, Effects, Engines, Radio, Voice, Mouse, Aim, Pad, Fov, Hud }
impl Knob {
    fn range(self) -> (u32, u32, u32) { match self { Knob::Volume | Knob::Effects | Knob::Engines | Knob::Radio | Knob::Voice => (0, 100, 5), Knob::Mouse | Knob::Aim | Knob::Pad => (20, 300, 5), Knob::Fov => (50, 75, 1), Knob::Hud => (70, 130, 5) } }
    fn of(self, s: &mut Settings) -> &mut u32 { match self { Knob::Volume => &mut s.volume, Knob::Effects => &mut s.effects, Knob::Engines => &mut s.engines, Knob::Radio => &mut s.radio, Knob::Voice => &mut s.voice, Knob::Mouse => &mut s.mouse, Knob::Aim => &mut s.aim, Knob::Pad => &mut s.pad, Knob::Fov => &mut s.fov, Knob::Hud => &mut s.hud } }
    /// 0 to 1 along its bar; true if that changed something
    fn put(self, s: &mut Settings, share: f32) -> bool {
        let ((a, b, step), v) = (self.range(), self.of(s));
        let to = (a + ((share.clamp(0.0, 1.0) * (b - a) as f32 / step as f32).round() as u32) * step).min(b);
        let new = *v != to;
        *v = to;
        new
    }
    fn share(self, s: &Settings) -> f32 { let (a, b, _) = self.range(); ((*self.of(&mut s.clone())).clamp(a, b) - a) as f32 / (b - a) as f32 }
}

const FULL_SCREEN: &str = if cfg!(target_os = "macos") { "To‘liq ekran (Cmd+F)" } else { "To‘liq ekran (F11)" };

// ---------- keys or gamepad

/// What the player used last: the signs name its buttons
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub enum LastInput { #[default] Keys, Pad }

fn device(keys: Res<ButtonInput<KeyCode>>, mouse: Res<ButtonInput<MouseButton>>, moved: Res<AccumulatedMouseMotion>, pads: Query<&Gamepad>, mut last: ResMut<LastInput>) {
    let pad = pads.iter().any(|g| g.get_just_pressed().next().is_some() || g.left_stick().length() > 0.4 || g.right_stick().length() > 0.4);
    let now = if pad { LastInput::Pad } else if keys.get_just_pressed().next().is_some() || mouse.get_just_pressed().next().is_some() || moved.delta.length() > 6.0 { LastInput::Keys } else { return };
    if *last != now { *last = now; }
}

/// The words of a sign with the buttons of the gamepad instead of the keys
pub fn keyed(text: &str, last: LastInput) -> String {
    const NAMES: [(&str, &str); 7] = [("E: ", "D-pad o‘ng: "), ("F: ", "Y: "), ("X: ", "D-pad chap: "), ("R: ", "D-pad past: "), ("X ni ", "D-pad chapni "), ("R ni ", "D-pad pastni "), ("R bilan ", "D-pad past bilan ")];
    if last == LastInput::Keys { return text.into(); }
    let (mut out, mut rest, mut fresh) = (String::new(), text, true);
    while let Some(c) = rest.chars().next() {
        if fresh && let Some((a, b)) = NAMES.iter().find(|n| rest.starts_with(n.0)) { out += b; rest = &rest[a.len()..]; continue; }
        out.push(c);
        fresh = c == ' ';
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// A button that must be held for a while, so that nothing is lost by a slip: what it says and how far it is
#[derive(Resource, Default)]
pub struct Holding { text: &'static str, share: f32, age: f32 }
impl Holding { pub fn show(&mut self, text: &'static str, share: f32) { (self.text, self.share, self.age) = (text, share, 0.0); } }

// ---------- menu

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page { Main, Cars, Settings, Missions, Report, Update, Controls, Credits }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Field { Name, Address }

#[derive(Component, Clone, PartialEq, Debug)]
enum Act { Alone, Host, Join(SocketAddr), JoinTyped, Cars, Car(String), Look, Edit(Field), Settings, Missions, Back, Resume, Map, Leave, Quit, Quality, Scale, Full, Sync, Invert, Middle, Station, Slide(Knob), Blood, Swear, Bench, Update, Fetch, Stop, Controls, Credits }

#[derive(Resource)]
pub struct Menu { page: Page, edit: Option<Field>, note: String, fresh: bool, found: Vec<Found>, finder: Option<Finder>, since: f32, news: News, told: bool,
    /// the chosen button, how many there are, where the second column begins, and the one chosen on the main page before; MAX: not chosen yet
    focus: usize, many: usize, split: usize, last: usize, /// asked for by keys or gamepad, and which way
    press: Option<(Act, i32)>, repeat: f32, drag: Option<(Knob, bool)>, /// how far the list is rolled, and whether it follows the chosen button
    roll: f32, follow: bool, /// the game goes on in the next frame, so that the button does nothing in it
    wake: bool }
impl Menu {
    fn go(&mut self, to: Page) {
        if self.page == Page::Main { self.last = self.focus; }
        self.focus = if to == Page::Main { self.last } else { usize::MAX };
        (self.page, self.fresh, self.roll, self.drag) = (to, true, 0.0, None);
    }
}
/// The place of a button in the order of the arrows
#[derive(Component, Clone, Copy)]
struct Spot(usize);
#[derive(Component)]
struct Track(Knob);
#[derive(Component)]
struct List;

/// Something else fills the screen, such as the garage: the signs of the street are hidden, the mouse is free
#[derive(Resource, Default)]
pub struct Cover(pub bool);

/// What the mouse does with a button
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Touch { None, Over, Pressed }

fn touch(w: Query<&Window, With<PrimaryWindow>>, mouse: Res<ButtonInput<MouseButton>>, mut all: Query<(&ComputedNode, &UiGlobalTransform, Option<&CalculatedClip>, &mut Touch)>) {
    let at = w.single().ok().and_then(Window::physical_cursor_position);
    for (node, place, clip, mut t) in &mut all {
        let over = at.is_some_and(|p| node.contains_point(*place, p) && clip.is_none_or(|c| c.rects().is_some_and(|r| r.iter().all(|r| r.rect.contains(r.world_to_clip_local.transform_point2(p))))));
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
/// Under a page of the menu: the city behind it must not disturb reading
const SHEET: Color = Color::srgba(0.03, 0.045, 0.07, 0.94);
const ROW: Color = Color::srgba(1.0, 1.0, 1.0, 0.075);
pub const DIM: Color = Color::srgba(1.0, 1.0, 1.0, 0.62);
/// Behind the words over the picture, which may be as bright as snow, and the quieter words on it
pub const PILL: Color = Color::srgba(0.03, 0.045, 0.07, 0.58);
pub const SOFT: Color = Color::srgba(1.0, 1.0, 1.0, 0.84);
pub fn pill() -> Node { Node { padding: UiRect::axes(px(12), px(6)), border_radius: BorderRadius::all(px(6)), ..default() } }
const CREDITS: &str = "Xarita: © OpenStreetMap hissadorlari (ODbL), Overture Maps Foundation, Microsoft ML Buildings. Mashinalar: Chevrolet Cobalt LTZ, uzb_rx7; Daewoo Tico, Jamshidbek; Daewoo Nexia 2, Q.SARDOR; Ônibus elétrico Torino BYD, lael.eugenio; JAWA mototsikli (Motorcycle Custom Bike), kreems (Sketchfab), CC BY 4.0; teleminora: Tashkent Tower 2.0, nuraliblender (Sketchfab), CC BY 4.0; qolganlari o‘yin uchun chizilgan. Odamlar: Microsoft Rocketbox (MIT). Teksturalar: Poly Haven (CC0). Shriftlar: Golos Text, Oswald, Unbounded (OFL).";

pub fn short(name: &str) -> String { name.replace(['ʻ', 'ʼ'], "‘") }
fn about(k: &shared::physics::Entry) -> String { if k.top > 0.0 { format!("{}, eng yuqori tezlik {:.0} km/soat", k.r#type, k.top) } else { k.r#type.clone() } }
pub fn font(face: &Face, size: f32) -> TextFont { TextFont { font: FontSource::Handle(face.0.clone()), font_size: FontSize::Px(size), ..default() } }

pub struct UiPlugin;
impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<Mode>().init_resource::<Cover>().init_resource::<LastInput>().init_resource::<Holding>()
            .insert_resource(Menu { page: Page::Main, edit: None, note: String::new(), fresh: true, found: Vec::new(), finder: None, since: 0.0, news: News::Nothing, told: false, focus: usize::MAX, many: 0, split: 0, last: usize::MAX, press: None, repeat: 0.0, drag: None, roll: 0.0, follow: false, wake: false })
            .add_systems(PreUpdate, device.after(bevy::input::InputSystems))
            .add_systems(crate::boot::Curtain, (setup, |w: Query<&Window, With<PrimaryWindow>>, mut scale: ResMut<UiScale>| if let Ok(w) = w.single() { scale.0 = by_height(w); }))
            .add_systems(Startup, hud_setup)
            .add_systems(Update, (loading.run_if(in_state(Mode::Loading)), typing, keys, touch, hover, steer, clicks, news, search, joining.run_if(in_state(Mode::Joining)), link.run_if(in_state(Mode::Playing)), draw, light, roll).chain())
            .add_systems(OnEnter(Mode::Playing), curtain)
            .add_systems(Update, lift)
            .add_systems(Update, (window, cursor, hud, tags, edges));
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
    let mut slots = [Entity::PLACEHOLDER; 3];
    commands.spawn((GlobalZIndex(5), Node { position_type: PositionType::Absolute, width: percent(100), top: px(22), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() })).with_children(|p| for s in &mut slots { *s = p.spawn(Node::default()).id(); });
    let [goal, strip, tip] = slots;
    commands.insert_resource(Top { goal, strip, tip });
}
/// One column at the top: the goal of a mission, the metro and a tip stand under each other, however tall they are
#[derive(Resource)]
pub struct Top { pub goal: Entity, pub strip: Entity, pub tip: Entity }

/// Signs at the left or the right edge, so many units from it; on a wide screen they can stay in the middle 16:9
#[derive(Component, Clone, Copy)]
pub enum Edge { Left(f32), Right(f32) }
fn edges(settings: Res<Settings>, w: Query<&Window, With<PrimaryWindow>>, scale: Res<UiScale>, mut all: Query<(&Edge, &mut Node)>) {
    let Ok(w) = w.single() else { return };
    let aside = if settings.middle { ((w.width() - w.height() * 16.0 / 9.0) / 2.0 / scale.0).max(0.0).round() } else { 0.0 };
    for (e, mut n) in &mut all { match *e { Edge::Left(x) => { let to = px(x + aside); if n.left != to { n.left = to; } } Edge::Right(x) => { let to = px(x + aside); if n.right != to { n.right = to; } } } }
}

fn loading(mut looks: ResMut<Looks>, loading: Res<Loading>, painted: Res<Painted>, warm: Res<Warm>, time: Res<Time<Real>>, mut bar: Query<&mut Node, With<Bar>>, mut next: ResMut<NextState<Mode>>, mut calm: Local<f32>, mut waited: Local<f32>) {
    let ready = loading.done() && painted.0 && looks.begun();
    for mut b in &mut bar { b.width = percent(loading.share() * 85.0 + if ready { (*calm * 20.0).min(15.0) } else { 0.0 }); }
    // the first pictures are drawn behind this screen, so that every shader is ready before the player sees the city
    // a slow driver may need minutes for its first shaders: after one minute the rest is made while the game is on
    if ready { *waited += time.delta_secs().min(0.5); }
    if ready && (warm.waiting() == 0 || *waited > 60.0) { *calm += time.delta_secs().min(0.1); } else { *calm = 0.0; }
    if *calm < 0.75 { return; }
    next.set(Mode::Menu); // `lift` takes the screen away
    crate::trouble::shown();
    let [was, now] = crate::bc::saved();
    info!("pictures so far: {} MB, {} MB as they are kept", was >> 20, now >> 20);
}

/// Before the first picture of a game a dark screen, until everything around the player is there
fn curtain(mut commands: Commands, face: Res<Face>, root: Query<Entity, With<LoadingRoot>>) {
    if !root.is_empty() { return; }
    commands.spawn((LoadingRoot, GlobalZIndex(50), BackgroundColor(Color::srgb(0.02, 0.03, 0.05)), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, justify_content: JustifyContent::End, padding: UiRect::all(px(64)), row_gap: px(14), ..default() }))
        .with_children(|p| { p.spawn((Text::new("Tashkent Stories"), font(&face, 64.0))); p.spawn((Text::new("Ko‘chaga chiqyapmiz"), font(&face, 20.0), TextColor(DIM))); });
}
/// The dark screen goes when what stood before the camera for the shaders is gone, and in a game when the streets, the
/// vehicles and their shaders are ready and the player stands where they begin
fn lift(mut commands: Commands, mode: Res<State<Mode>>, time: Res<Time<Real>>, start: Option<Res<Start>>, bench: Res<Bench>, loading: Res<Loading>, town: Res<Town>, warm: Res<Warm>, me: Option<Res<Me>>, eye: Res<crate::city::Eye>, cars: Query<(Entity, &Ride, &crate::garage::Shown)>, root: Query<Entity, With<LoadingRoot>>, mut calm: Local<u32>, mut waited: Local<f32>, mut was: Local<Mode>) {
    if *was != *mode.get() { (*was, *calm, *waited) = (*mode.get(), 0, 0.0); }
    if root.is_empty() || *was == Mode::Loading { return; }
    *waited += time.delta_secs().min(2.0);
    let ready = match *was {
        Mode::Playing => {
            // the own car first; the others may take a little longer
            let bare = me.is_some_and(|m| cars.get(m.own).is_ok_and(|c| !c.2.dressed)) || *waited < 5.0 && cars.iter().any(|(_, r, s)| !s.dressed && r.vehicle.place.as_vec3().distance(eye.0) < 50.0);
            let (shaders, streets) = (warm.waiting(), loading.ready(&town, eye.0.xz(), 150.0));
            debug!("dark for {:.1} s: vehicle missing {bare}, {shaders} shaders, streets {streets}", *waited);
            !bare && shaders == 0 && streets || *waited > 12.0
        }
        _ => start.is_none() || bench.on,
    };
    *calm = if ready { *calm + 1 } else { 0 };
    if *calm < 4 { return; }
    if *was == Mode::Playing { info!("the street is shown after {:.1} s", *waited); }
    for e in &root { commands.entity(e).despawn(); }
}

fn typing(mut events: MessageReader<KeyboardInput>, mut menu: ResMut<Menu>, mut settings: ResMut<Settings>, mode: Res<State<Mode>>, mut keys: ResMut<ButtonInput<KeyCode>>) {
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
        if menu.edit.is_none() { settings.save(); for k in [KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Escape] { keys.clear_just_pressed(k); } break; }
    }
    if *mode.get() == Mode::Playing { menu.edit = None; }
}

fn keys(mut keys: ResMut<ButtonInput<KeyCode>>, pads: Query<&Gamepad>, mode: Res<State<Mode>>, mut paused: ResMut<Paused>, mut menu: ResMut<Menu>, mut settings: ResMut<Settings>) {
    // a Mac keeps F11 for itself, there it is Cmd+F; F alone gets into a car
    let full = keys.just_pressed(KeyCode::F11) || cfg!(target_os = "macos") && keys.any_pressed([KeyCode::SuperLeft, KeyCode::SuperRight]) && keys.just_pressed(KeyCode::KeyF);
    if full {
        keys.clear_just_pressed(KeyCode::KeyF);
        settings.full_screen = !settings.full_screen; settings.save(); menu.fresh = true;
    }
    let fetching = matches!(menu.news, News::Fetching(_)) && menu.page == Page::Update;
    let open = *mode.get() == Mode::Menu || *mode.get() == Mode::Playing && paused.0;
    if !fetching && (keys.just_pressed(KeyCode::Escape) || open && pads.iter().any(|p| p.just_pressed(GamepadButton::East))) || pads.iter().any(|p| p.just_pressed(GamepadButton::Start)) {
        keys.clear_just_pressed(KeyCode::Escape);
        if menu.page != Page::Main { menu.go(Page::Main); settings.save(); } else if *mode.get() == Mode::Playing { paused.0 = !paused.0; }
        menu.fresh = true;
    }
}

/// Arrows, cross or stick choose a button, Enter or A presses it; sideways a value changes
fn steer(time: Res<Time<Real>>, keys: Res<ButtonInput<KeyCode>>, mouse: Res<ButtonInput<MouseButton>>, pads: Query<&Gamepad>, w: Query<&Window, With<PrimaryWindow>>, mut menu: ResMut<Menu>, mut settings: ResMut<Settings>, all: Query<(&Spot, &Act)>, tracks: Query<(&Track, &ComputedNode, &UiGlobalTransform)>) {
    if let Some((k, taken)) = menu.drag {
        if !mouse.pressed(MouseButton::Left) { menu.drag = None; settings.save(); }
        else if let (Some(c), Some((_, n, t))) = (w.single().ok().and_then(Window::physical_cursor_position), tracks.iter().find(|t| t.0.0 == k)) && n.size().x > 0.0 {
            let share = t.inverse().transform_point2(c).x / n.size().x + 0.5;
            // a click on the words beside the bar changes nothing
            if !taken && !(-0.1..=1.1).contains(&share) { menu.drag = None; return; }
            menu.drag = Some((k, true));
            if k.put(&mut settings, share) { menu.fresh = true; }
        }
        return;
    }
    if all.is_empty() || menu.edit.is_some() { return; }
    let key = |k: KeyCode| keys.pressed(k) || keys.just_pressed(k); // a slow picture may hold both, down and up
    let pad = |b: GamepadButton, x: f32, y: f32| pads.iter().any(|g| g.pressed(b) || g.left_stick().dot(Vec2::new(x, y)) > 0.6);
    let way = if key(KeyCode::ArrowUp) || pad(GamepadButton::DPadUp, 0.0, 1.0) { (-1, false) } else if key(KeyCode::ArrowDown) || pad(GamepadButton::DPadDown, 0.0, -1.0) { (1, false) }
        else if key(KeyCode::ArrowLeft) || pad(GamepadButton::DPadLeft, -1.0, 0.0) { (-1, true) } else if key(KeyCode::ArrowRight) || pad(GamepadButton::DPadRight, 1.0, 0.0) { (1, true) } else { (0, false) };
    if way.0 == 0 { menu.repeat = 0.0; } else if menu.repeat > 0.0 { menu.repeat -= time.delta_secs(); }
    let here = all.iter().find(|a| a.0.0 == menu.focus).map(|a| a.1.clone());
    if way.0 != 0 && menu.repeat <= 0.0 {
        menu.repeat = if menu.follow { 0.08 } else { 0.38 };
        menu.follow = true;
        let (by, side) = way;
        match here {
            Some(Act::Slide(k)) if side => { let (a, b, step) = k.range(); let s = k.share(&settings) + (by * step as i32) as f32 / (b - a) as f32; if k.put(&mut settings, s) { settings.save(); menu.fresh = true; } }
            Some(a @ (Act::Quality | Act::Scale | Act::Full | Act::Sync | Act::Invert | Act::Middle | Act::Blood | Act::Look)) if side => menu.press = Some((a, by)),
            _ if side && menu.page == Page::Main && menu.split < menu.many => menu.focus = if by > 0 { menu.split } else { menu.split - 1 },
            _ if side && menu.page != Page::Cars => {}
            _ if menu.many < 2 => menu.roll += by as f32 * 60.0,
            _ => menu.focus = (menu.focus.min(menu.many - 1) as i32 + by).rem_euclid(menu.many as i32) as usize,
        }
        return;
    }
    if way.0 == 0 { menu.follow = false; }
    if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) || pads.iter().any(|g| g.just_pressed(GamepadButton::South)) { menu.press = here.filter(|a| !matches!(a, Act::Slide(_))).map(|a| (a, 1)); }
}

/// The wheel rolls the list, and the arrows take it along
fn roll(mut menu: ResMut<Menu>, wheel: Res<AccumulatedMouseScroll>, mut list: Query<(Entity, &ComputedNode, &UiGlobalTransform, &mut ScrollPosition), With<List>>, spots: Query<(&Spot, &ComputedNode, &UiGlobalTransform, &ChildOf)>) {
    let Ok((e, node, place, mut to)) = list.single_mut() else { return };
    if node.size().y <= 0.0 { return; }
    let unit = node.inverse_scale_factor();
    if wheel.delta.y != 0.0 { menu.roll -= wheel.delta.y.signum() * 60.0; }
    if menu.follow && let Some((_, n, t, _)) = spots.iter().find(|s| s.0.0 == menu.focus && s.3.parent() == e) {
        let (d, room) = ((t.translation.y - place.translation.y) * unit, (node.size().y - n.size().y) / 2.0 * unit);
        if d.abs() > room + 1.0 { menu.roll += d - d.signum() * room; }
    }
    let at = menu.roll.clamp(0.0, ((node.content_size().y - node.size().y) * unit).max(0.0));
    if menu.roll != at { menu.roll = at; }
    if to.y != at { to.y = at; }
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
    town: ResMut<'w, Town>,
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
    atlas: ResMut<'w, Atlas>,
}

impl Game<'_, '_> {
    fn enter(&mut self, n: usize) {
        // every player gets a street corner of their own around the square
        let (a, r) = (n as f64 * 2.4 + 0.5, if n == 0 { 60.0 } else { 70.0 + n as f64 * 16.0 });
        let [x, z] = self.at.0.or_else(|| self.save.shops.start()).unwrap_or([a.sin() * r, a.cos() * r]);
        self.town.need(x, z);
        self.clear();
        let look = self.settings.look.min(*FOLK as u8 - 1);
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
        self.menu.go(Page::Main);
        (self.menu.note, self.menu.focus) = (note.into(), usize::MAX);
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
    if bench.report.is_some() && g.menu.page != Page::Report && !bench.on && g.menu.note != "done" { g.menu.go(Page::Report); g.menu.note = "done".into(); }
    if std::mem::take(&mut g.menu.wake) { g.paused.0 = false; }
    let asked = g.menu.press.take();
    for (act, by) in buttons.iter().filter(|b| *b.0 == Touch::Pressed).map(|b| (b.1, 1)).chain(asked.iter().map(|a| (&a.0, a.1))) {
        let turn = |i: usize, n: usize| (i as i32 + by).rem_euclid(n as i32) as usize;
        g.menu.fresh = true;
        if !matches!(act, Act::Edit(_)) { g.menu.edit = None; }
        if !matches!(act, Act::Join(_) | Act::JoinTyped | Act::Host) { g.menu.note.clear(); }
        match act {
            Act::Alone => g.enter(0),
            Act::Host => g.host(),
            Act::Join(a) => g.join(*a),
            Act::JoinTyped => match shared::net::parse_address(&g.settings.address) { Some(a) => { g.settings.save(); g.join(a) } None => g.menu.note = "Manzilni yozing, masalan 192.168.1.10".into() },
            Act::Cars => g.menu.go(Page::Cars),
            Act::Car(id) => { g.save.take(id); g.trial.car = None; let k = g.save.garage.own().kind(); g.garage.get(k); }
            Act::Look => { g.settings.look = turn(g.settings.look as usize, *FOLK) as u8; let l = g.settings.look; g.looks.get(l, true); g.settings.save(); }
            Act::Edit(f) => g.menu.edit = Some(*f),
            Act::Settings => g.menu.go(Page::Settings),
            Act::Missions => g.menu.go(Page::Missions),
            Act::Update => g.menu.go(Page::Update),
            Act::Controls => g.menu.go(Page::Controls),
            Act::Credits => g.menu.go(Page::Credits),
            Act::Fetch => newer.fetch(),
            Act::Stop => newer.cancel(),
            Act::Back => { g.menu.go(Page::Main); bench.report = None; }
            Act::Resume => g.menu.wake = true,
            Act::Map => { g.menu.wake = true; g.atlas.wish = true; }
            Act::Leave => g.leave(""),
            Act::Quit => { g.settings.save(); exit.write(AppExit::Success); }
            Act::Quality => { let q = Level::ALL[turn(g.settings.quality as usize, 4)]; g.settings.quality = q; g.quality.0 = q; g.settings.save(); crate::memory::forget(); }
            Act::Scale => { const S: [u32; 6] = [0, 100, 85, 75, 65, 50]; let i = S.iter().position(|s| *s == g.settings.scale).unwrap_or(0); g.settings.scale = S[turn(i, S.len())]; g.settings.save(); }
            Act::Full => { g.settings.full_screen = !g.settings.full_screen; g.settings.save(); }
            Act::Sync => { g.settings.sync = !g.settings.sync; g.settings.save(); }
            Act::Invert => { g.settings.invert = !g.settings.invert; g.settings.save(); }
            Act::Middle => { g.settings.middle = !g.settings.middle; g.settings.save(); }
            Act::Station => { g.settings.station = crate::radio::next(g.settings.station, false); g.settings.save(); }
            Act::Slide(k) => g.menu.drag = Some((*k, false)),
            Act::Blood => { g.settings.blood = !g.settings.blood; g.settings.save(); }
            Act::Swear => { g.settings.swear = !g.settings.swear; g.settings.save(); }
            Act::Bench => { bench.begin(); g.menu.go(Page::Main); }
        }
    }
}

/// Tells of a new version once, in the menu and never while driving
fn news(mode: Res<State<Mode>>, bench: Res<Bench>, newer: Res<Newer>, mut menu: ResMut<Menu>, settings: Res<Settings>, mut save: ResMut<Save>, mut exit: MessageWriter<AppExit>, mut said: Local<bool>, mut word: Local<&'static str>) {
    let now = newer.state();
    if *mode.get() == Mode::Playing && now == News::Found && !menu.told && !*said && save.note.is_none() { *said = true; save.note = Some("O‘yinning yangi versiyasi chiqdi. Bosh menyuda yangilash mumkin"); }
    if *mode.get() != Mode::Menu || bench.on { return; }
    if *word != newer.word() { *word = newer.word(); menu.fresh |= menu.page == Page::Main && menu.edit.is_none(); }
    if now == News::Found && !menu.told && menu.page == Page::Main && menu.edit.is_none() { menu.told = true; menu.go(Page::Update); }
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
        _ if g.menu.since > 6.0 => g.leave("Javob yo‘q. Manzilni tekshiring; o‘yin ochgan kompyuterda xavfsizlik devori (Firewall) ruxsat bergan bo‘lsin va ikkala o‘yin bir xil versiyada bo‘lsin"),
        _ => {}
    }
}

fn link(mut g: Game, time: Res<Time<Real>>) {
    let Some(link) = g.net.client.as_ref().map(Client::link) else { return };
    if link == Link::Playing { g.menu.since = 0.0; return; }
    g.menu.since += time.delta_secs();
    if link == Link::Closed { g.leave("O‘yin ochgan o‘yinchi chiqib ketdi"); } else if link == Link::Full { g.leave("O‘yin to‘la"); } else if g.menu.since > 20.0 { g.leave("Aloqa uzildi"); }
}

fn draw(mut commands: Commands, mode: Res<State<Mode>>, mut menu: ResMut<Menu>, settings: Res<Settings>, paused: Res<Paused>, net: Res<Net>, bench: Res<Bench>, newer: Res<Newer>, missions: Res<Show>, save: Res<Save>, trial: Res<Trial>, (face, last): (Res<Face>, Res<LastInput>), old: Query<Entity, With<MenuRoot>>, mut was: Local<(Option<Mode>, bool, bool, LastInput)>) {
    let now = (Some(*mode.get()), paused.0, bench.on, *last);
    if !menu.fresh && *was == now { return; }
    if (was.0, was.1, was.2) != (now.0, now.1, now.2) && menu.page == Page::Main { menu.focus = usize::MAX; }
    (*was, menu.fresh) = (now, false);
    for e in &old { commands.entity(e).despawn(); }
    let playing = *mode.get() == Mode::Playing;
    if *mode.get() == Mode::Loading || playing && !paused.0 || bench.on { return; }

    // the order in which they are made is the order of the arrows
    let (count, main, split) = (Cell::new(0), Cell::new(None), Cell::new(usize::MAX));
    let spot = |strong: bool| { let i = count.get(); count.set(i + 1); if strong && main.get().is_none() { main.set(Some(i)); } Spot(i) };
    let row = || Node { min_height: px(44), padding: UiRect::axes(px(16), px(8)), border: UiRect::all(px(2)), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, border_radius: BorderRadius::all(px(6)), column_gap: px(16), flex_shrink: 0.0, ..default() };
    let button = |p: &mut ChildSpawnerCommands, act: Act, label: &str, value: Option<String>, strong: bool| {
        p.spawn((Touch::None, act, spot(strong), BorderColor::all(Color::NONE), BackgroundColor(if strong { ACCENT } else { ROW }), row()))
            .with_children(|p| {
                p.spawn((Text::new(label), font(&face, 19.0), TextColor(if strong { Color::BLACK } else { Color::WHITE })));
                if let Some(v) = value { p.spawn((Text::new(v), font(&face, 17.0), TextColor(if strong { Color::BLACK } else { ACCENT }))); }
            });
    };
    let pair = |p: &mut ChildSpawnerCommands, two: [(Act, &str); 2]| { p.spawn(Node { column_gap: px(8), ..default() }).with_children(|p| for (act, label) in two {
        p.spawn((Touch::None, act, spot(false), BorderColor::all(Color::NONE), BackgroundColor(ROW), Node { flex_basis: px(0), flex_grow: 1.0, justify_content: JustifyContent::Center, ..row() })).with_children(|p| { p.spawn((Text::new(label), font(&face, 19.0))); });
    }); };
    let slider = |p: &mut ChildSpawnerCommands, k: Knob, label: &str| {
        let v = *k.of(&mut settings.clone());
        p.spawn((Touch::None, Act::Slide(k), spot(false), BorderColor::all(Color::NONE), BackgroundColor(ROW), row())).with_children(|p| {
            p.spawn((Text::new(label), font(&face, 19.0)));
            p.spawn(Node { align_items: AlignItems::Center, column_gap: px(12), flex_shrink: 0.0, ..default() }).with_children(|p| {
                p.spawn((Track(k), BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.16)), Node { width: px(130), height: px(8), border_radius: BorderRadius::all(px(4)), ..default() })).with_children(|p| { p.spawn((BackgroundColor(ACCENT), Node { width: percent(k.share(&settings) * 100.0), height: percent(100), border_radius: BorderRadius::all(px(4)), ..default() })); });
                p.spawn(Node { width: px(54), justify_content: JustifyContent::End, ..default() }).with_children(|p| { p.spawn((Text::new(if k == Knob::Fov { format!("{v}°") } else { format!("{v} %") }), font(&face, 17.0), TextColor(ACCENT))); });
            });
        });
    };
    let small = |p: &mut ChildSpawnerCommands, t: &str| { p.spawn((Text::new(t), font(&face, 15.0), TextColor(DIM))); };
    let head = |p: &mut ChildSpawnerCommands, t: &str| { p.spawn((Text::new(t), font(&face, 16.0), TextColor(DIM), Node { margin: UiRect::new(px(2), px(0), px(6), px(0)), ..default() })); };
    let entry = |p: &mut ChildSpawnerCommands, f: Field, hint: &str, text: &str| {
        let on = menu.edit == Some(f);
        let shown = if on { format!("{text}|") } else if text.is_empty() { hint.into() } else { text.to_string() };
        p.spawn((Touch::None, Act::Edit(f), spot(false), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)), BorderColor::all(if on { ACCENT } else { ROW }),
            Node { height: px(44), flex_grow: 1.0, flex_shrink: 0.0, padding: UiRect::horizontal(px(16)), align_items: AlignItems::Center, border: UiRect::all(px(2)), border_radius: BorderRadius::all(px(6)), ..default() }))
            .with_children(|p| { p.spawn((Text::new(shown), font(&face, 19.0), TextColor(if text.is_empty() && !on { DIM } else { Color::WHITE }))); });
    };
    let list = |high: f32| (List, ScrollPosition::default(), Node { flex_direction: FlexDirection::Column, row_gap: px(8), max_height: px(high), overflow: Overflow::scroll_y(), ..default() });
    let two = || Node { column_gap: px(28), ..default() };
    let half = || Node { flex_direction: FlexDirection::Column, row_gap: px(8), flex_basis: px(0), flex_grow: 1.0, ..default() };
    let yes = |on: bool| Some(if on { "Ha" } else { "Yo‘q" }.to_string());

    let own = trial.own(&save);
    let car = short(&KINDS[own.kind() as usize].entry.name);

    commands.spawn((MenuRoot, GlobalZIndex(20), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), align_items: AlignItems::Center, padding: UiRect::left(percent(6)), ..default() })).with_children(|p| { p.spawn(Node { max_height: percent(94), column_gap: px(16), ..default() }).with_children(|p| {
        p.spawn((BackgroundColor(SHEET), Node { width: px(match menu.page { Page::Report => 640, Page::Cars => 760, Page::Settings => 960, Page::Controls => 1040, Page::Credits => 640, _ => 520 }), flex_direction: FlexDirection::Column, padding: UiRect::all(px(28)), row_gap: px(10), border_radius: BorderRadius::all(px(12)), overflow: Overflow::clip(), ..default() })).with_children(|p| {
            p.spawn((Text::new(match menu.page { Page::Settings => "Sozlamalar", Page::Missions => "Missiyalar", Page::Cars => "Mashinalarim", Page::Report => "Tezlik natijasi", Page::Update => "Yangi versiya", Page::Controls => "Boshqaruv", Page::Credits => "Mualliflar", _ if playing => "Pauza", _ => "Tashkent Stories" }), font(&face, 38.0)));
            match menu.page {
                Page::Report => { small(p, bench.report.as_deref().unwrap_or("")); button(p, Act::Back, "Orqaga", None, true); }
                Page::Update => {
                    let new = newer.new();
                    let (v, size) = new.as_ref().map_or_else(Default::default, |n| (update::written(n.version), n.size));
                    p.spawn((Text::new(format!("Yangi versiya chiqdi: {v}. Sizda {}. O‘yinni yangilash kerak: tugmani bosing, qolganini o‘yin o‘zi qiladi.", update::written(update::mine()))), font(&face, 19.0)));
                    if let Some(n) = &new && !n.notes.is_empty() { small(p, &short(&n.notes)); }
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
                        p.spawn((Touch::None, Act::Car(c.id.clone()), spot(false), BorderColor::all(Color::NONE), BackgroundColor(if on { ACCENT } else { ROW }), Node { height: px(38), padding: UiRect::horizontal(px(10)), border: UiRect::all(px(2)), align_items: AlignItems::Center, column_gap: px(9), border_radius: BorderRadius::all(px(6)), ..default() })).with_children(|p| {
                            p.spawn((BackgroundColor(Color::srgb_u8(s.colour[0], s.colour[1], s.colour[2])), BorderColor::all(Color::srgba(0.5, 0.5, 0.5, 0.6)), Node { width: px(18), height: px(18), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(3)), ..default() }));
                            p.spawn((Text::new(short(&KINDS[c.kind() as usize].entry.name)), font(&face, 16.0), TextColor(if on { Color::BLACK } else { Color::WHITE })));
                        });
                    });
                    small(p, "Tanlagan mashinangiz piyoda R tugmasi bilan chaqirganingizda keladi. Yangi mashina, rang va tyuning shahardagi garajlarda: kichik xaritada feruza nuqta, eshigi oldida E tugmasi.");
                    button(p, Act::Back, "Tayyor", None, true);
                }
                Page::Settings => {
                    p.spawn(two()).with_children(|p| {
                        p.spawn(half()).with_children(|p| {
                            head(p, "Tasvir");
                            button(p, Act::Quality, "Sifat", Some(settings.quality.name().into()), false);
                            button(p, Act::Scale, "Tasvir o‘lchami", Some(if settings.scale == 0 { "Avtomatik".into() } else { format!("{} %", settings.scale) }), false);
                            button(p, Act::Full, FULL_SCREEN, yes(settings.full_screen), false);
                            button(p, Act::Sync, "Ekran bilan bir maromda (VSync)", yes(settings.sync), false);
                            slider(p, Knob::Fov, "Ko‘rish burchagi");
                            slider(p, Knob::Hud, "Yozuvlar o‘lchami");
                            button(p, Act::Middle, "Yozuvlar ekran o‘rtasida (16:9)", yes(settings.middle), false);
                            button(p, Act::Blood, "Qon", yes(settings.blood), false);
                            button(p, Act::Swear, "So‘kinish", yes(settings.swear), false);
                            if !playing { button(p, Act::Bench, "Tezlikni o‘lchash", Some("1,5 daqiqa".into()), false); }
                        });
                        p.spawn(half()).with_children(|p| {
                            head(p, "Ovoz");
                            slider(p, Knob::Volume, "Umumiy");
                            slider(p, Knob::Effects, "Effektlar");
                            slider(p, Knob::Engines, "Mashinalar");
                            slider(p, Knob::Voice, "Do‘stlar ovozi");
                            slider(p, Knob::Radio, "Mashina radiosi");
                            button(p, Act::Station, "Stansiya (mashinada Q)", Some(short(crate::radio::name(settings.station))), false);
                            head(p, "Boshqaruv");
                            slider(p, Knob::Mouse, "Sichqoncha tezligi");
                            slider(p, Knob::Pad, "Gamepad tezligi");
                            slider(p, Knob::Aim, "Nishondagi tezlik");
                            button(p, Act::Invert, "Yuqori va past teskari", yes(settings.invert), false);
                        });
                    });
                    button(p, Act::Back, "Orqaga", None, true);
                }
                Page::Controls => {
                    p.spawn(two()).with_children(|p| for side in &KEYS {
                        p.spawn(half()).with_children(|p| for (title, rows) in side.iter() {
                            p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(3), ..default() }).with_children(|p| {
                                p.spawn((Text::new(*title), font(&face, 17.0), TextColor(ACCENT), Node { margin: UiRect::bottom(px(3)), ..default() }));
                                for (key, pad, what) in rows.iter() {
                                    let key = if *last == LastInput::Pad { pad } else { key };
                                    if key.is_empty() { continue; }
                                    p.spawn(Node { column_gap: px(12), ..default() }).with_children(|p| {
                                        p.spawn(Node { width: px(170), flex_shrink: 0.0, ..default() }).with_children(|p| { p.spawn((Text::new(*key), font(&face, 16.0))); });
                                        p.spawn((Text::new(*what), font(&face, 16.0), TextColor(SOFT)));
                                    });
                                }
                            });
                        });
                    });
                    button(p, Act::Back, "Orqaga", None, true);
                }
                Page::Credits => {
                    p.spawn((Text::new("Tashkent Stories"), font(&face, 19.0)));
                    for part in CREDITS.split_inclusive(". ").flat_map(|s| s.split_inclusive("; ")) { p.spawn((Text::new(part.trim()), font(&face, 16.0), TextColor(SOFT))); }
                    button(p, Act::Back, "Orqaga", None, true);
                }
                Page::Missions => {
                    small(p, &format!("Bajarilgan: {} / {}. Pul: {}. Missiyani to‘xtatish uchun X ni bosib turing.", missions.board.iter().filter(|b| b.3 == 2).count(), missions.board.len(), som(missions.money)));
                    p.spawn(list(560.0)).with_children(|p| for (title, who, right, state) in &missions.board {
                        p.spawn((BackgroundColor(ROW), Node { min_height: px(46), flex_shrink: 0.0, padding: UiRect::axes(px(16), px(7)), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, border_radius: BorderRadius::all(px(6)), column_gap: px(14), ..default() })).with_children(|p| {
                            p.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|p| { p.spawn((Text::new(title), font(&face, 18.0), TextColor(if *state == 0 { DIM } else { Color::WHITE }))); p.spawn((Text::new(who), font(&face, 14.0), TextColor(DIM))); });
                            p.spawn((Text::new(right), font(&face, 15.0), TextColor(if *state == 2 { DIM } else { ACCENT })));
                        });
                    });
                    button(p, Act::Back, "Orqaga", None, true);
                }
                Page::Main if playing => {
                    if net.host.is_some() {
                        let list: Vec<_> = shared::net::my_addresses().iter().map(|a| a.to_string()).collect();
                        small(p, &format!("Do‘stlaringiz o‘yinni ro‘yxatda ko‘radi yoki shu manzilni yozadi: {}", if list.is_empty() { "tarmoq topilmadi".into() } else { list.join(", ") }));
                    }
                    button(p, Act::Resume, "Davom etish", None, true);
                    button(p, Act::Map, "Xarita", Some("M".into()), false);
                    button(p, Act::Cars, "Mashinalarim", Some(car.clone()), false);
                    button(p, Act::Missions, "Missiyalar", Some(som(missions.money)), false);
                    button(p, Act::Settings, "Sozlamalar", None, false);
                    button(p, Act::Controls, "Boshqaruv", None, false);
                    pair(p, [(Act::Leave, "Bosh menyu"), (Act::Quit, "O‘yindan chiqish")]);
                }
                Page::Main => {
                    let busy = *mode.get() == Mode::Joining;
                    small(p, "Ismingiz, qahramon va mashina");
                    entry(p, Field::Name, "Ism", &settings.name);
                    if busy { button(p, Act::Leave, "Bekor qilish", None, true); } else {
                        let w = &WHO[settings.look as usize % WHO.len()];
                        button(p, Act::Look, "Qahramon", Some(short(&format!("{}, {}", w.name, w.about))), false);
                        button(p, Act::Cars, "Mashinalarim", Some(car.clone()), false);
                        if let Some(n) = newer.new() { button(p, Act::Update, "Yangi versiya chiqdi", Some(update::written(n.version)), false); }
                        head(p, "O‘yin");
                        button(p, Act::Host, "O‘yin ochish", Some("lokal tarmoq".into()), true);
                        button(p, Act::Alone, "Yakka o‘ynash", None, false);
                        head(p, "Boshqa");
                        pair(p, [(Act::Settings, "Sozlamalar"), (Act::Controls, "Boshqaruv")]);
                        pair(p, [(Act::Credits, "Mualliflar"), (Act::Quit, "Chiqish")]);
                    }
                    if !menu.note.is_empty() && menu.note != "done" { p.spawn((Text::new(menu.note.clone()), font(&face, 16.0), TextColor(ACCENT))); }
                    p.spawn((Text::new(format!("Versiya {}, {}. Xarita: © OpenStreetMap hissadorlari", env!("CARGO_PKG_VERSION"), newer.word())), font(&face, 13.0), TextColor(DIM)));
                }
            }
        });
        if menu.page == Page::Main && *mode.get() == Mode::Menu {
            split.set(count.get());
            p.spawn((BackgroundColor(SHEET), Node { width: px(420), flex_direction: FlexDirection::Column, padding: UiRect::all(px(24)), row_gap: px(10), border_radius: BorderRadius::all(px(12)), overflow: Overflow::clip(), ..default() })).with_children(|p| {
                p.spawn((Text::new("Tarmoqdagi o‘yinlar"), font(&face, 24.0)));
                if menu.found.is_empty() { small(p, "Hozircha topilmadi, qidirilmoqda"); }
                else { p.spawn(list(356.0)).with_children(|p| for f in &menu.found { button(p, Act::Join(f.addr), &f.name, Some(format!("{}/{}   {}", f.players, f.most, f.addr.ip())), false); }); }
                small(p, "Ro‘yxatda ko‘rinmasa, manzilini yozing");
                p.spawn(Node { column_gap: px(8), ..default() }).with_children(|p| { entry(p, Field::Address, "IP manzil", &settings.address); button(p, Act::JoinTyped, "Qo‘shilish", None, false); });
            });
        }
    }); });
    (menu.many, menu.split) = (count.get(), split.get());
    if menu.focus >= menu.many { menu.focus = if menu.page == Page::Settings { 0 } else { main.get().unwrap_or(0) }; }
}

/// The table of keys: two columns of groups; key, button of the gamepad, what it does
type Group = (&'static str, &'static [(&'static str, &'static str, &'static str)]);
const KEYS: [&[Group]; 2] = [&[
    ("Piyoda", &[("W A S D, strelkalar", "Chap stik", "yurish"), ("Sichqoncha", "O‘ng stik", "atrofga qarash"), ("Shift", "L3 yoki RT", "tez yugurish"), ("Alt yoki CapsLock", "", "sekin yurish"), ("Bo‘sh joy", "A", "sakrash"), ("F", "Y", "mashinaga o‘tirish"), ("R", "D-pad past", "mashinani chaqirish (qurol yashirilgan bo‘lsa)")]),
    ("Qurol", &[("1 – 6 yoki g‘ildirak", "LB va RB", "tanlash"), ("Q", "", "olish va yashirish"), ("O‘ng tugma", "LT", "nishonga olish"), ("Chap tugma", "RT", "otish, urish, uloqtirish"), ("R", "X", "o‘qlash"), ("E", "X", "qurolsiz: musht")]),
    ("Metro", &[("M, keyin Tab", "", "metro sxemasi"), ("E", "D-pad o‘ng", "bekat tanlab tez borish"), ("F", "Y", "vagonda o‘tirish va turish")]),
    ("Vertolyot va qayiq", &[("W va S", "RT va LT", "yuqori va past, qayiqda gaz"), ("A va D", "LB va RB", "burilish"), ("Strelkalar yoki 8 2 4 6", "Chap stik", "oldinga va yonga"), ("Chap tugmani bosib", "", "sichqoncha bilan boshqarish"), ("F", "Y", "o‘tirish, chiqish, havoda sakrash"), ("Bo‘sh joy", "A", "parashyutni ochish")]),
    ("Samolyot", &[("W va S", "RT va LT", "gaz va tormoz"), ("A va D", "Chap stik", "burilish"), ("Pastga va yuqoriga", "Chap stik", "tumshuqni ko‘tarish va tushirish")]),
], &[
    ("Mashinada", &[("W va S", "RT va LT", "gaz va tormoz"), ("A va D", "Chap stik", "rul"), ("Bo‘sh joy", "A", "qo‘l tormozi"), ("H", "L3", "signal"), ("Q", "D-pad yuqoriga", "radio stansiyasi"), ("V yoki C", "View", "kamera: orqadan, uzoqdan, kapotdan, haydovchi ko‘zidan"), ("R ni bosib turish", "D-pad pastni bosib turish", "yo‘lga qaytish"), ("F", "Y", "tushish"), ("1 – 6, Q", "", "faqat to‘pponcha kabi kalta qurol")]),
    ("Velosipedda", &[("W va S", "RT va LT", "pedal va tormoz"), ("Shift", "RT oxirigacha", "tez haydash, kuch tugaydi"), ("Bo‘sh joy", "A", "keskin tormoz"), ("H", "L3", "qo‘ng‘iroq")]),
    ("Missiya", &[("E", "D-pad o‘ng", "gaplashish va harakat"), ("X", "B", "suhbatni o‘tkazib yuborish"), ("X ni bosib turish", "D-pad chapni bosib turish", "missiyani to‘xtatish")]),
    ("Do‘stlar bilan", &[("N", "", "mikrofonni yoqish va o‘chirish"), ("B", "View", "Seyf: do‘kon"), ("E ni bosib turish", "D-pad o‘ngni bosib turish", "zaryad, do‘stni turg‘izish"), ("7 va 8", "", "dori va choy ichish"), ("Tab", "", "jadval")]),
    ("Do‘kon, uy, biznes", &[("E", "D-pad o‘ng", "eshigi oldida: kirish"), ("G", "", "xaltadagi somsani yeyish")]),
    ("Garaj", &[("E", "D-pad o‘ng", "eshigi oldida: ichkariga kirish"), ("Strelkalar, Enter", "D-pad, A", "tanlash va ochish"), ("Esc", "B", "orqaga")]),
    ("Umumiy", &[("M", "", "shahar xaritasi, nuqta qo‘ysangiz yo‘l ko‘rsatadi"), ("T", "D-pad yuqoriga, piyoda", "telefon: taksi, ish, kamera, bank"), ("Esc", "Start", "pauza"), (if cfg!(target_os = "macos") { "Fn+F3" } else { "F3" }, "", "tezlik ko‘rsatkichi"), (if cfg!(target_os = "macos") { "Cmd+F" } else { "F11" }, "", "to‘liq ekran")]),
]];

/// The mouse takes the choice along when it moves
fn hover(mut moved: MessageReader<CursorMoved>, mut menu: ResMut<Menu>, all: Query<(&Touch, &Spot)>) {
    if moved.read().count() == 0 { return; }
    if let Some((_, s)) = all.iter().find(|a| *a.0 != Touch::None) && menu.focus != s.0 { menu.focus = s.0; }
}
fn light(menu: Res<Menu>, mut all: Query<(&Spot, &Act, &mut BackgroundColor, &mut BorderColor)>) {
    for (s, act, mut back, mut edge) in &mut all {
        let on = s.0 == menu.focus;
        let strong = back.0 == ACCENT;
        if !strong && !matches!(act, Act::Edit(_)) { back.set_if_neq(BackgroundColor(if on { Color::srgba(1.0, 1.0, 1.0, 0.17) } else { ROW })); }
        let quiet = match act { Act::Edit(f) if menu.edit == Some(*f) => ACCENT, Act::Edit(_) => ROW, _ => Color::NONE };
        edge.set_if_neq(BorderColor::all(if on { Color::srgba(1.0, 1.0, 1.0, if strong { 0.95 } else { 0.6 }) } else { quiet }));
    }
}

fn by_height(w: &Window) -> f32 { (w.height() / 860.0).clamp(0.6, 3.0) }
fn window(settings: Res<Settings>, bench: Res<Bench>, (state, paused, chart, cover): (Res<State<Mode>>, Res<Paused>, Res<crate::metro::Chart>, Res<Cover>), mut w: Query<&mut Window, With<PrimaryWindow>>, mut scale: ResMut<UiScale>) {
    let Ok(mut w) = w.single_mut() else { return };
    let mode = if settings.full_screen { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed };
    if settings.is_changed() && w.mode != mode { w.mode = mode; }
    let sync = if settings.sync && !bench.on { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync };
    if w.present_mode != sync { w.present_mode = sync; }
    // the same menu on every screen; the size of the signs is the player's choice, but not of the menus
    let play = *state.get() == Mode::Playing && !paused.0 && !chart.open && !cover.0;
    let s = by_height(&w) * if play { settings.hud.clamp(70, 130) as f32 / 100.0 } else { 1.0 };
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
enum Hud { Root, Car, Speed, Gear, Rpm, StreetBox, Street, Stats, HintBox, Hint, HoldBox, Hold, HoldBar, Life, Health, Armour, Dead }
#[derive(Component)]
struct Tag(Entity);

fn hud_setup(mut commands: Commands, face: Res<Face>) {
    let shadow = TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.7) };
    commands.spawn((Hud::Root, Visibility::Hidden, GlobalZIndex(5), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() })).with_children(|p| {
        p.spawn((Hud::Car, Visibility::Hidden, Edge::Right(24.0), BackgroundColor(PILL), Node { position_type: PositionType::Absolute, bottom: px(24), flex_direction: FlexDirection::Column, align_items: AlignItems::End, padding: UiRect::new(px(14), px(14), px(2), px(12)), ..pill() })).with_children(|p| {
            p.spawn(Node { align_items: AlignItems::Baseline, column_gap: px(8), ..default() }).with_children(|p| {
                p.spawn((Hud::Speed, Text::new("0"), font(&face, 62.0), shadow));
                p.spawn((Text::new("km/soat"), font(&face, 17.0), TextColor(SOFT), shadow));
            });
            p.spawn(Node { align_items: AlignItems::Center, column_gap: px(10), ..default() }).with_children(|p| {
                p.spawn((Hud::Gear, Text::new("1"), font(&face, 20.0), TextColor(ACCENT), shadow));
                p.spawn((Node { width: px(170), height: px(5), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)))).with_children(|p| { p.spawn((Hud::Rpm, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(ACCENT))); });
            });
        });
        p.spawn((Hud::StreetBox, Edge::Left(36.0), BackgroundColor(PILL), Node { position_type: PositionType::Absolute, bottom: px(28), display: Display::None, ..pill() })).with_children(|p| { p.spawn((Hud::Street, Text::new(""), font(&face, 23.0), shadow)); });
        p.spawn((Hud::Life, Visibility::Hidden, Edge::Left(36.0), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)), Node { position_type: PositionType::Absolute, bottom: px(77), width: px(210), height: px(6), ..default() })).with_children(|p| { p.spawn((Hud::Health, Node { width: percent(100), height: percent(100), ..default() }, BackgroundColor(Color::srgb(0.86, 0.22, 0.18)))); });
        let middle = |bottom: f32| Node { position_type: PositionType::Absolute, width: percent(100), bottom: px(bottom), justify_content: JustifyContent::Center, display: Display::None, ..default() };
        p.spawn((Hud::Armour, Edge::Left(36.0), BackgroundColor(Color::srgb(0.45, 0.68, 0.92)), Node { position_type: PositionType::Absolute, bottom: px(85), width: px(0), height: px(4), ..default() }));
        p.spawn((Hud::HintBox, middle(78.0))).with_children(|p| { p.spawn((BackgroundColor(PILL), Node { max_width: percent(52), ..pill() })).with_children(|p| { p.spawn((Hud::Hint, Text::new(""), font(&face, 20.0), TextLayout::justify(Justify::Center), shadow)); }); });
        p.spawn((Hud::HoldBox, middle(22.0))).with_children(|p| { p.spawn((BackgroundColor(PANEL), Node { flex_direction: FlexDirection::Column, row_gap: px(6), ..pill() })).with_children(|p| {
            p.spawn((Hud::Hold, Text::new(""), font(&face, 18.0)));
            p.spawn((Node { width: percent(100), height: px(5), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.18)))).with_children(|p| { p.spawn((Hud::HoldBar, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(ACCENT))); });
        }); });
        p.spawn((Hud::Dead, Visibility::Hidden, Text::new("Halok bo‘ldingiz"), font(&face, 54.0), shadow, TextLayout::justify(Justify::Center), Node { position_type: PositionType::Absolute, width: percent(100), top: percent(38), ..default() }));
    });
    commands.spawn((Hud::Stats, Visibility::Hidden, GlobalZIndex(60), Text::new(""), font(&face, 15.0), shadow, BackgroundColor(PILL), Node { position_type: PositionType::Absolute, left: px(12), top: px(10), ..pill() }));
}

fn hud(time: Res<Time<Real>>, mode: Res<State<Mode>>, (paused, cover, last, mut holding): (Res<Paused>, Res<Cover>, Res<LastInput>, ResMut<Holding>), me: Option<Res<Me>>, (net, post): (Res<Net>, Res<crate::arms::link::Post>), town: Res<Town>, bench: Res<Bench>, pace: Res<Pace>, quality: Res<Quality>, keys: Res<ButtonInput<KeyCode>>, guests: Query<&Guest>, people: Query<&Person>, cars: Query<(&Ride, Option<&Mine>)>,
    mut all: Query<(&Hud, Option<&mut Text>, Option<&mut Node>, &mut Visibility)>, mut stats: ResMut<Stats>, mut st: Local<(f32, u32, f32, f32, f32)>) {
    let stats = &mut stats.0;
    let (sum, n, worst, street, fps) = &mut *st;
    if keys.just_pressed(KeyCode::F3) { *stats = !*stats; }
    let dt = time.delta_secs();
    *sum += dt; *n += 1; *worst = worst.max(dt); *street += dt;
    let line = (*sum > 0.5).then(|| {
        *fps = *n as f32 / *sum;
        let mut t = format!("{:.0} fps, eng uzun kadr {:.1} ms\n{} x {} ({}), {}", *fps, *worst * 1000.0, pace.size.x, pace.size.y, format_args!("{:.0} %", pace.scale * 100.0), quality.0.name());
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
    holding.age += dt;
    let hint = me.as_ref().and_then(|m| m.hint).unwrap_or("");
    let flex = |on: bool, n: &mut Mut<Node>| { let d = if on { Display::Flex } else { Display::None }; if n.display != d { n.display = d; } };
    let at_street = (std::mem::take(street) > 0.3).then(|| hero.and_then(|b| town.city.road_at(b.place.x, b.place.z, b.place.y))).map(|r| r.filter(|r| r.1 < r.0.width as f64 / 2.0 + 9.0 && hero.is_some_and(|b| b.place.y > -1.0)));
    if at_street.is_none() { *street += dt; }
    for (h, text, node, mut seen) in &mut all {
        match (h, text, node) {
            (Hud::Root, ..) => { let v = if playing { Visibility::Inherited } else { Visibility::Hidden }; if *seen != v { *seen = v; } }
            (Hud::Stats, Some(mut t), _) => { let v = if *stats || bench.on { Visibility::Inherited } else { Visibility::Hidden }; if *seen != v { *seen = v; } if let Some(l) = &line { t.0 = l.clone(); } }
            (Hud::Car, ..) => show(car.is_some() && hero.is_some_and(|b| b.mode == crate::people::body::Mode::Seat), &mut seen),
            (Hud::Life, ..) => show(hero.is_some_and(|b| b.health < 99.5), &mut seen),
            (Hud::Health, _, Some(mut n)) => if let Some(b) = hero { let w = percent(b.health.round()); if n.width != w { n.width = w; } },
            (Hud::Armour, _, Some(mut n)) => { let w = px(post.armour.round() * 2.1); if n.width != w { n.width = w; } }
            (Hud::Dead, ..) => show(me.as_ref().is_some_and(|m| m.dead > 1.0 && !(m.fated && m.dead > 3.0)), &mut seen),
            (Hud::HintBox, _, Some(mut n)) => flex(!hint.is_empty(), &mut n),
            (Hud::Hint, Some(mut t), _) => { let s = keyed(hint, *last); if t.0 != s { t.0 = s; } }
            (Hud::HoldBox, _, Some(mut n)) => flex(holding.age < 1.0 && !holding.text.is_empty(), &mut n),
            (Hud::Hold, Some(mut t), _) => { let s = keyed(holding.text, *last); if t.0 != s { t.0 = s; } }
            (Hud::HoldBar, _, Some(mut n)) => { let to = percent(if holding.age < 0.1 { (holding.share * 100.0).min(100.0).round() } else { 0.0 }); if n.width != to { n.width = to; } }
            (Hud::StreetBox, _, Some(mut n)) => if let Some(r) = &at_street { flex(r.is_some_and(|r| usize::try_from(r.0.name).is_ok_and(|i| town.names.get(i).is_some_and(|n| !n.is_empty()))), &mut n); },
            (Hud::Speed, Some(mut t), _) => if let Some((r, _)) = &car { let s = format!("{:.0}", (r.vehicle.speed.length() * 3.6).floor()); if t.0 != s { t.0 = s; } },
            (Hud::Gear, Some(mut t), _) => if car.is_some() { let s = mine.map_or(String::new(), |c| if c.spec.bike.as_ref().is_some_and(|b| b.legs.is_some()) { String::new() } else if c.gear < 0 { "R".into() } else { c.gear.to_string() }); if t.0 != s { t.0 = s; } },
            (Hud::Rpm, _, Some(mut n)) => if let Some((r, _)) = &car { n.width = percent((r.rpm / r.spec().cut as f32 * 100.0).clamp(0.0, 100.0)); },
            (Hud::Street, Some(mut t), _) => if let Some(r) = &at_street { let s = r.and_then(|r| town.names.get(usize::try_from(r.0.name).ok()?)).cloned().unwrap_or_default(); if t.0 != s { t.0 = s; } },
            _ => {}
        }
    }
}

/// Names over the heads of the others
fn tags(mut commands: Commands, (cover, games): (Res<Cover>, Res<crate::games::Games>), face: Option<Res<Face>>, camera: Query<(&Camera, &GlobalTransform), With<Camera3d>>, w: Query<&Window, With<PrimaryWindow>>, scale: Res<UiScale>, guests: Query<(Entity, &Guest, &Person)>, mut tags: Query<(Entity, &Tag, &mut Node, &mut Text, &mut Visibility)>) {
    let (Some(face), Ok((camera, eye)), Ok(w)) = (face, camera.single(), w.single()) else { return };
    let mut without: Vec<Entity> = guests.iter().filter(|g| !g.1.name.is_empty()).map(|g| g.0).collect();
    for (e, tag, mut node, mut text, mut seen) in &mut tags {
        let Ok((_, r, person)) = guests.get(tag.0) else { commands.entity(e).despawn(); continue };
        without.retain(|x| *x != tag.0);
        let at = person.body.chest().as_vec3() + Vec3::Y * if person.body.in_car() { 1.1 } else { 1.05 };
        let far = eye.translation().distance(at);
        let p = camera.world_to_ndc(eye, at).filter(|p| p.z > 0.0 && p.z < 1.0 && p.x.abs() < 1.1 && p.y.abs() < 1.1 && far < 400.0 && !cover.0 && games.seen(r.key.owner));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_name_the_buttons_of_the_gamepad() {
        assert_eq!(keyed("F: o‘tirish     E: metro sxemasi", LastInput::Pad), "Y: o‘tirish     D-pad o‘ng: metro sxemasi");
        assert_eq!(keyed("R ni bosib turing: yo‘lga qaytish", LastInput::Pad), "D-pad pastni bosib turing: yo‘lga qaytish");
        assert_eq!(keyed("Metro: zinadan pastga tushing", LastInput::Pad), "Metro: zinadan pastga tushing");
        assert_eq!(keyed("F: mashinaga o‘tirish", LastInput::Keys), "F: mashinaga o‘tirish");
    }

    #[test]
    fn numbers_stay_in_their_range_and_old_settings_are_read() {
        let mut s: Settings = serde_json::from_str(r#"{"name":"A","volume":60,"blood":false}"#).unwrap();
        assert_eq!((s.volume, s.mouse, s.fov, s.middle), (60, 100, 58, true));
        for k in [Knob::Volume, Knob::Effects, Knob::Engines, Knob::Radio, Knob::Mouse, Knob::Aim, Knob::Pad, Knob::Fov, Knob::Hud] {
            let (a, b, step) = k.range();
            let share = k.share(&s);
            assert!(!k.put(&mut s, share), "{k:?} moves by itself");
            assert!(k.put(&mut s, share + if share > 0.5 { -1.0 } else { 1.0 } * step as f32 / (b - a) as f32), "{k:?} does not move");
            k.put(&mut s, -3.0); assert_eq!(*k.of(&mut s), a);
            k.put(&mut s, 3.0); assert_eq!(*k.of(&mut s), b);
        }
    }
}
