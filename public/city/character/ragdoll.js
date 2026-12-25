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
      range('hip' + s, 'sh' + s, L('hipL', 'shL') * 0.72, L('hipL', 'shL') * 1.06); this['side' + s] = this.con.at(-1); this.sideLen = L('hipL', 'shL'); range('hip' + s, 'sh' + o, L('hipL', 'shR') * 0.76, L('hipL', 'shR') * 1.05);
      range('head', 'sh' + s, L('head', 'shL') * 0.72, L('head', 'shL') * 1.2);
      const la = L('shL', 'elL') + L('elL', 'haL'), ll = L('hipL', 'knL') + L('knL', 'foL');
      range('sh' + s, 'ha' + s, la * 0.34, la); this['arm' + s] = this.con.at(-1); this['len' + s] = la; range('hip' + s, 'fo' + s, ll * 0.38, ll * 0.995); this['leg' + s] = this.con.at(-1); this.legLen = ll;
      range('kn' + s, 'mid', 0.3, 9); range('kn' + s, 'neck', 0.42, 9); range('el' + s, 'mid', 0.2, 9); range('ha' + s, 'mid', 0.17, 9); range('ha' + s, 'neck', 0.17, 9);
      range('kn' + s, 'hip' + o, 0.36, L('knL', 'hipR') * 1.12);
    }
    range('knL', 'knR', 0.13, 0.95); range('foL', 'foR', 0.12, 1.5); range('head', 'mid', L('head', 'mid') * 0.85, 9);
    this.acc = 0; this.still = 0; this.time = 0;
  }
  // joints `P` in world space; vel(joint, worldPos) -> starting velocity
  // muscle: how the body still works while it falls (seconds, 0..1). legs [left, right]: how long each one carries weight before it gives way;
  // core: how long the back stays straight; brace: 1 puts the hands out against the ground and keeps the head off it; clutch: where a hand goes ('torso', 'head' ...)
  start(P, headPos, vel, muscle = null) {
    this.m = { legs: [0, 0], core: 0, brace: 0, clutch: null, ...muscle }; this.stance = {}; for (const s of ['L', 'R']) this.stance[s] = P[this.rig.idx['thigh' + s]].distanceTo(P[this.rig.idx['foot' + s]]);
    for (const j of J) { const q = this.p[j]; q.x.copy(j === 'head' ? headPos : P[this.rig.idx[BONE[j]]]); q.o.copy(q.x).addScaledVector(vel(j, q.x), -1 / 240); q.hitV = 0; q.seen = [P[0].x, P[0].z]; }
    this.active = true; this.acc = this.still = this.time = 0; this.impacts = [];
  }
  step(dt, cars) {
    this.time += dt; this.acc = Math.min(this.acc + dt, 0.06); const h = 1 / 240, D = new this.T.Vector3(), g = 9.81 * h * h;
    // the ground is looked up once per frame, which is plenty at this scale
    for (const q of this.list) { q.g = this.city?.heightAt?.(q.x.x, q.x.z, q.x.y) ?? 0; }
    let first = true; this.tense(dt);
    while (this.acc >= h) { this.acc -= h; const back = this.acc; // cars are given at the end of the frame
      const M = (this._mean ??= new this.T.Vector3()).set(0, 0, 0), jerk = this.time > 0.6 ? 4.5 * h : 1e9; for (const q of this.list) M.add(q.x).sub(q.o); M.multiplyScalar(1 / this.list.length); // once the blow is over, a limb caught in an odd bend straightens without a jerk
      for (const q of this.list) { D.copy(q.x).sub(q.o).sub(M); const l = D.length(); if (l > jerk) D.multiplyScalar(jerk / l); D.add(M).multiplyScalar(0.9994); q.o.copy(q.x); q.x.add(D); q.x.y -= g; }
      this.act(h);
      for (let it = 0; it < 6; it++) { this.solve(D); if (it % 2) this.hinges(); }
      for (const q of this.list) this.touch(q, h, cars, back, first);
      first = false;
    }
    let e = 0; for (const q of this.list) e += q.x.distanceToSquared(q.o) / (h * h); e = Math.sqrt(e / this.list.length); this.energy = e;
    this.still = e < 0.35 ? this.still + dt : 0; return this;
  }
  // once a frame: how strong everything still is, and where the hands want to go
  tense(dt) {
    const t = this.time, m = this.m, p = this.p, T = this.T, ease = (a, b, v) => { const u = Math.min(1, Math.max(0, (v - a) / (b - a))); return u * u * (3 - 2 * u); };
    const low = (p.hipL.x.y + p.hipR.x.y) / 2 - p.mid.g, V = (this._t ??= Array.from({ length: 6 }, () => new T.Vector3())); this.pull = this.pull || {};
    for (const [i, s] of ['L', 'R'].entries()) { const hold = m.legs[i] > 0 ? 1 - ease(m.legs[i] * 0.45, m.legs[i], t) : 0; const rest = low < 0.3 ? 0.26 * ease(0.9, 2.2, t) : 0; // a leg folds little by little; on the ground it slides out again as far as it likes to lie
      this['leg' + s][2] = Math.max(this.legLen * 0.38, (rest ? this.legLen : Math.min(this.stance[s], this.legLen * 0.97)) * (0.4 + 0.58 * Math.max(hold, rest * 2))); this['side' + s][2] = this.sideLen * (0.72 + 0.24 * (m.core > 0 ? 1 - ease(m.core * 0.5, m.core, t) : 0)); }
    // the way of the fall
    const [f, side, chest, a, vel, up] = V; vel.copy(p.neck.x).sub(p.neck.o).multiplyScalar(240); side.copy(p.shL.x).sub(p.shR.x).normalize(); up.copy(p.neck.x).sub(p.mid.x).normalize(); f.crossVectors(side, up).normalize();
    const h = p.neck.x.y - p.neck.g, sp = Math.hypot(vel.x, vel.z), fast = Math.min(1, Math.max(0, -vel.y / 1.2) + sp * 0.12), b = m.brace * ease(0.06, 0.2, t) * (1 - ease(1.1, 1.8, t)) * Math.min(1, fast + (low < 0.55 ? 0.5 : 0));
    this.k = { arm: 0, hand: {} };
    for (const s of ['L', 'R']) { const w = s === 'L' ? 1 : -1, q = (this.pull[s] ??= { at: new T.Vector3(), k: 0 }); q.k = 0; this['arm' + s][2] = this['len' + s] * (0.34 + 0.3 * b);
      if (b > 0.02) { // towards the ground, ahead of the falling chest
        q.at.copy(p['sh' + s].x).addScaledVector(side, 0.16 * w); if (sp > 0.1) { q.at.x += vel.x / sp * Math.min(0.42, 0.18 + sp * 0.1); q.at.z += vel.z / sp * Math.min(0.42, 0.18 + sp * 0.1); } q.at.y = Math.max(p['ha' + s].g + 0.05, p['sh' + s].x.y - this['len' + s] * 0.88); q.k = 0.022 * b; }
      else if (m.clutch && t < 0.75 && (m.hand || 'R') === s && h > 0.35) { a.copy(m.clutch === 'head' ? p.head.x : p.mid.x); if (m.clutch !== 'head') a.lerp(p.neck.x, 0.35); q.at.copy(a).addScaledVector(f, 0.2).addScaledVector(side, 0.04 * w); q.k = 0.014 * (1 - ease(0.35, 0.75, t)); } }
    // the head: kept in line by the neck, and away from the ground by whoever is awake
    this.neck = { k: 0.004 + 0.02 * Math.max(m.brace * (t < 2.5 ? 1 : 0), m.core > 0 ? 1 - ease(m.core * 0.5, m.core * 1.3, t) : 0), at: this._n ??= new T.Vector3() }; this.neck.at.copy(up).multiplyScalar(0.2).addScaledVector(f, m.brace && f.y < -0.2 ? -0.05 : 0.045); if (m.brace && t < 2.5) this.neck.at.y += 0.06;
  }
  // every small step: muscles move a joint and the body it hangs on against each other, so nothing is pushed out of nowhere
  act(h) {
    const p = this.p, D = (this._a ??= new this.T.Vector3()), go = (q, by, at, k, damp) => { D.copy(at).sub(q.x); const l = D.length(); if (l > 0.35) D.multiplyScalar(0.35 / l); D.multiplyScalar(k); q.x.add(D); q.o.addScaledVector(D, damp); const r = q.w ? by.w / q.w : 0; by.x.addScaledVector(D, -r); by.o.addScaledVector(D, -r * damp); };
    for (const s of ['L', 'R']) { const q = this.pull?.[s]; if (q?.k > 0) go(p['ha' + s], p['sh' + s], q.at, q.k, 0.75); }
    if (this.neck) go(p.head, p.neck, (this._h ??= new this.T.Vector3()).copy(p.neck.x).add(this.neck.at), this.neck.k, 0.8);
    // nobody stays on their knees with the face on the ground: without strength the hips tip over to a side, and the knees slide away from under them
    const low = (p.hipL.x.y + p.hipR.x.y) / 2 - p.mid.g; if (this.time > 0.5 && !this.m.brace && low > 0.2 && p.neck.x.y - p.neck.g < 0.6) {
      let x = p.hipL.x.x - p.hipR.x.x, z = p.hipL.x.z - p.hipR.x.z; const l = Math.hypot(x, z) || 1; x /= l; z /= l; const e = (a) => p.hipL.x[a] + p.hipR.x[a] - (p.knL.x[a] + p.knR.x[a] + p.foL.x[a] + p.foR.x[a]) / 2; if (e('x') * x + e('z') * z < 0) { x = -x; z = -z; }
      const t = Math.min(1, Math.max(0, (low - 0.2) / 0.08)), k = t * t * (3 - 2 * t) * Math.min(3, 1 + this.time * 0.7) * h * h; for (const j of ['hipL', 'hipR', 'mid']) { p[j].x.x += x * 6 * k; p[j].x.z += z * 6 * k; }
      for (const s of ['L', 'R']) { const bx = p['kn' + s].x.x - p.neck.x.x, bz = p['kn' + s].x.z - p.neck.x.z, b = Math.hypot(bx, bz) || 1; for (const j of ['kn', 'fo']) { p[j + s].x.x += bx / b * 9 * k; p[j + s].x.z += bz / b * 9 * k; } } }
    // a body lying on the ground is not a ball: what little is left of the swing dies out
    for (const q of this.list) if (q.x.y - q.r - q.g < 0.03) { const e = 0.012; q.o.x += (q.x.x - q.o.x) * e; q.o.z += (q.x.z - q.o.z) * e; }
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
    for (const s of ['L', 'R']) { const a = p['hip' + s], b = p['kn' + s], x = (b.x.x - a.x.x) * F.x + (b.x.y - a.x.y) * F.y + (b.x.z - a.x.z) * F.z, need = -0.13 - x; if (need > 0) { const k = need * 0.4 / (a.w + b.w); b.x.addScaledVector(F, k * b.w); a.x.addScaledVector(F, -k * a.w); } } // a thigh goes back only so far
    X.copy(p.shL.x).sub(p.shR.x); U.copy(p.neck.x).sub(p.mid.x); F.crossVectors(X, U).normalize();
    for (const s of ['L', 'R']) side('sh' + s, 'el' + s, 'ha' + s, -1, -0.09);
  }
  touch(q, h, cars, back, first) {
    const gap = q.x.y - q.r - q.g;
    if (gap < 0) { const vn = (q.o.y - q.x.y) / h; if (vn > q.hitV) q.hitV = vn; if (vn > 3) this.impacts.push({ j: q.j, v: vn, pos: q.x.clone(), kind: 'ground' });
      q.x.y -= gap; const tx = q.x.x - q.o.x, tz = q.x.z - q.o.z, t = Math.hypot(tx, tz) || 1e-9, f = Math.min(1, (0.75 * (-gap) + 0.00006) / t); q.x.x -= tx * f; q.x.z -= tz * f; q.o.y = q.x.y - Math.min(0, 0) - (vn > 1.5 ? -vn * h * -0.12 : 0); }
    if (first && this.city?.crosses) { if (this.city.crosses(q.seen, [q.x.x, q.x.z], q.x.y)) { q.x.x = q.o.x = q.seen[0]; q.x.z = q.o.z = q.seen[1]; } /* too fast for the wall */ q.seen[0] = q.x.x; q.seen[1] = q.x.z; }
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
      if (bend > 0.05) { hinge.normalize(); const cur = ax0.clone().applyQuaternion(q); const e = Math.min(1, Math.max(0, (cur.dot(hinge) + 0.6) / 0.8)), w = e * e * (3 - 2 * e) * Math.min(1, (bend - 0.05) / 0.3); /* little by little, or the foot would flip over */ const q2 = new T.Quaternion().setFromUnitVectors(cur, hinge).multiply(q); q = q.clone().slerp(q2, w); q = new T.Quaternion().setFromUnitVectors(a0.clone().applyQuaternion(q), a).multiply(q); }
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
