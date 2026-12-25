//! Black tracks that sliding tyres leave on the road, and what is seen and heard of the slides of the other players' cars.
//! The road keeps the last 700 metres or so: eight strips, each one mesh that is rebuilt only while it is being drawn.

use crate::arms::fx::{Fx, Ground, Quads};
use crate::car::{Driving, Mine, Ride};
use crate::city::Eye;
use crate::people::People;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use shared::physics::Surface;

const STRIPS: usize = 8;
const LONG: usize = 240;
/// Metres between two edges of a track, and how far away a slide still counts
const STEP: f32 = 0.35;
const FAR: f32 = 140.0;

/// Across the track at one place
#[derive(Clone, Copy)]
struct Edge { p: Vec3, side: Vec3, a: f32, dirt: bool }
struct Strip { e: Entity, mesh: Handle<Mesh>, from: Vec3, parts: Vec<[Edge; 2]>, changed: bool }
#[derive(Default, Clone, Copy)]
struct Tyre { last: Option<Edge>, was: Option<Vec3>, slip: f32 }

#[derive(Resource, Default)]
pub struct Tracks { strips: Vec<Strip>, now: usize, tyres: HashMap<Entity, [Tyre; 4]> }
impl Tracks {
    /// How much the rear tyres of another player's car slide, 0 to 1
    pub fn slide(&self, e: Entity) -> f32 { self.tyres.get(&e).map_or(0.0, |t| t[2].slip.max(t[3].slip)) }
}

/// How much a tyre leaves behind and squeals: past its best grip, fast enough and with weight on it
pub fn skid(slip: f64, speed: f64, load: f64) -> f32 { (((slip - 0.92) * 1.5).clamp(0.0, 1.0) * ((speed - 0.7) / 3.2).clamp(0.0, 1.0) * (load / 2200.0).clamp(0.0, 1.2)) as f32 }

pub struct TracksPlugin;
impl Plugin for TracksPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Tracks>().add_systems(Startup, setup.after(crate::arms::fx::setup)).add_systems(Update, (press, draw).chain().after(Driving).in_set(People::After));
    }
}

fn setup(mut commands: Commands, ground: Res<Ground>, mut meshes: ResMut<Assets<Mesh>>, mut tracks: ResMut<Tracks>) {
    for _ in 0..STRIPS {
        let mesh = meshes.add(Quads::default().mesh());
        let e = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(ground.0.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster, NoFrustumCulling, Aabb::default())).id();
        tracks.strips.push(Strip { e, mesh, from: Vec3::ZERO, parts: Vec::new(), changed: false });
    }
}

fn press(time: Res<Time>, eye: Res<Eye>, mut fx: ResMut<Fx>, mut tracks: ResMut<Tracks>, cars: Query<(Entity, &Ride, Option<&Mine>)>) {
    let dt = time.delta_secs();
    if dt <= 0.0 { return; }
    let tracks = &mut *tracks;
    let mut seen = std::mem::take(&mut tracks.tyres);
    for (e, ride, mine) in &cars {
        let o = ride.vehicle.place.as_vec3();
        if o.distance_squared(eye.0) > FAR * FAR || (mine.is_none() && ride.vehicle.speed.length_squared() < 9.0) { continue; }
        let mut tyres = seen.remove(&e).unwrap_or_default();
        let (s, side) = (ride.spec(), ride.turn * Vec3::X);
        let bike = s.bike.is_some();
        let width = if bike { 0.045 } else { 0.4 * s.width as f32 / 7.0 };
        for (i, t) in tyres.iter_mut().enumerate().filter(|t| !bike || t.0 % 2 == 0) {
            let (p, a, wide, dirt);
            if let Some(m) = mine {
                let w = &m.car.wheels[i];
                p = Vec3::from_array(m.car.foot(i).map(|v| v as f32));
                dirt = matches!(w.surface, Surface::Dirt | Surface::Grass);
                let speed = ride.vehicle.speed.length();
                a = if !w.contact { 0.0 } else if w.rim { if speed > 1.0 { 0.7 } else { 0.0 } } else if dirt { (speed * 0.04).min(0.32) } else { skid(w.slip, w.slip_speed, w.load) * 0.72 };
                wide = if w.rim { 0.05 } else { width };
            } else {
                // only the picture of this car is here: its rear tyres slide when they move sideways
                if i < 2 { continue; }
                let x = if i % 2 == 1 { -s.half_track_rear } else { s.half_track_rear } as f32;
                p = o + ride.turn * Vec3::new(x, 0.0, -s.wheelbase as f32 / 2.0);
                let v = t.was.map_or(Vec3::ZERO, |w| (p - w) / dt);
                t.was = Some(p);
                let now = if v.length_squared() < 90.0 * 90.0 { ((v.dot(side).abs() - 1.2) / 4.0).clamp(0.0, 1.0) } else { 0.0 };
                t.slip += (now - t.slip) * (dt * 9.0).min(1.0);
                if t.slip > 0.25 { let k = t.slip; for _ in 0..(k * 30.0 * dt + fx.dice.roll()) as usize { fx.rubber(p, v, k); } }
                (a, wide, dirt) = (t.slip * 0.72, width, false);
            }
            let edge = Edge { p: p + Vec3::Y * 0.012, side: side.with_y(0.0).normalize_or(Vec3::X) * wide, a, dirt };
            if a < 0.03 { t.last = None; continue; }
            let Some(last) = t.last else { t.last = Some(edge); continue };
            let gap = last.p.distance_squared(edge.p);
            if gap < STEP * STEP { continue; }
            if gap < 9.0 {
                if tracks.strips[tracks.now].parts.len() >= LONG { tracks.now = (tracks.now + 1) % STRIPS; tracks.strips[tracks.now].parts.clear(); }
                let strip = &mut tracks.strips[tracks.now];
                if strip.parts.is_empty() { strip.from = last.p; }
                strip.parts.push([last, edge]);
                strip.changed = true;
            }
            t.last = Some(edge);
        }
        tracks.tyres.insert(e, tyres);
    }
}

fn draw(eye: Res<Eye>, mut tracks: ResMut<Tracks>, mut meshes: ResMut<Assets<Mesh>>, mut them: Query<(&mut Transform, &mut Visibility)>) {
    for s in &mut tracks.strips {
        let Ok((mut at, mut seen)) = them.get_mut(s.e) else { continue };
        let on = if !s.parts.is_empty() && s.from.distance_squared(eye.0) < 250.0 * 250.0 { Visibility::Visible } else { Visibility::Hidden };
        if *seen != on { *seen = on; }
        if !std::mem::take(&mut s.changed) { continue; }
        if at.translation != s.from { at.translation = s.from; }
        let _ = meshes.insert(&s.mesh, strip(&s.parts, s.from));
    }
}

/// Darkest in the middle and gone at the edges
fn strip(parts: &[[Edge; 2]], from: Vec3) -> Mesh {
    let mut q = Quads::default();
    for [a, b] in parts {
        let c = |e: &Edge, k: f32| (if e.dirt { Vec3::new(0.13, 0.09, 0.05) } else { Vec3::new(0.012, 0.012, 0.014) }).extend(e.a * k);
        let at = |e: &Edge, k: f32| e.p - from + e.side * k;
        for [(l, dark), (r, light)] in [[(-1.0, 0.0), (-0.6, 1.0)], [(-0.6, 1.0), (0.6, 1.0)], [(0.6, 1.0), (1.0, 0.0)]] {
            let mut at = [at(a, l), at(a, r), at(b, r), at(b, l)];
            let mut c = [c(a, dark), c(a, light), c(b, light), c(b, dark)];
            // seen from above whichever way the car goes
            if (at[1] - at[0]).cross(at[2] - at[0]).y < 0.0 { at.swap(1, 3); c.swap(1, 3); }
            q.plain(at, c);
        }
    }
    q.mesh()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_track_faces_the_sky() {
        for way in [1.0, -1.0] {
            let e = |z: f32| Edge { p: Vec3::new(0.0, 0.0, z * way), side: Vec3::X * 0.1, a: 0.7, dirt: false };
            let m = strip(&[[e(0.0), e(1.0)]], Vec3::ZERO);
            let p = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().to_vec();
            let i: Vec<usize> = m.indices().unwrap().iter().collect();
            for t in i.chunks(3) { let [a, b, c] = [t[0], t[1], t[2]].map(|k| Vec3::from_array(p[k])); assert!((b - a).cross(c - a).y > 0.0); }
        }
    }

    #[test]
    fn gripping_tyres_leave_nothing() { assert_eq!(skid(0.8, 5.0, 3000.0), 0.0); assert!(skid(2.0, 6.0, 3000.0) > 0.9); }
}
