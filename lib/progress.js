// The mission plugin's progress object, checked field by field. Shared by the server and the browser.
import { cleanGarage } from '../public/city/garage/save.js';
import { cleanExtras } from '../public/city/extras/save.js';

const ID = /^[a-z][a-z0-9-]{0,39}$/;
const MAX_MONEY = 1e12;
const isObject = (o) => o !== null && typeof o === 'object' && !Array.isArray(o);
const int = (n, max) => Number.isSafeInteger(n) && n >= 0 && n <= max;

export const earned = (p) => Object.values(p?.done ?? {}).reduce((sum, d) => sum + (d.paid || 0), 0);

export const emptyProgress = () => ({ v: 1, money: 0, done: {}, failed: {}, active: null });

/** The chosen character, or null. Ids are listed in public/city/character/roster.js; the game ignores one it does not know. */
export const cleanLook = (l) => (isObject(l) && typeof l.look === 'string' && /^(person|[mf][1-9]\d?)$/.test(l.look) ? { look: l.look, hat: l.hat !== false } : null);

/** Returns a clean copy, or null when the data is not a valid progress object. */
export function cleanProgress(p) {
  if (!isObject(p) || p.v !== 1 || !int(p.money, MAX_MONEY) || !isObject(p.done) || !isObject(p.failed ?? {})) return null;
  const done = Object.entries(p.done), failed = Object.entries(p.failed ?? {});
  if (done.length > 500 || failed.length > 500) return null;
  const out = emptyProgress();
  out.money = p.money;
  for (const [id, d] of done) {
    if (!ID.test(id) || !isObject(d) || !int(d.times, 1e6) || !int(d.paid, MAX_MONEY)) return null;
    if (d.best != null && !(Number.isFinite(d.best) && d.best >= 0 && d.best < 1e6)) return null;
    if (d.at != null && (typeof d.at !== 'string' || d.at.length > 40 || Number.isNaN(Date.parse(d.at)))) return null;
    out.done[id] = { times: d.times, best: d.best ?? null, paid: d.paid, at: d.at ?? null };
  }
  for (const [id, n] of failed) {
    if (!ID.test(id) || !int(n, 1e6)) return null;
    out.failed[id] = n;
  }
  const garage = p.garage == null ? null : cleanGarage(p.garage); // repairs what it can; a broken garage does not hold up the rest
  if (garage) out.garage = garage;
  const extras = p.extras == null ? null : cleanExtras(p.extras);
  if (extras) out.extras = extras;
  return earned(out) <= MAX_MONEY ? out : null;
}
