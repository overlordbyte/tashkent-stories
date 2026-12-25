// A worker: other colours for shirt, trousers, shoes and hair, and a beard, painted into the pictures of a person. The same steps as windows/crates/game/src/people/attire.rs.
// Which point of the picture is cloth and which is skin follows from the bones under it, from the pieces it is cut into, and from its colour. Nothing is drawn by hand for one of the models.
// in: { type: 'body'|'head'|'opacity', key, w, h, pixels?, shape?: { index, uv, limbs, weights, y }, a: { shirt, trousers, shoes, hair: [r,g,b]|null, beard }, woman, robe (one long piece from the neck to the knees) } -> { n, pixels }
import { beard, chance } from './beard.js';
const HAND = 0, FOOT = 1, THIGH = 2, CALF = 3, HIPS = 4, WAIST = 5, FOREARM = 6, ARM = 7, CHEST = 8;
const LIGHT = new Float32Array(256); for (let i = 0; i < 256; i++) LIGHT[i] = (i / 255) ** 2.2;
const byte = (v) => Math.max(0, Math.min(1, v)) ** (1 / 2.2) * 255 + 0.5, lum = (r, g, b) => r * 0.3 + g * 0.59 + b * 0.11, ss = (a, b, v) => { const t = Math.min(1, Math.max(0, (v - a) / (b - a))); return t * t * (3 - 2 * t); }, L = (c) => lum(c[0], c[1], c[2]);
const root = (c) => c.map((v) => Math.sqrt(Math.max(0, v))), dist = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]), paint = (c) => c && c.map((v) => LIGHT[v]), chroma = (r, g, b) => { const s = r + g + b + 0.004; return [r / s, g / s, b / s]; };
/** Middle colour of these points (k: numbers of points) */
function middle(C, list) { if (!list.length) return [0, 0, 0]; const n = list.length >> 1; return [0, 1, 2].map((j) => Float32Array.from(list, (k) => C[k * 3 + j]).sort()[n]); }
/** The folds stay, the colour is another */
function shade(o, C, k, mid, fresh) { const m = L(mid); let r = Math.min(4, lum(C[k * 3], C[k * 3 + 1], C[k * 3 + 2]) / Math.max(0.004, m)); if (m < 0.05) r **= 0.8; const s = Math.min(1.7, 0.25 + 0.75 * r); o[0] = fresh[0] * s; o[1] = fresh[1] * s; o[2] = fresh[2] * s; return o; }
const linear = (P) => { const n = P.length / 4, C = new Float32Array(n * 3); for (let k = 0; k < n; k++) for (let j = 0; j < 3; j++) C[k * 3 + j] = LIGHT[P[k * 4 + j]]; return C; };

/** The piece of the picture that each point belongs to: what hangs together in the net of triangles */
function pieces(s) { const n = s.uv.length / 2, up = new Uint32Array(n).map((_, i) => i), top = (i) => { while (up[i] !== i) { up[i] = up[up[i]]; i = up[i]; } return i; }; for (let i = 0; i < s.index.length; i += 3) { const a = top(s.index[i]); up[top(s.index[i + 1])] = a; up[top(s.index[i + 2])] = a; } return up.map((_, i) => top(i)); }
/** For every point of the picture the triangle that it is on, from 1 on */
function spread(s, w, h) {
  const on = new Uint32Array(w * h), { index: I, uv: U } = s;
  for (let n = 0; n * 3 < I.length; n++) {
    const [i, j, l] = [I[n * 3], I[n * 3 + 1], I[n * 3 + 2]], ou = Math.floor((U[i * 2] + U[j * 2] + U[l * 2]) / 3), ov = Math.floor((U[i * 2 + 1] + U[j * 2 + 1] + U[l * 2 + 1]) / 3);
    const ax = (U[i * 2] - ou) * w - 0.5, ay = (U[i * 2 + 1] - ov) * h - 0.5, bx = (U[j * 2] - ou) * w - 0.5 - ax, by = (U[j * 2 + 1] - ov) * h - 0.5 - ay, cx = (U[l * 2] - ou) * w - 0.5 - ax, cy = (U[l * 2 + 1] - ov) * h - 0.5 - ay, det = bx * cy - by * cx; if (Math.abs(det) < 1e-6) continue;
    const e = 3 / Math.sqrt(Math.abs(det)), x0 = Math.max(0, Math.floor(ax + Math.min(0, bx, cx))), x1 = Math.min(w - 1, Math.ceil(ax + Math.max(0, bx, cx))), y0 = Math.max(0, Math.floor(ay + Math.min(0, by, cy))), y1 = Math.min(h - 1, Math.ceil(ay + Math.max(0, by, cy)));
    for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) { const px = x - ax, py = y - ay, v = (px * cy - py * cx) / det, u = (bx * py - by * px) / det, k = y * w + x; if (v >= 0 && u >= 0 && u + v <= 1) on[k] = n + 1; else if (!on[k] && v >= -e && u >= -e && u + v <= 1 + e) on[k] = n + 1; } // a little over the edge, because the graphics card mixes neighbours there
  }
  return on;
}

/** What is cloth on this body, once for every model: 0 nothing, 1 shirt, 2 trousers, 3 shoes */
function plan(C, s, w, h, robe) {
  const on = spread(s, w, h), N = on.length, T = s.index.length / 3, tris = new Uint8Array(T);
  for (let n = 0; n < T; n++) { const sum = new Float32Array(9); for (let q = 0; q < 3; q++) for (let k = 0, i = s.index[n * 3 + q]; k < 4; k++) sum[s.limbs[i * 4 + k]] += s.weights[i * 4 + k]; let b = 0; for (let k = 1; k < 9; k++) if (sum[k] >= sum[b]) b = k; tris[n] = b; }
  const of = (k) => (on[k] ? tris[on[k] - 1] : -1), col = (k) => [C[k * 3], C[k * 3 + 1], C[k * 3 + 2]], all = (l, keep) => { const r = []; for (let k = 0; k < N; k += 3) if (on[k] && l.includes(tris[on[k] - 1]) && (!keep || keep(k))) r.push(k); return r; };
  // like the hands, where cloth cannot be that colour by chance
  const hand = middle(C, all([HAND])), tone = chroma(...hand), bright = L(hand), near = (k, f) => { const c = col(k), l = L(c); return dist(chroma(...c), tone) < 0.07 * f && l > (bright * 0.3) / f && l < bright * 2 * f; }, like = (k) => near(k, 1), share = (l) => { const v = all(l); return v.filter(like).length / Math.max(1, v.length); };
  const fore = middle(C, all([FOREARM])), chest = middle(C, all([CHEST, WAIST])), arms = share([FOREARM]) > 0.4 && dist(fore, chest) > dist(fore, hand), legs = share([THIGH]) < 0.6, neck = share([CHEST]) < 0.3, calves = legs && share([CALF]) > 0.3;
  const skin = (k) => { const b = of(k); return b === HAND || (b === FOOT && like(k)) || ((b === FOREARM || b === ARM) && arms && near(k, 1.5)) || ((b === THIGH || b === CALF) && legs && near(k, calves ? 1.8 : 1)) || (b === CHEST && neck && like(k)); }, cloth = (k) => !skin(k);
  const shirt = middle(C, all([CHEST, ARM], cloth)), leg = all([THIGH, CALF], cloth), mids = [shirt, leg.length > 100 ? middle(C, leg) : shirt, middle(C, all([FOOT], cloth))];
  // hips and waist: part of whichever has their colour; a hem over the shoe is still the trousers
  const sums = new Float32Array(T * 4); for (let k = 0; k < N; k++) if (on[k]) { const n = (on[k] - 1) * 4; sums[n] += C[k * 3]; sums[n + 1] += C[k * 3 + 1]; sums[n + 2] += C[k * 3 + 2]; sums[n + 3]++; }
  const own = pieces(s), chests = new Map(); for (let n = 0; n < T; n++) { const id = own[s.index[n * 3]], e = chests.get(id) || [0, 0]; chests.set(id, e); const l = tris[n]; if (l === CHEST || l === ARM || l === FOREARM) e[0]++; else if (l === THIGH || l === CALF) e[1]++; }
  const R = mids.map(root), differ = dist(R[0], R[1]) > 0.12, part = new Uint8Array(T);
  for (let n = 0; n < T; n++) { const q = Math.max(1, sums[n * 4 + 3]), c = root([sums[n * 4] / q, sums[n * 4 + 1] / q, sums[n * 4 + 2] / q]), far = (k) => dist(c, R[k]), [up, down] = chests.get(own[s.index[n * 3]]), l = tris[n]; part[n] = robe && (l === THIGH || l === CALF || l === HIPS || l === WAIST) ? +(up < 5) : l === THIGH || l === CALF ? 1 : l === HIPS || l === WAIST ? +(up > 0 ? differ && far(1) < far(0) * 0.6 : far(1) < far(0) + 0.05) : l === FOOT ? ((down > 4 && far(1) < far(2) + 0.1) || (far(1) < far(2) * 0.6 && [0, 1, 2].every((i) => s.y[s.index[n * 3 + i]] > 0.07)) ? 1 : 2) : 0; }
  const what = new Uint8Array(N); for (let k = 0; k < N; k++) if (on[k] && !skin(k)) what[k] = part[on[k] - 1] + 1; return { what, mids };
}
function body(P, d, a, robe) { const wish = [a.shirt, a.trousers, a.shoes].map(paint), o = [0, 0, 0]; d.plan ||= plan(d.C, d.shape, d.w, d.h, robe); const { what, mids } = d.plan; for (let k = 0; k < what.length; k++) { const c = what[k] && wish[what[k] - 1]; if (!c) continue; shade(o, d.C, k, mids[what[k] - 1], c); for (let j = 0; j < 3; j++) P[k * 4 + j] = byte(o[j]); } }

// ---------- the head. (0.5, 0.35) of its picture is the middle of the face, for everybody
function lashes(P, d, a) { if (!a.hair) return; const l = [], o = [0, 0, 0], c = paint(a.hair); for (let k = 0; k < d.w * d.h; k += 3) if (P[k * 4 + 3] > 128 && lum(d.C[k * 3], d.C[k * 3 + 1], d.C[k * 3 + 2]) > 0.0008) l.push(k); const mid = middle(d.C, l); for (let k = 0; k < d.w * d.h; k++) { shade(o, d.C, k, mid, c); for (let j = 0; j < 3; j++) P[k * 4 + j] = byte(o[j]); } }
const area = (d, x0, y0, x1, y1) => Array.from({ length: 400 }, (_, i) => Math.floor((y0 + ((y1 - y0) * Math.floor(i / 20)) / 19) * (d.h - 1)) * d.w + Math.floor((x0 + ((x1 - x0) * (i % 20)) / 19) * (d.w - 1)));
function head(P, d, a, woman) {
  const kind = woman ? 0 : a.beard, { C, w, h } = d; if (!a.hair && !kind) return;
  const hair = middle(C, [...area(d, 0.03, 0.1, 0.16, 0.24), ...area(d, 0.84, 0.1, 0.97, 0.24)]), skin = middle(C, area(d, 0.42, 0.325, 0.58, 0.355)), from = root(skin), rh = root(hair), way = rh.map((v, i) => v - from[i]), len = Math.max(0.0004, way[0] ** 2 + way[1] ** 2 + way[2] ** 2), mine = paint(a.hair), bristle = (mine || hair).map((v) => v * 0.8), o = [0, 0, 0], c = [0, 0, 0];
  // plaits and the like are pieces of their own, in the lower part of the picture
  if (mine) { d.own ||= pieces(d.shape); d.on ||= spread(d.shape, w, h); } const piece = (k) => (d.on[k] ? d.own[d.shape.index[(d.on[k] - 1) * 3]] : -1), face = mine ? piece(Math.floor((h * 35) / 100) * w + (w >> 1)) : -1;
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const u = (x + 0.5) / w, v = (y + 0.5) / h; if (v > 0.62 && !(u > 0.36 && v > 0.66)) continue; const k = y * w + x; for (let j = 0; j < 3; j++) c[j] = C[k * 3 + j]; let done = false;
    if (mine) {
      const r0 = Math.sqrt(c[0]), r1 = Math.sqrt(c[1]), r2 = Math.sqrt(c[2]); let q;
      if (v > 0.62) { const p = piece(k); q = p >= 0 && p !== face && Math.hypot(r0 - rh[0], r1 - rh[1], r2 - rh[2]) < 0.3 ? 1 : 0; }
      else { const f = ss(0.85, 1.15, Math.hypot((u - 0.5) / 0.14, (v - 0.35) / 0.15)), like = ((r0 - from[0]) * way[0] + (r1 - from[1]) * way[1] + (r2 - from[2]) * way[2]) / len, sure = woman ? 0.8 * ss(0.28, 0.33, Math.abs(u - 0.5)) * (1 - ss(0.26, 0.32, v)) : 0; q = Math.max(ss(0.42, 0.85, like), sure) * f * (1 - ss(0.44, 0.53, v)); }
      if (q > 0) { shade(o, C, k, hair, mine); for (let j = 0; j < 3; j++) c[j] += (o[j] - c[j]) * q; done = true; }
    }
    if (kind > 0 && u >= 0.3 && u < 0.7 && v >= 0.32 && v < 0.56) { let q = beard(kind, u, v);
      if (q > 0) { // hairs run down, a little to the side
        const n = chance(Math.trunc((u + (v - 0.42) * (u - 0.5) * 1.6) * 330), Math.trunc(v * 74)) * 0.65 + chance(Math.trunc(u * 512), Math.trunc(v * 190)) * 0.35; q = kind === 4 ? q * ss(0.35, 0.75, n) : Math.min(1, Math.max(0, q * 1.5 - (1 - q) * n)) * (0.8 + 0.2 * n); q = Math.min(0.96, q); for (let j = 0; j < 3; j++) c[j] += (bristle[j] * (0.35 + 1.25 * n) - c[j]) * q; done = true; } }
    if (done) for (let j = 0; j < 3; j++) P[k * 4 + j] = byte(c[j]);
  }
}

const seen = new Map(); // pictures as the models came, so that they are sent only once
onmessage = ({ data: m }) => {
  let d = seen.get(m.key); if (m.pixels) { if (seen.size > 12) seen.delete(seen.keys().next().value); seen.set(m.key, (d = { w: m.w, h: m.h, P: m.pixels, C: linear(m.pixels), shape: m.shape })); }
  if (!d) return postMessage({ n: m.n, lost: true }); const P = new Uint8ClampedArray(d.P); if (m.type === 'body') body(P, d, m.a, m.robe); else if (m.type === 'head') head(P, d, m.a, m.woman); else lashes(P, d, m.a); postMessage({ n: m.n, pixels: P, w: d.w, h: d.h }, [P.buffer]);
};
