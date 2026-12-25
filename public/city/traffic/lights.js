// Traffic lights around the player as they stand in Tashkent: masts, a small head at eye level, counting seconds, the walking man
// at the crossings, and the painted stop lines. Six draw calls in all: three kinds of post, every lit face, the glow, the lines.
import { at } from './network.js';
export function createLights({ THREE, scene, net, shadows, city = null, zebras = null }) {
  const MAX = 150, FACES = 2400, NEAR = 140, T = THREE, m4 = new T.Matrix4(), q = new T.Quaternion(), p = new T.Vector3(), p3 = new T.Vector3(), one = new T.Vector3(1, 1, 1), up = new T.Vector3(0, 1, 0), s3 = new T.Vector3(), col = new T.Color();
  const join = (list) => { const P = [], N = [], C = [], I = []; for (const [g, c] of list) { const o = P.length / 3, a = g.attributes, k = new T.Color(c); for (let i = 0; i < a.position.count; i++) { P.push(a.position.getX(i), a.position.getY(i), a.position.getZ(i)); N.push(a.normal.getX(i), a.normal.getY(i), a.normal.getZ(i)); C.push(k.r, k.g, k.b); } for (const i of g.index.array) I.push(o + i); g.dispose(); } const g = new T.BufferGeometry(); g.setAttribute('position', new T.Float32BufferAttribute(P, 3)); g.setAttribute('normal', new T.Float32BufferAttribute(N, 3)); g.setAttribute('color', new T.Float32BufferAttribute(C, 3)); g.setIndex(I); return g; };
  // built facing +Z (towards the drivers); the arm reaches over the road, to +X as the pole stands on the drivers' right
  const box = (x, y, z, a, b, c) => new T.BoxGeometry(a, b, c).translate(x, y, z), rod = (r, h, x = 0) => new T.CylinderGeometry(r * 0.75, r, h, 8, 1, true).translate(x, h / 2, 0), HEAD = '#15181a', EDGE = '#eceeec', POLE = '#b4babd', FOOT = '#8e9599';
  const visor = (x, y, z, r, l) => { const g = new T.CylinderGeometry(r, r * 1.04, l, 8, 1, true, Math.PI * 0.42, Math.PI * 1.16).rotateX(Math.PI / 2).rotateZ(Math.PI / 2 * 0); g.translate(x, y, z + l / 2); return g; };
  // k: size. With the seconds (side: where their box stands, +1 or -1) the white-edged plate behind is wider
  const STEP = 0.32, head = (x, y, k = 1, side = 0) => { const w = side ? 0.9 : 0.5, c = x + side * 0.2 * k; return [...(k === 1 ? [[box(c, y, 0.09, w + 0.1, 1.24, 0.02), EDGE], [box(c, y, 0.105, w, 1.14, 0.02), HEAD]] : []), [box(x, y, 0.19, 0.33 * k, 1.0 * k, 0.17), HEAD], ...[STEP, 0, -STEP].map((d) => [visor(x, y + d * k, 0.27, 0.142 * k, 0.17 * k), HEAD]), ...(side ? [[box(x + side * 0.4, y, 0.17, 0.4, 0.36, 0.13), HEAD]] : [])]; };
  const small = join([[rod(0.075, 3.75), POLE], [box(0, 0.06, 0, 0.26, 0.12, 0.26), FOOT], ...head(0, 3.05, 1, 1), ...head(0, 1.75, 0.5)]);
  const tall = join([[rod(0.12, 6.5), POLE], [box(0, 0.08, 0, 0.4, 0.16, 0.4), FOOT], [new T.CylinderGeometry(0.045, 0.075, 5.4, 6, 1, true).rotateZ(-Math.PI / 2).translate(2.7, 6.2, 0), POLE], [box(1.0, 5.85, 0, 0.05, 0.05, 0.05), POLE], ...head(0, 3.05, 1, 1), ...head(0, 1.75, 0.5), ...head(4.7, 5.9, 1, -1)]);
  const walk = join([[rod(0.055, 2.75), POLE], [box(0, 0.05, 0, 0.2, 0.1, 0.2), FOOT], [box(0, 2.35, 0.14, 0.32, 0.64, 0.16), HEAD], [box(0, 2.68, 0.28, 0.32, 0.02, 0.14), HEAD], [box(0, 2.35, 0.26, 0.32, 0.02, 0.1), HEAD]]);
  const mat = new T.MeshLambertMaterial({ vertexColors: true, side: T.DoubleSide }), mesh = (g, m, n, order = 0) => { const o = new T.InstancedMesh(g, m, n); o.count = 0; o.frustumCulled = false; o.renderOrder = order; scene.add(o); return o; };
  const A = mesh(small, mat, MAX), B = mesh(tall, mat, MAX), W = mesh(walk, mat, MAX); A.castShadow = B.castShadow = shadows;

  // ---------- every lit face takes one picture of a sheet of 16: lens, ten digits, standing man, walking man twice, dark
  const LENS = 0, DIGIT = 1, STAND = 11, WALK = 12, DARK = 14, S = 64, sheet = document.createElement('canvas'); sheet.width = sheet.height = S * 4;
  { const g = sheet.getContext('2d'), cell = (i, f) => { g.save(); g.translate((i % 4) * S, (i >> 2) * S); g.beginPath(); g.rect(0, 0, S, S); g.clip(); f(); g.restore(); }, line = (w, ...P) => { g.lineWidth = w; g.lineCap = g.lineJoin = 'round'; g.beginPath(); P.forEach(([x, y], i) => g[i ? 'lineTo' : 'moveTo'](x, y)); g.stroke(); };
    g.fillStyle = '#060707'; g.fillRect(0, 0, S * 4, S * 4); g.fillStyle = g.strokeStyle = '#fff';
    cell(LENS, () => { g.fillStyle = '#9a9a9a'; g.beginPath(); g.arc(32, 32, 30, 0, 7); g.fill(); g.fillStyle = '#fff'; for (let r = 0; r < 5; r++) for (let i = 0, n = r ? r * 6 : 1; i < n; i++) { g.beginPath(); g.arc(32 + Math.cos((i / n) * 6.283) * r * 6.4, 32 + Math.sin((i / n) * 6.283) * r * 6.4, 2.7, 0, 7); g.fill(); } });
    const SEG = [[18, 8, 46, 8], [48, 10, 48, 30], [48, 34, 48, 54], [18, 56, 46, 56], [16, 34, 16, 54], [16, 10, 16, 30], [18, 32, 46, 32]], ON = ['012345', '12', '01643', '01236', '1256', '02356', '023456', '012', '0123456', '012356'];
    ON.forEach((s, n) => cell(DIGIT + n, () => { for (const i of s) { const [a, b, c, d] = SEG[i]; line(8, [a, b], [c, d]); } }));
    const man = (legs, arms) => () => { g.beginPath(); g.arc(32, 11, 6.5, 0, 7); g.fill(); line(11, [32, 25], [32, 36]); for (const l of legs) line(6, ...l); for (const l of arms) line(5, ...l); };
    cell(STAND, man([[[29, 38], [28, 58]], [[35, 38], [36, 58]]], [[[26, 23], [23, 40]], [[38, 23], [41, 40]]])); cell(WALK, man([[[32, 38], [25, 47], [17, 57]], [[33, 38], [41, 46], [43, 58]]], [[[29, 24], [20, 34]], [[36, 24], [45, 35]]])); cell(WALK + 1, man([[[32, 38], [30, 48], [26, 58]], [[33, 38], [38, 47], [35, 58]]], [[[29, 24], [25, 37]], [[36, 24], [40, 37]]])); }
  const map = new T.CanvasTexture(sheet); map.colorSpace = T.SRGBColorSpace; map.anisotropy = 4;
  const fm = new T.MeshBasicMaterial({ map, toneMapped: false }); fm.onBeforeCompile = (s) => { s.vertexShader = s.vertexShader.replace('#include <common>', '#include <common>\nattribute float cell;').replace('#include <uv_vertex>', '#include <uv_vertex>\nvMapUv = (uv * .96 + .02 + vec2(mod(cell, 4.), 3. - floor(cell / 4.))) * .25;'); }; fm.customProgramCacheKey = () => 'lightfaces';
  const fg = new T.PlaneGeometry(1, 1), cells = new T.InstancedBufferAttribute(new Float32Array(FACES), 1); cells.setUsage(T.DynamicDrawUsage); fg.setAttribute('cell', cells); const faces = mesh(fg, fm, FACES); faces.setColorAt(0, col.set('#000'));

  const c = document.createElement('canvas'); c.width = c.height = 32; const g = c.getContext('2d'), r = g.createRadialGradient(16, 16, 0, 16, 16, 16); r.addColorStop(0, '#555'); r.addColorStop(0.35, '#161616'); r.addColorStop(1, '#000'); g.fillStyle = r; g.fillRect(0, 0, 32, 32);
  const halo = mesh(new T.PlaneGeometry(1.1, 1.1), new T.MeshBasicMaterial({ map: new T.CanvasTexture(c), transparent: true, depthWrite: false, blending: T.AdditiveBlending, toneMapped: false, fog: false }), MAX * 2, 4); halo.setColorAt(0, col.set('#000'));
  const bars = mesh(new T.PlaneGeometry(1, 1).rotateX(-Math.PI / 2), new T.MeshLambertMaterial({ color: '#e9e6de', depthWrite: false, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2 }), MAX, 10.5); // after the ground, which is painted after the solid things
  const tint = (o) => Object.fromEntries(Object.entries(o).map(([k, v]) => [k, new T.Color(v)])), ON = tint({ r: '#ff2a1a', y: '#ffb01f', g: '#1fff77' }), OFF = tint({ r: '#2c0706', y: '#2b1d05', g: '#05250f' }), NONE = new T.Color('#000');
  const down = new Map(), id = (x, z) => Math.round(x * 5) + ',' + Math.round(z * 5); let poles = []; // what stands, for posts(); what lies
  let list = [], heads = [], men = [], keys = new Map(), seenVersion = -1, cx = 1e9, cz = 1e9, state = '', beat = 0;

  function place(x, z) { // gather the approaches near the player
    list = []; heads = []; men = []; poles = []; keys = new Map(); A.count = B.count = W.count = bars.count = 0; const o = [0, 0, 0, 0, 0], key = (c, g) => { const k = c.id * 2 + g; if (!keys.has(k)) keys.set(k, { c, g, s: 'r', left: 0 }); return keys.get(k); }; let n = 0;
    const face = (h, a, y, w, tall = w, out = 0) => { if (n >= FACES) return -1; faces.setMatrixAt(n, m4.compose(p.set(h.x + h.fz * a + h.fx * out, h.y + y, h.z - h.fx * a + h.fz * out), h.q, s3.set(w, tall, 1))); return n++; };
    for (const e of net.around(x, z, 330)) { if (!e.x.s0 && !e.x.s1 && !e.x.m) continue; for (const dir of e.ow ? [1] : [1, -1]) { const n = net.laneCount(e), l = net.lane(e, dir, n - 1); for (const k of l.lights) if (k.s > 0 && k.s <= l.L) { at(l, k.s, o); const d = Math.hypot(o[0] - x, o[1] - z); if (d < 330) list.push({ d, l, k, n, e, o: [...o] }); } } }
    list.sort((a, b) => a.d - b.d); list.length = Math.min(list.length, MAX);
    for (const { d, l, k, n, e, o } of list) {
      const [X, Z, H, dx, dz] = o, rx = -dz, rz = dx, q0 = net.span(e), edge = q0.r - net.laneOffset(e, n - 1) + 0.75, big = n > 1 && e.w > 8;
      const yaw = Math.atan2(-dx, -dz), px = X + rx * edge + dx * 0.8, pz = Z + rz * edge + dz * 0.8, M = big ? B : A, lies = down.has(id(px, pz)); q.setFromAxisAngle(up, yaw); poles.push({ x: px, z: pz, h: H, r: big ? 0.11 : 0.075, tall: big ? 6.4 : 3.75, yaw, g: big ? tall : small }); if (!lies) M.setMatrixAt(M.count++, m4.compose(p.set(px, H, pz), q, one));
      const wide = q0.W - (e.ow ? 0.8 : 0.4), mid = edge - 0.75 - q0.W / 2; bars.setMatrixAt(bars.count++, m4.compose(p.set(X + rx * mid, H + 0.015, Z + rz * mid), q, s3.set(wide, 1, 0.4)));
      const fx = Math.sin(yaw), fz = Math.cos(yaw), on = key(k.c, k.g); if (!lies) for (const [ax, y, side] of big ? [[0, 3.05, 1], [4.7, 5.9, -1]] : [[0, 3.05, 1]]) {
        const h = { on, c: k.c, g: k.g, x: px + fz * ax + fx * 0.285, y: H + y, z: pz - fx * ax + fz * 0.285, fx, fz, q: q.clone() }; heads.push(h); h.lamps = [STEP, 0, -STEP].map((t) => face(h, 0, t, 0.25)); if (d > NEAR) continue;
        h.count = [-0.085, 0.085].map((t) => face(h, side * 0.4 + t, 0, 0.17, 0.27, -0.045)); if (!ax) h.low = [STEP, 0, -STEP].map((t) => face(h, 0, 1.75 - 3.05 + t * 0.5, 0.125));
      }
    }
    // the walking man: a post at each end of a crossing that belongs to one of these lights, looking at the people on the other side
    const Q = zebras?.() || []; for (let i = 0; i < Q.length && W.count < MAX - 1; i += 4) {
      const X = Q[i] / 10, Z = Q[i + 1] / 10; if (Math.abs(X - x) > NEAR || Math.abs(Z - z) > NEAR) continue; const a = Q[i + 2] / 100, tx = Math.cos(a), tz = Math.sin(a), half = Q[i + 3] / 20 + 0.75; let best = null, bd = 45;
      for (const u of list) { const d = Math.hypot(u.o[0] - X, u.o[1] - Z); if (d < bd && Math.abs(tx * u.o[3] + tz * u.o[4]) > 0.8) { bd = d; best = u; } } if (!best || Math.abs(best.o[2]) > 0.3) continue;
      for (const k of [1, -1]) { const ex = X - tz * half * k + tx * 2.35 * k, ez = Z + tx * half * k + tz * 2.35 * k, fx = tz * k, fz = -tx * k, b = city?.roadAt?.(ex, ez, 0); if ((b && b.dist < b.width / 2 + 0.1) || city?.collide?.(ex, ez, 0.2, 0)) continue; q.setFromAxisAngle(up, Math.atan2(fx, fz)); poles.push({ x: ex, z: ez, h: 0, r: 0.055, tall: 2.75, yaw: Math.atan2(fx, fz), g: walk }); if (down.has(id(ex, ez))) continue; W.setMatrixAt(W.count++, m4.compose(p.set(ex, 0, ez), q, one)); const h = { on: key(best.k.c, best.k.g), x: ex + fx * 0.23, y: 2.35, z: ez + fz * 0.23, fx, fz, q: q.clone() }; h.lamps = [face(h, 0, 0.16, 0.27), face(h, 0, -0.16, 0.27)]; men.push(h); }
    }
    faces.count = n; halo.count = heads.length; state = ''; for (const m of [A, B, W, bars, faces]) m.instanceMatrix.needsUpdate = true;
  }
  const put = (i, cell, c) => { if (i >= 0) { cells.array[i] = cell; faces.setColorAt(i, c); } };
  function show(tick) {
    heads.forEach((h, i) => { const s = h.on.s; for (const l of [h.lamps, h.low]) if (l) ['r', 'y', 'g'].forEach((k, j) => put(l[j], LENS, (k === s ? ON : OFF)[k]));
      if (h.count) { const n = s === 'y' || h.on.left > 99 ? -1 : h.on.left; put(h.count[0], n > 9 ? DIGIT + ((n / 10) | 0) : DARK, n > 9 ? ON[s] : NONE); put(h.count[1], n >= 0 ? DIGIT + (n % 10) : DARK, n >= 0 ? ON[s] : NONE); }
      halo.setMatrixAt(i, m4.compose(p.set(h.x + h.fx * 0.18, h.y + { r: STEP, y: 0, g: -STEP }[s], h.z + h.fz * 0.18), h.q, one)); halo.setColorAt(i, ON[s]); });
    // people walk while the cars of this road have red; the man blinks for the last four seconds
    for (const h of men) { const go = h.on.s === 'r' && h.on.left > 3, blink = go && h.on.left <= 7 && tick % 2; put(h.lamps[0], go ? DARK : STAND, go ? NONE : ON.r); put(h.lamps[1], go && !blink ? WALK + (tick % 2) : DARK, go && !blink ? ON.g : NONE); }
    if (faces.count) { cells.needsUpdate = faces.instanceColor.needsUpdate = true; } if (heads.length) halo.instanceColor.needsUpdate = halo.instanceMatrix.needsUpdate = true;
  }
  return {
    // the poles as things to drive into, with the same functions as the city's own posts; car/posts.js lets them fall
    posts(x, z, r = 3) { const l = []; for (const o of poles) { const d = Math.hypot(o.x - x, o.z - z); if (d < r && !down.has(id(o.x, o.z)) && Math.abs(o.h) < 0.5) l.push({ x: o.x, z: o.z, radius: o.r, height: o.tall, kind: 2, d }); } return l; },
    fell(p) { const k = id(p.x, p.z), o = poles.find((e) => id(e.x, e.z) === k); if (!o || down.has(k)) return null; down.set(k, 1); cx = 1e9; const m = new T.InstancedMesh(o.g, mat, 1); m.setMatrixAt(0, m4.compose(p3.set(0, 0, 0), q.setFromAxisAngle(up, o.yaw), one)); return [m]; },
    stand(p) { down.delete(id(p.x, p.z)); cx = 1e9; },
    step(x, z) {
      if (net.version !== seenVersion || Math.hypot(x - cx, z - cz) > 60) { seenVersion = net.version; cx = x; cz = z; place(x, z); } else if (++beat % 4) return;
      const tick = Math.floor(net.now() * 2); let now = men.length ? tick + ':' : ''; for (const k of keys.values()) { k.s = net.phase(k.c, k.g); k.left = Math.ceil(net.left(k.c, k.g)); now += k.s + k.left; } if (now === state) return; state = now; show(tick);
    },
    get heads() { return heads; }, get men() { return men; }, get list() { return list; }, refresh() { seenVersion = -1; }, // list: one entry per stop line, {l: outer lane, k: light, e: road, o: [x, z, h, dx, dz]}
    dispose() { for (const m of [A, B, W, faces, halo, bars]) { scene.remove(m); m.geometry.dispose(); m.material.map?.dispose(); m.material.dispose(); m.dispose(); } },
  };
}
