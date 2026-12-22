// Car against car for createCar() cars: boxes seen from above, equal and opposite impulses through the cars' own physics,
// so dents, damage and crash sound come from the cars themselves. Used only until traffic's own contact runs.
const axes = (c) => { const s = Math.sin(c.heading), k = Math.cos(c.heading), m = c.centre || 0; return { x: c.position.x + s * m, z: c.position.z + k * m, f: [s, k], r: [k, -s], hl: c.size.length / 2 - 0.05, hw: c.size.width / 2 - 0.03 }; };
const inside = (o, x, z) => { const dx = x - o.x, dz = z - o.z; return Math.abs(dx * o.f[0] + dz * o.f[1]) <= o.hl + 0.02 && Math.abs(dx * o.r[0] + dz * o.r[1]) <= o.hw + 0.02; };
const corners = (o) => [[1, 1], [1, -1], [-1, 1], [-1, -1], [1, 0], [-1, 0], [0, 1], [0, -1]].map(([a, b]) => [o.x + o.f[0] * o.hl * a + o.r[0] * o.hw * b, o.z + o.f[1] * o.hl * a + o.r[1] * o.hw * b]);

// Do two cars touch, or come within pad metres of it?
export function close(a, b, pad = 0.12) { if (Math.abs(a.position.y - b.position.y) > 1.6) return false; const A = axes(a), B = axes(b), X = B.x - A.x, Z = B.z - A.z; for (const [x, z] of [A.f, A.r, B.f, B.r]) { const p = (o) => Math.abs(o.f[0] * x + o.f[1] * z) * o.hl + Math.abs(o.r[0] * x + o.r[1] * z) * o.hw; if (p(A) + p(B) + pad < Math.abs(X * x + Z * z)) return false; } return true; }

// Returns the closing speed in m/s, or 0 when they do not touch. A car without .physics, or a remote one, acts as a wall.
export function touch(a, b) {
  if (Math.abs(a.position.y - b.position.y) > 1.6) return 0; const dx = b.position.x - a.position.x, dz = b.position.z - a.position.z, reach = (a.size.length + b.size.length) / 2 + 1; if (dx * dx + dz * dz > reach * reach) return 0;
  const A = axes(a), B = axes(b), X = B.x - A.x, Z = B.z - A.z; let depth = 1e9, n = null;
  for (const [x, z] of [A.f, A.r, B.f, B.r]) { const p = (o) => Math.abs(o.f[0] * x + o.f[1] * z) * o.hl + Math.abs(o.r[0] * x + o.r[1] * z) * o.hw, d = X * x + Z * z, q = p(A) + p(B) - Math.abs(d); if (q <= 0) return 0; if (q < depth) { depth = q; n = d > 0 ? [x, z] : [-x, -z]; } }
  let px = 0, pz = 0, k = 0; for (const [x, z] of corners(A)) if (inside(B, x, z)) { px += x; pz += z; k++; } for (const [x, z] of corners(B)) if (inside(A, x, z)) { px += x; pz += z; k++; } if (k) { px /= k; pz /= k; } else { px = (A.x + B.x) / 2; pz = (A.z + B.z) / 2; }
  const P = a.physics, Q = b.remote ? null : b.physics, Nb = [n[0], 0, n[1]], Na = [-n[0], 0, -n[1]], y = Math.min(a.position.y, b.position.y) + 0.55, arm = (p) => [px - p[0], y - p[1], pz - p[2]], ra = arm(P.p), share = Q ? P.spec.mass / (P.spec.mass + Q.spec.mass) : 0;
  const va = P.pointVelocity(ra), rb = Q && arm(Q.p), vb = Q ? Q.pointVelocity(rb) : [b.velocity.x, 0, b.velocity.z], ma = P.effectiveMass(Na, ra), mb = Q ? Q.effectiveMass(Nb, rb) : Infinity;
  const push = Math.max(0, depth - 0.01) * 0.8; P.p[0] -= n[0] * push * (1 - share); P.p[2] -= n[1] * push * (1 - share); if (Q) { Q.p[0] += n[0] * push * share; Q.p[2] += n[1] * push * share; }
  const v = P.bounce(Na, ra, 0.3, mb, vb); Q?.bounce(Nb, rb, 0.3, ma, va); if (v > 0.2) { P.hold = false; if (Q) Q.hold = false; } return v;
}
