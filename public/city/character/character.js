// The person on foot: natural walking and running, tiredness, injuries, falling, getting up, getting in and out of a car.
// Metres, Y up, +Z forward, `position` is the point between the feet. No physics library.
//   const c = createCharacter({ THREE, GLTFLoader, scene, city, base: './' }); await c.ready; c.cars = [car];
// Crowd use: lods: [{ url, distance }], clone (SkeletonUtils.clone), gait: 'f' for the women's recordings; files are fetched once.
// wear: any of 'doppi', 'iroqi' (coloured doppi), 'chopon', 'atlas'; the player's own character has a doppi unless wear is given.
//   c.step(dt, { x, z, gait: 'walk' | 'run' | 'sprint', jump })   x,z = where to go, world axes, length 0..1
// To use another model: pass model: 'my-model.glb' (any humanoid skeleton with Mixamo, Rocketbox or Unreal bone names).
import { Motion, Rig, Pose, fuse } from './rig.js';
import { Ragdoll, REGION, carBoxes } from './ragdoll.js';
import { woundable } from './wounds.js';
import { dress } from './national.js';
import { createSeat } from './table.js';

const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v)), lerp = (a, b, t) => a + (b - a) * t;
const ss = (a, b, v) => { const t = clamp((v - a) / (b - a)); return t * t * (3 - 2 * t); };
const wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a));
const GAITS_OF = { '': [['walkSlow', 0.82], ['walk', 1.4], ['jog', 2.41], ['run', 3.07], ['sprint', 5.84]], f: [['fWalkSlow', 0.89], ['fWalk', 1.29], ['fJog', 2.27], ['fRun', 3.16], ['fSprint', 5.38]] };
const files = new Map(), once = (k, f) => { if (!files.has(k)) files.set(k, f().catch((e) => { files.delete(k); throw e; })); return files.get(k); };
const CAR = { width: 1.735, length: 4.48, height: 1.51 };

export function createCharacter({ THREE: T, GLTFLoader, scene, city, base = './', model = null, lods = null, clone = null, gait = '', walks = null, height = null, sound = null, wear = clone ? [] : ['doppi'] }) {
  const V = (x = 0, y = 0, z = 0) => new T.Vector3(x, y, z), Q = () => new T.Quaternion(), X = V(1), Y = V(0, 1), Z = V(0, 0, 1);
  const rx = (a) => Q().setFromAxisAngle(X, a), ry = (a) => Q().setFromAxisAngle(Y, a), rz = (a) => Q().setFromAxisAngle(Z, a);
  const object = new T.Group(), lean = new T.Group(); object.add(lean); object.name = 'character'; scene.add(object);
  const GAITS = GAITS_OF[gait].map((g) => [...g]); for (const [i, n, v] of walks || []) GAITS[i] = [n, v]; const IDLE = gait === 'f' ? 'fIdle' : 'idle';
  let rig, mot, rag, skin, I, base0, tmp, tmp2, tmp3, snap, lod = [], ready = false, gone = false;

  const c = { object, position: object.position, heading: 0, speed: 0, vy: 0, grounded: true, mode: 'move', health: 100, stamina: 100, exhausted: false, alive: true,
    injury: { head: 0, torso: 0, armL: 0, armR: 0, legL: 0, legR: 0 }, cars: [], car: null, sound, lookAt: null, layers: [], act: null, more: null, onHurt: null, onDeath: null, onMode: null };
  const st = { stride: 0, idleT: 0, idle: IDLE, idleW: 0, idleNext: 6, breath: 0, effort: 0, drop: 0, dropV: 0, turnV: 0, acc: 0, leanX: 0, leanZ: 0, flinch: V(), flinchV: V(), air: 0, jumpT: -1, hands: 0, hold: 0, t: 0, regen: 0, heart: 0, footH: { L: 0, R: 0 }, vel: V(), slideT: 0, look: 0, lookP: 0, sway: V(), dir: 0, legYaw: 0, down: 1, lift: 0, off: null, back: false, actW: 0, actT: 0, actName: null, plant: { L: plant(), R: plant() } };
  function plant() { return { on: false, x: 0, z: 0, yaw: 0, ox: 0, oz: 0, oy: 0, step: -1, dur: 0.3, fx: 0, fz: 0, fy: 0, lift: 0, ax: 0, az: 0 }; }
  const setMode = (m) => { if (m !== 'toCar' && m !== 'enter' && m !== 'ride' && m !== 'exit') c.riding = null; c.mode = m; st.t = 0; c.onMode?.(m); };
  const groundAt = (x, z, y) => city?.heightAt?.(x, z, y) ?? 0;

  // ---------- loading: the light version first, the detailed one after it
  const file = (u) => new GLTFLoader().loadAsync(base + u).then((g) => { fuse(T, g.scene); return g; }), load = (u) => (clone ? once(base + u, () => file(u)).then((g) => { const scene = clone(g.scene); scene.traverse((o) => { if (o.isMesh) o.material = o.material.clone(); }); return { scene }; }) : file(u));
  c.ready = (async () => {
    const [j, b, g] = await Promise.all([once(base + 'motion.json', () => fetch(base + 'motion.json').then((r) => r.json())), once(base + 'motion.bin', () => fetch(base + 'motion.bin').then((r) => r.arrayBuffer())), load(model || lods?.at(-1).url || 'person.lod1.glb')]);
    build(j, b, g.scene);
    if (lods) { const L = lods.length - 1; lod = [{ m: rig.meshes, d: 0 }]; Promise.all(lods.slice(0, L).map((l) => load(l.url))).then((g) => { if (gone) return; const near = g.map((x) => adopt(x.scene)); lod = [...near.map((m, i) => ({ m, d: lods[i].distance })), { m: rig.meshes, d: lods[L].distance }]; clothe(near[0] || rig.meshes, ['chopon', 'atlas'], lods[0].url); }).catch((e) => console.warn('character detail', e)); }
    else if (!model) { lod = [{ m: rig.meshes, d: 0 }]; Promise.all([load('person.lod0.glb'), load('person.lod2.glb')]).then(([near, far]) => { const a = adopt(near.scene), f = adopt(far.scene); lod = [{ m: a, d: 0 }, { m: rig.meshes, d: 14 }, { m: f, d: 45 }]; c.detail = 'full'; }).catch((e) => console.warn('character detail', e)); }
    return c;
  })();
  // extra clips (json.clips, bin); may be called before or after `ready`
  const ready0 = []; c.addClips = (clips, bin) => { if (mot) mot.add(clips, bin); else ready0.push([clips, bin]); };
  const worn = [], seed = Math.random(); function clothe(meshes, kinds, key) { const list = wear.filter((w) => kinds.includes(w)); if (!list.length) return; const d = dress(T, { rig, meshes, wear: list, key, seed }); if (d.plane) skin.uniforms.uHat.value.copy(d.plane); worn.push(...d.meshes); c.worn = worn; }
  function adopt(root) { const out = []; root.traverse((o) => o.isSkinnedMesh && out.push(o)); const byName = Object.fromEntries(rig.write.map((w) => [w.b.name, w.b])); const sk = out[0].skeleton, one = new T.Skeleton(sk.bones.map((b) => byName[b.name]), sk.boneInverses); // one skin per file
    out.forEach((m) => { m.removeFromParent(); m.bind(one, new T.Matrix4()); m.castShadow = m.receiveShadow = true; m.frustumCulled = false; m.visible = false; rig.holder.add(m); }); skin.add(out); return out; }
  function build(json, bin, root) {
    mot = new Motion(T, json, bin); rig = new Rig(T, root, mot, height); I = rig.idx; if (clone) rig.meshes.forEach((m) => { if (m.skeleton.bones.length === rig.meshes[0].skeleton.bones.length) m.skeleton = rig.meshes[0].skeleton; }); lean.add(rig.holder); skin = woundable(T, rig.meshes); skin.uniforms.uUnit.value = 1;
    base0 = new Pose(T, rig.N); tmp = new Pose(T, rig.N); tmp2 = new Pose(T, rig.N); tmp3 = new Pose(T, rig.N); snap = new Pose(T, rig.N); rag = new Ragdoll(T, rig, city); for (const m of ready0) mot.add(...m); flights();
    clothe(rig.meshes, lods ? ['doppi', 'iroqi'] : wear, lods?.at(-1).url); c.rig = rig; c.motion = mot; c.ragdoll = rag; c.skin = skin; ready = true; locomotion(rig.pose, 0); finish(0); rig.apply();
  }
  c.updateDetail = (camera) => { const d = camera.position.distanceTo(object.position); let k = 0; lod.forEach((l, i) => { if (d >= l.d) k = i; }); if (clone && d > 14) { const e = camera.matrixWorld.elements, o = camera.position, q = object.position; if ((o.x - q.x) * e[8] + (o.y - q.y) * e[9] + (o.z - q.z) * e[10] < d * 0.36) k = -1; } if (clone) worn.forEach((m) => { m.visible = k >= 0; }); lod.forEach((l, i) => l.m.forEach((m) => { m.visible = i === k; })); c.lod = k; c.distance = d; };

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
    if (st.actW > 0.001 && mot.clips[st.actName]) out.blend(mot.sample(st.actName, st.actT, tmp3), ss(0, 1, st.actW));
    const mv = ss(0.02, 0.75, s); if (mv <= 0) return out;
    let i = 0; while (i < GAITS.length - 2 && s > GAITS[i + 1][1]) i++; const u = clamp((s - GAITS[i][1]) / (GAITS[i + 1][1] - GAITS[i][1])), a = GAITS[i][0], b = GAITS[i + 1][0];
    let len = lerp(mot.strideLength(a), mot.strideLength(b), u); const lw = ss(0.12, 0.55, leg), lr = ss(1.3, 2.4, s);
    if (lw > 0) len = lerp(len, lerp(mot.strideLength('limp'), mot.strideLength('limpRun'), lr), lw);
    const dz = c.injury.head > 0.35 && s < 2 ? ss(0.35, 0.8, c.injury.head) * 0.7 : 0; if (dz) len = lerp(len, mot.strideLength('drunk'), dz);
    const old = st.stride; st.stride += (st.back ? -1 : 1) * dt * s / Math.max(0.5, len); const ph = st.stride % 1, n = Math.floor(st.stride);
    mot.sampleStride(a, ph, n, tmp); if (u > 0) tmp.blend(mot.sampleStride(b, ph, n, tmp2), u);
    if (lw > 0) { mot.sampleStride(lr > 0.5 ? 'limpRun' : 'limp', ph, n, tmp2, mirrorLimp()); if (lr > 0 && lr < 1) tmp2.blend(mot.sampleStride(lr > 0.5 ? 'limp' : 'limpRun', ph, n, tmp3, mirrorLimp()), Math.min(lr, 1 - lr)); tmp.blend(tmp2, lw); }
    if (dz) tmp.blend(mot.sampleStride('drunk', ph, n, tmp2), dz);
    if (Math.abs(st.legYaw) > 0.02) sidestep(tmp, st.legYaw);
    out.blend(tmp, mv);
    // a phone stays at the ear while walking
    if (st.actW > 0.001 && /phone|text/i.test(st.actName)) { mot.sample(st.actName, st.actT, tmp3); for (let k = I.clavicleR; k < rig.N; k++) if (!/thigh|calf|foot|toe/.test(mot.names[k])) out.n[k].slerp(tmp3.n[k], st.actW * mv); out.n[I.neck].slerp(tmp3.n[I.neck], st.actW * 0.7); out.n[I.head].slerp(tmp3.n[I.head], st.actW * 0.7); }
    for (const off of [0.06, 0.56]) if (Math.floor(old - off) !== Math.floor(st.stride - off) && s > 0.35) sound?.step(s, leg > 0.3 && (off < 0.5) === (c.injury.legL > c.injury.legR) ? leg : 0);
    return out;
  }

  // walking sideways or backwards while the chest keeps facing ahead: the stride turns, the hips follow half way
  function sidestep(p, a) {
    rig.fk(p); const { P, D } = rig, h = p.hips, F = {}, d = {}, h2 = a * 0.5; for (const [s, m] of [['L', 1], ['R', -1]]) { const w = 0.1 * mot.scale * m, f = P[I['foot' + s]].clone().sub(h); f.x -= w; f.applyAxisAngle(Y, a); f.add(V(w, 0, 0).applyAxisAngle(Y, h2)); F[s] = f.add(h); d[s] = D[I['foot' + s]].clone().premultiply(ry(h2)); }
    p.n[0].premultiply(ry(h2)); for (const b of ['spine', 'spine1']) p.n[I[b]].premultiply(ry(-h2 / 2)); rig.fk(p);
    for (const s of ['L', 'R']) { rig.reach(I['thigh' + s], I['calf' + s], I['foot' + s], F[s], knee(s), 1, p); rig.setD(I['foot' + s], d[s], p); rig.fk(p); }
  }

  // breathing, tired and hurt posture, recoil and balance: added on top of the recorded motion
  function overlay(dt, moving = true) {
    const b = Math.sin(st.breath * 2 * Math.PI - Math.PI / 2) * 0.5 + 0.5, e = st.effort, amp = 0.012 + 0.085 * e, inj = c.injury;
    const slump = e * 0.2 * (1 - ss(3.5, 5.5, c.speed)) + inj.torso * 0.22 + (1 - c.health / 100) * 0.1;
    turn('spine', rx(slump * 0.5 + st.flinch.x * 0.4 + st.sway.x * 0.4)); turn('spine1', rx(slump * 0.45 - b * amp * 0.45 + st.flinch.x * 0.35).multiply(rz(st.flinch.z * 0.4 + st.sway.z * 0.5)).multiply(ry(st.flinch.y * 0.5))); turn('spine2', rx(slump * 0.25 - b * amp * 0.75 + st.flinch.x * 0.25).multiply(rz(st.flinch.z * 0.3)));
    for (const [s, k] of [['L', 1], ['R', -1]]) { turn('clavicle' + s, rz(k * b * amp * 0.9)); turn('upperArm' + s, rz(k * (b * amp * 0.35))); }
    turn('neck', rx(-slump * 0.45 + b * amp * 0.5 - st.flinch.x * 0.3 - st.lookP * 0.4).multiply(ry(st.look * 0.45)).multiply(rz(-st.flinch.z * 0.3))); turn('head', rx(-slump * 0.2 + b * amp * 0.35 + inj.head * 0.12 - st.lookP * 0.5).multiply(ry(st.look * 0.5)).multiply(rz(inj.head * 0.1)));
  }
  // Feet on the ground. A foot that carries weight stays where it was put; standing still, the feet are only moved by
  // taking a step. Hips go down for landings and uneven ground.
  function feet(dt) {
    rig.fk(); const P = rig.P, w = c.grounded ? 1 - ss(2.5, 5, c.speed) * 0.7 : 0, FT = { L: P[I.footL].clone(), R: P[I.footR].clone() }, rot = {}; let low = 0, moved = false;
    const cs = Math.cos(c.heading), sn = Math.sin(c.heading), ox = object.position.x, oz = object.position.z, on = dt > 0 && c.grounded && c.mode !== 'ragdoll' && (c.distance ?? 0) < 30, still = c.speed < 0.25, ankle = mot.rest[I.footL].y * mot.scale;
    for (const s of ['L', 'R']) { const f = FT[s], p = st.plant[s], q = st.plant[s === 'L' ? 'R' : 'L'], wx = ox + f.x * cs + f.z * sn, wz = oz - f.x * sn + f.z * cs, sp = dt > 0 ? Math.hypot(wx - p.ax, wz - p.az) / dt : 0; p.ax = wx; p.az = wz;
      const down = on && (still || (f.y < ankle + (p.on ? 0.045 : 0.03) && sp < (p.on ? 0.75 : 0.5) + c.speed * 0.22)); // low, and nearly standing in the recording
      if (!on) { p.on = false; p.step = -1; p.ox = p.oz = p.oy = 0; continue; }
      let lift = 0;
      if (p.step >= 0) { // a step on the spot
        p.step += dt / p.dur; const u = Math.min(1, p.step), e = 1 - u * u * (3 - 2 * u); p.ox = p.fx * e; p.oz = p.fz * e; p.oy = p.fy * e; lift = Math.sin(Math.PI * u) * p.lift; if (u >= 1) { p.step = -1; p.on = false; sound?.step(0.5); } else if (!still) { p.step = -1; p.on = false; } }
      if (p.step < 0) {
        if (down) { if (!p.on) { p.on = true; p.x = wx + p.ox; p.z = wz + p.oz; p.yaw = c.heading + p.oy; } p.ox = p.x - wx; p.oz = p.z - wz; p.oy = wrap(p.yaw - c.heading); const d = Math.hypot(p.ox, p.oz), far = d > 0.13 || Math.abs(p.oy) > 0.5;
          if (still) { if (q.step < 0 && (far || (d > 0.045 && st.calm > 0.35)) && (Math.hypot(q.ox, q.oz) + Math.abs(q.oy) * 0.25 <= d + Math.abs(p.oy) * 0.25 + 0.01)) { p.step = 0; p.fx = p.ox; p.fz = p.oz; p.fy = p.oy; const big = Math.min(1, d / 0.3 + Math.abs(p.oy) / 1.6); p.dur = lerp(0.34, 0.24, big); p.lift = lerp(0.035, 0.085, big); }
            const m = 0.34; if (d > m) { p.x = wx + p.ox * m / d; p.z = wz + p.oz * m / d; } if (Math.abs(p.oy) > 1.05) p.yaw = c.heading + Math.sign(p.oy) * 1.05; }
          else if (d > 0.16 || Math.abs(p.oy) > 0.75) { const k = Math.min(1, dt * 14); p.x -= p.ox * k; p.z -= p.oz * k; p.yaw -= p.oy * k; } }
        else { p.on = false; const k = Math.exp(-dt * 11); p.ox *= k; p.oz *= k; p.oy *= k; } }
      if (Math.abs(p.ox) + Math.abs(p.oz) + Math.abs(p.oy) + lift > 0.001) { moved = true; f.x += p.ox * cs - p.oz * sn; f.z += p.ox * sn + p.oz * cs; f.y += lift; rot[s] = p.oy; } }
    st.calm = still && st.plant.L.step < 0 && st.plant.R.step < 0 ? (st.calm || 0) + dt : 0;
    for (const s of ['L', 'R']) { const f = FT[s]; let h = 0; if (w > 0 && city?.heightAt) { const p = f.clone().applyAxisAngle(Y, c.heading).add(object.position); h = clamp(groundAt(p.x, p.z, object.position.y) - object.position.y, -0.32, 0.32) * w; } st.footH[s] += (h - st.footH[s]) * Math.min(1, dt * 16); f.y += st.footH[s]; low = Math.min(low, st.footH[s]); }
    const d = st.drop - low; if (!moved && Math.abs(d) < 0.002 && Math.abs(st.footH.L) + Math.abs(st.footH.R) < 0.002) return;
    // the weight moves over the standing foot during a step
    if (still) for (const [s, m] of [['L', -1], ['R', 1]]) if (st.plant[s].step >= 0) { const k = Math.sin(Math.PI * Math.min(1, st.plant[s].step)); rig.pose.hips.x += m * 0.035 * k; rig.pose.hips.y -= 0.012 * k; }
    rig.pose.hips.y -= d; if (st.drop > 0.02) { turn('hips', rx(st.drop * 0.9)); rig.pose.hips.z -= st.drop * 0.28; } rig.fk();
    for (const s of ['L', 'R']) { if (rot[s]) { const D = rig.D[I['foot' + s]].clone().premultiply(ry(rot[s])), pole = knee(s).applyAxisAngle(Y, rot[s] * 0.6); foot(s, FT[s], 1, pole); rig.setD(I['foot' + s], D); rig.fk(); } else foot(s, FT[s]); }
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

  // ---------- being hurt
  const wound = (region, dirWorld, size) => { // find the skin point facing the blow
    const bone = { head: 'head', torso: 'spine1', armL: 'foreArmL', armR: 'foreArmR', legL: 'calfL', legR: 'calfR' }[region], r = { head: 0.085, torso: 0.13, armL: 0.045, armR: 0.045, legL: 0.06, legR: 0.06 }[region]; const k = I[bone];
    const p = rig.restT[k].clone(); if (region === 'head') p.y += 0.09 + Math.random() * 0.05; else if (region === 'torso') p.y += Math.random() * 0.22 - 0.04; else { const nx = rig.restT[I[bone.replace('foreArm', 'hand').replace('calf', 'foot')]]; p.lerp(nx, Math.random() * 0.6 - 0.15); }
    const d = dirWorld.clone().applyAxisAngle(Y, -c.heading).negate().applyQuaternion(rig.D[k].clone().multiply(rig.align[k]).invert()); d.y *= 0.3; if (d.lengthSq() < 1e-4) d.set(0, 0, 1); d.normalize(); p.addScaledVector(d, r);
    skin.mark(rig.bindInvPos(p), size * (region === 'head' ? 0.55 : 1)); };
  c.hurt = (amount, region = 'torso', dir = V(0, 0, -1), blood = true) => {
    if (!c.alive || amount <= 0) return; c.health = Math.max(0, c.health - amount); c.injury[region] = clamp(c.injury[region] + amount / 38); st.regen = -8;
    if (ready && blood && amount > 5) wound(region, dir, clamp(0.05 + amount * 0.0028, 0.06, 0.2)); c.onHurt?.({ amount, region }); if (c.health <= 0) die(); };
  function die() { c.alive = false; if (c.mode === 'seat' && c.car?.bike) { const k = c.car, v = st.vel.copy(views.get(k)?.vel ?? V()).clone(); k.rider = false; thrown(k, v); } else if (c.mode !== 'ragdoll' && c.mode !== 'seat' && c.mode !== 'ride') fall(() => st.vel.clone()); c.onDeath?.(); }
  function fall(vel) { if (!ready) return; object.updateMatrixWorld(true); rig.fk(); const M = lean.matrixWorld, P = rig.P.map((p) => p.clone().applyMatrix4(M)), h = V(0, 0.11, 0.02).applyQuaternion(rig.D[I.head]).add(rig.P[I.head]).applyMatrix4(M); rag.city = city; rag.start(P, h, vel); setMode('ragdoll'); st.felt = {}; st.fell = { at: rag.center(V()), v: 0, sum: 0, was: null }; c.grounded = true; }
  // a blow: impulse in N·s (world), point in world. Small ones rock the body, bigger ones knock it over.
  c.hit = ({ impulse, point = null, damage = null }) => { if (!ready || c.car) return; const dv = impulse.clone().divideScalar(78), v = dv.length(), y = point ? point.y - object.position.y : 1.1; const l = dv.clone().applyAxisAngle(Y, -c.heading);
    const region = y > 1.5 ? 'head' : y > 0.85 ? 'torso' : (l.x > 0 ? 'legR' : 'legL'); st.flinchV.x += l.z * 2.4; st.flinchV.z -= l.x * 2.4; st.flinchV.y += l.x; c.hurt(damage ?? Math.max(0, (v - 0.8) * 9), region, dv.clone().normalize());
    if (c.mode === 'move' || c.mode === 'getup') { if (v > 2.2 || !c.alive) fall((j, p) => st.vel.clone().addScaledVector(dv, 0.5 + 0.9 * Math.exp(-((p.y - object.position.y - y) ** 2) * 6))); else { st.vel.add(dv); st.push = 0.45; } } };
  c.knockDown = (v = V(0, 0, 0)) => fall((j, p) => st.vel.clone().add(v.clone().multiplyScalar(0.5 + (p.y - object.position.y) * 0.5)));
  c.revive = (x = c.position.x, z = c.position.z, heading = c.heading) => { const k = c.car; if (k) { unhook(k); k.setDoor?.(0); if (k.bike) k.rider = false; } sitting?.end(); sitting = null; Object.assign(c, { health: 100, stamina: 100, exhausted: false, alive: true, heading, speed: 0, vy: 0, car: null }); for (const k in c.injury) c.injury[k] = 0; object.position.set(x, groundAt(x, z, 0), z); st.vel.set(0, 0, 0); st.flinch.set(0, 0, 0); st.flinchV.set(0, 0, 0); st.drop = st.dropV = st.hands = 0; object.rotation.set(0, heading, 0); skin?.clear(); setMode('move'); };
  c.heal = (amount) => { c.health = Math.min(100, c.health + amount); for (const k in c.injury) c.injury[k] = Math.max(0, c.injury[k] - amount / 60); };

  // ---------- at the low table (xontaxta): cross-legged on the ko'rpacha, green tea from a piyola, osh from the lagan
  let sitting = null, left = null;
  // seat: { x, y, z, heading, reach } y = height of the platform, reach = distance to the middle of the table. Stands up when asked to move, or with c.rise().
  c.sit = (seat) => { if (!ready) return false; c.revive(seat.x, seat.z, seat.heading); object.position.y = seat.y ?? groundAt(seat.x, seat.z, 0); left?.clear(); left = sitting = createSeat({ T, rig, mot, object, seat: { reach: 0.8, ...seat }, turn, hand, foot, knee }); st.stamina = 100; lean.quaternion.identity(); st.leanX = st.leanZ = 0; setMode('sit'); table(1 / 60, {}); rig.apply(); return true; };
  c.rise = () => { if (c.mode === 'sit') sitting.leave = true; };
  function table(dt, input) {
    st.idleT += dt; const done = sitting.step(dt, st, sound); if (st.t > 1.2 && Math.hypot(input.x || 0, input.z || 0) > 0.4) sitting.leave = true;
    if (!done) return; snap.copy(rig.pose); mot.sample('riseSit', 0, tmp, { loop: false }); const d = V(rig.pose.hips.x - tmp.hips.x, 0, rig.pose.hips.z - tmp.hips.z).applyAxisAngle(Y, c.heading); object.position.add(d); snap.hips.x = tmp.hips.x; snap.hips.z = tmp.hips.z; sitting.end(); sitting = null;
    st.up = { name: 'riseSit', mirror: false, t: 0, dur: mot.clips.riseSit.dur, rate: 1.15, back: 0.16 }; setMode('getup'); }

  // ---------- cars
  const views = new Map();
  const view = (car, dt) => { let v = views.get(car); if (!v) views.set(car, (v = { car, vel: V(), last: car.position.clone(), size: car.size || CAR, position: car.position })); if (car.velocity) v.vel.copy(car.velocity); else if (dt > 0) v.vel.copy(car.position).sub(v.last).divideScalar(dt); if (v.vel.length() > 90) v.vel.set(0, 0, 0); v.last.copy(car.position); v.heading = car.heading; v.boxes ||= carBoxes(v.size); return v; };
  const toCar = (p, car) => p.clone().sub(car.position).applyAxisAngle(Y, -car.heading), fromCar = (p, car) => p.clone().applyAxisAngle(Y, car.heading).add(car.position);
  function carTouch(v) {
    const p = toCar(object.position, v), r = 0.27, hw = v.size.width / 2 + r, hl = v.size.length / 2 + r; if (Math.abs(p.x) > hw || Math.abs(p.z) > hl || p.y > v.size.height || p.y < -1.7) return;
    const ox = hw - Math.abs(p.x), oz = hl - Math.abs(p.z), rel = v.vel.clone().sub(st.vel), rl = rel.clone().applyAxisAngle(Y, -v.heading); let n; const frontal = Math.abs(rl.z) > 1.5 && oz < Math.abs(rl.z) * 0.12 + 0.3;
    n = frontal || oz < ox ? V(0, 0, Math.sign(p.z)) : V(Math.sign(p.x), 0, 0); const vn = rl.dot(n); if (n.z) p.z = n.z * hl; else p.x = n.x * hw; const w = fromCar(p, v); object.position.x = w.x; object.position.z = w.z; const nw = n.clone().applyAxisAngle(Y, v.heading);
    // only the car's own speed can hurt: running into a parked car is a bump, a slow car shoves, a faster one knocks over
    const by = v.vel.dot(nw), own = Math.max(0, -st.vel.dot(nw)); if (by > 3.2) return struck(v, nw, by + Math.min(own, by) * 0.5);
    const l = nw.clone().applyAxisAngle(Y, -c.heading); if (own > 0.3) { if (own > 2 && !(st.bump > 0)) { sound?.thud(own * 0.6); st.flinchV.x += l.z * own * 0.7; st.flinchV.z -= l.x * own * 0.7; } st.bump = 0.6; c.speed = Math.max(0, c.speed - own * 0.35); st.vel.addScaledVector(nw, own); }
    if (by > 0.5 && vn > 0.5) { st.vel.addScaledVector(nw, Math.max(0, by - st.vel.dot(nw))); st.push = 0.4; st.flinchV.x += l.z * vn; st.flinchV.z -= l.x * vn; }
  }
  // struck by a car: the bumper takes the legs, the body folds over the bonnet
  function struck(v, n, vn) {
    const kmh = vn * 3.6, l = n.clone().applyAxisAngle(Y, -c.heading), side = l.x > 0 ? 'legR' : 'legL', D = Math.max(0, vn - 1.5) ** 2 * 0.42; const y0 = object.position.y, lead = 0.95;
    fall((j, p) => { const h = p.y - y0, k = h < lead ? 0.92 : lerp(0.72, 0.18, clamp((h - lead) / 0.75)); return st.vel.clone().multiplyScalar(0.5).addScaledVector(n, vn * k).add(V(0, h < lead ? vn * 0.1 : 0, 0)); });
    c.hurt(D * 0.45, side, n); if (c.alive) c.hurt(D * 0.2, 'torso', n); sound?.thud(vn * 1.2); v.car.applyImpulse?.(n.clone().multiplyScalar(-78 * vn * 0.8), object.position.clone().add(V(0, 0.6, 0))); c.onStruck?.({ kmh, car: v.car }); }

  // c.riding = { car, seat, side }: a passenger. side 1 left, -1 right; everything is worked out on the left and mirrored at the end
  const seatOf = (car) => c.riding?.car === car ? V(Math.abs(c.riding.seat.x), c.riding.seat.y, c.riding.seat.z) : car.seat ? V(car.seat.x, car.seat.y, car.wheel ? Math.max(car.seat.z, Math.min(car.seat.z + 0.14, car.wheel.z - 0.62)) : car.seat.z) : V(0.36, 0.52, -0.02);
  const doorZ = (car) => seatOf(car).z - 0.12;
  const doorX = (car) => car.bike ? 0.62 : (car.size || CAR).width / 2 + 0.5;
  c.canEnter = (car) => c.alive && c.mode === 'move' && c.grounded && fromCar(V(doorX(car), 0, doorZ(car)), car).distanceTo(c.position) < 6 && (views.get(car)?.vel.length() ?? 0) < 1.5;
  const sideOf = (car) => c.riding?.car === car ? c.riding.side : 1, doorTo = (car, v) => { if (c.riding?.car === car) car.setSeatDoor?.(c.riding.n, v); else car.setDoor?.(v); };
  // passenger seats in car space: car.seats [[x, y, z], ...] when the car has them, otherwise the usual three of a saloon
  c.seatsOf = (car) => { if (car.bike || !car.seat) return []; const s = car.seat, z = car.size || CAR; return (car.seats || (z.length < 6 ? [[-Math.abs(s.x), s.y, s.z], [Math.abs(s.x) * 0.95, s.y + 0.02, s.z - 0.8], [-Math.abs(s.x) * 0.95, s.y + 0.02, s.z - 0.8]] : [])).map((q) => V(...q)); };
  const doorOf = (car, q) => fromCar(V((q.x < 0 ? -1 : 1) * doorX(car), 0, q.z - 0.12), car);
  // nearest free passenger seat within reach, or -1. taken: seat numbers somebody already sits in
  c.nearestSeat = (car, taken = []) => { if (!c.alive || c.mode !== 'move' || !c.grounded || (views.get(car)?.vel.length() ?? car.velocity?.length?.() ?? 0) > 1.5) return -1; let best = -1, d = 4.5; c.seatsOf(car).forEach((q, n) => { const e = doorOf(car, q).distanceTo(c.position); if (e < d && !taken.includes(n)) { d = e; best = n; } }); return best; };
  // get in as a passenger: walks to the door, sits down, then mode 'ride'. now: already in the seat (another player's person)
  c.ride = (car, n = c.nearestSeat(car), { now = false } = {}) => { const seat = c.seatsOf(car)[n]; if (!ready || !seat || !c.alive || (!now && (c.mode !== 'move' || c.nearestSeat(car) < 0))) return false; if (now && c.car) unhook(c.car); c.car = car; c.riding = { car, n, seat, side: seat.x < 0 ? -1 : 1 }; if (now) { st.cv = null; hookCrash(car); } setMode(now ? 'ride' : 'toCar'); return true; };
  // get out. jump: out of a moving car, now: the car is gone, simply stand there
  c.leave = ({ jump = false, now = false } = {}) => { const r = c.riding; if (!r || !c.car || !c.alive) return false; const car = r.car, v = views.get(car)?.vel ?? V(); if (now) { rig.apply(); c.heading = car.heading; const p = doorOf(car, r.seat); unhook(car); object.position.set(p.x, groundAt(p.x, p.z, p.y), p.z); object.rotation.set(0, c.heading, 0); st.vel.set(0, 0, 0); c.speed = 0; snap.copy(rig.pose); snap.hips.x = snap.hips.z = 0; c.car = null; st.mix = st.mixT = 0.3; st.idle = IDLE; setMode('move'); return true; }
    if (c.mode !== 'ride') return false; if (v.length() > 1) { if (!jump) return false; const fast = v.length(); thrown(car, v.clone().add(V(r.side * 2.4, 0.6, 0).applyAxisAngle(Y, car.heading))); c.hurt(Math.max(0, fast - 4) ** 2 * 0.13, r.side > 0 ? 'armL' : 'armR', V(0, -1, 0)); return true; } setMode('exit'); return true; };
  c.enter = (car) => { if (!c.canEnter(car)) return false; c.car = car; setMode('toCar'); return true; };
  c.exit = () => { if (c.mode !== 'seat' || !c.alive) return false; if ((views.get(c.car)?.vel.length() ?? 0) > (c.car.bike ? 2.5 : 1)) return false; setMode('exit'); return true; };
  // body in car space. u: 0 standing by the door .. 1 seated; d: door 0..1; h: reaching for the handle
  function carPose(car, u, h, close) {
    const guest = c.riding?.car === car, back = guest && c.riding.seat.z < (car.seat?.z ?? 0) - 0.4; const s = seatOf(car), k = mot.scale, x0 = doorX(car), p = rig.pose, w = ss(0.1, 0.75, u); mot.sample('idle', st.idleT, p); mot.sample('sit', st.t % 6, tmp); const standY = p.hips.y; p.blend(tmp, w); p.n[0].slerp(Q(), w);
    const a = ss(0, 0.45, u), b = ss(0.25, 0.8, u), e = ss(0.6, 1, u); p.hips.set(lerp(lerp(x0, s.x + 0.42, a), s.x, b), lerp(lerp(standY, 0.72, a), s.y, ss(0.35, 0.9, u)), lerp(doorZ(car), s.z, ss(0, 0.6, u)));
    const duck = Math.sin(Math.PI * clamp(u * 1.05)), rec = -0.3 * e; p.n[0].premultiply(rx(rec * 0.8 + duck * 0.3)); turn('spine', rx(duck * 0.3 + st.sway.x * 0.5).multiply(rz(duck * 0.16))); turn('spine1', rx(duck * 0.3 + rec * 0.15 + st.sway.x * 0.5).multiply(rz(st.sway.z * 0.7 + duck * 0.12))); turn('neck', rx(duck * 0.25 - rec * 0.1 + st.flinch.x).multiply(rz(-st.sway.z * 0.6))); turn('head', rx(-rec * 0.05 + duck * 0.1 + st.flinch.x * 0.8).multiply(ry(st.look * 0.6)));
    const br = Math.sin(st.breath * 6.283) * (0.01 + 0.04 * st.effort); turn('spine2', rx(-br)); rig.fk();
    // right leg first, then the left follows the body in
    const arc = (A, B, t, lift) => A.clone().lerp(B, ss(0, 1, t)).add(V(0, Math.sin(Math.PI * clamp(t)) * lift, 0)); const fy = Math.max(s.y - 0.3, 0.34), reach = back ? -0.16 : 0;
    const z0 = doorZ(car) + 0.02, R0 = V(x0 - 0.1, 0.1 * k, z0), R1 = V(s.x - 0.1, fy, s.z + 0.66 + reach), Lx = (car.size || CAR).width / 2 + 0.2, L0 = arc(V(x0 + 0.1, 0.1 * k, z0), V(Lx, 0.1 * k, z0 + 0.12), clamp((u - 0.3) / 0.2), 0.05), L1 = V(s.x + 0.12, fy - 0.02, s.z + 0.6 + reach); const gas = guest ? 0 : clamp(car.throttle ?? 0) * 0.03;
    const tr = clamp((u - 0.06) / 0.44), tl = clamp((u - 0.52) / 0.44); foot('R', arc(R0, R1.add(V(0, 0, gas)), tr, 0.26), 1, V(-0.1, 0.8, 0.7)); foot('L', arc(L0, L1, tl, 0.3), 1, V(0.15 + 0.4 * Math.sin(Math.PI * tl), 0.8, 0.7)); rig.setD(I.footR, rx(-0.5 * tr)); rig.setD(I.footL, rx(-0.35 * tl)); rig.fk();
    // hands: door, then wheel
    const wc = car.wheel ? V(car.wheel.x, car.wheel.y, car.wheel.z) : s.clone().add(V(0, 0.36, 0.43)), wr = car.wheel?.r ?? 0.185, g = clamp((car.steer ?? 0) * 1.35, -1.15, 1.15), W = (sg) => { if (guest) return s.clone().add(V(sg * 0.12, 0.19, back ? 0.3 : 0.34)); const an = sg * 1.6 + g; return wc.clone().add(V(Math.sin(an) * wr, Math.cos(an) * wr * 0.9 + 0.02, Math.cos(an) * wr * 0.42 - 0.1)); }; // the wrist sits behind the rim, the palm on it
    const door = V(lerp((car.size || CAR).width / 2 + 0.03, x0 - 0.2, 1 - h.r), 0.88, h.z ?? doorZ(car) - 0.13);
    if (h.w > 0) hand('R', door, h.w, V(-0.2, -0.8, -0.6)); hand('R', W(-1), ss(0.3, 0.75, u), V(-0.6, -0.8, -0.1)); hand('L', W(1), ss(0.65, 0.95, u) * (1 - close), V(0.6, -0.8, -0.1)); if (close > 0) hand('L', V((car.size || CAR).width / 2 - 0.09, 0.75, s.z + 0.28), close, V(0.5, -0.8, -0.2));
    if (u > 0.75) for (const [q, m] of [['L', 1], ['R', -1]]) { const gr = ss(0.75, 1, u) * (q === 'L' ? 1 - close : 1); for (const f of ['index', 'middle', 'ring', 'pinky']) for (let i = 1; i < 4; i++) rig.pose.n[I[f + i + q]].premultiply(rz(-m * (guest ? 0.16 : 0.45) * gr)); } if (sideOf(car) < 0) mirrorPose(rig.pose); rig.fk();
  }
  const mirrored = []; function mirrorPose(p) { for (let k = 0; k < rig.N; k++) (mirrored[k] ||= Q()).copy(p.n[mot.swap[k]]); for (let k = 0; k < rig.N; k++) { const q = p.n[k].copy(mirrored[k]); q.y = -q.y; q.z = -q.z; } p.hips.x = -p.hips.x; }
  // on a motorcycle. u: 0 standing on its left .. 1 in the saddle. The body leaves the upright and takes the bike's lean as it sits down.
  const qb = Q(), qy = Q(), bend = (pts, t) => { const n = pts.length - 1, f = clamp(t) * n, i = Math.min(n - 1, Math.floor(f)), v = f - i, a = pts[Math.max(0, i - 1)], b = pts[i], d = pts[i + 1], e = pts[Math.min(n, i + 2)], h = (k) => 0.5 * (2 * b[k] + (d[k] - a[k]) * v + (2 * a[k] - 5 * b[k] + 4 * d[k] - e[k]) * v * v + (3 * b[k] - a[k] - 3 * d[k] + e[k]) * v ** 3); return V(h('x'), h('y'), h('z')); };
  function bikePose(car, u, dt) {
    const k = mot.scale, p = rig.pose, s = V(car.seat.x, car.seat.y + 0.105 * k, car.seat.z + 0.02), up = ss(0.55, 1, u), v = views.get(car)?.vel.length() ?? 0, tuck = ss(6, 30, v) * 0.16;
    qy.setFromAxisAngle(Y, car.heading); qb.copy(car.object ? car.object.quaternion : qy); object.quaternion.copy(qy).slerp(qb, up); const T1 = object.quaternion.clone().invert().multiply(qb), at = (q) => V(q.x, q.y, q.z).applyQuaternion(T1), flat = object.quaternion.clone().invert().multiply(qy), level = (x, y, z) => V(x, y, z).applyQuaternion(flat);
    mot.sample('idle', st.idleT, p); mot.sample('sit', st.idleT % 6, tmp); const standY = p.hips.y; p.blend(tmp, ss(0.3, 1, u) * 0.85); p.n[0].slerp(Q(), ss(0.2, 0.8, u));
    const H = bend([V(0.62, standY, s.z + 0.02), V(0.42, standY - 0.03, s.z + 0.02), V(0.17, Math.max(standY, s.y + 0.06), s.z - 0.02), V(s.x, s.y, s.z)], u), sm = Math.sin(Math.PI * clamp(u * 1.02)); p.hips.copy(up > 0 ? H.lerp(at(s), up) : H);
    const pitch = 0.1 * up + tuck * 0.6 + 0.3 * sm, back = -0.06 * up + tuck * 0.5 + 0.16 * sm, tilt = (car.lean || 0) * up * clamp(v / 4, 0.25, 1); p.n[0].premultiply(rx(pitch).multiply(rz(-0.22 * sm)));
    turn('spine', rx(back + st.sway.x * 0.5).multiply(rz(tilt * 0.12))); turn('spine1', rx(back * 0.9 + st.sway.x * 0.4).multiply(rz(tilt * 0.12 + st.sway.z * 0.3))); turn('spine2', rx(back * 0.5 - Math.sin(st.breath * 6.283) * (0.01 + 0.03 * st.effort)).multiply(rz(tilt * 0.06)));
    turn('neck', rx(-(pitch + back) * 0.42 - 0.14 * up + st.flinch.x).multiply(ry(st.look * 0.5)).multiply(rz(tilt * 0.3))); turn('head', rx(-(pitch + back) * 0.42 - 0.12 * up + st.flinch.x * 0.6).multiply(ry(st.look * 0.6)).multiply(rz(tilt * 0.35))); rig.fk();
    // feet: the right leg swings over the back, the left one stays down until the bike moves
    st.down += ((car.standing ?? 0) - st.down) * Math.min(1, dt * 9); const an = mot.rest[I.footL].y * k, dn = Math.max(st.down, 1 - ss(0.8, 1, u)), pegL = at({ x: car.pegs.L.x + 0.03, y: car.pegs.L.y + an * 0.82, z: car.pegs.L.z - 0.05 }), pegR = at({ x: car.pegs.R.x - 0.03, y: car.pegs.R.y + an * 0.82, z: car.pegs.R.z - 0.05 });
    const gl = level(0.33, an, s.z + 0.16), L = pegL.lerp(gl, dn); L.y += Math.sin(Math.PI * dn) * 0.03; foot('L', L, 1, V(0.35 + 0.1 * dn, 0.45, 1).applyQuaternion(flat));
    const R = bend(car.stepThrough ? [V(0.5, an, s.z + 0.1), V(0.42, 0.34, s.z + 0.3), V(0.2, 0.46, s.z + 0.42), V(0, 0.46, s.z + 0.43), pegR] /* over the floor board */ : [V(0.5, an, s.z - 0.12), V(0.48, 0.42, s.z - 0.5), V(0.22, 0.98, s.z - 0.6), V(-0.2, 0.95, s.z - 0.42), V(-0.34, 0.5, s.z - 0.05), pegR], ss(0.16, 0.95, u)); foot('R', R, 1, V(-0.5 - 0.5 * Math.sin(Math.PI * clamp((u - 0.2) / 0.7)), 0.45, 1).applyQuaternion(flat)); rig.setD(I.footL, flat.clone().slerp(T1, 1 - dn).multiply(ry(0.12)).multiply(rx(0.1 * (1 - dn)))); rig.setD(I.footR, T1.clone().multiply(ry(-0.12)).multiply(rx(0.1 + 0.7 * Math.sin(Math.PI * clamp((u - 0.16) / 0.8))))); rig.fk();
    const G = car.gripsNow?.() || car.grips; for (const [q, m] of [['L', 1], ['R', -1]]) { const w = q === 'L' ? ss(0.04, 0.22, u) : ss(0.14, 0.36, u), g = at(G[q]); hand(q, g.add(V(m * 0.005, 0.045, -0.085)), w, V(m * 0.75, -0.55, -0.35)); if (w > 0.4) for (const f of ['index', 'middle', 'ring', 'pinky']) for (let i = 1; i < 4; i++) rig.pose.n[I[f + i + q]].premultiply(rz(-m * 0.55 * w)); } rig.fk();
  }
  // leaving the saddle the hard way
  function thrown(car, v) { if (c.car !== car || c.mode === 'ragdoll') return; unhook(car); c.car = null; st.off = car; st.vel.copy(v); fall(() => v.clone().add(V((Math.random() - 0.5) * 0.4, 0.3, (Math.random() - 0.5) * 0.4))); c.onThrown?.(v); }
  function onBike(dt) {
    const car = c.car; if (c.mode === 'enter' && st.lift < 1.8 && (car.down || st.lift)) { object.position.y = groundAt(object.position.x, object.position.z, car.position.y); } if (c.mode === 'seat') { if (car.rider === false && car.down) return thrown(car, views.get(car)?.vel.clone() ?? V()); return bikePose(car, 1, dt); }
    if (c.mode === 'enter') { if ((car.down && !st.picked) || (st.lift && st.lift < 1.8)) { // squat, take the bars, stand up with the bike
        st.lift += dt; st.t = 0; const u = st.lift / 1.8; object.quaternion.setFromAxisAngle(Y, car.heading); mot.sample('crouchOut', lerp(0.1, mot.clips.crouchOut.dur, ss(0.3, 1, u)), rig.pose, { loop: false }); rig.pose.hips.x += doorX(car) + 0.22 * (1 - ss(0.5, 1, u)); rig.fk();
        if (u > 0.2 && car.object && car.gripsNow) { object.updateMatrixWorld(true); const g = object.worldToLocal(car.object.localToWorld(V().copy(car.gripsNow().L))); g.y = Math.max(g.y, 0.12); hand('R', g.add(V(0.02, 0.04, -0.06)), ss(0.2, 0.4, u) * (1 - ss(0.9, 1, u) * 0.6), V(-0.4, -0.6, -0.5)); }
        if (u < 0.3) { rig.pose.blend(snap, 1 - ss(0, 0.3, u)); rig.fk(); } if (u >= 0.35 && !st.picked) { st.picked = true; car.pickUp?.(0.95); } if (st.lift >= 1.8) { snap.copy(rig.pose); if (car.down) { st.lift = 0; toSide(car, 0); } } return; }
      const t = st.t / 2, u = ss(0, 1, t); bikePose(car, u, dt); if (st.t < 0.35) { rig.pose.blend(snap, 1 - ss(0, 0.35, st.t)); rig.fk(); } if (t >= 1) { st.lift = 0; st.picked = false; car.rider = true; const prev = car.onThrow; hooks.set(car, prev); car.onThrow = (v) => { prev?.(v); thrown(car, v); }; setMode('seat'); } }
    else if (c.mode === 'exit') { if (car.rider && st.t > 0.15) car.rider = false; const t = st.t / 1.8; bikePose(car, 1 - ss(0, 1, t), dt); if (t >= 1) { unhook(car); toSide(car, doorX(car)); } }
  }
  function toSide(car, x) { const z = x ? car.seat.z : 0, p = fromCar(V(x || doorX(car), 0, z), car); snap.copy(rig.pose); if (x) snap.hips.sub(V(x, 0, z)); object.position.set(p.x, groundAt(p.x, p.z, p.y), p.z); c.heading = st.dir = car.heading; object.rotation.set(0, c.heading, 0); c.car = null; for (const q of ['L', 'R']) Object.assign(st.plant[q], plant()); st.mix = st.mixT = 0.4; st.idle = IDLE; setMode('move'); }
  function ride(car) { const o = car.object; object.position.copy(car.position); if (o) object.quaternion.copy(o.quaternion); else object.rotation.set(0, car.heading, 0); lean.quaternion.identity(); st.leanX = st.leanZ = 0; }

  // ---------- one frame
  c.step = (dt, input = {}) => {
    if (!ready || dt <= 0) return; dt = Math.min(dt, 0.1); st.t += dt; const cars = c.cars.map((k) => view(k, dt)); vitals(dt, input);
    if (c.mode === 'move' || c.mode === 'toCar') walk(dt, input, cars);
    else if (c.mode === 'ragdoll') tumble(dt, cars, input);
    else if (c.mode === 'getup') rise(dt, cars);
    else if (c.mode === 'sit') table(dt, input);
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
    if (c.car && (c.mode === 'seat' || c.mode === 'ride') && c.car.burning && c.alive) { c.hurt(dt * 7, 'torso', Z, false); skin.uniforms.uSoot.value = clamp(skin.uniforms.uSoot.value + dt * 0.08, 0, 0.8); }
  }
  c.maxSpeed = () => { const leg = weightSeverity(); let m = lerp(6, 3.45, ss(0.15, 0.45, leg)); m = lerp(m, 0.75, ss(0.38, 0.62, leg)); m *= lerp(0.72, 1, ss(0, 45, c.stamina)); if (c.exhausted) m = Math.min(m, 1.25); if (c.health < 25) m = Math.min(m, 1.1); return Math.min(m, lerp(6, 2.2, ss(0.4, 0.9, c.injury.torso))); };
  function walk(dt, input, cars) {
    let ix = input.x || 0, iz = input.z || 0, gait = input.gait || 'run', face = null;
    if (c.mode === 'toCar') { // walk round to the driver's door
      const car = c.car, sd = sideOf(car), p = toCar(object.position, car), hw = (car.size || CAR).width / 2, hl = (car.size || CAR).length / 2, T0 = V(doorX(car), 0, doorZ(car)); p.x *= sd; let g = T0; if (p.x < hw + 0.12) { const e = (p.z > 0 ? 1 : -1) * (hl + 0.5); g = Math.abs(p.z) < hl + 0.25 ? V(Math.min(p.x, -hw - 0.5), 0, e) : V(hw + 0.55, 0, e); }
      const d = g.clone().sub(p); d.y = 0; const far = d.length(); if (ix || iz ? st.t > 0.4 && Math.hypot(input.x || 0, input.z || 0) > 0.5 : st.t > 9) { c.car = null; setMode('move'); } else if (g === T0 && far < 0.13) { ix = iz = 0; face = car.heading; if (Math.abs(wrap(face - c.heading)) < 0.12 && c.speed < 0.25) return beginEnter(car); } else { d.x *= sd; d.normalize().applyAxisAngle(Y, car.heading); const m = g === T0 ? clamp(far * 1.4, 0.35, 1) : 1; ix = d.x * m; iz = d.z * m; gait = far > 2.2 || g !== T0 ? 'run' : 'walk'; }
      if ((views.get(car)?.vel.length() ?? 0) > 2) { c.car = null; setMode('move'); }
    }
    const mag = Math.min(1, Math.hypot(ix, iz)), top = Math.min(c.maxSpeed(), { walk: 1.4, run: 3.05, sprint: 6 }[gait]); let want = mag * top; if (!c.alive) want = 0;
    // turn towards the wanted direction; quick turns are slower at speed, and a runner brakes before reversing
    const aim = c.mode === 'move' && input.face != null && Number.isFinite(input.face) ? input.face : null, go = mag > 0.05 ? Math.atan2(ix, iz) : null;
    const goal = face ?? aim ?? go ?? c.heading, diff = wrap(goal - c.heading), maxTurn = lerp(aim === null ? 6.2 : 9, 3.1, ss(1, 5.5, c.speed));
    if (aim !== null) { if (go !== null) { if (c.speed < 0.25) st.dir = go; else { const t = wrap(go - st.dir); if (Math.abs(t) > 2) want = 0; st.dir = wrap(st.dir + clamp(t * 9 * dt, -7 * dt, 7 * dt)); } } want = Math.min(want, 2.7 - 0.9 * ss(0.9, 2.6, Math.abs(wrap(st.dir - c.heading)))); }
    else { if (Math.abs(diff) > 1.9 && c.speed > 2) want = 0; else want *= lerp(1, c.speed < 0.6 ? 0.25 : 0.55, ss(0.5, 1.6, Math.abs(diff))); st.dir = wrap(st.dir + wrap(c.heading - st.dir) * Math.min(1, dt * 9)); }
    const tw = clamp(diff * 7, -maxTurn, maxTurn); st.turnV += (tw - st.turnV) * Math.min(1, dt * 11); c.heading = wrap(c.heading + st.turnV * dt);
    const up = lerp(4.2, 2.3, ss(1, 5, c.speed)), rate = want > c.speed ? up : lerp(4.5, 6.5, ss(1, 5, c.speed)), prev = c.speed; if (c.grounded) c.speed += clamp(want - c.speed, -rate * dt, rate * dt); st.acc += ((c.speed - prev) / dt - st.acc) * Math.min(1, dt * 7);
    if (aim === null && c.speed < 0.05) st.dir = c.heading; { const a = wrap(st.dir - c.heading), A = Math.abs(a); st.back = st.back ? A > 1.65 : A > 1.95; const b = c.speed > 0.1 ? (st.back ? wrap(a + Math.PI) : a) : 0; st.legYaw += clamp((b - st.legYaw) * Math.min(1, dt * 10), -dt * 9, dt * 9); }
    const fwd = V(Math.sin(st.dir), 0, Math.cos(st.dir)); st.push = Math.max(0, (st.push || 0) - dt); st.bump = Math.max(0, (st.bump || 0) - dt); const own = fwd.clone().multiplyScalar(c.speed); if (st.push > 0) st.vel.lerp(own, Math.min(1, dt * 7)); else if (c.grounded) st.vel.copy(own);
    const pos = object.position; pos.x += st.vel.x * dt; pos.z += st.vel.z * dt;
    const w = city?.collide?.(pos.x, pos.z, 0.27, pos.y + 0.9); if (w) { const into = -(st.vel.x * w.nx + st.vel.z * w.nz); pos.x = w.x; pos.z = w.z; if (into > 4.3) { c.hurt((into - 3.5) * 5, 'head', V(-w.nx, 0, -w.nz)); sound?.thud(into); c.knockDown(V(w.nx * 1.5, 0, w.nz * 1.5)); return tumble(dt, cars, input); } if (into > 0.3) c.speed = Math.max(0, c.speed - into * dt * 8); }
    // vertical: steps, falls, jumps
    const g = groundAt(pos.x, pos.z, pos.y); if (input.jump && c.grounded && st.jumpT < 0 && c.mode === 'move' && c.stamina > 8 && weightSeverity() < 0.5 && !c.exhausted) { st.jumpT = 0; }
    if (st.jumpT >= 0) { st.jumpT += dt; st.dropV += dt * 26; if (st.jumpT > (c.speed > 2 ? 0.07 : 0.15)) { st.jumpT = -1; st.jumped = true; c.vy = 3.1; c.grounded = false; st.dropV = -1.5; c.stamina = Math.max(0, c.stamina - 5); sound?.whoosh(); } }
    if (c.grounded) { if (g < pos.y - 0.45) { c.grounded = false; st.jumped = false; c.vy = 0; } else pos.y += (g - pos.y) * Math.min(1, dt * 18); }
    else { c.vy -= 9.81 * dt; pos.y += c.vy * dt; if (pos.y <= g && c.vy < 0) { const v = -c.vy; pos.y = g; c.grounded = true; c.vy = 0; if (fly && st.lead) st.stride = Math.floor(st.stride) + (fly.jumpRun.land * (fly.jumpRun.lead === st.lead ? 1 : -1) > 0 ? 0.06 : 0.56); sound?.step(3 + v * 0.6); st.dropV += Math.min(3.2, v * 0.62); if (v > 5.2) { const leg = Math.random() < 0.5 ? 'legL' : 'legR'; c.hurt((v - 4.8) ** 2 * 1.9, leg, V(0, 1, 0)); sound?.thud(v); if (v > 6.8 || !c.alive) { fall(() => st.vel.clone().add(V(0, -v * 0.4, 0))); return tumble(dt, cars, input); } } } }
    st.dropV += (-st.drop * 120 - st.dropV * 17) * dt; st.drop = clamp(st.drop + st.dropV * dt, -0.03, 0.42);
    if (c.mode === 'move' || c.mode === 'toCar') for (const v of cars) { carTouch(v); if (c.mode === 'ragdoll') return tumble(dt, cars, input); }
    // lean into turns and into speeding up
    const lx = clamp(st.acc / 9.81 * 0.55, -0.16, 0.2), lz = -Math.tanh(c.speed * st.turnV / 9.81) * lerp(0.022, 0.085, ss(1.2, 5.5, c.speed)); st.leanX += (lx - st.leanX) * Math.min(1, dt * 7); st.leanZ += (lz - st.leanZ) * Math.min(1, dt * 5); lean.rotation.set(st.leanX, 0, st.leanZ); object.rotation.set(0, c.heading, 0);
    let ly = clamp(st.turnV * 0.16, -0.6, 0.6), lp = 0; if (c.lookAt && c.speed < 3.5) { const d = c.lookAt.clone().sub(pos); const a = wrap(Math.atan2(d.x, d.z) - c.heading); if (Math.abs(a) < 1.9) { ly = clamp(a, -1.1, 1.1); lp = clamp(Math.atan2(d.y - 1.6, Math.hypot(d.x, d.z)), -0.5, 0.4); } } st.look += (ly - st.look) * Math.min(1, dt * 5); st.lookP += (lp - st.lookP) * Math.min(1, dt * 5);
    acting(dt); locomotion(rig.pose, dt); air(dt); finish(dt);
    if (st.mix > 0) { st.mix -= dt; rig.pose.blend(snap, ss(0, 1, st.mix / st.mixT)); rig.fk(); }
    for (const f of c.layers) f(dt, c);
    holdPhone();
  }
  let phone = null;
  function holdPhone() { const on = st.actW > 0.5 && /phone|text/i.test(st.actName) && c.mode === 'move'; if (!on) { if (phone) phone.visible = false; return; }
    if (!phone) { phone = new T.Mesh(new T.BoxGeometry(0.072, 0.146, 0.009), new T.MeshStandardMaterial({ color: '#15171b', roughness: 0.25, metalness: 0.3 })); const h = mot.rest[I.handR], f = mot.rest[I.middle1R].clone().sub(h).normalize(), n = V().crossVectors(f, mot.rest[I.index1R].clone().sub(mot.rest[I.pinky1R])).normalize(); if (n.x < 0) n.negate(); const side = V().crossVectors(n, f).normalize(), up = side.clone().multiplyScalar(0.8).addScaledVector(f, 0.6).normalize(); phone.userData = { p: f.multiplyScalar(0.085).addScaledVector(n, 0.032), q: Q().setFromRotationMatrix(new T.Matrix4().makeBasis(V().crossVectors(up, n), up, n)) }; lean.add(phone); }
    phone.visible = true; const D = rig.D[I.handR]; phone.position.copy(phone.userData.p).applyQuaternion(D).add(rig.P[I.handR]); phone.quaternion.copy(D).multiply(phone.userData.q); }
  // c.act = 'phone' | 'talk' | ...: a looping clip for standing still, faded in and out
  function acting(dt) { const want = c.act && mot.clips[c.act] ? c.act : null; if (want && want !== st.actName && st.actW < 0.02) { st.actName = want; st.actT = Math.random() * mot.clips[want].dur; } st.actT += dt; st.actW = clamp(st.actW + (want && want === st.actName ? dt : -dt) * 2.2); }
  // in the air: a recorded jump, its flight stretched to the real one. A plain drop uses the second half.
  let fly = null;
  function flights() { fly = {}; for (const n of ['jumpRun', 'jumpStand']) { const cl = mot.clips[n]; if (!cl) return (fly = null); let a = -1, b = 0, lead = 0; const y = mot.rest[I.footL].y * mot.scale + 0.07; for (let i = 0; i < cl.n; i++) { mot.sample(n, i / 30, rig.pose, { loop: false }); rig.fk(); const L = rig.P[I.footL], R = rig.P[I.footR]; if (L.y > y && R.y > y) { if (a < 0) { a = i; lead = L.z > R.z ? 1 : -1; } b = i; } } mot.sample(n, b / 30, rig.pose, { loop: false }); rig.fk(); fly[n] = { a: a / 30, b: b / 30, lead, land: rig.P[I.footL].z > rig.P[I.footR].z ? 1 : -1 }; } c.fly = fly; c.plant = st.plant; }
  function air(dt) { st.air += ((c.grounded ? 0 : 1) - st.air) * Math.min(1, dt * (c.grounded ? 11 : 12)); if (st.air < 0.01) { st.lead = 0; return; } if (!fly) return; const k = ss(0.8, 2.4, c.speed);
    st.lead ||= Math.sin(st.stride * 2 * Math.PI + Math.PI / 2) >= 0 ? 1 : -1; const u = c.grounded ? 1 : clamp((3.1 - c.vy) / 6.2, st.jumped ? 0 : 0.45, 1);
    const get = (n, out) => { const f = fly[n]; return mot.sample(n, lerp(f.a, f.b, u), out, { loop: false, mirror: n === 'jumpRun' && f.lead !== st.lead }); };
    if (k < 1) { get('jumpStand', tmp3); if (k > 0) tmp3.blend(get('jumpRun', tmp2), k); } else get('jumpRun', tmp3); tmp3.hips.set(0, mot.rest[0].y * mot.scale, 0); rig.pose.blend(tmp3, st.air * 0.95); }

  function tumble(dt, cars) {
    const near = cars.filter((v) => !(v.car === st.off && st.t < 1.2) && v.position.distanceToSquared(rag.p.mid.x) < 64);
    const calm = !c.alive && rag.still > 1.5 && !near.some((v) => v.vel.lengthSq() > 0.05); if (!calm) rag.step(dt, near);
    // one fall can only hurt as much as the speed the body really had: lying wedged against a car or wall adds nothing
    const F = st.fell, mid = rag.center(V()); const pace = dt > 0 ? mid.distanceTo(F.at) / dt : 0; F.v = Math.max(F.v, Math.min(60, pace, F.was ?? pace)); F.was = pace; F.at.copy(mid); const most = 2 + Math.max(0, F.v - 2) ** 2 * 0.55;
    for (const h of rag.impacts.splice(0)) { const r = REGION[h.j], now = st.t, last = st.felt[r]; if (last && now - last.t < 0.3 && h.v < last.v * 1.3) continue; st.felt[r] = { t: now, v: h.v }; if (h.v > 2) sound?.thud(h.v * (h.kind === 'car' ? 1.1 : 0.8)); const lim = r === 'head' ? 3.6 : 4.6; const harm = Math.min(28, (h.v - lim) ** 2 * (r === 'head' ? 0.8 : 0.45) + 1.5, most - F.sum); if (h.v > lim && harm > 0 && c.alive) F.sum += harm, c.hurt(harm, r, V(0, -1, 0).add(V(Math.random() - 0.5, 0, Math.random() - 0.5))); }
    if (rag.energy > 1.2) { skin.uniforms.uDirt.value = clamp(skin.uniforms.uDirt.value + dt * rag.energy * 0.05, 0, 0.8); st.slideT -= dt; if (st.slideT < 0 && rag.p.mid.x.y - rag.p.mid.g < 0.35) { st.slideT = 0.11; sound?.slide(rag.energy); } }
    const o = rag.center(V()), g = groundAt(o.x, o.z, o.y); object.position.set(o.x, g, o.z); c.speed = 0; lean.rotation.set(0, 0, 0); st.leanX = st.leanZ = 0; object.rotation.set(0, c.heading, 0); rag.toPose(rig.pose, object.position, c.heading); rig.fk(); st.vel.set(0, 0, 0);
    const wait = 0.5 + (1 - c.health / 100) * 1.6; if (c.alive && (rag.still > wait || (rag.time > 7 && rag.energy < 1.5)) && o.y - g < 0.6) beginRise(o); }
  // getting up: a recorded one that starts the way the body lies
  function beginRise(o) {
    const F = V(0, 0, 1).applyQuaternion(rig.D[I.spine2]).applyAxisAngle(Y, c.heading), S = V(1).applyQuaternion(rig.D[I.spine2]), d = rag.p.neck.x.clone().sub(o); const name = F.y > 0.45 ? 'upBack' : F.y > -0.35 ? 'upSide' : Math.random() < 0.5 ? 'upProne' : 'upProne2', mirror = name === 'upSide' ? S.y > 0 : Math.random() < 0.5;
    mot.sample(name, 0, tmp, { loop: false, mirror }); rig.fk(tmp); const n0 = rig.P[I.neck].clone().sub(tmp.hips), yaw = wrap(Math.atan2(d.x, d.z) - Math.atan2(n0.x, n0.z)), org = o.clone().sub(V(tmp.hips.x, 0, tmp.hips.z).applyAxisAngle(Y, yaw)); c.heading = yaw;
    const w = city?.collide?.(org.x, org.z, 0.27, o.y + 0.9); if (w) { org.x = w.x; org.z = w.z; } org.y = groundAt(org.x, org.z, o.y); object.position.copy(org); object.rotation.set(0, c.heading, 0); rag.toPose(snap, org, c.heading); rag.active = false; setMode('getup');
    st.up = { name, mirror, t: 0, dur: mot.clips[name].dur, rate: 1.2 / (1 + (1 - c.health / 100) * 0.6 + weightSeverity() * 0.45) }; }
  c.upName = () => st.up?.name; c.upT = () => st.up?.t;
  function rise(dt, cars) {
    const u = st.up, was = u.t; u.t += dt * u.rate * ss(0.05, 0.6, st.t); if (u.back) { const m = u.back * (ss(0, 0.85, u.t) - ss(0, 0.85, was)); object.position.x -= Math.sin(c.heading) * m; object.position.z -= Math.cos(c.heading) * m; } mot.sample(u.name, u.t, rig.pose, { loop: false, mirror: u.mirror }); const m = 1 - ss(0, 0.75, st.t); if (m > 0) rig.pose.blend(snap, m); const hurt = 0.12 * (1 - c.health / 100) * ss(0.5, 1, u.t / u.dur); turn('spine1', rx(hurt));
    const b = Math.sin(st.breath * 6.283) * 0.03; turn('spine2', rx(-b)); rig.fk(); keepAbove();
    if (u.t >= u.dur - 0.05) { snap.copy(rig.pose); st.mix = st.mixT = 0.7; st.idle = IDLE; st.idleT = 0; st.drop = st.dropV = 0; for (const s of ['L', 'R']) Object.assign(st.plant[s], plant()); st.dir = c.heading; st.legYaw = 0; setMode('move'); return; }
    for (const v of cars) if (v.vel.lengthSq() > 4) { carTouch(v); if (c.mode === 'ragdoll') return; } }
  // while the body moves between poses it rests on the ground: neither in it nor above it
  let solid = null;
  function keepAbove() { solid ||= mot.names.map((n, k) => [k, /toe/.test(n) ? 0.07 : /spine|hips/.test(n) ? -0.05 : 0]).filter(([k]) => !/thumb|index|middle|ring|pinky/.test(mot.names[k])); let lo = 9; for (const [k, a] of solid) lo = Math.min(lo, rig.P[k].y + a); const e = lo < 0.045 ? 0.045 - lo : lo > 0.1 ? 0.1 - lo : 0; if (e) { rig.pose.hips.y += e; rig.fk(); }
    for (const s of ['L', 'R']) { const f = rig.P[I['foot' + s]]; if (f.y < 0.07) foot(s, f.clone().setY(0.07)); const h = rig.P[I['hand' + s]]; if (h.y < 0.05) hand(s, h.clone().setY(0.05)); } }

  function beginEnter(car) { const rel = toCar(object.position, car), yaw = wrap(c.heading - car.heading); snap.copy(rig.pose); snap.hips.applyAxisAngle(Y, yaw).add(rel); snap.n[0].premultiply(ry(yaw)); c.speed = 0; st.vel.set(0, 0, 0); st.lift = 0; st.picked = false; st.down = 1; setMode('enter'); inCar(1e-4); }
  function inCar(dt) {
    const car = c.car, v = views.get(car) || view(car, dt); ride(car);
    const a = v.vel.clone().sub(st.cv || v.vel).divideScalar(Math.max(dt, 1e-3)).applyAxisAngle(Y, -car.heading); st.cv = v.vel.clone(); if (a.length() > 60) a.setLength(60); const slump = c.alive ? 0 : 0.75; st.sway.x += (clamp(-a.z * 0.012, -0.2, 0.35) + slump - st.sway.x) * Math.min(1, dt * 6); st.sway.z += ((car.bike ? 0 : clamp(a.x * 0.022, -0.3, 0.3)) - st.sway.z) * Math.min(1, dt * 6); st.look += ((car.steer ?? 0) * 0.45 * (c.alive ? 1 : 0) - st.look) * Math.min(1, dt * 4); st.idleT += dt; if (car.bike) return onBike(dt); if (c.riding) { c.heading = car.heading; if (c.mode === 'ride') return carPose(car, 1, { w: 0, r: 0 }, 0); }
    const still = c.riding && !car.setSeatDoor; // a door that cannot open: no waiting for it
    if (c.mode === 'enter') { const t = still ? 0.2 + st.t / 2.7 : st.t / 2.7, u = clamp((t - 0.26) / 0.56); doorTo(car, t < 0.86 ? ss(0.1, 0.28, t) : 1 - ss(0.88, 0.98, t)); carPose(car, u, { w: ss(0.02, 0.1, t) * (1 - ss(0.3, 0.42, t)), r: 1 - ss(0.1, 0.28, t) }, ss(0.8, 0.87, t) * (1 - ss(0.96, 1, t))); if (st.t < 0.35) { rig.pose.blend(snap, 1 - ss(0, 0.35, st.t)); rig.fk(); } if (t >= (still ? 0.84 : 1)) { doorTo(car, 0); hookCrash(car); setMode(c.riding ? 'ride' : 'seat'); } }
    else if (c.mode === 'seat') carPose(car, 1, { w: 0, r: 0 }, 0);
    else if (c.mode === 'exit') { const t = st.t / 2.4, u = 1 - clamp((t - 0.16) / 0.6); doorTo(car, t < 0.8 ? ss(0.05, 0.2, t) : 1 - ss(0.84, 0.97, t)); carPose(car, u, { w: ss(0.76, 0.84, t) * (1 - ss(0.96, 1, t)), r: 1 - ss(0.84, 0.97, t) }, ss(0, 0.06, t) * (1 - ss(0.2, 0.32, t)));
      if (t >= (still ? 0.8 : 1)) { doorTo(car, 0); const x = doorX(car) * sideOf(car), z = doorZ(car), p = fromCar(V(x, 0, z), car); snap.copy(rig.pose); snap.hips.sub(V(x, 0, z)); object.position.set(p.x, groundAt(p.x, p.z, p.y), p.z); c.heading = car.heading; object.rotation.set(0, c.heading, 0); c.car = null; unhook(car); st.mix = st.mixT = 0.35; st.idle = IDLE; setMode('move'); } }
  }
  // the car's own crash event hurts whoever sits in it
  const hooks = new Map(); function hookCrash(car) { const prev = car.onCrash; hooks.set(car, prev); car.onCrash = (dv, dir) => { prev?.(dv, dir); c.crash(dv, dir); }; } function unhook(car) { if (hooks.has(car)) { if (car.bike) car.onThrow = hooks.get(car); else car.onCrash = hooks.get(car); hooks.delete(car); } }
  c.crash = (dv, dir) => { if (c.mode !== 'seat' && c.mode !== 'ride') return; st.flinchV.x += clamp(dv * 1.1, 0, 9); const d = Math.max(0, dv - 5) ** 2 * 0.08; if (d > 0) { /* belted: 6 at 50 km/h, deadly near 140 */ c.hurt(d * 0.45, 'torso', V(0, 0, -1)); if (c.alive) c.hurt(d * 0.4, 'head', V(0, 0, -1).applyAxisAngle(Y, c.heading)); if (c.alive) c.hurt(d * 0.15, Math.random() < 0.5 ? 'legL' : 'legR', V(0, 0, -1)); } };
  c.dispose = () => { gone = true; left?.clear(); scene.remove(object); if (clone) { rig?.meshes.concat(lod.flatMap((l) => l.m), worn).forEach((m) => { m.skeleton.dispose(); m.material.dispose(); }); return; } object.traverse((o) => { o.geometry?.dispose(); [].concat(o.material || []).forEach((m) => { m.map?.dispose(); m.normalMap?.dispose(); m.roughnessMap?.dispose(); m.dispose(); }); }); };
  return c;
}
