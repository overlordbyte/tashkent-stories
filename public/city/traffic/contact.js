// Contact between cars. One call per frame with everything that has wheels:
//   collideCars([...full cars from createCar, ...traffic vehicles], dt)
// Both kinds need position, heading, velocity, size {length, width}, mass. Full cars get the blow through their own
// physics (sound, dents, sparks, onCrash); traffic vehicles through vehicle.struck(impulse, point, inwards, closingSpeed).
// A car with remote: true (another player's) is never moved or damaged here; its own browser does that.
// Two traffic vehicles that both still follow their lanes are not tested. onHit({a, b, speed, x, z}) reports real blows.
const cross = (ax, az, bx, bz) => ax * bz - az * bx, clamp = (v, a, b) => (v < a ? a : v > b ? b : v);
const box = (c) => { const s = Math.sin(c.heading), k = Math.cos(c.heading), m = c.centre || 0; return { c, x: c.position.x + s * m, z: c.position.z + k * m, s, k, hl: c.size.length / 2, hw: c.size.width / 2 }; };
// half length of a box seen along a direction
const reach = (b, nx, nz) => Math.abs(nx * b.s + nz * b.k) * b.hl + Math.abs(nx * b.k - nz * b.s) * b.hw;
const corners = (b) => [[1, 1], [1, -1], [-1, 1], [-1, -1]].map(([f, r]) => [b.x + b.s * b.hl * f + b.k * b.hw * r, b.z + b.k * b.hl * f - b.s * b.hw * r]);
const inside = (b, x, z) => { const dx = x - b.x, dz = z - b.z; return Math.abs(dx * b.s + dz * b.k) < b.hl + 0.05 && Math.abs(dx * b.k - dz * b.s) < b.hw + 0.05; };
const fixed = (c) => c.remote === true || (!c.physics && !c.struck); // moved by somebody else: others bounce off it, it takes nothing
const spin = (c) => (c.physics ? c.physics.w[1] : c.spin || 0);

export function collideCars(cars, dt, onHit = null, skip = null) { // skip(a, b): true for a pair somebody else settles
  const B = cars.map(box);
  for (let i = 0; i < B.length; i++) for (let j = i + 1; j < B.length; j++) {
    const a = B[i], b = B[j]; if ((a.c.onRails && b.c.onRails) || (fixed(a.c) && fixed(b.c)) || skip?.(a.c, b.c)) continue; const dx = b.x - a.x, dz = b.z - a.z, R = Math.hypot(a.hl, a.hw) + Math.hypot(b.hl, b.hw); if (dx * dx + dz * dz > R * R || Math.abs(a.c.position.y - b.c.position.y) > 1.8) continue;
    let depth = 1e9, nx = 0, nz = 0; for (const [x, z] of [[a.s, a.k], [a.k, -a.s], [b.s, b.k], [b.k, -b.s]]) { const d = dx * x + dz * z, o = reach(a, x, z) + reach(b, x, z) - Math.abs(d); if (o <= 0) { depth = 0; break; } if (o < depth) { depth = o; nx = d < 0 ? -x : x; nz = d < 0 ? -z : z; } } if (!depth) continue;
    const pts = [...corners(a).filter((p) => inside(b, ...p)), ...corners(b).filter((p) => inside(a, ...p))]; let x = 0, z = 0; for (const p of pts) { x += p[0] / pts.length; z += p[1] / pts.length; } if (!pts.length) { x = (a.x + b.x) / 2; z = (a.z + b.z) / 2; }
    solve(a, b, nx, nz, depth, x, z, dt, onHit);
  }
}
function solve(a, b, nx, nz, depth, x, z, dt, onHit) { // n points from a to b
  const A = a.c, C = b.c, ia = fixed(A) ? 0 : 1 / A.mass, ib = fixed(C) ? 0 : 1 / C.mass, I = (q) => (fixed(q.c) ? 0 : 12) / (q.c.mass * (4 * q.hl * q.hl + 4 * q.hw * q.hw)), Ia = I(a), Ib = I(b), rax = x - a.x, raz = z - a.z, rbx = x - b.x, rbz = z - b.z, wa = spin(A), wb = spin(C);
  // yaw w about +y moves a point r by (w * rz, -w * rx)
  const vx = C.velocity.x + wb * rbz - A.velocity.x - wa * raz, vz = C.velocity.z - wb * rbx - A.velocity.z + wa * rax, vn = vx * nx + vz * nz;
  const share = ia / (ia + ib), fix = Math.min(0.25, Math.max(0, depth - 0.01) * 0.6); shift(A, -nx * fix * share, -nz * fix * share); shift(C, nx * fix * (1 - share), nz * fix * (1 - share));
  if (vn > -0.02) return; const ca = cross(rax, raz, nx, nz), cb = cross(rbx, rbz, nx, nz), K = ia + ib + ca * ca * Ia + cb * cb * Ib, e = clamp(0.22 - 0.012 * -vn, 0.03, 0.22), j = (-(1 + e) * vn) / K;
  let tx = vx - vn * nx, tz = vz - vn * nz; const vt = Math.hypot(tx, tz); if (vt > 0.05) { tx /= vt; tz /= vt; } else tx = tz = 0; const ta = cross(rax, raz, tx, tz), tb = cross(rbx, rbz, tx, tz), jt = Math.min(j * 0.35, vt / (ia + ib + ta * ta * Ia + tb * tb * Ib));
  const jx = nx * j - tx * jt, jz = nz * j - tz * jt; hit(A, -jx, -jz, x, z, -nx, -nz, -vn, j); hit(C, jx, jz, x, z, nx, nz, -vn, j); if (-vn > 1.2) onHit?.({ a: A, b: C, speed: -vn, x, z });
}
function shift(c, x, z) { if (fixed(c)) return; if (c.physics) { c.physics.p[0] += x; c.physics.p[2] += z; } else c.shove(x, z); }
function hit(c, jx, jz, x, z, nx, nz, speed, j) {
  if (fixed(c)) return; const P = c.physics; if (!P) return c.struck(jx, jz, x, z, nx, nz, speed);
  const y = c.position.y + Math.min(0.55, P.spec.cgHeight), r = [x - P.p[0], y - P.p[1], z - P.p[2]]; P.hold = false; P.kick([jx, 0, jz], r); c.velocity.x = P.v[0]; c.velocity.z = P.v[2];
  if (speed > 0.7) P.events.push({ type: 'impact', speed, dv: j / c.mass, impulse: j, point: P.local(r).map((v, i) => v + P.cg[i]), dir: P.local([nx, 0, nz]), slide: 0 });
}
