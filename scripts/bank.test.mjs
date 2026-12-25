// The bank of the site without a browser: node --experimental-default-type=module scripts/bank.test.mjs
// How a robbery goes and every way out of it, that the plan fits the people, and that the saved game keeps for how long the bank is shut and nothing else.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import * as C from '../public/city/bank/course.js';
import * as S from '../public/city/bank/spot.js';
import { cleanExtras, freshExtras } from '../public/city/extras/save.js';
import { REWARDS } from '../public/city/missions/rewards.js';

const read = (f) => JSON.parse(readFileSync(new URL(f, import.meta.url)));
const run = (s, sec, now) => Array.from({ length: Math.round(sec / 0.05) }, () => C.step(s, 0.05, { bundle: null, ...now })).flat();
const start = (dice) => { const s = C.fresh(dice); C.step(s, 0.05, { loud: true, bundle: null }); return s; };

test('whoever only looks is a customer', () => {
  const s = C.fresh([0.5, 0.2]);
  assert.deepEqual(run(s, 300, { held: true, vault: true, bundle: 1 }), []); assert.deepEqual([...run(s, 0.5, { aims: true }), ...run(s, 0.1, {}), ...run(s, 0.5, { aims: true })], []); assert.equal(s.phase, 'calm');
  assert.deepEqual(run(C.fresh([0.5, 0.2]), 1, { aims: true }), ['alarm']);
});
test('a whole robbery', () => {
  for (const dice of [[0, 0], [1, 0], [0, 1], [1, 1], [0.4, 0.7]]) {
    const s = start(dice), on = { held: true, vault: true }; assert.deepEqual([...run(s, 1.5, on), ...run(s, 0.1, {})], []); assert.deepEqual(run(s, 2.1, on), ['set']);
    const news = run(s, 60, on); assert.equal(news.filter((n) => n === 'jam').length, dice[1] < 0.5 ? 1 : 2); assert.equal(s.phase, 'open');
    for (let b = 0; b < C.MOST; b++) assert.equal(run(s, 1.05, { held: true, bundle: b }).filter((n) => n === 'take').length, 1);
    assert.equal(C.pay(s.taken.length), 600_000);
  }
  assert.deepEqual([C.pay(0), C.pay(1), C.pay(2), C.slow(0), C.slow(16)], [0, 150_000, 180_000, 1, 0.8]);
});
test('a drill that jams waits, and help comes three times', () => { const s = start([0, 0]); run(s, 2.1, { held: true, vault: true }); assert.equal(run(s, 400, {}).filter((n) => n === 'help').length, 3); assert.equal(s.phase, 'jam'); });
test('every way out', () => {
  assert.equal(C.verdict({ alive: true, stars: 4 }), null); assert.equal(C.verdict({ alive: true, stars: 0 }), 'paid');
  for (const q of [{ alive: false }, { alive: true, held: true }, { alive: true, match: true }]) for (const stars of [0, 4]) assert.equal(C.verdict({ ...q, stars }), 'lost');
});
test('the plan of the site is the one of Windows, and everybody has room', () => {
  const plan = read('../public/city/bank/bank.json'); assert.deepEqual(plan, read('../windows/assets/bank.json')); assert.equal(plan.bundles.length, C.MOST);
  const free = (a, b) => plan.boxes.every((w) => (w[4] && w[4] < 0.9) || Math.hypot(a - Math.min(w[1], Math.max(w[0], a)), b - Math.min(w[3], Math.max(w[2], b))) > 0.27);
  for (const [, a, b] of [...S.CLERKS, ...S.GUARDS, ...S.GUESTS]) assert.ok(free(a, b), `${a}, ${b}`); for (const [a, b] of [S.DOOR, S.VAULT, ...S.ENTRY]) assert.ok(free(a, b), `${a}, ${b}`);
  let from = S.DOOR; for (const to of S.WAY) { for (let k = 0; k <= 1; k += 0.05) { const a = from[0] + (to[0] - from[0]) * k, b = from[1] + (to[1] - from[1]) * k; assert.ok(free(a, b), `on the way: ${a}, ${b}`); } from = to; }
});
test('the saved game', () => {
  const e = { ...freshExtras(), clock: 500, shut: { [S.BANK.key]: 2300 } }; assert.deepEqual(cleanExtras(e).shut, { bank: 2300 });
  for (const junk of ['soon', -5, null, { a: 1 }]) assert.ok(!cleanExtras({ ...e, shut: { bank: junk } })?.shut?.bank, String(junk)); assert.ok(cleanExtras({ ...e, shut: undefined }) !== undefined);
  assert.ok(!('bank' in cleanExtras({ ...e, bank: { bag: 16 } }))); assert.deepEqual(REWARDS.bank, { first: 600_000, repeat: 600_000 });
});
