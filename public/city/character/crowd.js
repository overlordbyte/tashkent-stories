// People on the streets: they walk along the kerb, stop, get out of each other's way, run from cars and panic when somebody is hit.
//   const crowd = createCrowd({ THREE, GLTFLoader, clone: SkeletonUtils.clone, scene, city, base: './', count: 20 });
//   each frame, after the cars and the hero: crowd.step(dt, { center, camera, cars, hero });
// Everybody has their own walk; some stand and talk in pairs, phone, or wait. people.json/.bin hold those recordings (loaded after the first people).
// city.roadAt(x, z, y) -> { width, dist } | null decides where the pavement is. People come and go around `center`, out of sight when possible.
import { createCharacter } from './character.js';
import { drawPatterns } from './national.js';
import { PEOPLE, KIDS, farLods, who as info } from './roster.js';
import { createKids } from './kids.js';
import { WALKS, unpack } from './matching.js';
// crowd.people: the looks in today's street, different every time. crowd.looks: all ids in a fixed order, the same everywhere.
// Children are in crowd.kids (kids.js), nobody else sees or hurts them.
const mix = (sex) => PEOPLE.filter((p) => p.sex === sex && p.id !== 'person').map((p) => [Math.random(), p.id]).sort((a, b) => a[0] - b[0]).map((p) => p[1]);
const today = (n) => { const m = mix('m'), f = mix('f'); return Array.from({ length: n }, (_, i) => (i % 5 < 3 ? m : f).pop()).filter(Boolean); };
// What people do while they stand. Of two who talk: what the one who speaks does and what the other one does, in an ordinary, a merry and an angry talk.
// The gestures are whole recordings (acts.pack), played from their beginning to their end; the plainer ones of people.json go round.
const ACTS = {
  m: { alone: ['phone', 'text', 'wait', 'wait', 'scratch', 'stretch', 'shakeLeg', 'yawn1', 'cough2', 'look1', 'think1', 'nervous1', 'dust1'], bye: 'wave1',
    says: [['talk', 'talk2', 'talkOpen', 'talkRelaxed', 'pointRight', 'pointLeft', 'shrug1', 'think1'], ['talkExcited', 'talk2', 'talkOpen', 'laughLow', 'laughLoud', 'clap1'], ['quarrel1', 'quarrel2', 'angry1', 'deny2']],
    hears: [['listen', 'listen3', 'listen3', 'agree1', 'agree2', 'deny1', 'shrug1'], ['laughLow', 'laughLoud', 'listen3', 'agree1'], ['deny1', 'deny2', 'listen', 'angry1', 'shrug1']] },
  f: { alone: ['fPhone', 'fText', 'fWait', 'fWait', 'fLook', 'fHair', 'fLook2', 'fCough1', 'fThink1', 'fNervous1'], bye: 'fWave1',
    says: [['fTalk', 'fTalk2', 'fTalkOpen', 'fTalkRelaxed', 'fPointRight', 'fPointLeft', 'fShrug1', 'fThink1'], ['fTalkExcited', 'fTalk2', 'fTalkOpen', 'fLaughLoud', 'fCheer1'], ['fQuarrel1', 'fQuarrel2', 'fDeny2']],
    hears: [['fListen', 'fListen2', 'fListen2', 'fAgree1', 'fAgree2', 'fDeny1', 'fShrug1'], ['fLaughLoud', 'fListen2', 'fAgree1', 'fAgree2'], ['fDeny1', 'fDeny2', 'fListen', 'fShrug1']] } }, ROUND = /^f?(Phone|Text|Wait|phone|text|wait)$/;
/** The gestures, for people and for the hero while he waits; null when they cannot be had */
let gestures = null; export const loadActs = (base) => (gestures ||= fetch(base + 'acts.pack').then((r) => new Response(r.body.pipeThrough(new DecompressionStream('gzip'))).arrayBuffer()).then((b) => unpack(b).clips).catch((e) => { console.warn('gestures', e); return null; }));
// most people wear ordinary city clothes; some have a doppi, a few older men a chopon, some women an atlas dress (f1 has her own headscarf)
const outfit = (name) => { const r = Math.random(), p = info(name); if (p.hat) return []; if (p.sex === 'f') return ['f2', 'f3', 'f4'].includes(name) && r < 0.26 ? (r < 0.2 ? ['atlas'] : ['atlas', 'iroqi']) : r > 0.95 ? ['iroqi'] : []; if (name === 'm1' || name === 'm4') return r < 0.22 ? ['chopon', 'doppi'] : r < 0.6 ? ['doppi'] : []; return r < (p.age > 40 ? 0.4 : 0.2) ? ['doppi'] : []; };
const pick = (a) => a[Math.floor(Math.random() * a.length)];
const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), rnd = (a, b) => a + Math.random() * (b - a);

export function createCrowd({ THREE: T, GLTFLoader, clone, scene, city, base = './', count = 20, near = 26, far = 75, people = today(count > 10 ? 26 : 12), y = 0 }) {
  drawPatterns(T); const list = [], me = { list, count, people, looks: [...PEOPLE, ...KIDS].map((p) => p.id), onStruck: null, dispose, mind: null, who: null, onDrop: null, share: null }; let clock = 0, wait = 0, nextLook = 0, frame = 0; const fr = new T.Frustum(), M = new T.Matrix4(), S = new T.Sphere(new T.Vector3(), 1.2);
  let clips = null; const more = Promise.all([fetch(base + 'people.json').then((r) => r.json()), fetch(base + 'people.bin').then((r) => r.arrayBuffer())]).then(([j, b]) => (clips = [j.clips, b])).catch((e) => console.warn('crowd clips', e)); let acts = null; const signs = loadActs(base).then((a) => (acts = a)); const does = (p, l) => { const own = l.filter((n) => p.c.motion?.clips[n]); return own.length ? pick(own) : null; };
  // distance outside the road edge; null where no road is known
  const edge = (x, z) => { const r = city.roadAt?.(x, z, y); return r ? r.dist - r.width / 2 : null; };
  const free = (x, z, r = 0.5) => !city.collide?.(x, z, r, y + 0.9);
  const seen = (x, z) => { S.center.set(x, 1, z); return fr.intersectsSphere(S); };

  function place(center, first) { // a free spot on a pavement, unseen unless it is far away or the game has just begun
    for (let i = 0; i < 14; i++) { const a = rnd(0, 6.283), d = first ? rnd(7, far * 0.8) : rnd(near, far * 0.9), side = rnd(1.1, 2.8); let x = center.x + Math.sin(a) * d, z = center.z + Math.cos(a) * d, ok = false;
      for (let k = 0; k < 5; k++) { const e = edge(x, z); if (e === null) break; if (Math.abs(e - side) < 0.5) { ok = true; break; } const g = slope(x, z); if (!g) break; x += g[0] * (side - e); z += g[1] * (side - e); }
      if (!ok || !free(x, z) || Math.abs((city.heightAt?.(x, z, y) ?? 0) - y) > 0.4) continue; const D = Math.hypot(x - center.x, z - center.z); if (D > far || (!first && D < 45 && seen(x, z)) || list.some((p) => Math.hypot(p.c.position.x - x, p.c.position.z - z) < 1.5) || me.share?.room(x, z) === false) continue; return { x, z, side }; }
    return null; }
  function slope(x, z) { const h = 0.6, a = edge(x + h, z), b = edge(x - h, z), c = edge(x, z + h), d = edge(x, z - h); if (a === null || b === null || c === null || d === null) return null; const gx = a - b, gz = c - d, l = Math.hypot(gx, gz); return l < 0.15 ? null : [gx / l, gz / l]; }

  // who: { name, wear, height, pace } makes a particular person (minds/)
  function add(center, first, at = null, who = null) { const s = at || place(center, first); if (!s) return false; who ||= me.who?.() || null; const used = new Map(people.map((n) => [n, 0])); list.forEach((p) => { if (used.has(p.name)) used.set(p.name, used.get(p.name) + 1); }); const min = Math.min(...used.values()), least = people.filter((n) => used.get(n) === min), name = who?.name || pick(least), woman = name[0] === 'f';
    const sex = woman ? 'f' : 'm', w = pick(WALKS[sex]), c = createCharacter({ THREE: T, GLTFLoader, clone, scene, city, base, gait: woman ? 'f' : '', wear: who?.wear || outfit(name), walks: clips ? [w] : null, height: who?.height || (woman ? rnd(1.6, 1.72) : rnd(1.7, 1.86)), lods: farLods(name) });
    const p = { c, name, side: s.side, dir: Math.random() < 0.5 ? 1 : -1, pace: (clips ? w[2] : 1.35) / 1.4 * (who?.pace || rnd(0.93, 1.07)), sex, who, pair: null, talk: 0, guest: null, x: 0, z: 0, gait: 'walk', think: rnd(0, 0.3), stop: 0, flee: 0, fx: 0, fz: 0, stuck: 0, gone: 0, dt: 0, ok: false };
    if (clips) c.addClips(...clips); else more.then(() => clips && !p.dead && c.addClips(...clips)); signs.then((a) => a && !p.dead && c.addClips(a));
    c.object.visible = false; c.ready.then(() => { if (p.dead) return; c.revive(s.x, s.z, s.face ?? rnd(-3, 3)); c.object.visible = true; p.ok = true; }).catch((e) => { console.warn('crowd', e); drop(p); }); c.onStruck = (e) => { scare(c.position, 16); me.onStruck?.({ ...e, person: c }); }; list.push(p);
    for (const k of ['hurt', 'hit', 'knockDown']) { const f = c[k]; c[k] = (...a) => { if (p.guest && !p.shown && !me.share?.grab(p)) return; return f(...a); }; } // p.guest: another player's browser moves him (multiplayer/share.js); whoever hurts him takes him over
    if (at) { p.stop = 1e3; return p; }
    // sometimes a friend is standing there to talk to
    const pairs = list.filter((q) => q.pair).length; if (clips && list.length < me.count && pairs < me.count * 0.3 && Math.random() < 0.3) { const a = rnd(0, 6.283), d = rnd(0.95, 1.25), x = s.x + Math.sin(a) * d, z = s.z + Math.cos(a) * d; if (free(x, z) && edge(x, z) > 0.6 && Math.abs((city.heightAt?.(x, z, y) ?? 0) - y) < 0.4) { s.face = a; const q = add(center, first, { x, z, side: s.side, face: a + Math.PI }); if (q) { p.pair = q; q.pair = p; p.stop = 1e3; p.talk = q.talk = rnd(40, 160); p.speaks = true; const r = Math.random(); p.mood = q.mood = r < 0.1 ? 2 : r < 0.5 ? 1 : 0; } } }
    return true; }
  function part(p) { const q = p.pair; if (!q) return; for (const o of [p, q]) { o.pair = null; o.stop = Math.min(o.stop, rnd(0, 1.5)); o.c.act = null; o.c.lookAt = null; } }
  function drop(p) { if (p.dead) return; part(p); me.share?.removed(p); p.dead = true; me.onDrop?.(p); p.c.dispose(); const i = list.indexOf(p); if (i >= 0) list.splice(i, 1); }
  // everybody within r runs away from a place
  function scare(at, r, time = 5) { me.kids.scare(at, r * 1.3, time + 2); for (const p of list) { const dx = p.c.position.x - at.x, dz = p.c.position.z - at.z, d = Math.hypot(dx, dz); if (d > r || d < 0.3) continue; p.fx = dx / d; p.fz = dz / d; p.flee = rnd(0.6, 1) * time; p.gait = 'sprint'; p.stop = 0; part(p); } }
  const kids = createKids({ T, GLTFLoader, clone, scene, city, base, list, seen, free, edge, y, far, clips: more.then(() => clips) }); if (count < 10) { kids.count = 3; kids.games = 0; } me.kids = kids;
  me.scare = scare; me.drop = drop; me.part = part; me.free = free; me.edge = edge;
  /** Puts a particular person at { x, z, face }: he waits there until somebody (me.mind) tells him otherwise. */
  me.add = (at, who) => add(at, false, { side: 1.8, ...at }, who);

  function think(p, cars, hero) {
    if (me.mind?.(p, cars, hero)) return;
    const pos = p.c.position, h = p.c.heading;
    // a car that will pass within arm's reach in the next moment and a half
    for (const k of cars) { const v = k.velocity, sp = v.length(); if (sp < 3) continue; const dx = pos.x - k.position.x, dz = pos.z - k.position.z, along = (dx * v.x + dz * v.z) / sp; if (along < -1 || along > sp * 1.5 + 3) continue; const px = dx - v.x / sp * along, pz = dz - v.z / sp * along, miss = Math.hypot(px, pz); if (miss > 1.9) continue;
      const s = miss > 0.2 ? [px / miss, pz / miss] : [v.z / sp, -v.x / sp]; p.fx = s[0]; p.fz = s[1]; p.flee = 1.1; p.gait = 'sprint'; p.stop = 0; part(p); return; }
    if (p.flee > 0) { if (!free(pos.x + p.fx, pos.z + p.fz, 0.4)) [p.fx, p.fz] = [p.fz, -p.fx]; return; }
    if (p.pair) { const q = p.pair; if (!q.ok) return; if (!q.c.alive || q.c.mode !== 'move') return part(p); if (p.speaks && Math.random() < 0.035) { p.speaks = false; q.speaks = true; }
      const L = ACTS[p.sex][p.speaks ? 'says' : 'hears'][p.mood || 0], over = p.c.act && p.c.actLeft() < 0.3; if (!p.c.act || over || (!L.includes(p.c.act) && Math.random() < 0.5)) p.c.act = does(p, over ? L.filter((n) => n !== p.c.act) : L); // the next gesture follows when the last one is over
      p.c.lookAt = (p.look ||= new T.Vector3()).copy(q.c.position).setY(q.c.position.y + 1.6); p.face = Math.atan2(q.c.position.x - pos.x, q.c.position.z - pos.z); if (--p.talk < 0) { part(p); if ((p.mood || 0) < 2) for (const o of [p, q]) if (Math.random() < 0.6 && (o.c.act = does(o, [ACTS[o.sex].bye]))) { o.stop = o.c.actLeft() - 0.1; o.keep = false; } } return; }
    p.face = null; if (p.stop > 0) { p.c.lookAt = hero && !hero.car && hero.position.distanceTo(pos) < 4 && p.curious ? (p.look ||= new T.Vector3()).copy(hero.position).setY(hero.position.y + 1.55) : null; return; }
    if (p.c.act && !p.keep) p.c.act = null;
    if (Math.random() < 0.006) { p.stop = rnd(4, 14); p.curious = Math.random() < 0.6; const a = does(p, ACTS[p.sex].alone); if (a) { p.c.act = a; p.keep = /phone|text/i.test(a); if (!ROUND.test(a)) p.stop = p.c.actLeft() - 0.1; } return; }
    if (p.keep && Math.random() < 0.01) { p.keep = false; p.c.act = null; }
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
      if (c.alive) p.gone = 0; if (p.bed) { c.step(Math.min(dt, 0.1)); c.updateDetail(camera); continue; } /* on the stretcher, medics/ */
      if (!p.guest && !p.claimed && (d > far * 1.25 || (d > 30 && !seen(pos.x, pos.z) && (!c.alive || d > far)))) { drop(p); continue; } if (!p.guest && !p.claimed && !c.alive && (p.gone += dt) > 60 && !seen(pos.x, pos.z)) { drop(p); continue; }
      // far or hidden people move just as well, but are worked out less often
      p.dt += dt; const vis = seen(pos.x, pos.z), every = c.mode === 'ragdoll' || c.car ? 1 : !vis ? 6 : d > 45 ? 3 : d > 25 ? 2 : 1; if ((frame + list.indexOf(p)) % every) continue; const t = Math.min(p.dt, 0.1); p.dt = 0;
      if (p.guest) { me.share.follow(p, t, cars); c.updateDetail(camera); continue; }
      if ((p.think -= t) < 0) { p.think = rnd(0.18, 0.28); think(p, cars, hero); }
      p.stop = Math.max(0, p.stop - t); p.flee = Math.max(0, p.flee - t); const run = p.flee > 0, go = run || p.stop <= 0; c.cars = me.share ? me.share.cars(cars) : cars;
      if (hero && !hero.car && c.mode === 'move' && hero.mode === 'move') { const dx = pos.x - hero.position.x, dz = pos.z - hero.position.z, q = Math.hypot(dx, dz); if (q < 0.5 && q > 0.01) { pos.x += dx / q * (0.5 - q); pos.z += dz / q * (0.5 - q); } }
      c.step(t, { x: go ? (run ? p.fx : p.x * p.pace) : 0, z: go ? (run ? p.fz : p.z * p.pace) : 0, gait: run ? p.gait : 'walk', face: !go && p.face != null ? p.face : null }); if (run && c.act) { c.act = null; p.keep = false; } c.updateDetail(camera); const sh = d < 28; if (p.sh !== sh) { p.sh = sh; } c.object.visible = true; c.rig.holder.children.forEach((m) => { if (m.isSkinnedMesh) m.castShadow = sh; }); }
    kids.step(dt, { center, camera, cars, hero });
  };
  function dispose() { me.kids.dispose(); [...list].forEach(drop); }
  return me;
}
