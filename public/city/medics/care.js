// What the crew of the ambulance does with its body: kneeling beside somebody and working on them, carrying the case, pushing the stretcher.
// And the other side of it: lying on that stretcher.
//   const care = createCare(T, c, { bag });   care.task = null | 'tend' | 'press' | 'push';   care.case = true: has the case along
//   const bed = lay(T, c);   bed.place(x, y, z, heading)   the middle of the stretcher; c.step does the rest from then on
const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v)), ss = (a, b, v) => { const t = clamp((v - a) / (b - a)); return t * t * (3 - 2 * t); }, mix = (a, b, t) => a + (b - a) * t, TAU = Math.PI * 2;
/** From the one who pushes to the middle of the stretcher, metres */
export const REACH = 1.42;

export function createCare(T, c, { bag = null } = {}) {
  const V = (x = 0, y = 0, z = 0) => new T.Vector3(x, y, z), X = V(1), Y = V(0, 1), Z = V(0, 0, 1), rx = (a) => new T.Quaternion().setFromAxisAngle(X, a), ry = (a) => new T.Quaternion().setFromAxisAngle(Y, a), rz = (a) => new T.Quaternion().setFromAxisAngle(Z, a);
  const me = { task: null, case: false, get kneels() { return down > 0.9; }, get rolls() { return push > 0.05; } }; let down = 0, push = 0, press = 0, clock = 0, seen = -1;
  const holder = new T.Group(); if (bag) { holder.add(bag); bag.visible = false; } c.object.children[0].add(holder);
  const PUT = V(0.52, 0.315, 0.16); // where the case stands beside whoever kneels
  c.layers.push((dt) => {
    clock += dt; seen = clock; const rig = c.rig, I = rig.idx, pose = rig.pose, P = rig.P, D = rig.D, z = (c.height || 1.78) / 1.78, HIPS = I.hips ?? 0, goes = (v, on, rate) => clamp(v + (on ? dt : -dt) * rate);
    down = goes(down, /tend|press/.test(me.task || '') && c.speed < 0.4, 1.25); push = goes(push, me.task === 'push', 3); press = goes(press, me.task === 'press' && down > 0.95, 2);
    const curl = (s, by) => { const k = s === 'L' ? 1 : -1; for (const f of ['index', 'middle', 'ring', 'pinky']) for (let i = 1; i < 4; i++) pose.n[I[f + i + s]].premultiply(rz(-k * by)); }, arm = (s) => [I['upperArm' + s], I['foreArm' + s], I['hand' + s]];
    if (down > 0.001) {
      const w = ss(0, 1, down), beat = clock % 12 < 9.5 ? press * (0.5 - 0.5 * Math.cos(clock * 1.8 * TAU)) : 0; // 108 presses a minute, with a pause for two breaths
      pose.hips.lerp(V(0, 0.47 * z, -0.1), w); pose.hips.z += 0.16 * Math.sin(w * Math.PI); pose.n[HIPS].slerp(rx(0.42 + 0.03 * beat), w);
      const bend = 0.2 + 0.1 * press + 0.035 * beat + 0.02 * Math.sin(clock * 0.7), look = 0.16 * Math.sin(clock * 0.53) * (1 - press);
      for (const b of ['spine', 'spine1', 'spine2']) if (b in I) pose.n[I[b]].slerp(rx(bend), w); pose.n[I.neck].slerp(rx(0.05).multiply(ry(look)), w); pose.n[I.head].slerp(rx(0.12).multiply(ry(look)), w); rig.fk();
      for (const [s, x] of [['L', 0.13], ['R', -0.13]]) { // on both knees, the toes behind
        rig.reach(I['thigh' + s], I['calf' + s], I['foot' + s], V(x, 0.1, -0.33).multiplyScalar(z), V(x * 0.6, -0.5, 1), w); rig.setD(I['foot' + s], D[I['foot' + s]].clone().slerp(rx(1.05), w)); rig.fk(); }
      const t = clock, tend = { L: V(0.16 + 0.03 * Math.sin(t * 0.8), 0.25, 0.54), R: V(-0.13 + 0.1 * Math.sin(t * 1.3), 0.26 + 0.035 * Math.sin(t * 2.1), 0.55 + 0.05 * Math.cos(t * 0.9)) }, on = { L: V(0.02, 0.305 - 0.055 * beat, 0.55), R: V(-0.02, 0.285 - 0.055 * beat, 0.53) };
      for (const s of ['L', 'R']) { rig.reach(...arm(s), tend[s].lerp(on[s], press).multiplyScalar(z), V(s === 'L' ? 0.7 : -0.7, 0.1, -0.5), w); curl(s, mix(0.22, 0.1, press) * w); } rig.fk(); }
    if (push > 0.001) { const w = ss(0, 1, push); for (const s of ['L', 'R']) { const k = s === 'L' ? 1 : -1; rig.reach(...arm(s), V(k * 0.2, 0.93, 0.4), V(k * 0.6, -0.8, -0.4), w); curl(s, 0.7 * w); } rig.fk(); } else if (me.case && down < 0.3) { rig.reach(...arm('L'), V(0.27, 0.8 + 0.015 * Math.sin(clock * 9) * Math.min(1, c.speed / 4), 0.02).multiplyScalar(z), V(0.3, 0, -1), 1 - down / 0.3); curl('L', 0.75); rig.fk(); } // the weight keeps the arm down, also at a run
    if (bag) { bag.visible = me.case; bag.position.copy(V(0, -0.045, 0).applyQuaternion(D[I.handL])).add(P[I.middle1L] || P[I.handL]).lerp(PUT.clone().multiplyScalar(z), ss(0.25, 0.75, down)); }
  });
  const step = c.step; c.step = (dt, input) => { const was = clock; step(dt, input); if (clock === was) { down = push = press = 0; if (bag) bag.visible = false; } }; // in a seat, falling, lying: no layer ran
  return Object.assign(me, { dispose() { bag?.free?.(); holder.removeFromParent(); } });
}

// ---------- on the stretcher
const HIGH = 0.79, LIFT = 1.5; // m: the back on the mattress; s until the body lies there
export function lay(T, c) {
  const rig = c.rig, step = c.step, from = { p: c.position.clone(), h: c.heading }, to = { p: c.position.clone(), h: c.heading }, snap = new rig.pose.constructor(T, rig.N).copy(rig.pose), flat = new T.Quaternion().setFromAxisAngle(new T.Vector3(1, 0, 0), -Math.PI / 2), wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a)); let t = 0;
  const z = (c.height || 1.78) / 1.78, object = c.object;
  c.step = (dt) => {
    t += dt; const k = ss(0, 1, t / LIFT), p = rig.pose; c.motion.sample('idle', 0, p, { loop: true });
    p.n[rig.idx.hips ?? 0].premultiply(flat); p.hips.applyQuaternion(flat).add(new T.Vector3(0, HIGH, 0.86 * z)); p.blend(snap, 1 - k); p.hips.y += Math.sin(k * Math.PI) * 0.12;
    object.position.lerpVectors(from.p, to.p, k); c.heading = from.h + wrap(to.h - from.h) * k; object.rotation.set(0, c.heading, 0); object.children[0].rotation.set(0, 0, 0); c.speed = 0; rig.fk(); rig.apply(); };
  return { place(x, y, z, h) { to.p.set(x, y, z); to.h = h; }, get lies() { return t > LIFT; }, off() { c.step = step; } };
}
