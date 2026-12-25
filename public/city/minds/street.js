// Crossing the road, remembering bad places, and helping after an accident. minds.js asks walk() about everybody on foot.
// What is learnt here: how much time to leave before the next car (gap, seconds) and where people were run over (squares of 12 m).
const clamp = (v, a = 0, b = 1) => (v < a ? a : v > b ? b : v), rnd = (a, b) => a + Math.random() * (b - a), SQUARE = 12;
const key = (x, z) => `${Math.floor(x / SQUARE)},${Math.floor(z / SQUARE)}`;

export function createStreet({ THREE: T, city, crowd, saved = null, touch = () => {} }) {
  const places = new Map((Array.isArray(saved?.places) ? saved.places : []).filter((p) => typeof p?.[0] === 'string' && Number.isFinite(p[1]))), stats = { crossed: 0, waited: 0, near: 0, struck: 0, ...saved?.stats };
  const me = { gap: saved?.gap >= 1 && saved.gap <= 4 ? saved.gap : 1.6, places, stats, walk, struck, close, forget, across, stop, dump: () => ({ gap: +me.gap.toFixed(2), places: [...places].map(([k, v]) => [k, +v.toFixed(2)]), stats }) };
  const danger = (o) => places.get(key(o.x, o.z)) || 0, edge = (x, z) => crowd().edge(x, z);
  let clock = 0, t = 0;
  function forget(dt) { clock += dt; if ((t += dt) < 5) return; for (const [k, v] of places) { const n = v * Math.exp(-t / 1500); n > 0.1 ? places.set(k, n) : places.delete(k); } t = 0; }

  /** Seconds until the next car is on the line a-b across the road. */
  function quiet(cars, a, b) {
    const mx = (a.x + b.x) / 2, mz = (a.z + b.z) / 2, half = Math.hypot(b.x - a.x, b.z - a.z) / 2 + 1.5; let best = 1e9;
    for (const k of cars) {
      const v = k.velocity, sp = v ? Math.hypot(v.x, v.z) : 0; if (sp < 1) continue; const dx = mx - k.position.x, dz = mz - k.position.z; if (dx * dx + dz * dz > 14400) continue;
      const along = (dx * v.x + dz * v.z) / sp, long = (k.size?.length || 4.4) / 2; if (along < -long - 1 || Math.abs(dx * v.z - dz * v.x) / sp > half) continue;
      const brake = -(k.accel || 0); if (brake > 0.8 && (sp * sp) / (2 * brake) < along - long - 1) continue; // stands still before it gets here
      best = Math.min(best, Math.max(0, (along - long) / sp));
    } return best;
  }
  function clear(cars, a, b) { // no car stands in the way
    const dx = b.x - a.x, dz = b.z - a.z, l = Math.hypot(dx, dz) || 1; for (const k of cars) {
      if (k.velocity && Math.hypot(k.velocity.x, k.velocity.z) > 1) continue; const px = k.position.x - a.x, pz = k.position.z - a.z; if (px * px + pz * pz > 900) continue;
      const s = Math.sin(k.heading), q = Math.cos(k.heading), half = (k.size?.length || 4.4) / 2, along = (px * dx + pz * dz) / l, side = (px * dz - pz * dx) / l, r = 0.45 + Math.abs((s * dz - q * dx) / l) * half + Math.abs((q * dz + s * dx) / l) * (k.size?.width || 1.75) / 2;
      if (along > -r && along < l + r && Math.abs(side) < r) return false;
    } return true;
  }
  /** Straight over the road somebody walks along, if there is a pavement on the other side. */
  function across(o, cars) {
    const C = crowd(), road = city.roadAt?.(o.x, o.z, o.y), e = edge(o.x, o.z), h = 0.6; if (!road || e === null || e < 0.3 || e > 4 || road.width < 3 || road.width > 17) return null;
    const a = edge(o.x + h, o.z), b = edge(o.x - h, o.z), c = edge(o.x, o.z + h), d = edge(o.x, o.z - h); if (a === null || b === null || c === null || d === null) return null; const l = Math.hypot(a - b, c - d); if (l < 0.6) return null; const gx = (a - b) / l, gz = (c - d) / l;
    const on = (m) => ({ x: o.x - gx * m, z: o.z - gz * m }), from = on(e - 0.45), to = on(e + road.width + 1.1), end = edge(to.x, to.z); if (end === null || end < 0.5 || Math.abs((city.heightAt?.(to.x, to.z, o.y) ?? o.y) - o.y) > 0.4) return null;
    const wide = Math.hypot(to.x - from.x, to.z - from.z); for (let i = 0; i <= 8; i++) if (!C.free(from.x + (to.x - from.x) * i / 8, from.z + (to.z - from.z) * i / 8, 0.4)) return null;
    return clear(cars, from, to) ? { from, to, wide, wait: 0, going: false, at: clock, last: clock } : null;
  }
  function go(p, x, z, l, gait) { p.fx = x / l; p.fz = z / l; p.gait = gait; p.flee = 0.45; p.stop = 0; p.face = null; }
  function stop(p) { p.cross = p.visit = null; p.c.waits = false; }

  /** What this person does in the street now. true: nothing else to decide. */
  function walk(p, cars) {
    const c = p.c, pos = c.position, t = p.who.person.traits;
    if (p.visit) { // on the way to somebody who was hurt
      const v = p.visit, who = v.who; if (clock < v.from) return false; if (v.on && p.flee > 0.6) { p.visit = null; c.act = null; return false; } /* frightened away */ v.on = true; if (who) { const o = (who.mode === 'ragdoll' && who.ragdoll?.p?.mid?.x) || who.position; if (Number.isFinite(o.x)) { v.x = o.x; v.z = o.z; } } const dx = v.x - pos.x, dz = v.z - pos.z, l = Math.hypot(dx, dz) || 1; if (clock > v.until || l > 30 || (who?.alive && who.mode === 'move' && clock > v.from + 4)) { p.visit = null; c.act = null; c.lookAt = null; p.stop = 0; return false; }
      if (l > v.near) { if (l > v.near + 0.5 || !v.there) { v.there = false; go(p, dx, dz, l, 'run'); return true; } } v.there = true; p.flee = 0; p.stop = 0.5; p.face = Math.atan2(dx, dz); c.lookAt = (p.eye ||= new T.Vector3()).set(v.x, pos.y + 0.3, v.z); c.act = v.phone ? (p.sex === 'f' ? 'fPhone' : 'phone') : null; return true; }
    if (p.flee > 0.6) { p.cross = null; return false; } // somebody or something frightened them
    const w = p.cross; if (w) {
      const dt = Math.min(0.5, clock - w.last), goal = w.going ? w.to : w.from, dx = goal.x - pos.x, dz = goal.z - pos.z, l = Math.hypot(dx, dz) || 1e-3; w.last = clock; if (clock - w.at > 70) { stop(p); return false; }
      if (w.going) { if (l < 0.5) { stop(p); stats.crossed++; me.gap = Math.max(1, me.gap - 0.01); touch(); p.crossT = clock + 40; p.flee = 0; if (Math.random() < 0.5) p.dir = -p.dir; return false; } go(p, dx, dz, l, quiet(cars, pos, w.to) < l / 1.4 + 1 ? 'run' : 'walk'); return true; } // hurries once a car is in sight
      if (l > 0.35 && !w.there) { go(p, dx, dz, l, 'walk'); return true; }
      w.there = true; w.wait += dt; c.waits = true; p.flee = 0; p.stop = 0.5; const ox = w.to.x - pos.x, oz = w.to.z - pos.z, side = Math.floor(w.wait * 0.7) % 2 ? -1 : 1; p.face = Math.atan2(ox, oz); c.lookAt = (p.eye ||= new T.Vector3()).set(pos.x + ox + oz * side, pos.y + 1.5, pos.z + oz - ox * side); // left, right, left again
      const need = w.wide / 1.35 + me.gap * (0.7 + 0.6 * t.care) - 0.6 * t.hurry - Math.min(0.5, w.wait * 0.03);
      if (w.wait > 0.8 + 1.5 * t.care && quiet(cars, pos, w.to) > need && clear(cars, pos, w.to)) { w.going = true; if (w.wait > 5) stats.waited++; c.waits = false; c.lookAt = null; } else if (w.wait > 15 + 25 * t.patience) { stop(p); c.lookAt = null; p.stop = 0; p.crossT = clock + 30; }
      return true; }
    if (p.flee > 0 || p.stop > 0 || p.pair || c.speed < 0.4) return false; const bad = danger(pos);
    if (bad > 0.8 && clock > (p.turnT || 0)) { p.turnT = clock + 25; if (Math.random() < clamp(bad * 0.4 * (0.5 + t.care))) p.dir = -p.dir; } // somebody was run over here
    if (clock > (p.crossT ??= clock + rnd(0, 6))) { p.crossT = clock + 1; if (bad < 0.8 && Math.random() < 0.05) { p.cross = across(pos, cars); if (p.cross) { c.act = null; p.keep = false; } else p.crossT = clock + 5; } }
    return false;
  }
  /** A car came too close while somebody was on the road. */
  function close(p) { if (!p.cross?.going) return; stats.near++; me.gap = Math.min(4, me.gap + 0.12); touch(); }
  /** Somebody was run over at `o`. p: that person, or null. Those around come to help, look, or keep running. Returns who can call for help. */
  function struck(p, o, who, list) {
    stats.struck++; const k = key(o.x, o.z); places.set(k, Math.min(5, (places.get(k) || 0) + 1)); if (p) { if (p.cross) me.gap = Math.min(4, me.gap + 0.4); stop(p); } touch(); let n = 0, calls = null;
    for (const q of list) { const w = q.who?.person, d = Math.hypot(q.c.position.x - o.x, q.c.position.z - o.z); if (!w || q === p || q.guest || !q.c.alive || q.c.mode !== 'move' || q.bout || q.visit || d > 18 || n >= 4) continue; const t = w.traits; if (Math.random() > t.courage + 0.35 || Math.max(t.kind, t.curious) < 0.4) continue;
      n++; crowd().part(q); q.cross = null; const phone = !calls && t.care > 0.35; if (phone) calls = q; const from = clock + rnd(1, 2.6); q.visit = { x: o.x, z: o.z, who, from, until: from + rnd(10, 20), near: 2.3 + (w.id % 5) * 0.25, phone }; }
    return calls;
  }
  return me;
}
