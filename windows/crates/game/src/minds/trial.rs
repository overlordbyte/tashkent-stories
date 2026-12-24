//! Trying the people out without a hand on the keys: `--folk box` picks quarrels with the fists, `ram` drives into vehicles, `hunt` drives at people on foot,
//! `tail` follows a car closely and cuts in, `gun` points a weapon at whoever is near.

use super::Minds;
use crate::arms::{Control, Fighter, hold_of};
use crate::car::{Auto, Mine};
use crate::people::{People, Person, Ride, body::{Mode, Pace, Seat, Want}, crowd::Passer, hero::Me};
use crate::traffic::Passing;
use bevy::math::DVec3;
use bevy::prelude::*;
use shared::physics::Controls;

#[derive(Resource, Default)]
pub struct Trial(pub String);
pub fn plugin(app: &mut App) { app.init_resource::<Trial>().add_systems(Update, (play.after(People::Think).before(Control), aims.after(Control).before(People::Move))); }
/// The mouse button that is not pressed has just lowered the gun
fn aims(trial: Res<Trial>, me: Option<Res<Me>>, mut people: Query<&mut Person>) { if trial.0 == "gun" && let Some(Ok(mut p)) = me.map(|m| people.get_mut(m.hero)) && p.body.mode == Mode::Walk { hold_of(&mut p.body).aiming = true; } }

fn play(time: Res<Time>, trial: Res<Trial>, me: Option<Res<Me>>, minds: Res<Minds>, mut auto: ResMut<Auto>, rides: Query<(Entity, &Ride, Option<&Passing>, Option<&Mine>)>, mut heroes: Query<(&mut Person, &mut Fighter), Without<Passer>>, street: Query<(Entity, &Person), With<Passer>>, mut t: Local<f32>, mut foe: Local<Option<(Entity, f32)>>) {
    if trial.0.is_empty() { return; }
    let Some(me) = me else { return };
    let Ok((mut p, mut f)) = heroes.get_mut(me.hero) else { return };
    let dt = time.delta_secs();
    *t += dt;
    if *t < 3.0 { return; }
    let on_foot = matches!(trial.0.as_str(), "box" | "gun");
    let b = &mut p.body;
    // somebody else after a while
    if let Some(q) = &mut *foe { q.1 += dt; if q.1 > 25.0 { *foe = None; } }
    let near = |at: DVec3, all: &mut dyn Iterator<Item = (Entity, DVec3)>| all.map(|q| (q.0, q.1.distance(at) as f32)).min_by(|a, b| a.1.total_cmp(&b.1));
    if on_foot {
        if b.mode != Mode::Walk { return; }
        let alive = |e: Entity| street.get(e).ok().filter(|q| q.1.body.alive && !q.1.remote);
        if foe.is_none_or(|q| alive(q.0).is_none()) { *foe = near(b.place, &mut street.iter().filter(|q| q.1.body.alive).map(|q| (q.0, q.1.body.place))).map(|q| (q.0, 0.0)); }
        let Some((e, q)) = foe.and_then(|q| alive(q.0)) else { return };
        let d = (q.body.place - b.place).as_vec3().xz();
        let gun = trial.0 == "gun";
        if gun { let h = hold_of(b); h.target = q.body.chest(); h.aiming = true; f.face = Some(d.x.atan2(d.y)); if f.id == 0 { f.equip(crate::arms::kinds::PISTOL); } }
        let l = d.length();
        p.want = Want { go: if l > if gun { 8.0 } else { 1.0 } { d / l } else { Vec2::ZERO }, pace: if l > 4.0 { Pace::Sprint } else { Pace::Run }, ..default() };
        if !gun && l < 1.25 && f.blows().0 <= 0.0 && minds.clock % 1.4 < 0.7 { f.punch = Some(Some(e)); }
        return;
    }
    if b.mode == Mode::Walk && let Ok((_, r, ..)) = rides.get(me.own) { b.enter(Seat { car: me.own, n: 0 }, r); return; }
    let Some(Ok((own, r, _, Some(m)))) = me.drives.map(|c| rides.get(c)) else { return };
    let at = r.vehicle.place;
    let hunts = trial.0 == "hunt";
    let ahead = |q: DVec3| r.vehicle.inside(q).z > 2.0;
    if foe.is_none() {
        *foe = if hunts { near(at, &mut street.iter().filter(|q| q.1.body.alive && ahead(q.1.body.place)).map(|q| (q.0, q.1.body.place))) } else { near(at, &mut rides.iter().filter(|q| q.0 != own && q.2.is_some_and(|p| p.driver != 0) && ahead(q.1.vehicle.place)).map(|q| (q.0, q.1.vehicle.place))) }.map(|q| (q.0, 0.0));
    }
    let to = foe.and_then(|q| street.get(q.0).ok().map(|q| (q.1.body.place, 0.0)).or_else(|| rides.get(q.0).ok().filter(|r| r.2.is_some()).map(|r| (r.1.vehicle.place, r.1.vehicle.speed.length()))));
    let Some((to, theirs)) = to else { *foe = None; return };
    // after a crash the player waits to hear about it
    if m.struck() && trial.0 == "ram" { *t = -26.0; auto.0 = Some(vec![(0.0, Controls { throttle: 0.0, brake: 1.0, steer: 0.0, handbrake: 1.0 })]); return; }
    let q = r.vehicle.inside(to);
    let speed = m.car.speed() as f32;
    let most = match trial.0.as_str() { "tail" => theirs + (q.z - 7.0) * 0.6, "hunt" => 15.0, _ => 16.0 };
    let steer = (q.x.atan2(q.z) * 1.6).clamp(-1.0, 1.0) as f64;
    // stuck at a wall: back and round
    let back = speed.abs() < 0.5 && *t % 8.0 > 5.0 || q.z < 0.0 && q.z > -6.0;
    auto.0 = Some(vec![(0.0, if back { Controls { throttle: 0.0, brake: 0.6, steer: -steer, handbrake: 0.0 } } else { Controls { throttle: if speed < most { 0.7 } else { 0.0 }, brake: if speed > most + 2.0 { 0.5 } else { 0.0 }, steer, handbrake: 0.0 } })]);
}
