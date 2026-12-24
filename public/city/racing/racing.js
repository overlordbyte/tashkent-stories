// Races with friends: a mode for games/ (game.modes). Plugin of the map game: "racing/racing.js", after games/games.js.
import { loadTracks } from './track.js';
import { loadCars } from './cars.js';
import { createRace } from './race.js';

export async function create({ game, base }) {
  if (!game.modes) return {}; const root = new URL(game.base, document.baseURI).href, here = new URL(base, document.baseURI).href;
  const [tracks, cars, { createMissionSound }] = await Promise.all([loadTracks(here + 'tracks.json'), loadCars(root), import(/* webpackIgnore: true */ /* turbopackIgnore: true */ root + 'missions/sound.js')]), sound = createMissionSound(() => game.audio);
  const km = (t) => `${(t.length / 1000).toFixed(1).replace('.', ',')} km`;
  game.modes.register({ id: 'poyga', title: 'Poyga', about: 'Toshkent koʻchalarida 8 kishigacha. Bitta oʻzingiz boʻlsangiz, raqiblar bilan.', min: 1, max: 8, teams: null, countdown: 0,
    options: [
      { key: 'track', label: 'Trassa', values: tracks.map((t) => ({ value: t.id, label: `${t.name}, ${km(t)}`, about: t.note })), default: tracks[0].id },
      { key: 'laps', label: 'Davralar', values: [{ value: 0, label: 'Trassaga mos' }, ...[1, 2, 3, 5].map((n) => ({ value: n, label: String(n) }))], default: 0 },
      { key: 'cars', label: 'Mashinalar', values: cars.classes.map(({ value, label }) => ({ value, label })), default: 'any' },
      { key: 'time', label: 'Vaqt', values: [{ value: 'now', label: 'Hozirgi' }, { value: 'day', label: 'Kunduz' }, { value: 'evening', label: 'Kechqurun' }, { value: 'night', label: 'Tun' }], default: 'now' },
      { key: 'nitro', label: 'Nitro', values: [{ value: true, label: 'Bor' }, { value: false, label: 'Yoʻq' }], default: true },
      { key: 'bots', label: 'Raqiblar (yolgʻiz oʻynasangiz)', values: [0, 1, 2, 3].map((n) => ({ value: n, label: String(n) })), default: 3 },
    ],
    create: (match) => createRace(match, { tracks, cars, sound, base }) });
  return { dispose() { sound.dispose(); } };
}
