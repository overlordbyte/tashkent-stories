// The garage as it is saved: which cars a player owns and how they are tuned. No browser and no three.js here: the server imports it too.
import { PRICE } from './prices.js';
export { PRICE };

/** Prices in so'm; the place in each list is the option or the level. Taking something off (0) is free. */
export const PARTS = {
  finish: [0, 60000, 120000, 400000],
  rim: [0, 250000, 300000, 350000, 450000, 600000, 700000],
  rimColor: [0, 60000, 60000, 60000, 60000, 60000, 60000, 60000],
  tint: [0, 50000, 80000, 120000],
  ride: [0, 150000, 250000, 400000],
  spoiler: [0, 120000, 250000, 450000],
  engine: [0, 400000, 900000, 1800000, 3500000],
  tyres: [0, 300000, 700000, 1400000],
  armor: [0, 400000, 1000000, 2000000],
};
export const PAINT = 80000, PLATE = 500000, PAPERS = 0.2, RESALE = 0.6, MAX_CARS = 40; // PAPERS: the share of the price for making a car from the street your own
const LOOKS = ['finish', 'rim', 'rimColor', 'tint', 'ride', 'spoiler'], LEVELS = ['engine', 'tyres', 'armor'];

/** Region codes on Uzbek number plates. Private: 01 A 123 BC; company: 01 123 ABC. */
export const REGIONS = ['01', '10', '20', '25', '30', '40', '50', '60', '70', '75', '80', '85', '90', '95'];
export const plateOk = (s) => typeof s === 'string' && /^\d\d([A-Z]\d{3}[A-Z]{2}|\d{3}[A-Z]{3})$/.test(s) && REGIONS.includes(s.slice(0, 2));
export function randomPlate() { const L = 'ABCDEFGHJKLMNOPQRSTUVXYZ', l = () => L[Math.floor(Math.random() * L.length)], d = () => Math.floor(Math.random() * 10); return `01${l()}${d()}${d()}${Math.floor(Math.random() * 9) + 1}${l()}${l()}`; }

const level = (v, list) => Math.min(list.length - 1, Math.max(0, Math.round(Number(v)) || 0));
/** The look code other players receive: '#c81e1e/' + one digit for each of LOOKS + the number plate. */
export const encode = (l) => l.color + '/' + LOOKS.map((k) => level(l[k], PARTS[k])).join('') + l.plate;
/** Reads a look code, also a plain colour; never throws. The plate is '' when there is none. */
export function decode(code) {
  const s = typeof code === 'string' ? code : '', out = { color: /^#[0-9a-f]{6}/.test(s) ? s.slice(0, 7) : '#e6e6e4' }, rest = s[7] === '/' ? s.slice(8) : '';
  LOOKS.forEach((k, i) => { out[k] = level(rest[i], PARTS[k]); }); const p = rest.slice(LOOKS.length); out.plate = plateOk(p) ? p : ''; return out;
}

const isObject = (o) => o !== null && typeof o === 'object' && !Array.isArray(o);
export const newCar = (id, model, got, look = {}) => ({ id, model, got, code: encode({ color: '#e6e6e4', plate: randomPlate(), ...look }), engine: 0, tyres: 0, armor: 0 });
/** Every player starts with a white Cobalt. n rises with every purchase. */
export const freshGarage = () => ({ v: 1, n: 0, now: 'c1', cars: [newCar('c1', 'cobalt', 'gift')] });

/** A clean copy. A bad car is left out, a bad level becomes the nearest good one; null only when this is no garage at all. */
export function cleanGarage(g) {
  if (!isObject(g) || g.v !== 1 || !Array.isArray(g.cars)) return null;
  const cars = [], ids = new Set();
  for (const c of g.cars) {
    if (cars.length >= MAX_CARS) break;
    if (!isObject(c) || typeof c.id !== 'string' || !/^c[1-9]\d{0,6}$/.test(c.id) || ids.has(c.id) || typeof c.model !== 'string' || !Object.hasOwn(PRICE, c.model)) continue;
    const l = decode(c.code), got = c.got === 'gift' && c.id === 'c1' && c.model === 'cobalt' ? 'gift' : c.got === 'street' ? 'street' : 'shop'; if (!l.plate) l.plate = randomPlate();
    ids.add(c.id); cars.push({ id: c.id, model: c.model, got, code: encode(l), ...Object.fromEntries(LEVELS.map((k) => [k, level(c[k], PARTS[k])])) });
  }
  if (!cars.length) cars.push(freshGarage().cars[0]);
  return { v: 1, n: Number.isSafeInteger(g.n) && g.n >= 0 ? g.n : 0, now: cars.some((c) => c.id === g.now) ? g.now : cars[0].id, cars };
}

export const priceOf = (model, got) => (got === 'gift' ? 0 : Math.round((PRICE[model] || 0) * (got === 'street' ? PAPERS : 1)));
/** The least this car must have cost. Repainting and plates are not counted, because an earlier colour cannot be seen. */
export function carWorth(c) { const l = decode(c.code); return priceOf(c.model, c.got) + LOOKS.reduce((s, k) => s + PARTS[k][l[k]], 0) + LEVELS.reduce((s, k) => s + PARTS[k][level(c[k], PARTS[k])], 0); }
export const resale = (c) => Math.round(carWorth(c) * RESALE / 1000) * 1000; // always below its worth, so buying and selling never makes money
export const worth = (g) => (g?.cars || []).reduce((s, c) => s + carWorth(c), 0);
