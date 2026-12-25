// The city: windows/assets/city.pak
// The browser game's own code (game/tiles.js, look.js, trees.js, street.js, detail.js, milliy.js) draws it in a headless Chrome, so both games show the same one.
// usage: node windows/tools/pack-city.mjs [tiles of 1500 m from the centre] [how many of them with balconies, pipes and shop signs] [file]
import { readFile, readdir } from 'node:fs/promises';
import { join } from 'node:path';
import { ROOT, draw, press, save } from './pak.mjs';

const reach = +(process.argv[2] || 7), fine = +(process.argv[3] || 5), blobs = await draw('pack-page.js', null, press, [0, 1, 2, 3].map((share) => ({ reach, fine, share, shares: 4 }))), add = async (name, file) => blobs.set(name, await press(name, await readFile(join(ROOT, 'public/city', file))));
for (const n of ['asphalt', 'paving', 'grass', 'soil', 'concrete', 'plaster', 'roof', 'bitumen']) for (const k of ['c', 'n']) await add(`tex/${n}_${k}.jpg`, `tex/${n}_${k}.jpg`);
await add('tex/leaves.webp', 'tex/leaves.webp');
await add('tex/landmarks.webp', 'landmarks/landmarks.webp');
await add('tex/noise.jpg', 'tex/noise.jpg');
for (const n of await readdir(join(ROOT, 'public/city/traffic/nav'))) if (/^-?\d+_-?\d+\.json$/.test(n)) await add(`nav/${n}`, `traffic/nav/${n}`); // the lanes, in squares of 6 km
await save(process.argv[4] || join(ROOT, 'windows/assets/city.pak'), blobs);
