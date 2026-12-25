//! What is written on the screen in the garage, and what a choice does: pages and prices after `garage.js` of the browser game.

use super::keep::{No, Own, Keep, PAINT, PLATE, PRICES, cost, paint_of, papers, price};
use super::{Came, Visit};
use crate::car::{KINDS, OWN_COLOUR};
use crate::garage::fits;
use crate::missions::chime::Tune;
use crate::missions::save::{Save, som};
use crate::ui::{ACCENT, DIM, Face, LastInput, PILL, Touch, font, pill, short};
use bevy::prelude::*;
use shared::style::{Part, REGIONS, Style, figures, plate_ok, tuned};

type Rgb = [u8; 3];
const COLOURS: [(&str, Rgb); 20] = [("Oq", [0xe6, 0xe6, 0xe4]), ("Sutrang", [0xe9, 0xdf, 0xc7]), ("Kumush", [0x9e, 0xa3, 0xa9]), ("Kulrang", [0x54, 0x58, 0x5f]), ("Qora", [0x0d, 0x0e, 0x10]), ("Qizil", [0xb3, 0x13, 0x1b]), ("Olcha", [0x5a, 0x0f, 0x1c]), ("To‘q sariq", [0xe0, 0x59, 0x0f]), ("Sariq", [0xf0, 0xb7, 0x0e]), ("Limon", [0xc6, 0xd9, 0x16]),
    ("Yashil", [0x1f, 0x7a, 0x35]), ("Zumrad", [0x0b, 0x4d, 0x3c]), ("Feruza", [0x12, 0xa5, 0xa8]), ("Havorang", [0x4d, 0xa3, 0xdc]), ("Ko‘k", [0x15, 0x46, 0xa8]), ("Tungi ko‘k", [0x0f, 0x1c, 0x40]), ("Binafsha", [0x5a, 0x25, 0x90]), ("Pushti", [0xd9, 0x52, 0x8f]), ("Jigarrang", [0x4a, 0x2c, 0x19]), ("Tilla", [0xa8, 0x84, 0x2f])];
/// The parts in the order of the page
const SHELF: [(Part, &str, &[&str]); 9] = [
    (Part::Finish, "Qoplama", &["Yaltiroq", "Metallik", "Mat", "Xameleon"]), (Part::Rim, "G‘ildirak diski", &["Zavod diski", "Beshlik", "O‘nlik", "Yulduz", "To‘r", "Girdob", "Chuqur"]),
    (Part::RimColour, "Disk rangi", &["Kumush", "Oq", "Qora", "Grafit", "Oltin", "Bronza", "Qizil", "Ko‘k"]), (Part::Tint, "Oyna qoraytirish", &["Oddiy", "Yengil", "To‘q", "Qora"]), (Part::Ride, "Osma", &["Zavod holati", "Biroz past", "Past", "Juda past"]),
    (Part::Spoiler, "Spoyler", &["Yo‘q", "Labcha", "Sport", "Katta qanot"]), (Part::Engine, "Dvigatel", &["Zavod holati", "Chip-tyuning", "Sport mator", "Turbo", "Poyga matori"]), (Part::Tyres, "Shina va tormoz", &["Zavod shinasi", "Sport shina", "Sport shina va tormoz", "Poyga to‘plami"]), (Part::Armour, "Kuzov", &["Zavod kuzovi", "Mustahkam", "Kuchaytirilgan", "Zirhli"])];
fn shelf(p: Part) -> (&'static str, &'static [&'static str]) { SHELF.iter().find(|s| s.0 == p).map_or(("", &[]), |s| (s.1, s.2)) }

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Page { #[default] Home, Mine, Shop, Colour, Plate, Part(Part) }
/// Where the camera goes on a page: around the car and up
pub fn sight(p: Page) -> Option<[f32; 2]> {
    Some(match p {
        Page::Colour | Page::Shop | Page::Part(Part::Finish) => [0.7, 0.18], Page::Part(Part::Rim | Part::RimColour | Part::Tyres) => [1.25, 0.04], Page::Part(Part::Tint) => [1.1, 0.14], Page::Part(Part::Ride) => [1.35, 0.03],
        Page::Part(Part::Spoiler) => [2.5, 0.24], Page::Plate => [2.95, 0.08], Page::Part(Part::Engine) => [0.35, 0.22], _ => return None,
    })
}

#[derive(Clone, PartialEq, Debug)]
pub enum Do { Nothing, Go(Page), Papers, Car(String), Model(u8), Choice(Part, u8), Paint(Rgb), Slide(usize), Pay, Buy, Sell, Drive, Out }
impl Do {
    /// Going there with the arrows is already the choice; paying is another step
    fn picks(&self) -> bool { matches!(self, Do::Car(_) | Do::Model(_) | Do::Choice(..) | Do::Paint(_)) }
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { Head, Text, /// letters are typed here
    Entry, Line, Swatch, Slide(f32), Button, Main, Bad }
#[derive(Clone, PartialEq, Debug)]
pub struct Row { label: String, sub: String, right: String, dot: Option<Rgb>, on: bool, kind: Kind, act: Do }
fn line(label: impl Into<String>, right: impl Into<String>, act: Do) -> Row { Row { label: label.into(), sub: String::new(), right: right.into(), dot: None, on: false, kind: Kind::Line, act } }
fn button(kind: Kind, label: impl Into<String>, act: Do) -> Row { Row { kind, ..line(label, "", act) } }

/// The state of the page
#[derive(Default)]
pub struct Desk { pub page: Page, pub id: String, at: usize, top: usize, pick: Option<u8>, paint: Option<Rgb>, draft: Option<Style>, typed: Option<String>, hsv: Option<[f32; 3]>, sure: bool, note: String, note_for: f32, pub fresh: bool, drag: Option<usize>, held: f32 }
/// Lines of the list seen at once; fewer where colours stand below them
const LINES: [usize; 2] = [12, 9];

/// What the garage has to do after a choice
#[derive(PartialEq, Debug)]
pub enum After { Stay, /// in this car, or the way one came in
    Leave(Option<String>) }

fn name(kind: u8) -> String { short(&KINDS[kind as usize].entry.name) }
fn sellable() -> Vec<u8> { let mut l: Vec<u8> = (0..KINDS.len() as u8).filter(|k| price(*k) > 0).collect(); l.sort_by_key(|k| price(*k)); l }
fn hsv([r, g, b]: Rgb) -> [f32; 3] { let h: Hsva = Color::srgb_u8(r, g, b).into(); [h.hue / 360.0, h.saturation, h.value] }
fn rgb([h, s, v]: [f32; 3]) -> Rgb { let c: Srgba = Hsva::hsv(h.min(0.999) * 360.0, s, v).into(); [c.red, c.green, c.blue].map(|c| (c * 255.0).round() as u8) }

impl Desk {
    pub fn new(id: String) -> Desk { Desk { id, fresh: true, ..default() } }
    fn car<'a>(&self, g: &'a Keep) -> &'a Own { g.get(&self.id).unwrap_or(g.own()) }
    fn model(&self) -> u8 { self.pick.unwrap_or_else(|| sellable()[0]) }
    fn shop_paint(&self) -> Rgb { self.paint.unwrap_or_else(|| paint_of(self.model(), OWN_COLOUR)) }
    /// The car on show and how it looks now
    pub fn show(&self, g: &Keep) -> (u8, Style) {
        if self.page == Page::Shop { return (self.model(), Style { colour: self.shop_paint(), ..default() }); }
        let c = self.car(g);
        (c.kind(), self.draft.unwrap_or_else(|| c.style()))
    }
    fn say(&mut self, t: impl Into<String>) { (self.note, self.note_for, self.fresh) = (t.into(), 5.0, true); }
    fn go(&mut self, p: Page, rows: impl Fn(&Desk) -> Vec<Row>) {
        (self.page, self.draft, self.typed, self.hsv, self.sure, self.top, self.fresh) = (p, None, None, None, false, 0, true);
        self.note.clear();
        let r = rows(self);
        self.at = r.iter().position(|r| r.on && r.kind != Kind::Swatch).or_else(|| r.iter().position(|r| r.act != Do::Nothing)).unwrap_or(0);
    }

    pub fn rows(&self, save: &Save, came: &Came) -> Vec<Row> {
        let g = &save.garage;
        let (own, mut o) = (self.car(g), Vec::new());
        let now = own.style();
        let head = |t: String| Row { kind: Kind::Head, ..line(t, "", Do::Nothing) };
        let text = |t: String| Row { kind: Kind::Text, ..line(t, "", Do::Nothing) };
        let swatches = |o: &mut Vec<Row>, c: Rgb| for (n, k) in COLOURS { o.push(Row { kind: Kind::Swatch, dot: Some(k), on: k == c, ..line(n, "", Do::Paint(k)) }); };
        let back = button(Kind::Button, "Orqaga", Do::Go(Page::Home));
        let pay = |o: &mut Vec<Row>| {
            let to = self.draft.unwrap_or(now);
            if to != now { let c = cost(&now, &to); o.push(button(Kind::Main, if c > 0 { format!("Sotib olish: {}", som(c)) } else { "Qaytarish".into() }, Do::Pay)); }
            o.push(back.clone());
        };
        match self.page {
            Page::Home => {
                o.push(line("Mashinalarim", format!("{} ta", g.cars.len()), Do::Go(Page::Mine)));
                o.push(line("Avtosalon", format!("{} xil", sellable().len()), Do::Go(Page::Shop)));
                if let Some((k, _)) = &came.stray { o.push(Row { sub: "Ko‘chadagi mashina sizniki bo‘ladi".into(), ..line(format!("{}ni rasmiylashtirish", name(*k)), som(papers(*k)), Do::Papers) }); }
                o.push(head(format!("Tyuning: {}", name(own.kind()))));
                o.push(Row { dot: Some(now.colour), ..line("Rang", "", Do::Go(Page::Colour)) });
                for (p, label, list) in SHELF { if fits(own.kind(), p) { o.push(line(label, list[now[p] as usize], Do::Go(Page::Part(p)))); } }
                o.push(line("Davlat raqami", now.plate_spaced(), Do::Go(Page::Plate)));
                o.push(button(Kind::Main, "Haydab chiqish", Do::Drive));
                o.push(button(Kind::Button, "Chiqish", Do::Out));
            }
            Page::Mine => {
                for c in &g.cars { let s = c.style(); o.push(Row { sub: s.plate_spaced(), dot: Some(s.colour), on: c.id == own.id, ..line(name(c.kind()), if c.id == g.now { "Shu bilan yurasiz" } else { "" }, Do::Car(c.id.clone())) }); }
                o.push(button(Kind::Main, "Haydab chiqish", Do::Drive));
                o.push(button(Kind::Button, "Tyuning", Do::Go(Page::Home)));
                if g.cars.len() > 1 { o.push(button(Kind::Bad, format!("{} {}", if self.sure { "Rostdan sotilsinmi?" } else { "Sotish:" }, som(own.resale())), Do::Sell)); }
                o.push(back);
            }
            Page::Shop => {
                let m = self.model();
                for k in sellable() {
                    let has = if g.cars.iter().any(|c| c.kind() == k) { ", garajingizda bor" } else { "" };
                    o.push(Row { sub: format!("{}{has}", short(&KINDS[k as usize].entry.r#type)), on: k == m, ..line(name(k), som(price(k)), Do::Model(k)) });
                }
                swatches(&mut o, self.shop_paint());
                o.push(button(Kind::Main, format!("Sotib olish: {}", som(price(m))), Do::Buy));
                o.push(back);
            }
            Page::Colour => {
                let c = self.draft.unwrap_or(now).colour;
                let h = self.hsv.unwrap_or(hsv(c));
                o.push(text(format!("Bo‘yash {}. Tayyor rangni tanlang yoki o‘zingiznikini tuzing.", som(PAINT))));
                for (i, n) in ["Rang", "To‘yinganlik", "Yorug‘lik"].into_iter().enumerate() { o.push(Row { kind: Kind::Slide(h[i]), dot: Some(match i { 0 => rgb([h[0], 1.0, 1.0]), 1 => rgb([h[0], h[1], 1.0]), _ => c }), ..line(n, "", Do::Slide(i)) }); }
                swatches(&mut o, c);
                pay(&mut o);
            }
            Page::Plate => {
                let t = self.typed.clone().unwrap_or(now.plate_spaced());
                o.push(Row { kind: Kind::Entry, ..line(t, "", Do::Pay) });
                o.push(text(format!("Ko‘rinishi: 01 A 123 BC yoki 01 123 ABC. Yangi raqam {}. Birinchi ikki raqam viloyat kodi: {}.", som(PLATE), REGIONS.join(", "))));
                if let Some(t) = &self.typed && !plate_ok(&bare(t)) { o.push(text("Raqam hali to‘liq emas yoki noto‘g‘ri yozilgan".into())); o.push(back); } else { pay(&mut o); }
            }
            Page::Part(p) => {
                let (d, prices) = (self.draft.unwrap_or(now), PRICES[p as usize]);
                for (i, t) in shelf(p).1.iter().enumerate() {
                    let c = cost(&now, &{ let mut s = now; s[p] = i as u8; s });
                    let right = if now[p] == i as u8 { "O‘rnatilgan".into() } else if c > 0 { som(c) } else { "Bepul".into() };
                    o.push(Row { on: d[p] == i as u8, dot: (p == Part::RimColour).then(|| { let [_, r, g, b] = super::dress::RIM_COLOURS[i].1.to_be_bytes(); [r, g, b] }), ..line(*t, right, Do::Choice(p, i as u8)) });
                }
                debug_assert_eq!(prices.len(), shelf(p).1.len());
                pay(&mut o);
            }
        }
        o
    }

    /// Carries a choice out
    pub fn act(&mut self, what: Do, save: &mut Save, came: &mut Came, tunes: &mut Vec<Tune>) -> After {
        self.fresh = true;
        let now = self.car(&save.garage).style();
        if what != Do::Sell { self.sure = false; }
        let mut poor = |d: &mut Desk, no: No| { tunes.push(Tune::No); d.say(match no { No::Money(n) => format!("Pul yetmaydi: yana {} kerak. Missiya bajarib ishlab oling.", som(n)), No::Full => "Garaj to‘la. Avval bitta mashinani soting.".into() }); };
        match what {
            Do::Nothing => return After::Stay,
            Do::Go(p) => { let c: &Came = came; self.go(p, |d| d.rows(save, c)); tunes.push(Tune::Tap); }
            Do::Car(id) => { if self.id != id { self.id = id; tunes.push(Tune::Tap); } }
            Do::Model(k) => { if self.pick != Some(k) { self.pick = Some(k); self.paint = None; tunes.push(Tune::Tap); } }
            Do::Choice(p, i) => { let mut d = self.draft.unwrap_or(now); if d[p] != i { d[p] = i; self.draft = Some(d); tunes.push(Tune::Tap); } }
            Do::Paint(c) => { if self.page == Page::Shop { self.paint = Some(c); } else { self.draft = Some(Style { colour: c, ..self.draft.unwrap_or(now) }); self.hsv = None; } tunes.push(Tune::Tap); }
            Do::Slide(_) => {}
            Do::Pay => {
                let Some(to) = self.draft.filter(|d| *d != now) else { return After::Stay };
                let id = self.car(&save.garage).id.clone();
                match save.refit(&id, to) {
                    Err(no) => poor(self, no),
                    Ok(_) => {
                        tunes.push(if to.colour != now.colour || to[Part::Finish] != now[Part::Finish] { Tune::Spray } else { Tune::Wrench });
                        (self.draft, self.typed) = (None, None);
                        self.say(if matches!(self.page, Page::Part(Part::Engine | Part::Tyres | Part::Armour)) { "O‘rnatildi" } else { "Tayyor" });
                        self.at = self.at.min(self.rows(save, came).len() - 1);
                    }
                }
            }
            Do::Buy => match save.buy(self.model(), self.shop_paint()) {
                Err(no) => poor(self, no),
                Ok(id) => { tunes.push(Tune::Cash); let n = name(self.model()); self.mine(id, save, came); self.say(format!("{n} endi sizniki")); }
            },
            Do::Papers => if let Some((k, s)) = came.stray { match save.register(k, s) {
                Err(no) => poor(self, no),
                Ok(id) => { tunes.push(Tune::Cash); came.stray = None; came.id = Some(id.clone()); self.mine(id, save, came); self.say(format!("{} endi sizniki", name(k))); }
            } },
            Do::Sell => {
                if !self.sure { self.sure = true; tunes.push(Tune::Tap); return After::Stay; }
                let id = self.car(&save.garage).id.clone();
                if let Some(sum) = save.sell(&id) {
                    tunes.push(Tune::Cash);
                    if came.id.as_ref() == Some(&id) { came.id = Some(save.garage.now.clone()); }
                    self.mine(save.garage.now.clone(), save, came);
                    self.say(format!("Sotildi: {}", som(sum)));
                }
            }
            Do::Drive => return After::Leave(Some(self.car(&save.garage).id.clone())),
            Do::Out => return After::Leave(None),
        }
        After::Stay
    }
    fn mine(&mut self, id: String, save: &Save, came: &Came) { self.id = id; self.go(Page::Mine, |d| d.rows(save, came)); }

    /// Escape: a page back, or out
    pub fn back(&mut self, save: &mut Save, came: &mut Came, tunes: &mut Vec<Tune>) -> After { self.act(if self.page == Page::Home { Do::Out } else { Do::Go(Page::Home) }, save, came, tunes) }

    /// The next line that can be chosen; a choice of car, part or colour is shown at once
    pub fn step(&mut self, by: i32, side: bool, save: &mut Save, came: &mut Came, tunes: &mut Vec<Tune>) {
        let rows = self.rows(save, came);
        let n = rows.len() as i32;
        self.at = self.at.min(rows.len() - 1);
        self.fresh = true;
        let here = &rows[self.at];
        if side {
            if let (Kind::Slide(v), Do::Slide(i)) = (here.kind, &here.act) { self.slide(*i, v + by as f32 * 0.025, save); return; }
            if here.kind != Kind::Swatch { return; }
        }
        let mut to = self.at as i32;
        if here.kind == Kind::Swatch && !side { // ten in a row
            let first = rows.iter().position(|r| r.kind == Kind::Swatch).unwrap() as i32;
            let next = to + by * 10;
            to = if next >= first && rows.get(next as usize).is_some_and(|r| r.kind == Kind::Swatch) { next - by } else if by > 0 { first + COLOURS.len() as i32 - 1 } else { first };
        }
        for _ in 0..n { to = (to + by).rem_euclid(n); if rows[to as usize].act != Do::Nothing { break; } }
        self.at = to as usize;
        if rows[self.at].act.picks() { self.act(rows[self.at].act.clone(), save, came, tunes); } else { tunes.push(Tune::Tap); }
    }
    /// Enter: what the line says; on something already chosen it pays
    pub fn press(&mut self, save: &mut Save, came: &mut Came, tunes: &mut Vec<Tune>) -> After {
        let rows = self.rows(save, came);
        let Some(r) = rows.get(self.at) else { return After::Stay };
        let act = if r.act.picks() || matches!(r.act, Do::Slide(_)) { rows.iter().find(|r| r.kind == Kind::Main).map_or(Do::Nothing, |r| r.act.clone()) } else { r.act.clone() };
        self.act(act, save, came, tunes)
    }
    pub fn click(&mut self, i: usize, save: &mut Save, came: &mut Came, tunes: &mut Vec<Tune>) -> After {
        let rows = self.rows(save, came);
        let Some(r) = rows.get(i) else { return After::Stay };
        self.at = i;
        if matches!(r.act, Do::Slide(_)) { self.drag = Some(i); return After::Stay; }
        if r.kind == Kind::Entry { return After::Stay; }
        self.act(r.act.clone(), save, came, tunes)
    }
    fn slide(&mut self, i: usize, v: f32, save: &Save) {
        let now = self.draft.unwrap_or(self.car(&save.garage).style());
        let mut h = self.hsv.unwrap_or(hsv(now.colour));
        h[i] = v.clamp(0.0, 1.0);
        (self.hsv, self.draft, self.fresh) = (Some(h), Some(Style { colour: rgb(h), ..now }), true);
    }
    /// A letter for the number plate; None takes the last one away
    pub fn letter(&mut self, c: Option<char>, save: &Save) {
        if self.page != Page::Plate { return; }
        let now = self.car(&save.garage).style();
        let mut t = String::from_utf8(bare(self.typed.as_deref().unwrap_or(""))).unwrap_or_default();
        match c { None => { t.pop(); } Some(c) if t.len() < 8 && c.is_ascii_alphanumeric() => t.push(c.to_ascii_uppercase()), _ => return }
        self.draft = plate_ok(t.as_bytes()).then(|| Style { plate: t.as_bytes().try_into().unwrap(), ..now });
        (self.typed, self.fresh, self.at) = (Some(t), true, 0);
    }
    pub fn scroll(&mut self, by: i32) { self.top = (self.top as i32 + by).max(0) as usize; (self.fresh, self.held) = (true, -1.0); }
    pub fn dragging(&self) -> Option<usize> { self.drag }
    pub fn drag_to(&mut self, v: Option<f32>, save: &Save, rows: &[Row]) { match (v, self.drag.and_then(|i| rows.get(i))) { (Some(v), Some(Row { act: Do::Slide(i), .. })) => self.slide(*i, v, save), _ => self.drag = None } }
    pub fn tick(&mut self, dt: f32) { if self.note_for > 0.0 { self.note_for -= dt; if self.note_for <= 0.0 { self.note.clear(); self.fresh = true; } } }
}
fn bare(t: &str) -> Vec<u8> { t.bytes().filter(u8::is_ascii_alphanumeric).collect() }

// ---------- drawing

#[derive(Component)]
pub struct Root;
/// Everything that is not the car
#[derive(Component)]
pub struct Panel;
/// The place of a line on the page
#[derive(Component)]
pub struct Spot(pub usize);

const INK: Color = Color::srgb(0.078, 0.086, 0.11);
const LIGHT: Color = Color::srgb(0.953, 0.945, 0.918);
const ROW: Color = Color::srgba(1.0, 1.0, 1.0, 0.07);
fn c8([r, g, b]: Rgb) -> Color { Color::srgb_u8(r, g, b) }

pub fn draw(mut commands: Commands, mut visit: ResMut<Visit>, save: Res<Save>, face: Res<Face>, last: Res<LastInput>, mut before: Local<LastInput>, old: Query<Entity, With<Root>>) {
    let (pad, other) = (*last == LastInput::Pad, *before != *last);
    *before = *last;
    let Some(open) = &mut visit.open else { for e in &old { commands.entity(e).despawn(); } return };
    let d = &mut open.desk;
    if !(std::mem::take(&mut d.fresh) || other) { return; }
    for e in &old { commands.entity(e).despawn(); }
    let rows = d.rows(&save, &open.came);
    let list: Vec<usize> = (0..rows.len()).filter(|i| !matches!(rows[*i].kind, Kind::Swatch | Kind::Button | Kind::Main | Kind::Bad)).collect();
    let many = LINES[rows.iter().any(|r| r.kind == Kind::Swatch) as usize];
    // the chosen line stays in sight, unless the wheel has moved the list
    if d.held >= 0.0 && let Some(k) = list.iter().position(|i| *i == d.at) { d.top = d.top.clamp((k + 2).saturating_sub(many).min(k), k.saturating_sub(1)); }
    d.held = 0.0;
    d.top = d.top.min(list.len().saturating_sub(many));
    let title = match d.page { Page::Home => "Garaj", Page::Mine => "Mashinalarim", Page::Shop => "Avtosalon", Page::Colour => "Rang", Page::Plate => "Davlat raqami", Page::Part(p) => shelf(p).0 };
    let (kind, style) = d.show(&save.garage);
    let entry = KINDS[kind as usize].entry;
    let shop = d.page == Page::Shop;
    let was = figures(tuned(entry, &if shop { style } else { d.car(&save.garage).style() }));
    let will = figures(tuned(entry, &style));
    let own_armour = if shop { style } else { d.car(&save.garage).style() }.armour();
    let put = |p: &mut ChildSpawnerCommands, t: &str, size: f32, c: Color| { p.spawn((Text::new(t), font(&face, size), TextColor(c))); };
    let corner = || BorderRadius::all(px(3));

    commands.spawn((Root, GlobalZIndex(12), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() })).with_children(|p| {
        p.spawn((Panel, BackgroundColor(Color::srgba(0.024, 0.027, 0.036, 0.9)), Node { position_type: PositionType::Absolute, left: px(36), top: px(36), width: px(430), flex_direction: FlexDirection::Column, padding: UiRect::all(px(20)), row_gap: px(5), border_radius: corner(), ..default() })).with_children(|p| {
            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Baseline, margin: UiRect::bottom(px(8)), ..default() }).with_children(|p| { put(p, title, 32.0, Color::WHITE); put(p, &som(save.money), 19.0, ACCENT); });
            if d.top > 0 { put(p, &format!("yuqorida yana {} ta", d.top), 13.0, DIM); }
            for i in list.iter().copied().skip(d.top).take(many) {
                let (r, at) = (&rows[i], i == d.at);
                match r.kind {
                    Kind::Head => { p.spawn((Text::new(&r.label), font(&face, 16.0), TextColor(DIM), Node { margin: UiRect::new(px(2), px(0), px(8), px(2)), ..default() })); continue }
                    Kind::Text => { p.spawn((Text::new(&r.label), font(&face, 15.0), TextColor(DIM), Node { margin: UiRect::vertical(px(5)), ..default() })); continue }
                    _ => {}
                }
                let ink = if at { INK } else { Color::WHITE };
                let mut e = p.spawn((Spot(i), Touch::None, BackgroundColor(if at { LIGHT } else { ROW }), BorderColor::all(if r.on { ACCENT } else { Color::NONE }), Node { min_height: px(if r.sub.is_empty() { 40 } else { 46 }), padding: UiRect::axes(px(13), px(4)), border: UiRect::left(px(4)), align_items: AlignItems::Center, column_gap: px(11), border_radius: corner(), ..default() }));
                e.with_children(|p| {
                    if let Some(c) = r.dot { p.spawn((BackgroundColor(c8(c)), BorderColor::all(Color::srgba(0.5, 0.5, 0.5, 0.6)), Node { width: px(20), height: px(20), border: UiRect::all(px(1)), border_radius: corner(), flex_shrink: 0.0, ..default() })); }
                    if let Kind::Slide(v) = r.kind {
                        p.spawn(Node { width: px(112), ..default() }).with_children(|p| put(p, &r.label, 18.0, ink));
                        p.spawn((Bar(i), BackgroundColor(Color::srgba(0.5, 0.5, 0.5, 0.45)), Node { flex_grow: 1.0, height: px(12), border_radius: corner(), ..default() })).with_children(|p| { p.spawn((BackgroundColor(ACCENT), Node { width: percent(v * 100.0), height: percent(100), border_radius: corner(), ..default() })); });
                        return;
                    }
                    p.spawn(Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, ..default() }).with_children(|p| {
                        let entry = r.kind == Kind::Entry;
                        put(p, &if entry { format!("{}|", r.label) } else { r.label.clone() }, if entry { 26.0 } else { 18.0 }, ink);
                        if !r.sub.is_empty() { put(p, &r.sub, 13.0, if at { Color::srgb(0.3, 0.31, 0.34) } else { DIM }); }
                    });
                    p.spawn((Text::new(&r.right), font(&face, 16.0), TextColor(if at { INK } else { ACCENT }), TextLayout::no_wrap(), Node { flex_shrink: 0.0, ..default() }));
                });
            }
            let below = list.len().saturating_sub(d.top + many);
            if below > 0 { put(p, &format!("pastda yana {below} ta"), 13.0, DIM); }
            let paints: Vec<usize> = (0..rows.len()).filter(|i| rows[*i].kind == Kind::Swatch).collect();
            if !paints.is_empty() {
                let chosen = paints.iter().find(|i| rows[**i].on).map_or(if shop { "zavodniki" } else { "o‘zingizniki" }, |i| &rows[*i].label);
                put(p, &format!("Rangi{}: {chosen}", if shop { ", narxga kiradi" } else { "" }), 15.0, DIM);
                p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(4), row_gap: px(4), ..default() }).with_children(|p| for i in paints {
                    let (r, at) = (&rows[i], i == d.at);
                    p.spawn((Spot(i), Touch::None, BackgroundColor(c8(r.dot.unwrap_or_default())), BorderColor::all(if at { Color::WHITE } else if r.on { ACCENT } else { Color::srgba(1.0, 1.0, 1.0, 0.16) }), Node { width: px(35), height: px(27), border: UiRect::all(px(if at || r.on { 3 } else { 1 })), border_radius: corner(), ..default() }));
                });
            }
            p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(5), margin: UiRect::top(px(6)), ..default() }).with_children(|p| for (i, r) in rows.iter().enumerate().filter(|r| matches!(r.1.kind, Kind::Button | Kind::Main | Kind::Bad)) {
                let at = i == d.at;
                let (back, ink) = match r.kind { _ if at => (LIGHT, INK), Kind::Main => (ACCENT, INK), Kind::Bad => (Color::srgba(0.62, 0.13, 0.11, 0.85), Color::WHITE), _ => (ROW, Color::WHITE) };
                p.spawn((Spot(i), Touch::None, BackgroundColor(back), BorderColor::all(if at && r.kind == Kind::Main { ACCENT } else { Color::NONE }), Node { min_height: px(41), border: UiRect::all(px(3)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border_radius: corner(), ..default() })).with_children(|p| put(p, &r.label, 18.0, ink));
            });
            // below everything, so that nothing moves away from under the mouse
            if !d.note.is_empty() { p.spawn((Text::new(&d.note), font(&face, 16.0), TextColor(ACCENT), Node { margin: UiRect::vertical(px(4)), ..default() })); }
        });

        let shadow = TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.8) };
        p.spawn(Node { position_type: PositionType::Absolute, right: px(36), bottom: px(64), width: px(330), flex_direction: FlexDirection::Column, row_gap: px(5), ..default() }).with_children(|p| {
            p.spawn((Text::new(name(kind)), font(&face, 32.0), shadow));
            p.spawn((Text::new(if shop { format!("{}, {}", short(&entry.r#type), som(price(kind))) } else { style.plate_spaced() }), font(&face, 17.0), TextColor(ACCENT), shadow, Node { margin: UiRect::bottom(px(6)), ..default() }));
            for (label, a, b, t) in [
                ("Quvvat", was.hp / 900.0, will.hp / 900.0, format!("{:.0} o.k.", will.hp)), ("Eng yuqori tezlik", was.kmh / 400.0, will.kmh / 400.0, format!("{:.0} km/soat", will.kmh)),
                ("Tezlanish", was.per_ton / 480.0, will.per_ton / 480.0, format!("{:.0} o.k./t", will.per_ton)), ("Yo‘l tutishi", (was.grip - 0.6) / 0.8, (will.grip - 0.6) / 0.8, format!("{:.2}", will.grip).replace('.', ",")),
                ("Himoya", own_armour as f64 * 2.0, style.armour() as f64 * 2.0, format!("{:.0} %", style.armour() * 100.0)),
            ] {
                let (a, b) = (a.clamp(0.03, 1.0) as f32 * 100.0, b.clamp(0.03, 1.0) as f32 * 100.0);
                p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|p| { p.spawn((Text::new(label), font(&face, 15.0), shadow)); p.spawn((Text::new(t), font(&face, 15.0), shadow)); });
                p.spawn((BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)), Node { height: px(6), border_radius: corner(), margin: UiRect::bottom(px(3)), ..default() })).with_children(|p| {
                    p.spawn((BackgroundColor(LIGHT), Node { width: percent(a.min(b)), height: percent(100), ..default() }));
                    if (a - b).abs() > 0.05 { p.spawn((BackgroundColor(if b > a { Color::srgb(0.35, 0.8, 0.4) } else { Color::srgb(0.85, 0.25, 0.2) }), Node { width: percent((a - b).abs()), height: percent(100), ..default() })); }
                });
            }
        });
        p.spawn((BackgroundColor(PILL), Node { position_type: PositionType::Absolute, right: px(24), bottom: px(20), ..pill() })).with_children(|p| { p.spawn((Text::new(if pad { "D-pad: tanlash   A: ochish   B: orqaga   O‘ng stik: mashinani aylantirish" } else { "Yuqoriga va pastga: tanlash   Enter: ochish   Esc: orqaga   Sichqoncha: mashinani aylantirish" }), font(&face, 15.0), shadow)); });
    });
}
/// The bar of a slider
#[derive(Component)]
pub struct Bar(pub usize);

#[cfg(test)]
mod tests {
    use super::*;
    fn cobalt(money: u64) -> (Save, Came, Desk) { let mut s = Save::default(); s.money = money; let d = Desk::new("c1".into()); (s, Came::default(), d) }
    fn find(d: &Desk, s: &Save, c: &Came, act: Do) -> usize { d.rows(s, c).iter().position(|r| r.act == act).unwrap_or_else(|| panic!("no {act:?} in {:?}", d.rows(s, c))) }

    #[test]
    fn a_car_is_bought_painted_and_sold_with_the_keys() {
        let (mut s, mut c, mut d) = cobalt(5_000_000);
        let mut t = Vec::new();
        d.act(Do::Go(Page::Shop), &mut s, &mut c, &mut t);
        d.step(1, false, &mut s, &mut c, &mut t); // the arrow already shows the next car
        let second = sellable()[1];
        assert_eq!(d.show(&s.garage).0, second);
        assert_eq!(d.press(&mut s, &mut c, &mut t), After::Stay);
        assert_eq!((d.page, s.garage.cars.len(), s.money), (Page::Mine, 2, 5_000_000 - price(second)));
        // paint of one's own
        d.act(Do::Go(Page::Colour), &mut s, &mut c, &mut t);
        d.slide(0, 0.66, &s);
        d.slide(1, 0.9, &s);
        let (money, wish) = (s.money, d.show(&s.garage).1.colour);
        d.press(&mut s, &mut c, &mut t);
        assert_eq!((s.money, s.garage.get("c2").unwrap().style().colour), (money - PAINT, wish));
        assert!(wish[2] > wish[0]);
        // a number: only a right one can be paid
        d.act(Do::Go(Page::Plate), &mut s, &mut c, &mut t);
        for k in "99a777aa".chars() { d.letter(Some(k), &s); }
        assert!(d.rows(&s, &c).iter().all(|r| r.kind != Kind::Main));
        for _ in 0..8 { d.letter(None, &s); }
        for k in "01a777aa".chars() { d.letter(Some(k), &s); }
        d.press(&mut s, &mut c, &mut t);
        assert_eq!(s.garage.get("c2").unwrap().style().plate(), "01A777AA");
        // selling asks twice
        d.act(Do::Go(Page::Mine), &mut s, &mut c, &mut t);
        d.act(Do::Sell, &mut s, &mut c, &mut t);
        assert_eq!(s.garage.cars.len(), 2);
        d.act(Do::Sell, &mut s, &mut c, &mut t);
        assert_eq!((s.garage.cars.len(), d.id.as_str()), (1, "c1"));
        assert_eq!(d.back(&mut s, &mut c, &mut t), After::Stay);
        assert_eq!(d.back(&mut s, &mut c, &mut t), After::Leave(None));
    }

    #[test]
    fn every_page_can_be_walked_through() {
        for k in 0..KINDS.len() as u8 {
            let (mut s, mut c, mut d) = cobalt(1 << 50);
            let mut t = Vec::new();
            d.id = s.buy(k, [9, 9, 9]).unwrap();
            c.stray = Some((k, Style::read("#101010/")));
            let mut pages = vec![Page::Home, Page::Mine, Page::Shop, Page::Colour, Page::Plate];
            pages.extend(SHELF.iter().filter(|p| fits(k, p.0)).map(|p| Page::Part(p.0)));
            for p in pages {
                d.act(Do::Go(p), &mut s, &mut c, &mut t);
                let first = d.at;
                let mut seen = std::collections::HashSet::new();
                for by in [1, -1] { for _ in 0..90 { d.step(by, false, &mut s, &mut c, &mut t); d.step(by, true, &mut s, &mut c, &mut t); seen.insert(d.at); } }
                assert!(seen.len() > 1, "{p:?} from {first}");
            }
            // the best of everything for the money it says
            for (p, _, list) in SHELF.iter().filter(|p| fits(k, p.0)) {
                d.act(Do::Go(Page::Part(*p)), &mut s, &mut c, &mut t);
                let i = find(&d, &s, &c, Do::Choice(*p, list.len() as u8 - 1));
                d.click(i, &mut s, &mut c, &mut t);
                let (before, says) = (s.money, d.rows(&s, &c)[i].right.clone());
                d.act(Do::Pay, &mut s, &mut c, &mut t);
                assert_eq!(som(before - s.money), says);
            }
        }
    }
}
