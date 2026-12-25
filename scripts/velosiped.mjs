// Draws the bicycle "Chigirtka" in code and writes its three levels of detail: node scripts/velosiped.mjs
// Space as for every vehicle: metres, x to the left, y up, z ahead, the origin on the ground between the axles. Parts: body, steer (handlebar),
// fork, wheelF, wheelR and crank (chain ring, arms and pedals, which turn with the legs). The pedals are round bars, so they look level at any angle.
import { writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const OUT = fileURLToPath(new URL('../public/city/car/', import.meta.url)), TAU = Math.PI * 2, RAKE = .314;
export const R = .34, BASE = .53, BB = [0, .29, -.09], ARM = .17, HEAD = [0, .72, .335], AXIS = [0, Math.cos(RAKE), -Math.sin(RAKE)];
const MATS = { // name: linear colour, metalness, roughness
  paint: [[.016, .23, .25], .05, .3], cream: [[.62, .55, .40], .05, .4], chrome: [[.68, .69, .71], 1, .18], metal: [[.36, .37, .39], .9, .35], black: [[.018, .018, .02], .1, .5],
  rubber: [[.022, .022, .022], 0, .92], leather: [[.17, .06, .02], 0, .55], head: [[.86, .9, .92], .1, .12], tailL: [[.5, .01, .01], .05, .25],
}, NAMES = Object.keys(MATS);

const add = (a, b, k = 1) => a.map((v, i) => v + b[i] * k), sub = (a, b) => a.map((v, i) => v - b[i]), dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]], unit = (a) => { const l = Math.hypot(...a) || 1; return a.map((v) => v / l); };
const steer = (t) => add(HEAD, AXIS, t); // a place on the steering axis

/** Every triangle turned so that its front is where its normals point; flat ones go */
function turnOut(h) {
  const v = (a, i) => a.slice(i * 3, i * 3 + 3), out = [];
  for (let t = 0; t < h.i.length; t += 3) { const [a, b, c] = h.i.slice(t, t + 3), f = cross(sub(v(h.p, b), v(h.p, a)), sub(v(h.p, c), v(h.p, a))); if (Math.hypot(...f) < 1e-10) continue; out.push(...(dot(f, add(add(v(h.n, a), v(h.n, b)), v(h.n, c))) < 0 ? [a, c, b] : [a, b, c])); }
  h.i = out;
}

function model(lod) {
  const pick = (...v) => v[lod], parts = {}, at = { body: [0, 0, 0], steer: HEAD, fork: HEAD, wheelF: [0, R, BASE], wheelR: [0, R, -BASE], crank: BB };
  const heap = (part, mat) => ((parts[part] ??= {})[mat] ??= { p: [], n: [], i: [] });
  /** A grid of points with normals: rows x cols, closed around cols */
  function grid(part, mat, rows) {
    const h = heap(part, mat), o = h.p.length / 3, m = rows[0].length, c = at[part];
    for (const r of rows) for (const [p, n] of r) { h.p.push(...sub(p, c)); h.n.push(...n); }
    for (let a = 0; a < rows.length - 1; a++) for (let b = 0; b < m - 1; b++) { const q = o + a * m + b, t = [q, q + 1, q + m, q + 1, q + m + 1, q + m]; h.i.push(...t); }
  }
  /** A round pipe along some places; r: one radius or one for each place */
  function pipe(part, mat, path, r, sides = 8, caps = true) {
    const rad = (i) => (Array.isArray(r) ? r[i] : r), rows = []; let u = null;
    path.forEach((p, i) => { const d = unit(sub(path[Math.min(i + 1, path.length - 1)], path[Math.max(i - 1, 0)])); u = u ? unit(sub(u, d.map((v) => v * dot(u, d)))) : unit(cross(d, Math.abs(d[0]) > .8 ? [0, 1, 0] : [1, 0, 0])); const w = cross(d, u); rows.push(Array.from({ length: sides + 1 }, (_, k) => { const a = k / sides * TAU, n = add(u.map((v) => v * Math.cos(a)), w, Math.sin(a)); return [add(p, n, rad(i)), n]; })); });
    grid(part, mat, rows); if (!caps) return;
    for (const [e, s] of [[0, -1], [path.length - 1, 1]]) { const d = unit(sub(path[Math.min(e + 1, path.length - 1)], path[Math.max(e - 1, 0)])).map((v) => v * s), h = heap(part, mat), o = h.p.length / 3; for (const [p] of rows[e].slice(0, sides)) { h.p.push(...sub(p, at[part])); h.n.push(...d); } for (let k = 1; k < sides - 1; k++) h.i.push(...(s > 0 ? [o, o + k, o + k + 1] : [o, o + k + 1, o + k])); }
  }
  const arc = (c, r, a, b, n, x = 0) => Array.from({ length: n + 1 }, (_, i) => { const t = a + (b - a) * i / n; return [c[0] + x, c[1] + Math.sin(t) * r, c[2] + Math.cos(t) * r]; });
  /** A ring about the x axis with a cross-section of [x, radius] points; smooth */
  function ring(part, mat, c, shape, n, a0 = 0, a1 = TAU) {
    const rows = Array.from({ length: n + 1 }, (_, i) => { const t = a0 + (a1 - a0) * i / n, s = Math.sin(t), k = Math.cos(t); return shape.map(([x, r], j) => { const p = shape[(j + shape.length - 1) % shape.length], q = shape[(j + 1) % shape.length], open = shape[0] !== shape[shape.length - 1], u = open && !j ? shape[0] : p, v = open && j === shape.length - 1 ? shape[j] : q, d = unit([v[1] - u[1], -(v[0] - u[0]), 0]); return [[c[0] + x, c[1] + s * r, c[2] + k * r], [d[0], d[1] * s, d[1] * k]]; }); }); grid(part, mat, rows);
  }
  const round = (r, big, n) => { const s = Array.from({ length: n }, (_, i) => { const a = -i / n * TAU; return [Math.sin(a) * r, big + Math.cos(a) * r]; }); s.push(s[0]); return s; };

  // ---- wheels: tyre, rim, hub and spokes that cross
  const tyre = .017;
  for (const [part, z] of [['wheelF', BASE], ['wheelR', -BASE]]) {
    const c = [0, R, z], n = pick(44, 28, 16);
    ring(part, 'rubber', c, round(tyre, R - tyre, pick(9, 6, 4)), n);
    ring(part, 'chrome', c, [[.013, R - .030], [.013, R - .043], [-.013, R - .043], [-.013, R - .030], [.013, R - .030]].reverse(), n);
    pipe(part, 'metal', [[-.05, R, z], [.05, R, z]], .008, pick(8, 6, 4)); if (lod < 2) pipe(part, 'chrome', [[-.032, R, z], [.032, R, z]], .017, pick(12, 7, 4));
    const N = pick(28, 18, 10), w = pick(.0014, .0019, .003);
    for (let i = 0; i < N; i++) { const a = i / N * TAU, b = a + (i % 4 < 2 ? .75 : -.75), s = i % 2 ? 1 : -1; pipe(part, 'chrome', [[s * .027, R + Math.sin(b) * .017, z + Math.cos(b) * .017], [s * .004, R + Math.sin(a) * (R - .042), z + Math.cos(a) * (R - .042)]], w, 3, false); }
    if (part === 'wheelR' && lod < 2) ring(part, 'metal', c, [[-.047, .016], [-.047, .036], [-.042, .036], [-.042, .016], [-.047, .016]], pick(16, 9)); // the small cog
  }

  // ---- frame: the classic diamond
  const S = pick(10, 7, 4), top = [0, .80, -.262], low = steer(-.055), high = steer(.10), saddle = [0, .885, -.292], rear = [0, R, -BASE], T = .0145;
  pipe('body', 'paint', [low, high], .021, S); pipe('body', 'paint', [BB, add(low, [0, .022, 0])], .0165, S, false); pipe('body', 'paint', [BB, top], T, S, false); pipe('body', 'paint', [[0, .775, -.257], add(high, [0, -.03, .006])], T, S, false);
  pipe('body', 'metal', [[-.036, BB[1], BB[2]], [.036, BB[1], BB[2]]], .022, S); pipe('body', 'chrome', [top, saddle], .0125, S, false);
  for (const s of [1, -1]) { pipe('body', 'paint', [[s * .012, BB[1], BB[2] - .02], [s * .034, .305, -.20], [s * .052, rear[1], rear[2]]], .009, pick(7, 5, 3), false); pipe('body', 'paint', [[s * .013, .785, -.262], [s * .045, .62, -.35], [s * .052, rear[1], rear[2]]], .0075, pick(7, 5, 3), false); }
  if (lod < 2) for (const r of [low, high]) pipe('body', 'cream', [add(r, AXIS, -.012), add(r, AXIS, .012)], .024, S); // bands on the head tube
  // chain on the right: over and under, and a guard above it
  const ringR = .092, cog = .036, X = -.0445; for (const s of [1, -1]) pipe('body', 'black', [[X, BB[1] + s * ringR, BB[2]], [X, R + s * cog, -BASE]], pick(.0045, .005, .007), 4, false);
  { const g = [[X - .008, BB[1] + ringR + .012, BB[2] + .045], [X - .008, BB[1] + ringR + .016, BB[2] - .03], [X - .008, R + cog + .022, -BASE + .02]]; pipe('body', 'paint', g, pick(.008, .008, .01), pick(6, 4, 3)); }
  // mudguards
  const guard = (part, z, a, b, n) => { const c = [0, R, z], r = R + .022, sh = [[-.026, r - .012], [-.018, r], [0, r + .004], [.018, r], [.026, r - .012]]; ring(part, 'paint', c, pick(sh, [sh[0], sh[2], sh[4]], [sh[0], sh[4]]), n, a, b); };
  guard('body', -BASE, .38, 2.95, pick(22, 13, 7)); guard('fork', BASE, .72, 2.75, pick(18, 11, 6));
  if (lod < 2) for (const s of [1, -1]) { pipe('body', 'chrome', [[s * .05, R, -BASE], [s * .027, R + .10, -BASE - .345]], .0025, 4, false); pipe('fork', 'chrome', [[s * .045, R, BASE], [s * .027, R + .225, BASE + .276]], .0025, 4, false); }
  // luggage rack
  const rk = .735; for (const s of [1, -1]) { pipe('body', 'chrome', [[s * .02, rk + .015, -.285], [s * .062, rk, -.36], [s * .062, rk, -.72], [s * .03, rk, -.75]], .0055, pick(6, 4, 3)); pipe('body', 'chrome', [[s * .062, rk, -.60], [s * .055, R + .01, -BASE]], .0045, pick(5, 4, 3), false); }
  for (const z of pick([-.40, -.50, -.60, -.70], [-.42, -.55, -.70], [-.70])) pipe('body', 'chrome', [[-.062, rk, z], [.062, rk, z]], .0045, pick(5, 4, 3), false);
  // saddle: rings from the nose to the back, and two springs below
  { const rows = [[-.03, .014, .012], [.0, .030, .020], [.07, .036, .028], [.15, .062, .036], [.21, .088, .042], [.255, .084, .040], [.275, .05, .026]], n = pick(14, 8, 5), z0 = -.155, y0 = .915, list = rows.map(([d, w, h]) => Array.from({ length: n + 1 }, (_, k) => { const a = k / n * TAU, x = Math.cos(a), y = Math.sin(a), sink = d > .05 && d < .2 && y > 0 ? .006 : 0; return [[x * w, y0 - .01 + y * h * (y > 0 ? .55 : 1) - sink + (d > .2 ? .008 : 0), z0 - d], unit([x / w, y / h, d < .01 ? .6 * 20 : d > .26 ? -.6 * 20 : 0])]; }));
    const cap = (r, d) => { const c = [0, r.reduce((s, q) => s + q[0][1], 0) / r.length, r[0][0][2]]; return r.map(() => [c, [0, 0, d]]); }; grid('body', 'leather', [cap(list[0], 1), ...list, cap(list.at(-1), -1)]);
    if (lod < 2) for (const s of [1, -1]) pipe('body', 'chrome', pick(Array.from({ length: 33 }, (_, i) => [s * .045 + Math.cos(i * .8) * .012, .845 + i * .0014, -.365 + Math.sin(i * .8) * .012]), [[s * .045, .845, -.365], [s * .045, .89, -.365]]), pick(.003, .011), pick(4, 5), false); pipe('body', 'metal', [[0, .872, -.25], [0, .872, -.375]], .010, S); }
  // tail reflector under the rack, a stand folded along the rear fork, a pump on the frame
  pipe('body', 'tailL', [[0, .66, -.755], [0, .66, -.772]], pick(.026, .026, .03), pick(14, 8, 5)); if (lod < 2) { pipe('body', 'metal', [[.055, .30, -.17], [.075, .27, -.44]], .008, 6); pipe('body', 'cream', [[.026, .42, -.115], [.026, .68, -.205]], .011, pick(8, 5)); }

  // ---- fork
  const crown = steer(-.075), hub = [0, R, BASE]; pipe('fork', 'chrome', [add(crown, [-.045, 0, 0]), add(crown, [.045, 0, 0])], .014, S);
  for (const s of [1, -1]) pipe('fork', 'paint', [add(crown, [s * .04, 0, 0]), add(add(hub, [s * .046, 0, 0]), sub(crown, hub), .35), [s * .048, R, BASE]], [.012, .010, .0075], pick(8, 5, 3), false);

  // ---- handlebar, swept back, with grips, a bell, levers and a lamp
  const stem = steer(.215); pipe('steer', 'chrome', [high, stem], .011, S); const clamp = add(stem, [0, .012, .055]); pipe('steer', 'chrome', [stem, clamp], .012, S);
  const half = (s) => [[0, 0, 0], [.07, .004, .012], [.15, .035, .012], [.215, .052, -.03], [.255, .052, -.10], [.272, .046, -.165]].map((q) => add(clamp, [q[0] * s, q[1], q[2]]));
  for (const s of [1, -1]) { const h = lod < 2 ? half(s) : half(s).filter((_, i) => i !== 1); pipe('steer', 'chrome', h, .0105, S); const a = h.at(-2), b = h.at(-1); pipe('steer', 'leather', [add(a, sub(b, a), -.15), add(b, sub(b, a), .55)], .0165, S); if (lod < 2) pipe('steer', 'chrome', [add(h.at(-3), [0, -.02, 0]), add(a, [s * .012, -.045, 0]), add(b, [s * .01, -.045, 0])], .0045, 4); }
  if (lod < 2) { const b = add(clamp, [.115, .045, .012]); { const r = .026, n = pick(12, 7), rows = pick([0, .35, .7, 1], [0, .5, 1]).map((t) => { const e = t * TAU / 4; return Array.from({ length: n + 1 }, (_, k) => { const a = -k / n * TAU, d = [Math.cos(a) * Math.cos(e), Math.sin(e), Math.sin(a) * Math.cos(e)]; return [add(b, d.map((v) => v * r)), d]; }); }); grid('steer', 'chrome', rows); } }
  { const l = add(clamp, [0, -.085, .055]), n = pick(14, 8, 5); pipe('steer', 'chrome', [add(l, [0, .004, -.055]), add(l, [0, .002, -.03]), l], [.018, .034, .037], n); pipe('steer', 'head', [l, add(l, [0, 0, .007])], .034, n); pipe('steer', 'metal', [add(l, [0, .01, -.045]), add(clamp, [0, -.01, 0])], .006, 4, false); }

  // ---- chain ring, arms and pedals: the left arm points forward (+z), the right one back
  const n = pick(26, 16, 9), c = [0, BB[1], BB[2]]; ring('crank', 'metal', c, [[X - .003, ringR - .014], [X - .003, ringR + .004], [X + .003, ringR + .004], [X + .003, ringR - .014], [X - .003, ringR - .014]], n);
  for (let i = 0; i < pick(5, 5, 3); i++) { const a = i / pick(5, 5, 3) * TAU; pipe('crank', 'metal', [[X, BB[1] + Math.sin(a) * .016, BB[2] + Math.cos(a) * .016], [X, BB[1] + Math.sin(a) * (ringR - .010), BB[2] + Math.cos(a) * (ringR - .010)]], .006, 4, false); }
  pipe('crank', 'chrome', [[-.062, BB[1], BB[2]], [.062, BB[1], BB[2]]], .010, pick(8, 6, 4));
  for (const s of [1, -1]) { const e = [s * .072, BB[1], BB[2] + s * ARM]; pipe('crank', 'chrome', [[s * .060, BB[1], BB[2]], e], [.013, .009], pick(8, 5, 4)); pipe('crank', 'metal', [e, [s * .19, e[1], e[2]]], .005, 5); pipe('crank', 'black', [[s * .094, e[1], e[2]], [s * .186, e[1], e[2]]], .016, pick(8, 6, 4)); }

  // ---- one binary glTF
  const J = { asset: { version: '2.0', generator: 'velosiped.mjs' }, scene: 0, scenes: [{ nodes: [] }], nodes: [], meshes: [], materials: NAMES.map((name) => { const [c3, metallicFactor, roughnessFactor] = MATS[name]; return { name, doubleSided: true, pbrMetallicRoughness: { baseColorFactor: [...c3, 1], metallicFactor, roughnessFactor } }; }), accessors: [], bufferViews: [], buffers: [] }, bins = []; let size = 0, tris = 0;
  const put = (a, type, componentType, target, more = {}) => { const b = Buffer.from(a.buffer), pad = (4 - (b.length % 4)) % 4; J.bufferViews.push({ buffer: 0, byteOffset: size, byteLength: b.length, target }); bins.push(b, Buffer.alloc(pad)); size += b.length + pad; J.accessors.push({ bufferView: J.bufferViews.length - 1, componentType, type, count: a.length / (type === 'SCALAR' ? 1 : 3), ...more }); return J.accessors.length - 1; };
  for (const name of ['body', 'steer', 'fork', 'wheelF', 'wheelR', 'crank']) {
    const primitives = Object.entries(parts[name]).map(([mat, h]) => { const p = new Float32Array(h.p), lo = [1e9, 1e9, 1e9], hi = [-1e9, -1e9, -1e9]; p.forEach((v, i) => { lo[i % 3] = Math.min(lo[i % 3], v); hi[i % 3] = Math.max(hi[i % 3], v); }); turnOut(h); tris += h.i.length / 3; return { attributes: { POSITION: put(p, 'VEC3', 5126, 34962, { min: lo, max: hi }), NORMAL: put(new Float32Array(h.n), 'VEC3', 5126, 34962) }, indices: put(new Uint16Array(h.i), 'SCALAR', 5123, 34963), material: NAMES.indexOf(mat) }; });
    J.meshes.push({ name, primitives }); J.scenes[0].nodes.push(J.nodes.length); J.nodes.push({ name, mesh: J.meshes.length - 1, translation: at[name] });
  }
  J.buffers.push({ byteLength: size }); let js = Buffer.from(JSON.stringify(J)); js = Buffer.concat([js, Buffer.alloc((4 - (js.length % 4)) % 4, 32)]); const head = Buffer.alloc(20), bh = Buffer.alloc(8), total = 28 + js.length + size;
  head.write('glTF'); head.writeUInt32LE(2, 4); head.writeUInt32LE(total, 8); head.writeUInt32LE(js.length, 12); head.write('JSON', 16); bh.writeUInt32LE(size, 0); bh.write('BIN\0', 4); const file = Buffer.concat([head, js, bh, ...bins]);
  const g = half(1), a = g.at(-2), b = g.at(-1); return { file, tris, grip: add(b, sub(b, a), .15) };
}
for (const lod of [0, 1, 2]) { const m = model(lod); writeFileSync(`${OUT}chigirtka.lod${lod}.glb`, m.file); console.log(`lod${lod}: ${m.tris} triangles, ${m.file.length} bytes; left grip at ${m.grip.map((v) => v.toFixed(3))}`); }
