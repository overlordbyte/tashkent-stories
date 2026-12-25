// Runs inside Chrome for pack.mjs: draws the textures, trees and tiles with the browser game's code and sends them back as numbers.
import * as THREE from 'three';
import { createLook, QUALITY } from '/game/look.js';
import { createTrees, createPlanting } from '/game/trees.js';
import { createTiles, Buf } from '/game/tiles.js';
import { streetMaterial } from '/game/street.js';
import { createDetail } from '/game/detail.js';
import { createMilliy, SORI } from '/game/milliy.js';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { box, packIndex, packTown, send as post } from './pack-box.js';

const base = '/public/city/';
const json = (u) => fetch(base + u).then((r) => { if (!r.ok) throw new Error(u); return r.json(); });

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

const LANE = 8192; // on a road the second number of uv is lanes * LANE + metres along it (city.wesl takes it apart)
/** One mesh per part with its own points: position (packed), normal i8x4, colour u8x4 (alpha: surface or facade layer), uv f32x2, index (packed) */
function* split(o, fine = 0.25) {
  for (const p of o.parts) {
    const all = o.parts.length === 1, to = new Int32Array(o.position.length / 3).fill(-1), from = [], ix = new Uint32Array(p.index.length);
    for (let k = 0; k < ix.length; k++) { const v = p.index[k]; if (to[v] < 0) { to[v] = from.length; from.push(v); } ix[k] = to[v]; }
    const lanes = (l) => { if (o.mat !== 'road' && o.mat !== 'deck') return false; if (l % 1) throw new Error('part of a lane'); return l > 0; };
    const n = from.length, P = new Float32Array(n * 3), N = new Int8Array(n * 4), C = new Uint8Array(n * 4), U = new Float32Array(n * 2);
    from.forEach((v, i) => { for (let c = 0; c < 3; c++) { P[i * 3 + c] = o.position[v * 3 + c]; N[i * 4 + c] = o.normal[v * 3 + c]; C[i * 4 + c] = o.color[v * 3 + c]; } C[i * 4 + 3] = o.mat === 'street' ? 255 : Math.round(Math.max(0, o.tuv[v * 3 + 2])); U[i * 2] = o.tuv[v * 3]; U[i * 2 + 1] = o.tuv[v * 3 + 1] + (lanes(o.tuv[v * 3 + 1]) ? LANE * o.tuv[v * 3 + 1] - o.tuv[v * 3 + 1] - Math.min(0, o.tuv[v * 3 + 2]) : 0); });
    yield { mat: o.mat, far: o.far || 0, arrays: [packTown(P, fine), N, C, U, packIndex(ix)] };
  }
}

const model = (g) => { const p = g.attributes.position, n = g.attributes.normal, u = g.attributes.uv, c = g.attributes.color, k = p.count, N = new Int8Array(k * 4), C = new Uint8ClampedArray(k * 4).fill(255), U = new Float32Array(k * 2); // models of trees and lamps, in the same layout
  for (let i = 0; i < k; i++) { N[i * 4] = n.getX(i) * 127; N[i * 4 + 1] = n.getY(i) * 127; N[i * 4 + 2] = n.getZ(i) * 127; if (c) { C[i * 4] = c.getX(i) * 255; C[i * 4 + 1] = c.getY(i) * 255; C[i * 4 + 2] = c.getZ(i) * 255; } if (u) { U[i * 2] = u.getX(i); U[i * 2 + 1] = u.getY(i); } }
  return [new Float32Array(p.array), N, C, U, new Uint16Array(g.index ? g.index.array : Array.from({ length: k }, (_, i) => i))]; };

/** A mesh of three.js as one part of a tile, moved into the tile */
const part = (geo, mat, far, matrix) => {
  const g = geo.clone().applyMatrix4(matrix), n = g.attributes.position.count, c = g.attributes.color, uv = g.attributes.uv, tuv = new Float32Array(n * 3);
  for (let i = 0; i < n; i++) { tuv[i * 3] = uv.getX(i); tuv[i * 3 + 1] = uv.getY(i); tuv[i * 3 + 2] = 255; }
  return { mat, far, parts: [{ index: g.index ? g.index.array : Array.from({ length: n }, (_, i) => i) }], position: g.attributes.position.array, normal: g.attributes.normal.array.map((v) => v * 127), color: c ? c.array.map((v) => Math.min(255, v * 255)) : new Uint8Array(n * 3).fill(255), tuv };
};

/** A picture as three.js hands it to the graphics card: upside down */
const picture = (image, q = 0.93) => { const c = document.createElement('canvas'), g = c.getContext('2d'); c.width = image.width; c.height = image.height; g.scale(1, -1); g.drawImage(image, 0, -image.height); return new Promise((ok) => c.toBlob(ok, 'image/webp', q)); };

/** What is written in the city. One picture for all: the boards of the choyxonas and the letters on buildings. And one for each tile: its street names, as signs.js letters them */
class Plates {
  constructor(tea, letters) {
    this.w = 2048; this.foot = (Math.max(tea.height, 32) + 7) & ~3; this.h = (this.foot + letters.height + 3) & ~3; this.letters = letters;
    this.canvas = document.createElement('canvas'); this.canvas.width = this.w; this.canvas.height = this.h; const g = this.canvas.getContext('2d'); g.drawImage(tea, 40, 0); g.drawImage(letters, 0, this.foot);
  }
  /** A picture with the names of one tile; its first place is the grey of the poles */
  letter(signs) {
    const COLS = 8, w = 256, h = 52, names = [...new Set(signs.flatMap((s) => s[2].map(([n]) => n)))], c = document.createElement('canvas'), g = c.getContext('2d'); this.at = new Map(); this.W = c.width = w * COLS; this.H = c.height = h * Math.ceil((names.length + 1) / COLS); g.fillStyle = '#7f868c'; g.fillRect(0, 0, w, h);
    names.forEach((name, n) => { const i = n + 1, x = (i % COLS) * w, y = Math.floor(i / COLS) * h;
      g.fillStyle = '#e9edf0'; g.fillRect(x, y, w, h); g.fillStyle = '#12418f'; g.fillRect(x + 3, y + 3, w - 6, h - 6); g.fillStyle = '#fff'; g.textAlign = 'center'; g.textBaseline = 'middle';
      let px = 29; do g.font = `600 ${px}px "Golos Text", sans-serif`; while (g.measureText(name).width > w - 18 && (px -= 1) > 12); g.fillText(name, x + w / 2, y + h / 2 + 1, w - 18);
      this.at.set(name, [x / this.W, 1 - (y + h) / this.H, (x + w) / this.W, 1 - y / this.H]); });
    return picture(c, 0.8);
  }
  slot(name) { return this.at.get(name); }
  /** The names on buildings (famous.js) use the letters at the foot of this picture; everything round a letter is a hole */
  names(o) { const tuv = o.tuv.slice(); for (let i = 1; i < tuv.length; i += 3) tuv[i] = 1 - (this.foot + (1 - tuv[i]) * this.letters.height) / this.h; return { ...o, mat: 'plate', tuv }; }
  /** signs: [x, z, [[name, angle], ...]] of one tile */
  mesh(signs) {
    const LONG = 2.1, TALL = LONG * 0.2, P = [], N = [], T = [], K = [], I = [], pole = new THREE.CylinderGeometry(0.035, 0.04, 3.2, 8).translate(0, 1.6, 0), grey = [16 / this.W, 1 - 16 / this.H];
    for (const [X, Z, l] of signs) {
      let b = P.length / 3; const p = pole.attributes; for (let i = 0; i < p.position.count; i++) { P.push(p.position.getX(i) + X, p.position.getY(i), p.position.getZ(i) + Z); N.push(p.normal.getX(i) * 127, p.normal.getY(i) * 127, p.normal.getZ(i) * 127); T.push(...grey, 255); K.push(255, 255, 255); } for (const i of pole.index.array) I.push(b + i);
      l.forEach(([name, a], j) => { const c = Math.cos(a), o = -Math.sin(a), y = 3.0 - j * (TALL + 0.03), [u0, v0, u1, v1] = this.slot(name);
        for (const f of [1, -1]) { b = P.length / 3; const nx = -o * f, nz = c * f; for (const [q, r] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) { const L = (q * f * LONG) / 2; P.push(X + c * L + nx * 0.045, y + (r * TALL) / 2, Z + o * L + nz * 0.045); N.push(nx * 127, 0, nz * 127); T.push(q > 0 ? u1 : u0, r > 0 ? v1 : v0, 255); K.push(255, 255, 255); } I.push(b, b + 1, b + 2, b, b + 2, b + 3); } });
    }
    return { mat: 'names', far: 130, parts: [{ index: I }], position: P, normal: N, color: K, tuv: T };
  }
}

/** `reach`: how many tiles from the middle; `fine`: how many of them with balconies and pipes. `share` of `shares`: which of the tiles this page draws; the first one also sends what all tiles need */
window.pack = async ({ reach, fine, share, shares }) => {
  const send = (name, bytes) => (share && !/^(tile|land|dress|names|wet)\//.test(name) ? null : post(name, bytes));
  const q = { ...QUALITY.high, fac: 1024, tex: 512, radius: 2000 }, meta = await json('meta.json'), models = await json('models.json');
  const canvas = (n, draw) => { const c = document.createElement('canvas'); c.width = c.height = n; draw(c.getContext('2d', { willReadFrequently: true }), n); return c; };
  const noise = await new THREE.TextureLoader().loadAsync(base + 'tex/noise.jpg');
  const uni = { night: { value: 0 }, time: { value: 0 }, wet: { value: 0 }, sunDir: { value: new THREE.Vector3(0, 1, 0) }, sunCol: { value: new THREE.Color() } };
  const look = createLook({ THREE, base, q, noise, uni }); await look.ready;
  for (const [n, t] of [['wall_c', look.U.fC.value], ['wall_n', look.U.fN.value]]) await send(`tex/${n}`, box({ w: t.image.width, h: t.image.height, layers: t.image.depth }, [t.image.data]));

  const renderer = new THREE.WebGLRenderer(), trees = createTrees({ THREE, q, look, uni, renderer, base }); await trees.ready;
  const near = trees.group.children, holder = new THREE.Group(); trees.block({ matrix: new Float32Array(16), color: new Float32Array(3), kd: new Float32Array(1), ball: [0, 0, 0, 1] }, holder);
  const far = holder.children[0];
  const pic = far.material.map.image; await send('tex/leaf_far', box({ w: pic.width, h: pic.height, layers: 1 }, [pic.data]));
  // the one picture of everything that stands along the streets, upside down as WebGL reads it
  await document.fonts.add(await new FontFace('Golos Text', 'url(/windows/assets/GolosText.ttf)', { weight: '400 900' }).load()).ready;
  await send('tex/street.webp', await picture(streetMaterial({ THREE, look, q }).map.image));

  // shop signs and tufts of grass: detail.js keeps its pictures to itself, so one empty wall is drawn to get at them
  let board; const detail = createDetail({ THREE, look, q, mesh: (_, mat) => { board = mat; return new THREE.Mesh(); }, dress: async () => [null, {}] });
  detail.update(0, 0, [{ done: true, near: { '0,0': [] }, i: 0, j: 0, group: holder }]); while (!board) await new Promise((ok) => setTimeout(ok, 5));
  await send('tex/sign.webp', await picture(board.map.image));
  { const { data, width: w, height: h } = detail.grass.material.map.image; await send('tex/grass', box({ w, h, layers: 1 }, [data])); }

  // choyxonas
  const milliy = createMilliy({ THREE, look, q }); milliy.update(0, 0, [{ x: 0, z: 0, heading: 0 }], 0); const house = milliy.group.children[0], name = house.children[0], tea = await json('choyxona.json');
  { const { data, width: w, height: h } = house.material.map.image; await send('tex/tea', box({ w, h, layers: 1 }, [data])); } const plates = new Plates(name.material.map.image, await new THREE.ImageLoader().loadAsync(base + 'tex/letters.webp'));
  { const u = name.geometry.attributes.uv, { width: w, height: h } = name.material.map.image; for (let i = 0; i < u.count; i++) u.setXY(i, (40 + u.getX(i) * w) / plates.w, 1 - ((1 - u.getY(i)) * h) / plates.h); }
  for (let i = 0; i < near.length; i++) await send(`model/tree_${i < 4 ? 0 : 1}_${i % 4}`, box({}, model(near[i].geometry)));
  await send('model/tree_far', box({}, model(far.geometry)));

  // the famous buildings, each standing in its place in the city
  const { scene } = await new GLTFLoader().loadAsync(base + 'landmarks/landmarks.glb'), places = []; scene.updateMatrixWorld(true);
  scene.traverse((m) => { if (m.isMesh) places.push(m); });
  for (const [i, m] of places.entries()) { const g = m.geometry, flat = new THREE.BufferGeometry(); for (const [n, a] of Object.entries(g.attributes)) { const o = new Float32Array(a.count * a.itemSize); for (let k = 0; k < a.count; k++) for (let c = 0; c < a.itemSize; c++) o[k * a.itemSize + c] = a.getComponent(k, c); flat.setAttribute(n, new THREE.BufferAttribute(o, a.itemSize)); } if (g.attributes.position.count > 65535) throw new Error('too many points in ' + m.name); flat.setIndex(g.index); flat.applyMatrix4(m.matrixWorld); await send(`landmark/${i}`, box({}, model(flat))); }

  // models that stand by themselves (the TV tower): a mesh and, where it has one, a picture for each of their materials
  const alone = []; for (const m of models.filter((m) => m.landmark)) { const { scene: o } = await new GLTFLoader().loadAsync(base + m.url), id = m.id, parts = []; o.position.set(m.x, m.y || 0, m.z); o.rotation.y = ((m.rot || 0) * Math.PI) / 180; o.scale.setScalar(m.scale || 1); o.updateMatrixWorld(true); const all = []; o.traverse((q) => { if (q.isMesh) all.push(q); });
    for (const [i, q] of all.entries()) { const g = q.geometry.clone().applyMatrix4(q.matrixWorld), a = q.material; for (const n of Object.keys(g.attributes)) if (!['position', 'normal', 'uv'].includes(n)) g.deleteAttribute(n); const a0 = g.attributes.position, P = new Float32Array(a0.count * 3); for (let k = 0; k < a0.count; k++) for (let c = 0; c < 3; c++) P[k * 3 + c] = a0.getComponent(k, c); g.setAttribute('position', new THREE.BufferAttribute(P, 3)); if (g.attributes.position.count > 65535) throw new Error('too many points in ' + id);
      const p = { colour: a.color.toArray(), rough: a.roughness, metal: a.metalness, glow: a.emissive.toArray().map((v) => v * a.emissiveIntensity), pictures: [!!a.map, !!a.emissiveMap] }; parts.push(p); await send(`alone/${id}/${i}`, box({}, model(g)));
      for (const [n, t] of [['c', a.map], ['e', a.emissiveMap]]) if (t) { const c = document.createElement('canvas'); c.width = t.image.width; c.height = t.image.height; c.getContext('2d').drawImage(t.image, 0, 0); await send(`alone/${id}/${i}_${n}.webp`, await new Promise((ok) => c.toBlob(ok, 'image/webp', 0.93))); } }
    alone.push({ id, x: m.x, z: m.z, parts, solid: (m.solid || []).map(([dx, dz, w]) => { const t = ((m.rot || 0) * Math.PI) / 180; return [m.x + dx * Math.cos(t) + dz * Math.sin(t), m.z - dx * Math.sin(t) + dz * Math.cos(t), w]; }) }); }

  // street lamps and wire poles, as in city.js
  const merge = (list) => { const P = [], N = []; for (const g0 of list) { const g = g0.index ? g0.toNonIndexed() : g0; P.push(...g.attributes.position.array); N.push(...g.attributes.normal.array); } const o = new THREE.BufferGeometry(); o.setAttribute('position', new THREE.Float32BufferAttribute(P, 3)); o.setAttribute('normal', new THREE.Float32BufferAttribute(N, 3)); return o; };
  const arm = (x0, y0, x1, y1, r) => { const L = Math.hypot(x1 - x0, y1 - y0); return new THREE.CylinderGeometry(r, r, L, 6, 1, true).translate(0, L / 2, 0).rotateZ(-Math.atan2(x1 - x0, y1 - y0)).translate(x0, y0, 0); };
  await send('model/lamp', box({}, model(merge([new THREE.CylinderGeometry(0.17, 0.2, 0.9, 8).translate(0, 0.45, 0), new THREE.CylinderGeometry(0.065, 0.12, 8, 8, 1, true).translate(0, 4.6, 0), arm(0, 8.5, 0.5, 9.1, 0.05), arm(0.5, 9.1, 1.4, 9.35, 0.045), arm(1.4, 9.35, 2.1, 9.35, 0.045), new THREE.BoxGeometry(0.75, 0.12, 0.3).translate(2.3, 9.36, 0)]))));
  const mastArm = (s) => [arm(0, 8.1, s * 1.1, 9.5, 0.05), arm(s * 1.1, 9.5, s * 2.5, 9.7, 0.04), arm(0, 9.1, s * 1.1, 9.5, 0.03), new THREE.BoxGeometry(0.7, 0.1, 0.3).translate(s * 2.3, 9.4, 0), new THREE.BoxGeometry(0.55, 0.1, 0.26).translate(s * 1.25, 9.6, 0)]; // the tall lamp of the median
  await send('model/mast', box({}, model(merge([new THREE.CylinderGeometry(0.2, 0.26, 1.1, 8).translate(0, 0.55, 0), new THREE.CylinderGeometry(0.07, 0.14, 8.6, 8, 1, true).translate(0, 5.1, 0), ...mastArm(1), ...mastArm(-1)]))));
  await send('model/post', box({}, model(merge([new THREE.CylinderGeometry(0.1, 0.17, 8.6, 7).translate(0, 4.3, 0), new THREE.BoxGeometry(0.09, 0.11, 1.8).translate(0, 8.1, 0), ...[-0.8, 0, 0.8].map((z) => new THREE.CylinderGeometry(0.04, 0.05, 0.18, 6).translate(0, z ? 8.24 : 8.7, z))]))));

  const plant = createPlanting(THREE), make = createTiles({ T: THREE, q: { ...q, grass: 45 }, TS: meta.ts, names: meta.names, head: [2.3, 8.985, 0], canvas });
  const clear = models.filter((m) => m.clear).map(({ x, z, clear }) => ({ x, z, clear })), have = new Set(meta.tiles.map((t) => t.join('_'))), list = [], P = new THREE.Vector3(), Q = new THREE.Quaternion(), S = new THREE.Vector3();
  for (let i = -reach; i < reach; i++) for (let j = -reach; j < reach; j++) {
    const k = `${i}_${j}`; if (!have.has(k)) continue; list.push(k); if (list.length % shares !== share) continue; const X = i * meta.ts, Z = j * meta.ts, g = make.build({ X, Z, clear }, await json(`tiles/${k}.json`)); let s; do s = g.next(); while (!s.done); const r = s.value;
    const meshes = [], arrays = [], put = (o) => { for (const m of split(o)) { meshes.push({ mat: m.mat, far: m.far, at: arrays.length }); arrays.push(...m.arrays); } };
    const by = (n) => r.out.filter((o) => o.kind === 'mesh' && o.mat === n), layers = new Layers(); for (const n of ['area', 'water', 'road', 'mark']) for (const o of by(n)) layers.put(o);
    for (const o of r.out) if (o.kind === 'mesh') put(o.mat === 'letters' ? plates.names(o) : o);
    if (r.signs.length) { await send(`names/${k}.webp`, await plates.letter(r.signs)); put(plates.mesh(r.signs)); }
    const walls = [...r.walls.rec]; if (walls.length % 6) throw new Error('a wall is no longer six numbers'); for (const s of tea) if (Math.floor(s.x / meta.ts) === i && Math.floor(s.z / meta.ts) === j) { // as teaWalls() in city.js
      const at = new THREE.Matrix4().makeRotationY(s.heading).setPosition(s.x - X, 0, s.z - Z), to = (x, z) => [s.x + x * Math.cos(s.heading) + z * Math.sin(s.heading), s.z - x * Math.sin(s.heading) + z * Math.cos(s.heading)];
      put(part(house.geometry, 'tea', 260, at)); put(part(name.geometry, 'plate', 260, at.clone().multiply(new THREE.Matrix4().makeTranslation(...name.position.toArray()))));
      for (const [x, z, a, b, h] of [[0, 0, SORI.half, SORI.half, SORI.top], [0, 0, ...SORI.table], ...milliy.solids]) { const p = [to(x - a, z - b), to(x + a, z - b), to(x + a, z + b), to(x - a, z + b)]; p.forEach((e, n) => walls.push(...e, ...p[(n + 1) % 4], h, 0)); }
    }
    // points under water, a metre apart, as rows: z, first x, last x (shared/src/water.rs). A street at ground level covers it
    { const rows = new Map(), flat = []; for (let n = 0; n < r.roads.rec.length; n += 10) { const w = r.roads.rec.subarray(n, n + 10); if (w[2] < 0.3 || w[5] < 0.3) flat.push(w); }
      for (const o of by('water')) for (const { index } of o.parts) for (let n = 0; n < index.length; n += 3) {
        const [a, b, c] = [0, 1, 2].map((e) => [o.position[index[n + e] * 3] + X, o.position[index[n + e] * 3 + 2] + Z]), xs = [a[0], b[0], c[0]], zs = [a[1], b[1], c[1]], side = (p, q, x, z) => (q[0] - p[0]) * (z - p[1]) - (q[1] - p[1]) * (x - p[0]);
        for (let z = Math.floor(Math.min(...zs)); z <= Math.ceil(Math.max(...zs)); z++) for (let x = Math.floor(Math.min(...xs)); x <= Math.ceil(Math.max(...xs)); x++) { const s = [side(a, b, x, z), side(b, c, x, z), side(c, a, x, z)]; if (s.every((v) => v >= 0) || s.every((v) => v <= 0)) { let l = rows.get(z); if (!l) rows.set(z, (l = new Set())); l.add(x); } }
      }
      for (const w of flat) { const dx = w[3] - w[0], dz = w[4] - w[1], far = w[6] / 2 + (w[7] >= 3 && w[7] < 6 ? 2.8 : 0.4); // paving goes with proper streets
        for (let z = Math.floor(Math.min(w[1], w[4]) - far); z <= Math.max(w[1], w[4]) + far; z++) { const l = rows.get(z); if (l) for (const x of l) { if (x < Math.min(w[0], w[3]) - far || x > Math.max(w[0], w[3]) + far) continue; const u = Math.min(1, Math.max(0, ((x - w[0]) * dx + (z - w[1]) * dz) / (dx * dx + dz * dz || 1e-6))); if (w[2] + (w[5] - w[2]) * u < 0.3 && Math.hypot(x - w[0] - dx * u, z - w[1] - dz * u) < far) l.delete(x); } } }
      const wet = []; for (const [z, l] of rows) { let at = null, was; for (const x of [...l].sort((p, q) => p - q)) { if (at === null) at = x; else if (x !== was + 1) { wet.push(z, at, was); at = x; } was = x; } if (at !== null) wet.push(z, at, was); }
      if (wet.length) await send(`wet/${k}`, box({}, [new Float32Array(wet)])); }
    const lawn = new Uint8Array(r.green.length / 8); r.green.forEach((v, n) => { if (v) lawn[n >> 3] |= 1 << (n & 7); }); // where tufts of grass grow: 600 x 600 squares
    const dress = [], sent = []; if (Math.max(Math.abs(i + 0.5), Math.abs(j + 0.5)) < fine) for (const cell of Object.values(r.near)) { const [w, shop] = make.dress(cell); if (!w && !shop) continue; const both = [w, shop].map((o) => (o ? [...split(o, 2)][0].arrays : [])), b = (w || shop).parts[0].ball; sent.push(send(`dress/${k}/${dress.length}`, box({ walls: !!w, sign: !!shop }, both.flat()))); dress.push([b[0], b[2], b[3]]); if (sent.length > 40) await Promise.all(sent.splice(0)); } // balconies and pipes: each square by itself, loaded only when the player is near
    await Promise.all(sent);
    const many = (what) => { const a = []; for (const o of r.out) if (o.kind === 'many' && o.what === what) for (let n = 0; n < o.matrix.length; n += 16) a.push(o.matrix[n + 12], o.matrix[n + 14], Math.atan2(o.matrix[n + 8], o.matrix[n]), Math.round(o.matrix[n + 13] * 100) / 100); return new Float32Array(a); };
    const wire = r.out.filter((o) => o.kind === 'wire').map((o) => o.p), wires = new Float32Array(wire.reduce((a, b) => a + b.length, 0)); { let o = 0; for (const w of wire) { wires.set(w, o); o += w.length; } }
    const T = []; for (const b of r.trees) for (let e = 0; e < b.pts.length; e += 3) { const [x, z, seed] = b.pts.subarray(e, e + 3); plant.place(x, z, seed).decompose(P, Q, S); const c = plant.tint(seed), sh = plant.SHAPE[plant.kind(seed)]; T.push(x, z, (seed * 1.7) % (Math.PI * 2), S.x, S.y, plant.kind(seed), c.r, c.g, c.b, sh.r * 1.45, sh.h * 1.08); } // place() and tint() of trees.js
    const things = []; for (let e = 0; e < r.posts.rec.length; e += 5) { const p = r.posts.rec.slice(e, e + 5); if (![5, 9, 8.6].some((h) => Math.abs(p[3] - h) < .01)) things.push(...p); } // posts.rs itself plants trees (5 m), lamps (9 m) and wire poles (8.6 m)
    for (const [x, z] of r.signs) things.push(x + X, z + Z, .04, 3.2, 4); // names of the streets
    // what is felt and what stands there by itself, so that a place can be stood on before it is drawn
    await send(`land/${k}`, box({ x: X, z: Z }, [new Float32Array(walls), r.roads.rec, many('lamp'), many('mast'), many('post'), new Float32Array(T), lawn, new Float32Array(things)]));
    await send(`tile/${k}`, box({ meshes, dress, wires: arrays.push(wires) - 1 }, arrays));
    console.log(k, meshes.length, 'meshes,', T.length / 11, 'trees,', layers.most, 'ground steps');
  }
  await send('tex/plate.webp', await picture(plates.canvas));
  await send('meta', new TextEncoder().encode(JSON.stringify({ ts: meta.ts, tiles: list, names: meta.names, landmarks: places.length, alone })));
};
