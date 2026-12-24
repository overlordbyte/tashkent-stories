import { dbEnabled, query } from './db.js';

export const reply = (body, status = 200) => Response.json(body, { status, headers: { 'Cache-Control': 'no-store' } });
export const fail = (status, error) => reply({ error }, status);

/** Wraps a route: answers 503 when there is no database, so the game can go on without accounts. */
export const route = (handler) => async (request) => {
  if (!dbEnabled()) return fail(503, 'Baza ulanmagan.');
  try {
    return await handler(request);
  } catch (e) {
    console.error(request.method, new URL(request.url).pathname, e.message || e.code || e);
    return fail(503, 'Server bazaga ulana olmadi. Birozdan keyin urinib koʻring.');
  }
};

/** Reads a small JSON object. Requiring the JSON type also keeps other sites' forms out. */
export async function body(request, limit = 64 * 1024) {
  if (!request.headers.get('content-type')?.startsWith('application/json')) return null;
  if (Number(request.headers.get('content-length')) > limit) return null;
  const text = await request.text();
  if (text.length > limit) return null;
  try {
    const data = JSON.parse(text);
    return data && typeof data === 'object' && !Array.isArray(data) ? data : null;
  } catch {
    return null;
  }
}

export async function readSave(playerId) {
  const { rows } = await query('SELECT rev, missions, look, x, z FROM saves WHERE player_id = $1', [playerId]);
  const s = rows[0];
  return { rev: s?.rev ?? 0, missions: s?.missions ?? null, look: s?.look ?? null, place: s?.x == null ? null : { x: s.x, z: s.z } };
}
