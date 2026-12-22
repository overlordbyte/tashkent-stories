// A policeman on foot: one of the street people in a uniform painted over his clothes, with a peaked cap.
//   const o = await createOfficer({ THREE, GLTFLoader, clone, scene, city, base });   base: the character folder
const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), looks = new Map();

function uniform(T, map) { // shirt blue, trousers and shoes dark, hands as they are
  if (looks.has(map.image)) return looks.get(map.image); const im = map.image, S = im.width, c = document.createElement('canvas'); c.width = c.height = S; const g = c.getContext('2d', { willReadFrequently: true }); g.drawImage(im, 0, 0, S, S); const I = g.getImageData(0, 0, S, S), d = I.data;
  for (let y = 0; y < S; y++) for (let x = 0; x < S; x++) { const i = (y * S + x) * 4, R = d[i], G = d[i + 1], B = d[i + 2], l = (R * 0.3 + G * 0.59 + B * 0.11) / 255, sat = (Math.max(R, G, B) - Math.min(R, G, B)) / (Math.max(R, G, B) || 1), v = y / S; let t;
    if (v > 0.8 && sat > 0.22 && l > 0.42) continue; if (sat > 0.45 && l < 0.4) t = [l * 60, l * 62, l * 70]; else if (sat > 0.17) t = [l * 48, l * 66, l * 118]; else t = [l * 150, l * 200, l * 300]; d[i] = t[0]; d[i + 1] = t[1]; d[i + 2] = Math.min(255, t[2]); }
  g.putImageData(I, 0, 0); const t = new T.CanvasTexture(c); t.flipY = map.flipY; t.colorSpace = map.colorSpace; t.wrapS = map.wrapS; t.wrapT = map.wrapT; t.channel = map.channel; looks.set(map.image, t); return t;
}
function cap(T) {
  const g = new T.Group(), navy = new T.MeshStandardMaterial({ color: '#17264d', roughness: 0.85 }), black = new T.MeshStandardMaterial({ color: '#0c0d10', roughness: 0.25 }), red = new T.MeshStandardMaterial({ color: '#a51f24', roughness: 0.8 }), gold = new T.MeshStandardMaterial({ color: '#d8ae3c', roughness: 0.35, metalness: 0.8 });
  const add = (geo, m, x, y, z, rx = 0) => { const o = new T.Mesh(geo, m); o.position.set(x, y, z); o.rotation.x = rx; o.castShadow = true; g.add(o); return o; };
  add(new T.CylinderGeometry(0.103, 0.1, 0.045, 20, 1), red, 0, 0, 0).scale.z = 1.16; add(new T.CylinderGeometry(0.142, 0.104, 0.045, 24, 1), navy, 0, 0.043, 0.008, 0.06).scale.z = 1.12; add(new T.SphereGeometry(0.141, 20, 6, 0, 6.3, 0, 1.4), navy, 0, 0.062, 0.009, 0.06).scale.set(1, 0.16, 1.12);
  add(new T.CylinderGeometry(0.108, 0.125, 0.008, 18, 1, false, -1.2, 2.4), black, 0, -0.024, 0.042, 0.3); add(new T.CylinderGeometry(0.016, 0.016, 0.008, 10).rotateX(Math.PI / 2), gold, 0, 0.02, 0.121); return g;
}
export async function createOfficer({ THREE: T, GLTFLoader, clone, scene, city, base }) {
  const { createCharacter } = await import(/* webpackIgnore: true */ /* turbopackIgnore: true */ new URL(base + 'character.js', document.baseURI).href);
  const c = createCharacter({ THREE: T, GLTFLoader, clone, scene, city, base, height: 1.8, lods: [{ url: 'people/m4.lod1.glb', distance: 0 }, { url: 'people/m4.lod2.glb', distance: 22 }] }); c.object.visible = false; c.police = true; await c.ready;
  const dress = (ms) => ms.forEach((m) => [].concat(m.material).forEach((t) => { if (t.name === 'body' && t.map && !t.userData.uniform) { t.userData.uniform = 1; t.map = uniform(T, t.map); } }));
  // the cap sits on the head bone, placed in the pose the model was made in
  const w = c.rig.write.find((q) => q.k === c.rig.idx.head), sk = c.rig.meshes[0].skeleton, i = sk.bones.indexOf(w.b), g = cap(T), place = new T.Matrix4().compose(new T.Vector3(0, 0, 0), c.rig.toModel.clone().invert(), new T.Vector3(1, 1, 1)), head = new T.Vector3().setFromMatrixPosition(sk.boneInverses[i].clone().invert());
  place.setPosition(head.add(new T.Vector3(0, 0.155, 0.028).applyQuaternion(c.rig.toModel.clone().invert()))); g.applyMatrix4(sk.boneInverses[i].clone().multiply(place)); w.b.add(g);
  c.dress = () => c.object.traverse((o) => { if (o.isSkinnedMesh) dress([o]); }); c.dress(); let stuck = 0, side = 1, round = 0;
  // sits in a car from the start, as if he had driven it
  c.sit = (car) => { c.revive(car.position.x, car.position.z, car.heading); c.car = car; c.mode = 'seat'; c.object.visible = true; stuck = round = 0; };
  c.follow = (dt, goal, gait, stop = 0.9) => { // walk to a point, round whatever is in the way
    const dx = goal.x - c.position.x, dz = goal.z - c.position.z, d = Math.hypot(dx, dz) || 1; if (d < stop || !c.alive) { c.step(dt, {}); return d; } let x = dx / d, z = dz / d;
    if (c.mode === 'move' && c.speed < 1 && d > stop + 0.5) { if ((stuck += dt) > 0.7) { stuck = 0; round = 0.9; side = -side; } } else stuck = 0; if ((round -= dt) > 0) [x, z] = [x * 0.25 + z * side, z * 0.25 - x * side];
    c.stamina = Math.max(c.stamina, 46); const k = clamp((d - stop) * 0.9 + 0.35, 0, 1); c.step(dt, { x: x * k, z: z * k, gait }); return d; };
  return c;
}
