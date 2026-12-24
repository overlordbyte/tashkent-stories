// "Birga missiya": one job for all friends at once. Things lie in different places of the city and have to reach one house in time;
// whoever is free takes the next one. In "Oʻgʻrilar izidan" the things first have to be won back from cars that flee.
// The host is the referee: match.data = { until, t: [[state, by, x, z], ...] }, state 0 lies there, 1 carried by a player, 2 delivered, 3 still with the thief.
import { createField, createHud, gap } from './field.js';
import { createRunaways } from './runaways.js';

const THINGS = [
  { name: 'Osh qozoni', got: 'Qozon yuklandi, qopqogʻi mahkam' }, { name: 'Karnay-surnaychilar', got: 'Karnaychilar chiqdi. Quloqni ehtiyot qiling!' }, { name: 'Toʻy torti', got: 'Tort orqada. Urilsangiz, eziladi!', soft: 'Tort ezildi. Yangisini olib keling' }, { name: 'Kelin sarposi', got: 'Sarpo olindi' }, { name: 'Oʻttizta issiq non', got: 'Nonlar issiq, bittasini ham yemang' },
  { name: 'Gullar', got: 'Gullar yuklandi' }, { name: 'Videochi', got: 'Videochi oʻtirdi, hammasini suratga olyapti' }, { name: 'Choynak-piyolalar', got: 'Piyolalar yuklandi. Sekinroq!', soft: 'Piyolalar sindi. Boshqasini oling' }, { name: 'Raqqosalar', got: 'Raqqosalar chiqdi' }, { name: 'Hofiz', got: 'Hofiz oʻtirdi va kuylay boshladi' },
];
const LOOT = ['Telefonlar', 'Tilla taqinchoqlar', 'Doʻkon kassasi', 'Suzanilar'], CARS = [{ model: 'tico', color: '#d9d4c4', look: 'm4' }, { model: 'nexia', color: '#7d8286', look: 'm2' }, { model: 'tico', color: '#a81f1f', look: 'm3' }, { model: 'nexia', color: '#15171c', look: 'm1' }];
export const JOBS = {
  toy: { at: 'milliy', title: 'Katta toʻy', house: 'Toʻyxona', start: 'Mehmonlar kelyapti, hech narsa yoʻq. Boʻlinib, hammasini toʻyxonaga yetkazing!', won: 'Toʻy boshlandi!', lost: 'Toʻyga ulgurilmadi' },
  ogri: { at: 'hastimom', title: 'Oʻgʻrilar izidan', house: 'Jamshidning doʻkoni', start: 'Oʻgʻrilar tarqalib qochdi! Yopishib haydang yoki urib toʻxtating', won: 'Hammasi qaytarildi!', lost: 'Oʻgʻrilar qochib ketdi' },
};

export async function createJob(match, { base, place, sound }) {
  const { game } = match, J = JOBS[match.options.ish] || JOBS.toy, chase = J === JOBS.ogri, field = createField(match), M = game.missions, [hx, hz] = game.city.lonLat(...place[J.at]), house = M.kerb({ x: hx, z: hz }), order = match.players.map((p) => p.id), n = order.length;
  const count = chase ? Math.min(4, Math.max(1, n)) : Math.min(10, 2 + n * 2), pins = [], tasks = [], offers = new Map(); let hud = null, run = null, over = false, sent = 0, ended = false, was = '', tuneT = 0, hp = 100, aimed = '';
  if (chase) for (let i = 0; i < count; i++) tasks.push({ name: LOOT[i], got: `${LOOT[i]} qoʻlga olindi`, x: house.x, z: house.z });
  else { const all = THINGS.map((t) => [match.random(), t]).sort((a, b) => a[0] - b[0]).map((q) => q[1]), turn = match.random() * 6.283; for (let i = 0; i < count; i++) { const s = field.spot(house, 380, 1150, turn + i * 6.283 / count, tasks); if (s) tasks.push({ ...all[tasks.length], ...s }); } }
  if (!tasks.length) throw new Error('no places');
  await field.start(house, order.indexOf(match.me));
  hud = createHud(match, base); if (chase) run = await createRunaways(match, { from: house, count, cars: CARS, onRam: (o, b) => match.send({ k: 'ram', i: o.i, b }, o.guest) });
  const limit = chase ? 210 + count * 60 : Math.max(Math.max(...tasks.map((t) => t.seconds)) * 1.5 + 40, tasks.reduce((s, t) => s + t.seconds, 0) / n * 1.05 + 45), T = () => match.data?.t, mine = () => T()?.findIndex((t) => t[0] === 1 && t[1] === match.me) ?? -1;
  pins.push(M.pin({ x: house.x, z: house.z, r: 7, color: '#6fd08c', blip: J.house, sign: 4 }));

  // ---------- the referee
  const change = (i, v) => { const t = T().map((q) => q.slice()); t[i] = v; match.set({ t }); };
  function claim(from, d) {
    if (!match.host || !T() || over || !Number.isInteger(d.i) || !T()[d.i]) return; const [s, by, x, z] = T()[d.i];
    if (d.k === 'take' && s === 0 && !T().some((t) => t[0] === 1 && t[1] === from)) change(d.i, [1, from, x, z]);
    else if (d.k === 'give' && s === 1 && by === from) { change(d.i, [2, from, x, z]); match.score(from, 1); if (T().every((t) => t[0] === 2)) finish(true); }
    else if (d.k === 'drop' && s === 1 && by === from) change(d.i, [0, 0, Number.isFinite(d.x) ? Math.round(d.x) : tasks[d.i].x, Number.isFinite(d.z) ? Math.round(d.z) : tasks[d.i].z]);
  }
  function finish(won) {
    if (over || !match.host) return; over = true; const left = Math.max(0, match.data.until - match.now()), total = match.players.reduce((s, p) => s + p.score, 0), rows = [...match.players].sort((a, b) => b.score - a.score);
    match.end({ title: won ? `${J.won} ${Math.floor(left / 1000)} soniya qoldi` : `${J.lost}: ${total} / ${tasks.length}`, columns: ['Yetkazdi'], ranking: rows.map((p, i) => ({ id: p.id, place: i + 1, cells: [p.score] })), rewards: Object.fromEntries(rows.map((p) => [p.id, (won ? 30000 + Math.min(20000, Math.round(left / 1000) * 100) : 5000) + p.score * 8000])) });
  }
  const tell = (d) => { const t = performance.now(); if (t - sent < 700) return; sent = t; if (match.host) claim(match.me, d); else match.send(d, match.hostId); };

  // ---------- what everybody sees
  function changed() {
    const t = T(); if (!t || !hud) return; const old = was ? JSON.parse(was) : null, now = JSON.stringify(t); if (now === was) return; was = now;
    t.forEach(([s, by, x, z], i) => {
      const o = old?.[i], p = offers.get(i); if (o && o[0] === s && o[1] === by && o[2] === x && o[3] === z) return; p?.off(); offers.delete(i);
      if (s === 0) offers.set(i, M.pin({ x, z, r: 4.5, color: '#ffc65c', blip: tasks[i].name, sign: 3 })); else if (s === 1 && by !== match.me && field.person(by)) offers.set(i, M.pin({ x, z, r: 0, color: '#ffc65c', sign: 2.7, follow: field.person(by) }));
      if (!o) return; const who = by === match.me ? 'Siz' : field.name(by); if (o[0] !== 1 && s === 1) { hud.say(by === match.me ? tasks[i].got : `${who}: ${tasks[i].name}`, by === match.me || null); sound.point(); } else if (s === 2) { hud.say(`${tasks[i].name} yetkazildi: ${who}`, true); sound.point(); } else if (o[0] === 3 && s === 0) { hud.say(`Toʻxtadi! ${tasks[i].name}ni oling`, true); sound.point(); }
    }); aimed = '';
  }
  function rows() { return T().map(([s, by], i) => { const o = run?.list.find((q) => q.i === i); return { name: tasks[i].name, text: s === 2 ? 'joyida' : s === 1 ? (by === match.me ? 'sizda' : field.name(by)) : s === 3 ? 'oʻgʻrida' : 'kutyapti', done: s === 2, on: s === 1 && by === match.me, ...(s === 3 && o ? { bar: Math.round(o.nerve / 5) / 20 } : {}) }; }); }
  function aim(me) { // the route line: my thing goes to the house, otherwise the nearest one that nobody has
    const t = T(), i = mine(); let g = null, key = 'none'; if (i >= 0) { g = house; key = 'house'; } else { let best = 1e9; t.forEach(([s, , x, z], k) => { const o = s === 3 ? run?.list.find((q) => q.i === k) : null, p = s === 0 ? { x, z } : o; if (!p) return; const d = gap(p, me) * (s === 3 ? 1.2 : 1); if (d < best - 40 || !g) { best = d; g = { x: p.x, z: p.z }; key = k + ':' + s + (s === 3 ? ':' + Math.round(p.x / 90) + ':' + Math.round(p.z / 90) : ''); } }); }
    if (key !== aimed) { aimed = key; M.guide(g); } return i >= 0 ? `${tasks[i].name}: ${J.house}ga olib boring` : t.some((q) => q[0] === 3) ? 'Oʻgʻriga yopishib haydang yoki uring' : t.some((q) => q[0] === 0) ? 'Boʻsh narsani oling: yonida toʻxtang' : 'Hammasi yoʻlda, doʻstlaringizni kutib oling'; }

  return {
    start() { match.freeze(false); hud.say(J.start); sound.start(); hp = game.car.health; if (match.host) { match.set({ until: Math.round(match.now() + limit * 1000), t: tasks.map((t) => [chase ? 3 : 0, 0, Math.round(t.x * 10) / 10, Math.round(t.z * 10) / 10]) }); run?.go(); } },
    changed, message(from, d) { if (d.k === 'ram') run?.blow(from, d.i, d.b); else claim(from, d); },
    playerLeft(id) { if (match.host && T()) T().forEach((t, i) => { if (t[0] === 1 && t[1] === id) change(i, [0, 0, tasks[i].x, tasks[i].z]); }); },
    hostChanged() { over = false; },
    step(dt) {
      hud.step(dt); field.step(dt); if (!T() || !match.data.until) return; changed(); const me = field.me, i = mine(), left = match.data.until - match.now();
      run?.step(dt, () => match.players.map((p) => field.at(p.id)).filter(Boolean));
      if (match.host && !over) { if (left <= 0) return finish(false); if (run) for (const o of run.list) if (T()[o.i]?.[0] === 3 && run.still(o)) change(o.i, [0, 0, Math.round(o.x * 10) / 10, Math.round(o.z * 10) / 10]); }
      if (me.ok && me.speed < 2.5) { if (i >= 0) { if (gap(me, house) < 11) tell({ k: 'give', i }); } else { const k = T().findIndex(([s, , x, z]) => s === 0 && gap(me, { x, z }) < 7); if (k >= 0) tell({ k: 'take', i: k }); } }
      if (i >= 0 && tasks[i].soft && me.car === game.car && hp - game.car.health > 5) { hud.say(tasks[i].soft, false); sound.warn(); tell({ k: 'drop', i, x: tasks[i].x, z: tasks[i].z }); } hp = game.car.health;
      if ((tuneT -= dt) < 0) { tuneT = 0.25; hud.clock(left); hud.list(rows()); hud.goal(aim(me)); if (left < 10500 && left > 0 && Math.ceil(left / 1000) !== ended) { ended = Math.ceil(left / 1000); sound.tick(); } }
    },
    get thieves() { return run?.list; },
    allowed: () => false, // friends on one side
    down() { const i = mine(); if (i >= 0) { sent = 0; tell({ k: 'drop', i, x: game.hero.position.x, z: game.hero.position.z }); } field.back(); },
    drawMini(g, X, Y, k = 2) { dots(g, X, Y, 8 / k); }, drawMap(g, X, Y) { dots(g, X, Y, 7); },
    stop(why) { if (why === 'end') match.players.length && (match.data?.t?.every((t) => t[0] === 2) ? sound.win() : sound.fail()); for (const p of [...pins, ...offers.values()]) p.off(); M.guide(null); run?.off(); hud?.off(); },
  };
  function dots(g, X, Y, r) { if (!run || !T()) return; for (const o of run.list) if (T()[o.i]?.[0] === 3) { g.beginPath(); g.arc(X(o.x), Y(o.z), r, 0, 7); g.fillStyle = '#e5484d'; g.strokeStyle = '#fff'; g.lineWidth = r / 3; g.fill(); g.stroke(); } }
}
