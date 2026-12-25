// Playing together: sends where I am, shows the other players, chat, the list of who is online.
// A game plugin (see plugins.json). On a page without a server it does nothing.
import { connect, findServer } from './net.js';
import { createGhosts, MODES } from './ghosts.js';
import { takeBlow, touch } from './contact.js';
import { createPanel } from './panel.js';
import { createOnline } from './online.js';
import { createPeers } from './peers.js';
import { createVoice } from './voice.js';
import { createRide } from './ride.js';
import { createCops } from './cops.js';
import { createAid } from './medics.js';
import { createShare, shareCrowd, shareSky, shareTraffic } from './share.js';

const r2 = (v) => Math.round(v * 100) / 100, r4 = (v) => Math.round(v * 1e4) / 1e4, within = (v, a, b) => Math.min(b, Math.max(a, v || 0));

export async function create({ THREE, GLTFLoader, clone, game, base }) {
  const url = clone && (await findServer()); if (!url) return {};
  const names = new Map(), where = new Map(); // id -> name; id -> { x, z, wanted }, for everybody in the city
  let me = null, line = null, placed = false, last = '', lastT = 0;
  const ghosts = await createGhosts({ THREE, GLTFLoader, clone, game, base, mine: () => me?.id, look: (id) => { const l = game.online?.players.get(id)?.tag?.l; return typeof l === 'string' ? l : null; } });
  game.others = ghosts.people; const online = createOnline({ self: () => me, line: () => line }); game.online = online; online.listen({ tags: () => ghosts.dress() }); let looks = null;
  const wear = () => { const w = game.wardrobe; if (!w || looks) return; const tell = (v) => online.mark('l', v.look + (v.hat === false ? '-' : '')); tell(w.value); looks = w.onChange(tell); };
  const together = (id) => game.modes?.together?.(id) !== false; // a match is a city of its own: its players and the others do not meet
  const panel = createPanel({ game, base, onSay: (m) => line.send({ t: 'c', m }), onVisit: visit, people: () => [...names].map(([id, name]) => ({ id, name, ...where.get(id), here: where.has(id) && together(id) })) });

  const peers = createPeers({ online, ice: await fetch(new URL('/api/live', document.baseURI)).then((r) => r.json()).then((d) => d.ice || undefined, () => undefined) });
  const voice = createVoice({ game, peers, online, together, place: (id) => ghosts.list.get(id) || where.get(id) || null }); game.voiceChat = voice;
  const ride = createRide({ THREE, game, ghosts, online, names });
  // everybody in my world with their place, and one city shared with them
  const world = new Map(), around = () => { world.clear(); for (const [id, p] of where) if (together(id)) world.set(id, ghosts.list.get(id) || p); for (const [id, g] of ghosts.list) if (!world.has(id)) world.set(id, g); return world; };
  const share = createShare({ online, peers, me: () => me?.id, players: () => world, position: () => (game.player || game.car).position }); peers.hooks.message = share.message; let streets = null, walkers = null, cops = null, aid = null; const sky = shareSky({ game, online });
  function shareCity(dt) { around(); const t = game.traffic?.traffic; if (t?.guest && t !== streets?.of) { streets?.stop(); streets = { of: t, ...shareTraffic({ share, traffic: t, types: t.fleet.types, riders: () => game.couriers?.riders, player: { me: () => me?.id, linked: peers.up } }) }; }
    const c = game.crowd; if (c?.looks && c !== walkers?.of) { walkers?.stop(); walkers = { of: c, ...shareCrowd({ share, crowd: c, player: { at: () => game.player.position, linked: peers.up } }) }; } sky.step(dt, !!me && world.size > 0); if (game.police?.fleet && !cops) cops = createCops({ THREE, game, ghosts, online, share, me: () => me?.id }); cops?.step(dt); if (game.medics?.hire && !aid) aid = createAid({ THREE, game, ghosts, online, share }); aid?.step(dt); if (me) share.step(dt); }
  const hide = () => { if (document.hidden) share.leave(); }; document.addEventListener('visibilitychange', hide);
  const lines = setInterval(() => { if (!me || !game.started) return; const p = game.player.position, ids = voice.wants(); if (game.modes?.match) for (const p of game.modes.match.players) if (p.id !== me.id) ids.add(p.id); [...world].map(([id, q]) => [id, Math.hypot(q.x - p.x, q.z - p.z)]).filter(([, d]) => d < 320).sort((a, b) => a[1] - b[1]).slice(0, 8).forEach(([id]) => ids.add(id)); peers.want(ids); }, 500);
  const keyed = (e) => { if (e.code === 'KeyN' && !e.repeat && game.started && !/INPUT|TEXTAREA|SELECT/.test(e.target?.tagName)) { const was = voice.live; voice.toggle().then((on) => { if (on || was) game.say(on ? 'Mikrofon yoqildi' : 'Mikrofon oʻchirildi'); }); }; }; addEventListener('keydown', keyed);

  line = connect(url, (d) => {
    if (d.t === 's') { const now = performance.now(); for (const s of d.l) if (names.has(s[0]) && together(s[0])) ghosts.receive(s, names.get(s[0]), now); }
    else if (d.t === 'm') { where.clear(); for (const [id, x, z, wanted] of d.l) if (id !== me?.id) where.set(id, { x, z, wanted }); panel.refresh(); }
    else if (d.t === 'hi') { // the same id again: only the line is new, so everybody I see stays where they are
      const same = me?.id === d.id, here = new Map(d.players); me = { id: d.id, name: d.name }; last = '';
      if (same) { for (const id of [...names.keys()]) if (!here.has(id)) { names.delete(id); where.delete(id); ghosts.remove(id); } } else clear();
      for (const [id, name] of here) names.set(id, name); online.hello(d.players, same); if (same) panel.refresh(); else panel.online(me.name);
    }
    else if (d.t === 'join') { const known = names.has(d.id); names.set(d.id, d.name); online.came(d.id, d.name); if (!known && !d.quiet) panel.note(`${d.name} shaharga kirdi`); panel.refresh(); }
    else if (d.t === 'left') { const n = names.get(d.id); names.delete(d.id); where.delete(d.id); ghosts.remove(d.id); online.gone(d.id); if (n) panel.note(`${n} chiqib ketdi`); panel.refresh(); }
    else if (d.t === 'c') panel.said(d.id === me?.id ? me.name : names.get(d.id) || '?', d.m, d.id === me?.id);
    else if (d.t === 'shot') { const g = ghosts.list.get(d.id); if (g?.ok) game.combat?.playShot?.(g.person, d); }
    else if (d.t === 'hit') struck(d);
    else if (d.t === 'dent') dented(d);
    else if (d.t === 'from') online.message(d.id, d.d);
    else if (d.t === 'tag') online.tagged(d.id, d.v);
    else if (d.t === 'time') online.clock(d);
    else if (d.t === 'throw') { const g = ghosts.list.get(d.id); if (g?.ok) game.combat?.playThrow?.(g.person, d); }
    else if (d.t === 'punch') { const g = ghosts.list.get(d.id); if (g?.ok) game.combat?.playPunch?.(g.person); }
    else if (d.t === 'bump') { if (game.started && game.car) takeBlow(game.car, ghosts.list.get(d.id)?.car, d); }
    else if (d.t === 'slow') panel.note('Juda tez yozyapsiz, biroz kuting');
    else if (d.t === 'off') { me = null; clear(); online.lost(); panel.offline(d.full); }
  });
  function clear() { for (const id of [...ghosts.list.keys()]) ghosts.remove(id); names.clear(); where.clear(); }

  // ---------- weapons, when the combat plugin is there. The one who is hit decides what it does to them.
  let fights = null, safe = 0, pellets = null; const PUSH = { fists: 72, bat: 190 };
  function arms() {
    const c = game.combat; if (fights || !c?.on || !c.player) return; fights = c; const mine = (e) => e.by === game.hero, punch = c.player.punch;
    c.player.punch = (...a) => { const ok = punch(...a); if (ok) line.send({ t: 'punch' }); return ok; };
    c.on('shot', (e) => mine(e) && line.send({ t: 'shot', weapon: e.weapon, origin: [...e.origin].map(r2), direction: [...e.direction].map(r4), seed: e.seed | 0 }));
    c.on('throw', (e) => mine(e) && line.send({ t: 'throw', weapon: e.weapon, origin: [...e.origin].map(r2), velocity: [...e.velocity].map(r2), fuse: r2(e.fuse), seed: e.seed | 0 }));
    c.on('hit', (e) => mine(e) && landed(e)); c.on('melee', (e) => mine(e) && landed(e));
  }
  function landed(e) { // all pellets of one shotgun blast travel as one message for each target
    const t = e.target; if (!t?.remote) return; if (typeof t.playerId !== 'number') return void t.struck?.(e); if (!pellets) { pellets = new Map(); queueMicrotask(() => { for (const m of pellets.values()) line.send(m); pellets = null; }); }
    if (e.kind === 'person') { const m = pellets.get(t); if (m) m.damage = Math.min(100, m.damage + e.damage); else pellets.set(t, { t: 'hit', to: t.playerId, region: e.region, damage: Math.min(100, Math.max(0, e.damage)), weapon: e.weapon }); }
    else if (e.position) { const m = pellets.get(t); if (m) m.n++; else { t.object.updateMatrixWorld(); pellets.set(t, { t: 'dent', to: t.playerId, weapon: e.weapon, at: t.object.worldToLocal(e.position.clone()).toArray().map(r2), n: 1 }); } }
  }
  function struck(d) {
    const h = game.hero, w = game.combat?.WEAPONS?.[d.weapon]; if (!h?.alive || performance.now() < safe || game.modes?.allowed?.(d.id, me?.id) === false) return; const dir = new THREE.Vector3(...d.dir), y = { head: 1.65, torso: 1.2 }[d.region] ?? 0.6, weak = w?.melee && h.health < 45 && Math.random() < 0.45;
    let damage = d.damage; const wound = game.combat?.wound; if (wound) damage = wound(h, { damage, region: d.region, weapon: d.weapon, dir, melee: !!w?.melee }); // armour and helmet count
    else if (h.car) h.hurt(damage, d.region, dir.clone());
    if (!h.car) h.hit({ impulse: dir.clone().multiplyScalar(weak ? 185 : PUSH[d.weapon] ?? w?.push ?? 40), point: h.position.clone().add(new THREE.Vector3(0, y, 0)), damage: wound ? 0 : damage });
    if (h.alive && !h.car && !w?.melee && h.mode === 'move' && h.health < 22) h.knockDown(dir.multiplyScalar(1.2));
    game.modes?.hurt?.({ by: d.id, weapon: d.weapon, region: d.region, damage, killed: !h.alive });
    if (!h.alive && !game.modes?.match) panel.note(`${names.get(d.id) || 'Kimdir'} sizni yiqitdi`);
  }
  function dented(d) { // on my own car, wherever it stands
    const c = game.car, w = game.combat?.WEAPONS?.[d.weapon]; if (!c?.object || c.away || performance.now() < safe || game.modes?.allowed?.(d.id, me?.id) === false) return; c.object.updateMatrixWorld(); const point = c.object.localToWorld(new THREE.Vector3(...d.at));
    if (w?.melee) c.damage?.(0.05); else for (let i = 0; i < d.n; i++) if (c.shot) c.shot({ point, joules: w?.joules || 500 }); else c.damage?.(0.04);
  }

  // ---------- what I am doing
  function state() {
    const h = game.hero, c = game.car, p = (h || c).position, P = c.physics, q = c.object.quaternion, v = c.velocity;
    const bits = (!h || h.alive ? 1 : 0) | (h && !h.grounded && h.mode === 'move' ? 2 : 0), seated = !h || h.mode === 'seat', stop = P ? P.brake > 0.03 || (P.hold && P.throttle < 0.03) : false;
    return {
      p: [r2(p.x), r2(p.y), r2(p.z), r2(Math.atan2(Math.sin((h || c).heading), Math.cos((h || c).heading))), r2(within(h ? h.speed : 0, -50, 50)), h ? Math.max(0, MODES.indexOf(h.mode)) : 3, Math.round(within(h ? h.health : 100, 0, 100)), bits],
      c: c.away ? null : v && [!c.police && /^[a-z][a-z0-9-]{0,19}$/.test(c.object.name) ? c.object.name : 'cobalt', paint(c), r2(c.position.x), r2(c.position.y), r2(c.position.z), r4(q.x), r4(q.y), r4(q.z), r4(q.w), r2(v.x), r2(v.y), r2(v.z), r2(within(c.steer, -1, 1)), Math.round(within(c.health ?? 100, 0, 100)),
        (c.burning ? 1 : 0) | (c.wrecked ? 2 : 0) | (seated && game.keys.horn ? 4 : 0) | (seated && stop ? 8 : 0) | (seated && P?.engineOn !== false ? 16 : 0) | (c.police && c.wail ? 32 : 0)],
      w: Math.round(within(game.police?.wanted, 0, 5)), b: game.combat?.state?.() ?? null, r: ride.seat,
    };
  }
  const paint = (c) => { if (c.police) return '#fbfbfa/ppx'; /* a stolen police car, see ghosts.js */ if (typeof c.look === 'string' && /^#[0-9a-f]{6}(\/[0-9a-zA-Z]{1,24})?$/.test(c.look)) return c.look; if (!c.color) return null; const s = '#' + new THREE.Color(c.color).getHexString(); return /^#[0-9a-f]{6}$/.test(s) ? s : null; };
  // Nobody within sight: the others only need my place for their map, once a second.
  const company = () => { const p = (game.hero || game.car).position; const far = game.modes?.match ? 1500 : 600; for (const o of where.values()) if (Math.hypot(o.x - p.x, o.z - p.z) < far) return true; return ghosts.list.size > 0; };
  const ticker = setInterval(() => { // on a timer, so others still see me while my map is open
    if (!me || !game.started || !game.car) return; const s = state(), key = JSON.stringify(s), now = performance.now(); if (now - lastT < (key === last || !company() ? 990 : 0)) return; last = key; lastT = now; line.send({ t: 's', k: Math.round(now), ...s });
  }, 1000 / 15);

  // ---------- everybody starts at the same spot, and "go to" lands next to somebody: move to a place where nobody
  // stands in the way of anybody driving off
  let rest = null; // where I was put, until I move or some seconds pass: { t, x, z, next, elders }
  const WIDE = 3.9, AHEAD = [100, 45, 20], beside = (x, z, s, c) => [x - c * 2.4 - s * 1.6, z + s * 2.4 - c * 1.6]; // where the hero stands next to a car. WIDE: between the middles of two cars side by side, so both doors open
  function put(x, z, heading) {
    const car = game.car, hero = game.hero, s = Math.sin(heading), c = Math.cos(heading); car.reset(x, z, heading); car.lights?.(game.time !== 'day'); const going = hero?.mode === 'toCar'; if (!hero || (hero.car && !going)) return;
    const [X, Z] = beside(x, z, s, c); if (going) { hero.revive(X, Z, heading); hero.enter(car); return; } // was on the way to the door: goes to it where the car is now
    hero.position.set(X, game.city.heightAt(X, Z, 1) || 0, Z); hero.heading = heading;
  }
  // cars and people that belong to others; from the map list only the place is known, not which way the car stands
  const taken = () => [...[...where].filter(([id]) => !ghosts.list.has(id)).map(([, o]) => ({ x: o.x, z: o.z, wide: WIDE })), ...[...ghosts.list.values()].flatMap((g) => [...(g.car ? [{ x: g.car.position.x, z: g.car.position.z, h: g.car.heading, wide: WIDE }] : []), ...(g.car && g.person.car === g.car ? [] : [{ x: g.x, z: g.z, wide: 1.6 }])])];
  const inWay = (x, z, h, ox, oz, wide, far) => { const dx = ox - x, dz = oz - z, s = Math.sin(h), c = Math.cos(h), along = dx * s + dz * c; return along > -5.5 && along < far && Math.abs(dx * c - dz * s) < wide; };
  const wayFree = (list, x, z, h, far = AHEAD[1]) => { const [X, Z] = beside(x, z, Math.sin(h), Math.cos(h)); return list.every((o) => !inWay(x, z, h, o.x, o.z, o.wide, far) && (o.wide < 2 || (!inWay(o.x, o.z, o.h ?? h, x, z, WIDE, far) && !inWay(o.x, o.z, o.h ?? h, X, Z, 1.6, far)))); };
  const apart = (list, x, z) => list.every((o) => Math.hypot(o.x - x, o.z - z) > 7.5);
  // street cars parked at the kerb: they show up only some moments after I arrive, so settle() looks once more
  const kerb = (x, z, h) => { const s = Math.sin(h), c = Math.cos(h); return (game.traffic?.traffic?.parked?.near || []).some((o) => { const dx = o.position.x - x, dz = o.position.z - z, a = dx * s + dz * c, l = Math.abs(dx * c - dz * s); return (Math.abs(a) < 5.5 && l < 3.4) || (a > 0 && a < 14 && l < 2.2); }); };
  function spread(again = false) {
    const car = game.car, city = game.city, list = taken(); if (!car?.reset) return false;
    const h = car.heading, S = Math.sin(h), C = Math.cos(h), x0 = car.position.x, z0 = car.position.z; if (!again && wayFree(list, x0, z0, h)) return false;
    // trees and posts, which collide() leaves out: none under the car, close ahead of it or on either side: the hero stands on the right and walks round to the door on the left
    const bare = (x, z, s, c) => ![-1, 6].flatMap((d) => city.posts?.(x + s * d, z + c * d, 5) || []).some((o) => { const dx = o.x - x, dz = o.z - z, a = dx * s + dz * c, l = dx * c - dz * s, r = o.radius; return (a > -3 - r && a < 10 && Math.abs(l) < 1.3 + r) || (a > -3.5 - r && a < 2 + r && Math.abs(l) < 3 + r); });
    const door = (x, z, s, c) => [-2, 2].every((l) => [-2.6, -1.6, -0.6, 0.4].every((a) => !city.collide(x + c * l + s * a, z - s * l + c * a, 0.5)));
    const room = (x, z, h) => { const s = Math.sin(h), c = Math.cos(h); return !kerb(x, z, h) && bare(x, z, s, c) && door(x, z, s, c) && [-1.6, 0, 1.6].every((d) => !city.collide(x + s * d, z + c * d, 1.1)) && !city.collide(...beside(x, z, s, c), 0.4) && game.cars.every((o) => o === car || o.remote || (Math.hypot(o.position.x - x, o.position.z - z) > 4.5 && (o.traffic || !inWay(x, z, h, o.position.x, o.position.z, 2.3, 24)))); }; // nor behind something parked
    const spots = []; // along the street, in the lane where a car is put, the lane next to it, and at the kerb
    for (let d = -160; d <= 160; d += 8) {
      const r = city.nearestRoad(x0 + S * d, z0 + C * d, 1); if (!r || r.dist > 12) continue; const s = Math.sin(r.heading), c = Math.cos(r.heading), road = city.roadAt(r.x, r.z), half = road ? road.width / 2 - road.dist : 0;
const add = (side, cost) => spots.push([r.x - c * side, r.z + s * side, r.heading, Math.abs(d) + cost + (1 - Math.cos(r.heading - h)) * 60 + Math.random() * 6]);
      for (const out of half > 1 ? [2.8, 3.6, 4.8, 6, 7.5] : []) { const x = r.x - c * (half + out), z = r.z + s * (half + out), q = city.roadAt(x, z); if (q && q.dist < q.width / 2 + 2.7) continue; add(half + out, out); break; } // beside every road, so that no queue at a light stands at the door
      add(0, 60); if (half > 4.4) add(3.3, 60); // in a lane only when nothing else is free
    }
    spots.sort((a, b) => a[3] - b[3]); let at = null; for (const far of AHEAD) at ??= spots.find(([x, z, h]) => wayFree(list, x, z, h, far) && room(x, z, h));
    if (!at && !spots.length) { // no street close by, for example in a car park: any open ground around, not behind a wall and not on a road
      const open = (x, z) => { const road = city.roadAt(x, z); if ((road && road.dist < road.width / 2 + 1.5) || !room(x, z, h)) return false; const n = Math.ceil(Math.hypot(x - x0, z - z0)); for (let i = 1; i < n; i++) if (city.collide(x0 + (x - x0) * i / n, z0 + (z - z0) * i / n, 0.3)) return false; return true; };
      for (let a = -7; a <= 7; a++) for (let b = -5; b <= 5; b++) if (a || b) { const x = x0 + C * a * 4 + S * b * 8, z = z0 - S * a * 4 + C * b * 8; spots.push([x, z, h, Math.hypot(a * 4, b * 8) + Math.random() * 6]); }
      spots.sort((a, b) => a[3] - b[3]); at = spots.find(([x, z]) => wayFree(list, x, z, h) && open(x, z)) || (apart(list, x0, z0) ? null : spots.find(([x, z]) => apart(list, x, z) && open(x, z)));
    } else if (!at && !apart(list, x0, z0)) at = spots.find(([x, z, h]) => apart(list, x, z) && room(x, z, h)); // crowded: at least not inside each other
    if (!at) return false; put(at[0], at[1], at[2]); return true;
  }
  function arrive(now) { if (game.modes?.match) { safe = 0; rest = null; return; } spread(); const p = game.hero?.position; rest = p ? { t: now, x: p.x, z: p.z, cx: game.car.position.x, cz: game.car.position.z, next: now + 250, elders: new Set(where.keys()) } : null; }
  // people who start in the same second do not know about each other yet: once they do, the later one moves again
  function settle(now) {
    const p = game.hero?.position, car = game.car; if (!rest || !p || !car) return; const mode = game.hero.mode, moved = mode === 'move' ? Math.hypot(p.x - rest.x, p.z - rest.z) > 1.5 : Math.hypot(car.position.x - rest.cx, car.position.z - rest.cz) > 4; // two cars put into one place push each other apart, that is not driving off
    if (now > rest.t + 12000 || !/^(move|toCar|enter|seat)$/.test(mode) || moved) { rest = null; return; } if (mode === 'enter') return;
    if (now < rest.next || now > rest.t + 8000 || !me) return; rest.next = now + 500; const h = car.heading, x = car.position.x, z = car.position.z;
    const first = [...ghosts.list.values()].filter((g) => (g.id < me.id || rest.elders.has(g.id)) && g.car && Math.abs(g.car.speed) < 0.5).map((g) => ({ x: g.car.position.x, z: g.car.position.z, h: g.car.heading, wide: WIDE }));
    const shut = /^(move|toCar)$/.test(mode) && kerb(x, z, h); if ((shut || !wayFree(first, x, z, h)) && spread(shut)) Object.assign(rest, { x: p.x, z: p.z, cx: car.position.x, cz: car.position.z });
  }
  function visit(id) { const p = where.get(id); if (!p) return; if (game.plugins.some((q) => q.canTravel?.() === false)) return game.say('Avval missiyani tugating'); if (game.hero && !game.hero.alive) return; game.travel(p.x, p.z); }

  const renamed = () => line.again(); addEventListener('tg-account', renamed);
  const dots = (g, X, Y, r, label) => { for (const [id, p] of where) { if (!together(id) || game.modes?.shows?.(id) === false) continue; const q = ghosts.list.get(id) || p, x = X(q.x), y = Y(q.z); g.beginPath(); g.arc(x, y, r, 0, 7); g.fillStyle = '#7b3fe4'; g.strokeStyle = '#fff'; g.lineWidth = r / 3; g.fill(); g.stroke(); if (label) { g.font = '600 14px "Golos Text", sans-serif'; g.textAlign = 'center'; g.lineWidth = 4; g.strokeStyle = 'rgba(255,250,238,.9)'; g.lineJoin = 'round'; g.strokeText(names.get(id) || '', x, y - 13); g.fillStyle = '#4b1fa6'; g.fillText(names.get(id) || '', x, y - 13); } } };
  return {
    ghosts, share, peers, get cops() { return cops; }, get aid() { return aid; }, get me() { return me; }, names, where, line,
    step(dt) {
      arms(); wear(); if (!placed) { placed = true; const now = performance.now(); safe = now + 5000; arrive(now); } settle(performance.now()); for (const id of [...ghosts.list.keys()]) if (!together(id)) ghosts.remove(id); ghosts.step(dt, performance.now()); voice.step(dt); ride.step(dt); shareCity(dt); const car = game.car, hero = game.hero;
      for (const g of ghosts.list.values()) {
        if (g.car && car.physics && !car.away && !rest) { const blow = touch(car, g.car, dt, me?.id < g.id); if (blow) line.send({ t: 'bump', to: g.id, ...blow }); }
        if (hero && hero.mode === 'move' && g.person.mode === 'move') { const dx = hero.position.x - g.person.position.x, dz = hero.position.z - g.person.position.z, d = Math.hypot(dx, dz); if (d < 0.5 && d > 0.01 && Math.abs(hero.position.y - g.person.position.y) < 1.5) { hero.position.x += dx / d * (0.5 - d); hero.position.z += dz / d * (0.5 - d); } }
      }
    },
    onReset() { placed = false; }, onUse: ride.onUse, useHint: ride.useHint, camera: ride.camera,
    drawMini(g, X, Y, k) { dots(g, X, Y, 9 / k); cops?.drawMini(g, X, Y); aid?.drawMini(g, X, Y); }, drawMap(g, X, Y) { dots(g, X, Y, 7, true); },
    dispose() { clearInterval(ticker); removeEventListener('tg-account', renamed); clearInterval(lines); removeEventListener('keydown', keyed); document.removeEventListener('visibilitychange', hide); streets?.stop(); walkers?.stop(); cops?.dispose(); aid?.dispose(); share.close(); ride.dispose(); voice.close(); peers.close(); looks?.(); if (game.voiceChat === voice) game.voiceChat = null; line.stop(); online.close(); if (game.online === online) game.online = null; ghosts.dispose(); panel.dispose(); },
  };
}
