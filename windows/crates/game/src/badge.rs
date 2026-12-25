//! The name of the vehicle at the bottom right, over the speed, for as long as the player sits in it.

use crate::car::{KINDS, Paused, Ride};
use crate::missions::hud::Show;
use crate::people::{Person, body, hero::Me};
use crate::ui::{Cover, Face, Mode, PILL, font, pill, short};
use crate::view::Bench;
use bevy::prelude::*;

#[derive(Component)]
struct Badge;

pub struct BadgePlugin;
impl Plugin for BadgePlugin {
    fn build(&self, app: &mut App) { app.add_systems(PostStartup, setup).add_systems(Update, step); }
}

fn setup(mut commands: Commands, face: Res<Face>) {
    commands.spawn((Badge, Visibility::Hidden, GlobalZIndex(5), Text::new(""), font(&face, 24.0), TextLayout::justify(Justify::Right),
        TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.7) }, BackgroundColor(PILL), Node { position_type: PositionType::Absolute, right: px(24), bottom: px(136), ..pill() }));
}

fn step(mode: Res<State<Mode>>, paused: Res<Paused>, cover: Res<Cover>, bench: Res<Bench>, show: Res<Show>, me: Option<Res<Me>>, people: Query<&Person>, rides: Query<&Ride>, mut badge: Single<(&mut Text, &mut Visibility), With<Badge>>) {
    let on = *mode.get() == Mode::Playing && !paused.0 && !cover.0 && !bench.on && show.talk.is_none();
    let ride = me.filter(|m| on && people.get(m.hero).is_ok_and(|p| p.body.mode == body::Mode::Seat)).and_then(|m| m.rides).and_then(|e| rides.get(e).ok());
    let (text, seen) = &mut *badge;
    let v = if ride.is_some() { Visibility::Visible } else { Visibility::Hidden };
    if **seen != v { **seen = v; }
    if let Some(r) = ride { let s = short(&KINDS[r.kind as usize].entry.name); if text.0 != s { text.0 = s; } }
}
