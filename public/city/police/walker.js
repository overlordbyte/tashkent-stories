// Somebody who works in the street on foot: sits in his car, walks to a point and round the cars that stand in the way.
// Used by the officers (officer.js) and by the crew of the ambulance (medics/).
//   walker(c, city);  c.seated(car);  c.cars = [...];  c.follow(dt, goal, gait, stop, face) -> metres left
const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), gap = (a, b) => Math.hypot(a.x - b.x, a.z - b.z);

export function walker(c, city) {
  // cars stand between him and the goal: the first corner of the shortest way round all of them, or null when the way is free
  const cuts = (ax, az, bx, bz, w, l) => { let t0 = 0, t1 = 1; for (const [a, d, h] of [[ax, bx - ax, w], [az, bz - az, l]]) { if (Math.abs(d) < 1e-6) { if (Math.abs(a) >= h) return false; continue; } const p = (-h - a) / d, q = (h - a) / d; t0 = Math.max(t0, Math.min(p, q)); t1 = Math.min(t1, Math.max(p, q)); } return t1 - t0 > 1e-3; };
  function round(goal) {
    const me = c.position, boxes = []; for (const k of c.cars || []) { if (Math.hypot(k.position.x - me.x, k.position.z - me.z) > 14 || Math.abs(k.speed || 0) > 3) continue;
      const s = Math.sin(k.heading), o = Math.cos(k.heading), W = (k.size?.width || 1.7) / 2, L = (k.size?.length || 4.4) / 2, b = { local: (p) => { const x = p.x - k.position.x, z = p.z - k.position.z; return [x * o - z * s, x * s + z * o]; } }, free = (p) => { const [x, z] = b.local(p); return Math.max(Math.abs(x) - W, Math.abs(z) - L); };
      const m = Math.max(0, Math.min(0.29, free(me) - 0.02, free(goal) - 0.02)); b.w = W + m; b.l = L + m; b.free = free; b.corners = [[1, 1], [1, -1], [-1, -1], [-1, 1]].map(([i, j]) => { const x = i * (W + 0.36), z = j * (L + 0.36); return { x: k.position.x + x * o + z * s, z: k.position.z - x * s + z * o }; }); boxes.push(b); }
    const open = (p, q) => !boxes.some((b) => cuts(...b.local(p), ...b.local(q), b.w, b.l)); if (open(me, goal)) return null;
    // shortest path from the goal back to him over the corners that nothing covers
    const nodes = boxes.flatMap((b) => b.corners).filter((p) => !boxes.some((b) => b.free(p) < 0.29) && !city?.collide?.(p.x, p.z, 0.27, me.y + 0.9)).map((p) => ({ ...p, d: open(p, goal) ? gap(p, goal) : Infinity })), left = new Set(nodes); let best = null, cost = Infinity;
    while (left.size) { let n = null; for (const q of left) if (!n || q.d < n.d) n = q; if (n.d >= cost) break; left.delete(n); const a = gap(n, me); if (a > 0.2 && n.d + a < cost && open(me, n)) { cost = n.d + a; best = n; } for (const q of left) { const v = n.d + gap(n, q); if (v < q.d && open(n, q)) q.d = v; } }
    return best; }
  let way = null, wayT = 0;
  let stuck = 0, side = 1, dodge = 0;
  c.seated = (car, seat = null) => { // as if he had driven it, or in one of car.seats
    c.revive(car.position.x, car.position.z, car.heading); if (seat === null) { c.car = car; c.mode = 'seat'; } else c.ride(car, seat, { now: true }); c.object.visible = true; stuck = dodge = wayT = 0; };
  c.follow = (dt, goal, gait, stop = 0.9, face = null) => { // walk to a point, round whatever is in the way
    const dx = goal.x - c.position.x, dz = goal.z - c.position.z, d = Math.hypot(dx, dz) || 1; if (d < stop || !c.alive) { c.step(dt, { face }); return d; } if ((wayT -= dt) <= 0 || (way && gap(way, c.position) < 0.22)) { wayT = 0.2; way = round(goal); } let x = dx / d, z = dz / d; if (way) { const wx = way.x - c.position.x, wz = way.z - c.position.z, n = Math.hypot(wx, wz) || 1; x = wx / n; z = wz / n; if (gait === 'sprint') gait = 'run'; }
    if (c.mode === 'move' && c.speed < 1 && d > stop + 0.5) { if ((stuck += dt) > 0.7) { stuck = 0; dodge = 0.9; side = -side; } } else stuck = 0; if ((dodge -= dt) > 0) [x, z] = [x * 0.25 + z * side, z * 0.25 - x * side];
    c.stamina = Math.max(c.stamina, 46); const k = clamp((d - stop) * 0.9 + 0.35, 0, 1); c.step(dt, { x: x * k, z: z * k, gait }); return d; };
  return c;
}
