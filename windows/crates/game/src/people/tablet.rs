//! The tablet of a PPX officer, after `police/officer.js` of the browser game: under the arm while he walks, before the chest while he writes a fine on it.
//! `Tablet` moves the arms of whoever carries one; the systems below draw it, for officers of this game and of the others alike.

use super::looks::OFFICER;
use super::motion::{Pose, bone::*, lerp, ss};
use super::rig::{Rig, Shape};
use super::{People, Person};
use crate::look::{Solid, solid};
use crate::pak;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};

/// Pictures of the form, from empty to signed
const PAGES: usize = 13;

#[derive(Clone, Debug)]
pub struct Tablet { /// how far the fine is written, 0 to 1; None while he does not write
    pub write: Option<f32>, up: f32, clock: f32, /// where it is, in the person's own space; None while it is put away
    pub at: Option<(Vec3, Quat)>, flat: [Quat; 2] }

/// The turn that points the fingers along `f` with the palm towards `p`
fn frame(f: Vec3, p: Vec3) -> Quat { let x = f.normalize(); let y = (p - x * p.dot(x)).normalize(); Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))) }

impl Tablet {
    pub fn new(rig: &Rig) -> Tablet {
        let flat = [0, 1].map(|s| {
            let r = |b| rig.rest[side(b, s)];
            let (along, across) = (r(MIDDLE) - r(HAND), r(INDEX) - r(INDEX + 9));
            frame(along, along.cross(across) * if s == 0 { 1.0 } else { -1.0 }).inverse()
        });
        Tablet { write: None, up: 0.0, clock: 0.0, at: None, flat }
    }

    pub fn layer(&mut self, dt: f32, speed: f32, rig: &Rig, pose: &mut Pose, s: &mut Shape) {
        self.clock += dt;
        let c = self.clock;
        self.up += ((self.write.is_some() && speed < 0.6) as u8 as f32 - self.up).clamp(-dt * 2.2, dt * 1.7);
        let w = ss(0.0, 1.0, self.up);
        let face = Quat::from_rotation_y(PI) * Quat::from_rotation_x(-0.95); // the screen looks up at his eyes
        let curl = |pose: &mut Pose, hand: usize, by: f32, but: usize| { let k = if hand == 0 { 1.0 } else { -1.0 }; for f in [INDEX, MIDDLE, MIDDLE + 3, MIDDLE + 6] { if f != but { for i in 0..3 { pose.add(side(f + i, hand), Quat::from_rotation_z(-k * by)); } } } };
        if w > 0.001 { // now and then a look at the offender
            let glance = if c % 4.2 > 3.2 { ((c % 4.2 - 3.2) * PI).sin() } else { 0.0 };
            pose.add(NECK, Quat::from_rotation_x(0.2 * w));
            pose.add(HEAD, Quat::from_rotation_x((0.24 - 0.3 * glance) * w));
            rig.work_out(pose, s);
        }
        let chest = s.p[SPINE2];
        let at = Vec3::new(0.035, chest.y - 0.13 + (c * 1.7).sin() * 0.004, chest.z + 0.335);
        let hand = |s: usize| side(HAND, s);
        let arm = |s: usize| [UPPER_ARM, FOREARM, HAND].map(|b| side(b, s));
        if w > 0.001 { // the left hand under the lower corner, the right finger on the glass
            let n = face * Vec3::Z;
            rig.reach(arm(0), face * Vec3::new(-0.118, -0.1, -0.052) + at, Vec3::new(0.45, -0.85, -0.3), w, pose, s);
            let q = s.d[hand(0)].slerp(frame(face * Vec3::new(0.42, 0.9, 0.0), n) * self.flat[0], w);
            rig.set(hand(0), q, pose, s);
            rig.work_out(pose, s);
            let (row, tap) = ((c * 0.55) % 1.0, (c * 9.5).sin().max(0.0) * 0.014);
            let tip = face * Vec3::new(0.06 - 0.09 * ((c * 1.35) % 1.0), 0.03 - row * 0.065, 0.01 + tap) + at;
            rig.reach(arm(1), tip + Vec3::new(-0.085, 0.045, -0.125), Vec3::new(-0.6, -0.8, -0.25), w, pose, s);
            let q = s.d[hand(1)].slerp(frame(tip - s.p[hand(1)], Vec3::new(0.75, 0.0, 0.0) - n) * self.flat[1], w);
            rig.set(hand(1), q, pose, s);
            rig.work_out(pose, s);
            curl(pose, 1, 0.62 * w, INDEX);
        }
        curl(pose, 0, lerp(0.42, 0.12, w), usize::MAX);
        rig.work_out(pose, s);
        // in the hanging hand it lies along the leg, screen outwards
        let down = s.d[HAND] * Quat::from_rotation_y(FRAC_PI_2);
        let hangs = s.d[HAND] * Vec3::new(0.012, -0.1, 0.0) + s.p[MIDDLE];
        self.at = Some((hangs.lerp(at, w), down.slerp(face, w)));
    }
    fn page(&self) -> usize { (self.write.unwrap_or(0.0).clamp(0.0, 1.0) * (PAGES - 1) as f32).round() as usize }
}

/// What it is drawn with
#[derive(Resource)]
struct Things { case: Handle<Mesh>, black: Handle<Solid>, pages: Vec<Handle<Mesh>>, glass: Handle<Solid> }
/// The case and the screen that somebody carries, and the page that is shown
#[derive(Component)]
struct Carries { case: Entity, screen: Entity, page: usize }

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup.after(crate::look::setup)).add_systems(Update, draw.in_set(People::After).after(People::Move));
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut store: ResMut<Assets<Solid>>) {
    let mut case = Mesh::from(Cuboid::new(0.215, 0.148, 0.016));
    for (x, y) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] { case.merge(&Mesh::from(Cuboid::new(0.03, 0.03, 0.022)).translated_by(Vec3::new(x * 0.0985, y * 0.065, 0.0))).unwrap(); }
    let pages = (0..PAGES).map(|i| {
        let (u, v) = ((i % 4) as f32 / 4.0, (i / 4) as f32 / 4.0);
        // half a dot inside, so that the next page does not shine through at the edge
        let (a, b, c, d) = (u + 0.0006, v + 0.0008, u + 0.25 - 0.0006, v + 0.25 - 0.0008);
        meshes.add(Mesh::from(Rectangle::new(0.186, 0.122)).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[c, b], [a, b], [a, d], [c, d]]).translated_by(Vec3::Z * 0.0085))
    }).collect();
    let form = super::looks::picture(&pak::read("police/form.webp"), true);
    let form = images.add(form);
    commands.insert_resource(Things {
        case: meshes.add(case), black: store.add(solid(StandardMaterial { base_color: Color::srgb_u8(0x17, 0x19, 0x1d), perceptual_roughness: 0.6, ..default() })), pages,
        glass: store.add(solid(StandardMaterial { base_color: Color::srgb(0.25, 0.25, 0.25), base_color_texture: Some(form.clone()), emissive: LinearRgba::rgb(0.75, 0.75, 0.75), emissive_texture: Some(form), perceptual_roughness: 0.25, ..default() })),
    });
}

fn draw(mut commands: Commands, things: Res<Things>, mut people: Query<(Entity, &Person, Option<&mut Carries>)>, mut parts: Query<(&mut Transform, &mut Visibility), Without<Person>>, mut shapes: Query<&mut Mesh3d>) {
    for (e, p, has) in &mut people {
        if p.look != *OFFICER { continue; }
        let Some(mut has) = has else {
            let near = VisibilityRange::abrupt(0.0, 60.0);
            let case = commands.spawn((Mesh3d(things.case.clone()), MeshMaterial3d(things.black.clone()), Transform::IDENTITY, Visibility::Hidden, near.clone(), ChildOf(e))).id();
            let screen = commands.spawn((Mesh3d(things.pages[0].clone()), MeshMaterial3d(things.glass.clone()), Transform::IDENTITY, Visibility::Hidden, near, NotShadowCaster, ChildOf(e))).id();
            commands.entity(e).insert(Carries { case, screen, page: 0 });
            continue;
        };
        let Some(t) = &p.body.tablet else { continue };
        for part in [has.case, has.screen] {
            let Ok((mut to, mut seen)) = parts.get_mut(part) else { continue };
            let want = if t.at.is_some() { Visibility::Inherited } else { Visibility::Hidden };
            if *seen != want { *seen = want; }
            if let Some((p, q)) = t.at { *to = Transform::from_translation(p).with_rotation(q); }
        }
        let page = t.page();
        if has.page != page && let Ok(mut m) = shapes.get_mut(has.screen) { m.0 = things.pages[page].clone(); has.page = page; }
    }
}
