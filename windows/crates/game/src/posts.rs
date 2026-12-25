//! Lamps, wire poles, traffic lights and young trees that a car has broken: they fall over, lie there and stand again once nobody is near.
//! `shared::physics` decides which blow breaks what and what it costs the car; here is what is seen and heard of it. Every game works the
//! cars of the other players out for itself: whatever stands inside such a car must have been broken by it, so nothing is sent for this.

use crate::arms::fx::Fx;
use crate::car::{Driving, Mine, Ride};
use crate::city::{Eye, Furniture, GroveHere, Model, Pile, ROWS, Row, Town, Tree, TreeModels};
use crate::damage::{Bang, Noises, Trouble};
use crate::look::Look;
use crate::people::People;
use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::mesh::{Indices, MeshTag, VertexAttributeValues};
use bevy::prelude::*;
use shared::physics::{Post, World as _};
use std::f32::consts::FRAC_PI_2;

/// A lamp, a tall lamp of the median or a wire pole as something to drive into. The wire poles stand fast: their wires could not follow them. Those on bridges stand behind the parapet: no height, so that
/// nobody hits them from below
pub fn pole(kind: usize, x: f32, z: f32, y: f32) -> Post { Post { x: x as f64, z: z as f64, r: [0.13, 0.16, 0.15][kind], h: if y > 0.3 { -1.0 } else { 8.5 }, kind: [3, 3, 0][kind] } }
/// Height by which the poles with the names of the streets are known
const NAMES: f64 = 3.2f32 as f64;
/// A sign, a bench, a bollard and so on, as `furnish()` in street.js writes them: x, z, radius, height, kind
pub fn thing(t: &[f32; 5]) -> Post { Post { x: t[0] as f64, z: t[1] as f64, r: t[2] as f64, h: t[3] as f64, kind: t[4] as u8 } }
/// Trunks after SHAPE in trees.js, as thick as they are half a metre above the ground. The thinner ones can be broken
pub fn tree(t: &Tree, tile: Vec3) -> Post {
    let r = [0.34, 0.2, 0.2, 0.16][t.kind] * 1.15 * t.scale.x as f64;
    Post { x: (tile.x + t.at[0]) as f64, z: (tile.z + t.at[1]) as f64, r, h: 4.0, kind: (r < 0.19) as u8 }
}
pub fn light(at: Vec3, big: bool) -> Post { Post { x: at.x as f64, z: at.z as f64, r: if big { 0.11 } else { 0.075 }, h: if big { 6.4 } else { 3.6 }, kind: 2 } }

/// The pole and the lamps of a traffic light, with the number of its post
#[derive(Component)]
pub struct Lights(pub u32);

/// The place in the mesh of a square from which a sign or a bench was broken off
#[derive(Component)]
struct Gap { mesh: Handle<Mesh>, was: Vec<(u32, [f32; 3])> }

/// On its way to the ground or lying there. `from`: where it stood, `way`: where it falls, `lean`: how far it can lean, `slid`: how far the foot has gone
#[derive(Component)]
struct Fallen { id: u32, from: Transform, way: Vec3, high: f32, lean: f32, angle: f32, turn: f32, slide: f32, slid: f32, age: f32, soft: bool }

/// Broken in this picture: number, the way and the speed of the car
struct Broken { id: u32, car: Vec3, v: Vec3, speed: f32 }

#[derive(Resource)]
struct Pieces { rows: [Model; 3], one: [Handle<Mesh>; 3] }

pub struct PostsPlugin;
impl Plugin for PostsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, |mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>| {
            let rows = ROWS.map(|r| Model::open(r.0));
            let one = std::array::from_fn(|k| { let mut p = Pile::default(); p.put(&rows[k], [0.0; 3], 0.0, Vec3::ONE, ROWS[k].1, |uv| uv); meshes.add(p.mesh().0) });
            commands.insert_resource(Pieces { rows, one });
        }).add_systems(Update, (ram, fell, fall).chain().after(Driving).in_set(People::After));
    }
}

/// For trying out, `--hurt "8:ram3@60"`: at the eighth second the own car is put 9 m before the nearest post of kind 3 and drives at it with 60 km/h
fn ram(mut plan: ResMut<Trouble>, town: Res<Town>, mut cars: Query<(&Ride, &mut Mine)>) {
    for (t, k) in &mut plan.0 {
        let Some((kind, speed)) = k.strip_prefix("ram").and_then(|r| r.split_once('@')).and_then(|(a, b)| Some((a.parse::<u8>().ok()?, b.parse::<f64>().ok()? / 3.6))) else { continue };
        let Some((ride, mut mine)) = cars.iter_mut().next().filter(|_| *t <= 0.0) else { continue };
        let (o, turn) = (ride.vehicle.place, ride.vehicle.heading as f64);
        k.clear();
        let back = 9.0 + ride.spec().length / 2.0;
        // nothing else may stand on the way
        let free = |p: &Post, turn: f64| {
            let mut clear = true;
            town.city.posts(p.x, p.z, back + 4.0, &mut |_, q| {
                let (x, z) = (q.x - p.x, q.z - p.z);
                let along = -(x * turn.sin() + z * turn.cos());
                clear &= x.hypot(z) < 0.01 || (x * turn.cos() - z * turn.sin()).abs() > 2.0 || !(-1.0..back + 3.0).contains(&along);
            });
            clear
        };
        let mut near = Vec::new();
        town.city.posts(o.x, o.z, 200.0, &mut |id, p| if p.kind == kind { near.push((id, *p)); });
        near.sort_by(|a, b| (a.1.x - o.x).hypot(a.1.z - o.z).total_cmp(&(b.1.x - o.x).hypot(b.1.z - o.z)));
        let found = near.iter().find_map(|(id, p)| [0.0, 0.2, -0.2, 0.4, -0.4].map(|a| turn + a).into_iter().find(|t| free(p, *t)).map(|t| (*id, *p, t)));
        let Some((id, p, turn)) = found else { warn!("--hurt: no post of kind {kind} near"); continue };
        mine.car.reset(&town.city, p.x - turn.sin() * back, p.z - turn.cos() * back, turn, o.y + 0.5);
        mine.car.launch(speed);
        mine.still = 0.0;
        info!("ram: post {id} {p:?}");
    }
}

/// Whatever breakable stands well inside the body of another player's car
fn inside(town: &Town, r: &Ride, out: &mut Vec<Broken>) {
    let s = r.spec();
    let (o, v) = (r.vehicle.place, r.vehicle.speed);
    if o.y > 2.5 || v.length_squared() < 4.0 { return; }
    let (half, wide) = (s.length / 2.0, s.width / 2.0);
    town.city.posts(o.x, o.z, half + s.body_centre.abs(), &mut |id, p| {
        let at = r.vehicle.inside(bevy::math::DVec3::new(p.x, o.y, p.z));
        if p.cost() > 0.0 && (at.x as f64).abs() < wide - 0.2 && (at.z as f64 - s.body_centre).abs() < half - 0.25 { out.push(Broken { id, car: o.as_vec3(), v, speed: v.length() }); }
    });
}

fn fell(mut commands: Commands, eye: Res<Eye>, look: Res<Look>, pieces: Res<Pieces>, models: Res<TreeModels>, mut town: ResMut<Town>, mut fx: ResMut<Fx>, mut noises: ResMut<Noises>, mut meshes: ResMut<Assets<Mesh>>,
    mut cars: Query<(&Ride, Option<&mut Mine>)>, rows: Query<(&Row, &Mesh3d, &Transform)>, furniture: Query<(&Mesh3d, &Aabb, &Transform, &Furniture, &MeshMaterial3d<crate::look::Solid>)>, groves: Query<(&GroveHere, &Transform)>, mut poles: Query<(Entity, &Lights, &mut Visibility, &Transform, &Mesh3d, &MeshMaterial3d<crate::look::Solid>, Has<crate::traffic::Head>)>) {
    let mut broken = Vec::new();
    for (ride, mine) in &mut cars {
        if let Some(mut m) = mine {
            let car = ride.vehicle.place.as_vec3();
            if !m.car.felled.is_empty() { broken.extend(m.car.felled.drain(..).map(|f| Broken { id: f.post, car, v: Vec3::from_array(f.v.map(|v| v as f32)), speed: f.speed as f32 })); }
        } else if ride.vehicle.place.as_vec3().distance_squared(eye.0) < 200.0 * 200.0 { inside(&town, ride, &mut broken); }
    }
    for b in broken {
        if !town.city.fell(b.id) { continue; }
        let p = town.city.post(b.id);
        info!("a post of kind {} fell at {:.1}, {:.1}, {:.0} km/h", p.kind, p.x, p.z, b.speed * 3.6);
        let foot = Vec3::new(p.x as f32, 0.0, p.z as f32);
        // forward and to the side where it stood, so that it does not come down through the car
        let on = b.v.with_y(0.0).normalize_or(Vec3::Z);
        let side = if (foot - b.car).cross(on).y > 0.0 { -1.0 } else { 1.0 };
        let way = Quat::from_rotation_y(side * 1.0) * on;
        let push = b.speed.min(30.0);
        let mut start = Fallen { id: b.id, from: Transform::from_translation(foot), way, high: p.h as f32, lean: FRAC_PI_2 - 0.02, angle: 0.0, turn: (push * 0.16).clamp(0.5, 3.4), slide: push * 0.3, slid: 0.0, age: 0.0, soft: false };
        let holds = |first: u32, n: usize| b.id >= first && b.id < first + n as u32;
        if let Some((row, mesh, at)) = rows.iter().find(|r| holds(r.0.first, r.0.items.len())) {
            let l = row.items[(b.id - row.first) as usize];
            start.from = Transform::from_translation(at.translation + Vec3::new(l[0], l[3], l[1])).with_rotation(Quat::from_rotation_y(l[2]));
            let _ = meshes.insert(&mesh.0, row_of(&pieces, row, &town));
            commands.spawn((Mesh3d(pieces.one[row.kind].clone()), MeshMaterial3d(look.metal.clone()), start.from, start));
        } else if let Some((g, at)) = groves.iter().find(|g| holds(g.0.first, g.0.trees.len())) {
            let k = (b.id - g.first) as usize;
            let t = &g.trees[k];
            for e in g.near.iter().skip(k * 2).take(2) { commands.entity(*e).insert(Visibility::Hidden); }
            start.from = Transform { translation: at.translation + Vec3::new(t.at[0], 0.0, t.at[1]), rotation: Quat::from_rotation_y(t.turn), scale: t.scale };
            // it comes to rest on its crown
            (start.lean, start.soft, start.turn, start.slide) = (1.38, true, start.turn * 0.6, start.slide * 0.35);
            commands.spawn((Mesh3d(models.0[0][t.kind].clone()), MeshMaterial3d(look.leaf.clone()), MeshTag::new(t.tint), start.from, start));
        } else if p.kind > 3 {
            start.from = Transform::from_translation(foot);
            // a bench or a bin only tips over
            if p.kind == 6 { (start.turn, start.slide) = (start.turn * 0.8, start.slide * 0.6); }
            for (mesh, aabb, at, f, paint) in &furniture {
                if f.names != (p.h == NAMES) { continue; }
                let (q, half) = (foot - at.translation, Vec3::from(aabb.half_extents) + 1.0);
                if (q - Vec3::from(aabb.center)).with_y(0.0).abs().cmpgt(half).any() { continue; }
                let Some(mut m) = meshes.get_mut(&mesh.0) else { continue };
                let Some((piece, was)) = break_off(&mut m, q, &p) else { continue };
                drop(m);
                let piece = meshes.add(piece);
                commands.spawn((Mesh3d(piece), paint.clone(), start.from, Fallen { ..start }, Gap { mesh: mesh.0.clone(), was }));
            }
        } else {
            for (_, _, mut seen, at, mesh, skin, head) in poles.iter_mut().filter(|l| l.1.0 == b.id) {
                *seen = Visibility::Hidden;
                if head { continue; }
                start.from = *at;
                commands.spawn((Mesh3d(mesh.0.clone()), MeshMaterial3d(skin.0.clone()), start.from, Fallen { ..start }));
                break;
            }
            for (_, _, mut seen, ..) in poles.iter_mut().filter(|l| l.1.0 == b.id) { *seen = Visibility::Hidden; }
        }
        let hard = (b.speed / 22.0).clamp(0.15, 1.0);
        let wood = p.kind == 1;
        noises.0.push((if wood { Bang::Thump } else { Bang::Crash(hard * 0.5) }, foot + Vec3::Y * 0.6, 0.5 + hard * 0.6, if wood { 0.7 } else { 1.25 }));
        if foot.distance(eye.0) < 120.0 {
            for _ in 0..10 { fx.dirt(foot, b.v * 0.4, hard); }
            if !wood { for _ in 0..14 { fx.spark(foot + Vec3::Y * 0.5, b.v * 0.6, way); } }
        }
    }
}

/// Takes everything that stands at one place out of a mesh: the piece, seen from its foot, and what is needed to put it back
fn break_off(m: &mut Mesh, foot: Vec3, p: &Post) -> Option<(Mesh, Vec<(u32, [f32; 3])>)> {
    let reach = if p.kind == 5 { 2.2 } else if p.h == NAMES { 1.15 } else { (p.r as f32 + 0.35).max(0.5) };
    let index: Vec<usize> = m.indices()?.iter().collect();
    let VertexAttributeValues::Float32x3(places) = m.attribute(Mesh::ATTRIBUTE_POSITION)? else { return None };
    let holds: Vec<bool> = places.iter().map(|q| (q[0] - foot.x).hypot(q[2] - foot.z) < reach && q[1] > -1.0 && q[1] < p.h as f32 + 1.5).collect();
    let mut o = m.clone();
    o.asset_usage = RenderAssetUsages::RENDER_WORLD;
    o.insert_indices(Indices::U32(index.as_chunks::<3>().0.iter().filter(|t| t.iter().all(|i| holds[*i])).flatten().map(|i| *i as u32).collect()));
    let was: Vec<_> = places.iter().zip(&holds).zip(0..).filter(|q| *q.0.1).map(|((q, _), i)| (i, *q)).collect();
    if was.is_empty() { return None; }
    for q in o.attribute_mut(Mesh::ATTRIBUTE_POSITION).and_then(floats)? { *q = [q[0] - foot.x, q[1], q[2] - foot.z]; }
    let places = m.attribute_mut(Mesh::ATTRIBUTE_POSITION).and_then(floats)?;
    // below the ground, all in one point
    for (i, _) in &was { places[*i as usize] = [foot.x, -5.0, foot.z]; }
    Some((o, was))
}
fn floats(v: &mut VertexAttributeValues) -> Option<&mut Vec<[f32; 3]>> { if let VertexAttributeValues::Float32x3(v) = v { Some(v) } else { None } }

/// Lamps of one row without those that lie
fn row_of(pieces: &Pieces, row: &Row, town: &Town) -> Mesh {
    let mut o = Pile::default();
    for (l, id) in row.items.iter().zip(row.first..) {
        // a mesh must not be empty: one that lies is there as a point below the ground
        if town.city.stands(id) { o.put(&pieces.rows[row.kind], [l[0], l[3], l[1]], l[2], Vec3::ONE, ROWS[row.kind].1, |uv| uv); } else if row.items.len() == 1 { o.put(&pieces.rows[row.kind], [l[0], l[3], l[1]], l[2], Vec3::ZERO, [0; 3], |uv| uv); }
    }
    o.mesh().0
}

fn fall(mut commands: Commands, time: Res<Time>, eye: Res<Eye>, pieces: Res<Pieces>, mut town: ResMut<Town>, mut noises: ResMut<Noises>, mut fx: ResMut<Fx>, mut meshes: ResMut<Assets<Mesh>>, mut all: Query<(Entity, &mut Fallen, &mut Transform, Option<&Gap>)>,
    rows: Query<(&Row, &Mesh3d)>, groves: Query<&GroveHere>, mut poles: Query<(&Lights, &mut Visibility)>) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut f, mut at, gap) in &mut all {
        f.age += dt;
        if f.age > 45.0 && f.from.translation.distance_squared(eye.0) > 280.0 * 280.0 { // nobody sees how it gets up
            let id = f.id;
            town.city.stand(id);
            if let Some(g) = gap && let Some(mut m) = meshes.get_mut(&g.mesh) && let Some(places) = m.attribute_mut(Mesh::ATTRIBUTE_POSITION).and_then(floats) { for (i, q) in &g.was { places[*i as usize] = *q; } }
            commands.entity(e).despawn();
            if let Some((row, mesh)) = rows.iter().find(|r| id >= r.0.first && id < r.0.first + r.0.items.len() as u32) { let _ = meshes.insert(&mesh.0, row_of(&pieces, row, &town)); }
            if let Some(g) = groves.iter().find(|g| id >= g.first && id < g.first + g.trees.len() as u32) { for e in g.near.iter().skip((id - g.first) as usize * 2).take(2) { commands.entity(*e).insert(Visibility::Inherited); } }
            for (_, mut seen) in poles.iter_mut().filter(|l| l.0.0 == id) { *seen = Visibility::Inherited; }
            continue;
        }
        if f.turn == 0.0 && f.slide == 0.0 { continue; }
        let (high, before) = (f.high, f.turn);
        f.turn += 1.5 * 9.81 / high * f.angle.sin() * dt;
        f.angle += f.turn * dt;
        if f.angle >= f.lean {
            f.angle = f.lean;
            f.turn = if before > 0.7 { -before * if f.soft { 0.12 } else { 0.2 } } else { 0.0 };
            let top = f.from.translation + f.way * high * 0.7;
            if before > 0.7 && top.distance_squared(eye.0) < 150.0 * 150.0 {
                let k = (before / 3.0).min(1.0);
                noises.0.push((if f.soft { Bang::Thump } else { Bang::Crash(0.25 * k) }, top, 0.3 + 0.7 * k, if f.soft { 0.6 } else { 1.5 }));
                for i in 0..12 { let p = f.from.translation + f.way * high * (0.2 + i as f32 * 0.065); fx.dirt(p, f.way * 2.0, k); }
            }
        }
        f.slid += f.slide * dt;
        f.slide = (f.slide - 7.0 * dt).max(0.0);
        // it turns about its foot; lying, half of its thickness is above the ground
        *at = f.from.with_rotation(Quat::from_axis_angle(Vec3::Y.cross(f.way), f.angle) * f.from.rotation);
        at.translation = f.from.translation + f.way * f.slid + Vec3::Y * 0.12 * f.angle.sin();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trees_of_the_city_stop_cars() {
        let t = |kind, k: f32| tree(&Tree { size: [0.4, 6.0], at: [1.0, 2.0], turn: 0.0, scale: Vec3::splat(k), kind, tint: 0 }, Vec3::new(10.0, 0.0, 0.0));
        assert_eq!((t(0, 0.72).kind, t(0, 1.2).kind), (0, 0), "a big plane tree is fixed");
        assert_eq!(t(3, 0.8).kind, 1);
        assert!(t(3, 0.8).cost() > 100_000.0 && t(3, 0.8).x == 11.0);
    }
}
