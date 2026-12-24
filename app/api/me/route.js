import { readSave, reply, route } from '../../../lib/api.js';
import { currentPlayer } from '../../../lib/auth.js';
import { dbEnabled } from '../../../lib/db.js';
import { guestsAllowed } from '../../../live/pgconfig.mjs';

const signedIn = route(async () => {
  const player = await currentPlayer();
  return reply(player ? { name: player.name, save: await readSave(player.id) } : { name: null, guests: guestsAllowed() });
});

/** Who is playing. `guests`: the game may go on without an account (tests only). */
export const GET = (request) => (!dbEnabled() && guestsAllowed() ? reply({ name: null, guests: true }) : signedIn(request));
