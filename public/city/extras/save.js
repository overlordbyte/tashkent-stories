// What the player has besides money and cars: homes, businesses, clothes, food, finds, prizes, counts, the telephone's journal.
// One plain object, kept by missions.js next to the money (game.missions.extras, setExtras) and checked here by the server as well. No three.js, no DOM.

/** Prices in so'm, the same as in the Windows game (windows/crates/game/src/places/keep.rs). */
export const HOUSES = [1_800_000, 3_500_000, 6_000_000, 10_000_000, 16_000_000, 28_000_000];
export const TRADES = [3_000_000, 1_800_000, 4_000_000, 900_000, 6_000_000];
/** Clothes that are bought once and stay: id -> price. Ids look like "hat-3", the number is the place in the lists of places/keep.js; 0 is what the model has itself, hat-1 is bareheaded, both free. */
export const CLOTHES = {
  'hat-2': 45_000, 'hat-3': 55_000, 'hat-4': 70_000, 'hat-5': 60_000, 'hat-6': 45_000, 'hat-7': 150_000, 'hat-8': 180_000, 'hat-9': 75_000,
  'glasses-1': 60_000, 'glasses-2': 120_000, 'glasses-3': 90_000, 'glasses-4': 75_000, 'bag-1': 140_000, 'bag-2': 90_000,
};
for (const [slot, price] of [['shirt', 40_000], ['trousers', 45_000], ['shoes', 60_000]]) for (let i = 1; i <= 10; i++) CLOTHES[`${slot}-${i}`] = price; // ten colours of each
/** A business pays its price back in two hours of play; its till holds what comes in during one day of the city. */
export const income = (n) => TRADES[n] / 7200, full = (n) => Math.round(income(n) * 2592);

const isObject = (o) => o !== null && typeof o === 'object' && !Array.isArray(o), clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const num = (v, max) => (Number.isFinite(v) ? clamp(v, 0, max) : 0), int = (v, max) => Math.round(num(v, max));
const list = (l, max, ok) => (Array.isArray(l) ? [...new Set(l)].filter(ok).slice(0, max) : []);
const text = (t, max) => (typeof t === 'string' ? t.slice(0, max) : ''), key = (k) => /^[a-z][A-Za-z0-9-]{0,31}$/.test(k);

export const freshExtras = () => ({ v: 1, n: 0, clock: 0, homes: [], begin: false, firms: [], has: [], wear: {}, snacks: 0, shut: {}, cups: [], ramps: [], prizes: [], stats: {}, sent: [], letters: [], book: [], balls: { gate: { best: 0, level: 0 }, hoop: { best: 0, level: 0 }, day: 0, put: 0 } });

/** A clean copy of whatever is given; what is broken falls away. null when there is nothing. */
export function cleanExtras(e) {
  if (!isObject(e)) return null;
  const o = freshExtras();
  o.n = int(e.n, 1e9); // goes up with every change that costs or brings something: the newer one of two saves wins
  o.clock = num(e.clock, 1e9); // seconds played
  o.homes = list(e.homes, HOUSES.length, (h) => Number.isInteger(h) && h in HOUSES); // the last one is where the game begins, if `begin`
  o.begin = e.begin === true;
  for (const f of Array.isArray(e.firms) ? e.firms : []) if (isObject(f) && Number.isInteger(f.n) && f.n in TRADES && !o.firms.some((g) => g.n === f.n)) o.firms.push({ n: f.n, till: num(f.till, full(f.n)) });
  o.has = list(e.has, 200, (id) => typeof id === 'string' && Object.hasOwn(CLOTHES, id));
  if (isObject(e.wear)) for (const [k, v] of Object.entries(e.wear).slice(0, 20)) if (key(k) && Number.isInteger(v) && v >= 0 && v < 100) o.wear[k] = v;
  o.snacks = int(e.snacks, 5);
  if (isObject(e.shut)) for (const [k, v] of Object.entries(e.shut).slice(0, 40)) if (key(k)) o.shut[k] = num(v, 1e9 + 900); // robbed shops: until when, on `clock`
  o.cups = list(e.cups, 60, (i) => Number.isInteger(i) && i >= 0 && i < 60);
  o.ramps = (Array.isArray(e.ramps) ? e.ramps : []).slice(0, 30).map((m) => num(m, 500));
  o.prizes = list(e.prizes, 100, (id) => typeof id === 'string' && key(id));
  if (isObject(e.stats)) for (const [k, v] of Object.entries(e.stats).slice(0, 40)) if (key(k)) o.stats[k] = num(v, 1e12);
  o.sent = list(e.sent, 100, (id) => typeof id === 'string' && key(id));
  o.letters = (Array.isArray(e.letters) ? e.letters : []).filter(isObject).slice(-30).map((l) => ({ who: text(l.who, 40), text: text(l.text, 300), at: text(l.at, 10), read: l.read === true }));
  o.book = (Array.isArray(e.book) ? e.book : []).filter(isObject).slice(-30).map((b) => ({ what: text(b.what, 40), sum: Number.isFinite(b.sum) ? Math.round(clamp(b.sum, -1e12, 1e12)) : 0 }));
  if (isObject(e.balls)) { for (const [k, top] of [['gate', 5], ['hoop', 999]]) if (isObject(e.balls[k])) o.balls[k] = { best: int(e.balls[k].best, top), level: int(e.balls[k].level, 6) }; o.balls.day = int(e.balls.day, 1e6); o.balls.put = int(e.balls.put, 1e6); } // the ball games: best results, how good the yard's player is, what was staked on that day
  return o;
}

/** What all of it has cost: money can never be more than what was earned less this. */
export const worthExtras = (e) => (e ? e.homes.reduce((s, h) => s + HOUSES[h], 0) + e.firms.reduce((s, f) => s + TRADES[f.n], 0) + e.has.reduce((s, id) => s + CLOTHES[id], 0) : 0);
