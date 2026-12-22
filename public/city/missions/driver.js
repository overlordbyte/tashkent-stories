// Drives a createCar() car along routes from nav.js: keeps its lane, slows for bends and for whoever is in front, gets itself unstuck.
//   const d = createDriver(car, { routes: [r1, r2], limit: 25 });   d.step(dt, { others, camera })   d.s, d.left, d.done, d.halt = true
const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a));

export function createDriver(car, { routes, limit = 22, grip = 5.2, brave = 1, more = null, end = 7, decel = 5.5 }) {
  const me = { car, routes, k: 0, s: 0, limit, halt: false, done: false, passed: 0, side: null, more }; let mark = 0, idle = 0, stuck = 0, back = 0, tries = 0, dodge = 0, steer = 0;
  const lane = (p) => (p.oneway ? 0 : p.width / 4);
  const point = (d) => { let k = me.k; while (d > me.routes[k].length && k + 1 < me.routes.length) { d -= me.routes[k].length; k++; } const p = me.routes[k].at(d), o = clamp((me.side ?? lane(p)) + dodge, p.oneway ? -p.width / 2 + 1.2 : -1, p.width / 2 - 1.1); return { ...p, x: p.x - Math.cos(p.heading) * o, z: p.z + Math.sin(p.heading) * o }; };
  me.place = (s = 0) => { me.s = s; const p = point(s); car.reset(p.x, p.z, p.heading); };
  Object.defineProperty(me, 'left', { get: () => me.routes.slice(me.k + 1).reduce((a, r) => a + r.length, me.routes[me.k].length - me.s) });
  Object.defineProperty(me, 'covered', { get: () => me.passed + me.s });
  // how fast the road ahead allows: every bend within braking distance counts
  function pace(v) { let top = me.limit; const far = 14 + v * v / (decel * 1.6); let h = point(me.s + 2).heading; for (let d = 8; d < far; d += 6) { const q = point(me.s + d), bend = Math.abs(wrap(q.heading - h)); h = q.heading; if (bend > 0.12) { const corner = Math.max(4.2, Math.sqrt(grip * clamp(9 / bend, 5, 200)) * brave); top = Math.min(top, Math.sqrt(corner * corner + 2 * decel * Math.max(0, d - 6))); } } return top; }
  me.step = (dt, { others = [], camera = null } = {}) => {
    const p = car.position, v = car.speed, r = me.routes[me.k], at = r.locate(p.x, p.z, me.s); me.s = Math.max(me.s - 4, at.s);
    if (r.length - me.s < 6 && me.k + 1 < me.routes.length) { me.passed += r.length; me.k++; me.s = 0; }
    if (me.more && me.left < 400) { const q = me.more(me.routes.at(-1)); if (q) me.routes.push(q); }
    if (me.left < end && !me.more) me.done = true;
    if (me.halt || me.done || car.wrecked) return car.step(dt, { throttle: 0, brake: Math.abs(v) > 0.8 ? 0.8 : 0, steer: 0, handbrake: Math.abs(v) < 1 ? 1 : 0 });
    let top = pace(Math.max(0, v)); if (!me.more && me.k === me.routes.length - 1) top = Math.min(top, Math.sqrt(2 * 3.2 * Math.max(0, me.left - end + 2)) + 1);
    // others in the way: pass on the free side, otherwise slow down behind them
    const s = Math.sin(car.heading), c = Math.cos(car.heading); let want = 0; for (const o of others) { if (o === car) continue; const dx = o.position.x - p.x, dz = o.position.z - p.z, f = dx * s + dz * c, l = dx * c - dz * s; if (f < 1 || f > 10 + v * 1.7 || Math.abs(l) > 2.6) continue; const ov = o.velocity ? o.velocity.x * s + o.velocity.z * c : 0; if (ov > v + 1) continue; want = l > 0 ? 2.9 : -2.9; if (f < 6 + v * 0.7 && Math.abs(l) < 1.9) top = Math.min(top, Math.max(2.5, ov + (f - 6) * 0.5)); }
    dodge += clamp(want - dodge, -dt * 3.2, dt * 3.2);
    const look = point(me.s + 4.5 + Math.max(0, v) * 0.55), a = wrap(Math.atan2(look.x - p.x, look.z - p.z) - car.heading), reach = Math.hypot(look.x - p.x, look.z - p.z), wheelbase = 2.5, lock = car.physics?.spec?.steerLock || 0.6;
    if (back > 0) { back -= dt; return car.step(dt, { throttle: 0, brake: 0.8, steer: -Math.sign(a) * 0.8, handbrake: 0 }); }
    const to = clamp(Math.atan2(2 * wheelbase * Math.sin(a), Math.max(3, reach)) / lock * 1.15, -1, 1); steer += clamp(to - steer, -dt * 5, dt * 5);
    if (Math.abs(a) > 1.2) top = Math.min(top, 5);
    const e = top - v; car.step(dt, { throttle: e > 0 ? clamp(0.25 + e * 0.35, 0, 1) : 0, brake: e < -1 ? clamp(-e * 0.16, 0, 1) : 0, steer, handbrake: 0 });
    if (Math.abs(v) < 0.9 && top > 2) stuck += dt; else { stuck = Math.max(0, stuck - dt * 2); if (v > 6) tries = 0; }
    if (me.covered > mark + 4 || me.covered < mark - 40) { mark = me.covered; idle = 0; } else if (top > 2 && (idle += dt) > 5) { idle = 1; stuck = 3; } // also when it only circles around a point it cannot reach
    if (stuck > 2.2) { stuck = 0; if (++tries < 3) back = 1.5; else recover(camera); } if ((at.off > 45 || car.flipped) && (me.lost = (me.lost || 0) + dt) > 3) recover(camera); else if (at.off < 20 && !car.flipped) me.lost = 0;
  };
  // put it back on its lane, only where the player does not see it happen
  function recover(camera) { if (camera) { const d = car.position.clone().sub(camera.position), f = camera.getWorldDirection(d.clone()); if (d.length() < 90 && d.normalize().dot(f) > 0.4) { back = 1.2; tries = 2; return; } } const keep = car.health; me.place(Math.min(me.s + 6, me.routes[me.k].length)); car.health = keep; tries = 0; me.lost = 0; }
  return me;
}

// Contact between two createCar() cars, until traffic/contact.js takes over. Flat boxes, separating axes.
export function touchCars(a, b) {
  const P = [a, b].map((k) => { const s = Math.sin(k.heading), c = Math.cos(k.heading), m = k.centre || 0; return { x: k.position.x + s * m, z: k.position.z + c * m, f: [s, c], r: [c, -s], l: k.size.length / 2, w: k.size.width / 2 }; }), [p, q] = P, dx = q.x - p.x, dz = q.z - p.z;
  if (dx * dx + dz * dz > 60 || Math.abs(a.position.y - b.position.y) > 1.6 || !a.physics || !b.physics) return 0;
  let best = 1e9, n = null; for (const ax of [p.f, p.r, q.f, q.r]) { const R = (o) => Math.abs(o.f[0] * ax[0] + o.f[1] * ax[1]) * o.l + Math.abs(o.r[0] * ax[0] + o.r[1] * ax[1]) * o.w, d = dx * ax[0] + dz * ax[1], over = R(p) + R(q) - Math.abs(d); if (over <= 0) return 0; if (over < best) { best = over; n = d > 0 ? ax : [-ax[0], -ax[1]]; } }
  const inside = (o, x, z) => { const ex = x - o.x, ez = z - o.z; return Math.abs(ex * o.f[0] + ez * o.f[1]) < o.l + 0.05 && Math.abs(ex * o.r[0] + ez * o.r[1]) < o.w + 0.05; }, pts = [];
  for (const [o, k] of [[p, q], [q, p]]) for (const i of [-1, 1]) for (const j of [-1, 1]) { const x = o.x + o.f[0] * o.l * i + o.r[0] * o.w * j, z = o.z + o.f[1] * o.l * i + o.r[1] * o.w * j; if (inside(k, x, z)) pts.push([x, z]); }
  const cx = pts.length ? pts.reduce((s, t) => s + t[0], 0) / pts.length : p.x + dx / 2, cz = pts.length ? pts.reduce((s, t) => s + t[1], 0) / pts.length : p.z + dz / 2, A = a.physics, B = b.physics, ma = a.mass, mb = b.mass, k = best / (ma + mb);
  A.p[0] -= n[0] * k * mb; A.p[2] -= n[1] * k * mb; B.p[0] += n[0] * k * ma; B.p[2] += n[1] * k * ma;
  const y = Math.min(A.p[1], B.p[1]), ra = [cx - A.p[0], y - A.p[1], cz - A.p[2]], rb = [cx - B.p[0], y - B.p[1], cz - B.p[2]], va = A.pointVelocity(ra), vb = B.pointVelocity(rb);
  const hit = A.bounce([-n[0], 0, -n[1]], ra, 0.35, mb, vb); B.bounce([n[0], 0, n[1]], rb, 0.35, ma, va); return hit;
}
