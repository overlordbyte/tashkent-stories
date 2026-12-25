// Things worth drawing only close to the player: balconies, air conditioners, shop signs, pipes, cornices, grass.
import { G3 } from './tiles.js';
const SIGNS = [['DORIXONA', '#0b7a4b', '#fff'], ['OZIQ-OVQAT', '#b3261e', '#fff'], ['NON', '#f0c23b', '#4a2508'], ['SARTAROSHXONA', '#1b1b1d', '#e9c77b'], ['CHOYXONA', '#13524d', '#f4e6c2'], ['GOʻSHT', '#7d1512', '#fff'], ['GULLAR', '#8a2a63', '#fff'], ['KIYIMLAR', '#20344f', '#fff'], ['TELEFON SERVIS', '#0f5fa8', '#fff'], ['OSH MARKAZI', '#7a3b12', '#ffe9b8'], ['MEVA-SABZAVOT', '#2c6b27', '#fff'], ['STOMATOLOGIYA', '#e8f1f4', '#0c6a8a'], ['QURILISH MOLLARI', '#d96a10', '#fff'], ['KITOBLAR', '#5a3a22', '#fff3d6'], ['AVTO EHTIYOT QISMLAR', '#262a2e', '#ffcf3a'], ['SOMSA', '#c9551a', '#fff6df'], ['OPTIKA', '#f3f3ef', '#173a66'], ['MAKTAB BOZORI', '#1d6fb8', '#ffe45c'], ['SHIRINLIKLAR', '#f2d7dc', '#8d1f46'], ['ELEKTRONIKA', '#101418', '#4cc6ff'], ['GILAM SAROYI', '#6e1423', '#f2d9a0'], ['LAGʻMON', '#a5261a', '#fff'], ['TIKUVCHILIK', '#4b3a6b', '#fff'], ['KANSELYARIYA', '#e9e4d4', '#b3261e']];

export function createDetail({ THREE, look, q, mesh, dress }) {
  const cv = document.createElement('canvas'); cv.width = cv.height = 1024; const g = cv.getContext('2d'), RH = 1024 / 12;
  SIGNS.forEach(([t, bg, fg], i) => { const x = (i % 2) * 512, y = (i >> 1) * RH; g.fillStyle = bg; g.fillRect(x, y, 512, RH); g.fillStyle = fg; g.textAlign = 'center'; g.textBaseline = 'middle'; let s = 58; do g.font = `700 ${s}px "Golos Text", Arial, sans-serif`; while (g.measureText(t).width > 450 && (s -= 3) > 20); g.fillText(t, x + 256, y + RH / 2 + 3); g.fillStyle = 'rgba(0,0,0,.18)'; g.fillRect(x, y + RH - 5, 512, 5); });
  const tex = new THREE.CanvasTexture(cv); tex.colorSpace = THREE.SRGBColorSpace; tex.anisotropy = 4;
  const signMat = look.patch(new THREE.MeshStandardMaterial({ map: tex, roughness: 0.5 }), 'sign', () => {}, (s) => look.swap(s, 'fragmentShader', [['#include <common>', '#include <common>\nuniform float night;'], ['#include <emissivemap_fragment>', 'totalEmissiveRadiance += diffuseColor.rgb * night * 1.3;']]));
  const hash = (a, b, c = 0) => { let h = (a * 374761393 + b * 668265263 + c * 2147483647) | 0; h = Math.imul(h ^ (h >>> 13), 1274126177); return ((h ^ (h >>> 16)) >>> 0) / 4294967296; };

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
  const G = G3, live = new Map(); let busy = false; // one block at a time
  return {
    grass, mow, G,
    update(x, z, tiles) {
      for (const [k, o] of live) if (o.t.dead || Math.hypot(o.x - x, o.z - z) > q.detail + 90) { for (const m of o.m) { m.removeFromParent(); m.geometry.dispose(); } live.delete(k); }
      if (busy) return true; let best = null, bd = q.detail + 45; for (const t of tiles) if (t.done) { const r = Math.ceil(bd / G); for (let i = Math.floor(x / G) - r; i <= Math.floor(x / G) + r; i++) for (let j = Math.floor(z / G) - r; j <= Math.floor(z / G) + r; j++) { const k = i + ',' + j, d = Math.hypot((i + 0.5) * G - x, (j + 0.5) * G - z); if (d >= bd || !t.near[k] || live.has(t.i + '_' + t.j + ':' + k)) continue; best = { t, k, x: (i + 0.5) * G, z: (j + 0.5) * G }; bd = d; } }
      if (!best) return false; const o = { t: best.t, x: best.x, z: best.z, m: [] }, key = best.t.i + '_' + best.t.j + ':' + best.k; live.set(key, o); busy = true;
      dress(best.t.near[best.k], best.t).then(([a, b]) => { if (o.t.dead || live.get(key) !== o) return; o.m = [a && mesh(a, look.walls, o.t.group), b && mesh(b, signMat, o.t.group, true)].filter(Boolean); for (const m of o.m) { m.castShadow = q.shadow > 0; m.updateMatrixWorld(true); } }).catch(() => live.delete(key)).finally(() => { busy = false; });
      return true;
    },
    dispose() { tex.dispose(); signMat.dispose(); if (grass) { grass.geometry.dispose(); grass.material.map.dispose(); grass.dispose(); } },
  };
}
