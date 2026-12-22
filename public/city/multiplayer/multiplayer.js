// Playing together: sends where I am, shows the other players, chat, the list of who is online.
// A game plugin (see plugins.json). On a page without a server it does nothing.
import { connect, findServer } from './net.js';
import { createGhosts, MODES } from './ghosts.js';
import { takeBlow, touch } from './contact.js';
import { createPanel } from './panel.js';

const r2 = (v) => Math.round(v * 100) / 100, r4 = (v) => Math.round(v * 1e4) / 1e4, within = (v, a, b) => Math.min(b, Math.max(a, v || 0));

export async function create({ THREE, GLTFLoader, clone, game, base }) {
  const url = clone && (await findServer()); if (!url) return {};
  const names = new Map(), where = new Map(); // id -> name; id -> { x, z, wanted }, for everybody in the city
  let me = null, line = null, placed = false, last = '', lastT = 0;
  const ghosts = await createGhosts({ THREE, GLTFLoader, clone, game, base });
  game.others = ghosts.people;
  const panel = createPanel({ game, base, onSay: (m) => line.send({ t: 'c', m }), onVisit: visit, people: () => [...names].map(([id, name]) => ({ id, name, ...where.get(id), here: where.has(id) })) });

  line = connect(url, (d) => {
    if (d.t === 's') { const now = performance.now(); for (const s of d.l) if (names.has(s[0])) ghosts.receive(s, names.get(s[0]), now); }
    else if (d.t === 'm') { where.clear(); for (const [id, x, z, wanted] of d.l) if (id !== me?.id) where.set(id, { x, z, wanted }); panel.refresh(); }
    else if (d.t === 'hi') { me = { id: d.id, name: d.name }; last = ''; clear(); for (const [id, name] of d.players) names.set(id, name); panel.online(me.name); }
    else if (d.t === 'join') { names.set(d.id, d.name); panel.note(`${d.name} shaharga kirdi`); panel.refresh(); }
    else if (d.t === 'left') { const n = names.get(d.id); names.delete(d.id); where.delete(d.id); ghosts.remove(d.id); if (n) panel.note(`${n} chiqib ketdi`); panel.refresh(); }
    else if (d.t === 'c') panel.said(d.id === me?.id ? me.name : names.get(d.id) || '?', d.m, d.id === me?.id);
    else if (d.t === 'shot') { const g = ghosts.list.get(d.id); if (g?.ok) game.combat?.playShot?.(g.person, d); }
    else if (d.t === 'hit') struck(d);
    else if (d.t === 'dent') dented(d);
    else if (d.t === 'punch') { const g = ghosts.list.get(d.id); if (g?.ok) game.combat?.playPunch?.(g.person); }
    else if (d.t === 'bump') { if (game.started && game.car) takeBlow(game.car, ghosts.list.get(d.id)?.car, d); }
    else if (d.t === 'slow') panel.note('Juda tez yozyapsiz, biroz kuting');
    else if (d.t === 'off') { me = null; clear(); panel.offline(d.full); }
  });
  function clear() { for (const id of [...ghosts.list.keys()]) ghosts.remove(id); names.clear(); where.clear(); }

  // ---------- weapons, when the combat plugin is there. The one who is hit decides what it does to them.
  let fights = null, safe = 0, pellets = null; const PUSH = { fists: 72, bat: 190 };
  function arms() {
    const c = game.combat; if (fights || !c?.on || !c.player) return; fights = c; const mine = (e) => e.by === game.hero, punch = c.player.punch;
    c.player.punch = (...a) => { const ok = punch(...a); if (ok) line.send({ t: 'punch' }); return ok; };
    c.on('shot', (e) => mine(e) && line.send({ t: 'shot', weapon: e.weapon, origin: [...e.origin].map(r2), direction: [...e.direction].map(r4), seed: e.seed | 0 }));
    c.on('hit', (e) => mine(e) && landed(e)); c.on('melee', (e) => mine(e) && landed(e));
  }
  function landed(e) { // all pellets of one shotgun blast travel as one message for each target
    const t = e.target; if (!t?.remote) return; if (!pellets) { pellets = new Map(); queueMicrotask(() => { for (const m of pellets.values()) line.send(m); pellets = null; }); }
    if (e.kind === 'person') { const m = pellets.get(t); if (m) m.damage = Math.min(100, m.damage + e.damage); else pellets.set(t, { t: 'hit', to: t.playerId, region: e.region, damage: Math.min(100, Math.max(0, e.damage)), weapon: e.weapon }); }
    else if (e.position) { const m = pellets.get(t); if (m) m.n++; else { t.object.updateMatrixWorld(); pellets.set(t, { t: 'dent', to: t.playerId, weapon: e.weapon, at: t.object.worldToLocal(e.position.clone()).toArray().map(r2), n: 1 }); } }
  }
  function struck(d) {
    const h = game.hero, w = game.combat?.WEAPONS?.[d.weapon]; if (!h?.alive || h.car || performance.now() < safe) return; const dir = new THREE.Vector3(...d.dir), y = { head: 1.65, torso: 1.2 }[d.region] ?? 0.6, weak = w?.melee && h.health < 45 && Math.random() < 0.45;
    h.hit({ impulse: dir.clone().multiplyScalar(weak ? 185 : PUSH[d.weapon] ?? w?.push ?? 40), point: h.position.clone().add(new THREE.Vector3(0, y, 0)), damage: d.damage });
    if (h.alive && !w?.melee && h.mode === 'move' && h.health < 22) h.knockDown(dir.multiplyScalar(1.2));
    if (!h.alive) panel.note(`${names.get(d.id) || 'Kimdir'} sizni yiqitdi`);
  }
  function dented(d) { // on my own car, wherever it stands
    const c = game.car, w = game.combat?.WEAPONS?.[d.weapon]; if (!c?.object || performance.now() < safe) return; c.object.updateMatrixWorld(); const point = c.object.localToWorld(new THREE.Vector3(...d.at));
    if (w?.melee) c.damage?.(0.05); else for (let i = 0; i < d.n; i++) if (c.shot) c.shot({ point, joules: w?.joules || 500 }); else c.damage?.(0.04);
  }

  // ---------- what I am doing
  function state() {
    const h = game.hero, c = game.car, p = (h || c).position, P = c.physics, q = c.object.quaternion, v = c.velocity;
    const bits = (!h || h.alive ? 1 : 0) | (h && !h.grounded && h.mode === 'move' ? 2 : 0), seated = !h || h.mode === 'seat', stop = P ? P.brake > 0.03 || (P.hold && P.throttle < 0.03) : false;
    return {
      p: [r2(p.x), r2(p.y), r2(p.z), r2(Math.atan2(Math.sin((h || c).heading), Math.cos((h || c).heading))), r2(within(h ? h.speed : 0, -50, 50)), h ? Math.max(0, MODES.indexOf(h.mode)) : 3, Math.round(within(h ? h.health : 100, 0, 100)), bits],
      c: v && [/^[a-z][a-z0-9-]{0,19}$/.test(c.object.name) ? c.object.name : 'cobalt', paint(c), r2(c.position.x), r2(c.position.y), r2(c.position.z), r4(q.x), r4(q.y), r4(q.z), r4(q.w), r2(v.x), r2(v.y), r2(v.z), r2(within(c.steer, -1, 1)), Math.round(within(c.health ?? 100, 0, 100)),
        (c.burning ? 1 : 0) | (c.wrecked ? 2 : 0) | (seated && game.keys.horn ? 4 : 0) | (seated && stop ? 8 : 0) | (seated && P?.engineOn !== false ? 16 : 0)],
      w: Math.round(within(game.police?.wanted, 0, 5)), b: game.combat?.state?.() ?? null,
    };
  }
  const paint = (c) => { if (!c.color) return null; const s = '#' + new THREE.Color(c.color).getHexString(); return /^#[0-9a-f]{6}$/.test(s) ? s : null; };
  const ticker = setInterval(() => { // on a timer, so others still see me while my map is open
    if (!me || !game.started || !game.car) return; const s = state(), key = JSON.stringify(s), now = performance.now(); if (key === last && now - lastT < 1000) return; last = key; lastT = now; line.send({ t: 's', k: Math.round(now), ...s });
  }, 1000 / 15);

  // ---------- everybody starts at the same spot, and "go to" lands next to somebody: move to a free place along the street
  let rest = null; // where I was put, until I move or some seconds pass: { t, x, z, next }
  function put(x, z, heading) {
    const car = game.car, hero = game.hero, s = Math.sin(heading), c = Math.cos(heading); car.reset(x, z, heading); car.lights?.(game.time !== 'day'); if (!hero) return;
    const [X, Z] = beside(x, z, s, c); hero.position.set(X, game.city.heightAt(X, Z, 1) || 0, Z); hero.heading = heading;
  }
  const beside = (x, z, s, c) => [x - c * 2.4 - s * 1.6, z + s * 2.4 - c * 1.6]; // the driver's side of a car
  function spread() {
    const car = game.car, hero = game.hero, city = game.city; if (!car?.reset || (hero && hero.car)) return;
    const others = [...where.values(), ...[...ghosts.list.values()].flatMap((g) => (g.car ? [g.car.position, g] : [g]))], free = (x, z) => others.every((o) => Math.hypot(o.x - x, o.z - z) > 7.5);
    const h = car.heading, S = Math.sin(h), C = Math.cos(h), x0 = car.position.x, z0 = car.position.z, first = Math.floor(Math.random() * 3); if (free(x0, z0)) return;
    for (let i = 1; i < 26; i++) { const n = i + first, d = 8 * Math.ceil(n / 2) * (n % 2 ? 1 : -1), r = city.nearestRoad(x0 + S * d, z0 + C * d, 1); if (r && r.dist < 12 && free(r.x, r.z)) return put(r.x, r.z, r.heading); }
    // no street close by, for example in a car park: any open ground around, not behind a wall and not on a road
    const open = (x, z) => { const road = city.roadAt(x, z); if (road && road.dist < road.width / 2 + 1.5) return false; for (const d of [-1.6, 0, 1.6]) if (city.collide(x + S * d, z + C * d, 1.3)) return false; if (city.collide(...beside(x, z, S, C), 0.4)) return false;
      const n = Math.ceil(Math.hypot(x - x0, z - z0)); for (let i = 1; i < n; i++) if (city.collide(x0 + (x - x0) * i / n, z0 + (z - z0) * i / n, 0.3)) return false; return game.cars.every((o) => o === car || Math.hypot(o.position.x - x, o.position.z - z) > 4.5); };
    const spots = []; for (let a = -5; a <= 5; a++) for (let b = -5; b <= 5; b++) if (a || b) spots.push([a * 4, b * 8, Math.hypot(a * 4, b * 8) + Math.random() * 6]);
    for (const [a, b] of spots.sort((p, q) => p[2] - q[2])) { const x = x0 + C * a + S * b, z = z0 - S * a + C * b; if (free(x, z) && open(x, z)) return put(x, z, h); }
  }
  // two people who start in the same second do not know about each other yet: the later one moves again
  function settle(now) {
    const p = game.hero?.position, c = game.car?.position; if (!rest || !p || !c) return; if (now > rest.t + 12000 || game.hero.mode !== 'move' || Math.hypot(p.x - rest.x, p.z - rest.z) > 1.5) { rest = null; return; }
    if (now < rest.next || !me) return; for (const g of ghosts.list.values()) if (g.id < me.id && [p, c].some((m) => Math.hypot(g.x - m.x, g.z - m.z) < 5 || (g.car && Math.hypot(g.car.position.x - m.x, g.car.position.z - m.z) < 5))) { spread(); Object.assign(rest, { x: p.x, z: p.z, next: now + 500 }); return; }
  }
  function visit(id) { const p = where.get(id); if (!p) return; if (game.plugins.some((q) => q.canTravel?.() === false)) return game.say('Avval missiyani tugating'); if (game.hero && !game.hero.alive) return; game.travel(p.x, p.z); }

  const renamed = () => line.again(); addEventListener('tg-account', renamed);
  const dots = (g, X, Y, r, label) => { for (const [id, p] of where) { const q = ghosts.list.get(id) || p, x = X(q.x), y = Y(q.z); g.beginPath(); g.arc(x, y, r, 0, 7); g.fillStyle = '#7b3fe4'; g.strokeStyle = '#fff'; g.lineWidth = r / 3; g.fill(); g.stroke(); if (label) { g.font = '600 14px "Golos Text", sans-serif'; g.textAlign = 'center'; g.lineWidth = 4; g.strokeStyle = 'rgba(255,250,238,.9)'; g.lineJoin = 'round'; g.strokeText(names.get(id) || '', x, y - 13); g.fillStyle = '#4b1fa6'; g.fillText(names.get(id) || '', x, y - 13); } } };
  return {
    ghosts, get me() { return me; }, names, where, line,
    step(dt) {
      arms(); if (!placed) { placed = true; const now = performance.now(); safe = now + 5000; spread(); const p = game.hero?.position; rest = p && !game.hero.car ? { t: now, x: p.x, z: p.z, next: now + 300 } : null; } settle(performance.now()); ghosts.step(dt, performance.now()); const car = game.car, hero = game.hero;
      for (const g of ghosts.list.values()) {
        if (g.car && car.physics && !rest) { const blow = touch(car, g.car, dt, me?.id < g.id); if (blow) line.send({ t: 'bump', to: g.id, ...blow }); }
        if (hero && hero.mode === 'move' && g.person.mode === 'move') { const dx = hero.position.x - g.person.position.x, dz = hero.position.z - g.person.position.z, d = Math.hypot(dx, dz); if (d < 0.5 && d > 0.01 && Math.abs(hero.position.y - g.person.position.y) < 1.5) { hero.position.x += dx / d * (0.5 - d); hero.position.z += dz / d * (0.5 - d); } }
      }
    },
    onReset() { placed = false; },
    drawMini(g, X, Y, k) { dots(g, X, Y, 9 / k); }, drawMap(g, X, Y) { dots(g, X, Y, 7, true); },
    dispose() { clearInterval(ticker); removeEventListener('tg-account', renamed); line.stop(); ghosts.dispose(); panel.dispose(); },
  };
}
