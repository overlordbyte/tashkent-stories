//! How the bodywork bends: `bend`, the broken windows and the loose bonnet, boot and bumpers of `car.js` of the browser game.
//! Only a vehicle that has been hit and is close gets meshes of its own, and only of those parts that have changed; all others go on sharing theirs.
//! The meshes are worked out on other threads from the dents, so that every game shows the same.

use crate::car::{KINDS, Ride};
use crate::city::Eye;
use crate::damage::Damage;
use crate::garage::{Apart, BODY, DOOR, Garage, Heap, LIDS, NEAR, Piece, RIM, Shown, Skin, WHEEL, colour8, place};
use crate::look::Solid;
use crate::people::Dice;
use crate::tuning::dress::Coat;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use shared::damage::{BONNET, Dent, FRONT_BUMPER, Wear, pane};
use shared::physics::Entry;
use std::sync::Arc;

const NEAR_ENOUGH: f32 = 110.0;
/// Vehicles worked on at a time
const BENCHES: usize = 2;

/// What of the damage can be seen in the meshes
#[derive(Clone, PartialEq, Default)]
struct Look { dents: Vec<Dent>, broken: u16, /// moves by itself or has gone
    open: [bool; 4], rim: [bool; 4] }
impl Look {
    fn of(w: &Wear) -> Look { Look { dents: w.dents.clone(), broken: w.broken, open: std::array::from_fn(|i| w.loose[i] > if i < FRONT_BUMPER { 0.02 } else { 0.35 }), rim: w.rim } }
}
struct Made { lod: usize, part: usize, skin: Skin, wheel: Option<usize>, /// None: nothing is left of it
    mesh: Option<Mesh> }

/// The state of the meshes of one vehicle
#[derive(Default)]
pub struct Bent {
    now: Look, job: Option<(Look, Task<(Vec<Made>, [Vec3; 4])>)>, /// the first piece of the body that all this was done to
    on: Option<Entity>, lids: [Option<Lid>; 4], gone: [bool; 4], burnt: bool, /// nothing falls off, because it happened before anybody looked
    pub quiet: bool,
}
struct Lid { e: Entity, at: Vec3, turn: f32, speed: f32 }

/// How many are being worked on, and when shapes were last forgotten
#[derive(Resource, Default)]
pub struct Bench { busy: usize, tidy: f32 }

// ---------- the mathematics

fn wave(x: f32, y: f32, z: f32) -> f32 { (x * 9.1 + (y * 7.3).sin() * 1.3).sin() * (y * 8.3 + (z * 6.1).sin() * 1.7).sin() * (z * 9.7 + (x * 5.9).sin() * 1.1).sin() }
fn hash(x: f32, y: f32, z: f32) -> f32 { let s = (x * 12.9898 + y * 78.233 + z * 37.719).sin() * 43758.547; s - s.floor() }

/// Where a point of the bodywork has gone
fn moved(e: &Entry, dents: &[Dent], p: Vec3, give: f32) -> Vec3 {
    let mut o = Vec3::ZERO;
    for d in dents {
        let (x, y, z) = (p.x - d.p[0], (p.y - d.p[1]) * 0.75, p.z - d.p[2]);
        let q = 1.0 - (x * x + y * y + z * z) / (d.r * d.r);
        if q <= 0.0 { continue; }
        let f = q * q * (3.0 - 2.0 * q);
        let fold = wave(p.x + d.s, p.y, p.z - d.s);
        let (amt, wr) = (d.depth * f * give * (0.86 + 0.30 * fold), d.depth * f * 0.13 * give);
        o.x += d.d[0] * amt + wr * fold * (hash((p.x * 14.0).round(), 1.0, d.s) - 0.5);
        o.y += d.d[1] * amt + wr * wave(p.z, p.x + d.s, p.y);
        o.z += d.d[2] * amt + wr * fold * (hash(3.0, (p.y * 14.0).round(), d.s) - 0.5);
    }
    let end = (p.z - e.spec.body_centre as f32).abs() > e.spec.length as f32 / 2.0 - 0.765;
    o.clamp_length_max(if end { 0.46 } else { 0.24 })
}

fn normals(h: &Heap) -> Vec<Vec3> {
    let mut n = vec![Vec3::ZERO; h.p.len()];
    for t in h.i.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| Vec3::from_array(h.p[i as usize]));
        let f = (b - a).cross(c - a);
        for i in t { n[*i as usize] += f; }
    }
    n
}

/// Bends a mesh in place; false if nothing has happened to it
fn dent(e: &Entry, dents: &[Dent], h: &mut Heap) -> bool {
    let off: Vec<Vec3> = h.p.iter().zip(&h.give).map(|(p, g)| moved(e, dents, Vec3::from_array(*p), *g as f32 / 255.0)).collect();
    if off.iter().all(|o| *o == Vec3::ZERO) { return false; }
    let before = normals(h);
    for (p, o) in h.p.iter_mut().zip(&off) { for k in 0..3 { p[k] += o[k]; } }
    let after = normals(h);
    for (i, o) in off.iter().enumerate() {
        let k = (o.length() * 30.0).min(1.0);
        if k == 0.0 { continue; }
        // the shape's own normals are turned by as much as its faces have turned, which leaves smooth and sharp edges as they were
        let n = Vec3::from_array(std::array::from_fn(|c| h.n[i * 4 + c] as i8 as f32 / 127.0));
        let n = (Quat::from_rotation_arc(before[i].normalize_or(n), after[i].normalize_or(n)) * n).lerp(n, 1.0 - k).normalize_or(n) * 127.0;
        for c in 0..3 { h.n[i * 4 + c] = n[c] as i8 as u8; }
    }
    true
}

/// Takes the broken windows out
fn shatter(e: &Entry, broken: u16, h: &mut Heap) -> bool {
    let (was, w) = (h.i.len(), e.spec.width as f32);
    let keep: Vec<u32> = h.i.as_chunks::<3>().0.iter().filter(|t| {
        let (mut c, mut n) = (Vec3::ZERO, Vec2::ZERO);
        for i in t.iter() { let i = *i as usize; c += Vec3::from_array(h.p[i]) / 3.0; n += Vec2::new((h.n[i * 4] as i8 as f32).abs(), (h.n[i * 4 + 2] as i8 as f32).abs()); }
        broken >> pane(e, c.x, c.z, c.x.abs() > w * 0.308 && n.x > n.y) & 1 == 0
    }).flatten().copied().collect();
    h.i = keep;
    h.i.len() != was
}

/// Something to see under the bonnet of the one model that has nothing there
fn engine(h: &mut Heap) {
    for (s, p, c, metal) in [([0.62, 0.34, 0.40], [0.06, 0.60, 1.36], 0x54575a, 0.7), ([0.50, 0.07, 0.30], [0.06, 0.80, 1.36], 0x17181a, 0.3), ([1.08, 0.36, 0.05], [0.0, 0.55, 1.68], 0x2a2d30, 0.5), ([0.24, 0.19, 0.17], [0.45, 0.72, 1.42], 0x101113, 0.3), ([0.20, 0.15, 0.16], [-0.46, 0.74, 1.40], 0xd8dad6, 0.0), ([1.2, 0.08, 0.06], [0.0, 0.34, 1.72], 0x3b3e42, 0.6f32)] {
        let c: u32 = c;
        let c = Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8).to_linear().to_f32_array();
        h.add(&Mesh::from(Cuboid::from_size(Vec3::from_array(s))), Transform::from_translation(Vec3::from_array(p)), colour8(c), place(0.6, metal));
        h.give.resize(h.p.len(), 255);
    }
}

/// All meshes that are not as they were made
fn work(e: &Entry, a: &Apart, look: &Look) -> Vec<Made> {
    let mut out = Vec::new();
    for (lod, parts) in a.lods.iter().enumerate() {
        let glass = |s: Skin| a.glass.is_some_and(|g| s == Skin::Own(g));
        let change = |skin: Skin, h: &mut Heap| { let b = dent(e, &look.dents, h); glass(skin) && look.broken != 0 && shatter(e, look.broken, h) || b };
        let done = |mut h: Heap, off: Vec3| { if h.i.is_empty() { return None; } for p in &mut h.p { for k in 0..3 { p[k] -= off[k]; } } Some(h.mesh()) };
        // the body, with all lids that are still shut
        let mut body: Vec<(Skin, Heap, bool)> = parts[BODY].iter().map(|(s, h)| (*s, h.clone(), false)).collect();
        for k in 0..4 { for (s, h) in &parts[LIDS + k] {
            let at = body.iter().position(|b| b.0 == *s).unwrap_or_else(|| { body.push((*s, Heap::default(), false)); body.len() - 1 });
            if look.open[k] { body[at].2 = true; } else { body[at].1.join(h); }
        } }
        if lod == 0 && look.open[BONNET] && e.id == "cobalt" && let Some(b) = body.iter_mut().find(|b| b.0 == Skin::Plain) { engine(&mut b.1); }
        for (skin, mut h, less) in body { if change(skin, &mut h) || less { out.push(Made { lod, part: BODY, skin, wheel: None, mesh: done(h, Vec3::ZERO) }); } }
        for (skin, h) in &parts[DOOR] { let mut h = h.clone(); if change(*skin, &mut h) { out.push(Made { lod, part: DOOR, skin: *skin, wheel: None, mesh: done(h, a.doors[lod]) }); } }
        for k in (0..4).filter(|k| look.open[*k]) { for (skin, h) in &parts[LIDS + k] { let mut h = h.clone(); change(*skin, &mut h); out.push(Made { lod, part: LIDS + k, skin: *skin, wheel: None, mesh: done(h, a.lids[k]) }); } }
        // wheels without their rubber
        for w in (0..4).filter(|w| look.rim[*w]) { for part in BARE { for (skin, h) in &parts[part] { out.push(Made { lod, part, skin: *skin, wheel: Some(w), mesh: done(h.clone(), Vec3::ZERO) }); } } }
    }
    out
}
/// The parts of wheels that have rubber in them
const BARE: std::ops::Range<usize> = WHEEL..RIM;

// ---------- on the stage

/// Brings the meshes in step with the damage
pub fn bend(mut commands: Commands, time: Res<Time>, eye: Res<Eye>, mut garage: ResMut<Garage>, mut bench: ResMut<Bench>, mut meshes: ResMut<Assets<Mesh>>, mut cars: Query<(Entity, &Ride, &mut Shown, &mut Damage)>, solid: Query<&MeshMaterial3d<Solid>>, coat: Query<&MeshMaterial3d<Coat>>, plates: Query<&crate::plate::Plated>, mut sights: Query<&mut Visibility>) {
    let mut busy = 0;
    let mut dice = Dice::new(time.elapsed().as_millis() as u32);
    for (e, ride, mut s, mut d) in &mut cars {
        let d = &mut *d;
        if !s.dressed || d.wear.whole() && d.bent.on.is_none() { continue; }
        let (b, wear) = (&mut d.bent, &d.wear);
        let first = s.pieces.first().map(|p| p.e);
        if b.on != first { *b = Bent { on: first, gone: if b.quiet { std::array::from_fn(|i| wear.shed(i)) } else { b.gone }, quiet: false, ..default() }; }
        if b.quiet { b.quiet = false; b.gone = std::array::from_fn(|i| wear.shed(i)); }
        let want = Look::of(wear);
        // repaired: it gets the shapes that all share back
        if (b.now != Look::default() || b.burnt) && want == Look::default() && !wear.wrecked { *b = Bent { on: first, ..default() }; s.again = true; continue; }
        let kind = KINDS[ride.kind as usize].entry;
        if let Some((look, job)) = &mut b.job {
            busy += 1;
            let Some((made, lids)) = block_on(poll_once(job)) else { continue };
            b.now = std::mem::take(look);
            b.job = None;
            // a piece that was nothing but rubber
            for p in s.pieces.iter().filter(|p| BARE.contains(&p.part) && b.now.rim.get(p.wheel) == Some(&true)) {
                if !made.iter().any(|m| m.lod == p.lod && m.part == p.part && m.skin == p.skin) { commands.entity(p.e).insert(Visibility::Hidden); }
            }
            for m in made {
                let mesh = m.mesh.map(|m| meshes.add(m));
                let mut there = false;
                for p in s.pieces.iter().filter(|p| p.lod == m.lod && p.part == m.part && p.skin == m.skin && m.wheel.is_none_or(|w| w == p.wheel)) {
                    there = true;
                    match &mesh { Some(h) => { commands.entity(p.e).insert(Mesh3d(h.clone())); } None => { commands.entity(p.e).insert(Visibility::Hidden); } }
                }
                let Some(k) = m.part.checked_sub(LIDS).filter(|k| *k < 4 && !there && !b.gone[*k]) else { continue };
                let Some(mesh) = mesh else { continue };
                let hinge = match &b.lids[k] { Some(l) => l.e, None => {
                    let h = commands.spawn((Transform::from_translation(lids[k]), Visibility::default(), ChildOf(e))).id();
                    s.all.push(h);
                    b.lids[k] = Some(Lid { e: h, at: lids[k], turn: 0.0, speed: 0.0 });
                    h
                } };
                let mut c = commands.spawn((Mesh3d(mesh), Transform::default(), VisibilityRange::abrupt(NEAR[m.lod], NEAR[m.lod + 1]), ChildOf(hinge)));
                if let Some(like) = s.pieces.iter().find(|p| p.lod == m.lod && p.part == BODY && p.skin == m.skin).map(|p| p.e) {
                    if let Ok(x) = coat.get(like) { c.insert(x.clone()); } else if let Ok(x) = solid.get(like) { c.insert(x.clone()); }
                }
                if b.burnt { c.remove::<MeshMaterial3d<Coat>>().insert(MeshMaterial3d(garage.burnt.clone())); }
                if !matches!(m.skin, Skin::Paint | Skin::Plain | Skin::Metal) { c.insert(NotShadowCaster); }
                let c = c.id();
                if matches!(m.skin, Skin::Tail(_) | Skin::Brake | Skin::Head(_)) && !b.burnt { s.lamps.push((c, m.skin)); s.lit = u8::MAX; }
                s.pieces.push(Piece { e: c, part: m.part, skin: m.skin, lod: m.lod, wheel: 0 });
            }
        }
        // bumpers come off
        for k in FRONT_BUMPER..4 {
            if !wear.shed(k) || b.gone[k] || b.lids[k].is_none() && (b.now != want || b.job.is_some()) { continue; }
            b.gone[k] = true;
            let Some(l) = b.lids[k].take() else { continue };
            let own: Vec<Entity> = s.pieces.extract_if(.., |p| p.part == LIDS + k).map(|p| p.e).collect();
            s.all.retain(|c| *c != l.e);
            s.lamps.retain(|l| !own.contains(&l.0));
            let v = ride.vehicle.speed * 0.7 + Vec3::new(dice.between(-1.5, 1.5), 2.0, dice.between(-1.5, 1.5));
            let at = ride.vehicle.place.as_vec3() + ride.turn * l.at;
            commands.entity(l.e).remove::<ChildOf>().insert((Transform::from_translation(at).with_rotation(ride.turn), Loose { v, spin: Vec3::new(dice.between(-5.0, 5.0), dice.between(-4.0, 4.0), dice.between(-5.0, 5.0)), floor: ride.vehicle.place.y as f32, left: 40.0 }));
        }
        if let Ok(p) = plates.get(e) { for (k, q) in p.0.iter().enumerate() { if (wear.shed(FRONT_BUMPER + k) && b.gone[FRONT_BUMPER + k] || wear.wrecked) && let Some(q) = q && let Ok(mut v) = sights.get_mut(*q) && *v != Visibility::Hidden { *v = Visibility::Hidden; } } }
        if wear.wrecked && !b.burnt {
            b.burnt = true;
            s.lamps.clear();
            for p in &s.pieces { commands.entity(p.e).remove::<MeshMaterial3d<Coat>>().insert(MeshMaterial3d(garage.burnt.clone())); }
        }
        if want == b.now || b.job.is_some() || busy >= BENCHES || bench.busy >= BENCHES || ride.vehicle.place.as_vec3().distance(eye.0) > NEAR_ENOUGH { continue; }
        let Some(apart) = garage.apart(ride.kind) else { continue };
        busy += 1;
        let look = want.clone();
        b.job = Some((want, AsyncComputeTaskPool::get().spawn(async move { let a: Arc<Apart> = apart; (work(kind, &a, &look), a.lids) })));
    }
    bench.busy = busy;
    bench.tidy += time.delta_secs();
    if bench.tidy > 20.0 { bench.tidy = 0.0; let used: Vec<u8> = cars.iter().filter(|c| !c.3.wear.whole()).map(|c| c.1.kind).collect(); garage.forget(|k| used.contains(&k)); }
}

/// A bumper that has fallen off
#[derive(Component)]
pub struct Loose { v: Vec3, spin: Vec3, floor: f32, left: f32 }

/// Loose lids flap in the wind, and what has fallen off tumbles along the road
pub fn swing(mut commands: Commands, time: Res<Time>, mut cars: Query<(&Ride, &mut Damage)>, mut parts: Query<(Entity, &mut Transform, Option<&mut Loose>)>) {
    let (dt, t) = (time.delta_secs().min(0.05), time.elapsed_secs());
    for (ride, mut d) in &mut cars {
        if d.bent.lids.iter().all(Option::is_none) { continue; }
        let d = &mut *d;
        let lift = (ride.vehicle.speed.dot(ride.turn * Vec3::Z).max(0.0) / 32.0).powi(2).min(1.0);
        for (k, l) in d.bent.lids.iter_mut().enumerate() {
            let Some(l) = l else { continue };
            let Ok((_, mut at, _)) = parts.get_mut(l.e) else { continue };
            let much = d.wear.loose[k];
            let to = if k >= FRONT_BUMPER {
                let q = (much - 0.35).clamp(0.0, 0.6);
                Transform::from_translation(l.at - Vec3::Y * q * 0.12).with_rotation(Quat::from_rotation_z(q * 0.22))
            } else {
                let open = if k == BONNET { 0.95 } else { 0.9 };
                let lift = if k == BONNET { lift } else { 0.0 };
                let goal = if much > 0.02 { much * open * (0.35 + 0.65 * lift + 0.10 * (23.0 * t).sin() * lift) + if much > 0.75 { 0.3 } else { 0.0 } } else { 0.0 };
                if d.wear.wrecked && l.speed == 0.0 && l.turn < 0.2 { l.speed = 8.0; }
                l.speed += ((goal - l.turn) * 60.0 - 7.0 * l.speed) * dt;
                l.turn = (l.turn + l.speed * dt).clamp(0.0, open + 0.25);
                Transform::from_translation(l.at).with_rotation(Quat::from_rotation_x(if k == BONNET { -l.turn } else { l.turn }))
            };
            if *at != to { *at = to; }
        }
    }
    for (e, mut at, l) in &mut parts {
        let Some(mut l) = l else { continue };
        l.left -= dt;
        if l.left < 0.0 { commands.entity(e).try_despawn(); continue; }
        if l.v == Vec3::ZERO { continue; }
        l.v.y -= 9.81 * dt;
        at.translation += l.v * dt;
        at.rotation = (Quat::from_scaled_axis(l.spin * dt) * at.rotation).normalize();
        let floor = l.floor + 0.12;
        if at.translation.y < floor {
            at.translation.y = floor;
            l.v = Vec3::new(l.v.x * 0.6, if l.v.y < -1.0 { -l.v.y * 0.3 } else { 0.0 }, l.v.z * 0.6);
            l.spin *= 0.5;
            if l.v.length() < 0.3 { l.v = Vec3::ZERO; }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A hard blow to the front bends the front of every model and leaves the back alone; windows go out, and nothing becomes a mess of numbers
    #[test]
    fn every_model_bends() {
        for k in KINDS.iter() {
            let (e, t) = (k.entry, std::time::Instant::now());
            let a = crate::garage::take_apart(e);
            let read = t.elapsed();
            let mut w = Wear::default();
            let nose = (e.spec.body_centre + e.spec.length / 2.0) as f32;
            for x in [-0.5, 0.0, 0.5] { w.hurt(e, None, 1.0, [x, 0.6, nose], [0.0, 0.0, -1.0], 15.0); }
            let t = std::time::Instant::now();
            let made = work(e, &a, &Look::of(&w));
            assert!(made.iter().any(|m| m.lod == 0 && m.part == BODY && m.skin == Skin::Paint), "{}: the paint is as it was", e.id);
            let (mut most, mut back) = (0f32, 0f32);
            for (_, h) in &a.lods[0][BODY] { for p in &h.p { let o = moved(e, &w.dents, Vec3::from_array(*p), 1.0); assert!(o.is_finite()); most = most.max(o.length()); if p[2] < nose - 2.0 { back = back.max(o.length()); } } }
            assert!(most > 0.12 && most < 0.47 && back < 1e-6, "{}: {most} in front, {back} behind", e.id);
            println!("{}: {} pieces, read in {} ms, bent in {} ms", e.id, made.len(), read.as_millis(), t.elapsed().as_millis());
        }
    }
}
