import { body, fail, readSave, reply, route } from '../../../../lib/api.js';
import { cleanName, codeHash, goodPassword, hashPassword, newCode, openSession, PASSWORD_RULE } from '../../../../lib/auth.js';
import { query } from '../../../../lib/db.js';

const NAME = /^[\p{L}\p{N}_ʻʼ'-]{3,20}$/u;

/** Opens an account and signs in. The answer holds the recovery code, which is shown only this once. */
export const POST = route(async (request) => {
  const data = await body(request), name = cleanName(data?.name), code = newCode();
  if (!NAME.test(name)) return fail(400, 'Ism 3–20 belgi boʻlsin: harf, raqam, _ yoki -.');
  if (!goodPassword(data.password)) return fail(400, PASSWORD_RULE);
  const { rows } = await query(
    `WITH p AS (INSERT INTO players (name, password, recovery) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING RETURNING id),
          s AS (INSERT INTO saves (player_id) SELECT id FROM p)
     SELECT id FROM p`, [name, await hashPassword(data.password), codeHash(code)]);
  if (!rows[0]) return fail(409, 'Bu ism band. Boshqasini tanlang.');
  await openSession(request, rows[0].id);
  return reply({ name, code, save: await readSave(rows[0].id) }, 201);
});
