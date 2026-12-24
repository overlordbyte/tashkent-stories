// Lines, timetable and walkable places of the metro. No drawing here.
// Every train follows from the clock alone, so all players see the same trains without any message between them.
const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), ss = (a, b, v) => { const t = clamp((v - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };
export const RAIL = 1.1, NEAR = 6.1, FAR = 2.15, CAR = 19.4, CARS = 4, HALF = 1.35, PLAT = 4.6, ENDZ = 46, BACKZ = -50, BOX = 54; // rail below platform; track middle at a station and between stations; car length; platform half width and ends
export const STAIR = 1.5, LIFT = 10.4, HALL = 14, DOORS = [-6.9, -2.3, 2.3, 6.9], DOOR = 0.68, STW = 3.6; // half width of the street stairs, their length; doors of a car; half width of the stairs to the platform
const VMAX = 28, ACC = 1.15, DWELL = 16, HEADWAY = 88, TURN = 20;

export function createLines(net) {
  const lines = net.lines.map((l, li) => {
    const n = l.p.length / 2, len = (n - 1) * l.ds, st = net.stations.filter((s) => s.line === li), at = st.map((s) => s.s);
    const P = (i, k) => l.p[clamp(i, 0, n - 1) * 2 + k] + (i < 0 ? (l.p[k] - l.p[2 + k]) * -i : i >= n ? (l.p[(n - 1) * 2 + k] - l.p[(n - 2) * 2 + k]) * (i - n + 1) : 0);
    /** middle of the line: { x, z, y (rails), tx, tz } */
    function mid(s, out = {}) {
      const f = clamp(s / l.ds, 0, n - 1.0001), i = Math.floor(f), u = f - i, u2 = u * u, u3 = u2 * u, r = [0, 0], d = [0, 0];
      for (let k = 0; k < 2; k++) { const a = P(i - 1, k), b = P(i, k), c = P(i + 1, k), e = P(i + 2, k), m0 = (c - a) / 2, m1 = (e - b) / 2; r[k] = (2 * u3 - 3 * u2 + 1) * b + (u3 - 2 * u2 + u) * m0 + (3 * u2 - 2 * u3) * c + (u3 - u2) * m1; d[k] = (6 * u2 - 6 * u) * (b - c) + (3 * u2 - 4 * u + 1) * m0 + (3 * u2 - 2 * u) * m1; }
      const q = Math.hypot(d[0], d[1]) || 1; out.x = r[0]; out.z = r[1]; out.tx = d[0] / q; out.tz = d[1] / q; out.y = l.y[i] + (l.y[Math.min(n - 1, i + 1)] - l.y[i]) * u; return out;
    }
    const gapTo = (s) => { let b = 1e9; for (const a of at) b = Math.min(b, Math.abs(a - s)); return b; };
    const wide = (s) => NEAR + (FAR - NEAR) * ss(64, 170, gapTo(s));
    // one round of a train: every stop there and back; it leaves the last station from the same side where it came in
    const ev = []; let t = 0; const N = at.length, run = (a, b, dir, i) => { const d = Math.abs(at[b] - at[a]), T = d > VMAX * VMAX / ACC ? d / VMAX + VMAX / ACC : 2 * Math.sqrt(d / ACC); ev.push({ t0: t, t1: t + T, dir, a, b, T, d }); t += T; }, stop = (i, dir, last) => { const T = last ? TURN : DWELL; ev.push({ t0: t, t1: t + T, dir, st: i, last }); t += T; };
    for (let i = 0; i < N - 1; i++) { stop(i, 1, i === 0); run(i, i + 1, 1); } for (let i = N - 1; i > 0; i--) { stop(i, -1, i === N - 1); run(i, i - 1, -1); }
    const round = t, count = Math.round(round / HEADWAY), step = round / count;
    const travelled = (e, x) => { const { T, d } = e, v = Math.min(VMAX, ACC * T / 2), ta = v / ACC; return x < ta ? [ACC * x * x / 2, ACC * x, ACC] : x > T - ta ? [d - ACC * (T - x) ** 2 / 2, ACC * (T - x), -ACC] : [v * ta / 2 + v * (x - ta), v, 0]; };
    /** train i at `now` seconds: { s middle of the train, dir, v along dir, st or -1, open 0..1 doors, left seconds until it leaves or arrives, next } */
    function train(i, now, out = {}) {
      const w = (((now + i * step) % round) + round) % round; let lo = 0, hi = ev.length - 1; while (lo < hi) { const m = (lo + hi + 1) >> 1; if (ev[m].t0 <= w) lo = m; else hi = m - 1; } const e = ev[lo], x = w - e.t0; out.i = i; out.dir = e.dir; out.left = e.t1 - w; out.e = e;
      if (e.T === undefined) { out.s = at[e.st]; out.v = out.acc = 0; out.st = e.st; const T = e.t1 - e.t0; out.open = Math.min(ss(1, 2.6, x), 1 - ss(T - 3.4, T - 2, x)); out.next = e.dir > 0 ? e.st + 1 : e.st - 1; out.side = e.last ? -e.dir : e.dir; out.chime = x > T - 6; }
      else { const [d, v, a] = travelled(e, x); out.s = at[e.a] + e.dir * d; out.v = v; out.acc = a; out.st = -1; out.open = 0; out.next = e.b; out.side = e.dir; out.chime = false; }
      return out;
    }
    /** right-hand running, except where a train leaves the end of the line and changes to the other track */
    function shift(tr, s) { const o = wide(s), first = tr.dir > 0 ? 0 : N - 1, e = tr.e, turned = (e.last && e.st === first) || e.a === first; if (!turned) return tr.dir * o; const d = Math.abs(s - at[first]) * ((s - at[first]) * tr.dir > 0 ? 1 : 0); return tr.dir * o * (2 * ss(80, 250, d) - 1); }
    /** a point on the track of a train, at `s` along the line */
    function on(tr, s, out = {}) { mid(s, out); const o = shift(tr, s); out.x -= out.tz * o; out.z += out.tx * o; return out; }
    // seconds until the next train stands at station i going dir (0 while it is there)
    function wait(i, dir, now) { let b = 1e9, dest = 0; for (const e of ev) if (e.st === i && e.dir === dir) { for (let k = 0; k < count; k++) { const w = (((now + k * step) % round) + round) % round, d = ((e.t0 - w) % round + round) % round, inside = w >= e.t0 && w < e.t1 - 3; b = Math.min(b, inside ? 0 : d); } } return b; }
    return { ...l, li, n, len, st, at, mid, wide, gapTo, train, on, wait, count, round, ev };
  });
  net.stations.forEach((s, i) => { s.i = i; s.l = lines[s.line]; s.k = s.l.st.indexOf(s); s.change = net.change.find((c) => c.includes(i))?.find((q) => q !== i) ?? -1; });
  return lines;
}

// ---------- a station as a set of floors. Its own frame: z along the platform, the stairs always at +z; x to the left of +z.
export function layout(s) {
  const m = s.l.mid(s.s), e = s.e, h = Math.atan2(m.tx * e, m.tz * e), S = Math.sin(h), C = Math.cos(h), up = s.y > 0, yh = up ? 5.2 : -5.2, run = Math.abs(yh - s.y) / 0.5, z0 = ENDZ + run, zm = z0 + HALL / 2;
  const f = [], add = (o) => (f.push(o), o); // floors: x0 x1 z0 z1, y0 -> y1 along `ax`, h room above; e: how far the floor goes on into the next one, per side [x0, x1, z0, z1]
  add({ id: 'platform', x0: -PLAT, x1: PLAT, z0: BACKZ, z1: ENDZ, y0: s.y, y1: s.y, h: up ? 4.6 : 5.0, e: [0, 0, 0, 0] });
  add({ id: 'stairs', x0: -STW, x1: STW, z0: ENDZ, z1: z0, y0: s.y, y1: yh, ax: 'z', h: 3.1, e: [0, 0, 1, 1] });
  add({ id: 'hall', x0: -7, x1: 7, z0, z1: z0 + HALL, y0: yh, y1: yh, h: up ? 2.9 : 3.2, e: [0, 0, 0, 0] });
  const exits = s.ex.map(([side, D, di]) => {
    const k = -side * e, X = k * D, d = di * e; // k: which side in this frame, d: which way the stairs go
    add({ id: 'corridor', x0: Math.min(k * 7, X + k * 1.9), x1: Math.max(k * 7, X + k * 1.9), z0: zm - 2, z1: zm + 2, y0: yh, y1: yh, h: 2.75, e: k > 0 ? [1, 0, 0, 0] : [0, 1, 0, 0] });
    let q; if (d) { const a = zm + d * 1.9, b = a + d * LIFT; q = { x0: X - STAIR, x1: X + STAIR, z0: Math.min(a, b), z1: Math.max(a, b), y0: d > 0 ? yh : 0, y1: d > 0 ? 0 : yh, ax: 'z', e: d > 0 ? [0, 0, 1, 2] : [0, 0, 2, 1] }; }
    else { const a = X + k * 1.9, b = a + k * LIFT; q = { x0: Math.min(a, b), x1: Math.max(a, b), z0: zm - STAIR, z1: zm + STAIR, y0: k > 0 ? yh : 0, y1: k > 0 ? 0 : yh, ax: 'x', e: k > 0 ? [1, 2, 0, 0] : [2, 1, 0, 0] }; }
    q.id = 'exit'; q.h = 2.9; q.out = d ? [0, d] : [k, 0]; q.k = k; q.d = d; return add(q);
  });
  const L = { s, up, h, S, C, x: m.x, z: m.z, y: s.y, yh, z0, zm, floors: f, exits, blocks: [], posts: [], gate: z0 + 3.4, run };
  L.toWorld = (x, z) => [L.x + x * C + z * S, L.z - x * S + z * C]; L.toLocal = (x, z) => { const a = x - L.x, b = z - L.z; return [a * C - b * S, a * S + b * C]; };
  // the row of ticket gates: posts with openings of 0.9 m
  for (const x of [-6.1, -3.65, -2.2, -0.75, 0.7, 2.15, 3.6, 6.1]) L.blocks.push({ x0: x - (Math.abs(x) > 5 ? 0.9 : 0.14), x1: x + (Math.abs(x) > 5 ? 0.9 : 0.14), z0: L.gate - 0.75, z1: L.gate + 0.75, y0: yh, y1: yh + 1.1 });
  for (const q of exits) { // where the stairs meet the street: walls on three sides, posts that keep cars out
    const [ox, oz] = q.out, w = 0.3, y0 = up ? -1 : -0.5, y1 = up ? 0 : 1.15; if (!up) { if (oz) { L.blocks.push({ x0: q.x0 - w, x1: q.x0, z0: q.z0 - w, z1: q.z1 + w, y0, y1 }, { x0: q.x1, x1: q.x1 + w, z0: q.z0 - w, z1: q.z1 + w, y0, y1 }, oz > 0 ? { x0: q.x0, x1: q.x1, z0: q.z0 - w, z1: q.z0, y0, y1, far: 1 } : { x0: q.x0, x1: q.x1, z0: q.z1, z1: q.z1 + w, y0, y1, far: 1 }); }
      else L.blocks.push({ z0: q.z0 - w, z1: q.z0, x0: q.x0 - w, x1: q.x1 + w, y0, y1 }, { z0: q.z1, z1: q.z1 + w, x0: q.x0 - w, x1: q.x1 + w, y0, y1 }, ox > 0 ? { z0: q.z0, z1: q.z1, x0: q.x0 - w, x1: q.x0, y0, y1, far: 1 } : { z0: q.z0, z1: q.z1, x0: q.x1, x1: q.x1 + w, y0, y1, far: 1 }); }
    const cx = oz ? (q.x0 + q.x1) / 2 : ox > 0 ? q.x1 + 0.9 : q.x0 - 0.9, cz = ox ? (q.z0 + q.z1) / 2 : oz > 0 ? q.z1 + 0.9 : q.z0 - 0.9; for (const o of [-1.05, 0, 1.05]) L.posts.push({ x: cx + (oz ? o : 0), z: cz + (ox ? o : 0), r: 0.11, y0: 0, y1: 0.9 });
    q.top = L.toWorld(oz ? cx : ox > 0 ? q.x1 + 2.4 : q.x0 - 2.4, ox ? cz : oz > 0 ? q.z1 + 2.4 : q.z0 - 2.4); q.mid = L.toWorld((q.x0 + q.x1) / 2, (q.z0 + q.z1) / 2);
  }
  return L;
}
const floorAt = (f, x, z) => { if (!f.ax) return f.y0; const u = f.ax === 'z' ? (z - f.z0) / (f.z1 - f.z0) : (x - f.x0) / (f.x1 - f.x0); return f.y0 + (f.y1 - f.y0) * clamp(u, 0, 1); };
const isIn = (f, x, z, m = 0) => x > f.x0 - m && x < f.x1 + m && z > f.z0 - m && z < f.z1 + m;

/** Everything that can be stood on or bumped into. `near`: stations close to the player; `trains`: trains standing or running close by. */
export function createSpace(city) {
  const sp = { near: [], trains: [], pillars: [], walls: [], inside: null };
  const ground = city.heightAt, wall = city.collide, hit = (x, z, X, Z) => { const d = Math.hypot(X - x, Z - z); return d < 1e-5 ? null : { x: X, z: Z, nx: (X - x) / d, nz: (Z - z) / d }; };
  // ---------- inside a train: the aisle and the places at the doors, in the frame of one car
  const carLocal = (c, x, z) => { const a = x - c.x, b = z - c.z; return [a * c.C - b * c.S, a * c.S + b * c.C]; };
  /** the car whose inside holds the point, or null */
  sp.carAt = (x, z, y, m = 0) => { for (const t of sp.trains) for (const c of t.cars) { if (Math.abs(y - c.floor) > 2.4) continue; const [a, b] = carLocal(c, x, z); if (Math.abs(a) < HALF + m && Math.abs(b) < CAR / 2 - 0.25 + m) return c; } return null; };
  function inCar(c, x, z, r) {
    let [a, b] = carLocal(c, x, z), best = null, bd = 1e9; const try_ = (x0, x1, z0, z1) => { const X = clamp(a, Math.min(x0, x1), Math.max(x0, x1)), Z = clamp(b, z0, z1), d = Math.hypot(X - a, Z - b); if (d < bd) { bd = d; best = [X, Z]; } };
    try_(-0.78 + r * 0.5, 0.78 - r * 0.5, (c.cab < 0 ? -7.95 : -CAR / 2 + 0.7) + r, (c.cab > 0 ? 7.95 : CAR / 2 - 0.7) - r);
    for (const d of DOORS) { try_(-1.24 + r, 1.24 - r, d - 0.85 + r * 0.6, d + 0.85 - r * 0.6); if (c.t.open > 0.55 && c.door) try_(c.door * 0.6, c.door * 2.4, d - DOOR + r * 0.8, d + DOOR - r * 0.8); }
    if (bd < 1e-6) return null; const X = best[0], Z = best[1]; return hit(x, z, c.x + X * c.C + Z * c.S, c.z - X * c.S + Z * c.C);
  }
  // ---------- floors of a station
  function find(x, z, y, m) { // the floor whose room holds the height y
    let b = null, bd = 1e9; for (const L of sp.near) { const [a, c] = L.toLocal(x, z); if (Math.abs(a) > 90 || c < -56 || c > 130) continue; for (const f of L.floors) { const dx = Math.max(f.x0 - a, a - f.x1, 0), dz = Math.max(f.z0 - c, c - f.z1, 0), d = Math.hypot(dx, dz); if (d > m) continue; const g = floorAt(f, a, c); if (y < g - 0.9 || y > g + f.h + 0.4) continue; const q = d + Math.abs(y - g - 0.8) * 0.02; if (q < bd) { bd = q; b = { L, f, a, c, g, d }; } } } return b; }
  sp.find = find;
  const exitAt = (x, z, m = 0) => { for (const L of sp.near) for (const f of L.exits) if ((f.mid[0] - x) ** 2 + (f.mid[1] - z) ** 2 < 81) { const [a, c] = L.toLocal(x, z); if (isIn(f, a, c, m)) return { L, f, a, c, g: floorAt(f, a, c) }; } return null; };
  function clampIn(q, x, z, r) { // stay inside the floors that are joined at this height
    const { L, a, c, g } = q; let bd = 1e9, X = a, Z = c; const door = (z) => sp.trains.some((t) => t.L === L && t.open > 0.55 && Math.sign(t.x) === Math.sign(a) && t.cars.some((k) => DOORS.some((d) => Math.abs(z - k.lz - d) < DOOR - r * 0.8)));
    for (const f of L.floors) { const x0 = f.x0 - f.e[0] + (f.e[0] ? 0 : r), x1 = f.x1 + f.e[1] - (f.e[1] ? 0 : r), z0 = f.z0 - f.e[2] + (f.e[2] ? 0 : r), z1 = f.z1 + f.e[3] - (f.e[3] ? 0 : r), A = clamp(a, x0, x1), B = clamp(c, z0, z1), d = Math.hypot(A - a, B - c); if (d < bd && Math.abs(floorAt(f, A, B) - g) < 1.2) { bd = d; X = A; Z = B; } }
    if (bd > 0 && q.f.id === 'platform' && Math.abs(a) < PLAT + 1.2 && door(c)) { X = a; Z = c; } return [X, Z];
  }
  function blocks(L, X, Z, r, y) {
    for (const b of L.blocks) { if (y < b.y0 || y > b.y1 + 0.35) continue; const nx = clamp(X, b.x0, b.x1), nz = clamp(Z, b.z0, b.z1), d = Math.hypot(X - nx, Z - nz); if (d >= r) continue; if (d > 1e-6) { X = nx + (X - nx) / d * r; Z = nz + (Z - nz) / d * r; } else { const o = [X - b.x0, b.x1 - X, Z - b.z0, b.z1 - Z], i = o.indexOf(Math.min(...o)); if (i === 0) X = b.x0 - r; else if (i === 1) X = b.x1 + r; else if (i === 2) Z = b.z0 - r; else Z = b.z1 + r; } }
    for (const p of L.posts) { if (y < p.y0 || y > p.y1 + 0.35) continue; const d = Math.hypot(X - p.x, Z - p.z); if (d < r + p.r && d > 1e-6) { X = p.x + (X - p.x) / d * (r + p.r); Z = p.z + (Z - p.z) / d * (r + p.r); } } return [X, Z];
  }
  city.heightAt = (x, z, y) => {
    if (y !== undefined && y < 1e6) {
      if (sp.trains.length) { const c = sp.carAt(x, z, y, 0.12); if (c) return c.floor; }
      if (y < -1.2) { const q = find(x, z, y + 0.2, 7); if (q) return q.g; const e = exitAt(x, z); if (e && !e.L.up) return e.g; /* higher up the same stairs */ if (sp.near.length || y < -4) return y < -4 ? sp.deep ?? y : ground(x, z, y); }
      else if (y > 2.2) { const q = find(x, z, y + 0.1, 0.5); if (q && q.L.up) return q.g; }
    }
    if (sp.near.length) { const q = exitAt(x, z); if (q && (!q.L.up || (y !== undefined && y < 1e6 && q.g <= y + 0.75))) return q.g; }
    return ground(x, z, y);
  };
  city.collide = (x, z, r, y = 0) => {
    const c = sp.trains.length && sp.carAt(x, z, y - 0.5, 0.02); if (c && y < c.floor + 2.6) return inCar(c, x, z, r);
    if (y < -0.35 || y > 3.4) {
      const q = find(x, z, y - 0.1, y < 0 ? 7 : 0.5); if (q && (y < 0 || q.L.up)) { let [X, Z] = clampIn(q, x, z, r); [X, Z] = blocks(q.L, X, Z, r, y); const [wx, wz] = q.L.toWorld(X, Z); return hit(x, z, wx, wz); }
      if (y < 0) return null;
    }
    let X = x, Z = z, out = null;
    if (sp.near.length && y < 6) {
      const q = exitAt(x, z); if (q) { const f = q.f, feet = y - 0.9; let a = q.a, c = q.c; if (q.L.up && q.g - feet > 1.1 && q.g > 0.55) { const o = [a - f.x0, f.x1 - a, c - f.z0, f.z1 - c], i = o.indexOf(Math.min(...o)); if (i === 0) a = f.x0 - r; else if (i === 1) a = f.x1 + r; else if (i === 2) c = f.z0 - r; else c = f.z1 + r; } // under the stairs of a raised station is a wall
        else if (y < 6 && (q.L.up || y < 1.6)) { if (f.ax === 'z') a = clamp(a, f.x0 + r, f.x1 - r); else c = clamp(c, f.z0 + r, f.z1 - r); if (r > 1.3) { a = q.a; c = q.c; } }
        [a, c] = blocks(q.L, a, c, r, y); const w = q.L.toWorld(a, c), h = hit(x, z, w[0], w[1]); if (h) { [X, Z] = w; out = h; } if (y < 1 || q.g > 0.4) return out; }
      else for (const L of sp.near) for (const f of L.exits) if ((f.mid[0] - X) ** 2 + (f.mid[1] - Z) ** 2 < 100) { const [a, c] = L.toLocal(X, Z), [A, B] = blocks(L, a, c, r, y); if (A !== a || B !== c) { const w = L.toWorld(A, B); out = hit(x, z, w[0], w[1]) || out; [X, Z] = w; } }
    }
    if (y < 7) for (const p of sp.pillars) { const dx = X - p[0], dz = Z - p[1], R = p[2] + r, d2 = dx * dx + dz * dz; if (d2 < R * R && d2 > 1e-8) { const d = Math.sqrt(d2); X = p[0] + dx / d * R; Z = p[1] + dz / d * R; out = hit(x, z, X, Z) || out; } }
    if (y < 1.6) for (const w of sp.walls) { const dx = w[2] - w[0], dz = w[3] - w[1], u = clamp(((X - w[0]) * dx + (Z - w[1]) * dz) / (dx * dx + dz * dz || 1), 0, 1), nx = X - w[0] - dx * u, nz = Z - w[1] - dz * u, d = Math.hypot(nx, nz), R = r + 0.2; if (d < R && d > 1e-6) { X += nx / d * (R - d); Z += nz / d * (R - d); out = hit(x, z, X, Z) || out; } }
    const o = wall(X, Z, r, y); return o || out;
  };
  /** For the camera: may it be at this point? undefined where the metro has no say. */
  city.roomFor = (x, y, z) => {
    if (!sp.inside) return undefined; const c = sp.inside.car; if (c) { const [a, b] = carLocal(c, x, z); return Math.abs(a) < 1.12 && Math.abs(b) < CAR / 2 - 0.45 && y > c.floor + 0.2 && y < c.floor + 2.02; }
    for (const L of sp.near) { const [a, b] = L.toLocal(x, z); for (const f of L.floors) { const p = f.id === 'platform', m = p ? -3.4 : 0.42; if (a < f.x0 + m - f.e[0] || a > f.x1 - m + f.e[1] || b < f.z0 + 0.2 - f.e[2] || b > f.z1 - 0.2 + f.e[3]) continue; const g = floorAt(f, a, b); if (y < g + 0.15 || (y > g + f.h - 0.3 && !(f.id === 'exit' && !L.up && y < 5))) continue; if (p && L.posts.some((q) => q.y0 < -1 && Math.hypot(q.x - a, q.z - b) < q.r + 0.2)) continue; if (p && sp.trains.some((t) => t.L === L && t.cars.some((k) => { const [u, v] = carLocal(k, x, z); return Math.abs(u) < HALF + 0.2 && Math.abs(v) < CAR / 2; }))) continue; return true; } } return y > 1.2 && sp.inside.y > -2.2 && sp.inside.y < 1 ? undefined : false;
  };
  return Object.assign(sp, { dispose() { city.heightAt = ground; city.collide = wall; delete city.roomFor; } });
}
