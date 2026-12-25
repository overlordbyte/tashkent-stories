// The person on foot: natural walking and running, tiredness, injuries, falling, getting up, getting in and out of a car.
// Metres, Y up, +Z forward, `position` is the point between the feet. No physics library.
//   const c = createCharacter({ THREE, GLTFLoader, scene, city, base: './' }); await c.ready; c.cars = [car];
// Crowd use: lods: [{ url, distance }], clone (SkeletonUtils.clone), gait: 'f' for the women's recordings; files are fetched once.
// wear: any of 'doppi', 'iroqi' (coloured doppi), 'andijon', 'chopon', 'atlas'; the player's own character has a doppi unless wear is given.
//   c.step(dt, { x, z, gait: 'walk' | 'run' | 'sprint', jump })   x,z = where to go, world axes, length 0..1
// look: an id from roster.js; c.change(look, { wear }) puts on another one while playing. child: true: nothing can hurt this person.
// To use another model: pass model: 'my-model.glb' (any humanoid skeleton with Mixamo, Rocketbox or Unreal bone names).
import { Motion, Rig, Pose, fuse } from './rig.js';
import { Ragdoll, REGION, carBoxes } from './ragdoll.js';
import { woundable, blood } from './wounds.js';
import { gaitOf, lodsOf, wearOf, HEIGHT } from './roster.js';
import { dress } from './national.js';
import { createSeat } from './table.js';
import { open, shut } from '../car/door.js';
import { GAITS as WAYS } from './matching.js';
import { Glide, createWalker, drive, loadBook, styleOf, LEAP } from './walker.js';

const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v)), lerp = (a, b, t) => a + (b - a) * t;
const ss = (a, b, v) => { const t = clamp((v - a) / (b - a)); return t * t * (3 - 2 * t); };
const wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a));
const GAITS_OF = { '': WAYS.m, f: WAYS.f };
const files = new Map(), once = (k, f) => { if (!files.has(k)) files.set(k, f().catch((e) => { files.delete(k); throw e; })); return files.get(k); };
const stances = new Map(), means = new Map(), lift = new Map();
// how fast people walk, run and sprint (m/s); a character's own are in c.paces. The player is quicker than the street and never gets tired.
export const PACES = { walk: 1.4, run: 3.05, sprint: 6 }, HERO_PACES = { walk: 1.4, run: 4.7, sprint: 8 };
const CAR = { width: 1.735, length: 4.48, height: 1.51 };

export function createCharacter({ THREE: T, GLTFLoader, scene, city, base = './', model = null, lods = null, look = null, clone = null, gait = look ? gaitOf(look) : '', walks = null, height = look ? HEIGHT : null, sound = null, child = false, wear = look ? wearOf(look) : clone ? [] : wearOf('person') }) {
  if (look && !lods) lods = lodsOf(look);
  const V = (x = 0, y = 0, z = 0) => new T.Vector3(x, y, z), Q = () => new T.Quaternion(), X = V(1), Y = V(0, 1), Z = V(0, 0, 1);
  const rx = (a) => Q().setFromAxisAngle(X, a), ry = (a) => Q().setFromAxisAngle(Y, a), rz = (a) => Q().setFromAxisAngle(Z, a);
  const object = new T.Group(), lean = new T.Group(); object.add(lean); lean.rotation.order = 'YXZ'; object.name = 'character'; scene.add(object);
  let GAITS = GAITS_OF[gait].map((g) => [...g]); for (const [i, n, v] of walks || []) GAITS[i] = [n, v]; let IDLE = gait === 'f' ? 'fIdle' : 'idle';
  let glideUp, rig, mot, rag, skin, I, walker = null, book = null, base0, tmp, tmp2, tmp3, snap, lod = [], ready = false, gone = false;

  const c = { paces: { ...(clone ? PACES : HERO_PACES) }, tires: !!clone, object, look: look || 'person', child, position: object.position, heading: 0, speed: 0, vy: 0, grounded: true, mode: 'move', health: 100, stamina: 100, exhausted: false, alive: true,
    injury: { head: 0, torso: 0, armL: 0, armR: 0, legL: 0, legR: 0 }, cars: [], car: null, sound, lookAt: null, layers: [], act: null, more: null, onHurt: null, onDeath: null, onMode: null, get pulling() { return !!st.pull; } };
  const st = { ax: 0, az: 0, leans: 1, rest: true, gA: null, gB: null, gU: 0, goalTurn: 0, stride: 0, idleT: 0, idle: IDLE, idleW: 0, idleNext: 6, breath: 0, effort: 0, drop: 0, dropV: 0, turnV: 0, acc: 0, leanX: 0, leanZ: 0, flinch: V(), flinchV: V(), air: 0, hands: 0, hold: 0, t: 0, regen: 0, heart: 0, footH: { L: 0, R: 0 }, tilt: { L: 0, R: 0 }, slope: 0, vel: V(), slideT: 0, look: 0, lookP: 0, sway: V(), dir: 0, legYaw: 0, down: 1, rise: 0, lift: 0, off: null, back: false, actW: 0, actT: 0, actName: null, plant: { L: plant(), R: plant() } };
  function plant() { return { on: false, x: 0, z: 0, yaw: 0, ox: 0, oz: 0, oy: 0, step: -1, dur: 0.3, fx: 0, fz: 0, fy: 0, lift: 0, wx: 0, wz: 0 }; }
  const setMode = (m) => { if (m !== 'move' && m !== 'toCar' && walker) { walker.stop(); lean.position.set(0, 0, 0); st.ax = st.az = 0; } if (m === 'move' || m === 'toCar') st.via = null; if (m !== 'toCar' && m !== 'enter' && m !== 'ride' && m !== 'exit') c.riding = null; c.mode = m; st.t = 0; const j = st.job; if (j && m !== 'toCar' && m !== 'enter') { st.job = st.pull = null; if (!j.taken) j.onCancel?.(); } c.onMode?.(m); };
  const groundAt = (x, z, y) => city?.heightAt?.(x, z, y) ?? 0;

  // ---------- loading: the light version first, the detailed one after it
  const file = (u) => new GLTFLoader().loadAsync(base + u).then((g) => { fuse(T, g.scene); return g; }), load = (u) => (clone ? once(base + u, () => file(u)).then((g) => { const scene = clone(g.scene); scene.traverse((o) => { if (o.isMesh) o.material = o.material.clone(); }); return { scene }; }) : file(u));
  c.ready = (async () => {
    const [j, b, g] = await Promise.all([once(base + 'motion.json', () => fetch(base + 'motion.json').then((r) => r.json())), once(base + 'motion.bin', () => fetch(base + 'motion.bin').then((r) => r.arrayBuffer())), load(model || lods?.at(-1).url || 'person.lod1.glb')]);
    build(j, b, g.scene); if (!child) loadBook(base).then((r) => { if (r && !gone) { book = r; plug(); } }); if (!child) Promise.all([once(base + 'people.json', () => fetch(base + 'people.json').then((r) => r.json())), once(base + 'people.bin', () => fetch(base + 'people.bin').then((r) => r.arrayBuffer()))]).then(([j, b]) => gone || mot.clips.walkFast2 || mot.add({ walkFast2: j.clips.walkFast2 }, b)).catch((e) => console.warn('character', e)); // the quick walk behind a weapon
    if (lods) { const L = lods.length - 1; lod = [{ m: rig.meshes, d: 0 }]; Promise.all(lods.slice(0, L).map((l) => load(l.url))).then((g) => { if (gone) return; const near = g.map((x) => adopt(x.scene)); lod = [...near.map((m, i) => ({ m, d: lods[i].distance })), { m: rig.meshes, d: lods[L].distance }]; clothe(near[0] || rig.meshes, ['chopon', 'atlas'], lods[0].url); }).catch((e) => console.warn('character detail', e)); }
    else if (!model) { lod = [{ m: rig.meshes, d: 0 }]; Promise.all([load('person.lod0.glb'), load('person.lod2.glb')]).then(([near, far]) => { const a = adopt(near.scene), f = adopt(far.scene); lod = [{ m: a, d: 0 }, { m: rig.meshes, d: 14 }, { m: f, d: 45 }]; c.detail = 'full'; }).catch((e) => console.warn('character detail', e)); }
    return c;
  })();
  // Another person in the same place: the files are loaded first, then swapped the next time he stands or walks. The rig object stays the same one, so whoever holds it keeps working.
  let next = null, asked = 0;
  c.change = async (id, { wear: put = wearOf(id) } = {}) => {
    const turn = ++asked, L = lodsOf(id), [j, b, ...g] = await Promise.all([once(base + 'motion.json'), once(base + 'motion.bin'), ...L.map((l) => load(l.url))]); await c.ready.catch(() => {}); if (gone || turn !== asked) return false;
    return new Promise((done) => { next?.done(false); next = { done, go() {
      const old = [...lod.flatMap((l) => l.m), ...worn], was = rig, body = new Set(old.concat(rig.meshes)); lean.remove(was.holder); for (const m of body) { if (!clone) { m.geometry.dispose(); for (const k of [].concat(m.material)) { k.map?.dispose(); k.normalMap?.dispose(); } } m.skeleton?.dispose(); [].concat(m.material).forEach((k) => k.dispose()); }
      worn.length = 0; wear = put; lods = L; height = HEIGHT; const sex = gaitOf(id); if (sex !== gait) { gait = sex; GAITS = GAITS_OF[gait].map((q) => [...q]); IDLE = gait === 'f' ? 'fIdle' : 'idle'; } st.idle = IDLE; st.idleT = 0;
      build(j, b, g.at(-1).scene); rig = Object.assign(was, rig); c.rig = rig; const near = g.slice(0, -1).map((x) => adopt(x.scene)); lod = [...near.map((m, i) => ({ m, d: L[i].distance })), { m: rig.meshes, d: L.at(-1).distance }]; clothe(near[0], ['chopon', 'atlas'], L[0].url);
      for (const s of ['L', 'R']) Object.assign(st.plant[s], plant()); c.look = id; c.wear = wear; c.onLook?.(id); } }; }); };
  // extra clips (json.clips, bin); may be called before or after `ready`
  const ready0 = []; c.addClips = (clips, bin) => { ready0.push([clips, bin]); if (mot) mot.add(clips, bin); };
  const worn = [], seed = Math.random(); function clothe(meshes, kinds, key) { const list = wear.filter((w) => kinds.includes(w)); if (!list.length) return; const d = dress(T, { rig, meshes, wear: list, key, seed }); if (d.plane) skin.uniforms.uHat.value.copy(d.plane); worn.push(...d.meshes); c.worn = worn; }
  function adopt(root) { const out = []; root.traverse((o) => o.isSkinnedMesh && out.push(o)); const byName = Object.fromEntries(rig.write.map((w) => [w.b.name, w.b])); const sk = out[0].skeleton, one = new T.Skeleton(sk.bones.map((b) => byName[b.name]), sk.boneInverses); // one skin per file
    out.forEach((m) => { m.removeFromParent(); m.bind(one, new T.Matrix4()); m.castShadow = m.receiveShadow = true; m.frustumCulled = false; m.visible = false; rig.holder.add(m); }); skin.add(out); return out; }
  // from now on walking, running, turning and jumping come from the recordings
  function plug() { if (!book || !mot) return; mot.add(book.clips); mot.add(book.book.clips); walker.book = book.book; }
  // the stride whose feet stand most like now
  function findPhase() { const feet = ['L', 'R'].map((s) => rig.P[I['foot' + s]].clone()); let i = 0; const s = c.speed; while (i < GAITS.length - 2 && s > GAITS[i + 1][1]) i++; let low = 1e9; for (let k = 0; k < 20; k++) { mot.sampleStride(GAITS[i][0], k / 20, 0, tmp3); rig.fk(tmp3); let d = 0; ['L', 'R'].forEach((o, j) => { const p = rig.P[I['foot' + o]]; d += (p.z - feet[j].z) ** 2 + 2 * (p.y - feet[j].y) ** 2; }); if (d < low) { low = d; st.stride = k / 20; } } st.rest = false; }
  function build(json, bin, root) {
    mot = new Motion(T, json, bin); rig = new Rig(T, root, mot, height); I = rig.idx; if (clone) rig.meshes.forEach((m) => { if (m.skeleton.bones.length === rig.meshes[0].skeleton.bones.length) m.skeleton = rig.meshes[0].skeleton; }); lean.add(rig.holder); skin = woundable(T, rig.meshes); skin.uniforms.uUnit.value = 1;
    glideUp = new Glide(rig.N); base0 = new Pose(T, rig.N); tmp = new Pose(T, rig.N); tmp2 = new Pose(T, rig.N); tmp3 = new Pose(T, rig.N); snap = new Pose(T, rig.N); rag = new Ragdoll(T, rig, city); for (const m of ready0) mot.add(...m); flights();
    walker = createWalker({ T, c, st, rig, mot, sex: gait === 'f' ? 1 : 0, style: styleOf(gait || 'm', walks?.[0]?.[1] ?? GAITS[1][0]), plain: locomotion, findPhase, step: (v) => sound?.step(v) }); c.walker = walker; plug();
    clothe(rig.meshes, lods ? ['doppi', 'iroqi', 'andijon'] : wear, lods?.at(-1).url); c.rig = rig; c.motion = mot; c.ragdoll = rag; c.skin = skin; ready = true; locomotion(rig.pose, 0); finish(0); rig.apply();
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

  // When each foot carries weight in a recording: [from, to] in stride phase, left and right. Worked out once per clip for everybody.
  function stance(name) { let r = stances.get(name); if (r) return r; const n = 48, cl = mot.clips[name], v = cl.speed * mot.scale, h = cl.dur / cl.strides / n, F = []; r = [];
    for (let i = 0; i <= n; i++) { mot.sampleStride(name, i / n, 0, tmp3); rig.fk(tmp3); F.push(['L', 'R'].map((s) => [rig.P[I['toe' + s]].clone(), rig.P[I['foot' + s]].clone()])); }
    for (const s of [0, 1]) { const lt = Math.min(...F.map((f) => f[s][0].y)), la = Math.min(...F.map((f) => f[s][1].y)), on = []; for (let i = 0; i < n; i++) { const a = F[i][s], b = F[i + 1][s], slow = (k) => Math.abs((b[k].z - a[k].z) / h + v) < 0.3 * v + 0.12; on.push((a[0].y < lt + 0.03 && slow(0)) || (a[1].y < la + 0.025 && slow(1))); }
      let best = 0, at = 0; for (let i = 0; i < n; i++) { let k = 0; while (k < n && (on[(i + k) % n] || on[(i + k + 1) % n])) k++; if (k > best) { best = k; at = i; } } r.push([at / n, best / n]); }
    stances.set(name, r); return r; }
  // is the foot down at this phase? a and b are the two gaits being mixed
  const down = (s, ph) => { const k = s === 'L' ? 0 : 1, A = stance(st.gA)[k], B = stance(st.gB)[k], from = A[0] + wrap((B[0] - A[0]) * 6.28318531) / 6.28318531 * st.gU, len = lerp(A[1], B[1], st.gU); return (((ph - from) % 1) + 1) % 1 < len; };

  // Running faster than the recordings: longer strides, higher knees and stronger arms, not just quicker feet. Every joint swings
  // further away from the middle of its own swing; the body is then moved up or down so the feet meet the ground as recorded.
  const reach = (s) => 1 + 0.05 * ss(3.2, 4.8, s) + 0.11 * ss(5.4, 8.2, s), swing = Q();
  function middle(name) { let r = means.get(name); if (r) return r; r = new Pose(T, rig.N); const n = 24, sum = r.n.map(() => [0, 0, 0, 0]);
    for (let i = 0; i < n; i++) { mot.sampleStride(name, i / n, 0, tmp3); tmp3.n.forEach((q, k) => { const e = sum[k], g = e[0] * q.x + e[1] * q.y + e[2] * q.z + e[3] * q.w < 0 ? -1 : 1; e[0] += q.x * g; e[1] += q.y * g; e[2] += q.z * g; e[3] += q.w * g; }); }
    sum.forEach((e, k) => r.n[k].set(...e).normalize()); means.set(name, r); return r; }
  const lowest = (p) => { rig.fk(p); let y = 9; for (const j of ['footL', 'footR', 'toeL', 'toeR']) y = Math.min(y, rig.P[I[j]].y - mot.rest[I[j]].y * mot.scale); return y; };
  const more = (p, bone, mid, k) => { const q = p.n[I[bone]], d = mid.clone().invert().multiply(q); if (d.w < 0) d.set(-d.x, -d.y, -d.z, -d.w); const t = Math.acos(Math.min(1, d.w)), n = Math.sin(t); if (n < 1e-4) return; const f = Math.sin(t * (1 + k)) / n; d.set(d.x * f, d.y * f, d.z * f, Math.cos(t * (1 + k))); q.copy(mid).multiply(d); };
  const legs = (p, mid, k) => { for (const o of ['L', 'R']) { more(p, 'thigh' + o, mid('thigh' + o), k * 1.1); more(p, 'calf' + o, mid('calf' + o), k * 0.6); } };
  // how much the body has to rise or sink for legs that swing further, along one stride; smooth, and exact where a foot carries weight
  const REF = 0.16; function lifts(name) { let r = lift.get(name); if (r) return r; const n = 40, M = middle(name), raw = [];
    for (let i = 0; i < n; i++) { mot.sampleStride(name, i / n, 0, tmp3); const was = lowest(tmp3); legs(tmp3, (b) => M.n[I[b]], REF); raw.push([was - lowest(tmp3), 0.04 + 1 - ss(0.02, 0.07, was)]); }
    r = raw.map((_, i) => { let v = 0, w = 0; for (let k = -6; k <= 6; k++) { const [x, y] = raw[(i + k + n) % n], g = Math.exp(-k * k / 5) * y; v += x * g; w += g; } return v / w; }); lift.set(name, r); return r; }
  function stronger(p, a, b, u, s, ph) {
    const A = middle(a), B = middle(b), leg = reach(s) - 1, arm = 0.35 * ss(3.2, 4.8, s) * (1 - 0.6 * ss(5, 6.5, s)) + 0.12 * ss(6, 8.2, s), mid = (bone) => swing.copy(A.n[I[bone]]).slerp(B.n[I[bone]], u);
    legs(p, mid, leg); for (const o of ['L', 'R']) { more(p, 'upperArm' + o, mid('upperArm' + o), arm); more(p, 'foreArm' + o, mid('foreArm' + o), arm * 0.7); }
    for (const o of ['spine1', 'spine2']) more(p, o, mid(o), arm * 0.3);
    const x = ph * 40, i = Math.floor(x) % 40, f = x - Math.floor(x), at = (r) => lerp(r[i], r[(i + 1) % 40], f); p.hips.y += lerp(at(lifts(a)), at(lifts(b)), u) * leg / REF;
  }

  const pickIdle = () => { const l = (gait === 'f' ? ['look', 'idle2', 'fLook2', 'fThink1'] : ['look', 'idle2', 'look1', 'dust1', 'think1']).filter((n) => mot.clips[n]); return l[Math.floor(Math.random() * l.length)]; };
  function locomotion(out, dt) {
    const s = c.speed, leg = weightSeverity();
    // standing: a calm breathing loop, broken up now and then
    st.idleT += dt; const cl = mot.clips[st.idle];
    if (st.idleT > cl.dur) { st.idleT -= cl.dur; st.idleNext -= cl.dur; if (st.idle !== IDLE) st.idle = IDLE; else if (st.idleNext < 0) { st.idleNext = 8 + Math.random() * 14; st.idle = c.health < 45 && Math.random() < 0.6 ? 'cough' : c.injury.head > 0.4 ? 'sway' : pickIdle(); } }
    mot.sample(st.idle, st.idleT, out); if (st.idle !== IDLE) { const e = Math.min(st.idleT, cl.dur - st.idleT); if (e < 0.5) { mot.sample(IDLE, 0, tmp3); out.blend(tmp3, 1 - ss(0, 0.5, e)); } } else { const e = Math.min(st.idleT, cl.dur - st.idleT); if (e < 0.5) { mot.sample(IDLE, 0, tmp3); out.blend(tmp3, 1 - ss(0, 0.5, e)); } }
    if (st.actW > 0.001 && mot.clips[st.actName]) out.blend(mot.sample(st.actName, st.actT, tmp3), ss(0, 1, st.actW));
    const mv = ss(0.02, 0.75, s); if (mv <= 0) { st.rest = true; return out; }
    // behind a weapon nobody jogs: a quick walk, one foot always on the ground
    const quick = mot.clips.walkFast2?.strides, L = st.aims ? [GAITS[0], GAITS[1], quick ? ['walkFast2', 2] : GAITS[2]] : GAITS;
    let i = 0; while (i < L.length - 2 && s > L[i + 1][1]) i++; const u = clamp((s - L[i][1]) / (L[i + 1][1] - L[i][1]), 0, st.aims && !quick ? 0.45 : 1), a = L[i][0], b = L[i + 1][0];
    let len = lerp(mot.strideLength(a), mot.strideLength(b), u) * reach(s); const lw = ss(0.12, 0.55, leg), lr = ss(1.3, 2.4, s);
    if (lw > 0) len = lerp(len, lerp(mot.strideLength('limp'), mot.strideLength('limpRun'), lr), lw);
    const dz = c.injury.head > 0.35 && s < 2 ? ss(0.35, 0.8, c.injury.head) * 0.7 : 0; if (dz) len = lerp(len, mot.strideLength('drunk'), dz);
    [st.gA, st.gB, st.gU] = lw > 0.5 ? [lr > 0.5 ? 'limpRun' : 'limp', lr > 0.5 ? 'limpRun' : 'limp', 0] : [a, b, u];
    stance(st.gA); stance(st.gB); if (s > 3.15) { lifts(a); lifts(b); } // measured here, before the pose is worked out
    // the first step from standing: the weight is on one foot, the other one goes. The foot on the side of the turn goes first, otherwise the one that is behind.
    if (st.rest && dt > 0) { st.rest = false; const t = st.goalTurn || 0, z = rig.P[I.footL].z - rig.P[I.footR].z, k = Math.abs(t) > 0.35 ? (t > 0 ? 1 : 0) : Math.abs(z) > 0.04 ? (z > 0 ? 0 : 1) : Math.random() < 0.5 ? 0 : 1, q = stance(a)[k]; st.stride = Math.floor(st.stride) + (q[0] + q[1] * 0.5) % 1; }
    const old = st.stride; st.stride += (st.back ? -1 : 1) * dt * s / Math.max(0.5, len); const ph = st.stride % 1, n = Math.floor(st.stride);
    mot.sampleStride(a, ph, n, tmp); if (u > 0) tmp.blend(mot.sampleStride(b, ph, n, tmp2), u);
    if (s > 3.15 && lw < 0.5) stronger(tmp, a, b, u, s, ph);
    if (lw > 0) { mot.sampleStride(lr > 0.5 ? 'limpRun' : 'limp', ph, n, tmp2, mirrorLimp()); if (lr > 0 && lr < 1) tmp2.blend(mot.sampleStride(lr > 0.5 ? 'limp' : 'limpRun', ph, n, tmp3, mirrorLimp()), Math.min(lr, 1 - lr)); tmp.blend(tmp2, lw); }
    if (dz) tmp.blend(mot.sampleStride('drunk', ph, n, tmp2), dz);
    if (Math.abs(st.legYaw) > 0.02) sidestep(tmp, st.legYaw);
    out.blend(tmp, mv);
    for (const off of [0.06, 0.56]) if (Math.floor(old - off) !== Math.floor(st.stride - off) && s > 0.35) sound?.step(s, leg > 0.3 && (off < 0.5) === (c.injury.legL > c.injury.legR) ? leg : 0);
    return out;
  }

  // a phone stays at the ear while walking
  function phoneArm(out) { const w = st.actW * ss(0.02, 0.75, c.speed); if (w < 0.001 || !/phone|text/i.test(st.actName) || !mot.clips[st.actName]) return; mot.sample(st.actName, st.actT, tmp3); for (let k = I.clavicleR; k < rig.N; k++) if (!/thigh|calf|foot|toe/.test(mot.names[k])) out.n[k].slerp(tmp3.n[k], w); out.n[I.neck].slerp(tmp3.n[I.neck], w * 0.7); out.n[I.head].slerp(tmp3.n[I.head], w * 0.7); }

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
    turn('spine', rx(slump * 0.5 + st.flinch.x * 0.4 + st.sway.x * 0.4)); turn('spine1', rx(slump * 0.45 - b * amp * 0.45 + st.flinch.x * 0.35).multiply(rz(st.flinch.z * 0.4 + st.sway.z * 0.5)).multiply(ry(st.flinch.y * 0.5 + st.look * 0.14))); turn('spine2', rx(slump * 0.25 - b * amp * 0.75 + st.flinch.x * 0.25).multiply(rz(st.flinch.z * 0.3)));
    for (const [s, k] of [['L', 1], ['R', -1]]) { turn('clavicle' + s, rz(k * b * amp * 0.9)); turn('upperArm' + s, rz(k * (b * amp * 0.35))); }
    turn('neck', rx(-slump * 0.45 + b * amp * 0.5 - st.flinch.x * 0.3 - st.lookP * 0.4).multiply(ry(st.look * 0.45)).multiply(rz(-st.flinch.z * 0.3))); turn('head', rx(-slump * 0.2 + b * amp * 0.35 + inj.head * 0.12 - st.lookP * 0.5).multiply(ry(st.look * 0.5)).multiply(rz(inj.head * 0.1)));
  }
  // Feet on the ground. A foot that carries weight stays where it was put; standing still, the feet are only moved by
  // taking a step. Hips go down for landings and uneven ground.
  function feet(dt) {
    rig.fk(); const P = rig.P, w = c.grounded ? 1 - ss(2.5, 5, c.speed) * 0.7 : 0, FT = { L: P[I.footL].clone(), R: P[I.footR].clone() }, rot = {}; let low = 0, moved = false;
    const cs = Math.cos(c.heading + walker.off.yaw), sn = Math.sin(c.heading + walker.off.yaw), ox = object.position.x + walker.off.x, oz = object.position.z + walker.off.z, on = dt > 0 && c.grounded && c.mode !== 'ragdoll' && (c.distance ?? 0) < 30, still = walker.source === 'plain' && c.speed < 0.25, body = walker.off, yaw = c.heading + body.yaw;
    for (const s of ['L', 'R']) { const f = FT[s], b = P[I['toe' + s]], p = st.plant[s], q = st.plant[s === 'L' ? 'R' : 'L'], wx = ox + b.x * cs + b.z * sn, wz = oz - b.x * sn + b.z * cs, n = s === 'L' ? 0 : 1; const pace = dt > 0 ? Math.hypot(wx - p.wx, wz - p.wz) / dt : 0; p.wx = wx; p.wz = wz; // a foot that still swings, because one recording goes over into another, does not stop in the air
      const weight = on && (still || (walker.source === 'plain' ? st.gA && down(s, st.stride % 1) : walker.carry[n] && (p.on || pace < 2 + c.speed * 0.15)));
      if (dt <= 0 || (c.distance ?? 0) >= 30 || (p.on && Math.hypot(p.x - wx, p.z - wz) > 0.9)) { p.on = false; p.step = -1; p.ox = p.oz = p.oy = 0; continue; } // put down somewhere else: start afresh
      if (!on) { p.on = false; p.step = -1; } // off the ground: comes back to the recording little by little
      let lift = 0;
      if (p.step >= 0) { // a step on the spot
        p.step += dt / p.dur; const u = Math.min(1, p.step), e = 1 - u * u * (3 - 2 * u); p.ox = p.fx * e; p.oz = p.fz * e; p.oy = p.fy * e; lift = Math.sin(Math.PI * u) * p.lift; if (u >= 1) { p.step = -1; p.on = false; sound?.step(0.5); } else if (!still) { p.step = -1; p.on = false; } }
      if (p.step < 0) {
        if (weight) { if (!p.on) { p.on = true; p.x = wx + p.ox; p.z = wz + p.oz; p.yaw = yaw + p.oy; } p.ox = p.x - wx; p.oz = p.z - wz; p.oy = wrap(p.yaw - yaw); const d = Math.hypot(p.ox, p.oz), far = d > 0.13 || Math.abs(p.oy) > 0.5;
          if (still) { if (q.step < 0 && (far || (d > 0.045 && st.calm > 0.35)) && (Math.hypot(q.ox, q.oz) + Math.abs(q.oy) * 0.25 <= d + Math.abs(p.oy) * 0.25 + 0.01)) { p.step = 0; p.fx = p.ox; p.fz = p.oz; p.fy = p.oy; const big = Math.min(1, d / 0.3 + Math.abs(p.oy) / 1.6); p.dur = lerp(0.34, 0.24, big); p.lift = lerp(0.035, 0.085, big); }
            const m = 0.34; if (d > m) { p.x = wx + p.ox * m / d; p.z = wz + p.oz * m / d; } if (Math.abs(p.oy) > 1.05) p.yaw = yaw + Math.sign(p.oy) * 1.05; }
          else if (d > 0.34 || Math.abs(p.oy) > 0.9) { const k = Math.min(1, dt * 14); p.x -= p.ox * k; p.z -= p.oz * k; p.yaw -= p.oy * k; } }
        else { p.on = false; const k = Math.exp(-dt * 11); p.ox *= k; p.oz *= k; p.oy *= k; } }
      if (Math.abs(p.ox) + Math.abs(p.oz) + Math.abs(p.oy) + lift > 0.001) { moved = true; const vx = b.x - f.x, vz = b.z - f.z, co = Math.cos(p.oy), so = Math.sin(p.oy); f.x += p.ox * cs - p.oz * sn + vx - (vx * co + vz * so); f.z += p.ox * sn + p.oz * cs + vz - (vz * co - vx * so); f.y += lift; rot[s] = p.oy; } }
    st.calm = still && st.plant.L.step < 0 && st.plant.R.step < 0 ? (st.calm || 0) + dt : 0;
    // a street that climbs: both feet follow its slope at once, only kerbs and steps are smoothed
    const up = c.grounded && city?.heightAt ? (groundAt(ox + sn * 0.4, oz + cs * 0.4, object.position.y) - groundAt(ox - sn * 0.4, oz - cs * 0.4, object.position.y)) / 0.8 : 0; st.slope += (clamp(up, -0.5, 0.5) - st.slope) * Math.min(1, dt * 10);
    const axis = {}; for (const s of ['L', 'R']) { const f = FT[s], plane = st.slope * f.z; let h = 0, tilt = 0; if (w > 0 && city?.heightAt) { const p = f.clone().applyAxisAngle(Y, yaw).add(object.position); p.x += body.x; p.z += body.z; const g = groundAt(p.x, p.z, object.position.y); h = clamp(g - object.position.y - plane, -0.32, 0.32) * w;
        // the sole lies on the slope
        const t = rig.P[I['toe' + s]].clone().sub(rig.P[I['foot' + s]]).setY(0), l = t.length(), n = t.clone().applyAxisAngle(Y, yaw), e = groundAt(p.x + n.x, p.z + n.z, object.position.y) - g; tilt = Math.abs(e) < 0.6 * l ? Math.atan2(e, l) * w * (1 - ss(0.17, 0.3, f.y)) : 0; axis[s] = V(-t.z, 0, t.x).normalize(); }
      st.tilt[s] += (tilt - st.tilt[s]) * Math.min(1, dt * 14); if (Math.abs(st.tilt[s]) < 0.01 || !axis[s]) axis[s] = null; else moved = true; st.footH[s] += (h - st.footH[s]) * Math.min(1, dt * 16); if (Math.abs(plane) > 0.002) moved = true; const y = st.footH[s] + plane; f.y += y; low = Math.min(low, y); }
    const d = st.drop - low; if (!moved && Math.abs(d) < 0.002 && Math.abs(st.footH.L) + Math.abs(st.footH.R) < 0.002) return;
    // the weight moves over the standing foot during a step
    if (still) for (const [s, m] of [['L', -1], ['R', 1]]) if (st.plant[s].step >= 0) { const k = Math.sin(Math.PI * Math.min(1, st.plant[s].step)); rig.pose.hips.x += m * 0.035 * k; rig.pose.hips.y -= 0.012 * k; }
    rig.pose.hips.y -= d; if (st.drop > 0.02) { turn('hips', rx(st.drop * 0.9)); rig.pose.hips.z -= st.drop * 0.28; } rig.fk();
    for (const s of ['L', 'R']) { if (rot[s]) { const D = rig.D[I['foot' + s]].clone().premultiply(ry(rot[s])), pole = knee(s).applyAxisAngle(Y, rot[s] * 0.6); foot(s, FT[s], 1, pole); rig.setD(I['foot' + s], D); rig.fk(); } else foot(s, FT[s]); if (axis[s]) { rig.setD(I['foot' + s], rig.D[I['foot' + s]].clone().premultiply(Q().setFromAxisAngle(axis[s], st.tilt[s]))); rig.fk(); } }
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
  function finish(dt, plain = false) { if (!plain) { overlay(dt); feet(dt); hands(dt); c.gesture?.(hand, V, rig.P[I.head]); /* what another module does with the arms (places/) */ } else rig.fk(); }

  // ---------- being hurt
  const wound = (region, dirWorld, size) => { // find the skin point facing the blow
    const bone = { head: 'head', torso: 'spine1', armL: 'foreArmL', armR: 'foreArmR', legL: 'calfL', legR: 'calfR' }[region], r = { head: 0.085, torso: 0.13, armL: 0.045, armR: 0.045, legL: 0.06, legR: 0.06 }[region]; const k = I[bone];
    const p = rig.restT[k].clone(); if (region === 'head') p.y += 0.09 + Math.random() * 0.05; else if (region === 'torso') p.y += Math.random() * 0.22 - 0.04; else { const nx = rig.restT[I[bone.replace('foreArm', 'hand').replace('calf', 'foot')]]; p.lerp(nx, Math.random() * 0.6 - 0.15); }
    const d = dirWorld.clone().applyAxisAngle(Y, -c.heading).negate().applyQuaternion(rig.D[k].clone().multiply(rig.align[k]).invert()); d.y *= 0.3; if (d.lengthSq() < 1e-4) d.set(0, 0, 1); d.normalize(); p.addScaledVector(d, r);
    skin.mark(rig.bindInvPos(p), size * (region === 'head' ? 0.55 : 1)); };
  // struck but standing: the part that was hit gives way, seen from where the blow came
  function flinchAt(region, dir) { const l = dir.clone().setY(0); if (l.lengthSq() < 0.01) return; l.normalize().applyAxisAngle(Y, -c.heading); const arm = region === 'armL' ? 1 : region === 'armR' ? -1 : 0, leg = region.startsWith('leg'); st.flinchV.x += l.z * (leg ? -1 : 2.2) + (l.z < 0 && region === 'torso' ? 1.4 : 0); st.flinchV.z -= l.x * 2; st.flinchV.y += arm * l.z * -3 + (arm ? 0 : rnd(-1, 1)); if (leg) st.dropV += 1.5; if (l.z < -0.3 && !leg) { st.hitT = 0; st.hitClip = region === 'head' ? 'hitHead' : 'hitChest'; } }
  const onBlood = (e) => blood.onHurt?.(e);
  c.hurt = (amount, region = 'torso', dir = V(0, 0, -1), bleeds = true) => {
    if (!c.alive || amount <= 0 || child) return; c.health = Math.max(0, c.health - amount); c.injury[region] = clamp(c.injury[region] + amount / 38); st.regen = -8; st.last = { region, amount, dir: dir.clone(), t: st.idleT }; if (amount > 5 && c.mode === 'move' && ready) flinchAt(region, dir);
    if (ready && bleeds && amount > 5) wound(region, dir, clamp(0.05 + amount * 0.0028, 0.06, 0.2)); if (bleeds) onBlood({ character: c, amount, region, direction: dir }); c.onHurt?.({ amount, region }); if (c.health <= 0) die(); };
  // How somebody falls depends on what hit them. A shot in the head: everything lets go at once. In the body: a few steps with a hand on the wound,
  // then the knees give way one after the other. In a leg: that side goes first. No blow at all (burns, blood loss): slowly onto the knees.
  const rnd = (a, b) => a + Math.random() * (b - a), other = (s) => (s === 'L' ? 'R' : 'L');
  function collapse(region = st.last?.region || 'torso') {
    const a = rnd(0.3, 0.5), b = a + rnd(0.12, 0.4), lr = Math.random() < 0.5 ? [a, b] : [b, a], hand = region === 'armR' ? 'L' : region === 'armL' ? 'R' : Math.random() < 0.6 ? 'R' : 'L';
    if (region === 'head') return { legs: lr.map((x) => x * 0.45), core: 0.14 }; if (region === 'legL') return { legs: [0.12, rnd(0.4, 0.6)], core: 0.6, clutch: null }; if (region === 'legR') return { legs: [rnd(0.4, 0.6), 0.12], core: 0.6 };
    return { legs: lr, core: rnd(0.7, 1.2), clutch: 'torso', hand }; }
  // still on the feet for a moment, already lost
  function drop(dt) { const d = st.dying; d.t += dt; if (d.t > d.len || c.mode !== 'move') { st.dying = null; if (c.mode === 'move') { const v = st.vel.clone(), tip = d.dir.clone().multiplyScalar(d.tip); fall((j, p) => v.clone().addScaledVector(tip, clamp((p.y - object.position.y) / 1.5, 0, 1.1)), collapse(d.region)); } return; }
    const u = d.t / d.len; st.hold = Math.min(1, st.hold + dt * 7); st.dropV += dt * 15 * u; st.flinchV.x += dt * (d.front > 0 ? 26 * (0.35 + u) : lerp(14, -16, u)); st.push = 0.2; st.vel.addScaledVector(d.dir, dt * d.pull); const s = Math.hypot(st.vel.x, st.vel.z); if (s > 1.7) st.vel.multiplyScalar(1.7 / s); }
  function die() { c.alive = false; const L = st.last; if (c.mode === 'toCar') { c.car = null; setMode('move'); } if (c.mode === 'move' && c.grounded && L && st.t >= 0 && L.region !== 'head' && c.speed < 4 && L.amount < 75) { // a few steps first
      const l = L.dir.clone().setY(0); if (l.lengthSq() < 0.01) l.set(Math.sin(c.heading), 0, Math.cos(c.heading)).multiplyScalar(Math.random() < 0.6 ? 1 : -1); l.normalize(); const own = c.speed; const fr = l.x * Math.sin(c.heading) + l.z * Math.cos(c.heading); st.vel.lerp(l.clone().multiplyScalar(0.8), 0.6); c.speed = own * 0.5; if (L.region.startsWith('leg')) l.addScaledVector(V(Math.cos(c.heading), 0, -Math.sin(c.heading)), L.region === 'legL' ? 0.7 : -0.7).normalize(); /* towards the leg that gives way */ st.dying = { t: 0, len: L.region.startsWith('leg') ? rnd(0.1, 0.25) : rnd(0.3, 0.85), dir: l, front: fr > 0 ? 0.6 : -0.2, pull: rnd(1.2, 2.6), tip: rnd(0.9, 1.6) + (fr < 0 ? 0.7 : 0) + (L.region.startsWith('leg') ? 0.7 : 0), region: L.region }; c.onDeath?.(); return; }
    if (c.mode === 'seat' && c.car?.bike) { const k = c.car, v = st.vel.copy(views.get(k)?.vel ?? V()).clone(); k.rider = false; thrown(k, v); } else if (c.mode !== 'ragdoll' && c.mode !== 'seat' && c.mode !== 'ride' && c.mode !== 'swim') { const d = (L?.dir || V()).clone().setY(0); if (d.lengthSq() < 0.01) d.set(rnd(-1, 1), 0, rnd(-1, 1)); fall((j, p) => st.vel.clone().addScaledVector(d, clamp((p.y - object.position.y - 0.6) * 0.9, 0, 0.9)), collapse()); } else if (c.mode === 'ragdoll' && rag.m) rag.m.brace = 0; c.onDeath?.(); }
  function fall(vel, muscle = null) { if (!ready || child) return; st.dying = null; object.updateMatrixWorld(true); rig.fk(); const M = lean.matrixWorld, P = rig.P.map((p) => p.clone().applyMatrix4(M)), h = V(0, 0.11, 0.02).applyQuaternion(rig.D[I.head]).add(rig.P[I.head]).applyMatrix4(M); rag.city = city; rag.start(P, h, vel, muscle || { legs: [rnd(0.1, 0.3), rnd(0.1, 0.3)], core: c.alive ? 0.8 : 0.3, brace: c.alive ? 1 : 0 }); setMode('ragdoll'); st.felt = {}; st.fell = { at: rag.center(V()), v: 0, sum: 0, was: null }; c.grounded = true; }
  // a blow: impulse in N·s (world), point in world. Small ones rock the body, bigger ones knock it over.
  c.hit = ({ impulse, point = null, damage = null }) => { if (!ready || c.car || child) return; const dv = impulse.clone().divideScalar(78), v = dv.length(), y = point ? point.y - object.position.y : 1.1; const l = dv.clone().applyAxisAngle(Y, -c.heading);
    const region = y > 1.5 ? 'head' : y > 0.85 ? 'torso' : (l.x > 0 ? 'legR' : 'legL'); st.flinchV.x += l.z * 2.4; st.flinchV.z -= l.x * 2.4; st.flinchV.y += l.x; c.hurt(damage ?? Math.max(0, (v - 0.8) * 9), region, dv.clone().normalize());
    if (st.dying && v <= 2.6) { st.vel.addScaledVector(dv, 0.8); st.dying.dir.lerp(dv.clone().setY(0).normalize(), 0.7); st.dying.tip = clamp(st.dying.tip + v * 0.5, 0.9, 2.8); return; }
    if (c.mode === 'move' || c.mode === 'getup') { if (v > 2.2 || !c.alive) fall((j, p) => st.vel.clone().addScaledVector(dv, 0.5 + 0.9 * Math.exp(-((p.y - object.position.y - y) ** 2) * 6)), c.alive ? { legs: [rnd(0.25, 0.5), rnd(0.25, 0.5)], core: 0.9, brace: 1 } : collapse(region)); else { st.vel.add(dv); st.push = 0.45; } } };
  c.knockDown = (v = V(0, 0, 0)) => fall((j, p) => st.vel.clone().add(v.clone().multiplyScalar(0.5 + (p.y - object.position.y) * 0.5)), c.alive ? { legs: [rnd(0.2, 0.5), rnd(0.2, 0.5)], core: 0.9, brace: 1 } : collapse());
  c.revive = (x = c.position.x, z = c.position.z, heading = c.heading) => { const k = c.car; if (k) { unhook(k); k.setDoor?.(0); if (k.bike) k.rider = false; } sitting?.end(); sitting = null; if (city?.inside?.(x, z)) [x, z] = city.wayOut(x, z) || [x, z]; Object.assign(c, { health: 100, stamina: 100, exhausted: false, alive: true, waits: false, heading, speed: 0, vy: 0, car: null }); for (const k in c.injury) c.injury[k] = 0; object.position.set(x, groundAt(x, z, 0), z); st.vel.set(0, 0, 0); st.flinch.set(0, 0, 0); st.flinchV.set(0, 0, 0); st.drop = st.dropV = st.hands = 0; object.rotation.set(0, heading, 0); skin?.clear(); st.dying = null; st.hitT = 9; st.ax = st.az = 0; st.rest = true; setMode('move'); walker?.stop(); lean.position.set(0, 0, 0); };
  /** Somebody who lies there, hurt or dead, is helped (medics/): alive again, and gets up. `c.waits` = true: too badly hurt to get up alone. */
  c.comeRound = (health = 60) => { c.waits = false; if (c.mode !== 'ragdoll') return false; c.alive = true; c.health = Math.max(c.health, health); st.last = null; for (const k in c.injury) c.injury[k] = Math.min(c.injury[k], 0.25); return true; };
  c.heal = (amount) => { c.health = Math.min(100, c.health + amount); for (const k in c.injury) c.injury[k] = Math.max(0, c.injury[k] - amount / 60); };

  // ---------- at the low table (xontaxta): cross-legged on the ko'rpacha, green tea from a piyola, osh from the lagan
  let sitting = null, left = null;
  // seat: { x, y, z, heading, reach } y = height of the platform, reach = distance to the middle of the table. Stands up when asked to move, or with c.rise().
  c.sit = (seat) => { if (!ready) return false; c.revive(seat.x, seat.z, seat.heading); object.position.y = seat.y ?? groundAt(seat.x, seat.z, 0); left?.clear(); left = sitting = createSeat({ T, rig, mot, object, seat: { reach: 0.8, ...seat }, turn, hand, foot, knee }); st.stamina = 100; lean.quaternion.identity(); st.leanX = st.leanZ = 0; setMode('sit'); table(1 / 60, {}); rig.apply(); return true; };
  c.rise = () => { if (c.mode === 'sit') sitting.leave = true; };
  function table(dt, input) {
    st.idleT += dt; const done = sitting.step(dt, st, sound); if (st.t > 1.2 && Math.hypot(input.x || 0, input.z || 0) > 0.4) sitting.leave = true;
    if (!done) return; snap.copy(rig.pose); mot.sample('riseSit', 0, tmp, { loop: false }); const d = V(rig.pose.hips.x - tmp.hips.x, 0, rig.pose.hips.z - tmp.hips.z).applyAxisAngle(Y, c.heading); object.position.add(d); snap.hips.x = tmp.hips.x; snap.hips.z = tmp.hips.z; sitting.end(); sitting = null;
    st.up = { name: 'riseSit', mirror: false, t: 0, fresh: true, dur: mot.clips.riseSit.dur, rate: 1.15, back: 0.16 }; setMode('getup'); }

  // ---------- cars
  const views = new Map();
  const view = (car, dt) => { let v = views.get(car); if (!v) views.set(car, (v = { car, vel: V(), last: car.position.clone(), size: car.size || CAR, position: car.position })); if (car.velocity) v.vel.copy(car.velocity); else if (dt > 0) v.vel.copy(car.position).sub(v.last).divideScalar(dt); if (v.vel.length() > 90) v.vel.set(0, 0, 0); v.last.copy(car.position); v.heading = car.heading; v.boxes ||= carBoxes(v.size); return v; };
  const toCar = (p, car) => p.clone().sub(car.position).applyAxisAngle(Y, -car.heading), fromCar = (p, car) => p.clone().applyAxisAngle(Y, car.heading).add(car.position);
  const blockedBy = (v) => { const p = toCar(object.position, v), hw = v.size.width / 2 + 0.31, hl = v.size.length / 2 + 0.31, ox = hw - Math.abs(p.x), oz = hl - Math.abs(p.z); if (ox < 0 || oz < 0 || p.y > v.size.height || p.y < -1.7) return null; return (oz < ox ? V(0, 0, Math.sign(p.z)) : V(Math.sign(p.x), 0, 0)).applyAxisAngle(Y, v.heading); }; // the side of a car that somebody stands against
  function carTouch(v) {
    const p = toCar(object.position, v), r = 0.27, hw = v.size.width / 2 + r, hl = v.size.length / 2 + r; if (Math.abs(p.x) > hw || Math.abs(p.z) > hl || p.y > v.size.height || p.y < -1.7) return;
    const ox = hw - Math.abs(p.x), oz = hl - Math.abs(p.z), rel = v.vel.clone().sub(st.vel), rl = rel.clone().applyAxisAngle(Y, -v.heading); let n; const frontal = Math.abs(rl.z) > 1.5 && oz < Math.abs(rl.z) * 0.12 + 0.3;
    n = frontal || oz < ox ? V(0, 0, Math.sign(p.z)) : V(Math.sign(p.x), 0, 0); const vn = rl.dot(n); if (n.z) p.z = n.z * hl; else p.x = n.x * hw; const w = fromCar(p, v); object.position.x = w.x; object.position.z = w.z; const nw = n.clone().applyAxisAngle(Y, v.heading);
    // only the car's own speed can hurt: running into a parked car is a bump, a slow car shoves, a faster one knocks over
    const by = v.vel.dot(nw), own = Math.max(0, -st.vel.dot(nw)); if (child) { if (by > 0.2) { st.vel.addScaledVector(nw, Math.max(0, by - st.vel.dot(nw))); st.push = 0.4; } return; } if (by > 3.2) return struck(v, nw, by + Math.min(own, by) * 0.5);
    const l = nw.clone().applyAxisAngle(Y, -c.heading); if (own > 0.3) { if (own > 2 && !(st.bump > 0)) { sound?.thud(own * 0.6); st.flinchV.x += l.z * own * 0.7; st.flinchV.z -= l.x * own * 0.7; } if (!(st.bump > 0)) c.speed = Math.max(0, c.speed - own * 0.85); st.bump = 0.6; st.vel.addScaledVector(nw, own); }
    if (by > 0.5 && vn > 0.5) { st.vel.addScaledVector(nw, Math.max(0, by - st.vel.dot(nw))); st.push = 0.4; st.flinchV.x += l.z * vn; st.flinchV.z -= l.x * vn; }
  }
  // struck by a car: the bumper takes the legs, the body folds over the bonnet
  function struck(v, n, vn) {
    const kmh = vn * 3.6, l = n.clone().applyAxisAngle(Y, -c.heading), side = l.x > 0 ? 'legR' : 'legL', D = Math.max(0, vn - 1.5) ** 2 * 0.42; const y0 = object.position.y, lead = 0.95;
    fall((j, p) => { const h = p.y - y0, k = h < lead ? 0.92 : lerp(0.72, 0.18, clamp((h - lead) / 0.75)); return st.vel.clone().multiplyScalar(0.5).addScaledVector(n, vn * k).add(V(0, h < lead ? vn * 0.1 : 0, 0)); }, { core: 0.25, brace: vn < 9 ? 1 : 0.35 }); // the legs are swept away, slower hits leave time to put the hands out
    c.hurt(D * 0.45, side, n); if (c.alive) c.hurt(D * 0.2, 'torso', n); sound?.thud(vn * 1.2); v.car.applyImpulse?.(n.clone().multiplyScalar(-78 * vn * 0.8), object.position.clone().add(V(0, 0.6, 0))); c.onStruck?.({ kmh, car: v.car }); }

  // c.riding = { car, seat, side }: a passenger. side 1 left, -1 right; everything is worked out on the left and mirrored at the end
  // st.via: another door than the own one, because a wall stands before that; n -1 is the driver's
  const placeOf = (car) => (st.via?.car === car ? (st.via.n < 0 ? null : st.via) : c.riding?.car === car ? c.riding : null);
  const seatOf = (car) => placeOf(car) ? V(Math.abs(placeOf(car).seat.x), placeOf(car).seat.y, placeOf(car).seat.z) : car.seat ? V(car.seat.x, car.seat.y, car.wheel ? Math.max(car.seat.z, Math.min(car.seat.z + 0.14, car.wheel.z - 0.62)) : car.seat.z) : V(0.36, 0.52, -0.02);
  const doorZ = (car) => seatOf(car).z - 0.12;
  const doorX = (car) => car.bike ? 0.62 : (car.size || CAR).width / 2 + 0.5;
  c.canEnter = (car) => c.alive && c.mode === 'move' && c.grounded && fromCar(V(doorX(car), 0, doorZ(car)), car).distanceTo(c.position) < 6 && (views.get(car)?.vel.length() ?? 0) < 1.5;
  const sideOf = (car) => placeOf(car)?.side ?? 1, doorTo = (car, v) => { const p = placeOf(car); if (p) car.setSeatDoor?.(p.n, v); else car.setDoor?.(v); };
  // passenger seats in car space: car.seats [[x, y, z], ...] when the car has them, otherwise the usual three of a saloon
  c.seatsOf = (car) => { if (car.bike || !car.seat) return []; const s = car.seat, z = car.size || CAR; return (car.seats || (z.length < 6 ? [[-Math.abs(s.x), s.y, s.z], [Math.abs(s.x) * 0.95, s.y + 0.02, s.z - 0.8], [-Math.abs(s.x) * 0.95, s.y + 0.02, s.z - 0.8]] : [])).map((q) => V(...q)); };
  const doorOf = (car, q) => fromCar(V((q.x < 0 ? -1 : 1) * doorX(car), 0, q.z - 0.12), car);
  // The door to use: the own one, or the next that no wall stands before; null when the car is walled in. What comes back goes into st.via, false: the own door
  function doorFree(car) { const own = c.riding?.car === car ? c.riding.n : -1, all = [{ car, n: -1, side: 1 }, ...c.seatsOf(car).map((q, n) => ({ car, n, seat: q, side: q.x < 0 ? -1 : 1 }))].filter((d) => d.n < 3), y = car.position.y + 0.9, me = all.find((d) => d.n === own) || all[0], z = (d) => (d.seat || car.seat || V()).z;
    const free = (d) => { const e = fromCar(V(d.side * doorX(car), 0, z(d) - 0.12), car), m = fromCar(V(0, 0, z(d) - 0.12), car); if (city?.crosses?.([m.x, m.z], [e.x, e.z], y)) return false; const h = city?.collide?.(e.x, e.z, 0.27, y); return !h || Math.hypot(h.x - e.x, h.z - e.z) < 0.12; };
    all.sort((a, b) => (Math.abs(z(a) - z(me)) + (a.side === me.side ? 0.1 : 0)) - (Math.abs(z(b) - z(me)) + (b.side === me.side ? 0.1 : 0))); const d = [me, ...all.filter((q) => q !== me)].find(free); return d ? (d === me ? false : d) : null; }
  // a place on the ground beside the car that is on the same side of the walls as the car itself
  function outside(car, p) { const y = car.position.y + 0.9, walled = (q) => city?.crosses?.([car.position.x, car.position.z], [q.x, q.z], y); if (!walled(p)) return p; const l = (car.size || CAR).length / 2 + 0.5, a = toCar(p, car); return [V(-a.x, a.y, a.z), V(0, 0, -l), V(0, 0, l)].map((q) => fromCar(q, car)).find((q) => !walled(q)) || p; }
  // nearest free passenger seat within reach, or -1. taken: seat numbers somebody already sits in
  c.nearestSeat = (car, taken = []) => { if (!c.alive || c.mode !== 'move' || !c.grounded || (views.get(car)?.vel.length() ?? car.velocity?.length?.() ?? 0) > 1.5) return -1; let best = -1, d = 4.5; c.seatsOf(car).forEach((q, n) => { const e = doorOf(car, q).distanceTo(c.position); if (e < d && !taken.includes(n)) { d = e; best = n; } }); return best; };
  // get in as a passenger: walks to the door, sits down, then mode 'ride'. now: already in the seat (another player's person)
  c.ride = (car, n = c.nearestSeat(car), { now = false } = {}) => { const seat = c.seatsOf(car)[n]; if (!ready || !seat || !c.alive || (!now && (c.mode !== 'move' || c.nearestSeat(car) < 0))) return false; if (now && c.car) unhook(c.car); c.car = car; c.riding = { car, n, seat, side: seat.x < 0 ? -1 : 1 }; if (now) { st.cv = null; hookCrash(car); } setMode(now ? 'ride' : 'toCar'); if (!now) st.via = doorFree(car) || null; return true; };
  // get out. jump: out of a moving car, now: the car is gone, simply stand there
  c.leave = ({ jump = false, now = false } = {}) => { const r = c.riding; if (!r || !c.car || !c.alive) return false; const car = r.car, v = views.get(car)?.vel ?? V(); if (now) { rig.apply(); c.heading = car.heading; const p = outside(car, doorOf(car, r.seat)); unhook(car); object.position.set(p.x, groundAt(p.x, p.z, p.y), p.z); object.rotation.set(0, c.heading, 0); st.vel.set(0, 0, 0); c.speed = 0; snap.copy(rig.pose); snap.hips.x = snap.hips.z = 0; c.car = null; setMode('move'); stands(0.12); st.idle = IDLE; return true; }
    if (c.mode !== 'ride') return false; if (v.length() > 1) { if (!jump) return false; const fast = v.length(); thrown(car, v.clone().add(V(r.side * 2.4, 0.6, 0).applyAxisAngle(Y, car.heading))); c.hurt(Math.max(0, fast - 4) ** 2 * 0.13, r.side > 0 ? 'armL' : 'armR', V(0, -1, 0)); return true; } return climbOut(car); };
  /** Walk to the driver's door and get in. Somebody in the seat (a character in mode 'seat' of this car: `driver`, or car.driver) is pulled out onto the road first.
   *  car.driver may be 'soon' while that person is still loading. onTaken(driver) comes when the seat is free, onCancel() when it came to nothing. */
  c.enter = (car, { driver, onTaken, onCancel } = {}) => { if (!c.canEnter(car)) return false; c.car = car; st.job = { car, driver, onTaken, onCancel, taken: false }; car.full?.(); setMode('toCar'); if (!car.bike && !sitter(car)) st.via = doorFree(car) || null; return true; };
  const inSeat = (car, d) => d && d !== c && d !== 'soon' && d.mode === 'seat' && d.car === car && !d.child && d.pulled ? d : null, sitter = (car) => (st.job && st.job.driver !== undefined ? st.job.driver : car.driver);
  const take = (d) => { const j = st.job; if (!j || j.taken) return; j.taken = true; if (j.car.driver) j.car.driver = null; j.onTaken?.(d); };
  // pulled out of the seat by somebody: half a second in their hands, then onto the road
  c.pulled = () => { if (!ready || child || c.mode !== 'seat' || !c.car || c.car.bike) return false; setMode('exit'); st.yank = true; return true; };
  c.exit = () => { if (c.mode !== 'seat' || !c.alive) return false; if ((views.get(c.car)?.vel.length() ?? 0) > (c.car.bike ? 2.5 : 1)) return false; return climbOut(c.car); };
  // out by a door that opens; walled in on every side, everybody stays in
  function climbOut(car) { const d = car.bike ? false : doorFree(car); if (d === null) return false; setMode('exit'); st.via = d || null; st.over = d ? OVER : 0; return true; }
  // seconds from standing at the door to sitting with it shut, and back; the same for everybody. LIFT: picking a motorcycle up first, OVER: from one seat to the next
  const OVER = 0.5, IN = 1.4, OUT = 1.4, BIKE_IN = 1.3, BIKE_OUT = 1.2, LIFT = 1.2;
  // body in car space. u: 0 standing by the door .. 1 seated; d: door 0..1; h: reaching for the handle
  function carPose(car, u, h, close) {
    const at = placeOf(car), guest = !!at, back = guest && at.seat.z < (car.seat?.z ?? 0) - 0.4; const s = seatOf(car), k = mot.scale, x0 = doorX(car), p = rig.pose, w = ss(0.1, 0.75, u); mot.sample('idle', st.idleT, p); mot.sample('sit', st.t % 6, tmp); const standY = p.hips.y; p.blend(tmp, w); p.n[0].slerp(Q(), w);
    const a = ss(0, 0.45, u), b = ss(0.25, 0.8, u), e = ss(0.6, 1, u); p.hips.set(lerp(lerp(x0, s.x + 0.42, a), s.x, b), lerp(lerp(standY, 0.72, a), s.y, ss(0.35, 0.9, u)), lerp(doorZ(car), s.z, ss(0, 0.6, u)));
    const high = guest ? 0 : clamp((s.y - 0.85) / 0.5); if (high) { p.hips.y = lerp(p.hips.y, lerp(standY, s.y, ss(0, 0.62, u)) + 0.1 * Math.sin(Math.PI * clamp(u / 0.9)), high); p.hips.x = lerp(p.hips.x, lerp(lerp(x0, (car.size || CAR).width / 2 + 0.12, ss(0, 0.35, u)), s.x, ss(0.42, 0.86, u)), high); } // a lorry: climb up first, then in
    if (e > 0 && !car.open) p.hips.y -= e * clamp(s.y + 0.98 - ((car.size || CAR).height - 0.17), 0, 0.15); /* a low roof: sit deeper, no cap through the roof */ const duck = Math.sin(Math.PI * clamp(u * 1.05)) * (1 - 0.65 * high), rec = -0.3 * e; p.n[0].premultiply(rx(rec * 0.8 + duck * 0.3)); turn('spine', rx(duck * 0.3 + st.sway.x * 0.5).multiply(rz(duck * 0.16))); turn('spine1', rx(duck * 0.3 + rec * 0.15 + st.sway.x * 0.5).multiply(rz(st.sway.z * 0.7 + duck * 0.12))); turn('neck', rx(duck * 0.25 - rec * 0.1 + st.flinch.x).multiply(rz(-st.sway.z * 0.6))); turn('head', rx(-rec * 0.05 + duck * 0.1 + st.flinch.x * 0.8).multiply(ry(st.look * 0.6)));
    const br = Math.sin(st.breath * 6.283) * (0.01 + 0.04 * st.effort); turn('spine2', rx(-br)); rig.fk();
    // right leg first, then the left follows the body in
    const arc = (A, B, t, lift) => A.clone().lerp(B, ss(0, 1, t)).add(V(0, Math.sin(Math.PI * clamp(t)) * lift, 0)); const fy = Math.max(s.y - 0.3, 0.34), reach = back ? -0.16 : 0;
    const z0 = doorZ(car) + 0.02, R0 = V(x0 - 0.1, 0.1 * k, z0), R1 = V(s.x - 0.1, fy, s.z + 0.66 + reach), Lx = (car.size || CAR).width / 2 + 0.2, L0 = arc(V(x0 + 0.1, 0.1 * k, z0), V(Lx, lerp(0.1 * k, s.y - 0.75, high), z0 + 0.12), clamp((u - 0.3 + 0.18 * high) / 0.2), 0.05), L1 = V(s.x + 0.12, fy - 0.02, s.z + 0.6 + reach); const gas = guest ? 0 : clamp(car.throttle ?? 0) * 0.03;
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
    const k = mot.scale, p = rig.pose, s = V(car.seat.x, car.seat.y + 0.105 * k, car.seat.z + 0.02), up = ss(0.55, 1, u), v = views.get(car)?.vel.length() ?? 0, ped = car.pedalsNow?.(), tuck = ped ? 0.5 : ss(6, 30, v) * 0.16; if (ped) { st.rise += ((car.tiring || 0) * (1 - st.down) - st.rise) * Math.min(1, dt * 3); s.y += 0.05 * st.rise; s.z += 0.17 * st.rise; s.x += 0.035 * st.rise * Math.sin(car.physics?.crank ?? car.crank ?? 0); }
    qy.setFromAxisAngle(Y, car.heading); qb.copy(car.object ? car.object.quaternion : qy); object.quaternion.copy(qy).slerp(qb, up); const T1 = object.quaternion.clone().invert().multiply(qb), at = (q) => V(q.x, q.y, q.z).applyQuaternion(T1), flat = object.quaternion.clone().invert().multiply(qy), level = (x, y, z) => V(x, y, z).applyQuaternion(flat);
    mot.sample('idle', st.idleT, p); mot.sample('sit', st.idleT % 6, tmp); const standY = p.hips.y; p.blend(tmp, ss(0.3, 1, u) * 0.85); p.n[0].slerp(Q(), ss(0.2, 0.8, u));
    const H = bend([V(0.62, standY, s.z + 0.02), V(0.42, standY - 0.03, s.z + 0.02), V(0.17, Math.max(standY, s.y + 0.06), s.z - 0.02), V(s.x, s.y, s.z)], u), sm = Math.sin(Math.PI * clamp(u * 1.02)); p.hips.copy(up > 0 ? H.lerp(at(s), up) : H); if (ped) { const q = Math.max(st.down, 1 - ss(0.8, 1, u)) * ss(0.7, 1, u); p.hips.x += 0.08 * q; p.hips.y -= 0.085 * q; p.hips.z += 0.07 * q; } // off the high saddle to reach the road
    const pitch = 0.1 * up + tuck * 0.6 + 0.3 * sm, back = -0.06 * up + tuck * 0.5 + 0.16 * sm, tilt = (car.lean || 0) * up * clamp(v / 4, 0.25, 1); p.n[0].premultiply(rx(pitch).multiply(rz(-0.22 * sm)));
    turn('spine', rx(back + st.sway.x * 0.5).multiply(rz(tilt * 0.12))); turn('spine1', rx(back * 0.9 + st.sway.x * 0.4).multiply(rz(tilt * 0.12 + st.sway.z * 0.3))); turn('spine2', rx(back * 0.5 - Math.sin(st.breath * 6.283) * (0.01 + 0.03 * st.effort)).multiply(rz(tilt * 0.06)));
    turn('neck', rx(-(pitch + back) * 0.42 - 0.14 * up + st.flinch.x).multiply(ry(st.look * 0.5)).multiply(rz(tilt * 0.3))); turn('head', rx(-(pitch + back) * 0.42 - 0.12 * up + st.flinch.x * 0.6).multiply(ry(st.look * 0.6)).multiply(rz(tilt * 0.35))); rig.fk();
    // feet: the right leg swings over the back, the left one stays down until the bike moves
    st.down += ((car.standing ?? 0) - st.down) * Math.min(1, dt * 9); const an = mot.rest[I.footL].y * k, dn = Math.max(st.down, 1 - ss(0.8, 1, u)), P = ped || car.pegs, out = ped ? 0 : 0.03, heel = ped ? -0.11 : -0.05, sole = an * (ped ? 1.05 : 0.82), high = ped ? (q) => 0.35 * Math.max(0, 0.29 - q.y) : () => 0, pegL = at({ x: P.L.x + out, y: P.L.y + sole + high(P.L), z: P.L.z + heel }), pegR = at({ x: P.R.x - out, y: P.R.y + sole + high(P.R), z: P.R.z + heel }), toe = ped ? (q) => 0.12 + 0.9 * (0.29 - q.y) : () => 0.1;
    const gl = level(0.33, an, s.z + 0.16), L = pegL.lerp(gl, dn); L.y += Math.sin(Math.PI * dn) * 0.03; foot('L', L, 1, V(ped ? 0.08 + 0.3 * dn : 0.35 + 0.1 * dn, 0.45, 1).applyQuaternion(flat));
    const R = bend(car.stepThrough ? [V(0.5, an, s.z + 0.1), V(0.42, 0.34, s.z + 0.3), V(0.2, 0.46, s.z + 0.42), V(0, 0.46, s.z + 0.43), pegR] /* over the floor board */ : [V(0.5, an, s.z - 0.12), V(0.48, 0.42, s.z - 0.5), V(0.22, 0.98, s.z - 0.6), V(-0.2, 0.95, s.z - 0.42), V(-0.34, 0.5, s.z - 0.05), pegR], ss(0.16, 0.95, u)); foot('R', R, 1, V((ped ? -0.08 : -0.5) - 0.5 * Math.sin(Math.PI * clamp((u - 0.2) / 0.7)), 0.45, 1).applyQuaternion(flat)); rig.setD(I.footL, flat.clone().slerp(T1, 1 - dn).multiply(ry(ped ? 0.03 : 0.12)).multiply(rx(toe(P.L) * (1 - dn)))); rig.setD(I.footR, T1.clone().multiply(ry(ped ? -0.03 : -0.12)).multiply(rx(toe(P.R) + 0.7 * Math.sin(Math.PI * clamp((u - 0.16) / 0.8))))); rig.fk();
    const G = car.gripsNow?.() || car.grips; for (const [q, m] of [['L', 1], ['R', -1]]) { const w = q === 'L' ? ss(0.04, 0.22, u) : ss(0.14, 0.36, u), g = at(G[q]); hand(q, g.add(V(m * 0.005, 0.045, -0.085)), w, V(m * 0.75, -0.55, -0.35)); if (w > 0.4) for (const f of ['index', 'middle', 'ring', 'pinky']) for (let i = 1; i < 4; i++) rig.pose.n[I[f + i + q]].premultiply(rz(-m * 0.55 * w)); } rig.fk();
  }
  // leaving the saddle the hard way
  function thrown(car, v) { if (c.car !== car || c.mode === 'ragdoll') return; unhook(car); c.car = null; st.off = car; st.vel.copy(v); fall(() => v.clone().add(V((Math.random() - 0.5) * 0.4, 0.3, (Math.random() - 0.5) * 0.4))); c.onThrown?.(v); }
  function onBike(dt) {
    const car = c.car; if (c.mode === 'enter' && st.lift < LIFT && (car.down || st.lift)) { object.position.y = groundAt(object.position.x, object.position.z, car.position.y); } if (c.mode === 'seat') { if (car.rider === false && car.down) return thrown(car, views.get(car)?.vel.clone() ?? V()); return bikePose(car, 1, dt); }
    if (c.mode === 'enter') { if ((car.down && !st.picked) || (st.lift && st.lift < LIFT)) { // squat, take the bars, stand up with the bike
        st.lift += dt; st.t = 0; const u = st.lift / LIFT; object.quaternion.setFromAxisAngle(Y, car.heading); mot.sample('crouchOut', lerp(0.1, mot.clips.crouchOut.dur, ss(0.3, 1, u)), rig.pose, { loop: false }); rig.pose.hips.x += doorX(car) + 0.22 * (1 - ss(0.5, 1, u)); rig.fk();
        if (u > 0.2 && car.object && car.gripsNow) { object.updateMatrixWorld(true); const g = object.worldToLocal(car.object.localToWorld(V().copy(car.gripsNow().L))); g.y = Math.max(g.y, 0.12); hand('R', g.add(V(0.02, 0.04, -0.06)), ss(0.2, 0.4, u) * (1 - ss(0.9, 1, u) * 0.6), V(-0.4, -0.6, -0.5)); }
        if (u < 0.3) { rig.pose.blend(snap, 1 - ss(0, 0.3, u)); rig.fk(); } if (u >= 0.35 && !st.picked) { st.picked = true; car.pickUp?.(0.95); } if (st.lift >= LIFT) { snap.copy(rig.pose); if (car.down) { st.lift = 0; toSide(car, 0); } } return; }
      if (st.t > 0.1) take(null); const t = st.t / BIKE_IN, u = ss(0, 1, t); bikePose(car, u, dt); if (st.t < 0.3) { rig.pose.blend(snap, 1 - ss(0, 0.3, st.t)); rig.fk(); } if (t >= 1) { st.lift = 0; st.picked = false; car.rider = true; const prev = car.onThrow; hooks.set(car, prev); car.onThrow = (v) => { prev?.(v); thrown(car, v); }; setMode('seat'); } }
    else if (c.mode === 'exit') { if (car.rider && st.t > 0.15) car.rider = false; const t = st.t / BIKE_OUT; bikePose(car, 1 - ss(0, 1, t), dt); if (t >= 1) { unhook(car); toSide(car, doorX(car)); } }
  }
  function toSide(car, x) { const z = x ? car.seat.z : 0, y = car.position.y + 0.9, spot = [V(x || doorX(car), 0, z), V(-doorX(car), 0, z), V(0, 0, -1.6), V(0, 0, 1.6)].map((q) => fromCar(q, car)), p = spot.find((q) => !city?.crosses?.([car.position.x, car.position.z], [q.x, q.z], y) && !city?.collide?.(q.x, q.z, 0.25, y)) || spot[0]; snap.copy(rig.pose); if (x) snap.hips.sub(V(x, 0, z)); object.position.set(p.x, groundAt(p.x, p.z, p.y), p.z); c.heading = st.dir = car.heading; object.rotation.set(0, c.heading, 0); c.car = null; for (const q of ['L', 'R']) Object.assign(st.plant[q], plant()); st.idle = IDLE; setMode('move'); stands(0.12); }
  function ride(car) { const o = car.object; object.position.copy(car.position); if (o) object.quaternion.copy(o.quaternion); else object.rotation.set(0, car.heading, 0); lean.quaternion.identity(); st.leanX = st.leanZ = 0; }

  // out of the car: the same pose, now seen from the new place, is the first of the walk
  function stands(half) { for (const s of ['L', 'R']) Object.assign(st.plant[s], plant()); st.dir = c.heading; st.legYaw = 0; rig.pose.copy(snap); rig.fk(); rig.apply(); walker.from(snap, half); }
  // Somebody who is inside a building all the same is let out: looked for now and then, and only for the player
  let looked = 0; function letOut(dt) { if ((looked += dt) < 1.5) return; looked = 0; const p = object.position; if (c.mode !== 'move' || !c.alive || !c.grounded || Math.abs(p.y) > 2 || c.layers.held || !city?.inside?.(p.x, p.z)) return; const w = city.wayOut(p.x, p.z); if (!w) return; p.set(w[0], groundAt(w[0], w[1], 0.5), w[1]); for (const q of ['L', 'R']) Object.assign(st.plant[q], plant()); c.onLetOut?.(); }

  // for whoever moves the body in other ways (c.free, see craft/swim.js)
  const kit = { get rig() { return rig; }, get mot() { return mot; }, get snap() { return snap; }, get idle() { return IDLE; }, st, lean, setMode, stands, pose: () => new Pose(T, rig.N) };
  // ---------- one frame
  c.step = (dt, input = {}) => {
    if (!ready || dt <= 0) return; if (next && c.mode === 'move' && c.alive) { const n = next; next = null; n.go(); n.done(true); } dt = Math.min(dt, 0.1); st.t += dt; const cars = c.cars.map((k) => view(k, dt)); vitals(dt, input);
    if (c.free?.(dt, input, kit)) ; // in the water, in the air or in the seat of a craft: craft/swim.js
    else if (c.mode === 'move' || c.mode === 'toCar') walk(dt, input, cars);
    else if (c.mode === 'ragdoll') tumble(dt, cars, input);
    else if (c.mode === 'getup') rise(dt, cars);
    else if (c.mode === 'sit') table(dt, input);
    else inCar(dt, input);
    if (!clone) letOut(dt); rig.apply(); skin.step(dt, c.alive && c.health > 60 ? 0.0006 : 0);
  };
  function vitals(dt, input) {
    const inj = c.injury, moving = c.mode === 'move', s = c.speed; let use = 0; if (moving && s > 3.6) use = lerp(3.2, 5.2, ss(3.6, 6, s)); else if (moving && s > 2) use = 0.75; else if (moving && s > 0.3 && c.stamina > 25) use = -1.6; else use = -(c.stamina < 30 ? 4 : 5.5); if (use > 0) use *= 1 + inj.torso * 1.2 + weightSeverity() * 0.6; else use *= 1 - inj.torso * 0.5; if (!c.alive) use = 0;
    const legs = c.mode === 'seat' && c.car?.pedal; if (legs) use = c.car.tiring > 0.05 ? 6 * c.car.tiring : -2.5; // a bicycle tires whoever sprints on it, the player too
    if (!c.tires && !legs) { use = 0; c.stamina = 100; }
    c.stamina = clamp(c.stamina - use * dt, 0, 100); if (c.stamina <= 0.5) c.exhausted = true; else if (c.stamina > 32) c.exhausted = false;
    const want = clamp(1 - c.stamina / 88) * 0.95 + (moving && s > 3 ? (c.tires ? 0.12 : 0.05) : 0); st.effort += (Math.min(1, want) - st.effort) * Math.min(1, dt * 0.9); const was = st.breath; st.breath = (st.breath + dt * lerp(0.24, 0.78, st.effort) * (c.alive ? 1 : 0)) % 1; if (c.alive) sound?.breathe(st.breath, st.effort, 1 - c.health / 100); else sound?.silence();
    skin.uniforms.uSweat.value = st.effort; if (c.alive) { st.regen += dt; if (st.regen > 0) { if (c.health < 60) c.health = Math.min(60, c.health + dt * 0.7); for (const k in inj) inj[k] = Math.max(inj[k] > 0.6 ? 0.45 : 0, inj[k] - dt * 0.006); } if (c.health < 30) { st.heart -= dt; if (st.heart < 0) { st.heart = lerp(0.55, 0.95, c.health / 30); sound?.heart(); } } }
    // springs: recoil, sway in the car
    for (const a of ['x', 'y', 'z']) { st.flinchV[a] += (-st.flinch[a] * 90 - st.flinchV[a] * 11) * dt; st.flinch[a] = clamp(st.flinch[a] + st.flinchV[a] * dt, -0.9, 0.9); }
    for (const k of c.cars) if (k.burning && !c.car && c.alive && c.mode !== 'ragdoll') { const l = toCar(object.position, k), z = k.size || CAR, d = Math.hypot(Math.max(0, Math.abs(l.x) - z.width / 2), Math.max(0, Math.abs(l.z) - z.length / 2)); if (d < 1.6) { c.hurt(dt * 14 * (1 - d / 2), 'torso', Z, false); skin.uniforms.uSoot.value = clamp(skin.uniforms.uSoot.value + dt * 0.12, 0, 0.75); } }
    if (c.car && (c.mode === 'seat' || c.mode === 'ride') && c.car.burning && c.alive) { c.hurt(dt * 7, 'torso', Z, false); skin.uniforms.uSoot.value = clamp(skin.uniforms.uSoot.value + dt * 0.08, 0, 0.8); }
  }
  c.maxSpeed = () => { const leg = weightSeverity(); const top = c.paces.sprint; let m = lerp(top, 3.45, ss(0.15, 0.45, leg)); m = lerp(m, 0.75, ss(0.38, 0.62, leg)); m *= lerp(0.72, 1, ss(0, 45, c.stamina)); if (c.exhausted) m = Math.min(m, 1.25); if (c.health < 25) m = Math.min(m, 1.1); return Math.min(m, lerp(top, 2.2, ss(0.4, 0.9, c.injury.torso))); };
  function walk(dt, input, cars) {
    let ix = input.x || 0, iz = input.z || 0, gait = input.gait || 'run', face = null;
    if (c.mode === 'toCar') { // walk round to the driver's door
      const car = c.car, sd = sideOf(car), p = toCar(object.position, car), hw = (car.size || CAR).width / 2, hl = (car.size || CAR).length / 2, T0 = V(doorX(car), 0, doorZ(car)); p.x *= sd; let g = T0; if (p.x < hw + 0.12) { const e = (p.z > 0 ? 1 : -1) * (hl + 0.5); g = Math.abs(p.z) < hl + 0.25 ? V(Math.min(p.x, -hw - 0.5), 0, e) : V(hw + 0.55, 0, e); }
      const d = g.clone().sub(p); d.y = 0; const far = d.length(); const push = Math.hypot(input.x || 0, input.z || 0) > 0.5; if (st.t < 0.05) st.held = push; else if (!push) st.held = false; /* keys still held from before do not call it off */ if (push ? !st.held && st.t > 0.3 : st.t > 9) { c.car = null; setMode('move'); } else if (g === T0 && far < 0.42) return beginEnter(car); /* the last step already goes over into opening the door */ else { d.x *= sd; d.normalize().applyAxisAngle(Y, car.heading); const m = g === T0 ? clamp(far * 0.6, 0.35, 1) : 1; ix = d.x * m; iz = d.z * m; gait = 'run'; }
      if ((views.get(car)?.vel.length() ?? 0) > 2) { c.car = null; setMode('move'); }
    }
    const mag = Math.min(1, Math.hypot(ix, iz)), top = Math.min(c.maxSpeed(), c.paces[gait]); let want = mag * top; if (!c.alive) want = 0;
    const aim = c.mode === 'move' && input.face != null && Number.isFinite(input.face) ? input.face : null, go = mag > 0.05 ? Math.atan2(ix, iz) : null, goal = face ?? aim ?? go ?? c.heading, diff = wrap(goal - c.heading), before = c.speed; st.goalTurn = diff;
    st.aims = aim !== null; if (aim !== null && go !== null) want = Math.min(want, 2.5 - 0.7 * ss(0.9, 2.6, Math.abs(wrap(go - c.heading)))); // backwards nobody runs
    // leaning on a car: whoever walks straight into it stands still, at an angle the walk goes on along its side (pushing and being pushed back every frame made the body tremble)
    if (want > 0 && go !== null && c.mode === 'move') for (const v of cars) { const q = blockedBy(v); if (!q) continue; const into = -(Math.sin(go) * q.x + Math.cos(go) * q.z); if (into > 0) { const along = Math.sqrt(Math.max(0, 1 - into * into)); want *= along < 0.35 ? 0 : along; } }
    const gx = go === null ? 0 : Math.sin(go) * want, gz = go === null ? 0 : Math.cos(go) * want, quick = (c.paces.run / 3.05) ** 0.7, motor = { vx: Math.sin(st.dir) * c.speed, vz: Math.cos(st.dir) * c.speed, ax: st.ax, az: st.az, yaw: c.heading, spin: st.turnV };
    if (c.grounded) drive(motor, gx, gz, goal, quick, aim !== null, dt); st.ax = motor.ax; st.az = motor.az; c.heading = motor.yaw; st.turnV = motor.spin; c.speed = Math.hypot(motor.vx, motor.vz); if (c.speed > 0.05) st.dir = Math.atan2(motor.vx, motor.vz); else if (aim === null) st.dir = c.heading; st.acc += ((c.speed - before) / dt - st.acc) * Math.min(1, dt * 7);
    { const a = wrap(st.dir - c.heading), A = Math.abs(a); st.back = st.back ? A > 1.65 : A > 1.95; const b = c.speed > 0.1 ? (st.back ? wrap(a + Math.PI) : a) : 0; st.legYaw += clamp((b - st.legYaw) * Math.min(1, dt * 10), -dt * 9, dt * 9); }
    const fwd = V(Math.sin(st.dir), 0, Math.cos(st.dir)); st.push = Math.max(0, (st.push || 0) - dt); st.bump = Math.max(0, (st.bump || 0) - dt); const own = fwd.clone().multiplyScalar(c.speed); if (st.push > 0) st.vel.lerp(own, Math.min(1, dt * 7)); else if (c.grounded) st.vel.copy(own);
    const pos = object.position, was = [pos.x, pos.z]; pos.x += st.vel.x * dt; pos.z += st.vel.z * dt;
    const w = city?.collide?.(pos.x, pos.z, 0.27, pos.y + 0.9); if (w) { const into = -(st.vel.x * w.nx + st.vel.z * w.nz); pos.x = w.x; pos.z = w.z; const hard = c.paces.run + 1.25; if (into > hard && !c.steady) { /* steady: set by the shooting modes, where running into a wall costs nothing */ c.hurt((into - hard + 0.8) * 5, 'head', V(-w.nx, 0, -w.nz)); sound?.thud(into); c.knockDown(V(w.nx * 1.5, 0, w.nz * 1.5)); if (c.mode === 'ragdoll') return tumble(dt, cars, input); } if (into > 0.3) c.speed = Math.max(0, c.speed - into * dt * 8); }
    // vertical: steps, falls, jumps
    const g = groundAt(pos.x, pos.z, pos.y), lame = weightSeverity(), found = !!walker.book && lame < 0.12 && c.injury.head < 0.35;
    const leave = () => { c.vy = walker.leap ? LEAP[walker.leap.l.kind] : 3; c.grounded = false; st.jumped = true; c.stamina = Math.max(0, c.stamina - 5); sound?.whoosh(); };
    if (input.jump && c.grounded && !walker.leap && c.mode === 'move' && c.alive && c.stamina > 8 && lame < 0.5 && !c.exhausted) { if (found) walker.jump(c.speed > 1.8 ? 'run' : 'stand'); if (!walker.leap) leave(); } if (walker.crouch(dt)) leave();
    if (c.grounded) { if (g < pos.y - 0.45) { c.grounded = false; st.jumped = false; c.vy = 0; } else pos.y += (g - pos.y) * Math.min(1, dt * 18); }
    else { c.vy -= 9.81 * dt; pos.y += c.vy * dt; walker.fly(dt, (c.vy + Math.sqrt(c.vy * c.vy + 19.62 * Math.max(0, pos.y - g))) / 9.81); if (pos.y <= g && c.vy < 0) { const v = -c.vy; pos.y = g; c.grounded = true; c.vy = 0; if (!walker.leap && fly && st.lead) st.stride = Math.floor(st.stride) + (fly.jumpRun.land * (fly.jumpRun.lead === st.lead ? 1 : -1) > 0 ? 0.06 : 0.56); sound?.step(3 + v * 0.6); st.dropV += walker.leap ? clamp((v - 3) * 0.62, 0, 3) : Math.min(3.2, v * 0.62); /* a recorded landing bends the knees for a jump, more height bends them more */ walker.landed(); if (v > 5.2) { const leg = Math.random() < 0.5 ? 'legL' : 'legR'; c.hurt((v - 4.8) ** 2 * 1.9, leg, V(0, 1, 0)); sound?.thud(v); if (v > 6.8 || !c.alive) { fall(() => st.vel.clone().add(V(0, -v * 0.4, 0))); if (c.mode === 'ragdoll') return tumble(dt, cars, input); /* a child only lands */ } } } }
    if (found && !c.grounded && !walker.leap && c.alive) walker.jump('drop', true);
    st.dropV = (st.dropV - st.drop * 120 * dt) / (1 + 17 * dt + 120 * dt * dt); st.drop = clamp(st.drop + st.dropV * dt, -0.03, 0.42);
    if (c.mode === 'move' || c.mode === 'toCar') for (const v of cars) { carTouch(v); if (c.mode === 'ragdoll') return tumble(dt, cars, input); }
    if (city?.crosses?.(was, [pos.x, pos.z], pos.y + 0.9)) { pos.x = was[0]; pos.z = was[1]; c.speed *= 0.5; } // nothing puts anybody through a wall: neither a long picture nor a car that shoves
    // lean into turns and into speeding up
    const lx = clamp(st.acc / 9.81 * 0.55, -0.16, 0.2) + 0.075 * ss(2.8, 7.5, c.speed) * (1 - ss(0.3, 1.4, Math.abs(st.legYaw))), lz = -Math.tanh(c.speed * st.turnV / 9.81) * lerp(0.022, 0.066, ss(1.2, 7, c.speed)); st.leanX += (lx - st.leanX) * Math.min(1, dt * 7); st.leanZ += (lz - st.leanZ) * Math.min(1, dt * 5); object.rotation.set(0, c.heading, 0);
    let ly = clamp(diff * 0.5 + st.turnV * 0.05, -0.85, 0.85), lp = 0; if (c.lookAt && c.speed < 3.5) { const d = c.lookAt.clone().sub(pos); const a = wrap(Math.atan2(d.x, d.z) - c.heading); if (Math.abs(a) < 1.9) { ly = clamp(a, -1.1, 1.1); lp = clamp(Math.atan2(d.y - 1.6, Math.hypot(d.x, d.z)), -0.5, 0.4); } } st.look += (ly - st.look) * Math.min(1, dt * 7); st.lookP += (lp - st.lookP) * Math.min(1, dt * 5);
    if (st.dying) { drop(dt); if (c.mode === 'ragdoll') return tumble(dt, cars, input); } acting(dt);
    // who looks another way than they go, or is hurt, takes plain strides; everything else is searched among the recordings
    const moves = want > 0 || c.speed > 0.05 || Math.abs(diff) > 0.9, off = walker.off; if (!found) walker.leap = null;
    walker.pose(dt, walker.leap ? 'leap' : found && c.grounded && aim === null && (moves || walker.settling()) ? 'match' : 'plain', rig.pose, motor, gx, gz, goal, quick); if (!walker.leap) air(dt); else st.air = 0; phoneArm(rig.pose);
    // recordings lean by themselves already
    st.leans += ((walker.source === 'match' ? 0.45 : 1) - st.leans) * Math.min(1, dt * 8); lean.rotation.set(st.leanX * st.leans, off.yaw, st.leanZ * st.leans); { const s = Math.sin(c.heading), k = Math.cos(c.heading); lean.position.set(off.x * k - off.z * s, 0, off.x * s + off.z * k); } recoil(dt); finish(dt);
    for (const f of c.layers) f(dt, c);
    holdPhone();
  }
  // a recorded reaction over the upper body, quick in and slower out
  function recoil(dt) { st.hitT = (st.hitT ?? 9) + dt; const cl = mot.clips[st.hitClip]; if (!cl || st.hitT > 0.55) return; const w = 0.6 * ss(0, 0.05, st.hitT) * (1 - ss(0.2, 0.55, st.hitT)); mot.sample(st.hitClip, Math.min(st.hitT, cl.dur - 0.02), tmp3, { loop: false }); for (let k = 1; k < rig.N; k++) if (!/thigh|calf|foot|toe/.test(mot.names[k])) rig.pose.n[k].slerp(tmp3.n[k], w); }
  let phone = null;
  function holdPhone() { const on = st.actW > 0.5 && /phone|text/i.test(st.actName) && c.mode === 'move'; if (!on) { if (phone) phone.visible = false; return; }
    if (!phone) { phone = new T.Mesh(new T.BoxGeometry(0.072, 0.146, 0.009), new T.MeshStandardMaterial({ color: '#15171b', roughness: 0.25, metalness: 0.3 })); const h = mot.rest[I.handR], f = mot.rest[I.middle1R].clone().sub(h).normalize(), n = V().crossVectors(f, mot.rest[I.index1R].clone().sub(mot.rest[I.pinky1R])).normalize(); if (n.x < 0) n.negate(); const side = V().crossVectors(n, f).normalize(), up = side.clone().multiplyScalar(0.8).addScaledVector(f, 0.6).normalize(); phone.userData = { p: f.multiplyScalar(0.085).addScaledVector(n, 0.032), q: Q().setFromRotationMatrix(new T.Matrix4().makeBasis(V().crossVectors(up, n), up, n)) }; lean.add(phone); }
    phone.visible = true; const D = rig.D[I.handR]; phone.position.copy(phone.userData.p).applyQuaternion(D).add(rig.P[I.handR]); phone.quaternion.copy(D).multiply(phone.userData.q); }
  // c.act = 'phone' | 'talk' | ...: a looping clip for standing still, faded in and out
  // A gesture (a recording with tags) is played from its beginning, and only once the person stands; the others are recordings that go round
  function acting(dt) { const want = c.act && mot.clips[c.act] ? c.act : null, stands = walker.source === 'plain' && c.speed < 0.05;
    if (want && want !== st.actName && (st.actW < 0.02 || stands)) { if (st.actW >= 0.02) walker.again(0.16); /* from one gesture straight to the next */ st.actName = want; st.actT = mot.clips[want].tags ? 0 : Math.random() * mot.clips[want].dur; }
    st.actT += dt; const cl = mot.clips[st.actName]; if (cl?.tags) { if (!stands) st.actT = 0; else if (st.actT > cl.dur - 0.04) { st.actT = 0; if (st.actW > 0.02) walker.again(0.2); } }
    st.actW = clamp(st.actW + (want && want === st.actName ? dt : -dt) * 2.2); }
  /** Seconds until the gesture is over */
  c.actLeft = () => { const cl = mot?.clips[c.act]; return cl ? (st.actName === c.act ? cl.dur - st.actT % cl.dur : cl.dur) : 0; };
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
    const wait = 0.5 + (1 - c.health / 100) * 1.6; if (c.alive && !c.waits && (rag.still > wait || (rag.time > 7 && rag.energy < 1.5)) && o.y - g < 0.6) beginRise(o); }
  // getting up: the recorded one, and the moment in it, in which a body is most like this one lies. Whoever is on hands and knees already goes on from there.
  const LYING = ['neck', 'head', 'foreArmL', 'foreArmR', 'handL', 'handR', 'calfL', 'calfR', 'footL', 'footR'];
  function findRise() {
    const o = rig.P[0].clone(), at = LYING.map((b) => rig.P[I[b]].clone().sub(o).setY(rig.P[I[b]].y)), d0 = Math.atan2(at[0].x, at[0].z), y0 = o.y, q = V(); let best = null, low = 1e9;
    for (const l of [['upBack2', 'upBack'], ['upSide2', 'upSide'], ['upProne'], ['upProne3', 'upProne2']]) { const name = l.find((n) => mot.clips[n]); if (!name) continue; const long = mot.clips[name].dur * 0.45;
      for (const mirror of [false, true]) for (let t = 0; t <= long; t += 0.12) { mot.sample(name, t, tmp, { loop: false, mirror }); rig.fk(tmp); const { P } = rig, h = P[0], n = P[I.neck], a = d0 - Math.atan2(n.x - h.x, n.z - h.z), C = Math.cos(a), S = Math.sin(a); let d = 3 * (h.y - y0) ** 2 + t * 0.06;
        LYING.forEach((b, j) => { q.copy(P[I[b]]).sub(h); const p = at[j]; d += (q.x * C + q.z * S - p.x) ** 2 + (P[I[b]].y - p.y) ** 2 * 1.5 + (q.z * C - q.x * S - p.z) ** 2; }); if (d < low) { low = d; best = { name, mirror, t }; } } }
    return best;
  }
  function beginRise(o) {
    const d = rag.p.neck.x.clone().sub(o), { name, mirror, t } = findRise();
    mot.sample(name, t, tmp, { loop: false, mirror }); rig.fk(tmp); const n0 = rig.P[I.neck].clone().sub(tmp.hips), yaw = wrap(Math.atan2(d.x, d.z) - Math.atan2(n0.x, n0.z)), org = o.clone().sub(V(tmp.hips.x, 0, tmp.hips.z).applyAxisAngle(Y, yaw)); c.heading = yaw;
    const w = city?.collide?.(org.x, org.z, 0.27, o.y + 0.9); if (w) { org.x = w.x; org.z = w.z; } if (city?.crosses?.([o.x, o.z], [org.x, org.z], o.y + 0.9)) { const w = city.collide(o.x, o.z, 0.27, o.y + 0.9) || o; org.x = w.x; org.z = w.z; } org.y = groundAt(org.x, org.z, o.y); object.position.copy(org); object.rotation.set(0, c.heading, 0); rag.toPose(snap, org, c.heading); rig.pose.copy(snap); rig.fk(); rag.active = false; setMode('getup');
    st.up = { name, mirror, t, fresh: true, dur: mot.clips[name].dur, rate: 1.2 / (1 + (1 - c.health / 100) * 0.6 + weightSeverity() * 0.45) }; }
  c.upName = () => st.up?.name; c.upT = () => st.up?.t;
  function rise(dt, cars) {
    const u = st.up, was = u.t; u.t += dt * u.rate * ss(0.05, 0.6, st.t); if (u.back) { const m = u.back * (ss(0, 0.85, u.t) - ss(0, 0.85, was)); object.position.x -= Math.sin(c.heading) * m; object.position.z -= Math.cos(c.heading) * m; } mot.sample(u.name, u.t, rig.pose, { loop: false, mirror: u.mirror }); if (u.fresh) u.fresh = false, glideUp.cut(snap, snap, 0, rig.pose, rig.pose, 0, 0.2); glideUp.apply(dt, rig.pose); /* the way he lay melts away; a blend could swing an arm the other way round in between */ const hurt = 0.12 * (1 - c.health / 100) * ss(0.5, 1, u.t / u.dur); turn('spine1', rx(hurt));
    const b = Math.sin(st.breath * 6.283) * 0.03; turn('spine2', rx(-b)); rig.fk(); keepAbove();
    if (u.t >= u.dur - 0.05) { walker.from(rig.pose, 0.17); st.idle = IDLE; st.idleT = 0; st.drop = st.dropV = 0; for (const s of ['L', 'R']) Object.assign(st.plant[s], plant()); st.dir = c.heading; st.legYaw = 0; setMode('move'); return; }
    for (const v of cars) if (v.vel.lengthSq() > 4) { carTouch(v); if (c.mode === 'ragdoll') return; } }
  // while the body moves between poses it rests on the ground: neither in it nor above it
  let solid = null;
  function keepAbove() { solid ||= mot.names.map((n, k) => [k, /toe/.test(n) ? 0.07 : /spine|hips/.test(n) ? -0.05 : 0]).filter(([k]) => !/thumb|index|middle|ring|pinky/.test(mot.names[k])); let lo = 9; for (const [k, a] of solid) lo = Math.min(lo, rig.P[k].y + a); const e = lo < 0.045 ? 0.045 - lo : lo > 0.1 ? 0.1 - lo : 0; if (e) { rig.pose.hips.y += e; rig.fk(); }
    for (const s of ['L', 'R']) { const f = rig.P[I['foot' + s]]; if (f.y < 0.07) { const u = rig.P[I['calf' + s]].clone().sub(rig.P[I['thigh' + s]].clone().add(f).multiplyScalar(0.5)); foot(s, f.clone().setY(0.07), 1, u.length() > 0.015 ? u.multiplyScalar(8) : null); /* the knee stays on the side where it is */ } const h = rig.P[I['hand' + s]]; if (h.y < 0.05) { const e = rig.P[I['foreArm' + s]].clone().sub(rig.P[I['upperArm' + s]].clone().add(h).multiplyScalar(0.5)); hand(s, h.clone().setY(0.05), 1, e.length() > 0.015 ? e.multiplyScalar(8) : null); } } }

  function beginEnter(car) { const f = c.heading + walker.off.yaw, rel = toCar(object.position.clone().add(V(walker.off.x, 0, walker.off.z)), car), yaw = wrap(f - car.heading); st.go = c.speed > 0.05 ? st.vel.clone().applyAxisAngle(Y, -car.heading) : V(); snap.copy(rig.pose); snap.hips.applyAxisAngle(Y, yaw).add(rel); snap.n[0].premultiply(ry(yaw)); c.speed = 0; st.vel.set(0, 0, 0); st.lift = 0; st.picked = false; st.down = 1; st.join = 0; st.yank = false; { const v = st.via; setMode('enter'); st.via = v; } st.over = st.via ? OVER : 0; st.cut = true; const d = sitter(car); st.pull = !c.riding && !car.bike && st.job && (d === 'soon' || inSeat(car, d)) ? { t: 0, open: 0, held: true } : null; inCar(1e-4); }
  // At the door of a car with somebody in it: open it, both hands on their arm and collar, lean back and throw them past oneself.
  const PULL = { grab: 0.5, out: 0.45, clear: 0.62 };
  function pull(car, dt, input) {
    const q = st.pull, d = q.man || inSeat(car, sitter(car)), push = Math.hypot(input.x || 0, input.z || 0) > 0.5; q.t += dt; st.join += dt; if (!push) q.held = false;
    if (!q.man && push && !q.held) { doorTo(car, 0); st.pull = null; return toSide(car, doorX(car)); } // thought better of it
    if (!q.man && !d && (sitter(car) !== 'soon' || q.t > 1.6)) { st.pull = null; snap.copy(rig.pose); st.go = V(); st.cut = true; st.t = 0.2 * IN; st.join = 0; return; } // nobody there after all
    q.hold = clamp((q.hold || 0) + (d?.rig ? dt / 0.25 : 0)); /* a driver who turns up late is taken hold of first */ if (!q.man && q.t > PULL.grab && q.hold === 1 && d?.pulled()) { q.man = d; q.at = q.t; take(d); }
    const e = q.man ? q.t - q.at : 0, x0 = doorX(car), z0 = doorZ(car), p = rig.pose, stand = ss(0, 0.22, q.t), g = ss(0.26, PULL.grab, q.t) * (1 - ss(PULL.out - 0.03, PULL.out + 0.12, e)), back = ss(0.02, PULL.out, e), rest = 1 - ss(PULL.out, PULL.clear, e);
    doorTo(car, open((q.t - 0.03) / 0.23)); mot.sample('idle', st.idleT, p); const yaw = -lerp(0.7, 1.15, g) + back * rest * 0.75, H = V(x0 + 0.04 + 0.2 * back * rest - 0.14 * g * (1 - back), p.hips.y - 0.1 * g - 0.05 * back * rest, z0 - 0.36); p.hips.copy(H); p.n[0].premultiply(ry(yaw));
    const lean2 = 0.5 * g * (1 - back) - 0.22 * back * rest; for (const [b, k] of [['spine', 0.45], ['spine1', 0.35], ['spine2', 0.2]]) turn(b, rx(lean2 * k * 1.6).multiply(ry(0.35 * back * rest * k))); turn('neck', rx(0.12 * g)); rig.fk();
    // wide, bent legs that take the weight; the feet stay where they were put
    const F = (x, z) => V(x, 0, z).applyAxisAngle(Y, -1.0).add(V(x0 + 0.06, 0.1 * mot.scale, z0 - 0.36)); foot('L', F(0.13, 0.2 - 0.02 * back)); foot('R', F(-0.15, -0.2)); rig.setD(I.footL, ry(-0.8)); rig.setD(I.footR, ry(-1.35)); rig.fk();
    const m = q.man || d; if (m?.rig && m.car === car) q.grip = ['upperArmL', 'foreArmL', 'spine2'].map((b) => m.rig.P[m.rig.idx[b]].clone()); /* once he flies he is no longer in the car's space */ const hold = g * ss(0, 1, q.hold); if (hold > 0 && q.grip) { const [a, b, n] = q.grip; hand('R', a.clone().lerp(n, 0.35).add(V(0.05, 0.07, 0.06)), hold, V(0.4, -0.7, -0.5)); hand('L', a.clone().lerp(b, 0.6).add(V(0.05, 0.02, 0.02)), hold, V(0.5, -0.7, 0.3)); for (const s of ['L', 'R']) for (const f of ['index', 'middle', 'ring', 'pinky']) for (let i = 1; i < 4; i++) rig.pose.n[I[f + i + s]].premultiply(rz((s === 'L' ? -1 : 1) * 0.6 * hold)); rig.fk(); }
    if (stand < 1 || q.t < 0.45) { const to = [V().copy(rig.P[I.footL]), V().copy(rig.P[I.footR])]; if (!q.feet) { q.feet = 1; rig.fk(snap); st.feet = [V().copy(rig.P[I.footL]), V().copy(rig.P[I.footR])]; } p.blend(snap, 1 - stand); rig.fk(); stepTo(to, q.t); }
    if (!q.man && q.t < 0.4) { const w = ss(0, 0.1, q.t) * (1 - ss(0.26, 0.36, q.t)); if (w > 0) { hand('R', V(lerp((car.size || CAR).width / 2 + 0.03, x0 - 0.15, ss(0.05, 0.26, q.t)), 0.88, z0 - 0.13), w, V(-0.2, -0.8, -0.6)); rig.fk(); } }
    if (q.man && (e > PULL.clear || q.man.mode === 'ragdoll' && e > PULL.out + 0.16)) { st.pull = null; snap.copy(p); st.join = 0; st.t = 0.24 * IN; st.go = V(); st.cut = true; }
  }
  function yanked(car) {
    const u = st.t / PULL.out, k = ss(0, 0.9, u), fly = ss(0, 0.4, u); carPose(car, 1 - 0.66 * k, { w: 0, r: 0 }, 0); turn('spine', rz(-0.35 * fly)); turn('spine1', rz(-0.25 * fly).multiply(rx(-0.15 * fly))); turn('head', rz(0.3 * fly)); rig.fk();
    const h = rig.P[I.spine2]; hand('L', h.clone().add(V(0.5, 0.12 + 0.1 * Math.sin(u * 9), 0.12)), fly); hand('R', h.clone().add(V(-0.22 + 0.4 * k, 0.3 + 0.08 * Math.sin(u * 11 + 1), 0.34)), fly); rig.fk();
    if (u >= 1) { st.yank = false; const v = V(2.5, 0.25, -0.55).applyAxisAngle(Y, car.heading), up = object.position.y; unhook(car); c.car = null; st.off = car; st.vel.copy(v); fall((j, p) => v.clone().multiplyScalar(lerp(0.5, 1.12, clamp((p.y - up) / 1.2)))); c.onThrown?.(v); c.hurt(4, 'armL', V(0, -1, 0), false); }
  }
  function inCar(dt, input = {}) {
    const car = c.car, v = views.get(car) || view(car, dt); ride(car);
    const a = v.vel.clone().sub(st.cv || v.vel).divideScalar(Math.max(dt, 1e-3)).applyAxisAngle(Y, -car.heading); st.cv = v.vel.clone(); if (a.length() > 60) a.setLength(60); const slump = c.alive ? 0 : 0.75; st.sway.x += (clamp(-a.z * 0.012, -0.2, 0.35) + slump - st.sway.x) * Math.min(1, dt * 6); st.sway.z += ((car.bike ? 0 : clamp(a.x * 0.022, -0.3, 0.3)) - st.sway.z) * Math.min(1, dt * 6); st.look += ((car.steer ?? 0) * 0.45 * (c.alive ? 1 : 0) - st.look) * Math.min(1, dt * 4); st.idleT += dt; if (car.bike) return onBike(dt); if (c.riding) { c.heading = car.heading; if (c.mode === 'ride') return carPose(car, 1, { w: 0, r: 0 }, 0); }
    if (c.mode === 'exit' && st.yank) return yanked(car); if (c.mode === 'enter' && st.pull) { pull(car, dt, input); if (st.pull || c.mode !== 'enter') return; } st.join += dt; if (c.mode === 'enter' && st.t > 0.2) take(null);
    const still = placeOf(car) && !car.setSeatDoor; // a door that cannot open: no waiting for it
    if (c.mode === 'enter') { const t = (still ? 0.2 : 0) + st.t / IN, u = clamp((t - 0.26) / 0.56); doorTo(car, t < 0.86 ? open((t - 0.1) / 0.18) : shut((t - 0.86) / 0.12)); carPose(car, u, { w: ss(0.02, 0.1, t) * (1 - ss(0.3, 0.42, t)), r: 1 - ss(0.1, 0.28, t) }, ss(0.78, 0.87, t));
      if (st.cut) { st.cut = false; const g = V().copy(snap.hips); tmp2.copy(snap); tmp2.hips.copy(g).addScaledVector(st.go, -1 / 60); walker.glide.cut(snap, tmp2, 1 / 60, rig.pose, rig.pose, 0, 0.09); rig.fk(snap); st.feet = [V().copy(rig.P[I.footL]), V().copy(rig.P[I.footR])]; rig.fk(); } if (walker.glide.on || st.join < 0.4) stepUp(dt); // reached from the walk without a jump
      if (t >= (still ? 0.84 : 1)) { doorTo(car, 0); if (st.over > 0 && st.via) { st.over = Math.max(0, st.over - dt); slide(car, 1 - st.over / OVER, true); if (st.over > 0) return; st.via = null; } hookCrash(car); const hand = !st.over && !still; setMode(c.riding ? 'ride' : 'seat'); st.hand = hand; } }
    else if (c.mode === 'seat') { const k = st.hand ? 1 - ss(0, 0.3, st.t) : 0; if (k <= 0) st.hand = false; carPose(car, 1, { w: 0, r: 0 }, k); } // the hand comes from the door to the wheel
    else if (c.mode === 'exit') { if (st.over > 0 && st.via) { st.over -= dt; st.t = 0; return slide(car, 1 - Math.max(0, st.over) / OVER, false); }
      const t = st.t / OUT, u = 1 - clamp((t - 0.16) / 0.6); doorTo(car, t < 0.82 ? open((t - 0.05) / 0.15) : shut((t - 0.82) / 0.15)); carPose(car, u, { w: ss(0.76, 0.84, t) * (1 - ss(0.96, 1, t)), r: 1 - ss(0.84, 0.97, t) }, ss(0, 0.06, t) * (1 - ss(0.2, 0.32, t)));
      if (t >= (still ? 0.8 : 1) || (t > 0.8 && Math.hypot(input.x || 0, input.z || 0) > 0.3)) { doorTo(car, 0); const x = doorX(car) * sideOf(car), z = doorZ(car), p = outside(car, fromCar(V(x, 0, z), car)); snap.copy(rig.pose); snap.hips.sub(V(x, 0, z)); object.position.set(p.x, groundAt(p.x, p.z, p.y), p.z); c.heading = car.heading; object.rotation.set(0, c.heading, 0); c.car = null; unhook(car); st.idle = IDLE; setMode('move'); stands(0.09); } }
  }
  // the last two steps to the door: each foot is lifted and put down where it is needed, the right one first, for it is the first to go in
  function stepUp(dt) {
    const to = [V().copy(rig.P[I.footL]), V().copy(rig.P[I.footR])]; walker.glide.apply(dt, rig.pose); rig.fk(); if (st.feet) stepTo(to, st.join); }
  function stepTo(to, t) {
    ['L', 'R'].forEach((s, i) => { const a = st.feet[i], b = to[i], l = Math.hypot(b.x - a.x, b.z - a.z), k = clamp((t - (i === (sideOf(c.car) < 0 ? 0 : 1) ? 0 : 0.14)) / 0.2), e = ss(0, 1, k); foot(s, V(lerp(a.x, b.x, e), lerp(a.y, b.y, k) + Math.sin(Math.PI * k) * Math.min(0.09, l * 0.3), lerp(a.z, b.z, e))); }); rig.fk();
  }
  // from one seat to another; w 0 to 1, home: towards the own seat
  function slide(car, w, home) { const v = st.via; carPose(car, 1, { w: 0, r: 0 }, 0); tmp2.copy(rig.pose); st.via = null; carPose(car, 1, { w: 0, r: 0 }, 0); st.via = v; const e = ss(0, 1, w), k = Math.sin(Math.PI * clamp(w)); rig.pose.blend(tmp2, home ? 1 - e : e); rig.pose.hips.y += 0.09 * k; /* over the lever between the seats */ for (const b of ['spine', 'spine1']) turn(b, rx(0.16 * k)); rig.fk(); }
  // the car's own crash event hurts whoever sits in it
  const hooks = new Map(); function hookCrash(car) { const prev = car.onCrash; hooks.set(car, prev); car.onCrash = (dv, dir) => { prev?.(dv, dir); c.crash(dv, dir); }; } function unhook(car) { if (hooks.has(car)) { if (car.bike) car.onThrow = hooks.get(car); else car.onCrash = hooks.get(car); hooks.delete(car); } }
  c.crash = (dv, dir) => { if (c.mode !== 'seat' && c.mode !== 'ride') return; st.flinchV.x += clamp(dv * 1.1, 0, 9); const d = Math.max(0, dv - 5) ** 2 * 0.08 / Math.sqrt(c.car?.tough || 1); /* a stronger cabin protects the people in it too */ if (d > 0) { /* belted: 6 at 50 km/h, deadly near 140 */ c.hurt(d * 0.45, 'torso', V(0, 0, -1)); if (c.alive) c.hurt(d * 0.4, 'head', V(0, 0, -1).applyAxisAngle(Y, c.heading)); if (c.alive) c.hurt(d * 0.15, Math.random() < 0.5 ? 'legL' : 'legR', V(0, 0, -1)); } };
  /** The floor under the person moved (a train): what the body keeps in the frame of the world comes along. From a to b, turned by `turn`. Position and heading are set by the caller. */
  c.carried = (a, b, turn = 0) => {
    const C = Math.cos(turn), S = Math.sin(turn), dy = b.y - a.y, at = (x, z) => [b.x + (x - a.x) * C + (z - a.z) * S, b.z - (x - a.x) * S + (z - a.z) * C];
    for (const p of [st.plant.L, st.plant.R]) if (p.on) { [p.x, p.z] = at(p.x, p.z); p.yaw += turn; }
    for (const p of [st.plant.L, st.plant.R]) if (p.step >= 0) { const x = p.fx, o = p.ox; p.fx = x * C + p.fz * S; p.fz = p.fz * C - x * S; p.ox = o * C + p.oz * S; p.oz = p.oz * C - o * S; }
    st.dir = wrap(st.dir + turn); st.vel.applyAxisAngle(Y, turn);
    if (c.mode === 'ragdoll' && rag.p) for (const j of Object.values(rag.p)) { if (j.seen) j.seen = at(j.seen[0], j.seen[1]); for (const v of [j.x, j.o]) if (v) { [v.x, v.z] = at(v.x, v.z); v.y += dy; } }
  };
  c.dispose = () => { gone = true; left?.clear(); scene.remove(object); if (clone) { rig?.meshes.concat(lod.flatMap((l) => l.m), worn).forEach((m) => { m.skeleton.dispose(); m.material.dispose(); }); return; } object.traverse((o) => { o.geometry?.dispose(); [].concat(o.material || []).forEach((m) => { m.map?.dispose(); m.normalMap?.dispose(); m.roughnessMap?.dispose(); m.dispose(); }); }); };
  return c;
}
