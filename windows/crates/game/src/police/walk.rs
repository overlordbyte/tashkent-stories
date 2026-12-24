//! An officer on foot: goes to a point and finds the way round the cars that stand in between.

use crate::car::Vehicle;
use crate::city::Town;
use crate::people::{Person, body::{Mode, Pace, Want}};
use bevy::math::DVec3;
use bevy::prelude::*;
use shared::physics::World as _;

/// An officer whom this game moves
#[derive(Component, Default)]
pub struct Officer { pub number: u16, way: Option<Vec2>, look: f32, stuck: f32, side: f32, dodge: f32 }
impl Officer { pub fn new(number: u16) -> Officer { Officer { number, ..default() } } }

/// Keeps this far from the bodies of cars, and passes corners a little wider
const CLEAR: f32 = 0.29;
const WIDE: f32 = 0.36;

pub fn flat(v: DVec3) -> Vec2 { Vec2::new(v.x as f32, v.z as f32) }
pub fn gap(a: DVec3, b: DVec3) -> f32 { let d = (a - b).as_vec3(); if d.y.abs() > 3.0 { 60.0 + d.xz().length() } else { d.xz().length() } }

/// A car as a box on the ground, with some room around it
struct Block { mid: Vec2, turn: Vec2, w: f32, l: f32, half: Vec2 }
impl Block {
    fn new(c: &Vehicle, origin: DVec3) -> Block {
        let (s, k) = c.heading.sin_cos();
        Block { mid: flat(c.place - origin) + Vec2::new(s, k) * c.mid, turn: Vec2::new(s, k), w: 0.0, l: 0.0, half: Vec2::new(c.size.x, c.size.y) / 2.0 }
    }
    fn local(&self, p: Vec2) -> Vec2 { let d = p - self.mid; Vec2::new(d.x * self.turn.y - d.y * self.turn.x, d.x * self.turn.x + d.y * self.turn.y) }
    /// Metres outside the body itself
    fn free(&self, p: Vec2) -> f32 { let q = self.local(p).abs() - self.half; q.x.max(q.y) }
    /// Whether the straight way between two points goes through it
    fn cuts(&self, a: Vec2, b: Vec2) -> bool {
        let (a, b, h) = (self.local(a), self.local(b), Vec2::new(self.w, self.l));
        let (mut from, mut to, d) = (0.0f32, 1.0f32, b - a);
        for i in 0..2 {
            if d[i].abs() < 1e-6 { if a[i].abs() >= h[i] { return false; } continue; }
            let (p, q) = ((-h[i] - a[i]) / d[i], (h[i] - a[i]) / d[i]);
            from = from.max(p.min(q));
            to = to.min(p.max(q));
        }
        to - from > 1e-3
    }
}

/// The first corner of the shortest way round all cars, or None when nothing is in the way. `free` tells whether somebody can stand there
fn round(me: Vec2, goal: Vec2, mut blocks: Vec<Block>, free: impl Fn(Vec2) -> bool) -> Option<Vec2> {
    let mut corners = Vec::new();
    for b in &mut blocks {
        let m = CLEAR.min(b.free(me) - 0.02).min(b.free(goal) - 0.02).max(0.0);
        (b.w, b.l) = (b.half.x + m, b.half.y + m);
        for (i, j) in [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)] {
            let (x, z) = (i * (b.half.x + WIDE), j * (b.half.y + WIDE));
            corners.push(b.mid + Vec2::new(x * b.turn.y + z * b.turn.x, z * b.turn.y - x * b.turn.x));
        }
    }
    let open = |a: Vec2, b: Vec2| !blocks.iter().any(|k| k.cuts(a, b));
    if open(me, goal) { return None; }
    corners.retain(|p| !blocks.iter().any(|b| b.free(*p) < CLEAR) && free(*p));
    // from the goal back to him over the corners
    let mut left: Vec<(Vec2, f32)> = corners.into_iter().map(|p| (p, if open(p, goal) { p.distance(goal) } else { f32::MAX })).collect();
    let (mut best, mut cost) = (None, f32::MAX);
    while let Some(i) = (0..left.len()).min_by(|a, b| left[*a].1.total_cmp(&left[*b].1)) {
        let (p, d) = left.swap_remove(i);
        if d >= cost || d == f32::MAX { break; }
        let a = p.distance(me);
        if a > 0.04 && d + a < cost && open(me, p) { cost = d + a; best = Some(p); }
        for q in &mut left { let v = d + p.distance(q.0); if v < q.1 && open(p, q.0) { q.1 = v; } }
    }
    best
}

impl Officer {
    /// One step towards `goal`; stands and turns to `face` once closer than `stop`. Returns how far it still is
    pub fn follow(&mut self, dt: f32, p: &mut Person, goal: DVec3, pace: Pace, stop: f32, face: Option<f32>, look_at: Option<DVec3>, cars: &[Vehicle], town: &Town) -> f32 {
        let me = p.body.place;
        let to = flat(goal - me);
        let d = to.length();
        p.want = Want { face, look_at, ..default() };
        if d < stop || !p.body.alive || p.body.mode != Mode::Walk { return d; }
        self.look -= dt;
        if self.look <= 0.0 || self.way.is_some_and(|w| w.distance(flat(me)) < 0.22) {
            self.look = 0.2;
            let near = cars.iter().filter(|c| gap(c.place, me) < 14.0 && c.speed.length() < 3.0).map(|c| Block::new(c, me)).collect();
            self.way = round(Vec2::ZERO, to, near, |q| town.city.collide(me.x + q.x as f64, me.z + q.y as f64, 0.27, me.y + 0.9).is_none()).map(|w| w + flat(me));
        }
        let mut pace = pace;
        let mut go = to / d.max(1e-3);
        if let Some(w) = self.way { go = (w - flat(me)).normalize_or(go); if pace == Pace::Sprint { pace = Pace::Run; } }
        // held up by something that cannot be seen from here: a few steps sideways
        if p.body.speed < 1.0 && d > stop + 0.5 { self.stuck += dt; if self.stuck > 0.9 { (self.stuck, self.dodge) = (0.0, 0.9); self.side = if self.side > 0.0 { -1.0 } else { 1.0 }; } } else { self.stuck = 0.0; }
        self.dodge -= dt;
        if self.dodge > 0.0 { go = go * 0.25 + Vec2::new(go.y, -go.x) * self.side; }
        p.want = Want { go: go * ((d - stop) * 0.9 + 0.35).clamp(0.0, 1.0), pace, face: None, look_at, jump: false };
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn car(x: f64, z: f64, heading: f32) -> Vehicle { Vehicle { place: DVec3::new(x, 0.0, z), heading, speed: Vec3::ZERO, size: Vec3::new(1.7, 4.5, 1.5), mid: 0.0 } }

    /// From one side of a row of cars to the other without touching any
    #[test]
    fn goes_round_cars() {
        let cars = [car(3.0, 0.0, 0.0), car(3.2, 5.0, 0.1), car(6.0, 1.0, 1.2)];
        let (mut me, goal) = (Vec2::ZERO, Vec2::new(10.0, 1.0));
        let mut long = 0.0;
        for _ in 0..4000 {
            if me.distance(goal) < 0.1 { break; }
            let to = round(me, goal, cars.iter().map(|c| Block::new(c, DVec3::ZERO)).collect(), |_| true).unwrap_or(goal);
            me += (to - me).clamp_length_max(0.02);
            long += 0.02;
            for c in &cars { assert!(Block::new(c, DVec3::ZERO).free(me) > 0.2, "walks into a car at {me}"); }
        }
        assert!(me.distance(goal) < 0.1 && long < 18.0, "{me} after {long} m");
        assert!(round(Vec2::ZERO, Vec2::new(0.0, 9.0), vec![Block::new(&cars[0], DVec3::ZERO)], |_| true).is_none());
    }
}
