// Smoke, steam, fire, sparks, glass, dust and tyre marks. Two draw calls for particles, one for marks.
const VERT = `attribute vec3 c; attribute vec4 k; attribute vec4 col; varying vec2 u; varying vec4 v; varying float s;
void main(){ u=uv; v=col; s=k.z; float a=k.y; vec4 m=modelViewMatrix*vec4(c,1.); vec2 p=position.xy*k.x; m.xy+=mat2(cos(a),sin(a),-sin(a),cos(a))*p; gl_Position=projectionMatrix*m; }`;
const FRAG = `uniform sampler2D map; varying vec2 u; varying vec4 v; varying float s;
void main(){ float a; if(s>.5){ float r=length(u-.5)*2.; a=1.-smoothstep(.55,1.,r);} else a=texture2D(map,u).r; gl_FragColor=vec4(v.rgb,v.a*a); if(gl_FragColor.a<.004)discard;
#include <tonemapping_fragment>
#include <colorspace_fragment>
}`;

function puff(THREE) {
  const n = 128, c = document.createElement('canvas'); c.width = c.height = n; const g = c.getContext('2d'), I = g.createImageData(n, n);
  const h = (x, y) => { const s = Math.sin(x * 127.1 + y * 311.7) * 43758.5453; return s - Math.floor(s); };
  const N = (x, y) => { const i = Math.floor(x), j = Math.floor(y); let u = x - i, v = y - j; u *= u * (3 - 2 * u); v *= v * (3 - 2 * v); return (h(i, j) * (1 - u) + h(i + 1, j) * u) * (1 - v) + (h(i, j + 1) * (1 - u) + h(i + 1, j + 1) * u) * v; };
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) { const r = Math.hypot(x - n / 2, y - n / 2) / (n / 2), f = N(x / 18, y / 18) * .55 + N(x / 9, y / 9) * .3 + N(x / 4, y / 4) * .15, a = Math.max(0, 1 - r * r) ** 1.4 * Math.min(1, Math.max(0, f * 2.1 - .35 - r * .35)); const o = (y * n + x) * 4; I.data[o] = I.data[o + 1] = I.data[o + 2] = a * 255; I.data[o + 3] = 255; }
  g.putImageData(I, 0, 0); return new THREE.CanvasTexture(c);
}

export function createEffects({ THREE, scene, max = 420 }) {
  const map = puff(THREE), layer = (blending, order) => {
    const g = new THREE.InstancedBufferGeometry(); const q = new THREE.PlaneGeometry(1, 1); g.index = q.index; g.setAttribute('position', q.attributes.position); g.setAttribute('uv', q.attributes.uv);
    const at = (n) => { const a = new THREE.InstancedBufferAttribute(new Float32Array(max * n), n); a.setUsage(THREE.DynamicDrawUsage); return a; };
    g.setAttribute('c', at(3)); g.setAttribute('k', at(4)); g.setAttribute('col', at(4)); g.instanceCount = 0;
    const m = new THREE.Mesh(g, new THREE.ShaderMaterial({ uniforms: { map: { value: map } }, vertexShader: VERT, fragmentShader: FRAG, transparent: true, depthWrite: false, blending })); m.frustumCulled = false; m.renderOrder = order; scene.add(m); return { g, m, list: [] };
  };
  const soft = layer(THREE.NormalBlending, 5), glow = layer(THREE.AdditiveBlending, 6), R = (a = 1) => (Math.random() * 2 - 1) * a;
  const put = (L, o) => { if (L.list.length >= max) L.list.shift(); L.list.push(Object.assign({ x: 0, y: 0, z: 0, vx: 0, vy: 0, vz: 0, size: .3, grow: 1, life: 1, age: 0, a: .5, r: 1, g: 1, b: 1, rot: Math.random() * 6.28, spin: R(1), drag: 1, lift: 0, fall: 0, dot: 0, floor: null }, o)); };
  const kinds = {
    steam: (p, v, s = 1) => put(soft, { x: p[0] + R(.25), y: p[1], z: p[2] + R(.15), vx: v[0] * .5 + R(.3), vy: 1 + Math.random(), vz: v[2] * .5 + R(.3), size: .25, grow: 1.5, life: 1.3, a: .30 * s, r: .86, g: .88, b: .9, lift: .6 }),
    smoke: (p, v, dark = .5) => { const c = .30 - .27 * dark; put(soft, { x: p[0] + R(.22), y: p[1], z: p[2] + R(.2), vx: v[0] * .4 + R(.4), vy: 1.3 + Math.random(), vz: v[2] * .4 + R(.4), size: .45, grow: 1.9, life: 2.6 + dark * 1.6, a: .34 + .36 * dark, r: c, g: c, b: c * 1.03, lift: .9 }); },
    haze: (p, v, s = 1) => put(soft, { x: p[0], y: p[1], z: p[2], vx: v[0] + R(.15), vy: v[1] + .1 + R(.1), vz: v[2] + R(.15), size: .09, grow: .55, life: .9 + .5 * s, a: .05 + .15 * s, r: .62, g: .66, b: .74, lift: .15, drag: 2.2 }),
    fire: (p, v, s = 1) => put(glow, { x: p[0] + R(.42 * s), y: p[1] + R(.05), z: p[2] + R(.36 * s), vx: v[0] * .5 + R(.35), vy: 1.6 + 1.6 * Math.random(), vz: v[2] * .5 + R(.35), size: .55 * s, grow: -.35, life: .45 + .4 * Math.random(), a: .8, r: 1.0, g: .22 + .16 * Math.random(), b: .025, lift: 2.4, hot: 1 }),
    tyre: (p, v, s) => put(soft, { x: p[0] + R(.1), y: p[1] + .1, z: p[2] + R(.1), vx: v[0] * .18 + R(.5), vy: .4 + .5 * Math.random(), vz: v[2] * .18 + R(.5), size: .35, grow: 2.3, life: 1.1 + s, a: .10 + .24 * s, r: .80, g: .80, b: .82, lift: .25 }),
    dust: (p, v, s) => put(soft, { x: p[0] + R(.15), y: p[1] + .1, z: p[2] + R(.15), vx: v[0] * .25 + R(.6), vy: .5 + Math.random() * .8, vz: v[2] * .25 + R(.6), size: .4, grow: 2.2, life: 1.6, a: .10 + .22 * s, r: .55, g: .45, b: .33, lift: .1 }),
    spark: (p, v, n) => put(glow, { x: p[0], y: p[1], z: p[2], vx: v[0] * .6 + n[0] * 3 + R(3), vy: 1 + 3 * Math.random(), vz: v[2] * .6 + n[2] * 3 + R(3), size: .035, grow: 0, life: .35 + .5 * Math.random(), a: 1, r: 1.6, g: .85, b: .3, fall: 9.8, dot: 1, drag: .5 }),
    shard: (p, v) => put(soft, { x: p[0] + R(.4), y: p[1] + R(.2), z: p[2] + R(.4), vx: v[0] * .7 + R(2.5), vy: Math.random() * 3, vz: v[2] * .7 + R(2.5), size: .02 + .03 * Math.random(), grow: 0, life: 1.6, a: .85, r: .72, g: .84, b: .84, fall: 9.8, dot: 1, drag: .3, floor: p[1] - .9 }),
    chip: (p, v, c) => put(soft, { x: p[0] + R(.3), y: p[1] + R(.2), z: p[2] + R(.3), vx: v[0] * .5 + R(3), vy: 1 + Math.random() * 3, vz: v[2] * .5 + R(3), size: .03 + .06 * Math.random(), grow: 0, life: 1.8, a: 1, r: c, g: c, b: c, fall: 9.8, dot: 1, drag: .3, floor: 0 }),
  };
  // tyre marks
  const M = 1400, mg = new THREE.BufferGeometry(), mp = new Float32Array(M * 12), mc = new Float32Array(M * 16), mi = new Uint32Array(M * 6);
  for (let i = 0; i < M; i++) mi.set([0, 1, 2, 2, 1, 3].map((v) => v + i * 4), i * 6);
  mg.setAttribute('position', new THREE.BufferAttribute(mp, 3)); mg.setAttribute('color', new THREE.BufferAttribute(mc, 4)); mg.setIndex(new THREE.BufferAttribute(mi, 1));
  const marks = new THREE.Mesh(mg, new THREE.MeshBasicMaterial({ vertexColors: true, transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -3, polygonOffsetUnits: -3 })); marks.frustumCulled = false; marks.renderOrder = 1; scene.add(marks);
  let mk = 0; const last = {};
  function mark(id, x, y, z, sx, sz, w, a, dirt) { // side vector sx,sz
    const e = [x - sx * w, y + .012, z - sz * w, x + sx * w, y + .012, z + sz * w], l = last[id];
    if (a < .03) { last[id] = null; return; }
    if (!l) { last[id] = { e, a, x, z }; return; }
    if ((x - l.x) ** 2 + (z - l.z) ** 2 < .05) return;
    if ((x - l.x) ** 2 + (z - l.z) ** 2 < 9) { const i = mk++ % M, c = dirt ? [.13, .09, .05] : [.012, .012, .014]; mp.set([...l.e, ...e], i * 12); mc.set([...c, l.a, ...c, l.a, ...c, a, ...c, a], i * 16); mg.attributes.position.addUpdateRange(i * 12, 12); mg.attributes.color.addUpdateRange(i * 16, 16); mg.attributes.position.needsUpdate = mg.attributes.color.needsUpdate = true; }
    last[id] = { e, a, x, z };
  }
  marks.onAfterRender = () => { mg.attributes.position.clearUpdateRanges(); mg.attributes.color.clearUpdateRanges(); };
  function update(dt) {
    for (const L of [soft, glow]) {
      const A = L.list; let n = 0; const c = L.g.attributes.c.array, k = L.g.attributes.k.array, col = L.g.attributes.col.array;
      for (let i = 0; i < A.length; i++) {
        const p = A[i]; p.age += dt; if (p.age >= p.life) continue; A[n] = p;
        const d = Math.exp(-p.drag * dt); p.vx *= d; p.vz *= d; p.vy = p.vy * d + (p.lift - p.fall) * dt; p.x += p.vx * dt; p.y += p.vy * dt; p.z += p.vz * dt; if (p.floor !== null && p.y < p.floor + .02) { p.y = p.floor + .02; p.vy *= -.3; p.vx *= .5; p.vz *= .5; }
        p.size = Math.max(.01, p.size + p.grow * dt); p.rot += p.spin * dt; const t = p.age / p.life;
        c[n * 3] = p.x; c[n * 3 + 1] = p.y; c[n * 3 + 2] = p.z; k[n * 4] = p.size; k[n * 4 + 1] = p.rot; k[n * 4 + 2] = p.dot;
        col[n * 4] = p.r * (p.hot ? 1.7 : 1); col[n * 4 + 1] = p.g * (p.hot ? 1.5 * (1 - t * .6) : 1); col[n * 4 + 2] = p.b; col[n * 4 + 3] = p.a * (p.dot ? 1 - t * t : Math.min(1, t * 9) * (1 - t)); n++;
      }
      A.length = n; L.g.instanceCount = n; L.m.visible = n > 0; for (const a of ['c', 'k', 'col']) L.g.attributes[a].needsUpdate = true;
    }
  }
  return { emit: (k, ...a) => kinds[k](...a), mark, update, clearMarks() { mc.fill(0); mg.attributes.color.needsUpdate = true; mg.attributes.color.clearUpdateRanges(); mg.attributes.position.clearUpdateRanges(); }, dispose() { scene.remove(soft.m, glow.m, marks); soft.g.dispose(); glow.g.dispose(); mg.dispose(); map.dispose(); } };
}
