// Places to spend money: clothes shops, barbers, stalls with food, homes and businesses, all in one way: a sign and a ring at the door, E, and a panel at the side while the camera looks at the player.
// Plugin of game.js, the same as windows/crates/game/src/places/. spots.js says where they stand, front.js builds what is seen of them, keep.js has prices and words, attire.js puts the clothes on. Kept in game.missions.extras.
//   game.places: { open, eat(), page: { biznes, xalta }, at(i) }
import { ALL, SIZE, pad, reach, seller as sellerAt } from './spots.js';
import { SLOTS, SHELVES, CHAIR, MENU, dish, PACKED, BAGFUL, SNACK, ABOUT_HOUSE, ABOUT_TRADE, HOUSES, TRADES, CLOSED, income, full, freshExtras, has, wears, owns, till, shut } from './keep.js';
import { createFronts, solidOf } from './front.js';
import { createAttire, slotSuits } from './attire.js';
import { createSound } from './sound.js';
import { pins, minis } from '../feats/marks.js';
import { createActor } from '../missions/actors.js';
import { PEOPLE } from '../character/roster.js';

const som = (n) => String(Math.round(n)).replace(/\B(?=(\d{3})+$)/g, ' ') + ' soʻm', clamp = (v, a, b) => Math.min(b, Math.max(a, v)), gap = (a, b) => Math.hypot(a.x - b.x, a.z - b.z), wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a));
const SEEN = 420, CALL = 55, RING = 90, REACH = 1.35, WAIT = 3.2, CHEW = 2.6, KIND = { clothes: 'Kiyim doʻkoni', barber: 'Sartaroshxona', food: 'Oshxona', home: 'Uy' }, PIN = { clothes: ['#4c8fae', 'shop'], barber: ['#b0567c', 'barber'], food: ['#c8622f', 'food'], home: ['#5aa36a', 'home'], firm: ['#8a6fc0', 'firm'] };
const kindOf = (p) => KIND[p.kind] || ABOUT_TRADE[p.n].what, ASK = { clothes: 'Kiyim tanlash', barber: 'Sartaroshga oʻtirish', food: 'Ovqat olish', firm: 'Biznesni koʻrish' };
export const credits = [{ title: 'Doʻkon, sartaroshxona, oshxona, uy va biznes peshtoqlari', source: '', author: 'Tashkent Stories', license: 'MIT', licenseUrl: '' }];

export async function create({ THREE: T, GLTFLoader, clone, game, base }) {
  const { scene, city, root, camera: cam } = game, here = new URL(base, document.baseURI).href, chars = new URL('../character/', here).href, { createCharacter } = await import(/* webpackIgnore: true */ /* turbopackIgnore: true */ chars + 'character.js');
  const css = document.createElement('link'); css.rel = 'stylesheet'; css.href = new URL('places.css', here).href; document.head.append(css);
  const M = () => game.missions, X = () => M()?.extras || (none ??= freshExtras()), sound = createSound(game), attire = createAttire({ THREE: T, game, here }), fronts = await createFronts({ THREE: T, here, uni: city.uni }); let none = null, gone = false;
  const money = () => M()?.money ?? M()?.progress?.().money ?? 0, says = (t, s = 4) => (M()?.say ? M().say('Sotuvchi', t, s) : game.say(t, s));

  // ---------- what is kept. The time that was played waits here and goes into the newest saved object with every change, or by itself from time to time
  let played = 0, keepT = 0;
  const pass = (x, dt) => { x.clock = (x.clock || 0) + dt; for (const f of x.firms) f.till = Math.min(full(f.n), Math.max(0, f.till) + income(f.n) * dt); return x; };
  const live = () => { const x = X(); return played ? pass({ ...x, firms: x.firms.map((f) => ({ ...f })) }, played) : x; }; // as it is now, for looking at
  /** Takes the money, lets `change` do its work, and writes both at once. Gives how much is missing, or 0 */
  function write(change, cost = 0, what = '', quiet = false) { const m = M(); if (!m?.setExtras) return 1; if (cost > money()) return cost - money(); const x = pass(JSON.parse(JSON.stringify(m.extras || freshExtras())), played); played = 0; keepT = 0; change?.(x); m.setExtras(x, cost, quiet); if (cost && what) game.phone?.book?.(what, -cost); return 0; }
  const flush = () => { if (played > 0.5) write(null, 0, '', true); };
  function collect(n) { const x = live(), sum = till(x, n); if (!sum) return 0; write((y) => { const f = y.firms.find((q) => q.n === n); if (f) f.till = 0; }); return M().earn('biznes', sum); }

  // ---------- the buildings
  for (const p of ALL) city.addModel({ x: p.x, z: p.z, rot: (p.heading * 180) / Math.PI, clear: 5.5, wide: SIZE[p.kind][0], solid: solidOf(p.kind), state: 1 });
  const built = new Map(), marks = ALL.map((p) => ({ x: p.x, z: p.z, label: p.kind === 'firm' ? `${p.name} (${kindOf(p).toLowerCase()})` : p.name, colour: PIN[p.kind][0], icon: PIN[p.kind][1] }));
  const ring = new T.Mesh(new T.CylinderGeometry(0.95, 0.95, 0.35, 36, 1, true), new T.MeshBasicMaterial({ color: '#ffc65c', transparent: true, opacity: 0.35, side: T.DoubleSide, depthWrite: false, fog: false })); ring.visible = false; scene.add(ring);
  const bite = new T.Mesh(new T.ConeGeometry(0.055, 0.055, 3), new T.MeshStandardMaterial({ color: '#d9a05a', roughness: 0.55 })); bite.visible = false; scene.add(bite);
  { const all = new T.Group(); all.position.y = -500; all.add(fronts.make({ ...ALL[0], x: 0, z: 0 }, 0), new T.Mesh(ring.geometry, ring.material), new T.Mesh(bite.geometry, bite.material)); scene.add(all); setTimeout(() => { scene.remove(all); fronts.drop(all.children[0]); }, 20000); } // their shaders are made with the others, before play

  // ---------- who sells
  const sellers = new Map(), GROWN = PEOPLE.filter((q) => q.age >= 24 && q.age < 70 && q.id !== 'person' && !/kiyimi|xalati|Uchuvchi|Ishchi|shorti/.test(q.about)).map((q) => q.id), trades = (p) => p.kind !== 'home', robs = (p) => p.kind === 'food' || p.kind === 'clothes';
  function hire(p) { const at = sellerAt(p), a = createActor({ THREE: T, GLTFLoader, clone, scene, city, createCharacter, base: chars, look: GROWN[(p.i * 7 + 3) % GROWN.length], x: at.x, z: at.z, heading: p.heading }); a.up = 0; a.c.gesture = (hand, V, head) => { if (a.up < 0.01) return; const w = a.up * a.up * (3 - 2 * a.up); for (const [s, k] of [['L', 1], ['R', -1]]) hand(s, V(k * 0.3, 0.14, 0.12).add(head), w, V(k, -0.5, -0.3)); }; sellers.set(p.i, a); }
  function dismiss(i) { sellers.get(i)?.dispose(); sellers.delete(i); }

  // ---------- the state of the place that is open
  let open = null, near = null, close = null, rob = null, eat = null, sayT = 0, clock = 0, beat = 0, slow = 0, dice = 0, view0 = null; const hidden = new Set(), aim = new T.Vector3(), v1 = new T.Vector3(), v2 = new T.Vector3();
  const why = (p) => (M()?.active || M()?.canTravel?.() === false ? 'Missiya vaqtida savdo yoʻq' : game.modes?.match ? 'Oʻyin vaqtida savdo yoʻq' : game.police?.stars > 0 || game.police?.locked ? 'Eshik ichidan qulflandi: ortingizda politsiya' : shut(live(), p) > 0 ? 'Yopiq. Sotuvchi hali oʻziga kelgani yoʻq' : null);
  const standing = () => { const h = game.hero; return !!h?.alive && h.mode === 'move' && game.started && !game.inMetro && !game.below; };

  function enter(p) {
    if (!p || open || !standing()) return; const no = why(p); if (no) { if (!M()?.active) game.say(no, 3.5); return sound('no'); } if (!M()?.setExtras) return;
    const h = game.hero, f = game.combat?.controls; if (f?.armed) f.pick(f.fighter.id); game.phone?.close?.(); game.menu?.close(); for (const k in game.keys) game.keys[k] = 0; const at = pad(p), health = h.health; h.revive(at.x, at.z, p.heading); h.health = health;
    open = { p, page: 'front', draft: null, turn: 0, high: 0.98, far: 2.9, sleep: null, note: 0, shown: Math.round(h.health) }; offer(null); ring.visible = false; root.classList.add('tg-garage-on', 'pl-on'); game.free?.(); if (document.pointerLockElement) document.exitPointerLock(); note(''); ui.hidden = false; sound('tap'); draw(true);
  }
  function leave() {
    if (!open) return; const p = open.p; open = null; ui.hidden = true; dark.classList.remove('on'); root.classList.remove('tg-garage-on', 'pl-on'); attire.wear(X().wear); for (const c of hidden) c.object.visible = true; hidden.clear(); if (view0) { cam.fov = view0; cam.updateProjectionMatrix(); view0 = null; }
    if (game.look) { game.look.yaw = p.heading; game.look.pitch = 0.16; } root.querySelector('.tg-view')?.focus();
  }

  // ---------- the panel, in the clothes of the garage (garage.css)
  const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text !== undefined) e.textContent = text; return e; }, dark = el('div', 'gr-dark'), ui = el('section', 'tg-garage pl-ui'); ui.hidden = true; ui.setAttribute('role', 'dialog'); ui.innerHTML = '<div class="gr-panel"><header><h2></h2><p class="gr-money"></p></header><p class="pl-kind"></p><div class="gr-list"></div><p class="gr-note" role="status"></p><footer></footer></div><p class="gr-help"></p>'; root.append(dark, ui);
  const $ = (s) => ui.querySelector(s), note = (t) => { $('.gr-note').textContent = t; if (open) open.note = t ? 6 : 0; }, slots = () => (open.p.kind === 'barber' ? CHAIR : SHELVES).filter((s) => slotSuits(s, game.hero.look)), LOOKS = { hat: [1.62, 1.15], glasses: [1.62, 1.15], hair: [1.62, 1.15], beard: [1.6, 1.1], shoes: [0.35, 1.7], shirt: [1.25, 1.9], bag: [1.2, 2.3] };
  const poor = (n) => { sound('no'); note(`Pul yetmaydi: yana ${som(n)} kerak. Nasiya daftari toʻlgan.`); }, words = (t) => $('.gr-list').append(el('p', 'gr-text', t));
  function line(label, right, f, { sub = '', dot = null, on = false } = {}) { const b = el(f ? 'button' : 'div', 'gr-row' + (f ? '' : ' still') + (on ? ' on' : '')); if (f) b.type = 'button'; if (dot) { const i = el('i'); i.style.background = `rgb(${dot.join()})`; b.append(i); } const t = el('span', '', label); if (sub) t.append(el('small', '', sub)); b.append(t, el('em', '', right)); if (f) b.addEventListener('click', f); $('.gr-list').append(b); return b; }
  function button(label, f, cls = '') { const b = el('button', cls, label); b.type = 'button'; b.addEventListener('click', f); $('footer').append(b); }
  const go = (page) => { open.page = page; open.draft = null; open.turn = page === 'bag' ? 2.6 : 0; dress(X().wear); note(''); sound('tap'); draw(true); }, home = () => open.p.kind === 'home', back = () => { if (open.sleep !== null) return; if (open.page === 'front') { sound('tap'); leave(); } else go(home() && open.page !== 'closet' ? 'closet' : 'front'); };
  const shelfLine = (s) => { const t = SLOTS[s].things[wears(X(), s)]; line(SLOTS[s].name, t.name, () => go(s), { dot: t.rgb }); };

  const dress = (w) => attire.wear(open?.page === 'hair' ? { ...w, hat: 1 } : w); // the barber takes the hat off, else the colour is not seen
  /** Things of one kind: the first choice only tries on, the second one pays */
  function shelf(s) {
    const L = SLOTS[s].things, barber = CHAIR.includes(s), rows = []; let count = 0;
    const paint = () => { const x = X(), now = wears(x, s), on = open.draft?.[s] ?? now; for (const [b, i] of rows) { b.classList.toggle('on', i === on); b.setAttribute('aria-pressed', i === on); const t = L[i]; b.lastChild.textContent = now === i ? (barber ? 'Shunday' : 'Egningizda') : t.price === 0 ? 'Bepul' : has(x, s, i) ? 'Sizniki' : som(t.price); } pay.hidden = on === now; pay.textContent = on === now ? '' : (barber || !has(x, s, on)) && L[on].price ? `Olish: ${som(L[on].price)}` : 'Kiyish'; };
    const tryOn = (i) => { const x = X(), now = open.draft?.[s] ?? wears(x, s); if (now === i) return; open.draft = { ...x.wear, [s]: i }; dress(open.draft); sound('tick'); paint(); };
    const take = () => {
      const x = X(), i = open.draft?.[s] ?? wears(x, s); if (i === wears(x, s)) return sound('tick'); const cost = has(x, s, i) ? 0 : L[i].price, miss = write((y) => { if (cost && !barber && !y.has.includes(`${s}-${i}`)) y.has.push(`${s}-${i}`); y.wear[s] = i; }, cost, barber ? 'Sartaroshxona' : 'Kiyim doʻkoni'); if (miss) return poor(miss);
      open.draft = null; dress(X().wear); sound(cost ? (barber ? 'cut' : 'cash') : 'tap'); if (cost) note(barber ? 'Oynaga qarang: oʻzingizmisiz, tekshirib oling' : 'Yarashdi! Chek yoʻq, qaytarish ham yoʻq'); $('.gr-money').textContent = som(money()); paint();
    };
    L.forEach((t, i) => { const own = has(X(), s, i); if (own && t.price) count++; if (home() && !own) return; // nobody sells in the wardrobe
      let was = false; const b = line(t.name, '', (e) => { if (e.detail && !was) return tryOn(i); take(); }, { sub: t.about, dot: t.rgb }); b.addEventListener('pointerdown', () => { was = b.classList.contains('on'); }); b.addEventListener('focus', () => { if (!drawing) tryOn(i); }); rows.push([b, i]); });
    if (home() && !count) words('Bu tokcha boʻm-boʻsh. Kiyim doʻkonida toʻldirasiz.'); button('', take, 'main'); const pay = $('footer').lastChild; paint(); button('Orqaga', back);
  }
  const PAGES = {
    clothes() { const l = slots(); if (!l.length) words('Sizga mos narsa yoʻq'); l.forEach(shelfLine); }, barber() { const l = slots(); if (!l.length) words('Sartarosh sizga qarab, qaychini joyiga qoʻydi: «Bunga tegib boʻlmaydi, oʻzi zoʻr».'); l.forEach(shelfLine); }, closet() { slots().forEach(shelfLine); button('Orqaga', back); },
    food(p) {
      words(`Salomatlik: ${Math.round(game.hero.health)} / 100`);
      MENU.forEach((d, i) => line(d.name, som(dish(i, p.n)), () => {
        if (eat) return; if (game.hero.health >= 99.5) { sound('no'); return note('Qornim toʻq, dedi qorningiz'); } const miss = write(null, dish(i, p.n), 'Ovqat'); if (miss) return poor(miss); if (i === 0) game.feats?.count('eaten', 1); sound('cash'); sound('bite'); eat = { t: 0, good: d.good }; draw(); note(d.line); }, { sub: i === p.n ? 'Shu yerning faxri, arzonroq' : d.about }));
      line(`Yoʻlga somsa (${X().snacks} / ${BAGFUL})`, som(PACKED), () => { if (X().snacks >= BAGFUL) { sound('no'); return note('Xaltaga boshqa sigʻmaydi'); } const miss = write((x) => { x.snacks = Math.min(BAGFUL, x.snacks + 1); }, PACKED, 'Yoʻlga somsa'); if (miss) return poor(miss); sound('cash'); draw(); note(`Xaltada ${X().snacks} ta somsa. Har biri +${SNACK} salomatlik`); }, { sub: game.touch ? 'Yoʻlda somsa tugmasi bilan yeyiladi' : 'Yoʻlda B tugmasi bilan yeyiladi' });
    },
    home(p) {
      words(ABOUT_HOUSE[p.n]); if (!owns(X(), p)) return button(`Sotib olish: ${som(HOUSES[p.n])}`, () => settle(p), 'main');
      line('Uxlash', '', () => { open.sleep = 0; note(''); }, { sub: 'Ertalabgacha, kuch toʻladi, oʻyin saqlanadi' }); line('Kiyim javoni', '', () => go('closet')); line('Mashinani shu yerga keltirish', '', () => { const ok = fetchCar(p); sound(ok ? 'tap' : 'no'); note(ok ? 'Mashina koʻchada kutyapti. Kalitni yoʻqotmang' : 'Mashinada kimdir oʻtiribdi, keltirib boʻlmadi'); }, { sub: 'Eshik oldidagi koʻchada kutadi' });
      line('Oʻyin uydan boshlansin', X().begin ? 'Ha' : 'Yoʻq', () => { write((x) => { x.begin = !x.begin; }); sound('tap'); draw(); }, { sub: 'Oxirgi sotib olingan uydan' });
    },
    firm(p) {
      words(ABOUT_TRADE[p.n].about); line('Daromad', `${som(income(p.n) * 60)} / daqiqa`); line('Kassa sigʻimi', som(full(p.n)));
      if (owns(X(), p)) { line('Kassada', som(till(live(), p.n))).classList.add('till'); button('Pulni olish', () => { const sum = collect(p.n); if (!sum) { sound('no'); return note('Kassada hozircha faqat chek qogʻozi bor'); } sound('cash'); draw(); note(`Olindi: ${som(sum)}`); }, 'main'); } else { words('Pul oʻyin vaqti bilan yigʻiladi, taxminan ikki soatda narxini qoplaydi.'); button(`Sotib olish: ${som(TRADES[p.n])}`, () => settle(p), 'main'); }
    },
  };
  function settle(p) { const house = p.kind === 'home', miss = write((x) => { if (house) { if (!x.homes.includes(p.n)) x.homes.push(p.n); } else if (!x.firms.some((f) => f.n === p.n)) x.firms.push({ n: p.n, till: 0 }); }, house ? HOUSES[p.n] : TRADES[p.n], house ? 'Uy' : ABOUT_TRADE[p.n].what); if (miss) return poor(miss); sound('cash'); draw(true); note(house ? 'Kalit sizda! Qoʻshnilar allaqachon hammasini biladi' : 'Endi xoʻjayin sizsiz. Pulni shu yerdan yoki telefondan olasiz'); }
  let drawing = false;
  function draw(fresh = false) {
    if (!open) return; drawing = true; const p = open.p, list = $('.gr-list'), top = list.scrollTop, all = [...ui.querySelectorAll('button')], i = all.indexOf(document.activeElement); $('h2').textContent = open.page === 'front' ? p.name : open.page === 'closet' ? 'Kiyim javoni' : SLOTS[open.page].name; $('.pl-kind').textContent = kindOf(p); $('.gr-money').textContent = som(money()); ui.setAttribute('aria-label', p.name); list.replaceChildren(); $('footer').replaceChildren();
    if (open.page === 'front') { PAGES[p.kind](p); button('Chiqish', back); } else if (open.page === 'closet') PAGES.closet(); else shelf(open.page);
    if (!game.touch) $('.gr-help').innerHTML = SLOTS[open.page] ? '<b>↑ ↓</b> kiyib koʻrish <b>Enter</b> olish <b>Sichqoncha</b> aylantirish <b>Esc</b> orqaga' : '<b>↑ ↓</b> tanlash <b>Enter</b> ochish <b>Esc</b> orqaga';
    const now = [...ui.querySelectorAll('button')].filter((b) => !b.hidden); if (fresh) { list.scrollTop = 0; (ui.querySelector('.gr-row.on') || ui.querySelector('button.gr-row') || $('footer .main:not([hidden])') || now[0])?.focus({ preventScroll: !SLOTS[open.page] }); } else { list.scrollTop = top; now[clamp(i, 0, now.length - 1)]?.focus({ preventScroll: true }); } drawing = false;
  }

  /** The car stands in the street before the home, if nobody sits in it */
  function fetchCar(p) { const c = game.car, h = game.hero; if (!c || h.car === c || c.remote || c.locked || Math.abs(c.speed) > 2) return false; const r = city.nearestRoad(p.x, p.z, 2) || city.nearestRoad(p.x, p.z, 1); if (!r) return false; const q = city.roadAt(r.x, r.z, 0), o = q ? Math.max(0, q.width / 2 - 1.4 - q.dist) : 0; c.reset(r.x - Math.cos(r.heading) * o, r.z + Math.sin(r.heading) * o, r.heading); c.object.visible = true; if (!game.cars.includes(c)) game.cars.push(c); return true; }
  function sleeping(dt) { // the night goes by behind a dark screen
    const was = open.sleep; open.sleep += dt; dark.classList.toggle('on', open.sleep < 1.5); if (was < 0.8 && open.sleep >= 0.8) { const alone = !game.others?.length; if (alone) { game.clock.hour = 7; game.clock.run(0, true); } game.hero.health = 100; fetchCar(open.p); write(null); draw(); note(alone ? 'Xayrli tong! Oʻyin saqlandi, mashina eshik oldida' : 'Mizgʻib oldingiz. Doʻstlar bilan oʻyinda tong hammaga birga otadi'); } if (open.sleep > 1.9) open.sleep = null; }

  /** The player looks at the camera, and the camera at what is chosen */
  function camera(dt) {
    if (!open) return false; const p = open.p, h = game.hero, [high, far] = LOOKS[open.page] || (SLOTS[open.page] ? [0.95, 2.9] : [0.98, 2.9]), k = 1 - Math.exp(-dt * 5), small = root.clientWidth < 760, tall = small ? 1.3 : 1; open.high += (high - open.high) * k; open.far += (far - open.far) * k; h.heading += wrap(p.heading + open.turn - h.heading) * (1 - Math.exp(-dt * 9));
    const at = pad(p), y = h.position.y, s = Math.sin(p.heading), c = Math.cos(p.heading), d = open.far * tall, side = small ? 0 : d * -0.24, x = at.x + c * side, z = at.z - s * side, low = small ? d * 0.24 : 0; cam.position.set(x + s * d, y + open.high + d * 0.1 - low * 0.4, z + c * d); cam.lookAt(aim.set(x, y + open.high - low, z)); if (cam.fov !== 50) { view0 ??= cam.fov; cam.fov = 50; cam.updateProjectionMatrix(); } if (cam.near !== 0.1) { cam.near = 0.1; cam.updateProjectionMatrix(); }
    for (const q of game.crowd?.list || []) if (q.c && gap(q.c.position, at) < 4.2 && q.c.object.visible) { q.c.object.visible = false; hidden.add(q.c); } return true; // nobody walks through the picture
  }

  // ---------- a somsa on the way
  const snack = el('button', 'pl-snack'); snack.type = 'button'; snack.hidden = true; snack.setAttribute('aria-label', 'Somsa yeyish'); snack.innerHTML = '<svg viewBox="0 0 34 34" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M17 6L30 27H4L17 6M13 21l2-3M19 22l2-3"/></svg><b></b>'; if (game.touch) (game.hud || root).append(snack); snack.addEventListener('click', () => munch());
  function munch() {
    const h = game.hero, x = X(); if (open || eat || !h?.alive || !game.started || game.modes?.match || !M()?.setExtras) return; if (!x.snacks) return game.say('Xaltada yeydigan narsa yoʻq. Oshxonada yoʻlga somsa olish mumkin', 3.5); if (h.health >= 99.5) return game.say('Qorin toʻq, somsa tursin', 2.5);
    write((y) => { y.snacks = Math.max(0, y.snacks - 1); }); game.feats?.count('eaten', 1); eat = { t: 0, good: SNACK }; sound('bite'); game.say(`Somsa yeyildi, xaltada yana ${X().snacks} ta`, 3);
  }
  function chew(dt) { // the hand goes to the mouth and a little away again, three times
    const h = game.hero; eat.t += dt; const t = eat.t, foot = h.mode === 'move', up = clamp((t - 0.25) / 0.5, 0, 1) * clamp((CHEW - t) / 0.35, 0, 1), nip = Math.max(0, Math.sin((t - 0.75) * 5.5)) * 0.05; eat.h ??= h; h.gesture = foot && t > 0.25 ? (hand, V, head) => hand('R', V(-0.05, -(1 - up) * 0.45, 0.21 + (1 - up) * 0.08 - nip).add(head), up, V(-0.6, -0.8, -0.1)) : null;
    const b = h.rig?.write?.find((w) => w.k === h.rig.idx.middle1R)?.b, wr = h.rig?.write?.find((w) => w.k === h.rig.idx.handR)?.b; bite.visible = foot && t > 0.25 && t < CHEW - 0.2 && !!b && !!wr; if (bite.visible) { b.getWorldPosition(v1); wr.getWorldPosition(v2); v2.subVectors(v1, v2).normalize(); bite.position.copy(v1).addScaledVector(v2, 0.045); bite.rotation.y = h.heading; bite.scale.setScalar(1 - 0.55 * (t / CHEW)); }
    if (t > CHEW || !h.alive) { if (h.alive) h.health = Math.min(100, h.health + eat.good); eat.h.gesture = null; h.gesture = null; bite.visible = false; eat = null; if (open?.p.kind === 'food' && open.page === 'front') draw(); }
  }

  // ---------- robbing: a weapon that looks at the seller
  const box = el('div', 'pl-hold'); box.hidden = true; box.innerHTML = '<span>Pulni kuting</span><i></i>'; (game.hud || root).append(box);
  const armed = () => { const f = game.combat?.controls, w = f?.fighter?.weapon; return !!f?.armed && !!w && !w.melee && !w.throws && !f.fighter.reloading && !!f.fighter.body.aiming; }, look = (a, wide) => { v1.copy(a.position); v1.y += 1.15; v1.sub(cam.position); cam.getWorldDirection(v2); const d = v1.dot(v2); return d > 0 && (wide ? d / v1.length() > 0.96 : v1.addScaledVector(v2, -d).length() < 0.55); };
  function robbing(dt) {
    const h = game.hero, m = h?.position; if (!rob) {
      if (!armed() || !standing() || open) return; for (const [i, a] of sellers) { const p = ALL[i]; if (!robs(p) || !a.ok || !a.c.alive || gap(a.position, m) > 11 || !look(a)) continue; const no = why(p); if (no) { if (shut(live(), p) <= 0 && sayT <= 0 && !M()?.active) { sayT = 4; game.say(no, 2.5); } continue; }
        rob = { i, t: 0, done: null }; says(['Voy, otmang! Hozir, hozir... kassa qisilib qolgan!', 'Aka, qoʻlimda faqat choʻmich! Mana, koʻtardim!', 'Bugun ham-a? Mayli, navbatga turing... hazillashdim!'][dice++ % 3]); sound('point'); break; } return; }
    const a = sellers.get(rob.i); rob.t += dt; if (!a) { rob = null; box.hidden = true; return; } if (rob.done !== null) { if ((rob.done += dt) > 7) rob = null; return; }
    if (!armed() || !look(a, true) || !h.alive || gap(a.position, m) > 13 || M()?.active) rob.t -= dt * 2.5; else { box.hidden = false; box.lastChild.style.setProperty('--v', clamp(rob.t / WAIT, 0, 1)); }
    if (rob.t < -0.6) { says('Hazil ekan-ku! Yuragim tovonimga tushdi...', 3.5); rob = null; box.hidden = true; }
    else if (rob.t > WAIT) {
      const sum = 40_000 + Math.floor(Math.random() * 111) * 1000, p = ALL[rob.i], big = sum > 100_000; write((x) => { for (const k in x.shut) if (x.shut[k] <= x.clock) delete x.shut[k]; x.shut[p.key] = x.clock + CLOSED; }); M().earn('tunash', sum); sound('cash'); says(sum > 110_000 ? 'Mana hammasi! Endi soliqqa nima deyman?' : 'Bor-yoʻgʻi shu. Kechqurun kelsangiz, koʻproq boʻlardi...', 5); game.police?.crime?.(big ? 3 : 2, big ? 3 : 2); game.feats?.count('robbed', 1); rob.done = 0; box.hidden = true; }
  }

  // ---------- the door
  function offer(p) { const m = M(); if (!m) return; if (p) { const label = p.kind === 'home' ? (owns(X(), p) ? 'Uyga kirish' : 'Uyni koʻrish') : ASK[p.kind]; if (!m.offer || (m.offer.owner === 'places' && (m.offer.p !== p || m.offer.label !== label))) m.offer = { owner: 'places', p, label, f: () => enter(p) }; } else if (m.offer?.owner === 'places') m.offer = null; }
  function around() { // about four times a second
    const m = game.player.position, x = live(), up = m.y > -1 && !game.below; close = null; let d0 = RING; for (const p of ALL) {
      const d = gap(p, m), b = built.get(p.i); if (d < SEEN && !b) { if (city.loaded(p.x, p.z)) { const o = fronts.make(p, city.heightAt(p.x, p.z, 1) || 0); scene.add(o); built.set(p.i, o); } } else if (d > SEEN + 60 && b) { scene.remove(b); fronts.drop(b); built.delete(p.i); }
      if (trades(p)) { const s = sellers.has(p.i), is = shut(x, p) > 0; if (!s && d < CALL && up && !is && !game.modes?.match) hire(p); else if (s && rob?.i !== p.i && (d > CALL + 15 || !up || (is && d > 25) || game.modes?.match)) dismiss(p.i); }
      if (d < d0 && up) { d0 = d; close = p; } }
    ring.visible = !!close && !open && !M()?.active && !game.modes?.match; if (ring.visible) { const at = pad(close); ring.position.set(at.x, (city.heightAt(at.x, at.z, 1) || 0) + 0.175, at.z); } fronts.light(); if (game.touch) { const n = x.snacks, no = !n || !!open || !!game.modes?.match; if (snack.hidden !== no) snack.hidden = no; if (n) snack.lastChild.textContent = n; }
  }

  // ---------- keys and mouse
  const ac = new AbortController(), listen = (t, e, f, o) => t.addEventListener(e, f, { signal: ac.signal, ...o });
  listen(window, 'keydown', (e) => {
    if (!open) { if (e.code === 'KeyB' && !e.repeat && game.started && !game.menu?.open && !game.modes?.match && !game.garage?.open && !/INPUT|TEXTAREA|SELECT/.test(e.target?.tagName) && !e.ctrlKey && !e.metaKey && !e.altKey) munch(); return; }
    e.stopImmediatePropagation(); if (e.ctrlKey || e.metaKey || e.altKey) return; const all = [...ui.querySelectorAll('button')].filter((q) => !q.hidden), i = all.indexOf(document.activeElement), step = (k) => { e.preventDefault(); all[(k + all.length) % all.length]?.focus(); if (!SLOTS[open.page]) sound('tick'); };
    if (e.code === 'Escape' || e.code === 'Backspace') { e.preventDefault(); if (!e.repeat) back(); } else if (open.sleep !== null) e.preventDefault(); else if (e.code === 'Tab') step(i + (e.shiftKey ? -1 : 1)); else if (e.code === 'ArrowDown') step(i + 1); else if (e.code === 'ArrowUp') step(i < 0 ? 0 : i - 1); else if (e.code === 'ArrowLeft' || e.code === 'ArrowRight') { e.preventDefault(); open.turn += e.code === 'ArrowLeft' ? -0.35 : 0.35; } else if ((e.code === 'Enter' || e.code === 'Space') && e.repeat) e.preventDefault();
  }, { capture: true });
  listen(window, 'keyup', (e) => { if (open) { e.stopImmediatePropagation(); for (const k in game.keys) game.keys[k] = 0; } }, { capture: true });
  let drag = null; listen(ui, 'pointerdown', (e) => { if (e.target.closest('.gr-panel')) return; drag = [e.pointerId, e.clientX]; ui.setPointerCapture(e.pointerId); }); listen(ui, 'pointermove', (e) => { if (drag?.[0] !== e.pointerId || !open) return; open.turn += (e.clientX - drag[1]) * 0.009; drag[1] = e.clientX; }); for (const t of ['pointerup', 'pointercancel']) listen(ui, t, () => { drag = null; });
  listen(window, 'pagehide', flush); listen(document, 'visibilitychange', () => { if (document.hidden) flush(); });

  // ---------- the telephone
  const mine = () => X().firms.map((f) => f.n).sort((a, b) => a - b), tell = (t) => (game.phone?.open ? game.phone.say(t) : game.say(t, 3));
  const page = {
    biznes() {
      const l = mine(), x = live(), take = (list) => { let sum = 0; for (const n of list) sum += collect(n); sound(sum ? 'cash' : 'no'); tell(sum ? `Olindi: ${som(sum)}` : 'Kassa hozircha boʻsh'); }; if (!l.length) return { title: 'Biznes', note: 'Hali biznesingiz yoʻq. Eshigiga borib sotib olasiz.', rows: ALL.filter((p) => p.kind === 'firm').map((p) => ({ text: ABOUT_TRADE[p.n].what, small: `«${p.name}», xaritada bor`, right: som(TRADES[p.n]), pick() { const at = pad(p); if (M()?.setMark) M().setMark(at); else M()?.guide?.(at); tell('Yoʻl koʻrsatildi'); } })) };
      return { title: 'Biznes', note: 'Kassalar oʻyin vaqti bilan toʻladi', rows: [{ text: 'Hammasini olish', right: som(l.reduce((s, n) => s + till(x, n), 0)), pick: () => take(l) }, ...l.map((n) => ({ text: ABOUT_TRADE[n].what, small: `${som(income(n) * 60)} / daqiqa`, right: som(till(x, n)), pick: () => take([n]) }))] };
    },
    xalta() { const n = X().snacks; return { title: 'Xalta', note: game.touch ? '' : 'B tugmasi ham shu ishni qiladi', rows: [{ text: n ? 'Somsa yeyish' : 'Boʻsh. Faqat ushoq qolgan', small: `+${SNACK} salomatlik`, right: `${n} ta`, off: !n, pick: () => { game.phone?.close(); munch(); } }] }; },
  };
  let told = false; function apps() { if (told || !game.phone?.add) return; told = true; game.phone.add({ id: 'biznes', name: 'Biznes', colour: 0x7a5cb8, lines: [[[5, 28], [5, 12], [29, 12], [29, 28], [5, 28]], [[12, 12], [12, 7], [22, 7], [22, 12]], [[5, 19], [29, 19]]], rounds: [], badge: () => { let n = 0; for (const f of X().firms) if (f.till + income(f.n) * played >= full(f.n) * 0.99) n++; return n; }, page: page.biznes }); game.phone.add({ id: 'xalta', name: 'Xalta', colour: 0xc07a2c, lines: [[[17, 6], [30, 27], [4, 27], [17, 6]], [[13, 21], [15, 18]], [[19, 22], [21, 19]]], rounds: [], page: page.xalta }); }

  // The game begins at the home bought last. The saved game may come a moment later, after signing in
  let begun = false, began = 0; const wake = setInterval(() => { if (gone || begun || game.mode !== 'intro' || began++ > 600) return clearInterval(wake); const x = M()?.extras, n = x?.begin && x.homes?.length ? x.homes.at(-1) : null, p = n === null ? null : ALL.find((q) => q.kind === 'home' && q.n === n); if (p) { begun = true; game.travel(pad(p).x, pad(p).z, true); } }, 250);
  let worn = '';
  const me = {
    credits, camera, page, eat: munch, leave, enter: (i) => enter(ALL[i]), spots: ALL, attire, view(page, turn) { if (open) { open.page = page; open.turn = turn; } }, get open() { return !!open; }, get locked() { return !!open; }, canTravel: () => !open,
    step(dt) {
      clock += dt; apps(); if (!game.started) return; const h = game.hero, m = game.player.position; if (!game.modes?.match) { played += dt; if ((keepT += dt) > 25) { if (X().firms.length || played > 100) flush(); keepT = 0; } }
      if (open) { if (!h?.alive || game.police?.locked || game.modes?.match) leave(); else { if (open.note > 0 && (open.note -= dt) <= 0) note(''); if (open.sleep !== null) sleeping(dt); if (open.p.kind === 'firm' && (slow += dt) > 1) { slow = 0; const t = $('.till em'); if (t) t.textContent = som(till(live(), open.p.n)); } } }
      if (eat && h) chew(dt); if (sayT > 0) sayT -= dt; if (ring.visible) ring.material.opacity = 0.24 + 0.1 * Math.sin(clock * 3);
      for (const [i, a] of sellers) { const here = open?.p.i === i, threat = rob?.i === i; if (!a.ok) { a.step(dt, { camera: cam, cars: game.cars }); continue; } if (gap(a, m) > 40 && !threat) { a.c.updateDetail(cam); if ((a.slow = (a.slow || 0) + dt) < 0.1) continue; a.step(a.slow, { camera: cam, cars: game.cars }); a.slow = 0; continue; } a.facing = here || threat || gap(a.position, m) < 6 ? m : null; a.c.health = 100; a.up = clamp(a.up + (threat ? dt / 0.35 : -dt / 0.8), 0, 1); a.step(dt, { camera: cam, cars: game.cars }); }
      robbing(dt); attire.step(dt);
      const was = near; near = close && !open && !rob && !M()?.active && !game.modes?.match && reach(close, m) < REACH && standing() && Math.abs(m.y - (ring.position.y - 0.175)) < 2 ? close : null; if (near && (!was || M()?.offer?.owner !== 'places')) offer(near); else if (!near && was) offer(null);
      if ((beat -= dt) <= 0) { beat = 0.25; around(); if (!open) { const w = JSON.stringify(X().wear); if (w !== worn) { worn = w; attire.wear(X().wear); } } }
    },
    onReset() { if (open) leave(); }, drawMini(g, x, y, k) { if (!game.modes?.match) minis(g, x, y, k, marks); }, drawMap(g, x, y) { if (!game.modes?.match) pins(g, x, y, marks); },
    dispose() { gone = true; flush(); clearInterval(wake); ac.abort(); if (open) leave(); offer(null); for (const i of [...sellers.keys()]) dismiss(i); for (const o of built.values()) { scene.remove(o); fronts.drop(o); } fronts.dispose(); attire.dispose(); scene.remove(ring, bite); for (const o of [ring, bite]) { o.geometry.dispose(); o.material.dispose(); } for (const e of [ui, dark, snack, box, css]) e.remove(); if (game.places === me) game.places = null; },
  };
  game.places = me; return me;
}
