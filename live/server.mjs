// Real-time service: tells every player what the players near them are doing, and passes chat on.
// Each player's browser moves its own character and car; this server checks the shape of what it sends and forwards it.
// Nothing is written to the database. Names come from the same sign-in cookie as the site; without one the player is a guest.
import { createHash } from 'node:crypto';
import { createServer } from 'node:http';
import { WebSocketServer } from 'ws';
import pg from 'pg';

const env = process.env, PORT = Number(env.LIVE_PORT) || 3001;
const ORIGINS = (env.LIVE_ORIGINS || '').split(',').map((s) => s.trim()).filter(Boolean); // only when the site is on another host name
const RATE = 15; // state messages a second
const NEAR = 350, MOST = 32; // metres, and how many players one player is sent in full
const MAX_PLAYERS = Number(env.LIVE_MAX) || 200, MAX_PER_ADDRESS = 20;
const CITY = 40000, COOKIE = 'toshkent_kirish';

// ---------- who is it
const pool = env.PGHOST ? new pg.Pool({ max: 3, connectionTimeoutMillis: 3000, idleTimeoutMillis: 30000 }) : null;
pool?.on('error', (e) => console.error('PostgreSQL:', e.message));

/** The account name behind the cookie, or null. A missing table or a database that is down also means a guest. */
async function accountName(cookies = '') {
  const token = cookies.split(';').map((c) => c.trim()).find((c) => c.startsWith(COOKIE + '='))?.slice(COOKIE.length + 1);
  if (!pool || !token) return null;
  try {
    const { rows } = await pool.query('SELECT p.name FROM sessions s JOIN players p ON p.id = s.player_id WHERE s.token_hash = $1 AND s.expires_at > now()', [createHash('sha256').update(decodeURIComponent(token)).digest()]);
    return rows[0]?.name ?? null;
  } catch (e) { console.error('sign-in check:', e.message || e.code); return null; }
}
const taken = (name) => { const n = name.toLowerCase(); for (const p of players.values()) if (p.name.toLowerCase() === n) return true; return false; };
function freeName(account) {
  if (account) { if (!taken(account)) return account; for (let i = 2; ; i++) if (!taken(`${account} (${i})`)) return `${account} (${i})`; } // the same account in a second window
  for (;;) { const n = `Mehmon ${100 + Math.floor(Math.random() * 9900)}`; if (!taken(n)) return n; }
}

// ---------- checking what a browser sends
const num = (v, a, b) => typeof v === 'number' && v >= a && v <= b; // also refuses NaN
const all = (list, from, to, a, b) => { for (let i = from; i < to; i++) if (!num(list[i], a, b)) return false; return true; };
/** { k: clock, p: [x, y, z, heading, speed, mode, health, bits], c: car or null, w: wanted level } */
function cleanState(d) {
  const p = d.p, c = d.c ?? null, w = d.w ?? 0;
  if (!num(d.k, 0, 1e12) || !num(w, 0, 5) || !Array.isArray(p) || p.length !== 8) return null;
  if (!num(p[0], -CITY, CITY) || !num(p[1], -100, 1000) || !num(p[2], -CITY, CITY) || !all(p, 3, 5, -100, 100) || !Number.isInteger(p[5]) || !num(p[5], 0, 7) || !num(p[6], 0, 100) || !Number.isInteger(p[7]) || !num(p[7], 0, 255)) return null;
  // [model, colour, x, y, z, quaternion x4, velocity x3, steer, health, bits]
  if (c !== null) {
    if (!Array.isArray(c) || c.length !== 15 || typeof c[0] !== 'string' || !/^[a-z][a-z0-9-]{0,19}$/.test(c[0]) || (c[1] !== null && !(typeof c[1] === 'string' && /^#[0-9a-f]{6}$/.test(c[1])))) return null;
    if (!num(c[2], -CITY, CITY) || !num(c[3], -100, 1000) || !num(c[4], -CITY, CITY) || !all(c, 5, 9, -1.01, 1.01) || !all(c, 9, 12, -150, 150) || !num(c[12], -1.01, 1.01) || !num(c[13], 0, 100) || !Number.isInteger(c[14]) || !num(c[14], 0, 255)) return null;
  }
  return { k: d.k, p, c, w, b: cleanHand(d.b) };
}
// Weapons (the combat plugin): what is in the hand, a shot others should see, a hit the shooter claims
const word = (s) => typeof s === 'string' && /^[a-z][a-z0-9-]{0,19}$/i.test(s), vec = (v, m) => Array.isArray(v) && v.length === 3 && all(v, 0, 3, -m, m);
const cleanHand = (b) => (Array.isArray(b) && b.length <= 8 && b.every((v) => v === null || typeof v === 'boolean' || num(v, -CITY, CITY) || word(v)) ? b : null);
const REGIONS = ['head', 'torso', 'armL', 'armR', 'legL', 'legR'], REACH = 300;
const cleanText = (t) => (typeof t === 'string' ? t.replace(/[\p{C}\p{Zl}\p{Zp}]+/gu, ' ').replace(/\s+/g, ' ').trim().slice(0, 160) : '');

// ---------- players
const players = new Map(), addresses = new Map();
let nextId = 1;
const send = (p, data) => { if (p.ws.readyState === 1) p.ws.send(typeof data === 'string' ? data : JSON.stringify(data)); };
const everyone = (data, but) => { const s = JSON.stringify(data); for (const p of players.values()) if (p !== but) send(p, s); };

function join(ws, name, address) {
  const me = { id: nextId++, ws, name, x: 0, z: 0, cx: 1e9, cz: 1e9, seq: 0, packed: null, wanted: 0, seen: new Map(), alive: true, budget: 60, chat: 4, shots: 20, at: Date.now() };
  players.set(me.id, me);
  send(me, { t: 'hi', id: me.id, name, rate: RATE, players: [...players.values()].filter((p) => p !== me).map((p) => [p.id, p.name]) });
  everyone({ t: 'join', id: me.id, name }, me);
  ws.on('pong', () => { me.alive = true; });
  ws.on('error', () => {});
  ws.on('message', (raw, binary) => {
    const now = Date.now(), passed = (now - me.at) / 1000; me.at = now;
    me.budget = Math.min(60, me.budget + passed * 40); me.chat = Math.min(4, me.chat + passed / 2); me.shots = Math.min(20, me.shots + passed * 15);
    if (binary || --me.budget < 0) { if (me.budget < -200) ws.close(1008, 'too fast'); return; }
    let d; try { d = JSON.parse(raw); } catch { return ws.close(1007, 'bad data'); }
    if (d?.t === 's') {
      const s = cleanState(d); if (!s) return;
      me.x = s.p[0]; me.z = s.p[2]; [me.cx, me.cz] = s.c ? [s.c[2], s.c[4]] : [1e9, 1e9]; me.wanted = Math.round(s.w); me.seq++; me.packed = JSON.stringify([me.id, s.k, s.p, s.c, s.b]);
    } else if (d?.t === 'shot') {
      if (!me.packed || me.shots < 1 || !word(d.weapon) || !vec(d.origin, CITY) || !vec(d.direction, 1.01) || !Number.isInteger(d.seed) || Math.hypot(d.origin[0] - me.x, d.origin[2] - me.z) > 12) return;
      me.shots--; const s = JSON.stringify({ t: 'shot', id: me.id, weapon: d.weapon, origin: d.origin, direction: d.direction, seed: d.seed });
      for (const p of players.values()) if (p !== me && p.packed && Math.hypot(p.x - me.x, p.z - me.z) < NEAR) send(p, s);
    } else if (d?.t === 'hit') { // the server knows where both are, so nobody can be hit from across the city
      const v = players.get(d.to); if (!me.packed || !v?.packed || v === me || me.shots < 0.5 || !word(d.weapon) || !REGIONS.includes(d.region) || !num(d.damage, 0, 100)) return;
      const dx = v.x - me.x, dz = v.z - me.z, far = Math.hypot(dx, dz); if (far > REACH) return;
      me.shots -= 0.5; send(v, { t: 'hit', id: me.id, weapon: d.weapon, region: d.region, damage: d.damage, dir: far ? [dx / far, 0, dz / far] : [0, 0, 1] });
    } else if (d?.t === 'punch') {
      if (!me.packed || me.shots < 1) return; me.shots--; const s = JSON.stringify({ t: 'punch', id: me.id });
      for (const p of players.values()) if (p !== me && p.packed && Math.hypot(p.x - me.x, p.z - me.z) < 60) send(p, s);
    } else if (d?.t === 'dent') { // a bullet or a bat on the other player's car; `at` is a place on that car
      const v = players.get(d.to); if (!me.packed || !v?.packed || v === me || me.shots < 0.5 || !word(d.weapon) || !vec(d.at, 9) || Math.hypot(v.cx - me.x, v.cz - me.z) > REACH) return;
      me.shots -= 0.5; send(v, { t: 'dent', id: me.id, weapon: d.weapon, at: d.at, n: num(d.n, 1, 12) ? Math.round(d.n) : 1 });
    } else if (d?.t === 'bump') { // half of a crash between two cars; `at` is a place on the other car
      const v = players.get(d.to), pair = (a, m) => Array.isArray(a) && a.length === 2 && all(a, 0, 2, -m, m); if (!me.packed || !v?.packed || v === me || me.shots < 2) return;
      if (!num(d.impulse, 0, 4e5) || !num(d.speed, 0, 100) || !pair(d.dir, 1.01) || !pair(d.at, 8) || Math.hypot(v.cx - me.cx, v.cz - me.cz) > 40) return;
      me.shots -= 2; send(v, { t: 'bump', id: me.id, impulse: d.impulse, speed: d.speed, dir: d.dir, at: d.at });
    } else if (d?.t === 'c') {
      const m = cleanText(d.m); if (!m) return;
      if (me.chat < 1) return send(me, { t: 'slow' });
      me.chat--; everyone({ t: 'c', id: me.id, m });
    }
  });
  ws.on('close', () => { players.delete(me.id); for (const p of players.values()) p.seen.delete(me.id); everyone({ t: 'left', id: me.id }); const n = addresses.get(address) - 1; if (n > 0) addresses.set(address, n); else addresses.delete(address); });
}

setInterval(() => { // the players around each player
  for (const me of players.values()) {
    if (!me.packed || me.ws.bufferedAmount > 65536) continue; // not in the city yet, or a slow line: the next round has newer data
    const near = [];
    for (const p of players.values()) { if (p === me || !p.packed) continue; const d = Math.hypot(p.x - me.x, p.z - me.z); if (d < NEAR) near.push([d, p]); }
    if (near.length > MOST) { near.sort((a, b) => a[0] - b[0]); near.length = MOST; }
    const out = []; for (const [, p] of near) if (me.seen.get(p.id) !== p.seq) { me.seen.set(p.id, p.seq); out.push(p.packed); }
    if (out.length) send(me, `{"t":"s","l":[${out}]}`);
  }
}, 1000 / RATE);
setInterval(() => { // where everybody is, for the maps and the list
  if (!players.size) return;
  everyone({ t: 'm', l: [...players.values()].filter((p) => p.packed).map((p) => [p.id, Math.round(p.x), Math.round(p.z), p.wanted]) });
}, 1000);
setInterval(() => { for (const p of players.values()) { if (!p.alive) { p.ws.terminate(); continue; } p.alive = false; p.ws.ping(); } }, 20000);

// ---------- connections
const http = createServer((q, r) => { const ok = q.url === '/health'; r.writeHead(ok ? 200 : 404, { 'Content-Type': 'application/json' }); r.end(ok ? JSON.stringify({ ok: true, players: players.size }) : '{}'); });
const wss = new WebSocketServer({ noServer: true, maxPayload: 4096 });
/** Browsers let any page open a WebSocket and send the cookie along, so only our own pages are let in. */
function ownPage({ origin, host }) { if (ORIGINS.includes(origin)) return true; try { return new URL(origin).hostname === new URL('http://' + host).hostname; } catch { return false; } }
http.on('upgrade', async (q, socket, head) => {
  socket.on('error', () => {});
  const refuse = (status) => { socket.write(`HTTP/1.1 ${status}\r\nConnection: close\r\n\r\n`); socket.destroy(); };
  if (!ownPage(q.headers)) return refuse('403 Forbidden');
  const address = (env.TRUST_PROXY && q.headers['x-forwarded-for']?.split(',').at(-1).trim()) || q.socket.remoteAddress;
  const account = await accountName(q.headers.cookie);
  if (socket.destroyed) return;
  wss.handleUpgrade(q, socket, head, (ws) => {
    if (players.size >= MAX_PLAYERS || (addresses.get(address) || 0) >= MAX_PER_ADDRESS) return ws.close(4003, 'full');
    addresses.set(address, (addresses.get(address) || 0) + 1);
    join(ws, freeName(account), address);
  });
});
http.listen(PORT, () => console.log(`live: port ${PORT}, ${pool ? 'accounts on' : 'guests only'}`));
for (const s of ['SIGTERM', 'SIGINT']) process.on(s, () => { for (const p of players.values()) p.ws.close(1001); setTimeout(() => process.exit(0), 200); });
