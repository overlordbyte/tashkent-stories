// Puts the vehicles of the browser game into windows/assets/cars.pak: every one that cars.mjs lists, in three levels of detail, and the lanes of the streets for the traffic.
// usage: node windows/tools/pack-cars.mjs
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { lighten } from './lighten.mjs';
import { ROOT, save } from './pak.mjs';

/** Triangles of the closest copy where the browser game's one is far heavier than all others */
const MOST = { cobalt: 60000, nexia: 40000 };

const blobs = new Map(), list = JSON.parse(await readFile(join(ROOT, 'windows/crates/shared/src/cars.json')));
for (const n of ['-1_-1', '-1_0', '0_-1', '0_0']) blobs.set(`nav/${n}.json`, await readFile(join(ROOT, `public/city/traffic/nav/${n}.json`))); // the lanes of the 6 x 6 km
for (const { id, type } of list) if (type !== 'politsiya') for (const i of [0, 1, 2]) blobs.set(`car/${id}.lod${i}.glb`, await readFile(join(ROOT, `public/city/car/${id}.lod${i}.glb`)));
for (const [id, most] of Object.entries(MOST)) {
  const name = `car/${id}.lod0.glb`, { file, was, now, off } = await lighten(blobs.get(name), most);
  blobs.set(name, file);
  console.log(`${id}: ${was} -> ${now} triangles, at most ${(off * 1000).toFixed(1)} mm away`);
}
await save(join(ROOT, 'windows/assets/cars.pak'), blobs);
