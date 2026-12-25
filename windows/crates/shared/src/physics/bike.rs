//! Motorcycles, after `bike-physics.js` of the browser game: the same rigid body as a car, on two sprung wheels with round tyres.
//! Nothing holds it up but its rider, who steers into the fall, leans it into a bend by counter-steering and puts a foot down when it stops.
//! Ordinary steering, braking and kerbs never drop it; a hard hit, a push from a car or losing the rider does.
//! Wheels 0 and 2 of the car are the front and the rear one; 1 and 3 only repeat them, for whoever expects four.

use super::*;

/// Where people hold on to a motorcycle and how it leans
#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Bike {
    /// How far the steering head leans back, radians
    pub rake: f64,
    /// Radians: further than this no rider leans it
    pub max_lean: f64,
    /// How round the tyres are, and the weight without a rider
    pub crown: f64, pub own_mass: f64,
    /// Handlebar and footrest on the left; the right ones mirror them
    pub grip: V3, pub peg: V3,
    /// Where the handlebars turn
    pub head: V3,
    /// A bicycle: no engine, somebody pedals
    #[serde(default)]
    pub legs: Option<Legs>,
}

/// How hard a rider pushes the pedals, N, and at which speed, m/s, the legs can no longer follow: calmly and in a sprint
#[derive(Deserialize, Debug, Clone)]
pub struct Legs {
    pub push: [f64; 2], pub end: [f64; 2],
    /// Turns of the wheel for one of the pedals
    pub ratio: f64,
    /// The axle of the pedals, the length of their arms and how far out the feet stand
    pub at: V3, pub arm: f64, pub x: f64,
}
/// The gas of a bicycle goes from 0 to this for calm pedalling and on to 1 for a sprint
pub const CALM: f64 = 0.6;

/// Being lifted back onto its wheels
#[derive(Clone, Copy, Debug)]
struct Lift { t: f64, seconds: f64, from: [f64; 4], to: [f64; 4], low: f64, high: f64, x: f64, z: f64, bars: f64 }

/// What a motorcycle remembers beyond what a car does
#[derive(Clone, Debug)]
pub struct Balance {
    /// Somebody sits on it
    rider: bool,
    /// Lies on its side
    pub fallen: bool,
    /// 1: a foot is on the ground
    pub foot: f64,
    /// How far the pedals have turned, radians
    pub crank: f64,
    want: f64,
    /// Seconds in which it is still being put on its stand, and in which the rider holds on after a knock
    park: f64, brace: f64,
    lift: Option<Lift>,
    /// The rider leaves the saddle with this speed; the game takes it
    pub thrown: Option<V3>,
    empty: &'static Spec, full: &'static Spec,
}

/// Two wheels on a side stand lean this far to the left
const STAND: f64 = 0.17;

/// The same motorcycles without their riders
static EMPTY: LazyLock<Vec<(&'static str, Spec)>> = LazyLock::new(|| CARS.iter().filter_map(|c| {
    let b = c.spec.bike.as_ref()?;
    Some((c.id.as_str(), Spec { mass: b.own_mass, inertia: c.spec.inertia.map(|v| v * 0.72), ..c.spec.clone() }))
}).collect());

impl Balance {
    pub(super) fn of(spec: &'static Spec) -> Option<Box<Balance>> {
        spec.bike.as_ref()?;
        let id = CARS.iter().find(|c| std::ptr::eq(&c.spec, spec)).map(|c| c.id.as_str());
        let empty = EMPTY.iter().find(|e| Some(e.0) == id).map_or(spec, |e| &e.1);
        Some(Box::new(Balance { rider: true, fallen: false, foot: 1.0, crank: 0.0, want: 0.0, park: 0.0, brace: 0.0, lift: None, thrown: None, empty, full: spec }))
    }
}

/// What touches the road when it lies down: grips, pegs, tank, tail, lamp, engine, saddle and mudguard
const TOUCH: [V3; 8] = [[0.36, 1.04, 0.24], [0.25, 0.30, -0.15], [0.17, 0.82, 0.2], [0.10, 0.74, -0.60], [0.09, 0.88, 0.62], [0.16, 0.22, -0.05], [0.0, 0.82, -0.3], [0.0, 1.06, 0.33]];

/// After a jump a tyre pressed in deeper than this gives nothing more back on its way up (m): the landing does not throw the motorcycle up again
const BACK: f64 = 0.015;

impl Car {
    pub fn is_bike(&self) -> bool { self.balance.is_some() }
    /// A motorcycle that lies on its side, or is just being lifted
    pub fn lies(&self) -> bool { self.balance.as_ref().is_some_and(|b| b.fallen || b.lift.is_some()) }
    pub fn ridden(&self) -> bool { self.balance.as_ref().is_some_and(|b| b.rider) }
    /// How far the pedals of a bicycle have turned
    pub fn crank(&self) -> f64 { self.balance.as_ref().map_or(0.0, |b| b.crank) }
    /// 0 while the feet of a bicycle's rider rest, a little while they pedal calmly, 1 in a sprint
    pub fn effort(&self) -> f64 { if self.ridden() && !self.lies() && self.throttle > 0.02 { 0.2 + 0.8 * ((self.throttle - CALM - 0.03) / 0.3).clamp(0.0, 1.0) } else { 0.0 } }
    /// Lean to the left of upright, radians, seen along the motorcycle
    pub fn leans(&self) -> f64 { (-self.r[3]).atan2(self.r[4].abs().max(1e-6) * if self.r[4] < 0.0 { -1.0 } else { 1.0 }) }

    /// Somebody gets on or off. Getting off while it still rolls brakes it and puts the side stand down
    pub fn ride(&mut self, on: bool) {
        let slow = self.speed().abs() < 3.0 && self.leans().abs() < 0.5;
        let Some(b) = &mut self.balance else { return };
        if b.rider == on { return; }
        if on && b.lift.is_some() { self.hoist(9.0); }
        let b = self.balance.as_mut().unwrap();
        b.rider = on;
        b.park = if !on && !b.fallen && slow { 2.5 } else { 0.0 };
        self.spec = if on { b.full } else { b.empty };
        self.hold = false;
        self.burden();
    }
    fn burden(&mut self) {
        let s = self.spec;
        for w in &mut self.wheels { w.preload = s.mass * if w.front { s.front_weight } else { 1.0 - s.front_weight } * G - s.wheel_mass * G; }
    }
    /// The parts of a new motorcycle that a car has otherwise
    pub(super) fn two_wheels(&mut self) {
        let s = self.spec;
        for w in &mut self.wheels { (w.side, w.x) = (1.0, 0.0); }
        self.burden();
        let k = [s.width / 0.74, s.height / 1.07, s.length / 2.0]; // written for the JAWA, stretched to the size of this one
        self.points = std::array::from_fn(|i| { let p = TOUCH[i / 2]; Corner { x: p[0] * k[0] * if i % 2 == 1 { -1.0 } else { 1.0 }, y: p[1] * k[1] - s.cg_height, z: p[2] * k[2] - self.cg[2], ..Default::default() } });
    }
    pub(super) fn upright(&mut self, world: &dyn World) {
        let Some(b) = &mut self.balance else { return };
        (b.fallen, b.foot, b.want, b.park, b.brace, b.lift, b.thrown) = (false, 1.0, 0.0, 0.0, 0.0, None, None);
        if b.rider { return; }
        // on its stand
        let (s, c) = (STAND / 2.0).sin_cos();
        let [x, y, z, w] = self.q;
        self.q = [x * c - y * s, y * c + x * s, z * c - w * s, w * c + z * s];
        self.to_matrix();
        let up = self.dir(self.cg);
        self.p[1] = world.height_at(self.p[0], self.p[2], self.p[1]) + up[1] + 0.015;
        self.sample(world);
    }
    /// As another game left it: lying, or on its stand
    pub fn laid(&mut self, world: &dyn World, place: V3, q: [f64; 4]) {
        if self.balance.is_none() { return; }
        self.q = q;
        self.to_matrix();
        let up = self.dir(self.cg);
        self.p = std::array::from_fn(|i| place[i] + up[i]);
        let low = self.r[4] < 0.45;
        if let Some(b) = &mut self.balance { b.fallen = low; }
        self.sample(world);
    }
    /// The rider sets it back on its wheels within so many seconds. Damage and flat tyres stay as they are
    pub fn pick_up(&mut self, world: &dyn World, seconds: f64) {
        if self.balance.as_ref().is_none_or(|b| b.lift.is_some() || !b.fallen) { return; }
        let ([x, low, z], from, bars, heading) = (self.origin(), self.q, self.steer_angle, self.heading());
        let keep = self.wheels;
        self.reset(world, x, z, heading, low + 0.4);
        for (w, k) in self.wheels.iter_mut().zip(keep) { (w.flat, w.leak, w.rim, w.worn, w.toe, w.drag) = (k.flat, k.leak, k.rim, k.worn, k.toe, k.drag); }
        let (high, to) = (self.origin()[1], self.q);
        self.balance.as_mut().unwrap().lift = Some(Lift { t: 0.0, seconds, from, to, low, high, x, z, bars });
        self.hoist(0.0);
        self.sample(world);
    }
    fn hoist(&mut self, dt: f64) {
        let Some(b) = &mut self.balance else { return };
        let Some(l) = &mut b.lift else { return };
        l.t = (l.t + dt / l.seconds).min(1.0);
        let l = *l;
        if l.t >= 1.0 { b.lift = None; }
        let k = l.t * l.t * (3.0 - 2.0 * l.t);
        let near = if (0..4).map(|i| l.from[i] * l.to[i]).sum::<f64>() < 0.0 { -1.0 } else { 1.0 };
        let q: [f64; 4] = std::array::from_fn(|i| lerp(l.from[i], l.to[i] * near, k));
        let n = q.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-9);
        self.q = q.map(|v| v / n);
        self.to_matrix();
        (self.v, self.w, self.steer_angle, self.acc) = ([0.0; 3], [0.0; 3], l.bars * (1.0 - k), 0.0);
        let c = self.dir(self.cg);
        self.p = [l.x + c[0], lerp(l.low, l.high, k) + c[1], l.z + c[2]];
    }

    pub(super) fn settle_bike(&mut self, world: &dyn World) {
        let (f, b) = (self.wheels[0].h, self.wheels[2].h);
        let (s, c) = (((b - f) / self.spec.wheelbase).clamp(-0.6, 0.6).atan() / 2.0).sin_cos();
        let (y, w) = (self.q[1], self.q[3]);
        self.q = [w * s, y * c, -y * s, w * c];
        self.to_matrix();
        let up = self.dir(self.cg);
        self.p[1] = (f + b) / 2.0 + up[1] + 0.01;
        self.sample(world);
    }

    pub(super) fn sample_bike(&mut self, world: &dyn World) {
        const E: f64 = 0.11;
        let l = self.r[2].hypot(self.r[8]).max(1e-6);
        let (hx, hz) = (self.r[2] / l, self.r[8] / l);
        for i in [0, 2] {
            let w = self.wheels[i];
            let a = self.dir([0.0, w.rest + w.y, w.z]);
            let (x, y, z) = (self.p[0] + a[0], self.p[1] + a[1], self.p[2] + a[2]);
            let on = |u: f64, v: f64| { let (x, z) = (x + hx * u + hz * v, z + hz * u - hx * v); world.height_at(x, z, y) + world.kerb_at(x, z, y) };
            let (h, f, b) = (on(0.0, 0.0), on(E, 0.0), on(-E, 0.0));
            let mut g = ((f - b) / (2.0 * E)).clamp(-0.7, 0.7);
            if g.abs() > 0.4 && g * self.speed() < 0.0 { g = 0.0; } // a tyre rolls off an edge, it is not thrown forward by it
            let c = ((on(0.0, E) - h) / E).clamp(-0.7, 0.7);
            let surface = ((self.tick / SAMPLE + if i == 0 { 0 } else { 6 }) % 12 < 1).then(|| world.surface_at(x, z, y));
            let w = &mut self.wheels[i];
            (w.gx, w.gz) = (g * hx + c * hz, g * hz - c * hx);
            w.h = h.max((f + b) / 4.0 + h * 0.5);
            (w.sx, w.sz) = (x, z);
            if let Some(s) = surface { w.surface = s; }
        }
        let low = self.r[4] < 0.85 || self.balance.as_ref().is_some_and(|b| b.fallen);
        let road = self.wheels[0].h.min(self.wheels[2].h) - 0.02;
        for i in 0..self.points.len() {
            let k = self.points[i];
            let a = self.dir([k.x, k.y, k.z]);
            self.points[i].h = if low { world.height_at(self.p[0] + a[0], self.p[2] + a[2], self.p[1] + a[1] + 0.25) } else { road };
        }
    }

    /// A brush against a tree, a wall or a car: the rider takes it with knees and arms, so it slows and turns the motorcycle but does not
    /// tip it. Harder knocks keep their full leverage
    pub(super) fn braced(&mut self, j: V3, r: V3) -> V3 {
        let (dv, grounded) = (length(j) / self.spec.mass, self.grounded > 0);
        let Some(b) = &mut self.balance else { return r };
        if !b.rider || b.fallen || !grounded || dv < 0.05 { return r; }
        if dv < 6.0 { b.brace = 1.2; }
        r.map(|v| v * ((dv - 4.0) / 3.0).clamp(0.12, 1.0))
    }

    /// Narrow: three small circles low down. Every post stops it like a wall and stays where it is
    pub(super) fn walls_bike(&mut self, world: &dyn World) {
        const R: f64 = 0.2;
        let end = 0.39 * self.spec.length;
        for z in [end, -end, 0.0] {
            let a = self.dir([0.0, if z == 0.0 { -0.1 } else { -0.3 }, z - self.cg[2]]);
            let (x, zz, low) = (self.p[0] + a[0], self.p[2] + a[2], self.p[1] - self.cg[1]);
            let mut hit = world.collide(x, zz, R, low);
            if hit.is_none() {
                world.posts(x, zz, 1.0, &mut |_, p| {
                    let (dx, dz) = (x - p.x, zz - p.z);
                    let d = dx.hypot(dz);
                    if low > p.h || d >= p.r + R || d < 1e-6 { return; }
                    let (nx, nz) = (dx / d, dz / d);
                    hit = Some(Hit { x: p.x + nx * (p.r + R), z: p.z + nz * (p.r + R), nx, nz });
                });
            }
            let Some(c) = hit else { continue };
            let depth = (c.x - x).hypot(c.z - zz);
            let l = c.nx.hypot(c.nz).max(1e-9);
            let (nx, nz) = (c.nx / l, c.nz / l);
            self.p[0] += c.x - x;
            self.p[2] += c.z - zz;
            self.bounce([nx, 0.0, nz], [a[0] - nx * (R - depth), a[1], a[2] - nz * (R - depth)], 0.35, f64::INFINITY, [0.0; 3]);
        }
    }

    /// One picture of a motorcycle. A blow that stops it does not stop its rider
    pub(super) fn step_bike(&mut self, world: &dyn World, dt: f64, input: &Controls) {
        if self.balance.as_ref().is_some_and(|b| b.lift.is_some()) {
            self.hoist(dt);
            self.sample(world);
            return self.mirror();
        }
        let ridden = self.balance.as_ref().is_some_and(|b| b.rider && !b.fallen);
        let ctl = self.pedals(if ridden { input } else { &Controls { throttle: 0.0, brake: 0.0, steer: 0.0, handbrake: 0.0 } }, dt);
        let (before, known) = (self.v, self.impacts.len());
        self.scrape *= (-dt * 14.0).exp();
        self.acc = (self.acc + dt).min(0.1);
        while self.acc >= H {
            if self.tick % SAMPLE == 0 { self.walls_bike(world); self.sample(world); }
            else if self.tick % 2 == 0 && self.speed().abs() > 30.0 { self.walls_bike(world); }
            self.substep_bike(&ctl);
            self.tick += 1;
            self.acc -= H;
        }
        self.mirror();
        if !ridden { return; }
        let hard = self.impacts[known.min(self.impacts.len())..].iter().any(|i| !i.ground && i.dv > 5.5);
        let fallen = self.balance.as_ref().is_some_and(|b| b.fallen);
        if hard || fallen {
            let up = self.dir([0.0, 1.0, 0.0]);
            let k = if hard { 2.2 } else { 0.4 };
            let mut v: V3 = if hard { std::array::from_fn(|i| before[i] * 0.75 + self.v[i] * 0.25) } else { self.v };
            for i in 0..3 { v[i] += up[i] * k * 0.5; }
            v[1] += k * 0.35;
            self.ride(false);
            let b = self.balance.as_mut().unwrap();
            (b.park, b.thrown) = (0.0, Some(v));
        }
    }
    /// A blow from outside, given between two steps, may take the rider off as well
    pub fn unseat(&mut self, before: V3, dv: f64) {
        if dv < 5.5 || !self.ridden() || self.lies() { return; }
        let mut v: V3 = std::array::from_fn(|i| before[i] * 0.75 + self.v[i] * 0.25);
        v[1] += 1.6;
        self.ride(false);
        let b = self.balance.as_mut().unwrap();
        (b.park, b.thrown) = (0.0, Some(v));
    }
    pub fn take_thrown(&mut self) -> Option<V3> { self.balance.as_mut().and_then(|b| b.thrown.take()) }

    fn mirror(&mut self) { (self.wheels[1], self.wheels[3]) = (self.wheels[0], self.wheels[2]); }

    fn substep_bike(&mut self, ctl: &Controls) {
        let s = self.spec;
        let bike = s.bike.as_ref().expect("a motorcycle");
        let (h, r, p) = (H, self.r, self.p);
        let v = self.speed();
        let av = v.abs();
        let mut b = self.balance.take().expect("a motorcycle");
        let on = b.rider && !b.fallen;
        let one = on as u8 as f64;
        let legs = bike.legs.as_ref();
        let touch = (b.empty.mass / 100.0).min(1.0); // a light one is not thrown up by the road it lies on
        self.throttle = approach(self.throttle, ctl.throttle.clamp(0.0, 1.0) * one, h * 6.0);
        self.brake = approach(self.brake, if legs.is_some() { (0.6 * ctl.brake.clamp(0.0, 1.0)).max(ctl.handbrake.clamp(0.0, 1.0)) } else { ctl.brake.clamp(0.0, 1.0) } * one, h * 5.0);
        self.handbrake = approach(self.handbrake, ctl.handbrake.clamp(0.0, 1.0), h * 9.0);
        self.steer = approach(self.steer, ctl.steer.clamp(-1.0, 1.0) * one, h * if ctl.steer.abs() < 0.05 { 3.6 } else { 2.6 });

        // ---- the rider's balance; + is further to the left
        let phi = self.leans();
        let w = self.w;
        let roll = -(w[0] * r[2] + w[1] * r[5] + w[2] * r[8]);
        let v2 = (v * v).max(0.01);
        let road = self.wheels[0].surface.values().0.min(self.wheels[2].surface.values().0);
        let limit = bike.max_lean.min((s.mu * road * 0.5).atan()) * (1.0 - 0.35 * self.brake);
        let k = self.steer * ((s.steer_lock * 0.92).tan() / s.wheelbase).min(G * limit.tan() / v2);
        let goal = (v2 * k / G).atan().clamp(-limit, limit);
        b.want = approach(b.want, goal, h * if goal * b.want < 0.0 || goal.abs() < b.want.abs() { 1.3 } else { 0.75 }); // eases into a bend, comes upright a little quicker
        let err = phi - b.want;
        let quick = ((av - 1.2) / 3.5).clamp(0.0, 1.0);
        let way = if v < -0.3 { -1.0 } else { 1.0 };
        let d = if on {
            let turn = s.wheelbase / (v * v).max(12.0) * (G * phi.clamp(-1.1, 1.1).tan() * (v * v / 12.0).min(1.0) + (34.0 * err + 8.5 * roll)) * quick;
            (turn * way + (k * s.wheelbase).atan() * (1.0 - quick)).clamp(-s.steer_lock, s.steer_lock)
        } else { (phi * 0.32).clamp(-0.5, 0.5) * (av / 3.0).min(1.0) + noise(self.tick as f64 * H * 2.3, 7.7) * 0.02 }; // riderless: steady at speed, then it wobbles and falls
        self.steer_angle = approach(self.steer_angle, d, h * if on { 9.0 } else { 4.0 });
        b.foot = if on { (1.0 - (av - 0.5) / 1.6).clamp(0.0, 1.0) } else { 0.0 };

        // ---- engine, or the legs of the rider: their push fades as the pedals run away from the feet
        let mut axle = if let Some(l) = legs {
            let u = ((self.throttle - CALM) / (1.0 - CALM)).clamp(0.0, 1.0);
            self.rpm = 0.0;
            if on && self.gear > 0 && self.throttle > 0.02 {
                b.crank = (b.crank + v.max(1.2) / s.wheel_radius / l.ratio * h) % std::f64::consts::TAU;
                lerp(l.push[0], l.push[1], u) * (self.throttle / CALM).min(1.0) * (1.0 - (v.max(0.0) / lerp(l.end[0], l.end[1], u)).powi(2)).clamp(0.0, 1.0) * s.wheel_radius
            } else {
                let half = b.crank % std::f64::consts::PI;
                if on && av > 1.0 && half > 0.0 { b.crank = if std::f64::consts::PI - half < h * 3.0 { 0.0 } else { b.crank + h * 3.0 }; } // freewheeling: the pedals come level
                0.0
            }
        } else { self.engine_torque(self.wheels[2].omega, h) * one };
        let paddle = if legs.is_some() { 40.0 } else { 90.0 };
        if self.gear < 0 { axle = if on && self.throttle > 0.05 { ((-1.3 - v) * 260.0).clamp(-paddle, paddle) } else { 0.0 }; } // no reverse gear: paddles back with the feet
        let idle = on && self.throttle < 0.02;
        let coast = if idle && self.gear > 0 { if legs.is_some() { 0.25 * (1.6 - av).clamp(0.0, 1.0) } else { ((6.5 - av) / 2.5).clamp(0.0, 1.0) } } else { 0.0 };
        if axle > 0.0 && idle { axle = 0.0; } // clutch in: it rolls out and stops
        if b.park > 0.0 { b.park = if b.fallen || av > 3.6 { 0.0 } else { b.park - h }; }
        // what the bend leaves of the grip: a rider brakes and opens the gas less while leaning
        let share = if on { (1.0 - (phi.abs().min(1.0).tan() / (s.mu * road)).powi(2)).max(0.12).sqrt() } else { 1.0 };
        let loads = [self.wheels[0].load, self.wheels[2].load];
        let bite = |i: usize, q: f64| q * s.mu * road * loads[i] * s.wheel_radius * share + 6.0;
        axle = axle.clamp(-bite(1, 0.35), bite(1, 0.85));

        let (mut f, mut t) = ([0.0, -s.mass * G, 0.0], [0.0; 3]);
        let mut add = |a: V3, at: V3| { let c = cross(at, a); for i in 0..3 { f[i] += a[i]; t[i] += c[i]; } };
        let sp = length(self.v);
        let up = [r[1], r[4], r[7]];
        add(self.v.map(|v| -0.6 * s.drag_area * sp * v), up.map(|u| u * 0.12));
        let (cr, kc, ks) = (bike.crown, bike.rake.cos(), bike.rake.sin());
        let mut grounded = 0;
        let mut pinched = [false; 2];
        for i in 0..2 {
            let mut w = self.wheels[i * 2];
            let at: V3 = std::array::from_fn(|n| up[n] * (w.rest + w.y) + [r[2], r[5], r[8]][n] * w.z);
            let (_, drag, rough, wave) = w.surface.values();
            let grip_of = w.surface.values().0;
            let nl = 1.0 / (1.0 + w.gx * w.gx + w.gz * w.gz).sqrt();
            let n = [-w.gx * nl, nl, -w.gz * nl];
            if w.leak > 0.0 && w.flat < 1.0 { w.flat = (w.flat + w.leak * h).min(1.0); }
            if w.flat > 0.9 && !w.rim { w.worn += (w.omega.abs() * 0.02 + w.slip_speed * 0.05) * h; if w.worn > 6.0 { w.rim = true; self.pops.push(Pop { wheel: i * 2, burst: false, rim: true }); } }
            let (soft, rim) = (w.flat * w.flat, w.rim as u8 as f64);
            let rad = s.wheel_radius - soft * s.tyre_drop - rim * 0.018;
            w.steer = if i == 0 { self.steer_angle } else { 0.0 };
            // the axle, turned about the raked steering head
            let (sn, cs) = w.steer.sin_cos();
            let l = self.dir([cs, -sn * ks, -sn * kc]);
            let lean = dot(n, l); // sine of the camber
            let mut d: V3 = std::array::from_fn(|k| lean * l[k] - n[k]); // from the hub down to the road, in the wheel's plane
            let dl = length(d).max(1e-9);
            d = d.map(|v| v / dl);
            let a: V3 = std::array::from_fn(|k| at[k] + d[k] * (rad - cr) - n[k] * cr);
            let q: V3 = std::array::from_fn(|k| p[k] + a[k]);
            let ground = w.h + w.gx * (q[0] - w.sx) + w.gz * (q[2] - w.sz) + rough * 0.7 * (noise(q[0] / wave, q[2] / wave) + 0.45 * noise(q[0] * 3.1 / wave, q[2] * 3.1 / wave));
            let pen = (ground - q[1]) * n[1] + 0.008;
            let u = self.point_velocity(a);
            let mut load = 0.0;
            if pen > 0.0 { let rise = dot(u, n) + w.vy * dot(n, up); load = (s.tyre_stiffness * if rise > 0.3 && self.landed < 0.6 { pen.min(BACK) } else { pen } - s.tyre_damping * rise).clamp(0.0, 9000.0); }
            let mut fw = cross(l, n); // the way it rolls
            let hl = 1.0 / length(fw).max(1e-9);
            fw = fw.map(|v| v * hl);
            let side = cross(n, fw);
            let (vx, vy) = (dot(u, fw), dot(u, side));
            let ang = s.peak_angle * (1.0 + 1.4 * soft);
            let avx = vx.abs();
            let re = rad - cr * (1.0 - (1.0 - lean * lean).max(0.0).sqrt());
            let (sx, sy) = (w.omega * re - vx, -vy);
            let (mut fx, mut fy) = (0.0, 0.0);
            w.contact = load > 0.0;
            if load > 0.0 {
                grounded += 1;
                let rl = avx.max(0.3 * (w.omega * re).abs());
                w.ux = (w.ux + sx * h) / (1.0 + rl * h / s.relax_x);
                w.uy = (w.uy + sy * h) / (1.0 + avx * h / s.relax_y);
                let mu = s.mu * grip_of * (1.0 - s.load_sens * (load / 1200.0 - 1.0)).max(0.7) * (1.0 - soft * 0.35 - rim * 0.3);
                let camber = lean.clamp(-0.9, 0.9).asin().tan() * -0.85 / (2.64 * mu) * (avx / 1.5).min(1.0); // a round tyre laid over pushes towards the lean
                let (mut a1, mut a2) = (w.ux / s.relax_x / s.peak_slip, w.uy / s.relax_y / ang);
                let most = 1.0 + 8.0 * ((avx * avx + (w.omega * re).powi(2) + vy * vy).sqrt() / 2.5).min(1.0);
                let q0 = a1.hypot(a2);
                if q0 > most { let q = most / q0; w.ux *= q; w.uy *= q; a1 *= q; a2 *= q; }
                a2 += camber;
                let sl = a1.hypot(a2);
                let q = if sl > 1e-6 { mu * load * grip(sl) / sl } else { 0.0 };
                (fx, fy) = (a1 * q, a2 * q);
                let still = (1.0 - avx / 2.5).max(0.0);
                if still > 0.0 {
                    fx += sx * 180.0 * still;
                    fy += sy * 300.0 * still;
                    let (t, m) = (fx.hypot(fy), mu * load);
                    if t > m { fx *= m / t; fy *= m / t; }
                }
                w.slip = sl;
                w.slip_speed = sx.hypot(vy);
                w.power = fx.hypot(fy) * w.slip_speed;
            } else { w.ux *= 0.98; w.uy *= 0.98; (w.slip, w.slip_speed, w.power) = (0.0, 0.0, 0.0); }
            // the part of the force along the strut goes through the spring, the rest straight into the frame
            let c: V3 = std::array::from_fn(|k| n[k] * load + fw[k] * fx + side[k] * fy);
            let along = dot(c, up);
            let x = w.y;
            let mut sf = w.preload + s.spring[i] * x + if w.vy > 0.0 { s.bump[i] } else { s.rebound[i] } * w.vy;
            if x > s.travel[1] { let b = x - s.travel[1]; sf += 30000.0 * b + 1.2e6 * b * b + if w.vy > 0.0 { 900.0 * w.vy } else { 0.0 }; }
            sf = sf.max(if x < s.travel[0] + 0.015 { 0.0 } else { -400.0 });
            w.vy += ((along - sf) / s.wheel_mass - G * up[1]) * h;
            w.y += w.vy * h;
            if w.y < s.travel[0] { w.y = s.travel[0]; w.vy = w.vy.max(0.0); } else if w.y > 0.11 { w.y = 0.11; w.vy = w.vy.min(0.0); }
            pinched[i] = load > s.burst_load * 0.97 && w.flat == 0.0 && w.leak == 0.0 && self.landed > 1.0 && w.gx.abs() + w.gz.abs() < 0.03 && !(0.25..4.0).contains(&self.air_time) && av > 9.0;
            w.hit = (w.hit * 0.996).max(if load > 3200.0 { (load - 3200.0) / 5000.0 } else { 0.0 });
            w.load += (load - w.load) * 0.35;
            let fs = sf + s.wheel_mass * G * up[1];
            add(std::array::from_fn(|k| up[k] * fs + c[k] - up[k] * along), a);
            w.ride = rad;
            // spin and brakes
            let inertia = s.wheel_inertia + if i == 1 && legs.is_none() { 0.12 } else { 0.0 };
            w.omega += (if i == 1 { axle } else { 0.0 } - fx * re) / inertia * h;
            let slip = (w.omega * re - vx) / avx.max(1.0);
            w.abs = if self.brake > 0.05 && avx > 1.8 { if slip < -0.10 * share { (w.abs - h * 16.0).max(0.1) } else { (w.abs + h * 5.0).min(1.0) } } else { 1.0 }; // a rider who does not lock the front
            let mut tb = self.brake * (share * s.brake_torque * if i == 1 { 1.0 - s.brake_front } else { s.brake_front }).min(if on { bite(i, if i == 1 { 0.5 } else { 0.7 }) } else { 1e4 }) * w.abs;
            if i == 1 { tb += self.handbrake * share * share * s.handbrake_torque; }
            if self.hold { tb += 160.0; }
            tb += coast * 26.0 + if b.park > 0.0 { 70.0 } else { 0.0 } + (s.rolling * if legs.is_some() { 0.6 + 0.4 * drag } else { drag } + soft * 0.05) * load * re + w.drag * 40.0;
            let stop = tb / inertia * h;
            w.omega = if w.omega.abs() <= stop { 0.0 } else { w.omega - sign(w.omega) * stop };
            w.angle = (w.angle + w.omega * h) % std::f64::consts::TAU;
            self.wheels[i * 2] = w;
        }
        self.grounded = grounded * 2;
        self.landed = if grounded > 0 && (0.25..4.0).contains(&self.air_time) { 0.0 } else { self.landed + h };
        self.air_time = if grounded > 0 { 0.0 } else { self.air_time + h };

        // ---- feet, side stand and body weight: a couple about the length of the motorcycle, never more than a person can give
        let mut hold = 0.0;
        if on && grounded > 0 {
            let g = 1.0 - quick;
            hold = (-(2600.0 * (phi - (v2 * k / G).atan() * g) + 420.0 * roll)).clamp(-760.0, 760.0) * g - 26.0 * roll * quick;
        } else if on { hold = (-(260.0 * phi + 70.0 * roll)).clamp(-160.0, 160.0); } // in the air
        else if legs.is_some() && b.fallen && phi.abs() > 1.9 { hold = -70.0 * phi.signum(); } // a bicycle does not stay on its saddle and bars
        else if !b.rider && !b.fallen && if b.park > 0.0 { phi.abs() < 0.6 } else { av < 1.2 && phi > -0.05 && phi < 0.40 } { hold = (-(6500.0 * (phi - STAND) + 500.0 * roll)).clamp(-900.0, 900.0); }
        // body weight, knees and bars catch a slide or a kerb that the steering alone would lose; only a real blow takes the rider off
        if on && (quick > 0.0 || b.brace > 0.0) && grounded > 0 {
            let c = if b.brace > 0.0 { 1900.0 } else { 620.0 };
            hold += (-(2400.0 * err + 260.0 * roll)).clamp(-c, c) * if b.brace > 0.0 { 1.0 } else { quick };
        }
        if b.brace > 0.0 { b.brace -= h; }
        // a tail that steps out is caught before it comes round
        if on && grounded > 0 && av > 1.5 {
            let side = dot(self.v, [r[0], r[3], r[6]]);
            let bend = G * phi.clamp(-0.8, 0.8).tan() / av.max(4.0) * way;
            let m = (8000.0 * side.atan2(av) * way - 500.0 * (dot(w, up) - bend)).clamp(-1200.0, 1200.0) * quick;
            for i in 0..3 { t[i] += up[i] * m; }
        }
        for i in 0..3 { t[i] -= [r[2], r[5], r[8]][i] * hold; }
        // the rider's weight moves back and forth to keep both wheels down
        if on {
            let pitch = w[0] * r[0] + w[1] * r[3] + w[2] * r[6];
            let [lf, lr] = [self.wheels[0].load, self.wheels[2].load];
            let lift = if lf < 60.0 && lr > 200.0 { 1.0 } else if lr < 60.0 && lf > 200.0 { -1.0 } else { 0.0 };
            // off a ramp the nose follows the way of flight, so that it comes down on its wheels
            let nose = -r[5].clamp(-1.0, 1.0).asin();
            let path = -(self.v[1] * 0.6).atan2(self.v[0].hypot(self.v[2]).max(3.0)).clamp(-0.35, 0.35);
            let slope = ((self.wheels[2].h - self.wheels[0].h) / s.wheelbase).atan();
            let m = if grounded > 0 && self.landed < 0.6 { (-(3200.0 * (nose - slope) + 700.0 * pitch)).clamp(-2600.0, 2600.0) } // arms and legs take the landing, with gas or without
                else if grounded > 0 { lift * 130.0 - pitch * 30.0 } else { (-(900.0 * (nose - path) + 260.0 * pitch)).clamp(-420.0, 420.0) };
            for i in 0..3 { t[i] += [r[0], r[3], r[6]][i] * m; }
            if lift > 0.0 && r[5] > 0.22 { self.throttle = (self.throttle - h * 9.0).max(0.0); }
            if lift < 0.0 && r[5] < -0.10 { self.brake = (self.brake - h * 9.0).max(0.25); }
        }

        // ---- lying down: metal on the road
        for i in 0..self.points.len() {
            let k = self.points[i];
            let a = self.dir([k.x, k.y, k.z]);
            let pen = k.h - (p[1] + a[1]);
            if pen <= 0.0 { self.points[i].was = false; continue; }
            let u = self.point_velocity(a);
            if !k.was && u[1] < -1.2 && self.impacts.len() < 16 { self.impacts.push(Impact { dv: -u[1] * 0.4, speed: -u[1], point: [k.x, k.y + self.cg[1], k.z + self.cg[2]], dir: self.local([0.0, 1.0, 0.0]), ground: true }); }
            self.points[i].was = true;
            let n = (26000.0 * pen - if u[1] < 0.0 { 1500.0 } else { 500.0 } * u[1]).clamp(0.0, 9000.0) * touch;
            let slide = u[0].hypot(u[2]);
            let m = (0.46 * n).min(slide * 700.0 * touch) / slide.max(0.01);
            let (a1, c) = ([-u[0] * m, n, -u[2] * m], cross(a, [-u[0] * m, n, -u[2] * m]));
            for i in 0..3 { f[i] += a1[i]; t[i] += c[i]; }
            self.scrape = self.scrape.max((slide / 8.0).min(1.0) * (n / 900.0).min(1.0));
        }
        if !b.fallen && (phi.abs() > 1.12 || up[1] < 0.3) { b.fallen = true; self.hold = false; }

        // ---- integrate
        for i in 0..3 { self.v[i] += f[i] / s.mass * h; }
        let (mut lw, lt, i) = (self.local(self.w), self.local(t), s.inertia);
        lw[0] += (lt[0] - (i[2] - i[1]) * lw[1] * lw[2]) / i[0] * h;
        lw[1] += (lt[1] - (i[0] - i[2]) * lw[2] * lw[0]) / i[1] * h;
        lw[2] += (lt[2] - (i[1] - i[0]) * lw[0] * lw[1]) / i[2] * h;
        self.w = self.dir(lw.map(|v| v.clamp(-14.0, 14.0)));
        let o = self.w;
        for i in 0..3 { self.p[i] += self.v[i] * h; }
        let ([x, y, z, q], e) = (self.q, h / 2.0);
        let n = [x + e * (o[0] * q + o[1] * z - o[2] * y), y + e * (o[1] * q + o[2] * x - o[0] * z), z + e * (o[2] * q + o[0] * y - o[1] * x), q - e * (o[0] * x + o[1] * y + o[2] * z)];
        let l = 1.0 / n.iter().map(|a| a * a).sum::<f64>().sqrt();
        self.q = n.map(|v| v * l);
        self.to_matrix();
        self.balance = Some(b);
        for i in 0..2 { if pinched[i] { self.puncture(i * 2, 5.0); } }
    }
}
