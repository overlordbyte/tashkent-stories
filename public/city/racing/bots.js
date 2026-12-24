// Rivals for somebody who races alone: full cars driven by missions/driver.js. They are not sent to other players.
const NAMES = [['Sardor', 'm2'], ['Jahongir', 'm1'], ['Malika', 'f2'], ['Bekzod', 'm4'], ['Nilufar', 'f1']], clamp = (v, a, b) => Math.min(b, Math.max(a, v));

export async function createBots({ match, track, pool, all, count, rec, colors }) {
  const { game, THREE, GLTFLoader, clone } = match, root = new URL(game.base, document.baseURI).href, get = (f) => import(/* webpackIgnore: true */ /* turbopackIgnore: true */ root + f);
  const [{ createCar }, { createDriver }, { createActor }, { createCharacter }] = await Promise.all(['car/car.js', 'missions/driver.js', 'missions/actors.js', 'character/character.js'].map(get)), list = []; let gone = false;
  const quick = pool.filter((c) => !c.bike && c.top > 120), four = quick.length ? quick : pool.filter((c) => !c.bike), choice = four.length ? four : [{ id: 'nexia', name: 'Daewoo Nexia 2', top: 173 }];
  for (let i = 0; i < count; i++) {
    const c = choice[Math.floor(match.random() * choice.length)], [name, look] = NAMES[i], slot = track.slot(i), color = colors[(i * 4 + 1) % colors.length], car = createCar({ THREE, GLTFLoader, scene: game.scene, city: game.city, camera: game.camera, carBase: root + 'car/', model: c.id, color }), r = rec('bot' + i, name);
    Object.assign(r, { bot: true, ready: true, car: c.name, s: slot.s }); all.set(r.id, r); car.locked = true; const from = slot.s, pace = clamp(c.top / 3.6 * 0.8, 15, 46) * (0.94 + i * 0.03), d = createDriver(car, { routes: [track.road(from)], limit: pace, grip: 6.4, brave: 1.04, decel: 6.5, end: 4 });
    const b = { car, d, r, from, pace, slot, ok: false, man: null, next: 0, lap: 0, side: i % 2 ? 2.2 : -2.2 }; list.push(b); game.cars.push(car);
    car.ready.then(() => { if (gone) return; car.reset(slot.x, slot.z, slot.heading); b.ok = true; car.start?.(); car.audio?.mute?.(game.quiet); car.lights?.(game.time !== 'day'); b.man = createActor({ THREE, GLTFLoader, clone, scene: game.scene, city: game.city, createCharacter, base: root + 'character/', look, x: slot.x, z: slot.z }); b.man.drive(car); }).catch((e) => { console.warn('race bot', e); all.delete(r.id); });
  }
  const others = [];
  return {
    step(dt, { go, my }) {
      others.length = 0; for (const c of game.cars) others.push(c);
      for (const b of list) { if (!b.ok) continue; const { car, d, r } = b;
        if (!go) car.step(dt, { throttle: 0, brake: 0, steer: 0, handbrake: 1 });
        else { b.t = (b.t || 0) + dt; d.side = b.side * (b.t < 6 ? 1 : 0.55); // stays near: a little quicker when behind, easier when far ahead
          d.limit = clamp(b.pace - (r.s - my.s) * 0.02, b.pace * 0.72, b.pace * 1.12); const over = r.fin !== null; d.halt = over; d.step(dt, { others, camera: game.camera }); if (!over) { r.s = Math.min(track.total, b.from + d.s); r.v = car.speed; }
          const t = match.now() - match.data.go; while (!over && b.next < track.all && r.s >= track.gate(b.next) - 1) { b.next++; r.n = b.next; (r.split ||= {})[b.next] = t; if (b.next % track.gates.length === 0) { const l = t - b.lap; b.lap = t; r.best = Math.min(r.best ?? 1e12, l); } if (b.next === track.all) r.fin = Math.round(t); }
          if (car.burning || car.wrecked) { const p = track.at(r.s, b.side); car.reset(p.x, p.z, p.heading, car.position.y + 0.3); } }
        b.man?.step(dt, { camera: game.camera, cars: [], quick: car.position.distanceTo(game.player.position) < 45 }); }
    },
    dots(g, X, Y, r) { for (const b of list) { g.beginPath(); g.arc(X(b.car.position.x), Y(b.car.position.z), r, 0, 7); g.fillStyle = '#7b3fe4'; g.strokeStyle = '#fff'; g.lineWidth = r / 3; g.fill(); g.stroke(); } },
    list, dispose() { gone = true; for (const b of list) { b.man?.dispose(); const i = game.cars.indexOf(b.car); if (i >= 0) game.cars.splice(i, 1); b.car.dispose(); } },
  };
}
