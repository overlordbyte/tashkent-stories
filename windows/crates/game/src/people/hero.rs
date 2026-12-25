//! The player: keys and stick to what the hero does, the way into a car and out of it, and coming back after death.

use super::body::{Body, Event, HERO, Mode, Pace, Seat, Want};
use super::crowd::Passer;
use super::theft::{Folk, Locked};
use super::{Happened, Moves, People, Person, Ride, looks::Model, spawn};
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
    /// In a match with friends: does not get out by themselves and calls no car
    pub tied: bool, /// calls no car, but may take any that stands there
    pub afoot: bool, /// no weapons
    pub peace: bool, /// whoever leads the match also brings them back to life
    pub fated: bool,
}

/// Walks by itself, for trying the game out: from second .. on: right, ahead, pace, or a key
#[derive(Clone, Copy, Debug)]
pub enum Step { Go(f32, f32, Pace), Use, Jump, Call, /// to the closest car that is not the own one
    Friend, /// to the own one, wherever it stands or lies
    Own, Knock, Die, Crowd, /// to the closest car that waits with its driver in it
    Steal, /// the same with the closest patrol car, which he stops by standing in front of it
    Rob, /// stays close behind another player and looks on
    Watch }
#[derive(Resource, Default)]
pub struct Plan(pub Vec<(f32, Step)>, f32, usize, /// the car to steal, and since when the hero stands beside it
    Option<(Entity, f32)>, /// a patrol car
    bool);
impl Plan {
    /// "0:0,1,1 3:use 9:jump"
    pub fn read(text: &str) -> Plan {
        Plan(text.split_whitespace().filter_map(|p| {
            let (t, s) = p.split_once(':')?;
            let step = match s { "use" => Step::Use, "jump" => Step::Jump, "call" => Step::Call, "friend" => Step::Friend, "own" => Step::Own, "knock" => Step::Knock, "die" => Step::Die, "crowd" => Step::Crowd, "steal" => Step::Steal, "rob" => Step::Rob, "watch" => Step::Watch, _ => { let v: Vec<f32> = s.split(',').filter_map(|v| v.parse().ok()).collect(); Step::Go(*v.first()?, *v.get(1)?, [Pace::Walk, Pace::Run, Pace::Sprint][v.get(2).copied().unwrap_or(1.0).clamp(0.0, 2.0) as usize]) } };
            Some((t.parse().ok()?, step))
        }).collect(), 0.0, 0, None, false)
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Plan>().add_systems(Update, command.run_if(resource_exists::<Me>).in_set(People::Think)).add_systems(Update, (after, aftermath, supper, freed).chain().run_if(resource_exists::<Me>).in_set(People::After).after(People::Move));
}

/// Puts the player on the street beside their car
pub fn enter(commands: &mut Commands, town: &Town, numbers: &mut Numbers, moves: &Moves, model: Arc<Model>, look: u8, mine: &Own, place: [f64; 2]) -> f32 {
    let (own, ride) = { let [x, z] = place; car::put_own(commands, town, numbers, mine, town.city.place_on_road(x, z).unwrap_or([x, z, 0.0])) };
    let door = ride.cabin.door(0);
    let at = ride.vehicle.outside(Vec3::new(door.x + 0.5, 0.0, door.z - 1.6));
    let heading = ride.vehicle.heading;
    info!("starts at {:.1}, {:.1}, heading {heading:.2}", at.x, at.z);
    let hero = spawn(commands, moves, model, look, 1.0, HERO, 7, at, heading);
    commands.insert_resource(Me { hero, own, rides: None, drives: None, leaving: false, caught: false, dead: 0.0, hint: None, act: false, armed: false, hold: false, tied: false, afoot: false, peace: false, fated: false });
    heading
}

/// The seat that somebody at `at` would take: the driver's if it is free, else the nearest free one
pub fn seat_near(at: DVec3, rides: impl Iterator<Item = (Entity, Ride)>) -> Option<Seat> {
    let mut best = None;
    let mut low = 5.0;
    for (e, r) in rides {
        // the driver of a car in the street can be dragged out
        if r.vehicle.speed.length() > 1.5 || r.manned() && !r.reachable() { continue; }
        for n in 0..r.cabin.seats.len().min(4) {
            if r.people[n].is_some() || n > 0 && r.driver().is_none() { continue; }
            let d = r.vehicle.outside(r.cabin.door(n as u8)).distance(at);
            if d < low { low = d; best = Some(Seat { car: e, n: n as u8 }); }
        }
    }
    best
}

pub fn command(time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, pads: Query<&Gamepad>, (paused, chart): (Res<Paused>, Res<crate::metro::Chart>), chase: Res<Chase>, mut plan: ResMut<Plan>, mut me: ResMut<Me>, rides: Query<(Entity, &Ride, Option<&Locked>)>, mut people: Query<&mut Person, (Without<Passer>, Without<Guest>, Without<Folk>)>, folk: Query<&Person, Or<(With<Passer>, With<Guest>, With<Folk>)>>, friends: Query<(&Person, &Guest)>,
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
    let (mut friend, mut own) = (false, false);
    if !plan.0.is_empty() {
        plan.1 += time.delta_secs();
        while let Some((_, s)) = plan.0.get(plan.2).filter(|s| s.0 <= plan.1) { match s { Step::Use => act = true, Step::Jump => jump = true, Step::Call => call = true, Step::Friend => friend = true, Step::Own => own = true, Step::Steal => plan.3 = Some((Entity::PLACEHOLDER, 0.0)), Step::Rob => (plan.3, plan.4) = (Some((Entity::PLACEHOLDER, 0.0)), true), Step::Watch => {}, Step::Knock if me.drives.is_some() => { let car = me.drives.unwrap(); commands.queue(move |w: &mut World| if let Some(mut m) = w.get_mut::<Mine>(car) { let at = m.car.p.map(|v| v as f32); let (push, h) = (m.car.spec.mass as f32 * 7.0, m.car.heading() as f32); m.jolt(Vec3::new(h.cos(), 0.0, -h.sin()) * push, at.into()); }) } Step::Knock => p.body.knock(Vec3::new(3.0, 1.0, 2.0)), Step::Die => p.body.hurt(1000.0, Vec3::X), Step::Crowd => { let (at, h) = (p.body.place, p.body.heading); commands.queue(move |w: &mut World| gather(w, at, h)); } _ => {} } plan.2 += 1; }
        if let Some(Step::Go(x, y, s)) = plan.0[..plan.2].iter().rev().map(|s| s.1).find(|s| matches!(s, Step::Go(..))) { (stick, pace) = (Vec2::new(x, y), s); }
    }
    if paused.0 || chart.open || me.hold || me.caught { (stick, act, jump, call) = (Vec2::ZERO, false, false, false); }
    if me.tied { act = false; }
    if me.tied || me.afoot { call = false; }
    let stick = stick.clamp_length_max(1.0);
    let (s, k) = chase.yaw().sin_cos();
    // ahead is where the camera looks; its right is -x when it looks along +z
    p.want = Want { go: Vec2::new(s * stick.y - k * stick.x, k * stick.y + s * stick.x), pace, jump, face: None, look_at: None };

    let b = &mut p.body;
    if own && let Ok((_, r, _)) = rides.get(me.own) { b.stand(r.vehicle.outside(r.cabin.door(0) + Vec3::X * 0.8), 0.0); act = true; }
    if friend && let Some((_, r, _)) = rides.iter().filter(|r| r.0 != me.own).min_by(|a, c| a.1.vehicle.place.distance(b.place).total_cmp(&c.1.vehicle.place.distance(b.place))) {
        let n = r.driver().is_some() as u8;
        let at = r.cabin.door(n);
        b.stand(r.vehicle.outside(at + Vec3::X * at.x.signum() * 0.8), 0.0);
        act = true;
    }
    if plan.0[..plan.2].iter().any(|s| matches!(s.1, Step::Watch)) && let Some((f, _)) = friends.iter().find(|f| !f.1.name.is_empty()) && f.body.mode == Mode::Walk {
        let to = f.body.place + (Quat::from_rotation_y(f.body.heading) * Vec3::new(2.5, 0.0, -4.5)).as_dvec3();
        if to.distance(b.place) > 2.5 { b.stand(to, f.body.heading); }
    }
    if let Some((car, t)) = plan.3 {
        match rides.get(car).ok().filter(|r| r.1.manned() && r.1.vehicle.speed.length() < 0.3 && b.mode == Mode::Walk) {
            Some((_, r, _)) => { let t = if r.at_wheel.is_some() { t + time.delta_secs() } else { t }; act = t > 1.0; plan.3 = (!act).then_some((car, t)); }
            None => {
                let next = rides.iter().filter(|(_, r, l)| r.manned() && r.reachable() && l.is_none() && (plan.4 || r.vehicle.speed.length() < 0.2) && (!plan.4 || KINDS[r.kind as usize].entry.police())).min_by(|a, c| a.1.vehicle.place.distance(b.place).total_cmp(&c.1.vehicle.place.distance(b.place)));
                if let Some((_, r, _)) = next.filter(|n| n.1.vehicle.speed.length() >= 0.2) {
                    let front = r.vehicle.place + (r.turn * Vec3::Z * 8.5).as_dvec3();
                    if front.distance(b.place) > 5.0 && b.mode == Mode::Walk { b.stand(front, r.vehicle.heading + std::f32::consts::PI); }
                } else if let Some((e, r, _)) = next { let at = r.cabin.door(0); b.stand(r.vehicle.outside(at + Vec3::new(0.5, 0.0, -0.8)), 0.0); plan.3 = Some((e, 0.0)); info!("goes to steal {} at {:.0}, {:.0}", KINDS[r.kind as usize].entry.id, r.vehicle.place.x, r.vehicle.place.z); }
            }
        }
    }
    (me.hint, me.act) = (None, act);
    match b.mode {
        Mode::Table if !b.gets_up() => me.hint = Some("Osh bilan choy tayyor. Turish uchun W A S D ni bosing"),
        Mode::Walk if b.alive && !me.hold && !me.caught => {
            if let Some(seat) = seat_near(b.place, rides.iter().map(|(e, r, _)| (e, r.clone()))) {
                let (_, ride, locked) = rides.get(seat.car).unwrap();
                let locked = locked.filter(|_| seat.n == 0 && ride.manned());
                let police = KINDS[ride.kind as usize].entry.police();
                me.hint = Some(if let Some(l) = locked { l.0 } else if seat.n > 0 { "F: yo‘lovchi bo‘lib o‘tirish" } else if ride.manned() && police { "F: politsiyachini tushirib, mashinani olish" } else if ride.manned() { "F: haydovchini tushirib, mashinani olish" } else if ride.pedals().is_some() { if ride.lies() { "F: velosipedni ko‘tarib minish" } else { "F: velosipedga minish" } } else if ride.cabin.bike.is_some() { if ride.lies() { "F: mototsiklni ko‘tarib minish" } else { "F: mototsiklga minish" } } else if police { "F: politsiya mashinasiga o‘tirish" } else { "F: mashinaga o‘tirish" });
                if act { if locked.is_none() { b.enter(seat, ride); } me.act = false; }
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
        Mode::Seat if b.seat.and_then(|s| rides.get(s.car).ok()).is_some_and(|r| r.1.pedals().is_some()) => me.hint = b.pedal_tip(),
        _ => {}
    }
}

/// In the car: who drives it moves it, blows are felt, and getting out waits until it stands
fn after(mut commands: Commands, town: Res<Town>, mut me: ResMut<Me>, net: Res<Net>, mut numbers: ResMut<Numbers>, mut people: Query<&mut Person>, mut rides: Query<(&Ride, Option<&mut Mine>, Has<crate::traffic::Passing>)>) {
    let Ok(mut p) = people.get_mut(me.hero) else { return };
    let b = &mut p.body;
    me.rides = b.seat.filter(|_| b.in_car()).map(|s| s.car);
    me.drives = None;
    if b.mode == Mode::Pull && b.has_won() && let Some(seat) = b.seat && let Ok((ride, None, false)) = rides.get(seat.car) { take(&mut commands, &town, &mut numbers, seat.car, ride); }
    if let Some(seat) = b.seat && matches!(b.mode, Mode::Enter | Mode::Seat | Mode::Exit) && let Ok((ride, mine, _)) = rides.get_mut(seat.car) && ride.cabin.bike.is_some() {
        match mine {
            None if ride.people[0].is_none_or(|e| e == me.hero) => take(&mut commands, &town, &mut numbers, seat.car, ride), // it has to be lifted and held from the first moment on
            None => {}
            Some(mut m) => if saddle(b, ride, &mut m, &town) { me.leaving = false; (me.rides, me.drives) = (None, None); return; },
        }
    }
    let (Mode::Seat, Some(seat)) = (b.mode, b.seat) else { me.leaving = false; return };
    let Ok((ride, mine, _)) = rides.get(seat.car) else { me.leaving = false; return };
    let other = ride.people[0].is_some_and(|e| e != me.hero);
    if seat.n == 0 {
        if other && mine.is_none() { b.climb_out(); return; } // somebody else was quicker
        if mine.is_none() { take(&mut commands, &town, &mut numbers, seat.car, ride); info!("takes over {:?} as player {}", ride.key, net.id()); }
        if b.alive { me.drives = Some(seat.car); }
    }
    if let Some(m) = mine { for dv in &m.crash { b.crash(*dv); } }
    if me.leaving && ride.vehicle.speed.length() < 1.5 && b.leave(ride) { me.leaving = false; }
}

/// What the rider and the motorcycle do to each other; true once they have parted
fn saddle(b: &mut Body, ride: &Ride, m: &mut Mine, town: &Town) -> bool {
    let v = |v: [f64; 3]| Vec3::from_array(v.map(|v| v as f32));
    if let Some(way) = m.car.take_thrown() { for dv in &m.crash { b.crash(*dv); } b.thrown(ride, v(way)); info!("thrown off at {:.0} km/h", ride.vehicle.speed.length() * 3.6); return true; }
    match b.mode {
        Mode::Enter => { m.still = 0.0; if b.picks_up() { m.car.pick_up(&town.city, 0.95); } }
        Mode::Exit => if b.off_saddle() && m.car.ridden() { m.still = 0.0; m.car.ride(false); },
        _ if m.car.lies() || !b.alive => { m.car.ride(false); b.thrown(ride, ride.vehicle.speed); return true; }
        _ => if !m.car.ridden() { m.car.ride(true); },
    }
    false
}

/// From now on this game moves the vehicle
fn take(commands: &mut Commands, town: &Town, numbers: &mut Numbers, e: Entity, r: &Ride) { commands.entity(e).remove::<crate::lan::Remote>().remove::<(crate::traffic::Parked, crate::traffic::Passing)>().insert((Mine::from_ride(numbers.next(), town, r), crate::traffic::Borrowed)); }

/// Dead for a few seconds, then awake at the table of the closest choyxona, as in the browser game: with green tea and osh
fn aftermath(time: Res<Time>, mut town: ResMut<Town>, loading: Res<crate::city::Loading>, mut me: ResMut<Me>, mut show: ResMut<crate::missions::hud::Show>, mut told: MessageReader<Happened>, mut people: Query<&mut Person, (Without<Passer>, Without<Guest>, Without<Folk>)>, mut wakes: Local<Option<f32>>) {
    for h in told.read() { if h.who == me.hero && let Event::Died = h.what { info!("died"); } }
    let Ok(mut p) = people.get_mut(me.hero) else { return };
    if let Some(t) = &mut *wakes { // it stays dark until the streets there are drawn
        *t += time.delta_secs();
        if *t > 0.4 && loading.ready(&town, p.body.place.as_vec3().xz(), 160.0) || *t > 9.0 { (*wakes, show.fade) = (None, false); }
    }
    if p.body.alive { me.dead = 0.0; return; }
    me.dead += time.delta_secs();
    if me.fated { return; }
    if me.dead > 4.4 && wakes.is_none() { (*wakes, show.fade) = (Some(0.0), true); }
    if me.dead < 5.0 { return; }
    let at = p.body.place;
    let near = town.city.floors.iter().map(|f| f.seat()).min_by(|a, b| { let d = |s: &[f64; 3]| (s[0] - at.x).hypot(s[2] - at.z); d(&a.0).total_cmp(&d(&b.0)) });
    if let Some((s, heading, _)) = near {
        town.need(s[0], s[2]);
        p.body.sit_at_table(DVec3::from_array(s), heading as f32);
        info!("wakes at the choyxona at {:.0}, {:.0}", s[0], s[2]);
    } else { let [x, z, _] = town.city.place_on_road(at.x, at.z).unwrap_or([at.x, at.z, 0.0]); p.body.stand(DVec3::new(x, 0.0, z), 0.0); }
    *wakes = Some(0.0);
    me.dead = 0.0;
}

/// At the table: seen from its other side, and the piyola in the hand
fn supper(mut commands: Commands, time: Res<Time>, town: Res<Town>, me: Res<Me>, mut chase: ResMut<Chase>, people: Query<&Person>, mut meshes: ResMut<Assets<Mesh>>, mut store: ResMut<Assets<crate::look::Solid>>, mut cup: Local<Option<Entity>>, mut since: Local<Option<f32>>, mut places: Query<&mut Transform, Without<Camera3d>>) {
    let Ok(p) = people.get(me.hero) else { return };
    let b = &p.body;
    if b.mode != Mode::Table || b.gets_up() {
        if since.take().is_some() { chase.scene = None; chase.behind(b.heading); }
        if b.mode != Mode::Table { if let Some(e) = cup.take() { commands.entity(e).try_despawn(); } return; }
    } else {
        let t = since.get_or_insert(0.0);
        *t += time.delta_secs();
        let h = b.heading;
        let (a, r) = (h + 0.62 + (*t * 0.13).sin() * 0.4, 2.35 + 0.5 * (1.0 - *t / 6.0).max(0.0).powi(2));
        let aim = b.place.as_vec3() + Vec3::new(h.sin() * 0.35, 0.62, h.cos() * 0.35);
        chase.scene = Some(Transform::from_translation(aim + Vec3::new(a.sin() * r, 0.62, a.cos() * r)).looking_at(aim, Vec3::Y));
    }
    // it stands on the table or follows the hand
    let turn = Quat::from_rotation_y(b.heading);
    let table = town.city.floors.iter().map(|f| f.seat()).find(|s| (s.0[0] - b.place.x).hypot(s.0[2] - b.place.z) < 0.5).map_or(b.place.as_vec3(), |s| Vec3::from_array(s.2.map(|v| v as f32)));
    let to = match b.table.cup { Some(tilt) => Transform::from_translation(b.joint(super::motion::bone::side(super::motion::bone::HAND, 1)).as_vec3() + turn * Vec3::new(0.05, 0.02, 0.07)).with_rotation(turn * Quat::from_rotation_x(-tilt * 0.8)), None => Transform::from_translation(table + turn * Vec3::new(-0.25, 0.025, -0.3)) };
    if let Some(e) = *cup { if let Ok(mut t) = places.get_mut(e) { let k = 1.0 - (-time.delta_secs() * 18.0).exp(); t.translation = t.translation.lerp(to.translation, k); t.rotation = t.rotation.slerp(to.rotation, k); } return; }
    let mut part = |top: f32, low: f32, high: f32, c: u32| (Mesh3d(meshes.add(ConicalFrustum { radius_top: top, radius_bottom: low, height: high })), MeshMaterial3d(store.add(crate::look::solid(StandardMaterial { base_color: crate::tuning::dress::rgb(c), perceptual_roughness: 0.16, ..default() }))));
    let (white, blue, tea) = (part(0.053, 0.023, 0.052, 0xf6f5f0), part(0.0515, 0.041, 0.024, 0x123a86), part(0.047, 0.046, 0.002, 0xa8a03a));
    *cup = Some(commands.spawn((white, to)).with_children(|p| { p.spawn((blue, Transform::from_xyz(0.0, 0.006, 0.0).with_scale(Vec3::new(1.04, 1.0, 1.04)))); p.spawn((tea, Transform::from_xyz(0.0, 0.0258, 0.0))); }).id());
}

/// Whoever has got into a building all the same is put in front of it
fn freed(time: Res<Time>, town: Res<Town>, me: Res<Me>, mut next: Local<f32>, mut people: Query<&mut Person>) {
    use shared::physics::World as _;
    *next += time.delta_secs();
    if *next < 0.7 { return; }
    *next = 0.0;
    let Ok(mut p) = people.get_mut(me.hero) else { return };
    let at = p.body.place;
    if !p.body.free() || p.body.pinned || at.y.abs() > 2.0 || !town.city.inside(at.x, at.z) { return; }
    let Some([x, z]) = town.city.way_out(at.x, at.z) else { return };
    info!("was inside a building at {:.1}, {:.1}, now at {x:.1}, {z:.1}", at.x, at.z);
    let heading = (x - at.x).atan2(z - at.z) as f32;
    p.body.moved(DVec3::new(x, town.city.height_at(x, z, 0.5), z), heading);
}

/// For trying things out: the people of the street stand in front of the player
fn gather(world: &mut World, at: DVec3, heading: f32) {
    let ahead = Quat::from_rotation_y(heading);
    for (i, mut p) in world.query_filtered::<&mut Person, With<Passer>>().iter_mut(world).enumerate() { p.body.stand(at + (ahead * Vec3::new((i % 5) as f32 * 1.3 - 2.6, 0.0, 16.0 + (i / 5) as f32 * 9.0)).as_dvec3(), heading + 1.6); }
}
