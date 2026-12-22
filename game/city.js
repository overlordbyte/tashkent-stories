// Tashkent city streamer. Metres, Y up, x = east, z = south, origin = Amir Temur square.
// createCity({THREE, scene, base, quality, renderer, GLTFLoader}) -> see the returned object at the bottom.
import { QUALITY, HOURS, DAWN, DUSK, SURF, patchHaze, createLook } from './look.js';
import { createTrees } from './trees.js';
import { createDetail } from './detail.js';
import { createMilliy, SORI } from './milliy.js';
import { createSigns, corners } from './signs.js';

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
const AREA = [[2, '#6d7a45'], [2, '#5f6d3b'], [2, '#5f8047'], [2, '#978a56'], [1, '#a79e90'], [0, '#6d6a66'], [3, '#2b4a4a'], [1, '#a1988a'], [2, '#7d7a4c'], [3, '#c2ad82']];
const ORDER = [3, 7, 0, 8, 1, 9, 4, 5, 2];
const ROAD = { '-1': '#6f665a', 0: '#a39a8b', 1: '#6b6862', 2: '#64615d', 3: '#5d5b59', 4: '#585756', 5: '#545454', 6: '#505051' };

export { HOURS, QUALITY };

export function createCity({ THREE, scene, base = './', quality = 'medium', renderer = null, GLTFLoader = null }) {
  const q = QUALITY[quality] || QUALITY.medium, radius = q.radius, shadows = q.shadow > 0;
  patchHaze(THREE);
  const col = {};
  const rgb = (h) => (col[h] ||= new THREE.Color(h).toArray().map((v) => Math.round(v * 255))); // linear
  const pick = (a, s) => a[s % a.length];
  const uni = { night: { value: 0 }, time: { value: 0 }, wet: { value: 0 }, sunDir: { value: new THREE.Vector3(0, 1, 0) }, sunCol: { value: new THREE.Color() } };
  const root = new THREE.Group();
  scene.add(root);

  // ---------- textures
  function canvas(n, draw) {
    const c = document.createElement('canvas');
    c.width = c.height = n;
    draw(c.getContext('2d', { willReadFrequently: true }), n);
    return c;
  }
  let sd = 5;
  const rnd = () => ((sd = (sd * 16807) % 2147483647) / 2147483647);

  const noise = new THREE.TextureLoader().load(base + 'tex/noise.jpg');
  noise.wrapS = noise.wrapT = THREE.RepeatWrapping; noise.anisotropy = 8;

  // ---------- materials
  const look = createLook({ THREE, base, q, noise, uni }), bMat = look.walls, flat = look.flat;
  const mGround = flat(0, { vertexColors: false, color: '#96876a' }), mArea = flat(1), mWater = flat(2), mRoad = flat(3), mMark = flat(3.5);
  const mBed = new THREE.MeshBasicMaterial({ colorWrite: false }); // the ground's depth, for contact shadows and to hide the sky behind it
  const mDeck = flat(4, { depthWrite: true, side: THREE.DoubleSide });
  const mDeckLine = flat(5, { depthWrite: true, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -6 }), mKerb = flat(6, { depthWrite: true });
  const mLamp = new THREE.MeshStandardMaterial({ color: '#7b8184', roughness: 0.55, metalness: 0.4 }), mPole = new THREE.MeshStandardMaterial({ color: '#8f8a80', roughness: 0.95 }), mWire = new THREE.LineBasicMaterial({ color: '#1d1d1f' });
  const mBulb = new THREE.MeshBasicMaterial({ color: '#fff' });
  const mGlow = new THREE.MeshBasicMaterial({ color: new THREE.Color(2.3, 1.12, 0.36), transparent: true, depthWrite: false, blending: THREE.AdditiveBlending, opacity: 0,
    map: new THREE.CanvasTexture(canvas(64, (g) => { const r = g.createRadialGradient(32, 32, 0, 32, 32, 32); r.addColorStop(0, '#999'); r.addColorStop(0.4, '#444'); r.addColorStop(1, '#000'); g.fillStyle = r; g.fillRect(0, 0, 64, 64); })) });

  // ---------- geometry buffer
  class Buf {
    constructor() { this.p = []; this.n = []; this.c = []; this.t = []; this.i = []; this.v = 0; }
    add(x, y, z, nx, ny, nz, c, u = 0, w = 0, l = 0) { this.p.push(x, y, z); this.n.push(nx * 127, ny * 127, nz * 127); this.c.push(c[0], c[1], c[2]); this.t.push(u, w, l); return this.v++; }
    tri(a, b, c) { this.i.push(a, b, c); }
    quad(a, b, c, d) { this.i.push(a, b, c, a, c, d); }
    // cut: { t, size, far }: one mesh per square of `size` metres, drawn only within `far` metres of the player
    mesh(mat, parent, map, cut) {
      if (!this.i.length) return null;
      const g = new THREE.BufferGeometry();
      g.setAttribute('position', new THREE.Float32BufferAttribute(this.p, 3));
      g.setAttribute('normal', new THREE.BufferAttribute(new Int8Array(this.n), 3, true));
      g.setAttribute('color', new THREE.BufferAttribute(new Uint8Array(this.c), 3, true));
      if (map) g.setAttribute('uv', new THREE.Float32BufferAttribute(this.t.filter((_, i) => i % 3 < 2), 2)); else g.setAttribute('tuv', new THREE.Float32BufferAttribute(this.t, 3));
      const make = (g) => { const m = new THREE.Mesh(g, mat); m.matrixAutoUpdate = false; m.receiveShadow = true; if (mat.userData.order < 4) m.renderOrder = 10 - mat.userData.order; parent.add(m); m.matrixWorld.copy(parent.matrixWorld); return m; };
      if (!cut) { g.setIndex(this.i); return make(g); }
      const cells = new Map(), I = this.i, P = this.p, G = cut.size;
      for (let k = 0; k < I.length; k += 3) { const a = I[k] * 3, id = Math.floor(P[a] / G) * 1000 + Math.floor(P[a + 2] / G); let c = cells.get(id); if (!c) cells.set(id, (c = [])); c.push(I[k], I[k + 1], I[k + 2]); }
      for (const ix of cells.values()) { // the points are shared, every square has its own index
        const c = new THREE.BufferGeometry(); for (const n in g.attributes) c.setAttribute(n, g.attributes[n]); c.setIndex(ix);
        let x0 = 1e9, x1 = -1e9, z0 = 1e9, z1 = -1e9, y1 = 0; for (const i of ix) { const x = P[i * 3], z = P[i * 3 + 2]; if (x < x0) x0 = x; if (x > x1) x1 = x; if (z < z0) z0 = z; if (z > z1) z1 = z; if (P[i * 3 + 1] > y1) y1 = P[i * 3 + 1]; }
        const o = new THREE.Vector3((x0 + x1) / 2, y1 / 2, (z0 + z1) / 2), rad = Math.hypot(x1 - x0, y1, z1 - z0) / 2; c.boundingSphere = new THREE.Sphere(o, rad); const m = make(c); m.visible = false; cut.t.cells.push({ m, x: o.x + cut.t.X, z: o.z + cut.t.Z, far: cut.far + rad });
      }
      return null;
    }
  }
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

  // ---------- buildings
  function building(buf, b, tile) {
    const [k, hd, s] = b, H = hd / 10, rings = b.slice(3).map(ring);
    if (area2(rings[0]) < 0) rings[0].reverse();
    for (let i = 1; i < rings.length; i++) if (area2(rings[i]) > 0) rings[i].reverse();
    const floors = Math.max(1, Math.round(H / 3.1)), sheds = k === 0 || k === 5;
    const lay = k === 0 ? 1 : k === 1 ? (floors <= 5 ? pick([2, 9, 9, 3, 2], s) : pick([2, 2, 3, 10], s)) : k === 2 ? (floors <= 5 && s % 5 === 0 ? 9 : 3) : k === 3 ? 4 : k === 4 ? (floors > 2 && s % 4 === 0 ? 10 : 5) : k === 5 ? 6 : 7;
    const wall = rgb(pick(lay === 9 ? BRICK : WALLS[k], s)), roof = rgb(pick(ROOFS[k], s >> 1)), roofS = 20 + (sheds ? SURF.roof : SURF.bitumen), cem = rgb('#b5afa3');
    const ground = floors < 2 ? 0 : k === 1 || k === 2 ? (s % 6 === 0 ? 8 : 11) : k === 3 || (k === 4 && s % 3 !== 0) ? 8 : 0;
    for (const r of rings) for (let i = 0; i < r.length; i++) {
      const p = r[i], q = r[(i + 1) % r.length], dx = q[0] - p[0], dz = q[1] - p[1], L = Math.hypot(dx, dz);
      if (L < 0.05) continue;
      const nx = dz / L, nz = -dx / L, bays = Math.round(L / 3.2), l = bays && H > 2.8 ? lay : 0, gr = l && ground ? ground : 0, fh = H / floors, par = H > 6 && !(k === 0 && rings[0].length === 4 && H < 9) && k !== 7 && k !== 8 ? 0.75 : 0;
      const u0 = ((s * 3 + i * 5) % 32), u1 = u0 + Math.max(bays, 1) / 4;
      const strip = (y0, y1, v0, v1, ly, col, f = 1) => { const a = buf.add(p[0], y0, p[1], nx * f, 0, nz * f, col, u0, v0, ly), bb = buf.add(q[0], y0, q[1], nx * f, 0, nz * f, col, u1, v0, ly), c = buf.add(q[0], y1, q[1], nx * f, 0, nz * f, col, u1, v1, ly), d = buf.add(p[0], y1, p[1], nx * f, 0, nz * f, col, u0, v1, ly); f > 0 ? buf.i.push(a, d, c, a, c, bb) : buf.i.push(a, c, d, a, bb, c); };
      if (gr) { const row = (s >> 2) % 4; strip(0, fh, row / 4, (row + 1) / 4, gr, gr === 8 ? cem : wall); strip(fh, H, 0.25, floors / 4, l, wall); } else strip(0, H, 0, floors / 4, l, wall);
      if (par) { strip(H, H + par, 0, 0, 24, cem); strip(H, H + par, 0, 0, 24, cem, -1); }
      if (l && i < 60) detail.record(tile, { x: p[0], z: p[1], tx: dx / L, tz: dz / L, nx, nz, L, H, s, lay: l, floors, bays, ground: gr });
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
  const G1 = 30, G2 = 60;
  const put = (map, G, x0, z0, x1, z1, pad, rec) => {
    for (let i = Math.floor((Math.min(x0, x1) - pad) / G); i <= Math.floor((Math.max(x0, x1) + pad) / G); i++)
      for (let j = Math.floor((Math.min(z0, z1) - pad) / G); j <= Math.floor((Math.max(z0, z1) + pad) / G); j++) { const k = i * 100003 + j; let a = map.get(k); if (!a) map.set(k, (a = [])); a.push(rec); }
  };
  const edge = (t, ax, az, bx, bz, H) => { ax += t.X; bx += t.X; az += t.Z; bz += t.Z; put(t.walls, G1, ax, az, bx, bz, 3, [ax, az, bx, bz, H]); };

  // ---------- roads
  function ribbon(buf, P, off, w, c, y = 0, sf = 0, lanes = 0) { // P: [x, z, h]; off: lateral offset
    const n = P.length; let pa = -1, pb = -1;
    for (let i = 0; i < n; i++) {
      const a = P[Math.max(i - 1, 0)], b = P[Math.min(i + 1, n - 1)], p = P[i];
      let ax = p[0] - a[0], az = p[1] - a[1], bx = b[0] - p[0], bz = b[1] - p[1]; const la = Math.hypot(ax, az), lb = Math.hypot(bx, bz);
      if (la > 0) { ax /= la; az /= la; } if (lb > 0) { bx /= lb; bz /= lb; }
      if (!la) { ax = bx; az = bz; } if (!lb) { bx = ax; bz = az; }
      let tx = ax + bx, tz = az + bz; const lt = Math.hypot(tx, tz) || 1; tx /= lt; tz /= lt;
      const m = 1 / Math.max(0.5, tx * ax + tz * az), nx = -tz * m, nz = tx * m, h = Math.abs(p[2]) + y;
      const l = buf.add(p[0] + nx * (off - w / 2), h, p[1] + nz * (off - w / 2), 0, 1, 0, c, 0, lanes, sf), r = buf.add(p[0] + nx * (off + w / 2), h, p[1] + nz * (off + w / 2), 0, 1, 0, c, 1, lanes, sf);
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
    if (rank >= 5) { solid(-w / 2 + 0.4); solid(w / 2 - 0.4); }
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

  // ---------- trees and lamps
  const trees = createTrees({ THREE, q, look, uni, renderer }), detail = createDetail({ THREE, Buf, look, q, rgb });
  scene.add(trees.group); if (detail.grass) scene.add(detail.grass);
  const merge = (list) => { const P = [], N = []; for (const g0 of list) { const g = g0.index ? g0.toNonIndexed() : g0; P.push(...g.attributes.position.array); N.push(...g.attributes.normal.array); } const o = new THREE.BufferGeometry(); o.setAttribute('position', new THREE.Float32BufferAttribute(P, 3)); o.setAttribute('normal', new THREE.Float32BufferAttribute(N, 3)); return o; };
  const arm = (x0, y0, x1, y1, r) => { const L = Math.hypot(x1 - x0, y1 - y0); return new THREE.CylinderGeometry(r, r, L, 6, 1, true).translate(0, L / 2, 0).rotateZ(-Math.atan2(x1 - x0, y1 - y0)).translate(x0, y0, 0); };
  const poleGeo = merge([new THREE.CylinderGeometry(0.17, 0.2, 0.9, 8).translate(0, 0.45, 0), new THREE.CylinderGeometry(0.065, 0.12, 8, 8, 1, true).translate(0, 4.6, 0), arm(0, 8.5, 0.5, 9.1, 0.05), arm(0.5, 9.1, 1.4, 9.35, 0.045), arm(1.4, 9.35, 2.1, 9.35, 0.045), new THREE.BoxGeometry(0.75, 0.12, 0.3).translate(2.3, 9.36, 0)]), bulbGeo = new THREE.BoxGeometry(0.6, 0.03, 0.22).translate(2.3, 9.285, 0);
  const postGeo = merge([new THREE.CylinderGeometry(0.1, 0.17, 8.6, 7).translate(0, 4.3, 0), new THREE.BoxGeometry(0.09, 0.11, 1.8).translate(0, 8.1, 0), ...[-0.8, 0, 0.8].map((z) => new THREE.CylinderGeometry(0.04, 0.05, 0.18, 6).translate(0, z ? 8.24 : 8.7, z))]);
  const glowGeo = new THREE.PlaneGeometry(28, 28).rotateX(-Math.PI / 2).translate(4, 0, 0);
  const M = new THREE.Matrix4(), Q = new THREE.Quaternion(), UP = new THREE.Vector3(0, 1, 0), S = new THREE.Vector3(), T = new THREE.Vector3(), C = new THREE.Color();
  function instances(geo, mat, pts, grp, fn) {
    if (!pts.length) return null;
    const m = new THREE.InstancedMesh(geo, mat, pts.length);
    pts.forEach((p, i) => fn(m, i, p)); m.computeBoundingSphere(); m.matrixAutoUpdate = false; grp.add(m); m.matrixWorld.copy(grp.matrixWorld); return m;
  }
  // the same in squares of 250 m, each drawn only within `far` metres
  function scatter(t, geo, mat, pts, far, fn) {
    const by = new Map(); for (const p of pts) { const k = Math.floor(p[0] / 250) * 1000 + Math.floor(p[1] / 250); if (!by.has(k)) by.set(k, []); by.get(k).push(p); }
    return [...by.values()].map((l) => { const m = instances(geo, mat, l, t.group, fn), b = m.boundingSphere; m.visible = false; t.cells.push({ m, x: b.center.x + t.X, z: b.center.z + t.Z, far: far + b.radius }); return m; });
  }

  // Choyxonas (choyxona.json): { x, z, heading, name }, see milliy.js for the axes
  let tea = []; const milliy = createMilliy({ THREE, look, q }); scene.add(milliy.group);
  const signs = createSigns({ THREE, q }); scene.add(signs.group);
  function teaWalls(t) { for (const s of tea) if (Math.floor(s.x / TS) === t.i && Math.floor(s.z / TS) === t.j) { const c = Math.cos(s.heading), n = Math.sin(s.heading), at = (x, z) => [s.x + x * c + z * n - t.X, s.z - x * n + z * c - t.Z]; for (const [x, z, a, b, h] of [[0, 0, SORI.half, SORI.half, SORI.top], [0, 0, ...SORI.table], ...milliy.solids]) { const p = [at(x - a, z - b), at(x + a, z - b), at(x + a, z + b), at(x - a, z + b)]; p.forEach((e, i) => { const f = p[(i + 1) % 4]; edge(t, e[0], e[1], f[0], f[1], h); }); } } }
  const teaFloor = (x, z) => { for (const s of tea) { const dx = x - s.x, dz = z - s.z; if (dx * dx + dz * dz > 40) continue; const c = Math.cos(s.heading), n = Math.sin(s.heading), X = dx * c - dz * n, Z = dx * n + dz * c; if (Math.abs(Z) < SORI.half && Math.abs(X) < SORI.half || Math.abs(Z - 0.2) < SORI.half && Math.abs(X - 3.7) < SORI.half) return SORI.top; } return 0; };
  const facing = (t, x, z) => { let b = 1e9, a = 0; const k = Math.floor((x + t.X) / G2) * 100003 + Math.floor((z + t.Z) / G2); for (const r of t.roads.get(k) || []) { const dx = r[3] - r[0], dz = r[4] - r[1], qq = dx * dx + dz * dz || 1, u = Math.min(1, Math.max(0, ((x + t.X - r[0]) * dx + (z + t.Z - r[1]) * dz) / qq)), X = r[0] + dx * u - x - t.X, Z = r[1] + dz * u - z - t.Z, d = X * X + Z * Z; if (d < b && r[7] > 0) { b = d; a = Math.atan2(-Z, X); } } return a; };
  let version = 0;
  const green = (x, z) => { const t = tiles.get(Math.floor(x / TS) + '_' + Math.floor(z / TS)); if (!t?.green) return false; const k = 600 / TS; return t.green[Math.floor((z - t.Z) * k) * 600 + Math.floor((x - t.X) * k)] === 1; };

  // ---------- tile build, split in steps so that frames stay smooth
  function* build(t, d) {
    const g = t.group, blocks = new Map();
    const areas = new Buf(), water = new Buf(), road = new Buf(), deck = new Buf(), dl = new Buf(), mark = new Buf();
    const skip = (x, z) => models.some((m) => m.clear && Math.hypot(m.x - t.X - x, m.z - t.Z - z) < m.clear);
    d.a.sort((a, b) => ORDER.indexOf(a[0]) - ORDER.indexOf(b[0]));
    for (const a of d.a) cap(a[0] === 6 ? water : areas, a.slice(1).map(ring), 0, rgb(AREA[a[0]][1]), AREA[a[0]][0]);
    areas.mesh(mArea, g); water.mesh(mWater, g); yield;
    let turn = 0; const R = d.r.map((r) => { const P = []; for (let i = 0; i < r[5].length; i += 3) P.push([r[5][i] / 10, r[5][i + 1] / 10, r[5][i + 2] / 10]); return { r, P, up: P.some((p) => p[2]) }; }).sort((a, b) => a.r[0] - b.r[0]);
    const walk = rgb('#a89f91'), ditch = rgb('#544c40');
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
      if (r[0] > 0 || r[0] < 0) for (let i = 1; i < P.length; i++) { const p = P[i - 1], q = P[i], rec = [p[0] + t.X, p[1] + t.Z, Math.abs(p[2]), q[0] + t.X, q[1] + t.Z, Math.abs(q[2]), w, r[0], r[4], r[2]]; put(t.roads, G2, rec[0], rec[1], rec[3], rec[4], w / 2 + 12, rec); }
    }
    yield;
    for (const { r, P, up } of R) { marks(up ? dl : mark, P, r, up ? 0.02 : 0); if (++turn % 80 === 0) yield; }
    const white = rgb('#d6d3ca');
    for (const [x, z, ang, wd] of d.z) { const ca = Math.cos(ang), sa = Math.sin(ang), w = wd / 10; for (let o = -w / 2 + 0.5; o < w / 2 - 0.2; o += 1) { const X = x / 10 - sa * o, Z = z / 10 + ca * o; ribbon(mark, [[X - ca * 1.7, Z - sa * 1.7, 0], [X + ca * 1.7, Z + sa * 1.7, 0]], 0, 0.5, white); } }
    { const m = deck.mesh(mDeck, g); if (m) m.castShadow = shadows; } dl.mesh(mDeckLine, g); yield;

    // kerbs, irrigation ditches (ariq), street poles with wires: broken off where another road crosses
    t.done = true; const kerb = new Buf(), kc = rgb('#b9b4a9'), posts = [], wires = [], own = [], free = (x, z, m) => { let ok = true; near(x + t.X, z + t.Z, (o, dd) => { if (o[7] > 0 && dd < o[6] / 2 + m) ok = false; }); return ok; };
    let nk = 0;
    for (const { r, P, up } of R) {
      if (up || r[0] < 2) continue; const w = r[1] / 10, L = len(P), st = Math.max(2, L / Math.ceil(L / 5)); if (L < 8) continue;
      for (const sd of [-1, 1]) {
        let run = []; const flush = () => { if (run.length > 1) { const o = sd * (w / 2 + 0.13); ribbon(kerb, run.map((p) => [p[0], p[1], 0.14]), o, 0.18, kc, 0, 4); for (const [a, dir] of [[o - 0.09, -1], [o + 0.09, 1]]) for (let i = 1; i < run.length; i++) { const p = run[i - 1], e = run[i], nx = (-p[3] * dir), nz = p[2] * dir, X = -p[3] * a, Z = p[2] * a, X2 = -e[3] * a, Z2 = e[2] * a, A = kerb.add(p[0] + X, 0, p[1] + Z, nx, 0, nz, kc, 0, 0, 4), B2 = kerb.add(e[0] + X2, 0, e[1] + Z2, nx, 0, nz, kc, 0, 0, 4), C2 = kerb.add(e[0] + X2, 0.14, e[1] + Z2, nx, 0, nz, kc, 0, 0, 4), D2 = kerb.add(p[0] + X, 0.14, p[1] + Z, nx, 0, nz, kc, 0, 0, 4); dir > 0 ? kerb.i.push(A, C2, D2, A, B2, C2) : kerb.i.push(A, D2, C2, A, C2, B2); } if (r[0] > 2 && r[0] < 6) { ribbon(mark, run, sd * (w / 2 + 0.95), 0.75, kc, 0, 4); ribbon(mark, run, sd * (w / 2 + 0.95), 0.45, ditch, 0, 3); } } run = []; };
        for (let a = 0; a <= L + 0.01; a += st) { const c2 = cutLine(P, Math.max(0, Math.min(a, L - 0.6)), Math.min(L, a + 0.6)); if (c2.length < 2) { flush(); continue; } const [p, e] = [c2[0], c2[c2.length - 1]], l = Math.hypot(e[0] - p[0], e[1] - p[1]) || 1, tx = (e[0] - p[0]) / l, tz = (e[1] - p[1]) / l, o = sd * (w / 2 + 0.3), pt = a > L - 0.6 ? e : p; if (free(pt[0] - tz * o, pt[1] + tx * o, 0.05)) run.push([pt[0], pt[1], tx, tz]); else flush(); }
        flush();
      }
      if (r[0] < 3 && L > 70) { let last = null; for (let a = 12; a < L - 6; a += 36) { const c2 = cutLine(P, a, a + 1), [p, e] = [c2[0], c2[c2.length - 1]], l = Math.hypot(e[0] - p[0], e[1] - p[1]) || 1, tx = (e[0] - p[0]) / l, tz = (e[1] - p[1]) / l, x = p[0] - tz * (w / 2 + 0.75), z = p[1] + tx * (w / 2 + 0.75); if (!free(x, z, 0.4)) { last = null; continue; } posts.push([x, z, Math.atan2(-tz, tx)]);
        if (last) for (const o of [-0.8, 0, 0.8]) { let pr = null; for (let k = 0; k <= 6; k++) { const u = k / 6, X = last[0] + (x - last[0]) * u - tz * o, Z = last[1] + (z - last[1]) * u + tx * o, Y = (o ? 8.33 : 8.8) - Math.sin(u * Math.PI) * 0.75; if (pr) wires.push(...pr, X, Y, Z); pr = [X, Y, Z]; } } last = [x, z]; } }
      if (r[0] > 2 && r[0] < 7 && L > 22) for (let a = Math.min(12, L / 2); a < L - 4; a += 30) for (const sd of r[2] ? [1] : [-1, 1]) { // street lamps where the map data has none
        const c2 = cutLine(P, a, a + 1), [p, e] = [c2[0], c2[c2.length - 1]], l = Math.hypot(e[0] - p[0], e[1] - p[1]) || 1, tx = (e[0] - p[0]) / l, tz = (e[1] - p[1]) / l;
        for (const off of [0.9, 1.8, 3.2, 5.6, 7.4]) { const o = sd * (w / 2 + off), x = p[0] - tz * o, z = p[1] + tx * o; if (!free(x, z, 0.4)) continue; if (!own.some((q) => Math.hypot(q[0] - x, q[1] - z) < 20)) own.push([x, z, Math.atan2(tx * sd, tz * sd)]); break; } }
      if (++nk % 12 === 0) { t.done = false; yield; t.done = true; }
    }
    t.done = false; road.mesh(mRoad, g); yield; mark.mesh(mMark, g, false, { t, size: 250, far: q.fine }); yield; kerb.mesh(mKerb, g, false, { t, size: 250, far: q.fine * 0.8 }); yield;
    for (const m of scatter(t, postGeo, mPole, posts, q.poles, (o, i, [x, z, a]) => o.setMatrixAt(i, M.compose(T.set(x, 0, z), Q.setFromAxisAngle(UP, -a), S.setScalar(1))))) m.castShadow = shadows;
    if (wires.length) { const w = new THREE.BufferGeometry(); w.setAttribute('position', new THREE.Float32BufferAttribute(wires, 3)); const m = new THREE.LineSegments(w, mWire); m.matrixAutoUpdate = false; g.add(m); }
    yield;

    const CH = 500, chunk = (x, z) => { const k = Math.floor(x / CH) + ',' + Math.floor(z / CH); let b = blocks.get(k); if (!b) blocks.set(k, (b = { buf: new Buf(), trees: [] })); return b; };
    let n = 0;
    for (const b of d.b) { if (!skip(b[3][0] / 10, b[3][1] / 10)) building(chunk(b[3][0] / 10, b[3][1] / 10).buf, b, t); if (++n % 60 === 0) yield; }
    for (let i = 0; i < d.t.length; i += 2) { const x = d.t[i] / 10, z = d.t[i + 1] / 10; if (!skip(x, z)) chunk(x, z).trees.push([x, z, i]); }
    for (const b of blocks.values()) {
      const m = b.buf.mesh(bMat, g); if (m) m.castShadow = shadows; yield;
      if (b.trees.length) { trees.block(b.trees, g); let x = 0, z = 0, m = 0; for (const p of b.trees) { x += p[0]; z += p[1]; } x /= b.trees.length; z /= b.trees.length; for (const p of b.trees) m = Math.max(m, Math.hypot(p[0] - x, p[1] - z)); t.trees.push({ x: x + t.X, z: z + t.Z, r: m, pts: b.trees, X: t.X, Z: t.Z }); } yield;
    }
    const L = []; for (let i = 0; i < d.l.length; i += 2) { const x = d.l[i] / 10, z = d.l[i + 1] / 10, a = facing(t, x, z); L.push([x, z, a]); }
    const given = L.length; for (const [x, z, a] of own) { let ok = true; for (let i = 0; ok && i < given; i++) if (Math.hypot(L[i][0] - x, L[i][1] - z) < 30) ok = false; if (ok) L.push([x, z, a]); }
    const at = (y) => (o, i, [x, z, s]) => o.setMatrixAt(i, M.compose(T.set(x, y, z), Q.setFromAxisAngle(UP, s), S.setScalar(1)));
    t.lamps = L.map(([x, z, a]) => [x + t.X + Math.cos(a) * HEAD[0] + Math.sin(a) * HEAD[2], z + t.Z - Math.sin(a) * HEAD[0] + Math.cos(a) * HEAD[2], HEAD[1]]);
    for (const m of scatter(t, poleGeo, mLamp, L, q.poles, at(0))) m.castShadow = shadows; scatter(t, bulbGeo, mBulb, L, q.poles * 2, at(0));
    const gl = instances(glowGeo, mGlow, L, g, at(0.02)); if (gl) { gl.renderOrder = -5; gl.visible = uni.night.value > 0.2; t.glow = gl; }
    if (q.grass) { // where grass may grow: 2.5 m squares
      const n = 600, k = n / TS, hf = n / 2; t.green = new Uint8Array(n * n);
      for (let part = 0; part < 4; part++) { yield; const px0 = (part & 1) * hf, pz0 = (part >> 1) * hf, c = canvas(hf, (x) => { x.translate(-px0, -pz0); x.fillStyle = '#000'; x.fillRect(0, 0, n, n); const path = (f) => { for (let i = 0; i < f.length; i += 2) x[i ? 'lineTo' : 'moveTo'](f[i] / 10 * k, f[i + 1] / 10 * k); x.closePath(); }; for (const a of d.a) { x.fillStyle = [0, 1, 2, 8].includes(a[0]) ? '#fff' : '#000'; x.beginPath(); a.slice(1).forEach(path); x.fill('evenodd'); } x.fillStyle = '#000'; for (const b of d.b) { x.beginPath(); path(b[3]); x.fill(); } x.strokeStyle = '#000'; x.lineCap = 'round'; for (const { r, P } of R) { x.lineWidth = (r[1] / 10 + (r[0] > 2 ? 5.5 : 2)) * k; x.beginPath(); P.forEach((p, i) => x[i ? 'lineTo' : 'moveTo'](p[0] * k, p[1] * k)); x.stroke(); } });
      const px = c.getContext('2d').getImageData(0, 0, hf, hf).data; for (let j = 0; j < hf; j++) for (let i = 0; i < hf; i++) t.green[(j + pz0) * n + i + px0] = px[(j * hf + i) * 4] > 200 ? 1 : 0; }
    }
    yield; t.done = true; const clear = (x, z) => { let ok = true; near(x + t.X, z + t.Z, (o, dd) => { if (o[7] && dd < o[6] / 2 + 0.5) ok = false; }); const X = x + t.X, Z = z + t.Z; for (const w of t.walls.get(Math.floor(X / G1) * 100003 + Math.floor(Z / G1)) || []) { const dx = w[2] - w[0], dz = w[3] - w[1], u = Math.min(1, Math.max(0, ((X - w[0]) * dx + (Z - w[1]) * dz) / (dx * dx + dz * dz || 1))); if (Math.hypot(X - w[0] - dx * u, Z - w[1] - dz * u) < 0.95) ok = false; } return ok; };
    t.signs = corners(R, meta.names, clear); t.done = false; yield;
    teaWalls(t); root.add(g); t.done = true; version++;
  }

  // ---------- streaming
  const tiles = new Map(), queue = []; let meta, have, TS = 1500, models = [], px0 = 0, pz0 = 0;
  const dist = (i, j, x, z) => Math.hypot(Math.max(i * TS - x, 0, x - (i + 1) * TS), Math.max(j * TS - z, 0, z - (j + 1) * TS));
  // One file per tile, or (meta.pack = n) one file per n x n tiles with a tile on each line, parsed only when needed.
  const packs = new Map();
  async function tileData(i, j, k) {
    const ok = (r) => { if (!r.ok) throw r.status; return r; };
    if (!meta.pack) return ok(await fetch(`${base}tiles/${k}.json`)).json();
    const p = Math.floor(i / meta.pack) + '_' + Math.floor(j / meta.pack);
    let q = packs.get(p); packs.delete(p);
    if (!q) { q = fetch(`${base}packs/${p}.json`).then((r) => ok(r).text()).then((t) => t.split('\n')); q.catch(() => packs.delete(p)); }
    packs.set(p, q); if (packs.size > 6) packs.delete(packs.keys().next().value);
    const line = (await q).find((l) => l.startsWith(`["${k}"`)); return JSON.parse(line.replace(/,$/, ''))[1];
  }
  function want(i, j) {
    const k = i + '_' + j; if (tiles.has(k) || !have.has(k)) return;
    const t = { i, j, X: i * TS, Z: j * TS, group: new THREE.Group(), walls: new Map(), roads: new Map(), trees: [], cells: [], near: new Map(), done: false, dead: false };
    t.group.position.set(t.X, 0, t.Z); t.group.updateMatrixWorld(true); tiles.set(k, t);
    const go = (n) => tileData(i, j, k).then((d) => { if (!t.dead) { t.gen = build(t, d); queue.push(t); } }).catch(() => { if (n) setTimeout(() => go(n - 1), 1500); else tiles.delete(k); });
    go(3);
  }
  function drop(k, t) { t.dead = true; tiles.delete(k); root.remove(t.group); t.group.traverse((o) => { if (o.isInstancedMesh) { o.dispose(); if (o.userData.own) o.geometry.dispose(); } else if (o.geometry) o.geometry.dispose(); }); version++; }
  const dirV = new THREE.Vector3(); let blocks = [], beat = 0, eased = 1, blockV = -1, grassV = -1;
  function update(x, z, budget = 5, camera = null) {
    if (!meta) return; px0 = x; pz0 = z;
    const r = Math.ceil(radius / TS), ci = Math.floor(x / TS), cj = Math.floor(z / TS);
    for (let i = ci - r; i <= ci + r; i++) for (let j = cj - r; j <= cj + r; j++) if (dist(i, j, x, z) < radius) want(i, j);
    for (const [k, t] of tiles) if (dist(t.i, t.j, x, z) > radius + 500) drop(k, t);
    queue.sort((a, b) => dist(a.i, a.j, x, z) - dist(b.i, b.j, x, z));
    const t0 = performance.now();
    while (queue.length && performance.now() - t0 < budget) { const t = queue[0]; if (t.dead || t.gen.next().done) { t.gen = null; queue.shift(); } }
    if (blockV !== version) { blockV = version; blocks = [...tiles.values()].flatMap((t) => (t.done ? t.trees : [])); }
    lampLight(x, z); const ex = camera ? camera.position.x : x, ez = camera ? camera.position.z : z; if (++beat % 6 === 0 || budget > 5) for (const t of tiles.values()) for (const c of t.cells) c.m.visible = (c.x - ex) ** 2 + (c.z - ez) ** 2 < c.far * c.far * eased;
    trees.update(ex, ez, blocks, version, false, camera); detail.mow(ex, ez, green, grassV !== version); grassV = version; if (budget > 5 || !queue.length) detail.update(x, z, tiles.values()); milliy.update(ex, ez, tea, uni.night.value); signs.update(ex, ez, tiles.values(), uni.night.value);
    ground.position.set(x, 0, z); bed.position.set(x, -0.04, z); sky.position.set(x, 0, z);
    uni.time.value = performance.now() / 1000;
    if (camera) camera.getWorldDirection(dirV); else dirV.set(0, 0, 0); dirV.y = 0; if (dirV.lengthSq() > 1e-4) dirV.normalize();
    const cx = x + dirV.x * q.reach * 0.62, cz = z + dirV.z * q.reach * 0.62, dx = cx - sunT.x, dz = cz - sunT.z; if (dx * dx + dz * dz > 36) { sunT.set(cx, 0, cz); placeSun(); }
    const dt = Math.min(0.8, Math.hypot(x - TV[0], z - TV[1]) / 9000);
    tvMat.emissive.copy(scene.fog.color).multiplyScalar(dt); tvMat.color.setScalar(1 - dt);
    haze.color.value.copy(scene.fog.color);
    for (const m of models) if (GLTFLoader && !m.state && (m.landmark || Math.hypot(m.x - x, m.z - z) < radius)) {
      m.state = 1; new GLTFLoader().load(base + m.url, (f) => { const o = f.scene; o.position.set(m.x, m.y || 0, m.z); o.rotation.y = ((m.rot || 0) * Math.PI) / 180; o.scale.setScalar(m.scale || 1); o.traverse((q) => { if (!q.isMesh) return; q.castShadow = q.receiveShadow = shadows; if (m.landmark) { q.castShadow = false; q.frustumCulled = false; hazy(q.material); } }); root.add(o); m.object = o; if (m.id === 'teleminora') tvMesh.visible = false; }, undefined, () => console.warn('model did not load', m.url));
    }
  }

  // ---------- sky, sun, horizon
  const ground = new THREE.Mesh(new THREE.PlaneGeometry(9000, 9000).rotateX(-Math.PI / 2), mGround); ground.renderOrder = 10; ground.receiveShadow = true; ground.frustumCulled = false; scene.add(ground);
  const bed = new THREE.Mesh(ground.geometry, mBed); bed.renderOrder = 11; bed.frustumCulled = false; scene.add(bed);
  scene.fog = new THREE.Fog('#fff', radius * 0.3, radius * 0.99);
  const { sky, skyU } = look; scene.add(sky);
  const hemi = new THREE.HemisphereLight(), sun = new THREE.DirectionalLight(), sunT = new THREE.Vector3(1e9, 0, 0), sunD = new THREE.Vector3();
  scene.add(hemi, sun, sun.target);
  // Real light of the few closest street lamps. Their number never changes, only the place, so no shader is rebuilt.
  const bulbs = Array.from({ length: q.lamps }, () => new THREE.PointLight('#ffbf78', 0, 34, 1.6)); if (bulbs.length) scene.add(...bulbs);
  const HEAD = (() => { bulbGeo.computeBoundingBox(); const c = bulbGeo.boundingBox.getCenter(new THREE.Vector3()); return [c.x, c.y - 0.3, c.z]; })();
  function lampLight(x, z) {
    if (!bulbs.length) return; const on = uni.night.value > 0.2 ? 1 : 0, c = [];
    if (on) { for (const t of tiles.values()) if (t.lamps && x > t.X - 60 && x < t.X + TS + 60 && z > t.Z - 60 && z < t.Z + TS + 60) for (const l of t.lamps) { const d = (l[0] - x) ** 2 + (l[1] - z) ** 2; if (d < 4900) c.push([Math.sqrt(d), ...l, 90]); }
      for (const s of tea) { const d = Math.hypot(s.x - x, s.z - z); if (d < 70) c.push([d * 0.7, s.x + 1.85 * Math.cos(s.heading), s.z - 1.85 * Math.sin(s.heading), 2.55, 14]); } c.sort((a, b) => a[0] - b[0]); }
    const far = c[bulbs.length] ? c[bulbs.length][0] : 70; bulbs.forEach((b, i) => { const l = c[i]; if (!l) return void (b.intensity = 0); b.position.set(l[1], l[3], l[2]); b.intensity = l[4] * uni.night.value * Math.min(1, (1 - l[0] / far) * 4); }); // fades out before another lamp takes its place
  }
  if (shadows) { sun.castShadow = true; sun.shadow.mapSize.set(q.shadow, q.shadow); Object.assign(sun.shadow.camera, { left: -q.reach, right: q.reach, top: q.reach, bottom: -q.reach, near: 150, far: 850 }); sun.shadow.bias = -0.00012; sun.shadow.normalBias = 0.02 + (q.reach * 2) / q.shadow * 1.1; sun.shadow.radius = 2; }
  const placeSun = () => { // move in whole shadow pixels, or edges would crawl
    const px = (q.reach * 2) / Math.max(1, q.shadow), r = T.set(0, 1, 0).cross(sunD).normalize(), a = Math.round((sunT.x * r.x + sunT.z * r.z) / px) * px, u = S.copy(sunD).cross(r), b = Math.round((sunT.x * u.x + sunT.z * u.z) / px) * px;
    sun.target.position.copy(r).multiplyScalar(a).addScaledVector(u, b).addScaledVector(sunD, sunT.dot(sunD)); /* the last term keeps the light at the player's distance; without it there were no shadows away from the city centre */ sun.position.copy(sun.target.position).addScaledVector(sunD, 500); };
  let envRT = null, pm = null, envS = null;
  function light() { // what the sky throws on everything, and what glass and paint reflect
    if (!renderer) return; if (!pm) { pm = new THREE.PMREMGenerator(renderer); envS = new THREE.Scene(); envS.add(sky.clone()); } const e = renderer.toneMappingExposure; skyU.env.value = 1; envRT = pm.fromScene(envS, 0, 1, 5000, envRT ? { renderTarget: envRT } : {}); skyU.env.value = 0; renderer.toneMappingExposure = e; scene.environment = envRT.texture; }
  // The clock. setClock(hour, rain 0..1, wet 0..1) may be called every second: colours follow at once, reflections a little later.
  const CA = new THREE.Color(), CB = new THREE.Color(), GREY = new THREE.Color(), hourMix = (h, k, out) => { let i = 0; while (i < HOURS.length - 2 && HOURS[i + 1][0] <= h) i++; const [h0, a] = HOURS[i], [h1, b] = HOURS[i + 1], u = Math.min(1, Math.max(0, (h - h0) / (h1 - h0))); return out ? out.set(a[k]).lerp(CB.set(b[k]), u) : a[k] + (b[k] - a[k]) * u; };
  let envH = -99, envRain = -1, hour = 12;
  function setClock(h, rain = 0, wet = 0, force = false) {
    h = hour = ((h % 24) + 24) % 24; const night = hourMix(h, 'night'), gloom = rain * 0.75, u = (h - DAWN) / (DUSK - DAWN), day = u > 0 && u < 1; uni.night.value = Math.min(1, night + rain * 0.12); uni.wet.value = wet;
    if (day) sunD.set(Math.cos(Math.PI * u), Math.max(0.035, Math.sin(Math.PI * u) * 1.05), 0.2 + 0.34 * Math.sin(Math.PI * u)); else sunD.set(0.4, 0.7, -0.5); sunD.normalize(); uni.sunDir.value.copy(sunD);
    const I = hourMix(h, 'sunI') * (1 - gloom), low = hourMix(h, 'low', skyU.low.value), top = hourMix(h, 'top', skyU.top.value); GREY.setScalar(0.30 * (1 - night) + 0.03); top.lerp(GREY, gloom); GREY.setRGB(0.42, 0.45, 0.5).multiplyScalar(1 - night * 0.88); low.lerp(GREY, gloom);
    hourMix(h, 'sun', CA); sun.color.copy(CA); sun.intensity = I; uni.sunCol.value.copy(CA).multiplyScalar(I); skyU.cloud.value = hourMix(h, 'cloud') + rain * 0.42;
    scene.fog.color.copy(low); scene.fog.near = radius * (0.3 - rain * 0.2); scene.fog.far = radius * (0.99 - rain * 0.28); hemi.color.copy(low); hemi.groundColor.set('#6b5a44'); hemi.intensity = hourMix(h, 'fill') * (1 + rain * 0.35); scene.environmentIntensity = hourMix(h, 'env'); if (renderer) renderer.toneMappingExposure = hourMix(h, 'exp');
    const lit = Math.min(1, Math.max(0, (night - 0.2) / 0.35)); mBulb.color.set('#d9dde0').lerp(CB.set('#ffd9a0'), lit).multiplyScalar(1 + lit * 5); mGlow.opacity = lit * 0.8; for (const q of tiles.values()) if (q.glow) q.glow.visible = lit > 0;
    if (force || Math.abs(h - envH) > 0.075 || Math.abs(rain - envRain) > 0.12) { envH = h; envRain = rain; light(); } placeSun();
  }
  const setTime = (name) => setClock({ day: 13, evening: 17.9, night: 22 }[name], 0, uni.wet.value, true);

  // Landmarks ignore the fog limit and fade slowly with distance instead.
  const haze = { color: { value: new THREE.Color() }, night: uni.night };
  function hazy(m) {
    m.fog = false;
    m.onBeforeCompile = (s) => {
      s.uniforms.hazeC = haze.color; s.uniforms.night = haze.night;
      s.vertexShader = s.vertexShader.replace('#include <common>', '#include <common>\nvarying float vHz;').replace('#include <project_vertex>', '#include <project_vertex>\nvHz = length(mvPosition.xyz);');
      s.fragmentShader = s.fragmentShader.replace('#include <common>', '#include <common>\nuniform vec3 hazeC; uniform float night; varying float vHz;').replace('#include <emissivemap_fragment>', '#include <emissivemap_fragment>\ntotalEmissiveRadiance += diffuseColor.rgb * night * .55;').replace('#include <opaque_fragment>', '#include <opaque_fragment>\ngl_FragColor.rgb = mix(gl_FragColor.rgb, hazeC, min(.82, vHz / 8000.));');
    };
    m.needsUpdate = true;
  }

  // ---------- TV tower stand-in (375 m), shown until its model arrives
  let tvMesh;
  const TV = [], tvMat = new THREE.MeshStandardMaterial({ vertexColors: true, fog: false, roughness: 0.6 });
  function tower(x, z) {
    TV.push(x, z); const b = new Buf(), W = rgb('#e4e7e8'), G = rgb('#8b9aa3'), Rr = rgb('#c4473a');
    const cone = (x0, y0, z0, r0, x1, y1, z1, r1, c, n = 12) => { const o = b.v; for (let i = 0; i <= n; i++) { const a = (i / n) * 6.2832, X = Math.cos(a), Z = Math.sin(a); b.add(x0 + X * r0, y0, z0 + Z * r0, X, 0, Z, c); b.add(x1 + X * r1, y1, z1 + Z * r1, X, 0, Z, c); } for (let i = 0; i < n; i++) b.quad(o + i * 2, o + i * 2 + 1, o + i * 2 + 3, o + i * 2 + 2); };
    cone(0, 0, 0, 5.5, 0, 230, 0, 4, W); for (let i = 0; i < 3; i++) { const a = i * 2.0944 + 0.4; cone(Math.cos(a) * 46, 0, Math.sin(a) * 46, 3.4, Math.cos(a) * 5, 92, Math.sin(a) * 5, 2.2, W); }
    cone(0, 88, 0, 5, 0, 94, 0, 15, G); cone(0, 94, 0, 15, 0, 104, 0, 15, rgb('#4f7f9a'), 20); cone(0, 104, 0, 15, 0, 112, 0, 5, W, 20); cone(0, 216, 0, 4, 0, 222, 0, 9, G); cone(0, 222, 0, 9, 0, 228, 0, 9, W); cone(0, 228, 0, 9, 0, 234, 0, 3, G);
    for (let i = 0; i < 7; i++) cone(0, 234 + i * 20, 0, 2.8 - i * 0.35, 0, 254 + i * 20, 0, 2.45 - i * 0.35, i % 2 ? W : Rr, 8);
    const m = b.mesh(tvMat, scene); m.position.set(x, 0, z); m.updateMatrix(); m.frustumCulled = false; m.castShadow = shadows; return m;
  }
  const ll = (lon, lat) => [(lon - meta.origin[0]) * meta.k[0], (meta.origin[1] - lat) * meta.k[1]];

  // ---------- queries
  const eachTile = (x, z, f) => { for (const t of tiles.values()) if (t.done && dist(t.i, t.j, x, z) < 40) f(t); };
  const near = (x, z, f) => eachTile(x, z, (t) => { const a = t.roads.get(Math.floor(x / G2) * 100003 + Math.floor(z / G2)); if (a) for (const r of a) { const dx = r[3] - r[0], dz = r[4] - r[1], q = dx * dx + dz * dz || 1, u = Math.min(1, Math.max(0, ((x - r[0]) * dx + (z - r[1]) * dz) / q)); f(r, Math.hypot(x - r[0] - dx * u, z - r[1] - dz * u), r[2] + (r[5] - r[2]) * u, u); } });
  const hitH = [], hitW = [];
  function heightAt(x, z, y = 1e9) { // where raised streets overlap, blend their heights: a step would throw a car
    let n = 0, top = 0; near(x, z, (r, d, hh) => { const w = r[6] / 2 + 0.4 - d; if (w > 0 && hh > 0 && hh <= y + 1.3) { hitH[n] = hh; hitW[n++] = w; if (hh > top) top = hh; } });
    if (!n && y > 0.2 && y < 3) return teaFloor(x, z); if (n < 2) return top; let a = 0, b = 0;
    for (let i = 0; i < n; i++) if (hitH[i] > top - 1.4) { const w = hitW[i] * Math.min(1, (hitH[i] - top + 1.4) / 0.5); a += w * hitH[i]; b += w; }
    return a / b;
  }
  function roadAt(x, z, y = 0) { let b = null, s = 1e9; near(x, z, (r, d, h) => { const v = Math.max(0, d - r[6] / 2) - r[7] * 0.01 + Math.abs(h - y) * 0.5; if (r[7] > 0 && v < s) { s = v; b = { name: r[8] >= 0 ? meta.names[r[8]] : '', rank: r[7], width: r[6], dist: d }; } }); return b; }
  function nearestRoad(x, z, min = 2) {
    let b = null, s = 1e9;
    for (const t of tiles.values()) if (t.done && dist(t.i, t.j, x, z) < 600) for (const a of t.roads.values()) for (const r of a) {
      if (r[7] < min || r[2] || r[5]) continue; const dx = r[3] - r[0], dz = r[4] - r[1], q = dx * dx + dz * dz; if (q < 100) continue;
      const u = Math.min(0.9, Math.max(0.1, ((x - r[0]) * dx + (z - r[1]) * dz) / q)), X = r[0] + dx * u, Z = r[1] + dz * u, d = Math.hypot(X - x, Z - z); if (d < s) { s = d; const o = r[9] ? 0 : r[6] / 4 / Math.sqrt(q); b = { x: X - dz * o, z: Z + dx * o, heading: Math.atan2(dx, dz), dist: d }; }
    } return b;
  }
  function collide(x, z, r, y = 0) {
    let X = x, Z = z, hit = null;
    for (let k = 0; k < 2; k++) eachTile(X, Z, (t) => { const a = t.walls.get(Math.floor(X / G1) * 100003 + Math.floor(Z / G1)); if (a) for (const e of a) {
      if (e[4] < y + 0.3 || y > 2.5) continue; const dx = e[2] - e[0], dz = e[3] - e[1], q = dx * dx + dz * dz || 1, u = Math.min(1, Math.max(0, ((X - e[0]) * dx + (Z - e[1]) * dz) / q));
      let nx = X - e[0] - dx * u, nz = Z - e[1] - dz * u; const d = Math.hypot(nx, nz); if (d >= r || d < 1e-6) continue; nx /= d; nz /= d; X += nx * (r - d); Z += nz * (r - d); hit = { x: X, z: Z, nx, nz };
    } });
    if (y < 2.5) for (const m of models) if (m.solid && Math.hypot(m.x - X, m.z - Z) < 80) { // columns of placed models: [dx, dz, radius]
      const a = ((m.rot || 0) * Math.PI) / 180, c = Math.cos(a), s = Math.sin(a), k = m.scale || 1;
      for (const [dx, dz, w] of m.solid) {
        let nx = X - m.x - (dx * c + dz * s) * k, nz = Z - m.z - (dz * c - dx * s) * k; const d = Math.hypot(nx, nz), R = r + w * k; if (d >= R || d < 1e-6) continue;
        nx /= d; nz /= d; X += nx * (R - d); Z += nz * (R - d); hit = { x: X, z: Z, nx, nz };
      }
    }
    return hit;
  }

  const get = (u) => fetch(base + u).then((r) => { if (!r.ok) throw new Error(u); return r.json(); });
  const ready = Promise.all([get('meta.json'), get('models.json').catch(() => []), look.ready.catch((e) => console.warn('surface textures', e)), get('choyxona.json').catch(() => [])]).then(([m, md, , tc]) => { tea = tc; meta = m; TS = m.ts; models = md; have = new Set(m.tiles.map((t) => t.join('_'))); tvMesh = tower(...ll(69.28482, 41.34568)); return m; });
  setTime('day');
  return {
    /** lighter: shadows only close by, fine things less far; used when the graphics card cannot keep up */
    ease(on) { eased = on ? 0.6 : 1; if (shadows) { const r = q.reach * eased; Object.assign(sun.shadow.camera, { left: -r, right: r, top: r, bottom: -r }); sun.shadow.camera.updateProjectionMatrix(); } },
    ready, update, setTime, setClock, get hour() { return hour; }, heightAt, roadAt, nearestRoad, collide, lonLat: ll, radius,
    get meta() { return meta; },
    get models() { return models; },
    get choyxona() { return tea; },
    quality: q, uni, look, trees, detail, sun,
    progress() { let n = 0, d = 0; for (const t of tiles.values()) { n++; if (t.done) d++; } return n ? d / n : 0; },
    loaded(x, z) { const t = tiles.get(Math.floor(x / TS) + '_' + Math.floor(z / TS)); return !!t && t.done; },
    addModel(m) { models.push(m); },
    dispose() { for (const [k, t] of [...tiles]) drop(k, t); scene.remove(root, ground, bed, sky, hemi, sun, sun.target, trees.group); if (detail.grass) scene.remove(detail.grass); trees.dispose(); detail.dispose(); scene.remove(milliy.group, signs.group); milliy.dispose(); signs.dispose(); look.dispose(); envRT?.dispose(); pm?.dispose(); noise.dispose(); },
  };
}
