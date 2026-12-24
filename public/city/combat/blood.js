// What blood leaves outside the body: a spray, drops that land on the ground or the wall behind, a trail when badly hurt and a pool under the dead. Stains on skin and clothes are in character/wounds.js.
// Also used for the black star a grenade burns into the ground. All marks are one instanced mesh, so one draw call; they dry, fade, and rain washes them away sooner.
const N = 200, TILES = 4;
export function createBlood({ THREE: T, root, city, spray, wall, wet = () => 0 }) {
  const V = (x = 0, y = 0, z = 0) => new T.Vector3(x, y, z), R = (a, b) => a + Math.random() * (b - a), O = new T.Object3D(), Z = V(0, 0, 1), floorAt = (x, z, y) => city?.heightAt?.(x, z, y) ?? 0;
  // atlas, 4 x 4: splashes thrown along +Y, single drops, pools, burns
  const S = 128, cv = document.createElement('canvas'); cv.width = cv.height = S * TILES; const g = cv.getContext('2d');
  const blob = (x, y, r, rough = 0.18) => { g.beginPath(); const n = 18, k = Array.from({ length: n }, () => r * R(1 - rough, 1 + rough)), P = k.map((q, i) => [x + Math.cos(i / n * 6.283) * q, y + Math.sin(i / n * 6.283) * q]); for (let i = 0; i < n; i++) { const a = P[i], b = P[(i + 1) % n]; i ? 0 : g.moveTo((P[n - 1][0] + a[0]) / 2, (P[n - 1][1] + a[1]) / 2); g.quadraticCurveTo(a[0], a[1], (a[0] + b[0]) / 2, (a[1] + b[1]) / 2); } g.fill(); };
  for (let t = 0; t < 16; t++) { const cx = (t % 4 + 0.5) * S, cy = (Math.floor(t / 4) + 0.5) * S; g.save(); g.beginPath(); g.rect(cx - S / 2 + 2, cy - S / 2 + 2, S - 4, S - 4); g.clip(); g.fillStyle = 'rgba(255,255,255,.95)';
    if (t < 6) { blob(cx, cy + S * 0.17, S * R(0.08, 0.13), 0.35); for (let i = 0; i < 26; i++) { const a = R(-0.75, 0.75) * R(0.3, 1), d = S * R(0.08, 0.58), r = S * R(0.008, 0.03) * (1.25 - d / S), x = cx + Math.sin(a) * d, y = cy + S * 0.17 - Math.cos(a) * d; g.beginPath(); g.ellipse(x, y, r, r * R(1.3, 3.4), a, 0, 7); g.fill(); if (i < 6) { g.lineWidth = r * 1.2; g.strokeStyle = g.fillStyle; g.beginPath(); g.moveTo(cx, cy + S * 0.17); g.lineTo(x, y); g.stroke(); } } }
    else if (t < 9) { blob(cx, cy, S * R(0.2, 0.28), 0.12); for (let i = 0; i < 7; i++) { const a = R(0, 6.28), d = S * R(0.3, 0.42); blob(cx + Math.cos(a) * d, cy + Math.sin(a) * d, S * R(0.012, 0.035), 0.2); } }
    else if (t < 13) { for (let i = 0; i < 16; i++) { const a = R(0, 6.28), d = R(0, 0.2) * S; blob(cx + Math.cos(a) * d, cy + Math.sin(a) * d, S * R(0.1, 0.2), 0.16); } }
    else { const q = g.createRadialGradient(cx, cy, 0, cx, cy, S * 0.48); q.addColorStop(0, 'rgba(255,255,255,.95)'); q.addColorStop(0.35, 'rgba(255,255,255,.7)'); q.addColorStop(1, 'rgba(255,255,255,0)'); g.fillStyle = q; g.fillRect(cx - S / 2, cy - S / 2, S, S); for (let i = 0; i < 40; i++) { const a = R(0, 6.28), d = S * R(0.25, 0.48); g.strokeStyle = `rgba(255,255,255,${R(0.15, 0.6)})`; g.lineWidth = R(1, 4); g.beginPath(); g.moveTo(cx, cy); g.lineTo(cx + Math.cos(a) * d, cy + Math.sin(a) * d); g.stroke(); } }
    g.restore(); }
  const map = new T.CanvasTexture(cv); map.anisotropy = 4;
  // aM: tile, opacity, dryness (above 1: burnt)
  const geo = new T.InstancedBufferGeometry().copy(new T.PlaneGeometry(1, 1)), data = new T.InstancedBufferAttribute(new Float32Array(N * 3), 3).setUsage(T.DynamicDrawUsage); geo.setAttribute('aM', data);
  const mat = new T.MeshStandardMaterial({ transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -5, polygonOffsetUnits: -5, roughness: 0.2 }); mat.onBeforeCompile = (s) => { s.uniforms.uAtlas = { value: map };
    s.vertexShader = s.vertexShader.replace('#include <common>', '#include <common>\nattribute vec3 aM;varying vec4 vM;').replace('#include <begin_vertex>', `#include <begin_vertex>\nvM=vec4((uv+vec2(mod(aM.x,4.),3.-floor(aM.x/4.)))/4.,aM.y,aM.z);`);
    s.fragmentShader = s.fragmentShader.replace('#include <common>', '#include <common>\nuniform sampler2D uAtlas;varying vec4 vM;').replace('#include <map_fragment>', `float m=texture2D(uAtlas,vM.xy).a,dry=min(vM.w,1.);if(m*vM.z<.02)discard;
diffuseColor=vec4(vM.w>1.5?vec3(.012,.011,.01):mix(vec3(.115,.004,.004),vec3(.042,.009,.007),dry)*mix(1.25,.8,m),m*vM.z);`).replace('#include <roughnessmap_fragment>', '#include <roughnessmap_fragment>\nroughnessFactor=vM.w>1.5?.95:mix(.16,.75,dry);'); };
  const mesh = new T.InstancedMesh(geo, mat, N); mesh.frustumCulled = false; mesh.renderOrder = 11; mesh.receiveShadow = true; root.add(mesh); const off = new T.Matrix4().makeScale(0, 0, 0); for (let i = 0; i < N; i++) mesh.setMatrixAt(i, off); mesh.visible = false;
  const M = Array.from({ length: N }, () => ({ on: false })); let next = 0, tick = 0; const waiting = [];
  const place = (i) => { const m = M[i]; O.position.copy(m.p); O.quaternion.copy(m.q); O.scale.set(m.s * m.w, m.s, 1); O.updateMatrix(); mesh.setMatrixAt(i, O.matrix); mesh.instanceMatrix.needsUpdate = true; };
  function mark(p, n, size, { tile = 0, dir = null, wide = 1, life = 45, burnt = false, grow = 0, alpha = 0.94 } = {}) { const i = next++ % N, m = M[i], q = new T.Quaternion(); // +Y of the picture along dir
    const up = dir ? dir.clone().addScaledVector(n, -dir.dot(n)) : V(); if (up.lengthSq() < 1e-4) up.set(R(-1, 1), R(-1, 1), R(-1, 1)).addScaledVector(n, -up.dot(n)); up.normalize(); const x = V().crossVectors(up, n).normalize(); up.crossVectors(n, x); q.setFromRotationMatrix(new T.Matrix4().makeBasis(x, up, n));
    Object.assign(m, { on: true, t: 0, life, p: p.clone().addScaledVector(n, 0.006 + (i % 12) * 0.0006), q, s: grow ? size * 0.12 : size, max: size, grow, w: wide, a: alpha, burnt, tile }); data.setXYZ(i, tile, alpha, burnt ? 2 : 0); data.needsUpdate = true; mesh.visible = true; place(i); return m; }
  const UP = V(0, 1, 0), hurt = new Map();
  const me = {
    on: true, mark, later: (t, fn) => waiting.push({ t, fn }),
    burn(p, size) { mark(V(p.x, floorAt(p.x, p.z, p.y + 0.3), p.z), UP, size, { tile: 13 + Math.floor(R(0, 3)), burnt: true, life: 70, alpha: 0.85 }); },
    /** a hit at p going along dir; k = 1 is a rifle bullet, 0.3 a cut lip */
    hit(p, dir, k = 1) { if (!me.on) return; k = Math.min(2.4, k); const d = dir.clone().normalize(); spray(p, d, k);
      const stop = k > 0.45 ? wall?.(p, d, 1.2 + k) : null; if (stop) { const n = stop.normal, s = R(0.35, 0.6) * (0.6 + k * 0.5) * (1.2 - stop.t / 5); waiting.push({ t: stop.t / 9, fn: () => { mark(stop.point, n, s, { tile: Math.floor(R(0, 6)), dir: V(d.x, d.y + 0.55, d.z), life: 60 }); for (let i = 0; i < 2 * k; i++) { const q = stop.point.clone().add(V(R(-0.3, 0.3), R(-0.35, 0.3), R(-0.3, 0.3))); q.addScaledVector(n, -q.clone().sub(stop.point).dot(n)); mark(q, n, R(0.05, 0.13), { tile: 6 + Math.floor(R(0, 3)), life: 50 }); } } }); }
      for (let i = 0, c = Math.round(2 + 5 * k); i < c; i++) { const v = d.clone().multiplyScalar(R(0.4, 2.6) * Math.sqrt(k)).add(V(R(-0.7, 0.7), R(-0.3, 1.2), R(-0.7, 0.7))), y = floorAt(p.x, p.z, p.y), h = Math.max(0, p.y - y), t = (v.y + Math.sqrt(v.y * v.y + 19.6 * h)) / 9.8, x = p.x + v.x * t, z = p.z + v.z * t; if (stop && (x - p.x) * d.x + (z - p.z) * d.z > stop.t) continue; const big = i === 0 && k > 0.5, flat = V(v.x, 0, v.z);
        waiting.push({ t, fn: () => mark(V(x, floorAt(x, z, p.y), z), UP, big ? R(0.3, 0.5) * (0.6 + k * 0.4) : R(0.035, 0.11) * (0.8 + k * 0.3), { tile: big ? Math.floor(R(0, 6)) : 6 + Math.floor(R(0, 3)), dir: flat, wide: big ? 1 : R(0.6, 1), life: big ? 55 : 35 }) }); } },
    /** c loses blood for a while: drops where it walks */
    drip(c, amount) { const h = hurt.get(c) || { t: 0, d: 0, at: c.position.clone() }; h.t = Math.min(28, h.t + amount * 0.35); hurt.set(c, h); },
    pool(p, k = 1) { if (me.on) mark(V(p.x, floorAt(p.x, p.z, p.y), p.z), UP, R(0.85, 1.25) * Math.min(1.3, k), { tile: 9 + Math.floor(R(0, 4)), life: 90, grow: 0.16 }); },
    clear() { M.forEach((m, i) => { if (m.on && !m.burnt) { m.on = false; mesh.setMatrixAt(i, off); } }); mesh.instanceMatrix.needsUpdate = true; waiting.length = 0; hurt.clear(); },
    step(dt) {
      for (let i = waiting.length; i--;) if ((waiting[i].t -= dt) <= 0) { const w = waiting[i]; waiting.splice(i, 1); if (me.on) w.fn(); }
      for (const [c, h] of hurt) { h.t -= dt; if (h.t <= 0 || !c.alive || c.health > 75 || (c.object && !c.object.parent)) { hurt.delete(c); continue; } if (me.on && c.mode === 'ragdoll' && c.health < 45 && !h.lay && (h.down = (h.down || 0) + dt) > 2.5) { h.lay = true; me.pool(c.ragdoll?.p?.mid?.x || c.position, 0.45); } if (!me.on || c.mode !== 'move') continue; const far = Math.hypot(c.position.x - h.at.x, c.position.z - h.at.z); h.d += far + dt * 0.35; h.at.copy(c.position); if (h.d > 0.45 + (c.health / 75) * 1.3) { h.d = 0; const x = c.position.x + R(-0.13, 0.13), z = c.position.z + R(-0.13, 0.13); mark(V(x, floorAt(x, z, c.position.y + 0.3), z), UP, R(0.04, 0.1), { tile: 6 + Math.floor(R(0, 3)), life: 40 }); } }
      if (!mesh.visible) return; tick += dt; const slow = tick > 0.2, el = tick; if (slow) tick = 0; let any = false; const rain = 1 + 5 * Math.min(1, wet() || 0);
      for (let i = 0; i < N; i++) { const m = M[i]; if (!m.on) continue; any = true; if (m.grow && m.s < m.max) { m.s += dt * m.grow * m.max * (1.08 - m.s / m.max); place(i); } if (!slow) continue; m.t += el * rain; if (m.t >= m.life) { m.on = false; mesh.setMatrixAt(i, off); mesh.instanceMatrix.needsUpdate = true; continue; } data.setXYZ(i, m.tile, m.a * Math.min(1, (m.life - m.t) / 12), m.burnt ? 2 : Math.min(1, m.t / 40)); data.needsUpdate = true; }
      if (!any) mesh.visible = false; },
    count: () => M.filter((m) => m.on).length,
    dispose() { mesh.removeFromParent(); geo.dispose(); mat.dispose(); map.dispose(); },
  };
  return me;
}
