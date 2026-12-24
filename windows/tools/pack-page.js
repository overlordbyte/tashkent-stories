// Runs inside Chrome for pack.mjs: draws the textures, trees and tiles with the browser game's code and sends them back as numbers.
import * as THREE from 'three';
import { createLook, QUALITY } from '/game/look.js';
import { createTrees, createPlanting } from '/game/trees.js';
import { createTiles, Buf } from '/game/tiles.js';

const base = '/public/city/', send = (name, bytes) => fetch('/?name=' + encodeURIComponent(name), { method: 'POST', body: bytes });
const json = (u) => fetch(base + u).then((r) => { if (!r.ok) throw new Error(u); return r.json(); });

/** A list of number arrays behind a JSON header: [u32 header length][header][arrays, each starting at a multiple of 4] */
function box(head, arrays) {
  let at = 0; const where = arrays.map((a) => { const o = at; at += (a.byteLength + 3) & ~3; return [o, a.byteLength]; });
  let h = new TextEncoder().encode(JSON.stringify({ ...head, arrays: where })); const pad = (4 - (h.length % 4)) % 4; if (pad) { const p = new Uint8Array(h.length + pad).fill(32); p.set(h); h = p; }
  const out = new Uint8Array(4 + h.length + at); new DataView(out.buffer).setUint32(0, h.length, true); out.set(h, 4);
  arrays.forEach((a, i) => out.set(new Uint8Array(a.buffer, a.byteOffset, a.byteLength), 4 + h.length + where[i][0])); return out;
}

// ---------- ground layers. The browser paints them over each other at one height; with a depth buffer each needs its own height.
// Every separate piece gets the lowest step (half a millimetre) that is above all earlier pieces it touches; neighbours of equal colour only need a different one.
const STEP = 0.0005;
function pieces(m) {
  const up = new Int32Array(m.position.length / 3).map((_, i) => i), find = (i) => { while (up[i] !== i) i = up[i] = up[up[i]]; return i; };
  for (const { index } of m.parts) for (let k = 0; k < index.length; k += 3) { const a = find(index[k]), b = find(index[k + 1]), c = find(index[k + 2]), l = Math.min(a, b, c); up[a] = up[b] = up[c] = l; }
  const list = new Map(); for (let i = 0; i < up.length; i++) { const r = find(i); let p = list.get(r); if (!p) list.set(r, (p = { v: [], x0: 1e9, x1: -1e9, z0: 1e9, z1: -1e9, c: '' })); p.v.push(i); const x = m.position[i * 3], z = m.position[i * 3 + 2]; if (x < p.x0) p.x0 = x; if (x > p.x1) p.x1 = x; if (z < p.z0) p.z0 = z; if (z > p.z1) p.z1 = z; }
  for (const [r, p] of list) p.c = [m.color[r * 3], m.color[r * 3 + 1], m.color[r * 3 + 2], m.tuv[r * 3 + 2]].join();
  return [...list.values()];
}
class Layers {
  constructor() { this.cells = new Map(); this.most = 0; }
  put(m, tall = 63) {
    const G = 25;
    for (const p of pieces(m)) {
      const keys = []; for (let i = Math.floor(p.x0 / G); i <= Math.floor(p.x1 / G); i++) for (let j = Math.floor(p.z0 / G); j <= Math.floor(p.z1 / G); j++) keys.push(i * 10007 + j);
      const same = new Set(); let low = 0;
      for (const k of keys) for (const o of this.cells.get(k) || []) if (o.x0 < p.x1 && o.x1 > p.x0 && o.z0 < p.z1 && o.z1 > p.z0) { if (o.m === m && o.c === p.c) same.add(o.s); else if (o.s > low) low = o.s; }
      let s = low + 1; while (same.has(s) && s < tall) s++; p.s = Math.min(s, tall); p.m = m; if (p.s > this.most) this.most = p.s;
      for (const k of keys) { const a = this.cells.get(k); if (a) a.push(p); else this.cells.set(k, [p]); }
      for (const i of p.v) m.position[i * 3 + 1] += p.s * STEP;
    }
  }
}

// Numbers that hardly change from one point to the next pack far smaller: differences, small numbers first, equal bytes side by side.
const planes = (u) => { const n = u.length, b = new Uint8Array(n * 4); for (let i = 0; i < n; i++) for (let k = 0; k < 4; k++) b[k * n + i] = u[i] >>> (k * 8); return b; };
const packPlaces = (P) => { const u = new Uint32Array(P.length), was = [0, 0, 0]; for (let i = 0; i < P.length; i++) { const v = Math.round(P[i] * 4000), d = v - was[i % 3]; was[i % 3] = v; u[i] = (d << 1) ^ (d >> 31); } return planes(u); }; // quarter millimetres
const packIndex = (ix) => { const u = new Uint32Array(ix.length); let top = 0; for (let i = 0; i < ix.length; i++) { u[i] = top - ix[i]; if (ix[i] === top) top++; } return planes(u); };

/** One mesh per part with its own points: position (packed), normal i8x4, colour u8x4 (alpha: surface or facade layer), uv f32x2, index (packed) */
function* split(o) {
  for (const p of o.parts) {
    const all = o.parts.length === 1, to = new Int32Array(o.position.length / 3).fill(-1), from = [], ix = new Uint32Array(p.index.length);
    for (let k = 0; k < ix.length; k++) { const v = p.index[k]; if (to[v] < 0) { to[v] = from.length; from.push(v); } ix[k] = to[v]; }
    const n = from.length, P = new Float32Array(n * 3), N = new Int8Array(n * 4), C = new Uint8Array(n * 4), U = new Float32Array(n * 2);
    from.forEach((v, i) => { for (let c = 0; c < 3; c++) { P[i * 3 + c] = o.position[v * 3 + c]; N[i * 4 + c] = o.normal[v * 3 + c]; C[i * 4 + c] = o.color[v * 3 + c]; } C[i * 4 + 3] = Math.round(o.tuv[v * 3 + 2]); U[i * 2] = o.tuv[v * 3]; U[i * 2 + 1] = o.tuv[v * 3 + 1]; });
    yield { mat: o.mat, far: o.far || 0, arrays: [packPlaces(P), N, C, U, packIndex(ix)] };
  }
}

const model = (g) => { const p = g.attributes.position, n = g.attributes.normal, u = g.attributes.uv, c = g.attributes.color, k = p.count, N = new Int8Array(k * 4), C = new Uint8ClampedArray(k * 4).fill(255), U = new Float32Array(k * 2); // models of trees and lamps, in the same layout
  for (let i = 0; i < k; i++) { N[i * 4] = n.getX(i) * 127; N[i * 4 + 1] = n.getY(i) * 127; N[i * 4 + 2] = n.getZ(i) * 127; if (c) { C[i * 4] = c.getX(i) * 255; C[i * 4 + 1] = c.getY(i) * 255; C[i * 4 + 2] = c.getZ(i) * 255; } if (u) { U[i * 2] = u.getX(i); U[i * 2 + 1] = u.getY(i); } }
  return [new Float32Array(p.array), N, C, U, new Uint16Array(g.index ? g.index.array : Array.from({ length: k }, (_, i) => i))]; };

window.pack = async (reach) => {
  const q = { ...QUALITY.high, fac: 1024, tex: 512, radius: 2000 }, meta = await json('meta.json'), models = await json('models.json');
  const canvas = (n, draw) => { const c = document.createElement('canvas'); c.width = c.height = n; draw(c.getContext('2d', { willReadFrequently: true }), n); return c; };
  const noise = await new THREE.TextureLoader().loadAsync(base + 'tex/noise.jpg');
  const uni = { night: { value: 0 }, time: { value: 0 }, wet: { value: 0 }, sunDir: { value: new THREE.Vector3(0, 1, 0) }, sunCol: { value: new THREE.Color() } };
  const look = createLook({ THREE, base, q, noise, uni }); await look.ready;
  for (const [n, t] of [['wall_c', look.U.fC.value], ['wall_n', look.U.fN.value]]) await send(`tex/${n}`, box({ w: t.image.width, h: t.image.height, layers: t.image.depth }, [t.image.data]));

  const renderer = new THREE.WebGLRenderer(), trees = createTrees({ THREE, q, look, uni, renderer });
  const near = trees.group.children, holder = new THREE.Group(); trees.block({ matrix: new Float32Array(16), color: new Float32Array(3), kd: new Float32Array(1), ball: [0, 0, 0, 1] }, holder);
  const far = holder.children[0];
  for (const [n, t] of [['leaf', near[0].material.map], ['leaf_far', far.material.map]]) await send(`tex/${n}`, box({ w: t.image.width, h: t.image.height, layers: 1 }, [t.image.data]));
  for (let i = 0; i < near.length; i++) await send(`model/tree_${i < 4 ? 0 : 1}_${i % 4}`, box({}, model(near[i].geometry)));
  await send('model/tree_far', box({}, model(far.geometry)));

  // street lamps and wire poles, as in city.js
  const merge = (list) => { const P = [], N = []; for (const g0 of list) { const g = g0.index ? g0.toNonIndexed() : g0; P.push(...g.attributes.position.array); N.push(...g.attributes.normal.array); } const o = new THREE.BufferGeometry(); o.setAttribute('position', new THREE.Float32BufferAttribute(P, 3)); o.setAttribute('normal', new THREE.Float32BufferAttribute(N, 3)); return o; };
  const arm = (x0, y0, x1, y1, r) => { const L = Math.hypot(x1 - x0, y1 - y0); return new THREE.CylinderGeometry(r, r, L, 6, 1, true).translate(0, L / 2, 0).rotateZ(-Math.atan2(x1 - x0, y1 - y0)).translate(x0, y0, 0); };
  await send('model/lamp', box({}, model(merge([new THREE.CylinderGeometry(0.17, 0.2, 0.9, 8).translate(0, 0.45, 0), new THREE.CylinderGeometry(0.065, 0.12, 8, 8, 1, true).translate(0, 4.6, 0), arm(0, 8.5, 0.5, 9.1, 0.05), arm(0.5, 9.1, 1.4, 9.35, 0.045), arm(1.4, 9.35, 2.1, 9.35, 0.045), new THREE.BoxGeometry(0.75, 0.12, 0.3).translate(2.3, 9.36, 0)]))));
  const mastArm = (s) => [arm(0, 8.1, s * 1.1, 9.5, 0.05), arm(s * 1.1, 9.5, s * 2.5, 9.7, 0.04), arm(0, 9.1, s * 1.1, 9.5, 0.03), new THREE.BoxGeometry(0.7, 0.1, 0.3).translate(s * 2.3, 9.4, 0), new THREE.BoxGeometry(0.55, 0.1, 0.26).translate(s * 1.25, 9.6, 0)]; // the tall lamp of the median
  await send('model/mast', box({}, model(merge([new THREE.CylinderGeometry(0.2, 0.26, 1.1, 8).translate(0, 0.55, 0), new THREE.CylinderGeometry(0.07, 0.14, 8.6, 8, 1, true).translate(0, 5.1, 0), ...mastArm(1), ...mastArm(-1)]))));
  await send('model/post', box({}, model(merge([new THREE.CylinderGeometry(0.1, 0.17, 8.6, 7).translate(0, 4.3, 0), new THREE.BoxGeometry(0.09, 0.11, 1.8).translate(0, 8.1, 0), ...[-0.8, 0, 0.8].map((z) => new THREE.CylinderGeometry(0.04, 0.05, 0.18, 6).translate(0, z ? 8.24 : 8.7, z))]))));

  const plant = createPlanting(THREE), make = createTiles({ T: THREE, q: { ...q, grass: 0 }, TS: meta.ts, names: meta.names, head: [2.3, 8.985, 0], canvas });
  const clear = models.filter((m) => m.clear).map(({ x, z, clear }) => ({ x, z, clear })), have = new Set(meta.tiles.map((t) => t.join('_'))), list = [], P = new THREE.Vector3(), Q = new THREE.Quaternion(), S = new THREE.Vector3();
  for (let i = -reach; i < reach; i++) for (let j = -reach; j < reach; j++) {
    const k = `${i}_${j}`; if (!have.has(k)) continue; const X = i * meta.ts, Z = j * meta.ts, g = make.build({ X, Z, clear }, await json(`tiles/${k}.json`)); let s; do s = g.next(); while (!s.done); const r = s.value;
    const meshes = [], arrays = [], put = (o) => { for (const m of split(o)) { meshes.push({ mat: m.mat, far: m.far, at: arrays.length }); arrays.push(...m.arrays); } };
    const by = (n) => r.out.filter((o) => o.kind === 'mesh' && o.mat === n), layers = new Layers(); for (const n of ['area', 'water', 'road', 'mark']) for (const o of by(n)) layers.put(o);
    for (const o of r.out) if (o.kind === 'mesh') put(o);
    const dress = [], sent = []; for (const cell of Object.values(r.near)) { const [w] = make.dress(cell); if (!w) continue; const [m] = [...split(w)], b = w.parts[0].ball; sent.push(send(`dress/${k}/${dress.length}`, box({}, m.arrays))); dress.push([b[0], b[2], b[3]]); if (sent.length > 40) await Promise.all(sent.splice(0)); } // balconies and pipes: each square by itself, loaded only when the player is near
    await Promise.all(sent);
    const many = (what) => { const a = []; for (const o of r.out) if (o.kind === 'many' && o.what === what) for (let n = 0; n < o.matrix.length; n += 16) a.push(o.matrix[n + 12], o.matrix[n + 14], Math.atan2(o.matrix[n + 8], o.matrix[n])); return new Float32Array(a); };
    const wire = r.out.filter((o) => o.kind === 'wire').map((o) => o.p), wires = new Float32Array(wire.reduce((a, b) => a + b.length, 0)); { let o = 0; for (const w of wire) { wires.set(w, o); o += w.length; } }
    const T = []; for (const b of r.trees) for (let e = 0; e < b.pts.length; e += 3) { const [x, z, seed] = b.pts.subarray(e, e + 3); plant.place(x, z, seed).decompose(P, Q, S); const c = plant.tint(seed), sh = plant.SHAPE[plant.kind(seed)]; T.push(x, z, (seed * 1.7) % (Math.PI * 2), S.x, S.y, plant.kind(seed), c.r, c.g, c.b, sh.r * 1.45, sh.h * 1.08); } // place() and tint() of trees.js
    const named = { lamps: arrays.push(many('lamp')) - 1, posts: arrays.push(many('post')) - 1, masts: arrays.push(many('mast')) - 1, wires: arrays.push(wires) - 1, trees: arrays.push(new Float32Array(T)) - 1, walls: arrays.push(r.walls.rec) - 1, roads: arrays.push(r.roads.rec) - 1 };
    await send(`tile/${k}`, box({ x: X, z: Z, meshes, dress, ...named }, arrays)); list.push(k);
    console.log(k, meshes.length, 'meshes,', T.length / 11, 'trees,', layers.most, 'ground steps');
  }
  await send('meta', new TextEncoder().encode(JSON.stringify({ ts: meta.ts, tiles: list, names: meta.names })));
};
