// How a tuned car looks: paint, finish, rims, dark windows, ride height, spoiler, number plates.
// The same code dresses the player's own car (car.js), the car on show in the garage, and the copies of other players' cars (ghosts.js).
import { decode } from './save.js';

export const FINISH = ['Yaltiroq', 'Metallik', 'Mat', 'Xameleon'], RIMS = ['Zavod diski', 'Beshlik', 'Oʻnlik', 'Yulduz', 'Toʻr', 'Girdob', 'Chuqur'], TINT = ['Oddiy', 'Yengil', 'Toʻq', 'Qora'], RIDE = ['Zavod holati', 'Biroz past', 'Past', 'Juda past'], SPOILER = ['Yoʻq', 'Labcha', 'Sport', 'Katta qanot'];
export const RIM_COLORS = [['Kumush', '#b9bcc1'], ['Oq', '#eceae4'], ['Qora', '#15161a'], ['Grafit', '#4a4e55'], ['Oltin', '#c79a3b'], ['Bronza', '#7d5531'], ['Qizil', '#a81818'], ['Koʻk', '#1d4fa8']];
/** How far the body comes down, in metres. */
export const DROP = [0, 0.022, 0.042, 0.062];
// Number plates and boot edge of the first cars: [x, y, z, tilt] in car space; tilt in radians, + = the plate looks up a little. New cars bring theirs in CARS[model].
const PLACES = {
  cobalt: { plates: { front: [0, 0.395, 2.202, 0], rear: [0, 0.481, -2.212, 0] }, spoiler: [0, 1.045, -2.06, 1.2] },
  tico: { plates: { front: [0, 0.385, 1.737, 0], rear: [0, 0.565, -1.505, 0.2] }, spoiler: [0, 1.255, -1.33, 0.98] },
  nexia: { plates: { front: [0, 0.42, 2.192, 0], rear: [0, 0.655, -2.334, 0] }, spoiler: [0, 1.1, -2.1, 1.2] },
  bus: { plates: { front: [0, 0.62, 6.39, 0], rear: [0, 0.99, -6.999, 0] } },
  jawa: { plates: { rear: [0, 0.7, -0.8, 0.35] } },
};
const FINISHES = [{ metalness: 0.05, roughness: 0.26, coat: 1 }, { metalness: 0.62, roughness: 0.32, coat: 1 }, { metalness: 0.08, roughness: 0.6, coat: 0 }, { metalness: 0.45, roughness: 0.24, coat: 1, shift: 1 }];
const GLASS = [null, 0.72, 0.87, 0.965];

// Rear plates of the trailers, measured from the trailer's own origin.
const TRAILERS = { karvonboshi: [0, 0.8, -11.976, 0], sahro: [0, 0.83, -10.556, 0] };

export function createLook({ THREE, CARS }) {
  const T = THREE, rims = new Map(), metals = new Map(), signs = new Map(), sizes = new Map(), black = new T.MeshStandardMaterial({ color: '#0c0d0f', roughness: 0.42, metalness: 0.2 });
  const place = (model) => ({ ...PLACES[model], ...(CARS[model]?.plates && { plates: CARS[model].plates }), ...(CARS[model]?.spoiler && { spoiler: CARS[model].spoiler }) });

  // ---------- rims: a barrel with a lip, and spokes bent inwards. Axis along x, the outer face towards -x.
  const metal = (i) => { let m = metals.get(i); if (!m) metals.set(i, (m = new T.MeshStandardMaterial({ name: 'rimTuned', color: RIM_COLORS[i][1], metalness: i === 1 ? 0.2 : 0.85, roughness: i === 2 ? 0.32 : 0.24, envMapIntensity: 1.3 }))); return m; };
  function merge(list) {
    let n = 0; for (const g of list) n += g.attributes.position.count; const p = new Float32Array(n * 3), q = new Float32Array(n * 3); let o = 0;
    for (const g of list) { p.set(g.attributes.position.array, o); q.set(g.attributes.normal.array, o); o += g.attributes.position.array.length; g.dispose(); }
    const g = new T.BufferGeometry(); g.setAttribute('position', new T.BufferAttribute(p, 3)); g.setAttribute('normal', new T.BufferAttribute(q, 3)); return g;
  }
  function rim(style, R, w, fine) { // R: inner radius of the tyre, w: half its width
    const key = [style, R.toFixed(3), w.toFixed(3), fine].join(), had = rims.get(key); if (had) return had;
    const seg = fine ? 44 : 20, face = -w * 0.86, deep = style === 6 ? w * 1.05 : style === 3 ? w * 0.25 : w * 0.5, flat = (g) => { const f = g.index ? g.toNonIndexed() : g; for (const k of Object.keys(f.attributes)) if (k !== 'position' && k !== 'normal') f.deleteAttribute(k); return f; }, parts = [];
    // profile from the outer edge to the inside: [radius, x]
    const prof = [[R * 1.045, -w * 0.9], [R * 1.05, -w * 1.0], [R * 0.985, -w * 1.02], [R * 0.95, -w * 0.94], [R * 0.93, -w * 0.6], [R * 0.9, w * 0.2], [R * 0.93, w * 0.9]].map(([r, x]) => new T.Vector2(r, x));
    const turn = (g) => g.rotateZ(-Math.PI / 2); // the lathe turns about y; y becomes x
    { const g = new T.LatheGeometry(prof, seg); turn(g); parts.push(flat(g)); const b = new T.LatheGeometry([...prof].reverse(), seg); turn(b); parts.push(flat(b)); }
    // spokes are drawn flat (along +y), given a thickness, then dished: x grows towards the hub
    const thick = w * 0.3, dish = (g) => { const a = g.attributes.position; for (let i = 0; i < a.count; i++) { const r = Math.hypot(a.getY(i), a.getZ(i)) / R, u = Math.min(1, Math.max(0, (0.95 - r) / 0.75)); a.setX(i, a.getX(i) + face + deep * u * u * (style === 6 ? 0.7 : 1) + (style === 6 ? w * 0.35 : 0)); } g.computeVertexNormals(); return g; };
    const spoke = (pts, turns, at = 0, holes = null) => { const s = new T.Shape(pts.map(([y, z]) => new T.Vector2(z * R, y * R))); if (holes) s.holes.push(...holes); for (let i = 0; i < turns; i++) { const g = new T.ExtrudeGeometry(s, { depth: thick, bevelEnabled: fine, bevelSize: R * 0.018, bevelThickness: R * 0.022, bevelSegments: 1, curveSegments: fine ? 10 : 4, steps: 1 }); g.rotateY(Math.PI / 2); g.rotateX(((i + at) / turns) * Math.PI * 2); parts.push(flat(dish(g))); } };
    const bar = (a, b, r0 = 0.1, r1 = 0.965) => [[r0, -a], [(r0 + r1) / 2, -(a + b) / 2 * 0.92], [r1, -b], [r1, b], [(r0 + r1) / 2, (a + b) / 2 * 0.92], [r0, a]];
    if (style === 1) spoke(bar(0.13, 0.17), 5); // five broad ones
    else if (style === 2) spoke(bar(0.045, 0.06), 10); // ten slim ones
    else if (style === 3) { for (const s of [-1, 1]) spoke([[0.1, 0], [0.1, s * 0.12], [0.55, s * 0.14], [0.965, s * 0.3], [0.965, s * 0.19], [0.52, s * 0.03]], 6); } // split star
    else if (style === 4) { for (const s of [-1, 1]) spoke([[0.18, 0.03], [0.18, -0.03], [0.965, s * 0.3 - 0.035], [0.965, s * 0.3 + 0.035]], 12, 0); } // net
    else if (style === 5) spoke([[0.1, -0.1], [0.4, -0.02], [0.7, 0.13], [0.955, 0.36], [0.955, 0.52], [0.7, 0.27], [0.4, 0.12], [0.1, 0.06]], 9); // turbine
    else spoke(bar(0.1, 0.12, 0.1, 0.92), 6);
    const hub = (r, x0, d) => { const g = new T.CylinderGeometry(r * R, r * R * 1.08, d, fine ? 24 : 12); g.rotateZ(Math.PI / 2); g.translate(x0, 0, 0); parts.push(flat(g)); };
    const hx = face + deep * (style === 6 ? 0.7 : 1) + (style === 6 ? w * 0.35 : 0); hub(0.23, hx + thick * 0.5, thick * 1.1); hub(0.11, hx - thick * 0.12, thick * 0.4);
    if (fine) for (let i = 0; i < 5; i++) { const a = (i / 5) * 6.2832, g = new T.CylinderGeometry(R * 0.028, R * 0.028, thick * 0.3, 6); g.rotateZ(Math.PI / 2); g.translate(hx - thick * 0.06, Math.cos(a) * R * 0.17, Math.sin(a) * R * 0.17); parts.push(flat(g)); }
    const g = merge(parts); g.computeBoundingSphere(); rims.set(key, g); return g;
  }
  // inner radius and half width of the tyre, read once for each model from its `rubber` (the tyre hangs beside the spinning part, so look for the one around it)
  const M = new T.Matrix4(), v = new T.Vector3();
  function tyre(model, i, spin, root) {
    const key = model + (i > 1 ? 'R' : 'F'), had = sizes.get(key); if (had) return had; let lo = 1e9, hi = 0, x0 = 1e9, x1 = -1e9; root.updateMatrixWorld(true); const inv = new T.Matrix4().copy(spin.matrixWorld).invert();
    root.traverse((o) => { if (!o.isMesh || o.material.name !== 'rubber') return; M.multiplyMatrices(inv, o.matrixWorld); const P = o.geometry.attributes.position; o.geometry.computeBoundingBox(); if (o.geometry.boundingBox.getCenter(v).applyMatrix4(M).length() > 0.3) return; for (let k = 0; k < P.count; k++) { v.fromBufferAttribute(P, k).applyMatrix4(M); const r = Math.hypot(v.y, v.z); if (r < lo) lo = r; if (r > hi) hi = r; if (v.x < x0) x0 = v.x; if (v.x > x1) x1 = v.x; } });
    if (hi < 0.05) return null; const R = lo > hi * 0.5 && lo < hi * 0.86 ? lo : hi * 0.68, out = { R, w: Math.max(0.05, (x1 - x0) / 2) }; sizes.set(key, out); return out;
  }

  // ---------- number plate: 520 x 112 mm like the real one, motorcycles 190 x 145 in two lines
  function sign(text, bike) {
    const key = text + (bike ? 'm' : ''), had = signs.get(key); if (had) return had; const W = bike ? 256 : 512, H = bike ? 196 : 112, c = document.createElement('canvas'); c.width = W; c.height = H; const g = c.getContext('2d'); g.fillStyle = '#f4f4f1'; g.fillRect(0, 0, W, H); g.strokeStyle = '#101114'; g.lineWidth = 5; g.beginPath(); g.roundRect(5, 5, W - 10, H - 10, 12); g.stroke(); g.fillStyle = '#101114'; g.textBaseline = 'middle'; g.textAlign = 'center';
    const own = /^\d\d[A-Z]/.test(text), a = text.slice(0, 2), rest = own ? [text[2], text.slice(3, 6), text.slice(6)] : [text.slice(2, 5), text.slice(5)], font = (s) => `700 ${s}px "Oswald","DIN Condensed","Arial Narrow",sans-serif`;
    const flag = (x, y) => { [['#0099b5', 0], ['#fff', 7], ['#1eb53a', 14]].forEach(([k, d]) => { g.fillStyle = k; g.fillRect(x, y + d, 34, 7); }); g.fillStyle = '#ce1126'; g.fillRect(x, y + 6, 34, 1.5); g.fillRect(x, y + 13.5, 34, 1.5); g.fillStyle = '#0a7d96'; g.font = font(22); g.fillText('UZ', x + 17, y + 38); };
    if (bike) { g.font = font(80); g.fillText(a + ' ' + rest[0], W / 2 - 20, 56); g.fillText(rest.slice(1).join(' '), W / 2, 144); flag(W - 52, 24); }
    else { g.font = font(78); g.fillText(a, 52, 60); g.fillRect(96, 8, 4, H - 16); g.font = font(86); g.fillText(rest.join(' '), 272, 60, 320); flag(W - 58, 30); }
    const map = new T.CanvasTexture(c); map.colorSpace = T.SRGBColorSpace; map.anisotropy = 4; const m = new T.MeshStandardMaterial({ name: 'plateOwn', map, roughness: 0.45, metalness: 0, polygonOffset: true, polygonOffsetFactor: -1, polygonOffsetUnits: -1 }); m.userData.key = key; m.userData.used = 0; signs.set(key, m); return m;
  }
  const giveBack = (o) => { const m = o.material; if (--m.userData.used > 0) return; signs.delete(m.userData.key); m.map.dispose(); m.dispose(); };
  const quads = { car: new T.PlaneGeometry(0.52, 0.112), bike: new T.PlaneGeometry(0.19, 0.145) };
  function plate(text, at, rear, bike) { const o = new T.Mesh(bike ? quads.bike : quads.car, sign(text, bike)); o.rotation.order = 'YXZ'; o.rotation.set(-(at[3] || 0), rear ? Math.PI : 0, 0); o.position.set(at[0], at[1], at[2] + (rear ? -0.006 : 0.006)); o.name = 'plateOwn'; o.userData.own = true; o.material.userData.used++; o.receiveShadow = true; return o; }

  // ---------- spoiler, standing on the rear edge of the boot
  function wing(kind, [x, y, z, wide], paint) {
    const g = new T.Group(), foil = (w, chord, t, m) => { const s = new T.Shape(); s.moveTo(0, 0); s.bezierCurveTo(chord * 0.15, t * 1.4, chord * 0.55, t * 1.1, chord, t * 0.9); s.lineTo(chord, t * 0.7); s.bezierCurveTo(chord * 0.6, 0, chord * 0.2, -t * 0.3, 0, 0); const e = new T.ExtrudeGeometry(s, { depth: w, bevelEnabled: false, curveSegments: 8 }); e.translate(0, 0, -w / 2); e.rotateY(Math.PI / 2); const o = new T.Mesh(e, m); o.castShadow = true; g.add(o); return o; };
    const post = (px, h, d) => { const o = new T.Mesh(new T.BoxGeometry(0.022, h, d), black); o.position.set(px, h / 2 - 0.02, 0.02); o.castShadow = true; g.add(o); };
    if (kind === 1) foil(wide, 0.13, 0.055, paint).position.set(0, -0.012, 0.075);
    else if (kind === 2) { foil(wide * 1.02, 0.2, 0.03, paint).position.set(0, 0.13, 0.12); for (const s of [-1, 1]) post(s * wide * 0.36, 0.17, 0.09); }
    else { foil(wide * 1.16, 0.28, 0.036, black).position.set(0, 0.28, 0.16); for (const s of [-1, 1]) { post(s * wide * 0.3, 0.32, 0.12); const o = new T.Mesh(new T.BoxGeometry(0.014, 0.17, 0.32), paint); o.position.set(s * wide * 0.582, 0.29, 0.02); o.castShadow = true; g.add(o); } }
    g.position.set(x, y, z); g.name = 'spoilerOwn'; return g;
  }

  // Some bodies carry their colour in a picture (tico, bus). It becomes a grey one with the most common colour as white, so that any paint shows as chosen, with seams, stripes and windows still darker.
  const plains = new WeakMap();
  function neutral(map, least) { // least: the darkest it may get; the Tico's picture is full of dirt, which looks burnt under a new colour
    const had = plains.get(map.source); if (had) return had; const im = map.image, c = document.createElement('canvas'), W = (c.width = Math.min(1024, im.width)), H = (c.height = Math.min(1024, im.height)), g = c.getContext('2d', { willReadFrequently: true }); g.drawImage(im, 0, 0, W, H);
    const d = g.getImageData(0, 0, W, H), p = d.data, n = new Map(); let best = 0, key = 0; for (let i = 0; i < p.length; i += 28) { if (Math.max(p[i], p[i + 1], p[i + 2]) < 50) continue; const k = ((p[i] >> 4) << 8) | ((p[i + 1] >> 4) << 4) | (p[i + 2] >> 4), m = (n.get(k) || 0) + 1; n.set(k, m); if (m > best) { best = m; key = k; } }
    const luma = (r, q, b) => 0.3 * r + 0.59 * q + 0.11 * b, top = luma((key >> 8) * 16 + 8, ((key >> 4) & 15) * 16 + 8, (key & 15) * 16 + 8); for (let i = 0; i < p.length; i += 4) p[i] = p[i + 1] = p[i + 2] = Math.max(least, Math.min(255, (luma(p[i], p[i + 1], p[i + 2]) / top) * 246));
    g.putImageData(d, 0, 0); const t = map.clone(); t.source = new (T.TextureSource || T.Source)(c); t.needsUpdate = true; plains.set(map.source, t); plains.set(t.source, t); return t;
  }

  // ---------- putting it all on
  function paints(mats, l, model) {
    const f = FINISHES[l.finish];
    for (const m of mats) {
      if (m.name === 'paint') { if (m.map?.image) m.map = neutral(m.map, model === 'tico' ? 214 : 0); m.color.set(l.color); Object.assign(m, { metalness: f.metalness, roughness: f.roughness, envMapIntensity: 1.1 }); if ('clearcoat' in m) m.clearcoat = f.coat; if ('iridescence' in m) { const on = f.shift ? 1 : 0; if ((m.iridescence > 0) !== !!on) m.needsUpdate = true; m.iridescence = on; m.iridescenceIOR = 2; m.iridescenceThicknessRange = [260, 420]; } }
      else if (m.name === 'glass') { m.userData.clear ??= [m.opacity, m.color.clone()]; const t = GLASS[l.tint]; m.opacity = t ?? m.userData.clear[0]; m.color.copy(m.userData.clear[1]); if (t) m.color.multiplyScalar(0.3); }
      else continue;
      if (m.userData.base) m.userData.base.copy(m.color); m.userData.rough = m.roughness; m.userData.coat = f.coat; // car.js returns to these after a repair
    }
  }
  function rimsOn(wheels, model, l, root, fine) { // returns what to undo
    if (l.rim || l.rimColor) root.userData.partWheels?.(); // car.js draws a wheel as one piece until somebody wants other rims
    if (!l.rim) { const undo = []; if (l.rimColor) for (const w of wheels) w.traverse((o) => { if (o.isMesh && /^rim/.test(o.material.name) && !o.userData.own) { const was = o.material; o.material = metal(l.rimColor); undo.push(() => { o.material = was; }); } }); return undo; }
    const undo = []; wheels.forEach((spin, i) => {
      const s = tyre(model, i, spin, root); if (!s) return; const hide = []; spin.traverse((o) => { if (o.isMesh && !/^(rubber|disc)$/.test(o.material.name) && !o.userData.own && o.visible) hide.push(o); }); for (const o of hide) o.visible = false;
      const m = new T.Mesh(rim(l.rim, s.R, s.w, fine), metal(l.rimColor)); m.userData.own = true; m.castShadow = fine; m.rotation.y = i % 2 ? 0 : Math.PI; spin.add(m); undo.push(() => { spin.remove(m); for (const o of hide) o.visible = true; });
    }); return undo;
  }
  function extras(l, model, holder, paint, bike, trailer = null) { // holder(kind) -> [group, offset]
    const at = place(model), undo = [], back = TRAILERS[model], put = (o, kind) => { const [g, off] = holder(kind); if (off) o.position.sub(off); g.add(o); undo.push(() => { o.removeFromParent(); if (o.isGroup) o.traverse((q) => q.geometry?.dispose()); else giveBack(o); }); return o; };
    if (l.plate) { if (at.plates?.front && !bike) put(plate(l.plate, at.plates.front, false, false), 'front'); if (at.plates?.rear) put(plate(l.plate, at.plates.rear, true, bike), 'rear'); if (back && trailer) put(plate(l.plate, back, true, false), 'trailer'); }
    if (l.spoiler && at.spoiler) put(wing(l.spoiler, at.spoiler, paint || black), 'boot'); return undo;
  }

  /** A copy of another player's car (multiplayer/ghosts.js). Never throws; returns a function that takes everything off again. */
  function dress({ view, wheels, model, code, level = 1 }) {
    const undo = []; try {
      const l = decode(code), mats = new Set(), bike = !!CARS[model]?.bike, far = level > 1; view.traverse((o) => { if (o.isMesh) mats.add(o.material); }); if (!l.plain) paints(mats, l, model); const paint = [...mats].find((m) => m.name === 'paint');
      const spins = wheels.map((w) => w.spin || w); if (!far && !bike) undo.push(...rimsOn(spins, model, l, view, level === 0)); if (!far) undo.push(...extras(l, model, () => [view, null], paint, bike));
      if (l.ride && !bike) for (const w of wheels) { const g = w.steer || w; g.position.y += DROP[l.ride]; undo.push(() => { g.position.y -= DROP[l.ride]; }); }
    } catch (e) { console.warn('garage look', e.message); } return () => { for (const f of undo.splice(0)) f(); };
  }

  /** The player's own car or the one on show, made by createCar(). Call often: it only works when the look or the model's parts have changed. */
  function wear(car, model, code) {
    const w = (car.worn ??= { code: null, key: null, undo: [] }), body = bodyOf(car); if (!body?.children.length) return false; if (car.tagged?.text) tag(car, model, ''); let paint = null; const mats = new Set();
    car.object.traverse((o) => { if (o.isMesh && !o.userData.own) { mats.add(o.material); if (o.material.name === 'paint' && !o.parent?.name.startsWith('spoiler')) paint = o.material; } }); if (car.wrecked || (w.code === code && w.key === paint && (!car.trailer || w.van === car.trailer.object.children[0]))) return false; // a new paint material means that car.js built the car again
    for (const f of w.undo.splice(0)) f(); w.code = code; w.key = paint; const l = decode(code), hubs = car.object.children.filter((o) => o.userData.hub); paints(mats, l, model);
    if (!car.bike) w.undo.push(...rimsOn(hubs.map((h) => h.children.find((c) => c.isGroup)).filter(Boolean), model, l, car.object, true));
    w.undo.push(...extras(l, model, holders(car, body), paint, !!car.bike, car.trailer)); w.van = car.trailer?.object.children[0]; return true;
  }
  const bodyOf = (car) => car.object.children.find((o) => !o.userData.hub && o.isGroup && o.name !== 'trailer');
  /** The part of the body each thing is fixed to, so that it moves and falls off with it. */
  function holders(car, body) {
    const part = (names) => { for (const n of names) { const g = body?.children.find((o) => o.name === n && o.visible); if (g) return [g, g.userData.home || null]; } return [body, body.userData.home || null]; };
    const plateIn = (names) => { for (const n of names) { const g = body?.children.find((o) => o.name === n); if (g?.children.some((o) => o.material?.name === 'plate')) return [n]; } return []; };
    return (k) => (k === 'trailer' ? [car.trailer.object, null] : part(k === 'front' ? ['bumpF'] : k === 'boot' ? ['boot'] : plateIn(['boot', 'bumpR'])));
  }
  /** Only a number, for a car nobody has tuned: made by createCar(), or somebody's copy (remote). '' takes it off. Call often: it works only after a change. */
  function tag(car, model, text) {
    const w = (car.tagged ??= { text: '', undo: [], on: [] }); if (w.text === text && w.on.every((o) => { let p = o; while (p && p !== car.object) p = p.parent; return p; })) return false;
    for (const f of w.undo.splice(0)) f(); w.on = []; w.text = text; if (!text) return true; const body = car.remote ? null : bodyOf(car), had = new Set(); if (!car.remote && !body?.children.length) { w.text = ''; return false; }
    car.object.traverse((o) => { if (o.name === 'plateOwn') had.add(o); }); w.undo.push(...extras({ plate: text }, model, car.remote ? () => [car.object, null] : holders(car, body), null, !!car.bike, car.trailer)); car.object.traverse((o) => { if (o.name === 'plateOwn' && !had.has(o)) w.on.push(o); }); return true;
  }
  /** Can this model carry the part at all? */
  const fits = (model, part) => { const bike = !!CARS[model]?.bike; return part === 'spoiler' ? !!place(model).spoiler : ['rim', 'rimColor', 'tint', 'ride'].includes(part) ? !bike && model !== 'bus' : true; };
  return { dress, wear, tag, fits, place, rim, dispose() { for (const g of rims.values()) g.dispose(); for (const m of [...metals.values(), ...signs.values(), black]) { m.map?.dispose(); m.dispose(); } for (const q of Object.values(quads)) q.dispose(); } };
}
