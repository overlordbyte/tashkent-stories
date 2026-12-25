// Traffic light poles, lamps and painted stop lines around the player. Four draw calls in all.
import { at } from './network.js';
export function createLights({ THREE, scene, net, shadows }) {
  const MAX = 150, T = THREE, m4 = new T.Matrix4(), q = new T.Quaternion(), p = new T.Vector3(), p3 = new T.Vector3(), one = new T.Vector3(1, 1, 1), up = new T.Vector3(0, 1, 0), s3 = new T.Vector3(), col = new T.Color();
  const join = (list) => { const P = [], N = [], C = [], I = []; for (const [g, c] of list) { const o = P.length / 3, a = g.attributes, k = new T.Color(c); for (let i = 0; i < a.position.count; i++) { P.push(a.position.getX(i), a.position.getY(i), a.position.getZ(i)); N.push(a.normal.getX(i), a.normal.getY(i), a.normal.getZ(i)); C.push(k.r, k.g, k.b); } for (const i of g.index.array) I.push(o + i); g.dispose(); } const g = new T.BufferGeometry(); g.setAttribute('position', new T.Float32BufferAttribute(P, 3)); g.setAttribute('normal', new T.Float32BufferAttribute(N, 3)); g.setAttribute('color', new T.Float32BufferAttribute(C, 3)); g.setIndex(I); return g; };
  // built facing +Z (towards the drivers); the arm reaches over the road, to +X as the pole stands on the drivers' right
  const box = (x, y, z, a, b, c) => new T.BoxGeometry(a, b, c).translate(x, y, z), rod = (r, h, y) => new T.CylinderGeometry(r * 0.75, r, h, 7).translate(0, y, 0), HEAD = '#1d2226', POLE = '#7d868c';
  const head = (x, y) => [[box(x, y, 0.16, 0.34, 1.02, 0.2), HEAD], ...[0.31, 0, -0.31].map((d) => [box(x, y + d + 0.14, 0.33, 0.27, 0.03, 0.16), HEAD])];
  const small = join([[rod(0.08, 3.6, 1.8), POLE], ...head(0, 3.0)]), tall = join([[rod(0.12, 6.4, 3.2), POLE], [box(2.6, 6.1, 0, 5.3, 0.1, 0.1), POLE], ...head(0, 3.0), ...head(4.7, 5.9)]);
  const mat = new T.MeshLambertMaterial({ vertexColors: true }), mesh = (g, m, n, order = 0) => { const o = new T.InstancedMesh(g, m, n); o.count = 0; o.frustumCulled = false; o.renderOrder = order; scene.add(o); return o; };
  const A = mesh(small, mat, MAX), B = mesh(tall, mat, MAX); A.castShadow = B.castShadow = shadows;
  const lamps = mesh(new T.CircleGeometry(0.115, 14), new T.MeshBasicMaterial({ toneMapped: false }), MAX * 6); lamps.setColorAt(0, col.set('#000'));
  const c = document.createElement('canvas'); c.width = c.height = 32; const g = c.getContext('2d'), r = g.createRadialGradient(16, 16, 0, 16, 16, 16); r.addColorStop(0, '#555'); r.addColorStop(0.35, '#161616'); r.addColorStop(1, '#000'); g.fillStyle = r; g.fillRect(0, 0, 32, 32);
  const halo = mesh(new T.PlaneGeometry(1.1, 1.1), new T.MeshBasicMaterial({ map: new T.CanvasTexture(c), transparent: true, depthWrite: false, blending: T.AdditiveBlending, toneMapped: false, fog: false }), MAX * 2, 4); halo.setColorAt(0, col.set('#000'));
  const bars = mesh(new T.PlaneGeometry(1, 1).rotateX(-Math.PI / 2), new T.MeshLambertMaterial({ color: '#e9e6de', depthWrite: false, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2 }), MAX, 10.5); // after the ground, which is painted after the solid things
  const ON = { r: '#ff2a1a', y: '#ffb01f', g: '#1fff77' }, OFF = { r: '#2c0706', y: '#2b1d05', g: '#05250f' };
  const down = new Map(), id = (x, z) => Math.round(x * 5) + ',' + Math.round(z * 5); let poles = [];
  let list = [], heads = [], seenVersion = -1, cx = 1e9, cz = 1e9, state = '';

  function place(x, z) { // gather the approaches near the player
    list = []; heads = []; poles = []; A.count = B.count = bars.count = 0; const o = [0, 0, 0, 0, 0];
    for (const e of net.around(x, z, 330)) { if (!e.x.s0 && !e.x.s1 && !e.x.m) continue; for (const dir of e.ow ? [1] : [1, -1]) { const n = net.laneCount(e), l = net.lane(e, dir, n - 1); for (const k of l.lights) if (k.s > 0 && k.s <= l.L) { at(l, k.s, o); const d = Math.hypot(o[0] - x, o[1] - z); if (d < 330) list.push({ d, l, k, n, e, o: [...o] }); } } }
    list.sort((a, b) => a.d - b.d); list.length = Math.min(list.length, MAX);
    for (const { l, k, n, e, o } of list) {
      const [X, Z, H, dx, dz] = o, rx = -dz, rz = dx, q0 = net.span(e), edge = q0.r - net.laneOffset(e, n - 1) + 0.75, big = n > 1 && e.w > 8;
      const yaw = Math.atan2(-dx, -dz), px = X + rx * edge + dx * 0.8, pz = Z + rz * edge + dz * 0.8, M = big ? B : A, lies = down.has(id(px, pz)); q.setFromAxisAngle(up, yaw); poles.push({ x: px, z: pz, h: H, big, yaw }); if (!lies) M.setMatrixAt(M.count++, m4.compose(p.set(px, H, pz), q, one));
      const wide = q0.W - (e.ow ? 0.8 : 0.4), mid = edge - 0.75 - q0.W / 2; bars.setMatrixAt(bars.count++, m4.compose(p.set(X + rx * mid, H + 0.015, Z + rz * mid), q, s3.set(wide, 1, 0.4)));
      if (!lies) for (const [ax, y] of big ? [[0, 3], [4.7, 5.9]] : [[0, 3]]) { const fx = Math.sin(yaw), fz = Math.cos(yaw), hx = px + fz * ax + fx * 0.275, hz = pz - fx * ax + fz * 0.275; heads.push({ c: k.c, g: k.g, x: hx, y: H + y, z: hz, fx, fz, q: q.clone() }); }
    }
    let i = 0; for (const h of heads) for (const d of [0.31, 0, -0.31]) lamps.setMatrixAt(i++, m4.compose(p.set(h.x, h.y + d, h.z), h.q, one)); lamps.count = i; halo.count = heads.length; state = '';
    for (const m of [A, B, bars, lamps]) m.instanceMatrix.needsUpdate = true;
  }
  return {
    // the poles as things to drive into, with the same functions as the city's own posts; car/posts.js lets them fall
    posts(x, z, r = 3) { const l = []; for (const o of poles) { const d = Math.hypot(o.x - x, o.z - z); if (d < r && !down.has(id(o.x, o.z)) && Math.abs(o.h) < 0.5) l.push({ x: o.x, z: o.z, radius: o.big ? 0.11 : 0.075, height: o.big ? 6.4 : 3.6, kind: 2, d }); } return l; },
    fell(p) { const k = id(p.x, p.z), o = poles.find((e) => id(e.x, e.z) === k); if (!o || down.has(k)) return null; down.set(k, 1); cx = 1e9; const m = new T.InstancedMesh(o.big ? tall : small, mat, 1); m.setMatrixAt(0, m4.compose(p3.set(0, 0, 0), q.setFromAxisAngle(up, o.yaw), one)); return [m]; },
    stand(p) { down.delete(id(p.x, p.z)); cx = 1e9; },
    step(x, z) {
      if (net.version !== seenVersion || Math.hypot(x - cx, z - cz) > 60) { seenVersion = net.version; cx = x; cz = z; place(x, z); }
      const now = heads.map((h) => net.phase(h.c, h.g)).join(''); if (now === state) return; state = now;
      heads.forEach((h, i) => { const s = now[i]; ['r', 'y', 'g'].forEach((k, j) => lamps.setColorAt(i * 3 + j, col.set((k === s ? ON : OFF)[k]))); halo.setMatrixAt(i, m4.compose(p.set(h.x + h.fx * 0.06, h.y + { r: 0.31, y: 0, g: -0.31 }[s], h.z + h.fz * 0.06), h.q, one)); halo.setColorAt(i, col.set(ON[s])); });
      if (heads.length) { lamps.instanceColor.needsUpdate = halo.instanceColor.needsUpdate = halo.instanceMatrix.needsUpdate = true; }
    },
    get heads() { return heads; }, get list() { return list; }, // list: one entry per stop line, {l: outer lane, k: light, e: road, o: [x, z, h, dx, dz]}
    dispose() { for (const m of [A, B, lamps, halo, bars]) { scene.remove(m); m.geometry.dispose(); m.material.map?.dispose(); m.material.dispose(); m.dispose(); } },
  };
}
