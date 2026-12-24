// A police Cobalt: the shared light Cobalt model with painted livery, roof lights and siren flag.
//   const fleet = createFleet({ THREE, GLTFLoader, scene, city, camera, createCar, carBase, effects });
//   const c = fleet.make();  await c.ready;  c.beacon(clock, on)
// It never fetches the heavy Cobalt file, and it switches off the lamps createCar() brings:
// each lamp in the scene makes every material on screen heavier, also when it is dark.
const W = 1024, ROW = 312, TOP = ROW * 2, H = 1024, LEN = 4.6, HIGH = LEN * ROW / W, WIDE = LEN * (H - TOP) / W;

function paint(T) {
  const c = document.createElement('canvas'); c.width = W; c.height = H; const g = c.getContext('2d');
  const m = W / LEN, blue = '#1546a8', side = (y0, flip) => { // one side, nose to the right; heights in metres from the ground
    g.save(); g.beginPath(); g.rect(0, y0, W, ROW); g.clip(); const Y = (h) => y0 + ROW - h * m, X = (z) => (flip ? W / 2 - z * m : W / 2 + z * m), d = flip ? -1 : 1;
    const band = (h0, h1, col) => { g.fillStyle = col; g.fillRect(0, Y(h1), W, (h1 - h0) * m); }; band(0.56, 0.84, blue); band(0.5, 0.535, '#f2b705');
    g.fillStyle = blue; g.beginPath(); g.moveTo(X(-1.15), Y(0.84)); g.lineTo(X(-0.72), Y(1.62)); g.lineTo(X(-2.4), Y(1.62)); g.lineTo(X(-2.4), Y(0.84)); g.fill(); // blue rear quarter
    g.fillStyle = '#fff'; g.beginPath(); for (const z of [1.38, 1.52, 1.66]) { g.moveTo(X(z), Y(0.84)); g.lineTo(X(z + 0.07), Y(0.84)); g.lineTo(X(z + 0.07 - 0.16), Y(0.56)); g.lineTo(X(z - 0.16), Y(0.56)); g.closePath(); } g.fill();
    g.textAlign = 'center'; g.textBaseline = 'middle'; g.font = `700 ${0.235 * m}px "Arial Black",Arial,sans-serif`; g.fillText('POLITSIYA', X(0), Y(0.698), 1.62 * m); g.restore();
  };
  g.fillStyle = '#fbfbfa'; g.fillRect(0, 0, W, H); side(0, false); side(ROW, true);
  // seen from above: nose to the right, the car's left side at the top
  const cy = TOP + (H - TOP) / 2; g.fillStyle = blue; g.fillRect(W / 2 + 0.95 * m, cy - 0.1 * m, 1.3 * m, 0.2 * m); g.save(); g.translate(W / 2 + 1.42 * m, cy); g.rotate(-Math.PI / 2); g.fillStyle = '#fbfbfa'; g.fillRect(-0.62 * m, -0.16 * m, 1.24 * m, 0.32 * m); g.fillStyle = blue; g.textAlign = 'center'; g.textBaseline = 'middle'; g.font = `700 ${0.25 * m}px "Arial Black",Arial,sans-serif`; g.fillText('POLITSIYA', 0, 0, 1.12 * m); g.restore();
  g.save(); g.translate(W / 2 - 0.62 * m, cy); g.rotate(Math.PI / 2); g.fillStyle = blue; g.textAlign = 'center'; g.textBaseline = 'middle'; g.font = `700 ${0.42 * m}px "Arial Black",Arial,sans-serif`; g.fillText('102', 0, 0); g.restore(); // the police phone number, read from the air
  const t = new T.CanvasTexture(c); t.colorSpace = T.SRGBColorSpace; t.anisotropy = 4; t.flipY = false; return t;
}

// Flat projection of the livery on the painted panels: every triangle takes the side it faces most.
function wrapPaint(T, root, map) {
  root.updateMatrixWorld(true); const v = new T.Vector3(), a = new T.Vector3(), b = new T.Vector3(), n = new T.Vector3(), N = new T.Matrix3(), q = [new T.Vector3(), new T.Vector3(), new T.Vector3()];
  root.traverse((o) => {
    if (!o.isMesh || o.material.name !== 'paint') return; const P = o.geometry.attributes.position, S = o.geometry.attributes.normal, ix = o.geometry.index.array, pos = [], nor = [], uv = [], idx = [], seen = new Map(); N.getNormalMatrix(o.matrixWorld);
    for (let i = 0; i < ix.length; i += 3) {
      for (let j = 0; j < 3; j++) q[j].fromBufferAttribute(P, ix[i + j]).applyMatrix4(o.matrixWorld); n.crossVectors(a.subVectors(q[1], q[0]), b.subVectors(q[2], q[0])).normalize();
      const x = Math.abs(n.x), y = Math.abs(n.y), z = Math.abs(n.z), face = x > z * 0.62 && x > y * 0.8 ? (n.x > 0 ? 0 : 1) : y > z * 0.9 && n.y > 0 ? 2 : 3;
      for (let j = 0; j < 3; j++) { const k = ix[i + j], key = k * 4 + face; let id = seen.get(key); if (id === undefined) { id = pos.length / 3; seen.set(key, id); v.fromBufferAttribute(P, k); pos.push(v.x, v.y, v.z); v.fromBufferAttribute(S, k); nor.push(v.x, v.y, v.z); const w = q[j], u = w.z / LEN + 0.5;
        // +x is the car's left: seen from there the nose (+z) points left
        if (face === 0) uv.push(1 - u, (ROW * 2 - w.y / HIGH * ROW) / H); else if (face === 1) uv.push(u, (ROW - w.y / HIGH * ROW) / H); else if (face === 2) uv.push(u, (TOP + (0.5 - w.x / WIDE) * (H - TOP)) / H); else uv.push(0.5, 0.004); } idx.push(id); }
    }
    const g = new T.BufferGeometry(); g.setAttribute('position', new T.Float32BufferAttribute(pos, 3)); g.setAttribute('normal', new T.Float32BufferAttribute(nor, 3)); g.setAttribute('uv', new T.Float32BufferAttribute(uv, 2)); g.setIndex(idx); o.geometry = g; o.material = o.material.clone(); o.material.map = map; o.material.color.set('#ffffff');
  });
  return root;
}

const rigid = (T, root) => root.traverse((o) => { if (o.isMesh && o.material.name === 'rubber') { o.material = o.material.clone(); o.material.name = 'tyre'; } });
export function createFleet({ THREE: T, GLTFLoader, scene, city, camera, createCar, carBase, effects = null }) {
  let template = null; const glowMap = glow(T), base = new T.BoxGeometry(1.06, 0.045, 0.2), half = new T.BoxGeometry(0.46, 0.085, 0.17), dark = new T.MeshStandardMaterial({ color: '#15181c', roughness: 0.5 }), quad = new T.PlaneGeometry(1, 1), flat = new T.PlaneGeometry(1, 1).rotateX(-Math.PI / 2);
  let skin = null; const livery = () => (skin ??= paint(T)), worn = new Map();
  class Light { loadAsync(url) { // createCar asks for the light file, then the heavy one; the heavy one never comes.
    // Tyres get another name, so createCar() keeps them rigid: bending them under load every frame was the largest cost of a chase
    if (/lod0/.test(url)) return new Promise(() => {}); return (template ??= new GLTFLoader().loadAsync(url).then((g) => { wrapPaint(T, g.scene, livery()); rigid(T, g.scene); return g; }).catch((e) => { template = null; throw e; })); } }
  function make() {
    const car = createCar({ THREE: T, scene, city, GLTFLoader: Light, carBase, camera, sound: false, effects }); car.police = true; car.locked = true; car.siren = false; car.object.name = 'politsiya';
    car.object.children.filter((o) => o.isLight).forEach((l) => { l.visible = false; });
    fit(car); const off = car.dispose; car.dispose = () => { off(); car.unfit(); }; return car;
  }
  // roof lights on any car object with .object and .wrecked
  function fit(car) {
    const bar = new T.Group(), M = (c) => new T.MeshBasicMaterial({ color: c, toneMapped: false }), red = M('#300'), blue = M('#003'), add = (c) => new T.MeshBasicMaterial({ map: glowMap, color: c, transparent: true, opacity: 0, blending: T.AdditiveBlending, depthWrite: false, toneMapped: false, fog: false }), gl = [add('#ff2a1c'), add('#2a63ff')], road = add('#2a63ff'); road.polygonOffset = true; road.polygonOffsetFactor = road.polygonOffsetUnits = -6;
    const b = new T.Mesh(base, dark); b.position.y = -0.06; bar.add(b); [[red, -0.265], [blue, 0.265]].forEach(([m, x]) => { const o = new T.Mesh(half, m); o.position.x = x; bar.add(o); });
    const flares = gl.map((m, i) => { const o = new T.Mesh(quad, m); o.position.x = i ? 0.265 : -0.265; o.renderOrder = 5; bar.add(o); return o; }); bar.position.set(0, 1.545, -0.22); car.object.add(bar);
    const pool = new T.Mesh(flat, road); pool.scale.set(11, 1, 11); pool.position.y = 0.05; pool.renderOrder = 3; car.object.add(pool); const wq = new T.Quaternion();
    // two quick blue flashes, two quick red ones
    car.beacon = (t, on, night = 0) => { const p = (t * 2.1) % 1, k = on && !car.wrecked, r = k && p < 0.42 && (p * 10) % 2 < 1.35 ? 1 : 0, l = k && p >= 0.5 && p < 0.92 && ((p - 0.5) * 10) % 2 < 1.35 ? 1 : 0;
      red.color.setRGB(r ? 3 : 0.22, r ? 0.18 : 0.01, r ? 0.12 : 0.01); blue.color.setRGB(l ? 0.2 : 0.01, l ? 0.5 : 0.02, l ? 3.4 : 0.24); const any = r || l; pool.visible = !!any && night > 0; if (pool.visible) { road.color.set(r ? '#ff2a1c' : '#2a63ff'); road.opacity = 0.42 * night; }
      const s = 0.9 + night * 1.5; car.object.getWorldQuaternion(wq).invert().multiply(camera.quaternion); flares.forEach((f, i) => { const v = i ? l : r; f.visible = !!v; if (v) { f.scale.setScalar(s); f.quaternion.copy(wq); gl[i].opacity = 0.45 + 0.4 * night; } }); };
    car.beacon(0, false); car.unfit = () => { bar.removeFromParent(); pool.removeFromParent(); for (const m of [red, blue, ...gl, road]) m.dispose(); }; return car;
  }
  // the livery on a copy of the light Cobalt that somebody else built (multiplayer/): geometry is projected once and shared
  function wear(view) {
    view.traverse((o) => { if (!o.isMesh || o.material.name !== 'paint') return; let g = worn.get(o.geometry); if (!g) { const own = o.material, at = o.geometry; const only = new T.Group(); view.updateMatrixWorld(true); const m = new T.Mesh(at, own); m.applyMatrix4(o.matrixWorld); only.add(m); wrapPaint(T, only, livery()); g = m.geometry; m.material.dispose(); worn.set(at, g); } o.geometry = g; o.material.map = livery(); o.material.color.set('#ffffff'); o.material.needsUpdate = true; });
  }
  return { make, fit, wear, dispose() { for (const g of worn.values()) g.dispose(); skin?.dispose(); for (const g of [base, half, quad, flat]) g.dispose(); dark.dispose(); glowMap.dispose(); } };
}
function glow(T) { const c = document.createElement('canvas'); c.width = c.height = 64; const g = c.getContext('2d'), r = g.createRadialGradient(32, 32, 0, 32, 32, 32); r.addColorStop(0, '#fff'); r.addColorStop(0.18, 'rgba(255,255,255,.55)'); r.addColorStop(0.5, 'rgba(255,255,255,.13)'); r.addColorStop(1, 'rgba(255,255,255,0)'); g.fillStyle = r; g.fillRect(0, 0, 64, 64); return new T.CanvasTexture(c); }
