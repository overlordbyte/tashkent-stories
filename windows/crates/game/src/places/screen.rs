//! What is written at the side while the player stands before a door, and what a choice does. The pages look like those of the garage.

use super::Shops;
use super::keep::{BAGFUL, BARBER, CLOTHES, HOUSES, MENU, PACKED, SNACK, Slot, TRADES, dish, full, income};
use super::spots::{ALL, Kind, Spot};
use crate::missions::chime::Tune;
use crate::missions::save::{Save, som};
use crate::people::attire::{Attire, Rgb, suits};
use crate::ui::{ACCENT, DIM, Face, LastInput, PILL, Touch, font, pill};
use bevy::prelude::*;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Page { #[default] Front, /// the wardrobe at home
    Closet, Shelf(Slot) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Do { Nothing, Go(Page), Try(Slot, usize), Eat(usize), Pack, Settle, Sleep, Begin, Car, Collect, Out }
/// What the place has to do after a choice
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum After { Stay, Leave, /// the seller says something, and the player eats
    Eat(usize), /// the clothes have changed for good
    Dressed, Bought, Sleep, Car }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Style { Text, Line, Button, Main }
#[derive(Clone, PartialEq, Debug)]
pub struct Row { label: String, sub: &'static str, right: String, dot: Option<Rgb>, on: bool, style: Style, pub act: Do }
fn line(label: impl Into<String>, right: impl Into<String>, act: Do) -> Row { Row { label: label.into(), sub: "", right: right.into(), dot: None, on: false, style: Style::Line, act } }
fn button(style: Style, label: impl Into<String>, act: Do) -> Row { Row { style, ..line(label, "", act) } }
fn text(t: impl Into<String>) -> Row { button(Style::Text, t, Do::Nothing) }

/// The state of the page
#[derive(Default)]
pub struct Desk { pub i: usize, pub look: u8, pub page: Page, at: usize, top: usize, /// tried on, not paid yet
    pub draft: Option<Attire>, note: String, note_for: f32, pub fresh: bool, held: bool, /// in hundredths, as it is shown
    pub health: u32 }
const LINES: usize = 11;

impl Desk {
    pub fn new(i: usize, look: u8, save: &Save) -> Desk { let mut d = Desk { i, look, fresh: true, ..default() }; d.at = d.first(save); d }
    fn place(&self) -> &'static Spot { &ALL[self.i] }
    fn first(&self, save: &Save) -> usize { let r = self.rows(save); r.iter().position(|r| r.on).or_else(|| r.iter().position(|r| r.act != Do::Nothing)).unwrap_or(0) }
    pub fn say(&mut self, t: impl Into<String>) { (self.note, self.note_for, self.fresh) = (t.into(), 6.0, true); }
    fn go(&mut self, p: Page, save: &Save) { (self.page, self.draft, self.top, self.fresh) = (p, None, 0, true); self.note.clear(); self.at = self.first(save); }
    /// The slots of this place that suit the player
    fn slots(&self) -> Vec<Slot> {
        let who = suits(self.look);
        let all: &[Slot] = match self.place().kind { Kind::Barber => &BARBER, _ => &CLOTHES };
        all.iter().copied().filter(|s| s.suits(who)).collect()
    }

    pub fn rows(&self, save: &Save) -> Vec<Row> {
        let (s, k, mut o) = (self.place(), &save.shops, Vec::new());
        let what = |l: Slot| { let t = l.things().get(l.get(&k.wear)).unwrap_or(&l.things()[0]); Row { dot: t.colour, ..line(l.name(), t.name, Do::Go(Page::Shelf(l))) } };
        match (self.page, s.kind) {
            (Page::Shelf(l), kind) => {
                let on = l.get(&self.draft.unwrap_or(k.wear));
                for (i, t) in l.things().iter().enumerate() {
                    let has = k.has(l, i);
                    if kind == Kind::Home && !has { continue; } // nobody sells in the wardrobe
                    let right = if l.get(&k.wear) == i { "Egningizda".into() } else if t.price == 0 { "Bepul".into() } else if has { "Sizniki".into() } else { som(t.price) };
                    o.push(Row { sub: t.about, on: i == on, dot: t.colour, ..line(t.name, if kind == Kind::Barber && l.get(&k.wear) == i { "Shunday".into() } else { right }, Do::Try(l, i)) });
                }
                if kind == Kind::Home && k.count(l) == 0 { o.push(text("Bu tokcha bo‘m-bo‘sh. Kiyim do‘konida to‘ldirasiz.")); }
                o.push(button(Style::Button, "Orqaga", Do::Go(if kind == Kind::Home { Page::Closet } else { Page::Front })));
            }
            (Page::Closet, _) => {
                for l in self.slots() { o.push(what(l)); }
                o.push(button(Style::Button, "Orqaga", Do::Go(Page::Front)));
            }
            (Page::Front, Kind::Clothes | Kind::Barber) => {
                if self.slots().is_empty() { o.push(text(if s.kind == Kind::Barber { "Sartarosh sizga qarab, qaychini joyiga qo‘ydi: «Bunga tegib bo‘lmaydi, o‘zi zo‘r»." } else { "Sizga mos narsa yo‘q" })); }
                for l in self.slots() { o.push(what(l)); }
            }
            (Page::Front, Kind::Food) => {
                o.push(text(format!("Salomatlik: {} / 100", self.health)));
                for (i, d) in MENU.iter().enumerate() { o.push(Row { sub: if i == s.n { "Shu yerning faxri, arzonroq" } else { d.about }, ..line(d.name, som(dish(i, s.n)), Do::Eat(i)) }); }
                o.push(Row { sub: "Yo‘lda G tugmasi bilan yeyiladi", ..line(format!("Yo‘lga somsa ({} / {BAGFUL})", k.snacks), som(PACKED), Do::Pack) });
            }
            (Page::Front, Kind::Home) => {
                o.push(text(HOUSES[s.n].about));
                if k.owns(self.i) {
                    o.push(Row { sub: "Ertalabgacha, kuch to‘ladi, o‘yin saqlanadi", ..line("Uxlash", "", Do::Sleep) });
                    o.push(line("Kiyim javoni", "", Do::Go(Page::Closet)));
                    o.push(Row { sub: "Eshik oldidagi ko‘chada kutadi", ..line("Mashinani shu yerga keltirish", "", Do::Car) });
                    o.push(Row { sub: "Oxirgi sotib olingan uydan", ..line("O‘yin uydan boshlansin", if k.begin { "Ha" } else { "Yo‘q" }, Do::Begin) });
                } else { o.push(button(Style::Main, format!("Sotib olish: {}", som(HOUSES[s.n].price)), Do::Settle)); }
            }
            (Page::Front, Kind::Firm) => {
                let t = &TRADES[s.n];
                o.push(text(t.about));
                o.push(line("Daromad", format!("{} / daqiqa", som((income(s.n) * 60.0).round() as u64)), Do::Nothing));
                o.push(line("Kassa sig‘imi", som(full(s.n) as u64), Do::Nothing));
                if k.owns(self.i) { o.push(line("Kassada", som(k.till(s.n)), Do::Nothing)); o.push(button(Style::Main, "Pulni olish", Do::Collect)); }
                else { o.push(text("Pul o‘yin vaqti bilan yig‘iladi, taxminan ikki soatda narxini qoplaydi.")); o.push(button(Style::Main, format!("Sotib olish: {}", som(t.price)), Do::Settle)); }
            }
        }
        if self.page == Page::Front { o.push(button(Style::Button, "Chiqish", Do::Out)); }
        o
    }

    /// Carries a choice out. Trying on costs nothing; `pay` says that it was meant
    pub fn act(&mut self, what: Do, pay: bool, save: &mut Save, tunes: &mut Vec<Tune>) -> After {
        self.fresh = true;
        let poor = |d: &mut Desk, n: u64, tunes: &mut Vec<Tune>| { tunes.push(Tune::No); d.say(format!("Pul yetmaydi: yana {} kerak. Nasiya daftari to‘lgan.", som(n))); After::Stay };
        let n = self.place().n;
        match what {
            Do::Nothing => return After::Stay,
            Do::Go(p) => { self.go(p, save); tunes.push(Tune::Tap); }
            Do::Try(l, i) if !pay => { let mut a = self.draft.unwrap_or(save.shops.wear); if l.get(&a) != i { l.set(&mut a, i); self.draft = Some(a); tunes.push(Tune::Tap); } }
            Do::Try(l, i) => match save.wear(l, i) {
                Err(n) => return poor(self, n, tunes),
                Ok(paid) => {
                    self.draft = None;
                    tunes.push(if paid == 0 { Tune::Tap } else if l == Slot::Hair { Tune::Spray } else { Tune::Cash });
                    if paid > 0 { self.say(match l { Slot::Beard | Slot::Hair => "Oynaga qarang: o‘zingizmisiz, tekshirib oling", _ => "Yarashdi! Chek yo‘q, qaytarish ham yo‘q" }); }
                    return After::Dressed;
                }
            },
            Do::Eat(i) => { if self.health >= 100 { tunes.push(Tune::No); self.say("Qornim to‘q, dedi qorningiz"); return After::Stay; } match save.eat(i, n) { Err(n) => return poor(self, n, tunes), Ok(()) => { tunes.push(Tune::Cash); return After::Eat(i); } } }
            Do::Pack => {
                if save.shops.snacks >= BAGFUL { tunes.push(Tune::No); self.say("Xaltaga boshqa sig‘maydi"); return After::Stay; }
                match save.pack() { Err(n) => return poor(self, n, tunes), Ok(()) => { tunes.push(Tune::Cash); self.say(format!("Xaltada {} ta somsa. Har biri +{SNACK:.0} salomatlik", save.shops.snacks)); return After::Bought; } }
            }
            Do::Settle => match save.settle(self.i) {
                Err(n) => return poor(self, n, tunes),
                Ok(()) => {
                    tunes.push(Tune::Cash);
                    self.at = self.first(save);
                    self.say(if self.place().kind == Kind::Home { "Kalit sizda! Qo‘shnilar allaqachon hammasini biladi" } else { "Endi xo‘jayin sizsiz. Pulni shu yerdan yoki telefondan olasiz" });
                    return After::Bought;
                }
            },
            Do::Collect => { let sum = save.collect(n); if sum == 0 { tunes.push(Tune::No); self.say("Kassada hozircha faqat chek qog‘ozi bor"); } else { tunes.push(Tune::Cash); self.say(format!("Olindi: {}", som(sum))); return After::Bought; } }
            Do::Begin => { save.shops.begin ^= true; save.write(); tunes.push(Tune::Tap); }
            Do::Sleep => return After::Sleep,
            Do::Car => return After::Car,
            Do::Out => { tunes.push(Tune::Tap); return After::Leave; }
        }
        After::Stay
    }
    /// Escape: a page back, or out
    pub fn back(&mut self, save: &mut Save, tunes: &mut Vec<Tune>) -> After {
        let to = match self.page { Page::Front => Do::Out, Page::Shelf(_) if self.place().kind == Kind::Home => Do::Go(Page::Closet), _ => Do::Go(Page::Front) };
        self.act(to, true, save, tunes)
    }
    /// The next line that can be chosen; clothes are tried on at once
    pub fn step(&mut self, by: i32, save: &mut Save, tunes: &mut Vec<Tune>) {
        let rows = self.rows(save);
        let n = rows.len() as i32;
        let mut to = self.at.min(rows.len() - 1) as i32;
        for _ in 0..n { to = (to + by).rem_euclid(n); if rows[to as usize].act != Do::Nothing { break; } }
        (self.at, self.fresh, self.held) = (to as usize, true, false);
        if let Do::Try(..) = rows[self.at].act { self.act(rows[self.at].act, false, save, tunes); } else { tunes.push(Tune::Tick); }
    }
    pub fn press(&mut self, save: &mut Save, tunes: &mut Vec<Tune>) -> After { let act = self.rows(save).get(self.at).map_or(Do::Nothing, |r| r.act); self.act(act, true, save, tunes) }
    /// The mouse tries on with the first click and pays with the second one
    pub fn click(&mut self, i: usize, save: &mut Save, tunes: &mut Vec<Tune>) -> After {
        let Some(r) = self.rows(save).get(i).cloned() else { return After::Stay };
        let again = self.at == i && r.on;
        self.at = i;
        self.act(r.act, !matches!(r.act, Do::Try(..)) || again, save, tunes)
    }
    pub fn scroll(&mut self, by: i32) { self.top = (self.top as i32 + by).max(0) as usize; (self.fresh, self.held) = (true, true); }
    pub fn tick(&mut self, dt: f32) { if self.note_for > 0.0 { self.note_for -= dt; if self.note_for <= 0.0 { self.note.clear(); self.fresh = true; } } }
}

// ---------- drawing

#[derive(Component)]
pub struct Root;
#[derive(Component)]
pub struct Panel;
/// The place of a line on the page
#[derive(Component)]
pub struct Knob(pub usize);

const INK: Color = Color::srgb(0.078, 0.086, 0.11);
const LIGHT: Color = Color::srgb(0.953, 0.945, 0.918);
const ROW: Color = Color::srgba(1.0, 1.0, 1.0, 0.07);

pub fn draw(mut commands: Commands, mut shops: ResMut<Shops>, save: Res<Save>, face: Res<Face>, last: Res<LastInput>, mut before: Local<LastInput>, old: Query<Entity, With<Root>>) {
    if shops.open.is_none() && old.is_empty() { return; }
    let (pad, other) = (*last == LastInput::Pad, *before != *last);
    *before = *last;
    let Some(open) = &mut shops.open else { for e in &old { commands.entity(e).despawn(); } return };
    let d = &mut open.desk;
    if !(std::mem::take(&mut d.fresh) || other) { return; }
    for e in &old { commands.entity(e).despawn(); }
    let rows = d.rows(&save);
    let button = |r: &Row| matches!(r.style, Style::Button | Style::Main);
    let list: Vec<usize> = (0..rows.len()).filter(|i| !button(&rows[*i])).collect();
    if !d.held && let Some(k) = list.iter().position(|i| *i == d.at) { d.top = d.top.clamp((k + 2).saturating_sub(LINES).min(k), k.saturating_sub(1)); }
    d.top = d.top.min(list.len().saturating_sub(LINES));
    let s = d.place();
    let title = match d.page { Page::Front => s.name, Page::Closet => "Kiyim javoni", Page::Shelf(l) => l.name() };
    let put = |p: &mut ChildSpawnerCommands, t: &str, size: f32, c: Color| { p.spawn((Text::new(t), font(&face, size), TextColor(c))); };
    let corner = || BorderRadius::all(px(3));

    commands.spawn((Root, GlobalZIndex(12), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() })).with_children(|p| {
        p.spawn((Panel, BackgroundColor(Color::srgba(0.024, 0.027, 0.036, 0.9)), Node { position_type: PositionType::Absolute, left: px(36), top: px(36), width: px(430), flex_direction: FlexDirection::Column, padding: UiRect::all(px(20)), row_gap: px(5), border_radius: corner(), ..default() })).with_children(|p| {
            put(p, title, if title.chars().count() > 20 { 25.0 } else { 30.0 }, Color::WHITE);
            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, margin: UiRect::bottom(px(8)), ..default() }).with_children(|p| { put(p, match s.kind { Kind::Clothes => "Kiyim do‘koni", Kind::Barber => "Sartaroshxona", Kind::Food => "Oshxona", Kind::Home => "Uy", Kind::Firm => TRADES[s.n].what }, 15.0, DIM); put(p, &som(save.money), 19.0, ACCENT); });
            if d.top > 0 { put(p, &format!("yuqorida yana {} ta", d.top), 13.0, DIM); }
            for i in list.iter().copied().skip(d.top).take(LINES) {
                let (r, at) = (&rows[i], i == d.at);
                if r.style != Style::Line { p.spawn((Text::new(&r.label), font(&face, 15.0), TextColor(DIM), Node { margin: UiRect::vertical(px(5)), ..default() })); continue; }
                let ink = if at { INK } else { Color::WHITE };
                let still = r.act == Do::Nothing;
                p.spawn((Knob(i), Touch::None, BackgroundColor(if at { LIGHT } else if still { Color::NONE } else { ROW }), BorderColor::all(if r.on { ACCENT } else { Color::NONE }), Node { min_height: px(if still { 28 } else if r.sub.is_empty() { 40 } else { 46 }), padding: UiRect::axes(px(13), px(4)), border: UiRect::left(px(4)), align_items: AlignItems::Center, column_gap: px(11), border_radius: corner(), ..default() })).with_children(|p| {
                    if let Some([r, g, b]) = r.dot { p.spawn((BackgroundColor(Color::srgb_u8(r, g, b)), BorderColor::all(Color::srgba(0.5, 0.5, 0.5, 0.6)), Node { width: px(20), height: px(20), border: UiRect::all(px(1)), border_radius: corner(), flex_shrink: 0.0, ..default() })); }
                    p.spawn(Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, flex_shrink: 1.0, ..default() }).with_children(|p| {
                        put(p, &r.label, if still { 16.0 } else { 18.0 }, ink);
                        if !r.sub.is_empty() { put(p, r.sub, 13.0, if at { Color::srgb(0.3, 0.31, 0.34) } else { DIM }); }
                    });
                    p.spawn((Text::new(&r.right), font(&face, 16.0), TextColor(if at { INK } else { ACCENT }), TextLayout::no_wrap(), Node { flex_shrink: 0.0, ..default() }));
                });
            }
            let below = list.len().saturating_sub(d.top + LINES);
            if below > 0 { put(p, &format!("pastda yana {below} ta"), 13.0, DIM); }
            p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(5), margin: UiRect::top(px(6)), ..default() }).with_children(|p| for (i, r) in rows.iter().enumerate().filter(|r| button(r.1)) {
                let at = i == d.at;
                let (back, ink) = if at { (LIGHT, INK) } else if r.style == Style::Main { (ACCENT, INK) } else { (ROW, Color::WHITE) };
                p.spawn((Knob(i), Touch::None, BackgroundColor(back), BorderColor::all(if at && r.style == Style::Main { ACCENT } else { Color::NONE }), Node { min_height: px(41), border: UiRect::all(px(3)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border_radius: corner(), ..default() })).with_children(|p| put(p, &r.label, 18.0, ink));
            });
            // below everything, so that nothing moves away from under the mouse
            if !d.note.is_empty() { p.spawn((Text::new(&d.note), font(&face, 16.0), TextColor(ACCENT), Node { margin: UiRect::vertical(px(4)), ..default() })); }
        });
        p.spawn((BackgroundColor(PILL), Node { position_type: PositionType::Absolute, right: px(24), bottom: px(20), ..pill() })).with_children(|p| {
            let shelf = matches!(d.page, Page::Shelf(_));
            put(p, if pad { "D-pad: tanlash   A: olish   B: orqaga" } else if shelf { "Strelkalar: kiyib ko‘rish   Enter: olish   Sichqoncha: aylantirish   Esc: orqaga" } else { "Strelkalar: tanlash   Enter: ochish   Esc: orqaga" }, 15.0, Color::WHITE);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_can_be_walked_through_and_everything_bought() {
        for (i, s) in ALL.iter().enumerate() { for look in 0..crate::people::looks::WHO.len() as u8 {
            if look > 2 && s.n > 0 { continue; }
            let mut save = Save::default();
            save.money = 1 << 40;
            let (mut d, mut t) = (Desk::new(i, look, &save), Vec::new());
            d.health = 50;
            if matches!(s.kind, Kind::Home | Kind::Firm) { assert_eq!(d.act(Do::Settle, true, &mut save, &mut t), After::Bought); assert!(save.shops.owns(i)); }
            let pages: Vec<Page> = d.rows(&save).iter().filter_map(|r| if let Do::Go(p) = r.act { Some(p) } else { None }).collect();
            assert!(s.kind != Kind::Clothes || pages.len() >= 5);
            for p in pages {
                d.act(Do::Go(p), true, &mut save, &mut t);
                for _ in 0..d.rows(&save).len() - 1 { // each thing is put on in passing, and paid with Enter
                    d.step(1, &mut save, &mut t);
                    if let Do::Try(l, n) = d.rows(&save)[d.at].act { assert_eq!(l.get(&d.draft.unwrap_or(save.shops.wear)), n); assert_eq!(d.press(&mut save, &mut t), After::Dressed); assert_eq!(l.get(&save.shops.wear), n); }
                }
                d.back(&mut save, &mut t);
                assert_eq!(d.page, Page::Front);
            }
            assert_eq!(d.back(&mut save, &mut t), After::Leave);
        } }
    }

    #[test]
    fn nobody_buys_without_money() {
        let mut save = Save::default();
        for (i, s) in ALL.iter().enumerate() {
            let (mut d, mut t) = (Desk::new(i, 0, &save), Vec::new());
            for r in d.rows(&save) { if matches!(r.act, Do::Settle | Do::Eat(_) | Do::Pack) { assert_eq!(d.act(r.act, true, &mut save, &mut t), After::Stay); } }
            if s.kind == Kind::Clothes { d.act(Do::Try(Slot::Hat, 7), true, &mut save, &mut t); }
        }
        assert_eq!((save.shops, save.money), (Default::default(), 0));
    }
}
