// People on the streets: they walk along the kerb, stop, get out of each other's way, run from cars and panic when somebody is hit.
//   const crowd = createCrowd({ THREE, GLTFLoader, clone: SkeletonUtils.clone, scene, city, base: './', count: 20 });
//   each frame, after the cars and the hero: crowd.step(dt, { center, camera, cars, hero });
// city.roadAt(x, z, y) -> { width, dist } | null decides where the pavement is. People come and go around `center`, out of sight when possible.
import { createCharacter } from './character.js';
const PEOPLE = ['m1', 'f1', 'm3', 'f2', 'm4', 'f4', 'm2', 'f3'];
const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), rnd = (a, b) => a + Math.random() * (b - a);

export function createCrowd({ THREE: T, GLTFLoader, clone, scene, city, base = './', count = 20, near = 26, far = 75, people = PEOPLE, y = 0 }) {
  const list = [], me = { list, count, onStruck: null, dispose }; let clock = 0, wait = 0, nextLook = 0, frame = 0; const fr = new T.Frustum(), M = new T.Matrix4(), S = new T.Sphere(new T.Vector3(), 1.2);
  // distance outside the road edge; null where no road is known
  const edge = (x, z) => { const r = city.roadAt?.(x, z, y); return r ? r.dist - r.width / 2 : null; };
  const free = (x, z, r = 0.5) => !city.collide?.(x, z, r, y + 0.9);
  const seen = (x, z) => { S.center.set(x, 1, z); return fr.intersectsSphere(S); };

  function place(center, first) { // a free spot on a pavement, unseen unless it is far away or the game has just begun
    for (let i = 0; i < 14; i++) { const a = rnd(0, 6.283), d = first ? rnd(7, far * 0.8) : rnd(near, far * 0.9), side = rnd(1.1, 2.8); let x = center.x + Math.sin(a) * d, z = center.z + Math.cos(a) * d, ok = false;
      for (let k = 0; k < 5; k++) { const e = edge(x, z); if (e === null) break; if (Math.abs(e - side) < 0.5) { ok = true; break; } const g = slope(x, z); if (!g) break; x += g[0] * (side - e); z += g[1] * (side - e); }
      if (!ok || !free(x, z) || Math.abs((city.heightAt?.(x, z, y) ?? 0) - y) > 0.4) continue; const D = Math.hypot(x - center.x, z - center.z); if (D > far || (!first && D < 45 && seen(x, z)) || list.some((p) => Math.hypot(p.c.position.x - x, p.c.position.z - z) < 1.5)) continue; return { x, z, side }; }
    return null; }
  function slope(x, z) { const h = 0.6, a = edge(x + h, z), b = edge(x - h, z), c = edge(x, z + h), d = edge(x, z - h); if (a === null || b === null || c === null || d === null) return null; const gx = a - b, gz = c - d, l = Math.hypot(gx, gz); return l < 0.15 ? null : [gx / l, gz / l]; }

  function add(center, first) { const s = place(center, first); if (!s) return false; const used = new Map(people.map((n) => [n, 0])); list.forEach((p) => used.set(p.name, used.get(p.name) + 1)); const min = Math.min(...used.values()), name = people.find((n) => used.get(n) === min), woman = name[0] === 'f';
    const c = createCharacter({ THREE: T, GLTFLoader, clone, scene, city, base, gait: woman ? 'f' : '', height: woman ? rnd(1.6, 1.72) : rnd(1.7, 1.86), lods: [{ url: `people/${name}.lod1.glb`, distance: 0 }, { url: `people/${name}.lod2.glb`, distance: 16 }] });
    const p = { c, name, side: s.side, dir: Math.random() < 0.5 ? 1 : -1, pace: rnd(0.82, 1.08), x: 0, z: 0, gait: 'walk', think: rnd(0, 0.3), stop: 0, flee: 0, fx: 0, fz: 0, stuck: 0, gone: 0, dt: 0, ok: false };
    c.object.visible = false; c.ready.then(() => { if (p.dead) return; c.revive(s.x, s.z, rnd(-3, 3)); c.object.visible = true; p.ok = true; }).catch((e) => { console.warn('crowd', e); drop(p); }); c.onStruck = (e) => { scare(c.position, 16); me.onStruck?.({ ...e, person: c }); }; list.push(p); return true; }
  function drop(p) { p.dead = true; p.c.dispose(); const i = list.indexOf(p); if (i >= 0) list.splice(i, 1); }
  // everybody within r runs away from a place
  function scare(at, r, time = 5) { for (const p of list) { const dx = p.c.position.x - at.x, dz = p.c.position.z - at.z, d = Math.hypot(dx, dz); if (d > r || d < 0.3) continue; p.fx = dx / d; p.fz = dz / d; p.flee = rnd(0.6, 1) * time; p.gait = 'sprint'; p.stop = 0; } }
  me.scare = scare;

  function think(p, cars, hero) {
    const pos = p.c.position, h = p.c.heading;
    // a car that will pass within arm's reach in the next moment and a half
    for (const k of cars) { const v = k.velocity, sp = v.length(); if (sp < 3) continue; const dx = pos.x - k.position.x, dz = pos.z - k.position.z, along = (dx * v.x + dz * v.z) / sp; if (along < -1 || along > sp * 1.5 + 3) continue; const px = dx - v.x / sp * along, pz = dz - v.z / sp * along, miss = Math.hypot(px, pz); if (miss > 1.9) continue;
      const s = miss > 0.2 ? [px / miss, pz / miss] : [v.z / sp, -v.x / sp]; p.fx = s[0]; p.fz = s[1]; p.flee = 1.1; p.gait = 'sprint'; p.stop = 0; return; }
    if (p.flee > 0) { if (!free(pos.x + p.fx, pos.z + p.fz, 0.4)) [p.fx, p.fz] = [p.fz, -p.fx]; return; }
    if (p.stop > 0) return; if (Math.random() < 0.006) { p.stop = rnd(3, 9); return; }
    const e = edge(pos.x, pos.z), g = e === null ? null : slope(pos.x, pos.z); if (!g) { if (!p.x && !p.z) { p.x = Math.sin(h); p.z = Math.cos(h); } return; }
    const w = clamp((p.side - e) * 0.7, -1.2, 1.2); let x = -g[1] * p.dir + g[0] * w, z = g[0] * p.dir + g[1] * w;
    // step round whoever is in front, keeping to the right
    const others = hero && !hero.car ? [...list.map((q) => q.c), hero] : list.map((q) => q.c); for (const q of others) { if (q === p.c) continue; const dx = q.position.x - pos.x, dz = q.position.z - pos.z, d = Math.hypot(dx, dz); if (d > 1.9 || d < 0.01) continue; if ((dx * x + dz * z) / d > 0.4) { const k = (1.9 - d) * 0.9; x += -z * k; z += x * k; } }
    const l = Math.hypot(x, z) || 1; x /= l; z /= l; if (!free(pos.x + x * 0.8, pos.z + z * 0.8, 0.35)) { if (++p.stuck > 3) { p.dir = -p.dir; p.stuck = 0; } } else p.stuck = Math.max(0, p.stuck - 0.2); p.x = x; p.z = z; p.gait = 'walk';
  }
  me.step = (dt, { center, camera, cars = [], hero = null }) => {
    clock += dt; frame++; camera.updateMatrixWorld(); fr.setFromProjectionMatrix(M.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse));
    if ((wait -= dt) <= 0 && list.length < me.count) { const first = clock < 4; wait = add(center, first) ? (first ? 0.05 : 0.35) : 0.3; }
    for (const p of [...list]) { if (!p.ok) continue; const c = p.c, pos = c.position, d = Math.hypot(pos.x - center.x, pos.z - center.z);
      if (d > far * 1.25 || (d > 30 && !seen(pos.x, pos.z) && (!c.alive || d > far))) { drop(p); continue; } if (!c.alive && (p.gone += dt) > 60 && !seen(pos.x, pos.z)) { drop(p); continue; }
      // far or hidden people move just as well, but are worked out less often
      p.dt += dt; const vis = seen(pos.x, pos.z), every = c.mode === 'ragdoll' ? 1 : !vis ? 6 : d > 45 ? 3 : d > 25 ? 2 : 1; if ((frame + list.indexOf(p)) % every) continue; const t = Math.min(p.dt, 0.1); p.dt = 0;
      if ((p.think -= t) < 0) { p.think = rnd(0.18, 0.28); think(p, cars, hero); }
      p.stop = Math.max(0, p.stop - t); p.flee = Math.max(0, p.flee - t); const run = p.flee > 0, go = run || p.stop <= 0; c.cars = cars;
      if (hero && !hero.car && c.mode === 'move' && hero.mode === 'move') { const dx = pos.x - hero.position.x, dz = pos.z - hero.position.z, q = Math.hypot(dx, dz); if (q < 0.5 && q > 0.01) { pos.x += dx / q * (0.5 - q); pos.z += dz / q * (0.5 - q); } }
      c.step(t, { x: go ? (run ? p.fx : p.x * p.pace) : 0, z: go ? (run ? p.fz : p.z * p.pace) : 0, gait: run ? p.gait : 'walk' }); c.updateDetail(camera); const sh = d < 28; if (p.sh !== sh) { p.sh = sh; } c.object.visible = true; c.rig.holder.children.forEach((m) => { if (m.isSkinnedMesh) m.castShadow = sh; }); }
  };
  function dispose() { [...list].forEach(drop); }
  return me;
}
