// Joins traffic to the map game (tashkent-map/site/game.js, plugins.json).
import { createTraffic } from './traffic.js';

const LINKS = 'https://creativecommons.org/licenses/by/4.0/';
export const credits = [
  { title: 'Daewoo Nexia 2', source: 'https://sketchfab.com/3d-models/daewoo-nexia-2-046bb8f994c3472393551ac7f729a477', author: 'Q.SARDOR', license: 'CC BY 4.0', licenseUrl: LINKS },
  { title: 'Tico car', source: 'https://sketchfab.com/3d-models/tico-car-d9c29cddd29847b49682be539fa79cfc', author: 'Jamshidbek', license: 'CC BY 4.0', licenseUrl: LINKS },
  { title: 'Torino BYD', source: 'https://sketchfab.com/3d-models/torino-byd-7395e1d063c14bbb8c246220373a0de7', author: 'lael.eugenio', license: 'CC BY 4.0', licenseUrl: LINKS },
];

export async function create({ THREE, GLTFLoader, game, base }) {
  const carBase = new URL((game.base || './') + 'car/', document.baseURI).href, [specs, cars] = await Promise.all([import(/* webpackIgnore: true */ /* turbopackIgnore: true */ carBase + 'physics.js'), import(/* webpackIgnore: true */ /* turbopackIgnore: true */ carBase + 'car.js')]);
  const traffic = createTraffic({ THREE, GLTFLoader, scene: game.scene, city: game.city, camera: game.camera, specs, cars: cars.CARS, base, carBase, count: game.touch ? 14 : 34, reach: game.touch ? 170 : 230, shadows: !game.touch });
  traffic.skip = (a, b) => (a.remote === true && (b === game.car || traffic.share?.covers(a))) || (b.remote === true && (a === game.car || traffic.share?.covers(b))); // multiplayer/contact.js settles player against player
  await traffic.net.ready; const NIGHT = { day: 0, evening: 0.4, night: 1 }; let lent = null, wait = 0, quiet = null;

  // A stopped car next to the player on foot is swapped for a full one that can be driven away
  function offer(dt) {
    const hero = game.hero; if (!hero || !hero.alive) return;
    if (lent) { const c = lent.car; if (c.taken) { lent = null; return; } if (lent.ready) { c.step(dt, { handbrake: 1 }); if (hero.mode === 'move' ? c.position.distanceTo(hero.position) > 9 : hero.car && hero.car !== c) { // walked away, or took another car: it must not stand at that door
        const o = { gid: lent.gid, model: lent.model, color: lent.color, x: c.position.x, y: c.position.y, z: c.position.z, heading: c.heading }; if (lent.spot) { if (c.health > 70) traffic.parked.back(lent.spot); } else if (c.health > 70) traffic.give(o); drop(); } } return; }
    if (hero.mode !== 'move' || (wait -= dt) > 0) return; wait = 0.15; if (!game.car?.wrecked && game.car?.position.distanceTo(hero.position) < 4 && hero.canEnter?.(game.car)) return; /* beside my own car: that one is meant */ let v = null, best = 3.4; for (const q of traffic.vehicles) { if (q.bus || q.two || q.own || q.empty || q.speed > 0.8 || q.stalled || !q.onRails) continue; const d = q.position.distanceTo(hero.position); if (d < best) { best = d; v = q; } } if (!v) v = park(hero); if (!v) return;
    const me = (lent = { model: v.type, color: v.color, ready: false, car: null }); me.car = cars.createCar({ THREE, scene: game.scene, city: game.city, GLTFLoader, carBase, model: v.type, color: v.color, camera: game.camera }); me.car.color = v.color; me.car.object.visible = false; me.car.reset(0, 0, 0); v.dwell = 9;
    me.car.ready.then(() => { if (lent !== me) return; if (v.gone || (!v.onRails && !v.wasParked)) return drop(); const o = traffic.take(v); me.spot = o.parked || null; me.gid = o.gid; Object.assign(me.car, { plate: o.plate, streetType: v.type }); if (o.plate) traffic.fleet.tags.add(me.car); me.car.reset(o.x, o.z, o.heading); me.car.object.visible = true; me.car.step(0.016, { handbrake: 1 }); me.car.lights(NIGHT[game.time] > 0.2); me.ready = true; game.cars.push(me.car); }).catch(() => { if (lent === me) lent = null; });
  }
  // the same for a parked car, but only when the player stays beside it: nobody wants a full car for each one walked past
  let by = null, byT = 0; traffic.blocked = (x, z) => !!game.metro?.stations && (game.metro.plans || []).some((L) => L.exits?.some((q) => Math.hypot(q.top[0] - x, q.top[1] - z) < 9));
  function park(hero) {
    let v = null, best = 2.6; for (const c of traffic.parked.close) { const d = c.position.distanceTo(hero.position); if (d < best) { best = d; v = c; } } for (const q of traffic.vehicles) if (q.wasParked && !q.guest && q.speed < 0.3 && q.health > 40 && !q.burning) { const d = q.position.distanceTo(hero.position); if (d < best) { best = d; v = q; } }
    if (v !== by) { by = v; byT = 0; } if (!v || (byT += 0.15) < 0.4 || hero.speed > 2.5) return null; return v;
  }
  function drop() { const c = lent?.car; lent = null; if (!c) return; const i = game.cars.indexOf(c); if (i >= 0) game.cars.splice(i, 1); traffic.fleet.tags.delete(c); c.dispose(); }

  // metres of free view in front of the player's lamps: other vehicles, people, walls (car/lights.js turns the beam down for what is close)
  let lookT = 0; function lookAhead(dt) {
    const me = game.car; if (!me || (lookT -= dt) > 0) return; lookT = 0.1; const s = Math.sin(me.heading), k = Math.cos(me.heading), p = me.position, nose = (me.size?.length || 4.4) / 2 + (me.centre || 0); let best = 40;
    const see = (q, half) => { const dx = q.x - p.x, dz = q.z - p.z, a = dx * s + dz * k - nose - half; if (a > -half && a < best && Math.abs(dx * k - dz * s) < 1.4 + Math.max(0, a) * 0.4 && Math.abs(q.y - p.y) < 3) best = Math.max(0, a); };
    for (const c of game.cars) if (c !== me) see(c.position, Math.abs(Math.cos(c.heading - me.heading)) * (c.size?.length || 4.4) / 2); for (const q of game.crowd?.list || []) if (!q.c.car) see(q.c.position, 0.2);
    for (let d = 1.5; d < best; d += 2.5) if (game.city.collide(p.x + s * (nose + d), p.z + k * (nose + d), 0.6, p.y + 0.8)) { best = d; break; } me.ahead = best;
  }

  function sync() { // people notice traffic too: walkers and the hero read game.cars
    const C = game.cars; for (const c of traffic.fleet.tags) if (c.owned || (c !== game.car && !C.includes(c))) traffic.fleet.tags.delete(c); // the garage draws the plate of an owned car
    for (let i = C.length - 1; i >= 0; i--) if (C[i].traffic && C[i].gone) C.splice(i, 1); for (const v of traffic.vehicles) if (!v.listed) { v.listed = true; C.push(v); }
    const near = traffic.parked.close; for (let i = C.length - 1; i >= 0; i--) if (C[i].parked && !near.includes(C[i])) { C[i].listed = false; C.splice(i, 1); } for (const c of near) if (!c.listed) { c.listed = true; C.push(c); }
  }
  // a motorcyclist comes off: he becomes a person who falls, gets up and walks away
  const thrown = []; traffic.onThrow = (v, vel, dv) => {
    v.empty = true; const s = Math.sin(v.heading), k = Math.cos(v.heading), p = game.crowd?.add?.({ x: v.position.x + k * 0.4 * v.side0, z: v.position.z - s * 0.4 * v.side0, face: v.heading }, { name: 'm2', wear: [] }); if (p) thrown.push({ p, vel: vel.multiplyScalar(dv > 9 ? 1 : 0.7), t: 1.5 });
  };
  function falls(dt) { for (let i = thrown.length - 1; i >= 0; i--) { const q = thrown[i]; if (q.p.ok && !q.p.dead) q.p.c.knockDown(q.vel); else if ((q.t -= dt) > 0 && !q.p.dead) continue; thrown.splice(i, 1); } }

  const plugin = {
    traffic, vehicles: traffic.vehicles, contact: true, credits,
    set onRedLight(f) { traffic.onRedLight = f; }, get onRedLight() { return traffic.onRedLight; }, set onHit(f) { traffic.onHit = f; }, get onHit() { return traffic.onHit; },
    step(dt) {
      lookAhead(dt); const p = game.player, hero = game.hero, foot = hero && !(hero.car && hero.mode !== 'toCar') ? hero : null; offer(dt); falls(dt);
      const others = new Set(game.cars.filter((c) => !c.traffic)); for (const q of game.plugins || []) for (const c of q.cars || []) others.add(c); if (lent && !lent.ready) others.delete(lent.car);
      if (!traffic.sound.on && game.started) traffic.sound.start(game.car?.audio?.ctx); if (quiet !== game.quiet) traffic.sound.mute((quiet = game.quiet));
      traffic.step(dt, { center: p.position, cars: [...others], people: [...(game.crowd?.list || []).filter((q) => !q.c.car).map((q) => q.c), ...(game.others || []).filter((c) => !c.car && !c.riding && c.object.visible && game.modes?.together?.(c.playerId) !== false)], hero: foot, night: NIGHT[game.time] ?? 0, fx: game.car?.effects }); sync();
    },
    onReset() { traffic.reset(); if (lent) drop(); sync(); },
    dispose() { if (lent) drop(); traffic.dispose(); if (game.traffic === plugin) game.traffic = null; },
  };
  game.traffic = plugin; return plugin;
}
