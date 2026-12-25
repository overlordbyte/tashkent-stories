//! What people say, as text above their heads: at most four at a time, only close by.

use super::Minds;
use crate::people::{Person, Ride, hero::Me};
use crate::ui::{Face, PANEL, font};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

/// Metres within which something can be heard
pub const FAR: f32 = 32.0;
const MOST: usize = 4;
const WIDE: f32 = 300.0;

/// `who`: a person, or the vehicle in which somebody sits
pub struct Bubble { pub who: Entity, text: &'static str, pub t: f32 }
impl Bubble { pub fn new(who: Entity, text: &'static str) -> Bubble { Bubble { who, text, t: 1.6 + text.chars().count() as f32 * 0.055 } } }

#[derive(Component)]
struct Slot(usize);
#[derive(Component)]
struct Words;

pub fn plugin(app: &mut App) { app.add_systems(Update, draw.after(crate::people::People::After)); }

fn draw(mut commands: Commands, time: Res<Time>, face: Option<Res<Face>>, me: Option<Res<Me>>, mut minds: ResMut<Minds>, camera: Query<(&Camera, &GlobalTransform), With<Camera3d>>, w: Query<&Window, With<PrimaryWindow>>, scale: Res<UiScale>, people: Query<&Person>, rides: Query<&Ride>,
    mut slots: Query<(&Slot, &mut Node, &mut Visibility, &mut BackgroundColor, &Children)>, mut words: Query<(&mut Text, &mut TextColor), With<Words>>) {
    let (Some(face), Ok((camera, eye)), Ok(w)) = (face, camera.single(), w.single()) else { return };
    let m = &mut *minds;
    m.ear = me.as_ref().and_then(|m| people.get(m.hero).ok()).map_or(eye.translation(), |p| p.body.place.as_vec3());
    if slots.is_empty() {
        for i in 0..MOST {
            commands.spawn((Slot(i), GlobalZIndex(3), Visibility::Hidden, BackgroundColor(PANEL), Node { position_type: PositionType::Absolute, width: px(WIDE), padding: UiRect::axes(px(10), px(6)), border_radius: BorderRadius::all(px(9)), justify_content: JustifyContent::Center, ..default() }))
                .with_child((Words, Text::new(""), font(&face, 15.0), TextLayout::justify(Justify::Center)));
        }
        return;
    }
    let dt = time.delta_secs();
    m.bubbles.retain_mut(|b| { b.t -= dt; b.t > 0.0 && me.is_some() });
    let place = |b: &Bubble| -> Option<(f32, Vec3, &'static str, f32)> {
        let at = if let Ok(p) = people.get(b.who) { let b = &p.body; b.chest().as_vec3() + Vec3::Y * if b.in_car() { 1.0 } else if b.lying().is_some() { 0.5 } else { 0.95 } } else { let r = rides.get(b.who).ok()?; r.vehicle.place.as_vec3() + Vec3::Y * (r.vehicle.size.z + 0.35) };
        let far = eye.translation().distance(at);
        let p = camera.world_to_ndc(eye, at).filter(|p| p.z > 0.0 && p.z < 1.0 && p.x.abs() < 1.05 && p.y.abs() < 1.1 && far < FAR * 1.4)?;
        Some((far, p, b.text, b.t))
    };
    let mut seen: Vec<_> = m.bubbles.iter().filter_map(place).collect();
    seen.sort_by(|a, b| a.0.total_cmp(&b.0));
    seen.truncate(MOST);
    for (slot, mut node, mut shown, mut back, children) in &mut slots {
        let Some(&(_, p, words_now, left)) = seen.get(slot.0) else { if *shown != Visibility::Hidden { *shown = Visibility::Hidden; } continue };
        *shown = Visibility::Inherited;
        let (width, height) = (w.width() / scale.0, w.height() / scale.0);
        node.left = px(((p.x * 0.5 + 0.5) * width - WIDE / 2.0).clamp(4.0, (width - WIDE - 4.0).max(4.0)));
        node.bottom = px((p.y * 0.5 + 0.5) * height);
        let k = (left / 0.35f32).min(1.0);
        back.0 = PANEL.with_alpha(PANEL.alpha() * 0.85 * k);
        if let Some(Ok((mut t, mut c))) = children.first().map(|c| words.get_mut(*c)) { if t.0 != words_now { t.0 = words_now.into(); } c.0 = Color::WHITE.with_alpha(k); }
    }
}
