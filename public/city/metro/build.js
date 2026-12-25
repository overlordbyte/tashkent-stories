// Shapes of the metro: stations, tunnels, viaducts, street entrances. Everything is worked out here from a few numbers; only two small photos are loaded.
import { RAIL, NEAR, CAR, PLAT, ENDZ, BACKZ, BOX, STAIR, STW } from './track.js';
import { createHalls } from './halls.js';
import { createWays } from './ways.js';
import { createOpen } from './open.js';
const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), TAU = Math.PI * 2;


export function createBuilder({ THREE: T, uni, low, tex }) {
  const col = new Map(), rgb = (h) => { let c = col.get(h); if (!c) col.set(h, (c = new T.Color(h).toArray())); return c; }, mul = (c, k) => [c[0] * k, c[1] * k, c[2] * k];
  // ---------- triangles collected per material
  class Buf {
    constructor() { this.p = []; this.n = []; this.c = []; this.u = []; this.i = []; }
    get v() { return this.p.length / 3; }
    pt(x, y, z, nx, ny, nz, c, u = 0, v = 0) { this.p.push(x, y, z); this.n.push(nx, ny, nz); this.c.push(c[0], c[1], c[2]); this.u.push(u, v); return this.v - 1; }
    /** four corners counter-clockwise seen from the front; k: brightness of each corner; uv in metres unless given */
    quad(a, b, c, d, colr, k = null, uv = null) {
      const e = [b[0] - a[0], b[1] - a[1], b[2] - a[2]], f = [d[0] - a[0], d[1] - a[1], d[2] - a[2]], g = [c[0] - a[0], c[1] - a[1], c[2] - a[2]]; let N = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]], l = Math.hypot(...N); if (l < 1e-9) { N = [e[1] * g[2] - e[2] * g[1], e[2] * g[0] - e[0] * g[2], e[0] * g[1] - e[1] * g[0]]; l = Math.hypot(...N) || 1; } N = N.map((q) => q / l);
      const A = [Math.abs(N[0]), Math.abs(N[1]), Math.abs(N[2])], m = A.indexOf(Math.max(...A)), U = (q) => (m === 0 ? [q[2], q[1]] : m === 1 ? [q[0], q[2]] : [q[0], q[1]]), o = this.v;
      [a, b, c, d].forEach((q, i) => { const w = uv ? uv[i] : U(q); this.pt(q[0], q[1], q[2], N[0], N[1], N[2], k ? mul(colr, k[i]) : colr, w[0], w[1]); }); this.i.push(o, o + 1, o + 2, o, o + 2, o + 3);
    }
    box(x0, x1, y0, y1, z0, z1, c, skip = '', kb = 1) { // kb: brightness at the foot
      const b = Math.min(x0, x1), B = Math.max(x0, x1), d = Math.min(z0, z1), D = Math.max(z0, z1), K = [kb, kb, 1, 1];
      if (!skip.includes('l')) this.quad([b, y0, d], [b, y0, D], [b, y1, D], [b, y1, d], c, K); if (!skip.includes('r')) this.quad([B, y0, D], [B, y0, d], [B, y1, d], [B, y1, D], c, K);
      if (!skip.includes('f')) this.quad([b, y0, D], [B, y0, D], [B, y1, D], [b, y1, D], c, K); if (!skip.includes('b')) this.quad([B, y0, d], [b, y0, d], [b, y1, d], [B, y1, d], c, K);
      if (!skip.includes('t')) this.quad([b, y1, D], [B, y1, D], [B, y1, d], [b, y1, d], c); if (!skip.includes('u')) this.quad([b, y0, d], [B, y0, d], [B, y0, D], [b, y0, D], c, [kb, kb, kb, kb]);
    }
    /** turned shape: pairs of radius and height, from the bottom up */
    turn(x, z, prof, c, n = 16, cs = null, flat = false) {
      for (let j = 1; j < prof.length; j++) { const [r0, y0] = prof[j - 1], [r1, y1] = prof[j], dy = y1 - y0, dr = r0 - r1, l = Math.hypot(dy, dr) || 1, C0 = cs ? cs[j - 1] : c, o = this.v;
        for (let i = 0; i <= n; i++) { const a = (i / n) * TAU, X = Math.sin(a), Z = Math.cos(a); this.pt(x + X * r0, y0, z + Z * r0, X * dy / l, dr / l, Z * dy / l, C0, a * Math.max(r0, r1), y0); this.pt(x + X * r1, y1, z + Z * r1, X * dy / l, dr / l, Z * dy / l, cs ? cs[j] : c, a * Math.max(r0, r1), y1); }
        for (let i = 0; i < n; i++) { const q = o + i * 2; this.i.push(q, q + 2, q + 3, q, q + 3, q + 1); } } }
    mesh(mat, order = 0) { if (!this.i.length) return null; const g = new T.BufferGeometry(); g.setAttribute('position', new T.Float32BufferAttribute(this.p, 3)); g.setAttribute('normal', new T.Float32BufferAttribute(this.n, 3)); g.setAttribute('color', new T.Float32BufferAttribute(this.c, 3)); g.setAttribute('uv', new T.Float32BufferAttribute(this.u, 2)); g.setIndex(this.i); const m = new T.Mesh(g, mat); m.renderOrder = order; m.matrixAutoUpdate = false; return m; }
  }

  // ---------- materials: few, shared by all stations
  const load = (f, srgb = true, rep = 1) => { const t = new T.TextureLoader().load(tex + f); t.wrapS = t.wrapT = T.RepeatWrapping; t.repeat.setScalar(rep); t.anisotropy = 4; if (srgb) t.colorSpace = T.SRGBColorSpace; return t; };
  const marble = load('marmar.jpg', true, 0.45), floorT = load('granit.jpg', true, 0.4), conc = load('../../tex/concrete_c.jpg', true, 0.3);
  const M = {
    stone: new T.MeshStandardMaterial({ side: T.DoubleSide, vertexColors: true, map: marble, roughness: 0.34, metalness: 0 }),
    floor: new T.MeshStandardMaterial({ side: T.DoubleSide, vertexColors: true, map: floorT, roughness: 0.2, metalness: 0 }),
    paint: new T.MeshStandardMaterial({ side: T.DoubleSide, vertexColors: true, roughness: 0.75, metalness: 0 }),
    metal: new T.MeshStandardMaterial({ side: T.DoubleSide, vertexColors: true, roughness: 0.32, metalness: 0.85 }),
    shine: new T.MeshStandardMaterial({ side: T.DoubleSide, vertexColors: true, roughness: 0.09, metalness: 0.25 }), // glazed columns
    conc: new T.MeshStandardMaterial({ side: T.DoubleSide, vertexColors: true, map: conc, roughness: 0.92 }),
    tunnel: new T.MeshBasicMaterial({ side: T.DoubleSide, vertexColors: true, map: conc }), // its light is painted on
    glow: new T.MeshBasicMaterial({ side: T.DoubleSide, vertexColors: true }),
    glass: new T.MeshStandardMaterial({ vertexColors: true, transparent: true, opacity: 0.3, roughness: 0.06, metalness: 0.2, depthWrite: false, side: T.DoubleSide }),
    mask: new T.MeshBasicMaterial({ side: T.DoubleSide, colorWrite: false, depthWrite: false, stencilWrite: true, stencilRef: 255, stencilFunc: T.AlwaysStencilFunc, stencilZPass: T.ReplaceStencilOp }),
  };
  // Light of the underground halls. The lamps of a platform repeat every 6.4 m, so a handful of them, folded along the hall, light every point of it;
  // the entrance hall and the corridors have an even grid of lamps. Only one deep station is seen at a time, so all materials share these numbers.
  const LAMP = { lampK: { value: 0 }, lampN: { value: 0 }, lampAt: { value: Array.from({ length: 8 }, () => new T.Vector4()) }, lampCol: { value: new T.Color() }, lampY: { value: new T.Vector4() }, lampPost: { value: new T.Vector4() } };
  const LIGHT = `
  if (lampK > .001) {
    vec3 lN = normalize(normal * normalMatrix), sum = vec3(0.); float hallL = 1.;
    if (vAt.z < ${(ENDZ + 0.6).toFixed(1)}) {
      for (int i = 0; i < 8; i++) { if (i >= lampN) break; vec4 l = lampAt[i]; float z0 = l.z + 6.4 * floor((vAt.z - l.z) / 6.4 + .5);
        for (int j = -1; j <= 1; j++) { vec3 d = vec3(l.x, l.y, z0 + 6.4 * float(j)) - vAt; float r2 = dot(d, d), r = sqrt(r2); sum += l.w * max(0., (dot(lN, d) / r + .3) / 1.3) / (r2 + 2.2); } }
      float h = vAt.y - lampY.x; if (h < -.1) sum *= .34 + .3 * smoothstep(-1.6, -.1, h);
      if (h < .05 && h > -.05 && lN.y > .5 && lampPost.y > 0.) { float a = length(vec2(abs(vAt.x) - lampPost.x, vAt.z - lampPost.z - 6.4 * floor((vAt.z - lampPost.z) / 6.4 + .5))); sum *= .42 + .58 * smoothstep(lampPost.y - .05, lampPost.y + .75, a); }
      if (h > 0.) sum *= .72 + .28 * smoothstep(0., 1.1, h + max(0., lN.y) * 2.);
    } else { vec2 q = abs(vAt.x) > 7.1 ? vec2(mod(vAt.x + 2., 4.) - 2., mod(vAt.z - lampY.w - 1.75, 3.5)) : vec2(mod(vAt.x + 2.1, 4.2) - 2.1, mod(vAt.z - lampY.w - 1.75, 3.5)); if (q.y > 1.75) q.y -= 3.5;
      float ramp = clamp((vAt.z - ${ENDZ.toFixed(1)}) / (lampY.w - ${ENDZ.toFixed(1)}), 0., 1.), fl = mix(lampY.x, lampY.z, ramp); vec3 d = vec3(-q.x, max(.25, fl + 3.05 - vAt.y), -q.y); float r2 = dot(d, d); sum += vec3(5.2 * max(0., (dot(lN, d) / sqrt(r2) + .45) / 1.45) / (r2 + 2.4)) + .16; sum *= .7 + .3 * smoothstep(0., .9, vAt.y - fl + max(0., lN.y) * 2.); hallL = 1. - smoothstep(lampY.z + 3.1, lampY.z + 4.6, vAt.y); }
    float k = lampK * hallL, c = k * lampY.y; reflectedLight.indirectDiffuse *= mix(1., .26, c); reflectedLight.directDiffuse *= mix(1., .16, c); reflectedLight.indirectSpecular *= mix(1., .6, c); reflectedLight.directSpecular *= mix(1., .12, c); reflectedLight.directDiffuse += sum * lampCol * diffuseColor.rgb * k;
  }`;
  // post.js mirrors the picture where alpha is below 1 while uni.wet > 0: that gives polished floors
  function lit(m, polished) { m.onBeforeCompile = (s) => { Object.assign(s.uniforms, LAMP, { wetU: uni.wet }); s.vertexShader = s.vertexShader.replace('#include <common>', '#include <common>\nvarying vec3 vAt;').replace('#include <begin_vertex>', '#include <begin_vertex>\nvAt = position;'); s.fragmentShader = s.fragmentShader.replace('#include <common>', '#include <common>\nvarying vec3 vAt; uniform float wetU, lampK; uniform int lampN; uniform vec4 lampAt[8]; uniform vec3 lampCol; uniform vec4 lampY, lampPost; uniform mat3 normalMatrix;').replace('#include <lights_fragment_end>', '#include <lights_fragment_end>' + LIGHT).replace('#include <normal_fragment_begin>', '#include <normal_fragment_begin>\nif (dot(normal, vViewPosition) < 0.) { normal = -normal; nonPerturbedNormal = -nonPerturbedNormal; }'); s.fragmentShader = s.fragmentShader.replace('#include <roughnessmap_fragment>', 'float roughnessFactor = max(roughness, .72 * (1. - lampK) * (1. - metalness));'); if (polished) s.fragmentShader = s.fragmentShader.replace('#include <opaque_fragment>', '#include <opaque_fragment>\ngl_FragColor.a = wetU > .01 ? .62 : 1.;'); }; m.customProgramCacheKey = () => 'metro' + (polished ? 1 : 0); return m; }
  for (const k of ['stone', 'paint', 'metal', 'shine', 'conc']) lit(M[k], false); lit(M.floor, true);
  /** which station gives the light, how strongly, and how much of the daylight it replaces (0..1) */
  function light(L, tone, k, dark = 1) { LAMP.lampK.value = k; LAMP.lampY.value.y = dark; const q = tone?.light; if (!k || !q || LAMP.of === L) return; LAMP.of = L; LAMP.lampN.value = q.list.length; q.list.forEach(([x, h, z, w], i) => LAMP.lampAt.value[i].set(x, q.y + h, q.z0 + z, w)); LAMP.lampCol.value.setRGB(1, 0.985 - 0.14 * q.warm, 0.95 - 0.38 * q.warm).multiplyScalar(0.62 * q.dim); if (q.green) LAMP.lampCol.value.r *= 0.93; LAMP.lampY.value.set(q.y, dark, L.yh, L.z0); LAMP.lampPost.value.set(q.col[0], q.col[1], q.z0, 0); }
  const shadowed = (m) => { if (m) m.castShadow = m.receiveShadow = !low; return m; };

  // ---------- drawn patterns
  const canvas = (w, h) => { const c = document.createElement('canvas'); c.width = w; c.height = h; return [c, c.getContext('2d')]; };
  const asTex = (c, wrap) => { const t = new T.CanvasTexture(c); t.colorSpace = T.SRGBColorSpace; t.anisotropy = 4; if (wrap) t.wrapS = t.wrapT = T.RepeatWrapping; return t; };
  const css = (h, k) => { const c = new T.Color(h); c.multiplyScalar(k); return '#' + c.getHexString(); };
  function sign(text, { w = 1024, h = 160, bg = '#123c7c', fg = '#ffffff', sub = '', m = null, stripe = null } = {}) {
    const [c, g] = canvas(w, h); g.fillStyle = bg; g.fillRect(0, 0, w, h); let x = w / 2; if (stripe) { g.fillStyle = '#eef2f4'; g.fillRect(0, 0, w, 8); g.fillRect(0, h - 8, w, 8); g.fillStyle = stripe; g.fillRect(0, 0, h * 0.16, h); g.fillRect(w - h * 0.16, 0, h * 0.16, h); } g.textBaseline = 'middle'; g.textAlign = 'center'; if (m) { g.fillStyle = m; g.beginPath(); g.arc(h * 0.55, h / 2, h * 0.34, 0, 7); g.fill(); g.fillStyle = '#fff'; g.font = `800 ${h * 0.44}px "Unbounded","Golos Text",sans-serif`; g.fillText('M', h * 0.55, h * 0.53); x = (w + h * 0.95) / 2; }
    let f = h * (sub ? 0.44 : 0.56); const room = w - (m ? h * 1.2 : h * 0.4); do { g.font = `600 ${f}px "Oswald","Golos Text",sans-serif`; f *= 0.94; } while (g.measureText(text).width > room && f > 12); g.fillStyle = fg; g.fillText(text, x, h * (sub ? 0.36 : 0.53)); if (sub) { let q = h * 0.24; do { g.font = `400 ${q}px "Golos Text",sans-serif`; q *= 0.94; } while (g.measureText(sub).width > room && q > 9); g.globalAlpha = 0.8; g.fillText(sub, x, h * 0.76); }
    return new T.MeshBasicMaterial({ map: asTex(c), color: '#d9d9d9' });
  }
  const board = (mat, w, h, x, y, z, ry) => { const m = new T.Mesh(new T.PlaneGeometry(w, h), mat); m.position.set(x, y, z); m.rotation.y = ry; return m; };

  // ---------- parts
  function steps(b, f, c, edge) { // treads and risers of a straight flight inside the floor f; b must be in the station's frame
    const n = Math.round(Math.abs(f.y1 - f.y0) / 0.165), z = f.ax === 'z', a0 = z ? f.z0 : f.x0, a1 = z ? f.z1 : f.x1, w0 = z ? f.x0 : f.z0, w1 = z ? f.x1 : f.z1; const up = f.y1 > f.y0, lo = up ? a0 : a1, hi = up ? a1 : a0, y0 = Math.min(f.y0, f.y1), H = Math.abs(f.y1 - f.y0), P = (a, y, w) => (z ? [w, y, a] : [a, y, w]);
    const flip = (hi > lo) === z; // which way round the corners go
    for (let i = 0; i < n; i++) { const a = lo + ((hi - lo) * i) / n, e = lo + ((hi - lo) * (i + 1)) / n, y = y0 + (H * i) / n, Y = y0 + (H * (i + 1)) / n, u = a + (e - a) * 0.14; const W0 = flip ? w1 : w0, W1 = flip ? w0 : w1;
      b.quad(P(a, y, W0), P(a, y, W1), P(a, Y, W1), P(a, Y, W0), mul(c, 0.62)); b.quad(P(a, Y, W0), P(a, Y, W1), P(u, Y, W1), P(u, Y, W0), i % n === 0 || i === n - 1 ? edge : mul(c, 1.12)); b.quad(P(u, Y, W0), P(u, Y, W1), P(e, Y, W1), P(e, Y, W0), c); }
  }
  function rail_(b, pts, r, c) { for (let i = 1; i < pts.length; i++) { const a = pts[i - 1], e = pts[i], d = [e[0] - a[0], e[1] - a[1], e[2] - a[2]], l = Math.hypot(...d) || 1, t = d.map((v) => v / l), u = Math.abs(t[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0]; let s = [t[1] * u[2] - t[2] * u[1], t[2] * u[0] - t[0] * u[2], t[0] * u[1] - t[1] * u[0]]; const q = Math.hypot(...s); s = s.map((v) => v / q); const v = [s[1] * t[2] - s[2] * t[1], s[2] * t[0] - s[0] * t[2], s[0] * t[1] - s[1] * t[0]], o = b.v; for (let k = 0; k <= 6; k++) { const an = (k / 6) * TAU, C = Math.cos(an), S = Math.sin(an), n = [0, 1, 2].map((j) => s[j] * C + v[j] * S); b.pt(a[0] + n[0] * r, a[1] + n[1] * r, a[2] + n[2] * r, ...n, c); b.pt(e[0] + n[0] * r, e[1] + n[1] * r, e[2] + n[2] * r, ...n, c); } for (let k = 0; k < 6; k++) { const m = o + k * 2; b.i.push(m, m + 1, m + 3, m, m + 3, m + 2); } } }
  function tracks(B, x, z0, z1, y, tone) { // slab, two rails, live rail; y: top of the rails
    const g = rgb(tone); B.conc.box(x - 1.5, x + 1.5, y - 0.45, y - 0.2, z0, z1, mul(g, 0.5), 'ufb'); for (let z = z0 + 0.4; z < z1; z += low ? 1.5 : 0.75) B.conc.box(x - 1.25, x + 1.25, y - 0.2, y - 0.13, z - 0.14, z + 0.14, mul(g, 0.42), 'u'); for (const o of [-0.76, 0.76]) { B.metal.box(x + o - 0.035, x + o + 0.035, y - 0.13, y, z0, z1, [0.5, 0.48, 0.46], 'ufb'); } B.paint.box(x + 1.42 * Math.sign(x), x + 1.56 * Math.sign(x), y - 0.02, y + 0.1, z0, z1, [0.55, 0.42, 0.05], 'fb'); }

  const bench = (B, x, z, y, c) => { B.paint.box(x - 0.24, x + 0.24, y + 0.4, y + 0.47, z - 0.95, z + 0.95, c); for (const o of [-0.7, 0.7]) B.stone.box(x - 0.2, x + 0.2, y, y + 0.4, z + o - 0.09, z + o + 0.09, [0.5, 0.48, 0.45], 'tu'); };

  // ---------- underground platforms: halls.js
  const under = createHalls({ T, rgb, mul, Buf, M, lit, asTex, css, board, sign, rail_, tracks, bench, low });
  const ways = createWays({ T, rgb, mul, Buf, M, asTex, canvas, css, sign, board, rail_, steps, bumpArt: (m) => lit(m, false), low });

  const open = createOpen({ T, rgb, mul, Buf, M, asTex, canvas, board, sign, rail_, steps, tracks, ways, low });

  /** The whole station; `deep` is the part that is only drawn when the player is inside or it stands in the open.
   *  Building one takes 30 to 50 ms, which would be seen as a stop: `parts` does it piece by piece, one next() per picture. */
  const station = (L, plan) => { const w = parts(L, plan); let r; while (!(r = w.next()).done); return r.value; };
  function* parts(L, plan) {
    const g = new T.Group(), deep = new T.Group(), top = new T.Group(); g.add(top, deep); g.position.set(L.x, 0, L.z); g.rotation.y = L.h; g.userData.own = []; deep.userData = top.userData = { own: g.userData.own, plan };
    const make = () => Object.fromEntries(['stone', 'floor', 'paint', 'metal', 'conc', 'glow', 'glass', 'shine'].map((k) => [k, new Buf()])), A = make(), D = make();
    const tone = L.up ? open.platform(L, D, deep) : yield* under(L, D, deep); yield; const W = L.up ? open : ways; if (L.up) { open.stairs(L, D, tone); yield; open.pavilion(L, D, deep, tone); } else { ways.stairs(L, D, deep, tone); yield; ways.hall(L, D, deep, tone); } yield; W.street(L, A, top, tone); yield;
    for (const [buf, to] of [[A, top], [D, deep]]) for (const k in buf) { const m = buf[k].mesh(M[k], 0); if (!m) continue; if (k !== 'glow' && k !== 'glass' && (L.up || to === top)) shadowed(m); to.add(m); if (buf[k].v > 8000) yield; }
    // signs over the platform: where each side goes; clocks above the ends
    const y = L.y + (L.up ? 3.0 : 3.1), l = L.s.l, N = l.st.length, e = L.s.e, clocks = [];
    // hanging light boxes: where each side goes, and the time until the train
    for (const dir of [1, -1]) { const dest = dir > 0 ? N - 1 : 0, x = -dir * e * 3.75, end = dest === L.s.k, m = sign(end ? 'Oxirgi bekat' : l.st[dest].name, { bg: '#0f6db3', w: 768, h: 150, sub: end ? 'Poyezd shu yerdan qaytadi' : 'tomonga', stripe: l.color }), [c, x2] = canvas(256, 96), tx = asTex(c), cm = new T.MeshBasicMaterial({ map: tx }), box = new Buf(), hang = tone.hang || 1.9;
      for (const z of [-33.6, -8, 17.6]) { box.box(x - 0.9, x + 0.9, y - 0.2, y + 0.2, z - 0.05, z + 0.05, [0.8, 0.82, 0.84], 'fb'); box.box(x - 0.3, x + 0.3, y - 0.43, y - 0.21, z - 0.045, z + 0.045, [0.03, 0.03, 0.03], 'fb'); for (const o of [-0.7, 0.7]) box.box(x + o - 0.012, x + o + 0.012, y + 0.2, y + hang, z - 0.012, z + 0.012, [0.3, 0.3, 0.3]); for (const r of [0, Math.PI]) { deep.add(board(m, 1.76, 0.36, x, y, z + (r ? -0.055 : 0.055), r)); deep.add(board(cm, 0.56, 0.21, x, y - 0.32, z + (r ? -0.05 : 0.05), r)); } }
      deep.add(box.mesh(M.paint)); clocks.push({ dir, g: x2, tx, last: '' }); yield; }
    g.userData.clocks = clocks; g.traverse((o) => { if (o.parent && o.matrixAutoUpdate) o.updateMatrix(); }); g.updateMatrixWorld(true); for (const o of [top, deep]) o.traverse((q) => { q.matrixAutoUpdate = false; });
    return { group: g, top, deep, clocks, tone, dispose() { g.traverse((o) => { if (!o.isMesh) return; if (!ways.own(o.geometry)) o.geometry.dispose(); if (!ways.keep(o.material) && o.material.map && !Object.values(M).includes(o.material) && o.material !== plan) { o.material.map.dispose(); o.material.dispose(); } }); } };
  }
  function tick(clock, secs) { const t = secs < 0 || secs > 5000 ? '' : secs < 1 ? '0:00' : `${Math.floor(secs / 60)}:${String(Math.floor(secs % 60)).padStart(2, '0')}`; if (t === clock.last) return; clock.last = t; const g = clock.g; g.fillStyle = '#0b0d10'; g.fillRect(0, 0, 256, 96); g.fillStyle = '#ffb43a'; g.font = '700 76px "Oswald",monospace'; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillText(t, 128, 52); clock.tx.needsUpdate = true; }

  // ---------- the line between stations, in pieces of 120 m
  function piece(l, a, b) {
    const over = (s, far) => l.st.some((q) => q.y > 0 && (s - q.s) * q.e > 0 && (s - q.s) * q.e < far); // on the side of a raised station where its stairs and pavilion are
    const cx = l.mid((a + b) / 2), t = new Buf(), c = new Buf(), m = new Buf(), gl = new Buf(), p = new Buf(), mask = new Buf(), walls = [], pillars = [], grey = rgb('#b5b0a6'), lampC = [3.4, 2.9, 2]; const S = [], DS = 4; for (let s = a; s < b - 0.01; s += DS) S.push(s); S.push(b);
    const at = S.map((s) => { const q = l.mid(s); return { s, x: q.x - cx.x, z: q.z - cx.z, y: q.y, nx: -q.tz, nz: q.tx, tx: q.tx, tz: q.tz, w: l.wide(s), g: l.gapTo(s) }; }), P = (q, o, y) => [q.x + q.nx * o, q.y + y, q.z + q.nz * o];
    const near = (s) => { const u = ((s % 16) + 16) % 16, d = Math.min(u, 16 - u); return 0.16 + 0.95 * Math.exp(-d * d / 11); }; // brightness between lamps 16 m apart
    for (let i = 1; i < at.length; i++) {
      const A = at[i - 1], B = at[i], ma = (A.y + B.y) / 2, box = Math.min(A.g, B.g) < BOX - 0.5; if (box) continue; const W0 = A.w + 2.1, W1 = B.w + 2.1, dir = (f, o0, o1, y0, y1, col, k = 1, k2 = k) => { const ka = near(A.s), kb = near(B.s); f.quad(P(A, o0(W0), y0), P(B, o0(W1), y0), P(B, o1(W1), y1), P(A, o1(W0), y1), col, [ka * k, kb * k, kb * k2, ka * k2], [[A.s, 0], [B.s, 0], [B.s, 2], [A.s, 2]]); };
      const under_ = ma < -5.3, trench = !under_ && ma < 0.2, f = under_ ? t : c, K = (v) => v;
      if (under_) { // vault: from the right wall over the top to the left one, seen from inside
        const prof = [[1, -0.45], [1, 1.3], [0.985, 2.6], [0.9, 3.55], [0.68, 4.2], [0.36, 4.5], [0, 4.6], [-0.36, 4.5], [-0.68, 4.2], [-0.9, 3.55], [-0.985, 2.6], [-1, 1.3], [-1, -0.45]], C = rgb('#8f897e'); for (let j = 1; j < prof.length; j++) { const [u0, y0] = prof[j - 1], [u1, y1] = prof[j]; dir(t, (w) => w * u0, (w) => w * u1, y0, y1, C, 0.55 + 0.3 * (1 - Math.abs(y0 - 2) / 4), 0.55 + 0.3 * (1 - Math.abs(y1 - 2) / 4)); }
        dir(t, (w) => -w, (w) => w, -0.45, -0.45, rgb('#6b655c'), 0.5); for (const k of [-1, 1]) for (const y of [1.7, 2.0, 2.3]) dir(t, (w) => k * (w - 0.1), (w) => k * (w - 0.1), k > 0 ? y : y + 0.09, k > 0 ? y + 0.09 : y, rgb('#26241f'), 0.8);
        if (Math.floor(A.s / 16) !== Math.floor(B.s / 16) || A.s % 16 === 0) for (const k of [-1, 1]) { const o = k * (W0 - 0.16), q = P(A, o, 3.0); gl.box(q[0] - 0.12, q[0] + 0.12, q[1], q[1] + 0.12, q[2] - 0.12, q[2] + 0.12, lampC); }
      } else { // trench, bank or bridge
        const lit = (o0, o1, y0, y1, col, buf = c) => buf.quad(P(A, o0(W0), y0), P(B, o0(W1), y0), P(B, o1(W1), y1), P(A, o1(W0), y1), col, null, [[A.s, y0], [B.s, y0], [B.s, y1 + Math.abs(o1(1) - o0(1)) * 4], [A.s, y1 + Math.abs(o1(1) - o0(1)) * 4]]); const top = trench ? Math.max(0.9, 0.9) : 0;
        const cut = over(A.s, ENDZ + 14) || over(B.s, ENDZ + 14), c0 = STW + 0.15; // the stairs from the platform go down through the bridge: only its two sides go on there
        if (cut) for (const k of [-1, 1]) { lit((w) => (k < 0 ? -w : c0), (w) => (k < 0 ? -c0 : w), -0.4, -0.4, mul(grey, 0.75)); lit(() => k * c0, () => k * c0, -1.3, -0.4, mul(grey, 0.85)); lit((w) => (k < 0 ? -w - 0.24 : c0), (w) => (k < 0 ? -c0 : w + 0.24), -1.3, -1.3, mul(grey, 1.5)); }
        else lit((w) => -w, (w) => w, -0.4, -0.4, mul(grey, 0.75)); for (const k of [-1, 1]) { const wy = trench ? [0.9 - A.y, 0.9 - B.y] : [0.75, 0.75], X = (q, w, o, y) => [q.x + q.nx * k * (w + o), q.y + y, q.z + q.nz * k * (w + o)], face = (pts, col) => { if (k < 0) pts.reverse(); c.quad(...pts, col); };
          face([X(A, W0, 0, -0.4), X(B, W1, 0, -0.4), X(B, W1, 0, wy[1]), X(A, W0, 0, wy[0])], mul(grey, 0.9)); face([X(A, W0, 0, wy[0]), X(B, W1, 0, wy[1]), X(B, W1, 0.24, wy[1]), X(A, W0, 0.24, wy[0])], grey); const foot = trench ? [-A.y - 0.2, -B.y - 0.2] : ma < 3.2 ? [-A.y - 0.2, -B.y - 0.2] : [-1.3, -1.3]; face([X(A, W0, 0.24, wy[0]), X(B, W1, 0.24, wy[1]), X(B, W1, 0.24, foot[1]), X(A, W0, 0.24, foot[0])], grey); if (ma < 4.6) walls.push([A.x + A.nx * k * (W0 + 0.12) + cx.x, A.z + A.nz * k * (W0 + 0.12) + cx.z, B.x + B.nx * k * (W1 + 0.12) + cx.x, B.z + B.nz * k * (W1 + 0.12) + cx.z]); }
        if (trench) mask.quad([A.x - A.nx * W0, 0.004, A.z - A.nz * W0], [B.x - B.nx * W1, 0.004, B.z - B.nz * W1], [B.x + B.nx * W1, 0.004, B.z + B.nz * W1], [A.x + A.nx * W0, 0.004, A.z + A.nz * W0], [1, 1, 1]); else if (ma >= 3.2 && !cut) lit((w) => w + 0.24, (w) => -w - 0.24, -1.3, -1.3, mul(grey, 1.5));
      }
      for (const k of [-1, 1]) { const lay = under_ ? t : c, mt = under_ ? t : m, w0 = A.w * k, w1 = B.w * k, r = under_ ? [0.42, 0.4, 0.38] : [0.5, 0.48, 0.46], q = (o0, o1, y0, y1, col, bf) => bf.quad(P(A, w0 + o0, y0), P(B, w1 + o0, y0), P(B, w1 + o1, y1), P(A, w0 + o1, y1), col, under_ ? [near(A.s), near(B.s), near(B.s), near(A.s)] : null, [[A.s, 0], [B.s, 0], [B.s, 1], [A.s, 1]]);
        for (const o of [-0.76, 0.76]) { q(o - 0.035, o + 0.035, 0, 0, r, mt); q(o - 0.035, o - 0.035, -0.4, 0, mul(r, 0.4), mt); q(o + 0.035, o + 0.035, 0, -0.4, mul(r, 0.4), mt); } const n = low ? 2 : 5; for (let j = 0; j < n; j++) { const u = (j + 0.5) / n, x = A.x + (B.x - A.x) * u + A.nx * (w0 + (w1 - w0) * u), z = A.z + (B.z - A.z) * u + A.nz * (w0 + (w1 - w0) * u), y = A.y + (B.y - A.y) * u - 0.3, E = (e, d) => [x + A.nx * e + A.tx * d, y, z + A.nz * e + A.tz * d], kk = under_ ? near(A.s + (B.s - A.s) * u) * 0.5 : 0.62; lay.quad(E(-1.2, -0.13), E(-1.2, 0.13), E(1.2, 0.13), E(1.2, -0.13), rgb('#9a948a'), [kk, kk, kk, kk]); } }
    }
    for (const s of l.pil) if (s >= a && s < b && l.gapTo(s) > BOX + 1 && !over(s, ENDZ + 30)) { const q = l.mid(s), x = q.x - cx.x, z = q.z - cx.z, y = q.y - 1.3, nx = -q.tz, nz = q.tx, W = l.wide(s) + 1.6, R = (u, v, Y) => [x + nx * u + q.tx * v, Y, z + nz * u + q.tz * v], wall4 = (u0, v0, y0, u1, v1, y1) => { const A = [[-u0, -v0], [u0, -v0], [u0, v0], [-u0, v0]], B = [[-u1, -v1], [u1, -v1], [u1, v1], [-u1, v1]]; for (let i = 0; i < 4; i++) { const j = (i + 1) % 4; c.quad(R(...A[i], y0), R(...A[j], y0), R(...B[j], y1), R(...B[i], y1), mul(grey, 0.95), [0.8, 0.8, 1, 1]); } }; const cap = Math.max(0.5, y - 2.2); wall4(1.15, 0.8, 0, 1.0, 0.7, cap); wall4(1.0, 0.7, cap, W, 0.9, y - 0.35); wall4(W, 0.9, y - 0.35, W, 0.9, y); pillars.push([q.x, q.z, 1.2]); }
    for (const s of [0, l.len]) if (s >= a - 1 && s <= b + 1) { const q = l.mid(clamp(s, 0.1, l.len - 0.1)), W = l.wide(s) + 2.1, k = s ? 1 : -1, x = q.x - cx.x, z = q.z - cx.z, nx = -q.tz, nz = q.tx, y = q.y, H = y > 0 ? 1.4 : 4.6, f = y > 0 ? c : t; const pts = [[x - nx * W, y - 0.45, z - nz * W], [x + nx * W, y - 0.45, z + nz * W], [x + nx * W, y + H, z + nz * W], [x - nx * W, y + H, z - nz * W]]; f.quad(...pts, mul(grey, 0.5)); f.quad(...pts.reverse(), mul(grey, 0.5)); for (const o of [-1, 1]) { const X = x + nx * o * l.wide(s) - q.tx * k * 1.2, Z = z + nz * o * l.wide(s) - q.tz * k * 1.2; p.box(X - 0.7, X + 0.7, y + 0.5, y + 1.0, Z - 0.7, Z + 0.7, rgb('#b3261e')); } } // buffers at the end of the line
    const g = new T.Group(); g.position.set(cx.x, 0, cx.z); for (const [bf, mt, sh] of [[t, M.tunnel, 0], [c, M.conc, 1], [m, M.metal, 0], [gl, M.glow, 0], [p, M.paint, 0]]) { const q = bf.mesh(mt); if (q) { if (sh) shadowed(q); g.add(q); } } const k = mask.mesh(M.mask, 1); if (k) g.add(k); g.updateMatrixWorld(true); g.traverse((o) => { o.matrixAutoUpdate = false; });
    return { group: g, walls, pillars, under: at.every((q) => q.y < -5.3), dispose() { g.traverse((o) => o.geometry?.dispose()); } };
  }

  /** what polished stone, glass and steel reflect below ground */
  function lampRoom(renderer) { const s = new T.Scene(), add = (w, h, d, x, y, z, c, side = T.FrontSide) => { const m = new T.Mesh(new T.BoxGeometry(w, h, d), new T.MeshBasicMaterial({ color: c, side })); m.position.set(x, y, z); s.add(m); }; add(16, 8, 60, 0, 1.5, 0, new T.Color('#6d655a'), T.BackSide); for (let z = -24; z <= 24; z += 6) add(3, 0.1, 1.4, 0, 5, z, new T.Color(9, 8, 6.4)); for (const x of [-7, 7]) add(0.1, 1, 50, x, 3, 0, new T.Color(1.6, 1.5, 1.3)); const pm = new T.PMREMGenerator(renderer), e = renderer.toneMappingExposure, r = pm.fromScene(s, 0.02, 0.1, 100); renderer.toneMappingExposure = e; pm.dispose(); s.traverse((o) => { o.geometry?.dispose(); o.material?.dispose(); }); return r; }
  return { M, Buf, rgb, mul, light, station, parts, piece, tick, sign, canvas, asTex, board, lampRoom, rail: rail_, dispose() { ways.dispose(); for (const m of Object.values(M)) m.dispose(); for (const t of [marble, floorT, conc]) t.dispose(); } };
}
