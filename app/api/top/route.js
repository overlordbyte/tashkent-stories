import { reply, route } from '../../../lib/api.js';
import { query } from '../../../lib/db.js';

export const GET = route(async () => {
  const { rows } = await query('SELECT p.name, s.earned FROM saves s JOIN players p ON p.id = s.player_id WHERE s.earned > 0 ORDER BY s.earned DESC, p.id LIMIT 10');
  return reply({ top: rows.map((r) => ({ name: r.name, earned: Number(r.earned) })) });
});
