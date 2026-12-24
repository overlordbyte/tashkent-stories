// What both shooting modes share: who may hurt whom, reporting a fall, watching the others, hiding enemies' names, things on the ground.
export const GEAR = { vest: 'Zirh', helmet: 'Dubulgʻa', kit: 'Ajratgich', ammo: 'Oʻqlar', med: 'Birinchi yordam', choy: 'Koʻk choy' };
const PROP = { vest: 'zirh', helmet: 'dubulgha', ammo: 'oq', med: 'dori', choy: 'choynak', kit: 'kit' }, r2 = (v) => Math.round(v * 100) / 100;

export function createFight({ THREE: T, game, match, ref, hud, props, drop }) {
  const hero = game.hero, combat = game.combat, city = game.city, scene = game.scene, dark = []; let from = {}, last = null, fell = null, sent = 0, watch = null, look = 0, gone = false;
  const ghosts = () => game.plugins.find((p) => p.ghosts)?.ghosts?.list || new Map(), who = (c) => (c === hero ? ref.mine : ref.index(c?.playerId)), team = (i) => ref.s?.p[i]?.team ?? null, person = (i) => (i === ref.mine ? hero : ghosts().get(ref.ids[i])?.person || null), friend = (i) => i !== ref.mine && team(i) !== null && team(i) === team(ref.mine);
  combat.allow = (by, target) => { const a = who(by), b = who(target); if (b < 0) return a < 0; return a === b || team(a) !== team(b); };

  // ---------- my own car stays out of a match on foot
  const own = game.car, at = game.cars.indexOf(own); own.away = true; if (at >= 0) game.cars.splice(at, 1); own.object.visible = false;
  const park = () => { own.object.visible = false; own.reset?.(own.position.x, own.position.z, own.heading); };

  // ---------- falling: my browser says who did it; said again until the host has heard it
  const spot = (p) => [r2(p.x), r2(p.y), r2(p.z)];
  function report() { sent = performance.now(); ref.say({ k: 'dead', ...fell }); }
  const me = {
    /** into the hands, ready to shoot */
    draw(id) { const c = combat.controls; if (!c) combat.player.equip(id); else if (!c.armed || c.fighter.id !== id) c.pick(id); },
    who, own, team, person, friend, ghosts, spot, get watching() { return watch; }, get fell() { return !!fell; },
    hurt(e) { const i = ref.index(e.by); if (i < 0) return; from[i] = Math.min(200, (from[i] || 0) + (e.damage || 0)); last = { by: i, w: e.weapon, r: e.region, t: performance.now() }; },
    harm(amount, w) { if (!hero.alive) return; if (!last || performance.now() - last.t > 9000) last = { by: -1, w, r: 'torso', t: 0 }; hero.hurt(amount, 'torso', new T.Vector3(0, -1, 0), false); }, // the zone, the charge
    down() { fell = {}; }, // told in the next step: what hit me is reported right after
    alive() { fell = null; from = {}; last = null; watch = null; hud.watching(null); look = 0; },
    ledger() { const f = from; from = {}; return Object.keys(f).length ? Object.fromEntries(Object.entries(f).map(([k, v]) => [k, Math.round(v)])) : null; },
    step(dt, eye) {
      if (own.object.visible) own.object.visible = false;
      if (fell && !fell.at) { const l = last && (last.t === 0 || performance.now() - last.t < 12000) ? last : { by: -1, w: 'yiqilish', r: 'torso' }; fell = { by: l.by, w: l.w, r: l.r, at: spot(hero.position), from: me.ledger() || {}, drop: drop() }; report(); look = 0; }
      else if (fell && ref.self?.alive && performance.now() - sent > 2500) report();
      if (fell) look += dt;
      for (const g of ghosts().values()) { const i = ref.index(g.id); if (g.sign) { const show = friend(i); g.sign.layers.set(show ? 0 : 31); } }
      things(dt, eye); },

    // ---------- watching: behind a mate, or behind anybody when no mate is left
    next(by = 1) { const L = choices(); if (!L.length) { watch = null; return; } watch = L[(L.indexOf(watch) + by + L.length) % L.length]; hud.watching(ref.names[watch], friend(watch)); },
    camera(dt) {
      const p = ref.self; if (hero.alive && p?.alive !== false) { if (watch !== null) { watch = null; hud.watching(null); } return false; } if (look < 2.6) return false; if (watch === null || !choices().includes(watch)) me.next(); if (watch === null) return false;
      const c = person(watch); if (!c) return false; const k = game.look, cp = Math.cos(k.pitch), b = c.car && (c.mode === 'seat' || c.mode === 'ride') ? c.car.position : c.position, y = b.y + 1.5, dx = -Math.sin(k.yaw) * cp, dz = -Math.cos(k.yaw) * cp, dy = Math.sin(k.pitch), D = c.car ? 7 : 3.6; let r = D; for (let s = 0.6; s <= D; s += 0.3) if (city.collide(b.x + dx * s, b.z + dz * s, 0.2, Math.min(2.4, Math.max(0, y + dy * s)))) { r = Math.max(0.5, s - 0.3); break; }
      const cam = game.camera; cam.position.set(b.x + dx * r, Math.max(0.3, y + dy * r), b.z + dz * r); cam.lookAt(b.x, y, b.z); return true; },

    // ---------- things on the ground, in the order they were numbered
    things: new Map(), lay(n, item, x, y, z, key = 'd') { me.things.set(key + n, { n, key, item, x, y, z, o: null }); }, lift(n, key = 'd') { const q = me.things.get(key + n); if (!q) return null; if (q.o) scene.remove(q.o); me.things.delete(key + n); return q; }, clear(key) { for (const q of [...me.things.values()]) if (!key || q.key === key) me.lift(q.n, q.key); },
    nearest(p, reach = 1.9) { let b = null, d = reach; for (const q of me.things.values()) { const e = Math.hypot(q.x - p.x, q.z - p.z); if (e < d && Math.abs(q.y - p.y) < 1.6) { d = e; b = q; } } return b; },
    name: (id) => combat.WEAPONS[id]?.name || GEAR[id] || id,
    dispose() { gone = true; me.clear(); for (const m of dark) m.dispose(); combat.allow = null; combat.freeze = false; combat.loadout(null); hero.armor = 0; hero.helmet = false; own.away = false; own.object.visible = true; if (!game.cars.includes(own)) game.cars.push(own); for (const g of ghosts().values()) g.sign?.layers.set(0); },
  };
  const choices = () => { const all = Object.entries(ref.s?.p || {}).filter(([i, p]) => +i !== ref.mine && p.here && p.alive && person(+i)).map(([i]) => +i), mates = all.filter(friend); return mates.length ? mates : all; };
  const halo = new T.RingGeometry(0.34, 0.42, 28).rotateX(-Math.PI / 2), shine = [['#ffc65c', 'gun'], ['#7fd6a2', 'aid'], ['#8fc4ff', 'gear']].map(([c, k]) => { const m = new T.MeshBasicMaterial({ color: c, transparent: true, opacity: 0.75, depthWrite: false, toneMapped: false }); m.name = k; dark.push(m); return m; }); dark.push(halo); let wait = 0, clock = 0;
  function things(dt, eye) { // models only for what is close
    clock += dt; if ((wait -= dt) > 0) return; wait = 0.25; const L = [...me.things.values()].map((q) => [Math.hypot(q.x - eye.x, q.z - eye.z), q]).sort((a, b) => a[0] - b[0]);
    L.forEach(([d, q], i) => { const want = d < 48 && i < 34; if (want && !q.o) { const g = (q.o = new T.Group()), id = q.item.id, gun = !!combat.WEAPONS[id], o = gun ? combat.pickup(id) : props.get(PROP[id] || 'sumka'); if (gun) { o.rotation.set(0, q.n * 1.7, Math.PI / 2); o.position.y = 0.05; } else o.rotation.y = q.n * 1.7; const h = new T.Mesh(halo, shine[gun ? 0 : id === 'med' || id === 'choy' ? 1 : 2]); h.position.y = 0.03; h.renderOrder = 9; g.add(o, h); g.position.set(q.x, q.y, q.z); if (!gone) scene.add(g); } else if (!want && q.o && d > 54) { scene.remove(q.o); q.o = null; } }); }
  me.park = park; return me;
}

/** Short sounds of the modes, made in the browser. */
export function createTones(game) {
  const ctx = () => game.audio || game.combat?.sound?.context || null, tone = (f, len, g = 0.12, type = 'sine', at = 0, to = f) => { const a = ctx(); if (!a || game.quiet || a.state !== 'running') return; const o = a.createOscillator(), k = a.createGain(), t = a.currentTime + at; o.type = type; o.frequency.setValueAtTime(f, t); o.frequency.exponentialRampToValueAtTime(to, t + len); k.gain.setValueAtTime(0.0001, t); k.gain.exponentialRampToValueAtTime(g, t + 0.008); k.gain.exponentialRampToValueAtTime(0.0001, t + len); o.connect(k).connect(a.destination); o.start(t); o.stop(t + len + 0.02); };
  return { beep: (d) => tone(1880, 0.09, 0.22 / (1 + d / 9), 'square'), tick: () => tone(1100, 0.05, 0.06), buy: () => { tone(660, 0.07, 0.08); tone(990, 0.1, 0.08, 'sine', 0.06); }, no: () => tone(190, 0.16, 0.1, 'triangle'), take: () => tone(520, 0.09, 0.09, 'triangle', 0, 780), go: () => { tone(440, 0.16, 0.12, 'triangle'); tone(660, 0.3, 0.14, 'triangle', 0.16); }, win: () => [523, 659, 784, 1046].forEach((f, i) => tone(f, 0.3, 0.12, 'triangle', i * 0.12)), lose: () => [392, 330, 262].forEach((f, i) => tone(f, 0.36, 0.12, 'triangle', i * 0.16)), warn: () => { tone(740, 0.2, 0.13, 'sawtooth'); tone(740, 0.2, 0.13, 'sawtooth', 0.3); } };
}
