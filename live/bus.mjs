// Carries messages between several copies of the real-time service, through PostgreSQL's LISTEN/NOTIFY.
// Nothing is stored. Used on Vercel, where players may land on different copies; one server alone (Docker) needs no bus.
import pg from 'pg';
import { pgConfig } from './pgconfig.mjs';

const CHANNEL = 'toshkent_live';
export const MAX_BYTES = 7500; // NOTIFY takes less than 8000 bytes

export function createBus() {
  let db = null, wanted = false, timer = 0, wait = 500, hear = () => {}, opened = () => {};
  async function open() {
    clearTimeout(timer); if (!wanted) return;
    const c = db = new pg.Client({ ...pgConfig({ direct: true }), connectionTimeoutMillis: 5000, query_timeout: 5000, keepAlive: true });
    const lost = (e) => { if (db !== c) return; db = null; c.end().catch(() => {}); if (e) console.error('live bus:', e.message || e.code); if (wanted) { timer = setTimeout(open, wait); wait = Math.min(15000, wait * 2); } };
    c.on('error', lost); c.on('end', () => lost());
    c.on('notification', (m) => { if (db === c) hear(m.payload); });
    try { await c.connect(); await c.query(`LISTEN ${CHANNEL}`); if (db !== c) return void c.end().catch(() => {}); c.live = true; wait = 500; opened(); } catch (e) { lost(e); }
  }
  return {
    start(onMessage, onOpen) { hear = onMessage; opened = onOpen; wanted = true; if (!db) return open(); },
    /** false when the message could not be sent */
    async send(text) {
      const c = db; if (!c?.live) return false;
      const sent = (c.queue ?? Promise.resolve()).then(() => c.query('SELECT pg_notify($1, $2)', [CHANNEL, text])).then(() => true, (e) => { console.error('live bus send:', e.message || e.code); return false; });
      c.queue = sent; return sent; // one after another on the same line
    },
    reset() { const c = db; db = null; c?.end().catch(() => {}); if (wanted) open(); }, // the line looks dead, for example after the machine was paused
    async stop() { wanted = false; clearTimeout(timer); const c = db; db = null; await c?.end().catch(() => {}); },
  };
}
