// Trees: leaf-card models close by, lighter ones further off, flat pictures of the same trees in the distance.
export const KINDS = ['chinar', 'qayragʻoch', 'terak', 'archa'];

/** Which kind of tree stands where, how tall and in what green: the same answer for the near models, the far pictures and the tile worker. */
export function createPlanting(THREE) {
  const M = new THREE.Matrix4(), Q = new THREE.Quaternion(), UP = new THREE.Vector3(0, 1, 0), T = new THREE.Vector3(), Sc = new THREE.Vector3(), C = new THREE.Color();
  const SHAPE = [
    { h: 13, r: 5.2, y: 8.2, ry: 4.9, trunk: 0.34, clear: 3.2, sheet: 0, card: 3.05, n: [80, 24] },
    { h: 8.5, r: 3.6, y: 5.4, ry: 3.2, trunk: 0.2, clear: 2.1, sheet: 1, card: 2.25, n: [72, 20] },
    { h: 15, r: 1.35, y: 8.6, ry: 6.8, trunk: 0.2, clear: 1.4, sheet: 1, card: 1.6, n: [48, 18] },
    { h: 8, r: 1.9, y: 4.2, ry: 4.0, trunk: 0.16, clear: 0.5, sheet: 2, card: 1.7, n: [56, 20] },
  ];
  const kind = (s) => { const f = ((s * 7919) % 97) / 97; return f < 0.34 ? 0 : f < 0.76 ? 1 : f < 0.9 ? 2 : 3; };
  const place = (x, z, s) => { const f = ((s * 104729) % 89) / 89, k = 0.72 + f * 0.55; return M.compose(T.set(x, 0, z), Q.setFromAxisAngle(UP, s * 1.7), Sc.set(k, k * (0.92 + ((s * 31) % 17) / 100), k)); };
  const thick = (s) => SHAPE[kind(s)].trunk * 1.15 * (0.72 + ((s * 104729) % 89) / 89 * 0.55); // radius of the trunk where a car meets it
  const tint = (s) => { const a = ((s * 613) % 101) / 101, b = ((s * 389) % 83) / 83; return C.setRGB(0.84 + a * 0.24, 0.9 + b * 0.14, 0.8 + a * 0.16); };
  // far trees of one block; pts: [x, z, seed]
  function block(pts) {
    const n = pts.length, matrix = new Float32Array(n * 16), color = new Float32Array(n * 3), kd = new Float32Array(n), grow = new THREE.Matrix4(); let x0 = 1e9, x1 = -1e9, z0 = 1e9, z1 = -1e9;
    pts.forEach((p, i) => { const k = (kd[i] = kind(p[2])), s = SHAPE[k], w = s.r * 1.45; place(...p).multiply(grow.makeScale(w, s.h * 1.08, w)).toArray(matrix, i * 16); tint(p[2]).toArray(color, i * 3); if (p[0] < x0) x0 = p[0]; if (p[0] > x1) x1 = p[0]; if (p[1] < z0) z0 = p[1]; if (p[1] > z1) z1 = p[1]; });
    return { matrix, color, kd, ball: [(x0 + x1) / 2, 9, (z0 + z1) / 2, Math.hypot(x1 - x0, z1 - z0) / 2 + 18] };
  }
  return { SHAPE, kind, place, tint, thick, block };
}

export function createTrees({ THREE, q, look, uni, renderer, base }) {
  let sd = 9; const rnd = () => ((sd = (sd * 16807) % 2147483647) / 2147483647), rr = (a, b) => a + (b - a) * rnd();
  // ---------- picture sheet tex/leaves.webp (pipeline/trees/leaves.py): 0 plane tree, 1 elm and poplar, 2 juniper, 3 bark (left plain, right whitewashed).
  // Its left half is the colour, the right half says what is solid; they are joined here by hand, because a canvas would spoil the colour of clear points.
  const S = q.leaf || 1024, sheet = new THREE.DataTexture(new Uint8Array(S * S * 4), S, S); Object.assign(sheet, { colorSpace: THREE.SRGBColorSpace, magFilter: THREE.LinearFilter, minFilter: THREE.LinearMipmapLinearFilter, generateMipmaps: true, anisotropy: 4 });
  const ready = new Promise((ok, no) => { const i = new Image(); i.crossOrigin = 'anonymous'; i.onload = () => ok(i); i.onerror = () => no(new Error('leaves.webp')); i.src = base + 'tex/leaves.webp'; }).then((img) => {
    const c = document.createElement('canvas'); c.width = S * 2; c.height = S; const g = c.getContext('2d', { willReadFrequently: true }); g.imageSmoothingQuality = 'high'; g.drawImage(img, 0, 0, S * 2, S); const d = new Uint32Array(g.getImageData(0, 0, S * 2, S).data.buffer), o = new Uint32Array(sheet.image.data.buffer);
    for (let y = 0; y < S; y++) for (let x = 0, a = y * S * 2, b = y * S; x < S; x++) o[b + x] = (d[a + x] & 0xffffff) | ((d[a + x + S] & 255) << 24);
    sheet.needsUpdate = true; far(); });

  // ---------- models. Height in metres at scale 1
  const LEAF = new THREE.Color(1.75, 1.6, 2.1); // the sheet is a photograph of leaves in shade; the bark is not, and takes this back
  const { SHAPE, kind, place, tint } = createPlanting(THREE);
  const V = (x, y, z) => new THREE.Vector3(x, y, z);
  function model(k, lod) {
    const s = SHAPE[k]; sd = 71 + k * 131; const P = [], NN = [], UV = [], COL = [], I = []; let v = 0;
    const add = (p, n, u, w, c) => { P.push(p.x, p.y, p.z); NN.push(n.x, n.y, n.z); UV.push(u, w); if (u >= 0.5 && w >= 0.5) COL.push(c / LEAF.r, c * (u > 0.75 ? 1.09 : 1.03) / LEAF.g, c / LEAF.b); else COL.push(c, c, c); return v++; };
    const limb = (a, b, ra, rb, seg) => { // tapered tube
      const d = b.clone().sub(a).normalize(), x = Math.abs(d.y) > 0.9 ? V(1, 0, 0) : V(0, 1, 0), e = x.cross(d).normalize(), f = d.clone().cross(e), o = v, y0 = a.y; for (let i = 0; i <= seg; i++) { const t = (i / seg) * 6.2832, n = e.clone().multiplyScalar(Math.cos(t)).addScaledVector(f, Math.sin(t)); for (const [p, r] of [[a, ra], [b, rb]]) { const white = a.y < 0.1 && k !== 3 && b.y < 1.6 ? 0.75 : 0.5, sh = white > 0.6 ? 0.62 : 0.95; add(p.clone().addScaledVector(n, r), n, white + 0.01 + (i / seg) * 0.23, 0.5 + ((p.y * 0.21) % 0.48), sh); } } for (let i = 0; i < seg; i++) { const q0 = o + i * 2; I.push(q0, q0 + 2, q0 + 1, q0 + 1, q0 + 2, q0 + 3); } };
    const seg = lod ? 4 : 7, top = V(rr(-0.3, 0.3), s.y + (k === 2 || k === 3 ? s.ry * 0.7 : s.ry * 0.1), rr(-0.3, 0.3)), at = (t) => V(top.x * t + Math.sin(t * 5) * 0.12, top.y * t, top.z * t);
    limb(V(0, -0.1, 0), at(1.15 / top.y), s.trunk * 1.35, s.trunk, seg); limb(at(1.15 / top.y), at(s.clear / top.y + 0.12), s.trunk, s.trunk * 0.8, seg); limb(at(s.clear / top.y + 0.12), at(1), s.trunk * 0.8, s.trunk * 0.15, seg);
    const cx = V(0, s.y, 0), n = s.n[lod], tips = [];
    const inCrown = (dir, f) => { const w = k === 3 ? Math.max(0.12, 1 - (dir.y * 0.5 + 0.5)) * 1.45 : k === 2 ? Math.sqrt(Math.max(0.05, 1 - dir.y * dir.y)) : 1; return V(dir.x * s.r * f * w, s.y + dir.y * s.ry * f, dir.z * s.r * f * w); };
    // a plane or an elm is made of clumps, each at the end of a big branch and lit like a ball of its own; between them the sky shows through
    const NC = k === 0 ? 10 : k === 1 ? 8 : 0, clumps = Array.from({ length: NC }, (_, i) => { const y = i === 0 ? 0.62 : 0.74 - 1.42 * ((i - 0.5) / NC), a = i * 2.39996 + k, w = i === 0 ? 0.1 : Math.sqrt(1 - y * y) * rr(0.45, 0.56); return { p: V(Math.cos(a) * w * s.r, s.y + y * s.ry * 0.66, Math.sin(a) * w * s.r), r: s.r * rr(0.52, 0.64) }; });
    for (let i = 0; i < n; i++) {
      const y = 1 - 2 * ((i + 0.5) / n), a = i * 2.39996, w = Math.sqrt(1 - y * y), d = V(Math.cos(a) * w, y, Math.sin(a) * w), inner = i % 4 === 0; const f = inner ? rr(0.35, 0.6) : rr(0.74, 0.92); let p, mid = cx, dir = d;
      if (NC) { const c = clumps[i % NC], j = Math.floor(i / NC), m = Math.ceil(n / NC), v2 = 1 - 1.75 * ((j + 0.4) / m), b2 = j * 2.39996 + i, w2 = Math.sqrt(Math.max(0, 1 - v2 * v2)); dir = V(Math.cos(b2) * w2, v2, Math.sin(b2) * w2); mid = c.p; p = c.p.clone().addScaledVector(V(dir.x, dir.y * 0.8, dir.z), c.r * rr(0.4, 0.84)); } else p = inCrown(d, f);
      const sz = s.card * (lod ? 1.72 : 1) * rr(0.7, 1.1) * (k === 3 ? 0.65 + 0.5 * (1 - (y + 1) / 2) : 1); if (!lod && i % 5 === 1) tips.push(p);
      const face = dir.clone().add(V(rr(-0.7, 0.7), rr(-0.5, 0.7), rr(-0.7, 0.7))).normalize(), up = Math.abs(face.y) > 0.92 ? V(1, 0, 0) : V(0, 1, 0), ex = up.clone().cross(face).normalize(), ey = face.clone().cross(ex), roll = rnd() * 6.28, A = ex.clone().multiplyScalar(Math.cos(roll)).addScaledVector(ey, Math.sin(roll)), Bv = ey.clone().multiplyScalar(Math.cos(roll)).addScaledVector(ex, -Math.sin(roll));
      const U0 = (s.sheet % 2) * 0.5, W0 = (s.sheet >> 1) * 0.5, light = NC ? (0.72 + 0.3 * (dir.y * 0.5 + 0.5)) * (0.74 + 0.3 * Math.min(1, p.clone().sub(cx).divide(V(s.r, s.ry, s.r)).length())) * (0.9 + 0.12 * (p.y - s.y) / s.ry) : (inner ? 0.55 : 0.8 + 0.25 * f) * (0.82 + 0.2 * (y * 0.5 + 0.5)), ids = [];
      for (const [i1, j1] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) { const c = p.clone().addScaledVector(A, i1 * sz / 2).addScaledVector(Bv, j1 * sz / 2), nn = c.clone().sub(cx).divide(V(s.r, s.ry, s.r)).normalize().lerp(c.clone().sub(mid).normalize(), NC ? 0.55 : 0).lerp(face, 0.3).add(V(0, 0.25, 0)).normalize(); ids.push(add(c, nn, U0 + (i1 * 0.49 + 0.5) * 0.5, W0 + (j1 * 0.49 + 0.5) * 0.5, light)); }
      I.push(ids[0], ids[1], ids[2], ids[0], ids[2], ids[3]);
    }
    if (NC) for (const c of clumps) { const b = at(Math.min(0.9, Math.max(s.clear / top.y, (c.p.y - s.r * 0.75) / top.y))), e = b.clone().lerp(c.p, 0.55).add(V(0, -0.12 * s.r, 0)); limb(b, e, s.trunk * 0.36, s.trunk * 0.2, lod ? 3 : 5); if (!lod) limb(e, c.p.clone(), s.trunk * 0.2, s.trunk * 0.06, 4); }
    else for (const t of tips.slice(0, 13)) { const b = at(Math.min(0.92, Math.max(s.clear / top.y, (t.y - s.r * 0.6) / top.y))); limb(b, b.clone().lerp(t, 0.9), s.trunk * 0.32, s.trunk * 0.07, 4); }
    // the inside of the crown: lumpy balls of leaves. They close the crown, and hide what is behind them for little work
    const balls = NC ? [[0, 0.12, 0, 0.5], [0.24, -0.18, 0.1, 0.34], [-0.2, -0.14, -0.2, 0.34], [-0.05, 0.4, 0.1, 0.32]].map(([x, y, z, w]) => [V(x * s.r, s.y + y * s.ry, z * s.r), V(w * s.r, w * s.ry, w * s.r), 1]) : k === 2 ? [0.72, 0.36, 0, -0.36, -0.7].map((y) => [V(0, s.y + y * s.ry, 0), V(0.5, 1.35, 0.5).multiplyScalar(s.r * Math.sqrt(1 - y * y * 0.8)).setY(s.ry * 0.3), 1]) : [[-0.62, 0.66], [-0.2, 0.54], [0.22, 0.38], [0.6, 0.2]].map(([y, w]) => [V(0, s.y + y * s.ry, 0), V(s.r * w, s.ry * 0.36, s.r * w), 1]);
    for (const [c, e] of balls) { const g = new THREE.IcosahedronGeometry(1, lod ? 0 : 1), gp = g.attributes.position, U0 = (s.sheet % 2) * 0.5 + 0.25, W0 = (s.sheet >> 1) * 0.5 + 0.25; for (let i = 0; i < gp.count; i += 3) { const roll = rnd() * 6.28, uu = U0 + rr(-0.04, 0.04), ww = W0 + rr(-0.04, 0.04), id = [0, 1, 2].map((j) => { const d = V(gp.getX(i + j), gp.getY(i + j), gp.getZ(i + j)), l = 0.92 + 0.16 * Math.sin(d.x * 7 + c.x * 3 + d.y * 5) * Math.cos(d.z * 6 + c.z * 2), q0 = d.clone().multiply(e).multiplyScalar(l).add(c), nn = q0.clone().sub(cx).divide(V(s.r, s.ry, s.r)).normalize().lerp(d, NC ? 0.6 : 0.4).add(V(0, 0.2, 0)).normalize(); return add(q0, nn, uu + Math.cos(roll + j * 2.0944) * 0.1, ww + Math.sin(roll + j * 2.0944) * 0.1, 0.6 + 0.2 * d.y); }); I.push(...id); } g.dispose(); }
    const o = new THREE.BufferGeometry(); o.setAttribute('position', new THREE.Float32BufferAttribute(P, 3)); o.setAttribute('normal', new THREE.Float32BufferAttribute(NN, 3)); o.setAttribute('uv', new THREE.Float32BufferAttribute(UV, 2)); o.setAttribute('color', new THREE.Float32BufferAttribute(COL, 3)); o.setIndex(I); return o;
  }

  const sway = `#ifdef USE_INSTANCING
      vec3 ip = instanceMatrix[3].xyz; float sw = position.y * position.y * .0011; transformed.xz += vec2(sin(time * 1.3 + ip.x * .3 + position.y * .4), cos(time * 1.1 + ip.z * .3)) * sw * .5; transformed += normal * sin(time * 3.1 + position.x * 2. + position.z * 3. + ip.x) * .02 * step(uv.y * 2. - uv.x * 2., .999 + step(uv.y, .5));
    #endif`;
  const leafy = (mat, key, far) => look.patch(mat, key, (s) => look.swap(s, 'vertexShader', [['#include <common>', `#include <common>\nuniform float time; ${far ? 'uniform vec4 eyeR; attribute float kd;' : ''} varying vec3 vWv;`],
    ...(far ? [['#include <uv_vertex>', '#include <uv_vertex>\nvMapUv.x = (vMapUv.x + kd) * .25;']] : []),
    ['#include <begin_vertex>', far ? `#include <begin_vertex>
      vec3 ic = (modelMatrix * instanceMatrix * vec4(0., 0., 0., 1.)).xyz; if (distance(ic.xz, eyeR.xz) < eyeR.w) transformed *= 0.;` : `#include <begin_vertex>\n${sway}`],
    ['#include <project_vertex>', '#include <project_vertex>\nvec4 wq = vec4(transformed, 1.);\n#ifdef USE_INSTANCING\nwq = instanceMatrix * wq;\n#endif\nvWv = (modelMatrix * wq).xyz;']]),
  (s) => look.swap(s, 'fragmentShader', [['#include <common>', '#include <common>\nuniform vec3 sunDir, sunCol; uniform float night; varying vec3 vWv;'],
    ['#include <alphatest_fragment>', `{ vec2 tx = vMapUv * ${far ? 512 : S}.; float lod = .5 * log2(max(dot(dFdx(tx), dFdx(tx)), dot(dFdy(tx), dFdy(tx)))); diffuseColor.a *= 1. + max(0., lod) * .2; ${far ? '' : 'if (vMapUv.x < .5 || vMapUv.y < .5) { vec3 fn = cross(dFdx(vWv), dFdy(vWv)); float turn = abs(dot(normalize(fn), normalize(cameraPosition - vWv))); diffuseColor.a *= smoothstep(.06, .2, turn) * mix(min(1., texelFetch(map, ivec2(tx) >> 1, 1).g * 5.), 1., smoothstep(.15, .7, turn)); }'} }\n#include <alphatest_fragment>`],
    ['#include <normal_fragment_begin>', '#include <normal_fragment_begin>\nnormal = normalize(vNormal);'],
    ['#include <emissivemap_fragment>', 'vec3 toEye = normalize(cameraPosition - vWv); totalEmissiveRadiance += diffuseColor.rgb * vec3(1., 1.05, .7) * sunCol * (pow(max(dot(toEye, -sunDir), 0.), 3.) * .04 + .012) * (1. - night * .7);']]));
  const near = leafy(new THREE.MeshLambertMaterial({ map: sheet, vertexColors: true, alphaTest: 0.45, side: THREE.DoubleSide, reflectivity: 0, color: LEAF }), 'leaf', false);

  // ---------- far pictures, drawn once from the models
  const eyeR = look.U.eyeR = { value: new THREE.Vector4() }; let farMat = null, farGeo = null; const PW = 256, PH = 512;
  const farTex = new THREE.DataTexture(new Uint8Array(PW * 4 * PH * 4), PW * 4, PH); Object.assign(farTex, { colorSpace: THREE.SRGBColorSpace, magFilter: THREE.LinearFilter, minFilter: THREE.LinearMipmapLinearFilter, generateMipmaps: true });
  function far() {
    if (!renderer) return; const rt = new THREE.WebGLRenderTarget(PW * 4, PH, { colorSpace: THREE.NoColorSpace }), sc = new THREE.Scene(), cam = new THREE.OrthographicCamera(-1, 1, 1, 0, -50, 50), flat = new THREE.MeshBasicMaterial({ map: sheet, vertexColors: true, alphaTest: 0.35, side: THREE.DoubleSide });
    const old = renderer.getRenderTarget(), cc = renderer.getClearColor(new THREE.Color()), ca = renderer.getClearAlpha(), ac = renderer.autoClear; renderer.setRenderTarget(rt); renderer.setClearColor('#18200c', 0); renderer.clear(); renderer.autoClear = false;
    KINDS.forEach((_, k) => { const ms = new THREE.Mesh(model(k, 0), flat), s = SHAPE[k], w = s.r * 1.45; sc.add(ms); Object.assign(cam, { left: -w, right: w, top: s.h * 1.08, bottom: 0 }); cam.updateProjectionMatrix(); rt.viewport.set(k * PW, 0, PW, PH); rt.scissor.set(k * PW, 0, PW, PH); rt.scissorTest = true; renderer.setRenderTarget(rt); renderer.render(sc, cam); sc.remove(ms); ms.geometry.dispose(); });
    const buf = farTex.image.data; renderer.readRenderTargetPixels(rt, 0, 0, PW * 4, PH, buf); renderer.setRenderTarget(old); renderer.setClearColor(cc, ca); renderer.autoClear = ac; rt.dispose(); flat.dispose();
    const enc = (v) => { v /= 255; return 255 * (v < 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055); }; for (let i = 0; i < buf.length; i += 4) { const e = buf[i + 3] < 128; for (let c = 0; c < 3; c++) buf[i + c] = enc(e ? [16, 21, 8][c] : buf[i + c]); if (e) buf[i + 3] = 2; }
    farTex.needsUpdate = true;
  }
  if (renderer) {
    farMat = leafy(new THREE.MeshLambertMaterial({ map: farTex, alphaTest: 0.4, side: THREE.DoubleSide, reflectivity: 0, color: LEAF }), 'leaffar', true);
    { const P = [], N2 = [], U = [], I = []; [[1, 0], [0, 1]].forEach(([a, b], j) => { for (const [x, y] of [[-1, 0], [1, 0], [1, 1], [-1, 1]]) { P.push(x * a, y, x * b); const n = V(x * 0.55 * a, 0.25 + y * 0.75, x * 0.55 * b).normalize(); N2.push(n.x, n.y, n.z); U.push(x * 0.5 + 0.5, y); } const o = j * 4; I.push(o, o + 1, o + 2, o, o + 2, o + 3); }); // two crossed unit cards; size and kind come with each tree
      farGeo = new THREE.BufferGeometry(); farGeo.setAttribute('position', new THREE.Float32BufferAttribute(P, 3)); farGeo.setAttribute('normal', new THREE.Float32BufferAttribute(N2, 3)); farGeo.setAttribute('uv', new THREE.Float32BufferAttribute(U, 2)); farGeo.setIndex(I); }
  }

  // ---------- which tree stands where
  const group = new THREE.Group(), cap = [900, 5200], C = new THREE.Color();
  const sets = [0, 1].map((lod) => KINDS.map((_, k) => { const m = new THREE.InstancedMesh(model(k, lod), near, cap[lod] >> (k > 1 ? 1 : 0)); m.instanceMatrix.setUsage(THREE.DynamicDrawUsage); m.setColorAt(0, C.set('#fff')); m.count = 0; m.frustumCulled = false; m.castShadow = q.shadow > 0; m.receiveShadow = q.post > 0; m.renderOrder = -2 + lod; group.add(m); return m; }));
  let lx = 1e9, lz = 1e9, dx0 = 0, dz0 = 0, ver = -1; const gone = new Set(), key = (x, z) => Math.round(x * 10) + ',' + Math.round(z * 10);
  return { SHAPE, kind,
    group, ready,
    /** takes the tree at X, Z away and returns it as a mesh of its own around its foot; back() lets it stand again */
    fell(X, Z, seed) { gone.add(key(X, Z)); ver = -1; const k = kind(seed), m = new THREE.InstancedMesh(sets[0][k].geometry, near, 1); m.setMatrixAt(0, place(0, 0, seed)); m.setColorAt(0, tint(seed)); m.receiveShadow = q.post > 0; return m; },
    back(X, Z) { gone.delete(key(X, Z)); ver = -1; },
    // far trees of one block, made by createPlanting().block(), as children of the tile
    block({ matrix, color, kd, ball }, parent) {
      if (!farGeo) return; const g = farGeo.clone(), m = new THREE.InstancedMesh(g, farMat, 0); g.setAttribute('kd', new THREE.InstancedBufferAttribute(kd, 1)); m.count = kd.length; m.instanceMatrix = new THREE.InstancedBufferAttribute(matrix, 16); m.instanceColor = new THREE.InstancedBufferAttribute(color, 3); m.userData.own = true;
      m.boundingSphere = new THREE.Sphere(new THREE.Vector3(ball[0], ball[1], ball[2]), ball[3]); m.matrixAutoUpdate = false; m.receiveShadow = false; parent.add(m); m.matrixWorld.copy(parent.matrixWorld);
    },
    // blocks: [{ x, z, r, pts, X, Z }] in the city; called every frame, works only after some metres
    // trees behind the camera are left out, except those close enough to throw a shadow into the picture
    update(x, z, blocks, version, force, camera) {
      let fx = 0, fz = 0, wide = -2; if (camera) { const e = camera.matrixWorld.elements, l = Math.hypot(e[8], e[10]); if (l > 0.5) { fx = -e[8] / l; fz = -e[10] / l; wide = Math.cos(Math.min(3, Math.atan(Math.tan(camera.fov * Math.PI / 360) * camera.aspect) + 0.42)); } }
      if (!force && version === ver && (x - lx) ** 2 + (z - lz) ** 2 < 100 && (fx === 0 && fz === 0 || fx * dx0 + fz * dz0 > 0.978)) return; lx = x; lz = z; dx0 = fx; dz0 = fz; ver = version; eyeR.value.set(x, 0, z, q.mid); const n = [[0, 0, 0, 0], [0, 0, 0, 0]], a = q.near * q.near, b = q.mid * q.mid, seen = [];
      for (const o of blocks) { if (Math.hypot(o.x - x, o.z - z) > q.mid + o.r) continue; for (let e = 0; e < o.pts.length; e += 3) { const seed = o.pts[e + 2], X = o.pts[e] + o.X, Z = o.pts[e + 1] + o.Z, d = (X - x) ** 2 + (Z - z) ** 2; if (d >= b || d > 2500 && (X - x) * fx + (Z - z) * fz < wide * Math.sqrt(d) || gone.size && gone.has(key(X, Z))) continue; seen.push([d, X, Z, seed]); } }
      seen.sort((p, o) => p[0] - o[0]); // nearest first: what they hide need not be painted
      for (const [d, X, Z, seed] of seen) { const lod = d < a ? 0 : 1, k = kind(seed), m = sets[lod][k], i = n[lod][k]; if (i >= m.instanceMatrix.count) continue; place(X, Z, seed).toArray(m.instanceMatrix.array, i * 16); tint(seed).toArray(m.instanceColor.array, i * 3); n[lod][k]++; }
      sets.forEach((l, i) => l.forEach((m, k) => { m.count = n[i][k]; m.visible = m.count > 0; m.instanceMatrix.clearUpdateRanges(); m.instanceMatrix.addUpdateRange(0, m.count * 16); m.instanceMatrix.needsUpdate = true; m.instanceColor.clearUpdateRanges(); m.instanceColor.addUpdateRange(0, m.count * 3); m.instanceColor.needsUpdate = true; }));
    },
    stats: () => sets.map((l) => l.map((m) => m.count)),
    dispose() { sheet.dispose(); farMat?.map.dispose(); farMat?.dispose(); farGeo?.dispose(); near.dispose(); sets.flat().forEach((m) => { m.geometry.dispose(); m.dispose(); }); },
  };
}
