import { body, fail, readSave, reply, route } from '../../../../lib/api.js';
import { checkPassword, cleanName, clearTries, mayTry, openSession, TOO_MANY } from '../../../../lib/auth.js';
import { query } from '../../../../lib/db.js';

export const POST = route(async (request) => {
  const data = await body(request), name = cleanName(data?.name);
  if (!name || typeof data.password !== 'string' || data.password.length > 200) return fail(400, 'Ism va parolni yozing.');
  if (!(await mayTry(name))) return fail(429, TOO_MANY);
  const { rows } = await query('SELECT id, name, password FROM players WHERE lower(name) = lower($1)', [name]);
  if (!(await checkPassword(data.password, rows[0]?.password))) return fail(401, 'Ism yoki parol notoʻgʻri.');
  await clearTries(name);
  await openSession(request, rows[0].id);
  return reply({ name: rows[0].name, save: await readSave(rows[0].id) });
});
