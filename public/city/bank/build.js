// What is seen of the bank: bank.json holds every surface, bank.webp their picture and colours, both made by windows/tools/bank.py. One mesh for what the light falls on, one for what shines by itself.
export async function createBuild({ THREE: T, here }) {
  const url = (f) => new URL(f, here).href, [data, map] = await Promise.all([fetch(url('bank.json')).then((r) => { if (!r.ok) throw new Error('bank.json'); return r.json(); }), new T.TextureLoader().loadAsync(url('bank.webp'))]);
  map.flipY = false; map.colorSpace = T.SRGBColorSpace; map.anisotropy = 4; map.needsUpdate = true;
  const paint = new T.MeshStandardMaterial({ map, vertexColors: true, roughness: 0.55 }), glow = new T.MeshStandardMaterial({ map, roughness: 0.6, emissive: '#fff', emissiveMap: map, emissiveIntensity: 0.6 }), street = glow.clone(); // the street's own: its signs are lit when it gets dark
  function geometry(l) {
    const n = l.length / 17, p = new Float32Array(n * 12), m = new Float32Array(n * 12), uv = new Float32Array(n * 8), c = new Float32Array(n * 12), ix = new (n * 4 > 65535 ? Uint32Array : Uint16Array)(n * 6), u = new T.Vector3(), v = new T.Vector3(), a = new T.Vector3();
    for (let i = 0; i < n; i++) {
      const o = i * 17, P = (k, q) => q.set(l[o + k * 3] / 100, l[o + k * 3 + 1] / 100, l[o + k * 3 + 2] / 100); P(0, a); P(1, u).sub(a); P(3, v).sub(a); if (v.lengthSq() < 1e-6) P(2, v).sub(a); u.cross(v).normalize(); if (u.lengthSq() < 0.5) { P(2, u); P(1, v); a.copy(u).sub(v); P(3, u).sub(v); u.copy(a.cross(u)).normalize(); }
      const [x, y, w, h] = data.rects[l[o + 12]], t = [[x + 1, y + h - 1], [x + w - 1, y + h - 1], [x + w - 1, y + 1], [x + 1, y + 1]];
      for (let k = 0; k < 4; k++) { const j = i * 4 + k, s = (l[o + 13 + k] / 100) ** 2; for (let d = 0; d < 3; d++) { p[j * 3 + d] = l[o + k * 3 + d] / 100; m[j * 3 + d] = [u.x, u.y, u.z][d]; c[j * 3 + d] = s; } uv[j * 2] = t[k][0] / 1024; uv[j * 2 + 1] = t[k][1] / 768; }
      ix.set([i * 4, i * 4 + 1, i * 4 + 2, i * 4, i * 4 + 2, i * 4 + 3], i * 6);
    }
    const g = new T.BufferGeometry(); for (const [k, b, w] of [['position', p, 3], ['normal', m, 3], ['uv', uv, 2], ['color', c, 3]]) g.setAttribute(k, new T.BufferAttribute(b, w)); g.setIndex(new T.BufferAttribute(ix, 1)); g.computeBoundingSphere(); return g;
  }
  const made = [], part = (name) => { const o = new T.Group(), q = data.parts[name]; for (const k of ['paint', 'glow']) if (q[k].length) { const g = geometry(q[k]), m = new T.Mesh(g, k === 'paint' ? paint : name === 'front' ? street : glow); made.push(g); m.receiveShadow = name === 'front'; m.castShadow = name === 'front' && k === 'paint'; o.add(m); } return o; };
  const bundle = geometry(data.parts.bundle.paint); made.push(bundle); const stack = new T.InstancedMesh(bundle, paint, data.bundles.length); stack.frustumCulled = false;
  return { data, part, stack, paint, glow, light(night) { const v = 0.12 + 0.75 * night; if (Math.abs(street.emissiveIntensity - v) > 0.01) street.emissiveIntensity = v; }, dispose() { for (const g of made) g.dispose(); stack.dispose(); for (const m of [paint, glow, street]) m.dispose(); map.dispose(); } };
}
