// People with a part in a mission: they wait, turn to the player, walk up to a car, ride in it, run off.
const wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a)), LODS = (n) => [{ url: `people/${n}.lod1.glb`, distance: 0 }, { url: `people/${n}.lod2.glb`, distance: 18 }];

export function createActor({ THREE, GLTFLoader, clone, scene, city, createCharacter, base, look, wear = [], x, z, heading = 0 }) {
  const woman = look[0] === 'f', c = createCharacter({ THREE, GLTFLoader, clone, scene, city, base, wear, gait: woman ? 'f' : '', height: woman ? 1.67 : 1.78, lods: LODS(look) });
  const me = { c, x, z, heading, ok: false, position: c.position, facing: null, goal: null, then: null, seat: null, down: 0 }; let gone = false, t = 0, ride = null;
  c.object.visible = false; c.ready.then(() => { if (gone) return; c.revive(x, z, heading); if (ride) sit(ride); me.ok = true; c.object.visible = true; }).catch((e) => console.warn('actor', look, e));
  // Same car seen from another seat, for the character's own sitting pose.
  function seatIn(car, side) { const y = car.seat.y, z0 = car.seat.z, X = Math.abs(car.seat.x) * side, p = { side, get position() { return car.position; }, get heading() { return car.heading; }, get object() { return car.object; }, get velocity() { return car.velocity; }, get size() { return car.size; }, get burning() { return car.burning; }, steer: 0, throttle: 0, setDoor() {}, onCrash: null, seat: { x: X, y, z: z0 }, wheel: side < 0 ? { x: X, y: y + 0.19, z: z0 + 0.36, r: 0.1 } : car.wheel }; return p; }
  function sit(car) { if (!c.rig) { ride = car; return; } c.car = car; c.mode = 'seat'; c.speed = 0; ride = car; }
  // walk to a place; arrive(ok) is called once, also when the way is blocked for too long
  me.go = (gx, gz, gait = 'walk', arrive = null, limit = 14) => { me.goal = { x: gx, z: gz, gait, limit }; me.then = arrive; t = 0; };
  me.board = (car, arrive) => { const side = -1, walk = () => { const s = Math.sin(car.heading), k = Math.cos(car.heading), X = side * ((car.size?.width || 1.7) / 2 + 0.45), dx = c.position.x - car.position.x, dz = c.position.z - car.position.z, lx = dx * k - dz * s, lz = dx * s + dz * k, end = (car.size?.length || 4.4) / 2 + 0.7;
      const L = lx * side > (car.size?.width || 1.7) / 2 ? [X, -0.1] : Math.abs(lz) > end - 0.3 ? [X * 1.2, Math.sign(lz) * end] : [lx, (lz > 0 ? 1 : -1) * end]; const px = car.position.x + L[0] * k + L[1] * s, pz = car.position.z - L[0] * s + L[1] * k, last = L[1] === -0.1;
      me.go(px, pz, Math.hypot(px - c.position.x, pz - c.position.z) > 3 ? 'run' : 'walk', () => { if (!last && (me.tries = (me.tries || 0) + 1) < 5) return walk(); me.tries = 0; car.audio?.play?.('clunk', 0.5, { rate: 1.2 }); sit(seatIn(car, side)); arrive?.(); }, 7); }; walk(); };
  me.drive = (car) => sit(seatIn(car, 1));
  me.leave = (car) => { if (!ride) return; const side = ride.side, s = Math.sin(car.heading), k = Math.cos(car.heading), X = side * ((car.size?.width || 1.7) / 2 + 0.45); ride = null; c.revive(car.position.x + X * k, car.position.z - X * s, car.heading + side * 1.5); car.audio?.play?.('clunk', 0.5); };
  Object.defineProperty(me, 'riding', { get: () => !!ride });
  me.step = (dt, { camera, cars, quick = true }) => {
    if (!me.ok) return; let x = 0, z = 0, gait = 'walk'; c.cars = ride ? [] : cars;
    if (!c.alive) { if ((me.down += dt) > 9 && !ride) { me.down = 0; c.revive(me.x, me.z, me.heading); } }
    else if (me.goal && c.mode === 'move') { const g = me.goal, dx = g.x - c.position.x, dz = g.z - c.position.z, d = Math.hypot(dx, dz); t += dt; if (d < 0.35 || t > g.limit) { me.goal = null; const f = me.then; me.then = null; f?.(d < 0.8); } else { const m = Math.min(1, 0.45 + d); x = dx / d * m; z = dz / d * m; gait = d < 1.6 && g.gait !== 'sprint' ? 'walk' : g.gait; const w = city.collide?.(c.position.x + x * 0.7, c.position.z + z * 0.7, 0.3, 0.9); if (w) { x += w.nx * 1.2; z += w.nz * 1.2; const l = Math.hypot(x, z) || 1; x /= l; z /= l; } } }
    else if (me.facing && c.mode === 'move') { const a = wrap(Math.atan2(me.facing.x - c.position.x, me.facing.z - c.position.z) - c.heading); c.heading += Math.sign(a) * Math.min(Math.abs(a), dt * 3.5); }
    if (quick || !ride) c.step(dt, { x, z, gait }); c.updateDetail(camera);
  };
  me.dispose = () => { gone = true; me.ok = false; c.dispose(); };
  return me;
}
