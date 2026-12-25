// Tashkent city streamer. Metres, Y up, x = east, z = south, origin = Amir Temur square.
// createCity({THREE, scene, base, quality, renderer, GLTFLoader}) -> see the returned object at the bottom.
import { QUALITY, HOURS, DAWN, DUSK, patchHaze, createLook } from './look.js';
import { createTrees } from './trees.js';
import { createDetail } from './detail.js';
import { createMilliy, SORI } from './milliy.js';
import { createSigns } from './signs.js';
import { createLandmarks } from './landmarks.js';
import { streetMaterial } from './street.js';
import { Buf, Grid, G1, G2, edge, createTiles } from './tiles.js';
import { Water } from './water.js';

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

  const noise = new THREE.TextureLoader().load(base + 'tex/noise.jpg');
  noise.wrapS = noise.wrapT = THREE.RepeatWrapping; noise.anisotropy = 8;

  // ---------- materials
  const look = createLook({ THREE, base, q, noise, uni }), bMat = look.walls, flat = look.flat;
  const mGround = flat(0, { vertexColors: false, color: '#8c8472' }), mArea = flat(1), mWater = flat(2), mRoad = flat(3), mMark = flat(3.5);
  const mBed = new THREE.MeshBasicMaterial({ colorWrite: false }); // the ground's depth, for contact shadows and to hide the sky behind it
  const mDeck = flat(4, { depthWrite: true, side: THREE.DoubleSide });
  const mDeckLine = flat(5, { depthWrite: true, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -6 }), mKerb = flat(6, { depthWrite: true });
  const mLamp = new THREE.MeshStandardMaterial({ color: '#b4b8b9', roughness: 0.6, metalness: 0.2 }), mPole = new THREE.MeshStandardMaterial({ color: '#8f8a80', roughness: 0.95 }), mWire = new THREE.LineBasicMaterial({ color: '#1d1d1f' });
  const mStreet = streetMaterial({ THREE, look, q });
  const mLetters = new THREE.MeshStandardMaterial({ map: new THREE.TextureLoader().load(base + 'tex/letters.webp'), vertexColors: true, roughness: 0.5, metalness: 0, alphaTest: 0.36 }); mLetters.map.anisotropy = 8; // names on the buildings, a little lit at night
  mLetters.onBeforeCompile = (s) => { s.uniforms.night = uni.night; s.fragmentShader = s.fragmentShader.replace('#include <common>', '#include <common>\nuniform float night;').replace('#include <emissivemap_fragment>', 'totalEmissiveRadiance += diffuseColor.rgb * night * .7;'); };
  const mBulb = new THREE.MeshBasicMaterial({ color: '#fff' });
  // the pool of light under a lamp: what is drawn there already, times (1 + this), so that asphalt stays dark asphalt with its cracks and lines and does not turn to sand
  scene.userData.plain = !q.post; const mGlow = new THREE.MeshBasicMaterial({ color: '#000', transparent: true, depthWrite: false, blending: THREE.CustomBlending, blendSrc: THREE.DstColorFactor, blendDst: THREE.OneFactor, toneMapped: false, fog: false,
    map: new THREE.CanvasTexture(canvas(64, (g) => { const r = g.createRadialGradient(32, 32, 0, 32, 32, 32); r.addColorStop(0, '#999'); r.addColorStop(0.4, '#444'); r.addColorStop(1, '#000'); g.fillStyle = r; g.fillRect(0, 0, 64, 64); })) });

  // ---------- meshes from the numbers of tiles.js
  const V = (a) => new THREE.Vector3(a[0], a[1], a[2]), ball = (a) => new THREE.Sphere(V(a), a[3]), once = (a) => a.onUpload(function () { this.array = null; }); // the graphics card has its copy; places stay, bullets ask for them
  function* meshes(r, mat, parent, uv, all = true) { // yields the bytes that the next frame has to send to the graphics card
    const free = mat === mStreet ? (a) => a : once; // a street thing that is knocked over is cut out of its mesh, see fell()
    const A = { position: new THREE.BufferAttribute(r.position, 3), normal: free(new THREE.BufferAttribute(r.normal, 3, true)), color: free(new THREE.BufferAttribute(r.color, 3, true)) };
    if (uv) A.uv = new THREE.BufferAttribute(r.tuv.filter((_, i) => i % 3 < 2), 2); else A.tuv = once(new THREE.BufferAttribute(r.tuv, 3));
    for (const p of r.parts) {
      const g = new THREE.BufferGeometry(); for (const n in A) g.setAttribute(n, A[n]); g.setIndex(new THREE.BufferAttribute(p.index, 1)); g.boundingSphere = ball(p.ball);
      const m = new THREE.Mesh(g, mat); m.matrixAutoUpdate = false; m.receiveShadow = true; if (mat.userData.order < 4) m.renderOrder = 10 - mat.userData.order; m.visible = all; parent.add(m); m.matrixWorld.copy(parent.matrixWorld); yield m;
    }
  }
  const mesh = (r, mat, parent, uv) => meshes(r, mat, parent, uv).next().value;

  // ---------- trees and lamps
  const trees = createTrees({ THREE, q, look, uni, renderer, base }), detail = createDetail({ THREE, look, q, mesh, dress(near, t) { const fronts = models.filter((m) => m.wide).map((m) => ({ x: m.x - t.X, z: m.z - t.Z, wide: m.wide })); return crew ? crew.work({ near, fronts }) : Promise.resolve().then(() => mine().dress(near, fronts)); } });
  scene.add(trees.group); if (detail.grass) scene.add(detail.grass);
  const merge = (list) => { const P = [], N = []; for (const g0 of list) { const g = g0.index ? g0.toNonIndexed() : g0; P.push(...g.attributes.position.array); N.push(...g.attributes.normal.array); } const o = new THREE.BufferGeometry(); o.setAttribute('position', new THREE.Float32BufferAttribute(P, 3)); o.setAttribute('normal', new THREE.Float32BufferAttribute(N, 3)); return o; };
  const arm = (x0, y0, x1, y1, r) => { const L = Math.hypot(x1 - x0, y1 - y0); return new THREE.CylinderGeometry(r, r, L, 6, 1, true).translate(0, L / 2, 0).rotateZ(-Math.atan2(x1 - x0, y1 - y0)).translate(x0, y0, 0); };
  const poleGeo = merge([new THREE.CylinderGeometry(0.17, 0.2, 0.9, 8).translate(0, 0.45, 0), new THREE.CylinderGeometry(0.065, 0.12, 8, 8, 1, true).translate(0, 4.6, 0), arm(0, 8.5, 0.5, 9.1, 0.05), arm(0.5, 9.1, 1.4, 9.35, 0.045), arm(1.4, 9.35, 2.1, 9.35, 0.045), new THREE.BoxGeometry(0.75, 0.12, 0.3).translate(2.3, 9.36, 0)]), bulbGeo = new THREE.BoxGeometry(0.6, 0.03, 0.22).translate(2.3, 9.285, 0);
  // the tall lamp of the median: two arms that rise in a V and carry two heads each
  const mastArm = (s) => [arm(0, 8.1, s * 1.1, 9.5, 0.05), arm(s * 1.1, 9.5, s * 2.5, 9.7, 0.04), arm(0, 9.1, s * 1.1, 9.5, 0.03), new THREE.BoxGeometry(0.7, 0.1, 0.3).translate(s * 2.3, 9.4, 0), new THREE.BoxGeometry(0.55, 0.1, 0.26).translate(s * 1.25, 9.6, 0)], mastGeo = merge([new THREE.CylinderGeometry(0.2, 0.26, 1.1, 8).translate(0, 0.55, 0), new THREE.CylinderGeometry(0.07, 0.14, 8.6, 8, 1, true).translate(0, 5.1, 0), ...mastArm(1), ...mastArm(-1)]);
  const postGeo = merge([new THREE.CylinderGeometry(0.1, 0.17, 8.6, 7).translate(0, 4.3, 0), new THREE.BoxGeometry(0.09, 0.11, 1.8).translate(0, 8.1, 0), ...[-0.8, 0, 0.8].map((z) => new THREE.CylinderGeometry(0.04, 0.05, 0.18, 6).translate(0, z ? 8.24 : 8.7, z))]);
  const glowGeo = new THREE.PlaneGeometry(28, 28).rotateX(-Math.PI / 2).translate(4, 0, 0);
  const S = new THREE.Vector3(), T = new THREE.Vector3();

  // Choyxonas (choyxona.json): { x, z, heading, name }, see milliy.js for the axes
  let tea = []; const milliy = createMilliy({ THREE, look, q }); scene.add(milliy.group);
  const signs = createSigns({ THREE, q }); scene.add(signs.group);
  function teaWalls(t) { for (const s of tea) if (Math.floor(s.x / TS) === t.i && Math.floor(s.z / TS) === t.j) { const c = Math.cos(s.heading), n = Math.sin(s.heading), at = (x, z) => [s.x + x * c + z * n - t.X, s.z - x * n + z * c - t.Z]; for (const [x, z, a, b, h] of [[0, 0, SORI.half, SORI.half, SORI.top], [0, 0, ...SORI.table], ...milliy.solids]) { const p = [at(x - a, z - b), at(x + a, z - b), at(x + a, z + b), at(x - a, z + b)]; p.forEach((e, i) => { const f = p[(i + 1) % 4]; edge(t, e[0], e[1], f[0], f[1], h); }); } } }
  const teaFloor = (x, z) => { for (const s of tea) { const dx = x - s.x, dz = z - s.z; if (dx * dx + dz * dz > 40) continue; const c = Math.cos(s.heading), n = Math.sin(s.heading), X = dx * c - dz * n, Z = dx * n + dz * c; if (Math.abs(Z) < SORI.half && Math.abs(X) < SORI.half || Math.abs(Z - 0.2) < SORI.half && Math.abs(X - 3.7) < SORI.half) return SORI.top; } return 0; };
  const places = createLandmarks({ THREE, GLTFLoader, base, parent: root, uni, shadows, radius });
  let version = 0;
  const bare = []; // where plugins laid something flat and no blade may stick through: { x, z, r }
  const green = (x, z) => { for (const b of bare) if ((x - b.x) ** 2 + (z - b.z) ** 2 < b.r * b.r) return false; const t = tiles.get(Math.floor(x / TS) + '_' + Math.floor(z / TS)); if (!t?.green) return false; const k = 600 / TS; if (t.green[Math.floor((z - t.Z) * k) * 600 + Math.floor((x - t.X) * k)] !== 1) return false; const a = x - t.X, b = z - t.Z; if (a > 14 && b > 14 && a < TS - 14 && b < TS - 14) return true; let ok = true; near(x, z, (r, d) => { if (d < r[6] / 2 + (r[7] > 2 ? 2.8 : 0.9)) ok = false; }); return ok; }; // at the seam the streets of the next tile count too

  // ---------- a finished tile becomes meshes, a little in every frame
  const MAT = { area: mArea, water: mWater, road: mRoad, mark: mMark, kerb: mKerb, deck: mDeck, deckLine: mDeckLine, walls: bMat, street: mStreet, letters: mLetters }, MANY = { post: [postGeo, mPole, 1], lamp: [poleGeo, mLamp, 1], mast: [mastGeo, mLamp, 1], bulb: [bulbGeo, mBulb], glow: [glowGeo, mGlow] };
  const HEAD = (() => { bulbGeo.computeBoundingBox(); const c = bulbGeo.boundingBox.getCenter(new THREE.Vector3()); return [c.x, c.y - 0.3, c.z]; })();
  function* attach(t, r) {
    const g = t.group, cell = (m, b, far) => { m.visible = false; t.cells.push({ m, x: b[0] + t.X, z: b[2] + t.Z, far: far + b[3] }); };
    root.add(g);
    for (const o of r.out) {
      if (o.kind === 'mesh') { let i = 0; for (const m of meshes(o, MAT[o.mat], g, o.mat === 'street' || o.mat === 'letters')) { const b = o.parts[i++]; if (o.far) cell(m, b.ball, o.far); if (o.mat === 'deck' || o.mat === 'walls') m.castShadow = shadows; } yield o.position.length / 3 * 31; }
      else if (o.kind === 'many') { const [geo, mat, cast] = MANY[o.what], m = new THREE.InstancedMesh(geo, mat, 0); m.count = o.matrix.length / 16; m.instanceMatrix = new THREE.InstancedBufferAttribute(o.matrix, 16); m.boundingSphere = ball(o.ball); m.matrixAutoUpdate = false; m.castShadow = !!cast && shadows; g.add(m); m.matrixWorld.copy(g.matrixWorld);
        if (o.far) cell(m, o.ball, o.far); else { m.renderOrder = -5; m.visible = uni.night.value > 0.2; t.glow = m; } }
      else if (o.kind === 'trees') { trees.block(o, g); yield o.matrix.byteLength; }
      else if (o.kind === 'wire') { const w = new THREE.BufferGeometry(); w.setAttribute('position', new THREE.BufferAttribute(o.p, 3)); const m = new THREE.LineSegments(w, mWire); (t.wires ||= []).push(o.p); m.matrixAutoUpdate = false; g.add(m); m.matrixWorld.copy(g.matrixWorld); }
    }
    t.walls = new Grid(G1, 6, r.walls); t.tall = new Grid(G1, 9, r.tall); t.roads = new Grid(G2, 10, r.roads); t.posts = new Grid(G1, 5, r.posts); t.near = r.near; t.trees = r.trees; t.lamps = r.lamps; t.signs = r.signs; t.green = r.green;
    if (r.wet) water.add(r.wet, [t.X, t.Z, TS]); teaWalls(t); t.done = true; version++;
  }

  // ---------- posts, trees and other thin things a car can knock over. collide() does not know them: the car decides.
  // kind: 0 stands fast, 1 thin tree, 2 traffic light, 3 street lamp, 4 sign, 5 rail, 6 bench or bin
  const down = new Map(), postId = (p) => Math.round(p.x * 10) + ',' + Math.round(p.z * 10);
  function posts(x, z, r = 3) { const l = []; eachTile(x, z, (t) => { if (t.posts) for (const p of t.posts.get(x, z)) { const d = Math.hypot(p[0] - x, p[1] - z) - p[2]; if (d < r) { const o = { x: p[0], z: p[1], radius: p[2], height: p[3], kind: p[4], d }; if (!down.has(postId(o))) l.push(o); } }
    for (const s of t.signs || []) { const d = Math.hypot(s[0] + t.X - x, s[1] + t.Z - z); if (d < r) { const o = { x: s[0] + t.X, z: s[1] + t.Z, radius: 0.04, height: 3.2, kind: 4, name: s[2], d }; if (!down.has(postId(o))) l.push(o); } } }); // the street names, see signs.js
    return l.sort((a, b) => a.d - b.d); }
  /** Hides the drawn piece of a post; stand() brings it back. A tile that is built again stands whole. Returns the piece as meshes around its foot,
   *  for the one who lets it fall (car/posts.js), or null if it lies already. userData.own: the geometry belongs to the piece alone. */
  function fell(p) {
    const id = postId(p); if (down.has(id)) return null; const undo = [], pieces = []; down.set(id, undo); if (p.name) return signs.fell(p);
    const one = (o, i, X, Z) => { const m = new THREE.InstancedMesh(o.geometry, o.material, 1), a = m.instanceMatrix.array; a.set(o.instanceMatrix.array.subarray(i, i + 16)); a[12] -= X; a[14] -= Z; pieces.push(m); };
    const cut = (g, was) => { // the triangles of a merged mesh that belong to the piece
      const to = new Map(was.map((v, i) => [v, i])), at = g.index.array, index = [], n = new THREE.BufferGeometry(); for (let i = 0; i < at.length; i += 3) if (to.has(at[i]) && to.has(at[i + 1]) && to.has(at[i + 2])) index.push(to.get(at[i]), to.get(at[i + 1]), to.get(at[i + 2]));
      for (const k in g.attributes) { const s = g.attributes[k], w = s.itemSize, a = new s.array.constructor(was.length * w); was.forEach((v, i) => { for (let j = 0; j < w; j++) a[i * w + j] = s.array[v * w + j]; }); n.setAttribute(k, new THREE.BufferAttribute(a, w, s.normalized)); } n.setIndex(index); return index.length ? n : null; };
    for (const t of tiles.values()) { const X = p.x - t.X, Z = p.z - t.Z; if (!t.done || X < -5 || Z < -5 || X > TS + 5 || Z > TS + 5) continue;
      if (p.kind < 2) { // a tree: the near one is drawn by trees.js, the far picture by the tile
        for (const o of t.trees || []) for (let e = 0; e < o.pts.length; e += 3) if (Math.abs(o.pts[e] - X) < 0.2 && Math.abs(o.pts[e + 1] - Z) < 0.2) { const x = o.pts[e] + o.X, z = o.pts[e + 1] + o.Z; if (!pieces.length) pieces.push(trees.fell(x, z, o.pts[e + 2])); undo.push(() => trees.back(x, z)); }
        t.group.traverse((o) => { if (o.isInstancedMesh && o.userData.own) { const a = o.instanceMatrix.array; for (let i = 0; i < o.count * 16; i += 16) if (Math.abs(a[i + 12] - X) < 0.2 && Math.abs(a[i + 14] - Z) < 0.2) { const y = a[i + 13]; a[i + 13] = -60; o.instanceMatrix.needsUpdate = true; undo.push(() => { a[i + 13] = y; o.instanceMatrix.needsUpdate = true; }); } } }); continue;
      }
      const seen = new Set(), reach = p.kind === 5 ? 2.2 : Math.max(0.5, p.radius + 0.35); t.group.traverse((o) => {
        if (o.isInstancedMesh && !o.userData.own) { const a = o.instanceMatrix.array; for (let i = 0; i < o.count * 16; i += 16) if (Math.abs(a[i + 12] - X) < 0.2 && Math.abs(a[i + 14] - Z) < 0.2) { const y = a[i + 13]; if (y < -50) continue; if (o.material !== mGlow && o.material !== mBulb) one(o, i, X, Z); a[i + 13] = -60; o.instanceMatrix.needsUpdate = true; undo.push(() => { a[i + 13] = y; o.instanceMatrix.needsUpdate = true; }); } }
        else if (o.isMesh && o.material === mStreet && (p.kind > 3)) { const g = o.geometry.attributes.position; if (seen.has(g)) return; seen.add(g); const a = g.array, was = []; for (let i = 0; i < a.length; i += 3) if (Math.abs(a[i] - X) < reach && Math.abs(a[i + 2] - Z) < reach && Math.hypot(a[i] - X, a[i + 2] - Z) < reach) { was.push(i, a[i + 1]); a[i + 1] = -60; } if (was.length) { const n = o.geometry.index && cut(o.geometry, was.filter((_, k) => k % 2 === 0).map((i) => i / 3)); if (n) { const y = heightAt(p.x, p.z, 1e3), b = n.attributes.position; was.forEach((v, k) => { if (k % 2) b.array[((k - 1) / 2) * 3 + 1] = v - y; }); for (let i = 0; i < b.array.length; i += 3) { b.array[i] -= X; b.array[i + 2] -= Z; } const m = new THREE.Mesh(n, mStreet); m.userData.own = true; pieces.push(m); } g.needsUpdate = true; undo.push(() => { for (let k = 0; k < was.length; k += 2) a[was[k] + 1] = was[k + 1]; g.needsUpdate = true; }); } }
      }); }
    return pieces;
  }
  function stand(p) { const u = down.get(postId(p)); u?.forEach((f) => f()); down.delete(postId(p)); }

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
    const t = { i, j, X: i * TS, Z: j * TS, group: new THREE.Group(), walls: null, roads: null, trees: [], cells: [], near: {}, done: false, dead: false };
    t.group.position.set(t.X, 0, t.Z); t.group.updateMatrixWorld(true); tiles.set(k, t);
    const job = { X: t.X, Z: t.Z, url: new URL(`${base}tiles/${k}.json`, document.baseURI).href, clear: models.filter((m) => m.clear).map(({ x, z, clear }) => ({ x, z, clear })) };
    const go = (n) => (crew ? crew.work(job).then((r) => attach(t, r)) : tileData(i, j, k).then((d) => alone(t, job, d))).then((g) => { if (!t.dead) { t.gen = g; queue.push(t); } }).catch(() => { if (n) setTimeout(() => go(n - 1), 1500); else tiles.delete(k); });
    go(3);
  }
  // Tiles are worked out by one to three workers; where a browser has none, by the page itself in small steps.
  let crew = null, maker = null; const setup = () => ({ q, TS, names: meta.names, head: HEAD });
  const mine = () => (maker ??= createTiles({ T: THREE, ...setup(), canvas }));
  function* alone(t, job, d) { yield* attach(t, yield* mine().build(job, d)); }
  function hire() {
    if (meta.pack || typeof Worker === 'undefined' || typeof OffscreenCanvas === 'undefined') return;
    try {
      let last = 0; const jobs = new Map(), hands = Array.from({ length: Math.min(3, Math.max(1, (navigator.hardwareConcurrency || 2) >> 1)) }, () => { const w = new Worker(new URL('./tile-worker.js', import.meta.url), { type: 'module' }); w.busy = 0; w.postMessage({ setup: setup() }); return w; });
      const end = () => { hands.forEach((w) => w.terminate()); crew = null; for (const { no } of jobs.values()) no(new Error('worker')); jobs.clear(); };
      for (const w of hands) { w.onmessage = ({ data }) => { const j = jobs.get(data.id); jobs.delete(data.id); w.busy--; if (j) data.done ? j.ok(data.done) : j.no(new Error(data.error)); }; w.onerror = (e) => { console.warn('tile worker', e.message); end(); }; }
      crew = { end, work: (job) => new Promise((ok, no) => { const id = ++last; jobs.set(id, { ok, no }); const w = hands.reduce((a, b) => (b.busy < a.busy ? b : a)); w.busy++; w.postMessage({ id, job }); }) };
    } catch (e) { console.warn('tile worker', e); }
  }
  function drop(k, t) { t.dead = true; tiles.delete(k); if (t.done) water.drop([t.X, t.Z, TS]); root.remove(t.group); t.group.traverse((o) => { if (o.isInstancedMesh) { o.dispose(); if (o.userData.own) o.geometry.dispose(); } else if (o.geometry) o.geometry.dispose(); }); version++; }
  const dirV = new THREE.Vector3(); let blocks = [], beat = 0, eased = 1, blockV = -1, grassV = -1;
  function update(x, z, budget = 5, camera = null) {
    if (!meta) return; px0 = x; pz0 = z;
    const r = Math.ceil(radius / TS), ci = Math.floor(x / TS), cj = Math.floor(z / TS);
    for (let i = ci - r; i <= ci + r; i++) for (let j = cj - r; j <= cj + r; j++) if (dist(i, j, x, z) < radius) want(i, j);
    for (const [k, t] of tiles) if (dist(t.i, t.j, x, z) > radius + 500) drop(k, t);
    queue.sort((a, b) => dist(a.i, a.j, x, z) - dist(b.i, b.j, x, z));
    const t0 = performance.now();
    let sent = 0; // bytes for the graphics card: during play not much in one frame
    while (queue.length && performance.now() - t0 < budget && (budget > 5 || sent < 1.2e6)) { const t = queue[0], s = t.dead ? null : t.gen.next(); if (!s || s.done) { t.gen = null; queue.shift(); } else sent += s.value || 0; }
    if (blockV !== version) { blockV = version; blocks = [...tiles.values()].flatMap((t) => (t.done ? t.trees : [])); }
    water.work(budget > 5 ? 20 : 0.6); lampLight(x, z); const ex = camera ? camera.position.x : x, ez = camera ? camera.position.z : z; if (++beat % 6 === 0 || budget > 5) for (const t of tiles.values()) for (const c of t.cells) c.m.visible = (c.x - ex) ** 2 + (c.z - ez) ** 2 < c.far * c.far * eased;
    trees.update(ex, ez, blocks, version, false, camera); detail.mow(ex, ez, green, grassV !== version); grassV = version; if (budget > 5 || !queue.length) detail.update(x, z, tiles.values()); milliy.update(ex, ez, tea, uni.night.value); signs.update(ex, ez, tiles.values(), uni.night.value, (x, z) => down.size && down.has(postId({ x, z }))); places.update(ex, ez);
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
  const groundGrid = () => { const g = new THREE.PlaneGeometry(2, 2, 28, 28).rotateX(-Math.PI / 2), p = g.attributes.position; for (let i = 0; i < p.count; i++) p.setXYZ(i, 4500 * Math.sign(p.getX(i)) * Math.abs(p.getX(i)) ** 3, 0, 4500 * Math.sign(p.getZ(i)) * Math.abs(p.getZ(i)) ** 3); return g; };
  const ground = new THREE.Mesh(groundGrid(), mGround); ground.renderOrder = 10; ground.receiveShadow = true; ground.frustumCulled = false; scene.add(ground);
  const bed = new THREE.Mesh(ground.geometry, mBed); bed.renderOrder = 11; bed.frustumCulled = false; scene.add(bed);
  scene.fog = new THREE.Fog('#fff', radius * 0.3, radius * 0.99);
  const { sky, skyU } = look; scene.add(sky);
  const hemi = new THREE.HemisphereLight(), sun = new THREE.DirectionalLight(), sunT = new THREE.Vector3(1e9, 0, 0), sunD = new THREE.Vector3();
  scene.add(hemi, sun, sun.target);
  // Real light of the few closest street lamps. Their number never changes, only the place, so no shader is rebuilt.
  const bulbs = Array.from({ length: q.lamps }, () => new THREE.PointLight('#ffd9b0', 0, 34, 1.6)); if (bulbs.length) scene.add(...bulbs);
  function lampLight(x, z) {
    if (!bulbs.length) return; const on = uni.night.value > 0.2 ? 1 : 0, c = [];
    if (on) { for (const t of tiles.values()) if (t.lamps && x > t.X - 60 && x < t.X + TS + 60 && z > t.Z - 60 && z < t.Z + TS + 60) for (const l of t.lamps) { const d = (l[0] - x) ** 2 + (l[1] - z) ** 2; if (d < 4900) c.push([Math.sqrt(d), ...l, 36]); }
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
    skyU.bright.value = 1 + 0.62 * (1 - night) * (1 - gloom); scene.fog.color.copy(low).multiplyScalar(skyU.bright.value); scene.fog.near = radius * (0.3 - rain * 0.2); scene.fog.far = radius * (0.99 - rain * 0.28); hemi.color.copy(low).lerp(GREY.setScalar((low.r + low.g + low.b) / 3), 0.6 * (1 - night)); hemi.groundColor.set('#66605a'); hemi.intensity = hourMix(h, 'fill') * (1 + rain * 0.35); scene.environmentIntensity = hourMix(h, 'env'); if (renderer) renderer.toneMappingExposure = hourMix(h, 'exp');
    const lit = Math.min(1, Math.max(0, (night - 0.2) / 0.35)); mBulb.color.set('#d9dde0').lerp(CB.set('#ffd9a0'), lit).multiplyScalar(1 + lit * 5); mGlow.color.setRGB(3.4, 2.9, 2.2).multiplyScalar(lit * night ** 2 * (q.post ? 1 : 0.08)); for (const t of tiles.values()) if (t.glow) t.glow.visible = lit > 0; // without post.js the glow lies on the finished picture, where a little does much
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
    const o = []; b.pack(o, ''); const m = mesh(o[0], tvMat, scene); m.position.set(x, 0, z); m.updateMatrix(); m.frustumCulled = false; m.castShadow = shadows; return m;
  }
  const ll = (lon, lat) => [(lon - meta.origin[0]) * meta.k[0], (meta.origin[1] - lat) * meta.k[1]];

  // ---------- queries
  const eachTile = (x, z, f) => { for (const t of tiles.values()) if (t.done && dist(t.i, t.j, x, z) < 40) f(t); };
  const near = (x, z, f) => eachTile(x, z, (t) => { for (const r of t.roads.get(x, z)) { const dx = r[3] - r[0], dz = r[4] - r[1], q = dx * dx + dz * dz || 1, u = Math.min(1, Math.max(0, ((x - r[0]) * dx + (z - r[1]) * dz) / q)); f(r, Math.hypot(x - r[0] - dx * u, z - r[1] - dz * u), r[2] + (r[5] - r[2]) * u, u); } });
  // What plugins put up: planks up a ramp or over the water with their walls. { at: [x, z] of the middle, along: [sin, cos] towards the high end, half: [length, width] / 2, high, low, bend: 1 is straight, more begins flat, walls: [[x0, z0, x1, z1, height]] }
  const decks = [], deckAt = (x, z) => { for (const d of decks) { const dx = x - d.at[0], dz = z - d.at[1]; if (dx > 40 || dx < -40 || dz > 40 || dz < -40) continue; const far = dx * d.along[0] + dz * d.along[1]; if (Math.abs(far) < d.half[0] && Math.abs(dx * d.along[1] - dz * d.along[0]) < d.half[1]) return d.low + (d.high - d.low) * ((far / d.half[0] + 1) / 2) ** d.bend; } return 0; };
  const hitH = [], hitW = [], water = new Water();
  /** How high the house is that stands over a point, 0 beside it: a line out of a house crosses its walls an odd number of times. Where houses touch, a wall between them is missing, so three of the four ways out have to agree */
  const roofH = [], roofOdd = [], roofN = [];
  /** How high the domes, towers and blocks of a famous building are over a point; only whoever flies asks (see `tall` in famous.js and landmarks.js) */
  function tallAt(x, z) {
    let top = places.topAt(x, z); if (tvMesh) { const d = Math.hypot(x - tvMesh.position.x, z - tvMesh.position.z); if (d < 15) top = Math.max(top, d < 2.4 ? 372 : d < 6 ? 234 : 112); }
    for (const t of tiles.values()) if (t.done && t.tall && dist(t.i, t.j, x, z) < 40) for (const e of t.tall.get(x, z)) { if (e[7] <= top) continue; const dx = x - e[0], dz = z - e[1], a = Math.abs(dx * e[2] + dz * e[3]) / e[4], b = Math.abs(dz * e[2] - dx * e[3]) / e[5], d = e[8] ? a * a + b * b : Math.max(a, b); if (d < 1) top = Math.max(top, e[8] === 2 ? e[6] + (e[7] - e[6]) * Math.sqrt(1 - d) : e[7]); }
    return top;
  }
  function houseAt(x, z) {
    let n = 0;
    for (let way = 0; way < 4; way++) { const s = way & 1 ? -1 : 1, v = way > 1, p = v ? z : x, q = v ? x : z;
      for (const t of tiles.values()) if (t.done && dist(t.i, t.j, x, z) < 180) for (let i = 0; i < 6; i++) { const c = Math.floor(p / G1) + i * s, l = v ? t.walls.at(Math.floor(x / G1), c) : t.walls.at(c, Math.floor(z / G1));
        for (const e of l) { if (e[4] < 2 || e[5] > 0) continue; const a0 = e[v ? 1 : 0], a1 = e[v ? 0 : 1], b0 = e[v ? 3 : 2], b1 = e[v ? 2 : 3]; if (a1 > q === b1 > q) continue; const at = a0 + (b0 - a0) * (q - a1) / (b1 - a1); if ((at - p) * s <= 0 || Math.floor(at / G1) !== c) continue; // each wall counts in the square where it is crossed
          let k = 0; while (k < n && roofH[k] !== e[4]) k++; if (k === n) { roofH[n] = e[4]; roofOdd[n] = roofN[n++] = 0; } roofOdd[k] ^= 1; } }
      for (let k = 0; k < n; k++) { roofN[k] += roofOdd[k]; roofOdd[k] = 0; } }
    let top = 0; for (let k = 0; k < n; k++) if (roofN[k] > 2 && roofH[k] > top) top = roofH[k]; return top;
  }
  const roofAt = (x, z) => Math.max(houseAt(x, z), tallAt(x, z));
  /** A wall at any height, for whoever flies: { x, z, nx, nz } or null */
  function wallAt(x, z, r, y) {
    let best = r, hit = null; for (const t of tiles.values()) if (t.done && dist(t.i, t.j, x, z) < 40) for (const e of t.walls.get(x, z)) { if (e[4] < y || e[5] > y + 2) continue; const dx = e[2] - e[0], dz = e[3] - e[1], u = Math.min(1, Math.max(0, ((x - e[0]) * dx + (z - e[1]) * dz) / (dx * dx + dz * dz || 1))), nx = x - e[0] - dx * u, nz = z - e[1] - dz * u, d = Math.hypot(nx, nz); if (d >= best || d < 1e-6) continue; best = d; hit ||= wallHit; hit.nx = nx / d; hit.nz = nz / d; hit.x = x + nx / d * (r - d); hit.z = z + nz / d * (r - d); }
    if (hit || y < 2) return hit; let gx = 0, gz = 0, n = 0; for (let k = 0; k < 12; k++) { const s = Math.sin(k * 0.5236), c = Math.cos(k * 0.5236); if (tallAt(x + s * r, z + c * r) > y) { gx -= s; gz -= c; n++; } } const l = Math.hypot(gx, gz); if (!n || l < 0.1) return null; // the side of a dome: away from where it is higher than this
    wallHit.nx = gx / l; wallHit.nz = gz / l; wallHit.x = x + gx / l * 0.12; wallHit.z = z + gz / l * 0.12; return wallHit;
  }
  const wallHit = { x: 0, z: 0, nx: 0, nz: 0 };
  function heightAt(x, z, y = 1e9) { // where raised streets overlap, blend their heights: a step would throw a car
    let n = 0, top = 0; near(x, z, (r, d, hh) => { const w = r[6] / 2 + 0.4 - d; if (w > 0 && hh > 0 && hh <= y + 1.3) { hitH[n] = hh; hitW[n++] = w; if (hh > top) top = hh; } });
    if (!n) { // roofs count only for somebody close above them; below the surface of the water is its bed
      if (y > 3 && y < 1000) { let r = roofAt(x, z); if (r > y + 0.6) r = houseAt(x, z); if (r > 2 && r <= y + 0.6 && y < r + 6) return r; } const p = decks.length ? deckAt(x, z) : 0; if (p) return p;
      if (y > 0.2 && y < 3) { const f = teaFloor(x, z); if (f) return f; } return y < 1 && !water.empty ? -water.depth(x, z) : 0; }
    if (n < 2) return top; let a = 0, b = 0;
    for (let i = 0; i < n; i++) if (hitH[i] > top - 1.4) { const w = hitW[i] * Math.min(1, (hitH[i] - top + 1.4) / 0.5); a += w * hitH[i]; b += w; }
    return a / b;
  }
  /** Height of the kerb under a wheel: 13 cm beside every proper street on the ground, open where another street joins. */
  function kerbAt(x, z, y = 0) {
    if (y > 1.6 || (decks.length && deckAt(x, z))) return 0; let edge = 1e9, rank = 0; near(x, z, (r, d, h) => { const e = d - r[6] / 2; if (r[7] > 0 && h < 0.1 && (e < edge - 1e-6 || e < edge + 1e-6 && r[7] > rank)) { edge = e; rank = r[7]; } });
    return rank < 2 ? 0 : 0.13 * Math.min(1, Math.max(0, (0.36 - Math.abs(edge - 0.13)) / 0.2));
  }
  function roadAt(x, z, y = 0) { let b = null, s = 1e9; near(x, z, (r, d, h) => { const v = Math.max(0, d - r[6] / 2) - r[7] * 0.01 + Math.abs(h - y) * 0.5; if (r[7] > 0 && v < s) { s = v; b = { name: r[8] >= 0 ? meta.names[r[8]] : '', rank: r[7], width: r[6], dist: d }; } }); return b; }
  function nearestRoad(x, z, min = 2) {
    let b = null, s = 1e9;
    for (const t of tiles.values()) if (t.done && dist(t.i, t.j, x, z) < 600) for (const r of t.roads.all()) {
      if (r[7] < min || r[2] || r[5]) continue; const dx = r[3] - r[0], dz = r[4] - r[1], q = dx * dx + dz * dz; if (q < 100) continue;
      const u = Math.min(0.9, Math.max(0.1, ((x - r[0]) * dx + (z - r[1]) * dz) / q)), X = r[0] + dx * u, Z = r[1] + dz * u, d = Math.hypot(X - x, Z - z); if (d < s) { s = d; const o = r[9] ? 0 : r[6] / 4 / Math.sqrt(q); b = { x: X - dz * o, z: Z + dx * o, heading: Math.atan2(dx, dz), dist: d }; }
    } return b;
  }
  function collide(x, z, r, y = 0) {
    let X = x, Z = z, hit = null;
    for (let k = 0; k < 2; k++) eachTile(X, Z, (t) => { for (const e of t.walls.get(X, Z)) {
      if (e[4] < y + 0.3 || (e[5] ? e[5] > y + 1.5 : y > 2.5)) continue; const dx = e[2] - e[0], dz = e[3] - e[1], q = dx * dx + dz * dz || 1, u = Math.min(1, Math.max(0, ((X - e[0]) * dx + (Z - e[1]) * dz) / q));
      let nx = X - e[0] - dx * u, nz = Z - e[1] - dz * u; const d = Math.hypot(nx, nz); if (d >= r || d < 1e-6) continue; nx /= d; nz /= d; X += nx * (r - d); Z += nz * (r - d); hit = { x: X, z: Z, nx, nz };
    } });
    if (y < 2.5 && decks.length && !deckAt(X, Z)) /* whoever is on the planks does not feel the walls under them */ for (const d of decks) if (d.walls && Math.abs(d.at[0] - X) < 40 && Math.abs(d.at[1] - Z) < 40) for (const e of d.walls) {
      if (e[4] < y + 0.3) continue; const dx = e[2] - e[0], dz = e[3] - e[1], u = Math.min(1, Math.max(0, ((X - e[0]) * dx + (Z - e[1]) * dz) / (dx * dx + dz * dz || 1))); let nx = X - e[0] - dx * u, nz = Z - e[1] - dz * u; const l = Math.hypot(nx, nz); if (l >= r || l < 1e-6) continue; nx /= l; nz /= l; X += nx * (r - l); Z += nz * (r - l); hit = { x: X, z: Z, nx, nz };
    }
    if (y < 2.5) for (const m of models) if (m.solid && Math.hypot(m.x - X, m.z - Z) < 80) { // columns of placed models: [dx, dz, radius]
      const a = ((m.rot || 0) * Math.PI) / 180, c = Math.cos(a), s = Math.sin(a), k = m.scale || 1;
      for (const [dx, dz, w] of m.solid) {
        let nx = X - m.x - (dx * c + dz * s) * k, nz = Z - m.z - (dz * c - dx * s) * k; const d = Math.hypot(nx, nz), R = r + w * k; if (d >= R || d < 1e-6) continue;
        nx /= d; nz /= d; X += nx * (R - d); Z += nz * (R - d); hit = { x: X, z: Z, nx, nz };
      }
    }
    return hit;
  }

  /** Does a straight way from a to b, [x, z] each, go through a wall of a building? */
  function crosses(a, b, y = 0.9) {
    if (y > 2.5 || y < -0.3) return false; const dx = b[0] - a[0], dz = b[1] - a[1]; let hit = false; if (Math.abs(dx) + Math.abs(dz) < 1e-6) return false;
    for (const p of [a, b]) eachTile(p[0], p[1], (t) => { if (!hit) for (const e of t.walls.get(p[0], p[1])) { if (e[4] < y + 0.3 || (e[5] && e[5] > y + 1.5)) continue; const px = e[0] - a[0], pz = e[1] - a[1], ex = e[2] - e[0], ez = e[3] - e[1], k = dx * ez - dz * ex; if (Math.abs(k) < 1e-9) continue; const u = (px * ez - pz * ex) / k, v = (px * dz - pz * dx) / k; if (u >= 0 && u <= 1 && v >= 0 && v <= 1) { hit = true; return; } } });
    return hit;
  }
  /** Is a point inside a building? A ray that leaves one crosses its walls an odd number of times; a few open or missing walls do not matter. */
  const RAYS = Array.from({ length: 8 }, (_, i) => [Math.cos(0.2137 + i * Math.PI / 4), Math.sin(0.2137 + i * Math.PI / 4)]);
  function inside(x, z) {
    let odd = 0; eachTile(x, z, (t) => { for (const e of t.walls.all()) { if (e[4] < 2 || e[5] > 1.5) continue; const ax = e[0] - x, az = e[1] - z, bx = e[2] - x, bz = e[3] - z;
      for (let i = 0; i < 8; i++) { const [cx, cz] = RAYS[i], sa = cx * az - cz * ax, sb = cx * bz - cz * bx; if (sa > 0 === sb > 0) continue; const u = sa / (sa - sb); if ((ax + (bx - ax) * u) * cx + (az + (bz - az) * u) * cz > 0) odd ^= 1 << i; } } });
    let n = 0; for (let i = 0; i < 8; i++) n += odd >> i & 1; return n >= 7;
  }
  /** The closest free place outside of a building, for somebody who is in one: [x, z] or null */
  function wayOut(x, z) { for (let r = 0.75; r <= 60; r += 0.75) for (let i = 0; i < 24; i++) { const a = i * Math.PI / 12, X = x + Math.sin(a) * r, Z = z + Math.cos(a) * r; if (!collide(X, Z, 0.35, 0.9) && !inside(X, Z)) return [X, Z]; } return null; }

  const get = (u) => fetch(base + u).then((r) => { if (!r.ok) throw new Error(u); return r.json(); });
  const ready = Promise.all([get('meta.json'), get('models.json').catch(() => []), Promise.all([look.ready, trees.ready]).catch((e) => console.warn('surface textures', e)), get('choyxona.json').catch(() => [])]).then(([m, md, , tc]) => { tea = tc; meta = m; TS = m.ts; models = md; have = new Set(m.tiles.map((t) => t.join('_'))); hire(); tvMesh = tower(...ll(69.28482, 41.34568)); return m; });
  setTime('day');
  return {
    /** lighter: shadows only close by, fine things less far; used when the graphics card cannot keep up */
    ease(on) { eased = on ? 0.6 : 1; if (shadows) { const r = q.reach * eased; Object.assign(sun.shadow.camera, { left: -r, right: r, top: r, bottom: -r }); sun.shadow.camera.updateProjectionMatrix(); } },
    ready, update, setTime, setClock, get hour() { return hour; }, heightAt, roadAt, nearestRoad, green, collide, crosses, inside, wayOut, roofAt, tallAt, wallAt, water, decks, tiles, kerbAt, posts, fell, stand, lights: null, lonLat: ll, radius,
    get meta() { return meta; },
    get models() { return models; },
    /** Ground, or the surface where there is water: for cameras */
    topAt(x, z, y) { const h = this.heightAt(x, z, y); return h < 0 && y > -3 && water.off(x, z) > 0 ? 0 : h; },
    get choyxona() { return tea; },
    quality: q, uni, look, trees, detail, sun,
    progress() { let n = 0, d = 0; for (const t of tiles.values()) { n++; if (t.done) d++; } return n ? d / n : 0; },
    loaded(x, z) { const t = tiles.get(Math.floor(x / TS) + '_' + Math.floor(z / TS)); return !!t && t.done; },
    addModel(m) { models.push(m); }, deckAt, bare,
    dispose() { crew?.end(); for (const [k, t] of [...tiles]) drop(k, t); scene.remove(root, ground, bed, sky, hemi, sun, sun.target, trees.group); if (detail.grass) scene.remove(detail.grass); trees.dispose(); detail.dispose(); scene.remove(milliy.group, signs.group); milliy.dispose(); signs.dispose(); mStreet.map.dispose(); mStreet.dispose(); places.dispose(); look.dispose(); envRT?.dispose(); pm?.dispose(); noise.dispose(); },
  };
}
