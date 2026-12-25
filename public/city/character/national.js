// Uzbek clothes for any of the people: doppi (skullcap), chopon (quilted robe with a belbog'), atlas (ikat dress).
//   const w = dress(THREE, { rig, meshes, wear: ['doppi', 'chopon'], seed }); meshes: skinned meshes of one file, already on the rig. wear 'andijon': the black and white cap of Andijon.
// Everything is cut from the body it is worn on, in the bind pose, and moves with the same skeleton. Patterns are drawn here, no image files.
const TAU = Math.PI * 2, clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v)), ss = (a, b, v) => { const t = clamp((v - a) / (b - a)); return t * t * (3 - 2 * t); }, mix = (a, b, t) => a + (b - a) * t;
const made = new Map(), once = (k, f) => { if (!made.has(k)) made.set(k, f()); return made.get(k); };
const canvas = (w, h, draw) => { const c = document.createElement('canvas'); c.width = w; c.height = h; draw(c.getContext('2d'), w, h); return c; };
const texture = (T, c, repeat = true) => { const t = new T.CanvasTexture(c); t.colorSpace = T.SRGBColorSpace; t.anisotropy = 4; if (repeat) t.wrapS = t.wrapT = T.RepeatWrapping; return t; };

// ---------- patterns
// the almond ("bodom") of a Chust doppi, its tip bent to one side
function almond(g, s) {
  g.beginPath(); g.moveTo(0, s); g.bezierCurveTo(s * 0.75, s * 0.75, s * 0.62, -s * 0.15, s * 0.16, -s * 0.55); g.bezierCurveTo(-s * 0.02, -s * 0.74, -s * 0.3, -s * 0.86, -s * 0.46, -s * 0.66); g.bezierCurveTo(-s * 0.28, -s * 0.66, -s * 0.2, -s * 0.5, -s * 0.3, -s * 0.28); g.bezierCurveTo(-s * 0.62, s * 0.2, -s * 0.62, s * 0.8, 0, s); g.closePath();
}
// one picture: the top half is the crown seen from above, the lower half the band all the way round
// Andijon doppi: a big almond in every quarter of the crown, its long tail bent round, two rings inside, small flowers beside it;
// round the band wide and narrow arches in turn, a plain ribbed edge below. Drawn from scratch.
function andijon(g) {
  const W = '#eceae4', B = '#0b0c0e', ring = (x, y, r, w) => { g.lineWidth = w; g.beginPath(); g.arc(x, y, r, 0, TAU); g.stroke(); };
  const at = (t) => { const k = 1 - t, P = [[-58, -34], [18, -118], [112, -30], [74, 74]]; return [0, 1].map((i) => k * k * k * P[0][i] + 3 * k * k * t * P[1][i] + 3 * k * t * t * P[2][i] + t * t * t * P[3][i]); };
  const body = (grow) => { const L = [], Q = []; for (let i = 0; i <= 30; i++) { const t = i / 30, [x, y] = at(t), [a, b] = at(Math.min(1, t + 0.01)), [c, d] = at(Math.max(0, t - 0.01)), l = Math.hypot(a - c, b - d) || 1, w = Math.max(0, (33 * Math.sqrt(Math.max(0, 1 - t)) * (1 - 0.45 * t)) + grow * (1 - t * 0.55)); L.push([x - (b - d) / l * w, y + (a - c) / l * w]); Q.unshift([x + (b - d) / l * w, y - (a - c) / l * w]); }
    const [hx, hy] = at(0), r = 33 + grow, a0 = Math.atan2(L[0][1] - hy, L[0][0] - hx); g.beginPath(); g.moveTo(...L[0]); L.forEach((q) => g.lineTo(...q)); Q.forEach((q) => g.lineTo(...q)); g.arc(hx, hy, Math.max(1, r), a0 + Math.PI, a0, true); g.closePath(); };
  g.fillStyle = B; g.fillRect(0, 0, 1024, 1024); g.lineJoin = g.lineCap = 'round';
  for (let i = 0; i < 4; i++) { g.save(); g.translate(256, 256); g.rotate(i * TAU / 4); g.strokeStyle = 'rgba(255,255,255,.10)'; g.lineWidth = 3; g.beginPath(); g.moveTo(0, 0); g.lineTo(0, -250); g.stroke(); g.rotate(TAU / 8); g.translate(-6, -136); g.scale(1.16, 1.16);
    g.strokeStyle = g.fillStyle = W; body(4); g.fill(); g.fillStyle = B; body(-2); g.fill(); g.fillStyle = W; body(-7); g.fill(); g.fillStyle = B; body(-12); g.fill(); // white lines one inside the other
    g.fillStyle = W; const [ex, ey] = at(0.02), [fx, fy] = at(0.33); for (const [x, y, r] of [[ex, ey, 14], [fx, fy, 11]]) { ring(x, y, r, 3); ring(x, y, r * 0.58, 2.6); g.beginPath(); g.arc(x, y, r * 0.22, 0, TAU); g.fill(); } g.lineWidth = 2.6; for (const t of [0.14, 0.185, 0.23]) { const [x, y] = at(t); g.beginPath(); g.moveTo(x - 6, y - 12); g.lineTo(x + 6, y + 12); g.stroke(); }
    for (const [x, y, r] of [[-14, 34, 7], [30, 8, 5], [-52, 46, 4], [8, 74, 4]]) { if (r < 6) { ring(x, y, r, 2.4); continue; } for (let k = 0; k < 6; k++) { g.beginPath(); g.arc(x + Math.cos(k * TAU / 6) * r, y + Math.sin(k * TAU / 6) * r, 2.6, 0, TAU); g.fill(); } }
    g.restore(); }
  // the band: 1 unit across = 3.1 units up on this sheet, so that a circle stays a circle on the cap
  g.save(); g.translate(0, 930); g.scale(1, 3.1); const arch = (x, w, h, l) => { const r = Math.min(w, h * 0.62); g.lineWidth = l; g.beginPath(); g.moveTo(x - w, 0); g.lineTo(x - w, -h + r); g.arcTo(x - w, -h, x - w + r, -h, r); g.lineTo(x + w - r, -h); g.arcTo(x + w, -h, x + w, -h + r, r); g.lineTo(x + w, 0); g.stroke(); };
  g.strokeStyle = g.fillStyle = W; for (let i = 0; i < 8; i++) { const x = i * 128 + 42, y = i * 128 + 107; arch(x, 38, 46, 3); arch(x, 32, 40, 2.4); arch(x, 26, 34, 2.4); g.lineWidth = 2; for (const q of [-9, -17]) { g.beginPath(); g.ellipse(x, q, 17, 3.2, 0, 0, TAU); g.stroke(); } ring(x, -26, 3.4, 2); arch(y, 17, 30, 3); arch(y, 11.5, 24, 2.2); ring(y, -10, 5, 2.2); g.beginPath(); g.arc(y, -10, 1.8, 0, TAU); g.fill(); g.beginPath(); g.arc(y, -39, 2.2, 0, TAU); g.fill(); }
  g.lineWidth = 1.6; g.beginPath(); g.moveTo(0, 1.5); g.lineTo(1024, 1.5); g.stroke(); g.restore();
  g.fillStyle = '#121316'; g.fillRect(0, 944, 1024, 80); g.fillStyle = 'rgba(255,255,255,.07)'; for (let x = 0; x < 1024; x += 5) g.fillRect(x, 944, 2, 80);
  for (let i = 0; i < 26000; i++) { g.fillStyle = Math.random() < 0.5 ? 'rgba(255,255,255,.03)' : 'rgba(0,0,0,.07)'; g.fillRect(Math.random() * 1024, Math.random() * 1024, 2, 2); }
}
const DOPPI = { andijon: ['#0b0c0e', '#eceae4'], doppi: ['#0d1013', '#f3f1ea'], iroqi: ['#5b1024', '#e9c65a'] };
const doppiMap = (T, kind) => once('doppi' + kind, () => texture(T, canvas(1024, 1024, (g) => {
  if (kind === 'andijon') return andijon(g);
  const [cloth, thread] = DOPPI[kind], colours = ['#e9c65a', '#2f8f5b', '#e8e2d2', '#c9345a', '#3f7fc4']; g.fillStyle = cloth; g.fillRect(0, 0, 1024, 1024); g.strokeStyle = g.fillStyle = thread; g.lineJoin = g.lineCap = 'round';
  for (let i = 0; i < 4; i++) { g.save(); g.translate(256, 256); g.rotate(i * TAU / 4); // four quarters
    g.lineWidth = 3; g.globalAlpha = 0.5; g.beginPath(); g.moveTo(0, 0); g.lineTo(0, -250); g.stroke(); g.globalAlpha = 1; g.rotate(TAU / 8); g.translate(0, -128);
    if (kind === 'doppi') { g.lineWidth = 5; almond(g, 62); g.stroke(); almond(g, 47); g.fill(); g.fillStyle = cloth; almond(g, 27); g.fill(); g.fillStyle = thread; almond(g, 13); g.fill(); for (let k = -3; k <= 3; k++) { g.beginPath(); g.moveTo(k * 9, 66); g.lineTo(k * 14, 84); g.stroke(); } }
    else for (let y = -9; y <= 9; y++) for (let x = -9; x <= 9; x++) { const d = Math.abs(x) + Math.abs(y); if (d > 9) continue; g.fillStyle = colours[(d >> 1) % 5]; g.fillRect(x * 9 - 4, y * 9 - 4, 8, 8); }
    g.restore(); }
  g.fillStyle = thread;
  for (let i = 0; i < 16; i++) { const x = (i + 0.5) * 64; // arches round the band
    if (kind === 'doppi') { g.lineWidth = 5; g.beginPath(); g.moveTo(x - 27, 940); g.lineTo(x - 27, 800); g.arc(x, 800, 27, Math.PI, 0); g.lineTo(x + 27, 940); g.stroke(); g.save(); g.translate(x, 862); g.translate(3, 6); almond(g, 30); g.fill(); g.restore(); g.beginPath(); g.arc(x, 740, 6, 0, TAU); g.fill(); }
    else for (let y = -9; y <= 9; y++) for (let q = -3; q <= 3; q++) { const d = Math.abs(q) + Math.abs(y % 6); g.fillStyle = colours[d % 5]; g.fillRect(x + q * 9 - 4, 850 + y * 11 - 5, 8, 9); } }
  g.strokeStyle = thread; g.lineWidth = 4; for (const y of [968, 712]) { g.beginPath(); g.moveTo(0, y); g.lineTo(1024, y); g.stroke(); }
  g.fillStyle = kind === 'doppi' ? '#17191c' : '#2a0a12'; g.fillRect(0, 990, 1024, 34); for (let i = 0; i < 26000; i++) { g.fillStyle = Math.random() < 0.5 ? 'rgba(255,255,255,.035)' : 'rgba(0,0,0,.06)'; g.fillRect(Math.random() * 1024, Math.random() * 1024, 2, 2); }
}), false));

// ikat: the dyed threads run lengthwise, so every edge is feathered up and down
const IKAT = [['#f4efe2', '#c2185b', '#f2b705', '#14764f', '#1b1b28', '#e4572e'], ['#f3ecdc', '#1d4e9e', '#f0c419', '#c0264b', '#14202e', '#2f9e8f'], ['#f6f1e6', '#5a2a83', '#ef8e19', '#0f7f6e', '#1c1420', '#d81e5b']];
const rgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
const ikatMap = (T, k) => once('ikat' + k, () => texture(T, canvas(256, 512, (g, W, H) => {
  const P = IKAT[k].map(rgb), im = g.createImageData(W, H), slip = Array.from({ length: W / 2 }, () => (Math.random() + Math.random() - 1) * 15);
  for (let x = 0; x < W; x++) { const s = slip[x >> 1], u = (x % 128) / 128 - 0.5, col = x < 128 ? 0 : 1; for (let y = 0; y < H; y++) { const v = (((y + s + col * 128) / 256) % 1 + 1) % 1 - 0.5; let c = P[col ? 1 : 0];
      const oval = Math.hypot(u / 0.4, v / 0.46), comb = Math.abs(u) > 0.42; if (comb) c = P[4]; else if (oval < 0.36) c = P[2]; else if (oval < 0.52) c = P[4]; else if (oval < 0.78) c = col ? P[0] : P[1]; else if (oval < 0.95) c = P[3]; else if (Math.abs(Math.abs(v) - 0.5) < 0.05) c = P[5];
      const n = 0.76 + Math.random() * 0.08, i = (y * W + x) * 4; im.data[i] = c[0] * n; im.data[i + 1] = c[1] * n; im.data[i + 2] = c[2] * n; im.data[i + 3] = 255; } } g.putImageData(im, 0, 0); })));
// bekasam: narrow bright stripes; and the plain dark quilted robe older men wear
const STRIPE = [['#24513f', '#b39d57', '#4a2145', '#23406a', '#742234', '#24513f', '#b9ae92', '#33294f'], ['#20262e'], ['#20304a'], ['#24443a', '#152a24', '#24443a', '#c9b26a']];
const robeMap = (T, k) => once('robe' + k, () => texture(T, canvas(256, 256, (g) => {
  const L = STRIPE[k], w = 256 / L.length; L.forEach((c, i) => { g.fillStyle = c; g.fillRect(i * w, 0, w + 1, 256); }); for (let i = 0; i < 9000; i++) { g.fillStyle = Math.random() < 0.5 ? 'rgba(255,255,255,.05)' : 'rgba(0,0,0,.08)'; g.fillRect(Math.random() * 256, Math.random() * 256, 1, 5); }
  for (let x = 0; x < 256; x += 32) { const s = g.createLinearGradient(x, 0, x + 32, 0); s.addColorStop(0, 'rgba(0,0,0,.42)'); s.addColorStop(0.16, 'rgba(0,0,0,.05)'); s.addColorStop(0.5, 'rgba(255,255,255,.09)'); s.addColorStop(0.86, 'rgba(0,0,0,.05)'); s.addColorStop(1, 'rgba(0,0,0,.42)'); g.fillStyle = s; g.fillRect(x, 0, 32, 256); } })));

// ---------- the body it is worn on: joints and welded points in our space (metres, facing +Z)
function read(T, rig, meshes) {
  const M = new T.Matrix4().compose(rig.holder.position, rig.holder.quaternion, rig.holder.scale), names = rig.motion.names, bones = meshes[0].skeleton.bones, joint = bones.map((b) => { let o = b; while (o && !rig.map.has(o)) o = o.parent?.isBone ? o.parent : null; return o ? names[rig.map.get(o)] : 'hips'; });
  const pts = [], tris = [], ids = new Map(), v = new T.Vector3(); for (const m of meshes) { const g = m.geometry, p = g.attributes.position, si = g.attributes.skinIndex, sw = g.attributes.skinWeight, at = [], mask = m.material.alphaTest > 0 || m.material.transparent || /hair|opacity|lash/i.test(m.material.name);
    const add = (i) => { v.fromBufferAttribute(p, i).applyMatrix4(M); const key = `${Math.round(v.x * 2e3)},${Math.round(v.y * 2e3)},${Math.round(v.z * 2e3)}`; let id = ids.get(key); if (id === undefined) { ids.set(key, (id = pts.length)); const w = [0, 1, 2, 3].map((k) => [si.getComponent(i, k), sw.getComponent(i, k)]).sort((a, b) => b[1] - a[1]); pts.push({ p: v.clone(), n: new T.Vector3(), w, main: joint[w[0][0]], mask, head: m.material.name === 'head' }); } return id; };
    const ix = g.index, n = ix ? ix.count : p.count; for (let i = 0; i < n; i += 3) { const t = [0, 1, 2].map((k) => { const j = ix ? ix.getX(i + k) : i + k; return (at[j] ??= add(j)); }); if (mask || t[0] === t[1] || t[1] === t[2] || t[0] === t[2]) continue; const [a, b, c] = t.map((k) => pts[k].p), nn = new T.Vector3().crossVectors(b.clone().sub(a), c.clone().sub(a)); for (const k of t) pts[k].n.add(nn); tris.push(t); } }
  for (const q of pts) q.n.normalize(); const P = Object.fromEntries(names.map((n, i) => [n, rig.restT[i]])), slot = (n) => Math.max(0, bones.findIndex((b) => rig.map.get(b) === rig.idx[n])); return { M, inv: M.clone().invert(), pts, tris, P, slot };
}
const put = (T, B, rows, extra = {}) => { // rows: [position, weights, uv | vec4]
  const g = new T.BufferGeometry(), n = rows.length, pos = new Float32Array(n * 3), si = new Uint16Array(n * 4), sw = new Float32Array(n * 4), v = new T.Vector3(); rows.forEach((r, i) => { v.copy(r.p).applyMatrix4(B.inv).toArray(pos, i * 3); let s = 0; r.w.slice(0, 4).forEach(([, w]) => (s += w)); r.w.slice(0, 4).forEach(([b, w], k) => { si[i * 4 + k] = b; sw[i * 4 + k] = w / s; }); });
  g.setAttribute('position', new T.BufferAttribute(pos, 3)); g.setAttribute('skinIndex', new T.BufferAttribute(si, 4)); g.setAttribute('skinWeight', new T.BufferAttribute(sw, 4)); for (const [k, size] of Object.entries(extra)) { const a = new Float32Array(n * size); rows.forEach((r, i) => a.set(r[k], i * size)); g.setAttribute(k, new T.BufferAttribute(a, size)); } return g; };

// ---------- doppi
function doppi(T, B, tall = false) { // tall: the Andijon one, higher and with four sharp folds
  const skull = B.pts.filter((q) => q.main === 'head' && !q.mask), top = Math.max(...skull.map((q) => q.p.y)), hair = Math.max(top, ...B.pts.filter((q) => q.main === 'head' && q.mask && q.p.y < top + 0.04).map((q) => q.p.y)), crown = skull.filter((q) => q.p.y > top - 0.1), zs = crown.map((q) => q.p.z), cz = (Math.min(...zs) + Math.max(...zs)) / 2 - 0.004, tilt = 0.17, low = top - 0.066, C = new T.Vector3(0, low, cz);
  const q = new T.Quaternion().setFromAxisAngle(new T.Vector3(1), -tilt), up = new T.Vector3(0, 1).applyQuaternion(q), qi = q.clone().invert(), N = 48, R = new Array(N).fill(0.07);
  for (const s of skull) { const l = s.p.clone().sub(C).applyQuaternion(qi); if (l.y < -0.012 || l.y > 0.05) continue; const r = Math.hypot(l.x, l.z), a = (Math.atan2(l.x, l.z) / TAU + 1) % 1 * N; for (let k = -4; k <= 4; k++) { const j = (Math.floor(a) + k + N) % N; R[j] = Math.max(R[j], r * Math.cos(k * TAU / N * 0.6)); } }
  for (let k = 0; k < 5; k++) { const S = R.slice(); for (let i = 0; i < N; i++) R[i] = (S[(i + N - 1) % N] + 2 * S[i] + S[(i + 1) % N]) / 4; } const wide = R.reduce((a, b) => a + b) / N; if (wide > 0.093) for (let i = 0; i < N; i++) R[i] *= 0.093 / wide; // thick hair: the cap presses it down
  const pad = 0.006 + clamp(hair - top, 0, 0.012) * 0.5, mean = R.reduce((a, b) => a + b) / N + pad;
  const h = (tall ? 0.056 : 0.052) + clamp(hair - top, 0, 0.012), rows = [], ix = [], w = [[B.slot('head'), 1], [0, 0], [0, 0], [0, 0]], point = (l, u, v) => rows.push({ p: l.applyQuaternion(q).add(C), w, uv: [u, v] });
  const square = (a) => { const c = Math.abs(Math.cos(a * 2)); return tall ? mix(0.95, 1.075, c ** 1.6) : mix(1.045, 0.965, c); }; // four soft corners
  // band, leaning in a little, then the four ridges of the crown
  const rad = (i, y) => { const r = R[i % N] + pad, t = clamp(y / h); return mix(r, mix(r, mean, 0.5) * square(i / N * TAU), ss(0, 1, t)) * (1 - 0.055 * t); };
  for (let j = 0; j <= 4; j++) for (let i = 0; i <= N; i++) { const a = i / N * TAU, y = j / 4 * h, r = rad(i, y); point(new T.Vector3(Math.sin(a) * r, y, Math.cos(a) * r), i / N, 0.03 + 0.28 * j / 4); }
  const base = rows.length, K = 7; for (let j = 0; j <= K; j++) for (let i = 0; i <= N; i++) { const a = i / N * TAU, t = j / K, r = rad(i, h) * (1 - t), ridge = Math.abs(Math.cos(a * 2)) ** (tall ? 2.5 : 1), y = h + (tall ? 0.04 : 0.03) * Math.sin(t * Math.PI / 2) * mix((tall ? 0.6 : 0.72) + (tall ? 0.4 : 0.28) * t, 1, ridge) - 0.002 * (1 - t); point(new T.Vector3(Math.sin(a) * r, y, Math.cos(a) * r), 0.25 + Math.sin(a) * 0.245 * (1 - t), 0.75 - Math.cos(a) * 0.245 * (1 - t)); }
  const grid = (o, n, m) => { for (let j = 0; j < m; j++) for (let i = 0; i < n; i++) { const a = o + j * (n + 1) + i, b = a + n + 1; ix.push(a, a + 1, b, a + 1, b + 1, b); } }; grid(0, N, 4); grid(base, N, K);
  const g = put(T, B, rows, { uv: 2 }); g.setIndex(ix); g.computeVertexNormals();
  // everything of the head above this plane is under the cap: hair must not stick out through it
  const nm = up.clone(), d = -nm.dot(C.clone().addScaledVector(up, 0.008)), e = B.M.elements, u = new T.Vector4(nm.x * e[0] + nm.y * e[1] + nm.z * e[2], nm.x * e[4] + nm.y * e[5] + nm.z * e[6], nm.x * e[8] + nm.y * e[9] + nm.z * e[10], nm.x * e[12] + nm.y * e[13] + nm.z * e[14] + d);
  return { g, plane: u };
}

// ---------- robe and dress: the body's own surface moved outwards, and a skirt that follows the legs
function robe(T, B, kind) {
  const { P, pts, tris } = B, open = kind === 'chopon', waist = P.hips.y + (open ? 0.11 : 0.2), neck = P.neck.y, hem = mix(P.calfL.y, P.footL.y, open ? 0.06 : 0.3), rows = [], ix = [], arm = (n) => /upperArm|foreArm/.test(n), side = (n) => n.at(-1);
  const along = (q) => { const s = side(q.main), a = P['upperArm' + s], h = P['hand' + s], d = h.clone().sub(a), L = d.length(); d.divideScalar(L); return { t: q.p.clone().sub(a).dot(d) / L, d, a, L }; };
  const ok = (q) => { if (arm(q.main)) return along(q).t < (open ? 0.97 : 0.86); if (/spine|clavicle|hips/.test(q.main)) return q.p.y > waist - 0.05 && q.p.y < neck + (open ? 0.015 : -0.005); return q.main === 'neck' && q.p.y < neck + (open ? 0.01 : -0.01) && !q.head; };
  const cz = P.spine1.z; for (const t of tris) { const Q3 = t.map((k) => pts[k]); if (!Q3.every(ok)) continue; const sleeve = Q3.filter((q) => arm(q.main)).length > 1, ref = sleeve && along(Q3.find((q) => arm(q.main))); let X, Z; if (ref) { X = new T.Vector3(0, 0, 1).addScaledVector(ref.d, -ref.d.z).normalize(); Z = new T.Vector3().crossVectors(ref.d, X); }
    for (const q of Q3) { let off = open ? 0.017 : 0.011, aQ; if (ref) { const r = q.p.clone().sub(ref.a), l = r.dot(ref.d); off += (open ? 0.012 : 0.022) * ss(0.1, 1, l / ref.L); aQ = [r.dot(X), r.dot(Z), l, 0.055]; } else { off += 0.006 * ss(neck, waist, q.p.y); aQ = [q.p.x, q.p.z - cz, q.p.y, 0.16]; } ix.push(rows.length); rows.push({ p: q.p.clone().addScaledVector(q.n, off), w: q.w, aQ, n: q.n }); } }
  // skirt
  const N = 56, J = 11, body = pts.filter((q) => !q.mask && /spine|hips|thigh|calf/.test(q.main)), ring = []; let last = null;
  for (let j = 0; j <= J; j++) { const y = mix(waist + 0.03, hem, j / J), R = new Array(N).fill(0.09); for (const q of body) { if (Math.abs(q.p.y - y) > 0.06) continue; const x = q.p.x, z = q.p.z - cz, r = Math.hypot(x, z), a = (Math.atan2(x, z) / TAU + 1) % 1 * N; for (let k = -5; k <= 5; k++) { const i = (Math.floor(a) + k + N) % N; R[i] = Math.max(R[i], r * Math.cos(k * TAU / N)); } }
    for (let k = 0; k < 4; k++) { const S = R.slice(); for (let i = 0; i < N; i++) R[i] = Math.max(S[i] * 0.97, (S[(i + N - 1) % N] + 2 * S[i] + S[(i + 1) % N]) / 4); } if (last) for (let i = 0; i < N; i++) R[i] = Math.max(R[i], last[i]); last = R; ring.push(R); }
  const skirt = rows.length, th = { L: B.slot('thighL'), R: B.slot('thighR') }, hp = B.slot('hips'), sp = B.slot('spine'); for (let j = 0; j <= J; j++) for (let i = 0; i <= N; i++) { const t = j / J, slit = open ? 0.03 + 0.2 * t * t : 0, a = slit + (TAU - 2 * slit) * i / N, f = a / TAU * N, i0 = Math.floor(f) % N, r = mix(ring[j][i0], ring[j][(i0 + 1) % N], f - Math.floor(f)) + (open ? 0.024 : 0.016) + (open ? 0.03 : 0.05) * t + Math.sin(a * (open ? 7 : 11)) * 0.007 * t, x = Math.sin(a) * r, y = mix(waist + 0.03, hem, t), leg = ss(0.12, 0.62, t) * 0.88, l = ss(-0.07, 0.07, x), u = 1 - ss(0, 0.2, t);
    rows.push({ p: new T.Vector3(x, y, cz + Math.cos(a) * r), w: [[hp, (1 - leg) * (1 - u * 0.6)], [sp, (1 - leg) * u * 0.6], [th.L, leg * l], [th.R, leg * (1 - l)]], aQ: [x, Math.cos(a) * r, y, 0.16] }); }
  for (let j = 0; j < J; j++) for (let i = 0; i < N; i++) { const a = skirt + j * (N + 1) + i, b = a + N + 1; ix.push(a, b, a + 1, a + 1, b, b + 1); }
  const g = put(T, B, rows, { aQ: 4 }); g.setIndex(ix); g.computeVertexNormals(); { // smooth over the cut-up triangles
    const n = g.attributes.normal, inv = B.inv, v = new T.Vector3(); for (let i = 0; i < skirt; i++) { v.copy(rows[i].n).transformDirection(inv); n.setXYZ(i, v.x, v.y, v.z); } }
  let belt = null; if (open) { const r2 = [], i2 = [], H = 4; for (let j = 0; j <= H; j++) for (let i = 0; i <= N; i++) { const a = i / N * TAU, v = j / H, r = ring[1][i % N] + 0.034 + 0.012 * Math.sin(v * Math.PI) + 0.003 * Math.sin(a * 5 + v * 9); r2.push({ p: new T.Vector3(Math.sin(a) * r, waist - 0.035 + 0.075 * v, cz + Math.cos(a) * r), w: [[hp, 0.45], [sp, 0.55], [0, 0], [0, 0]], uv: [i / N * 6, v] }); }
    for (let j = 0; j < H; j++) for (let i = 0; i < N; i++) { const a = j * (N + 1) + i, b = a + N + 1; i2.push(a, a + 1, b, a + 1, b + 1, b); }
    // the scarf's corner hangs at the front
    const o = r2.length, f = ring[2][2] + 0.052; for (const [x, y] of [[-0.02, 0.01], [0.1, 0.01], [0.035, -0.2]]) { r2.push({ p: new T.Vector3(x + 0.02, waist + y, cz + f - (x > 0.09 ? 0.012 : 0)), w: [[hp, 0.8], [th.L, 0.2], [0, 0], [0, 0]], uv: [x * 6, y * 6] }); } i2.push(o, o + 2, o + 1); belt = put(T, B, r2, { uv: 2 }); belt.setIndex(i2); belt.computeVertexNormals(); }
  return { g, belt, cut: open ? { y: waist + 0.02, top: neck, hem } : { y: neck - 0.07, top: neck, hem } };
}
const beltMap = (T) => once('belt', () => texture(T, canvas(128, 128, (g) => { g.fillStyle = '#9c1c2b'; g.fillRect(0, 0, 128, 128); g.strokeStyle = '#efe3c2'; g.lineWidth = 4; for (const y of [16, 112]) { g.beginPath(); g.moveTo(0, y); g.lineTo(128, y); g.stroke(); } for (let i = 0; i < 4; i++) { g.save(); g.translate(16 + i * 32, 64); almond(g, 20); g.fillStyle = i % 2 ? '#efe3c2' : '#e2a52b'; g.fill(); g.restore(); } })));

// cloth with its pattern laid round the body or the sleeve; open at the chest, with a woven edge (jiyak)
function cloth(T, map, cut, open, inv) {
  const m = new T.MeshStandardMaterial({ map, roughness: open ? 0.86 : 0.5, side: T.DoubleSide }); m.name = 'cloth'; const toOur = inv.clone().invert();
  m.onBeforeCompile = (s) => { s.uniforms.uCut = { value: new T.Vector4(cut.y, cut.top, cut.hem, open ? 1 : 0) }; s.uniforms.uOur = { value: toOur };
    s.vertexShader = s.vertexShader.replace('#include <common>', '#include <common>\nattribute vec4 aQ;varying vec4 vQ;varying vec3 vO;uniform mat4 uOur;').replace('#include <begin_vertex>', '#include <begin_vertex>\nvQ=aQ;vO=(uOur*vec4(position,1.)).xyz;');
    s.fragmentShader = s.fragmentShader.replace('#include <common>', '#include <common>\nvarying vec4 vQ;varying vec3 vO;uniform vec4 uCut;').replace('#include <map_fragment>', `{float R=max(vQ.w,.02);float a=atan(vQ.x,vQ.y),b=atan(-vQ.x,-vQ.y);vec2 k=vec2(R/${open ? '.26' : '.3'},1./${open ? '.26' : '.55'});vec2 q=vec2(a*k.x,vQ.z*k.y);vec2 gx=dFdx(q),gy=dFdy(q);vec2 bx=dFdx(vec2(b*k.x,q.y)),by=dFdy(vec2(b*k.x,q.y));if(abs(bx.x)+abs(by.x)<abs(gx.x)+abs(gy.x)){gx=bx;gy=by;}
diffuseColor*=textureGrad(map,q,gx,gy);
float up=clamp((vO.y-uCut.x)/(uCut.y-uCut.x),0.,1.3),gap=uCut.w>.5?.012+.075*up:.012+.05*up,e=vO.z>0.&&vO.y>uCut.x&&vQ.w>.1?abs(vO.x)-gap:1.;if(e<0.)discard;
float trim=min(e,vQ.w>.1?vO.y-uCut.z:1.);if(trim<.02)diffuseColor.rgb=mix(vec3(.62,.07,.1),vec3(.93,.82,.5),step(.5,fract((vO.y+abs(vO.x)*.6)*42.))*step(.006,trim)*step(trim,.014));}`); };
  m.customProgramCacheKey = () => 'cloth' + open; return m;
}

export function dress(T, { rig, meshes, wear, key = null, seed = Math.random() }) {
  const out = { meshes: [], plane: null }, sk = meshes[0].skeleton; let B = null; const body = () => (B ||= read(T, rig, meshes)), keep = (k, f) => (key ? once(key + k, f) : f());
  const add = (g, mat) => { const m = new T.SkinnedMesh(g, mat); m.bind(sk, new T.Matrix4()); m.bindMode = 'attached'; m.castShadow = m.receiveShadow = true; m.frustumCulled = false; m.userData.wear = true; rig.holder.add(m); out.meshes.push(m); return m; };
  const cap = wear.find((w) => w in DOPPI); if (cap) { const d = keep(cap === 'andijon' ? cap : 'doppi', () => doppi(T, body(), cap === 'andijon')); add(d.g, new T.MeshStandardMaterial({ map: doppiMap(T, cap), roughness: 0.82, side: T.DoubleSide })); out.plane = d.plane; }
  for (const kind of ['chopon', 'atlas']) if (wear.includes(kind)) { const r = keep(kind, () => ({ ...robe(T, body(), kind), inv: body().inv })), open = kind === 'chopon', L = open ? STRIPE : IKAT, k = Math.floor(seed * 997) % L.length; add(r.g, cloth(T, open ? robeMap(T, k) : ikatMap(T, k), r.cut, open, r.inv)); if (r.belt) add(r.belt, new T.MeshStandardMaterial({ map: beltMap(T), roughness: 0.75, side: T.DoubleSide })); }
  return out;
}
export const patterns = { ikatMap, robeMap };
export { read, put }; // for other things that are made to measure (places/attire.js)

/** Draws every pattern ahead of time (while the game loads), so that nobody stops the picture by putting on a doppi. */
export function drawPatterns(T) { for (const k in DOPPI) doppiMap(T, k); IKAT.forEach((_, k) => ikatMap(T, k)); STRIPE.forEach((_, k) => robeMap(T, k)); }
