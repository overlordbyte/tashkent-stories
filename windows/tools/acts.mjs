// Writes acts.json/.bin (what people do on the spot: talk, laugh, wave, sit ...) and jumps.json/.bin (jumps, drops, steps, getting up,
// stumbling, with the way travelled left in the hips). Layout of both as moves.bin, which see: clip at byte `o`, `n` frames at 30 a second,
// n*3 float32 hips, n*52*4 int16 quaternions, padded to 4 bytes. Sources: Microsoft Rocketbox FBX (MIT), CMU motion capture as BVH (free).
//   node acts.mjs <rocketbox/Assets> <cmu-mocap/data> <dir with motion.json/.bin> <outDir> [acts|jumps|both] [clip name pattern, for trying out]
// What the fields say: windows/tools/acts-check.mjs reads the files back and explains them.
import fs from 'node:fs'; import path from 'node:path'; import * as T from 'three';
import { S, RATE, skeleton, fk, facing, cmu, rocketbox, join, soles, finish, PLAIN, STAND, SIDES, FPS, slice, smooth, legIk, runs, clamp, ease, ry } from './moves.mjs';
const V = (x = 0, y = 0, z = 0) => new T.Vector3(x, y, z), sec = (t) => Math.round(t * FPS), median = (a) => a.slice().sort((x, y) => x - y)[a.length >> 1];

// ---- on the spot ----
// [name, tags, source 'recording:from:to' in seconds, parts to be joined with +, options]; f.. are women. Options: loop = plays on without a
// seam; `in`/`out`: 0 keeps that end as it was recorded (it is not the resting pose, another clip goes on from there)
const act = (name, tags, src, o = {}) => [name, tags, src, o], L = { loop: true };
export const ACTS = [
  act('laughLow', 'laugh low', 'm_gestic_laugh_low:2.1:6.2'), act('laughLoud', 'laugh loud', 'm_gestic_laugh_loud:0:5.3'), act('fLaughLoud', 'laugh loud', 'f_gestic_laugh_loud:0:8.8'),
  act('agree1', 'agree', 'm_gestic_listen_accept_02'), act('agree2', 'agree', 'm_gestic_listen_accept_03'), act('fAgree1', 'agree', 'f_gestic_listen_accept_01'), act('fAgree2', 'agree', 'f_gestic_listen_accept_04'),
  act('deny1', 'deny', 'm_gestic_listen_deny_02'), act('deny2', 'deny', 'm_gestic_listen_deny_03'), act('fDeny1', 'deny', 'f_gestic_listen_deny_02'), act('fDeny2', 'deny', 'f_gestic_listen_deny_05:2.3:6.4'),
  act('listen3', 'listen relaxed', 'm_gestic_listen_relaxed_01:13.9:18.9', L), act('fListen2', 'listen', 'f_gestic_listen_neutral_02:14.8:21.6', L),
  act('talkOpen', 'talk neutral', 'm_gestic_talk_neutral_03:5.2:10.9', L), act('talkRelaxed', 'talk relaxed', 'm_gestic_talk_relaxed_02:16.1:24.9', L), act('talkExcited', 'talk excited', 'm_gestic_talk_excited_01:1:9.8', L),
  act('fTalkOpen', 'talk neutral', 'f_gestic_talk_neutral_03:26.5:32.1', L), act('fTalkRelaxed', 'talk relaxed', 'f_gestic_talk_relaxed_02:6.9:15.1', L), act('fTalkExcited', 'talk excited', 'f_gestic_talk_excited_01:18.6:27.5', L),
  act('pointRight', 'point right', 'm_gestic_presentation_right_01:0.5:6.7'), act('pointLeft', 'point left', 'm_gestic_presentation_left_01:5.7:10.9'), act('fPointLeft', 'point left', 'f_gestic_presentation_left_01:0:7.3'), act('fPointRight', 'point right', 'f_gestic_presentation_right_01:0:6.2'),
  act('shrug1', 'shrug', 'm_gestic_shrug_02'), act('fShrug1', 'shrug', 'f_gestic_shrug_02'), act('think1', 'thoughtful', 'm_gestic_thoughtful_01:0:5+m_gestic_thoughtful_01:9.6:13.3'), act('fThink1', 'thoughtful', 'f_gestic_thoughtful_01:0.7:8'),
  act('quarrel1', 'angry talk', 'm_gestic_talk_angry_01:28.3:32.9'), act('quarrel2', 'angry talk', 'm_gestic_talk_angry_01:19.2:27.9'), act('angry1', 'angry', 'm_idle_angry_02:0:8.4'),
  act('fQuarrel1', 'angry talk', 'f_gestic_talk_angry_01:21.9:30.3'), act('fQuarrel2', 'angry talk', 'f_gestic_talk_angry_02:4.1:8.1'),
  act('nervous1', 'nervous', 'm_idle_nervous_02:35.2:44.1', L), act('fNervous1', 'nervous', 'f_idle_nervous_02:1.9:8.6', L),
  act('look1', 'look', 'm_idle_look_around_01'), act('fLook2', 'look', 'f_idle_look_around_02'),
  act('cough2', 'cough', 'm_idle_cough_02'), act('fCough1', 'cough', 'f_idle_cough_01'), act('yawn1', 'yawn', 'm_idle_yawn_01:1.2:7'),
  act('fPhoneUp', 'phone in', 'f_cell_phone_talk_01:1.2:4.7', { out: 0 }), act('fPhoneAway', 'phone out', 'f_cell_phone_talk_01:36.6:40.1', { in: 0 }), act('photo1', 'photo', 'm_take_picture'),
  act('wave1', 'wave', 'm_wave_01'), act('fWave1', 'wave', 'f_wave_01:0:3.8'), act('waveBig', 'wave call', 'm_wave_02'), act('cheer1', 'cheer whistle', 'm_cheer_03'), act('fCheer1', 'cheer', 'f_cheer_01:10.7:14.5'), act('clap1', 'clap', 'm_claphands_01:0:6'),
  act('bagIdle', 'bag idle', 'm_hold_bag_idle:12.8:18', L), act('fBagTalk', 'bag talk', 'f_hold_bag_talk:29.2:34.9', L), act('fBagListen', 'bag listen', 'f_hold_bag_listen:27.5:32.5', L), act('drink1', 'drink', 'm_drink_drinking:17.1:26', L), act('fDrink1', 'drink', 'f_drink_drinking:1.6:8.9', L),
  act('note1', 'documents write', 'm_documents_note:1.8:8.8'),
  act('crouchIn', 'crouch in', 'm_crouch_in:0.5', { out: 0 }), act('crouchIdle', 'crouch idle', 'm_crouch_idle', L), act('crouchOut', 'crouch out', 'm_crouch_out:0:3.6', { in: 0 }),
  act('fCrouchIn', 'crouch in', 'f_crouch_in', { out: 0 }), act('fCrouchIdle', 'crouch idle', 'f_crouch_idle:0:8.4', L), act('fCrouchOut', 'crouch out', 'f_crouch_out', { in: 0 }),
  act('sitDown', 'sitdown', 'm_sit_down_chair_01', { out: 0 }), act('sitIdle1', 'sitchair idle', 'm_sit_chair_idle_neutral_01:3:8.1', L), act('sitIdle2', 'sitchair idle', 'm_sit_chair_idle_waiting_01:38.4:47.3', L), act('sitShrug', 'sitchair shrug talk', 'm_sit_chair_gestic_shrug_02'), act('sitThink', 'sitchair thoughtful', 'm_sit_chair_gestic_thoughtful:0:5+m_sit_chair_gestic_thoughtful:12.6:16.3'), act('standUp', 'standup', 'm_sit_stand_up_chair_01', { in: 0 }),
  act('fSitDown', 'sitdown', 'f_sit_down_chair_01:0.8', { out: 0 }), act('fSitIdle1', 'sitchair idle', 'f_sit_chair_idle_neutral_02:5.4:14.2', L), act('fSitIdle2', 'sitchair idle', 'f_sit_chair_idle_waiting_01:20.9:26', L), act('fSitShrug', 'sitchair shrug talk', 'f_sit_chair_gestic_shrug_02'), act('fSitHair', 'sitchair', 'f_sit_chair_idle_touch_hair'), act('fStandUp', 'standup', 'f_sit_stand_up_chair_01', { in: 0 }),
  act('doorOut', 'door outwards', 'm_try_door_outwards'), act('doorIn', 'door inwards', 'm_try_door_inwards'), act('fKnock', 'door knock', 'f_knock_door'), act('dust1', 'dust', 'm_idle_dust_01'),
];
const UPPER = (n) => !/^(hips|thigh|calf|foot|toe)/.test(n);

function makeAct([name, , src, o], rb) {
  const parts = src.split('+').map((p) => { const [n, a = 0, b = 1e9] = p.split(':'), m = rocketbox(rb, n); return slice(m, sec(+a), sec(+b) + 1); });
  let m = parts.length > 1 ? join(parts) : parts[0]; const n = m.q.length, W = Math.min(14, n >> 2), rest = rocketbox(rb, src.split(/[:+]/)[0]).q;
  // the chest, arms and head begin and end in the resting pose of the recording, so that any clip can follow any other
  for (const [on, z, at] of [[o.in !== 0, rest[0], (i) => i], [o.out !== 0, o.in === 0 ? rest.at(-1) : rest[0], (i) => n - 1 - i]]) if (on) for (let i = 0; i < W; i++) { const w = 1 - ease(i / W); m.q[at(i)].forEach((q, k) => { if (UPPER(S.names[k])) q.slerp(z[k], w); }); }
  if (o.loop) { // end = beginning; three rounds are cleaned and the middle one is kept
    const F = Math.min(24, n >> 1), e = n - 1, dq = m.q[e].map((q, k) => q.clone().invert().multiply(m.q[0][k])), dh = m.h[0].clone().sub(m.h[e]);
    for (let i = 0; i < F; i++) { const w = 1 - ease(i / F); m.q[e - i].forEach((q, k) => q.multiply(new T.Quaternion().slerp(dq[k], w))); m.h[e - i].addScaledVector(dh, w); }
    const one = m; m = slice(one, 0, 1e9); for (let r = 0; r < 2; r++) { const c = slice(one, 1, 1e9); m.q.push(...c.q); m.h.push(...c.h); }
  }
  m = finish(m, { stand: true }); soled(m); if (o.loop) { m = { ...m, ...slice(m, n - 1, 2 * n - 1) }; const c = m.h[0].clone().setY(0); m.h.forEach((h) => h.sub(c)); }
  if (o.loop) { m.q[n - 1] = m.q[0].map((q) => q.clone()); m.h[n - 1].copy(m.h[0]); }
  if (/sit|stand|Sit|Stand/.test(name)) m.info = { seat: +(/^f?[sS]tandUp/.test(name) ? m.h[0] : /^f?[sS]itDown/.test(name) ? m.h.at(-1) : m.h[0]).y.toFixed(3) };
  if (o.loop) m.info = { ...m.info, loop: true };
  return m;
}

// ---- jumps and the like ----
// [name, tags, 'recording:from:to', options]. Options: up = seconds in which the head is upright (else most of the recording); levels = the ground
// is not level: heights of standing feet are gathered into steps (2: only the lowest and the highest count); rate = so many times faster than recorded; end = the last frame, not the
// first, is the one at x = z = 0 facing +Z; lie = the body may lie down: nothing of it below the floor;
// calm = rounds off sudden turns of the arms over so many seconds
// walks and standing of actors that moves.mjs does not use: they tell how the markers sat that day
Object.assign(PLAIN, { 13: ['13_13', '13_19', '13_41'], 40: ['40_02', '40_03'], 49: ['49_01'], 75: ['75_15'], 77: ['77_28', '77_25'], 105: ['105_29', '105_31', '105_34'], 111: ['111_34', '111_35'], 113: ['113_25'], 114: ['114_13', '114_14'], 139: ['139_28', '139_30'], 140: ['140_06', '140_07'], 142: ['142_02'], 76: ['76_09'], 22: ['22_22'] });
RATE[75] = 60; // the file says 120, but then its jumps would fall at four times the earth's pull
Object.assign(STAND, { 13: ['13_13', 0, 0.9], 75: ['75_15', 20, 0.8], 142: ['142_02', 0.2, 0.7], 16: ['16_10', 0.5, 0.5] });
const jump = (name, tags, src, o = {}) => [name, tags, src, o];
export const JUMPS = [
  jump('jumpUp1', 'jump up stand', '13_41:0.2:2.9'), jump('jumpUp2', 'jump up stand', '16_04:0.6:2.9'), jump('jumpUpSmall', 'jump up stand small', '16_01:0.3:2.2'),
jump('jumpFwd2', 'jump forward stand', '13_19:0.8:3.5'), jump('jumpFwdSmall', 'jump forward stand small', '16_05:0.2:2.3'), jump('jumpFar1', 'jump forward stand far', '16_10:1.4:3.7'),
jump('hopOver2', 'jump over stand', '40_06:33.6:35.7'),
  jump('runJump1', 'jump run over', '127_25'), jump('runJump2', 'jump run over', '127_26'), jump('runJump3', 'jump run over', '127_27'), jump('runJump4', 'jump run over', '127_28'), jump('runLeapStop1', 'jump run leap stop start', '127_21'), jump('runLeapStop2', 'jump run leap stop start', '127_22'),jump('runLeap2', 'jump run leap', '49_05'),
jump('drop2', 'jump drop walk', '82_03:11.2:15.6', { levels: 1 }), jump('drop3', 'jump drop walk', '82_04:0.9:5.6', { levels: 2, calm: 0.15 }),
  jump('diveRoll1', 'roll run', '127_24', { lie: 1 }),
  jump('stairs1', 'stairs up down', '113_19', { levels: 1 }), jump('stairs2', 'stairs up down', '113_20', { levels: 1 }), jump('stairs3', 'stairs up down', '114_09:4:9.6', { levels: 1 }), jump('stairs4', 'stairs up stop', '83_30:1.9:8', { levels: 1 }), jump('stairs5', 'stairs up stop', '83_34:1.4:7.6', { levels: 1 }),
  jump('overBlock', 'climb over walk', '141_07:0.3:4.9', { levels: 1 }), jump('stepOver1', 'over walk', '141_09'), jump('stepOver2', 'over walk', '143_15:1:4.6'),
  jump('upProne3', 'getup prone', '140_02:1.3:5.5', { up: [6.4, 7.6], rate: 1.45, end: 1, lie: 1 }), jump('upBack2', 'getup back', '140_08:1.3:5.6', { up: [5.8, 7.4], rate: 1.45, end: 1, lie: 1 }), jump('upSide2', 'getup side', '140_04:2.6:7', { up: [7.4, 9], rate: 1.45, end: 1, lie: 1 }),
  jump('trip1', 'stumble trip forward', '142_02:1.6:4.2'), jump('trip2', 'stumble trip forward', '142_02:13.4:15.6'), jump('trip3', 'stumble trip forward', '142_02:8.9:11.4'), jump('slip1', 'stumble slip back', '142_02:7:9.1'), jump('slip2', 'stumble slip back', '142_03:14.6:17'), jump('stepsBack', 'stumble back', '76_11:0.2:3.6'),
];

function resample(m, k) { const n = Math.floor((m.q.length - 1) / k), o = { ...m, h: [], q: [] }; for (let i = 0; i <= n; i++) { const t = i * k, a = Math.floor(t), b = Math.min(a + 1, m.q.length - 1), u = t - a; o.h.push(m.h[a].clone().lerp(m.h[b], u)); o.q.push(m.q[a].map((q, j) => q.clone().slerp(m.q[b][j], u))); } return o; }

// the heights feet stand at, gathered into steps, as S.floor: per side and frame the height of the ground under that foot
function floors(m, two) {
  S.floor = null; const so = soles(m), n = so.length, st = [];
  for (const s of SIDES) {
    const low = so.map((f) => Math.min(f[s].heel.y, f[s].ball.y)), v = so.map((f, i) => { const g = (p) => Math.min(i ? f[s][p].distanceTo(so[i - 1][s][p]) : 9, i < n - 1 ? f[s][p].distanceTo(so[i + 1][s][p]) : 9) * FPS; return Math.min(g('heel'), g('ball')); });
    for (const [a, b] of runs(v.map((x) => x < 0.4))) if (b - a >= 4) { const h = low.slice(a, b + 1).sort((x, y) => x - y); st.push({ s, a, b, y: h[Math.floor(h.length * 0.3)] }); }
  }
  const lv = []; for (const x of st.slice().sort((p, q) => p.y - q.y)) { const l = lv.at(-1); if (l && x.y - l[0].y < 0.07) l.push(x); else lv.push([x]); }
  if (two) lv.splice(1, lv.length - 2);
  const H = lv.map((l) => median(l.map((x) => x.y))); m.h.forEach((h) => { h.y -= H[0]; });
  const at = Object.fromEntries(SIDES.map((s) => [s, Array(n).fill(null)])); for (const [i, l] of lv.entries()) for (const x of l) { x.h = +(H[i] - H[0]).toFixed(3); }
  for (const s of SIDES) {
    const low = so.map((f) => Math.min(f[s].heel.y, f[s].ball.y) - H[0]), R = st.filter((x) => x.s === s && x.h !== undefined).sort((p, q) => p.a - q.a);
    for (const x of R) { let { a, b } = x; while (a > 0 && Math.abs(low[a - 1] - x.h) < 0.06 && at[s][a - 1] === null) a--; while (b < n - 1 && Math.abs(low[b + 1] - x.h) < 0.06) b++; for (let i = a; i <= b; i++) at[s][i] ??= x.h; }
    for (const [a, b] of runs(at[s].map((x) => x === null))) { const p = a ? at[s][a - 1] : null, q = b < n - 1 ? at[s][b + 1] : null, y = p === null ? q ?? 0 : q === null ? p : Math.min(p, q); at[s].fill(y, a, b + 1); }
  }
  m.steps = H.map((h) => +(h - H[0]).toFixed(3)); return at;
}

// no sole under the floor: first the toes bend up, then the foot is lifted
function soled(m) {
  const up = SIDES.map((s) => m.q.map((_, i) => { const t = S.ix['toe' + s], ax = V(0, 1, 0).cross(S.sole[s].dir).normalize(); let f; for (let k = 0; k < 8; k++) { f = soles({ h: [m.h[i]], q: [m.q[i]] })[0][s]; if (f.tip.y > -0.001) break; m.q[i][t].multiply(new T.Quaternion().setFromAxisAngle(ax, -clamp(-f.tip.y / 0.07, 0.01, 0.3))); } return Math.max(0, -Math.min(f.heel.y, f.ball.y, f.tip.y)); }));
  up.forEach((u, k) => { if (Math.max(...u) < 0.002) return; const w = smooth(u.map((_, i) => Math.max(...u.slice(Math.max(0, i - 2), i + 3))), 0.1), so = soles(m); w.forEach((y, i) => { if (y > 0.0005) legIk(m, i, SIDES[k], so[i][SIDES[k]].ankle.clone().add(V(0, y, 0))); }); });
}

// rounds off sudden turns of a few bones, over `sec` seconds
function calm(m, names, sec) { for (const n of names) for (const s of SIDES) { const k = S.ix[n + s]; let p = null; const c = [0, 1, 2, 3].map(() => []); m.q.forEach((q) => { const x = q[k].clone(); if (p && p.dot(x) < 0) x.set(-x.x, -x.y, -x.z, -x.w); p = x; x.toArray().forEach((v, j) => c[j].push(v)); }); const f = c.map((x) => smooth(x, sec)); m.q.forEach((q, i) => q[k].set(...f.map((x) => x[i])).normalize()); } }

// lying: hips, back, head, knees and elbows have a thickness and stay above the floor; the feet stay where they are
const THICK = { hips: 0.1, spine1: 0.1, spine2: 0.11, neck: 0.06, head: 0.09, calf: 0.055, foreArm: 0.045, hand: 0.03, middle1: 0.015 };
function above(m) {
  const need = m.q.map((_, i) => { const { P, D } = fk(m, i); let y = 0; for (const [n, r] of Object.entries(THICK)) for (const s of S.ix[n] === undefined ? SIDES : ['']) { const k = S.ix[n + s]; let p = P[k].y; if (n === 'head') p = P[k].clone().add(V(0, 0.08, 0).applyQuaternion(D[k])).y; if (!/hand|middle|foreArm/.test(n)) y = Math.max(y, r - p); } return y; });
  const w = smooth(need.map((_, i) => Math.max(...need.slice(Math.max(0, i - 3), i + 4))), 0.15), so = soles(m); m.lift = Math.max(...need);
  m.h.forEach((h, i) => { h.y += Math.max(0, w[i]); }); for (const s of SIDES) { const hold = smooth(m.on[s].map(Number), 0.15); m.q.forEach((_, i) => { if (w[i] > 0.001) legIk(m, i, s, so[i][s].ankle.clone().add(V(0, w[i] * (1 - clamp(hold[i], 0, 1)), 0))); }); }
  // hands that still reach through the floor: the arm turns at the shoulder until they lie on it
  for (const s of SIDES) { const up = S.ix['upperArm' + s], tip = ['foreArm', 'hand', 'middle1', 'middle3'].map((b) => [S.ix[b + s], THICK[b] ?? 0.01]), ang = m.q.map((_, i) => { const { P } = fk(m, i); return Math.max(0, ...tip.map(([k, r]) => { const d = P[k].clone().sub(P[up]); return P[k].y < r ? Math.asin(clamp((r - P[k].y) / Math.max(0.1, d.length()), 0, 0.7)) * 1.15 : 0; })); });
    const a = smooth(ang.map((_, i) => Math.max(...ang.slice(Math.max(0, i - 2), i + 3))), 0.1); m.q.forEach((q, i) => { if (a[i] < 0.002) return; const { D, P } = fk(m, i), d = P[S.ix['hand' + s]].clone().sub(P[up]), ax = V(d.x, 0, d.z).cross(V(0, 1, 0)).normalize(); q[up].copy(D[S.parent[up]].clone().invert().multiply(new T.Quaternion().setFromAxisAngle(ax, a[i])).multiply(D[up])); }); }
  // and a hand laid on the floor bends at the wrist, its fingers do not dig in
  for (const s of SIDES) { const h = S.ix['hand' + s], f = S.ix['middle3' + s], ang = m.q.map((_, i) => { const { P } = fk(m, i), d = P[f].clone().sub(P[h]), l = d.length(), y = 0.015 - P[h].y; return P[f].y < 0.015 ? clamp(Math.asin(clamp(y / l, -1, 1)) - Math.asin(clamp(d.y / l, -1, 1)), 0, 1.4) : 0; });
    const way = m.q.map((_, i) => { const { P } = fk(m, i), d = P[f].clone().sub(P[h]).multiplyScalar(5), b = P[S.ix.head].clone().sub(P[0]); return d.add(b); }), dir = ['x', 'z'].map((c) => smooth(way.map((v) => v[c]), 0.3)); // where the fingers point: straight down says nothing, then towards the head
    const a = smooth(ang.map((_, i) => Math.max(...ang.slice(Math.max(0, i - 3), i + 4))), 0.15); m.q.forEach((q, i) => { if (a[i] < 0.002) return; const { D } = fk(m, i), ax = V(dir[0][i], 0, dir[1][i]).cross(V(0, 1, 0)).normalize(); q[h].copy(D[S.parent[h]].clone().invert().multiply(new T.Quaternion().setFromAxisAngle(ax, a[i])).multiply(D[h])); }); }
  soled(m);
}

// the flight: from the last frame a sole touches the ground to the first it does again, around the longest time without ground
function flight(m, fl) {
  S.floor = fl; const so = soles(m), low = so.map((f) => Object.fromEntries(SIDES.map((s) => [s, Math.min(f[s].heel.y, f[s].ball.y, f[s].tip.y)]))); S.floor = null;
  const on = SIDES.map((s) => low.map((f, i) => f[s] < 0.02 || m.on[s][i])), air = runs(on[0].map((x, i) => !x && !on[1][i])).filter(([a, b]) => a > 0 && b < low.length - 1).sort((x, y) => (y[1] - y[0]) - (x[1] - x[0]))[0]; if (!air) return {};
  const [a, b] = [air[0] - 1, air[1] + 1], last = on.map((x) => { let i = b - 1; while (i >= 0 && !x[i]) i--; return i; }), first = on.map((x) => { let i = a + 1; while (i < x.length && !x[i]) i++; return i; }), who = (x) => (Math.abs(x[0] - x[1]) <= 2 ? 'both' : null), hy = m.h.slice(a, b + 1).map((h) => h.y), top = Math.max(...hy);
  return { takeoff: a, touch: b, lead: who(last) ?? (last[0] > last[1] ? 'l' : 'r'), first: who(first) ?? (first[0] < first[1] ? 'l' : 'r'), rise: +(top - m.h[a].y).toFixed(3), top: +top.toFixed(3), apex: a + hy.indexOf(top), dist: +Math.hypot(m.h[b].x - m.h[a].x, m.h[b].z - m.h[a].z).toFixed(3) };
}
function makeJump([, tags, src, o], cm) {
  const [id, a = 0, b = 1e9] = src.split(':'); let m = cmu(path.join(cm, id.split('_')[0].padStart(3, '0'), id + '.bvh'), +a, +b, o.up); if (o.rate) m = resample(m, o.rate);
  const fl = o.levels ? floors(m, o.levels === 2) : null; S.floor = fl; m = finish(m); S.floor = null; if (o.calm) calm(m, ['upperArm', 'foreArm', 'hand'], o.calm); if (o.end) calm(m, ['hand'], 0.12); if (o.lie) above(m);
  if (o.end) { const e = m.q.length - 1, { P } = fk(m, e), r = ry(-facing(P)), c = P[S.ix.footL].clone().add(P[S.ix.footR]).multiplyScalar(0.5).setY(0); m.h.forEach((h, i) => { h.sub(c).applyQuaternion(r); m.q[i][0].premultiply(r); }); }
  const I = (m.info = {}); if (/^jump/.test(tags)) Object.assign(I, flight(m, fl));
  if (o.end) I.anchor = 'end'; if (o.rate) I.rate = o.rate;
  if (m.steps) { I.levels = m.steps; I.stands = SIDES.flatMap((s) => runs(m.on[s]).map(([p, q]) => { const { P } = fk(m, (p + q) >> 1), f = P[S.ix['foot' + s]]; return [p, q, s.toLowerCase(), fl[s][(p + q) >> 1], +f.x.toFixed(3), +f.z.toFixed(3)]; })).sort((x, y) => x[0] - y[0]); if (/drop/.test(tags)) I.drop = +(fl.L[0] - fl.L.at(-1)).toFixed(3); }
  return m;
}

// ---- writing ----
function write(out, list, make) {
  const { N } = S, chunks = [], clips = {}; let at = 0, t = 0;
  for (const spec of list) {
    const [name, tags, src] = spec, m = make(spec), n = m.q.length, H = new Float32Array(n * 3), q = new Int16Array(n * N * 4), prev = [];
    m.q.forEach((f, i) => { m.h[i].toArray(H, i * 3); f.forEach((x, k) => { x.normalize(); if (prev[k] && prev[k].dot(x) < 0) x.set(-x.x, -x.y, -x.z, -x.w); prev[k] = x; x.toArray().forEach((v, j) => { q[(i * N + k) * 4 + j] = Math.round(v * 32767); }); }); });
    const b = Buffer.concat([Buffer.from(H.buffer), Buffer.from(q.buffer)]), pad = Buffer.alloc((4 - b.length % 4) % 4);
    clips[name] = { o: at, n, dur: +((n - 1) / FPS).toFixed(4), sex: /^\d/.test(src) ? 'x' : src[0], tags: tags.split(' '), src, ...m.info, contacts: Buffer.from(m.q.map((_, i) => (m.on.L[i] ? 1 : 0) | (m.on.R[i] ? 2 : 0))).toString('base64') };
    chunks.push(b, pad); at += b.length + pad.length; t += (n - 1) / FPS;
    console.log(name.padEnd(13), ((n - 1) / FPS).toFixed(1).padStart(4), 's', 'slid', ((m.slip ?? 0) * 100).toFixed(1), 'dip', ((m.dip ?? 0) * 100).toFixed(1), m.gaps ? 'joins ' + m.gaps.join('/') : '', m.lift ? 'lift ' + (m.lift * 100).toFixed(0) : '', m.fit ? Object.values(m.fit).join(' ') : '', m.info ? JSON.stringify({ ...m.info, stands: undefined }) : '');
  }
  fs.writeFileSync(out + '.bin', Buffer.concat(chunks)); fs.writeFileSync(out + '.json', JSON.stringify({ fps: FPS, clips })); console.log(path.basename(out), Object.keys(clips).length, 'clips', t.toFixed(0), 's', (at / 1e6).toFixed(2), 'MB');
}
const [rb, cm, base, out, what = 'both', only = ''] = process.argv.slice(2), pick = (l) => l.filter((x) => new RegExp(only).test(x[0])); skeleton(base);
if (what !== 'jumps') write(path.join(out, 'acts'), pick(ACTS), (s) => makeAct(s, rb));
if (what !== 'acts') write(path.join(out, 'jumps'), pick(JUMPS), (s) => makeJump(s, cm));
