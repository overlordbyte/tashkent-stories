// Self-driving street traffic. Vehicles exist only near the player: they appear out of sight, follow lanes, keep distance,
// obey lights and right of way, brake for people and cars, go round obstacles, and become loose bodies when they are hit.
import { createNetwork, at, project } from './network.js';
import { createFleet, paintOf, TYPES } from './fleet.js';
import { createLights } from './lights.js';
import { createTrafficSound } from './sound.js';
import { collideCars } from './contact.js';
import { createParked, PARKED } from './parked.js';

const clamp = (v, a, b) => (v < a ? a : v > b ? b : v), rnd = (a, b) => a + Math.random() * (b - a), wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a)), smooth = (t) => { t = clamp(t, 0, 1); return t * t * (3 - 2 * t); };
const BUSY = [0, 0, 0.3, 1.3, 2.2, 3, 3.2]; // how much of the traffic a road of each rank gets
const STEP = 2.5; // spacing of the points a driver looks at along the path

export function createTraffic({ THREE, GLTFLoader, scene, city, camera, specs, cars: catalog = {}, base, carBase, count = 34, shadows = true, reach = 230, types, onHit = null }) {
  const V3 = THREE.Vector3, list = [], solids = [], me = { vehicles: list, count, step, reset, take, give, dispose, contact: true, onRedLight: null, onHit: null, onHonk: null, onThrow: null, pilot: null, release: (v) => loosen(v), pullIn: (v, s, shift) => pullIn(v, s, shift), pullOut: (v) => pullOut(v), topple: (v, dv = 3) => { loosen(v); topple(v, dv); }, at, horn: (v, t) => horn(v, t), skip: null, guest, show, claim, share: null, stats: { crashes: 0, runs: 0 }, trouble: new Map(), avoid };
  const SOOT = new THREE.Color('#0b0a09');
  let clock = (Date.now() / 1000) % 86400, frame = 0, spawnT = 0, fresh = 0, ids = 0, nearby = [], nearbyT = 0, centre = { x: 1e9, z: 1e9 }, sirens = []; const lines = new WeakMap();
  const net = createNetwork({ base, now: () => clock }), fleet = createFleet({ THREE, GLTFLoader, scene, carBase, specs, cars: catalog, shadows, types }), lights = createLights({ THREE, scene, net, shadows, city, zebras: () => net.zebras }), sound = createTrafficSound(); const bend = fleet.dent; fleet.dent = (v, p, d, sev) => { bend(v, p, d, sev); if (!v.guest) me.share?.dented(v, p, d, sev); };
  Object.defineProperty(me, 'demand', { get: () => nearby.sum || 0 }); Object.assign(me, { net, fleet, lights, sound }); if (city) city.lights = lights; // posts of the traffic lights, see car/posts.js
  const o5 = [0, 0, 0, 0, 0], M = new THREE.Matrix4(), Qa = new THREE.Quaternion(), Eu = new THREE.Euler(0, 0, 0, 'YXZ');

  // ---------------------------------------------------------------- the path: lane, turn, lane, turn, ...
  const mapLane = (from, e, ang, bus) => { const m = net.laneCount(e); return bus || (ang > 0.6 && Math.abs(ang) < 2.4) ? m - 1 : ang < -0.6 ? 0 : from.n === 1 ? (m > 1 ? (Math.random() * m) | 0 : 0) : Math.round((from.i / (from.n - 1)) * (m - 1)); };
  const need = (l, ang) => (ang > 0.6 ? l.n - 1 : ang < -0.6 ? 0 : -1); // lane a turn has to be made from
  function choose(v, l) {
    const o = net.options(l); let sum = 0; const w = o.map(([e, , a]) => { const want = need(l, a); let k = BUSY[e.rank] * (Math.abs(a) < 0.5 ? 2.4 : Math.abs(a) > 2.4 ? 1e-5 : a > 0 ? 1 : 0.7); if (want >= 0 && want !== l.i && l.L < 40 + 30 * Math.abs(want - l.i)) k *= 0.03; if (v.big && e.rank < 3) k *= 1e-4; k /= Math.min(10, 1 + 1.5 * (me.trouble.get(e.id) || 0)); sum += k; return k; });
    let r = Math.random() * sum; for (let i = 0; i < o.length; i++) if ((r -= w[i]) <= 0) return o[i]; return o[o.length - 1] || null;
  }
  /** Drivers were stuck or hit in this street not long ago: whoever can, takes another one, until it is forgotten (half of it in about 3.5 minutes). */
  function avoid(v, much) { const e = v.guest || v.wasParked ? null : v.path[0]?.lane && v.path[0].e; if (e) me.trouble.set(e.id, Math.min(8, (me.trouble.get(e.id) || 0) + much)); }
  function extend(v) {
    let ahead = -v.s; for (const p of v.path) ahead += p.L;
    while (ahead < 100 && v.path.length < 14) { const l = v.path[v.path.length - 1], n = (v.path.length === 1 && v.next) || choose(v, l); if (!n) { v.end = true; return; } if (v.path.length === 1) v.next = n; const b = net.lane(n[0], n[1], mapLane(l, n[0], n[2], v.bus)), t = net.turn(l, b); t.want = need(l, n[2]); v.path.push(t, b); ahead += t.L + b.L; } v.end = false;
  }
  // sideways offset from the path, for changing lanes and passing obstacles: a smooth move, optionally held and undone
  const off = (v, d) => { const q = v.side, x = q.done + d; return q.hold !== null && x > q.hold ? q.to * (1 - smooth((x - q.hold) / q.len)) : q.from + (q.to - q.from) * smooth(x / q.len); };
  const swerve = (v, from, to, len, hold = null) => { v.side = { from, to, len, hold, done: 0 }; };
  function pathAt(v, d, o) { let s = v.s + d, i = 0; while (i < v.path.length - 1 && s > v.path[i].L) s -= v.path[i++].L; at(v.path[i], s, o); const k = off(v, d) + v.hug; if (k) { o[0] -= o[4] * k; o[1] += o[3] * k; } return o; }
  function look(v, D, into) { const n = Math.ceil(D / STEP); into.length = 0; for (let i = 0; i <= n; i++) { pathAt(v, i * STEP, o5); into.push(o5[0], o5[1]); } return into; }

  // ---------------------------------------------------------------- making and removing vehicles
  function make(type, l, s, speed) { // l null: a guest, moved by show()
    const spec = fleet.spec(type), T = { ...catalog[type], ...TYPES[type] }, object = new THREE.Object3D(), wb = spec.wheelbase, mid = spec.bodyCentre || 0;
    const v = { id: ++ids, gid: (Math.random() * 0xffffffff) >>> 0 || 1, traffic: true, big: !!(T.bus || T.big), locked: true, type, spec, bus: !!T.bus, name: type, object, position: object.position, velocity: new V3(), heading: 0, speed, accel: 0, size: spec.size, mass: spec.mass, centre: mid, seat: new V3(...T.seat), wb, nose: spec.size.length / 2 + mid - wb / 2,
      paint: new THREE.Color(paintOf(type)), color: '', lamp: [0, 0, 0, 0], chassis: new THREE.Matrix4(), roll: Math.random() * 6, wheelTurn: 0, drop: [0, 0, 0, 0], path: [l], s, next: null, side: { from: 0, to: 0, len: 1, hold: null, done: 0 }, front: [0, 0, 0], rear: [0, 0, 0],
      temper: T.bus || T.big ? rnd(0.72, 0.86) : rnd(0.8, 1.12), pull: T.bus || T.big ? 1.1 : rnd(1.5, 2.3), headway: T.bus || T.big ? 1.7 : rnd(1, 1.6), ahead: [], think: Math.random() * 0.1, lead: null, stop: 1e9, hold: '', wait: 0, stuck: 0, limit: 99, ignore: null, ignoreT: 0, honkT: rnd(2.5, 5), dwell: 0, served: -1, pitch: 0, lean: 0, spin: 0,
      two: !!T.two, brand: T.brand || 0, riding: true, down: false, fell: 0, hug: 0, errand: null, onThrow: null,
      onRails: true, stalled: false, health: 100, blow: new specs.Blow(), burning: false, wrecked: false, burn: 0, fierce: 0, rest: 0, seen: false, eyeDist: 99, own: null, struck: (...a) => { if (mine(v)) struck(v, ...a); }, shove: (x, z) => { if (Math.hypot(x, z) > 0.002 && mine(v)) shove(v, x, z); }, applyImpulse: (j, p) => { const dv = Math.hypot(j.x, j.z) / v.mass; if (dv > 0.35 && mine(v)) struck(v, j.x, j.z, p?.x ?? v.position.x, p?.z ?? v.position.z, j.x / dv / v.mass, j.z / dv / v.mass, dv); }, damage: (sev) => { if (mine(v)) wear(v, 24.4 * sev); } };
    if (v.two && l && l.e.rank < 5) v.hug = Math.min(0.7, Math.max(0, net.span(l.e).w / 2 - 0.8)); // rides a little to the right of the middle
    v.color = '#' + v.paint.getHexString(); if (!l) { v.path = []; list.push(v); return v; } extend(v); pathAt(v, 0, o5); v.front = [o5[0], o5[1], o5[2]]; v.rear = [o5[0] - o5[3] * wb, o5[1] - o5[4] * wb, o5[2]]; pose(v, 0); list.push(v); return v;
  }
  function remove(v, taken = false) { const i = list.indexOf(v); if (i >= 0) list.splice(i, 1); fleet.free(v); v.gone = true; me.share?.removed(v, taken === true); }
  // ---------- vehicles that another player's browser drives (multiplayer/share.js). v.guest is that player's id.
  // They stand in `list` like all others, so drivers, walkers and drawing know them; only show() moves them, until claim() makes them ours.
  function guest(o) { if (!fleet.types.includes(o.type)) return null; if (!fleet.ready(o.type)) { fleet.want(o.type); return null; } // the next message about it finds it loaded
    const v = make(o.type, null, 0, o.speed); v.guest = o.owner; v.paint.set(o.color); v.color = o.color; v.position.set(o.x, o.y, o.z); v.heading = o.heading; return v; }
  function show(v, o, dt) { // o: x, y, z, heading, speed, vx, vz, accel
    const s = Math.sin(o.heading), k = Math.cos(o.heading), h = v.wb / 2; v.accel = o.accel || 0; v.spin = dt ? clamp(wrap(o.heading - v.heading) / dt, -7, 7) : 0; const st = Math.abs(o.speed) > 0.5 ? clamp(Math.atan(v.wb * v.spin / o.speed), -0.6, 0.6) : v.wheelTurn; v.wheelTurn += (st - v.wheelTurn) * Math.min(1, dt * 6);
    v.position.set(o.x, o.y, o.z); v.heading = o.heading; v.speed = o.speed; v.velocity.set(o.vx, 0, o.vz); v.front = [o.x + s * h, o.z + k * h, o.y]; v.rear = [o.x - s * h, o.z - k * h, o.y]; v.roll += (o.speed * dt) / v.spec.wheel.radius; seat(v, dt, 0, v.accel, o.speed * v.spin);
  }
  /** From now on this browser drives it. */
  function claim(v) { if (!v.guest) return; const sp = v.speed, rails = v.onRails && !v.stalled; v.guest = null; v.off = 0; v.think = 0; v.s = 0; v.next = null; v.onRails = false; v.lead = null; v.side = { from: 0, to: 0, len: 1, hold: null, done: 0 }; if (rails && sp > -0.5) { rejoin(v); if (v.onRails) { v.speed = Math.max(0, sp); v.side.len = clamp(sp * 2, 8, 30); } } }
  // a parked car was touched: from now on it is a vehicle like the others, with nobody in it. Its alarm blinks for a while
  function promote(c) {
    const v = make(c.type, null, 0, 0), s = Math.sin(c.heading) * v.wb / 2, k = Math.cos(c.heading) * v.wb / 2, p = c.position; Object.assign(v, { gid: c.gid, color: c.color, heading: c.heading, roll: c.roll, wheelTurn: c.wheelTurn, plate: c.plate, wasParked: true, empty: true, stalled: true, onRails: false, alarm: 12, front: [p.x + s, p.z + k, p.y], rear: [p.x - s, p.z - k, p.y] });
    v.paint.copy(c.paint); v.position.copy(p); seat(v, 0, 0, 0, 0); return v;
  }
  const mine = (v) => { if (v.guest) me.share?.grab(v); return !v.guest; }; // before anything here changes it
  // Not all types at once: besides the core ones a few take turns, so that memory and draw calls stay small and the streets still change.
  const small = count < 20, GROUPS = { car: small ? 2 : 5, super: small ? 1 : 3, work: small ? 1 : 2 }, TURN = 18, cast = { car: [], super: [], work: [] }, bags = { car: [], super: [], work: [] }, met = new Set(); let castT = TURN;
  const groupOf = (t) => TYPES[t].group || 'car', onStage = (t) => TYPES[t].core || cast[groupOf(t)].includes(t);
  function next(g) { // everybody in the group has a turn before anybody has a second one
    const bag = bags[g], ok = (t) => !fleet.failed(t) && !cast[g].includes(t); let i = bag.findIndex(ok);
    if (i < 0) { bag.length = 0; for (const t of fleet.types) if (!TYPES[t].core && groupOf(t) === g) bag.splice((Math.random() * (bag.length + 1)) | 0, 0, t); i = bag.findIndex(ok); if (i < 0) return false; } const t = bag.splice(i, 1)[0]; cast[g].push(t); met.delete(t); fleet.want(t); return true;
  }
  function recast(dt) {
    if ((castT -= dt) <= 0) { castT = TURN; const now = new Set(list.map((v) => v.type)); if (now.size < (small ? 10 : 18)) for (const g in GROUPS) { const i = cast[g].findIndex((t) => met.has(t)); if (i >= 0 && cast[g].length >= GROUPS[g]) cast[g].splice(i, 1); } } // only who has been on the street makes room
    for (const g in GROUPS) { cast[g] = cast[g].filter((t) => !fleet.failed(t)); while (cast[g].length < GROUPS[g] && next(g)); }
  }
  const parked = createParked({ THREE, city, net, fleet, promote, small, blocked: (x, z) => !!me.blocked?.(x, z) }); me.parked = parked; for (const t of PARKED) fleet.want(t);
  const weight = (t) => TYPES[t].share * (!TYPES[t].core && !met.has(t) ? 2.5 : 1);
  function pickType(rank, room) {
    const buses = list.filter((v) => v.bus).length, ok = fleet.types.filter((t) => { const T = TYPES[t]; return onStage(t) && fleet.ready(t) && (!T.bus || (rank >= 4 && buses < Math.max(1, me.count / 9))) && (!T.big || rank >= 3) && (!fleet.tow(t) || (rank >= 4 && room > 26)) && !(T.most && list.filter((v) => v.type === t).length >= T.most); });
    let sum = 0; for (const t of ok) sum += weight(t); let r = Math.random() * sum; for (const t of ok) if ((r -= weight(t)) <= 0) return t; return ok[0];
  }
  function spawn(c, first) {
    if (!nearby.length) return false;
    for (let k = 0; k < 8; k++) {
      let r = Math.random() * nearby.sum, e = nearby[0].e; for (const q of nearby) if ((r -= q.w) <= 0) { e = q.e; break; }
      const dirs = e.ow ? [1] : [1, -1]; let dir = dirs[(Math.random() * dirs.length) | 0], l = net.lane(e, dir, (Math.random() * net.laneCount(e)) | 0); if (l.L < 14) continue; const s = rnd(7, l.L - 3); at(l, s, o5); let [x, z, h, dx, dz] = o5; const d = Math.hypot(x - c.x, z - c.z);
      if (d > reach || d < (first ? 28 : 55) || me.share?.room(x, z) === false) continue; if (dirs.length > 1 && !first && (x - c.x) * dx + (z - c.z) * dz > 0 && Math.random() < 0.6) { dir = -dir; l = net.lane(e, dir, 0); at(l, Math.min(s, l.L - 3), o5); [x, z, h, dx, dz] = o5; }
      if (!first && fleet.sees(x, h + 1, z, 7) && d < reach * 0.82) continue; // never pops up in view
      const type = pickType(e.rank, s); if (!type) return false; const len = fleet.spec(type).size.length + (fleet.tow(type)?.length || 0) * 2; let ok = true; for (const o of solids) if (Math.hypot(o.x - x, o.z - z) < o.hl + len / 2 + (first ? 5 : 12)) { ok = false; break; } if (!ok) continue; if (TYPES[type].bus) l = net.lane(e, dir, l.n - 1);
      const v = make(type, l, Math.min(s, l.L - 3), e.speed * (first ? 0.5 : 0.75)); met.add(type); addSolid(v); return true;
    } return false;
  }

  // ---------------------------------------------------------------- what drivers see
  function addSolid(c, ref = c) { if (c.van) addSolid(c.van, c); const s = Math.sin(c.heading), k = Math.cos(c.heading), m = c.centre || 0, w = c.size.width / 2, l = c.size.length / 2, n = Math.max(1, Math.round(l / w)), q = { ref, x: c.position.x + s * m, z: c.position.z + k * m, y: c.position.y, s, k, hl: l, r: w, d: [], vx: c.velocity.x, vz: c.velocity.z, car: true }; for (let i = 0; i < n; i++) q.d.push(n > 1 ? -l + w + (2 * (l - w) * i) / (n - 1) : 0); solids.push(q); }
  function addPerson(c, hero) { const h = c.heading, v = c.speed || 0, p = c.position; solids.push({ ref: c, x: p.x, z: p.z, y: p.y, s: Math.sin(h), k: Math.cos(h), hl: 0.3, r: 0.3, d: [0, Math.min(2.4, Math.abs(v) * 0.8)], vx: Math.sin(h) * v, vz: Math.cos(h) * v, car: false, hero }); }
  // nearest thing on the path: {gap, speed along the path, ref}
  function scan(v, A, extra = 0) {
    const n = A.length / 2 - 1, half = v.size.width / 2, D = n * STEP + 8; let best = null; const fx = v.front[0], fz = v.front[1];
    for (const o of solids) {
      const c = o.ref; if (c === v || Math.abs(o.y - v.position.y) > 2.5) continue; if ((c === v.ignore && v.ignoreT > 0) || (v.slip > clock && v.slipBy.has(c))) continue; const R = o.hl + D; if ((o.x - fx) ** 2 + (o.z - fz) ** 2 > R * R) continue;
      const wide = half + o.r + (o.car ? 0.22 : 0.4) + extra; let hit = false;
      for (const d of o.d) { const x = o.x + o.s * d, z = o.z + o.k * d; if (hit && !best) break; for (let i = 0; i < n; i++) {
        const ax = A[i * 2], az = A[i * 2 + 1], dx = (A[i * 2 + 2] - ax) / STEP, dz = (A[i * 2 + 3] - az) / STEP, px = x - ax, pz = z - az, along = px * dx + pz * dz; if (along < (i ? 0 : -0.6) || along > STEP + (i === n - 1 ? o.r : 0.05)) continue;
        if (Math.abs(px * dz - pz * dx) > wide) continue; const gap = i * STEP + along - o.r - v.nose; if (!best || gap < best.gap) best = { gap, speed: o.vx * dx + o.vz * dz, ref: c, solid: o }; hit = true; break; } }
    } return best;
  }
  const still = (c) => !c.traffic || c.stalled || !c.onRails || c.dwell > 0; // will not move on by itself

  function laneFree(v, dx, dz, shift) { // is there room beside us, seen from the front axle
    const fx = v.front[0], fz = v.front[1]; for (const o of solids) { if (o.ref === v || !o.car) continue; const px = o.x - fx, pz = o.z - fz, along = px * dx + pz * dz + v.wb / 2, side = dx * pz - dz * px - shift, vo = o.vx * dx + o.vz * dz, l = v.size.length / 2 + o.hl + 1.5; if (Math.abs(side) > v.size.width / 2 + o.r + 0.5) continue; if (along > -l - Math.max(0, vo - v.speed) * (v.stuck > 12 ? 1.4 : 3) && along < l + Math.max(0, v.speed - vo) * 2) return false; } return true;
  }
  function changeLane(v, i) {
    const l = v.path[0]; if (v.errand || !l.lane || i === l.i || i < 0 || i >= l.n || l.L - v.s < 14 + v.speed * 1.6 || (Math.abs(off(v, 0)) > 0.4 && !(v.speed < 0.6 && v.stuck > 2))) return false; /* who stands still halfway between two lanes may choose again */ const b = net.lane(l.e, l.dir, i), pr = project(b, v.front[0], v.front[1]); at(b, pr.s, o5); if (pr.s < 1 || pr.s > b.L - 8 || !laneFree(v, o5[3], o5[4], -pr.side)) return false;
    v.path = [b]; v.s = pr.s; swerve(v, pr.side - v.hug, 0, v.stuck > 2 && v.speed < 0.6 ? 5.5 : clamp(v.speed * 2.6, 10, 40)); v.blink = i > l.i ? 1 : -1; v.blinkT = 2.5; extend(v); return true;
  }
  function goRound(v, o) { // pass something that stands in the way, if nobody comes
    const l = v.path[0]; if (!l.lane) return false; for (const i of [l.i - 1, l.i + 1]) if (changeLane(v, i)) return true;
    const keep = v.side, A = [], reachR = l.e.ow || l.e.rank >= 4 ? 0 : l.e.w / 2; at(l, v.s, o5); const dx = o5[3], dz = o5[4], side = dx * (o.z - v.front[1]) - dz * (o.x - v.front[0]), clear = v.size.width / 2 + o.r + 0.75;
    for (const to of [side - clear, side + clear]) {
      if (Math.abs(to) > Math.max(2.2, reachR + 1.2) + o.r) continue; const along = (o.x - v.front[0]) * dx + (o.z - v.front[1]) * dz, hold = along + o.hl + v.wb + v.size.length * 0.35; if (l.L - v.s < hold - 4) continue; swerve(v, off({ side: keep }, 0), to, clamp(along - o.hl - v.nose + 2.5, 4.5, 9), hold); look(v, Math.min(hold + 8, 34), A); const hit = scan(v, A, 0.02), oncoming = to < 0 && solids.some((q) => q.car && q !== o && q.ref !== v && (q.vx * dx + q.vz * dz) < -1 && ((q.x - v.front[0]) * dx + (q.z - v.front[1]) * dz) > 0 && Math.hypot(q.x - v.front[0], q.z - v.front[1]) < 55);
      let wall = false; for (let i = 0; i < A.length; i += 4) if (city.collide(A[i], A[i + 1], v.size.width / 2, v.position.y)) { wall = true; break; } if ((!hit || hit.gap > 14) && !oncoming && !wall) { v.passing = o.ref; return true; } v.side = keep;
    } return false;
  }
  // No way round is wide enough for a careful driver, and the whole street waits behind: slowly past on the roomier side, a corner may brush by.
  function force(v, o) {
    const place = () => project(v.path[0], o.x, o.z).side, clear = v.size.width / 2 + o.r + 0.2; let l = v.path[0], to = 0, past = null; if (!l.lane) return;
    if (Math.abs(place() - v.hug) < clear) { if (!changeLane(v, l.i - 1) && !changeLane(v, l.i + 1) || Math.abs(place() - v.hug) < clear) { l = v.path[0]; const sd = place(), way = [sd - clear, sd + clear].sort((a, b) => Math.abs(a) - Math.abs(b))[0]; if (Math.abs(way) > 2.4 && v.stuck < 45) return; to = Math.max(-3, Math.min(3, way)) - v.hug; past = 6 + o.hl * 2 + v.size.length; } }
    swerve(v, off(v, 0), to, 5, past); squeeze(v, o.ref); v.ignore = o.ref; v.ignoreT = 7; v.passing = o.ref; v.stuck = 3; me.stats.forced = (me.stats.forced || 0) + 1;
  }

  // ---------------------------------------------------------------- right of way
  const left = (t) => t && t.ang < -0.5, dir = [0, 0];
  function mustYield(v, turn, dJ) {
    const A = v.ahead, i0 = Math.max(0, Math.floor(dJ / STEP)), i1 = Math.min(A.length / 2 - 1, Math.ceil((dJ + turn.L + 5) / STEP)), lit = turn.from.lights.some((q) => q.end), [mx, mz] = net.dirAt(turn.from, true), rank = turn.from.e.rank, gapT = v.wait > 6 ? 1.2 : 2.6; let hold = false;
    for (const o of solids) {
      if (!o.car || o.ref === v || Math.hypot(o.x - v.front[0], o.z - v.front[1]) > 65) continue; const u = o.ref, sp = Math.hypot(o.vx, o.vz); let B, inside = false, n;
      if (u.traffic && u.onRails && !u.stalled && !u.guest) { if (u.path[0] === turn.from || u.ignore === v || (u.path[0].from === turn.from)) continue; B = u.ahead; n = B.length / 2; inside = !!u.path[0].turn && u.path[0].junction;
        const ut = inside ? u.path[0] : u.path[1], ul = inside ? ut?.from : u.path[0]; if (!ut || !ul?.lane) continue; if (!inside) {
          if (u.dwell > 0 || u.hold === 'red') continue; const li = ul.lights.find((q) => q.end); if (li && net.phase(li.c, li.g) !== 'g') continue; if (u.hold && u.speed < 0.4 && v.wait > 1.5) continue;
          const [ux, uz] = net.dirAt(ul, true), fromRight = ux * mz - uz * mx > 0.35; let wins; if (!lit && ul.e.rank !== rank) wins = ul.e.rank > rank; else if (left(turn) !== left(ut)) wins = left(turn); else wins = fromRight; if (!wins || v.wait > 15) continue; }
      else if (sp < 0.4 && v.wait > 5) continue; } else { if (sp < 2) continue; B = []; for (let k = 0; k < 14; k++) B.push(o.x + (o.vx / sp) * k * STEP, o.z + (o.vz / sp) * k * STEP); n = 14; }
      const w = (v.size.width + o.r * 2) / 2 + 0.5; let found = false; for (let i = i0; i <= i1 && !found; i++) for (let k = 0; k < n; k++) { const ddx = A[i * 2] - B[k * 2], ddz = A[i * 2 + 1] - B[k * 2 + 1]; if (ddx * ddx + ddz * ddz > w * w) continue; const tm = (i * STEP) / Math.max(v.speed, 4), tu = Math.max(0, k * STEP - 2) / Math.max(sp, inside ? 2.5 : 3); if (tu < tm + gapT && tu > tm - 2.2 - (o.hl * 2) / Math.max(sp, 3)) hold = true; found = true; break; }
      if (hold) return u;
    } return null;
  }

  // ---------------------------------------------------------------- a driver decides, about ten times a second
  function think(v, dt) {
    extend(v); const D = clamp((v.speed * v.speed) / 4.4 + v.speed * 1.6 + 14, 18, 92); look(v, D, v.ahead); v.lead = scan(v, v.ahead); v.stop = 1e9; v.hold = ''; v.ignoreT -= dt; v.blinkT = Math.max(0, (v.blinkT || 0) - dt); if (!v.blinkT) v.blink = 0;
    // speed the road allows, looking ahead to bends
    const temper = v.temper * (v.panic > 0 ? (v.big || v.van ? 1.1 : 1.45) : 1); // in fear for their life: faster than allowed, but bends and brakes stay what they are
    let base = -v.s, lim = v.path[0].lane ? v.path[0].e.speed * temper : Math.min(v.path[0].from.e.speed, v.path[0].next.e.speed) * temper;
    for (const p of v.path) { if (base > D) break; if (p.lane && base > 0) lim = Math.min(lim, Math.sqrt((p.e.speed * temper) ** 2 + 3.4 * base)); for (let i = 0; i < p.cap.length; i++) { if (p.cap[i] > 40) continue; const d = base + p.s[i]; if (d < -1.5) continue; if (d > D) break; const c = Math.max(2.6, p.cap[i] * (v.van ? 0.65 : v.big ? 0.8 : 1)); lim = Math.min(lim, Math.sqrt(c * c + 3.4 * Math.max(0, d - 1))); } base += p.L; } v.limit = lim;
    // lights, junctions, bus stops
    let d = -v.s, inTurn = v.path[0].turn;
    for (let i = 0; i < v.path.length && d < D; i++) { const p = v.path[i];
      if (p.lane) {
        for (const q of p.lights) { const g = d + q.s - v.nose - 0.4; if (g < -1.2 || g > D) continue; const s = net.phase(q.c, q.g); if (s === 'r' ? g > -1.2 : s === 'y' && g > 0 && (v.speed * v.speed) / (2 * Math.max(g, 0.1)) < 3.2) { if (g < v.stop) { v.stop = g; v.hold = 'red'; } } }
        if (v.bus && v.dwell <= 0) for (const s of p.bus) { const g = d + s - v.nose, key = p.e.id * 2 + (p.dir > 0) + s; if (v.served === key || g < -3 || g > 60) continue; if (g < 1.5 && v.speed < 0.4) { v.dwell = rnd(6, 11); v.served = key; } else if (g < v.stop) { v.stop = Math.max(0.05, g); v.hold = 'stop'; } if (g < 45) { v.blink = 1; v.blinkT = 0.5; } break; }
      } else if (i > 0 && p.junction && d < 34) {
        const g = d - v.nose - 0.5; if (g > -0.8 && g < v.stop) { const u = mustYield(v, p, d), full = v.wait < 18 && v.lead && v.lead.speed < 0.8 && v.lead.gap > g + 1 && v.lead.gap < g + p.L + v.size.length + 1.5 && p.from.e.rank >= 3; if (u || full) { v.stop = g; v.hold = 'yield'; } }
        if (Math.abs(p.ang) > 0.5) { v.blink = p.ang > 0 ? 1 : -1; v.blinkT = 0.5; } break;
      } d += p.L; }
    const wish = letsCross(v); if (wish < v.stop) { v.stop = wish; v.hold = 'yield'; }
    if (inTurn && Math.abs(inTurn.ang) > 0.5) { v.blink = inTurn.ang > 0 ? 1 : -1; v.blinkT = 0.5; }
    if (v.errand) { const q = v.errand, g = q.s - v.s; if (v.path[0] !== q.lane || g < -4) v.errand = null; else { if (q.at) v.dwell = 1; else if (g < 0.7 && v.speed < 0.4) { q.at = true; v.dwell = 1; } else if (g < v.stop) { v.stop = Math.max(0.05, g); v.hold = 'stop'; } v.blink = 1; v.blinkT = 0.5; } }
    v.wait = v.hold === 'yield' && v.speed < 0.6 ? v.wait + dt : v.speed > 1.5 ? 0 : v.wait;
    // lanes: get ready for the next turn, or pass somebody slow
    const l = v.path[0]; if (l.lane && l.n > 1) { const t = v.path[1], rest = l.L - v.s, w = v.bus || (v.two && !(t && rest < 170)) ? l.n - 1 : t ? t.want : -1; if (w >= 0 && w !== l.i) { if (rest < 170 || v.bus || v.two) changeLane(v, l.i + Math.sign(w - l.i)); } else if (!v.bus && !v.passing && v.lead && v.lead.ref.size && v.lead.gap < 22 && v.lead.speed < v.limit * 0.55 && v.lead.speed >= 0 && v.hold !== 'red' && rest > 90 && Math.random() < (v.eager ?? 0.05)) changeLane(v, l.i + (Math.random() < 0.6 && l.i > 0 ? -1 : 1)); }
    // a siren behind: to the right and slow down until it has passed
    const siren = sirens.some((c) => { const dx = c.position.x - v.position.x, dz = c.position.z - v.position.z, s = Math.sin(v.heading), k = Math.cos(v.heading), al = dx * s + dz * k; return al < 6 && al > -75 && Math.abs(dx * k - dz * s) < 12 && Math.cos(c.heading - v.heading) > 0.6; });
    if (siren && l.lane && !inTurn) { if (l.i < l.n - 1) changeLane(v, l.i + 1); else if (!v.aside && off(v, 0) < 0.3 && l.L - v.s > 25) { v.aside = true; swerve(v, off(v, 0), Math.min(1, l.e.w * 0.08 + 0.3), 9, 60); } v.limit = Math.min(v.limit, 5); v.blink = 1; v.blinkT = 0.5; } else if (!siren) v.aside = false;
    // stuck behind something
    const b = v.lead; if (b && b.gap < 7 && v.speed < 0.6 && v.hold !== 'red' && v.dwell <= 0) {
      v.stuck += dt; const c = b.ref; v.honkT -= dt; if (v.stuck > 12 && !v.counted) { v.counted = true; let q = c; for (let i = 0; i < 12 && q?.lead && q.hold !== 'red' && q.lead.gap < 9; i++) q = q.lead.ref; if (q?.hold !== 'red') avoid(v, 1); } /* a queue before a red light is no trouble */
      if (still(c)) { if (c.traffic !== true && v.honkT < 0) { horn(v); v.honkT = rnd(3, 8); } if (v.stuck > (c.size ? 2.2 : 5) && Math.random() < 0.25) { if (c.size && v.stuck > 14) force(v, b.solid); else goRound(v, b.solid); } if (c.traffic && c.stalled && v.stuck > 40 && !v.seen) remove(v); }
      else if (c.traffic && ((c.lead?.ref === v && v.stuck > 2 && v.id < c.id) || (v.stuck > 12 && Math.cos(c.heading - v.heading) < 0.75))) { v.ignore = c; v.ignoreT = 3.5; v.stuck = 0; if ((v.knot = (v.knot || 0) + 1) > 1) { squeeze(v, c); for (const o of list) if (o !== v && o.position.distanceTo(v.position) < 11 && Math.cos(o.heading - v.heading) < 0.75) v.slipBy.add(o); } } // three or more across each other: one gets out
      if (c.traffic && b.gap < 0.3 && v.stuck > (v.id < c.id ? 9 : 16)) { squeeze(v); if (v.slipBy.has(c)) v.stuck = 3; } // side by side, each waiting for the other
    } else { v.stuck = Math.max(0, v.stuck - dt * 2); if (!v.stuck) v.counted = false; }
    if (v.stuck > 25 && !v.seen && v.eyeDist > 60) remove(v);
    // sudden danger: a short horn
    if (b && !b.ref.traffic && b.gap < v.speed * 0.7 && v.speed > 5 && b.speed < v.speed * 0.5 && !(v.alarm > clock)) { v.alarm = clock + 4; horn(v, 0.7); }
    if (v.who) { watchOut(v); if (v.side.to > 0.8 && v.side.hold !== null && v.wary > clock) v.limit = Math.min(v.limit, 5); }
  }
  // a kind driver (v.who comes from minds/) lets somebody cross who waits at the kerb (character.waits), but not for ever. Metres to where to stop
  function letsCross(v) {
    const w = v.who; if (!w?.traits || w.traits.kind + w.traits.care * 0.5 < 0.75 || w.mood.fear > 0.5 || v.panic > 0 || !v.path[0].lane) return 1e9;
    const s = Math.sin(v.heading), k = Math.cos(v.heading), l = v.path[0], q = net.span(l.e), lo = net.laneOffset(l.e, l.i), right = q.r - lo + 1.8, left = lo + (l.e.ow ? q.W - q.r : q.r) + 1.8; let far = 1e9;
    for (const o of solids) { if (o.car || !o.ref.waits || Math.abs(o.y - v.position.y) > 1.5) continue; const dx = o.x - v.front[0], dz = o.z - v.front[1], along = dx * s + dz * k - v.nose; if (along > (v.speed * v.speed) / (v.letOn ? 10 : 5) + (v.letOn ? 0 : 1) && along < 75 && dz * s - dx * k < right && dx * k - dz * s < left) far = Math.min(far, along - 2.6); } v.letOn = far < 1e8; // near enough to matter, far enough to stop gently
    if (far > 1e8) { v.letT = Math.max(0, (v.letT || 0) - 0.05); return 1e9; } if (v.speed < 0.6) { if (!v.letT) me.stats.let = (me.stats.let || 0) + 1; v.letT = (v.letT || 0) + 0.1; } return (v.letT || 0) < 6 ? Math.max(0.1, far) : 1e9;
  }
  // somebody who is not of the traffic will hit us within two seconds: horn, brakes, and to the right if there is room. Traffic keeps to its lanes and is left out
  function watchOut(v) {
    const spots = [v.nose - v.size.width / 2, -v.wb / 2, v.nose - v.size.length + v.size.width / 2], s = Math.sin(v.heading), k = Math.cos(v.heading); let when = 9, ahead = false;
    for (const o of solids) {
      const c = o.ref, sp = Math.hypot(o.vx, o.vz); if (!o.car || c === v || c.traffic || sp < 3 || Math.abs(o.y - v.position.y) > 2) continue; const dx = o.x - v.front[0], dz = o.z - v.front[1]; if (Math.hypot(dx, dz) > 12 + (sp + v.speed) * 2.2 || dx * o.vx + dz * o.vz > 0) continue; // far, or going away
      const same = (o.vx * s + o.vz * k) / sp; if (same > 0.8) continue; const near = (v.size.width / 2 + o.r + 0.1) ** 2; // our way: keeping the distance is enough
      for (let t = 0.2; t < Math.min(when, 2.3); t += 0.2) if (spots.some((q) => { pathAt(v, v.speed * t + q, o5); return o.d.some((d) => (o.x + o.s * d + o.vx * t - o5[0]) ** 2 + (o.z + o.k * d + o.vz * t - o5[1]) ** 2 < near); })) { when = t; ahead = same < -0.6; break; }
    }
    if (when > 8) return; const aside = v.side.to > 0.8 && v.side.hold !== null; v.brace = aside ? 0 : 0.5; if (!(v.alarm > clock)) { v.alarm = clock + 3; horn(v, 0.9); me.stats.dodges = (me.stats.dodges || 0) + 1; }
    const l = v.path[0], now = off(v, 0); if (!ahead || v.big || v.two || v.speed < 2.5 || !l.lane || now > 0.6 || l.i + 1 !== l.n || net.parking(l.e, l.dir) || l.L - v.s < 16) return;
    const keep = v.side, A = []; swerve(v, now, now + 1.5, clamp(v.speed * 0.9, 5, 12), v.speed * 2 + 8); look(v, Math.max(10, v.speed * 2), A); const hit = scan(v, A); let bad = !!hit && Math.hypot(hit.solid.vx, hit.solid.vz) < 1 && hit.gap < v.speed * 1.5 + 4; // not into somebody who stands there, nor into a wall
    for (let i = 0; i < A.length && !bad; i += 2) bad = !!city.collide(A[i], A[i + 1], v.size.width / 2, v.position.y); if (bad) v.side = keep; else { v.brace = 0; v.wary = clock + 3; }
  }
  // a courier stops at the kerb: s = place on the present lane, shift = metres to the right of the lane's middle
  function pullIn(v, s, shift) { const l = v.path[0]; if (!v.onRails || !l.lane || s - v.s < 8 || s > l.L - 30) return false; v.errand = { lane: l, s, at: false }; swerve(v, off(v, 0), shift - v.hug, clamp(s - v.s - 2, 7, 16)); return true; }
  function pullOut(v) { if (!v.errand) return; v.errand = null; v.dwell = 0; swerve(v, off(v, 0), 0, 12); v.blink = -1; v.blinkT = 2; }
  function horn(v, t = rnd(0.2, 0.55)) { if (!v.guest) me.share?.honk(v, t); sound.horn(v, t); me.stats.horns = (me.stats.horns || 0) + 1; me.onHonk?.(v); }

  const follow = (v, gap, sp, s0, T) => { const x = Math.max(0.05, gap), want = s0 + Math.max(0, v.speed * T + (v.speed * (v.speed - sp)) / (2 * Math.sqrt(v.pull * 2.4))); return v.pull * (1 - (want / x) ** 2); };
  function drive(v, dt) {
    if ((v.think -= dt) <= 0) { const every = v.eyeDist > 110 && !v.seen ? 0.2 : 0.1; v.think += every; if (v.think < -0.3) v.think = 0; think(v, every); if (v.gone || !v.onRails) return; }
    if (v.dwell > 0) v.dwell -= dt; if (v.speed > 3) v.loose = v.knot = 0;
    let a = v.pull * (1 - (v.speed / Math.max(1, v.limit)) ** 4); if (v.speed > v.limit) a = Math.max(-3.4, (v.limit - v.speed) * 2.2);
    if (v.lead) { v.lead.gap -= (v.speed - v.lead.speed) * dt; a = Math.min(a, v.lead.gap < 0.5 ? -8 : follow(v, v.lead.gap, Math.max(0, v.lead.speed), 1.9, v.headway)); }
    if (v.stop < 1e8) { v.stop -= v.speed * dt; a = Math.min(a, v.stop < 0.15 ? -5 : v.stop < 2.5 && v.speed < 2.4 ? (Math.min(2.2, v.stop * 0.9) - v.speed) * 3 : follow(v, v.stop + 0.6, 0, 0.6, 0.55)); }
    if (v.dwell > 0 || (v.end && v.path[0].L - v.s < 12)) a = -3; if (me.pilot) a = me.pilot(v, a, dt); if (v.brace > 0) { v.brace -= dt; a = Math.min(a, -6.5); } if (v.panic > 0) v.panic -= dt; a = clamp(a, -8.2, v.pull); v.accel += (a - v.accel) * Math.min(1, dt * (a < -3 ? 14 : 6)); if (v.accel > 0 && a < 0) v.accel = 0; v.speed = Math.max(0, v.speed + v.accel * dt); if (v.speed < 0.04 && a <= 0) v.speed = 0;
    const ds = v.speed * dt; if (ds > 0) {
      v.s += ds; v.side.done += ds; const q = v.side; if (q.hold !== null ? q.done > q.hold + q.len : q.done > q.len) { const e = q.hold !== null ? 0 : q.to; v.side = { from: e, to: e, len: 1, hold: null, done: 0 }; v.passing = null; }
      while (v.path.length > 1 && v.s > v.path[0].L) { v.s -= v.path[0].L; const was = v.path.shift(); if (was.turn) v.next = null; if (v.path.length > 2 && v.path[0].lane) v.next = [v.path[2].e, v.path[2].dir, v.path[1].ang]; }
      pathAt(v, 0, o5); const f = v.front, r = v.rear, tx = o5[3], tz = o5[4]; f[0] = o5[0]; f[1] = o5[1]; f[2] = o5[2]; let dx = f[0] - r[0], dz = f[1] - r[1]; const L = Math.hypot(dx, dz) || 1; dx /= L; dz /= L; r[0] = f[0] - dx * v.wb; r[1] = f[1] - dz * v.wb; r[2] += (f[2] - r[2]) * Math.min(1, ds / v.wb);
      const st = clamp(Math.atan2(dz * tx - dx * tz, dx * tx + dz * tz), -0.65, 0.65); v.wheelTurn += (st - v.wheelTurn) * Math.min(1, dt * 9); v.roll += ds / v.spec.wheel.radius;
    } pose(v, dt);
  }
  function pose(v, dt) { // body from the two axles, with a little pitch and lean
    const f = v.front, r = v.rear, h = Math.atan2(f[0] - r[0], f[1] - r[1]), turn = dt ? wrap(h - v.heading) / dt : 0; v.heading = h; v.velocity.set(Math.sin(h) * v.speed, 0, Math.cos(h) * v.speed); v.position.set((f[0] + r[0]) / 2, (f[2] + r[2]) / 2, (f[1] + r[1]) / 2); v.spin = turn;
    seat(v, dt, -Math.atan2(f[2] - r[2], v.wb), v.accel, v.speed * turn);
  }
  function seat(v, dt, slope, ax, ay) { if (v.two) return balance(v, dt, slope, ax, ay); const k = Math.min(1, dt * 5), soft = v.big ? 0.006 : 0.011; v.pitch += (clamp(-ax * soft, -0.05, 0.07) - v.pitch) * k; v.lean += (clamp(ay * soft, -0.07, 0.07) - v.lean) * k; Qa.setFromEuler(Eu.set(slope, v.heading, 0)); v.chassis.compose(v.position, Qa, ONE); v.object.quaternion.setFromEuler(Eu.set(slope + v.pitch, v.heading, v.lean)); }
  const ONE = new V3(1, 1, 1);
  // a trailer hangs on the hitch, its axles roll without slipping sideways: its path follows from that of the lorry
  function tug(v) {
    const T = fleet.tow(v.type); if (!T) return; const s = Math.sin(v.heading), k = Math.cos(v.heading), x = v.position.x + s * T.hitch[2], z = v.position.z + k * T.hitch[2]; let w = v.van;
    if (!w) { const length = T.length + T.front + T.rear, object = new THREE.Object3D(); w = v.van = { tractor: v, object, position: object.position, velocity: v.velocity, heading: v.heading, size: { length, width: T.width, height: T.height }, mass: 18000, centre: T.front - length / 2, ax: x - s * T.length, az: z - k * T.length, y: v.position.y, get onRails() { return v.onRails; } }; }
    let dx = x - w.ax, dz = z - w.az; if (Math.hypot(dx, dz) > T.length + 6) { dx = s; dz = k; } let h = Math.atan2(dx, dz); h = v.heading + clamp(wrap(h - v.heading), -1.3, 1.3); w.heading = h; w.ax = x - Math.sin(h) * T.length; w.az = z - Math.cos(h) * T.length;
    w.y += (city.heightAt(w.ax, w.az, v.position.y + 0.6) - w.y) * 0.2; w.position.set(x, v.position.y, z); w.object.quaternion.setFromEuler(Eu.set(Math.atan2(w.y - v.position.y, T.length), h, 0));
  }
  // two wheels lean into the bend, rest on the side stand without a rider, and lie on their side after a fall. v.lean: + is to the left
  function balance(v, dt, slope, ax, ay) {
    v.fell = clamp(v.fell + (v.down ? dt * 3.2 : -dt * 1.1), 0, 1); const to = v.riding ? clamp(Math.atan(ay / 9.81), -0.42, 0.42) : 0.15; v.lean += (to - v.lean) * Math.min(1, dt * 4.5); v.pitch += (clamp(-ax * 0.008, -0.03, 0.04) - v.pitch) * Math.min(1, dt * 5);
    const lean = v.lean + ((v.side0 || 1) * 1.36 - v.lean) * smooth(v.fell); v.standing = v.riding ? clamp(1.2 - v.speed / 1.4, 0, 1) : 0; Qa.setFromEuler(Eu.set(slope, v.heading, 0)); v.chassis.compose(v.position, Qa, ONE); v.object.quaternion.setFromEuler(Eu.set(slope + v.pitch, v.heading, -lean));
  }
  function topple(v, dv) { if (!v.two || v.down) return; const s = Math.sin(v.heading), k = Math.cos(v.heading); v.down = v.stalled = true; v.side0 = v.velocity.x * k - v.velocity.z * s < 0 ? -1 : 1; v.errand = null; const f = v.onThrow; v.riding = false; if (f) f(v.velocity.clone(), dv); else if (!v.brand && !v.guest && !v.empty) me.onThrow?.(v, v.velocity.clone(), dv); }

  // ---------------------------------------------------------------- hit: the vehicle slides as a loose body, then drives on or stays
  function loosen(v) { if (!v.onRails) return; v.onRails = false; v.rest = 0; v.spin = clamp(v.spin, -3, 3); v.accel = 0; v.dwell = 0; v.off = 0; }
  function struck(v, jx, jz, x, z, nx, nz, speed) {
    const s = Math.sin(v.heading), k = Math.cos(v.heading), l = v.size.length, w = v.size.width, I = (v.mass * (l * l + w * w)) / 12, rx = x - v.position.x - s * v.centre, rz = z - v.position.z - k * v.centre, dv = Math.hypot(jx, jz) / v.mass; if (v.onRails && dv < 0.25) return; loosen(v); v.velocity.x += jx / v.mass; v.velocity.z += jz / v.mass; v.spin = clamp(v.spin + (rz * jx - rx * jz) / I, -7, 7); v.rest = 0; if (v.two && dv > 1.3) topple(v, dv);
    const sev = clamp((dv - 0.7) / 12, 0, 1.2); if (sev > 0.03 && speed > 1) { const p = [rx * k - rz * s, 0.62, rx * s + rz * k + v.centre], d = [nx * k - nz * s, 0, nx * s + nz * k]; fleet.dent(v, p, d, sev); hurt(v, dv, p[2]); }
  }
  // Same rule as the full cars (car/physics.js): the engine suffers from the change of speed in one blow, so ordinary knocks never add up to a fire.
  const engineAt = (v) => (v.bus ? -1 : 1) * (v.size.length / 2 - 0.6) + v.centre;
  const WEAK = specs.WEAK, STALL = 20; // a driver gives up on the car below STALL
  function hurt(v, dv, z) { // dv in m/s, z: where along the vehicle
    const bay = Math.abs(z - engineAt(v)) < v.size.length * 0.3 ? 1.1 : 0.7, was = v.health; me.stats.crashes++; wear(v, v.blow.hit(dv, clock) * bay, 1);
    const hard = v.blow.dv * Math.sqrt(bay); if (hard > specs.FIRE_BLOW || (was < WEAK.fire && hard > WEAK.fireBlow)) ignite(v, clamp((hard - 24) / 40, 0, 1));
  }
  function wear(v, loss, least = 0) { if (v.wrecked) return; v.health = Math.max(Math.min(least, v.health), v.health - loss); if (v.health < STALL) { v.stalled = true; loosen(v); if (v.two && v.speed > 1) topple(v, 2); } if (v.health <= 0) ignite(v, 0.4); }
  function ignite(v, fierce) { if (v.burning || v.wrecked) return; v.burning = v.stalled = true; v.burn = 0; v.fierce = fierce; loosen(v); }
  const often = (rate, dt) => Math.random() < rate * dt;
  function smoulder(v, dt, fx) { // steam, then dark smoke at the same health as the full cars, flames only once alight; a burnt-out car stays black
    if (v.burning) { v.burn += dt * (v.wrecked ? 1 : 0.4 + v.fierce * 0.6); v.health = Math.max(0, v.health - dt * 0.8); if (v.burn > 6) v.paint.lerp(SOOT, 1 - Math.exp(-dt * 0.25)); if (v.burn > 16) { v.wrecked = true; v.health = 0; } if (v.burn > 34) v.burning = false; }
    if (!fx || v.eyeDist > 90 || (v.health >= WEAK.steam && !v.burning)) return;
    const hp = v.health, s = Math.sin(v.heading), k = Math.cos(v.heading), W = v.size.width, V = [v.velocity.x, 0, v.velocity.z], spot = (wide, long, y) => { const a = (Math.random() - 0.5) * wide * W, b = engineAt(v) - Math.sign(engineAt(v) - v.centre) * Math.random() * long; return [v.position.x + s * b + k * a, v.position.y + y, v.position.z + k * b - s * a]; };
    if (v.burning) { const f = v.wrecked ? clamp((34 - v.burn) / 12, 0, 1) : clamp(0.15 + v.burn / 12, 0, 1), long = v.wrecked ? v.size.length * 0.7 : 0.4 + f * 0.5; if (often(f * 45, dt)) fx.emit('fire', spot(0.7, long, 0.85), V, 0.75 + f * 0.7); if (often(8 + f * 8, dt)) fx.emit('smoke', spot(0.5, long, 1.3), V, 1); return; }
    if (v.wrecked) { if (often(3, dt)) fx.emit('smoke', spot(0.5, 1, 1), V, 0.5); return; }
    if (often(hp > WEAK.smoke ? 2 + (WEAK.steam - hp) * 0.6 : 5, dt)) fx.emit('steam', spot(0.4, 0.4, 0.95), V, clamp((WEAK.steam - hp) / 16, 0.25, 1)); if (hp < WEAK.smoke && often(4 + (WEAK.smoke - hp) * 0.8, dt)) fx.emit('smoke', spot(0.4, 0.4, 0.95), V, clamp((WEAK.smoke + 2 - hp) / 16, 0.1, 1));
  }
  function shove(v, x, z) { if (v.onRails) { if (Math.hypot(x, z) < 0.002) return; loosen(v); } v.position.x += x; v.position.z += z; }
  function slide(v, dt) {
    const s = Math.sin(v.heading), k = Math.cos(v.heading), V = v.velocity; let f = V.x * s + V.z * k, r = V.x * k - V.z * s; const g = 7.2 * dt, b = (v.wasParked ? 6 : v.stalled ? 2.6 : 4.6) * dt, skid = Math.abs(r) > 1.2 ? 0.75 : 1; r -= clamp(r, -g * skid, g * skid); f -= clamp(f, -b, b); V.x = s * f + k * r; V.z = k * f - s * r; v.spin *= Math.exp(-dt * (Math.abs(r) > 1.5 ? 1.6 : 4.5)); v.speed = f;
    v.position.x += V.x * dt; v.position.z += V.z * dt; v.heading = wrap(v.heading + v.spin * dt); v.roll += (f * dt) / v.spec.wheel.radius;
    for (const d of [v.size.length / 2 - v.size.width / 2, 0, v.size.width / 2 - v.size.length / 2]) { const px = v.position.x + Math.sin(v.heading) * (d + v.centre), pz = v.position.z + Math.cos(v.heading) * (d + v.centre), h = city.collide(px, pz, v.size.width / 2, v.position.y); if (!h) continue; v.position.x += h.x - px; v.position.z += h.z - pz; const vn = V.x * h.nx + V.z * h.nz; if (vn < 0) { V.x -= h.nx * vn * 1.15; V.z -= h.nz * vn * 1.15; v.spin += clamp((d * (Math.cos(v.heading) * h.nx - Math.sin(v.heading) * h.nz) * -vn) / 6, -2, 2) * 0.5; if (vn < -3) { fleet.dent(v, [0, 0.6, d + v.centre + Math.sign(d) * v.size.width / 2], [0, 0, -Math.sign(d) || 0], (-vn - 2) / 14); hurt(v, -vn, d + v.centre); } } }
    v.position.y += (city.heightAt(v.position.x, v.position.z, v.position.y + 0.3) + 0.2 * v.fell - v.position.y) * Math.min(1, dt * 9); const S = Math.sin(v.heading) * v.wb / 2, C = Math.cos(v.heading) * v.wb / 2; v.front = [v.position.x + S, v.position.z + C, v.position.y]; v.rear = [v.position.x - S, v.position.z - C, v.position.y]; seat(v, dt, 0, 0, r * 2);
    if (Math.hypot(V.x, V.z) < 0.25 && Math.abs(v.spin) < 0.1) { V.set(0, 0, 0); v.spin = 0; v.speed = 0; v.rest += dt; } else v.rest = Math.min(v.rest, 1);
    v.loose = (v.loose || 0) + dt; if (!v.stalled && (v.rest > 2.6 || (v.loose > 14 && Math.hypot(V.x, V.z) < 1))) { rejoin(v); if (!v.onRails) v.loose = Math.min(v.loose, 11); else if (v.loose > 8) { squeeze(v); v.loose = 9; } }
  }
  // Wedged between others: every start ends in the same touch and nobody would ever move again. For a few seconds it passes through other street vehicles; it still stops for those ahead.
  function squeeze(v, also = null) {
    const s = Math.sin(v.heading), k = Math.cos(v.heading); v.slip = clock + (also ? 9 : 6); v.slipBy = new Set(also ? [also] : []); for (const o of [...list, ...parked.near, ...others]) { if (!o.traffic && Math.abs(o.speed || 0) > 0.5) continue; const dx = o.position.x - v.position.x, dz = o.position.z - v.position.z; if (!o.traffic) { if (Math.hypot(dx, dz) < (v.size.length + o.size.length) / 2 + 0.6) v.slipBy.add(o); } else if (o !== v && Math.abs(dx * s + dz * k) < (v.size.length + o.size.length) * 0.45 && Math.abs(dx * k - dz * s) < (v.size.width + o.size.width) / 2 + 0.6) v.slipBy.add(o); } me.stats.squeezed = (me.stats.squeezed || 0) + 1;
  }
  let others = []; // the cars that are not street traffic
  const slips = (a, b) => (a.tractor || a).slip > clock && ((b.tractor || b).traffic === true || a.slipBy?.has(b));
  const turned = (l, s, h) => { at(l, s, o5); return Math.abs(wrap(Math.atan2(o5[3], o5[4]) - h)); };
  function rejoin(v) { // on with the way the driver had, or the nearest lane that points roughly our way; each time nothing is found the driver looks further and turns harder
    let best = null; const [x, z] = v.front, k = v.off, reachR = 9 + k * 4, bend = k ? Math.min(Math.PI, 1.35 + k * 0.9) : 1.35;
    v.path.forEach((l, i) => { if (!l || i > 2) return; const p = project(l, x, z); if (p.d > 5 || (p.s > l.L - 0.5 && i < v.path.length - 1)) return; const a = turned(l, p.s, v.heading); if (a > 1.35) return; const c = p.d + a * 4 + i * 0.5; if (!best || c < best.c) best = { c, path: v.path.slice(i), s: p.s, side: p.side }; });
    if (!best) for (const e of net.around(x, z, reachR + 3)) for (const d of e.ow ? [1] : [1, -1]) for (let i = 0; i < net.laneCount(e); i++) { const l = net.lane(e, d, i), p = project(l, x, z); if (p.d > reachR || p.s > l.L - 1 || p.s < 0.01 && p.d > 3) continue; const a = turned(l, p.s, v.heading); if (a > bend) continue; const c = p.d + a * 4 + (v.path[0]?.e === e ? 0 : 1); if (!best || c < best.c) best = { c, path: [l], s: p.s, side: p.side }; }
    if (!best) { // on a junction no lane passes here: a curve to one that begins ahead
      const s = Math.sin(v.heading), c = Math.cos(v.heading); for (const e of net.around(x, z, 34)) for (const d of e.ow ? [1] : [1, -1]) for (let i = 0; i < net.laneCount(e); i++) { const l = net.lane(e, d, i), q = l.P[0], dx = q[0] - x, dz = q[1] - z, D = Math.hypot(dx, dz), a = turned(l, 0, v.heading), b = Math.abs(wrap(Math.atan2(dx, dz) - v.heading)); if (D < 3 || D > 34 || l.L < 12 || Math.abs(q[2] - v.front[2]) > 1.5 || a > 1.9 || b > 1 + k * 0.3) continue; const w = D * 0.3 + (a + b) * 4; if (!best || w < best.c) best = { c: w, to: l }; }
      if (best) { const f = v.front, from = { P: [[f[0] - s, f[1] - c, f[2]], [...f]], lane: true, e: best.to.e, dir: best.to.dir, i: best.to.i, n: best.to.n, from: null, to: null, lights: [], bus: [] }; best = { path: [Object.assign(net.turn(from, best.to), { junction: true }), best.to], s: 0, side: 0 }; }
    }
    v.rest = 0; if (!best) { if ((v.off += 1) > 4) v.stalled = true; return; } v.onRails = true; v.path = best.path; v.s = best.s; v.next = null; v.speed = 0; v.accel = 0; v.lead = null; v.think = 0; v.stuck = 0; swerve(v, best.side - v.hug, 0, 13); extend(v); me.stats.rejoined = (me.stats.rejoined || 0) + 1;
  }

  // ---------------------------------------------------------------- frame
  /** center: player position. cars: every other car (player, missions). people: walkers. hero: player on foot, or null. night 0..1 */
  function step(dt, { center, cars = [], people = [], hero = null, night = 0, fx = null } = {}) {
    sirens = cars.filter((c) => c.siren === true); others = cars;
    dt = Math.min(dt, 0.05); clock = me.share ? (me.share.now() / 1000) % 86400 : clock + dt; frame++; if (Math.hypot(center.x - centre.x, center.z - centre.z) > 260) { for (const v of [...list]) remove(v); fresh = 0; nearbyT = 0; } centre = { x: center.x, z: center.z }; net.update(center.x, center.z);
    recast(dt);
    if ((nearbyT -= dt) <= 0) { nearbyT = 0.8; for (const [id, n] of me.trouble) if (n < 0.05) me.trouble.delete(id); else me.trouble.set(id, n * Math.exp(-0.8 / 300)); nearby = net.around(center.x, center.z, reach).filter((e) => e.L > 18 && e.P.some((p, i) => Math.hypot(p[0] - center.x, p[1] - center.z) < reach + 60)).map((e) => ({ e, w: BUSY[e.rank] * Math.min(e.L, 300) * net.laneCount(e) * (e.ow ? 1 : 2) })); nearby.sum = nearby.reduce((a, q) => a + q.w, 0); }
    solids.length = 0; for (const v of list) addSolid(v); for (const c of cars) if (Math.hypot(c.position.x - center.x, c.position.z - center.z) < 320) addSolid(c); for (const p of people) if (p.position) addPerson(p); if (hero) addPerson(hero, true);
    const target = Math.min(me.count, Math.ceil(nearby.sum / 85)); if (nearby.length && fresh < 1.5) { fresh += dt; for (let i = 0; i < 6 && list.length < target; i++) spawn(center, true); } else if ((spawnT -= dt) <= 0) { spawnT = 0.12; if (list.length < target) spawn(center, false); }
    for (const v of [...list]) {
      if (v.guest) me.share.follow(v, dt); else if (v.onRails) drive(v, dt); else slide(v, dt); if (v.gone) continue; tug(v); const d = Math.hypot(v.position.x - center.x, v.position.z - center.z); if (!v.guest && (d > reach + 90 || (d > reach * 1.06 && !v.seen) || (v.stalled && !v.seen && d > 90) || (v.end && !v.seen && v.speed < 1))) { remove(v); continue; }
      const on = clock % 0.76 < 0.4 && !v.burning && !v.wrecked ? 1 : 0, hazard = v.wasParked ? (v.alarm = Math.max(0, v.alarm - dt)) > 0 : v.stalled || !v.onRails; v.lamp[0] = night > 0.2 && !(v.health < WEAK.smoke) && !v.burning ? 1 : 0; if (v.two && !v.riding) v.lamp[0] = 0; v.lamp[1] = v.onRails && !v.stalled && (v.accel < -0.7 || v.speed < 0.25) ? 1 : 0; v.lamp[2] = on && (hazard || v.blink < 0) ? 1 : 0; v.lamp[3] = on && (hazard || v.blink > 0) ? 1 : 0;
      smoulder(v, dt, fx);
    }
    parked.step(dt, center, list, cars, me.count > 0); collideCars([...cars, ...list, ...parked.touchable([...cars, ...list.filter((v) => !v.onRails)]), ...list.filter((v) => v.van).map((v) => v.van)], dt, (h) => { if (h.a.tractor) h.a = h.a.tractor; if (h.b.tractor) h.b = h.b.tractor; const T = [h.a, h.b].find((c) => c.traffic); if (T && fx && h.speed > 3) for (let i = 0; i < Math.min(14, h.speed); i++) fx.emit(i % 2 ? 'spark' : 'shard', [h.x, T.position.y + 0.6, h.z], [0, 0, 0], [0, 0, 0]); if (T) { const c = h.a === T ? h.b : h.a; if (!c.traffic) (me.onHit || onHit)?.({ car: c, vehicle: T, speed: h.speed }); } }, (a, b) => (a.tractor || a) === (b.tractor || b) || (a.guest && b.guest) || slips(a, b) || slips(b, a) || me.skip?.(a, b));
    if (me.onRedLight) for (const c of cars) runs(c);
    lights.step(center.x, center.z); fleet.draw([...list, ...parked.near], camera, night); if (sound.on && frame % 4 === 0) sound.step([...list].sort((a, b) => a.eyeDist - b.eyeDist), camera);
  }
  function runs(c) { // did the front of a car cross a stop line on red
    const m = (c.centre || 0) + c.size.length / 2, x = c.position.x + Math.sin(c.heading) * m, z = c.position.z + Math.cos(c.heading) * m, was = lines.get(c); lines.set(c, { x, z }); if (!was || Math.hypot(x - was.x, z - was.z) > 6 || Math.hypot(x - was.x, z - was.z) < 1e-4) return;
    for (const { l, k, e, o } of lights.list) { const dx = x - o[0], dz = z - o[1]; if (dx * dx + dz * dz > 700) continue; const a = (was.x - o[0]) * o[3] + (was.z - o[1]) * o[4], b = dx * o[3] + dz * o[4]; if (a >= 0 || b < 0) continue; const side = o[3] * dz - o[4] * dx, q = net.span(e), right = q.r - net.laneOffset(e, l.i); if (side > right + 0.5 || side < right - q.W - 0.5) continue; if (net.phase(k.c, k.g) === 'r') { me.stats.runs++; me.onRedLight({ car: c, x, z }); return; } }
  }
  function reset(some = null) { if (some) return some.forEach((v) => remove(v, true)); for (const v of [...list]) remove(v); parked.clear(); fresh = 0; }
  /** Hand a vehicle over to somebody else (the player gets in): it leaves traffic, and what is returned describes it. */
  function take(v) { if (v.parked) { parked.taken(v); const p = v.position; return { gid: v.gid, plate: v.plate, model: v.type, color: v.color, x: p.x, y: p.y, z: p.z, heading: v.heading, speed: 0, health: 100, parked: v }; } const o = { gid: v.gid, plate: v.plate, model: v.type, color: v.color, x: v.position.x, y: v.position.y, z: v.position.z, heading: v.heading, speed: v.speed, health: v.health }; mine(v); remove(v, true); return o; }
  /** Put a car back into traffic, on the lane under it. */
  function give(o) { let best = null; for (const e of net.around(o.x, o.z, 12)) for (const d of e.ow ? [1] : [1, -1]) for (let i = 0; i < net.laneCount(e); i++) { const l = net.lane(e, d, i), p = project(l, o.x, o.z); at(l, p.s, o5); const a = Math.abs(wrap(Math.atan2(o5[3], o5[4]) - o.heading)); if (p.d < 6 && a < 1.2 && (!best || p.d + a * 3 < best.c)) best = { c: p.d + a * 3, l, s: p.s }; } if (!best) return null; const v = make(o.model, best.l, best.s, 0); if (o.gid) v.gid = o.gid; v.paint.set(o.color); v.color = o.color; v.heading = o.heading; const S = Math.sin(o.heading) * v.wb / 2, C = Math.cos(o.heading) * v.wb / 2; v.front = [o.x + S, o.z + C, o.y || 0]; v.rear = [o.x - S, o.z - C, o.y || 0]; const p = project(best.l, ...v.front); v.s = p.s; swerve(v, p.side, 0, 12); pose(v, 0); return v; }
  function dispose() { for (const v of [...list]) remove(v); fleet.dispose(); lights.dispose(); if (city?.lights === lights) city.lights = null; sound.dispose(); }
  return me;
}
