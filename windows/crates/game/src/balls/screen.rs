//! What is written during a ball game: the card with the stakes and the result, the line above, the bar for power below.

use super::spots::Kind;
use crate::ui::{ACCENT, DIM, Face, PILL, SOFT, Touch, font, pill};
use bevy::prelude::*;

#[derive(Component)]
pub struct Root;
/// A button of the card
#[derive(Component)]
pub struct Knob(pub usize);
/// The part of the bar that is full
#[derive(Component)]
pub struct Fill;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ink { Title, Plain, Dim, Big, Good, Bad }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Card { pub lines: Vec<(Ink, String)>, pub knobs: Vec<(String, bool)>, pub at: usize }
/// Everything that is shown; drawn anew when something of it changes
#[derive(Clone, PartialEq, Debug)]
pub struct Paper { pub kind: Kind, pub card: Option<Card>, /// goals and misses so far
    pub dots: Vec<bool>, pub score: u32, pub clock: Option<u32>, pub small: String, pub say: Option<(String, String)>, /// from where the bar is coloured, to where; the place of the player at the hoop
    pub bar: Option<([f32; 2], Option<usize>)> }

const INK: Color = Color::srgb(0.078, 0.086, 0.11);
const LIGHT: Color = Color::srgb(0.953, 0.945, 0.918);
const ROW: Color = Color::srgba(1.0, 1.0, 1.0, 0.13);
const GREEN: Color = Color::srgb(0.65, 0.87, 0.58);
const PINK: Color = Color::srgb(1.0, 0.7, 0.65);
const DARK: Color = Color::srgba(0.02, 0.027, 0.047, 0.82);

pub fn draw(commands: &mut Commands, face: &Face, p: &Paper) {
    let put = |c: &mut ChildSpawnerCommands, t: &str, size: f32, ink: Color| { c.spawn((Text::new(t), font(face, size), TextColor(ink), TextLayout::justify(Justify::Center))); };
    let wide = || Node { position_type: PositionType::Absolute, left: px(0), right: px(0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() };
    commands.spawn((Root, GlobalZIndex(12), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() })).with_children(|c| {
        if p.card.is_none() || !p.dots.is_empty() || p.clock.is_some() {
            c.spawn(Node { top: px(20), ..wide() }).with_children(|c| {
                c.spawn((BackgroundColor(DARK), Node { column_gap: px(18), align_items: AlignItems::Center, padding: UiRect::axes(px(18), px(8)), border_radius: BorderRadius::all(px(4)), ..default() })).with_children(|c| {
                    if p.kind == Kind::Gate { c.spawn(Node { column_gap: px(7), ..default() }).with_children(|c| for i in 0..super::rules::SHOTS {
                        let (back, edge) = match p.dots.get(i) { Some(true) => (Color::srgb(0.56, 0.85, 0.48), Color::NONE), Some(false) => (Color::srgb(0.89, 0.38, 0.3), Color::NONE), None => (Color::NONE, Color::srgba(1.0, 1.0, 1.0, 0.55)) };
                        c.spawn((BackgroundColor(back), BorderColor::all(edge), Node { width: px(18), height: px(18), border: UiRect::all(px(2)), border_radius: BorderRadius::MAX, ..default() }));
                    }); }
                    put(c, &p.score.to_string(), 28.0, ACCENT);
                    if let Some(s) = p.clock { put(c, &format!("{}:{:02}", s / 60, s % 60), 28.0, if s <= 10 { PINK } else { Color::WHITE }); }
                    put(c, &p.small, 17.0, SOFT);
                });
            });
        }
        if let Some((a, b)) = &p.say {
            c.spawn(Node { top: percent(if p.kind == Kind::Gate { 20 } else { 45 }), ..wide() }).with_children(|c| { c.spawn((BackgroundColor(PILL), Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..pill() })).with_children(|c| { put(c, a, 38.0, Color::WHITE); if !b.is_empty() { put(c, b, 20.0, ACCENT); } }); });
        }
        if let Some(([from, to], at)) = p.bar {
            c.spawn(Node { bottom: px(34), row_gap: px(9), ..wide() }).with_children(|c| {
                if let Some(at) = at { c.spawn(Node { column_gap: px(6), ..default() }).with_children(|c| for (i, f) in super::rules::FROM.iter().enumerate() {
                    c.spawn((BackgroundColor(if i == at { ACCENT } else { DARK }), pill())).with_children(|c| put(c, &format!("{}. {}: {} ochko", i + 1, f.name, f.pay), 17.0, if i == at { INK } else { Color::WHITE }));
                }); }
                c.spawn((BackgroundColor(DARK), Node { width: px(460), height: px(22), border_radius: BorderRadius::all(px(3)), overflow: Overflow::clip(), ..default() })).with_children(|c| {
                    let part = |a: f32, b: f32| Node { position_type: PositionType::Absolute, left: percent(a * 100.0), width: percent((b - a) * 100.0), height: percent(100), ..default() };
                    c.spawn((Fill, BackgroundColor(ACCENT.with_alpha(0.9)), part(0.0, 0.0)));
                    c.spawn((BackgroundColor(if p.kind == Kind::Gate { Color::srgba(0.89, 0.38, 0.3, 0.62) } else { Color::srgba(0.56, 0.85, 0.48, 0.62) }), part(from, to)));
                });
                c.spawn((BackgroundColor(PILL), pill())).with_children(|c| put(c, if p.kind == Kind::Gate { "Sichqoncha: nishon   Bosib turish: kuch   Esc: ketish" } else { "Bosib turish: kuch   1 2 3: joy   Esc: ketish" }, 16.0, Color::WHITE));
            });
        }
        if let Some(k) = &p.card {
            c.spawn(Node { bottom: percent(9), ..wide() }).with_children(|c| {
                c.spawn((BackgroundColor(DARK), Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(6), width: px(560), padding: UiRect::axes(px(20), px(18)), border_radius: BorderRadius::all(px(4)), ..default() })).with_children(|c| {
                    for (ink, t) in &k.lines { let (size, colour) = match ink { Ink::Title => (29.0, ACCENT), Ink::Plain => (19.0, Color::WHITE), Ink::Dim => (17.0, DIM), Ink::Big => (44.0, Color::WHITE), Ink::Good => (21.0, GREEN), Ink::Bad => (21.0, PINK) }; put(c, t, size, colour); }
                    c.spawn(Node { column_gap: px(7), margin: UiRect::top(px(10)), ..default() }).with_children(|c| for (i, (t, on)) in k.knobs.iter().enumerate() {
                        let here = i == k.at && *on;
                        c.spawn((Knob(i), Touch::None, BackgroundColor(if here { LIGHT } else { ROW }), Node { min_height: px(44), padding: UiRect::axes(px(17), px(5)), align_items: AlignItems::Center, border_radius: BorderRadius::all(px(3)), ..default() }))
                            .with_children(|c| put(c, t, 19.0, if here { INK } else if *on { Color::WHITE } else { Color::srgba(1.0, 1.0, 1.0, 0.35) }));
                    });
                });
            });
        }
    });
}
