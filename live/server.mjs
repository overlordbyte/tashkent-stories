// Real-time service for Docker and `npm run live`: tells every player what the players near them are doing, and passes chat on.
// On Vercel app/api/ws does the same job; both use city.mjs. Nothing is written to the database.
// Names come from the same sign-in cookie as the site; without one the line is closed with 4004 (GUESTS=1 lets guests in, for tests).
import { createHash } from 'node:crypto';
import { createServer } from 'node:http';
import { WebSocketServer } from 'ws';
import pg from 'pg';
import { createCity, ownPage } from './city.mjs';
import { dbEnabled, guestsAllowed, pgConfig } from './pgconfig.mjs';

const env = process.env, PORT = Number(env.LIVE_PORT) || 3001, COOKIE = 'toshkent_kirish';
const ORIGINS = (env.LIVE_ORIGINS || '').split(',').map((s) => s.trim()).filter(Boolean); // only when the site is on another host name
const city = createCity({ guests: guestsAllowed(), maxPlayers: Number(env.LIVE_MAX) || 200 });

// ---------- who is it
const pool = dbEnabled() ? new pg.Pool({ ...pgConfig(), max: 3, connectionTimeoutMillis: 3000, idleTimeoutMillis: 30000 }) : null;
pool?.on('error', (e) => console.error('PostgreSQL:', e.message));

/** The account name behind the cookie, or null. Throws when the database is down. */
async function accountName(cookies = '') {
  const token = cookies.split(';').map((c) => c.trim()).find((c) => c.startsWith(COOKIE + '='))?.slice(COOKIE.length + 1);
  if (!pool || !token) return null;
  const { rows } = await pool.query('SELECT p.name FROM sessions s JOIN players p ON p.id = s.player_id WHERE s.token_hash = $1 AND s.expires_at > now()', [createHash('sha256').update(decodeURIComponent(token)).digest()]);
  return rows[0]?.name ?? null;
}

// ---------- connections
const http = createServer((q, r) => { const ok = q.url === '/health'; r.writeHead(ok ? 200 : 404, { 'Content-Type': 'application/json' }); r.end(ok ? JSON.stringify({ ok: true, players: city.size }) : '{}'); });
const wss = new WebSocketServer({ noServer: true, maxPayload: 16384 });
http.on('upgrade', async (q, socket, head) => {
  socket.on('error', () => {});
  const refuse = (status) => { socket.write(`HTTP/1.1 ${status}\r\nConnection: close\r\n\r\n`); socket.destroy(); };
  if (!ownPage(q.headers.origin, q.headers.host, ORIGINS)) return refuse('403 Forbidden');
  const address = (env.TRUST_PROXY && q.headers['x-forwarded-for']?.split(',').at(-1).trim()) || q.socket.remoteAddress;
  const ticket = new URLSearchParams(q.url.split('?')[1]).get('chipta');
  let account = null;
  if (!city.knows(ticket)) try { account = await accountName(q.headers.cookie); } catch (e) {
    console.error('sign-in check:', e.message || e.code);
    if (!guestsAllowed()) return refuse('503 Service Unavailable'); // the browser tries again
  }
  if (socket.destroyed) return;
  wss.handleUpgrade(q, socket, head, (ws) => city.join(ws, { account, ticket, address }));
});
http.listen(PORT, () => console.log(`live: port ${PORT}, ${pool ? 'accounts on' : 'no database'}`));
for (const s of ['SIGTERM', 'SIGINT']) process.on(s, () => { city.close(); setTimeout(() => process.exit(0), 200); });
