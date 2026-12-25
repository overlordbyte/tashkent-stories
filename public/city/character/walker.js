// How one person moves on their feet: which recorded moment is played (matching.js), how one movement glides over into the next, and jumps.
// character.js owns the person, asks for a pose every frame and lays breath, looks and planted feet over it. The same rules as people/body.rs of the Windows version.
import { AHEAD, Book, WIDE, WALKS, clamp, lerp, ss, wrap } from './matching.js';

// ---------- the book is made once for everybody, in a worker
let asked = null;
/** The book and its recordings, or null when it cannot be had: then people walk the plainer way. */
export function loadBook(base) {
  return (asked ||= new Promise((done) => {
    const url = new URL(base, document.baseURI), w = new Worker(new URL('match-worker.js', url), { type: 'module' }), end = (r) => { w.terminate(); if (!r?.book) console.warn('movement', r?.error || r); done(r?.book ? { book: new Book(r.book), clips: r.clips } : null); };
    w.onmessage = (e) => end(e.data); w.onerror = (e) => end({ error: e.message }); w.postMessage(url.href);
  }).catch((e) => { console.warn('movement', e); return null; }));
}

/** Speed and facing as they follow what is wanted: starting, braking and turning take a body with weight some time.
 *  m: { vx, vz, ax, az, yaw, spin }; gx, gz: the wanted speed; goal: the wanted facing; quick: 1 in the street; aim: faces something, whatever way it goes */
export function drive(m, gx, gz, goal, quick, aim, dt) {
  const s = Math.hypot(m.vx, m.vz), g = Math.hypot(gx, gz);
  // who turns back at a run first brakes, half turned, and pivots over the planted foot when the speed is gone
  if (!aim && s > 0.5 && g > 0.3) { const way = Math.atan2(m.vx, m.vz); if (Math.abs(wrap(Math.atan2(gx, gz) - way)) > 1.9) goal = way + Math.sign(wrap(goal - m.yaw)) * lerp(1.25, 0.15, ss(0.7, 3.2, s)); }
  const diff = wrap(goal - m.yaw); if (!aim) { const k = lerp(1, lerp(0.22, 1, ss(0.4, 1.6, s)), ss(0.6, 1.9, Math.abs(diff))); gx *= k; gz *= k; } // from standing the body first turns, then goes
  let dx = gx - m.vx, dz = gz - m.vz; const d = Math.hypot(dx, dz), ex = s > 0.2 ? m.vx / s : d > 0 ? dx / d : 0, ez = s > 0.2 ? m.vz / s : d > 0 ? dz / d : 0, along = dx * ex + dz * ez, run = ss(1, 5, s), a = clamp(along * 7, -lerp(4.6, 8.6, run), lerp(4.4, 2.9, ss(1, 6, s)) * quick);
  let cx = (dx - ex * along) * 7, cz = (dz - ez * along) * 7; const c = Math.hypot(cx, cz), most = lerp(4.5, 9.5, run); if (c > most) { cx *= most / c; cz *= most / c; }
  const k = Math.min(1, dt * 14); m.ax += (ex * a + cx - m.ax) * k; m.az += (ez * a + cz - m.az) * k; m.vx += m.ax * dt; m.vz += m.az * dt;
  if (Math.hypot(gx - m.vx, gz - m.vz) < 0.02 && Math.hypot(m.ax, m.az) < 0.5) { m.vx = gx; m.vz = gz; m.ax = m.az = 0; }
  const turn = aim ? 9 : lerp(4.2, 5, ss(0.3, 2.5, s)) * Math.sqrt(quick); m.spin += (clamp(diff * 7, -turn, turn) - m.spin) * Math.min(1, dt * 12); m.yaw = wrap(m.yaw + m.spin * dt); return m;
}

/** What is left of the movement before: the difference to the new one, which dies away together with its speed. Works on three.js quaternions. */
const PACE = 1.6, SOFT = 150;
export class Glide {
  constructor(n) { this.n = n; this.x = new Float64Array(n * 3 + 3); this.v = new Float64Array(n * 3 + 3); this.slow = new Float64Array(n + 1).fill(1); this.on = false; this.half = 0.1; }
  // a * b^-1 as a turning vector
  static between(a, b, o, i) { let x = -a.w * b.x + a.x * b.w - a.y * b.z + a.z * b.y, y = -a.w * b.y + a.y * b.w - a.z * b.x + a.x * b.z, z = -a.w * b.z + a.z * b.w - a.x * b.y + a.y * b.x, w = a.w * b.w + a.x * b.x + a.y * b.y + a.z * b.z; if (w < 0) { x = -x; y = -y; z = -z; w = -w; } const s = Math.hypot(x, y, z), k = s < 1e-7 ? 2 : 2 * Math.atan2(s, w) / s; o[i] = x * k; o[i + 1] = y * k; o[i + 2] = z * k; }
  /** was, before: the last two poses as they were shown, h seconds apart; to, next: the first two of the new movement, k seconds apart */
  cut(was, before, h, to, next, k, half) {
    const { n, x, v } = this, A = [0, 0, 0], B = [0, 0, 0], cap = (i, most) => { const l = Math.hypot(v[i], v[i + 1], v[i + 2]); if (l > most) for (let e = 0; e < 3; e++) v[i + e] *= most / l; };
    for (let b = 0; b < n; b++) { const i = b * 3; Glide.between(was.n[b], to.n[b], x, i); A[0] = A[1] = A[2] = B[0] = B[1] = B[2] = 0; if (h > 0) Glide.between(was.n[b], before.n[b], A, 0); if (k > 0) Glide.between(next.n[b], to.n[b], B, 0); for (let e = 0; e < 3; e++) v[i + e] = (h > 0 ? A[e] / h : 0) - (k > 0 ? B[e] / k : 0); cap(i, 12); this.slow[b] = Glide.pace(x, v, i, half); }
    const i = n * 3; ['x', 'y', 'z'].forEach((e, j) => { x[i + j] = was.hips[e] - to.hips[e]; v[i + j] = (h > 0 ? (was.hips[e] - before.hips[e]) / h : 0) - (k > 0 ? (next.hips[e] - to.hips[e]) / k : 0); }); cap(i, 9); this.slow[n] = 1; this.on = true; this.half = half;
  }
  // a limb that has far to go takes longer, or it would set off with a jerk
  static pace(x, v, i, half) { const y = 2 * Math.LN2 / half, a = Math.hypot(...[0, 1, 2].map((e) => x[i + e] * y * y + 2 * v[i + e] * y)); return Math.min(PACE, Math.max(1, Math.sqrt(a / SOFT))); }
  apply(dt, p) {
    if (!this.on) return; const { n, x, v } = this; let most = 0, y = 0, e = 0; // springs back to nothing without swinging
    for (let i = 0; i < n * 3 + 3; i++) { if (i % 3 === 0) { y = 2 * Math.LN2 / (this.half * this.slow[i / 3]); e = Math.exp(-y * dt); } const j = v[i] + x[i] * y; x[i] = e * (x[i] + j * dt); v[i] = e * (v[i] - j * y * dt); const a = Math.abs(x[i]) + Math.abs(v[i]) * 0.05; if (a > most) most = a; }
    for (let b = 0; b < n; b++) { const i = b * 3, l = Math.hypot(x[i], x[i + 1], x[i + 2]); if (l < 1e-6) continue; const s = Math.sin(l / 2) / l, ax = x[i] * s, ay = x[i + 1] * s, az = x[i + 2] * s, aw = Math.cos(l / 2), q = p.n[b], { x: bx, y: by, z: bz, w: bw } = q; q.set(ax * bw + aw * bx + ay * bz - az * by, ay * bw + aw * by + az * bx - ax * bz, az * bw + aw * bz + ax * by - ay * bx, aw * bw - ax * bx - ay * by - az * bz); }
    p.hips.x += x[n * 3]; p.hips.y += x[n * 3 + 1]; p.hips.z += x[n * 3 + 2]; if (most < 0.001) this.on = false;
  }
}

export const LEAP = { stand: 2.9, run: 2.6, drop: 0 }; // how fast somebody leaves the ground
const turned = (x, z, a, o) => { const s = Math.sin(a), c = Math.cos(a); o[0] = x * c + z * s; o[1] = z * c - x * s; return o; };

/** T, rig, mot: as in character.js, c the person, st its state. plain(pose, dt): standing, walking sideways, limping: what is not searched. findPhase(): the stride whose feet stand most like now. sound(speed): a step. */
export function createWalker({ T, c, st, rig, mot, sex, style, plain, findPhase, step }) {
  const I = rig.idx, FEET = [I.footL, I.footR], pose = () => ({ n: Array.from({ length: rig.N }, () => new T.Quaternion()), hips: new T.Vector3() }), copy = (a, b) => { for (let i = 0; i < rig.N; i++) a.n[i].copy(b.n[i]); a.hips.copy(b.hips); };
  let shown = [pose(), pose()]; const a = pose(), b = pose(), glide = new Glide(rig.N), q = new Float64Array(WIDE), R = [0, 0, 0], D = [0, 0], E = [0, 0], qy = new T.Quaternion(), Y = new T.Vector3(0, 1, 0), way = new T.Vector3(), to = new T.Vector3(), pole = new T.Vector3(), m = {}, downT = [0, 0];
  let born = false, h = 0, wait = 0, wasX = 0, wasZ = 0, settle = 0, fresh = 0;
  // off: how far the body is from c.position, and turned away from c.heading: recorded steps do not go exactly where the player wants
  const w = { book: null, source: 'plain', spot: { take: 0, f: 0 }, leap: null, off: { x: 0, z: 0, yaw: 0 }, carry: [true, true], settling: () => w.source === 'match' && settle < 0.12, glide, cost: 0, found: 0, shown };

  // a moment in the space of its root, perhaps with longer or shorter strides
  function at(t, f, k, out) {
    mot.frame(t.clip, f, out, t.mirror); w.book.root(t, f, R); qy.setFromAxisAngle(Y, -R[2]); out.hips.x -= R[0] * mot.scale; out.hips.z -= R[1] * mot.scale; out.hips.applyQuaternion(qy); out.n[0].premultiply(qy); k *= t.stretch; if (Math.abs(k - 1) < 0.02) return out;
    w.book.drift(t, f, D); const l = Math.hypot(D[0], D[1]) || 1; way.set(D[0] / l, 0, D[1] / l); rig.fk(out); const { P } = rig;
    for (const s of ['L', 'R']) { const u = I['thigh' + s], e = I['calf' + s], j = I['foot' + s]; to.copy(P[j]).sub(out.hips); to.copy(P[j]).addScaledVector(way, to.dot(way) * (k - 1)); pole.copy(P[u]).add(P[j]).multiplyScalar(-0.5).add(P[e]).addScaledVector(fwd.set(0, 0, 1).applyQuaternion(rig.D[0]), 0.12); rig.reach(u, e, j, to, pole, 1, out); }
    return out;
  }
  const fwd = new T.Vector3();

  // how much faster than recorded a moment is played: half of it in the steps' number, half in their length
  function pace(t, f) { const turn = w.book.drift(t, f, E), v = Math.hypot(E[0], E[1]) * mot.scale, s = c.speed, ratio = v > 0.5 && s > 0.5 ? clamp(s / v, 0.72, 1.4) : 1; return { turn, v, ratio, rate: Math.sqrt(ratio) }; }
  function matched(dt, p, motor, gx, gz, goal, quick, isNew) {
    const { book, off, spot } = w, scale = mot.scale, hero = c.paces.run > 4; wait -= dt; let now = book.takes[sex][w.spot.take];
    const sudden = hero && Math.hypot(gx - wasX, gz - wasZ) > 0.5, end = !isNew && spot.f + 2 >= book.frames(now); // the street follows a moment later, not all in the same picture
    if (isNew || sudden || end || wait <= 0) {
      wasX = gx; wasZ = gz; wait = ((c.distance ?? 0) < 30 ? 0.1 : 0.25) * (hero ? 1 : 1.6 + Math.random()); const body = c.heading + off.yaw;
      const feet = FEET.map((k) => rig.P[k].toArray()); q.fill(0);
      if (!isNew) book.moment(sex, spot, q); else if (h > 0) { // so far something else was played: measured on the body
        turned(motor.vx, motor.vz, -body, D); rig.fk(shown[1]); const old = [...FEET, 0].map((k) => rig.P[k].toArray()); rig.fk(shown[0]); [...FEET, 0].forEach((k, j) => { const x = rig.P[k].toArray(); q[6 + j * 3] = ((x[0] - old[j][0]) / h + D[0]) / scale; q[7 + j * 3] = (x[1] - old[j][1]) / h / scale; q[8 + j * 3] = ((x[2] - old[j][2]) / h + D[1]) / scale; }); }
      feet.forEach((x, j) => { for (let e = 0; e < 3; e++) q[j * 3 + e] = x[e] / scale; });
      let x = -off.x * 0.7, z = -off.z * 0.7, k = 0; Object.assign(m, motor); // the way ahead, as seen from the body
      for (let i = 1; i <= AHEAD[2] / 2; i++) { drive(m, gx, gz, goal, quick, false, 2 / 30); x += m.vx * 2 / 30; z += m.vz * 2 / 30; if (i * 2 === AHEAD[k]) { turned(x, z, -body, D); q[15 + k * 2] = D[0] / scale; q[16 + k * 2] = D[1] / scale; q[21 + k * 2] = Math.sin(m.yaw - body); q[22 + k * 2] = Math.cos(m.yaw - body); k++; } }
      const straight = !isNew && (gx || gz) && Math.hypot(gx - motor.vx, gz - motor.vz) < 0.25 && Math.abs(st.goalTurn) < 0.12 && Math.abs(off.yaw) < 0.25, to = book.find(sex, q, style, !isNew && !end ? spot : null, straight); w.cost = book.cost;
      if (isNew || to.take !== spot.take || Math.abs(to.f - spot.f) > 4) { now = book.takes[sex][to.take]; const k = pace(now, to.f), l = pace(now, to.f + 0.5); at(now, to.f, k.ratio / k.rate, a); at(now, to.f + 0.5, l.ratio / l.rate, b); glide.cut(shown[0], shown[1], h, a, b, 0.5 / 30 / now.rate / k.rate, c.speed > 3 ? 0.075 : 0.1); spot.take = to.take; spot.f = to.f; w.found++; }
    }
    const { turn, v, ratio, rate } = pace(now, spot.f), s = c.speed, vx = E[0] * scale, vz = E[1] * scale; spot.f = Math.min(spot.f + dt * 30 * now.rate * rate, book.frames(now));
    // the body goes as recorded; the difference to what is wanted melts away under the steps
    turned(vx * ratio, vz * ratio, c.heading + off.yaw + turn * rate * dt * 0.5, D); let x = off.x + (D[0] - motor.vx) * dt, z = off.z + (D[1] - motor.vz) * dt, l = Math.hypot(x, z); if (l > 0) { const most = lerp(0.16, 0.3, ss(1, 6, s)), k = Math.min(most, l - Math.min(l * (1 - Math.exp(-dt * 5)), (0.35 * s + 0.12) * dt)) / l; x *= k; z *= k; } off.x = x; off.z = z;
    off.yaw = clamp(wrap(off.yaw + (turn * rate - motor.spin) * dt) * Math.exp(-dt * 4.5), -1, 1); at(now, spot.f, ratio / rate, p);
    for (const k of [0, 1]) { const on = book.down(now, spot.f, k); downT[k] += dt; if (on && !w.carry[k] && downT[k] > 0.16 && s > 0.2 && c.grounded) { step(s); downT[k] = 0; } w.carry[k] = on; } // steps are heard when a foot comes to carry
    const calm = !gx && !gz && s < 0.06 && Math.abs(st.goalTurn) < 0.25; settle = calm && ((v < 0.15 && Math.abs(turn) < 0.4) || settle > 0) ? settle + dt : 0;
  }

  /** Begins a jump: the recorded one that starts most like the person stands now. f: how far into it, for somebody who already falls */
  w.jump = (kind, falls = false) => { const feet = FEET.map((k) => rig.P[k].clone()); let best = null, low = 1e9;
    for (const l of w.book.leaps) { if (l.kind !== kind) continue; const [from, end] = kind === 'run' ? [l.up - 7, l.up - 3] : kind === 'stand' ? [l.up - 11, l.up - 9] : [l.up, l.up + 1]; for (let f = Math.max(0, from); f <= end; f++) { at(l, f, 1, a); rig.fk(a); let d = (l.up - f) * 0.004; FEET.forEach((k, j) => { const p = rig.P[k], g = feet[j]; d += (p.x - g.x) ** 2 + ((p.y - g.y) * 1.5) ** 2 + (p.z - g.z) ** 2; }); if (d < low) { low = d; best = { l, f }; } } }
    if (best && falls) best.f = lerp(best.l.up, best.l.down, 0.4); w.leap = best; rig.fk(rig.pose); };
  /** On the ground: true at the moment when the feet leave it */
  w.crouch = (dt) => { const p = w.leap; if (!p || !c.grounded) return false; p.f += dt * 30 * (p.l.kind === 'stand' && p.f < p.l.up ? 1.35 : 1); if (p.f >= p.l.up && p.f < p.l.down) { p.f = p.l.up; return true; } return false; };
  /** In the air: the flight of the recording is as long as the real one. left: seconds to the ground */
  w.fly = (dt, left) => { const p = w.leap; if (!p) return; const e = p.l.down - 0.01; if (left > dt) p.f += Math.min((e - p.f) * dt / left, dt * 45); else p.f = e; };
  w.landed = () => { if (w.leap) w.leap.f = w.leap.l.down; };
  function leaping(p) { const { l, f } = w.leap, s = c.speed; w.book.drift(l, f, E); const v = Math.hypot(E[0], E[1]) * mot.scale; at(l, f, v > 0.5 && s > 0.5 ? clamp(s / v, 0.7, 1.7) : 1, p); if (f > l.up && f < l.down) { const t = (f - l.up) / 30; p.hips.y -= 4.905 * t * ((l.down - l.up) / 30 - t) * mot.scale; } // the height is the game's
    for (const k of [0, 1]) w.carry[k] = c.grounded && w.book.down(l, f, k); const after = f - l.down; if ((c.grounded && after > (s > 0.5 || Math.abs(st.goalTurn) > 0.5 ? 5 : 16)) || f + 1 >= w.book.frames(l)) w.leap = null; }

  /** Another movement begins: the next pose is reached from p (as it was, and h seconds before it) without a jump. half: seconds until half of the difference is gone */
  w.from = (p, half, before = null, dt = 0) => { copy(shown[0], p); copy(shown[1], before || p); h = before ? dt : 0; fresh = half; };
  /** The same movement from its beginning, reached the same way */
  w.again = (half) => { fresh = half; };
  /** The pose of this moment, before breath and looks. want: 'plain', 'match' or 'leap' */
  w.pose = (dt, want, p, motor, gx, gz, goal, quick) => {
    const half = fresh, isNew = want !== w.source || half > 0; fresh = 0; if (want !== 'match' && w.source === 'match') settle = 0; if (isNew && want === 'match') settle = 0;
    if (isNew && want === 'plain' && c.speed > 0.05) findPhase(); w.source = want;
    if (want === 'match') matched(dt, p, motor, gx, gz, goal, quick, isNew);
    else { const k = Math.exp(-dt * 6); w.off.x *= k; w.off.z *= k; w.off.yaw *= k; if (want === 'leap') leaping(p); else plain(p, dt); if (isNew) glide.cut(shown[0], shown[1], h, p, p, 0, half || 0.11); }
    if (!born) { born = true; if (!half) glide.on = false; } glide.apply(dt, p); const t = shown[1]; shown[1] = shown[0]; shown[0] = t; copy(t, p); h = dt; w.shown = shown;
  };
  /** Not on their feet any more */
  w.stop = () => { w.off.x = w.off.z = w.off.yaw = 0; w.source = 'plain'; w.leap = null; glide.on = false; settle = 0; };
  return w;
}
export const styleOf = (sex, clip) => Math.max(0, WALKS[sex].findIndex((x) => x[1] === clip)) + 1;
