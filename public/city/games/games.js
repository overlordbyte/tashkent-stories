// Games with friends: rooms (room.js) joined to the city. Plugin of game.js: "games/games.js", after minds/ and before the modes and multiplayer/.
// Other plugins and the screens use game.modes; README.md describes it.
import { createRooms } from './room.js';
import { createTabLink } from './link.js';

// what the city does while a match runs; a mode changes it with `rules`
const RULES = { police: false, traffic: false, people: false, respawn: 'mode' }; // respawn 'city' = the choyxona, 'mode' = the mode decides
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

export async function create({ THREE, GLTFLoader, clone, game, base }) {
  const modes = new Map(), hooks = new Map(), root = new URL(game.base, document.baseURI).href, query = new URLSearchParams(location.search);
  let rooms = null, link = null, before = null, frozen = false, moving = null, lent = [], tidy = null, ask = query.get('xona'), key = 0;
  const on = (type, f) => { if (!hooks.has(type)) hooks.set(type, new Set()); hooks.get(type).add(f); return () => hooks.get(type).delete(f); };
  const emit = (type, v) => { if (type === 'match') enter(v); if (type === 'over') { exit(v); pay(v); } for (const f of hooks.get(type) || []) try { f(v); } catch (e) { console.warn('games', type, e); } if (type === 'trouble' && !hooks.get(type)?.size) game.say(v.text, 4); };

  // result.rewards: { playerId: so'm }; a match alone pays nothing, and missions/rewards.js holds the most for one match
  function pay({ match, why, result }) { const n = why === 'end' && match.players.length > 1 && result?.rewards?.[match.me]; if (n > 0) game.missions?.earn?.('dostlar-oyini', n); }

  const online = () => game.plugins.find((p) => p.ghosts); let guest = null;
  function connect() {
    if (game.online) link = game.online; else if (query.has('sinov')) link = createTabLink({ self: () => online()?.me || (online() ? null : (guest ||= { id: Date.now(), name: `Sinov ${Math.floor(Math.random() * 90) + 10}` })) }); else return;
    rooms = createRooms({ link, modes, emit }); emit('online', true);
  }

  // ---------- the city makes room for a match
  const quiet = (r) => { // returns how to undo it
    const undo = [], t = game.traffic?.traffic, crowd = game.crowd, police = game.police;
    if (police) { police.clear(); if (!r.police) { const was = police.enabled; police.enabled = false; undo.push(() => { police.enabled = was; }); } }
    if (t && !r.traffic) { const n = t.count; t.count = 0; t.reset(); undo.push(() => { t.count = n; }); } if (crowd && !r.people) { const n = crowd.count; crowd.count = 0; for (const p of [...crowd.list]) crowd.drop(p); undo.push(() => { crowd.count = n; }); }
    return () => undo.forEach((f) => f());
  };
  function enter(m) { // before the mode is made: it gets the tools it needs on `m`
    const def = modes.get(m.mode), h = game.hero, mine = ++key, live = () => mine === key; frozen = false; game.steady?.(); if (game.missions?.canTravel?.() === false) game.missions.fail?.('Doʻstlar bilan oʻyin boshlandi', 1);
    before = { car: game.car, x: game.car.position.x, z: game.car.position.z, px: h.position.x, pz: h.position.z, heading: h.heading }; const rules = { ...RULES, ...def.rules }; tidy = quiet(rules);
    Object.assign(m, { THREE, GLTFLoader, clone, game, rules,
      freeze(v = true) { if (live()) frozen = !!v; },
      /** On foot at { x, z, heading }, healthy. Resolves when the streets there are loaded. */
      place: (at) => (live() ? move(at) : Promise.resolve(false)),
      /** In a car at { model, color, x, z, heading }: a new one, or the present one when no model is given. Resolves with the car. */
      async ride({ model = null, color = null, ...at }) {
        if (!live()) return null; let car = game.car; if (model && game.take) { const { createCar } = await import(/* webpackIgnore: true */ /* turbopackIgnore: true */ root + 'car/car.js'); car = createCar({ THREE, GLTFLoader, scene: game.scene, city: game.city, camera: game.camera, carBase: root + 'car/', model, color }); if (color) car.color = color; await car.ready; if (!live()) return car.dispose(), null; }
        if (!(await move(at)) || !live()) { if (car !== game.car) car.dispose(); return null; } const old = game.car; if (car !== old) { game.cars.push(car); game.take(car); lent.push(car); if (lent.includes(old)) scrap(old); }
        sit(car, at); return car; } });
  }
  function scrap(car) { lent = lent.filter((c) => c !== car); game.shed?.(car); }
  function sit(car, at) { const h = game.hero; h.revive(at.x, at.z, at.heading || 0); car.repair?.(); car.reset(at.x, at.z, at.heading || 0); h.car = car; h.mode = 'seat'; if (car.bike) car.rider = true; look(at.heading); }
  const look = (a) => { if (game.look && a !== undefined) { game.look.yaw = a; game.look.pitch = 0.16; } };
  async function move(at) { // game.travel loads the streets; afterwards everybody stands exactly where the mode wants them
    const mine = key, h = game.hero; moving?.(false); const p = game.player.position;
    if (Math.hypot(p.x - at.x, p.z - at.z) > 60 || !game.city.loaded(at.x, at.z)) { if (h.car && h.mode === 'seat') h.revive(h.position.x, h.position.z, h.heading); const there = new Promise((r) => { moving = r; }); game.travel(at.x, at.z, true); const ok = await Promise.race([there, wait(25000).then(() => false)]); moving = null; if (!ok) return false; }
    if (mine !== key) return false; h.revive(at.x, at.z, at.heading ?? h.heading); look(at.heading); return true;
  }
  async function exit() { // back to the own car, where the player was
    key++; const b = before, mine = key; before = null; frozen = false; tidy?.(); tidy = null; if (!b) return; if (!game.hero.alive) game.hero.revive();
    if (b.car !== game.car) game.take?.(b.car); for (const c of [...lent]) scrap(c); b.car.repair?.(); if (!(await move({ x: b.x, z: b.z })) || mine !== key) return; b.car.reset(b.x, b.z, b.heading); game.hero.revive(b.px, b.pz, b.heading);
  }

  const me = {
    /** { id, title, about, min, max, teams: null | { count, names }, countdown, options: [{ key, label, values, default }], rules, create(match) } */
    register(def) { if (!/^[a-z][a-z0-9-]{0,19}$/.test(def?.id) || typeof def.create !== 'function') throw new Error('mode needs id and create'); modes.set(def.id, { min: 1, max: 8, teams: null, options: [], ...def }); emit('modes', me.modes); },
    get modes() { return [...modes.values()]; }, get rooms() { return rooms; }, get room() { return rooms?.room || null; }, get match() { return rooms?.match || null; }, get online() { return !!link?.me; }, on,
    /** An address that brings a friend straight into this room. */
    address() { if (!me.room) return null; const u = new URL(location.href); u.hash = ''; u.searchParams.set('xona', me.room.code); return u.href; },
    together: (id) => (rooms ? rooms.together(id) : true),
    /** May attacker hurt victim now? Team mates may not, unless the mode says so. */
    allowed(a, b) { const m = me.match; if (!m) return true; if (m.play?.allowed) return m.play.allowed(a, b); if (!m.started) return false; const t = (i) => m.players.find((q) => q.id === i)?.team ?? null; return t(a) === null || t(a) !== t(b); },
    /** false: this player's name and map dot are hidden from me (enemies in a match) */
    shows: (id) => me.match?.play?.shows?.(id),
    /** multiplayer/ reports what happened to me: { by, weapon, region, damage, killed } */
    hurt(e) { me.match?.play?.hurt?.(e); emit('hurt', e); },
    onDown() { const m = me.match; if (!m || m.rules?.respawn === 'city') return false; m.play?.down?.(); return true; }, // true: respawn.js stays out of it
    get locked() { return frozen; }, canTravel() { if (!me.match) return true; game.say('Oʻyin vaqtida boshqa joyga oʻtib boʻlmaydi'); return false; },
    onReset() { const f = moving; if (f) setTimeout(() => f(true), 60); },
    camera: (dt) => !!me.match?.play?.camera?.(dt), drawMini: (...a) => me.match?.play?.drawMini?.(...a), drawMap: (...a) => me.match?.play?.drawMap?.(...a),
    step(dt) {
      if (!rooms) connect(); if (!rooms || !game.started) return; rooms.step(dt); if (ask && link.me && [...link.players.values()].some((p) => p.tag?.r === ask.toUpperCase())) { rooms.join(ask); ask = null; }
      if (query.has('sinov')) bare(dt); },
    dispose() { if (me.match) tidy?.(); rooms?.leave(); link?.close?.(); box?.remove(); if (game.modes === me) game.modes = null; } };

  // ---------- with ?sinov: a bare panel, so modes can be tried before the real screens are drawn
  let box = null, beat = 0; function bare(dt) {
    if ((beat -= dt) > 0) return; beat = 0.4; if (!box) { box = document.createElement('div'); box.className = 'gm-bare'; box.style.cssText = 'position:absolute;left:10px;top:120px;z-index:9;background:#000b;color:#fff;font:13px monospace;padding:8px;pointer-events:auto;max-width:300px'; game.hud.append(box); box.addEventListener('click', (e) => { const [f, ...a] = e.target.dataset?.do?.split(' ') || []; if (!f) return; if (f === 'create') rooms.create({ mode: a[0] }); else if (f === 'start') rooms.start(true); else if (f === 'team') rooms.team(+a[0]); else rooms[f](...a); beat = 0; }); }
    const r = me.room, esc = (s) => String(s).replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`), b = (d, t) => `<button data-do="${esc(d)}">${esc(t)}</button> `; let html;
    if (!link.me) html = 'aloqa yoʻq'; else if (r) html = `${esc(r.name)} ${r.code} ${esc(r.mode)} ${r.phase}<br>${r.members.map((m) => `${m.id === r.host ? '*' : ''}${esc(m.name)} ${m.team ?? ''} ${m.ready ? 'tayyor' : ''} ${m.score}`).join('<br>')}<br>${r.phase === 'lobby' ? (rooms.host ? b('start', 'Boshlash') : b('ready', 'Tayyor')) + (modes.get(r.mode)?.teams ? b('team 0', 'A') + b('team 1', 'B') : '') : ''}${b('leave', 'Chiqish')}`;
    else html = `${link.players.size + 1} oʻyinchi<br>${me.modes.map((m) => b('create ' + m.id, m.title)).join('')}<br>${[...rooms.list(), ...rooms.invites].map((q) => b('join ' + q.code, `${q.name} (${q.code})`)).join('')}`;
    if (box.dataset.was !== html) { box.dataset.was = html; box.innerHTML = html; }
  }
  game.modes = me; return me;
}
