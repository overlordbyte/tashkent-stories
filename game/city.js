// Tashkent city streamer. Metres, Y up, x = east, z = south, origin = Amir Temur square.
// createCity({THREE, scene, base, radius, shadows, GLTFLoader}) -> see the returned object at the bottom.

const WALLS = {
  0: ['#efe6d3', '#e6d8bd', '#f3eee2', '#d9c7a6', '#e9dccb', '#dfd3c4', '#c98f6b'],
  1: ['#e8dfcf', '#dcd3c3', '#e9e2d6', '#d8cbb4', '#cfd6d8', '#ead9c0'],
  2: ['#efe5d0', '#e3d5bb', '#f1ead9', '#d9d9d2'],
  3: ['#7fb0c9', '#8fbccb', '#6f9dbb', '#a3c3cc', '#88a9c4'],
  4: ['#f1e8d6', '#e7d6b8', '#f4f0e6', '#d8bf9b', '#e8e2da'],
  5: ['#c9ced0', '#b9c4c9', '#d6d0c3', '#a9b8bd'],
  7: ['#e3cda4', '#dcc497'], 8: ['#e8dcc2'],
};
const ROOFS = {
  0: ['#a65a41', '#8f9a9e', '#7d8f95', '#b7704f', '#96a3a4', '#9b4f3d', '#6f8a86'],
  1: ['#8f8b84', '#9b958b'], 2: ['#928d85', '#a09a8f'], 3: ['#6d7b83', '#58666e'],
  4: ['#a39c90', '#8c949a', '#a8664c'], 5: ['#8fa0a8', '#aab3b5', '#7c98a4'], 7: ['#c9b48b'], 8: ['#cfc3a8'],
};
const LAYER = { 0: 1, 1: 2, 2: 3, 3: 4, 4: 5, 5: 6, 7: 7, 8: 7 };
const AREA = ['#7f9a4e', '#64853f', '#4f9a55', '#b9ad6c', '#cfc4ae', '#8d8b88', '#2f8f9d', '#b5aa97', '#8a9a62', '#d3bd8c'];
const ORDER = [3, 7, 0, 8, 1, 9, 4, 5, 2];
const ROAD = { '-1': '#7d7468', 0: '#c5baa4', 1: '#7b7974', 2: '#68676a', 3: '#5c5c60', 4: '#55565a', 5: '#505156', 6: '#4c4d53' };

export const TIMES = {
  day: { top: '#2f78c4', low: '#cfe3ee', sun: '#fff1d6', sunI: 2.7, hemi: '#cfe2ff', gnd: '#b09a75', hemiI: 1.25, dir: [0.55, 0.72, 0.42], night: 0 },
  evening: { top: '#3b5a94', low: '#f4b183', sun: '#ffb066', sunI: 2.5, hemi: '#bfb7dc', gnd: '#b08a74', hemiI: 1.5, dir: [-0.86, 0.26, 0.3], night: 0.4 },
  night: { top: '#070d22', low: '#26335a', sun: '#93aef0', sunI: 0.9, hemi: '#6f88cc', gnd: '#5a4c52', hemiI: 1.1, dir: [0.4, 0.7, -0.5], night: 1 },
};

export function createCity({ THREE, scene, base = './', radius = 1800, shadows = true, GLTFLoader = null }) {
  const col = {};
  const rgb = (h) => (col[h] ||= new THREE.Color(h).toArray().map((v) => Math.round(v * 255))); // linear
  const pick = (a, s) => a[s % a.length];
  const uni = { night: { value: 0 }, time: { value: 0 } };
  const root = new THREE.Group();
  scene.add(root);

  // ---------- textures
  function canvas(n, draw) {
    const c = document.createElement('canvas');
    c.width = c.height = n;
    draw(c.getContext('2d', { willReadFrequently: true }), n);
    return c;
  }
  let sd = 5;
  const rnd = () => ((sd = (sd * 16807) % 2147483647) / 2147483647);

  // Facades: every layer holds 4 bays x 4 floors (12.8 m x 12.4 m). Alpha marks window glass.
  const N = 256, B = 64;
  const facades = [
    () => {},
    (g, win) => { for (let y = 0; y < 4; y++) for (let x = 0; x < 4; x += 2) { g.fillStyle = '#fff'; g.fillRect(x * B + 18, y * B + 14, 32, 32); win(x * B + 21, y * B + 17, 12, 26); win(x * B + 35, y * B + 17, 12, 26); } },
    (g, win) => {
      for (let y = 0; y < 4; y++) for (let x = 0; x < 4; x++) {
        g.strokeStyle = 'rgba(70,60,50,.4)'; g.strokeRect(x * B + 0.5, y * B + 0.5, B, B);
        win(x * B + 14, y * B + 13, 36, 30);
        g.fillStyle = '#f7f4ec'; g.fillRect(x * B + 31, y * B + 13, 3, 30);
        if (x % 2) { g.fillStyle = 'rgba(120,110,98,.95)'; g.fillRect(x * B + 6, y * B + 36, 52, 20); g.fillStyle = 'rgba(245,240,228,1)'; g.fillRect(x * B + 8, y * B + 37, 48, 16); }
      }
    },
    (g, win) => { // panjara: the lattice sun screens of Tashkent blocks
      for (let y = 0; y < 4; y++) for (let x = 0; x < 4; x++) {
        const X = x * B, Y = y * B;
        win(X + 8, Y + 8, 48, 42);
        if (x % 2 === 0) {
          g.strokeStyle = '#fbf6e9'; g.lineWidth = 3;
          for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++) {
            const a = X + 16 + i * 16, b = Y + 15 + j * 14;
            g.beginPath(); g.moveTo(a, b - 8); g.lineTo(a + 8, b); g.lineTo(a, b + 8); g.lineTo(a - 8, b); g.closePath(); g.stroke();
          }
          g.strokeRect(X + 7, Y + 7, 50, 44); g.lineWidth = 1;
        }
        g.fillStyle = 'rgba(90,75,60,.35)'; g.fillRect(X, Y + 60, B, 3);
      }
    },
    (g, win) => { g.fillStyle = '#e8f2f4'; g.fillRect(0, 0, N, N); for (let y = 0; y < 8; y++) for (let x = 0; x < 8; x++) win(x * 32 + 2, y * 32 + 2, 29, y % 2 ? 21 : 29, 0.8 + rnd() * 0.4, 1); },
    (g, win) => { for (let y = 0; y < 4; y++) for (let x = 0; x < 4; x++) { const X = x * B, Y = y * B; g.fillStyle = '#fffaf0'; g.fillRect(X + 15, Y + 6, 34, 50); win(X + 19, Y + 10, 26, 42); g.fillStyle = 'rgba(110,90,70,.3)'; g.fillRect(X, Y + 60, B, 3); } },
    (g, win) => { for (let x = 0; x < N; x += 8) { g.fillStyle = 'rgba(60,70,80,.16)'; g.fillRect(x, 0, 3, N); } for (let x = 0; x < 4; x++) for (let y = 0; y < 4; y += 2) win(x * B + 6, y * B + 10, 52, 16); },
    (g, win) => {
      for (let y = 0; y < N; y += 8) { g.fillStyle = `rgba(120,80,40,${0.08 + rnd() * 0.1})`; g.fillRect(0, y, N, 4); }
      for (let x = 0; x < 4; x++) for (let y = 0; y < 2; y++) {
        const X = x * B + 32, Y = y * 128;
        g.fillStyle = '#1f8f9c'; g.beginPath(); g.moveTo(X - 24, Y + 118); g.lineTo(X - 24, Y + 48); g.quadraticCurveTo(X - 20, Y + 24, X, Y + 12); g.quadraticCurveTo(X + 20, Y + 24, X + 24, Y + 48); g.lineTo(X + 24, Y + 118); g.fill();
        g.fillStyle = '#f3e6c8'; g.beginPath(); g.moveTo(X - 18, Y + 118); g.lineTo(X - 18, Y + 52); g.quadraticCurveTo(X - 14, Y + 32, X, Y + 22); g.quadraticCurveTo(X + 14, Y + 32, X + 18, Y + 52); g.lineTo(X + 18, Y + 118); g.fill();
        win(X - 9, Y + 58, 18, 50);
      }
    },
  ];
  const px = new Uint8Array(N * N * 4 * facades.length);
  facades.forEach((f, i) => {
    const wins = [];
    const c = canvas(N, (g) => {
      g.fillStyle = '#f4f0ea'; g.fillRect(0, 0, N, N);
      for (let k = 0; k < 500; k++) { g.fillStyle = `rgba(110,90,70,${rnd() * 0.07})`; g.fillRect(rnd() * N, rnd() * N, 4 + rnd() * 26, 2 + rnd() * 12); }
      f(g, (x, y, w, h, t = 1, glass = 0) => {
        const s = g.createLinearGradient(x, y, x + w * 0.6, y + h);
        const m = (v) => Math.min(255, Math.round(v * t));
        if (glass) { s.addColorStop(0, `rgb(${m(205)},${m(222)},${m(232)})`); s.addColorStop(1, `rgb(${m(120)},${m(150)},${m(172)})`); }
        else { s.addColorStop(0, `rgb(${m(118)},${m(146)},${m(162)})`); s.addColorStop(1, `rgb(${m(44)},${m(58)},${m(72)})`); }
        g.fillStyle = s; g.fillRect(x, y, w, h); wins.push([x, y, w, h]);
      });
    });
    const d = c.getContext('2d').getImageData(0, 0, N, N).data;
    const mask = new Uint8Array(N * N);
    for (const [x, y, w, h] of wins) for (let b = y | 0; b < Math.min(N, y + h); b++) mask.fill(255, b * N + (x | 0), b * N + Math.min(N, (x + w) | 0));
    for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) { // flip so that v = 0 is the ground
      const s = (y * N + x) * 4, o = (i * N * N + (N - 1 - y) * N + x) * 4;
      px[o] = d[s]; px[o + 1] = d[s + 1]; px[o + 2] = d[s + 2]; px[o + 3] = mask[y * N + x];
    }
  });
  const facTex = new THREE.DataArrayTexture(px, N, N, facades.length);
  Object.assign(facTex, { format: THREE.RGBAFormat, colorSpace: THREE.SRGBColorSpace, wrapS: THREE.RepeatWrapping, wrapT: THREE.RepeatWrapping, magFilter: THREE.LinearFilter, minFilter: THREE.LinearMipmapLinearFilter, generateMipmaps: true, anisotropy: 4, needsUpdate: true });

  const noise = new THREE.CanvasTexture(canvas(256, (g, n) => {
    g.fillStyle = '#808080'; g.fillRect(0, 0, n, n);
    for (let k = 0; k < 9000; k++) {
      const big = k < 260, r = big ? 10 + rnd() * 26 : 0.6 + rnd() * 1.6, x = rnd() * n, y = rnd() * n;
      g.fillStyle = `rgba(${rnd() < 0.5 ? '0,0,0' : '255,255,255'},${big ? 0.05 : 0.16})`;
      for (const a of [-n, 0, n]) for (const b of [-n, 0, n]) { if (x + a + r < 0 || x + a - r > n || y + b + r < 0 || y + b - r > n) continue; g.beginPath(); g.arc(x + a, y + b, r, 0, 7); g.fill(); }
    }
  }));
  noise.wrapS = noise.wrapT = THREE.RepeatWrapping; noise.anisotropy = 8;

  // ---------- materials
  const bMat = new THREE.MeshLambertMaterial({ vertexColors: true });
  bMat.onBeforeCompile = (s) => {
    s.uniforms.fac = { value: facTex }; s.uniforms.night = uni.night;
    s.vertexShader = s.vertexShader.replace('#include <common>', '#include <common>\nattribute vec3 tuv; varying vec3 vT; varying float vY;')
      .replace('#include <begin_vertex>', '#include <begin_vertex>\nvT = tuv; vY = position.y;');
    s.fragmentShader = s.fragmentShader.replace('#include <common>', `#include <common>
      precision highp sampler2DArray; uniform sampler2DArray fac; uniform float night; varying vec3 vT; varying float vY;
      float h21(vec2 p){ p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }`)
      .replace('#include <map_fragment>', `vec4 fx = texture(fac, vec3(vT.xy, floor(vT.z + .5)));
      diffuseColor.rgb *= fx.rgb * mix(.8, 1., smoothstep(0., 3.5, vY));`)
      .replace('#include <emissivemap_fragment>', `vec2 cell = floor(vT.xy * 4.); float rr = h21(cell + floor(vT.z + .5) * 7.);
      totalEmissiveRadiance += fx.a * night * step(vT.z > 3.5 && vT.z < 4.5 ? .74 : .56, rr) * mix(vec3(1., .62, .28), vec3(.8, .88, 1.), step(.9, rr)) * (.45 + .6 * fract(rr * 17.));`);
  };
  const flat = (order, opt = {}) => {
    const m = new THREE.MeshLambertMaterial({ vertexColors: true, depthWrite: false, ...opt });
    m.onBeforeCompile = (s) => {
      s.uniforms.noi = { value: noise }; s.uniforms.time = uni.time;
      s.vertexShader = s.vertexShader.replace('#include <common>', '#include <common>\nvarying vec2 vW;').replace('#include <begin_vertex>', '#include <begin_vertex>\nvW = (modelMatrix * vec4(position, 1.)).xz;');
      s.fragmentShader = s.fragmentShader.replace('#include <common>', '#include <common>\nuniform sampler2D noi; uniform float time; varying vec2 vW;')
        .replace('#include <map_fragment>', order === 2
          ? `float a = texture2D(noi, vW * .021 + time * vec2(.012, .007)).r, b = texture2D(noi, vW * .017 - time * vec2(.009, .011)).r;
             diffuseColor.rgb *= .8 + (a + b) * .25; diffuseColor.rgb += smoothstep(.12, .22, a * b - .12) * .28;`
          : `float n1 = texture2D(noi, vW * .13).r, n2 = texture2D(noi, vW * .009).r; diffuseColor.rgb *= .62 + n1 * .38 + n2 * .38;`);
    };
    m.customProgramCacheKey = () => 'flat' + (order === 2);
    m.userData.order = order;
    return m;
  };
  const mGround = flat(0, { vertexColors: false, color: '#b8ab8c' }), mArea = flat(1), mWater = flat(2), mRoad = flat(3);
  const mDeck = flat(4, { depthWrite: true, side: THREE.DoubleSide });
  const mDeckLine = new THREE.MeshLambertMaterial({ vertexColors: true, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -6 });
  const mTree = new THREE.MeshLambertMaterial({ vertexColors: true });
  const mLamp = new THREE.MeshLambertMaterial({ color: '#59636b' });
  const mBulb = new THREE.MeshBasicMaterial({ color: '#fff' });
  const mGlow = new THREE.MeshBasicMaterial({ color: '#ffb45e', transparent: true, depthWrite: false, blending: THREE.AdditiveBlending, opacity: 0,
    map: new THREE.CanvasTexture(canvas(64, (g) => { const r = g.createRadialGradient(32, 32, 0, 32, 32, 32); r.addColorStop(0, '#999'); r.addColorStop(0.4, '#444'); r.addColorStop(1, '#000'); g.fillStyle = r; g.fillRect(0, 0, 64, 64); })) });

  // ---------- geometry buffer
  class Buf {
    constructor(uv) { this.p = []; this.n = []; this.c = []; this.t = uv ? [] : null; this.i = []; this.v = 0; }
    add(x, y, z, nx, ny, nz, c, u = 0, w = 0, l = 0) { this.p.push(x, y, z); this.n.push(nx * 127, ny * 127, nz * 127); this.c.push(c[0], c[1], c[2]); if (this.t) this.t.push(u, w, l); return this.v++; }
    tri(a, b, c) { this.i.push(a, b, c); }
    quad(a, b, c, d) { this.i.push(a, b, c, a, c, d); }
    mesh(mat, parent) {
      if (!this.i.length) return null;
      const g = new THREE.BufferGeometry();
      g.setAttribute('position', new THREE.Float32BufferAttribute(this.p, 3));
      g.setAttribute('normal', new THREE.BufferAttribute(new Int8Array(this.n), 3, true));
      g.setAttribute('color', new THREE.BufferAttribute(new Uint8Array(this.c), 3, true));
      if (this.t) g.setAttribute('tuv', new THREE.Float32BufferAttribute(this.t, 3));
      g.setIndex(this.i);
      const m = new THREE.Mesh(g, mat); m.matrixAutoUpdate = false; m.receiveShadow = true;
      if (mat.userData.order !== undefined && mat.userData.order < 4) m.renderOrder = mat.userData.order - 10;
      parent.add(m); return m;
    }
  }
  const area2 = (r) => { let a = 0; for (let i = 0, n = r.length; i < n; i++) { const p = r[i], q = r[(i + 1) % n]; a += p[0] * q[1] - q[0] * p[1]; } return a; };
  const ring = (f) => { const r = []; for (let i = 0; i < f.length; i += 2) r.push([f[i] / 10, f[i + 1] / 10]); return r; };
  const V2 = (r) => r.map((p) => new THREE.Vector2(p[0], p[1]));
  function cap(buf, rings, y, c, layer = 0) {
    const tris = THREE.ShapeUtils.triangulateShape(V2(rings[0]), rings.slice(1).map(V2)), all = rings.flat(), o = buf.v;
    for (const p of all) buf.add(p[0], y, p[1], 0, 1, 0, c, p[0] / 14, p[1] / 14, layer);
    for (const [a, b, d] of tris) { const A = all[a], Bb = all[b], C = all[d]; (Bb[0] - A[0]) * (C[1] - A[1]) - (Bb[1] - A[1]) * (C[0] - A[0]) > 0 ? buf.tri(o + a, o + d, o + b) : buf.tri(o + a, o + b, o + d); }
  }
  function dome(buf, cx, cz, r, y, h, c1, c2, seg = 20) {
    const K = 7, o = buf.v;
    for (let k = 0; k <= K; k++) for (let s = 0; s <= seg; s++) {
      const a = (k / K) * Math.PI / 2, b = (s / seg) * Math.PI * 2, rr = Math.cos(a) * r * (1 + 0.06 * Math.sin(a * 2));
      const nx = Math.cos(a) * Math.cos(b), nz = Math.cos(a) * Math.sin(b);
      buf.add(cx + rr * Math.cos(b), y + Math.sin(a) * h, cz + rr * Math.sin(b), nx, Math.sin(a), nz, s % 2 ? c1 : c2);
    }
    for (let k = 0; k < K; k++) for (let s = 0; s < seg; s++) { const a = o + k * (seg + 1) + s, b = a + seg + 1; buf.quad(a, b, b + 1, a + 1); }
  }

  // ---------- buildings
  function building(buf, b, tile) {
    const [k, hd, s] = b, H = hd / 10, rings = b.slice(3).map(ring);
    if (area2(rings[0]) < 0) rings[0].reverse();
    for (let i = 1; i < rings.length; i++) if (area2(rings[i]) > 0) rings[i].reverse();
    const wall = rgb(pick(WALLS[k], s)), roof = rgb(pick(ROOFS[k], s >> 1)), lay = LAYER[k];
    for (const r of rings) for (let i = 0; i < r.length; i++) {
      const p = r[i], q = r[(i + 1) % r.length], dx = q[0] - p[0], dz = q[1] - p[1], L = Math.hypot(dx, dz);
      if (L < 0.05) continue;
      const nx = dz / L, nz = -dx / L, bays = Math.round(L / 3.2), l = bays && H > 2.8 ? lay : 0;
      const u0 = ((s * 3 + i * 5) % 32), u1 = u0 + Math.max(bays, 1) / 4, v1 = Math.max(1, Math.round(H / 3.1)) / 4;
      const a = buf.add(p[0], 0, p[1], nx, 0, nz, wall, u0, 0, l), bb = buf.add(q[0], 0, q[1], nx, 0, nz, wall, u1, 0, l);
      const c = buf.add(q[0], H, q[1], nx, 0, nz, wall, u1, v1, l), d = buf.add(p[0], H, p[1], nx, 0, nz, wall, u0, v1, l);
      buf.i.push(a, d, c, a, c, bb);
      edge(tile, p[0], p[1], q[0], q[1], H);
    }
    const r = rings[0];
    if (k === 0 && r.length === 4 && H < 9) { // hipped roof
      const d01 = Math.hypot(r[1][0] - r[0][0], r[1][1] - r[0][1]), d12 = Math.hypot(r[2][0] - r[1][0], r[2][1] - r[1][1]);
      const q = d01 >= d12 ? r : [r[1], r[2], r[3], r[0]], W = Math.min(d01, d12), L = Math.max(d01, d12), t = Math.min(0.5, W / 2 / L), top = H + W * 0.22;
      const mid = (a, b2, f) => [a[0] + (b2[0] - a[0]) * f, a[1] + (b2[1] - a[1]) * f];
      const e1 = mid(q[0], q[3], 0.5), e2 = mid(q[1], q[2], 0.5), r1 = mid(e1, e2, t), r2 = mid(e1, e2, 1 - t);
      const face = (pts) => {
        const [A, Bb, C] = pts, ux = Bb[0] - A[0], uy = Bb[2] - A[2], uz = Bb[1] - A[1], vx = C[0] - A[0], vy = C[2] - A[2], vz = C[1] - A[1];
        let nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx; const f = ny < 0, m = (Math.hypot(nx, ny, nz) || 1) * (f ? -1 : 1);
        const ids = pts.map((p) => buf.add(p[0], p[2], p[1], nx / m, ny / m, nz / m, roof));
        for (let i = 2; i < ids.length; i++) f ? buf.tri(ids[0], ids[i], ids[i - 1]) : buf.tri(ids[0], ids[i - 1], ids[i]);
      };
      const P = (p, y) => [p[0], p[1], y];
      face([P(q[0], H), P(q[1], H), P(r2, top), P(r1, top)]); face([P(q[2], H), P(q[3], H), P(r1, top), P(r2, top)]);
      face([P(q[1], H), P(q[2], H), P(r2, top)]); face([P(q[3], H), P(q[0], H), P(r1, top)]);
    } else cap(buf, rings, H, roof);
    if (k === 7 || k === 8) {
      let cx = 0, cz = 0; for (const p of r) { cx += p[0] / r.length; cz += p[1] / r.length; }
      const A = Math.abs(area2(r)) / 2;
      if (k === 8) dome(buf, cx, cz, Math.sqrt(A / Math.PI) * 0.97, H, 26, rgb('#1a94a6'), rgb('#5fc4c4'), 48);
      else if (A > 140 && rings.length === 1) { const R = Math.min(9, Math.sqrt(A) * 0.22); dome(buf, cx, cz, R, H, R * 1.15, rgb('#1590a0'), rgb('#36aeb6')); }
    }
  }
  const G1 = 30, G2 = 60;
  const put = (map, G, x0, z0, x1, z1, pad, rec) => {
    for (let i = Math.floor((Math.min(x0, x1) - pad) / G); i <= Math.floor((Math.max(x0, x1) + pad) / G); i++)
      for (let j = Math.floor((Math.min(z0, z1) - pad) / G); j <= Math.floor((Math.max(z0, z1) + pad) / G); j++) { const k = i * 100003 + j; let a = map.get(k); if (!a) map.set(k, (a = [])); a.push(rec); }
  };
  const edge = (t, ax, az, bx, bz, H) => { ax += t.X; bx += t.X; az += t.Z; bz += t.Z; put(t.walls, G1, ax, az, bx, bz, 3, [ax, az, bx, bz, H]); };

  // ---------- roads
  function ribbon(buf, P, off, w, c, y = 0) { // P: [x, z, h]; off: lateral offset
    const n = P.length; let pa = -1, pb = -1;
    for (let i = 0; i < n; i++) {
      const a = P[Math.max(i - 1, 0)], b = P[Math.min(i + 1, n - 1)], p = P[i];
      let ax = p[0] - a[0], az = p[1] - a[1], bx = b[0] - p[0], bz = b[1] - p[1]; const la = Math.hypot(ax, az), lb = Math.hypot(bx, bz);
      if (la > 0) { ax /= la; az /= la; } if (lb > 0) { bx /= lb; bz /= lb; }
      if (!la) { ax = bx; az = bz; } if (!lb) { bx = ax; bz = az; }
      let tx = ax + bx, tz = az + bz; const lt = Math.hypot(tx, tz) || 1; tx /= lt; tz /= lt;
      const m = 1 / Math.max(0.5, tx * ax + tz * az), nx = -tz * m, nz = tx * m, h = Math.abs(p[2]) + y;
      const l = buf.add(p[0] + nx * (off - w / 2), h, p[1] + nz * (off - w / 2), 0, 1, 0, c), r = buf.add(p[0] + nx * (off + w / 2), h, p[1] + nz * (off + w / 2), 0, 1, 0, c);
      if (i) buf.i.push(pa, r, l, pa, pb, r); // faces up
      pa = l; pb = r;
    }
  }
  function disc(buf, p, r, c) { const o = buf.add(p[0], Math.abs(p[2]), p[1], 0, 1, 0, c); for (let i = 0; i < 10; i++) { const a = (i / 10) * 6.2832; buf.add(p[0] + Math.cos(a) * r, Math.abs(p[2]), p[1] + Math.sin(a) * r, 0, 1, 0, c); } for (let i = 0; i < 10; i++) buf.tri(o, o + 1 + ((i + 1) % 10), o + 1 + i); }
  const cutLine = (P, a, b) => { // part of a polyline between distances a and b
    const o = []; let s = 0;
    for (let i = 1; i < P.length; i++) {
      const p = P[i - 1], q = P[i], L = Math.hypot(q[0] - p[0], q[1] - p[1]), e = s + L;
      if (e > a && s < b && L > 0) { const f = (d) => { const t = (d - s) / L; return [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t, Math.abs(p[2]) + (Math.abs(q[2]) - Math.abs(p[2])) * t]; }; if (!o.length) o.push(f(Math.max(a, s))); o.push(f(Math.min(b, e))); }
      s = e;
    }
    return o;
  };
  const len = (P) => { let s = 0; for (let i = 1; i < P.length; i++) s += Math.hypot(P[i][0] - P[i - 1][0], P[i][1] - P[i - 1][1]); return s; };
  function marks(buf, P, r, y) {
    const [rank, wd, ow, tr] = r, w = wd / 10, L = len(P), a = tr & 1 ? 10 : 0, b = L - (tr & 2 ? 10 : 0), white = rgb('#e9e6de');
    if (rank < 3 || w < 6 || b - a < 6) return;
    const solid = (o) => ribbon(buf, cutLine(P, a, b), o, 0.16, white, y);
    const dash = (o) => { for (let s = a + 1; s + 3 < b; s += 9) { const q = cutLine(P, s, s + 3.4); if (q.length > 1) ribbon(buf, q, o, 0.15, white, y); } };
    const n = Math.max(1, Math.round(w / 3.4));
    if (ow) for (let i = 1; i < n; i++) dash(-w / 2 + (w / n) * i);
    else { if (rank >= 4) { solid(-0.17); solid(0.17); for (let i = 1; i < n / 2 - 0.4; i++) { dash((w / n) * i); dash((-w / n) * i); } } else dash(0); }
    if (rank >= 5) { solid(-w / 2 + 0.4); solid(w / 2 - 0.4); }
  }
  function sides(buf, P, w) { // concrete sides of ramps and bridges
    const c = rgb('#a9a59c'), c2 = rgb('#cfcabd');
    for (let i = 1; i < P.length; i++) {
      const p = P[i - 1], q = P[i], dx = q[0] - p[0], dz = q[1] - p[1], L = Math.hypot(dx, dz) || 1, nx = -dz / L, nz = dx / L, hp = Math.abs(p[2]), hq = Math.abs(q[2]), br = p[2] < 0 && q[2] < 0;
      if (hp < 0.5 && hq < 0.5) continue;
      for (const s of [-1, 1]) {
        const o = (s * w) / 2, X = nx * s, Z = nz * s, y0 = br ? hp - 1.1 : 0, y1 = br ? hq - 1.1 : 0;
        const f = (a, b, d, e, cc) => { const A = buf.add(p[0] + nx * o, a, p[1] + nz * o, X, 0, Z, cc), Bb = buf.add(q[0] + nx * o, b, q[1] + nz * o, X, 0, Z, cc), C = buf.add(q[0] + nx * o, d, q[1] + nz * o, X, 0, Z, cc), D = buf.add(p[0] + nx * o, e, p[1] + nz * o, X, 0, Z, cc); buf.quad(A, Bb, C, D); };
        f(y0, y1, hq, hp, c); f(hp, hq, hq + 0.8, hp + 0.8, c2);
      }
      if (br && i % 3 === 1) { // pillar
        const o = 0.7, y = hp - 0.5; for (const [x, z, X, Z] of [[-o, -o, 0, -1], [o, -o, 1, 0], [o, o, 0, 1], [-o, o, -1, 0]]) { const ex = Z ? -Z * o * 2 : 0, ez = X ? X * o * 2 : 0, A = buf.add(p[0] + x, 0, p[1] + z, X, 0, Z, c), Bb = buf.add(p[0] + x + ex, 0, p[1] + z + ez, X, 0, Z, c), C = buf.add(p[0] + x + ex, y, p[1] + z + ez, X, 0, Z, c), D = buf.add(p[0] + x, y, p[1] + z, X, 0, Z, c); buf.quad(A, Bb, C, D); }
      }
    }
  }

  // ---------- trees and lamps
  function treeGeo(detail) {
    const b = new Buf(), leaf = ['#6d9a48', '#86ad56', '#5c8a42'].map(rgb), bark = rgb('#7d6a55');
    const add = (g, c, x, y, z, s) => { const q = g.index ? g.toNonIndexed() : g, P = q.attributes.position, NN = q.attributes.normal; for (let i = 0; i < P.count; i++) b.i.push(b.add(P.getX(i) * s + x, P.getY(i) * s * 0.86 + y, P.getZ(i) * s + z, NN.getX(i), NN.getY(i), NN.getZ(i), c)); };
    if (detail) {
      add(new THREE.CylinderGeometry(0.13, 0.22, 4, 5, 1, true).translate(0, 0, 0), bark, 0, 1.6, 0, 1);
      add(new THREE.IcosahedronGeometry(1, 1), leaf[0], 0, 5, 0, 2.3); add(new THREE.IcosahedronGeometry(1, 0), leaf[1], 1.1, 6.2, 0.5, 1.6); add(new THREE.IcosahedronGeometry(1, 0), leaf[2], -1.1, 4.4, -0.9, 1.6);
    } else add(new THREE.OctahedronGeometry(1, 0), leaf[0], 0, 4.6, 0, 3);
    const m = b.mesh(mTree, new THREE.Group()); return m.geometry;
  }
  const treeHi = treeGeo(true), treeLo = treeGeo(false);
  const poleGeo = new THREE.CylinderGeometry(0.07, 0.12, 8.4, 5).translate(0, 4.2, 0), bulbGeo = new THREE.BoxGeometry(1.5, 0.14, 0.35).translate(0, 8.4, 0), glowGeo = new THREE.PlaneGeometry(26, 26).rotateX(-Math.PI / 2);
  const M = new THREE.Matrix4(), Q = new THREE.Quaternion(), UP = new THREE.Vector3(0, 1, 0), S = new THREE.Vector3(), T = new THREE.Vector3(), C = new THREE.Color();
  function instances(geo, mat, pts, grp, fn) {
    if (!pts.length) return null;
    const m = new THREE.InstancedMesh(geo, mat, pts.length);
    pts.forEach((p, i) => fn(m, i, p)); m.computeBoundingSphere(); m.matrixAutoUpdate = false; grp.add(m); return m;
  }

  // ---------- tile build, split in steps so that frames stay smooth
  function* build(t, d) {
    const g = t.group, blocks = new Map();
    const areas = new Buf(), water = new Buf(), road = new Buf(), deck = new Buf(), dl = new Buf();
    const skip = (x, z) => models.some((m) => m.clear && Math.hypot(m.x - t.X - x, m.z - t.Z - z) < m.clear);
    d.a.sort((a, b) => ORDER.indexOf(a[0]) - ORDER.indexOf(b[0]));
    for (const a of d.a) cap(a[0] === 6 ? water : areas, a.slice(1).map(ring), 0, rgb(AREA[a[0]]));
    areas.mesh(mArea, g); water.mesh(mWater, g); yield;
    const R = d.r.map((r) => { const P = []; for (let i = 0; i < r[5].length; i += 3) P.push([r[5][i] / 10, r[5][i + 1] / 10, r[5][i + 2] / 10]); return { r, P, up: P.some((p) => p[2]) }; }).sort((a, b) => a.r[0] - b.r[0]);
    const walk = rgb('#b7ad9a');
    for (const { r, P, up } of R) if (!up && r[0] >= 3 && r[0] < 6) { ribbon(road, P, 0, r[1] / 10 + 5, walk); }
    yield;
    for (const { r, P, up } of R) {
      const w = r[1] / 10, c = rgb(ROAD[r[0]]), b = up ? deck : road;
      ribbon(b, P, 0, w, c); if (r[0] > 0) { disc(b, P[0], w / 2, c); disc(b, P[P.length - 1], w / 2, c); }
      if (up) sides(deck, P, w);
      if (r[0] < 0) for (const o of [-0.76, 0.76]) ribbon(road, P, o, 0.12, rgb('#d8d4cc'));
      if (r[0] > 0 || r[0] < 0) for (let i = 1; i < P.length; i++) { const p = P[i - 1], q = P[i], rec = [p[0] + t.X, p[1] + t.Z, Math.abs(p[2]), q[0] + t.X, q[1] + t.Z, Math.abs(q[2]), w, r[0], r[4], r[2]]; put(t.roads, G2, rec[0], rec[1], rec[3], rec[4], w / 2 + 12, rec); }
    }
    yield;
    for (const { r, P, up } of R) marks(up ? dl : road, P, r, up ? 0.02 : 0);
    const white = rgb('#efece4');
    for (const [x, z, ang, wd] of d.z) { const ca = Math.cos(ang), sa = Math.sin(ang), w = wd / 10; for (let o = -w / 2 + 0.5; o < w / 2 - 0.2; o += 1) { const X = x / 10 - sa * o, Z = z / 10 + ca * o; ribbon(road, [[X - ca * 1.7, Z - sa * 1.7, 0], [X + ca * 1.7, Z + sa * 1.7, 0]], 0, 0.5, white); } }
    road.mesh(mRoad, g); deck.mesh(mDeck, g); dl.mesh(mDeckLine, g); yield;

    const CH = 500, chunk = (x, z) => { const k = Math.floor(x / CH) + ',' + Math.floor(z / CH); let b = blocks.get(k); if (!b) blocks.set(k, (b = { buf: new Buf(true), trees: [] })); return b; };
    let n = 0;
    for (const b of d.b) { if (!skip(b[3][0] / 10, b[3][1] / 10)) building(chunk(b[3][0] / 10, b[3][1] / 10).buf, b, t); if (++n % 150 === 0) yield; }
    for (let i = 0; i < d.t.length; i += 2) { const x = d.t[i] / 10, z = d.t[i + 1] / 10; if (!skip(x, z)) chunk(x, z).trees.push([x, z, i]); }
    for (const b of blocks.values()) {
      const m = b.buf.mesh(bMat, g); if (m) m.castShadow = shadows; yield;
      const tm = instances(treeLo, mTree, b.trees, g, (o, i, [x, z, s]) => {
        const f = ((s * 7919) % 97) / 97, h = ((s * 104729) % 89) / 89, tall = f > 0.86;
        o.setMatrixAt(i, M.compose(T.set(x, 0, z), Q.setFromAxisAngle(UP, f * 6.3), tall ? S.set(0.55, 1.9 + h * 0.6, 0.55) : S.setScalar(0.75 + h * 0.65)));
        o.setColorAt(i, C.setHSL(0.2 + f * 0.09, 0.25, 0.74 + h * 0.2));
      });
      if (tm) { const c = tm.boundingSphere.center; t.trees.push({ m: tm, x: c.x + t.X, z: c.z + t.Z }); } yield;
    }
    const L = []; for (let i = 0; i < d.l.length; i += 2) L.push([d.l[i] / 10, d.l[i + 1] / 10, i]);
    const at = (y) => (o, i, [x, z, s]) => o.setMatrixAt(i, M.compose(T.set(x, y, z), Q.setFromAxisAngle(UP, s), S.setScalar(1)));
    instances(poleGeo, mLamp, L, g, at(0)); instances(bulbGeo, mBulb, L, g, at(0));
    const gl = instances(glowGeo, mGlow, L, g, at(0.02)); if (gl) { gl.renderOrder = -5; gl.visible = uni.night.value > 0.2; t.glow = gl; }
    root.add(g); t.done = true;
  }

  // ---------- streaming
  const tiles = new Map(), queue = []; let meta, have, TS = 1500, models = [], px0 = 0, pz0 = 0;
  const dist = (i, j, x, z) => Math.hypot(Math.max(i * TS - x, 0, x - (i + 1) * TS), Math.max(j * TS - z, 0, z - (j + 1) * TS));
  // One file per tile, or (meta.pack = n) one file per n x n tiles with a tile on each line, parsed only when needed.
  const packs = new Map();
  async function tileData(i, j, k) {
    const ok = (r) => { if (!r.ok) throw r.status; return r; };
    if (!meta.pack) return ok(await fetch(`${base}tiles/${k}.json`)).json();
    const p = Math.floor(i / meta.pack) + '_' + Math.floor(j / meta.pack);
    let q = packs.get(p); packs.delete(p);
    if (!q) { q = fetch(`${base}packs/${p}.json`).then((r) => ok(r).text()).then((t) => t.split('\n')); q.catch(() => packs.delete(p)); }
    packs.set(p, q); if (packs.size > 6) packs.delete(packs.keys().next().value);
    const line = (await q).find((l) => l.startsWith(`["${k}"`)); return JSON.parse(line.replace(/,$/, ''))[1];
  }
  function want(i, j) {
    const k = i + '_' + j; if (tiles.has(k) || !have.has(k)) return;
    const t = { i, j, X: i * TS, Z: j * TS, group: new THREE.Group(), walls: new Map(), roads: new Map(), trees: [], done: false, dead: false };
    t.group.position.set(t.X, 0, t.Z); t.group.updateMatrixWorld(true); tiles.set(k, t);
    const go = (n) => tileData(i, j, k).then((d) => { if (!t.dead) { t.gen = build(t, d); queue.push(t); } }).catch(() => { if (n) setTimeout(() => go(n - 1), 1500); else tiles.delete(k); });
    go(3);
  }
  function drop(k, t) { t.dead = true; tiles.delete(k); root.remove(t.group); t.group.traverse((o) => { if (o.isInstancedMesh) o.dispose(); else if (o.geometry) o.geometry.dispose(); }); }
  function update(x, z, budget = 5) {
    if (!meta) return; px0 = x; pz0 = z;
    const r = Math.ceil(radius / TS), ci = Math.floor(x / TS), cj = Math.floor(z / TS);
    for (let i = ci - r; i <= ci + r; i++) for (let j = cj - r; j <= cj + r; j++) if (dist(i, j, x, z) < radius) want(i, j);
    for (const [k, t] of tiles) if (dist(t.i, t.j, x, z) > radius + 500) drop(k, t);
    queue.sort((a, b) => dist(a.i, a.j, x, z) - dist(b.i, b.j, x, z));
    const t0 = performance.now();
    while (queue.length && performance.now() - t0 < budget) { const t = queue[0]; if (t.dead || t.gen.next().done) { t.gen = null; queue.shift(); } }
    for (const t of tiles.values()) for (const q of t.trees) { const near = Math.hypot(q.x - x, q.z - z) < 520; q.m.geometry = near ? treeHi : treeLo; q.m.castShadow = shadows && near; }
    ground.position.set(x, 0, z); ground.updateMatrixWorld(); sky.position.set(x, 0, z);
    uni.time.value = performance.now() / 1000;
    const dx = x - sunT.x, dz = z - sunT.z; if (dx * dx + dz * dz > 64) { sunT.set(x, 0, z); placeSun(); }
    const dt = Math.min(0.8, Math.hypot(x - TV[0], z - TV[1]) / 9000);
    tvMat.emissive.copy(scene.fog.color).multiplyScalar(dt); tvMat.color.setScalar(1 - dt);
    haze.color.value.copy(scene.fog.color);
    for (const m of models) if (GLTFLoader && !m.state && (m.landmark || Math.hypot(m.x - x, m.z - z) < radius)) {
      m.state = 1; new GLTFLoader().load(base + m.url, (f) => { const o = f.scene; o.position.set(m.x, m.y || 0, m.z); o.rotation.y = ((m.rot || 0) * Math.PI) / 180; o.scale.setScalar(m.scale || 1); o.traverse((q) => { if (!q.isMesh) return; q.castShadow = q.receiveShadow = shadows; if (m.landmark) { q.frustumCulled = false; hazy(q.material); } }); root.add(o); m.object = o; if (m.id === 'teleminora') tvMesh.visible = false; }, undefined, () => console.warn('model did not load', m.url));
    }
  }

  // ---------- sky, sun, horizon
  const ground = new THREE.Mesh(new THREE.PlaneGeometry(9000, 9000).rotateX(-Math.PI / 2), mGround); ground.renderOrder = -11; ground.receiveShadow = true; ground.frustumCulled = false; scene.add(ground);
  scene.fog = new THREE.Fog('#fff', radius * 0.3, radius * 0.99);
  const skyU = { top: { value: new THREE.Color() }, low: { value: new THREE.Color() }, sun: { value: new THREE.Color() }, dir: { value: new THREE.Vector3() }, night: uni.night };
  const sky = new THREE.Mesh(new THREE.SphereGeometry(4000, 32, 20), new THREE.ShaderMaterial({ side: THREE.BackSide, depthWrite: false, depthTest: false, uniforms: skyU,
    vertexShader: 'varying vec3 d; void main(){ d = position; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.); }',
    fragmentShader: `uniform vec3 top, low, sun, dir; uniform float night; varying vec3 d;
      float h(float x){ return fract(sin(x * 127.1) * 43758.5); } float n(float x){ float i = floor(x), f = fract(x); return mix(h(i), h(i + 1.), f * f * (3. - 2. * f)); }
      void main(){ vec3 v = normalize(d); float y = max(v.y, 0.); vec3 c = mix(low, top, pow(smoothstep(0., .62, y), .62));
        float s = max(dot(v, normalize(dir)), 0.); c += sun * (pow(s, 900.) * 1.6 + pow(s, 24.) * .16 + pow(s, 5.) * .1) * (1. - night * .55);
        float a = atan(v.z, v.x), east = smoothstep(1.5, .5, abs(a + .55));             // Chimgan range, north-east
        float r = (.028 + .035 * n(a * 7. + 3.) + .016 * n(a * 23.) + .006 * n(a * 71.)) * east;
        vec3 rock = mix(low, top, .42), snow = mix(low, vec3(1.), .45 * (1. - night)); float k = smoothstep(r * .55, r * .8, v.y + .006 * n(a * 90.));
        if (v.y < r) c = mix(mix(low, mix(rock, snow, k), smoothstep(0., .03, v.y)), c, .25);
        vec3 q = floor(v * 260.); float st = fract(sin(dot(q, vec3(12.9, 78.2, 37.7))) * 43758.5); c += step(.9985, st) * smoothstep(.6, 1., night) * smoothstep(.05, .3, v.y) * .8;
        gl_FragColor = vec4(c, 1.);
        #include <colorspace_fragment>
      }` }));
  sky.renderOrder = -20; sky.frustumCulled = false; scene.add(sky);
  const hemi = new THREE.HemisphereLight(), sun = new THREE.DirectionalLight(), sunT = new THREE.Vector3(1e9, 0, 0), sunD = new THREE.Vector3();
  scene.add(hemi, sun, sun.target);
  if (shadows) { sun.castShadow = true; sun.shadow.mapSize.set(2048, 2048); Object.assign(sun.shadow.camera, { left: -95, right: 95, top: 95, bottom: -95, near: 10, far: 900 }); sun.shadow.bias = -0.0006; sun.shadow.normalBias = 0.35; }
  const placeSun = () => { sun.target.position.copy(sunT); sun.position.copy(sunT).addScaledVector(sunD, 450); };
  function setTime(name) {
    const t = TIMES[name]; uni.night.value = t.night; skyU.top.value.set(t.top); skyU.low.value.set(t.low); skyU.sun.value.set(t.sun); sunD.fromArray(t.dir).normalize(); skyU.dir.value.copy(sunD);
    scene.fog.color.set(t.low); hemi.color.set(t.hemi); hemi.groundColor.set(t.gnd); hemi.intensity = t.hemiI; sun.color.set(t.sun); sun.intensity = t.sunI;
    mBulb.color.set(t.night > 0.2 ? '#ffd9a0' : '#d9dde0'); mGlow.opacity = t.night * 0.75; for (const q of tiles.values()) if (q.glow) q.glow.visible = t.night > 0.2; placeSun();
  }

  // Landmarks ignore the fog limit and fade slowly with distance instead.
  const haze = { color: { value: new THREE.Color() }, night: uni.night };
  function hazy(m) {
    m.fog = false;
    m.onBeforeCompile = (s) => {
      s.uniforms.hazeC = haze.color; s.uniforms.night = haze.night;
      s.vertexShader = s.vertexShader.replace('#include <common>', '#include <common>\nvarying float vHz;').replace('#include <project_vertex>', '#include <project_vertex>\nvHz = length(mvPosition.xyz);');
      s.fragmentShader = s.fragmentShader.replace('#include <common>', '#include <common>\nuniform vec3 hazeC; uniform float night; varying float vHz;').replace('#include <emissivemap_fragment>', '#include <emissivemap_fragment>\ntotalEmissiveRadiance += diffuseColor.rgb * night * .55;').replace('#include <colorspace_fragment>', '#include <colorspace_fragment>\ngl_FragColor.rgb = mix(gl_FragColor.rgb, linearToOutputTexel(vec4(hazeC, 1.)).rgb, min(.82, vHz / 8000.));');
    };
    m.needsUpdate = true;
  }

  // ---------- TV tower stand-in (375 m), shown until its model arrives
  let tvMesh;
  const TV = [], tvMat = new THREE.MeshLambertMaterial({ vertexColors: true, fog: false });
  function tower(x, z) {
    TV.push(x, z); const b = new Buf(), W = rgb('#e4e7e8'), G = rgb('#8b9aa3'), Rr = rgb('#c4473a');
    const cone = (x0, y0, z0, r0, x1, y1, z1, r1, c, n = 12) => { const o = b.v; for (let i = 0; i <= n; i++) { const a = (i / n) * 6.2832, X = Math.cos(a), Z = Math.sin(a); b.add(x0 + X * r0, y0, z0 + Z * r0, X, 0, Z, c); b.add(x1 + X * r1, y1, z1 + Z * r1, X, 0, Z, c); } for (let i = 0; i < n; i++) b.quad(o + i * 2, o + i * 2 + 1, o + i * 2 + 3, o + i * 2 + 2); };
    cone(0, 0, 0, 5.5, 0, 230, 0, 4, W); for (let i = 0; i < 3; i++) { const a = i * 2.0944 + 0.4; cone(Math.cos(a) * 46, 0, Math.sin(a) * 46, 3.4, Math.cos(a) * 5, 92, Math.sin(a) * 5, 2.2, W); }
    cone(0, 88, 0, 5, 0, 94, 0, 15, G); cone(0, 94, 0, 15, 0, 104, 0, 15, rgb('#4f7f9a'), 20); cone(0, 104, 0, 15, 0, 112, 0, 5, W, 20); cone(0, 216, 0, 4, 0, 222, 0, 9, G); cone(0, 222, 0, 9, 0, 228, 0, 9, W); cone(0, 228, 0, 9, 0, 234, 0, 3, G);
    for (let i = 0; i < 7; i++) cone(0, 234 + i * 20, 0, 2.8 - i * 0.35, 0, 254 + i * 20, 0, 2.45 - i * 0.35, i % 2 ? W : Rr, 8);
    const m = b.mesh(tvMat, scene); m.position.set(x, 0, z); m.updateMatrix(); m.frustumCulled = false; m.castShadow = shadows; return m;
  }
  const ll = (lon, lat) => [(lon - meta.origin[0]) * meta.k[0], (meta.origin[1] - lat) * meta.k[1]];

  // ---------- queries
  const eachTile = (x, z, f) => { for (const t of tiles.values()) if (t.done && dist(t.i, t.j, x, z) < 40) f(t); };
  const near = (x, z, f) => eachTile(x, z, (t) => { const a = t.roads.get(Math.floor(x / G2) * 100003 + Math.floor(z / G2)); if (a) for (const r of a) { const dx = r[3] - r[0], dz = r[4] - r[1], q = dx * dx + dz * dz || 1, u = Math.min(1, Math.max(0, ((x - r[0]) * dx + (z - r[1]) * dz) / q)); f(r, Math.hypot(x - r[0] - dx * u, z - r[1] - dz * u), r[2] + (r[5] - r[2]) * u, u); } });
  const hitH = [], hitW = [];
  function heightAt(x, z, y = 1e9) { // where raised streets overlap, blend their heights: a step would throw a car
    let n = 0, top = 0; near(x, z, (r, d, hh) => { const w = r[6] / 2 + 0.4 - d; if (w > 0 && hh > 0 && hh <= y + 1.3) { hitH[n] = hh; hitW[n++] = w; if (hh > top) top = hh; } });
    if (n < 2) return top; let a = 0, b = 0;
    for (let i = 0; i < n; i++) if (hitH[i] > top - 1.4) { const w = hitW[i] * Math.min(1, (hitH[i] - top + 1.4) / 0.5); a += w * hitH[i]; b += w; }
    return a / b;
  }
  function roadAt(x, z, y = 0) { let b = null, s = 1e9; near(x, z, (r, d, h) => { const v = Math.max(0, d - r[6] / 2) - r[7] * 0.01 + Math.abs(h - y) * 0.5; if (r[7] > 0 && v < s) { s = v; b = { name: r[8] >= 0 ? meta.names[r[8]] : '', rank: r[7], width: r[6], dist: d }; } }); return b; }
  function nearestRoad(x, z, min = 2) {
    let b = null, s = 1e9;
    for (const t of tiles.values()) if (t.done && dist(t.i, t.j, x, z) < 600) for (const a of t.roads.values()) for (const r of a) {
      if (r[7] < min || r[2] || r[5]) continue; const dx = r[3] - r[0], dz = r[4] - r[1], q = dx * dx + dz * dz; if (q < 100) continue;
      const u = Math.min(0.9, Math.max(0.1, ((x - r[0]) * dx + (z - r[1]) * dz) / q)), X = r[0] + dx * u, Z = r[1] + dz * u, d = Math.hypot(X - x, Z - z); if (d < s) { s = d; const o = r[9] ? 0 : r[6] / 4 / Math.sqrt(q); b = { x: X - dz * o, z: Z + dx * o, heading: Math.atan2(dx, dz), dist: d }; }
    } return b;
  }
  function collide(x, z, r, y = 0) {
    let X = x, Z = z, hit = null;
    for (let k = 0; k < 2; k++) eachTile(X, Z, (t) => { const a = t.walls.get(Math.floor(X / G1) * 100003 + Math.floor(Z / G1)); if (a) for (const e of a) {
      if (e[4] < y + 0.3 || y > 2.5) continue; const dx = e[2] - e[0], dz = e[3] - e[1], q = dx * dx + dz * dz || 1, u = Math.min(1, Math.max(0, ((X - e[0]) * dx + (Z - e[1]) * dz) / q));
      let nx = X - e[0] - dx * u, nz = Z - e[1] - dz * u; const d = Math.hypot(nx, nz); if (d >= r || d < 1e-6) continue; nx /= d; nz /= d; X += nx * (r - d); Z += nz * (r - d); hit = { x: X, z: Z, nx, nz };
    } });
    if (y < 2.5) for (const m of models) if (m.solid && Math.hypot(m.x - X, m.z - Z) < 80) { // columns of placed models: [dx, dz, radius]
      const a = ((m.rot || 0) * Math.PI) / 180, c = Math.cos(a), s = Math.sin(a), k = m.scale || 1;
      for (const [dx, dz, w] of m.solid) {
        let nx = X - m.x - (dx * c + dz * s) * k, nz = Z - m.z - (dz * c - dx * s) * k; const d = Math.hypot(nx, nz), R = r + w * k; if (d >= R || d < 1e-6) continue;
        nx /= d; nz /= d; X += nx * (R - d); Z += nz * (R - d); hit = { x: X, z: Z, nx, nz };
      }
    }
    return hit;
  }

  const get = (u) => fetch(base + u).then((r) => { if (!r.ok) throw new Error(u); return r.json(); });
  const ready = Promise.all([get('meta.json'), get('models.json').catch(() => [])]).then(([m, md]) => { meta = m; TS = m.ts; models = md; have = new Set(m.tiles.map((t) => t.join('_'))); tvMesh = tower(...ll(69.28482, 41.34568)); return m; });
  setTime('day');
  return {
    ready, update, setTime, heightAt, roadAt, nearestRoad, collide, lonLat: ll, radius,
    get meta() { return meta; },
    get models() { return models; },
    skyScene() { const s = new THREE.Scene(); s.add(sky.clone()); return s; }, // for reflections
    progress() { let n = 0, d = 0; for (const t of tiles.values()) { n++; if (t.done) d++; } return n ? d / n : 0; },
    loaded(x, z) { const t = tiles.get(Math.floor(x / TS) + '_' + Math.floor(z / TS)); return !!t && t.done; },
    addModel(m) { models.push(m); },
    dispose() { for (const [k, t] of [...tiles]) drop(k, t); scene.remove(root, ground, sky, hemi, sun, sun.target); facTex.dispose(); noise.dispose(); },
  };
}
