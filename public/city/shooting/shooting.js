// The two shooting modes for friends. Plugin of game.js, after games/games.js: "shooting/shooting.js".
import { loadProps } from './place.js';
const load = (() => { const kept = new Map(); return (k, f) => { if (!kept.has(k)) kept.set(k, f().catch((e) => { kept.delete(k); throw e; })); return kept.get(k); }; })();

export async function create({ THREE: T, GLTFLoader, game, base }) {
  if (!game.modes || !game.combat) return {}; const at = new URL(base, document.baseURI).href, json = (f) => load(f, () => fetch(at + f).then((r) => { if (!r.ok) throw new Error(f); return r.json(); })), props = () => load('props', () => loadProps({ THREE: T, GLTFLoader, base: at })); let now = null;
  const keep = (m) => { now = m; const stop = m.stop; m.stop = (why) => { if (now === m) now = null; stop(why); }; return m; };
  game.modes.register({ id: 'seyf', title: 'Seyf', about: 'Ikki jamoa: qaroqchilar seyfni portlatadi, qoʻriqchilar toʻxtatadi', min: 2, max: 16, countdown: 3, teams: { count: 2, names: ['Lochinlar', 'Qoplonlar'] },
    options: [{ key: 'map', label: 'Maydon', values: [{ value: 'eski', label: 'Eski shahar' }, { value: 'mirobod', label: 'Mirobod hovlilari' }, { value: 'yunus', label: 'Yunusobod mavzesi' }], default: 'eski' }, { key: 'target', label: 'Gʻalabagacha', values: [3, 5, 7, 10].map((v) => ({ value: v, label: `${v} raund` })), default: 5 }],
    async create(match) { const [m, p, maps] = await Promise.all([import(/* webpackIgnore: true */ /* turbopackIgnore: true */ at + 'seyf.js'), props(), json('maps.json')]); return keep(await m.createSeyf(match, { T, game, base: at, props: p, maps })); } });
  game.modes.register({ id: 'oxirgi', title: 'Oxirgi qahramon', about: 'Parashyutda tushing, qurol toping, oxirigacha tirik qoling', min: 2, max: 16, countdown: 3, teams: { count: 8, size: (o) => o.squad, names: ['1-guruh', '2-guruh', '3-guruh', '4-guruh', '5-guruh', '6-guruh', '7-guruh', '8-guruh'] },
    options: [{ key: 'map', label: 'Hudud', values: [{ value: 'eski', label: 'Eski shahar' }, { value: 'yunus', label: 'Yunusobod' }], default: 'eski' }, { key: 'squad', label: 'Tarkib', values: [{ value: 1, label: 'Yakka' }, { value: 2, label: 'Juftlik' }, { value: 4, label: 'Toʻrtlik' }], default: 2 }, { key: 'pace', label: 'Hudud torayishi', values: [{ value: 0.6, label: 'Tez' }, { value: 1, label: 'Oddiy' }], default: 1 }],
    async create(match) { const [m, p, maps] = await Promise.all([import(/* webpackIgnore: true */ /* turbopackIgnore: true */ at + 'oxirgi.js'), props(), json('last.json')]); return keep(await m.createOxirgi(match, { T, GLTFLoader, game, base: at, props: p, maps })); } });
  return { get locked() { return !!now?.locked; }, onUse: () => now?.onUse?.() || false, useHint: () => now?.useHint?.() ?? null, get miniZoom() { return now?.miniZoom || 0; }, onTake: (c) => now?.onTake?.(c), get now() { return now; } };
}
