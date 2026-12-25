// The ambulance crew: royal blue overalls with red shoulders, red piping and silver bands, after what crews of the 103 wear in Tashkent.
// The cloth is painted into the person's own texture from where each point sits on the body, so no model or picture is downloaded.
const SIZE = 1024, clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v)), wait = () => new Promise((r) => setTimeout(r, 0));
const BLUE = [27, 74, 158], DARK = [18, 50, 112], RED = [196, 32, 38], SILVER = [205, 211, 214], BLACK = [20, 20, 23], WHITE = [232, 234, 236], ZIP = [120, 128, 140];

// Painting takes 0.1 to 0.3 s, so it stops for the game after every 5 ms: `if (tired()) await rest();`
let since = 0; const tired = () => performance.now() - since > 5, rest = async () => { await wait(); since = performance.now(); };

/** Who works on the ambulance. bare: the model has bare arms, which become sleeves */
export const CREW = [{ id: 'medm', from: 'm10', sex: 'm', name: 'Feldsher Jamshid' }, { id: 'medf', from: 'f19', sex: 'f', name: 'Shifokor Dildora', bare: true }];

// what is printed on the back, seen from outside: 1 m x 0.7 m
function print() {
  const c = document.createElement('canvas'); c.width = 1000; c.height = 700;
  const g = c.getContext('2d'); g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillStyle = '#eef1f2';
  const line = (t, x, y, px, w) => { g.font = `900 ${px}px "Arial Black",Arial,sans-serif`; g.fillText(t, x, y, w); };
  line('TEZ TIBBIY', 500, 250, 46, 250); line('YORDAM', 500, 300, 46, 220); line('103', 500, 462, 74, 160);
  return g.getImageData(0, 0, 1000, 700).data;
}

/** Colour of the cloth at a point of the body (metres, 1.78 m tall, looking to +Z), or null where the person shows */
function tailor(J) {
  const back = print(), shoulder = J('upperArmL').y, neck = J('neck');
  const arms = ['L', 'R'].map((s) => { const a = J('upperArm' + s), e = J('foreArm' + s), h = J('hand' + s); return { a, e, h, up: e.clone().sub(a), low: h.clone().sub(e) }; });
  return (p, n, arm, hand, own) => {
    const dyed = own[0] > own[1] * 2.1 + 12; // the model's own red collar and cuffs, where skin would be
    const [x, y, z] = p, ax = Math.abs(x);
    if (hand > 0.5 || arm > 0.45) {
      const A = arms[x > 0 ? 0 : 1], along = (o, d) => ((x - o.x) * d.x + (y - o.y) * d.y + (z - o.z) * d.z) / d.lengthSq(), low = along(A.e, A.low), up = along(A.a, A.up);
      if (hand > 0.5 || low > 0.95) return dyed ? DARK : null;
      if (low > 0.86) return DARK;
      if (low > 0.835) return RED;
      if (up < 0.22) return RED;
      if (up < 0.245) return DARK;
      return up > 0.56 && up < 0.74 ? (up < 0.575 || up > 0.725 ? RED : SILVER) : BLUE;
    }
    if (y < 0.1) return BLACK;
    if (y > 0.36 && y < 0.425) return y < 0.367 || y > 0.418 ? RED : SILVER;
    if (y < 0.93) return BLUE;
    // round the neck: skin, then a white T-shirt in the open collar
    const d = Math.hypot(x, (z - neck.z) * 0.9), open = n[2] > 0 && z > neck.z + 0.03 ? clamp((y - (shoulder - 0.075)) / 0.13) * 0.062 : 0;
    if (y > neck.y + 0.012 && d < 0.1) return dyed ? DARK : null;
    if (open && ax < open) return y > shoulder + 0.028 ? null : WHITE;
    if (open && ax < open + 0.02 || y > shoulder + 0.035 && d < 0.105) return DARK;
    if (n[2] > 0.2 && ax < 0.0045) return ZIP;
    const yoke = shoulder - 0.045 - ax * 0.1;
    if (y > yoke) return RED;
    if (y > yoke - 0.007) return WHITE;
    if (y > shoulder - 0.235 && y < shoulder - 0.18) return y < shoulder - 0.229 || y > shoulder - 0.186 ? RED : SILVER;
    if (n[2] < -0.25) {
      const u = Math.round(500 - x * 1000), v = Math.round((shoulder + 0.07 - y) * 1000 + 90);
      if (u >= 0 && u < 1000 && v >= 0 && v < 700 && back[(v * 1000 + u) * 4 + 3] > 110) return WHITE;
    }
    return y < 0.985 && y > 0.95 ? DARK : BLUE;
  };
}

const drawn = new Map();
/** One picture for the whole body, painted triangle by triangle; the folds of the model's own clothes stay as light and shade */
function paint(T, rig, meshes, bare) {
  const map = meshes[0].material.map, image = map.image;
  if (!drawn.has(image)) drawn.set(image, (async () => {
    const canvas = (n) => { const c = document.createElement('canvas'); c.width = c.height = n; const g = c.getContext('2d', { willReadFrequently: true }); g.imageSmoothingQuality = 'high'; return [c, g]; };
    await rest();
    const [c, g] = canvas(SIZE), [tiny, tg] = canvas(32), [, sg] = canvas(SIZE);
    g.drawImage(image, 0, 0, SIZE, SIZE); tg.drawImage(image, 0, 0, 32, 32); sg.drawImage(tiny, 0, 0, SIZE, SIZE);
    const out = g.getImageData(0, 0, SIZE, SIZE), d = out.data, src = d.slice(); await rest();
    const soft = sg.getImageData(0, 0, SIZE, SIZE).data, light = (a, i) => a[i] * 0.3 + a[i + 1] * 0.59 + a[i + 2] * 0.11;
    const colour = tailor((n) => rig.restT[rig.idx[n]]), v = new T.Vector3();
    await rest();
    for (const m of meshes) {
      const A = m.geometry.attributes, ix = m.geometry.index.array, N = A.position.count, P = new Float32Array(N * 3), R = new Float32Array(N * 3), W = new Float32Array(N * 2), names = m.skeleton.bones.map((b) => rig.motion.names[rig.map.get(b)] || '');
      for (let i = 0; i < N; i++) {
        v.fromBufferAttribute(A.position, i).applyQuaternion(rig.toModel).multiplyScalar(rig.unit).add(rig.holder.position).toArray(P, i * 3);
        v.fromBufferAttribute(A.normal, i).applyQuaternion(rig.toModel).toArray(R, i * 3);
        for (let k = 0; k < 4; k++) { const w = A.skinWeight.getComponent(i, k), b = names[A.skinIndex.getComponent(i, k)], hand = /^(hand|thumb|index|middle|ring|pinky)/.test(b); if (hand || /^(upperArm|foreArm)/.test(b)) W[i * 2] += w; if (hand) W[i * 2 + 1] += w; }
        if (i % 200 === 199 && tired()) await rest();
      }
      for (let t = 0; t < ix.length; t += 3) {
        const tri = [ix[t], ix[t + 1], ix[t + 2]], X = tri.map((i) => A.uv.getX(i) * SIZE), Y = tri.map((i) => A.uv.getY(i) * SIZE), area = (X[1] - X[0]) * (Y[2] - Y[0]) - (X[2] - X[0]) * (Y[1] - Y[0]);
        if (Math.abs(area) < 1e-6) continue;
        const edge = Math.min(0.6, 2.5 * (Math.abs(X[1] - X[0]) + Math.abs(Y[1] - Y[0]) + Math.abs(X[2] - X[0]) + Math.abs(Y[2] - Y[0])) / Math.abs(area) + 0.01), low = (a) => Math.max(0, Math.floor(Math.min(...a) - 2)), high = (a) => Math.min(SIZE - 1, Math.max(...a) + 2);
        for (let y = low(Y); y <= high(Y); y++) for (let x = low(X); x <= high(X); x++) {
          const b = ((x + 0.5 - X[0]) * (Y[2] - Y[0]) - (X[2] - X[0]) * (y + 0.5 - Y[0])) / area, e = ((X[1] - X[0]) * (y + 0.5 - Y[0]) - (x + 0.5 - X[0]) * (Y[1] - Y[0])) / area, a = 1 - b - e, i = (y * SIZE + x) * 4, inside = a >= 0 && b >= 0 && e >= 0;
          if (a < -edge || b < -edge || e < -edge || !inside && d[i + 3] === 254) continue;
          const mix = (F, s, k) => F[tri[0] * s + k] * a + F[tri[1] * s + k] * b + F[tri[2] * s + k] * e, three = (F) => [mix(F, 3, 0), mix(F, 3, 1), mix(F, 3, 2)], C = colour(three(P), three(R), mix(W, 2, 0), mix(W, 2, 1), src.subarray(i, i + 3));
          if (inside) d[i + 3] = 254;
          const f = clamp((light(src, i) + 14) / (light(soft, i) + 14), 0.55, 1.4), s = 1 + (f - 1) * (bare ? 0.45 : 0.9);
          for (let k = 0; k < 3; k++) d[i + k] = C ? Math.min(255, C[k] * s) : src[i + k];
        }
        if (tired()) await rest();
      }
    }
    await rest(); for (let i = 3; i < d.length; i += 4) d[i] = 255;
    g.putImageData(out, 0, 0);
    const t = new T.CanvasTexture(c); t.flipY = map.flipY; t.colorSpace = map.colorSpace; t.wrapS = map.wrapS; t.wrapT = map.wrapT; t.anisotropy = 4;
    return t;
  })());
  return drawn.get(image);
}

const sleeved = new Map();
/** Bare arms get the thickness of a sleeve */
function sleeves(T, rig, m) {
  const G = m.geometry;
  if (sleeved.has(G)) return sleeved.get(G);
  const g = G.clone(), A = G.attributes, n = A.position.count, out = new Float32Array(n * 3), v = new T.Vector3(), o = new T.Vector3(), names = m.skeleton.bones.map((b) => rig.motion.names[rig.map.get(b)] || ''), back = rig.toModel.clone().invert();
  const J = (k) => rig.restT[rig.idx[k]].clone().sub(rig.holder.position).applyQuaternion(back).divideScalar(rig.unit), arms = Object.fromEntries(['L', 'R'].map((s) => [s, [J('upperArm' + s), J('foreArm' + s), J('hand' + s)]]));
  for (let i = 0; i < n; i++) {
    v.fromBufferAttribute(A.position, i);
    let s = null, w = 0;
    for (let k = 0; k < 4; k++) { const b = names[A.skinIndex.getComponent(i, k)]; if (/^(foreArm|upperArm)/.test(b)) { w += A.skinWeight.getComponent(i, k); s = b.at(-1); } }
    if (s) {
      const [a, e, h] = arms[s], up = e.clone().sub(a), low = h.clone().sub(e), t = o.copy(v).sub(e).dot(low) / low.lengthSq(), u = o.copy(v).sub(a).dot(up) / up.lengthSq(), c = t > 0 ? e.clone().addScaledVector(low, t) : a.clone().addScaledVector(up, u);
      const k = t > 0 ? 1.24 + 0.16 * clamp(t / 0.8) : 1.02 + 0.22 * clamp(u); // wider towards the cuff
      if (t < 0.93) v.sub(c).multiplyScalar(1 + (k - 1) * clamp(w * 1.6 - 0.3)).add(c);
    }
    v.toArray(out, i * 3);
  }
  g.setAttribute('position', new T.BufferAttribute(out, 3)); sleeved.set(G, g);
  return g;
}

const bodies = (list) => list.filter((m) => [].concat(m.material)[0].name === 'body');
const material = (T, color, roughness = 0.6, metalness = 0) => new T.MeshStandardMaterial({ color, roughness, metalness });
const piece = (T, g, geometry, m, [x, y, z] = [0, 0, 0], [rx, ry, rz] = [0, 0, 0]) => { const o = new T.Mesh(geometry, m); o.position.set(x, y, z); o.rotation.set(rx, ry, rz); o.castShadow = true; g.add(o); return o; };

/** What hangs on the uniform: a stethoscope round the neck, a name badge, a pen and a radio. Each is given in body coordinates and made fast to a bone */
function gear(T, rig, sk) {
  const items = [], J = (n) => rig.restT[rig.idx[n]], inv = rig.toModel.clone().invert(), toBind = new T.Matrix4().compose(rig.holder.position.clone().negate().applyQuaternion(inv).divideScalar(rig.unit), inv, new T.Vector3().setScalar(1 / rig.unit)), v = new T.Vector3();
  const at = (bone, group) => { const w = rig.write.find((q) => q.k === rig.idx[bone]), h = new T.Group(); group.updateMatrix(); h.matrixAutoUpdate = false; h.matrix.copy(sk.boneInverses[sk.bones.indexOf(w.b)]).multiply(toBind).multiply(group.matrix); group.position.set(0, 0, 0); group.rotation.set(0, 0, 0); h.add(group); w.b.add(h); items.push(h); };
  const cloth = []; for (const m of bodies(rig.meshes)) { const P = m.geometry.attributes.position; for (let i = 0; i < P.count; i++) cloth.push(v.fromBufferAttribute(P, i).applyQuaternion(rig.toModel).multiplyScalar(rig.unit).add(rig.holder.position).clone()); }
  const depth = (x, y, r = 0.045) => { let z = -9; for (const p of cloth) if (Math.abs(p.x - x) < r && Math.abs(p.y - y) < r) z = Math.max(z, p.z); return z > -9 ? z : J('spine2').z + 0.12; };
  const top = J('upperArmL').y, neck = J('neck'), black = material(T, '#17181c', 0.5), steel = material(T, '#c9ced2', 0.3, 0.8), white = material(T, '#f2f4f5', 0.5), blue = material(T, '#1c4fa8', 0.6);
  const on = (x, dy, g, yaw = 0, out = 0.004) => { g.position.set(x, top + dy, depth(x, top + dy) + out); g.rotation.set(-0.1, yaw, 0); at('spine2', g); };
  // the tube lies on the shoulders and hangs down in front
  const hose = new T.Group(), over = (x, y, out) => [x, y, depth(x, y, 0.03) + out], curve = [over(0.07, top - 0.2, 0.012), over(0.078, top - 0.12, 0.012), over(0.08, top - 0.03, 0.014), [0.082, top + 0.055, neck.z + 0.035], [0.066, top + 0.085, neck.z - 0.035], [0, top + 0.08, neck.z - 0.085], [-0.066, top + 0.085, neck.z - 0.035], [-0.082, top + 0.055, neck.z + 0.035], over(-0.08, top - 0.03, 0.014), over(-0.076, top - 0.1, 0.012), over(-0.07, top - 0.16, 0.012)].map((p) => new T.Vector3(...p));
  piece(T, hose, new T.TubeGeometry(new T.CatmullRomCurve3(curve), 48, 0.0048, 7), black);
  const a = curve[0], b = curve.at(-1);
  piece(T, hose, new T.CylinderGeometry(0.021, 0.021, 0.012, 18).rotateX(Math.PI / 2), steel, [a.x, a.y - 0.018, a.z + 0.002]); piece(T, hose, new T.CylinderGeometry(0.013, 0.013, 0.018, 14).rotateX(Math.PI / 2), black, [a.x, a.y - 0.018, a.z + 0.003]);
  for (const s of [-1, 1]) piece(T, hose, new T.CylinderGeometry(0.003, 0.003, 0.085, 6), steel, [b.x + s * 0.011, b.y - 0.04, b.z + 0.002], [0, 0, s * 0.25]);
  at('spine2', hose);
  const badge = new T.Group(); piece(T, badge, new T.BoxGeometry(0.062, 0.04, 0.004), white); piece(T, badge, new T.BoxGeometry(0.062, 0.011, 0.005), blue, [0, 0.0145, 0]); piece(T, badge, new T.BoxGeometry(0.036, 0.004, 0.005), black, [0.007, 0, 0]); piece(T, badge, new T.BoxGeometry(0.028, 0.003, 0.005), black, [0.003, -0.009, 0]); piece(T, badge, new T.BoxGeometry(0.012, 0.016, 0.005), material(T, '#c79a7c', 0.8), [-0.021, -0.006, 0]);
  on(-0.115, -0.135, badge, -0.2);
  const radio = new T.Group(); piece(T, radio, new T.BoxGeometry(0.042, 0.078, 0.024), black); piece(T, radio, new T.CylinderGeometry(0.004, 0.005, 0.1, 7), black, [-0.013, 0.085, 0]); piece(T, radio, new T.BoxGeometry(0.028, 0.02, 0.003), material(T, '#4a5a62', 0.3), [0, 0.018, 0.013]);
  on(0.118, -0.12, radio, 0.25, 0.008);
  return items;
}

/** The orange case with 103 on both sides. It hangs from its handle: the origin is where the hand holds it, +Z along the way */
export function makeCase(T) {
  const g = new T.Group(), orange = material(T, '#e8621c', 0.55), dark = material(T, '#23252a', 0.6), white = material(T, '#f4f5f5', 0.5), steel = material(T, '#b9bec3', 0.35, 0.8), box = (w, h, d, m, ...at) => piece(T, g, new T.BoxGeometry(w, h, d), m, at);
  box(0.165, 0.26, 0.42, orange, 0, -0.18, 0); box(0.172, 0.018, 0.427, dark, 0, -0.13, 0);
  for (const y of [-0.058, -0.302]) for (const z of [-0.205, 0.205]) box(0.175, 0.035, 0.03, dark, 0, y, z);
  box(0.026, 0.02, 0.13, dark, 0, 0, 0); for (const z of [-0.06, 0.06]) { box(0.02, 0.055, 0.016, dark, 0, -0.026, z); box(0.012, 0.03, 0.03, steel, 0.084, -0.125, z * 2); }
  const bars = { t: [0, 1, 1, 0.24], m: [0, 0, 1, 0.24], b: [0, -1, 1, 0.24], l: [-1, 0, 0.3, 1], r: [1, 0, 0.3, 1], i: [0, 0, 0.32, 1] }; // of a figure: place, width, height
  for (const s of [-1, 1]) ['i', 'tblr', 'tmbr'].forEach((f, k) => { for (const c of f) { const [x, y, w, h] = bars[c]; box(0.004, h === 1 ? 0.1 : 0.02, w === 1 ? 0.055 : 0.018, white, s * 0.0835, -0.222 + y * 0.04, -s * ((k - 1) * 0.082 + x * 0.0185)); } });
  g.free = () => g.traverse((o) => { o.geometry?.dispose(); o.material?.dispose(); });
  return g;
}

/** The stretcher on wheels: origin on the ground in its middle, pushed towards +Z, the pillow and the handles are at the other end */
export function makeStretcher(T) {
  const g = new T.Group(), steel = material(T, '#b4bac0', 0.35, 0.8), dark = material(T, '#23252a', 0.6), pad = material(T, '#24539f', 0.7), sheet = material(T, '#eceff1', 0.85), orange = material(T, '#e8621c', 0.6), box = (w, h, d, m, at, turn) => piece(T, g, new T.BoxGeometry(w, h, d), m, at, turn), rod = (r, l, m, at, turn) => piece(T, g, new T.CylinderGeometry(r, r, l, 8), m, at, turn);
  box(0.52, 0.075, 1.86, pad, [0, 0.62, 0]); box(0.5, 0.02, 1.5, sheet, [0, 0.665, 0.14]); box(0.4, 0.07, 0.28, sheet, [0, 0.69, -0.74]);
  for (const s of [-1, 1]) { rod(0.015, 1.94, steel, [s * 0.285, 0.57, 0], [Math.PI / 2, 0, 0]); rod(0.011, 1.0, steel, [s * 0.3, 0.76, 0.05], [Math.PI / 2, 0, 0]); for (const z of [-0.43, 0.05, 0.53]) rod(0.009, 0.19, steel, [s * 0.3, 0.665, z]);
    for (const e of [-1, 1]) rod(0.014, 0.86, steel, [s * 0.24, 0.33, e * 0.24], [-e * 0.94, 0, 0]);
    rod(0.013, 0.34, steel, [s * 0.24, 0.73, -0.95], [-0.1, 0, 0]);
    for (const z of [-0.6, 0.6]) { piece(T, g, new T.CylinderGeometry(0.07, 0.07, 0.03, 16), dark, [s * 0.24, 0.07, z], [0, 0, Math.PI / 2]); rod(0.03, 0.034, steel, [s * 0.24, 0.07, z], [0, 0, Math.PI / 2]); } }
  rod(0.015, 0.5, dark, [0, 0.9, -0.965], [0, 0, Math.PI / 2]); for (const z of [-0.6, 0.6]) rod(0.012, 0.48, steel, [0, 0.07, z], [0, 0, Math.PI / 2]);
  for (const z of [-0.3, 0.42]) box(0.535, 0.012, 0.05, orange, [0, 0.678, z]);
  g.free = () => g.traverse((o) => { o.geometry?.dispose(); o.material?.dispose(); });
  return g;
}

/** Dresses a person made by createCharacter from one of CREW. Call the returned `again` when finer models have loaded */
export async function dressMedic(T, c, who) {
  const rig = c.rig, first = bodies(rig.meshes); let fine = null, coarse = null;
  const again = async () => {
    const all = []; c.object.traverse((o) => { if (o.isSkinnedMesh && o.material.name === 'body' && !o.userData.medic) all.push(o); });
    if (!all.length) return;
    for (const m of all) m.userData.medic = true;
    const more = all.filter((m) => !first.includes(m)); if (more.length && !fine) fine = paint(T, rig, more, who.bare);
    if (coarse) for (const m of more) m.material.map = coarse; // until the fine one is painted
    const t = await (fine || paint(T, rig, first, who.bare)); coarse ??= t;
    for (const m of all) { await rest(); if (who.bare) m.geometry = sleeves(T, rig, m); m.material.map = t; m.material.roughness = 0.82; m.material.needsUpdate = true; }
  };
  await again();
  return { again, items: gear(T, rig, rig.meshes[0].skeleton) };
}
