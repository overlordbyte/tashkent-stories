// Street name plates: blue, white letters, on a pole at the corner where two streets meet, each plate along its own street.
// Only the nearest plates have letters: they share one picture, two draw calls for all of them.
const W = 1024, H = 1024, COLS = 2, ROWS = 10, LONG = 2.1, TALL = LONG * (H / ROWS) / (W / COLS);

export function corners(roads, names, free) { // roads of one tile: { r, P }; -> [x, z, [[name, angle], ...]] in tile metres
  const at = new Map(), out = [], key = (p) => Math.round(p[0] * 10) + ',' + Math.round(p[1] * 10);
  for (const { r, P, up } of roads) if (!up && r[0] > 0) P.forEach((p, i) => { const k = key(p); for (const j of [i - 1, i + 1]) if (P[j]) { const l = Math.hypot(P[j][0] - p[0], P[j][1] - p[1]); if (l > 0.5) { if (!at.has(k)) at.set(k, { p, arms: [] }); at.get(k).arms.push({ name: r[4] >= 0 ? names[r[4]] : '', rank: r[0], w: r[1] / 10, x: (P[j][0] - p[0]) / l, z: (P[j][1] - p[1]) / l }); } } });
  for (const { p, arms } of at.values()) {
    if (arms.length < 3 || !arms.some((a) => a.name)) continue; let best = null;
    for (const a of arms) for (const b of arms) { if (!a.name || a === b || a.name === b.name) continue; const s = Math.abs(a.x * b.z - a.z * b.x); if (s < 0.5) continue; const v = a.rank + b.rank + (b.name ? 5 : 0) + s; if (best && v <= best.v) continue;
      const u = (b.w / 2 + 1.5) / s, w = (a.w / 2 + 1.5) / s, x = p[0] + a.x * u + b.x * w, z = p[1] + a.z * u + b.z * w; if (free(x, z)) best = { v, x, z, l: b.name ? [a, b] : [a] }; }
    if (!best) continue; const l = best.l.map((a) => [a.name, Math.atan2(-a.z, a.x)]);
    if (!out.some((o) => Math.hypot(o[0] - best.x, o[1] - best.z) < 45 && l.every((q) => o[2].some((e) => e[0] === q[0])))) out.push([best.x, best.z, l]);
  }
  return out;
}

export function createSigns({ THREE, q }) {
  const cv = document.createElement('canvas'); cv.width = W; cv.height = H; const g = cv.getContext('2d'), map = new THREE.CanvasTexture(cv); map.colorSpace = THREE.SRGBColorSpace; map.anisotropy = 8;
  const MAX = COLS * ROWS, far = Math.min(130, q.fine * 0.4), geo = new THREE.BufferGeometry(), pos = new Float32Array(MAX * 24), nor = new Float32Array(MAX * 24), uv = new Float32Array(MAX * 16), idx = []; // two faces for each plate
  for (let i = 0; i < MAX * 2; i++) idx.push(i * 4, i * 4 + 1, i * 4 + 2, i * 4, i * 4 + 2, i * 4 + 3);
  geo.setIndex(idx); geo.setAttribute('position', new THREE.BufferAttribute(pos, 3)); geo.setAttribute('normal', new THREE.BufferAttribute(nor, 3)); geo.setAttribute('uv', new THREE.BufferAttribute(uv, 2));
  const mat = new THREE.MeshStandardMaterial({ map, roughness: 0.42, metalness: 0.1, emissive: '#ffffff', emissiveMap: map, emissiveIntensity: 0 }), plates = new THREE.Mesh(geo, mat);
  const pole = new THREE.CylinderGeometry(0.035, 0.04, 3.2, 8).translate(0, 1.6, 0), steel = new THREE.MeshStandardMaterial({ color: '#7f868c', roughness: 0.5, metalness: 0.6 }), poles = new THREE.InstancedMesh(pole, steel, MAX);
  plates.frustumCulled = poles.frustumCulled = false; poles.castShadow = q.shadow > 0; poles.count = 0; geo.setDrawRange(0, 0); const group = new THREE.Group(); group.add(plates, poles);
  const slots = new Map(), M = new THREE.Matrix4(); let shown = '', next = 0; // name -> slot
  const letter = (name, i) => { const w = W / COLS, h = H / ROWS, x = (i % COLS) * w, y = Math.floor(i / COLS) * h; g.fillStyle = '#e9edf0'; g.fillRect(x, y, w, h); g.fillStyle = '#12418f'; g.fillRect(x + 6, y + 6, w - 12, h - 12); g.fillStyle = '#fff'; g.textAlign = 'center'; g.textBaseline = 'middle'; let px = 58; do g.font = `600 ${px}px "Golos Text", sans-serif`; while (g.measureText(name).width > w - 36 && (px -= 2) > 24); g.fillText(name, x + w / 2, y + h / 2 + 2, w - 36); };
  // the plates of one pole written into the arrays from corner k on; -> the next free corner
  function faces(s, k, pos, nor, uv) {
    s.l.forEach(([name, a], j) => {
      const c = Math.cos(a), o = -Math.sin(a), y = 3.0 - j * (TALL + 0.03), e = slots.get(name), u0 = (e % COLS) / COLS, v1 = 1 - Math.floor(e / COLS) / ROWS, u1 = u0 + 1 / COLS, v0 = v1 - 1 / ROWS, h = TALL / 2;
      for (const f of [1, -1]) { const nx = -o * f, nz = c * f; [[-1, -1], [1, -1], [1, 1], [-1, 1]].forEach(([p, r], m) => { const L = (p * f * LONG) / 2, b = k * 3; pos[b] = s.X + c * L + nx * 0.045; pos[b + 1] = y + r * h; pos[b + 2] = s.Z + o * L + nz * 0.045; nor[b] = nx; nor[b + 1] = 0; nor[b + 2] = nz; uv[k * 2] = p > 0 ? u1 : u0; uv[k * 2 + 1] = r > 0 ? v1 : v0; k++; }); }
    });
    return k;
  }
  return {
    group,
    /** The pole and its plates as meshes around the foot, for car/posts.js; update() leaves it out from now on. */
    fell(p) {
      const l = p.name.filter(([a]) => slots.has(a)), m = new THREE.InstancedMesh(pole, steel, 1), n = l.length * 8, P = new Float32Array(n * 3), N = new Float32Array(n * 3), U = new Float32Array(n * 2); m.setMatrixAt(0, M.identity()); next = 0; if (!n) return [m];
      faces({ X: 0, Z: 0, l }, 0, P, N, U); const b = new THREE.BufferGeometry(); b.setIndex(idx.slice(0, n / 4 * 6)); b.setAttribute('position', new THREE.BufferAttribute(P, 3)); b.setAttribute('normal', new THREE.BufferAttribute(N, 3)); b.setAttribute('uv', new THREE.BufferAttribute(U, 2)); const q = new THREE.Mesh(b, mat); q.userData.own = true; return [m, q];
    },
    update(x, z, tiles, night, lies = () => false) {
      mat.emissiveIntensity = 0.02 + night * 0.4; const now = performance.now(); if (now < next) return; next = now + 350;
      const near = []; for (const t of tiles) for (const s of t.signs || []) { const X = s[0] + t.X, Z = s[1] + t.Z, d = Math.hypot(X - x, Z - z); if (d < far && !lies(X, Z)) near.push({ X, Z, d, l: s[2] }); }
      near.sort((a, b) => a.d - b.d); const use = new Set(), list = []; let n = 0; for (const s of near) { if (n + s.l.length > MAX) break; const add = s.l.filter(([a]) => !use.has(a)); if (use.size + add.length > MAX) break; add.forEach(([a]) => use.add(a)); n += s.l.length; list.push(s); }
      const key = list.map((s) => `${s.X.toFixed(1)},${s.Z.toFixed(1)}`).sort().join(); if (key === shown) return; shown = key;
      const need = [...use].filter((a) => !slots.has(a)); if (need.length) { const idle = [...slots.keys()].filter((a) => !use.has(a)), open = []; for (let i = 0; i < MAX; i++) if (![...slots.values()].includes(i)) open.push(i); for (const a of need) { let i = open.pop(); if (i === undefined) { const o = idle.pop(); i = slots.get(o); slots.delete(o); } slots.set(a, i); letter(a, i); } map.needsUpdate = true; }
      let k = 0; list.forEach((s, i) => { poles.setMatrixAt(i, M.makeTranslation(s.X, 0, s.Z)); k = faces(s, k, pos, nor, uv); });
      geo.setDrawRange(0, (k / 4) * 6); for (const a of ['position', 'normal', 'uv']) geo.attributes[a].needsUpdate = true; poles.count = list.length; poles.instanceMatrix.needsUpdate = true;
    },
    dispose() { geo.dispose(); mat.dispose(); map.dispose(); pole.dispose(); steel.dispose(); poles.dispose(); },
  };
}
