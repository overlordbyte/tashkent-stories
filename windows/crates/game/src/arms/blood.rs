//! What blood leaves outside the body, as in `blood.js` of the browser game: a spray, drops that land on the ground or on the wall behind, a trail when badly hurt
//! and a pool under the dead. Marks dry and fade. The player can switch all of it off.

use super::fx::{Fx, Kind, Mark};
use super::paint::{BURN, DROP, POOL, SPLASH};
use super::trace::{What, floor, world};
use crate::city::Town;
use crate::people::{Person, body::Mode};
use bevy::prelude::*;

#[derive(Resource, Default)]
pub struct Blood { pub off: bool, falling: Vec<(f32, Mark)>, hurt: Vec<Hurt>, dying: Vec<(Entity, f32, f32, u8)> }
struct Hurt { who: Entity, t: f32, d: f32, at: Vec3, down: f32, lay: bool }

fn stain(cell: usize, p: Vec3, n: Vec3, up: Vec3, size: f32, wide: f32, life: f32) -> Mark { Mark { kind: Kind::Blood, cell, p: p + n * 0.006, n, up, size, most: size, grow: 0.0, wide, alpha: 0.94, t: 0.0, life } }
fn along(fx: &mut Fx, d: Vec3, n: Vec3) -> Vec3 { let u = d - n * d.dot(n); if u.length_squared() < 1e-4 { fx.across(n) } else { u.normalize() } }

pub fn burn(fx: &mut Fx, town: &Town, p: Vec3, size: f32) {
    let (cell, up) = (BURN + fx.dice.below(3), fx.across(Vec3::Y));
    let at = p.with_y(floor(town, p + Vec3::Y * 0.3) + 0.006);
    fx.mark(Mark { kind: Kind::Burn, cell, p: at, n: Vec3::Y, up, size, most: size, grow: 0.0, wide: 1.0, alpha: 0.85, t: 0.0, life: 70.0 });
}

impl Blood {
    /// A hit at `p` going along `d`; `k` is 1 for a rifle bullet, 0.3 for a cut lip
    pub fn hit(&mut self, fx: &mut Fx, town: &Town, p: Vec3, d: Vec3, k: f32) {
        if self.off { return; }
        let (k, d) = (k.min(2.4), d.normalize_or(Vec3::Y));
        fx.spray(town, p, d, k);
        let stop = (k > 0.45).then(|| world(town, p, d, 1.2 + k)).flatten().filter(|m| m.what == What::Wall);
        if let Some(m) = &stop {
            let size = fx.r(0.35, 0.6) * (0.6 + k * 0.5) * (1.2 - m.t / 5.0);
            let (up, cell) = (along(fx, d + Vec3::Y * 0.55, m.normal), SPLASH + fx.dice.below(6));
            self.falling.push((m.t / 9.0, stain(cell, m.point, m.normal, up, size, 1.0, 60.0)));
            for _ in 0..(2.0 * k).ceil() as usize {
                let o = Vec3::new(fx.r(-0.3, 0.3), fx.r(-0.35, 0.3), fx.r(-0.3, 0.3));
                let (up, size, cell) = (fx.across(m.normal), fx.r(0.05, 0.13), DROP + fx.dice.below(3));
                self.falling.push((m.t / 9.0, stain(cell, m.point + o - m.normal * o.dot(m.normal), m.normal, up, size, 1.0, 50.0)));
            }
        }
        for i in 0..(2.0 + 5.0 * k).round() as usize {
            let v = d * fx.r(0.4, 2.6) * k.sqrt() + Vec3::new(fx.r(-0.7, 0.7), fx.r(-0.3, 1.2), fx.r(-0.7, 0.7));
            let h = (p.y - floor(town, p)).max(0.0);
            let t = (v.y + (v.y * v.y + 19.6 * h).sqrt()) / 9.8;
            let at = p + v.with_y(0.0) * t;
            if stop.is_some_and(|m| (at - p).with_y(0.0).dot(d) > m.t) { continue; }
            let big = i == 0 && k > 0.5;
            let at = at.with_y(floor(town, at));
            let up = along(fx, v.with_y(0.0), Vec3::Y);
            let m = if big { let (s, c) = (fx.r(0.3, 0.5) * (0.6 + k * 0.4), SPLASH + fx.dice.below(6)); stain(c, at, Vec3::Y, up, s, 1.0, 55.0) } else { let (s, c, w) = (fx.r(0.035, 0.11) * (0.8 + k * 0.3), DROP + fx.dice.below(3), fx.r(0.6, 1.0)); stain(c, at, Vec3::Y, up, s, w, 35.0) };
            self.falling.push((t, m));
        }
    }
    /// Somebody loses blood for a while: drops where they walk
    pub fn drip(&mut self, who: Entity, at: Vec3, amount: f32) {
        let more = amount * 0.35;
        match self.hurt.iter_mut().find(|h| h.who == who) { Some(h) => h.t = (h.t + more).min(28.0), None => self.hurt.push(Hurt { who, t: more.min(28.0), d: 0.0, at, down: 0.0, lay: false }) }
    }
    pub fn dying(&mut self, who: Entity, k: f32) { if !self.dying.iter().any(|d| d.0 == who) { self.dying.push((who, 1.3, k, 0)); } }
    fn pool(&self, fx: &mut Fx, town: &Town, p: Vec3, k: f32) {
        let (size, up, cell) = (fx.r(0.85, 1.25) * k.min(1.3), fx.across(Vec3::Y), POOL + fx.dice.below(4));
        fx.mark(Mark { size: size * 0.12, most: size, grow: 0.16, ..stain(cell, p.with_y(floor(town, p)), Vec3::Y, up, size, 1.0, 90.0) });
    }
    pub fn step<'a>(&mut self, dt: f32, fx: &mut Fx, town: &Town, off: bool, person: impl Fn(Entity) -> Option<&'a Person>) {
        if off { if !self.off { *self = Blood { off, ..default() }; fx.no_blood(); } return; }
        self.off = false;
        self.falling.retain_mut(|(t, m)| { *t -= dt; if *t > 0.0 { return true; } let gone = Mark { ..*m }; fx.mark(gone); false });
        let mut pools = Vec::new();
        self.dying.retain_mut(|(who, t, k, n)| {
            *t -= dt;
            if *t > 0.0 { return true; }
            let Some(p) = person(*who).filter(|p| !p.body.alive) else { return false };
            // waits until the body lies still
            if *n < 12 && p.body.still().is_none_or(|s| s <= 0.3) { (*t, *n) = (0.35, *n + 1); return true; }
            if !p.body.in_car() { pools.push((p.body.chest().as_vec3(), 0.55 + *k / 130.0)); }
            false
        });
        let mut drops = Vec::new();
        self.hurt.retain_mut(|h| {
            h.t -= dt;
            let Some(b) = person(h.who).map(|p| &p.body).filter(|b| h.t > 0.0 && b.alive && b.health < 75.0) else { return false };
            if b.mode == Mode::Fall && b.health < 45.0 && !h.lay { h.down += dt; if h.down > 2.5 { h.lay = true; pools.push((b.chest().as_vec3(), 0.45)); } }
            if b.mode != Mode::Walk { return true; }
            let at = b.place.as_vec3();
            h.d += (at - h.at).with_y(0.0).length() + dt * 0.35;
            h.at = at;
            if h.d > 0.45 + b.health / 75.0 * 1.3 { h.d = 0.0; drops.push(at); }
            true
        });
        for (p, k) in pools { self.pool(fx, town, p, k); }
        for p in drops { let p = p + Vec3::new(fx.r(-0.13, 0.13), 0.3, fx.r(-0.13, 0.13)); let (up, s, c) = (fx.across(Vec3::Y), fx.r(0.04, 0.1), DROP + fx.dice.below(3)); fx.mark(stain(c, p.with_y(floor(town, p)), Vec3::Y, up, s, 1.0, 40.0)); }
    }
}
