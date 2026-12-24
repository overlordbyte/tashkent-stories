// The players of the city: who is here, who is near whom, chat, and hits between players.
// Each player's browser moves its own character and car; this checks the shape of what it sends and forwards it.
// Several copies may run at once (Vercel): with a bus they tell each other about their players, so everybody meets everybody.
import { createHmac, randomBytes, timingSafeEqual } from 'node:crypto';

const RATE = 15; // state messages a second
const NEAR = 350, MOST = 32; // metres, and how many players one player is sent in full
const MATCH = 1200; // metres, for players in the same match; players in different matches never meet
const HELD = 60, MAIL = 6000; // private messages kept for a player whose line broke; bytes of one
const MAX_PER_ADDRESS = 20, CITY = 40000, FAR = 1e9;
const GRACE = 5000; // ms to come back after a broken line before the others are told
const SILENT = 9000; // ms without news from another copy before its players are gone
const MAX_BYTES = 7500; // of one bus message

// ---------- checking what a browser sends
const num = (v, a, b) => typeof v === 'number' && v >= a && v <= b; // also refuses NaN
const all = (list, from, to, a, b) => { for (let i = from; i < to; i++) if (!num(list[i], a, b)) return false; return true; };
/** { k: clock, p: [x, y, z, heading, speed, mode, health, bits], c: car or null, w: wanted level, r: [player, seat] or null } */
function cleanState(d) {
  const p = d.p, c = d.c ?? null, w = d.w ?? 0;
  if (!num(d.k, 0, 1e12) || !num(w, 0, 5) || !Array.isArray(p) || p.length !== 8) return null;
  if (!num(p[0], -CITY, CITY) || !num(p[1], -100, 1000) || !num(p[2], -CITY, CITY) || !all(p, 3, 5, -100, 100) || !Number.isInteger(p[5]) || !num(p[5], 0, 8) || !num(p[6], 0, 100) || !Number.isInteger(p[7]) || !num(p[7], 0, 255)) return null;
  // [model, colour, x, y, z, quaternion x4, velocity x3, steer, health, bits]
  if (c !== null) {
    if (!Array.isArray(c) || c.length !== 15 || typeof c[0] !== 'string' || !/^[a-z][a-z0-9-]{0,19}$/.test(c[0]) || (c[1] !== null && !(typeof c[1] === 'string' && /^#[0-9a-f]{6}(\/[0-9a-zA-Z]{1,24})?$/.test(c[1])))) return null;
    if (!num(c[2], -CITY, CITY) || !num(c[3], -100, 1000) || !num(c[4], -CITY, CITY) || !all(c, 5, 9, -1.01, 1.01) || !all(c, 9, 12, -150, 150) || !num(c[12], -1.01, 1.01) || !num(c[13], 0, 100) || !Number.isInteger(c[14]) || !num(c[14], 0, 255)) return null;
  }
  const r = Array.isArray(d.r) && d.r.length === 2 && Number.isInteger(d.r[0]) && Number.isInteger(d.r[1]) && num(d.r[1], 1, 7) ? d.r : null; // in whose car I ride, and on which seat
  return { k: d.k, p, c, w, b: cleanHand(d.b), r };
}
// Weapons (the combat plugin): what is in the hand, a shot others should see, a hit the shooter claims
const word = (s) => typeof s === 'string' && /^[a-z][a-z0-9-]{0,19}$/i.test(s), vec = (v, m) => Array.isArray(v) && v.length === 3 && all(v, 0, 3, -m, m);
const cleanHand = (b) => (Array.isArray(b) && b.length <= 8 && b.every((v) => v === null || typeof v === 'boolean' || num(v, -CITY, CITY) || word(v)) ? b : null);
const REGIONS = ['head', 'torso', 'armL', 'armR', 'legL', 'legR'], REACH = 300;
/** What a player tells everybody about themselves (the room they are in). `w` in it is the match they are playing. */
const cleanTag = (v) => { if (!v || typeof v !== 'object' || Array.isArray(v)) return null; const s = JSON.stringify(v); return s.length <= 400 ? v : null; };
const worldOf = (tag) => (typeof tag?.w === 'string' ? tag.w.slice(0, 40) : '');
const cleanText = (t) => (typeof t === 'string' ? t.replace(/[\p{C}\p{Zl}\p{Zp}]+/gu, ' ').replace(/\s+/g, ' ').trim().slice(0, 160) : '');

const TICKET_LIFE = 3600e3;

/**
 * bus: see bus.mjs, or null when this is the only copy. secret: signs the tickets with which a player comes back as the same person.
 * life: ms after which a browser should open a fresh line (the host cuts long connections), 0 for never.
 * guests: let players in without an account.
 */
export function createCity({ bus = null, secret = randomBytes(32), life = 0, maxPlayers = 200, guests = false } = {}) {
  const node = randomBytes(6).toString('hex'), players = new Map(), addresses = new Map(), copies = new Map(); // copy -> when it was last heard
  let timers = null, ready = null, heardSelf = 0, sending = false, beats = 0, here = 0; // here: how many players hold a line to this copy

  // ---------- telling players
  const send = (p, data) => { if (p.ws?.readyState === 1) p.ws.send(typeof data === 'string' ? data : JSON.stringify(data)); };
  const post = (data) => (bus ? bus.send(JSON.stringify({ n: node, ...data })) : false);
  /** `far`: also to the players of the other copies */
  function everyone(data, but, far = false) { const s = JSON.stringify(data); for (const p of players.values()) if (p !== but) send(p, s); if (far && copies.size) post({ e: data }); }
  const tell = (p, data) => (p.ws || p.mine ? send(p, data) : post({ to: p.id, d: data }));
  /** A private message: nothing may get lost while somebody changes their line. */
  function mail(p, data) { if (p.ws || !p.mine) tell(p, data); else if (p.held.length < HELD) p.held.push(data); }
  const range = (a, b) => (a.world !== b.world ? 0 : a.world ? MATCH : NEAR);
  function nearby(x, z, r, world, data, but) { const s = JSON.stringify(data); for (const p of players.values()) if (p !== but && p.mine && p.placed && p.world === world && Math.hypot(p.x - x, p.z - z) < r) send(p, s); }
  function around(me, r, data) { nearby(me.x, me.z, r, me.world, data, me); if (reaches(me, r)) post({ e: data, at: [me.x, me.z, r, me.world] }); }
  /** Is a player of another copy within r metres (and a bit, their place is up to a second old)? */
  function reaches(me, r) { if (copies.size) for (const p of players.values()) if (!p.mine && p.placed && p.world === me.world && Math.hypot(p.x - me.x, p.z - me.z) < r + 150) return true; return false; }
  const place = (p, x, z, cx, cz) => { p.x = x; p.z = z; p.cx = cx; p.cz = cz; p.placed = true; p.at = Date.now(); };

  // ---------- names and tickets
  const taken = (name) => { const n = name.toLowerCase(); for (const p of players.values()) if (p.name.toLowerCase() === n) return true; return false; };
  function freeName(account) {
    if (account) { if (!taken(account)) return account; for (let i = 2; ; i++) if (!taken(`${account} (${i})`)) return `${account} (${i})`; } // the same account in a second window
    for (;;) { const n = `Mehmon ${100 + Math.floor(Math.random() * 9900)}`; if (!taken(n)) return n; }
  }
  const sign = (text) => createHmac('sha256', secret).update('toshkent-chipta ' + text).digest('base64url');
  const ticketFor = (p) => { const t = Buffer.from(JSON.stringify([p.id, p.name, Date.now()])).toString('base64url'); return `${t}.${sign(t)}`; };
  function readTicket(ticket) {
    const [t, mac] = String(ticket || '').split('.'); if (!t || !mac) return null; const a = Buffer.from(mac), b = Buffer.from(sign(t));
    if (a.length !== b.length || !timingSafeEqual(a, b)) return null;
    const known = JSON.parse(Buffer.from(t, 'base64url')); return Date.now() - known[2] < TICKET_LIFE ? known : null; // every "hi" brings a new one
  }

  // ---------- players of this copy
  /** Resolves when the bus has had a moment to say who else is in the city. */
  function wake() {
    if (!timers) { timers = [setInterval(round, 1000 / RATE), setInterval(second, 1000), setInterval(pulse, 20000)]; heardSelf = Date.now(); beats = 0; }
    if (!bus) return null;
    return (ready ??= Promise.race([new Promise((ok) => { bus.start(hear, () => { heardSelf = Date.now(); report(true); setTimeout(ok, 350); }); }), new Promise((ok) => setTimeout(ok, 2500))]));
  }
  let ending = null;
  function sleep() { timers?.forEach(clearInterval); timers = ready = null; players.clear(); copies.clear(); ending = bus?.stop(); }

  /** account: name of the signed-in player or null; ticket: what an earlier "hi" gave this player; address: for the limit per network */
  async function join(ws, { account = null, ticket = null, address = '' } = {}) {
    if (here >= maxPlayers || (addresses.get(address) || 0) >= MAX_PER_ADDRESS) return ws.close(4003, 'full');
    const known = readTicket(ticket); if (!known && !account && !guests) return ws.close(4004, 'account'); // the browser waits for a sign-in
    here++; addresses.set(address, (addresses.get(address) || 0) + 1);
    let me = null; ws.on('error', () => {});
    ws.on('close', (code) => {
      here--; const n = addresses.get(address) - 1; if (n > 0) addresses.set(address, n); else addresses.delete(address);
      if (me && players.get(me.id) === me) { me.ws = null; me.gone = code === 1006 ? Date.now() : 1; if (me.gone === 1) sweep(); } // 1006: the line broke, they may be back in a moment
    });
    await wake(); if (ws.readyState !== 1) return;
    const old = known && players.get(known[0]);
    // a time-based id: unique across copies, and whoever came later has the higher one
    me = { id: known?.[0] ?? Date.now() * 1000 + Math.floor(Math.random() * 1000), name: known?.[1] ?? freeName(account), ws, mine: true, since: Date.now(), gone: 0, x: 0, z: 0, cx: FAR, cz: FAR, placed: false, seq: 0, packed: null, told: 0, wanted: 0, seen: new Map(), alive: true, budget: 60, chat: 4, shots: 20, letters: 120, throws: 2, tags: 6, tag: null, world: '', held: [], at: 0, last: Date.now() };
    if (old) { Object.assign(me, { x: old.x, z: old.z, cx: old.cx, cz: old.cz, placed: old.placed, seq: old.seq, packed: old.packed, at: old.at, wanted: old.wanted, tag: old.tag, world: old.world }); }
    players.set(me.id, me); old?.ws?.close(4001, 'replaced');
    send(me, { t: 'hi', id: me.id, name: me.name, rate: RATE, ticket: ticketFor(me), ...(life && { renew: Math.round(life * (0.9 + Math.random() * 0.1)) }), players: [...players.values()].filter((p) => p !== me).map((p) => [p.id, p.name, p.tag]) });
    for (const d of old?.held?.splice(0) ?? []) send(me, d);
    if (!old) everyone({ t: 'join', id: me.id, name: me.name, ...(known && { quiet: 1 }) }, me);
    if (bus) report();
    ws.on('pong', () => { me.alive = true; });
    ws.on('message', (raw, binary) => { message(me, raw, binary, players.get(me.id) !== me); });
  }

  /** late: sent on a line that has just been replaced; only private messages still count */
  function message(me, raw, binary, late = false) {
    const now = Date.now(), passed = (now - me.last) / 1000; me.last = now;
    me.budget = Math.min(60, me.budget + passed * 40); me.chat = Math.min(4, me.chat + passed / 2); me.shots = Math.min(20, me.shots + passed * 15);
    me.letters = Math.min(120, me.letters + passed * 60); me.throws = Math.min(2, me.throws + passed); me.tags = Math.min(6, me.tags + passed * 2);
    if (binary || --me.budget < 0) { if (me.budget < -200) me.ws.close(1008, 'too fast'); return; }
    let d; try { d = JSON.parse(raw); } catch { return me.ws.close(1007, 'bad data'); }
    if (d?.t === 'to') { // { to: id or ids, d } from one player to others: rooms, matches, setting up voice
      if (raw.length > MAIL || d.d === undefined) return; const ids = Array.isArray(d.to) ? new Set(d.to.slice(0, 16)) : [d.to];
      for (const id of ids) { const v = players.get(id); if (!v || v.id === me.id || me.letters < 1) continue; me.letters--; mail(v, { t: 'from', id: me.id, d: d.d }); }
      return;
    }
    if (late) return;
    if (d?.t === 'time') return send(me, { t: 'time', k: num(d.k, 0, 1e12) ? d.k : 0, now });
    if (d?.t === 'tag') { if (me.tags < 1) return; me.tags--; retag(me, cleanTag(d.v)); if (copies.size) report(); return; }
    if (d?.t === 's') {
      const s = cleanState(d); if (!s) return;
      place(me, s.p[0], s.p[2], ...(s.c ? [s.c[2], s.c[4]] : [FAR, FAR])); me.wanted = Math.round(s.w); me.seq++; me.packed = JSON.stringify([me.id, s.k, s.p, s.c, s.b, s.r]);
    } else if (d?.t === 'shot') {
      if (!me.packed || me.shots < 1 || !word(d.weapon) || !vec(d.origin, CITY) || !vec(d.direction, 1.01) || !Number.isInteger(d.seed) || Math.hypot(d.origin[0] - me.x, d.origin[2] - me.z) > 12) return;
      me.shots--; around(me, NEAR, { t: 'shot', id: me.id, weapon: d.weapon, origin: d.origin, direction: d.direction, seed: d.seed });
    } else if (d?.t === 'hit') { // the server knows where both are, so nobody can be hit from across the city
      const v = players.get(d.to); if (!me.packed || !v?.placed || v === me || v.world !== me.world || me.shots < 0.5 || !word(d.weapon) || !REGIONS.includes(d.region) || !num(d.damage, 0, 100)) return;
      const dx = v.x - me.x, dz = v.z - me.z, far = Math.hypot(dx, dz); if (far > (me.world ? MATCH : REACH)) return;
      me.shots -= 0.5; tell(v, { t: 'hit', id: me.id, weapon: d.weapon, region: d.region, damage: d.damage, dir: far ? [dx / far, 0, dz / far] : [0, 0, 1] });
    } else if (d?.t === 'throw') { // a grenade; everybody nearby lets the same one fly
      if (!me.packed || me.throws < 1 || !word(d.weapon) || !vec(d.origin, CITY) || !vec(d.velocity, 25) || Math.hypot(...d.velocity) > 25 || !num(d.fuse, 0, 10) || !Number.isInteger(d.seed) || Math.hypot(d.origin[0] - me.x, d.origin[2] - me.z) > 12) return;
      me.throws--; around(me, NEAR, { t: 'throw', id: me.id, weapon: d.weapon, origin: d.origin, velocity: d.velocity, fuse: d.fuse, seed: d.seed });
    } else if (d?.t === 'punch') {
      if (!me.packed || me.shots < 1) return; me.shots--; around(me, 60, { t: 'punch', id: me.id });
    } else if (d?.t === 'dent') { // a bullet or a bat on the other player's car; `at` is a place on that car
      const v = players.get(d.to); if (!me.packed || !v?.placed || v === me || v.world !== me.world || me.shots < 0.5 || !word(d.weapon) || !vec(d.at, 9) || Math.hypot(v.cx - me.x, v.cz - me.z) > (me.world ? MATCH : REACH)) return;
      me.shots -= 0.5; tell(v, { t: 'dent', id: me.id, weapon: d.weapon, at: d.at, n: num(d.n, 1, 12) ? Math.round(d.n) : 1 });
    } else if (d?.t === 'bump') { // half of a crash between two cars; `at` is a place on the other car
      const v = players.get(d.to), pair = (a, m) => Array.isArray(a) && a.length === 2 && all(a, 0, 2, -m, m); if (!me.packed || !v?.placed || v === me || v.world !== me.world || me.shots < 2) return;
      if (!num(d.impulse, 0, 4e5) || !num(d.speed, 0, 100) || !pair(d.dir, 1.01) || !pair(d.at, 8) || Math.hypot(v.cx - me.cx, v.cz - me.cz) > 40) return;
      me.shots -= 2; tell(v, { t: 'bump', id: me.id, impulse: d.impulse, speed: d.speed, dir: d.dir, at: d.at });
    } else if (d?.t === 'c') {
      const m = cleanText(d.m); if (!m) return;
      if (me.chat < 1) return send(me, { t: 'slow' });
      me.chat--; everyone({ t: 'c', id: me.id, m }, null, true);
    }
  }

  function retag(p, tag) { if (JSON.stringify(tag) === JSON.stringify(p.tag)) return; p.tag = tag; p.world = worldOf(tag); everyone({ t: 'tag', id: p.id, v: tag }); }
  function drop(p) { players.delete(p.id); for (const q of players.values()) q.seen.delete(p.id); everyone({ t: 'left', id: p.id }); }
  function sweep() {
    const now = Date.now(), left = [];
    for (const p of [...players.values()]) if (p.mine ? p.gone && now - p.gone > GRACE : now - p.heard > SILENT) { if (p.mine) left.push(p.id); drop(p); }
    for (const [c, t] of copies) if (now - t > SILENT) copies.delete(c);
    if (left.length && copies.size) post({ x: left });
    if (!here && ![...players.values()].some((p) => p.mine)) (left.length && copies.size && bus ? setTimeout(() => { if (!here) sleep(); }, 200) : sleep());
  }

  // ---------- rounds
  let turn = 0;
  function round() { // the players around each player
    const now = Date.now(); turn++;
    for (const me of players.values()) {
      if (!me.ws || !me.packed || me.ws.bufferedAmount > 65536) continue; // not in the city yet, or a slow line: the next round has newer data
      const near = [];
      for (const p of players.values()) { if (p === me || !p.packed || (!p.mine && now - p.at > 3000)) continue; const d = Math.hypot(p.x - me.x, p.z - me.z); if (d < range(me, p)) near.push([d, p]); }
      if (near.length > MOST) { near.sort((a, b) => a[0] - b[0]); near.length = MOST; }
      const out = []; for (const [, p] of near) if (me.seen.get(p.id) !== p.seq) { me.seen.set(p.id, p.seq); out.push(p.packed); }
      if (out.length) send(me, `{"t":"s","l":[${out}]}`);
    }
    if (copies.size && turn % 2 && !sending) { // what the other copies need to show my players to theirs; a slow bus skips rounds instead of queueing
      const list = []; for (const p of players.values()) if (p.mine && p.packed && p.told !== p.seq && reaches(p, range(p, p))) { p.told = p.seq; list.push(p.packed); }
      if (list.length) { sending = true; Promise.all(parts(list).map((l) => bus.send(`{"n":"${node}","s":[${l}]}`))).finally(() => { sending = false; }); }
    }
  }
  function second() { // where everybody is, for the maps and the list
    sweep(); if (!timers) return;
    if (bus) { if (Date.now() - heardSelf > 25000) { heardSelf = Date.now(); bus.reset(); } else if (copies.size || beats % 8 === 0) report(); beats++; }
    everyone({ t: 'm', l: [...players.values()].filter((p) => p.placed).map((p) => [p.id, Math.round(p.x), Math.round(p.z), p.wanted]) });
  }
  function pulse() { for (const p of players.values()) { if (!p.ws) continue; if (!p.alive) { p.ws.terminate(); continue; } p.alive = false; p.ws.ping(); } }

  // ---------- the other copies
  function parts(list) { const out = [[]]; let n = 0; for (const s of list) { const b = Buffer.byteLength(s) + 1; if (n + b > MAX_BYTES - 200) { out.push([]); n = 0; } out.at(-1).push(s); n += b; } return out; }
  /** My players, for the other copies. ask: they answer with theirs. */
  function report(ask = false) {
    const list = [...players.values()].filter((p) => p.mine).map((p) => JSON.stringify([p.id, p.name, p.since, p.placed ? [Math.round(p.x), Math.round(p.z), Math.round(p.cx), Math.round(p.cz), p.wanted] : null, p.tag]));
    for (const l of parts(list)) bus.send(`{"n":"${node}",${ask ? '"ask":1,' : ''}"h":[${l}]}`);
  }
  function hear(text) {
    let m; try { m = JSON.parse(text); } catch { return; } const now = Date.now();
    if (m.n === node) { heardSelf = now; return; } if (!timers || !m.n) return;
    const fresh = !copies.has(m.n); copies.set(m.n, now); if (m.ask || fresh) report();
    if (m.h) for (const [id, name, since, at, tag] of m.h) {
      let p = players.get(id), moved = null;
      if (p?.mine) { if (since <= p.since) continue; const ws = p.ws; p.ws = null; p.mine = false; ws?.close(4001, 'replaced'); moved = p.held.splice(0); } // came back through the other copy
      if (!p) { p = { id, name, ws: null, mine: false, x: 0, z: 0, cx: FAR, cz: FAR, placed: false, seq: 0, packed: null, wanted: 0, seen: new Map(), at: 0, tag: null, world: '', held: [] }; players.set(id, p); everyone({ t: 'join', id, name, ...(now - since > 4000 && { quiet: 1 }) }); }
      p.copy = m.n; p.since = since; p.heard = now; if (at) { [p.x, p.z, p.cx, p.cz, p.wanted] = at; p.placed = true; }
      retag(p, cleanTag(tag)); for (const d of moved ?? []) tell(p, d);
    }
    if (m.s) for (const s of m.s) { const p = players.get(s[0]); if (!p || p.copy !== m.n || p.mine) continue; place(p, s[2][0], s[2][2], ...(s[3] ? [s[3][2], s[3][4]] : [FAR, FAR])); p.packed = JSON.stringify(s); p.seq++; p.heard = now; }
    if (m.x) for (const id of m.x) { const p = players.get(id); if (p && !p.mine && p.copy === m.n) drop(p); }
    if (m.e) { if (m.at) nearby(...m.at.slice(0, 3), m.at[3] ?? '', m.e); else everyone(m.e); }
    if (m.to) { const p = players.get(m.to); if (p?.mine) mail(p, m.d); }
  }

  return {
    join, get size() { return players.size; },
    /** Does this ticket still open the city by itself? */
    knows: (ticket) => !!readTicket(ticket),
    /** When nobody is left here and the bus is closed; at most ms. */
    async quiet(ms = GRACE + 2000) { const end = Date.now() + ms; while (timers && !here && Date.now() < end) await new Promise((ok) => setTimeout(ok, 250)); await ending; },
    close() { for (const p of players.values()) p.ws?.close(1001); },
  };
}

/** Browsers let any page open a WebSocket and send the cookie along, so only our own pages are let in. */
export function ownPage(origin, host, others = []) { if (others.includes(origin)) return true; try { return new URL(origin).hostname === new URL('http://' + host).hostname; } catch { return false; } }
