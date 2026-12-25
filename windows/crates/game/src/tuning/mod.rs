//! Garages: a small building in the street, and behind its door the player's own cars, the showroom and the tuning, as in `garage.js` of the browser game.

pub mod dress;
mod hall;
pub mod keep;
pub mod places;
mod screen;

use crate::car::{self, Driving, KINDS, Mine, Numbers, Paused, Ride};
use crate::city::Town;
use crate::garage::{Garage, Shown};
use crate::look::{Level, Quality, SkyLight, Solid, Sun};
use crate::missions::{Missions, chime::{Chimes, Tune}, hud::Show, marks::{AMBER, Mark}, save::Save};
use crate::people::{People, Person, body::{Mode as Moving, Seat}, hero::Me};
use crate::ui::{Cover, Mode, Touch};
use crate::view::Chase;
use crate::warm::Warm;
use bevy::ecs::system::SystemParam;
use bevy::input::{InputSystems, keyboard::{Key, KeyboardInput}, mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll}};
use bevy::math::DVec3;
use bevy::prelude::*;
use hall::{Decor, HALL};
use keep::Own;
use places::{ALL, Place};
use screen::{After, Bar, Desk, Page, Panel, Spot};
use shared::net::Key as Name;
use shared::physics::{Car, World as _};
use shared::style::Style;

/// The car under the lights of the garage
#[derive(Component)]
pub struct OnShow;

/// For trying the game out: a car that is not owned, and the garage to begin in
#[derive(Resource, Default)]
pub struct Trial { pub car: Option<u8>, pub garage: Option<usize>, /// before the door in the car, instead of inside
    pub seated: bool }
impl Trial { pub fn own(&self, save: &Save) -> Own { self.car.map_or_else(|| save.garage.own().clone(), Own::trial) } }

/// How the player came in
#[derive(Default)]
pub struct Came { seated: bool, /// in this car of their own
    pub id: Option<String>, /// or in one from the street, which can be given papers
    pub stray: Option<(u8, Style)> }

/// A bus or a lorry does not fit before the door: it waits in the street
const LONG: f32 = 7.0;

struct Sight { yaw: f32, pitch: f32, dist: f32, far: f32, y: f32, to: Option<[f32; 2]>, idle: f32, page: Page, turns: bool }
struct Open { place: Place, root: Entity, patch: Entity, middle: Vec3, shown: Option<(Entity, u8)>, coming: Option<(Entity, u8)>, wish: f32, sight: Sight, waited: f32, pub came: Came, pub desk: Desk, repeat: f32 }

#[derive(Clone, PartialEq, Default)]
enum Stage { #[default] Street, /// the screen grows dark
    Closing(usize), Inside, Leaving(Option<String>) }

#[derive(Resource, Default)]
pub struct Visit { stage: Stage, dark: f32, wait: f32, door: Option<usize>, say: Option<(&'static str, f32)>, open: Option<Open>, ring: Option<(Entity, usize)>, look: f32 }
impl Visit {
    /// The shutter goes up or down
    pub fn moves(&self) -> bool { matches!(self.stage, Stage::Closing(_) | Stage::Leaving(_)) }
    /// Nobody is inside or on the way in
    pub fn shut(&self) -> bool { self.stage == Stage::Street }
    /// Garages for the small map: the nearest one always, the others when they are not far
    pub fn map(&self, at: Vec2) -> impl Iterator<Item = (Vec2, bool)> {
        let d = move |p: &Place| Vec2::new(p.x as f32, p.z as f32).distance(at);
        let least = ALL.iter().map(d).fold(f32::MAX, f32::min);
        ALL.iter().map(move |p| (Vec2::new(p.x as f32, p.z as f32), d(p) <= least || d(p) < 900.0))
    }
}

/// The doors of the garages are looked after, and `Cover` is as they want it: who covers the screen as well comes before or after this
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Doors;

pub struct TuningPlugin;
impl Plugin for TuningPlugin {
    fn build(&self, app: &mut App) {
        dress::plugin(app);
        app.init_resource::<Visit>()
            .add_systems(Startup, (curtain, hall::begin))
            .add_systems(Update, hall::made.run_if(resource_exists::<hall::Making>))
            .add_systems(Update, houses.run_if(resource_added::<Town>))
            .add_systems(PreUpdate, step.in_set(Doors).after(InputSystems).run_if(resource_exists::<Town>).run_if(resource_exists::<Garage>))
            .add_systems(Update, hint.after(People::Think).before(People::Move).run_if(resource_exists::<Me>))
            .add_systems(Update, ring.run_if(resource_exists::<Town>).before(Driving))
            .add_systems(Update, (show, screen::draw).chain().after(People::After));
    }
}

fn houses(mut commands: Commands, mut town: ResMut<Town>, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut store: ResMut<Assets<Solid>>) {
    let all: Vec<Place> = ALL.iter().filter(|p| p.inside(&town.city)).copied().collect();
    for p in &all { town.city.add_walls(&p.walls()); }
    hall::fronts(&mut commands, &mut meshes, &mut images, &mut store, all.into_iter().map(|p| (p, 0.0)));
}

#[derive(Component)]
struct Curtain;
fn curtain(mut commands: Commands) { commands.spawn((Curtain, GlobalZIndex(40), BackgroundColor(Color::NONE), Visibility::Hidden, Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() })); }

/// The ring in front of the closest garage
fn ring(mut commands: Commands, time: Res<Time>, mut visit: ResMut<Visit>, me: Option<Res<Me>>, people: Query<&Person>) {
    visit.look -= time.delta_secs();
    if visit.look > 0.0 { return; }
    visit.look = 0.4;
    let near = me.and_then(|m| people.get(m.hero).ok().map(|p| p.body.place)).filter(|_| visit.open.is_none()).and_then(|at| ALL.iter().position(|p| (p.x - at.x).hypot(p.z - at.z) < 160.0));
    if visit.ring.map(|r| r.1) == near { return; }
    if let Some((e, _)) = visit.ring.take() { commands.entity(e).try_despawn(); }
    if let Some(i) = near { let [x, z, _] = ALL[i].pad(); let e = commands.spawn((Mark { blip: false, ..Mark::ring(Vec2::new(x as f32, z as f32), 2.1, 0.7, AMBER) }, Transform::default(), Visibility::default())).id(); visit.ring = Some((e, i)); }
}

fn hint(visit: Res<Visit>, mut me: ResMut<Me>) {
    if visit.stage != Stage::Street { me.hint = None; } else if let Some((t, _)) = visit.say { me.hint = Some(t); } else if visit.door.is_some() { me.hint = Some("E: garajga kirish"); }
}

#[derive(SystemParam)]
struct Scene<'w, 's> {
    commands: Commands<'w, 's>, meshes: ResMut<'w, Assets<Mesh>>, store: ResMut<'w, Assets<Solid>>, decor: Option<Res<'w, Decor>>, quality: Res<'w, Quality>, sky: Res<'w, SkyLight>, numbers: ResMut<'w, Numbers>, town: Res<'w, Town>, trial: ResMut<'w, Trial>,
    camera: Query<'w, 's, Entity, With<Camera3d>>, sun: Query<'w, 's, &'static mut Visibility, (With<Sun>, Without<Curtain>)>, rides: Query<'w, 's, (Entity, &'static Ride, Option<&'static mut Mine>)>, people: Query<'w, 's, &'static mut Person>,
    chase: ResMut<'w, Chase>, chimes: ResMut<'w, Chimes>, money: ResMut<'w, Show>, police: Res<'w, crate::police::Police>,
}
#[derive(SystemParam)]
struct Hands<'w, 's> {
    keys: ResMut<'w, ButtonInput<KeyCode>>, mouse: Res<'w, ButtonInput<MouseButton>>, pads: Query<'w, 's, &'static Gamepad>, letters: MessageReader<'w, 's, KeyboardInput>, moved: Res<'w, AccumulatedMouseMotion>, wheel: Res<'w, AccumulatedMouseScroll>,
    window: Query<'w, 's, &'static Window, With<bevy::window::PrimaryWindow>>, panel: Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform), With<Panel>>, bars: Query<'w, 's, (&'static Bar, &'static ComputedNode, &'static UiGlobalTransform)>, spots: Query<'w, 's, (&'static Spot, &'static Touch), Changed<Touch>>,
}

fn step(time: Res<Time<Real>>, mode: Res<State<Mode>>, paused: Res<Paused>, missions: Option<Res<Missions>>, warm: Res<Warm>, mut me: Option<ResMut<Me>>, mut save: ResMut<Save>, mut visit: ResMut<Visit>, mut cover: ResMut<Cover>, mut s: Scene, mut h: Hands, dressed: Query<&Shown>, mut curtain: Query<(&mut Visibility, &mut BackgroundColor), With<Curtain>>) {
    let v = &mut *visit;
    let dt = time.delta_secs().min(0.1);
    let hero = me.as_ref().map(|m| m.hero).filter(|_| *mode.get() == Mode::Playing);
    let alive = hero.and_then(|e| s.people.get(e).ok()).is_some_and(|p| p.body.alive);
    if let Some((_, t)) = &mut v.say { *t -= dt; if *t < 0.0 { v.say = None; } }
    if v.stage != Stage::Street && hero.is_none() { // the game was left or the network was lost
        v.take_down(&mut s);
        (v.stage, v.dark) = (Stage::Street, 0.0);
    }
    match v.stage.clone() {
        Stage::Street => {
            // back in the street it stays dark until the car has its body
            let bare = v.dark >= 1.0 && v.wait < 3.0 && me.as_ref().is_some_and(|m| dressed.get(m.own).is_ok_and(|d| !d.dressed));
            if bare { v.wait += dt; } else { (v.dark, v.wait) = ((v.dark - dt / 0.35).max(0.0), 0.0); }
            v.door = None;
            if let (Some(me), Some(hero)) = (&me, hero) && !paused.0 && alive { v.street(me, hero, &mut s, &mut h, missions.as_deref()); }
        }
        Stage::Closing(i) => {
            v.dark = (v.dark + dt / 0.3).min(1.0);
            if !alive { v.stage = Stage::Street; }
            else if v.dark >= 1.0 {
                if s.decor.is_some() && let Some(me) = &me { let t = std::time::Instant::now(); v.enter(ALL[i], me, &save, &mut s); info!("in the garage {}, built in {:.0} ms", ALL[i].name, t.elapsed().as_secs_f32() * 1e3); v.stage = Stage::Inside; }
            }
        }
        Stage::Inside => {
            let after = v.inside(dt, &mut save, &mut s, &mut h);
            let open = v.open.as_mut().unwrap();
            open.waited += dt;
            let ready = open.shown.is_some_and(|c| dressed.get(c.0).is_ok_and(|d| d.dressed)) && open.waited > 0.25 && (warm.waiting() == 0 || open.waited > 6.0) || open.waited > 20.0;
            if ready && v.dark >= 1.0 { info!("the hall is ready after {:.1} s", open.waited); }
            if ready || v.dark < 1.0 { v.dark = (v.dark - dt / 0.35).max(0.0); }
            if let After::Leave(id) = after && v.dark < 0.5 { v.stage = Stage::Leaving(id); }
            if !alive { v.stage = Stage::Leaving(None); }
        }
        Stage::Leaving(id) => {
            v.dark = (v.dark + dt / 0.3).min(1.0);
            if v.dark >= 1.0 && let Some(me) = &mut me { v.leave(id, me, &mut save, &mut s); v.stage = Stage::Street; }
        }
    }
    let on = v.stage != Stage::Street;
    if cover.0 != on { cover.0 = on; if let Some(me) = &mut me { me.hold = on; } }
    if on { // nothing of this reaches the game
        h.keys.clear_just_pressed(KeyCode::Escape);
        h.keys.clear_just_pressed(KeyCode::KeyE);
        h.keys.clear_just_pressed(KeyCode::KeyX);
    }
    if let Ok((mut seen, mut c)) = curtain.single_mut() {
        let to = if v.dark > 0.0 { Visibility::Inherited } else { Visibility::Hidden };
        if *seen != to { *seen = to; }
        if v.dark > 0.0 { c.0 = Color::srgba(0.0, 0.0, 0.0, v.dark); }
    }
}

impl Visit {
    /// Outside: is there a door, and does the player want to go in
    fn street(&mut self, me: &Me, hero: Entity, s: &mut Scene, h: &mut Hands, missions: Option<&Missions>) {
        if me.caught { return; }
        let Ok(mut person) = s.people.get_mut(hero) else { return };
        let b = &mut person.body;
        if let Some(i) = s.trial.garage.filter(|_| b.mode == Moving::Walk) {
            s.trial.garage = None;
            if !s.trial.seated { self.stage = Stage::Closing(i); return; }
            let [x, z, turn] = ALL[i].pad();
            if let Ok((_, r, Some(mut m))) = s.rides.get_mut(me.own) {
                let [x, z, turn] = if r.cabin.size.y < LONG { [x, z, turn] } else { s.town.city.place_on_road(x, z).unwrap_or([x, z, turn]) };
                m.car.reset(&s.town.city, x, z, turn, 1.0); b.sit(Seat { car: me.own, n: 0 }); }
            return;
        }
        let ride = me.drives.and_then(|e| s.rides.get(e).ok()).filter(|_| b.mode == Moving::Seat);
        let (at, reach) = match &ride { Some((_, r, _)) if r.vehicle.speed.length() < 1.5 && !me.leaving => (r.vehicle.place, 4.5), None if b.mode == Moving::Walk => (b.place, 3.6), _ => return };
        self.door = ALL.iter().position(|p| { let [x, z, _] = p.pad(); (x - at.x).hypot(z - at.z) < reach });
        let Some(i) = self.door else { return };
        if !(h.keys.just_pressed(KeyCode::KeyE) || h.pads.iter().any(|g| g.just_pressed(GamepadButton::DPadRight))) { return; }
        h.keys.clear_just_pressed(KeyCode::KeyE);
        let no = if missions.is_some_and(Missions::busy) { Some("Missiya vaqtida garaj yopiq") } else if s.police.stars > 0 { Some("Avval politsiyadan qutuling") } else if ride.as_ref().is_some_and(|(_, r, _)| KINDS[r.kind as usize].entry.police()) { Some("Garaj politsiya mashinasini olmaydi") } else if ride.as_ref().is_some_and(|(_, r, _)| r.pedals().is_some()) { Some("Garaj velosiped olmaydi") } else if ride.is_some_and(|(_, r, _)| r.people[1..].iter().any(Option::is_some)) { Some("Avval yo‘lovchi tushsin") } else { None };
        if let Some(t) = no { self.say = Some((t, 3.5)); s.chimes.0.push(Tune::No); } else { self.stage = Stage::Closing(i); s.chimes.0.push(Tune::Tap); }
    }

    /// Behind the dark screen: the hall is built, and the player's own body waits behind the wall or in the car before the door
    fn enter(&mut self, place: Place, me: &Me, save: &Save, s: &mut Scene) {
        let mut came = Came::default();
        let [x, z, turn] = place.pad();
        if let Some((e, r, Some(mut m))) = me.drives.and_then(|e| s.rides.get_mut(e).ok()) {
            came.seated = true;
            if e == me.own && s.trial.car.is_none() { came.id = Some(save.garage.now.clone()); } else {
                let [_, red, green, blue] = car::colour(r.kind, r.colour).to_be_bytes();
                came.stray = Some((r.kind, r.style.unwrap_or(Style { colour: [red, green, blue], plate: crate::plate::text(r), ..default() })));
            }
            if r.cabin.size.y < LONG { m.car.reset(&s.town.city, x, z, turn, 1.0); }
        } else if let Ok(mut p) = s.people.get_mut(me.hero) {
            let ([x, z], health) = (place.point(0.0, -places::SIZE[1] / 2.0), p.body.health);
            p.body.stand(DVec3::new(x, 0.0, z), place.heading as f32);
            p.body.health = health;
        }
        let middle = Vec3::new(place.x as f32, hall::DEEP, place.z as f32);
        let (root, patch) = hall::build(&mut s.commands, &mut s.meshes, &mut s.store, s.decor.as_ref().unwrap(), middle, s.quality.0 != Level::Low);
        if let Ok(c) = s.camera.single() { s.commands.entity(c).insert(s.decor.as_ref().unwrap().mirror.clone()); }
        for mut v in &mut s.sun { *v = Visibility::Hidden; }
        let id = came.id.clone().unwrap_or(save.garage.now.clone());
        let sight = Sight { yaw: 0.7, pitch: 0.16, dist: 6.0, far: 6.0, y: 0.7, to: None, idle: 0.0, page: Page::Home, turns: false };
        self.open = Some(Open { place, root, patch, middle, shown: None, coming: None, wish: 0.0, sight, waited: 0.0, came, desk: Desk::new(id), repeat: 0.0 });
    }

    fn take_down(&mut self, s: &mut Scene) {
        let Some(o) = self.open.take() else { return };
        for e in [Some(o.root), Some(o.patch), o.shown.map(|c| c.0), o.coming.map(|c| c.0)].into_iter().flatten() { s.commands.entity(e).try_despawn(); }
        if let Ok(c) = s.camera.single() { s.commands.entity(c).insert(s.sky.0.clone()); }
        for mut v in &mut s.sun { *v = Visibility::Inherited; }
        s.chase.scene = None;
    }

    /// Back in the street, in the car with this id or the way one came in
    fn leave(&mut self, id: Option<String>, me: &mut Me, save: &mut Save, s: &mut Scene) {
        let Some(o) = &mut self.open else { return };
        let (place, came) = (o.place, std::mem::take(&mut o.came));
        self.take_down(s);
        let Ok(health) = s.people.get(me.hero).map(|p| (p.body.health, p.body.alive)) else { return };
        s.chase.behind(place.heading as f32);
        if !health.1 { return; }
        let id = id.or(came.id);
        if id.is_some() { s.trial.car = None; }
        let [x, z, turn] = place.pad();
        if let Some(id) = id {
            save.take(&id);
            let own = save.garage.own().clone();
            // both the car that was somewhere in the city and the one that came to the door make room
            for e in [Some(me.own), me.drives].into_iter().flatten() { s.commands.entity(e).try_despawn(); }
            let taken = s.rides.iter().any(|(e, r, _)| e != me.own && Some(e) != me.drives && r.vehicle.place.y > -100.0 && (r.vehicle.place.x - x).hypot(r.vehicle.place.z - z) < 5.0);
            let at = if taken || KINDS[own.kind() as usize].cabin.size.y >= LONG { s.town.city.place_on_road(x, z).unwrap_or([x, z, turn]) } else { [x, z, turn] };
            let (e, ride) = car::put_own(&mut s.commands, &s.town, &mut s.numbers, &own, at);
            info!("drives out in {} with {}", KINDS[own.kind() as usize].entry.id, own.style().plate());
            me.own = e;
            let Ok(mut p) = s.people.get_mut(me.hero) else { return };
            p.body.stand(ride.vehicle.outside(ride.cabin.door(0)), at[2] as f32);
            p.body.health = health.0;
            p.body.sit(Seat { car: e, n: 0 });
        } else if !came.seated {
            let [x, z] = place.point(2.9, 1.5);
            if let Ok(mut p) = s.people.get_mut(me.hero) { p.body.stand(DVec3::new(x, s.town.city.height_at(x, z, 1.0), z), place.heading as f32); p.body.health = health.0; }
            // the own car that waits somewhere changes its look, too
            let own = s.trial.own(save);
            if let Ok((e, r, Some(m))) = s.rides.get(me.own) && r.people.iter().all(Option::is_none) && (r.kind != own.kind() || r.style != Some(own.style())) {
                let at = [m.car.p[0], m.car.p[2], m.car.heading()];
                s.commands.entity(e).try_despawn();
                me.own = car::put_own(&mut s.commands, &s.town, &mut s.numbers, &own, at).0;
            }
        }
    }

    fn inside(&mut self, dt: f32, save: &mut Save, s: &mut Scene, h: &mut Hands) -> After {
        let o = self.open.as_mut().unwrap();
        o.desk.tick(dt);
        let mut after = After::Stay;
        if o.waited < 0.1 || self.dark > 0.9 { h.letters.clear(); o.look(dt, save, s, h, false); return after; }
        let mut tunes = Vec::new();
        let (d, came) = (&mut o.desk, &mut o.came);
        // letters of a number plate
        for e in h.letters.read().filter(|e| e.state.is_pressed()) { match &e.logical_key { Key::Backspace => d.letter(None, save), Key::Character(c) => for c in c.chars() { d.letter(Some(c), save); }, _ => {} } }
        // keys; held down they repeat
        let k = &h.keys;
        let pad = |b: GamepadButton| h.pads.iter().any(|g| g.pressed(b));
        let way = [(KeyCode::ArrowUp, GamepadButton::DPadUp, -1, false), (KeyCode::ArrowDown, GamepadButton::DPadDown, 1, false), (KeyCode::ArrowLeft, GamepadButton::DPadLeft, -1, true), (KeyCode::ArrowRight, GamepadButton::DPadRight, 1, true)].into_iter().find(|w| k.pressed(w.0) || pad(w.1));
        if let Some((key, button, by, side)) = way {
            if k.just_pressed(key) || h.pads.iter().any(|g| g.just_pressed(button)) { o.repeat = 0.38; d.step(by, side, save, came, &mut tunes); } else { o.repeat -= dt; if o.repeat <= 0.0 { o.repeat += 0.075; d.step(by, side, save, came, &mut tunes); } }
        }
        let press = |a: KeyCode, b: KeyCode, g: GamepadButton| k.just_pressed(a) || k.just_pressed(b) || h.pads.iter().any(|p| p.just_pressed(g));
        if press(KeyCode::Enter, KeyCode::NumpadEnter, GamepadButton::South) { after = d.press(save, came, &mut tunes); }
        if press(KeyCode::Escape, KeyCode::Escape, GamepadButton::East) { after = d.back(save, came, &mut tunes); }
        // mouse
        for (spot, t) in &h.spots { if *t == Touch::Pressed { after = d.click(spot.0, save, came, &mut tunes); break; } }
        let cursor = h.window.single().ok().and_then(Window::physical_cursor_position);
        if let Some(i) = d.dragging() {
            let v = cursor.filter(|_| h.mouse.pressed(MouseButton::Left)).and_then(|c| { let (_, n, t) = h.bars.iter().find(|b| b.0.0 == i)?; (n.size().x > 0.0).then(|| (t.inverse().transform_point2(c).x / n.size().x + 0.5).clamp(0.0, 1.0)) });
            if v.is_some() || !h.mouse.pressed(MouseButton::Left) { let rows = d.rows(save, came); d.drag_to(v, save, &rows); }
        }
        let over = cursor.is_some_and(|c| h.panel.iter().any(|(n, t)| n.contains_point(*t, c)));
        if over && h.wheel.delta.y != 0.0 { d.scroll(-h.wheel.delta.y.signum() as i32 * 2); }
        if !tunes.is_empty() { s.money.money = save.money; }
        s.chimes.0.extend(tunes);
        o.look(dt, save, s, h, !over);
        after
    }
}

impl Open {
    /// The camera goes round the car; the page chooses the side, the mouse any other
    fn look(&mut self, dt: f32, save: &Save, s: &mut Scene, h: &Hands, free: bool) {
        let v = &mut self.sight;
        let (kind, _) = self.desk.show(&save.garage);
        let size = KINDS[kind as usize].cabin.size;
        let k = hall::stretch(size.y);
        let far = (size.y * 1.02 + 1.7).clamp(3.4, 15.0);
        if v.far != far { (v.dist, v.far) = (far, far); }
        v.y = (size.z * 0.45).clamp(0.45, 1.3);
        if v.page != self.desk.page { v.page = self.desk.page; if let Some(t) = screen::sight(v.page) { v.to = Some(t); } }
        if h.mouse.just_pressed(MouseButton::Left) { v.turns = free; }
        if !h.mouse.pressed(MouseButton::Left) { v.turns = false; }
        v.idle += dt;
        let mut by = if v.turns { h.moved.delta * Vec2::new(0.006, 0.004) } else { Vec2::ZERO };
        for g in &h.pads { let r = g.right_stick(); if r.length() > 0.12 { by += Vec2::new(r.x, -r.y) * dt * 2.0; } }
        if by != Vec2::ZERO { v.yaw -= by.x; v.pitch = (v.pitch + by.y).clamp(0.0, 0.75); (v.to, v.idle) = (None, 0.0); }
        if free && h.wheel.delta.y != 0.0 { v.dist = (v.dist * (-h.wheel.delta.y.signum() * 0.08).exp()).clamp(v.far * 0.6, v.far * 1.2); v.idle = 0.0; }
        if let Some(t) = v.to {
            let q = 1.0 - (-dt * 5.0).exp();
            let d = (t[0] - v.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            v.yaw += d * q;
            v.pitch += (t[1] - v.pitch) * q;
            if d.abs() < 0.004 { v.to = None; v.idle = 0.0; }
        } else if v.idle > 6.0 { v.yaw += dt * 0.12 * ((v.idle - 6.0) / 2.0).min(1.0); }
        let ((sx, sz), (sp, cp), d) = (v.yaw.sin_cos(), v.pitch.sin_cos(), v.dist);
        let (x, z) = (HALL.x / 2.0 * k - 0.7, HALL.y / 2.0 * k - 0.7);
        let place = Vec3::new((sx * cp * d).clamp(-x, x), (v.y + sp * d).clamp(0.25, HALL.z - 0.6), (sz * cp * d).clamp(-z, z));
        let side = d * 0.24;
        let aim = Vec3::new(-sz * side, v.y - d * 0.06, sx * side);
        s.chase.scene = Some(Transform::from_translation(self.middle + place).looking_at(self.middle + aim, Vec3::Y));
    }
}

/// The car under the lights: another one takes its place as soon as it is ready
fn show(mut commands: Commands, time: Res<Time<Real>>, mut visit: ResMut<Visit>, save: Res<Save>, town: Option<Res<Town>>, mut garage: Option<ResMut<Garage>>, mut cars: Query<(&mut Ride, &Shown, &mut Visibility), With<OnShow>>, mut places: Query<&mut Transform, Without<hall::Lamp>>, mut lamps: Query<(&hall::Lamp, Option<&mut SpotLight>, Option<&mut PointLight>)>, mut patches: Query<&mut Visibility, Without<OnShow>>) {
    let (Some(o), Some(town), Some(garage)) = (&mut visit.open, town, &mut garage) else { return };
    let (kind, style) = o.desk.show(&save.garage);
    let level = |kind: u8, s: &Style| { let c = Car::new(&town.city, shared::style::tuned(KINDS[kind as usize].entry, s), o.place.x, o.place.z, 0.0); (c.origin()[1] - town.city.height_at(o.place.x, o.place.z, 0.0)) as f32 };
    if let Some((e, k)) = o.coming {
        if k != kind { commands.entity(e).try_despawn(); (o.coming, o.wish) = (None, 0.0); }
        else if cars.get(e).is_ok_and(|c| c.1.dressed) {
            if let Some((was, _)) = o.shown { commands.entity(was).try_despawn(); }
            (o.shown, o.coming) = (Some((e, k)), None);
        }
    }
    let there = o.shown.or(o.coming);
    if o.shown.map(|c| c.1) != Some(kind) && o.coming.is_none() {
        o.wish += time.delta_secs();
        if garage.get(kind).is_some() || o.wish > 0.15 || there.is_none() {
            let mut ride = Ride::at(Name { owner: 99, number: 999 }, kind, car::OWN_COLOUR, 0, o.middle + Vec3::Y * level(kind, &style), Quat::IDENTITY);
            ride.style = Some(style);
            let e = car::show(&mut commands, ride);
            commands.entity(e).insert((OnShow, Visibility::Hidden));
            (o.coming, o.wish) = (Some((e, kind)), 0.0);
        }
    }
    let Some((e, k)) = o.shown else { return };
    let Ok((mut ride, _, mut seen)) = cars.get_mut(e) else { return };
    if *seen != Visibility::Inherited { *seen = Visibility::Inherited; }
    if k == kind && ride.style != Some(style) { ride.vehicle.place.y = (o.middle.y + level(kind, &style)) as f64; ride.style = Some(style); }
    let size = ride.cabin.size;
    if let Ok(mut t) = places.get_mut(o.root) { hall::resize(hall::stretch(size.y), &mut t, &mut lamps); }
    if let Ok(mut t) = places.get_mut(o.patch) { t.translation.z = o.middle.z + ride.cabin.mid; t.scale = Vec3::new(size.x * 1.16, 1.0, size.y * 1.08); }
    if let Ok(mut v) = patches.get_mut(o.patch) { *v = Visibility::Inherited; }
}
