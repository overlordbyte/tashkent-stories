// Cars that flee, one and the same for everybody: the host's browser drives them, the others show them and send their blows.
// Built on multiplayer/share.js, so when the host leaves, the closest player goes on with them.
const lerp = (a, b, t) => a + (b - a) * t;

export async function createRunaways(match, { from, count, cars, onRam }) {
  const { game, THREE, GLTFLoader, clone } = match, root = new URL(game.base, document.baseURI).href, get = (f) => import(/* webpackIgnore: true */ /* turbopackIgnore: true */ root + f), P = game.plugins.find((p) => p.ghosts), share = P?.share, M = game.missions;
  const [{ createCar }, { createDriver }, { createActor }, { createCharacter }, { touch, takeBlow }] = await Promise.all(['car/car.js', 'missions/driver.js', 'missions/actors.js', 'character/character.js', 'multiplayer/contact.js'].map(get));
  const list = [], q = new THREE.Quaternion(), qb = new THREE.Quaternion(), v3 = new THREE.Vector3(); let dead = false, moving = false;
  const slotOf = (i) => { for (let n = 0; n < 6; n++) { const u = i * 2.1 + 0.6 + n * 0.9, to = M.kerb({ x: from.x + Math.sin(u) * 700, z: from.z + Math.cos(u) * 700 }), r = to && M.nav.route(from, to, { min: 3 }); if (r && r.length > 200) return r; } return null; };
  const further = (o) => { const e = o.end ? { ...o.end, heading: o.at(o.length).heading } : o; for (let n = 0; n < 8; n++) { const u = e.heading + (Math.random() - 0.5) * 2.2, d = 500 + Math.random() * 500, w = Math.hypot(e.x - from.x, e.z - from.z) > 1300 ? Math.atan2(from.x - e.x, from.z - e.z) + (Math.random() - 0.5) : u, to = M.kerb({ x: e.x + Math.sin(w) * d, z: e.z + Math.cos(w) * d }), r = to && M.nav.route(e, to, { min: 3 }); if (r && r.length > 150) return r; } return null; };
  const add = (i) => { const o = { i, gid: i + 1, epoch: 1, guest: null, nerve: 100, stop: false, car: null, drive: null, man: null, x: from.x, z: from.z }; list.push(o); return o; };
  function man(o) { o.man?.dispose(); o.man = createActor({ THREE, GLTFLoader, clone, scene: game.scene, city: game.city, createCharacter, base: root + 'character/', look: cars[o.i].look, x: o.x, z: o.z }); o.man.drive(o.car); }
  function clear(o) { o.man?.dispose(); o.man = null; const c = o.car; o.car = o.drive = null; if (!c) return; const i = game.cars.indexOf(c); if (i >= 0) game.cars.splice(i, 1); c.dispose(); }
  function own(o, routes, s, speed = 0) { // a full car with a driver, in this browser
    const c = createCar({ THREE, GLTFLoader, scene: game.scene, city: game.city, camera: game.camera, carBase: root + 'car/', model: cars[o.i].model, color: cars[o.i].color }), old = { ...o }; c.locked = true; o.busy = true;
    c.ready.then(() => { if (dead || o.guest) return c.dispose(); clear(old); o.car = c; o.man = null; o.busy = false; game.cars.push(c); o.drive = createDriver(c, { routes, limit: 19 + o.i, brave: 1.02, more: further }); o.drive.place(s); if (speed) c.launch?.(speed); c.start?.(); c.audio?.mute?.(game.quiet); c.lights?.(game.time !== 'day'); o.was = c.velocity.clone(); man(o); }).catch((e) => { console.warn('runaway', e); o.busy = false; o.stop = true; });
  }
  const kind = {
    id: 3, size: 32, see: 6000, list: () => list, at: (o) => (o.car ? o.car.position : o), mark: (o) => (o.stop ? 1000 : 0) + Math.round(o.nerve), byId: (g) => list.find((o) => o.gid === g),
    write(d, a, o) { const c = o.car, p = c?.position || o; d.setUint8(a, o.i); d.setUint8(a + 1, o.stop ? 1 : 0); d.setUint8(a + 2, Math.max(0, Math.round(o.nerve))); d.setInt8(a + 3, Math.round((c?.steer || 0) * 100)); d.setFloat32(a + 4, p.x); d.setFloat32(a + 8, p.y || 0); d.setFloat32(a + 12, p.z); q.copy(c ? c.object.quaternion : qb.identity()); [q.x, q.y, q.z, q.w].forEach((n, i) => d.setInt16(a + 16 + i * 2, Math.round(n * 32000))); const v = c?.velocity; [v?.x || 0, v?.y || 0, v?.z || 0].forEach((n, i) => d.setInt16(a + 24 + i * 2, Math.round(Math.max(-300, Math.min(300, n)) * 100))); d.setInt16(a + 30, 0); },
    read(d, a) { const i = d.getUint8(a), n = (k) => d.getInt16(a + k); if (i >= cars.length) return null; return { i, stop: !!d.getUint8(a + 1), nerve: d.getUint8(a + 2), steer: d.getInt8(a + 3) / 100, x: d.getFloat32(a + 4), y: d.getFloat32(a + 8), z: d.getFloat32(a + 12), q: [n(16) / 32000, n(18) / 32000, n(20) / 32000, n(22) / 32000], v: [n(24) / 100, n(26) / 100, n(28) / 100] }; },
    make(s) { const o = add(s.i); o.x = s.x; o.z = s.z; return o; }, news(o, s) { o.nerve = s.nerve; o.stop = s.stop; if (!o.car) { o.x = s.x; o.z = s.z; } }, ready: () => false,
    claim(o) { moving = true; const c = o.car, p = c?.position || o, h = c?.heading || 0; o.busy = true; const r = further({ x: p.x, z: p.z, heading: h }); if (r && !o.stop) own(o, [r], 0, c ? Math.abs(c.speed) : 0); else { o.busy = false; o.stop = true; if (c) { c.velocity.set(0, 0, 0); c.speed = 0; } } }, lost(o) { clear(o); }, remove() {},
  };
  share?.add(kind);
  return {
    list,
    /** The host lets them loose. */
    go() { moving = true; for (let i = 0; i < count; i++) { const o = add(i), r = slotOf(i); if (r) own(o, [r], Math.min(r.length * 0.3, 55 + i * 14)); else o.stop = true; } },
    blow(from, i, b) { const o = list.find((k) => k.i === i); if (!o || o.guest || !o.car?.physics || !b || !(b.impulse >= 0 && b.impulse < 4e5) || !Array.isArray(b.dir) || !Array.isArray(b.at)) return; takeBlow(o.car, P.ghosts.list.get(from)?.car, b); },
    step(dt, hunters) {
      const me = game.car; for (const o of list) {
        if (o.guest) {
          const s = share.sample(o); if (!s) continue; const [a, b, u, on] = s; if (!o.car) { o.car = P.ghosts.makeCar('qochoq' + o.i, cars[o.i].model, cars[o.i].color); man(o); } const c = o.car;
          q.set(...a.q); qb.set(...b.q); c.object.quaternion.copy(q.slerp(qb, u)); c.velocity.set(lerp(a.v[0], b.v[0], u), lerp(a.v[1], b.v[1], u), lerp(a.v[2], b.v[2], u)); c.position.set(lerp(a.x, b.x, u) + c.velocity.x * on, lerp(a.y, b.y, u), lerp(a.z, b.z, u) + c.velocity.z * on); c.object.updateMatrixWorld(); v3.set(0, 0, 1).applyQuaternion(c.object.quaternion); c.heading = Math.atan2(v3.x, v3.z); c.speed = c.velocity.dot(v3); c.steer = lerp(a.steer, b.steer, u); c.engine = !o.stop; c.braking = o.stop; c.hitT = Math.max(0, c.hitT - dt); c.step(dt); c.listen(c.distance < 60 && !o.stop);
          if (me.physics && !me.away) { const w = touch(me, c, dt, false); if (w) onRam(o, w); }
        } else if (o.car && o.drive) {
          const c = o.car, d = o.drive; d.halt = o.stop; if (moving) d.step(dt, { others: game.cars, camera: game.camera }); const near = Math.min(...hunters().map((p) => Math.hypot(p.x - c.position.x, p.z - c.position.z)), 999);
          const jump = c.velocity.distanceTo(o.was); o.was.copy(c.velocity); if (!o.stop) { if (near < 9 && jump > 1.6) o.nerve -= Math.min(34, jump * 7); if (near < 15) o.nerve -= dt * 3.2; else if (near > 60) o.nerve = Math.min(100, o.nerve + dt * 1.5); if (c.wrecked) o.nerve = 0; if (o.nerve <= 0) { o.nerve = 0; o.stop = true; } }
        }
        if (o.car) { o.x = o.car.position.x; o.z = o.car.position.z; o.man?.step(dt, { camera: game.camera, cars: [], quick: Math.hypot(o.x - game.player.position.x, o.z - game.player.position.z) < 45 }); }
      }
    },
    still: (o) => o.stop && (!o.car || Math.abs(o.car.speed) < 1),
    off() { dead = true; share?.remove(kind); for (const o of list) clear(o); list.length = 0; },
  };
}
