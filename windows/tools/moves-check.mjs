// Checks moves.json and moves.bin by decoding the file itself, and draws contact sheets of skeletons to look at.
//   node moves-check.mjs <dir with motion.json> <dir with moves.*> [clip name pattern] [dir for sheets]
// Per clip: seconds, slowest-fastest speed (m/s), turn (degrees), largest slide of a standing foot (cm), lowest foot (cm), highest standing
// foot (cm), largest kink of a joint's path between frames (cm, joint, second), largest turn of a joint in a frame (degrees, joint, second).
import fs from 'node:fs'; import path from 'node:path'; import * as T from 'three';
const [base, dir, only = '', sheets] = process.argv.slice(2), sk = JSON.parse(fs.readFileSync(path.join(base, 'motion.json'))), J = JSON.parse(fs.readFileSync(path.join(dir, 'moves.json'))), B = fs.readFileSync(path.join(dir, 'moves.bin'));
const N = sk.names.length, ix = Object.fromEntries(sk.names.map((n, i) => [n, i])), rest = sk.rest.map((a) => new T.Vector3(...a)), V = (...a) => new T.Vector3(...a), BODY = sk.names.map((n, i) => i).filter((i) => !/(thumb|index|middle|ring|pinky)/.test(sk.names[i]));
function decode(c) {
  const F = []; for (let i = 0; i < c.n; i++) {
    const h = V(...[0, 4, 8].map((k) => B.readFloatLE(c.o + i * 12 + k))), D = [], P = [], q = [];
    for (let k = 0; k < N; k++) { const o = c.o + c.n * 12 + (i * N + k) * 8, p = sk.parent[k]; q[k] = new T.Quaternion(...[0, 2, 4, 6].map((d) => B.readInt16LE(o + d) / 32767)); if (Math.abs(q[k].length() - 1) > 1e-3) throw Error('not a unit rotation'); D[k] = p < 0 ? q[k].clone() : D[p].clone().multiply(q[k]); P[k] = p < 0 ? h : rest[k].clone().sub(rest[p]).applyQuaternion(D[p]).add(P[p]); }
    const sole = {}; for (const s of ['L', 'R']) { const f = ix['foot' + s], t = ix['toe' + s], d = rest[t].clone().sub(rest[f]).setY(0).normalize(); sole[s] = { heel: V(0, -rest[f].y, 0).addScaledVector(d, -0.045).applyQuaternion(D[f]).add(P[f]), ball: V(0, -rest[t].y, 0).applyQuaternion(D[f]).add(P[t]), tip: V(0, -rest[t].y, 0).addScaledVector(d, 0.07).applyQuaternion(D[t]).add(P[t]) }; }
    const a = P[ix.thighL].clone().sub(P[ix.thighR]).normalize().add(P[ix.upperArmL].clone().sub(P[ix.upperArmR]).normalize()); F.push({ P, D, q, sole, yaw: Math.atan2(-a.z, a.x) });
  }
  return F;
}
let end = 0, total = 0;
for (const [name, c] of Object.entries(J.clips)) {
  if (c.o !== end) throw Error(name + ': gap in the file'); end = c.o + c.n * 12 + c.n * N * 8; end += (4 - end % 4) % 4; total += c.dur; if (!new RegExp(only).test(name)) continue;
  const F = decode(c), n = c.n, on = Buffer.from(c.contacts, 'base64'); if (on.length !== n) throw Error(name + ': contacts');
  let turn = 0; for (let i = 1; i < n; i++) turn += Math.atan2(Math.sin(F[i].yaw - F[i - 1].yaw), Math.cos(F[i].yaw - F[i - 1].yaw));
  const v = []; for (let i = 0; i + 6 < n; i++) v.push(Math.hypot(F[i + 6].P[0].x - F[i].P[0].x, F[i + 6].P[0].z - F[i].P[0].z) * 5);
  let slide = [0], low = 1, high = 0, short = 0;
  for (const [s, bit] of [['L', 1], ['R', 2]]) { for (const f of F) low = Math.min(low, f.sole[s].heel.y, f.sole[s].ball.y, f.sole[s].tip.y);
    for (let i = 0; i < n; i++) if (on[i] & bit) { let j = i; while (j + 1 < n && on[j + 1] & bit) j++; if (j - i < 2 && i > 0 && j < n - 1) short++;
      for (let k = i; k <= j; k++) high = Math.max(high, Math.min(F[k].sole[s].heel.y, F[k].sole[s].ball.y, F[k].sole[s].tip.y));
      // the part that is down: heel, whole sole (it may turn about any point of itself) or ball
      const down = (k) => (F[k].sole[s].heel.y < 0.012 ? 1 : 0) + (F[k].sole[s].ball.y < 0.012 ? 2 : 0);
      for (let a = i; a <= j; a++) { const d = down(a); if (!d) continue; let b = a; while (b < j && down(b + 1) === d) b++; let best = [9];
        for (const u of d === 1 ? [0] : d === 2 ? [1] : [0, 0.25, 0.5, 0.75, 1]) { let m = [0]; const p = (k) => F[k].sole[s].heel.clone().lerp(F[k].sole[s].ball, u); for (let x = a; x <= b; x++) for (let y = x + 1; y <= b; y++) { const e = p(x).sub(p(y)).setY(0).length(); if (e > m[0]) m = [e, `${s}${d}`, x / 30]; } if (m[0] < best[0]) best = m; }
        if (best[0] > slide[0]) slide = best; a = b; } i = j; } }
  let kink = [0], spin = [0]; for (let i = 1; i < n; i++) for (const k of BODY) { if (i < n - 1) { const d = F[i + 1].P[k].clone().add(F[i - 1].P[k]).addScaledVector(F[i].P[k], -2).length(); if (d > kink[0]) kink = [d, sk.names[k], i / 30]; } const a = 2 * Math.acos(Math.min(1, Math.abs(F[i].q[k].dot(F[i - 1].q[k])))); if (a > spin[0]) spin = [a, sk.names[k], i / 30]; }
  const at = ([, a, t]) => (a ? ` ${a}@${t.toFixed(1)}` : ''), bad = [slide[0] > 0.02 && 'SLIDE', low < -0.012 && 'LOW', high > 0.02 && 'HIGH', kink[0] > 0.16 && 'KINK', spin[0] > 0.8 && 'SPIN', short && 'SHORT'].filter(Boolean).join(' ');
  console.log(name.padEnd(17), c.sex, c.dur.toFixed(1).padStart(5), `${Math.min(...v).toFixed(1)}-${Math.max(...v).toFixed(1)}`.padStart(8), (turn * 57.3).toFixed(0).padStart(5), '| slide', (slide[0] * 100).toFixed(1) + at(slide), '| low', (low * 100).toFixed(1), 'high', (high * 100).toFixed(1), '| kink', (kink[0] * 100).toFixed(1) + at(kink), '| spin', (spin[0] * 57.3).toFixed(0) + at(spin), bad);
  if (sheets) await sheet(path.join(sheets, name + '.png'), `${name}  ${c.src}  [${c.tags}]  ${bad}`, F, on);
}
if (end !== B.length) throw Error('file length'); console.log(Object.keys(J.clips).length, 'clips', (total / 60).toFixed(1), 'min', (B.length / 1e6).toFixed(2), 'MB');

// side view of 10 poses a second (left blue, right orange, blocks under the floor: standing foot), top right the way walked
async function sheet(file, title, F, on) {
  const { default: sharp } = await import('sharp'), W = 1500, px = 150, step = 74, s = px / 1.85, per = Math.floor(W / step), idx = F.map((_, i) => i).filter((i) => i % 3 === 0); let y = 16, g = `<text x="6" y="13" font-size="13">${title}</text>`;
  const LR = (c) => (c === 'L' ? '#1769d0' : '#d2461e'), bones = [['hips', 'spine2', '#444', 9], ['spine2', 'neck', '#444', 8], ['neck', 'head', '#444', 6], ...['L', 'R'].flatMap((c) => [['clavicle', 'upperArm', 5], ['upperArm', 'foreArm', 5], ['foreArm', 'hand', 4], ['hand', 'middle2', 3], ['hips', 'thigh', 6], ['thigh', 'calf', 7], ['calf', 'foot', 6]].map(([a, b, w]) => [a === 'hips' ? a : a + c, b + c, LR(c), w]))];
  for (let l = 0; l * per < idx.length; l++) { const floor = y + px * 1.02; g += `<line x1="0" x2="${W}" y1="${floor}" y2="${floor}" stroke="#aaa"/>`;
    idx.slice(l * per, (l + 1) * per).forEach((i, k) => { const f = F[i], cx = (k + 0.5) * step, a = f.yaw + Math.PI / 2, X = (p) => (cx - ((p.x - f.P[0].x) * Math.cos(a) - (p.z - f.P[0].z) * Math.sin(a)) * s).toFixed(1), Y = (p) => (floor - p.y * s).toFixed(1), deep = (p) => (p.x - f.P[0].x) * Math.sin(a) + (p.z - f.P[0].z) * Math.cos(a);
      for (const [p, q, c, w] of bones.map(([a, b, c, w]) => [f.P[ix[a]], f.P[ix[b]], c, w]).sort((u, v) => deep(u[0]) + deep(u[1]) - deep(v[0]) - deep(v[1]))) g += `<line x1="${X(p)}" y1="${Y(p)}" x2="${X(q)}" y2="${Y(q)}" stroke="${c}" stroke-width="${w}" stroke-linecap="round" opacity=".85"/>`;
      const h = f.P[ix.head], e = h.clone().add(V(0, 0, 0.14).applyQuaternion(f.D[ix.head])); g += `<circle cx="${X(h)}" cy="${Y(h) - 6}" r="8" fill="#444"/><line x1="${X(h)}" y1="${Y(h) - 6}" x2="${X(e)}" y2="${Y(e) - 6}" stroke="#0a0" stroke-width="3"/>`;
      for (const [c, d, b] of [['L', -12, 1], ['R', 2, 2]]) { const o = f.sole[c]; g += `<polyline points="${[f.P[ix['foot' + c]], o.heel, o.ball, o.tip].map((p) => X(p) + ',' + Y(p)).join(' ')}" fill="none" stroke="${LR(c)}" stroke-width="2.5"/>`; if (on[i] & b) g += `<rect x="${cx + d}" y="${floor + 3}" width="10" height="5" fill="${LR(c)}"/>`; }
      g += `<text x="${cx - 10}" y="${floor + 18}" font-size="9" fill="#555">${(i / 30).toFixed(1)}</text>`; }); y += px * 1.02 + 22; }
  const xs = F.map((f) => f.P[0].x), zs = F.map((f) => f.P[0].z), x0 = Math.min(...xs), x1 = Math.max(...xs), z0 = Math.min(...zs), z1 = Math.max(...zs), k = Math.min(80 / Math.max(0.4, x1 - x0), 110 / Math.max(0.4, z1 - z0)), pt = (p) => `${(W - 50 - (p.x - (x0 + x1) / 2) * k).toFixed(1)},${(y - 80 - (p.z - (z0 + z1) / 2) * k).toFixed(1)}`;
  g += `<rect x="${W - 98}" y="${y - 142}" width="96" height="124" fill="#fff" opacity=".6" stroke="#ccc"/><polyline points="${F.map((f) => pt(f.P[0])).join(' ')}" fill="none" stroke="#080" stroke-width="2"/><circle cx="${pt(F[0].P[0]).split(',')[0]}" cy="${pt(F[0].P[0]).split(',')[1]}" r="4" fill="#080"/>`;
  await sharp(Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${Math.ceil(y + 4)}" font-family="DejaVu Sans"><rect width="100%" height="100%" fill="#fff"/>${g}</svg>`)).png().toFile(file);
}
