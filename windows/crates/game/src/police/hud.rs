//! Stars, messages of the police and the panel after an arrest.

use super::Police;
use crate::car::Paused;
use crate::ui::{Cover, Face, Mode, PILL, font};
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

#[derive(Component)]
enum Part { Root, Star(u8), Under, Say, Dark, Title, Note }

pub fn plugin(app: &mut App) { app.add_systems(Startup, setup.after(crate::ui::setup)).add_systems(Update, show.after(crate::people::People::After)); }

/// A star with a light edge, so that it can be read on any ground. White; the colour comes from the node
fn star() -> Image {
    const N: u32 = 64;
    let corner = |i: usize| { let (a, r) = (i as f32 * std::f32::consts::PI / 5.0, if i.is_multiple_of(2) { 30.0 } else { 13.0 }); Vec2::new(32.0 + a.sin() * r, 34.0 - a.cos() * r) };
    // metres, so to say, to the nearest edge; positive inside
    let depth = |p: Vec2| {
        let (mut near, mut inside) = (f32::MAX, false);
        for i in 0..10 {
            let (a, b) = (corner(i), corner((i + 1) % 10));
            let k = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            near = near.min(p.distance(a.lerp(b, k)));
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x { inside = !inside; }
        }
        if inside { near } else { -near }
    };
    let data = (0..N * N).flat_map(|i| { let d = depth(Vec2::new((i % N) as f32 + 0.5, (i / N) as f32 + 0.5)); [255, 255, 255, ((d + 1.0).clamp(0.0, 1.0) * 255.0) as u8] }).collect();
    Image::new(Extent3d { width: N, height: N, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

fn setup(mut commands: Commands, face: Res<Face>, mut images: ResMut<Assets<Image>>) {
    let shadow = TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.04, 0.12, 0.85) };
    let star = images.add(star());
    // under the money; the middle belongs to the missions and the metro
    let right = |top: f32| Node { position_type: PositionType::Absolute, right: px(36), top: px(top), max_width: px(430), padding: UiRect::axes(px(8), px(3)), border_radius: BorderRadius::all(px(6)), justify_content: JustifyContent::End, column_gap: px(3), ..default() };
    let wide = |top: Val| Node { position_type: PositionType::Absolute, width: percent(100), top, justify_content: JustifyContent::Center, column_gap: px(5), ..default() };
    let end = TextLayout::justify(Justify::End);
    let middle = TextLayout::justify(Justify::Center);
    commands.spawn((Part::Dark, Visibility::Hidden, GlobalZIndex(4), BackgroundColor(Color::NONE), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }));
    commands.spawn((Part::Root, Visibility::Hidden, GlobalZIndex(6), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() })).with_children(|p| {
        p.spawn((right(80.0), Part::Star(0), Visibility::Hidden, BackgroundColor(PILL))).with_children(|p| for i in 0..5 {
            // a dark copy a little larger lies underneath
            p.spawn((Part::Star(i), Visibility::Hidden, ImageNode::new(star.clone()).with_color(Color::srgba(0.04, 0.08, 0.18, 0.6)), Node { width: px(34), height: px(34), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() })).with_children(|p| {
                p.spawn((Part::Star(i + 10), Visibility::Inherited, ImageNode::new(star.clone()), Node { width: px(26), height: px(26), ..default() }));
            });
        });
        p.spawn((Part::Under, Text::new(""), font(&face, 16.0), shadow, end, BackgroundColor(PILL), right(124.0)));
        p.spawn((Part::Say, Text::new(""), font(&face, 18.0), shadow, end, BackgroundColor(PILL), right(156.0)));
        p.spawn((Part::Title, Text::new(""), font(&face, 64.0), shadow, middle, wide(percent(36))));
        p.spawn((Part::Note, Text::new(""), font(&face, 22.0), shadow, middle, wide(percent(52))));
    });
}

fn show(time: Res<Time<Real>>, mode: Res<State<Mode>>, (paused, cover): (Res<Paused>, Res<Cover>), police: Res<Police>, mut parts: Query<(&Part, &mut Visibility, Option<&mut Text>, Option<&mut ImageNode>, Option<&mut BackgroundColor>, &mut Node)>) {
    let on = *mode.get() == Mode::Playing && !paused.0 && !cover.0;
    let own = police.stars;
    let (stars, lost) = if own > 0 { (own, police.searching()) } else { (police.driver, false) };
    let blink = lost && time.elapsed_secs() % 0.7 > 0.35;
    let bust = police.bust.as_ref();
    let seen = |yes: bool, v: &mut Mut<Visibility>| { let to = if yes { Visibility::Inherited } else { Visibility::Hidden }; if **v != to { **v = to; } };
    let set = |s: &str, t: Option<Mut<Text>>| if let Some(mut t) = t && t.0 != s { t.0 = s.into(); };
    for (part, mut v, text, image, mut ground, mut node) in &mut parts {
        if let (Part::Under | Part::Say, Some(t), Some(g)) = (part, &text, &mut ground) { let to = if t.0.is_empty() { Color::NONE } else { PILL }; if g.0 != to { g.0 = to; } }
        match part {
            Part::Root => seen(on, &mut v),
            Part::Dark => {
                seen(on && bust.is_some(), &mut v);
                if let (Some(b), Some(mut g)) = (bust, ground) { let to = if b.t > 4.2 { ((b.t - 4.2) / 0.5).min(1.0) * 0.5 + 0.5 } else { (b.t / 0.6).min(1.0) * 0.5 }; g.0 = Color::srgba(0.035, 0.07, 0.17, if b.t > 5.6 { 1.0 - (b.t - 5.6) / 0.6 } else { to }); }
            }
            Part::Star(i) => {
                let (i, inner) = (i % 10, *i >= 10);
                seen(stars > 0 && bust.is_none(), &mut v);
                if !inner { continue; }
                let Some(mut c) = image else { continue };
                let to = if i < stars && !blink { Color::srgb_u8(0xf5, 0xb8, 0x3d) } else { Color::srgba(0.75, 0.8, 0.9, 0.35) };
                if c.color != to { c.color = to; }
                let w = px(26.0 * (1.0 + police.pop * if i < stars { 1.0 } else { 0.0 }));
                if node.width != w { (node.width, node.height) = (w, w); }
            }
            Part::Under => { let s = if stars == 0 || bust.is_some() { String::new() } else if lost { "Politsiya sizni qidiryapti".into() } else { format!("Qidiruv darajasi: {stars}") }; set(&s, text); }
            Part::Say => set(if police.text.1 > 0.0 && bust.is_none() { &police.text.0 } else { "" }, text),
            Part::Title => set(if bust.is_some_and(|b| b.t < 5.0) { "Qo‘lga tushdingiz" } else { "" }, text),
            Part::Note => set(bust.filter(|b| b.t < 5.0).map_or("", |b| &b.note), text),
        }
    }
}
