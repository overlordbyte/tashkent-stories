//! Which cars the player owns, how they are tuned and what things cost, after `save.js` and `prices.js` of the browser game's garage.
//! It is kept beside the money in `missions/save.rs`, in the shape the site uses, so that a purchase and its price are always saved together.

use crate::car::{KINDS, colour, kind};
use crate::missions::save::Save;
use serde::{Deserialize, Serialize};
use shared::style::{CHOICES, PARTS, Part, REGIONS, SEEN, Style, plate_ok};

/// What each choice costs, in so‘m. Taking something off is free
pub const PRICES: [&[u64]; PARTS] = [
    &[0, 60000, 120000, 400000], &[0, 250000, 300000, 350000, 450000, 600000, 700000], &[0, 60000, 60000, 60000, 60000, 60000, 60000, 60000],
    &[0, 50000, 80000, 120000], &[0, 150000, 250000, 400000], &[0, 120000, 250000, 450000],
    &[0, 400000, 900000, 1800000, 3500000], &[0, 300000, 700000, 1400000], &[0, 400000, 1000000, 2000000],
];
pub const PAINT: u64 = 80000;
pub const PLATE: u64 = 500000;
pub const MOST: usize = 40;

/// What a new one costs. The four that came first have their prices here, the others in cars.json
pub fn price(kind: u8) -> u64 {
    let e = KINDS[kind as usize].entry;
    match e.id.as_str() { "tico" => 1500000, "nexia" => 3500000, "cobalt" => 6000000, "bus" => 18000000, _ => e.price as u64 }
}
/// The papers for a car from the street cost a fifth of a new one
pub fn papers(kind: u8) -> u64 { price(kind) / 5 }

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Got { Gift, Street, #[default] #[serde(other)] Shop }

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Own {
    pub id: String, model: String, #[serde(default)] got: Got, #[serde(default)] code: String,
    #[serde(default)] engine: u8, #[serde(default)] tyres: u8, #[serde(default)] armor: u8,
}
impl Own {
    fn new(n: u32, kind: u8, got: Got, style: Style) -> Own {
        let mut o = Own { id: format!("c{n}"), model: KINDS[kind as usize].entry.id.clone(), got, code: String::new(), engine: 0, tyres: 0, armor: 0 };
        o.wear(&style);
        o
    }
    /// For trying the game out: a car that nobody bought
    pub fn trial(kind: u8) -> Own { Own::new(0, kind, Got::Gift, Style { colour: paint_of(kind, crate::car::OWN_COLOUR), plate: *b"01A777AA", ..Style::default() }) }
    pub fn kind(&self) -> u8 { kind(&self.model) }
    pub fn style(&self) -> Style {
        let mut s = Style::read(&self.code);
        for (p, v) in [(Part::Engine, self.engine), (Part::Tyres, self.tyres), (Part::Armour, self.armor)] { s[p] = v.min(CHOICES[p as usize] - 1); }
        s
    }
    pub fn wear(&mut self, s: &Style) { (self.code, self.engine, self.tyres, self.armor) = (s.code(), s[Part::Engine], s[Part::Tyres], s[Part::Armour]); }
    /// The least it must have cost. Paint and plates do not count, because an earlier colour cannot be seen
    fn worth(&self) -> u64 {
        let s = self.style();
        let bought = match self.got { Got::Gift => 0, Got::Street => papers(self.kind()), Got::Shop => price(self.kind()) };
        bought + PRICES.iter().zip(s.parts).map(|(p, n)| p[n as usize]).sum::<u64>()
    }
    /// Always below its worth, so buying and selling never makes money
    pub fn resale(&self) -> u64 { (self.worth() * 6 / 10 + 500) / 1000 * 1000 }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Keep { v: u32, /// rises with every purchase
    n: u64, /// the car that comes when called
    pub now: String, pub cars: Vec<Own> }
impl Default for Keep {
    /// Every player begins with a white Cobalt
    fn default() -> Self { Keep { v: 1, n: 0, now: "c1".into(), cars: vec![Own::new(1, kind("cobalt"), Got::Gift, Style { plate: any_plate(), ..Style::read("") })] } }
}

fn dice() -> impl FnMut(usize) -> usize {
    use std::hash::{BuildHasher, Hasher};
    let mut x = std::collections::hash_map::RandomState::new().build_hasher().finish() | 1;
    move |n| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x >> 24) as usize % n }
}
/// An Uzbek number as one meets them in Tashkent: mostly 01, some 10, now and then another region
pub fn any_plate() -> [u8; 8] {
    const L: &[u8] = b"ABCDEFGHJKLMNOPQRSTUVXYZ";
    let mut r = dice();
    let region = match r(100) { 0..58 => "01", 58..74 => "10", _ => REGIONS[2 + r(REGIONS.len() - 2)] }.as_bytes();
    let n = 1 + r(999);
    [region[0], region[1], L[r(24)], b'0' + (n / 100) as u8, b'0' + (n / 10 % 10) as u8, b'0' + (n % 10) as u8, L[r(24)], L[r(24)]]
}
pub fn paint_of(kind: u8, n: u8) -> [u8; 3] { let [_, r, g, b] = colour(kind, n).to_be_bytes(); [r, g, b] }

impl Keep {
    /// Reads whatever stands in the file. A bad car is left out and a bad part becomes a good one; without any car the garage begins anew
    pub fn from_json(v: serde_json::Value) -> Keep {
        let (n, now) = (v["n"].as_u64().unwrap_or(0), v["now"].as_str().unwrap_or("").to_string());
        let mut cars: Vec<Own> = Vec::new();
        for c in v["cars"].as_array().into_iter().flatten() {
            let Ok(mut c) = serde_json::from_value::<Own>(c.clone()) else { continue };
            let good = c.id.strip_prefix('c').is_some_and(|n| n.len() < 8 && !n.starts_with('0') && n.parse::<u32>().is_ok());
            if cars.len() >= MOST || !good || cars.iter().any(|o| o.id == c.id) || !KINDS.iter().any(|k| k.entry.id == c.model) { continue; }
            if c.got == Got::Gift && !(c.id == "c1" && c.model == "cobalt") { c.got = Got::Shop; }
            let mut s = c.style();
            if !plate_ok(&s.plate) { s.plate = any_plate(); }
            c.wear(&s);
            cars.push(c);
        }
        if cars.is_empty() { return Keep { n, ..Keep::default() }; }
        let now = if cars.iter().any(|c| c.id == now) { now } else { cars[0].id.clone() };
        Keep { v: 1, n, now, cars }
    }
    pub fn get(&self, id: &str) -> Option<&Own> { self.cars.iter().find(|c| c.id == id) }
    /// The car that comes when called
    pub fn own(&self) -> &Own { self.get(&self.now).unwrap_or(&self.cars[0]) }
    fn next(&self) -> u32 { self.cars.iter().filter_map(|c| c.id[1..].parse::<u32>().ok()).max().unwrap_or(0) + 1 }
}

/// Why nothing was bought
#[derive(Debug, PartialEq)]
pub enum No { /// so much is missing
    Money(u64), Full }

/// All of these change money and garage in one go
impl Save {
    fn pay(&mut self, cost: u64, change: impl FnOnce(&mut Keep)) -> Result<(), No> {
        if self.money < cost { return Err(No::Money(cost - self.money)); }
        self.money -= cost;
        if cost > 0 { self.phone.book("Garaj", -(cost as i64)); }
        change(&mut self.garage);
        self.garage.n += 1;
        self.write();
        Ok(())
    }
    fn add(&mut self, cost: u64, kind: u8, got: Got, style: Style) -> Result<String, No> {
        if self.garage.cars.len() >= MOST { return Err(No::Full); }
        let car = Own::new(self.garage.next(), kind, got, style);
        let id = car.id.clone();
        self.pay(cost, |g| g.cars.push(car))?;
        Ok(id)
    }
    /// A new car from the showroom; its id
    pub fn buy(&mut self, kind: u8, colour: [u8; 3]) -> Result<String, No> { self.add(price(kind), kind, Got::Shop, Style { colour, plate: any_plate(), ..Style::default() }) }
    /// Papers for a car that was taken in the street. Its tuning is taken off: nobody paid for it here, and selling it again would make money
    pub fn register(&mut self, kind: u8, style: Style) -> Result<String, No> { self.add(papers(kind), kind, Got::Street, Style { parts: Style::default().parts, ..style }) }
    /// What the owner gets; the last car stays
    pub fn sell(&mut self, id: &str) -> Option<u64> {
        if self.garage.cars.len() < 2 { return None; }
        let sum = self.garage.get(id)?.resale();
        self.garage.cars.retain(|c| c.id != id);
        if self.garage.now == id { self.garage.now = self.garage.cars[0].id.clone(); }
        self.money = self.money.saturating_add(sum);
        self.phone.book("Mashina sotildi", sum as i64);
        self.garage.n += 1;
        self.write();
        Some(sum)
    }
    /// Gives an owned car another look or other parts, for what `cost` says
    pub fn refit(&mut self, id: &str, to: Style) -> Result<u64, No> {
        let Some(cost) = self.garage.get(id).map(|c| cost(&c.style(), &to)) else { return Ok(0) };
        self.pay(cost, |g| if let Some(c) = g.cars.iter_mut().find(|c| c.id == id) { c.wear(&to); })?;
        Ok(cost)
    }
    pub fn take(&mut self, id: &str) { if self.garage.now != id && self.garage.get(id).is_some() { self.garage.now = id.into(); self.write(); } }
}

/// What it costs to turn one look into another. For engine, tyres and armour only the difference to what is there is paid
pub fn cost(from: &Style, to: &Style) -> u64 {
    let mut sum = if from.colour != to.colour { PAINT } else { 0 } + if from.plate != to.plate { PLATE } else { 0 };
    for (i, list) in PRICES.iter().enumerate() {
        let (a, b) = (list[from.parts[i] as usize], list[to.parts[i] as usize]);
        sum += if from.parts[i] == to.parts[i] { 0 } else if i < SEEN { b } else { b.saturating_sub(a) };
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_are_those_of_the_site() {
        let js = include_str!("../../../../../public/city/garage/prices.js");
        let mut n = 0;
        for (id, p) in js.lines().filter_map(|l| l.trim().trim_end_matches(',').split_once(": ")).filter_map(|(a, b)| Some((a, b.parse::<u64>().ok()?))) {
            let Some(k) = KINDS.iter().position(|k| k.entry.id == id) else { continue };
            if KINDS[k].cabin.bike.is_some() { continue; } // the garages here have no lift for motorcycles
            n += 1;
            assert_eq!(price(k as u8), p, "{id}");
        }
        assert_eq!(n, KINDS.iter().filter(|k| !k.entry.police() && k.cabin.bike.is_none()).count()); // a patrol car and the motorcycle are not for sale
        let save = include_str!("../../../../../public/city/garage/save.js");
        for list in PRICES { assert!(save.contains(&format!("[{}]", list.iter().map(u64::to_string).collect::<Vec<_>>().join(", "))), "{list:?}"); }
        assert!(save.contains(&format!("PAINT = {PAINT}, PLATE = {PLATE}, PAPERS = 0.2, RESALE = 0.6, MAX_CARS = {MOST}")));
        assert!(PRICES.iter().zip(CHOICES).all(|(p, n)| p.len() == n as usize));
    }

    #[test]
    fn cars_are_bought_tuned_and_sold() {
        let dir = std::env::temp_dir().join(format!("garage-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Save::read(Some(dir.clone()));
        assert_eq!((s.garage.cars.len(), s.garage.own().kind(), s.garage.own().resale()), (1, kind("cobalt"), 0));
        assert!(plate_ok(&s.garage.own().style().plate) && s.sell("c1").is_none());
        assert_eq!(s.buy(kind("tico"), [1, 2, 3]), Err(No::Money(1500000)));
        s.money = 10_000_000;
        let id = s.buy(kind("tico"), [1, 2, 3]).unwrap();
        assert_eq!((s.money, id.as_str(), s.garage.now.as_str()), (8_500_000, "c2", "c1"));
        s.take(&id);
        let mut look = s.garage.own().style();
        look[Part::Rim] = 3;
        look[Part::Engine] = 2;
        look.colour = [200, 0, 0];
        assert_eq!(s.refit(&id, look), Ok(350000 + 900000 + PAINT));
        look[Part::Engine] = 3;
        assert_eq!(cost(&s.garage.own().style(), &look), 900000); // only what is better than before
        look[Part::Engine] = 0;
        look[Part::Rim] = 0;
        assert_eq!(cost(&s.garage.own().style(), &look), 0);
        let street = s.register(kind("nexia"), Style::read("#111111/00000001A777AA")).unwrap();
        assert_eq!(s.money, 8_500_000 - 1_330_000 - 700_000);
        let tuned = Style { parts: CHOICES.map(|n| n - 1), ..Style::read("#111111/00000001A777AB") };
        let id = s.register(kind("nexia"), tuned).unwrap();
        assert!(s.garage.get(&id).unwrap().resale() <= papers(kind("nexia")), "a friend's tuned car makes no money");
        s.sell(&id);
        // all of it is there again after the game was closed
        let mut t = Save::read(Some(dir.clone()));
        assert_eq!(t, s);
        assert_eq!((t.garage.own().style()[Part::Rim], t.garage.get(&street).unwrap().style().plate()), (3, "01A777AA"));
        assert_eq!(t.sell("c2"), Some((1500000 + 1250000) * 6 / 10));
        assert_eq!((t.garage.now.as_str(), t.garage.cars.len()), ("c1", 2));
        // rubbish in the file: what is good stays, and the money too
        std::fs::write(dir.join("missiyalar.json"), r##"{"money": 77, "garage": {"v": 1, "now": "c9", "cars": [5, {"id": "c3", "model": "nexia", "code": "x", "engine": 99}, {"id": "c3", "model": "tico"}, {"id": "c4", "model": "matiz"}, {"id": "c5", "model": "semurg", "got": "gift"}]}}"##).unwrap();
        let t = Save::read(Some(dir.clone()));
        assert_eq!((t.money, t.garage.cars.len(), t.garage.now.as_str(), t.garage.cars[0].style()[Part::Engine]), (77, 2, "c3", 4));
        assert!(t.garage.cars[1].resale() > 70_000_000 && plate_ok(&t.garage.cars[0].style().plate));
        std::fs::write(dir.join("missiyalar.json"), r#"{"money": 78, "garage": "?"}"#).unwrap();
        assert_eq!((Save::read(Some(dir.clone())).money, Save::read(Some(dir.clone())).garage.cars.len()), (78, 1));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
