//! The case and the stretcher of the crew, drawn for the medics of this game and of the others alike.

use super::*;
use crate::look::Solid;
use crate::people::looks::thing;
use bevy::camera::visibility::VisibilityRange;

#[derive(Resource)]
struct Things { case: (Handle<Mesh>, Handle<Solid>), bed: (Handle<Mesh>, Handle<Solid>) }
#[derive(Component)]
struct Carries { case: Entity, bed: Entity }

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup.after(crate::look::setup)).add_systems(Update, draw.in_set(People::After).after(People::Move));
}
fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut store: ResMut<Assets<Solid>>) {
    let mut get = |n: &str| thing(n, &mut meshes, &mut images, &mut store);
    let (case, bed) = (get("medics/case.gear"), get("medics/stretcher.gear"));
    commands.insert_resource(Things { case, bed });
}
fn draw(mut commands: Commands, things: Res<Things>, people: Query<(Entity, &Person, Option<&Carries>)>, mut parts: Query<(&mut Transform, &mut Visibility), Without<Person>>) {
    for (e, p, has) in &people {
        if !medic(p.look) { continue; }
        let Some(has) = has else {
            let mut put = |t: &(Handle<Mesh>, Handle<Solid>)| commands.spawn((Mesh3d(t.0.clone()), MeshMaterial3d(t.1.clone()), Transform::IDENTITY, Visibility::Hidden, VisibilityRange::abrupt(0.0, 90.0), ChildOf(e))).id();
            let new = Carries { case: put(&things.case), bed: put(&things.bed) };
            commands.entity(e).insert(new);
            continue;
        };
        let Some(c) = &p.body.care else { continue };
        let out = !p.body.in_car() && p.body.alive;
        for (part, on, at) in [(has.case, c.case && out, c.at), (has.bed, c.rolls() && out, Vec3::Z * REACH)] {
            let Ok((mut to, mut seen)) = parts.get_mut(part) else { continue };
            let want = if on { Visibility::Inherited } else { Visibility::Hidden };
            if *seen != want { *seen = want; }
            if on && to.translation != at { to.translation = at; }
        }
    }
}
