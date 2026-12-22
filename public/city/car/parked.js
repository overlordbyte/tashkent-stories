// Map game plugin (plugins.json: "car/parked.js"): motorcycles standing at the roadside, ready to ride away.
// One is loaded only when the player is near its place, and goes away again when nobody took it.
export const credits = [{ title: 'Motorcycle Custom Bike "JAWA" (low poly)', source: 'https://sketchfab.com/3d-models/motorcycle-custom-bike-jawa-low-poly-13771fe558604aedae09b5157029e790', author: 'kreems', license: 'CC BY 4.0', licenseUrl: 'https://creativecommons.org/licenses/by/4.0/' }];

// lon, lat near which a motorcycle waits; the first one is close to where the game starts
const PLACES = [[69.2526, 41.3165], [69.2806, 41.3098], [69.2693, 41.3154], [69.2493, 41.3112], [69.2372, 41.3262], [69.2399, 41.3362], [69.2868, 41.3448], [69.2716, 41.3085], [69.2245, 41.3065], [69.2145, 41.2815], [69.2262, 41.2612], [69.2885, 41.3655], [69.4255, 41.3200]];
const NEAR = 160, FAR = 260;

export async function create({ THREE, GLTFLoader, game }) {
  const carBase = new URL((game.base || './') + 'car/', document.baseURI).href, { createCar } = await import(/* webpackIgnore: true */ /* turbopackIgnore: true */ carBase + 'car.js');
  const places = PLACES.map(([lon, lat]) => { const [x, z] = game.city.lonLat(lon, lat); return { x, z, bike: null, free: true }; }); let wait = 0, gone = false;

  // a clear spot just outside the kerb of the street the player lands on, ahead of the car
  function spot(p) {
    const c = game.city, r = c.nearestRoad(p.x, p.z, 3) || c.nearestRoad(p.x, p.z, 1); if (!r || r.dist > 220) return null; const s = Math.sin(r.heading), k = Math.cos(r.heading);
    for (const ahead of [7, 11, 16, 22, -8, -13, -19]) for (const side of [1, -1]) for (let off = 2; off < 16; off += 0.5) {
      const x = r.x + s * ahead + k * off * side, z = r.z + k * ahead - s * off * side, y = c.heightAt(x, z, 1), q = c.roadAt(x, z, y); if (q && q.dist < q.width / 2 + 0.9) continue; // still on a road
      if (Math.abs(y) > 1.5 || c.collide(x, z, 1.1, y)) break; if (game.cars.some((o) => Math.hypot(o.position.x - x, o.position.z - z) < 3)) continue; return { x, z, y, heading: r.heading + side * 0.35 };
    } return null;
  }
  function bring(p) {
    const at = spot(p); if (!at) return; p.free = false;
    const bike = (p.bike = createCar({ THREE, scene: game.scene, city: game.city, GLTFLoader, carBase, model: 'jawa', camera: game.camera, light: true })); // the full model comes when somebody walks up to it bike.rider = false; bike.object.visible = false;
    bike.ready.then(() => { if (gone || p.bike !== bike) return; bike.rider = false; bike.reset(at.x, at.z, at.heading, at.y + 1); bike.object.visible = true; bike.parkedAt = at; game.cars.push(bike); }).catch((e) => { console.warn('bike', e.message); p.bike = null; });
  }
  function drop(p) { const b = p.bike; p.bike = null; p.free = true; if (!b) return; const i = game.cars.indexOf(b); if (i >= 0) game.cars.splice(i, 1); b.dispose(); }

  return {
    credits, places,
    step(dt) {
      const me = game.player.position;
      for (const p of places) { const b = p.bike; if (!b) continue; if (b.taken) { p.bike = null; continue; } if (b.parkedAt) { const d = b.position.distanceTo(me); if (d < 12 && game.renderer) b.full?.(); if (d < 70 || Math.abs(b.speed) > 0.1 || b.down) b.step(dt, { handbrake: 1 }); if (d > FAR) drop(p); } }
      if ((wait -= dt) > 0) return; wait = 0.5;
      for (const p of places) { const d = Math.hypot(p.x - me.x, p.z - me.z); if (d > FAR && !p.bike) p.free = true; else if (d < NEAR && p.free) bring(p); }
    },
    dispose() { gone = true; for (const p of places) drop(p); },
  };
}
