// Puts the metro of the browser game into windows/assets/metro.pak: lines, stations, trains and the pictures on them, drawn by public/city/metro.
// Only what lies below the ground: the raised stations have to wait until the Windows city reaches them.
// usage: node windows/tools/pack-metro.mjs
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { ROOT, draw, save } from './pak.mjs';

const blobs = await draw('pack-metro-page.js');
for (const [name, file] of [['stone', 'metro/tex/marmar.jpg'], ['floor', 'metro/tex/granit.jpg'], ['conc', 'tex/concrete_c.jpg']]) blobs.set(`metro/tex/${name}.jpg`, await readFile(join(ROOT, 'public/city', file)));
await save(join(ROOT, 'windows/assets/metro.pak'), blobs);
