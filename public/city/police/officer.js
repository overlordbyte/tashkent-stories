// A PPX officer on foot: a street person in uniform (uniform.js) with a tablet. He walks up, stands before you and writes the fine on it.
//   const o = await createOfficer({ THREE, GLTFLoader, clone, scene, city, base });   base: the character folder
//   o.seated(car); o.follow(dt, goal, gait, stop, face); o.write = 0..1 shows how far the form is filled, null = not writing
import { dressOfficer, makeTablet } from './uniform.js';
import { walker } from './walker.js';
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

  walker(c, city); const { seated } = c; c.seated = (car) => { seated(car); c.write = null; up = 0; };
  const off = c.dispose; c.dispose = () => { tablet.free(); off(); }; c.tablet = tablet; return c;
}
