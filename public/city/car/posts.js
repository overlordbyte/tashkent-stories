// Trees, lamps, traffic lights, signs, rails and benches a car can run into: what stands near, what falls and how it falls.
// physics.js decides which blow breaks what. The city hides the drawn piece (city.fell) and hands it over; it falls here.
// Traffic lights belong to the traffic module, which leaves its own list in city.lights with the same three functions: posts, fell, stand.
const all = new WeakMap(), CELL = 6, LOW = 45, FAR = 280;
/** One for every city: { near(x, z, r), hit(x, z, r, y), fell(event, car), sweep(car) } or null for a world without posts. */
export function postsOf(world, THREE, scene) {
  if (!world?.posts || !scene) return null; let me = all.get(world); if (!me) { all.set(world, (me = create(world, THREE, scene))); world.knock = me.sweep; } return me;
}
function create(city, THREE, scene) {
  let cells = new Map(), asked = 0, driver = null, drove = 0, eye = null, fx = null; // the camera and the dust of a car of this player's own serve for the others too
  const lying = [], UP = new THREE.Vector3(0, 1, 0), P = new THREE.Vector3(), Q = new THREE.Quaternion(), ONE = new THREE.Vector3(1, 1, 1);
  const from = (z) => (z.kind === 2 ? city.lights : city);
  // physics asks some 100 times a second for every car: what stands in a square of 6 m is kept for two seconds
  function near(x, z) {
    const now = performance.now(); if (now - asked > 2000) { asked = now; cells.clear(); } const i = Math.floor(x / CELL), j = Math.floor(z / CELL), k = i * 100003 + j; let l = cells.get(k);
    if (!l) { l = []; const X = (i + .5) * CELL, Z = (j + .5) * CELL, R = CELL * .71 + 9; for (const w of [city, city.lights]) for (const p of reach(w, X, Z, R)) { const a = [p.x, p.z, p.radius, p.height, p.kind]; a.post = p; l.push(a); } cells.set(k, l); }
    return l;
  }
  // city.posts() looks into one square of 5 m only, a bus reaches further
  function reach(w, X, Z, R) {
    if (!w?.posts) return []; const seen = new Map(); for (let a = -R; a <= R; a += 4.5) for (let b = -R; b <= R; b += 4.5) for (const p of w.posts(X + a, Z + b, 4)) seen.set(Math.round(p.x * 10) + ',' + Math.round(p.z * 10) + ',' + p.kind, p); return seen.values();
  }
  /** For motorcycles, as city.collide(): a post stops them like a wall. */
  function hit(x, z, r, y) {
    if (y > 2.5) return null; for (const [px, pz, q, h] of near(x, z)) { if (y > h) continue; const dx = x - px, dz = z - pz, d = Math.hypot(dx, dz), R = r + q; if (d < R && d > 1e-6) return { x: px + dx / d * R, z: pz + dz / d * R, nx: dx / d, nz: dz / d }; } return null;
  }
  /** e: the event of physics.js { post, speed, v: [x, z] }, car: who did it */
  function fell(e, car) {
    const p = e.post.post, pieces = from(p)?.fell(p); if (!pieces) return; cells.clear(); const foot = new THREE.Vector3(p.x, city.heightAt(p.x, p.z, car.position.y + .5) || 0, p.z), push = Math.min(e.speed, 30), soft = p.kind === 1, hard = Math.min(1, Math.max(.15, push / 22));
    // forward and to the side where it stood, so that it does not come down through the car
    const on = new THREE.Vector3(e.v[0], 0, e.v[1]); if (on.lengthSq() < .01) on.set(0, 0, 1); on.normalize(); const side = (p.x - car.position.x) * on.z - (p.z - car.position.z) * on.x, way = on.clone().applyAxisAngle(UP, side > 0 ? 1 : -1), group = new THREE.Group(); group.position.copy(foot); scene.add(group);
    for (const o of pieces) { o.position.set(0, 0, 0); o.castShadow = true; o.frustumCulled = false; group.add(o); }
    lying.push({ p, group, foot, way, axis: UP.clone().cross(way), high: Math.max(.8, p.height), lean: soft ? 1.38 : Math.PI / 2 - .02, angle: 0, turn: Math.min(3.4, Math.max(.5, push * .16)) * (soft ? .6 : 1), slide: push * (soft ? .1 : .3), slid: 0, at: performance.now(), soft, car, thick: p.kind > 3 ? 0 : p.radius * .9 });
    car.audio?.play(soft ? 'thump' : 'clunk', .5 + .7 * hard, { rate: soft ? .7 : .8 }); const v = [e.v[0] * .5, 0, e.v[1] * .5], at = [foot.x, foot.y + .4, foot.z];
    for (let i = 0; i < 10; i++) { (car.effects || fx)?.emit('dust', [foot.x, foot.y, foot.z], v, hard); if (soft || p.kind === 6) (car.effects || fx)?.emit('chip', at, v, .25); else (car.effects || fx)?.emit('spark', at, v, [way.x, .5, way.z]); }
    sweepUp();
  }
  /** Every car calls this in its own step; the first one moves what is falling, so it keeps to the clock of the game. */
  function step(dt, car) {
    if (car.camera) eye = car.camera; if (car.effects) fx = car.effects; if (!lying.length) return; const now = performance.now(); if (driver !== car && now - drove < 400) return; driver = car; drove = now;
    for (const f of lying) {
      if (!f.turn && !f.slide) continue; const was = f.turn; f.turn += 1.5 * 9.81 / f.high * Math.sin(f.angle) * dt; f.angle += f.turn * dt;
      if (f.angle >= f.lean) {
        f.angle = f.lean; f.turn = was > .7 ? -was * (f.soft ? .12 : .2) : 0;
        if (was > .7) { const k = Math.min(1, was / 3), far = eye ? eye.getWorldPosition(P).distanceTo(f.foot) : 10; f.car.audio?.play(f.soft ? 'thump' : 'clunk', (.3 + .7 * k) * Math.min(1, 14 / Math.max(far, 1)), { rate: f.soft ? .55 : .6 });
          for (let i = 0; i < 8; i++) { const s = f.high * (.2 + i * .1); (f.car.effects || fx)?.emit('dust', [f.foot.x + f.way.x * s, f.foot.y, f.foot.z + f.way.z * s], [f.way.x, 0, f.way.z], k * .6); } }
      }
      f.slid += f.slide * dt; f.slide = Math.max(0, f.slide - 7 * dt); f.group.quaternion.copy(Q.setFromAxisAngle(f.axis, f.angle)); f.group.position.copy(f.foot).addScaledVector(f.way, f.slid).addScaledVector(UP, f.thick * Math.sin(f.angle)); // lying, half of its thickness is above the ground
    }
  }
  // what lies gets up again when nobody can see it
  function sweepUp() {
    for (let i = lying.length - 1; i >= 0; i--) { const f = lying[i], at = eye ? eye.getWorldPosition(P) : f.car.position; if (performance.now() - f.at < LOW * 1000 || Math.hypot(at.x - f.foot.x, at.z - f.foot.z) < FAR) continue; lying.splice(i, 1); remove(f); from(f.p)?.stand(f.p); cells.clear(); }
    clearTimeout(sweepUp.t); if (lying.length) sweepUp.t = setTimeout(sweepUp, 15000);
  }
  function remove(f) { scene.remove(f.group); for (const o of f.group.children) { if (o.userData.own) o.geometry.dispose(); o.dispose?.(); } }
  /** For cars that are moved by somebody else, such as other players: whatever breakable stands well inside such a car must have been broken by it.
   *  car: { position, heading, size, centre, velocity: Vector3, camera, audio, effects }. Others reach it as city.knock(car). */
  function sweep(car) {
    const v = car.velocity, speed = Math.hypot(v.x, v.z), o = car.position; if (speed < 2) return; const s = Math.sin(car.heading), c = Math.cos(car.heading);
    for (const a of [...near(o.x, o.z)]) { if (!a[4] || a[4] === 1 && a[2] > .15 || o.y > a[3]) continue; const dx = a[0] - o.x, dz = a[1] - o.z, along = dx * s + dz * c - (car.centre || 0), over = dx * c - dz * s; if (Math.abs(along) < car.size.length / 2 - .25 && Math.abs(over) < car.size.width / 2 - .2) fell({ post: a, speed, v: [v.x, v.z] }, car); }
  }
  return { near, hit, fell, step, sweep, get lying() { return lying.length; } };
}
