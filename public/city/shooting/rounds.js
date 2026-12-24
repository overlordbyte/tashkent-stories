// Rules of the round mode, "Seyf": raiders open one of two safes with a charge, guards stop them.
// Pure functions over a plain state: the browser that hosts the match runs them, everybody else only reads the state.
// A new host goes on from the same state. No three.js and no page in here, so tools/rules.test.mjs plays whole matches in Node.
import { addDrops, takeDrop } from './ground.js';
export const RAID = 0, GUARD = 1; // sides
export const SIDES = ['Qaroqchilar', 'Qoʻriqchilar'];
export const TIME = { buy: 14, live: 115, fuse: 40, over: 6, plant: 3.2, defuse: 7, defuseKit: 4 }; // seconds
export const MONEY = { start: 800, most: 12000, win: 3000, winCharge: 3300, lose: 1500, loseStep: 450, loseMost: 3000, plant: 300, plantLost: 600, defuse: 300, kill: { fists: 1000, knife: 1000, bat: 1000, smg: 500, micro: 500, shotgun: 700, sniper: 150, default: 300 } };
export const GEAR = { vest: { name: 'Zirh', price: 650 }, helmet: { name: 'Zirh va dubulgʻa', price: 1000 }, kit: { name: 'Ajratgich', price: 400, side: GUARD } };
const START = ['knife', 'pistol'], S = 1000, clampMoney = (v) => Math.max(0, Math.min(MONEY.most, v));

export function create({ players, target = 5, map, now }) { // players: [{ id, team }]
  const s = { mode: 'seyf', map, target, round: 0, phase: 'wait', until: now, score: [0, 0], lost: [0, 0], raid: 0, charge: null, last: null, dn: 0, d0: 0, dg: '', p: {} };
  for (const { id, team } of players) s.p[id] = person(team); nextRound(s, now); return s;
}
const person = (team) => ({ team, money: MONEY.start, k: 0, d: 0, a: 0, dmg: 0, mvp: 0, alive: false, here: true, has: [...START], vest: 0, helmet: false, kit: false });
export const side = (s, id) => { const p = s.p[id]; return p ? (p.team === s.raid ? RAID : GUARD) : null; };
const of = (s, sd) => Object.entries(s.p).filter(([, p]) => p.here && (p.team === s.raid ? RAID : GUARD) === sd);
const alive = (s, sd) => of(s, sd).filter(([, p]) => p.alive).length;

function nextRound(s, now) {
  s.round++; s.d0 = s.dn; if (s.round === s.target) { s.raid = 1 - s.raid; s.lost = [0, 0]; for (const p of Object.values(s.p)) fresh(p); } // sides change once, half way
  s.phase = 'buy'; s.until = now + TIME.buy * S; s.last = null;
  for (const p of Object.values(s.p)) { if (!p.alive) bare(p); p.alive = p.here; p.shop = true; }
  const raiders = of(s, RAID); s.charge = raiders.length ? { by: raiders[s.round * 7 % raiders.length][0], at: null, safe: null, boom: 0 } : null;
}
const bare = (p) => { p.has = [...START]; p.vest = 0; p.helmet = false; p.kit = false; }, fresh = (p) => { p.money = MONEY.start; bare(p); p.alive = false; };

function finish(s, winner, why, now) { // winner: side
  const team = winner === RAID ? s.raid : 1 - s.raid; s.score[team]++; s.lost[team] = 0; s.lost[1 - team]++;
  for (const p of Object.values(s.p)) { const won = p.team === team; p.money = clampMoney(p.money + (won ? (why === 'boom' || why === 'defuse' ? MONEY.winCharge : MONEY.win) : Math.min(MONEY.loseMost, MONEY.lose + (s.lost[1 - team] - 1) * MONEY.loseStep) + (winner === GUARD && s.charge?.safe !== null && s.charge?.safe !== undefined ? MONEY.plantLost : 0))); }
  const best = Object.entries(s.p).filter(([, p]) => p.team === team).sort(([, a], [, b]) => (b.rk || 0) - (a.rk || 0))[0]; const mvp = why === 'boom' || why === 'defuse' ? s.charge?.hero ?? best?.[0] : best?.[0]; if (s.p[mvp]) s.p[mvp].mvp++;
  for (const p of Object.values(s.p)) p.rk = 0;
  s.last = { side: winner, team, why, mvp: mvp ?? null }; s.phase = 'over'; s.until = now + TIME.over * S;
}

/** Called several times a second by the host. Returns true when something changed. */
export function tick(s, now) {
  if (s.phase === 'end') return false;
  if (s.phase === 'buy' && now >= s.until) { s.phase = 'live'; s.until = now + TIME.live * S; return true; }
  if (s.phase === 'over' && now >= s.until) { const w = s.score.findIndex((n) => n >= s.target); if (w >= 0) { s.phase = 'end'; s.winner = w; } else nextRound(s, now); return true; }
  if (s.phase === 'live' || s.phase === 'planted') {
    const r = alive(s, RAID), g = alive(s, GUARD), planted = s.phase === 'planted';
    if (planted && now >= s.charge.boom) { finish(s, RAID, 'boom', now); return true; }
    if (!g) { finish(s, RAID, 'wiped', now); return true; }
    if (!r && !planted) { finish(s, GUARD, 'wiped', now); return true; }
    if (!planted && now >= s.until) { finish(s, GUARD, 'time', now); return true; }
  }
  return false;
}

/** Something a player reports. `shop`: id -> { price, slot } of everything for sale. Returns true when the state changed. */
export function act(s, from, d, now, shop = {}) {
  from = String(from); const p = s.p[from]; if (!p || typeof d !== 'object' || !d) return false; const sd = side(s, from), running = s.phase === 'live' || s.phase === 'planted';
  switch (d.k) {
    case 'dead': { // the one who fell says who did it
      if (!p.alive || s.phase === 'end') return false; p.alive = false; p.d++; const by = s.p[String(d.by)];
      if (by && by !== p && by.team !== p.team) { by.k++; by.rk = (by.rk || 0) + 1; by.money = clampMoney(by.money + (MONEY.kill[d.w] ?? MONEY.kill.default)); } else if (by && by !== p) { by.k--; by.money = clampMoney(by.money - 300); }
      damage(s, p, d, String(d.by)); if (s.charge?.by === from) { s.charge.by = null; s.charge.at = spot(d.at); } d.at = spot(d.at); addDrops(s, d); return true; }
    case 'grab': return p.alive && takeDrop(s, d.n);
    case 'dmg': damage(s, p, d); return true; // what a survivor took, at the end of a round
    case 'buy': { if (s.phase !== 'buy' && !(s.phase === 'live' && now < s.until - (TIME.live - 15) * S)) return false; if (!p.alive || d.in === false) return false;
      const g = GEAR[d.id]; if (g) { if (g.side !== undefined && g.side !== sd) return false; const half = d.id === 'helmet' && p.vest >= 100 && !p.helmet ? 350 : g.price; if (p.money < half || (d.id === 'vest' && p.vest >= 100) || (d.id === 'helmet' && p.helmet && p.vest >= 100) || (d.id === 'kit' && p.kit)) return false; p.money -= half; if (d.id === 'kit') p.kit = true; else { p.vest = 100; if (d.id === 'helmet') p.helmet = true; } return true; }
      const w = shop[d.id]; if (!w?.price || p.money < w.price || p.has.includes(d.id)) return false; const same = p.has.filter((id) => group(shop[id]) === group(w)); if (group(w) === 'thrown') { if (same.length >= 3) return false; } else p.has = p.has.filter((id) => !same.includes(id)); p.money -= w.price; p.has.push(d.id); return true; }
    case 'has': if (Array.isArray(d.l) && d.l.length <= 8) { p.has = d.l.map(String); p.vest = Math.max(0, Math.min(100, +d.vest || 0)); p.helmet = !!d.helmet; return true; } return false; // picked up, dropped or thrown
    case 'pick': if (running && sd === RAID && p.alive && s.charge && !s.charge.by && s.charge.safe === null) { s.charge.by = from; s.charge.at = null; return true; } return false;
    case 'leave': if (s.charge?.by === from && s.charge.safe === null) { s.charge.by = null; s.charge.at = spot(d.at); return true; } return false;
    case 'plant': if (s.phase === 'live' && p.alive && s.charge?.by === from && (d.safe === 0 || d.safe === 1)) { Object.assign(s.charge, { by: null, at: spot(d.at), safe: d.safe, boom: now + TIME.fuse * S, hero: from }); s.phase = 'planted'; s.until = s.charge.boom; p.money = clampMoney(p.money + MONEY.plant); return true; } return false;
    case 'defuse': if (s.phase === 'planted' && p.alive && sd === GUARD && now < s.charge.boom) { p.money = clampMoney(p.money + MONEY.defuse); s.charge.hero = from; finish(s, GUARD, 'defuse', now); return true; } return false;
  }
  return false;
}
const group = (w) => (!w ? null : w.slot === 1 ? 'melee' : w.slot === 2 ? 'pistol' : w.slot === 6 ? 'thrown' : 'main');
export const groupOf = group;
const spot = (a) => (Array.isArray(a) && a.length === 3 && a.every(Number.isFinite) ? a.map((v) => Math.round(v * 100) / 100) : [0, 0, 0]);
function damage(s, p, d, killer) { for (const [id, n] of Object.entries(d.from || {})) { const q = s.p[id]; if (!q || q === p || q.team === p.team || !(n > 0)) continue; q.dmg += Math.min(200, Math.round(n)); if (killer !== undefined && id !== killer && n >= 35) q.a++; } }

/** Somebody is gone for good. `at`: where they last were, a carried charge lies there. */
export function left(s, id, at) { const p = s.p[id]; if (!p) return false; p.here = p.alive = false; if (s.charge?.by === String(id)) { s.charge.by = null; s.charge.at = spot(at); } return true; }

export function result(s, names = {}) {
  const rows = Object.entries(s.p).map(([id, p]) => ({ i: +id, name: names[id] || '?', team: p.team, score: p.k * 2 + p.a + p.mvp * 2, cells: { Yiqitdi: p.k, Yordam: p.a, Yiqildi: p.d, Zarar: p.dmg, Yulduz: p.mvp } })).sort((a, b) => b.score - a.score);
  return { title: 'Seyf', winner: s.winner, teams: [0, 1].map((t) => ({ name: teamName(t), score: s.score[t] })), rows, rewards: Object.fromEntries(rows.map((r) => [r.i, 5000 + (r.team === s.winner ? 10000 : 0) + Math.min(20, Math.max(0, r.cells.Yiqitdi)) * 1000])) };
}
export const teamName = (t) => ['Lochinlar', 'Qoplonlar'][t];
