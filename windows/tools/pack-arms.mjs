// Puts the weapons of the browser game into windows/assets/arms.pak as they are: public/city/combat/*.glb, drawn in Blender for this game.
// usage: node windows/tools/pack-arms.mjs
import { readFile, readdir } from 'node:fs/promises';
import { join } from 'node:path';
import { ROOT, save } from './pak.mjs';

const from = join(ROOT, 'public/city/combat'), blobs = new Map();
for (const f of (await readdir(from)).filter((f) => f.endsWith('.glb'))) blobs.set(`arms/${f}`, await readFile(join(from, f)));
await save(join(ROOT, 'windows/assets/arms.pak'), blobs);
