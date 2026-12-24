// Rules of "Oxirgi qahramon", last one (or last squad) standing. Pure functions over a plain state, like rounds.js.
import { rng } from './zone.js';
import { bit, setBit, addDrops, takeDrop } from './ground.js';
export const TIME = { fly: 32, down: 45, raise: 5, end: 3 }; // seconds
const S = 1000;

export function create({ players, squad = 2, map, now, seed, pace = 1 }) { // players: [{ id, team }], team = number of the squad
  const s = { mode: 'oxirgi', map, squad, pace, seed, phase: 'fly', start: now, until: now + TIME.fly * S, got: '', dn: 0, dg: '', cars: {}, p: {}, squads: 0, winner: null };
  for (const { id, team } of players) s.p[id] = { team, k: 0, a: 0, dmg: 0, alive: true, down: 0, here: true, place: 0 };
  s.squads = new Set(players.map((p) => p.team)).size; return s;
}
const mates = (s, team) => Object.values(s.p).filter((p) => p.team === team), standing = (s, team) => mates(s, team).some((p) => p.here && p.alive);
export const squadsLeft = (s) => new Set(Object.values(s.p).filter((p) => p.here && p.alive).map((p) => p.team)).size;
export const alive = (s) => Object.values(s.p).filter((p) => p.here && p.alive).length;

function out(s) { // squads with nobody standing get their place; the last one wins
  let changed = false; const teams = [...new Set(Object.values(s.p).map((p) => p.team))], gone = teams.filter((t) => !standing(s, t) && mates(s, t).some((p) => !p.place)), left = teams.filter((t) => standing(s, t)).length;
  for (const t of gone) { for (const p of mates(s, t)) { p.place = left + 1; p.down = 0; } changed = true; }
  return changed;
}
export function tick(s, now) {
  if (s.phase === 'end') return false; let c = false;
  if (s.phase === 'fly' && now >= s.until) { s.phase = 'live'; c = true; }
  for (const p of Object.values(s.p)) if (p.down && now >= p.down) { p.down = 0; c = true; }
  if (out(s)) c = true;
  if (s.phase !== 'over' && squadsLeft(s) <= 1) { const w = Object.values(s.p).find((p) => p.here && p.alive) || Object.values(s.p).sort((a, b) => a.place - b.place)[0]; s.winner = w ? w.team : 0; for (const p of mates(s, s.winner)) p.place = 1; s.phase = 'over'; s.until = now + TIME.end * S; c = true; }
  else if (s.phase === 'over' && now >= s.until) { s.phase = 'end'; c = true; }
  return c;
}

const spot = (a) => (Array.isArray(a) && a.length === 3 && a.every(Number.isFinite) ? a.map((v) => Math.round(v * 100) / 100) : null);
export function act(s, from, d, now) {
  from = String(from); const p = s.p[from]; if (!p || !d || typeof d !== 'object') return false;
  switch (d.k) {
    case 'dead': { if (!p.alive || s.phase === 'over' || s.phase === 'end') return false; p.alive = false; const id = String(d.by), by = s.p[id]; if (by && by !== p && by.team !== p.team) by.k++; for (const [q, n] of Object.entries(d.from || {})) { const o = s.p[q]; if (!o || o === p || o.team === p.team || !(n > 0)) continue; o.dmg += Math.min(200, Math.round(n)); if (q !== id && n >= 35) o.a++; }
      p.down = standing(s, p.team) ? now + TIME.down * S : 0; d.at = spot(d.at); addDrops(s, d); return true; }
    case 'raise': { const q = s.p[String(d.id)]; if (!p.alive || !q || q === p || q.team !== p.team || !q.down || now > q.down) return false; q.alive = true; q.down = 0; return true; } // a mate helps somebody up
    case 'take': if (!p.alive || !Number.isInteger(d.n) || d.n < 0 || d.n > 999 || bit(s.got, d.n)) return false; s.got = setBit(s.got, d.n); return true; // whoever asks first
    case 'grab': return p.alive && takeDrop(s, d.n);
    case 'drop': d.at = spot(d.at); return p.alive && !!d.at && addDrops(s, d);
    case 'car': { const n = String(d.n), c = s.cars[n]; if (!p.alive || !/^\d{1,2}$/.test(n) || (c && c.by >= 0)) return false; for (const q of Object.values(s.cars)) if (q.by === Number(from)) q.by = -1; s.cars[n] = { ...(c || {}), by: Number(from) }; return true; } // one driver for each car
    case 'park': { const c = s.cars[String(d.n)], at = spot(d.at); if (!c || c.by !== Number(from) || !at) return false; Object.assign(c, { by: -1, at, h: +d.h || 0, hp: Math.max(0, Math.min(100, Math.round(+d.hp || 0))) }); return true; }
  }
  return false;
}
export function left(s, id, at) { const p = s.p[id]; if (!p) return false; p.here = false; p.alive = false; for (const c of Object.values(s.cars)) if (c.by === +id) { c.by = -1; if (spot(at)) c.at = spot(at); } return true; }

export function result(s, names = {}) {
  const rows = Object.entries(s.p).map(([id, p]) => ({ i: +id, name: names[id] || '?', team: p.team, score: p.place, cells: { Oʻrin: p.place, Yiqitdi: p.k, Yordam: p.a, Zarar: p.dmg } })).sort((a, b) => a.score - b.score || b.cells.Yiqitdi - a.cells.Yiqitdi);
  return { title: 'Oxirgi qahramon', winner: s.winner, teams: [...new Set(rows.map((r) => r.team))].map((t) => ({ name: `${t + 1}-guruh`, score: rows.find((r) => r.team === t).score })), rows, rewards: Object.fromEntries(rows.map((r) => [r.i, ({ 1: 25000, 2: 12000, 3: 8000 }[r.score] || 4000) + Math.min(15, r.cells.Yiqitdi) * 1500])) };
}

// ---------- what lies where: the same for everybody, from the seed. kind: [weight, amount]
const LOOT = [['pistol', 9], ['revolver', 4], ['smg', 8], ['micro', 6], ['shotgun', 6], ['autoshotgun', 2], ['rifle', 8], ['carbine', 7], ['bullpup', 4], ['dmr', 3], ['sniper', 2], ['lmg', 2], ['knife', 2], ['bat', 3], ['ammo', 22], ['med', 11], ['choy', 9], ['vest', 7], ['helmet', 6], ['frag', 5], ['smoke', 4], ['flash', 3]];
export function loot(points, seed, known = () => true) { // points: [[x, z], ...]
  const R = rng(seed ^ 0x100f), list = LOOT.filter(([id]) => known(id)), all = list.reduce((n, q) => n + q[1], 0), items = [];
  const pick = () => { let r = R() * all; for (const [id, w] of list) if ((r -= w) <= 0) return id; return list[0][0]; }, gun = (id) => !/^(ammo|med|choy|vest|helmet|frag|smoke|flash|knife|bat)$/.test(id);
  points.forEach(([x, z]) => { if (R() < 0.12) return; const k = R() < 0.45 ? 2 : 1; for (let i = 0; i < k; i++) { const id = pick(), a = R() * 6.28; items.push({ n: items.length, id, x: x + Math.cos(a) * 0.9 * i, z: z + Math.sin(a) * 0.9 * i }); if (gun(id)) items.push({ n: items.length, id: 'ammo', x: x + Math.cos(a + 2) * 0.8, z: z + Math.sin(a + 2) * 0.8 }); } });
  return items;
}
/** The plane's way over the area: from one side to the other, a little off the middle. */
export function flight({ x, z, r }, seed, start) { const R = rng(seed ^ 0xf17e), a = R() * 6.2832, o = (R() - 0.5) * r * 0.7, c = Math.cos(a), s = Math.sin(a), L = r * 1.25; return { heading: Math.atan2(c, s), at(now) { const u = Math.min(1.3, (now - start) / (TIME.fly * 1000 - 4000)); return [x - s * o + c * L * (u * 2 - 1), 320, z + c * o + s * L * (u * 2 - 1)]; } }; }
