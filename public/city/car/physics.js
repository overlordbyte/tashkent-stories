// Vehicle dynamics: front-, rear- or all-wheel drive, from a small hatchback to a lorry with a trailer. No dependencies, SI units.
// Axes: x = left, y = up, z = forward in the car; world is y-up, right-handed.
// The body is a 6-DOF rigid body. Each wheel has its own vertical motion (tyre spring under a
// suspension spring), spin, and a tyre that deflects before it slides (relaxation length + combined slip).

// Health (of 100) a crash costs, from the change of speed it causes in m/s. Cars are tough on purpose (the player asked for it):
// up to about 25 km/h into a wall only the bodywork suffers, 50 costs about 3, 100 about 15.
export const crashLoss = (dv) => 0.028 * Math.max(0, dv - 7) ** 2;
// One crash is many contacts in a row: they are added up as one blow instead of being charged separately.
// hit(dv, now) returns the extra loss; .dv is the size of the blow so far.
export class Blow { constructor() { this.t = -9; this.dv = 0; } hit(dv, now) { if (now - this.t > 0.7) this.dv = 0; const old = this.dv; this.t = now; this.dv = Math.hypot(old, dv); return crashLoss(this.dv) - crashLoss(old); } }
export const FIRE_BLOW = 52; // m/s, over 170 km/h into a wall: hard enough to set an engine on fire at once
export const WEAK = { steam: 30, smoke: 16, misfire: 14, fire: 8, fireBlow: 24 }; // health below which each sign of damage shows; a car below fire burns after a blow above fireBlow

export const G = 9.81, H = 1 / 480, SAMPLE = 4; // 480 Hz dynamics, ground and walls sampled at 120 Hz

export const COBALT = {
  mass: 1180, // with driver
  cgHeight: 0.53, frontWeight: 0.61, peakTorque: 134, converter: 0.0021,
  inertia: [1720, 1880, 430], // pitch, yaw, roll
  wheelbase: 2.712, halfTrack: 0.715,
  size: { length: 4.43, width: 1.69, height: 1.52 },
  wheel: { radius: 0.318, mass: 34, inertia: 1.05, stiffness: 205000, damping: 700 },
  // spring, damper (bump, rebound), anti-roll bar: front, rear
  spring: [22500, 20500], bump: [1350, 1050], rebound: [2500, 1900], antiRoll: [12500, 4200],
  travel: [-0.1, 0.065],
  tyre: { mu: 0.98, loadSens: 0.07, peakSlip: 0.105, peakAngle: 0.125, relaxX: 0.28, relaxY: 0.42 },
  steerLock: 0.62, tyreDrop: 0.052,
  brakeTorque: 4300, brakeFront: 0.68, handbrakeTorque: 1900, burstLoad: 23500,
  dragArea: 0.80, rolling: 0.012,
  engine: {
    inertia: 0.16, idle: 760, redline: 6300, cut: 6500,
    // rpm, Nm: 134 Nm near 4000, 105 hp (77 kW) at 5800
    curve: [[0, 60], [800, 88], [1500, 111], [2000, 121], [2800, 129], [3800, 134], [4200, 134], [5000, 131], [5800, 127], [6300, 113], [6600, 92]],
  },
  gears: [4.449, 2.908, 1.893, 1.446, 1.0, 0.742], reverse: 2.871, finalDrive: 3.87, efficiency: 0.97,
};

// Fill in what a brochure does not say (springs, dampers, inertia, brakes) from mass, size and how the car should ride.
export function vehicle(o) {
  const m = o.mass, f = o.frontWeight, u = o.wheel.mass, w2 = (hz) => (2 * Math.PI * hz) ** 2, [hf, hr] = o.ride || [1.35, 1.55];
  const sf = m * f / 2 - u, sr = m * (1 - f) / 2 - u, kf = sf * w2(hf), kr = sr * w2(hr), damp = (k, s, z) => 2 * Math.sqrt(k * s) * z, t = o.halfTrack, scale = m / 1180;
  // anti-roll bars bring body roll to about o.roll radians per g
  const need = Math.max(0, m * G * o.cgHeight / (o.roll || .08) - 2 * (kf + kr) * t * t), bar = need / (4 * t * t), { length: l, width: w, height: h } = o.size;
  // a diesel lorry turns slowly: its converter has to grip at lower speed than a car's
  const slow = o.engine && (o.engine.redline || 6000) < 3600, conv = slow ? o.peakTorque * 1.15 / (.55 * o.engine.redline * Math.PI / 30) ** 2 : .0021 * o.peakTorque / 134;
  return {
    inertia: [m * (l * l * .066 + h * h * .06), m * (l * l * .070 + w * w * .075), m * (w * w * .10 + h * h * .035)],
    spring: [kf, kr], bump: [damp(kf, sf, .26), damp(kr, sr, .27)], rebound: [damp(kf, sf, .48), damp(kr, sr, .49)], antiRoll: [bar * .72, bar * .28],
    travel: [-.1, .065], tyre: { ...COBALT.tyre, mu: o.mu || .95 }, steerLock: .62, tyreDrop: o.wheel.radius * .16, brakeTorque: m * G * 1.13 * o.wheel.radius, brakeFront: .68, handbrakeTorque: 1900 * scale * o.wheel.radius / .318, burstLoad: 23500 * scale,
    rolling: .012, efficiency: .95, converter: conv, implicit: !!o.engine && (slow || o.peakTorque > 400), reverse: 3.4, ...o,
    wheel: { stiffness: 205000 * scale ** .8, damping: 700 * scale ** .5, inertia: u * o.wheel.radius ** 2 * .33 + .15, ...o.wheel }, engine: o.engine && { inertia: .16 * o.peakTorque / 134, idle: 800, redline: 6000, cut: 6200, ...o.engine },
  };
}

const SWING = 1.9; // rad/s: how fast the handbrake swings the car round with the wheel turned
const SCRUB = .7; // extra grip during and just after a handbrake turn
const TOWN = .4; // extra share of sideways grip up to 43 km/h, gone at 94 km/h
const BITE = 1.45; // braking grip with the pedal down, as a share of the tyre's own; brakeGrip in the spec overrides it
// WIDE: how much wider a front-driven car runs on full gas. A strong rear-driven one steps out instead: POWER is the share of a drift's angle and of its loss of grip
const WIDE = .13, POWER = .42;
const way = (q) => (q < 0 ? -1 : 1);
const DRIFT_GRIP = 1.12, DRIFT_ANGLE = .58, SPIN = 1; // sideways grip and the largest angle of the tail (rad) in a drift
// joules that break a post, by kind: fixed, thin tree (by its radius), traffic light, lamp, sign, piece of fence, bin or bench, hedge
const POSTS = [0, 0, 26000, 45000, 5000, 6000, 2500, 900];
const AIR = 1.3; // how fast a car in the air stops tumbling, 1/s: a little help, as in any driving game
const SIDE = 1.45; // sideGrip of a car whose spec does not name one
export const SURFACES = {
  asphalt: { mu: 1, rolling: 1, rough: 0.0022, wave: 0.9 },
  paving: { mu: 0.93, rolling: 1.3, rough: 0.005, wave: 0.35 },
  dirt: { mu: 0.66, rolling: 3.2, rough: 0.014, wave: 1.1 },
  grass: { mu: 0.56, rolling: 5, rough: 0.019, wave: 1.5 },
};

export const clamp = (v, a, b) => (v < a ? a : v > b ? b : v);
export const lerp = (a, b, t) => a + (b - a) * t;
export const approach = (v, to, d) => (v < to ? Math.min(to, v + d) : Math.max(to, v - d));
export const table = (c, x) => {
  if (x <= c[0][0]) return c[0][1];
  for (let i = 1; i < c.length; i++) if (x < c[i][0]) return lerp(c[i - 1][1], c[i][1], (x - c[i - 1][0]) / (c[i][0] - c[i - 1][0]));
  return c[c.length - 1][1];
};
const hash = (x, z) => { let h = Math.imul(x, 374761393) ^ Math.imul(z, 668265263); h = Math.imul(h ^ (h >>> 13), 1274126177); return ((h ^ (h >>> 16)) >>> 0) / 4294967296; };
export const noise = (x, z) => {
  const i = Math.floor(x), j = Math.floor(z); let u = x - i, v = z - j; u *= u * (3 - 2 * u); v *= v * (3 - 2 * v);
  return lerp(lerp(hash(i, j), hash(i + 1, j), u), lerp(hash(i, j + 1), hash(i + 1, j + 1), u), v) * 2 - 1;
};
// Tyre curve: 1 at s = 1, falling to about 0.75 when sliding fast
export const grip = (s) => Math.sin(1.48 * Math.atan(1.786 * s));

// Curves are at the flywheel before the losses taken off in substep(), so they sit above the brochure torque.
export const TICO = vehicle({
  mass: 715, cgHeight: .52, frontWeight: .60, wheelbase: 2.31, halfTrack: .607, bodyCentre: .066, size: { length: 3.34, width: 1.40, height: 1.27 }, wheel: { radius: .26, mass: 20 }, ride: [1.45, 1.65], roll: .098, mu: .88,
  dragArea: .62, peakTorque: 69, converter: .00127, engine: { idle: 900, redline: 6000, cut: 6300, inertia: .075, curve: [[0, 28], [900, 48], [1500, 61], [2500, 69], [3500, 68], [4500, 64], [5500, 61], [6200, 53], [6500, 40]] },
  gears: [3.818, 2.21, 1.423, 1.029, .837], reverse: 3.58, finalDrive: 4.35,
});
export const NEXIA = vehicle({
  mass: 1100, cgHeight: .52, frontWeight: .60, wheelbase: 2.50, halfTrack: .716, bodyCentre: -.071, size: { length: 4.516, width: 1.62, height: 1.45 }, wheel: { radius: .304, mass: 31 }, ride: [1.3, 1.5], roll: .09, mu: .93,
  dragArea: .66, peakTorque: 144, engine: { idle: 830, redline: 5900, cut: 6100, curve: [[0, 64], [800, 96], [1500, 122], [2400, 138], [3200, 144], [4000, 140], [5000, 130], [5600, 118], [6100, 98], [6400, 70]] },
  gears: [3.545, 1.952, 1.276, .892, .707], reverse: 3.33, finalDrive: 3.94,
});
export const CHAZOR = vehicle({
  mass: 1650, cgHeight: .52, frontWeight: .59, wheelbase: 2.744, halfTrack: .832, bodyCentre: -.019, size: { length: 4.78, width: 1.84, height: 1.50 }, wheel: { radius: .343, mass: 42 }, ride: [1.3, 1.45], roll: .072, mu: 1.0,
  dragArea: .64, peakTorque: 316, electric: { power: 132000, topRpm: 14400 }, gears: [1], reverse: 1, finalDrive: 10.0,
});
export const BUS = vehicle({
  mass: 13800, cgHeight: 1.05, frontWeight: .38, wheelbase: 6.58, halfTrack: 1.10, halfTrackRear: .936, bodyCentre: -.286, size: { length: 13.4, width: 2.6, height: 3.6 }, wheel: { radius: .531, mass: 190 }, ride: [1.15, 1.2], roll: .085, mu: .80, brakeFront: .48,
  dragArea: 5.2, calm: .75, rearGrip: 1.08, rolling: .009, peakTorque: 900, electric: { power: 260000, topRpm: 7400 }, drive: 'rear', gears: [1], reverse: 1, finalDrive: 17.5, steerLock: .72,
});

// How far a car can be drifted, 0 to 1: power on the rear wheels decides, weight takes it away. Front-wheel drive and lorries: 0, a handbrake turn is all they do
export function driftOf(s) {
  const watt = s.electric ? s.electric.power : Math.max(...s.engine.curve.map(([n, t]) => n * t)) * Math.PI / 30, front = s.drive === 'all' ? s.driveFront ?? .5 : s.drive === 'rear' ? 0 : 1;
  const d = clamp((watt / 735.5 / (s.mass / 1000) - 60) / 170, 0, 1) * (front ? 1.2 * (1 - front) : 1) * clamp((2900 - s.mass) / 900, 0, 1); return d < .3 ? 0 : Math.min(1, d);
}

/**
 * world: { heightAt(x, z, y), collide(x, z, r, y) -> {x, z, nx, nz} | null, surfaceAt(x, z, y) -> key of SURFACES }
 * control: { throttle, brake, steer, handbrake }, all smoothed here.
 */
export class CarPhysics {
  constructor(world, spec = COBALT) {
    this.world = world; this.spec = spec; this.drifty = driftOf(spec);
    const L = spec.wheelbase, cz = L / 2 - L * (1 - spec.frontWeight);
    this.cg = [0, spec.cgHeight, cz];
    this.p = [0, 0, 0]; this.q = [0, 0, 0, 1]; this.v = [0, 0, 0]; this.w = [0, 0, 0];
    this.R = new Float64Array(9);
    this.wheels = [0, 1, 2, 3].map((i) => { // front left, front right, rear left, rear right
      const front = i < 2, share = (front ? spec.frontWeight : 1 - spec.frontWeight) / 2;
      return {
        front, side: i % 2 ? -1 : 1, x: (i % 2 ? -1 : 1) * (front ? spec.halfTrack : spec.halfTrackRear || spec.halfTrack), z: (front ? L / 2 : -L / 2) - cz,
        rest: spec.wheel.radius - spec.cgHeight, preload: spec.mass * share * G - spec.wheel.mass * G,
        y: 0, vy: 0, omega: 0, angle: 0, ux: 0, uy: 0, load: spec.mass * share * G, steer: 0, slip: 0, slipSpeed: 0, power: 0,
        h: 0, gx: 0, gz: 0, sx: 0, sz: 0, surface: 'asphalt', contact: true, toe: 0, drag: 0, flat: 0, rim: 0, leak: 0, wear: 0, abs: 1, ride: spec.wheel.radius, px: 0, py: 0, pz: 0, hit: 0,
      };
    });
    const s = spec.size, mid = this.mid = spec.bodyCentre || 0, kz = s.length / 4.43, ky = s.height / 1.52, kx = s.width / 1.69;
    this.points = [[.745, .24, 2.12], [-.745, .24, 2.12], [.745, .25, -2.12], [-.745, .25, -2.12], [.845, .24, 0], [-.845, .24, 0],
      [.725, .8, 2], [-.725, .8, 2], [.695, .98, -2.05], [-.695, .98, -2.05], [.865, .85, 0], [-.865, .85, 0],
      [.56, 1.44, .45], [-.56, 1.44, .45], [.58, 1.49, -.7], [-.58, 1.49, -.7]].map(([x, y, z]) => ({ x: x * kx, y: y * ky - spec.cgHeight, z: z * kz + mid - cz, h: 0, was: false }));
    this.tow = null; // a Trailer (trailer.js)
    this.events = []; this.time = 0;
    this.enginePower = 1; this.engineOn = true;
    this.reset(0, 0, 0);
  }

  reset(x, z, heading = 0, y) {
    const s = this.spec, sn = Math.sin(heading), cs = Math.cos(heading);
    const h = this.world.heightAt(x, z, y ?? 1e3) || 0;
    this.q = [0, Math.sin(heading / 2), 0, Math.cos(heading / 2)];
    this.p = [x + sn * this.cg[2], h + s.cgHeight, z + cs * this.cg[2]];
    this.v = [0, 0, 0]; this.w = [0, 0, 0];
    for (const w of this.wheels) Object.assign(w, { y: 0, vy: 0, omega: 0, ux: 0, uy: 0, steer: 0, toe: 0, drag: 0, flat: 0, rim: 0, leak: 0, wear: 0, abs: 1 });
    this.enginePower = 1; this.engineOn = true;
    this.rpm = s.electric ? 0 : s.engine.idle; this.we = this.rpm * Math.PI / 30; this.gear = 1; this.ratio = s.gears[0]; this.shift = 0; this.sinceShift = 9;
    this.throttle = 0; this.brake = 0; this.handbrake = 0; this.steer = 0; this.air = 0; this.lock = 0; this.hold = true;
    this.engineLoad = 0; this.scrape = 0; this.acc = 0; this.tick = 0; this.airTime = 0; this.landed = 9; this.G = [0, 0, 0]; this.events.length = 0; this.cutTc = 1; this.drift = 0; this.tail0 = 0; this.wish = 0; this.eager = 0; this.pushed = false; this.ease = 1; this.drifting = false; this.felled = new WeakSet();
    this.toMatrix(); this.sample();
    this.settle(h); this.tow?.reset(this);
  }

  // Lay the car on the slope it was placed on
  settle(h) {
    const W = this.wheels, L = this.spec.wheelbase, t = this.spec.halfTrack * 2;
    const pitch = clamp(-(W[0].h + W[1].h - W[2].h - W[3].h) / (2 * L), -.5, .5), roll = clamp((W[0].h + W[2].h - W[1].h - W[3].h) / (2 * t), -.5, .5);
    const [, y, , w] = this.q, a = Math.atan(pitch) / 2, b = Math.atan(roll) / 2, qx = Math.sin(a), qw = Math.cos(a), sz = Math.sin(b), cz = Math.cos(b);
    // yaw * pitch * roll
    const X = w * qx, Y = y * qw, Z = -y * qx, Q = w * qw;
    this.q = [X * cz + Y * sz, Y * cz - X * sz, Z * cz + Q * sz, Q * cz - Z * sz];
    this.toMatrix(); const up = this.dir(0, this.cg[1], this.cg[2]), mid = (W[0].h + W[1].h + W[2].h + W[3].h) / 4;
    this.p[1] = mid + up[1] + .01; this.sample();
  }

  toMatrix() {
    const [x, y, z, w] = this.q, R = this.R;
    R[0] = 1 - 2 * (y * y + z * z); R[1] = 2 * (x * y - z * w); R[2] = 2 * (x * z + y * w);
    R[3] = 2 * (x * y + z * w); R[4] = 1 - 2 * (x * x + z * z); R[5] = 2 * (y * z - x * w);
    R[6] = 2 * (x * z - y * w); R[7] = 2 * (y * z + x * w); R[8] = 1 - 2 * (x * x + y * y);
  }
  dir(x, y, z) { const R = this.R; return [R[0] * x + R[1] * y + R[2] * z, R[3] * x + R[4] * y + R[5] * z, R[6] * x + R[7] * y + R[8] * z]; }
  local(a) { const R = this.R; return [R[0] * a[0] + R[3] * a[1] + R[6] * a[2], R[1] * a[0] + R[4] * a[1] + R[7] * a[2], R[2] * a[0] + R[5] * a[1] + R[8] * a[2]]; }

  // forward speed, m/s
  get speed() { return this.R[2] * this.v[0] + this.R[5] * this.v[1] + this.R[8] * this.v[2]; }
  get heading() { return Math.atan2(this.R[2], this.R[8]); }

  sample() {
    const world = this.world, E = 0.13, on = world.kerbAt ? (x, z, y) => (world.heightAt(x, z, y) || 0) + world.kerbAt(x, z, y) : (x, z, y) => world.heightAt(x, z, y) || 0;
    for (const w of this.wheels) {
      const a = this.dir(w.x, w.rest + w.y, w.z), x = this.p[0] + a[0], y = this.p[1] + a[1], z = this.p[2] + a[2];
      const h = on(x, z, y);
      const fx = this.R[2] * E, fz = this.R[8] * E, l = Math.hypot(fx, fz) || 1;
      const f = on(x + fx, z + fz, y), b = on(x - fx, z - fz, y);
      const s = on(x + fz, z - fx, y);
      let g = clamp((f - b) / (2 * l), -0.7, 0.7); if (Math.abs(g) > .4 && g * this.speed < 0) g = 0; // a tyre rolls off an edge, it is not thrown forward by it
      const c = clamp((s - h) / l, -0.7, 0.7); // slope along and across the car
      w.gx = (g * fx + c * fz) / l; w.gz = (g * fz - c * fx) / l;
      // a tyre rides on the highest part of a sharp kerb, not only the point under its centre
      w.h = Math.max(h, (f + b) / 2 * .5 + h * .5); w.kerb = !!world.kerbAt && w.h - (world.heightAt(x, z, y) || 0) > .02; w.sx = x; w.sz = z;
      if ((this.tick / SAMPLE + (w.front ? 0 : 6)) % 12 < 1) w.surface = world.surfaceAt ? world.surfaceAt(x, z, y) : 'asphalt';
    }
    this.tilted = this.R[4] < 0.8;
    for (const k of this.points) {
      const a = this.dir(k.x, k.y, k.z);
      const w = this.wheels[(k.z > 0 ? 0 : 2) + (k.x > 0 ? 0 : 1)]; if (this.tilted || w.kerb) k.h = world.heightAt(this.p[0] + a[0], this.p[2] + a[2], this.p[1] + a[1] + .3) || 0; // the slope of a kerb ends after a hand's breadth, the body must not climb on along it
      else { k.h = w.h + w.gx * (this.p[0] + a[0] - w.sx) + w.gz * (this.p[2] + a[2] - w.sz); }
    }
  }

  // Impulse (N s) at an arm from the centre of mass, world axes
  kick(j, r) {
    const m = this.spec.mass, I = this.spec.inertia;
    for (let i = 0; i < 3; i++) this.v[i] += j[i] / m;
    const t = this.local([r[1] * j[2] - r[2] * j[1], r[2] * j[0] - r[0] * j[2], r[0] * j[1] - r[1] * j[0]]);
    const d = this.dir(t[0] / I[0], t[1] / I[1], t[2] / I[2]);
    for (let i = 0; i < 3; i++) this.w[i] += d[i];
  }
  pointVelocity(r) { const { v, w } = this; return [v[0] + w[1] * r[2] - w[2] * r[1], v[1] + w[2] * r[0] - w[0] * r[2], v[2] + w[0] * r[1] - w[1] * r[0]]; }
  effectiveMass(n, r) {
    const I = this.spec.inertia, c = this.local([r[1] * n[2] - r[2] * n[1], r[2] * n[0] - r[0] * n[2], r[0] * n[1] - r[1] * n[0]]);
    return 1 / (1 / this.spec.mass + c[0] * c[0] / I[0] + c[1] * c[1] / I[1] + c[2] * c[2] / I[2]);
  }
  // Hard contact against something with normal n. Returns the closing speed.
  bounce(n, r, mu, otherMass = Infinity, otherV = [0, 0, 0]) {
    const u = this.pointVelocity(r).map((a, i) => a - otherV[i]), vn = u[0] * n[0] + u[1] * n[1] + u[2] * n[2];
    if (vn >= 0) return 0;
    const m = 1 / (1 / this.effectiveMass(n, r) + 1 / otherMass), e = vn < -6 ? 0.06 : 0.06 + 0.16 * (1 + vn / 6), jn = -(1 + e) * vn * m;
    const t = u.map((a, i) => a - vn * n[i]), tl = Math.hypot(...t), j = n.map((a) => a * jn);
    if (tl > 1e-3) { const jt = Math.min(mu * jn, tl / (1 / this.effectiveMass(t.map((a) => a / tl), r) + 1 / otherMass)); for (let i = 0; i < 3; i++) j[i] -= t[i] / tl * jt; }
    this.kick(j, r);
    if (-vn > 0.7) this.events.push({ type: 'impact', speed: -vn, dv: jn / this.spec.mass, impulse: jn, point: this.local(r).map((a, i) => a + this.cg[i]), dir: this.local(n), slide: tl });
    this.scrape = Math.max(this.scrape, Math.min(1, tl / 12) * Math.min(1, .25 + jn / (900 * this.spec.mass / 1180)));
    return -vn;
  }

  walls() {
    const col = this.world.collide; if (!col) return;
    const r = this.spec.size.width / 2 - .02, reach = this.spec.size.length / 2 - r;
    const n = Math.max(3, Math.ceil(reach * 2 / 1.9) + 1);
    for (let i = 0; i < n; i++) {
      const z = reach * (1 - 2 * ((i % 2 ? n - 1 - (i >> 1) : i >> 1) / (n - 1)));
      const a = this.dir(0, -.05, z + this.mid - this.cg[2]), x = this.p[0] + a[0], zz = this.p[2] + a[2];
      const c = col.call(this.world, x, zz, r, this.p[1] - this.cg[1]); if (!c) continue;
      const depth = Math.hypot(c.x - x, c.z - zz); let nx = c.nx, nz = c.nz; const l = Math.hypot(nx, nz) || 1; nx /= l; nz /= l;
      const arm = [a[0] - nx * (r - depth), a[1], a[2] - nz * (r - depth)];
      this.p[0] += c.x - x; this.p[2] += c.z - zz;
      this.bounce([nx, 0, nz], arm, 0.38);
    }
  }

  // Trees, posts, signs and fences: world.posts(x, z, r) gives those that stand near, [x, z, radius, height, kind]. A blow stronger than
  // POSTS[kind] breaks one: the car loses only what that cost, and an event tells the game to let it fall. Anything else stops the car dead.
  posts() {
    const s = this.spec, R = this.R, hw = s.size.width / 2 - .04, hl = s.size.length / 2 - .04, list = this.world.posts?.(this.p[0], this.p[2], hl + 1.2); if (!list?.length || R[4] < .2) return;
    const low = this.p[1] - this.cg[1], k = 1 / (Math.hypot(R[2], R[8]) || 1), fx = R[2] * k, fz = R[8] * k, off = this.mid - this.cg[2]; if (low > 2.5) return;
    for (const post of list) {
      const [px, pz, r, high, kind] = post; if (low > high || this.felled.has(post)) continue;
      const dx = px - this.p[0], dz = pz - this.p[2], a = dx * fx + dz * fz - off, b = dx * fz - dz * fx, ca = clamp(a, -hl, hl), cb = clamp(b, -hw, hw); let na = ca - a, nb = cb - b, d = Math.hypot(na, nb), deep = r - d; if (deep <= 0) continue;
      let ta = ca, tb = cb; if (d < 1e-6) { if (hl - Math.abs(a) < hw - Math.abs(b)) { na = -Math.sign(a) || -1; nb = 0; ta = hl * -na; deep = r + hl - Math.abs(a); } else { nb = -Math.sign(b) || -1; na = 0; tb = hw * -nb; deep = r + hw - Math.abs(b); } d = 1; }
      na /= d; nb /= d; const n = [fx * na + fz * nb, 0, fz * na - fx * nb], arm = [fx * (ta + off) + fz * tb, -.05, fz * (ta + off) - fx * tb], u = this.pointVelocity(arm), vn = -(u[0] * n[0] + u[2] * n[2]);
      const cost = kind === 1 ? 6e7 * r ** 3 : POSTS[kind], m = this.effectiveMass(n, arm), left = vn * vn - 2 * cost / m;
      if (cost && vn > 0 && left > 0) {
        const j = m * (vn - Math.sqrt(left)); this.kick([n[0] * j, 0, n[2] * j], arm); this.felled.add(post);
        this.events.push({ type: 'fell', post, speed: vn, v: [this.v[0], this.v[2]] });
        if (j / s.mass > .15) this.events.push({ type: 'impact', speed: vn, dv: j / s.mass, impulse: j, point: this.local(arm).map((q, i) => q + this.cg[i]), dir: this.local(n), slide: 0 });
      } else { this.p[0] += n[0] * deep; this.p[2] += n[2] * deep; this.bounce(n, arm, .35); }
    }
  }

  // Automatic gearbox: picks the gear from road speed and pedal, like the real 6-speed
  gearbox(turbineBase, dt) {
    if (this.spec.cvt) { // belt drive, cvt: [low, high]: it slides to the ratio that keeps the engine at the speed the throttle asks for
      const [lo, hi] = this.spec.cvt, E = this.spec.engine, want = lerp(E.idle * 2.2, E.redline * .88, Math.min(1, this.throttle * 1.15)) * Math.PI / 30;
      this.ratio = this.gear < 0 ? -this.spec.reverse : approach(this.ratio < 0 ? lo : this.ratio, clamp(want / Math.max(turbineBase, 1), hi, lo), dt * lo * 1.2); return;
    }
    const s = this.spec, th = this.throttle, n = s.gears.length; this.sinceShift += dt;
    const target = this.gear < 0 ? -s.reverse : s.gears[this.gear - 1];
    if (this.shift > 0) { this.shift -= dt; this.ratio = lerp(target, this.from, clamp(this.shift / 0.28, 0, 1) ** 1.6); if (this.shift <= 0) { this.ratio = target; this.shift = 0; } return; }
    this.ratio = target;
    if (this.gear < 0 || this.sinceShift < (th > .8 ? .55 : .9)) return;
    const rpm = (g) => turbineBase * s.gears[g - 1] * 30 / Math.PI, k = s.engine.redline / 6300; // shift points follow the engine's own range
    const low = s.engine.redline < 3600 ? s.engine.idle * (1 - th) : 0; // a lorry keeps well above its high idle
    const up = (1750 + 4400 * th ** 1.5) * k + low * .9, down = (1080 + 3300 * Math.max(0, th - .3) ** 1.25) * k + low * .75;
    let g = this.gear;
    if (g < n && rpm(g) > up && rpm(g + 1) > down * 1.08) g++;
    else if (g > 1 && rpm(g) < down && rpm(g - 1) < 5900 * k) { g--; while (th > .85 && g > 1 && rpm(g - 1) < 5000 * k) g--; }
    if (g !== this.gear) { this.from = this.ratio; this.gear = g; this.shift = 0.28; this.sinceShift = 0; this.events.push({ type: 'shift', gear: g }); }
  }

  // Torque at the driven axle for its present speed: engine, converter and gears, or an electric motor
  engineTorque(wd, h) {
    const s = this.spec, E = s.engine, base = Math.abs(wd) * s.finalDrive * (this.gear < 0 ? -Math.sign(wd) : Math.sign(wd));
    if (s.electric) return this.motor(base, h);
    if (this.tick % SAMPLE === 0) this.gearbox(Math.max(0, base), h * SAMPLE);
    const k = Math.abs(this.ratio), wt = Math.max(0, base * k), rpm = this.we * 30 / Math.PI;
    let te = 0;
    this.air += (this.throttle - this.air) * h * 14; // manifold filling
    this.cut = rpm > E.cut ? true : rpm < E.cut - 180 ? false : this.cut;
    if (this.engineOn) {
      const idle = clamp((E.idle - rpm) * .006 + .10, 0, .4), open = Math.max(this.air, idle);
      const full = table(E.curve, rpm) * this.enginePower, part = 1 - (1 - open) ** (1 + 1600 / Math.max(rpm, 700) * 1.4);
      te = this.cut ? 0 : full * part * (this.shift > 0 ? .55 : 1) * (this.misfire && Math.random() < this.misfire ? 0 : 1);
      this.engineLoad = te / s.peakTorque;
    } else this.engineLoad = 0;
    te -= (9 + rpm * .0021 + (1 - this.air) * rpm * .0026) * s.peakTorque / 134 * Math.min(1, rpm / 200);
    const sr = wt / Math.max(this.we, 20), cap = s.converter * (.35 + .65 * Math.min(1, this.we / 200));
    let pump, turb;
    if (sr <= 1) { pump = cap * this.we * this.we * Math.min(1, (1 - sr) / .2); turb = pump * Math.max(1, 1.95 - 1.1 * sr); }
    else { pump = -cap * wt * wt * Math.min(1, (sr - 1) / .3) * .55; turb = pump; }
    const lockable = this.gear >= (s.cvt ? 1 : 2) && this.shift <= 0 && wt > 125 * Math.min(1, s.engine.redline / 4000) && this.throttle < .92 && sr > .8;
    this.lock = approach(this.lock, lockable ? 1 : 0, h * (lockable ? 2.2 : 10));
    if (this.lock > 0) { const c = clamp((this.we - wt) * 9, -1.3 * s.peakTorque, 1.3 * s.peakTorque) * this.lock; pump = pump * (1 - this.lock) + c; turb = turb * (1 - this.lock) + c; }
    // how stiffly the driveline answers wheel speed: short gears on light wheels or a strong engine need an implicit step (see "wheel spin")
    this.stiff = (this.lock * 9 + (1 - this.lock) * 5.5 * cap * Math.max(this.we, wt)) * (this.ratio * s.finalDrive) ** 2;
    this.we = Math.max(0, this.we + (te - pump) / E.inertia * h); this.rpm = this.we * 30 / Math.PI;
    return turb * this.ratio * s.finalDrive * (turb > 0 ? s.efficiency : 1);
  }

  // What the driver's hands do with the wheel. Steer asks for a rate of turn: at walking pace that is an angle of the wheels, at speed
  // it is what the tyres can hold. The hands turn the front wheels to the slip that gives this rate, ease off before they push wide,
  // and catch the tail when it steps out. Holding the wheel at a fixed angle instead makes a fast car wag and answer late.
  hands(v, lateral, yaw) {
    const q = this.spec; this.vector = q.vector ?? .3;
    // sideways grip as a share of the grip ahead: more than a street tyre has, so that a fast car turns as a player expects. The extra part
    // acts at the height of the centre of mass (see the tyre force below), so it neither rolls the body further nor tips a tall vehicle over
    // At town speed there is more of it still: a street corner is only 8 to 12 m wide, and a player takes it with keys, not with a wheel.
    this.side = (q.sideGrip ?? (q.mass > 5000 ? 1.05 : SIDE)) * (1 + TOWN * (q.mass > 5000 ? .5 : 1) * clamp((26 - Math.abs(v)) / 14, 0, 1)); this.bite = 1 + ((q.brakeGrip ?? (q.mass > 5000 ? .9 : BITE)) - 1) * this.brake;
    this.scrub = 1 + SCRUB * Math.min(1, (this.slide || 0) * 2) * (1 - this.drift); this.side *= this.scrub; if (this.drift) this.side = lerp(this.side, DRIFT_GRIP, this.drift * (this.pushed ? POWER * .7 : 1)); // a car swung round with the handbrake digs in and goes where it points
    const s = this.spec, W = this.wheels, T = s.tyre, L = s.wheelbase, a = W[0].z, b = -W[2].z, calm = (1 + (s.calm || 1)) / 2 * (this.tow ? .55 : 1), side = this.side, road = (SURFACES[W[0].surface]?.mu ?? 1);
    const l = W[0].load + W[2].load, r0 = W[1].load + W[3].load, tip = 1 - .6 * clamp((Math.abs(l - r0) / Math.max(l + r0, 1) - .74) / .26, 0, 1); // ease off when the inner wheels grow light
    const most = (v < 0 ? .35 : 1) * calm * tip * .93 * T.mu * side * road * (G + (s.downforce || 0) * v * v / s.mass), full = s.steerLock * (s.mass > 5000 ? 1 : 1.14), push = Math.abs(this.steer), way = Math.sign(this.steer), part = push * (2 - push) * (1 - WIDE * this.wish * clamp((v - 6) / 6, 0, 1) * (s.drive === 'rear' ? 0 : s.drive === 'all' ? .4 : 1) * (s.mass > 5000 ? 0 : 1)), slow = way * Math.min(full * push, Math.atan(L * most * part / Math.max(v * v, 1)) + .03 * push), k = clamp((v - 3) / 4, 0, 1);
    let rate = way * Math.min(Math.abs(v) * Math.tan(full * push) / L, most * part / Math.max(Math.abs(v), 1)); this.asked = rate; this.grasp = most; if (!k) return slow; // half the lock already asks for three quarters of the grip
    const tail = Math.atan2(lateral - yaw * b, v), room = T.peakAngle * (1.05 + (this.drifty ? 9 : 6) * this.handbrake); if (Math.abs(tail) > room) { const back = rate + 6 * (tail - Math.sign(tail) * room); rate = this.slide > 0 && way * back < way * rate * .3 ? rate * .3 : back; } // after a handbrake turn the player who still holds the key wants the nose to stay round
    if (this.drift) { // the hands hold the tail at the angle that the key asks for, and countersteer by themselves
      const w = clamp(this.steer * most * .8 / Math.max(v, 5) + 5 * (tail - this.tail0), -2.4, 2.4); rate = lerp(rate, w, this.drift); this.asked = rate;
    }
    const grips = T.mu * side * road * (W[0].load + W[1].load), need = (s.mass * b / L * v * rate + s.inertia[1] * 7 * (rate - yaw) / a) / Math.max(grips, s.mass), r = clamp(need, -.985, .985);
    const slip = Math.sign(r) * Math.tan(Math.asin(Math.abs(r)) / 1.48) / 1.786 * T.peakAngle, d = clamp(Math.atan2(lateral + yaw * a, v) + slip, -full, full);
    return slow + (d - slow) * k;
  }

  // One-speed electric drive: full torque from rest, then constant power, and gentle braking on lift-off
  motor(base, h) {
    const s = this.spec, wm = Math.max(0, base), dir = this.gear < 0 ? -1 : 1, rpm = wm * 30 / Math.PI; this.air += (this.throttle - this.air) * h * 16; this.ratio = dir; this.rpm = rpm; this.we = wm;
    const cap = Math.min(s.peakTorque, s.electric.power / Math.max(wm, 1)) * this.enginePower * clamp((s.electric.topRpm * (dir < 0 ? .16 : 1) - rpm) / 250, 0, 1);
    let t = this.engineOn ? cap * this.air : 0; if (this.engineOn) t += s.peakTorque * (this.air < .02 ? (rpm < 120 ? (this.hold || this.brake > .05 ? 0 : .035) : -.10 * Math.min(1, (rpm - 120) / 600)) : 0);
    this.engineLoad = t / s.peakTorque; return t * dir * s.finalDrive * (t > 0 ? s.efficiency : 1);
  }

  substep(ctl) {
    const s = this.spec, W = this.wheels, R = this.R, h = H, p = this.p;
    // ---- driver: feet and hands take time
    const v = this.speed, av = Math.abs(v);
    this.throttle = approach(this.throttle, clamp(ctl.throttle || 0, 0, 1), h * (ctl.throttle > this.throttle ? 5 : 8));
    this.wish = approach(this.wish, ctl.wish || 0, h * 5); this.brake = approach(this.brake, clamp(ctl.brake || 0, 0, 1), h * (ctl.brake > this.brake ? 11 : 12));
    this.slide = ctl.handbrake && this.steer ? 1.2 : Math.max(0, (this.slide || 0) - h); this.handbrake = approach(this.handbrake, clamp(ctl.handbrake || 0, 0, 1), h * 9);
    const want = clamp(ctl.steer || 0, -1, 1);
    this.steer = approach(this.steer, want, h * (Math.abs(want) < Math.abs(this.steer) || want * this.steer < 0 ? 8 : 5));
    const lateral = this.v[0] * R[0] + this.v[1] * R[3] + this.v[2] * R[6], yaw = this.w[0] * R[1] + this.w[1] * R[4] + this.w[2] * R[7];
    if (this.drifty) { // a pull at the handbrake in a bend starts a drift, the throttle holds it
      const gas = this.drifty > .4 && s.drive === 'rear' && ctl.wish > .9 && Math.abs(this.steer) > .85 && v > 9 && v < 32; this.eager = gas ? this.eager + h : 0;
      if (ctl.handbrake && this.steer && v > 7) { this.drifting = true; this.pushed = false; } else if (!this.drifting && this.eager > .3) this.drifting = this.pushed = true; else if (!ctl.handbrake && this.throttle < .3 || v < 4 || ctl.brake > .1 || !ctl.handbrake && Math.abs(this.steer) < .2 && Math.abs(this.tail0) < .05 && Math.abs(yaw) < .15) this.drifting = false;
      const big = this.drifty * DRIFT_ANGLE * (this.pushed ? POWER : 1) * clamp(1.35 - av / 60, .4, 1);
      this.drift = approach(this.drift, this.drifting ? 1 : 0, h * (this.drifting ? 5 : 1.4)); this.tail0 = approach(this.tail0, this.drifting ? -this.steer * big : 0, h * 1.5);
    }
    // the power breaks the rear tyres loose until the tail is where it should be
    this.ease = this.pushed && this.drift ? 1 - this.drift * .32 * clamp(1 - way(this.steer) * -Math.atan2(lateral + yaw * W[2].z, Math.max(v, 3)) / Math.max(Math.abs(this.tail0), .05), 0, 1) : 1;
    const d = this.steerAngle = approach(this.steerAngle || 0, this.hands(v, lateral, yaw), h * 7);

    // ---- engine and gearbox
    // front: the share of the torque that goes to the front axle
    const front = s.drive === 'all' ? s.driveFront ?? .5 : s.drive === 'rear' ? 0 : 1, oF = (W[0].omega + W[1].omega) / 2, oR = (W[2].omega + W[3].omega) / 2, all = front > 0 && front < 1;
    this.stiff = 0; let axle = this.engineTorque(all ? oF * front + oR * (1 - front) : front ? oF : oR, h); const lsd = s.lsd || 2.2;
    this.esc = 0;
    if (s.tc) { // traction control (tc 0..1) eases the engine when driven wheels spin or the tail steps out
      let spin = 0; for (const w of W) if (w.front ? front : front < 1) spin = Math.max(spin, (w.omega * w.ride - av) / Math.max(av, 4)); const tail = av > 6 ? Math.max(0, Math.abs(Math.atan2(lateral + yaw * W[2].z, av)) - .09) * 3 * (1 - this.drift) : 0;
      if (tail && av > 8) this.esc = clamp(tail * 1.6, 0, 1) * Math.sign(yaw) * s.tc; else this.esc = 0;
      this.cutTc = approach(this.cutTc, clamp(1 - (spin - .10 - SPIN * this.drift) * 5 - tail, 1 - s.tc, 1), h * (spin > .1 || tail ? 14 : 2.5)); if (axle > 0) axle *= this.cutTc;
    }

    // ---- forces on the body, gathered as force + torque
    let fx = 0, fy = -s.mass * G, fz = 0, tx = 0, ty = 0, tz = 0;
    const add = (ax, ay, az, rx, ry, rz) => { fx += ax; fy += ay; fz += az; tx += ry * az - rz * ay; ty += rz * ax - rx * az; tz += rx * ay - ry * ax; };
    const sp = Math.hypot(...this.v), drag = .5 * 1.2 * s.dragArea * sp;
    fx -= drag * this.v[0]; fy -= drag * this.v[1]; fz -= drag * this.v[2];
    if (s.downforce && !(this.airTime > .1)) { const N = s.downforce * v * v; for (const [w, k] of [[W[0], s.downFront ?? .45], [W[2], 1 - (s.downFront ?? .45)]]) { const f = -N * k; add(R[1] * f, R[4] * f, R[7] * f, R[2] * w.z, R[5] * w.z, R[8] * w.z); } }
    // the springs are set for the air pushing down, so the body does not sink at speed
    const press = (s.downforce || 0) * v * v / 2, aero = [press * (s.downFront ?? .45), press * (1 - (s.downFront ?? .45))];
    const ux = R[1], uy = R[4], uz = R[7], lk = s.mass / 1180; let grounded = 0;
    for (let i = 0; i < 4; i++) {
      const w = W[i], a = w.front ? 0 : 1, o = W[i ^ 1], side = this.side * (a ? this.ease : 1);
      const rx = R[0] * w.x + R[1] * (w.rest + w.y) + R[2] * w.z, ry = R[3] * w.x + R[4] * (w.rest + w.y) + R[5] * w.z, rz = R[6] * w.x + R[7] * (w.rest + w.y) + R[8] * w.z;
      const cx = p[0] + rx, cy = p[1] + ry, cz = p[2] + rz, sf = SURFACES[w.surface] || SURFACES.asphalt;
      const nl = 1 / Math.sqrt(1 + w.gx * w.gx + w.gz * w.gz), nx = -w.gx * nl, ny = nl, nz = -w.gz * nl;
      const ground = w.h + w.gx * (cx - w.sx) + w.gz * (cz - w.sz) + sf.rough * (noise(cx / sf.wave, cz / sf.wave) + .45 * noise(cx * 3.1 / sf.wave, cz * 3.1 / sf.wave));
      // a leaking tyre loses height, side stiffness and grip; once the rubber is gone the car rolls on the rim
      if (w.leak > 0 && w.flat < 1) w.flat = Math.min(1, w.flat + w.leak * h);
      if (w.flat > .9 && w.rim < 1) { w.wear += (Math.abs(w.omega) * .02 + w.slipSpeed * .05) * h; if (w.wear > 6) { w.rim = 1; this.events.push({ type: 'rim', wheel: i }); } }
      const soft = w.flat * w.flat, rad = s.wheel.radius - soft * s.tyreDrop - w.rim * .018, pen = rad + .012 - (cy - ground) * ny;
      const V = this.v, O = this.w, ax = rx - nx * rad, ay = ry - ny * rad, az = rz - nz * rad;
      const px = V[0] + O[1] * az - O[2] * ay, py = V[1] + O[2] * ax - O[0] * az, pz = V[2] + O[0] * ay - O[1] * ax;
      let load = 0; const up = nx * ux + ny * uy + nz * uz;
      if (pen > 0 && up > .15) { const out = px * nx + py * ny + pz * nz + w.vy * up; load = Math.max(0, s.wheel.stiffness * pen * (1 - .6 * clamp(out, 0, 1) * clamp((pen - .03) / .03, 0, 1)) - s.wheel.damping * out); }
      load = Math.min(load, 26000 * lk);
      // suspension
      const x = w.y, c = w.vy > 0 ? s.bump[a] : s.rebound[a], fast = Math.abs(w.vy) > .35 ? (.35 + (Math.abs(w.vy) - .35) * .45) * Math.sign(w.vy) : w.vy;
      let f = w.preload + aero[a] + s.spring[a] * x + c * fast + s.antiRoll[a] * (x - o.y);
      if (x > s.travel[1]) { const b = x - s.travel[1]; f += lk * (60000 * b + 2.6e6 * b * b) * (1 - .65 * clamp(-w.vy / .3, 0, 1)) + (w.vy > 0 ? lk * 2500 * w.vy : 0); }
      if (x <= s.travel[0] && f < 0) f = 0; f = Math.max(f, x < s.travel[0] + .02 ? 0 : -1500 * lk);
      w.vy += ((load * up - f) / s.wheel.mass - G * uy) * h; w.y += w.vy * h;
      if (w.y < s.travel[0]) { w.y = s.travel[0]; if (w.vy < 0) w.vy = 0; } else if (w.y > .13) { w.y = .13; if (w.vy > 0) w.vy = 0; }
      if (load > s.burstLoad && w.flat === 0 && !w.leak && (w.kerb || (this.landed > 1 && Math.abs(w.gx) + Math.abs(w.gz) < .03)) && !(this.airTime >= .25 && this.airTime < 4) /* a jump from a ramp does not burst a tyre, nor the slope that leads up to it */ && Math.abs(v) > (w.kerb ? 25 : 7) && !this.world.deckAt?.(this.p[0], this.p[2])) this.events.push({ type: 'pinch', wheel: i, load });
      w.hit = Math.max(w.hit * .996, load > 9000 * lk ? (load - 9000 * lk) / (14000 * lk) : 0); w.load += (load - w.load) * .35;
      // a wheel at the end of its travel hangs on the body: nothing pushes off from the air
      const hangs = f + Math.min(s.wheel.mass * G * uy, load), fsup = w.y <= s.travel[0] ? Math.min(hangs, load) : hangs; add(ux * fsup, uy * fsup, uz * fsup, rx, ry, rz);
      // tyre
      const steer = (w.front ? d * (1 + .11 * w.side * Math.sign(d) * Math.min(1, Math.abs(d) * 2)) : 0) + w.toe; w.steer = steer;
      const ss = Math.sin(steer), cc = Math.cos(steer);
      let hx = R[0] * ss + R[2] * cc, hy = R[3] * ss + R[5] * cc, hz = R[6] * ss + R[8] * cc; const dn = hx * nx + hy * ny + hz * nz;
      hx -= dn * nx; hy -= dn * ny; hz -= dn * nz; const hl = 1 / Math.hypot(hx, hy, hz); hx *= hl; hy *= hl; hz *= hl;
      const lx = ny * hz - nz * hy, ly = nz * hx - nx * hz, lz = nx * hy - ny * hx;
      const vx = px * hx + py * hy + pz * hz, vy = px * lx + py * ly + pz * lz, T = s.tyre, ang = T.peakAngle * (1 + 1.3 * soft - 1.2 * w.rim), avx = Math.abs(vx);
      const re = rad, sx = w.omega * re - vx, sy = -vy; let Fx = 0, Fy = 0;
      w.contact = load > 0;
      if (load > 0) {
        grounded++;
        const roll = Math.max(avx, .3 * Math.abs(w.omega * re));
        w.ux = (w.ux + sx * h) / (1 + roll * h / T.relaxX); w.uy = (w.uy + sy * h) / (1 + avx * h / T.relaxY);
        let a1 = w.ux / T.relaxX / T.peakSlip, a2 = w.uy / T.relaxY / ang, sl = Math.hypot(a1, a2);
        const most = 1 + 9 * Math.min(1, Math.hypot(avx, w.omega * re, vy) / 2.5);
        if (sl > most) { const q = most / sl; w.ux *= q; w.uy *= q; a1 *= q; a2 *= q; sl = most; }
        const mu = T.mu * (w.front ? 1 : s.rearGrip || 1) * sf.mu * Math.max(.6, 1 - T.loadSens * (load / (2900 * lk) - 1)) * (1 - soft * .30 - w.rim * .28);
        const F = mu * load * grip(sl), q = sl > 1e-6 ? F / sl : 0; Fx = a1 * q * (a1 * vx < 0 ? this.bite * this.scrub : 1); Fy = a2 * q * side;
        const still = Math.max(0, 1 - avx / 2.5); // tyre rubber damping, needed near standstill
        if (still > 0) { Fx += sx * 900 * lk * still; Fy += sy * 1500 * lk * still; const t = Math.hypot(Fx, Fy), m = mu * load; if (t > m * side) { Fx *= m * side / t; Fy *= m * side / t; } }
        w.slip = sl; w.slipSpeed = Math.hypot(sx, vy); w.power = Math.hypot(Fx, Fy) * w.slipSpeed;
        const bite = Fx * vx < 0 ? this.bite * this.scrub : 1, Fo = Fy / side, Fe = Fy - Fo, Ho = Fx / bite, He = Fx - Ho; add(hx * Ho + lx * Fo, hy * Ho + ly * Fo, hz * Ho + lz * Fo, ax, ay, az); add(hx * He + lx * Fe, hy * He + ly * Fe, hz * He + lz * Fe, ax - ux * (ax * ux + ay * uy + az * uz), ay - uy * (ax * ux + ay * uy + az * uz), az - uz * (ax * ux + ay * uy + az * uz));
        // the normal force tilts with the ground: add its part across the strut
        const hxn = nx - up * ux, hyn = ny - up * uy, hzn = nz - up * uz; add(hxn * load, hyn * load, hzn * load, ax, ay, az);
      } else { w.ux *= .98; w.uy *= .98; w.slip = 0; w.slipSpeed = 0; w.power = 0; }
      w.ride = Math.max(rad - .07, rad - Math.max(0, pen)); w.px = p[0] + ax; w.py = p[1] + ay; w.pz = p[2] + az; w.nx = nx; w.ny = ny; w.nz = nz;
      // wheel spin
      // `calm` slows the answer of the wheel to the driveline. Strong engines always have it; any other only where one step would answer
      // more than the whole difference, else the wheel speed swings wider each step until it is no number (the buggy in reverse did that)
      const share = w.front ? front : 1 - front, own = s.wheel.inertia + (share ? .25 : 0), calm = this.stiff * share * share / 2 * h, I = own + (s.implicit || s.peakTorque > 400 ? calm : Math.max(0, calm - own));
      w.omega += ((share ? axle * share / 2 - (w.omega - o.omega) * lsd * lk - (all ? (w.front ? oF - oR : oR - oF) * 3 * lk : 0) : 0) - Fx * re) / I * h;
      const slipR = (w.omega * re - vx) / Math.max(avx, 1);
      if (this.brake > .05 && avx > 1.8) w.abs = slipR < -.13 ? Math.max(.12, w.abs - h * 14) : Math.min(1, w.abs + h * 5); else w.abs = 1;
      let tb = this.brake * this.bite * 1.1 * s.brakeTorque * (w.front ? s.brakeFront : 1 - s.brakeFront) / 2 * w.abs + (w.front ? 0 : this.handbrake * this.scrub * s.handbrakeTorque);
      if (this.esc && w.front && w.side * this.esc < 0) tb += Math.abs(this.esc) * s.brakeTorque * .34; // stability control brakes the outer front wheel
      if (this.hold) tb += 700 * lk;
      tb += (s.rolling * sf.rolling + soft * .045 + w.rim * .03) * load * re + w.drag * 260 * lk;
      const stop = tb / I * h; w.omega = Math.abs(w.omega) <= stop ? 0 : w.omega - Math.sign(w.omega) * stop;
      w.angle = (w.angle + w.omega * h) % (Math.PI * 2);
    }
    this.absActive = W.some((w) => w.abs < .95);
    this.landed = grounded && this.airTime >= .25 && this.airTime < 4 ? 0 : this.landed + h; // seconds since the last jump ended
    this.grounded = grounded; this.airTime = grounded ? 0 : this.airTime + h;

    // ---- bodywork touching the ground
    for (const k of this.points) {
      const rx = R[0] * k.x + R[1] * k.y + R[2] * k.z, ry = R[3] * k.x + R[4] * k.y + R[5] * k.z, rz = R[6] * k.x + R[7] * k.y + R[8] * k.z;
      const pen = k.h - (p[1] + ry); if (pen <= 0) { k.was = false; continue; }
      const u = this.pointVelocity([rx, ry, rz]);
      if (!k.was && u[1] < -1.6) this.events.push({ type: 'impact', ground: true, speed: -u[1], dv: -u[1] * .4, impulse: -u[1] * s.mass * .3, point: [k.x, k.y + this.cg[1], k.z + this.cg[2]], dir: this.local([0, 1, 0]), slide: Math.hypot(u[0], u[2]) });
      k.was = true;
      const N = clamp(110000 * pen * (1 - .6 * clamp(u[1] / .5, 0, 1)) - (u[1] < 0 ? 9000 : 2500) * u[1], 0, 60000) * lk, t = Math.hypot(u[0], u[2]), m = Math.min(.42 * N, t * 4000 * lk) / Math.max(t, .01);
      add(-u[0] * m, N, -u[2] * m, rx, ry, rz); this.scrape = Math.max(this.scrape, Math.min(1, t / 10) * Math.min(1, N / (5000 * lk)));
    }

    this.tow?.pull(this, add, fx, fz);
    // torque vectoring (vector 0..1): the driven wheels turn the car to the yaw rate the steering asks for and damp any swing
    if (this.vector && grounded > 2 && av > 4) { const hb = this.handbrake * (s.mass > 5000 ? .4 : 1), whirl = this.steer * hb * SWING * clamp((av - 4) / 4, 0, 1), aid = this.vector + hb * (1 - this.drift) + this.drift * .9, most = s.tyre.mu * s.mass * G * s.halfTrack * .55 * aid * (1 + hb), rate = clamp((hb > .1 && this.drift < .5 ? whirl : this.asked) * Math.sign(v), -2.2, 2.2), M = hb > .1 && !this.steer && !this.drift ? 0 : clamp((rate - yaw) * s.inertia[1] * 7 * aid, -most, most); tx += R[1] * M; ty += R[4] * M; tz += R[7] * M; }
    // ---- integrate
    const m = s.mass, I = s.inertia, V = this.v;
    this.G[0] += ((R[0] * fx + R[3] * fy + R[6] * fz) / m - this.G[0]) * h * 12; this.G[2] += ((R[2] * fx + R[5] * fy + R[8] * fz) / m - this.G[2]) * h * 12;
    V[0] += fx / m * h; V[1] += fy / m * h; V[2] += fz / m * h;
    const lw = this.local(this.w), lt = this.local([tx, ty, tz]); if (this.airTime > .1) { lw[0] -= lw[0] * AIR * h; lw[2] -= lw[2] * AIR * h; }
    lw[0] += (lt[0] - (I[2] - I[1]) * lw[1] * lw[2]) / I[0] * h; lw[1] += (lt[1] - (I[0] - I[2]) * lw[2] * lw[0]) / I[1] * h; lw[2] += (lt[2] - (I[1] - I[0]) * lw[0] * lw[1]) / I[2] * h;
    this.w = this.dir(lw[0], lw[1], lw[2]); const O = this.w;
    p[0] += V[0] * h; p[1] += V[1] * h; p[2] += V[2] * h;
    const [x, y, z, q] = this.q, e = h / 2, Q = this.q;
    Q[0] = x + e * (O[0] * q + O[1] * z - O[2] * y); Q[1] = y + e * (O[1] * q + O[2] * x - O[0] * z); Q[2] = z + e * (O[2] * q + O[0] * y - O[1] * x); Q[3] = q - e * (O[0] * x + O[1] * y + O[2] * z);
    const ql = 1 / Math.hypot(Q[0], Q[1], Q[2], Q[3]); for (let i = 0; i < 4; i++) Q[i] *= ql;
    this.toMatrix();
  }

  /** Set a rolling start: forward speed in m/s with wheels, gear and engine already matching. */
  launch(speed) {
    const f = this.dir(0, 0, 1), s = this.spec; for (let i = 0; i < 3; i++) this.v[i] = f[i] * speed; for (const w of this.wheels) { w.omega = speed / s.wheel.radius; w.ux = w.uy = 0; } this.hold = false;
    if (!s.electric) { const base = speed / s.wheel.radius * s.finalDrive * 30 / Math.PI; let g = s.gears.length; while (g > 1 && base * s.gears[g - 1] < 1500) g--; this.gear = g; this.ratio = s.gears[g - 1]; this.shift = 0; this.we = Math.max(s.engine.idle, base * this.ratio) * Math.PI / 30; this.rpm = this.we * 30 / Math.PI; }
  }

  // seconds: how long the air takes to leave; a cut is slow, a burst is instant
  puncture(i, seconds = 6) { const w = this.wheels[i]; if (w.flat >= 1) return; w.leak = Math.max(w.leak, 1 / Math.max(.05, seconds)); this.events.push({ type: 'puncture', wheel: i, burst: seconds < 1 }); }

  /** drive: forward pedal, reverse/brake pedal (as on a keyboard). Chooses D or R the way an arcade driver expects. */
  pedals(input) {
    const go = clamp(input.throttle || 0, 0, 1), back = clamp(input.brake || 0, 0, 1), v = this.speed;
    if (this.gear > 0 && back > .1 && !go && v < .6 && this.brakeReleased) { this.gear = -1; this.shift = 0; this.ratio = -this.spec.reverse; }
    else if (this.gear < 0 && go > .1 && v > -.6) { this.gear = 1; this.shift = 0; this.ratio = this.spec.gears[0]; }
    // braking to a stop holds the car; reverse needs a new press or a short wait
    if (Math.abs(v) > 1) { this.brakeReleased = false; this.stopped = 0; } else { this.stopped = (this.stopped || 0) + 1 / 60; if (back < .1 || this.stopped > .45) this.brakeReleased = true; }
    const throttle = this.gear < 0 ? back : go, brake = this.gear < 0 ? go : back;
    if (throttle > .03) this.hold = false; else if (Math.abs(v) < .25 && Math.hypot(...this.v) < .5) this.hold = true; else if (Math.abs(v) > .6) this.hold = false;
    // the brake wins over the throttle: a player often keeps W down while braking; and a car held on full lock lifts off by itself
    const g = this.gear > 0 ? throttle * (1 - Math.min(1, brake * 1.5)) * (1 - .8 * clamp((Math.abs(v * this.w[1]) / (this.grasp || G) - .55) / .3, 0, 1) * (1 - this.drift) * clamp((30 - v) / 8, 0, 1) * Math.min(1, Math.abs(this.steer))) : throttle;
    return { throttle: v > .6 ? g : throttle, brake: this.gear < 0 && v > .6 ? Math.max(brake, back) : brake, steer: input.steer || 0, handbrake: +input.handbrake || 0, wish: this.gear > 0 ? throttle * (1 - Math.min(1, brake * 1.5)) : 0 }; // wish: what the foot asks for before the lift
  }

  step(dt, input) {
    const ctl = this.pedals(input); this.scrape *= Math.exp(-dt * 14);
    this.acc = Math.min(this.acc + dt, .1);
    while (this.acc >= H) {
      if (this.tick % SAMPLE === 0) { this.walls(); this.posts(); this.sample(); this.tow?.follow(this, H * SAMPLE); }
      else if (this.tick % 2 === 0 && Math.abs(this.speed) > 55) { this.walls(); this.posts(); } // above 200 km/h a lamp post passes in a few milliseconds
      this.substep(ctl); this.tick++; this.acc -= H; this.time += H;
    }
  }

  // Car origin (on the ground between the axles), moved forward by the unsimulated remainder so motion stays smooth
  origin(out = [0, 0, 0]) { const a = this.dir(-this.cg[0], -this.cg[1], -this.cg[2]); for (let i = 0; i < 3; i++) out[i] = this.p[i] + a[i] + this.v[i] * this.acc; return out; }
}
