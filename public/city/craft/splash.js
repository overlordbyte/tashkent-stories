// What the water does around whoever is in it: rings on it (drawn by the water itself, see `rings` in game/look.js), drops and spray, and cars that end up there.
// Spray, smoke and flames of the crafts are one cloud of points: one draw call, nothing is made while playing.
const N = 420, R = (a, b) => a + Math.random() * (b - a), clamp = (v, a, b) => (v < a ? a : v > b ? b : v);
const VS = 'attribute float size; attribute vec4 tint; varying vec4 vT; uniform float uH; void main() { vT = tint; vec4 p = modelViewMatrix * vec4(position, 1.); gl_Position = projectionMatrix * p; gl_PointSize = clamp(size * uH * projectionMatrix[1][1] / gl_Position.w, 0., 420.); }';
const FS = 'uniform sampler2D uMap; varying vec4 vT; void main() { float a = texture2D(uMap, gl_PointCoord).a * vT.a; if (a < .004) discard; gl_FragColor = vec4(vT.rgb, a);\n#include <tonemapping_fragment>\n#include <colorspace_fragment>\n}';
export const FLOATS = 9; // seconds until the cabin of a car is full

export function createSplashes({ THREE: T, game, sound }) {
  const { city, scene, camera } = game, U = city.look.U, list = Array.from({ length: 16 }, () => ({ x: 0, z: 0, t: 9, k: 0 })); let next = 0;
  // ---------- the cloud: moves by itself; grav: how it falls; floor: gone when it meets the water
  const c = document.createElement('canvas'); c.width = c.height = 64; { const g = c.getContext('2d'), q = g.createRadialGradient(32, 32, 0, 32, 32, 32); q.addColorStop(0, 'rgba(255,255,255,1)'); q.addColorStop(0.4, 'rgba(255,255,255,.62)'); q.addColorStop(1, 'rgba(255,255,255,0)'); g.fillStyle = q; g.fillRect(0, 0, 64, 64); }
  const pos = new Float32Array(N * 3).fill(-999), size = new Float32Array(N), tint = new Float32Array(N * 4), g = new T.BufferGeometry(), P = Array.from({ length: N }, () => ({ t: 1, life: 0, vx: 0, vy: 0, vz: 0, s0: 0, s1: 0, a: 0, grav: 0, drag: 0 })); g.setAttribute('position', new T.BufferAttribute(pos, 3)); g.setAttribute('size', new T.BufferAttribute(size, 1)); g.setAttribute('tint', new T.BufferAttribute(tint, 4));
  const map = new T.CanvasTexture(c), m = new T.Points(g, new T.ShaderMaterial({ uniforms: { uMap: { value: map }, uH: { value: 450 } }, vertexShader: VS, fragmentShader: FS, transparent: true, depthWrite: false })); m.frustumCulled = false; m.renderOrder = 8; m.name = 'spray'; scene.add(m); let at = 0, busy = 0;
  function puff(x, y, z, vx, vy, vz, life, s0, s1, a, grav, drag, r, gg, b) { const i = at = (at + 1) % N, q = P[i]; q.t = 0; q.life = life; q.vx = vx; q.vy = vy; q.vz = vz; q.s0 = s0; q.s1 = s1; q.a = a; q.grav = grav; q.drag = drag; pos[i * 3] = x; pos[i * 3 + 1] = y; pos[i * 3 + 2] = z; tint[i * 4] = r; tint[i * 4 + 1] = gg; tint[i * 4 + 2] = b; busy = 2; m.visible = true; }
  const lit = () => 0.25 + 0.75 * (1 - city.uni.night.value); // points have no light of their own
  const fx = {
    drop(x, y, z, vx, vy, vz) { const l = lit(); puff(x, y, z, vx, vy, vz, R(0.5, 1), R(0.03, 0.07), 0.03, 0.85, 9.8, 0.4, 0.75 * l, 0.82 * l, 0.84 * l); },
    steam(x, y, z, vx, vy, vz, k) { const l = lit(); puff(x, y, z, vx, vy, vz, R(0.5, 1.1), 0.25 + k * 0.6, 0.7 + k * 1.8, 0.34, 2.6, 1.6, 0.75 * l, 0.8 * l, 0.82 * l); },
    fume(x, y, z, vx, vy, vz, dark) { const l = lit(), c = (dark > 0.7 ? 0.05 : 0.22) * (0.4 + 0.6 * l) * R(0.7, 1.2); puff(x, y, z, vx + R(-0.4, 0.4), vy + R(0.4, 1.2), vz + R(-0.4, 0.4), R(1.8, 3.4), 0.5, R(2.4, 4.2), 0.5, -0.7, 0.7, c, c, c * 1.03); },
    flame(x, y, z, vx, vy, vz, k) { puff(x, y, z, vx, vy, vz, R(0.25, 0.6), k * 0.6, k * R(0.7, 1.4), 0.85, -3, 2, 4, R(1, 1.9), 0.22); },
    spark(x, y, z, vx, vy, vz) { puff(x, y, z, vx, vy, vz, R(0.3, 0.8), 0.05, 0.02, 1, 9.8, 0.5, 5, 2.6, 0.7); },
  };
  function cloud(dt) { if (!busy) return; m.material.uniforms.uH.value = game.renderer.domElement.height / 2; let any = false;
    for (let i = 0; i < N; i++) { const q = P[i]; if (q.t >= q.life) { size[i] = 0; continue; } any = true; q.t += dt; const u = Math.min(1, q.t / q.life), k = Math.exp(-q.drag * dt), j = i * 3; q.vy -= q.grav * dt; q.vx *= k; q.vy *= k; q.vz *= k; pos[j] += q.vx * dt; pos[j + 1] += q.vy * dt; pos[j + 2] += q.vz * dt; if (q.grav > 5 && pos[j + 1] < 0) q.t = q.life; size[i] = q.s0 + (q.s1 - q.s0) * Math.sqrt(u); tint[i * 4 + 3] = q.a * (1 - u) * Math.min(1, q.t * 30); }
    g.attributes.position.needsUpdate = g.attributes.size.needsUpdate = g.attributes.tint.needsUpdate = true; if (!any && --busy <= 0) { busy = 0; m.visible = false; } }

  const spot = new T.Vector3(), eye = new T.Vector3();
  /** Something has just hit the water: where, and how hard, 0 to 1 */
  function splash(x, z, k) {
    spot.set(x, 0, z); const d = spot.distanceTo(eye.copy(camera.position)); if (d > 200) return; sound.say(k, spot, Math.min(1.2, 0.25 + k), R(0.94, 1.06));
    const r = list[next = (next + 1) % 16]; r.x = x; r.z = z; r.t = 0; r.k = clamp(k, 0.12, 1); if (d > 90) return;
    for (let i = Math.floor(k * 46); i > 0; i--) fx.drop(x, 0.05 + k * 0.3, z, R(-2.2, 2.2) * k, 1.5 + R(0, 3) * k, R(-2.2, 2.2) * k); if (k > 0.25) for (let i = Math.floor(k * 9); i > 0; i--) fx.steam(x, 0.1, z, R(-1.5, 1.5), k * 2.6, R(-1.5, 1.5), k * 0.9);
  }
  function rings(dt) { let n = 0; for (const r of list) { if (r.t >= 4.5) continue; r.t += dt; if (r.t < 4.5) U.rings.value[n++].set(r.x, r.z, r.t, r.k); } U.ringN.value = n; }

  // ---------- cars. A car in deep water: the engine dies, it floats a little, turns and goes down slowly. After its physics have stepped
  const soaked = new Map(), nose = new T.Vector3();
  function cars(dt) {
    let own = 0; if (city.water.empty) return own;
    for (const car of game.cars) { const f = car.physics; if (!f || car.traffic || car.remote) continue; const p = car.position, sunk = clamp((-p.y - 0.25) / 1.1, 0, 1), bed = sunk > 0 ? -city.heightAt(p.x, p.z, p.y) : 0;
      if (bed < 0.45 || sunk <= 0) { if (car.drowned || soaked.has(car)) { soaked.delete(car); car.drowned = false; } continue; }
      let s = soaked.get(car); if (!s) soaked.set(car, s = { t: 0, was: 0 }); const v = f.v, speed = Math.hypot(v[0], v[1], v[2]);
      if (s.t === 0 || (speed > 2.5 && s.t - s.was > 0.5)) { s.was = s.t; nose.set(0, 0, 1).applyQuaternion(car.object.quaternion).multiplyScalar((car.size?.length || 4.4) * 0.4 * Math.min(1, speed)); splash(p.x + nose.x, p.z + nose.z, clamp(speed / 11, 0.15, 1)); }
      s.t += dt; if (s.t > FLOATS * 0.6 && s.t < FLOATS * 2 && s.t - s.was > 0.7) { s.was = s.t; splash(p.x + R(-0.6, 0.6), p.z + R(-0.6, 0.6), 0.2); } // bubbles
      const air = clamp(1 - s.t / FLOATS, 0, 1), deep = bed > 0.9; car.drowned = deep; if (deep) { if (!car.wrecked) f.engineOn = false; const lift = Math.min(9.81 * sunk * (0.55 + 1.15 * air), 9.81 * 1.6); v[1] += (lift - v[1] * 2.6 * sunk) * dt; } // carried by its air, which bubbles out; the water holds it back
      const k = 1 - Math.min(0.6, dt * sunk * (deep ? 1.3 : 0.8)); v[0] *= k; v[2] *= k; f.w[0] *= k * k; f.w[1] *= k * k; f.w[2] *= k * k;
      if (deep) { const up = f.dir(0, 1, 0), a = f.dir(0, 0, 1), n = 0.22 * Math.min(air, 4 * (1 - air)), tx = a[0] * n, tz = a[2] * n; f.w[0] += (up[1] * tz - up[2]) * 5 * sunk * dt; f.w[2] += (up[0] - up[1] * tx) * 5 * sunk * dt; } // floats the right way up, the heavy engine first
      if (car.burning && sunk > 0.6 && !car.wrecked) { car.burning = false; car.health = Math.max(1, car.health); }
      if (car === game.hero?.car && deep) own = s.t; }
    for (const k of soaked.keys()) if (!game.cars.includes(k)) soaked.delete(k); return own; // how long the player has been going down in one
  }
  return { fx, splash, cars, step(dt) { rings(dt); cloud(dt); }, dispose() { U.ringN.value = 0; scene.remove(m); g.dispose(); map.dispose(); m.material.dispose(); } };
}
