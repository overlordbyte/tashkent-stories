// Checks acts.* or jumps.* by decoding the written file, and says what its fields mean.
//   node acts-check.mjs <dir with motion.json> <path to acts or jumps, no ending> [clip name pattern]
// acts.json, per clip: o, n, dur, sex (m/f), tags, src, loop (last frame = first frame; play it round), seat (height of the hips when seated,
//   metres). The person faces +Z, hips of the first frame at x = z = 0.
// jumps.json: also contacts (base64, a byte a frame: 1 left, 2 right foot carries); for "jump": takeoff (last frame with a sole on the ground), touch
//   (first frame with a sole on it again), lead (foot last on the ground: l, r, both), first (foot that lands first), apex (frame), rise (metres
//   the hips go up from takeoff to apex), top (height of the hips then), dist (metres the hips travel in the air), drop (metres from the ledge to
//   the ground); levels (heights of the ground in the clip) and stands ([from frame, to frame, foot, height, x, z of the ankle]) where the ground is
//   not level; anchor "end": the last frame, not the first, is at x = z = 0 facing +Z; rate: sped up so many times.
// Printed: seconds; largest slide of a foot that carries (cm); lowest sole; lowest other joint less its thickness (cm); largest kink of a joint's path
// (cm) and turn (degrees) in a frame; distance of the first and the last pose from plain standing (cm a joint, seated clips from the first of them);
// seam of a loop (cm); pull in the air (m/s2, should be near 9.8, from the arc of the hips).
import fs from 'node:fs'; import * as T from 'three';
const [base, file, only = ''] = process.argv.slice(2), sk = JSON.parse(fs.readFileSync(base + '/motion.json')), J = JSON.parse(fs.readFileSync(file + '.json')), B = fs.readFileSync(file + '.bin');
const N = sk.names.length, ix = Object.fromEntries(sk.names.map((n, i) => [n, i])), V = (...a) => new T.Vector3(...a), rest = sk.rest.map((a) => V(...a)), BODY = sk.names.map((_, i) => i).filter((i) => !/(thumb|index|middle|ring|pinky)/.test(sk.names[i])), HAND = sk.names.map((_, i) => i).filter((i) => /[a-z]3[LR]$/.test(sk.names[i]));
export function decode(B, c) {
  return Array.from({ length: c.n }, (_, i) => {
    const h = V(...[0, 4, 8].map((k) => B.readFloatLE(c.o + i * 12 + k))), D = [], P = [], q = [];
    for (let k = 0; k < N; k++) { const o = c.o + c.n * 12 + (i * N + k) * 8, p = sk.parent[k]; q[k] = new T.Quaternion(...[0, 2, 4, 6].map((d) => B.readInt16LE(o + d) / 32767)); if (Math.abs(q[k].length() - 1) > 1e-3) throw Error('not a unit rotation'); D[k] = p < 0 ? q[k].clone() : D[p].clone().multiply(q[k]); P[k] = p < 0 ? h : rest[k].clone().sub(rest[p]).applyQuaternion(D[p]).add(P[p]); }
    const sole = {}; for (const s of ['L', 'R']) { const f = ix['foot' + s], t = ix['toe' + s], d = rest[t].clone().sub(rest[f]).setY(0).normalize(); sole[s] = { heel: V(0, -rest[f].y, 0).addScaledVector(d, -0.045).applyQuaternion(D[f]).add(P[f]), ball: V(0, -rest[t].y, 0).applyQuaternion(D[f]).add(P[t]), tip: V(0, -rest[t].y, 0).addScaledVector(d, 0.07).applyQuaternion(D[t]).add(P[t]) }; }
    const a = P[ix.thighL].clone().sub(P[ix.thighR]).normalize().add(P[ix.upperArmL].clone().sub(P[ix.upperArmR]).normalize()); return { P, D, q, sole, yaw: Math.atan2(-a.z, a.x) };
  });
}
const flat = (f) => BODY.map((k) => f.P[k].clone().sub(V(f.P[0].x, 0, f.P[0].z)).applyAxisAngle(V(0, 1, 0), -f.yaw)), dist = (a, b) => a.reduce((e, p, i) => e + p.distanceTo(b[i]), 0) / a.length * 100;
const mb = fs.readFileSync(base + '/motion.bin'), idle = (n) => flat(decode(mb, { ...sk.clips[n], n: 1, o: sk.clips[n].o }.n ? { o: sk.clips[n].o, n: sk.clips[n].n } : 0)[0]), REST = { m: idle('idle'), f: idle('fIdle'), x: idle('idle') };
const THICK = { hips: 0.1, spine1: 0.1, spine2: 0.11, calfL: 0.055, calfR: 0.055, foreArmL: 0.045, foreArmR: 0.045, handL: 0.03, handR: 0.03 };
let end = 0, seat = {}, count = 0;
for (const [name, c] of Object.entries(J.clips)) {
  if (c.o !== end) throw Error(name + ': gap in the file'); end = c.o + c.n * 12 + c.n * N * 8; end += (4 - end % 4) % 4; count++; if (!new RegExp(only).test(name)) continue;
  const F = decode(B, c), n = c.n, con = c.contacts && Buffer.from(c.contacts, 'base64'), ground = (i, s) => (c.stands ?? []).find(([a, b, f]) => f === s.toLowerCase() && i >= a && i <= b)?.[3] ?? 0; if (con && con.length !== n) throw Error(name + ': contacts');
  let slide = [0, 0], low = 9, body = [9, '', 0], kink = [0, '', 0], spin = [0, '', 0];
  F.forEach((f, i) => { for (const s of ['L', 'R']) { const y = Math.min(f.sole[s].heel.y, f.sole[s].ball.y, f.sole[s].tip.y) - ground(i, s); low = Math.min(low, y); } for (const [b, r] of Object.entries(THICK)) { const y = f.P[ix[b]].y - r; if (y < body[0]) body = [y, b, i / 30]; } const y = V(0, 0.08, 0).applyQuaternion(f.D[ix.head]).add(f.P[ix.head]).y - 0.09; if (y < body[0]) body = [y, 'head', i / 30]; for (const k of HAND) if (f.P[k].y < body[0]) body = [f.P[k].y, sk.names[k], i / 30]; });
  for (const [s, bit] of [['L', 1], ['R', 2]]) { // the part that is down: heel, ball or the whole sole, which may turn about any point of itself
    const down = (i) => (con && !(con[i] & bit) ? 0 : ['heel', 'ball'].reduce((a, p, k) => a + (F[i].sole[s][p].y - ground(i, s) < 0.012 ? k + 1 : 0), 0));
    for (let a = 0, b; a < n; a = b + 1) { b = a; const d = down(a); while (b < n - 1 && down(b + 1) === d) b++; if (!d) continue; let best = [9];
      for (const u of d === 1 ? [0] : d === 2 ? [1] : [0, 0.25, 0.5, 0.75, 1]) { const p = F.slice(a, b + 1).map((f) => f.sole[s].heel.clone().lerp(f.sole[s].ball, u).setY(0)); let m = [0, 0]; p.forEach((x, i) => { for (let j = i + 1; j < p.length; j++) { const e = x.distanceTo(p[j]); if (e > m[0]) m = [e, (a + i) / 30]; } }); if (m[0] < best[0]) best = m; } if (best[0] > slide[0]) slide = best; } }
  for (let i = 1; i < n; i++) for (const k of BODY) { if (i < n - 1) { const d = F[i + 1].P[k].clone().add(F[i - 1].P[k]).addScaledVector(F[i].P[k], -2).length(); if (d > kink[0]) kink = [d, sk.names[k], i / 30]; } const a = 2 * Math.acos(Math.min(1, Math.abs(F[i].q[k].dot(F[i - 1].q[k])))); if (a > spin[0]) spin = [a, sk.names[k], i / 30]; }
  if (c.tags[0] === 'sitchair') seat[c.sex] ??= flat(F[0]); const R = c.tags[0] === 'sitchair' ? seat[c.sex] : REST[c.sex], ends = [F[0], F.at(-1)].map((f) => dist(flat(f), R).toFixed(1)).join('/');
  let g = ''; if (c.takeoff !== undefined && c.touch - c.takeoff > 5) { const a = c.takeoff + 1, b = c.touch - 1, m = b - a, y = (i) => F[i].P[0].y; let sx = 0, w = 0; for (let i = a; i <= b; i++) { const t = (i - a) / m, u = t * (1 - t); sx += u * (y(i) - y(a) - (y(b) - y(a)) * t); w += u * u; } g = 'pull ' + (2 * sx / w / (m / 30) ** 2).toFixed(1); }
  const seam = c.loop ? 'seam ' + dist(flat(F[0]), flat(F.at(-1))).toFixed(2) + ' ' + (100 * Math.hypot(F[0].P[0].x - F.at(-1).P[0].x, F[0].P[0].z - F.at(-1).P[0].z)).toFixed(2) + ' step ' + dist(flat(F.at(-2)), flat(F[1])).toFixed(1) : '', at = ([v, k, t], u) => `${(v * u).toFixed(1)} ${k}@${t.toFixed(1)}`;
  const bad = [slide[0] > 0.02 && 'SLIDE', low < -0.012 && 'LOW', body[0] < -0.03 && 'BODY', kink[0] > 0.14 && 'KINK', spin[0] > 0.8 && 'SPIN', Math.abs(F[c.anchor ? n - 1 : 0].yaw) > 0.12 && 'FACING ' + (F[c.anchor ? n - 1 : 0].yaw * 57.3).toFixed(0)].filter(Boolean).join(' ');
  console.log(name.padEnd(13), c.sex, c.dur.toFixed(1).padStart(4), '| slide', (slide[0] * 100).toFixed(1) + '@' + slide[1].toFixed(1), '| low', (low * 100).toFixed(1), 'body', at(body, 100), '| kink', at(kink, 100), 'spin', at(spin, 57.3), '| ends', ends, seam, g, bad);
}
if (end !== B.length) throw Error('file length'); console.log(count, 'clips', (B.length / 1e6).toFixed(2), 'MB');
