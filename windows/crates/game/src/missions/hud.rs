//! What the missions write on the screen: money, goal, clock, where to turn, talks, and the panel at the end.

use super::marks::{AMBER, colour};
use super::save::som;
use crate::car::Paused;
use crate::ui::{ACCENT, DIM, Edge, Face, LastInput, Mode, PANEL, PILL, Top, font, keyed, pill};
use bevy::asset::RenderAssetUsages;
use bevy::image::Image;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

pub struct Guide { /// left, right, back, on, end
    pub arrow: usize, pub far: String, pub text: String }
pub struct Bar { pub label: String, pub value: f32, pub colour: u32 }
#[derive(Clone, PartialEq)]
pub struct Big { pub bad: bool, pub title: String, pub text: String, pub pay: String, pub keys: String }

/// Everything that is to be seen now
#[derive(Resource, Default)]
pub struct Show {
    pub money: u64, /// just earned, and for how many seconds it is still shown
    pub plus: Option<(u64, f32)>, /// title, text with **the important part**, and whether a mission is on
    pub goal: Option<(String, String, bool)>, pub clock: Option<(String, bool)>, pub count: String, pub bar: Option<Bar>, pub guide: Option<Guide>, /// the way ahead, for the small map
    pub route: Vec<Vec2>, pub sub: Option<(String, String)>, pub tip: String, /// what E does now
    pub act: String, pub number: String, pub big: Option<Big>, pub talk: Option<(String, String)>, pub fade: bool, pub flash: f32, /// in the metro: no small map, no way ahead, and an offer waits
    pub below: bool,
    /// for the pause menu: title, who and where, on the right, and 0 shut, 1 open, 2 done
    pub board: Vec<(String, String, String, u8)>,
}

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Piece { Root, Purse, TipBox, Key, TalkKeys, Money, Plus, Goal, Name, Text, Row, Clock, Count, BarBox, BarName, BarFill, Guide, Arrow, Far, Turn, SubBox, SubName, Sub, Tip, ActBox, Act, Number, Big, BigTitle, BigText, BigPay, BigKeys, Talk, Who, Words, Fade, Flash }

#[derive(Resource)]
struct Arrows([Handle<Image>; 5]);

pub fn plugin(app: &mut App) { app.add_systems(Startup, setup.after(crate::ui::setup)).add_systems(Update, step.after(crate::people::People::After)); }

/// The arrows of the browser game, drawn once: lines of four units on a square of 34
fn arrow(kind: usize) -> Image {
    const N: usize = 96;
    let bend = |x: f32, y: f32, r: f32, a: f32, b: f32| (0..=8).map(move |i| { let t = (a + (b - a) * i as f32 / 8.0).to_radians(); [x + r * t.cos(), y + r * t.sin()] }).collect::<Vec<_>>();
    let lines: Vec<Vec<[f32; 2]>> = match kind {
        0 | 1 => { let mut l = vec![[24.0, 30.0], [24.0, 16.0]]; l.extend(bend(20.0, 16.0, 4.0, 0.0, -90.0)); l.push([7.0, 12.0]); let mut all = vec![l, vec![[13.0, 5.0], [6.0, 12.0], [13.0, 19.0]]]; if kind == 1 { for p in all.iter_mut().flatten() { p[0] = 34.0 - p[0]; } } all }
        2 => { let mut l = vec![[25.0, 30.0], [25.0, 14.0]]; l.extend(bend(17.0, 14.0, 8.0, 0.0, -180.0)); l.push([9.0, 27.0]); vec![l, vec![[3.0, 21.0], [9.0, 28.0], [15.0, 21.0]]] }
        3 => vec![vec![[17.0, 30.0], [17.0, 5.0]], vec![[9.0, 13.0], [17.0, 5.0], [25.0, 13.0]]],
        _ => vec![vec![[9.0, 31.0], [9.0, 4.0], [26.0, 4.0], [21.0, 10.0], [26.0, 16.0], [9.0, 16.0]]],
    };
    let mut data = Vec::with_capacity(N * N * 4);
    for i in 0..N * N {
        let p = Vec2::new((i % N) as f32 + 0.5, (i / N) as f32 + 0.5) * 34.0 / N as f32;
        let d = lines.iter().flat_map(|l| l.windows(2)).map(|w| { let (a, b) = (Vec2::from(w[0]), Vec2::from(w[1])); let u = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0); p.distance(a + (b - a) * u) }).fold(99.0, f32::min);
        data.extend([255, 255, 255, (((2.0 - d) * N as f32 / 34.0 + 0.5).clamp(0.0, 1.0) * 255.0) as u8]);
    }
    Image::new(Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

fn setup(mut commands: Commands, top: Res<Top>, face: Res<Face>, mut images: ResMut<Assets<Image>>) {
    let shadow = TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.7) };
    let arrows = Arrows(std::array::from_fn(|i| images.add(arrow(i))));
    let hidden = || Node { display: Display::None, ..default() };
    let middle = |bottom: f32| Node { position_type: PositionType::Absolute, width: percent(100), bottom: px(bottom), justify_content: JustifyContent::Center, display: Display::None, ..default() };
    let text = |p: Piece, size: f32| (p, Text::new(""), font(&face, size));
    let ember = colour(AMBER);
    commands.spawn((Piece::Goal, ChildOf(top.goal), BackgroundColor(PANEL), Node { max_width: px(620), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::axes(px(22), px(12)), row_gap: px(4), margin: UiRect::bottom(px(10)), border_radius: BorderRadius::all(px(8)), ..hidden() })).with_children(|p| {
        p.spawn((text(Piece::Name, 15.0), TextColor(DIM)));
        p.spawn((text(Piece::Text, 21.0), TextLayout::justify(Justify::Center)));
        p.spawn((Piece::Row, Node { align_items: AlignItems::Center, column_gap: px(18), ..hidden() })).with_children(|p| {
            p.spawn(text(Piece::Clock, 25.0));
            p.spawn((text(Piece::Count, 17.0), TextColor(DIM)));
            p.spawn((Piece::BarBox, Node { align_items: AlignItems::Center, column_gap: px(10), ..hidden() })).with_children(|p| {
                p.spawn((text(Piece::BarName, 17.0), TextColor(DIM)));
                p.spawn((Node { width: px(150), height: px(7), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.16)))).with_children(|p| { p.spawn((Piece::BarFill, BackgroundColor(ember), Node { width: percent(100), height: percent(100), ..default() })); });
            });
        });
    });
    commands.spawn((Piece::TipBox, ChildOf(top.tip), BackgroundColor(PILL), Node { max_width: px(760), ..Node { display: Display::None, ..pill() } })).with_children(|p| { p.spawn((text(Piece::Tip, 19.0), shadow, TextLayout::justify(Justify::Center))); });
    commands.spawn((Piece::Root, Visibility::Hidden, GlobalZIndex(6), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() })).with_children(|p| {
        p.spawn((Piece::Purse, Edge::Right(24.0), BackgroundColor(PILL), Node { position_type: PositionType::Absolute, top: px(22), flex_direction: FlexDirection::Column, align_items: AlignItems::End, ..pill() })).with_children(|p| {
            p.spawn((text(Piece::Money, 28.0), shadow));
            p.spawn((text(Piece::Plus, 22.0), TextColor(Color::srgb(0.55, 0.9, 0.5)), shadow));
        });
        p.spawn((Piece::Guide, Edge::Left(36.0), BackgroundColor(PILL), Node { position_type: PositionType::Absolute, bottom: px(super::minimap::TOP + 10.0), align_items: AlignItems::Center, column_gap: px(12), max_width: px(420), display: Display::None, ..pill() })).with_children(|p| {
            p.spawn((Piece::Arrow, ImageNode::new(arrows.0[3].clone()).with_color(ember), Node { width: px(40), height: px(40), ..default() }));
            p.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|p| { p.spawn((text(Piece::Far, 23.0), shadow)); p.spawn((text(Piece::Turn, 19.0), shadow)); });
        });
        p.spawn(middle(176.0)).insert(Piece::SubBox).with_children(|p| {
            p.spawn((BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)), Node { max_width: px(760), column_gap: px(8), padding: UiRect::axes(px(16), px(9)), border_radius: BorderRadius::all(px(6)), ..default() })).with_children(|p| { p.spawn((text(Piece::SubName, 19.0), TextColor(ACCENT))); p.spawn(text(Piece::Sub, 19.0)); });
        });
        p.spawn(middle(124.0)).insert(Piece::ActBox).with_children(|p| {
            p.spawn((BackgroundColor(PANEL), Node { align_items: AlignItems::Center, column_gap: px(12), padding: UiRect::axes(px(14), px(8)), border_radius: BorderRadius::all(px(8)), ..default() })).with_children(|p| {
                p.spawn((BackgroundColor(ACCENT), Node { min_width: px(28), height: px(28), padding: UiRect::horizontal(px(6)), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border_radius: BorderRadius::all(px(5)), ..default() })).with_children(|p| { p.spawn((text(Piece::Key, 18.0), TextColor(Color::BLACK))); });
                p.spawn(text(Piece::Act, 19.0));
            });
        });
        p.spawn((text(Piece::Number, 130.0), TextColor(ember), shadow, TextLayout::justify(Justify::Center), Node { position_type: PositionType::Absolute, width: percent(100), top: percent(26), ..default() }));
        p.spawn((Piece::Big, Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..hidden() })).with_children(|p| {
            p.spawn((BackgroundColor(PANEL), Node { min_width: px(460), max_width: px(640), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::axes(px(44), px(28)), row_gap: px(10), border_radius: BorderRadius::all(px(12)), ..default() })).with_children(|p| {
                p.spawn(text(Piece::BigTitle, 40.0));
                p.spawn((text(Piece::BigText, 20.0), TextLayout::justify(Justify::Center)));
                p.spawn((text(Piece::BigPay, 36.0), TextColor(ember)));
                p.spawn((text(Piece::BigKeys, 18.0), TextColor(ACCENT)));
            });
        });
        // a talk: dark strips above and below, like a film
        p.spawn((Piece::Talk, Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, justify_content: JustifyContent::SpaceBetween, ..hidden() })).with_children(|p| {
            p.spawn((BackgroundColor(Color::srgb(0.01, 0.012, 0.016)), Node { width: percent(100), height: percent(11), ..default() }));
            p.spawn((BackgroundColor(Color::srgb(0.01, 0.012, 0.016)), Node { width: percent(100), height: percent(22), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::axes(percent(12), px(20)), row_gap: px(6), ..default() })).with_children(|p| {
                p.spawn((text(Piece::Who, 18.0), TextColor(ACCENT)));
                p.spawn((text(Piece::Words, 25.0), TextLayout::justify(Justify::Center)));
                p.spawn((Piece::TalkKeys, Text::new(""), font(&face, 15.0), TextColor(DIM), Node { margin: UiRect::top(auto()), ..default() }));
            });
        });
        for (k, c) in [(Piece::Fade, Color::BLACK), (Piece::Flash, Color::WHITE)] { p.spawn((k, BackgroundColor(c.with_alpha(0.0)), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..hidden() })); }
    });
    commands.insert_resource(arrows);
}

fn step(mut commands: Commands, time: Res<Time<Real>>, mode: Res<State<Mode>>, paused: Res<Paused>, face: Res<Face>, bench: Res<crate::view::Bench>, (cover, device): (Res<crate::ui::Cover>, Res<LastInput>), arrows: Res<Arrows>, mut show: ResMut<Show>,
    mut all: Query<(Entity, &Piece, &mut Node, Option<&mut Text>, Option<&mut TextColor>, Option<&mut BackgroundColor>, Option<&mut ImageNode>, &mut Visibility)>, mut was: Local<(String, f32)>) {
    let dt = time.delta_secs().min(0.1);
    if !paused.0 { if let Some((_, t)) = &mut show.plus { *t -= dt; if *t <= 0.0 { show.plus = None; } } show.flash = (show.flash - dt * 2.2).max(0.0); }
    let (last, dark) = &mut *was;
    *dark = (*dark + if show.fade { dt / 0.3 } else { -dt / 0.5 }).clamp(0.0, 1.0);
    let on = *mode.get() == Mode::Playing && !paused.0 && !bench.on && !cover.0;
    let (talk, pad) = (show.talk.is_some(), *device == LastInput::Pad);
    let row = show.clock.is_some() || !show.count.is_empty() || show.bar.is_some();
    for (e, piece, mut node, text, ink, back, image, mut seen) in &mut all {
        let shown = match piece {
            Piece::Root => { let v = if on { Visibility::Inherited } else { Visibility::Hidden }; if *seen != v { *seen = v; } continue }
            Piece::Purse => !talk, Piece::TipBox => on && !show.tip.is_empty() && !talk,
            Piece::Goal => on && show.goal.as_ref().is_some_and(|g| g.2 || !show.below) && !talk && show.big.is_none(), Piece::Row => row, Piece::BarBox => show.bar.is_some(), Piece::Guide => show.guide.is_some() && !show.below && !talk, Piece::SubBox => show.sub.is_some() && !talk, Piece::ActBox => !show.act.is_empty() && !talk && show.big.is_none(),
            Piece::Big => show.big.is_some(), Piece::Talk => talk, Piece::Fade => *dark > 0.0, Piece::Flash => show.flash > 0.0,
            Piece::Clock => show.clock.is_some(), Piece::Count => !show.count.is_empty(), Piece::BigPay => show.big.as_ref().is_some_and(|b| !b.pay.is_empty()), Piece::BigKeys => show.big.as_ref().is_some_and(|b| !b.keys.is_empty()), _ => true,
        };
        let d = if shown { Display::Flex } else { Display::None };
        if node.display != d { node.display = d; }
        if !shown { continue; }
        let words: Option<String> = match piece {
            Piece::Money => Some(som(show.money)), Piece::Plus => Some(show.plus.map_or(String::new(), |p| format!("+{}", som(p.0)))),
            Piece::Name => show.goal.as_ref().map(|g| g.0.clone()), Piece::Clock => show.clock.as_ref().map(|c| c.0.clone()), Piece::Count => Some(show.count.clone()), Piece::BarName => show.bar.as_ref().map(|b| b.label.clone()),
            Piece::Far => show.guide.as_ref().map(|g| g.far.clone()), Piece::Turn => show.guide.as_ref().map(|g| g.text.clone()), Piece::SubName => show.sub.as_ref().map(|s| format!("{}:", s.0)), Piece::Sub => show.sub.as_ref().map(|s| s.1.clone()),
            Piece::Tip => Some(keyed(&show.tip, *device)), Piece::Act => Some(show.act.clone()), Piece::Number => Some(show.number.clone()), Piece::Who => show.talk.as_ref().map(|t| t.0.clone()), Piece::Words => show.talk.as_ref().map(|t| t.1.clone()),
            Piece::BigTitle => show.big.as_ref().map(|b| b.title.clone()), Piece::BigText => show.big.as_ref().map(|b| b.text.clone()), Piece::BigPay => show.big.as_ref().map(|b| b.pay.clone()), Piece::BigKeys => show.big.as_ref().map(|b| if pad { b.keys.replace("E:", "A:").replace("X:", "B:") } else { b.keys.clone() }),
            Piece::Key => Some(if pad { "D-pad o‘ng" } else { "E" }.into()), Piece::TalkKeys => Some(if pad { "A: davom etish      B: o‘tkazib yuborish" } else { "E: davom etish      X: o‘tkazib yuborish" }.into()),
            _ => None,
        };
        if let (Some(w), Some(mut t)) = (words, text) { if t.0 != w { t.0 = w; } }
        let paint = |c: Color| if let Some(mut i) = ink { if i.0 != c { i.0 = c; } };
        match piece {
            Piece::Clock => paint(if show.clock.as_ref().is_some_and(|c| c.1) { Color::srgb(1.0, 0.45, 0.38) } else { Color::WHITE }),
            Piece::BigTitle => paint(if show.big.as_ref().is_some_and(|b| b.bad) { Color::srgb(1.0, 0.45, 0.38) } else { Color::WHITE }),
            Piece::Text => if let Some((_, words, _)) = &show.goal && *last != *words { // the important part has a colour of its own
                *last = words.clone();
                commands.entity(e).despawn_related::<Children>();
                for (i, part) in words.split("**").enumerate() { if !part.is_empty() { commands.spawn((TextSpan::new(part), font(&face, 21.0), TextColor(if i % 2 == 1 { colour(AMBER) } else { Color::WHITE }), ChildOf(e))); } }
            },
            Piece::BarFill => if let Some(b) = &show.bar { let w = percent((b.value * 100.0).round()); if node.width != w { node.width = w; } if let Some(mut k) = back { let c = colour(b.colour); if k.0 != c { k.0 = c; } } },
            Piece::Arrow => if let (Some(g), Some(mut i)) = (&show.guide, image) && i.image != arrows.0[g.arrow] { i.image = arrows.0[g.arrow].clone(); },
            Piece::Fade => if let Some(mut k) = back { k.0 = Color::BLACK.with_alpha(*dark); },
            Piece::Flash => if let Some(mut k) = back { k.0 = Color::WHITE.with_alpha(show.flash); },
            _ => {}
        }
    }
}
