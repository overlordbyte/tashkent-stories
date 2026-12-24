// Draws all traffic with few draw calls: every model becomes one solid and one glass mesh, shared by all copies (instancing).
// Colours, lamps and roughness are baked into the points of the mesh. The light copies (lod2) load first; lod1 only when one comes near.
import { createPlates, plateOf } from './plates.js';

const SCOOTER = { wheelbase: 1.3, halfTrack: 0, wheel: { radius: 0.235 }, size: { length: 1.89, width: 0.73, height: 1.65 }, mass: 205, bodyCentre: -0.03 }, SCOOTER_PLATE = { rear: [0, 0.56, -0.90, 0.25] };
// The order is part of the messages between players (multiplayer/share.js): only add at the end.
export const TYPES = {
  // plain: the colour in the model's picture is taken out, so that it can have any paint. share: how common; core: always among the traffic, the others take turns (CAST in traffic.js); most: how many at once; company: number plate of a firm.
  // Size, wheels, weight, seat and places of the plates come from car/physics.js and car/catalog.js
  cobalt: { spec: 'COBALT', core: true, plates: { front: [0, 0.43, 2.2, 0], rear: [0, 0.475, -2.212, 0] }, share: 34, paints: ['#e9e9e6', '#e9e9e6', '#dfe0de', '#8f9396', '#3a3d40', '#14161a', '#7a1f1f', '#24415f'], seat: [0.33, 0.47, -0.12], credit: { title: 'Chevrolet Cobalt LTZ', author: 'uzb_rx7' } },
  nexia: { spec: 'NEXIA', core: true, plates: { front: [0, 0.42, 2.192, 0], rear: [0, 0.655, -2.334, 0] }, share: 38, paints: ['#e6e6e2', '#e6e6e2', '#c9ccce', '#9aa0a4', '#2d3033', '#5b1f22', '#27405a', '#6d7a5e'], seat: [0.34, 0.44, -0.12] },
  tico: { spec: 'TICO', plates: { front: [0, 0.38, 1.712, 0], rear: [0, 0.565, -1.505, 0.2] }, share: 16, plain: true, paints: ['#ffffff', '#ffffff', '#c8d4dc', '#d8c27a', '#a33a32', '#4d7a68'], seat: [0.3, 0.42, -0.1] },
  // couriers on scooters (courier/): `two` = two wheels, `most` = how many at once. In their files the rider is a node of his own.
  kuryer1: { data: SCOOTER, core: true, plates: SCOOTER_PLATE, share: 8, most: 2, two: true, brand: 1, paints: ['#ffffff', '#ffffff', '#d8dcdf', '#2b2f35'], seat: [0, 0.745, -0.3] },
  kuryer2: { data: SCOOTER, core: true, plates: SCOOTER_PLATE, share: 8, most: 2, two: true, brand: 2, paints: ['#ffffff', '#ffffff', '#d8dcdf', '#2b2f35'], seat: [0, 0.745, -0.3] },
  bus: { spec: 'BUS', core: true, company: true, plates: { front: [0, 0.62, 6.39, 0], rear: [0, 0.99, -6.975, 0] }, share: 7, paints: ['#ffffff'], bus: true, seat: [0.62, 1.25, 5.0] },
  // drawn for the game (car/catalog.js)
  navroz: { share: 22, paints: ['#ececea', '#ececea', '#c9ccce', '#8f9396', '#3a3d40', '#7a2024', '#2c4a68'] },
  sarbon: { share: 14, paints: ['#ececea', '#1a1c1f', '#1a1c1f', '#8f9396', '#3b4046', '#22344a'] },
  anor: { share: 11, paints: ['#ececea', '#b3261e', '#8f1f1c', '#c9ccce', '#2f4f74', '#3a3d40'] },
  nihol: { share: 9, paints: ['#ececea', '#8fb7a0', '#c8d4dc', '#d9b44a', '#a33a32', '#9aa0a4'] },
  chinor: { share: 8, paints: ['#e2ded0', '#e2ded0', '#6b7f6a', '#7b2a25', '#33506e', '#a8a294'] },
  karvon: { share: 7, paints: ['#ececea', '#3a3d40', '#8f9396', '#25364a', '#4a3f36'] },
  chimyon: { share: 11, paints: ['#ececea', '#ececea', '#b5622a', '#3f5d4a', '#8f9396', '#1a1c1f'] },
  zomin: { share: 11, paints: ['#ececea', '#1a1c1f', '#4c5358', '#2a4034', '#c9ccce'] },
  zumrad: { share: 6, paints: ['#1f7a5c', '#ececea', '#9fc3c9', '#c9ccce', '#2b2f33'] },
  dala: { share: 7, paints: ['#ececea', '#c2b48e', '#8f9396', '#3c4a3a', '#1a1c1f'] },
  jajji: { share: 20, paints: ['#f1f1ee', '#f1f1ee', '#f1f1ee', '#cfd3d5', '#a9b7c0'] },
  mehmon: { share: 7, paints: ['#ececea', '#ececea', '#c9ccce', '#d9c98a'] },
  yukchi: { share: 7, company: true, paints: ['#f1f1ee', '#f1f1ee', '#cfd3d5', '#c8a23a'] },
  bortli: { share: 5, big: true, most: 2, company: true, paints: ['#2f5d8c', '#ececea', '#b8452f', '#3f6b4a'] },
  shahar: { share: 6, bus: true, company: true, paints: ['#2f7fb5', '#3f9a63', '#ececea'] },
  registon: { share: 2, most: 1, paints: ['#101214', '#101214', '#ececea', '#4b4f55'] },
  qoplon: { share: 2.5, most: 1, paints: ['#101214', '#ececea', '#4a4f45', '#5a1d1f'] },
  arslon: { share: 1.6, most: 1, paints: ['#c4511d', '#d9a514', '#101214', '#1f3f73'] },
  burgut: { share: 1, most: 1, paints: ['#c01818', '#e0b010', '#e8e8e6', '#1f5f3f'] },
};
// Colours as on the streets of Tashkent: about two of three cars are white, then black, grey and silver; a coloured one now and then.
const STREET = [[64, ['#ececea', '#f1f1ee', '#e4e4e0']], [77, ['#121417', '#1a1c1f']], [87, ['#4c5358', '#3a3d40', '#6f757a']], [96, ['#c9ccce', '#a9adb0']]];
const bright = (c) => { const v = [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16)); return Math.max(...v) - Math.min(...v) > 24; };
/** A body colour for a new vehicle. Buses, scooters, lorries and sports cars keep to their own list. */
export function paintOf(type) {
  const T = TYPES[type], any = (a) => a[(Math.random() * a.length) | 0]; if (T.bus || T.two || T.big || T.share < 2) return any(T.paints);
  const r = Math.random() * 100, own = T.paints.filter(bright); return any((STREET.find(([to]) => r < to) || [0, own.length ? own : STREET[0][1]])[1]);
}
const KIND = { paint: 1, head: 2, lamps: 5, tailL: 3, tailR: 3, brake: 3, lampsR: 3, redlens: 3, orange: 4 }, GLASS = /^(glass|lens|redlens)$/, FAR = 36;

export function createFleet({ THREE, GLTFLoader, scene, carBase, specs, cars = {}, shadows = true, types = Object.keys(TYPES) }) {
  const loader = new GLTFLoader(), uni = { night: { value: 0 } }, models = {}, max = 72, M = new THREE.Matrix4(), W = new THREE.Matrix4(), Q = new THREE.Quaternion(), E = new THREE.Euler(0, 0, 0, 'YXZ'), P = new THREE.Vector3(), ONE = new THREE.Vector3(1, 1, 1), HALF = new THREE.Quaternion(0, 1, 0, 0);
  const plates = createPlates({ THREE, scene }), tags = new Set(), info = (t) => ({ ...cars[t], ...TYPES[t] }), breath = () => new Promise((r) => setTimeout(r));
  const frustum = new THREE.Frustum(), ball = new THREE.Sphere();

  // ---------- one material for bodies and one for glass
  const patch = (glass) => (s) => {
    s.uniforms.night = uni.night;
    s.vertexShader = s.vertexShader.replace('#include <common>', '#include <common>\nattribute vec3 aux; attribute vec3 iPaint; attribute vec4 iLamp; varying vec3 vAux; varying vec3 vPaint; varying vec4 vLamp; varying float vSide;')
      .replace('#include <begin_vertex>', '#include <begin_vertex>\nvAux = aux; vPaint = iPaint; vLamp = iLamp; vSide = position.x;');
    s.fragmentShader = s.fragmentShader.replace('#include <common>', '#include <common>\nvarying vec3 vAux; varying vec3 vPaint; varying vec4 vLamp; varying float vSide;')
      .replace('#include <color_fragment>', '#include <color_fragment>\nfloat kind = floor(vAux.x + .5); if (kind > .5 && kind < 1.5) diffuseColor.rgb *= vPaint;')
      .replace('#include <roughnessmap_fragment>', 'float roughnessFactor = vAux.y;').replace('#include <metalnessmap_fragment>', 'float metalnessFactor = vAux.z;')
      .replace('#include <emissivemap_fragment>', `float turn = vSide > .25 ? vLamp.z : vSide < -.25 ? vLamp.w : 0.; // x > 0 is the left side
        if (kind > 1.5) { if (kind > 1.5 && kind < 2.5) totalEmissiveRadiance += vec3(1., .93, .8) * vLamp.x * 2.6;
          if (kind > 2.5 && kind < 3.5) totalEmissiveRadiance += vec3(1., .004, .0) * (vLamp.x * .3 + vLamp.y * 1.15);
          totalEmissiveRadiance = mix(totalEmissiveRadiance, vec3(1.5, .42, .0), turn); }`);
  };
  const solid = new THREE.MeshStandardMaterial({ vertexColors: true, envMapIntensity: 1.1 }); solid.onBeforeCompile = patch(); solid.customProgramCacheKey = () => 'fleet';
  const glass = new THREE.MeshStandardMaterial({ vertexColors: true, transparent: true, depthWrite: false, envMapIntensity: 1.6 }); glass.onBeforeCompile = patch(); glass.customProgramCacheKey = () => 'fleetglass';

  // ---------- baking
  const pics = new Map();
  function sampler(map) { // colour of a texture at a point, linear
    if (!map?.image) return null; let d = pics.get(map); if (!d) { const im = map.image, w = Math.min(256, im.width), h = Math.min(256, im.height), c = document.createElement('canvas'); c.width = w; c.height = h; const g = c.getContext('2d', { willReadFrequently: true }); g.drawImage(im, 0, 0, w, h); pics.set(map, (d = { w, h, p: g.getImageData(0, 0, w, h).data })); }
    const f = (v) => v - Math.floor(v), lin = (v) => { v /= 255; return v < 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }; return (u, v) => { const x = Math.min(d.w - 1, (f(u) * d.w) | 0), y = Math.min(d.h - 1, (f(map.flipY ? 1 - v : v) * d.h) | 0), i = (y * d.w + x) * 4; return [lin(d.p[i]), lin(d.p[i + 1]), lin(d.p[i + 2])]; };
  }
  async function pack(list, far, out = null, plain = false) { // meshes -> {solid, glass} geometry in car space; with pauses, so that no picture has to wait
    const make = () => ({ p: [], n: [], c: [], a: [], i: [] }); out ||= { solid: make(), glass: make() }; const v = new THREE.Vector3(), N = new THREE.Matrix3(); let t0 = performance.now();
    for (const o of list) { if (performance.now() - t0 > 3) { await breath(); t0 = performance.now(); }
      const g = o.geometry, m = o.material, name = m.name, isGlass = GLASS.test(name) && !far, b = isGlass ? out.glass : out.solid; if (far && name === 'lens') continue;
      const pos = g.attributes.position, nor = g.attributes.normal, uv = g.attributes.uv, tex = uv && sampler(m.map), kind = KIND[name] || 0, met = m.metalness ?? 0, col = [m.color.r, m.color.g, m.color.b], white = kind === 1 && !tex, base = b.p.length / 3, ix = g.index.array; N.getNormalMatrix(o.matrixWorld);
      const put = (i, tint) => { v.fromBufferAttribute(pos, i).applyMatrix4(o.matrixWorld); b.p.push(v.x, v.y, v.z); const z = v.z; v.fromBufferAttribute(nor, i).applyMatrix3(N).normalize(); b.n.push(v.x, v.y, v.z); const c = tint || (white ? [1, 1, 1] : col); b.c.push(c[0], c[1], c[2], isGlass ? m.opacity : 1); b.a.push(kind === 5 ? (z < 0 ? 3 : 2) : kind, name === 'paint' ? Math.min(m.roughness, 0.36) : m.roughness, name === 'paint' ? 0.2 : name === 'chrome' ? 0.9 : Math.min(met, 0.9)); };
      if (tex) { const from = b.c.length; // one colour per triangle, so that small painted details keep clean edges
        for (let k = 0; k < ix.length; k += 3) { const q = [ix[k], ix[k + 1], ix[k + 2]], w = q.map((i) => [uv.getX(i), uv.getY(i)]), mix = [0, 0, 0]; for (const [r, s, t] of [[.34, .33, .33], [.7, .15, .15], [.15, .7, .15], [.15, .15, .7]]) tex(w[0][0] * r + w[1][0] * s + w[2][0] * t, w[0][1] * r + w[1][1] * s + w[2][1] * t).forEach((e, j) => (mix[j] += e / 4 * col[j])); const at = b.p.length / 3; q.forEach((i) => put(i, mix)); b.i.push(at, at + 1, at + 2); }
        if (plain && kind === 1) { const c = b.c, luma = (i) => 0.21 * c[i] + 0.72 * c[i + 1] + 0.07 * c[i + 2], all = []; for (let i = from; i < c.length; i += 4) all.push(luma(i)); const top = all.sort((x, y) => x - y)[(all.length * 0.6) | 0] || 1; for (let i = from; i < c.length; i += 4) c[i] = c[i + 1] = c[i + 2] = Math.min(1, Math.max(0.55, luma(i) / top)); }
      } else { for (let i = 0; i < pos.count; i++) put(i); for (const i of ix) b.i.push(base + i); }
    }
    return out;
  }
  function person(b, [x, y, z], bus) { // a plain driver behind the glass
    const first = b.p.length / 3;
    const add = (g, c) => { const at = b.p.length / 3, q = g.attributes; for (let i = 0; i < q.position.count; i++) { b.p.push(q.position.getX(i), q.position.getY(i), q.position.getZ(i)); b.n.push(q.normal.getX(i), q.normal.getY(i), q.normal.getZ(i)); b.c.push(...c, 1); b.a.push(0, 0.9, 0); } for (const i of g.index.array) b.i.push(at + i); g.dispose(); };
    add(new THREE.SphereGeometry(0.105, 8, 6).scale(1, 1.2, 1).translate(x, y + 0.66, z - 0.06), [0.42, 0.25, 0.17]); add(new THREE.SphereGeometry(0.112, 8, 5, 0, 6.3, 0, 1.5).scale(1, 1.15, 1.05).translate(x, y + 0.68, z - 0.08), [0.02, 0.016, 0.014]);
    add(new THREE.CylinderGeometry(0.13, 0.17, 0.5, 8).scale(1.25, 1, 0.8).translate(x, y + 0.28, z - 0.1), bus ? [0.05, 0.09, 0.2] : [0.1, 0.12, 0.15]); for (const s of [-1, 1]) add(new THREE.CylinderGeometry(0.045, 0.04, 0.46, 5).rotateX(1.25).translate(x + s * 0.19, y + 0.36, z + 0.14), bus ? [0.05, 0.09, 0.2] : [0.1, 0.12, 0.15]);
    b.figure = [first, b.p.length / 3];
  }
  function geometry(b) {
    if (!b.i.length) return null; const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(b.p, 3)); g.setAttribute('normal', new THREE.BufferAttribute(new Int8Array(b.n.map((v) => Math.round(v * 127))), 3, true));
    g.setAttribute('color', new THREE.BufferAttribute(new Uint16Array(b.c.map((v) => Math.min(65535, Math.max(0, v * 65535)))), 4, true)); g.setAttribute('aux', new THREE.Float32BufferAttribute(b.a, 3)); g.setIndex(b.i); if (b.figure) g.userData = { figure: b.figure }; return g;
  }
  function batch(geo, mat, n, shadow) {
    if (!geo) return null; const g = geo; g.setAttribute('iPaint', new THREE.InstancedBufferAttribute(new Float32Array(n * 3), 3)); g.setAttribute('iLamp', new THREE.InstancedBufferAttribute(new Float32Array(n * 4), 4));
    const m = new THREE.InstancedMesh(g, mat, n); m.instanceMatrix.setUsage(THREE.DynamicDrawUsage); g.attributes.iPaint.setUsage(THREE.DynamicDrawUsage); g.attributes.iLamp.setUsage(THREE.DynamicDrawUsage); m.count = 0; m.frustumCulled = false; m.castShadow = shadow && shadows && mat === solid; m.receiveShadow = mat === solid; if (mat === glass) m.renderOrder = 3; scene.add(m); return m;
  }
  let chain = Promise.resolve(), gone = false; const middle = (list) => { const b = new THREE.Box3(); list.forEach((o) => b.union(new THREE.Box3().setFromObject(o))); return b.getCenter(new THREE.Vector3()); };
  const load = (name, lod) => (chain = chain.then(() => loader.loadAsync(`${carBase}${name}.lod${lod}.glb`)).then(async (f) => {
    const T = info(name), root = f.scene, parts = { body: [], rider: [], wheel: [], wheelR: [] }, far = lod === 2; root.updateMatrixWorld(true);
    root.traverse((o) => { if (!o.isMesh) return; let q = o, k = 'body'; while (q) { if (q.name === 'wheel' || q.name === 'wheelR' || q.name === 'rider') k = q.name; q = q.parent; } parts[k].push(o); });
    const still = far && !T.two; // far away the wheels are part of the body: one draw call for each kind of vehicle
    if (still) for (const [i, k] of ['wheel', 'wheel', 'wheelR', 'wheelR'].entries()) { const s = models[name].spec, left = i % 2 === 0, from = parts[k].length ? parts[k] : parts.wheel, c = middle(from), t = i < 2 ? s.halfTrack : s.halfTrackRear || s.halfTrack, at = new THREE.Matrix4().makeRotationY(left ? Math.PI : 0).setPosition(left ? t : -t, s.wheel.radius, (i < 2 ? 1 : -1) * s.wheelbase / 2).multiply(new THREE.Matrix4().makeTranslation(-c.x, -c.y, -c.z)); for (const o of from) parts.body.push({ geometry: o.geometry, material: o.material, matrixWorld: at.clone().multiply(o.matrixWorld) }); }
    const hub = async (list) => { if (!list.length) return null; const c = middle(list); list.forEach((o) => { o.matrixWorld = new THREE.Matrix4().makeTranslation(-c.x, -c.y, -c.z).multiply(o.matrixWorld); }); return (await pack(list, true)).solid; };
    const body = await pack(parts.body, far, null, T.plain); if (parts.rider.length) { const from = body.solid.p.length / 3; await pack(parts.rider, far, body); body.solid.figure = [from, body.solid.p.length / 3]; } else if (!far) person(body.solid, T.seat, T.bus);
    const w = still ? null : geometry(await hub(parts.wheel)), wr = !still && parts.wheelR.length ? geometry(await hub(parts.wheelR)) : null; if (gone) return; const n = far ? max : 28; await breath();
    models[name].lod[lod] = { solid: batch(geometry(body.solid), solid, n, true), glass: batch(geometry(body.glass), glass, n), wheel: batch(w, solid, n * 4, !far), wheelR: batch(wr, solid, n * 2, !far) };
    root.traverse((o) => { if (o.isMesh) { o.geometry.dispose(); for (const t of Object.values(o.material)) if (t?.isTexture) { pics.delete(t); t.dispose(); t.image?.close?.(); } o.material.dispose(); } });
  }).catch((e) => { console.warn('traffic model', name, lod, e); models[name].failed = true; }));
  for (const t of types) { const T = info(t); models[t] = { lod: {}, spec: T.data || specs[T.spec] || T.spec, two: !!T.two, plates: T.plates, asked: false, wanted: false }; if (!models[t].spec?.wheelbase || !T.seat) models[t].failed = true; }
  /** Loads the light copy of a type; safe to call often. */
  function want(t) { const X = models[t]; if (!X || X.wanted || X.failed) return; X.wanted = true; load(t, 2); if (X.two) { X.asked = true; load(t, 1); } }
  for (const t of types) if (TYPES[t].core) want(t);

  // soft shadow under each car and light on the road in front at night
  const spot = (stops, add) => { const c = document.createElement('canvas'); c.width = c.height = 64; const g = c.getContext('2d'), r = g.createRadialGradient(32, 32, 0, 32, 32, 32); stops.forEach(([a, b]) => r.addColorStop(a, b)); g.fillStyle = r; g.fillRect(0, 0, 64, 64); return new THREE.MeshBasicMaterial({ map: new THREE.CanvasTexture(c), transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -4, polygonOffsetUnits: -4, ...(add ? { blending: THREE.AdditiveBlending, color: '#ffdf9e', fog: false } : { color: '#000' }) }); };
  const plane = () => new THREE.PlaneGeometry(1, 1).rotateX(-Math.PI / 2), layer = (mat, order) => { const m = new THREE.InstancedMesh(plane(), mat, max); m.count = 0; m.frustumCulled = false; m.renderOrder = order; scene.add(m); return m; };
  const under = layer(spot([[0, 'rgba(255,255,255,.62)'], [0.55, 'rgba(255,255,255,.42)'], [1, 'rgba(255,255,255,0)']]), 1), beams = layer(spot([[0, '#777'], [0.4, '#333'], [1, '#000']], true), 2);
  const S = new THREE.Vector3();

  // ---------- dents: a damaged car gets its own copy of the body
  function copy(v) { const L = models[v.type].lod[1]; if (!L?.solid) return false; if (!v.own) { const own = (m, mat) => { if (!m) return null; const g = m.geometry.clone(); return batch(g, mat, 1, true); }; v.own = { solid: own(L.solid, solid), glass: own(L.glass, glass) }; v.own.rest = v.own.solid.geometry.attributes.position.array.slice(); } return true; }
  // the driver has got out (v.empty): his figure is folded away in this car's own copy, and unfolded when he is back
  function vacate(v) { if (!copy(v)) return; v.hid = !!(v.empty || v.man); const g = v.own.solid.geometry, f = g.userData.figure, a = g.attributes.position.array; if (!f) return; const s = info(v.type).seat; for (let i = f[0]; i < f[1]; i++) { a[i * 3] = v.hid ? s[0] : v.own.rest[i * 3]; a[i * 3 + 1] = v.hid ? s[1] - 0.12 : v.own.rest[i * 3 + 1]; a[i * 3 + 2] = v.hid ? s[2] : v.own.rest[i * 3 + 2]; } g.attributes.position.needsUpdate = true; }
  function dent(v, p, d, sev) {
    if (!copy(v)) return;
    const depth = 0.05 + 0.34 * Math.min(1, sev), r = 0.5 + 0.8 * Math.min(1, sev), seed = Math.random() * 9;
    for (const k in models[v.type].plates) { const a = models[v.type].plates[k], b = ((v.bent ||= {})[k] ||= [0, 0, 0]), q = 1 - ((a[0] - p[0]) ** 2 + ((a[1] - p[1]) * 0.7) ** 2 + (a[2] - p[2]) ** 2) / (r * r); if (q <= 0 || Math.hypot(b[0], b[2]) > 0.45) continue; const w = q * q * (3 - 2 * q) * depth * 0.8; b[0] += d[0] * w; b[1] -= w * 0.12; b[2] += d[2] * w; } // the plate goes with the metal
    for (const k of ['solid', 'glass']) { const g = v.own[k]?.geometry; if (!g) continue; const a = g.attributes.position.array; for (let i = 0; i < a.length; i += 3) { const x = a[i] - p[0], y = (a[i + 1] - p[1]) * 0.7, z = a[i + 2] - p[2], q = 1 - (x * x + y * y + z * z) / (r * r); if (q <= 0) continue; const w = q * q * (3 - 2 * q) * depth * (0.85 + 0.3 * Math.sin(a[i] * 9 + seed) * Math.sin(a[i + 1] * 11 + a[i + 2] * 7)); const rest = v.own.rest; if (k === 'solid' && Math.hypot(a[i] - rest[i], a[i + 2] - rest[i + 2]) > 0.45) continue; a[i] += d[0] * w; a[i + 1] -= w * 0.12; a[i + 2] += d[2] * w; } g.attributes.position.needsUpdate = true; g.computeVertexNormals(); }
  }
  const free = (v) => { if (!v.own) return; for (const k of ['solid', 'glass']) if (v.own[k]) { scene.remove(v.own[k]); v.own[k].geometry.dispose(); v.own[k].dispose(); } v.own = null; };

  const stat = { drawn: 0, near: 0 };
  function draw(vehicles, camera, night) {
    uni.night.value = night; camera.updateMatrixWorld(); frustum.setFromProjectionMatrix(M.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse)); const eye = camera.getWorldPosition(new THREE.Vector3());
    for (const t of types) for (const l of [1, 2]) { const L = models[t].lod[l]; if (L) for (const k of ['solid', 'glass', 'wheel', 'wheelR']) if (L[k]) L[k].count = 0; } under.count = beams.count = 0; plates.clear(); stat.drawn = stat.near = 0;
    const set = (m, mat, v) => { const i = m.count; if (i >= m.instanceMatrix.count) return; m.setMatrixAt(i, mat); m.geometry.attributes.iPaint.setXYZ(i, v.paint.r, v.paint.g, v.paint.b); m.geometry.attributes.iLamp.setXYZW(i, v.lamp[0], v.lamp[1], v.lamp[2], v.lamp[3]); m.count = i + 1; };
    for (const v of vehicles) {
      const o = v.object, len = v.size.length, d = o.position.distanceTo(eye); ball.center.copy(o.position); ball.radius = len * 0.6 + 1; v.seen = frustum.intersectsSphere(ball) && d < 420; v.eyeDist = d; if (v.own) for (const k of ['solid', 'glass']) if (v.own[k]) v.own[k].count = 0; if (!v.seen && d > 40) continue;
      const X = models[v.type], near = d < FAR * (len > 7 ? 1.5 : 1) * (v.fine ? 1.1 : 1); if (near && !X.asked) { X.asked = true; load(v.type, 1); } if ((near || X.two) && !!(v.empty || v.man) !== !!v.hid) vacate(v); const L = (near && X.lod[1]) || X.lod[2]; if (!L) continue; v.fine = near; stat.drawn++; if (near) stat.near++;
      o.updateMatrixWorld(); if (v.own) { for (const k of ['solid', 'glass']) if (v.own[k]) { set(v.own[k], o.matrixWorld, v); up(v.own[k]); } } else { set(L.solid, o.matrixWorld, v); if (L.glass) set(L.glass, o.matrixWorld, v); }
      if (d < plates.near && v.seen && v.gid) plates.both((v.plate ||= plateOf(v.gid, TYPES[v.type].company)), o.matrixWorld, X.plates, eye, X.two, v.bent);
      const s = X.spec, r = s.wheel.radius, R = v.own ? X.lod[1] : L; if (R.wheel) for (let i = 0; i < 4; i += X.two ? 2 : 1) { const f = i < 2, left = i % 2 === 0, t = f ? s.halfTrack : s.halfTrackRear || s.halfTrack; E.set((left ? -1 : 1) * v.roll, (f ? v.wheelTurn : 0) + (left ? Math.PI : 0), 0); W.compose(P.set(left ? t : -t, r + v.drop[i], (f ? 1 : -1) * s.wheelbase / 2), Q.setFromEuler(E), ONE).premultiply(X.two ? o.matrixWorld : v.chassis); set(!f && R.wheelR ? R.wheelR : R.wheel, W, v); }
      if (under.count < max) { under.setMatrixAt(under.count++, W.compose(P.set(0, 0.03, s.bodyCentre || 0), Q.identity(), S.set(v.size.width * 1.45, 1, len * 1.16)).premultiply(v.chassis)); if (night > 0.2 && v.lamp[0]) beams.setMatrixAt(beams.count++, W.compose(P.set(0, 0.05, len / 2 + 7.5), Q, S.set(6.5, 1, 17)).premultiply(v.chassis)); }
    }
    for (const c of tags) if (c.object.visible && c.object.position.distanceTo(eye) < plates.near) plates.both(c.plate, c.object.matrixWorld, models[c.streetType]?.plates, eye, false); plates.done();
    beams.material.opacity = night * 0.55; const all = [under, beams]; for (const t of types) for (const l of [1, 2]) { const L = models[t].lod[l]; if (L) for (const k of ['solid', 'glass', 'wheel', 'wheelR']) if (L[k]) all.push(L[k]); } for (const m of all) { m.visible = m.count > 0; if (m.visible) up(m); }
  }
  const up = (m) => { m.instanceMatrix.needsUpdate = true; const a = m.geometry.attributes; if (a.iPaint) a.iPaint.needsUpdate = a.iLamp.needsUpdate = true; };
  function dispose() { gone = true; tags.clear(); plates.dispose(); for (const t of types) for (const L of Object.values(models[t].lod)) for (const m of Object.values(L)) if (m) { scene.remove(m); m.geometry.dispose(); m.dispose(); } for (const m of [under, beams]) { scene.remove(m); m.geometry.dispose(); m.material.map.dispose(); m.material.dispose(); m.dispose(); } solid.dispose(); glass.dispose(); }
  return { draw, dent, free, dispose, stat, frustum, want, failed: (t) => !!models[t]?.failed, ready: (t) => !!models[t].lod[2], types, tags, plates, spec: (t) => models[t].spec, sees: (x, y, z, r) => { ball.center.set(x, y, z); ball.radius = r; return frustum.intersectsSphere(ball); } };
}
