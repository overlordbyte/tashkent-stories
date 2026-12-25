// How a small helicopter and a motor boat move (shared/src/craft.rs of the Windows game, same numbers; no three.js here): easy to steer rather than exact, but with weight, wind and damage.
// A sky says what a helicopter meets: floor(x, z, y): highest ground, roof or water not above y, and sets `sky.wet`; wall(x, z, r, y): { x, z, nx, nz } or null; edge(x, z): [x, z] or null; snag(x, y, z, r): { what, at } or null.
const G = 9.81, H = 1 / 120, clamp = (v, a, b) => (v < a ? a : v > b ? b : v), at3 = (p) => [p[0], p[1], p[2]];
export const SOFT = 3.2, RIM = 130, CEILING = 420, HULL = [5.2, 0.95]; // m/s the skids take without harm; pushed back so far before the end of the city; nothing flies higher; length and half width of the boat
export const TREE = 'tree', POST = 'post', WIRE = 'wire', DRAG = { tree: 1.6, post: 6, wire: 2.5 };
const NONE = { up: 0, yaw: 0, ahead: 0, side: 0 }, DISCS = [4.3, 2.6, 1.7, 0.8];

/** What a ball touches of one wire [x,y,z,x,y,z], one post [x,z], one tree [x, z, half its width, height] */
export const onWire = (w, x, y, z, r, out) => { const dx = w[3] - w[0], dy = w[4] - w[1], dz = w[5] - w[2], u = clamp(((x - w[0]) * dx + (y - w[1]) * dy + (z - w[2]) * dz) / Math.max(dx * dx + dy * dy + dz * dz, 1e-6), 0, 1), a = w[0] + dx * u, b = w[1] + dy * u, c = w[2] + dz * u; if ((x - a) ** 2 + (y - b) ** 2 + (z - c) ** 2 >= r * r) return false; out[0] = a; out[1] = b; out[2] = c; return true; };
export const onPost = (px, pz, x, y, z, r, out) => { if (y >= 9.6 + r * 0.5 || Math.hypot(x - px, z - pz) >= r + 0.1) return false; out[0] = px; out[1] = Math.min(y, 9.4); out[2] = pz; return true; };
export const onTree = (tx, tz, half, h, x, y, z, r, out) => { const w = half * 0.8, e = (y - h * 0.6) / (h * 0.4 + r * 0.6); if (Math.abs(e) >= 1 || Math.hypot(x - tx, z - tz) >= w * Math.sqrt(1 - e * e) + r * 0.7) return false; out[0] = tx; out[1] = y; out[2] = tz; return true; }; // a crown like an egg, the trunk below it

export class Heli {
  constructor(p, yaw) { this.p = at3(p); this.v = [0, 0, 0]; this.yaw = yaw; this.pitch = this.roll = 0; this.spin = [0, 0, 0]; this.rotor = 0; this.health = 100; this.ground = true; this.wet = this.wreck = false; this.knocks = []; this.time = this.rest = this.wait = this.above = this.load = 0; } // p: between the skids; pitch: nose down; roll: right side down; above, load: for the ears
  get flat() { return Math.hypot(this.v[0], this.v[2]); }
  hurt(at, power, harm, snag) { this.health = Math.max(0, this.health - harm); this.knocks.push({ at: at3(at), power, snag }); }
  /** stick { up, yaw, ahead, side }, each -1 to 1 (yaw to the left); null: nobody holds it and the engine stops */
  step(sky, dt, stick) { this.rest = Math.min(0.5, this.rest + dt); while (this.rest >= H) { this.rest -= H; this.tick(sky, H, stick); } }
  tick(sky, dt, stick) {
    this.time += dt; this.wait -= dt; const p = this.p, v = this.v, w = this.spin;
    if (this.wreck) this.rotor = Math.max(0, this.rotor - dt * 0.5);
    const on = !!stick && !this.wreck && this.health > 0 && !this.wet; this.rotor = clamp(this.rotor + (on ? dt / 3.2 : -dt / 8), 0, 1);
    const s = on ? stick : NONE, lift = clamp((this.rotor - 0.7) / 0.25, 0, 1), under = sky.floor(p[0], p[2], p[1]), wet = sky.wet, h = p[1] - under; this.above = h;
    let sn = Math.sin(this.yaw), cs = Math.cos(this.yaw); const ahead = v[0] * sn + v[2] * cs, right = -v[0] * cs + v[2] * sn;
    // tilt. With the stick let go it brings itself to a standstill
    let pitch = s.ahead === 0 ? clamp(-ahead * 0.055, -0.24, 0.24) : s.ahead * 0.4, roll = s.side === 0 ? clamp(-right * 0.055, -0.24, 0.24) : s.side * 0.42; const low = clamp(h / 2.5, 0, 1); // near the ground the nose may not dig in
    if (this.ground) pitch = roll = 0; else if (!on) { pitch = 0.12; roll = 0.25; } else { pitch *= 0.45 + 0.55 * low; roll *= 0.45 + 0.55 * low; }
    w[1] += ((pitch - this.pitch) * 11 - w[1] * 5.6) * dt; this.pitch += w[1] * dt; w[2] += ((roll - this.roll) * 11 - w[2] * 5.6) * dt; this.roll += w[2] * dt;
    const fast = clamp(ahead / 12, 0, 1), turn = on ? s.yaw * 1.35 * (1 - 0.35 * fast) - Math.tan(this.roll) * G / Math.max(ahead, 12) * fast : this.wreck && !this.ground ? 2.4 : 0;
    w[0] += (turn * (this.ground ? lift * 0.3 : 1) - w[0]) * dt * 3; this.yaw += w[0] * dt;
    // up and down: the key asks for a speed; the air under the rotor carries near the ground
    const climb = s.up > 0 ? s.up * 9 * clamp((CEILING - p[1]) / 40, 0, 1) : Math.max(s.up * 7.5, -(3.7 + h * 0.8)), free = -G - 0.055 * v[1] * Math.abs(v[1]) * this.rotor; // an engine that is off lets it down like a falling leaf, and still too fast
    const ay = clamp((climb - v[1]) * 2.6, -7, 7.5) * lift + free * (1 - lift), up = Math.max(0, G + ay) * lift; this.load = clamp(0.45 + ay * 0.05 + this.flat * 0.004, 0.1, 1) * this.rotor;
    const fa = this.ground ? 0 : up * Math.tan(clamp(this.pitch, -0.7, 0.7)), fr = this.ground ? 0 : up * Math.tan(clamp(this.roll, -0.7, 0.7)), drag = 0.012 + 0.0012 * this.flat;
    const g = 0.16 * clamp(p[1] / 40, 0, 1.5), T = this.time, wx = this.ground ? 0 : (Math.sin(T * 0.37) + Math.sin(T * 0.83 + 1.7)) * g, wz = this.ground ? 0 : (Math.sin(T * 0.29) + Math.sin(T * 0.71 + 1.7)) * g; // gusts, stronger higher up
    v[0] += (fa * sn - fr * cs - v[0] * drag + wx) * dt; v[2] += (fa * cs + fr * sn - v[2] * drag + wz) * dt; v[1] += ay * dt;
    const e = sky.edge?.(p[0], p[2]); if (e) for (let i = 0; i < 2; i++) if (e[i] !== 0) v[i * 2] += (e[i] * 0.32 - (e[i] * v[i * 2] > 0 ? v[i * 2] * 0.5 : 0)) * dt; // the city ends: a wind that nobody flies against
    for (let i = 0; i < 3; i++) p[i] += v[i] * dt;
    for (let i = 0; i < 4; i += 2) { const r = DISCS[i], y = DISCS[i + 1], q = sky.wall(p[0], p[2], r, p[1] + y); if (!q) continue; // houses: the rotor reaches 4 m to every side
      const into = -(v[0] * q.nx + v[2] * q.nz); p[0] = q.x; p[2] = q.z; if (into > 0) { v[0] += q.nx * into * 1.3; v[2] += q.nz * into * 1.3; }
      if (this.wait <= 0 && into > 0.6) { this.wait = 0.25; this.hurt([p[0] - q.nx * r, p[1] + y, p[2] - q.nz * r], into, (r > 3 ? 3 : 0) + into * into * 0.7, null); } }
    const c = this.ground ? null : sky.snag(p[0], p[1] + 1.8, p[2], 2.6);
    if (c) { const speed = Math.sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]), k = 1 - Math.min(0.5, DRAG[c.what] * dt); v[0] *= k; v[1] *= k; v[2] *= k;
      if (this.wait <= 0) { this.wait = 0.35; this.hurt(c.at, Math.max(speed, 1), c.what === TREE ? 2 + speed * 0.7 : c.what === POST ? 8 + speed * 1.8 : 14 + speed * 0.8, c.what); } }
    // the ground, a roof, the water
    const floor = sky.floor(p[0], p[2], Math.max(p[1], under)); // not through a thin roof
    if (p[1] <= floor) {
      p[1] = floor; const down = -v[1];
      if (!this.ground) { const slide = Math.max(0, this.flat - 5), hard = Math.max(0, down - SOFT) + slide * 0.5; if (hard > 0) this.hurt(p, down + slide * 0.5, hard * hard * 4.5 + slide * 1.2, null); else if (down > 0.4) this.knocks.push({ at: at3(p), power: 0.3, snag: null }); }
      v[1] = Math.max(0, v[1]); this.ground = climb <= 0.05 || lift < 1; const k = 1 - Math.min(1, dt * 3); if (this.ground) { v[0] *= k; v[2] *= k; } if (wet) this.wet = true;
    } else if (p[1] > floor + 0.08) this.ground = this.wet = false;
    if (this.wet) this.health = Math.max(0, this.health - dt * 9);
    if (this.health < 20 && !this.wreck) this.health = Math.max(0, this.health - dt * 1.8);
    if (this.health <= 0) this.wreck = true;
  }
}

const RUB = [HULL[0] * 0.5, 0, HULL[0] * 0.25, 1, HULL[0] * 0.25, -1, -HULL[0] * 0.45, 1, -HULL[0] * 0.45, -1, 0, 0], way = [0, 0];
export class Boat {
  constructor(p, yaw) { this.p = at3(p); this.v = [0, 0]; this.yaw = yaw; this.spin = this.pitch = this.roll = this.gas = this.steer = this.time = this.rest = this.was = 0; this.knocks = []; }
  get speed() { return this.v[0] * Math.sin(this.yaw) + this.v[1] * Math.cos(this.yaw); } // metres a second ahead
  /** gas and steer: -1 to 1, left is positive */
  step(water, dt, gas, steer) { this.rest = Math.min(0.5, this.rest + dt); while (this.rest >= H) { this.rest -= H; this.tick(water, H, gas, steer); } }
  tick(water, dt, gas, steer) {
    const p = this.p, v = this.v; this.time += dt; this.gas += (gas - this.gas) * Math.min(1, dt * 2.5); this.steer += (steer - this.steer) * Math.min(1, dt * 4);
    const sn = Math.sin(this.yaw), cs = Math.cos(this.yaw); let u = this.speed, s = v[0] * cs - v[1] * sn;
    u += ((this.gas > 0 ? this.gas * 6.2 : this.gas * 2.6) - u * (0.08 + 0.026 * Math.abs(u))) * dt; s *= 1 - Math.min(1, dt * 1.9);
    const turn = this.steer * clamp(u / 5, -0.6, 1) * 1.15 / (1 + Math.abs(u) * 0.045) + this.steer * Math.max(0, this.gas) * 0.25; this.spin += (turn - this.spin) * dt * 2.6; this.yaw += this.spin * dt;
    v[0] = sn * u + cs * s; v[1] = cs * u - sn * s; p[0] += v[0] * dt; p[2] += v[1] * dt;
    // the hull meets the bank: pushed out, and most of the speed towards it is gone
    for (let n = 0; n < RUB.length; n += 2) { const a = RUB[n], b = RUB[n + 1], x = p[0] + sn * a + cs * b * HULL[1], z = p[2] + cs * a - sn * b * HULL[1], off = water.off(x, z); if (off >= 0.7) continue;
      const g = water.ashore(x, z, way) || water.ashore(p[0], p[2], way); if (!g) { const l = Math.max(0.1, Math.hypot(a, b)); p[0] -= sn * a / l * 0.05; p[2] -= cs * a / l * 0.05; v[0] *= 0.9; v[1] *= 0.9; continue; }
      const into = v[0] * g[0] + v[1] * g[1], k = Math.min(0.12, 0.7 - off); p[0] -= g[0] * k; p[2] -= g[1] * k;
      if (into > 0) { v[0] -= g[0] * into * 1.25; v[1] -= g[1] * into * 1.25; this.spin += (g[0] * cs - g[1] * sn) * a * into * -0.05; if (into > 0.8 && this.time - this.was > 0.4) { this.was = this.time; this.knocks.push({ at: [x, 0.2, z], power: into, snag: null }); } } }
    // the bow comes up when it pulls away and goes down again once it skims
    const up = Math.max(0, this.gas) * 0.1 + 0.09 * Math.exp(-(((u - 5.5) / 3.5) ** 2)) + clamp(u / 14, 0, 1) * 0.035, t = this.time;
    this.pitch += (-up - this.pitch) * dt * 2.4; this.roll += (-this.spin * Math.abs(u) * 0.028 - this.roll) * dt * 3; // leans into the turn
    p[1] = Math.sin(t * 1.7) * 0.02 + Math.sin(t * (2 + Math.abs(u) * 0.7)) * 0.018 * Math.min(1, Math.abs(u) / 6);
  }
}
