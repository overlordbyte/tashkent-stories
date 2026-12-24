import { createHash } from 'node:crypto';
import { upgradeWebSocket, waitUntil } from '@vercel/functions';
import { currentPlayer } from '../../../lib/auth.js';
import { dbEnabled } from '../../../lib/db.js';
import { createBus } from '../../../live/bus.mjs';
import { createCity, ownPage } from '../../../live/city.mjs';
import { guestsAllowed } from '../../../live/pgconfig.mjs';

// Playing together on Vercel. Elsewhere live/server.mjs does this job (Next.js itself cannot open WebSockets).
export const dynamic = 'force-dynamic';
export const maxDuration = 300; // seconds, the most the free plan allows; browsers change to a fresh line before that

function city() {
  const env = process.env, secret = env.LIVE_SECRET || env.DATABASE_URL || env.PGPASSWORD; // every copy must sign tickets alike
  return (globalThis.__toshkentCity ??= createCity({
    bus: dbEnabled() ? createBus() : null, // without a database only players on the same copy meet
    ...(secret && { secret: createHash('sha256').update(secret).digest() }),
    guests: guestsAllowed(),
    life: (Number(env.LIVE_LIFE) || 270) * 1000,
    maxPlayers: Number(env.LIVE_MAX) || 200,
  }));
}

export async function GET(request) {
  const h = request.headers;
  if (h.get('upgrade')?.toLowerCase() !== 'websocket') return new Response('WebSocket', { status: 426 });
  if (!ownPage(h.get('origin'), h.get('host'))) return new Response(null, { status: 403 });
  const ticket = new URL(request.url).searchParams.get('chipta'), address = h.get('x-real-ip') || '';
  let account = null;
  if (dbEnabled() && !city().knows(ticket)) try { account = (await currentPlayer())?.name ?? null; } catch (e) {
    console.error('sign-in check:', e.message || e.code);
    if (!guestsAllowed()) return new Response(null, { status: 503 }); // the browser tries again
  }
  return upgradeWebSocket((ws) => {
    waitUntil(new Promise((ok) => ws.on('close', ok)).then(() => city().quiet())); // time to tell the others and close the bus
    return city().join(ws, { account, ticket, address });
  }, { maxPayload: 16384 });
}
