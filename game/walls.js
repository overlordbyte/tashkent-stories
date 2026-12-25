// What stands out of a wall close to the player: balconies, air conditioners, pipes, cornices, awnings, shop signs. Only numbers, so it runs in the tile worker.
export const SIGNS = 24; // shop signs in the picture that detail.js draws

/** wall(B, S, w): adds everything of one wall w to B, its shop signs to S. */
export function createWalls(rgb) {
  const CEM = rgb('#bdb7ab'), WHITE = rgb('#dfddd7'), GAS = rgb('#c79a22'), GREY = rgb('#8d9193'), DARK = rgb('#4a4f52'), CLOTH = ['#e8e6e0', '#b9434a', '#3f6aa0', '#e3c46b', '#5f8f6a', '#d9d2ea', '#2f3440'].map(rgb), PAR = ['#d8d3c7', '#c9b99b', '#9fb3b8', '#b7c4b0', '#d9d9d6', '#a98f74'].map(rgb), AWN = ['#8c2f2a', '#2f5d4b', '#33507a', '#b98a35'].map(rgb);
  const hash = (a, b, c = 0) => { let h = (a * 374761393 + b * 668265263 + c * 2147483647) | 0; h = Math.imul(h ^ (h >>> 13), 1274126177); return ((h ^ (h >>> 16)) >>> 0) / 4294967296; };

  // box standing on a wall: a..b along it, y0..y1, n0..n1 out of it. uv: facade rectangle for the front [u0, v0, u1, v1, layer]
  function box(B, w, a, b, y0, y1, n0, n1, c, lay = 24, uv = null, skip = '') {
    const P = (t, y, n) => [w.x + w.tx * t + w.nx * n, y, w.z + w.tz * t + w.nz * n];
    const f = (A, Bb, C, D, nx, ny, nz, r) => { const [u0, v0, u1, v1, l] = r || [0, 0, 0, 0, lay], i = [B.add(...A, nx, ny, nz, c, u0, v0, l), B.add(...Bb, nx, ny, nz, c, u1, v0, l), B.add(...C, nx, ny, nz, c, u1, v1, l), B.add(...D, nx, ny, nz, c, u0, v1, l)]; B.i.push(i[0], i[2], i[1], i[0], i[3], i[2]); };
    f(P(a, y0, n1), P(b, y0, n1), P(b, y1, n1), P(a, y1, n1), w.nx, 0, w.nz, uv);
    f(P(b, y0, n1), P(b, y0, n0), P(b, y1, n0), P(b, y1, n1), w.tx, 0, w.tz); f(P(a, y0, n0), P(a, y0, n1), P(a, y1, n1), P(a, y1, n0), -w.tx, 0, -w.tz);
    if (!skip.includes('t')) f(P(a, y1, n1), P(b, y1, n1), P(b, y1, n0), P(a, y1, n0), 0, 1, 0); if (!skip.includes('b')) f(P(a, y0, n0), P(b, y0, n0), P(b, y0, n1), P(a, y0, n1), 0, -1, 0);
  }
  // round aerial on an arm, tilted to the southern sky
  function dish(B, w, a, y, n, r) {
    const P = (t, yy, m) => [w.x + w.tx * t + w.nx * m, yy, w.z + w.tz * t + w.nz * m], nr = [w.nx * 0.8 + w.tx * 0.3, 0.52, w.nz * 0.8 + w.tz * 0.3]; box(B, w, a - 0.02, a + 0.02, y - 0.04, y, 0, n, GREY, 26);
    for (const f of [1, -1]) { const m = P(a, y, n - 0.06), o = B.add(...m, nr[0] * f, nr[1] * f, nr[2] * f, f > 0 ? WHITE : GREY, 0, 0, 25), ids = []; for (let i = 0; i < 9; i++) { const t = i * 0.6981, c = Math.cos(t) * r, s = Math.sin(t) * r; ids.push(B.add(...P(a + c, y + s * 0.85, n + 0.06 - s * 0.45), nr[0] * f, nr[1] * f, nr[2] * f, f > 0 ? WHITE : GREY, 0, 0, 25)); } for (let i = 0; i < 9; i++) { const j = (i + 1) % 9; f > 0 ? B.i.push(o, ids[j], ids[i]) : B.i.push(o, ids[i], ids[j]); } }
  }
  const RECT = { 2: [(3.2 + 0.4) / 12.8, 1 - 2.8 / 12.4, (3.2 + 2.8) / 12.8, 1 - 1.55 / 12.4, 2], 9: [(3.2 + 0.4) / 12.8, 1 - 2.1 / 12.4, (3.2 + 2) / 12.8, 1 - 0.7 / 12.4, 9] };
  function wall(B, S, w) {
    const { H, s, lay, floors, bays, L, ground, from, to } = w, taken = (a, b) => a < to && b > from, fh = H / floors, bw = L / bays, seed = s * 31 + ((w.x * 10) | 0) + ((w.z * 10) | 0) * 7;
    if (H > 6 && lay !== 4 && lay !== 6 && L > 2) box(B, w, -0.3, L + 0.3, H - 0.12, H + 0.16, 0, 0.34, CEM);
    if (lay === 1 && L > 5 && hash(seed, 1) < 0.4) { box(B, w, 0.1, L - 0.1, 2.36, 2.42, 0.1, 0.16, GAS, 26); for (let a = 1; a < L; a += 3) box(B, w, a, a + 0.04, 2.33, 2.4, 0, 0.12, GREY, 26); }
    if (H > 5 && L > 7 && lay !== 4) box(B, w, 0.25, 0.36, 0.2, H, 0.03, 0.14, GREY, 26, null, 'tb');
    if (L < 4.5) return;
    const col = PAR[Math.floor(hash(seed, 2) * PAR.length)];
    if ((lay === 2 || lay === 9) && floors > 1) for (let i = 1; i < bays; i += 2) {
      if (hash(seed, 3, i) < 0.25) continue; const a = i * bw + 0.15, b = (i + 1) * bw - 0.15;
      for (let f = 1; f < floors; f++) {
        const y = f * fh, r = hash(seed, i * 17 + f, 5), c = r < 0.62 ? col : PAR[Math.floor(r * 977) % PAR.length], shut = hash(seed, i, f * 3 + 1) < 0.52;
        const d = f === 1 ? 0.33 : 0; // the first row begins above the shop signs
        box(B, w, a, b, y - 0.08 + d, y + 0.08 + d, 0, 1.08, CEM); box(B, w, a + 0.02, b - 0.02, y + 0.08 + d, y + 1.08, 0, 1.05, c, r > 0.8 ? 26 : 25, null, 'b');
        if (shut) { const [u0, v0, u1, v1, l] = RECT[2]; box(B, w, a + 0.04, b - 0.04, y + 1.08, y + fh - 0.22, 0, 1.02, WHITE, 25, [u0, v0, u1, v1, l], 'b'); }
        else box(B, w, a, b, y + 1.08, y + 1.13, 0, 1.08, GREY, 26);
      }
      if (hash(seed, i, 8) < 0.7) box(B, w, a - 0.05, b + 0.05, H - 0.32, H - 0.2, 0, 1.2, CEM);
    }
    if (lay === 10 && floors > 2) for (let i = 1; i < bays; i += 2) { if (hash(seed, 4, i) < 0.45) continue; for (let f = 1; f < floors; f++) { const y = f * fh + (f === 1 ? 0.35 : 0); box(B, w, i * bw + 0.1, (i + 1) * bw - 0.1, y - 0.1, y + 0.08, 0, 1.3, CEM); box(B, w, i * bw + 0.1, (i + 1) * bw - 0.1, y + 0.98, y + 1.04, 1.22, 1.28, GREY, 26); for (let t = 0; t <= 8; t++) { const a = i * bw + 0.12 + t * (bw - 0.27) / 8; box(B, w, a, a + 0.025, y + 0.08, y + 1, 1.23, 1.26, GREY, 26, null, 'tb'); } } }
    if (lay === 2 || lay === 3 || lay === 9 || lay === 5 || lay === 1) for (let i = 0; i < bays; i++) for (let f = ground === 8 ? 1 : 0; f < floors; f++) if ((i % 2 === 0 || lay === 3) && hash(seed, i * 7 + 3, f + 11) < (lay === 1 ? 0.12 : lay === 5 ? 0.22 : 0.36)) {
      const a = (i + 0.5) * bw + (hash(seed, i, f) < 0.5 ? -1.25 : 0.55), y = f * fh + (lay === 1 ? 1.9 : 0.12); if (a < 0.1 || a + 0.8 > L) continue; box(B, w, a, a + 0.78, y, y + 0.54, 0.1, 0.4, WHITE, 24); box(B, w, a + 0.06, a + 0.5, y + 0.05, y + 0.49, 0.4, 0.405, DARK, 26, null, 'tb'); if (hash(seed, i, f + 5) < 0.5) box(B, w, a + 0.7, a + 0.74, Math.max(0.3, y - fh * 0.8), y, 0.03, 0.07, WHITE, 26, null, 'tb'); }
    const flats = lay === 2 || lay === 3 || lay === 9;
    if (flats) for (let i = 0; i < bays; i++) for (let f = 1; f < floors; f++) {
      const r = hash(seed, i * 13 + 1, f + 41); const a = i * bw, y = f * fh;
      if (r < 0.09) dish(B, w, a + 0.35, y + 1.1, lay !== 3 && i % 2 ? 1.25 : 0.4, 0.38 + r);
      else if (r > 0.86 && lay !== 3 && i % 2 && i + 1 <= bays) { const n = 3 + Math.floor(r * 97) % 3; box(B, w, a + 0.2, a + bw - 0.2, y + 1.3, y + 1.315, 1.4, 1.415, GREY, 26, null, 'tb'); for (let t = 0; t < n; t++) { const x = a + 0.3 + t * (bw - 0.7) / n, h = 0.45 + hash(seed, t, i + f) * 0.45; box(B, w, x, x + 0.4, y + 1.3 - h, y + 1.3, 1.4, 1.41, CLOTH[Math.floor(hash(seed, i + t, f) * CLOTH.length)], 25, null, 'tb'); } } // washing on a line
    }
    if (flats && H > 8) for (let i = 1; i < bays; i += 4) { const a = (i + 0.3) * bw, r = hash(seed, i, 61); box(B, w, a, a + 0.9, H, H + 1.5, -2.6, -1.9, CEM); box(B, w, a - 0.1, a + 1, H + 1.5, H + 1.6, -2.7, -1.8, GREY); // air shafts and aerials on the roof
      if (r < 0.5) { const x = a + 1.6, h = H + 2.4 + r * 3; box(B, w, x, x + 0.05, H, h, -2.3, -2.25, GREY, 26, null, 'b'); for (let t = 0; t < 4; t++) box(B, w, x - 0.45 + t * 0.06, x + 0.5 - t * 0.06, h - 0.15 - t * 0.22, h - 0.12 - t * 0.22, -2.3, -2.27, GREY, 26); } }
    if (lay === 5 && floors > 1) for (let f = 1; f < floors; f++) box(B, w, 0, L, f * fh - 0.1, f * fh + 0.08, 0, 0.12, CEM);
    if (ground === 8) { box(B, w, 0, L, 0, 0.16, 0, 0.9, CEM); const top = fh * 0.76 + (bw * 2 - 0.3) / 6.2 + 0.02; box(B, w, -0.05, L + 0.05, top, top + 0.12, 0, 0.42, CEM); for (let i = 0; i <= bays; i += 2) box(B, w, Math.max(0, i * bw - 0.17), Math.min(L, i * bw + 0.17), 0.1, fh, 0, 0.16, CEM); } // step, ledge and pillars of the shops
    if (ground === 11) for (let i = 1; i < bays; i += 4) if (!taken(i * bw + 0.5, i * bw + 2.7)) box(B, w, i * bw + 0.5, i * bw + 2.7, fh * 0.685, fh * 0.735, 0, 1.3, CEM);
    if (ground === 8) for (let i = 0; i + 1 < bays; i += 2) {
      const r = hash(seed, i, 21); if (r < 0.18) continue; const k = Math.floor(r * 9973) % SIGNS, a = i * bw + 0.15, b = (i + 2) * bw - 0.15, u = (k % 2) / 2, v = 1 - ((k >> 1) + 1) / 12; box(S, w, a, b, fh * 0.76, fh * 0.76 + (b - a) / 6.2, 0.02, 0.24, WHITE, 0, [u + 0.498, v + 0.002, u + 0.002, v + 1 / 12 - 0.002, 0]);
      if (hash(seed, i, 23) < 0.3 && !taken(a, b)) { const c = AWN[k % 4], y = fh * 0.74, P = (t, yy, n) => [w.x + w.tx * t + w.nx * n, yy, w.z + w.tz * t + w.nz * n]; for (const f of [1, -1]) { const id = [P(a, y, 0.05), P(b, y, 0.05), P(b, y - 0.55, 1.5), P(a, y - 0.55, 1.5)].map((p) => B.add(...p, w.nx * 0.35 * f, 0.94 * f, w.nz * 0.35 * f, c, 0, 0, 25)); f > 0 ? B.i.push(id[0], id[3], id[2], id[0], id[2], id[1]) : B.i.push(id[0], id[2], id[3], id[0], id[1], id[2]); } }
    }
  }
  return wall;
}
