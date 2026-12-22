// Practice in the background, on the processor only: when something went wrong in the game (a walker was run over, a driver braked too late,
// a fight was lost), that moment is repeated here many times with small changes until the bots do better at it.
// New weights are kept only when they help with the mistakes AND ordinary situations have not become worse.
import { createLearner, random } from './net.js';
import { GYMS, actor, test } from './gyms.js';
const brains = {}, factory = {}, lessons = { walker: [], driver: [], fighter: [] }, queue = new Set(); let running = false, round = 0, duty = 0.25;
const rest = (ms) => new Promise((r) => setTimeout(r, ms));
/** One practice session. Also used by tools/learn-check.mjs. */
export async function practise(name, now, first, list, seed, { rounds = name === 'fighter' ? 2 : 28, pause = async () => {} } = {}) {
  const gym = GYMS[name], L = createLearner(now, { pairs: 12, sigma: 0.05, rate: 0.02, seed, decay: 0 });
  for (let g = 0; g < rounds; g++) { const t = Date.now(), all = L.ask(), scores = []; for (const w of all) scores.push(test(gym, actor(gym, w), 40, seed * 100 + g, random, list, 0.5).score); L.tell(scores); await pause(Date.now() - t); }
  const t = Date.now(), s = seed + 555, plain = (w) => test(gym, actor(gym, w), 500, s, random), hard = (w) => test(gym, actor(gym, w), 300, s + 1, random, list, 1), a = plain(now), b = plain(L.weights), c = plain(first), A = hard(now), B = hard(L.weights), room = 0.02 * Math.max(0.3, Math.abs(c.score)); await pause(Date.now() - t);
  return { ok: B.score > A.score && b.score > a.score - room && b.score > c.score - 2 * room, weights: L.weights, before: A, after: B, plainBefore: a, plainAfter: b };
}
async function run() {
  if (running) return; running = true;
  while (queue.size) { const name = queue.values().next().value; queue.delete(name); const r = await practise(name, brains[name], factory[name], lessons[name], ++round * 31 + (Date.now() % 1000), { pause: (ms) => rest(ms * (1 / duty - 1)) }); if (r.ok) brains[name] = r.weights; postMessage({ name, ok: r.ok, weights: r.ok ? r.weights : null, before: r.before, after: r.after, lessons: lessons[name].length }); }
  running = false;
}
if (typeof self !== 'undefined' && typeof postMessage === 'function') self.onmessage = ({ data }) => {
  if (data.brains) { duty = data.duty || duty; for (const k in data.brains) { brains[k] = Float32Array.from(data.brains[k]); factory[k] = Float32Array.from(data.factory[k]); lessons[k].push(...(data.lessons?.[k] || [])); } }
  if (data.lesson) { const l = lessons[data.name]; l.push(data.lesson); if (l.length > 24) l.shift(); queue.add(data.name); run(); }
};
