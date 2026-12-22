// Placeholder car for the map preview. Same shape as the real car module:
// createCar({THREE, scene, city}) -> {ready, step(dt, input), reset(x, z, heading), position, heading, speed, object}
export function createCar({ THREE, scene, city }) {
  const object = new THREE.Group(), body = new THREE.Group(); object.add(body); scene.add(object);
  const mat = (c, o = {}) => new THREE.MeshStandardMaterial({ color: c, roughness: 0.35, metalness: 0.2, ...o });
  const white = mat('#f3f3ef'), dark = mat('#1d2329', { roughness: 0.15 }), rub = mat('#1b1b1c', { roughness: 0.9 }), rim = mat('#b9bec2', { metalness: 0.8 });
  const lampF = new THREE.MeshBasicMaterial({ color: '#fff6df' }), lampR = new THREE.MeshBasicMaterial({ color: '#7d1712' });
  const add = (g, m, x, y, z, p = body) => { const o = new THREE.Mesh(g, m); o.position.set(x, y, z); o.castShadow = true; p.add(o); return o; };
  const prism = (pts, w, bevel = 0.08) => { const s = new THREE.Shape(pts.map((p) => new THREE.Vector2(...p))); return new THREE.ExtrudeGeometry(s, { depth: w - bevel * 2, bevelSize: bevel, bevelThickness: bevel, bevelSegments: 2 }).translate(0, 0, -w / 2 + bevel).rotateY(-Math.PI / 2); };
  add(prism([[-2.1, 0.36], [2.1, 0.36], [2.16, 0.62], [1.95, 0.84], [0.95, 0.98], [-1.5, 1.02], [-2.12, 0.94]], 1.72), white, 0, 0, 0);
  add(prism([[-1.55, 1.0], [0.95, 0.98], [0.2, 1.42], [-0.95, 1.44]], 1.5), dark, 0, 0, 0);
  add(prism([[-0.98, 1.44], [0.16, 1.42], [0.1, 1.49], [-0.85, 1.5]], 1.36, 0.04), white, 0, 0, 0);
  for (const s of [-1, 1]) { add(new THREE.BoxGeometry(0.42, 0.14, 0.12), lampF, s * 0.6, 0.7, 2.16); add(new THREE.BoxGeometry(0.36, 0.16, 0.1), lampR, s * 0.64, 0.82, -2.14); }
  add(new THREE.BoxGeometry(0.52, 0.11, 0.05), mat('#fff'), 0, 0.55, -2.21);
  const wheels = [];
  for (const [x, z] of [[-0.78, 1.3], [0.78, 1.3], [-0.78, -1.3], [0.78, -1.3]]) {
    const piv = new THREE.Group(); piv.position.set(x, 0.32, z); object.add(piv);
    const w = new THREE.Group(); piv.add(w);
    add(new THREE.CylinderGeometry(0.32, 0.32, 0.2, 20).rotateZ(Math.PI / 2), rub, 0, 0, 0, w); add(new THREE.CylinderGeometry(0.2, 0.2, 0.21, 7).rotateZ(Math.PI / 2), rim, 0, 0, 0, w);
    wheels.push([piv, w, z > 0]);
  }
  const beam = new THREE.SpotLight('#ffe9bd', 0, 60, 0.55, 0.6, 1.2); beam.position.set(0, 0.8, 2); beam.target.position.set(0, 0, 14); object.add(beam, beam.target);
  const me = { object, position: object.position, heading: 0, speed: 0, ready: Promise.resolve(), step, reset, lights: (on) => (beam.intensity = on ? 260 : 0) };
  let steer = 0, slip = 0, pitch = 0, vy = 0;
  function reset(x, z, h) { object.position.set(x, city.heightAt(x, z), z); me.heading = h; me.speed = slip = steer = vy = 0; pose(0); }
  function pose(dt) {
    const p = object.position, s = Math.sin(me.heading), c = Math.cos(me.heading);
    const f = city.heightAt(p.x + s * 1.3, p.z + c * 1.3, p.y), b = city.heightAt(p.x - s * 1.3, p.z - c * 1.3, p.y);
    const t = -Math.atan2(f - b, 2.6); pitch += (t - pitch) * Math.min(1, dt * 10); object.rotation.set(pitch, me.heading, 0, 'YXZ');
  }
  function step(dt, i) {
    const n = Math.max(1, Math.ceil(dt / 0.012)), p = object.position; dt /= n;
    for (let k = 0; k < n; k++) {
      const road = k ? me.road : (me.road = city.roadAt(p.x, p.z, p.y)), on = road && road.dist < road.width / 2 + 2.5, v = me.speed;
      let a = 0;
      if (i.throttle) a += v < -0.5 ? 9 : (6.2 * i.throttle) * Math.max(0, 1 - v / 50);
      if (i.brake) a -= v > 0.5 ? 11 * i.brake : 4 * i.brake * Math.max(0, 1 + v / 9);
      a -= v * (on ? 0.03 : 0.22) + Math.sign(v) * Math.min(Math.abs(v) * 4, i.handbrake ? 7 : 0.35);
      me.speed += a * dt;
      const lim = 0.58 / (1 + Math.abs(v) * 0.055); steer += (i.steer * lim - steer) * Math.min(1, dt * 7);
      const w = (v * Math.tan(steer)) / 2.6; me.heading += w * dt * (i.handbrake ? 1.45 : 1);
      slip += (w * v * (i.handbrake ? 0.16 : 0.018) - slip) * Math.min(1, dt * 5);
      const s = Math.sin(me.heading), c = Math.cos(me.heading);
      p.x += (s * me.speed - c * slip) * dt; p.z += (c * me.speed + s * slip) * dt;
      for (const o of [1.35, -1.35]) {
        const x = p.x + s * o, z = p.z + c * o, h = city.collide(x, z, 0.95, p.y); if (!h) continue;
        p.x += h.x - x; p.z += h.z - z; const into = -(s * h.nx + c * h.nz) * Math.sign(me.speed); if (into > 0) me.speed *= Math.max(0.05, 1 - into * 0.55);
      }
      const g = city.heightAt(p.x, p.z, p.y); if (p.y > g + 0.05) { vy -= 9.8 * dt; p.y = Math.max(g, p.y + vy * dt); } else { p.y = g; vy = 0; }
    }
    pose(dt * n);
    for (const [piv, w, front] of wheels) { w.rotation.x += (me.speed * dt * n) / 0.32; if (front) piv.rotation.y = steer; }
    body.rotation.z += (slip * 0.02 - body.rotation.z) * 0.1; lampR.color.set(i.brake || i.handbrake ? '#ff2d1c' : '#7d1712');
  }
  return me;
}
