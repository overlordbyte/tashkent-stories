//! What a match writes on the screen: an invitation, short news, who is where, and the result.

use crate::missions::{hud::Show, marks::AMBER, marks::colour, save::som};
use crate::ui::{ACCENT, Cover, DIM, Edge, Face, LastInput, Mode, PANEL, PILL, Settings, font, keyed, pill};
use bevy::prelude::*;

#[derive(Clone, PartialEq, Default, Debug)]
pub struct Line { pub name: String, pub text: String, /// the player's own
    pub on: bool, pub pay: u32 }

#[derive(Resource, Default)]
pub struct Board { pub list: Vec<Line>, /// title, what is for sale, and which row is chosen
    pub shop: Option<(String, Vec<Line>)>, /// text, good or bad, how long still
    note: Option<(String, Option<bool>, f32)>, ask: Option<(String, String, u32)>, result: Option<(String, Vec<Line>, u32)>, pub(super) own_name: String }
impl Board {
    pub fn say(&mut self, t: impl Into<String>, good: Option<bool>) { self.note = Some((t.into(), good, 3.4)); }
    pub(super) fn step(&mut self, dt: f32) { if let Some(n) = &mut self.note { n.2 -= dt; if n.2 <= 0.0 { self.note = None; } } }
    pub(super) fn clear(&mut self) { self.list.clear(); self.shop = None; self.result = None; }
    pub(super) fn ask(&mut self, a: Option<(String, String, f64)>) { let a = a.map(|a| (a.0, a.1, a.2.max(0.0).ceil() as u32)); if self.ask != a { self.ask = a; } }
    pub(super) fn result(&mut self, title: &str, rows: Vec<Line>, left: f64) { let n = left.ceil() as u32; if self.result.as_ref().is_none_or(|r| r.2 != n || r.1 != rows) { self.result = Some((title.into(), rows, n)); } }
}

const ROWS: usize = 16;
#[derive(Component, Clone, Copy, PartialEq, Debug)]
enum Bit { Root, List, Row(usize), Name(usize), Text(usize), NoteBox, Note, Ask, AskText, AskMore, AskKeys, Result, Title, Left, Out(usize), OutName(usize), OutText(usize), OutPay(usize), Shop, ShopTitle, Good(usize), GoodName(usize), GoodPrice(usize) }
const GOODS: usize = 20;

pub fn plugin(app: &mut App) { app.init_resource::<Board>().add_systems(PostStartup, setup).add_systems(Update, (|s: Res<Settings>, mut b: ResMut<Board>| if b.own_name != s.name { b.own_name = s.name.clone(); }, draw.after(crate::people::People::After))); }

fn setup(mut commands: Commands, face: Res<Face>) {
    let hidden = || Node { display: Display::None, ..default() };
    let text = |b: Bit, size: f32| (b, Text::new(""), font(&face, size));
    let shadow = TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.7) };
    let row = || Node { width: percent(100), justify_content: JustifyContent::SpaceBetween, column_gap: px(18), padding: UiRect::axes(px(8), px(3)), border_radius: BorderRadius::all(px(4)), ..hidden() };
    commands.spawn((Bit::Root, Visibility::Hidden, GlobalZIndex(7), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() })).with_children(|p| {
        p.spawn((Bit::List, Edge::Right(24.0), BackgroundColor(PILL), Node { position_type: PositionType::Absolute, top: px(120), min_width: px(250), flex_direction: FlexDirection::Column, padding: UiRect::all(px(8)), border_radius: BorderRadius::all(px(8)), ..hidden() })).with_children(|p| {
            for i in 0..ROWS { p.spawn((Bit::Row(i), BackgroundColor(Color::NONE), row())).with_children(|p| { p.spawn(text(Bit::Name(i), 17.0)); p.spawn((text(Bit::Text(i), 17.0), TextColor(DIM))); }); }
        });
        let middle = |top: Val| Node { position_type: PositionType::Absolute, width: percent(100), top, justify_content: JustifyContent::Center, ..hidden() };
        p.spawn((Bit::NoteBox, middle(percent(22)))).with_children(|p| { p.spawn((BackgroundColor(PANEL), Node { max_width: percent(60), ..pill() })).with_children(|p| { p.spawn((text(Bit::Note, 24.0), shadow, TextLayout::justify(Justify::Center))); }); });
        p.spawn((Bit::Ask, middle(percent(30)))).with_children(|p| {
            p.spawn((BackgroundColor(PANEL), Node { max_width: px(620), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(8), padding: UiRect::axes(px(30), px(20)), border_radius: BorderRadius::all(px(12)), ..default() })).with_children(|p| {
                p.spawn((Text::new("Do‘stingiz o‘yinga chaqiryapti"), font(&face, 16.0), TextColor(ACCENT)));
                p.spawn((text(Bit::AskText, 22.0), TextLayout::justify(Justify::Center)));
                p.spawn((text(Bit::AskMore, 16.0), TextColor(DIM), TextLayout::justify(Justify::Center)));
                p.spawn((text(Bit::AskKeys, 18.0), TextColor(ACCENT)));
            });
        });
        p.spawn((Bit::Shop, BackgroundColor(PANEL), Node { position_type: PositionType::Absolute, left: percent(5), top: percent(9), min_width: px(360), flex_direction: FlexDirection::Column, padding: UiRect::all(px(16)), border_radius: BorderRadius::all(px(12)), ..hidden() })).with_children(|p| {
            p.spawn((text(Bit::ShopTitle, 20.0), TextColor(ACCENT), Node { margin: UiRect::bottom(px(8)), ..default() }));
            for i in 0..GOODS { p.spawn((Bit::Good(i), BackgroundColor(Color::NONE), Node { padding: UiRect::axes(px(8), px(2)), ..row() })).with_children(|p| { p.spawn(text(Bit::GoodName(i), 17.0)); p.spawn((text(Bit::GoodPrice(i), 17.0), TextColor(DIM))); }); }
        });
        p.spawn((Bit::Result, middle(percent(16)))).with_children(|p| {
            p.spawn((BackgroundColor(PANEL), Node { min_width: px(560), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(4), padding: UiRect::axes(px(34), px(24)), border_radius: BorderRadius::all(px(12)), ..default() })).with_children(|p| {
                p.spawn((text(Bit::Title, 36.0), Node { margin: UiRect::bottom(px(12)), ..default() }));
                for i in 0..ROWS { p.spawn((Bit::Out(i), BackgroundColor(Color::NONE), row())).with_children(|p| {
                    p.spawn((text(Bit::OutName(i), 20.0), Node { width: px(220), ..default() }));
                    p.spawn((text(Bit::OutText(i), 20.0), TextColor(DIM), Node { flex_grow: 1.0, ..default() }));
                    p.spawn((text(Bit::OutPay(i), 20.0), TextColor(colour(AMBER))));
                }); }
                p.spawn((text(Bit::Left, 15.0), TextColor(DIM), Node { margin: UiRect::top(px(12)), ..default() }));
            });
        });
    });
}

fn draw(b: Res<Board>, mode: Res<State<Mode>>, (paused, cover, bench, show, device): (Res<crate::car::Paused>, Res<Cover>, Res<crate::view::Bench>, Res<Show>, Res<LastInput>), mut all: Query<(&Bit, &mut Node, &mut Visibility, Option<&mut Text>, Option<&mut BackgroundColor>, Option<&mut TextColor>)>) {
    let on = *mode.get() == Mode::Playing && !paused.0 && !cover.0 && !bench.on && show.talk.is_none();
    let rows = b.result.as_ref().map_or(&[][..], |r| &r.1);
    let goods = b.shop.as_ref().map_or(&[][..], |s| &s.1);
    for (bit, mut node, mut seen, text, back, ink) in &mut all {
        let shown = match *bit {
            Bit::Root => { seen.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden }); continue }
            Bit::List => !b.list.is_empty() && b.result.is_none(), Bit::Row(i) => i < b.list.len(), Bit::NoteBox => b.note.is_some() && b.result.is_none(), Bit::Ask => b.ask.is_some(), Bit::Result => b.result.is_some(), Bit::Out(i) => i < rows.len(), Bit::Shop => b.shop.is_some() && b.result.is_none(), Bit::Good(i) => i < goods.len(), _ => true,
        };
        let d = if shown { Display::Flex } else { Display::None };
        if node.display != d { node.display = d; }
        if !shown { continue; }
        let words = match *bit {
            Bit::Name(i) => b.list.get(i).map(|l| l.name.clone()), Bit::Text(i) => b.list.get(i).map(|l| l.text.clone()), Bit::Note => b.note.as_ref().map(|n| keyed(&n.0, *device)),
            Bit::AskText => b.ask.as_ref().map(|a| a.0.clone()), Bit::AskMore => b.ask.as_ref().map(|a| a.1.clone()), Bit::AskKeys => b.ask.as_ref().map(|a| keyed(&format!("E: qo‘shilish      X: rad etish      {}", a.2), *device)),
            Bit::Title => b.result.as_ref().map(|r| r.0.clone()), Bit::Left => b.result.as_ref().map(|r| format!("{} soniyadan keyin shaharga qaytasiz", r.2)),
            Bit::OutName(i) => rows.get(i).map(|l| l.name.clone()), Bit::OutText(i) => rows.get(i).map(|l| l.text.clone()), Bit::OutPay(i) => rows.get(i).map(|l| if l.pay > 0 { format!("+{}", som(l.pay as u64)) } else { String::new() }),
            Bit::ShopTitle => b.shop.as_ref().map(|s| keyed(&s.0, *device)), Bit::GoodName(i) => goods.get(i).map(|l| l.name.clone()), Bit::GoodPrice(i) => goods.get(i).map(|l| l.text.clone()),
            _ => None,
        };
        if let (Some(w), Some(mut t)) = (words, text) && t.0 != w { t.0 = w; }
        let own = match *bit { Bit::Row(i) => b.list.get(i).is_some_and(|l| l.on), Bit::Out(i) => rows.get(i).is_some_and(|l| l.on), Bit::Good(i) => goods.get(i).is_some_and(|l| l.on), _ => false };
        if let (Bit::Row(_) | Bit::Out(_) | Bit::Good(_), Some(mut k)) = (*bit, back) { k.set_if_neq(BackgroundColor(if own { Color::srgba(0.96, 0.72, 0.24, 0.28) } else { Color::NONE })); }
        if let (Bit::Note, Some(mut k), Some(n)) = (*bit, ink, &b.note) { k.set_if_neq(TextColor(match n.1 { None => Color::WHITE, Some(true) => Color::srgb(0.6, 0.92, 0.55), Some(false) => Color::srgb(1.0, 0.5, 0.42) })); }
    }
}
