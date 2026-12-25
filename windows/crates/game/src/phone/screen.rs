//! How the telephone looks: a case at the lower right with a cloth pattern behind the apps. It is built when it opens and rebuilt when its page changes; closed it costs nothing.

use super::{Apps, COLUMNS, Phone, Row, camera};
use crate::car::Paused;
use crate::day::Day;
use crate::missions::hud::Show;
use crate::people::hero::Me;
use crate::ui::{ACCENT, Cover, DIM, Face, Mode, PANEL, font};
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::collections::HashMap;

const SIZE: Vec2 = Vec2::new(308.0, 590.0);
const INK: Color = Color::srgb(0.95, 0.96, 0.97);

#[derive(Component, Clone, Copy, PartialEq)]
enum Bit { Case, Clock, Big, Sky, Body, List, Said, SaidText, Hint, Toast, ToastWho, ToastText }
/// A row or an app by its number
#[derive(Component)]
struct Choice(usize);
#[derive(Resource)]
struct Pictures(HashMap<&'static str, Handle<Image>>);

pub fn plugin(app: &mut App) { app.add_systems(Startup, setup.after(crate::ui::setup)).add_systems(Update, (draw, choose).chain().after(Apps).after(camera::Shot)); }

fn picture(w: usize, h: usize, at: impl Fn(Vec2) -> [f32; 4]) -> Image {
    let data = (0..w * h).flat_map(|i| at(Vec2::new((i % w) as f32 + 0.5, (i / w) as f32 + 0.5)).map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8)).collect();
    Image::new(Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}
/// White lines on nothing, from a drawing on a square of 34
fn icon(lines: &[&[[f32; 2]]], rounds: &[[f32; 3]]) -> Image {
    const N: usize = 96;
    picture(N, N, |p| {
        let p = p * 34.0 / N as f32;
        let line = lines.iter().flat_map(|l| l.windows(2)).map(|w| { let (a, b) = (Vec2::from(w[0]), Vec2::from(w[1])); let u = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0); p.distance(a + (b - a) * u) }).fold(99.0, f32::min);
        let d = rounds.iter().map(|r| (p.distance(Vec2::new(r[0], r[1])) - r[2]).abs()).fold(line, f32::min);
        [1.0, 1.0, 1.0, (1.15 - d) * N as f32 / 34.0 + 0.5]
    })
}
/// Atlas, the silk with flowing lozenges, very dark so that everything on it can be read
fn cloth() -> Image {
    picture(154, 295, |p| {
        let (x, y) = ((p.x / 154.0 * 3.0).fract() - 0.5, p.y / 295.0 * 5.0);
        let y = (y + if (p.x / 154.0 * 3.0) as u32 % 2 == 1 { 0.5 } else { 0.0 }).fract() - 0.5;
        // threads that were dyed before weaving: the edges run
        let run = ((p.x * 1.7).sin() + (p.x * 3.1).cos()) * 0.035;
        let d = x.abs() * 1.15 + (y + run).abs();
        let k = |lo: f32, hi: f32| ((d - lo) / 0.035).clamp(0.0, 1.0) * ((hi - d) / 0.035).clamp(0.0, 1.0);
        let base = Vec3::new(0.045, 0.085, 0.105);
        let c = base + (Vec3::new(0.09, 0.31, 0.31) - base) * k(0.36, 0.52) + (Vec3::new(0.36, 0.22, 0.09) - base) * k(0.2, 0.3) + (Vec3::new(0.34, 0.1, 0.1) - base) * k(-1.0, 0.1);
        // calm behind the words at the top and at the bottom
        let calm = (0.12 + ((p.y - 96.0) / 30.0).clamp(0.0, 0.5)) * ((285.0 - p.y) / 24.0).clamp(0.2, 1.0) * 1.5;
        let c = base.lerp(c, calm.min(1.0));
        [c.x, c.y, c.z, 1.0]
    })
}

fn setup(mut commands: Commands, face: Res<Face>, mut images: ResMut<Assets<Image>>) {
    let cloth = images.add(cloth());
    commands.spawn((Bit::Case, GlobalZIndex(8), BackgroundColor(Color::srgb(0.012, 0.014, 0.018)), BorderColor::all(Color::srgb(0.2, 0.22, 0.25)),
        Node { display: Display::None, position_type: PositionType::Absolute, right: px(36), bottom: px(-700), width: px(SIZE.x), height: px(SIZE.y), border: UiRect::all(px(2)), padding: UiRect::all(px(9)), border_radius: BorderRadius::all(px(38)), ..default() })).with_children(|p| {
        p.spawn((ImageNode::new(cloth), Node { width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, overflow: Overflow::clip(), border_radius: BorderRadius::all(px(29)), ..default() })).with_children(|p| {
            p.spawn(Node { height: px(34), flex_shrink: 0.0, padding: UiRect::axes(px(20), px(0)), align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|p| {
                p.spawn((Bit::Clock, Text::new(""), font(&face, 15.0)));
                p.spawn((Bit::Sky, Text::new(""), font(&face, 14.0), TextColor(DIM)));
            });
            p.spawn((Bit::Body, Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), flex_direction: FlexDirection::Column, ..default() }));
            p.spawn((Bit::Said, BackgroundColor(ACCENT), Node { display: Display::None, flex_shrink: 0.0, margin: UiRect::axes(px(10), px(6)), padding: UiRect::axes(px(14), px(10)), border_radius: BorderRadius::all(px(12)), ..default() })).with_children(|p| { p.spawn((Bit::SaidText, Text::new(""), font(&face, 15.5), TextColor(Color::srgb(0.07, 0.07, 0.08)))); });
            p.spawn(Node { height: px(30), flex_shrink: 0.0, align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() }).with_children(|p| { p.spawn((Bit::Hint, Text::new(""), font(&face, 12.5), TextColor(DIM))); });
        });
    });
    commands.spawn((Bit::Toast, GlobalZIndex(8), BackgroundColor(PANEL), Node { display: Display::None, position_type: PositionType::Absolute, right: px(36), bottom: px(150), width: px(340), flex_direction: FlexDirection::Column, row_gap: px(3), padding: UiRect::axes(px(18), px(12)), border: UiRect::left(px(4)), border_radius: BorderRadius::all(px(8)), ..default() }, BorderColor::all(ACCENT))).with_children(|p| {
        p.spawn((Bit::ToastWho, Text::new(""), font(&face, 15.0), TextColor(ACCENT)));
        p.spawn((Bit::ToastText, Text::new(""), font(&face, 16.0)));
        p.spawn((Text::new("T: telefon"), font(&face, 12.5), TextColor(DIM)));
    });
    commands.insert_resource(Pictures(default()));
}

fn write(t: &mut Text, s: &str) { if t.0 != s { t.0 = s.into(); } }

fn draw(mut commands: Commands, time: Res<Time<Real>>, mode: Res<State<Mode>>, (paused, cover, day, show, eye, chart): (Res<Paused>, Res<Cover>, Res<Day>, Res<Show>, Res<camera::Camera>, Res<crate::metro::Chart>), me: Option<Res<Me>>, face: Res<Face>, mut pics: ResMut<Pictures>, mut images: ResMut<Assets<Image>>, mut phone: ResMut<Phone>,
    mut nodes: Query<(Entity, &Bit, &mut Node, Option<&mut Text>)>, mut was: Local<(f32, String, Option<(Option<&'static str>, usize, Vec<(&'static str, usize)>)>, super::Page)>) {
    let (up, clock, shape, last) = &mut *was;
    let phone = &mut *phone;
    let out = phone.open && !eye.on;
    let before = *up;
    *up = (*up + if out { time.delta_secs().min(0.05) / 0.22 } else { -time.delta_secs().min(0.05) / 0.16 }).clamp(0.0, 1.0);
    let toast = phone.toast.as_ref().filter(|_| !phone.open && !paused.0 && !cover.0 && !eye.on && !chart.open && *mode.get() == Mode::Playing && show.talk.is_none() && show.big.is_none());
    if *up == 0.0 && before == 0.0 && toast.is_none() && clock.is_empty() { phone.fresh = false; return; }
    let shown = *up > 0.0 && !paused.0 && !cover.0;
    // in a car the speed is written below it
    let low = if me.is_some_and(|m| m.rides.is_some()) { 146.0 } else { 26.0 };
    let k = 1.0 - (1.0 - *up).powi(3);
    let bottom = px((low - (low + SIZE.y + 20.0) * (1.0 - k)).round());
    let now = day.clock();
    let sky = if day.rain > 0.3 { "Yomg‘ir" } else if day.light.night > 0.6 { "Ochiq tun" } else if day.wet > 0.4 { "Yomg‘irdan keyin" } else { "Quyoshli" };
    // built anew when another page is on; a page whose words changed too
    let key = (phone.app, phone.path.len(), if phone.app.is_none() { phone.badges.clone() } else { Vec::new() });
    let new = shown && (shape.as_ref() != Some(&key) || phone.app.is_some() && *last != phone.page);
    let mut hold = None;
    for (e, bit, mut node, text) in &mut nodes {
        let to = match bit { Bit::Case => shown, Bit::Toast => toast.is_some(), Bit::Said => phone.said.is_some(), _ => true };
        let d = if to { Display::Flex } else { Display::None };
        if node.display != d { node.display = d; }
        match bit {
            Bit::Case if shown && node.bottom != bottom => node.bottom = bottom,
            Bit::Body if new => hold = Some(e),
            _ => {}
        }
        let Some(mut t) = text else { continue };
        match bit {
            Bit::Clock | Bit::Big if shown => write(&mut t, &now), Bit::Sky if shown => write(&mut t, sky),
            Bit::SaidText => if let Some((s, _)) = &phone.said { write(&mut t, s) },
            Bit::Hint if shown => write(&mut t, if phone.app.is_some() { "Enter: tanlash    Backspace: orqaga" } else { "Strelkalar, Enter    T: yopish" }),
            Bit::ToastWho => if let Some((w, ..)) = toast { write(&mut t, w) }, Bit::ToastText => if let Some((_, s, _)) = toast { write(&mut t, s) },
            _ => {}
        }
    }
    *clock = if *up > 0.0 || toast.is_some() { now } else { String::new() };
    phone.fresh = false;
    if *up == 0.0 { *shape = None; if let Some((e, ..)) = nodes.iter().find(|n| *n.1 == Bit::Body) { commands.entity(e).despawn_related::<Children>(); } return; }
    let Some(body) = hold else { return };
    *shape = Some(key);
    *last = phone.page.clone();
    commands.entity(body).despawn_related::<Children>();
    commands.entity(body).with_children(|p| if phone.app.is_none() {
        p.spawn((Bit::Big, Text::new(day.clock()), font(&face, 54.0), TextLayout::justify(Justify::Center), Node { width: percent(100), margin: UiRect::top(px(14)), ..default() }));
        p.spawn((Text::new(match day.hour { h if h < 5.0 => "Yarim tun. Shahar ham uxlasin", h if h < 10.0 => "Xayrli tong, Toshkent", h if h < 17.0 => "Kun ishga yarasha", h if h < 21.0 => "Choy vaqti bo‘ldi", _ => "Kech bo‘ldi, uyga qo‘ng‘iroq qiling" }), font(&face, 14.0), TextColor(DIM), TextLayout::justify(Justify::Center), Node { width: percent(100), margin: UiRect::bottom(px(20)), ..default() }));
        for (r, line) in phone.apps.chunks(COLUMNS as usize).enumerate() {
            p.spawn(Node { justify_content: JustifyContent::Start, padding: UiRect::horizontal(px(10)), margin: UiRect::bottom(px(8)), ..default() }).with_children(|p| for (c, a) in line.iter().enumerate() {
                let image = pics.0.entry(a.id).or_insert_with(|| images.add(icon(a.lines, a.rounds))).clone();
                let n = phone.badges.iter().find(|b| b.0 == a.id).map_or(0, |b| b.1);
                p.spawn((Choice(r * COLUMNS as usize + c), BackgroundColor(Color::NONE), Node { width: px(88), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(5), padding: UiRect::axes(px(4), px(9)), border_radius: BorderRadius::all(px(16)), ..default() })).with_children(|p| {
                    p.spawn((BackgroundColor(crate::missions::marks::colour(a.colour)), Node { width: px(58), height: px(58), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border_radius: BorderRadius::all(px(16)), ..default() })).with_children(|p| {
                        p.spawn((ImageNode::new(image), Node { width: px(38), height: px(38), ..default() }));
                        if n > 0 { p.spawn((BackgroundColor(Color::srgb(0.86, 0.2, 0.17)), Node { position_type: PositionType::Absolute, right: px(-6), top: px(-6), min_width: px(22), height: px(22), padding: UiRect::horizontal(px(5)), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border_radius: BorderRadius::MAX, ..default() })).with_children(|p| { p.spawn((Text::new(n.to_string()), font(&face, 13.0))); }); }
                    });
                    p.spawn((Text::new(a.name), font(&face, 13.5), TextColor(INK)));
                });
            });
        }
    } else {
        let page = &phone.page;
        p.spawn(Node { flex_direction: FlexDirection::Column, flex_shrink: 0.0, row_gap: px(3), padding: UiRect { left: px(20), right: px(14), top: px(6), bottom: px(10) }, ..default() }).with_children(|p| {
            p.spawn((Text::new(page.title.clone()), font(&face, 24.0)));
            if !page.note.is_empty() { p.spawn((Text::new(page.note.clone()), font(&face, 14.0), TextColor(Color::srgb(0.72, 0.77, 0.8)))); }
        });
        p.spawn((Bit::List, Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), flex_direction: FlexDirection::Column, row_gap: px(6), padding: UiRect::axes(px(10), px(2)), overflow: Overflow::scroll_y(), ..default() })).with_children(|p| for (i, r) in page.rows.iter().enumerate() { row(p, &face, i, r); });
    });
}

fn row(p: &mut ChildSpawnerCommands, face: &Face, i: usize, r: &Row) {
    p.spawn((Choice(i), BackgroundColor(Color::NONE), Node { flex_direction: FlexDirection::Column, flex_shrink: 0.0, padding: UiRect::axes(px(12), px(9)), row_gap: px(3), border_radius: BorderRadius::all(px(12)), ..default() })).with_children(|p| {
        if let Some((h, wide)) = &r.picture { p.spawn((ImageNode::new(h.clone()), Node { width: px(244), height: px((244.0 / wide.max(0.2)).round()), border_radius: BorderRadius::all(px(8)), ..default() })); }
        p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, column_gap: px(8), ..default() }).with_children(|p| {
            p.spawn((Text::new(r.text.clone()), font(face, 16.0), TextColor(if r.off && r.small.is_empty() && r.right.is_empty() || !r.off { INK } else { Color::srgb(0.75, 0.78, 0.8) }), Node { flex_shrink: 1.0, ..default() }));
            let right = if r.more && r.right.is_empty() { ">".into() } else { r.right.clone() };
            if !right.is_empty() { p.spawn((Text::new(right), font(face, 14.0), TextColor(ACCENT), TextLayout::no_wrap(), Node { flex_shrink: 0.0, ..default() })); }
        });
        if !r.small.is_empty() { p.spawn((Text::new(r.small.clone()), font(face, 13.0), TextColor(Color::srgb(0.74, 0.79, 0.82)))); }
    });
}

/// The chosen row is lit, and the list moves so far that it can be seen
fn choose(phone: Res<Phone>, mut rows: Query<(&Choice, &mut BackgroundColor, &ComputedNode, &UiGlobalTransform)>, mut list: Query<(&Bit, &ComputedNode, &UiGlobalTransform, &mut ScrollPosition)>) {
    if !phone.open { return; }
    let home = phone.app.is_none();
    let mut at = None;
    for (c, mut b, node, place) in &mut rows {
        let to = if c.0 == phone.at { at = Some((place.translation.y, node.size.y)); if home { Color::srgba(1.0, 1.0, 1.0, 0.16) } else { Color::srgba(0.02, 0.36, 0.36, 0.95) } } else if home { Color::NONE } else { Color::srgba(0.0, 0.0, 0.0, 0.42) };
        if b.0 != to { b.0 = to; }
    }
    let (Some((y, h)), Some((_, node, place, mut scroll))) = (at, list.iter_mut().find(|l| *l.0 == Bit::List)) else { return };
    if h < 1.0 { return; }
    let half = (node.size.y - h).max(0.0) / 2.0;
    let over = y - place.translation.y;
    let by = if over > half { over - half } else if over < -half { over + half } else { 0.0 };
    if by.abs() > 0.5 { scroll.y = (scroll.y + by * node.inverse_scale_factor).max(0.0); }
}
