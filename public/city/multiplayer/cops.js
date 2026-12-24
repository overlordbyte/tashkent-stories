// Police for everybody: each browser drives the units that chase its own player; the others see the same cars, lights, sirens and officers.
// Nobody takes units over: when their player leaves, they go too. Friends in one car share the driver's stars.
import { touch, takeBlow } from './contact.js';
const lerp = (a, b, t) => a + (b - a) * t, clamp = (v, a, b) => Math.min(b, Math.max(a, v)), S = 32000;
const F = { siren: 1, lights: 2, wrecked: 4, blocked: 8, brake: 16, burning: 32, patrol: 64 };

export function createCops({ THREE, game, ghosts, online, share, me }) {
  const P = game.police, guests = [], told = new Set(), idle = []; let n = 0, clock = 0, hiring = 0; const qa = new THREE.Quaternion(), qb = new THREE.Quaternion(), v3 = new THREE.Vector3(), M = new THREE.Matrix4(), fr = new THREE.Frustum(), ball = new THREE.Sphere(new THREE.Vector3(), 3);
  const flags = (u) => (u.car.siren ? F.siren : 0) | (P.stars > 0 && u.job !== 'leave' && u.job !== 'patrol' ? F.lights : 0) | (u.car.wrecked ? F.wrecked : 0) | (u.car.blocked ? F.blocked : 0) | (u.car.physics?.brake > 0.05 ? F.brake : 0) | (u.car.burning ? F.burning : 0) | (u.job === 'patrol' ? F.patrol : 0);
  const kind = share.add({
    id: 4, size: 38, see: 330, list: () => [...P.units, ...guests], at: (u) => (u.guest ? u : u.car.position), mark: (u) => (u.guest ? 0 : flags(u) * 128 + Math.round(u.car.health) + (u.man ? u.man.position.x * 37 + u.man.position.z * 91 + (u.man.write || 0) : 0)), byId: (g) => guests.find((u) => u.gid === g), // my own units never change hands
    write(d, a, u, ox, oz) {
      const c = u.car, p = c.position, q = c.object.quaternion, v = c.velocity, i16 = (o, x) => d.setInt16(a + o, clamp(Math.round(x), -32767, 32767)), m = u.man && u.man.object.visible && !/seat|toCar|enter|exit/.test(u.man.mode) ? u.man : null;
      d.setUint8(a, flags(u)); d.setUint8(a + 1, clamp(c.health, 0, 100)); i16(2, (p.x - ox) * 50); i16(4, (p.z - oz) * 50); i16(6, p.y * 100); [q.x, q.y, q.z, q.w].forEach((k, i) => i16(8 + i * 2, k * S)); [v.x, v.y, v.z].forEach((k, i) => i16(16 + i * 2, k * 200)); d.setInt8(a + 22, clamp((c.steer || 0) * 100, -100, 100));
      d.setUint8(a + 23, !m ? 0 : !m.alive ? 3 : m.mode === 'ragdoll' ? 2 : 1); if (m) { i16(24, (m.position.x - p.x) * 100); i16(26, (m.position.z - p.z) * 100); i16(28, (m.position.y - p.y) * 100); i16(30, Math.atan2(Math.sin(m.heading), Math.cos(m.heading)) * 10000); d.setUint8(a + 32, clamp(m.speed * 25, 0, 255)); d.setUint8(a + 33, m.write === null || m.write === undefined ? 255 : Math.round(m.write * 250)); d.setUint32(a + 34, clamp(parseInt(String(m.sum || '0').replace(/\D/g, ''), 10) || 0, 0, 4e9)); }
    },
    read(d, a, ox, oz) { const i = (o) => d.getInt16(a + o), x = ox + i(2) / 50, z = oz + i(4) / 50, y = i(6) / 100, m = d.getUint8(a + 23), w = d.getUint8(a + 33); return { f: d.getUint8(a), health: d.getUint8(a + 1), x, y, z, q: [i(8) / S, i(10) / S, i(12) / S, i(14) / S], v: [i(16) / 200, i(18) / 200, i(20) / 200], steer: d.getInt8(a + 22) / 100, m: m ? { s: m, x: x + i(24) / 100, z: z + i(26) / 100, y: y + i(28) / 100, h: i(30) / 10000, v: d.getUint8(a + 32) / 25, w: w === 255 ? null : w / 250, sum: d.getUint32(a + 34) } : null }; },
    make(s) { if (guests.length > 11) return null; const u = { n: ++n, x: s.x, z: s.z, man: null, car: null, s }; guests.push(u); return u; }, news(u, s) { u.s = s; }, ready: () => false, claim: (u) => drop(u), lost() {}, remove: drop, // their player is gone: so are they
  });
  // what others did to my units
  const off = online.listen({ message(from, d) {
    if (d?.g !== 'cop') return; if (d.k === 'crime') { const h = ghosts.list.get(from); if (h?.ride?.[0] === me() && Number.isFinite(d.p)) P.crime(clamp(d.p, 0, 1), clamp(d.l | 0, 1, 3), typeof d.t === 'string' ? 'Yoʻlovchingiz: ' + d.t.slice(0, 80) : ''); return; }
    const u = P.units.find((q) => q.gid === d.id); if (!u || u.car.wrecked) return;
    if (d.k === 'ram' && d.b && d.b.impulse >= 0 && d.b.impulse < 4e5 && Array.isArray(d.b.dir) && Array.isArray(d.b.at)) takeBlow(u.car, ghosts.list.get(from)?.car, d.b);
    else if (d.k === 'shot' && Array.isArray(d.at) && d.at.length === 3 && d.at.every(Number.isFinite)) { u.car.object.updateMatrixWorld(); u.car.shot?.({ point: u.car.object.localToWorld(new THREE.Vector3(...d.at)), joules: clamp(+d.j || 0, 0, 4000) }); }
  } });
  function drop(u) { const i = guests.indexOf(u); if (i >= 0) guests.splice(i, 1); u.car?.unfit?.(); u.car?.dispose(); u.car = null; free(u); }
  const free = (u) => { if (u.man) { u.man.object.visible = false; u.man.write = null; idle.push(u.man); u.man = null; } };
  function build(u) {
    const c = (u.car = ghosts.makeCar('ppx' + u.n, 'cobalt', '#ppx')); c.police = true; c.siren = false; c.object.name = 'politsiya'; P.fleet.fit(c);
    c.struck = (e) => { if (!e.position || !u.guest) return; c.object.updateMatrixWorld(); online.send([u.guest], { g: 'cop', k: 'shot', id: u.gid, at: c.object.worldToLocal(e.position.clone()).toArray().map((k) => Math.round(k * 100) / 100), j: game.combat?.WEAPONS?.[e.weapon]?.joules || 500 }); P.crime(0.4, 2, 'Politsiyaga oʻq uzdingiz'); };
  }
  function officer(u, a, b, k, dt) {
    const s = b.m; if (!s) return free(u); if (!u.man) { if (idle.length) u.man = idle.pop(); else { if (hiring + idle.length < 3 && !hiring) { hiring++; P.hire().then((m) => { m.object.visible = false; idle.push(m); }).catch((e) => console.warn('guest officer', e)).finally(() => { hiring--; }); } return; } u.man.revive(s.x, s.z, s.h); u.man.position.y = s.y; u.man.object.visible = true; }
    const m = u.man, q = a.m || s, x = lerp(q.x, s.x, k), z = lerp(q.z, s.z, k), ex = x - m.position.x, ez = z - m.position.z; m.write = s.w; m.sum = s.sum.toLocaleString('ru-RU').replace(/\s/g, ' ');
    if (s.s === 3 && m.alive) m.hurt(1000, 'torso'); else if (s.s === 2 && m.mode === 'move') m.knockDown(v3.set(Math.sin(s.h) * 2, 0.5, Math.cos(s.h) * 2)); else if (s.s === 1 && !m.alive) m.revive(x, z, s.h);
    if (Math.hypot(ex, ez) > 3 && m.mode === 'move') { m.position.x = x; m.position.z = z; } const vx = Math.sin(s.h) * s.v + ex * 1.6, vz = Math.cos(s.h) * s.v + ez * 1.6, v = Math.hypot(vx, vz), go = m.mode === 'move' && v > 0.3 ? Math.min(1, v / 6) / v : 0;
    m.step(dt, { x: vx * go, z: vz * go, gait: 'sprint' }); if (m.mode === 'move') { const t = Math.min(1, dt * 6); m.position.x += ex * t; m.position.z += ez * t; if (!go) m.heading += Math.atan2(Math.sin(s.h - m.heading), Math.cos(s.h - m.heading)) * t; } m.dress(); m.updateDetail(game.camera);
  }
  // ---------- one car, one set of stars
  const mine = () => { const r = game.hero?.riding, id = r?.car?.playerId; return typeof id === 'number' ? id : null; }, starsOf = (id) => online.players.get(id)?.tag?.po | 0;
  P.passOn = (p, l, t) => { const id = mine(); if (id === null || game.hero.mode !== 'ride') return false; online.send([id], { g: 'cop', k: 'crime', p, l, t }); return true; };
  P.driver = () => { const id = mine(); return id === null ? 0 : clamp(starsOf(id), 0, 5); };
  P.covered = () => { const p = game.player.position, my = me(); return mine() !== null || guests.some((u) => u.s.f & F.patrol && u.guest < my && Math.hypot(u.x - p.x, u.z - p.z) < 260); };
  P.foreign = () => guests; // patrols of other players: seen here, but not to be stolen
  let marked = 0;

  return {
    guests,
    step(dt) {
      clock += dt; if (P.stars !== marked) { marked = P.stars; online.mark('po', marked || undefined); }
      const here = new Set(P.units); for (const u of told) if (!here.has(u)) { told.delete(u); share.removed(kind, u, true); u.gid = 0; } for (const u of here) told.add(u);
      const cam = game.camera; if (guests.length) fr.setFromProjectionMatrix(M.multiplyMatrices(cam.projectionMatrix, cam.matrixWorldInverse)); const night = game.time === 'day' ? 0 : game.time === 'evening' ? 0.5 : 1, car = game.car;
      for (const u of guests) {
        const g = share.sample(u); if (!g) continue; const [a, b, k, on] = g; if (!u.car) build(u); const c = u.car, o = c.object, f = b.f;
        qa.set(...a.q); qb.set(...b.q); o.quaternion.copy(qa.slerp(qb, k)).normalize(); c.velocity.set(lerp(a.v[0], b.v[0], k), lerp(a.v[1], b.v[1], k), lerp(a.v[2], b.v[2], k)); o.position.set(lerp(a.x, b.x, k) + c.velocity.x * on, lerp(a.y, b.y, k), lerp(a.z, b.z, k) + c.velocity.z * on); o.updateMatrixWorld();
        u.x = o.position.x; u.z = o.position.z; v3.set(0, 0, 1).applyQuaternion(o.quaternion); c.heading = Math.atan2(v3.x, v3.z); c.speed = c.velocity.dot(v3); c.steer = lerp(a.steer, b.steer, k); c.health = b.health; c.wrecked = !!(f & F.wrecked); c.burning = !!(f & F.burning); c.braking = !!(f & F.brake); c.siren = !!(f & F.siren); c.blocked = !!(f & F.blocked); c.engine = !c.wrecked;
        c.hitT = Math.max(0, c.hitT - dt); c.step(dt); ball.center.copy(o.position); if (fr.intersectsSphere(ball)) c.beacon(clock + u.n * 0.31, !!(f & F.lights), night); officer(u, a, b, k, dt);
        if (car.physics && !car.away && game.hero?.alive) { const w = touch(car, c, dt, false); if (w && u.guest) { online.send([u.guest], { g: 'cop', k: 'ram', id: u.gid, b: w }); if (game.driving && w.speed > 3) P.crime(0.34, 1, 'Politsiya mashinasiga urildingiz'); } }
      }
    },
    drawMini(g, X, Y) { for (const u of guests) if (u.car && u.s.f & F.lights) { g.beginPath(); g.arc(X(u.x), Y(u.z), 3.4, 0, 7); g.fillStyle = Math.floor(clock * 3 + u.n) % 2 ? '#d8322a' : '#1f55e0'; g.strokeStyle = '#fff'; g.lineWidth = 1.4; g.fill(); g.stroke(); } },
    dispose() { off(); share.remove(kind); for (const u of [...guests]) drop(u); for (const m of idle) m.dispose(); P.passOn = P.driver = P.covered = P.foreign = null; },
  };
}
