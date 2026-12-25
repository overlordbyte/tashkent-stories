// The player takes a police car: from an empty one or by pulling the officer out (the scene itself is hero.enter in character.js).
// Afterwards the car belongs to the player: H switches siren and lights, the officer goes after them on foot.
const gap = (a, b) => Math.hypot(a.x - b.x, a.z - b.z);
const REACH = 6, ICON = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M6 18v-5a6 6 0 0 1 12 0v5M4 21h16v-3H4zM12 3V1.5M4.5 6 3.4 4.9M19.5 6l1.1-1.1"/></svg>';

export function createTheft({ game, units, men, crime, arrest, onScreen, state }) {
  const cars = [], strays = []; // strays: officers whose car is gone
  const button = document.createElement('button'); button.type = 'button'; button.className = 'tp-siren'; button.setAttribute('aria-label', 'Sirena'); button.innerHTML = ICON; button.hidden = true; button.addEventListener('click', () => toggle()); game.hud.append(button);
  const mine = () => (game.driving && cars.includes(game.car) && !game.car.wrecked ? game.car : null), toggle = () => { const c = mine(); if (c) c.wail = !c.wail; };

  const key = (e) => { if (e.code === 'KeyH' && !e.repeat && !game.menu?.open && !/INPUT|TEXTAREA|SELECT/.test(e.target?.tagName)) toggle(); }; window.addEventListener('keydown', key);

  // the police car within reach, unless another car is nearer
  function nearest() {
    const h = game.hero, s = state(); if (!h?.alive || h.mode !== 'move' || s.bust || s.hold > 0 || units.some((u) => u.held)) return null; let best = null, d = REACH + 3;
    for (const u of units) { const e = gap(u.car.position, h.position); if (e < d && !u.car.wrecked && !u.car.burning && !u.car.flipped && (!u.man || !/exit|enter|toCar/.test(u.man.mode)) && h.canEnter(u.car)) { d = e; best = u; } }
    return best && !game.cars.some((c) => c !== best.car && !c.bus && !c.two && gap(c.position, h.position) < d && h.canEnter(c)) ? best : null; }
  function take(u, driver) {
    const c = u.car, i = units.indexOf(u), corpse = u.man && !u.man.alive && u.man.car === c ? u.man : null, out = driver || (corpse ? null : u.man); if (corpse) { corpse.object.visible = false; men.push(corpse); } /* a dead one makes room */ u.held = u.man = u.rider = null; if (i >= 0) units.splice(i, 1);
    Object.assign(c, { locked: false, stolen: true, wail: c.siren, siren: false, blocked: false }); if (u.plate) c.plate = u.plate; c.physics.enginePower = 1; for (const o of c.fine || []) o.visible = true; cars.push(c); if (out) strays.push({ m: out, t: 0, grab: 0, gone: 0 });
    if (!cars.includes(game.car)) before = game.car; game.take(c); crime(driver ? 3 : 2, driver ? 3 : 2, driver ? 'Politsiyachini tushirib, mashinasini oʻgʻirladingiz' : 'Politsiya mashinasini oʻgʻirladingiz'); hintT = 6; }
  // caught: the police car is taken back, the player's own one stands ready
  function confiscate() { const c = game.car, h = game.hero; if (!cars.includes(c) || !before || !game.cars.includes(before)) return; const p = c.position; if (h?.car === c) h.revive(p.x + Math.cos(c.heading) * 2, p.z - Math.sin(c.heading) * 2, c.heading); cars.splice(cars.indexOf(c), 1); c.siren = false; game.take(before); game.shed(c); }
  let hintT = 0, before = null;
  function carjack(car) { const u = units.find((q) => q.car === car); if (!u || u.held || car.wrecked) return null; const driver = u.rider?.mode === 'seat' ? u.rider : null; let open = true; const once = (f) => (...a) => { if (open) { open = false; f(...a); } };
    u.held = { t: 0 }; return { driver, taken: once((m) => take(u, m || driver)), cancelled: once(() => { u.held = null; }) }; }
  // a patrol that another player's browser drives cannot be taken
  function foreign() { const h = game.hero; return h?.alive && h.mode === 'move' && !game.cars.some((c) => !c.locked && h.canEnter(c)) && game.police?.foreign?.()?.some((u) => u.car && !u.car.wrecked && h.canEnter(u.car)); }
  function onUse() { const u = nearest(); if (!u) { if (!foreign()) return false; game.say('Bu patrul boshqa oʻyinchining ortidan yuribdi', 4); return true; } const k = carjack(u.car); if (!k) return false; if (!game.hero.enter(u.car, { driver: k.driver, onTaken: k.taken, onCancel: k.cancelled })) { k.cancelled(); return false; } return true; }
  const useHint = () => { const u = nearest(); return u ? (u.rider ? 'Politsiyachini tushirish' : 'Politsiya mashinasiga oʻtirish') : null; };
  // a car whose door is being opened: it stands still, its driver sits
  function hold(u, dt) { u.held.t += dt; if (u.man) { u.man.write = null; u.man.dress(); u.man.updateDetail(game.camera); if (u.man.mode === 'move' && u.man.alive) u.man.follow(dt, game.player.position, 'run', 1.3); else u.man.step(dt, {}); } if (u.rider) { u.rider.dress(); u.rider.updateDetail(game.camera); u.rider.step(dt, {}); } const h = game.hero; if (u.held.t > 1 && !(h?.alive && h.car === u.car)) u.held = null; }

  function stray(q, dt) {
    const m = q.m, pl = game.player, h = game.hero, { stars, bust } = state(), d = gap(m.position, pl.position), seen = onScreen(m.position.x, m.position.z); q.t += dt; m.write = null; m.dress(); m.updateDetail(game.camera);
    if (!m.alive) { m.step(dt, {}); if (!q.told) { q.told = true; if (m.byPlayer) crime(1, 3, 'Politsiyachi halok boʻldi'); } if ((q.gone += dt) > 20 && !seen) return false; return true; }
    if (m.mode === 'getup') for (const k of ['legL', 'legR']) m.injury[k] = Math.min(m.injury[k], 0.12); if (m.mode !== 'move') { m.step(dt, {}); return true; }
    if ((d > 60 && !seen) || d > 160 || (!stars && !bust && q.t > 8 && !seen)) return false; if (!stars || bust || !h?.alive || d > 90) { m.step(dt, {}); return true; }
    const inCar = !!h.car && h.mode !== 'toCar', s = pl.heading, w = (pl.size?.width || 1.7) / 2 + 0.75, goal = inCar ? { x: pl.position.x + Math.cos(s) * w, z: pl.position.z - Math.sin(s) * w } : pl.position, r = m.follow(dt, goal, 'sprint', inCar ? 0.35 : 1.2, d < 3 ? Math.atan2(pl.position.x - m.position.x, pl.position.z - m.position.z) : null);
    if (r < (inCar ? 1.1 : 1.85) && q.t > 7 && Math.abs(pl.speed || 0) < 1.6 && !units.some((u) => u.held)) { if ((q.grab += dt) > (inCar ? 1.1 : 0.6)) arrest(); } else q.grab = Math.min(0, q.grab + dt); return true; }

  function step(dt, night) {
    for (let i = strays.length - 1; i >= 0; i--) if (!stray(strays[i], dt)) { const [q] = strays.splice(i, 1); q.m.object.visible = false; men.push(q.m); }
    const c = mine(), clock = state().clock; if (c) game.keys.horn = 0; button.hidden = !(c && game.touch); if (c) { button.classList.toggle('on', !!c.wail); if (hintT > 0 && (hintT -= dt) <= 0 && !game.touch) game.say('H: sirena va chiroqlar', 5); }
    for (let i = cars.length - 1; i >= 0; i--) { const k = cars[i]; k.siren = !!k.wail && k === c; k.beacon(clock, !!k.wail, night);
      // left behind somewhere: its memory is given back
      if (k !== game.car && game.hero?.car !== k && (gap(k.position, game.player.position) > 260 || !game.cars.includes(k)) && !onScreen(k.position.x, k.position.z)) { cars.splice(i, 1); k.siren = false; game.shed(k); } } }

  return { cars, strays, confiscate, get men() { return strays.map((q) => q.m).filter((m) => m.object.visible); }, carjack, onUse, useHint, hold, step,
    dispose() { window.removeEventListener('keydown', key); button.remove(); for (const q of strays) q.m.dispose(); strays.length = 0; cars.length = 0; } }; // the cars themselves belong to the game by now
}
