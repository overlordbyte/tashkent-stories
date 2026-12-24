// Puts the vehicles of the browser game into windows/assets/cars.pak: every one that cars.mjs lists, in three levels of detail, and the lanes of the streets for the traffic.
// usage: node windows/tools/pack-cars.mjs
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { ROOT, save } from './pak.mjs';

const blobs = new Map(), list = JSON.parse(await readFile(join(ROOT, 'windows/crates/shared/src/cars.json')));
for (const n of ['-1_-1', '-1_0', '0_-1', '0_0']) blobs.set(`nav/${n}.json`, await readFile(join(ROOT, `public/city/traffic/nav/${n}.json`))); // the lanes of the 6 x 6 km
for (const { id, type } of list) if (type !== 'politsiya') for (const i of [0, 1, 2]) blobs.set(`car/${id}.lod${i}.glb`, await readFile(join(ROOT, `public/city/car/${id}.lod${i}.glb`)));
await save(join(ROOT, 'windows/assets/cars.pak'), blobs);
