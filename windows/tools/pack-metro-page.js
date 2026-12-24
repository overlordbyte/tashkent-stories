// Runs inside Chrome for pack-metro.mjs: builds the stations and trains with the browser game's own code and sends them back as numbers.
import * as THREE from 'three';
import { createLines, layout } from '/public/city/metro/track.js';
import { createBuilder } from '/public/city/metro/build.js';
import { createTrains } from '/public/city/metro/train.js';
import { box, packIndex, packPlaces, send } from './pack-box.js';

const FONTS = [['Golos Text', 'GolosText', '400 900'], ['Oswald', 'Oswald', '200 700'], ['Unbounded', 'Unbounded', '200 900']];
const MOST = 8; // the brightest lamp: colours are kept as a share of the brightest of the three, and that one as alpha

/** The part of the network that lies below the ground */
function below(net) {
  const was = net.stations.map((s, i) => [s, i]).filter(([s]) => s.y < 0), to = new Map(was.map(([, i], k) => [i, k]));
  const lines = net.lines.slice(0, 3).map((l, li) => { // a line that goes on above ends 95 m behind its last deep station, as every line does
    const at = net.stations.filter((s) => s.line === li), deep = at.filter((s) => s.y < 0); if (at.indexOf(deep.at(-1)) !== deep.length - 1) throw new Error(`${l.name} starts above the ground`);
    const n = Math.min(l.y.length, Math.ceil((deep.at(-1).s + 95) / l.ds) + 1); return { ...l, p: l.p.slice(0, n * 2), y: l.y.slice(0, n), pil: [] }; });
  return { lines, stations: was.map(([s]) => ({ ...s })), change: net.change.filter((c) => c.every((i) => to.has(i))).map((c) => c.map((i) => to.get(i))) };
}

// ---------- pictures: the same drawing is sent once
const drawn = new Map(); let sent = 0;
async function picture(image, quality = 0.92) {
  const c = document.createElement('canvas'), g = c.getContext('2d'); c.width = image.width; c.height = image.height; g.drawImage(image, 0, 0);
  const hash = [...new Uint8Array(await crypto.subtle.digest('SHA-1', g.getImageData(0, 0, c.width, c.height).data))].slice(0, 8).map((v) => v.toString(16).padStart(2, '0')).join('');
  if (!drawn.has(hash)) { drawn.set(hash, 1); const b = await new Promise((ok) => c.toBlob(ok, 'image/webp', quality)); sent += b.size; await send(`metro/pic/${hash}.webp`, b); } return hash;
}

// ---------- meshes of three.js, gathered by what they are made of
const V = new THREE.Vector3(), N3 = new THREE.Matrix3();
class Heap {
  constructor() { this.p = []; this.n = []; this.c = []; this.u = []; this.i = []; }
  put(geo, matrix, tint, rep) {
    const P = geo.attributes.position, N = geo.attributes.normal, C = geo.attributes.color, U = geo.attributes.uv, o = this.p.length / 3; N3.getNormalMatrix(matrix);
    for (let i = 0; i < P.count; i++) {
      V.fromBufferAttribute(P, i).applyMatrix4(matrix); this.p.push(V.x, V.y, V.z); V.fromBufferAttribute(N, i).applyMatrix3(N3).normalize(); this.n.push(Math.round(V.x * 127), Math.round(V.y * 127), Math.round(V.z * 127), 0);
      const c = [0, 1, 2].map((k) => (C ? C.array[i * 3 + k] : 1) * tint[k]), m = Math.min(255, Math.max(1, Math.ceil(Math.max(...c) / MOST * 255))), q = m / 255 * MOST; this.c.push(...c.map((v) => Math.round(Math.min(1, v / q) * 255)), m);
      this.u.push(U ? U.getX(i) * rep : 0, U ? (rep === 1 ? 1 - U.getY(i) : -U.getY(i) * rep) : 0);
    }
    const ix = geo.index ? geo.index.array : Array.from({ length: P.count }, (_, k) => k); for (const k of ix) this.i.push(o + k);
  }
  arrays() { return [packPlaces(Float32Array.from(this.p)), Int8Array.from(this.n), Uint8Array.from(this.c), Float32Array.from(this.u), packIndex(Uint32Array.from(this.i))]; }
}

window.pack = async () => {
  await Promise.all(FONTS.map(async ([name, file, weight]) => document.fonts.add(await new FontFace(name, `url(/windows/assets/${file}.ttf)`, { weight }).load()))); await document.fonts.ready;
  const net = below(await (await fetch('/public/city/metro/network.json')).json()), lines = createLines(net), plans = net.stations.map(layout), canvas = (w, h) => { const c = document.createElement('canvas'); c.width = w; c.height = h; return [c, c.getContext('2d')]; };
  const B = createBuilder({ THREE, uni: { wet: { value: 0 } }, low: false, tex: '/public/city/metro/tex/' }), plan = new THREE.MeshBasicMaterial({ color: '#d0d0d0' }), shared = new Map(Object.entries(B.M).map(([k, m]) => [m, k])), one = new THREE.Matrix4();
  const WHITE = [1, 1, 1], tintOf = (m) => m.color?.toArray() || WHITE;

  // ---------- stations
  const about = []; let faces = 0;
  for (const L of plans) {
    const b = B.station(L, plan), root = b.group.matrixWorld.clone().invert(), heaps = new Map(), mats = [];
    for (const [part, group] of [['top', b.top], ['deep', b.deep]]) {
      const all = []; group.traverse((o) => { if (o.isMesh && o.material !== B.M.mask) all.push(o); });
      for (const o of all) {
        const m = o.material, clock = b.clocks.find((c) => m.map === c.tx), known = clock ? (clock.dir > 0 ? 'clock+' : 'clock-') : m === plan ? 'plan' : shared.get(m);
        const what = known ? { name: known } : { name: 'own', pic: m.map ? await picture(m.map.image) : null, lit: !m.isMeshBasicMaterial, rough: m.roughness ?? 1, metal: m.metalness ?? 0, bump: m.bumpMap ? m.bumpScale : 0, cut: m.alphaTest || 0, glow: m.emissive ? m.emissive.toArray().map((v) => v * m.emissiveIntensity) : null, two: m.side === THREE.DoubleSide, repeat: m.map?.wrapS === THREE.RepeatWrapping };
        const key = part + JSON.stringify(what); let h = heaps.get(key); if (!h) { heaps.set(key, (h = new Heap())); mats.push({ part, ...what, h }); }
        h.put(o.geometry, one.multiplyMatrices(root, o.matrixWorld), known && !clock && m !== plan ? WHITE : tintOf(m), known && m.map && m !== plan && !clock ? m.map.repeat.x : 1);
      }
    }
    const arrays = [], meshes = mats.map(({ h, ...m }) => { const at = arrays.length; arrays.push(...h.arrays()); faces += h.i.length / 3; return { ...m, at }; }), s = L.s, q = b.tone.light, r = (v) => +v.toFixed(4);
    await send(`metro/station/${s.i}`, box({ meshes }, arrays));
    const floor = (f) => ({ id: f.id, x: [r(f.x0), r(f.x1)], z: [r(f.z0), r(f.z1)], y: [r(f.y0), r(f.y1)], along: f.ax || '', high: f.h, open: f.e }), wall = (o) => [o.x0, o.x1, o.z0, o.z1, o.y0, o.y1].map(r);
    about.push({ name: s.name, line: s.line, s: s.s, e: s.e, change: s.change, x: L.x, z: L.z, turn: L.h, y: L.y, hall: L.yh, z0: r(L.z0), gate: r(L.gate), floors: L.floors.map(floor), exits: L.exits.map((e) => ({ floor: L.floors.indexOf(e), out: e.out })), blocks: L.blocks.map(wall), posts: L.posts.map((o) => [o.x, o.z, o.r, o.y0, o.y1].map(r)),
      light: { lamps: q.list.map((a) => a.map(r)), warm: q.warm, dim: q.dim, y: q.y, post: q.col.map(r), z0: q.z0, green: !!q.green } });
    b.dispose();
  }
  console.log(about.length, 'stations,', faces, 'triangles,', drawn.size, 'pictures,', (sent / 1e6).toFixed(1), 'MB');

  // ---------- trains: both kinds, a car in the middle and one with the cabin
  const trains = createTrains({ THREE, B, scene: new THREE.Scene(), low: false }), t = trains.make(), heads = [], arrays = [];
  for (const kind of [0, 1]) {
    t.place(lines[0], { i: kind, s: 500, dir: 1, st: -1, side: 1, open: 0, e: {} }, plan, { x: 0, z: 0 }); const kinds = {};
    for (const [name, c] of [['middle', t.cars[1]], ['cab', t.cars[3]]]) {
      const at = {}, put = (n, mesh) => { const h = new Heap(); h.put(mesh.geometry, new THREE.Matrix4(), WHITE, 1); at[n] = arrays.length; arrays.push(...h.arrays()); };
      for (const n of ['out', 'ins', 'gl', 'glow', ...(c.face ? ['face'] : [])]) put(n, c[n]); c.leaves.forEach((a, k) => a.forEach((l, e) => put(`leaf${k}${e}`, l))); kinds[name] = at;
    }
    const c = t.cars[3], out = c.out.material, face = c.face.material;
    heads.push({ ...kinds, skin: await picture(out.map.image, 0.94), nose: await picture(face.map.image, 0.94), rough: out.roughness, lamps: c.lamps.map(([l]) => [...l.position.toArray(), l.rotation.y, l.geometry.parameters.radius]), dest: [...c.dest.position.toArray(), c.dest.rotation.x, c.dest.rotation.y, c.dest.geometry.parameters.width, c.dest.geometry.parameters.height] });
  }
  await send('metro/trains', box({ kinds: heads }, arrays));

  // ---------- running letters: one line each in a tall picture. In the car: the announcement, then for every station "it is here" and "it is next"
  const rows = async (name, list, w, h, size) => { const [c, g] = canvas(w, h * list.length); list.forEach((text, i) => { g.save(); g.translate(0, h * i); g.fillStyle = '#0a0806'; g.fillRect(0, 0, w, h); g.fillStyle = '#ff9d2e'; g.textAlign = 'center'; g.textBaseline = 'middle'; let f = size; do g.font = `600 ${f}px "Oswald",sans-serif`; while (g.measureText(text).width > w * 0.96 && (f -= 2) > 18); g.fillText(text, w / 2, h * 0.53); g.fillStyle = 'rgba(10,8,6,.5)'; for (let y = 0; y < h; y += 4) g.fillRect(0, y, w, 1); g.restore(); }); await send(name, await new Promise((ok) => c.toBlob(ok, 'image/webp', 0.9))); };
  await rows('metro/led.webp', ['Ehtiyot boʻling, eshiklar yopiladi', ...net.stations.flatMap((s) => [`${s.name} bekati`, `Keyingi bekat: ${s.name}`])], 768, 64, 42);
  await rows('metro/dest.webp', lines.flatMap((l) => [l.st.at(-1), l.st[0]]).map((s) => s.name.toUpperCase()), 384, 96, 66);
  { const [c, g] = canvas(1280, 640); g.fillStyle = '#0b0d10'; g.fillRect(0, 0, 1280, 640); g.fillStyle = '#ffb43a'; g.font = '700 48px "Oswald",monospace'; g.textAlign = 'center'; g.textBaseline = 'middle'; for (let i = 1; i < 100; i++) { const s = i - 1; g.fillText(`${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`, (i % 10) * 128 + 64, Math.floor(i / 10) * 64 + 34); } await send('metro/clock.webp', await new Promise((ok) => c.toBlob(ok, 'image/webp', 0.9))); } // the first cell is dark, then 0:00, 0:01 ...

  // ---------- plans of the lines: on the walls of the halls, over the doors, and the map to choose from
  const X0 = Math.min(...plans.map((L) => L.x)), X1 = Math.max(...plans.map((L) => L.x)), Z0 = Math.min(...plans.map((L) => L.z)), Z1 = Math.max(...plans.map((L) => L.z)), hit = (a, b) => Math.max(0, Math.min(a[2], b[2]) - Math.max(a[0], b[0])) * Math.max(0, Math.min(a[3], b[3]) - Math.max(a[1], b[1]));
  /** Lines and stations into the frame [x, y, w, h]; every name where it covers least. Gives back the place of each station and of its name. */
  function lay(g, [fx, fy, fw, fh], wide, size, ink, rim) {
    const kx = fw / (X1 - X0), kz = fh / (Z1 - Z0), X = (x) => fx + (x - X0) * kx, Z = (z) => fy + (z - Z0) * kz; g.lineJoin = g.lineCap = 'round'; g.textBaseline = 'middle'; g.textAlign = 'left';
    for (const l of lines) { g.beginPath(); for (let i = 0; i < l.n; i += 6) g[i ? 'lineTo' : 'moveTo'](X(l.p[i * 2]), Z(l.p[i * 2 + 1])); g.strokeStyle = l.color; g.lineWidth = wide; g.stroke(); }
    for (const s of net.stations) if (s.change > s.i) { const a = plans[s.i], b = plans[s.change]; g.beginPath(); g.moveTo(X(a.x), Z(a.z)); g.lineTo(X(b.x), Z(b.z)); g.strokeStyle = '#ffffff'; g.lineWidth = wide * 1.3; g.stroke(); }
    const r = wide * 0.95, dot = plans.map((L) => [X(L.x) - r, Z(L.z) - r, X(L.x) + r, Z(L.z) + r]), put = [...dot], at = []; g.font = `600 ${size}px "Golos Text",sans-serif`;
    for (const s of [...net.stations].sort((a, b) => (b.change >= 0) - (a.change >= 0))) {
      const x = X(plans[s.i].x), y = Z(plans[s.i].z), w = g.measureText(s.name).width, h = size * 1.1, d = r + size * 0.35; let best = null, bad = 1e9;
      for (const [dx, dy] of [[d, 0], [-d - w, 0], [-w / 2, -d - h * 0.5], [-w / 2, d + h * 0.5], [d * 0.8, -h * 0.8], [d * 0.8, h * 0.8], [-d * 0.8 - w, -h * 0.8], [-d * 0.8 - w, h * 0.8], [d, -h * 1.6], [d, h * 1.6], [-d - w, -h * 1.6], [-d - w, h * 1.6]]) {
        const q = [x + dx - 2, y + dy - h / 2, x + dx + w + 2, y + dy + h / 2]; let c = q[0] < 4 || q[2] > g.canvas.width - 4 || q[1] < 4 || q[3] > g.canvas.height - 4 ? 1e5 : 0; for (const o of put) c += hit(o, q);
        for (const l of lines) for (let i = 0; i < l.n; i += 6) { const a = X(l.p[i * 2]), b = Z(l.p[i * 2 + 1]); if (a > q[0] && a < q[2] && b > q[1] && b < q[3]) c += size * 0.8; } if (c < bad) { bad = c; best = q; } }
      put.push(best); at[s.i] = [x, y, ...best];
    }
    for (const s of net.stations) { const [x, y] = at[s.i]; g.beginPath(); g.arc(x, y, r * (s.change >= 0 ? 1.1 : 0.9), 0, 7); g.fillStyle = '#fff'; g.fill(); g.lineWidth = wide * 0.42; g.strokeStyle = s.change >= 0 ? '#14171c' : s.l.color; g.stroke(); }
    for (const s of net.stations) { const q = at[s.i]; if (rim) { g.lineWidth = size * 0.28; g.strokeStyle = rim; g.strokeText(s.name, q[2] + 2, (q[3] + q[5]) / 2); } g.fillStyle = ink; g.fillText(s.name, q[2] + 2, (q[3] + q[5]) / 2); }
    return at;
  }
  const [pc, pg] = canvas(1536, 1005); pg.fillStyle = '#f7f5ee'; pg.fillRect(0, 0, 1536, 1005); pg.fillStyle = '#123c7c'; pg.fillRect(0, 0, 1536, 87); pg.fillStyle = '#fff'; pg.font = '700 45px "Unbounded",sans-serif'; pg.textBaseline = 'middle'; pg.fillText('Toshkent metrosi', 36, 46); lay(pg, [190, 170, 1140, 760], 13, 25, '#1d2a3a', '#f7f5ee'); await send('metro/plan.webp', await new Promise((ok) => pc.toBlob(ok, 'image/webp', 0.92)));
  const [mc, mg] = canvas(2240, 1240), spots = lay(mg, [250, 70, 1740, 1100], 14, 29, '#ffffff', '#0a0d12'); await send('metro/map.webp', await new Promise((ok) => mc.toBlob(ok, 'image/webp', 0.95)));
  { const H = 224, [c, h] = canvas(1536, H * 3); lines.forEach((l, k) => { h.save(); h.translate(0, H * k); h.fillStyle = '#f7f5ee'; h.fillRect(0, 0, 1536, H); const n = l.st.length, W = 1420 / n; h.fillStyle = l.color; h.fillRect(58 + W / 2, 150, 1420 - W, 14); l.st.forEach((s, i) => { const x = 58 + W * (i + 0.5); h.beginPath(); h.arc(x, 157, 13, 0, 7); h.fillStyle = '#fff'; h.fill(); h.lineWidth = 6; h.strokeStyle = l.color; h.stroke(); h.save(); h.translate(x + 2, 132); h.rotate(-0.42); h.fillStyle = '#1d2a3a'; h.font = '600 20px "Golos Text",sans-serif'; h.fillText(s.name, 0, 0); h.restore(); }); h.restore(); }); await send('metro/bars.webp', await new Promise((ok) => c.toBlob(ok, 'image/webp', 0.92))); }

  // numbers from the browser's own timetable, for the test in shared/src/metro.rs
  const tests = []; for (const l of lines) for (let k = 0; k < 40; k++) { const now = 1000 + k * 37.31, i = k % l.count, a = l.train(i, now, {}), p = l.on(a, a.s, {}); tests.push([l.li, i, now, a.s, a.dir, a.v, a.open, a.left, a.next, a.side, p.x, p.y, p.z, l.wait(k % l.st.length, k % 2 ? 1 : -1, now)]); }
  await send('metro/net', box({ lines: lines.map((l, k) => ({ name: l.name, color: l.color, ds: l.ds, len: l.len, points: k * 2, heights: k * 2 + 1 })), stations: about, map: { size: [mc.width, mc.height], spots }, tests }, lines.flatMap((l) => [new Float32Array(l.p), new Float32Array(l.y)])));
};
