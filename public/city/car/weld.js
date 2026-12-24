// Few drawing commands per vehicle. Every mesh with its own material costs the page about 15 microseconds each time it is drawn, whatever its size.
//  1. Opaque materials without a picture ("solid": trim, seats, chrome, discs ...) differ only in colour, roughness and metalness. Those three stand in one small
//     table of texels shared by all vehicles, so all such parts of a door, or of a whole car, are one mesh with one material.
//  2. While nothing hangs open, turns or has fallen off, the hinged parts are drawn together too, one mesh per material ("welded"). A part that starts to move
//     leaves the welded meshes and shows its own; dents are copied into both.
//  3. One mesh of the welded body throws the shadow, for the paint as well.
const SIZE = 64, tables = new WeakMap();

function table(THREE) {
  let t = tables.get(THREE); if (t) return t;
  const make = (space) => { const d = new THREE.DataTexture(new Uint8Array(SIZE * SIZE * 4).fill(255), SIZE, SIZE); d.colorSpace = space; d.needsUpdate = true; return d; }; // DataTexture: nearest texel, no smaller copies
  t = { color: make(THREE.SRGBColorSpace), rough: make(THREE.NoColorSpace), at: new Map(), C: new THREE.Color() }; tables.set(THREE, t); return t;
}
/** Where in the table a material stands: [u, v]. */
function texel(THREE, m) {
  const t = table(THREE), byte = (x) => Math.max(0, Math.min(255, Math.round(x * 255))), rgb = (t.C.copy(m.color).getHex(THREE.SRGBColorSpace)), r = byte(m.roughness ?? 1), k = byte(m.metalness ?? 0), key = rgb + '/' + r + '/' + k; let i = t.at.get(key);
  if (i === undefined) { i = Math.min(t.at.size, SIZE * SIZE - 1); t.at.set(key, i); t.color.image.data.set([rgb >> 16, (rgb >> 8) & 255, rgb & 255, 255], i * 4); t.rough.image.data.set([255, r, k, 255], i * 4); t.color.needsUpdate = t.rough.needsUpdate = true; }
  return [(i % SIZE + .5) / SIZE, (Math.floor(i / SIZE) + .5) / SIZE];
}
/** The one material of all plain parts of one vehicle. */
export const solidMaterial = (THREE) => { const t = table(THREE); return new THREE.MeshStandardMaterial({ name: 'solid', map: t.color, roughnessMap: t.rough, metalnessMap: t.rough, roughness: 1, metalness: 1, side: THREE.DoubleSide }); };
const OWN = /^(paint|glass|lamps|lampsR|head|brake|tail[LR]?)$/; // these change by themselves: garage, lamps, broken windows
export const plain = (m) => !OWN.test(m.name) && !m.transparent && !m.alphaTest && !m.map && !m.normalMap && !m.roughnessMap && !m.emissiveMap && !m.aoMap && !m.vertexColors && !(m.clearcoat > .05) && !(m.emissive && m.emissive.r + m.emissive.g + m.emissive.b > 0 && m.emissiveIntensity > 0);

/** A mesh as plain numbers: { k, material, p, n, uv, ix }, moved by matrix. */
export function unpack(THREE, o, matrix) {
  const g = o.geometry, P = g.attributes.position, N = g.attributes.normal, U = g.attributes.uv, c = P.count, p = new Float32Array(c * 3), n = new Float32Array(c * 3), v = new THREE.Vector3(), nm = new THREE.Matrix3().getNormalMatrix(matrix); let uv = null;
  for (let i = 0; i < c; i++) { v.fromBufferAttribute(P, i).applyMatrix4(matrix).toArray(p, i * 3); v.fromBufferAttribute(N, i).applyMatrix3(nm).normalize().toArray(n, i * 3); }
  if (U && o.material.map) { uv = new Float32Array(c * 2); for (let i = 0; i < c; i++) { uv[i * 2] = U.getX(i); uv[i * 2 + 1] = U.getY(i); } }
  return { k: o.material.name, material: o.material, p, n, uv, ix: g.index ? Uint32Array.from(g.index.array) : Uint32Array.from({ length: c }, (_, i) => i) };
}
/** Several of those as one. casts(k): does it throw a shadow? Their triangles come last, from index `cast` on. soft(k): how far it gives way in a dent. */
export function join(THREE, list, { solid = false, casts = () => true, soft = null } = {}) {
  let nv = 0, ni = 0; for (const s of list) { nv += s.p.length / 3; ni += s.ix.length; } const p = new Float32Array(nv * 3), n = new Float32Array(nv * 3), uv = solid || list.some((s) => s.uv) ? new Float32Array(nv * 2) : null, ix = new Uint32Array(ni), give = soft && new Float32Array(nv); let v = 0, i = 0, cast = -1;
  for (const s of [...list.filter((q) => !casts(q.k)), null, ...list.filter((q) => casts(q.k))]) {
    if (!s) { cast = i; continue; } const c = s.p.length / 3; p.set(s.p, v * 3); n.set(s.n, v * 3); if (solid) { const [a, b] = texel(THREE, s.material); for (let j = v; j < v + c; j++) { uv[j * 2] = a; uv[j * 2 + 1] = b; } } else if (s.uv) uv.set(s.uv, v * 2);
    if (give) give.fill(soft(s.k), v, v + c); for (let j = 0; j < s.ix.length; j++) ix[i + j] = s.ix[j] + v; v += c; i += s.ix.length;
  }
  return { p, n, uv, ix, cast, give };
}
export function geometry(THREE, { p, n, uv, ix }) { const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.BufferAttribute(p, 3)); g.setAttribute('normal', new THREE.BufferAttribute(n, 3)); if (uv) g.setAttribute('uv', new THREE.BufferAttribute(uv, 2)); g.setIndex(new THREE.BufferAttribute(ix, 1)); return g; }
/** Only the triangles from `cast` on throw a shadow. */
export function shadowFrom(m, cast) {
  const all = m.geometry.index.count; m.castShadow = cast < all; if (cast <= 0 || cast >= all) return m;
  m.onBeforeShadow = () => m.geometry.setDrawRange(cast, Infinity); m.onAfterShadow = () => m.geometry.setDrawRange(0, Infinity); return m;
}

/**
 * The welded copy. holder: the group it hangs in; mats: material by key.
 *   add(part, mesh, key, cast)   key: material key, cast: first triangle index that throws a shadow (none: Infinity)
 *   build()                      after the last add, with every part in its place at rest
 *   live(part, on)               on: the part draws itself, in `loose` groups that the caller made; off: it is part of the welded meshes
 *   bake(part)                   take over where the part stands now (wheels of a parked car)
 *   touch(mesh)                  its geometry has changed (dent, repair)
 *   step()                       once per frame: does what is needed, nothing in most frames
 */
export function createWeld(THREE, holder, mats, radius) {
  const items = [], parts = new Map(), byMesh = new Map(), me = { add, build, live, bake, touch, step, dispose, group: new THREE.Group(), isLive: (part) => !!parts.get(part)?.live, has: (part) => parts.has(part) }; me.group.name = 'weld'; holder.add(me.group);
  let P = null, N = null, meshes = {}, stale = true; const inv = new THREE.Matrix4(), nm = new THREE.Matrix3(), rel = new THREE.Matrix4(), v = new THREE.Vector3();
  function add(part, mesh, key, cast = Infinity) { let q = parts.get(part); if (!q) parts.set(part, (q = { live: false, items: [], groups: new Set() })); const it = { part: q, mesh, key, cast, start: 0, n: mesh.geometry.attributes.position.count, at: new THREE.Matrix4() }; items.push(it); q.items.push(it); q.groups.add(mesh.parent); byMesh.set(mesh, it); }
  function build() {
    let c = 0; for (const it of items) { it.start = c; c += it.n; } const uv = new Float32Array(c * 2); P = new THREE.BufferAttribute(new Float32Array(c * 3), 3); N = new THREE.BufferAttribute(new Float32Array(c * 3), 3); const U = new THREE.BufferAttribute(uv, 2);
    for (const it of items) { const u = it.mesh.geometry.attributes.uv; if (u) for (let i = 0; i < it.n; i++) { uv[(it.start + i) * 2] = u.getX(i); uv[(it.start + i) * 2 + 1] = u.getY(i); } }
    for (const q of parts.values()) place(q);
    for (const key of new Set(['solid', ...items.map((it) => it.key)])) { const g = new THREE.BufferGeometry(); g.setAttribute('position', P); g.setAttribute('normal', N); if (mats[key]?.map) g.setAttribute('uv', U); g.boundingSphere = new THREE.Sphere(new THREE.Vector3(...radius.slice(0, 3)), radius[3]); const m = (meshes[key] = new THREE.Mesh(g, mats[key])); m.userData = { k: key, weld: true }; m.receiveShadow = true; if (key === 'glass') { m.renderOrder = 3; m.receiveShadow = false; } me.group.add(m); }
    const s = meshes.solid; s.castShadow = true; s.onBeforeShadow = () => { const c = s.userData.cast; s.geometry.setDrawRange(c[0], c[1]); }; s.onAfterShadow = () => s.geometry.setDrawRange(0, s.userData.main); show();
  }
  function place(q) { holder.updateWorldMatrix(true, false); inv.copy(holder.matrixWorld).invert(); for (const it of q.items) { it.mesh.updateWorldMatrix(true, false); it.at.multiplyMatrices(inv, it.mesh.matrixWorld); copy(it); } }
  function copy(it) {
    const a = it.mesh.geometry.attributes, p = a.position.array, n = a.normal.array, e = it.at.elements, o = it.start * 3, X = P.array, Y = N.array; nm.setFromMatrix4(it.at); const r = nm.elements;
    for (let i = 0; i < p.length; i += 3) { const x = p[i], y = p[i + 1], z = p[i + 2], j = o + i; X[j] = e[0] * x + e[4] * y + e[8] * z + e[12]; X[j + 1] = e[1] * x + e[5] * y + e[9] * z + e[13]; X[j + 2] = e[2] * x + e[6] * y + e[10] * z + e[14]; const a = n[i], b = n[i + 1], c = n[i + 2]; Y[j] = r[0] * a + r[3] * b + r[6] * c; Y[j + 1] = r[1] * a + r[4] * b + r[7] * c; Y[j + 2] = r[2] * a + r[5] * b + r[8] * c; }
    for (const q of [P, N]) { q.addUpdateRange(o, p.length); q.needsUpdate = true; }
  }
  function show() { // new lists of triangles, from the parts that are at rest
    stale = false; for (const q of parts.values()) for (const g of q.groups) { g.visible = q.live; g.userData.welded = !q.live; } const still = items.filter((it) => !it.part.live);
    for (const [key, m] of Object.entries(meshes)) {
      const own = still.filter((it) => it.key === key), extra = key === 'solid' ? still.filter((it) => it.key !== key && it.cast < Infinity) : [], runs = [];
      for (const it of own) runs.push([it, 0, Math.min(it.cast, it.mesh.geometry.index.count)]); let n = 0; for (const r of runs) n += r[2] - r[1]; const cast = n;
      for (const it of own) { const c = it.mesh.geometry.index.count; if (it.cast < c) { runs.push([it, it.cast, c]); n += c - it.cast; } } const main = n; for (const it of extra) { const c = it.mesh.geometry.index.count; runs.push([it, it.cast, c]); n += c - it.cast; }
      const g = m.geometry; if (!g.index) g.setIndex(new THREE.BufferAttribute(new Uint32Array(items.reduce((c, it) => c + (it.key === key || (key === 'solid' && it.cast < Infinity) ? it.mesh.geometry.index.count : 0), 0)), 1)); // room for everything, filled again in place: the vertex buffers are shared, so none of these may be thrown away alone
      const ix = g.index.array; let i = 0; for (const [it, a, b] of runs) { const s = it.mesh.geometry.index.array; for (let j = a; j < b; j++) ix[i++] = s[j] + it.start; }
      g.index.clearUpdateRanges(); g.index.addUpdateRange(0, n); g.index.needsUpdate = true; g.setDrawRange(0, main); m.visible = n > 0; m.userData.main = main; if (key === 'solid') { m.userData.cast = [cast, n - cast]; m.castShadow = n > cast; }
    }
  }
  function live(part, on) { const q = parts.get(part); if (!q || q.live === on) return; q.live = on; stale = true; }
  function bake(part) { const q = parts.get(part); if (!q) return; place(q); live(part, false); }
  function touch(mesh, shape = false) { const it = byMesh.get(mesh); if (!it) return; if (shape) stale = true; else copy(it); }
  function step() { if (stale) show(); }
  function dispose() { me.group.removeFromParent(); for (const m of Object.values(meshes)) m.geometry.dispose(); meshes = {}; }
  return me;
}
