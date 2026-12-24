// Trees: leaf-card models close by, lighter ones further off, flat pictures of the same trees in the distance.
export const KINDS = ['chinar', 'qayragʻoch', 'terak', 'archa'];

/** Which kind of tree stands where, how tall and in what green: the same answer for the near models, the far pictures and the tile worker. */
export function createPlanting(THREE) {
  const M = new THREE.Matrix4(), Q = new THREE.Quaternion(), UP = new THREE.Vector3(0, 1, 0), T = new THREE.Vector3(), Sc = new THREE.Vector3(), C = new THREE.Color();
  const SHAPE = [
    { h: 13, r: 5.2, y: 8.2, ry: 4.9, trunk: 0.34, clear: 3.2, sheet: 0, card: 2.7, n: [82, 28] },
    { h: 8.5, r: 3.6, y: 5.4, ry: 3.2, trunk: 0.2, clear: 2.1, sheet: 1, card: 2.0, n: [76, 25] },
    { h: 15, r: 1.35, y: 8.6, ry: 6.8, trunk: 0.2, clear: 1.4, sheet: 1, card: 1.6, n: [76, 25] },
    { h: 8, r: 1.9, y: 4.2, ry: 4.0, trunk: 0.16, clear: 0.5, sheet: 2, card: 1.7, n: [78, 26] },
  ];
  const kind = (s) => { const f = ((s * 7919) % 97) / 97; return f < 0.34 ? 0 : f < 0.76 ? 1 : f < 0.9 ? 2 : 3; };
  const place = (x, z, s) => { const f = ((s * 104729) % 89) / 89, k = 0.72 + f * 0.55; return M.compose(T.set(x, 0, z), Q.setFromAxisAngle(UP, s * 1.7), Sc.set(k, k * (0.92 + ((s * 31) % 17) / 100), k)); };
  const tint = (s) => { const a = ((s * 613) % 101) / 101, b = ((s * 389) % 83) / 83; return C.setRGB(0.84 + a * 0.24, 0.9 + b * 0.14, 0.8 + a * 0.16); };
  // far trees of one block; pts: [x, z, seed]
  function block(pts) {
    const n = pts.length, matrix = new Float32Array(n * 16), color = new Float32Array(n * 3), kd = new Float32Array(n), grow = new THREE.Matrix4(); let x0 = 1e9, x1 = -1e9, z0 = 1e9, z1 = -1e9;
    pts.forEach((p, i) => { const k = (kd[i] = kind(p[2])), s = SHAPE[k], w = s.r * 1.45; place(...p).multiply(grow.makeScale(w, s.h * 1.08, w)).toArray(matrix, i * 16); tint(p[2]).toArray(color, i * 3); if (p[0] < x0) x0 = p[0]; if (p[0] > x1) x1 = p[0]; if (p[1] < z0) z0 = p[1]; if (p[1] > z1) z1 = p[1]; });
    return { matrix, color, kd, ball: [(x0 + x1) / 2, 9, (z0 + z1) / 2, Math.hypot(x1 - x0, z1 - z0) / 2 + 18] };
  }
  return { SHAPE, kind, place, tint, block };
}

export function createTrees({ THREE, q, look, uni, renderer }) {
  let sd = 9; const rnd = () => ((sd = (sd * 16807) % 2147483647) / 2147483647), rr = (a, b) => a + (b - a) * rnd();
  // ---------- picture sheet: 0 broad leaves, 1 small leaves, 2 needles, 3 bark (left plain, right whitewashed)
  const S = 1024, H = S / 2, cv = document.createElement('canvas'); cv.width = cv.height = S; const g = cv.getContext('2d', { willReadFrequently: true });
  const hsl = (h, s, l) => `hsl(${h},${s}%,${l}%)`;
  const cell = (i, f) => { g.save(); g.beginPath(); g.rect((i % 2) * H, (i >> 1) * H, H, H); g.clip(); g.translate((i % 2) * H + H / 2, (i >> 1) * H + H / 2); f(); g.restore(); };
  function twig(n, len, leaf) { // branchlets from the middle outwards, leaves from back to front
    const pts = []; g.lineCap = 'round';
    for (let i = 0; i < n; i++) { let a = (i + rnd() * 0.8) / n * 6.28 * 3, x = 0, y = 0; const L = len * rr(0.6, 1), st = 9; g.strokeStyle = hsl(30, 22, rr(16, 26)); for (let k = 0; k < st; k++) { const X = x + Math.cos(a) * L / st, Y = y + Math.sin(a) * L / st; g.lineWidth = 4 * (1 - k / st) + 1; g.beginPath(); g.moveTo(x, y); g.lineTo(X, Y); g.stroke(); x = X; y = Y; a += rr(-0.3, 0.3); if (k > 1) for (let j = 0; j < 3; j++) pts.push([x + rr(-24, 24), y + rr(-24, 24), a + rr(-1.4, 1.4), k]); } }
    pts.sort(() => rnd() - 0.5); pts.forEach((p, i) => leaf(p, i / pts.length));
  }
  cell(0, () => twig(26, H * 0.45, ([x, y, a], z) => { // chinar: five-pointed leaves
    if (Math.hypot(x, y) > H * 0.46) return; const R = rr(9, 16), c = rr(76, 94); g.save(); g.translate(x, y); g.rotate(a); g.scale(1, rr(0.55, 1)); g.beginPath();
    for (let k = 0; k <= 10; k++) { const b = -2.3 + k * 0.46, r2 = k % 2 ? R * 0.52 : R * (k === 0 || k === 10 ? 0.7 : 1); g.lineTo(Math.cos(b) * r2, Math.sin(b) * r2); } g.closePath(); g.fillStyle = hsl(c, rr(22, 32), 17 + z * 20 + rr(-3, 6)); g.fill(); g.strokeStyle = hsl(c - 6, 24, 28 + z * 14); g.lineWidth = 1; for (const b of [-0.9, 0, 0.9]) { g.beginPath(); g.moveTo(-R * 0.3, 0); g.lineTo(Math.cos(b) * R * 0.8, Math.sin(b) * R * 0.8); g.stroke(); } g.restore(); }));
  cell(1, () => twig(30, H * 0.45, ([x, y, a], z) => { if (Math.hypot(x, y) > H * 0.47) return; for (let k = 0; k < 2; k++) { const R = rr(6, 11), c = rr(78, 96); g.save(); g.translate(x + rr(-9, 9), y + rr(-9, 9)); g.rotate(a + rr(-0.8, 0.8)); g.beginPath(); g.ellipse(R * 0.8, 0, R, R * rr(0.32, 0.55), 0, 0, 7); g.fillStyle = hsl(c, rr(22, 32), 16 + z * 20 + rr(-3, 6)); g.fill(); g.restore(); } }));
  cell(2, () => twig(30, H * 0.45, ([x, y, a, k], z) => { if (Math.hypot(x, y) > H * 0.46) return; g.strokeStyle = hsl(rr(84, 112), rr(16, 24), 11 + z * 17 + rr(-2, 5)); g.lineWidth = 2; for (let j = 0; j < 7; j++) { const b = a + rr(-0.9, 0.9), R = rr(10, 22); g.beginPath(); g.moveTo(x, y); g.lineTo(x + Math.cos(b) * R, y + Math.sin(b) * R); g.stroke(); } }));
  cell(3, () => { for (const [o, white] of [[-H / 2, 0], [0, 1]]) { g.fillStyle = white ? '#d9d5ca' : '#6d6050'; g.fillRect(o, -H / 2, H / 2, H); for (let k = 0; k < 900; k++) { const x = o + rnd() * H / 2, y = -H / 2 + rnd() * H, w = rr(2, 7), l = rr(8, 46), v = rnd(); g.fillStyle = white ? `rgba(${v < 0.5 ? '120,110,95' : '255,255,250'},${rr(0.04, 0.2)})` : `rgba(${v < 0.5 ? '40,32,24' : '150,138,118'},${rr(0.08, 0.38)})`; g.beginPath(); g.ellipse(x, y, w, l, rr(-0.1, 0.1), 0, 7); g.fill(); } } });
  let leaves; { // spread leaf colour into the clear parts, so that small mip levels do not turn dark
    const d = g.getImageData(0, 0, S, S), a = d.data; const av = [0, 1, 2].map((i) => { let r = 0, G = 0, b = 0, n = 0; for (let y = 0; y < H; y += 3) for (let x = 0; x < H; x += 3) { const o = (((i >> 1) * H + y) * S + (i % 2) * H + x) * 4; if (a[o + 3] > 200) { r += a[o]; G += a[o + 1]; b += a[o + 2]; n++; } } return [r / n, G / n, b / n]; });
    for (let y = 0; y < S; y++) for (let x = 0; x < S; x++) { const i = (x >= H) + 2 * (y >= H), o = (y * S + x) * 4; if (i < 3 && a[o + 3] < 128) { a[o] = av[i][0]; a[o + 1] = av[i][1]; a[o + 2] = av[i][2]; if (a[o + 3] < 2) a[o + 3] = 2; } }
    leaves = d.data; } // taken as it is: a canvas would round the colour of nearly clear points to pure green or yellow
  const sheet = new THREE.DataTexture(new Uint8Array(leaves.buffer), S, S); Object.assign(sheet, { colorSpace: THREE.SRGBColorSpace, magFilter: THREE.LinearFilter, minFilter: THREE.LinearMipmapLinearFilter, generateMipmaps: true, anisotropy: 4, needsUpdate: true });

  // ---------- models. Height in metres at scale 1
  const { SHAPE, kind, place, tint } = createPlanting(THREE);
  const V = (x, y, z) => new THREE.Vector3(x, y, z);
  function model(k, lod) {
    const s = SHAPE[k]; sd = 71 + k * 131; const P = [], NN = [], UV = [], COL = [], I = []; let v = 0;
    const add = (p, n, u, w, c) => { P.push(p.x, p.y, p.z); NN.push(n.x, n.y, n.z); UV.push(u, w); COL.push(c, c, c); return v++; };
    const limb = (a, b, ra, rb, seg) => { // tapered tube
      const d = b.clone().sub(a).normalize(), x = Math.abs(d.y) > 0.9 ? V(1, 0, 0) : V(0, 1, 0), e = x.cross(d).normalize(), f = d.clone().cross(e), o = v, y0 = a.y; for (let i = 0; i <= seg; i++) { const t = (i / seg) * 6.2832, n = e.clone().multiplyScalar(Math.cos(t)).addScaledVector(f, Math.sin(t)); for (const [p, r] of [[a, ra], [b, rb]]) { const white = a.y < 0.1 && k !== 3 && b.y < 1.6 ? 0.75 : 0.5, sh = white > 0.6 ? 0.62 : 0.95; add(p.clone().addScaledVector(n, r), n, white + 0.01 + (i / seg) * 0.23, 0.5 + ((p.y * 0.21) % 0.48), sh); } } for (let i = 0; i < seg; i++) { const q0 = o + i * 2; I.push(q0, q0 + 2, q0 + 1, q0 + 1, q0 + 2, q0 + 3); } };
    const seg = lod ? 4 : 7, top = V(rr(-0.3, 0.3), s.y + (k === 2 || k === 3 ? s.ry * 0.7 : s.ry * 0.1), rr(-0.3, 0.3)), at = (t) => V(top.x * t + Math.sin(t * 5) * 0.12, top.y * t, top.z * t);
    limb(V(0, -0.1, 0), at(1.15 / top.y), s.trunk * 1.35, s.trunk, seg); limb(at(1.15 / top.y), at(s.clear / top.y + 0.12), s.trunk, s.trunk * 0.8, seg); limb(at(s.clear / top.y + 0.12), at(1), s.trunk * 0.8, s.trunk * 0.15, seg);
    const cx = V(0, s.y, 0), n = s.n[lod], tips = [];
    const inCrown = (dir, f) => { const w = k === 3 ? Math.max(0.12, 1 - (dir.y * 0.5 + 0.5)) * 1.45 : k === 2 ? Math.sqrt(Math.max(0.05, 1 - dir.y * dir.y)) : 1; return V(dir.x * s.r * f * w, s.y + dir.y * s.ry * f, dir.z * s.r * f * w); };
    const lumps = Array.from({ length: 9 }, () => [V(rr(-1, 1), rr(-0.7, 1), rr(-1, 1)).normalize(), rr(0.1, 0.3)]);
    for (let i = 0; i < n; i++) {
      const y = 1 - 2 * ((i + 0.5) / n), a = i * 2.39996, w = Math.sqrt(1 - y * y), d = V(Math.cos(a) * w, y, Math.sin(a) * w), inner = i % 4 === 0; let f = inner ? rr(0.35, 0.6) : rr(0.74, 0.92); if (k < 2) for (const [l, z] of lumps) f += Math.max(0, d.dot(l) - 0.72) * z * 3 - 0.012;
      const p = inCrown(d, f), sz = s.card * (lod ? 1.72 : 1) * rr(0.8, 1.2) * (k === 3 ? 0.65 + 0.5 * (1 - (y + 1) / 2) : 1); if (!lod && i % 5 === 1) tips.push(p);
      const face = d.clone().add(V(rr(-0.7, 0.7), rr(-0.5, 0.7), rr(-0.7, 0.7))).normalize(), up = Math.abs(face.y) > 0.92 ? V(1, 0, 0) : V(0, 1, 0), ex = up.clone().cross(face).normalize(), ey = face.clone().cross(ex), roll = rnd() * 6.28, A = ex.clone().multiplyScalar(Math.cos(roll)).addScaledVector(ey, Math.sin(roll)), Bv = ey.clone().multiplyScalar(Math.cos(roll)).addScaledVector(ex, -Math.sin(roll));
      const U0 = (s.sheet % 2) * 0.5, W0 = (s.sheet >> 1) * 0.5, light = (inner ? 0.55 : 0.8 + 0.25 * f) * (0.82 + 0.2 * (y * 0.5 + 0.5)), ids = [];
      for (const [i1, j1] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) { const c = p.clone().addScaledVector(A, i1 * sz / 2).addScaledVector(Bv, j1 * sz / 2), nn = c.clone().sub(cx).divide(V(s.r, s.ry, s.r)).normalize().lerp(face, 0.42).add(V(0, 0.25, 0)).normalize(); ids.push(add(c, nn, U0 + (i1 * 0.49 + 0.5) * 0.5, W0 + (j1 * 0.49 + 0.5) * 0.5, light)); }
      I.push(ids[0], ids[1], ids[2], ids[0], ids[2], ids[3]);
    }
    for (const t of tips.slice(0, 13)) { const b = at(Math.min(0.92, Math.max(s.clear / top.y, (t.y - s.r * 0.6) / top.y))); limb(b, b.clone().lerp(t, 0.9), s.trunk * 0.32, s.trunk * 0.07, 4); }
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
    ['#include <alphatest_fragment>', `{ vec2 tx = vMapUv * ${far ? 512 : 1024}.; float lod = .5 * log2(max(dot(dFdx(tx), dFdx(tx)), dot(dFdy(tx), dFdy(tx)))); diffuseColor.a *= 1. + max(0., lod) * .22; }\n#include <alphatest_fragment>`],
    ['#include <normal_fragment_begin>', '#include <normal_fragment_begin>\nnormal = normalize(vNormal);'],
    ['#include <emissivemap_fragment>', 'vec3 toEye = normalize(cameraPosition - vWv); totalEmissiveRadiance += diffuseColor.rgb * vec3(1., 1.05, .7) * sunCol * (pow(max(dot(toEye, -sunDir), 0.), 3.) * .09 + .015) * (1. - night * .7);']]));
  const near = leafy(new THREE.MeshStandardMaterial({ map: sheet, vertexColors: true, alphaTest: 0.45, side: THREE.DoubleSide, roughness: 0.85, metalness: 0 }), 'leaf', false);

  // ---------- far pictures, drawn once from the models
  const eyeR = look.U.eyeR = { value: new THREE.Vector4() }; let farMat = null, farGeo = null; const PW = 256, PH = 512;
  if (renderer) {
    const rt = new THREE.WebGLRenderTarget(PW * 4, PH, { colorSpace: THREE.NoColorSpace }), sc = new THREE.Scene(), cam = new THREE.OrthographicCamera(-1, 1, 1, 0, -50, 50), flat = new THREE.MeshBasicMaterial({ map: sheet, vertexColors: true, alphaTest: 0.35, side: THREE.DoubleSide });
    const old = renderer.getRenderTarget(), cc = renderer.getClearColor(new THREE.Color()), ca = renderer.getClearAlpha(), ac = renderer.autoClear; renderer.setRenderTarget(rt); renderer.setClearColor('#18200c', 0); renderer.clear(); renderer.autoClear = false;
    KINDS.forEach((_, k) => { const ms = new THREE.Mesh(model(k, 0), flat), s = SHAPE[k], w = s.r * 1.45; sc.add(ms); Object.assign(cam, { left: -w, right: w, top: s.h * 1.08, bottom: 0 }); cam.updateProjectionMatrix(); rt.viewport.set(k * PW, 0, PW, PH); rt.scissor.set(k * PW, 0, PW, PH); rt.scissorTest = true; renderer.setRenderTarget(rt); renderer.render(sc, cam); sc.remove(ms); ms.geometry.dispose(); });
    const buf = new Uint8Array(PW * 4 * PH * 4); renderer.readRenderTargetPixels(rt, 0, 0, PW * 4, PH, buf); renderer.setRenderTarget(old); renderer.setClearColor(cc, ca); renderer.autoClear = ac; rt.dispose(); flat.dispose();
    const enc = (v) => { v /= 255; return 255 * (v < 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055); }; for (let i = 0; i < buf.length; i += 4) { const e = buf[i + 3] < 128; for (let c = 0; c < 3; c++) buf[i + c] = enc(e ? [16, 21, 8][c] : buf[i + c]); if (e) buf[i + 3] = 2; }
    const tex = new THREE.DataTexture(buf, PW * 4, PH); Object.assign(tex, { colorSpace: THREE.SRGBColorSpace, magFilter: THREE.LinearFilter, minFilter: THREE.LinearMipmapLinearFilter, generateMipmaps: true, needsUpdate: true });
    farMat = leafy(new THREE.MeshStandardMaterial({ map: tex, alphaTest: 0.4, side: THREE.DoubleSide, roughness: 0.9, metalness: 0 }), 'leaffar', true);
    { const P = [], N2 = [], U = [], I = []; [[1, 0], [0, 1]].forEach(([a, b], j) => { for (const [x, y] of [[-1, 0], [1, 0], [1, 1], [-1, 1]]) { P.push(x * a, y, x * b); const n = V(x * 0.55 * a, 0.25 + y * 0.75, x * 0.55 * b).normalize(); N2.push(n.x, n.y, n.z); U.push(x * 0.5 + 0.5, y); } const o = j * 4; I.push(o, o + 1, o + 2, o, o + 2, o + 3); }); // two crossed unit cards; size and kind come with each tree
      farGeo = new THREE.BufferGeometry(); farGeo.setAttribute('position', new THREE.Float32BufferAttribute(P, 3)); farGeo.setAttribute('normal', new THREE.Float32BufferAttribute(N2, 3)); farGeo.setAttribute('uv', new THREE.Float32BufferAttribute(U, 2)); farGeo.setIndex(I); }
  }

  // ---------- which tree stands where
  const group = new THREE.Group(), cap = [900, 5200], C = new THREE.Color();
  const sets = [0, 1].map((lod) => KINDS.map((_, k) => { const m = new THREE.InstancedMesh(model(k, lod), near, cap[lod] >> (k > 1 ? 1 : 0)); m.instanceMatrix.setUsage(THREE.DynamicDrawUsage); m.setColorAt(0, C.set('#fff')); m.count = 0; m.frustumCulled = false; m.castShadow = q.shadow > 0; m.receiveShadow = q.post > 0; group.add(m); return m; }));
  let lx = 1e9, lz = 1e9, dx0 = 0, dz0 = 0, ver = -1;
  return {
    group,
    // far trees of one block, made by createPlanting().block(), as children of the tile
    block({ matrix, color, kd, ball }, parent) {
      if (!farGeo) return; const g = farGeo.clone(), m = new THREE.InstancedMesh(g, farMat, 0); g.setAttribute('kd', new THREE.InstancedBufferAttribute(kd, 1)); m.count = kd.length; m.instanceMatrix = new THREE.InstancedBufferAttribute(matrix, 16); m.instanceColor = new THREE.InstancedBufferAttribute(color, 3); m.userData.own = true;
      m.boundingSphere = new THREE.Sphere(new THREE.Vector3(ball[0], ball[1], ball[2]), ball[3]); m.matrixAutoUpdate = false; m.receiveShadow = false; parent.add(m); m.matrixWorld.copy(parent.matrixWorld);
    },
    // blocks: [{ x, z, r, pts, X, Z }] in the city; called every frame, works only after some metres
    // trees behind the camera are left out, except those close enough to throw a shadow into the picture
    update(x, z, blocks, version, force, camera) {
      let fx = 0, fz = 0, wide = -2; if (camera) { const e = camera.matrixWorld.elements, l = Math.hypot(e[8], e[10]); if (l > 0.5) { fx = -e[8] / l; fz = -e[10] / l; wide = Math.cos(Math.min(3, Math.atan(Math.tan(camera.fov * Math.PI / 360) * camera.aspect) + 0.42)); } }
      if (!force && version === ver && (x - lx) ** 2 + (z - lz) ** 2 < 100 && (fx === 0 && fz === 0 || fx * dx0 + fz * dz0 > 0.978)) return; lx = x; lz = z; dx0 = fx; dz0 = fz; ver = version; eyeR.value.set(x, 0, z, q.mid); const n = [[0, 0, 0, 0], [0, 0, 0, 0]], a = q.near * q.near, b = q.mid * q.mid;
      for (const o of blocks) { if (Math.hypot(o.x - x, o.z - z) > q.mid + o.r) continue; for (let e = 0; e < o.pts.length; e += 3) { const seed = o.pts[e + 2], X = o.pts[e] + o.X, Z = o.pts[e + 1] + o.Z, d = (X - x) ** 2 + (Z - z) ** 2; if (d >= b || d > 2500 && (X - x) * fx + (Z - z) * fz < wide * Math.sqrt(d)) continue; const lod = d < a ? 0 : 1, k = kind(seed), m = sets[lod][k], i = n[lod][k]; if (i >= m.instanceMatrix.count) continue; place(X, Z, seed).toArray(m.instanceMatrix.array, i * 16); tint(seed).toArray(m.instanceColor.array, i * 3); n[lod][k]++; } }
      sets.forEach((l, i) => l.forEach((m, k) => { m.count = n[i][k]; m.visible = m.count > 0; m.instanceMatrix.clearUpdateRanges(); m.instanceMatrix.addUpdateRange(0, m.count * 16); m.instanceMatrix.needsUpdate = true; m.instanceColor.clearUpdateRanges(); m.instanceColor.addUpdateRange(0, m.count * 3); m.instanceColor.needsUpdate = true; }));
    },
    stats: () => sets.map((l) => l.map((m) => m.count)),
    dispose() { sheet.dispose(); farMat?.map.dispose(); farMat?.dispose(); farGeo?.dispose(); near.dispose(); sets.flat().forEach((m) => { m.geometry.dispose(); m.dispose(); }); },
  };
}
