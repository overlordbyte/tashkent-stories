import { reply, route } from '../../../../lib/api.js';
import { closeSession } from '../../../../lib/auth.js';

export const POST = route(async () => {
  await closeSession();
  return reply({ ok: true });
});
