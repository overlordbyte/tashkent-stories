import { body, fail, readSave, reply, route } from '../../../../lib/api.js';
import { cleanName, clearTries, codeHash, goodPassword, hashPassword, mayTry, newCode, openSession, PASSWORD_RULE, TOO_MANY } from '../../../../lib/auth.js';
import { query } from '../../../../lib/db.js';

/** A new password for { name, code }. The code works once: the answer holds the next one. Signs out every other device. */
export const POST = route(async (request) => {
  const data = await body(request), name = cleanName(data?.name), next = newCode();
  if (!name || typeof data.code !== 'string' || data.code.length > 100) return fail(400, 'Ism va tiklash kodini yozing.');
  if (!goodPassword(data.password)) return fail(400, PASSWORD_RULE);
  if (!(await mayTry(name))) return fail(429, TOO_MANY);
  const { rows } = await query(
    `WITH p AS (UPDATE players SET password = $3, recovery = $4 WHERE lower(name) = lower($1) AND recovery = $2 RETURNING id, name),
          s AS (DELETE FROM sessions WHERE player_id IN (SELECT id FROM p))
     SELECT id, name FROM p`, [name, codeHash(data.code), await hashPassword(data.password), codeHash(next)]);
  if (!rows[0]) return fail(401, 'Ism yoki tiklash kodi notoʻgʻri.');
  await clearTries(name);
  await openSession(request, rows[0].id);
  return reply({ name: rows[0].name, code: next, save: await readSave(rows[0].id) });
});
