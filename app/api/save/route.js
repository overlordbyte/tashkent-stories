import { body, fail, readSave, reply, route } from '../../../lib/api.js';
import { currentPlayer } from '../../../lib/auth.js';
import { query } from '../../../lib/db.js';
import { cleanLook, cleanProgress, earned } from '../../../lib/progress.js';
import { capProgress } from '../../../lib/rewards.js';

const CITY = 40000; // metres from Amir Temur square

/** Stores { rev, missions, place, look }; what is left out stays as it was. A stale rev (another tab or device saved since) gets 409 and the stored save. */
export const PUT = route(async (request) => {
  const player = await currentPlayer();
  if (!player) return fail(401, 'Avval kiring.');
  const data = await body(request), p = data?.place ?? null, clean = data?.missions == null ? null : cleanProgress(data.missions), missions = clean && capProgress(clean);
  if (!Number.isSafeInteger(data?.rev) || (data.missions != null && !missions)) return fail(400, 'Saqlash maʼlumoti notoʻgʻri.');
  if (p && !(Math.abs(p.x) <= CITY && Math.abs(p.z) <= CITY)) return fail(400, 'Saqlash maʼlumoti notoʻgʻri.');
  const look = cleanLook(data.look);
  const { rows } = await query(
    `UPDATE saves SET rev = rev + 1, updated_at = now(), x = coalesce($3, x), z = coalesce($4, z),
       missions = coalesce($5::jsonb, missions), money = coalesce($6, money), earned = coalesce($7, earned), look = coalesce($8::jsonb, look)
     WHERE player_id = $1 AND rev = $2 RETURNING rev`,
    [player.id, data.rev, p?.x ?? null, p?.z ?? null, missions && JSON.stringify(missions), missions?.money ?? null, missions && earned(missions), look && JSON.stringify(look)]);
  if (!rows[0]) return reply({ error: 'Oʻyin boshqa joyda saqlangan.', save: await readSave(player.id) }, 409);
  return reply({ rev: rows[0].rev });
});
