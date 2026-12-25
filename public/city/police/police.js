// Police for the Tashkent game: stars for breaking the rules, cars that chase, officers on foot, arrest.
// A plugin of game.js (plugins.json: "police/police.js"). Other modules reach it as game.police:
//   stars / wanted (0..5), crime(points, atLeast, text), clear(), enabled = false to keep police away, cars, chasing, onArrest
import { createFleet } from './cruiser.js';
import { createDriver, createTrail, bendSpeed } from './driver.js';
import { createSiren } from './siren.js';
import { createOfficer } from './officer.js';
import { touch, close } from './contact.js';
import { createTheft } from './theft.js';

const UNITS = [1, 1, 2, 3, 4, 5], UNITS_PHONE = [1, 1, 2, 2, 3, 3], HIDE = [0, 12, 18, 26, 36, 48], FINE = 150000, WRITE = 4.5; // seconds he needs to fill in the fine
const SPEED_CAUGHT = 90 / 3.6; // a patrol that sees you faster than this gives a star
const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a)), gap = (a, b) => Math.hypot(a.x - b.x, a.z - b.z, Math.abs((a.y || 0) - (b.y || 0)) > 3 ? 60 : 0), url = (u) => new URL(u, document.baseURI).href;
const STAR = '<svg viewBox="0 0 24 24"><path d="M12 2.2l3 6.3 6.8.9-5 4.8 1.3 6.9L12 17.7l-6.1 3.4 1.3-6.9-5-4.8 6.8-.9z"/></svg>';

export async function create({ THREE: T, GLTFLoader, clone, game, base }) {
  const [{ createCar }, { createEffects }] = await Promise.all(['car/car.js', 'car/effects.js'].map((f) => import(/* webpackIgnore: true */ /* turbopackIgnore: true */ url(game.base + f)))), { scene, city, camera, cars } = game;
  // smoke and skid marks go to the player's car, which draws them already; when that is a police car itself, to a set of our own
  let ownFx = null; const drawn = () => { const e = game.car?.effects; return e && e !== fx ? e : (ownFx ??= createEffects({ THREE: T, scene })); };
  const fx = { emit: (...a) => drawn().emit(...a), mark: (...a) => drawn().mark(...a), update() {}, dispose() {} };
  // Most of the city is flat: squares of 8 m without a bridge are remembered, so wheels need no road search there
  const flat = new Map(), level = { ...Object.fromEntries(['collide', 'roadAt'].map((k) => [k, (...a) => city[k](...a)])), heightAt(x, z, y) { const i = Math.floor(x / 8), j = Math.floor(z / 8), k = i * 100003 + j; let f = flat.get(k); if (f === undefined) { if (!city.loaded(x, z)) return city.heightAt(x, z, y); f = true; for (let a = 0; a <= 4 && f; a++) for (let b = 0; b <= 4; b++) if (city.heightAt(i * 8 + a * 2, j * 8 + b * 2) > 0.001) { f = false; break; } if (flat.size > 4000) flat.clear(); flat.set(k, f); } return f ? 0 : city.heightAt(x, z, y); } };
  const fleet = createFleet({ THREE: T, GLTFLoader, scene, city: level, camera, createCar, carBase: game.base + 'car/', effects: fx }), siren = createSiren(game.touch ? 1 : 2), trail = createTrail();
  const units = [], pool = [], men = [], V = new T.Vector3(), M = new T.Matrix4(), fr = new T.Frustum(), ball = new T.Sphere(new T.Vector3(), 3), last = { x: 0, z: 0, heading: 0, v: 0 };
  let nav = null, navAsked = false, heat = 0, stars = 0, seen = false, hidden = 0, clock = 0, look = 0, turn = 0, wait = 6, blockT = 20, strip = null, bust = null, ticket = null, hold = 0, chase = 0, prev = null, dead = false, making = false, crowdOf = null, combatOf = null, redOf = null, enabled = true, hitT = -9, frame = 0, manBusy = false;

  // ---------- on screen
  const css = document.createElement('link'); css.rel = 'stylesheet'; css.href = url(base + 'police.css'); document.head.append(css);
  const hud = document.createElement('div'); hud.className = 'tp-stars'; hud.setAttribute('role', 'status'); hud.innerHTML = `<div aria-hidden="true">${STAR.repeat(5)}</div><span></span>`; const panel = document.createElement('div'); panel.className = 'tp-bust'; panel.innerHTML = '<b></b><span></span>'; game.hud.append(panel, hud); let popT = 0;
  function showStars() { const own = stars, away = own ? null : me.driver?.(); if (away) { hud.classList.toggle('on', !bust); hud.classList.remove('lost'); hud.querySelectorAll('svg').forEach((s, i) => s.classList.toggle('lit', i < away)); const t = `Qidiruv darajasi: ${away}`; if (hud.lastChild.textContent !== t) hud.lastChild.textContent = t; return; } hud.classList.toggle('on', stars > 0 && !bust); hud.classList.toggle('lost', stars > 0 && hidden > 1.5); hud.querySelectorAll('svg').forEach((s, i) => s.classList.toggle('lit', i < stars)); const t = !stars ? '' : hidden > 1.5 ? 'Politsiya sizni qidiryapti' : `Qidiruv darajasi: ${stars}`; if (hud.lastChild.textContent !== t) hud.lastChild.textContent = t; }

  // ---------- breaking the rules
  function crime(points = 1, atLeast = 1, text = '') {
    if (!enabled || bust || me.sealed || !game.started || !game.hero?.alive || me.passOn?.(points, atLeast, text)) return; const was = stars; heat = Math.min(5, Math.max(heat + points, atLeast)); stars = Math.max(stars, Math.floor(heat + 1e-6)); hidden = 0; if (stars > was) { if (!was) { chase = 0; blockT = 14; wait = 0; mark(); } hud.classList.add('up'); popT = 0.5; if (text) game.say(text, 3.5); } showStars(); }
  function clear() { ticket = null; heat = stars = 0; hidden = 0; trail.clear(); lift(); for (const u of units) { u.job = 'leave'; u.car.siren = false; } showStars(); }
  function mark() { const p = game.player; last.x = p.position.x; last.z = p.position.z; last.heading = p.heading; last.v = Math.abs(p.speed || 0); }
  // may this unit's crew see the player? a short walk along the line of sight
  function clearLine(a, b, r = 0.2) { const d = gap(a, b), n = Math.ceil(d / 3); for (let i = 1; i < n; i++) if (city.collide(a.x + (b.x - a.x) * i / n, a.z + (b.z - a.z) * i / n, r, Math.max(1, a.y + 1))) return false; return true; }
  function sees(u, range = 120) { if (me.sealed) return false; const p = game.player.position, from = u.man && u.man.mode === 'move' ? u.man.position : u.car.position, d = gap(p, from); if (d > range || u.car.wrecked) return false; if (d > 28 && Math.abs(wrap(Math.atan2(p.x - from.x, p.z - from.z) - (u.man ? u.man.heading : u.car.heading))) > 1.75) return false; return clearLine(from, p); }
  const onScreen = (x, z) => { ball.center.set(x, 1, z); return fr.intersectsSphere(ball); };

  // things other modules tell about; each may be missing or arrive later
  function listen() {
    const c = game.crowd; if (c && c !== crowdOf) { crowdOf = c; const old = c.onStruck; c.onStruck = (e) => { old?.(e); if (e.car !== game.car || !game.driving || e.kmh < 8) return; const died = e.person && !e.person.alive; crime(died ? 1 : 0.7, died ? 2 : 1, died ? 'Odamni urib yubordingiz, politsiya qidiryapti' : 'Piyodani urdingiz, politsiya qidiryapti'); }; }
    const t = game.traffic; if (t && t !== redOf) { redOf = t; const e = t.traffic, go = e?.step; if (go) e.step = (dt, o) => go.call(e, dt, { ...o, people: [...(o.people || []), ...units.filter((u) => u.man && u.man.mode !== 'seat').map((u) => u.man), ...theft.men] }); /* drivers brake for officers too */ const r = t.onRedLight, h = t.onHit; t.onRedLight = (e) => { r?.(e); if (e.car === game.car && game.driving && watched()) crime(0.4, 1, 'Qizil chiroqdan oʻtdingiz, patrul koʻrdi'); }; t.onHit = (e) => { h?.(e); if (e.car === game.car && game.driving && e.speed > 4 && Math.hypot(vel.x, vel.z) > 5 && clock - hitT > 3 && watched()) { hitT = clock; crime(0.35, 1, 'Mashinaga urildingiz, patrul koʻrdi'); } }; }
    const w = game.combat; if (w?.on && w !== combatOf) { combatOf = w; w.on('shot', (e) => { if (e.by === game.hero) crime(0.15, 1, 'Oʻq ovozi eshitildi, politsiya yoʻlda'); }); for (const k of ['hit', 'melee']) w.on(k, (e) => { if (e.by !== game.hero || !e.target || (k === 'hit' && e.kind !== 'person')) return; const cop = e.target.police; if (cop) shaken(e.target); crime(e.killed ? 1 : 0.4, cop ? 3 : e.killed ? 2 : 1, cop && e.killed ? 'Politsiyachi halok boʻldi' : cop ? 'Politsiyachiga hujum qildingiz' : 'Hujum qildingiz, politsiya yoʻlda'); }); }
  }
  // whoever is hit lets go of the player, and the others keep back for a moment
  function shaken(m) { for (const q of [...units, ...theft.strays]) q.grab = (q.man || q.m) === m ? -2.5 : Math.min(0, q.grab || 0) - 1; }
  // officers in sight can be hit by weapons like anybody in the street
  const targets = new Set();
  function aimable() { const w = game.combat; if (!w?.add) return; const now = new Set(theft.men); for (const u of units) for (const m of [u.man, u.rider]) if (m?.object.visible) now.add(m); for (const m of now) if (!targets.has(m)) { targets.add(m); w.add(m); } for (const m of targets) if (!now.has(m)) { targets.delete(m); w.remove(m); } }
  const watched = () => units.some((u) => u.car.object.visible && sees(u, 90));

  // ---------- cars: at most a handful, made once and used again
  async function build() { making = true; try { const n = scene.children.length, car = fleet.make(); car.extra = scene.children.slice(n).filter((o) => o !== car.object); show(car, false); await car.ready; if (dead) return car.dispose(); car.fine = []; car.object.traverse((o) => { if (!o.isMesh) return; if (/^(trim|silver|seat|gloss|lens|plate|disc|chrome|orange)$/.test(o.material.name) || (o.material.name === 'black' && o.geometry.index?.count < 200)) car.fine.push(o); if (o.userData.k || o.parent?.parent?.parent?.userData.hub || o.parent?.parent?.userData.hub) { o.updateMatrix(); o.matrixAutoUpdate = false; } }); pool.push(car); } catch (e) { console.warn('police car', e); wait = 20; } making = false; }
  function show(car, on) { car.object.visible = on; for (const o of car.extra) o.visible = on; const i = cars.indexOf(car); if (on && i < 0) cars.push(car); if (!on && i >= 0) cars.splice(i, 1); }
  // a street spot around the player, out of sight, best with the nose towards him
  function spot(near, far, to = null) { const p = game.player.position; let best = null, bs = 1e9; for (let i = 0; i < 7; i++) { const a = to === null ? Math.random() * 6.283 : to + (Math.random() - 0.5) * 1.2, d = near + Math.random() * (far - near), x = p.x + Math.sin(a) * d, z = p.z + Math.cos(a) * d; if (!city.loaded(x, z)) continue; const r = city.nearestRoad(x, z, i < 4 ? 3 : 2); if (!r || r.dist > 70) continue;
      const q = gap(r, p); if (q < near * 0.75 || q > far * 1.3 || cars.some((c) => gap(c.position, r) < 9)) continue; const shown = onScreen(r.x, r.z) && clearLine({ x: r.x, y: 0, z: r.z }, camera.position); if (shown && q < 170) continue; const s = Math.abs(wrap((stars && last.v > 8 ? last.heading : Math.atan2(p.x - r.x, p.z - r.z)) - r.heading)) * 60 + q * 0.4 + (shown ? 60 : 0); if (s < bs) { bs = s; best = r; } } return best; }
  function put(u, r, v) { u.car.reset(r.x, r.z, r.heading); if (v) u.car.launch(v); u.route = null; u.routeT = 0; u.lostT = 0; u.driver.reset(); show(u.car, true); }
  function addUnit(job) { const r = job === 'patrol' ? spot(85, 170) : spot(95, 190); if (!r) return false; const car = pool.pop(), u = { car, job, driver: createDriver(car, { city }), route: null, routeT: Math.random(), slot: units.length, man: null, lostT: 0, sight: false, goal: null, lod: -1, vx: 0, vz: 0 }; put(u, r, job === 'patrol' ? 10 : 14); units.push(u); if (job === 'patrol') u.lookT = 0; return true; }
  function dropUnit(u) { const i = units.indexOf(u); if (i >= 0) units.splice(i, 1); for (const k of ['man', 'rider']) if (u[k]) { u[k].object.visible = false; men.push(u[k]); u[k] = null; } u.held = null; u.car.siren = false; show(u.car, false); u.car.reset(u.car.position.x, u.car.position.z, 0); pool.push(u.car); }
  function manage(dt) {
    const p = game.player.position, table = game.touch ? UNITS_PHONE : UNITS, need = !enabled || (!stars && me.covered?.()) ? 0 : table[stars];
    for (const u of [...units]) { if (u.held) continue; const d = gap(u.car.position, p), far = d > (stars ? (u.sight ? 260 : 185) : 230), shown = onScreen(u.car.position.x, u.car.position.z) && d < 230;
      if (u.car.wrecked && (u.deadT = (u.deadT || 0) + dt) > 25 && !shown) { dropUnit(u); u.deadT = 0; continue; }
      if (u.job === 'leave' && !u.man && d > 70 && !shown) { dropUnit(u); continue; }
      // left behind, turned over or jammed: comes back from another street, never before the player's eyes
      const lame = u.car.flipped || u.driver.tries > 3 || u.car.health < 12; if ((far || lame) && !shown) { u.lostT += dt; if (u.lostT > (lame ? 1.5 : 0.8)) { if (u.job === 'patrol' || u.job === 'leave' || u.man) dropUnit(u); else { const r = spot(90, 180, last.v > 6 ? last.heading : null); if (r) put(u, r, 15); } } } else u.lostT = 0; }
    const alive = units.filter((u) => !u.car.wrecked && u.job !== 'leave' && u.man?.alive !== false).length; /* others come for one who was killed */ if ((wait -= dt) > 0 || making) return; if (alive < need) { if (!pool.length && units.length + pool.length + theft.cars.length < (game.touch ? 4 : 6)) return void build(); if (pool.length) { const back = stars && units.find((u) => u.job === 'leave' && !u.man); if (back) back.job = 'chase'; else addUnit(stars ? 'chase' : 'patrol'); wait = stars ? 1.4 : 5; } }
    if (stars) for (const u of units) if (u.job !== 'chase' && u.job !== 'block') { u.job = 'chase'; u.routeT = 0; u.route = null; }
  }

  // ---------- where a unit drives
  function plan(u, to, dt) { // streets, worked out again every few seconds, one car at a time
    u.routeT -= dt; if (!nav || u.routeT > 0 || turn > 0) return u.route; turn = 0.12; u.routeT = 2.2 + Math.random(); const c = u.car; let r = null; try { r = nav.route({ x: c.position.x, z: c.position.z, heading: c.heading }, to); } catch (e) { console.warn('police route', e); } u.route = r && r.length > 4 ? r : null; return u.route; }
  function along(u, path, s, side = 0) { const v = Math.abs(u.car.speed), q = path.at(s + 5 + v * 0.55, side); return { aim: q, want: bendSpeed(path, s, v, 9) }; }
  const others = (u) => { if (u.near && (frame + u.slot) % 5) return u.near; const p = u.car.position, out = []; for (const c of cars) if (c !== u.car && gap(c.position, p) < 60) out.push(c); return (u.near = out); };
  function drive(u, dt) {
    const c = u.car, p = c.position, pl = game.player, on = afoot(game.hero), d = gap(p, pl.position), pv = Math.abs(pl.speed || 0); let aim, want, hit = null;
    c.physics.enginePower = c.wrecked ? 0 : clamp(0.35 + c.health / 90, 0.35, 1) * (u.job === 'chase' ? (d > 45 ? 1.4 : 1.15) : 1);
    if (hold > 0 || u.man || u.held || c.wrecked || bust) return void u.driver.step(dt, { x: p.x + Math.sin(c.heading) * 9, z: p.z + Math.cos(c.heading) * 9 }, 0);
    if (u.job === 'block') { c.step(dt, { throttle: 0, brake: 0, steer: 0, handbrake: 1 }); return; }
    if (u.job === 'patrol' || u.job === 'leave') { // an easy drive at the limit
      // somebody walks right up to the car: he waits a little to see what they want
      if (on && d < 6 && Math.abs(c.speed) < 4 && (u.askT = (u.askT || 0) + dt) < 10) return void u.driver.step(dt, { x: p.x + Math.sin(c.heading) * 9, z: p.z + Math.cos(c.heading) * 9 }, 0); if (d > 15) u.askT = 0;
      if (!u.goal || gap(u.goal, p) < 40 || (u.goalT -= dt) < 0) { const a = c.heading + (Math.random() - 0.5) * 1.6, o = u.job === 'patrol' && d > 120 ? pl.position : p; u.goal = { x: o.x + Math.sin(a) * 260, z: o.z + Math.cos(a) * 260 }; u.goalT = 60; u.route = null; u.routeT = 0; }
      const r = u.route || plan(u, u.goal, dt); if (!r) { const q = city.nearestRoad(p.x + Math.sin(c.heading) * 14, p.z + Math.cos(c.heading) * 14, 1); aim = q || { x: p.x + Math.sin(c.heading) * 9, z: p.z + Math.cos(c.heading) * 9 }; want = nav ? 0 : 6; } else { const l = r.locate(p.x, p.z); if (l.off > 25 || l.left < 14) u.goal = null; const m = r.at(l.s); ({ aim, want } = along(u, r, l.s, m.oneway ? m.width * 0.22 : m.width * 0.25)); want = Math.min(want, 13.5); }
      return void u.driver.step(dt, aim, want, [...others(u), ...people(u)]); }
    if (me.siege?.length) { // the bank is surrounded: everybody has a place before its door
      const to = me.siege[u.slot % me.siege.length], left = gap(p, to); if (left < 5) return void u.driver.step(dt, { x: p.x + Math.sin(c.heading) * 9, z: p.z + Math.cos(c.heading) * 9 }, 0); const r = plan(u, to, dt); if (r && left > 22) { const l = r.locate(p.x, p.z); ({ aim, want } = along(u, r, l.s, r.at(l.s).oneway ? 0 : r.at(l.s).width * 0.16)); want = Math.min(want, 24); } else { aim = to; want = clamp(left * 0.4, 2.5, 12); } return void u.driver.step(dt, aim, want, others(u)); }
    // chase
    const known = seen || hidden < 1.5, target = known ? pl.position : last, near = d < 26 && u.sight, s = trail.size > 2 ? trail.find(p.x, p.z, 11) : null;
    if (known && near) { // close: go for a place beside or behind the car, or straight at it when the level is high
      const f = [Math.sin(pl.heading), Math.cos(pl.heading)], hard = stars >= 3 && pv > 6, t = clamp(d / 24, 0.1, 0.9), side = [0, 1, -1, 0, 1][u.slot % 5], back = [-6.2, -0.5, -0.5, 6.5, 3][u.slot % 5]; let x = pl.position.x + (pl.velocity?.x || f[0] * pv) * t, z = pl.position.z + (pl.velocity?.z || f[1] * pv) * t;
      if (on) { want = clamp((d - 8) * 0.8, 0, 14); } else if (hard) { const w = stars > 3 ? -0.6 : -1.3; x += f[0] * w; z += f[1] * w; want = pv + 5 + stars; hit = game.car; } else if (pv > 2.5) { x += f[0] * back + f[1] * 2.6 * side; z += f[1] * back - f[0] * 2.6 * side; const lead = (x - p.x) * Math.sin(c.heading) + (z - p.z) * Math.cos(c.heading); want = clamp(pv + lead * 0.8, 3, pv + 9); if (stars > 1) hit = game.car; } else { x += f[0] * back * 0.95 + f[1] * 3 * side; z += f[1] * back * 0.95 - f[0] * 3 * side; want = clamp((gap({ x, z }, p) - 1) * 0.9, 0, 9); if (d < 6.4 || (d < 9 && Math.abs(c.speed) < 3)) want = 0; }
      aim = { x, z };
    } else if (s !== null && known) { ({ aim, want } = along(u, trail, s)); want = Math.min(want, 50, Math.max(pv + 4 + (d - 18) * 0.35, 6)); if (trail.length - s < 9) { aim = pl.position; want = Math.min(want, 9); } }
    else { let to = target; if (!known) { if (!u.goal || gap(u.goal, p) < 22 || (u.goalT -= dt) < 0) { const a = Math.random() * 6.283, r = u.goal ? 40 + Math.random() * (60 + hidden * 5) : 5; u.goal = { x: last.x + Math.sin(a) * r, z: last.z + Math.cos(a) * r }; u.goalT = 14; u.routeT = 0; } to = u.goal; } else u.goal = null;
      const r = plan(u, to, dt); if (r) { const l = r.locate(p.x, p.z); if (l.off > 30) u.routeT = Math.min(u.routeT, 0.3); const m = r.at(l.s); ({ aim, want } = along(u, r, l.s, m.oneway ? 0 : m.width * 0.16)); want = Math.min(want, known ? 38 : gap(p, last) > 70 ? 24 : 15); if (l.left < 8) { aim = to; want = Math.min(want, 7); } } else { aim = to; want = clamp(gap(to, p) * 0.4, 4, 16); } }
    u.driver.step(dt, aim, want, on ? [...others(u), man(game.hero)] : others(u), hit);
  }
  // Whoever is on foot near a patrol: the player (also while he walks to a car door: hero.car is set by then), other players, walkers. The driver stops for them.
  const afoot = (h) => !!h && !(h.car && h.mode !== 'toCar');
  function people(u) {
    if (u.folk && (frame + u.slot) % 3) return u.folk; const p = u.car.position, out = [], add = (c) => { if (c?.position && gap(c.position, p) < 40) out.push({ position: c.position, velocity: still, size: body, person: true }); };
    if (afoot(game.hero)) add(game.hero); for (const c of game.others || []) if (!c.car && !c.riding && c.object.visible && game.modes?.together?.(c.playerId) !== false) add(c); for (const q of game.crowd?.list || []) if (!q.c.car) add(q.c); return (u.folk = out);
  }
  const still = new T.Vector3(), body = { width: 0.9, length: 0.9 };
  const walker = { position: null, velocity: new T.Vector3(), size: { width: 1.2, length: 1.2 } }, man = (h) => { walker.position = h.position; walker.velocity.set(0, 0, 0); return walker; };

  // ---------- officers on foot
  async function hire() { manBusy = true; try { const m = await createOfficer({ THREE: T, GLTFLoader, clone, scene, city, base: game.base + 'character/' }); m.cars = cars; if (dead) m.dispose(); else men.push(m); } catch (e) { console.warn('officer', e); } manBusy = false; }
  // near the player somebody is seen at the wheel; the same officer gets out later
  function crew(u, d) {
    const c = u.car, sits = !u.man && !u.held && u.job !== 'block' && !c.wrecked && !!clone, away = (m) => { m.object.visible = false; men.push(m); };
    if (u.rider && (d > 30 || !sits || !u.rider.alive)) { away(u.rider); u.rider = null; }
    if (!u.rider && sits && d < 22) { if (men.length) { u.rider = men.pop(); u.rider.seated(c); } else if (!manBusy && hired < most) { hired++; hire(); } }
    return u.rider; }
  const spare = () => { if (!men.length) { const u = units.find((q) => q.rider && !q.held); if (u) { men.push(u.rider); u.rider.object.visible = false; u.rider = null; } } return men.length; };
  const walkers = () => units.filter((u) => u.man).length, most = game.touch ? 1 : 2; let hired = 0;
  function officer(u, dt) {
    if (u.held) return void theft.hold(u, dt); if (!u.man && u.rider && !u.rider.alive) { u.man = u.rider; u.rider = null; } /* shot at the wheel: the car rolls out and stays */ const pilot = crew(u, gap(u.car.position, game.player.position)); if (pilot) { pilot.write = null; pilot.dress(); pilot.updateDetail(camera); pilot.step(dt, {}); }
    const pl = game.player, hero = game.hero, c = u.car, slow = Math.abs(pl.speed || 0) < 2.2, d = gap(c.position, pl.position);
    u.heldT = Math.abs(c.speed) < 0.8 ? (u.heldT || 0) + dt : 0; // held up in traffic: he goes the rest on foot
    if (!u.man) { if (!stars || u.job !== 'chase' || !hero?.alive || !clone || hold > 0 || c.wrecked || Math.abs(c.speed) > 0.8 || d > (u.heldT > 4 ? 48 : hero.car && u.heldT < 2 ? 13 : 26) || !u.sight || (hero.car && !slow) || walkers() >= most) return; if (u.rider) { u.man = u.rider; u.rider = null; } else { if (!spare()) { if (!manBusy && hired < most) { hired++; hire(); } return; } u.man = men.pop(); u.man.seated(c); } u.man.step(dt, {}); u.man.exit(); return; }
    const m = u.man, back = !stars || bust || !hero?.alive || gap(m.position, pl.position) > 65 || (hero.car && Math.abs(pl.speed) > 6); m.dress(); m.updateDetail(camera); if (!bust && ticket?.u !== u) m.write = null; if (!m.alive) { m.step(dt, {}); if (!m.told) { m.told = true; if (m.byPlayer) crime(1, 3, 'Politsiyachi halok boʻldi'); } if (!m.claimed && (m.goneT = (m.goneT || 0) + dt) > 20 && (!m.object.visible || !onScreen(m.position.x, m.position.z))) { m.goneT = 0; m.told = false; dropUnit(u); } return; }
    if (m.mode === 'getup') for (const k of ['legL', 'legR']) m.injury[k] = Math.min(m.injury[k], 0.12); // knocked over by a passing car: he does not limp the rest of the way
    if (m.mode === 'toCar' && (u.doorT = (u.doorT || 0) + dt) > 6) { u.doorT = 0; m.seated(c); } // could not get at the handle
    if (m.mode === 'exit' || m.mode === 'enter' || m.mode === 'ragdoll' || m.mode === 'getup' || m.mode === 'toCar') { m.step(dt, {}); return; }
    if (m.mode === 'seat') { m.object.visible = false; men.push(m); u.man = null; return; }
    if (back && !bust && d > 60 && !onScreen(m.position.x, m.position.z)) { m.object.visible = false; men.push(m); u.man = null; u.homeT = 0; return; }
    if (back && !bust) { if (c.wrecked) { m.step(dt, {}); return; } u.homeT = (u.homeT || 0) + dt; const w = c.size.width / 2 + 0.6, door = { x: c.position.x + Math.cos(c.heading) * w, z: c.position.z - Math.sin(c.heading) * w }; if (gap(m.position, door) < 1.3 && m.canEnter(c)) { u.doorT = 0; m.enter(c); } else m.follow(dt, door, stars ? 'run' : 'walk', 0.4); if (u.homeT > 14 && gap(m.position, c.position) < 4.5) { u.homeT = 0; m.seated(c); } else if (u.homeT > (stars ? 14 : 40)) { m.object.visible = false; men.push(m); u.man = null; u.homeT = 0; } return; } u.homeT = 0;
    // to the driver's door, a second officer to the other one; on foot straight up to him. He walks the last steps when the player waits
    const h = hero.car ? pl.heading : 0, side = ((pl.size?.width || 1.7) / 2 + 0.75) * (units.find((q) => q.man) === u ? 1 : -1), goal = hero.car ? { x: pl.position.x + Math.cos(h) * side, z: pl.position.z - Math.sin(h) * side } : pl.position, v = Math.abs(pl.speed || 0), calm = stars < 3 && v < 1.2, left = gap(m.position, goal), mine = ticket?.u === u;
    V.set(pl.position.x, pl.position.y + 1.5, pl.position.z); m.lookAt = V; const face = Math.atan2(pl.position.x - m.position.x, pl.position.z - m.position.z), d2 = m.follow(dt, goal, mine || (calm && left < 7) ? 'walk' : left > 2.4 ? 'sprint' : 'run', hero.car ? 0.35 : mine ? 1.6 : 1.2, face), close = d2 < (hero.car ? 1.1 : 1.85); u.byT = !close && calm && gap(m.position, pl.position) < 3.1 ? (u.byT || 0) + dt : 0; if (u.byT > 6) u.byT = 6; const near = close || u.byT >= 6; // no way through to a player who stands between cars: he writes from where he got to
    if (bust) { if (near) { m.sum = money(FINE * bust.level); m.write = clamp((bust.t - 0.4) / 3.4, 0, 1); } return; }
    if (mine) return void write(m, dt);
    if (near && !ticket && !units.some((q) => q.held) && (hero.car ? v < 1.6 : hero.mode === 'move' || hero.mode === 'getup' || hero.mode === 'ragdoll')) { u.grab = (u.grab || 0) + dt; if (stars < 3) { if (u.grab > 0.35 && (hero.car || (v < 1.2 && hero.mode === 'move'))) { ticket = { u, t: 0 }; m.sum = money(FINE * stars); game.say('PPX jarima yozyapti, joyingizda turing', 4); } else if (u.grab > 3) arrest(); /* walks on with him at his elbow */ } else if (u.grab > (hero.car ? 1.1 : 0.45)) arrest(); } else u.grab = Math.min(0, (u.grab || 0) + dt);
  }

  // ---------- a fine for one or two stars: he fills in the form on his tablet, the player waits or runs off
  const money = (n) => n.toLocaleString('ru-RU').replace(/\s/g, ' ');
  function charge(sum) { try { return game.missions?.fine?.(sum); } catch (e) { console.warn('fine', e); return null; } }
  function waiting() { const m = ticket.u.man, car = game.hero?.car; if (!m?.alive || stars >= 3 || !stars) ticket = null; else if (gap(m.position, game.player.position) > (car ? 4.2 : 3.4) || Math.abs(game.player.speed || 0) > (car ? 3 : 5)) { ticket = null; crime(1, 2, 'Jarimadan qochdingiz, politsiya quvyapti'); } }
  function write(m, dt) { ticket.t += dt; m.write = clamp((ticket.t - 0.5) / WRITE, 0, 1); if (ticket.t < WRITE + 1.1) return; const paid = charge(FINE * stars); clear(); wait = 12; game.say(paid > 0 ? `Jarima yozildi: ${money(paid)} soʻm` : 'Bu safar ogohlantirish yozildi', 5); }

  // ---------- arrest
  function arrest() { if (bust || units.some((u) => u.held)) return; ticket = null; const sum = FINE * stars; bust = { t: 0, level: stars, a: Math.atan2(camera.position.x - game.player.position.x, camera.position.z - game.player.position.z) }; for (const u of units) u.car.siren = false; game.missions?.fail?.('Politsiya sizni ushladi'); const paid = charge(sum);
    panel.firstChild.textContent = 'Qo‘lga tushdingiz'; panel.lastChild.textContent = paid > 0 ? `Jarima: ${money(paid)} soʻm` : paid === 0 ? 'Pulingiz yoʻq, bu safar ogohlantirish bilan qoʻyib yuborishdi' : 'Bu safar ogohlantirish bilan qoʻyib yuborishdi'; panel.classList.add('on'); showStars(); me.onArrest?.({ stars: bust.level, paid }); }
  function busted(dt) { const b = bust; b.t += dt; if (b.t > 4.2 && !b.dark) { b.dark = true; panel.classList.add('dark'); } if (b.t > 5 && !b.moved) { b.moved = true; clear(); for (const u of [...units]) dropUnit(u); const p = game.player.position, a = Math.random() * 6.283; if (game.hero && !game.hero.alive) game.hero.revive(p.x, p.z, 0); theft.confiscate(); game.travel(p.x + Math.sin(a) * 420, p.z + Math.cos(a) * 420); }
    if (b.t > 6.2) { bust = null; wait = 12; panel.classList.remove('on', 'dark'); showStars(); game.say('Qoʻyib yuborishdi. Endi ehtiyot boʻling', 4); } }

  // ---------- road block with a spike strip, from four stars
  const mat = new T.MeshStandardMaterial({ color: '#1a1b1d', roughness: 0.6, metalness: 0.5 });
  function block() {
    const pl = game.player, v = Math.abs(pl.speed || 0); if (strip || stars < 4 || !nav || !game.driving || v < 11 || !seen) return; const free = units.filter((u) => u.job === 'chase' && !u.man && !u.car.wrecked && gap(u.car.position, pl.position) > 45 && !onScreen(u.car.position.x, u.car.position.z)).slice(0, 2); if (free.length < 2) return; const h = pl.heading, a = { x: pl.position.x, z: pl.position.z, heading: h }, r = nav.route(a, { x: a.x + Math.sin(h) * 330, z: a.z + Math.cos(h) * 330 }, { min: 3 }); if (!r || r.length < 260 || r.length > 520) return;
    const s0 = r.locate(a.x, a.z).s, q = r.at(s0 + 215 + v * 2); if (q.width < 6 || !city.loaded(q.x, q.z) || city.heightAt(q.x, q.z, 3) > 0.3) return; const X = Math.cos(q.heading), Z = -Math.sin(q.heading), w = q.width / 2; // X, Z: to the left of travel
    free.forEach((u, i) => { const o = (i ? -1 : 1) * Math.max(2.4, w * 0.55); put(u, { x: q.x + X * o, z: q.z + Z * o, heading: q.heading + (i ? 1.35 : -1.8) }, 0); u.job = 'block'; });
    const b = r.at(s0 + 215 + v * 2 - 16), len = Math.min(9, b.width * 0.62), g = new T.BoxGeometry(len, 0.05, 0.34), mesh = new T.Mesh(g, mat), sg = Math.random() < 0.5 ? 1 : -1, off = (b.width - len) / 2 * sg, bx = Math.cos(b.heading), bz = -Math.sin(b.heading); mesh.position.set(b.x + bx * off, 0.035, b.z + bz * off); mesh.rotation.y = b.heading; const teeth = new T.InstancedMesh(new T.ConeGeometry(0.022, 0.09, 5), new T.MeshStandardMaterial({ color: '#c9ced3', metalness: 0.9, roughness: 0.3 }), Math.floor(len / 0.12) * 2); for (let i = 0; i < teeth.count; i++) teeth.setMatrixAt(i, M.makeTranslation(-len / 2 + 0.06 + (i >> 1) * 0.12, 0.06, i % 2 ? 0.08 : -0.08)); mesh.add(teeth); scene.add(mesh); strip = { mesh, x: mesh.position.x, z: mesh.position.z, h: b.heading, len, t: 0, teeth, units: free };
  }
  function lift() { if (!strip) return; scene.remove(strip.mesh); strip.mesh.geometry.dispose(); strip.teeth.geometry.dispose(); strip.teeth.material.dispose(); strip.teeth.dispose(); for (const u of strip.units) if (u.job === 'block') u.job = stars ? 'chase' : 'leave'; strip = null; }
  function spikes(dt) { if (!strip) return; strip.t += dt; const s = Math.sin(strip.h), c = Math.cos(strip.h), p = game.player.position, along = (p.x - strip.x) * s + (p.z - strip.z) * c, d = gap(p, strip);
    for (const k of cars) { if (!k.physics || k.remote || gap(k.position, strip) > 14) continue; k.physics.wheels.forEach((w, i) => { const x = w.px - strip.x, z = w.pz - strip.z; if (w.contact && !w.flat && !w.leak && Math.abs(x * s + z * c) < 0.35 + Math.abs(k.speed) * dt && Math.abs(x * c - z * s) < strip.len / 2) { k.puncture(i, 0.6 + Math.random()); if (k === game.car && !strip.said) { strip.said = true; game.say('Balonlar tikanli lentada teshildi', 3); } } }); }
    if (along > 22 || d > 420 || (strip.t > 18 && (d > 110 || !onScreen(strip.x, strip.z)))) lift(); }

  // ---------- contact between police and other cars, until the traffic module does it for all
  function bumps() {
    const mine = game.car, was = mine.position && { x: vel.x, z: vel.z };
    for (const u of units) { const a = u.car, d = gap(a.position, mine.position); // who drove into whom, from the speeds just before
      if (d < 7 && game.driving && clock - hitT > 1.5 && close(a, mine, 0.8)) { const dx = (a.position.x - mine.position.x) / (d || 1), dz = (a.position.z - mine.position.z) / (d || 1), out = was.x * dx + was.z * dz, his = -(u.vx * dx + u.vz * dz); if (out > 2.5 && out > his && out + his > 3.5) { hitT = clock; crime(0.34, 1, 'Politsiya mashinasiga urildingiz'); } }
      if (game.traffic?.contact !== true) for (const b of cars) if (b !== a && !(b.police && cars.indexOf(b) < cars.indexOf(a)) && gap(a.position, b.position) < 14) touch(a, b); }
    for (const u of units) { u.vx = u.car.velocity.x; u.vz = u.car.velocity.z; } vel.x = mine.velocity.x; vel.z = mine.velocity.z;
  }

  // ---------- every frame
  function step(dt) {
    clock += dt; frame++; turn -= dt; if (!game.started || !game.car) return; const pl = game.player, hero = game.hero, p = pl.position; listen(); if (popT > 0 && (popT -= dt) <= 0) hud.classList.remove('up');
    if (prev && Math.hypot(p.x - prev.x, p.z - prev.z) > 60) { trail.clear(); if (Math.hypot(p.x - prev.x, p.z - prev.z) > 300 && !bust && stars) clear(); } prev = { x: p.x, z: p.z };
    if (!navAsked && clock > 1.5) { navAsked = true; setTimeout(async () => { try { nav = game.missions?.nav || await (await import(/* webpackIgnore: true */ /* turbopackIgnore: true */ url(game.base + 'missions/nav.js'))).loadRoads(url(game.base + 'missions/roads.bin')); } catch (e) { console.warn('police: no road graph', e); } }, 0); }
    camera.updateMatrixWorld(); fr.setFromProjectionMatrix(M.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse)); hold = game.plugins.some((q) => q !== me && q.locked) ? 0.5 : Math.max(0, hold - dt);
    if (hero && !hero.alive && stars && !bust) { clear(); }
    // who sees the player: one car per look, taken in turn
    if ((look -= dt) <= 0 && units.length) { look = 0.12; const u = units[(turnOf = (turnOf + 1) % units.length)]; u.sight = sees(u, stars && hidden > 1.5 ? 75 : 120); if (u.sight && !stars && hold <= 0 && enabled && u.job === 'patrol' && game.driving && Math.abs(pl.speed) > SPEED_CAUGHT) crime(0.5, 1, `Tezlik ${Math.round(Math.abs(pl.speed) * 3.6)} km/soat, patrul koʻrdi`); }
    seen = units.some((u) => u.sight && u.job !== 'leave');
    if (ticket) waiting();
    if (stars && !bust && !ticket && hold <= 0) { chase += dt; if (me.sealed) { hidden = 0; mark(); } else if (seen) { hidden = 0; mark(); trail.add(p.x, p.z); if (chase > 45 && heat < 3) { heat = Math.min(3, heat + dt / 45); if (Math.floor(heat) > stars) crime(0, Math.floor(heat), 'Yordam chaqirildi, politsiya koʻpaydi'); } } else { hidden += dt; if (hidden < 1.5) { mark(); trail.add(p.x, p.z); } else if (hidden > HIDE[stars] + 1.5 && (gap(p, last) > 25 || hidden > HIDE[stars] * 2)) { clear(); game.say('Politsiyadan qochib qutuldingiz', 4); } } if ((blockT -= dt) < 0) { blockT = strip ? 6 : 5; const had = strip; block(); if (strip && !had) blockT = 40; } }
    manage(dt); const night = game.time === 'day' ? 0 : game.time === 'evening' ? 0.5 : 1;
    for (const u of units) { const c = u.car, d = gap(c.position, camera.position); drive(u, dt); officer(u, dt); c.siren = u.job === 'chase' && stars > 0 && !bust && !c.wrecked && hold <= 0 && !ticket && !(u.man && d < 25); c.blocked = !u.sight; c.beacon(clock + u.slot * 0.31, (stars > 0 && u.job !== 'leave') || !!bust, night); if (u.night !== night) { u.night = night; c.lights(night > 0); } const far = d > 38; if (u.lod !== far) { u.lod = far; for (const o of c.fine) o.visible = !far; } }
    theft.step(dt, night); aimable(); ownFx?.update(dt); bumps(); spikes(dt); siren.step(dt, game.audio || game.car.audio?.ctx, cars, camera, game.quiet || !!bust && bust.t > 4); if (bust) busted(dt); if (frame % 6 === 0) showStars();
  }
  const theft = createTheft({ game, units, men, crime, arrest, onScreen, state: () => ({ stars, bust, clock, hold }) });
  let turnOf = 0; const vel = { x: 0, z: 0 };
  const dot = (g, x, y, r, c) => { g.beginPath(); g.arc(x, y, r, 0, 7); g.fillStyle = c; g.strokeStyle = '#fff'; g.lineWidth = r * 0.45; g.fill(); g.stroke(); };
  function drawMini(g, X, Y, k) { if (stars && hidden > 1.5) { g.beginPath(); g.arc(X(last.x), Y(last.z), Math.min(60, (90 + hidden * 5) * 0.075), 0, 7); g.fillStyle = 'rgba(42,99,255,.28)'; g.fill(); } for (const u of units) if (!u.car.wrecked && u.job !== 'patrol') dot(g, X(u.car.position.x), Y(u.car.position.z), 3.4, u.job === 'leave' ? '#5b76b8' : Math.floor(clock * 3 + u.slot) % 2 ? '#d8322a' : '#1f55e0'); }

  // For multiplayer/cops.js, which shows my units to others and theirs to me. passOn(points, atLeast, text): I sit in a friend's car, the stars are theirs;
  // driver(): stars of whoever drives me; covered(): another player's patrol is here already
  const me = { units, fleet, passOn: null, driver: null, covered: null, hire: () => createOfficer({ THREE: T, GLTFLoader, clone, scene, city, base: game.base + 'character/' }),
    carjack: theft.carjack, stolen: theft.cars, arrest,
    // For bank/: sealed: the player is behind closed doors, nobody sees them and the stars stay; siege: places { x, z, heading } the cars drive to; gather(): they stand there at once
    sealed: false, siege: null, gather(places) { for (const [i, to] of (places || []).entries()) { if (cars.some((c) => gap(c.position, to) < 5)) continue; const u = units.find((q) => !q.man && !q.held && !q.car.wrecked && !q.set && gap(q.car.position, to) > 20 && !(places.some((o) => gap(o, q.car.position) < 5))) || (stars && pool.length && addUnit('chase') ? units.at(-1) : null); if (!u) return i; u.job = 'chase'; put(u, to, 0); } return places?.length || 0; }, onUse: theft.onUse, useHint: theft.useHint, step, drawMini, crime, clear, drawMap(g, X, Y) { for (const u of units) if (stars && !u.car.wrecked) dot(g, X(u.car.position.x), Y(u.car.position.z), 7, '#1f55e0'); },
    canTravel() { if (!stars && !bust) return true; game.say('Politsiya quvyapti, hozir boshqa joyga oʻtib boʻlmaydi', 3); return false; },
    onReset() { trail.clear(); for (const u of units) u.routeT = 0; },
    camera(dt) { if (!bust || bust.moved) return false; const p = game.player.position; bust.a += dt * 0.16; let r = 6.5; for (let k = 2; k < 6.6; k += 0.5) if (city.collide(p.x + Math.sin(bust.a) * k, p.z + Math.cos(bust.a) * k, 0.4, p.y + 1.5)) { r = k - 0.5; break; } camera.position.set(p.x + Math.sin(bust.a) * r, p.y + 2.6, p.z + Math.cos(bust.a) * r); camera.lookAt(p.x, p.y + 1, p.z); return true; },
    get locked() { return !!bust; }, get stars() { return stars; }, get wanted() { return stars; }, get chasing() { return stars > 0 && seen; }, get enabled() { return enabled; }, set enabled(v) { enabled = !!v; if (!v) { if (stars) clear(); for (const u of units) if (u.job === 'patrol') u.job = 'leave'; } }, get cars() { return units.map((u) => u.car); }, onArrest: null,
    debug: { units, trail, get nav() { return nav; }, get seen() { return seen; }, get hidden() { return hidden; }, get heat() { return heat; }, get strip() { return strip; }, get bust() { return bust; }, get ticket() { return ticket; }, get pool() { return pool; }, addUnit, men, siren, block },
    dispose() { dead = true; for (const m of targets) game.combat?.remove?.(m); theft.dispose(); ownFx?.dispose(); lift(); siren.dispose(); for (const u of [...units]) dropUnit(u); for (const c of pool) c.dispose(); for (const m of men) m.dispose(); fleet.dispose(); mat.dispose(); css.remove(); hud.remove(); panel.remove(); } };
  game.police = me; showStars(); return me;
}
