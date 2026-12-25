// Puts the ambulance crew into windows/assets/medics.pak: two people whose overalls are painted by public/city/medics/uniform.js, what they wear and their case.
// Nothing here is downloaded: the models are those of the street, the rest is drawn in code.
// usage: node windows/tools/pack-medics.mjs
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { CREW } from '../../public/city/medics/uniform.js';
import { ROOT, draw, save } from './pak.mjs';
import { dressed } from './pack-dress.mjs';

const drawn = await draw('pack-medics-page.js'), blobs = new Map();
for (const [name, b] of drawn) if (name.endsWith('.gear')) blobs.set(name, b);
for (const { id, from, bare } of CREW) for (const lod of [0, 1, 2]) {
  const file = await readFile(join(ROOT, `public/city/character/people/${from}.lod${lod}.glb`));
  blobs.set(`person/${id}.${lod}.glb`, dressed(file, drawn.get(`cloth.${id}.${lod}`), (i) => bare && drawn.get(`points.${id}.${lod}.${i}`), { rough: 0.82, creases: true }));
}
await save(join(ROOT, 'windows/assets/medics.pak'), blobs);
