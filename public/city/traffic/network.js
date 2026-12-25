// Lanes, junctions and traffic lights, loaded in 6 km blocks from nav/*.json (made by tools/build-nav.py).
// Metres, x east, z south. A lane is a polyline in driving direction; lane 0 is the one nearest the middle of the road.
const clamp = (v, a, b) => (v < a ? a : v > b ? b : v);
// a row of numbers that looks random but is the same for everybody
export const dice = (seed) => () => { seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
export const mix = (a, b) => { let h = Math.imul(a ^ 0x9e3779b9, 0x85ebca6b) ^ Math.imul(b + 0x7f4a7c15, 0xc2b2ae35); h = Math.imul(h ^ (h >>> 13), 0x27d4eb2f); return (h ^ (h >>> 15)) >>> 0; };
const YELLOW = 3, CLEAR = 2, EDGE = 2.4, smooth = (t) => { t = clamp(t, 0, 1); return t * t * (3 - 2 * t); }; // EDGE: beside a row of parked cars the outer lane keeps this far from the edge of the road

export function createNetwork({ base, now }) {
  const edges = new Map(), out = new Map(), blocks = new Map(), lights = new Map(); // out: node -> [[edge, dir]]
  let index = null, SIZE = 6000, version = 0;
  const get = (u) => fetch(base + u).then((r) => { if (!r.ok) throw new Error(u); return r.json(); });
  const ready = get('nav/index.json').then((m) => { index = new Set(m.blocks); SIZE = m.size; });
  let zebras = []; get('nav/zebra.json').then((z) => { zebras = z; version++; }).catch(() => {}); // crossings beside lights (tools/build-zebra.py)

  function add(key, d) {
    const [i, j] = key.split('_').map(Number), X = i * SIZE, Z = j * SIZE, list = [];
    for (const [id, [x, z, g0, g1, two]] of Object.entries(d.c)) if (!lights.has(+id)) lights.set(+id, { id: +id, x, z, g: [g0, g1], two: !!two, shift: (id * 37) % 60 });
    for (const [id, a, b, rank, w, ow, sp, ta, tb, p, x = {}] of d.e) {
      const P = []; for (let k = 0; k < p.length; k += 3) P.push([p[k] / 10 + X, p[k + 1] / 10 + Z, p[k + 2] / 10]);
      let x0 = 1e9, z0 = 1e9, x1 = -1e9, z1 = -1e9, L = 0; P.forEach((q, k) => { x0 = Math.min(x0, q[0]); x1 = Math.max(x1, q[0]); z0 = Math.min(z0, q[1]); z1 = Math.max(z1, q[1]); if (k) L += Math.hypot(q[0] - P[k - 1][0], q[1] - P[k - 1][1]); });
      const e = { id, a, b, rank, w: w / 10, ow: !!ow, speed: sp / 3.6, trim: [ta / 10, tb / 10], P, L, box: [x0, z0, x1, z1], x, lanes: {} };
      edges.set(id, e); list.push(e); link(a, e, 1); if (!e.ow) link(b, e, -1);
    }
    version++; return list;
  }
  const link = (n, e, dir) => { let q = out.get(n); if (!q) out.set(n, (q = [])); q.push([e, dir]); };
  function drop(key) {
    for (const e of blocks.get(key).list || []) { edges.delete(e.id); for (const n of [e.a, e.b]) { const q = out.get(n)?.filter((o) => o[0] !== e); q?.length ? out.set(n, q) : out.delete(n); } }
    blocks.delete(key); version++;
  }
  function update(x, z) {
    if (!index) return; const R = 650, i0 = Math.floor((x - R) / SIZE), i1 = Math.floor((x + R) / SIZE), j0 = Math.floor((z - R) / SIZE), j1 = Math.floor((z + R) / SIZE);
    for (let i = i0; i <= i1; i++) for (let j = j0; j <= j1; j++) { const k = i + '_' + j; if (!index.has(k) || blocks.has(k)) continue; const b = { list: null }; blocks.set(k, b); get(`nav/${k}.json`).then((d) => { if (blocks.get(k) === b) b.list = add(k, d); }).catch(() => blocks.delete(k)); }
    for (const k of [...blocks.keys()]) { const [i, j] = k.split('_').map(Number); if (blocks.get(k).list && (x < i * SIZE - 1500 || x > (i + 1) * SIZE + 1500 || z < j * SIZE - 1500 || z > (j + 1) * SIZE + 1500)) drop(k); }
  }

  // ---------- lanes: the same number and width as the markings drawn by the map
  // span: the part of the road one direction uses, as {n lanes, w width of one, r right edge from the middle line}
  const span = (e) => { if (e.span) return e.span; const n = Math.max(1, Math.round(e.w / 3.4)); if (e.ow) { const W = e.w / 2 + (e.x.l !== undefined ? e.x.l / 10 : e.w / 2), k = Math.max(1, Math.round(W / 3.4)); return (e.span = { n: k, w: W / k, r: e.w / 2, W }); } if (e.rank < 4) return (e.span = { n: 1, w: e.w / 2, r: e.w / 2, W: e.w / 2 }); const m = Math.max(2, n), k = Math.floor(m / 2); return (e.span = { n: k, w: e.w / m, r: e.w / 2, W: e.w / 2, two: true }); };
  const laneCount = (e) => span(e).n, laneOffset = (e, i) => { const q = span(e); return e.ow ? q.r - q.W + q.w * (i + 0.5) : q.w * (i + 0.5); };
  // which sides of which streets have parked cars: 'full', 'some' or null. Streets of rank 2 to 5 with room to drive past
  function parking(e, dir) {
    if (e.park) return e.park[dir]; const q = span(e), roll = dice(mix(e.id, 11)), a = [roll(), roll(), roll()], p = (e.park = { 1: null, [-1]: null }); if (e.rank < 2 || e.rank > 5 || e.L - e.trim[0] - e.trim[1] < 62 || e.x.m || e.P.some((o) => Math.abs(o[2]) > 0.1)) return null;
    const [full, some] = e.rank === 2 ? [0.3, 0.6] : e.rank === 5 ? [0.35, 0.55] : [0.6, 0.85], kind = (r) => (r < full ? 'full' : r < some ? 'some' : null), out = row(q); if (!out) return null;
    if (e.ow) p[1] = kind(a[0]); else { const d = a[2] < 0.5 ? 1 : -1; p[d] = kind(a[0]); if (q.n > 1 && p[d]) p[-d] = a[1] < 0.4 ? 'some' : null; } return p[dir];
  }
  // where the lanes go beside parked cars, measured from the edge of the road; null: not enough room
  function row(q) { const y = []; for (let i = q.n - 1, last = 0; i >= 0; i--) { const own = q.w * (q.n - 1 - i + 0.5); last = y[i] = y.length ? Math.max(own, last + 2.45) : Math.max(own, EDGE); } if (q.two || q.W === q.r) return (q.n > 1 ? q.r - y[0] >= 1.15 : q.r - y[0] + q.w / 2 >= 2.35 && q.r - y[0] > 0.6) ? y : null; return q.W - y[0] >= 1 ? y : null; }
  function line(P) { // [x, z, h] points -> measured line with direction and curve speed at every point
    const n = P.length, s = new Float32Array(n), cap = new Float32Array(n).fill(99); for (let i = 1; i < n; i++) s[i] = s[i - 1] + Math.max(1e-3, Math.hypot(P[i][0] - P[i - 1][0], P[i][1] - P[i - 1][1]));
    for (let i = 1; i < n - 1; i++) { const a = Math.atan2(P[i][0] - P[i - 1][0], P[i][1] - P[i - 1][1]), b = Math.atan2(P[i + 1][0] - P[i][0], P[i + 1][1] - P[i][1]), d = Math.abs(Math.atan2(Math.sin(b - a), Math.cos(b - a))); if (d > 0.03) cap[i] = Math.sqrt((2.4 * clamp((s[i + 1] - s[i - 1]) / 2, 1, 14)) / d); }
    return { P, s, cap, L: s[n - 1] };
  }
  function cut(P, a, b) { const o = []; let s = 0; for (let i = 1; i < P.length; i++) { const p = P[i - 1], q = P[i], L = Math.hypot(q[0] - p[0], q[1] - p[1]), e = s + L; if (e > a && s < b && L > 0) { const f = (d) => { const t = (d - s) / L; return [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t, p[2] + (q[2] - p[2]) * t]; }; if (!o.length) o.push(f(Math.max(a, s))); o.push(f(Math.min(b, e))); } s = e; } return o; }
  function dense(P) { const o = [P[0]]; for (let i = 1; i < P.length; i++) { const a = P[i - 1], b = P[i], n = Math.ceil(Math.hypot(b[0] - a[0], b[1] - a[1]) / 4); for (let k = 1; k <= n; k++) o.push([0, 1, 2].map((j) => a[j] + ((b[j] - a[j]) * k) / n)); } return o; }
  function lane(e, dir, i) {
    const n = laneCount(e); i = clamp(i, 0, n - 1); const key = dir * (i + 1); if (e.lanes[key]) return e.lanes[key];
    const P = dir > 0 ? e.P : [...e.P].reverse(), [t0, t1] = dir > 0 ? e.trim : [e.trim[1], e.trim[0]], shy = parking(e, dir) ? Math.max(0, row(span(e))[i] - (span(e).r - laneOffset(e, i))) : 0, C = shy ? dense(cut(P, t0, Math.max(t0 + 0.5, e.L - t1))) : cut(P, t0, Math.max(t0 + 0.5, e.L - t1)), Q = [], all = e.L - t0 - t1; let run = 0;
    for (let k = 0; k < C.length; k++) { // shift to the right of the driving direction
      if (k) run += Math.hypot(C[k][0] - C[k - 1][0], C[k][1] - C[k - 1][1]); const off = laneOffset(e, i) - (shy && shy * smooth((Math.min(run, all - run) - 6) / 14));
      const a = C[Math.max(0, k - 1)], p = C[k], b = C[Math.min(C.length - 1, k + 1)]; let ax = p[0] - a[0], az = p[1] - a[1], bx = b[0] - p[0], bz = b[1] - p[1]; const la = Math.hypot(ax, az), lb = Math.hypot(bx, bz); if (!la) { ax = bx / lb; az = bz / lb; } else { ax /= la; az /= la; } if (!lb) { bx = ax; bz = az; } else if (la) { bx /= lb; bz /= lb; } else { bx = ax; bz = az; }
      let tx = ax + bx, tz = az + bz; const lt = Math.hypot(tx, tz) || 1; tx /= lt; tz /= lt; const m = 1 / Math.max(0.6, tx * ax + tz * az); Q.push([p[0] - tz * m * off, p[1] + tx * m * off, p[2]]);
    }
    const l = Object.assign(line(Q), { lane: true, e, dir, i, n, from: dir > 0 ? e.a : e.b, to: dir > 0 ? e.b : e.a, lights: [], bus: [] }), k = l.L / Math.max(0.5, e.L - t0 - t1), x = e.x, end = x[dir > 0 ? 's1' : 's0'];
    if (end) l.lights.push({ c: lights.get(end[0]), g: end[1], s: Math.max(0, (e.L - end[2] / 10 - t0) * k), end: true });
    for (const [c, s] of x.m || []) l.lights.push({ c: lights.get(c), g: 0, s: ((dir > 0 ? s / 10 : e.L - s / 10) - t0) * k - 4 });
    l.lights.sort((a, b) => a.s - b.s); if (i === n - 1) for (const [back, s] of x.b || []) if (!!back === dir < 0) l.bus.push((s / 10 - t0) * k); return (e.lanes[key] = l);
  }
  const dirAt = (l, end) => { const n = l.P.length, a = end ? l.P[n - 2] : l.P[0], b = end ? l.P[n - 1] : l.P[1], d = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1; return [(b[0] - a[0]) / d, (b[1] - a[1]) / d]; };
  function turn(a, b) { // curve from the end of one lane to the start of the next
    const p = a.P[a.P.length - 1], q = b.P[0], d = dirAt(a, true), f = dirAt(b, false), D = Math.hypot(q[0] - p[0], q[1] - p[1]), ang = Math.atan2(d[0] * f[1] - d[1] * f[0], d[0] * f[0] + d[1] * f[1]), k = Math.abs(ang) > 2.6 ? Math.max(6, D) : D * (0.34 + 0.09 * Math.abs(ang)), n = Math.max(1, Math.ceil((D * 1.2) / 1.3)), P = [];
    for (let i = 0; i <= n; i++) { const t = i / n, u = 1 - t, c0 = u * u * u, c1 = 3 * u * u * t, c2 = 3 * u * t * t, c3 = t * t * t; P.push([c0 * p[0] + c1 * (p[0] + d[0] * k) + c2 * (q[0] - f[0] * k) + c3 * q[0], c0 * p[1] + c1 * (p[1] + d[1] * k) + c2 * (q[1] - f[1] * k) + c3 * q[1], p[2] + (q[2] - p[2]) * t]); }
    return Object.assign(line(P), { turn: true, ang, from: a, next: b, node: a.to, junction: (out.get(a.to)?.length || 0) + 0 > 2 || (a.e.x[a.dir > 0 ? 's1' : 's0'] !== undefined) }); // ang > 0: to the right
  }
  function options(l) { // where a lane can go: [lane list end, dir, angle]
    const o = [], d = dirAt(l, true), bans = l.e.x.x || []; for (const [e, dir] of out.get(l.to) || []) { if (e === l.e) continue; if (bans.some((b) => b[0] === l.dir && b[1] === e.id && b[2] === dir)) continue; const f = dirAt(lane(e, dir, 0), false); o.push([e, dir, Math.atan2(d[0] * f[1] - d[1] * f[0], d[0] * f[0] + d[1] * f[1])]); } return o;
  }

  // ---------- lights
  function turnOf(c, g) { // where the light is in its round: seconds since its green began, and how long the round takes
    const [a, b] = c.g, T = a + b + 2 * (YELLOW + CLEAR); let t = (now() + c.shift) % T; if (g === 1) t = (t - a - YELLOW - CLEAR + T) % T; return [t, T, c.g[g]];
  }
  const phase = (c, g) => { const [t, , G] = turnOf(c, g); return t < G ? 'g' : t < G + YELLOW ? 'y' : 'r'; }; // 'g', 'y' or 'r'
  const left = (c, g) => { const [t, T, G] = turnOf(c, g); return (t < G ? G : t < G + YELLOW ? G + YELLOW : T) - t; }; // seconds until it changes
  return {
    ready, update, parking, EDGE, lane, laneCount, laneOffset, span, turn, options, phase, left, now, edges, dirAt,
    get version() { return version; }, get zebras() { return zebras; }, lights,
    ways: (n) => new Set((out.get(n) || []).map((o) => o[0])).size,
    // roads whose box touches a square around a point
    around(x, z, r) { const o = []; for (const e of edges.values()) if (e.box[0] < x + r && e.box[2] > x - r && e.box[1] < z + r && e.box[3] > z - r) o.push(e); return o; },
  };
}
export function at(l, s, o = [0, 0, 0, 0, 0]) { // point and direction at a distance along a line
  const S = l.s, n = S.length; let a = 0, b = n - 1; while (b - a > 1) { const m = (a + b) >> 1; if (S[m] <= s) a = m; else b = m; }
  const p = l.P[a], q = l.P[b], d = S[b] - S[a] || 1, t = (s - S[a]) / d; o[0] = p[0] + (q[0] - p[0]) * t; o[1] = p[1] + (q[1] - p[1]) * t; o[2] = p[2] + (q[2] - p[2]) * clamp(t, 0, 1); o[3] = (q[0] - p[0]) / d; o[4] = (q[1] - p[1]) / d; return o;
}
export function project(l, x, z) { // nearest place on a line: distance along it, and how far to the right
  let best = 1e9, s = 0, side = 0; for (let i = 1; i < l.P.length; i++) { const p = l.P[i - 1], q = l.P[i], dx = q[0] - p[0], dz = q[1] - p[1], L = Math.hypot(dx, dz) || 1, u = clamp(((x - p[0]) * dx + (z - p[1]) * dz) / L / L, 0, 1), ex = x - p[0] - dx * u, ez = z - p[1] - dz * u, d = Math.hypot(ex, ez); if (d < best) { best = d; s = l.s[i - 1] + u * L; side = (dx * ez - dz * ex) / L; } } return { s, side, d: best };
}
