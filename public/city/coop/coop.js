// Games for friends in the living city: one job done together, koʻpkari on wheels, police and thieves.
// Modes for games/ (game.modes), see games/README.md. Plugin: "coop/coop.js", after games/games.js and before multiplayer/.
import { createJob } from './jobs.js';
import { createKopkari } from './kopkari.js';
import { createQuvlov } from './quvlov.js';

export async function create({ game, base }) {
  const M = game.missions; if (!game.modes || !M?.pin || !M.guide) return {}; const root = new URL(game.base, document.baseURI).href, get = (f) => import(/* webpackIgnore: true */ /* turbopackIgnore: true */ root + f), [{ createMissionSound }, { PLACE }] = await Promise.all([get('missions/sound.js'), get('missions/story.js')]), sound = createMissionSound(() => game.audio), tools = { base, place: PLACE, sound };
  const places = [['milliy', 'Milliy bogʻ'], ['amir', 'Amir Temur xiyoboni'], ['chorsu', 'Chorsu'], ['city', 'Tashkent City'], ['stadion', 'Bunyodkor stadioni']].map(([value, label]) => ({ value, label })), rules = { traffic: true, people: true, police: false, respawn: 'mode' }, minutes = (...n) => n.map((value) => ({ value, label: `${value} daqiqa` }));
  game.modes.register({ id: 'birga', title: 'Birga missiya', about: 'Hamma bir tomonda: ishni boʻlishib, vaqtida bajaring', min: 1, max: 8, rules, countdown: 4, options: [{ key: 'ish', label: 'Missiya', values: [{ value: 'toy', label: 'Katta toʻy' }, { value: 'ogri', label: 'Oʻgʻrilar izidan' }], default: 'toy' }], create: (m) => createJob(m, tools) });
  game.modes.register({ id: 'kopkari', title: 'Koʻpkari', about: 'Mashinada uloq talashish: oling, urib oling, marraga yetkazing', min: 2, max: 12, rules: { ...rules, people: false }, countdown: 4, options: [{ key: 'joy', label: 'Joy', values: places, default: 'milliy' }, { key: 'mashina', label: 'Mashina', values: [{ value: 'nexia', label: 'Hammaga Nexia' }, { value: 'tico', label: 'Hammaga Tico' }, { value: 'cobalt', label: 'Hammaga Cobalt' }, { value: 'bus', label: 'Hammaga avtobus' }, { value: 'own', label: 'Har kimga oʻziniki' }], default: 'nexia' }, { key: 'ochko', label: 'Gʻalaba uchun', values: [2, 3, 5].map((value) => ({ value, label: `${value} ta uloq` })), default: 3 }, { key: 'vaqt', label: 'Vaqt', values: minutes(6, 10, 15), default: 10 }], create: (m) => createKopkari(m, tools) });
  game.modes.register({ id: 'quvlov', title: 'Mirshab va oʻgʻri', about: 'Bir tomon sumka yigʻadi va qochadi, bir tomon ushlaydi', min: 2, max: 12, teams: { count: 2, names: ['Mirshablar', 'Oʻgʻrilar'] }, rules, countdown: 4, options: [{ key: 'joy', label: 'Joy', values: places, default: 'amir' }, { key: 'vaqt', label: 'Vaqt', values: minutes(4, 6, 8), default: 6 }], create: (m) => createQuvlov(m, tools) });
  return { dispose() { sound.dispose(); } };
}
