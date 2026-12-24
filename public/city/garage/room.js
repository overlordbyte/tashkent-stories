// The garage itself: the hall where a car stands under the lights, and the small building in the street.
// The hall is drawn on its own camera layer, so while it is open nothing of the city is drawn at all.
export const LAYER = 5, HALL = { w: 17, d: 15, h: 4.6 };

const canvas = (w, h, f) => { const c = document.createElement('canvas'); c.width = w; c.height = h; f(c.getContext('2d'), w, h); return c; };
let seed = 7; const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
// eight-pointed star pattern, as on the tiles of the old city
function girih(g, W, H, s, line) { g.strokeStyle = line; g.lineWidth = s * 0.05; g.lineJoin = 'round'; for (let y = 0; y <= H; y += s) for (let x = 0; x <= W; x += s) { for (const r of [0, Math.PI / 4]) { g.save(); g.translate(x, y); g.rotate(r); g.strokeRect(-s * 0.27, -s * 0.27, s * 0.54, s * 0.54); g.restore(); } g.save(); g.translate(x + s / 2, y + s / 2); g.rotate(Math.PI / 4); g.strokeRect(-s * 0.15, -s * 0.15, s * 0.3, s * 0.3); g.restore(); } }

/** lite: for weak graphics cards. */
export function createHall({ THREE: T, renderer, lite = false }) {
  const group = new T.Group(), bin = []; group.name = 'garaj-ichi'; const keep = (o) => (bin.push(o), o), tex = (c, rx = 1, ry = 1) => { const t = keep(new T.CanvasTexture(c)); t.colorSpace = T.SRGBColorSpace; t.wrapS = t.wrapT = T.RepeatWrapping; t.repeat.set(rx, ry); t.anisotropy = 8; return t; };
  const mat = (o) => keep(new T.MeshStandardMaterial({ roughness: 0.7, ...o })), glow = (c, k = 1) => keep(new T.MeshBasicMaterial({ color: new T.Color(c).multiplyScalar(k), fog: false }));
  const add = (geo, m, x, y, z, ry = 0) => { const o = new T.Mesh(keep(geo), m); o.position.set(x, y, z); o.rotation.y = ry; group.add(o); return o; }, box = (w, h, d, m, x, y, z, ry) => add(new T.BoxGeometry(w, h, d), m, x, y, z, ry);
  const { w: W, d: D, h: H } = HALL;

  // floor: polished concrete, slabs, old tyre marks and oil
  const floor = canvas(1024, 1024, (g) => { g.fillStyle = '#4b4d50'; g.fillRect(0, 0, 1024, 1024); for (let i = 0; i < 2600; i++) { const v = 60 + rnd() * 50; g.fillStyle = `rgba(${v},${v + 1},${v + 4},.09)`; const r = 6 + rnd() * 60; g.beginPath(); g.ellipse(rnd() * 1024, rnd() * 1024, r, r * 0.6, rnd() * 3, 0, 7); g.fill(); }
    for (let i = 0; i < 9; i++) { const x = rnd() * 1024, y = rnd() * 1024, r = 14 + rnd() * 36, q = g.createRadialGradient(x, y, 0, x, y, r); q.addColorStop(0, 'rgba(14,14,16,.5)'); q.addColorStop(1, 'rgba(14,14,16,0)'); g.fillStyle = q; g.fillRect(x - r, y - r, r * 2, r * 2); }
    g.strokeStyle = 'rgba(18,18,20,.75)'; g.lineWidth = 2.5; for (let i = 0; i <= 4; i++) { g.beginPath(); g.moveTo(i * 256, 0); g.lineTo(i * 256, 1024); g.moveTo(0, i * 256); g.lineTo(1024, i * 256); g.stroke(); } });
  const ground = add(new T.PlaneGeometry(W, D).rotateX(-Math.PI / 2), mat({ map: tex(floor, 1.4, 1.2), roughness: 0.34, metalness: 0.05, envMapIntensity: 0.75 }), 0, 0, 0); ground.receiveShadow = false;
  const bay = canvas(512, 1024, (g) => { g.clearRect(0, 0, 512, 1024); g.strokeStyle = '#ffc65c'; g.lineWidth = 9; g.strokeRect(12, 12, 488, 1000); g.save(); g.beginPath(); for (const y of [12, 962]) g.rect(12, y, 488, 50); g.clip(); g.lineWidth = 14; for (let i = -10; i < 60; i++) { g.beginPath(); g.moveTo(i * 38 - 60, 1100); g.lineTo(i * 38 + 1040, 0); g.stroke(); } g.restore(); for (let i = 0; i < 900; i++) { g.clearRect(rnd() * 512, rnd() * 1024, rnd() * 9, rnd() * 5); } });
  const lines = add(new T.PlaneGeometry(3.5, 7).rotateX(-Math.PI / 2), mat({ map: tex(bay), transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2 }), 0, 0.004, 0); lines.renderOrder = 1;

  // walls: dark panels, a lit girih frieze behind the car
  const panel = canvas(512, 512, (g) => { g.fillStyle = '#4a4f58'; g.fillRect(0, 0, 512, 512); for (let i = 0; i < 700; i++) { g.fillStyle = `rgba(${rnd() < 0.5 ? '255,255,255' : '0,0,0'},.018)`; g.fillRect(rnd() * 512, rnd() * 512, 40 + rnd() * 90, 1.5); } g.fillStyle = '#24262b'; for (let i = 0; i < 4; i++) { g.fillRect(i * 128, 0, 3, 512); } g.fillRect(0, 338, 512, 3); });
  const wall = mat({ map: tex(panel, 3, 1), roughness: 0.62, metalness: 0.25 }), side = mat({ map: tex(panel, 3, 1), roughness: 0.62, metalness: 0.25 });
  add(new T.PlaneGeometry(W, H), wall, 0, H / 2, -D / 2); add(new T.PlaneGeometry(W, H), wall, 0, H / 2, D / 2, Math.PI); add(new T.PlaneGeometry(D, H), side, -W / 2, H / 2, 0, Math.PI / 2); add(new T.PlaneGeometry(D, H), side, W / 2, H / 2, 0, -Math.PI / 2);
  const roof = add(new T.PlaneGeometry(W, D).rotateX(Math.PI / 2), mat({ color: '#101114', roughness: 0.95 }), 0, H, 0); for (let i = -3; i <= 3; i++) box(0.14, 0.24, D, mat({ color: '#1b1d21', roughness: 0.8 }), i * 2.4, H - 0.13, 0); void roof;
  const frieze = canvas(2048, 256, (g, w, h) => { g.fillStyle = '#0b1d2a'; g.fillRect(0, 0, w, h); girih(g, w, h, 64, '#2fb2bd'); g.globalAlpha = 0.5; girih(g, w, h, 128, '#ffc65c'); }), lit = tex(frieze, 1, 1);
  for (const [x, z, ry, l] of [[0, -D / 2 + 0.02, 0, W], [-W / 2 + 0.02, 0, Math.PI / 2, D], [W / 2 - 0.02, 0, -Math.PI / 2, D], [0, D / 2 - 0.02, Math.PI, W]]) { const m = keep(new T.MeshBasicMaterial({ map: lit, color: '#8a8a8a', fog: false })); add(new T.PlaneGeometry(l, 0.62), m, x, H - 0.75, z, ry); }
  const name = canvas(1024, 256, (g) => { g.clearRect(0, 0, 1024, 256); g.font = '700 118px "Unbounded","Oswald",sans-serif'; g.textAlign = 'center'; g.textBaseline = 'middle'; g.shadowColor = '#ffb02e'; g.shadowBlur = 38; g.fillStyle = '#ffdf9c'; for (let i = 0; i < 2; i++) g.fillText('TOSHKENT', 512, 92, 980); g.font = '600 62px "Oswald",sans-serif'; g.shadowColor = '#2fd6e0'; g.fillStyle = '#c5fbff'; g.fillText('T Y U N I N G', 512, 200); });
  { const m = keep(new T.MeshBasicMaterial({ map: tex(name), transparent: true, depthWrite: false, fog: false })); add(new T.PlaneGeometry(5.6, 1.4), m, 0, 2.45, -D / 2 + 0.05); add(new T.PlaneGeometry(5.6, 1.4), m, 0, 2.45, D / 2 - 0.05, Math.PI); }

  // lamps: long tubes in a row of hexagons; they are what shines in the paint
  const tube = glow('#fff6e6', 3.2), hex = (cx, cz, r, m = tube) => { for (let i = 0; i < 6; i++) { const a = (i / 6) * 6.2832, b = ((i + 1) / 6) * 6.2832, x0 = Math.cos(a) * r, z0 = Math.sin(a) * r, x1 = Math.cos(b) * r, z1 = Math.sin(b) * r; box(Math.hypot(x1 - x0, z1 - z0) - 0.06, 0.05, 0.07, m, cx + (x0 + x1) / 2, H - 0.32, cz + (z0 + z1) / 2, -Math.atan2(z1 - z0, x1 - x0)); } };
  const spots = []; for (let i = -1; i <= 1; i++) for (let j = -1; j <= 1; j++) spots.push([i * 2.08, j * 2.4 + (i ? 1.2 : 0)]); for (const [x, z] of spots) hex(x, z, 1.32);
  const strip = glow('#ffb547', 1.9); for (const s of [-1, 1]) { box(0.05, 0.05, D - 0.4, strip, s * (W / 2 - 0.06), 0.1, 0); box(W - 0.4, 0.05, 0.05, strip, 0, 0.1, s * (D / 2 - 0.06)); }

  // tools and tyres along the walls
  const red = mat({ color: '#9c1d1d', roughness: 0.38, metalness: 0.35 }), steel = mat({ color: '#9aa0a8', roughness: 0.35, metalness: 0.85 }), dark = mat({ color: '#1a1b1e', roughness: 0.75 }), rubber = mat({ color: '#0d0d0e', roughness: 0.92 }), wood = mat({ color: '#6b4527', roughness: 0.65 });
  for (const [x, z, ry] of [[-W / 2 + 0.42, -3.4, Math.PI / 2], [-W / 2 + 0.42, -1.9, Math.PI / 2], [W / 2 - 0.42, 2.4, -Math.PI / 2]]) { const c = Math.cos(ry), s = Math.sin(ry); box(1.3, 1.05, 0.62, red, x, 0.62, z, ry); box(1.34, 0.05, 0.66, dark, x, 1.17, z, ry); for (let i = 0; i < 5; i++) box(1.12, 0.02, 0.02, steel, x + s * 0.325, 0.28 + i * 0.19, z + c * 0.325, ry); }
  box(3.2, 0.08, 0.8, wood, W / 2 - 0.5, 0.95, -2.6, -Math.PI / 2); for (const z of [-4, -1.2]) box(0.08, 0.92, 0.7, steel, W / 2 - 0.5, 0.46, z, -Math.PI / 2); box(0.5, 0.34, 0.4, steel, W / 2 - 0.55, 1.16, -3.4); box(0.3, 0.18, 0.26, red, W / 2 - 0.5, 1.08, -2.2, 0.4);
  const ring = keep(new T.TorusGeometry(0.25, 0.1, lite ? 8 : 12, lite ? 18 : 28).rotateX(Math.PI / 2)); for (const [x, z, n] of [[-6.9, 5.9, 5], [-6.15, 6.3, 3], [6.8, -6.3, 4], [6.0, 6.4, 2]]) for (let i = 0; i < n; i++) { const o = new T.Mesh(ring, rubber); o.position.set(x + rnd() * 0.05, 0.11 + i * 0.205, z + rnd() * 0.05); group.add(o); }
  for (const [x, z] of [[-W / 2 + 0.35, 2.2]]) for (let k = 0; k < 2; k++) { box(0.06, 0.06, 3.4, steel, x, 1.1 + k * 0.95, z); for (let i = 0; i < 6; i++) { const o = new T.Mesh(ring, rubber); o.rotation.x = Math.PI / 2; o.position.set(x, 1.43 + k * 0.95, z - 1.42 + i * 0.57); o.rotation.y = 0; o.rotation.set(Math.PI / 2, 0, 0); group.add(o); } }
  for (const [x, z] of [[2.6, -6.6], [3.1, -6.7]]) { add(new T.CylinderGeometry(0.29, 0.29, 0.88, 20), x > 3 ? mat({ color: '#1b4f8f', roughness: 0.45, metalness: 0.4 }) : red, x, 0.44, z); }

  // light on the car: soft from above, a warm and a cool edge
  const sky = new T.HemisphereLight('#fff4e2', '#3b3d44', 0.9), key = new T.SpotLight('#fff1dc', 130, 14, 0.85, 0.9, 2), warm = new T.PointLight('#ffa63f', 16, 12, 2), cool = new T.PointLight('#48c7e8', 14, 12, 2); key.position.set(1.4, 4.2, 2.6); key.target.position.set(0, 0.4, 0); warm.position.set(-5.4, 1.5, -3.4); cool.position.set(5.6, 1.9, -4.2); group.add(sky, key, key.target, warm, cool);

  // reflections: the lamps, frieze and walls as the paint sees them
  function mirror() {
    const s = new T.Scene(), m = (c, k) => new T.MeshBasicMaterial({ color: new T.Color(c).multiplyScalar(k), side: T.DoubleSide }), put = (w, h, d, a, x, y, z, ry = 0) => { const o = new T.Mesh(new T.BoxGeometry(w, h, d), a); o.position.set(x, y, z); o.rotation.y = ry; s.add(o); };
    put(W, H, D, m('#24262b', 0.5), 0, H / 2 - 1, 0); put(W, 0.02, D, m('#56585c', 0.55), 0, -0.95, 0); const L = m('#fff4e0', 14); for (const [x, z] of spots) for (let i = 0; i < 6; i++) { const a = (i / 6 + 1 / 12) * 6.2832, r = 1.32 * 0.866; put(1.26, 0.05, 0.12, L, x + Math.cos(a) * r, H - 1.32, z + Math.sin(a) * r, -(a + Math.PI / 2)); }
    put(W, 0.6, 0.02, m('#2fb2bd', 1.4), 0, H - 1.75, -D / 2 + 0.05); put(W, 0.6, 0.02, m('#2fb2bd', 1.4), 0, H - 1.75, D / 2 - 0.05); for (const q of [-1, 1]) { put(0.05, 0.08, D, m('#ffb547', 5), q * (W / 2 - 0.1), -0.85, 0); put(0.02, 2.2, 1.0, m('#fff', 2.4), q * (W / 2 - 0.1), 1, 3.6 * q); }
    const pm = new T.PMREMGenerator(renderer), was = renderer.getRenderTarget(), rt = pm.fromScene(s, 0.012, 0.1, 40); renderer.setRenderTarget(was); pm.dispose(); s.traverse((o) => { o.geometry?.dispose(); o.material?.dispose(); }); bin.push(rt); return rt.texture;
  }
  // a hall big enough for a bus: the same one, stretched
  const outer = new T.Group(); outer.name = 'garaj'; outer.add(group); let size = 1; const lights = [key, warm, cool].map((l) => [l, l.intensity, l.distance]);
  function resize(k) { if (k === size) return; size = k; group.scale.set(k, 1 + (k - 1) * 0.6, k); for (const [l, i, d] of lights) { l.intensity = i * k ** 1.6; l.distance = d * k; } }
  let env = null;
  return { group: outer, resize, get size() { return size; }, get env() { return (env ??= mirror()); }, layers() { outer.traverse((o) => o.layers.set(LAYER)); }, dispose() { for (const o of bin) o.dispose(); } };
}

/** The building in the street. Origin: middle of the door, the street is towards +z. */
export function createFront({ THREE: T }) {
  const W = 9.6, D = 7.6, H = 4.4, bin = [], keep = (o) => (bin.push(o), o), mat = (o) => keep(new T.MeshStandardMaterial({ roughness: 0.8, ...o })), tex = (c, x = 1, y = 1) => { const t = keep(new T.CanvasTexture(c)); t.colorSpace = T.SRGBColorSpace; t.wrapS = t.wrapT = T.RepeatWrapping; t.repeat.set(x, y); t.anisotropy = 4; return t; };
  const brick = canvas(512, 512, (g) => { g.fillStyle = '#a58b6b'; g.fillRect(0, 0, 512, 512); for (let y = 0; y < 16; y++) for (let x = -1; x < 8; x++) { const v = rnd() * 26 - 13; g.fillStyle = `rgb(${188 + v},${150 + v},${108 + v})`; g.fillRect(x * 64 + (y % 2) * 32 + 2, y * 32 + 2, 60, 28); } }), roll = canvas(256, 256, (g) => { for (let y = 0; y < 16; y++) { const q = g.createLinearGradient(0, y * 16, 0, y * 16 + 16); q.addColorStop(0, '#5d646c'); q.addColorStop(0.7, '#3d434a'); q.addColorStop(1, '#20242a'); g.fillStyle = q; g.fillRect(0, y * 16, 256, 16); } });
  const board = canvas(1024, 160, (g, w, h) => { g.fillStyle = '#0a0d15'; g.fillRect(0, 0, w, h); g.save(); g.globalAlpha = 0.5; g.beginPath(); g.rect(0, 0, 150, h); g.rect(w - 150, 0, 150, h); g.clip(); girih(g, w, h, 54, '#2fb2bd'); g.restore(); g.fillStyle = '#ffc65c'; g.fillRect(0, h - 7, w, 7); g.textAlign = 'center'; g.textBaseline = 'middle'; g.font = '700 84px "Unbounded","Oswald",sans-serif'; g.fillText('GARAJ', w / 2 - 150, h / 2, 340); g.fillStyle = '#fff'; g.font = '600 66px "Oswald",sans-serif'; g.fillText('TYUNING', w / 2 + 185, h / 2 + 2); });
  const wall = mat({ map: tex(brick, 3, 1.6) }), flank = mat({ map: tex(brick, 2.6, 1.6) }), grey = mat({ color: '#3a3d42' }), door = mat({ map: tex(roll, 1, 1), metalness: 0.4, roughness: 0.5 }), sign = keep(new T.MeshStandardMaterial({ map: tex(board), emissive: '#fff', emissiveMap: tex(board), emissiveIntensity: 0.55, roughness: 0.6 })), lamp = keep(new T.MeshBasicMaterial({ color: '#ffe2ad' }));
  const geo = { body: keep(new T.BoxGeometry(W, H, D)), roof: keep(new T.BoxGeometry(W + 0.3, 0.22, D + 0.3)), door: keep(new T.PlaneGeometry(4.4, 3.1)), frame: keep(new T.BoxGeometry(4.8, 0.2, 0.18)), post: keep(new T.BoxGeometry(0.2, 3.2, 0.18)), board: keep(new T.BoxGeometry(6.6, 0.95, 0.16)), pad: keep(new T.PlaneGeometry(5.4, 7).rotateX(-Math.PI / 2)), lamp: keep(new T.BoxGeometry(0.5, 0.07, 0.14)) };
  const pad = keep(new T.MeshStandardMaterial({ color: '#6c6e70', roughness: 0.95, polygonOffset: true, polygonOffsetFactor: -3, polygonOffsetUnits: -3 })), side = [flank, flank, grey, grey, wall, wall];
  return {
    size: { W, D, H },
    make() { const g = new T.Group(), add = (q, m, x, y, z) => { const o = new T.Mesh(q, m); o.position.set(x, y, z); g.add(o); return o; }; const b = add(geo.body, side, 0, H / 2 - 0.15, -D / 2); b.castShadow = b.receiveShadow = true; add(geo.roof, grey, 0, H - 0.08, -D / 2); add(geo.door, door, 0, 1.55, 0.03); add(geo.frame, grey, 0, 3.18, 0.05); for (const s of [-1, 1]) { add(geo.post, grey, s * 2.3, 1.6, 0.05); add(geo.lamp, lamp, s * 3.4, 2.75, 0.08); } add(geo.board, sign, 0, 3.78, 0.1); const p = add(geo.pad, pad, 0, 0.03, 3.5); p.receiveShadow = true; g.name = 'garaj'; return g; },
    /** Pillars for city.collide: [dx, dz, radius] along the walls. */
    get solid() { const s = [], r = 0.75; for (let x = -W / 2 + r; x <= W / 2 - r + 0.01; x += (W - 2 * r) / 8) s.push([x, -r, r], [x, -D + r, r]); for (let z = -r; z >= -D + r - 0.01; z -= (D - 2 * r) / 6) s.push([-W / 2 + r, z, r], [W / 2 - r, z, r]); return s; },
    dispose() { for (const o of bin) o.dispose(); },
  };
}
