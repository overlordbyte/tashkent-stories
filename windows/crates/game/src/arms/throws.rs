//! Grenades, as in `throw.js` of the browser game: the flight is the same in every game for the same start.

use super::kinds::{Thrown, arm};
use super::trace::Hull;
use crate::city::Town;
use bevy::prelude::*;
use shared::physics::World as _;

const G: f32 = 9.81;
const STEP: f32 = 1.0 / 60.0;
const SPEED: f32 = 18.0;

pub struct Flying { pub by: Option<Entity>, pub id: u8, pub p: Vec3, pub v: Vec3, pub fuse: f32, acc: f32, spin: Vec3, pub turn: Quat, /// another player's: it only looks and sounds here
    pub ghost: bool, pub model: Option<Entity>, /// seconds that the burnt out thing still lies there
    pub gone: Option<f32> }
#[derive(Resource, Default)]
pub struct Throws { pub flying: Vec<Flying> }

impl Flying {
    pub fn new(by: Option<Entity>, id: u8, p: Vec3, v: Vec3, fuse: f32, spin: Vec3, ghost: bool) -> Flying { Flying { by, id, p, v, fuse, acc: 0.0, spin, turn: Quat::IDENTITY, ghost, model: None, gone: None } }
    /// Moves it. The first number: how hard it touched something. True: the fuse has just burnt down
    pub fn step(&mut self, dt: f32, town: &Town, cars: &[Hull]) -> (f32, bool) {
        self.fuse -= dt;
        self.acc = (self.acc + dt).min(0.2);
        let mut hit = 0.0f32;
        while self.acc >= STEP { self.acc -= STEP; hit = hit.max(advance(&mut self.p, &mut self.v, town, cars)); }
        if hit > 1.2 { self.spin *= 0.55; }
        self.turn = (Quat::from_scaled_axis(self.spin * dt * (self.v.length() / 3.0).min(1.0)) * self.turn).normalize();
        let done = self.fuse <= 0.0 && self.gone.is_none();
        if done { self.gone = Some(if arm(self.id).throws == Some(Thrown::Smoke) { 6.0 } else { 0.0 }); }
        if let Some(g) = &mut self.gone { *g -= dt; }
        (hit, done)
    }
}

fn advance(p: &mut Vec3, v: &mut Vec3, town: &Town, cars: &[Hull]) -> f32 {
    v.y -= G * STEP;
    *p += *v * STEP;
    let mut hit = 0.0f32;
    if p.y < 60.0 && let Some(w) = town.city.collide(p.x as f64, p.z as f64, 0.06, p.y.clamp(0.0, 2.45) as f64) {
        let n = Vec3::new(w.nx as f32, 0.0, w.nz as f32);
        let into = v.dot(n);
        (p.x, p.z) = (w.x as f32, w.z as f32);
        if into < 0.0 { *v = (*v - n * 1.4 * into) * 0.8; hit = -into; }
    }
    for k in cars {
        let (s, d) = (k.size, *p - k.place);
        if d.xz().length_squared() > 40.0 || d.y < 0.12 || d.y > s.z { continue; }
        let l = k.turn.inverse() * d;
        let (ox, oz, roof) = (s.x / 2.0 + 0.05 - l.x.abs(), s.y / 2.0 + 0.05 - l.z.abs(), if d.y > s.z * 0.62 { s.y * 0.27 } else { 9.0 });
        if ox <= 0.0 || oz <= 0.0 || l.z.abs() > roof { continue; }
        let oy = s.z - d.y;
        if oy < ox && oy < oz { p.y += oy; if v.y < 0.0 { hit = hit.max(-v.y); *v *= Vec3::new(0.7, -0.3, 0.7); } } else {
            let n = (k.turn * if ox < oz { Vec3::X * l.x.signum() } else { Vec3::Z * l.z.signum() }).with_y(0.0).normalize_or(Vec3::X);
            let into = v.dot(n);
            *p += n * ox.min(oz);
            if into < 0.0 { hit = hit.max(-into); *v -= n * 1.35 * into; }
        }
    }
    let g = town.city.height_at(p.x as f64, p.z as f64, p.y as f64 + 0.4) as f32 + 0.045;
    if p.y < g {
        p.y = g;
        if v.y < 0.0 { hit = hit.max(-v.y); v.y = if v.y < -1.0 { -v.y * 0.36 } else { 0.0 }; let k = if v.y > 0.0 { 0.68 } else { 1.0 - 2.4 * STEP }; v.x *= k; v.z *= k; }
    }
    hit
}

/// The speed that lands on `to`, or as far as an arm can throw
pub fn aim(from: Vec3, to: Vec3) -> Vec3 {
    let d = to - from;
    let (y, x) = (d.y, d.xz().length());
    if x < 0.01 { return Vec3::Y * 2.0; }
    let least = (G * (y + x.hypot(y))).max(0.0).sqrt();
    let s = (least * 1.12).clamp(6.0, SPEED);
    let q = s.powi(4) - G * (G * x * x + 2.0 * y * s * s);
    let a = if q >= 0.0 { ((s * s - q.sqrt()) / (G * x)).atan() } else { 0.72 };
    d.with_y(0.0) / x * a.cos() * s + Vec3::Y * a.sin() * s
}

/// Where it would go, for showing it while aiming
pub fn path(from: Vec3, v: Vec3, town: &Town, cars: &[Hull]) -> Vec<Vec3> {
    let (mut p, mut v, mut out) = (from, v, Vec::new());
    for i in 0..240 { let hit = advance(&mut p, &mut v, town, cars); if i % 3 == 0 && out.len() < 40 { out.push(p); } if hit > 0.0 { break; } }
    out.push(p);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_throw_lands_where_it_is_aimed() {
        let town = Town { city: shared::city::City::new([-200.0; 2], [200.0; 2]), names: Vec::new(), metro: Default::default(), lamps: Vec::new(), trees: Default::default(), air: Default::default() };
        for to in [Vec3::new(4.0, 0.0, 3.0), Vec3::new(-12.0, 0.0, 9.0), Vec3::new(0.0, 0.0, 28.0)] {
            let from = Vec3::Y * 1.7;
            let end = *path(from, aim(from, to), &town, &[]).last().unwrap();
            assert!(end.distance(to) < 0.6, "{to}: {end}");
        }
        assert!(aim(Vec3::ZERO, Vec3::Z * 90.0).length() < SPEED + 0.01);
    }
}
