// Sitting cross-legged at a xontaxta: the pose, the hands that drink tea and eat osh, and the piyola.
const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v)), ss = (a, b, v) => { const t = clamp((v - a) / (b - a)); return t * t * (3 - 2 * t); }, lerp = (a, b, t) => a + (b - a) * t;
let bowl = null, rice = null;
function piyola(T) { if (bowl) return bowl.clone();
  const c = document.createElement('canvas'); c.width = 512; c.height = 128; const g = c.getContext('2d'); g.fillStyle = '#123a86'; g.fillRect(0, 0, 512, 128); g.fillStyle = '#d8b252'; g.fillRect(0, 4, 512, 4); g.fillRect(0, 118, 512, 3);
  for (let i = 0; i < 4; i++) { g.save(); g.translate(64 + i * 128, 66); g.fillStyle = '#f7f7f4'; g.beginPath(); g.ellipse(0, 0, 50, 44, 0, 0, 7); g.fill(); g.strokeStyle = '#d8b252'; g.lineWidth = 3; g.stroke(); g.fillStyle = '#123a86'; for (const [x, y, r] of [[0, -16, 13], [-14, -4, 12], [14, -4, 12], [0, 4, 12]]) { g.beginPath(); g.arc(x, y, r, 0, 7); g.fill(); } g.fillStyle = '#f7f7f4'; for (const [x, y, r] of [[0, -16, 10], [-14, -4, 9], [14, -4, 9], [0, 3, 9]]) { g.beginPath(); g.arc(x, y, r, 0, 7); g.fill(); } g.strokeStyle = '#123a86'; g.lineWidth = 3; for (const k of [-1, 0, 1]) { g.beginPath(); g.moveTo(0, 14); g.quadraticCurveTo(k * 12, 22, k * 24, 32 - Math.abs(k) * 6); g.stroke(); } g.restore(); } // the cotton flower
  const map = new T.CanvasTexture(c); map.colorSpace = T.SRGBColorSpace; map.wrapS = T.RepeatWrapping; bowl = new T.Group(); bowl.name = 'piyola';
  const out = [[0.021, 0], [0.023, 0.006], [0.027, 0.009], [0.04, 0.02], [0.049, 0.035], [0.054, 0.052]].map((p) => new T.Vector2(...p)), inn = [[0.0525, 0.052], [0.047, 0.035], [0.038, 0.021], [0.02, 0.012], [0, 0.011]].map((p) => new T.Vector2(...p)), glaze = { roughness: 0.16, metalness: 0 };
  bowl.add(new T.Mesh(new T.LatheGeometry(out, 32), new T.MeshStandardMaterial({ map, side: T.DoubleSide, ...glaze })), new T.Mesh(new T.LatheGeometry(inn, 32), new T.MeshStandardMaterial({ color: '#f6f5f0', side: T.DoubleSide, ...glaze })));
  const tea = new T.Mesh(new T.CircleGeometry(0.0455, 28).rotateX(-Math.PI / 2), new T.MeshStandardMaterial({ color: '#a8a03a', roughness: 0.05, transparent: true, opacity: 0.88 })); tea.position.y = 0.034; tea.name = 'tea'; bowl.add(tea); bowl.traverse((o) => { o.castShadow = o.receiveShadow = true; }); return bowl.clone(); }
function bite(T) { if (!rice) { const g = new T.SphereGeometry(0.0125, 10, 7), p = g.attributes.position; for (let i = 0; i < p.count; i++) { const k = 0.85 + 0.35 * Math.abs(Math.sin(p.getX(i) * 900 + p.getY(i) * 1300 + p.getZ(i) * 700)); p.setXYZ(i, p.getX(i) * k * 1.2, p.getY(i) * k * 0.8, p.getZ(i) * k); } g.computeVertexNormals(); rice = new T.Mesh(g, new T.MeshStandardMaterial({ color: '#c98f3c', roughness: 0.6 })); } return rice.clone(); }

// What the right hand does, as keys: [seconds, where, how the hand is held, cup in hand 0/1, tilt of the cup, forward lean, food 0/1]
const DRINK = [[0, 'cup', 'cup', 0, 0, 0.16], [0.35, 'cup', 'cup', 1, 0, 0.16], [1.0, 'chest', 'cup', 1, 0, 0.04], [2.3, 'chest', 'cup', 1, 0, 0.02], [3.1, 'mouth', 'cup', 1, 0.25, 0.05], [3.5, 'mouth', 'cup', 1, 0.75, 0], [4.7, 'mouth', 'cup', 1, 0.95, -0.03], [5.1, 'mouth', 'cup', 1, 0.2, 0.02], [5.9, 'chest', 'cup', 1, 0, 0.03], [7.6, 'chest', 'cup', 1, 0, 0.02], [8.5, 'cup', 'cup', 1, 0, 0.16], [8.8, 'cup', 'cup', 0, 0, 0.16], [9.5, 'rest', 'rest', 0, 0, 0.05]];
const EAT = [[0, 'rest', 'rest', 0, 0, 0.05], [0.9, 'osh', 'pinch', 0, 0, 0.42, 0], [1.25, 'oshIn', 'pinch', 0, 0, 0.45, 0], [1.6, 'osh', 'pinch', 0, 0, 0.42, 1], [2.5, 'lips', 'pinch', 0, 0, 0.2, 1], [2.75, 'lips', 'pinch', 0, 0, 0.18, 0], [3.6, 'rest', 'rest', 0, 0, 0.06, 0], [6.2, 'rest', 'rest', 0, 0, 0.04, 0]];

export function createSeat({ T, rig, mot, object, seat, turn, hand, foot }) {
  const V = (x = 0, y = 0, z = 0) => new T.Vector3(x, y, z), Q = () => new T.Quaternion(), k = mot.scale, I = rig.idx, P = rig.P, X = V(1), Y = V(0, 1), Z = V(0, 0, 1), rx = (a) => Q().setFromAxisAngle(X, a), ry = (a) => Q().setFromAxisAngle(Y, a), rz = (a) => Q().setFromAxisAngle(Z, a);
  const top = seat.top ?? 0.33, cup = piyola(T), food = bite(T), group = new T.Group(); group.add(cup, food); object.add(group); food.visible = false;
  const me = { leave: false, step, end() { food.visible = false; const p = object.parent; if (p) { object.updateMatrixWorld(true); p.attach(group); } }, clear() { group.removeFromParent(); }, cup }; // the piyola stays on the table
  // how a hand is turned: where the fingers point and where the palm looks
  const R0 = mot.rest, basis = (f, p) => { f = f.clone().normalize(); p = p.clone().addScaledVector(f, -p.dot(f)).normalize(); return Q().setFromRotationMatrix(new T.Matrix4().makeBasis(f, p, V().crossVectors(f, p))); };
  const rest = {}; for (const s of ['L', 'R']) { const f = R0[I['middle1' + s]].clone().sub(R0[I['hand' + s]]), a = R0[I['index1' + s]].clone().sub(R0[I['pinky1' + s]]); rest[s] = basis(f, s === 'R' ? V().crossVectors(a, f) : V().crossVectors(f, a)).invert(); }
  const held = (s, f, p) => basis(f, p).multiply(rest[s]);
  const POSE = { cup: held('R', V(0.75, 0.05, 0.62), V(0.62, 0.35, -0.6)), rest: held('R', V(0.25, -0.35, 0.9), V(0.1, -1, 0)), pinch: held('R', V(0.3, -0.62, 0.72), V(0.45, -0.6, -0.65)), lips: held('R', V(0.72, 0.42, 0.1), V(0.1, 0.3, -1)), kneeL: held('L', V(-0.2, -0.35, 0.9), V(-0.1, -1, 0)) };
  const SPOT = { cup: V(-0.25, top + 0.002, seat.reach - 0.3), chest: V(-0.1, 0.47 * k, 0.27), osh: V(-0.06, top + 0.12, seat.reach - 0.14), oshIn: V(-0.02, top + 0.075, seat.reach - 0.1) };
  const plan = [[DRINK, 1.0], [EAT, 0], [EAT, 0], [DRINK, 0], [EAT, 0]]; let n = 0, t = plan[0][1], out = 0, time = 0, chew = 0, lean = 0.04, curl = 0, last = null; const at = V(), rot = Q(), w = V(), cupAt = SPOT.cup.clone(), cupRot = Q();
  const mouth = (o = 0) => V(0, 0.048 * k, (0.105 + o) * k).applyQuaternion(rig.D[I.head]).add(P[I.head]);
  // wrist position for a thing held in the fingers at p
  const wrist = (how, p) => { const q = POSE[how], f = V().copy(R0[I.middle1R]).sub(R0[I.handR]).normalize().applyQuaternion(q); return how === 'cup' ? p.clone().add(V(0, 0.026, 0)).addScaledVector(f, -0.1 * k).add(V(-0.052, -0.004, 0.0)) : p.clone().addScaledVector(f, -0.135 * k); };
  function pose(st) {
    const p = rig.pose, br = Math.sin(st.breath * 6.283); mot.sample('idle', st.idleT, p); p.n[0].identity(); for (const s of ['L', 'R']) for (const b of ['thigh', 'calf', 'foot', 'toe']) p.n[I[b + s]].identity(); p.hips.set(0, 0.145 * k, 0);
    p.n[0].premultiply(rx(-0.1 + lean * 0.35)); turn('spine', rx(0.1 + lean * 0.3)); turn('spine1', rx(0.1 + lean * 0.25 - br * 0.012).multiply(ry(-lean * 0.12))); turn('spine2', rx(0.06 + lean * 0.12 - br * 0.016)); turn('neck', rx(0.03 - lean * 0.2).multiply(ry(st.look * 0.4))); turn('head', rx(0.05 - lean * 0.12 + chew).multiply(ry(st.look * 0.5))); rig.fk();
    // shins crossed on the ko'rpacha, the right one in front
    foot('L', V(-0.13, 0.075, 0.2).multiplyScalar(k), 1, V(1, 0.24, 0.42)); foot('R', V(0.14, 0.085, 0.31).multiplyScalar(k), 1, V(-1, 0.24, 0.42)); rig.setD(I.footL, rz(-1.15).multiply(ry(-0.7)).multiply(rx(0.5))); rig.setD(I.footR, rz(1.15).multiply(ry(0.7)).multiply(rx(0.5))); rig.fk();
    const kn = P[I.calfL]; hand('L', V(kn.x - 0.05, kn.y + 0.075, kn.z - 0.075), 1, V(0.7, -0.5, -0.5)); rig.setD(I.handL, POSE.kneeL); rig.fk(); }
  const spot = (name) => name === 'mouth' ? mouth(0.05).add(V(-0.004, -0.085 * k, 0)) : name === 'lips' ? mouth(0.012) : name === 'rest' ? V(P[I.calfR].x + 0.05, P[I.calfR].y + 0.03, P[I.calfR].z + 0.05) : SPOT[name];
  function step(dt, st, sound) {
    time += dt; const L = plan[n][0]; if (!me.leave || out === 0) t += dt; const end = L.at(-1)[0];
    if (me.leave && !out) { const holding = L === DRINK && t < 8.8; if (holding && t < 7.6) t = Math.min(7.6, t + dt * 12); else if (holding) t += dt; else out = 1e-6; } // the piyola goes back on the table first
    if (out) out += dt; if (t >= end) { t = 0; n = (n + 1) % plan.length; if (me.leave && !out) out = 1e-6; }
    const K = plan[n][0]; let i = 0; while (i < K.length - 2 && t >= K[i + 1][0]) i++; const a = K[i], b = K[i + 1], u = ss(0, 1, (t - a[0]) / (b[0] - a[0])), stop = 1 - ss(0, 0.4, out);
    lean += (lerp(a[5], b[5], u) * stop - lean) * Math.min(1, dt * 7); chew = K === EAT && t > 2.7 ? Math.sin(t * 9) * 0.014 * (1 - ss(5, 6.2, t)) : 0; const down = K === EAT && t < 2.4 ? 0.2 * ss(0, 0.6, t) : 0; st.lookP = 0; pose(st); if (down) { turn('head', rx(down)); rig.fk(); }
    const how = (n) => (n === 'rest' ? 'rest' : n), pa = a[1] === 'lips' ? 'lips' : a[2], pb = b[1] === 'lips' ? 'lips' : b[2]; rot.copy(POSE[how(pa)]).slerp(POSE[how(pb)], u);
    const A = spot(a[1]).clone(), B = spot(b[1]).clone(), wa = a[1] === 'rest' ? A.add(V(0, 0.05, -0.12)) : wrist(pa, A), wb = b[1] === 'rest' ? B.add(V(0, 0.05, -0.12)) : wrist(pb, B); at.copy(wa).lerp(wb, u); const d = wa.distanceTo(wb); at.y += Math.sin(Math.PI * u) * Math.min(0.09, d * 0.16);
    const tilt = lerp(a[4], b[4], u); if (tilt) { rot.premultiply(rx(-tilt * 0.75)); } if (last) { const m = Math.min(1, dt * 22); last.lerp(at, m); } else last = at.clone();
    hand('R', last, 1, V(-0.75, -0.75, -0.15)); rig.setD(I.handR, rot); rig.fk();
    // fingers
    const c0 = { cup: 0.55, rest: 0.2, pinch: 0.75, lips: 0.75 }, cv = lerp(c0[pa], c0[pb], u); for (const f of ['index', 'middle', 'ring', 'pinky']) for (let j = 1; j < 4; j++) rig.pose.n[I[f + j + 'R']].premultiply(rz(cv * (j === 1 ? 0.7 : 0.62))); if (cv > 0.3) rig.pose.n[I.thumb2R].premultiply(ry(0.35 * cv)); rig.fk();
    // the bowl stands on the table or follows the hand
    if (a[3] && b[3] || (a[3] && u < 1)) { const how2 = V().copy(R0[I.middle1R]).sub(R0[I.handR]).normalize().applyQuaternion(rig.D[I.handR]); w.copy(P[I.handR]).addScaledVector(how2, 0.1 * k).add(V(0.052, -0.022, 0)); cupRot.copy(rx(-tilt * 0.85)); if (a[1] === 'cup' || b[1] === 'cup') { const g = a[1] === 'cup' ? 1 - ss(0, 0.35, u) : ss(0.65, 1, u); w.lerp(SPOT.cup, g); } cupAt.copy(w); } else { cupAt.copy(SPOT.cup); cupRot.identity(); }
    cup.position.copy(cupAt); cup.quaternion.copy(cupRot); food.visible = !!(a[6] && (b[6] || u < 0.5)) || !!(b[6] && u > 0.8); food.position.copy(V().copy(P[I.index3R]).lerp(P[I.thumb3R], 0.5)).add(V(0.008, -0.008, 0.012));
    return out > 0.45;
  }
  return me;
}
