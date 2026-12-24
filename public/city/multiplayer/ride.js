// Riding in a friend's car: G at a passenger door, F (or the button) to get out. The friend drives; my browser only sits me into their car.
export function createRide({ THREE, game, ghosts, online, names }) {
  const focus = new THREE.Vector3(), at = new THREE.Vector3(), was = new THREE.Vector3(); let yaw = null, idle = 9, told = false, look = 0, spot = null, hitT = 0, sample = 0, inside = false, lost = 0;
  const hero = () => game.hero, riding = () => hero()?.riding?.car?.playerId ? hero().riding : null;
  const taken = (id) => [...ghosts.list.values()].filter((g) => g.ride?.[0] === id).map((g) => g.ride[1] - 1);
  /** The nearest free seat in another player's car, or null. */
  function seat() {
    const h = hero(); if (!h?.nearestSeat || h.mode !== 'move') return null; let best = null;
    for (const g of ghosts.list.values()) { const c = g.car, d = c ? c.position.distanceTo(h.position) : 99; if (d > 9 || c.wrecked || c.burning || (best && d > best.d)) continue; const n = h.nearestSeat(c, taken(g.id)); if (n >= 0) best = { d, car: c, n, id: g.id }; }
    return best;
  }
  const own = () => game.cars.some((c) => !c.locked && hero().canEnter(c));
  const getIn = () => { const s = seat(); if (!s || !hero().ride(s.car, s.n)) return false; inside = true; return true; };
  const getOut = () => { const h = hero(); if (h.mode === 'ride' && !h.leave()) h.leave({ jump: true }); return true; };
  const keyed = (e) => { if (e.code !== 'KeyG' || e.repeat || !game.started || /INPUT|TEXTAREA|SELECT/.test(e.target?.tagName) || game.menu?.open || !hero()?.alive || game.plugins.some((p) => p.locked)) return; if (riding()) getOut(); else if (!getIn()) game.say('Yaqinda boʻsh joyli mashina yoʻq'); };
  addEventListener('keydown', keyed);

  return {
    /** For the state message: [player, seat + 1] */
    get seat() { const r = riding(); return r ? [r.car.playerId, r.n + 1] : null; },
    onUse() { const h = hero(); if (riding()) return getOut(); return h?.mode === 'move' && !own() && getIn(); },
    useHint() { const r = riding(); if (r) return hero().mode !== 'ride' ? '' : Math.abs(r.car.speed) < 1 ? 'Mashinadan tushish' : 'Mashinadan sakrash'; return spot && !own() ? 'Doʻst mashinasiga oʻtirish' : null; },
    step(dt) {
      const h = hero(); if (!h) return; if ((look -= dt) < 0) { look = 0.3; spot = seat(); if (spot && own() && !told) { told = true; game.say(`G: ${names.get(spot.id) || 'doʻst'} mashinasiga oʻtirish`, 4); } }
      const r = riding(); if (!r) { inside = false; yaw = null; sample = 0; return; } const c = r.car;
      if (!game.cars.includes(c)) { // the driver's line broke for a moment, or they left, or took another car
        const next = ghosts.list.get(c.playerId)?.car; if (next && next.position.distanceTo(c.position) < 60 && h.seatsOf(next)[r.n] && h.mode === 'ride' && h.ride(next, r.n, { now: true })) { lost = 0; return; }
        if ((lost += dt) > (next ? 0 : 5) || h.mode !== 'ride') { lost = 0; if (h.riding) h.leave({ now: true }); game.say('Mashina ketib qoldi'); } return;
      } lost = 0;
      const rival = [...ghosts.list.values()].find((g) => g.ride?.[0] === c.playerId && g.ride[1] === r.n + 1); if (rival && rival.id < online.me?.id && h.mode === 'ride') { h.leave({ now: true }); game.say('Bu joy band'); return; } // both at once: the earlier player keeps it
      // the driver's browser knows of the crash, mine only sees the car stop
      hitT = Math.max(0, hitT - dt); if ((sample += dt) > 0.12) { const dv = was.distanceTo(c.velocity); if (sample < 0.4 && inside === 'yes' && dv > 6 && hitT === 0) { hitT = 1; h.crash?.(dv); } was.copy(c.velocity); sample = 0; inside = 'yes'; }
    },
    camera(dt) { // behind the car, as for its driver; the mouse turns it
      const r = riding(); if (!r || hero().mode !== 'ride') { yaw = null; return false; } const c = r.car, l = game.look, cam = game.camera, L = c.size?.length || 4.4, H = c.size?.height || 1.5;
      if (yaw === null) { focus.copy(cam.position).lerp(c.position, 0.6); yaw = l.yaw; idle = 9; } if (Math.abs(l.yaw - yaw) > 1e-6) idle = 0; else idle += dt;
      if (idle > 1.5 && Math.abs(c.speed) > 2) { const d = Math.atan2(Math.sin(c.heading - l.yaw), Math.cos(c.heading - l.yaw)); l.yaw += d * Math.min(1, dt * 2.2); } yaw = l.yaw;
      at.copy(c.position); at.y += H * 0.85; if (focus.distanceToSquared(at) > 900) focus.copy(at); else focus.lerp(at, 1 - Math.exp(-dt * 14));
      const p = Math.max(-0.2, l.pitch), k = Math.cos(p), dx = -Math.sin(yaw) * k, dz = -Math.cos(yaw) * k, dy = Math.sin(p), D = L * 0.75 + 3 + Math.min(1.5, Math.abs(c.speed) * 0.04); let far = D;
      for (let s = 1.5; s <= D; s += 0.4) if (game.city.collide(focus.x + dx * s, focus.z + dz * s, 0.25, Math.max(0, focus.y + dy * s - 0.3))) { far = Math.max(1.5, s - 0.4); break; }
      cam.position.set(focus.x + dx * far, focus.y + dy * far, focus.z + dz * far); cam.position.y = Math.max(cam.position.y, (game.city.heightAt(cam.position.x, cam.position.z, focus.y) || 0) + 0.3); cam.lookAt(focus); return true;
    },
    dispose() { removeEventListener('keydown', keyed); },
  };
}
