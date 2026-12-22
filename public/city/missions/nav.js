// Route guidance over the whole city, independent of which map tiles are loaded.
//   const nav = await loadRoads(base + 'roads.bin');   const r = nav.route({ x, z, heading }, { x, z });
//   r.locate(x, z) -> { s, off, left }   r.at(s) -> { x, z, heading, y }   r.turn(s) -> { dir, dist, name } | null
const wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a));
const KMH = { 2: 19, 3: 38, 4: 48, 5: 58, 6: 68 };

export async function loadRoads(url) { const r = await fetch(url); if (!r.ok) throw new Error('roads ' + r.status); return createNav(await r.arrayBuffer()); }

export function createNav(buf) {
  const n0 = new DataView(buf).getUint32(0, true), H = JSON.parse(new TextDecoder().decode(new Uint8Array(buf, 4, n0))), N = H.nodes, E = H.edges;
  const at = 4 + n0, xy = new Int32Array(buf, at, N * 2), ab = new Int32Array(buf, at + N * 8, E * 2), info = new Int16Array(buf, at + N * 8 + E * 8, E * 3), pts = new Int16Array(buf, at + N * 8 + E * 14, H.points * 2);
  const X = (i) => xy[i * 2] / 10, Z = (i) => xy[i * 2 + 1] / 10, start = new Int32Array(E + 1), len = new Float32Array(E), G = 250, grid = new Map(), first = new Int32Array(N + 1), out = new Int32Array(E * 2);
  const rank = (e) => info[e * 3 + 1] & 7, oneway = (e) => !!(info[e * 3 + 1] & 8), width = (e) => ((info[e * 3 + 1] & 0x3ff0) >> 4) / 10, name = (e) => (info[e * 3] >= 0 ? H.names[info[e * 3]] : '');
  const shape = (e) => { let x = xy[ab[e * 2] * 2], z = xy[ab[e * 2] * 2 + 1]; const P = [[x / 10, z / 10]]; for (let i = start[e]; i < start[e + 1]; i++) { x += pts[i * 2]; z += pts[i * 2 + 1]; P.push([x / 10, z / 10]); } return P; };
  for (let e = 0; e < E; e++) start[e + 1] = start[e] + info[e * 3 + 2];
  for (let e = 0; e < E; e++) { const P = shape(e); for (let i = 1; i < P.length; i++) { len[e] += Math.hypot(P[i][0] - P[i - 1][0], P[i][1] - P[i - 1][1]); const a = P[i - 1], b = P[i]; for (let x = Math.floor(Math.min(a[0], b[0]) / G); x <= Math.floor(Math.max(a[0], b[0]) / G); x++) for (let z = Math.floor(Math.min(a[1], b[1]) / G); z <= Math.floor(Math.max(a[1], b[1]) / G); z++) { const k = x * 4096 + z, g = grid.get(k); if (!g) grid.set(k, [e]); else if (g[g.length - 1] !== e) g.push(e); } } }
  for (let i = 0; i < E * 2; i++) first[ab[i] + 1]++; for (let i = 0; i < N; i++) first[i + 1] += first[i]; { const p = first.slice(); for (let i = 0; i < E * 2; i++) out[p[ab[i]]++] = i; } // half-edge i: edge i >> 1, leaving its end i & 1

  // nearest point on a road: { e, x, z, d, s (from the start of e), heading (start to end) }
  function snap(x, z, { min = 2, heading = null, reach = 3 } = {}) {
    let b = null, best = 1e9; const cx = Math.floor(x / G), cz = Math.floor(z / G), seen = new Set();
    for (let r = 0; r <= reach && !(b && best < (r - 1) * G); r++) for (let i = -r; i <= r; i++) for (let j = -r; j <= r; j++) { if (Math.max(Math.abs(i), Math.abs(j)) !== r) continue;
      for (const e of grid.get((cx + i) * 4096 + cz + j) || []) { if (seen.has(e)) continue; seen.add(e); if (rank(e) < min) continue; const P = shape(e); let s = 0;
        for (let k = 1; k < P.length; k++) { const [ax, az] = P[k - 1], dx = P[k][0] - ax, dz = P[k][1] - az, q = dx * dx + dz * dz || 1, u = Math.min(1, Math.max(0, ((x - ax) * dx + (z - az) * dz) / q)), px = ax + dx * u, pz = az + dz * u, d = Math.hypot(px - x, pz - z), h = Math.atan2(dx, dz), l = Math.sqrt(q);
          let c = d; if (heading !== null) { const a = Math.abs(wrap(h - heading)); c += (oneway(e) ? a : Math.min(a, Math.PI - a)) * 5; } if (c < best) { best = c; b = { e, x: px, z: pz, d, s: s + l * u, heading: h }; } s += l; } } }
    return b;
  }
  function heap() { const a = []; return { get size() { return a.length; }, push(c, v) { let i = a.length; a.push([c, v]); while (i) { const p = (i - 1) >> 1; if (a[p][0] <= a[i][0]) break; [a[p], a[i]] = [a[i], a[p]]; i = p; } }, pop() { const t = a[0], l = a.pop(); if (a.length) { a[0] = l; let i = 0; for (;;) { let m = i * 2 + 1; if (m >= a.length) break; if (m + 1 < a.length && a[m + 1][0] < a[m][0]) m++; if (a[i][0] <= a[m][0]) break; [a[m], a[i]] = [a[i], a[m]]; i = m; } } return t; } }; }
  const dirAt = (e, fwd, end) => { const P = shape(e), n = P.length; const [a, b] = fwd ? (end ? [P[n - 2], P[n - 1]] : [P[0], P[1]]) : end ? [P[1], P[0]] : [P[n - 1], P[n - 2]]; return Math.atan2(b[0] - a[0], b[1] - a[1]); };
  const cost = (e, l) => (l / KMH[rank(e)]) * (info[e * 3 + 1] & 0x4000 ? 12 : 3.6); // a building in the lane: go round if possible

  // from: { x, z, heading? }, to: { x, z }. avoid: optional (half-edge) => extra seconds
  function route(from, to, { min = 2, turnBack = 14 } = {}) {
    const A = snap(from.x, from.z, { heading: from.heading ?? null, min }), B = snap(to.x, to.z, { min }); if (!A || !B) return null;
    const best = new Map(), prev = new Map(), Q = heap(), Tx = B.x, Tz = B.z, h = (n) => (Math.hypot(X(n) - Tx, Z(n) - Tz) / KMH[6]) * 3.6;
    // state = half-edge travelled: e*2 forwards (a to b), e*2+1 backwards
    const endOf = (s) => ab[(s & ~1) + (s & 1 ? 0 : 1)], put = (s, c, p) => { if (c < (best.get(s) ?? 1e9)) { best.set(s, c); prev.set(s, p); Q.push(c + h(endOf(s)), s); } };
    const ahead = (f) => (from.heading === undefined ? 0 : Math.abs(wrap(A.heading + (f ? 0 : Math.PI) - from.heading)) > 1.9 ? turnBack : 0);
    let done = null, doneC = 1e9; const finish = (s, c) => { if (c < doneC) { doneC = c; done = s; } };
    if (A.e === B.e) { if (B.s >= A.s) finish(-1, cost(A.e, B.s - A.s) + ahead(true)); else if (!oneway(A.e)) finish(-2, cost(A.e, A.s - B.s) + ahead(false)); }
    put(A.e * 2, cost(A.e, len[A.e] - A.s) + ahead(true), -1); if (!oneway(A.e)) put(A.e * 2 + 1, cost(A.e, A.s) + ahead(false), -1);
    while (Q.size) { const [f, s] = Q.pop(); if (f >= doneC) break; const c = best.get(s), n = endOf(s); if (f > c + h(n) + 1e-6) continue; const e0 = s >> 1, d0 = dirAt(e0, !(s & 1), true);
      for (let i = first[n]; i < first[n + 1]; i++) { const he = out[i], e = he >> 1, back = he & 1; if (back && oneway(e)) continue; const deg = first[n + 1] - first[n]; if (e === e0 && deg > 1) continue; // half-edge leaving end b runs backwards
        const a = Math.abs(wrap(dirAt(e, !back, false) - d0)), t = c + (a > 2.6 ? 12 : a > 0.6 ? 4 : deg > 2 ? 0.6 : 0);
        if (e === B.e) finish(s * 2 + back + 10, t + cost(e, back ? len[e] - B.s : B.s)); put(e * 2 + back, t + cost(e, len[e]), s); } }
    if (done === null) return null;
    const legs = []; if (done === -1) legs.push([A.e, true, A.s, B.s]); else if (done === -2) legs.push([A.e, false, len[A.e] - A.s, len[A.e] - B.s]); else {
      const back = (done - 10) & 1; let s = (done - 10 - back) / 2; legs.push([B.e, !back, 0, back ? len[B.e] - B.s : B.s]); while (s >= 0) { const f = !(s & 1), e = s >> 1, p = prev.get(s); legs.push([e, f, p < 0 ? (f ? A.s : len[e] - A.s) : 0, len[e]]); s = p; } legs.reverse(); }
    return build(legs, doneC);
  }
  function build(legs, seconds) {
    const P = [], S = [], meta = [], turns = []; let s = 0, prevDir = null, prevName = '';
    legs.forEach(([e, fwd, s0, s1], li) => { const R = fwd ? shape(e) : shape(e).reverse(), part = []; let c = 0; for (let i = 1; i < R.length; i++) { const l = Math.hypot(R[i][0] - R[i - 1][0], R[i][1] - R[i - 1][1]) || 1e-6, a = Math.max(0, (s0 - c) / l), b = Math.min(1, (s1 - c) / l); if (a < 1 && b > 0 && b >= a) { const q = (u) => [R[i - 1][0] + (R[i][0] - R[i - 1][0]) * u, R[i - 1][1] + (R[i][1] - R[i - 1][1]) * u]; if (!part.length) part.push(q(a)); part.push(q(b)); } c += l; }
      if (part.length < 2) return; const d0 = Math.atan2(part[1][0] - part[0][0], part[1][1] - part[0][1]);
      if (prevDir !== null) { const n = fwd ? ab[e * 2] : ab[e * 2 + 1], a = wrap(d0 - prevDir), nm = name(e); if (first[n + 1] - first[n] > 2 && Math.abs(a) > 0.55) turns.push({ s, dir: Math.abs(a) > 2.6 ? 'back' : a > 0 ? 'left' : 'right', name: nm, angle: a, slight: Math.abs(a) < 0.95 }); }
      const m = { rank: rank(e), width: width(e), oneway: oneway(e), name: name(e) || prevName }; part.forEach((p, i) => { if (i === 0 && P.length) return; if (P.length) s += Math.hypot(p[0] - P[P.length - 1][0], p[1] - P[P.length - 1][1]); P.push(p); S.push(s); meta.push(m); });
      prevDir = Math.atan2(part.at(-1)[0] - part.at(-2)[0], part.at(-1)[1] - part.at(-2)[1]); prevName = name(e); });
    if (P.length < 2) { P.push([P[0]?.[0] ?? 0, (P[0]?.[1] ?? 0) + 0.1]); S.push(0.1); meta.push(meta[0] || { rank: 2, width: 5, oneway: false, name: '' }); }
    let last = 0; const idx = (d) => { let a = 1, b = S.length - 1; while (a < b) { const m = (a + b) >> 1; if (S[m] < d) a = m + 1; else b = m; } return a; };
    return { points: P, dist: S, turns, seconds, length: S.at(-1), end: { x: P.at(-1)[0], z: P.at(-1)[1] },
      // where on the route a position is; looks only a little back and further ahead, so crossings do not confuse it
      locate(x, z, s = null) { let b = null, bd = 1e9; const s0 = s ?? last;
        for (let i = Math.max(1, idx(Math.max(0, s0 - 60))); i < P.length && (S[i - 1] < s0 + 420 || !b); i++) { const [ax, az] = P[i - 1], dx = P[i][0] - ax, dz = P[i][1] - az, q = dx * dx + dz * dz || 1, u = Math.min(1, Math.max(0, ((x - ax) * dx + (z - az) * dz) / q)), d = Math.hypot(ax + dx * u - x, az + dz * u - z); if (d < bd - 0.01) { bd = d; b = { i, s: S[i - 1] + (S[i] - S[i - 1]) * u }; } }
        if (s === null) last = b.s; return { s: b.s, off: bd, left: S.at(-1) - b.s }; },
      at(d, side = 0) { d = Math.min(S.at(-1), Math.max(0, d)); const i = idx(d), a = P[i - 1], b = P[i], l = S[i] - S[i - 1] || 1, u = (d - S[i - 1]) / l, tx = (b[0] - a[0]) / l, tz = (b[1] - a[1]) / l; return { x: a[0] + tx * l * u - tz * side, z: a[1] + tz * l * u + tx * side, heading: Math.atan2(tx, tz), ...meta[i] }; },
      turn(d) { const t = turns.find((q) => q.s > d + 4); return t ? { ...t, dist: t.s - d } : null; },
    };
  }
  return { route, snap, nodes: N, edges: E };
}
