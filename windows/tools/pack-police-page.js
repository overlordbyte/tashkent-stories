// Runs inside Chrome for pack-police.mjs: dresses the officer, draws his tablet and the livery.
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { Motion, Rig } from '/public/city/character/rig.js';
import { dressOfficer, makeTablet } from '/public/city/police/uniform.js';
import { HEIGHT } from '/public/city/character/roster.js';
import { box, send } from './pack-box.js';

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
    const own = new THREE.Matrix4().compose(rig.holder.position, rig.holder.quaternion, rig.holder.scale), sk = rig.meshes[0].skeleton, bones = [], colours = [], P = [], N = [], C = [], B = [], I = [], v = new THREE.Vector3();
    for (const h of items) {
      const bone = h.parent, name = rig.motion.names[rig.map.get(bone)], M = own.clone().multiply(sk.boneInverses[sk.bones.indexOf(bone)].clone().invert());
      if (!bones.includes(name)) bones.push(name);
      const visit = (o, m) => {
        if (o.matrixAutoUpdate) o.updateMatrix();
        m = m.clone().multiply(o.matrix);
        if (o.isMesh) {
          const c = o.material.color.getHex(THREE.LinearSRGBColorSpace), A = o.geometry.attributes, from = P.length / 3, turn = new THREE.Matrix3().getNormalMatrix(m), key = [o.material.color.r, o.material.color.g, o.material.color.b, o.material.roughness, o.material.metalness].join();
          let k = colours.findIndex((q) => q.key === key); if (k < 0) { k = colours.length; colours.push({ key, c, value: key.split(',').map(Number) }); }
          for (let i = 0; i < A.position.count; i++) { v.fromBufferAttribute(A.position, i).applyMatrix4(m); P.push(v.x, v.y, v.z); v.fromBufferAttribute(A.normal, i).applyMatrix3(turn).normalize(); N.push(v.x * 127, v.y * 127, v.z * 127, 0); C.push(k); B.push(bones.indexOf(name)); }
          const ix = o.geometry.index?.array ?? [...Array(A.position.count).keys()]; for (const i of ix) I.push(from + i);
        }
        for (const q of o.children) visit(q, m);
      };
      visit(h, M);
    }
    console.log(`the uniform: ${P.length / 3} points, ${I.length / 3} triangles on ${bones}`);
    await send('person/ppx.gear', box({ bones, colours: colours.map((c) => c.value) }, [new Float32Array(P), new Int8Array(N), new Uint8Array(C), new Uint8Array(B), new Uint16Array(I)]));
  }
  // the form on the tablet as it fills in: thirteen pictures of 384 x 256, four in a row
  const t = makeTablet(THREE), screen = t.children.find((o) => o.material.map).material.map.image, all = document.createElement('canvas'); all.width = 1536; all.height = 1024;
  for (let i = 0; i < 13; i++) { t.show(i / 12); all.getContext('2d').drawImage(screen, (i % 4) * 384, Math.floor(i / 4) * 256); }
  await send('police/form.webp', await webp(all));
  // cruiser.js keeps its painter to itself
  const own = await (await fetch('/public/city/police/cruiser.js')).text(), { livery } = await import(URL.createObjectURL(new Blob([own + '\nexport { paint as livery };'], { type: 'text/javascript' })));
  await send('police/livery.webp', await webp(livery(THREE).image, 0.92));
};
