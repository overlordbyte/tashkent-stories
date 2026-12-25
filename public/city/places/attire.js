// What the hero wears instead of what the model came with: other colours for cloth and hair, a beard, hats, glasses, a bag. The same as windows/crates/game/src/people/attire.rs.
// Colours are painted into the pictures of the model by a worker (dye.js); hats and glasses are made to the measure of the head and move with the same bones.
//   const w = createAttire({ THREE, game, here }); w.wear(extras.wear); w.step(dt) puts it on again after the hero became somebody else. Numbers as in keep.js: 0 is always what the model has itself.
import { read, put, dress } from '../character/national.js';
import { who } from '../character/roster.js';
import { beard, chance } from './beard.js';
import { SLOTS } from './keep.js';

const TAU = Math.PI * 2, ROUND = 40, BARE = 1, CAPS = ['doppi', 'andijon', 'iroqi'], PEAK = 5, KNIT = 6, FLAPS = 7, FUR = 8, STRAW = 9;
const lerp = (a, b, t) => a + (b - a) * t, ss = (a, b, v) => { const t = Math.min(1, Math.max(0, (v - a) / (b - a))); return t * t * (3 - 2 * t); }, add = (a, b, k = 1) => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k], dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2], cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]], unit = (a, or = [0, 1, 0]) => { const l = Math.hypot(...a); return l > 1e-9 ? a.map((v) => v / l) : or; }, chance2 = (x, y) => chance(Math.trunc(x), Math.trunc(y));
/** What this person can wear at all: something on the head and other hair (not whose hat is part of the model), a beard */
export const suits = (look) => { const p = who(look); return { head: !p.hat, beard: p.sex !== 'f' }; };
/** Can somebody with this look have that */
export const slotSuits = (slot, look) => { const s = suits(look); return slot === 'hat' || slot === 'hair' ? s.head : slot === 'beard' ? s.beard : true; };

// ---------- small things: hats, glasses, bags. Colours: a square of one picture for each
const COLOURS = ['#16171a', '#b01c22', '#20406e', '#d9a93f', '#6a4a30', '#9c7b56', '#e8e2d2', '#d8bf86', '#3a3d42', '#2d6b46', '#0a0a0c', '#b9bec4'], BLACK = 0, RED = 1, BLUE = 2, GOLD = 3, BROWN = 4, WHITE = 6, STRAWS = 7, GREY = 8, GREEN = 9, GLASS = 10, CELL = 16;
function swatches(T) { const c = document.createElement('canvas'); c.width = CELL * COLOURS.length; c.height = CELL; const g = c.getContext('2d'), im = g.createImageData(c.width, CELL); for (let y = 0; y < CELL; y++) for (let x = 0; x < c.width; x++) { const h = COLOURS[Math.floor(x / CELL)], k = 0.78 + 0.44 * chance(x, y), i = (y * c.width + x) * 4; for (let j = 0; j < 3; j++) im.data[i + j] = Math.min(255, parseInt(h.slice(1 + j * 2, 3 + j * 2), 16) * k); im.data[i + 3] = 255; } g.putImageData(im, 0, 0); const t = new T.CanvasTexture(c); t.colorSpace = T.SRGBColorSpace; t.flipY = false; return t; }

class Bits {
  constructor(T, B) { this.T = T; this.B = B; this.rows = []; this.ix = []; this.w = { head: [[B.slot('head'), 1]], back: [[B.slot('spine2'), 1]] }; }
  point(p, c, b) { const k = this.rows.length; this.rows.push({ p: new this.T.Vector3(...p), w: this.w[b], uv: [(c + 0.15 + 0.7 * chance(k, 3)) / COLOURS.length, 0.15 + 0.7 * chance(k, 5)] }); return k; } // anywhere in the square, so that a thing is not all one colour
  quad(q, c, b) { const i = q.map((p) => this.point(p, c, b)); this.ix.push(i[0], i[1], i[2], i[0], i[2], i[3]); }
  cube(at, half, c, b) { const A = [[1, 0, 0], [0, 1, 0], [0, 0, 1]]; for (let d = 0; d < 3; d++) for (const s of [1, -1]) { const n = A[d].map((v) => v * s), u = A[(d + 1) % 3], v = cross(n, u), q = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([i, j]) => at.map((o, k) => o + (n[k] + u[k] * i + v[k] * j) * half[k])); this.quad(q, c, b); } }
  /** A wire through these points: its width across `side`, and its thickness */
  wire(l, closed, side, [wide, thick], c, b) {
    const n = l.length, first = this.rows.length; for (let i = 0; i < n; i++) { const a = closed ? l[(i + n - 1) % n] : l[Math.max(0, i - 1)], z = closed ? l[(i + 1) % n] : l[Math.min(n - 1, i + 1)], t = unit(add(z, a, -1), [0, 0, 1]), x = unit(add(side, t, -dot(side, t)), [1, 0, 0]), y = cross(t, x); for (let k = 0; k < 6; k++) { const s = Math.sin((k / 6) * TAU), d = Math.cos((k / 6) * TAU); this.point(add(add(l[i], x, d * wide), y, s * thick), c, b); } }
    for (let i = 0; i < (closed ? n : n - 1); i++) for (let k = 0; k < 6; k++) { const p = first + i * 6, q = first + ((i + 1) % n) * 6, m = (k + 1) % 6; this.ix.push(p + k, p + m, q + m, p + k, q + m, q + k); }
  }
  /** A sheet of points, rows of the same length, going round if `closed` */
  sheet(rows, closed, c, b) { const first = this.rows.length, n = rows[0].length; for (const r of rows) for (const p of r) this.point(p, c, b); for (let r = 0; r + 1 < rows.length; r++) for (let i = 0; i < (closed ? n : n - 1); i++) { const j = (i + 1) % n, p = first + r * n, q = first + (r + 1) * n; this.ix.push(p + i, p + j, q + j, p + i, q + j, q + i); } }
  geometry() { const g = put(this.T, this.B, this.rows, { uv: 2 }); g.setIndex(this.ix); g.computeVertexNormals(); return g; }
}

/** The edge of a cap on this head: the middle, two ways in its plane and up, how far it is all around, how high a cap is above it. Measured as doppi() in national.js does */
function rimOf(T, B) {
  const skull = B.pts.filter((q) => q.main === 'head' && !q.mask), top = Math.max(...skull.map((q) => q.p.y)), hair = Math.max(top, ...B.pts.filter((q) => q.main === 'head' && q.mask && q.p.y < top + 0.04).map((q) => q.p.y)), zs = skull.filter((q) => q.p.y > top - 0.1).map((q) => q.p.z), t = 0.17, up = [0, Math.cos(t), -Math.sin(t)], x = [1, 0, 0], z = cross(x, up), mid = [0, top - 0.066, (Math.min(...zs) + Math.max(...zs)) / 2 - 0.004], over = Math.min(0.012, hair - top);
  let r = new Array(ROUND).fill(0.07); for (const s of skull) { const p = [s.p.x - mid[0], s.p.y - mid[1], s.p.z - mid[2]], h = dot(p, up); if (h < -0.012 || h > 0.05) continue; const a = dot(p, x), c = dot(p, z), d = Math.hypot(a, c), k = ((Math.atan2(a, c) / TAU + 1) % 1) * ROUND; for (let i = -3; i <= 3; i++) { const j = (Math.floor(k) + i + ROUND) % ROUND; r[j] = Math.max(r[j], d * Math.cos((i * TAU) / ROUND * 0.6)); } }
  for (let k = 0; k < 4; k++) r = r.map((v, i) => (r[(i + ROUND - 1) % ROUND] + 2 * v + r[(i + 1) % ROUND]) / 4); const wide = r.reduce((a, b) => a + b) / ROUND; if (wide > 0.093) r = r.map((v) => (v * 0.093) / wide); r = r.map((v) => v + 0.006 + over * 0.5);
  const me = { mid, x, z, up, r, top: 0.082 + over,
    /** All around so high, so much wider than the edge; f changes the distance and the height by the angle, 0 is ahead */
    ring: (high, k, out, f) => r.map((v, i) => { const a = ((i + 0.5) / ROUND) * TAU, [o, h] = f ? f(a) : [0, 0], d = v * k + out + o; return add(add(add(mid, x, Math.sin(a) * d), z, Math.cos(a) * d), up, high + h); }),
  };
  const nm = new T.Vector3(...up), e = B.M.elements, d = -nm.dot(new T.Vector3(...add(mid, up, 0.008))); me.plane = new T.Vector4(dot(up, [e[0], e[1], e[2]]), dot(up, [e[4], e[5], e[6]]), dot(up, [e[8], e[9], e[10]]), dot(up, [e[12], e[13], e[14]]) + d); return me; // everything of the head above this plane is under the hat
}
/** From 1 at the front to 0 at the side */
const ahead = (a, half) => { const d = ((((a + Math.PI) % TAU) + TAU) % TAU) - Math.PI; return Math.max(0, 1 - (d / half) ** 2); };
function hat(b, r, kind) {
  const dome = (top, low, out, c, lumps) => { const rows = []; for (let i = 0; i <= 9; i++) { const s = Math.sin((i / 9) * Math.PI / 2), k = Math.cos((i / 9) * Math.PI / 2); rows.push(r.ring(low + (top - low) * s, Math.max(0.02, k) ** 0.75, out * k, (a) => { const n = (chance2(a * 9, i + kind * 40) - 0.5) * lumps; return [n, n * 0.6]; })); } b.sheet(rows, true, c, 'head'); };
  if (kind === PEAK) {
    dome(r.top + 0.022, -0.012, 0.004, BLUE, 0);
    for (const under of [false, true]) { // the peak: out over the eyes, above and below
      const row = (k) => Array.from({ length: 15 }, (_, i) => { const a = (i / 14 - 0.5) * 2, g = a * 1.12, n = Math.floor((((g % TAU) + TAU) % TAU) / TAU * ROUND) % ROUND, e = Math.sqrt(Math.max(0, 1 - a * a)), d = r.r[n] + 0.003 + 0.078 * e * k; return add(add(add(r.mid, r.x, Math.sin(g) * d), r.z, Math.cos(g) * d), r.up, -0.008 - 0.018 * k * e - (under ? 0.004 : 0)); }), rows = [row(0), row(0.5), row(1)]; if (!under) rows.reverse(); b.sheet(rows, false, under ? BLACK : BLUE, 'head'); }
    b.cube(add(r.mid, r.up, r.top + 0.023), [0.008, 0.005, 0.008], WHITE, 'head');
  } else if (kind === KNIT) {
    dome(r.top + 0.026, 0.012, 0.007, RED, 0.002); b.sheet([[-0.022, 0.006], [-0.018, 0.013], [0, 0.015], [0.018, 0.014], [0.022, 0.006]].map(([h, o]) => r.ring(h, 1, o, (a) => [Math.sin((a * ROUND) / 2) * 0.0016, 0])), true, WHITE, 'head');
    const top = add(r.mid, r.up, r.top + 0.045), ball = []; for (let i = 0; i <= 6; i++) { const t = (i / 6 - 0.5) * Math.PI; ball.push(Array.from({ length: 12 }, (_, k) => { const a = (k / 12) * TAU, d = 0.026 + (chance(i * 13 + k, 9) - 0.5) * 0.006; return add(add(add(top, r.x, Math.sin(a) * Math.cos(t) * d), r.z, Math.cos(a) * Math.cos(t) * d), r.up, Math.sin(t) * d); })); } b.sheet(ball, true, WHITE, 'head'); // a ball of wool
  } else if (kind === FLAPS) {
    dome(r.top + 0.03, 0.02, 0.012, GREY, 0); const low = (a) => -0.012 - 0.062 * ss(0.12, 0.55, 1 - ahead(a, 1.9)) * (1 - 0.25 * ahead(a - Math.PI, 1)); // lower at the ears and the neck, turned up at the forehead
    b.sheet([[0, 0.004, 1], [0, 0.02, 2], [0.5, 0.024, 3], [1, 0.023, 4], [1, 0.006, 5]].map(([t, o, i]) => r.ring(0, 1, o, (a) => { const n = (chance2(a * 7, i) - 0.5) * 0.009; return [n, lerp(low(a), 0.058, t) + n]; })), true, BROWN, 'head');
  } else if (kind === FUR) {
    b.sheet([[-0.016, 0.006], [-0.016, 0.026], [0.012, 0.036], [0.05, 0.04], [0.085, 0.036], [0.11, 0.024], [0.12, 0]].map(([h, o], k) => r.ring(h, 1, o, (a) => { const n = (chance2(a * 8, k + 77) - 0.5) * 0.014; return [n, n * 0.7]; })), true, BLACK, 'head'); b.sheet([r.ring(0.12, 1, 0), r.ring(0.128, 0.5, 0), r.ring(0.128, 0.02, 0)], true, BLACK, 'head');
  } else if (kind === STRAW) {
    const c = Math.max(0.075, r.top) + 0.02, bow = (k) => (a) => [0, (Math.sin(a) ** 2 * 0.026 - Math.cos(a) ** 2 * 0.012) * k], brim = (d) => [[0.095, 1], [0.05, 0.45], [0, 0]].map(([o, k]) => r.ring(-0.004 - d, 1, o + 0.004, bow(k)));
    b.sheet([r.ring(-0.004, 1, 0.004), r.ring(0.026, 1, 0.004)], true, BROWN, 'head'); b.sheet([r.ring(0.026, 1, 0.003), r.ring(c * 0.8, 0.95, 0), r.ring(c, 0.8, 0), r.ring(c + 0.003, 0.4, 0), r.ring(c - 0.004, 0.02, 0)], true, STRAWS, 'head'); b.sheet(brim(0), true, STRAWS, 'head'); b.sheet(brim(0.004).reverse(), true, STRAWS, 'head');
  }
}

/** Where the eyes and ears are: the picture of the head is laid out in the same way for everybody */
function faceOf(T, B, mesh) {
  const g = mesh.geometry, U = g.attributes.uv, P = g.attributes.position, I = g.index, v = new T.Vector3(), at = (i) => v.fromBufferAttribute(P, i).applyMatrix4(B.M).toArray();
  const find = (x, y) => { for (let n = 0; n < I.count; n += 3) { const [i, j, k] = [I.getX(n), I.getX(n + 1), I.getX(n + 2)], ax = U.getX(i), ay = U.getY(i), bx = U.getX(j) - ax, by = U.getY(j) - ay, cx = U.getX(k) - ax, cy = U.getY(k) - ay, det = bx * cy - by * cx; if (Math.abs(det) < 1e-9) continue; const px = x - ax, py = y - ay, u = (px * cy - py * cx) / det, w = (bx * py - by * px) / det; if (u >= 0 && w >= 0 && u + w <= 1) { const a = at(i), b = at(j), c = at(k); return a.map((q, m) => q * (1 - u - w) + b[m] * u + c[m] * w); } } let best = 0, d = 9; for (let i = 0; i < U.count; i++) { const e = (U.getX(i) - x) ** 2 + (U.getY(i) - y) ** 2; if (e < d) { d = e; best = i; } } return at(best); };
  const eyes = [find(0.44, 0.28), find(0.56, 0.28)], ears = [find(0.3, 0.3), find(0.7, 0.3)]; if (eyes[0][0] > eyes[1][0]) { eyes.reverse(); ears.reverse(); } const mid = add(eyes[0], eyes[1]).map((q) => q / 2); let front = mid[2]; for (let i = 0; i < P.count; i++) { const p = at(i); if (Math.abs(p[1] - mid[1]) < 0.014 && Math.abs(p[0] - mid[0]) < 0.05) front = Math.max(front, p[2]); } return { eyes, ears, mid, front }; // the bridge of the nose and the brows
}
function glasses(b, f, kind) {
  const gap = Math.max(0.05, f.eyes[1][0] - f.eyes[0][0]), mid = f.mid, front = Math.max(f.front, mid[2] + 0.012) + 0.004, [w, h, square, frame, thick, dark] = { 1: [0.029, 0.021, 4, BLACK, 0.0024, true], 2: [0.028, 0.025, 2.4, GOLD, 0.0011, true], 3: [0.023, 0.023, 2, GOLD, 0.0013, false], 4: [0.028, 0.02, 3.4, RED, 0.0026, false] }[kind];
  const place = (s, x, y) => { const cx = mid[0] + (s ? 1 : -1) * gap * 0.5 + x, out = Math.max(0, Math.abs(cx - mid[0]) - 0.02); return [cx, mid[1] - 0.002 + y - (kind === 2 ? 0.002 : 0), front - out * out * 3.2]; };
  const edge = (s, i) => { const a = (i / 22) * TAU, n = Math.sin(a), c = Math.cos(a), q = (Math.abs(c) ** square + Math.abs(n) ** square) ** (-1 / square); return place(s, c * q * w * (kind === 2 ? 1 - 0.12 * n : 1), n * q * h); };
  for (const s of [0, 1]) {
    const side = s ? 1 : -1, ring = Array.from({ length: 22 }, (_, i) => edge(s, i)); b.wire(ring, true, [0, 0, 1], [thick * 0.9, thick], frame, 'head');
    if (dark) { const c = b.point(add(place(s, 0, 0), [0, 0, 0.002]), GLASS, 'head'), l = ring.map((p) => b.point(p, GLASS, 'head')); for (let i = 0; i < 22; i++) b.ix.push(c, l[i], l[(i + 1) % 22]); }
    const hinge = place(s, side * w, h * 0.35), ear = f.ears[s], x = Math.max(Math.abs(ear[0]), Math.abs(hinge[0]) - 0.004) + 0.004; // over the ear and down behind it
    b.wire([hinge, [lerp(hinge[0], side * x, 0.8), hinge[1], lerp(hinge[2], ear[2], 0.35)], [side * x, hinge[1], ear[2]], [side * (x - 0.004), hinge[1] - 0.028, ear[2] - 0.022]], false, [0, 1, 0], [thick * 1.3, thick * 0.8], frame, 'head');
  }
  b.wire([place(0, w * 0.98, h * 0.25), [mid[0], mid[1] + h * 0.5, front + 0.003], place(1, -w * 0.98, h * 0.25)], false, [0, 0, 1], [thick, thick], frame, 'head');
}
/** A bag on the back, with straps that lie on whatever the person wears */
function bag(b, B, kind) {
  const trunk = B.pts.filter((q) => !q.mask && !q.head && /^(spine|clavicle|neck)/.test(q.main) && Math.abs(q.p.x) < 0.2).map((q) => q.p), back = (y) => Math.min(0, ...trunk.filter((p) => Math.abs(p.y - y) < 0.05 && Math.abs(p.x) < 0.1).map((p) => p.z)), z = Math.min(back(1.3), back(1.2)), [half, main, other] = kind === 1 ? [[0.15, 0.2, 0.065], GREEN, BLACK] : [[0.21, 0.22, 0.09], BLUE, RED], mid = [0, 1.4 - half[1], z - half[2] - 0.005];
  if (kind === 1) {
    b.cube(mid, half, main, 'back'); b.cube(add(mid, [0, half[1] - 0.01, -0.006]), [half[0] * 1.03, 0.045, half[2] * 1.02], other, 'back'); b.cube(add(mid, [0, -0.075, -half[2] - 0.018]), [0.105, 0.085, 0.022], main, 'back'); b.cube(add(mid, [0, 0, -half[2] - 0.022]), [0.107, 0.007, 0.02], GOLD, 'back'); for (const x of [-1, 1]) b.cube(add(mid, [x * (half[0] + 0.02), -0.09, 0]), [0.02, 0.07, 0.04], other, 'back');
  } else for (const [n, u, v] of [[[0, 0, -1], [-1, 0, 0], [0, 1, 0]], [[1, 0, 0], [0, 0, -1], [0, 1, 0]], [[-1, 0, 0], [0, 0, 1], [0, 1, 0]], [[0, 1, 0], [1, 0, 0], [0, 0, -1]], [[0, 0, 1], [1, 0, 0], [0, 1, 0]], [[0, -1, 0], [1, 0, 0], [0, 0, 1]]]) for (let i = 0; i < 9; i++) for (let j = 0; j < 9; j++) { // the chequered bag of every market
    const A = i % 3 === 1, D = j % 3 === 1, c = A && D ? other : A || D ? main : WHITE, p = (a, d) => mid.map((o, k) => o + (n[k] + u[k] * ((a / 9) * 2 - 1) + v[k] * ((d / 9) * 2 - 1)) * half[k]); b.quad([p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)], c, 'back'); }
  for (const x of [-0.1, 0.1]) { // a rubber band around this slice of the chest
    const l = trunk.filter((p) => Math.abs(p.x - x) < 0.03 && p.y > 1.1); if (l.length < 4) continue; const cz = l.reduce((s, p) => s + p.z, 0) / l.length, cy = l.reduce((s, p) => s + p.y, 0) / l.length;
    b.wire(Array.from({ length: 17 }, (_, i) => { const a = lerp(Math.PI * 1.02, -0.55, i / 16), dz = Math.cos(a), dy = Math.sin(a), far = Math.max(0, ...l.map((p) => (p.z - cz) * dz + (p.y - cy) * dy)) * 0.99 + 0.007; return [x, cy + dy * far, cz + dz * far]; }), false, [1, 0, 0], [0.02, 0.005], other, 'back'); }
}

// ---------- on the hero
const limb = (n) => { n = n.replace(/[LR]$/, ''); return { hips: 4, spine: 5, foot: 1, toe: 1, thigh: 2, calf: 3, upperArm: 7, foreArm: 6, hand: 0 }[n] ?? (/^(thumb|index|middle|ring|pinky)/.test(n) ? 0 : 8); };
export function createAttire({ THREE: T, game, here }) {
  let want = {}, now = '', sum = 0, wait = 0, turn = 0, worker = null, n = 0, gone = false; const asked = new Map(), made = new Map(), plus = []; let own = null; // made: mesh -> { map, canvas, tex, at }; own: the plane of the model's own cap
  const colours = swatches(T), stuff = new T.MeshStandardMaterial({ map: colours, roughness: 0.7, side: T.DoubleSide });
  const parts = (h) => { const l = []; h.rig?.holder.traverse((m) => { if (m.isSkinnedMesh && !m.userData.wear && /^(body|head|opacity)$/.test(m.material.name)) l.push(m); }); return l; }, idsOf = (h) => { let s = 0; for (const m of h.rig.holder.children) if (!m.userData.attire) s += m.id; return s; };
  function hire() { if (worker) return worker; worker = new Worker(new URL('dye.js', here), { type: 'module' }); worker.onmessage = ({ data: d }) => { const f = asked.get(d.n); asked.delete(d.n); f?.(d); }; worker.onerror = (e) => console.warn('dye', e.message); return worker; }
  function shapeOf(m, B) { const g = m.geometry, u = g.attributes.uv, p = g.attributes.position, N = p.count, uv = new Float32Array(N * 2), y = new Float32Array(N), limbs = new Uint8Array(N * 4), weights = new Float32Array(N * 4), names = B.joint; for (let i = 0; i < N; i++) { uv[i * 2] = u.getX(i); uv[i * 2 + 1] = u.getY(i); y[i] = p.getY(i); for (let k = 0; k < 4; k++) { limbs[i * 4 + k] = names[g.attributes.skinIndex.getComponent(i, k)]; weights[i * 4 + k] = g.attributes.skinWeight.getComponent(i, k); } } return { index: Uint32Array.from(g.index.array), uv, y, limbs, weights }; }
  const jointsOf = (h, m) => { const rig = h.rig, names = rig.motion.names; return m.skeleton.bones.map((b) => { let o = b; while (o && !rig.map.has(o)) o = o.parent?.isBone ? o.parent : null; return o ? limb(names[rig.map.get(o)]) : 4; }); };
  function pixels(img) { const c = document.createElement('canvas'); c.width = img.width; c.height = img.height; const g = c.getContext('2d', { willReadFrequently: true }); g.drawImage(img, 0, 0); return g.getImageData(0, 0, c.width, c.height).data; }
  /** Other colours for one mesh; the picture it came with stays beside it */
  function dye(h, m, a, mine, again = false) {
    const type = m.material.name, need = type === 'body' ? a.shirt || a.trousers || a.shoes : type === 'head' ? a.hair || a.beard : a.hair; let q = made.get(m);
    if (!need) { if (q?.on) { m.material.map = q.map; q.on = false; } return; } if (!m.material.map?.image && !q) return; q ||= { map: m.material.map, on: false, sent: false, key: `${h.look}:${m.id}` }; made.set(m, q);
    const msg = { n: ++n, key: q.key, type, a, woman: who(h.look).sex === 'f', robe: h.look === 'f1' || h.look === 'm14' }, move = []; if (!q.sent || again) { q.sent = true; const img = q.map.image; Object.assign(msg, { w: img.width, h: img.height, pixels: pixels(img), shape: type === 'opacity' ? null : shapeOf(m, { joint: jointsOf(h, m) }) }); move.push(msg.pixels.buffer); }
    asked.set(msg.n, (d) => { if (gone || mine !== turn || !m.parent || made.get(m) !== q) return; if (d.lost) return again || dye(h, m, a, mine, true); q.canvas ||= Object.assign(document.createElement('canvas'), { width: d.w, height: d.h }); q.canvas.getContext('2d').putImageData(new ImageData(d.pixels, d.w, d.h), 0, 0);
      if (!q.tex) { q.tex = new T.CanvasTexture(q.canvas); for (const k of ['flipY', 'colorSpace', 'wrapS', 'wrapT', 'minFilter', 'magFilter', 'anisotropy', 'generateMipmaps', 'channel']) q.tex[k] = q.map[k]; } q.tex.needsUpdate = true; m.material.map = q.tex; q.on = true; }); hire().postMessage(msg, move);
  }
  /** Hairs stand out a little */
  function thick(m, kind) { const g = m.geometry, P = g.attributes.position, U = g.attributes.uv, N = g.attributes.normal; let r = g.userData.bare; if (!r) { if (!kind) return; r = g.userData.bare = { p: P.array.slice(), k: 0 }; } if (r.k === kind) return; r.k = kind; P.array.set(r.p); if (kind > 0 && kind < 4) for (let i = 0; i < P.count; i++) { const v = U.getY(i), k = beard(kind, U.getX(i), v); if (k > 0) { const s = k * (kind === 1 || v < 0.4 ? 0.004 : 0.008); P.setXYZ(i, P.getX(i) + N.getX(i) * s, P.getY(i) + N.getY(i) * s, P.getZ(i) + N.getZ(i) * s); } } P.needsUpdate = true; }
  function bare() { for (const m of plus.splice(0)) { m.removeFromParent(); m.geometry.dispose(); if (m.material !== stuff) m.material.dispose(); } }
  function apply(h) {
    const all = parts(h), f = suits(h.look), a = { hat: f.head ? want.hat || 0 : 0, glasses: want.glasses || 0, bag: want.bag || 0, beard: f.beard ? want.beard || 0 : 0 }, colour = (s) => (want[s] && SLOTS[s].things[want[s]]?.rgb) || null, mine = ++turn; for (const s of ['shirt', 'trousers', 'shoes']) a[s] = colour(s); a.hair = f.head ? colour('hair') : null;
    for (const [m, q] of made) if (!all.includes(m)) { q.tex?.dispose(); q.map.dispose(); made.delete(m); }
    const heads = all.filter((m) => m.material.name === 'head').sort((x, y) => y.geometry.attributes.position.count - x.geometry.attributes.position.count), near = heads[0]; for (const m of all) dye(h, m, a, mine); heads.forEach((m, i) => { if (i < 2) thick(m, a.beard); });
    // things on the head and the back
    bare(); const caps = (h.worn || []).filter((m) => m.parent && m.userData.wear), U = h.skin.uniforms.uHat.value; if (!own || own.rig !== h.rig.holder) own = { rig: h.rig.holder, plane: U.clone() }; for (const m of caps) m.visible = !a.hat; if (!a.hat) U.copy(own.plane); else U.set(0, 0, 0, -1);
    if (!near || !(a.hat > BARE || a.glasses || a.bag)) return; const set = all.filter((m) => m.skeleton === near.skeleton), B = read(T, h.rig, set), b = new Bits(T, B);
    if (a.hat > BARE && a.hat < 2 + CAPS.length) { const d = dress(T, { rig: h.rig, meshes: set, wear: [CAPS[a.hat - 2]], key: null }); for (const m of d.meshes) { m.userData.attire = true; plus.push(m); } if (d.plane) U.copy(d.plane); } else if (a.hat >= PEAK) { const r = rimOf(T, B); hat(b, r, a.hat); U.copy(r.plane); }
    if (a.glasses) glasses(b, faceOf(T, B, near), a.glasses); if (a.bag) bag(b, B, a.bag);
    if (b.ix.length) { const m = new T.SkinnedMesh(b.geometry(), stuff); m.bind(near.skeleton, new T.Matrix4()); m.castShadow = m.receiveShadow = true; m.frustumCulled = false; m.userData.wear = m.userData.attire = true; h.rig.holder.add(m); plus.push(m); }
  }
  return {
    stuff, wear(a) { want = { ...a }; wait = 0; },
    step(dt) { if ((wait -= dt) > 0) return; wait = 0.5; const h = game.hero; if (!h?.rig || !h.skin) return; const key = JSON.stringify(want), s = idsOf(h); if (key === now && s === sum) return; const plain = !Object.values(want).some(Boolean); if (plain && !made.size && !plus.length && !own) { now = key; sum = s; return; } now = key; sum = s; try { apply(h); } catch (e) { console.warn('attire', e); } },
    dispose() { gone = true; worker?.terminate(); bare(); for (const [m, q] of made) { if (m.parent) m.material.map = q.map; q.tex?.dispose(); } made.clear(); colours.dispose(); stuff.dispose(); },
  };
}
