// Map game plugin (plugins.json: "car/parked.js"): motorcycles, bicycles (velo.json) and every vehicle of catalog.js standing at the roadside, ready to drive away.
// One is loaded only when the player is near its place, and goes away again when nobody took it.
export const credits = [{ title: 'Motorcycle Custom Bike "JAWA" (low poly)', source: 'https://sketchfab.com/3d-models/motorcycle-custom-bike-jawa-low-poly-13771fe558604aedae09b5157029e790', author: 'kreems', license: 'CC BY 4.0', licenseUrl: 'https://creativecommons.org/licenses/by/4.0/' }];

// lon, lat near which a motorcycle waits; the first one is close to where the game starts
const PLACES = [[69.2526, 41.3165], [69.2806, 41.3098], [69.2693, 41.3154], [69.2493, 41.3112], [69.2372, 41.3262], [69.2399, 41.3362], [69.2868, 41.3448], [69.2716, 41.3085], [69.2245, 41.3065], [69.2145, 41.2815], [69.2262, 41.2612], [69.2885, 41.3655], [69.4255, 41.3200]];
// The vehicles of catalog.js: three near the start, the others spread over the city, one in each square of a 7 x 7 grid; always the same place for the same car.
const START = [['burgut', 69.25412, 41.31593], ['chaqmoq', 69.25341, 41.31745], ['alpomish', 69.2497, 41.3159]];
const GRID = { lon: [69.185, 69.352], lat: [41.256, 41.374], n: 7 };
const PAINT = ['#1d7f86', '#a8322a', '#2f5fa8', '#d39a2a', '#3c7a45', '#4a4d55']; // of the bicycles
const NEAR = 210, FAR = 320;

export async function create({ THREE, GLTFLoader, game }) {
  const carBase = new URL((game.base || './') + 'car/', document.baseURI).href, { createCar, CARS } = await import(/* webpackIgnore: true */ /* turbopackIgnore: true */ carBase + 'car.js');
  const put = (model, lon, lat) => { const [x, z] = game.city.lonLat(lon, lat); return { model, x, z, bike: null, free: true }; }, places = PLACES.map(([lon, lat]) => put('jawa', lon, lat)); START.forEach((a) => places.push(put(...a)));
  Object.keys(CARS).filter((id) => CARS[id].done && !START.some(([m]) => m === id)).forEach((id, i) => { const c = (i * 19 + 5) % (GRID.n * GRID.n), at = ([a, b], k, j) => a + (b - a) * (k + 0.3 + ((i * j) % 5) * 0.1) / GRID.n; places.push(put(id, at(GRID.lon, c % GRID.n, 7), at(GRID.lat, Math.floor(c / GRID.n), 3))); });
  fetch(new URL('velo.json', carBase)).then((r) => r.json()).then((l) => l.forEach(([x, z], i) => places.push({ model: 'chigirtka', x, z, bike: null, free: true, color: PAINT[(i * 5) % 6], turn: (i * 2.4) % 6.28 }))).catch((e) => console.warn('bicycles', e.message));
  let wait = 0, gone = false; // 19 and 49 share no factor: every square once

  // is this right in front of a car that stands there to be driven off, or beside it, where people walk to its door?
  const inFront = (x, z) => game.cars.some((o) => { if (o.traffic || o.parkedAt || Math.abs(o.speed) > 0.5) return false; const dx = x - o.position.x, dz = z - o.position.z, s = Math.sin(o.heading), c = Math.cos(o.heading), a = dx * s + dz * c, l = dx * c - dz * s; return (a > 0 && a < 26 && Math.abs(l) < 2.4) || (Math.abs(a) < 5 && Math.abs(l) < 4.5); });
  // a clear spot just outside the kerb of the street the player lands on, ahead of the car
  function spot(p) {
    const c = game.city, r = c.nearestRoad(p.x, p.z, 3) || c.nearestRoad(p.x, p.z, 1); if (!r || r.dist > 220) return null; const s = Math.sin(r.heading), k = Math.cos(r.heading);
    for (const ahead of [7, 11, 16, 22, -8, -13, -19]) for (const side of [1, -1]) for (let off = 2; off < 16; off += 0.5) {
      const x = r.x + s * ahead + k * off * side, z = r.z + k * ahead - s * off * side, y = c.heightAt(x, z, 1), q = c.roadAt(x, z, y); if (q && q.dist < q.width / 2 + 0.9) continue; // still on a road
      if (Math.abs(y) > 1.5 || c.collide(x, z, 1.1, y)) break; if (game.cars.some((o) => Math.hypot(o.position.x - x, o.position.z - z) < 3) || inFront(x, z)) continue; return { x, z, y, heading: r.heading + side * 0.35 };
    } return null;
  }
  // a bicycle stands anywhere people walk: the first free spot around its place, off the road and out of the water
  function yard(p) {
    const c = game.city; if (c.loaded?.(p.x, p.z) === false) return null; for (let r = 0; r < 44; r += 2.2) for (let a = p.turn, n = Math.max(1, Math.round(r * 1.6)), i = 0; i < n; i++, a += 6.2832 / n) {
      const x = p.x + Math.sin(a) * r, z = p.z + Math.cos(a) * r, y = c.heightAt(x, z, 1); if (Math.abs(y) > 0.6 || c.water?.off?.(x, z) > 0 || c.collide(x, z, 1.3, y)) continue; const q = c.roadAt(x, z, y); if (q && q.dist < q.width / 2 + (q.rank > 0 ? 1.6 : 0.5)) continue;
      if (game.cars.some((o) => Math.hypot(o.position.x - x, o.position.z - z) < 3.5) || inFront(x, z)) continue; let h = p.turn; for (let j = 0; j < 8; j++) { const t = p.turn + j * 0.785; if ([2, 4, 6, 8].every((d) => !c.collide(x + Math.sin(t) * d, z + Math.cos(t) * d, 0.7, y))) { h = t; break; } } return { x, z, y, heading: h }; // the way ahead is free
    } return null;
  }
  // cars stand along the street, the way its traffic goes; long ones need the whole length free
  function bay(p) {
    const n = p.tries || 0, px = p.x + [0, 130, -130, 0, 0][n], pz = p.z + [0, 0, 0, 130, -130][n]; // no room here: look a little further along
    const c = game.city, r = c.nearestRoad(px, pz, n % 2 ? 1 : 3) || c.nearestRoad(px, pz, 1), cfg = CARS[p.model], S = cfg.spec.size, T = cfg.trailer; if (!r || r.dist > 260) return null; const s = Math.sin(r.heading), k = Math.cos(r.heading), w = S.width / 2, mid = cfg.spec.bodyCentre || 0;
    const ends = [mid + S.length / 2, T ? T.hitch[2] - T.length - T.shape.rear : mid - S.length / 2], marks = []; for (let z = ends[0] - w; z > ends[1] + w; z -= 1.8) marks.push(z); marks.push(ends[1] + w);
    for (const ahead of [12, 20, 30, 42, -12, -22, -34, -48, 60, -64]) for (const side of [-1, 1]) for (let off = 2; off < 18; off += 0.5) {
      const x = r.x + s * ahead + k * off * side, z = r.z + k * ahead - s * off * side, y = c.heightAt(x, z, 1), dir = -side; if (Math.abs(y) > 1.5) break; let road = false, hit = false;
      for (const m of marks) { const mx = x + s * m * dir, mz = z + k * m * dir, my = c.heightAt(mx, mz, 1), q = c.roadAt(mx, mz, my); if (q && q.dist < q.width / 2 + w + 0.35) { road = true; break; } if (Math.abs(my - y) > 0.5 || c.collide(mx, mz, w + 0.3, my)) { hit = true; break; } }
      if (road) continue; if (hit) { if (off > 12) break; continue; } if (game.cars.some((o) => Math.hypot(o.position.x - x, o.position.z - z) < 3 + S.length / 2)) continue; return { x, z, y, heading: r.heading + (dir < 0 ? Math.PI : 0) };
    } return null;
  }
  function bring(p) {
    const moto = !!CARS[p.model].bike, at = p.turn !== undefined ? yard(p) : moto ? spot(p) : bay(p); if (!at) { p.tries = (p.tries || 0) + 1; p.free = p.tries < 5; return; } p.tries = 0; p.free = false; // the street may not be loaded yet: a few tries, then not until the next visit
    const bike = (p.bike = createCar({ THREE, scene: game.scene, city: game.city, GLTFLoader, carBase, model: p.model, camera: game.camera, light: true, color: p.color || null })); // the full model comes when somebody walks up to it
    if (moto) bike.rider = false; bike.object.visible = false; // not seen before it has its place
    bike.ready.then(() => { if (gone || p.bike !== bike) return; if (moto ? inFront(at.x, at.z) : game.cars.some((o) => !o.traffic && Math.hypot(o.position.x - at.x, o.position.z - at.z) < 3 + CARS[p.model].spec.size.length / 2)) { drop(p); return; } /* a car came to stand there while the model was loading */ if (moto) bike.rider = false; bike.reset(at.x, at.z, at.heading, at.y + 1); bike.object.visible = true; bike.parkedAt = at; p.age = 0; game.cars.push(bike); }).catch((e) => { console.warn('bike', e.message); p.bike = null; });
  }
  function drop(p) { const b = p.bike; p.bike = null; p.free = true; if (!b) return; const i = game.cars.indexOf(b); if (i >= 0) game.cars.splice(i, 1); b.dispose(); }

  return {
    credits, places,
    step(dt) {
      const me = game.player.position;
      for (const p of places) { const b = p.bike; if (!b) continue; if (b.taken) { p.bike = null; continue; } if (b.parkedAt) { if (CARS[p.model].bike && (p.age += dt) < 15 && b.position.distanceTo(me) > 3 && inFront(b.position.x, b.position.z)) { drop(p); continue; } const d = b.position.distanceTo(me); if (d < 12 && game.renderer) b.full?.(); if (d < 70 || Math.abs(b.speed) > 0.1 || b.down) b.step(dt, { handbrake: 1 }); if (d > FAR) drop(p); } }
      if ((wait -= dt) > 0) return; wait = 0.7;
      for (const p of places) { const d = Math.hypot(p.x - me.x, p.z - me.z); if (d > FAR && !p.bike) { p.free = true; p.tries = 0; } else if (d < NEAR && p.free) { bring(p); break; } }
    },
    dispose() { gone = true; for (const p of places) drop(p); },
  };
}
