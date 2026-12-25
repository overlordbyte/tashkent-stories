//! The telephone (T): apps, messages, jobs and a camera. It lies at the lower right; the player goes on walking or driving with it.
//!
//! Another part adds an app of its own with a few lines:
//! ```ignore
//! app.add_systems(Startup, |mut phone: ResMut<Phone>| phone.add(App { id: "uylar", name: "Uylar", colour: 0x3a7d5c, lines: &[&[[5.0, 28.0], [5.0, 14.0], [17.0, 5.0], [29.0, 14.0], [29.0, 28.0]]], rounds: &[] }))
//!    .add_systems(Update, homes.in_set(phone::Apps));
//! fn homes(mut phone: ResMut<Phone>) {
//!     if phone.asks("uylar") { phone.page(Page { title: "Uylar".into(), note: String::new(), rows: vec![Row::new("Oybekdagi uy").right("250 000 so‘m")] }); }
//!     if let Some(i) = phone.picked("uylar") { phone.close(); }
//! }
//! ```
//! A row with `.more()` leads one page deeper: `path()` then holds the numbers of the rows that were gone through, and the app fills the page for it.
//! `say` writes a short answer on the lower edge, `letter` sends the player a message, `badge` puts a number on an app, `barred` (police and the like) stops taxis and waiting.
//! Income and expenses appear in the bank by themselves; `save.phone.book("Uy ijarasi", -50_000)` right after the payment gives them a name.

pub mod apps;
mod camera;
pub mod jobs;
mod screen;
mod words;

use crate::arms::{Control, Fighter, Hand};
use crate::car::Paused;
use crate::city::Town;
use crate::look::{Solid, solid};
use crate::missions::{chime::{Chimes, Tune}, hud::Show};
use crate::people::{Moves, People, Person, body::{Mode as Moving, Pace}, crowd::Passer, hero::Me, looks::WHO, motion::bone};
use crate::ui::{Cover, Mode};
use crate::view::{Bench, Chase};
use bevy::input::{InputSystems, mouse::AccumulatedMouseScroll};
use bevy::math::DVec3;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use shared::physics::World as _;

// ---------- what is kept in the saved game

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Letter { pub who: String, pub text: String, /// the city's clock when it came
    pub at: String, pub read: bool }
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Entry { pub what: String, pub sum: i64 }
/// The newest is always the first
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Kept { pub sent: Vec<String>, pub letters: Vec<Letter>, pub book: Vec<Entry>, /// money after the last entry
    balance: Option<u64>, pub photos: u32 }
impl Kept {
    /// Writes an income or an expense into the bank's list. Call it right after the money has changed
    pub fn book(&mut self, what: &str, sum: i64) {
        if let Some(b) = &mut self.balance { *b = b.saturating_add_signed(sum); }
        self.book.insert(0, Entry { what: what.into(), sum });
        self.book.truncate(24);
    }
    pub fn unread(&self) -> usize { self.letters.iter().filter(|l| !l.read).count() }
}

// ---------- the telephone

/// `lines` and `rounds` (x, y, radius) are drawn on a square of 34
#[derive(Clone, Copy)]
pub struct App { pub id: &'static str, pub name: &'static str, pub colour: u32, pub lines: &'static [&'static [[f32; 2]]], pub rounds: &'static [[f32; 3]] }

#[derive(Clone, PartialEq, Default, Debug)]
pub struct Row { pub text: String, small: String, right: String, more: bool, off: bool, /// and its width by its height
    picture: Option<(Handle<Image>, f32)> }
impl Row {
    pub fn new(text: impl Into<String>) -> Row { Row { text: text.into(), ..default() } }
    pub fn small(self, t: impl Into<String>) -> Row { Row { small: t.into(), ..self } }
    pub fn right(self, t: impl Into<String>) -> Row { Row { right: t.into(), ..self } }
    /// Leads to another page
    pub fn more(self) -> Row { Row { more: true, ..self } }
    /// Only to be read
    pub fn off(self) -> Row { Row { off: true, ..self } }
    pub fn picture(self, h: Handle<Image>, wide: f32) -> Row { Row { picture: Some((h, wide)), ..self } }
}
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Page { pub title: String, pub note: String, pub rows: Vec<Row> }

#[derive(Resource, Default)]
pub struct Phone {
    apps: Vec<App>, open: bool, app: Option<&'static str>, path: Vec<usize>, /// chosen on the pages before
    was: Vec<usize>, at: usize, page: Page, picked: Option<usize>, fresh: bool, beat: f32, said: Option<(String, f32)>, badges: Vec<(&'static str, usize)>, post: Vec<(String, String)>, toast: Option<(String, String, f32)>,
    /// Why no taxi comes and nobody can wait now, for example while the police are after the player. Whoever sets it takes it away again
    pub barred: Option<&'static str>,
    /// The player stands still: a ride or a wait behind the dark screen
    pub still: bool,
}
impl Phone {
    pub fn add(&mut self, app: App) { self.apps.push(app); }
    #[allow(dead_code)] // for later parts
    pub fn is_open(&self) -> bool { self.open }
    pub fn shows(&self, id: &str) -> bool { self.open && self.app == Some(id) }
    /// The app is on the screen and its page is to be filled: just opened, another page, or half a second has gone
    pub fn asks(&self, id: &str) -> bool { self.shows(id) && (self.fresh || self.beat == 0.0) }
    /// The page has just been opened
    pub fn fresh(&self, id: &str) -> bool { self.shows(id) && self.fresh }
    pub fn path(&self) -> &[usize] { &self.path }
    pub fn page(&mut self, p: Page) { self.at = self.at.min(p.rows.len().saturating_sub(1)); if self.page != p { self.page = p; } }
    /// A row that was chosen in this picture
    pub fn picked(&self, id: &str) -> Option<usize> { self.picked.filter(|_| self.shows(id)) }
    pub fn say(&mut self, t: impl Into<String>) { self.said = Some((t.into(), 4.5)); }
    pub fn badge(&mut self, id: &'static str, n: usize) { match self.badges.iter_mut().find(|b| b.0 == id) { Some(b) => b.1 = n, None => self.badges.push((id, n)) } }
    /// A message for the player; it is kept in the saved game
    pub fn letter(&mut self, who: impl Into<String>, text: impl Into<String>) { self.post.push((who.into(), text.into())); }
    pub fn close(&mut self) { self.open = false; self.said = None; }

    fn unfold(&mut self) { (self.open, self.app, self.at, self.fresh, self.toast) = (true, None, 0, true, None); self.path.clear(); self.was.clear(); }
    fn enter(&mut self, app: &'static str) { (self.app, self.at, self.fresh, self.page) = (Some(app), 0, true, default()); self.path.clear(); self.was.clear(); }
    /// Right and down on the table of apps, or along the list
    fn step(&mut self, x: i32, y: i32) {
        let n = if self.app.is_none() { self.apps.len() } else { self.page.rows.len() } as i32;
        if n == 0 { return; }
        let at = self.at as i32;
        self.at = if self.app.is_some() { (at + y).rem_euclid(n) } else if y != 0 { let to = at + y * COLUMNS; if to < 0 || to >= n { at } else { to } } else { (at + x).rem_euclid(n) } as usize;
    }
    /// Whether anything came of it
    fn choose(&mut self) -> bool {
        if self.app.is_none() { let Some(a) = self.apps.get(self.at) else { return false }; let id = a.id; self.enter(id); return true; }
        let Some(r) = self.page.rows.get(self.at) else { return false };
        if r.off { return false; }
        if r.more { self.path.push(self.at); self.was.push(self.at); (self.at, self.fresh, self.page) = (0, true, default()); } else { self.picked = Some(self.at); }
        true
    }
    fn back(&mut self) {
        self.said = None;
        if self.path.pop().is_some() { (self.at, self.fresh, self.page) = (self.was.pop().unwrap_or(0), true, default()); }
        else if let Some(a) = self.app.take() { self.at = self.apps.iter().position(|b| b.id == a).unwrap_or(0); }
        else { self.close(); }
    }
}
const COLUMNS: i32 = 3;

/// The telephone listens to the keys. Whoever covers the screen does so before
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Keys;

/// The apps fill their pages here
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Apps;

/// Short lines on the screen for a while: somebody speaks, or a hint
#[derive(Resource, Default)]
pub struct Voice { sub: Option<(String, f32)>, tip: Option<(String, f32)> }
impl Voice {
    pub fn say(&mut self, show: &mut Show, who: &str, text: &str, secs: f32) { show.sub = Some((who.into(), text.into())); self.sub = Some((text.into(), secs)); }
    pub fn tip(&mut self, show: &mut Show, text: &str, secs: f32) { show.tip = text.into(); self.tip = Some((text.into(), secs)); }
}
fn hush(time: Res<Time>, mut v: ResMut<Voice>, mut show: ResMut<Show>) {
    if v.sub.is_none() && v.tip.is_none() { return; }
    let dt = time.delta_secs();
    // words that somebody else has written since then stay
    if let Some((t, left)) = &mut v.sub { *left -= dt; if *left <= 0.0 { if show.sub.as_ref().is_some_and(|s| s.1 == *t) { show.sub = None; } v.sub = None; } }
    if let Some((t, left)) = &mut v.tip { *left -= dt; if *left <= 0.0 { if show.tip == *t { show.tip.clear(); } v.tip = None; } }
}

pub struct PhonePlugin;
impl Plugin for PhonePlugin {
    fn build(&self, app: &mut App_) {
        app.init_resource::<Phone>().init_resource::<Voice>().init_resource::<Trial>()
            .add_systems(Startup, prop)
            .add_systems(PreUpdate, (press.before(crate::tuning::Doors), keys.after(crate::tuning::Doors).in_set(Keys)).chain().after(InputSystems))
            .configure_sets(Update, Apps.after(People::Think).after(crate::missions::play).before(People::Move).before(Control))
            .add_systems(Update, (hold.run_if(resource_exists::<Me>).before(Apps).after(People::Think).before(Control), hush.after(Apps), chased.before(Apps)))
            .add_systems(PostUpdate, in_hand.before(TransformSystems::Propagate));
        apps::plugin(app);
        jobs::plugin(app);
        camera::plugin(app);
        screen::plugin(app);
    }
}
use bevy::app::App as App_;

/// No taxi comes to somebody whom the police are after
fn chased(police: Res<crate::police::Police>, mut phone: ResMut<Phone>) {
    const WHY: &str = "Ortingizda politsiya bor. Avval undan qutuling.";
    let on = police.stars > 0 || police.holds();
    if on && phone.barred.is_none() { phone.barred = Some(WHY); } else if !on && phone.barred == Some(WHY) { phone.barred = None; }
}

fn keys(time: Res<Time<Real>>, mode: Res<State<Mode>>, (paused, chart, cover, bench, show): (Res<Paused>, Res<crate::metro::Chart>, Res<Cover>, Res<Bench>, Res<Show>), me: Option<Res<Me>>, people: Query<&Person>, eye: Res<camera::Camera>,
    mut phone: ResMut<Phone>, mut keys: ResMut<ButtonInput<KeyCode>>, mut mouse: ResMut<ButtonInput<MouseButton>>, mut wheel: ResMut<AccumulatedMouseScroll>, mut pads: Query<&mut Gamepad>, mut chimes: ResMut<Chimes>) {
    let (p, dt) = (&mut *phone, time.delta_secs().min(0.1));
    p.picked = None;
    p.beat = if p.beat > 0.5 { 0.0 } else { p.beat + dt };
    if let Some((_, t)) = &mut p.said { *t -= dt; if *t < 0.0 { p.said = None; } }
    if let Some((_, _, t)) = &mut p.toast { *t -= dt; if *t < 0.0 { p.toast = None; } }
    let hero = me.and_then(|m| people.get(m.hero).ok()).map(|p| &p.body);
    let able = *mode.get() == Mode::Playing && !paused.0 && !chart.open && !cover.0 && !bench.on && show.talk.is_none() && show.big.is_none() && !p.still && hero.is_some_and(|b| b.alive && !matches!(b.mode, Moving::Fall | Moving::Rise));
    if !able { if p.open { p.close(); } return; }
    let pad = |g: &Gamepad, b: GamepadButton| g.just_pressed(b);
    if !p.open {
        if keys.just_pressed(KeyCode::KeyT) || !show.below && pads.iter().any(|g| pad(g, GamepadButton::DPadUp)) { p.unfold(); chimes.0.push(Tune::Tap); for mut g in &mut pads { g.digital_mut().reset(GamepadButton::DPadUp); } }
        return;
    }
    if eye.on { return; }
    let any = |a: &[KeyCode], g: GamepadButton| keys.any_just_pressed(a.iter().copied()) || pads.iter().any(|q| pad(q, g));
    let (up, down) = (any(&[KeyCode::ArrowUp], GamepadButton::DPadUp), any(&[KeyCode::ArrowDown], GamepadButton::DPadDown));
    let (left, right) = (any(&[KeyCode::ArrowLeft], GamepadButton::DPadLeft), any(&[KeyCode::ArrowRight], GamepadButton::DPadRight));
    let ok = any(&[KeyCode::Enter, KeyCode::NumpadEnter], GamepadButton::South) || mouse.just_pressed(MouseButton::Left);
    let back = any(&[KeyCode::Escape, KeyCode::Backspace], GamepadButton::East) || mouse.just_pressed(MouseButton::Right);
    let shut = keys.just_pressed(KeyCode::KeyT);
    let roll = -(wheel.delta.y.signum() * (wheel.delta.y != 0.0) as u8 as f32) as i32;
    let was = (p.at, p.app, p.path.len());
    if up || down { p.step(0, down as i32 - up as i32); }
    if left || right { p.step(right as i32 - left as i32, 0); }
    if roll != 0 { if p.app.is_some() { p.step(0, roll); } else { p.step(roll, 0); } }
    if ok { let done = p.choose(); chimes.0.push(if done { Tune::Tap } else { Tune::Tick }); }
    else if back { p.back(); chimes.0.push(Tune::Tap); }
    else if shut { p.close(); chimes.0.push(Tune::Tap); }
    else if was != (p.at, p.app, p.path.len()) { chimes.0.push(Tune::Tick); }
    // nothing of this reaches the city; held down, the computer's own key repeat brings an arrow again
    for k in [KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft, KeyCode::ArrowRight, KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Escape, KeyCode::Backspace, KeyCode::KeyT] { keys.reset(k); }
    for b in [MouseButton::Left, MouseButton::Right] { mouse.reset(b); }
    wheel.delta = Vec2::ZERO;
    for mut g in &mut pads { for b in [GamepadButton::DPadUp, GamepadButton::DPadDown, GamepadButton::DPadLeft, GamepadButton::DPadRight, GamepadButton::South, GamepadButton::East] { g.digital_mut().reset(b); } }
}

/// The player holds it before their eyes, also while walking. A weapon goes away for it, and drawing one puts the telephone away
fn hold(mut phone: ResMut<Phone>, moves: Res<Moves>, me: Res<Me>, eye: Res<camera::Camera>, mut people: Query<&mut Person, Without<Passer>>, mut hand: ResMut<Hand>, mut fighters: Query<&mut Fighter>, mut trial: ResMut<Trial>, town: Res<Town>, mut chase: ResMut<Chase>, mut was: Local<(bool, bool)>) {
    let Ok(mut p) = people.get_mut(me.hero) else { return };
    match trial.act.take() {
        Some(Tap::At(x, z)) => { let y = town.city.height_at(x, z, 0.5); p.body.stand(DVec3::new(x, y, z), 0.0); }
        Some(Tap::Look(a, b)) => chase.look(a, b),
        Some(Tap::Die) => p.body.hurt(1000.0, Vec3::X),
        _ => {}
    }
    let clip = moves.0.acts[WHO[p.look as usize % WHO.len()].woman() as usize].phone[1];
    if phone.open && !was.0 && hand.armed && let Ok(mut f) = fighters.get_mut(me.hero) { hand.away(&mut f, &mut p.body); hand.list = 0.0; }
    if phone.open && was.0 && hand.armed { phone.close(); }
    let on = phone.open && !eye.on && p.body.mode == Moving::Walk && !p.body.pinned;
    if on && p.body.act != Some(clip) { p.body.act = Some(clip); }
    if !on && was.1 && p.body.act == Some(clip) { p.body.act = None; }
    if phone.open && !eye.on && p.want.pace == Pace::Sprint { p.want.pace = Pace::Run; }
    camera::gait(&eye, &mut p);
    *was = (phone.open, on);
}

// ---------- the thing in the hand

#[derive(Component)]
struct Prop;
fn prop(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut store: ResMut<Assets<Solid>>) {
    let case = store.add(solid(StandardMaterial { base_color: Color::srgb(0.02, 0.022, 0.028), perceptual_roughness: 0.35, ..default() }));
    let glass = store.add(solid(StandardMaterial { base_color: Color::srgb(0.05, 0.2, 0.24), emissive: LinearRgba::rgb(0.25, 0.75, 0.85), perceptual_roughness: 0.2, ..default() }));
    commands.spawn((Prop, Mesh3d(meshes.add(Cuboid::new(0.074, 0.152, 0.009))), MeshMaterial3d(case), Transform::default(), Visibility::Hidden))
        .with_children(|c| { c.spawn((Mesh3d(meshes.add(Cuboid::new(0.066, 0.138, 0.002))), MeshMaterial3d(glass), Transform::from_xyz(0.0, 0.0, 0.0045))); });
}
fn in_hand(phone: Res<Phone>, eye: Res<camera::Camera>, me: Option<Res<Me>>, people: Query<&Person>, mut prop: Query<(&mut Transform, &mut Visibility), With<Prop>>, mut up: Local<f32>, time: Res<Time>) {
    let Ok((mut t, mut seen)) = prop.single_mut() else { return };
    let body = me.and_then(|m| people.get(m.hero).ok()).map(|p| &p.body).filter(|b| phone.open && !eye.on && b.mode == Moving::Walk && b.alive && !b.pinned);
    *up = if body.is_some() { *up + time.delta_secs() } else { 0.0 };
    // it comes out of the pocket while the hand rises
    let to = if *up > 0.3 { Visibility::Visible } else { Visibility::Hidden };
    if *seen != to { *seen = to; }
    let Some(b) = body else { return };
    let ((at, turn), s) = (b.root, &b.shape);
    let p = |k: usize| at.as_vec3() + turn * s.p[bone::side(k, 1)];
    let (wrist, knuckle, head) = (p(bone::HAND), p(bone::MIDDLE), at.as_vec3() + turn * s.p[bone::HEAD] + Vec3::Y * 0.08);
    let ahead = (knuckle - wrist).normalize_or(Vec3::Y);
    let place = knuckle + ahead * 0.02;
    // its face to the eyes, its long side along the fingers
    let face = (head - place).normalize_or(Vec3::Y);
    let tall = (ahead - face * ahead.dot(face)).normalize_or(Vec3::Y);
    *t = Transform::from_translation(place + face * 0.022).with_rotation(Quat::from_mat3(&Mat3::from_cols(tall.cross(face), tall, face)));
}

// ---------- pressed by itself, for trying the telephone out

#[derive(Clone, Debug)]
enum Tap { Key(KeyCode), Click(MouseButton), Wheel(f32), At(f64, f64), Look(f32, f32), Die, Note(String) }
/// `job`: taxi or courier, and what goes wrong half way: `taxi,cancel`, `die`, `leave`
#[derive(Resource, Default)]
pub struct Trial { pub job: Option<String>, taps: Vec<(f32, Tap)>, t: f32, i: usize, held: Option<Tap>, act: Option<Tap> }
impl Trial {
    /// "2:t 3:down 4:enter 6:at,221,-810 8:note,uy": from second .. on: a key, click, right, wheel,1, a place, look,YAW,PITCH, die, or a line in the journal
    pub fn script(&mut self, text: &str) {
        self.taps = text.split_whitespace().filter_map(|p| {
            let (t, s) = p.split_once(':')?;
            let mut s = s.split(',');
            let name = s.next()?;
            let rest: Vec<&str> = s.collect();
            let n = |i: usize| rest.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
            Some((t.parse().ok()?, match name {
                "t" => Tap::Key(KeyCode::KeyT), "e" => Tap::Key(KeyCode::KeyE), "x" => Tap::Key(KeyCode::KeyX), "g" => Tap::Key(KeyCode::KeyG), "f" => Tap::Key(KeyCode::KeyF), "q" => Tap::Key(KeyCode::KeyQ), "m" => Tap::Key(KeyCode::KeyM),
                "up" => Tap::Key(KeyCode::ArrowUp), "down" => Tap::Key(KeyCode::ArrowDown), "left" => Tap::Key(KeyCode::ArrowLeft), "right" => Tap::Key(KeyCode::ArrowRight), "enter" => Tap::Key(KeyCode::Enter), "back" => Tap::Key(KeyCode::Backspace), "esc" => Tap::Key(KeyCode::Escape),
                "click" => Tap::Click(MouseButton::Left), "second" => Tap::Click(MouseButton::Right), "wheel" => Tap::Wheel(n(0) as f32), "at" => Tap::At(n(0), n(1)), "look" => Tap::Look(n(0) as f32, n(1) as f32), "die" => Tap::Die, "note" => Tap::Note(rest.join(",")), _ => return None,
            }))
        }).collect();
    }
}
fn press(time: Res<Time>, mode: Res<State<Mode>>, mut trial: ResMut<Trial>, mut keys: ResMut<ButtonInput<KeyCode>>, mut mouse: ResMut<ButtonInput<MouseButton>>, mut wheel: ResMut<AccumulatedMouseScroll>) {
    if trial.taps.is_empty() || *mode.get() != Mode::Playing { return; }
    match trial.held.take() { Some(Tap::Key(k)) => keys.release(k), Some(Tap::Click(b)) => mouse.release(b), _ => {} }
    trial.t += time.delta_secs();
    let Some((_, tap)) = trial.taps.get(trial.i).filter(|s| s.0 <= trial.t).cloned() else { return };
    trial.i += 1;
    match &tap { Tap::Key(k) => keys.press(*k), Tap::Click(b) => mouse.press(*b), Tap::Wheel(y) => wheel.delta.y = *y, Tap::Note(n) => info!("note {n}"), _ => trial.act = Some(tap.clone()) }
    trial.held = Some(tap);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phone() -> Phone {
        let mut p = Phone::default();
        for id in ["a", "b", "c", "d"] { p.add(App { id, name: id, colour: 0, lines: &[], rounds: &[] }); }
        p.unfold();
        p
    }
    #[test]
    fn pages_go_deeper_and_back() {
        let mut p = phone();
        p.step(0, 1);
        assert_eq!(p.at, 3);
        p.step(0, 1);
        assert_eq!(p.at, 3, "no app below");
        p.step(1, 0);
        p.step(1, 0);
        assert!(p.choose() && p.asks("b") && !p.asks("a"));
        p.page(Page { rows: vec![Row::new("1"), Row::new("2").more(), Row::new("3").off()], ..default() });
        assert!(p.choose() && p.picked("b") == Some(0) && p.picked("a").is_none());
        p.step(0, 1);
        assert!(p.choose() && p.path() == [1] && p.at == 0 && p.page.rows.is_empty());
        assert!(!p.choose(), "an empty page");
        p.back();
        assert!(p.path().is_empty() && p.at == 1 && p.shows("b"));
        p.page(Page { rows: vec![Row::new("1"), Row::new("2").more(), Row::new("3").off()], ..default() });
        p.step(0, 1);
        assert!(!p.choose());
        p.back();
        assert_eq!((p.app, p.at, p.open), (None, 1, true));
        p.back();
        assert!(!p.open);
    }
    #[test]
    fn a_strange_file_costs_no_money() {
        let s: crate::missions::save::Save = serde_json::from_str(r#"{"money": 7, "phone": {"letters": 5}}"#).unwrap();
        assert_eq!((s.money, s.phone), (7, Kept::default()));
        let mut k = Kept::default();
        for i in 0..40 { k.book("x", i); }
        assert_eq!((k.book.len(), k.book[0].sum, k.balance), (24, 39, None));
    }
    #[test]
    fn a_script_is_read() {
        let mut t = Trial::default();
        t.script("2:t 3.5:at,221,-810 4:nothing 5:note,a");
        assert_eq!(t.taps.len(), 3);
    }
}
