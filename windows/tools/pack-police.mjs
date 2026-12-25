// Puts the police of the browser game into windows/assets/police.pak: the PPX officer (uniform.js painted into the person m4, and what he wears), the pictures on his
// tablet and the livery of the car (cruiser.js). Nothing here is downloaded: all of it is drawn by the browser game's own code.
// usage: node windows/tools/pack-police.mjs
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { ROOT, draw, save } from './pak.mjs';
import { dressed } from './pack-dress.mjs';

const drawn = await draw('pack-police-page.js'), blobs = new Map();
for (const [name, b] of drawn) if (!/^(cloth|slim)\./.test(name)) blobs.set(name, b);
for (const lod of [0, 1, 2]) blobs.set(`person/ppx.${lod}.glb`, dressed(await readFile(join(ROOT, `public/city/character/people/m4.lod${lod}.glb`)), drawn.get(`cloth.${lod}`), (i) => drawn.get(`slim.${lod}.${i}`)));
await save(join(ROOT, 'windows/assets/police.pak'), blobs);
