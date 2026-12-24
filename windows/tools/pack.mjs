// Turns the browser game's city, people, vehicles, weapons, metro, police and medics into files for the Windows game: windows/assets/city.pak, people.pak, cars.pak, arms.pak, metro.pak, police.pak and medics.pak
// The browser game's own code (game/tiles.js, look.js, trees.js, street.js, detail.js, milliy.js) draws the city in a headless Chrome, so both games show the same one.
// usage: npm install (in the repository), then: node windows/tools/pack.mjs [tiles from the centre, default 2]; only the people or the metro: node windows/tools/pack-people.mjs, pack-metro.mjs
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { ROOT, draw, save } from './pak.mjs';

const blobs = await draw('pack-page.js', +(process.argv[2] || 2));
for (const n of ['asphalt', 'paving', 'grass', 'soil', 'concrete', 'plaster', 'roof', 'bitumen']) for (const k of ['c', 'n']) blobs.set(`tex/${n}_${k}.jpg`, await readFile(join(ROOT, `public/city/tex/${n}_${k}.jpg`)));
blobs.set('tex/leaves.webp', await readFile(join(ROOT, 'public/city/tex/leaves.webp')));
blobs.set('tex/landmarks.webp', await readFile(join(ROOT, 'public/city/landmarks/landmarks.webp')));
blobs.set('tex/noise.jpg', await readFile(join(ROOT, 'public/city/tex/noise.jpg')));
await save(join(ROOT, 'windows/assets/city.pak'), blobs);
await import('./pack-people.mjs');
await import('./pack-cars.mjs');
await import('./pack-arms.mjs');
await import('./pack-metro.mjs');
await import('./pack-police.mjs');
await import('./pack-medics.mjs');
