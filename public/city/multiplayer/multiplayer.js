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
    else if (d.t === 'bump') { if (game.started && game.car) takeBlow(game.car, ghosts.list.get(d.id)?.car, d); }
    else if (d.t === 'slow') panel.note('Juda tez yozyapsiz, biroz kuting');
    else if (d.t === 'off') { me = null; clear(); panel.offline(d.full); }
  });
  function clear() { for (const id of [...ghosts.list.keys()]) ghosts.remove(id); names.clear(); where.clear(); }

  // ---------- weapons, when the combat plugin is there. The one who is hit decides what it does to them.
  let fights = null, safe = 0;
  function arms() {
    if (fights || !game.combat?.on) return; fights = game.combat;
    fights.on('shot', (e) => line.send({ t: 'shot', weapon: e.weapon, origin: [...e.origin].map(r2), direction: [...e.direction].map(r4), seed: e.seed | 0 }));
    fights.on('hit', (e) => { if (e.target?.remote) line.send({ t: 'hit', to: e.target.playerId, region: e.region, damage: Math.min(100, Math.max(0, e.damage)), weapon: e.weapon }); });
  }
  function struck(d) {
    const h = game.hero; if (!h?.alive || h.car || performance.now() < safe) return; const dir = new THREE.Vector3(...d.dir), y = { head: 1.65, torso: 1.2 }[d.region] ?? 0.6;
    h.hit({ impulse: dir.clone().multiplyScalar(60 + d.damage * 2), point: h.position.clone().add(new THREE.Vector3(0, y, 0)), damage: d.damage });
    if (!h.alive) panel.note(`${names.get(d.id) || 'Kimdir'} sizni yiqitdi`);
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
  function spread() {
    const car = game.car, hero = game.hero; if (!car?.reset || (hero && hero.car)) return; const others = [...where.values(), ...[...ghosts.list.values()].flatMap((g) => (g.car ? [g.car.position, g] : [g]))], free = (x, z) => others.every((o) => Math.hypot(o.x - x, o.z - z) > 7.5);
    if (free(car.position.x, car.position.z)) return; const h = car.heading, x0 = car.position.x, z0 = car.position.z, first = Math.floor(Math.random() * 3);
    for (let i = 1; i < 26; i++) { const n = i + first, d = 8 * Math.ceil(n / 2) * (n % 2 ? 1 : -1), r = game.city.nearestRoad(x0 + Math.sin(h) * d, z0 + Math.cos(h) * d, 1); if (!r || r.dist > 12 || !free(r.x, r.z)) continue;
      car.reset(r.x, r.z, r.heading); car.lights?.(game.time !== 'day'); if (hero) { const s = Math.sin(r.heading), c = Math.cos(r.heading), x = r.x - c * 2.4 - s * 1.6, z = r.z + s * 2.4 - c * 1.6; hero.position.set(x, game.city.heightAt(x, z, 1) || 0, z); hero.heading = r.heading; } return; }
  }
  function visit(id) { const p = where.get(id); if (!p) return; if (game.plugins.some((q) => q.canTravel?.() === false)) return game.say('Avval missiyani tugating'); if (game.hero && !game.hero.alive) return; game.travel(p.x, p.z); }

  const renamed = () => line.again(); addEventListener('tg-account', renamed);
  const dots = (g, X, Y, r, label) => { for (const [id, p] of where) { const q = ghosts.list.get(id) || p, x = X(q.x), y = Y(q.z); g.beginPath(); g.arc(x, y, r, 0, 7); g.fillStyle = '#7b3fe4'; g.strokeStyle = '#fff'; g.lineWidth = r / 3; g.fill(); g.stroke(); if (label) { g.font = '600 14px "Golos Text", sans-serif'; g.textAlign = 'center'; g.lineWidth = 4; g.strokeStyle = 'rgba(255,250,238,.9)'; g.lineJoin = 'round'; g.strokeText(names.get(id) || '', x, y - 13); g.fillStyle = '#4b1fa6'; g.fillText(names.get(id) || '', x, y - 13); } } };
  return {
    ghosts, get me() { return me; }, names, where, line,
    step(dt) {
      arms(); if (!placed) { placed = true; safe = performance.now() + 5000; spread(); } ghosts.step(dt, performance.now()); const car = game.car, hero = game.hero;
      for (const g of ghosts.list.values()) {
        if (g.car && car.physics) { const blow = touch(car, g.car, dt); if (blow) line.send({ t: 'bump', to: g.id, ...blow }); }
        if (hero && hero.mode === 'move' && g.person.mode === 'move') { const dx = hero.position.x - g.person.position.x, dz = hero.position.z - g.person.position.z, d = Math.hypot(dx, dz); if (d < 0.5 && d > 0.01 && Math.abs(hero.position.y - g.person.position.y) < 1.5) { hero.position.x += dx / d * (0.5 - d); hero.position.z += dz / d * (0.5 - d); } }
      }
    },
    onReset() { placed = false; },
    drawMini(g, X, Y, k) { dots(g, X, Y, 9 / k); }, drawMap(g, X, Y) { dots(g, X, Y, 7, true); },
    dispose() { clearInterval(ticker); removeEventListener('tg-account', renamed); line.stop(); ghosts.dispose(); panel.dispose(); },
  };
}
