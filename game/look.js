// How the city looks: surface textures, facades, sky, haze and quality levels. Used by city.js.

export const QUALITY = {
  low: { name: 'Past', radius: 1000, fine: 230, poles: 260, lamps: 0, near: 48, mid: 160, shadow: 1024, reach: 50, tex: 512, fac: 256, relief: false, rooms: false, detail: 70, grass: 0, post: 0, ratio: 1.25 },
  medium: { name: 'Oʻrta', radius: 1500, fine: 340, poles: 420, lamps: 3, near: 60, mid: 260, shadow: 2048, reach: 95, tex: 512, fac: 512, relief: true, rooms: true, detail: 130, leaf: 2048, grass: 28, post: 1, ratio: 1.25 },
  high: { name: 'Yuqori', radius: 2000, fine: 520, poles: 700, lamps: 5, near: 115, mid: 400, shadow: 4096, reach: 170, tex: 1024, fac: 512, relief: true, rooms: true, detail: 190, leaf: 2048, grass: 45, post: 2, ratio: 1.75 },
};

// top, low: sky overhead and at the horizon; env: strength of sky light; exp: exposure
// The whole day, by the hour: colours are mixed between these lines. Night ends and starts with the sun just under the horizon.
export const HOURS = [
  [0, { top: '#080c1a', low: '#343a4c', sun: '#93abf0', sunI: 1.1, env: 3.1, fill: 1.4, night: 1, exp: 2, cloud: 0.38 }],
  [4.6, { top: '#0a1022', low: '#363c50', sun: '#93abf0', sunI: 0.9, env: 2.9, fill: 1.3, night: 1, exp: 1.95, cloud: 0.4 }],
  [5.6, { top: '#26396f', low: '#c98a78', sun: '#ff9a62', sunI: 0, env: 1.5, fill: 0.7, night: 0.6, exp: 1.25, cloud: 0.5 }],
  [6.5, { top: '#4f86c8', low: '#e6cdb0', sun: '#ffc794', sunI: 3.6, env: 1.7, fill: 0.8, night: 0.06, exp: 1.08, cloud: 0.4 }],
  [7.6, { top: '#4781f0', low: '#aecbf6', sun: '#ffe9cf', sunI: 4.8, env: 1.25, fill: 0.85, night: 0, exp: 1, cloud: 0.3 }], // the drive filmed in Tashkent that the look follows: clear, light blue down to the roofs, neutral light
  [12, { top: '#3f7aee', low: '#a9c9f8', sun: '#fff4e4', sunI: 5, env: 1.2, fill: 0.85, night: 0, exp: 1, cloud: 0.26 }],
  [16.9, { top: '#4781f0', low: '#b4cdf2', sun: '#ffeace', sunI: 4.9, env: 1.3, fill: 0.85, night: 0, exp: 1, cloud: 0.34 }],
  [17.9, { top: '#4a80c4', low: '#e8cfae', sun: '#ffc58a', sunI: 4.4, env: 1.7, fill: 0.8, night: 0.08, exp: 1.06, cloud: 0.42 }],
  [18.5, { top: '#3c5c9c', low: '#eca67c', sun: '#ff9a58', sunI: 3, env: 2, fill: 0.95, night: 0.4, exp: 1.2, cloud: 0.48 }],
  [19, { top: '#2b4274', low: '#bb8478', sun: '#ff7a4a', sunI: 0, env: 2.1, fill: 0.9, night: 0.75, exp: 1.5, cloud: 0.55 }],
  [20.2, { top: '#0f1730', low: '#464a62', sun: '#93abf0', sunI: 0.9, env: 2.9, fill: 1.3, night: 1, exp: 1.95, cloud: 0.42 }],
  [24, { top: '#080c1a', low: '#343a4c', sun: '#93abf0', sunI: 1.1, env: 3.1, fill: 1.4, night: 1, exp: 2, cloud: 0.38 }],
];
export const DAWN = 5.6, DUSK = 19; // the sun and the moon change places here, while neither gives light

export const SURF = { asphalt: 0, paving: 1, grass: 2, soil: 3, concrete: 4, plaster: 5, roof: 6, bitumen: 7, bark: 8 };
const METRES = [5, 2.2, 2.4, 4.4, 3, 2, 2, 3, 1];

// Haze: thin over the first kilometre, closed at the far edge. Every material in the scene uses it, the cars and people too.
export function patchHaze(THREE) {
  const c = THREE.ShaderChunk; if (c.opaque_fragment.includes('hazeK')) return;
  c.opaque_fragment += `
  gl_FragColor.rgb = min(gl_FragColor.rgb, vec3(3.5)); // one glinting sample must not turn a whole edge white
#ifdef USE_FOG
  #ifdef FOG_EXP2
    float hazeK = 1. - exp(-fogDensity * fogDensity * vFogDepth * vFogDepth);
  #else
    float hazeK = max(.9 * (1. - exp(-pow(vFogDepth / (fogFar * .85), 1.5))), smoothstep(fogFar * .78, fogFar, vFogDepth));
  #endif
  vec3 hazeC = fogColor;
  #ifdef TONE_MAPPING
    hazeC = mix(pow((hazeC + .055) / 1.055, vec3(2.4)), hazeC / 12.92, vec3(lessThanEqual(hazeC, vec3(.04045)))); // three hands it over encoded when drawing to the screen
  #endif
  gl_FragColor.rgb = mix(gl_FragColor.rgb, hazeC, hazeK);
#endif`;
  c.fog_fragment = '';
}

export function createLook({ THREE, base, q, noise, uni }) {
  const array = (n, layers, srgb) => {
    const t = new THREE.DataArrayTexture(new Uint8Array(n * n * 4 * layers).fill(128), n, n, layers);
    return Object.assign(t, { format: THREE.RGBAFormat, colorSpace: srgb ? THREE.SRGBColorSpace : THREE.NoColorSpace, wrapS: THREE.RepeatWrapping, wrapT: THREE.RepeatWrapping, magFilter: THREE.LinearFilter, minFilter: THREE.LinearMipmapLinearFilter, generateMipmaps: true, anisotropy: srgb ? 8 : 4, needsUpdate: true });
  };
  // ---------- surfaces, from tex/<name>_c.jpg and tex/<name>_n.jpg
  const names = Object.keys(SURF), sC = array(q.tex, names.length, true), sN = array(q.relief ? 512 : 4, names.length, false), mean = names.map(() => new THREE.Vector3(1, 1, 1));
  const px = (img, n) => { const c = document.createElement('canvas'); c.width = c.height = n; const g = c.getContext('2d', { willReadFrequently: true }); g.drawImage(img, 0, 0, n, n); return g.getImageData(0, 0, n, n).data; };
  const image = (u) => new Promise((ok, no) => { const i = new Image(); i.crossOrigin = 'anonymous'; i.onload = () => ok(i); i.onerror = () => no(new Error(u)); i.src = u; });
  const lin = (v) => { v /= 255; return v < 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; };
  const ready = Promise.all(names.map(async (nm, l) => {
    const a = px(await image(`${base}tex/${nm}_c.jpg`), q.tex); sC.image.data.set(a, l * q.tex * q.tex * 4);
    let r = 0, g = 0, b = 0, k = 0; for (let i = 0; i < a.length; i += 4 * 37) { r += lin(a[i]); g += lin(a[i + 1]); b += lin(a[i + 2]); k++; } mean[l].set(r / k, g / k, b / k);
    if (q.relief) sN.image.data.set(px(await image(`${base}tex/${nm}_n.jpg`), 512), l * 512 * 512 * 4);
  })).then(() => { sC.needsUpdate = sN.needsUpdate = true; });
  const U = { sC: { value: sC }, sN: { value: sN }, sMean: { value: mean }, sM: { value: METRES }, noi: { value: noise }, time: uni.time, night: uni.night, sunDir: uni.sunDir, sunCol: uni.sunCol, wet: uni.wet, rings: { value: Array.from({ length: 16 }, () => new THREE.Vector4()) }, ringN: { value: 0 } }; // rings on the water: x, z, age, strength; city/craft/splash.js fills them
  const GLSL = `precision highp sampler2DArray; uniform sampler2DArray sC, sN; uniform vec3 sMean[${names.length}]; uniform float sM[${names.length}]; uniform sampler2D noi; uniform float time, night; uniform vec3 sunDir, sunCol;
    float h21(vec2 p){ p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
    vec3 surfC(int l, vec2 p){ // colour relative to the average; a second, turned copy hides the repeats
      vec2 u = p / sM[l], w = mat2(.8, .6, -.6, .8) * u * .43 + .37; float k = smoothstep(.42, .58, texture2D(noi, p * .031).r);
      return mix(texture(sC, vec3(u, float(l))).rgb, texture(sC, vec3(w, float(l))).rgb, l == 1 || l == 6 || l == 7 ? 0. : k * .8) / sMean[l]; }
    vec3 surfN(int l, vec2 p){ return texture(sN, vec3(p / sM[l], float(l))).xyz; }`;

  // ---------- facades: every layer holds 4 bays x 4 floors (12.8 m x 12.4 m). Colour, glass mask; slope, roughness.
  const N = q.fac, B = N / 4, m = B / 3.2; let sd = 11; const rnd = () => ((sd = (sd * 16807) % 2147483647) / 2147483647);
  const cc = document.createElement('canvas'), hc = document.createElement('canvas'), gc = document.createElement('canvas'); for (const c of [cc, hc, gc]) c.width = c.height = N;
  const [g, h, gl] = [cc, hc, gc].map((c) => c.getContext('2d', { willReadFrequently: true }));
  const grey = (v) => `rgb(${v},${v},${v})`;
  let ox = 0, oy = 0; // metres; y runs down from the top of the floor
  const box = (x, y, w, hh, c, z) => { const a = [ox + x * m, oy + y * m, w * m, hh * m]; if (c) { g.fillStyle = c; g.fillRect(...a); } if (z !== undefined) { h.fillStyle = grey(z); h.fillRect(...a); } };
  const glass = (x, y, w, hh, z = 88) => { const a = [ox + x * m, oy + y * m, w * m, hh * m]; g.fillStyle = '#20262b'; g.fillRect(...a); h.fillStyle = grey(z); h.fillRect(...a); gl.fillStyle = '#fff'; gl.fillRect(...a); };
  const over = (x, y, w, hh, c, z) => { box(x, y, w, hh, c, z); gl.fillStyle = '#000'; gl.fillRect(ox + x * m, oy + y * m, w * m, hh * m); }; // something in front of glass
  const shade = (x, y, w, hh, a) => { g.fillStyle = `rgba(40,32,24,${a})`; g.fillRect(ox + x * m, oy + y * m, w * m, hh * m); };
  const window_ = (x, y, w, hh, frame = '#ece9e2', parts = [0.36], bar = 0) => {
    box(x - 0.07, y - 0.07, w + 0.14, hh + 0.14, null, 104); shade(x - 0.05, y - 0.05, w + 0.1, 0.08, 0.35); glass(x, y, w, hh, 84);
    const f = 0.065; for (const [a, b, c, d] of [[x, y, w, f], [x, y + hh - f, w, f], [x, y, f, hh], [x + w - f, y, f, hh], ...parts.map((p) => [x + w * p - f / 2, y, f, hh])]) over(a, b, c, d, frame, 98);
    if (bar) over(x, y + hh * bar, w, f, frame, 98);
    box(x - 0.1, y + hh, w + 0.2, 0.07, '#b9b6af', 158); shade(x - 0.06, y + hh + 0.07, w + 0.12, 0.22, 0.16); shade(x, y + hh + 0.29, 0.1, 0.5, 0.1); shade(x + w - 0.1, y + hh + 0.29, 0.1, 0.5, 0.1);
  };
  const each = (f) => { for (let y = 0; y < 4; y++) for (let x = 0; x < 4; x++) { ox = x * B; oy = y * B; f(x, y); } ox = oy = 0; };
  const PVC = '#efeeea', WOOD = '#8d6a49', LAYERS = [
    () => {},
    () => each((x, y) => { if (x % 2 === 0) window_(0.75, 0.75, 1.5, 1.45, (x + y) % 3 ? PVC : '#5d7f95', [0.5], (x + y) % 3 ? 0 : 0.28); }), // 1 house
    () => each((x, y) => { // 2 large-panel block
      box(0, 0, 3.2, 0.035, '#8f887c', 96); box(0, 0, 0.035, 3.1, '#8f887c', 96); shade(0.03, 0.035, 0.12, 3.05, 0.07); shade(0, 0.04, 3.2, 0.1, 0.09);
      if (x % 2) window_(0.35, 0.7, 2.5, 2.1, rnd() < 0.7 ? PVC : WOOD, [0.3, 0.62], 0.42); else window_(0.7, 0.8, 1.75, 1.5, rnd() < 0.65 ? PVC : rnd() < 0.5 ? WOOD : '#6f8f9c', [0.36]); }),
    () => each((x, y) => { // 3 panjara: lattice sun screens
      box(0, 0, 3.2, 0.12, '#ddd5c4', 176); shade(0, 0.12, 3.2, 0.2, 0.26);
      if (x % 2) { window_(0.6, 0.75, 1.9, 1.55, rnd() < 0.6 ? PVC : WOOD, [0.36]); return; }
      box(0.12, 0.3, 2.96, 2.6, '#8b8171', 60); glass(0.6, 0.6, 2, 1.7, 40); shade(0.12, 0.3, 2.96, 0.5, 0.45);
      const d = 0.62; for (let i = 0; i < 5; i++) for (let j = 0; j < 4; j++) for (const [c, k, o] of [['#ebe5d6', 0.085, h], ['', 0.085, h]]) {
        const X = ox + (0.15 + i * d + d / 2 - 0.02) * m, Y = oy + (0.32 + j * d + d / 2 + 0.02) * m, R = (d / 2) * m, path = (t) => { t.beginPath(); t.moveTo(X, Y - R); t.quadraticCurveTo(X + R * 0.35, Y - R * 0.35, X + R, Y); t.quadraticCurveTo(X + R * 0.35, Y + R * 0.35, X, Y + R); t.quadraticCurveTo(X - R * 0.35, Y + R * 0.35, X - R, Y); t.quadraticCurveTo(X - R * 0.35, Y - R * 0.35, X, Y - R); t.closePath(); t.lineWidth = k * m; t.stroke(); };
        g.strokeStyle = '#ebe5d6'; path(g); h.strokeStyle = grey(180); path(h); gl.strokeStyle = '#000'; path(gl); break; }
      for (const a of [[0.08, 0.26, 3.04, 0.1], [0.08, 2.84, 3.04, 0.1], [0.08, 0.26, 0.1, 2.66], [3.02, 0.26, 0.1, 2.66]]) over(...a, '#e4ddcd', 184); }),
    () => { glass(0, 0, 12.8, 12.4, 128); for (let i = 0; i < 8; i++) over(i * 1.6 - 0.03, 0, 0.06, 12.4, '#59646b', 146); for (let i = 0; i < 4; i++) { over(0, i * 3.1 - 0.03, 12.8, 0.06, '#59646b', 146); over(0, i * 3.1 + 2.3, 12.8, 0.05, '#59646b', 146); box(0, i * 3.1 + 2.35, 12.8, 0.72, '#2f3b42'); } }, // 4 curtain wall
    () => each((x) => { box(0, 0, 0.5, 3.1, '#f1ebdd', 190); box(2.7, 0, 0.5, 3.1, '#f1ebdd', 190); shade(0.5, 0, 0.16, 3.1, 0.2); box(0.5, 0, 2.2, 3.1, '#cfc6b4', 108); window_(0.62, 0.35, 1.96, 1.95, '#d9d6cd', [0.33, 0.67], 0.3); box(0.5, 2.55, 2.2, 0.5, '#b8ad99', 100); }), // 5 public building with fins
    () => { for (let i = 0; i < 64; i++) { box(i * 0.2, 0, 0.1, 12.4, 'rgba(255,255,255,.10)', 150); box(i * 0.2 + 0.1, 0, 0.1, 12.4, 'rgba(30,40,50,.10)', 116); } each((x, y) => { if (y % 2 === 0) window_(0.3, 0.7, 2.6, 0.95, '#7f878b', [0.25, 0.5, 0.75]); }); }, // 6 shed
    () => { // 7 old brick with tiled arches
      for (let r = 0; r < 124; r++) { const o = (r % 2) * 0.13; for (let i = -1; i < 50; i++) { const v = rnd(); box(i * 0.26 + o, r * 0.1, 0.25, 0.085, `rgba(${150 + v * 60 | 0},${110 + v * 50 | 0},${70 + v * 40 | 0},.42)`, 136 + v * 10); } }
      for (let x = 0; x < 4; x++) for (let y = 0; y < 2; y++) { const X = (x * 3.2 + 1.6) * m, Y = y * 6.2 * m; const arch = (t, w, top, c) => { t.fillStyle = c; t.beginPath(); t.moveTo(X - w * m, Y + 5.8 * m); t.lineTo(X - w * m, Y + (top + 1.3) * m); t.quadraticCurveTo(X - w * 0.85 * m, Y + (top + 0.45) * m, X, Y + top * m); t.quadraticCurveTo(X + w * 0.85 * m, Y + (top + 0.45) * m, X + w * m, Y + (top + 1.3) * m); t.lineTo(X + w * m, Y + 5.8 * m); t.fill(); };
        arch(g, 1.35, 0.5, '#1c7f95'); arch(h, 1.35, 0.5, grey(150)); for (let k = 0; k < 90; k++) { g.fillStyle = ['#e9dfc4', '#2fa5ae', '#123f77'][k % 3]; g.fillRect(X + (rnd() < 0.5 ? -1.33 + rnd() * 0.25 : 1.05 + rnd() * 0.25) * m, Y + (2 + rnd() * 3.6) * m, 0.07 * m, 0.07 * m); }
        arch(g, 1.02, 0.95, '#c9ae80'); arch(h, 1.02, 0.95, grey(84)); ox = X - 1.6 * m; oy = Y; window_(1.1, 3, 1, 2.4, WOOD, [0.5], 0.3); ox = oy = 0; } },
    () => each((x, y) => { // 8 shop fronts, one kind per row
      const f = ['#3b4247', '#e9e7e1', '#7a4a2c', '#2d5e57'][y]; box(0, 0, 3.2, 3.1, ['#8b8d8c', '#d9d3c6', '#b7a68a', '#c7c3b8'][y], 140); box(0, 0.05, 3.2, 0.75, ['#23282c', '#b23327', '#e3dccb', '#17534b'][y], 178); shade(0, 0.8, 3.2, 0.14, 0.4);
      if (x === 1) { glass(0.55, 0.95, 2.1, 2.1, 90); for (const a of [[0.5, 0.92, 0.08, 2.18], [1.56, 0.92, 0.08, 2.18], [2.62, 0.92, 0.08, 2.18], [0.5, 0.9, 2.2, 0.08]]) over(...a, f, 120); over(1.38, 1.9, 0.05, 0.5, '#c9c9c9', 150); over(1.77, 1.9, 0.05, 0.5, '#c9c9c9', 150); }
      else { glass(0.15, 0.95, 2.9, 1.75, 90); for (const a of [[0.12, 0.92, 0.07, 1.8], [1.58, 0.92, 0.07, 1.8], [3.01, 0.92, 0.07, 1.8], [0.12, 0.9, 2.96, 0.07], [0.12, 2.68, 2.96, 0.08]]) over(...a, f, 120); if (rnd() < 0.5) over(0.3, 1.25, 1.1, 0.9, ['#e7c34a', '#d94f3a', '#3f8fc4', '#f2f0ea'][x], 92); } }),
    () => { // 9 brick block, five floors
      for (let r = 0; r < 164; r++) { const o = (r % 2) * 0.13; for (let i = -1; i < 50; i++) { const v = rnd(); box(i * 0.26 + o, r * 0.0756, 0.248, 0.064, `rgba(${148 + v * 70 | 0},${120 + v * 55 | 0},${88 + v * 45 | 0},.5)`, 134 + v * 8); } }
      each((x) => { if (x % 2) { box(0.15, 0.25, 2.9, 2.7, '#7d7364', 70); shade(0.15, 0.25, 2.9, 0.6, 0.4); window_(0.35, 0.65, 1.7, 1.5, PVC, [0.5]); box(2.2, 0.65, 0.65, 2.2, '#c9c2b2', 76); } else window_(0.65, 0.75, 1.8, 1.5, rnd() < 0.7 ? PVC : WOOD, [0.34, 0.67]); }); },
    () => each((x) => { // 10 new building: cladding and tall windows
      const c = x % 4 === 3 ? '#8a6a50' : '#e6e2da'; box(0, 0, 3.2, 3.1, c, 134); for (let i = 0; i < 4; i++) box(0, i * 0.775, 3.2, 0.02, '#5f5a52', 90); for (const a of [0, 1.6]) box(a, 0, 0.02, 3.1, '#5f5a52', 90);
      window_(0.45, 0.4, 2.2, 2.45, '#3a3f43', [0.33, 0.67]); if (x % 2) { for (let i = 0; i < 16; i++) over(0.42 + i * 0.145, 1.85, 0.025, 1.0, '#2c2f31', 178); over(0.38, 1.8, 2.34, 0.06, '#2c2f31', 186); } }),
    () => each((x, y) => { // 11 ground floor of a block: entrance or barred window
      box(0, 2.4, 3.2, 0.7, '#8d857a', 158); if (x === 1) { box(0.6, 0.45, 2, 0.16, '#a29c92', 220); shade(0.6, 0.61, 2, 0.25, 0.45); box(0.95, 0.85, 1.3, 2.25, ['#5b4a3a', '#3f5a52', '#6a6d70', '#4b3b34'][y], 92); box(1.02, 0.95, 0.55, 2.1, 'rgba(255,255,255,.07)', 100); over(1.5, 1.95, 0.05, 0.22, '#c9c9c9', 140); }
      else { window_(0.7, 0.6, 1.75, 1.4, rnd() < 0.7 ? PVC : WOOD, [0.36]); if (rnd() < 0.7) for (let i = 0; i < 9; i++) over(0.72 + i * 0.21, 0.6, 0.028, 1.4, '#d8d6d0', 170); } }),
    // 12 to 17: the fronts of named buildings (famous.js), drawn after photographs of Tashkent
    () => { // 12 brick of the 1880s to 1910s: round-headed windows under brick brows, a belt between the floors
      for (let r = 0; r < 164; r++) { const o = (r % 2) * 0.13; for (let i = -1; i < 50; i++) { const v = rnd(); box(i * 0.26 + o, r * 0.0756, 0.248, 0.064, `rgba(${165 + v * 60 | 0},${135 + v * 50 | 0},${95 + v * 40 | 0},.42)`, 134 + v * 8); } }
      each(() => { const X = ox + 1.6 * m, arch = (t, w, top, c) => { t.fillStyle = c; t.beginPath(); t.arc(X, oy + (top + w) * m, w * m, Math.PI, 0); t.lineTo(X + w * m, oy + 2.42 * m); t.lineTo(X - w * m, oy + 2.42 * m); t.fill(); };
        arch(g, 0.86, 0.3, 'rgba(255,248,232,.75)'); arch(h, 0.86, 0.3, grey(176)); arch(g, 0.66, 0.5, '#efe9dc'); arch(h, 0.66, 0.5, grey(110)); arch(g, 0.58, 0.58, '#20262b'); arch(h, 0.58, 0.58, grey(80)); arch(gl, 0.58, 0.58, '#fff');
        over(1.57, 0.58, 0.06, 1.84, '#efeae0', 104); over(1.02, 1.28, 1.16, 0.06, '#efeae0', 104); box(0.85, 2.42, 1.5, 0.12, '#e9dfc9', 184); shade(0.85, 2.54, 1.5, 0.12, 0.3); box(0, 2.86, 3.2, 0.08, 'rgba(255,248,232,.8)', 178); box(0, 2.98, 3.2, 0.12, 'rgba(255,248,232,.8)', 190); for (let i = 0; i < 12; i++) box(i * 0.267 + 0.05, 2.78, 0.13, 0.09, 'rgba(255,248,232,.7)', 170); shade(0, 0, 3.2, 0.12, 0.25); }); },
    () => each((x, y) => { // 13 plaster of the 1930s to 1950s: high windows in frames, brows on every second floor
      box(0.62, 0.3, 1.96, 2.3, '#fffaf0', 160); shade(0.62, 2.6, 1.96, 0.1, 0.2); window_(0.82, 0.48, 1.56, 1.95, '#e8e2d5', [0.5], 0.3); box(0.5, 2.52, 2.2, 0.12, '#fffaf0', 196);
      if (y % 2) { box(0.45, 0.08, 2.3, 0.14, '#fffaf0', 214); shade(0.45, 0.22, 2.3, 0.14, 0.3); box(0.55, 0.22, 0.14, 0.24, '#f3ecdf', 200); box(2.51, 0.22, 0.14, 0.24, '#f3ecdf', 200); } else { box(1.42, 0.12, 0.36, 0.36, '#fffaf0', 210); }
      if (y === 3) box(0, 2.9, 3.2, 0.2, '#fffaf0', 196); for (let i = 1; i < 4; i++) shade(0, i * 0.775, 3.2, 0.012, 0.12); }),
    () => { for (let y = 0; y < 4; y++) { const Y = y * 3.1; glass(0, Y + 0.75, 12.8, 1.5, 84); for (let i = 0; i < 16; i++) over(i * 0.8 - 0.03, Y + 0.75, 0.06, 1.5, '#c9ccca', 110); for (const q of [0.73, 1.2, 2.22]) over(0, Y + q, 12.8, 0.05, '#c9ccca', 112); box(0, Y + 2.27, 12.8, 0.1, '#d9d4c8', 176); shade(0, Y + 2.37, 12.8, 0.16, 0.22); for (let i = 0; i < 5; i++) shade(i * 3.2 - 0.01, Y + 2.3, 0.025, 1.55, 0.3); } }, // 14 ribbon windows
    () => each(() => { // 15 egg-crate of concrete sun breakers before deep loggias
      box(0, 0, 3.2, 3.1, '#6f685d', 40); for (const q of [0, 1.6]) { glass(q + 0.34, 0.7, 0.98, 1.6, 30); over(q + 0.8, 0.7, 0.05, 1.6, '#b9b6ae', 40); shade(q + 0.1, 0.1, 1.4, 0.7, 0.5); }
      for (const q of [0, 1.6]) { over(q - 0.12, 0, 0.26, 3.1, '#f6f0e4', 214); shade(q + 0.14, 0.2, 0.18, 2.9, 0.35); } over(3.08, 0, 0.12, 3.1, '#f6f0e4', 214); over(0, 0, 3.2, 0.22, '#fffaf0', 224); over(0, 2.62, 3.2, 0.1, '#e9e2d3', 200); shade(0, 0.22, 3.2, 0.2, 0.4); }),
    () => { for (let y = 0; y < 2; y++) for (let x = 0; x < 4; x++) { // 16 pointed bays two floors high, white, blue glass
      const X = (x * 3.2 + 1.6) * m, Y = y * 6.2, arch = (t, w, top, c) => { t.fillStyle = c; t.beginPath(); t.moveTo(X - w * m, (Y + 5.9) * m); t.lineTo(X - w * m, (Y + top + 1.5) * m); t.quadraticCurveTo(X - w * 0.9 * m, (Y + top + 0.5) * m, X, (Y + top) * m); t.quadraticCurveTo(X + w * 0.9 * m, (Y + top + 0.5) * m, X + w * m, (Y + top + 1.5) * m); t.lineTo(X + w * m, (Y + 5.9) * m); t.fill(); };
      arch(g, 1.36, 0.35, '#d9d6cc'); arch(h, 1.36, 0.35, grey(172)); arch(g, 1.16, 0.6, '#5f7f95'); arch(h, 1.16, 0.6, grey(84)); arch(gl, 1.16, 0.6, '#fff'); ox = x * B; oy = y * 2 * B; for (const q of [0.98, 1.57, 2.16]) over(q, 1.2, 0.06, 4.7, '#e3e4e0', 110); for (const q of [2, 2.95, 4.3, 5.2]) over(0.44, q, 2.32, 0.06, '#e3e4e0', 110); over(0.44, 3.1, 2.32, 0.7, '#cfd3d1', 118); for (let i = 0; i < 5; i++) for (let j = 0; j < 2; j++) box(0.6 + i * 0.42, 3.2 + j * 0.26, 0.2, 0.16, '#a9b4b8', 100); box(0, 0, 3.2, 0.16, '#fff', 190); ox = oy = 0; } },
    () => { for (let x = 0; x < 4; x++) { const q = x * 3.2; glass(q + 0.85, 0, 1.5, 12.4, 70); for (const u of [0.82, 1.57, 2.32]) over(q + u, 0, 0.06, 12.4, '#7d8a92', 96); for (let y = 0; y < 4; y++) { over(q + 0.85, y * 3.1 + 2.35, 1.5, 0.7, '#7f95a3', 92); over(q + 0.85, y * 3.1 + 0.9, 1.5, 0.05, '#7d8a92', 96); } box(q - 0.0, 0, 0.8, 12.4, '#fbf6ea', 178); box(q + 2.4, 0, 0.8, 12.4, '#fbf6ea', 178); box(q + 0.24, 0, 0.32, 12.4, '#fffcf4', 214); box(q + 2.64, 0, 0.32, 12.4, '#fffcf4', 214); shade(q + 0.8, 0, 0.12, 12.4, 0.3); for (let i = 0; i < 16; i++) { shade(q, i * 0.775, 0.8, 0.012, 0.16); shade(q + 2.4, i * 0.775, 0.8, 0.012, 0.16); } } }, // 17 pale stone piers with upright strips of blue glass
    () => { box(0, 0, 12.8, 12.4, '#fff', 128); for (let x = 0; x < 8; x++) for (let y = 0; y < 8; y++) { shade(x * 1.6, y * 1.55, 1.6, 1.55, 0.02 + rnd() * 0.12); } gl.fillStyle = grey(112); gl.fillRect(ox, oy, 12.8 * m, 12.4 * m); for (let i = 0; i < 8; i++) over(i * 1.6 - 0.03, 0, 0.06, 12.4, '#8d969b', 146); for (let i = 0; i < 4; i++) { over(0, i * 3.1 - 0.03, 12.8, 0.06, '#8d969b', 146); over(0, i * 3.1 + 2.3, 12.8, 0.04, '#8d969b', 146); shade(0, i * 3.1 + 2.34, 12.8, 0.73, 0.28); } }, // 18 curtain wall of coloured glass: takes the colour of the wall
  ];
  const fC = array(N, LAYERS.length, true), fN = array(N, LAYERS.length, false);
  LAYERS.forEach((f, i) => {
    ox = oy = 0; sd = 101 + i * 977; g.fillStyle = '#fff'; g.fillRect(0, 0, N, N); h.fillStyle = grey(128); h.fillRect(0, 0, N, N); gl.fillStyle = '#000'; gl.fillRect(0, 0, N, N); f();
    const a = g.getImageData(0, 0, N, N).data, b = h.getImageData(0, 0, N, N).data, w = gl.getImageData(0, 0, N, N).data, H = (x, y) => b[(((y + N) % N) * N + ((x + N) % N)) * 4];
    for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) { // rows are flipped so that v = 0 is the ground
      const s = (y * N + x) * 4, o = (i * N * N + (N - 1 - y) * N + x) * 4, k = N / 512 * 0.035, dx = (H(x - 1, y) - H(x + 1, y)) * k, dy = (H(x, y + 1) - H(x, y - 1)) * k, l = Math.hypot(dx, dy, 1);
      fC.image.data[o] = a[s]; fC.image.data[o + 1] = a[s + 1]; fC.image.data[o + 2] = a[s + 2]; fC.image.data[o + 3] = w[s];
      fN.image.data[o] = 127.5 + (dx / l) * 127; fN.image.data[o + 1] = 127.5 + (dy / l) * 127; fN.image.data[o + 2] = w[s] ? 14 : 225; fN.image.data[o + 3] = b[s];
    }
  });
  U.fC = { value: fC }; U.fN = { value: fN };

  const patch = (mat, key, vert, frag) => { mat.onBeforeCompile = (s) => { Object.assign(s.uniforms, U); vert(s); frag(s); }; mat.customProgramCacheKey = () => key + q.relief + q.rooms; return mat; };
  const swap = (s, k, pairs) => { for (const [a, b] of pairs) s[k] = s[k].replace(a, b); };
  const VERT = [['#include <common>', '#include <common>\nattribute vec3 tuv; varying vec3 vT, vWp, vWn;'], ['#include <begin_vertex>', '#include <begin_vertex>\nvT = tuv; vWp = (modelMatrix * vec4(position, 1.)).xyz; vWn = normal;']];
  const VIEW = 'normal = normalize((viewMatrix * vec4(wn, 0.)).xyz);';

  // ---------- walls and roofs. tuv: bays / 4, floors / 4, facade layer; layers of 20 and more are plain surfaces (20 + SURF).
  // + 32 x material: 0 plaster or concrete with stains, 1 polished marble slabs, 2 metal panels, 3 travertine slabs, 4 clean paint, 5 baked brick, 6 glazed tiles with a pattern.
  const walls = patch(new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 1, metalness: 0 }), 'wall', (s) => swap(s, 'vertexShader', VERT), (s) => swap(s, 'fragmentShader', [
    ['#include <common>', `#include <common>\n${GLSL}\nuniform sampler2DArray fC, fN; uniform vec3 top, low; varying vec3 vT, vWp, vWn; float gGlass; vec3 gRoom;`],
    ['#include <map_fragment>', `
      float lay = floor(vT.z + .5), ma = floor(lay / 32.); lay -= ma * 32.; vec3 Nw = normalize(vWn), Tw = normalize(vec3(Nw.z, 0., -Nw.x) + vec3(1e-5, 0., 0.)); vec4 fx = vec4(1., 1., 1., 0.), fn = vec4(.5, .5, .88, .5); int sl = 5; vec2 sp; gRoom = vec3(0.); float up = step(.35, abs(Nw.y));
      if (up > .5) { vec2 dn = normalize(Nw.xz + vec2(1e-4)); sp = abs(Nw.y) > .97 ? vWp.xz : vec2(dot(vWp.xz, vec2(dn.y, -dn.x)), dot(vWp.xz, dn)); sl = lay > 19.5 ? int(lay) - 20 : 7; }
      else { sp = vec2(dot(vWp, Tw), -vWp.y); if (lay > 19.5) sl = int(lay) - 20; else { fx = texture(fC, vec3(vT.xy, lay)); fn = texture(fN, vec3(vT.xy, lay)); if (lay == 2. || lay == 5. || lay == 11.) sl = 4; } }
      gGlass = fx.a; vec3 sf = surfC(sl, sp + floor(vT.x * .25) * 1.7); float mac = texture2D(noi, sp * vec2(.021, .013)).r, strk = texture2D(noi, sp * vec2(.33, .021)).r;
      vec3 wall = diffuseColor.rgb * fx.rgb * mix(vec3(1.), sf, lay == 7. || lay == 9. ? .5 : 1.);
      if (up < .5 && (lay == 2. || lay == 3. || lay == 9.)) { float own = h21(floor(vT.xy * vec2(2., 4.)) + 3.7); wall *= own > .86 ? vec3(1.12, 1.1, 1.04) : own < .1 ? vec3(.9, .96, 1.) : own > .72 ? vec3(1.05, .98, .88) : vec3(1.); } // flats repaired and painted by their owners
      if (ma > .5 && (up < .5 || abs(lay - 20. - float(${SURF.plaster})) < .5)) { // cladding: slabs with fine joints, clean
        wall = diffuseColor.rgb * fx.rgb; vec2 gs = ma < 1.5 ? vec2(1.2, .6) : ma < 2.5 ? vec2(2.4, 1.2) : vec2(1.5, .75), c = sp / gs, id = floor(c), e = (.5 - abs(fract(c) - .5)) * gs; float far = smoothstep(25., 90., vFogDepth), n = h21(id + 3.1);
        if (ma > 4.5 && ma < 5.5) { gs = vec2(.27, .085); c = sp / gs; c.x += .5 * mod(floor(c.y), 2.); id = floor(c); e = (.5 - abs(fract(c) - .5)) * gs; far = smoothstep(10., 45., vFogDepth); n = h21(id + 3.1); }
        float joint = ma > 4.5 && ma < 5.5 ? (1. - smoothstep(.003, .010 + vFogDepth * .0015, min(e.x, e.y))) * (1. - far) * .38 : ma > 3.5 ? 0. : (1. - smoothstep(0., .012 + vFogDepth * .0022, min(e.x, e.y))) * (1. - far) * .42 * min(1., 14. / vFogDepth + .3);
        float grain = ma < 1.5 ? 1. - .10 * smoothstep(.5, .72, texture2D(noi, sp * vec2(.31, .23) + n * 5.).r) : ma < 2.5 ? 1. : ma < 3.5 ? .88 + .24 * texture2D(noi, sp * vec2(.09, 1.3) + n * 3.).r : .98 + .04 * strk;
        wall *= grain * (1. - joint) * (1. + (n - .5) * (ma > 5.5 ? 0. : ma > 4.5 ? .34 * (1. - far) : ma > 3.5 ? 0. : ma > 2.5 ? .12 : .06)) * (.95 + mac * .1) * mix(.9, 1., smoothstep(0., .8, vWp.y));
        if (ma > 4.5 && ma < 5.5) wall *= 1. + mac * .24; // old brick is never of one colour
        if (ma > 5.5) { vec2 g = sp * 1.15; float k = min(min(abs(fract(g.x) - .5), abs(fract(g.x * .5 + g.y * .866) - .5)), abs(fract(g.x * .5 - g.y * .866) - .5)), w = .05 + vFogDepth * .0011; wall = mix(wall, vec3(.78, .74, .62), (1. - smoothstep(w * .5, w, k)) * .6 * (1. - smoothstep(40., 130., vFogDepth))) ; wall *= .92 + .16 * h21(floor(sp * 4.)) * (1. - smoothstep(15., 50., vFogDepth)); }
      } else if (up < .5) { wall *= (.80 + mac * .4) * mix(1., .82 + strk * .36, .7); float d = smoothstep(1.3 + strk * 1.4, 0., vWp.y); wall = mix(wall, wall * vec3(.62, .55, .46), d * .75); } else wall *= .72 + mac * .56;
      diffuseColor.rgb = mix(wall, vec3(.018, .022, .026), gGlass);
      #if ${+q.rooms}
      if (gGlass > .3) { // rooms behind the glass
        vec2 cell = vT.xy * 4.; vec2 id = floor(cell); vec3 rd = normalize(vWp - cameraPosition); vec3 r = vec3(dot(rd, Tw), rd.y, max(.05, -dot(rd, Nw))); vec2 f = fract(cell); f.x = f.x; float rr = h21(id + lay * 7.), r2 = fract(rr * 57.3);
        vec3 inv = mix(vec3(-1.), vec3(1.), step(0., r)) / max(abs(r), vec3(1e-4)); float tx = ((r.x > 0. ? 1. : 0.) - f.x) * 3.2 * inv.x, ty = ((r.y > 0. ? 1. : 0.) - f.y) * 3.1 * inv.y, tz = 3.6 * inv.z, t = min(min(tx, ty), tz);
        vec3 hit = vec3(f * vec2(3.2, 3.1), 0.) + r * t; vec3 cw = mix(vec3(.55, .5, .42), vec3(.42, .5, .5), r2); vec3 room = t == ty ? (r.y > 0. ? vec3(.62) : vec3(.3, .22, .15)) : cw * (t == tz ? .8 : 1.); room *= exp(-hit.z * .55) * .55 + .06;
        room = mix(room, vec3(.05), step(.55, h21(floor(hit.xy * 1.6) + id)) * step(hit.y, 1.3) * step(1.6, hit.z) * .8);
        float cur = step(.42, rr) * smoothstep(.02, .0, abs(f.x - .5) - .5) * step(mix(.12, .5, r2), abs(f.x - .5) * (1. + r2)); vec3 cloth = mix(vec3(.72, .69, .62), vec3(.55, .42, .34), step(.8, r2)) * (.75 + .25 * sin(f.x * 90.)); room = mix(room, cloth * .5, lay == 4. || lay == 8. || lay == 18. ? 0. : cur);
        float lit = step(lay == 4. ? .7 : lay == 8. ? .25 : .52, fract(rr * 13.7)); vec3 lamp = mix(vec3(1., .66, .34), vec3(.85, .92, 1.), step(.75, fract(rr * 31.)));
        gRoom = room * (1. - night) * .30 * sunCol * .25 + room * lamp * lit * smoothstep(.2, .8, night) * 1.7; }
      #else
        gRoom = gGlass * mix(vec3(1., .62, .28), vec3(.8, .88, 1.), step(.9, h21(floor(vT.xy * 4.)))) * step(.55, h21(floor(vT.xy * 4.) + lay * 7.)) * night * .5;
      #endif`],
    ['#include <roughnessmap_fragment>', `float mt = floor(floor(vT.z + .5) / 32.), roughnessFactor = mix(mt < .5 || up > .5 ? q0(sl, sp) : mt < 1.5 ? .42 : mt < 2.5 ? .3 : mt > 5.5 ? .28 : .78, .06, gGlass);`],
    ['#include <normal_fragment_maps>', q.relief ? `{ float fade = 1. - smoothstep(60., 220., vFogDepth); vec3 dn2 = mix(surfN(sl, sp), vec3(.5, .5, 1.), step(.5, ma) * (1. - up) * .85); vec3 wn; vec2 a = (fn.xy * 2. - 1.) * fade * (1. - gGlass * .6), b = (dn2.xy * 2. - 1.) * fade * (1. - gGlass);
        if (up > .5) { vec2 dn = abs(Nw.y) > .97 ? vec2(0., 1.) : normalize(Nw.xz); wn = normalize(Nw + vec3(dn.y, 0., -dn.x) * b.x - vec3(dn.x, 0., dn.y) * b.y); }
        else { if (gGlass > .5) { vec2 pane = floor(vT.xy * vec2(8., 4.)); a += (vec2(h21(pane), h21(pane + 9.)) - .5) * .035; } wn = normalize(Nw + Tw * (a.x + b.x * .6) + vec3(0., 1., 0.) * (a.y + b.y * .6)); } ${VIEW} }` : ''],
    ['#include <emissivemap_fragment>', `if (ma > 1.5 && ma < 2.5 && up < .5) { vec3 rv = reflect(normalize(vWp - cameraPosition), Nw); totalEmissiveRadiance += diffuseColor.rgb * mix(low, top, clamp(rv.y * 1.4 + .1, 0., 1.)) * .22 * (1. - night * .9); }
      if (gGlass > .01) { vec3 rv = normalize(vWp - cameraPosition); float fr = pow(1. - abs(dot(rv, Nw)), 3.), ry = rv.y; // the open sky in the panes, brighter at a slant
        totalEmissiveRadiance += gGlass * (gRoom * (1. - fr * .6) + mix(low, top, clamp(ry * 1.6, 0., 1.)) * smoothstep(-.12, .1, ry) * (lay == 4. || lay == 18. ? .34 : .13) * (1. + fr * 1.6) * (1. - night * .8)); }`],
    ['void main() {', `float q0(int l, vec2 p){ ${q.relief ? 'return surfN(l, p).z;' : 'return .88;'} }\nvoid main() {`],
  ]));

  // ---------- ground, roads, kerbs. tuv: position across the road 0..1, number of lanes, surface
  const flat = (order, opt = {}) => {
    const mat = new THREE.MeshStandardMaterial({ vertexColors: true, depthWrite: false, roughness: 1, metalness: 0, ...opt }); mat.userData.order = order; if (order < 4) Object.assign(mat, { stencilWrite: true, stencilFunc: THREE.GreaterEqualStencilFunc, stencilRef: Math.round(order * 2) + 1, stencilZPass: THREE.ReplaceStencilOp }); // drawn from the top layer down: a pixel painted by a higher layer is skipped
    const water = order === 2, all = !!opt.color;
    return patch(mat, 'flat' + water + all, (s) => swap(s, 'vertexShader', all ? [['#include <common>', '#include <common>\nvarying vec3 vT, vWp, vWn;'], ['#include <begin_vertex>', '#include <begin_vertex>\nvT = vec3(0., 0., 3.); vWp = (modelMatrix * vec4(position, 1.)).xyz; vWn = normal;']] : VERT), (s) => swap(s, 'fragmentShader', [
      ['#include <common>', `#include <common>\n${GLSL}\nvarying vec3 vT, vWp, vWn; float gR; vec3 gN; float gMir = 0.; uniform float wet;${water ? ' uniform vec4 rings[16]; uniform int ringN;' : ''}`],
      ['#include <map_fragment>', water ? `
        vec2 w = vWp.xz; vec2 r1 = texture2D(noi, w * .11 + time * vec2(.02, .013)).rg, r2 = texture2D(noi, w * .047 - time * vec2(.011, .017)).rg, e = vec2(texture2D(noi, w * .11 + vec2(.02, 0.) + time * vec2(.02, .013)).r - r1.r + texture2D(noi, w * .047 + vec2(.02, 0.) - time * vec2(.011, .017)).r - r2.r, texture2D(noi, w * .11 + vec2(0., .02) + time * vec2(.02, .013)).r - r1.r + texture2D(noi, w * .047 + vec2(0., .02) - time * vec2(.011, .017)).r - r2.r);
        vec2 rt = vec2(0.); float foam = 0.; if (ringN > 0 && vFogDepth < 180.) { for (int i = 0; i < ringN; i++) { vec4 r = rings[i]; vec2 d = w - r.xy; float l = length(d), at = .25 + r.z * 1.25; if (l > at + 1.) continue;
          float fade = r.w * exp(-r.z * 1.1), band = exp(-pow((l - at) * 3.2, 2.)); rt += d / max(l, .05) * sin((l - at) * 11.) * band * fade * .42; foam += fade * (exp(-pow((l - at * .7) * 2.2, 2.)) * .5 + exp(-l * l * 1.5) * exp(-r.z * 1.6)) * smoothstep(.35, 1., r.w); }
          foam = clamp(foam * (.55 + .9 * h21(floor(w * 23.))), 0., .85); diffuseColor.rgb = mix(diffuseColor.rgb, vec3(.62, .68, .66), foam); }
        gN = normalize(vec3(-e.x * .5 - rt.x, 1., -e.y * .5 - rt.y)); gR = mix(.07, .8, foam);` : `
        int l = int(max(0., vT.z) + .5); vec2 p = vWp.xz; vec3 c = surfC(l, p); float n1 = texture2D(noi, p * .037).r, n2 = texture2D(noi, p * .0061).r, far = smoothstep(150., 500., vFogDepth);
        if (abs(vWn.y) < .5) c = surfC(l, vec2(vWp.x + vWp.z, vWp.y));
        ${all ? 'float gm = smoothstep(.38, .52, texture2D(noi, p * .021).r * .7 + texture2D(noi, p * .11).r * .3); if (gm > .01) { c = mix(c, surfC(2, p), gm); diffuseColor.rgb = mix(diffuseColor.rgb, vec3(.105, .135, .05), gm * .9); if (gm > .5) l = 2; }' : ''}
        c = mix(c, vec3(1.), far * .7); diffuseColor.rgb *= c * (.62 + n1 * .38 + n2 * .38); gR = .92;
        if (l == 0 && vT.y > .5) { // wheel tracks, oil between them, dust at the edges
          float x = fract(vT.x * vT.y), tr = exp(-pow((abs(x - .5) - .26) * 11., 2.)), oil = exp(-pow((x - .5) * 9., 2.)) * smoothstep(.45, .7, texture2D(noi, p * .09).r); float ed = min(vT.x, 1. - vT.x) * vT.y; diffuseColor.rgb *= 1. - tr * .13 - oil * .28; diffuseColor.rgb = mix(diffuseColor.rgb, vec3(.24, .2, .15), smoothstep(.22, .0, ed) * .35 * n1 * 2.); gR -= tr * .12 + oil * .2;
          if (vT.z < -.01 && vFogDepth < 130.) { // repairs, cracks and tar: a cell is one lane wide and 9 m long; worked out from the place, no picture is read
            float al = -vT.z, ln = floor(vT.x * vT.y), px = .004 + vFogDepth * vFogDepth * .0004, fdc = 1. - smoothstep(50., 130., vFogDepth), id = h21(vec2(ln + floor(p.x * .002) * 3., floor(al / 9.))); vec2 q = vec2(x * 3.4, mod(al, 9.));
            if (id > .7) { vec2 a = vec2(.25 + fract(id * 17.) * 1.1, .6 + fract(id * 31.) * 4.), b = a + vec2(1. + fract(id * 47.) * .9, .9 + fract(id * 71.) * 2.8); vec2 e = min(q - a, b - q); float d = min(e.x, e.y) + (n1 - .5) * .06; diffuseColor.rgb *= mix(1., fract(id * 91.) > .35 ? .74 : 1.16, smoothstep(-px, px, d) * fdc); diffuseColor.rgb *= 1. - .35 * smoothstep(.035 + px, .0, abs(d)) * fdc; }
            float wig = textureLod(noi, p * .13, clamp(log2(vFogDepth * .1), 0., 6.)).r - .5, c1 = abs(q.y - 4.5 - wig * 2.4 - (x - .5) * (id - .5) * 3.), c2 = abs((x - .5) * 3.4 + (id - .5) * 1.4 + wig * 1.3); // across the lane, and along it
            float cr = max(id < .4 ? smoothstep(.022 + px, .0, c1) : 0., id > .3 && id < .62 ? smoothstep(.018 + px * .6, .0, c2) : 0.); diffuseColor.rgb *= 1. - .5 * cr * fdc * smoothstep(.3, .5, n1); } }
        if (l == 2) { float dry = smoothstep(.5, .72, texture2D(noi, p * .017).r); diffuseColor.rgb = mix(diffuseColor.rgb, diffuseColor.rgb * vec3(1.3, 1.1, .85), dry * .4);
          float bare = smoothstep(.56, .68, textureLod(noi, p * .067 + .31, clamp(log2(vFogDepth * .05), 0., 7.)).r + (n1 - .5) * .3); diffuseColor.rgb = mix(diffuseColor.rgb, vec3(.21, .165, .11) * (.6 + dot(c, vec3(.3))), bare * .55 * (1. - far)); } // trodden earth between the grass
        if ((l == 1 || l == 2 || l == 3) && vFogDepth < 40.) { vec2 g = p * 3.1, gi = floor(g); float hh = h21(gi), sc = 1. - smoothstep(15., 40., vFogDepth); if (hh > .955) { vec2 o = fract(g) - .3 - .4 * vec2(fract(hh * 113.), fract(hh * 271.)); float an = hh * 900., ca = cos(an), sa = sin(an); o = vec2(ca * o.x + sa * o.y, (ca * o.y - sa * o.x) * 1.9); diffuseColor.rgb = mix(diffuseColor.rgb, mix(vec3(.3, .19, .05), vec3(.2, .09, .035), fract(hh * 57.)), smoothstep(.16, .12, length(o)) * sc); } } // fallen leaves
        ${q.relief ? 'vec3 s3 = surfN(l, p); float fd = 1. - smoothstep(40., 140., vFogDepth); vec2 nn = (s3.xy * 2. - 1.) * fd; gN = abs(vWn.y) > .5 ? normalize(vec3(nn.x, 1., -nn.y)) : vWn; gR = mix(gR, gR * s3.z / .88, .8);' : 'gN = vWn;'}
        gMir = 0.; if (wet > .01 && vWn.y > .5) { // rain: dark stone, puddles in the hollows, a film of water on the road
          float hard = l == 0 ? 1. : l == 1 || l == 4 ? .8 : .12, pud = smoothstep(.47, .6, texture2D(noi, p * .043).r * .75 + texture2D(noi, p * .31).r * .25) * hard;
          diffuseColor.rgb *= 1. - wet * (.3 + .25 * hard); gR = mix(gR, mix(.34, .05, pud), wet * max(hard, .25)); gN = normalize(mix(gN, vWn, wet * (.35 * hard + .6 * pud))); gMir = wet * hard * mix(.42, 1., pud); }`],
      ['#include <opaque_fragment>', q.post ? '#include <opaque_fragment>\ngl_FragColor.a = 1. - gMir;' // post.js mirrors the street there
        : '#include <opaque_fragment>\n{ float f = 1. - max(0., dot(normalize(cameraPosition - vWp), vec3(0., 1., 0.))); gl_FragColor.rgb = mix(gl_FragColor.rgb, fogColor, gMir * (.03 + .2 * f * f * f)); }'], // without it the canvas is see-through where alpha is below 1: the wet street takes the colour of the haze instead
      ['#include <roughnessmap_fragment>', 'float roughnessFactor = gR;'],
      ['#include <normal_fragment_maps>', q.relief || water ? `{ vec3 wn = gN; ${VIEW} }` : ''],
    ]));
  };

  // ---------- sky
  const skyU = { top: { value: new THREE.Color() }, low: { value: new THREE.Color() }, sun: uni.sunCol, dir: uni.sunDir, night: uni.night, wet: uni.wet, cloud: { value: 0.5 }, noi: { value: noise }, time: uni.time, env: { value: 0 }, bright: { value: 1 } };
  U.top = skyU.top; U.low = skyU.low;
  const sky = new THREE.Mesh(new THREE.SphereGeometry(4000, 48, 32), new THREE.ShaderMaterial({ side: THREE.BackSide, depthWrite: false, uniforms: skyU,
    vertexShader: 'varying vec3 d; void main(){ d = position; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.); gl_Position.z = gl_Position.w * .9999999; }', // behind everything, so only the open sky is computed
    fragmentShader: `uniform vec3 top, low, sun, dir; uniform float night, cloud, time, env, bright; uniform sampler2D noi; varying vec3 d;
      float h(float x){ return fract(sin(x * 127.1) * 43758.5); } float n(float x){ float i = floor(x), f = fract(x); return mix(h(i), h(i + 1.), f * f * (3. - 2. * f)); }
      float fb(vec2 p, float l){ float s = 0., a = .5; for (int i = 0; i < 5; i++) { s += textureLod(noi, p, max(0., l + float(i) * 1.05)).r * a; p = mat2(.8, .6, -.6, .8) * p * 2.07 + .13; a *= .5; } return s / .97; }
      void main(){ vec3 v = normalize(d), S = normalize(dir); float y = max(v.y, 0.), m = max(dot(v, S), 0.), lowS = 1. - smoothstep(.1, .5, S.y);
        vec3 c = mix(low, top, 1. - exp(-y * 4.2)); c = mix(c, low * 1.12, exp(-y * 16.) * .6);
        c += sun * (pow(m, 6.) * .035 + pow(m, 60.) * .09) * mix(1., 1.8, lowS) * (1. - night * .8);
        if (v.y > .015 && cloud > 0.) { vec2 p = v.xz / (v.y + .12) * .055 + time * .00025; float lv = log2(.028 / ((v.y + .12) * (v.y + .12))), a = fb(p, lv), k = smoothstep(1. - cloud, 1.18 - cloud * .8, a) * smoothstep(.015, .16, v.y); if (k > .003) { float lit = clamp((a - fb(p + S.xz * .012, lv)) * 5. + .62, 0., 1.);
          vec3 cl = mix(mix(top, low, .55) * .85, sun * .235 + low * .38, lit) * mix(1., .28, night * night); c = mix(c, cl + sun * pow(m, 14.) * .12, k * .82); } }
        c += sun * smoothstep(.99955, .99985, m) * (env > .5 ? 0. : mix(9., .35, night)) ;
        float a = atan(v.z, v.x), east = smoothstep(1.5, .5, abs(a + .55));             // Chimgan range, north-east
        float r = (.022 + .03 * n(a * 7. + 3.) + .014 * n(a * 23.) + .006 * n(a * 71.) + .003 * n(a * 190.)) * east, k2 = smoothstep(r * .5, r * .8, v.y + .008 * n(a * 90.) + .004 * n(a * 260.));
        if (v.y < r) { vec3 rock = mix(low, top, .3) * .92, snow = mix(low, sun * .22 + .1, .45 * (1. - night)); c = mix(low, mix(rock, snow, k2), smoothstep(0., .03, v.y) * .8); }
        vec3 q = floor(v * 260.); float st = fract(sin(dot(q, vec3(12.9, 78.2, 37.7))) * 43758.5); c += step(.9985, st) * smoothstep(.6, 1., night) * smoothstep(.05, .3, v.y) * .8;
        if (env > .5) { // what glass and paint reflect near and below the horizon: a dim street instead of sky
          float sk = .05 + .07 * n(a * 9.) + .05 * n(a * 31.); vec3 st2 = mix(vec3(.16, .145, .12) * (sun * .16 + low * .5), low * .4, .25) * mix(1., .35, night); c = mix(st2, c, smoothstep(sk - .012, sk + .012, v.y)); }
        if (env > .5) c = mix(vec3(dot(c, vec3(.2126, .7152, .0722))), c, .24 + .66 * night); else c *= bright; // a camera takes the blue out of the shade
        gl_FragColor = vec4(c, 1.);
        #include <tonemapping_fragment>
        #include <colorspace_fragment>
      }` }));
  sky.renderOrder = 12; sky.frustumCulled = false;
  return { ready, walls, flat, sky, skyU, U, patch, swap, dispose() { for (const t of [sC, sN, fC, fN]) t.dispose(); } };
}
