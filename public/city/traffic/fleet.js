// Draws all traffic with few draw calls: every model becomes one solid and one glass mesh, shared by all copies (instancing).
// Colours, lamps and roughness are baked into the points of the mesh. The light copies (lod2) load first; lod1 only when one comes near.
const SCOOTER = { wheelbase: 1.3, halfTrack: 0, wheel: { radius: 0.235 }, size: { length: 1.89, width: 0.73, height: 1.65 }, mass: 205, bodyCentre: -0.03 };
export const TYPES = {
  // share: how common; paints: body colours. Size, wheels and weight come from car/physics.js
  cobalt: { spec: 'COBALT', share: 34, paints: ['#e9e9e6', '#e9e9e6', '#dfe0de', '#8f9396', '#3a3d40', '#14161a', '#7a1f1f', '#24415f'], seat: [0.33, 0.47, -0.12], credit: { title: 'Chevrolet Cobalt LTZ', author: 'uzb_rx7' } },
  nexia: { spec: 'NEXIA', share: 38, paints: ['#e6e6e2', '#e6e6e2', '#c9ccce', '#9aa0a4', '#2d3033', '#5b1f22', '#27405a', '#6d7a5e'], seat: [0.34, 0.44, -0.12] },
  tico: { spec: 'TICO', share: 16, paints: ['#ffffff', '#ffffff', '#c8d4dc', '#d8c27a', '#a33a32', '#4d7a68'], seat: [0.3, 0.42, -0.1] },
  // couriers on scooters (courier/): `two` = two wheels, `most` = how many at once. In their files the rider is a node of his own.
  kuryer1: { data: SCOOTER, share: 8, most: 2, two: true, brand: 1, paints: ['#ffffff', '#ffffff', '#d8dcdf', '#2b2f35'], seat: [0, 0.745, -0.3] },
  kuryer2: { data: SCOOTER, share: 8, most: 2, two: true, brand: 2, paints: ['#ffffff', '#ffffff', '#d8dcdf', '#2b2f35'], seat: [0, 0.745, -0.3] },
  bus: { spec: 'BUS', share: 7, paints: ['#ffffff'], bus: true, seat: [0.62, 1.25, 5.0] },
};
const KIND = { paint: 1, head: 2, lamps: 5, tailL: 3, tailR: 3, brake: 3, lampsR: 3, redlens: 3, orange: 4 }, GLASS = /^(glass|lens|redlens)$/, FAR = 36;

export function createFleet({ THREE, GLTFLoader, scene, carBase, specs, shadows = true, types = Object.keys(TYPES) }) {
  const loader = new GLTFLoader(), uni = { night: { value: 0 } }, models = {}, max = 72, M = new THREE.Matrix4(), W = new THREE.Matrix4(), Q = new THREE.Quaternion(), E = new THREE.Euler(0, 0, 0, 'YXZ'), P = new THREE.Vector3(), ONE = new THREE.Vector3(1, 1, 1), HALF = new THREE.Quaternion(0, 1, 0, 0);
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
  function pack(list, far, out = null) { // meshes -> {solid, glass} geometry in car space
    const make = () => ({ p: [], n: [], c: [], a: [], i: [] }); out ||= { solid: make(), glass: make() }; const v = new THREE.Vector3(), N = new THREE.Matrix3();
    for (const o of list) {
      const g = o.geometry, m = o.material, name = m.name, isGlass = GLASS.test(name) && !far, b = isGlass ? out.glass : out.solid; if (far && name === 'lens') continue;
      const pos = g.attributes.position, nor = g.attributes.normal, uv = g.attributes.uv, tex = uv && sampler(m.map), kind = KIND[name] || 0, met = m.metalness ?? 0, col = [m.color.r, m.color.g, m.color.b], white = kind === 1 && !tex, base = b.p.length / 3, ix = g.index.array; N.getNormalMatrix(o.matrixWorld);
      const put = (i, tint) => { v.fromBufferAttribute(pos, i).applyMatrix4(o.matrixWorld); b.p.push(v.x, v.y, v.z); const z = v.z; v.fromBufferAttribute(nor, i).applyMatrix3(N).normalize(); b.n.push(v.x, v.y, v.z); const c = tint || (white ? [1, 1, 1] : col); b.c.push(c[0], c[1], c[2], isGlass ? m.opacity : 1); b.a.push(kind === 5 ? (z < 0 ? 3 : 2) : kind, name === 'paint' ? Math.min(m.roughness, 0.36) : m.roughness, name === 'paint' ? 0.2 : name === 'chrome' ? 0.9 : Math.min(met, 0.9)); };
      if (tex) { // one colour per triangle, so that small painted details keep clean edges
        for (let k = 0; k < ix.length; k += 3) { const q = [ix[k], ix[k + 1], ix[k + 2]], w = q.map((i) => [uv.getX(i), uv.getY(i)]), mix = [0, 0, 0]; for (const [r, s, t] of [[.34, .33, .33], [.7, .15, .15], [.15, .7, .15], [.15, .15, .7]]) tex(w[0][0] * r + w[1][0] * s + w[2][0] * t, w[0][1] * r + w[1][1] * s + w[2][1] * t).forEach((e, j) => (mix[j] += e / 4 * col[j])); const at = b.p.length / 3; q.forEach((i) => put(i, mix)); b.i.push(at, at + 1, at + 2); }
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
  let chain = Promise.resolve();
  const load = (name, lod) => (chain = chain.then(() => loader.loadAsync(`${carBase}${name}.lod${lod}.glb`)).then((f) => {
    const root = f.scene, parts = { body: [], rider: [], wheel: [], wheelR: [] }, far = lod === 2; root.updateMatrixWorld(true);
    root.traverse((o) => { if (!o.isMesh) return; let q = o, k = 'body'; while (q) { if (q.name === 'wheel' || q.name === 'wheelR' || q.name === 'rider') k = q.name; q = q.parent; } parts[k].push(o); });
    const hub = (list) => { if (!list.length) return null; const b = new THREE.Box3(); list.forEach((o) => b.union(new THREE.Box3().setFromObject(o))); const c = b.getCenter(new THREE.Vector3()); list.forEach((o) => { o.matrixWorld = new THREE.Matrix4().makeTranslation(-c.x, -c.y, -c.z).multiply(o.matrixWorld); }); return pack(list, true).solid; };
    const body = pack(parts.body, far); if (parts.rider.length) { const from = body.solid.p.length / 3; pack(parts.rider, far, body); body.solid.figure = [from, body.solid.p.length / 3]; } else if (!far) person(body.solid, TYPES[name].seat, TYPES[name].bus);
    const w = geometry(hub(parts.wheel)), wr = parts.wheelR.length ? geometry(hub(parts.wheelR)) : null, n = far ? max : 28;
    models[name].lod[lod] = { solid: batch(geometry(body.solid), solid, n, true), glass: batch(geometry(body.glass), glass, n), wheel: batch(w, solid, n * 4, !far), wheelR: batch(wr, solid, n * 2, !far) };
    root.traverse((o) => { if (o.isMesh) { o.geometry.dispose(); for (const t of Object.values(o.material)) if (t?.isTexture) { pics.delete(t); t.dispose(); t.image?.close?.(); } o.material.dispose(); } });
  }).catch((e) => { console.warn('traffic model', name, lod, e); models[name].failed = true; }));
  for (const t of types) { models[t] = { lod: {}, spec: TYPES[t].data || specs[TYPES[t].spec], two: !!TYPES[t].two, asked: !!TYPES[t].two }; load(t, 2); if (TYPES[t].two) load(t, 1); }

  // soft shadow under each car and light on the road in front at night
  const spot = (stops, add) => { const c = document.createElement('canvas'); c.width = c.height = 64; const g = c.getContext('2d'), r = g.createRadialGradient(32, 32, 0, 32, 32, 32); stops.forEach(([a, b]) => r.addColorStop(a, b)); g.fillStyle = r; g.fillRect(0, 0, 64, 64); return new THREE.MeshBasicMaterial({ map: new THREE.CanvasTexture(c), transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -4, polygonOffsetUnits: -4, ...(add ? { blending: THREE.AdditiveBlending, color: '#ffdf9e', fog: false } : { color: '#000' }) }); };
  const plane = () => new THREE.PlaneGeometry(1, 1).rotateX(-Math.PI / 2), layer = (mat, order) => { const m = new THREE.InstancedMesh(plane(), mat, max); m.count = 0; m.frustumCulled = false; m.renderOrder = order; scene.add(m); return m; };
  const under = layer(spot([[0, 'rgba(255,255,255,.62)'], [0.55, 'rgba(255,255,255,.42)'], [1, 'rgba(255,255,255,0)']]), 1), beams = layer(spot([[0, '#777'], [0.4, '#333'], [1, '#000']], true), 2);
  const S = new THREE.Vector3();

  // ---------- dents: a damaged car gets its own copy of the body
  function copy(v) { const L = models[v.type].lod[1]; if (!L?.solid) return false; if (!v.own) { const own = (m, mat) => { if (!m) return null; const g = m.geometry.clone(); return batch(g, mat, 1, true); }; v.own = { solid: own(L.solid, solid), glass: own(L.glass, glass) }; v.own.rest = v.own.solid.geometry.attributes.position.array.slice(); } return true; }
  // the driver has got out (v.empty): his figure is folded away in this car's own copy, and unfolded when he is back
  function vacate(v) { if (!copy(v)) return; v.hid = !!(v.empty || v.man); const g = v.own.solid.geometry, f = g.userData.figure, a = g.attributes.position.array; if (!f) return; const s = TYPES[v.type].seat; for (let i = f[0]; i < f[1]; i++) { a[i * 3] = v.hid ? s[0] : v.own.rest[i * 3]; a[i * 3 + 1] = v.hid ? s[1] - 0.12 : v.own.rest[i * 3 + 1]; a[i * 3 + 2] = v.hid ? s[2] : v.own.rest[i * 3 + 2]; } g.attributes.position.needsUpdate = true; }
  function dent(v, p, d, sev) {
    if (!copy(v)) return;
    const depth = 0.05 + 0.34 * Math.min(1, sev), r = 0.5 + 0.8 * Math.min(1, sev), seed = Math.random() * 9;
    for (const k of ['solid', 'glass']) { const g = v.own[k]?.geometry; if (!g) continue; const a = g.attributes.position.array; for (let i = 0; i < a.length; i += 3) { const x = a[i] - p[0], y = (a[i + 1] - p[1]) * 0.7, z = a[i + 2] - p[2], q = 1 - (x * x + y * y + z * z) / (r * r); if (q <= 0) continue; const w = q * q * (3 - 2 * q) * depth * (0.85 + 0.3 * Math.sin(a[i] * 9 + seed) * Math.sin(a[i + 1] * 11 + a[i + 2] * 7)); const rest = v.own.rest; if (k === 'solid' && Math.hypot(a[i] - rest[i], a[i + 2] - rest[i + 2]) > 0.45) continue; a[i] += d[0] * w; a[i + 1] -= w * 0.12; a[i + 2] += d[2] * w; } g.attributes.position.needsUpdate = true; g.computeVertexNormals(); }
  }
  const free = (v) => { if (!v.own) return; for (const k of ['solid', 'glass']) if (v.own[k]) { scene.remove(v.own[k]); v.own[k].geometry.dispose(); v.own[k].dispose(); } v.own = null; };

  const stat = { drawn: 0, near: 0 };
  function draw(vehicles, camera, night) {
    uni.night.value = night; camera.updateMatrixWorld(); frustum.setFromProjectionMatrix(M.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse)); const eye = camera.getWorldPosition(new THREE.Vector3());
    for (const t of types) for (const l of [1, 2]) { const L = models[t].lod[l]; if (L) for (const k of ['solid', 'glass', 'wheel', 'wheelR']) if (L[k]) L[k].count = 0; } under.count = beams.count = 0; stat.drawn = stat.near = 0;
    const set = (m, mat, v) => { const i = m.count; if (i >= m.instanceMatrix.count) return; m.setMatrixAt(i, mat); m.geometry.attributes.iPaint.setXYZ(i, v.paint.r, v.paint.g, v.paint.b); m.geometry.attributes.iLamp.setXYZW(i, v.lamp[0], v.lamp[1], v.lamp[2], v.lamp[3]); m.count = i + 1; };
    for (const v of vehicles) {
      const o = v.object, len = v.size.length, d = o.position.distanceTo(eye); ball.center.copy(o.position); ball.radius = len * 0.6 + 1; v.seen = frustum.intersectsSphere(ball) && d < 420; v.eyeDist = d; if (v.own) for (const k of ['solid', 'glass']) if (v.own[k]) v.own[k].count = 0; if (!v.seen && d > 40) continue;
      const X = models[v.type], near = d < FAR * (v.bus ? 1.5 : 1) * (v.fine ? 1.1 : 1); if (near && !X.asked) { X.asked = true; load(v.type, 1); } if ((near || X.two) && !!(v.empty || v.man) !== !!v.hid) vacate(v); const L = (near && X.lod[1]) || X.lod[2]; if (!L) continue; v.fine = near; stat.drawn++; if (near) stat.near++;
      o.updateMatrixWorld(); if (v.own) { for (const k of ['solid', 'glass']) if (v.own[k]) { set(v.own[k], o.matrixWorld, v); up(v.own[k]); } } else { set(L.solid, o.matrixWorld, v); if (L.glass) set(L.glass, o.matrixWorld, v); }
      const s = X.spec, r = s.wheel.radius; for (let i = 0; i < 4; i += X.two ? 2 : 1) { const f = i < 2, left = i % 2 === 0, t = f ? s.halfTrack : s.halfTrackRear || s.halfTrack; E.set((left ? -1 : 1) * v.roll, (f ? v.wheelTurn : 0) + (left ? Math.PI : 0), 0); W.compose(P.set(left ? t : -t, r + v.drop[i], (f ? 1 : -1) * s.wheelbase / 2), Q.setFromEuler(E), ONE).premultiply(X.two ? o.matrixWorld : v.chassis); set(!f && L.wheelR ? L.wheelR : L.wheel, W, v); }
      if (under.count < max) { under.setMatrixAt(under.count++, W.compose(P.set(0, 0.03, s.bodyCentre || 0), Q.identity(), S.set(v.size.width * 1.45, 1, len * 1.16)).premultiply(v.chassis)); if (night > 0.2 && v.lamp[0]) beams.setMatrixAt(beams.count++, W.compose(P.set(0, 0.05, len / 2 + 7.5), Q, S.set(6.5, 1, 17)).premultiply(v.chassis)); }
    }
    beams.material.opacity = night * 0.55; const all = [under, beams]; for (const t of types) for (const l of [1, 2]) { const L = models[t].lod[l]; if (L) for (const k of ['solid', 'glass', 'wheel', 'wheelR']) if (L[k]) all.push(L[k]); } for (const m of all) { m.visible = m.count > 0; if (m.visible) up(m); }
  }
  const up = (m) => { m.instanceMatrix.needsUpdate = true; const a = m.geometry.attributes; if (a.iPaint) a.iPaint.needsUpdate = a.iLamp.needsUpdate = true; };
  function dispose() { for (const t of types) for (const L of Object.values(models[t].lod)) for (const m of Object.values(L)) if (m) { scene.remove(m); m.geometry.dispose(); m.dispose(); } for (const m of [under, beams]) { scene.remove(m); m.geometry.dispose(); m.material.map.dispose(); m.material.dispose(); m.dispose(); } solid.dispose(); glass.dispose(); }
  return { draw, dent, free, dispose, stat, frustum, ready: (t) => !!models[t].lod[2], types, spec: (t) => models[t].spec, sees: (x, y, z, r) => { ball.center.set(x, y, z); ball.radius = r; return frustum.intersectsSphere(ball); } };
}
