// What a courier wears: a jacket in the colours of the service with reflecting bands, dark trousers, a helmet, and the bag with the order.
// The cloth is painted into the person's own texture from where each point sits on the body (as in police/uniform.js), so nothing is downloaded.
const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v)), SIZE = 512, wait = () => new Promise((r) => setTimeout(r, 0)), done = new Map();
export const BRANDS = { 1: { name: 'anjir', line: 'tez yetkazish', cloth: [98, 38, 140], ink: '#f2f1ee', css: '#8a45c2' }, 2: { name: 'qovun', line: 'taom xizmati', cloth: [238, 165, 32], ink: '#2b1f1a', css: '#eea520' } };
const PANTS = [30, 33, 42], SHOES = [205, 205, 202], BAND = [206, 211, 214], DARK = [26, 27, 32];

// Painting takes 0.1 to 0.3 s, so it stops for the game after every 5 ms: `if (tired()) await rest();`
let since = 0; const tired = () => performance.now() - since > 5, rest = async () => { await wait(); since = performance.now(); };
function print(b) { const c = document.createElement('canvas'); c.width = 500; c.height = 300; const g = c.getContext('2d', { willReadFrequently: true }); g.textAlign = 'center'; g.fillStyle = b.ink; g.font = '800 92px "Golos Text",Arial,sans-serif'; g.fillText(b.name, 250, 150, 270); g.font = '600 30px "Golos Text",Arial,sans-serif'; g.fillText(b.line, 250, 195, 230); return g.getImageData(0, 0, 500, 300).data; }

async function paint(T, rig, meshes, kind) {
  const map = meshes[0].material.map, im = map.image, key = kind + map.uuid; let per = done.get(im); if (!per) done.set(im, (per = {})); if (per[kind]) return per[kind];
  return (per[kind] = (async () => {
    const b = BRANDS[kind], mk = (n) => { const c = document.createElement('canvas'); c.width = c.height = n; return [c, c.getContext('2d', { willReadFrequently: true })]; }, [c, g] = mk(SIZE), [small, sg] = mk(24), [, bg] = mk(SIZE);
    await rest(); g.drawImage(im, 0, 0, SIZE, SIZE); sg.drawImage(im, 0, 0, 24, 24); bg.drawImage(small, 0, 0, SIZE, SIZE); const I = g.getImageData(0, 0, SIZE, SIZE), d = I.data, src = d.slice(), soft = bg.getImageData(0, 0, SIZE, SIZE).data, lum = (a, i) => a[i] * 0.3 + a[i + 1] * 0.59 + a[i + 2] * 0.11, art = print(b); await rest();
    const J = (n) => rig.restT[rig.idx[n]], arms = ['L', 'R'].map((s) => { const a = J('upperArm' + s), h = J('hand' + s); return { h, w: h.clone().sub(J('foreArm' + s)).normalize(), a, u: h.clone().sub(a).normalize(), l: h.distanceTo(a) }; }), sy = arms[0].a.y;
    const colour = (x, y, z, nz, arm, hand) => {
      if (hand > 0.5 || arm > 0.45) { const A = arms[x > 0 ? 0 : 1]; if ((x - A.h.x) * A.w.x + (y - A.h.y) * A.w.y + (z - A.h.z) * A.w.z > -0.012) return null; const t = ((x - A.a.x) * A.u.x + (y - A.a.y) * A.u.y + (z - A.a.z) * A.u.z) / A.l; return t > 0.93 ? DARK : t > 0.52 && t < 0.58 ? BAND : b.cloth; }
      if (y < 0.075) return SHOES; if (y < 0.95) return PANTS; if (y < 0.972) return DARK; if (y > sy - 0.27 && y < sy - 0.228) return BAND; if (nz > 0 && Math.abs(x) < 0.006) return DARK;
      if (nz < -0.25) { const u = Math.round(250 - x * 1000), w = Math.round((sy - 0.02 - y) * 1000 + 70); if (u >= 0 && u < 500 && w >= 0 && w < 300 && art[(w * 500 + u) * 4 + 3] > 110) { const i = (w * 500 + u) * 4; return [art[i], art[i + 1], art[i + 2]]; } }
      return b.cloth; };
    const v = new T.Vector3(), q = rig.holder.position;
    for (const m of meshes) {
      const G = m.geometry, A = G.attributes, ix = G.index.array, N = A.position.count, P = new Float32Array(N * 3), W = new Float32Array(N * 3), names = m.skeleton.bones.map((o) => rig.motion.names[rig.map.get(o)] || '');
      for (let i = 0; i < N; i++) { v.fromBufferAttribute(A.position, i).applyQuaternion(rig.toModel).multiplyScalar(rig.unit).add(q).toArray(P, i * 3); v.fromBufferAttribute(A.normal, i).applyQuaternion(rig.toModel); W[i * 3] = v.z; for (let k = 0; k < 4; k++) { const w = A.skinWeight.getComponent(i, k), n = names[A.skinIndex.getComponent(i, k)]; if (/^(upperArm|foreArm|hand|thumb|index|middle|ring|pinky)/.test(n)) W[i * 3 + 1] += w; if (/^(hand|thumb|index|middle|ring|pinky)/.test(n)) W[i * 3 + 2] += w; } if (i % 200 === 199 && tired()) await rest(); }
      for (let t = 0; t < ix.length; t += 3) {
        const a = ix[t], e = ix[t + 1], f = ix[t + 2], X = [a, e, f].map((i) => A.uv.getX(i) * SIZE), Y = [a, e, f].map((i) => A.uv.getY(i) * SIZE), area = (X[1] - X[0]) * (Y[2] - Y[0]) - (X[2] - X[0]) * (Y[1] - Y[0]); if (Math.abs(area) < 1e-6) continue; const e0 = Math.min(0.6, 1.6 * (Math.abs(X[1] - X[0]) + Math.abs(Y[1] - Y[0]) + Math.abs(X[2] - X[0]) + Math.abs(Y[2] - Y[0])) / Math.abs(area) + 0.01);
        for (let y = Math.max(0, Math.floor(Math.min(...Y) - 1)); y <= Math.min(SIZE - 1, Math.max(...Y) + 1); y++) for (let x = Math.max(0, Math.floor(Math.min(...X) - 1)); x <= Math.min(SIZE - 1, Math.max(...X) + 1); x++) {
          const w1 = ((x + 0.5 - X[0]) * (Y[2] - Y[0]) - (X[2] - X[0]) * (y + 0.5 - Y[0])) / area, w2 = ((X[1] - X[0]) * (y + 0.5 - Y[0]) - (x + 0.5 - X[0]) * (Y[1] - Y[0])) / area, w0 = 1 - w1 - w2; if (w0 < -e0 || w1 < -e0 || w2 < -e0) continue; const inside = w0 >= 0 && w1 >= 0 && w2 >= 0, i = (y * SIZE + x) * 4; if (!inside && d[i + 3] === 254) continue;
          const mix = (F, k) => F[a * 3 + k] * w0 + F[e * 3 + k] * w1 + F[f * 3 + k] * w2, C = colour(mix(P, 0), mix(P, 1), mix(P, 2), mix(W, 0), mix(W, 1), mix(W, 2)); if (inside) d[i + 3] = 254; if (!C) { for (let k = 0; k < 3; k++) d[i + k] = src[i + k]; continue; }
          const s = clamp((lum(src, i) + 14) / (lum(soft, i) + 14), 0.6, 1.3); for (let k = 0; k < 3; k++) d[i + k] = Math.min(255, C[k] * s); }
        if (tired()) await rest(); } }
    for (let i = 3; i < d.length; i += 4) d[i] = 255; g.putImageData(I, 0, 0); const t = new T.CanvasTexture(c); t.flipY = map.flipY; t.colorSpace = map.colorSpace; t.wrapS = map.wrapS; t.wrapT = map.wrapT; t.anisotropy = 4; return t;
  })());
}

// shared shapes: every courier uses the same few geometries and materials
let kit = null;
function make(T) {
  if (kit) return kit; const std = (color, roughness = 0.5, metalness = 0) => new T.MeshStandardMaterial({ color, roughness, metalness }), lin = (c) => new T.Color().setRGB(c[0] / 255, c[1] / 255, c[2] / 255, T.SRGBColorSpace);
  // open-face helmet: a shell with the face left free, a peak, a clear visor pushed up a little
  const shell = new T.SphereGeometry(1, 28, 18, Math.PI * 0.5 + 0.98, Math.PI * 2 - 1.96, 0, 2.05), brow = new T.SphereGeometry(1, 14, 8, Math.PI * 0.5 - 0.99, 1.98, 0, 1.18), rim = new T.TorusGeometry(1, 0.035, 6, 28, 1.98).rotateX(Math.PI / 2).rotateY(-(Math.PI / 2 - 0.99)), visor = new T.SphereGeometry(1.045, 16, 8, Math.PI * 0.5 - 0.95, 1.9, 1.0, 0.72);
  return (kit = { shell, brow, rim, visor, box: new T.BoxGeometry(1, 1, 1), handle: new T.TorusGeometry(0.06, 0.007, 5, 12, Math.PI), black: std('#17181b', 0.5), glass: new T.MeshStandardMaterial({ color: '#223', roughness: 0.05, metalness: 0.4, transparent: true, opacity: 0.35, depthWrite: false }), band: std('#ced3d6', 0.35, 0.2), 1: std(lin(BRANDS[1].cloth), 0.28), 2: std(lin(BRANDS[2].cloth), 0.28), b1: std(lin(BRANDS[1].cloth), 0.8), b2: std(lin(BRANDS[2].cloth), 0.8) });
}
const bodies = (o) => { const l = []; o.traverse((m) => { if (m.isSkinnedMesh && [].concat(m.material)[0].name === 'body') l.push(m); }); return l; };

/** Dresses a person of createCharacter. Returns { again(): paint finer models once they have loaded, bag(on) }. */
export function dressCourier(T, c, kind) {
  const K = make(T), rig = c.rig, sk = rig.meshes[0].skeleton, inv = rig.toModel.clone().invert(), toBind = new T.Matrix4().compose(rig.holder.position.clone().negate().applyQuaternion(inv).divideScalar(rig.unit), inv, new T.Vector3().setScalar(1 / rig.unit)), J = (n) => rig.restT[rig.idx[n]];
  // places an object given in body coordinates on a bone
  const at = (bone, group) => { const w = rig.write.find((q) => q.k === rig.idx[bone]), i = sk.bones.indexOf(w.b); group.updateMatrix(); const h = new T.Group(); h.matrixAutoUpdate = false; h.matrix.copy(sk.boneInverses[i]).multiply(toBind).multiply(group.matrix); group.position.set(0, 0, 0); group.rotation.set(0, 0, 0); group.scale.setScalar(1); h.add(group); w.b.add(h); return h; };
  const mesh = (g, geo, m, x = 0, y = 0, z = 0) => { const o = new T.Mesh(geo, m); o.position.set(x, y, z); o.castShadow = m !== K.glass; g.add(o); return o; };
  // the size of the head, taken from the model
  const head = J('head'), e = [0, -9, 9, 0], hv = new T.Vector3(); for (const m of rig.meshes) { const P = m.geometry.attributes.position; for (let i = 0; i < P.count; i++) { hv.fromBufferAttribute(P, i).applyQuaternion(rig.toModel).multiplyScalar(rig.unit).add(rig.holder.position); if (hv.y > e[3]) e[3] = hv.y; if (Math.abs(hv.y - head.y - 0.13) < 0.03) { e[0] = Math.max(e[0], Math.abs(hv.x)); e[1] = Math.max(e[1], hv.z); e[2] = Math.min(e[2], hv.z); } } }
  const helm = new T.Group(), w = e[0] + 0.03, dz = (e[1] - e[2]) / 2 + 0.026, h = e[3] - head.y - 0.085 + 0.03; for (const [g, m] of [[K.shell, K[kind]], [K.brow, K[kind]], [K.visor, K.glass]]) mesh(helm, g, m).scale.set(w, h, dz);
  const r = mesh(helm, K.rim, K.black, 0, Math.cos(1.18) * h, 0); r.scale.set(w * Math.sin(1.18), w, dz * Math.sin(1.18)); for (const s of [-1, 1]) mesh(helm, K.box, K.black, s * w * 0.99, 0.0, 0.01).scale.set(0.012, 0.035, 0.035); helm.position.set(0, head.y + 0.085, (e[1] + e[2]) / 2 - 0.004); at('head', helm);
  const bag = new T.Group(); mesh(bag, K.box, K['b' + kind], 0, -0.17, 0).scale.set(0.2, 0.25, 0.28); mesh(bag, K.box, K.band, 0, -0.21, 0).scale.set(0.203, 0.025, 0.283); mesh(bag, K.handle, K.black, 0, -0.05, 0).rotation.y = Math.PI / 2; const hand = J('handR'); bag.position.set(hand.x - 0.02, hand.y - 0.06, hand.z + 0.01); const hold = at('handR', bag); hold.visible = false;
  let busy = false, coarse = null; const me = { bag: (on) => { hold.visible = on; }, again: async () => { if (busy) return; const l = bodies(c.object).filter((m) => m.material.userData.courier !== kind); if (!l.length) return; busy = true; try { for (const im of new Set(l.map((m) => m.material.map))) { const same = l.filter((m) => m.material.map === im), job = paint(T, rig, same, kind); if (coarse) for (const m of same) m.material.map = coarse; /* until the fine one is painted */ const t = await job; coarse ??= t; for (const m of same) { m.material.map = t; m.material.roughness = 0.8; m.material.userData.courier = kind; m.material.needsUpdate = true; } } } finally { busy = false; } } };
  // the bag hangs straight down from the hand, whatever the arm does
  const up = new T.Quaternion(), P = new T.Vector3(), S = new T.Vector3(); me.hang = () => { if (!hold.visible) return; const b = hold.parent; b.updateWorldMatrix(true, false); hold.updateWorldMatrix(false, false); hold.matrixWorld.decompose(P, up, S); bag.quaternion.copy(up.invert().multiply(new T.Quaternion().setFromAxisAngle(new T.Vector3(0, 1, 0), c.heading))); };
  me.again(); return me;
}
