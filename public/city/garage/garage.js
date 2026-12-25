// Garages of the city: a small building in the street, and behind its door the player's own cars, the showroom and the tuning.
// A plugin of game.js, after missions/ (which keeps the money and the saved garage) and before multiplayer/. See README.md.
import { PARTS, PAINT, PLATE, PRICE, MAX_CARS, cleanGarage, freshGarage, newCar, decode, encode, plateOk, priceOf, resale, REGIONS, plateFor, plainCode } from './save.js';
import { createLook, FINISH, RIMS, RIM_COLORS, TINT, RIDE, SPOILER } from './look.js';
import { fit, figures } from './power.js';
import { createHall, createFront, HALL, LAYER } from './room.js';

// middle of the door, and the way the door looks (towards the street)
export const SITES = [['Markaz', -2365.7, -650.6, -1.664], ['Chorsu', -3415.4, -1518.5, 0.294], ['Yunusobod', 846.2, -6040, 0.576], ['Chilonzor', -6261.6, 3975.9, 1.03], ['Janubiy vokzal', -4419.2, 5579, -2.28], ['Mirzo Ulugʻbek', 4496.7, -2969.9, -2.394], ['Sergeli', -4840.3, 9434.9, -2.793]];
const COLORS = [['Oq', '#e6e6e4'], ['Sutrang', '#e9dfc7'], ['Kumush', '#9ea3a9'], ['Kulrang', '#54585f'], ['Qora', '#0d0e10'], ['Qizil', '#b3131b'], ['Olcha', '#5a0f1c'], ['Toʻq sariq', '#e0590f'], ['Sariq', '#f0b70e'], ['Limon', '#c6d916'], ['Yashil', '#1f7a35'], ['Zumrad', '#0b4d3c'], ['Feruza', '#12a5a8'], ['Havorang', '#4da3dc'], ['Koʻk', '#1546a8'], ['Tungi koʻk', '#0f1c40'], ['Binafsha', '#5a2590'], ['Pushti', '#d9528f'], ['Jigarrang', '#4a2c19'], ['Tilla', '#a8842f']];
const ENGINE = ['Zavod holati', 'Chip-tyuning', 'Sport mator', 'Turbo', 'Poyga matori'], TYRES = ['Zavod shinasi', 'Sport shina', 'Sport shina va tormoz', 'Poyga toʻplami'], ARMOR = ['Zavod kuzovi', 'Mustahkam', 'Kuchaytirilgan', 'Zirhli'];
const som = (n) => String(Math.round(n)).replace(/\B(?=(\d{3})+$)/g, ' ') + ' soʻm', clamp = (v, a, b) => Math.min(b, Math.max(a, v)), wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a));
const showPlate = (p) => (/^\d\d[A-Z]/.test(p) ? `${p.slice(0, 2)} ${p[2]} ${p.slice(3, 6)} ${p.slice(6)}` : `${p.slice(0, 2)} ${p.slice(2, 5)} ${p.slice(5)}`);

export async function create({ THREE, GLTFLoader, game, base }) {
  const { scene, city, root, renderer } = game, here = new URL(base, document.baseURI).href, carBase = new URL('../car/', here).href, { createCar, CARS } = await import(/* webpackIgnore: true */ /* turbopackIgnore: true */ carBase + 'car.js');
  const look = createLook({ THREE, CARS }), lite = game.touch || (() => { try { return localStorage.getItem('toshkent-sifat') === 'low'; } catch { return false; } })(), css = document.createElement('link'); css.rel = 'stylesheet'; css.href = new URL('garage.css', here).href; document.head.append(css);
  const nameOf = (m) => CARS[m]?.name || m, sellable = () => Object.keys(PRICE).filter((m) => CARS[m]).sort((a, b) => PRICE[a] - PRICE[b]);

  // ---------- what the player owns; missions/ keeps it next to the money, so both are always saved together
  let open = null, moving = false, g = freshGarage(), seen = null, bringing = null, gone = false; const M = () => game.missions, money = () => M()?.progress?.().money ?? 0, rec = (id) => g.cars.find((c) => c.id === id), out = new Map(); // out: id -> the car standing in the city
  function sync() { // after the start and after signing in: the saved garage is the one that counts
    const m = M(); if (!m?.setGarage || m.garage === seen) return; const saved = cleanGarage(m.garage); if (saved) g = saved; else { g = freshGarage(); m.setGarage(g, 0); } seen = m.garage; unsettled = true;
    for (const [id, c] of out) { const r = rec(id); if (!r || r.model !== c.model) { c.owned = null; c.lost = true; out.delete(id); } else own(c, r); }
  }
  /** One purchase: the garage changes and the money goes in the same save. */
  function commit(cost, change) { if (cost > money()) return false; change(); g.n++; M().setGarage(g, cost); seen = M().garage; return true; }
  const nextId = () => 'c' + (Math.max(0, ...g.cars.map((c) => +c.id.slice(1))) + 1);

  function own(car, r) { car.model ??= r.model; car.owned = r.id; car.look = r.code; out.set(r.id, car); fit(car, r, decode(r.code).ride); look.wear(car, r.model, r.code); }
  async function build(r) { const c = createCar({ THREE, GLTFLoader, scene, city, camera: game.camera, carBase, model: r.model, light: lite }); if (c.bike) c.rider = false; c.object.visible = false; await c.ready; return c; }
  const busy = () => M()?.canTravel?.() === false || !!game.modes?.match;
  /** Puts an owned car at a place in the street and makes it the player's car. */
  async function bring(r, at, seat) {
    let c = out.get(r.id); if (!c) c = await build(r); if (gone) return c.dispose(); const h = game.hero, old = game.car; own(c, r); c.reset(at.x, at.z, at.heading, at.y); c.object.visible = true; if (!game.cars.includes(c)) game.cars.push(c);
    if (old !== c && h?.car === old) { const health = h.health; h.revive(old.position.x, old.position.z, old.heading); h.health = health; }
    if (c !== old) { game.take(c); if (old) { if (old.owned) out.delete(old.owned); game.shed?.(old); } } g.now = r.id;
    if (h && seat) { const s = Math.sin(at.heading), k = Math.cos(at.heading); const health = h.health; h.revive(at.x + k * 1.6, at.z - s * 1.6, at.heading); h.health = health; if (!c.bike) { h.car = c; h.mode = 'seat'; } }
    return c;
  }
  const starter = game.car; let unsettled = true; // the plain car the city starts with
  function settle() { // after the start and after signing in: the car in the city becomes the one used last time
    const r = rec(g.now), c = game.car; if (!unsettled || !r || !c || open || moving || bringing || busy()) return; if (c.taken && c !== starter && !c.lost && !c.owned) { unsettled = false; return; } // somebody else's car: leave it alone
    if (c.owned === r.id || (c === starter && !c.owned && !c.lost && (c.model || c.object.name) === r.model)) { own(c, r); unsettled = false; return; }
    const h = game.hero; if ((h && !['move', 'seat'].includes(h.mode)) || Math.abs(c.speed) > 1) return; const at = { x: c.position.x, z: c.position.z, y: c.position.y + 1, heading: c.heading };
    bringing = bring(r, at, h?.car === c).then(() => { unsettled = false; }).catch((e) => { unsettled = false; console.warn('garage car', e); }).finally(() => { bringing = null; });
  }

  // ---------- numbers of everybody else's cars: always the same for one car, and the same for all players where they see the same car
  const NEAR = 60, FAR = 80; // plates are drawn from this near, and taken away beyond this
  const others = () => (game.multi ??= game.plugins?.find((p) => p.ghosts))?.cops?.guests || [];
  function numberOf(c, m) {
    if (plateOk(c.plate || '')) return c.plate; // another module knows it: car.plate = '01A123BC'
    if (c.police) { const u = game.police?.units?.find((q) => q.car === c) || others().find((q) => q.car === c); if (!u) return ''; return (u.plate ??= '01' + plateFor('ppx' + (u.gid || Math.random())).slice(2)); } // the cars of the police are used again and again: the number belongs to the unit
    const color = typeof c.color === 'string' ? c.color.slice(0, 7) : plain(c), id = c.playerId, at = c.parkedAt;
    return (c.plate = plateFor(typeof id === 'number' ? `${id}|${m}` : at ? `${m}|${Math.round(at.x)}|${Math.round(at.z)}` : id || game.modes?.match || c.locked ? `${m}|${color}` : Math.random()));
  }
  const tagged = new Set();
  function plates() {
    const p = game.player.position, was = [...tagged]; tagged.clear(); if (game.car && !game.cars.includes(game.car)) number(game.car, p); for (const c of game.cars) number(c, p); for (const u of game.police?.units || []) if (!game.cars.includes(u.car)) number(u.car, p);
    for (const c of was) if (!tagged.has(c) && c.tagged?.text) look.tag(c, '', ''); // it left the city: its picture is given back
  }
  function number(c, p) {
    const m = c.model || c.object?.name; if (c.traffic || c.owned || c.worn?.code || !c.object) return; const kind = c.police ? 'cobalt' : m; if (!CARS[kind] || (c.remote && c.color?.length > 8)) return; // a look code brings its own number
    const d = c.position.distanceTo(p), on = !!c.tagged?.text; // a car taken from the street keeps the plate that traffic/ draws
    if (game.traffic?.traffic?.fleet?.tags?.has(c)) { if (on) look.tag(c, kind, ''); } else if (d > FAR ? on : on || d < NEAR) look.tag(c, kind, d > FAR ? '' : numberOf(c, kind)); if (c.tagged?.text) tagged.add(c);
    if (c === game.car && !c.police && c.plate && !c.remote && !c.look) c.look = plainCode(plain(c), c.plate); // the others read the number of my car from here
  }

  // ---------- the buildings
  const front = createFront({ THREE }), houses = SITES.map(([name, x, z, a]) => { const s = Math.sin(a), k = Math.cos(a), h = { name, x, z, a, spot: { x: x + s * 4.2, z: z + k * 4.2, heading: a }, group: null }; city.addModel({ x, z, rot: (a * 180) / Math.PI, clear: 9, solid: front.solid, state: 1 }); return h; });
  for (const h of houses) game.markers.push(h.mark = { x: h.spot.x, z: h.spot.z, color: '#2fb2bd', label: 'Garaj', far: true });
  const ring = new THREE.Mesh(new THREE.CylinderGeometry(2.1, 2.1, 0.5, 36, 1, true), new THREE.MeshBasicMaterial({ color: '#ffc65c', transparent: true, opacity: 0.35, side: THREE.DoubleSide, depthWrite: false, fog: false })); ring.visible = false; scene.add(ring);
  const ask = document.createElement('div'); ask.className = 'gr-ask'; ask.innerHTML = `<button type="button" hidden>${game.touch ? '' : '<b>E</b>'}<span>Garajga kirish</span></button>`; const askB = ask.firstChild; (game.hud || root).append(ask); let door = null, clock = 0;
  askB.addEventListener('click', () => enter(door));
  function near(dt) {
    const p = game.player.position; let best = null, d0 = 1e9;
    for (const h of houses) { const d = Math.hypot(h.x - p.x, h.z - p.z); if (d < d0) { d0 = d; best = h; } if (d < 700 && !h.group && city.loaded(h.x, h.z)) { h.group = front.make(); h.group.position.set(h.x, city.heightAt(h.x, h.z, 1) || 0, h.z); h.group.rotation.y = h.a; scene.add(h.group); } else if (d > 950 && h.group) { scene.remove(h.group); h.group = null; } }
    ring.visible = d0 < 160; if (ring.visible) { ring.position.set(best.spot.x, (city.heightAt(best.spot.x, best.spot.z, 1) || 0) + 0.25, best.spot.z); ring.material.opacity = 0.3 + 0.12 * Math.sin(clock * 3); }
    const hero = game.hero, seat = hero?.mode === 'seat', d = Math.hypot(best.spot.x - p.x, best.spot.z - p.z), can = !root.classList.contains('tg-drop') && d < (seat ? 4.5 : 3.6) && (seat ? Math.abs(game.car.speed) < 1.5 : hero?.mode === 'move') && hero?.alive !== false; door = can ? best : null; void dt;
    if (askB.hidden !== !door) askB.hidden = !door;
  }

  // ---------- the hall
  let hall = null, shown = null, wish = 0; const flat = { heightAt: () => 0, collide: () => null, surfaceAt: () => 'asphalt' }, view = { yaw: 0.7, pitch: 0.16, dist: 6, far: 6, y: 0.7, to: null, idle: 0 }, was = {}, aim = new THREE.Vector3();
  const curtain = document.createElement('div'); curtain.className = 'gr-dark'; root.append(curtain); const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const shade = (() => { const c = document.createElement('canvas'); c.width = c.height = 64; const q = c.getContext('2d'), k = q.createRadialGradient(32, 32, 2, 32, 32, 32); k.addColorStop(0, 'rgba(0,0,0,.85)'); k.addColorStop(0.5, 'rgba(0,0,0,.45)'); k.addColorStop(1, 'rgba(0,0,0,0)'); q.fillStyle = k; q.fillRect(0, 0, 64, 64); const o = new THREE.Mesh(new THREE.PlaneGeometry(0.75, 2.5).rotateX(-Math.PI / 2), new THREE.MeshBasicMaterial({ map: new THREE.CanvasTexture(c), transparent: true, depthWrite: false, fog: false })); o.position.y = 0.008; o.renderOrder = 2; o.visible = false; return o; })(); // under motorcycles; cars bring their own
  /** The car on show: { model, code, ride }. Loads another one only when the model changes. */
  async function show(model, code) {
    const mine = ++wish; if (shown?.model === model) { shown.code = code; return; }
    const c = createCar({ THREE, GLTFLoader, scene: hall.group, city: flat, world: flat, carBase, model, sound: false, light: lite }); c.object.visible = false; if (c.bike) c.rider = false; try { await c.ready; } catch (e) { c.dispose(); if (mine === wish) note('Mashina yuklanmadi. Internetni tekshiring.'); return; }
    if (mine !== wish || !open) return c.dispose(); shown?.car.dispose(); shown = { car: c, model, code, ride: -1 }; c.object.visible = true; const L = CARS[model].spec.size.length; hall.resize(clamp(L / 5.8, 1, 2.2)); view.dist = view.far = clamp(L * 1.02 + 1.7, 3.4, 15); shade.visible = !!c.bike; view.y = clamp(CARS[model].spec.size.height * 0.45, 0.45, 1.3); pose();
  }
  function pose() { if (!shown) return; const l = decode(shown.code), c = shown.car; if (shown.ride !== l.ride) { shown.ride = l.ride; fit(c, {}, l.ride); c.reset(0, 0, 0); } look.wear(c, shown.model, shown.code); }
  function camera(dt) {
    if (!open) return false; const cam = game.camera; view.idle += dt; if (view.to) { const k = 1 - Math.exp(-dt * 5); view.yaw += wrap(view.to[0] - view.yaw) * k; view.pitch += (view.to[1] - view.pitch) * k; if (Math.abs(wrap(view.to[0] - view.yaw)) < 0.01) view.to = null; } else if (view.idle > 5 && !matchMedia('(prefers-reduced-motion: reduce)').matches) view.yaw += dt * 0.12;
    const narrow = root.clientWidth < 760, cp = Math.cos(view.pitch), d = view.dist * (narrow ? 1.25 : 1), sx = Math.sin(view.yaw), sz = Math.cos(view.yaw), side = narrow ? 0 : d * 0.24; aim.set(-sz * side, view.y - d * (narrow ? 0.2 : 0.1), sx * side);
    const K = hall.size, X = (HALL.w / 2) * K - 0.7, Z = (HALL.d / 2) * K - 0.7; cam.position.set(clamp(sx * cp * d, -X, X), clamp(view.y + Math.sin(view.pitch) * d, 0.25, HALL.h - 0.6), clamp(sz * cp * d, -Z, Z)); cam.lookAt(aim); if (cam.fov !== 46) { was.fov ??= cam.fov; cam.fov = 46; cam.updateProjectionMatrix(); }
    pose(); cam.layers.set(LAYER); hall.layers(); if (scene.environment !== hall.env) { was.env = scene.environment; scene.environment = hall.env; } if (scene.environmentIntensity !== 0.85) { was.envI = scene.environmentIntensity; scene.environmentIntensity = 0.85; } if (renderer.toneMappingExposure !== 0.92) { was.tone = renderer.toneMappingExposure; renderer.toneMappingExposure = 0.92; } return true;
  }
  function putBack() { const cam = game.camera; cam.layers.set(0); if ('env' in was) scene.environment = was.env; if ('envI' in was) scene.environmentIntensity = was.envI; if ('tone' in was) renderer.toneMappingExposure = was.tone; if (was.fov) { cam.fov = was.fov; cam.updateProjectionMatrix(); } for (const k in was) delete was[k]; hall.group.visible = false; }

  async function enter(h) {
    if (!h || open || moving) return; if (game.police?.stars > 0) return game.say('Avval politsiyadan qutuling', 4); if (game.driving && game.car?.pedal) return game.say('Garaj velosiped olmaydi', 4); if (busy()) return game.say('Topshiriq vaqtida garaj yopiq', 4); if (!M()?.setGarage) return game.say('Garaj hozir ishlamayapti', 4); if (bringing) await bringing;
    moving = true; sync(); game.menu?.close(); for (const k in game.keys) game.keys[k] = 0; curtain.classList.add('on'); await wait(380); if (gone) return;
    try { if (!hall) { hall = createHall({ THREE, renderer, lite }); scene.add(hall.group); hall.group.add(shade); } } catch (e) { console.warn('garage', e); curtain.classList.remove('on'); moving = false; return game.say('Garaj ochilmadi', 4); }
    hall.group.visible = true; open = { h, id: g.now, page: 'home', draft: null, seat: game.hero?.mode === 'seat' }; const c = game.car, near = open.seat; if (near && !c.owned && PRICE[c.model || c.object.name] && !c.police) open.stray = { model: c.model || c.object.name, color: plain(c), plate: c.plate }; else if (near && c.owned && rec(c.owned)) open.id = c.owned;
    if (near) { c.reset(h.spot.x, h.spot.z, h.a, h.group?.position.y + 1); if (c.bike) c.rider = true; }
    root.classList.add('tg-garage-on'); game.free?.(); if (document.pointerLockElement) document.exitPointerLock(); ui.hidden = false; view.yaw = 0.7; view.pitch = 0.16; const r = rec(open.id); draw(); await show(r.model, r.code); await wait(120); curtain.classList.remove('on'); moving = false; ui.querySelector('.gr-list button')?.focus();
  }
  const plain = (c) => { const s = typeof c.color === 'string' && /^#[0-9a-f]{6}/i.test(c.color) ? c.color.slice(0, 7).toLowerCase() : null; if (s) return s; const m = []; c.object.traverse((o) => { if (o.isMesh && o.material.name === 'paint') m.push(o.material); }); return m[0] ? '#' + m[0].color.getHexString() : '#e6e6e4'; };
  async function leave(id = null) { // id: the car to drive out in; null: go out the way one came in
    if (!open || moving) return; moving = true; const { h, seat } = open; if (open.lost) id ??= g.now; curtain.classList.add('on'); await wait(300); const at = { x: h.spot.x, z: h.spot.z, heading: h.a, y: (h.group?.position.y || 0) + 1 };
    try { if (id) { const r = rec(id); if (game.car.owned !== id || !seat) await bring(r, at, true); else own(game.car, r); if (g.now !== id || M().garage?.now !== id) { g.now = id; M().setGarage(g, 0); seen = M().garage; } } else if (game.car.owned && rec(game.car.owned)) own(game.car, rec(game.car.owned)); } catch (e) { console.warn('garage', e); game.say('Mashina yuklanmadi. Internetni tekshiring.', 5); }
    if (gone) return; open = null; wish++; shown?.car.dispose(); shown = null; putBack(); ui.hidden = true; root.classList.remove('tg-garage-on'); if (game.look) { game.look.yaw = h.a + 0.35; game.look.pitch = 0.16; } root.querySelector('.tg-view')?.focus(); await wait(60); curtain.classList.remove('on'); moving = false;
  }

  // ---------- the screen
  const ui = document.createElement('section'); ui.className = 'tg-garage'; ui.hidden = true; ui.setAttribute('role', 'dialog'); ui.setAttribute('aria-label', 'Garaj'); ui.innerHTML = '<div class="gr-panel"><header><h2></h2><p class="gr-money"></p></header><div class="gr-list"></div><p class="gr-note" role="status"></p><footer></footer></div><div class="gr-car"><b></b><span></span><div class="gr-bars"></div></div><p class="gr-help"></p>'; root.append(ui);
  const $ = (s) => ui.querySelector(s), el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text !== undefined) e.textContent = text; return e; }; let noteT = 0; const note = (t) => { $('.gr-note').textContent = t; clearTimeout(noteT); noteT = setTimeout(() => { $('.gr-note').textContent = ''; }, 5000); };
  if (!game.touch) $('.gr-help').innerHTML = '<b>↑ ↓</b> tanlash <b>Enter</b> ochish <b>Esc</b> orqaga <b>Sichqoncha</b> mashinani aylantirish';
  function row(label, right, f, { on = false, off = false, sub = '', dot = null } = {}) { const b = el('button', 'gr-row' + (on ? ' on' : '')); b.type = 'button'; b.disabled = off; if (dot) { const i = el('i'); i.style.background = dot; b.append(i); } const t = el('span', '', label); if (sub) t.append(el('small', '', sub)); b.append(t, el('em', '', right)); b.addEventListener('click', f); $('.gr-list').append(b); return b; }
  const buttons = (list) => { const f = $('footer'); f.replaceChildren(); for (const [label, fn, cls = ''] of list) { const b = el('button', cls, label); b.type = 'button'; b.addEventListener('click', fn); f.append(b); } };
  const to = (page, more = {}) => { Object.assign(open, { page, draft: null, sure: null }, more); sound('tap'); draw(); $('.gr-list').scrollTop = 0; ($('.gr-list .on') || $('.gr-list button:not(:disabled)') || $('footer button'))?.focus(); };
  const SIGHT = { finish: [0.7, 0.18], color: [0.7, 0.18], rim: [1.25, 0.04], rimColor: [1.25, 0.04], tint: [1.1, 0.14], ride: [1.35, 0.03], spoiler: [2.5, 0.24], plate: [2.95, 0.08], engine: [0.35, 0.22], tyres: [1.25, 0.04], armor: [0.8, 0.2] };
  const LOOK = { finish: ['Qoplama', FINISH], rim: ['Gʻildirak diski', RIMS], rimColor: ['Disk rangi', RIM_COLORS.map((c) => c[0])], tint: ['Oyna qoraytirish', TINT], ride: ['Osma', RIDE], spoiler: ['Spoyler', SPOILER] }, POWER = { engine: ['Dvigatel', ENGINE], tyres: ['Shina va tormoz', TYRES], armor: ['Kuzov mustahkamligi', ARMOR] };

  function bars(model, r, next = null) {
    const spec = CARS[model].spec, a = figures(spec, r), b = next ? figures(spec, next) : a, B = $('.gr-bars'); B.replaceChildren(); const line = (label, u, w, text) => { const d = el('div'); d.append(el('span', '', label), el('em', '', text)); const i = el('i'); i.style.setProperty('--a', clamp(u, 0.03, 1)); i.style.setProperty('--b', clamp(w, 0.03, 1)); d.append(i); B.append(d); };
    line('Quvvat', a.hp / 900, b.hp / 900, `${b.hp} o.k.`); line('Eng yuqori tezlik', a.kmh / 400, b.kmh / 400, `${b.kmh} km/soat`); line('Tezlanish', a.perTon / 480, b.perTon / 480, `${Math.round(b.perTon)} o.k./t`); line('Yoʻl tutishi', (a.grip - 0.6) / 0.8, (b.grip - 0.6) / 0.8, b.grip.toFixed(2)); line('Himoya', a.armor * 2, b.armor * 2, `${Math.round(b.armor * 100)} %`);
  }
  const PAGES = {
    home() {
      const r = rec(open.id); title('Garaj'); row('Mashinalarim', `${g.cars.length} ta`, () => to('mine')); row('Avtosalon', `${sellable().length} xil`, () => to('shop'));
      if (open.stray) { const fee = priceOf(open.stray.model, 'street'); row(`${nameOf(open.stray.model)}ni rasmiylashtirish`, som(fee), () => papers(fee), { sub: 'Koʻchadan olingan mashina sizniki boʻladi' }); }
      const l = decode(r.code), part = (k, label, right) => row(label, right, () => to(k)); $('.gr-list').append(el('h3', '', `Tyuning: ${nameOf(r.model)}`));
      part('color', 'Rang', l.color.toUpperCase()); for (const k in LOOK) if (look.fits(r.model, k)) part(k, LOOK[k][0], LOOK[k][1][l[k]]); part('plate', 'Davlat raqami', showPlate(l.plate)); for (const k in POWER) part(k, POWER[k][0], POWER[k][1][r[k]]);
      car(r.model, r.code, r, showPlate(l.plate)); show(r.model, r.code); buttons([['Haydab chiqish', () => leave(r.id), 'main'], ['Chiqish', () => leave()]]);
    },
    mine() {
      title('Mashinalarim'); for (const r of g.cars) row(nameOf(r.model), r.id === g.now ? 'Shu bilan yurasiz' : '', () => to('mine', { id: r.id }), { on: r.id === open.id, sub: showPlate(decode(r.code).plate), dot: decode(r.code).color });
      const r = rec(open.id); car(r.model, r.code, r, showPlate(decode(r.code).plate)); show(r.model, r.code);
      buttons([['Haydab chiqish', () => leave(r.id), 'main'], ['Tyuning', () => to('home')], ...(g.cars.length > 1 ? [[open.sure ? `Rostdan sotilsinmi? ${som(resale(r))}` : `Sotish: ${som(resale(r))}`, () => { if (!open.sure) { open.sure = true; draw(); $('footer .bad').focus(); } else sell(r); }, 'bad']] : []), ['Orqaga', () => to('home')]]);
    },
    shop() {
      title('Avtosalon'); const list = sellable(); open.pick = list.includes(open.pick) ? open.pick : list[0]; let kind = null;
      for (const m of list) { const k = CARS[m].type || ''; if (k !== kind && k) { kind = k; } row(nameOf(m), som(PRICE[m]), () => to('shop', { pick: m }), { on: m === open.pick, sub: [CARS[m].typeName, g.cars.some((c) => c.model === m) ? 'Garajingizda bor' : ''].filter(Boolean).join(' · ') }); }
      const m = open.pick, l = decode(open.code || encode({ color: /^#[0-9a-f]{6}$/i.test(CARS[m].paint) ? CARS[m].paint.toLowerCase() : COLORS[0][1], plate: '' })), code = `${l.color}/000000`; car(m, code, {}, som(PRICE[m])); show(m, code); $('.gr-list').append(el('h3', '', 'Rangi, narxga kiradi')); swatches(l.color, (c) => { open.code = c + '/000000'; draw(true); });
      buttons([[`Sotib olish: ${som(PRICE[m])}`, () => buy(m, l.color), 'main'], ['Orqaga', () => to('home')]]);
    },
    color() {
      const r = rec(open.id), l = decode(r.code), d = (open.draft ??= { ...l }); title('Rang'); swatches(d.color, (c) => { d.color = c; draw(true); }); const box = el('label', 'gr-own', 'Oʻz rangingiz'), i = el('input'); i.type = 'color'; i.value = d.color; i.addEventListener('input', () => { d.color = i.value; preview(r, d); pay(r, l, d); }); box.append(i); $('.gr-list').append(box); preview(r, d); pay(r, l, d);
    },
    plate() {
      const r = rec(open.id), l = decode(r.code), d = (open.draft ??= { ...l }); title('Davlat raqami'); const box = el('label', 'gr-own', 'Yangi raqam'), i = el('input'); i.type = 'text'; i.maxLength = 12; i.autocomplete = 'off'; i.spellcheck = false; i.value = showPlate(open.typed ?? l.plate); box.append(i); $('.gr-list').append(box, el('p', 'gr-text', 'Koʻrinishi: 01 A 123 BC yoki 01 123 ABC. Birinchi ikki raqam viloyat kodi: ' + REGIONS.join(', ') + '.'));
      const read = () => { const s = i.value.toUpperCase().replace(/[^0-9A-Z]/g, ''); open.typed = s; const ok = plateOk(s); i.setAttribute('aria-invalid', !ok); d.plate = ok ? s : l.plate; preview(r, d); pay(r, l, d, ok ? '' : 'Raqam notoʻgʻri yozilgan'); }; i.addEventListener('input', read); read();
    },
  };
  for (const k in LOOK) PAGES[k] = () => { const r = rec(open.id), l = decode(r.code), d = (open.draft ??= { ...l }); title(LOOK[k][0]); LOOK[k][1].forEach((t, i) => row(t, l[k] === i ? 'Oʻrnatilgan' : PARTS[k][i] ? som(PARTS[k][i]) : 'Bepul', () => { d[k] = i; sound('tap'); draw(true); }, { on: d[k] === i, dot: k === 'rimColor' ? RIM_COLORS[i][1] : null })); preview(r, d); pay(r, l, d); };
  for (const k in POWER) PAGES[k] = () => {
    const r = rec(open.id), d = (open.draft ??= { [k]: r[k] }); title(POWER[k][0]); POWER[k][1].forEach((t, i) => row(t, r[k] === i ? 'Oʻrnatilgan' : i > r[k] ? som(PARTS[k][i] - PARTS[k][r[k]]) : 'Bepul', () => { d[k] = i; sound('tap'); draw(true); }, { on: d[k] === i })); const next = { ...r, ...d }; car(r.model, r.code, r, showPlate(decode(r.code).plate), next); show(r.model, r.code);
    const cost = Math.max(0, PARTS[k][d[k]] - PARTS[k][r[k]]); buttons([...(d[k] !== r[k] ? [[cost ? `Oʻrnatish: ${som(cost)}` : 'Qaytarish', () => { if (commit(cost, () => { r[k] = d[k]; })) { sound('wrench'); done(r, 'Oʻrnatildi'); } else poor(cost); }, 'main']] : []), ['Orqaga', () => to('home')]]);
  };
  const title = (t) => { $('h2').textContent = t; }, car = (model, code, r, sub, next) => { $('.gr-car b').textContent = nameOf(model); $('.gr-car span').textContent = sub; bars(model, r, next); };
  const preview = (r, d) => { const code = encode(d); car(r.model, code, r, showPlate(d.plate)); show(r.model, code); };
  const lookCost = (l, d) => (d.color !== l.color ? PAINT : 0) + (d.plate !== l.plate ? PLATE : 0) + Object.keys(LOOK).reduce((s, k) => s + (d[k] !== l[k] ? PARTS[k][d[k]] : 0), 0);
  function pay(r, l, d, wrong = '') { const same = encode(l) === encode(d), cost = lookCost(l, d); buttons([...(same || wrong ? [] : [[cost ? `Sotib olish: ${som(cost)}` : 'Qaytarish', () => { if (commit(cost, () => { r.code = encode(d); })) { sound(d.color !== l.color || d.finish !== l.finish ? 'spray' : 'wrench'); open.typed = undefined; done(r, 'Tayyor'); } else poor(cost); }, 'main']]), ['Orqaga', () => { open.typed = undefined; to('home'); }]]); if (wrong) $('footer').prepend(el('p', 'gr-text', wrong)); }
  function done(r, text) { const c = out.get(r.id); if (c) own(c, r); open.draft = null; draw(true); note(text); }
  const poor = (cost) => { sound('no'); note(`Pul yetmaydi: yana ${som(cost - money())} kerak. Topshiriq bajarib ishlab oling.`); };
  function swatches(now, f) { const w = el('div', 'gr-colors'); for (const [n, c] of COLORS) { const b = el('button', c === now ? 'on' : ''); b.type = 'button'; b.style.setProperty('--c', c); b.title = n; b.setAttribute('aria-label', n); b.addEventListener('click', () => f(c)); w.append(b); } $('.gr-list').append(w); }
  function buy(model, color) { if (g.cars.length >= MAX_CARS) return note('Garaj toʻla. Avval bitta mashinani soting.'); const r = newCar(nextId(), model, 'shop', { color }); if (!commit(PRICE[model], () => g.cars.push(r))) return poor(PRICE[model]); sound('cash'); to('mine', { id: r.id }); note(`${nameOf(model)} endi sizniki`); }
  function papers(fee) { const s = open.stray, r = newCar(nextId(), s.model, 'street', { color: s.color, ...(plateOk(s.plate || '') && { plate: s.plate }) }); if (g.cars.length >= MAX_CARS) return note('Garaj toʻla. Avval bitta mashinani soting.'); if (!commit(fee, () => g.cars.push(r))) return poor(fee); sound('cash'); own(game.car, r); open.stray = null; to('mine', { id: r.id }); note(`${nameOf(s.model)} endi sizniki`); }
  function sell(r) { const sum = resale(r), c = out.get(r.id); if (c && c === game.car) { c.owned = null; c.look = undefined; c.plate = decode(r.code).plate; } else if (c) game.shed?.(c); if (c === game.car) open.lost = true; out.delete(r.id); commit(-sum, () => { g.cars = g.cars.filter((q) => q !== r); if (g.now === r.id) g.now = g.cars[0].id; }); sound('cash'); to('mine', { id: g.now }); note(`Sotildi: ${som(sum)}`); }
  function draw(keep = false) { const list = $('.gr-list'), top = list.scrollTop, i = [...ui.querySelectorAll('button,input')].indexOf(document.activeElement); list.replaceChildren(); $('.gr-money').textContent = som(money()); ui.classList.toggle('gr-looks', open.page in LOOK || open.page === 'color' || open.page === 'plate'); PAGES[open.page](); view.to = SIGHT[open.page] && !keep ? [...SIGHT[open.page]] : view.to; if (keep) { list.scrollTop = top; const all = ui.querySelectorAll('button,input'); all[clamp(i, 0, all.length - 1)]?.focus({ preventScroll: true }); } }
  const back = () => { if (open.page === 'home') leave(); else { open.typed = undefined; to('home'); } };

  // small sounds, made here
  function sound(kind) {
    const A = game.audio; if (!A || game.quiet || A.state !== 'running') return; const t = A.currentTime, G = A.createGain(); G.connect(A.destination); const tone = (f, at, len, v, type = 'triangle') => { const o = A.createOscillator(), q = A.createGain(); o.type = type; o.frequency.value = f; q.gain.setValueAtTime(0, t + at); q.gain.linearRampToValueAtTime(v, t + at + 0.005); q.gain.exponentialRampToValueAtTime(0.0008, t + at + len); o.connect(q).connect(G); o.start(t + at); o.stop(t + at + len); };
    const hiss = (at, len, f, v) => { const n = A.sampleRate * len, b = A.createBuffer(1, n, A.sampleRate), d = b.getChannelData(0); for (let i = 0; i < n; i++) d[i] = Math.random() * 2 - 1; const s = A.createBufferSource(), q = A.createBiquadFilter(), k = A.createGain(); s.buffer = b; q.type = 'bandpass'; q.frequency.value = f; q.Q.value = 0.7; k.gain.setValueAtTime(0, t + at); k.gain.linearRampToValueAtTime(v, t + at + 0.04); k.gain.setValueAtTime(v, t + at + len * 0.7); k.gain.linearRampToValueAtTime(0, t + at + len); s.connect(q).connect(k).connect(G); s.start(t + at); };
    if (kind === 'tap') tone(880, 0, 0.05, 0.05); else if (kind === 'no') { tone(220, 0, 0.16, 0.1); tone(175, 0.12, 0.22, 0.1); } else if (kind === 'cash') { tone(1320, 0, 0.12, 0.09); tone(1980, 0.09, 0.4, 0.09); hiss(0, 0.08, 5000, 0.06); } else if (kind === 'spray') { hiss(0, 0.5, 5200, 0.13); hiss(0.62, 0.7, 4600, 0.13); } else for (let i = 0; i < 9; i++) { hiss(i * 0.045, 0.03, 2600, 0.2); tone(1500 + (i % 2) * 300, i * 0.045, 0.03, 0.05, 'square'); } setTimeout(() => G.disconnect(), 2500);
  }

  // ---------- keys and mouse
  const ac = new AbortController(), listen = (t, e, f, o) => t.addEventListener(e, f, { signal: ac.signal, ...o });
  listen(window, 'keydown', (e) => {
    if (!open && !moving) { if (e.code === 'KeyE' && door && !e.repeat && game.started && !game.menu?.open && !/INPUT|TEXTAREA|SELECT/.test(e.target?.tagName)) { e.preventDefault(); e.stopImmediatePropagation(); enter(door); } return; }
    e.stopImmediatePropagation(); if (moving) return e.preventDefault(); const f = document.activeElement, typing = f?.type === 'text' && ui.contains(f); if (e.code === 'Escape') { e.preventDefault(); if (!e.repeat) back(); return; } if (e.ctrlKey || e.metaKey || e.altKey) return;
    const all = [...ui.querySelectorAll('button,input')].filter((q) => !q.disabled), i = all.indexOf(f), go = (k) => { e.preventDefault(); all[(k + all.length) % all.length]?.focus(); };
    if (e.code === 'Tab') go(i + (e.shiftKey ? -1 : 1)); else if (e.code === 'ArrowDown') go(i + 1); else if (e.code === 'ArrowUp') go(i < 0 ? 0 : i - 1); else if (!typing && f?.parentElement?.className === 'gr-colors' && /ArrowLeft|ArrowRight/.test(e.code)) go(i + (e.code === 'ArrowLeft' ? -1 : 1));
  }, { capture: true });
  listen(window, 'keyup', (e) => { if (open) { e.stopImmediatePropagation(); for (const k in game.keys) game.keys[k] = 0; } }, { capture: true });
  let drag = null; listen(ui, 'pointerdown', (e) => { if (e.target.closest('.gr-panel')) return; drag = [e.pointerId, e.clientX, e.clientY]; ui.setPointerCapture(e.pointerId); });
  listen(ui, 'pointermove', (e) => { if (!drag || drag[0] !== e.pointerId) return; view.yaw -= (e.clientX - drag[1]) * 0.006; view.pitch = clamp(view.pitch + (e.clientY - drag[2]) * 0.004, 0, 0.75); view.to = null; view.idle = 0; drag = [e.pointerId, e.clientX, e.clientY]; }); for (const t of ['pointerup', 'pointercancel']) listen(ui, t, () => { drag = null; }); listen(ui, 'wheel', (e) => { if (e.target.closest('.gr-panel')) return; e.preventDefault(); view.dist = clamp(view.dist * Math.exp(e.deltaY * 0.0008), view.far * 0.6, view.far * 1.2); view.idle = 0; }, { passive: false });

  let beat = 0;
  const me = {
    get locked() { return !!open || moving; }, get open() { return !!open; }, canTravel: () => !open && !moving, camera, dress: look.dress,
    /** For other parts of the game: the owned cars, the one in use, and whether a car belongs to the player. */
    view, get owned() { return g.cars.map((c) => ({ ...c, name: nameOf(c.model), out: out.has(c.id) })); }, get now() { return g.now; }, isMine: (c) => !!c?.owned, sites: houses.map((h) => ({ name: h.name, ...h.spot })), enter: (i = 0) => enter(houses[i]),
    onTake(c) { if (c.owned && rec(c.owned)) g.now = c.owned; },
    step(dt) {
      clock += dt; if ((beat -= dt) > 0) return; beat = 0.25; sync(); if (M()?.setGarage) settle(); if (open || !game.started) return; near(0.25); for (const [id, c] of out) { if (!game.cars.includes(c) && c !== game.car) { out.delete(id); continue; } const r = rec(id); if (r) { c.look = r.code; look.wear(c, r.model, r.code); } } plates();
    },
    dispose() { gone = true; ac.abort(); if (open) { open = null; putBack(); } shown?.car.dispose(); scene.remove(ring); for (const h of houses) if (h.group) scene.remove(h.group); if (hall) { scene.remove(hall.group); hall.dispose(); } front.dispose(); shade.geometry.dispose(); shade.material.map.dispose(); shade.material.dispose(); look.dispose(); ui.remove(); ask.remove(); curtain.remove(); css.remove(); if (game.garage === me) game.garage = null; },
  };
  game.garage = me; return me;
}
