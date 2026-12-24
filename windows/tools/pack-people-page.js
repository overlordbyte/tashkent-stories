// Runs inside Chrome for pack-people.mjs: cuts a doppi for every head and draws the three patterns.
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { Motion, Rig } from '/public/city/character/rig.js';
import { dress } from '/public/city/character/national.js';
import { PEOPLE, HEIGHT, lodsOf } from '/public/city/character/roster.js';
import { box, send } from './pack-box.js';

const base = '/public/city/character/';
window.pack = async () => {
  const [json, bin] = await Promise.all([fetch(base + 'motion.json').then((r) => r.json()), fetch(base + 'motion.bin').then((r) => r.arrayBuffer())]), drawn = new Set();
  for (const p of PEOPLE) {
    if (p.hat) continue;
    const root = (await new GLTFLoader().loadAsync(base + lodsOf(p.id)[0].url)).scene, rig = new Rig(THREE, root, new Motion(THREE, structuredClone(json), bin), HEIGHT);
    const kind = p.id === 'person' ? 'andijon' : p.sex === 'f' ? 'iroqi' : 'doppi', { meshes: [cap], plane } = dress(THREE, { rig, meshes: rig.meshes, wear: [kind] });
    if (!drawn.has(kind)) { drawn.add(kind); const c = cap.material.map.image, b = await new Promise((ok) => c.toBlob(ok, 'image/webp', 0.86)); await send(`person/cap.${kind}.webp`, b); }
    // into the space of a person of 1.78 m who stands on the ground
    const M = new THREE.Matrix4().compose(rig.holder.position, rig.holder.quaternion, rig.holder.scale), g = cap.geometry.clone().applyMatrix4(M), P = g.attributes.position, L = g.attributes.normal, n = P.count, N = new Int8Array(n * 4);
    for (let i = 0; i < n; i++) { N[i * 4] = L.getX(i) * 127; N[i * 4 + 1] = L.getY(i) * 127; N[i * 4 + 2] = L.getZ(i) * 127; }
    const cut = new THREE.Plane(new THREE.Vector3(plane.x, plane.y, plane.z), plane.w).applyMatrix4(M); // what is above it is under the cap
    await send(`person/${p.id}.cap`, box({ kind, plane: [...cut.normal.toArray(), cut.constant] }, [new Float32Array(P.array), N, new Float32Array(g.attributes.uv.array), new Uint16Array(g.index.array)]));
  }
};
