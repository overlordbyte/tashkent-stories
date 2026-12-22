import { body, fail, readSave, reply, route } from '../../../../lib/api.js';
import { checkPassword, clearFails, noteFail, openSession, tooManyFails } from '../../../../lib/auth.js';
import { query } from '../../../../lib/db.js';

export const POST = route(async (request) => {
  const data = await body(request);
  if (typeof data?.name !== 'string' || typeof data.password !== 'string' || data.name.length > 100 || data.password.length > 200) return fail(400, 'Ism va parolni yozing.');
  const name = data.name.normalize('NFKC').trim();
  if (tooManyFails(name)) return fail(429, 'Urinishlar koʻpayib ketdi. 10 daqiqadan keyin qayta urining.');
  noteFail(name); // counted before the slow check, so parallel guesses cannot slip past the limit
  const { rows } = await query('SELECT id, name, password FROM players WHERE lower(name) = lower($1)', [name]);
  if (!(await checkPassword(data.password, rows[0]?.password))) return fail(401, 'Ism yoki parol notoʻgʻri.');
  clearFails(name);
  await openSession(request, rows[0].id);
  return reply({ name: rows[0].name, save: await readSave(rows[0].id) });
});
