// Puts the people of the browser game into windows/assets/people.pak: models, recorded movements, and the doppi of each head, cut by the browser game's national.js.
// usage: node windows/tools/pack-people.mjs
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { ROOT, draw, save } from './pak.mjs';
import { CREW } from '../../public/city/medics/uniform.js';
import { PEOPLE, lodsOf } from '../../public/city/character/roster.js';

const blobs = await draw('pack-people-page.js'), from = (f) => readFile(join(ROOT, 'public/city/character', f));
for (const f of ['motion.json', 'motion.bin', 'people.json', 'people.bin', 'moves.json', 'moves.bin', 'jumps.json', 'jumps.bin', 'acts.json', 'acts.bin']) blobs.set(`person/${f}`, await from(f));
for (const p of PEOPLE) for (const [i, l] of lodsOf(p.id).entries()) blobs.set(`person/${p.id}.${i}.glb`, await from(l.url));
// the officer and the ambulance crew come last; pack-police.mjs and pack-medics.mjs dress them
blobs.set('person/list.json', Buffer.from(JSON.stringify([...PEOPLE, { id: 'ppx', name: 'PPX', sex: 'm', age: 44, about: 'Politsiyachi', hat: true, police: true }, ...CREW.map((c) => ({ id: c.id, name: c.name, sex: c.sex, age: 32, about: 'Tez yordam', hat: true, medic: true }))])));
await save(join(ROOT, 'windows/assets/people.pak'), blobs);
