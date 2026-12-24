// One race, the same on every player's side. Each browser times its own driver and tells the others; the host only decides
// when everybody starts and when it is over (match.data: go, limit, end), so the race survives when the host leaves.
import { createTrack } from './track.js';
import { createScene } from './scene.js';
import { createHud, time } from './hud.js';
import { COLORS } from './cars.js';
import { createBots } from './bots.js';

const PICK = 30, COUNT = 5, TABLE = 8, POINTS = [10, 8, 6, 5, 4, 3, 2, 1]; // seconds to choose a car, to count down, to read the table
const wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a)), clamp = (v, a, b) => Math.min(b, Math.max(a, v)), KEEP = 'toshkent-poyga';
const load = () => { try { return JSON.parse(localStorage.getItem(KEEP)) || {}; } catch { return {}; } }, store = (v) => { try { localStorage.setItem(KEEP, JSON.stringify({ ...load(), ...v })); } catch { /* private window */ } };

export async function createRace(match, { tracks, cars, sound, base }) {
  const { game, THREE } = match, { city } = game, o = match.options, def = tracks.find((t) => t.id === o.track) || tracks[0], track = createTrack(def, o.laps || def.laps), pool = cars.of(o.cars).length ? cars.of(o.cars) : cars.list, alone = match.players.length === 1, canPick = !!game.take && pool.length > 0;
  const bots = alone ? o.bots : 0, order = match.players.map((p) => p.id).sort((a, b) => a - b); for (let i = order.length - 1; i > 0; i--) { const j = Math.floor(match.random() * (i + 1)); [order[i], order[j]] = [order[j], order[i]]; } // the same grid for all: match.random() follows the room's seed
  const slot = track.slot(order.indexOf(match.me) + bots), kept = load();
  const rec = (id, name) => ({ id, name, car: '', ready: false, n: 0, s: track.slot(Math.max(0, order.indexOf(id)) + bots).s, v: 0, at: 0, fin: null, best: null, gone: false }), all = new Map(match.players.map((p) => [p.id, rec(p.id, p.name)])), my = all.get(match.me);

  let phase = 'load', dead = false, ends = 0, pick = [pool.findIndex((c) => c.id === kept.car), pool.findIndex((c) => !c.bike), 0].find((i) => i >= 0), color = kept.color ?? order.indexOf(match.me) % COLORS.length, busy = false, again = false, touchNitro = false, clock = 0, uiT = 0, sendT = 0, orbit = 0;
  let next = 0, lapAt = 0, before = null, badT = 0, wrongT = 0, wrong = false, cool = 0, away = 0, stuck = 0, seatT = 0, nitro = o.nitro ? 0.35 : null, boost = 0, lastN = null, coast = false;
  const go = () => match.data?.go || 0, now = () => match.now(), hud = createHud({ game, base, on: { pick: choose, color: paint, ready, reset: () => back(true), nitro: (v) => { touchNitro = v; } } });
  const scene = createScene({ THREE, game, track }); let fleet = null;
  const hour = game.clock?.hour; if (o.time !== 'now') game.setTime?.(o.time);

  // ---------- garage: the car stands on its place of the grid while it is chosen
  async function fetchCar() { // one at a time; if the choice changed meanwhile, once more
    if (busy) { again = true; return; } busy = true; show();
    try { do { again = false; const c = pool[pick], r = await match.ride({ ...(canPick ? { model: c.id, color: c.bike ? null : COLORS[color] } : {}), x: slot.x, z: slot.z, heading: slot.heading }); if (dead) return; if (!r) throw new Error('no car'); park(); } while (again); my.car = canPick ? pool[pick].name : game.car.name || ''; }
    catch (e) { console.warn('race car', e); if (dead) return; if (!canPick || pool.length < 2) throw e; pool.splice(pick, 1); pick %= pool.length; busy = false; return fetchCar(); } // its files are missing: take another one
    finally { busy = false; }
    match.freeze(true); game.car.lights?.(game.time !== 'day'); show(); tell();
  }
  // The player's own car stays in the city while another one races: off the grid until the end.
  const own = game.car; let parked = false;
  function park() { const i = game.cars.indexOf(own); if (own === game.car || i < 0) return; game.cars.splice(i, 1); own.object.visible = false; own.audio?.mute?.(true); parked = true; }
  function unpark() { if (!parked) return; parked = false; own.object.visible = true; if (!game.cars.includes(own)) game.cars.unshift(own); }
  const show = () => { const c = canPick ? pool[pick] : null; hud.showCar({ name: c?.name || game.car.name || 'Mashinangiz', type: c ? cars.label(c.type) : '', bars: c?.bars || {}, color, one: !canPick || pool.length < 2, busy }); };
  const tell = () => match.send({ k: 'car', car: my.car, ready: my.ready });
  function choose(d) { if (phase !== 'garage' || my.ready || !canPick || pool.length < 2) return; pick = (pick + d + pool.length) % pool.length; store({ car: pool[pick].id }); sound.tick?.(); fetchCar().catch(quit); show(); }
  function paint(i) { if (phase !== 'garage' || my.ready || !canPick) return; color = (i + COLORS.length) % COLORS.length; store({ color }); fetchCar().catch(quit); show(); }
  function ready() { if (phase !== 'garage' || busy) return; my.ready = !my.ready; tell(); sound.point?.(); }
  const quit = (e) => { console.warn('race', e); game.say('Mashina yuklanmadi', 4); };

  // ---------- on the track
  function seat(p, roll = 0) { const h = game.hero, c = game.car; if (h) h.revive(p.x, p.z, p.heading); c.reset(p.x, p.z, p.heading, p.y); if (h) { h.car = c; h.mode = 'seat'; if (c.bike) c.rider = true; } if (roll) c.launch?.(roll); c.lights?.(game.time !== 'day'); game.look.yaw = p.heading; before = null; }
  // Heights along the way as driven, so that somebody brought back on a bridge stands on it and not below.
  const levels = []; let low = false, lowT = 0; const cell = (s) => Math.max(0, Math.round(s / 6)); function level(s) {
    let i = cell(s); while (i > 0 && levels[i] === undefined) i--; let y = levels[i] ?? 0; for (let k = i * 6; k < s; k += 3) { const q = track.at(k); y = city.heightAt(q.x, q.z, y + 1.2) ?? y; } const q = track.at(s); return city.heightAt(q.x, q.z, y + 1.2) ?? y;
  }
  const last = () => (next ? track.gate(next - 1) : 0);
  function back(asked = false) { // on the street again, rolling, never ahead of where the driver got to
    if (phase !== 'race' || cool > 0) return; cool = 2.5; away = badT = wrongT = seatT = 0; const s = clamp(my.s, last() - (next ? 0 : 8), track.gate(next) - 20), taken = (p) => game.cars.some((c) => c !== game.car && Math.hypot(c.position.x - p.x, c.position.z - p.z) < 5);
    let p = null; for (const d of [0, -9, -18, -27]) for (const side of [1.8, -1.8]) if (!p) { const q = track.at(s + d, side); q.y = level(s + d) + 0.05; if (!taken(q) && !city.collide(q.x, q.z, 1.2, q.y + 0.6)) p = q; } p ||= { ...track.at(s), y: level(s) + 0.05 }; seat(p, 7); my.s = s; levels[cell(s)] = p.y; low = false; if (!asked) hud.say('Trassaga qaytarildingiz');
  }
  function passed(t) { // through checkpoint `next` at time t
    next++; my.n = next; const laps = track.gates.length, atLine = next % laps === 0; sound.point?.();
    if (atLine) { const lap = t - lapAt; lapAt = t; const first = my.best === null, better = first || lap < my.best; if (track.laps > 1) { hud.say(`Davra ${time(lap)}${!first && better ? ', eng tezi' : ''}`, better); } if (better) my.best = lap; }
    if (next === track.all) return done(t - go()); scene.aim(next); if (atLine && track.laps > 1 && next / laps === track.laps - 1) hud.say('Oxirgi davra', true);
    else if (!atLine) { const f = rivals().filter((r) => r !== my && r.split?.[next]).map((r) => r.split[next]), mineT = t - go(); if (f.length) { const d = mineT - Math.min(...f); hud.say(hud.gap(d), d <= 0, 1.8); } }
    (my.split ||= {})[next] = t - go(); match.send({ k: 'g', n: next, t: Math.round(t - go()), best: my.best });
  }
  function done(ms) {
    my.fin = Math.round(ms); my.s = track.total; phase = 'done'; coast = true; orbit = game.car.heading + 2.4; match.freeze(true); hud.mode('done'); match.send({ k: 'f', ms: my.fin, best: my.best }); sound.win?.(); const n = table().findIndex((r) => r === my) + 1;
    const old = load().best || {}, key = track.id + track.laps, new_ = !old[key] || my.fin < old[key]; if (new_) store({ best: { ...old, [key]: my.fin } }); hud.count(''); hud.say(`${n}-oʻrin. Vaqt ${time(my.fin)}${new_ && old[key] ? '. Yangi rekord!' : ''}`, true, 7);
  }
  function race(dt) {
    const c = game.car, p = c.position, t = now(); cool = Math.max(0, cool - dt); const q = track.locate(p.x, p.z, my.s); if (q.off < 60) my.s = clamp(q.s, last() - 80, track.gate(next) + 90); my.v = c.speed; if (q.off < track.at(q.s).width / 2 && !c.flipped) { const i = cell(q.s), y = i < 4 ? p.y : levels[i] ?? levels[i - 1] ?? levels[i - 2] ?? levels[i - 3]; if (y !== undefined && Math.abs(p.y - y) < 1.8) levels[i] = p.y; } // one stretch after the other: under a bridge does not count
    if ((lowT -= dt) <= 0) { lowT = 0.5; low = p.y < level(q.s) - 2.5; }
    stuck = Math.abs(c.speed) < 1.5 && game.keys.up ? stuck + dt : 0; if (stuck > 2.5) { stuck = -6; hud.say(game.touch ? 'Tiqilib qoldingizmi? „Trassaga“ni bosing' : 'Tiqilib qoldingizmi? R bosing', null, 4); }
    const g = track.at(track.gate(next)), sn = Math.sin(g.heading), cs = Math.cos(g.heading), rel = (p.x - g.x) * sn + (p.z - g.z) * cs, side = Math.abs((p.x - g.x) * cs - (p.z - g.z) * sn);
    if (before !== null && before < 0 && rel >= 0 && rel < 40) { if (side < g.width / 2 + 9) passed(t - clamp(rel / Math.max(1, Math.hypot(c.velocity.x, c.velocity.z)), 0, dt) * 1000); else hud.say(`Nuqtadan oʻtmadingiz. Qaytish${game.touch ? '' : ': R'}`, false, 4); before = null; } else before = rel;
    if (phase !== 'race') return;
    const h = game.hero, here = track.at(my.s), a = Math.abs(wrap(c.heading - here.heading)); wrongT = a > 2 && c.speed > 3 ? wrongT + dt : 0; wrong = wrongT > 1.2;
    // things a race should not end with: fire, a car on its roof, the driver in the road, lost between houses
    if (h?.alive && h.health < 100) { h.heal?.(100); h.health = 100; } badT = c.burning || c.wrecked || (c.flipped && Math.abs(c.speed) < 3) ? badT + dt : 0; seatT = h && h.mode !== 'seat' ? seatT + dt : 0; away = low || q.off > g.width / 2 + 45 ? away + dt : 0; if (badT > 1.6 || seatT > 2 || away > 4 || p.y < -30) back();
    push(dt, c);
  }
  function push(dt, c) { // nitro: fills by itself, faster in a slide or right behind somebody
    const v = Math.max(0, c.speed), P = c.physics, sn = Math.sin(c.heading), cs = Math.cos(c.heading); let draft = false; for (const k of game.cars) { if (k === c || !k.position) continue; const dx = k.position.x - c.position.x, dz = k.position.z - c.position.z, f = dx * sn + dz * cs; if (f > 4 && f < 24 && Math.abs(dx * cs - dz * sn) < 1.7 && k.speed > 12 && Math.cos(k.heading - c.heading) > 0.9) draft = true; }
    if (!P?.kick || c.flipped) { boost = 0; return; } const kick = (a) => { const j = P.spec.mass * a * dt; P.kick([sn * j, 0, cs * j], [0, 0, 0]); }; if (draft && v > 14 && game.keys.up) kick(1.1);
    if (nitro === null) return; const slide = v > 9 && Math.abs(wrap(Math.atan2(c.velocity.x, c.velocity.z) - c.heading)) > 0.17, want = (game.keys.run || touchNitro) && game.keys.up && nitro > 0.01 && v > 2, top = (cars.get(c.object.name)?.top || 170) / 3.6 * 1.14;
    boost += ((want ? 1 : 0) - boost) * Math.min(1, dt * 8); if (want) { nitro = Math.max(0, nitro - dt / 3.4); kick(5.2 * clamp((top - v) / 8, 0, 1)); } else nitro = Math.min(1, nitro + dt * (0.04 + (slide ? 0.2 : 0) + (draft ? 0.18 : 0)));
  }

  // ---------- who is where
  const rivals = () => [...all.values()], ahead = (r) => (r === my || r.bot ? r.s : r.s + clamp((now() - r.at) / 1000, 0, 1.5) * r.v); // between two messages they go on
  const table = () => rivals().sort((a, b) => (a.fin ?? 1e12) - (b.fin ?? 1e12) || (a.gone ? 1 : 0) - (b.gone ? 1 : 0) || ahead(b) - ahead(a));
  function draw() {
    const t = now();
    if (phase === 'garage') hud.waiting({ ready: my.ready, busy, seconds: Math.max(0, Math.ceil((ends - t) / 1000)), list: alone ? [] : rivals().filter((r) => !r.gone).map((r) => ({ name: r.name, ready: r.ready, car: r.car })) });
    else if (phase === 'race' || phase === 'count' || phase === 'done') { const T = table(), mine = Math.max(8, my.v), s0 = ahead(my); hud.race({ n: T.indexOf(my) + 1, count: T.length, lap: Math.min(track.laps, Math.floor(next / track.gates.length) + 1), laps: track.laps, ms: my.fin ?? Math.max(0, t - go()), best: my.best ?? NaN, nitro: phase === 'race' ? nitro : null, wrong: wrong && phase === 'race',
      table: T.length > 1 ? T.map((r, i) => ({ n: i + 1, name: r.name, me: r === my, out: r.gone, text: r.fin !== null ? time(r.fin) : r.gone ? 'chiqib ketdi' : r === my || phase === 'count' ? '' : phase === 'done' ? `${Math.round(clamp(ahead(r) / track.total, 0, 1) * 100)}%` : hud.gap((s0 - ahead(r)) / mine * 1000 * -1) })) : [] }); }
  }
  function results() {
    phase = 'results'; const T = table(); hud.mode('results'); if (!game.modes.screens) hud.finish({ title: my.fin === null ? 'Poyga tugadi' : T.indexOf(my) === 0 && T.length > 1 ? 'Gʻalaba sizniki!' : `${T.indexOf(my) + 1}-oʻrin`, about: `${track.name}, ${track.laps > 1 ? track.laps + ' davra, ' : ''}${(track.total / 1000).toFixed(1).replace('.', ',')} km`, wait: 'Birozdan keyin xonaga qaytasiz',
      rows: T.map((r, i) => ({ n: r.fin === null ? 0 : i + 1, me: r === my, name: r.name, car: r.car, best: track.laps > 1 ? r.best ?? NaN : NaN, text: r.fin !== null ? time(r.fin) : r.gone ? 'chiqib ketdi' : 'yetib kelmadi', points: r.bot || r.fin === null ? 0 : POINTS[i] || 0 })) }); return T;
  }
  const prize = (i) => Math.min(60000, Math.round(track.total / 1000 * 2000 * (POINTS[i] || 0) / 10 / 500) * 500 + 1000); // soʻm: longer races pay more
  function lead() { // the host's part; it only looks at what everybody knows, so a new host can go on
    const t = now(), d = match.data || {}, on = rivals().filter((r) => !r.gone);
    if (!d.go) { if (phase === 'garage' && !busy && (t > ends || on.every((r) => r.ready || r.bot))) match.set({ go: Math.round(t + COUNT * 1000) }); return; } if (t < d.go) return;
    if (!d.end) { const fin = on.filter((r) => r.fin !== null); if (!on.length || fin.length === on.length || (alone && my.fin !== null && t > d.go + my.fin + 9000)) match.set({ end: Math.round(t + (alone ? 2500 : 3500)) }); else if (fin.length && !d.limit) match.set({ limit: Math.round(t + clamp(track.total / 130, 35, 90) * 1000) }); else if (d.limit && t > d.limit) match.set({ end: Math.round(t) }); return; }
    if (phase === 'results' && t > d.end + (game.modes.screens ? 0 : TABLE * 1000)) { const T = table(); T.forEach((r, i) => { if (!r.bot && r.fin !== null && match.players.length > 1) match.score(r.id, POINTS[i] || 0); }); match.end({ title: `Poyga: ${track.name}`, columns: track.laps > 1 ? ['Mashina', 'Eng yaxshi davra'] : ['Mashina'], rewards: match.players.length > 1 ? Object.fromEntries(T.filter((r) => !r.bot && r.fin !== null).map((r) => [r.id, prize(T.indexOf(r))])) : {}, ranking: T.filter((r) => !r.bot).map((r) => ({ id: r.id, place: r.fin === null ? null : T.indexOf(r) + 1, score: r.fin, text: r.fin === null ? 'yetib kelmadi' : time(r.fin), cells: track.laps > 1 ? [r.car, r.best ? time(r.best) : ''] : [r.car] })) }); }
  }

  // ---------- keys: R back to the track, F stays shut, arrows and Enter in the garage. Before game.js sees them.
  const keys = (e) => {
    if (/INPUT|TEXTAREA|SELECT/.test(e.target?.tagName) || e.ctrlKey || e.metaKey || e.altKey) return; let used = true;
    if (phase === 'garage') { const c = e.code; if (c === 'ArrowLeft' || c === 'KeyA') choose(-1); else if (c === 'ArrowRight' || c === 'KeyD') choose(1); else if (c === 'ArrowUp' || c === 'KeyW') paint(color - 1); else if (c === 'ArrowDown' || c === 'KeyS') paint(color + 1); else if (c === 'Enter' || c === 'Space') { if (!e.repeat) ready(); } else used = /^Key[FR]$/.test(c); }
    else if (e.code === 'KeyR') { if (!e.repeat) back(true); } else if (e.code === 'KeyF') { if (!e.repeat) game.say('Poygada mashinadan tushib boʻlmaydi', 2); } else used = false;
    if (used) { e.stopImmediatePropagation(); e.preventDefault(); }
  };
  addEventListener('keydown', keys, { capture: true });

  const me = {
    start() { if (dead) return; phase = 'garage'; ends = match.startAt + PICK * 1000; if (go()) return; hud.mode('garage'); hud.openGarage({ title: track.name, about: `${track.laps > 1 ? track.laps + ' davra, ' : ''}${(track.total / 1000).toFixed(1).replace('.', ',')} km. ${def.note || ''}`, colors: canPick && !pool[pick].bike ? COLORS : [], bars: canPick ? Object.keys(pool[pick].bars) : [] }); show(); tell(); game.free?.(); },
    step(dt) {
      if (dead) return; clock += dt; const t = now(), g = go();
      if (g && phase === 'garage' && !busy) { phase = 'count'; hud.mode('count'); scene.aim(0); seat(slot); game.keys.run = 0; }
      if (phase === 'count') { const n = Math.ceil((g - t) / 1000); if (n !== lastN) { lastN = n; if (n > 0 && n <= 3) { hud.count(String(n)); sound.count?.(); } } if (t >= g) { phase = 'race'; lapAt = g; match.freeze(false); hud.count('Ketdik!'); sound.go?.(); } }
      fleet?.step(dt, { phase, go: phase !== 'garage' && phase !== 'count' && phase !== 'load', my });
      if (phase === 'race') race(dt); else boost = 0;
      if (coast) { const P = game.car.physics; if (P) { const k = Math.exp(-dt * 1.1); P.v[0] *= k; P.v[2] *= k; } }
      if (match.data?.end && t >= match.data.end && phase !== 'results' && phase !== 'garage') { match.freeze(true); coast = true; results(); }
      if ((sendT -= dt) <= 0 && (phase === 'race' || phase === 'done')) { sendT = 0.4; if (phase === 'race') match.send({ k: 'p', s: Math.round(my.s * 10) / 10, v: Math.round(my.v * 10) / 10 }); else match.send({ k: 'f', ms: my.fin, best: my.best }); }
      if ((uiT -= dt) <= 0) { uiT = 0.1; draw(); } hud.step(dt); scene.step(clock, { boost }); if (match.host) lead();
    },
    message(from, d) {
      const r = all.get(from); if (!r || !d) return; const num = (v, a, b) => typeof v === 'number' && v >= a && v <= b;
      if (d.k === 'car') { r.car = String(d.car || '').slice(0, 30); r.ready = !!d.ready; if (phase === 'garage' && !r.met) { r.met = true; tell(); } }
      else if (d.k === 'p' && num(d.s, -200, track.total + 100) && num(d.v, -60, 200)) { r.s = d.s; r.v = d.v; r.at = now(); }
      else if (d.k === 'g' && num(d.n, 1, track.all) && num(d.t, 0, 3.6e6)) { r.n = d.n; (r.split ||= {})[d.n] = d.t; r.best = num(d.best, 1, 3.6e6) ? d.best : null; }
      else if (d.k === 'f' && num(d.ms, 1000, 3.6e6)) { const first = r.fin === null; r.fin = d.ms; r.best = num(d.best, 1, 3.6e6) ? d.best : null; r.s = track.total; if (first && phase === 'race') hud.say(`${r.name} marraga yetdi`); }
    },
    playerLeft(id) { const r = all.get(id); if (!r) return; r.gone = true; if (phase === 'garage') all.delete(id); else if (r.fin === null) hud.say(`${r.name} poygadan chiqdi`); },
    down() { seatT = 9; cool = 0; if (phase !== 'race') seat(phase === 'count' ? slot : track.at(my.s)); },
    allowed: () => false, // no weapons in a race
    camera(dt) { // around the car: while choosing, and after the finish
      if (phase !== 'garage' && phase !== 'load' && !coast) return false; const c = game.car, cam = game.camera; if (!c?.object || phase === 'load') return false; orbit += dt * 0.22; const L = c.size?.length || 4.4, H = c.size?.height || 1.5, r = L * 0.75 + 3, a = c.heading + (coast ? 0 : 0.7) + orbit, sx = phase === 'garage' && !game.touch ? Math.min(0.22, 0.12 * cam.aspect) * r : 0, p = c.position;
      const x = p.x + Math.sin(a) * r, z = p.z + Math.cos(a) * r, y = p.y + H * 0.6 + 0.9; cam.position.set(x, Math.max(y, (city.heightAt(x, z, p.y + 2) || 0) + 0.5), z); cam.lookAt(p.x + Math.cos(a) * sx, p.y + H * 0.45, p.z - Math.sin(a) * sx); return true; },
    drawMini(g, X, Y, k) { line(g, X, Y, 7 / k, 2.5 / k, 3); fleet?.dots(g, X, Y, 7 / k); }, drawMap(g, X, Y) { line(g, X, Y, 5, 3, 1); fleet?.dots(g, X, Y, 6); },
    stop() { if (dead) return; dead = true; phase = 'over'; unpark(); removeEventListener('keydown', keys, { capture: true }); fleet?.dispose(); scene.dispose(); hud.dispose(); game.keys.run = 0; if (o.time !== 'now' && game.clock && hour !== undefined) { game.clock.hour = hour; game.clock.run(0, true); } },
    get debug() { return { phase, next, my, all, track, nitro, table, back, busy, jump(s, y) { while (next && track.gate(next - 1) > s) next--; while (next < track.all - 1 && track.gate(next) <= s) next++; my.n = next; my.s = s; scene.aim(next); seat({ ...track.at(s), y }); } }; },
  };
  function line(g, X, Y, w, edge, every) { const P = track.points; g.beginPath(); for (let i = 0; i < P.length; i += every) g[i ? 'lineTo' : 'moveTo'](X(P[i].x), Y(P[i].z)); if (track.loop) g.closePath(); else g.lineTo(X(P.at(-1).x), Y(P.at(-1).z)); g.lineJoin = g.lineCap = 'round'; g.strokeStyle = 'rgba(10,12,18,.85)'; g.lineWidth = w + edge; g.stroke(); g.strokeStyle = '#ffc65c'; g.lineWidth = w; g.stroke(); }

  try { await fetchCar(); if (bots) { fleet = await createBots({ match, track, pool, all, count: bots, rec, colors: COLORS }); } } catch (e) { me.stop(); throw e; }
  return me;
}
