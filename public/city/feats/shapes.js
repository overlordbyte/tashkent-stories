// The ramp and the golden piyola, the same shapes as windows/crates/game/src/craft/model.rs.
import { createClay } from './clay.js';
import { LONG, WIDE, HIGH, BEND } from './spots.js';
const AMBER = [0.85, 0.42, 0.03], DARK = [0.018, 0.019, 0.021], WOOD = [0.23, 0.13, 0.065], STEEL = [0.45, 0.46, 0.47], WHITE = [0.78, 0.8, 0.8];

/** Planks on a steel frame: it begins at the origin and climbs along z */
export function ramp(T) {
  const o = createClay(T), h = (t) => HIGH * Math.max(0, t) ** BEND, n = Math.floor(Math.hypot(LONG, HIGH) / 0.3);
  for (let k = 0; k < n; k++) {
    const t = (k + 0.5) / n, a = k / n, b = (k + 1) / n, dy = h(b) - h(a), dz = LONG * (b - a), v = 0.85 + (0.35 * ((k * 7919) % 13)) / 13;
    o.slab([0, (h(a) + h(b)) / 2 - 0.03, LONG * t], [WIDE / 2, 0.03, Math.hypot(dy, dz) / 2 - 0.008], t > 0.86 ? (k % 2 ? DARK : AMBER) : WOOD.map((c) => c * v), -Math.atan2(dy, dz)); // yellow and black near the lip
  }
  for (const s of [1, -1]) {
    const x = s * (WIDE / 2 - 0.06), y = (z) => h(z / LONG) + 0.015, q = (u, z) => [u, y(z), z];
    o.tube([...Array(9).keys()].map((k) => { const t = 0.2 + (0.79 * k) / 8; return [x, h(t) - 0.1, LONG * t]; }), 0.05, STEEL);
    for (const t of [0.35, 0.6, 0.8, 0.99]) o.tube([[x, 0, LONG * t], [x, h(t) - 0.1, LONG * t]], 0.045, STEEL);
    for (const [a, b] of [[0.35, 0.6], [0.6, 0.8], [0.8, 0.99]]) o.tube([[x, 0.05, LONG * a], [x, h(b) - 0.12, LONG * b]], 0.03, STEEL, 6);
    for (let k = 0; k < 2; k++) { const z = LONG * (0.3 + 0.25 * k); o.quad(s > 0 ? [q(0, z + 0.9), q(0.7, z), q(0.7, z - 0.4), q(0, z + 0.5)] : [q(0, z + 0.5), q(-0.7, z - 0.4), q(-0.7, z), q(0, z + 0.9)], WHITE); } // an arrow on the way up
  }
  for (const t of [0.6, 0.99]) o.tube([[-WIDE / 2, h(t) - 0.12, LONG * t], [WIDE / 2, h(t) - 0.12, LONG * t]], 0.045, STEEL);
  return o.geometry();
}

/** Half a metre across so that it is seen: its outline turned around y */
export function cup(T) {
  const L = [[0, 0], [0.115, 0], [0.12, 0.035], [0.1, 0.05], [0.17, 0.085], [0.225, 0.15], [0.25, 0.23], [0.262, 0.29], [0.25, 0.292], [0.238, 0.23], [0.212, 0.155], [0.15, 0.1], [0, 0.085]], N = 40, o = createClay(T);
  for (let k = 0; k + 1 < L.length; k++) {
    const a = L[k], b = L[k + 1], l = Math.hypot(b[1] - a[1], a[0] - b[0]), nx = (b[1] - a[1]) / l, ny = (a[0] - b[0]) / l, c = k === 5 ? [0.02, 0.1, 0.42] : [1, 0.66, 0.16]; let first = -1; // a painted belt outside, as on the blue ones
    for (let s = 0; s <= N; s++) { const u = (s / N) * Math.PI * 2, sn = Math.sin(u), cs = Math.cos(u); for (const p of [a, b]) { const i = o.corner(p[0] * sn, p[1], p[0] * cs, nx * sn, ny, nx * cs, c); if (first < 0) first = i; } }
    for (let s = 0; s < N; s++) { const q = first + s * 2; o.tri(q, q + 2, q + 1, q + 1, q + 2, q + 3); }
  }
  return o.geometry();
}
