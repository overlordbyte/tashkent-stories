// Humanoid rig layer: plays rig-independent motion on any humanoid skeleton (Rocketbox, Mixamo, Unreal names).
// A pose is `n` (one quaternion per canonical bone, relative to its canonical parent, identity = rest pose)
// plus `hips` (hip position in model space, metres). fk() turns it into model-space rotations D and joints P.
const FINGERS = ['thumb', 'index', 'middle', 'ring', 'pinky'];

export function canonicalName(raw) {
  let s = raw.replace(/^.*mixamorig\d*[:_]?/i, '').replace(/^Bip0*1[ _]?/i, '').trim();
  let side = '';
  const take = (re) => { if (!side && re.test(s)) { side = /l/i.test(s.match(re)[1][0]) ? 'L' : 'R'; s = s.replace(re, ''); } };
  take(/^(Left|Right)/i); take(/^([LR])[ _.]/); take(/[ _.](left|right|l|r)$/i);
  const k = s.toLowerCase().replace(/[ _.\-]/g, '');
  const mid = { hips: 'hips', pelvis: 'hips', spine: 'spine', spine01: 'spine', spine1: 'spine1', spine02: 'spine1', spine2: 'spine2', spine03: 'spine2', chest: 'spine1', upperchest: 'spine2', neck: 'neck', neck01: 'neck', head: 'head' };
  if (!side) return mid[k] || null;
  const limb = { shoulder: 'clavicle', clavicle: 'clavicle', arm: 'upperArm', upperarm: 'upperArm', forearm: 'foreArm', lowerarm: 'foreArm', hand: 'hand', upleg: 'thigh', thigh: 'thigh', upperleg: 'thigh', leg: 'calf', calf: 'calf', lowerleg: 'calf', shin: 'calf', foot: 'foot', toebase: 'toe', toe0: 'toe', toe: 'toe', ball: 'toe', toes: 'toe' }[k];
  if (limb) return limb + side;
  let m = k.match(/^(?:hand)?(thumb|index|middle|ring|pinky|little)(?:finger)?0?([123])$/);
  if (m) return (m[1] === 'little' ? 'pinky' : m[1]) + m[2] + side;
  m = k.match(/^finger([0-4])([12]?)$/);
  if (m) return FINGERS[+m[1]] + (+(m[2] || 0) + 1) + side;
  return null;
}

export class Pose {
  constructor(T, count) { this.n = Array.from({ length: count }, () => new T.Quaternion()); this.hips = new T.Vector3(); }
  copy(p) { for (let i = 0; i < this.n.length; i++) this.n[i].copy(p.n[i]); this.hips.copy(p.hips); return this; }
  blend(p, w) { if (w <= 0) return this; if (w >= 1) return this.copy(p); for (let i = 0; i < this.n.length; i++) this.n[i].slerp(p.n[i], w); this.hips.lerp(p.hips, w); return this; }
}

// the hips of a repeating clip, freed of the recording's frame-to-frame shake (a copy: the file itself is shared)
export const smooth = (h, n) => { const L = n - 1, o = new Float32Array(n * 3); for (let i = 0; i < n; i++) for (let a = 0; a < 3; a++) { const k = i % L; o[i * 3 + a] = h[k * 3 + a] * 0.5 + (h[((k + 1) % L) * 3 + a] + h[((k + L - 1) % L) * 3 + a]) * 0.25; } let z = 0; for (let k = 0; k < L; k++) z += o[k * 3 + 2] / L; for (let i = 0; i < n; i++) o[i * 3 + 2] -= z; return o; }; // every gait keeps the hips over the same point, so mixing them does not push the body about

export class Motion {
  constructor(T, json, bin) {
    this.T = T; this.names = json.names; this.parent = json.parent; this.fps = json.fps;
    this.rest = json.rest.map((a) => new T.Vector3(...a));
    this.index = Object.fromEntries(json.names.map((n, i) => [n, i]));
    const N = json.names.length;
    this.swap = json.names.map((n) => { const o = n.replace(/L$/, '#').replace(/R$/, 'L').replace(/#$/, 'R'); return this.index[o] ?? this.index[n]; });
    this.clips = {}; this.add(json.clips, bin);
    this.scale = 1; 
  }
  // more clips from another file, made for the same bones
  add(clips, bin) { const N = this.names.length; for (const [k, c] of Object.entries(clips)) { if (!c.q) { c.h = new Float32Array(bin, c.o, c.n * 3); c.q = new Int16Array(bin, c.o + c.n * 12, c.n * N * 4); if (c.strides) c.h = smooth(c.h, c.n); } this.clips[k] = c; } }
  // t in seconds, wraps. mirror swaps left and right.
  sample(name, t, out, { mirror = false, loop = true } = {}) { return this.frame(name, t * (this.clips[name].fps || this.fps), out, mirror, loop); }
  // the same at a picture of the recording. A curve goes through four pictures: straight lines between them would shake the limbs thirty times a second
  frame(name, f, out, mirror = false, loop = false) {
    const c = this.clips[name], N = this.names.length, L = c.n - 1, wrap = c.strides && loop, q = c.q, h = c.h; f = loop ? ((f % L) + L) % L : Math.min(Math.max(f, 0), L - 1e-3);
    const i = Math.min(Math.floor(f), L - 1), u = f - i, u2 = u * u, u3 = u2 * u, i0 = i > 0 ? i - 1 : wrap ? L - 1 : i, i3 = i + 2 <= L ? i + 2 : wrap ? 1 : i + 1, w0 = -0.5 * u3 + u2 - 0.5 * u, w1 = 1.5 * u3 - 2.5 * u2 + 1, w2 = -1.5 * u3 + 2 * u2 + 0.5 * u, w3 = 0.5 * u3 - 0.5 * u2;
    for (let k = 0; k < N; k++) {
      const s = mirror ? this.swap[k] : k, a = (i0 * N + s) * 4, b = (i * N + s) * 4, d = b + N * 4, e = (i3 * N + s) * 4, x = q[b], y = q[b + 1], z = q[b + 2], r = q[b + 3];
      const ga = x * q[a] + y * q[a + 1] + z * q[a + 2] + r * q[a + 3] < 0 ? -w0 : w0, gd = x * q[d] + y * q[d + 1] + z * q[d + 2] + r * q[d + 3] < 0 ? -w2 : w2, ge = x * q[e] + y * q[e + 1] + z * q[e + 2] + r * q[e + 3] < 0 ? -w3 : w3, m = mirror ? -1 : 1;
      out.n[k].set(q[a] * ga + x * w1 + q[d] * gd + q[e] * ge, (q[a + 1] * ga + y * w1 + q[d + 1] * gd + q[e + 1] * ge) * m, (q[a + 2] * ga + z * w1 + q[d + 2] * gd + q[e + 2] * ge) * m, q[a + 3] * ga + r * w1 + q[d + 3] * gd + q[e + 3] * ge).normalize();
    }
    const at = (a) => h[i0 * 3 + a] * w0 + h[i * 3 + a] * w1 + h[i * 3 + 3 + a] * w2 + h[i3 * 3 + a] * w3;
    out.hips.set(at(0) * (mirror ? -1 : 1), at(1), at(2)).multiplyScalar(this.scale); return out;
  }
  // stride phase 0..1, 0 = left foot furthest ahead; `count` picks the stride in clips that hold several
  sampleStride(name, phase, count, out, mirror) {
    const c = this.clips[name]; if (mirror) phase += 0.5;
    return this.sample(name, ((phase + count + c.phase) / c.strides) * c.dur, out, { mirror });
  }
  strideLength(name) { const c = this.clips[name]; return c.speed * c.dur / c.strides * this.scale; }
}

export class Rig {
  constructor(T, root, motion, height = null) {
    this.T = T; this.motion = motion; this.root = root;
    const names = motion.names, idx = motion.index, N = names.length;
    let mesh = null; this.meshes = [];
    root.traverse((o) => { if (o.isSkinnedMesh) { this.meshes.push(o); if (!mesh || o.skeleton.bones.length > mesh.skeleton.bones.length) mesh = o; } });
    if (!mesh) throw new Error('Modelda skelet yo\'q: skeletli (rigged) GLB kerak');
    // true bind pose, in mesh space
    const bind = new Map(), inv = new T.Matrix4().copy(mesh.bindMatrix).invert();
    mesh.skeleton.bones.forEach((b, i) => bind.set(b, new T.Matrix4().copy(mesh.skeleton.boneInverses[i]).invert()));
    const bones = []; root.traverse((o) => { if (o.isBone) bones.push(o); });
    this.map = new Map();
    for (const b of bones) { const c = canonicalName(b.name); if (c && c in idx && bind.has(b) && ![...this.map.values()].includes(idx[c])) this.map.set(b, idx[c]); }
    const at = {}; for (const [b, k] of this.map) at[names[k]] = b;
    const miss = ['hips', 'spine', 'head', 'upperArmL', 'foreArmL', 'handL', 'thighL', 'calfL', 'footL', 'upperArmR', 'foreArmR', 'handR', 'thighR', 'calfR', 'footR'].filter((n) => !at[n]);
    if (miss.length) throw new Error('Skeletda suyaklar topilmadi: ' + miss.join(', '));
    // bring the bind pose to: feet on the ground, facing +Z, metres
    const pos = (b) => new T.Vector3().setFromMatrixPosition(bind.get(b)), quat = (b) => { const q = new T.Quaternion(); bind.get(b).decompose(new T.Vector3(), q, new T.Vector3()); return q; };
    const up = pos(at.head).sub(pos(at.footL).add(pos(at.footR)).multiplyScalar(0.5)).normalize();
    const left = pos(at.thighL).sub(pos(at.thighR)); left.addScaledVector(up, -left.dot(up)).normalize();
    // snap to the nearest axis-aligned frame, so a model's small natural asymmetry is not "corrected"
    const snap = (v) => { const a = v.toArray(), m = a.map(Math.abs), i = m.indexOf(Math.max(...m)); return new T.Vector3().setComponent(i, Math.sign(a[i])); };
    const X = snap(left), Y = snap(up), Z = new T.Vector3().crossVectors(X, Y);
    const toModel = new T.Quaternion().setFromRotationMatrix(new T.Matrix4().makeBasis(X, Y, Z)).invert();
    const joint = (b) => pos(b).applyQuaternion(toModel);
    const srcSpan = motion.rest[idx.head].y - motion.rest[idx.footL].y, span = joint(at.head).y - joint(at.footL).y;
    const unit = (height ? height / 1.78 : (span > 1.2 && span < 1.7 ? span / srcSpan : 1)) * srcSpan / span;
    this.unit = unit; const bodyScale = unit * span / srcSpan;
    const RT = names.map((n) => at[n] ? joint(at[n]).multiplyScalar(unit) : null), RS = motion.rest;
    const ground = Math.min(RT[idx.footL].y, RT[idx.footR].y) - RS[idx.footL].y * bodyScale;
    RT.forEach((p) => { if (p) p.y -= ground; });
    motion.scale = RT[idx.hips].y / RS[idx.hips].y; // strides follow leg length
    this.restWorld = names.map((n) => at[n] ? toModel.clone().multiply(quat(at[n])) : null);
    // limbs may rest in a T or an A pose: rotate the model's rest limb onto the motion's rest limb
    this.align = names.map(() => new T.Quaternion());
    for (const s of ['L', 'R']) {
      for (const [a, b] of [['upperArm', 'foreArm'], ['foreArm', 'hand'], ['hand', 'middle1'], ['thigh', 'calf'], ['calf', 'foot']]) {
        const i = idx[a + s], j = idx[b + s]; if (!RT[i]) continue;
        if (!RT[j]) { this.align[i].copy(this.align[idx['foreArm' + s]]); continue; }
        this.align[i].setFromUnitVectors(RT[j].clone().sub(RT[i]).normalize(), RS[j].clone().sub(RS[i]).normalize());
      }
      for (const f of FINGERS) for (let k = 1; k < 4; k++) this.align[idx[f + k + s]].copy(this.align[idx['hand' + s]]);
    }
    // joint offsets in the motion's normalised frame but with the model's own bone lengths
    this.off = names.map((n, k) => {
      const p = motion.parent[k]; if (p < 0) return RT[k].clone();
      if (!RT[k] || !RT[p]) return RS[k].clone().sub(RS[p]).multiplyScalar(motion.scale);
      return RT[k].clone().sub(RT[p]).applyQuaternion(this.align[p]);
    });
    this.restT = RT.map((p, k) => p || RS[k].clone().multiplyScalar(motion.scale));
    // rest joints of the normalised skeleton
    this.restP = []; names.forEach((n, k) => { const p = motion.parent[k]; this.restP[k] = p < 0 ? this.off[k].clone() : this.restP[p].clone().add(this.off[k]); });
    this.D = names.map(() => new T.Quaternion()); this.P = names.map(() => new T.Vector3()); this.N = N; this.idx = idx; this.parent = motion.parent;
    this.pose = new Pose(T, N);
    // skeleton nodes in top-down order with what is needed to write them
    root.updateMatrixWorld(true);
    this.holder = new T.Group(); // takes the model's own axes and unit to ours
    this.holder.quaternion.copy(toModel); this.holder.scale.setScalar(unit);
    this.holder.position.set(0, -ground, 0);
    this.bindInvPos = (v) => v.clone().sub(this.holder.position).applyQuaternion(toModel.clone().invert()).divideScalar(unit); // our space -> mesh bind space
    // every mesh and bone hangs directly under the holder, in bind space
    for (const m of this.meshes) { m.removeFromParent(); m.position.set(0, 0, 0); m.quaternion.identity(); m.scale.setScalar(1); m.frustumCulled = false; m.castShadow = true; m.receiveShadow = true; m.bindMode = 'attached'; m.bindMatrix.identity(); m.bindMatrixInverse.identity(); }
    // geometry is authored in mesh space before bindMatrix; fold a non-identity bindMatrix in
    const bm = inv.clone().invert(); if (!bm.equals(new T.Matrix4())) for (const m of this.meshes) { m.geometry = m.geometry.clone().applyMatrix4(bm); }
    const top = bones.filter((b) => !b.parent || !b.parent.isBone);
    for (const b of top) { b.removeFromParent(); this.holder.add(b); }
    this.meshes.forEach((m) => this.holder.add(m));
    const toInv = toModel.clone().invert();
    this.write = []; const visit = (b) => {
      const M = bind.get(b), par = b.parent.isBone ? b.parent : null, l = M ? (par && bind.get(par) ? bind.get(par).clone().invert().multiply(M) : M.clone()) : b.matrix.clone();
      l.decompose(b.position, b.quaternion, b.scale);
      const k = this.map.get(b); const kp = par ? this.map.get(par) : undefined;
      this.write.push({ b, k: k ?? -1, par, free: k !== undefined && this.parent[k] !== kp, restL: b.quaternion.clone(), W: new T.Quaternion(), post: k === undefined ? null : toInv.clone() });
      b.children.forEach((c) => c.isBone && visit(c));
    };
    top.forEach(visit); this.byBone = new Map(this.write.map((w) => [w.b, w]));
    this.toModel = toModel; this._q = new T.Quaternion(); this._v = new T.Vector3(); this._w = new T.Vector3(); this._m = new T.Matrix4(); this._x = new T.Vector3(); this._y = new T.Vector3(); this._z = new T.Vector3();
  }
  fk(pose = this.pose) {
    const { D, P, parent, off } = this;
    for (let k = 0; k < this.N; k++) { const p = parent[k]; if (p < 0) { D[k].copy(pose.n[k]); P[k].copy(pose.hips); } else { D[k].multiplyQuaternions(D[p], pose.n[k]); P[k].copy(off[k]).applyQuaternion(D[p]).add(P[p]); } }
  }
  // set a bone's model-space rotation, keeping `pose` the single source of truth
  setD(k, q, pose = this.pose) { const p = this.parent[k]; pose.n[k].copy(q); if (p >= 0) pose.n[k].premultiply(this._q.copy(this.D[p]).invert()); this.D[k].copy(q); }
  // two-bone reach. Joints u,l,e; `pole` is the way the knee or elbow should point (model space)
  reach(u, l, e, target, pole, w = 1, pose = this.pose) {
    if (w <= 0) return; const { P, D, T } = this, a = P[u], l1 = this.off[l].length(), l2 = this.off[e].length();
    const t = this._v.copy(P[e]).lerp(target, w), dir = this._x.copy(t).sub(a); let d = dir.length(); if (d < 1e-4) return; dir.divideScalar(d);
    const full = (l1 + l2) * 0.9985, soft = (l1 + l2) * 0.02; d = d > full - soft ? full - soft * Math.exp(-(d - full + soft) / soft) : Math.max(d, Math.abs(l1 - l2) + 0.02); // a limb never quite stretches: near its full length the knee would snap to and fro
    const ca = Math.min(1, Math.max(-1, (l1 * l1 + d * d - l2 * l2) / (2 * l1 * d))), sa = Math.sqrt(1 - ca * ca);
    const cur = this._y.copy(P[l]).sub(a), po = this._z.copy(cur).normalize().multiplyScalar(0.5 * (1 - w)).addScaledVector(pole, w + 1e-3); po.addScaledVector(dir, -po.dot(dir));
    if (po.lengthSq() < 1e-8) return; po.normalize();
    const knee = new T.Vector3().copy(a).addScaledVector(dir, ca * l1).addScaledVector(po, sa * l1), end = new T.Vector3().copy(a).addScaledVector(dir, d);
    const q = new T.Quaternion().setFromUnitVectors(cur.normalize(), this._w.copy(knee).sub(a).normalize()).multiply(D[u]);
    const lower = this._w.copy(this.off[e]).applyQuaternion(new T.Quaternion().copy(D[l])).applyQuaternion(new T.Quaternion().copy(D[u]).invert()).applyQuaternion(q).normalize();
    const ql = new T.Quaternion().setFromUnitVectors(lower, end.clone().sub(knee).normalize()).multiply(q).multiply(new T.Quaternion().copy(D[u]).invert()).multiply(D[l]);
    const keep = D[e].clone(); this.setD(u, q, pose); this.setD(l, ql, pose); this.setD(e, keep, pose); this.fk(pose);
  }
  // write the pose into the three.js skeleton
  apply() {
    const { D, P } = this, q = this._q, T = this.T;
    for (const w of this.write) {
      const pw = w.par ? this.byBone.get(w.par).W : null;
      if (w.k >= 0) {
        // model-space rotation, brought back into the bind space the bones live in
        w.W.copy(w.post).multiply(D[w.k]).multiply(this.align[w.k]).multiply(this.restWorld[w.k]);
        w.b.quaternion.copy(w.W); if (pw) w.b.quaternion.premultiply(q.copy(pw).invert());
        if (w.free) { const v = this._v.copy(P[w.k]).sub(this.holder.position).applyQuaternion(w.post).divideScalar(this.unit); if (w.par) { w.b.position.copy(v).applyMatrix4(this._m.copy(this._local(w.par)).invert()); } else w.b.position.copy(v); }
      } else { w.b.quaternion.copy(w.restL); w.W.copy(w.restL); if (pw) w.W.premultiply(pw); }
      w.b.updateMatrix(); w.M = w.M || new T.Matrix4(); w.M.copy(w.b.matrix); if (w.par) w.M.premultiply(this.byBone.get(w.par).M);
    }
  }
  _local(b) { return this.byBone.get(b).M; }
}

// The files hold a body in up to twenty pieces that share three materials. One piece per material and skeleton is drawn much faster.
export function fuse(T, root) {
  const sets = new Map(); root.updateMatrixWorld(true);
  root.traverse((o) => { if (!o.isSkinnedMesh || Object.keys(o.geometry.morphAttributes).length) return; const k = [o.material.uuid, o.skeleton.uuid, o.parent.uuid, Object.keys(o.geometry.attributes).sort()].join(); if (!sets.has(k)) sets.set(k, []); sets.get(k).push(o); });
  for (const l of sets.values()) {
    if (l.length < 2 || l.some((o) => !o.geometry.index || !o.bindMatrix.equals(l[0].bindMatrix))) continue; const g = new T.BufferGeometry(), ix = []; let ok = true, at = 0;
    for (const n in l[0].geometry.attributes) { const as = l.map((o) => o.geometry.attributes[n]), a = as[0]; if (as.some((b) => b.array.constructor !== a.array.constructor || b.itemSize !== a.itemSize || b.normalized !== a.normalized)) { ok = false; break; }
      const out = new a.array.constructor(as.reduce((s, b) => s + b.count, 0) * a.itemSize); let p = 0; for (const b of as) { const q = b.isInterleavedBufferAttribute, step = q ? b.data.stride : b.itemSize, o = q ? b.offset : 0; for (let i = 0; i < b.count; i++) for (let k = 0; k < b.itemSize; k++) out[p++] = b.array[i * step + o + k]; } g.setAttribute(n, new T.BufferAttribute(out, a.itemSize, a.normalized)); }
    if (!ok) continue; for (const o of l) { for (const i of o.geometry.index.array) ix.push(at + i); at += o.geometry.attributes.position.count; } g.setIndex(ix); l.forEach((o, i) => { o.geometry.dispose(); if (i) o.removeFromParent(); }); l[0].geometry = g;
  }
}
