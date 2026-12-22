// My car against another player's car. Each browser moves only its own car. Whoever notices the crash first works out the
// blow, takes their own half of it, and sends the other half to the other player.
const box = (c) => { const s = Math.sin(c.heading), k = Math.cos(c.heading), m = c.centre || 0; return { x: c.position.x + s * m, z: c.position.z + k * m, ax: [[k, -s], [s, k]], h: [c.size.width / 2, c.size.length / 2] }; };
const corners = (b) => [[1, 1], [1, -1], [-1, -1], [-1, 1]].map(([i, j]) => [b.x + b.ax[0][0] * b.h[0] * i + b.ax[1][0] * b.h[1] * j, b.z + b.ax[0][1] * b.h[0] * i + b.ax[1][1] * b.h[1] * j]);
const within = (b, [x, z]) => b.ax.every((a, i) => Math.abs((x - b.x) * a[0] + (z - b.z) * a[1]) <= b.h[i] + 0.02);

const HOLD = 0.6; // seconds in which one crash counts once: their car is shown a moment late and still seems to drive into mine

/** Two boxes seen from above: null, or how deep they overlap, the way out for `a`, and where they touch. */
export function overlap(a, b) {
  const A = box(a), B = box(b), dx = A.x - B.x, dz = A.z - B.z; if (Math.hypot(dx, dz) > Math.hypot(...A.h) + Math.hypot(...B.h)) return null;
  let deep = Infinity, n = null; const reach = (o, a) => o.h[0] * Math.abs(o.ax[0][0] * a[0] + o.ax[0][1] * a[1]) + o.h[1] * Math.abs(o.ax[1][0] * a[0] + o.ax[1][1] * a[1]);
  for (const a of [...A.ax, ...B.ax]) { const d = dx * a[0] + dz * a[1], q = reach(A, a) + reach(B, a) - Math.abs(d); if (q <= 0) return null; if (q < deep) { deep = q; n = d < 0 ? [-a[0], -a[1]] : a; } }
  const pts = [...corners(A).filter((p) => within(B, p)), ...corners(B).filter((p) => within(A, p))], m = pts.length ? pts.reduce((s, p) => [s[0] + p[0] / pts.length, s[1] + p[1] / pts.length], [0, 0]) : [(A.x + B.x) / 2, (A.z + B.z) / 2];
  return { deep, nx: n[0], nz: n[1], x: m[0], z: m[1] };
}

/** Returns the other player's half of a new blow, or null. `stay`: when the cars stand inside each other I keep my place
 *  and the other one moves out. If both moved, each would run from a late picture of the other, side by side, for ever. */
export function touch(mine, other, dt, stay = false) {
  const P = mine.physics; if (!P || Math.abs(mine.position.y - other.position.y) > 1.6) return null; const o = overlap(mine, other); if (!o) return null;
  const out = stay && o.deep > 0.5 ? 0 : Math.min(o.deep * 0.5, 0.02 + 5 * dt); P.p[0] += o.nx * out; P.p[2] += o.nz * out;
  const v = other.velocity, vn = (P.v[0] - v.x) * o.nx + (P.v[2] - v.z) * o.nz; if (vn >= 0) return null;
  if (other.hitT > 0) { const own = P.v[0] * o.nx + P.v[2] * o.nz; if (own < 0) { P.v[0] -= o.nx * own; P.v[2] -= o.nz * own; } return null; }
  const before = P.events.length, speed = P.bounce([o.nx, 0, o.nz], [o.x - P.p[0], 0, o.z - P.p[2]], 0.35, other.mass, [v.x, v.y, v.z]), e = P.events[before]; if (!e || speed < 1) return null;
  other.hitT = HOLD; const dx = o.x - other.position.x, dz = o.z - other.position.z, s = Math.sin(other.heading), c = Math.cos(other.heading);
  return { impulse: e.impulse, speed, dir: [-o.nx, -o.nz], at: [dx * c - dz * s, dx * s + dz * c] }; // `at`: where on their car, left and forward
}

/** The half of a blow that another player's browser worked out. */
export function takeBlow(mine, other, b) {
  const P = mine.physics; if (!P || (other && other.hitT > 0)) return; if (other) other.hitT = HOLD; // already counted here
  const s = Math.sin(mine.heading), c = Math.cos(mine.heading), wx = mine.position.x + b.at[0] * c + b.at[1] * s, wz = mine.position.z - b.at[0] * s + b.at[1] * c, r = [wx - P.p[0], 0, wz - P.p[2]], j = [b.dir[0] * b.impulse, 0, b.dir[1] * b.impulse];
  P.kick(j, r); P.events.push({ type: 'impact', speed: b.speed, dv: b.impulse / mine.mass, impulse: b.impulse, point: P.local(r).map((a, i) => a + P.cg[i]), dir: P.local([b.dir[0], 0, b.dir[1]]), slide: 0 });
}
