// Plugin (plugins.json, after minds/minds.js): scooter couriers of two services in the traffic, and the courier job for the player (job.js).
// The scooters are ordinary vehicles of game.traffic (types kuryer1, kuryer2, `two: true`). Far away the rider is part of the vehicle's own shape;
// near the player a real person takes his place: he rides, puts a foot down at the lights, stops at the kerb, carries the order to a door, comes back, falls off when hit and gets up again.
import { dressCourier } from './outfit.js';
import { createJob } from './job.js';

const NEAR = 46, FAR = 62, rnd = (a, b) => a + Math.random() * (b - a), wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a)), gap = (a, b) => Math.hypot(a.x - b.x, a.z - b.z);
export const credits = [{ title: 'Skuter „Chumoli“, kuryerlar va qutilar', source: '', author: 'Tashkent Stories', license: 'MIT', licenseUrl: '' }];

export async function create({ THREE: T, GLTFLoader, game, base }) {
  const riders = new Map(), city = game.city, stats = { errands: 0, done: 0, falls: 0, no: {} }; let crowd = null, before = null, clock = 0, gone = false;
  const job = await createJob({ THREE: T, GLTFLoader, game, base });

  // ---------- what character.js reads to sit somebody on a two-wheeler
  function saddle(v) {
    if (v.saddled) return; v.saddled = true; v.bike = v.stepThrough = true; v.seat = new T.Vector3(0, 0.745, -0.3); v.grips = { L: new T.Vector3(0.302, 0.999, 0.32), R: new T.Vector3(-0.302, 0.999, 0.32) }; v.pegs = { L: new T.Vector3(0.125, 0.305, 0.1), R: new T.Vector3(-0.125, 0.305, 0.1) };
    v.pickUp = (s) => { v.down = false; v.fell = 1 - s; }; Object.defineProperty(v, 'rider', { configurable: true, get: () => v.riding, set: (on) => { v.riding = !!on; } });
  }

  // ---------- a person for the scooters close by
  const world = (v, x, z) => ({ x: v.position.x + Math.cos(v.heading) * x + Math.sin(v.heading) * z, z: v.position.z - Math.sin(v.heading) * x + Math.cos(v.heading) * z });
  function seat(v) {
    saddle(v); const w = v.who && v.who.look?.[0] === 'm' ? v.who : null, at = world(v, 0.8, 0), p = crowd.add({ ...at, face: v.heading }, { name: Math.random() < 0.5 ? 'm2' : 'm3', wear: [], height: w?.height || rnd(1.7, 1.82), pace: rnd(1.0, 1.15), person: v.who || undefined }); if (!p) return;
    const r = { v, p, c: p.c, dress: null, state: 'wait', t: 0, plan: null, next: clock + rnd(0.5, 9), try: 0 }; { const hurt = p.c.hurt; p.c.hurt = (n, ...a) => hurt(r.state === 'fallen' ? n * r.soft : n, ...a); } r.soft = 1; p.courier = r; p.keepBusy = true; riders.set(v, r); r.throw = (vel, dv) => fall(r, vel, dv); v.onThrow = r.throw;
  }
  function unseat(r, keep = false) { riders.delete(r.v); const v = r.v; if (v.guest) { v.man = false; v.onThrow = null; r.p.courier = null; if (!r.p.dead) crowd.drop(r.p); return; } v.man = false; v.onThrow = null; if (!keep) { if (!v.down && !v.wrecked) { v.riding = true; if (v.errand) game.traffic.traffic.pullOut(v); } else v.empty = true; } r.p.courier = null; if (!r.p.dead && !keep) crowd.drop(r.p); }
  function mount(r) { const { c, v } = r; r.dress ||= dressCourier(T, c, v.brand); c.car = v; c.mode = 'seat'; c.speed = 0; v.man = true; v.riding = true; r.state = 'ride'; }
  function fall(r, vel, dv = 3) { // a helmet and a thick jacket: an ordinary fall is not the end
    const { c, v } = r; v.onThrow = r.throw; r.plan = null; if (c.car !== v) return; stats.falls++; r.soft = dv > 9 ? 1 : 0.25; if (dv <= 9) vel = vel.clone().multiplyScalar(0.7); c.car = null; r.state = 'fallen'; r.t = 0; c.knockDown(vel); r.dress?.bag(false); }

  // ---------- a delivery: a place at the kerb ahead with a door behind the pavement
  function errand(v) {
    const l = v.path[0], t = game.traffic.traffic, why = (k) => (stats.no[k] = (stats.no[k] || 0) + 1); if (!v.onRails || !l?.lane || v.errand || v.speed < 2) return why('lane'), null; if (l.i !== l.n - 1) return why('left'), null;
    for (let n = 0; n < 3; n++) {
      const s = v.s + rnd(20 + v.speed * 1.5, 60); if (s > l.L - 12) { why('end'); continue; } const o = t.at(l, s), rx = -o[4], rz = o[3]; let e = null;
      for (let d = 0.6; d < 9; d += 0.25) { const q = city.roadAt(o[0] + rx * d, o[1] + rz * d, o[2]); if (!q || q.dist > q.width / 2) { e = d; break; } } if (e === null || e < 1) { why('edge'); continue; }
      const shift = e - 0.5, kx = o[0] + rx * shift, kz = o[1] + rz * shift; if (city.collide(kx, kz, 0.6, o[2] + 0.5) || game.cars.some((c) => c !== v && Math.hypot(c.position.x - kx, c.position.z - kz) < 4.5)) { why('taken'); continue; }
      // out over the pavement: up to a wall he rings at the door, otherwise the customer comes down and he waits a few steps from the kerb
      let wall = false, last = null; const reach = e + rnd(3.5, 6.5), path = []; for (let d = e + 0.6; d < e + 26; d += 0.35) { const x = o[0] + rx * d, z = o[1] + rz * d; if (Math.abs(city.heightAt(x, z, o[2] + 0.5) - o[2]) > 0.5) break; const q = d > e + 3 && city.roadAt(x, z, o[2]); if (q && q.dist < q.width / 2) break; if (city.collide(x, z, 0.4, o[2] + 0.9)) { wall = [1, 2].every((m) => city.collide(x + rx * m, z + rz * m, 0.4, o[2] + 0.9)); break; } path.push({ x, z, d }); }
      last = path.at(-1); const door = !last || last.d - e < 2.5 ? null : wall ? last : path.filter((q) => q.d <= reach).at(-1);
      if (!door) why('door'); if (door && t.pullIn(v, s, shift)) return { door, face: wall ? Math.atan2(rx, rz) : Math.atan2(rx, rz) + rnd(-1.2, 1.2) };
    } return null;
  }
  // steps towards a place; true once there
  function walk(r, to, near = 0.45) { const p = r.p, q = r.c.position, dx = to.x - q.x, dz = to.z - q.z, d = Math.hypot(dx, dz); if (d < near) { p.stop = 1; return true; } let x = dx / d, z = dz / d; for (const c of [...crowd.list.map((o) => o.c), game.hero]) { if (!c || c === r.c || c.car) continue; const ex = c.position.x - q.x, ez = c.position.z - q.z, e = Math.hypot(ex, ez); if (e < 1.5 && e > 0.01 && (ex * x + ez * z) / e > 0.4) { x += -dz / d * 0.8; z += dx / d * 0.8; const l = Math.hypot(x, z); x /= l; z /= l; } } p.x = x; p.z = z; p.stop = 0; p.gait = 'walk'; p.face = null; return false; }

  // called about five times a second in place of the usual pedestrian thoughts
  function lead(r) {
    const { p, c, v } = r, t = game.traffic.traffic; r.t += 0.23; if (!c.alive) { if (!v.down && !v.errand && r.state === 'ride') t.topple(v); v.stalled = true; return true; }
    if (p.flee > 0) { p.x = p.fx; p.z = p.fz; return true; } if (c.mode !== 'move') { p.stop = 1; return true; } // riding, falling, getting up, on or off
    if (v.burning || v.wrecked || v.gone) { v.empty = true; unseat(r, true); crowd.scare(c.position, 1, 6); return false; }
    if (r.state === 'ride') { v.down ? (r.state = 'back') : t.topple(v); r.t = 0; }
    if (r.state === 'fallen') { p.stop = 1; if (r.t > 2) { r.state = 'back'; r.t = 0; } return true; }
    if (r.state === 'off') { r.state = 'behind'; r.t = 0; r.dress?.bag(true); }
    if (r.state === 'behind' && (walk(r, world(v, 0.55, -1.75), 0.5) || r.t > 5)) { r.state = 'door'; r.t = 0; }
    if (r.state === 'door' && (walk(r, r.plan.door) || r.t > 26)) { r.state = 'ring'; r.t = 0; r.wait = rnd(6, 9); p.face = r.plan.face; c.act = Math.random() < 0.6 ? 'phone' : 'text'; }
    if (r.state === 'ring') { p.stop = 1; p.face = r.plan.face; if (r.t > r.wait) { c.act = null; p.face = null; r.dress?.bag(false); r.state = 'back'; r.t = 0; stats.done++; } return true; }
    if (r.state === 'back') { // round the tail of the scooter to its left side
      const s = Math.sin(v.heading), k = Math.cos(v.heading), dx = c.position.x - v.position.x, dz = c.position.z - v.position.z, side = dx * k - dz * s, along = dx * s + dz * k, left = side > 0.35; const there = left || r.round ? walk(r, world(v, 0.72, -0.3), 0.55) : (walk(r, world(v, along < -1 ? 0.75 : -0.7, -1.75), 0.5) && along < -1 && (r.round = true), false);
      if (there || (left && Math.hypot(dx, dz) < 1.6 && r.t > 12)) { r.round = false; c.act = null; v.velocity.length() < 1 && c.enter(v); r.state = 'on'; r.t = 0; } if (r.t > 45) { crowd.drop(p); unseat(r); } return true; }
    if (r.state === 'on' && r.t > 3) { r.state = 'back'; r.t = 0; }
    return true;
  }
  function follow(r, dt) { // every frame
    const { v, p, c } = r, t = game.traffic.traffic; if (v.guest) return unseat(r); /* another player's browser goes on with it */ if (p.dead) return unseat(r); if (v.gone) { crowd.drop(p); return unseat(r); } if (!p.ok) return;
    const d = gap(v.position, game.player.position); if (r.state === 'wait') return mount(r); const far = r.state === 'ride' ? FAR : 88; if (d > far && gap(c.position, game.player.position) > far) return unseat(r);
    r.dress.hang(); if ((r.look = (r.look || 0) - dt) < 0) { r.look = 1; r.dress.again(); }
    if (c.car === v && c.mode === 'seat') {
      if (r.state === 'on' || r.state === 'back') { r.state = 'ride'; r.next = clock + rnd(18, 45); v.riding = true; v.onThrow = r.throw; if (v.errand) t.pullOut(v); else if (!v.wrecked && !v.burning) { if (v.health < 25) v.health = 40; v.stalled = false; v.rest = Math.max(v.rest, 1.8); } }
      else if (r.state === 'stop' && v.errand?.at && c.exit()) { r.state = 'off'; r.t = 0; }
      else if (r.state === 'stop' && !v.errand) { r.state = 'ride'; r.next = clock + rnd(6, 14); }
      else if (r.state === 'ride' && clock > r.next && d < 40) { r.plan = errand(v); if (r.plan) { stats.errands++; r.state = 'stop'; } else r.next = clock + 0.7; }
    }
  }

  const mind = (p, cars, hero) => (p.courier && !p.bout ? lead(p.courier) : before?.(p, cars, hero));
  const plugin = {
    credits, riders, stats, job,
    step(dt) {
      clock += dt; job.step(dt); const traffic = game.traffic; if (!traffic || !game.crowd?.add || gone) return; if (crowd !== game.crowd) { crowd = game.crowd; before = null; } if (crowd.mind !== mind) { before = crowd.mind; crowd.mind = mind; }
      const me = game.player.position, busy = !!game.modes?.match; for (const r of [...riders.values()]) follow(r, dt); if (busy) return;
      if ((plugin.wait = (plugin.wait || 0) - dt) < 0) { plugin.wait = 0.4; for (const v of traffic.vehicles) if (v.two && v.brand && !v.guest && !riders.has(v) && !v.empty && !v.gone && !v.down && !v.wrecked && v.onRails && v.riding && riders.size < (game.touch ? 2 : 4) && gap(v.position, me) < NEAR) { seat(v); break; } }
    },
    onReset() { for (const r of [...riders.values()]) unseat(r); job.onReset?.(); }, onTake: (c) => job.onTake(c),
    dispose() { gone = true; for (const r of [...riders.values()]) unseat(r); if (crowd && crowd.mind === mind) crowd.mind = before; job.dispose(); if (game.couriers === plugin) game.couriers = null; },
  };
  game.couriers = plugin; return plugin;
}
