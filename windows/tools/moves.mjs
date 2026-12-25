// Writes public/city/character/moves.json and moves.bin: recorded walking, running, starting, stopping and turning for motion matching.
// Unlike motion.bin the way travelled and the turn of the body stay in the hips: each clip lives in one fixed space, metres, +Y up,
// floor at 0, first frame at x = z = 0 facing +Z. Layout per clip at byte `o`, `n` frames: n*3 float32 hips, n*52*4 int16 quaternions.
// Sources: Microsoft Rocketbox FBX (MIT) and the CMU motion capture database as BVH (free for any use).
//   node moves.mjs <rocketbox/Assets> <cmu-mocap/data> <dir with motion.json/.bin> <outDir> [clip name pattern, for trying things out]
import fs from 'node:fs'; import path from 'node:path'; import { pathToFileURL } from 'node:url';
import * as T from 'three'; import { FBXLoader } from 'three/addons/loaders/FBXLoader.js';
globalThis.window = globalThis.self = globalThis;
globalThis.document ??= { createElementNS: () => ({ addEventListener() {}, removeEventListener() {}, set src(v) {} }) };

const SIDES = ['L', 'R'], FPS = 30, V = (x = 0, y = 0, z = 0) => new T.Vector3(x, y, z), Q = () => new T.Quaternion(), UP = V(0, 1, 0);
const clamp = (x, a, b) => Math.min(b, Math.max(a, x)), ease = (x) => { x = clamp(x, 0, 1); return x * x * (3 - 2 * x); };
export const S = {}; // the skeleton: names, parent, rest, ix, N, idle hand

export function skeleton(dir) {
  const j = JSON.parse(fs.readFileSync(path.join(dir, 'motion.json'))), b = fs.readFileSync(path.join(dir, 'motion.bin')), c = j.clips.idle;
  S.names = j.names; S.parent = j.parent; S.N = j.names.length; S.ix = Object.fromEntries(j.names.map((n, i) => [n, i])); S.rest = j.rest.map((a) => V(...a));
  S.off = S.rest.map((r, i) => (i ? r.clone().sub(S.rest[S.parent[i]]) : V()));
  S.idle = S.names.map((_, k) => { const o = c.o + c.n * 12 + k * 8; return new T.Quaternion(...[0, 2, 4, 6].map((d) => b.readInt16LE(o + d) / 32767)).normalize(); });
  // points of the sole in the frames of the foot and toe bones; the soles stand at y = 0 in the rest pose
  S.sole = {};
  for (const s of ['L', 'R']) {
    const f = S.rest[S.ix['foot' + s]], t = S.rest[S.ix['toe' + s]], d = t.clone().sub(f).setY(0).normalize();
    S.sole[s] = { heel: V(0, -f.y, 0).addScaledVector(d, -0.045), ball: V(0, -t.y, 0), tip: V(0, -t.y, 0).addScaledVector(d, 0.07), dir: d };
  }
  S.leg = ['L', 'R'].map((s) => S.off[S.ix['calf' + s]].length() + S.off[S.ix['foot' + s]].length()).reduce((a, b) => a + b) / 2;
}

// ---- a motion is {h: hips positions, q: local rotations [frame][bone]} at 30 frames a second ----
export function fk(m, i) {
  const D = [], P = [];
  for (let k = 0; k < S.N; k++) { const p = S.parent[k]; if (p < 0) { D[k] = m.q[i][k].clone(); P[k] = m.h[i].clone(); } else { D[k] = D[p].clone().multiply(m.q[i][k]); P[k] = S.off[k].clone().applyQuaternion(D[p]).add(P[p]); } }
  return { D, P };
}
const yawOf = (q) => { const f = V(0, 0, 1).applyQuaternion(q); return Math.atan2(f.x, f.z); };
const ry = (a) => Q().setFromAxisAngle(UP, a);
export function facing(P) { const { ix } = S, a = P[ix.thighL].clone().sub(P[ix.thighR]).normalize().add(P[ix.upperArmL].clone().sub(P[ix.upperArmR]).normalize()); return Math.atan2(-a.z, a.x); }
const slice = (m, a, b) => ({ ...m, ...(m.on && { on: { L: m.on.L.slice(a, b), R: m.on.R.slice(a, b) } }), h: m.h.slice(a, b).map((v) => v.clone()), q: m.q.slice(a, b).map((f) => f.map((x) => x.clone())) });

// ---- filters ----
// 2nd order Butterworth low-pass run forwards and backwards, so nothing is delayed
function lowpass(x, fc, fs) {
  const w = Math.tan(Math.PI * fc / fs), r = Math.SQRT2, n = 1 / (1 + r * w + w * w), b = w * w * n, a1 = 2 * (w * w - 1) * n, a2 = (1 - r * w + w * w) * n, pad = Math.min(x.length - 1, Math.ceil(fs / fc * 2));
  let y = []; for (let i = pad; i > 0; i--) y.push(2 * x[0] - x[i]); y.push(...x); for (let i = 1; i <= pad; i++) y.push(2 * x.at(-1) - x[x.length - 1 - i]);
  for (let k = 0; k < 2; k++) { let x1 = y[0], x2 = y[0], y1 = y[0], y2 = y[0]; y = y.map((v) => { const o = b * (v + 2 * x1 + x2) - a1 * y1 - a2 * y2; x2 = x1; x1 = v; y2 = y1; y1 = o; return o; }); y.reverse(); }
  return y.slice(pad, pad + x.length);
}
// single wild samples: whatever is far from the median of its neighbours takes the median
function despike(x, lim) { const y = x.slice(); let c = 0; for (let i = 0; i < x.length; i++) { const a = []; for (let k = -4; k <= 4; k++) a.push(x[clamp(i + k, 0, x.length - 1)]); a.sort((p, q) => p - q); if (Math.abs(x[i] - a[4]) > lim) { y[i] = a[4]; c++; } } despike.count += c; return y; }
despike.count = 0;
const smooth = (x, sec) => (x.length < 4 ? x : lowpass(x, 0.35 / sec, FPS));

// ---- CMU ----
const PLAIN = { // plain walks and runs of the actors used
  '09': ['09_01', '09_05', '09_09'], 16: ['16_15', '16_31', '16_47', '16_35', '16_45'], 35: ['35_01', '35_10', '35_17', '35_24'], 38: ['38_01', '38_02'], 69: ['69_01', '69_02', '69_03', '69_04'], 78: ['78_06', '78_12'],
  82: ['82_08', '82_09', '82_11', '82_12'], 83: ['83_36', '83_37', '83_38', '83_39'], 91: ['91_02', '91_29', '91_31', '91_34'], 104: ['104_19', '104_02', '104_37', '104_48'], 127: ['127_06', '127_07', '127_08'], 128: ['128_02', '128_03', '128_05'],
  133: ['133_21', '133_22', '133_23'], 141: ['141_19', '141_25', '141_01', '141_02'], 143: ['143_32', '143_01', '143_42'],
};
const LIMB = ['L', 'R'].flatMap((s) => [['upperArm', 'foreArm'], ['foreArm', 'hand'], ['hand', 'middle1'], ['thigh', 'calf'], ['calf', 'foot']].map((p) => p.map((n) => n + s)));
const HUMAN = { hips: 'Hips', spine: 'LowerBack', spine1: 'Spine', spine2: 'Spine1', neck: 'Neck1', head: 'Head' };
for (const [s, L] of [['L', 'Left'], ['R', 'Right']]) Object.assign(HUMAN, { ['clavicle' + s]: L + 'Shoulder', ['upperArm' + s]: L + 'Arm', ['foreArm' + s]: L + 'ForeArm', ['hand' + s]: L + 'Hand', ['middle1' + s]: L + 'HandIndex1', ['thigh' + s]: L + 'UpLeg', ['calf' + s]: L + 'Leg', ['foot' + s]: L + 'Foot', ['toe' + s]: L + 'ToeBase' });

function readBvh(file) {
  const [h, m] = fs.readFileSync(file, 'latin1').split('MOTION'), tk = h.split(/\s+/), J = [], st = []; let cur = null;
  for (let i = 0; i < tk.length; i++) {
    const k = tk[i];
    if (k === 'ROOT' || k === 'JOINT') { cur = { name: tk[i + 1], parent: st.at(-1) ?? null, ch: [] }; J.push(cur); } else if (k === 'End') cur = { end: 1 };
    else if (k === '{') st.push(cur); else if (k === '}') st.pop(); else if (k === 'OFFSET') cur.off = V(+tk[i + 1], +tk[i + 2], +tk[i + 3]); else if (k === 'CHANNELS' && !cur.end) cur.ch = tk.slice(i + 2, i + 2 + +tk[i + 1]);
  }
  const L = m.split('\n').map((s) => s.trim()).filter(Boolean), dt = +L[1].split(':')[1], F = L.slice(2).map((l) => l.split(/\s+/).map(Number));
  J.forEach((j) => { j.rest = j.parent ? j.parent.rest.clone().add(j.off) : V(); });
  return { J, dt, F };
}

// seconds t0..t1 of a recording, cleaned, on our skeleton
// `up`: seconds in which the person stands upright, when that is not most of the recording: the head is judged from there
export function cmu(file, t0 = 0, t1 = 1e9, up) {
  const m = retarget(file); if (up) m.up = up.map((t) => Math.round(t * FPS)); calibrate(m, legs(file)); wrists(m); // from the whole recording, then cut
  return { ...m, ...slice(m, Math.round(t0 * FPS), Math.round(t1 * FPS) + 1) };
}
function retarget(file) {
  const { J, dt, F } = readBvh(file), by = Object.fromEntries(J.map((j) => [j.name, j])), fs0 = RATE[path.basename(file).split('_')[0]] ?? 1 / dt, { names, N, ix, parent } = S;
  const fr = F.slice(1), nf = fr.length; // frame 0 is a T-pose
  const ax = { X: V(1), Y: V(0, 1), Z: V(0, 0, 1) }; let c = 0, pos = [[], [], []];
  for (const j of J) {
    const ch = j.ch.map((n, k) => [n, c + k]); c += j.ch.length; const comp = [[], [], [], []]; let prev = null;
    for (const f of fr) { const q = Q(); for (const [n, k] of ch) if (n.endsWith('rotation')) q.multiply(Q().setFromAxisAngle(ax[n[0]], f[k] * Math.PI / 180)); else pos['XYZ'.indexOf(n[0])].push(f[k]); if (prev && prev.dot(q) < 0) q.set(-q.x, -q.y, -q.z, -q.w); prev = q; comp[0].push(q.x); comp[1].push(q.y); comp[2].push(q.z); comp[3].push(q.w); }
    const fc = /Leg|Foot/.test(j.name) ? 11 : /Toe/.test(j.name) ? 7 : /Arm/.test(j.name) ? 9 : /Hand|Thumb/.test(j.name) ? 5 : 8;
    j.c = comp.map((x) => lowpass(despike(x, 0.05), fc, fs0));
  }
  pos = pos.map((x) => lowpass(despike(x, 0.4), 9, fs0));
  // the two rest poses hold the limbs differently: turn ours into theirs first
  const A = names.map(() => Q()), r = names.map((n) => (HUMAN[n] ? by[HUMAN[n]].rest : null)), RS = S.rest;
  for (const [p, q] of LIMB) A[ix[p]].setFromUnitVectors(RS[ix[q]].clone().sub(RS[ix[p]]).normalize(), r[ix[q]].clone().sub(r[ix[p]]).normalize());
  const leg = ['L', 'R'].map((s) => r[ix['thigh' + s]].distanceTo(r[ix['calf' + s]]) + r[ix['calf' + s]].distanceTo(r[ix['foot' + s]])).reduce((x, y) => x + y) / 2, sc = S.leg / leg;
  const mid = (P) => P[ix.thighL].clone().add(P[ix.thighR]).multiplyScalar(0.5), off = RS[0].clone().sub(mid(RS)).sub(r[0].clone().sub(mid(r)).multiplyScalar(sc));
  const m = { h: [], q: [], cmu: 1 };
  for (let t = 0; t <= nf - 1; t += fs0 / FPS) {
    const i = Math.min(nf - 1, Math.floor(t)), e = Math.min(nf - 1, i + 1), u = t - i;
    for (const j of J) { const q = new T.Quaternion(...j.c.map((x) => x[i] + (x[e] - x[i]) * u)).normalize(); j.W = j.parent ? j.parent.W.clone().multiply(q) : q; }
    const D = names.map((n, k) => (HUMAN[n] && !n.startsWith('middle') ? by[HUMAN[n]].W.clone().multiply(A[k]) : null)), l = [];
    D.forEach((d, k) => { if (d) l[k] = k ? D[parent[k]].clone().invert().multiply(d) : d.clone(); else { l[k] = S.idle[k].clone(); D[k] = D[parent[k]].clone().multiply(l[k]); } });
    m.q.push(l); m.h.push(V(...pos.map((x) => x[i] + (x[e] - x[i]) * u)).multiplyScalar(sc).add(off.clone().applyQuaternion(D[0])));
  }
  return m;
}
// Markers sit differently in every session, which bends knees, tips heads and lifts toes by a constant angle. What is known of people
// walking tells how much: the straightest knee, the usual pitch of trunk and head, a level sole where the foot stands flat.
const knee = (D, s) => { const a = D[S.ix['thigh' + s]], u = S.off[S.ix['calf' + s]].clone().applyQuaternion(a).normalize(), v = S.off[S.ix['foot' + s]].clone().applyQuaternion(D[S.ix['calf' + s]]).normalize(), f = V(0, 0, 1).applyQuaternion(a); return u.angleTo(v) * 57.3 * (v.dot(f) < u.dot(f) ? 1 : -1); };
const speed = (m) => m.h.reduce((a, h, i) => a + (i ? Math.hypot(h.x - m.h[i - 1].x, h.z - m.h[i - 1].z) : 0), 0) / m.h.length * FPS;
const pct = (a, p) => a.slice().sort((x, y) => x - y)[Math.floor(p * (a.length - 1))], median = (a) => pct(a, 0.5);
const RATE = { 77: 60, 139: 60, 141: 60, 143: 60 }; // the files all say 120, but these actors walk two strides a second then: they were shot at 60
const STAND = { 91: ['91_34', 0, 0.5], 104: ['104_06', 0, 0.5], 127: ['127_04', 0, 0.75], 128: ['128_07', 1.1, 0.75], 139: ['139_12', 0, 0.5], 141: ['141_33', 0, 0.5], 143: ['143_03', 0, 0.5] }; // [recording, second] where one stands: counts for the trunk by the third number, the runs and walks by the rest
const pitch = (q) => Math.asin(clamp(V(0, 0, 1).applyQuaternion(q).y, -1, 1)) * 57.3; // degrees up
const lean = ({ P }) => { const y = facing(P), d = P[S.ix.neck].clone().sub(P[0]); return -Math.atan2(d.x * Math.sin(y) + d.z * Math.cos(y), d.y) * 57.3; }; // of the line from hips to neck, degrees back
const TRUNK = { hips: { of: (k) => pitch(k.D[0]), stand: 4, walk: 4, run: 0 }, spine: { of: lean, stand: 0, walk: -2, run: -8 } }; // what is usual
const legCache = {};
// knee and sole errors of one actor, from plain walks and runs of the same day
function legs(file) {
  const dir = path.dirname(file), id = path.basename(file).split('_')[0], refs = PLAIN[id]; if (refs && legCache[id]) return legCache[id];
  const got = (refs ?? [path.basename(file, '.bvh')]).map((r) => {
    const m = retarget(path.join(dir, r + '.bvh')), K = m.q.map((_, i) => fk(m, i)), run = speed(m) > 1.9, o = {};
    for (const s of SIDES) {
      const f = S.ix['foot' + s], ank = K.map((k) => k.P[f]), n = K.length, sp = ank.map((p, i) => (p.distanceTo(ank[Math.min(i + 1, n - 1)]) + p.distanceTo(ank[Math.max(i - 1, 0)])) * FPS);
      const cand = sp.map((v, i) => [v, i]).filter(([v]) => v < 0.5), lowY = pct(cand.map(([, i]) => ank[i].y), 0.3), flat = cand.filter(([, i]) => ank[i].y < lowY + 0.012).map(([, i]) => K[i].D[f].clone().invert()); // the ankle low and still: the foot stands flat
      const go = K.filter((_, i) => i > 4 && i < n - 5 && m.h[i + 5].distanceTo(m.h[i - 5]) * FPS / 10 > 0.6);
      o.trunk ??= Object.fromEntries(Object.entries(TRUNK).map(([b, t]) => [b, (run ? t.run : t.walk) - median((go.length > 20 ? go : K).map(t.of))]));
      o[s] = { knee: pct((go.length > 20 ? go : K).map((k) => knee(k.D, s)), 0.08) - (run ? 17 : 8), n: flat.length, up: flat.length > 3 ? V(...['x', 'y', 'z'].map((c) => median(flat.map((q) => UP.clone().applyQuaternion(q)[c])))).normalize() : null };
    }
    return o;
  });
  const o = {}; for (const s of SIDES) o[s] = { knee: median(got.map((g) => g[s].knee)), up: got.reduce((a, g) => (g[s].up ? a.add(g[s].up) : a), V(0, 1e-6, 0)).normalize() };
  o.trunk = Object.fromEntries(Object.keys(TRUNK).map((b) => [b, median(got.map((g) => g.trunk[b]))]));
  if (STAND[id]) { const [r, t0, w] = STAND[id], m = retarget(path.join(dir, r + '.bvh')); for (const [b, t] of Object.entries(TRUNK)) o.trunk[b] = o.trunk[b] * (1 - w) + (t.stand - median(Array.from({ length: 15 }, (_, i) => t.of(fk(m, i + 1 + Math.round(t0 * FPS)))))) * w; }
  return (legCache[id] = o);
}
function calibrate(m, leg) {
  const { ix, parent, N } = S, K = m.q.map((_, i) => fk(m, i)), X = V(1), tip = (ns, deg) => { K.forEach((k, i) => { const r = Q().setFromAxisAngle(X, -deg / 57.3 * w[i]); for (const b of ns) k.D[ix[b]].multiply(r); }); };
  const w = K.map(({ P }) => (m.up ? ease((P[ix.neck].clone().sub(P[0]).normalize().y - 0.3) / 0.5) : 1)); // who gets up from the floor: right for the upright trunk only
  tip(['hips'], leg.trunk.hips); tip(['spine', 'spine1', 'spine2', 'clavicleL', 'clavicleR'], leg.trunk.spine); m.fit = { hips: +leg.trunk.hips.toFixed(0), spine: +leg.trunk.spine.toFixed(0) };
  for (const b of ['neck', 'head']) { const d = -5 - median((m.up ? K.slice(...m.up) : K).map((k) => pitch(k.D[ix[b]]))); tip([b], d); m.fit[b] = +d.toFixed(0); } // eyes ahead
  for (const s of SIDES) {
    const a = ix['thigh' + s], b = ix['calf' + s], f = K.map((k) => knee(k.D, s)), d = leg[s].knee; m.fit['knee' + s] = +d.toFixed(0); m.fit['foot' + s] = +(UP.angleTo(leg[s].up) * 57.3).toFixed(0);
    K.forEach((k, i) => { const w = d * (1 - ease((f[i] - 40) / 60)) / 57.3; for (const [j, r] of [[a, w / 2], [b, -w / 2]]) k.D[j].multiply(Q().setFromAxisAngle(X, r)); k.D[ix['foot' + s]].multiply(Q().setFromUnitVectors(UP, leg[s].up)); k.D[ix['toe' + s]].copy(k.D[ix['foot' + s]]); });
  }
  K.forEach((k, i) => { for (let j = 0; j < N; j++) if (HUMAN[S.names[j]] && !S.names[j].startsWith('middle')) m.q[i][j] = j ? k.D[parent[j]].clone().invert().multiply(k.D[j]) : k.D[j].clone(); });
  // some recordings lose a foot marker at the top of the kick and the foot flips over: no ankle bends that far, bridge those frames
  for (const s of SIDES) { const f = ix['foot' + s], n = K.length, bad = m.q.map((q) => angle(q[f], Q()) > 1.05), wide = bad.map((_, i) => bad.slice(Math.max(0, i - 3), i + 4).some(Boolean)); m.flips = (m.flips ?? 0) + runs(bad).length;
    for (const [a, b] of runs(wide)) { const p = a ? m.q[a - 1][f] : null, q = b < n - 1 ? m.q[b + 1][f] : null; for (let i = a; i <= b; i++) m.q[i][f].copy(p && q ? p.clone().slerp(q, ease((i - a + 1) / (b - a + 2))) : p ?? q ?? Q()); } }
}

// ---- Rocketbox ----
const FING = ['thumb', 'index', 'middle', 'ring', 'pinky'], CORE = { hips: 'Pelvis', spine: 'Spine', spine1: 'Spine1', spine2: 'Spine2', neck: 'Neck', head: 'Head' };
const PART = { clavicle: 'Clavicle', upperArm: 'UpperArm', foreArm: 'Forearm', hand: 'Hand', thigh: 'Thigh', calf: 'Calf', foot: 'Foot', toe: 'Toe0' };
const biped = (n) => 'Bip01_' + (CORE[n] ?? (() => { const s = n.slice(-1), r = n.slice(0, -1); return `${s}_` + (PART[r] ?? `Finger${FING.indexOf(r.slice(0, -1))}${+r.slice(-1) - 1 || ''}`); })());
const loadFbx = (f) => { const b = fs.readFileSync(f), w = console.warn; console.warn = () => {}; const o = new FBXLoader().parse(b.buffer.slice(b.byteOffset, b.byteOffset + b.length), ''); console.warn = w; return o; };
let bind = null; const rbCache = {};
export function rocketbox(dir, name) {
  if (!bind) { let sk; loadFbx(path.join(dir, 'Avatars/Adults/Male_Adult_08/Export/Male_Adult_08.fbx')).traverse((o) => { if (o.isSkinnedMesh) sk = o.skeleton; });
    bind = S.names.map((n) => { const i = sk.bones.findIndex((b) => b.name === biped(n)), q = Q(); new T.Matrix4().copy(sk.boneInverses[i]).invert().decompose(V(), q, V()); return q.invert(); }); }
  if (rbCache[name]) return slice(rbCache[name], 0, 1e9);
  const f = ['xyz', 'xy', 'static'].map((x) => path.join(dir, 'Animations/all_animations_max_motextr_' + x, name + '.max.fbx')).find(fs.existsSync); if (!f) throw Error('no ' + name);
  const o = loadFbx(f), clip = o.animations[0], mix = new T.AnimationMixer(o); mix.clipAction(clip).play();
  const B = {}; o.traverse((x) => { B[x.name] ??= x; }); const bs = S.names.map((n) => B[biped(n)]), m = { h: [], q: [] }, n = Math.round(clip.duration * FPS), at = (k) => bs[S.ix[k]].getWorldPosition(V()).multiplyScalar(0.01);
  let sc = 0;
  for (let i = 0; i <= n; i++) {
    mix.setTime(Math.min(i / FPS, clip.duration - 1e-4)); o.updateMatrixWorld(true);
    const D = bs.map((b, k) => b.getWorldQuaternion(Q()).multiply(bind[k]));
    sc ||= S.leg * 2 / ['L', 'R'].reduce((a, s) => a + at('thigh' + s).distanceTo(at('calf' + s)) + at('calf' + s).distanceTo(at('foot' + s)), 0); // women are smaller
    m.q.push(D.map((d, k) => (k ? D[S.parent[k]].clone().invert().multiply(d) : d.clone()))); m.h.push(at('hips').multiplyScalar(sc));
  }
  m.scale = sc; return slice(rbCache[name] = m, 0, 1e9);
}
const angle = (a, b) => 2 * Math.acos(Math.min(1, Math.abs(a.dot(b))));

// parts that were made to follow each other, set one after another; what is left of a step in the pose fades out
export function join(parts) {
  const out = slice(parts[0], 0, 1e9); out.gaps = [];
  for (const p0 of parts.slice(1)) {
    const p = slice(p0, 0, 1e9), e = out.q.length - 1, turn = yawOf(out.q[e][0]) - yawOf(p.q[0][0]), r = ry(turn), a = p.h[0].clone();
    p.h.forEach((h, i) => { h.sub(a).applyQuaternion(r); h.x += out.h[e].x; h.z += out.h[e].z; h.y += a.y; p.q[i][0].premultiply(r); });
    const dq = p.q[0].map((q, k) => q.clone().invert().multiply(out.q[e][k])), dy = out.h[e].y - p.h[0].y, W = Math.min(10, p.q.length - 1);
    out.gaps.push(+(Math.max(...dq.map((q) => angle(q, Q()))) * 57.3).toFixed(1));
    for (let i = 1; i < p.q.length; i++) { const w = 1 - ease(i / W); if (w > 0) { p.q[i].forEach((q, k) => q.multiply(Q().slerp(dq[k], w))); p.h[i].y += dy * w; } out.q.push(p.q[i]); out.h.push(p.h[i]); }
  }
  return out;
}

// ---- feet ----
// heel, ball and tip of both soles in the world, [frame][side]
export function soles(m) {
  return m.q.map((_, i) => { const { D, P } = fk(m, i), o = {}; for (const s of SIDES) { const f = S.ix['foot' + s], t = S.ix['toe' + s], k = S.sole[s]; o[s] = { heel: k.heel.clone().applyQuaternion(D[f]).add(P[f]), ball: k.ball.clone().applyQuaternion(D[f]).add(P[t]), tip: k.tip.clone().applyQuaternion(D[t]).add(P[t]), ankle: P[f].clone() }; const y = under(m, s, i); if (y) for (const p of ['heel', 'ball', 'tip']) o[s][p].y -= y; } return o; });
}
// height of the ground under a foot: 0, unless acts.mjs has set S.floor for a clip on stairs or ledges; the points above are measured from there
const under = (m, s, i) => (S.floor?.L.length === m.q.length ? S.floor[s][i] : 0);
// which frames a point rests on the floor: low and slow, with hysteresis; gaps of up to 2 frames closed, runs under 3 dropped
function rests(p, lim, go) { // `go` is the speed of the body: a running foot is never quite still
  const slow = (i, k) => sp[i] < lim[k] + go[i] * (k === 'onV' ? 0.2 : 0.35);
  const n = p.length, sp = p.map((v, i) => Math.min(i ? v.distanceTo(p[i - 1]) : 9, i < n - 1 ? v.distanceTo(p[i + 1]) : 9) * FPS), on = []; let c = false;
  for (let i = 0; i < n; i++) { c = c ? p[i].y < lim.offY && slow(i, 'offV') : p[i].y < lim.onY && slow(i, 'onV'); on[i] = c; }
  for (let i = n - 2; i >= 0; i--) if (!on[i] && on[i + 1] && p[i].y < lim.offY && slow(i, 'offV')) on[i] = true;
  return tidy(on);
}
function runs(on, v = true) { const r = []; for (let i = 0; i < on.length; i++) if (on[i] === v) { let j = i; while (j + 1 < on.length && on[j + 1] === v) j++; r.push([i, j]); i = j; } return r; }
function tidy(on) { const n = on.length; for (const [a, b] of runs(on, false)) if (b - a < 2 && a > 0 && b < n - 1) on.fill(true, a, b + 1); for (const [a, b] of runs(on)) if (b - a < 2 && a > 0 && b < n - 1) on.fill(false, a, b + 1); return on; }
const ROUGH = { onY: 0.045, offY: 0.07, onV: 0.55, offV: 0.9 };
const pace = (m) => m.h.map((_, i) => { const a = m.h[Math.max(0, i - 3)], b = m.h[Math.min(m.h.length - 1, i + 3)]; return Math.hypot(b.x - a.x, b.z - a.z) * FPS / Math.max(1, Math.min(m.h.length - 1, i + 3) - Math.max(0, i - 3)); });
export function contacts(m, lim = ROUGH) {
  const so = soles(m), go = pace(m), o = {};
  for (const s of SIDES) { const h = rests(so.map((f) => f[s].heel), lim, go), b = rests(so.map((f) => f[s].ball), lim, go); o[s] = { heel: h, ball: b, any: tidy(h.map((x, i) => x || b[i])) }; }
  return { so, go, ...o };
}

function level(m) { // floor at 0: the usual height of the lowest point of a resting foot
  for (let k = 0; k < 3; k++) {
    const so = soles(m), lo = so.map((f) => Math.min(...SIDES.map((s) => Math.min(f[s].heel.y, f[s].ball.y)))); let g;
    if (!k) g = lo.slice().sort((a, b) => a - b)[Math.floor(lo.length * 0.2)]; else { const c = contacts(m, ROUGH), l = []; so.forEach((f, i) => SIDES.forEach((s) => { if (c[s].any[i]) l.push(Math.min(f[s].heel.y, f[s].ball.y)); })); g = l.length ? median(l) : 0; }
    m.h.forEach((h) => { h.y -= g; });
  }
}
// moves the ankle to T, the foot keeps its attitude; the knee stays in its plane and never bends the wrong way
function legIk(m, i, s, T0) {
  const { ix } = S, a = ix['thigh' + s], b = ix['calf' + s], c = ix['foot' + s], { D, P } = fk(m, i), l1 = S.off[b].length(), l2 = S.off[c].length();
  const H = P[a], to = T0.clone().sub(H), d = clamp(to.length(), 0.09, (l1 + l2) * 0.9992), u = to.clone().normalize(), u0 = P[c].clone().sub(H).normalize();
  const fw = V(0, 0, 1).applyQuaternion(D[a]), pole = P[b].clone().sub(H); pole.addScaledVector(u0, -pole.dot(u0)); fw.addScaledVector(u0, -fw.dot(u0)).normalize();
  const w = clamp(pole.dot(fw) / 0.03, 0, 1); pole.multiplyScalar(w).addScaledVector(fw, 0.03 * (1 - w)).normalize().applyQuaternion(Q().setFromUnitVectors(u0, u)); pole.addScaledVector(u, -pole.dot(u)).normalize();
  const cs = clamp((l1 * l1 + d * d - l2 * l2) / (2 * l1 * d), -1, 1), K = H.clone().addScaledVector(u, cs * l1).addScaledVector(pole, Math.sqrt(1 - cs * cs) * l1), A = H.clone().addScaledVector(u, d);
  const D1 = Q().setFromUnitVectors(P[b].clone().sub(H).normalize(), K.clone().sub(H).normalize()).multiply(D[a]), D2 = Q().setFromUnitVectors(P[c].clone().sub(P[b]).normalize(), A.clone().sub(K).normalize()).multiply(D[b]);
  m.q[i][a] = D[S.parent[a]].clone().invert().multiply(D1); m.q[i][b] = D1.clone().invert().multiply(D2); m.q[i][c] = D2.clone().invert().multiply(D[c]);
}
// how far the resting point of a foot has slid since frame a: the heel while it is the lower one, then the ball
function slides(f, a, b) {
  const sl = V(), acc = [V()];
  for (let i = a; i < b; i++) { const p = f[i], q = f[i + 1], w = ease(0.5 + ((p.ball.y + q.ball.y) - (p.heel.y + q.heel.y)) / 2 / 0.03); sl.add(q.heel.clone().sub(p.heel).multiplyScalar(w)).add(q.ball.clone().sub(p.ball).multiplyScalar(1 - w)); acc.push(sl.clone()); }
  return acc;
}
// "standing" for a while and yet far from where it began: a low slow step was taken for standing, look closer there
function split(f, C, go) {
  for (let v = 0.4; v > 0.1; v *= 0.7) for (const [a, b] of runs(C.any)) {
    const acc = slides(f, a, b), x = Math.max(...acc.map((p) => Math.max(...acc.map((q) => Math.hypot(p.x - q.x, p.z - q.z))))); if (x < 0.045 + 0.02 * go[(a + b) >> 1]) continue;
    const sp = acc.map((p, i) => { const g = (k) => Math.hypot(acc[k].x - acc[k - 1].x, acc[k].z - acc[k - 1].z) * FPS; return i === 0 ? g(1) : i === acc.length - 1 ? g(i) : Math.min(g(i), g(i + 1)); }), on = sp.map((u) => u < v);
    for (const [p, q] of runs(on, false)) if (q - p < 1) on[p] = true; for (const [p, q] of runs(on)) if (q - p < 2) on.fill(false, p, q + 1);
    on.forEach((o, i) => { C.any[a + i] = o; C.ball[a + i] &&= o; C.heel[a + i] &&= o; });
  }
}
// takes the sliding out: the resting point of each foot stays where it is on the floor, the correction eases over the steps between
function plant(m) {
  const n = m.q.length;
  for (let pass = 0; pass < 2; pass++) {
    const { so, go, L, R } = contacts(m, pass ? { ...ROUGH, onV: 0.45, offV: 0.7 } : ROUGH), fix = {};
    for (const [s, C] of [['L', L], ['R', R]]) {
      split(so.map((f) => f[s]), C, go);
      const c = so.map(() => V()), low = so.map((f) => Math.min(f[s].heel.y, f[s].ball.y, f[s].tip.y)), R0 = runs(C.any);
      for (const [a, b] of R0) {
        const acc = slides(so.map((f) => f[s]), a, b);
        const mean = acc.reduce((x, y) => x.add(y), V()).divideScalar(acc.length); if (!pass) m.slip = Math.max(m.slip ?? 0, ...acc.map((x) => Math.hypot(x.x - mean.x, x.z - mean.z)));
        for (let i = a; i <= b; i++) c[i].copy(mean).sub(acc[i - a]).setY(-low[i]);
      }
      if (!R0.length) { fix[s] = { c: low.map((y) => V(0, Math.max(0, -y), 0)), on: C.any }; continue; }
      for (let i = 0; i < R0[0][0]; i++) c[i].copy(c[R0[0][0]]); for (let i = R0.at(-1)[1] + 1; i < n; i++) c[i].copy(c[R0.at(-1)[1]]);
      for (let k = 0; k + 1 < R0.length; k++) { const a = R0[k][1], b = R0[k + 1][0]; for (let i = a + 1; i < b; i++) c[i].copy(c[a]).lerp(c[b], ease((i - a) / (b - a))); }
      for (let i = 0; i < n; i++) if (low[i] + c[i].y < 0.004 && !C.any[i]) c[i].y = 0.004 - low[i];
      const sm = ['x', 'y', 'z'].map((k) => smooth(c.map((v) => v[k]), 0.05)); // rounds the corners a little
      fix[s] = { c: c.map((v, i) => (C.any[i] && (C.any[i - 1] ?? true) && (C.any[i + 1] ?? true) ? v : V(sm[0][i], Math.max(sm[1][i], -low[i]), sm[2][i]))), on: C.any };
    }
    // the slow part of the height error is the body's, not the feet's; and the body comes down where a leg would not reach
    const hy = smooth(m.h.map((_, i) => { let a = 0, w = 0; for (const s of SIDES) if (fix[s].on[i]) { a += fix[s].c[i].y; w++; } return w ? a / w : (fix.L.c[i].y + fix.R.c[i].y) / 2; }), 0.5);
    m.h.forEach((h, i) => { h.y += clamp(hy[i], -0.04, 0.04); });
    const goal = SIDES.map((s) => so.map((f, i) => f[s].ankle.clone().add(fix[s].c[i]))), max = S.leg * 0.9985;
    let dn = m.h.map((_, i) => { const { P } = fk(m, i); return Math.max(...SIDES.map((s, k) => { const H = P[S.ix['thigh' + s]], g = goal[k][i], xz = Math.hypot(g.x - H.x, g.z - H.z), need = fix[s].on[i] ? H.y - g.y - Math.sqrt(Math.max(0, max * max - xz * xz)) : 0; return clamp(need, 0, 0.06); })); });
    const wide = dn.map((_, i) => Math.max(...dn.slice(Math.max(0, i - 2), i + 3))), sm = smooth(wide, 0.12); m.dip = Math.max(m.dip ?? 0, ...dn); m.h.forEach((h, i) => { h.y -= Math.max(0, sm[i]); });
    for (let i = 0; i < n; i++) SIDES.forEach((s, k) => legIk(m, i, s, goal[k][i]));
    m.on = { L: L.any, R: R.any }; if (m.cmu) toes(m, L, R);
  }
  const so = soles(m); // a foot just arriving or leaving does not carry yet
  for (const s of SIDES) { const on = m.on[s], up = so.map((f) => Math.min(f[s].heel.y, f[s].ball.y, f[s].tip.y) > 0.012); for (let i = 0; i < n; i++) if (up[i]) on[i] = false; for (const [a, b] of runs(on)) if (b - a < 2 && a > 0 && b < n - 1) on.fill(false, a, b + 1); }
}
// CMU: toes lie on the floor while the heel comes up, and stretch out in the air
function toes(m, L, R) {
  for (const [s, C] of [['L', L], ['R', R]]) {
    const f = S.ix['foot' + s], t = S.ix['toe' + s], d = S.sole[s].dir, ang = m.q.map((_, i) => { const { D } = fk(m, i), v = d.clone().applyQuaternion(D[f]); return C.ball[i] ? clamp(Math.asin(clamp(-v.y, -1, 1)), -0.1, 0.8) : 0; }), a = smooth(ang, 0.06), ax = UP.clone().cross(d).normalize();
    m.q.forEach((q, i) => q[t].setFromAxisAngle(ax, -Math.max(0, a[i])));
    m.q.forEach((q, i) => { for (let k = 0; k < 8; k++) { const { D, P } = fk(m, i), y = S.sole[s].tip.clone().applyQuaternion(D[t]).add(P[t]).y - under(m, s, i); if (y > -0.001) break; q[t].multiply(Q().setFromAxisAngle(ax, -clamp(-y / 0.07, 0.01, 0.4))); } }); // never through the floor
  }
}
// CMU: wrists are noisy and carry the twist of the whole arm; keep half of the movement around the relaxed hand
function wrists(m) { for (const s of SIDES) { const h = S.ix['hand' + s]; m.q.forEach((q) => { const d = S.idle[h].clone().invert().multiply(q[h]); if (d.w < 0) d.set(-d.x, -d.y, -d.z, -d.w); const a = angle(d, Q()), w = a < 1e-3 ? 0.5 : Math.min(0.5, 0.5 / a); q[h].copy(S.idle[h]).multiply(Q().slerp(d, w)); }); } }

// ---- loops ----
const flatPose = (m, i) => { const { P } = fk(m, i), r = ry(-facing(P)), c = P[0].clone().setY(0); return P.filter((_, k) => !/\d/.test(S.names[k].replace(/spine\d/, 's'))).map((p) => p.clone().sub(c).applyQuaternion(r)); };
const course = (m) => { let y = 0, l = null; return m.q.map((_, i) => { const a = facing(fk(m, i).P); y = l === null ? a : y + Math.atan2(Math.sin(a - l), Math.cos(a - l)); l = a; return y; }); };
// cuts to the best repeating stretch of about `len` seconds, straightens it, closes it and returns it three times over
function loop(m, len, turning) {
  const n = m.q.length, F = m.q.map((_, i) => flatPose(m, i)), dist = (a, b) => { let e = 0; for (const d of [0, 1]) F[a + d].forEach((p, k) => { e += p.distanceToSquared(F[b + d][k]); }); return e; };
  let best = [1e9, 0, n - 1]; if (len) for (let L = Math.max(8, Math.round((len - 0.25) * FPS)); L <= (len + 0.25) * FPS; L++) for (let a = 0; a + L + 1 < n; a++) { const e = dist(a, a + L); if (e < best[0]) best = [e, a, a + L]; }
  m = { ...m, ...slice(m, best[1], best[2] + 1) }; const N = m.q.length, f = course(m), dy = turning ? 0 : f[N - 1] - f[0], tot = turning ? f[N - 1] - f[0] : 0;
  const h0 = m.h.map((h) => h.clone()); for (let i = 1; i < N; i++) { const v = h0[i].clone().sub(h0[i - 1]).applyQuaternion(ry(-dy * (i - 0.5) / (N - 1))); m.h[i].copy(m.h[i - 1]).add(v); } m.q.forEach((q, i) => q[0].premultiply(ry(-dy * i / (N - 1))));
  const turn = ry(tot), e = N - 1, dq = m.q[0].map((q, k) => { const z = k ? m.q[e][k] : turn.clone().invert().multiply(m.q[e][k]); return q.clone().invert().multiply(z); }), hy = m.h[e].y - m.h[0].y; m.seam = +(Math.max(...dq.map((q) => angle(q, Q()))) * 57.3).toFixed(1);
  for (let i = 0; i < N; i++) { const u = i / e; m.q[i].forEach((q, k) => q.multiply(Q().slerp(dq[k], u).invert())); m.h[i].y -= hy * u; }
  const out = slice(m, 0, 1e9), mv = m.h[e].clone().sub(m.h[0]).setY(0);
  for (let t = 1, r = Q(), o = m.h[0].clone().setY(0); t < 3; t++) { o = o.clone().add(mv.clone().applyQuaternion(r)); r = turn.clone().multiply(r); for (let i = 1; i < N; i++) { const h = m.h[i].clone(), b = m.h[0].clone().setY(0); h.sub(b).applyQuaternion(r).add(o); out.h.push(h); const q = m.q[i].map((x) => x.clone()); q[0].premultiply(r); out.q.push(q); } }
  return { ...m, ...out, N };
}

// ---- a straight start bent into a start to the side, for what nobody recorded ----
// [degrees, from, to]: the course turns between two moments, chest and head lead, a foot that stands does not turn with it
function bend(m, [deg, t0, t1]) {
  const c = (level(m), contacts(m, ROUGH)), n = m.q.length, th = (i) => deg / 57.3 * ease((i / FPS - t0) / (t1 - t0)), h0 = m.h.map((h) => h.clone()), { ix } = S;
  for (let i = 1; i < n; i++) m.h[i].copy(m.h[i - 1]).add(h0[i].clone().sub(h0[i - 1]).applyQuaternion(ry(th(i - 0.5))));
  const K = m.q.map((_, i) => { m.q[i][0].premultiply(ry(th(i))); return fk(m, i); });
  for (const s of SIDES) {
    const d = Array(n).fill(0), R = runs(c[s].any); for (const [a, b] of R) { const mid = a === 0 ? th(0) : th((a + b) / 2); for (let i = a; i <= b; i++) d[i] = clamp(mid - th(i), -0.7, 0.7); }
    for (let k = 0; k + 1 < R.length; k++) { const a = R[k][1], b = R[k + 1][0]; for (let i = a + 1; i < b; i++) d[i] = d[a] + (d[b] - d[a]) * ease((i - a) / (b - a)); } const e = smooth(d, 0.08);
    m.q.forEach((q, i) => { const a = ix['thigh' + s], { D, P } = K[i], u = P[ix['foot' + s]].clone().sub(P[a]).normalize().negate(); q[a].copy(D[S.parent[a]].clone().invert().multiply(Q().setFromAxisAngle(u, e[i])).multiply(D[a])); });
  }
  const lead = ['spine', 'spine1', 'spine2', 'neck', 'head'];
  m.q.forEach((q, i) => { const w = clamp(th(i + 6) - th(i), -0.7, 0.7) / lead.length; let D = K[i].D[0].clone(); for (const b of lead) { const k = ix[b], up = UP.clone().applyQuaternion(D.clone().invert()); q[k].premultiply(Q().setFromAxisAngle(up, w)); D.multiply(q[k]); } });
}

// ---- one clip: raw motion to finished clip ----
export function finish(m, o = {}) {
  if (o.bend) bend(m, o.bend);
  if (o.cyc) m = loop(m, o.cyc === true ? 0 : o.cyc, o.turning);
  level(m); plant(m);
  if (o.cyc) m = { ...m, ...slice(m, m.N - 1, 2 * m.N - 1) }; else if (o.cut) m = { ...m, ...slice(m, o.cut[0], m.q.length - o.cut[1]) };
  const w = Math.min(o.cyc ? m.q.length : o.stand ? 1 : 8, m.q.length), y0 = course(m), a = y0.slice(0, w).reduce((x, y) => x + y) / w, r = ry(-a), c = m.h[0].clone().setY(0);
  m.h.forEach((h, i) => { h.sub(c).applyQuaternion(r); m.q[i][0].premultiply(r); });
  return m;
}

// ---- what is made ----
// [name, sex, tags, source, options]; sources: 'file:from:to' for CMU, parts joined with + for Rocketbox ('name*2' repeats, 'name:from:to' cuts)
const TURNS = (x) => ['left', 'right'].flatMap((d) => [60, 90, 120, 180].map((a) => [`${x === 'f' ? 'f' : ''}turn${d[0].toUpperCase()}${a}`, x, 'turn idle', `${x}_turn_${d}_${a}`]));
const TURNWALK = (x) => ['left', 'right'].flatMap((d) => [60, 120, 180].map((a) => [`${x === 'f' ? 'f' : ''}startWalk${d[0].toUpperCase()}${a}`, x, 'start walk stop', `${x}_turn_${d}_${a}_to_walk+${x}_walk_neutral*2+${x}_walk_stop`]));
const LINE = (x) => { const f = x === 'f' ? 'f' : ''; return [
  [f + 'lineWalk', x, 'start walk stop', `${x}_walk_start+${x}_walk_neutral*2+${x}_walk_stop`],
  [f + 'lineRun', x, 'start run stop', `${x}_run_start+${x}_run_neutral*3+${x}_run_stop`],
  [f + 'lineWalkRun', x, 'walk speedup run slowdown', `${x}_walk_neutral+${x}_walk_to_run+${x}_run_neutral*2+${x}_run_to_walk+${x}_walk_neutral`]]; };
const LOOPS = (x, l) => l.split(' ').map((n) => [(x === 'f' ? 'f' : '') + n.replace(/(^|_)(\w)/g, (_, a, b) => b.toUpperCase()).replace(/^./, (c) => c.toLowerCase()) + 'Loop', x, n.split('_')[0], `${x}_${n}`, { cyc: true }]);
const c = (name, tags, src, o) => [name, 'x', tags, src, o];
export const CLIPS = [
  ...LINE('m'), ...TURNS('m'), ...TURNWALK('m'), ...LINE('f'), ...TURNS('f'), ...TURNWALK('f'),
  ...LOOPS('m', 'idle_neutral_01 walk_neutral walk_neutral_01 walk_neutral_02 walk_neutral_03 walk_slow_01 walk_slow_02 walk_fast_01 walk_fast_02 walk_cool_01 walk_stroll_01 run_neutral run_neutral_01 run_slow_01 run_slow_02 run_fast_01 run_fast_02'),
  ...LOOPS('f', 'idle_neutral_01 walk_neutral walk_neutral_01 walk_neutral_02 walk_slow_01 walk_fast_01 walk_fast_02 walk_self-assured walk_stroll_01 run_neutral run_slow_01 run_fast_01'),
  // walking: whole lines from standing to standing
  c('walkLine1', 'start walk stop', '104_02:0:7.2'), c('walkLine2', 'walk stop', '104_20:0.6:5.8'), c('walkSlow1', 'start walk stop', '104_35:1:8.8'), c('walkBrisk1', 'start walk stop', '104_05:0:4'), c('walkBrisk2', 'start walk stop', '104_28:0.4:4.7'), c('walkBrisk3', 'start walk stop', '104_29:0:4'),
  c('walkStart1', 'start walk', '16_32:0.6:4.8'), c('walkStop1', 'walk stop', '16_33:0:2.4'), c('walkStop2', 'walk stop', '16_34:0:2.9'), c('walkOn1', 'walk', '16_21:0:2.6'),
  // walking: curves, corners, about-turns
  c('walkEight1', 'start walk curve', '143_38:0.7:10.1'), c('walkEight2', 'walk curve', '143_38:11.5:21.9'), c('walkEight3', 'start walk curve stop', '91_03:2.5:15'), c('walkEight4', 'start walk curve stop', '104_30:1.6:11.4'),
  c('walkSquare1', 'start walk corner stop', '104_27:1:20.2'), c('walkSquare2', 'start walk corner stop', '104_32:1:12.4'), c('walkSquare3', 'start walk corner stop', '91_04:1.5:17'),
  ...[11, 12, 13, 14, 23, 24, 25, 26].map((k) => c('walkVeer' + k, 'walk curve', `16_${k}:0.15:9`)), ...[17, 18, 19, 20, 27, 28, 29, 30].map((k) => c('walkCorner' + k, 'walk corner', `16_${k}:0.2:9`)),
  c('walkBack180', 'walk pivot', '143_32'), c('walkPace1', 'start walk pivot turn', '143_29'), c('walkPace2', 'walk pivot turn corner', '141_29'), c('walkQuick180', 'start walk pivot stop', '91_17:1.4:12.4'),
  c('turnSpot1', 'turn', '69_16'), c('turnSpot2', 'turn', '69_18'),
  // backwards and sideways
  c('back1', 'start back pivot turn stop', '143_39:1:17.6'), c('back2', 'back turn', '141_31'), c('side1', 'start side stop', '143_40:0.8:16'),
  // running: starts and stops
  c('jogStart1', 'start run', '104_06'), c('jogStart2', 'start run', '104_08:0.3:2.6'), c('jogStart3', 'start run', '143_03:0.9:4'), c('runStart1', 'start run sprint', '104_53:0.3:2.5'), c('runStart2', 'start run sprint', '104_54:0.1:2.1'), c('runStart3', 'start run sprint', '104_55:1.1:3.2'), c('runStart4', 'start run', '127_03:0.6:2.8'),
  c('runStart45', 'start run', '104_08:0.4:2.6', { bend: [45, 0.3, 1.1] }), c('runStart90L', 'start run', '104_08:0.4:2.6', { bend: [90, 0.25, 1.3] }), c('runStart90R', 'start run', '104_53:0.4:2.5', { bend: [-90, 0.25, 1.4] }),
  c('jogStop1', 'run stop', '104_09'), c('jogStop2', 'run stop', '104_10'), c('runStop1', 'run stop', '104_56'), c('runStop2', 'run stop', '104_57'), c('jogStop3', 'run stop', '143_02'), c('jogStop4', 'run stop', '16_57'),
  c('runStopRun1', 'run stop idle start', '127_17'), c('runStopRun2', 'run stop idle start', '127_18'), c('runStopRun3', 'run stop idle start', '127_20'), c('runStopRun4', 'run stop idle start', '128_07'), c('runStopRun5', 'run stop idle start', '128_08'), c('runDip1', 'run slowdown speedup', '128_05'), c('runDip2', 'run slowdown speedup', '128_06'),
  c('walkToRun1', 'start walk speedup run', '127_04:1:3.7'), c('speedUp1', 'walk speedup run', '16_55'), c('speedUp2', 'walk speedup run', '16_56'),
  // running: curves, corners, about-turns
  c('jogEight', 'start run curve stop', '143_04:2.2:17.4'), c('jogCircle1', 'run curve', '38_03'), c('jogCircle2', 'start run curve', '139_12:1:12.4'), c('jogBack180', 'start run pivot stop', '143_42:1.5:9'),
  ...[37, 38, 39, 40].map((k) => c('jogVeer' + k, 'run curve', `16_${k}`)), ...[41, 42, 43, 44].map((k) => c('jogCorner' + k, 'run corner', `16_${k}`)), ...[48, 49, 50].map((k) => c('runVeer' + k, 'run curve', `16_${k}`)), ...[51, 52, 53, 54].map((k) => c('runCorner' + k, 'run corner', `16_${k}`)),
  c('runLeft1', 'run curve', '127_15'), c('runRight1', 'run curve slowdown', '127_16:0:1.6'), c('runRight2', 'run curve', '127_10'), c('runRight3', 'run curve', '128_03'),
  c('fastOn1', 'run sprint', '78_12'),
  c('jogOn1', 'run', '16_36'), c('runOn1', 'run', '35_21'), c('runOn2', 'run', '104_37'), c('runOn3', 'run sprint', '104_48'), c('runOn4', 'run', '143_01'),
];

export function make([name, sex, tags, src, o = {}], rb, cm) {
  if (/^\d/.test(src)) { const [id, a = 0, b = 1e9] = src.split(':'); return finish(cmu(path.join(cm, id.split('_')[0].padStart(3, '0'), id + '.bvh'), +a, +b), o); }
  const parts = src.split('+').flatMap((p) => { const [, n, k, a, b] = p.match(/^([^*:]+)(?:\*(\d+))?(?::([\d.]+):([\d.]+))?$/), m = rocketbox(rb, n); return Array.from({ length: +(k ?? 1) }, () => (a ? slice(m, Math.round(a * FPS), Math.round(b * FPS) + 1) : m)); });
  return finish(join(parts), o);
}

export { PLAIN, STAND, RATE, SIDES, FPS, slice, smooth, level, legIk, runs, angle, course, clamp, ease, ry }; // for acts.mjs

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [rb, cm, base, out, only] = process.argv.slice(2), { N } = (skeleton(base), S), chunks = [], clips = {}; let at = 0, sec = 0;
  for (const spec of CLIPS) {
    if (only && !new RegExp(only).test(spec[0])) continue;
    const [name, sex, tags, src] = spec, m = make(spec, rb, cm), n = m.q.length, H = new Float32Array(n * 3), q = new Int16Array(n * N * 4), prev = [];
    m.q.forEach((f, i) => { m.h[i].toArray(H, i * 3); f.forEach((x, k) => { x.normalize(); if (prev[k] && prev[k].dot(x) < 0) x.set(-x.x, -x.y, -x.z, -x.w); prev[k] = x; x.toArray().forEach((v, j) => { q[(i * N + k) * 4 + j] = Math.round(v * 32767); }); }); });
    const b = Buffer.concat([Buffer.from(H.buffer), Buffer.from(q.buffer)]), pad = Buffer.alloc((4 - b.length % 4) % 4);
    clips[name] = { o: at, n, dur: +((n - 1) / FPS).toFixed(4), sex, tags: tags.split(' '), src, ...(spec[4]?.cyc && { cyclic: true }), contacts: Buffer.from(m.q.map((_, i) => (m.on.L[i] ? 1 : 0) | (m.on.R[i] ? 2 : 0))).toString('base64') };
    chunks.push(b, pad); at += b.length + pad.length; sec += (n - 1) / FPS;
    console.log(name.padEnd(16), ((n - 1) / FPS).toFixed(2) + ' s', 'slid', ((m.slip ?? 0) * 100).toFixed(1), 'cm', m.gaps ? 'joins ' + m.gaps.join('/') + ' deg' : '', m.seam !== undefined ? `seam ${m.seam} deg` : '', m.fit ? JSON.stringify(m.fit) : '');
  }
  fs.writeFileSync(path.join(out, 'moves.bin'), Buffer.concat(chunks)); fs.writeFileSync(path.join(out, 'moves.json'), JSON.stringify({ fps: FPS, clips }));
  console.log(Object.keys(clips).length, 'clips', (sec / 60).toFixed(1), 'min', (at / 1e6).toFixed(2), 'MB');
}
