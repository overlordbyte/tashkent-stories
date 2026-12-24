// Number plates: every street vehicle carries its own Uzbek number, the same one in every player's browser.
// One picture holds an empty plate and all letters; the shader writes the number, so any amount of plates is one draw call.
const L = 'ABCDEFGHJKLMNOPQRSTUVXYZ', ALL = '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ';
const OTHERS = ['20', '25', '30', '40', '50', '60', '70', '75', '80', '85', '90', '95']; // the regions; 01 is Tashkent city, 10 Tashkent region
/** Private: 01 A 123 BC. Company (buses, lorries): 01 123 ABC. id: the number all players share for this vehicle. */
export function plateOf(id, company = false) {
  let x = (id ^ 0x9e3779b9) >>> 0; const r = (n) => { x = (x + 0x6d2b79f5) >>> 0; let t = Math.imul(x ^ (x >>> 15), 1 | x); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) % n; };
  const k = r(100), code = k < 58 ? '01' : k < 78 ? '10' : OTHERS[r(OTHERS.length)], n = String(1 + r(999)).padStart(3, '0'), l = () => L[r(L.length)]; return company ? code + n + l() + l() + l() : code + l() + n + l() + l();
}

// middle of each letter in the pixels of the picture: 512 x 112 for cars, 256 x 196 in two lines for two wheels
const PRIVATE = [31, 71, 134, 206, 248, 290, 362, 404], COMPANY = [31, 71, 134, 176, 218, 290, 332, 374], CW = 44, CH = 92, ROW = 23, W = 1024, H = 512, TOP = 212;
const NEAR = 48; // metres

export function createPlates({ THREE, scene, max = 90 }) {
  const c = document.createElement('canvas'); c.width = W; c.height = H; const g = c.getContext('2d'), font = (s) => `700 ${s}px "Oswald","DIN Condensed","Arial Narrow","Roboto Condensed",Arial,sans-serif`;
  g.fillStyle = '#fff'; g.fillRect(0, 0, W, H); g.textAlign = 'center'; g.textBaseline = 'middle';
  const flag = (x, y) => { [['#0099b5', 0], ['#fff', 7], ['#1eb53a', 14]].forEach(([k, d]) => { g.fillStyle = k; g.fillRect(x, y + d, 34, 7); }); g.fillStyle = '#ce1126'; g.fillRect(x, y + 6, 34, 1.5); g.fillRect(x, y + 13.5, 34, 1.5); g.fillStyle = '#0a7d96'; g.font = font(22); g.fillText('UZ', x + 17, y + 38); };
  const blank = (x, w, h) => { g.fillStyle = '#f4f4f1'; g.fillRect(x, 0, w, h); g.strokeStyle = '#101114'; g.lineWidth = 5; g.beginPath(); g.roundRect(x + 5, 5, w - 10, h - 10, 12); g.stroke(); };
  blank(0, 512, 112); g.fillStyle = '#101114'; g.fillRect(96, 8, 4, 96); flag(454, 30); blank(512, 256, 196); flag(512 + 204, 24);
  g.fillStyle = '#101114'; g.font = font(88); [...ALL].forEach((s, i) => g.fillText(s, (i % ROW + 0.5) * CW, TOP + (Math.floor(i / ROW) + 0.5) * CH + 4, CW - 5));
  const map = new THREE.CanvasTexture(c); map.colorSpace = THREE.SRGBColorSpace; map.anisotropy = 4;

  const mat = new THREE.MeshStandardMaterial({ map, roughness: 0.45, metalness: 0, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2 });
  mat.onBeforeCompile = (s) => {
    s.vertexShader = s.vertexShader.replace('#include <common>', '#include <common>\nattribute vec4 iA; attribute vec4 iB; attribute float iKind; varying vec4 vA; varying vec4 vB; varying float vKind; varying vec2 vAt;').replace('#include <begin_vertex>', '#include <begin_vertex>\nvA = iA; vB = iB; vKind = iKind; vAt = vec2(uv.x, 1. - uv.y);');
    const list = (a) => a.map((v) => v.toFixed(1)).join(',');
    s.fragmentShader = s.fragmentShader.replace('#include <common>', `#include <common>
      varying vec4 vA; varying vec4 vB; varying float vKind; varying vec2 vAt;
      vec2 spot(int i, int kind) {
        if (kind == 0) { float x[8] = float[8](${list(PRIVATE)}); return vec2(x[i], 57.); }
        if (kind == 1) { float x[8] = float[8](${list(COMPANY)}); return vec2(x[i], 57.); }
        float x[8] = float[8](46., 86., 148., 38., 78., 118., 176., 216.); return vec2(x[i], i < 3 ? 56. : 144.);
      }`)
      .replace('#include <map_fragment>', `int kind = int(vKind + .5); vec2 size = kind == 2 ? vec2(256., 196.) : vec2(512., 112.), px = vAt * size, all = vec2(${W}., ${H}.), dx = dFdx(px) / all, dy = dFdy(px) / all;
        vec2 at = (px + vec2(kind == 2 ? 512. : 0., 0.)) / all; vec3 ink = textureGrad(map, vec2(at.x, 1. - at.y), vec2(dx.x, -dx.y), vec2(dy.x, -dy.y)).rgb;
        for (int i = 0; i < 8; i++) { vec2 q = px - spot(i, kind) + vec2(${CW / 2}., ${CH / 2}.); if (q.x < 1. || q.y < 1. || q.x > ${CW - 1}. || q.y > ${CH - 1}.) continue; float n = floor((i < 4 ? vA[i] : vB[i - 4]) + .5);
          vec2 t = (vec2(mod(n, ${ROW}.) * ${CW}., ${TOP}. + floor(n / ${ROW}. + .001) * ${CH}.) + q) / all; ink *= textureGrad(map, vec2(t.x, 1. - t.y), vec2(dx.x, -dx.y), vec2(dy.x, -dy.y)).rgb; }
        diffuseColor.rgb *= ink;`);
  };
  mat.customProgramCacheKey = () => 'plates';
  const geo = new THREE.PlaneGeometry(1, 1), attr = (n, name) => { const a = new THREE.InstancedBufferAttribute(new Float32Array(max * n), n); a.setUsage(THREE.DynamicDrawUsage); geo.setAttribute(name, a); return a; }, A = attr(4, 'iA'), B = attr(4, 'iB'), K = attr(1, 'iKind');
  const m = new THREE.InstancedMesh(geo, mat, max); m.instanceMatrix.setUsage(THREE.DynamicDrawUsage); m.count = 0; m.frustumCulled = false; m.receiveShadow = true; m.name = 'plates'; scene.add(m);

  const M = new THREE.Matrix4(), P = new THREE.Vector3(), Q = new THREE.Quaternion(), E = new THREE.Euler(0, 0, 0, 'YXZ'), S = new THREE.Vector3(), codes = new Map();
  const code = (text) => { let q = codes.get(text); if (!q) { if (codes.size > 400) codes.clear(); codes.set(text, (q = [...text].map((s) => ALL.indexOf(s)))); } return q; };
  /** One plate. at: [x, y, z, tilt] in the space of `world`; push: how far a dent has moved it. */
  function put(text, world, at, rear, two, push = null) {
    const i = m.count; if (i >= max) return; m.count = i + 1; const q = code(text); P.set(at[0], at[1], at[2] + (rear ? -0.007 : 0.007)); if (push) { P.x += push[0]; P.y += push[1]; P.z += push[2]; }
    m.setMatrixAt(i, M.compose(P, Q.setFromEuler(E.set(-(at[3] || 0), rear ? Math.PI : 0, 0)), two ? S.set(0.19, 0.145, 1) : S.set(0.52, 0.112, 1)).premultiply(world)); A.setXYZW(i, q[0], q[1], q[2], q[3]); B.setXYZW(i, q[4], q[5], q[6], q[7]); K.setX(i, two ? 2 : text[2] < 'A' ? 1 : 0);
  }
  return {
    near: NEAR, mesh: m, put, clear() { m.count = 0; }, done() { m.visible = m.count > 0; if (m.visible) m.instanceMatrix.needsUpdate = A.needsUpdate = B.needsUpdate = K.needsUpdate = true; },
    /** Both plates of a vehicle; only the one that looks towards the eye is drawn. */
    both(text, world, places, eye, two, bent = null) { if (!places) return; P.copy(eye).applyMatrix4(M.copy(world).invert()); const z = P.z; if (places.front && !two && z > places.front[2]) put(text, world, places.front, false, two, bent?.front); if (places.rear && z < places.rear[2]) put(text, world, places.rear, true, two, bent?.rear); },
    dispose() { scene.remove(m); geo.dispose(); map.dispose(); mat.dispose(); m.dispose(); },
  };
}
