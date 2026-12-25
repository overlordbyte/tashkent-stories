// How a body holds a weapon: aiming, recoil, reloading, guard, punches and swings, laid over the walking and breathing of the character module.
// Works on the character's own pose (rig.pose, model space: metres, Y up, +Z forward, +X to the left) through c.layers.
const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v)), ss = (a, b, v) => { const t = clamp((v - a) / (b - a)); return t * t * (3 - 2 * t); }, wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a));
export function createBody(T, c) {
  const V = (x = 0, y = 0, z = 0) => new T.Vector3(x, y, z), Q = () => new T.Quaternion(), rig = c.rig, I = rig.idx, X = V(1), Y = V(0, 1), Z = V(0, 0, 1), rot = (ax, a) => Q().setFromAxisAngle(ax, a), eul = (x, y, z) => Q().setFromEuler(new T.Euler(x, y, z, 'YXZ'));
  const frame = (f, a) => { const z = f.clone().normalize(), y = a.clone().addScaledVector(z, -a.dot(z)).normalize(), x = V().crossVectors(y, z); return Q().setFromRotationMatrix(new T.Matrix4().makeBasis(x, y, z)); }; // z: along the palm, y: towards the index finger
  // the hand's own axes at rest, from its knuckles
  const H = {}; for (const s of ['L', 'R']) { const p = (n) => rig.restP[I[n + s]], f = p('middle1').clone().sub(p('hand')), a = p('index1').clone().sub(p('pinky1')); const m = s === 'R' ? 1 : -1; H[s] = { inv: frame(f, a).invert(), palm: V().crossVectors(a, f).normalize().multiplyScalar(m), curl: a.clone().normalize(), len: f.length(), m }; }
  // hand placement in the weapon's space: along = metacarpals, up = towards the index finger, at = palm centre
  const palmDir = (s, q) => H[s].palm.clone().applyQuaternion(q);
  const grip = (s, along, up, at = V()) => { const q = frame(along, up).multiply(H[s].inv), n = palmDir(s, q); return { q, wrist: at.clone().addScaledVector(along.clone().normalize(), -H[s].len * 0.78).addScaledVector(n, -0.03) }; };
  const RIGHT = { pistol: grip('R', V(0.1, -0.1, 1), V(0, 1, 0.15)), rifle: grip('R', V(0.12, -0.2, 1), V(0, 1, 0.25)), shotgun: grip('R', V(0.1, -0.34, 1), V(0, 1, 0.35)), bat: grip('R', V(0.85, -0.5, 0.1), V(0, 0, 1)), knife: grip('R', V(0.85, -0.5, 0.1), V(0, 0, 1)), throw: grip('R', V(0.35, -0.1, 1), V(0, 1, 0.1)) };
  const LEFT = { pistol: () => grip('L', V(-0.45, -0.2, 0.9), V(0, 1, 0.1)), rifle: () => grip('L', V(-0.62, 0.28, 0.7), V(0.35, 0.25, 0.85)), shotgun: () => grip('L', V(-0.62, 0.28, 0.7), V(0.35, 0.25, 0.85)), bat: () => grip('L', V(-0.6, -0.8, 0.1), V(0, 0, 1)) };
  const b = { weapon: null, type: null, aim: 0, aiming: false, target: V(0, 1.4, 10), ready: 0, guard: 0, guarding: false, pos: V(), quat: Q(), muzzleW: V(), recoil: 0, recoilV: 0, back: 0, backV: 0, twist: 0, reload: null, act: null, side: 'R', hot: 0, draw: 1, left: 1, shown: 0 };
  const HAND = { bat: 1, knife: 1, throw: 1 }; // not guns
  const lean = c.object.children[0], wq = Q(), iq = Q(), PM = Q();
  const worldQuat = () => wq.copy(c.object.quaternion).multiply(lean.quaternion), toModel = (p) => { c.object.updateMatrix(); return p.clone().sub(foot()).applyQuaternion(iq.copy(worldQuat()).invert()); }, toWorld = (p) => p.clone().applyQuaternion(worldQuat()).add(foot()), foot = () => lean.position.clone().applyQuaternion(c.object.quaternion).add(c.object.position); // the body may be a step beside the place of the person
  b.toWorld = toWorld; b.toModel = toModel;
  const turn = (bone, q) => rig.pose.n[I[bone]].premultiply(q);
  const spread = (list, ax, a) => list.forEach(([bone, k]) => turn(bone, rot(ax, a * k)));
  const SPINE = [['spine', 0.3], ['spine1', 0.35], ['spine2', 0.35]];
  function fingers(s, w, trigger = 0, tight = 1) { const h = H[s]; for (const [f, k] of [['index', trigger ? 0.45 + trigger * 0.25 : 1], ['middle', 1], ['ring', 1], ['pinky', 1.05]]) for (let i = 1; i < 4; i++) { const n = rig.pose.n[I[f + i + s]]; if (n) n.slerp(rot(h.curl, h.sgn * [1.15, 1.5, 1.0][i - 1] * k * tight), w); } const th = b.type ? h.wrap : h.fist; for (let i = 1; i < 4; i++) rig.pose.n[I['thumb' + i + s]]?.slerp(th[i - 1], w); }
  // which way round the knuckles close: towards the palm
  for (const s of ['L', 'R']) { const h = H[s], f = rig.restP[I['middle1' + s]].clone().sub(rig.restP[I['hand' + s]]).normalize(); h.sgn = f.clone().applyQuaternion(rot(h.curl, 0.3)).dot(h.palm) > 0 ? 1 : -1; }
  // the thumb: round a handle (forward along its far side) or folded over the fingers of a fist; each bone gets a direction in the hand's rest space
  for (const s of ['L', 'R']) { const h = H[s], p = (n) => rig.restP[I[n + s]], f = p('middle1').clone().sub(p('hand')).normalize(), mix = (x, y, z) => f.clone().multiplyScalar(x).addScaledVector(h.palm, y).addScaledVector(h.curl, z).normalize(), at = [1, 2, 3].map((i) => p('thumb' + i)), dir = [at[1].clone().sub(at[0]).normalize(), at[2].clone().sub(at[1]).normalize()]; dir.push(dir[1].clone());
    const pose = (goal) => { let up = Q(); return goal.map((d, i) => { const abs = Q().setFromUnitVectors(dir[i], d), n = up.clone().invert().multiply(abs); up = abs; return n; }); }; h.wrap = pose([mix(0.62, 0.72, 0.35), mix(0.93, 0.38, 0.1), mix(0.97, 0.05, -0.1)]); h.fist = pose([mix(0.72, 0.68, 0.3), mix(0.62, 0.62, -0.35), mix(0.2, 0.35, -0.9)]); }
  function place(s, G, pos, quat, w, pole) { if (w <= 0) return; const p = G.wrist.clone().applyQuaternion(quat).add(pos), q = quat.clone().multiply(G.q), k = I['hand' + s]; rig.reach(I['upperArm' + s], I['foreArm' + s], k, p, pole, w); rig.setD(k, rig.D[k].clone().slerp(q, w)); }
  // the weapon where the right hand happens to be
  const hang = (pos, quat) => { const G = RIGHT[b.type], k = I.handR; quat.copy(rig.D[k]).multiply(PM.copy(G.q).invert()); pos.copy(rig.P[k]).sub(G.wrist.clone().applyQuaternion(quat)); };
  const lookRot = (d) => { const yaw = Math.atan2(d.x, d.z), pitch = Math.asin(clamp(d.y, -1, 1)); return eul(-pitch, yaw, 0); };

  // arms have weight: their movement builds up and dies down instead of starting at full speed
  const pace = { aim: 0, guard: 0, wind: 0 }; b.wind ??= 0; function follow(n, to, w, dt) { const x = b[n] - to, j = pace[n] + x * w, e = Math.exp(-w * dt); b[n] = to + (x + j * dt) * e; pace[n] = (pace[n] - j * w * dt) * e; }
  // when the sight slips from something far to something close, or flies round, the arms swing over to it instead of jumping
  const sight = { at: V(), was: null, raw: V(), near: 0, off: V(), v: V() }; function look(dt) {
    const from = c.position.clone(); from.y += 1.45; const n = b.target.clone().sub(from), d = Math.max(0.3, n.length()); n.divideScalar(d); if (sight.was && (Math.abs(1 / d - sight.near) > 0.03 || sight.raw.distanceTo(n) > 0.15)) sight.off.copy(sight.was).sub(n); sight.near = 1 / d; sight.raw.copy(n);
    const e = Math.exp(-20 * dt), j = sight.v.addScaledVector(sight.off, 20).clone(); sight.off.addScaledVector(j, dt).multiplyScalar(e); sight.v.copy(j).multiplyScalar(e).addScaledVector(sight.off, -20); sight.was = (sight.was || V()).copy(n).add(sight.off).normalize(); return sight.at.copy(from).addScaledVector(sight.was, d); }
  function layer(dt) {
    const mark = look(dt), dir = toModel(mark).sub(rig.P[I.neck]), seat = c.mode === 'ride', on = (c.mode === 'move' || seat) && c.alive, firearm = !!b.type && !HAND[b.type], k = (v, r) => Math.min(1, dt * r); dir.normalize();
    b.hot = Math.max(0, b.hot - dt); follow('aim', on && firearm && (b.aiming || b.hot > 0) ? 1 : 0, b.aiming ? 19 : 11, dt); follow('guard', on && b.guarding && !firearm ? 1 : 0, 16, dt); b.draw = Math.min(1, b.draw + dt * 3.2);
    b.backV += (-b.back * 420 - b.backV * 30) * dt; b.back += b.backV * dt; b.recoilV += (-b.recoil * 260 - b.recoilV * 24) * dt; b.recoil += b.recoilV * dt;
    if (b.act && (b.act.t += dt) > b.act.len) b.act = null; if (b.reload && (b.reload.t += dt) > b.reload.len) b.reload = null;
    const A = b.aim < 0.002 ? 0 : b.aim, long = b.type === 'rifle' || b.type === 'shotgun', carry = long ? 1 : 0;
    if (A) { const yaw = clamp(Math.atan2(dir.x, dir.z), seat ? -1.9 : -1.5, seat ? 1.9 : 1.5), pit = Math.asin(dir.y); spread(SPINE, X, (-pit * 0.42 + 0.1 - b.recoil * 0.5) * A); spread(SPINE, Y, (yaw * 0.85 + (long ? -0.42 : -0.1)) * A); turn('neck', rot(Y, (yaw * 0.1 + (long ? 0.24 : 0.06)) * A).multiply(rot(X, -pit * 0.28 * A))); turn('head', rot(Y, (yaw * 0.05 + (long ? 0.18 : 0.04)) * A).multiply(rot(X, (-pit * 0.3 - 0.04) * A)).multiply(rot(Z, long ? -0.13 * A : 0))); rig.fk(); }
    if (b.weapon && b.type) {
      const P = rig.P, D = rig.D, chest = D[I.spine2], br = Math.sin(performance.now() * 0.0016) * 0.004 + Math.sin(performance.now() * 0.0009) * 0.003, G = RIGHT[b.type];
      if (b.type === 'bat') swingBat(dt); else if (b.type === 'knife') stab(); else if (b.type === 'throw') lob(dt); else {
        // carried: a pistol hangs from the hand, a long gun rests across the chest
        const cp = V(), cq = Q(); if (carry) { const run = ss(2.4, 5, c.speed); cq.copy(chest).multiply(eul(0.62 - run * 0.95, 0.95, -0.25)); cp.copy(V(-0.13, -0.27 + run * 0.03, 0.2).applyQuaternion(chest)).add(P[I.neck]).add(V(0, 0, 0)); } else { if (b.reload) { cq.copy(chest).multiply(eul(-0.35, 0.35, 0.35)); cp.copy(V(-0.07, -0.2, 0.33).applyQuaternion(chest)).add(P[I.neck]); } else hang(cp, cq); }
        const d2 = V(), eye = P[I.head].clone().add(V(0, 0.1, 0.06).applyQuaternion(D[I.head])), ap = long ? P[I.upperArmR].clone().add(V(0.035, 0.0, 0).applyQuaternion(chest)).addScaledVector(dir, 0.345) : eye.clone().addScaledVector(dir, 0.47).add(V(0, -0.095, 0)).add(V(-0.02, 0, 0).applyQuaternion(chest)); if (long) ap.y += 0.012; if (seat) ap.add(V(clamp(dir.x * 1.4, -1, 1) * 0.16, 0.05, 0)); // out of the window
        d2.copy(toModel(mark)).sub(ap).normalize(); const aq = lookRot(d2); aq.multiply(eul(br - b.recoil, br * 1.3 + b.twist * b.recoil, 0)); ap.addScaledVector(dir, -b.back); ap.y += br * 0.6 + b.recoil * (long ? 0.02 : 0.09);
        const w = Math.max(A, 0), r = b.reload, ru = r ? r.t / r.len : 0, tilt = r ? ss(0, 0.12, ru) * (1 - ss(0.86, 1, ru)) : 0;
        if (tilt) { aq.multiply(eul(-0.28 * tilt, 0.15 * tilt, 0.42 * tilt)); ap.add(V(0.03, -0.1, -0.09).applyQuaternion(chest).multiplyScalar(tilt)); }
        b.pos.copy(cp).lerp(ap, w); b.quat.copy(cq).slerp(aq, w);
        const hold = Math.max(w, carry, tilt); b.shown += (hold - b.shown) * 1; if (b.draw < 1) b.pos.lerp(P[I.hips].clone().add(V(-0.2, 0.05, -0.02)), (1 - ss(0, 1, b.draw)) * 0.7);
        place('R', G, b.pos, b.quat, hold * (2 - hold), V(-0.55, -0.8, -0.25).applyQuaternion(chest)); fingers('R', 1, 0.6 + (b.back > 0.004 ? 0.6 : 0)); rig.fk(); if (hold < 1) { const wr = G.wrist.clone(); b.quat.copy(rig.D[I.handR]).multiply(PM.copy(G.q).invert()); b.pos.copy(rig.P[I.handR]).sub(wr.applyQuaternion(b.quat)); }
        // supporting hand; while reloading it fetches the magazine from the belt
        const L = LEFT[b.type](), sup = (b.weapon.support || V()).clone(), slide = b.pumpT > 0 ? Math.sin(Math.PI * clamp(1 - b.pumpT / 0.42)) : 0; if (b.weapon.nodes?.pump) sup.z -= slide * 0.095; b.pumpT = Math.max(0, (b.pumpT || 0) - dt);
        parts(dt, slide, r ? ru : -1);
        const lp = sup.applyQuaternion(b.quat).add(b.pos); let lw = Math.max(w, carry * (1 - ss(4.6, 5.6, c.speed) * 0), tilt); L.wrist.applyQuaternion(b.quat); const lq = b.quat.clone().multiply(L.q), lt = lp.clone().add(L.wrist);
        if (r) { const belt = P[I.hips].clone().add(V(0.2, 0.06, 0.1)), mag = (b.type === 'pistol' ? V(0.005, -0.09, -0.02) : b.weapon.shells ? V(0.02, 0.0, 0.08) : V(0.0, -0.07, 0.13)).applyQuaternion(b.quat).add(b.pos).add(L.wrist); const keys = b.weapon.shells ? [[0, lt], [0.12, belt], [0.2, mag], [0.3, belt], [0.4, mag], [0.5, belt], [0.6, mag], [0.7, belt], [0.8, mag], [0.92, lt], [1, lt]] : [[0, lt], [0.16, mag], [0.24, mag], [0.42, belt], [0.6, mag], [0.68, mag], [0.8, V(0, 0.09, b.type === 'pistol' ? -0.02 : 0.1).applyQuaternion(b.quat).add(b.pos).add(L.wrist)], [0.87, V(0, 0.09, b.type === 'pistol' ? -0.05 : 0.04).applyQuaternion(b.quat).add(b.pos).add(L.wrist)], [1, lt]]; let i = 0; while (i < keys.length - 2 && ru > keys[i + 1][0]) i++; lt.copy(keys[i][1]).lerp(keys[i + 1][1], ss(keys[i][0], keys[i + 1][0], ru)); }
        if (lw > 0.01) { rig.reach(I.upperArmL, I.foreArmL, I.handL, lt, V(0.65, -0.85, -0.1).applyQuaternion(chest), lw); rig.setD(I.handL, rig.D[I.handL].clone().slerp(lq, lw)); fingers('L', lw, 0, long ? 0.62 : 0.9); }
        rig.fk();
      }
    } else if (b.guard > 0.01 || b.act) fists(dt, dir);
    show();
  }
  // bare hands from recorded boxing: the guard loops, the jab (left) and the cross (right) play over it, the fist is steered onto the target
  const UPPER = rig.motion?.names.map((n) => !/^hips|thigh|calf|foot|toe/.test(n)) || [], clipA = { n: rig.pose.n.map(() => Q()), hips: V() }, clipB = { n: rig.pose.n.map(() => Q()), hips: V() };
  function boxing(dt, dir) {
    const mot = c.motion, a = b.act, still = 1 - ss(0.4, 1.4, c.speed); b.boxT = (b.boxT || 0) + dt; const g = Math.max(b.guard, a ? Math.min(1, a.t * 12) : 0, 0);
    const p = rig.pose, put = (from, w) => { if (w <= 0) return; for (let i = 0; i < p.n.length; i++) p.n[i].slerp(from.n[i], UPPER[i] ? w : w * still); p.hips.lerp(from.hips, w * still); };
    // guard: the end of the recorded clip, breathing a little
    put(mot.sample('guard', 0.66 + Math.sin(b.boxT * 4.2) * 0.07, clipA, { loop: false }), g); spread(SPINE, X, 0.27 * g); turn('neck', rot(X, -0.12 * g)); turn('head', rot(X, -0.1 * g)); spread(SPINE, Y, clamp(Math.atan2(dir.x, dir.z), -0.9, 0.9) * g); rig.fk();
    if (!a) return;
    // the blow
    const jab = a.side === 'L', name = jab ? 'punchJab' : 'punchCross', hit = mot.clips[name].hit ?? (jab ? 0.23 : 0.3), rate = hit / a.at, t = a.t < a.at ? a.t * rate : hit + (a.t - a.at) * Math.min(rate, 1.45), w = ss(0, a.at * 0.5, a.t) * (1 - ss(a.at + (a.len - a.at) * 0.35, a.len, a.t));
    mot.sample(name, t, clipB, { loop: false }); for (const [n, k] of SPINE) clipB.n[I[n]].premultiply(rot(X, 0.27 * k)).premultiply(rot(Y, clamp(Math.atan2(dir.x, dir.z), -0.9, 0.9) * k)); put(clipB, w); rig.fk();
    const near = ss(a.at * 0.5, a.at, a.t) * (1 - ss(a.at + 0.03, a.at + (a.len - a.at) * 0.45, a.t)); if (near > 0.01 && a.point) { const s = a.side, m = s === 'R' ? -1 : 1, from = rig.P[I['upperArm' + s]], hand = rig.P[I['hand' + s]], q = rig.D[I['hand' + s]].clone(), to = toModel(a.point).sub(from); to.setLength(clamp(to.length() - 0.09, 0.3, 0.57)).add(from); rig.reach(I['upperArm' + s], I['foreArm' + s], I['hand' + s], hand.clone().lerp(to, near), V(m * 0.7, -0.6, -0.2).applyQuaternion(rig.D[I.spine2]), 1); rig.setD(I['hand' + s], q); rig.fk(); }
  }
  // the same drawn by rule, for a motion file without those clips: a guard at the chin, straight punches driven from the hips
  function fists(dt, dir) {
    if (c.motion?.clips.guard && c.motion.clips.punchJab && c.motion.clips.punchCross) return boxing(dt, dir);
    const g = Math.max(b.guard, b.act ? 1 : 0), a = b.act, u = a ? a.t / a.len : 0, hit = a ? a.at / a.len : 0.4, out = a ? (u < hit ? ss(hit * 0.25, hit, u) ** 1.4 : 1 - ss(hit + 0.05, 1, u)) : 0, load = a ? ss(0, hit * 0.4, u) * (1 - ss(hit * 0.4, hit, u)) : 0, sd = a?.side || 'R', m = sd === 'R' ? 1 : -1, sway = Math.sin(performance.now() * 0.0042) * 0.012;
    spread(SPINE, X, (0.16 + out * 0.1) * g); spread(SPINE, Y, (-0.32 + (sd === 'R' ? out * 0.95 - load * 0.3 : -out * 0.4 + load * 0.25)) * g); turn('neck', rot(Y, (0.2 - m * out * 0.3) * g)); turn('head', rot(X, 0.1 * g).multiply(rot(Y, (0.12 - m * out * 0.2) * g)));
    const FL = rig.P[I.footL].clone(), FR = rig.P[I.footR].clone(), still = 1 - ss(0.4, 1.4, c.speed); rig.pose.hips.y -= (0.055 + out * 0.03 + sway * 0.5) * g * still; rig.pose.hips.z += (out * 0.12 - load * 0.03) * g * still; rig.pose.hips.x += sway * still; FL.z += 0.17 * g * still; FR.z -= 0.15 * g * still; FR.x -= 0.03 * g * still; rig.fk();
    if (still > 0.02) for (const [s, F, t] of [['L', FL, 0.18], ['R', FR, -0.45]]) { rig.reach(I['thigh' + s], I['calf' + s], I['foot' + s], F, V(s === 'L' ? 0.12 : -0.2, 0, 1), g * still); rig.setD(I['foot' + s], rig.D[I['foot' + s]].clone().slerp(rot(Y, t), g * still)); } rig.fk();
    const chest = rig.D[I.spine2], neck = rig.P[I.neck], body = rot(Y, Math.atan2(dir.x, dir.z));
    for (const [s, k, base] of [['L', 1, V(0.1, 0.02 + sway, 0.36)], ['R', -1, V(-0.1, 0.0 - sway, 0.22)]]) { const home = base.clone().applyQuaternion(body).add(neck), at = home.clone(); let ro = 0; if (a && s === sd) { const reach = a.point ? toModel(a.point) : neck.clone().addScaledVector(dir, 0.62); const from = rig.P[I['upperArm' + s]], d = reach.clone().sub(from); d.setLength(clamp(d.length() - 0.07, 0.3, 0.56)); at.lerp(d.add(from), out); at.addScaledVector(dir, -load * 0.09); ro = out; }
      const fwd = V(-k * (0.35 - ro * 0.35), 0.75 - ro * 0.75, 0.55 + ro * 0.45).applyQuaternion(body), up = V(k * (0.05 - ro * 0.95), 0.2 + ro * 0.1, -0.7 + ro * 0.6).applyQuaternion(body); if (s === 'L') up.negate().multiplyScalar(-1); const q = frame(fwd, V(-k * 0.25 - k * ro * 0.7, 0.35 * (1 - ro) + 0.05, -0.6 * (1 - ro)).applyQuaternion(body)).multiply(H[s].inv);
      rig.reach(I['upperArm' + s], I['foreArm' + s], I['hand' + s], at, V(k * (0.45 + ro * 0.4), -1 + ro * 0.6, -0.15).applyQuaternion(chest), g); rig.setD(I['hand' + s], rig.D[I['hand' + s]].clone().slerp(q, g)); fingers(s, g, 0, 1.25); } rig.fk();
  }
  // the moving parts of the gun: slide and bolt jump with the shot, the pump follows the hand, a cylinder turns on, the magazine leaves and comes back
  const tmp = Q(), piv = V();
  function parts(dt, slide, ru) { const w = b.weapon, n = w.nodes; b.slideT = Math.max(0, (b.slideT || 0) - dt); b.cycleT = Math.max(0, (b.cycleT || 0) - dt); if (!n) return; const jump = Math.min(1, Math.max(0, b.slideT - 0.02) * 22);
    const set = (o, x = 0, y = 0, z = 0) => { const h = (o.userData.home ||= o.position.clone()); o.position.set(h.x + x, h.y + y, h.z + z); };
    if (n.slide) set(n.slide, 0, 0, -0.034 * jump); if (n.pump) set(n.pump, 0, 0, -slide * 0.095);
    if (n.bolt) { if (w.cycle) { const u = b.cycleT > 0 ? 1 - b.cycleT / 0.72 : 0, turn = ss(0, 0.18, u) * (1 - ss(0.82, 1, u)), out = ss(0.18, 0.45, u) * (1 - ss(0.55, 0.82, u)), o = n.bolt, h = (o.userData.home ||= o.position.clone()); piv.set(0, 0.07, h.z); o.quaternion.copy(tmp.setFromAxisAngle(Z, -turn * 1.05)); o.position.copy(h).sub(piv).applyQuaternion(tmp).add(piv); o.position.z -= out * 0.085; } else set(n.bolt, 0, 0, -0.05 * jump); }
    if (n.cylinder) { const want = (w.turn || 0) * Math.PI / 3; w.at = (w.at ?? want) + (want - (w.at ?? want)) * Math.min(1, dt * 22); n.cylinder.rotation.z = w.at + (ru >= 0 ? ss(0.15, 0.8, ru) * Math.PI * 2 : 0); }
    if (n.mag) { const u = ru, away = u < 0 ? 0 : u < 0.4 ? ss(0.17, 0.27, u) : 1 - ss(0.56, 0.66, u); n.mag.visible = away < 0.98; set(n.mag, 0, -0.17 * away, b.type === 'pistol' ? -0.03 * away : 0); } }
  // one hand, set by key poses in the space of the chest: [turn, place]
  function oneHand(keys, e, g, elbow, tight) { const P = rig.P, chest = rig.D[I.spine2], hp = V(), hq = Q(); hang(hp, hq); const i = Math.min(keys.length - 2, Math.floor(e)), f = e - i, q = keys[i][0].clone().slerp(keys[i + 1][0], f), p = keys[i][1].clone().lerp(keys[i + 1][1], f); q.premultiply(chest); p.applyQuaternion(chest).add(P[I.neck]); b.pos.copy(hp).lerp(p, g); b.quat.copy(hq).slerp(q, g); place('R', RIGHT[b.type], b.pos, b.quat, g, elbow.applyQuaternion(chest)); fingers('R', 1, 0, tight); rig.fk(); if (g < 1) hang(b.pos, b.quat); }
  const guardArm = (g) => { const P = rig.P, chest = rig.D[I.spine2]; rig.reach(I.upperArmL, I.foreArmL, I.handL, V(0.12, -0.17, 0.3).applyQuaternion(chest).add(P[I.neck]), V(0.7, -0.8, -0.1).applyQuaternion(chest), g); rig.setD(I.handL, rig.D[I.handL].clone().slerp(rig.D[I.foreArmL], g)); fingers('L', g, 0, 0.8); rig.fk(); };
  // the knife: held low in front, a slash across and a thrust in turn
  function stab() { const a = b.act, u = a ? a.t / a.len : 0, hit = a ? a.at / a.len : 0.4, g = Math.max(b.guard, a ? 1 : 0), load = a ? ss(0, hit * 0.6, u) : 0, go = a ? ss(hit * 0.55, hit + 0.05, u) : 0, home = a ? ss(0.62, 1, u) : 0, slash = a?.side === 'L', S = go * (1 - home);
    spread(SPINE, Y, (-0.22 - (load - go) * 0.3 * (1 - home) + S * (slash ? 0.85 : 0.6)) * g); spread(SPINE, X, (0.16 + S * 0.16) * g); turn('neck', rot(Y, (0.16 - S * 0.35) * g)); rig.pose.hips.z += S * 0.1 * g; rig.pose.hips.y -= (0.04 + S * 0.03) * g; const FL = rig.P[I.footL].clone(), FR = rig.P[I.footR].clone(); rig.fk(); for (const [s, F] of [['L', FL], ['R', FR]]) rig.reach(I['thigh' + s], I['calf' + s], I['foot' + s], F, V(0, 0, 1), g); rig.fk();
    const ready = [eul(-0.3, 0.3, 0.2), V(-0.17, -0.3, 0.3)], K = slash ? [ready, [eul(-0.1, -0.7, 0.9), V(-0.34, -0.08, 0.2)], [eul(0.05, 0.9, 1.3), V(0.08, -0.13, 0.48)], ready] : [ready, [eul(0.1, 0.1, 0), V(-0.24, -0.26, 0.08)], [eul(0.02, 0.02, 0), V(-0.05, -0.1, 0.52)], ready]; if (g < 0.01) { hang(b.pos, b.quat); fingers('R', 1, 0, 1.1); return rig.fk(); } oneHand(K, home > 0 ? 2 + home * 0.999 : load + go * 0.999, g, V(-0.7, -0.7, -0.2), 1.1); guardArm(g * (1 - S * 0.5)); }
  // a grenade: the arm goes back while aiming, over the shoulder, and through
  function lob(dt) { const a = b.act, u = a ? a.t / a.len : 0, hit = a ? a.at / a.len : 0.4; follow('wind', b.aiming && !a && b.weapon.object.visible ? 1 : 0, 16, dt); const back = a ? Math.max(b.wind, ss(0, hit * 0.62, u)) : b.wind, go = a ? ss(hit * 0.62, hit + 0.16, u) : 0, home = a ? ss(0.66, 1, u) : 0, g = a ? 1 - home : back, dirY = clamp(Math.atan2(toModel(b.target).x, toModel(b.target).z), -1, 1); if (a) b.wind = 0;
    if (g < 0.01) { hang(b.pos, b.quat); fingers('R', 1, 0, 0.72); return rig.fk(); }
    spread(SPINE, Y, (dirY - back * 0.55 * (1 - go) + go * 0.45) * g); spread(SPINE, X, (-0.12 * back * (1 - go) + 0.28 * go) * g); turn('neck', rot(Y, (back * 0.4 * (1 - go) - go * 0.3) * g)); rig.fk(); oneHand([[eul(-0.6, 0, 0), V(-0.2, -0.3, 0.2)], [eul(-1.1, -0.2, 0.2), V(-0.3, 0.13, -0.16)], [eul(-0.2, 0, 0), V(-0.15, 0.2, 0.4)], [eul(0.9, 0.3, 0), V(0.04, -0.32, 0.38)]], back * (1 - ss(0, 0.02, go)) + (go > 0 ? 1 * ss(0, 0.02, go) + go * 1.999 : 0), g, V(-0.8, -0.3, -0.4), 0.72); guardArm(g * back * (1 - go) * 0.8); }
  // two hands on the bat: over the shoulder, across, and round behind the other side
  function swingBat() {
    const a = b.act, u = a ? a.t / a.len : 0, g = Math.max(b.guard, a ? 1 : 0), hit = a ? a.at / a.len : 0.45, w1 = a ? ss(0, hit * 0.55, u) * (1 - ss(hit * 0.55, hit, u)) : 0, sw = a ? ss(hit * 0.55, hit, u) * 0.6 + ss(hit, Math.min(1, hit + 0.25), u) * 0.4 : 0, back = a ? 1 - ss(0.75, 1, u) : 1, S = sw * back;
    spread(SPINE, Y, (-0.45 - w1 * 0.4 + S * 1.45) * g); spread(SPINE, X, (0.12 + S * 0.12) * g); turn('neck', rot(Y, (0.3 - S * 0.6) * g)); turn('head', rot(Y, (0.2 - S * 0.4) * g)); rig.pose.hips.z += S * 0.08 * g; rig.pose.hips.y -= 0.03 * g; const FL = rig.P[I.footL].clone(), FR = rig.P[I.footR].clone(); rig.fk(); for (const [s, F] of [['L', FL], ['R', FR]]) rig.reach(I['thigh' + s], I['calf' + s], I['foot' + s], F, V(0, 0, 1), g); rig.fk();
    const P = rig.P, chest = rig.D[I.spine2], hp = V(), hq = Q(); hang(hp, hq);
    const K = [[eul(-2.05, 0.35, 0), V(-0.17, -0.1, 0.24)], [eul(-0.1, 0.1, 0), V(-0.02, -0.24, 0.44)], [eul(-0.35, 1.75, 0), V(0.2, -0.08, 0.26)]], e = S < 0.6 ? S / 0.6 : 1 + (S - 0.6) / 0.4, i = Math.min(1, Math.floor(e)), f = e - i, q = K[i][0].clone().slerp(K[i + 1][0], f), p = K[i][1].clone().lerp(K[i + 1][1], f); if (w1) q.multiply(eul(-0.35 * w1, 0, 0));
    q.premultiply(chest); p.applyQuaternion(chest).add(P[I.neck]); b.pos.copy(hp).lerp(p, g); b.quat.copy(hq).slerp(q, g); const R = RIGHT.bat, L = LEFT.bat();
    place('R', R, b.pos, b.quat, g, V(-0.7, -0.7, -0.1).applyQuaternion(chest)); fingers('R', 1, 0, 1.15); rig.fk(); if (g < 1) hang(b.pos, b.quat); place('L', L, V(0, 0, -0.085).applyQuaternion(b.quat).add(b.pos), b.quat, g, V(0.6, -0.8, 0.1).applyQuaternion(chest)); if (g > 0.05) fingers('L', g, 0, 1.15); rig.fk();
  }
  function show() { const o = b.weapon?.object; if (!o) return; if (o.parent !== lean) lean.add(o); o.position.copy(b.pos); o.quaternion.copy(b.quat); }
  // after the character has stepped: when falling, climbing or dead the layer does not run, the weapon just stays in the hand
  b.after = () => { const o = b.weapon?.object; if (!o) return; o.visible = !b.thrown && (!c.car || c.mode === 'toCar' || (c.mode === 'ride' && b.aim > 0.03)); if (c.mode === 'ride' && b.type) { layer(b.dt || 1 / 60); rig.apply(); return; } if (c.mode !== 'move') { b.aim = b.guard = pace.aim = pace.guard = 0; b.act = b.reload = null; hang(b.pos, b.quat); show(); } };
  b.hold = (weapon, type, swap = false) => { if (swap) { b.weapon?.object.removeFromParent(); b.weapon = weapon; weapon.object.traverse((o) => { if (o.isMesh) o.castShadow = true; }); return; } b.weapon?.object.removeFromParent(); b.weapon = weapon; b.type = weapon ? type : null; b.thrown = false; b.draw = 0; b.reload = b.act = null; b.pumpT = 0; if (weapon) weapon.object.traverse((o) => { if (o.isMesh) o.castShadow = true; }); };
  b.kick = (strength, pump) => { b.backV += 0.55 * strength + 0.25; b.recoilV += 1.5 * strength; b.twist = Math.random() * 0.8 - 0.4; b.hot = 1.1; b.slideT = 0.1; if (b.weapon) { b.weapon.turn = (b.weapon.turn || 0) + 1; if (b.weapon.cycle) setTimeout(() => { b.cycleT = 0.72; }, 260); } if (pump) setTimeout(() => { b.pumpT = 0.42; }, 190); };
  b.strike = (side, len, at, point = null) => { b.act = { t: 0, len, at, side, point }; };
  b.muzzle = (out = V()) => out.copy(b.weapon?.muzzle || V()).applyQuaternion(b.quat).add(b.pos).applyQuaternion(worldQuat()).add(c.object.position);
  b.point = (v, out = V()) => out.copy(v).applyQuaternion(b.quat).add(b.pos).applyQuaternion(worldQuat()).add(c.object.position); b.direction = (out = V()) => out.set(0, 0, 1).applyQuaternion(b.quat).applyQuaternion(worldQuat());
  (c.layers ||= []).push(layer); b.dispose = () => { b.hold(null); const i = c.layers.indexOf(layer); if (i >= 0) c.layers.splice(i, 1); };
  return b;
}
