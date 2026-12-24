// Drives a police car: along the player's own track when it has it, along streets otherwise, straight at the player when close.
const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a));

// a path is { at(s) -> { x, z, heading }, length }; speed that still allows the bends ahead
function bendSpeed(path, s, v, grip) { let lim = 60, h = path.at(s + 2).heading; const far = 14 + v * v / 11; for (let d = 9; d < far && s + d < path.length; d += 7) { const g = path.at(s + d).heading, k = Math.abs(wrap(g - h)) / 7; h = g; if (k > 0.012) lim = Math.min(lim, Math.sqrt(grip / k + 14 * Math.max(0, d - 9))); } return lim; }

export function createDriver(car, { city }) {
  const me = { stuck: 0, tries: 0, back: 0, dodge: 0, input: { throttle: 0, brake: 0, steer: 0, handbrake: 0 }, step, reset() { me.stuck = me.tries = me.back = me.dodge = 0; } };
  // aim: { x, z } point to steer at, v: wanted speed m/s, others: cars to keep clear of, and people ({ person: true }) to stop for
  function step(dt, aim, want, others = [], hit = null) {
    const p = car.position, i = me.input, v = car.speed, fx = Math.sin(car.heading), fz = Math.cos(car.heading); i.handbrake = 0;
    if (me.back > 0) { me.back -= dt; i.throttle = v > 0.5 ? 0 : 0; i.brake = 1; i.steer = me.side; car.step(dt, i); return; }
    // go round whatever stands or drives slower in front
    let off = 0; const look = 6 + Math.abs(v) * 1.1; for (const o of others) { if (o === car || o === hit) continue; const dx = o.position.x - p.x, dz = o.position.z - p.z, a = dx * fx + dz * fz, side = dx * fz - dz * fx, w = (car.size.width + o.size.width) / 2 + 0.7; if (a < 1 || a > look + 3 || Math.abs(side) > w) continue;
      const ov = o.velocity.x * fx + o.velocity.z * fz; if (ov > v + 1) continue; const gap = a - (car.size.length + o.size.length) / 2; off = (side > 0 ? -1 : 1) * (w - Math.abs(side) + 0.6); const wx = p.x + fx * a + fz * (side + (side > 0 ? -w : w)), wz = p.z + fz * a - fx * (side + (side > 0 ? -w : w)); if (city.collide?.(wx, wz, 0.9, p.y)) off = -off; if (gap < (v - ov) * 0.9 + 1.5) want = Math.min(want, Math.max(2.5, ov + gap * 0.7)); if (o.person) want = Math.min(want, Math.max(0, gap - 2) * 0.8); } // for a person he stops
    me.dodge += (off - me.dodge) * Math.min(1, dt * 5);
    const ax = aim.x + fz * me.dodge - p.x, az = aim.z - fx * me.dodge - p.z, a = wrap(Math.atan2(ax, az) - car.heading), dist = Math.hypot(ax, az);
    // a wall straight ahead: steer to the open side
    let turn = a; if (v > 3 && (me.tick = (me.tick || 0) + 1) % 3 === 0) me.wall = !!city.collide?.(p.x + fx * (4 + v * 0.35), p.z + fz * (4 + v * 0.35), 0.8, p.y); if (v > 3 && me.wall) { const L = city.collide(p.x + Math.sin(car.heading + 0.5) * 8, p.z + Math.cos(car.heading + 0.5) * 8, 0.8, p.y), R = city.collide(p.x + Math.sin(car.heading - 0.5) * 8, p.z + Math.cos(car.heading - 0.5) * 8, 0.8, p.y); if (!L !== !R) turn = L ? Math.min(a, -0.35) : Math.max(a, 0.35); want = Math.min(want, Math.max(5, v * 0.8)); }
    // pure pursuit: the wheel angle that brings the car through the aim point
    const angle = Math.atan2(2 * 2.62 * Math.sin(clamp(turn, -1.5, 1.5)), Math.max(4, dist)); i.steer = clamp(angle * (1.9 + Math.abs(v) * 0.05) * (Math.abs(turn) > 1.2 ? 2 : 1), -1, 1);
    if (Math.abs(a) > 1.8 && v > 6 && dist < 90) { i.steer = Math.sign(a); i.throttle = 0; i.brake = 0; i.handbrake = 1; car.step(dt, i); return; } // the target went past: swing the tail round
    if (Math.abs(a) > 1.5) want = Math.min(want, 4.5); if (Math.abs(a) > 2.2 && dist < 22 && Math.abs(v) < 6) { me.back = 1.1; me.side = a > 0 ? -1 : 1; }
    const e = want - v; i.throttle = want < 0.3 ? 0 : clamp(e * 0.45, 0, 1); i.brake = want < 0.3 ? (v > 0.3 ? 1 : 0) : e < -1.2 ? clamp(-e * 0.16, 0, 1) : 0; if (want < 0.3 && Math.abs(v) < 0.6) i.handbrake = 1;
    if (want > 2 && Math.abs(v) < 0.9) { if ((me.stuck += dt) > 1.1) { me.stuck = 0; me.tries++; me.back = 1.2 + Math.random() * 0.5; me.side = (me.tries % 3 ? -1 : 1) * (Math.sign(a) || 1); } } else { me.stuck = Math.max(0, me.stuck - dt); if (v > 7) me.tries = 0; }
    car.step(dt, i);
  }
  return me;
}
export { bendSpeed };

// The player's track while somebody sees it: a line of points every 3 m.
export function createTrail(max = 160) {
  const P = []; let first = 0; // P[i] = [x, z], index i + first is the point's number
  const t = { get length() { return Math.max(0, (first + P.length - 1) * 3); }, get size() { return P.length; }, clear() { first += P.length; P.length = 0; },
    add(x, z) { const l = P.at(-1); if (l) { const d = Math.hypot(x - l[0], z - l[1]); if (d < 3) return; if (d > 25) t.clear(); else for (let k = 3; k < d; k += 3) { const q = [l[0] + (x - l[0]) * k / d, l[1] + (z - l[1]) * k / d]; P.push(q); } } if (!l || P.length === 0) P.push([x, z]); while (P.length > max) { P.shift(); first++; } },
    // the newest place where the track passes within r of a point
    find(x, z, r = 9) { let b = -1, bd = r; for (let i = P.length - 1; i >= 0; i--) { const d = Math.hypot(P[i][0] - x, P[i][1] - z); if (d < bd) { bd = d; b = i; } else if (b >= 0 && d > bd + 12) break; } return b < 0 ? null : (b + first) * 3; },
    at(s) { const u = clamp(s / 3 - first, 0, P.length - 1), i = Math.min(P.length - 2, Math.floor(u)); if (i < 0) return { x: P[0]?.[0] ?? 0, z: P[0]?.[1] ?? 0, heading: 0 }; const a = P[i], b = P[i + 1], k = u - i; return { x: a[0] + (b[0] - a[0]) * k, z: a[1] + (b[1] - a[1]) * k, heading: Math.atan2(b[0] - a[0], b[1] - a[1]) }; } };
  return t;
}
