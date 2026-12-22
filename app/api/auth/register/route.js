import { body, fail, readSave, reply, route } from '../../../../lib/api.js';
import { hashPassword, openSession } from '../../../../lib/auth.js';
import { query } from '../../../../lib/db.js';

const NAME = /^[\p{L}\p{N}_ʻʼ'-]{3,20}$/u;

export const POST = route(async (request) => {
  const data = await body(request), name = typeof data?.name === 'string' ? data.name.normalize('NFKC').trim() : '', password = data?.password;
  if (!NAME.test(name)) return fail(400, 'Ism 3–20 belgi boʻlsin: harf, raqam, _ yoki -.');
  if (typeof password !== 'string' || password.length < 8 || password.length > 200) return fail(400, 'Parol kamida 8 belgi boʻlsin.');
  const { rows } = await query(
    `WITH p AS (INSERT INTO players (name, password) VALUES ($1, $2) ON CONFLICT DO NOTHING RETURNING id),
          s AS (INSERT INTO saves (player_id) SELECT id FROM p)
     SELECT id FROM p`, [name, await hashPassword(password)]);
  if (!rows[0]) return fail(409, 'Bu ism band. Boshqasini tanlang.');
  await openSession(request, rows[0].id);
  return reply({ name, save: await readSave(rows[0].id) }, 201);
});
