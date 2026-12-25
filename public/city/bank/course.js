// How a robbery goes, without pictures: what is held, the drill, the money in the bag, when it counts. The same as windows/crates/game/src/bank/course.rs. No three.js, no DOM.
export const DRILL = 45, MOST = 16, CLOSED = 1800, AIM = 0.7, SET = 2, FREE = 1.6, TAKE = 1; // seconds, bundles, seconds of play
/** When the officers come in: after the alarm, and then again after so long */
export const HELP = 95, AGAIN = 70, WAVES = 3;
/** What so many bundles bring: 150 000 for one, 600 000 for all */
export const pay = (n) => (n > 0 ? 120_000 + 30_000 * Math.min(n, MOST) : 0);
/** The bag is heavy: up to a fifth slower */
export const slow = (n) => 1 - (0.2 * Math.min(n, MOST)) / MOST;

/** phase: calm, alarm, drill, jam, open. `work`: how far the thing that is held has come, 0 to 1. `dice`: two numbers from 0 to 1 */
export const fresh = (dice = [Math.random(), Math.random()]) => ({ phase: 'calm', aim: 0, t: 0, drill: 0, jams: dice[1] < 0.5 ? [0.2 + 0.5 * dice[0]] : [0.18 + 0.2 * dice[0], 0.55 + 0.3 * dice[0]], work: 0, on: null, taken: [], help: HELP, waves: 0 });
/** What can be held now, when somebody stands at the vault door, or by a bundle that still lies there */
export const task = (s, vault, bundle) => (vault && s.phase === 'alarm' ? 'set' : vault && s.phase === 'jam' ? 'free' : s.phase === 'open' && bundle !== null && !s.taken.includes(bundle) ? 'take' : null);

/** One moment. now: { aims, loud, held, vault, bundle }: a weapon is pointed, somebody hurt or shot at, E is down, by the vault door, number of the bundle in reach or null. Gives the news: alarm, set, jam, freed, open, take, help */
export function step(s, dt, now) {
  const news = [];
  if (s.phase === 'calm') { s.aim = now.aims ? s.aim + dt : 0; if (!now.loud && s.aim < AIM) return news; s.phase = 'alarm'; news.push('alarm'); }
  s.t += dt; if ((s.help -= dt) <= 0 && s.waves < WAVES) { s.waves++; s.help = AGAIN; news.push('help'); }
  if (s.phase === 'drill') { s.drill += dt / DRILL; if (s.jams.length && s.drill >= s.jams[0]) { s.drill = s.jams.shift(); s.phase = 'jam'; news.push('jam'); } else if (s.drill >= 1) { s.drill = 1; s.phase = 'open'; news.push('open'); } }
  const job = now.held ? task(s, now.vault, now.bundle) : null, on = job === 'take' ? 'take' + now.bundle : job; if (on !== s.on) { s.on = on; s.work = 0; } if (!job) return news;
  if ((s.work += dt / { set: SET, free: FREE, take: TAKE }[job]) < 1) return news; s.work = 0; s.on = null;
  if (job === 'set') { s.phase = 'drill'; news.push('set'); } else if (job === 'free') { s.phase = 'drill'; news.push('freed'); } else { s.taken.push(now.bundle); news.push('take'); }
  return news;
}
/** Outside with a bag: lost, paid, or null while the police still look. now: { alive, held, match, stars } */
export const verdict = (now) => (!now.alive || now.held || now.match ? 'lost' : now.stars > 0 ? null : 'paid');
