// Where there is water and how deep it is (shared/src/water.rs of the Windows game, same numbers; no three.js here), for city.js, the tile worker and public/city/craft. The map only says where canals and ponds lie on flat ground;
// the bed is made up: it slopes down from the bank, so one can wade in and out everywhere, and the middle of anything wider than about 4 m is deep enough to swim.
// The surface is always at height 0. Where a street crosses at ground level there is ground. Tiles come and go, so what is near a new tile's edge is worked out again.
const f = Math.fround, SIDE = 30, MOST = 250, AROUND = [1, 0, -1, 0, 0, 1, 0, -1, 1, 1, 1, -1, -1, 1, -1, -1]; // 30 m blocks of points a metre apart; a tile is 50 of them wide
export const DEEPEST = f(2.7), SWIM = 1.3; // deepest bed; from here on feet lose the ground

export class Water {
  constructor(rows) { this.blocks = new Map(); this.k = NaN; this.b = null; this.jobs = []; if (rows) { this.add(rows, null); while (this.work(1000)); } }
  at(i, j) { const k = (j + 4096) * 8192 + i + 4096; if (k !== this.k) { this.k = k; this.b = this.blocks.get(k) || null; } return this.b; }
  get(x, z) { const i = Math.floor(x / SIDE), j = Math.floor(z / SIDE), b = this.at(i, j); return b ? b[(z - j * SIDE) * SIDE + x - i * SIDE] : 0; }
  get empty() { return !this.blocks.size; }

  /** Rows of points under water, three numbers each: z, x of the first one and of the last one; `tile` = [x, z, side]: only its own square is taken. The way to the bank follows in small steps: work() */
  add(rows, tile) {
    const cells = [], [X, Z, S] = tile || [-1e9, -1e9, 2e9];
    for (let n = 0; n < rows.length; n += 3) { const z = rows[n]; if (z < Z || z >= Z + S) continue; for (let x = Math.max(rows[n + 1], X), e = Math.min(rows[n + 2], X + S - 1); x <= e; x++) {
      const i = Math.floor(x / SIDE), j = Math.floor(z / SIDE); let b = this.at(i, j); if (!b) { b = new Uint8Array(SIDE * SIDE); this.blocks.set(this.k, b); this.b = b; } b[(z - j * SIDE) * SIDE + x - i * SIDE] = 255; cells.push(x, z); } }
    if (cells.length) this.jobs.push(this.spread(cells, tile));
  }
  /** A tile goes */
  drop([X, Z, S]) { for (let j = Math.floor(Z / SIDE); j * SIDE < Z + S; j++) for (let i = Math.floor(X / SIDE); i * SIDE < X + S; i++) this.blocks.delete((j + 4096) * 8192 + i + 4096); this.k = NaN; }
  /** Goes on for about so many milliseconds; true while there is more */
  work(ms) { const end = performance.now() + ms; while (this.jobs.length) { if (this.jobs[0].next().done) this.jobs.shift(); if (performance.now() > end) break; } return this.jobs.length > 0; }

  // from the bank inwards; steps along and across cost 10 and 14
  *spread(cells, tile) {
    if (tile) { const [X, Z, S] = tile, R = 26, seam = (x, z) => { const v = this.get(x, z); if (v) { this.b[(z - Math.floor(z / SIDE) * SIDE) * SIDE + x - Math.floor(x / SIDE) * SIDE] = 255; cells.push(x, z); } }; // the neighbours took this tile for land
      for (let a = -R; a < S + R; a++) { for (let b = 1; b <= R; b++) { seam(X + a, Z - b); seam(X + a, Z + S - 1 + b); if (a >= 0 && a < S) { seam(X - b, Z + a); seam(X + S - 1 + b, Z + a); } } if (a % 40 === 0) yield; } }
    let q = [], n = 0;
    for (let c = 0; c < cells.length; c += 2) { const x = cells[c], z = cells[c + 1]; let d = 999; for (let k = 0; k < 16; k += 2) { const v = this.get(x + AROUND[k], z + AROUND[k + 1]); if (k < 8 && v === 0) d = 5; else if (v > 0 && v < 255 && v + (k < 8 ? 10 : 14) < d) d = v + (k < 8 ? 10 : 14); } if (d < 999) q.push(x, z, d); if (c % 2000 === 0) yield; }
    while (q.length) { const next = []; // ring by ring
      for (let e = 0; e < q.length; e += 3) { const x = q[e], z = q[e + 1], d = q[e + 2]; if (++n % 500 === 0) yield; if (d > MOST) continue;
        const v = this.get(x, z); if (v <= d) continue; this.b[(z - Math.floor(z / SIDE) * SIDE) * SIDE + x - Math.floor(x / SIDE) * SIDE] = d;
        for (let k = 0; k < 16; k += 2) { const to = d + (k < 8 ? 10 : 14), X = x + AROUND[k], Z = z + AROUND[k + 1]; if (this.get(X, Z) > to) next.push(X, Z, to); } }
      q = next; }
  }

  /** Metres from the bank, 0 on land */
  off(x, z) {
    const i = Math.floor(x), j = Math.floor(z), u = f(x - i), v = f(z - j), a = this.get(i, j), b = this.get(i + 1, j), c = this.get(i, j + 1), d = this.get(i + 1, j + 1); if (!(a | b | c | d)) return 0;
    const t = f(0.1), u1 = f(1 - u), p = f(f(f(f(a * t)) * u1) + f(f(f(b * t)) * u)), q = f(f(f(f(c * t)) * u1) + f(f(f(d * t)) * u)); return f(f(p * f(1 - v)) + f(q * v));
  }
  /** Depth of the bed below the surface */
  depth(x, z) { const d = this.off(x, z); return d <= f(0.3) ? 0 : Math.min(f(f(d - f(0.3)) * f(0.85)), DEEPEST); }
  /** The way that leads to the bank quickest, into `out`; null on land and far from every bank */
  ashore(x, z, out = [0, 0]) {
    if (this.off(x, z) <= 0) return null;
    for (let r = 1.5; r; r = r === 1.5 ? 4 : r === 4 ? 9 : 0) { const gx = f(this.off(x - r, z) - this.off(x + r, z)), gz = f(this.off(x, z - r) - this.off(x, z + r)), l = Math.hypot(gx, gz); if (l > 0.35) { out[0] = gx / l; out[1] = gz / l; return out; } }
    // in the very middle one side is as good as the other: the first bank in sight
    for (let r = 1; r < 80; r++) for (let k = 0; k < 16; k++) { const a = k * Math.PI * 2 / 16, s = Math.sin(a), c = Math.cos(a); if (this.off(x + s * r, z + c * r) <= 0) { out[0] = s; out[1] = c; return out; } }
    return null;
  }
}

/** For the tile worker: points under water of one tile as rows z, first x, last x. rings: [[outline, holes...], ...] in metres; roads: ten numbers each as in `t.roads`. A street at ground level covers the water */
export function wetRows(areas, roads, X, Z) {
  const rows = new Map();
  for (const rings of areas) {
    let lo = Infinity, hi = -Infinity; for (const p of rings[0]) { lo = Math.min(lo, p[1]); hi = Math.max(hi, p[1]); }
    for (let z = Math.ceil(lo + Z); z <= hi + Z; z++) { const cut = [], zz = z - Z + 1e-6; for (const r of rings) for (let i = 0; i < r.length; i++) { const a = r[i], b = r[(i + 1) % r.length]; if (a[1] > zz !== b[1] > zz) cut.push(a[0] + (b[0] - a[0]) * (zz - a[1]) / (b[1] - a[1])); }
      cut.sort((a, b) => a - b); let l = rows.get(z); if (!l) rows.set(z, l = new Set()); for (let i = 0; i + 1 < cut.length; i += 2) for (let x = Math.ceil(cut[i] + X); x <= cut[i + 1] + X; x++) l.add(x); }
  }
  if (rows.size) for (let n = 0; n < roads.length; n += 10) { const x0 = roads[n], z0 = roads[n + 1], h0 = roads[n + 2], x1 = roads[n + 3], z1 = roads[n + 4], h1 = roads[n + 5]; if (h0 >= 0.3 && h1 >= 0.3) continue;
    const dx = x1 - x0, dz = z1 - z0, far = roads[n + 6] / 2 + (roads[n + 7] >= 3 && roads[n + 7] < 6 ? 2.8 : 0.4); // paving goes with proper streets
    for (let z = Math.floor(Math.min(z0, z1) - far); z <= Math.max(z0, z1) + far; z++) { const l = rows.get(z); if (l) for (const x of l) { if (x < Math.min(x0, x1) - far || x > Math.max(x0, x1) + far) continue; const u = Math.min(1, Math.max(0, ((x - x0) * dx + (z - z0) * dz) / (dx * dx + dz * dz || 1e-6))); if (h0 + (h1 - h0) * u < 0.3 && Math.hypot(x - x0 - dx * u, z - z0 - dz * u) < far) l.delete(x); } } }
  const out = []; for (const [z, l] of rows) { let at = null, was; for (const x of [...l].sort((a, b) => a - b)) { if (at === null) at = x; else if (x !== was + 1) { out.push(z, at, was); at = x; } was = x; } if (at !== null) out.push(z, at, was); }
  return new Int32Array(out);
}
