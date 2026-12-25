// The bank that can be robbed, again and again: a front with columns in the city, and behind its door a real hall with people and a vault, far below the street.
// Plugin of game.js, right after metro/ (which darkens the sky below the ground), the same as windows/crates/game/src/bank/. spot.js: where things are, course.js: how it goes, build.js: what is seen, words.js: what is said.
//   game.bank: { inside, bag (bundles that were carried out and do not count yet), leave() }
// Kept: only until when the bank is shut, in missions.extras.shut.bank. Whatever happens inside, the player comes out on the street: dying, arrest, a match, a journey (onReset).
import { BANK, PAD, SIZE, COLUMNS, DEEP, HIGH, DOOR, VAULT, CLERKS, GUARDS, GUESTS, ENTRY, WAY, point, local, reach } from './spot.js';
import { MOST, CLOSED, fresh, step as course, task, pay, slow, verdict } from './course.js';
import { CLERK, GUARD, ALARM, LETTERS, MUFFLED } from './words.js';
import { createBuild } from './build.js';
import { createSound } from './sound.js';
import { createActor } from '../missions/actors.js';
import { freshExtras } from '../extras/save.js';
import { pins, minis } from '../feats/marks.js';

const som = (n) => String(Math.round(n)).replace(/\B(?=(\d{3})+$)/g, ' ') + ' soʻm', clamp = (v, a, b) => Math.min(b, Math.max(a, v)), wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a)), rnd = (a, b) => a + Math.random() * (b - a), pick = (l) => l[Math.floor(Math.random() * l.length)], flat = (a, b) => Math.hypot(a.x - b.x, a.z - b.z);
const SEEN = 600, CALL = 45, DARK = 0.45, mmss = (t) => `${Math.floor(t / 60)}:${String(Math.floor(t % 60)).padStart(2, '0')}`;
export const credits = [{ title: 'Yostiq bank: bino, zal va seyf', source: '', author: 'Tashkent Stories', license: 'MIT', licenseUrl: '' }];

export async function create({ THREE: T, GLTFLoader, clone, game, base }) {
  const { scene, city, root, camera: cam } = game, here = new URL(base, document.baseURI).href, chars = new URL('../character/', here).href, load = (f) => import(/* webpackIgnore: true */ /* turbopackIgnore: true */ chars + f), [{ createCharacter }, { loadActs }] = await Promise.all([load('character.js'), load('crowd.js')]), build = await createBuild({ THREE: T, here }), sound = createSound(game);
  const css = document.createElement('link'); css.rel = 'stylesheet'; css.href = new URL('bank.css', here).href; document.head.append(css); let none = null, gone = false;
  const M = () => game.missions, X = () => M()?.extras || (none ??= freshExtras()), shut = () => Math.max(0, (X().shut?.[BANK.key] || 0) - (X().clock || 0) - played); let played = 0;

  // ---------- the front in the street
  city.addModel({ x: BANK.x, z: BANK.z, rot: (BANK.heading * 180) / Math.PI, clear: 9, wide: SIZE[0], state: 1, solid: [...COLUMNS[0].map((x) => [x, COLUMNS[1], COLUMNS[2]]), ...Array.from({ length: 27 }, (_, i) => [-6.1 + (i * 12.2) / 26, -0.4, 0.4])] });
  const put = (o, y) => { o.position.set(BANK.x, y, BANK.z); o.rotation.y = BANK.heading; o.updateMatrixWorld(true); return o; }, front = put(build.part('front'), -500); scene.add(front); front.traverse((q) => { q.matrixAutoUpdate = false; }); let stands = false;
  const ring = new T.Mesh(new T.CylinderGeometry(0.95, 0.95, 0.35, 36, 1, true), new T.MeshBasicMaterial({ color: '#ffc65c', transparent: true, opacity: 0.35, side: T.DoubleSide, depthWrite: false, fog: false })); { const p = point(0, PAD); ring.position.set(p.x, -500, p.z); } scene.add(ring);
  const marks = [{ x: BANK.x, z: BANK.z, label: BANK.name, colour: '#1f7a63', icon: 'bank' }];

  // ---------- the hall far below, and what moves in it
  const hall = put(new T.Group(), DEEP), rooms = build.part('hall'), door = build.part('door'), drill = build.part('drill'), stack = build.stack, lie = new T.Matrix4(), NONE = new T.Matrix4().makeScale(0, 0, 0); hall.add(rooms, door, drill, stack); door.position.set(8, 0, -19); drill.position.set(7, 0, -19); drill.visible = false; hall.userData.metro = true; scene.add(hall);
  const lay = () => { build.data.bundles.forEach(([x, y, z], i) => stack.setMatrixAt(i, s?.taken.includes(i) ? NONE : lie.makeRotationY(z < -27.4 ? 0 : Math.PI / 2).setPosition(x, y, z))); stack.instanceMatrix.needsUpdate = true; };
  setTimeout(() => { if (!inside && !fade) hall.visible = false; }, 20000); // its shaders are made with the others, before play
  // walls: boxes [side, side, ahead, ahead, height] of the file, and the round door while it is shut
  const boxes = build.data.boxes.map((b) => [b[0], b[1], b[2], b[3], b[4] || 99]), SHUT = [6, 8, -19.6, -18.7, 99], OPEN = [7.9, 8.5, -19, -16.9, 99], S = Math.sin(BANK.heading), C = Math.cos(BANK.heading), deep = (y) => y !== undefined && y < DEEP + 30 && y > DEEP - 30;
  const walls = () => (wide > 0.5 ? [...boxes, OPEN] : [...boxes, SHUT]); let wide = 0, now = [...boxes, SHUT];
  const within = (x, z) => { const [a, b] = local(x, z); return a > -11.5 && a < 14.5 && b > -29.5 && b < 1.5; };
  { // the city is asked by everybody for floors and walls: down here the hall answers
    const { heightAt, collide, inside: under, wayOut } = city, room0 = city.roomFor, keep0 = city.keepIn;
    city.heightAt = (x, z, y) => (deep(y) && within(x, z) ? DEEP : heightAt.call(city, x, z, y));
    city.collide = (x, z, r, y = 0) => {
      if (!deep(y) || !within(x, z)) return collide.call(city, x, z, r, y); const h = y - DEEP; let [a, b] = local(x, z), hit = null;
      for (let k = 0; k < 2; k++) for (const w of now) { if (h > w[4]) continue; const u = clamp(a, w[0], w[1]), v = clamp(b, w[2], w[3]), d = Math.hypot(a - u, b - v); if (d >= r) continue; if (d > 1e-6) { hit = [(a - u) / d, (b - v) / d]; a = u + hit[0] * r; b = v + hit[1] * r; } else { const o = [a - w[0], w[1] - a, b - w[2], w[3] - b], i = o.indexOf(Math.min(...o)); hit = [[-1, 0], [1, 0], [0, -1], [0, 1]][i]; if (i === 0) a = w[0] - r; else if (i === 1) a = w[1] + r; else if (i === 2) b = w[2] - r; else b = w[3] + r; } }
      if (!hit) return null; const p = point(a, b); return { x: p.x, z: p.z, nx: hit[0] * C + hit[1] * S, nz: -hit[0] * S + hit[1] * C };
    };
    const free = (x, y, z) => { const h = y - DEEP, [a, b] = local(x, z); if (h < 0.15 || h > (b < -15 ? 3.0 : HIGH - 0.25)) return false; for (const w of now) if (h < w[4] + 0.1 && a > w[0] - 0.22 && a < w[1] + 0.22 && b > w[2] - 0.22 && b < w[3] + 0.22) return false; return true; };
    city.roomFor = (x, y, z) => (inside ? free(x, y, z) : room0?.(x, y, z));
    city.keepIn = (c, p) => { if (!inside) return keep0?.(c, p); const y = p.y + 1.46, ok = (u) => free(p.x + (c.x - p.x) * u, y + (c.y - y) * u, p.z + (c.z - p.z) * u); if (ok(1) || !ok(0)) return; let a = 0, b = 1; for (let i = 1; i <= 12; i++) if (!ok(i / 12)) { a = (i - 1) / 12; b = i / 12; break; } for (let i = 0; i < 7; i++) { const m = (a + b) / 2; if (ok(m)) a = m; else b = m; } c.set(p.x + (c.x - p.x) * a, y + (c.y - y) * a, p.z + (c.z - p.z) * a); };
    // people get up and appear down here too: there is no house above them that they have to leave
    city.inside = (x, z) => (setting ? false : under.call(city, x, z)); city.wayOut = (x, z) => (setting ? [x, z] : wayOut.call(city, x, z));
  } let setting = false, combat0 = null;
  const pin = (c, side, ahead, look = c.heading) => { const p = point(side, ahead); setting = true; c.revive(p.x, p.z, look); setting = false; c.position.set(p.x, DEEP, p.z); c.vy = 0; c.grounded = true; };

  // ---------- who is there
  const crew = [], cops = []; let hired = false, acts = null, copsOf = 0;
  function hire() { if (hired) return; hired = true; loadActs(chars).then((a) => { acts = a; if (a) for (const q of crew) q.a.c.addClips(a); }); CLERKS.forEach((q, i) => enlist('clerk', q, i)); GUARDS.forEach((q, i) => enlist('guard', q, i)); GUESTS.forEach((q, i) => enlist('guest', q, i)); }
  function enlist(what, [look, side, ahead, turn], i) {
    const p = point(side, ahead), a = createActor({ THREE: T, GLTFLoader, clone, scene, city, createCharacter, base: chars, look, x: p.x, z: p.z, heading: BANK.heading + turn }), q = { what, a, i, side, ahead, turn: BANK.heading + turn, up: 0, hands: 0, wait: rnd(2, 9), ready: false, woman: look[0] === 'f', gun: null };
    a.c.gesture = (hand, V, head) => { if (q.up < 0.01) return; const w = q.up * q.up * (3 - 2 * q.up); for (const [s_, k] of [['L', 1], ['R', -1]]) hand(s_, V(k * 0.3, 0.14, 0.12).add(head), w, V(k, -0.5, -0.3)); }; if (acts) a.c.addClips(acts); crew.push(q);
  }
  const drop = (q) => { game.combat?.remove?.(q.a ? q.a.c : q.c); if (q.a) q.a.dispose(); else q.c.dispose(); };
  function dismiss() { for (const q of crew.splice(0)) drop(q); for (const q of cops.splice(0)) drop(q); hired = false; copsOf++; }
  const everybody = () => [...crew.filter((q) => q.ready).map((q) => q.a.c), ...cops.filter((q) => q.ready).map((q) => q.c)];
  /** Officers of the police: made while the alarm rings, so that they are there when they come in */
  function call() { const mine = copsOf; for (let i = cops.length; i < 2; i++) { const q = { i, c: null, ready: false, here: false, gun: null, wait: 1, grab: 0, down: 0 }; cops.push(q); game.police?.hire?.().then((c) => { if (mine !== copsOf || gone) return c.dispose(); q.c = c; c.object.visible = false; q.ready = true; }).catch((e) => console.warn('bank officer', e)); } }

  // ---------- how far it is
  let s = null, inside = false, fade = null, bag = 0, bagT = 0, cool = 0, held = false, sayT = 0, talk = 0, armedT = 0, loud = false, told = false, paces = null, heard = null, siege = null, shown = '', night = -1, near = false; const v1 = new T.Vector3(), v2 = new T.Vector3(), aimAt = new T.Vector3();
  const hero = () => game.hero, says = (who, t, sec = 4.5) => { sayT = sec; M()?.say?.(who, t, sec); }, started = () => !!s && s.phase !== 'calm';
  const why = () => (M()?.active || M()?.canTravel?.() === false ? 'Missiya vaqtida bank ishlamaydi' : game.phone?.job ? 'Avval taksi ishini tugating' : game.modes?.match ? 'Oʻyin vaqtida bank yopiq' : game.police?.stars > 0 || game.police?.locked ? 'Eshik ichidan qulflandi: ortingizda politsiya' : bag ? 'Xaltangiz toʻla. Bir kunda ikki marta emas!' : shut() > 0 ? `Bank yopiq: pul sanalyapti. Yana ${Math.ceil(shut() / 60)} daqiqa` : null);
  const standing = () => { const h = hero(); return !!h?.alive && h.mode === 'move' && !h.car && game.started && !game.below && h.position.y > -1; };
  /** The picture goes dark, f does its work, and it comes back; ready() says that all is there */
  const go = (f, ready = null) => { fade = { t: 0, f, ready, done: false }; dark.classList.add('on'); for (const k in game.keys) game.keys[k] = 0; held = false; sound.play('door'); offer(false); };
  const book = (f, quiet = false) => { const m = M(); if (!m?.setExtras) return; const x = JSON.parse(JSON.stringify(m.extras || freshExtras())); f(x); m.setExtras(x, 0, quiet); };

  function enter() { if (fade || inside || !standing()) return; const no = why(); if (no) { game.say(no, 3.5); return sound.play('no'); } hire(); go(arrive, () => crew.every((q) => q.a.ok)); }
  function arrive() {
    const h = hero(); inside = true; s = fresh(); wide = 0; now = walls(); hall.visible = true; door.rotation.y = 0; drill.visible = false; lay(); talk = Math.floor(Math.random() * CLERK.length); loud = false; told = false; armedT = 0;
    const f = game.combat?.controls; if (f?.armed) f.pick(f.fighter.id); // whoever comes in has nothing in the hands
    h.position.set(point(...DOOR).x, DEEP, point(...DOOR).z); h.heading = BANK.heading + Math.PI; h.vy = 0; h.speed = 0; h.grounded = true; if (game.look) { game.look.yaw = h.heading; game.look.pitch = 0.12; } game.phone?.close?.(); if (game.phone) game.phone.barred = 'Bank ichida taksi ham, yangi ish ham yoʻq. Navbat bor, xolos.'; if (game.police) game.police.sealed = true;
    if (game.combat && !combat0) { combat0 = game.combat.blocked; const wall = combat0; game.combat.blocked = (x, z, y) => (inside ? city.roomFor(x, y, z) === false : wall(x, z, y)); } for (const q of crew) { q.ready = true; pin(q.a.c, q.side, q.ahead, q.turn); q.a.c.object.visible = true; game.combat?.add?.(q.a.c); }
    heard ??= ['shot', 'hit', 'melee', 'explode'].map((k) => game.combat?.on?.(k, (e) => { if (inside && e.by === hero() && !(k === 'hit' && e.kind !== 'person')) loud = true; })); game.say(game.touch ? 'Kassirlar bilan tugma orqali gaplashing' : 'E: kassir bilan gaplashish. Chiqish eshikdan', 5);
  }
  /** Out to the street by the door. With money in the bag the chase begins, else it is simply over */
  function leave() { if (!inside || fade) return; go(() => { const n = s.taken.length, was = started(); quit(); pin2street(); if (n) { bag = n; bagT = 0; game.police?.gather?.(posts()); game.police?.crime?.(0, 4, `Xaltada ${n} ta bogʻlam. Politsiyadan qutulsangiz, sizniki`); } else game.say(was ? 'Xaltasiz chiqdingiz. Bank buni maqtadi' : 'Yana keling! Navbatingiz saqlanmaydi', 4); }); }
  function pin2street() { const h = hero(), p = point(0, PAD - 0.4), hp = h.health; for (const q of cops) if (q.c) q.c.object.visible = false; h.position.set(p.x, city.heightAt(p.x, p.z, 0.5) || 0, p.z); h.heading = BANK.heading; h.vy = 0; h.speed = 0; h.grounded = true; h.health = hp; game.below = game.inMetro = false; if (game.look) { game.look.yaw = BANK.heading; game.look.pitch = 0.16; } }
  /** The hall is left, however it was: nothing of it stays behind */
  function quit() { inside = false; s = null; held = false; hall.visible = false; sound.loops(0, 0); siege = null; if (game.phone) game.phone.barred = null; if (game.police) { game.police.sealed = false; game.police.siege = null; } dismiss(); pace(1); }
  const forget = (t) => { bag = 0; pace(1); if (t) game.say(t, 5); };
  function pace(k) { const h = hero(); if (!h?.paces) return; if (k === 1) { if (paces) Object.assign(h.paces, paces); paces = null; return; } paces ??= { ...h.paces }; for (const g of ['run', 'sprint']) h.paces[g] = paces[g] * k; }

  function alarm() {
    book((x) => { x.shut ||= {}; for (const k in x.shut) if (x.shut[k] <= (x.clock || 0)) delete x.shut[k]; x.shut[BANK.key] = (x.clock || 0) + CLOSED; }); played = 0;
    const p = game.police; if (p) { p.sealed = false; p.crime?.(0, 3, 'Signalizatsiya! Politsiya bankni oʻrayapti'); p.sealed = true; p.siege = siege = posts(); } call(); says('Kassir', pick(ALARM), 4); for (const q of crew) { q.wait = q.what === 'guard' ? rnd(1.4, 2.2) + q.i * 0.9 : rnd(0, 0.5); q.a.c.act = null; }
  }
  /** Places for the police cars on the street before the bank */
  function posts() { const at = point(0, 9), r = city.nearestRoad(at.x, at.z, 3) || city.nearestRoad(at.x, at.z, 1); if (!r) return null; const sn = Math.sin(r.heading), cs = Math.cos(r.heading), w = Math.min(3, (r.width || 7) / 4); return [-9, 8, -18, 17].map((k, i) => ({ x: r.x + sn * k + cs * w * (i % 2 ? 1 : -1), z: r.z + cs * k - sn * w * (i % 2 ? 1 : -1), heading: r.heading + (i % 2 ? 0.9 : -0.9) })); }

  // ---------- the people
  const gun = (q, c) => (q.gun ||= (() => { c.armor = 50; const f = game.combat?.arm?.(c, 'pistol', { spread: 1, ammo: 300 }); return f; })());
  /** Aims at the player and fires now and then; most of it goes past */
  function shoot(q, c, dt, good) { const f = gun(q, c), h = hero(), d = c.position.distanceTo(h.position); if (!f) return; const doll = h.mode === 'ragdoll' && h.ragdoll?.p?.mid; aimAt.copy(doll ? doll.x : h.position); if (!doll) aimAt.y += 1.15; if (q.off) aimAt.add(q.off); f.aimAt(aimAt); if ((q.wait -= dt) > 0) return; if (q.off && !q.shot) { q.shot = true; q.wait = 0.35; f.fire(aimAt); return; } const hit = Math.random() < good * clamp(1.25 - d / 26, 0.35, 1), k = hit ? 0 : (Math.random() < 0.5 ? -1 : 1) * rnd(0.75, 1.3); /* past the shoulder, across the line of fire */ q.off = new T.Vector3(((h.position.z - c.position.z) / (d || 1)) * k, hit ? 0 : rnd(-0.1, 0.7), (-(h.position.x - c.position.x) / (d || 1)) * k); q.shot = false; q.wait = rnd(0.9, 1.6); }
  const sight = (a, b, r = 0.05, y = 1.4) => { const d = flat(a, b), n = Math.ceil(d / 0.4); for (let i = 1; i < n; i++) if (city.collide(a.x + ((b.x - a.x) * i) / n, a.z + ((b.z - a.z) * i) / n, r, DEEP + y)) return false; return true; };
  /** Walks to somebody in another part of the bank by the points of WAY */
  function toward(c, to, stop) { const [, a] = local(c.position.x, c.position.z), [, b] = local(to.x, to.z); let goal = to; if (!sight(c.position, to, 0.25, 0.5)) { const l = b < a ? WAY : [...WAY].reverse(), dir = b < a ? -1 : 1, n = l.find(([x, z]) => { const p = point(x, z); return (z - a) * dir > 0.5 && flat(p, c.position) > 0.5; }); if (n) goal = point(...n); } const dx = goal.x - c.position.x, dz = goal.z - c.position.z, d = Math.hypot(dx, dz); return flat(c.position, to) < stop ? null : { x: dx / (d || 1), z: dz / (d || 1), gait: 'run' }; }
  function people(dt) {
    const h = hero(), on = started();
    for (const q of crew) {
      const c = q.a.c; if (!q.ready) continue; q.a.down = 0; let way = {};
      if (c.alive && c.mode === 'move') {
        if (!on) { // an ordinary day: a word, a nod, a look at the clock
          if ((q.wait -= dt) < 0) { q.wait = rnd(5, 11); c.act = q.what === 'guard' ? null : pick(q.woman ? ['fTalkRelaxed', 'fTalkOpen', 'fListen2', 'fThink1', null] : ['talkRelaxed', 'talkOpen', 'listen3', 'think1', 'look1', null]); } const close = flat(c.position, h.position) < 2.6; c.lookAt = close ? v1.copy(h.position).setY(DEEP + 1.55).clone() : null; way = { face: q.turn };
        } else if (q.what === 'guard') { c.act = null; if (!h.alive) q.gun?.aimAt(null); else if (sight(c.position, h.position) && flat(c.position, h.position) < 24) shoot(q, c, dt, 0.24); else { q.gun?.aimAt(null); const w = toward(c, h.position, 5); if (w) way = w; } }
        else { c.lookAt = null; if ((q.wait -= dt) < 0) { const low = q.what === 'guest'; if (low) c.act = q.woman ? 'fCrouchIdle' : 'crouchIdle'; q.up = Math.min(1, q.up + dt * 3); } way = { face: q.turn }; }
      } else if (q.gun) q.gun.aimAt(null); q.a.c.cars = []; c.step(dt, way); c.updateDetail?.(cam);
    }
    for (const q of cops) {
      const c = q.c; if (!q.here || !c) continue; let way = {}; c.cars = []; c.dress(); c.updateDetail(cam); if (!c.alive) { q.down += dt; q.gun?.aimAt(null); }
      else if (c.mode === 'move') { const d = flat(c.position, h.position), see = sight(c.position, h.position), armed = game.combat?.controls?.armed; if (!h.alive || game.police?.locked) q.gun?.aimAt(null); else if (see && d < 16 && armed) { shoot(q, c, dt, 0.27); if (d > 9) way = toward(c, h.position, 9) || {}; } else { q.gun?.aimAt(null); const w = toward(c, h.position, 1.2); if (w) way = w; } if (h.alive && d < 1.7 && see) { if ((q.grab += dt) > 1 && !armed) game.police?.arrest?.(); } else q.grab = 0; }
      c.stamina = 100; c.step(dt, way);
    }
  }
  function help() { // two officers by the door; a second pair when the first lies on the floor
    let n = 0; for (const q of cops) { const c = q.c; if (!q.ready || (q.here && c.alive)) continue; const [x, z] = ENTRY[q.i]; q.gun?.dispose?.(); q.gun = null; pin(c, x, z, BANK.heading + Math.PI); c.object.visible = true; c.armor = 50; c.write = null; game.combat?.add?.(c); Object.assign(q, { here: true, wait: rnd(0.8, 1.5), off: null, shot: false, grab: 0, down: 0 }); n++; }
    if (n) { game.say('Politsiyachilar ichkariga kirdi!', 4); sound.play('door'); } else s.help = Math.min(s.help, 4), s.waves--; // not there yet: a little later
  }

  // ---------- on the screen
  const el = (tag, cls) => { const e = document.createElement(tag); e.className = cls; return e; }, dark = el('div', 'gr-dark'), box = el('div', 'bk-box'), act = el('button', 'bk-act'); box.innerHTML = '<b></b><small></small><i></i>'; box.hidden = act.hidden = true; act.type = 'button'; root.append(dark); (game.hud || root).append(box, act); const [bText, bTime, bBar] = box.children;
  const put_ = (e, k, v) => { if (e[k] !== v) e[k] = v; };
  function panel() {
    const on = inside && started(), out = !!bag && !inside; put_(box, 'hidden', !(on || out)); if (on) { const t = s.phase === 'alarm' ? MUFFLED : s.phase === 'drill' ? 'Parma ishlayapti' : s.phase === 'jam' ? 'Parma tiqilib qoldi!' : s.taken.length >= MOST ? 'Xalta toʻla. Eshikka yuguring!' : `Xaltada ${s.taken.length} / ${MOST} bogʻlam`; put_(bText, 'textContent', t); const low = s.help < 15 && s.waves < 3, on2 = cops.some((q) => q.here && q.c.alive); put_(bTime, 'textContent', on2 ? 'Politsiya ichkarida' : s.waves < 3 ? `Politsiya kirishiga ${mmss(Math.max(0, s.help))}` : 'Politsiya tashqarida kutyapti'); bTime.classList.toggle('low', low || on2); put_(bBar, 'hidden', s.phase === 'alarm'); bBar.style.setProperty('--v', (s.phase === 'open' ? s.taken.length / MOST : s.drill).toFixed(3)); bBar.style.setProperty('--c', s.phase === 'jam' ? '#ff6a55' : '#ffc65c'); }
    else if (out) { put_(bText, 'textContent', `Xaltada ${bag} ta bogʻlam`); put_(bTime, 'textContent', 'Yulduzlar oʻchsa, pul sizniki'); bTime.classList.remove('low'); put_(bBar, 'hidden', true); }
  }
  /** What E does here: { text, hold (seconds are in course.js) or f } */
  function prompt() {
    const h = hero(); if (!inside || fade || !h?.alive || h.mode !== 'move') return null; const [x, z] = local(h.position.x, h.position.z), at = (p, r) => Math.hypot(x - p[0], z - p[1]) < r, vault = at(VAULT, 1.5); let bundle = null, d0 = 1.35; build.data.bundles.forEach((b, i) => { const d = Math.hypot(x - b[0], z - b[2]); if (d < d0 && !s.taken.includes(i)) { d0 = d; bundle = i; } });
    const t = task(s, vault, bundle); if (t) return { text: { set: 'Parmani oʻrnatish', free: 'Parmani boʻshatish', take: 'Pulni olish' }[t], hold: true, vault, bundle };
    if (at([0, 0], 2.3)) return { text: s.taken.length ? 'Xalta bilan qochish' : 'Chiqish', f: leave }; if (started()) return null;
    if (CLERKS.some((c) => Math.hypot(x - c[1], z + 9.9) < 1.5)) return { text: 'Kassir bilan gaplashish', f() { const l = CLERK[talk++ % CLERK.length]; says(l[0], l[1], 5); } }; if (GUARDS.some((g) => at([g[1], g[2]], 1.9))) return { text: 'Qorovul bilan gaplashish', f() { says('Qorovul', GUARD[talk++ % GUARD.length], 5); } }; if (vault) return { text: 'Seyfga qarash', f() { says('Siz', 'Mustahkam ekan. Parma bilan 45 soniyalik ish, shunchaki oʻylab qoʻydim.', 5); } }; return null;
  }
  let ask = null; function button() { const p = (ask = prompt()); put_(act, 'hidden', !p); if (!p) return; const t = (game.touch ? '' : '<b>E</b>') + p.text + (p.hold ? ' (bosib turing)' : '') + '<i></i>'; if (shown !== t) { shown = t; act.innerHTML = t; } act.style.setProperty('--v', p.hold && s ? s.work.toFixed(3) : 0); }
  const press = () => { if (!ask) return; if (ask.f) ask.f(); else held = true; }, ac = new AbortController(), listen = (t, e, f, o) => t.addEventListener(e, f, { signal: ac.signal, ...o });
  listen(window, 'keydown', (e) => { if (e.code !== 'KeyE' || !inside || game.menu?.open || /INPUT|TEXTAREA|SELECT/.test(e.target?.tagName)) return; e.preventDefault(); e.stopImmediatePropagation(); if (!e.repeat) press(); }, { capture: true }); listen(window, 'keyup', (e) => { if (e.code === 'KeyE') held = false; }, { capture: true }); listen(window, 'blur', () => { held = false; });
  listen(act, 'pointerdown', (e) => { e.preventDefault(); act.setPointerCapture?.(e.pointerId); press(); }); for (const t of ['pointerup', 'pointercancel']) listen(act, t, () => { held = false; game.root.querySelector('.tg-view')?.focus({ preventScroll: true }); });
  function offer(on) { const m = M(); if (!m) return; if (on) { if (!m.offer || m.offer.owner === 'bank') m.offer = m.offer || { owner: 'bank', label: 'Bankka kirish', f: enter }; } else if (m.offer?.owner === 'bank') m.offer = null; }

  // ---------- every moment
  /** A weapon that is pointed while somebody is before it */
  function aims() { const f = game.combat?.controls, w = f?.fighter?.weapon; if (!f?.armed || !w || w.melee || !(f.fighter.body.aiming || w.throws && f.state?.aim)) return false; cam.getWorldDirection(v2); return crew.some((q) => { if (!q.a.c.alive) return false; v1.copy(q.a.c.position).setY(DEEP + 1.2).sub(cam.position); const d = v1.dot(v2); return d > 0 && d / v1.length() > 0.8; }); }
  function robbery(dt) {
    const p = ask, on = started(); for (const n of course(s, dt, { aims: !on && aims(), loud, held: held && !!p?.hold, vault: !!p?.vault, bundle: p?.bundle ?? null })) {
      if (n === 'alarm') alarm(); else if (n === 'set') { drill.visible = true; sound.play('set'); game.say('Parma tiqilib qolsa, E bilan boʻshating', 5); } else if (n === 'jam') { sound.play('jam'); game.say('Parma tiqilib qoldi!', 3); } else if (n === 'freed') sound.play('set'); else if (n === 'open') { sound.play('open'); drill.visible = false; game.say('Seyf ochildi! Pul bogʻlamlarini oling', 4); } else if (n === 'take') { sound.play('take'); lay(); pace(slow(s.taken.length)); if (!told) { told = true; game.say('Xalta toʻlgan sari sekinroq yugurasiz', 4); } } else if (n === 'help') help();
    } loud = false;
    if (s.phase === 'open' && wide < 1) { wide = Math.min(1, wide + dt / 1.8); door.rotation.y = -1.52 * (wide * wide * (3 - 2 * wide)); now = walls(); } if (drill.visible) drill.position.z = -19 - 0.16 * s.drill;
    const far = Math.hypot(...(([a, b]) => [a - 7, b + 18.5])(local(hero().position.x, hero().position.z))); sound.loops(on ? 1 : 0, s.phase === 'drill' ? clamp(1.2 - far / 26, 0.25, 1) : 0);
  }
  function fading(dt) { if (!fade) return; fade.t += dt; const f = fade; if (!f.done && f.t > DARK && (!f.ready || f.ready() || f.t > 9)) { f.done = true; if (hero()?.alive) f.f(); else if (!inside) dismiss(); f.t = DARK; } if (f.done && f.t > DARK + 0.35) { dark.classList.remove('on'); fade = null; } }
  /** Taken away from the hall by something else: death, arrest, a match, a journey */
  function swept() { const lost = s?.taken.length, was = inside; if (fade) { fade = null; dark.classList.remove('on'); } if (was) { quit(); game.inMetro = false; } if (lost) forget('Xalta bankda qoldi. Pul oʻz yostigʻiga qaytdi'); }
  const around = () => { // four times a second
    const p = game.player.position, d = flat(p, BANK), up = p.y > -1 && !game.below, seen = d < SEEN; if (seen !== stands && (!seen || city.loaded(BANK.x, BANK.z))) { stands = seen; const y = seen ? city.heightAt(BANK.x, BANK.z, 1) || 0 : -500; front.position.y = y; front.visible = seen; front.updateMatrix(); front.updateMatrixWorld(true); const q = point(0, PAD); ring.position.y = (city.heightAt(q.x, q.z, 1) || 0) + 0.175; }
    if (stands && Math.abs(night - city.uni.night.value) > 0.01) build.light((night = city.uni.night.value)); near = up && d < CALL; ring.visible = near && !M()?.active && !game.modes?.match && !bag && !fade; if (near && !hired && !game.modes?.match && shut() <= 0 && !(game.police?.stars > 0)) hire(); else if (!inside && !fade && hired && d > CALL + 30) dismiss();
  };
  let beat = 0; const me = {
    get inside() { return inside; }, get bag() { return bag; }, get locked() { return !!fade; }, leave, credits: [], get state() { return s; }, crew, cops, point, get wide() { return wide; },
    canTravel() { if (!inside && !fade) return true; game.say('Avval bankdan chiqing', 3); return false; },
    step(dt) {
      if (!game.started || !hero()) return; const h = hero(); played += dt; if (played > 5) played = 0; /* places/ writes the time that was played */ sayT = Math.max(0, sayT - dt); fading(dt); if ((beat -= dt) < 0) { beat = 0.25; around(); }
      if (inside) { if (h.position.y > DEEP + 30 || game.modes?.match) { const m = h.position.y < DEEP + 30; swept(); if (m) pin2street(); } else { game.inMetro = true; if (!fade && h.alive) robbery(dt); if (inside) people(dt); if (s && !h.alive) sound.loops(started() ? 0.5 : 0, 0); } }
      if (inside && (held && !ask?.hold)) held = false; const can = !inside && !fade && standing() && reach(h.position) < 1.35 && !M()?.active && !game.modes?.match; offer(can); if (inside) offer(false); button(); panel();
      if (bag && !inside && !fade) { bagT += dt; pace(slow(bag)); const v = verdict({ alive: h.alive, held: !!game.police?.locked, match: !!game.modes?.match, stars: game.police?.stars || 0 }); if (v === 'lost') forget(h.alive ? 'Xalta politsiyada qoldi. Dalil deb yozib qoʻyishdi' : 'Xalta tushib qoldi'); else if (v === 'paid') reward(); }
    },
    onReset() { if (inside || (fade && !hero()?.alive)) swept(); },
    camera() { return false; },
    drawMini(g, x, y, k) { if (!game.modes?.match) minis(g, x, y, k, marks); }, drawMap(g, x, y) { if (!game.modes?.match) pins(g, x, y, marks); },
    dispose() { gone = true; ac.abort(); for (const f of heard || []) f?.(); if (inside) quit(); dismiss(); sound.dispose(); scene.remove(front, hall, ring); ring.geometry.dispose(); ring.material.dispose(); build.dispose(); for (const e of [css, dark, box, act]) e.remove(); if (game.bank === me) game.bank = null; },
  };
  function reward() { const n = bag, sum = pay(n); forget(''); const got = M()?.earn?.('bank', sum) || 0; sound.play('cash'); game.feats?.count('robbed', 1); game.say(`Bank tunaldi: +${som(got)}`, 6); game.phone?.letter?.(BANK.name, pick(LETTERS).replace('{}', som(got))); }
  lay(); game.bank = me; return me;
}
