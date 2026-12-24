// One map tile turned into numbers: points, colours, places of lamps and trees, walls to bump into.
// Nothing here touches the page or the graphics card, so it runs in a worker (tile-worker.js); city.js makes the meshes.
import { SURF } from './look.js';
import { corners } from './signs.js';
import { createPlanting } from './trees.js';
import { createWalls } from './walls.js';
import { furnish } from './street.js';
import { createFamous } from './famous.js';

const WALLS = {
  0: ['#e9dfca', '#d9c7a4', '#efe9da', '#cdb892', '#d6c6ae', '#c9b8a0', '#b98a6c', '#a9b7a6', '#b7c3cc'],
  1: ['#cfc6b4', '#d8cfbf', '#c2b9a7', '#d3c1a0', '#bfc3c1', '#dcc9a8'],
  2: ['#d9cdb5', '#cdbd9f', '#e0d6c2', '#c8c6bd'],
  3: ['#9fb2bb', '#a8b4b8', '#8d9ea8', '#b4bcbd', '#98a3ad'],
  4: ['#e3d8c3', '#d5c3a2', '#e8e3d6', '#c9b08e', '#d9d2c5', '#cbb79a'],
  5: ['#b9bdbd', '#a3adb1', '#c4bdac', '#97a4a8'],
  7: ['#d3bb90', '#c9ae80'], 8: ['#ddd0b5'],
};
const BRICK = ['#e2c9a4', '#d9b98c', '#c99c78', '#e8d9bd'];
const ROOFS = {
  0: ['#a65a41', '#8f9a9e', '#7d8f95', '#b7704f', '#96a3a4', '#9b4f3d', '#6f8a86'],
  1: ['#8f8b84', '#9b958b'], 2: ['#928d85', '#a09a8f'], 3: ['#6d7b83', '#58666e'],
  4: ['#a39c90', '#8c949a', '#a8664c'], 5: ['#8fa0a8', '#aab3b5', '#7c98a4'], 7: ['#c9b48b'], 8: ['#cfc3a8'],
};
// surface, colour and drawing order of the ground areas
const AREA = [[2, '#5d6e3f'], [2, '#526338'], [2, '#567741'], [2, '#857f54'], [1, '#a5a098'], [0, '#6b6a68'], [3, '#2b4a4a'], [1, '#9f9a91'], [2, '#6d7147'], [3, '#b3a588']];
const ORDER = [3, 7, 0, 8, 1, 9, 4, 5, 2];
const ROAD = { '-1': '#6f665a', 0: '#a09b92', 1: '#6b6a68', 2: '#646362', 3: '#5e5e5e', 4: '#58595a', 5: '#545556', 6: '#505152' };

export const G1 = 30, G2 = 60, G3 = 90; // squares in metres for looking up walls, streets, and walls that get balconies

/** Lines sorted into squares. Built with put(), sent as three flat arrays, read back with get(x, z). */
export class Grid {
  constructor(size, width, data = null) { this.size = size; this.width = width; this.cells = new Map(); this.list = []; if (data) { Object.assign(this, data); this.list.length = data.rec.length / width; } }
  put(x0, z0, x1, z1, pad, rec) {
    const G = this.size, n = this.list.push(rec) - 1;
    for (let i = Math.floor((Math.min(x0, x1) - pad) / G); i <= Math.floor((Math.max(x0, x1) + pad) / G); i++)
      for (let j = Math.floor((Math.min(z0, z1) - pad) / G); j <= Math.floor((Math.max(z0, z1) + pad) / G); j++) { const k = i * 100003 + j, a = this.at(i, j); if (a === NONE) this.cells.set(k, [rec]); else a.push(rec); }
    return n;
  }
  data() { // off[square] .. off[square + 1] is the part of ids that lies in that square
    let i0 = 1e9, j0 = 1e9, i1 = -1e9, j1 = -1e9; const at = [];
    for (const [k, a] of this.cells) { const i = Math.round(k / 100003), j = k - i * 100003; at.push([i, j, a]); if (i < i0) i0 = i; if (i > i1) i1 = i; if (j < j0) j0 = j; if (j > j1) j1 = j; }
    const nj = at.length ? j1 - j0 + 1 : 0, ni = at.length ? i1 - i0 + 1 : 0, off = new Uint32Array(ni * nj + 1), id = new Map(this.list.map((r, i) => [r, i])); let n = 0;
    for (const [i, j, a] of at) off[(i - i0) * nj + j - j0 + 1] = a.length; for (let i = 1; i < off.length; i++) off[i] += off[i - 1]; n = off[off.length - 1];
    const ids = new Uint32Array(n); for (const [i, j, a] of at) { const o = off[(i - i0) * nj + j - j0]; a.forEach((r, q) => { ids[o + q] = id.get(r); }); }
    return { i0, j0, ni, nj, off, ids, rec: new Float32Array(this.list.flat()) };
  }
  at(i, j) {
    const k = i * 100003 + j; let a = this.cells.get(k); if (a) return a; if (!this.rec) return NONE;
    const u = i - this.i0, v = j - this.j0; if (u < 0 || v < 0 || u >= this.ni || v >= this.nj) return NONE; const o = u * this.nj + v, e = this.off[o + 1]; if (this.off[o] === e) return NONE;
    a = []; for (let q = this.off[o]; q < e; q++) a.push(this.line(this.ids[q])); this.cells.set(k, a); return a;
  }
  line(n) { return (this.list[n] ??= Array.from(this.rec.subarray(n * this.width, (n + 1) * this.width))); }
  get(x, z) { return this.at(Math.floor(x / this.size), Math.floor(z / this.size)); }
  all() { if (this.rec) for (let n = this.rec.length / this.width - 1; n >= 0; n--) this.line(n); return this.list; }
}
const NONE = Object.freeze([]);
export const edge = (t, ax, az, bx, bz, H) => { ax += t.X; bx += t.X; az += t.Z; bz += t.Z; t.walls.put(ax, az, bx, bz, 3, [ax, az, bx, bz, H]); };

/** Walls for detail.js: numbers in a row, unpacked when the player comes near. */
const FIELDS = ['x', 'z', 'tx', 'tz', 'nx', 'nz', 'L', 'H', 's', 'lay', 'floors', 'bays', 'ground'];
const boxed = (rec) => { const o = {}; for (const [k, a] of rec) o[k] = new Float64Array(a.flatMap((w) => FIELDS.map((f) => w[f]))); return o; };
const unbox = (f) => { const o = []; for (let i = 0; i < f.length; i += FIELDS.length) o.push(Object.fromEntries(FIELDS.map((k, j) => [k, f[i + j]]))); return o; };

// ---------- geometry buffer
export class Buf {
  constructor() { this.p = []; this.n = []; this.c = []; this.t = []; this.i = []; this.v = 0; }
  add(x, y, z, nx, ny, nz, c, u = 0, w = 0, l = 0) { this.p.push(x, y, z); this.n.push(nx * 127, ny * 127, nz * 127); this.c.push(c[0], c[1], c[2]); this.t.push(u, w, l); return this.v++; }
  tri(a, b, c) { this.i.push(a, b, c); }
  quad(a, b, c, d) { this.i.push(a, b, c, a, c, d); }
  // cut: { size, far }: one piece per square of `size` metres, drawn only within `far` metres of the player
  pack(out, mat, cut) {
    if (!this.i.length) return;
    const I = this.i, P = this.p, Ix = this.v > 65535 ? Uint32Array : Uint16Array;
    const ball = (ix) => { let x0 = 1e9, x1 = -1e9, y0 = 1e9, y1 = -1e9, z0 = 1e9, z1 = -1e9; for (const i of ix) { const x = P[i * 3], y = P[i * 3 + 1], z = P[i * 3 + 2]; if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y; if (z < z0) z0 = z; if (z > z1) z1 = z; } return [(x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2, Math.hypot(x1 - x0, y1 - y0, z1 - z0) / 2]; };
    let parts;
    if (cut) {
      const cells = new Map(), G = cut.size;
      for (let k = 0; k < I.length; k += 3) { const a = I[k] * 3, id = Math.floor(P[a] / G) * 1000 + Math.floor(P[a + 2] / G); let c = cells.get(id); if (!c) cells.set(id, (c = [])); c.push(I[k], I[k + 1], I[k + 2]); }
      parts = [...cells.values()].map((ix) => ({ index: new Ix(ix), ball: ball(ix) })); // the points are shared, every square has its own index
    } else parts = [{ index: new Ix(I), ball: ball(I) }];
    out.push({ kind: 'mesh', mat, far: cut ? cut.far : 0, position: new Float32Array(P), normal: new Int8Array(this.n), color: new Uint8Array(this.c), tuv: new Float32Array(this.t), parts });
  }
}

/** T: the classes Matrix4, Quaternion, Vector2, Vector3, Color and ShapeUtils of three.js; canvas(n, draw): a canvas of n x n; head: the bulb of a street lamp */
export function createTiles({ T: THREE, q, TS, names, canvas, head: HEAD }) {
  const col = {};
  const rgb = (h) => (col[h] ||= new THREE.Color(h).toArray().map((v) => Math.round(v * 255))); // linear
  const pick = (a, s) => a[s % a.length], planting = createPlanting(THREE);
  const record = (t, w) => { const k = Math.floor((w.x + t.X) / G3) + ',' + Math.floor((w.z + t.Z) / G3); let a = t.rec.get(k); if (!a) t.rec.set(k, (a = [])); a.push(w); };
  const area2 = (r) => { let a = 0; for (let i = 0, n = r.length; i < n; i++) { const p = r[i], q = r[(i + 1) % n]; a += p[0] * q[1] - q[0] * p[1]; } return a; };
  const ring = (f) => { const r = []; for (let i = 0; i < f.length; i += 2) r.push([f[i] / 10, f[i + 1] / 10]); return r; };
  const V2 = (r) => r.map((p) => new THREE.Vector2(p[0], p[1]));
  function cap(buf, rings, y, c, layer = 0) {
    const tris = THREE.ShapeUtils.triangulateShape(V2(rings[0]), rings.slice(1).map(V2)), all = rings.flat(), o = buf.v;
    for (const p of all) buf.add(p[0], y, p[1], 0, 1, 0, c, 0, 0, layer);
    for (const [a, b, d] of tris) { const A = all[a], Bb = all[b], C = all[d]; (Bb[0] - A[0]) * (C[1] - A[1]) - (Bb[1] - A[1]) * (C[0] - A[0]) > 0 ? buf.tri(o + a, o + d, o + b) : buf.tri(o + a, o + b, o + d); }
  }
  function dome(buf, cx, cz, r, y, h, c1, c2, seg = 20) {
    const K = 7, o = buf.v;
    for (let k = 0; k <= K; k++) for (let s = 0; s <= seg; s++) {
      const a = (k / K) * Math.PI / 2, b = (s / seg) * Math.PI * 2, rr = Math.cos(a) * r * (1 + 0.06 * Math.sin(a * 2));
      const nx = Math.cos(a) * Math.cos(b), nz = Math.cos(a) * Math.sin(b);
      buf.add(cx + rr * Math.cos(b), y + Math.sin(a) * h, cz + rr * Math.sin(b), nx, Math.sin(a), nz, s % 2 ? c1 : c2, 0, 0, 25);
    }
    for (let k = 0; k < K; k++) for (let s = 0; s < seg; s++) { const a = o + k * (seg + 1) + s, b = a + seg + 1; buf.quad(a, b, b + 1, a + 1); }
  }

  // does a wall look at a big street? steps out of the wall and asks for a street of class 3 or more close to each step
  const street = (t, x, z, nx, nz) => { for (const o of [10, 24, 38, 52]) { const X = x + nx * o + t.X, Z = z + nz * o + t.Z; for (const r of t.roads.get(X, Z)) { if (r[7] < 3) continue; const dx = r[3] - r[0], dz = r[4] - r[1], u = Math.min(1, Math.max(0, ((X - r[0]) * dx + (Z - r[1]) * dz) / (dx * dx + dz * dz || 1))); if ((X - r[0] - dx * u) ** 2 + (Z - r[1] - dz * u) ** 2 < 100) return true; } } return false; };

  // ---------- buildings
  function building(buf, b, tile) {
    const [k, hd, s] = b, H = hd / 10, rings = b.slice(3).map(ring);
    if (area2(rings[0]) < 0) rings[0].reverse();
    for (let i = 1; i < rings.length; i++) if (area2(rings[i]) > 0) rings[i].reverse();
    if (k === 9) { for (const r of rings) r.forEach((p, i) => { const q = r[(i + 1) % r.length]; edge(tile, p[0], p[1], q[0], q[1], H); }); return; } // a well-known place: landmarks.js draws it
    const floors = Math.max(1, Math.round(H / 3.1)), sheds = k === 0 || k === 5;
    const lay = k === 0 ? 1 : k === 1 ? (floors <= 5 ? pick([2, 9, 9, 3, 2], s) : pick([2, 2, 3, 10], s)) : k === 2 ? (floors <= 5 && s % 5 === 0 ? 9 : 3) : k === 3 ? 4 : k === 4 ? (floors > 2 && s % 4 === 0 ? 10 : 5) : k === 5 ? 6 : 7;
    const wall = rgb(pick(lay === 9 ? BRICK : WALLS[k], s)), roof = rgb(pick(ROOFS[k], s >> 1)), roofS = 20 + (sheds ? SURF.roof : SURF.bitumen), cem = rgb('#b5afa3');
    const ground = floors < 2 ? 0 : k === 1 || k === 2 ? (s % 6 === 0 ? 8 : 11) : k === 3 || (k === 4 && s % 3 !== 0) ? 8 : 0;
    for (const r of rings) for (let i = 0; i < r.length; i++) {
      const p = r[i], q = r[(i + 1) % r.length], dx = q[0] - p[0], dz = q[1] - p[1], L = Math.hypot(dx, dz);
      if (L < 0.05) continue;
      const nx = dz / L, nz = -dx / L, bays = Math.round(L / 3.2), l = bays && H > 2.8 ? lay : 0, shop = l && k < 5 && k !== 0 && L > 6 && (s * 7 + i) % 9 < 7 && ground !== 8 && street(tile, (p[0] + q[0]) / 2, (p[1] + q[1]) / 2, nx, nz), gr = shop ? 8 : l && ground ? ground : 0, fh = H / floors, par = H > 6 && !(k === 0 && rings[0].length === 4 && H < 9) && k !== 7 && k !== 8 ? 0.75 : 0;
      const u0 = ((s * 3 + i * 5) % 32), u1 = u0 + Math.max(bays, 1) / 4;
      const strip = (y0, y1, v0, v1, ly, col, f = 1) => { const a = buf.add(p[0], y0, p[1], nx * f, 0, nz * f, col, u0, v0, ly), bb = buf.add(q[0], y0, q[1], nx * f, 0, nz * f, col, u1, v0, ly), c = buf.add(q[0], y1, q[1], nx * f, 0, nz * f, col, u1, v1, ly), d = buf.add(p[0], y1, p[1], nx * f, 0, nz * f, col, u0, v1, ly); f > 0 ? buf.i.push(a, d, c, a, c, bb) : buf.i.push(a, c, d, a, bb, c); };
      if (gr) { const row = (s >> 2) % 4; strip(0, fh, row / 4, (row + 1) / 4, gr, gr === 8 ? cem : wall); if (floors > 1) strip(fh, H, 0.25, floors / 4, l, wall); } else strip(0, H, 0, floors / 4, l, wall);
      if (par) { strip(H, H + par, 0, 0, 24, cem); strip(H, H + par, 0, 0, 24, cem, -1); }
      if (l && i < 60) record(tile, { x: p[0], z: p[1], tx: dx / L, tz: dz / L, nx, nz, L, H, s, lay: l, floors, bays, ground: gr });
      edge(tile, p[0], p[1], q[0], q[1], H);
    }
    const r = rings[0];
    if (k === 0 && r.length === 4 && H < 9) { // hipped roof
      const d01 = Math.hypot(r[1][0] - r[0][0], r[1][1] - r[0][1]), d12 = Math.hypot(r[2][0] - r[1][0], r[2][1] - r[1][1]);
      const q = d01 >= d12 ? r : [r[1], r[2], r[3], r[0]], W = Math.min(d01, d12), L = Math.max(d01, d12), t = Math.min(0.5, W / 2 / L), top = H + W * 0.22;
      const mid = (a, b2, f) => [a[0] + (b2[0] - a[0]) * f, a[1] + (b2[1] - a[1]) * f];
      const e1 = mid(q[0], q[3], 0.5), e2 = mid(q[1], q[2], 0.5), r1 = mid(e1, e2, t), r2 = mid(e1, e2, 1 - t);
      const face = (pts) => {
        const [A, Bb, C] = pts, ux = Bb[0] - A[0], uy = Bb[2] - A[2], uz = Bb[1] - A[1], vx = C[0] - A[0], vy = C[2] - A[2], vz = C[1] - A[1];
        let nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx; const f = ny < 0, m = (Math.hypot(nx, ny, nz) || 1) * (f ? -1 : 1);
        const ids = pts.map((p) => buf.add(p[0], p[2], p[1], nx / m, ny / m, nz / m, roof, 0, 0, roofS));
        for (let i = 2; i < ids.length; i++) f ? buf.tri(ids[0], ids[i], ids[i - 1]) : buf.tri(ids[0], ids[i - 1], ids[i]);
      };
      const P = (p, y) => [p[0], p[1], y];
      face([P(q[0], H), P(q[1], H), P(r2, top), P(r1, top)]); face([P(q[2], H), P(q[3], H), P(r1, top), P(r2, top)]);
      face([P(q[1], H), P(q[2], H), P(r2, top)]); face([P(q[3], H), P(q[0], H), P(r1, top)]);
    } else cap(buf, rings, H, roof, roofS);
    if (k === 7 || k === 8) {
      let cx = 0, cz = 0; for (const p of r) { cx += p[0] / r.length; cz += p[1] / r.length; }
      const A = Math.abs(area2(r)) / 2;
      if (k === 8) dome(buf, cx, cz, Math.sqrt(A / Math.PI) * 0.97, H, 26, rgb('#1a94a6'), rgb('#5fc4c4'), 48);
      else if (A > 140 && rings.length === 1) { const R = Math.min(9, Math.sqrt(A) * 0.22); dome(buf, cx, cz, R, H, R * 1.15, rgb('#1590a0'), rgb('#36aeb6')); }
    }
  }

  const famous = createFamous({ rgb, cap });

  // ---------- roads
  function ribbon(buf, P, off, w, c, y = 0, sf = 0, lanes = 0) { // P: [x, z, h]; off: lateral offset
    const n = P.length; let pa = -1, pb = -1, run = 0; // on a road the third number is minus the distance along it (look.js: patches and cracks)
    for (let i = 0; i < n; i++) {
      const a = P[Math.max(i - 1, 0)], b = P[Math.min(i + 1, n - 1)], p = P[i];
      let ax = p[0] - a[0], az = p[1] - a[1], bx = b[0] - p[0], bz = b[1] - p[1]; const la = Math.hypot(ax, az), lb = Math.hypot(bx, bz);
      if (la > 0) { ax /= la; az /= la; } if (lb > 0) { bx /= lb; bz /= lb; }
      if (!la) { ax = bx; az = bz; } if (!lb) { bx = ax; bz = az; }
      let tx = ax + bx, tz = az + bz; const lt = Math.hypot(tx, tz) || 1; tx /= lt; tz /= lt;
      const m = 1 / Math.max(0.5, tx * ax + tz * az), nx = -tz * m, nz = tx * m, h = Math.abs(p[2]) + y; if (i && lanes) run += la; const z = lanes ? -run : sf;
      const l = buf.add(p[0] + nx * (off - w / 2), h, p[1] + nz * (off - w / 2), 0, 1, 0, c, 0, lanes, z), r = buf.add(p[0] + nx * (off + w / 2), h, p[1] + nz * (off + w / 2), 0, 1, 0, c, 1, lanes, z);
      if (i) buf.i.push(pa, r, l, pa, pb, r); // faces up
      pa = l; pb = r;
    }
  }
  function disc(buf, p, r, c, sf = 0) { const o = buf.add(p[0], Math.abs(p[2]), p[1], 0, 1, 0, c, 0, 0, sf); for (let i = 0; i < 10; i++) { const a = (i / 10) * 6.2832; buf.add(p[0] + Math.cos(a) * r, Math.abs(p[2]), p[1] + Math.sin(a) * r, 0, 1, 0, c, 0, 0, sf); } for (let i = 0; i < 10; i++) buf.tri(o, o + 1 + ((i + 1) % 10), o + 1 + i); }
  const cutLine = (P, a, b) => { // part of a polyline between distances a and b
    const o = []; let s = 0;
    for (let i = 1; i < P.length; i++) {
      const p = P[i - 1], q = P[i], L = Math.hypot(q[0] - p[0], q[1] - p[1]), e = s + L;
      if (e > a && s < b && L > 0) { const f = (d) => { const t = (d - s) / L; return [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t, Math.abs(p[2]) + (Math.abs(q[2]) - Math.abs(p[2])) * t]; }; if (!o.length) o.push(f(Math.max(a, s))); o.push(f(Math.min(b, e))); }
      s = e;
    }
    return o;
  };
  const len = (P) => { let s = 0; for (let i = 1; i < P.length; i++) s += Math.hypot(P[i][0] - P[i - 1][0], P[i][1] - P[i - 1][1]); return s; };
  function marks(buf, P, r, y) {
    const [rank, wd, ow, tr] = r, w = wd / 10, L = len(P), a = tr & 1 ? 10 : 0, b = L - (tr & 2 ? 10 : 0), white = rgb('#cfccc3');
    if (rank < 3 || w < 6 || b - a < 6) return;
    const solid = (o) => ribbon(buf, cutLine(P, a, b), o, 0.16, white, y);
    const dash = (o) => { for (let s = a + 1; s + 3 < b; s += 9) { const q = cutLine(P, s, s + 3.4); if (q.length > 1) ribbon(buf, q, o, 0.15, white, y); } };
    const n = Math.max(1, Math.round(w / 3.4));
    if (ow) for (let i = 1; i < n; i++) dash(-w / 2 + (w / n) * i);
    else { if (rank >= 4) { solid(-0.17); solid(0.17); for (let i = 1; i < n / 2 - 0.4; i++) { dash((w / n) * i); dash((-w / n) * i); } } else dash(0); }
    if (rank >= 5) { if (ow) ribbon(buf, cutLine(P, a, b), -w / 2 + 0.3, 0.2, rgb('#c99a2b'), y); else solid(-w / 2 + 0.4); solid(w / 2 - 0.4); }
  }
  function sides(buf, P, w, pier) { // concrete sides of ramps and bridges
    const c = rgb('#a9a59c'), c2 = rgb('#cfcabd');
    for (let i = 1; i < P.length; i++) {
      const p = P[i - 1], q = P[i], dx = q[0] - p[0], dz = q[1] - p[1], L = Math.hypot(dx, dz) || 1, nx = -dz / L, nz = dx / L, hp = Math.abs(p[2]), hq = Math.abs(q[2]), br = p[2] < 0 && q[2] < 0;
      if (hp < 0.5 && hq < 0.5) continue;
      for (const s of [-1, 1]) {
        const o = (s * w) / 2, X = nx * s, Z = nz * s, y0 = br ? hp - 1.1 : 0, y1 = br ? hq - 1.1 : 0;
        const f = (a, b, d, e, cc) => { const A = buf.add(p[0] + nx * o, a, p[1] + nz * o, X, 0, Z, cc, 0, 0, 4), Bb = buf.add(q[0] + nx * o, b, q[1] + nz * o, X, 0, Z, cc, 0, 0, 4), C = buf.add(q[0] + nx * o, d, q[1] + nz * o, X, 0, Z, cc, 0, 0, 4), D = buf.add(p[0] + nx * o, e, p[1] + nz * o, X, 0, Z, cc, 0, 0, 4); buf.quad(A, Bb, C, D); };
        f(y0, y1, hq, hp, c); f(hp, hq, hq + 0.8, hp + 0.8, c2);
      }
      if (br && i % 3 === 1 && pier(p[0], p[1], hp - 0.5)) { // pillar
        const o = 0.7, y = hp - 0.5; for (const [x, z, X, Z] of [[-o, -o, 0, -1], [o, -o, 1, 0], [o, o, 0, 1], [-o, o, -1, 0]]) { const ex = Z ? -Z * o * 2 : 0, ez = X ? X * o * 2 : 0, A = buf.add(p[0] + x, 0, p[1] + z, X, 0, Z, c, 0, 0, 4), Bb = buf.add(p[0] + x + ex, 0, p[1] + z + ez, X, 0, Z, c, 0, 0, 4), C = buf.add(p[0] + x + ex, y, p[1] + z + ez, X, 0, Z, c, 0, 0, 4), D = buf.add(p[0] + x, y, p[1] + z, X, 0, Z, c, 0, 0, 4); buf.quad(A, Bb, C, D); }
      }
    }
  }

  // the same thing at many places, in squares of 250 m, each drawn only within `far` metres (0: in one piece, always). pts: [x, z, turn]
  const M = new THREE.Matrix4(), Q = new THREE.Quaternion(), UP = new THREE.Vector3(0, 1, 0), S = new THREE.Vector3(1, 1, 1), T = new THREE.Vector3();
  function scatter(out, what, pts, y, far = 0) {
    const by = new Map(); for (const p of pts) { const k = far ? Math.floor(p[0] / 250) * 1000 + Math.floor(p[1] / 250) : 0; if (!by.has(k)) by.set(k, []); by.get(k).push(p); }
    for (const l of by.values()) {
      const m = new Float32Array(l.length * 16); let x0 = 1e9, x1 = -1e9, z0 = 1e9, z1 = -1e9;
      l.forEach(([x, z, a], i) => { M.compose(T.set(x, y, z), Q.setFromAxisAngle(UP, a), S).toArray(m, i * 16); if (x < x0) x0 = x; if (x > x1) x1 = x; if (z < z0) z0 = z; if (z > z1) z1 = z; });
      out.push({ kind: 'many', what, far, matrix: m, ball: [(x0 + x1) / 2, 4.5, (z0 + z1) / 2, Math.hypot(x1 - x0, z1 - z0) / 2 + (what === 'glow' ? 26 : 6)] });
    }
  }
  const near = (t, x, z, f) => { for (const r of t.roads.get(x, z)) { const dx = r[3] - r[0], dz = r[4] - r[1], q = dx * dx + dz * dz || 1, u = Math.min(1, Math.max(0, ((x - r[0]) * dx + (z - r[1]) * dz) / q)); f(r, Math.hypot(x - r[0] - dx * u, z - r[1] - dz * u)); } };
  const facing = (t, x, z) => { let b = 1e9, a = 0; for (const r of t.roads.get(x + t.X, z + t.Z)) { const dx = r[3] - r[0], dz = r[4] - r[1], qq = dx * dx + dz * dz || 1, u = Math.min(1, Math.max(0, ((x + t.X - r[0]) * dx + (z + t.Z - r[1]) * dz) / qq)), X = r[0] + dx * u - x - t.X, Z = r[1] + dz * u - z - t.Z, d = X * X + Z * Z; if (d < b && r[7] > 0) { b = d; a = Math.atan2(-Z, X); } } return a; };

  // ---------- in steps, so that a browser without workers can spread them over frames
  function* build(job, d) {
    const { X, Z } = job, t = { X, Z, walls: new Grid(G1, 5), roads: new Grid(G2, 10), rec: new Map(), trees: [] }, out = [], blocks = new Map();
    const areas = new Buf(), water = new Buf(), road = new Buf(), deck = new Buf(), dl = new Buf(), mark = new Buf();
    const skip = (x, z) => job.clear.some((m) => Math.hypot(m.x - t.X - x, m.z - t.Z - z) < m.clear);
    d.a.sort((a, b) => ORDER.indexOf(a[0]) - ORDER.indexOf(b[0]));
    for (const a of d.a) cap(a[0] === 6 ? water : areas, a.slice(1).map(ring), 0, rgb(AREA[a[0]][1]), AREA[a[0]][0]);
    areas.pack(out, 'area'); water.pack(out, 'water'); yield;
    let turn = 0; const R = d.r.map((r) => { const P = []; for (let i = 0; i < r[5].length; i += 3) P.push([r[5][i] / 10, r[5][i + 1] / 10, r[5][i + 2] / 10]); return { r, P, up: P.some((p) => p[2]) }; }).sort((a, b) => a.r[0] - b.r[0]);
    const walk = rgb('#a5a099'), ditch = rgb('#544c40');
    for (const { r, P, up } of R) if (!up && r[0] >= 3 && r[0] < 6) { ribbon(road, P, 0, r[1] / 10 + 5, walk, 0, 1); }
    yield;
    for (const { r, P, up } of R) {
      if (++turn % 60 === 0) yield;
      const w = r[1] / 10, c = rgb(ROAD[r[0]]), b = up ? deck : road, sf = r[0] > 0 ? 0 : r[0] ? 3 : 1;
      ribbon(b, P, 0, w, c, 0, sf, r[0] > 1 ? Math.max(1, Math.round(w / 3.4)) : 0); if (r[0] > 0) { disc(b, P[0], w / 2, c); disc(b, P[P.length - 1], w / 2, c); }
      if (up) sides(deck, P, w, (x, z, h) => { // no pillar where a street runs below
        for (const o of R) if (o.r[0] && o.P !== P) for (let i = 1; i < o.P.length; i++) { const a = o.P[i - 1], e = o.P[i], dx = e[0] - a[0], dz = e[1] - a[1], u = Math.min(1, Math.max(0, ((x - a[0]) * dx + (z - a[1]) * dz) / (dx * dx + dz * dz || 1))); if (Math.hypot(a[0] + dx * u - x, a[1] + dz * u - z) < o.r[1] / 20 + 1.6 && Math.abs(a[2]) + (Math.abs(e[2]) - Math.abs(a[2])) * u < h - 1) return false; }
        edge(t, x - 0.7, z - 0.7, x + 0.7, z - 0.7, h); edge(t, x + 0.7, z - 0.7, x + 0.7, z + 0.7, h); edge(t, x + 0.7, z + 0.7, x - 0.7, z + 0.7, h); edge(t, x - 0.7, z + 0.7, x - 0.7, z - 0.7, h); return true;
      });
      if (r[0] < 0) for (const o of [-0.76, 0.76]) ribbon(mark, P, o, 0.09, rgb('#b9b2a8'), 0, 4);
      if (r[0] > 0 || r[0] < 0) for (let i = 1; i < P.length; i++) { const p = P[i - 1], q = P[i], rec = [p[0] + t.X, p[1] + t.Z, Math.abs(p[2]), q[0] + t.X, q[1] + t.Z, Math.abs(q[2]), w, r[0], r[4], r[2]]; t.roads.put(rec[0], rec[1], rec[3], rec[4], w / 2 + 12, rec); }
    }
    yield;
    for (const { r, P, up } of R) { marks(up ? dl : mark, P, r, up ? 0.02 : 0); if (++turn % 80 === 0) yield; }
    const white = rgb('#d6d3ca');
    for (const [x, z, ang, wd] of d.z) { const ca = Math.cos(ang), sa = Math.sin(ang), w = wd / 10; for (let o = -w / 2 + 0.5; o < w / 2 - 0.2; o += 1) { const X = x / 10 - sa * o, Z = z / 10 + ca * o; ribbon(mark, [[X - ca * 1.7, Z - sa * 1.7, 0], [X + ca * 1.7, Z + sa * 1.7, 0]], 0, 0.5, white); } }
    deck.pack(out, 'deck'); dl.pack(out, 'deckLine'); yield;

    // kerbs, irrigation ditches (ariq), street poles with wires: broken off where another road crosses
    const kerb = new Buf(), kc = rgb('#c6c4be'), paver = rgb('#a4594a'), masts = [], posts = [], wires = [], own = [], free = (x, z, m) => { let ok = true; near(t, x + t.X, z + t.Z, (o, dd) => { if (o[7] > 0 && dd < o[6] / 2 + m) ok = false; }); return ok; };
    let nk = 0;
    for (const { r, P, up } of R) {
      if (up || r[0] < 2) continue; const w = r[1] / 10, L = len(P), st = Math.max(2, L / Math.ceil(L / 5)); if (L < 8) continue;
      for (const sd of [-1, 1]) {
        let run = []; const flush = () => { if (run.length > 1) { const o = sd * (w / 2 + 0.13); ribbon(kerb, run.map((p) => [p[0], p[1], 0.14]), o, 0.18, kc, 0, 4); for (const [a, dir] of [[o - 0.09, -1], [o + 0.09, 1]]) for (let i = 1; i < run.length; i++) { const p = run[i - 1], e = run[i], nx = (-p[3] * dir), nz = p[2] * dir, X = -p[3] * a, Z = p[2] * a, X2 = -e[3] * a, Z2 = e[2] * a, A = kerb.add(p[0] + X, 0, p[1] + Z, nx, 0, nz, kc, 0, 0, 4), B2 = kerb.add(e[0] + X2, 0, e[1] + Z2, nx, 0, nz, kc, 0, 0, 4), C2 = kerb.add(e[0] + X2, 0.14, e[1] + Z2, nx, 0, nz, kc, 0, 0, 4), D2 = kerb.add(p[0] + X, 0.14, p[1] + Z, nx, 0, nz, kc, 0, 0, 4); dir > 0 ? kerb.i.push(A, C2, D2, A, B2, C2) : kerb.i.push(A, D2, C2, A, C2, B2); } const low = run.map((p) => [p[0], p[1], 0]); if (r[0] > 4 && r[2] && sd < 0) ribbon(mark, low, sd * (w / 2 + 0.85), 1.25, paver, 0, 1); // the median: red paving
          else if (r[0] > 2 && r[0] < 6) { ribbon(mark, low, sd * (w / 2 + 0.95), 0.75, kc, 0, 4); ribbon(mark, low, sd * (w / 2 + 0.95), 0.45, ditch, 0, 3); } } run = []; };
        for (let a = 0; a <= L + 0.01; a += st) { const c2 = cutLine(P, Math.max(0, Math.min(a, L - 0.6)), Math.min(L, a + 0.6)); if (c2.length < 2) { flush(); continue; } const [p, e] = [c2[0], c2[c2.length - 1]], l = Math.hypot(e[0] - p[0], e[1] - p[1]) || 1, tx = (e[0] - p[0]) / l, tz = (e[1] - p[1]) / l, o = sd * (w / 2 + 0.3), pt = a > L - 0.6 ? e : p; if (free(pt[0] - tz * o, pt[1] + tx * o, 0.05)) run.push([pt[0], pt[1], tx, tz]); else flush(); }
        flush();
      }
      if (r[0] < 3 && L > 70) { let last = null; for (let a = 12; a < L - 6; a += 36) { const c2 = cutLine(P, a, a + 1), [p, e] = [c2[0], c2[c2.length - 1]], l = Math.hypot(e[0] - p[0], e[1] - p[1]) || 1, tx = (e[0] - p[0]) / l, tz = (e[1] - p[1]) / l, x = p[0] - tz * (w / 2 + 0.75), z = p[1] + tx * (w / 2 + 0.75); if (!free(x, z, 0.4)) { last = null; continue; } posts.push([x, z, Math.atan2(-tz, tx)]);
        if (last) for (const o of [-0.8, 0, 0.8]) { let pr = null; for (let k = 0; k <= 6; k++) { const u = k / 6, X = last[0] + (x - last[0]) * u - tz * o, Z = last[1] + (z - last[1]) * u + tx * o, Y = (o ? 8.33 : 8.8) - Math.sin(u * Math.PI) * 0.75; if (pr) wires.push(...pr, X, Y, Z); pr = [X, Y, Z]; } } last = [x, z]; } }
      if (r[0] > 2 && r[0] < 7 && L > 22) for (let a = Math.min(12, L / 2); a < L - 4; a += 30) for (const sd of r[2] ? (r[0] > 4 && a % 60 < 30 ? [1, -1] : [1]) : [-1, 1]) { // street lamps where the map data has none
        const c2 = cutLine(P, a, a + 1), [p, e] = [c2[0], c2[c2.length - 1]], l = Math.hypot(e[0] - p[0], e[1] - p[1]) || 1, tx = (e[0] - p[0]) / l, tz = (e[1] - p[1]) / l;
        if (r[2] && sd < 0) { const o = -(w / 2 + 0.9), x = p[0] - tz * o, z = p[1] + tx * o; if (free(x, z, 0.4) && !masts.some((q) => Math.hypot(q[0] - x, q[1] - z) < 40)) masts.push([x, z, Math.atan2(tx, tz)]); continue; }
        for (const off of [0.9, 1.8, 3.2, 5.6, 7.4]) { const o = sd * (w / 2 + off), x = p[0] - tz * o, z = p[1] + tx * o; if (!free(x, z, 0.4)) continue; if (!own.some((q) => Math.hypot(q[0] - x, q[1] - z) < 20)) own.push([x, z, Math.atan2(tx * sd, tz * sd)]); break; } }
      if (++nk % 12 === 0) yield;
    }
    road.pack(out, 'road'); yield; mark.pack(out, 'mark', { size: 250, far: q.fine }); yield; kerb.pack(out, 'kerb', { size: 250, far: q.fine * 0.8 }); yield;
    scatter(out, 'post', posts.map(([x, z, a]) => [x, z, -a]), 0, q.poles);
    for (let i = 1; i < masts.length; i++) { const a = masts[i - 1], b = masts[i], l = Math.hypot(a[0] - b[0], a[1] - b[1]); if (l > 30 && l < 75) for (const y of [7.9, 8.6]) for (let k = 0; k < 6; k++) { const at = (u) => [a[0] + (b[0] - a[0]) * u, y - Math.sin(u * Math.PI) * 0.6, a[1] + (b[1] - a[1]) * u]; wires.push(...at(k / 6), ...at((k + 1) / 6)); } } // wires along the median
    if (wires.length) out.push({ kind: 'wire', p: new Float32Array(wires) });
    yield;

    const CH = 500, chunk = (x, z) => { const k = Math.floor(x / CH) + ',' + Math.floor(z / CH); let b = blocks.get(k); if (!b) blocks.set(k, (b = { buf: new Buf(), trees: [] })); return b; };
    let n = 0;
    for (const b of d.b) { if (!skip(b[3][0] / 10, b[3][1] / 10)) building(chunk(b[3][0] / 10, b[3][1] / 10).buf, b, t); if (++n % 60 === 0) yield; }
    const letters = new Buf(); // named buildings: their outlines stand in d.b as kind 9, their looks here
    for (const [i, b] of (d.f || []).entries()) { const [x, z] = b.r[0]; if (!skip(x / 10, z / 10)) famous.building(chunk(x / 10, z / 10).buf, letters, b, i, (w) => record(t, w)); if (i % 12 === 11) yield; }
    for (const s of d.q || []) if (!skip(s.e[0], s.e[1])) famous.sign(chunk(s.e[0], s.e[1]).buf, letters, s.e, s);
    yield; letters.pack(out, 'letters', { size: 250, far: q.poles }); yield;
    for (let i = 0; i < d.t.length; i += 2) { const x = d.t[i] / 10, z = d.t[i + 1] / 10; if (!skip(x, z)) chunk(x, z).trees.push([x, z, i]); }
    for (const b of blocks.values()) {
      b.buf.pack(out, 'walls'); yield;
      if (b.trees.length) { out.push({ kind: 'trees', ...planting.block(b.trees) }); let x = 0, z = 0, m = 0; for (const p of b.trees) { x += p[0]; z += p[1]; } x /= b.trees.length; z /= b.trees.length; for (const p of b.trees) m = Math.max(m, Math.hypot(p[0] - x, p[1] - z)); t.trees.push({ x: x + X, z: z + Z, r: m, pts: new Float32Array(b.trees.flat()), X, Z }); } yield;
    }
    const L = []; for (let i = 0; i < d.l.length; i += 2) { const x = d.l[i] / 10, z = d.l[i + 1] / 10, a = facing(t, x, z); L.push([x, z, a]); }
    const given = L.length; for (const [x, z, a] of own) { let ok = true; for (let i = 0; ok && i < given; i++) if (Math.hypot(L[i][0] - x, L[i][1] - z) < 30) ok = false; if (ok) L.push([x, z, a]); }
    const lamps = L.map(([x, z, a]) => [x + t.X + Math.cos(a) * HEAD[0] + Math.sin(a) * HEAD[2], z + t.Z - Math.sin(a) * HEAD[0] + Math.cos(a) * HEAD[2], HEAD[1]]);
    const pairs = masts.flatMap(([x, z, a]) => [[x, z, a], [x, z, a + Math.PI]]); for (const [x, z] of masts) lamps.push([x + t.X, z + t.Z, HEAD[1]]); // one light for both heads
    scatter(out, 'mast', masts, 0, q.poles); L.push(...pairs); // the lit heads of the masts; their poles come from the mast itself
    scatter(out, 'lamp', L.slice(0, L.length - pairs.length), 0, q.poles); scatter(out, 'bulb', L, 0, q.poles * 2); scatter(out, 'glow', L.filter((_, i) => i < L.length - pairs.length || (i - L.length + pairs.length) % 2), 0.02);
    let green = null;
    if (q.grass) { // where grass may grow: 2.5 m squares
      const n = 600, k = n / TS, hf = n / 2; green = new Uint8Array(n * n);
      for (let part = 0; part < 4; part++) { yield; const px0 = (part & 1) * hf, pz0 = (part >> 1) * hf, c = canvas(hf, (x) => { x.translate(-px0, -pz0); x.fillStyle = '#000'; x.fillRect(0, 0, n, n); const path = (f) => { for (let i = 0; i < f.length; i += 2) x[i ? 'lineTo' : 'moveTo'](f[i] / 10 * k, f[i + 1] / 10 * k); x.closePath(); }; for (const a of d.a) { x.fillStyle = [0, 1, 2, 8].includes(a[0]) ? '#fff' : '#000'; x.beginPath(); a.slice(1).forEach(path); x.fill('evenodd'); } x.fillStyle = '#000'; for (const b of d.b) { x.beginPath(); path(b[3]); x.fill(); } x.strokeStyle = '#000'; x.lineCap = 'round'; for (const { r, P } of R) { x.lineWidth = (r[1] / 10 + (r[0] > 2 ? 5.5 : 2)) * k; x.beginPath(); P.forEach((p, i) => x[i ? 'lineTo' : 'moveTo'](p[0] * k, p[1] * k)); x.stroke(); } });
      const px = c.getContext('2d').getImageData(0, 0, hf, hf).data; for (let j = 0; j < hf; j++) for (let i = 0; i < hf; i++) green[(j + pz0) * n + i + px0] = px[(j * hf + i) * 4] > 200 ? 1 : 0; }
    }
    yield; const clear = (x, z) => { let ok = true; near(t, x + t.X, z + t.Z, (o, dd) => { if (o[7] && dd < o[6] / 2 + 0.5) ok = false; }); const X = x + t.X, Z = z + t.Z; for (const w of t.walls.get(X, Z)) { const dx = w[2] - w[0], dz = w[3] - w[1], u = Math.min(1, Math.max(0, ((X - w[0]) * dx + (Z - w[1]) * dz) / (dx * dx + dz * dz || 1))); if (Math.hypot(X - w[0] - dx * u, Z - w[1] - dz * u) < 0.95) ok = false; } return ok; };
    const signs = corners(R, names, clear); yield;
    const things = new Buf(); furnish({ buf: things, rgb, roads: R, zebras: d.z, trees: d.t, near: free, clear, wall: (a, b, c, e, h) => edge(t, a, b, c, e, h), cut: cutLine, len, X, Z }); things.pack(out, 'street', { size: 250, far: q.poles * 0.8 }); yield;
    return { out, walls: t.walls.data(), roads: t.roads.data(), near: boxed(t.rec), trees: t.trees, lamps, signs, green };
  }
  /** balconies, pipes and signs of one square of walls (tile.near): [what, shop signs], each as in `out` or undefined */
  const wall = createWalls(rgb);
  function dress(near) { const B = new Buf(), S = new Buf(), a = [], b = []; for (const w of unbox(near)) if (B.v < 160000) wall(B, S, w); B.pack(a, 'walls'); S.pack(b, 'signs'); return [a[0], b[0]]; }
  return { build, dress };
}

/** Every buffer in a result, so that it is handed over to the page without copying. */
export const buffers = (r) => { const s = new Set(), walk = (o) => { if (ArrayBuffer.isView(o)) s.add(o.buffer); else if (o && typeof o === 'object') for (const v of Object.values(o)) walk(v); }; walk(r); return [...s]; };
