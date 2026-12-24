//! The player: keys and stick to what the hero does, the way into a car and out of it, and coming back after death.

use super::body::{Event, HERO, Mode, Pace, Seat, Want};
use super::crowd::Passer;
use super::{Happened, Moves, People, Person, Ride, looks::Model, pavement, spawn};
use crate::car::{self, KINDS, Mine, Numbers, Paused};
use crate::city::Town;
use crate::lan::{Guest, Net};
use crate::missions::save::Save;
use crate::tuning::{Trial, keep::Own};
use crate::view::Chase;
use bevy::math::DVec3;
use bevy::prelude::*;
use std::f64::consts::TAU;
use std::sync::Arc;

/// The player's person and vehicles
#[derive(Resource)]
pub struct Me {
    pub hero: Entity, /// the car that comes when called
    pub own: Entity, /// the vehicle they sit in, and the one they drive
    pub rides: Option<Entity>, pub drives: Option<Entity>,
    /// Wants to get out: the car brakes first
    pub leaving: bool, /// Arrested: does nothing by themselves until let go
    pub caught: bool, /// Seconds since the death
    pub dead: f32, /// What F would do now
    pub hint: Option<&'static str>, /// F was pressed and no car took it
    pub act: bool, /// A gun is in the hands: R loads it, and the right trigger fires
    pub armed: bool,
    /// Stands still, and so does the car: somebody talks, or a race is about to begin
    pub hold: bool,
}

/// Walks by itself, for trying the game out: from second .. on: right, ahead, pace, or a key
#[derive(Clone, Copy, Debug)]
pub enum Step { Go(f32, f32, Pace), Use, Jump, Call, /// to the closest car that is not the own one
    Friend, Knock, Die, Crowd }
#[derive(Resource, Default)]
pub struct Plan(pub Vec<(f32, Step)>, f32, usize);
impl Plan {
    /// "0:0,1,1 3:use 9:jump"
    pub fn read(text: &str) -> Plan {
        Plan(text.split_whitespace().filter_map(|p| {
            let (t, s) = p.split_once(':')?;
            let step = match s { "use" => Step::Use, "jump" => Step::Jump, "call" => Step::Call, "friend" => Step::Friend, "knock" => Step::Knock, "die" => Step::Die, "crowd" => Step::Crowd, _ => { let v: Vec<f32> = s.split(',').filter_map(|v| v.parse().ok()).collect(); Step::Go(*v.first()?, *v.get(1)?, [Pace::Walk, Pace::Run, Pace::Sprint][v.get(2).copied().unwrap_or(1.0).clamp(0.0, 2.0) as usize]) } };
            Some((t.parse().ok()?, step))
        }).collect(), 0.0, 0)
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Plan>().add_systems(Update, command.run_if(resource_exists::<Me>).in_set(People::Think)).add_systems(Update, (after, aftermath).chain().run_if(resource_exists::<Me>).in_set(People::After).after(People::Move));
}

/// Puts the player on the street beside their car
pub fn enter(commands: &mut Commands, town: &Town, numbers: &mut Numbers, moves: &Moves, model: Arc<Model>, look: u8, mine: &Own, place: [f64; 2]) -> f32 {
    let (own, ride) = { let [x, z] = place; car::put_own(commands, town, numbers, mine, town.city.place_on_road(x, z).unwrap_or([x, z, 0.0])) };
    let door = ride.cabin.door(0);
    let at = ride.vehicle.outside(Vec3::new(door.x + 0.5, 0.0, door.z - 1.6));
    let heading = ride.vehicle.heading;
    info!("starts at {:.1}, {:.1}, heading {heading:.2}", at.x, at.z);
    let hero = spawn(commands, moves, model, look, 1.0, HERO, 7, at, heading);
    commands.insert_resource(Me { hero, own, rides: None, drives: None, leaving: false, caught: false, dead: 0.0, hint: None, act: false, armed: false, hold: false });
    heading
}

/// The seat that somebody at `at` would take: the driver's if it is free, else the nearest free one
pub fn seat_near(at: DVec3, rides: impl Iterator<Item = (Entity, Ride)>) -> Option<Seat> {
    let mut best = None;
    let mut low = 5.0;
    for (e, r) in rides {
        // one of the traffic, with its driver in it
        if r.vehicle.speed.length() > 1.5 || r.rpm > 0.0 && r.driver().is_none() { continue; }
        for n in 0..r.cabin.seats.len().min(4) {
            if r.people[n].is_some() || n > 0 && r.driver().is_none() { continue; }
            let d = r.vehicle.outside(r.cabin.door(n as u8)).distance(at);
            if d < low { low = d; best = Some(Seat { car: e, n: n as u8 }); }
        }
    }
    best
}

fn command(time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, pads: Query<&Gamepad>, (paused, chart): (Res<Paused>, Res<crate::metro::Chart>), chase: Res<Chase>, mut plan: ResMut<Plan>, mut me: ResMut<Me>, rides: Query<(Entity, &Ride)>, units: Query<(), With<crate::police::Beat>>, mut people: Query<&mut Person, (Without<Passer>, Without<Guest>)>, folk: Query<&Person, Or<(With<Passer>, With<Guest>)>>,
    mut commands: Commands, town: Res<Town>, save: Res<Save>, trial: Res<Trial>, mut numbers: ResMut<Numbers>) {
    let Ok(mut p) = people.get_mut(me.hero) else { return };
    let any = |a: KeyCode, b: KeyCode| (keys.pressed(a) || keys.pressed(b)) as i8 as f32;
    let mut stick = Vec2::new(any(KeyCode::KeyD, KeyCode::ArrowRight) - any(KeyCode::KeyA, KeyCode::ArrowLeft), any(KeyCode::KeyW, KeyCode::ArrowUp) - any(KeyCode::KeyS, KeyCode::ArrowDown));
    let mut pace = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) { Pace::Sprint } else if keys.any_pressed([KeyCode::AltLeft, KeyCode::CapsLock]) { Pace::Walk } else { Pace::Run };
    let (mut act, mut jump, mut call) = (keys.just_pressed(KeyCode::KeyF), keys.just_pressed(KeyCode::Space), keys.just_pressed(KeyCode::KeyR));
    for g in &pads {
        let s = g.left_stick();
        if s.length() > 0.15 { stick = s; if s.length() < 0.55 { pace = Pace::Walk; stick = s.normalize(); } }
        if g.pressed(GamepadButton::LeftThumb) || g.pressed(GamepadButton::RightTrigger2) && !me.armed { pace = Pace::Sprint; }
        act |= g.just_pressed(GamepadButton::North);
        jump |= g.just_pressed(GamepadButton::South);
        call |= g.just_pressed(GamepadButton::DPadDown);
    }
    call &= !me.armed;
    let mut friend = false;
    if !plan.0.is_empty() {
        plan.1 += time.delta_secs();
        while let Some((_, s)) = plan.0.get(plan.2).filter(|s| s.0 <= plan.1) { match s { Step::Use => act = true, Step::Jump => jump = true, Step::Call => call = true, Step::Friend => friend = true, Step::Knock => p.body.knock(Vec3::new(3.0, 1.0, 2.0)), Step::Die => p.body.hurt(1000.0, Vec3::X), Step::Crowd => { let (at, h) = (p.body.place, p.body.heading); commands.queue(move |w: &mut World| gather(w, at, h)); } _ => {} } plan.2 += 1; }
        if let Some(Step::Go(x, y, s)) = plan.0[..plan.2].iter().rev().map(|s| s.1).find(|s| matches!(s, Step::Go(..))) { (stick, pace) = (Vec2::new(x, y), s); }
    }
    if paused.0 || chart.open || me.hold || me.caught { (stick, act, jump, call) = (Vec2::ZERO, false, false, false); }
    let stick = stick.clamp_length_max(1.0);
    let (s, k) = chase.yaw().sin_cos();
    // ahead is where the camera looks; its right is -x when it looks along +z
    p.want = Want { go: Vec2::new(s * stick.y - k * stick.x, k * stick.y + s * stick.x), pace, jump, face: None, look_at: None };

    let b = &mut p.body;
    if friend && let Some((_, r)) = rides.iter().filter(|r| r.0 != me.own).min_by(|a, c| a.1.vehicle.place.distance(b.place).total_cmp(&c.1.vehicle.place.distance(b.place))) {
        let n = r.driver().is_some() as u8;
        let at = r.cabin.door(n);
        b.stand(r.vehicle.outside(at + Vec3::X * at.x.signum() * 0.8), 0.0);
        act = true;
    }
    (me.hint, me.act) = (None, act);
    match b.mode {
        Mode::Walk if b.alive && !me.hold && !me.caught => {
            if let Some(seat) = seat_near(b.place, rides.iter().filter(|(e, r)| r.driver().is_none() || !units.contains(*e)).map(|(e, r)| (e, r.clone()))) {
                me.hint = Some(if seat.n == 0 && KINDS[rides.get(seat.car).unwrap().1.kind as usize].entry.police() { "F: politsiya mashinasiga o‘tirish" } else if seat.n == 0 { "F: mashinaga o‘tirish" } else { "F: yo‘lovchi bo‘lib o‘tirish" });
                if act { b.enter(seat, rides.get(seat.car).unwrap().1); me.act = false; }
            }
            if call && b.place.y > -0.5 { // the own car comes to the street nearby, wherever it was left
                if rides.get(me.own).is_ok_and(|r| r.1.people.iter().any(Option::is_some)) { return; }
                let mine = trial.own(&save);
                let at = b.place;
                let others: Vec<DVec3> = rides.iter().filter(|r| r.0 != me.own).map(|r| r.1.vehicle.place).chain(folk.iter().map(|p| p.body.place)).collect();
                let spots = (0..60).filter_map(|i| { let (a, d) = (chase.yaw() as f64 + (i % 12) as f64 * TAU / 12.0, 7.0 + (i / 12) as f64 * 5.0); town.city.place_on_road(at.x + a.sin() * d, at.z + a.cos() * d) });
                // free of people and other cars, near, and better in sight than behind the back
                let cost = |s: &[f64; 3]| { let d = Vec2::new((s[0] - at.x) as f32, (s[1] - at.z) as f32); d.length() + 5.0 * (1.0 - d.normalize_or_zero().dot(Vec2::from_angle(-chase.yaw()).perp())) };
                let free = |s: &[f64; 3]| (s[0] - at.x).hypot(s[1] - at.z) > 4.0 && others.iter().all(|o| (s[0] - o.x).hypot(s[1] - o.z) > 2.6 + KINDS[mine.kind() as usize].cabin.size.y as f64 / 2.0);
                let Some(spot) = &spots.filter(free).min_by(|a, b| cost(a).total_cmp(&cost(b))) else { return };
                commands.entity(me.own).try_despawn();
                let (e, _) = car::put_own(&mut commands, &town, &mut numbers, &mine, *spot);
                info!("the car waits at {:.0}, {:.0}, {:.0} m away", spot[0], spot[1], (spot[0] - at.x).hypot(spot[1] - at.z));
                me.own = e;
            }
        }
        Mode::Seat if act && b.alive => me.leaving = !me.leaving,
        _ => {}
    }
}

/// In the car: who drives it moves it, blows are felt, and getting out waits until it stands
fn after(mut commands: Commands, town: Res<Town>, mut me: ResMut<Me>, net: Res<Net>, mut numbers: ResMut<Numbers>, mut people: Query<&mut Person>, rides: Query<(&Ride, Option<&Mine>)>) {
    let Ok(mut p) = people.get_mut(me.hero) else { return };
    let b = &mut p.body;
    me.rides = b.seat.filter(|_| b.in_car()).map(|s| s.car);
    me.drives = None;
    let (Mode::Seat, Some(seat)) = (b.mode, b.seat) else { me.leaving = false; return };
    let Ok((ride, mine)) = rides.get(seat.car) else { me.leaving = false; return };
    let other = ride.people[0].is_some_and(|e| e != me.hero);
    if seat.n == 0 {
        if other && mine.is_none() { b.climb_out(); return; } // somebody else was quicker
        if mine.is_none() { commands.entity(seat.car).remove::<crate::lan::Remote>().remove::<(crate::traffic::Parked, crate::traffic::Passing)>().insert((Mine::from_ride(numbers.next(), &town, ride), crate::traffic::Borrowed)); info!("takes over {:?} as player {}", ride.key, net.id()); }
        if b.alive { me.drives = Some(seat.car); }
    }
    if let Some(m) = mine { for dv in &m.crash { b.crash(*dv); } }
    if me.leaving && ride.vehicle.speed.length() < 1.5 && b.leave(ride) { me.leaving = false; }
}

/// Dead for a few seconds, then on the pavement nearby again
fn aftermath(time: Res<Time>, town: Res<Town>, mut me: ResMut<Me>, mut told: MessageReader<Happened>, mut people: Query<&mut Person, (Without<Passer>, Without<Guest>)>, folk: Query<&Person, Or<(With<Passer>, With<Guest>)>>) {
    for h in told.read() { if h.who == me.hero && let Event::Died = h.what { info!("died"); } }
    let Ok(mut p) = people.get_mut(me.hero) else { return };
    if p.body.alive { me.dead = 0.0; return; }
    me.dead += time.delta_secs();
    if me.dead < 5.0 { return; }
    let at = p.body.place;
    let spot = (0..40).find_map(|i| { let (a, d) = (i as f64 * 2.4, 8.0 + i as f64 * 2.0); pavement(&town, at.x + a.sin() * d, at.z + a.cos() * d, 1.8).filter(|s| folk.iter().all(|f| f.body.place.distance(*s) > 3.0)) });
    let spot = spot.unwrap_or_else(|| { let [x, z, _] = town.city.place_on_road(at.x, at.z).unwrap_or([at.x, at.z, 0.0]); DVec3::new(x, 0.0, z) });
    p.body.stand(spot, 0.0);
    me.dead = 0.0;
}

/// For trying things out: the people of the street stand in front of the player
fn gather(world: &mut World, at: DVec3, heading: f32) {
    let ahead = Quat::from_rotation_y(heading);
    for (i, mut p) in world.query_filtered::<&mut Person, With<Passer>>().iter_mut(world).enumerate() { p.body.stand(at + (ahead * Vec3::new((i % 5) as f32 * 1.3 - 2.6, 0.0, 16.0 + (i / 5) as f32 * 9.0)).as_dvec3(), heading + 1.6); }
}
