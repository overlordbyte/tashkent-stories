import { readSave, reply, route } from '../../../lib/api.js';
import { currentPlayer } from '../../../lib/auth.js';

export const GET = route(async () => {
  const player = await currentPlayer();
  return reply(player ? { name: player.name, save: await readSave(player.id) } : { name: null });
});
