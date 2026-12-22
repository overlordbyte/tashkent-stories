import pg from 'pg';
import { MIGRATIONS } from './migrations.js';

// Connection settings come from the standard PG* variables (PGHOST, PGUSER, PGPASSWORD, ...).
// Without PGHOST the game runs without accounts.
export const dbEnabled = () => !!process.env.PGHOST;

const store = (globalThis.__toshkentDb ??= { pool: null, ready: null }); // survives hot reload in development

function pool() {
  if (!store.pool) {
    store.pool = new pg.Pool({ max: 10, connectionTimeoutMillis: 5000, idleTimeoutMillis: 30000 });
    store.pool.on('error', (e) => console.error('PostgreSQL:', e.message));
  }
  return store.pool;
}

async function migrate() {
  const db = await pool().connect();
  try {
    await db.query('BEGIN');
    await db.query('SELECT pg_advisory_xact_lock(718201)'); // several servers may start together
    await db.query('CREATE TABLE IF NOT EXISTS migrations (id integer PRIMARY KEY, at timestamptz NOT NULL DEFAULT now())');
    const { rows } = await db.query('SELECT coalesce(max(id), 0) AS last FROM migrations');
    for (let id = rows[0].last + 1; id <= MIGRATIONS.length; id++) {
      await db.query(MIGRATIONS[id - 1]);
      await db.query('INSERT INTO migrations (id) VALUES ($1)', [id]);
    }
    await db.query('COMMIT');
  } catch (e) {
    await db.query('ROLLBACK').catch(() => {});
    throw e;
  } finally {
    db.release();
  }
}

export async function query(text, values) {
  store.ready ??= migrate().catch((e) => { store.ready = null; throw e; });
  await store.ready;
  return pool().query(text, values);
}
