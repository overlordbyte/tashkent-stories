// Runs inside Chrome for pack-medics.mjs: dresses the two of the ambulance and builds their case and stretcher.
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { Motion, Rig } from '/public/city/character/rig.js';
import { HEIGHT } from '/public/city/character/roster.js';
import { CREW, dressMedic, makeCase, makeStretcher } from '/public/city/medics/uniform.js';
import { send } from './pack-box.js';
import { thing, worn } from './pack-worn.js';

const base = '/public/city/character/';
window.pack = async () => {
  const [json, bin] = await Promise.all([fetch(base + 'motion.json').then((r) => r.json()), fetch(base + 'motion.bin').then((r) => r.arrayBuffer())]);
  for (const who of CREW) for (const lod of [0, 1, 2]) {
    const g = await new GLTFLoader().loadAsync(`${base}people/${who.from}.lod${lod}.glb`), rig = new Rig(THREE, g.scene, new Motion(THREE, structuredClone(json), bin), HEIGHT);
    const where = new Map(rig.meshes.map((m) => [m, g.parser.associations.get(m)?.primitives ?? 0])), { items } = await dressMedic(THREE, { rig, object: rig.holder }, who);
    let cloth = null;
    for (const m of rig.meshes) if (m.userData.medic) { cloth = m.material.map.image; if (who.bare) await send(`points.${who.id}.${lod}.${where.get(m)}`, new Float32Array(m.geometry.attributes.position.array)); }
    await send(`cloth.${who.id}.${lod}`, await new Promise((ok) => cloth.toBlob(ok, 'image/webp', 0.9)));
    if (!lod) { const { data, points, triangles, bones } = worn(rig, items); console.log(`${who.id} wears ${points} points, ${triangles} triangles on ${bones}`); await send(`person/${who.id}.gear`, data); }
  }
  await send('medics/case.gear', thing(makeCase(THREE)).data);
  await send('medics/stretcher.gear', thing(makeStretcher(THREE)).data);
};
