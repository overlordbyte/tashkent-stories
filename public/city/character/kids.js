// Children in the street. They hold a parent's hand on the pavement, or play tag on the grass away from the road.
// Nothing can hurt or aim at them: they are made with child: true and are kept in crowd.kids, never in crowd.list,
// so weapons, traffic, police and minds do not meet them. They run from fast cars, shots and fights, and are never enemies.
import { createCharacter } from './character.js';
import { KIDS, farLods } from './roster.js';
const rnd = (a, b) => a + Math.random() * (b - a), clamp = (v, a, b) => Math.min(b, Math.max(a, v)), hyp = Math.hypot;

export function createKids({ T, GLTFLoader, clone, scene, city, base, list, seen, free, edge, y, far, clips }) {
  const kids = [], me = { list: kids, count: 5, games: 1 }, V = (x = 0, h = 0, z = 0) => new T.Vector3(x, h, z), M = new T.Matrix4(); let frame = 0, wait = 3, games = [];

  function make(look, x, z, face, more) {
    const k = KIDS.find((q) => q.id === look), c = createCharacter({ THREE: T, GLTFLoader, clone, scene, city, base, child: true, gait: k.sex === 'f' ? 'f' : '', height: k.height * rnd(0.97, 1.04), lods: farLods(look, 14), wear: [] });
    const p = { c, look, child: true, ok: false, dead: false, dt: 0, think: 0, fear: 0, fx: 0, fz: 0, x: 0, z: 0, gait: 'walk', face: null, ...more }; c.object.visible = false; kids.push(p);
    clips.then((e) => e && !p.dead && c.addClips(...e)); c.ready.then(() => { if (p.dead) return; c.revive(x, z, face); c.object.visible = true; p.ok = true; }).catch((e) => { console.warn('kids', e); drop(p); });
    if (p.parent) hold(p); return p; }
  function drop(p) { if (p.dead) return; p.dead = true; let i = kids.indexOf(p); if (i >= 0) kids.splice(i, 1); if (p.parent) { p.parent.kid = null; i = p.parent.c.layers.indexOf(p.layer); if (i >= 0) p.parent.c.layers.splice(i, 1); } if (p.game) { p.game.all = p.game.all.filter((q) => q !== p); if (!p.game.all.length) games = games.filter((g) => g !== p.game); } p.c.dispose(); }
  const pickLook = () => { const n = KIDS.map((k) => kids.filter((q) => q.look === k.id).length + Math.random() * 0.5); return KIDS[n.indexOf(Math.min(...n))].id; };

  // ---------- with a parent
  /** Gives somebody who is walking a child. */
  me.give = (p) => { if (p.kid || p.pair || !p.ok || !p.c.alive || p.c.mode !== 'move') return null; const h = p.c.heading, s = away(p), o = p.c.position, x = o.x + Math.cos(h) * 0.5 * s, z = o.z - Math.sin(h) * 0.5 * s; if (!free(x, z, 0.3)) return null; return (p.kid = make(pickLook(), x, z, h, { parent: p, side: s, grip: 0 })); };
  // the child walks on the side away from the road: +1 is the parent's left
  function away(p) { const h = p.c.heading, o = p.c.position, a = edge(o.x + Math.cos(h) * 0.7, o.z - Math.sin(h) * 0.7), b = edge(o.x - Math.cos(h) * 0.7, o.z + Math.sin(h) * 0.7); return a === null || b === null || a >= b ? 1 : -1; }
  // both hands meet in the middle, low enough for a hanging arm
  function hold(p) { const reach = (c, s, w) => { const r = c.rig, I = r.idx, l = c.object.children[0], at = p.meet.clone(), side = s === 'L' ? 1 : -1; c.object.updateMatrix(); l.updateMatrix(); at.applyMatrix4(M.multiplyMatrices(c.object.matrix, l.matrix).invert()); r.reach(I['upperArm' + s], I['foreArm' + s], I['hand' + s], at, V(side * 0.4, -0.3, -0.8).applyQuaternion(r.D[I.spine2]), w); r.fk(); };
    p.meet = V(); p.layer = () => { if (p.grip > 0.01 && p.ok) reach(p.parent.c, p.side > 0 ? 'L' : 'R', p.grip); }; p.parent.c.layers.push(p.layer); p.c.layers.push(() => { if (p.grip > 0.01) reach(p.c, p.side > 0 ? 'R' : 'L', p.grip); }); }
  function follow(p, dt) { const q = p.parent, a = q.c, o = a.position, h = a.heading, k = p.c.position; if (Math.random() < dt * 0.5) { const s = away(q); if (s !== p.side && a.speed > 0.4 && p.grip < 0.05) p.side = s; }
    const gap = 0.46, tx = o.x + Math.cos(h) * gap * p.side + Math.sin(h) * 0.06, tz = o.z - Math.sin(h) * gap * p.side + Math.cos(h) * 0.06, dx = tx - k.x, dz = tz - k.z, d = hyp(dx, dz), v = a.speed;
    const near = d < 0.3 && a.mode === 'move' && !a.act; p.grip += ((near ? 1 : 0) - p.grip) * (1 - Math.exp(-dt * (near ? 4 : 9)));
    p.meet.set((o.x + k.x) / 2, Math.min(o.y, k.y) + 0.78, (o.z + k.z) / 2);
    p.gait = d > 1.1 || v > 1.9 ? 'run' : 'walk'; p.face = v < 0.25 && d < 0.35 ? h : null; const want = clamp(v + (d > 0.12 ? d * 1.6 : 0), 0, 4.2) / (p.gait === 'run' ? 3.1 : 1.4), sx = Math.sin(h) * v + dx * 2.2, sz = Math.cos(h) * v + dz * 2.2, l = hyp(sx, sz);
    if (l < 0.18) { p.x = p.z = 0; } else { const w = Math.min(1, want); p.x = sx / l * w; p.z = sz / l * w; } }

  // ---------- tag on the grass
  function lawn(center) { for (let i = 0; i < 10; i++) { const a = rnd(0, 6.283), d = rnd(16, far * 0.75), x = center.x + Math.sin(a) * d, z = center.z + Math.cos(a) * d; let ok = true; for (let j = 0; j < 9 && ok; j++) { const u = x + (j ? Math.sin(j * 0.785) * 5 : 0), w = z + (j ? Math.cos(j * 0.785) * 5 : 0), e = edge(u, w); ok = (e === null || e > 5) && city.green(u, w) && free(u, w, 0.5) && Math.abs((city.heightAt?.(u, w, y) ?? 0) - y) < 0.4; } if (ok && (d > 45 || !seen(x, z))) return { x, z }; } return null; }
  /** Three children who chase each other round { x, z }. */
  me.play = (at, n = 3) => { const g = { x: at.x, z: at.z, all: [], it: null, rest: 1 }; games.push(g); for (let i = 0; i < n; i++) { const a = i / n * 6.283; g.all.push(make(KIDS[(i + (at.first || 0)) % KIDS.length].id, at.x + Math.sin(a) * 2.2, at.z + Math.cos(a) * 2.2, a + 3.14, { game: g, tempo: rnd(0.7, 0.86), turn: Math.random() < 0.5 ? 1 : -1 })); } g.it = g.all[0]; return g; };
  function tag(p, dt) { const g = p.game, o = p.c.position; p.face = null; if (!g.all.includes(g.it)) g.it = g.all[0]; const it = g.it, io = it.c.position; let x = 0, z = 0, k = 1; p.gait = 'run';
    if (it === p) { if ((g.rest -= dt) > 0) { p.x = p.z = 0; return; } let best = null, d = 1e9; for (const q of g.all) if (q !== p && q.ok) { const e = hyp(q.c.position.x - o.x, q.c.position.z - o.z) + (q === g.last ? 2.5 : 0); if (e < d) { d = e; best = q; } } if (!best) { p.x = p.z = 0; return; }
      const b = best.c.position, dx = b.x - o.x, dz = b.z - o.z, l = hyp(dx, dz) || 1; if (l < 0.75) { g.last = p; g.it = best; g.rest = rnd(1.1, 1.9); best.touched = 0.5; return; } x = dx / l; z = dz / l; k = 1; }
    else { const dx = o.x - io.x, dz = o.z - io.z, d = hyp(dx, dz) || 1, cx = g.x - o.x, cz = g.z - o.z, r = hyp(cx, cz) || 1; if (d > 4.6 || g.rest > 0.5) { // safe for now: slow down, turn round and look
        if (r > 3.4) { x = cx / r; z = cz / r; k = 0.7; p.gait = 'walk'; } else { p.x = p.z = 0; p.face = Math.atan2(-dx, -dz); return; } }
      else { const w = clamp((r - 2.4) / 2.2, 0, 1.6); x = dx / d + cx / r * w + dz / d * 0.45 * p.turn; z = dz / d + cz / r * w - dx / d * 0.45 * p.turn; if (Math.random() < dt * 0.4) p.turn = -p.turn; k = p.tempo * (d < 2 ? 1 : 0.85); } }
    const l = hyp(x, z) || 1; x /= l; z /= l; if (!free(o.x + x * 0.8, o.z + z * 0.8, 0.35)) { [x, z] = [z * p.turn, -x * p.turn]; } p.x = x * k; p.z = z * k; }

  // ---------- danger
  /** Everybody within r runs from { x, z }. */
  me.scare = (at, r, time = 6) => { for (const p of kids) { if (!p.ok) continue; const o = p.c.position, dx = o.x - at.x, dz = o.z - at.z, d = hyp(dx, dz) || 1; if (d < r) { p.fx = dx / d; p.fz = dz / d; p.fear = time * rnd(0.8, 1.1); } } };
  function look(p, cars) { const o = p.c.position;
    for (const k of cars) { const v = k.velocity, s = v?.length?.() || 0; if (s < 4) continue; const dx = o.x - k.position.x, dz = o.z - k.position.z, a = (dx * v.x + dz * v.z) / s; if (a < -2 || a > s * 2.4 + 4) continue; const px = dx - v.x / s * a, pz = dz - v.z / s * a, m = hyp(px, pz); if (m > 2.6) continue; const e = m > 0.2 ? [px / m, pz / m] : [v.z / s, -v.x / s]; [p.fx, p.fz] = e; p.fear = Math.max(p.fear, 1.4); return; }
    const q = p.parent; if (q && !p.lost && (q.dead || !q.c.alive || q.c.mode === 'ragdoll' || q.brawl)) { p.lost = true; const u = q.c.position; const d = hyp(o.x - u.x, o.z - u.z) || 1; p.fx = (o.x - u.x) / d; p.fz = (o.z - u.z) / d; p.fear = 12; } }
  function run(p) { const o = p.c.position; p.face = null; p.gait = 'sprint'; if (!free(o.x + p.fx, o.z + p.fz, 0.4)) [p.fx, p.fz] = [p.fz, -p.fx]; const e = edge(o.x + p.fx * 1.5, o.z + p.fz * 1.5), n = edge(o.x, o.z); if (e !== null && e < 0.7 && n !== null && e < n) [p.fx, p.fz] = [p.fz, -p.fx]; /* never into the road */ p.x = p.fx; p.z = p.fz; }

  me.step = (dt, { center, camera, cars = [], hero = null }) => { frame++;
    if ((wait -= dt) <= 0) { wait = 1.5; if (kids.length < me.count) { // now and then somebody comes with a child; somewhere on the grass others are playing
        const p = list.filter((q) => q.ok && !q.kid && !q.guest && !q.pair && q.stop <= 0 && !q.flee && !(q.who?.person?.age > 58) && !q.noKid && q.c.speed > 0.5).find((q) => { const o = q.c.position, d = hyp(o.x - center.x, o.z - center.z); return d > 40 || (d > 6 && !seen(o.x, o.z)); }); if (p && kids.filter((q) => q.parent).length < 3) { if (Math.random() < 0.5) me.give(p); else p.noKid = true; }
        if (city.green && games.length < me.games && kids.length + 3 <= me.count + 1) { const s = lawn(center); if (s) me.play({ ...s, first: Math.floor(Math.random() * 4) }); } } }
    for (const p of [...kids]) { if (p.dead || !p.ok) continue; const c = p.c, o = c.position, d = hyp(o.x - center.x, o.z - center.z), vis = seen(o.x, o.z); if (me.count <= 0 || d > far * 1.3 || (!vis && d > 25 && (p.lost || p.parent?.dead))) { drop(p); continue; }
      p.dt += dt; const pf = p.parent && !p.lost && d < 25, every = pf ? 1 : !vis ? 6 : d > 45 ? 3 : d > 25 ? 2 : 1; if ((frame + kids.indexOf(p)) % every) continue; const t = Math.min(p.dt, 0.1); p.dt = 0; c.cars = cars;
      if ((p.think -= t) < 0) { p.think = 0.15; look(p, cars); if (p.fear > 0) run(p); }
      if (p.fear > 0) { p.fear -= t; if (p.grip) p.grip = Math.max(0, p.grip - t * 6); if (p.fear <= 0 && p.game) { p.game.x = o.x; p.game.z = o.z; if (!city.green?.(o.x, o.z)) p.lost = true; } } else if (p.lost) { p.x = p.fx * 0.9; p.z = p.fz * 0.9; p.gait = 'walk'; if (p.think > 0.14) run(p), p.gait = 'walk'; } else if (p.parent) follow(p, t); else tag(p, t);
      if (hero && !hero.car) { const dx = o.x - hero.position.x, dz = o.z - hero.position.z, q = hyp(dx, dz); if (q < 0.45 && q > 0.01) { o.x += dx / q * (0.45 - q); o.z += dz / q * (0.45 - q); } }
      c.step(t, { x: p.x, z: p.z, gait: p.gait, face: p.face }); c.updateDetail(camera); const sh = d < 28; c.rig.holder.children.forEach((m) => { if (m.isSkinnedMesh) m.castShadow = sh; }); } };
  me.drop = drop; me.dispose = () => [...kids].forEach(drop);
  return me;
}
