// Named buildings of Tashkent: real outline and height from the map, form and colours after photographs where there are any (how they are made: /mnt/project-files/landmarks1000, README section "Named buildings").
// Everything goes into the walls of the tile, so a famous building costs no draw call of its own; only the letters of the names are a second mesh, drawn near the player.
// A building is { r: [ring, holes...] in decimetres of the tile, h: height, f: floors, st: facade layer, g: ground floor layer, w, a: colours of wall and trim, ro: roof, rc: its colour,
//   e: [x, z, dir x, dir z, length] the middle of its front and the way along it (metres), n: lines of the name (its look: see sign() below), sy: its height or 'roof', x: extra parts }
// A shop sign on any house is { e, n, fo, sc, sb, m, sz, y, u, bw, bh }.
import { SURF } from './look.js';
import { SHEET, FONTS, MARKS } from './letters.js';

const PL = 20 + SURF.plaster, CO = 20 + SURF.concrete, RO = 20 + SURF.roof, BI = 20 + SURF.bitumen, PA = 20 + SURF.paving;

// ---------- letters: seven free fonts in one picture (letters.js); the ink takes the colour of the points, everything else is a hole
const LIKE = { 'ʼ': '’', "'": '’', '‘': 'ʻ', '`': 'ʻ', '–': '-', '—': '-', '“': '«', '”': '»', '"': '»' }; // marks the letter sheet has under another code
const find = (font, c0, c = LIKE[c0] || c0) => FONTS[font][c] || (c === 'ʻ' && FONTS[1][c]) || FONTS[0][c] || FONTS[5][c] || FONTS[0]['-'];
const spot = (font, c) => { const s = find(font, c); return 'ʻʼ’‘\'`'.includes(c) ? [s[0], s[1], s[2], s[3] - s[4] * 0.2, s[4] * 0.55] : s; }; // the small marks of Oʻ and Gʻ stand close to their letter
/** Width of a line, capitals one high */
export const textWidth = (s, font = 0) => { let w = 0; for (const c of s) w += c === ' ' ? 9 : spot(font, c)[4]; return w / SHEET.cap; };

export function createFamous({ rgb, cap }) {
  const ring = (f) => { const r = []; for (let i = 0; i < f.length; i += 2) r.push([f[i] / 10, f[i + 1] / 10]); return r; };
  const area2 = (r) => { let a = 0; for (let i = 0, n = r.length; i < n; i++) { const p = r[i], q = r[(i + 1) % n]; a += p[0] * q[1] - q[0] * p[1]; } return a; };
  // a flat piece, its points in order round the edge seen from outside (counter-clockwise)
  const face = (b, P, c, lay, uv) => {
    let nx = 0, ny = 0, nz = 0; for (let i = 1; i < P.length - 1; i++) { const u = P[i].map((v, k) => v - P[0][k]), w = P[i + 1].map((v, k) => v - P[0][k]); nx += u[1] * w[2] - u[2] * w[1]; ny += u[2] * w[0] - u[0] * w[2]; nz += u[0] * w[1] - u[1] * w[0]; }
    const l = Math.hypot(nx, ny, nz) || 1, k = P.map((p, i) => b.add(p[0], p[1], p[2], nx / l, ny / l, nz / l, c, uv ? uv[i][0] : 0, uv ? uv[i][1] : 0, lay)); for (let i = 1; i < k.length - 1; i++) b.tri(k[0], k[i], k[i + 1]);
  };
  // turned shape; prof: [radius, y] from bottom to top; ribs: how deep every second line goes in
  const lathe = (b, x, z, prof, seg, c, lay = PL, c2 = c, rib = 0, a0 = 0, a1 = Math.PI * 2) => {
    const o = b.v, n = prof.length;
    for (let j = 0; j < n; j++) { const [r, y] = prof[j], p = prof[Math.max(0, j - 1)], q = prof[Math.min(n - 1, j + 1)], dr = q[0] - p[0], dy = q[1] - p[1], l = Math.hypot(dr, dy) || 1; for (let s = 0; s <= seg; s++) { const a = a0 + (a1 - a0) * s / seg, k = rib && s % 2 ? 1 - rib : 1, sn = Math.sin(a), cs = Math.cos(a); b.add(x + sn * r * k, y, z + cs * r * k, sn * dy / l, -dr / l, cs * dy / l, s % 2 ? c2 : c, 0, 0, lay); } }
    for (let j = 0; j < n - 1; j++) for (let s = 0; s < seg; s++) { const p = o + j * (seg + 1) + s, q = p + seg + 1; if (prof[j][0] > 1e-3) b.tri(p, p + 1, q + 1); if (prof[j + 1][0] > 1e-3) b.tri(p, q + 1, q); }
  };
  const dome = (b, x, z, r, y, h, c, { drum = 0, ribs = 0, seg = 24, dc = c, fin = true, onion = 0 } = {}) => {
    if (drum) { lathe(b, x, z, [[r * 0.96, y], [r * 0.96, y + drum]], seg, dc); y += drum; lathe(b, x, z, [[r * 0.96, y - 0.35], [r * 1.05, y - 0.2], [r * 1.05, y], [r * 0.9, y]], seg, dc); }
    const P = [], n = 9; for (let i = 0; i <= n; i++) { const t = i / n, a = t * Math.PI / 2; P.push(onion ? [r * (Math.sin(Math.PI * (0.28 + 0.72 * t)) ** 0.8 * 1.12) * (t < 1 ? 1 : 0) + (t < 1 ? 0.04 : 0), y + h * t] : [t < 1 ? r * Math.cos(a) ** 0.85 * (1 + 0.05 * Math.sin(a * 2)) : 0, y + h * (0.94 * Math.sin(a) + 0.06 * t ** 3)]); }
    lathe(b, x, z, P, ribs ? ribs * 2 : seg, c, PL, ribs ? c.map((v) => v * 0.8 | 0) : c, ribs ? 0.05 : 0);
    if (fin) lathe(b, x, z, [[0.14, y + h - 0.2], [0.1, y + h + r * 0.18], [0.34, y + h + r * 0.22 + 0.2], [0.06, y + h + r * 0.24 + 0.6], [0, y + h + r * 0.3 + 1.1]], 6, rgb('#c99b3a'));
  };

  /** walls: the tile's walls of this square; letters: its signs; rec(wall): balconies and pipes later; stop(x, z, x, z, height): a line nobody walks or drives through */
  function famous(walls, letters, d, seed, rec, stop) {
    const M = (d.ma || 0) * 32, b = M ? Object.assign(Object.create(walls), { add: (x, y, z, nx, ny, nz, c, u, v, l) => walls.add(x, y, z, nx, ny, nz, c, u, v, l + M) }) : walls, rings = d.r.map(ring); // M: what the walls are made of (look.js)
    if (area2(rings[0]) < 0) rings[0].reverse(); for (let i = 1; i < rings.length; i++) if (area2(rings[i]) > 0) rings[i].reverse();
    const H = d.h, f = Math.max(1, d.f || Math.round(H / 3.4)), wall = rgb(d.w || '#e3d8c3'), trim = rgb(d.a || '#efe9dc'), lay = d.st === 4 && d.w ? 18 : d.st ?? 5, gr = d.g || 0, fh = H / f, X = d.x || [], roofC = rgb(d.rc || '#9b958b');
    const TI = PL + 192 - M; // glazed tiles with a pattern (look.js, material 6)
    const E = d.e || [rings[0][0][0], rings[0][0][1], 1, 0, 10], EL = E[4]; let [ex, ez, tx, tz] = E, ox = tz, oz = -tx; // the way out of the front
    // the parts that follow stand in a frame of their own: moved by u, v and turned so many quarters (1: the front looks along +u); without numbers: the front of the house again
    const frame = (u = 0, v = 0, q = 0) => { [ex, ez, tx, tz] = E; ox = tz; oz = -tx; const p = at(u, 0, v); for (let i = 0; i < q; i++) [tx, tz] = [-tz, tx]; ex = p[0]; ez = p[2]; ox = tz; oz = -tx; };
    const at = (u, y, v) => [ex + tx * u + ox * v, y, ez + tz * u + oz * v]; // u along the front to the right as the ring runs, v out of it
    const box = (u0, u1, y0, y1, v0, v1, c, l = PL, uv = null, open = '') => { // a box in the frame of the front
      const p = (u, y, v) => at(u, y, v), B = uv ? [[uv[0], uv[1]], [uv[0], uv[3]], [uv[2], uv[3]], [uv[2], uv[1]]] : null;
      face(b, [p(u0, y0, v1), p(u0, y1, v1), p(u1, y1, v1), p(u1, y0, v1)], c, l, B);
      if (!open.includes('s')) { face(b, [p(u1, y0, v1), p(u1, y1, v1), p(u1, y1, v0), p(u1, y0, v0)], c, l); face(b, [p(u0, y0, v0), p(u0, y1, v0), p(u0, y1, v1), p(u0, y0, v1)], c, l); }
      if (!open.includes('t')) face(b, [p(u0, y1, v0), p(u1, y1, v0), p(u1, y1, v1), p(u0, y1, v1)], c, l);
      if (!open.includes('b') && y0 > 0.3) face(b, [p(u0, y0, v0), p(u0, y0, v1), p(u1, y0, v1), p(u1, y0, v0)], c, l);
      if (open.includes('k')) face(b, [p(u1, y0, v0), p(u1, y1, v0), p(u0, y1, v0), p(u0, y0, v0)], c, l);
    };
    // a ledge that runs round a ring: from y0 to y1, standing `out` metres before the wall
    const out = (r, o) => r.map((q, i) => { const p = r[(i + r.length - 1) % r.length], s = r[(i + 1) % r.length]; let ax = q[0] - p[0], az = q[1] - p[1], bx = s[0] - q[0], bz = s[1] - q[1]; const la = Math.hypot(ax, az) || 1, lb = Math.hypot(bx, bz) || 1; ax /= la; az /= la; bx /= lb; bz /= lb; const nx = az + bz, nz = -ax - bx, k = o / Math.max(0.35, (nx * nx + nz * nz) / 2); return [q[0] + nx * k, q[1] + nz * k]; });
    const ledge = (r, y0, y1, o, c, l = PL, under = true) => { const q = out(r, o); for (let i = 0; i < r.length; i++) { const j = (i + 1) % r.length, [a, e] = [r[i], r[j]], [p, s] = [q[i], q[j]]; if (Math.hypot(e[0] - a[0], e[1] - a[1]) < 0.3) continue; face(b, [[p[0], y0, p[1]], [p[0], y1, p[1]], [s[0], y1, s[1]], [s[0], y0, s[1]]], c, l); face(b, [[p[0], y1, p[1]], [a[0], y1, a[1]], [e[0], y1, e[1]], [s[0], y1, s[1]]], c, l); if (under) face(b, [[a[0], y0, a[1]], [p[0], y0, p[1]], [s[0], y0, s[1]], [e[0], y0, e[1]]], c, l); } };
    // walls of a ring with a facade picture, floors counted from y0
    const skin = (r, y0, y1, n, l, c, ground, note) => {
      const g0 = ground ? (y1 - y0) / n : 0;
      for (let i = 0; i < r.length; i++) {
        const p = r[i], q = r[(i + 1) % r.length], dx = q[0] - p[0], dz = q[1] - p[1], L = Math.hypot(dx, dz); if (L < 0.05) continue; const nx = dz / L, nz = -dx / L, bays = Math.round(L / 3.2), k = bays ? l : lay === 18 ? 18 : PL, u0 = (seed * 3 + i * 5) % 8, u1 = u0 + Math.max(bays, 1) / 4;
        const strip = (a, e, v0, v1, m, col) => { const s = [[p, a, u0, v0], [p, e, u0, v1], [q, e, u1, v1], [q, a, u1, v0]].map(([t, y, u, v]) => b.add(t[0], y, t[1], nx, 0, nz, col, u, v, m)); b.i.push(s[0], s[1], s[2], s[0], s[2], s[3]); };
        if (ground && bays) { const row = seed % 4; strip(y0, y0 + g0, row / 4, (row + 1) / 4, ground, ground === 8 ? rgb('#b5afa3') : c); if (n > 1) strip(y0 + g0, y1, 0.25, n / 4, k, c); } else strip(y0, y1, 0, n / 4, k, c);
        if (note && !M && bays && i < 60 && [2, 3, 9].includes(l)) rec({ x: p[0], z: p[1], tx: dx / L, tz: dz / L, nx, nz, L, H: y1, s: seed, lay: l, floors: n, bays, ground: ground || 0 });
      }
    };
    const column = (u, v, y0, y1, r, c, seg = 8) => { const [x, , z] = at(u, 0, v); box(u - r * 1.35, u + r * 1.35, y0, y0 + r * 0.9, v - r * 1.35, v + r * 1.35, c, PL, null, 'k'); lathe(b, x, z, [[r, y0 + r * 0.9], [r * 0.86, y1 - r * 1.6], [r * 1.05, y1 - r * 1.1], [r * 1.5, y1]], seg, c); };

    // ---------- body
    const r0 = rings[0], heart = () => { let A = 0, x = 0, z = 0; for (let i = 0; i < r0.length; i++) { const p = r0[i], q = r0[(i + 1) % r0.length], k = p[0] * q[1] - q[0] * p[1]; A += k; x += (p[0] + q[0]) * k; z += (p[1] + q[1]) * k; } return [x / 3 / A, z / 3 / A]; };
    for (const r of rings) skin(r, 0, H, f, lay, wall, gr, true);
    const para = d.ro !== 'hip' && d.ro !== 'none' && H > 4.5, parH = para ? (d.pa ?? 0.8) : 0;
    if (parH) for (const r of rings) { skin(r, H, H + parH, 1, d.pl ?? PL, trim, 0); const q = r.slice().reverse(); skin(q, H, H + parH, 1, PL, trim, 0); }
    if (d.ro === 'hip' && r0.length === 4) { // tin roof with four slopes
      const l01 = Math.hypot(r0[1][0] - r0[0][0], r0[1][1] - r0[0][1]), l12 = Math.hypot(r0[2][0] - r0[1][0], r0[2][1] - r0[1][1]), q = out(l01 >= l12 ? r0 : [r0[1], r0[2], r0[3], r0[0]], 0.45), W = Math.min(l01, l12), L = Math.max(l01, l12), t = Math.min(0.5, W / 2 / L), Y = H + W * 0.24, mid = (a, e, k) => [a[0] + (e[0] - a[0]) * k, a[1] + (e[1] - a[1]) * k], e1 = mid(q[0], q[3], 0.5), e2 = mid(q[1], q[2], 0.5), a = mid(e1, e2, t), e = mid(e1, e2, 1 - t), V = (p, y) => [p[0], y, p[1]];
      face(b, [V(q[0], H), V(a, Y), V(e, Y), V(q[1], H)], roofC, RO); face(b, [V(q[2], H), V(e, Y), V(a, Y), V(q[3], H)], roofC, RO); face(b, [V(q[1], H), V(e, Y), V(q[2], H)], roofC, RO); face(b, [V(q[3], H), V(a, Y), V(q[0], H)], roofC, RO);
    } else { cap(b, rings, H, roofC, d.ro === 'tin' ? RO : BI); }
    if (d.co !== 0 && H > 4) { const k = d.co || 0.35; for (const r of rings.slice(0, 1)) { ledge(r, H - 0.45, H, k, trim); if (d.co) ledge(r, H - 0.9, H - 0.45, k * 0.5, trim, PL, true); } }
    if (d.pt !== 0) for (const r of rings.slice(0, 1)) ledge(r, 0, 0.55, 0.12, rgb(d.pc || '#8f877a'), CO, false);

    if (d.dp) for (let i = 0; i < r0.length; i++) { // real piers on the lines between the bays of the picture: how far out
      const p = r0[i], q = r0[(i + 1) % r0.length], L = Math.hypot(q[0] - p[0], q[1] - p[1]), n = Math.round(L / 3.2); if (n < 1 || n > 70) continue; const X0 = (q[0] - p[0]) / L, Z0 = (q[1] - p[1]) / L, w = 0.27, o = d.dp, y1 = H - (d.co ? 0.9 : 0.45);
      for (let j = r0.length > 8 ? 1 : 0; j <= n; j++) { const c = Math.min(L - w, Math.max(w, (L * j) / n)), P = (a, y, t) => [p[0] + X0 * (c + a) + Z0 * t, y, p[1] + Z0 * (c + a) - X0 * t]; face(b, [P(-w, 0, o), P(-w, y1, o), P(w, y1, o), P(w, 0, o)], wall, PL); face(b, [P(w, 0, o), P(w, y1, o), P(w, y1, 0), P(w, 0, 0)], wall, PL); face(b, [P(-w, 0, 0), P(-w, y1, 0), P(-w, y1, o), P(-w, 0, o)], wall, PL); }
    }

    const fence = (u0, u1, v0, v1, h) => { if (!stop) return; const q = [at(u0, 0, v0), at(u1, 0, v0), at(u1, 0, v1), at(u0, 0, v1)]; q.forEach((p, i) => { const e = q[(i + 1) % 4]; stop(p[0], p[2], e[0], e[2], h); }); };
    for (const [n, u = 0, v = 0, W = 0, D = 0, y0 = 0, y1 = 0] of X) if (n === 'frame') frame(u, v, W); else if (n === 'mass' && y0 < 0.6 && y1 > 0.8 && v + D / 2 > 0.4) fence(u - W / 2, u + W / 2, Math.max(v - D / 2, -0.5), v + D / 2, y1); else if (n === 'bed') fence(u - (W || 8) / 2, u + (W || 8) / 2, v - (D || 3) / 2, v + (D || 3) / 2, 0.8); else if (n === 'fountain') { const r = (W || 4) * 0.86; fence(u - r, u + r, v - r, v + r, 1.4); }

    frame();

    // ---------- extra parts
    let signY = null, signV = 0.12, signW = null, high = H + parH;
    for (const [n, ...v] of X) {
      if (n === 'frame') frame(...v);
      else if (n === 'pil') { // flat pillars on the long walls: step, depth, width, up to
        const [st = 3.2, dp = 0.35, w = 0.55, up = H - 0.4, from = 0] = v; for (let i = 0; i < r0.length; i++) { const p = r0[i], q = r0[(i + 1) % r0.length], L = Math.hypot(q[0] - p[0], q[1] - p[1]); if (L < 7) continue; const X0 = (q[0] - p[0]) / L, Z0 = (q[1] - p[1]) / L, k = Math.max(1, Math.round(L / st)); if (k > 60) continue; for (let j = 0; j <= k; j++) { const c = Math.min(L - w / 2, Math.max(w / 2, (L * j) / k)), P = (o, y, t) => [p[0] + X0 * (c + o) + Z0 * t, y, p[1] + Z0 * (c + o) - X0 * t]; face(b, [P(-w / 2, from, dp), P(-w / 2, up, dp), P(w / 2, up, dp), P(w / 2, from, dp)], trim, PL); face(b, [P(w / 2, from, dp), P(w / 2, up, dp), P(w / 2, up, 0), P(w / 2, from, 0)], trim, PL); face(b, [P(-w / 2, from, 0), P(-w / 2, up, 0), P(-w / 2, up, dp), P(-w / 2, from, dp)], trim, PL); } }
      } else if (n === 'bands') { const [o = 0.45, t = 0.35, first = 1, c = d.a || '#efe9dc'] = v; for (let i = first; i < f; i++) ledge(r0, i * fh - t / 2, i * fh + t / 2, o, rgb(c)); // slabs between the floors
      } else if (n === 'upper') { // smaller storeys on the roof: part of the outline, metres, floors, layer
        const [k = 0.6, hh = 4, fl = 1, l = lay] = v, cx = r0.reduce((s, p) => s + p[0], 0) / r0.length, cz = r0.reduce((s, p) => s + p[1], 0) / r0.length, q = r0.map((p) => [cx + (p[0] - cx) * k, cz + (p[1] - cz) * k]); skin(q, H, H + hh, fl, l, wall, 0); cap(b, [q], H + hh, roofC, BI); ledge(q, H + hh - 0.4, H + hh, 0.3, trim);
      } else if (n === 'shell') { // a slanting or bulging skin round the whole house, as on a stadium: from, to, size of the outline below and above (1 = the outline), layer, colour, bulge
        const [y0 = 0, y1 = H, k0 = 1, k1 = 1, l0 = PL, c = d.w || '#e3d8c3', bulge = 0] = v, l = l0 === 4 ? 18 : l0, C = rgb(c), [cx, cz] = heart(), m = bulge ? 4 : 1, at_ = (p, j) => { const t = j / m, k = k0 + (k1 - k0) * t + bulge * Math.sin(t * Math.PI); return [cx + (p[0] - cx) * k, y0 + (y1 - y0) * t, cz + (p[1] - cz) * k]; }; let run = 0;
        for (let i = 0; i < r0.length; i++) { const p = r0[i], q = r0[(i + 1) % r0.length], u0 = run / 12.8; run += Math.hypot(q[0] - p[0], q[1] - p[1]); for (let j = 0; j < m; j++) { const h = [j, j + 1].map((a) => ((y1 - y0) * a) / m / 12.4); face(b, [at_(p, j), at_(p, j + 1), at_(q, j + 1), at_(q, j)], C, l, [[u0, h[0]], [u0, h[1]], [run / 12.8, h[1]], [run / 12.8, h[0]]]); } }
        if (y0 > 2 && k0 > 1) for (let i = 0; i < r0.length; i++) { const p = r0[i], q = r0[(i + 1) % r0.length], a = at_(p, 0), e = at_(q, 0); face(b, [[p[0], y0, p[1]], a, e, [q[0], y0, q[1]]], C, PL); }
      } else if (n === 'veil') { // a pierced white skin hung round the whole house, its lower edge rising and falling in waves: from, to, height of the waves, their number, turn, size of the outline, colour, colour of the holes
        const [y0 = 5, y1 = H, wave = 3, times = 3, turn = 0, k = 1.03, c = '#f3f2ee', hole = '#8b959b'] = v, [cx, cz] = heart(), q = r0.map((p) => [cx + (p[0] - cx) * k, cz + (p[1] - cz) * k]), all = q.reduce((t, p, i) => t + Math.hypot(q[(i + 1) % q.length][0] - p[0], q[(i + 1) % q.length][1] - p[1]), 0), C = rgb(c), D = rgb(hole); let run = 0;
        const at_ = (t) => Math.sin((t / all) * times * Math.PI * 2 + turn), low = (t) => y0 + wave * (0.5 + 0.5 * at_(t)), up = (t) => y1 + wave * 0.4 * at_(t);
        for (let i = 0; i < q.length; i++) { const p = q[i], e = q[(i + 1) % q.length], L = Math.hypot(e[0] - p[0], e[1] - p[1]), X = (e[0] - p[0]) / L, Z = (e[1] - p[1]) / L, m = Math.max(1, Math.round(L / 4)), P = (a, y, o = 0) => [p[0] + X * a + Z * o * side, y, p[1] + Z * a - X * o * side], side = area2(q) > 0 ? 1 : -1;
          for (let j = 0; j < m; j++) { const a = (L * j) / m, z = (L * (j + 1)) / m; face(b, [P(a, low(run + a)), P(a, up(run + a)), P(z, up(run + z)), P(z, low(run + z))], C, PL); face(b, [P(a, up(run + a)), P(a, up(run + a), -2.5), P(z, up(run + z), -2.5), P(z, up(run + z))], C, PL); }
          for (let r = 0, y = y0 + 1.2; y < y1 + wave; y += 1.05, r++) for (let a = r % 2 ? 0.75 : 1.5; a < L - 0.6; a += 1.5) if (y > low(run + a) + 1 && y < up(run + a) - 0.9) face(b, [P(a - 0.52, y, 0.05), P(a, y + 0.7, 0.05), P(a + 0.52, y, 0.05), P(a, y - 0.7, 0.05)], D, PL);
          run += L; }
      } else if (n === 'vault') { // low curved roof over the whole house: rise, colour, foot, size of the outline, layer
        const [rise = 4, c = d.rc || '#9b958b', y = H, k = 1, l = RO] = v, [cx, cz] = heart(), C = rgb(c), m = 6, at_ = (p, j) => { const a = (j / m) * Math.PI / 2, q = k * Math.cos(a); return [cx + (p[0] - cx) * q, y + rise * Math.sin(a), cz + (p[1] - cz) * q]; };
        for (let i = 0; i < r0.length; i++) for (let j = 0; j < m; j++) { const p = r0[i], q = r0[(i + 1) % r0.length]; face(b, j < m - 1 ? [at_(p, j), at_(p, j + 1), at_(q, j + 1), at_(q, j)] : [at_(p, j), at_(p, m), at_(q, j)], C, l); }
      } else if (n === 'round') { // round tower, bay or porch: middle u, v, radius, from, to, layer, colour
        const [u = 0, w = 0, r = 5, y0 = 0, y1 = H, l0 = 4, c = '#6f93ad'] = v, l = l0 === 4 ? 18 : l0, [x, , z] = at(u, 0, w), m = r > 6 ? 24 : 16, k = Math.max(4, Math.round((2 * Math.PI * r) / 3.2)) / 4, h4 = Math.max(1, Math.round((y1 - y0) / 3.3)) / 4, q = []; for (let i = 0; i < m; i++) { const a = -(i / m) * Math.PI * 2; q.push([x + Math.cos(a) * r, z + Math.sin(a) * r]); } if (area2(q) < 0) q.reverse();
        for (let i = 0; i < m; i++) { const p = q[i], e = q[(i + 1) % m]; face(b, [[p[0], y0, p[1]], [p[0], y1, p[1]], [e[0], y1, e[1]], [e[0], y0, e[1]]], rgb(c), l, [[(k * i) / m, 0], [(k * i) / m, h4], [(k * (i + 1)) / m, h4], [(k * (i + 1)) / m, 0]]); } if (y0 > 0.5) face(b, q.map((p) => [p[0], y0, p[1]]), rgb(c), PL); cap(b, [q], y1, roofC, BI); if (y1 - y0 > 2) ledge(q, y1 - 0.35, y1, 0.2, trim);
      } else if (n === 'columns' || n === 'portico') { // a row of columns under a beam before the front: number, width, depth, height, gable height, radius
        const [k = 6, W0 = EL * 0.5, D = 4, hh = Math.min(H - 0.3, 9), gable = 0, r = Math.max(0.28, hh * 0.045)] = v, W = Math.min(W0, EL + 2), c = trim; for (let i = 0; i < k; i++) column(-W / 2 + r * 2 + (W - r * 4) * (k > 1 ? i / (k - 1) : 0.5), D - r * 2, 0.45, hh - 1.1, r, c, hh > 7 ? 10 : 8);
        box(-W / 2 - 0.3, W / 2 + 0.3, hh - 1.1, hh, 0, D + 0.2, c, PL); box(-W / 2 - 0.55, W / 2 + 0.55, hh, hh + 0.3, 0, D + 0.45, c, PL); for (let i = 0; i < 3; i++) box(-W / 2 - 0.6, W / 2 + 0.6, i * 0.15, i * 0.15 + 0.15, 0, D + 1.2 - i * 0.35, rgb('#b9b4aa'), PA);
        if (gable) { high = Math.max(high, hh + gable); const y = hh + 0.3, w = W / 2 + 0.55, z = D + 0.45; face(b, [at(-w, y, z), at(0, y + gable, z), at(w, y, z)], c, PL); face(b, [at(-w, y, 0), at(0, y + gable, 0), at(0, y + gable, z), at(-w, y, z)], roofC, RO); face(b, [at(w, y, z), at(0, y + gable, z), at(0, y + gable, 0), at(w, y, 0)], roofC, RO); }
        if (d.n && !d.sy) { signY = hh - 1.05; signV = D + 0.24; signW = W * 0.9; d = { ...d, sz: Math.min(d.sz || 0.6, 0.6), sb: null }; }
      } else if (n === 'glass') { // a sheet of glass before the front: width, from, to, depth, middle
        const [W = 10, y0 = 0, y1 = H, D = 0.5, u = 0, c = '#6f93ad'] = v; box(u - W / 2, u + W / 2, y0, y1, 0, D, rgb(c), 18, [0, y0 / 12.4, Math.max(1, Math.round(W / 3.2)) / 4, y1 / 12.4]);
      } else if (n === 'canopy') { const [W = 8, D = 3, y = 3.4, c = d.a || '#e8e4da', posts = 1] = v; box(-W / 2, W / 2, y, y + 0.45, 0, D, rgb(c), PL); if (posts) for (const q of [-1, 1]) { const [x, , z] = at(q * (W / 2 - 0.4), 0, D - 0.4); lathe(b, x, z, [[0.13, 0], [0.13, y]], 6, rgb('#9a9c9c')); }
      } else if (n === 'mass') { // a block of its own on or before the building: middle u, v, width, depth, from, to, layer, colour
        const [u = 0, w = 0, W = 6, D = 6, y0 = 0, y1 = H + 3, l0 = PL, c = d.w || '#e3d8c3'] = v, l = l0 === 4 ? 18 : l0, C = rgb(c), k = (L) => Math.max(1, Math.round(L / 3.2)) / 4, h4 = Math.max(1, Math.round((y1 - y0) / 3.3)) / 4; const q = [[u - W / 2, w - D / 2], [u + W / 2, w - D / 2], [u + W / 2, w + D / 2], [u - W / 2, w + D / 2]].reverse().map(([s, t]) => { const p = at(s, 0, t); return [p[0], p[2]]; }); if (area2(q) < 0) q.reverse();
        for (let i = 0; i < 4; i++) { const p = q[i], s = q[(i + 1) % 4], L = Math.hypot(s[0] - p[0], s[1] - p[1]); face(b, [[p[0], y0, p[1]], [p[0], y1, p[1]], [s[0], y1, s[1]], [s[0], y0, s[1]]], C, l, [[0, 0], [0, h4], [k(L), h4], [k(L), 0]]); } cap(b, [q], y1, roofC, BI); if (y1 - y0 > 2) ledge(q, y1 - 0.35, y1, 0.2, trim);
      } else if (n === 'dome') { const [u = 0, w = -10, r = 5, h = r, c = '#3aa0b0', drum = 1.5, ribs = 0, y = H, onion = 0, dc = d.w || '#e8dfcc'] = v, [x, , z] = at(u, 0, w); dome(b, x, z, r, y, h, rgb(c), { drum, ribs, onion: onion > 0, fin: onion >= 0, dc: rgb(dc), seg: r > 6 ? 32 : 16 });
      } else if (n === 'minaret') { const [u = 0, w = 0, h = 25, r = 1.6, c = d.w || '#d9c4a0', cc = '#3aa0b0'] = v, [x, , z] = at(u, 0, w), C = rgb(c), B = rgb(cc); lathe(b, x, z, [[r * 1.3, 0], [r * 1.25, 2.2], [r, 2.6], [r * 0.72, h * 0.8]], 12, C); for (const q of [0.3, 0.5, 0.7]) lathe(b, x, z, [[r * (1.02 - 0.36 * q), h * q], [r * (1.06 - 0.36 * q), h * q + 0.1], [r * (1.06 - 0.36 * q), h * q + 0.9], [r * (1 - 0.36 * q), h * q + 1]], 12, B); lathe(b, x, z, [[r * 0.72, h * 0.8], [r * 1.15, h * 0.83], [r * 1.15, h * 0.85], [r * 0.62, h * 0.85], [r * 0.62, h * 0.93], [r * 0.9, h * 0.94], [r * 0.85, h * 0.95]], 12, C); dome(b, x, z, r * 0.7, h * 0.95, r * 1.1, B, { seg: 12 });
      } else if (n === 'portal') { // peshtoq: tall screen with a deep pointed arch: width, height, depth before the wall, arch width, arch height, tile colour, middle
        const [W = 10, hh = H + 4, D = 1.5, aw = W * 0.55, ah = hh * 0.74, c = '#2f6f9a', u = 0] = v, C = wall, B = rgb(c), z = D, back = -1.6, N = 6, a = aw / 2, sp = ah * 0.62, L = [[-a, 0.3]]; for (let i = 0; i <= N; i++) { const t = i / N; L.push([-a * (1 - t), sp + (ah - sp) * (Math.sin(t * Math.PI / 2) ** 0.8 * 0.86 + 0.14 * t)]); } const R = L.map(([x, y]) => [-x, y]), w = W / 2, bw = Math.min(0.9, (w - a) * 0.6), P = (x, y, q) => at(u + x, y, q);
        for (let i = 0; i < L.length - 1; i++) { const [p, q] = [L[i], L[i + 1]]; if (q[1] - p[1] > 1e-4) { face(b, [P(-w + bw, p[1], z), P(-w + bw, q[1], z), P(q[0], q[1], z), P(p[0], p[1], z)], i < 1 ? C : B, i < 1 ? PL : TI); face(b, [P(-p[0], p[1], z), P(-q[0], q[1], z), P(w - bw, q[1], z), P(w - bw, p[1], z)], i < 1 ? C : B, i < 1 ? PL : TI); face(b, [P(p[0], p[1], back), P(q[0], q[1], back), P(-q[0], q[1], back), P(-p[0], p[1], back)], rgb('#8f7f66'), PL); } face(b, [P(p[0], p[1], z), P(q[0], q[1], z), P(q[0], q[1], back), P(p[0], p[1], back)], C, PL); face(b, [P(-p[0], p[1], back), P(-q[0], q[1], back), P(-q[0], q[1], z), P(-p[0], p[1], z)], C, PL); }
        const top_ = L[L.length - 1][1]; face(b, [P(-w + bw, top_, z), P(-w + bw, hh - 1, z), P(w - bw, hh - 1, z), P(w - bw, top_, z)], B, TI); for (const s of [-1, 1]) { const q = [s * w, s * (w - bw)].sort((x, y) => x - y); face(b, [P(q[0], 0, z), P(q[0], hh, z), P(q[1], hh, z), P(q[1], 0, z)], C, PL); } face(b, [P(-w + bw, hh - 1, z), P(-w + bw, hh, z), P(w - bw, hh, z), P(w - bw, hh - 1, z)], trim, PL);
        for (const s of [-1, 1]) { const q = [P(s * w, 0, z), P(s * w, hh, z), P(s * w, hh, -2.2), P(s * w, 0, -2.2)]; face(b, s > 0 ? q : q.reverse(), C, PL); } face(b, [P(-w, hh, z), P(-w, hh, -2.2), P(w, hh, -2.2), P(w, hh, z)], C, PL); face(b, [P(w, H, -2.2), P(w, hh, -2.2), P(-w, hh, -2.2), P(-w, H, -2.2)], C, PL);
        box(u - aw * 0.22, u + aw * 0.22, 0.3, sp * 0.62, back, back + 0.12, rgb('#5a3a22'), PL, null, 'b'); if (d.n && !d.sy) { signY = Math.max(top_ + 0.1, hh - 2.6); signV = z + 0.08; signW = W * 0.72; }
      } else if (n === 'tower') { // little tower with a pointed or round top: u, v, half width, up to, colour of the top (2: of the whole), kind (0 tent, 1 onion, 2 flat)
        const [u = 0, w = 0, r = 2, hh = H + 6, c = '#7d8f95', kind = 0, sides = 4] = v, [x, , z] = at(u, 0, w), k = sides === 4 ? Math.SQRT2 : 1, turn = Math.atan2(ox, oz) + (sides === 4 ? Math.PI / 4 : 0); const C = kind === 2 ? rgb(c) : wall; lathe(kind === 2 && sides > 9 ? walls : b, x, z, [[r * k, 0], [r * k, hh]], sides, C, PL, C, 0, turn, turn + Math.PI * 2); lathe(b, x, z, [[r * k, hh - 0.4], [r * k * 1.15, hh - 0.2], [r * k * 1.15, hh], [0.1, hh]], sides, kind === 2 ? C : trim, PL, kind === 2 ? C : trim, 0, turn, turn + Math.PI * 2);
        if (kind === 0) lathe(b, x, z, [[r * k * 1.1, hh], [0, hh + r * 2.6]], sides, rgb(c), RO, rgb(c), 0, turn, turn + Math.PI * 2); else if (kind === 1) dome(b, x, z, r * 0.8, hh, r * 1.9, rgb(c), { drum: r * 0.6, onion: 1, seg: 16, dc: wall });
      } else if (n === 'fins') { // upright blades on the front: step, depth, colour, from, to
        const [st = 1.6, dp = 0.6, c = d.a || '#efe9dc', y0 = fh, y1 = H] = v, k = Math.min(60, Math.round(EL / st)); for (let i = 0; i <= k; i++) { const u = -EL / 2 + (EL * i) / k; box(u - 0.08, u + 0.08, y0, y1, 0, dp, rgb(c), PL, null, 'tb'); }
      } else if (n === 'mosaic') { // a coloured panel on the front: middle, width, from, to, colours
        const [u = 0, W = 6, y0 = 2, y1 = H - 1, c = '#3b7fa3', c2 = '#d9a441'] = v, k = Math.max(2, Math.round(W / 1.2)), m = Math.max(2, Math.round((y1 - y0) / 1.2)); if (k * m < 120) for (let i = 0; i < k; i++) for (let j = 0; j < m; j++) { const q = (i * 7 + j * 5 + i * j) % 5; box(u - W / 2 + (W * i) / k, u - W / 2 + (W * (i + 1)) / k, y0 + ((y1 - y0) * j) / m, y0 + ((y1 - y0) * (j + 1)) / m, 0, 0.06, rgb(q < 2 ? c : q < 4 ? c2 : '#e9e2d2'), PL, null, 'stb'); }
      } else if (n === 'lattice') { // panjara that stands before the glass: middle u ('all': on every long wall), width, from, to, how far out, mesh, bar, colour, 1: upright squares instead of slanting ones
        const [u = 0, W1 = 20, y0 = 1, y1 = H - 1, z = 0.5, m = 1.2, g = 0.14, c = d.a || '#efe9dc', sq = 0] = v, C = rgb(c), h = y1 - y0;
        const walls_ = u === 'all' ? r0.map((p, i) => { const q = r0[(i + 1) % r0.length], L = Math.hypot(q[0] - p[0], q[1] - p[1]), X0 = (q[0] - p[0]) / L, Z0 = (q[1] - p[1]) / L; return [L, 0, (a, y, o) => [p[0] + X0 * a + Z0 * o, y, p[1] + Z0 * a - X0 * o]]; }).filter((w) => w[0] > 12) : [[W1, u - W1 / 2, at]];
        for (const [W, x0, at] of walls_) { const G = [[x0, y0], [x0, y1], [x0 + W, y1], [x0 + W, y0]]; face(b, G.map(([a, y]) => at(a, y, 0.06)), rgb('#6f8696'), 18, G.map(([a, y]) => [(a - x0) / 12.8, y / 12.4]));
        const bar = (a, y, e, q) => { const dx = e - a, dy = q - y, l = Math.hypot(dx, dy); if (l < 0.3) return; const px = -dy / l * g / 2, py = dx / l * g / 2, P = (t, k, o) => at(a + dx * t + px * k, y + dy * t + py * k, z + o); face(b, [P(0, -1, 0), P(0, 1, 0), P(1, 1, 0), P(1, -1, 0)], C, PL); face(b, [P(0, -1, -0.16), P(0, -1, 0), P(1, -1, 0), P(1, -1, -0.16)], C.map((k) => k * 0.8 | 0), PL); face(b, [P(1, 1, -0.16), P(1, 1, 0), P(0, 1, 0), P(0, 1, -0.16)], C, PL); };
        if (sq) { for (let k = 0; k <= Math.round(W / m); k++) bar(x0 + k * W / Math.round(W / m), y0, x0 + k * W / Math.round(W / m), y1); for (let k = 0; k <= Math.round(h / m); k++) bar(x0, y0 + k * h / Math.round(h / m), x0 + W, y0 + k * h / Math.round(h / m)); }
        else for (let t = -h + m; t < W; t += m) { const a = Math.max(0, t), e = Math.min(W, t + h); bar(x0 + a, y0 + a - t, x0 + e, y0 + e - t); bar(x0 + W - a, y0 + a - t, x0 + W - e, y0 + e - t); } }
      } else if (n === 'ribs') { // upright ribs on the front and both sides of a block: middle u, width, from, to, v of the front, depth of the block, step, how far out, rib, colour
        const [u = 0, W = 20, y0 = 0, y1 = H, z = 0, D = 0, st = 1.6, o = 0.5, w = 0.22, c = d.a || '#efe9dc'] = v, C = rgb(c), k = Math.round(W / st), e = Math.round(D / st), h = w / 2; for (let i = 0; i <= k; i++) { const a = u - W / 2 + i * W / k; box(a - h, a + h, y0, y1, z, z + o, C); }
        for (let i = 1; i <= e; i++) { const t = z - i * D / e; box(u - W / 2 - o, u - W / 2, y0, y1, t - h, t + h, C); box(u + W / 2, u + W / 2 + o, y0, y1, t - h, t + h, C); }
      } else if (n === 'archglass') { // window with a round or pointed head: middle u, width, foot, top, v, frame, its colour, glass, upright bars, 1: pointed
        const [u = 0, W = 6, y0 = 0.5, y1 = H, z = 0.1, fr = 0.4, c = d.a || '#efe9dc', g = '#6f93ad', bars = 2, sharp = 0] = v, a = W / 2, rise = Math.min(sharp ? a * 1.25 : a, (y1 - y0) * 0.8), y = y1 - rise, N = 10, C = rgb(c), top = (t) => (sharp ? y + rise * Math.min(1, Math.sin(Math.acos(Math.min(1, t))) * 0.82 + 0.18 * (1 - t)) : y + rise * Math.sqrt(Math.max(0, 1 - t * t)));
        const L = [[-a, y0]]; for (let i = 0; i <= N; i++) { const q = -Math.cos((i * Math.PI) / N); L.push([a * q, top(Math.abs(q))]); } L.push([a, y0]);
        face(b, L.map(([x, h]) => at(u + x, h, z)), rgb(g), 18, L.map(([x, h]) => [(x + a) / 12.8, h / 12.4]));
        if (fr) { const O = L.map(([x, h]) => (h <= y + 1e-6 ? [x + Math.sign(x) * fr, h] : [x * (1 + fr / a), y + (h - y) * (1 + fr / rise)])), f1 = z + 0.35; for (let i = 0; i < L.length - 1; i++) { const [p, q, e, o] = [L[i], L[i + 1], O[i + 1], O[i]]; face(b, [at(u + p[0], p[1], f1), at(u + o[0], o[1], f1), at(u + e[0], e[1], f1), at(u + q[0], q[1], f1)], C, PL); face(b, [at(u + p[0], p[1], z), at(u + p[0], p[1], f1), at(u + q[0], q[1], f1), at(u + q[0], q[1], z)], C, PL); face(b, [at(u + o[0], o[1], z - 0.1), at(u + e[0], e[1], z - 0.1), at(u + e[0], e[1], f1), at(u + o[0], o[1], f1)], C, PL); } }
        for (let i = 1; i <= bars; i++) { const x = -a + (W * i) / (bars + 1); box(u + x - 0.07, u + x + 0.07, y0, top(Math.abs(x / a)), z, z + 0.14, C, PL, null, 'tb'); } if (bars) for (let h = y; h > y0 + 1; h -= 2.6) box(u - a, u + a, h - 0.07, h + 0.07, z, z + 0.12, C, PL, null, 's');
      } else if (n === 'line') { // a bent band before the wall: width, v of its face, how thick, colour, then its points u, y
        const [g = 0.5, z = 0.3, D = 0.3, c = d.a || '#efe9dc', ...q] = v, C = rgb(c), N = q.length / 2, e = []; for (let i = 0; i < N; i++) { const p = Math.max(0, i - 1), o = Math.min(N - 1, i + 1), dx = q[o * 2] - q[p * 2], dy = q[o * 2 + 1] - q[p * 2 + 1], l = Math.hypot(dx, dy) || 1; e.push([q[i * 2] - (dy / l) * g / 2, q[i * 2 + 1] + (dx / l) * g / 2, q[i * 2] + (dy / l) * g / 2, q[i * 2 + 1] - (dx / l) * g / 2]); }
        for (let i = 0; i < N - 1; i++) { const a = e[i], o = e[i + 1]; face(b, [at(a[2], a[3], z), at(a[0], a[1], z), at(o[0], o[1], z), at(o[2], o[3], z)], C, PL); face(b, [at(a[0], a[1], z), at(a[0], a[1], z - D), at(o[0], o[1], z - D), at(o[0], o[1], z)], C, PL); face(b, [at(a[2], a[3], z - D), at(a[2], a[3], z), at(o[2], o[3], z), at(o[2], o[3], z - D)], C, PL); }
      } else if (n === 'tiles') { // a sheet of patterned glazed tiles on the wall: middle u, width, from, to, v, colour
        const [u = 0, W = 2, y0 = 1, y1 = H, z = 0.1, c = '#3f7f9a'] = v; face(b, [at(u - W / 2, y0, z), at(u - W / 2, y1, z), at(u + W / 2, y1, z), at(u + W / 2, y0, z)], rgb(c), TI);
      } else if (n === 'barrel') { // round roof along the depth of the house: middle u, width, v of its front, depth, foot, rise, colour, layer
        const [u = 0, W = 20, z = 0, D = 40, y = H, h = W / 2, c = d.rc || '#9b958b', l = RO] = v, C = rgb(c), N = 14, P = (i, q) => { const a = Math.PI * (1 - i / N); return at(u + (Math.cos(a) * W) / 2, y + Math.sin(a) * h, q); };
        for (let i = 0; i < N; i++) face(b, [P(i, z), P(i, z - D), P(i + 1, z - D), P(i + 1, z)], C, l); const e = []; for (let i = 0; i <= N; i++) e.push(P(i, z)); face(b, e, wall, PL); const r = []; for (let i = N; i >= 0; i--) r.push(P(i, z - D)); face(b, r, wall, PL);
      } else if (n === 'words') { // letters of their own beside the name: text, u, y, v, size, colour, font
        const [t = '', u = 0, y = H, z = 0.2, k = 1, c = '#2c5fa6', fo = 0] = v; if (letters) sign(b, letters, [ex, ez, tx, tz, EL], { n: [t], u: -u, y, v: z, sz: k, sc: c, fo, sw: 60 });
      } else if (n === 'panjara') { // broad bays of carved lattice with thick crossing bands, narrow windows and an upright fin between them: middle u, width, from, to, v, bays, colour, glass
        const [u = 0, W = 30, y0 = 5, y1 = H, z = 0.1, k = 7, c = d.a || '#efe9dc', g = '#4a5a64'] = v, C = rgb(c), G = rgb(g), dark = rgb('#8a9092'), w = W / k, a = w * 0.4, h = y1 - y0; const flat = (P, col, l = PL, uv) => face(b, P.map(([x, y, o]) => at(x, y, z + o)), col, l, uv);
        const bar = (x, y, e, q, g2, o) => { const dx = e - x, dy = q - y, l = Math.hypot(dx, dy); if (l < 0.2) return; const px = (-dy / l) * g2, py = (dx / l) * g2, s = [[x - px, y - py, o], [x + px, y + py, o], [e + px, q + py, o], [e - px, q - py, o]]; flat(s, C); };
        flat([[u - W / 2, y0, 0], [u - W / 2, y1, 0], [u + W / 2, y1, 0], [u + W / 2, y0, 0]], G, 18, [[0, 0], [0, h / 12.4], [W / 6.4, h / 12.4], [W / 6.4, 0]]);
        for (let i = 0; i < k; i++) { const m = u - W / 2 + w * (i + 0.5), e = 0.42, i0 = m - a + e, i1 = m + a - e, O = 0.75; for (const s of [-1, 1]) { const q = [m + s * a, m + s * (a - e)].sort((x, y) => x - y); box(q[0], q[1], y0, y1, z, z + O + 0.1, C); }
          flat([[i0, y0, 0.3], [i0, y1, 0.3], [i1, y1, 0.3], [i1, y0, 0.3]], dark); const iw = i1 - i0, st = iw / 4, sl = 1.7; // the fine lattice: uprights and two slants
          for (let j = 0.5; j < 4; j++) bar(i0 + j * st, y0, i0 + j * st, y1, 0.085, O - 0.1); for (let t = y0 - iw * sl; t < y1; t += st * sl) for (const s of [0, 1]) { let x = 0, y = t, x1 = iw, q = t + iw * sl; if (y < y0) { x = (y0 - y) / sl; y = y0; } if (q > y1) { x1 = (y1 - t) / sl; q = y1; } if (x1 > x) bar(s ? i1 - x : i0 + x, y, s ? i1 - x1 : i0 + x1, q, 0.085, O - 0.1); }
          const Y = [1, 0.8, 0.47, 0.15, 0].map((t) => y0 + t * h); for (const s of [-1, 1]) { const A = s < 0 ? i0 : i1, B = s < 0 ? i1 : i0, x = [A, B, A, B]; for (let j = 1; j < 3; j++) bar(x[j - 1], Y[j], x[j], Y[j + 1], 0.3, O); }
          box(m - a, m + a, y0, y0 + 0.5, z, z + O + 0.1, C); box(m - a, m + a, y1 - 0.5, y1, z, z + O + 0.1, C); }
        for (let i = 0; i <= k; i++) { const m = u - W / 2 + w * i; for (const q of [-0.055, 0, 0.055]) box(m + q * w - 0.13, m + q * w + 0.13, y0, y1 + 0.5, z, z + 1.15, C); for (let j = 1; j < 4; j++) box(m - w * 0.1, m + w * 0.1, y0 + (h * j) / 4 - 0.3, y0 + (h * j) / 4 + 0.3, z, z + 0.3, C, PL, null, 's'); }
      } else if (n === 'petals') { // stadium: white petals on slim legs round the outline and a scalloped roof that leans inwards: how many, height, reach, colour, opening of the roof (part of the outline), height of its edge
        const [k = 48, hh = 24, reach = 2.4, c = '#f4f4f1', hole = 0.6, edge = hh + 1] = v, C = rgb(c), shade = C.map((q) => q * 0.86 | 0), S = [0]; for (let i = 0; i < r0.length; i++) { const p = r0[i], q = r0[(i + 1) % r0.length]; S.push(S[i] + Math.hypot(q[0] - p[0], q[1] - p[1])); } const all = S[r0.length], [cx, cz] = heart();
        const on = (s0) => { const s = ((s0 % all) + all) % all; let i = 0; while (i < r0.length - 1 && S[i + 1] <= s) i++; const p = r0[i], q = r0[(i + 1) % r0.length], l = S[i + 1] - S[i], t = (s - S[i]) / l; return [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]; }, w = all / k;
        const pt = (s, o, y) => { const p = on(s), e = on(s + 3), a = on(s - 3), l = Math.hypot(e[0] - a[0], e[1] - a[1]); return [p[0] + ((e[1] - a[1]) / l) * o, y, p[1] - ((e[0] - a[0]) / l) * o]; };
        const T = [[0, 0.07, 0.5, 0.1], [0.22, 0.1, 0.6, 0.2], [0.42, 0.27, 0.75, 0.35], [0.56, 0.5, 0.9, 0.6], [0.78, 0.42, 1, 0.8], [0.92, 0.2, 0.62, 0.5], [1.06, 0, 0.1, 0]]; // height, half width, reach, bulge of the middle line
        for (let i = 0; i < k; i++) { const s = w * (i + 0.5); for (let j = 0; j < T.length - 1; j++) { const [A, B] = [T[j], T[j + 1]].map(([y, h, o, m]) => [pt(s - w * h, o * reach, y * hh), pt(s, (o + m * 0.5) * reach, y * hh), pt(s + w * h, o * reach, y * hh)]); if (T[j + 1][1]) { face(b, [A[0], B[0], B[1], A[1]], C, PL); face(b, [A[1], B[1], B[2], A[2]], C, PL); } else { face(b, [A[0], B[1], A[1]], C, PL); face(b, [A[1], B[1], A[2]], C, PL); } }
          const inn = (s, y, m = hole) => { const p = on(s); return [cx + (p[0] - cx) * m, y, cz + (p[1] - cz) * m]; }, y = hh * 0.57, R = [pt(s - w / 2, 0.85 * reach, y), pt(s, 0.2 * reach, hh * 0.98), pt(s + w / 2, 0.85 * reach, y)], I = [inn(s - w / 2, edge - 1.2), inn(s, edge), inn(s + w / 2, edge - 1.2)];
          face(b, [R[0], I[0], I[1], R[1]], shade, PL); face(b, [R[1], I[1], I[2], R[2]], C, PL); const lo = inn(s - w / 2, edge - 3), le = inn(s + w / 2, edge - 3); face(b, [I[1], I[0], lo, le, I[2]], shade, PL);  }
      } else if (n === 'saddle') { // stadium: a smooth bowl that leans outwards in broad bands, its edge rising on two sides: from, edge lowest and highest, size below and above, bands, colour, turn, opening of the roof
        const [y0 = 5, lo = 16, hi = 24, k0 = 0.98, k1 = 1.12, m = 6, c = '#f3f4f4', turn = 0, hole = 0.62] = v, C = rgb(c), gap = C.map((q) => q * 0.5 | 0), [cx, cz] = heart(), P = r0.map(([x, z]) => { const a = Math.atan2(x - cx, z - cz) - turn; return [x - cx, z - cz, lo + (hi - lo) * Math.cos(a) ** 2]; }), V = (p, t, o = 0) => { const k = k0 + (k1 - k0) * (t + 0.25 * Math.sin(t * Math.PI)) + o; return [cx + p[0] * k, y0 + (p[2] - y0) * t, cz + p[1] * k]; };
        for (let i = 0; i < P.length; i++) { const p = P[i], q = P[(i + 1) % P.length]; for (let j = 0; j < m; j++) { const a = j / m, e = (j + 0.8) / m, n1 = (j + 1) / m; face(b, [V(p, a, 0.012), V(p, e, 0.012), V(q, e, 0.012), V(q, a, 0.012)], C, PL); face(b, [V(p, e, 0.012), V(p, e), V(q, e), V(q, e, 0.012)], C, PL); face(b, [V(p, e), V(p, n1), V(q, n1), V(q, e)], gap, PL); face(b, [V(p, a), V(p, a, 0.012), V(q, a, 0.012), V(q, a)], gap, PL); }
          const I = (p, d0) => [cx + p[0] * hole, p[2] - 2.5 - d0, cz + p[1] * hole], T = (p) => V(p, 1); face(b, [T(p), I(p, 0), I(q, 0), T(q)], C, PL); face(b, [I(q, 0), I(p, 0), I(p, 2), I(q, 2)], gap, PL); face(b, [[cx + p[0], y0, cz + p[1]], V(p, 0), V(q, 0), [cx + q[0], y0, cz + q[1]]], gap, PL); }
      } else if (n === 'stairs') { // a flight down from a terrace: middle u, width, height, v of the edge of the terrace, colour
        const [u = 0, W = 10, y = 1.4, z = 3, c = '#b9b3a8', side = 0] = v, k = Math.max(1, Math.round(y / 0.16) - 1); for (let i = 0; i < k; i++) box(u - W / 2, u + W / 2, 0, y * (k - i) / (k + 1), z + i * 0.32, z + (i + 1) * 0.32, rgb(c), CO);
        if (side) for (const s of [-1, 1]) { const a = u + s * (W / 2 + side / 2), e = z + k * 0.32 + 0.4, q = [a - side / 2, a + side / 2], S = rgb(d.a || '#efe9dc'); face(b, [at(q[0], 0.9, e), at(q[0], y + 0.9, z), at(q[1], y + 0.9, z), at(q[1], 0.9, e)], S, PL); face(b, [at(q[0], 0, e), at(q[0], 0.9, e), at(q[1], 0.9, e), at(q[1], 0, e)], S, PL); face(b, [at(q[1], 0, e), at(q[1], 0.9, e), at(q[1], y + 0.9, z), at(q[1], 0, z)], S, PL); face(b, [at(q[0], 0, z), at(q[0], y + 0.9, z), at(q[0], 0.9, e), at(q[0], 0, e)], S, PL); } // sloping parapets, that thick
      } else if (n === 'bed') { // flower bed: u, v, width, depth
        const [u = 0, z = 12, W = 8, D = 3] = v, k = (Math.round(u) & 1) === 0, S = rgb('#b9b1a4'); box(u - W / 2, u + W / 2, 0, 0.38, z - D / 2, z + D / 2, S, PL); box(u - W / 2 + 0.25, u + W / 2 - 0.25, 0.3, 0.5, z - D / 2 + 0.25, z + D / 2 - 0.25, rgb('#5c7a3c'), 22);
        for (const [q, c] of [[-0.24, k ? '#c8323c' : '#e2b53a'], [0, '#efe7e2'], [0.24, k ? '#d8743a' : '#a8406f']]) box(u - W / 2 + 0.5, u + W / 2 - 0.5, 0.45, 0.68, z + q * D - 0.22, z + q * D + 0.22, rgb(c), 22);
      } else if (n === 'flags') { // flags of the country on white poles: u, v, how many, metres between them
        const [u = 0, z = 10, k = 3, g = 2.2, h = 9] = v; for (let i = 0; i < k; i++) { const a = u + (i - (k - 1) / 2) * g, [x, , w] = at(a, 0, z); lathe(b, x, w, [[0.07, 0], [0.045, h]], 5, rgb('#e8e8e6'), PL); [['#1eb53a', 0, 0.42], ['#ffffff', 0.45, 0.87], ['#0099b5', 0.9, 1.32]].forEach(([c, y0, y1]) => box(a + 0.05, a + 2, h - 1.42 + y0, h - 1.42 + y1, z - 0.015, z + 0.015, rgb(c), PL, null, 'k')); }
      } else if (n === 'fountain') { // u, v, radius
        const [u = 0, z = 14, r = 4] = v, [x, , w] = at(u, 0, z), S = rgb('#c4bcae'); lathe(b, x, w, [[r, 0], [r, 0.55], [r - 0.35, 0.55], [r - 0.35, 0.3]], 24, S, PL); lathe(b, x, w, [[r - 0.35, 0.34], [0, 0.35]], 24, rgb('#6fa3b0'), PL); lathe(b, x, w, [[0.5, 0.3], [0.28, 1.1], [1.3, 1.45], [1.3, 1.55], [0, 1.5]], 16, S, PL);
        for (let i = 0; i < 9; i++) { const a = i * 0.7854, q = i < 8 ? r * 0.55 : 0; lathe(b, x + Math.cos(a) * q, w + Math.sin(a) * q, [[0.05, i < 8 ? 0.35 : 1.5], [0.09, i < 8 ? 1.5 : 3.2], [0, i < 8 ? 1.75 : 3.7]], 4, rgb('#eef6f8'), PL); }
      } else if (n === 'mast') { const [u = 0, w = -EL * 0.1, h = 12, y = H] = v, [x, , z] = at(u, 0, w); lathe(b, x, z, [[0.35, y], [0.05, y + h]], 5, rgb('#c3c7c9'), PL);
      } else if (n === 'arches') { // arcade on the ground floor: number, width, height, depth
        const [k = 5, W = EL * 0.8, hh = 4.5, D = 2.5] = v, st = W / k; for (let i = 0; i < k; i++) { const u = -W / 2 + st * (i + 0.5), a = st * 0.38, y1 = hh - a - 0.5, L = [[-a, 0]]; for (let j = 0; j <= 6; j++) L.push([-a * Math.cos(j * Math.PI / 6), y1 + a * Math.sin(j * Math.PI / 6)]); L.push([a, 0]); for (let j = 1; j < 7; j++) { const [p, q] = [L[j], L[j + 1]]; face(b, [at(u + p[0], p[1], D), at(u + p[0], hh, D), at(u + q[0], hh, D), at(u + q[0], q[1], D)], trim, PL); face(b, [at(u + p[0], p[1], D), at(u + q[0], q[1], D), at(u + q[0], q[1], D - 0.6), at(u + p[0], p[1], D - 0.6)], trim, PL); } box(u - st / 2, u - a, 0, hh, D - 0.6, D, trim, PL, null, 'tb'); box(u + a, u + st / 2, 0, hh, D - 0.6, D, trim, PL, null, 'tb'); } box(-W / 2 - 0.2, W / 2 + 0.2, hh, hh + 0.5, 0, D + 0.25, trim, PL);
      }
    }

    frame();

    // ---------- name, and the signs of shops in the house
    if (letters && d.n?.length) {
      const roof = d.sy === 'roof', k = Math.min(d.sz || (H > 9 ? 1.1 : 0.75), 3), n = d.n.length;
      const y = roof ? high + 0.5 : typeof d.sy === 'number' ? d.sy : signY !== null ? signY : gr && f > 1 ? fh + 0.15 : Math.max(2.6, H - 1 - k * (n * 1.35 + 0.3));
      let out = roof ? 0.3 : d.v ?? (signY !== null ? signV : y + k * (n * 1.35 + 0.3) > H - 0.3 ? 0.62 : 0.06);
      if (typeof d.sy === 'number') { // no block or glass sheet that begins beside the name may swallow it
        const w = Math.min(Math.max(...d.n.map((l) => textWidth(l, d.fo || 0))) * k, d.sw || 40) / 2, u = -(d.u || 0), top = y + k * (n * 1.35 + 0.3), first = out;
        for (const [t, a = 0, q = 0, W = 0, D = 0, y0 = 0, y1 = 0] of d.x || []) if (t === 'mass' && Math.abs(a - u) < W / 2 + w && y0 < top - 0.1 && y1 > y + 0.1) { const f = q + D / 2 + 0.09; if (f > out && f < first + 2.2) out = f; }
      }
      sign(b, letters, E, { ...d, y, sz: k, v: out, sw: d.sw || Math.min(signW ?? EL * 0.86, 40), post: roof ? H : null });
    }
  }
  /** A sign on a wall. E: middle of the wall, way along it, length. o: n lines, fo font, sc ink, sb board (none: letters on the wall), m mark before the name, sz height of capitals, y foot, u along the wall, v before it, sw most width, bw, bh least size of the board */
  function sign(b, letters, E, o) {
    const [ex, ez, tx, tz, EL] = E, ox = tz, oz = -tx, font = o.fo || 0, ink = rgb(o.sc || '#ffffff'), mark = MARKS[o.m], lines = o.n, gap = 1.36, at = (u, y, v) => [ex - tx * u + ox * v, y, ez - tz * u + oz * v]; // u to the right for who reads it
    const wides = lines.map((l) => textWidth(l, font)), most = Math.max(...wides), side = mark ? lines.length * gap + 0.25 : 0, room = o.sw || EL * 0.9, z = Math.min(o.sz || 0.6, room / (most + side + 0.8)), W = Math.max(o.bw || 0, (most + side + 0.8) * z), T = Math.max(o.bh || 0, (lines.length * gap + 0.3) * z), pad = (T - (lines.length * gap + 0.3) * z) / 2, left = -((most + side + 0.8) * z) / 2, mid = o.u || 0, v = o.v ?? 0.06, y0 = o.y;
    const quad = (u0, u1, y, y1, r, c) => { const t = [[r[0] / SHEET.w, 1 - (r[1] + r[3]) / SHEET.h], [(r[0] + r[2]) / SHEET.w, 1 - r[1] / SHEET.h]], k = [[u0, y, 0, 0], [u1, y, 1, 0], [u1, y1, 1, 1], [u0, y1, 0, 1]].map(([u, h, i, j]) => { const p = at(mid + u, h, v + 0.03); return letters.add(p[0], p[1], p[2], ox, 0, oz, c, t[i][0], t[j][1], 255); }); letters.i.push(k[0], k[1], k[2], k[0], k[2], k[3]); };
    if (o.sb) { const c = rgb(o.sb), p = (u, y, q) => at(mid + u, y, q), w = W / 2, d0 = v - (o.post == null ? 0.14 : 0.2); const wu = 1 - 5 / SHEET.w, wv = 5 / SHEET.h, k = [p(-w, y0, v), p(w, y0, v), p(w, y0 + T, v), p(-w, y0 + T, v)].map((e) => letters.add(e[0], e[1], e[2], ox, 0, oz, c, wu, wv, 255)); letters.i.push(k[0], k[1], k[2], k[0], k[2], k[3]); // the white corner of the picture, so the board glows at night with its letters
      for (const q of [[p(w, y0, v), p(w, y0, d0), p(w, y0 + T, d0), p(w, y0 + T, v)], [p(-w, y0, d0), p(-w, y0, v), p(-w, y0 + T, v), p(-w, y0 + T, d0)], [p(-w, y0 + T, v), p(w, y0 + T, v), p(w, y0 + T, d0), p(-w, y0 + T, d0)], [p(-w, y0, d0), p(w, y0, d0), p(w, y0, v), p(-w, y0, v)], ...(o.post == null ? [] : [[p(w, y0, d0), p(-w, y0, d0), p(-w, y0 + T, d0), p(w, y0 + T, d0)]])]) face(b, q, c, PL); }
    if (o.post != null) for (const q of [-0.4, 0, 0.4]) lathe(b, ...(([x, , w]) => [x, w])(at(mid + q * W, 0, v - 0.28)), [[0.07, o.post], [0.07, y0 + T * 0.8]], 4, rgb('#8d9092'));
    if (mark) { const h = side * z * 0.8, u = left + 0.35 * z; quad(u, u + h, y0 + T / 2 - h / 2, y0 + T / 2 + h / 2, [mark[0], mark[1], 42, 42], rgb(o.mc || o.sc || '#ffffff')); }
    lines.forEach((l, i) => { const e = z / SHEET.cap, foot = y0 + pad + 0.15 * z + (lines.length - 1 - i) * gap * z + 0.18 * z; let u = (side * z) / 2 - (wides[i] * z) / 2; for (const c of l) { if (c === ' ') { u += 9 * e; continue; } const s = spot(font, c); quad(u + s[3] * e, u + (s[3] + s[2]) * e, foot - (SHEET.row - SHEET.foot) * e, foot + SHEET.foot * e, [s[0], s[1], s[2], SHEET.row], ink); u += s[4] * e; } });
  }
  return { building: famous, sign };
}
