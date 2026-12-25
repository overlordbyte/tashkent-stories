//! What crashes do to a vehicle, after car.js of the browser game: how much it still has in it, dents, broken windows, loose parts, tyres, fire.
//! Everything follows how hard the blow was. A small knock costs nothing but a scratch, and no vehicle burns after a few ordinary crashes.
//! The game that moves a vehicle works this out and tells the others the result; all of them bend the bodywork by the same dents.

use crate::physics::{Car, Entry, Impact, Pop};

/// Health, of 100, that a blow costs, from the change of speed in m/s: up to about 25 km/h into a wall only the bodywork suffers, 50 costs about 3, 100 about 15
pub fn crash_loss(dv: f32) -> f32 { 0.028 * (dv - 7.0).max(0.0).powi(2) }
/// m/s, over 170 km/h into a wall: sets an engine on fire at once
const FIRE_BLOW: f32 = 52.0;
/// Health below which each sign shows; one below `FIRE` burns after a blow above `LAST_BLOW`
pub const STEAM: f32 = 30.0;
pub const SMOKE: f32 = 16.0;
const MISFIRE: f32 = 14.0;
const FIRE: f32 = 8.0;
/// The frame of a bicycle can always be ridden on
const FRAME: f32 = 40.0;
const LAST_BLOW: f32 = 24.0;
/// Seconds for which a fire grows before the tank goes, and for which a wreck burns
const FUSE: f32 = 16.0;
const EMBERS: f32 = 25.0;
pub const MAX_DENTS: usize = 40;

/// Where the bodywork was pushed in, in the vehicle's own axes: the place, the way, how deep, how wide, and a number that makes the folds
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dent { pub p: [f32; 3], pub d: [f32; 3], pub depth: f32, pub r: f32, pub s: f32 }
impl Dent {
    /// Rounded as it is sent, so that every game bends the same
    pub fn pack(&self) -> [u8; 12] {
        let [x, y, z] = self.p.map(|v| ((v * 100.0).round().clamp(-32000.0, 32000.0) as i16).to_le_bytes());
        let d = self.d.map(|v| (v.clamp(-1.0, 1.0) * 127.0).round() as i8 as u8);
        [x[0], x[1], y[0], y[1], z[0], z[1], d[0], d[1], d[2], (self.depth * 500.0).round().clamp(0.0, 255.0) as u8, (self.r * 150.0).round().clamp(1.0, 255.0) as u8, (self.s * 28.0).round().clamp(0.0, 255.0) as u8]
    }
    pub fn unpack(b: [u8; 12]) -> Dent {
        let at = |i: usize| i16::from_le_bytes([b[i], b[i + 1]]) as f32 / 100.0;
        Dent { p: [at(0), at(2), at(4)], d: [6, 7, 8].map(|i| b[i] as i8 as f32 / 127.0), depth: b[9] as f32 / 500.0, r: (b[10] as f32 / 150.0).max(0.01), s: b[11] as f32 / 28.0 }
    }
}

/// Parts that come loose, in this order
pub const BONNET: usize = 0;
pub const BOOT: usize = 1;
pub const FRONT_BUMPER: usize = 2;
pub const REAR_BUMPER: usize = 3;

/// Windows by number, for `Wear::broken`: front, back, then the left and the right side. Long vehicles have rows of them
pub const PANES: usize = 16;
pub fn pane(e: &Entry, x: f32, z: f32, sideways: bool) -> usize {
    let s = &e.spec;
    let (w, l, mid) = (s.width as f32, s.length as f32, s.body_centre as f32);
    if !(sideways && x.abs() > w * 0.308) { return if z > mid { 0 } else { 1 }; }
    let n = if l > 6.0 { ((z - mid + l / 2.0) / (l / 7.0)).clamp(0.0, 6.0) as usize } else if z > -0.2 { 1 } else { 0 };
    if x > 0.0 { 2 + n } else { 9 + n }
}
/// About where the middle of a window is; None: this vehicle has none there
fn pane_at(e: &Entry, n: usize) -> Option<[f32; 3]> {
    let s = &e.spec;
    let (w, l, h, mid) = (s.width as f32, s.length as f32, s.height as f32, s.body_centre as f32);
    let long = l > 6.0;
    let y = h * if long { 0.65 } else { 0.8 };
    match n {
        0 => Some([0.0, y, mid + if long { l * 0.47 } else { l * 0.17 }]),
        1 => e.roof.then_some([0.0, y, mid - if long { l * 0.47 } else { l * 0.33 }]),
        _ => { let k = (n - 2) % 7; let x = if n < 9 { w * 0.44 } else { -w * 0.44 }; if long { Some([x, y, mid - l / 2.0 + (k as f32 + 0.5) * l / 7.0]) } else { (k < 2).then_some([x, y, if k == 1 { 0.3 } else { -0.85 }]) } }
    }
}

/// The state of a vehicle. The first part is what others are told
#[derive(Clone, Debug, PartialEq)]
pub struct Wear {
    /// 0 to 100
    pub health: f32, pub burning: bool, /// burnt out: it never drives again unless it is repaired
    pub wrecked: bool, /// how large the flames are, 0 to 1
    pub fire: f32, /// of each tyre: 0 full, 1 empty, and whether only the rim is left
    pub flat: [f32; 4], pub rim: [bool; 4],
    pub dents: Vec<Dent>, /// one bit for each window
    pub broken: u16, /// 0 to 1 for bonnet, boot and both bumpers; a bumper that is at 1 has fallen off
    pub loose: [f32; 4], /// counts the blows, so that all games hear each of them; the last one: how hard, 0 to 1, and where
    pub knocks: u8, pub last: (f32, [f32; 3]),

    /// Share of every loss that armour takes away, 0 to 0.5
    pub armour: f32,
    burn: f32, fierce: f32, blow: f32, since: f32, quiet: f32, dice: u32,
}
impl Default for Wear {
    fn default() -> Self { Wear { health: 100.0, burning: false, wrecked: false, fire: 0.0, flat: [0.0; 4], rim: [false; 4], dents: Vec::new(), broken: 0, loose: [0.0; 4], knocks: 0, last: (0.0, [0.0; 3]), armour: 0.0, burn: 0.0, fierce: 0.0, blow: 0.0, since: 9.0, quiet: 9.0, dice: 0x5eed } }
}

fn far(a: [f32; 3], b: [f32; 3]) -> f32 { a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt() }
/// Where an engine sits, smokes and burns
pub fn hearth(e: &Entry) -> [f32; 3] {
    let s = &e.spec;
    e.fire.map_or([0.0, 0.88 * (s.height as f32 / 1.52).min(1.1), (s.body_centre + s.length / 2.0) as f32 - 0.665], |f| f.map(|v| v as f32))
}

impl Wear {
    fn roll(&mut self) -> f32 { self.dice = self.dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (self.dice >> 8) as f32 / 16_777_216.0 }
    /// -1 to 1
    fn swing(&mut self) -> f32 { self.roll() * 2.0 - 1.0 }
    pub fn seed(&mut self, n: u32) { self.dice = n | 1; }
    /// Nothing to tell others about
    pub fn whole(&self) -> bool { self.health >= 100.0 && !self.burning && !self.wrecked && self.dents.is_empty() && self.broken == 0 && self.flat == [0.0; 4] && self.knocks == 0 }
    /// As new, but the count of blows goes on and the armour stays
    pub fn repair(&mut self) { *self = Wear { knocks: self.knocks, armour: self.armour, dice: self.dice, ..Wear::default() }; }
    pub fn shed(&self, part: usize) -> bool { part >= FRONT_BUMPER && self.loose[part] >= 1.0 }

    fn dent(&mut self, d: Dent) {
        if self.dents.len() >= MAX_DENTS { self.dents.remove(0); }
        self.dents.push(Dent::unpack(d.pack()));
    }

    /// A contact with a wall, another vehicle or the road
    pub fn impact(&mut self, e: &Entry, car: &mut Car, i: &Impact) {
        let (dv, speed) = (i.dv as f32, i.speed as f32);
        let sev = if i.ground { ((speed - 4.5) / 13.0).clamp(0.0, 1.0) } else { ((dv - 0.7) / 13.5).clamp(0.0, 1.3) };
        if sev > 0.02 { self.hurt(e, Some(car), sev, i.point.map(|v| v as f32), i.dir.map(|v| v as f32), if i.ground { speed * 0.6 } else { dv }); }
        // many contacts in a row are one crash to the ear
        if speed > 1.0 { self.knock((speed / 17.0).clamp(0.03, 1.0), i.point.map(|v| v as f32)); }
    }
    fn knock(&mut self, power: f32, at: [f32; 3]) {
        if self.quiet < 0.09 && power < self.last.0 * 1.3 { return; }
        self.knocks = self.knocks.wrapping_add(1).max(1);
        (self.last, self.quiet) = ((power, at), 0.0);
    }

    /// `sev`: 0.15 a scratch, 0.5 about 30 km/h into a wall, 1 about 55; the bodywork follows it. The engine follows `dv`, the change of speed
    pub fn hurt(&mut self, e: &Entry, car: Option<&mut Car>, sev: f32, p: [f32; 3], dir: [f32; 3], dv: f32) {
        if sev < 0.05 { return; }
        let s = &e.spec;
        let (w, half, mid, tall) = (s.width as f32, s.length as f32 / 2.0, s.body_centre as f32, s.height as f32 / 1.52);
        let (front, rear) = (p[2] - mid > half - 1.0, p[2] - mid < 1.0 - half);
        let seed = self.roll() * 9.0;
        let d = Dent {
            p: [p[0].clamp(-w / 2.0, w / 2.0), p[1].clamp(0.35, 1.3 * tall), p[2].clamp(mid - half, mid + half)], d: dir,
            depth: (0.03 + 0.33 * sev.min(1.15)) * if front || rear { 1.0 } else { 0.55 }, r: 0.42 + 0.85 * sev.min(1.0), s: seed,
        };
        let near = self.dents.iter().any(|q| (q.p[0] - d.p[0]).hypot(q.p[2] - d.p[2]) < 0.4 && q.depth > d.depth * 1.6);
        if !near || sev > 0.3 { self.dent(d); }

        // one crash is many contacts in a row: they are added up as one blow instead of being charged separately
        let was = self.health;
        let bay = if front == (hearth(e)[2] > mid) { 1.1f32 } else { 0.7 };
        if self.since > 0.7 { self.blow = 0.0; }
        let old = self.blow;
        self.blow = old.hypot(dv);
        self.since = 0.0;
        let tough = if e.spec.bike.is_some() { 1.0 / 1.5 } else { (e.tough as f32).max(1.0) };
        self.lose((crash_loss(self.blow) - crash_loss(old)) * bay / tough, 1.0);
        // fire takes one very hard blow, or a hard one on a car that is already finished
        let hard = self.blow * bay.sqrt();
        if Self::pedalled(e) { self.health = self.health.max(FRAME); } else if hard > FIRE_BLOW * tough || was < FIRE && hard > LAST_BLOW * tough.sqrt() { self.ignite(((hard - 24.0) / 40.0).clamp(0.0, 1.0)); }

        if sev > 0.42 { for n in 0..PANES { if pane_at(e, n).is_some_and(|c| far([c[0], c[1] * 0.6, c[2]], [d.p[0], d.p[1] * 0.6, d.p[2]]) < 0.35 + sev * 1.25) { self.broken |= 1 << n; } } }
        if front { self.loosen(BONNET, FRONT_BUMPER, sev); }
        if rear { self.loosen(BOOT, REAR_BUMPER, sev); }
        let Some(car) = car else { return };
        for i in 0..4 {
            let at = car.wheel_centre(i);
            if (at[0] as f32 - d.p[0]).hypot(at[2] as f32 - d.p[2]) > 1.0 || sev < 0.7 { continue; }
            let q = &mut car.wheels[i];
            q.toe = (q.toe + (self.swing() * 0.03 * sev) as f64).clamp(-0.03, 0.03);
            q.drag = (q.drag + sev as f64 * 0.06).min(0.3);
            if self.roll() < (sev - 0.8) * 0.6 / tough { car.puncture(i, 0.2); }
        }
    }
    fn loosen(&mut self, lid: usize, bumper: usize, sev: f32) {
        self.loose[lid] = self.loose[lid].max(((sev - 0.3) * 1.5).clamp(0.0, 1.0));
        self.loose[bumper] = (self.loose[bumper] + sev * 0.8).min(1.0);
        if self.loose[bumper] > 0.95 { self.loose[bumper] = 1.0; }
    }
    /// A bicycle has nothing that burns, and its frame stays rideable
    pub fn pedalled(e: &Entry) -> bool { e.spec.bike.as_ref().is_some_and(|b| b.legs.is_some()) }
    fn lose(&mut self, loss: f32, least: f32) { self.health = (self.health - loss * (1.0 - self.armour.clamp(0.0, 0.5))).max(if self.wrecked { 0.0 } else { least }); }

    /// A bullet in the bodywork; about 90 pistol rounds stop a car. Tyres and windows are the caller's to choose: `Car::puncture`, `smash`
    pub fn shot(&mut self, e: &Entry, z: f32, joules: f32) {
        if self.wrecked { return; }
        let front = z - e.spec.body_centre as f32 > e.spec.length as f32 / 2.0 - 1.0;
        self.lose(1.1 / (e.tough as f32).max(1.0) * joules / 500.0 / (e.spec.mass as f32 / 1180.0).sqrt() * if front { 1.6 } else { 1.0 }, 0.0);
        if Self::pedalled(e) { self.health = self.health.max(FRAME); } else if self.health <= 0.0 { self.ignite(0.4); }
    }
    pub fn smash(&mut self, pane: usize) { self.broken |= 1 << (pane % PANES); }
    /// `fierce` 0 to 1: how fast the fire grows
    pub fn ignite(&mut self, fierce: f32) { if !self.wrecked && !self.burning { (self.burning, self.burn, self.fierce) = (true, 0.0, fierce); } }

    /// The tank goes up
    pub fn explode(&mut self, e: &Entry, car: Option<&mut Car>) {
        if self.wrecked { return; }
        (self.wrecked, self.burning, self.health, self.burn, self.fire) = (true, true, 0.0, 0.0, 1.0);
        let s = &e.spec;
        let (w, half, mid, tall) = (s.width as f32, s.length as f32 / 2.0, s.body_centre as f32, s.height as f32 / 1.52);
        for (p, d) in [([0.0, 0.8 * tall, mid + half - 0.5], [0.0, 1.0, 0.0]), ([0.0, 0.9 * tall, mid - half + 0.6], [0.0, 1.0, 0.0]), ([w * 0.47, 0.8 * tall, 0.2], [1.0, 0.0, 0.0]), ([-w * 0.47, 0.8 * tall, -0.2], [-1.0, 0.0, 0.0])] {
            let s = self.roll() * 9.0;
            self.dent(Dent { p, d, depth: 0.22, r: 1.0, s });
        }
        self.broken = u16::MAX;
        self.loose = [1.0; 4];
        let Some(car) = car else { return };
        car.alive = false;
        let hop = 1.0 / (s.mass / 1180.0).sqrt();
        let (a, b, c) = (self.swing() as f64, self.swing() as f64, self.swing() as f64);
        car.kick([a * 900.0 * s.mass / 1180.0 * hop, s.mass * 5.2 * hop, b * 900.0 * s.mass / 1180.0 * hop], car.dir([c * 0.06, 0.0, 0.09]));
        for i in 0..4 { car.puncture(i, 0.1); }
    }

    /// Goes on by `dt` seconds. `car`: the physics, if this game moves the vehicle. Returns what happened to its tyres
    pub fn step(&mut self, e: &Entry, car: &mut Car, dt: f32) -> Vec<Pop> {
        self.since += dt;
        self.quiet += dt;
        let tough = if e.spec.bike.is_some() { 1.0 / 1.5 } else { (e.tough as f32).max(1.0) };
        if self.burning {
            self.burn += dt * if self.wrecked { 1.0 } else { (0.4 + self.fierce * 0.6) / tough.sqrt() };
            self.fire = if self.wrecked { (1.0 - (self.burn - FUSE) / (EMBERS - FUSE)).clamp(0.0, 1.0) } else { (0.12 + self.burn / 14.0).clamp(0.12, 1.0) };
            if self.wrecked { if self.fire == 0.0 { self.burning = false; } } else {
                self.lose(dt * 0.8 / tough, 0.0);
                if self.burn > FUSE { self.explode(e, Some(car)); }
            }
        } else { self.fire = 0.0; }
        car.alive = !self.wrecked;
        car.power = if self.burning { 0.5 } else { (0.7 + self.health / 100.0).clamp(0.7, 1.0) as f64 };
        car.misfire = if self.health < MISFIRE { (MISFIRE - self.health) as f64 / 130.0 } else { 0.0 };
        let lk = car.spec.mass / 1180.0;
        for i in 0..4 { // a tyre held in a long burnout lets go
            let w = &mut car.wheels[i];
            if w.leak == 0.0 && !w.rim {
                let s = if w.contact { ((w.slip - 0.92) * 1.5).clamp(0.0, 1.0) * ((w.slip_speed - 0.7) / 3.2).clamp(0.0, 1.0) } else { 0.0 };
                w.heat = (w.heat + (w.power / lk * s - 9000.0) * dt as f64).max(0.0);
                if w.heat > 1.1e6 { w.heat = 0.0; car.puncture(i, 0.3); }
            }
            (self.flat[i], self.rim[i]) = (car.wheels[i].flat as f32, car.wheels[i].rim);
        }
        std::mem::take(&mut car.pops)
    }
    /// A body of physics takes over a vehicle that has already been through something
    pub fn hand_over(&self, car: &mut Car) {
        for i in 0..4 {
            let w = &mut car.wheels[i];
            (w.flat, w.rim) = (self.flat[i] as f64, self.rim[i]);
            if self.flat[i] > 0.0 { w.leak = 0.2; }
        }
        car.alive = !self.wrecked;
    }

    // ---------- for the network

    pub fn write(&self) -> Vec<u8> {
        let unit = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let mut o = vec![(self.health.clamp(0.0, 100.0) * 2.0).ceil() as u8, self.burning as u8 | (self.wrecked as u8) << 1 | self.rim.iter().enumerate().map(|(i, r)| (*r as u8) << (4 + i)).sum::<u8>(), unit(self.fire)];
        o.extend(self.flat.map(unit));
        o.extend(self.broken.to_le_bytes());
        o.extend(self.loose.map(unit));
        o.extend([self.knocks, unit(self.last.0)]);
        o.extend(self.last.1.map(|v| (v * 10.0).round().clamp(-127.0, 127.0) as i8 as u8));
        o.push(self.dents.len().min(MAX_DENTS) as u8);
        for d in &self.dents[..self.dents.len().min(MAX_DENTS)] { o.extend(d.pack()); }
        o
    }
    /// The news about a vehicle that another game moves; what only its owner knows stays as it was
    pub fn read(&mut self, b: &[u8]) -> Option<()> {
        let (h, dents) = b.split_at_checked(HEAD)?;
        let unit = |v: u8| v as f32 / 255.0;
        let n = h[HEAD - 1] as usize;
        if n > MAX_DENTS || dents.len() != n * 12 { return None; }
        (self.health, self.burning, self.wrecked, self.fire) = ((h[0] as f32 / 2.0).min(100.0), h[1] & 1 != 0, h[1] & 2 != 0, unit(h[2]));
        self.rim = std::array::from_fn(|i| h[1] >> (4 + i) & 1 != 0);
        self.flat = std::array::from_fn(|i| unit(h[3 + i]));
        self.broken = u16::from_le_bytes([h[7], h[8]]);
        self.loose = std::array::from_fn(|i| unit(h[9 + i]));
        (self.knocks, self.last) = (h[13], (unit(h[14]), std::array::from_fn(|i| h[15 + i] as i8 as f32 / 10.0)));
        // so that a fire goes on as it was when somebody else takes the vehicle over
        self.burn = if self.wrecked { FUSE + (1.0 - self.fire) * (EMBERS - FUSE) } else { (self.fire - 0.12).max(0.0) * 14.0 };
        self.dents = dents.as_chunks::<12>().0.iter().map(|d| Dent::unpack(*d)).collect();
        Some(())
    }
}
const HEAD: usize = 19;
/// Longest message about one vehicle
pub const MOST_BYTES: usize = HEAD + MAX_DENTS * 12;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::{Controls, Hit, Surface, World, car};

    const REFERENCE: [(&str, [(f64, f32); 5]); 2] = [
        ("cobalt", [(30.0, 99.90), (50.0, 98.21), (80.0, 91.66), (100.0, 84.63), (150.0, 57.78)]),
        ("burgut", [(30.0, 99.99), (50.0, 99.65), (80.0, 98.34), (100.0, 96.93), (150.0, 91.56)]),
    ];
    /// Wheel, speed after 15 s, metres to the side, seconds until the rubber is gone
    const FLATS: [(usize, f64, f64, f64); 2] = [(0, 25.50, 5.66, 4.0), (2, 25.63, 9.14, 4.03)];

    struct Flat { wall: f64 }
    impl World for Flat {
        fn height_at(&self, _: f64, _: f64, _: f64) -> f64 { 0.0 }
        fn surface_at(&self, _: f64, _: f64, _: f64) -> Surface { Surface::Asphalt }
        fn collide(&self, x: f64, z: f64, r: f64, _: f64) -> Option<Hit> { (z + r > self.wall).then_some(Hit { x, z: self.wall - r, nx: 0.0, nz: -1.0 }) }
    }
    fn go(wear: &mut Wear, e: &'static Entry, car: &mut Car, world: &Flat, seconds: f64, c: Controls) {
        for _ in 0..(seconds * 60.0) as usize {
            car.step(world, 1.0 / 60.0, &c);
            let hits = std::mem::take(&mut car.impacts);
            for i in &hits { wear.impact(e, car, i); }
            wear.step(e, car, 1.0 / 60.0);
        }
    }
    /// Into a wall, head on, `times` times
    fn crash(id: &str, kmh: f64, times: usize) -> Wear {
        let (e, world) = (car(id), Flat { wall: 60.0 });
        let mut wear = Wear::default();
        for _ in 0..times {
            let mut c = Car::new(&world, &e.spec, 0.0, 57.0 - e.spec.length / 2.0, 0.0);
            c.launch(kmh / 3.6);
            wear.since = 9.0;
            go(&mut wear, e, &mut c, &world, 2.0, Controls::default());
        }
        wear
    }

    /// Health after one crash, worked out by the browser game's own physics.js
    #[test]
    fn crashes_cost_as_much_as_in_the_browser_game() {
        for (id, all) in REFERENCE { for (kmh, want) in all {
            let h = crash(id, kmh, 1).health;
            assert!((h - want).abs() < 0.7, "{id} at {kmh}: {h:.2}, browser {want}");
        } }
    }
    #[test]
    fn ordinary_crashes_never_burn() {
        for id in ["cobalt", "tico", "burgut"] {
            let w = crash(id, 60.0, 4);
            assert!(!w.burning && w.health > SMOKE && !w.dents.is_empty(), "{id} {}", w.health);
        }
        let w = crash("cobalt", 25.0, 2);
        assert!(w.health > 99.0 && w.broken == 0 && w.loose[FRONT_BUMPER] < 1.0, "{w:?}");
        assert!(crash("cobalt", 200.0, 1).burning, "the hardest one does");
        assert!(!crash("burgut", 200.0, 1).burning, "a supercar takes five times more");
    }
    #[test]
    fn a_fire_ends_in_a_wreck_and_repair_makes_it_new() {
        let (e, world) = (car("cobalt"), Flat { wall: 1e9 });
        let (mut w, mut c) = (Wear::default(), Car::new(&world, &car("cobalt").spec, 0.0, 0.0, 0.0));
        for _ in 0..200 { w.shot(e, 2.0, 500.0); }
        assert!(w.burning && !w.wrecked);
        go(&mut w, e, &mut c, &world, 30.0, Controls { throttle: 1.0, ..Default::default() });
        assert!(w.wrecked && w.dents.len() >= 4);
        go(&mut w, e, &mut c, &world, 25.0, Controls { throttle: 1.0, ..Default::default() });
        assert!(c.rpm < 50.0 && c.speed().abs() < 1.0, "{} {}", c.rpm, c.speed());
        assert!(!w.burning && w.fire == 0.0);
        w.repair();
        c.mend();
        go(&mut w, e, &mut c, &world, 6.0, Controls { throttle: 1.0, ..Default::default() });
        assert!(c.speed() > 10.0 && w.health == 100.0);
    }
    /// A burst tyre at 72 km/h: the browser game's figures
    #[test]
    fn a_flat_tyre_pulls_and_wears_down_to_the_rim() {
        let (e, world) = (car("cobalt"), Flat { wall: 1e9 });
        for (wheel, speed, x, rim) in FLATS {
            let (mut w, mut c) = (Wear::default(), Car::new(&world, &e.spec, 0.0, 0.0, 0.0));
            c.launch(20.0);
            c.puncture(wheel, 0.2);
            let mut worn = 0.0;
            for i in 0..900 { go(&mut w, e, &mut c, &world, 1.0 / 60.0 + 1e-6, Controls { throttle: 0.6, ..Default::default() }); if worn == 0.0 && w.rim[wheel] { worn = i as f64 / 60.0; } }
            assert!((c.speed() - speed).abs() < 0.5 && (c.p[0] - x).abs() < x.abs() * 0.15 + 0.5 && (worn - rim).abs() < 0.3, "{wheel}: {:.2} m/s, {:.2} m aside, rim after {worn:.2} s", c.speed(), c.p[0]);
        }
    }
    #[test]
    fn others_read_what_was_written() {
        let mut w = crash("cobalt", 120.0, 3);
        w.flat = [0.0, 1.0, 0.0, 1.0];
        w.rim[3] = true;
        let mut o = Wear::default();
        let b = w.write();
        assert!(b.len() <= MOST_BYTES && o.read(&b).is_some());
        assert_eq!((&o.dents, o.broken, o.knocks, o.flat, o.rim, o.burning), (&w.dents, w.broken, w.knocks, w.flat, w.rim, w.burning));
        assert!((o.health - w.health).abs() < 0.6);
        assert!(o.read(&b[..b.len() - 1]).is_none() && o.read(&[]).is_none());
    }
}
