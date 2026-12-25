// The PPX uniform: navy polo with neon shoulders and short sleeves, navy trousers, black cap, badge, radio, body lamp and tablet.
// The cloth is painted into the person's own texture from where each point sits on the body, so no model or picture is downloaded.
const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v)), SIZE = 1024, wait = () => new Promise((r) => setTimeout(r, 0)), done = new Map();
const NAVY = [23, 29, 52], TROUSERS = [20, 24, 42], NEON = [206, 240, 38], BLACK = [15, 16, 19], WHITE = [226, 230, 232], BOARD = [120, 176, 222];

// Painting takes 0.1 to 0.3 s, so it stops for the game after every 5 ms: `if (tired()) await rest();`
let since = 0; const tired = () => performance.now() - since > 5, rest = async () => { await wait(); since = performance.now(); };
// what is printed on the shirt, seen from outside: 1 m x 0.7 m, middle of the chest in the centre
function prints(back) {
  const c = document.createElement('canvas'); c.width = 1000; c.height = 700; const g = c.getContext('2d'); g.textAlign = 'center'; g.textBaseline = 'middle';
  if (back) { g.fillStyle = '#e8ecee'; g.font = '900 120px "Arial Black",Arial,sans-serif'; g.fillText('PPX', 500, 300, 230); g.strokeStyle = '#e8ecee'; g.lineWidth = 9; g.lineJoin = 'round'; g.strokeText('PPX', 500, 300, 230); g.font = '700 34px Arial,sans-serif'; g.fillText('POLITSIYA', 500, 385, 230); return g.getImageData(0, 0, 1000, 700); }
  for (const s of [-1, 1]) { g.save(); g.translate(500 + s * 86, 412); g.transform(1, 0, s * -0.14, 1, 0, 0); g.fillStyle = '#e8ecee'; for (let i = 0; i < 3; i++) { const y = (i - 1) * 54, o = (i - 1) * s * 4; g.beginPath(); g.moveTo(-31 + o, y - 28); g.lineTo(0 + o, y - 20); g.lineTo(31 + o, y - 28); g.lineTo(31 + o, y + 22); g.lineTo(0 + o, y + 30); g.lineTo(-31 + o, y + 22); g.fill(); }
    g.fillStyle = g.strokeStyle = '#141a30'; g.lineWidth = 5; g.lineJoin = 'round'; g.font = '900 42px "Arial Black",Arial,sans-serif'; ['P', 'P', 'X'].forEach((t, i) => { const y = (i - 1) * 54 + 3, o = (i - 1) * s * 4; g.fillText(t, o, y, 40); g.strokeText(t, o, y, 40); }); g.restore(); }
  return g.getImageData(0, 0, 1000, 700);
}
// one texture for the whole body, painted triangle by triangle
async function paint(T, rig, meshes) {
  const map = meshes[0].material.map, im = map.image; if (done.has(im)) return done.get(im);
  const job = (async () => {
    const mk = (n) => { const c = document.createElement('canvas'); c.width = c.height = n; const g = c.getContext('2d', { willReadFrequently: true }); g.imageSmoothingQuality = 'high'; return [c, g]; }; await rest();
    const [c, g] = mk(SIZE), [sm, sg] = mk(24); g.drawImage(im, 0, 0, SIZE, SIZE); sg.drawImage(im, 0, 0, 24, 24); const I = g.getImageData(0, 0, SIZE, SIZE), d = I.data, src = d.slice(), [, bg] = mk(SIZE); await rest(); bg.drawImage(sm, 0, 0, SIZE, SIZE); const soft = bg.getImageData(0, 0, SIZE, SIZE).data, lum = (a, i) => a[i] * 0.3 + a[i + 1] * 0.59 + a[i + 2] * 0.11;
    await rest(); const front = prints(false); await rest(); const rear = prints(true), J = (n) => rig.restT[rig.idx[n]], arms = [['L', 1], ['R', -1]].map(([s]) => { const a = J('upperArm' + s), e = J('foreArm' + s), h = J('hand' + s); return { a, e, h, u: e.clone().sub(a).normalize(), l: e.distanceTo(a), w: h.clone().sub(e).normalize() }; }), sy = arms[0].a.y, v = new T.Vector3();
    // skin colour of his own hands
    const skin = [0, 0, 0]; let n = 0; for (let y = Math.floor(SIZE * 0.84); y < SIZE; y += 5) for (let x = 0; x < SIZE; x += 5) { const i = (y * SIZE + x) * 4; if (src[i] > 130 && src[i] > src[i + 2] * 1.25) { for (let k = 0; k < 3; k++) skin[k] += src[i + k]; n++; } } for (let k = 0; k < 3; k++) skin[k] = n ? skin[k] / n : [196, 144, 116][k];
    const colour = (x, y, z, nx, ny, nz, arm, hand) => {
      if (hand > 0.5 || arm > 0.45) { const A = arms[x > 0 ? 0 : 1], past = ((x - A.h.x) * A.w.x + (y - A.h.y) * A.w.y + (z - A.h.z) * A.w.z); if (past > 0.028) return null; if (hand > 0.5 || past > -0.08) return skin; const t = ((x - A.a.x) * A.u.x + (y - A.a.y) * A.u.y + (z - A.a.z) * A.u.z) / A.l; if (t > 0.84) return skin; if (t > 0.79) return NAVY; if (t > 0.66) { const w = (z - A.a.z - (A.e.z - A.a.z) * t) * 16 + t * 26; return Math.abs(w - Math.floor(w) - 0.5) < 0.2 ? NAVY : WHITE; }
        const px = (z - A.a.z) / 0.036, py = (t - 0.4) / 0.13; if (Math.abs(nx) > 0.45 && px * px + py * py < 1) return px * px + py * py < 0.16 ? BOARD : px * px + py * py > 0.62 && px * px + py * py < 0.8 ? WHITE : NAVY; return NEON; }
      if (y < 0.075) return BLACK; if (y < 0.965) return TROUSERS; if (y < 1.012) return BLACK;
      const ax = Math.abs(x); if (ny > 0.3 && y > sy - 0.03 && ax > 0.1 && ax < 0.168 && Math.abs(z - (arms[0].a.z + 0.004)) < 0.023) return ax > 0.146 && ax < 0.151 || ax > 0.156 && ax < 0.161 || Math.abs(z - (arms[0].a.z + 0.004)) > 0.02 ? WHITE : BOARD;
      const edge = 0.092 + Math.max(0, sy + 0.03 - y) * 0.42; if (ax > edge && y > sy - 0.13) return ax < edge + 0.008 ? WHITE : NEON;
      if (nz > 0.25 || nz < -0.25) { const P = nz > 0 ? front : rear, u = Math.round(500 + (nz > 0 ? 1 : -1) * x * 1000), w = Math.round((sy + 0.07 - y) * 1000 + (nz > 0 ? 100 : 60)); if (u >= 0 && u < 1000 && w >= 0 && w < 700) { const i = (w * 1000 + u) * 4; if (P.data[i + 3] > 110) return [P.data[i], P.data[i + 1], P.data[i + 2]]; } }
      return NAVY; };
    const q = rig.holder.position, turn = rig.toModel, un = rig.unit; await rest();
    for (const m of meshes) {
      const G = m.geometry, A = G.attributes, ix = G.index.array, N = A.position.count, P = new Float32Array(N * 3), R = new Float32Array(N * 3), W = new Float32Array(N * 2), names = m.skeleton.bones.map((b) => rig.motion.names[rig.map.get(b)] || '');
      for (let i = 0; i < N; i++) { v.fromBufferAttribute(A.position, i).applyQuaternion(turn).multiplyScalar(un).add(q).toArray(P, i * 3); v.fromBufferAttribute(A.normal, i).applyQuaternion(turn).toArray(R, i * 3); for (let k = 0; k < 4; k++) { const w = A.skinWeight.getComponent(i, k), b = names[A.skinIndex.getComponent(i, k)]; if (/^(upperArm|foreArm|hand|thumb|index|middle|ring|pinky)/.test(b)) W[i * 2] += w; if (/^(hand|thumb|index|middle|ring|pinky)/.test(b)) W[i * 2 + 1] += w; } if (i % 200 === 199 && tired()) await rest(); }
      for (let t = 0; t < ix.length; t += 3) {
        const [a, b, e] = [ix[t], ix[t + 1], ix[t + 2]], X = [a, b, e].map((i) => A.uv.getX(i) * SIZE), Y = [a, b, e].map((i) => A.uv.getY(i) * SIZE), area = (X[1] - X[0]) * (Y[2] - Y[0]) - (X[2] - X[0]) * (Y[1] - Y[0]); if (Math.abs(area) < 1e-6) continue; const pad = 2.5 * (Math.abs(X[1] - X[0]) + Math.abs(Y[1] - Y[0]) + Math.abs(X[2] - X[0]) + Math.abs(Y[2] - Y[0])) / Math.abs(area) + 0.01, e0 = Math.min(0.6, pad);
        for (let y = Math.max(0, Math.floor(Math.min(...Y) - 2)); y <= Math.min(SIZE - 1, Math.max(...Y) + 2); y++) for (let x = Math.max(0, Math.floor(Math.min(...X) - 2)); x <= Math.min(SIZE - 1, Math.max(...X) + 2); x++) {
          const w1 = ((x + 0.5 - X[0]) * (Y[2] - Y[0]) - (X[2] - X[0]) * (y + 0.5 - Y[0])) / area, w2 = ((X[1] - X[0]) * (y + 0.5 - Y[0]) - (x + 0.5 - X[0]) * (Y[1] - Y[0])) / area, w0 = 1 - w1 - w2; if (w0 < -e0 || w1 < -e0 || w2 < -e0) continue; const inside = w0 >= 0 && w1 >= 0 && w2 >= 0, i = (y * SIZE + x) * 4; if (!inside && d[i + 3] === 254) continue;
          const mix = (F, k, s) => F[a * s + k] * w0 + F[b * s + k] * w1 + F[e * s + k] * w2, C = colour(mix(P, 0, 3), mix(P, 1, 3), mix(P, 2, 3), mix(R, 0, 3), mix(R, 1, 3), mix(R, 2, 3), mix(W, 0, 2), mix(W, 1, 2)); if (inside) d[i + 3] = 254; if (!C) { for (let k = 0; k < 3; k++) d[i + k] = src[i + k]; continue; }
          const f = clamp((lum(src, i) + 14) / (lum(soft, i) + 14), 0.55, 1.4), s = C === skin ? 1 + (f - 1) * 0.35 : C === NEON ? 1 + (f - 1) * 0.75 : f; for (let k = 0; k < 3; k++) d[i + k] = Math.min(255, C[k] * s); }
        if (tired()) await rest(); } }
    await rest(); for (let i = 3; i < d.length; i += 4) d[i] = 255; g.putImageData(I, 0, 0); const t = new T.CanvasTexture(c); t.flipY = map.flipY; t.colorSpace = map.colorSpace; t.wrapS = map.wrapS; t.wrapT = map.wrapT; t.anisotropy = 4; return t;
  })(); done.set(im, job); return job;
}
// bare forearms are thinner than the long sleeves the model was made with
function slim(T, rig, m, cache) {
  const G = m.geometry; if (cache.has(G)) return cache.get(G); const g = G.clone(), A = G.attributes, n = A.position.count, p = new Float32Array(n * 3), v = new T.Vector3(), o = new T.Vector3(), names = m.skeleton.bones.map((b) => rig.motion.names[rig.map.get(b)] || ''), back = rig.toModel.clone().invert();
  const J = (k) => rig.restT[rig.idx[k]].clone().sub(rig.holder.position).applyQuaternion(back).divideScalar(rig.unit), arm = Object.fromEntries(['L', 'R'].map((s) => { const a = J('upperArm' + s), e = J('foreArm' + s), h = J('hand' + s); return [s, { a, e, h }]; }));
  for (let i = 0; i < n; i++) { v.fromBufferAttribute(A.position, i); let s = null, w = 0; for (let k = 0; k < 4; k++) { const b = names[A.skinIndex.getComponent(i, k)], q = A.skinWeight.getComponent(i, k); if (/^(foreArm|upperArm|hand)/.test(b)) { w += q; s = b.at(-1); } }
    if (s && w > 0.5) { const { a, e, h } = arm[s], d = h.clone().sub(e), t = o.copy(v).sub(e).dot(d) / d.lengthSq(), u = e.clone().sub(a), tu = o.copy(v).sub(a).dot(u) / u.lengthSq(); if (tu > 0.84 && t < 1.12) { const c = e.clone().addScaledVector(d, clamp(t, 0, 1.12)), k = t > 1.02 ? 0.8 + (t - 1.02) * 2 : 0.86 - 0.06 * clamp((t - 0.6) / 0.3); v.sub(c).multiplyScalar(k).add(c); } } v.toArray(p, i * 3); }
  g.setAttribute('position', new T.BufferAttribute(p, 3)); cache.set(G, g); return g;
}
const slims = new Map();
const bodies = (list) => list.filter((m) => [].concat(m.material)[0].name === 'body');

// Things worn. at(bone, object, position) places an object given in body coordinates on a bone.
function gear(T, rig, sk) {
  const std = (color, roughness = 0.6, metalness = 0) => new T.MeshStandardMaterial({ color, roughness, metalness }), black = std('#121316', 0.55), cloth = std('#0d0f16', 0.92), gold = std('#cfa63a', 0.35, 0.85), navy = std('#1b2340', 0.8), orange = std('#e8a21e', 0.7), items = [];
  const J = (n) => rig.restT[rig.idx[n]], inv = rig.toModel.clone().invert(), toBind = new T.Matrix4().compose(rig.holder.position.clone().negate().applyQuaternion(inv).divideScalar(rig.unit), inv, new T.Vector3().setScalar(1 / rig.unit));
  const at = (bone, group) => { const w = rig.write.find((q) => q.k === rig.idx[bone]), i = sk.bones.indexOf(w.b); group.updateMatrix(); const M = sk.boneInverses[i].clone().multiply(toBind).multiply(group.matrix), h = new T.Group(); h.matrixAutoUpdate = false; h.matrix.copy(M); group.position.set(0, 0, 0); group.rotation.set(0, 0, 0); group.scale.setScalar(1); h.add(group); w.b.add(h); items.push(h); };
  const mesh = (g, geo, m, x = 0, y = 0, z = 0, rx = 0, ry = 0, rz = 0) => { const o = new T.Mesh(geo, m); o.position.set(x, y, z); o.rotation.set(rx, ry, rz); o.castShadow = true; g.add(o); return o; }, box = (w, h, d) => new T.BoxGeometry(w, h, d);
  // baseball cap
  const head = J('head'), rim = head.y + 0.112, ext = [0, -9, 9, 0], hv = new T.Vector3(); for (const m of rig.meshes) { const P = m.geometry.attributes.position; for (let i = 0; i < P.count; i++) { hv.fromBufferAttribute(P, i).applyQuaternion(rig.toModel).multiplyScalar(rig.unit).add(rig.holder.position); if (hv.y > ext[3]) ext[3] = hv.y; if (Math.abs(hv.y - rim - 0.02) < 0.025) { ext[0] = Math.max(ext[0], Math.abs(hv.x)); ext[1] = Math.max(ext[1], hv.z); ext[2] = Math.min(ext[2], hv.z); } } }
  const cw = ext[0] + 0.005, cd = (ext[1] - ext[2]) / 2 + 0.006, ch = ext[3] - rim + 0.012, cap = new T.Group(), crown = [[0, 1], [0.3, 0.985], [0.55, 0.93], [0.76, 0.81], [0.9, 0.63], [0.975, 0.42], [1, 0.2], [0.995, 0], [0.97, -0.01]].map(([a, b]) => new T.Vector2(a, b)).reverse();
  const shell = mesh(cap, new T.LatheGeometry(crown, 28), cloth); shell.scale.set(cw, ch, cd); const bill = new T.CylinderGeometry(1, 1, 0.006, 24, 1, false, -1.5708, 3.1416); mesh(cap, bill, cloth, 0, 0.006, cd * 0.62, 0.2).scale.set(cw * 0.93, 1, cd * 0.38 + 0.068); mesh(cap, new T.SphereGeometry(0.007, 8, 6), cloth, 0, ch, 0); mesh(cap, new T.CylinderGeometry(0.014, 0.014, 0.005, 14).rotateX(1.5708), gold, 0, ch * 0.42, cd * 0.975, -0.25);
  cap.position.set(0, rim, (ext[1] + ext[2]) / 2); cap.rotation.x = -0.05; at('head', cap);
  // chest: radio with a long antenna on his right, badge, card and lamp on his left. Depth is taken from the shirt itself
  const chest = J('spine2'), depth = (x, y) => { let z = -9; const v = new T.Vector3(); for (const m of bodies(rig.meshes)) { const P = m.geometry.attributes.position; for (let i = 0; i < P.count; i++) { v.fromBufferAttribute(P, i).applyQuaternion(rig.toModel).multiplyScalar(rig.unit).add(rig.holder.position); if (Math.abs(v.x - x) < 0.05 && Math.abs(v.y - y) < 0.05) z = Math.max(z, v.z); } } return z > -9 ? z : chest.z + 0.12; };
  const top = J('upperArmL').y, on = (x, dy, g, tilt = -0.1, yaw = 0, out = 0) => { const y = top + dy; g.position.set(x, y, depth(x, y) + out); g.rotation.set(tilt, yaw, 0); at('spine2', g); };
  const radio = new T.Group(); mesh(radio, box(0.052, 0.1, 0.03), black); mesh(radio, box(0.036, 0.03, 0.004), std('#3f4b52', 0.3), 0, 0.022, 0.0165); for (let i = 0; i < 6; i++) mesh(radio, box(0.009, 0.007, 0.004), std('#5a6066'), (i % 3 - 1) * 0.013, -0.012 - Math.floor(i / 3) * 0.012, 0.0165); mesh(radio, new T.CylinderGeometry(0.0045, 0.0065, 0.2, 8), black, -0.016, 0.148, 0, 0, 0, 0.1); mesh(radio, new T.CylinderGeometry(0.007, 0.007, 0.016, 10), black, 0.014, 0.057, 0); on(-0.095, -0.115, radio, -0.12, -0.18, 0.012);
  const badge = new T.Group(); for (const a of [0, 0.3927]) mesh(badge, new T.CylinderGeometry(0.03, 0.031, 0.005, 4).rotateX(1.5708), gold, 0, 0, 0, 0, 0, a * 2); mesh(badge, new T.CylinderGeometry(0.019, 0.021, 0.011, 18).rotateX(1.5708), gold); mesh(badge, new T.CylinderGeometry(0.0085, 0.0085, 0.013, 12).rotateX(1.5708), navy); on(0.066, -0.125, badge, -0.12, 0.12, 0.005);
  const card = new T.Group(); mesh(card, box(0.034, 0.05, 0.005), orange); mesh(card, box(0.024, 0.016, 0.007), std('#c4382c', 0.7), 0, -0.01, 0); mesh(card, box(0.03, 0.022, 0.018), black, 0, 0.042, 0.004); on(0.112, -0.085, card, -0.12, 0.25, 0.004);
  // belt pouches
  const pouch = new T.Group(); mesh(pouch, box(0.05, 0.075, 0.035), black, 0.15, 0, 0.03); mesh(pouch, box(0.04, 0.1, 0.03), black, -0.165, -0.02, 0.0); pouch.position.set(0, 0.965, J('hips').z); at('hips', pouch);
  return items;
}

// A rugged tablet with a form on it. Its face is +Z, its top +Y.
export function makeTablet(T) {
  const g = new T.Group(), c = document.createElement('canvas'); c.width = 384; c.height = 256; const x = c.getContext('2d'), t = new T.CanvasTexture(c); t.colorSpace = T.SRGBColorSpace; const black = new T.MeshStandardMaterial({ color: '#101114', roughness: 0.6 }), glass = new T.MeshBasicMaterial({ map: t, toneMapped: false });
  const add = (geo, m, px, py, pz) => { const o = new T.Mesh(geo, m); o.position.set(px, py, pz); o.castShadow = true; g.add(o); return o; }; add(new T.BoxGeometry(0.215, 0.148, 0.016), black, 0, 0, 0); for (const sx of [-1, 1]) for (const sy of [-1, 1]) add(new T.BoxGeometry(0.03, 0.03, 0.022), black, sx * 0.097, sy * 0.063, 0); add(new T.PlaneGeometry(0.186, 0.122), glass, 0, 0, 0.0085);
  let shown = -1; g.show = (p, sum = '') => { const k = Math.floor(p * 12); if (k === shown) return; shown = k; x.fillStyle = '#eef3f7'; x.fillRect(0, 0, 384, 256); x.fillStyle = '#143f9a'; x.fillRect(0, 0, 384, 46); x.fillStyle = '#fff'; x.font = '700 26px Arial,sans-serif'; x.fillText('JARIMA', 16, 32); x.font = '700 18px Arial,sans-serif'; x.fillText('PPX', 326, 30);
    for (let i = 0; i < 5; i++) { x.fillStyle = '#c8d3dd'; x.fillRect(16, 66 + i * 30, 352, 20); x.fillStyle = '#25324a'; const w = clamp(k / 2 - i) * (300 - i * 34); if (w > 0) x.fillRect(22, 72 + i * 30, w, 8); } x.fillStyle = k >= 11 ? '#1f8f4d' : '#8fa1b2'; x.fillRect(236, 218, 132, 30); x.fillStyle = '#fff'; x.font = '700 17px Arial,sans-serif'; x.fillText(k >= 11 ? sum || 'YUBORILDI' : 'YUBORISH', 246, 239, 112); t.needsUpdate = true; };
  g.show(0); g.free = () => { t.dispose(); glass.dispose(); black.dispose(); g.children.forEach((o) => o.geometry.dispose()); }; return g;
}

// Dress a person made by createCharacter from people/m4. Call the returned function when finer models have loaded.
export async function dressOfficer(T, c) {
  const rig = c.rig, first = bodies(rig.meshes), sk = rig.meshes[0].skeleton; const items = gear(T, rig, sk); let fine = null, coarse = null;
  const wear = async (ms, t) => { for (const m of ms) if (!m.userData.ppx) { m.userData.ppx = true; await rest(); m.geometry = slim(T, rig, m, slims); for (const k of [].concat(m.material)) { k.map = t; k.roughness = 0.88; k.needsUpdate = true; } } };
  const again = async () => { const all = []; c.object.traverse((o) => { if (o.isSkinnedMesh && o.material.name === 'body' && !o.userData.ppx && !o.userData.busy) all.push(o); }); if (!all.length) return; all.forEach((m) => (m.userData.busy = true)); const big = all.filter((m) => !first.includes(m)); if (big.length && !fine) fine = paint(T, rig, big); if (coarse) for (const m of big) for (const k of [].concat(m.material)) k.map = coarse; /* until the fine one is painted */ const t = await (fine || paint(T, rig, first)); coarse ??= t; await wear(all, t); };
  await again(); return { again, items };
}
