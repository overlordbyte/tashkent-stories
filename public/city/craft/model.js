// The helicopter, the propeller plane, the boat, the canopy, pads, runways and jetties, made of a few bent sheets, tubes and boxes; colours are in the corners of the triangles, so that each needs few materials.
// x to the left, y up, z ahead; the origin of the helicopter and the plane is on the ground between their skids or wheels, the boat's on the water in the middle.
const TAU = Math.PI * 2, WHITE = [0.78, 0.8, 0.8], BLUE = [0.012, 0.13, 0.33], AMBER = [0.85, 0.42, 0.03], DARK = [0.018, 0.019, 0.021], GREY = [0.2, 0.21, 0.22], STEEL = [0.45, 0.46, 0.47], LEATHER = [0.16, 0.075, 0.035], WOOD = [0.23, 0.13, 0.065], LINE = [0.62, 0.62, 0.6], PANEL = [0.05, 0.053, 0.058], TEAL = [0.01, 0.2, 0.19];
const clamp = (v, a, b) => (v < a ? a : v > b ? b : v), dim = (c, k) => c.map((v) => v * k);
// rotor: reach and middle; floor under the feet of the pilot, who sits on the right; what the hands hold; where the outboard engine meets the water
export const ROTOR = [4.4, [0, 2.86, 0]], TAIL = [0.72, [0.24, 2, -4.62]], SEAT = [-0.4, 0.74, 0.62], STICK = [-0.4, 1.32, 1.08], LEVER = [-0.06, 1.2, 0.78], HELM = [-0.36, 0.22, -0.35], WHEEL = [-0.36, 0.98, 0.18], SCREW = [0, 0, -2.75];
// the plane: reach and middle of its propeller, floor under the pilot, who sits on the left, the wheel in the hands and the throttle
export const PROP = [0.96, [0, 1.26, 2.84]], CHAIR = [0.29, 0.76, 0.18], YOKE = [0.29, 1.42, 0.86], GAS = [0, 1.3, 0.98];

export function createModels(T) {
  const V = (x = 0, y = 0, z = 0) => new T.Vector3(x, y, z), X = V(1), Y = V(0, 1), Z = V(0, 0, 1), I = new T.Quaternion(), rx = (a) => new T.Quaternion().setFromAxisAngle(X, a), ry = (a) => new T.Quaternion().setFromAxisAngle(Y, a);
  class Clay {
    constructor() { this.p = []; this.n = []; this.c = []; this.i = []; this.m = null; }
    corner(p, n, c, a = 1) { const l = n.length() || 1; if (this.m) { p = p.clone().applyMatrix4(this.m); n = n.clone().transformDirection(this.m); this.n.push(n.x, n.y, n.z); } else this.n.push(n.x / l, n.y / l, n.z / l); this.p.push(p.x, p.y, p.z); this.c.push(c[0], c[1], c[2], a); return this.p.length / 3 - 1; }
    quad(q, c, a = 1) { const n = q[2].clone().sub(q[0]).cross(q[3].clone().sub(q[1])), k = q.map((p) => this.corner(p, n, c, a)); this.i.push(k[0], k[1], k[2], k[0], k[2], k[3]); }
    /** A box with its middle at m, turned, h half its size */
    slab(m, turn, h, c) { m = V(...m); h = V(...h); for (const [a, b, n] of [[X, Y, Z], [Y, Z, X], [Z, X, Y]]) for (const s of [1, -1]) { const at = (u, v) => V().addScaledVector(a, u * s).addScaledVector(b, v).addScaledVector(n, s).multiply(h).applyQuaternion(turn).add(m); this.quad([at(-1, -1), at(1, -1), at(1, 1), at(-1, 1)], c); } }
    tube(path, r, c, sides) {
      path = path.map((p) => (p.isVector3 ? p : V(...p))); const first = this.p.length / 3, L = path.length, way = (k) => path[Math.min(k + 1, L - 1)].clone().sub(path[Math.max(k - 1, 0)]).normalize();
      path.forEach((p, k) => { const d = way(k), a = d.clone().cross(Math.abs(d.y) > 0.9 ? X : Y).normalize(), b = d.clone().cross(a); for (let s = 0; s <= sides; s++) { const t = s / sides * TAU, n = a.clone().multiplyScalar(Math.cos(t)).addScaledVector(b, Math.sin(t)); this.corner(p.clone().addScaledVector(n, r), n, c); } });
      const w = sides + 1; for (let k = 0; k < L - 1; k++) for (let s = 0; s < sides; s++) { const o = first + k * w + s; this.i.push(o, o + 1, o + w, o + 1, o + w + 1, o + w); }
      for (const [k, s] of [[0, -1], [L - 1, 1]]) { const m = this.corner(path[k], way(k).multiplyScalar(s), c); for (let j = 0; j < sides; j++) { const o = first + k * w + j; s > 0 ? this.i.push(m, o, o + 1) : this.i.push(m, o + 1, o); } }
    }
    /** A flat ring, alpha inside and outside; streaks make it brighter in places */
    ring(m, axis, r, alpha, c, streaks = 0) {
      const a = (Math.abs(axis.y) > 0.9 ? Z : Y).clone().cross(axis).normalize(), b = axis.clone().cross(a), N = 72, first = this.p.length / 3;
      for (let k = 0; k <= N; k++) { const t = k / N * TAU, s = streaks ? 0.55 + 0.9 * (0.5 + 0.5 * Math.cos(t * streaks)) ** 3 : 1; for (let j = 0; j < 2; j++) this.corner(V(...m).addScaledVector(a, Math.cos(t) * r[j]).addScaledVector(b, Math.sin(t) * r[j]), axis, c, alpha[j] * s); }
      for (let k = 0; k < N; k++) { const o = first + k * 2; this.i.push(o, o + 1, o + 2, o + 1, o + 3, o + 2); }
    }
    get triangles() { return this.i.length / 3; }
    mesh() { const g = new T.BufferGeometry(); g.setAttribute('position', new T.Float32BufferAttribute(this.p, 3)); g.setAttribute('normal', new T.Float32BufferAttribute(this.n, 3)); g.setAttribute('color', new T.Float32BufferAttribute(this.c, 4)); g.setIndex(this.i); g.computeBoundingSphere(); return g; }
  }
  const NAMES = ['paint', 'dull', 'glass', 'lamps', 'blink', 'spin', 'tail', 'disc', 'blur'], parts = () => Object.fromEntries(NAMES.map((n) => [n, new Clay()])); // paint shines, dull does not, lamps shine by themselves, spin and tail turn around their own middle, disc and blur are what is seen of them when they are fast

  // Sections of the hull from the tail to the nose: z, height of the middle, half width, half height above and below it
  const HULL = [[-4.75, 1.98, 0.09, 0.1, 0.1], [-3.6, 1.88, 0.13, 0.14, 0.14], [-2.4, 1.76, 0.2, 0.21, 0.22], [-1.75, 1.66, 0.36, 0.36, 0.42], [-1.15, 1.54, 0.64, 0.6, 0.72], [-0.5, 1.46, 0.82, 0.8, 0.86], [0.2, 1.42, 0.87, 0.88, 0.88], [0.85, 1.36, 0.86, 0.88, 0.84], [1.4, 1.26, 0.78, 0.76, 0.74], [1.85, 1.14, 0.62, 0.55, 0.58], [2.2, 1.03, 0.38, 0.32, 0.38], [2.42, 0.98, 0.04, 0.04, 0.05]];
  function skin(z, SKIN = HULL) {
    let i = 0; while (i < SKIN.length - 2 && SKIN[i + 1][0] <= z) i++; const at = (k) => SKIN[clamp(i + k, 0, SKIN.length - 1)], a = at(-1), b = at(0), c = at(1), d = at(2), u = clamp((z - b[0]) / (c[0] - b[0]), 0, 1), h = c[0] - b[0], u2 = u * u, u3 = u2 * u;
    return [1, 2, 3, 4].map((k) => { const slope = (p, q) => (q[0] > p[0] ? (q[k] - p[k]) / (q[0] - p[0]) : 0); return (2 * u3 - 3 * u2 + 1) * b[k] + (u3 - 2 * u2 + u) * h * slope(a, c) + (3 * u2 - 2 * u3) * c[k] + (u3 - u2) * h * slope(b, d); }); }
  const soft = (v, k = 0.82) => Math.sign(v) * Math.abs(v) ** k; // a little squarer than an egg
  const onSkin = (z, t, S, k) => { const [y, w, up, down] = skin(z, S), s = Math.sin(t), c = Math.cos(t); return V(soft(s, k) * w, y + soft(c, k) * (c > 0 ? up : down), z); }; // t: 0 on the top, half a turn at the bottom, over the left side

  function heli() {
    const o = parts(), ROUND = 40, within = (v, a, b) => v >= a && v < b, zs = Array.from({ length: 13 }, (_, k) => -4.75 + k * 0.25); // the windows are left out of the paint and put into the glass
    zs.push(-1.6, -1.45, -1.3, -1.15, -1, -0.85, -0.7, -0.55, -0.4, -0.25, -0.1, 0.05, 0.12, 0.25, 0.4, 0.55, 0.7, 0.85, 1, 1.08, 1.16, 1.3, 1.45, 1.6, 1.75, 1.9, 2, 2.1, 2.2, 2.3, 2.37, 2.42);
    for (let k = 0; k < zs.length - 1; k++) for (let r = 0; r < ROUND; r++) {
      const z0 = zs[k], z1 = zs[k + 1], t0 = r / ROUND * TAU, t1 = (r + 1) / ROUND * TAU, mid = (z0 + z1) / 2, m = (t0 + t1) / 2, off = Math.min(m, TAU - m) * 180 / Math.PI, side = within(off, 30, 100);
      const glass = (side && within(mid, -0.7, 0.05)) || (side && within(mid, 0.12, 1.08)) || (within(off, 9, mid > 1.75 ? 84 : 108) && within(mid, 1.16, 2.1)) || (off < 27 && off > 9 && within(mid, 0.4, 1)), y = onSkin(mid, m).y;
      const c = Math.abs(y - 1.17 - (mid - 1) * -0.03) < 0.05 && mid > -1.6 ? AMBER : (y < 1.2 && mid > -1.7) || mid < -3.9 || within(mid, -2.75, -2.5) ? BLUE : WHITE, to = glass ? o.glass : o.paint, box = [[z0, t0], [z1, t0], [z1, t1], [z0, t1]];
      const q = box.map(([z, t]) => { const p = onSkin(z, t), n = onSkin(Math.min(z + 0.02, 2.42), t).sub(onSkin(Math.max(z - 0.02, -4.75), t)).cross(onSkin(z, t + 0.03).sub(onSkin(z, t - 0.03))); if (n.dot(p.clone().sub(V(0, skin(z)[0], z))) < 0) n.negate(); return to.corner(p, n, glass ? [0.03, 0.045, 0.05] : c, glass ? 0.3 : 1); }); to.i.push(q[0], q[1], q[2], q[0], q[2], q[3]);
      if (!glass && mid > -0.9) { const w = box.map(([z, t]) => { const m = V(0, skin(z)[0], z); return onSkin(z, t).sub(m).multiplyScalar(0.975).add(m); }), n = w[2].clone().sub(w[0]).cross(w[3].clone().sub(w[1])); o.dull.quad(n.dot(w[0].clone().sub(V(0, skin(mid)[0], mid))) > 0 ? w.reverse() : w, [0.1, 0.104, 0.112]); } // the lining, as the pilot sees it
    }
    // engine housing, mast, exhaust
    const hump = [[-2, 0.05, 2], [-1.7, 0.27, 2.2], [-1, 0.36, 2.44], [-0.2, 0.36, 2.52], [0.25, 0.28, 2.46], [0.5, 0.05, 2.26]];
    for (let k = 0; k < 5; k++) for (const [x0, x1, a, b] of [[-1, 1, 0, 0], [1, 1.15, 0, 1], [-1.15, -1, 1, 0]]) { const p = (s, x, low) => V(x * s[1], s[2] - low * 0.55, s[0]); o.paint.quad([p(hump[k], x0, a), p(hump[k + 1], x0, a), p(hump[k + 1], x1, b), p(hump[k], x1, b)], a + b > 0 ? BLUE : WHITE); }
    for (const s of [1, -1]) { o.dull.slab([s * 0.4, 2.2, 0.12], ry(s * 0.1), [0.02, 0.09, 0.2], DARK); o.dull.tube([[s * 0.2, 2.2, -1.5], [s * 0.24, 2.34, -1.95]], 0.085, GREY, 10); }
    o.dull.tube([[0, 2.35, 0], [0, ROTOR[1][1] - 0.08, 0]], 0.075, STEEL, 12);
    // fins
    o.paint.slab([0, 2.42, -4.72], rx(-0.45), [0.03, 0.56, 0.2], BLUE); o.paint.slab([0, 1.6, -4.66], rx(0.4), [0.025, 0.36, 0.14], WHITE); o.paint.slab([0, 1.88, -3.55], I, [0.95, 0.022, 0.19], WHITE);
    for (const s of [1, -1]) o.paint.slab([s * 0.95, 1.95, -3.6], I, [0.02, 0.26, 0.21], AMBER);
    o.dull.tube([[0, 2, -4.62], [TAIL[1][0] + 0.04, 2, -4.62]], 0.05, STEEL, 8); o.dull.tube([[0, 1.32, -4.55], [0, 1.18, -4.8], [0, 1.2, -5]], 0.018, STEEL, 6);
    // skids
    for (const s of [1, -1]) { o.dull.tube([[s * 0.98, 0.05, -1.35], [s * 0.98, 0.045, 1.35], [s * 0.98, 0.09, 1.62], [s * 0.98, 0.24, 1.86]], 0.045, GREY, 10); for (const z of [-0.75, 0.95]) o.dull.tube([[s * 0.98, 0.06, z], [s * 0.86, 0.36, z], [s * 0.62, 0.56, z], [0, 0.62, z]], 0.036, GREY, 8); o.dull.slab([s * 0.94, 0.4, 0.4], I, [0.09, 0.012, 0.35], DARK); }
    // inside: floor, seats, panel, sticks
    o.dull.slab([0, 0.7, 0.35], I, [0.62, 0.03, 1.15], GREY);
    for (const [x, z] of [[-0.4, 0.42], [0.4, 0.42], [-0.4, -0.52], [0.4, -0.52]]) { o.dull.slab([x, 0.96, z], I, [0.23, 0.17, 0.23], DARK); o.dull.slab([x, 1.15, z], I, [0.24, 0.045, 0.25], LEATHER); o.dull.slab([x, 1.5, z - 0.29], rx(-0.13), [0.22, 0.36, 0.045], LEATHER); }
    o.dull.slab([-0.12, 1.46, 1.56], rx(0.35), [0.34, 0.19, 0.07], PANEL); o.dull.slab([-0.12, 1.655, 1.6], rx(0.2), [0.36, 0.014, 0.11], DARK); o.dull.slab([-0.08, 1.06, 1.6], I, [0.14, 0.32, 0.14], DARK);
    const face = rx(0.35), on = (x, y, z) => V(x, y, z).applyQuaternion(face).add(V(-0.12, 1.46, 1.56)); for (let k = 0; k < 6; k++) dial(o.dull, on(((k % 3) - 1) * 0.2, 0.085 - (k / 3 | 0) * 0.17, -0.072), face, 0.074, 0.7 + k * 1.3);
    for (let k = 0; k < 6; k++) o.lamps.slab(on(-0.26 + k * 0.104, -0.002, -0.072).toArray(), face, [0.034, 0.008, 0.006], [0.08, 0.22, 0.2]);
    for (const s of [0.4, -0.4]) o.dull.tube([[s, 0.72, 1.16], [s, 1.1, 1.13], [s, 1.34, 1.08]], 0.014, STEEL, 6); o.dull.tube([[-0.06, 0.95, 0.5], LEVER], 0.016, STEEL, 6);
    // lamps: red on the left, green on the right, white ahead, and the one that blinks
    o.lamps.slab([0.98, 2, -3.4], I, [0.035, 0.035, 0.035], [1, 0.05, 0.03]); o.lamps.slab([-0.98, 2, -3.4], I, [0.035, 0.035, 0.035], [0.04, 0.9, 0.25]); o.lamps.slab([0, 0.62, 2.12], rx(0.6), [0.11, 0.05, 0.05], [1, 0.95, 0.85]);
    o.blink.slab([0, 3, -4.95], I, [0.06, 0.06, 0.06], [1, 0.08, 0.05]); o.blink.slab([0, 0.53, -0.1], I, [0.07, 0.03, 0.07], [1, 0.08, 0.05]);
    // rotors, around their own middle
    o.spin.tube([[0, -0.1, 0], [0, 0.1, 0]], 0.13, STEEL, 12);
    for (let k = 0; k < 3; k++) { const turn = ry(k / 3 * TAU); o.spin.slab(V(0, 0.02, 0.4).applyQuaternion(turn).toArray(), turn, [0.05, 0.03, 0.34], GREY);
      for (const [from, to, c] of [[0.6, 2.4, DARK], [2.4, 4.1, DARK], [4.1, ROTOR[0], AMBER]]) for (const s of [0.014, -0.014]) { const p = (x, r) => V(0.135 * x, -0.006 * r * r + s + x * 0.02, r).applyQuaternion(turn); o.spin.quad(s > 0 ? [p(-1, from), p(-1, to), p(1, to), p(1, from)] : [p(1, from), p(1, to), p(-1, to), p(-1, from)], c); } }
    o.disc.ring([0, 0, 0], Y, [0.35, 4.1], [0.2, 0.17], DARK, 3); o.disc.ring([0, 0, 0], Y, [4.1, ROTOR[0]], [0.17, 0.2], AMBER);
    for (let k = 0; k < 2; k++) o.tail.slab([0, 0, 0], rx(k * Math.PI / 2), [0.012, TAIL[0], 0.05], DARK); o.blur.ring([0, 0, 0], X, [0.06, TAIL[0]], [0.22, 0.24], DARK, 2); return o;
  }

  /** An instrument on a panel whose face looks back along -z of `turn`: a light ring, a dark face, a hand */
  function dial(o, m, turn, r, a) { const at = (x, y, z) => V(x, y, z).applyQuaternion(turn).add(m), N = 14, disc = (r0, z, c) => { const n = V(0, 0, -1).applyQuaternion(turn), k = o.corner(at(0, 0, z), n, c), f = k + 1; for (let i = 0; i <= N; i++) o.corner(at(Math.cos(i / N * TAU) * r0, Math.sin(i / N * TAU) * r0, z), n, c); for (let i = 0; i < N; i++) o.i.push(k, f + i + 1, f + i); };
    disc(r, -0.004, STEEL); disc(r * 0.86, -0.006, DARK); const s = Math.sin(a), c = Math.cos(a), w = r * 0.09, P = (u, v) => at(s * u + c * v, c * u - s * v, -0.009); o.quad([P(-r * 0.2, -w), P(-r * 0.2, w), P(r * 0.75, w), P(r * 0.75, -w)], AMBER); for (let i = 0; i < 6; i++) { const b = i * 0.9 - 2.25, x = Math.sin(b), y = Math.cos(b), q = (u, v) => at(x * u + y * v, y * u - x * v, -0.008); o.quad([q(r * 0.62, -w * 0.7), q(r * 0.62, w * 0.7), q(r * 0.8, w * 0.7), q(r * 0.8, -w * 0.7)], WHITE); } }

  /** A plane for four with its wing on top. Sections of the body from the tail to the nose as above */
  const BODY = [[-5, 1.64, 0.05, 0.1, 0.1], [-3.6, 1.54, 0.17, 0.2, 0.22], [-2.2, 1.43, 0.36, 0.38, 0.42], [-1.2, 1.36, 0.56, 0.68, 0.6], [-0.4, 1.34, 0.62, 0.86, 0.64], [0.6, 1.34, 0.62, 0.87, 0.64], [1.1, 1.32, 0.59, 0.56, 0.62], [1.5, 1.28, 0.54, 0.34, 0.56], [2.2, 1.26, 0.45, 0.31, 0.44], [2.6, 1.26, 0.31, 0.24, 0.3], [2.72, 1.26, 0.12, 0.1, 0.12]];
  function plane() {
    const o = parts(), ROUND = 32, K = 0.66, within = (v, a, b) => v >= a && v < b, zs = [-5, -4.6, -4.2, -3.8, -3.4, -3, -2.6, -2.2, -1.9, -1.6, -1.35, -1.12, -0.9, -0.6, -0.32, -0.2, 0.1, 0.4, 0.66, 0.74, 0.86, 1, 1.14, 1.28, 1.42, 1.5, 1.7, 1.9, 2.1, 2.3, 2.45, 2.6, 2.67, 2.72];
    for (let k = 0; k < zs.length - 1; k++) for (let r = 0; r < ROUND; r++) {
      const z0 = zs[k], z1 = zs[k + 1], t0 = r / ROUND * TAU, t1 = (r + 1) / ROUND * TAU, mid = (z0 + z1) / 2, m = (t0 + t1) / 2, off = Math.min(m, TAU - m) * 180 / Math.PI, y = onSkin(mid, m, BODY, K).y;
      const glass = (within(off, 22, 84) && (within(mid, -1.12, -0.32) || within(mid, -0.2, 0.66))) || (off < 72 && within(mid, 0.74, 1.42)), line = 1.24 + Math.max(0, -mid) * 0.05, c = Math.abs(y - line) < 0.055 ? AMBER : y < line || mid < -4.2 ? TEAL : WHITE, to = glass ? o.glass : o.paint, box = [[z0, t0], [z1, t0], [z1, t1], [z0, t1]];
      const q = box.map(([z, t]) => { const p = onSkin(z, t, BODY, K), n = onSkin(Math.min(z + 0.02, 2.72), t, BODY, K).sub(onSkin(Math.max(z - 0.02, -5), t, BODY, K)).cross(onSkin(z, t + 0.03, BODY, K).sub(onSkin(z, t - 0.03, BODY, K))); if (n.dot(p.clone().sub(V(0, skin(z, BODY)[0], z))) < 0) n.negate(); return to.corner(p, n, glass ? [0.03, 0.045, 0.05] : c, glass ? 0.26 : 1); }); to.i.push(q[0], q[1], q[2], q[0], q[2], q[3]);
      if (!glass && within(mid, -1.6, 1.5)) { const w = box.map(([z, t]) => { const m = V(0, skin(z, BODY)[0], z); return onSkin(z, t, BODY, K).sub(m).multiplyScalar(0.97).add(m); }), n = w[2].clone().sub(w[0]).cross(w[3].clone().sub(w[1])); o.dull.quad(n.dot(w[0].clone().sub(V(0, skin(mid, BODY)[0], mid))) > 0 ? w.reverse() : w, [0.16, 0.155, 0.145]); }
    }
    // wings, tail and fin: one outline of a wing, drawn out from a to b. at: its front edge, chord, thickness
    const FOIL = [[0, 0], [0.08, 0.055], [0.3, 0.085], [0.65, 0.055], [1, 0], [0.6, -0.022], [0.1, -0.03]];
    const wing = (rows, up, colours) => { for (let k = 0; k < rows.length - 1; k++) for (let j = 0; j < 7; j++) { const [a, b] = [rows[k], rows[k + 1]], P = (s, i) => V(...s.at).addScaledVector(up, FOIL[i % 7][1] * s.chord).add(V(0, 0, -FOIL[i % 7][0] * s.chord)), q = [P(a, j), P(b, j), P(b, j + 1), P(a, j + 1)], n = q[2].clone().sub(q[0]).cross(q[3].clone().sub(q[1])), mid = q[0].clone().add(q[2]).multiplyScalar(0.5).sub(V(...a.at).lerp(V(...b.at), 0.5)).add(V(0, 0, (a.chord + b.chord) * 0.2)); o.paint.quad(n.dot(mid) > 0 ? q : q.reverse(), colours[k]); }
      const e = rows[rows.length - 1], c = V(...e.at).add(V(0, 0, -e.chord * 0.4)); for (let j = 0; j < 7; j++) { const P = (i) => V(...e.at).addScaledVector(up, FOIL[i % 7][1] * e.chord).add(V(0, 0, -FOIL[i % 7][0] * e.chord)); o.paint.quad([c, P(j), P(j + 1), c], colours[colours.length - 1]); } };
    for (const s of [1, -1]) { wing([{ at: [0, 2.17, 1], chord: 1.46 }, { at: [s * 2.7, 2.2, 1], chord: 1.46 }, { at: [s * 4.6, 2.25, 0.9], chord: 1.16 }, { at: [s * 5.2, 2.28, 0.76], chord: 0.86 }], Y, [WHITE, WHITE, AMBER]); wing([{ at: [0, 1.66, -4.12], chord: 0.8 }, { at: [s * 1.35, 1.66, -4.22], chord: 0.66 }, { at: [s * 1.66, 1.66, -4.32], chord: 0.5 }], Y, [WHITE, AMBER]);
      o.paint.tube([[s * 0.58, 0.98, 0.42], [s * 2.8, 2.16, 0.46]], 0.036, WHITE, 8); // strut
      o.dull.slab([s * 2.0, 2.165, -0.42], I, [1.1, 0.012, 0.012], GREY); }
    wing([{ at: [0, 1.7, -3.5], chord: 1.5 }, { at: [0, 2.2, -4.05], chord: 1.02 }, { at: [0, 2.86, -4.42], chord: 0.68 }], X, [TEAL, AMBER]);
    // wheels on springy legs, a fork ahead
    const wheel = (x, y, z, r, w) => { o.dull.tube([[x - w, y, z], [x + w, y, z]], r, DARK, 18); o.dull.tube([[x - w - 0.012, y, z], [x + w + 0.012, y, z]], r * 0.52, STEEL, 12); };
    for (const s of [1, -1]) { wheel(s * 1.14, 0.23, -0.12, 0.23, 0.075); o.paint.tube([[s * 0.4, 0.82, 0.02], [s * 0.8, 0.55, -0.06], [s * 1.05, 0.25, -0.12]], 0.04, WHITE, 8); o.paint.slab([s * 1.14, 0.44, -0.16], I, [0.1, 0.03, 0.26], TEAL); }
    wheel(0, 0.2, 1.92, 0.2, 0.06); for (const s of [1, -1]) o.dull.tube([[s * 0.085, 0.2, 1.92], [s * 0.085, 0.5, 1.92], [0, 0.56, 1.92]], 0.02, STEEL, 6); o.dull.tube([[0, 0.54, 1.92], [0, 0.95, 1.86]], 0.035, STEEL, 8); o.paint.slab([0, 0.43, 1.88], I, [0.075, 0.03, 0.22], TEAL);
    // mouth of the engine, exhaust, step, aerial
    for (const s of [1, -1]) { o.dull.slab([s * 0.2, 1.3, 2.62], ry(s * 0.5), [0.1, 0.07, 0.03], DARK); o.dull.slab([s * 0.66, 0.62, 0.3], I, [0.08, 0.012, 0.13], DARK); o.dull.tube([[s * 0.6, 0.62, 0.3], [s * 0.5, 0.8, 0.3]], 0.014, STEEL, 6); } o.dull.tube([[-0.22, 0.86, 1.75], [-0.25, 0.7, 1.6], [-0.26, 0.68, 1.4]], 0.035, GREY, 8); o.dull.tube([[0, 2.2, -0.75], [0, 2.52, -0.95]], 0.008, STEEL, 5);
    // inside: floor, seats, panel with its hood, two wheels, throttle
    o.dull.slab([0, 0.74, 0], I, [0.5, 0.02, 1.3], GREY);
    o.dull.slab([0, 1.2, 1.36], I, [0.52, 0.41, 0.012], GREY); o.dull.slab([0, 1.61, 1.38], I, [0.33, 0.065, 0.012], GREY); // the wall before the engine
    for (const [x, z] of [[0.29, 0.02], [-0.29, 0.02], [0.29, -0.82], [-0.29, -0.82]]) { o.dull.slab([x, 0.92, z], I, [0.2, 0.15, 0.2], DARK); o.dull.slab([x, 1.12, z], I, [0.22, 0.05, 0.24], LEATHER); o.dull.slab([x, 1.44, z - 0.27], rx(-0.15), [0.2, 0.32, 0.045], LEATHER); }
    const tilt = rx(0.12); o.dull.slab([0, 1.42, 1.14], tilt, [0.55, 0.19, 0.03], PANEL); o.dull.slab([0, 1.62, 1.12], rx(0.1), [0.56, 0.014, 0.1], DARK);
    for (let k = 0; k < 6; k++) dial(o.dull, V(0.16 + (k % 3) * 0.135, 1.5 - (k / 3 | 0) * 0.14, 1.1 - (k / 3 | 0) * -0.017 + (k < 3 ? 0.012 : -0.022)).add(V(0, 0, -0.006)), tilt, 0.058, 0.4 + k * 1.1); for (let k = 0; k < 4; k++) dial(o.dull, V(-0.2 - (k % 2) * 0.13, 1.49 - (k / 2 | 0) * 0.13, k < 2 ? 1.105 : 1.09), tilt, 0.05, 1 + k * 0.9);
    o.dull.slab([-0.02, 1.47, 1.105], tilt, [0.075, 0.1, 0.012], [0.03, 0.07, 0.09]); for (let k = 0; k < 3; k++) o.lamps.slab([-0.02, 1.53 - k * 0.05, 1.105 - k * 0.006], tilt, [0.055, 0.008, 0.016], [0.08, 0.3, 0.26]);
    for (const x of [0.29, -0.29]) { o.dull.tube([[x, 1.4, 1.12], [x, YOKE[1] - 0.02, YOKE[2] + 0.02]], 0.014, STEEL, 6); o.dull.tube([[x + 0.16, YOKE[1] + 0.09, YOKE[2]], [x + 0.15, YOKE[1] - 0.03, YOKE[2] + 0.01], [x, YOKE[1] - 0.05, YOKE[2] + 0.02], [x - 0.15, YOKE[1] - 0.03, YOKE[2] + 0.01], [x - 0.16, YOKE[1] + 0.09, YOKE[2]]], 0.015, DARK, 6); }
    o.dull.tube([[0, 1.28, 1.12], GAS], 0.01, STEEL, 6); o.dull.slab(GAS, I, [0.02, 0.02, 0.02], DARK);
    // lamps: red on the left wing, green on the right one, white ahead and behind; on the fin the one that blinks
    o.lamps.slab([5.2, 2.29, 0.5], I, [0.05, 0.035, 0.07], [1, 0.05, 0.03]); o.lamps.slab([-5.2, 2.29, 0.5], I, [0.05, 0.035, 0.07], [0.04, 0.9, 0.25]); o.lamps.slab([0, 1.64, -5.03], I, [0.03, 0.03, 0.03], [1, 0.95, 0.85]); o.lamps.slab([0, 1.0, 2.52], rx(0.3), [0.09, 0.05, 0.05], [1, 0.95, 0.85]);
    o.blink.slab([0, 2.9, -4.72], I, [0.05, 0.05, 0.05], [1, 0.08, 0.05]); o.blink.slab([0, 0.7, 0], I, [0.06, 0.03, 0.06], [1, 0.08, 0.05]);
    // the propeller, around its own middle
    const nose = [[0.17, -0.12], [0.165, 0], [0.13, 0.12], [0.07, 0.2], [0.01, 0.24]]; for (let k = 0; k < 4; k++) for (let s = 0; s < 14; s++) { const P = (i, a) => V(Math.sin(a / 14 * TAU) * nose[i][0], Math.cos(a / 14 * TAU) * nose[i][0], nose[i][1]); o.paint.m = new T.Matrix4().makeTranslation(...PROP[1]); o.paint.quad([P(k, s + 1), P(k, s), P(k + 1, s), P(k + 1, s + 1)], AMBER); } o.paint.m = null;
    for (const s of [1, -1]) for (const [a, b, w, turn, c] of [[0.1, 0.45, 0.07, 0.6, DARK], [0.45, 0.82, 0.075, 0.38, DARK], [0.82, PROP[0], 0.06, 0.3, AMBER]]) o.tail.slab([0, s * (a + b) / 2, 0], ry(turn * s), [w, (b - a) / 2, 0.012], c);
    o.blur.ring([0, 0, 0], Z, [0.16, 0.84], [0.2, 0.13], DARK, 2); o.blur.ring([0, 0, 0], Z, [0.84, PROP[0]], [0.16, 0.2], AMBER); return o;
  }
  /** A runway along z, its middle in the origin: tar, edges, dashes, bars and the numbers at both ends, painted layer over layer; and its lamps */
  function runway(o, lamps, long, wide, names, m) {
    o.m = lamps.m = m; const L = long / 2, W = wide / 2, flat = (x, z, w, d, y, c) => o.quad([V(x - w, y, z + d), V(x + w, y, z + d), V(x + w, y, z - d), V(x - w, y, z - d)], c); for (let k = 0; k < long / 100; k++) flat(0, -L + (k + 0.5) * 100, W, 50, 0.03, [0.082 + (k * 7 % 5) * 0.002, 0.084 + (k * 7 % 5) * 0.002, 0.088]);
    for (const s of [1, -1]) { flat(s * (W - 0.8), 0, 0.25, L, 0.034, LINE); for (let k = 0; k < 4; k++) for (const e of [1, -1]) flat(s * (2.2 + k * 2.6), e * (L - 22), 0.85, 14, 0.034, LINE); for (const e of [1, -1]) flat(s * 5, e * (L - 150), 1.5, 18, 0.034, LINE); }
    for (let z = -L + 96; z < L - 90; z += 50) flat(0, z + 12, 0.25, 12, 0.034, LINE);
    const DIGIT = { 0: 'abcdef', 2: 'abged', 6: 'afgedc', 8: 'abcdefg' }, BAR = { a: [0, 4, 1.5, 0.4], b: [1.3, 2, 0.4, 2.2], c: [1.3, -2, 0.4, 2.2], d: [0, -4, 1.5, 0.4], e: [-1.3, -2, 0.4, 2.2], f: [-1.3, 2, 0.4, 2.2], g: [0, 0, 1.5, 0.4] }; // read by whoever lands
    names.forEach((n, i) => { const e = i ? -1 : 1; [...n].forEach((c, k) => { for (const b of DIGIT[c]) { const [x, y, w, h] = BAR[b]; flat(e * -(x + (k ? 2.4 : -2.4)), e * (-L + 54 + y), w, h, 0.035, LINE); } }); });
    for (let z = -L; z <= L; z += 60) for (const s of [1, -1]) lamps.slab([s * (W + 0.5), 0.15, z], I, [0.16, 0.13, 0.16], Math.abs(z) === L ? [1, 0.12, 0.06] : [1, 0.85, 0.55]); o.m = lamps.m = null;
  }

  /** An open motor boat for four */
  function boat() {
    const o = parts(), form = (z) => { const u = clamp((z + 2.6) / 5.2, 0, 1), bow = Math.max(0, (u - 0.45) / 0.55); return [0.94 * Math.sqrt(Math.max(0, 1 - bow ** 2.3)) + 0.012, 0.52 + 0.24 * bow * bow, -0.3 + 0.62 * bow ** 4]; }; // half width, height of the edge, depth of the keel along the hull
    const at = (z, k) => { const [w, top, keel] = form(z), chine = Math.max(keel, -0.3) * 0.35 + 0.02 + (top - 0.5) * 0.3; return k === 0 ? V(w, top, z) : k === 1 ? V(w * 0.99, top - 0.16, z) : k === 2 ? V(w * 0.965, top - 0.22, z) : k === 3 ? V(w * 0.88, chine, z) : V(0, keel, z); }; // from the edge down to the keel
    const N = 26, z = (k) => -2.6 + 5.2 * (1 - (1 - k / N) ** 1.35), put = (c, s, q, col) => c.quad(s > 0 ? q : q.reverse(), col);
    for (let k = 0; k < N; k++) for (let j = 0; j < 4; j++) for (const s of [1, -1]) put(o.paint, s, [at(z(k), j), at(z(k), j + 1), at(z(k + 1), j + 1), at(z(k + 1), j)].map((v) => V(v.x * s, v.y, v.z)), [WHITE, AMBER, WHITE, BLUE][j]);
    for (let k = 0; k < N; k++) for (const s of [1, -1]) { const u = z(k), v = z(k + 1), [c, ay] = form(u), [d, by] = form(v), a = Math.max(0, c - 0.09), b = Math.max(0, d - 0.09), p = (x, y, z) => V(x * s, y, z);
      put(o.paint, s, [p(a, ay, u), p(c, ay, u), p(d, by, v), p(b, by, v)], WHITE);
      if (u > 1.05) put(o.paint, s, [p(0, ay + 0.05, u), p(a, ay, u), p(b, by, v), p(0, by + 0.05, v)], WHITE); // closed at the bow
      else { put(o.dull, s, [p(a, 0.2, u), p(a, ay, u), p(b, by, v), p(b, 0.2, v)], GREY); put(o.dull, s, [p(0, 0.2, u), p(a, 0.2, u), p(b, 0.2, v), p(0, 0.2, v)], WOOD); } }
    const [w, top, keel] = form(-2.6); o.paint.quad([V(w, top, -2.6), V(-w, top, -2.6), V(-w * 0.9, 0, -2.6), V(w * 0.9, 0, -2.6)], WHITE); o.paint.quad([V(w * 0.9, 0, -2.6), V(-w * 0.9, 0, -2.6), V(-0.1, keel, -2.6), V(0.1, keel, -2.6)], BLUE); o.paint.slab([0, 0.36, -2.52], I, [0.84, 0.16, 0.05], WHITE);
    // seats, console, wheel, windscreen, rail
    for (const [x, z, w] of [[-0.36, -0.55, 0.25], [0.36, -0.55, 0.25], [0, -1.75, 0.72]]) { o.dull.slab([x, 0.4, z], I, [w * 0.9, 0.2, 0.2], DARK); o.dull.slab([x, 0.64, z], I, [w, 0.05, 0.24], LEATHER); o.dull.slab([x, 0.92, z - 0.26], rx(-0.14), [w, 0.25, 0.04], LEATHER); }
    o.paint.slab([-0.36, 0.55, 0.52], rx(0.2), [0.36, 0.36, 0.14], WHITE); o.dull.slab([-0.36, 0.86, 0.4], rx(0.5), [0.3, 0.09, 0.03], DARK);
    const face = rx(-0.5), hub = V(...WHEEL); o.dull.tube(Array.from({ length: 17 }, (_, k) => V(Math.sin(k / 16 * TAU) * 0.18, Math.cos(k / 16 * TAU) * 0.18, 0).applyQuaternion(face).add(hub)), 0.015, DARK, 6); o.dull.tube([hub, hub.clone().add(V(0, -0.12, 0.22))], 0.02, STEEL, 6);
    const pane = (q) => o.glass.quad(q, [0.05, 0.08, 0.09], 0.4); pane([V(-0.72, 0.62, 1), V(0.72, 0.62, 1), V(0.6, 1.08, 0.72), V(-0.6, 1.08, 0.72)]); for (const s of [1, -1]) pane([V(s * 0.72, 0.62, 1), V(s * 0.84, 0.56, 0.35), V(s * 0.76, 0.9, 0.3), V(s * 0.6, 1.08, 0.72)]);
    o.dull.tube([[-0.72, 0.62, 1], [-0.6, 1.08, 0.72], [0.6, 1.08, 0.72], [0.72, 0.62, 1]], 0.016, STEEL, 6); o.dull.tube([[-0.5, 0.66, 1.35], [-0.45, 0.86, 1.6], [0, 0.98, 2.4], [0.45, 0.86, 1.6], [0.5, 0.66, 1.35]], 0.017, STEEL, 6);
    // the engine at the stern
    o.dull.slab([0, 0.8, -2.78], rx(-0.08), [0.17, 0.24, 0.23], DARK); o.paint.slab([0, 0.93, -2.78], rx(-0.08), [0.175, 0.03, 0.235], AMBER); o.dull.slab([0, 0.2, -2.78], I, [0.05, 0.42, 0.11], GREY);
    o.lamps.slab([0.12, 0.84, 2.25], I, [0.03, 0.03, 0.03], [1, 0.05, 0.03]); o.lamps.slab([-0.12, 0.84, 2.25], I, [0.03, 0.03, 0.03], [0.04, 0.9, 0.25]); o.lamps.slab([0, 1.6, -2.45], I, [0.04, 0.04, 0.04], [1, 0.95, 0.85]); o.dull.tube([[0, 0.4, -2.45], [0, 1.57, -2.45]], 0.012, STEEL, 6); return o;
  }

  /** A canopy of nine cells over somebody at the origin, who hangs with the shoulders at 1.4 m, and its lines */
  function canopy() {
    const o = new Clay(), at = (k, u, y) => { const a = (k / 9 - 0.5) * 1.75; return V(Math.sin(a) * 4.3, 1.5 + Math.cos(a) * 4.9 + y, 0.95 - u * 2.5 - (a / 0.875) ** 2 * 0.35); }, M = 7;
    for (let k = 0; k < 9; k++) for (const low of [false, true]) for (let i = 0; i < M; i++) for (let h = 0; h < 4; h++) { const p = (i, h) => { const u = i / M, v = h / 4, b = 0.09 * Math.sin(v * Math.PI); return at(k + v, u, low ? -b * 0.4 : 0.42 * Math.sqrt(u) * (1 - u) * 1.6 + b + 0.03); }, q = [p(i, h), p(i, h + 1), p(i + 1, h + 1), p(i + 1, h)], n = q[2].clone().sub(q[0]).cross(q[3].clone().sub(q[1])); o.quad(n.y > 0 !== low ? q : q.reverse(), [AMBER, WHITE, BLUE][k % 3]); }
    for (const k of [0, 2, 4, 5, 7, 9]) for (const u of [0.12, 0.62]) o.tube([V(k < 4.5 ? -0.16 : 0.16, 1.48, 0), at(k, u, 0)], 0.007, GREY, 3); return o;
  }

  /** A round pad with a white ring and an H, 14 m across, painted layer over layer; `solid`: the housings of its lamps, `lamps`: their light. All into the places given by a matrix */
  function pad(o, solid, lamps, m) {
    o.m = solid.m = lamps.m = m; for (const [r, c, y] of [[[0, 7], [0.075, 0.077, 0.08], 0.03], [[5.3, 5.75], LINE, 0.034], [[6.75, 7], [0.62, 0.45, 0.06], 0.034]]) o.ring([0, y, 0], Y, r, [1, 1], c);
    for (const [x, z, w, d] of [[-1.25, 0, 0.3, 2.1], [1.25, 0, 0.3, 2.1], [0, 0, 0.96, 0.3]]) { const p = (a, b) => V(x + a * w, 0.036, z + b * d); o.quad([p(-1, 1), p(1, 1), p(1, -1), p(-1, -1)], LINE); }
    for (let k = 0; k < 12; k++) { const a = k / 12 * TAU, p = [Math.sin(a) * 6.87, 0.07, Math.cos(a) * 6.87]; solid.slab(p, ry(a), [0.09, 0.05, 0.09], GREY); lamps.slab([p[0], 0.135, p[2]], ry(a), [0.06, 0.025, 0.06], [1, 0.55, 0.1]); } o.m = solid.m = lamps.m = null;
  }
  /** Planks on posts, along z from -half to half */
  function jetty(o, half, wide, high, m) {
    o.m = m; const n = Math.floor(half * 2 / 0.2); for (let k = 0; k < n; k++) o.slab([0, high - 0.025, -half + (k + 0.5) * half * 2 / n], I, [wide, 0.025, half / n - 0.008], dim(WOOD, 0.8 + 0.35 * ((k * 7919 % 13) / 13)));
    for (const s of [1, -1]) { o.slab([s * (wide - 0.12), high - 0.1, 0], I, [0.05, 0.06, half - 0.05], dim(WOOD, 0.6)); for (const z of [half - 0.15, 0]) o.tube([[s * wide, -1.5, z], [s * wide, high + 0.45, z]], 0.07, dim(WOOD, 0.7), 8); } o.m = null;
  }
  return { Clay, NAMES, heli, plane, boat, canopy, pad, runway, jetty };
}
