//! The player's side of fighting: which weapon, where it points, when it fires, and the camera over the shoulder and through the scope.

use super::{Control, Fighter, Load, hold_of, throws, trace::{Field, Shells, What}};
use super::fx::Fx;
use super::kinds::{ARMS, FISTS, PISTOL, Weapon, arm};
use crate::car::{Paused, Ride};
use crate::traffic::{Parked, Passing};
use crate::city::Town;
use crate::people::{Dice, Person, body::{Body, Mode}, hero::Me};
use crate::ui::Mode as Screen;
use crate::view::{Bench, Chase};
use bevy::ecs::system::SystemParam;
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::math::DVec3;
use bevy::prelude::*;

/// What the player is doing with a weapon, for the camera and the screen
#[derive(Resource)]
pub struct Hand {
    /// something is drawn, be it the bare fists
    pub armed: bool, /// somebody was talking in the last step
    held: bool, /// how far the camera is at the shoulder, 0 to 1
    pub zoom: f32, /// looking through a scope of this magnification
    pub lens: Option<f32>, /// the crosshair is on somebody alive
    pub foe: bool, /// blinded, 0 to 1
    pub dazzle: f32, /// inside smoke
    pub haze: f32, /// what the last shot did: 1 a hit, 2 a kill
    pub connect: u8, pub mark: (f32, bool), /// where the camera stands and looks
    pub eye: Vec3, pub ahead: Vec3, /// seconds that the list of weapons is still shown
    pub list: f32, pub kick: f32, /// a match: nothing comes back by itself
    pub strict: bool, last: u8, in_slot: [Option<u8>; 7], first: [u8; 7], pressed: bool, fill: f32,
}
impl Default for Hand { fn default() -> Self { Hand { armed: false, held: false, zoom: 0.0, lens: None, foe: false, dazzle: 0.0, haze: 0.0, connect: 0, mark: (0.0, false), eye: Vec3::ZERO, ahead: Vec3::Z, list: 0.0, kick: 0.0, strict: false, last: PISTOL, in_slot: [None; 7], first: [0; 7], pressed: false, fill: 0.0 } } }

fn in_slot(f: &Fighter, n: u8) -> Vec<u8> { (0..ARMS.len() as u8).filter(|k| arm(*k).slot == n && f.bag[*k as usize].is_some()).collect() }

impl Hand {
    /// A blast nearby throws the camera a little, once
    pub fn jolt(&mut self, k: f32, dice: &mut Dice) { self.kick += k * 0.09 * if dice.roll() < 0.5 { -1.0 } else { 1.0 }; }
    /// The weapon that a number key would take
    pub fn next_in(&self, f: &Fighter, n: u8) -> Option<u8> { let l = in_slot(f, n); if self.armed && f.arm().slot == n { return Some(f.id); } self.in_slot[n as usize].filter(|k| l.contains(k)).or_else(|| l.first().copied()) }

    /// The same key again takes the next weapon of its kind, after the last one the hands are empty
    fn slot(&mut self, f: &mut Fighter, b: &mut Body, n: u8) {
        let l = in_slot(f, n);
        if l.is_empty() { return; }
        let Some(i) = l.iter().position(|k| self.armed && *k == f.id) else { let k = self.next_in(f, n).unwrap(); self.first[n as usize] = k; return self.pick(f, b, k) };
        let first = l.iter().position(|k| *k == self.first[n as usize]).unwrap_or(0);
        let next = (i + 1) % l.len();
        if next == first { self.away(f, b); } else { self.pick(f, b, l[next]); }
    }
    pub fn pick(&mut self, f: &mut Fighter, b: &mut Body, k: u8) {
        self.list = 2.6;
        if f.bag[k as usize].is_none() || !b.alive || !matches!(b.mode, Mode::Walk | Mode::Seat) || b.mode == Mode::Seat && !arm(k).short() { return; }
        (self.armed, self.last, self.in_slot[arm(k).slot as usize]) = (true, k, Some(k));
        f.equip(k);
        f.stay = arm(k).melee();
        hold_of(b).guarding = f.stay;
    }
    pub fn away(&mut self, f: &mut Fighter, b: &mut Body) { self.list = 2.6; self.armed = false; f.equip(FISTS); f.stay = false; let h = hold_of(b); (h.guarding, h.aiming) = (false, false); }
    /// One further or back through everything
    fn roll(&mut self, f: &mut Fighter, b: &mut Body, by: i32) {
        let seat = b.mode == Mode::Seat;
        let mut l: Vec<u8> = (1..ARMS.len() as u8).filter(|k| f.bag[*k as usize].is_some() && (!seat || arm(*k).short())).collect();
        l.sort_by_key(|k| arm(*k).slot);
        let n = l.len() as i32 + 1; // 0 is empty hands
        let i = l.iter().position(|k| self.armed && *k == f.id).map_or(0, |i| i as i32 + 1);
        match (i + by).rem_euclid(n) { 0 => self.away(f, b), i => { let k = l[i as usize - 1]; self.first[arm(k).slot as usize] = k; self.pick(f, b, k) } }
    }
}

/// Fights by itself, for trying the game out: "2:arm,9 3:aim 4:fire 5:rest 6:load 7:punch 8:face"
#[derive(Clone, Copy, Debug)]
enum Step { Arm(u8), Aim, Fire, Rest, Load, Punch, /// looks at the nearest person from now on
    Face, /// the same with a vehicle
    Car, /// straight on again
    Free, Look(f32, f32), /// a line in the journal: time for a picture of the screen
    Note(u8), /// puts the nearest person so many metres ahead
    Near(f32), /// goes to the nearest parked vehicle, so many metres to its left
    Kerb(f32), /// goes so many metres ahead of the nearest vehicle that drives by
    Street(f32) }
#[derive(Resource, Default)]
pub struct Drill { steps: Vec<(f32, Step)>, t: f32, i: usize, aim: bool, fire: bool, face: Option<bool> }
impl Drill {
    pub fn read(text: &str) -> Drill {
        let steps = text.split_whitespace().filter_map(|p| {
            let (t, s) = p.split_once(':')?;
            let mut s = s.split(',');
            let name = s.next()?;
            let mut n = s.map(|v| v.parse::<f32>().unwrap_or(0.0));
            let step = match name { "arm" => Step::Arm(n.next()? as u8), "aim" => Step::Aim, "fire" => Step::Fire, "rest" => Step::Rest, "load" => Step::Load, "punch" => Step::Punch, "face" => Step::Face, "car" => Step::Car, "free" => Step::Free, "near" => Step::Near(n.next()?), "kerb" => Step::Kerb(n.next()?), "street" => Step::Street(n.next()?), "note" => Step::Note(n.next()? as u8), "look" => Step::Look(n.next()?, n.next()?), _ => return None };
            Some((t.parse().ok()?, step))
        }).collect();
        Drill { steps, ..default() }
    }
}

pub fn plugin(app: &mut App) { app.init_resource::<Hand>().init_resource::<Drill>().add_systems(Update, control.in_set(Control).before(super::faces)); }

/// Everything there is, for the free city
pub fn all() -> Fighter { let mut f = Fighter::default(); for (i, w) in ARMS.iter().enumerate() { f.bag[i] = Some(Load { mag: w.mag, spare: w.spare }); } f }

/// Everything the player can press
#[derive(SystemParam)]
struct Keys<'w, 's> { keys: Res<'w, ButtonInput<KeyCode>>, mouse: Res<'w, ButtonInput<MouseButton>>, wheel: Res<'w, AccumulatedMouseScroll>, pads: Query<'w, 's, &'static Gamepad> }

fn control(mut commands: Commands, time: Res<Time>, input: Keys, (paused, chart): (Res<Paused>, Res<crate::metro::Chart>), screen: Res<State<Screen>>, bench: Res<Bench>, town: Res<Town>, shells: Res<Shells>,
    mut me: Option<ResMut<Me>>, mut hand: ResMut<Hand>, mut drill: ResMut<Drill>, mut chase: ResMut<Chase>, mut fx: ResMut<Fx>, camera: Query<&Transform, With<Camera3d>>,
    (mut people, mut fighters, rides, mut seen, street): (Query<(Entity, &mut Person)>, Query<&mut Fighter>, Query<(Entity, &Ride)>, Query<&mut Visibility, With<Person>>, Query<(&Ride, Has<Parked>), Or<(With<Parked>, With<Passing>)>>)) {
    let Keys { keys, mouse, wheel, pads } = input;
    let (dt, hand) = (time.delta_secs(), &mut *hand);
    fx.path.clear();
    let (Some(me), Ok(camera)) = (&mut me, camera.single()) else { *hand = default(); return };
    (hand.eye, hand.ahead) = (camera.translation, *camera.forward());
    let Ok(mut f) = fighters.get_mut(me.hero) else { commands.entity(me.hero).try_insert(all()); *hand = Hand { eye: hand.eye, ahead: hand.ahead, strict: hand.strict, ..default() }; return };
    let f = &mut *f;
    let on = !paused.0 && *screen.get() == Screen::Playing && !bench.on && !me.hold && !me.caught && !chart.open && !hand.held; // the click that ends a talk or closes the plan of the metro is no shot
    hand.held = me.hold || chart.open;
    hand.list -= dt;

    // what the keys, the mouse and the stick say
    let (mut aim, mut fire, mut now, mut load, mut punch) = (mouse.pressed(MouseButton::Right), mouse.pressed(MouseButton::Left), mouse.just_pressed(MouseButton::Left), keys.just_pressed(KeyCode::KeyR), keys.just_pressed(KeyCode::KeyE));
    let mut by = -(wheel.delta.y.signum() * (wheel.delta.y != 0.0) as u8 as f32) as i32;
    let mut slot = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6].iter().position(|k| keys.just_pressed(*k)).map(|i| i as u8 + 1);
    let Ok((_, mut p)) = people.get_mut(me.hero) else { return };
    let mut quick = keys.just_pressed(KeyCode::KeyQ) && !p.body.in_car(); // there it turns the radio
    for g in &pads {
        if p.body.in_car() { continue; } // there the triggers are the pedals
        aim |= g.pressed(GamepadButton::LeftTrigger2);
        fire |= g.pressed(GamepadButton::RightTrigger2);
        now |= g.just_pressed(GamepadButton::RightTrigger2);
        load |= g.just_pressed(GamepadButton::West);
        punch |= g.just_pressed(GamepadButton::West) && !hand.armed;
        by += g.just_pressed(GamepadButton::RightTrigger) as i32 - g.just_pressed(GamepadButton::LeftTrigger) as i32;
    }
    let (mut take, mut near, mut go) = (None, None, None);
    if !drill.steps.is_empty() {
        let d = &mut *drill;
        d.t += dt;
        while let Some((_, s)) = d.steps.get(d.i).filter(|s| s.0 <= d.t) {
            match *s { Step::Arm(k) => take = Some(k), Step::Aim => d.aim = !d.aim, Step::Fire => { d.fire = true; now = true; } Step::Rest => d.fire = false, Step::Load => load = true, Step::Punch => punch = true, Step::Face => d.face = Some(true), Step::Car => d.face = Some(false), Step::Free => d.face = None, Step::Look(a, b) => chase.look(a, b), Step::Near(m) => near = Some(m), Step::Kerb(m) => go = Some((true, m)), Step::Street(m) => go = Some((false, m)), Step::Note(n) => info!("note {n}") }
            d.i += 1;
        }
        aim |= d.aim;
        fire |= d.fire;
    }
    // no weapons in the metro, where E and M belong to the chart
    let metro = town.metro.place(p.body.place.x, p.body.place.y, p.body.place.z).is_some();
    if !on || metro || me.peace { (aim, fire, now, load, punch, quick, by, slot) = (false, false, false, false, false, false, 0, None); }
    let b = &mut p.body;
    if let Some(n) = slot { hand.slot(f, b, n); }
    if by != 0 { hand.roll(f, b, by); }
    if quick { if hand.armed { hand.away(f, b); } else { let k = hand.last; hand.pick(f, b, if b.mode == Mode::Seat && !arm(k).short() { PISTOL } else { k }); } }
    if let Some(k) = take { if k == FISTS { hand.away(f, b); } else { hand.pick(f, b, k); } }
    let seated = b.mode == Mode::Seat && arm(f.put.unwrap_or(f.id)).short();
    if (b.in_car() && !seated || metro || me.peace) && hand.armed { hand.away(f, b); hand.list = 0.0; }
    if hand.armed && f.put.is_none() && f.id == FISTS && hand.last != FISTS { hand.away(f, b); } // the last grenade is gone
    let drawn = hand.armed && b.alive && (b.mode == Mode::Walk || seated);
    let w: &Weapon = f.arm();
    let gun = drawn && !w.melee();
    let hot = b.hold.as_ref().is_some_and(|h| h.hot > 0.0);

    hand.zoom += ((gun && aim) as u8 as f32 - hand.zoom) * (dt * 11.0).min(1.0);
    if hand.zoom < 0.003 { hand.zoom = 0.0; }
    if hand.kick != 0.0 {
        let k = hand.kick * (dt * 26.0).min(1.0);
        chase.nudge((fx.dice.roll() - 0.5) * k * 0.5, -k);
        hand.kick -= k;
        if hand.kick.abs() < 1e-4 { hand.kick = 0.0; }
    }
    if gun && (aim || hot || fire) || drawn && aim { chase.hold_still(); }
    let walks = b.mode == Mode::Walk;
    hand.lens = (w.scope > 2.0 && hand.zoom > 0.86 && !f.loading() && drawn && walks).then_some(w.scope);
    f.scoped = hand.lens.is_some();
    (chase.zoom, chase.lens, chase.deep) = (if walks && b.alive { hand.zoom } else { 0.0 }, hand.lens, if w.scope > 0.0 { 20.0 } else { 14.0 });
    if let Ok(mut v) = seen.get_mut(me.hero) { let to = if hand.lens.is_some() { Visibility::Hidden } else { Visibility::Inherited }; if *v != to { *v = to; } }

    if load && gun { f.load = true; }
    if punch && w.melee() { f.punch = Some(None); }
    hand.pressed = drawn && (hand.pressed || now);
    let place = b.place;
    if let Some((parked, m)) = go && let Some((r, _)) = street.iter().filter(|r| r.1 == parked && (parked || r.0.vehicle.speed.length() > 4.0)).min_by(|a, b| a.0.vehicle.place.distance(place).total_cmp(&b.0.vehicle.place.distance(place))) {
        let at = r.vehicle.outside(if parked { Vec3::X * m } else { Vec3::new(2.4, 0.0, m) });
        b.stand(at, r.vehicle.heading + std::f32::consts::PI * if parked { -0.5 } else { 1.0 });
    }
    if let Some(m) = near {
        let (at, turn) = (place + (Quat::from_rotation_y(b.heading) * Vec3::Z * m).as_dvec3(), b.heading + std::f32::consts::PI);
        let who = people.iter().filter(|p| p.0 != me.hero && p.1.body.alive && !p.1.remote).min_by(|a, b| a.1.body.place.distance(place).total_cmp(&b.1.body.place.distance(place))).map(|p| p.0);
        if let Some(Ok((_, mut p))) = who.map(|e| people.get_mut(e)) { p.body.stand(at, turn); }
    }
    let Ok((_, mut p)) = people.get_mut(me.hero) else { return };
    let b = &mut p.body;
    // looked at from elsewhere, for trying the game out: the weapon still points where the player looks
    if !chase.post.is_empty() { (hand.eye, hand.ahead) = (place.as_vec3() + Vec3::Y * 1.5, chase.forward()); }
    let heading = b.heading;
    let toss = f.toss;
    let up = gun && (aim || fire || hand.pressed || hot || f.queued || toss > 0.0);
    let me_hero = me.hero;
    me.armed = drawn && !w.melee();
    hand.foe = false;
    let field = (up || drill.face.is_some()).then(|| Field::new(&town, &shells, people.iter().map(|p| (p.0, p.1)), rides.iter()));
    if let (Some(field), Some(folk)) = (&field, drill.face) {
        let at = if folk { field.people.iter().filter(|q| q.who != me_hero && q.alive).map(|q| q.part(super::trace::Part::Torso)).min_by(|a, b| a.distance(place.as_vec3()).total_cmp(&b.distance(place.as_vec3()))) } else { field.cars.iter().map(|c| c.place + Vec3::Y * 0.9).min_by(|a, b| a.distance(place.as_vec3()).total_cmp(&b.distance(place.as_vec3()))) };
        if let Some(at) = at { let d = at - hand.eye; chase.look(d.x.atan2(d.z), (-d.y).atan2(d.xz().length())); }
    }
    let mut target = place + (Quat::from_rotation_y(heading) * Vec3::new(0.0, 1.4, 5.0)).as_dvec3();
    if up && let Some(field) = &field {
        let (d, o) = (hand.ahead, hand.eye);
        // begins past the player's own back
        let from = o + d * ((place.as_vec3() + Vec3::Y * 1.4 - o).dot(d) + 0.45).max(0.5);
        let met = field.trace(from, d, 140.0, Some(me_hero));
        target = met.map_or(from + d * 140.0, |m| m.point).as_dvec3();
        hand.foe = met.is_some_and(|m| matches!(m.what, What::Person(e, _) if field.figure(e).is_some_and(|q| q.alive)));
    }
    let Ok((_, mut p)) = people.get_mut(me.hero) else { return };
    let root = p.body.root;
    let h = hold_of(&mut p.body);
    h.aiming = gun && aim;
    if up {
        h.target = target;
        let d: DVec3 = target - place;
        f.face = Some((d.x as f32).atan2(d.z as f32));
        if aim && w.throws.is_some() && !h.thrown && toss <= 0.0 && let Some(field) = &field {
            let from = h.point(root, w.muzzle).as_vec3();
            fx.path = throws::path(from, throws::aim(from, target.as_vec3()), &town, &field.cars);
        }
    } else if f.turning <= 0.0 {
        f.face = (drawn && w.melee() && aim).then(|| chase.yaw());
        if drawn && w.melee() { h.target = target; }
    }
    if drawn && (hand.pressed || fire && w.auto) {
        let early = f.cool > 0.0; // a click just too early still counts
        f.trigger = true;
        if !early || f.loading() { hand.pressed = false; }
    }

    if hand.connect > 0 { hand.mark = if hand.connect == 2 { (0.45, true) } else { (0.22, false) }; hand.connect = 0; }
    hand.mark.0 = (hand.mark.0 - dt).max(0.0);
    hand.dazzle = (hand.dazzle - dt / 3.2).max(0.0);
    hand.haze = fx.smoky(hand.eye, hand.eye + hand.ahead * 0.6);
    // the free city: what was used comes back little by little
    hand.fill += dt;
    if hand.strict { hand.fill = 0.0; }
    if hand.fill > 20.0 {
        hand.fill = 0.0;
        for (i, w) in ARMS.iter().enumerate().filter(|(_, w)| !w.melee()) {
            match &mut f.bag[i] { None => f.bag[i] = Some(Load { mag: 1, spare: 0 }), Some(l) if w.throws.is_some() => l.mag = (l.mag + 1).min(w.mag), Some(l) => if l.spare < w.mag { l.spare += w.mag; } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_keys_go_round_and_end_with_empty_hands() {
        let mut b = crate::people::tests::somebody();
        let (mut h, mut f) = (Hand::default(), all());
        let n = in_slot(&f, 2);
        assert!(n.len() > 1);
        for k in &n { h.slot(&mut f, &mut b, 2); assert_eq!((h.armed, f.put.take()), (true, Some(*k))); f.id = *k; }
        h.slot(&mut f, &mut b, 2);
        assert_eq!((h.armed, f.put.take()), (false, Some(FISTS)));
        f.id = FISTS;
        for _ in 0..ARMS.len() { h.roll(&mut f, &mut b, 1); f.id = f.put.take().unwrap(); }
        assert!(!h.armed && f.id == FISTS, "the wheel comes round to empty hands");
    }
}
