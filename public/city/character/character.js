// The person on foot: natural walking and running, tiredness, injuries, falling, getting up, getting in and out of a car.
// Metres, Y up, +Z forward, `position` is the point between the feet. No physics library.
//   const c = createCharacter({ THREE, GLTFLoader, scene, city, base: './' }); await c.ready; c.cars = [car];
// Crowd use: lods: [{ url, distance }], clone (SkeletonUtils.clone), gait: 'f' for the women's recordings; files are fetched once.
//   c.step(dt, { x, z, gait: 'walk' | 'run' | 'sprint', jump })   x,z = where to go, world axes, length 0..1
// To use another model: pass model: 'my-model.glb' (any humanoid skeleton with Mixamo, Rocketbox or Unreal bone names).
import { Motion, Rig, Pose } from './rig.js';
import { Ragdoll, REGION, carBoxes } from './ragdoll.js';
import { woundable } from './wounds.js';

const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v)), lerp = (a, b, t) => a + (b - a) * t;
const ss = (a, b, v) => { const t = clamp((v - a) / (b - a)); return t * t * (3 - 2 * t); };
const wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a));
const GAITS_OF = { '': [['walkSlow', 0.82], ['walk', 1.4], ['jog', 2.41], ['run', 3.07], ['sprint', 5.84]], f: [['fWalkSlow', 0.89], ['fWalk', 1.29], ['fJog', 2.27], ['fRun', 3.16], ['fSprint', 5.38]] };
const files = new Map(), once = (k, f) => { if (!files.has(k)) files.set(k, f().catch((e) => { files.delete(k); throw e; })); return files.get(k); };
const CAR = { width: 1.735, length: 4.48, height: 1.51 };

export function createCharacter({ THREE: T, GLTFLoader, scene, city, base = './', model = null, lods = null, clone = null, gait = '', height = null, sound = null }) {
  const V = (x = 0, y = 0, z = 0) => new T.Vector3(x, y, z), Q = () => new T.Quaternion(), X = V(1), Y = V(0, 1), Z = V(0, 0, 1);
  const rx = (a) => Q().setFromAxisAngle(X, a), ry = (a) => Q().setFromAxisAngle(Y, a), rz = (a) => Q().setFromAxisAngle(Z, a);
  const object = new T.Group(), lean = new T.Group(); object.add(lean); object.name = 'character'; scene.add(object);
  const GAITS = GAITS_OF[gait], IDLE = gait === 'f' ? 'fIdle' : 'idle';
  let rig, mot, rag, skin, I, base0, tmp, tmp2, tmp3, snap, lod = [], ready = false, gone = false;

  const c = { object, position: object.position, heading: 0, speed: 0, vy: 0, grounded: true, mode: 'move', health: 100, stamina: 100, exhausted: false, alive: true,
    injury: { head: 0, torso: 0, armL: 0, armR: 0, legL: 0, legR: 0 }, cars: [], car: null, sound, lookAt: null, onHurt: null, onDeath: null, onMode: null };
  const st = { stride: 0, idleT: 0, idle: IDLE, idleW: 0, idleNext: 6, breath: 0, effort: 0, drop: 0, dropV: 0, turnV: 0, acc: 0, leanX: 0, leanZ: 0, flinch: V(), flinchV: V(), air: 0, jumpT: -1, hands: 0, hold: 0, t: 0, regen: 0, heart: 0, footH: { L: 0, R: 0 }, vel: V(), slideT: 0, look: 0, lookP: 0, sway: V() };
  const setMode = (m) => { c.mode = m; st.t = 0; c.onMode?.(m); };
  const groundAt = (x, z, y) => city?.heightAt?.(x, z, y) ?? 0;

  // ---------- loading: the light version first, the detailed one after it
  const load = (u) => (clone ? once(base + u, () => new GLTFLoader().loadAsync(base + u)).then((g) => { const scene = clone(g.scene); scene.traverse((o) => { if (o.isMesh) o.material = o.material.clone(); }); return { scene }; }) : new GLTFLoader().loadAsync(base + u));
  c.ready = (async () => {
    const [j, b, g] = await Promise.all([once(base + 'motion.json', () => fetch(base + 'motion.json').then((r) => r.json())), once(base + 'motion.bin', () => fetch(base + 'motion.bin').then((r) => r.arrayBuffer())), load(model || lods?.at(-1).url || 'person.lod1.glb')]);
    build(j, b, g.scene);
    if (lods) { const L = lods.length - 1; lod = [{ m: rig.meshes, d: 0 }]; Promise.all(lods.slice(0, L).map((l) => load(l.url))).then((g) => { if (gone) return; lod = [...g.map((x, i) => ({ m: adopt(x.scene), d: lods[i].distance })), { m: rig.meshes, d: lods[L].distance }]; }).catch((e) => console.warn('character detail', e)); }
    else if (!model) { lod = [{ m: rig.meshes, d: 0 }]; Promise.all([load('person.lod0.glb'), load('person.lod2.glb')]).then(([near, far]) => { const a = adopt(near.scene), f = adopt(far.scene); lod = [{ m: a, d: 0 }, { m: rig.meshes, d: 14 }, { m: f, d: 45 }]; c.detail = 'full'; }).catch((e) => console.warn('character detail', e)); }
    return c;
  })();
  function adopt(root) { const out = []; root.traverse((o) => o.isSkinnedMesh && out.push(o)); const byName = Object.fromEntries(rig.write.map((w) => [w.b.name, w.b])); const sk = out[0].skeleton, one = new T.Skeleton(sk.bones.map((b) => byName[b.name]), sk.boneInverses); // one skin per file
    out.forEach((m) => { m.removeFromParent(); m.bind(one, new T.Matrix4()); m.castShadow = m.receiveShadow = true; m.frustumCulled = false; m.visible = false; rig.holder.add(m); }); skin.add(out); return out; }
  function build(json, bin, root) {
    mot = new Motion(T, json, bin); rig = new Rig(T, root, mot, height); I = rig.idx; if (clone) rig.meshes.forEach((m) => { if (m.skeleton.bones.length === rig.meshes[0].skeleton.bones.length) m.skeleton = rig.meshes[0].skeleton; }); lean.add(rig.holder); skin = woundable(T, rig.meshes); skin.uniforms.uUnit.value = 1;
    base0 = new Pose(T, rig.N); tmp = new Pose(T, rig.N); tmp2 = new Pose(T, rig.N); tmp3 = new Pose(T, rig.N); snap = new Pose(T, rig.N); rag = new Ragdoll(T, rig, city);
    c.rig = rig; c.motion = mot; c.ragdoll = rag; c.skin = skin; makeKeys(); ready = true; locomotion(rig.pose, 0); finish(0); rig.apply();
  }
  c.updateDetail = (camera) => { const d = camera.position.distanceTo(object.position); let k = 0; lod.forEach((l, i) => { if (d >= l.d) k = i; }); lod.forEach((l, i) => l.m.forEach((m) => { m.visible = i === k; })); c.lod = k; c.distance = d; };

  // ---------- pose building blocks
  const turn = (bone, q, pose = rig.pose) => pose.n[I[bone]].premultiply(q);
  const knee = (s) => { const u = rig.P[I['thigh' + s]], k = rig.P[I['calf' + s]], f = rig.P[I['foot' + s]]; return k.clone().sub(u.clone().add(f).multiplyScalar(0.5)).add(V(s === 'L' ? 0.02 : -0.02, 0, 0.12).applyQuaternion(rig.D[I.hips])); };
  const foot = (s, target, w = 1, pole = null) => rig.reach(I['thigh' + s], I['calf' + s], I['foot' + s], target, pole || knee(s), w);
  const hand = (s, target, w = 1, pole = null) => rig.reach(I['upperArm' + s], I['foreArm' + s], I['hand' + s], target, pole || V(s === 'L' ? 0.5 : -0.5, -0.6, -0.6).applyQuaternion(rig.D[I.spine2]), w);
  const weightSeverity = () => Math.max(c.injury.legL, c.injury.legR);
  // the bruised walk was recorded with a sore right leg; mirror it when the left one is worse
  const mirrorLimp = () => c.injury.legL > c.injury.legR;

  function locomotion(out, dt) {
    const s = c.speed, leg = weightSeverity();
    // standing: a calm breathing loop, broken up now and then
    st.idleT += dt; const cl = mot.clips[st.idle];
    if (st.idleT > cl.dur) { st.idleT -= cl.dur; st.idleNext -= cl.dur; if (st.idle !== IDLE) st.idle = IDLE; else if (st.idleNext < 0) { st.idleNext = 8 + Math.random() * 14; st.idle = c.health < 45 && Math.random() < 0.6 ? 'cough' : c.injury.head > 0.4 ? 'sway' : Math.random() < 0.5 ? 'look' : 'idle2'; } }
    mot.sample(st.idle, st.idleT, out); if (st.idle !== IDLE) { const e = Math.min(st.idleT, cl.dur - st.idleT); if (e < 0.5) { mot.sample(IDLE, 0, tmp3); out.blend(tmp3, 1 - ss(0, 0.5, e)); } } else { const e = Math.min(st.idleT, cl.dur - st.idleT); if (e < 0.5) { mot.sample(IDLE, 0, tmp3); out.blend(tmp3, 1 - ss(0, 0.5, e)); } }
    const mv = ss(0.02, 0.75, s); if (mv <= 0) return out;
    let i = 0; while (i < GAITS.length - 2 && s > GAITS[i + 1][1]) i++; const u = clamp((s - GAITS[i][1]) / (GAITS[i + 1][1] - GAITS[i][1])), a = GAITS[i][0], b = GAITS[i + 1][0];
    let len = lerp(mot.strideLength(a), mot.strideLength(b), u); const lw = ss(0.12, 0.55, leg), lr = ss(1.3, 2.4, s);
    if (lw > 0) len = lerp(len, lerp(mot.strideLength('limp'), mot.strideLength('limpRun'), lr), lw);
    const dz = c.injury.head > 0.35 && s < 2 ? ss(0.35, 0.8, c.injury.head) * 0.7 : 0; if (dz) len = lerp(len, mot.strideLength('drunk'), dz);
    const old = st.stride; st.stride += dt * s / Math.max(0.5, len); const ph = st.stride % 1, n = Math.floor(st.stride);
    mot.sampleStride(a, ph, n, tmp); if (u > 0) tmp.blend(mot.sampleStride(b, ph, n, tmp2), u);
    if (lw > 0) { mot.sampleStride(lr > 0.5 ? 'limpRun' : 'limp', ph, n, tmp2, mirrorLimp()); if (lr > 0 && lr < 1) tmp2.blend(mot.sampleStride(lr > 0.5 ? 'limp' : 'limpRun', ph, n, tmp3, mirrorLimp()), Math.min(lr, 1 - lr)); tmp.blend(tmp2, lw); }
    if (dz) tmp.blend(mot.sampleStride('drunk', ph, n, tmp2), dz);
    out.blend(tmp, mv);
    for (const off of [0.06, 0.56]) if (Math.floor(old - off) !== Math.floor(st.stride - off) && s > 0.35) sound?.step(s, leg > 0.3 && (off < 0.5) === (c.injury.legL > c.injury.legR) ? leg : 0);
    return out;
  }

  // breathing, tired and hurt posture, recoil and balance: added on top of the recorded motion
  function overlay(dt, moving = true) {
    const b = Math.sin(st.breath * 2 * Math.PI - Math.PI / 2) * 0.5 + 0.5, e = st.effort, amp = 0.012 + 0.085 * e, inj = c.injury;
    const slump = e * 0.2 * (1 - ss(3.5, 5.5, c.speed)) + inj.torso * 0.22 + (1 - c.health / 100) * 0.1;
    turn('spine', rx(slump * 0.5 + st.flinch.x * 0.4 + st.sway.x * 0.4)); turn('spine1', rx(slump * 0.45 - b * amp * 0.45 + st.flinch.x * 0.35).multiply(rz(st.flinch.z * 0.4 + st.sway.z * 0.5)).multiply(ry(st.flinch.y * 0.5))); turn('spine2', rx(slump * 0.25 - b * amp * 0.75 + st.flinch.x * 0.25).multiply(rz(st.flinch.z * 0.3)));
    for (const [s, k] of [['L', 1], ['R', -1]]) { turn('clavicle' + s, rz(k * b * amp * 0.9)); turn('upperArm' + s, rz(k * (b * amp * 0.35))); }
    turn('neck', rx(-slump * 0.45 + b * amp * 0.5 - st.flinch.x * 0.3 - st.lookP * 0.4).multiply(ry(st.look * 0.45)).multiply(rz(-st.flinch.z * 0.3))); turn('head', rx(-slump * 0.2 + b * amp * 0.35 + inj.head * 0.12 - st.lookP * 0.5).multiply(ry(st.look * 0.5)).multiply(rz(inj.head * 0.1)));
  }
  // hips down (landing, taking off, uneven ground) while the feet stay where they are
  function feet(dt) {
    rig.fk(); const P = rig.P, w = c.grounded ? 1 - ss(2.5, 5, c.speed) * 0.7 : 0, FL = P[I.footL].clone(), FR = P[I.footR].clone(); let low = 0;
    for (const [s, f] of [['L', FL], ['R', FR]]) { let h = 0; if (w > 0 && city?.heightAt) { const p = f.clone().applyAxisAngle(Y, c.heading).add(object.position); h = clamp(groundAt(p.x, p.z, object.position.y) - object.position.y, -0.32, 0.32) * w; } st.footH[s] += (h - st.footH[s]) * Math.min(1, dt * 16); f.y += st.footH[s]; low = Math.min(low, st.footH[s]); }
    const d = st.drop - low; if (Math.abs(d) < 0.002 && Math.abs(st.footH.L) + Math.abs(st.footH.R) < 0.002) return; rig.pose.hips.y -= d; if (st.drop > 0.02) { turn('hips', rx(st.drop * 0.9)); rig.pose.hips.z -= st.drop * 0.28; } rig.fk(); foot('L', FL); foot('R', FR);
  }
  function hands(dt) {
    const inj = c.injury, P = rig.P;
    // spent and standing still: lean on the knees until the breath is back
    const rest = c.grounded && c.speed < 0.25 && (c.exhausted || c.stamina < 18) && c.mode === 'move' ? 1 : 0; st.hands += (rest - st.hands) * Math.min(1, dt * 2.6); const h = st.hands * st.hands * (3 - 2 * st.hands);
    if (h > 0.01) { const FL = P[I.footL].clone(), FR = P[I.footR].clone(); FL.x += 0.05 * h; FR.x -= 0.05 * h; const pump = Math.sin(st.breath * 2 * Math.PI) * 0.012 * st.effort; turn('hips', rx(0.62 * h)); turn('spine', rx(0.2 * h)); turn('spine1', rx(0.16 * h)); turn('neck', rx(-0.3 * h)); turn('head', rx(-0.22 * h)); rig.pose.hips.z -= 0.19 * h; rig.pose.hips.y -= (0.13 + pump) * h; rig.fk(); foot('L', FL); foot('R', FR);
      for (const [s, k] of [['L', 1], ['R', -1]]) { const t = P[I['calf' + s]].clone().lerp(P[I['thigh' + s]], 0.16).add(V(k * 0.015, 0.075, 0.065)); hand(s, t, h, V(k, -0.05, -0.35)); } }
    // hold the sore side or a hurt arm
    const arm = inj.armL > inj.armR ? 'L' : 'R', sore = Math.max(ss(0.25, 0.6, inj[('arm' + arm)]), 0), belly = ss(0.3, 0.65, inj.torso) * (1 - h); st.hold += ((c.speed < 3.6 ? 1 : 0.25) - st.hold) * Math.min(1, dt * 3);
    if (sore > 0.01 && h < 0.5) { const k = arm === 'L' ? 1 : -1; hand(arm, chest(V(k * 0.05, -0.13, 0.215)), sore * st.hold * 0.95, V(k, -0.7, -0.2)); const o = arm === 'L' ? 'R' : 'L'; if (sore > 0.6) hand(o, P[I['foreArm' + arm]].clone().add(V(0, 0.01, 0.055)), (sore - 0.6) * 2 * st.hold * (c.speed < 2 ? 1 : 0.3), V(-k, -0.8, 0)); }
    else if (belly > 0.01) { const s = inj.armR > 0.3 ? 'L' : 'R', k = s === 'L' ? 1 : -1; hand(s, chest(V(k * 0.045, -0.2, 0.185)), belly * st.hold * 0.95, V(k, -0.4, -0.35)); }
  }
  const chest = (v) => v.applyQuaternion(rig.D[I.spine1]).add(rig.P[I.spine2]);
  function finish(dt, plain = false) { if (!plain) { overlay(dt); feet(dt); hands(dt); } else rig.fk(); }

  // ---------- key poses for getting up, solved once for this body
  const keys = {};
  function key(o) {
    const p = rig.pose, k = mot.scale; for (const q of p.n) q.identity(); const fist = mot.sample('idle', 0, tmp); for (let i = 22; i < rig.N; i++) p.n[i].copy(fist.n[i]);
    p.hips.set(o.hips[0], o.hips[1], o.hips[2]).multiplyScalar(k); p.n[0].copy(rx(o.pitch)); ['spine', 'spine1', 'spine2'].forEach((b) => p.n[I[b]].copy(rx(o.spine))); p.n[I.neck].copy(rx(o.neck * 0.5)); p.n[I.head].copy(rx(o.neck * 0.5)); rig.fk();
    for (const [s, m] of [['L', 1], ['R', -1]]) { const f = o['foot' + s] || o.foot, h = o['hand' + s] || o.hand; foot(s, V(m * f[0], f[1], f[2]).multiplyScalar(k), 1, V(m * 0.18, ...(o.knee || [0.6, 1]))); rig.setD(I['foot' + s], rx(f[3] || 0)); rig.fk(); hand(s, V(m * h[0], h[1], h[2]).multiplyScalar(k), 1, V(m, 0.1, o.elbow ?? -0.5)); if (h[3] !== undefined) { rig.setD(I['hand' + s], rx(h[3]).multiply(rz(m * 0.9))); rig.fk(); } }
    return new Pose(T, rig.N).copy(p);
  }
  function makeKeys() {
    keys.push = key({ hips: [0, 0.27, -0.12], pitch: 1.3, spine: -0.12, neck: -0.5, foot: [0.12, 0.1, -0.86, 1.1], hand: [0.27, 0.06, 0.4, -0.35], knee: [-1, 0.2] });
    keys.kneel = key({ hips: [0, 0.47, -0.16], pitch: 0.95, spine: 0.1, neck: -0.5, footL: [0.12, 0.13, -0.6, 1.1], footR: [0.13, 0.1, 0.12, 0], handL: [0.22, 0.06, 0.4, -0.35], handR: [0.15, 0.42, 0.22], knee: [0.1, 1] });
    keys.sit = key({ hips: [0, 0.13, -0.42], pitch: -0.45, spine: 0.16, neck: 0.25, foot: [0.14, 0.1, 0.12, -0.1], hand: [0.3, 0.05, -0.74, -0.35], knee: [1, 0.3], elbow: -1 });
    keys.rock = key({ hips: [0, 0.3, -0.22], pitch: 0.35, spine: 0.2, neck: -0.2, foot: [0.13, 0.1, 0.08, 0], handL: [0.2, 0.4, 0.22], handR: [0.33, 0.07, -0.42, -0.35], knee: [1, 0.6] });
    keys.crouch = new Pose(T, rig.N).copy(mot.sample('crouchOut', 0, tmp)); const cl = mot.clips.crouchOut; let i0 = 0, i1 = cl.n - 1; const y0 = cl.h[1], y1 = cl.h[(cl.n - 1) * 3 + 1]; while (i0 < cl.n - 1 && cl.h[i0 * 3 + 1] < y0 + (y1 - y0) * 0.04) i0++; while (i1 > 0 && cl.h[i1 * 3 + 1] > y0 + (y1 - y0) * 0.985) i1--; keys.rise = [Math.max(0, i0 / 30 - 0.1), i1 / 30 + 0.25];
  }

  // ---------- being hurt
  const wound = (region, dirWorld, size) => { // find the skin point facing the blow
    const bone = { head: 'head', torso: 'spine1', armL: 'foreArmL', armR: 'foreArmR', legL: 'calfL', legR: 'calfR' }[region], r = { head: 0.085, torso: 0.13, armL: 0.045, armR: 0.045, legL: 0.06, legR: 0.06 }[region]; const k = I[bone];
    const p = rig.restT[k].clone(); if (region === 'head') p.y += 0.09 + Math.random() * 0.05; else if (region === 'torso') p.y += Math.random() * 0.22 - 0.04; else { const nx = rig.restT[I[bone.replace('foreArm', 'hand').replace('calf', 'foot')]]; p.lerp(nx, Math.random() * 0.6 - 0.15); }
    const d = dirWorld.clone().applyAxisAngle(Y, -c.heading).negate().applyQuaternion(rig.D[k].clone().multiply(rig.align[k]).invert()); d.y *= 0.3; if (d.lengthSq() < 1e-4) d.set(0, 0, 1); d.normalize(); p.addScaledVector(d, r);
    skin.mark(rig.bindInvPos(p), size * (region === 'head' ? 0.55 : 1)); };
  c.hurt = (amount, region = 'torso', dir = V(0, 0, -1), blood = true) => {
    if (!c.alive || amount <= 0) return; c.health = Math.max(0, c.health - amount); c.injury[region] = clamp(c.injury[region] + amount / 38); st.regen = -8;
    if (ready && blood && amount > 5) wound(region, dir, clamp(0.05 + amount * 0.0028, 0.06, 0.2)); c.onHurt?.({ amount, region }); if (c.health <= 0) die(); };
  function die() { c.alive = false; if (c.mode !== 'ragdoll' && c.mode !== 'seat') fall(() => st.vel.clone()); c.onDeath?.(); }
  function fall(vel) { if (!ready) return; object.updateMatrixWorld(true); rig.fk(); const M = lean.matrixWorld, P = rig.P.map((p) => p.clone().applyMatrix4(M)), h = V(0, 0.11, 0.02).applyQuaternion(rig.D[I.head]).add(rig.P[I.head]).applyMatrix4(M); rag.city = city; rag.start(P, h, vel); setMode('ragdoll'); st.felt = {}; c.grounded = true; }
  // a blow: impulse in N·s (world), point in world. Small ones rock the body, bigger ones knock it over.
  c.hit = ({ impulse, point = null, damage = null }) => { if (!ready || c.car) return; const dv = impulse.clone().divideScalar(78), v = dv.length(), y = point ? point.y - object.position.y : 1.1; const l = dv.clone().applyAxisAngle(Y, -c.heading);
    const region = y > 1.5 ? 'head' : y > 0.85 ? 'torso' : (l.x > 0 ? 'legR' : 'legL'); st.flinchV.x += l.z * 2.4; st.flinchV.z -= l.x * 2.4; st.flinchV.y += l.x; c.hurt(damage ?? Math.max(0, (v - 0.8) * 9), region, dv.clone().normalize());
    if (c.mode === 'move' || c.mode === 'getup') { if (v > 2.2 || !c.alive) fall((j, p) => st.vel.clone().addScaledVector(dv, 0.5 + 0.9 * Math.exp(-((p.y - object.position.y - y) ** 2) * 6))); else { st.vel.add(dv); st.push = 0.45; } } };
  c.knockDown = (v = V(0, 0, 0)) => fall((j, p) => st.vel.clone().add(v.clone().multiplyScalar(0.5 + (p.y - object.position.y) * 0.5)));
  c.revive = (x = c.position.x, z = c.position.z, heading = c.heading) => { Object.assign(c, { health: 100, stamina: 100, exhausted: false, alive: true, heading, speed: 0, vy: 0, car: null }); for (const k in c.injury) c.injury[k] = 0; object.position.set(x, groundAt(x, z, 0), z); st.vel.set(0, 0, 0); st.flinch.set(0, 0, 0); st.flinchV.set(0, 0, 0); st.drop = st.dropV = st.hands = 0; object.rotation.set(0, heading, 0); skin?.clear(); setMode('move'); };
  c.heal = (amount) => { c.health = Math.min(100, c.health + amount); for (const k in c.injury) c.injury[k] = Math.max(0, c.injury[k] - amount / 60); };

  // ---------- cars
  const views = new Map();
  const view = (car, dt) => { let v = views.get(car); if (!v) views.set(car, (v = { car, vel: V(), last: car.position.clone(), size: car.size || CAR, position: car.position })); if (car.velocity) v.vel.copy(car.velocity); else if (dt > 0) v.vel.copy(car.position).sub(v.last).divideScalar(dt); if (v.vel.length() > 90) v.vel.set(0, 0, 0); v.last.copy(car.position); v.heading = car.heading; v.boxes ||= carBoxes(v.size); return v; };
  const toCar = (p, car) => p.clone().sub(car.position).applyAxisAngle(Y, -car.heading), fromCar = (p, car) => p.clone().applyAxisAngle(Y, car.heading).add(car.position);
  function carTouch(v) {
    const p = toCar(object.position, v), r = 0.27, hw = v.size.width / 2 + r, hl = v.size.length / 2 + r; if (Math.abs(p.x) > hw || Math.abs(p.z) > hl || p.y > v.size.height || p.y < -1.7) return;
    const ox = hw - Math.abs(p.x), oz = hl - Math.abs(p.z), rel = v.vel.clone().sub(st.vel), rl = rel.clone().applyAxisAngle(Y, -v.heading); let n; const frontal = Math.abs(rl.z) > 1.5 && oz < Math.abs(rl.z) * 0.12 + 0.3;
    n = frontal || oz < ox ? V(0, 0, Math.sign(p.z)) : V(Math.sign(p.x), 0, 0); const vn = rl.dot(n); if (n.z) p.z = n.z * hl; else p.x = n.x * hw; const w = fromCar(p, v); object.position.x = w.x; object.position.z = w.z; const nw = n.clone().applyAxisAngle(Y, v.heading);
    if (vn > 2) struck(v, nw, vn); else if (vn > 0.5) { st.vel.addScaledVector(nw, vn); st.push = 0.4; const l = nw.clone().applyAxisAngle(Y, -c.heading); st.flinchV.x += l.z * vn; st.flinchV.z -= l.x * vn; }
  }
  // struck by a car: the bumper takes the legs, the body folds over the bonnet
  function struck(v, n, vn) {
    const kmh = vn * 3.6, l = n.clone().applyAxisAngle(Y, -c.heading), side = l.x > 0 ? 'legR' : 'legL', D = Math.max(0, vn - 1.5) ** 2 * 0.42; const y0 = object.position.y, lead = 0.95;
    fall((j, p) => { const h = p.y - y0, k = h < lead ? 0.92 : lerp(0.72, 0.18, clamp((h - lead) / 0.75)); return st.vel.clone().multiplyScalar(0.5).addScaledVector(n, vn * k).add(V(0, h < lead ? vn * 0.1 : 0, 0)); });
    c.hurt(D * 0.45, side, n); if (c.alive) c.hurt(D * 0.2, 'torso', n); sound?.thud(vn * 1.2); v.car.applyImpulse?.(n.clone().multiplyScalar(-78 * vn * 0.8), object.position.clone().add(V(0, 0.6, 0))); c.onStruck?.({ kmh, car: v.car }); }

  const seatOf = (car) => car.seat ? V(car.seat.x, car.seat.y, car.wheel ? Math.max(car.seat.z, Math.min(car.seat.z + 0.14, car.wheel.z - 0.62)) : car.seat.z) : V(0.36, 0.52, -0.02);
  const doorZ = (car) => seatOf(car).z - 0.12;
  const doorX = (car) => (car.size || CAR).width / 2 + 0.5;
  c.canEnter = (car) => c.alive && c.mode === 'move' && c.grounded && fromCar(V(doorX(car), 0, doorZ(car)), car).distanceTo(c.position) < 6 && (views.get(car)?.vel.length() ?? 0) < 1.5;
  c.enter = (car) => { if (!c.canEnter(car)) return false; c.car = car; setMode('toCar'); return true; };
  c.exit = () => { if (c.mode !== 'seat' || !c.alive) return false; if ((views.get(c.car)?.vel.length() ?? 0) > 1) return false; setMode('exit'); return true; };
  // body in car space. u: 0 standing by the door .. 1 seated; d: door 0..1; h: reaching for the handle
  function carPose(car, u, h, close) {
    const s = seatOf(car), k = mot.scale, x0 = doorX(car), p = rig.pose, w = ss(0.1, 0.75, u); mot.sample('idle', st.idleT, p); mot.sample('sit', st.t % 6, tmp); const standY = p.hips.y; p.blend(tmp, w); p.n[0].slerp(Q(), w);
    const a = ss(0, 0.45, u), b = ss(0.25, 0.8, u), e = ss(0.6, 1, u); p.hips.set(lerp(lerp(x0, s.x + 0.42, a), s.x, b), lerp(lerp(standY, 0.72, a), s.y, ss(0.35, 0.9, u)), lerp(doorZ(car), s.z, ss(0, 0.6, u)));
    const duck = Math.sin(Math.PI * clamp(u * 1.05)), rec = -0.3 * e; p.n[0].premultiply(rx(rec * 0.8 + duck * 0.3)); turn('spine', rx(duck * 0.3 + st.sway.x * 0.5).multiply(rz(duck * 0.16))); turn('spine1', rx(duck * 0.3 + rec * 0.15 + st.sway.x * 0.5).multiply(rz(st.sway.z * 0.7 + duck * 0.12))); turn('neck', rx(duck * 0.25 - rec * 0.1 + st.flinch.x).multiply(rz(-st.sway.z * 0.6))); turn('head', rx(-rec * 0.05 + duck * 0.1 + st.flinch.x * 0.8).multiply(ry(st.look * 0.6)));
    const br = Math.sin(st.breath * 6.283) * (0.01 + 0.04 * st.effort); turn('spine2', rx(-br)); rig.fk();
    // right leg first, then the left follows the body in
    const arc = (A, B, t, lift) => A.clone().lerp(B, ss(0, 1, t)).add(V(0, Math.sin(Math.PI * clamp(t)) * lift, 0)); const fy = Math.max(s.y - 0.3, 0.34);
    const z0 = doorZ(car) + 0.02, R0 = V(x0 - 0.1, 0.1 * k, z0), R1 = V(s.x - 0.1, fy, s.z + 0.66), Lx = (car.size || CAR).width / 2 + 0.2, L0 = arc(V(x0 + 0.1, 0.1 * k, z0), V(Lx, 0.1 * k, z0 + 0.12), clamp((u - 0.3) / 0.2), 0.05), L1 = V(s.x + 0.12, fy - 0.02, s.z + 0.6); const gas = clamp(car.throttle ?? 0) * 0.03;
    const tr = clamp((u - 0.06) / 0.44), tl = clamp((u - 0.52) / 0.44); foot('R', arc(R0, R1.add(V(0, 0, gas)), tr, 0.26), 1, V(-0.1, 0.8, 0.7)); foot('L', arc(L0, L1, tl, 0.3), 1, V(0.15 + 0.4 * Math.sin(Math.PI * tl), 0.8, 0.7)); rig.setD(I.footR, rx(-0.5 * tr)); rig.setD(I.footL, rx(-0.35 * tl)); rig.fk();
    // hands: door, then wheel
    const wc = car.wheel ? V(car.wheel.x, car.wheel.y, car.wheel.z) : s.clone().add(V(0, 0.36, 0.43)), wr = car.wheel?.r ?? 0.185, g = clamp((car.steer ?? 0) * 1.35, -1.15, 1.15), W = (sg) => { const an = sg * 1.6 + g; return wc.clone().add(V(Math.sin(an) * wr, Math.cos(an) * wr * 0.9 + 0.02, Math.cos(an) * wr * 0.42 - 0.1)); }; // the wrist sits behind the rim, the palm on it
    const door = V(lerp((car.size || CAR).width / 2 + 0.03, x0 - 0.2, 1 - h.r), 0.88, h.z ?? doorZ(car) - 0.13);
    if (h.w > 0) hand('R', door, h.w, V(-0.2, -0.8, -0.6)); hand('R', W(-1), ss(0.3, 0.75, u), V(-0.6, -0.8, -0.1)); hand('L', W(1), ss(0.65, 0.95, u) * (1 - close), V(0.6, -0.8, -0.1)); if (close > 0) hand('L', V((car.size || CAR).width / 2 - 0.09, 0.75, s.z + 0.28), close, V(0.5, -0.8, -0.2));
    if (u > 0.75) for (const [q, m] of [['L', 1], ['R', -1]]) { const gr = ss(0.75, 1, u) * (q === 'L' ? 1 - close : 1); for (const f of ['index', 'middle', 'ring', 'pinky']) for (let i = 1; i < 4; i++) rig.pose.n[I[f + i + q]].premultiply(rz(-m * 0.45 * gr)); } rig.fk();
  }
  function ride(car) { const o = car.object; object.position.copy(car.position); if (o) object.quaternion.copy(o.quaternion); else object.rotation.set(0, car.heading, 0); lean.quaternion.identity(); st.leanX = st.leanZ = 0; }

  // ---------- one frame
  c.step = (dt, input = {}) => {
    if (!ready || dt <= 0) return; dt = Math.min(dt, 0.1); st.t += dt; const cars = c.cars.map((k) => view(k, dt)); vitals(dt, input);
    if (c.mode === 'move' || c.mode === 'toCar') walk(dt, input, cars);
    else if (c.mode === 'ragdoll') tumble(dt, cars, input);
    else if (c.mode === 'getup') rise(dt, cars);
    else inCar(dt);
    rig.apply(); skin.step(dt, c.alive && c.health > 60 ? 0.0006 : 0);
  };
  function vitals(dt, input) {
    const inj = c.injury, moving = c.mode === 'move', s = c.speed; let use = 0; if (moving && s > 3.6) use = lerp(3.2, 5.2, ss(3.6, 6, s)); else if (moving && s > 2) use = 0.75; else if (moving && s > 0.3 && c.stamina > 25) use = -1.6; else use = -(c.stamina < 30 ? 4 : 5.5); if (use > 0) use *= 1 + inj.torso * 1.2 + weightSeverity() * 0.6; else use *= 1 - inj.torso * 0.5; if (!c.alive) use = 0;
    c.stamina = clamp(c.stamina - use * dt, 0, 100); if (c.stamina <= 0.5) c.exhausted = true; else if (c.stamina > 32) c.exhausted = false;
    const want = clamp(1 - c.stamina / 88) * 0.95 + (moving && s > 3 ? 0.12 : 0); st.effort += (Math.min(1, want) - st.effort) * Math.min(1, dt * 0.9); const was = st.breath; st.breath = (st.breath + dt * lerp(0.24, 0.78, st.effort) * (c.alive ? 1 : 0)) % 1; if (c.alive) sound?.breathe(st.breath, st.effort, 1 - c.health / 100); else sound?.silence();
    skin.uniforms.uSweat.value = st.effort; if (c.alive) { st.regen += dt; if (st.regen > 0) { if (c.health < 60) c.health = Math.min(60, c.health + dt * 0.7); for (const k in inj) inj[k] = Math.max(inj[k] > 0.6 ? 0.45 : 0, inj[k] - dt * 0.006); } if (c.health < 30) { st.heart -= dt; if (st.heart < 0) { st.heart = lerp(0.55, 0.95, c.health / 30); sound?.heart(); } } }
    // springs: recoil, sway in the car
    for (const a of ['x', 'y', 'z']) { st.flinchV[a] += (-st.flinch[a] * 90 - st.flinchV[a] * 11) * dt; st.flinch[a] = clamp(st.flinch[a] + st.flinchV[a] * dt, -0.9, 0.9); }
    for (const k of c.cars) if (k.burning && !c.car && c.alive && c.mode !== 'ragdoll') { const l = toCar(object.position, k), z = k.size || CAR, d = Math.hypot(Math.max(0, Math.abs(l.x) - z.width / 2), Math.max(0, Math.abs(l.z) - z.length / 2)); if (d < 1.6) { c.hurt(dt * 14 * (1 - d / 2), 'torso', Z, false); skin.uniforms.uSoot.value = clamp(skin.uniforms.uSoot.value + dt * 0.12, 0, 0.75); } }
    if (c.car && c.mode === 'seat' && c.car.burning && c.alive) { c.hurt(dt * 7, 'torso', Z, false); skin.uniforms.uSoot.value = clamp(skin.uniforms.uSoot.value + dt * 0.08, 0, 0.8); }
  }
  c.maxSpeed = () => { const leg = weightSeverity(); let m = lerp(6, 3.45, ss(0.15, 0.45, leg)); m = lerp(m, 0.75, ss(0.38, 0.62, leg)); m *= lerp(0.72, 1, ss(0, 45, c.stamina)); if (c.exhausted) m = Math.min(m, 1.25); if (c.health < 25) m = Math.min(m, 1.1); return Math.min(m, lerp(6, 2.2, ss(0.4, 0.9, c.injury.torso))); };
  function walk(dt, input, cars) {
    let ix = input.x || 0, iz = input.z || 0, gait = input.gait || 'run', face = null;
    if (c.mode === 'toCar') { // walk round to the driver's door
      const car = c.car, p = toCar(object.position, car), hw = (car.size || CAR).width / 2, hl = (car.size || CAR).length / 2, T0 = V(doorX(car), 0, doorZ(car)); let g = T0; if (p.x < hw + 0.12) { const e = (p.z > 0 ? 1 : -1) * (hl + 0.5); g = Math.abs(p.z) < hl + 0.25 ? V(Math.min(p.x, -hw - 0.5), 0, e) : V(hw + 0.55, 0, e); }
      const d = g.clone().sub(p); d.y = 0; const far = d.length(); if (ix || iz ? st.t > 0.4 && Math.hypot(input.x || 0, input.z || 0) > 0.5 : st.t > 9) { c.car = null; setMode('move'); } else if (g === T0 && far < 0.13) { ix = iz = 0; face = car.heading; if (Math.abs(wrap(face - c.heading)) < 0.12 && c.speed < 0.25) return beginEnter(car); } else { d.normalize().applyAxisAngle(Y, car.heading); const m = g === T0 ? clamp(far * 1.4, 0.35, 1) : 1; ix = d.x * m; iz = d.z * m; gait = far > 2.2 || g !== T0 ? 'run' : 'walk'; }
      if ((views.get(car)?.vel.length() ?? 0) > 2) { c.car = null; setMode('move'); }
    }
    const mag = Math.min(1, Math.hypot(ix, iz)), top = Math.min(c.maxSpeed(), { walk: 1.4, run: 3.05, sprint: 6 }[gait]); let want = mag * top; if (!c.alive) want = 0;
    // turn towards the wanted direction; quick turns are slower at speed, and a runner brakes before reversing
    const goal = face ?? (mag > 0.05 ? Math.atan2(ix, iz) : c.heading), diff = wrap(goal - c.heading), maxTurn = lerp(7.5, 3.1, ss(1, 5.5, c.speed)); if (Math.abs(diff) > 1.9 && c.speed > 2) want = 0; else want *= lerp(1, 0.55, ss(0.5, 1.6, Math.abs(diff)));
    const tw = clamp(diff * 7, -maxTurn, maxTurn); st.turnV += (tw - st.turnV) * Math.min(1, dt * 11); c.heading = wrap(c.heading + st.turnV * dt);
    const up = lerp(4.2, 2.3, ss(1, 5, c.speed)), rate = want > c.speed ? up : lerp(4.5, 6.5, ss(1, 5, c.speed)), prev = c.speed; if (c.grounded) c.speed += clamp(want - c.speed, -rate * dt, rate * dt); st.acc += ((c.speed - prev) / dt - st.acc) * Math.min(1, dt * 7);
    const fwd = V(Math.sin(c.heading), 0, Math.cos(c.heading)); st.push = Math.max(0, (st.push || 0) - dt); const own = fwd.clone().multiplyScalar(c.speed); if (st.push > 0) st.vel.lerp(own, Math.min(1, dt * 7)); else if (c.grounded) st.vel.copy(own);
    const pos = object.position; pos.x += st.vel.x * dt; pos.z += st.vel.z * dt;
    const w = city?.collide?.(pos.x, pos.z, 0.27, pos.y + 0.9); if (w) { const into = -(st.vel.x * w.nx + st.vel.z * w.nz); pos.x = w.x; pos.z = w.z; if (into > 4.3) { c.hurt((into - 3.5) * 5, 'head', V(-w.nx, 0, -w.nz)); sound?.thud(into); c.knockDown(V(w.nx * 1.5, 0, w.nz * 1.5)); return tumble(dt, cars, input); } if (into > 0.3) c.speed = Math.max(0, c.speed - into * dt * 8); }
    // vertical: steps, falls, jumps
    const g = groundAt(pos.x, pos.z, pos.y); if (input.jump && c.grounded && st.jumpT < 0 && c.mode === 'move' && c.stamina > 8 && weightSeverity() < 0.5 && !c.exhausted) { st.jumpT = 0; }
    if (st.jumpT >= 0) { st.jumpT += dt; st.dropV += dt * 26; if (st.jumpT > (c.speed > 2 ? 0.07 : 0.15)) { st.jumpT = -1; c.vy = 3.1; c.grounded = false; st.dropV = -1.5; c.stamina = Math.max(0, c.stamina - 5); sound?.whoosh(); } }
    if (c.grounded) { if (g < pos.y - 0.45) { c.grounded = false; c.vy = 0; } else pos.y += (g - pos.y) * Math.min(1, dt * 18); }
    else { c.vy -= 9.81 * dt; pos.y += c.vy * dt; if (pos.y <= g && c.vy < 0) { const v = -c.vy; pos.y = g; c.grounded = true; c.vy = 0; sound?.step(3 + v * 0.6); st.dropV += Math.min(3.2, v * 0.62); if (v > 5.2) { const leg = Math.random() < 0.5 ? 'legL' : 'legR'; c.hurt((v - 4.8) ** 2 * 1.9, leg, V(0, 1, 0)); sound?.thud(v); if (v > 6.8 || !c.alive) { fall(() => st.vel.clone().add(V(0, -v * 0.4, 0))); return tumble(dt, cars, input); } } } }
    st.dropV += (-st.drop * 120 - st.dropV * 17) * dt; st.drop = clamp(st.drop + st.dropV * dt, -0.03, 0.42);
    if (c.mode === 'move' || c.mode === 'toCar') for (const v of cars) { carTouch(v); if (c.mode === 'ragdoll') return tumble(dt, cars, input); }
    // lean into turns and into speeding up
    const lx = clamp(st.acc / 9.81 * 0.55, -0.16, 0.2), lz = clamp(-c.speed * st.turnV / 9.81 * 0.75, -0.26, 0.26); st.leanX += (lx - st.leanX) * Math.min(1, dt * 7); st.leanZ += (lz - st.leanZ) * Math.min(1, dt * 7); lean.rotation.set(st.leanX, 0, st.leanZ); object.rotation.set(0, c.heading, 0);
    let ly = clamp(st.turnV * 0.16, -0.6, 0.6), lp = 0; if (c.lookAt && c.speed < 3.5) { const d = c.lookAt.clone().sub(pos); const a = wrap(Math.atan2(d.x, d.z) - c.heading); if (Math.abs(a) < 1.9) { ly = clamp(a, -1.1, 1.1); lp = clamp(Math.atan2(d.y - 1.6, Math.hypot(d.x, d.z)), -0.5, 0.4); } } st.look += (ly - st.look) * Math.min(1, dt * 5); st.lookP += (lp - st.lookP) * Math.min(1, dt * 5);
    locomotion(rig.pose, dt); air(dt); finish(dt);
    if (st.mix > 0) { st.mix -= dt; rig.pose.blend(snap, ss(0, 1, st.mix / st.mixT)); rig.fk(); }
  }
  function air(dt) { st.air += ((c.grounded ? 0 : 1) - st.air) * Math.min(1, dt * (c.grounded ? 14 : 9)); if (st.air < 0.01) return; const a = st.air, k = clamp(c.speed / 4), up = clamp(c.vy / 3, -1, 1), P = tmp3; P.copy(rig.pose); const f = Math.sin(st.stride * 2 * Math.PI + Math.PI / 2) >= 0 ? ['L', 'R'] : ['R', 'L'];
    const set = (b, q) => P.n[I[b]].copy(q); set('thigh' + f[0], rx(-0.55 - 0.45 * k)); set('calf' + f[0], rx(0.75 + 0.2 * up)); set('thigh' + f[1], rx(-0.25 + 0.75 * k)); set('calf' + f[1], rx(0.55 + 0.35 * k)); set('footL', rx(0.35)); set('footR', rx(0.35)); set('spine', rx(0.1)); set('spine1', rx(0.06));
    for (const [s, m] of [['L', 1], ['R', -1]]) { const opp = s === f[0] ? 1 : -1; P.n[I['upperArm' + s]].copy(rx(opp * 0.5 * k - 0.25).multiply(rz(-m * (0.35 - 0.25 * (1 - up))))); P.n[I['foreArm' + s]].copy(ry(-m * 0.5).multiply(rx(-0.4))); } P.hips.y = mot.rest[0].y * mot.scale; rig.pose.blend(P, a * 0.85); }

  function tumble(dt, cars) {
    const near = cars.filter((v) => v.position.distanceToSquared(rag.p.mid.x) < 64);
    const calm = !c.alive && rag.still > 1.5 && !near.some((v) => v.vel.lengthSq() > 0.05); if (!calm) rag.step(dt, near);
    for (const h of rag.impacts.splice(0)) { const r = REGION[h.j], now = st.t, last = st.felt[r]; if (last && now - last.t < 0.3 && h.v < last.v * 1.3) continue; st.felt[r] = { t: now, v: h.v }; if (h.v > 2) sound?.thud(h.v * (h.kind === 'car' ? 1.1 : 0.8)); const lim = r === 'head' ? 3.6 : 4.6; if (h.v > lim && c.alive) c.hurt(Math.min(28, (h.v - lim) ** 2 * (r === 'head' ? 0.8 : 0.45) + 1.5), r, V(0, -1, 0).add(V(Math.random() - 0.5, 0, Math.random() - 0.5))); }
    if (rag.energy > 1.2) { skin.uniforms.uDirt.value = clamp(skin.uniforms.uDirt.value + dt * rag.energy * 0.05, 0, 0.8); st.slideT -= dt; if (st.slideT < 0 && rag.p.mid.x.y - rag.p.mid.g < 0.35) { st.slideT = 0.11; sound?.slide(rag.energy); } }
    const o = rag.center(V()), g = groundAt(o.x, o.z, o.y); object.position.set(o.x, g, o.z); c.speed = 0; lean.rotation.set(0, 0, 0); st.leanX = st.leanZ = 0; object.rotation.set(0, c.heading, 0); rag.toPose(rig.pose, object.position, c.heading); rig.fk(); st.vel.set(0, 0, 0);
    const wait = 0.5 + (1 - c.health / 100) * 1.6; if (c.alive && (rag.still > wait || (rag.time > 7 && rag.energy < 1.5)) && o.y - g < 0.6) beginRise(o); }
  function beginRise(o) {
    const F = V(0, 0, 1).applyQuaternion(rig.D[I.spine2]).applyAxisAngle(Y, c.heading), d = rag.p.neck.x.clone().sub(o); d.y = 0; d.normalize(); const supine = F.y > -0.15; if (supine) d.negate(); c.heading = Math.atan2(d.x, d.z); const k = mot.scale; const org = o.clone().addScaledVector(d, (supine ? 0.42 : 0.12) * k); const w = city?.collide?.(org.x, org.z, 0.27, org.y + 0.9); if (w) { org.x = w.x; org.z = w.z; } org.y = groundAt(org.x, org.z, o.y); object.position.copy(org); object.rotation.set(0, c.heading, 0); rag.toPose(snap, org, c.heading); rag.active = false; setMode('getup');
    const slow = 1 + (1 - c.health / 100) * 0.7 + weightSeverity() * 0.5; const [r0, r1] = keys.rise, n = (r1 - r0) / 1.7; st.plan = supine ? [[0.75, keys.sit], [0.6, keys.rock], [0.45, keys.crouch]] : [[0.7, keys.push], [0.7, keys.kneel], [0.5, keys.crouch]]; st.plan = st.plan.map(([t, p]) => [t * slow, p]); st.riseT = n * slow; }
  function rise(dt, cars) {
    let t = st.t, from = snap, done = true; for (const [d, p] of st.plan) { if (t < d) { const u = t / d; rig.pose.copy(from).blend(p, u * u * u * (u * (6 * u - 15) + 10)); done = false; break; } t -= d; from = p; }
    if (done) { const u = clamp(t / st.riseT); mot.sample('crouchOut', lerp(keys.rise[0], keys.rise[1], u), rig.pose, { loop: false }); if (t < 0.25) rig.pose.blend(keys.crouch, 1 - ss(0, 0.25, t)); if (u >= 1) { snap.copy(rig.pose); st.mix = st.mixT = 0.45; st.idle = IDLE; st.idleT = 0; st.drop = st.dropV = 0; setMode('move'); } }
    const b = Math.sin(st.breath * 6.283) * 0.03; turn('spine2', rx(-b)); rig.fk(); keepAbove(); for (const v of cars) if (v.vel.lengthSq() > 4) { carTouch(v); if (c.mode === 'ragdoll') return; } }
  // no hand, knee or foot below the ground while the body moves between poses
  function keepAbove() { for (const s of ['L', 'R']) { const f = rig.P[I['foot' + s]]; if (f.y < 0.07) foot(s, f.clone().setY(0.07)); const h = rig.P[I['hand' + s]]; if (h.y < 0.05) hand(s, h.clone().setY(0.05)); } }

  function beginEnter(car) { const rel = toCar(object.position, car), yaw = wrap(c.heading - car.heading); snap.copy(rig.pose); snap.hips.applyAxisAngle(Y, yaw).add(rel); snap.n[0].premultiply(ry(yaw)); c.speed = 0; st.vel.set(0, 0, 0); setMode('enter'); inCar(1e-4); }
  function inCar(dt) {
    const car = c.car, v = views.get(car) || view(car, dt); ride(car);
    const a = v.vel.clone().sub(st.cv || v.vel).divideScalar(Math.max(dt, 1e-3)).applyAxisAngle(Y, -car.heading); st.cv = v.vel.clone(); if (a.length() > 60) a.setLength(60); const slump = c.alive ? 0 : 0.75; st.sway.x += (clamp(-a.z * 0.012, -0.2, 0.35) + slump - st.sway.x) * Math.min(1, dt * 6); st.sway.z += (clamp(a.x * 0.022, -0.3, 0.3) - st.sway.z) * Math.min(1, dt * 6); st.look += ((car.steer ?? 0) * 0.45 * (c.alive ? 1 : 0) - st.look) * Math.min(1, dt * 4); st.idleT += dt;
    if (c.mode === 'enter') { const t = st.t / 2.7, u = clamp((t - 0.26) / 0.56); car.setDoor?.(t < 0.86 ? ss(0.1, 0.28, t) : 1 - ss(0.88, 0.98, t)); carPose(car, u, { w: ss(0.02, 0.1, t) * (1 - ss(0.3, 0.42, t)), r: 1 - ss(0.1, 0.28, t) }, ss(0.8, 0.87, t) * (1 - ss(0.96, 1, t))); if (st.t < 0.35) { rig.pose.blend(snap, 1 - ss(0, 0.35, st.t)); rig.fk(); } if (t >= 1) { car.setDoor?.(0); hookCrash(car); setMode('seat'); } }
    else if (c.mode === 'seat') carPose(car, 1, { w: 0, r: 0 }, 0);
    else if (c.mode === 'exit') { const t = st.t / 2.4, u = 1 - clamp((t - 0.16) / 0.6); car.setDoor?.(t < 0.8 ? ss(0.05, 0.2, t) : 1 - ss(0.84, 0.97, t)); carPose(car, u, { w: ss(0.76, 0.84, t) * (1 - ss(0.96, 1, t)), r: 1 - ss(0.84, 0.97, t) }, ss(0, 0.06, t) * (1 - ss(0.2, 0.32, t)));
      if (t >= 1) { car.setDoor?.(0); const p = fromCar(V(doorX(car), 0, doorZ(car)), car); snap.copy(rig.pose); snap.hips.sub(V(doorX(car), 0, doorZ(car))); object.position.set(p.x, groundAt(p.x, p.z, p.y), p.z); c.heading = car.heading; object.rotation.set(0, c.heading, 0); c.car = null; unhook(car); st.mix = st.mixT = 0.35; st.idle = IDLE; setMode('move'); } }
  }
  // the car's own crash event hurts whoever sits in it
  const hooks = new Map(); function hookCrash(car) { const prev = car.onCrash; hooks.set(car, prev); car.onCrash = (dv, dir) => { prev?.(dv, dir); c.crash(dv, dir); }; } function unhook(car) { if (hooks.has(car)) { car.onCrash = hooks.get(car); hooks.delete(car); } }
  c.crash = (dv, dir) => { if (c.mode !== 'seat') return; st.flinchV.x += clamp(dv * 1.1, 0, 9); const d = Math.max(0, dv - 4) ** 2 * 0.42; if (d > 0) { c.hurt(d * 0.45, 'torso', V(0, 0, -1)); if (d > 6 && c.alive) c.hurt(d * 0.4, 'head', V(0, 0, -1).applyAxisAngle(Y, c.heading)); if (d > 18 && c.alive) c.hurt(d * 0.15, Math.random() < 0.5 ? 'legL' : 'legR', V(0, 0, -1)); } };
  c.dispose = () => { gone = true; scene.remove(object); if (clone) { rig?.meshes.concat(lod.flatMap((l) => l.m)).forEach((m) => { m.skeleton.dispose(); m.material.dispose(); }); return; } object.traverse((o) => { o.geometry?.dispose(); [].concat(o.material || []).forEach((m) => { m.map?.dispose(); m.normalMap?.dispose(); m.roughnessMap?.dispose(); m.dispose(); }); }); };
  return c;
}
