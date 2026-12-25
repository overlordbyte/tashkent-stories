// The gate, the hoop, their grounds and the balls, all from code, the same shapes as windows/crates/game/src/balls/shapes.rs. Colours are linear.
import { createClay } from '../feats/clay.js';
import { COURT } from './spots.js';
import { GATE, RIM, BOARD, BALL, HBALL, MARK, FROM } from './rules.js';
const WHITE = [0.75, 0.76, 0.75], STEEL = [0.16, 0.18, 0.21], RED = [0.6, 0.05, 0.03], EARTH = [0.09, 0.125, 0.075], CLAY = [0.2, 0.07, 0.045], BLUE = [0.03, 0.09, 0.22], WOOD = [0.5, 0.5, 0.48];
/** Flat ground and lines on it. [side, ahead] */
function flat(o, [a, b], [c, d], y, col) { o.quad([[a, y, d], [c, y, d], [c, y, b], [a, y, b]], col); }
function arc(o, [x, a], r, from, to, wide, y, col) { const n = Math.max(8, Math.ceil(Math.abs(to - from) * r * 2.2)), at = (u, q) => [x + Math.sin(u) * q, y, a + Math.cos(u) * q]; for (let i = 0; i < n; i++) { const u = from + ((to - from) * i) / n, v = from + ((to - from) * (i + 1)) / n; o.quad([at(u, r + wide), at(v, r + wide), at(v, Math.max(0, r)), at(u, Math.max(0, r))], col); } }
export function court(T, kind) {
  const o = createClay(T), [w, from, to] = COURT[kind], y = 0.045, L = 0.06; flat(o, [-w, from], [w, to], 0.03, kind === 'gate' ? EARTH : CLAY);
  for (const s of [-1, 1]) flat(o, [s * (w - 0.12) - L / 2, from + 0.1], [s * (w - 0.12) + L / 2, to - 0.1], y, WHITE); flat(o, [-w + 0.12, to - 0.16], [w - 0.12, to - 0.1], y, WHITE); flat(o, [-w + 0.12, from + 0.1], [w - 0.12, from + 0.16], y, WHITE);
  if (kind === 'gate') { flat(o, [-w + 0.12, -L / 2], [w - 0.12, L / 2], y, WHITE); arc(o, [0, MARK], 0, 0, Math.PI * 2, 0.11, y, WHITE); flat(o, [-3.4, 0], [-3.34, 5.5], y, WHITE); flat(o, [3.34, 0], [3.4, 5.5], y, WHITE); flat(o, [-3.4, 5.44], [3.4, 5.5], y, WHITE); arc(o, [0, 5.5], 1.4, -Math.PI / 2, Math.PI / 2, L, y, WHITE); }
  else { arc(o, [0, RIM.a], 4.4, -Math.PI / 2, Math.PI / 2, 0.08, y, WHITE); flat(o, [-1.2, from + 0.16], [1.2, 3.4], 0.038, BLUE); arc(o, [0, 3.4], 1.2, -Math.PI / 2, Math.PI / 2, L, y, WHITE); FROM.forEach((f, i) => { arc(o, f.at, 0.34, 0, Math.PI * 2, 0.07, 0.052, [0.85, 0.5, 0.05]); for (let k = 0; k <= i; k++) arc(o, [f.at[0] + (k - i / 2) * 0.17, f.at[1]], 0, 0, Math.PI * 2, 0.055, 0.052, [0.85, 0.5, 0.05]); }); } // as many dots as points
  return o.geometry();
}
export function frame(T, kind) {
  const o = createClay(T); if (kind === 'gate') { const { half, high, deep, post } = GATE, x = half + post, y = high + post; o.tube([[-x, 0, 0], [-x, y, 0]], post, WHITE, 12); o.tube([[x, 0, 0], [x, y, 0]], post, WHITE, 12); o.tube([[-x - post, y, 0], [x + post, y, 0]], post, WHITE, 12); for (const s of [-x, x]) o.tube([[s, y, 0], [s, 1.85, -deep], [s, 0.03, -deep]], 0.025, STEEL, 6); o.tube([[-x, 1.85, -deep], [x, 1.85, -deep]], 0.025, STEEL, 6); o.tube([[-x, 0.03, -deep], [x, 0.03, -deep]], 0.025, STEEL, 6); return o.geometry(); }
  const b = BOARD, m = (b.low + b.high) / 2; o.tube([[0, 0, 0], [0, 2.7, 0], [0, 3.2, b.a - 0.25], [0, m, b.a - 0.06]], 0.07, STEEL, 10); o.tube([[0, 2.1, 0], [0, b.low + 0.1, b.a - 0.06]], 0.035, STEEL, 6); o.slab([0, 0.06, 0], [0.3, 0.06, 0.3], STEEL);
  o.slab([0, m, b.a - 0.025], [b.half, (b.high - b.low) / 2, 0.025], WOOD); const z = b.a + 0.003, line = (x0, y0, x1, y1, c) => o.quad([[x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]], c); for (const [h, l, t, k, c] of [[b.half, b.low, b.high, 0.05, RED], [0.3, 3.08, 3.5, 0.04, RED]]) { line(-h, l, h, l + k, c); line(-h, t - k, h, t, c); line(-h, l, -h + k, t, c); line(h - k, l, h, t, c); }
  const ring = []; for (let i = 0; i <= 28; i++) { const u = (i / 28) * Math.PI * 2; ring.push([Math.sin(u) * RIM.r, RIM.y, RIM.a + Math.cos(u) * RIM.r]); } o.tube(ring, RIM.tube, [0.85, 0.16, 0.02], 6); o.slab([0, RIM.y - 0.02, (b.a + RIM.a - RIM.r) / 2], [0.07, 0.02, (RIM.a - RIM.r - b.a) / 2], [0.85, 0.16, 0.02]);
  return o.geometry();
}
/** The net: a sheet of small squares that can be pushed. rest: where its corners are when nobody shoots */
export function net(T, kind) {
  const p = [], uv = [], ix = [], sheet = (n, m, at, k) => { const f = p.length / 3; for (let j = 0; j <= m; j++) for (let i = 0; i <= n; i++) { p.push(...at(i / n, j / m)); uv.push(i * k, j * k); } for (let j = 0; j < m; j++) for (let i = 0; i < n; i++) { const a = f + j * (n + 1) + i; ix.push(a, a + 1, a + n + 2, a, a + n + 2, a + n + 1); } };
  if (kind === 'gate') { const { half: h, high, deep } = GATE, back = 1.85; sheet(20, 8, (u, v) => [-h + 2 * h * u, back * v, -deep], 2); sheet(20, 4, (u, v) => [-h + 2 * h * u, back + (high - back) * v, -deep + deep * v], 2); for (const s of [-h, h]) sheet(4, 8, (u, v) => [s, (high + (back - high) * u) * v, -deep * u], 2); }
  else sheet(16, 5, (u, v) => { const r = RIM.r * (1 - 0.42 * v ** 0.7), a = u * Math.PI * 2; return [Math.sin(a) * r, RIM.y - 0.42 * v, RIM.a + Math.cos(a) * r]; }, 1);
  const g = new T.BufferGeometry(); g.setAttribute('position', new T.Float32BufferAttribute(p, 3)); g.setAttribute('uv', new T.Float32BufferAttribute(uv, 2)); g.setIndex(ix); g.computeVertexNormals(); g.computeBoundingSphere(); g.boundingSphere.radius += 0.6; return { geometry: g, rest: Float32Array.from(p) };
}
/** The square of a net, a rope along two edges */
export function rope(T, n = 32) { const c = document.createElement('canvas'); c.width = c.height = n; const g = c.getContext('2d'); g.clearRect(0, 0, n, n); g.fillStyle = 'rgba(236,238,236,1)'; g.fillRect(0, 0, n, 3); g.fillRect(0, 0, 3, n); const t = new T.CanvasTexture(c); t.wrapS = t.wrapT = T.RepeatWrapping; t.colorSpace = T.SRGBColorSpace; t.anisotropy = 4; return t; }
const PHI = (1 + Math.sqrt(5)) / 2, TWELVE = [[0, 1, PHI], [0, -1, PHI], [0, 1, -PHI], [0, -1, -PHI], [1, PHI, 0], [-1, PHI, 0], [1, -PHI, 0], [-1, -PHI, 0], [PHI, 0, 1], [-PHI, 0, 1], [PHI, 0, -1], [-PHI, 0, -1]].map((v) => v.map((k) => k / Math.hypot(1, PHI)));
/** A ball, painted corner by corner: black patches on white, or dark seams on orange */
export function ball(T, kind) {
  const o = createClay(T), n = 40, m = 28, r = kind === 'gate' ? BALL : HBALL; for (let j = 0; j <= m; j++) for (let i = 0; i <= n; i++) { const a = (j / m) * Math.PI, b = (i / n) * Math.PI * 2, x = Math.sin(a) * Math.cos(b), y = Math.cos(a), z = Math.sin(a) * Math.sin(b); let c;
    if (kind === 'gate') c = Math.max(...TWELVE.map((t) => t[0] * x + t[1] * y + t[2] * z)) > 0.935 ? [0.02, 0.02, 0.025] : [0.8, 0.8, 0.78]; else c = Math.min(Math.abs(x), Math.abs(y), Math.abs(Math.hypot(y, z - Math.sign(z) * 0.95) - 0.62)) < 0.045 ? [0.03, 0.02, 0.015] : [0.62, 0.2, 0.04]; o.corner(x * r, y * r, z * r, x, y, z, c); }
  for (let j = 0; j < m; j++) for (let i = 0; i < n; i++) { const a = j * (n + 1) + i; o.tri(a, a + 1, a + n + 1, a + 1, a + n + 2, a + n + 1); } return o.geometry();
}
