//! What fighting puts on the screen: crosshair, hit mark, weapon and rounds, the scope, a blinding flash and smoke before the eyes.

use super::{Fight, Fighter, control::Hand, kinds::{ARMS, FISTS, arm}};
use crate::car::Paused;
use crate::people::{Person, body::Mode, hero::Me};
use crate::ui::{ACCENT, Edge, Face, Mode as Screen, PILL, SOFT, font, pill};
use crate::view::Bench;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

#[derive(Component, Clone, Copy, PartialEq)]
enum Bit { Root, Cross, /// one of the four lines: left, right, up, down
    Line(u8), Dot, Mark, Name, Rounds, Spare, Ammo, List, Slot(u8), SlotText(u8), Scope, White, Haze, Corner, /// behind the name and the rounds
    Case }

pub fn plugin(app: &mut App) {
    // the letters are made ready by the menus at the same moment
    app.add_systems(PostStartup, setup).add_systems(Update, draw.after(Fight));
}

fn picture(size: usize, pixel: impl Fn(f32, f32) -> [u8; 4]) -> Image {
    let half = size as f32 / 2.0;
    let data = (0..size * size).flat_map(|i| pixel(((i % size) as f32 + 0.5 - half) / half, ((i / size) as f32 + 0.5 - half) / half)).collect();
    Image::new(Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}
/// Black around a round glass, two thin lines with thick ends; -1 to 1
fn glass(x: f32, y: f32) -> [u8; 4] {
    let r = x.hypot(y) / 0.86; // the glass is 86 % of the height
    let edge = if r >= 1.0 { 1.0 } else if r > 0.97 { 0.55 + (r - 0.97) / 0.03 * 0.45 } else if r > 0.86 { (r - 0.86) / 0.11 * 0.55 } else { 0.0 };
    let soft = |d: f32, w: f32| ((w - d) * 700.0 + 0.5).clamp(0.0, 1.0);
    let thick = |a: f32, b: f32| if (0.44..1.0).contains(&(a.abs() / 0.86)) { soft(b.abs(), 0.0058) } else { 0.0 };
    let line = soft(x.abs(), 0.0014).max(soft(y.abs(), 0.0014)).max(thick(x, y)).max(if y > 0.0 { thick(y, x) } else { 0.0 });
    [4, 5, 6, (edge.max(line * 0.95) * 255.0) as u8]
}
fn cross(x: f32, y: f32) -> [u8; 4] {
    let (d, r) = ((x.abs() - y.abs()).abs(), x.abs().max(y.abs()));
    let a = ((0.14 - d) * 16.0).clamp(0.0, 1.0) * ((r - 0.3) * 16.0).clamp(0.0, 1.0) * ((0.96 - r) * 16.0).clamp(0.0, 1.0);
    [255, 255, 255, (a * 255.0) as u8]
}

fn name(id: u8) -> String { arm(id).name.replace(['ʻ', 'ʼ'], "‘") }

fn setup(mut commands: Commands, face: Res<Face>, mut images: ResMut<Assets<Image>>) {
    let shadow = TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.75) };
    let all = || Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() };
    let (scope, mark) = (images.add(picture(1536, glass)), images.add(picture(64, cross)));
    commands.spawn((Bit::Root, Visibility::Hidden, GlobalZIndex(3), all())).with_children(|p| {
        p.spawn((Bit::Haze, Visibility::Hidden, BackgroundColor(Color::NONE), all()));
        p.spawn((Bit::Scope, Visibility::Hidden, all())).with_children(|p| {
            let side = || (Node { flex_grow: 1.0, height: percent(100), ..default() }, BackgroundColor(Color::srgb_u8(4, 5, 6)));
            p.spawn(side());
            p.spawn((ImageNode::new(scope), Node { height: percent(100), aspect_ratio: Some(1.0), flex_shrink: 0.0, ..default() }));
            p.spawn(side());
        });
        p.spawn((Bit::Cross, Visibility::Hidden, Node { position_type: PositionType::Absolute, left: percent(50), top: percent(50), width: px(0), height: px(0), ..default() })).with_children(|p| {
            for i in 0..4 { let along = i < 2; p.spawn((Bit::Line(i), BackgroundColor(Color::WHITE), BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.5), px(0), px(0), px(1), px(1)), Node { position_type: PositionType::Absolute, width: px(if along { 9 } else { 2 }), height: px(if along { 2 } else { 9 }), left: px(-1), top: px(-1), ..default() })); }
            p.spawn((Bit::Dot, BackgroundColor(Color::WHITE), Node { position_type: PositionType::Absolute, width: px(2), height: px(2), left: px(-1), top: px(-1), ..default() }));
        });
        p.spawn(Node { position_type: PositionType::Absolute, left: percent(50), top: percent(50), width: px(0), height: px(0), ..default() }).with_children(|p| { p.spawn((Bit::Mark, Visibility::Hidden, ImageNode::new(mark), Node { position_type: PositionType::Absolute, width: px(26), height: px(26), left: px(-13), top: px(-13), ..default() })); });
        p.spawn((Bit::Corner, Edge::Right(24.0), Node { position_type: PositionType::Absolute, bottom: px(24), flex_direction: FlexDirection::Column, align_items: AlignItems::End, row_gap: px(4), ..default() })).with_children(|p| {
            p.spawn((Bit::List, Visibility::Hidden, Node { flex_direction: FlexDirection::Column, align_items: AlignItems::End, row_gap: px(4), margin: UiRect::bottom(px(12)), ..default() })).with_children(|p| for n in 1..=6 {
                p.spawn((Bit::Slot(n), BackgroundColor(Color::srgba(0.03, 0.045, 0.07, 0.72)), Node { padding: UiRect::axes(px(11), px(6)), border_radius: BorderRadius::all(px(3)), ..default() })).with_children(|p| { p.spawn((Bit::SlotText(n), Text::new(""), font(&face, 15.0))); });
            });
            p.spawn((Bit::Case, Visibility::Hidden, BackgroundColor(PILL), Node { flex_direction: FlexDirection::Column, align_items: AlignItems::End, ..pill() })).with_children(|p| {
                p.spawn((Bit::Name, Text::new(""), font(&face, 17.0), shadow));
                p.spawn((Bit::Ammo, Node { align_items: AlignItems::Baseline, column_gap: px(7), ..default() })).with_children(|p| {
                    p.spawn((Bit::Rounds, Text::new(""), font(&face, 38.0), shadow));
                    p.spawn((Bit::Spare, Text::new(""), font(&face, 20.0), TextColor(SOFT), shadow));
                });
            });
        });
        p.spawn((Bit::White, Visibility::Hidden, BackgroundColor(Color::NONE), all()));
    });
}

fn draw(hand: Res<Hand>, screen: Res<State<Screen>>, (paused, cover): (Res<Paused>, Res<crate::ui::Cover>), bench: Res<Bench>, me: Option<Res<Me>>, people: Query<(&Person, &Fighter)>, mut all: Query<(&Bit, &mut Visibility, Option<&mut Node>, Option<&mut BackgroundColor>, Option<&mut Text>, Option<&mut TextColor>, Option<&mut ImageNode>)>) {
    let on = *screen.get() == Screen::Playing && !paused.0 && !cover.0 && !bench.on;
    let Some((p, f)) = me.and_then(|m| people.get(m.hero).ok()) else {
        for (b, mut v, ..) in &mut all { if *b == Bit::Root && *v != Visibility::Hidden { *v = Visibility::Hidden; } }
        return;
    };
    let w = f.arm();
    let gun = hand.armed && !w.melee() && p.body.alive;
    let hot = p.body.hold.as_ref().is_some_and(|h| h.hot > 0.0);
    let wide = 4.0 + (w.spread + w.hip + f.bloom + (p.body.speed * 0.006).min(0.03)) * 620.0;
    let red = Color::srgb_u8(255, 90, 71);
    let l = f.left();
    for (b, mut seen, node, back, text, colour, image) in &mut all {
        let mut show = |on: bool| { let v = if on { Visibility::Inherited } else { Visibility::Hidden }; if *seen != v { *seen = v; } };
        let say = |s: String| if let Some(mut t) = text { if t.0 != s { t.0 = s; } };
        let paint = |c: Color, back: Option<Mut<BackgroundColor>>| if let Some(mut b) = back { if b.0 != c { b.0 = c; } };
        match *b {
            Bit::Root => { let v = if on { Visibility::Inherited } else { Visibility::Hidden }; if *seen != v { *seen = v; } }
            Bit::Cross => show(gun && hand.lens.is_none() && (hand.zoom > 0.4 || hot)),
            Bit::Line(i) => {
                paint(if hand.foe { red } else { Color::WHITE }, back);
                if let Some(mut n) = node { let to = px(match i { 0 | 2 => -wide - 9.0, _ => wide }); if i < 2 { if n.left != to { n.left = to; } } else if n.top != to { n.top = to; } }
            }
            Bit::Dot => paint(if hand.foe { red } else { Color::WHITE }, back),
            Bit::Mark => { show(hand.mark.0 > 0.0); if hand.mark.0 > 0.0 && let Some(mut i) = image { i.color = if hand.mark.1 { red } else { Color::WHITE }.with_alpha((hand.mark.0 * 7.0).min(1.0)); } }
            Bit::Name => say(if !hand.armed || !p.body.alive { String::new() } else if f.loading() { "O‘qlanmoqda".into() } else { name(f.id) }),
            Bit::Case => show(hand.armed && p.body.alive),
            Bit::Ammo => if let Some(mut n) = node { let d = if gun { Display::Flex } else { Display::None }; if n.display != d { n.display = d; } },
            Bit::Rounds => { say(l.mag.to_string()); let c = if l.mag * 4 <= w.mag { Color::srgb_u8(255, 141, 125) } else { Color::WHITE }; if let Some(mut t) = colour && t.0 != c { t.0 = c; } }
            Bit::Spare => say(if w.throws.is_some() { String::new() } else { format!("/ {}", l.spare) }),
            Bit::List => show(hand.list > 0.0 && p.body.alive),
            Bit::Slot(n) => paint(if hand.armed && w.slot == n { ACCENT } else { Color::srgba(0.03, 0.045, 0.07, 0.72) }, back),
            Bit::SlotText(n) => {
                let k = hand.next_in(f, n).unwrap_or(FISTS);
                let kin: Vec<u8> = (0..ARMS.len() as u8).filter(|i| arm(*i).slot == n && f.bag[*i as usize].is_some()).collect();
                say(if kin.is_empty() { n.to_string() } else if kin.len() > 1 { format!("{n}  {}  {}/{}", name(k), kin.iter().position(|i| *i == k).unwrap_or(0) + 1, kin.len()) } else { format!("{n}  {}", name(k)) });
                let c = if hand.armed && w.slot == n { Color::BLACK } else { Color::WHITE };
                if let Some(mut t) = colour && t.0 != c { t.0 = c; }
            }
            Bit::Scope => show(hand.lens.is_some()),
            Bit::White => { show(hand.dazzle > 0.0); paint(Color::srgba(1.0, 1.0, 1.0, (hand.dazzle * 1.7).min(1.0)), back); }
            Bit::Haze => { show(hand.haze > 0.0); paint(Color::srgb_u8(169, 173, 175).with_alpha(hand.haze * 0.93), back); }
            // in a car the name and the speed stand in this corner
            Bit::Corner => if let Some(mut n) = node { let to = px(if p.body.mode == Mode::Seat { 178 } else { 24 }); if n.bottom != to { n.bottom = to; } },
        }
    }
}
