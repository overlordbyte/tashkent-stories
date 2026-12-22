import { createHash, randomBytes, scrypt, timingSafeEqual } from 'node:crypto';
import { promisify } from 'node:util';
import { cookies } from 'next/headers';
import { query } from './db.js';

const COOKIE = 'toshkent_kirish';
const DAYS = 30;
const derive = promisify(scrypt);
const COST = { N: 32768, r: 8, p: 1, maxmem: 64 * 1024 * 1024 };
const sha = (token) => createHash('sha256').update(token).digest();

export async function hashPassword(password) {
  const salt = randomBytes(16);
  const key = await derive(password.normalize('NFKC'), salt, 32, COST);
  return `${salt.toString('base64')}.${key.toString('base64')}`;
}

const DUMMY = `${Buffer.alloc(16).toString('base64')}.${Buffer.alloc(32).toString('base64')}`;

/** With no stored hash it still does the same work, so timing does not reveal which names exist. */
export async function checkPassword(password, stored) {
  const [salt, key] = (stored ?? DUMMY).split('.').map((s) => Buffer.from(s, 'base64'));
  const got = await derive(password.normalize('NFKC'), salt, 32, COST);
  return timingSafeEqual(got, key) && !!stored;
}

export async function openSession(request, playerId) {
  const token = randomBytes(32).toString('base64url');
  await query('DELETE FROM sessions WHERE expires_at < now()');
  await query('INSERT INTO sessions (token_hash, player_id, expires_at) VALUES ($1, $2, now() + make_interval(days => $3))', [sha(token), playerId, DAYS]);
  const secure = (request.headers.get('x-forwarded-proto') ?? new URL(request.url).protocol).startsWith('https');
  (await cookies()).set(COOKIE, token, { httpOnly: true, sameSite: 'lax', secure, path: '/', maxAge: DAYS * 86400 });
}

export async function closeSession() {
  const jar = await cookies(), token = jar.get(COOKIE)?.value;
  if (token) await query('DELETE FROM sessions WHERE token_hash = $1', [sha(token)]);
  jar.delete(COOKIE);
}

/** The signed-in player, or null. */
export async function currentPlayer() {
  const token = (await cookies()).get(COOKIE)?.value;
  if (!token) return null;
  const { rows } = await query('SELECT p.id, p.name FROM sessions s JOIN players p ON p.id = s.player_id WHERE s.token_hash = $1 AND s.expires_at > now()', [sha(token)]);
  return rows[0] ?? null;
}

// Failed sign-ins per name, in this server's memory.
const fails = new Map(), LIMIT = 10, WINDOW = 10 * 60 * 1000;
export function tooManyFails(name) {
  const f = fails.get(name.toLowerCase());
  return !!f && f.until > Date.now() && f.count >= LIMIT;
}
export function noteFail(name) {
  const now = Date.now(), key = name.toLowerCase(), f = fails.get(key);
  if (fails.size > 5000) for (const [k, v] of fails) if (v.until < now) fails.delete(k);
  if (f && f.until > now) f.count++; else fails.set(key, { count: 1, until: now + WINDOW });
}
export const clearFails = (name) => fails.delete(name.toLowerCase());
