//! Driving, carried over from the browser game's `physics.js` so that every vehicle behaves the same in both games.
//! Axes: x = left, y = up, z = forward in the car; the world is y-up and right-handed. SI units.
//! The body is a rigid body with six degrees of freedom. Each wheel has its own vertical motion, spin, and a tyre that
//! deflects before it slides. 480 steps a second; ground and walls are looked up 120 times a second.

use serde::Deserialize;
use std::sync::LazyLock;

mod bike;
pub use bike::{Balance, Bike, CALM, Legs};

pub const G: f64 = 9.81;
pub const H: f64 = 1.0 / 480.0;
const SAMPLE: u64 = 4;
/// Extra share of sideways grip up to 43 km/h, gone at 94: a street corner is only 8 to 12 m wide and is taken with keys.
const TOWN: f64 = 0.4;
/// How fast the handbrake swings the car round with the wheel turned, rad/s
const SWING: f64 = 1.9;
/// Extra grip during and just after a handbrake turn, so that the car goes where it points
const SCRUB: f64 = 0.7;
/// Heavier than this is a lorry or a bus
const HEAVY: f64 = 5000.0;
/// In a drift: the sideways grip, the largest angle of the tail (rad), and how much more wheelspin traction control allows
/// How much wider a front-driven car runs on full gas. A strong rear-driven one steps out instead: `POWER` is the share of a drift's angle
const WIDE: f64 = 0.13;
const POWER: f64 = 0.42;
const DRIFT_GRIP: f64 = 1.12;
const DRIFT_ANGLE: f64 = 0.58;
const DRIFT_SPIN: f64 = 1.0;
/// How fast a car in the air stops tumbling, 1/s: a little help, as in any driving game
const AIR: f64 = 1.3;

type V3 = [f64; 3];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Surface {
    #[default]
    Asphalt,
    Paving,
    Dirt,
    Grass,
}

impl Surface {
    /// grip, rolling resistance, roughness (m), length of the bumps (m)
    fn values(self) -> (f64, f64, f64, f64) {
        match self {
            Surface::Asphalt => (1.0, 1.0, 0.0022, 0.9),
            Surface::Paving => (0.93, 1.3, 0.005, 0.35),
            Surface::Dirt => (0.66, 3.2, 0.014, 1.1),
            Surface::Grass => (0.56, 5.0, 0.019, 1.5),
        }
    }
}

/// Where a circle was pushed to by a wall, and which way the wall faces.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub x: f64,
    pub z: f64,
    pub nx: f64,
    pub nz: f64,
}

pub trait World {
    /// Height of the ground below a point at height `y`.
    fn height_at(&self, x: f64, z: f64, y: f64) -> f64;
    /// How far the kerb of a street stands above the ground there: only wheels feel it
    fn kerb_at(&self, _x: f64, _z: f64, _y: f64) -> f64 { 0.0 }
    /// Trees, posts and fences that stand near a place, with the number of each
    fn posts(&self, _x: f64, _z: f64, _r: f64, _f: &mut dyn FnMut(u32, &Post)) {}
    fn collide(&self, x: f64, z: f64, r: f64, y: f64) -> Option<Hit>;
    fn surface_at(&self, x: f64, z: f64, y: f64) -> Surface;
    /// How deep the water is around somebody at height `y`; the ground below it is that much under 0
    fn water_at(&self, _x: f64, _z: f64, _y: f64) -> f64 { 0.0 }
    /// Walls of houses at any height, for whoever falls or flies past them
    fn side_at(&self, _x: f64, _z: f64, _r: f64, _y: f64) -> Option<Hit> { None }
    /// Is there a wall between two points close to each other?
    fn crosses(&self, _a: [f64; 2], _b: [f64; 2], _y: f64) -> bool { false }
}

/// Something thin that stands: the place of its foot, radius and height. `kind`: 0 fixed (thick trees, bollards), 1 thin tree, 2 traffic light,
/// 3 lamp or wire post, 4 sign, 5 piece of a fence, 6 bin or bench, 7 hedge
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Post { pub x: f64, pub z: f64, pub r: f64, pub h: f64, pub kind: u8 }
impl Post {
    /// Joules that break it; 0: nothing does
    pub fn cost(&self) -> f64 { if self.kind == 1 { 6e7 * self.r.powi(3) } else { [0.0, 0.0, 26000.0, 45000.0, 5000.0, 6000.0, 2500.0, 900.0][self.kind.min(7) as usize] } }
}
/// A car has broken a post: its number, how fast it was hit, and how the car goes on
#[derive(Clone, Copy, Debug)]
pub struct Fell { pub post: u32, pub speed: f64, pub v: V3 }

/// How a vehicle drives, with its driver in it
#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Spec {
    pub mass: f64,
    pub cg_height: f64,
    pub front_weight: f64,
    pub peak_torque: f64,
    pub converter: f64,
    /// pitch, yaw, roll
    pub inertia: V3,
    pub wheelbase: f64,
    pub half_track: f64,
    pub half_track_rear: f64,
    /// Middle of the body ahead of the middle between the axles
    pub body_centre: f64,
    pub length: f64,
    pub width: f64,
    pub height: f64,
    pub wheel_radius: f64,
    pub wheel_mass: f64,
    pub wheel_inertia: f64,
    pub tyre_stiffness: f64,
    pub tyre_damping: f64,
    /// front, rear
    pub spring: [f64; 2],
    pub bump: [f64; 2],
    pub rebound: [f64; 2],
    pub anti_roll: [f64; 2],
    pub travel: [f64; 2],
    pub mu: f64,
    pub load_sens: f64,
    pub peak_slip: f64,
    pub peak_angle: f64,
    pub relax_x: f64,
    pub relax_y: f64,
    pub steer_lock: f64,
    /// How far the rim sinks when the air is gone, and the load that pinches a tyre, N
    pub tyre_drop: f64,
    pub burst_load: f64,
    pub brake_torque: f64,
    pub brake_front: f64,
    pub handbrake_torque: f64,
    pub drag_area: f64,
    pub rolling: f64,
    pub engine_inertia: f64,
    pub idle: f64,
    pub redline: f64,
    pub cut: f64,
    /// rpm, Nm
    pub curve: Vec<(f64, f64)>,
    /// An electric motor in place of the engine: power in W, highest rpm
    pub electric: Option<(f64, f64)>,
    /// A belt drive: its lowest and highest ratio
    pub cvt: Option<(f64, f64)>,
    pub gears: Vec<f64>,
    pub reverse: f64,
    pub final_drive: f64,
    pub efficiency: f64,
    /// Share of the torque that goes to the front axle: 1 front-wheel drive, 0 rear-wheel drive
    pub front: f64,
    /// How firmly the two wheels of an axle are held together
    pub lsd: f64,
    /// Traction and stability control, 0 to 1
    pub tc: f64,
    /// How much the driven wheels turn the car, 0 to 1
    pub vector: f64,
    /// Below 1 the hands ask for less, so that a tall vehicle stays calm
    pub calm: f64,
    pub rear_grip: f64,
    /// N per (m/s)2, and the front axle's share of it
    pub downforce: f64,
    pub down_front: f64,
    /// Sideways and braking grip as shares of the tyre's own; the extra part acts at the centre of mass and adds no roll or dive
    pub side_grip: f64,
    pub brake_grip: f64,
    /// Short gears on a strong engine need a stiff calculation
    pub implicit: bool,
    /// How far the body has been lowered onto its wheels, metres
    #[serde(default)]
    pub drop: f64,
    /// Two wheels, and a rider who holds it up
    #[serde(default)]
    pub bike: Option<Bike>,
}

/// One entry of `cars.json`, which `tools/cars.mjs` writes from the browser game's own files
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub name: String,
    /// sedan, hetchbek, universal, krossover, jip, sport, superkar, kabriolet, pikap, miniven, furgon, avtobus, yuk, fura
    pub r#type: String,
    /// Top speed, km/h; 0 when the browser game does not name one
    pub top: f64,
    pub price: f64,
    /// How many times more it takes than an ordinary car
    pub tough: f64,
    pub paint: Option<String>,
    /// The driver's first
    pub seats: Vec<V3>,
    pub eye: V3,
    pub wheel: SteeringWheel,
    pub steer_tilt: f64,
    pub hood: V3,
    pub roof: bool,
    pub plates: Option<Plates>,
    /// The rear edge of the boot, and how wide a spoiler there may be; None: it cannot carry one
    pub spoiler: Option<[f64; 4]>,
    /// None: never drives by itself in the street
    pub street: Option<Street>,
    pub fit: Option<Fit>,
    /// Axles that are only drawn
    pub axles: Vec<Axle>,
    pub lamp_y: f64,
    /// Where it smokes and burns, if not under a bonnet in front
    pub fire: Option<V3>,
    /// Air brakes that sigh
    pub air: bool,
    pub voice: VoiceOf,
    pub spec: Spec,
}
impl Entry {
    /// A patrol car: somebody else's model with its own livery and lights on the roof
    pub fn police(&self) -> bool { self.r#type == "politsiya" }
    /// An ambulance of the 103
    pub fn ambulance(&self) -> bool { self.id == "tezyordam" }
    /// Has a siren and lamps on the roof
    pub fn rescue(&self) -> bool { self.police() || self.ambulance() }
    /// The name of its files in the packs
    pub fn file(&self) -> &str { if self.police() { "cobalt" } else { &self.id } }
}
#[derive(Deserialize, Debug, Clone, Copy)]
pub struct SteeringWheel { pub x: f64, pub y: f64, pub z: f64, pub r: f64 }
/// x, y, z and how far it leans back
#[derive(Deserialize, Debug)]
pub struct Plates { pub front: Option<[f64; 4]>, pub rear: Option<[f64; 4]> }
/// How a vehicle takes part in the traffic
#[derive(Deserialize, Debug)]
pub struct Street {
    /// How common, always there or taking turns within its group (car, super, work), and how many at once
    pub share: f64, pub core: bool, pub group: String, pub most: usize,
    pub bus: bool, pub big: bool, /// carries the plate of a firm
    pub company: bool, /// keeps to its own colours; the others mostly come in white, black and grey
    pub own: bool, pub paints: Vec<String>,
}
#[derive(Deserialize, Debug)]
pub struct Axle { pub x: f64, pub z: f64, pub rear: Option<bool>, pub turn: Option<f64> }
/// Seats, floor and dashboard for a model that came without them
#[derive(Deserialize, Debug)]
pub struct Fit { pub floor: Option<[f64; 4]>, #[serde(default)] pub seats: Vec<Vec<f64>>, pub dash: Option<V3> }
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct VoiceOf {
    pub cylinders: usize, #[serde(default)] pub two_stroke: bool, pub tone: Option<f64>, pub rough: Option<f64>, pub horn: Option<[f64; 2]>,
    pub whine: Option<f64>, pub diesel: Option<f64>, pub turbo: Option<f64>, pub burble: Option<f64>, pub top: Option<f64>,
}

/// All vehicles of the road. The place in this list is what computers on the network call a model by.
pub static CARS: LazyLock<Vec<Entry>> = LazyLock::new(|| serde_json::from_str(include_str!("cars.json")).expect("cars.json"));
pub fn car(id: &str) -> &'static Entry { CARS.iter().find(|c| c.id == id).unwrap_or_else(|| panic!("no car {id}")) }

fn lerp(a: f64, b: f64, t: f64) -> f64 { a + (b - a) * t }
fn approach(v: f64, to: f64, d: f64) -> f64 { if v < to { to.min(v + d) } else { to.max(v - d) } }
/// Like Math.sign: nothing for zero.
fn sign(v: f64) -> f64 { if v > 0.0 { 1.0 } else if v < 0.0 { -1.0 } else { 0.0 } }
fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn dot(a: V3, b: V3) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn length(a: V3) -> f64 { dot(a, a).sqrt() }

fn table(c: &[(f64, f64)], x: f64) -> f64 {
    if x <= c[0].0 { return c[0].1; }
    for w in c.windows(2) {
        if x < w[1].0 { return lerp(w[0].1, w[1].1, (x - w[0].0) / (w[1].0 - w[0].0)); }
    }
    c[c.len() - 1].1
}

fn hash(x: i32, z: i32) -> f64 {
    let mut h = x.wrapping_mul(374761393) ^ z.wrapping_mul(668265263);
    h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1274126177);
    (h ^ ((h as u32) >> 16) as i32) as u32 as f64 / 4294967296.0
}

fn noise(x: f64, z: f64) -> f64 {
    let (i, j) = (x.floor(), z.floor());
    let (mut u, mut v) = (x - i, z - j);
    u *= u * (3.0 - 2.0 * u);
    v *= v * (3.0 - 2.0 * v);
    let (i, j) = (i as i32, j as i32);
    lerp(lerp(hash(i, j), hash(i + 1, j), u), lerp(hash(i, j + 1), hash(i + 1, j + 1), u), v) * 2.0 - 1.0
}

/// Tyre curve: 1 at s = 1, falling to about 0.75 when sliding fast
fn grip(s: f64) -> f64 { (1.48 * (1.786 * s).atan()).sin() }

#[derive(Clone, Copy, Debug, Default)]
pub struct Wheel {
    pub front: bool,
    pub side: f64,
    pub x: f64,
    pub z: f64,
    pub rest: f64,
    preload: f64,
    /// Suspension travel and its speed
    pub y: f64,
    vy: f64,
    pub omega: f64,
    pub angle: f64,
    ux: f64,
    uy: f64,
    pub load: f64,
    pub steer: f64,
    pub slip: f64,
    pub slip_speed: f64,
    pub contact: bool,
    pub surface: Surface,
    h: f64,
    gx: f64,
    gz: f64,
    sx: f64,
    sz: f64,
    abs: f64,
    /// Height of the middle of the wheel above the road
    pub ride: f64,
    /// 0 full of air, 1 empty; share of it that leaves in a second; on the bare rim; how much of an empty tyre is worn away
    pub flat: f64, pub leak: f64, pub rim: bool, pub worn: f64, /// on or beside a kerb
    pub kerb: bool,
    /// Bent out of line, radians, and how much it rubs
    pub toe: f64, pub drag: f64,
    /// What sliding turns into heat, W, and how hot that has made the tyre
    pub power: f64, pub heat: f64,
    /// A kerb or a hole that the wheel hits
    pub hit: f64,
}

#[derive(Clone, Copy, Debug, Default)]
struct Corner { x: f64, y: f64, z: f64, h: f64, was: bool }

/// What the player asks for. `throttle` drives forward; `brake` brakes and then reverses. Steer: positive = left.
#[derive(Clone, Copy, Debug, Default)]
pub struct Controls {
    pub throttle: f64,
    pub brake: f64,
    pub steer: f64,
    pub handbrake: f64,
}

/// A blow against the car: change of speed in m/s and where, in the car's own axes.
#[derive(Clone, Copy, Debug)]
pub struct Impact { pub dv: f64, pub speed: f64, pub point: V3, /// which way the bodywork is pushed
    pub dir: V3, /// against the road, not against a wall or a car
    pub ground: bool }
/// Something happened to a tyre: it bursts or was cut, or the last rubber has gone
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pop { pub wheel: usize, pub burst: bool, pub rim: bool }

pub struct Car {
    pub spec: &'static Spec,
    cg: V3,
    pub p: V3,
    pub q: [f64; 4],
    pub v: V3,
    pub w: V3,
    r: [f64; 9],
    pub wheels: [Wheel; 4],
    points: [Corner; 16],
    pub impacts: Vec<Impact>,
    pub pops: Vec<Pop>,
    /// 0 to 1; share of the strokes that miss; false: the engine is dead
    pub power: f64, pub misfire: f64, pub alive: bool, dice: u32,
    pub rpm: f64,
    we: f64,
    /// -1 is reverse
    pub gear: i32,
    ratio: f64,
    from: f64,
    shift: f64,
    since_shift: f64,
    pub throttle: f64,
    pub brake: f64,
    pub handbrake: f64,
    steer: f64,
    pub steer_angle: f64,
    air: f64,
    lock: f64,
    hold: bool,
    is_cut: bool,
    /// Share of the engine's best torque, for the sound
    pub engine_load: f64,
    pub scrape: f64,
    acc: f64,
    tick: u64,
    asked: f64,
    /// Sideways and braking grip now, as shares of the tyre's own, and what the road can hold sideways, m/s2
    side: f64,
    bite: f64,
    scrub: f64,
    grasp: f64,
    /// What traction control leaves of the torque, and how stiffly the driveline answers wheel speed
    cut_tc: f64,
    stiff: f64,
    /// Posts this car has broken since the game last looked
    pub felled: Vec<Fell>,
    /// Seconds for which a handbrake turn still has an effect
    slide: f64,
    /// How far this car can be drifted, 0 to 1, how much of a drift it is in now, the angle of the tail the hands hold, and whether the player keeps it going
    drifty: f64,
    pub drift: f64,
    lean: f64,
    drifting: bool,
    /// What the foot asks for before the lift in a bend, for how long it has asked for all of it on full lock (s), whether that alone began the slide, and what it leaves of the rear grip
    want: f64,
    wish: f64,
    eager: f64,
    pushed: bool,
    ease: f64,
    air_time: f64, /// seconds since it came down from a jump that tyres can take
    landed: f64,
    tilted: bool,
    brake_released: bool,
    stopped: f64,
    pub grounded: u32,
    /// Only motorcycles have one
    pub balance: Option<Box<Balance>>,
}

#[derive(Clone, Copy, Debug)]
pub struct Circles { pub r: f64, pub reach: f64, pub mid: f64, n: usize }
impl Circles {
    /// Places along the car: front, back, then inwards
    pub fn along(self) -> impl Iterator<Item = f64> + Clone {
        (0..self.n).map(move |i| self.mid + self.reach * (1.0 - 2.0 * (if i % 2 == 1 { self.n - 1 - i / 2 } else { i / 2 }) as f64 / (self.n - 1) as f64))
    }
}

impl Spec {
    /// How far a car can be drifted, 0 to 1: power on the rear wheels decides, weight takes it away. Front-wheel drive, ordinary cars
    /// and lorries: 0, a short handbrake turn is all they do. More power from the garage raises it by itself.
    pub fn drift(&self) -> f64 {
        let turn = std::f64::consts::PI / 30.0;
        let watt = self.electric.map_or_else(|| self.curve.iter().map(|(n, t)| n * t).fold(0.0, f64::max) * turn, |e| e.0);
        let rear = if self.front > 0.0 { 1.2 * (1.0 - self.front) } else { 1.0 };
        let d = ((watt / 735.5 / (self.mass / 1000.0) - 60.0) / 170.0).clamp(0.0, 1.0) * rear * ((2900.0 - self.mass) / 900.0).clamp(0.0, 1.0);
        if d < 0.3 { 0.0 } else { d.min(1.0) }
    }

    /// Circles along the car, used against walls and other cars: radius and places along the car's length
    pub fn circles(&self) -> Circles {
        let r = self.width / 2.0 - 0.02;
        let reach = self.length / 2.0 - r;
        Circles { r, reach, mid: self.body_centre, n: 3.max((reach * 2.0 / 1.9).ceil() as usize + 1) }
    }
}

impl Car {
    pub fn new(world: &dyn World, spec: &'static Spec, x: f64, z: f64, heading: f64) -> Self {
        let l = spec.wheelbase;
        let cz = l / 2.0 - l * (1.0 - spec.front_weight);
        let wheels = std::array::from_fn(|i| {
            let front = i < 2;
            let share = (if front { spec.front_weight } else { 1.0 - spec.front_weight }) / 2.0;
            let side = if i % 2 == 1 { -1.0 } else { 1.0 };
            Wheel {
                front, side, x: side * if front { spec.half_track } else { spec.half_track_rear }, z: (if front { l / 2.0 } else { -l / 2.0 }) - cz,
                rest: spec.wheel_radius - spec.cg_height + spec.drop, preload: spec.mass * share * G - spec.wheel_mass * G,
                load: spec.mass * share * G, contact: true, abs: 1.0, ride: spec.wheel_radius, ..Default::default()
            }
        });
        const P: [V3; 8] = [
            [0.745, 0.24, 2.12], [0.745, 0.25, -2.12], [0.845, 0.24, 0.0], [0.725, 0.8, 2.0],
            [0.695, 0.98, -2.05], [0.865, 0.85, 0.0], [0.56, 1.44, 0.45], [0.58, 1.49, -0.7],
        ];
        let points = std::array::from_fn(|i| {
            let [x, y, z] = P[i / 2];
            let (x, y, z) = (x * spec.width / 1.69, y * spec.height / 1.52, z * spec.length / 4.43 + spec.body_centre);
            Corner { x: if i % 2 == 1 { -x } else { x }, y: y - spec.cg_height, z: z - cz, ..Default::default() }
        });
        let mut car = Car {
            spec, cg: [0.0, spec.cg_height, cz], p: [0.0; 3], q: [0.0, 0.0, 0.0, 1.0], v: [0.0; 3], w: [0.0; 3], r: [0.0; 9], wheels, points,
            impacts: Vec::new(), felled: Vec::new(), pops: Vec::new(), power: 1.0, misfire: 0.0, alive: true, dice: 4711, rpm: spec.idle, we: 0.0, gear: 1, ratio: 0.0, from: 0.0, shift: 0.0, since_shift: 9.0, throttle: 0.0, brake: 0.0,
            handbrake: 0.0, steer: 0.0, steer_angle: 0.0, air: 0.0, lock: 0.0, hold: true, is_cut: false, engine_load: 0.0, scrape: 0.0, acc: 0.0,
            tick: 0, asked: 0.0, side: spec.side_grip, bite: 1.0, scrub: 1.0, grasp: G, slide: 0.0, drifty: 0.0, drift: 0.0, lean: 0.0, drifting: false, want: 0.0, wish: 0.0, eager: 0.0, pushed: false, ease: 1.0, air_time: 0.0, landed: 9.0, cut_tc: 1.0, stiff: 0.0, tilted: false, brake_released: true, stopped: 0.0, grounded: 4, balance: Balance::of(spec),
        };
        if car.is_bike() { car.two_wheels(); }
        car.reset(world, x, z, heading, 1e3);
        car
    }

    pub fn reset(&mut self, world: &dyn World, x: f64, z: f64, heading: f64, y: f64) {
        let s = self.spec;
        let h = world.height_at(x, z, y);
        self.q = [0.0, (heading / 2.0).sin(), 0.0, (heading / 2.0).cos()];
        self.p = [x + heading.sin() * self.cg[2], h + s.cg_height - s.drop, z + heading.cos() * self.cg[2]];
        self.v = [0.0; 3];
        self.w = [0.0; 3];
        for w in &mut self.wheels {
            (w.y, w.vy, w.omega, w.ux, w.uy, w.steer, w.abs) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0);
            (w.flat, w.leak) = (0.0, 0.0);
        }
        self.rpm = s.idle;
        self.we = s.idle * std::f64::consts::PI / 30.0;
        self.gear = 1;
        self.ratio = s.gears[0];
        (self.shift, self.since_shift, self.throttle, self.brake, self.handbrake) = (0.0, 9.0, 0.0, 0.0, 0.0);
        (self.steer, self.steer_angle, self.air, self.lock, self.hold) = (0.0, 0.0, 0.0, 0.0, true);
        (self.engine_load, self.scrape, self.acc, self.tick) = (0.0, 0.0, 0.0, 0);
        (self.asked, self.side, self.bite, self.scrub, self.grasp, self.slide) = (0.0, s.side_grip, 1.0, 1.0, G, 0.0);
        (self.cut_tc, self.stiff) = (1.0, 0.0);
        (self.drifty, self.drift, self.lean, self.drifting) = (s.drift(), 0.0, 0.0, false);
        (self.want, self.wish, self.eager, self.pushed, self.ease) = (0.0, 0.0, 0.0, false, 1.0);
        (self.air_time, self.landed) = (0.0, 9.0);
        self.impacts.clear();
        self.felled.clear();
        self.pops.clear();
        self.to_matrix();
        self.sample(world);
        self.settle(world);
        self.upright(world);
    }

    /// Lays the car on the slope it was placed on.
    fn settle(&mut self, world: &dyn World) {
        if self.is_bike() { return self.settle_bike(world); }
        let w = &self.wheels;
        let (l, t) = (self.spec.wheelbase, self.spec.half_track * 2.0);
        let pitch = (-(w[0].h + w[1].h - w[2].h - w[3].h) / (2.0 * l)).clamp(-0.5, 0.5);
        let roll = ((w[0].h + w[2].h - w[1].h - w[3].h) / (2.0 * t)).clamp(-0.5, 0.5);
        let mid = (w[0].h + w[1].h + w[2].h + w[3].h) / 4.0;
        let (y, qw0) = (self.q[1], self.q[3]);
        let ((qx, qw), (sz, cz)) = ((pitch.atan() / 2.0).sin_cos(), (roll.atan() / 2.0).sin_cos());
        let (a, b, c, d) = (qw0 * qx, y * qw, -y * qx, qw0 * qw); // yaw * pitch * roll
        self.q = [a * cz + b * sz, b * cz - a * sz, c * cz + d * sz, d * cz - c * sz];
        self.to_matrix();
        let up = self.dir([0.0, self.cg[1], self.cg[2]]);
        self.p[1] = mid + up[1] - self.spec.drop + 0.01;
        self.sample(world);
    }

    fn to_matrix(&mut self) {
        let [x, y, z, w] = self.q;
        self.r = [
            1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w),
            2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w),
            2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y),
        ];
    }
    /// From the car's axes to the world's
    pub fn dir(&self, a: V3) -> V3 {
        let r = &self.r;
        [r[0] * a[0] + r[1] * a[1] + r[2] * a[2], r[3] * a[0] + r[4] * a[1] + r[5] * a[2], r[6] * a[0] + r[7] * a[1] + r[8] * a[2]]
    }
    pub fn local(&self, a: V3) -> V3 {
        let r = &self.r;
        [r[0] * a[0] + r[3] * a[1] + r[6] * a[2], r[1] * a[0] + r[4] * a[1] + r[7] * a[2], r[2] * a[0] + r[5] * a[1] + r[8] * a[2]]
    }
    /// Forward speed, m/s
    pub fn speed(&self) -> f64 { self.r[2] * self.v[0] + self.r[5] * self.v[1] + self.r[8] * self.v[2] }
    pub fn heading(&self) -> f64 { self.r[2].atan2(self.r[8]) }
    pub fn upside_down(&self) -> bool { !self.is_bike() && self.r[4] < 0.35 }

    fn sample(&mut self, world: &dyn World) {
        if self.is_bike() { return self.sample_bike(world); }
        const E: f64 = 0.13;
        for i in 0..4 {
            let w = self.wheels[i];
            let a = self.dir([w.x, w.rest + w.y, w.z]);
            let (x, y, z) = (self.p[0] + a[0], self.p[1] + a[1], self.p[2] + a[2]);
            let on = |x: f64, z: f64| world.height_at(x, z, y) + world.kerb_at(x, z, y);
            let plain = world.height_at(x, z, y);
            let h = plain + world.kerb_at(x, z, y);
            let (fx, fz) = (self.r[2] * E, self.r[8] * E);
            let l = fx.hypot(fz).max(1e-6);
            let f = on(x + fx, z + fz);
            let b = on(x - fx, z - fz);
            let s = on(x + fz, z - fx);
            let mut g = ((f - b) / (2.0 * l)).clamp(-0.7, 0.7); // slope along and across the car
            if g.abs() > 0.4 && g * self.speed() < 0.0 { g = 0.0; } // a tyre rolls off an edge, it is not thrown forward by it
            let c = ((s - h) / l).clamp(-0.7, 0.7);
            let surface = ((self.tick / SAMPLE + if w.front { 0 } else { 6 }) % 12 < 1).then(|| world.surface_at(x, z, y));
            let w = &mut self.wheels[i];
            w.gx = (g * fx + c * fz) / l;
            w.gz = (g * fz - c * fx) / l;
            // a tyre rides on the highest part of a sharp kerb, not only the point under its centre
            w.h = h.max((f + b) / 4.0 + h * 0.5);
            w.kerb = w.h - plain > 0.02;
            (w.sx, w.sz) = (x, z);
            if let Some(s) = surface { w.surface = s; }
        }
        self.tilted = self.r[4] < 0.8;
        for i in 0..self.points.len() {
            let k = self.points[i];
            let a = self.dir([k.x, k.y, k.z]);
            let w = &self.wheels[if k.z > 0.0 { 0 } else { 2 } + if k.x > 0.0 { 0 } else { 1 }];
            // the slope of a kerb ends after a hand's breadth, the body must not climb on along it
            self.points[i].h = if self.tilted || w.kerb {
                world.height_at(self.p[0] + a[0], self.p[2] + a[2], self.p[1] + a[1] + 0.3)
            } else {
                w.h + w.gx * (self.p[0] + a[0] - w.sx) + w.gz * (self.p[2] + a[2] - w.sz)
            };
        }
    }

    /// Impulse (N s) at an arm from the centre of mass, world axes
    pub fn kick(&mut self, j: V3, r: V3) {
        let r = if self.is_bike() { self.braced(j, r) } else { r };
        let t = self.local(cross(r, j));
        let i = self.spec.inertia;
        let d = self.dir([t[0] / i[0], t[1] / i[1], t[2] / i[2]]);
        for k in 0..3 {
            self.v[k] += j[k] / self.spec.mass;
            self.w[k] += d[k];
        }
    }
    pub fn point_velocity(&self, r: V3) -> V3 {
        let t = cross(self.w, r);
        [self.v[0] + t[0], self.v[1] + t[1], self.v[2] + t[2]]
    }
    fn effective_mass(&self, n: V3, r: V3) -> f64 {
        let (i, c) = (self.spec.inertia, self.local(cross(r, n)));
        1.0 / (1.0 / self.spec.mass + c[0] * c[0] / i[0] + c[1] * c[1] / i[1] + c[2] * c[2] / i[2])
    }
    /// Hard contact against something with normal `n` that has its own mass and speed. Returns the closing speed.
    pub fn bounce(&mut self, n: V3, r: V3, mu: f64, other_mass: f64, other_v: V3) -> f64 {
        let u = self.point_velocity(r);
        let u = [u[0] - other_v[0], u[1] - other_v[1], u[2] - other_v[2]];
        let vn = dot(u, n);
        if vn >= 0.0 { return 0.0; }
        let m = 1.0 / (1.0 / self.effective_mass(n, r) + 1.0 / other_mass);
        let e = if vn < -6.0 { 0.06 } else { 0.06 + 0.16 * (1.0 + vn / 6.0) };
        let jn = -(1.0 + e) * vn * m;
        let t = [u[0] - vn * n[0], u[1] - vn * n[1], u[2] - vn * n[2]];
        let tl = length(t);
        let mut j = [n[0] * jn, n[1] * jn, n[2] * jn];
        if tl > 1e-3 {
            let d = [t[0] / tl, t[1] / tl, t[2] / tl];
            let jt = (mu * jn).min(tl / (1.0 / self.effective_mass(d, r) + 1.0 / other_mass));
            for k in 0..3 { j[k] -= d[k] * jt; }
        }
        self.kick(j, r);
        if -vn > 0.7 && self.impacts.len() < 16 {
            let l = self.local(r);
            self.impacts.push(Impact { dv: jn / self.spec.mass, speed: -vn, point: [l[0] + self.cg[0], l[1] + self.cg[1], l[2] + self.cg[2]], dir: self.local(n), ground: false });
        }
        self.scrape = self.scrape.max((tl / 12.0).min(1.0) * (0.25 + jn / (900.0 * self.spec.mass / 1180.0)).min(1.0));
        -vn
    }

    pub fn circles(&self) -> Circles { self.spec.circles() }

    fn walls(&mut self, world: &dyn World) {
        let (circles, r) = (self.circles(), self.circles().r);
        for z in circles.along() {
            let a = self.dir([0.0, -0.05, z - self.cg[2]]);
            let (x, zz) = (self.p[0] + a[0], self.p[2] + a[2]);
            let Some(c) = world.collide(x, zz, r, self.p[1] - self.cg[1]) else { continue };
            let depth = (c.x - x).hypot(c.z - zz);
            let l = c.nx.hypot(c.nz).max(1e-9);
            let (nx, nz) = (c.nx / l, c.nz / l);
            let arm = [a[0] - nx * (r - depth), a[1], a[2] - nz * (r - depth)];
            self.p[0] += c.x - x;
            self.p[2] += c.z - zz;
            self.bounce([nx, 0.0, nz], arm, 0.38, f64::INFINITY, [0.0; 3]);
        }
    }

    /// A blow stronger than a post can take breaks it: the car loses only what that cost, and `felled` tells the game to let it fall.
    /// Anything else stops the car dead.
    fn posts(&mut self, world: &dyn World) {
        let s = self.spec;
        let r = self.r;
        let low = self.p[1] - self.cg[1];
        if r[4] < 0.2 || low > 2.5 { return; }
        let (hw, hl) = (s.width / 2.0 - 0.04, s.length / 2.0 - 0.04);
        let (mut near, mut n) = ([(0u32, Post { x: 0.0, z: 0.0, r: 0.0, h: 0.0, kind: 0 }); 12], 0);
        let felled = &self.felled;
        world.posts(self.p[0], self.p[2], hl + 1.2, &mut |i, p| if n < near.len() && low <= p.h && !felled.iter().any(|f| f.post == i) { near[n] = (i, *p); n += 1; });
        let k = 1.0 / r[2].hypot(r[8]).max(1e-9);
        let (fx, fz, off) = (r[2] * k, r[8] * k, s.body_centre - self.cg[2]);
        for (id, post) in &near[..n] {
            let (dx, dz) = (post.x - self.p[0], post.z - self.p[2]);
            let (a, b) = (dx * fx + dz * fz - off, dx * fz - dz * fx); // ahead of the middle of the body, and to its left
            let (mut ta, mut tb) = (a.clamp(-hl, hl), b.clamp(-hw, hw));
            let (mut na, mut nb) = (ta - a, tb - b);
            let mut d = na.hypot(nb);
            let mut deep = post.r - d;
            if deep <= 0.0 { continue; }
            if d < 1e-6 { // its middle is inside: out through the nearest side
                if hl - a.abs() < hw - b.abs() { na = if a > 0.0 { -1.0 } else { 1.0 }; nb = 0.0; ta = -hl * na; deep = post.r + hl - a.abs(); }
                else { nb = if b > 0.0 { -1.0 } else { 1.0 }; na = 0.0; tb = -hw * nb; deep = post.r + hw - b.abs(); }
                d = 1.0;
            }
            (na, nb) = (na / d, nb / d);
            let n = [fx * na + fz * nb, 0.0, fz * na - fx * nb];
            let arm = [fx * (ta + off) + fz * tb, -0.05, fz * (ta + off) - fx * tb];
            let vn = -dot(self.point_velocity(arm), n);
            let (cost, m) = (post.cost(), self.effective_mass(n, arm));
            let left = vn * vn - 2.0 * cost / m;
            if cost > 0.0 && vn > 0.0 && left > 0.0 {
                let j = m * (vn - left.sqrt());
                self.kick([n[0] * j, 0.0, n[2] * j], arm);
                if self.felled.len() < 32 { self.felled.push(Fell { post: *id, speed: vn, v: self.v }); }
                if j / s.mass > 0.15 && self.impacts.len() < 16 {
                    let l = self.local(arm);
                    self.impacts.push(Impact { dv: j / s.mass, speed: vn, point: std::array::from_fn(|i| l[i] + self.cg[i]), dir: self.local(n), ground: false });
                }
            } else {
                self.p[0] += n[0] * deep;
                self.p[2] += n[2] * deep;
                self.bounce(n, arm, 0.35, f64::INFINITY, [0.0; 3]);
            }
        }
    }

    /// Automatic gearbox: picks the gear from road speed and pedal, like the real 6-speed
    fn gearbox(&mut self, turbine_base: f64, dt: f64) {
        let s = self.spec;
        let th = self.throttle;
        if let Some((lo, hi)) = s.cvt { // it slides to the ratio that keeps the engine at the speed the throttle asks for
            let want = lerp(s.idle * 2.2, s.redline * 0.88, (th * 1.15).min(1.0)) * std::f64::consts::PI / 30.0;
            self.ratio = if self.gear < 0 { -s.reverse } else { approach(if self.ratio < 0.0 { lo } else { self.ratio }, (want / turbine_base.max(1.0)).clamp(hi, lo), dt * lo * 1.2) };
            return;
        }
        let n = s.gears.len() as i32;
        self.since_shift += dt;
        let target = if self.gear < 0 { -s.reverse } else { s.gears[self.gear as usize - 1] };
        if self.shift > 0.0 {
            self.shift -= dt;
            self.ratio = lerp(target, self.from, (self.shift / 0.28).clamp(0.0, 1.0).powf(1.6));
            if self.shift <= 0.0 { self.ratio = target; self.shift = 0.0; }
            return;
        }
        self.ratio = target;
        if self.gear < 0 || self.since_shift < if th > 0.8 { 0.55 } else { 0.9 } { return; }
        let rpm = |g: i32| turbine_base * s.gears[g as usize - 1] * 30.0 / std::f64::consts::PI;
        let k = s.redline / 6300.0;
        let low = if s.redline < 3600.0 { s.idle * (1.0 - th) } else { 0.0 }; // a lorry keeps well above its high idle
        let up = (1750.0 + 4400.0 * th.powf(1.5)) * k + low * 0.9;
        let down = (1080.0 + 3300.0 * (th - 0.3).max(0.0).powf(1.25)) * k + low * 0.75;
        let mut g = self.gear;
        if g < n && rpm(g) > up && rpm(g + 1) > down * 1.08 {
            g += 1;
        } else if g > 1 && rpm(g) < down && rpm(g - 1) < 5900.0 * k {
            g -= 1;
            while th > 0.85 && g > 1 && rpm(g - 1) < 5000.0 * k { g -= 1; }
        }
        if g != self.gear {
            self.from = self.ratio;
            self.gear = g;
            self.shift = 0.28;
            self.since_shift = 0.0;
        }
    }

    /// One-speed electric drive: full torque from rest, then constant power, and gentle braking on lift-off
    fn motor(&mut self, base: f64, h: f64, (power, top): (f64, f64)) -> f64 {
        let s = self.spec;
        let (wm, dir) = (base.max(0.0), if self.gear < 0 { -1.0 } else { 1.0 });
        let rpm = wm * 30.0 / std::f64::consts::PI;
        self.air += (self.throttle - self.air) * h * 16.0;
        (self.ratio, self.rpm, self.we) = (dir, rpm, wm);
        let cap = if self.alive { self.power } else { 0.0 } * s.peak_torque.min(power / wm.max(1.0)) * ((top * if dir < 0.0 { 0.16 } else { 1.0 } - rpm) / 250.0).clamp(0.0, 1.0);
        let mut t = cap * self.air;
        if self.air < 0.02 && self.alive {
            t += s.peak_torque * if rpm >= 120.0 { -0.10 * ((rpm - 120.0) / 600.0).min(1.0) } else if self.hold || self.brake > 0.05 { 0.0 } else { 0.035 };
        }
        self.engine_load = t / s.peak_torque;
        t * dir * s.final_drive * if t > 0.0 { s.efficiency } else { 1.0 }
    }

    /// Torque at the driven axle for its present speed: engine, converter and gears, or an electric motor
    fn engine_torque(&mut self, wd: f64, h: f64) -> f64 {
        let s = self.spec;
        let base = wd * s.final_drive * if self.gear < 0 { -1.0 } else { 1.0 };
        if let Some(e) = s.electric { return self.motor(base, h, e); }
        if self.tick % SAMPLE == 0 { self.gearbox(base.max(0.0), h * SAMPLE as f64); }
        let wt = (base * self.ratio.abs()).max(0.0);
        let rpm = self.we * 30.0 / std::f64::consts::PI;
        self.air += (self.throttle - self.air) * h * 14.0; // manifold filling
        if rpm > s.cut { self.is_cut = true } else if rpm < s.cut - 180.0 { self.is_cut = false }
        let idle = ((s.idle - rpm) * 0.006 + 0.10).clamp(0.0, 0.4);
        let open = self.air.max(idle);
        let part = 1.0 - (1.0 - open).max(0.0).powf(1.0 + 1600.0 / rpm.max(700.0) * 1.4);
        let miss = self.misfire > 0.0 && { self.dice = self.dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (self.dice >> 8) as f64 / 16_777_216.0 < self.misfire };
        let mut te = if self.is_cut || miss || !self.alive { 0.0 } else { self.power * table(&s.curve, rpm) * part * if self.shift > 0.0 { 0.55 } else { 1.0 } };
        self.engine_load = te / s.peak_torque;
        te -= (9.0 + rpm * 0.0021 + (1.0 - self.air) * rpm * 0.0026) * s.peak_torque / 134.0 * (rpm / 200.0).min(1.0);
        let sr = wt / self.we.max(20.0);
        let cap = s.converter * (0.35 + 0.65 * (self.we / 200.0).min(1.0));
        let (mut pump, mut turb);
        if sr <= 1.0 {
            pump = cap * self.we * self.we * ((1.0 - sr) / 0.2).min(1.0);
            turb = pump * (1.95 - 1.1 * sr).max(1.0);
        } else {
            pump = -cap * wt * wt * ((sr - 1.0) / 0.3).min(1.0) * 0.55;
            turb = pump;
        }
        let lockable = self.gear >= if s.cvt.is_some() { 1 } else { 2 } && self.shift <= 0.0 && wt > 125.0 * (s.redline / 4000.0).min(1.0) && self.throttle < 0.92 && sr > 0.8;
        self.lock = approach(self.lock, if lockable { 1.0 } else { 0.0 }, h * if lockable { 2.2 } else { 10.0 });
        if self.lock > 0.0 {
            let c = ((self.we - wt) * 9.0).clamp(-1.3 * s.peak_torque, 1.3 * s.peak_torque) * self.lock;
            pump = pump * (1.0 - self.lock) + c;
            turb = turb * (1.0 - self.lock) + c;
        }
        self.stiff = (self.lock * 9.0 + (1.0 - self.lock) * 5.5 * cap * self.we.max(wt)) * (self.ratio * s.final_drive).powi(2);
        self.we = (self.we + (te - pump) / s.engine_inertia * h).max(0.0);
        self.rpm = self.we * 30.0 / std::f64::consts::PI;
        turb * self.ratio * s.final_drive * if turb > 0.0 { s.efficiency } else { 1.0 }
    }

    /// What the driver's hands do with the wheel. Steer asks for a rate of turn: at walking pace that is an angle of the wheels,
    /// at speed it is what the tyres can hold. The hands ease off before the front pushes wide and catch the tail when it steps out.
    fn hands(&mut self, v: f64, lateral: f64, yaw: f64) -> f64 {
        let s = self.spec;
        self.scrub = 1.0 + SCRUB * (self.slide * 2.0).min(1.0) * (1.0 - self.drift);
        self.side = s.side_grip * (1.0 + TOWN * if s.mass > HEAVY { 0.5 } else { 1.0 } * ((26.0 - v.abs()) / 14.0).clamp(0.0, 1.0)) * self.scrub;
        if self.drift > 0.0 { self.side += (DRIFT_GRIP - self.side) * self.drift * if self.pushed { POWER * 0.7 } else { 1.0 }; }
        self.bite = 1.0 + (s.brake_grip - 1.0) * self.brake;
        let (side, lock) = (self.side, s.steer_lock * if s.mass > HEAVY { 1.0 } else { 1.14 });
        let w = &self.wheels;
        let (l, a, b) = (s.wheelbase, w[0].z, -w[2].z);
        let road = w[0].surface.values().0;
        let (left, right) = (w[0].load + w[2].load, w[1].load + w[3].load);
        let tip = 1.0 - 0.6 * (((left - right).abs() / (left + right).max(1.0) - 0.74) / 0.26).clamp(0.0, 1.0);
        let most = if v < 0.0 { 0.35 } else { 1.0 } * (1.0 + s.calm) / 2.0 * tip * 0.93 * s.mu * side * road * (G + s.downforce * v * v / s.mass);
        let (push, way) = (self.steer.abs(), sign(self.steer));
        let front = if s.mass > HEAVY || s.front <= 0.0 { 0.0 } else if s.front < 1.0 { 0.4 } else { 1.0 };
        let part = push * (2.0 - push) * (1.0 - WIDE * self.wish * ((v - 6.0) / 6.0).clamp(0.0, 1.0) * front);
        let slow = way * (lock * push).min((l * most * part / (v * v).max(1.0)).atan() + 0.03 * push);
        let k = ((v - 3.0) / 4.0).clamp(0.0, 1.0);
        let mut rate = way * (v.abs() * (lock * push).tan() / l).min(most * part / v.abs().max(1.0));
        self.asked = rate;
        self.grasp = most;
        if k == 0.0 { return slow; }
        let tail = (lateral - yaw * b).atan2(v);
        let room = s.peak_angle * (1.05 + if self.drifty > 0.0 { 9.0 } else { 6.0 } * self.handbrake);
        if tail.abs() > room {
            let back = rate + 6.0 * (tail - sign(tail) * room);
            // after a handbrake turn the player who still holds the key wants the nose to stay round
            rate = if self.slide > 0.0 && way * back < way * rate * 0.3 { rate * 0.3 } else { back };
        }
        if self.drift > 0.0 { // the hands hold the tail at the angle that the key asks for, and countersteer by themselves
            let held = (self.steer * most * 0.8 / v.max(5.0) + 5.0 * (tail - self.lean)).clamp(-2.4, 2.4);
            rate += (held - rate) * self.drift;
            self.asked = rate;
        }
        let grips = s.mu * side * road * (w[0].load + w[1].load);
        let need = (s.mass * b / l * v * rate + s.inertia[1] * 7.0 * (rate - yaw) / a) / grips.max(s.mass);
        let r = need.clamp(-0.985, 0.985);
        let slip = sign(r) * (r.abs().asin() / 1.48).tan() / 1.786 * s.peak_angle;
        let d = ((lateral + yaw * a).atan2(v) + slip).clamp(-lock, lock);
        slow + (d - slow) * k
    }

    fn substep(&mut self, ctl: &Controls) {
        let s = self.spec;
        let h = H;
        // ---- driver: feet and hands take time
        let v = self.speed();
        let av = v.abs();
        let pedal = |now: f64, want: f64, on: f64, off: f64| approach(now, want.clamp(0.0, 1.0), h * if want > now { on } else { off });
        self.throttle = pedal(self.throttle, ctl.throttle, 5.0, 8.0);
        self.wish = approach(self.wish, self.want, h * 5.0);
        self.brake = pedal(self.brake, ctl.brake, 11.0, 12.0);
        self.slide = if ctl.handbrake > 0.0 && self.steer != 0.0 { 1.2 } else { (self.slide - h).max(0.0) };
        self.handbrake = pedal(self.handbrake, ctl.handbrake, 9.0, 9.0);
        let want = ctl.steer.clamp(-1.0, 1.0);
        self.steer = approach(self.steer, want, h * if want.abs() < self.steer.abs() || want * self.steer < 0.0 { 8.0 } else { 5.0 });
        let r = self.r;
        let lateral = self.v[0] * r[0] + self.v[1] * r[3] + self.v[2] * r[6];
        let yaw = self.w[0] * r[1] + self.w[1] * r[4] + self.w[2] * r[7];
        if self.drifty > 0.0 { // a pull at the handbrake in a bend starts a drift, the throttle holds it
            let pull = ctl.handbrake > 0.0;
            let straight = self.steer.abs() < 0.2 && self.lean.abs() < 0.05 && yaw.abs() < 0.15;
            // and so does full gas on full lock in a strong car with rear-wheel drive, by less
            let gas = self.drifty > 0.4 && s.front <= 0.0 && self.want > 0.9 && self.steer.abs() > 0.85 && v > 9.0 && v < 32.0;
            self.eager = if gas { self.eager + h } else { 0.0 };
            if pull && self.steer != 0.0 && v > 7.0 { (self.drifting, self.pushed) = (true, false); }
            else if !self.drifting && self.eager > 0.3 { (self.drifting, self.pushed) = (true, true); }
            else if !pull && (self.throttle < 0.3 || straight) || v < 4.0 || ctl.brake > 0.1 { self.drifting = false; }
            let angle = self.drifty * DRIFT_ANGLE * if self.pushed { POWER } else { 1.0 } * (1.35 - av / 60.0).clamp(0.4, 1.0);
            self.drift = approach(self.drift, if self.drifting { 1.0 } else { 0.0 }, h * if self.drifting { 5.0 } else { 1.4 });
            self.lean = approach(self.lean, if self.drifting { -self.steer * angle } else { 0.0 }, h * 1.5);
        }
        // the power breaks the rear tyres loose until the tail is where it should be
        self.ease = if self.pushed && self.drift > 0.0 {
            let tail = (lateral + yaw * self.wheels[2].z).atan2(v.max(3.0));
            1.0 - self.drift * 0.32 * (1.0 + if self.steer < 0.0 { -1.0 } else { 1.0 } * tail / self.lean.abs().max(0.05)).clamp(0.0, 1.0)
        } else { 1.0 };
        let hands = self.hands(v, lateral, yaw);
        self.steer_angle = approach(self.steer_angle, hands, h * 7.0);
        let d = self.steer_angle;

        // ---- engine and gearbox
        let (front, all) = (s.front, s.front > 0.0 && s.front < 1.0);
        let (of, or) = ((self.wheels[0].omega + self.wheels[1].omega) / 2.0, (self.wheels[2].omega + self.wheels[3].omega) / 2.0);
        self.stiff = 0.0;
        let mut axle = self.engine_torque(of * front + or * (1.0 - front), h);
        let mut esc = 0.0;
        if s.tc > 0.0 { // traction control eases the engine when driven wheels spin or the tail steps out
            let spin = self.wheels.iter().filter(|w| if w.front { front > 0.0 } else { front < 1.0 }).fold(0.0f64, |a, w| a.max((w.omega * w.ride - av) / av.max(4.0)));
            let tail = if av > 6.0 { ((lateral + yaw * self.wheels[2].z).atan2(av).abs() - 0.09).max(0.0) * 3.0 * (1.0 - self.drift) } else { 0.0 };
            if tail > 0.0 && av > 8.0 { esc = (tail * 1.6).clamp(0.0, 1.0) * sign(yaw) * s.tc; }
            self.cut_tc = approach(self.cut_tc, (1.0 - (spin - 0.10 - DRIFT_SPIN * self.drift) * 5.0 - tail).clamp(1.0 - s.tc, 1.0), h * if spin > 0.1 || tail > 0.0 { 14.0 } else { 2.5 });
            if axle > 0.0 { axle *= self.cut_tc; }
        }

        // ---- forces on the body, gathered as force + torque
        let (mut f, mut t) = ([0.0, -s.mass * G, 0.0], [0.0; 3]);
        let mut add = |a: V3, at: V3| {
            let c = cross(at, a);
            for k in 0..3 { f[k] += a[k]; t[k] += c[k]; }
        };
        let drag = 0.5 * 1.2 * s.drag_area * length(self.v);
        add([-drag * self.v[0], -drag * self.v[1], -drag * self.v[2]], [0.0; 3]);
        let u = [r[1], r[4], r[7]];
        let p = self.p;
        let press = s.downforce * v * v;
        let down = [press * s.down_front, press * (1.0 - s.down_front)];
        if press > 0.0 && self.air_time <= 0.1 {
            for (w, n) in [(0, down[0]), (2, down[1])] { let z = self.wheels[w].z; add([-u[0] * n, -u[1] * n, -u[2] * n], [r[2] * z, r[5] * z, r[8] * z]); }
        }
        let lk = s.mass / 1180.0;
        self.grounded = 0;
        for i in 0..4 {
            let o = self.wheels[i ^ 1];
            let mut w = self.wheels[i];
            let a = if w.front { 0 } else { 1 };
            let side = self.side * if w.front { 1.0 } else { self.ease };
            let at = self.dir([w.x, w.rest + w.y, w.z]);
            let (cx, cy, cz) = (p[0] + at[0], p[1] + at[1], p[2] + at[2]);
            let (sf_mu, sf_roll, rough, wave) = w.surface.values();
            let nl = 1.0 / (1.0 + w.gx * w.gx + w.gz * w.gz).sqrt();
            let n = [-w.gx * nl, nl, -w.gz * nl];
            let ground = w.h + w.gx * (cx - w.sx) + w.gz * (cz - w.sz)
                + rough * (noise(cx / wave, cz / wave) + 0.45 * noise(cx * 3.1 / wave, cz * 3.1 / wave));
            // a leaking tyre loses height, side stiffness and grip; once the rubber is gone the car rolls on the rim
            if w.leak > 0.0 && w.flat < 1.0 { w.flat = (w.flat + w.leak * h).min(1.0); }
            if w.flat > 0.9 && !w.rim {
                w.worn += (w.omega.abs() * 0.02 + w.slip_speed * 0.05) * h;
                if w.worn > 6.0 { w.rim = true; self.pops.push(Pop { wheel: i, burst: false, rim: true }); }
            }
            let (soft, bare) = (w.flat * w.flat, if w.rim { 1.0 } else { 0.0 });
            let rad = s.wheel_radius - soft * s.tyre_drop - bare * 0.018;
            let pen = rad + 0.012 - (cy - ground) * n[1];
            let foot = [at[0] - n[0] * rad, at[1] - n[1] * rad, at[2] - n[2] * rad];
            let pv = self.point_velocity(foot);
            let up = dot(n, u);
            let mut load: f64 = 0.0;
            if pen > 0.0 && up > 0.15 {
                // squeezed flat, it gives back only a part of the blow
                let out = dot(pv, n) + w.vy * up;
                load = (s.tyre_stiffness * pen * (1.0 - 0.6 * out.clamp(0.0, 1.0) * ((pen - 0.03) / 0.03).clamp(0.0, 1.0)) - s.tyre_damping * out).max(0.0);
            }
            load = load.min(26000.0 * lk);
            // suspension
            let x = w.y;
            let c = if w.vy > 0.0 { s.bump[a] } else { s.rebound[a] };
            let fast = if w.vy.abs() > 0.35 { (0.35 + (w.vy.abs() - 0.35) * 0.45) * sign(w.vy) } else { w.vy };
            // the springs are set for the air pushing down, so the body does not sink at speed
            let mut fs = w.preload + down[a] / 2.0 + s.spring[a] * x + c * fast + s.anti_roll[a] * (x - o.y);
            if x > s.travel[1] {
                let b = x - s.travel[1];
                // the stop gives back only a part of what it took, or the car would jump again after every landing
                fs += lk * (60000.0 * b + 2.6e6 * b * b) * (1.0 - 0.65 * (-w.vy / 0.3).clamp(0.0, 1.0)) + if w.vy > 0.0 { lk * 2500.0 * w.vy } else { 0.0 };
            }
            if x <= s.travel[0] && fs < 0.0 { fs = 0.0; }
            fs = fs.max(if x < s.travel[0] + 0.02 { 0.0 } else { -1500.0 * lk });
            w.vy += ((load * up - fs) / s.wheel_mass - G * u[1]) * h;
            w.y += w.vy * h;
            if w.y < s.travel[0] { w.y = s.travel[0]; w.vy = w.vy.max(0.0); } else if w.y > 0.13 { w.y = 0.13; w.vy = w.vy.min(0.0); }
            if load > s.burst_load && w.flat == 0.0 && w.leak == 0.0 && (w.kerb || self.landed > 1.0) && !(0.25..2.6).contains(&self.air_time) && av > if w.kerb { 25.0 } else { 7.0 } { // pinched between a kerb and the rim
                let burst = load > 25500.0 * lk;
                w.leak = if burst { 4.0 } else { 0.2 };
                self.pops.push(Pop { wheel: i, burst, rim: false });
            }
            w.hit = (w.hit * 0.996).max((load - 9000.0 * lk) / (14000.0 * lk));
            w.load += (load - w.load) * 0.35;
            // a wheel at the end of its travel hangs on the body: nothing pushes off from the air
            let hangs = fs + (s.wheel_mass * G * u[1]).min(load);
            let sup = if w.y <= s.travel[0] { hangs.min(load) } else { hangs };
            add([u[0] * sup, u[1] * sup, u[2] * sup], at);
            // tyre
            w.steer = if w.front { d * (1.0 + 0.11 * w.side * sign(d) * (d.abs() * 2.0).min(1.0)) } else { 0.0 } + w.toe;
            let (ss, cc) = w.steer.sin_cos();
            let mut hd = [r[0] * ss + r[2] * cc, r[3] * ss + r[5] * cc, r[6] * ss + r[8] * cc];
            let dn = dot(hd, n);
            for k in 0..3 { hd[k] -= dn * n[k]; }
            let hl = 1.0 / length(hd).max(1e-9);
            for k in 0..3 { hd[k] *= hl; }
            let ld = cross(n, hd);
            let (vx, vy) = (dot(pv, hd), dot(pv, ld));
            let avx = vx.abs();
            let (sx, sy) = (w.omega * rad - vx, -vy);
            let mut fx = 0.0;
            w.contact = load > 0.0;
            if load > 0.0 {
                self.grounded += 1;
                let roll = avx.max(0.3 * (w.omega * rad).abs());
                w.ux = (w.ux + sx * h) / (1.0 + roll * h / s.relax_x);
                w.uy = (w.uy + sy * h) / (1.0 + avx * h / s.relax_y);
                let mut a1 = w.ux / s.relax_x / s.peak_slip;
                let mut a2 = w.uy / s.relax_y / (s.peak_angle * (1.0 + 1.3 * soft - 1.2 * bare));
                let mut sl = a1.hypot(a2);
                let most = 1.0 + 9.0 * (length([avx, w.omega * rad, vy]) / 2.5).min(1.0);
                if sl > most { let q = most / sl; w.ux *= q; w.uy *= q; a1 *= q; a2 *= q; sl = most; }
                let mu = s.mu * if w.front { 1.0 } else { s.rear_grip } * sf_mu * (1.0 - s.load_sens * (load / (2900.0 * lk) - 1.0)).max(0.6) * (1.0 - soft * 0.30 - bare * 0.28);
                let q = if sl > 1e-6 { mu * load * grip(sl) / sl } else { 0.0 };
                fx = a1 * q * if a1 * vx < 0.0 { self.bite * self.scrub } else { 1.0 };
                let mut fy = a2 * q * side;
                let still = (1.0 - avx / 2.5).max(0.0); // tyre rubber damping, needed near standstill
                if still > 0.0 {
                    fx += sx * 900.0 * lk * still;
                    fy += sy * 1500.0 * lk * still;
                    let (t, m) = (fx.hypot(fy), mu * load);
                    let m = m * side;
                    if t > m { fx *= m / t; fy *= m / t; }
                }
                w.slip = sl;
                w.slip_speed = sx.hypot(vy);
                w.power = fx.hypot(fy) * w.slip_speed;
                let bite = if fx * vx < 0.0 { self.bite * self.scrub } else { 1.0 };
                let (fo, ho) = (fy / side, fx / bite); // the tyre's own share acts at the road, the extra at the height of the centre of mass
                let (fe, he) = (fy - fo, fx - ho);
                add([hd[0] * ho + ld[0] * fo, hd[1] * ho + ld[1] * fo, hd[2] * ho + ld[2] * fo], foot);
                let k = dot(foot, u);
                add([hd[0] * he + ld[0] * fe, hd[1] * he + ld[1] * fe, hd[2] * he + ld[2] * fe], [foot[0] - u[0] * k, foot[1] - u[1] * k, foot[2] - u[2] * k]);
                // the normal force tilts with the ground: add its part across the strut
                add([(n[0] - up * u[0]) * load, (n[1] - up * u[1]) * load, (n[2] - up * u[2]) * load], foot);
            } else {
                w.ux *= 0.98; w.uy *= 0.98; w.slip = 0.0; w.slip_speed = 0.0; w.power = 0.0;
            }
            w.ride = (rad - 0.07).max(rad - pen.max(0.0));
            // wheel spin
            let share = if w.front { front } else { 1.0 - front };
            // `calm` slows the wheel's answer to the driveline: always for strong engines, for others only where one step would overshoot
            let (own, calm) = (s.wheel_inertia + if share > 0.0 { 0.25 } else { 0.0 }, self.stiff * share * share / 2.0 * h);
            let i_w = own + if s.implicit || s.peak_torque > 400.0 { calm } else { (calm - own).max(0.0) };
            let drive = if share > 0.0 {
                axle * share / 2.0 - (w.omega - o.omega) * s.lsd * lk - if all { (if w.front { of - or } else { or - of }) * 3.0 * lk } else { 0.0 }
            } else { 0.0 };
            w.omega += (drive - fx * rad) / i_w * h;
            let slip_r = (w.omega * rad - vx) / avx.max(1.0);
            w.abs = if self.brake > 0.05 && avx > 1.8 {
                if slip_r < -0.13 { (w.abs - h * 14.0).max(0.12) } else { (w.abs + h * 5.0).min(1.0) }
            } else { 1.0 };
            let mut tb = self.brake * self.bite * 1.1 * s.brake_torque * if w.front { s.brake_front } else { 1.0 - s.brake_front } / 2.0 * w.abs
                + if w.front { 0.0 } else { self.handbrake * self.scrub * s.handbrake_torque };
            if w.front && w.side * esc < 0.0 { tb += esc.abs() * s.brake_torque * 0.34; } // stability control brakes the outer front wheel
            if self.hold { tb += 700.0 * lk; }
            tb += (s.rolling * sf_roll + soft * 0.045 + bare * 0.03) * load * rad + w.drag * 260.0 * lk;
            let stop = tb / i_w * h;
            w.omega = if w.omega.abs() <= stop { 0.0 } else { w.omega - sign(w.omega) * stop };
            w.angle = (w.angle + w.omega * h) % std::f64::consts::TAU;
            self.wheels[i] = w;
        }

        // ---- bodywork touching the ground
        for i in 0..self.points.len() {
            let k = self.points[i];
            let at = self.dir([k.x, k.y, k.z]);
            let pen = k.h - (p[1] + at[1]);
            if pen <= 0.0 { self.points[i].was = false; continue; }
            let u = self.point_velocity(at);
            if !k.was && u[1] < -1.6 && self.impacts.len() < 16 {
                self.impacts.push(Impact { dv: -u[1] * 0.4, speed: -u[1], point: [k.x, k.y + self.cg[1], k.z + self.cg[2]], dir: self.local([0.0, 1.0, 0.0]), ground: true });
            }
            self.points[i].was = true;
            let load = (110000.0 * pen * (1.0 - 0.6 * (u[1] / 0.5).clamp(0.0, 1.0)) - if u[1] < 0.0 { 9000.0 } else { 2500.0 } * u[1]).clamp(0.0, 60000.0) * lk;
            let t = u[0].hypot(u[2]);
            let m = (0.42 * load).min(t * 4000.0 * lk) / t.max(0.01);
            add([-u[0] * m, load, -u[2] * m], at);
            self.scrape = self.scrape.max((t / 10.0).min(1.0) * (load / (5000.0 * lk)).min(1.0));
        }

        // the driven wheels help the car to the rate of turn the steering asks for and damp any swing
        if self.grounded > 2 && av > 4.0 {
            let hb = self.handbrake * if s.mass > HEAVY { 0.4 } else { 1.0 };
            let whirl = self.steer * hb * SWING * ((av - 4.0) / 4.0).clamp(0.0, 1.0);
            let aid = s.vector + hb * (1.0 - self.drift) + self.drift * 0.9;
            let most = s.mu * s.mass * G * s.half_track * 0.55 * aid * (1.0 + hb);
            let rate = (if hb > 0.1 && self.drift < 0.5 { whirl } else { self.asked } * sign(v)).clamp(-2.2, 2.2);
            let m = if hb > 0.1 && self.steer == 0.0 && self.drift == 0.0 { 0.0 } else { ((rate - yaw) * s.inertia[1] * 7.0 * aid).clamp(-most, most) };
            for k in 0..3 { t[k] += u[k] * m; }
        }

        // ---- integrate
        let i = s.inertia;
        for k in 0..3 { self.v[k] += f[k] / s.mass * h; }
        let (mut lw, lt) = (self.local(self.w), self.local(t));
        self.landed = if self.grounded > 0 && (0.25..2.6).contains(&self.air_time) { 0.0 } else { self.landed + h };
        self.air_time = if self.grounded > 0 { 0.0 } else { self.air_time + h };
        if self.air_time > 0.1 { lw[0] -= lw[0] * AIR * h; lw[2] -= lw[2] * AIR * h; }
        lw[0] += (lt[0] - (i[2] - i[1]) * lw[1] * lw[2]) / i[0] * h;
        lw[1] += (lt[1] - (i[0] - i[2]) * lw[2] * lw[0]) / i[1] * h;
        lw[2] += (lt[2] - (i[1] - i[0]) * lw[0] * lw[1]) / i[2] * h;
        self.w = self.dir(lw);
        for k in 0..3 { self.p[k] += self.v[k] * h; }
        let ([x, y, z, q], o, e) = (self.q, self.w, h / 2.0);
        let mut n = [
            x + e * (o[0] * q + o[1] * z - o[2] * y), y + e * (o[1] * q + o[2] * x - o[0] * z),
            z + e * (o[2] * q + o[0] * y - o[1] * x), q - e * (o[0] * x + o[1] * y + o[2] * z),
        ];
        let l = 1.0 / n.iter().map(|a| a * a).sum::<f64>().sqrt();
        for a in &mut n { *a *= l; }
        self.q = n;
        self.to_matrix();
    }

    /// `throttle` and `brake` as on a keyboard: chooses D or R the way a player expects.
    fn pedals(&mut self, input: &Controls, dt: f64) -> Controls {
        let (go, back) = (input.throttle.clamp(0.0, 1.0), input.brake.clamp(0.0, 1.0));
        let v = self.speed();
        if self.gear > 0 && back > 0.1 && go == 0.0 && v < 0.6 && self.brake_released {
            self.gear = -1; self.shift = 0.0; self.ratio = -self.spec.reverse;
        } else if self.gear < 0 && go > 0.1 && v > -0.6 {
            self.gear = 1; self.shift = 0.0; self.ratio = self.spec.gears[0];
        }
        // braking to a stop holds the car; reverse needs a new press or a short wait
        if v.abs() > 1.0 { self.brake_released = false; self.stopped = 0.0; } else {
            self.stopped += dt;
            if back < 0.1 || self.stopped > 0.45 { self.brake_released = true; }
        }
        let (throttle, brake) = if self.gear < 0 { (back, if v > 0.6 { go.max(back) } else { go }) } else { (go, back) };
        if throttle > 0.03 || v.abs() > 0.6 { self.hold = false; } else if v.abs() < 0.25 && length(self.v) < 0.5 { self.hold = true; }
        self.want = if self.gear > 0 { throttle * (1.0 - (brake * 1.5).min(1.0)) } else { 0.0 };
        // the brake wins over the throttle: a player often keeps W down while braking; and a car held on full lock lifts off by itself
        let throttle = if self.gear > 0 && v > 0.6 {
            let near = (((v * self.w[1]).abs() / self.grasp - 0.55) / 0.3).clamp(0.0, 1.0) * (1.0 - self.drift) * ((30.0 - v) / 8.0).clamp(0.0, 1.0);
            throttle * (1.0 - (brake * 1.5).min(1.0)) * (1.0 - 0.8 * near * self.steer.abs().min(1.0))
        } else { throttle };
        Controls { throttle, brake, steer: input.steer, handbrake: input.handbrake }
    }

    /// Already on the way with so many metres a second, in the gear for it
    pub fn launch(&mut self, speed: f64) {
        let s = self.spec;
        self.v = self.dir([0.0, 0.0, speed]);
        for w in &mut self.wheels { w.omega = speed / s.wheel_radius; }
        self.hold = false;
        if s.electric.is_some() { return; }
        let base = speed / s.wheel_radius * s.final_drive * 30.0 / std::f64::consts::PI;
        let g = s.gears.iter().rposition(|g| base * g >= 1500.0).unwrap_or(0);
        (self.gear, self.ratio, self.shift) = (g as i32 + 1, s.gears[g], 0.0);
        self.rpm = s.idle.max(base * self.ratio);
        self.we = self.rpm * std::f64::consts::PI / 30.0;
    }
    /// `seconds`: how long the air takes to leave; a cut is slow, a burst is instant
    pub fn puncture(&mut self, i: usize, seconds: f64) {
        let i = if self.is_bike() { i & 2 } else { i };
        let w = &mut self.wheels[i];
        if w.flat >= 1.0 { return; }
        if w.leak == 0.0 || seconds < 1.0 && w.leak < 1.0 { self.pops.push(Pop { wheel: i, burst: seconds < 1.0, rim: false }); }
        w.leak = w.leak.max(1.0 / seconds.max(0.05));
    }
    /// Tyres and engine as new
    pub fn mend(&mut self) {
        for w in &mut self.wheels { (w.flat, w.leak, w.rim, w.worn, w.toe, w.drag, w.heat, w.hit) = (0.0, 0.0, false, 0.0, 0.0, 0.0, 0.0, 0.0); }
        (self.power, self.misfire, self.alive) = (1.0, 0.0, true);
    }
    /// The point where a wheel touches the road, world axes
    pub fn foot(&self, i: usize) -> V3 { let w = &self.wheels[i]; let a = self.dir([w.x, w.rest + w.y - w.ride, w.z]); std::array::from_fn(|k| self.p[k] + a[k]) }

    pub fn step(&mut self, world: &dyn World, dt: f64, input: &Controls) {
        if self.is_bike() { return self.step_bike(world, dt, input); }
        let ctl = self.pedals(input, dt);
        self.scrape *= (-dt * 14.0).exp();
        self.acc = (self.acc + dt).min(0.1);
        while self.acc >= H {
            if self.tick % SAMPLE == 0 {
                self.walls(world);
                self.posts(world);
                self.sample(world);
            } else if self.tick % 2 == 0 && self.speed().abs() > 55.0 { self.walls(world); self.posts(world); } // above 200 km/h a lamp post passes in a few milliseconds
            self.substep(&ctl);
            self.tick += 1;
            self.acc -= H;
        }
    }

    /// Car origin (on the ground between the axles), moved forward by the part of a step still to come, so motion stays smooth.
    pub fn origin(&self) -> V3 {
        let a = self.dir([-self.cg[0], -self.cg[1], -self.cg[2]]);
        std::array::from_fn(|i| self.p[i] + a[i] + self.v[i] * self.acc)
    }
    /// Wheel centre in the car's own space, measured from its origin
    pub fn wheel_centre(&self, i: usize) -> V3 {
        let w = &self.wheels[i];
        [w.x, w.rest + w.y + self.cg[1], w.z + self.cg[2]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Flat { wall: Option<f64> }
    impl World for Flat {
        fn height_at(&self, _: f64, _: f64, _: f64) -> f64 { 0.0 }
        fn surface_at(&self, _: f64, _: f64, _: f64) -> Surface { Surface::Asphalt }
        fn collide(&self, x: f64, z: f64, r: f64, _: f64) -> Option<Hit> {
            let w = self.wall?;
            (z + r > w).then_some(Hit { x, z: w - r, nx: 0.0, nz: -1.0 })
        }
    }
    const FREE: Flat = Flat { wall: None };
    const GO: Controls = Controls { throttle: 1.0, brake: 0.0, steer: 0.0, handbrake: 0.0 };
    fn run(car: &mut Car, world: &dyn World, seconds: f64, c: Controls) { for _ in 0..(seconds * 60.0) as usize { car.step(world, 1.0 / 60.0, &c); } }

    /// Seconds out of three for which the tail stays out after a short pull at the handbrake in a bend at 60 km/h, and the speed after them
    fn drift(id: &str) -> (f64, f64) {
        let mut c = Car::new(&FREE, &car(id).spec, 0.0, 0.0, 0.0);
        c.launch(60.0 / 3.6);
        run(&mut c, &FREE, 0.4, Controls { steer: 1.0, handbrake: 1.0, ..GO });
        let mut out = 0.0;
        for _ in 0..180 {
            c.step(&FREE, 1.0 / 60.0, &Controls { steer: 1.0, ..GO });
            let tail = (c.v[0] * c.r[0] + c.v[2] * c.r[6] + c.w[1] * c.wheels[2].z).atan2(c.speed());
            if tail.abs() > 0.2 { out += 1.0 / 60.0; }
        }
        (out, length(c.v) * 3.6)
    }

    #[test]
    fn sports_cars_drift_and_others_only_slide_for_a_moment() {
        for id in ["arslon", "lochin", "suvori", "burgut", "alp", "ajdar", "tofon", "humo", "semurg", "yashin"] { let (t, v) = drift(id); assert!(t > 2.6 && v > 25.0, "{id}: {t:.1} s, {v:.0} km/h"); }
        for id in ["cobalt", "tico", "nexia", "chinor", "qoplon", "bus", "samosval"] { let (t, _) = drift(id); assert!(t < 0.7, "{id}: {t:.1} s"); }
    }

    struct Stands { post: Post, up: bool }
    impl World for Stands {
        fn height_at(&self, _: f64, _: f64, _: f64) -> f64 { 0.0 }
        fn surface_at(&self, _: f64, _: f64, _: f64) -> Surface { Surface::Asphalt }
        fn collide(&self, _: f64, _: f64, _: f64, _: f64) -> Option<Hit> { None }
        fn posts(&self, _: f64, _: f64, _: f64, f: &mut dyn FnMut(u32, &Post)) { if self.up { f(0, &self.post); } }
    }

    #[test]
    fn a_thick_tree_stops_a_car_and_a_post_falls() {
        let hit = |id: &str, kind: u8, r: f64, kmh: f64| {
            let mut w = Stands { post: Post { x: 0.3, z: 20.0, r, h: 6.0, kind }, up: true };
            let mut c = Car::new(&w, &car(id).spec, 0.0, 10.0, 0.0);
            c.launch(kmh / 3.6);
            let (mut fell, mut dv) = (false, 0.0f64);
            for _ in 0..90 {
                c.step(&w, 1.0 / 60.0, &Controls::default());
                if c.felled.pop().is_some() { (fell, w.up) = (true, false); }
                for i in c.impacts.drain(..) { dv = dv.max(i.dv); }
            }
            (fell, dv, length(c.v) * 3.6)
        };
        let (fell, dv, v) = hit("cobalt", 0, 0.3, 60.0);
        assert!(!fell && dv > 14.0 && v < 15.0, "tree: {dv:.1} m/s, goes on at {v:.0} km/h");
        let (fell, dv, v) = hit("cobalt", 3, 0.12, 60.0);
        assert!(fell && (1.5..5.0).contains(&dv) && v > 40.0, "lamp: {dv:.1} m/s, goes on at {v:.0} km/h");
        assert!(!hit("cobalt", 3, 0.12, 20.0).0, "a lamp stands a slow blow");
        assert!(hit("bus", 3, 0.12, 20.0).0, "but not from a bus");
        assert!(hit("tico", 4, 0.04, 30.0).0 && hit("tico", 7, 0.4, 25.0).0);
    }

    /// A ramp for jumps, as in the game (feats/spots.rs): 1.9 m high after 10 m
    struct Jump;
    impl World for Jump {
        fn height_at(&self, _: f64, z: f64, _: f64) -> f64 { let t = (z - 100.0) / 10.0; if (0.0..=1.0).contains(&t) { 1.9 * t.powf(1.8) } else { 0.0 } }
        fn collide(&self, _: f64, _: f64, _: f64, _: f64) -> Option<Hit> { None }
        fn surface_at(&self, _: f64, _: f64, _: f64) -> Surface { Surface::Asphalt }
    }
    #[test]
    fn tyres_outlive_a_jump() {
        for id in ["cobalt", "tico"] { for from in [60.0, 0.0] {
            let mut c = Car::new(&Jump, &car(id).spec, 0.0, from, 0.0);
            let (mut far, mut had) = (0.0f64, 0);
            for _ in 0..60 * 14 { let on = c.p[2] < 150.0; c.step(&Jump, 1.0 / 60.0, &Controls { throttle: on as u8 as f64, brake: if on { 0.0 } else { 0.6 }, ..Default::default() }); if c.grounded == 0 { far = far.max(c.p[2] - 110.0); }
                if c.pops.len() > had { had = c.pops.len(); println!("  at {:.1}, {:.0} km/h, landed {:.2} s ago", c.p[2], c.speed() * 3.6, c.landed); } }
            println!("{id} from {from}: {far:.1} m, {} pops, up {:.2}", c.pops.len(), c.r[4]);
            assert!(c.pops.is_empty() && c.r[4] > 0.9 && far > 5.0, "{id} from {from}: {far:.1} m, {} pops", c.pops.len());
        } }
    }

    /// A ramp 30 m long and 3 m high that ends in the air
    struct Ramp;
    impl World for Ramp {
        fn height_at(&self, _: f64, z: f64, _: f64) -> f64 { if z > 100.0 && z < 130.0 { (z - 100.0) * 0.1 } else { 0.0 } }
        fn surface_at(&self, _: f64, _: f64, _: f64) -> Surface { Surface::Asphalt }
        fn collide(&self, _: f64, _: f64, _: f64, _: f64) -> Option<Hit> { None }
    }

    #[test]
    fn a_kerb_lifts_a_car_by_a_kerb() {
        struct Kerb;
        impl World for Kerb {
            fn height_at(&self, _: f64, _: f64, _: f64) -> f64 { 0.0 }
            fn surface_at(&self, _: f64, _: f64, _: f64) -> Surface { Surface::Asphalt }
            fn collide(&self, _: f64, _: f64, _: f64, _: f64) -> Option<Hit> { None }
            fn kerb_at(&self, _: f64, z: f64, _: f64) -> f64 { 0.13 * ((0.36 - (z - 30.0).abs()) / 0.2).clamp(0.0, 1.0) }
        }
        for id in ["cobalt", "tico", "burgut", "bus"] {
            for k in [8.0, 12.0, 20.0, 40.0, 80.0] {
                let mut c = Car::new(&Kerb, &car(id).spec, 0.0, 10.0, 0.0);
                let mut top: f64 = 0.0;
                for _ in 0..1800 {
                    let go = c.speed() * 3.6 < k;
                    c.step(&Kerb, 1.0 / 60.0, &Controls { throttle: if go { 0.6 } else { 0.0 }, ..Default::default() });
                    if c.origin()[2] > 22.0 { top = top.max(c.origin()[1]); }
                    if c.origin()[2] > 45.0 { break; }
                }
                assert!(c.origin()[2] > 40.0 && top < 0.2, "{id} at {k} km/h rose {top:.2} m, now at {:.0}", c.origin()[2]);
            }
        }
    }

    #[test]
    fn a_jump_ends_on_the_wheels() {
        for id in ["cobalt", "tico", "burgut", "bus", "samosval"] {
            for from in [70.0, 0.0, -100.0, -250.0] {
                let (mut c, mut nose, mut flown) = (Car::new(&Ramp, &car(id).spec, 0.0, from, 0.0), 0.0f64, 0);
                for _ in 0..30 * 60 {
                    let z = c.origin()[2];
                    c.step(&Ramp, 1.0 / 60.0, &Controls { throttle: if z > 130.0 { 0.0 } else { 1.0 }, ..GO });
                    if c.grounded == 0 { flown += 1; }
                    nose = nose.max(c.r[5].abs());
                    assert!(c.p[1] < 9.0, "{id} from {from}: thrown up");
                }
                assert!(flown > 20 && c.r[4] > 0.95 && nose < 0.55, "{id} from {from}: up {:.2}, nose {nose:.2}, {flown} pictures in the air", c.r[4]);
            }
        }
    }

    #[test]
    fn stands_still() {
        let mut c = Car::new(&FREE, &car("cobalt").spec, 5.0, 7.0, 0.4);
        run(&mut c, &FREE, 5.0, Controls::default());
        let o = c.origin();
        assert!((o[0] - 5.0).abs() < 0.03 && (o[2] - 7.0).abs() < 0.03 && o[1].abs() < 0.05, "{o:?}");
    }

    /// The browser game's Cobalt: 0-100 km/h in 11.9 s, top speed 170 km/h
    #[test]
    fn drives_like_the_browser_game() {
        let mut c = Car::new(&FREE, &car("cobalt").spec, 0.0, 0.0, 0.0);
        let mut t = 0.0f64;
        while c.speed() < 100.0 / 3.6 && t < 30.0 { run(&mut c, &FREE, 1.0 / 60.0, GO); t += 1.0 / 60.0; }
        assert!((t - 11.9).abs() < 0.4, "0-100 in {t:.1} s");
        run(&mut c, &FREE, 90.0, GO);
        let top = c.speed() * 3.6;
        assert!((top - 170.0).abs() < 4.0, "top speed {top:.0} km/h");
        run(&mut c, &FREE, 8.0, Controls { brake: 1.0, ..Default::default() });
        assert!(c.speed() < 1.0 || c.gear < 0);
    }

    #[test]
    fn turns_left_and_stays_upright() {
        let mut c = Car::new(&FREE, &car("cobalt").spec, 0.0, 0.0, 0.0);
        run(&mut c, &FREE, 9.0, GO);
        run(&mut c, &FREE, 2.0, Controls { throttle: 0.5, steer: 1.0, ..Default::default() });
        assert!(c.heading() > 0.5 && !c.upside_down(), "heading {}", c.heading());
    }

    #[test]
    fn wall_stops_the_car() {
        let world = Flat { wall: Some(60.0) };
        let mut c = Car::new(&world, &car("cobalt").spec, 0.0, 0.0, 0.0);
        run(&mut c, &world, 8.0, GO);
        assert!(c.origin()[2] + car("cobalt").spec.length / 2.0 < 60.2 && c.impacts.iter().any(|i| i.dv > 5.0));
    }

    fn at(kmh: f64) -> Car {
        let mut c = Car::new(&FREE, &car("cobalt").spec, 0.0, 0.0, 0.0);
        while c.speed() < kmh / 3.6 { run(&mut c, &FREE, 1.0 / 60.0, GO); }
        c
    }
    /// Metres until the car stands
    fn stop(kmh: f64, throttle: f64) -> f64 {
        let mut c = at(kmh);
        let (z, mut n) = (c.p[2], 0);
        while c.speed() > 0.3 && n < 600 { run(&mut c, &FREE, 1.0 / 60.0, Controls { throttle, brake: 1.0, ..Default::default() }); n += 1; }
        c.p[2] - z
    }
    /// Metres run ahead until the car has turned 95 degrees. The keys: brake until 4 m/s, handbrake for half a second.
    fn corner(kmh: f64, brake: bool, hand: bool) -> f64 {
        let mut c = at(kmh);
        let (z, mut far, mut t) = (c.p[2], 0.0f64, 0.0);
        while c.heading() < 95f64.to_radians() && t < 7.0 {
            let on = |b: bool| if b { 1.0 } else { 0.0 };
            let keys = Controls { throttle: 0.0, brake: on(brake && c.speed() > 4.0), steer: 1.0, handbrake: on(hand && t < 0.5) };
            run(&mut c, &FREE, 1.0 / 60.0, keys);
            t += 1.0 / 60.0;
            far = far.max(c.p[2] - z);
        }
        assert!(t < 7.0 && !c.upside_down());
        far
    }

    /// The browser game's figures for the same keys (car/physics.js), metres
    #[test]
    fn brakes_and_corners_like_the_browser_game() {
        let near = |what: &str, is: f64, want: f64| { println!("{what}: {is:.2}, browser {want:.2}"); assert!((is - want).abs() < 0.5, "{what}: {is:.2} m, not {want:.2}"); };
        near("60 to 0", stop(60.0, 0.0), 12.17);
        near("60 to 0 with W held", stop(60.0, 1.0), 12.17);
        near("100 to 0", stop(100.0, 0.0), 30.89);
        near("40 A", corner(40.0, false, false), 9.75);
        near("40 S+A", corner(40.0, true, false), 6.15);
        near("40 Space+A", corner(40.0, false, true), 6.40);
        near("60 A", corner(60.0, false, false), 20.38);
        near("60 S+A", corner(60.0, true, false), 12.59);
        near("60 Space+A", corner(60.0, false, true), 13.61);
        near("80 A", corner(80.0, false, false), 36.61);
        near("80 S+A", corner(80.0, true, false), 20.59);
        near("80 Space+A", corner(80.0, false, true), 25.00);
    }

    /// The ground, wall and keys of tools/drive-check.mjs
    struct Hills { rough: bool }
    impl World for Hills {
        fn height_at(&self, x: f64, z: f64, _: f64) -> f64 { 0.4 * (z / 37.0).sin() * (x / 29.0).cos() + if self.rough && x > 14.0 { 0.14 } else { 0.0 } }
        fn surface_at(&self, x: f64, _: f64, _: f64) -> Surface { if x > 14.0 { Surface::Grass } else { Surface::Asphalt } }
        fn collide(&self, x: f64, z: f64, r: f64, _: f64) -> Option<Hit> { (self.rough && z + r > 900.0).then_some(Hit { x, z: 900.0 - r, nx: 0.0, nz: -1.0 }) }
    }
    #[test]
    #[ignore = "run by tools/drive-check.mjs"]
    fn drive_trace() {
        #[derive(Deserialize)]
        struct Task { plan: Vec<[f64; 5]>, seconds: usize, rough: bool }
        let task: Task = serde_json::from_slice(&std::fs::read("/tmp/drive-plan.json").unwrap()).unwrap();
        let hills = Hills { rough: task.rough };
        let all: Vec<Vec<[f64; 6]>> = CARS.iter().map(|c| {
            let mut car = Car::new(&hills, &c.spec, 0.0, 0.0, 0.02);
            (0..task.seconds * 60).filter_map(|i| {
                let [_, throttle, brake, steer, handbrake] = *task.plan.iter().rev().find(|p| i as f64 / 60.0 >= p[0]).unwrap();
                car.step(&hills, 1.0 / 60.0, &Controls { throttle, brake, steer, handbrake });
                let o = car.origin();
                (i % 30 == 29).then(|| [o[0], o[1], o[2], car.speed(), car.heading(), car.rpm])
            }).collect()
        }).collect();
        std::fs::write("/tmp/drive-trace.json", serde_json::to_vec(&all).unwrap()).unwrap();
    }

    fn jawa(w: &dyn World, z: f64, kmh: f64) -> Car { let mut b = Car::new(w, &car("jawa").spec, 0.0, z, 0.0); b.launch(kmh / 3.6); b }
    #[test]
    fn a_motorcycle_is_held_by_its_rider() {
        let w = Flat { wall: None };
        let mut b = jawa(&w, 0.0, 0.0);
        run(&mut b, &w, 3.0, Controls::default());
        assert!(b.leans().abs() < 0.03 && b.speed().abs() < 0.05 && !b.lies(), "{} {}", b.leans(), b.speed());
        // leans into a bend and comes upright again, never further than its rider would
        run(&mut b, &w, 6.0, Controls { throttle: 1.0, ..Default::default() });
        let mut most = 0.0f64;
        for _ in 0..120 { b.step(&w, 1.0 / 60.0, &Controls { throttle: 0.5, steer: 1.0, ..Default::default() }); most = most.max(b.leans()); }
        assert!((0.2..0.5).contains(&most) && b.ridden(), "{most}");
        run(&mut b, &w, 2.0, Controls { throttle: 0.5, ..Default::default() });
        assert!(b.leans().abs() < 0.08);
        run(&mut b, &w, 5.0, Controls { brake: 1.0, ..Default::default() });
        assert!(b.ridden() && !b.lies(), "braking must not drop it");
        // left alone it stands on its stand, a little to the left
        run(&mut b, &w, 2.0, Controls { handbrake: 1.0, ..Default::default() });
        b.ride(false);
        run(&mut b, &w, 5.0, Controls { handbrake: 1.0, ..Default::default() });
        assert!((0.1..0.25).contains(&b.leans()) && !b.lies() && length(b.v) < 0.05, "{} {:?}", b.leans(), b.v);
        assert_eq!(b.spec.mass, 165.0);
        b.ride(true);
        run(&mut b, &w, 2.0, Controls::default());
        assert!(b.leans().abs() < 0.04 && b.spec.mass == 245.0);
    }
    #[test]
    fn a_hard_hit_takes_the_rider_off() {
        let w = Flat { wall: Some(60.0) };
        let mut b = jawa(&w, 0.0, 60.0);
        let mut thrown = None;
        for _ in 0..480 { b.step(&w, 1.0 / 60.0, &Controls { throttle: 0.5, ..Default::default() }); thrown = thrown.or(b.take_thrown()); }
        let v = thrown.expect("the rider flies on");
        assert!(v[2] > 7.0 && v[1] > 0.5, "{v:?}");
        assert!(b.lies() && !b.ridden() && b.p.iter().all(|v| v.is_finite()), "it falls over: {} {} {:?}", b.leans(), b.speed(), b.p);
        // lifted again
        b.pick_up(&w, 0.95);
        run(&mut b, &w, 1.2, Controls::default());
        assert!(!b.lies() && b.leans().abs() < 0.3, "{}", b.leans());
        b.ride(true);
        run(&mut b, &w, 1.0, Controls::default());
        assert!(b.leans().abs() < 0.05);
        // a slow touch only stops it
        let mut b = jawa(&w, 52.0, 9.0);
        run(&mut b, &w, 5.0, Controls::default());
        assert!(b.ridden() && !b.lies());
    }
    #[test]
    fn a_motorcycle_lands_a_jump() {
        for kmh in [40.0, 60.0, 80.0, 95.0, 110.0] {
            let mut b = jawa(&Ramp, 20.0, kmh);
            let mut air = 0.0f64;
            for _ in 0..600 { b.step(&Ramp, 1.0 / 60.0, &Controls { throttle: 1.0, ..Default::default() }); air = air.max(b.air_time); }
            println!("{kmh}: {air:.2} s in the air, {:?} lean {:.2} {}", b.p, b.leans(), b.ridden());
            assert!(b.ridden() && !b.lies(), "{kmh}");
        }
    }
    /// The ramps of the city are short and steep, and many let go of the gas in the air
    #[test]
    fn a_motorcycle_lands_off_the_ramps_of_the_city() {
        struct Short(Surface);
        impl World for Short {
            fn height_at(&self, _: f64, z: f64, _: f64) -> f64 { if (30.0..40.0).contains(&z) { 1.9 * ((z - 30.0) / 10.0).powf(1.8) } else { 0.0 } }
            fn surface_at(&self, _: f64, _: f64, _: f64) -> Surface { self.0 }
            fn collide(&self, _: f64, _: f64, _: f64, _: f64) -> Option<Hit> { None }
        }
        let mut fell = Vec::new();
        for ground in [Surface::Asphalt, Surface::Grass] { for gas in [1.0, 0.0] { for v in [8.0, 12.0, 15.0, 20.0, 25.0, 30.0] {
            let w = Short(ground);
            let mut b = jawa(&w, 25.0, v * 3.6);
            let (mut down, mut up) = (false, 0.0_f64);
            for _ in 0..540 { let throttle = if b.p[2] < 40.0 { 1.0 } else { gas }; b.step(&w, 1.0 / 60.0, &Controls { throttle, ..Default::default() }); if b.p[2] > 41.0 { if b.grounded > 0 { down = true; } if down { up = up.max(b.p[1]); } } }
            assert!(up < 1.3, "thrown up again to {up:.2} m: gas {gas}, {v} m/s");
            if !b.ridden() || b.lies() { fell.push((gas, v)); }
        } } }
        assert!(fell.is_empty(), "gas, m/s: {fell:?}");
    }
    #[test]
    fn a_kerb_does_not_drop_a_motorcycle() {
        struct Edge;
        impl World for Edge {
            fn height_at(&self, _: f64, _: f64, _: f64) -> f64 { 0.0 }
            fn surface_at(&self, _: f64, _: f64, _: f64) -> Surface { Surface::Asphalt }
            fn collide(&self, _: f64, _: f64, _: f64, _: f64) -> Option<Hit> { None }
            fn kerb_at(&self, _: f64, z: f64, _: f64) -> f64 { 0.13 * ((0.36 - (z - 30.0).abs()) / 0.2).clamp(0.0, 1.0) }
        }
        for kmh in [8.0, 20.0, 40.0, 70.0] { for turn in [0.0, 0.7, 1.1] {
            let mut b = jawa(&Edge, 30.0 - 6.0 * f64::cos(turn), kmh);
            b.reset(&Edge, -6.0 * f64::sin(turn), 30.0 - 6.0 * f64::cos(turn), turn, 1.0);
            b.launch(kmh / 3.6);
            run(&mut b, &Edge, 4.0, Controls { throttle: 0.6, ..Default::default() });
            assert!(b.ridden() && !b.lies(), "{kmh} {turn}");
        } }
    }

    fn velo(w: &dyn World, z: f64, kmh: f64) -> Car { let mut b = Car::new(w, &car("chigirtka").spec, 0.0, z, 0.0); b.launch(kmh / 3.6); b }
    #[test]
    fn a_bicycle_goes_as_fast_as_legs_can() {
        let w = Flat { wall: None };
        for (gas, low, high) in [(CALM, 23.0, 27.0), (1.0, 39.0, 44.0)] {
            let mut b = velo(&w, 0.0, 0.0);
            run(&mut b, &w, 4.0, Controls { throttle: gas, ..Default::default() });
            let soon = b.speed() * 3.6;
            run(&mut b, &w, 36.0, Controls { throttle: gas, ..Default::default() });
            let top = b.speed() * 3.6;
            println!("gas {gas}: {soon:.1} km/h after 4 s, {top:.1} at last");
            assert!((low..high).contains(&top) && soon > 12.0 && b.ridden() && b.crank() > 0.0);
        }
        // coasts a long way, brakes in a short one, with Space in a shorter one, and turns nearly on the spot
        let far = |c: Controls| { let mut b = velo(&w, 0.0, 25.0); run(&mut b, &w, 45.0, c); assert!(b.ridden() && !b.lies() && b.speed().abs() < 1.3, "{}", b.speed()); b.p[2] };
        let (free, soft, hard) = (far(Controls::default()), far(Controls { brake: 0.99, throttle: 0.2, ..Default::default() }), far(Controls { handbrake: 1.0, ..Default::default() }));
        println!("stops from 25 km/h: {free:.0} m, {soft:.1} m, {hard:.1} m");
        assert!(free > 60.0 && soft < 12.0 && hard < soft && hard < 6.0);
        let mut b = velo(&w, 0.0, 5.0);
        for _ in 0..300 { let throttle = if b.speed() < 1.4 { 0.4 } else { 0.0 }; b.step(&w, 1.0 / 60.0, &Controls { throttle, steer: 1.0, ..Default::default() }); }
        assert!(b.w[1].abs() > 0.8 && b.ridden() && !b.lies(), "{} {}", b.speed(), b.w[1]);
        assert_eq!(b.spec.mass, 95.0);
    }
    #[test]
    fn a_bicycle_takes_kerbs_and_ramps_but_not_walls() {
        struct Edge;
        impl World for Edge {
            fn height_at(&self, _: f64, z: f64, _: f64) -> f64 { if z > 30.0 { 0.15 } else { 0.0 } }
            fn surface_at(&self, _: f64, _: f64, _: f64) -> Surface { Surface::Asphalt }
            fn collide(&self, _: f64, _: f64, _: f64, _: f64) -> Option<Hit> { None }
        }
        for kmh in [8.0, 18.0, 25.0, 40.0] { for turn in [0.0, 0.5, 1.0, 1.3, 2.4, 3.1] { // up, slanting, and down again
            let mut b = velo(&Edge, 0.0, 0.0);
            b.reset(&Edge, -8.0 * f64::sin(turn), 30.0 - 8.0 * f64::cos(turn), turn, 1.0);
            b.launch(kmh / 3.6);
            run(&mut b, &Edge, 5.0, Controls { throttle: CALM, ..Default::default() });
            assert!(b.ridden() && !b.lies(), "{kmh} {turn}");
        } }
        struct Short;
        impl World for Short {
            fn height_at(&self, _: f64, z: f64, _: f64) -> f64 { if (30.0..40.0).contains(&z) { 1.9 * ((z - 30.0) / 10.0).powf(1.8) } else { 0.0 } }
            fn surface_at(&self, _: f64, _: f64, _: f64) -> Surface { Surface::Asphalt }
            fn collide(&self, _: f64, _: f64, _: f64, _: f64) -> Option<Hit> { None }
        }
        for gas in [1.0, 0.0] { for v in [6.0, 9.0, 11.6] {
            let mut b = velo(&Short, 25.0, v * 3.6);
            let mut air = 0.0f64;
            for _ in 0..480 { let throttle = if b.p[2] < 40.0 { 1.0 } else { gas }; b.step(&Short, 1.0 / 60.0, &Controls { throttle, ..Default::default() }); air = air.max(b.air_time); }
            assert!(air > 0.3 && b.ridden() && !b.lies(), "{gas} {v}: {air:.2} s in the air");
        } }
        let w = Flat { wall: Some(60.0) };
        for (kmh, falls) in [(12.0, false), (40.0, true)] {
            let mut b = velo(&w, 40.0, kmh);
            let mut thrown = false;
            for _ in 0..480 { b.step(&w, 1.0 / 60.0, &Controls { throttle: if falls { 1.0 } else { 0.0 }, ..Default::default() }); thrown |= b.take_thrown().is_some(); }
            assert!(thrown == falls && b.p.iter().all(|v| v.is_finite()), "{kmh}");
            if !falls { continue; }
            assert!(b.lies() && length(b.v) < 0.3, "it comes to rest: {:?}", b.v);
            b.pick_up(&w, 0.95);
            run(&mut b, &w, 1.2, Controls::default());
            b.ride(true);
            assert!(!b.lies());
            run(&mut b, &w, 2.5, Controls { brake: 1.0, ..Default::default() }); // paddles back from the wall
            run(&mut b, &w, 3.0, Controls { throttle: CALM, steer: 0.8, ..Default::default() });
            assert!(!b.lies() && b.speed() > 1.5, "{:?} {} {}", b.p, b.heading(), b.speed());
        }
    }

    /// Spikes in the road: the car goes on, but slower and lower
    #[test]
    fn flat_tyres_slow_a_car_down() {
        let run = |flat: bool| {
            let w = Flat { wall: None };
            let mut c = Car::new(&w, &car("cobalt").spec, 0.0, 0.0, 0.0);
            for i in 0..60 * 20 {
                if i == 600 && flat { for k in 0..4 { c.puncture(k, 0.8); } }
                c.step(&w, 1.0 / 60.0, &Controls { throttle: 1.0, ..Default::default() });
            }
            (c.speed(), c.wheels[0].flat, c.origin()[1])
        };
        let (a, b) = (run(false), run(true));
        println!("{a:?} {b:?}");
        assert!(a.1 == 0.0 && b.1 == 1.0 && b.0 < a.0 * 0.93 && b.0 > 8.0 && b.2 < a.2 - 0.02);
    }
}
