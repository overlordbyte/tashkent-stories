// How a body kicks, throws and keeps the goal, laid over the walking and breathing of the character module like combat/body.js: a table of moments, smooth between them.
// The same numbers as windows/crates/game/src/balls/poses.rs. Model space: metres, up is y, ahead is z, x is to the left.
const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v)), ss = (a, b, v) => { const t = clamp((v - a) / (b - a)); return t * t * (3 - 2 * t); }, mix = (a, b, u) => a + (b - a) * u;
/** A smooth way through the rows of a table, the first column is the time */
export function along(table, t) {
  const n = table.length; if (t <= table[0][0]) return table[0]; if (t >= table[n - 1][0]) return table[n - 1]; let i = 0; while (t > table[i + 1][0]) i++;
  const a = table[i], b = table[i + 1], z = table[Math.max(0, i - 1)], y = table[Math.min(n - 1, i + 2)], h = b[0] - a[0], u = (t - a[0]) / h;
  return a.map((v, k) => { const m0 = i ? ((b[k] - z[k]) / (b[0] - z[0])) * h : 0, m1 = i + 2 < n ? ((y[k] - v) / (y[0] - a[0])) * h : 0, w = u * u, q = w * u; return (2 * q - 3 * w + 1) * v + (q - 2 * w + u) * m0 + (3 * w - 2 * q) * b[k] + (q - w) * m1; });
}
/** The kick: seconds since the button was let go; hips x y z; left foot x y z; right foot x y z; right toes down; body forward, to the left; left hand x y z, right hand x y z from the neck; how much the hands do it */
export const KICK = [
  [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0.3, -0.5, 0.05, -0.3, -0.5, 0.05, 0],
  [0.16, 0, -0.03, 0.18, 0, 0.09, 0.4, 0, 0.09, -0.02, 0.4, 0.05, -0.2, 0.45, -0.22, 0.25, -0.36, -0.36, -0.2, 0.7],
  [0.27, 0.03, -0.07, 0.4, 0.02, 0, 0.62, -0.02, 0.36, -0.06, 0.95, -0.02, -0.34, 0.55, -0.1, 0.2, -0.38, -0.3, -0.3, 1],
  [0.36, 0.03, -0.05, 0.54, 0.02, 0, 0.62, 0.01, 0.05, 0.88, 0.6, 0.1, 0.1, 0.5, -0.12, -0.05, -0.36, -0.28, 0.05, 1],
  [0.5, 0.03, 0.0, 0.64, 0.02, 0, 0.62, 0.1, 0.55, 1.22, 0.25, 0.02, 0.3, 0.42, -0.25, -0.2, -0.3, -0.12, 0.32, 1],
  [0.74, 0.02, -0.02, 0.6, 0.02, 0, 0.62, 0.02, 0.16, 0.92, 0.1, 0.03, 0.1, 0.34, -0.42, 0, -0.32, -0.36, 0.14, 0.7],
  [0.96, 0, -0.02, 0.58, 0.02, 0, 0.62, 0, 0, 0.62, 0, 0.02, 0, 0.3, -0.5, 0.05, -0.3, -0.5, 0.05, 0.3],
  [1.2, 0, -0.02, 0.36, 0.01, 0.07, 0.3, 0, 0, 0.62, 0, 0.02, 0, 0.3, -0.5, 0.05, -0.3, -0.5, 0.05, 0],
  [1.42, 0, -0.02, 0.16, 0, 0, 0, 0, 0.02, 0.54, 0.1, 0, 0, 0.3, -0.5, 0.05, -0.3, -0.5, 0.05, 0],
  [1.6, 0, -0.01, 0.03, 0, 0, 0, 0, 0.07, 0.24, 0, 0, 0, 0.3, -0.5, 0.05, -0.3, -0.5, 0.05, 0],
  [1.8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0.3, -0.5, 0.05, -0.3, -0.5, 0.05, 0],
];
export const TOUCH = 0.36;
/** The throw: seconds since the button was let go; hips; heels up; body forward; between the hands: up and ahead of the neck; half the width between them */
export const THROW = [[0, -0.1, 0, 0.1, 0.16, 0.27, 0.125], [0.13, 0.03, 0.07, -0.02, 0.6, 0.2, 0.125], [0.3, 0.02, 0.06, 0, 0.62, 0.32, 0.2], [0.5, 0, 0.01, 0.02, 0.4, 0.36, 0.22], [0.8, 0, 0, 0, -0.2, 0.3, 0.2]];
export const LEAVE = 0.13;

/** Lays the poses over a person. s: { kick, throws: seconds or null; hold: ball in the hands 0..1; load: 0..1; ready, sway: the keeper; dive: { side, high, far, u, down, back } } */
export function createPoses(T, c, s) {
  const V = (x = 0, y = 0, z = 0) => new T.Vector3(x, y, z), X = V(1), Y = V(0, 1), Z = V(0, 0, 1), q = new T.Quaternion(), v = V(), w = V(), pole = V(), fl = V(), fr = V(), hips = V(), spin = new T.Quaternion(), was = new T.Quaternion();
  const rig = () => c.rig, turn = (bone, ax, a) => { const r = c.rig; r.pose.n[r.idx[bone]].premultiply(q.setFromAxisAngle(ax, a)); }, spine = (ax, a) => { for (const b of ['spine', 'spine1', 'spine2']) turn(b, ax, a / 3); };
  const limb = (names, side, to, p, k) => { const { idx: I } = c.rig; c.rig.reach(I[names[0] + side], I[names[1] + side], I[names[2] + side], to, p, k); }, LEG = ['thigh', 'calf', 'foot'], ARM = ['upperArm', 'foreArm', 'hand'];
  const foot = (side, to, k, toes = 0) => { limb(LEG, side, to, pole.set(side === 'L' ? 0.12 : -0.12, 0, 1), k); if (toes) { const r = rig(), i = r.idx['foot' + side]; r.setD(i, q.setFromAxisAngle(X, toes * k).multiply(r.D[i]).clone()); r.fk(); } };
  const hand = (side, to, k, p) => limb(ARM, side, to, p || pole.set(side === 'L' ? 0.6 : -0.6, -0.7, -0.3), k);
  /** where the ball is while it is held, in the city */
  const ball = V(); const between = () => { const r = rig(), I = r.idx; ball.copy(r.P[I.middle1L]).add(r.P[I.middle1R]).multiplyScalar(0.5); };
  function kick(t) {
    const r = rig(), k = along(KICK, t); fl.copy(r.P[r.idx.footL]); fr.copy(r.P[r.idx.footR]); r.pose.hips.x += k[1]; r.pose.hips.y += k[2]; r.pose.hips.z += k[3]; spine(X, k[11]); spine(Y, k[12]); turn('neck', Y, -k[12] * 0.7); turn('neck', X, 0.12 * Math.min(1, k[18] + 0)); r.fk();
    foot('L', v.set(fl.x + k[4], fl.y + Math.max(0, k[5]), fl.z + k[6]), 1); foot('R', v.set(fr.x + k[7], fr.y + Math.max(0, k[8]), fr.z + k[9]), 1, k[10]); const n = r.P[r.idx.neck], h = clamp(k[19]); hand('L', v.set(k[13], k[14], k[15]).add(n), h); hand('R', v.set(k[16], k[17], k[18]).add(n), h);
  }
  function hold(up, load, t) { // up: how much the hands are at the ball; t: seconds since the throw or null
    const r = rig(), k = t === null ? [0, -0.1 * load, 0, 0.02 + 0.08 * load, mix(-0.2, 0.16, load), mix(0.33, 0.27, load), 0.125] : along(THROW, t), n = V(); fl.copy(r.P[r.idx.footL]); fr.copy(r.P[r.idx.footR]);
    r.pose.hips.y += k[1] * up; r.pose.hips.z -= 0.05 * load * up; spine(X, k[3] * up); r.fk(); for (const [side, f] of [['L', fl], ['R', fr]]) foot(side, v.set(f.x, f.y + k[2] * up, f.z), up, k[2] * 6 * up); n.copy(r.P[r.idx.neck]);
    for (const [side, m] of [['L', 1], ['R', -1]]) { hand(side, v.set(m * k[6], k[4] - 0.03, k[5] - 0.07).add(n), up, pole.set(m * 0.9, -0.6, 0.1)); const i = r.idx['hand' + side], a = r.idx['foreArm' + side]; r.setD(i, was.copy(r.D[i]).slerp(r.D[a], up * 0.8).clone()); } r.fk(); between(); if (s.prop) s.prop.position.copy(ball);
  }
  function keep(ready, sway, d) {
    const r = rig(), I = r.idx, P = r.P; fl.copy(P[I.footL]); fr.copy(P[I.footR]); const u = d ? d.u : 0, g = d ? d.side : 0, w1 = d ? 1 - ss(0, 1, d.back) : 1, wide = 0.13 * ready * w1;
    r.pose.hips.y -= 0.13 * ready * (1 - u * Math.abs(g)); r.pose.hips.x += sway * 0.2 * ready; spine(X, 0.3 * ready * (1 - u)); turn('neck', X, -0.2 * ready * (1 - u)); spine(Z, -sway * 0.22 * ready); hips.copy(r.pose.hips);
    if (g) { // through the air: from the middle to the hands, then down on the ground
      const down = 4.9 * d.down * d.down, mx = g * d.far * 0.42 * u - (d.shift || 0), my = Math.max(0.2, mix(hips.y, d.high * 0.75, u) - down), hx = g * d.far * u - (d.shift || 0), hy = Math.max(0.12, mix(1.25, d.high, u) - down), roll = Math.atan2(hx - mx, Math.max(0.02, hy - my)) * ss(0, 0.6, u) * w1;
      r.pose.hips.set(mix(hips.x, mx, u * w1) , mix(hips.y, my, Math.min(1, u * 1.5) * w1), hips.z); r.pose.n[0].premultiply(spin.setFromAxisAngle(Z, -roll)); r.fk(); const ax = Math.sin(roll), ay = Math.cos(roll), fly = ss(0.25, 0.75, u) * w1, h = r.pose.hips;
      for (const [side, f, m] of [['L', fl, 1], ['R', fr, -1]]) { v.set(f.x + m * wide, f.y, f.z); w.set(h.x - ax * 0.8 + ay * m * 0.13, Math.max(0.09, h.y - ay * 0.8 - ax * m * 0.13), h.z + (m === g ? 0.16 : -0.12)); foot(side, v.lerp(w, fly), 1, 0.5 * fly); }
      const k = ss(0, 0.45, u) * w1; for (const [side, m] of [['L', 1], ['R', -1]]) hand(side, v.set(hx + ay * m * 0.12, Math.max(0.08, hy - ax * m * 0.1), 0.16), k, pole.set(m * 0.4, 0.2, -0.8)); return;
    }
    r.fk(); foot('L', v.set(fl.x + wide, fl.y, fl.z), 1); foot('R', v.set(fr.x - wide, fr.y, fr.z), 1); const n = V().copy(P[I.neck]), up = d ? ss(0, 0.5, u) * w1 : 0;
    for (const [side, m] of [['L', 1], ['R', -1]]) hand(side, v.set(m * mix(0.42 + (sway * m > 0 ? 0.16 * Math.abs(sway) : 0), 0.14, up), mix(-0.3 + (sway * m > 0 ? 0.16 * Math.abs(sway) : 0), 0.02, up), mix(0.3, 0.42, up)).add(n), ready, pole.set(m * 0.8, -0.7, -0.2));
  }
  const layer = () => { if (!c.rig || c.mode !== 'move' || !c.alive) return; if (s.kick != null) kick(s.kick); if (s.hold > 0.001) hold(ss(0, 1, s.hold), s.load || 0, s.throws ?? null); if (s.ready > 0.001) keep(ss(0, 1, s.ready), s.sway || 0, s.dive || null); };
  c.layers.push(layer); const lean = c.object.children[0];
  return { /** the ball between the hands, in the city */ held: (o) => { c.object.updateMatrixWorld(); return o.copy(ball).applyMatrix4(lean.matrixWorld); }, dispose() { const i = c.layers.indexOf(layer); if (i >= 0) c.layers.splice(i, 1); } };
}
