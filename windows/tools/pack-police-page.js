// Runs inside Chrome for pack-police.mjs: dresses the officer, draws his tablet and the livery.
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { Motion, Rig } from '/public/city/character/rig.js';
import { dressOfficer, makeTablet } from '/public/city/police/uniform.js';
import { HEIGHT } from '/public/city/character/roster.js';
import { send } from './pack-box.js';
import { worn } from './pack-worn.js';

const base = '/public/city/character/', webp = (c, q = 0.9) => new Promise((ok) => c.toBlob(ok, 'image/webp', q));
window.pack = async () => {
  const [json, bin] = await Promise.all([fetch(base + 'motion.json').then((r) => r.json()), fetch(base + 'motion.bin').then((r) => r.arrayBuffer())]);
  for (const lod of [0, 1, 2]) {
    const g = await new GLTFLoader().loadAsync(`${base}people/m4.lod${lod}.glb`), rig = new Rig(THREE, g.scene, new Motion(THREE, structuredClone(json), bin), HEIGHT);
    const where = new Map(rig.meshes.map((m) => [m, g.parser.associations.get(m)?.primitives ?? 0])), { items } = await dressOfficer(THREE, { rig, object: rig.holder });
    let cloth = null;
    for (const m of rig.meshes) if (m.userData.ppx) { cloth = m.material.map.image; await send(`slim.${lod}.${where.get(m)}`, new Float32Array(m.geometry.attributes.position.array)); }
    await send(`cloth.${lod}`, await webp(cloth));
    if (lod) continue;
    // what he wears, in the space of a person of 1.78 m who stands on the ground, each point on one bone
    const { data, points, triangles, bones } = worn(rig, items);
    console.log(`the uniform: ${points} points, ${triangles} triangles on ${bones}`);
    await send('person/ppx.gear', data);
  }
  // the form on the tablet as it fills in: thirteen pictures of 384 x 256, four in a row
  const t = makeTablet(THREE), screen = t.children.find((o) => o.material.map).material.map.image, all = document.createElement('canvas'); all.width = 1536; all.height = 1024;
  for (let i = 0; i < 13; i++) { t.show(i / 12); all.getContext('2d').drawImage(screen, (i % 4) * 384, Math.floor(i / 4) * 256); }
  await send('police/form.webp', await webp(all));
  // cruiser.js keeps its painter to itself
  const own = await (await fetch('/public/city/police/cruiser.js')).text(), { livery } = await import(URL.createObjectURL(new Blob([own + '\nexport { paint as livery };'], { type: 'text/javascript' })));
  await send('police/livery.webp', await webp(livery(THREE).image, 0.92));
};
