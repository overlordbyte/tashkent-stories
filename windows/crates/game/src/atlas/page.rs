//! What is written over the sheet of the big map: names, symbols, the legend, the clock and the keys. Everything is made once and only shown, moved and renamed later.

use super::icons::{ALL, Icon, part, sheet};
use super::names::{DISC, NAME, Put, Sight, Spot, short};
use super::data::Street;
use crate::missions::marks::colour;
use crate::ui::{ACCENT, DIM, Face, PANEL, font};
use bevy::prelude::*;
use bevy::ui::Val2;

/// How many names and symbols there can be at once
pub const WORDS: usize = 230;
const DISCS: usize = 160;
const KEYS: &str = "Sichqoncha yoki W A S D: surish     G‘ildirak: yaqinlashtirish     Chap tugma: nuqta qo‘yish va olish     Bo‘sh joy: o‘zimga     Tab: metro     M: yopish";

/// Texts that change
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Say { Clock, Street, Goal, Mark, Job, Over }
/// Here the mouse belongs to the page, not to the map
#[derive(Component)]
pub struct Panel;
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Knob { Metro, Close }
#[derive(Component)]
pub struct Row(Icon);
#[derive(Component)]
pub struct Bit;

#[derive(Resource)]
pub struct Page { root: Entity, words: Vec<(Entity, Entity)>, discs: Vec<(Entity, Entity)>, me: [Entity; 2], sheet: Handle<Image>, sharp: usize, seen: Vec<Icon>, used: [usize; 2] }

pub fn setup(mut commands: Commands, face: Res<Face>, mut images: ResMut<Assets<Image>>) {
    let picture = images.add(sheet(16));
    let shadow = TextShadow { offset: Vec2::splat(1.2), color: Color::srgba(0.02, 0.03, 0.04, 0.95) };
    let point = || Node { position_type: PositionType::Absolute, width: px(0), height: px(0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
    let image = |i: Icon, c: Color, size: f32| (ImageNode { color: c, image: picture.clone(), rect: Some(part(i, 16)), ..default() }, Node { width: px(size), height: px(size), flex_shrink: 0.0, ..default() });
    let disc = |size: f32| Node { width: px(size), height: px(size), flex_shrink: 0.0, align_items: AlignItems::Center, justify_content: JustifyContent::Center, border: UiRect::all(px(1.5)), border_radius: BorderRadius::MAX, ..default() };
    let edge = || BorderColor::all(Color::srgba(0.03, 0.04, 0.06, 0.85));
    let (mut words, mut discs, mut me) = (Vec::new(), Vec::new(), Vec::new());
    let root = commands.spawn((GlobalZIndex(8), Node { display: Display::None, position_type: PositionType::Absolute, width: percent(100), height: percent(100), overflow: Overflow::clip(), ..default() })).with_children(|p| {
        // everything on the map is measured from the middle of the screen
        p.spawn(Node { position_type: PositionType::Absolute, left: percent(50), top: percent(50), width: px(0), height: px(0), ..default() }).with_children(|p| {
            for _ in 0..WORDS {
                let mut text = Entity::PLACEHOLDER;
                let e = p.spawn((Bit, point(), UiTransform::default(), Visibility::Hidden)).with_children(|p| { text = p.spawn((Bit, Text::new(""), font(&face, NAME), TextLayout::no_wrap(), shadow, Node { flex_shrink: 0.0, ..default() })).id(); }).id();
                words.push((e, text));
            }
            for _ in 0..DISCS {
                let mut icon = Entity::PLACEHOLDER;
                let e = p.spawn((Bit, Node { position_type: PositionType::Absolute, left: px(-DISC), top: px(-DISC), ..disc(DISC * 2.0) }, UiTransform::default(), Visibility::Hidden, BackgroundColor(Color::WHITE), edge())).with_children(|p| { icon = p.spawn((Bit, image(Icon::Star, Color::WHITE, 15.0))).id(); }).id();
                discs.push((e, icon));
            }
            for (size, c) in [(34.0, Color::srgb(0.03, 0.04, 0.06)), (25.0, Color::WHITE)] { let (i, n) = image(Icon::Me, c, size); me.push(p.spawn((Bit, i, UiTransform::default(), Node { position_type: PositionType::Absolute, left: px(-size / 2.0), top: px(-size / 2.0), ..n })).id()); }
        });
        let panel = |n: Node| (Panel, BackgroundColor(PANEL.with_alpha(0.93)), Node { position_type: PositionType::Absolute, flex_direction: FlexDirection::Column, border_radius: BorderRadius::all(px(8)), ..n });
        p.spawn(panel(Node { left: px(28), top: px(24), width: px(330), padding: UiRect::axes(px(20), px(16)), row_gap: px(8), ..default() })).with_children(|p| {
            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Baseline, ..default() }).with_children(|p| { p.spawn((Text::new("Xarita"), font(&face, 32.0))); p.spawn((Say::Clock, Text::new(""), font(&face, 16.0))); });
            for (s, c) in [(Say::Street, Color::WHITE), (Say::Goal, colour(Icon::Goal.colour())), (Say::Job, colour(Icon::Job.colour())), (Say::Mark, Color::srgb(0.96, 0.5, 0.75))] { p.spawn((s, Text::new(""), font(&face, 16.0), TextColor(c), Node { display: Display::None, ..default() })); }
            p.spawn(Node { column_gap: px(8), margin: UiRect::top(px(4)), ..default() }).with_children(|p| for (k, t) in [(Knob::Metro, "Metro sxemasi (Tab)"), (Knob::Close, "Yopish (M)")] {
                p.spawn((k, BackgroundColor(OFF), Node { padding: UiRect::axes(px(12), px(8)), border_radius: BorderRadius::all(px(5)), ..default() })).with_children(|p| { p.spawn((Text::new(t), font(&face, 15.0))); });
            });
        });
        p.spawn(panel(Node { right: px(28), top: px(24), padding: UiRect::axes(px(16), px(12)), row_gap: px(5), ..default() })).with_children(|p| for i in ALL {
            p.spawn((Row(i), Node { align_items: AlignItems::Center, column_gap: px(10), ..default() })).with_children(|p| {
                let (back, fore) = if i == Icon::Me { (Color::NONE, Color::WHITE) } else { (colour(i.colour()), if i.dark() { DARK } else { Color::WHITE }) };
                p.spawn((disc(20.0), BackgroundColor(back))).with_children(|p| { p.spawn((Bit, image(i, fore, 14.0))); });
                p.spawn((Text::new(i.name()), font(&face, 14.0)));
            });
        });
        p.spawn(Node { position_type: PositionType::Absolute, width: percent(100), bottom: px(18), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(8), ..default() }).with_children(|p| {
            p.spawn((Say::Over, Text::new(""), font(&face, 19.0), TextColor(ACCENT), shadow));
            p.spawn((Panel, BackgroundColor(PANEL.with_alpha(0.93)), Node { padding: UiRect::axes(px(16), px(8)), border_radius: BorderRadius::all(px(6)), ..default() })).with_children(|p| { p.spawn((Text::new(KEYS), font(&face, 14.0), TextColor(DIM))); });
        });
    }).id();
    commands.insert_resource(Page { root, words, discs, me: [me[0], me[1]], sheet: picture, sharp: 16, seen: Vec::new(), used: [0; 2] });
}
const OFF: Color = Color::srgba(1.0, 1.0, 1.0, 0.1);
const DARK: Color = Color::srgb(0.09, 0.08, 0.06);

pub type Bits<'w, 's> = Query<'w, 's, (&'static mut UiTransform, &'static mut Visibility, Option<&'static mut BackgroundColor>), (With<Bit>, Without<Text>, Without<ImageNode>)>;
pub type Texts<'w, 's> = Query<'w, 's, (&'static mut Text, &'static mut TextFont, &'static mut TextColor), (With<Bit>, Without<ImageNode>)>;
pub type Images<'w, 's> = Query<'w, 's, (&'static mut ImageNode, &'static mut UiTransform), (With<Bit>, Without<Text>)>;

fn at(p: Vec2, k: f32) -> Val2 { let p = (p * k).round() / k; Val2::px(p.x, p.y) }

impl Page {
    pub fn open(&self, on: bool, nodes: &mut Query<&mut Node>) { if let Ok(mut n) = nodes.get_mut(self.root) { n.display = if on { Display::Flex } else { Display::None }; } }

    /// The symbols are drawn anew when the window has another size, so that they stay sharp
    pub fn sharpen(&mut self, k: f32, images: &mut Assets<Image>, all: &mut Images) {
        let n = (15.0 * k).round().clamp(12.0, 64.0) as usize;
        if n == self.sharp { return; }
        let old = std::mem::replace(&mut self.sharp, n);
        self.sheet = images.add(sheet(n));
        for (mut i, _) in all { i.image = self.sheet.clone(); if let Some(r) = &mut i.rect { let c = (r.min.x / old as f32).round() * n as f32; *r = Rect::new(c, 0.0, c + n as f32, n as f32); } }
    }

    /// Other names and symbols: `lay` puts them where they belong
    pub fn fill(&mut self, put: &Put, spots: &[Spot], streets: &[Street], bits: &mut Bits, texts: &mut Texts, images: &mut Images, rows: &mut Query<(&Row, &mut Node), Without<Say>>) {
        let words = put.streets.iter().map(|w| (short(&streets[w.street as usize].name), w.size, Color::srgb(0.93, 0.95, 0.97))).chain(put.spots.iter().filter(|s| s.1.is_some()).map(|s| (&spots[s.0].name[..], NAME, bright(spots[s.0].colour))));
        let mut n = 0;
        for ((e, t), (name, size, c)) in self.words.iter().zip(words) {
            if let Ok((mut text, mut f, mut tint)) = texts.get_mut(*t) { if text.0 != name { text.0 = name.into(); } if f.font_size != FontSize::Px(size) { f.font_size = FontSize::Px(size); } tint.set_if_neq(TextColor(c)); }
            if let Ok((_, mut v, _)) = bits.get_mut(*e) { v.set_if_neq(Visibility::Inherited); }
            n += 1;
        }
        let mut m = 0;
        // the most important ones come last and lie on top
        for ((e, i), (s, _)) in self.discs.iter().zip(put.spots.iter().rev()) {
            let s = &spots[*s];
            if let Ok((_, mut v, Some(mut back))) = bits.get_mut(*e) { v.set_if_neq(if s.icon == Icon::Me { Visibility::Hidden } else { Visibility::Inherited }); back.set_if_neq(BackgroundColor(colour(s.colour))); }
            if let Ok((mut img, _)) = images.get_mut(*i) { let (r, c) = (Some(part(s.icon, self.sharp)), if s.icon.dark() || light(s.colour) { DARK } else { Color::WHITE }); if img.rect != r { img.rect = r; } if img.color != c { img.color = c; } }
            m += 1;
        }
        for (e, _) in self.words.iter().take(self.used[0]).skip(n).chain(self.discs.iter().take(self.used[1]).skip(m)) { if let Ok((_, mut v, _)) = bits.get_mut(*e) { v.set_if_neq(Visibility::Hidden); } }
        self.used = [n, m];
        let seen: Vec<Icon> = ALL.into_iter().filter(|i| spots.iter().any(|s| s.icon == *i)).collect();
        if seen != self.seen { for (r, mut node) in rows { node.display = if seen.contains(&r.0) { Display::Flex } else { Display::None }; } self.seen = seen; }
    }

    pub fn lay(&self, v: &Sight, k: f32, put: &Put, spots: &[Spot], turn: f32, bits: &mut Bits, images: &mut Images) {
        let streets = put.streets.iter().map(|w| (v.on(w.at), w.turn));
        let names = put.spots.iter().filter_map(|(i, side)| side.map(|s| (v.on(spots[*i].at) + s, 0.0)));
        for ((e, _), (p, a)) in self.words.iter().zip(streets.chain(names)) { if let Ok((mut t, ..)) = bits.get_mut(*e) { t.set_if_neq(UiTransform { translation: at(p, k), rotation: Rot2::radians(a), ..default() }); } }
        for ((e, _), (i, _)) in self.discs.iter().zip(put.spots.iter().rev()) { if let Ok((mut t, ..)) = bits.get_mut(*e) { t.set_if_neq(UiTransform::from_translation(at(v.on(spots[*i].at), k))); } }
        if let Some(s) = spots.iter().find(|s| s.icon == Icon::Me) { for e in self.me { if let Ok((_, mut t)) = images.get_mut(e) { t.set_if_neq(UiTransform { translation: at(v.on(s.at), k), rotation: Rot2::radians(turn), ..default() }); } } }
    }
}

fn light(c: u32) -> bool { ((c >> 16) & 255) * 3 + ((c >> 8) & 255) * 6 + (c & 255) > 1700 }
/// The colour of a symbol, pale enough to be read on the dark map
fn bright(c: u32) -> Color { let c = colour(c).to_srgba(); Color::srgb(c.red * 0.45 + 0.55, c.green * 0.45 + 0.55, c.blue * 0.45 + 0.55) }

pub fn hover(k: &mut BackgroundColor, over: bool) { let c = BackgroundColor(if over { Color::srgba(1.0, 1.0, 1.0, 0.24) } else { OFF }); if *k != c { *k = c; } }
