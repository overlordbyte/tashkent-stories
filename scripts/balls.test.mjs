// The ball games fly the same in the browser and on Windows: node scripts/balls.test.mjs prints the numbers that windows/crates/game/src/balls/rules.rs has in its tests, and checks them here.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
const load = (f) => import('data:text/javascript,' + encodeURIComponent(readFileSync(new URL('../public/city/' + f, import.meta.url), 'utf8')));
const R = await load('balls/rules.js'), S = await load('extras/save.js'), { REWARDS } = await load('missions/rewards.js'), near = (a, b) => a.forEach((v, i) => assert.ok(Math.abs(v - b[i]) < 1e-6, `${a}`));
const kick = (aim, p, g) => { const b = R.shoot(aim, p); while (b.state === 'fly') R.roll(b, g, 0); for (let i = 0; i < 240; i++) R.roll(b, g, 0); return b; }, toss = (n, p) => { const b = R.toss(n, p); while (b.state === 'fly') R.drop(b); return b.state; };
const thrown = R.toss(2, 0.8); for (let i = 0; i < 260; i++) R.drop(thrown);
const kicked = kick([1.5, 1], 0.6, null), parried = kick([1.2, 1], 0.4, { side: 1, high: 1, far: 1.2 });
const NUMBERS = JSON.parse(readFileSync(new URL('balls.json', import.meta.url), 'utf8')), now = { right: [0, 1, 2].map(R.right), thrown: thrown.p, kicked: kicked.p, parried: parried.p };
if (process.argv[2] === 'print') console.log(JSON.stringify(now)); else { for (const k in NUMBERS) near(now[k], NUMBERS[k]); }
assert.equal(kicked.state, 'goal'); assert.equal(parried.state, 'saved'); assert.equal(kick([1, 1], 1, null).state, 'out'); assert.equal(kick([3, 1], 0.6, null).state, 'out');
for (let n = 0; n < 3; n++) { assert.equal(toss(n, R.right(n)), 'hit'); assert.equal(toss(n, R.right(n) - 0.16), 'out'); }
assert.deepEqual([R.points(2, 1), R.points(2, 3), R.points(0, 9)], [3, 6, 2]); assert.equal(R.left({ day: 2, put: 45_000 }, 2592 * 2 + 5), 5_000); assert.equal(R.left({ day: 1, put: 45_000 }, 2592 * 2 + 5), 50_000);
assert.equal(REWARDS.toplar.first, R.STAKES.at(-1) * 2);
const old = S.cleanExtras({ n: 3 }); assert.deepEqual(old.balls, S.freshExtras().balls); assert.deepEqual(S.cleanExtras({ balls: { gate: { best: 99, level: -4 }, hoop: 'x', day: 3, put: 5000 } }).balls, { gate: { best: 5, level: 0 }, hoop: { best: 0, level: 0 }, day: 3, put: 5000 });
console.log('ok');
