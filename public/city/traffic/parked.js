// Cars standing at the side of the street. Where they stand, which type and colour comes from the number of the street alone, so every
// player sees the same ones. A parked car is only a drawing until something touches it: then promote() makes a real vehicle of it.
import { at, dice, mix } from './network.js';
export const PARKED = ['cobalt', 'nexia', 'navroz', 'sarbon', 'tico']; // few types: each one more costs draw calls
const SHARE = [31, 34, 16, 14, 5], PAINT = [['#e9e9e6', 40], ['#dcdcd8', 25], ['#16181b', 12], ['#8f9396', 9], ['#c0c4c6', 7], ['#27405c', 3], ['#6d1c1e', 2], ['#3c4f42', 2]];
const SEE = 180, IN = -0.2, GAP = 24; // metres: how far they are drawn; middle of the car against the edge of the road (+ is off the road); free ends of a street
const pick = (r, list, w) => { let sum = 0; for (const q of list) sum += w(q); r *= sum; for (const q of list) if ((r -= w(q)) <= 0) return q; return list[0]; };

export function createParked({ THREE, city, net, fleet, promote, small, blocked = () => false }) {
  const rows = new Map(), used = new Set(), near = [], close = [], me = { near, close, used, touchable, step, clear, taken, back, count: 0, max: small ? 12 : 40, no: {} }, no = (k) => { me.no[k] = (me.no[k] || 0) + 1; return true; }; let t = 0, todo = [], version = -1, on = true;
  const see = small ? 110 : SEE, E = new THREE.Euler(0, 0, 0, 'YXZ'), ONE = new THREE.Vector3(1, 1, 1);

  // every place along one side of a street, before looking at what stands there
  function row(e, dir) {
    const kind = net.parking(e, dir); if (!kind) return []; const l = net.lane(e, dir, net.laneCount(e) - 1), roll = dice(mix(e.id, dir + 2)), out = []; let s = GAP + roll() * 3, k = 0, gap = 0;
    while (s < l.L - GAP) {
      const type = PARKED[pick(roll(), [0, 1, 2, 3, 4], (i) => SHARE[i])], spec = fleet.spec(type), len = spec.size.length, r = [roll(), roll(), roll(), roll(), roll()]; k++;
      if (gap > 0) gap--; else if (kind === 'full' ? r[0] < 0.1 : r[0] < 0.4) gap = kind === 'full' ? (r[1] * 2) | 0 : 1 + ((r[1] * 4) | 0);
      else if (!l.bus.some((b) => s > b - 22 && s < b + 14)) out.push({ type, spec, l, s: s + len / 2, side: (r[2] - 0.5) * 0.18, turn: (r[3] - 0.5) * 0.05, flip: false, color: pick(r[4], PAINT, (q) => q[1])[0], gid: mix(mix(e.id, dir + 7), k) || 1, car: undefined });
      s += len + 1.35 + r[1] * 1; // room to walk between them
    }
    return out;
  }
  // only beside houses, and never in a wall, a tree, a side street, the stairs of the metro, on a bridge
  function look(p) {
    const o = at(p.l, p.s, [0, 0, 0, 0, 0]), rx = -o[4], rz = o[3], q = net.EDGE + IN + p.side, x = o[0] + rx * q, z = o[1] + rz * q; if (city.loaded && !city.loaded(x, z)) return false; p.car = null;
    const half = p.spec.size.length / 2, y = city.heightAt(x, z, 1); if (Math.abs(y) > 0.15 || blocked(x, z)) return no('height');
    for (const d of [-half + 0.6, 0, half - 0.6]) if (city.collide(x + o[3] * d, z + o[4] * d, 0.75, 0)) return no('solid');
    for (const e of net.around(x, z, 14)) if (e !== p.l.e) for (let i = 1; i < e.P.length; i++) { const a = e.P[i - 1], b = e.P[i], dx = b[0] - a[0], dz = b[1] - a[1], u = Math.min(1, Math.max(0, ((x - a[0]) * dx + (z - a[1]) * dz) / (dx * dx + dz * dz || 1))); if (Math.hypot(x - a[0] - dx * u, z - a[1] - dz * u) < e.w / 2 + half + 1.5 && e.a !== e.b) return no('street'); }
    let house = false; for (let d = 4; d < 46 && !house; d += 4) house = !!city.collide(x + rx * d, z + rz * d, 2.2, 0.5); if (!house) return no('house');
    p.car = body(p, x, y, z, Math.atan2(o[3], o[4]) + p.turn); return true;
  }
  function body(p, x, y, z, heading) {
    const object = new THREE.Object3D(), T = fleet.info(p.type), c = { traffic: true, parked: true, spot: p, gid: p.gid, type: p.type, name: p.type, spec: p.spec, object, position: object.position, velocity: new THREE.Vector3(), heading, speed: 0, accel: 0, size: p.spec.size, mass: p.spec.mass, centre: p.spec.bodyCentre || 0, seat: new THREE.Vector3(...T.seat), locked: true, empty: true, onRails: true, stalled: false, health: 100, burning: false, wrecked: false, gone: false, two: false, bus: false, own: null,
      paint: new THREE.Color(p.color), color: p.color, lamp: [0, -1, 0, 0], drop: [0, 0, 0, 0], roll: (p.gid % 628) / 100, wheelTurn: ((p.gid >> 4) % 7 - 3) * 0.05, chassis: new THREE.Matrix4(), seen: false, eyeDist: 99, path: [p.l], flat: false }; // lamp[1] < 0: nobody at the wheel
    object.position.set(x, y, z); object.quaternion.setFromEuler(E.set(0, heading, 0)); c.chassis.compose(object.position, object.quaternion, ONE);
    const real = () => c.real || (used.add(p.gid), hide(c), (c.real = promote(c)));
    c.struck = (...a) => { if (Math.hypot(a[0], a[1]) / c.mass > 0.12) real().struck(...a); }; c.shove = (a, b) => { if (c.real || Math.hypot(a, b) > 0.004) real().shove(a, b); }; c.applyImpulse = (j, q) => { if (Math.hypot(j.x, j.z) / c.mass > 0.35) real().applyImpulse(j, q); }; c.damage = (d) => real().damage(d); return c;
  }
  function hide(c) { c.gone = true; for (const L of [near, close]) { const i = L.indexOf(c); if (i >= 0) L.splice(i, 1); } }

  /** list: the traffic, others: cars of other players. Both can hold a car that another browser took from its place. */
  function step(dt, center, list, others, active) {
    if (!active) { if (on) clear(); on = false; return; } on = true;
    for (let n = 0; n < 5 && todo.length; n++) { const p = todo.pop(); if (p.car === undefined && !look(p)) p.later = true; }
    if ((t -= dt) > 0) return; t = 0.25; if (version !== net.version) { version = net.version; for (const [k, r] of rows) if (net.edges.get(r.e.id) !== r.e) rows.delete(k); }
    for (const v of list) if (v.guest || v.wasParked) used.add(v.gid);
    for (const e of net.around(center.x, center.z, see)) if (!rows.has(e.id)) rows.set(e.id, { e, all: [...row(e, 1), ...(e.ow ? [] : row(e, -1))] });
    for (const c of near) c.was = true; near.length = close.length = 0; todo = [];
    for (const [k, { e, all }] of rows) {
      const b = e.box, far = Math.hypot(Math.max(b[0] - center.x, 0, center.x - b[2]), Math.max(b[1] - center.z, 0, center.z - b[3])); if (far > see + 60) { rows.delete(k); for (const p of all) { if (p.car) p.car.gone = true; used.delete(p.gid); } continue; }
      for (const p of all) { if (used.has(p.gid)) { if (p.car) p.car.gone = true; continue; } if (p.car === undefined) { const o = at(p.l, p.s, [0, 0, 0, 0, 0]), d = Math.hypot(o[0] - center.x, o[1] - center.z); if (d < see + 20) { p.d = d; todo.push(p); } continue; } const c = p.car; if (!c) continue; c.d = Math.hypot(c.position.x - center.x, c.position.z - center.z); if (c.d < see) { c.gone = false; near.push(c); } }
    }
    todo.sort((a, b) => b.d - a.d); near.sort((a, b) => a.d - b.d); if (near.length > me.max) near.length = me.max;
    for (const o of others) if (o.remote) for (const c of [...near]) if (Math.hypot(o.position.x - c.position.x, o.position.z - c.position.z) < 1.2) { used.add(c.gid); hide(c); }
    for (const c of near) { c.flat = c.d > 60; if (c.d < 45) close.push(c); } me.count = near.length;
  }
  /** Those that a moving thing could reach now. */
  function touchable(movers) { return near.filter((c) => c.d < 230 && movers.some((m) => Math.abs(m.position.x - c.position.x) < 9 && Math.abs(m.position.z - c.position.z) < 9)); }
  /** Somebody gets in: it leaves its place at once, or it would crash into the full car that stands there now. */
  function taken(c) { used.add(c.gid); hide(c); }
  /** The player walked away from it without driving off. */
  function back(c) { used.delete(c.gid); c.real = null; t = 0; }
  function clear() { for (const c of near) c.gone = true; near.length = close.length = 0; rows.clear(); used.clear(); todo = []; me.count = 0; }
  return me;
}
