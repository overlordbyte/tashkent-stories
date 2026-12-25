// Motion matching: of all recorded moments of walking, running, starting, stopping and turning, the one is played whose feet stand most like now
// and whose way goes on most like the wanted one. This file reads the recordings, makes the book that is searched and searches it; walker.js plays what is
// found. No three.js here: the book is made in a worker (match-worker.js). The same rules as windows/crates/game/src/people/matching.rs and moves.rs.
export const WIDE = 27, AHEAD = [10, 20, 30]; // numbers of a moment: feet, their speed, speed of the hips, the way after 10, 20 and 30 pictures, the facing then
const FPS = 30, BOX = 16, WEIGHT = [[6, 0.9], [6, 0.8], [3, 1], [6, 1.25], [6, 1.1]], TAU = Math.PI * 2;
export const GAITS = { m: [['walkSlow', 0.82], ['walk', 1.4], ['jog', 2.41], ['run', 3.07], ['sprint', 5.84]], f: [['fWalkSlow', 0.89], ['fWalk', 1.29], ['fJog', 2.27], ['fRun', 3.16], ['fSprint', 5.38]] };
/** Natural walks with the speed they were recorded at: [slot in GAITS, clip, m/s] */
export const WALKS = { m: [[1, 'walk', 1.4], [1, 'walkN2', 1.35], [1, 'walkN3', 1.4], [1, 'walkCool', 1.05], [0, 'walkStroll', 0.69], [1, 'walkFast2', 2.0]], f: [[1, 'fWalk', 1.29], [1, 'fWalkN1', 1.21], [1, 'fWalkN2', 1.32], [1, 'fWalkCool', 0.95], [0, 'fWalkStroll', 0.85], [1, 'fWalkSure', 1.15]] };
export const clamp = (v, a = 0, b = 1) => (v < a ? a : v > b ? b : v), lerp = (a, b, t) => a + (b - a) * t, ss = (a, b, v) => { const t = clamp((v - a) / (b - a)); return t * t * (3 - 2 * t); }, wrap = (a) => { while (a > Math.PI) a -= TAU; while (a < -Math.PI) a += TAU; return a; };

/** Reads a .pack file (scripts/pack-moves.mjs), already without its gzip, into clips as motion.json has them. */
export function unpack(buf) {
  const v = new DataView(buf), n0 = v.getUint32(0, true), head = JSON.parse(new TextDecoder().decode(new Uint8Array(buf, 4, n0))), N = head.joints, b = new Uint8Array(buf, 4 + n0), clips = {};
  let s = 0, p = head.still * 2; const size = (b.length - p) / 2; const still = () => { const x = (b[s] | b[s + 1] << 8) << 16 >> 16; s += 2; return x; };
  const line = (n, f) => { let a = 0, c = 0; for (let i = 0; i < n; i++, p++) { const z = b[p] | b[p + size] << 8, d = z & 1 ? -(z + 1) / 2 : z / 2, x = d + 2 * a - c; c = a; a = x; f(i, x); } };
  for (const c of head.list) {
    const { n, kinds } = c, q = new Int16Array(n * N * 4), h = new Float32Array(n * 3);
    for (let k = 0; k < N; k++) {
      if (kinds[k] === 'c') { const w = [still(), still(), still(), still()]; for (let i = 0; i < n; i++) q.set(w, (i * N + k) * 4); continue; }
      const d = +kinds[k]; for (let e = 0; e < 4; e++) if (e !== d) line(n, (i, x) => { q[(i * N + k) * 4 + e] = Math.min(32767, Math.max(-32767, Math.round(x * 32767 / 8192))); });
      if (d < 4) for (let i = 0; i < n; i++) { const o = (i * N + k) * 4; let r = 1; for (let e = 0; e < 4; e++) if (e !== d) r -= (q[o + e] / 32767) ** 2; q[o + d] = Math.round(Math.sqrt(Math.max(0, r)) * 32767); }
    }
    for (let e = 0; e < 3; e++) line(n, (i, x) => { h[i * 3 + e] = x / 4096; });
    c.h = h; c.q = q; c.fps = head.fps; if (c.contacts) c.down = Uint8Array.from(atob(c.contacts), (x) => x.charCodeAt(0)); delete c.contacts; delete c.kinds; clips[c.name] = c;
  }
  return { clips };
}

// ---------- quaternions as four numbers in a row
const mul = (o, i, a, j, b, k) => { const ax = a[j], ay = a[j + 1], az = a[j + 2], aw = a[j + 3], bx = b[k], by = b[k + 1], bz = b[k + 2], bw = b[k + 3]; o[i] = ax * bw + aw * bx + ay * bz - az * by; o[i + 1] = ay * bw + aw * by + az * bx - ax * bz; o[i + 2] = az * bw + aw * bz + ax * by - ay * bx; o[i + 3] = aw * bw - ax * bx - ay * by - az * bz; };
const slerp = (o, i, a, j, b, k, t) => { let c = a[j] * b[k] + a[j + 1] * b[k + 1] + a[j + 2] * b[k + 2] + a[j + 3] * b[k + 3], g = 1; if (c < 0) { c = -c; g = -1; } let u = 1 - t, w = t; if (c < 0.9995) { const f = Math.acos(c), n = Math.sin(f); u = Math.sin(u * f) / n; w = Math.sin(w * f) / n; } let l = 0; for (let e = 0; e < 4; e++) { const x = a[j + e] * u + b[k + e] * w * g; o[i + e] = x; l += x * x; } l = Math.sqrt(l); for (let e = 0; e < 4; e++) o[i + e] /= l; };
const spin = (o, q, i, x, y, z) => { const qx = q[i], qy = q[i + 1], qz = q[i + 2], qw = q[i + 3], tx = 2 * (qy * z - qz * y), ty = 2 * (qz * x - qx * z), tz = 2 * (qx * y - qy * x); o[0] = x + qw * tx + qy * tz - qz * ty; o[1] = y + qw * ty + qz * tx - qx * tz; o[2] = z + qw * tz + qx * ty - qy * tx; };

/** Everything the search needs. json, clips: motion.json and all recordings with q and h already filled in, those of people.json too. Gives plain arrays, so that a worker can hand them over. */
export function makeBook(json, clips) {
  const names = json.names, N = names.length, I = Object.fromEntries(names.map((n, i) => [n, i])), parent = json.parent, rest = json.rest, off = rest.map((r, k) => (parent[k] < 0 ? r : r.map((x, e) => x - rest[parent[k]][e])));
  const own = {}, tracks = {}, takes = [[], []], leaps = [], pool = []; let count = 0;
  // ---------- poses: { q: numbers of all joints, h: hips }
  const pose = () => ({ q: new Float64Array(N * 4), h: [0, 0, 0] }), D = new Float64Array(N * 4), P = Array.from({ length: N }, () => [0, 0, 0]), v3 = [0, 0, 0];
  const LEGS = ['L', 'R'].map((s) => ['thigh', 'calf', 'foot', 'toe'].map((b) => I[b + s]));
  const legs = (p) => { for (let e = 0; e < 4; e++) D[e] = p.q[e]; for (const l of LEGS) { let b = 0, x = p.h; for (const k of l) { spin(v3, D, b * 4, ...off[k]); const o = P[k]; o[0] = x[0] + v3[0]; o[1] = x[1] + v3[1]; o[2] = x[2] + v3[2]; mul(D, k * 4, D, b * 4, p.q, k * 4); b = k; x = o; } } };
  const at = (c, f, out, loop) => { // a curve through four pictures
    const L = c.n - 1; f = loop ? ((f % L) + L) % L : clamp(f, 0, L - 1e-3); const i = Math.min(Math.floor(f), L - 1), u = f - i, i0 = i > 0 ? i - 1 : loop ? L - 1 : i, i3 = i + 2 <= L ? i + 2 : loop ? 1 : i + 1, u2 = u * u, u3 = u2 * u, w = [-0.5 * u3 + u2 - 0.5 * u, 1.5 * u3 - 2.5 * u2 + 1, -1.5 * u3 + 2 * u2 + 0.5 * u, 0.5 * u3 - 0.5 * u2], F = [i0, i, i + 1, i3];
    for (let k = 0; k < N; k++) { const a = (i * N + k) * 4, q = c.q; let x = 0, y = 0, z = 0, r = 0; for (let j = 0; j < 4; j++) { const b = (F[j] * N + k) * 4, g = (q[a] * q[b] + q[a + 1] * q[b + 1] + q[a + 2] * q[b + 2] + q[a + 3] * q[b + 3] < 0 ? -1 : 1) * w[j]; x += q[b] * g; y += q[b + 1] * g; z += q[b + 2] * g; r += q[b + 3] * g; } const l = Math.hypot(x, y, z, r) || 1, o = k * 4; out.q[o] = x / l; out.q[o + 1] = y / l; out.q[o + 2] = z / l; out.q[o + 3] = r / l; }
    for (let e = 0; e < 3; e++) out.h[e] = c.h[i0 * 3 + e] * w[0] + c.h[i * 3 + e] * w[1] + c.h[(i + 1) * 3 + e] * w[2] + c.h[i3 * 3 + e] * w[3]; return out; };
  const stride = (c, phase, out) => at(c, (phase + c.phase) / c.strides * c.dur * (c.fps || json.fps), out, true), strideLength = (c) => c.speed * c.dur / c.strides;

  // ---------- of a way of walking: when each foot carries weight, the middle of every joint's swing, and how much the body rises for legs that swing further
  const REF = 0.16, dq = new Float64Array(4), iq = new Float64Array(4);
  const more = (q, i, mid, k) => { iq[0] = -mid[i]; iq[1] = -mid[i + 1]; iq[2] = -mid[i + 2]; iq[3] = mid[i + 3]; mul(dq, 0, iq, 0, q, i); const g = dq[3] < 0 ? -1 : 1, t = Math.acos(Math.min(1, dq[3] * g)), n = Math.sin(t); if (n < 1e-4) return; const f = Math.sin(t * (1 + k)) / n * g; dq[0] *= f; dq[1] *= f; dq[2] *= f; dq[3] = Math.cos(t * (1 + k)); mul(q, i, mid, i, dq, 0); };
  const further = (p, mid, k) => { for (const l of LEGS) { more(p.q, l[0] * 4, mid, k * 1.1); more(p.q, l[1] * 4, mid, k * 0.6); } };
  const known = new Map(), t0 = pose(), t1 = pose();
  function facts(name) {
    let r = known.get(name); if (r) return r; const c = clips[name], K = 48, h = strideLength(c) / c.speed / K, F = [];
    for (let i = 0; i <= K; i++) { stride(c, i / K, t0); legs(t0); F.push(LEGS.map((l) => [[...P[l[3]]], [...P[l[2]]]])); }
    const stance = [0, 1].map((s) => { const low = (j) => Math.min(...F.map((f) => f[s][j][1])), lt = low(0), la = low(1), on = []; for (let i = 0; i < K; i++) { const a = F[i][s], b = F[i + 1][s], slow = (j) => Math.abs((b[j][2] - a[j][2]) / h + c.speed) < 0.3 * c.speed + 0.12; on.push((a[0][1] < lt + 0.03 && slow(0)) || (a[1][1] < la + 0.025 && slow(1))); }
      let best = 0, from = 0; for (let i = 0; i < K; i++) { let n = 0; while (n < K && (on[(i + n) % K] || on[(i + n + 1) % K])) n++; if (n > best) { best = n; from = i; } } return [from / K, best / K]; });
    const mid = new Float64Array(N * 4); for (let i = 0; i < 24; i++) { stride(c, i / 24, t0); for (let k = 0; k < N * 4; k += 4) { const q = t0.q, g = mid[k] * q[k] + mid[k + 1] * q[k + 1] + mid[k + 2] * q[k + 2] + mid[k + 3] * q[k + 3] < 0 ? -1 : 1; for (let e = 0; e < 4; e++) mid[k + e] += q[k + e] * g; } }
    for (let k = 0; k < N * 4; k += 4) { const l = Math.hypot(mid[k], mid[k + 1], mid[k + 2], mid[k + 3]); for (let e = 0; e < 4; e++) mid[k + e] /= l; }
    const lowest = (p) => { legs(p); return Math.min(...LEGS.flatMap((l) => [l[2], l[3]]).map((k) => P[k][1] - rest[k][1])); }, raw = [];
    for (let i = 0; i < 40; i++) { stride(c, i / 40, t0); const was = lowest(t0); further(t0, mid, REF); raw.push([was - lowest(t0), 0.04 + 1 - ss(0.02, 0.07, was)]); }
    const lift = raw.map((_, i) => { let v = 0, w = 0; for (let k = -6; k <= 6; k++) { const [x, y] = raw[(i + k + 40) % 40], g = Math.exp(-k * k / 5) * y; v += x * g; w += g; } return v / w; });
    known.set(name, (r = { stance, mid, lift })); return r;
  }
  const mids = new Float64Array(N * 4), reach = (s) => 1 + 0.05 * ss(3.2, 4.8, s) + 0.11 * ss(5.4, 8.2, s);
  /** The pose of a stride at a speed; gives which feet carry, and the length of the stride */
  function gait(g, s, ph, out) {
    let i = 0; while (i < 3 && s > g[i + 1][1]) i++; const u = clamp((s - g[i][1]) / (g[i + 1][1] - g[i][1])), a = clips[g[i][0]], b = clips[g[i + 1][0]], A = facts(g[i][0]), B = facts(g[i + 1][0]);
    stride(a, ph, out); if (u > 0) { stride(b, ph, t1); for (let k = 0; k < N * 4; k += 4) slerp(out.q, k, out.q, k, t1.q, k, u); for (let e = 0; e < 3; e++) out.h[e] = lerp(out.h[e], t1.h[e], u); }
    if (s > 3.15) { const leg = reach(s) - 1, arm = 0.35 * ss(3.2, 4.8, s) * (1 - 0.6 * ss(5, 6.5, s)) + 0.12 * ss(6, 8.2, s); for (let k = 0; k < N * 4; k += 4) slerp(mids, k, A.mid, k, B.mid, k, u);
      further(out, mids, leg); for (const o of ['L', 'R']) { more(out.q, I['upperArm' + o] * 4, mids, arm); more(out.q, I['foreArm' + o] * 4, mids, arm * 0.7); } for (const o of ['spine1', 'spine2']) more(out.q, I[o] * 4, mids, arm * 0.3);
      const x = (((ph % 1) + 1) % 1) * 40, j = Math.floor(x) % 40, f = x - Math.floor(x), up = (r) => lerp(r[j], r[(j + 1) % 40], f); out.h[1] += lerp(up(A.lift), up(B.lift), u) * leg / REF; }
    let on = 0; for (const k of [0, 1]) { const p = A.stance[k], q = B.stance[k], from = p[0] + wrap((q[0] - p[0]) * TAU) / TAU * u; if ((((ph - from) % 1) + 1) % 1 < lerp(p[1], q[1], u)) on |= 1 << k; }
    return [on, lerp(strideLength(a), strideLength(b), u) * reach(s)];
  }

  // ---------- the way of a recording: a calm line that the hips follow, and which way the body faces
  function track(name) {
    const c = clips[name], n = c.n, face = new Float64Array(n), S = ['spine', 'spine1', 'spine2'].map((b) => I[b]), q = new Float64Array(4), a = [0, 0, 0], b = [0, 0, 0];
    for (let i = 0; i < n; i++) { const get = (k) => [0, 1, 2, 3].map((e) => c.q[(i * N + k) * 4 + e] / 32767); q.set(get(0)); spin(a, q, 0, 0, 0, 1); for (const k of S) mul(q, 0, q.slice(), 0, get(k), 0); spin(b, q, 0, 0, 0, 1); const la = Math.hypot(a[0], a[2]) || 1, lb = Math.hypot(b[0], b[2]) || 1; let y = Math.atan2(a[0] / la + b[0] / lb, a[2] / la + b[2] / lb); if (i) y = face[i - 1] + wrap(y - face[i - 1]); face[i] = y; }
    const k = Math.min(6, n - 1), calm = (v, wide) => { const ends = (i) => (i < 0 ? v(0) + (v(k) - v(0)) / k * i : i >= n ? v(n - 1) + (v(n - 1) - v(n - 1 - k)) / k * (i + 1 - n) : v(i)), r = Math.floor(wide * 2.6), o = new Float32Array(n); for (let i = 0; i < n; i++) { let s = 0, w = 0; for (let j = -r; j <= r; j++) { const g = Math.exp(-j * j / (2 * wide * wide)); s += ends(i + j) * g; w += g; } o[i] = s / w; } return o; };
    tracks[name] = { x: calm((i) => c.h[i * 3], 3.6), z: calm((i) => c.h[i * 3 + 2], 3.6), yaw: calm((i) => face[i], 4.5), down: c.down };
  }

  // ---------- moments
  const R = [0, 0, 0], E = [0, 0, 0], M = [0, 0];
  function take(name, sex, ways, style, steady, side) { // the same recording as it is, mirrored, faster and with longer strides
    const c = clips[name], T = tracks[name], n = c.n, last = steady ? n - 34 : n - 8, feet = new Float64Array(n * 9); // left foot, right foot, hips, in the space of the root
    for (let i = 0; i < n; i++) { for (let k = 0; k < N * 4; k++) t0.q[k] = c.q[i * N * 4 + k] / 32767; for (let e = 0; e < 3; e++) t0.h[e] = c.h[i * 3 + e]; legs(t0); const s = Math.sin(-T.yaw[i]), k = Math.cos(-T.yaw[i]); [P[LEGS[0][2]], P[LEGS[1][2]], t0.h].forEach((p, j) => { const x = p[0] - T.x[i], z = p[2] - T.z[i]; feet[i * 9 + j * 3] = x * k + z * s; feet[i * 9 + j * 3 + 1] = p[1]; feet[i * 9 + j * 3 + 2] = z * k - x * s; }); }
    for (const mirror of steady ? [false] : [false, true]) for (const [rate, stretch] of ways) {
      const t = { clip: name, mirror, rate, stretch, first: count, n: last, style, steady, bias: steady ? 0 : 0.5 + 4 * (stretch - 1) + (side ? 0.6 : 0) }, g = mirror ? -1 : 1, F = new Float64Array(n * 9), V = new Float64Array(n * 3), out = new Float32Array(last * WIDE);
      for (let i = 0; i < n; i++) { V[i * 3 + 2] = drift(T, t, i, M); V[i * 3] = M[0]; V[i * 3 + 1] = M[1]; const l = Math.hypot(...M), wx = l > 1e-6 ? M[0] / l : 0, wz = l > 1e-6 ? M[1] / l : 0; const hx = feet[i * 9 + 6] * g, hz = feet[i * 9 + 8];
        for (const j of [0, 1]) { const o = (mirror ? 1 - j : j) * 3 + i * 9, x = feet[o] * g, z = feet[o + 2], d = ((x - hx) * wx + (z - hz) * wz) * (stretch - 1); F[i * 9 + j * 3] = x + wx * d; F[i * 9 + j * 3 + 1] = feet[o + 1]; F[i * 9 + j * 3 + 2] = z + wz * d; } F[i * 9 + 6] = hx; F[i * 9 + 7] = feet[i * 9 + 7]; F[i * 9 + 8] = hz; }
      const k = FPS * rate; for (let i = 0; i < last; i++) { const a = Math.max(i, 1) - 1, b = Math.min(i + 1, n - 1), o = i * WIDE, vx = V[i * 3], vz = V[i * 3 + 1], w = V[i * 3 + 2];
        for (const [j, to] of [[0, 6], [1, 9], [2, 12]]) { const x = F[i * 9 + j * 3], z = F[i * 9 + j * 3 + 2], d = (e) => (F[b * 9 + j * 3 + e] - F[a * 9 + j * 3 + e]) * k / (b - a); out[o + to] = d(0) + vx + z * w; out[o + to + 1] = d(1); out[o + to + 2] = d(2) + vz - x * w; if (j < 2) for (let e = 0; e < 3; e++) out[o + j * 3 + e] = F[i * 9 + j * 3 + e]; }
        root(T, mirror, i, R); const s = Math.sin(-R[2]), q = Math.cos(-R[2]); AHEAD.forEach((h, j) => { root(T, mirror, i + h * rate, E); const x = (E[0] - R[0]) * stretch, z = (E[1] - R[1]) * stretch, y = E[2] - R[2]; out[o + 15 + j * 2] = x * q + z * s; out[o + 16 + j * 2] = z * q - x * s; out[o + 21 + j * 2] = Math.sin(y); out[o + 22 + j * 2] = Math.cos(y); }); }
      pool.push(out); count += last; takes[sex].push(t);
    }
  }
  function steady(g, sex, s, style) { const LEN = 100, name = `~${'mf'[sex]}${style}@${s}`, h = new Float32Array(LEN * 3), q = new Int16Array(LEN * N * 4), down = new Uint8Array(LEN), p = pose(); let ph = 0;
    for (let i = 0; i < LEN; i++) { const [on, len] = gait(g, s, ph, p); h[i * 3] = p.h[0]; h[i * 3 + 1] = p.h[1]; h[i * 3 + 2] = p.h[2] + s * i / FPS; for (let k = 0; k < N * 4; k++) q[i * N * 4 + k] = Math.round(p.q[k] * 32767); down[i] = on; ph += s / FPS / len; }
    own[name] = clips[name] = { n: LEN, dur: (LEN - 1) / FPS, fps: FPS, h, q, down }; tracks[name] = { x: new Float32Array(LEN), z: Float32Array.from({ length: LEN }, (_, i) => s * i / FPS), yaw: new Float32Array(LEN), down }; /* straight on: no sway of the shoulders bends the way */ take(name, sex, [[1, 1]], style, true, false); }

  for (const [name, c] of Object.entries(clips)) {
    if (!c.tags || !c.down || c.cyclic || c.set === 'acts') continue; const has = (...l) => l.some((t) => c.tags.includes(t));
    if (c.takeoff !== undefined) { if ((c.first === 'both' && has('run')) || (has('over', 'far') && !has('run')) || has('stop') || has('small')) continue; track(name); for (const mirror of [false, true]) leaps.push({ clip: name, mirror, rate: 1, stretch: 1, up: c.takeoff, down: c.touch, kind: has('run') ? 'run' : has('drop') ? 'drop' : 'stand' }); continue; }
    if (has('roll', 'stairs', 'climb', 'over', 'getup', 'stumble')) continue; const run = has('run', 'sprint'), side = has('side', 'back'), ways = [[1, 1]];
    if (run) { ways.push([1.1, 1.13], [1.22, 1.3], [1.38, 1.52]); if (has('stop', 'pivot', 'corner')) ways.push([1.5, 1.85]); } else if ((!side && has('curve', 'corner')) || has('stop')) ways.push([1.12, 1.12]);
    track(name); for (const sex of [0, 1]) if (c.sex !== 'fm'[sex]) take(name, sex, ways, 0, false, side);
  }
  for (const [sex, k] of [[0, 'm'], [1, 'f']]) { WALKS[k].forEach(([slot, clip, v], i) => { const g = GAITS[k].map((x) => x); g[slot] = [clip, v]; for (const s of [0.45, 0.7, 0.95, 1.2, 1.4, 1.65, 1.95, 2.3]) steady(g, sex, s, i + 1); }); for (const s of [2.7, 3.05, 3.5, 4.1, 4.7, 5.3, 6, 6.7, 7.4, 8]) steady(GAITS[k], sex, s, 0); }

  // ---------- made comparable: every group of numbers keeps its proportions, and later parts of the way matter less exactly
  const moments = new Float32Array(count * WIDE), mid = new Float64Array(WIDE), scale = new Float64Array(WIDE); let o = 0; for (const p of pool) { moments.set(p, o); o += p.length; } pool.length = 0;
  for (let i = 0; i < moments.length; i++) mid[i % WIDE] += moments[i]; for (let k = 0; k < WIDE; k++) mid[k] /= count; const wide = new Float64Array(WIDE); for (let i = 0; i < moments.length; i++) wide[i % WIDE] += (moments[i] - mid[i % WIDE]) ** 2;
  let g0 = 0; for (const [w, weight] of WEIGHT) { let e = 0; for (let k = g0; k < g0 + w; k++) e += wide[k] / count; for (let k = g0; k < g0 + w; k++) scale[k] = weight / Math.max(1e-3, Math.sqrt(e / w)); g0 += w; } for (const [k, w] of [[15, 1.6], [16, 1.6], [17, 1.15], [18, 1.15], [19, 0.8], [20, 0.8]]) scale[k] *= w;
  const B = Math.ceil(count / BOX), lo = new Float32Array(B * WIDE).fill(1e9), hi = new Float32Array(B * WIDE).fill(-1e9);
  for (let i = 0; i < count; i++) { const b = Math.floor(i / BOX) * WIDE; for (let k = 0; k < WIDE; k++) { const x = (moments[i * WIDE + k] = (moments[i * WIDE + k] - mid[k]) * scale[k]); if (x < lo[b + k]) lo[b + k] = x; if (x > hi[b + k]) hi[b + k] = x; } }
  return { takes, tracks, leaps, clips: own, moments, lo, hi, mid, scale };
}

/** Root of a take at a picture, also beyond the end: out = [x, z, yaw] */
function root(T, mirror, f, out) {
  const n = T.x.length, i = Math.min(Math.max(0, Math.floor(f)), n - 2), u = f - i;
  if (f <= n - 1) { out[0] = T.x[i] + (T.x[i + 1] - T.x[i]) * u; out[1] = T.z[i] + (T.z[i + 1] - T.z[i]) * u; out[2] = T.yaw[i] + (T.yaw[i + 1] - T.yaw[i]) * u; }
  else { const k = 6, over = f - (n - 1), a = n - 1, b = n - 1 - k; out[0] = T.x[a] + (T.x[a] - T.x[b]) / k * over; out[1] = T.z[a] + (T.z[a] - T.z[b]) / k * over; out[2] = T.yaw[a] + (T.yaw[a] - T.yaw[b]) / k * over * Math.max(0.4, 1 - over / 90); }
  if (mirror) { out[0] = -out[0]; out[2] = -out[2]; } return out;
}
const RA = [0, 0, 0], RB = [0, 0, 0];
/** How the root moves in its own space, a second: out = [left, ahead]; gives the turning */
function drift(T, t, f, out) { root(T, t.mirror, f - 0.5, RA); root(T, t.mirror, f + 0.5, RB); const k = FPS * t.rate, a = -(RA[2] + RB[2]) / 2, s = Math.sin(a), c = Math.cos(a), x = RB[0] - RA[0], z = RB[1] - RA[1]; out[0] = (x * c + z * s) * k * t.stretch; out[1] = (z * c - x * s) * k * t.stretch; return (RB[2] - RA[2]) * k; }

/** The book as it is used: b is what makeBook gave. */
export class Book {
  constructor(b) { Object.assign(this, b); this.v = new Float64Array(WIDE); this.cost = 0; }
  root(t, f, out) { return root(this.tracks[t.clip], t.mirror, clamp(f, 0, this.frames(t)), out); }
  drift(t, f, out) { return drift(this.tracks[t.clip], t, f, out); }
  frames(t) { return this.tracks[t.clip].x.length - 1; }
  /** Does this foot carry, 0 left, 1 right? */
  down(t, f, s) { const d = this.tracks[t.clip].down; return !!(d[Math.min(d.length - 1, Math.max(0, Math.round(f)))] >> (t.mirror ? 1 - s : s) & 1); }
  /** The numbers of a moment as they were before they were made comparable */
  moment(sex, spot, out) { const t = this.takes[sex][spot.take], o = (t.first + Math.min(t.n - 1, Math.round(spot.f))) * WIDE; for (let k = 0; k < WIDE; k++) out[k] = this.moments[o + k] / this.scale[k] + this.mid[k]; return out; }
  /** The best moment for q. now: where the person is; going on there costs a little less than a jump. steady: only walking straight on at one speed. Gives { take, f }, the price is in this.cost. */
  find(sex, q, style, now, steady) {
    const { moments: m, lo, hi, v } = this, takes = this.takes[sex]; for (let k = 0; k < WIDE; k++) v[k] = (q[k] - this.mid[k]) * this.scale[k];
    const price = (o, low) => { let c = 0; for (let k = 0; k < WIDE; k += 9) { for (let e = k; e < k + 9; e++) { const d = v[e] - m[o + e]; c += d * d; } if (c >= low) return c; } return c; };
    let take = 0, at = 0, low = 1e9; if (now && (!steady || takes[now.take].steady)) { const t = takes[now.take], i = Math.round(now.f); if (i < t.n) { take = now.take; at = now.f; low = price((t.first + i) * WIDE, 1e9) + t.bias - 0.35; } }
    for (let n = 0; n < takes.length; n++) { const t = takes[n]; if ((t.style && t.style !== style) || (steady && !t.steady) || t.bias >= low) continue; const end = t.first + t.n;
      for (let i = t.first; i < end;) { const b = Math.floor(i / BOX), stop = Math.min(end, (b + 1) * BOX), o = b * WIDE; let c = t.bias;
        for (let k = 0; k < WIDE && c < low; k += 9) for (let e = k; e < k + 9; e++) { const x = v[e], d = x < lo[o + e] ? lo[o + e] - x : x > hi[o + e] ? x - hi[o + e] : 0; c += d * d; }
        if (c < low) for (let j = i; j < stop; j++) { const c = price(j * WIDE, low - t.bias) + t.bias; if (c < low) { low = c; take = n; at = j - t.first; } } i = stop; } }
    this.cost = low; return { take, f: at };
  }
}
