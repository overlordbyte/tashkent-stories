// Names on the two maps. data = names.json from pipeline/names.py: streets [name, rank, [[x, z, ...], ...]] in metres, most important first; places [name, kind, x, z].
const FONT = '"Golos Text", sans-serif', FROM = [9, 0.42, 0.3, 0.17, 0.085, 0.05, 0.05]; // smallest scale (pixels per metre) at which a street of rank 0..6 gets its name
const KIND = { m: ['#1b5fb4', 'M', 0.03, 0.05], r: ['#7a3e1d', 'V', 0.05, 0.08], s: ['#8a5a00', 'S', 0.07, 0.1], b: ['#b4481b', 'B', 0.07, 0.1], j: ['#1f7a5c', '☪', 0.11, 0.15], p: ['#3f7d2c', '♣', 0.09, 0.12], u: ['#5b4a9c', 'U', 0.13, 0.17], k: ['#5b4a9c', 'K', 0.13, 0.17], h: ['#c02a3a', '+', 0.13, 0.17] }; // colour, letter, scale for the dot, scale for the name

export function createMapNames(data, own = []) { // own: [name, x, z] that the game draws itself
  const streets = data.streets.map(([name, rank, lines]) => ({ name, rank, lines: lines.map((p) => { let a = 1e9, b = 1e9, c = -1e9, d = -1e9; const at = [0]; for (let i = 0; i < p.length; i += 2) { a = Math.min(a, p[i]); c = Math.max(c, p[i]); b = Math.min(b, p[i + 1]); d = Math.max(d, p[i + 1]); if (i) at.push(at[i / 2 - 1] + Math.hypot(p[i] - p[i - 2], p[i + 1] - p[i - 1])); } return { p, at, box: [a, b, c, d], len: at[at.length - 1] }; }) }));
  const word = (n) => n.toLowerCase().replace(/[^a-z]/g, '').slice(0, 5), places = data.places.filter(([n, k, x, z]) => k === 'm' || !own.some((o) => Math.hypot(o[1] - x, o[2] - z) < 500 && word(o[0]) === word(n)));
  const on = ({ p, at }, a) => { let i = 1; while (i < at.length - 1 && at[i] < a) i++; const u = (a - at[i - 1]) / (at[i] - at[i - 1] || 1), k = i * 2; return [p[k - 2] + (p[k] - p[k - 2]) * u, p[k - 1] + (p[k + 1] - p[k - 1]) * u]; };
  const wide = new Map(), width = (g, font, t) => { const k = font + t; let w = wide.get(k); if (w === undefined) { g.font = font; wide.set(k, (w = g.measureText(t).width)); } return w; };
  document.fonts?.ready.then(() => wide.clear());

  // circles along each text, kept in 32 px squares, so that names never run over each other
  const taken = new Map(), key = (x, y) => Math.floor(x / 32) * 4096 + Math.floor(y / 32);
  const clash = (x, y, r) => { for (let i = -1; i < 2; i++) for (let j = -1; j < 2; j++) for (const c of taken.get(key(x + i * 32, y + j * 32)) || []) if (Math.hypot(c[0] - x, c[1] - y) < c[2] + r) return true; return false; };
  const book = (x, y, a, w, r, force = false) => { const n = Math.max(1, Math.ceil(w / r / 1.4)), c = []; for (let i = 0; i <= n; i++) { const o = (i / n - 0.5) * w; c.push([x + Math.cos(a) * o, y + Math.sin(a) * o, r]); } if (!force && c.some((q) => clash(...q))) return false; for (const q of c) { const k = key(q[0], q[1]); taken.has(k) ? taken.get(k).push(q) : taken.set(k, [q]); } return true; };
  const write = (g, t, x, y, a, font, color, halo) => { g.save(); g.translate(x, y); g.rotate(a); g.font = font; g.textAlign = 'center'; g.textBaseline = 'middle'; g.lineJoin = 'round'; g.lineWidth = halo; g.strokeStyle = 'rgba(8,11,16,.88)'; g.strokeText(t, 0, 0); g.fillStyle = color; g.fillText(t, 0, 0); g.restore(); };
  const upright = (a) => a - Math.PI * Math.round(a / Math.PI); // -90 to 90 degrees, whatever comes in

  return {
    start: () => taken.clear(), book: (t, x, y, font, g) => book(x, y, 0, width(g, font, t), 9, true),
    small(g, X, Y, s, W, H) { // side streets, only when zoomed in
      if (s < 0.11) return; const see = (b) => X(b[2]) > 0 && X(b[0]) < W && Y(b[3]) > 0 && Y(b[1]) < H; g.lineJoin = g.lineCap = 'round';
      for (const [w, c] of [[2, '#101317'], [0, '#5f666e']]) { g.strokeStyle = c; for (const r of [1, 2, 3]) { g.lineWidth = Math.max(0.7 + r * 0.3, s * (3 + r * 2.4)) + w; g.beginPath(); for (const q of streets) if (q.rank === r) for (const l of q.lines) if (see(l.box)) for (let i = 0; i < l.p.length; i += 2) g[i ? 'lineTo' : 'moveTo'](X(l.p[i]), Y(l.p[i + 1])); g.stroke(); } }
    },
    big(g, X, Y, s, W, H) {
      const spots = []; for (const [n, k, x, z] of places) { const [c, ch, dot, name] = KIND[k], a = X(x), b = Y(z); if (s < dot || a < -20 || b < -20 || a > W + 20 || b > H + 20 || !book(a, b, 0, 0, 7)) continue; spots.push([n, a, b, c, s >= name]); g.fillStyle = c; g.strokeStyle = '#fff'; g.lineWidth = 1.5; g.beginPath(); g.arc(a, b, 7, 0, 7); g.fill(); g.stroke(); g.fillStyle = '#fff'; g.font = `700 9px ${FONT}`; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillText(ch, a, b + 0.5); g.textBaseline = 'alphabetic'; }
      for (const [n, a, b, c, named] of spots) if (named) { const font = `600 12px ${FONT}`, w = width(g, font, n); for (const [x, y] of [[a, b + 17], [a, b - 17], [a + w / 2 + 12, b], [a - w / 2 - 12, b]]) if (book(x, y, 0, w, 6.5)) { write(g, n, x, y, 0, font, '#cfd5dc', 3.5); break; } }
      for (const q of streets) { if (s < FROM[q.rank]) continue;
        const px = q.rank > 4 ? 13 : q.rank > 2 ? 12 : 11, font = `${q.rank > 4 ? 600 : 500} ${px}px ${FONT}`, gap = 420 / s, put = [];
        for (const l of q.lines) { if (X(l.box[2]) < 0 || X(l.box[0]) > W || Y(l.box[3]) < 0 || Y(l.box[1]) > H) continue; const w = width(g, font, q.name), need = (w + 8) / s; if (l.len < need) continue;
          for (let a = need / 2; a <= l.len - need / 2; a += Math.max(40 / s, need / 4)) { const m = on(l, a), x = X(m[0]), y = Y(m[1]); if (x < 0 || y < 0 || x > W || y > H || put.some((o) => Math.hypot(o[0] - m[0], o[1] - m[1]) < gap)) continue;
            const e = on(l, a - need / 2), f = on(l, a + need / 2), mx = (e[0] + f[0]) / 2, mz = (e[1] + f[1]) / 2; if (Math.hypot(mx - m[0], mz - m[1]) * s > 5 || Math.hypot(e[0] - f[0], e[1] - f[1]) < need * 0.96) continue;
            const t = upright(Math.atan2(f[1] - e[1], f[0] - e[0])); if (book(x, y, t, w, px * 0.62)) { write(g, q.name, x, y, t, font, '#eef0f3', 3.5); put.push(m); } } } }
    },

    // small map: p = player, turn = rotation of the map, k = pixels per metre; [W, H] canvas, [cx, cy] the player on it
    mini(g, p, turn, k, W, H, cx, cy, street, small = false) {
      const now = performance.now(), c = Math.cos(turn), n = Math.sin(turn), at = (x, z) => [cx + ((x - p.x) * c - (z - p.z) * n) * k, cy + ((x - p.x) * n + (z - p.z) * c) * k], font = `600 ${small ? 27 : 19}px ${FONT}`, most = small ? 3 : 5;
      if (now > this.next) { // choose again twice a second; what is already shown goes first, so names do not jump about
        this.next = now + 500; taken.clear(); book(cx, cy, 0, 0, 22, true); const R = 160 / k, old = this.shown, list = []; this.shown = [];
        const fit = (o) => { const [x, y] = at(o.x, o.z), a = upright(o.a + turn), w = o.w; if (Math.abs(Math.cos(a)) * w / 2 > Math.min(x, W - x) - 4 || Math.abs(Math.sin(a)) * w / 2 > Math.min(y, H - y) - 12 || y < 14 || y > H - 14 || x < 14 || x > W - 14) return false; return book(x, y, a, w, 13); };
        for (const o of old) if (this.shown.length < most && fit(o)) this.shown.push(o);
        for (const q of streets) if (q.rank > 2 || q.name === street) for (const l of q.lines) { if (l.box[2] < p.x - R || l.box[0] > p.x + R || l.box[3] < p.z - R || l.box[1] > p.z + R) continue; const short = q.name.replace(/( nom\.)?( shoh)? koʻchasi$/, ''), w = width(g, font, short), need = w / k; if (l.len < need * 0.6) continue; // the small map has no room for the word street
          for (let a = Math.min(60, l.len / 2); a < l.len; a += 90) { const m = on(l, a); if (Math.abs(m[0] - p.x) > R || Math.abs(m[1] - p.z) > R) continue; const e = on(l, Math.max(0, a - need / 2)), f = on(l, Math.min(l.len, a + need / 2)); if (Math.hypot(e[0] + f[0] - 2 * m[0], e[1] + f[1] - 2 * m[1]) * k > 16) continue; list.push({ name: short, x: m[0], z: m[1], a: Math.atan2(f[1] - e[1], f[0] - e[0]), w, v: (q.name === street ? 10 : q.rank) - Math.hypot(m[0] - p.x, m[1] - p.z) * k / 150 }); } }
        list.sort((a, b) => b.v - a.v); for (const o of list) { if (this.shown.length >= most) break; if (!this.shown.some((q) => q.name === o.name) && fit(o)) this.shown.push(o); }
      }
      for (const [, kind, x, z] of places) if (kind === 'm') { const [a, b] = at(x, z); if (a < 0 || b < 0 || a > W || b > H) continue; g.fillStyle = '#1b5fb4'; g.strokeStyle = '#fff'; g.lineWidth = 2; g.beginPath(); g.arc(a, b, 11, 0, 7); g.fill(); g.stroke(); g.fillStyle = '#fff'; g.font = `700 14px ${FONT}`; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillText('M', a, b + 1); }
      for (const o of this.shown) { const [x, y] = at(o.x, o.z); let a = upright(o.a + turn); if (o.t !== undefined && Math.cos(a - o.t) < 0 && Math.abs(Math.cos(a)) < 0.2) a += Math.PI; o.t = a; write(g, o.name, x, y, a, font, '#f4f5f7', 5); } // a street that is nearly upright keeps its side
    }, next: 0, shown: [],
  };
}
