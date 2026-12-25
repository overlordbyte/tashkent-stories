// The ambulance for everybody (medics/medics.js): each browser runs the one that comes to the people of its own street; the others see the same van,
// lamps, siren, crew and stretcher. As with the police nobody takes it over: when its player leaves, it goes too.
import { lay, REACH } from '../medics/care.js';
const lerp = (a, b, t) => a + (b - a) * t, clamp = (v, a, b) => Math.min(b, Math.max(a, v)), wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a)), S = 32000, MAN = 9, TASKS = [null, 'tend', 'press', 'push'];

export function createAid({ THREE, game, ghosts, online, share }) {
  const A = game.medics, guests = [], told = new Set(), idle = [[], []]; let n = 0, clock = 0, hiring = false; const qa = new THREE.Quaternion(), qb = new THREE.Quaternion(), v3 = new THREE.Vector3();
  const van = () => A.van, onFoot = (c) => c && c.object.visible && !/seat|ride|toCar|enter|exit/.test(c.mode), sits = (c) => c && !onFoot(c);
  const kind = share.add({
    id: 5, size: 28 + MAN * 2, see: 300, list: () => [...A.units, ...guests], at: (u) => (u.guest ? u : u.seen || van().position), mark: (u) => (u.guest ? 0 : u.t * 100 + (u.crew[0]?.position.x || 0) * 37 + (u.crew[1]?.position.z || 0) * 91), byId: (g) => guests.find((u) => u.gid === g),
    write(d, a, u, ox, oz) {
      const c = van(), p = c.position, q = c.object.quaternion, v = c.velocity, i16 = (o, x) => d.setInt16(a + o, clamp(Math.round(x), -32767, 32767));
      d.setUint8(a, (A.loud ? 1 : 0) | (c.wrecked ? 2 : 0) | (c.burning ? 4 : 0) | (u.bed ? 8 : 0)); d.setUint8(a + 1, clamp(c.health, 0, 100)); i16(2, (p.x - ox) * 50); i16(4, (p.z - oz) * 50); i16(6, p.y * 100); [q.x, q.y, q.z, q.w].forEach((k, i) => i16(8 + i * 2, k * S)); [v.x, v.y, v.z].forEach((k, i) => i16(16 + i * 2, k * 200)); d.setInt8(a + 22, clamp((c.steer || 0) * 100, -100, 100)); d.setUint8(a + 23, 0);
      d.setUint32(a + 24, (u.bed && u.who?.gid?.()) || 0);
      [0, 1].forEach((i) => { const m = u.crew[i], o = 28 + i * MAN; d.setUint8(a + o, !m ? 0 : sits(m) ? 1 : (!m.alive ? 4 : m.mode === 'ragdoll' ? 3 : 2) | Math.max(0, TASKS.indexOf(m.care.task)) << 3 | (m.care.case ? 32 : 0)); if (!m) return; i16(o + 1, (m.position.x - p.x) * 100); i16(o + 3, (m.position.z - p.z) * 100); i16(o + 5, (m.position.y - p.y) * 100); d.setInt8(a + o + 7, Math.round(wrap(m.heading) * 40)); d.setUint8(a + o + 8, clamp(m.speed * 25, 0, 255)); });
    },
    read(d, a, ox, oz) { const i = (o) => d.getInt16(a + o), x = ox + i(2) / 50, z = oz + i(4) / 50, y = i(6) / 100, f = d.getUint8(a); return { f, health: d.getUint8(a + 1), x, y, z, q: [i(8) / S, i(10) / S, i(12) / S, i(14) / S], v: [i(16) / 200, i(18) / 200, i(20) / 200], steer: d.getInt8(a + 22) / 100, bed: d.getUint32(a + 24), men: [0, 1].map((k) => { const o = 28 + k * MAN, s = d.getUint8(a + o); return { s: s & 7, task: TASKS[(s >> 3) & 3], bag: !!(s & 32), x: x + i(o + 1) / 100, z: z + i(o + 3) / 100, y: y + i(o + 5) / 100, h: d.getInt8(a + o + 7) / 40, v: d.getUint8(a + o + 8) / 25 }; }) }; },
    make(s) { if (guests.length > 3) return null; const u = { n: ++n, x: s.x, z: s.z, men: [null, null], car: null }; guests.push(u); return u; }, news() {}, ready: () => false, claim: (u) => drop(u), lost() {}, remove: drop,
  });
  function drop(u) { const i = guests.indexOf(u); if (i >= 0) guests.splice(i, 1); u.car?.dispose(); u.car = null; u.stretcher?.free(); u.stretcher?.removeFromParent(); u.men.forEach((m, k) => free(u, k)); up(u); }
  const free = (u, k) => { const m = u.men[k]; if (!m) return; m.object.visible = false; m.care.task = null; m.care.case = false; u.men[k] = null; idle[k].push(m); }, up = (u) => { if (!u.bed) return; u.bed.off(); u.bedded.bed = false; u.bed = u.bedded = null; };
  function medic(u, k, a, b, t, dt) {
    const s = b.men[k]; if (!s.s) return free(u, k); if (!u.men[k]) { if (idle[k].length) u.men[k] = idle[k].pop(); else { if (!hiring) { hiring = true; A.hire(k).then((m) => { m.object.visible = false; idle[k].push(m); }).catch((e) => console.warn('guest medic', e)).finally(() => { hiring = false; }); } return; } u.men[k].revive(s.x, s.z, s.h); }
    const m = u.men[k]; m.care.task = s.task; m.care.case = s.bag; m.dress(); m.updateDetail(game.camera); m.object.visible = true;
    if (s.s === 1) { if (m.car !== u.car) m.seated(u.car, k ? 0 : null); m.step(dt, {}); return; } if (m.car) { m.revive(s.x, s.z, s.h); m.position.y = s.y; }
    const q = a.men[k].s > 1 ? a.men[k] : s, x = lerp(q.x, s.x, t), z = lerp(q.z, s.z, t), ex = x - m.position.x, ez = z - m.position.z; if (s.s === 4 && m.alive) m.hurt(1000, 'torso'); else if (s.s === 3 && m.mode === 'move') m.knockDown(v3.set(Math.sin(s.h) * 2, 0.5, Math.cos(s.h) * 2)); else if (s.s === 2 && !m.alive) m.revive(x, z, s.h);
    if (Math.hypot(ex, ez) > 3 && m.mode === 'move') { m.position.x = x; m.position.z = z; } const vx = Math.sin(s.h) * s.v + ex * 1.6, vz = Math.cos(s.h) * s.v + ez * 1.6, v = Math.hypot(vx, vz), top = v > 3.2 ? 6 : v > 1.7 ? 3.05 : 1.4, go = m.mode === 'move' && v > 0.25 ? Math.min(1, v / top) / v : 0;
    m.step(dt, { x: vx * go, z: vz * go, gait: top > 5 ? 'sprint' : top > 2 ? 'run' : 'walk' }); if (m.mode === 'move') { const e = Math.min(1, dt * 6); m.position.x += ex * e; m.position.z += ez * e; if (!go) m.heading += wrap(s.h - m.heading) * e; }
  }
  function carried(u, b) { // the stretcher runs before whoever holds its bar; the person on it is one of the crowd's, shown by crowd.js
    const m = u.men.find((q) => q?.care.rolls && q.mode === 'move'); if (!m) { if (u.stretcher) u.stretcher.visible = false; return up(u); } if (!u.stretcher) game.scene.add((u.stretcher = A.makeStretcher())); const g = u.stretcher, x = m.position.x + Math.sin(m.heading) * REACH, z = m.position.z + Math.cos(m.heading) * REACH; g.visible = true; g.position.set(x, m.position.y, z); g.rotation.y = m.heading;
    if (b.bed && !u.bed) { const p = game.crowd?.list.find((q) => q.gid === b.bed && q.ok && q.guest); if (p) { u.bedded = p; u.bed = lay(THREE, p.c); p.bed = true; } } else if (!b.bed) up(u); u.bed?.place(x, m.position.y, z, m.heading);
  }

  return {
    guests,
    step(dt) {
      clock += dt; const here = new Set(A.units); for (const u of told) if (!here.has(u)) { told.delete(u); share.removed(kind, u, true); u.gid = 0; } for (const u of here) { told.add(u); u.seen = van().position; } /* asked for once more when the unit is over and its van is no longer A.van */ A.guests = guests; const night = game.time === 'day' ? 0 : game.time === 'evening' ? 0.5 : 1;
      for (const u of [...guests]) {
        const g = share.sample(u); if (!g) continue; const [a, b, k, on] = g; if (!u.car) A.lamps.fit((u.car = ghosts.makeCar('tez' + u.n, 'tezyordam', '#f4f4f2'))); const c = u.car, o = c.object; c.seats = A.seats;
        qa.set(...a.q); qb.set(...b.q); o.quaternion.copy(qa.slerp(qb, k)).normalize(); c.velocity.set(lerp(a.v[0], b.v[0], k), lerp(a.v[1], b.v[1], k), lerp(a.v[2], b.v[2], k)); o.position.set(lerp(a.x, b.x, k) + c.velocity.x * on, lerp(a.y, b.y, k), lerp(a.z, b.z, k) + c.velocity.z * on); o.updateMatrixWorld();
        u.x = o.position.x; u.z = o.position.z; v3.set(0, 0, 1).applyQuaternion(o.quaternion); c.heading = Math.atan2(v3.x, v3.z); c.speed = c.velocity.dot(v3); c.steer = lerp(a.steer, b.steer, k); c.health = b.health; c.wrecked = !!(b.f & 2); c.burning = !!(b.f & 4); c.engine = !c.wrecked; u.loud = !!(b.f & 1); c.hitT = Math.max(0, c.hitT - dt); c.step(dt); c.lamps(clock + u.n * 0.31, true, night);
        for (const i of [0, 1]) medic(u, i, a, b, k, dt); carried(u, b);
      }
    },
    drawMini(g, X, Y) { for (const u of guests) if (u.car) { g.beginPath(); g.arc(X(u.x), Y(u.z), 3.4, 0, 7); g.fillStyle = Math.floor(clock * 3 + u.n) % 2 ? '#d8322a' : '#fff'; g.strokeStyle = '#8c1a14'; g.lineWidth = 1.4; g.fill(); g.stroke(); } },
    dispose() { share.remove(kind); for (const u of [...guests]) drop(u); for (const m of idle.flat()) m.dispose(); A.guests = []; },
  };
}
