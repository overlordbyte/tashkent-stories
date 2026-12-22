// Position-based ragdoll: 15 joints, bone lengths and joint limits as constraints, 240 Hz.
// Touches the ground (city.heightAt), building walls (city.collide) and cars (two boxes: body and cabin).
const J = ['mid', 'hipL', 'hipR', 'neck', 'shL', 'shR', 'head', 'elL', 'haL', 'elR', 'haR', 'knL', 'foL', 'knR', 'foR'];
const BONE = { mid: 'spine1', hipL: 'thighL', hipR: 'thighR', neck: 'neck', shL: 'upperArmL', shR: 'upperArmR', elL: 'foreArmL', haL: 'handL', elR: 'foreArmR', haR: 'handR', knL: 'calfL', foL: 'footL', knR: 'calfR', foR: 'footR' };
const RAD = { mid: 0.13, hipL: 0.11, hipR: 0.11, neck: 0.09, shL: 0.09, shR: 0.09, head: 0.115, elL: 0.05, haL: 0.045, elR: 0.05, haR: 0.045, knL: 0.065, foL: 0.06, knR: 0.065, foR: 0.06 };
const MASS = { mid: 18, hipL: 9, hipR: 9, neck: 9, shL: 6, shR: 6, head: 5.5, elL: 2.2, haL: 1.3, elR: 2.2, haR: 1.3, knL: 6, foL: 2.6, knR: 6, foR: 2.6 };
export const REGION = { mid: 'torso', hipL: 'torso', hipR: 'torso', neck: 'torso', shL: 'armL', shR: 'armR', head: 'head', elL: 'armL', haL: 'armL', elR: 'armR', haR: 'armR', knL: 'legL', foL: 'legL', knR: 'legR', foR: 'legR' };
export const carBoxes = (size) => { const w = size.width / 2, l = size.length / 2, h = size.height; return [{ c: [0, h * 0.39, 0], h: [w, h * 0.24, l] }, { c: [0, h * 0.8, -l * 0.08], h: [w * 0.82, h * 0.2, l * 0.45] }]; };

export class Ragdoll {
  constructor(T, rig, city) {
    this.T = T; this.rig = rig; this.city = city; this.active = false; const V = () => new T.Vector3();
    this.p = {}; for (const j of J) this.p[j] = { x: V(), o: V(), w: 1 / MASS[j], r: RAD[j], j, hitV: 0 };
    this.list = J.map((j) => this.p[j]);
    // rest joints in the normalised skeleton
    const R = (this.rest = {}); for (const j of J) if (BONE[j]) R[j] = rig.restP[rig.idx[BONE[j]]].clone();
    R.head = rig.restP[rig.idx.head].clone().add(new T.Vector3(0, 0.11, 0.02));
    const L = (a, b) => R[a].distanceTo(R[b]); this.con = [];
    const fix = (a, b, k = 1) => this.con.push([this.p[a], this.p[b], L(a, b), L(a, b), k]);
    const range = (a, b, lo, hi, k = 0.6) => this.con.push([this.p[a], this.p[b], lo, hi, k]);
    for (const [a, b] of [['hipL', 'hipR'], ['mid', 'hipL'], ['mid', 'hipR'], ['shL', 'shR'], ['mid', 'neck'], ['neck', 'shL'], ['neck', 'shR'], ['mid', 'shL'], ['mid', 'shR'], ['neck', 'head']]) fix(a, b);
    for (const s of ['L', 'R']) { const o = s === 'L' ? 'R' : 'L';
      fix('sh' + s, 'el' + s); fix('el' + s, 'ha' + s); fix('hip' + s, 'kn' + s); fix('kn' + s, 'fo' + s);
      range('hip' + s, 'sh' + s, L('hipL', 'shL') * 0.72, L('hipL', 'shL') * 1.06); range('hip' + s, 'sh' + o, L('hipL', 'shR') * 0.76, L('hipL', 'shR') * 1.05);
      range('head', 'sh' + s, L('head', 'shL') * 0.72, L('head', 'shL') * 1.2);
      const la = L('shL', 'elL') + L('elL', 'haL'), ll = L('hipL', 'knL') + L('knL', 'foL');
      range('sh' + s, 'ha' + s, la * 0.34, la); range('hip' + s, 'fo' + s, ll * 0.38, ll * 0.995);
      range('kn' + s, 'mid', 0.3, 9); range('kn' + s, 'neck', 0.42, 9); range('el' + s, 'mid', 0.2, 9); range('ha' + s, 'mid', 0.17, 9); range('ha' + s, 'neck', 0.17, 9);
      range('kn' + s, 'hip' + o, 0.36, L('knL', 'hipR') * 1.12);
    }
    range('knL', 'knR', 0.13, 0.95); range('foL', 'foR', 0.12, 1.5); range('head', 'mid', L('head', 'mid') * 0.85, 9);
    this.acc = 0; this.still = 0; this.time = 0;
  }
  // joints `P` in world space; vel(joint, worldPos) -> starting velocity
  start(P, headPos, vel) {
    for (const j of J) { const q = this.p[j]; q.x.copy(j === 'head' ? headPos : P[this.rig.idx[BONE[j]]]); q.o.copy(q.x).addScaledVector(vel(j, q.x), -1 / 240); q.hitV = 0; }
    this.active = true; this.acc = this.still = this.time = 0; this.impacts = [];
  }
  step(dt, cars) {
    this.time += dt; this.acc = Math.min(this.acc + dt, 0.06); const h = 1 / 240, D = new this.T.Vector3(), g = 9.81 * h * h;
    // the ground is looked up once per frame, which is plenty at this scale
    for (const q of this.list) { q.g = this.city?.heightAt?.(q.x.x, q.x.z, q.x.y) ?? 0; }
    let first = true;
    while (this.acc >= h) { this.acc -= h; const back = this.acc; // cars are given at the end of the frame
      for (const q of this.list) { D.copy(q.x).sub(q.o).multiplyScalar(0.9994); q.o.copy(q.x); q.x.add(D); q.x.y -= g; }
      for (let it = 0; it < 6; it++) { this.solve(D); if (it % 2) this.hinges(); }
      for (const q of this.list) this.touch(q, h, cars, back, first);
      first = false;
    }
    let e = 0; for (const q of this.list) e += q.x.distanceToSquared(q.o) / (h * h); e = Math.sqrt(e / this.list.length); this.energy = e;
    this.still = e < 0.35 ? this.still + dt : 0; return this;
  }
  solve(D) {
    for (const [a, b, lo, hi, k] of this.con) { D.copy(b.x).sub(a.x); const d = D.length() || 1e-6, t = d < lo ? lo : d > hi ? hi : d; if (t === d) continue; D.multiplyScalar((d - t) / d * k / (a.w + b.w)); a.x.addScaledVector(D, a.w); b.x.addScaledVector(D, -b.w); }
  }
  // knees only bend back and elbows only bend forward
  hinges() {
    const { T, p } = this, X = (this._X ??= new T.Vector3()), U = (this._U ??= new T.Vector3()), F = (this._F ??= new T.Vector3()), M = (this._M ??= new T.Vector3());
    const frame = (l, r, top, a, b) => { X.copy(p[l].x).sub(p[r].x); U.copy(p[top].x).sub(M.copy(p[a].x).add(p[b].x).multiplyScalar(0.5)); F.crossVectors(X, U).normalize(); };
    const side = (r, m, e, sgn, wMin) => { M.copy(p[r].x).lerp(p[e].x, 0.5); const c = (p[m].x.x - M.x) * F.x + (p[m].x.y - M.y) * F.y + (p[m].x.z - M.z) * F.z, need = wMin - c * sgn; if (need > 0) { const s = need * 0.35 * sgn; p[m].x.addScaledVector(F, s); p[r].x.addScaledVector(F, -s * 0.25); p[e].x.addScaledVector(F, -s * 0.6); } };
    frame('hipL', 'hipR', 'mid', 'hipL', 'hipR'); // knees ahead of the hip-ankle line, unless the thigh itself points far back
    for (const s of ['L', 'R']) side('hip' + s, 'kn' + s, 'fo' + s, 1, 0.012);
    X.copy(p.shL.x).sub(p.shR.x); U.copy(p.neck.x).sub(p.mid.x); F.crossVectors(X, U).normalize();
    for (const s of ['L', 'R']) side('sh' + s, 'el' + s, 'ha' + s, -1, -0.09);
  }
  touch(q, h, cars, back, first) {
    const gap = q.x.y - q.r - q.g;
    if (gap < 0) { const vn = (q.o.y - q.x.y) / h; if (vn > q.hitV) q.hitV = vn; if (vn > 3) this.impacts.push({ j: q.j, v: vn, pos: q.x.clone(), kind: 'ground' });
      q.x.y -= gap; const tx = q.x.x - q.o.x, tz = q.x.z - q.o.z, t = Math.hypot(tx, tz) || 1e-9, f = Math.min(1, (0.75 * (-gap) + 0.00006) / t); q.x.x -= tx * f; q.x.z -= tz * f; q.o.y = q.x.y - Math.min(0, 0) - (vn > 1.5 ? -vn * h * -0.12 : 0); }
    if (first && this.city?.collide) { const c = this.city.collide(q.x.x, q.x.z, q.r, q.x.y); if (c) { const vx = (q.x.x - q.o.x) / h, vz = (q.x.z - q.o.z) / h, vn = -(vx * c.nx + vz * c.nz); if (vn > 3) this.impacts.push({ j: q.j, v: vn, pos: q.x.clone(), kind: 'wall' }); q.x.x = c.x; q.x.z = c.z; const k = Math.max(0, vn) * h * 1.15; q.o.x = q.x.x - (vx * h + c.nx * k) * 0.8; q.o.z = q.x.z - (vz * h + c.nz * k) * 0.8; } }
    for (const c of cars) {
      const cx = c.position.x - c.vel.x * back, cz = c.position.z - c.vel.z * back, s = Math.sin(c.heading), k = Math.cos(c.heading);
      const dx = q.x.x - cx, dz = q.x.z - cz, ly = q.x.y - c.position.y; if (dx * dx + dz * dz > 16) continue;
      const lx = dx * k - dz * s, lz = dx * s + dz * k;
      for (const b of c.boxes) {
        const px = lx - b.c[0], py = ly - b.c[1], pz = lz - b.c[2], ox = b.h[0] + q.r - Math.abs(px), oy = b.h[1] + q.r - Math.abs(py), oz = b.h[2] + q.r - Math.abs(pz);
        if (ox <= 0 || oy <= 0 || oz <= 0) continue; let nx = 0, ny = 0, nz = 0, d;
        if (oy < ox && oy < oz && py > 0) { ny = 1; d = oy; } else if (ox < oz) { nx = Math.sign(px); d = ox; } else { nz = Math.sign(pz); d = oz; }
        const wx = nx * k + nz * s, wz = -nx * s + nz * k, rvx = (q.x.x - q.o.x) / h - c.vel.x, rvy = (q.x.y - q.o.y) / h, rvz = (q.x.z - q.o.z) / h - c.vel.z, vn = -(rvx * wx + rvy * ny + rvz * wz);
        if (vn > 2.5) this.impacts.push({ j: q.j, v: vn, pos: q.x.clone(), kind: 'car', car: c });
        const push = Math.min(d, 0.05); q.x.x += wx * push; q.x.y += ny * push; q.x.z += wz * push;
        // leave with the car's own speed along the normal plus a little rebound, and lose some sliding speed
        const out = Math.max(0, vn) * 1.12, fr = 0.03; q.o.x = q.x.x - (rvx * (1 - fr) + wx * out + c.vel.x) * h; q.o.y = q.x.y - (rvy * (1 - fr) + ny * out) * h; q.o.z = q.x.z - (rvz * (1 - fr) + wz * out + c.vel.z) * h; break;
      }
    }
  }
  center(out) { return out.copy(this.p.hipL.x).add(this.p.hipR.x).multiplyScalar(0.5); }
  // write the current shape into `pose`, in the space of a root at `origin` turned by `yaw`
  toPose(pose, origin, yaw) {
    const { T, rig, rest } = this, idx = rig.idx, inv = new T.Quaternion().setFromAxisAngle(new T.Vector3(0, 1, 0), -yaw), x = {};
    for (const j of J) x[j] = this.p[j].x.clone().sub(origin).applyQuaternion(inv);
    const basis = (side, up) => { const a = side.clone().normalize(), b = up.clone(), f = new T.Vector3().crossVectors(a, b).normalize(); b.crossVectors(f, a); return new T.Quaternion().setFromRotationMatrix(new T.Matrix4().makeBasis(a, b, f)); };
    const sub = (o, a, b) => o[a].clone().sub(o[b]), mid = (o, a, b) => o[a].clone().add(o[b]).multiplyScalar(0.5);
    const rot = (f) => f(x).multiply(f(rest).invert());
    const Dp = rot((o) => basis(sub(o, 'hipL', 'hipR'), o.mid.clone().sub(mid(o, 'hipL', 'hipR')))), Dc = rot((o) => basis(sub(o, 'shL', 'shR'), sub(o, 'neck', 'mid')));
    const D = rig.D, n = pose.n; const set = (k, q) => { const p = rig.parent[k]; n[k].copy(q); if (p >= 0) n[k].premultiply(D[p].clone().invert()); D[k].copy(q); };
    for (let k = 0; k < rig.N; k++) { const p = rig.parent[k]; if (p >= 0) D[k].multiplyQuaternions(D[p], n[k]); }
    set(idx.hips, Dp); set(idx.spine, Dp.clone().slerp(Dc, 0.35)); set(idx.spine1, Dp.clone().slerp(Dc, 0.8)); set(idx.spine2, Dc);
    const hd = sub(x, 'head', 'neck').normalize(), hr = sub(rest, 'head', 'neck').normalize(); const Dh = new T.Quaternion().setFromUnitVectors(hr.clone().applyQuaternion(Dc), hd).multiply(Dc);
    set(idx.neck, Dc.clone().slerp(Dh, 0.5)); set(idx.head, Dh);
    const limb = (s, r, m, e, U, L, E, base, axis, relax) => {
      const a = sub(x, m, r).normalize(), b = sub(x, e, m).normalize(), a0 = sub(rest, m, r).normalize(), b0 = sub(rest, e, m).normalize(), ax0 = axis.clone().addScaledVector(a0, -axis.dot(a0)).normalize();
      let q = new T.Quaternion().setFromUnitVectors(a0.clone().applyQuaternion(base), a).multiply(base); const hinge = new T.Vector3().crossVectors(a, b), bend = hinge.length();
      if (bend > 0.05) { hinge.normalize(); const cur = ax0.clone().applyQuaternion(q); const sg = cur.dot(hinge) < -0.3 ? 0 : 1; const w = sg * Math.min(1, (bend - 0.05) / 0.3); const q2 = new T.Quaternion().setFromUnitVectors(cur, hinge).multiply(q); q = q.clone().slerp(q2, w); q = new T.Quaternion().setFromUnitVectors(a0.clone().applyQuaternion(q), a).multiply(q); }
      set(idx[U + s], q); const ql = new T.Quaternion().setFromUnitVectors(b0.clone().applyQuaternion(q), b).multiply(q); set(idx[L + s], ql); set(idx[E + s], ql.clone().multiply(relax));
    };
    const I = new T.Quaternion(), pt = new T.Quaternion().setFromAxisAngle(new T.Vector3(1, 0, 0), 0.45);
    for (const s of ['L', 'R']) { n[idx['clavicle' + s]].identity(); D[idx['clavicle' + s]].copy(Dc);
      const arm = sub(rest, 'el' + s, 'sh' + s).cross(new T.Vector3(0, 0, 1)); limb(s, 'sh' + s, 'el' + s, 'ha' + s, 'upperArm', 'foreArm', 'hand', Dc, arm, I);
      limb(s, 'hip' + s, 'kn' + s, 'fo' + s, 'thigh', 'calf', 'foot', Dp, new T.Vector3(1, 0, 0), pt); n[idx['toe' + s]].identity(); }
    pose.hips.copy(mid(x, 'hipL', 'hipR')).sub(mid(rest, 'hipL', 'hipR').sub(rig.restP[idx.hips]).applyQuaternion(Dp));
    return pose;
  }
}
