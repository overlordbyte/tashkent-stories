import { reply, route } from '../../../lib/api.js';
import { query } from '../../../lib/db.js';

export const GET = route(async () => {
  await query('SELECT 1');
  return reply({ ok: true });
});
