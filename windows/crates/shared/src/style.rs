//! Tuning: how one vehicle differs from the others of its model. The places in the lists are those of the browser game's garage (`save.js`, `power.js`),
//! and a look is written in the same way there: `#c81e1e/`, a digit for each of the first six parts, the number plate.

use crate::physics::{Entry, Spec};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Part { Finish, Rim, RimColour, Tint, Ride, Spoiler, Engine, Tyres, Armour }
pub const PARTS: usize = 9;
/// So many of them can be seen from outside
pub const SEEN: usize = 6;
/// How many choices each part has
pub const CHOICES: [u8; PARTS] = [4, 7, 8, 4, 4, 4, 5, 4, 4];

const ENGINE: [f64; 5] = [1.0, 1.12, 1.25, 1.4, 1.6];
const GRIP: [f64; 4] = [1.0, 1.05, 1.11, 1.18];
const BRAKE: [f64; 4] = [1.0, 1.08, 1.18, 1.3];
/// Share of every loss in a crash that stronger bodywork takes away
const ARMOUR: [f32; 4] = [0.0, 0.15, 0.3, 0.45];
/// How far the body comes down, metres
const DROP: [f64; 4] = [0.0, 0.022, 0.042, 0.062];
pub const REGIONS: [&str; 14] = ["01", "10", "20", "25", "30", "40", "50", "60", "70", "75", "80", "85", "90", "95"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Style { pub colour: [u8; 3], pub parts: [u8; PARTS], /// 01A123BC, or 01123ABC for a firm
    pub plate: [u8; 8] }

impl std::ops::Index<Part> for Style { type Output = u8; fn index(&self, p: Part) -> &u8 { &self.parts[p as usize] } }
impl std::ops::IndexMut<Part> for Style { fn index_mut(&mut self, p: Part) -> &mut u8 { &mut self.parts[p as usize] } }

/// An Uzbek number: a region code that exists, and one of the two orders of letters and digits
pub fn plate_ok(p: &[u8]) -> bool {
    let is = |s: &str| s.bytes().zip(p).all(|(k, c)| if k == b'0' { c.is_ascii_digit() } else { c.is_ascii_uppercase() });
    p.len() == 8 && REGIONS.iter().any(|r| r.as_bytes() == &p[..2]) && (is("00A000AA") || is("00000AAA"))
}

impl Style {
    pub fn plate(&self) -> &str { std::str::from_utf8(&self.plate).unwrap_or("") }
    /// 01 A 123 BC
    pub fn plate_spaced(&self) -> String {
        let p = self.plate();
        if p.len() != 8 { return String::new(); }
        if self.plate[2].is_ascii_digit() { format!("{} {} {}", &p[..2], &p[2..5], &p[5..]) } else { format!("{} {} {} {}", &p[..2], &p[2..3], &p[3..6], &p[6..]) }
    }
    /// Without engine, tyres and armour
    pub fn code(&self) -> String {
        let [r, g, b] = self.colour;
        format!("#{r:02x}{g:02x}{b:02x}/{}{}", self.parts[..SEEN].iter().map(|p| (b'0' + p) as char).collect::<String>(), self.plate())
    }
    /// Reads any text; whatever is wrong in it becomes white, untuned, or no plate
    pub fn read(code: &str) -> Style {
        let b = code.as_bytes();
        let hex = |i: usize| b.get(i..i + 2).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        let colour = if b.first() == Some(&b'#') && let (Some(r), Some(g), Some(c)) = (hex(1), hex(3), hex(5)) { [r, g, c] } else { [0xe6, 0xe6, 0xe4] };
        let mut s = Style { colour, ..Style::default() };
        if b.get(7) != Some(&b'/') { return s; }
        for i in 0..SEEN { s.parts[i] = b.get(8 + i).filter(|c| c.is_ascii_digit()).map_or(0, |c| (c - b'0').min(CHOICES[i] - 1)); }
        if let Some(p) = b.get(8 + SEEN..).filter(|p| plate_ok(p)) { s.plate.copy_from_slice(p); }
        s
    }
    pub fn armour(&self) -> f32 { ARMOUR[self[Part::Armour] as usize] }
    pub fn drop(&self) -> f32 { DROP[self[Part::Ride] as usize] as f32 }

    pub fn to_bytes(&self) -> [u8; 16] {
        let mut o = [0; 16];
        o[..3].copy_from_slice(&self.colour);
        for (i, p) in self.parts.iter().enumerate() { o[3 + i / 2] |= p << (i % 2 * 4); }
        o[8..].copy_from_slice(&self.plate);
        o
    }
    pub fn from_bytes(b: &[u8; 16]) -> Style {
        let plate: [u8; 8] = std::array::from_fn(|i| b[8 + i]);
        Style { colour: [b[0], b[1], b[2]], parts: std::array::from_fn(|i| (b[3 + i / 2] >> (i % 2 * 4) & 15).min(CHOICES[i] - 1)), plate: if plate_ok(&plate) { plate } else { [0; 8] } }
    }
}

/// How a tuned vehicle drives. Each set of levels is worked out once and kept: there are few of them
pub fn tuned(e: &'static Entry, s: &Style) -> &'static Spec {
    static ALL: LazyLock<Mutex<HashMap<(&'static str, [u8; 3]), &'static Spec>>> = LazyLock::new(Mutex::default);
    let levels = [s[Part::Engine], s[Part::Tyres], s[Part::Ride]];
    if levels == [0; 3] { return &e.spec; }
    ALL.lock().unwrap_or_else(|e| e.into_inner()).entry((&e.id, levels)).or_insert_with(|| {
        let mut n = e.spec.clone();
        let (k, g, b) = (ENGINE[levels[0] as usize], GRIP[levels[1] as usize], BRAKE[levels[1] as usize]);
        n.peak_torque *= k;
        n.converter *= k;
        for c in &mut n.curve { c.1 *= k; }
        if let Some(m) = &mut n.electric { m.0 *= k; }
        n.mu *= g;
        n.brake_torque *= b;
        n.handbrake_torque *= b;
        n.drop = DROP[levels[2] as usize];
        Box::leak(Box::new(n))
    })
}

/// Numbers for the screen
pub struct Figures { pub hp: f64, pub kmh: f64, pub per_ton: f64, pub grip: f64 }
pub fn figures(s: &Spec) -> Figures {
    let turn = std::f64::consts::PI / 30.0;
    let watt = s.electric.map_or_else(|| s.curve.iter().map(|(r, t)| r * turn * t).fold(0.0, f64::max), |e| e.0);
    let mut v = 80.0;
    for _ in 0..40 { v = 140f64.min(watt * s.efficiency * 0.9 / (0.5 * 1.2 * s.drag_area * v * v + s.rolling * s.mass * 9.81)) * 0.5 + v * 0.5; }
    let gear = s.gears.iter().copied().fold(f64::MAX, f64::min) * s.final_drive;
    let most = s.electric.map_or(s.cut, |e| e.1) * turn / gear * s.wheel_radius;
    Figures { hp: watt / 735.5, kmh: v.min(most) * 3.6, per_ton: watt / 735.5 / (s.mass / 1000.0), grip: s.mu }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::{CARS, Car, Controls, Hit, Surface, World, car};

    struct Flat;
    impl World for Flat {
        fn height_at(&self, _: f64, _: f64, _: f64) -> f64 { 0.0 }
        fn collide(&self, _: f64, _: f64, _: f64, _: f64) -> Option<Hit> { None }
        fn surface_at(&self, _: f64, _: f64, _: f64) -> Surface { Surface::Asphalt }
    }
    fn with(p: Part, n: u8) -> Style { let mut s = Style::default(); s[p] = n; s }

    #[test]
    fn looks_can_be_written_and_read() {
        let s = Style::read("#c81e1e/235132" .to_string().as_str());
        assert_eq!((s.colour, &s.parts[..SEEN], s.plate()), ([0xc8, 0x1e, 0x1e], &[2, 3, 5, 1, 3, 2][..], "\0\0\0\0\0\0\0\0"));
        let s = Style::read("#c81e1e/23513201A123BC");
        assert_eq!((s.code().as_str(), s.plate_spaced().as_str()), ("#c81e1e/23513201A123BC", "01 A 123 BC"));
        assert_eq!(Style::from_bytes(&s.to_bytes()), s);
        for bad in ["", "#", "red", "#c81e1", "#ёжик", "#c81e1e/999999", "#c81e1e/00000002A123BC", "#c81e1e/000000ZZZZZZZZ"] { let s = Style::read(bad); assert!(s.plate == [0; 8] && s.parts.iter().zip(CHOICES).all(|(p, n)| *p < n), "{bad}"); }
        assert_eq!(Style::from_bytes(&[255; 16]).plate, [0; 8]);
        assert!(plate_ok(b"95123ABC") && !plate_ok(b"96123ABC") && !plate_ok(b"01A12BC") && !plate_ok(b"01a123BC"));
    }

    /// Metres a second after ten seconds of full throttle, and metres to stand still from there
    fn run(e: &'static Entry, s: &Style) -> (f64, f64) {
        let mut c = Car::new(&Flat, tuned(e, s), 0.0, 0.0, 0.0);
        for _ in 0..600 { c.step(&Flat, 1.0 / 60.0, &Controls { throttle: 1.0, ..Default::default() }); }
        let top = c.speed();
        while c.speed() > 25.0 { c.step(&Flat, 1.0 / 60.0, &Controls { brake: 1.0, ..Default::default() }); }
        let from = c.p[2];
        while c.speed() > 0.5 { c.step(&Flat, 1.0 / 60.0, &Controls { brake: 1.0, ..Default::default() }); }
        (top, c.p[2] - from)
    }
    #[test]
    fn a_stronger_engine_pulls_and_better_tyres_hold() {
        for id in ["cobalt", "semurg", "yashin"] {
            let plain = run(car(id), &Style::default());
            let (engine, tyres) = (run(car(id), &with(Part::Engine, 4)), run(car(id), &with(Part::Tyres, 3)));
            println!("{id}: {plain:.1?}, engine {engine:.1?}, tyres {tyres:.1?}");
            assert!(engine.0 > plain.0 * 1.05 && tyres.1 < plain.1 * 0.97, "{id}");
        }
        let f = figures(&car("cobalt").spec);
        println!("cobalt {:.0} hp, {:.0} km/h", f.hp, f.kmh);
        assert!((90.0..125.0).contains(&f.hp) && (150.0..200.0).contains(&f.kmh));
    }
    #[test]
    fn a_lowered_car_stands_lower_and_stays_calm() {
        for e in CARS.iter().filter(|e| e.spec.bike.is_none()) {
            let stand = |s: &Style| { let mut c = Car::new(&Flat, tuned(e, s), 0.0, 0.0, 0.0); let first = c.origin()[1]; for _ in 0..180 { c.step(&Flat, 1.0 / 60.0, &Controls { handbrake: 1.0, ..Default::default() }); } (first, c.origin()[1], c.wheel_centre(0)[1] + c.origin()[1]) };
            let (a, b) = (stand(&Style::default()), stand(&with(Part::Ride, 3)));
            assert!((a.1 - b.1 - 0.062).abs() < 0.004 && (b.0 - b.1).abs() < 0.03 && (a.2 - b.2).abs() < 0.004, "{}: {a:?} {b:?}", e.id);
        }
    }
}
