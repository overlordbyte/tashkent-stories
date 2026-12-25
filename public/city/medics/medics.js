// The ambulance of the 103, as in GTA: whoever lies dead or badly hurt in a street gets help. A van with siren and lamps comes from out of sight,
// a feldsher and a doctor get out, kneel down and work on the person. Those who can be helped stand up again, the others are taken away on a stretcher.
// A plugin (plugins.json: "medics/medics.js", after police and minds). Other modules reach it as game.medics: enabled, van, busy, call(c).
// The player is never fetched: they come back at the xontaxta (character/respawn.js). Children cannot be hurt, so they never need help.
// The Windows version does the same in windows/crates/game/src/medics/: change the numbers in both.
import { CREW, dressMedic, makeCase, makeStretcher } from './uniform.js';
import { createCare, lay, REACH } from './care.js';
import { createLamps } from './lamps.js';

const NEAR = 85, CALL = 2.5, WEAK = 34, ALONE = 100; // m from the player; s until somebody has rung; below this health nobody gets up alone, and for how long
const TEND = 6.5, PRESS = 10, SAVED = 0.55, ROUND = 38; // s with the hurt and with those whose heart stopped; how many of those come round; m around the van
const BACK = 0.72, clamp = (v, a, b) => Math.min(b, Math.max(a, v)), wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a)), gap = (a, b) => Math.hypot(a.x - b.x, a.z - b.z), url = (u) => new URL(u, document.baseURI).href, get = (u) => import(/* webpackIgnore: true */ /* turbopackIgnore: true */ url(u));
const ahead = (h, d, p = { x: 0, z: 0 }) => ({ x: p.x + Math.sin(h) * d, z: p.z + Math.cos(h) * d }), left = (h, d, p) => ahead(h + Math.PI / 2, d, p), to = (a, b) => Math.atan2(b.x - a.x, b.z - a.z);
export const credits = [{ title: 'Tez yordam mashinasi, tibbiy forma, jomadon va zambil', source: '', author: 'Tashkent Stories', license: 'MIT', licenseUrl: '' }];

export async function create({ THREE: T, GLTFLoader, clone, game, base }) {
  const [{ createCar }, { createCharacter }, { createDriver, bendSpeed }, { createSiren }, { walker }, { farLods }] = await Promise.all(['car/car.js', 'character/character.js', 'police/driver.js', 'police/siren.js', 'police/walker.js', 'character/roster.js'].map((f) => get(game.base + f)));
  const { scene, city, camera, cars } = game, lamps = createLamps(T, camera), siren = createSiren(1, { low: 500, wide: 640, slow: 4.4, quick: 1.1 }), down = new Map(), strays = [], own = new Set(), fr = new T.Frustum(), M = new T.Matrix4(), ball = new T.Sphere(new T.Vector3(), 3.5), V = new T.Vector3();
  let u = null, crew = null, van = null, making = false, dead = false, clock = 0, wait = 0, nav = null, enabled = true, trafficOf = null, hintT = 0, night = 0; const stretcher = makeStretcher(T); stretcher.visible = false; scene.add(stretcher);
  const onScreen = (p) => { ball.center.set(p.x, 1, p.z); return fr.intersectsSphere(ball); }, clear = (a, b) => { const n = Math.ceil(gap(a, b) / 3); for (let i = 1; i < n; i++) if (city.collide(a.x + (b.x - a.x) * i / n, a.z + (b.z - a.z) * i / n, 0.2, Math.max(1, (a.y || 0) + 1))) return false; return true; }, shown = (p) => onScreen(p) && gap(p, camera.position) < 260 && clear(p, camera.position);

  // ---------- the van and its crew: made when they are needed for the first time, used again afterwards
  async function build() {
    making = true; try {
      if (!van) { const n = scene.children.length, c = createCar({ THREE: T, scene, city, GLTFLoader, carBase: game.base + 'car/', model: 'tezyordam', camera, effects: game.car?.effects || null }); c.extra = scene.children.slice(n).filter((o) => o !== c.object); show(c, false); await c.ready; if (dead) return c.dispose(); lamps.fit(c); c.ambulance = true; show(c, false); van = c; }
      if (!crew) crew = await Promise.all(CREW.map(hire)); if (dead) { crew.forEach((c) => c.dispose()); }
    } catch (e) { console.warn('medics', e); wait = 20; } making = false; }
  async function hire(who, i) {
    const c = createCharacter({ THREE: T, GLTFLoader, clone, scene, city, base: game.base + 'character/', gait: who.sex === 'f' ? 'f' : '', height: who.sex === 'f' ? 1.7 : 1.8, wear: [], lods: farLods(who.from) }); c.object.visible = false; c.medic = true; await c.ready;
    const suit = await dressMedic(T, c, who), care = createCare(T, c, { bag: i ? makeCase(T) : null }), off = c.dispose; walker(c, city); c.care = care; c.cars = cars; let n = 0; c.dress = () => { if (n++ % 30 === 0) suit.again(); }; c.dispose = () => { care.dispose(); off(); }; return c; }
  function show(c, on) { c.object.visible = on; for (const o of c.extra || []) o.visible = on; const i = cars.indexOf(c); if (on && i < 0) cars.push(c); if (!on && i >= 0) cars.splice(i, 1); }

  /** A place in a street out of sight from which the van can drive to p, with the way there: one try in each picture, the shortest of twelve */
  let tries = 0, best = null;
  function start(p) {
    const q = ahead(Math.random() * 6.283, 95 + Math.random() * 75, p), r = city.loaded(q.x, q.z) && city.nearestRoad(q.x, q.z, 2); tries++;
    if (r && r.dist < 60) { const at = { x: r.x, z: r.z, heading: r.heading }; if (gap(at, p) > 76 && !cars.some((c) => gap(c.position, at) < 10) && !city.collide(at.x, at.z, 1.4, 0.8) && Math.abs(city.heightAt(at.x, at.z, 3)) < 0.5 && !shown(at)) {
      let way = null; try { way = nav.route(at, p); } catch (e) { console.warn('medics route', e); } if (way && way.length > 20) { halt(way, p); if (way.halt < Math.min(600, best?.way.halt ?? 1e9)) best = { at, way }; } } }
    if (tries < 12) return null; tries = 0; const b = best; best = null; if (!b) wait = 0.7; return b; }
  function send(p) {
    const s = start(p); if (!s || gap(s.way.at(s.way.halt), p) > 45) return; van.repair?.(); van.reset(s.at.x, s.at.z, s.at.heading); van.launch(12); show(van, true); van.locked = false; van.taken = false; van.driver = crew[0]; van.lights?.(night > 0);
    crew.forEach((c, i) => { c.health = 100; c.dress(); c.seated(van, i ? 0 : null); c.care.task = null; c.care.case = false; });
    u = { job: 'come', pilot: createDriver(van, { city }), way: s.way, wayT: 6, age: 0, held: 0, lost: 0, step: 'home', t: 0, crew: [...crew], who: null, at: { ...p }, axis: 0, side: 1, save: false, fear: 0, from: null }; me.runs++; }
  function pack() { // out of sight: everything back into the box
    if (!u) return; if (u.who) free(u.who); if (u.bed) u.bed.off(); for (const c of u.crew) if (c) { c.object.visible = false; c.car = null; if (!crew) c.dispose(); } show(van, false); van.driver = null; stretcher.visible = false; u = null; wait = 4; }
  const free = (q) => { q.claim(false); const d = down.get(q.c); if (d) d.keep = false; };

  // ---------- who needs help
  function patients() { const out = []; for (const p of game.crowd?.list || []) if (p.ok && !p.guest && !p.c.car) out.push(p.aid ||= { c: p.c, claim: (on) => { p.claimed = on; }, away: () => { p.bed = false; p.taken = true; game.crowd.drop(p); }, gid: () => p.gid, take: () => { p.bed = true; } });
    for (const q of game.police?.units || []) { const c = q.man; if (c && !c.alive && c.object.visible) out.push(c.aid ||= { c, claim: (on) => { c.claimed = on; }, away: () => { c.object.visible = false; c.claimed = false; c.goneT = 99; }, take: () => {} }); } return out; }
  function watch(dt) {
    wait -= dt; let call = null; const here = new Set(), p0 = game.player.position; for (const q of patients()) { const c = q.c; if (c.alive && c.mode !== 'ragdoll') { c.waits = false; continue; } here.add(c); const d = down.get(c) || { t: 0, q }; d.t += dt; down.set(c, d); if (c.position.y < -3) continue;
      if (c.alive) { c.waits = enabled && d.t < ALONE && (c.waits || c.health < WEAK); if (!c.waits) continue; } const g = gap(c.position, p0); if (c.mode === 'ragdoll' && d.t > CALL && g < NEAR && (c.ragdoll?.still ?? 1) > 0.4 && (!call || g < call.g)) call = { g, p: chest(c) }; }
    for (const c of down.keys()) if (!here.has(c)) down.delete(c);
    for (const [c, d] of down) { const keep = !!u && (d.q === u.who || gap(c.position, u.at) < 50); if (keep !== !!d.keep) d.q.claim(d.keep = keep); } // nobody is taken off the street while help is on the way
    if (!call || u || !enabled || wait > 0 || game.touch && game.player.speed > 25) return; if (!van || !crew) { if (!making) build(); return; } if (own.has(van)) { van = null; return; } if (nav) send(call.p); }
  const joint = (c, b) => { const r = c.rig; return V.clone().copy(r.P[r.idx[b]]).applyAxisAngle(V.set(0, 1, 0), c.heading).add(c.position); }, chest = (c) => { const p = joint(c, 'spine2'); return { x: p.x, y: c.position.y, z: p.z }; };

  // ---------- on the way
  /** Where along the way to stop: where it first comes close to p, even across the street, rather than going round to the right side */
  function halt(way, p) { let best = null, bd = 32; for (let s = 0; s <= way.length; s += 4) { const g = gap(way.at(s), p); if (g < bd) { bd = g; best = s; } else if (best !== null && g > bd + 8) break; } way.halt = best ?? way.length; return way; }
  const crowd = (p) => { const out = []; for (const c of cars) if (c !== van && gap(c.position, p) < 60) out.push(c); const add = (c, w) => { if (gap(c.position, p) < 40) out.push({ position: c.position, velocity: still, size: { width: w, length: w }, person: true }); }; if (game.hero && !(game.hero.car && game.hero.mode !== 'toCar')) add(game.hero, 0.9); for (const q of game.crowd?.list || []) if (!q.c.car && q.ok) add(q.c, q.c.alive && q.c.mode === 'move' ? 0.9 : 1.9); return out; }, still = new T.Vector3();
  function drive(dt) {
    const p = van.position, v = van.speed, h = van.heading, d = gap(p, u.at); u.age += dt; u.held = Math.abs(v) < 0.7 ? u.held + dt : 0; let aim = ahead(h, 9, p), want = 0;
    if ((u.wayT -= u.job === 'leave' || !u.way ? dt : 0) < 0) { u.wayT = 5; const goal = u.job === 'come' ? u.at : ahead(h + (Math.random() - 0.5) * 1.4, 320, p); try { const r = nav.route({ x: p.x, z: p.z, heading: h }, goal); if (r && r.length > 6) u.way = u.job === 'come' ? halt(r, u.at) : r; } catch (e) { console.warn('medics route', e); } }
    let rest = 99; if (u.way) { const l = u.way.locate(p.x, p.z), m = u.way.at(l.s); rest = u.job === 'come' ? u.way.halt - l.s : l.left; if (l.off > 25) { u.wayT -= dt * 2; if (u.job === 'come') { u.wayT = -1; u.way = null; } } else if (u.job === 'leave' && l.left < 40) { u.way = null; u.wayT = Math.min(u.wayT, 0.1); }
      if (u.way) { const s = Math.abs(v); aim = u.way.at(l.s + 5 + s * 0.55, m.oneway ? m.width * 0.22 : m.width * 0.25); want = Math.min(bendSpeed(u.way, l.s, s, 7), u.job === 'come' ? 19 : 12.5); } }
    if (u.job === 'come') {
      const r = Math.max(0, Math.min(rest, d - 8.5)); want = Math.min(want, Math.sqrt(r * 4.4)); if (r < 0.6) want = 0; // stops a few metres before the person
      if (Math.abs(v) < 0.5 && (r < 1.6 || d < 13 || (u.held > 5 && d < 45))) { u.job = 'work'; u.step = 'home'; u.t = 0; } else if ((u.age > 70 && !shown(p)) || u.age > 110 || gap(u.at, game.player.position) > 260 || van.wrecked) return pack();
    } else { const g = gap(p, game.player.position); u.lost = ((g > 75 || u.age > 45) && !shown(p)) || g > 300 ? u.lost + dt : 0; if (u.lost > 0.6) return pack(); }
    u.pilot.step(dt, aim, want, crowd(p)); }

  // ---------- what the two do once the van stands
  const blocked = (p, y) => !!city.collide(p.x, p.z, 0.3, y + 0.9) || cars.some((c) => { const x = p.x - c.position.x, z = p.z - c.position.z, s = Math.sin(c.heading), k = Math.cos(c.heading); return Math.abs(x * k - z * s) < c.size.width / 2 + 0.25 && Math.abs(x * s + z * k - (c.centre || 0)) < c.size.length / 2 + 0.25; });
  const doorOf = (side) => { const z = van.seat.z, x = side * (van.size.width / 2 + 0.55), s = Math.sin(van.heading), k = Math.cos(van.heading); return { x: van.position.x + k * x + s * z, z: van.position.z - s * x + k * z }; };
  function work(dt) {
    van.step(dt, { throttle: 0, brake: 0, steer: 0, handbrake: 1 }); u.t += dt; u.fear = Math.max(0, u.fear - dt); const moved = new Set();
    u.crew.forEach((c, i) => { if (c && !c.alive) { strays.push({ c, t: 60 }); u.crew[i] = null; crew = null; } }); if (!u.crew.some(Boolean)) { if (u.who) free(u.who); keep(van); stretcher.visible = false; u = null; wait = 25; return; }
    const D = u.crew[0] || u.crew[1], N = u.crew[1] || u.crew[0], helper = D !== N, ready = new Map(); // at the wheel, and the doctor
    for (const c of u.crew) if (c) { const home = u.step === 'home' && u.t > 0.5 && !u.fear, wheel = c === D; ready.set(c, false); c.lookAt = null;
      if (c.mode === 'seat' && !home) c.exit(); else if (c.mode === 'ride' && !home) c.leave(); else if (c.mode === 'move' && u.fear) { c.care.task = null; moved.add(c); if (gap(c.position, u.from) < 45) c.follow(dt, ahead(to(u.from, c.position), 12, c.position), 'sprint', 1); else c.step(dt, {}); } // under cover first
      else if (c.mode === 'move' && home) { c.care.task = null; const door = doorOf(wheel ? 1 : -1); if (gap(c.position, door) < 1.3) { if (wheel ? c.canEnter(van) : c.nearestSeat(van) >= 0) wheel ? c.enter(van) : c.ride(van, 0); c.care.case = false; } else { c.follow(dt, door, gap(c.position, door) > 9 ? 'run' : 'walk', 0.4); moved.add(c); } if (u.t > 40) c.seated(van, wheel ? null : 0); }
      else if (c.mode === 'toCar' && u.t > 42) c.seated(van, wheel ? null : 0); else if (c.mode === 'move') ready.set(c, true); }
    if (!u.fear && !van.hold) act(dt, D, N, helper, ready, moved); if (!u) return; if (u.fear) { if (/walk|treat|fetch|roll/.test(u.step)) u.step = 'walk'; u.t = 0; }
    for (const c of u.crew) if (c && !moved.has(c)) c.step(dt, {}); }
  const sat = () => u.crew.every((c) => !c || c.mode === 'seat' || c.mode === 'ride'), next = (s) => { u.step = s; u.t = 0; u.near = 1e9; u.idle = 0; };
  function act(dt, D, N, helper, ready, moved) {
    if (!u.who || !down.has(u.who.c)) { if (u.who) free(u.who); u.who = null; stretcher.visible = false; const first = u.step === 'home' && u.t < 0.5; let best = null, bd = first ? 48 : ROUND;
      for (const [c, { q }] of down) { const g = gap(c.position, van.position); if (g < bd && c.mode === 'ragdoll' && (!c.alive || c.waits) && (c.ragdoll?.still ?? 1) > 0.3) { bd = g; best = q; } }
      if (best && (first || u.step !== 'home' || !sat())) { best.claim(true); u.who = best; u.save = Math.random() < SAVED; next('walk'); } else if (u.step !== 'home') next('home'); if (u.step === 'home' && u.t > 1 && sat()) { u.job = 'leave'; u.way = null; u.wayT = -1; u.age = 1; u.lost = 0; } if (!u.who) return; }
    const c = u.who.c, alive = c.alive; if (!u.bed) { u.at = chest(c); u.axis = to(joint(c, 'head'), joint(c, 'hips')); } if (alive && !c.waits) { free(u.who); u.who = null; return next('walk'); } // got up by themselves
    const A = u.axis, y = u.at.y, beside = (side, along, far) => ahead(A, along, left(A, side * far, u.at)); if (u.step === 'walk' && u.t <= dt) { const s = (van.position.x - u.at.x) * Math.cos(A) - (van.position.z - u.at.z) * Math.sin(A) > 0 ? 1 : -1; u.side = !blocked(beside(s, 0, 0.62), y) || blocked(beside(-s, 0, 0.62), y) ? s : -s; }
    // where they stand with the stretcher at the van: behind it, or at one of its rear corners when a car is in the way there
    const rear = (van.centre || 0) - van.size.length / 2, w = van.size.width / 2, load = [[0, rear - REACH - 1.02], [w, rear - REACH - 0.6], [-w, rear - REACH - 0.6], [w + 0.8, rear - 0.2], [-w - 0.8, rear - 0.2]].map(([x, z]) => left(van.heading, x, ahead(van.heading, z, van.position))).find((p) => !blocked(p, van.position.y)) || ahead(van.heading, rear - 1.02, van.position);
    const stalled = (goal) => { const g = gap(D.position, goal); if (g < u.near - 0.25) { u.near = g; u.idle = 0; } else u.idle += dt; return u.idle > 6; }; // no nearer for a while: something stands in the way
    const beds = [-1, 1].map((k) => ahead(A, 0.38, left(A, k * u.side * BACK, u.at))), good = (b) => !blocked(b, y) && !blocked(ahead(A, -REACH, b), y), bed = good(beds[0]) || !good(beds[1]) ? beds[0] : beds[1], stand = ahead(A, -REACH, bed);
    const go = (m, goal, gait, stop, face, task = null, bag = false) => { if (!ready.get(m)) return false; moved.add(m); const d = m.follow(dt, goal, gait, stop, face), near = d < stop + 0.12; m.care.case = bag; m.care.task = near || task === 'push' ? task : null; return near && Math.abs(wrap(face - m.heading)) < 0.35; };
    const one = beside(u.side, 0, 0.62), two = beside(-u.side, 0.22, 0.66), kneel = alive ? 'tend' : 'press', nurse = (task) => go(N, one, 'walk', 0.14, to(one, u.at), task, true);
    if (u.step === 'walk') { const gait = gap(u.at, van.position) > 6 ? 'run' : 'walk', there = go(N, one, gait, 0.14, to(one, u.at), kneel, true); if (helper) go(D, two, gait, 0.14, to(two, u.at), 'tend'); if (there || u.t > 24) next('treat'); }
    else if (u.step === 'treat') { const done = u.t > (alive ? TEND : PRESS) + 1, stay = !(done && (alive || u.save)); nurse(stay ? kneel : null); if (!alive && !u.save && helper && u.t > 3) return next('fetch'); if (helper) go(D, two, 'walk', 0.14, to(two, u.at), stay ? 'tend' : null); if (!done) return;
      if (alive || u.save) { c.comeRound(62); down.delete(c); free(u.who); u.who = null; me.helped++; next('walk'); } else next('fetch'); }
    else if (u.step === 'fetch') { if (helper) nurse('press'); if (go(D, load, 'run', 0.25, van.heading) || u.t > 16) next('roll'); }
    else if (u.step === 'roll') { if (helper) nurse('press'); if (u.t < 0.6) return void go(D, load, 'walk', 0.4, van.heading, 'push'); if (go(D, stand, 'walk', 0.16, A, 'push') || u.t > 26 || stalled(stand)) next('lift'); }
    else if (u.step === 'lift' || u.step === 'back') { const lift = u.step === 'lift'; if (helper) lift ? nurse('tend') : go(N, doorOf(-1), 'walk', 0.5, van.heading, null, true); let done = go(D, lift ? stand : load, 'walk', 0.3, lift ? A : van.heading, 'push'); done = lift ? u.t > 1.7 : done || u.t > 30 || stalled(load);
      const m = ahead(D.heading, REACH, D.position); if (!u.bed) { u.bed = lay(T, c); u.who.take(); } u.bed.place(m.x, D.position.y, m.z, D.heading); if (!done) return; if (lift) return next('back');
      down.delete(c); u.bed.off(); u.bed = null; u.who.claim(false); u.who.away(); u.who = null; D.care.task = null; me.taken++; next('walk'); } }

  // ---------- without a van they run away; a van somebody has taken belongs to them
  function stray(q, dt) { const c = q.c, p = game.player.position; q.t += dt; c.care.task = null; c.dress(); c.updateDetail(camera); if ((gap(c.position, p) > 55 || q.t > 40) && !shown(c.position)) { c.dispose(); return false; } if (c.mode === 'ride' && !c.leave()) c.step(dt, {}); else if (c.mode === 'move' && c.alive && q.t < 9) c.follow(dt, ahead(to(p, c.position), 12, c.position), 'sprint', 1); else c.step(dt, {}); return true; }
  const keep = (c) => { own.add(c); c.driver = null; };
  function stolen() { const c = van; keep(c); if (u.who) free(u.who); if (u.bed) { u.bed.off(); u.bed = null; } for (const m of u.crew) if (m) strays.push({ c: m, t: 0 }); stretcher.visible = false; u = null; van = crew = null; wait = 25; c.siren103 = true; hintT = 6; game.police?.crime?.(1, 1, 'Tez yordam mashinasini oʻgʻirladingiz'); }
  function quit() { keep(van); for (const c of u.crew) if (c) strays.push({ c, t: c.alive ? 0 : 60 }); if (u.who) free(u.who); stretcher.visible = false; u = null; van = crew = null; wait = 25; } // shot at in the moving van: whoever is left runs away
  const mine = () => (game.driving && game.car?.model === 'tezyordam' && !game.car.wrecked ? game.car : null), key = (e) => { if (e.code !== 'KeyH' || e.repeat || game.menu?.open || /INPUT|TEXTAREA|SELECT/.test(e.target?.tagName)) return; const c = mine(); if (c) c.siren103 = !c.siren103; }; window.addEventListener('keydown', key);

  function listen() { // drivers brake for the crew too; whoever shoots at them scares them
    const t = game.traffic?.traffic; if (t && t !== trafficOf && t.step) { trafficOf = t; const go = t.step; t.step = (dt, o) => go.call(t, dt, { ...o, people: [...(o.people || []), ...(u?.job === 'work' ? u.crew.filter((c) => c && c.mode === 'move') : []), ...strays.map((q) => q.c), ...me.guests.flatMap((g) => g.men.filter((c) => c?.object.visible && c.mode === 'move'))] }); } }
  function hurt() { for (const c of u.crew) if (c && c.health < (c.was ?? 100)) { u.fear = 9; u.from = { ...ahead(0, 0, game.player.position) }; } for (const c of u.crew) if (c) c.was = c.health; }
  // weapons hit the crew like anybody in the street
  const targets = new Set();
  function aimable() { const w = game.combat; if (!w?.add) return; const now = new Set([...(u?.crew || []), ...strays.map((q) => q.c)].filter((c) => c?.object.visible)); for (const c of now) if (!targets.has(c)) { targets.add(c); w.add(c); } for (const c of targets) if (!now.has(c)) { targets.delete(c); w.remove?.(c); } }
  function step(dt) {
    clock += dt; if (!game.started || !game.car) return; if (game.below) { if (u) pack(); for (const k of own) k.lamps?.(0, false); return siren.step(dt, null, [], camera, true); } listen(); camera.updateMatrixWorld(); fr.setFromProjectionMatrix(M.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse)); nav ??= game.missions?.nav || game.police?.debug?.nav || null; night = game.time === 'day' ? 0 : game.time === 'evening' ? 0.5 : 1;
    watch(dt); if (u) { // the hero at the door: the van waits, and is theirs once they sit in it
      const h = game.hero, near = h?.car === van; if (near && h.mode === 'seat') stolen(); else { van.hold = near; hurt(); const seen = gap(van.position, camera.position) < 140; for (const c of u.crew) if (c) { c.dress(); c.updateDetail(camera); c.object.visible = seen || c.mode === 'move'; }
        if (u.job !== 'work' && u.crew.some((c) => c && !c.alive)) quit(); else if (near && u.job !== 'work') { van.step(dt, { throttle: 0, brake: 1, steer: 0, handbrake: 1 }); for (const c of u.crew) c?.step(dt, {}); } else if (u.job === 'work') work(dt); else { drive(dt); if (u) for (const c of u.crew) c?.step(dt, {}); } } }
    if (u) { const D = u.crew[0] || u.crew[1], on = D.care.rolls && D.mode === 'move'; stretcher.visible = on; if (on) { const m = ahead(D.heading, REACH, D.position); stretcher.position.set(m.x, D.position.y, m.z); stretcher.rotation.y = D.heading; } van.lamps(clock, true, night); }
    for (let i = strays.length - 1; i >= 0; i--) if (!stray(strays[i], dt)) strays.splice(i, 1);
    aimable();
    const c = mine(); if (c) { lamps.fit(c); own.add(c); game.keys.horn = 0; if (hintT > 0 && (hintT -= dt) <= 0 && !game.touch) game.say('H: sirena va chiroqlar', 5); } const loud = [];
    for (const k of own) { const on = k === c && k.siren103; k.lamps?.(clock, on, night); if (on) loud.push(k); else if (k.ambulance && !k.taken && k !== game.car) k.step(dt, { throttle: 0, brake: 0, steer: 0, handbrake: 1 }); if (k !== game.car && game.hero?.car !== k && (!cars.includes(k) || k.ambulance && gap(k.position, game.player.position) > 260 && !onScreen(k.position))) { own.delete(k); if (k.ambulance) game.shed(k); } }
    me.loud = u?.job === 'come' && gap(van.position, u.at) > 14; if (me.loud) loud.push(van); for (const g of me.guests) if (g.loud && g.car) loud.push(g.car); loud.sort((a, b) => gap(a.position, camera.position) - gap(b.position, camera.position)); siren.step(dt, game.audio || game.car.audio?.ctx, loud.map((k) => ({ position: k.position, velocity: k.velocity, siren: true })), camera, game.quiet); }

  // units, hire, lamps, seats, makeStretcher and guests are for multiplayer/medics.js, which shows this ambulance to others and theirs to me
  const me = { step, guests: [], loud: false, lamps, hire: (i) => hire(CREW[i], i), makeStretcher: () => makeStretcher(T), get units() { return u ? [u] : []; }, get seats() { return van?.seats || [[-0.45, 0.97, 0.86]]; }, runs: 0, helped: 0, taken: 0, get enabled() { return enabled; }, set enabled(v) { enabled = !!v; }, get van() { return u ? van : null; }, get busy() { return !!u; }, get unit() { return u; }, get crew() { return u?.crew || []; }, stretcher, down,
    drawMini(g, X, Y) { if (!u) return; const p = van.position; g.beginPath(); g.arc(X(p.x), Y(p.z), 3.4, 0, 7); g.fillStyle = Math.floor(clock * 3) % 2 ? '#d8322a' : '#ffffff'; g.strokeStyle = '#8c1a14'; g.lineWidth = 1.4; g.fill(); g.stroke(); },
    dispose() { dead = true; for (const c of targets) game.combat?.remove?.(c); window.removeEventListener('keydown', key); siren.dispose(); for (const q of strays) q.c.dispose(); crew?.forEach((c) => c.dispose()); van?.dispose(); lamps.dispose(); stretcher.free(); scene.remove(stretcher); } };
  game.medics = me; return me;
}
