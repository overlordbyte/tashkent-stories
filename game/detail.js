// Things worth drawing only close to the player: balconies, air conditioners, shop signs, pipes, cornices, grass.
const SIGNS = [['DORIXONA', '#0b7a4b', '#fff'], ['OZIQ-OVQAT', '#b3261e', '#fff'], ['NON', '#f0c23b', '#4a2508'], ['SARTAROSHXONA', '#1b1b1d', '#e9c77b'], ['CHOYXONA', '#13524d', '#f4e6c2'], ['GOʻSHT', '#7d1512', '#fff'], ['GULLAR', '#8a2a63', '#fff'], ['KIYIMLAR', '#20344f', '#fff'], ['TELEFON SERVIS', '#0f5fa8', '#fff'], ['OSH MARKAZI', '#7a3b12', '#ffe9b8'], ['MEVA-SABZAVOT', '#2c6b27', '#fff'], ['STOMATOLOGIYA', '#e8f1f4', '#0c6a8a'], ['QURILISH MOLLARI', '#d96a10', '#fff'], ['KITOBLAR', '#5a3a22', '#fff3d6'], ['AVTO EHTIYOT QISMLAR', '#262a2e', '#ffcf3a'], ['SOMSA', '#c9551a', '#fff6df'], ['OPTIKA', '#f3f3ef', '#173a66'], ['MAKTAB BOZORI', '#1d6fb8', '#ffe45c'], ['SHIRINLIKLAR', '#f2d7dc', '#8d1f46'], ['ELEKTRONIKA', '#101418', '#4cc6ff'], ['GILAM SAROYI', '#6e1423', '#f2d9a0'], ['LAGʻMON', '#a5261a', '#fff'], ['TIKUVCHILIK', '#4b3a6b', '#fff'], ['KANSELYARIYA', '#e9e4d4', '#b3261e']];

export function createDetail({ THREE, Buf, look, q, rgb }) {
  const cv = document.createElement('canvas'); cv.width = cv.height = 1024; const g = cv.getContext('2d'), RH = 1024 / 12;
  SIGNS.forEach(([t, bg, fg], i) => { const x = (i % 2) * 512, y = (i >> 1) * RH; g.fillStyle = bg; g.fillRect(x, y, 512, RH); g.fillStyle = fg; g.textAlign = 'center'; g.textBaseline = 'middle'; let s = 58; do g.font = `700 ${s}px "Golos Text", Arial, sans-serif`; while (g.measureText(t).width > 450 && (s -= 3) > 20); g.fillText(t, x + 256, y + RH / 2 + 3); g.fillStyle = 'rgba(0,0,0,.18)'; g.fillRect(x, y + RH - 5, 512, 5); });
  const tex = new THREE.CanvasTexture(cv); tex.colorSpace = THREE.SRGBColorSpace; tex.anisotropy = 4;
  const signMat = look.patch(new THREE.MeshStandardMaterial({ map: tex, roughness: 0.5 }), 'sign', () => {}, (s) => look.swap(s, 'fragmentShader', [['#include <common>', '#include <common>\nuniform float night;'], ['#include <emissivemap_fragment>', 'totalEmissiveRadiance += diffuseColor.rgb * night * 1.3;']]));
  const CEM = rgb('#bdb7ab'), WHITE = rgb('#dfddd7'), GAS = rgb('#c79a22'), GREY = rgb('#8d9193'), PAR = ['#d8d3c7', '#c9b99b', '#9fb3b8', '#b7c4b0', '#d9d9d6', '#a98f74'].map(rgb), AWN = ['#8c2f2a', '#2f5d4b', '#33507a', '#b98a35'].map(rgb);
  const hash = (a, b, c = 0) => { let h = (a * 374761393 + b * 668265263 + c * 2147483647) | 0; h = Math.imul(h ^ (h >>> 13), 1274126177); return ((h ^ (h >>> 16)) >>> 0) / 4294967296; };

  // box standing on a wall: a..b along it, y0..y1, n0..n1 out of it. uv: facade rectangle for the front [u0, v0, u1, v1, layer]
  function box(B, w, a, b, y0, y1, n0, n1, c, lay = 24, uv = null, skip = '') {
    const P = (t, y, n) => [w.x + w.tx * t + w.nx * n, y, w.z + w.tz * t + w.nz * n];
    const f = (A, Bb, C, D, nx, ny, nz, r) => { const [u0, v0, u1, v1, l] = r || [0, 0, 0, 0, lay], i = [B.add(...A, nx, ny, nz, c, u0, v0, l), B.add(...Bb, nx, ny, nz, c, u1, v0, l), B.add(...C, nx, ny, nz, c, u1, v1, l), B.add(...D, nx, ny, nz, c, u0, v1, l)]; B.i.push(i[0], i[2], i[1], i[0], i[3], i[2]); };
    f(P(a, y0, n1), P(b, y0, n1), P(b, y1, n1), P(a, y1, n1), w.nx, 0, w.nz, uv);
    f(P(b, y0, n1), P(b, y0, n0), P(b, y1, n0), P(b, y1, n1), w.tx, 0, w.tz); f(P(a, y0, n0), P(a, y0, n1), P(a, y1, n1), P(a, y1, n0), -w.tx, 0, -w.tz);
    if (!skip.includes('t')) f(P(a, y1, n1), P(b, y1, n1), P(b, y1, n0), P(a, y1, n0), 0, 1, 0); if (!skip.includes('b')) f(P(a, y0, n0), P(b, y0, n0), P(b, y0, n1), P(a, y0, n1), 0, -1, 0);
  }
  const RECT = { 2: [(3.2 + 0.4) / 12.8, 1 - 2.8 / 12.4, (3.2 + 2.8) / 12.8, 1 - 1.55 / 12.4, 2], 9: [(3.2 + 0.4) / 12.8, 1 - 2.1 / 12.4, (3.2 + 2) / 12.8, 1 - 0.7 / 12.4, 9] };
  function wall(B, S, w) {
    const { H, s, lay, floors, bays, L, ground } = w, fh = H / floors, bw = L / bays, seed = s * 31 + ((w.x * 10) | 0) + ((w.z * 10) | 0) * 7;
    if (H > 6 && lay !== 4 && lay !== 6 && L > 2) box(B, w, -0.3, L + 0.3, H - 0.12, H + 0.16, 0, 0.34, CEM);
    if (lay === 1 && L > 5 && hash(seed, 1) < 0.4) { box(B, w, 0.1, L - 0.1, 2.36, 2.42, 0.1, 0.16, GAS, 26); for (let a = 1; a < L; a += 3) box(B, w, a, a + 0.04, 2.33, 2.4, 0, 0.12, GREY, 26); }
    if (H > 5 && L > 7 && lay !== 4) box(B, w, 0.25, 0.36, 0.2, H, 0.03, 0.14, GREY, 26, null, 'tb');
    if (L < 4.5) return;
    const col = PAR[Math.floor(hash(seed, 2) * PAR.length)];
    if ((lay === 2 || lay === 9) && floors > 1) for (let i = 1; i < bays; i += 2) {
      if (hash(seed, 3, i) < 0.25) continue; const a = i * bw + 0.15, b = (i + 1) * bw - 0.15;
      for (let f = 1; f < floors; f++) {
        const y = f * fh, r = hash(seed, i * 17 + f, 5), c = r < 0.62 ? col : PAR[Math.floor(r * 977) % PAR.length], shut = hash(seed, i, f * 3 + 1) < 0.52;
        box(B, w, a, b, y - 0.08, y + 0.08, 0, 1.08, CEM); box(B, w, a + 0.02, b - 0.02, y + 0.08, y + 1.08, 0, 1.05, c, r > 0.8 ? 26 : 25, null, 'b');
        if (shut) { const [u0, v0, u1, v1, l] = RECT[2]; box(B, w, a + 0.04, b - 0.04, y + 1.08, y + fh - 0.22, 0, 1.02, WHITE, 25, [u0, v0, u1, v1, l], 'b'); }
        else box(B, w, a, b, y + 1.08, y + 1.13, 0, 1.08, GREY, 26);
      }
      if (hash(seed, i, 8) < 0.7) box(B, w, a - 0.05, b + 0.05, H - 0.32, H - 0.2, 0, 1.2, CEM);
    }
    if (lay === 10 && floors > 2) for (let i = 1; i < bays; i += 2) { if (hash(seed, 4, i) < 0.45) continue; for (let f = 1; f < floors; f++) { const y = f * fh; box(B, w, i * bw + 0.1, (i + 1) * bw - 0.1, y - 0.1, y + 0.08, 0, 1.3, CEM); box(B, w, i * bw + 0.1, (i + 1) * bw - 0.1, y + 0.98, y + 1.04, 1.22, 1.28, GREY, 26); for (let t = 0; t <= 8; t++) { const a = i * bw + 0.12 + t * (bw - 0.27) / 8; box(B, w, a, a + 0.025, y + 0.08, y + 1, 1.23, 1.26, GREY, 26, null, 'tb'); } } }
    if (lay === 2 || lay === 3 || lay === 9 || lay === 5 || lay === 1) for (let i = 0; i < bays; i++) for (let f = ground === 8 ? 1 : 0; f < floors; f++) if ((i % 2 === 0 || lay === 3) && hash(seed, i * 7 + 3, f + 11) < (lay === 1 ? 0.1 : 0.2)) {
      const a = (i + 0.5) * bw + (hash(seed, i, f) < 0.5 ? -1.25 : 0.55), y = f * fh + (lay === 1 ? 1.9 : 0.12); if (a < 0.1 || a + 0.8 > L) continue; box(B, w, a, a + 0.78, y, y + 0.54, 0.1, 0.4, WHITE, 24); box(B, w, a + 0.06, a + 0.5, y + 0.05, y + 0.49, 0.4, 0.405, GREY, 26, null, 'tb'); }
    if (ground === 11) for (let i = 1; i < bays; i += 4) box(B, w, i * bw + 0.5, i * bw + 2.7, fh * 0.86, fh * 0.92, 0, 1.3, CEM);
    if (ground === 8) for (let i = 0; i + 1 < bays; i += 2) {
      const r = hash(seed, i, 21); if (r < 0.18) continue; const k = Math.floor(r * 9973) % SIGNS.length, a = i * bw + 0.15, b = (i + 2) * bw - 0.15, u = (k % 2) / 2, v = 1 - ((k >> 1) + 1) / 12; box(S, w, a, b, fh * 0.76, fh * 0.76 + (b - a) / 6.2, 0.02, 0.24, WHITE, 0, [u + 0.498, v + 0.002, u + 0.002, v + 1 / 12 - 0.002, 0]);
      if (hash(seed, i, 23) < 0.3) { const c = AWN[k % 4], y = fh * 0.74, P = (t, yy, n) => [w.x + w.tx * t + w.nx * n, yy, w.z + w.tz * t + w.nz * n]; for (const f of [1, -1]) { const id = [P(a, y, 0.05), P(b, y, 0.05), P(b, y - 0.55, 1.5), P(a, y - 0.55, 1.5)].map((p) => B.add(...p, w.nx * 0.35 * f, 0.94 * f, w.nz * 0.35 * f, c, 0, 0, 25)); f > 0 ? B.i.push(id[0], id[3], id[2], id[0], id[2], id[1]) : B.i.push(id[0], id[2], id[3], id[0], id[1], id[2]); } }
    }
  }

  // ---------- grass
  let grass = null, gx = 1e9, gz = 1e9;
  if (q.grass) {
    const c = document.createElement('canvas'); c.width = 256; c.height = 128; const t = c.getContext('2d', { willReadFrequently: true }); let sd = 3; const rnd = () => ((sd = (sd * 16807) % 2147483647) / 2147483647);
    for (let i = 0; i < 230; i++) { const x = 8 + rnd() * 240, h = 40 + rnd() * 84, b = (rnd() - 0.5) * 46; t.fillStyle = `hsl(${68 + rnd() * 30},${26 + rnd() * 20}%,${13 + (i / 230) * 20 + rnd() * 5}%)`; t.beginPath(); t.moveTo(x - 2.2, 128); t.quadraticCurveTo(x + b * 0.2, 128 - h * 0.6, x + b, 128 - h); t.quadraticCurveTo(x + b * 0.3 + 2, 128 - h * 0.55, x + 2.2, 128); t.fill(); }
    const d = t.getImageData(0, 0, 256, 128); for (let i = 0; i < d.data.length; i += 4) if (d.data[i + 3] < 100) { d.data[i] = 58; d.data[i + 1] = 66; d.data[i + 2] = 32; if (d.data[i + 3] < 2) d.data[i + 3] = 2; }
    const gt = new THREE.DataTexture(new Uint8Array(d.data), 256, 128); Object.assign(gt, { colorSpace: THREE.SRGBColorSpace, magFilter: THREE.LinearFilter, minFilter: THREE.LinearMipmapLinearFilter, generateMipmaps: true, needsUpdate: true });
    const P = [], N = [], U = [], I = []; for (let k = 0; k < 3; k++) { const a = k * 1.047, x = Math.cos(a) * 0.42, z = Math.sin(a) * 0.42, o = k * 4; P.push(-x, 0, -z, x, 0, z, x, 0.3, z, -x, 0.3, -z); for (let j = 0; j < 4; j++) N.push(0, 1, 0); U.push(0, 1, 1, 1, 1, 0, 0, 0); I.push(o, o + 1, o + 2, o, o + 2, o + 3); }
    const ge = new THREE.BufferGeometry(); ge.setAttribute('position', new THREE.Float32BufferAttribute(P, 3)); ge.setAttribute('normal', new THREE.Float32BufferAttribute(N, 3)); ge.setAttribute('uv', new THREE.Float32BufferAttribute(U, 2)); ge.setIndex(I);
    const mat = look.patch(new THREE.MeshStandardMaterial({ map: gt, alphaTest: 0.4, side: THREE.DoubleSide, roughness: 0.9 }), 'grass', (s) => look.swap(s, 'vertexShader', [['#include <common>', '#include <common>\nuniform float time;'], ['#include <begin_vertex>', '#include <begin_vertex>\n#ifdef USE_INSTANCING\nvec3 ip = instanceMatrix[3].xyz; transformed.xz += (1. - uv.y) * .07 * vec2(sin(time * 2.1 + ip.x), cos(time * 1.7 + ip.z)); transformed.y *= smoothstep(' + q.grass.toFixed(1) + ',' + (q.grass * 0.6).toFixed(1) + ', distance(ip.xz, cameraPosition.xz));\n#endif']]), (s) => look.swap(s, 'fragmentShader', [['#include <normal_fragment_begin>', '#include <normal_fragment_begin>\nnormal = normalize(vNormal);']]));
    grass = new THREE.InstancedMesh(ge, mat, Math.round(q.grass * q.grass * 3.1 * 1.7)); grass.frustumCulled = false; grass.receiveShadow = true; grass.count = 0;
  }
  const M = new THREE.Matrix4(), Q = new THREE.Quaternion(), UP = new THREE.Vector3(0, 1, 0), T = new THREE.Vector3(), Sc = new THREE.Vector3();
  function mow(x, z, green, force) { // green(x, z): true where grass grows
    if (!grass || (!force && (x - gx) ** 2 + (z - gz) ** 2 < 16)) return; gx = x; gz = z; let n = 0; const R = q.grass + 4, D = 0.76, a = grass.instanceMatrix.array;
    for (let i = Math.floor((x - R) / D); i <= (x + R) / D; i++) for (let j = Math.floor((z - R) / D); j <= (z + R) / D; j++) { const X = (i + hash(i, j, 1)) * D, Z = (j + hash(i, j, 2)) * D; if ((X - x) ** 2 + (Z - z) ** 2 > R * R || n >= grass.instanceMatrix.count || !green(X, Z)) continue; const s = 0.55 + hash(i, j, 3) * 0.75; M.compose(T.set(X, 0, Z), Q.setFromAxisAngle(UP, hash(i, j, 4) * 6.3), Sc.set(1, s, 1)).toArray(a, n++ * 16); }
    grass.count = n; grass.instanceMatrix.needsUpdate = true;
  }

  // ---------- blocks of walls, made and dropped as the player moves
  const G = 90, live = new Map();
  return {
    grass, mow, G,
    record(t, w) { const k = Math.floor((w.x + t.X) / G) + ',' + Math.floor((w.z + t.Z) / G); let a = t.near.get(k); if (!a) t.near.set(k, (a = [])); a.push(w); },
    update(x, z, tiles, all) {
      for (const [k, o] of live) if (o.t.dead || Math.hypot(o.x - x, o.z - z) > q.detail + 90) { for (const m of o.m) { m.removeFromParent(); m.geometry.dispose(); } live.delete(k); }
      let best = null, bd = q.detail + 45; for (const t of tiles) if (t.done) { const r = Math.ceil(bd / G); for (let i = Math.floor(x / G) - r; i <= Math.floor(x / G) + r; i++) for (let j = Math.floor(z / G) - r; j <= Math.floor(z / G) + r; j++) { const k = i + ',' + j, d = Math.hypot((i + 0.5) * G - x, (j + 0.5) * G - z); if (d >= bd || !t.near.has(k) || live.has(t.i + '_' + t.j + ':' + k)) continue; best = { t, k, x: (i + 0.5) * G, z: (j + 0.5) * G }; bd = d; } }
      if (!best) return false; const B = new Buf(), S = new Buf(); for (const w of best.t.near.get(best.k)) if (B.v < 160000) wall(B, S, w);
      const o = { t: best.t, x: best.x, z: best.z, m: [B.mesh(look.walls, best.t.group), S.mesh(signMat, best.t.group, true)].filter(Boolean) }; for (const m of o.m) { m.castShadow = q.shadow > 0; m.updateMatrixWorld(true); } live.set(best.t.i + '_' + best.t.j + ':' + best.k, o); return true;
    },
    dispose() { tex.dispose(); signMat.dispose(); if (grass) { grass.geometry.dispose(); grass.material.map.dispose(); grass.dispose(); } },
  };
}
