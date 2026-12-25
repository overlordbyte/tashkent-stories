//! Which symbols and names have room on the big map. Everything is in points of the interface, measured from the middle of the picture.
//! What was already there goes first, so that names do not jump about while the map moves.

use super::data::Street;
use super::icons::{ALL, Icon};
use bevy::prelude::*;
use std::collections::HashMap;

/// A symbol on the big map. `size` of 1 is the usual one
#[derive(Clone, Debug)]
pub struct Spot { pub at: Vec2, pub name: String, pub icon: Icon, pub colour: u32 }

/// `mid` in metres, `s` points for a metre, `half` how far names are worth a place
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sight { pub mid: Vec2, pub s: f32, pub half: Vec2 }
impl Sight {
    pub fn on(&self, w: Vec2) -> Vec2 { (w - self.mid) * self.s }
    fn sees(&self, p: Vec2, more: f32) -> bool { p.x.abs() < self.half.x + more && p.y.abs() < self.half.y + more }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Written { pub street: u16, pub line: u16, /// metres along the line
    pub d: f32, pub at: Vec2, pub turn: f32, pub size: f32 }
#[derive(Default)]
pub struct Put { pub streets: Vec<Written>, /// which spot, and where its name stands beside it
    pub spots: Vec<(usize, Option<Vec2>)>, sides: HashMap<String, usize> }

pub const NAME: f32 = 14.0;
/// Radius of a symbol
pub const DISC: f32 = 11.0;
/// Hundredths of the size of the font for the letters from space to ~ (Golos Text)
const WIDE: [u8; 95] = [25, 30, 39, 68, 64, 84, 67, 22, 38, 38, 45, 55, 30, 38, 30, 48, 62, 48, 58, 58, 61, 58, 60, 53, 61, 60, 30, 30, 55, 55, 55, 51, 102, 67, 67, 68, 70, 61, 60, 70, 76, 31, 56, 69, 57, 86, 76, 74, 66, 74, 68, 64, 62, 73, 67, 96, 66, 64, 60, 38, 48, 38, 55, 50, 26, 56, 62, 55, 62, 58, 36, 62, 62, 27, 27, 56, 32, 88, 62, 60, 62, 62, 39, 53, 40, 60, 56, 81, 55, 56, 51, 38, 34, 38, 55];
pub fn width(t: &str, size: f32) -> f32 { t.chars().map(|c| match c as u32 { c @ 32..127 => WIDE[c as usize - 32] as f32, 0x2018 | 0x2019 => 30.0, 0x201c | 0x201d => 49.0, _ => 62.0 }).sum::<f32>() * size / 100.0 }

/// From which zoom on a street of rank 0 .. 6 has its name, and how large that is
const FROM: [f32; 7] = [9.0, 1.3, 0.8, 0.36, 0.2, 0.0, 0.0];
fn letters(rank: u8) -> f32 { match rank { 5.. => 14.0, 3 | 4 => 13.0, _ => 12.0 } }
/// On a map everybody knows that it is a street
pub fn short(name: &str) -> &str { let n = [" shoh ko‘chasi", " nom. ko‘chasi", " ko‘chasi"].iter().find_map(|e| name.strip_suffix(e)).unwrap_or(name); if n.ends_with("o‘tish") || n.ends_with("otish") || n.ends_with("tor") || n.ends_with("berk") || n.chars().count() < 3 { name } else { n } }

/// Circles in squares, so that nothing is written over something else
#[derive(Default)]
struct Room(HashMap<(i32, i32), Vec<Vec3>>);
impl Room {
    fn cell(p: Vec2) -> (i32, i32) { ((p.x / 32.0).floor() as i32, (p.y / 32.0).floor() as i32) }
    fn free(&self, p: Vec2, r: f32) -> bool { let (i, j) = Room::cell(p); (-1..2).all(|a| (-1..2).all(|b| self.0.get(&(i + a, j + b)).is_none_or(|l| l.iter().all(|c| c.xy().distance_squared(p) >= (c.z + r) * (c.z + r))))) }
    /// A strip `long` with half the height `r`; true if there was room
    fn take(&mut self, mid: Vec2, turn: f32, long: f32, r: f32, force: bool) -> bool {
        let n = (long / r / 1.4).ceil().max(1.0) as i32;
        let along = Vec2::from_angle(turn);
        let all = move || (0..=n).map(move |i| mid + along * (i as f32 / n as f32 - 0.5) * (long - r).max(0.0));
        if !force && !all().all(|p| self.free(p, r)) { return false; }
        for p in all() { self.0.entry(Room::cell(p)).or_default().push(p.extend(r)); }
        true
    }
}

/// The name of this street here, if it is straight enough for it
fn fits(v: &Sight, list: &[Street], (street, line): (usize, usize), d: f32) -> Option<Written> {
    let q = &list[street];
    let l = &q.lines[line];
    let size = letters(q.rank);
    let need = (width(short(&q.name), size) + 8.0) / v.s;
    if d < need / 2.0 || d > l.length() - need / 2.0 { return None; }
    let (m, a, b) = (l.on(d), l.on(d - need / 2.0), l.on(d + need / 2.0));
    if !v.sees(v.on(m), 0.0) || ((a + b) / 2.0).distance(m) * v.s > 5.0 || a.distance(b) < need * 0.96 { return None; }
    let turn = (b - a).to_angle();
    Some(Written { street: street as u16, line: line as u16, d, at: m, turn: turn - std::f32::consts::PI * (turn / std::f32::consts::PI).round(), size })
}

pub fn place(v: Sight, spots: &[Spot], streets: &[Street], was: &Put) -> Put {
    let (mut room, mut put) = (Room::default(), Put::default());
    let mut order: Vec<(usize, usize)> = spots.iter().enumerate().map(|(i, s)| (ALL.iter().position(|a| *a == s.icon).unwrap_or(99), i)).collect();
    order.sort();
    for (_, i) in order {
        let (s, p) = (&spots[i], v.on(spots[i].at));
        let [from, _] = s.icon.from();
        if v.s < from || !v.sees(p, 30.0) { continue; }
        // what moves or was asked for is always there; the rest needs a free place
        let force = matches!(s.icon, Icon::Me | Icon::Mark | Icon::Goal | Icon::Job | Icon::Giver | Icon::Police | Icon::Friend);
        if room.take(p, 0.0, 0.0, DISC, force) { put.spots.push((i, None)); }
    }
    for (i, side) in &mut put.spots {
        let (s, p) = (&spots[*i], v.on(spots[*i].at));
        if s.name.is_empty() || v.s < s.icon.from()[1] { continue; }
        let w = width(&s.name, NAME);
        let sides = [Vec2::new(0.0, 21.0), Vec2::new(0.0, -21.0), Vec2::new(w / 2.0 + 16.0, 0.0), Vec2::new(-w / 2.0 - 16.0, 0.0)];
        let first = was.sides.get(&s.name).copied().unwrap_or(0);
        if let Some(k) = [first, 0, 1, 2, 3].into_iter().find(|k| room.take(p + sides[*k], 0.0, w, 8.0, false)) { *side = Some(sides[k]); put.sides.insert(s.name.clone(), k); }
    }
    let gap = 420.0 / v.s;
    let mut put_in = |w: Written, list: &mut Vec<Written>| if list.iter().all(|o| o.street != w.street || o.at.distance(w.at) > gap) && room.take(v.on(w.at), w.turn, width(short(&streets[w.street as usize].name), w.size), w.size * 0.62, false) { list.push(w); };
    for o in &was.streets { if v.s >= FROM[streets[o.street as usize].rank.min(6) as usize] && let Some(w) = fits(&v, streets, (o.street as usize, o.line as usize), o.d) { put_in(w, &mut put.streets); } }
    for r in (1..=6).rev() {
        if v.s < FROM[r] { continue; }
        for (i, q) in streets.iter().enumerate().filter(|q| q.1.rank.min(6) as usize == r) {
            let need = (width(short(&q.name), letters(q.rank)) + 8.0) / v.s;
            for (j, l) in q.lines.iter().enumerate() {
                let (a, b) = (v.on(l.low), v.on(l.high));
                if l.length() < need || a.x > v.half.x || a.y > v.half.y || b.x < -v.half.x || b.y < -v.half.y { continue; }
                // the same places at every zoom of one doubling
                let step = (need / 4.0).max(40.0 / v.s).log2().ceil().exp2();
                let mut d = step;
                while d < l.length() { if let Some(w) = fits(&v, streets, (i, j), d) { put_in(w, &mut put.streets); } d += step; }
                if l.length() < step * 2.0 && let Some(w) = fits(&v, streets, (i, j), l.length() / 2.0) { put_in(w, &mut put.streets); }
            }
        }
    }
    put
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atlas::data::{Way, open};

    fn overlap(v: &Sight, streets: &[Street], put: &Put) -> usize {
        let boxes: Vec<(Vec2, Vec2, f32)> = put.streets.iter().map(|w| (v.on(w.at), Vec2::from_angle(w.turn), width(short(&streets[w.street as usize].name), w.size))).collect();
        let points = |b: &(Vec2, Vec2, f32)| { let b = *b; (0..=20).map(move |i| b.0 + b.1 * b.2 * (i as f32 / 20.0 - 0.5)) };
        (0..boxes.len()).flat_map(|i| (0..i).map(move |j| (i, j))).filter(|(i, j)| points(&boxes[*i]).any(|p| points(&boxes[*j]).any(|q| p.distance(q) < 9.0))).count()
    }

    #[test]
    fn names_have_room_at_every_zoom() {
        let o = open();
        let spots: Vec<Spot> = o.places.iter().map(|k| Spot { at: k.at, name: k.name.clone(), icon: k.icon, colour: 0 }).collect();
        let (mut was, mut most) = (Put::default(), 0);
        for (i, s) in [0.14f32, 0.2, 0.4, 0.8, 1.5, 3.0, 5.0].into_iter().enumerate() {
            let v = Sight { mid: Vec2::new(-300.0 + i as f32 * 90.0, 100.0), s, half: Vec2::new(1300.0, 600.0) };
            let t = std::time::Instant::now();
            let put = place(v, &spots, &o.streets, &was);
            println!("{s}: {} streets, {} symbols, {} with names, {:.1} ms", put.streets.len(), put.spots.len(), put.spots.iter().filter(|p| p.1.is_some()).count(), t.elapsed().as_secs_f32() * 1e3);
            assert_eq!(overlap(&v, &o.streets, &put), 0, "at {s}");
            most = most.max(put.streets.len());
            // the same view again: nothing jumps
            let again = place(v, &spots, &o.streets, &put);
            assert_eq!((again.streets.len(), &again.spots), (put.streets.len(), &put.spots));
            was = put;
        }
        assert!((40..super::super::page::WORDS).contains(&most), "{most}");
    }
    #[test]
    fn names_stay_while_the_map_moves() {
        let o = open();
        let v = |x| Sight { mid: Vec2::new(x, 0.0), s: 1.0, half: Vec2::new(1000.0, 560.0) };
        let a = place(v(0.0), &[], &o.streets, &Put::default());
        let b = place(v(60.0), &[], &o.streets, &a);
        let kept = a.streets.iter().filter(|w| v(60.0).on(w.at).x > -999.0).all(|w| b.streets.contains(w));
        assert!(kept && !a.streets.is_empty());
    }
    #[test]
    fn a_short_or_crooked_street_has_no_name() {
        let line = |p: &[[f32; 2]]| vec![Street { name: "Navoiy ko‘chasi".into(), rank: 4, lines: vec![Way::new(p.iter().map(|p| Vec2::from(*p)).collect())] }];
        let v = Sight { mid: Vec2::ZERO, s: 1.0, half: Vec2::splat(500.0) };
        let n = |s: &[Street]| place(v, &[], s, &Put::default()).streets.len();
        assert_eq!((n(&line(&[[-20.0, 0.0], [20.0, 0.0]])), n(&line(&[[-90.0, 0.0], [90.0, 0.0]]))), (0, 1));
        assert_eq!(n(&line(&[[-30.0, 0.0], [0.0, 30.0], [30.0, 0.0], [0.0, -30.0], [-30.0, 0.0]])), 0);
        // read from the left, whichever way the street was drawn
        assert!(place(v, &[], &line(&[[90.0, 1.0], [-90.0, 0.0]]), &Put::default()).streets[0].turn.abs() < 0.1);
    }
    #[test]
    fn short_names() { assert_eq!([short("Amir Temur shoh ko‘chasi"), short("Mirobod 2-o‘tish ko‘chasi"), short("Farg‘ona yo‘li")], ["Amir Temur", "Mirobod 2-o‘tish ko‘chasi", "Farg‘ona yo‘li"]); }
}
