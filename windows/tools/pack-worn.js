// Shared by the pages of pack-police.mjs and pack-medics.mjs: small coloured things that somebody wears or carries, as one mesh with a row of colours.
import * as THREE from 'three';
import { box } from './pack-box.js';

/** `roots`: [object, name of its bone, its matrix]. Every point is fast to one bone. */
function gather(roots) {
  const bones = [], colours = [], P = [], N = [], C = [], B = [], I = [], v = new THREE.Vector3();
  for (const [root, name, start] of roots) {
    if (!bones.includes(name)) bones.push(name);
    const visit = (o, m) => {
      if (o.matrixAutoUpdate) o.updateMatrix();
      m = m.clone().multiply(o.matrix);
      if (o.isMesh) {
        const A = o.geometry.attributes, from = P.length / 3, turn = new THREE.Matrix3().getNormalMatrix(m), key = [o.material.color.r, o.material.color.g, o.material.color.b, o.material.roughness, o.material.metalness].join();
        let k = colours.indexOf(key); if (k < 0) { k = colours.length; colours.push(key); }
        for (let i = 0; i < A.position.count; i++) { v.fromBufferAttribute(A.position, i).applyMatrix4(m); P.push(v.x, v.y, v.z); v.fromBufferAttribute(A.normal, i).applyMatrix3(turn).normalize(); N.push(v.x * 127, v.y * 127, v.z * 127, 0); C.push(k); B.push(bones.indexOf(name)); }
        const ix = o.geometry.index?.array ?? [...Array(A.position.count).keys()]; for (const i of ix) I.push(from + i);
      }
      for (const q of o.children) visit(q, m);
    };
    visit(root, start);
  }
  return { points: P.length / 3, triangles: I.length / 3, bones, data: box({ bones, colours: colours.map((c) => c.split(',').map(Number)) }, [new Float32Array(P), new Int8Array(N), new Uint8Array(C), new Uint8Array(B), new Uint16Array(I)]) };
}

/** What a person wears, in the space of somebody of 1.78 m who stands on the ground */
export function worn(rig, items) {
  const own = new THREE.Matrix4().compose(rig.holder.position, rig.holder.quaternion, rig.holder.scale), sk = rig.meshes[0].skeleton;
  return gather(items.map((h) => [h, rig.motion.names[rig.map.get(h.parent)], own.clone().multiply(sk.boneInverses[sk.bones.indexOf(h.parent)].clone().invert())]));
}
/** A thing by itself */
export const thing = (object) => gather([[object, 'none', new THREE.Matrix4()]]);
