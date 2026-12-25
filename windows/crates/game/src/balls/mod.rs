//! Two ball games of the yards: five penalties against a keeper, and a minute of throws at a hoop. Free, or for a stake against the record of the yard's own player.
//! The same as public/city/balls/ of the browser game. `rules.rs`: how balls fly and what counts, `spots.rs`: where, `shapes.rs`: what is seen, `poses.rs`: how bodies move, `sounds.rs`, `screen.rs`: what is written.
//! Kept in the saved game in one field, `balls`. Other players see neither the ball nor the poses: nothing of this goes over the network.

pub mod poses;
pub mod rules;
mod screen;
mod shapes;
mod sounds;
pub mod spots;

use crate::arms::{Control, Fighter, Hand};
use crate::atlas::{Pin, icons::Icon};
use crate::car::Paused;
use crate::city::Town;
use crate::look::{Solid, solid};
use crate::missions::{Missions, actors::{Actor, Stage, flat}, chime::Tune, hud::Show, marks::{AMBER, Mark}, save::{Save, som}};
use crate::people::{People, Person, body::{Mode as Moving, Pace}, hero::Me, looks::{FOLK, WHO}, motion::{ss, turn_of}};
use crate::phone::{self, Phone, Voice};
use crate::police::Police;
use crate::speaker::Speaker;
use crate::tuning::Doors;
use crate::ui::{Cover, Face, Mode, Settings, Touch};
use bevy::input::InputSystems;
use bevy::light::NotShadowCaster;
use bevy::math::DVec3;
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use poses::{Dive, KICK, LEAVE, Play, TOUCH};
use rules::{Ball, Dice, FROM, Guess, State as Fate, Touch as Hit};
use screen::{Card, Ink, Paper};
use serde::{Deserialize, Serialize};
use sounds::Noise;
use spots::{ALL, Kind, Spot};
use std::f64::consts::PI;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Best { pub best: u32, /// how good the yard's own player is, 0 to 6
    pub level: u8 }
/// What is kept: the best results, the day of play and how much was staked in it
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Kept { pub gate: Best, pub hoop: Best, pub day: u32, pub put: u64 }
impl Kept {
    fn of(&self, k: Kind) -> Best { match k { Kind::Gate => self.gate, Kind::Hoop => self.hoop } }
    fn of_mut(&mut self, k: Kind) -> &mut Best { match k { Kind::Gate => &mut self.gate, Kind::Hoop => &mut self.hoop } }
    /// What may still be staked today
    pub fn left(&self, clock: f64) -> u64 { if self.day == day(clock) { rules::MOST.saturating_sub(self.put) } else { rules::MOST } }
    fn stake(&mut self, n: u64, clock: f64) { if self.day != day(clock) { (self.day, self.put) = (day(clock), 0); } self.put += n; }
    fn done(&mut self, k: Kind, score: u32, won: bool) { let b = self.of_mut(k); b.best = b.best.max(score); b.level = if won { (b.level + 1).min(6) } else { b.level.min(6).saturating_sub(1) }; }
}
fn day(clock: f64) -> u32 { (clock / rules::DAY) as u32 }
fn record(k: Kind, level: u8) -> u32 { match k { Kind::Gate => rules::record_gate(level), Kind::Hoop => rules::record_hoop(level) } }
fn unit(k: Kind, n: u32) -> String { match k { Kind::Gate => format!("{n} gol"), Kind::Hoop => format!("{n} ochko") } }
fn title(k: Kind) -> &'static str { match k { Kind::Gate => "Hovli penaltisi", Kind::Hoop => "Hovli basketboli" } }
fn boy(k: Kind) -> &'static str { match k { Kind::Gate => "Darvozabon", Kind::Hoop => "Hovli chempioni" } }

const GOAL: [&str; 4] = ["Gol!", "To‘rda!", "Darvozabon hali ham uchyapti", "Mana bu zarba!"];
const SAVED: [&str; 3] = ["Ushladi!", "Qo‘li uzun ekan", "Darvozabon uxlamagan"];
const OVER: [&str; 3] = ["Osmonga!", "To‘p balkonga ketdi", "Bu regbi emas"];
const WIDE: [&str; 3] = ["Yonidan!", "To‘p tarvuz sotuvchiga ketdi", "Darvoza o‘rtada edi"];
const IRON: [&str; 2] = ["To‘sin!", "Temirga tegdi"];
const HIT: [&str; 4] = ["Savatda!", "Shuvillab kirdi", "Toza!", "Savat rahmat aytdi"];
const RIM: [&str; 3] = ["Halqa tupurdi", "Sal qoldi", "Halqa: «Bugun emas»"];
const AIR: [&str; 3] = ["Havo olindi", "To‘p shamollab keldi", "Savatni ko‘ryapsizmi?"];
fn joke(k: Kind, won: bool) -> [&'static str; 3] {
    match (k, won) {
        (Kind::Gate, true) => ["Darvozabon qo‘lqopini sotuvga qo‘ydi.", "Mahalla sizni terma jamoaga chaqirmoqchi, lekin forma yo‘q.", "Qo‘shnilar derazadan bis deyapti."],
        (Kind::Hoop, true) => ["Bo‘yingiz qancha, deb so‘rashyapti.", "Bolalar to‘pga imzo so‘rayapti.", "Savat yangi to‘r so‘radi, eskisi yonib ketdi."],
        (Kind::Gate, false) => ["Poyabzal aybdor, aniq.", "Darvozabon choyga taklif qildi, xafa bo‘lmang.", "Mahalla derazalari sizga rahmat aytdi: butun qoldi."],
        (Kind::Hoop, false) => ["Halqa kichrayib qolgan, o‘lchab ko‘rish kerak.", "Shamol, quyosh va yana shamol xalaqit berdi.", "To‘p dumaloq ekan, buni hisobga olmabsiz."],
    }
}

/// For trying the game out: begins at this ground with money that is not saved, plays by itself, and stops half way if told so
#[derive(Resource, Default, Clone, Debug)]
pub struct Trial { pub place: Option<usize>, how: How, stake: u64, stop: Stop, again: u32, t: f32, armed: bool }
#[derive(Default, Clone, Copy, PartialEq, Debug)]
enum How { /// only stands at the ring; opens the card
    #[default] Stand, Card, Play, Win, Lose }
#[derive(Default, Clone, Copy, PartialEq, Debug)]
enum Stop { #[default] None, Leave, Walk, Police, Fall, Die }
impl Trial {
    /// penalty or hoop, then 1..3 for the ground, card, play, win, lose, 5000 or 10000 for the stake, leave, walk, police, fall, die (after the second ball), again, armed
    pub fn read(text: &str) -> Trial {
        let mut t = Trial::default();
        let (mut kind, mut n) = (Kind::Gate, 1);
        for w in text.split(',') { match w {
            "penalty" => kind = Kind::Gate, "hoop" => kind = Kind::Hoop, "1" | "2" | "3" => n = w.parse().unwrap_or(1), "card" => t.how = How::Card, "play" => t.how = How::Play, "win" => t.how = How::Win, "lose" => t.how = How::Lose, "5000" | "10000" => t.stake = w.parse().unwrap_or(0),
            "leave" => t.stop = Stop::Leave, "walk" => t.stop = Stop::Walk, "police" => t.stop = Stop::Police, "fall" => t.stop = Stop::Fall, "die" => t.stop = Stop::Die, "again" => t.again += 1, "armed" => t.armed = true, _ => eprintln!("unknown ball trial: {w}"),
        } }
        t.place = ALL.iter().enumerate().filter(|s| s.1.kind == kind).nth(n - 1).map(|s| s.0);
        t
    }
    pub fn start(&self) -> Option<[f64; 2]> { self.place.map(|i| ALL[i].pad()) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase { Choose, Walk, Aim, Kick, After, Bring, Ready, Load, Throw, End }
use Phase::*;

struct Game {
    i: usize, phase: Phase, t: f32, stake: u64, record: u32, level: u8, shots: Vec<bool>, score: u32, run: u32, left: f64, aim: [f64; 2], dice: Dice, /// for how long the button has been held
    held: Option<f32>, power: f64, ball: Option<Ball>, acc: f64, guess: Option<Guess>, lean: (f64, f32), told: bool, iron: bool, home: bool, begun: bool, has: bool, /// where the ball lay when it was thrown back, and how long ago
    back: Option<[f64; 3]>, catch: Option<(f32, DVec3)>, off: Option<(Vec3, f32)>, shown: Option<[f64; 3]>, spin: Quat, /// seconds since the ball went through the ring
    net: f32, at: usize, from: usize, away: f32, play: Play, /// the weapon that was in the hands
    arm: Option<u8>, card: Option<Card>, say: Option<(String, String, f32)>, /// where the camera was, and how far it has come
    eye: (Transform, f32), look: Option<(Vec3, Vec3)>, tries: u32,
}
struct Man { i: usize, a: Actor, play: Play }

/// What the player pressed since the last step
#[derive(Default, Clone, Copy)]
struct Input { quit: bool, down: bool, up: bool, press: bool, click: Option<usize>, by: i32, aim: Vec2, mouse: Option<Vec2>, spot: Option<usize>, walk: bool }

#[derive(Resource, Default)]
pub struct Balls { game: Option<Game>, man: Option<Man>, near: Option<usize>, ring: Option<(Entity, usize)>, look: f32, say: Option<(&'static str, f32)>, input: Input, /// weapon to take again, for so many seconds
    arms: Option<(u8, f32)>, noise: Vec<(Noise, f32)>, drawn: Option<Paper>, mix: u32, /// what is written at the ring, for the record it was written with
    hints: [Option<(u32, &'static str)>; 2] }

/// The ball of a kind, the net of a ground, the circle that shows the aim
#[derive(Component)]
struct Toy(Kind);
#[derive(Component)]
struct Sheet(usize);
#[derive(Component)]
struct Sight;
#[derive(Resource)]
struct Nets { gate: Handle<Mesh>, hoop: Handle<Mesh>, own: [Handle<Mesh>; 2], rest: [Vec<[f32; 3]>; 2], pushed: bool }

pub struct BallsPlugin;
impl Plugin for BallsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Balls>().init_resource::<Trial>()
            .add_systems(Startup, build.after(crate::look::setup))
            .add_systems(Update, walls.run_if(resource_added::<Town>))
            .add_systems(PreUpdate, hands.after(InputSystems).after(Doors).before(phone::Keys).run_if(resource_exists::<Town>))
            .add_systems(Update, work.run_if(resource_exists::<Missions>).after(People::Think).after(crate::missions::play).before(People::Move).before(Control))
            .add_systems(Update, (show_things.after(People::After), write, sing).after(work));
    }
}

/// Nothing of it is seen beyond this
const SEEN: f32 = 260.0;
fn build(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut store: ResMut<Assets<Solid>>) {
    let far = bevy::camera::visibility::VisibilityRange::abrupt(0.0, SEEN);
    let paint = store.add(solid(StandardMaterial { perceptual_roughness: 0.9, depth_bias: 10.0, ..default() }));
    let iron = store.add(solid(StandardMaterial { perceptual_roughness: 0.45, metallic: 0.1, cull_mode: None, double_sided: true, ..default() }));
    let skin = store.add(solid(StandardMaterial { perceptual_roughness: 0.55, ..default() }));
    let cord = store.add(solid(StandardMaterial { base_color_texture: Some(images.add(shapes::rope())), perceptual_roughness: 0.9, cull_mode: None, double_sided: true, alpha_mode: AlphaMode::Blend, ..default() }));
    let shine = store.add(solid(StandardMaterial { base_color: Color::srgb(1.0, 0.77, 0.36), unlit: true, fog_enabled: false, cull_mode: None, depth_bias: 100.0, ..default() }));
    let kinds = [Kind::Gate, Kind::Hoop];
    let courts = kinds.map(|k| meshes.add(shapes::court(k)));
    let frames = kinds.map(|k| meshes.add(shapes::frame(k)));
    let [(gate, a), (hoop, b)] = kinds.map(shapes::net);
    let own = [meshes.add(gate.clone()), meshes.add(hoop.clone())];
    let nets = Nets { gate: meshes.add(gate), hoop: meshes.add(hoop), own, rest: [a, b], pushed: false };
    for (i, s) in ALL.iter().enumerate() {
        let k = (s.kind == Kind::Hoop) as usize;
        let place = Transform::from_xyz(s.x as f32, 0.0, s.z as f32).with_rotation(Quat::from_rotation_y(s.heading as f32));
        commands.spawn((place, Visibility::default())).with_children(|c| {
            c.spawn((Mesh3d(courts[k].clone()), MeshMaterial3d(paint.clone()), NotShadowCaster, far.clone()));
            c.spawn((Mesh3d(frames[k].clone()), MeshMaterial3d(iron.clone()), far.clone()));
            c.spawn((Sheet(i), Mesh3d(if k == 0 { nets.gate.clone() } else { nets.hoop.clone() }), MeshMaterial3d(cord.clone()), NotShadowCaster, far.clone()));
        });
    }
    for k in kinds { commands.spawn((Toy(k), Mesh3d(meshes.add(shapes::ball(k))), MeshMaterial3d(skin.clone()), Transform::default(), Visibility::Hidden)); }
    commands.spawn((Sight, Mesh3d(meshes.add(shapes::sight())), MeshMaterial3d(shine), Transform::default(), Visibility::Hidden, NotShadowCaster));
    commands.insert_resource(nets);
}
fn walls(mut commands: Commands, mut town: ResMut<Town>) {
    for s in &ALL {
        town.city.add(&s.walls(), &[]);
        let icon = match s.kind { Kind::Gate => Icon::Gate, Kind::Hoop => Icon::Hoop };
        commands.spawn(Pin { name: format!("{}: {}", title(s.kind), s.name), icon, colour: icon.colour(), at: Some(Vec2::new(s.x as f32, s.z as f32)) });
    }
}

// ---------- keys and mouse

/// Before the telephone and everything in the city; while a game is on nothing is left for them
fn hands(mut keys: ResMut<ButtonInput<KeyCode>>, mut mouse: ResMut<ButtonInput<MouseButton>>, mut pads: Query<&mut Gamepad>, window: Query<&Window, With<bevy::window::PrimaryWindow>>, knobs: Query<(&screen::Knob, &Touch), Changed<Touch>>, paused: Res<Paused>, mut b: ResMut<Balls>, mut cover: ResMut<Cover>, me: Option<ResMut<Me>>, mut was: Local<bool>, mut last: Local<Option<Vec2>>) {
    let on = b.game.is_some();
    if !on && !*was { return; }
    if on && !paused.0 {
        let hit = |x: GamepadButton| pads.iter().any(|g| g.just_pressed(x));
        let axis = |k: [KeyCode; 2]| keys.pressed(k[1]) as i32 as f32 - keys.pressed(k[0]) as i32 as f32;
        let mut aim = Vec2::new(axis([KeyCode::ArrowLeft, KeyCode::ArrowRight]), axis([KeyCode::ArrowDown, KeyCode::ArrowUp]));
        for g in &pads { let l = g.left_stick(); if l.length() > 0.2 { aim += l; } }
        let step = hit(GamepadButton::DPadRight) as i32 - hit(GamepadButton::DPadLeft) as i32;
        let holds = [KeyCode::Space, KeyCode::Enter, KeyCode::KeyE];
        let card = b.game.as_ref().is_some_and(|g| g.card.is_some());
        let at = b.game.as_ref().map_or(0, |g| g.at);
        let old = b.input;
        // where the arrow of the mouse is, 0 to 1, when it was moved
        let now = window.single().ok().and_then(|w| w.cursor_position().map(|p| p / w.size()));
        let moved = now.filter(|_| last.is_some() && *last != now).or(old.mouse.map(|m| (m - Vec2::new(-1.0, 1.0)) / Vec2::new(2.0, -2.0)));
        *last = now;
        b.input = Input {
            quit: old.quit || keys.any_just_pressed([KeyCode::Escape, KeyCode::KeyX]) || hit(GamepadButton::East),
            down: old.down || !card && (keys.any_just_pressed(holds) || mouse.just_pressed(MouseButton::Left) || hit(GamepadButton::South)),
            up: old.up || keys.any_just_released(holds) || mouse.just_released(MouseButton::Left) || pads.iter().any(|g| g.just_released(GamepadButton::South)) || window.single().is_ok_and(|w| !w.focused),
            press: old.press || card && (keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space]) || hit(GamepadButton::South)),
            click: old.click.or_else(|| knobs.iter().find(|k| *k.1 == Touch::Pressed).map(|k| k.0.0)),
            by: old.by + step + if card { keys.any_just_pressed([KeyCode::ArrowRight, KeyCode::ArrowDown]) as i32 - keys.any_just_pressed([KeyCode::ArrowLeft, KeyCode::ArrowUp]) as i32 } else { 0 },
            aim: aim.clamp_length_max(1.0),
            mouse: moved.map(|p| p * Vec2::new(2.0, -2.0) + Vec2::new(-1.0, 1.0)),
            spot: old.spot.or_else(|| [[KeyCode::Digit1, KeyCode::Numpad1], [KeyCode::Digit2, KeyCode::Numpad2], [KeyCode::Digit3, KeyCode::Numpad3]].iter().position(|k| keys.any_just_pressed(*k)))
                .or_else(|| { let s = keys.any_just_pressed([KeyCode::ArrowRight, KeyCode::KeyD]) as i32 - keys.any_just_pressed([KeyCode::ArrowLeft, KeyCode::KeyA]) as i32 + step; (!card && s != 0).then(|| (at as i32 + s).clamp(0, 2) as usize) }),
            walk: keys.any_pressed([KeyCode::KeyW, KeyCode::KeyS]),
        };
        let pressed: Vec<KeyCode> = keys.get_just_pressed().copied().collect();
        for k in pressed { keys.clear_just_pressed(k); }
        for m in [MouseButton::Left, MouseButton::Right, MouseButton::Middle] { mouse.clear_just_pressed(m); }
        for mut g in &mut pads { for x in [GamepadButton::DPadUp, GamepadButton::DPadDown, GamepadButton::DPadLeft, GamepadButton::DPadRight, GamepadButton::South, GamepadButton::East, GamepadButton::North, GamepadButton::West] { g.digital_mut().clear_just_pressed(x); } }
    }
    *was = on;
    if cover.0 != on { cover.0 = on; }
    if let Some(mut me) = me && me.hold != on { me.hold = on; }
}

// ---------- the city

/// The yard's own player is there when somebody is so near
const CALL: f64 = 60.0;
fn home(s: &Spot) -> [f64; 2] { match s.kind { Kind::Gate => s.point(0.0, 0.35), Kind::Hoop => s.point(3.9, 2.6) } }
fn hire(i: usize, mine: u8) -> Man {
    let s = &ALL[i];
    let grown: Vec<u8> = (0..*FOLK as u8).filter(|k| { let w = &WHO[*k as usize]; !w.woman() && *k != 0 && *k != mine && (20..45).contains(&w.age) && !["kiyimi", "xalati", "Uchuvchi", "Ishchi", "Oshpaz"].iter().any(|t| w.about.contains(t)) }).collect();
    let [x, z] = home(s);
    Man { i, a: Actor::new(grown[(i * 11 + 4) % grown.len()], DVec3::new(x, 0.0, z), if s.kind == Kind::Gate { s.heading as f32 } else { s.heading as f32 + 1.57 }), play: Play::default() }
}

/// Where a point of the game is in the city
fn city(s: &Spot, p: [f64; 3]) -> DVec3 { let [x, z] = s.point(p[0], p[2]); DVec3::new(x, p[1], z) }
fn facing(s: &Spot, a: [f64; 2], b: [f64; 2]) -> f32 { let (a, b) = (s.point(a[0], a[1]), s.point(b[0], b[1])); (b[0] - a[0]).atan2(b[1] - a[1]) as f32 }
/// Behind the ball, a little to the left of it, so that the foot does not hide the shot
const STAND: [f64; 2] = [-0.13, rules::MARK + 0.95];

impl Game {
    fn new(i: usize, arm: Option<u8>, eye: Transform) -> Game {
        Game { i, phase: Choose, t: 0.0, stake: 0, record: 0, level: 0, shots: Vec::new(), score: 0, run: 0, left: rules::MINUTE, aim: [0.0, 1.1], dice: Dice(1), held: None, power: 0.0, ball: None, acc: 0.0, guess: None, lean: (0.0, 0.0), told: false, iron: false, home: false, begun: false, has: false,
            back: None, catch: None, off: None, shown: None, spin: Quat::IDENTITY, net: 0.0, at: 0, from: 0, away: 0.0, play: Play::default(), arm, card: None, say: None, eye: (eye, 0.0), look: None, tries: 0 }
    }
    fn spot(&self) -> &'static Spot { &ALL[self.i] }
    fn kind(&self) -> Kind { self.spot().kind }
    fn go(&mut self, p: Phase) { (self.phase, self.t) = (p, 0.0); }
    fn cry(&mut self, a: &str, b: String, t: f32) { self.say = Some((a.into(), b, t)); }
    fn pick<'a>(&mut self, l: &[&'a str]) -> &'a str { l[(self.dice.roll() * l.len() as f64) as usize % l.len()] }
    fn playing(&self) -> bool { !matches!(self.phase, Choose | End) }
    fn choose(&mut self, save: &Save) {
        self.go(Choose);
        let (k, b, rest) = (self.kind(), save.balls.of(self.kind()), save.balls.left(save.shops.clock));
        let lines = vec![(Ink::Title, title(k).into()),
            (Ink::Plain, if k == Kind::Gate { "Besh zarba. Darvozabon qaysi yonga og‘sa, o‘sha yonga uchadi: qarab turing." } else { "Bir daqiqa. Uzoqdan uch ochko, ketma-ket uchinchisidan boshlab ikki baravar." }.into()),
            (Ink::Plain, format!("{} natijasi: {}. Sizning eng yaxshingiz: {}", boy(k), unit(k, record(k, b.level)), if b.best > 0 { unit(k, b.best) } else { "hali yo‘q".into() })),
            (Ink::Dim, format!("Ko‘proq qilsangiz, garov ikki baravar qaytadi. Bugun yana {} tikish mumkin.", som(rest).replace(" ", "\u{a0}")))];
        let mut knobs: Vec<_> = rules::STAKES.iter().map(|n| (if *n > 0 { som(*n) } else { "Bepul".into() }, *n <= rest && *n <= save.money)).collect();
        knobs.push(("Ketish".into(), true));
        self.card = Some(Card { lines, knobs, at: 0 });
    }
    fn begin(&mut self, stake: u64, save: &Save, seed: u32) {
        let (k, eye, look, arm, tries, spin) = (self.kind(), self.eye, self.look, self.arm, self.tries, self.spin);
        let level = save.balls.of(k).level;
        *self = Game { stake, level, record: record(k, level), dice: Dice(seed | 1), eye, look, tries, spin, phase: Walk, ..Game::new(self.i, arm, eye.0) };
        if k == Kind::Gate { self.lay(); self.shown = Some([0.0, rules::BALL, rules::MARK]); }
    }
    /// The next ball lies on its mark, and the keeper has made up his mind
    fn lay(&mut self) {
        let side = [-1.0, -1.0, -1.0, 0.0, 1.0, 1.0, 1.0][(self.dice.roll() * 7.0) as usize % 7];
        self.lean = (side, (0.12 + self.dice.roll() * 0.4) as f32);
        (self.guess, self.ball, self.off, self.held, self.told, self.home, self.iron) = (None, None, None, None, false, false, false);
    }
    /// Turns the ball over the way it goes
    fn rolls(&mut self, to: [f64; 3], spin: Option<f32>) {
        let r = if self.kind() == Kind::Gate { rules::BALL } else { rules::HBALL };
        if let Some(q) = self.shown {
            let (dx, dz) = (to[0] - q[0], to[2] - q[2]);
            let l = dx.hypot(dz);
            if l > 1e-4 { let axis = Quat::from_rotation_y(self.spot().heading as f32) * Vec3::new((dz / l) as f32, 0.0, (-dx / l) as f32); self.spin = (Quat::from_axis_angle(axis, spin.unwrap_or((l / r).min(0.35) as f32)) * self.spin).normalize(); }
        }
        self.shown = Some(to);
    }
    fn bar(&self) -> f32 { self.held.map_or(0.0, |t| rules::power(t as f64, if self.kind() == Kind::Gate { rules::FILL } else { rules::fills(self.run) }) as f32) }
    fn paper(&self) -> Paper {
        let k = self.kind();
        let mut small = if self.record > 0 { format!("{}: {}", boy(k), unit(k, self.record)) } else { String::new() };
        if self.stake > 0 { small += &format!(". Garov: {}", som(self.stake)); }
        if k == Kind::Hoop && self.run > 1 { small += &format!(". Ketma-ket: {}", self.run); }
        let first = self.phase == Choose;
        Paper { kind: k, card: self.card.clone(), dots: if first { Vec::new() } else { self.shots.clone() }, score: self.score, clock: (k == Kind::Hoop && !first).then_some(self.left.ceil() as u32), small, say: self.say.as_ref().map(|s| (s.0.clone(), s.1.clone())),
            bar: match self.phase { Aim => Some(([rules::HOT as f32, 1.0], None)), Ready | Load | Throw | Walk if k == Kind::Hoop && self.begun => { let r = rules::right(self.at) as f32; Some(([r - 0.045, r + 0.045], Some(self.at))) } _ => None } }
    }
}

type Rest<'w> = (Res<'w, State<Mode>>, Res<'w, Missions>, Res<'w, phone::jobs::Jobs>, Res<'w, Phone>);
fn work(mut s: Stage, mut balls: ResMut<Balls>, mut save: ResMut<Save>, mut show: ResMut<Show>, mut voice: ResMut<Voice>, mut police: ResMut<Police>, mut hand: ResMut<Hand>, mut fighters: Query<&mut Fighter>, mut trial: ResMut<Trial>, (mode, missions, jobs, phone): Rest, lens: Query<(&Camera, &GlobalTransform), With<Camera3d>>) {
    let v = &mut *balls;
    let input = std::mem::take(&mut v.input);
    if *mode.get() != Mode::Playing { // the city was left
        if v.game.take().is_some() { s.chase.scene = None; }
        if let Some(m) = v.man.take() { s.dismiss(m.a); }
        if let Some((e, _)) = v.ring.take() { s.commands.entity(e).try_despawn(); }
        (v.near, v.arms) = (None, None);
        return;
    }
    let (dt, Some(hero)) = (s.time.delta_secs().min(0.1), s.me.as_ref().map(|m| m.hero)) else { return };
    if s.paused.0 || dt <= 0.0 { return; }
    v.mix = v.mix.wrapping_mul(1664525).wrapping_add(1013904223 ^ (dt * 1e6) as u32);
    if trial.t == 0.0 && let Some(i) = trial.place { // the drill goes to its ring
        let (at, face) = (ALL[i].pad(), ALL[i].heading as f32 + PI as f32);
        s.town.need(at[0], at[1]);
        let to = s.ground(at[0], at[1]);
        if let Ok(mut p) = s.people.get_mut(hero) { p.body.stand(to, face); }
        s.chase.behind(face);
        save.trial(1_000_000);
        show.money = save.money;
    }
    if trial.place.is_some() { trial.t += dt; }
    let Ok(p) = s.people.get(hero) else { return };
    let (at, walks, alive, inside) = (p.body.place, p.body.mode == Moving::Walk && !p.body.pinned, p.body.alive, p.body.play.is_some());
    let gap = |i: usize| (ALL[i].x - at.x).hypot(ALL[i].z - at.z);
    if let Some((_, t)) = &mut v.say { *t -= dt; if *t < 0.0 { v.say = None; } }
    if let Some((k, t)) = v.arms && v.game.is_none() { // the weapon comes back, for somebody who was knocked over once they stand again
        if !alive || hand.armed || t <= 0.0 { v.arms = None; }
        else if walks { if let (Ok(mut f), Ok(mut p)) = (fighters.get_mut(hero), s.people.get_mut(hero)) { hand.pick(&mut f, &mut p.body, k); hand.list = 0.0; } v.arms = None; }
        else { v.arms = Some((k, t - dt)); }
    }

    // the closest ground: its player and its ring
    v.look -= dt;
    if v.look <= 0.0 {
        v.look = 0.25;
        let next = (0..ALL.len()).filter(|i| gap(*i) < 90.0 && at.y > -1.0).min_by(|a, b| gap(*a).total_cmp(&gap(*b)));
        if v.game.is_none() && v.man.as_ref().is_some_and(|m| next != Some(m.i) || gap(m.i) > CALL + 15.0) && let Some(m) = v.man.take() { s.dismiss(m.a); }
        if v.man.is_none() && let Some(i) = next.filter(|i| gap(*i) < CALL) { v.man = Some(hire(i, s.people.get(hero).map_or(0, |p| p.look))); }
        let ring = next.filter(|_| v.game.is_none() && !missions.busy());
        if v.ring.map(|r| r.1) != ring {
            if let Some((e, _)) = v.ring.take() { s.commands.entity(e).try_despawn(); }
            if let Some(i) = ring { let [x, z] = ALL[i].pad(); v.ring = Some((s.commands.spawn((Mark { blip: false, ..Mark::ring(Vec2::new(x as f32, z as f32), 0.95, 0.4, AMBER) }, Transform::default(), Visibility::default())).id(), i)); }
        }
    }
    if let Some(m) = &mut v.man {
        let sp = &ALL[m.i];
        let on = v.game.is_some();
        if !on { m.play.ready = (m.play.ready - dt * 2.0).max(0.0); m.play.sway *= (-dt * 6.0).exp(); m.play.dive = None; }
        m.a.facing = if m.play.dive.is_some() { None } else if on && sp.kind == Kind::Gate { let [x, z] = sp.point(0.0, 30.0); Some(DVec3::new(x, 0.0, z)) } else if on || flat(m.a.at, at) < 8.0 { Some(at) } else { None };
        s.act(&mut m.a, dt);
        if m.a.ok && let Some(e) = m.a.body && let Ok(mut p) = s.people.get_mut(e) {
            let b = &mut p.body;
            (b.spared, b.health) = (true, 100.0);
            if let Some(d) = &mut m.play.dive && d.back > 0.0 && d.shift == 0.0 && d.guess.side != 0.0 { // his feet come after him while he gets up
                let by = d.guess.side * d.guess.far * 0.42;
                let [x, z] = sp.point(by, 0.0);
                (b.place.x, b.place.z, d.shift) = (b.place.x + x - sp.x, b.place.z + z - sp.z, by as f32);
            }
            b.play = (m.play.ready > 0.001).then_some(m.play);
        }
        s.keep_apart(&m.a, hero);
    }

    // the ring
    let why = |police: &Police| if missions.busy() { Some("Avval missiyani tugating") } else if police.stars > 0 || police.holds() { Some("Politsiya tomosha qilishini xohlamaysiz") } else if jobs.on() { Some("Avval ishni tugating, keyin to‘p") } else { None };
    v.near = (0..ALL.len()).find(|i| { let [x, z] = ALL[*i].pad(); (x - at.x).hypot(z - at.z) < 1.4 }).filter(|_| walks && alive && v.game.is_none() && at.y.abs() < 2.0 && !s.cover.0 && !phone.is_open() && show.talk.is_none() && show.big.is_none() && !show.fade);
    if let Some(i) = v.near {
        let k = ALL[i].kind;
        let b = save.balls.of(k);
        let line = &mut v.hints[(k == Kind::Hoop) as usize];
        if line.is_none_or(|l| l.0 != b.best) { // a new record is rare, its few letters stay for good
            let t = format!("E: {}{}", if k == Kind::Gate { "penalti tepish" } else { "savatga to‘p otish" }, if b.best > 0 { format!(". Rekordingiz: {}", unit(k, b.best)) } else { String::new() });
            *line = Some((b.best, Box::leak(t.into_boxed_str())));
        }
        if let Some(me) = &mut s.me { me.hint = v.say.map(|t| t.0).or(line.map(|l| l.1)); }
        if trial.armed && !hand.armed && trial.t > 1.0 { trial.armed = false; if let (Ok(mut f), Ok(mut p)) = (fighters.get_mut(hero), s.people.get_mut(hero)) { hand.pick(&mut f, &mut p.body, 1); } }
        let ask = s.keys.just_pressed(KeyCode::KeyE) || s.pads.iter().any(|g| g.just_pressed(GamepadButton::DPadRight)) || trial.how != How::Stand && trial.t > 3.0;
        if ask {
            s.keys.clear_just_pressed(KeyCode::KeyE);
            if let Some(t) = why(&police) { v.say = Some((t, 3.5)); s.tune(Tune::No); if trial.how != How::Stand { trial.how = How::Stand; } }
            else if v.man.as_ref().is_some_and(|m| m.i == i && m.a.ok) {
                let mut arm = None;
                if hand.armed && let (Ok(mut f), Ok(mut p)) = (fighters.get_mut(hero), s.people.get_mut(hero)) { arm = Some(f.id); hand.away(&mut f, &mut p.body); hand.list = 0.0; }
                let mut g = Game::new(i, arm, s.camera.single().copied().unwrap_or_default());
                g.choose(&save);
                v.game = Some(g);
                s.tune(Tune::Tap);
                info!("balls: at {}, weapon {arm:?}", ALL[i].name);
                if trial.how == How::Card { trial.how = How::Stand; }
            }
        }
    } else if let Some((t, _)) = v.say && let Some(me) = &mut s.me { me.hint = Some(t); }

    let Some(g) = &mut v.game else {
        if inside && let Ok(mut p) = s.people.get_mut(hero) { p.body.play = None; }
        return;
    };
    let sp = g.spot();
    g.t += dt;
    if let Some(y) = &mut g.say { y.2 -= dt; if y.2 <= 0.0 { g.say = None; } }
    let mut input = input;
    drill(g, &mut trial, &mut input, dt, &mut police, &mut s, hero);

    // how it ends before its time
    let man_ok = v.man.as_ref().is_some_and(|m| m.a.ok && m.a.alive);
    g.away = if input.walk { g.away + dt } else { 0.0 };
    let bad = !alive || !walks;
    let end = if bad { Some(if g.stake > 0 { "O‘yin to‘xtadi, garov yonib ketdi".to_string() } else { "O‘yin to‘xtadi".into() }) } else if police.stars > 0 || police.holds() { Some("Politsiya keldi, o‘yin tugadi".into()) }
        else if input.quit || g.away > 0.7 || !man_ok || gap(g.i) > 19.0 || missions.busy() { Some(if g.stake > 0 { format!("O‘yin tashlab ketildi, {} hovlida qoldi", som(g.stake)) } else { "O‘yin tashlab ketildi".into() }) } else { None };
    let mut out = false;
    if let Some(t) = end { if g.playing() { voice.tip(&mut show, &t, 4.0); } out = true; }

    // the cards
    if !out && let Some(c) = &mut g.card {
        let n = c.knobs.len() as i32;
        for _ in 0..input.by.abs() { for _ in 0..n { c.at = (c.at as i32 + input.by.signum()).rem_euclid(n) as usize; if c.knobs[c.at].1 { break; } } }
        let pick = input.click.or(input.press.then_some(c.at)).filter(|i| c.knobs.get(*i).is_some_and(|k| k.1));
        if let Some(i) = pick {
            s.chimes.0.push(Tune::Tap);
            match (g.phase, i) {
                (Choose, 0..3) => {
                    let n = rules::STAKES[i];
                    let clock = save.shops.clock;
                    if n > 0 { save.balls.stake(n, clock); save.spend(n); show.money = save.money; s.chimes.0.push(Tune::Cash); }
                    g.begin(n, &save, v.mix);
                    info!("balls: begins, stake {n}, money {}, record {}, level {}", save.money, g.record, g.level);
                }
                (End, 0) => g.choose(&save),
                _ => out = true,
            }
        }
    }
    if out {
        let g = v.game.take().unwrap();
        info!("balls: left in {:?}, stake {}, money {}, {:?}", g.phase, g.stake, save.money, save.balls);
        s.chase.scene = None;
        s.chase.behind(sp.heading as f32 + PI as f32);
        v.arms = g.arm.filter(|_| alive).map(|k| (k, 8.0));
        if let Ok(mut p) = s.people.get_mut(hero) { p.body.play = None; }
        if let Some(m) = &mut v.man { (m.play.dive, m.play.sway) = (None, 0.0); }
        v.look = 0.0;
        return;
    }

    // the game itself; the hero goes where it wants him
    let mut walk = Walk_ { sp, at, heading: s.people.get(hero).map_or(0.0, |p| p.body.heading), speed: s.people.get(hero).map_or(0.0, |p| p.body.speed), go: Vec2::ZERO, pace: Pace::Run, face: None, put: None, nudge: DVec3::ZERO, dt };
    match g.kind() { Kind::Gate => if let Some(m) = &mut v.man { penalties(g, m, &mut walk, &input, lens.single().ok(), dt, &mut v.noise); }, Kind::Hoop => { let held = s.people.get(hero).ok().map(|p| p.body.root.0 + (p.body.root.1 * g.play.ball).as_dvec3()); hoop(g, &mut walk, &input, held, dt, &mut v.noise); } }
    if let Ok(mut p) = s.people.get_mut(hero) {
        if let Some((x, z, h)) = walk.put { p.body.moved(DVec3::new(x, at.y, z), h); }
        p.body.place += walk.nudge;
        (p.want.go, p.want.pace, p.want.jump, p.want.face, p.want.look_at) = (walk.go, walk.pace, false, walk.face, None);
        let was = p.body.play.map_or(Vec3::ZERO, |q| q.ball);
        g.play.ball = was;
        p.body.play = Some(g.play);
    }

    // all balls are gone, or the minute is over
    let over = match g.kind() { Kind::Gate => g.phase == After && g.shots.len() >= rules::SHOTS && g.t > if v.man.as_ref().is_some_and(|m| m.play.dive.is_some()) { 2.3 } else { 1.5 }, Kind::Hoop => g.begun && g.left <= 0.0 && g.ball.is_none() && g.phase != Throw && g.phase != End };
    if over {
        let (k, n, won) = (g.kind(), g.score, g.score > g.record);
        let best = n > save.balls.of(k).best;
        save.balls.done(k, n, won);
        if won && g.stake > 0 { save.earn("toplar", g.stake * 2, None); (show.money, show.plus) = (save.money, Some((g.stake * 2, 4.0))); s.chimes.0.push(Tune::Cash); } else { save.write(); }
        v.noise.extend([(Noise::Whistle, 1.0), (if won { Noise::Cheer } else { Noise::Aw }, 1.0)]);
        let mut lines = vec![(Ink::Title, if won { "Yutdingiz!" } else { "Bu safar emas" }.to_string()), (Ink::Big, if k == Kind::Gate { format!("{n} / {}", rules::SHOTS) } else { unit(k, n) }), (Ink::Plain, format!("{} natijasi: {}{}", boy(k), unit(k, g.record), if best { ". Bu sizning yangi rekordingiz!" } else { "" }))];
        if g.stake > 0 { lines.push(if won { (Ink::Good, format!("+{}", som(g.stake * 2))) } else { (Ink::Bad, format!("Garov ketdi: {}", som(g.stake))) }); }
        lines.push((Ink::Dim, g.pick(&joke(k, won)).into()));
        g.card = Some(Card { lines, knobs: vec![("Yana".into(), true), ("Ketish".into(), true)], at: 0 });
        g.go(End);
        (g.play.kick, g.play.throws, g.play.hold, g.has, g.catch, g.held) = (None, None, 0.0, false, None, None);
        if k == Kind::Hoop { g.shown = None; }
        if let Some(m) = &mut v.man { (m.play.dive, m.play.sway) = (None, 0.0); }
        info!("balls: over, {n} against {}, won {won}, money {}, {:?}", g.record, save.money, save.balls);
    }

    // the camera stands behind the player and does not move, only from place to place
    let (eye, look) = match g.kind() {
        Kind::Gate => ([1.25, 2.15, rules::MARK + 4.8], [0.1, 0.0, 0.0]),
        Kind::Hoop => { let f = FROM[g.at].at; let (dx, dz) = (f[0], f[1] - rules::RIM_A); let l = dx.hypot(dz); let (x, z) = (dx / l, dz / l); ([f[0] + x * 3.0 + z * 0.95, 2.05, f[1] + z * 3.0 - x * 0.95], [0.0, 2.35, rules::RIM_A]) }
    };
    let (eye, look) = (city(sp, eye).as_vec3(), city(sp, look).as_vec3());
    let k = 1.0 - (-dt * 4.5).exp();
    let (e, l) = g.look.map_or((eye, look), |(e, l)| if e.distance_squared(eye) < 1e-6 { (eye, look) } else { (e.lerp(eye, k), l.lerp(look, k)) });
    g.look = Some((e, l));
    g.eye.1 += dt;
    let to = Transform::from_translation(e).looking_at(l, Vec3::Y);
    let u = ss(0.0, 0.9, g.eye.1);
    s.chase.scene = Some(Transform { translation: g.eye.0.translation.lerp(to.translation, u), rotation: g.eye.0.rotation.slerp(to.rotation, u), scale: Vec3::ONE });
}

/// Where the hero is and where he is to go
struct Walk_ { sp: &'static Spot, at: DVec3, heading: f32, speed: f32, go: Vec2, pace: Pace, face: Option<f32>, put: Option<(f64, f64, f32)>, nudge: DVec3, dt: f32 }
impl Walk_ {
    /// True when he is there
    fn to(&mut self, p: [f64; 2], face: f32) -> bool {
        let [x, z] = self.sp.point(p[0], p[1]);
        let (dx, dz) = (x - self.at.x, z - self.at.z);
        let d = dx.hypot(dz);
        if d > 0.3 { let m = (0.35 + d * 0.5).min(1.0); self.go = Vec2::new((dx / d * m) as f32, (dz / d * m) as f32); (self.pace, self.face) = (if d > 1.3 { Pace::Run } else { Pace::Walk }, None); return false; }
        (self.go, self.face) = (Vec2::ZERO, Some(face));
        if self.speed < 0.6 && d > 0.004 { let k = (self.dt as f64 * 0.7 / d).min(1.0); self.nudge = DVec3::new(dx * k, 0.0, dz * k); }
        d < 0.03 && turn_of(face - self.heading).abs() < 0.07 && self.speed < 0.3
    }
    /// Something was in the way for too long
    fn put(&mut self, p: [f64; 2], face: f32) { let [x, z] = self.sp.point(p[0], p[1]); (self.put, self.nudge) = (Some((x, z, face)), DVec3::ZERO); }
}
fn hard(v: f64) -> f32 { (v / 9.0).clamp(0.15, 1.0) as f32 }

fn penalties(g: &mut Game, m: &mut Man, w: &mut Walk_, input: &Input, lens: Option<(&Camera, &GlobalTransform)>, dt: f32, noise: &mut Vec<(Noise, f32)>) {
    let (sp, k, face) = (g.spot(), rules::keeper(g.level), g.spot().heading as f32 + PI as f32);
    if g.playing() { m.play.ready = (m.play.ready + dt * 2.5).min(1.0); }
    if let Some(t) = &mut g.play.kick { *t += dt; if g.phase != Kick && *t > KICK[KICK.len() - 1][0] { g.play.kick = None; } }
    if g.phase == Walk {
        let there = w.to(STAND, face);
        if there || g.t > 6.0 {
            if !there { w.put(STAND, face); }
            g.go(Aim);
            if g.shots.is_empty() { g.cry("Boshladik!", "Nishonni tanlang, bosib turing, qo‘yib yuboring".into(), 2.4); noise.push((Noise::Whistle, 1.0)); }
        }
    }
    if g.phase == Aim {
        w.to(STAND, face);
        if let (Some(p), Some((camera, eye))) = (input.mouse, lens) && let Some(a) = camera.ndc_to_world(eye, p.extend(0.5)) { // where the mouse is in the plane of the gate
            let from = eye.translation();
            let (o, n) = (Vec3::new(sp.x as f32, 0.0, sp.z as f32), Vec3::new(sp.heading.sin() as f32, 0.0, sp.heading.cos() as f32));
            let d = a - from;
            let u = (o - from).dot(n) / d.dot(n);
            if u.is_finite() && u > 0.0 { let q = from + d * u; let [side, _] = sp.seen(q.x as f64, q.z as f64); g.aim = [side, q.y as f64]; }
        }
        let by = input.aim * 2.4 * dt;
        let [wide, low, high] = rules::AIM;
        g.aim = [(g.aim[0] + by.x as f64).clamp(-wide, wide), (g.aim[1] + by.y as f64).clamp(low, high)];
        if input.down && g.held.is_none() { g.held = Some(0.0); }
        let mut want = 0.0;
        if let Some(t) = &mut g.held { *t += dt; let t = (*t - g.lean.1) as f64; if t > 0.0 && t < k.lean { want = g.lean.0 as f32; } }
        m.play.sway += (want - m.play.sway) * (1.0 - (-dt * 9.0).exp());
        if input.up && let Some(t) = g.held.take() && t >= 0.09 { g.power = if g.power < 0.0 { -g.power } else { rules::power(t as f64, rules::FILL) }; g.go(Kick); g.play.kick = Some(0.0); g.ball = None; }
    }
    if g.phase == Kick && g.ball.is_none() && g.play.kick.is_some_and(|t| t >= TOUCH) {
        g.ball = Some(rules::shoot(g.aim, g.power));
        let (level, lean, aim) = (g.level, g.lean.0, g.aim);
        g.guess = Some(rules::guess(level, lean, aim, &mut g.dice));
        g.acc = 0.0;
        noise.push((Noise::Kick, 0.5 + g.power as f32 * 0.6));
    }
    if let (Some(mut b), Some(guess)) = (g.ball, g.guess) && g.back.is_none() {
        g.acc += dt as f64;
        while g.acc >= rules::STEP {
            g.acc -= rules::STEP;
            let v = b.speed();
            if let Some(what) = b.roll(Some(guess), g.level) {
                let h = hard(v);
                noise.push(match what { Hit::Post => { g.iron = true; (Noise::Post, h) } Hit::Net => (Noise::Net, h), Hit::Save => (Noise::Save, h), _ => (Noise::Ground, h * 0.6) });
            }
        }
        g.rolls(b.p, None);
        g.ball = Some(b);
        m.play.sway -= m.play.sway * (1.0 - (-dt * 8.0).exp());
        if b.t > k.quick {
            let down = (b.t - k.quick - k.dive).max(0.0) as f32;
            let d = m.play.dive.get_or_insert(Dive { guess, u: 0.0, down: 0.0, back: 0.0, shift: 0.0 });
            (d.u, d.down, d.back) = (rules::leap(g.level, b.t) as f32, down, ((down - 0.75) / 0.75).clamp(0.0, 1.0));
        }
        if b.state != Fate::Fly && !g.told {
            g.told = true;
            let goal = b.state == Fate::Goal;
            g.shots.push(goal);
            g.score += goal as u32;
            g.go(After);
            let line = if goal { g.pick(&GOAL) } else if b.state == Fate::Saved { g.pick(&SAVED) } else if g.iron { g.pick(&IRON) } else if b.p[1] > rules::HIGH { g.pick(&OVER) } else { g.pick(&WIDE) };
            g.cry(line, String::new(), 1.5);
            noise.push(if goal { (Noise::Cheer, 0.7) } else { (Noise::Aw, 0.6) });
            info!("balls: shot {} at {:?}, power {:.2}: {:?}", g.shots.len(), g.aim.map(|a| (a * 100.0).round() / 100.0), g.power, b.state);
        }
    }
    if g.phase == After {
        if g.t > 2.1 && !g.home && m.play.dive.is_some_and(|d| d.shift != 0.0) { g.home = true; let [x, z] = home(sp); m.a.go(x, z, Pace::Walk, 3.0); }
        if g.t > if m.play.dive.is_some() { 2.3 } else { 1.5 } && g.shots.len() < rules::SHOTS { m.play.dive = None; g.back = g.ball.map(|b| b.p); g.go(Bring); }
    }
    if g.phase == Bring && let Some(a) = g.back { // the ball comes back along the ground
        let u = ss(0.0, 0.85, g.t) as f64;
        let a = if a[0].abs() < 6.0 && a[2].abs() < 14.0 { a } else { [a[0].clamp(-4.0, 4.0), 0.0, -1.0] };
        g.rolls([a[0] * (1.0 - u), rules::BALL + (u * 9.0).sin().abs() * 0.12 * (1.0 - u), a[2] + (rules::MARK - a[2]) * u], None);
        if g.t > 0.85 && !m.a.busy() { g.back = None; g.lay(); g.go(Walk); }
    }
}

fn hoop(g: &mut Game, w: &mut Walk_, input: &Input, held: Option<DVec3>, dt: f32, noise: &mut Vec<(Noise, f32)>) {
    let sp = g.spot();
    if !g.playing() { return; }
    if let Some(n) = input.spot && n != g.at && matches!(g.phase, Walk | Ready) { g.at = n; g.go(Walk); }
    let f = &FROM[g.at];
    let face = facing(sp, f.at, [0.0, rules::RIM_A]);
    if g.begun && g.left > 0.0 { let was = g.left.ceil(); g.left = (g.left - dt as f64).max(0.0); let now = g.left.ceil(); if now != was && now <= 5.0 && now > 0.0 { noise.push((Noise::Tick, 1.0)); } }
    if g.phase == Walk {
        let there = w.to(f.at, face);
        if there || g.t > 8.0 {
            if !there { w.put(f.at, face); }
            if !g.begun { (g.begun, g.has) = (true, true); g.cry("Boshladik!", "Bosib turing, yashil joyda qo‘yib yuboring".into(), 2.2); noise.push((Noise::Whistle, 1.0)); }
            g.go(Ready);
        }
    }
    if matches!(g.phase, Ready | Load) { w.to(f.at, face); }
    if g.phase == Ready && input.down && g.has && g.left > 0.0 && g.play.hold > 0.7 { g.go(Load); g.held = Some(0.0); }
    if g.phase == Load {
        if let Some(t) = &mut g.held { *t += dt; }
        if input.up && let Some(t) = g.held.take() { if t < 0.09 { g.go(Ready); } else { g.power = if g.power < 0.0 { -g.power } else { rules::power(t as f64, rules::fills(g.run)) }; g.go(Throw); g.play.throws = Some(0.0); } }
    }
    g.play.load += (if g.phase == Load { 1.0 } else { 0.0 } - g.play.load) * (1.0 - (-dt * 9.0).exp());
    g.play.hold = (g.play.hold + if g.has || g.play.throws.is_some() || g.catch.is_some() { dt * 4.0 } else { -dt * 3.0 }).clamp(0.0, 1.0);
    if g.phase == Throw && let Some(t) = &mut g.play.throws {
        *t += dt;
        let t = *t;
        if g.has && t >= LEAVE {
            let b = rules::toss(g.at, g.power);
            (g.has, g.from, g.iron, g.told, g.acc, g.net) = (false, g.at, false, false, 0.0, 0.0);
            g.off = held.map(|h| ((h - city(sp, b.p)).as_vec3(), 0.0));
            (g.shown, g.ball) = (Some(b.p), Some(b));
        }
        if t > 0.8 { g.play.throws = None; g.go(Walk); }
    }
    if let Some((_, t)) = &mut g.off { *t += dt; if *t > 0.3 { g.off = None; } }
    if let Some(mut b) = g.ball {
        g.acc += dt as f64;
        while g.acc >= rules::STEP {
            g.acc -= rules::STEP;
            let v = b.speed();
            match b.drop() {
                Some(Hit::Hit) => {
                    g.run += 1;
                    let n = rules::points(g.from, g.run);
                    g.score += n;
                    let line = g.pick(&HIT);
                    g.cry(line, if g.run >= 3 { format!("+{n}, ketma-ket {} ta: ikki baravar", g.run) } else { format!("+{n}") }, 1.1);
                    noise.push((Noise::Net, 1.0));
                    if g.run >= 3 { noise.push((Noise::Cheer, 0.55)); }
                    info!("balls: hit from {}, power {:.2}, +{n}, {} in all, {:.0} s left", FROM[g.from].name, g.power, g.score, g.left);
                }
                Some(Hit::Rim) => { g.iron = true; noise.push((Noise::Rim, hard(v) * 1.1)); }
                Some(Hit::Board) => noise.push((Noise::Board, hard(v) * 1.1)),
                Some(Hit::Ground) => noise.push((Noise::Ground, hard(v) * 0.8)),
                _ => {}
            }
        }
        if b.state == Fate::Out && !g.told { g.told = true; g.run = 0; let line = if g.iron { g.pick(&RIM) } else { g.pick(&AIR) }; g.cry(line, String::new(), 0.9); info!("balls: missed from {}, power {:.2}", FROM[g.from].name, g.power); }
        g.rolls(b.p, Some(-(dt * 9.0).min(0.3)));
        if b.through.is_some() { g.net += dt; }
        g.ball = Some(b);
        if b.state != Fate::Fly && (b.p[1] < 0.2 || b.p[1] < 1.4 && b.state == Fate::Hit) { g.ball = None; if g.left > 0.0 { g.catch = Some((0.0, city(sp, b.p))); } }
    } else if g.net > 0.0 { g.net += dt; if g.net > 1.6 { g.net = 0.0; } }
    if let Some((t, _)) = &mut g.catch { *t += dt; if *t >= 0.62 { (g.catch, g.has) = (None, true); noise.push((Noise::Ground, 0.25)); } }
}

/// Whoever tries it out: chooses, aims and holds the button by itself, and does what goes wrong half way
fn drill(g: &mut Game, t: &mut Trial, input: &mut Input, _dt: f32, police: &mut Police, s: &mut Stage, hero: Entity) {
    if matches!(t.how, How::Stand | How::Card) { return; }
    let k = g.kind();
    // the window of a trial has no focus, which lets the button go
    input.up = false;
    match g.phase {
        Choose if g.t > 2.0 => input.click = Some(rules::STAKES.iter().position(|n| *n == t.stake).unwrap_or(0)),
        End if g.t > 3.0 => if t.again > 0 { t.again -= 1; input.click = Some(0); } else { input.click = Some(1); t.how = How::Stand; },
        Aim | Ready if g.t > 1.2 && g.held.is_none() => {
            if g.tries >= 2 && t.stop != Stop::None {
                info!("the drill: {:?}", t.stop);
                match std::mem::take(&mut t.stop) { Stop::Leave => input.quit = true, Stop::Walk => { (input.walk, g.away) = (true, 1.0); } /* nothing is a crime while the player is held */ Stop::Police => police.stars = 1, Stop::Fall => if let Ok(mut p) = s.people.get_mut(hero) { p.body.knock(Vec3::new(3.0, 1.0, 0.0)); }, Stop::Die => if let Ok(mut p) = s.people.get_mut(hero) { p.body.hurt(500.0, Vec3::X); }, Stop::None => {} }
                t.how = How::Stand;
                return;
            }
            g.tries += 1;
            if k == Kind::Hoop && g.tries.is_multiple_of(4) && t.how == How::Play { input.spot = Some((g.at + 1) % 3); return; }
            input.down = true;
        }
        Aim | Load if g.held.is_some_and(|h| h > 0.7) => {
            let side = if g.tries % 2 == 0 { 1.0 } else { -1.0 };
            // against the keeper's lean, or over the gate; a negative power is the one that is taken
            let (aim, p) = match (k, t.how) { (Kind::Gate, How::Lose) => ([side, 2.6], 1.0), (Kind::Gate, How::Win) => ([if g.lean.0 > 0.0 { -2.1 } else { 2.1 }, 1.5], 0.65), (Kind::Gate, _) => ([side * 1.9, 0.7], 0.6), (_, How::Lose) => (g.aim, 0.05), (_, How::Win) => (g.aim, rules::right(g.at)), _ => (g.aim, rules::right(g.at) + [0.0, 0.03, -0.05][g.tries as usize % 3]) };
            (g.aim, g.power, input.up) = (aim, -p, true);
        }
        _ => {}
    }
}

// ---------- what is seen

fn show_things(b: Res<Balls>, nets: Option<ResMut<Nets>>, mut meshes: ResMut<Assets<Mesh>>, me: Option<Res<Me>>, people: Query<&Person>, mut toys: Query<(&Toy, &mut Transform, &mut Visibility), Without<Sight>>, mut sight: Query<(&mut Transform, &mut Visibility), (With<Sight>, Without<Toy>)>, mut sheets: Query<(&Sheet, &mut Mesh3d)>) {
    let g = b.game.as_ref();
    for (toy, mut t, mut seen) in &mut toys {
        let at = g.filter(|g| g.kind() == toy.0 && g.phase != Choose).and_then(|g| {
            let sp = g.spot();
            let hold = || me.as_ref().and_then(|m| people.get(m.hero).ok()).and_then(|p| p.body.play.map(|q| p.body.root.0 + (p.body.root.1 * q.ball).as_dvec3()));
            if g.has { return hold(); }
            if let Some((c, from)) = g.catch { let u = (c / 0.62).min(1.0) as f64; return hold().map(|h| from.lerp(h, u) + DVec3::Y * (u * PI).sin() * 1.1); }
            g.shown.map(|p| city(sp, p) + g.off.map_or(DVec3::ZERO, |(d, t)| (d * (1.0 - ss(0.0, 0.22, t))).as_dvec3()))
        });
        seen.set_if_neq(if at.is_some() { Visibility::Visible } else { Visibility::Hidden });
        if let (Some(p), Some(g)) = (at, g) { *t = Transform::from_translation(p.as_vec3()).with_rotation(g.spin); }
    }
    if let Ok((mut t, mut seen)) = sight.single_mut() {
        let on = g.filter(|g| g.phase == Aim);
        seen.set_if_neq(if on.is_some() { Visibility::Visible } else { Visibility::Hidden });
        if let Some(g) = on { *t = Transform::from_translation(city(g.spot(), [g.aim[0], g.aim[1], 0.08]).as_vec3()).with_rotation(Quat::from_rotation_y(g.spot().heading as f32)); }
    }
    let Some(mut nets) = nets else { return };
    let (i, push) = g.map_or((0, None), |g| (g.i, match g.kind() { Kind::Gate => if g.back.is_none() { g.ball.and_then(|b| b.net).filter(|n| n[3] > 0.002).map(Push::Gate) } else { None }, Kind::Hoop => (g.net > 0.0 && g.net < 1.5).then_some(Push::Hoop(g.net)) }));
    if push.is_none() && !nets.pushed { return; }
    nets.pushed = push.is_some();
    for (s, mut m) in &mut sheets { // only the net that is hit has a shape of its own
        let hoop = ALL[s.0].kind == Kind::Hoop;
        let to = if push.is_some() && s.0 == i { &nets.own[hoop as usize] } else if hoop { &nets.hoop } else { &nets.gate };
        if m.0 != *to { m.0 = to.clone(); }
    }
    if let Some(p) = push {
        let k = matches!(p, Push::Hoop(_)) as usize;
        if let Some(mut m) = meshes.get_mut(&nets.own[k]) && let Some(VertexAttributeValues::Float32x3(l)) = m.attribute_mut(Mesh::ATTRIBUTE_POSITION) { match p { Push::Gate(n) => shapes::pushed_gate(&nets.rest[0], l, n), Push::Hoop(t) => shapes::pushed_hoop(&nets.rest[1], l, t) } }
    }
}
enum Push { Gate([f64; 4]), Hoop(f32) }

fn write(mut commands: Commands, mut b: ResMut<Balls>, face: Option<Res<Face>>, old: Query<Entity, With<screen::Root>>, mut fill: Query<&mut Node, With<screen::Fill>>) {
    if b.game.is_none() && b.drawn.is_none() { return; }
    let now = b.game.as_ref().map(Game::paper);
    if let (Ok(mut n), Some(g)) = (fill.single_mut(), &b.game) { let w = percent((g.bar() * 100.0).clamp(0.0, 100.0)); if n.width != w { n.width = w; } }
    if now == b.drawn { return; }
    let Some(face) = face else { return };
    for e in &old { commands.entity(e).try_despawn(); }
    if let Some(p) = &now { screen::draw(&mut commands, &face, p); }
    b.drawn = now;
}
fn sing(mut b: ResMut<Balls>, speaker: Res<Speaker>, settings: Res<Settings>) {
    if b.noise.is_empty() { return; }
    let seed = b.mix;
    for (i, (n, k)) in std::mem::take(&mut b.noise).into_iter().enumerate() { sounds::play(&speaker, n, k, settings.volume, seed.wrapping_add(i as u32 * 7919)); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stakes_have_a_limit_for_a_day_and_old_saves_load() {
        let mut k = Kept::default();
        assert_eq!(k.left(0.0), 50_000);
        k.stake(10_000, 5.0);
        k.stake(5_000, 9.0);
        assert_eq!((k.left(2000.0), k.left(2593.0)), (35_000, 50_000), "the same as the browser game");
        k.stake(5_000, 2600.0);
        assert_eq!((k.day, k.put), (1, 5_000));
        for _ in 0..9 { k.done(Kind::Gate, 3, true); }
        assert_eq!(k.gate, Best { best: 3, level: 6 });
        k.done(Kind::Gate, 1, false);
        assert_eq!(k.gate, Best { best: 3, level: 5 });
        assert_eq!([record(Kind::Gate, 0), record(Kind::Gate, 3), record(Kind::Hoop, 0), record(Kind::Hoop, 6)], [2, 3, 14, 50]);
        let s: Save = serde_json::from_str("{\"money\":5}").unwrap();
        assert_eq!((s.money, s.balls), (5, Kept::default()));
        let s: Save = serde_json::from_str("{\"money\":5,\"balls\":\"x\"}").unwrap();
        assert_eq!((s.money, s.balls), (5, Kept::default()), "trouble here costs no money");
    }
}
