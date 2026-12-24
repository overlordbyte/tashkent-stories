import { createHash, randomBytes, randomInt, scrypt, timingSafeEqual } from 'node:crypto';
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

// The recovery code is the only way back after a forgotten password. It is random, so a plain hash is enough.
const LETTERS = 'ABCDEFGHJKMNPQRSTVWXYZ23456789'; // no I, L, O, U, 0 or 1
export const codeHash = (code) => sha(code.toUpperCase().replace(/[^A-Z0-9]/g, ''));
export function newCode() {
  const c = Array.from({ length: 16 }, () => LETTERS[randomInt(LETTERS.length)]).join('');
  return c.match(/.{4}/g).join('-');
}

// Wrong passwords and codes per name. Kept in the database, because on Vercel memory is not shared between copies.
const LIMIT = 10;

/** Counts a try before the slow check, so parallel guesses cannot slip past. False: too many, do not check at all. */
export async function mayTry(name) {
  await query('DELETE FROM login_fails WHERE until < now()');
  const { rows } = await query(
    `INSERT INTO login_fails (name, count, until) VALUES (lower($1), 1, now() + interval '10 minutes')
     ON CONFLICT (name) DO UPDATE SET count = login_fails.count + 1 RETURNING count`, [name]);
  return rows[0].count <= LIMIT;
}
export const clearTries = (name) => query('DELETE FROM login_fails WHERE name = lower($1)', [name]);
export const TOO_MANY = 'Urinishlar koʻpayib ketdi. 10 daqiqadan keyin qayta urining.';

export const cleanName = (name) => (typeof name === 'string' && name.length <= 100 ? name.normalize('NFKC').trim() : '');
export const goodPassword = (p) => typeof p === 'string' && p.length >= 8 && p.length <= 200;
export const PASSWORD_RULE = 'Parol kamida 8 belgi boʻlsin.';
