// "Mirshab va oʻgʻri": the thieves gather bags all over the quarter, the police catch them by keeping them still for a moment.
// A caught thief goes on as a policeman. match.data = { until, go, b: [[x, z, taken by], ...], c: [ids that were caught] }
import { createField, createHud, gap } from './field.js';
const HEAD = 10000, HOLD = 2.2, PING = 8000, SEEN = 2600, REACH = 10; // ms the thieves start earlier; s to keep them still; how often the police hear where they are, and how long; m

export async function createQuvlov(match, { base, place, sound }) {
  const { game } = match, field = createField(match), M = game.missions, [hx, hz] = game.city.lonLat(...place[match.options.joy] || place.amir), home = M.kerb({ x: hx, z: hz }), order = match.players.map((p) => p.id), team = (id) => match.players.find((p) => p.id === id)?.team, D = () => match.data;
  const thief = (id) => team(id) === 1 && !D()?.c?.includes(id), thieves = () => match.players.filter((p) => thief(p.id)), away = field.spot(home, 230, 380) || field.spot(home, 300, 700) || field.spot(home, 400, 1200) || home, many = Math.max(3, match.players.filter((p) => p.team === 1).length * 3), bags = [];
  const turn = match.random() * 6.283; for (let i = 0; i < many; i++) { const s = field.spot(away, 260, 900, turn + i * 6.283 / many, bags, 90); if (s) bags.push(s); }
  if (!bags.length) throw new Error('no places'); const mates = match.players.filter((p) => p.team === team(match.me)).map((p) => p.id);
  await field.start(thief(match.me) ? away : home, mates.indexOf(match.me), thief(match.me) ? { model: 'nexia', color: '#15171c' } : { model: 'cobalt', color: '#ffffff' });
  const hud = createHud(match, base), pins = new Map(), held = new Map(); let over = false, sent = 0, was = '', tuneT = 0, tick = 0, free = false, aimed = '', stillT = 0;
  const seen = (id) => { const p = field.at(id); return (D()?.until && match.now() - D().go) % PING < SEEN || (p && gap(p, field.me) < 90); };

  function claim(from, d) { if (!match.host || over || !D()?.until || d.k !== 'bag' || !thief(from)) return; const b = D().b.map((q) => q.slice()); if (!b[d.i] || b[d.i][2]) return; b[d.i][2] = from; match.set({ b }); match.score(from, 1); if (b.every((q) => q[2])) finish(1, 'Oʻgʻrilar hamma sumkani yigʻdi'); }
  function finish(win, title) { if (over || !match.host) return; over = true; const rows = [...match.players].sort((a, b) => (b.team === win) - (a.team === win) || b.score - a.score); match.end({ title, winner: win, columns: ['Ochko'], ranking: rows.map((p, i) => ({ id: p.id, place: i + 1, cells: [p.score] })), rewards: Object.fromEntries(rows.map((p) => [p.id, 6000 + p.score * 5000 + (p.team === win ? 18000 : 0)])) }); }
  function judge(dt) { // the host watches who stands next to whom
    const q = D(), now = match.now(); if (now > q.until) return finish(0, 'Vaqt tugadi, mirshablar yutdi'); const all = thieves(); if (!all.length) return finish(0, 'Hamma oʻgʻri ushlandi'); if (!match.players.some((p) => p.team === 0)) return finish(1, 'Mirshab qolmadi'); if (now < q.go) return;
    for (const t of all) { const p = field.at(t.id), by = p && match.players.find((c) => !thief(c.id) && field.at(c.id) && gap(field.at(c.id), p) < REACH), slow = (t.id === match.me ? field.me.speed : field.speed(t.id)) < 2.5, was = held.get(t.id) || 0; const s = by && slow ? was + dt : Math.max(0, was - dt * 2); held.set(t.id, s); if (s > HOLD) { match.score(by.id, 2); match.set({ c: [...(q.c || []), t.id] }); } }
  }
  function changed() {
    const q = D(); if (!q?.until) return; const now = JSON.stringify([q.b, q.c]); if (now === was) return; const o = was ? JSON.parse(was) : null; was = now; aimed = '';
    q.b.forEach(([x, z, by], i) => { if (by) { pins.get(i)?.off(); pins.delete(i); if (o && !o[0][i][2]) { hud.say(by === match.me ? 'Sumka sizda!' : `Sumka olindi: ${field.name(by)}`, thief(match.me)); sound.point(); } } else if (thief(match.me) && !pins.has(i)) pins.set(i, M.pin({ x, z, r: 4.5, color: '#ffc65c', blip: 'Sumka', sign: 3 })); });
    for (const id of q.c || []) if (o && !(o[1] || []).includes(id)) { hud.say(id === match.me ? 'Ushlandingiz! Endi siz ham mirshabsiz' : `${field.name(id)} ushlandi`, !thief(match.me) && id !== match.me); sound.warn(); if (id === match.me) { for (const p of pins.values()) p.off(); pins.clear(); } }
  }
  return {
    start() { hud.say(thief(match.me) ? 'Qoching va sumkalarni yigʻing!' : 'Oʻgʻrilarga 10 soniya beramiz'); sound.start(); if (thief(match.me)) { free = true; match.freeze(false); } if (match.host) match.set({ go: Math.round(match.now() + HEAD), until: Math.round(match.now() + HEAD + match.options.vaqt * 60000), b: bags.map((s) => [Math.round(s.x * 10) / 10, Math.round(s.z * 10) / 10, 0]), c: [] }); },
    changed, message: claim, hostChanged() { over = false; },
    step(dt) {
      hud.step(dt); field.step(dt); const q = D(); if (!q?.until) return; changed(); const me = field.me, now = match.now(), left = q.until - now, mine = thief(match.me); if (!free && now > q.go) { free = true; match.freeze(false); hud.say('Quving!'); sound.start(); } if (match.host) judge(dt);
      if (mine && me.ok && me.speed < 3) { const i = q.b.findIndex((b) => !b[2] && gap(me, { x: b[0], z: b[1] }) < 7); if (i >= 0 && performance.now() - sent > 600) { sent = performance.now(); if (match.host) claim(match.me, { k: 'bag', i }); else match.send({ k: 'bag', i }, match.hostId); } }
      if (mine && me.ok && me.speed < 2.5 && match.players.some((p) => !thief(p.id) && field.at(p.id) && gap(field.at(p.id), me) < REACH)) { if ((stillT += dt) > 0.3) hud.say('Toʻxtamang, ushlashyapti!', false); } else stillT = 0;
      if ((tuneT -= dt) < 0) { tuneT = 0.25; const T = thieves(), done = q.b.filter((b) => b[2]).length; hud.clock(now < q.go ? q.go - now : left); hud.goal(mine ? `Sumkalar: ${done} / ${q.b.length}. Toʻxtab qolmang!` : now < q.go ? 'Tayyor turing' : `Oʻgʻrini siqib toʻxtating. Sumkalar: ${done} / ${q.b.length}`); hud.list(match.players.map((p) => ({ name: p.name, text: thief(p.id) ? 'oʻgʻri' : (q.c || []).includes(p.id) ? 'ushlangan' : 'mirshab', on: p.id === match.me, done: (q.c || []).includes(p.id) })));
        let g = null, k = 'none'; if (mine) { let best = 1e9; q.b.forEach((b, i) => { const d = b[2] ? 1e9 : gap(me, { x: b[0], z: b[1] }); if (d < best) { best = d; g = { x: b[0], z: b[1] }; k = 'b' + i; } }); } else { let best = 1e9; for (const t of T) { const p = field.at(t.id); if (!p || !seen(t.id)) continue; const d = gap(p, me); if (d < best) { best = d; g = { x: p.x, z: p.z }; k = `${t.id}:${Math.round(p.x / 70)}:${Math.round(p.z / 70)}`; } } if (!g && T.length) k = aimed; } if (k !== aimed) { aimed = k; M.guide(g); }
        if (left < 10500 && left > 0 && Math.ceil(left / 1000) !== tick) { tick = Math.ceil(left / 1000); sound.tick(); } }
    },
    allowed: () => false, shows: (id) => thief(id) === thief(match.me) || !thief(id) || !!seen(id), // the police see a thief only now and then
    down() { field.back(4); }, stop(why) { if (why === 'end') sound.win(); for (const p of pins.values()) p.off(); M.guide(null); hud.off(); },
  };
}
