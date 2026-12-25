//! What crashes, bullets and grenades do to vehicles: `car.js` and `effects.js` of the browser game. The rules are in `shared/src/damage.rs`; here they get their
//! blows, and what comes of it is seen, heard, felt by whoever is near and told to the other games. How the bodywork bends is in `crumple.rs`.
//!
//! The game that moves a vehicle decides about its damage. Others get the outcome over the network and see and hear the same from the difference to what they knew.

use crate::arms::{fx::Fx, trace::{self, Skin}};
use crate::car::{Driving, KINDS, Mine, Ride};
use crate::city::Eye;
use crate::crumple::{self, Bent};
use crate::lan::{Net, Remote};
use crate::people::{Dice, People, Person, hero::Me};
use crate::traffic::{Parked, Passing, Streets};
use bevy::prelude::*;
use shared::damage::{SMOKE, STEAM, Wear, hearth, pane};
use shared::net::{Key, WearState};
use shared::physics::{Entry, Surface};
use shared::style::Style;

/// Every vehicle on the stage carries one
#[derive(Component)]
pub struct Damage {
    pub wear: Wear, /// what has already been seen and heard
    seen: Wear, age: f32, /// physics of this game has it
    moved: bool, hit: [f32; 4], news: Option<(Key, u32)>, told: Vec<u8>, since: f32, pub bent: Bent,
}
impl Default for Damage { fn default() -> Self { Damage { wear: Wear::default(), seen: Wear::default(), age: 0.0, moved: false, hit: [0.0; 4], news: None, told: Vec::new(), since: 0.0, bent: Bent::default() } } }
impl Damage {
    /// Good enough for somebody in the traffic to drive on with
    pub fn fit(&self) -> bool { let w = &self.wear; !w.burning && !w.wrecked && w.health > 20.0 && w.flat.iter().all(|f| *f < 0.2) }
    /// News from the game that moves it
    pub fn learn(&mut self, key: Key, wear: &Wear, seq: u32) {
        if self.news == Some((key, seq)) { return; }
        self.news = Some((key, seq));
        let armour = self.wear.armour;
        self.wear = wear.clone();
        self.wear.armour = armour;
    }
}

/// How a weapon has met a vehicle
#[derive(Clone, Copy, Debug)]
pub enum How { Bullet { joules: f32, skin: Skin }, Bat { glass: bool }, /// a grenade: how much of it reached the vehicle, 0 to 1
    Blast(f32) }
/// `told`: every game works this blow out for itself, and it is another player's
#[derive(Clone, Copy, Debug)]
pub struct Blow { pub car: Entity, pub at: Vec3, pub normal: Vec3, pub told: bool, pub how: How }
/// Weapons put here what they have hit; this is all they need to know about damage
#[derive(Resource, Default)]
pub struct Blows(pub Vec<Blow>);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bang { /// 0 to 1
    Crash(f32), Glass, Thump, Boom }
/// What vehicles let hear in this picture: what, where, how loud, how much faster
#[derive(Resource, Default)]
pub struct Noises(pub Vec<(Bang, Vec3, f32, f32)>);

/// For trying it out: seconds and what happens to the player's own car then: "6:hit 9:pop 12:burn 20:boom 25:mend"
#[derive(Resource, Default)]
pub struct Trouble(pub Vec<(f32, String)>);
impl Trouble { pub fn read(s: &str) -> Trouble { Trouble(s.split_whitespace().filter_map(|p| { let (t, k) = p.split_once(':')?; Some((t.parse().ok()?, k.into())) }).collect()) } }

pub struct DamagePlugin;
impl Plugin for DamagePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Blows>().init_resource::<Noises>().init_resource::<Trouble>().init_resource::<crumple::Bench>()
            .add_systems(Update, (show, crumple::bend, crumple::swing).chain().after(Driving).in_set(People::After))
            .add_systems(Update, (scorch, warn).after(People::Think).before(People::Move).run_if(resource_exists::<Me>));
    }
}

fn v3(a: [f32; 3]) -> Vec3 { Vec3::from_array(a) }

/// Blows become damage. Runs right after the vehicles have moved
pub fn work(time: Res<Time>, eye: Res<Eye>, me: Res<Me>, mut net: ResMut<Net>, mut blows: ResMut<Blows>, mut noises: ResMut<Noises>, mut streets: ResMut<Streets>, mut plan: ResMut<Trouble>, mut fx: ResMut<Fx>, mut commands: Commands, mut cars: Query<(Entity, &mut Ride, Option<&mut Mine>, Option<&Passing>, Has<Parked>, Has<Remote>, &mut Damage)>) {
    let dt = time.delta_secs();
    for b in blows.0.drain(..) {
        let Ok((_, ride, mine, passing, parked, _, mut d)) = cars.get_mut(b.car) else { continue };
        if mine.is_none() && passing.is_none() && (!parked || b.told) { continue; } // its own game sees to it
        strike(&b, &ride, mine, &mut d.wear, &mut streets, fx.dice.roll());
    }
    if let Some(own) = me.drives && let Ok((_, ride, Some(mut m), _, _, _, mut d)) = cars.get_mut(own) {
        for (t, k) in &mut plan.0 {
            *t -= dt;
            if *t > 0.0 || k.is_empty() || k.starts_with("ram") { continue; } // posts.rs does those
            let e = KINDS[ride.kind as usize].entry;
            let front = [0.35, 0.6, (e.spec.body_centre + e.spec.length / 2.0) as f32];
            match std::mem::take(k).as_str() {
                "hit" => d.wear.hurt(e, Some(&mut m.car), 1.0, front, [0.0, 0.0, -1.0], 15.0), "pop" => m.car.puncture(0, 0.1), "tired" => d.wear.health = 12.0,
                "burn" => d.wear.ignite(0.5), "boom" => d.wear.explode(e, Some(&mut m.car)), "mend" => m.mend = true, k => warn!("--hurt: {k}?"),
            }
            m.still = 0.0;
        }
        plan.0.retain(|p| !p.1.is_empty());
    }
    let id = net.id();
    for (e, mut ride, mine, passing, _, remote, mut d) in &mut cars {
        let d = &mut *d;
        let entry = KINDS[ride.kind as usize].entry;
        d.age += dt;
        d.since += dt;
        let number = mine.as_ref().map(|m| m.number).or(passing.map(|p| p.number));
        if let Some(mut m) = mine {
            let m = &mut *m;
            if !d.moved { d.moved = true; d.wear.hand_over(&mut m.car); if d.wear.knocks == 0 { d.wear.seed(e.index_u32().wrapping_mul(7919) ^ (time.elapsed_secs() * 1000.0) as u32); } }
            d.wear.armour = ride.style.as_ref().map_or(0.0, Style::armour);
            if std::mem::take(&mut m.mend) { d.wear.repair(); m.car.mend(); }
            let was = d.wear.wrecked;
            for i in m.hits.drain(..) { d.wear.impact(entry, &mut m.car, &i); }
            for p in d.wear.step(entry, &mut m.car, dt) {
                let at = v3(m.car.foot(p.wheel).map(|v| v as f32));
                if p.burst {
                    noises.0.extend([(Bang::Thump, at, 1.3, 1.9), (Bang::Crash(0.1), at, 0.5, 1.6)]);
                    if at.distance(eye.0) < 90.0 { for _ in 0..6 { fx.dirt(at, ride.vehicle.speed, 0.8); } }
                } else if p.rim { noises.0.push((Bang::Crash(0.1), at, 0.35, 1.3)); }
            }
            for (w, old) in m.car.wheels.iter().zip(&mut d.hit) { // kerbs and holes
                let h = w.hit as f32;
                if h > 0.12 && h - *old > 0.1 { noises.0.push((Bang::Thump, ride.vehicle.place.as_vec3() + ride.turn * Vec3::new(w.x as f32, 0.3, w.z as f32), (h * 1.1).clamp(0.1, 1.0), 1.0)); }
                *old = h;
            }
            if d.wear.burning || d.wear.wrecked != was { m.still = 0.0; }
            m.halt = d.wear.burning || d.wear.wrecked;
            if d.wear.wrecked { (ride.rpm, ride.load, ride.braking, ride.blink) = (0.0, 0.0, false, 0); }
        } else {
            d.moved = false;
            // one that burns needs its physics; a very small push is enough for that
            if d.wear.burning && !remote { streets.jolts.push((e, Vec3::Y, ride.vehicle.place.as_vec3())); }
        }
        if let Some(number) = number && ride.key.owner == id && let Some(c) = &mut net.client && !d.wear.whole() && d.since > 0.1 {
            let now = d.wear.write();
            if now != d.told || d.since > 1.0 { c.send_wear(&WearState { number, wear: d.wear.clone() }); (d.told, d.since) = (now, 0.0); }
        }
        // whatever is new since the last picture
        if d.seen.knocks != 0 && d.wear.dents.is_empty() && !d.seen.dents.is_empty() || !d.wear.wrecked && d.seen.wrecked { fx.clean(&mut commands, e); }
        if d.wear == d.seen { continue; }
        if remote && d.age < 1.5 { d.bent.quiet = true; } else if ride.vehicle.place.as_vec3().distance(eye.0) < 350.0 { tell(entry, &ride, d, remote, eye.0, &mut fx, &mut noises); }
        d.seen = d.wear.clone();
    }
}

/// One blow of a weapon to a vehicle of this game
fn strike(b: &Blow, ride: &Ride, mine: Option<Mut<Mine>>, wear: &mut Wear, streets: &mut Streets, luck: f32) {
    let e = KINDS[ride.kind as usize].entry;
    let back = ride.turn.inverse();
    let (p, n) = (back * (b.at - ride.vehicle.place.as_vec3()), back * b.normal);
    let mut car = mine.map(|m| m.map_unchanged(|m| m));
    if let Some(m) = &mut car { m.still = 0.0; }
    match b.how {
        How::Bullet { skin: Skin::Tyre, .. } => {
            let near = |i: usize| { let s = &e.spec; let (x, z) = (if i % 2 == 0 { 1.0 } else { -1.0 } * if i < 2 { s.half_track } else { s.half_track_rear } as f32, s.wheelbase as f32 * if i < 2 { 0.5 } else { -0.5 }); (p.x - x).hypot(p.z - z) };
            let i = (0..4).min_by(|a, b| near(*a).total_cmp(&near(*b))).unwrap_or(0);
            match &mut car { Some(m) => m.car.puncture(i, 0.8), None => wear.flat[i] = wear.flat[i].max(0.3) }
        }
        How::Bullet { skin: Skin::Glass, .. } | How::Bat { glass: true } => wear.smash(pane(e, p.x, p.z, n.x.abs() > n.z.abs())),
        How::Bullet { joules, .. } => { wear.shot(e, p.z, joules); }
        How::Bat { .. } => wear.hurt(e, car.as_mut().map(|m| &mut m.car), 0.05, p.to_array(), (-n).to_array(), 0.5),
        How::Blast(f) => {
            wear.hurt(e, car.as_mut().map(|m| &mut m.car), 0.75 * f, p.to_array(), (-n).to_array(), 14.0 * f);
            for i in 0..4 { if (luck * (i as f32 * 3.7 + 1.0)).fract() < 0.7 * f { match &mut car { Some(m) => m.car.puncture(i, 3.0), None => wear.flat[i] = wear.flat[i].max(0.1) } } }
        }
    }
    // a vehicle on rails that has lost a tyre or is on fire goes on with real physics
    if car.is_none() && (wear.burning || wear.flat.iter().any(|f| *f > 0.0)) { streets.jolts.push((b.car, Vec3::Y, b.at)); }
}

/// Bits that fly and noises, from the difference between what was known and what is so now
fn tell(e: &Entry, ride: &Ride, d: &Damage, remote: bool, eye: Vec3, fx: &mut Fx, noises: &mut Noises) {
    let (now, was) = (&d.wear, &d.seen);
    let (o, v) = (ride.vehicle.place.as_vec3(), ride.vehicle.speed);
    let to = |p: [f32; 3]| o + ride.turn * v3(p);
    let close = o.distance(eye) < 130.0;
    if now.knocks != was.knocks {
        let (power, at) = (now.last.0, to(now.last.1));
        let heavy = (1180.0 / e.spec.mass as f32).powf(0.09);
        noises.0.push((Bang::Crash(power), at, 0.35 + 0.75 * power, (1.12 - 0.16 * power) * heavy));
        if close && power > 0.06 {
            let away = (at - o).with_y(0.0).normalize_or_zero();
            for i in 0..(power * 45.0).min(40.0) as usize { fx.spark(at, v, away); if i % 2 == 0 { fx.chip(at, v, if i % 4 == 0 { 0.03 } else { 0.35 }, o.y); } }
            if power > 0.2 { for _ in 0..6 { fx.dirt(at, v, power); } }
        }
    }
    let panes = now.broken & !was.broken;
    if panes != 0 {
        noises.0.push((Bang::Glass, o + Vec3::Y, 0.5 + 0.4 * now.last.0, 1.0));
        if close {
            let s = &e.spec;
            let (w, l, h, mid) = (s.width as f32, s.length as f32, s.height as f32, s.body_centre as f32);
            for n in (0..14).filter(|n| panes >> n & 1 == 1) {
                let at = to(match n { 0 => [0.0, h * 0.8, mid + l * 0.17], 1 => [0.0, h * 0.8, mid - l * 0.33], _ => [if n < 9 { w * 0.44 } else { -w * 0.44 }, h * 0.8, if l > 6.0 { mid - l / 2.0 + ((n - 2) % 7) as f32 * l / 7.0 } else if (n - 2) % 7 == 1 { 0.3 } else if (n - 2) % 7 == 0 { -0.85 } else { continue }] });
                for _ in 0..if now.wrecked { 25 } else { 45 } { fx.shard(at, v, o.y); }
            }
        }
    }
    if remote && !now.wrecked { for i in 0..4 { if now.flat[i] - was.flat[i] > 0.35 { noises.0.push((Bang::Thump, o, 1.3, 1.9)); break; } } }
    if now.wrecked && !was.wrecked {
        noises.0.push((Bang::Boom, o + Vec3::Y, 1.5, 1.0));
        if o.distance(eye) < 350.0 {
            let mid = to([0.0, 0.8, e.spec.body_centre as f32]);
            for _ in 0..60 { let a = Vec3::new(fx.r(-9.0, 9.0), fx.r(0.0, 7.0), fx.r(-9.0, 9.0)); fx.flame(mid + a * 0.12, a * 0.8, 3.4); }
            for _ in 0..30 { let a = Vec3::new(fx.r(-7.0, 7.0), 0.0, fx.r(-7.0, 7.0)); fx.fume(mid + a * 0.15 + Vec3::Y, a, 1.0); }
            for _ in 0..60 { let a = Vec3::new(fx.r(-5.0, 5.0), 0.0, fx.r(-5.0, 5.0)); fx.spark(mid, a, a.normalize_or_zero()); }
            fx.lit(mid + Vec3::Y, 0.3, 30.0);
        }
    }
}

/// So many things a second, on average
fn some(rate: f32, dt: f32, d: &mut Dice) -> usize { (rate * dt + d.roll()) as usize }

/// Steam, smoke and fire, and what the tyres throw up
fn show(time: Res<Time>, eye: Res<Eye>, mut fx: ResMut<Fx>, cars: Query<(&Ride, Option<&Mine>, &Damage)>) {
    let dt = time.delta_secs();
    if dt <= 0.0 { return; }
    let fx = &mut *fx;
    let mut light: Option<(f32, Vec3, f32)> = None;
    for (ride, mine, d) in &cars {
        let (o, v, w) = (ride.vehicle.place.as_vec3(), ride.vehicle.speed, &d.wear);
        let far = o.distance(eye.0);
        if far > if w.burning { 400.0 } else { 90.0 } { continue; }
        let few = if far > 150.0 { 0.35 } else { 1.0 }; // a column of smoke is seen from afar
        let e = KINDS[ride.kind as usize].entry;
        let s = &e.spec;
        let (wide, half, tall, mid) = (s.width as f32, s.length as f32 / 2.0, s.height as f32, s.body_centre as f32);
        let hearth = o + ride.turn * v3(hearth(e));
        if !w.wrecked && w.health < STEAM {
            for _ in 0..some(if w.health > SMOKE { 2.0 + (STEAM - w.health) * 0.6 } else { 5.0 }, dt, &mut fx.dice) { fx.steam(hearth, v, ((STEAM - w.health) / 16.0).clamp(0.25, 1.0)); }
            if w.health < SMOKE { for _ in 0..some(4.0 + (SMOKE - w.health) * 0.8, dt, &mut fx.dice) { fx.fume(hearth, v, ((18.0 - w.health) / 16.0).clamp(0.1, 1.0)); } }
        }
        if w.burning && w.fire > 0.0 {
            for _ in 0..some((14.0 + w.fire * 76.0) * few, dt, &mut fx.dice) {
                let at = if w.wrecked { let p = Vec3::new(fx.r(-0.36, 0.36) * wide, fx.r(0.5, 0.76) * tall, mid + fx.r(-0.77, 0.77) * half); o + ride.turn * p } else { hearth };
                fx.flame(at, v, 0.75 + w.fire * 0.75);
            }
            let top = if w.wrecked { o + ride.turn * Vec3::new(0.0, tall * 0.92, mid) } else { hearth + Vec3::Y * 0.3 };
            for _ in 0..some((9.0 + 9.0 * w.fire) * few, dt, &mut fx.dice) { fx.fume(top, v, 1.0); }
            if light.is_none_or(|l| far < l.0) && far < 90.0 { light = Some((far, top + Vec3::Y * 0.5, w.fire)); }
        }
        let Some(m) = mine else { continue };
        for (i, q) in m.car.wheels.iter().enumerate().filter(|q| q.1.contact) {
            let at = |c: &Mine| v3(c.car.foot(i).map(|v| v as f32));
            let speed = v.length();
            if q.rim { if speed > 2.0 { for _ in 0..some(4.0 * speed, dt, &mut fx.dice) { fx.spark(at(m), v * 0.6, -v.normalize_or_zero()); } } }
            else if matches!(q.surface, Surface::Dirt | Surface::Grass) {
                if speed > 4.0 { for _ in 0..some((1.1 * speed + 3.0 * q.slip_speed.abs() as f32).min(26.0), dt, &mut fx.dice) { fx.dirt(at(m), v, (speed / 20.0).min(1.0)); } }
            } else {
                let k = crate::tracks::skid(q.slip, q.slip_speed, q.load);
                if k > 0.25 { for _ in 0..some(k * 34.0, dt, &mut fx.dice) { fx.rubber(at(m), v, k); } }
            }
        }
    }
    if let Some((_, at, fire)) = light { let k = fire * fx.r(2.4, 4.4); fx.glow(at, k); }
}

/// Fire and explosions hurt people of this game, never children
fn scorch(time: Res<Time>, me: Res<Me>, mut spared: Local<f32>, mut tick: Local<f32>, mut gone: Local<Vec<Entity>>, cars: Query<(Entity, &Ride, &Damage)>, mut people: Query<(Entity, &mut Person)>) {
    *tick += time.delta_secs();
    let boom: Vec<Entity> = cars.iter().filter(|c| c.2.wear.wrecked && !gone.contains(&c.0) && (c.2.age > 1.5 || c.2.moved)).map(|c| c.0).collect();
    gone.retain(|e| cars.get(*e).is_ok_and(|c| c.2.wear.wrecked));
    // whoever has just come back to life gets time to walk away
    *spared = if me.dead > 0.0 { 8.0 } else { *spared - time.delta_secs() };
    let due = *tick > 0.5;
    if !due && boom.is_empty() { return; }
    if due { *tick = 0.0; }
    let hot: Vec<_> = cars.iter().filter(|c| due && c.2.wear.burning && c.2.wear.fire > 0.1 || boom.contains(&c.0)).map(|(e, r, d)| (e, r.vehicle, d.wear.fire, boom.contains(&e))).collect();
    gone.extend(boom);
    if hot.is_empty() { return; }
    for (who, mut p) in &mut people {
        if who == me.hero && *spared > 0.0 || p.remote || !p.body.alive || trace::child(p.look) { continue; }
        for (e, v, fire, bang) in &hot {
            let inside = p.body.seat.is_some_and(|s| s.car == *e) && p.body.in_car();
            let q = v.inside(p.body.place) - Vec3::Z * v.mid;
            let gap = Vec3::new((q.x.abs() - v.size.x / 2.0).max(0.0), (-q.y - 1.7).max(q.y - v.size.z).max(0.0), (q.z.abs() - v.size.y / 2.0).max(0.0)).length();
            let dir = (p.body.place - v.place).as_vec3().with_y(0.0).normalize_or_zero();
            if *bang && (inside || gap < 6.0) { let k = if inside { 1.0 } else { 1.0 - gap / 6.0 }; p.body.hurt(70.0 * k, dir); if p.body.alive && !inside && k > 0.35 { p.body.knock(dir * 7.0 * k); } }
            else if due && inside { p.body.wound(3.5 * fire.max(0.4), dir); }
            else if due && gap < 1.6 { p.body.wound(7.0 * (1.0 - gap / 2.0) * fire.max(0.3), dir); }
        }
    }
}

/// What the driver should know, unless there is something else to say
fn warn(mut me: ResMut<Me>, cars: Query<(&Damage, &Ride)>) {
    let Some((w, ride)) = me.drives.and_then(|e| cars.get(e).ok()).map(|(d, r)| (&d.wear, r)) else { return };
    if me.hint.is_some() && !(w.burning || w.wrecked) { return; }
    if w.wrecked { me.hint = Some(if ride.cabin.bike.is_some() { "Mototsikl yonib bo‘ldi. F: tushish" } else { "Mashina yonib bo‘ldi. R: yo‘lga qaytarish" }); }
    else if w.burning { me.hint = Some("Dvigatel yonyapti, to‘xtab uzoqlashing"); }
    else if w.flat.iter().any(|f| *f > 0.5) { me.hint = Some("Balon teshilgan. R: tuzatib, yo‘lga qaytarish"); }
}
