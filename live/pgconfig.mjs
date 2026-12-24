/** How to reach PostgreSQL. Vercel's Neon integration sets DATABASE_URL; Docker and .env set the standard PG* variables, which `pg` reads itself. */
export const dbEnabled = () => !!(process.env.DATABASE_URL || process.env.PGHOST);

/** GUESTS=1: play without an account. Only for tests on a developer's computer. */
export const guestsAllowed = () => process.env.GUESTS === '1';

/** direct: past the connection pooler, needed for LISTEN */
export function pgConfig({ direct = false } = {}) {
  const env = process.env, url = (direct && env.DATABASE_URL_UNPOOLED) || env.DATABASE_URL;
  if (!url) return {};
  const u = new URL(url);
  if (u.searchParams.get('sslmode') === 'require') u.searchParams.set('sslmode', 'verify-full'); // what pg does for "require" today, without its warning
  return { connectionString: u.href };
}
