import { body, fail, reply, route } from '../../../../lib/api.js';
import { checkPassword, clearTries, codeHash, currentPlayer, mayTry, newCode, TOO_MANY } from '../../../../lib/auth.js';
import { query } from '../../../../lib/db.js';

/** A fresh recovery code for the signed-in player, who proves it with the password. The old code stops working. */
export const POST = route(async (request) => {
  const player = await currentPlayer(), data = await body(request), code = newCode();
  if (!player) return fail(401, 'Avval kiring.');
  if (typeof data?.password !== 'string' || data.password.length > 200) return fail(400, 'Parolni yozing.');
  if (!(await mayTry(player.name))) return fail(429, TOO_MANY);
  const { rows } = await query('SELECT password FROM players WHERE id = $1', [player.id]);
  if (!(await checkPassword(data.password, rows[0]?.password))) return fail(403, 'Parol notoʻgʻri.');
  await clearTries(player.name);
  await query('UPDATE players SET recovery = $2 WHERE id = $1', [player.id, codeHash(code)]);
  return reply({ code });
});
