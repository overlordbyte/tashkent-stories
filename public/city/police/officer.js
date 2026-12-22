// A PPX officer on foot: a street person in uniform (uniform.js) with a tablet. He walks up, stands before you and writes the fine on it.
//   const o = await createOfficer({ THREE, GLTFLoader, clone, scene, city, base });   base: the character folder
//   o.seated(car); o.follow(dt, goal, gait, stop, face); o.write = 0..1 shows how far the form is filled, null = not writing
import { dressOfficer, makeTablet } from './uniform.js';
const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), ease = (t) => t * t * (3 - 2 * t);

export async function createOfficer({ THREE: T, GLTFLoader, clone, scene, city, base }) {
  const { createCharacter } = await import(/* webpackIgnore: true */ /* turbopackIgnore: true */ new URL(base + 'character.js', document.baseURI).href);
  const c = createCharacter({ THREE: T, GLTFLoader, clone, scene, city, base, height: 1.8, lods: [{ url: 'people/m4.lod1.glb', distance: 0 }, { url: 'people/m4.lod2.glb', distance: 22 }] }); c.object.visible = false; c.police = true; await c.ready;
  const uniform = await dressOfficer(T, c), tablet = makeTablet(T); c.object.children[0].add(tablet); tablet.visible = false; c.write = null; let calls = 0; c.dress = () => { if (calls++ % 30 === 0) uniform.again(); };

  // ---------- holding the tablet: under the arm at his side while walking, before the chest while writing
  const V = (x, y, z) => new T.Vector3(x, y, z), E = new T.Euler(), qa = new T.Quaternion(), qb = new T.Quaternion(), rx = (a) => new T.Quaternion().setFromAxisAngle(V(1, 0, 0), a), rz = (a) => new T.Quaternion().setFromAxisAngle(V(0, 0, 1), a); let up = 0, clock = 0, seen = 0;
  const FACE = new T.Quaternion().setFromEuler(E.set(-0.95, Math.PI, 0, 'YXZ')); // the screen looks up at his eyes
  const curl = (rig, s, amount, but = '') => { const k = s === 'L' ? 1 : -1; for (const f of ['index', 'middle', 'ring', 'pinky']) if (f !== but) for (let i = 1; i < 4; i++) rig.pose.n[rig.idx[f + i + s]].premultiply(rz(-k * amount)); };
  c.layers.push((dt) => {
    const rig = c.rig, I = rig.idx, P = rig.P, D = rig.D, pose = rig.pose; clock += dt; up += clamp((c.write !== null && c.speed < 0.6 ? 1 : 0) - up, -dt * 2.2, dt * 1.7); const w = ease(up); seen = clock; tablet.visible = true;
    if (w > 0.001) { pose.n[I.neck].premultiply(rx(0.2 * w)); pose.n[I.head].premultiply(rx((0.24 - 0.3 * glance()) * w)); rig.fk(); }
    const chest = P[I.spine2], bob = Math.sin(clock * 1.7) * 0.004, at = V(0.035, chest.y - 0.13 + bob, chest.z + 0.335);
    if (w > 0.001) { // left hand under the lower left corner with the thumb on the edge, right finger on the glass
      const n = V(0, 0, 1).applyQuaternion(FACE), wrist = V(-0.118, -0.1, -0.052).applyQuaternion(FACE).add(at);
      rig.reach(I.upperArmL, I.foreArmL, I.handL, wrist, V(0.45, -0.85, -0.3), w); rig.setD(I.handL, qa.copy(D[I.handL]).slerp(turnHand('L', V(0.42, 0.9, 0).applyQuaternion(FACE), n), w)); rig.fk();
      const row = (clock * 0.55) % 1, tap = Math.max(0, Math.sin(clock * 9.5)) * 0.014, tip = V(0.06 - 0.09 * ((clock * 1.35) % 1), 0.03 - row * 0.065, 0.01 + tap).applyQuaternion(FACE).add(at), hand = tip.clone().add(V(-0.085, 0.045, -0.125));
      rig.reach(I.upperArmR, I.foreArmR, I.handR, hand, V(-0.6, -0.8, -0.25), w); rig.setD(I.handR, qa.copy(D[I.handR]).slerp(turnHand('R', tip.sub(P[I.handR]), n.negate().add(V(0.75, 0, 0))), w)); rig.fk(); curl(rig, 'R', 0.62 * w, 'index'); }
    curl(rig, 'L', 0.42 - 0.3 * w); rig.fk();
    // in the hanging hand the tablet lies along the leg, screen outwards
    qb.copy(D[I.handL]).multiply(HANG); const side = V(0.012, -0.1, 0.0).applyQuaternion(D[I.handL]).add(P[I.middle1L] || P[I.handL]); tablet.position.copy(side).lerp(at, w); tablet.quaternion.copy(qb).slerp(FACE, w); tablet.show(c.write ?? 0, c.sum);
  });
  // the turn that points the fingers along f with the palm towards p
  const frame = (f, p) => { const x = f.clone().normalize(), y = p.clone().addScaledVector(x, -p.dot(x)).normalize(); return new T.Quaternion().setFromRotationMatrix(new T.Matrix4().makeBasis(x, y, x.clone().cross(y))); }, flat = {};
  const turnHand = (s, f, p) => { if (!flat[s]) { const r = c.rig.restT, I = c.rig.idx, along = r[I['middle1' + s]].clone().sub(r[I['hand' + s]]), across = r[I['index1' + s]].clone().sub(r[I['pinky1' + s]]); flat[s] = frame(along, along.clone().cross(across).multiplyScalar(s === 'L' ? 1 : -1)).invert(); } return frame(f, p).multiply(flat[s]); }, glance = () => (clock % 4.2 > 3.2 ? Math.sin((clock % 4.2 - 3.2) * Math.PI) : 0);
  const HANG = new T.Quaternion().setFromEuler(E.set(0, Math.PI / 2, 0));
  const step = c.step; c.step = (dt, input) => { const was = clock; step(dt, input); if (clock === was) tablet.visible = false; }; // no pose layer ran: in a car, falling, lying

  // ---------- moving
  // cars stand between him and the goal: the first corner of the shortest way round all of them, or null when the way is free
  const cuts = (ax, az, bx, bz, w, l) => { let t0 = 0, t1 = 1; for (const [a, d, h] of [[ax, bx - ax, w], [az, bz - az, l]]) { if (Math.abs(d) < 1e-6) { if (Math.abs(a) >= h) return false; continue; } const p = (-h - a) / d, q = (h - a) / d; t0 = Math.max(t0, Math.min(p, q)); t1 = Math.min(t1, Math.max(p, q)); } return t1 - t0 > 1e-3; };
  function round(goal) {
    const me = c.position, boxes = []; for (const k of c.cars || []) { if (Math.hypot(k.position.x - me.x, k.position.z - me.z) > 14 || Math.abs(k.speed || 0) > 3) continue;
      const s = Math.sin(k.heading), o = Math.cos(k.heading), W = (k.size?.width || 1.7) / 2, L = (k.size?.length || 4.4) / 2, b = { local: (p) => { const x = p.x - k.position.x, z = p.z - k.position.z; return [x * o - z * s, x * s + z * o]; } }, free = (p) => { const [x, z] = b.local(p); return Math.max(Math.abs(x) - W, Math.abs(z) - L); };
      const m = Math.max(0, Math.min(0.29, free(me) - 0.02, free(goal) - 0.02)); b.w = W + m; b.l = L + m; b.free = free; b.corners = [[1, 1], [1, -1], [-1, -1], [-1, 1]].map(([i, j]) => { const x = i * (W + 0.36), z = j * (L + 0.36); return { x: k.position.x + x * o + z * s, z: k.position.z - x * s + z * o }; }); boxes.push(b); }
    const open = (p, q) => !boxes.some((b) => cuts(...b.local(p), ...b.local(q), b.w, b.l)); if (open(me, goal)) return null;
    // shortest path from the goal back to him over the corners that nothing covers
    const nodes = boxes.flatMap((b) => b.corners).filter((p) => !boxes.some((b) => b.free(p) < 0.29) && !city?.collide?.(p.x, p.z, 0.27, me.y + 0.9)).map((p) => ({ ...p, d: open(p, goal) ? gap(p, goal) : Infinity })), left = new Set(nodes); let best = null, cost = Infinity;
    while (left.size) { let n = null; for (const q of left) if (!n || q.d < n.d) n = q; if (n.d >= cost) break; left.delete(n); const a = gap(n, me); if (a > 0.2 && n.d + a < cost && open(me, n)) { cost = n.d + a; best = n; } for (const q of left) { const v = n.d + gap(n, q); if (v < q.d && open(n, q)) q.d = v; } }
    return best; }
  const gap = (a, b) => Math.hypot(a.x - b.x, a.z - b.z);
  let way = null, wayT = 0;
  let stuck = 0, side = 1, dodge = 0;
  c.seated = (car) => { c.revive(car.position.x, car.position.z, car.heading); c.car = car; c.mode = 'seat'; c.object.visible = true; c.write = null; up = stuck = dodge = wayT = 0; }; // as if he had driven it
  c.follow = (dt, goal, gait, stop = 0.9, face = null) => { // walk to a point, round whatever is in the way
    const dx = goal.x - c.position.x, dz = goal.z - c.position.z, d = Math.hypot(dx, dz) || 1; if (d < stop || !c.alive) { c.step(dt, { face }); return d; } if ((wayT -= dt) <= 0 || (way && gap(way, c.position) < 0.22)) { wayT = 0.2; way = round(goal); } let x = dx / d, z = dz / d; if (way) { const wx = way.x - c.position.x, wz = way.z - c.position.z, n = Math.hypot(wx, wz) || 1; x = wx / n; z = wz / n; if (gait === 'sprint') gait = 'run'; }
    if (c.mode === 'move' && c.speed < 1 && d > stop + 0.5) { if ((stuck += dt) > 0.7) { stuck = 0; dodge = 0.9; side = -side; } } else stuck = 0; if ((dodge -= dt) > 0) [x, z] = [x * 0.25 + z * side, z * 0.25 - x * side];
    c.stamina = Math.max(c.stamina, 46); const k = clamp((d - stop) * 0.9 + 0.35, 0, 1); c.step(dt, { x: x * k, z: z * k, gait }); return d; };
  const off = c.dispose; c.dispose = () => { tablet.free(); off(); }; c.tablet = tablet; return c;
}
