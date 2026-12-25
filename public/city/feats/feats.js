// What there is to find and to boast about: fifty golden piyolas, ramps to jump from, what the player has done so far, and prizes for it.
// Plugin of game.js, the same as windows/crates/game/src/feats/. All of it is kept in game.missions.extras (cups, ramps, prizes, stats) and shown in the pause menu and in the telephone, app «Yutuqlar».
//   game.feats: { count(key, n), of(key), page(path) }. Metres, seconds and how often: time walked driven flown sailed swum glided metro stolen robbed eaten died caught escaped add up; heli boat plane: how often got in; speed leap height stars keep the highest.
import { CUPS, RAMPS, deckOf, fromRamp } from './spots.js';
import { PRIZES, jumped, story } from './prizes.js';
import { ramp, cup } from './shapes.js';
import { pins, minis } from './marks.js';
import { freshExtras } from '../extras/save.js';
import { createMissionSound } from '../missions/sound.js';

const CUP = 25_000, ALL = 10_000_000, JUMP = 100_000, TOP = new Set(['speed', 'leap', 'height', 'stars']);
const som = (n) => String(Math.round(n)).replace(/\B(?=(\d{3})+$)/g, ' ') + ' soʻm', long = (m) => (m < 1000 ? `${Math.round(m)} m` : `${(m / 1000).toFixed(1).replace('.', ',')} km`), times = (n) => `${n} marta`;
/** Which way something is, in words */
export const whither = (dx, dz) => ['shimolda', 'shimoli-sharqda', 'sharqda', 'janubi-sharqda', 'janubda', 'janubi-gʻarbda', 'gʻarbda', 'shimoli-gʻarbda'][(Math.round(Math.atan2(dx, -dz) / (Math.PI / 4)) + 8) % 8];

export async function create({ THREE: T, game, base }) {
  const { scene, city, root } = game, css = document.createElement('link'); css.rel = 'stylesheet'; css.href = new URL('feats.css', new URL(base, document.baseURI)).href; document.head.append(css);
  const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text !== undefined) e.textContent = text; return e; }, sound = createMissionSound(() => game.audio), play = (k) => { sound.quiet = !!game.quiet || !game.audio; sound[k](); };

  // ---------- what is kept. Counts wait here and are added to the newest saved object from time to time
  let more = {}, top = {}, keepT = 0, seenAt = 0, done = {}, money = 0; const M = () => game.missions, X = () => M()?.extras || (none ??= freshExtras()); let none = null;
  const of = (k) => { if (k === 'earned') { let s = 0; for (const id in done) s += done[id].paid || 0; return s; } const v = X().stats?.[k] || 0; return TOP.has(k) ? Math.max(v, top[k] || 0) : v + (more[k] || 0); };
  function count(k, n = 1) { if (!Number.isFinite(n) || n <= 0) return; if (TOP.has(k)) { if (n > (top[k] || 0)) top[k] = n; } else more[k] = (more[k] || 0) + n; }
  /** Changes the newest saved object; the counts that wait go with it */
  function write(change, quiet = false) {
    const m = M(); if (!m?.setExtras) return; const x = JSON.parse(JSON.stringify(m.extras || freshExtras())); x.stats ||= {}; for (const k in more) x.stats[k] = Math.round(((x.stats[k] || 0) + more[k]) * 100) / 100; for (const k in top) x.stats[k] = Math.max(x.stats[k] || 0, Math.round(top[k] * 10) / 10); more = {}; top = {};
    change?.(x); m.setExtras(x, 0, quiet);
  }
  const flush = () => { keepT = 0; for (const k in more) return write(null, true); for (const k in top) if (top[k] > (X().stats?.[k] || 0)) return write(null, true); };
  const state = () => ({ x: X(), money, times: (id) => done[id]?.times || 0, of }), look = () => { const p = M()?.progress?.(); if (p) { done = p.done; money = p.money; } };

  // ---------- things in the city
  for (const r of RAMPS) { city.decks?.push(deckOf(r)); city.bare?.push({ x: r.x, z: r.z, r: 5.2 }); } city.addModel({ x: -238.3, z: -264.3, rot: 0, clear: 3, state: 1 }); // a tree in the run-up of one ramp
  const wood = new T.MeshStandardMaterial({ vertexColors: true, roughness: 0.8, side: T.DoubleSide }), gold = new T.MeshStandardMaterial({ vertexColors: true, metalness: 0.55, roughness: 0.28, emissive: new T.Color(0.16, 0.09, 0.012), side: T.DoubleSide });
  const plank = ramp(T), ramps = RAMPS.map((r) => { const m = new T.Mesh(plank, wood); m.position.set(r.x, 0, r.z); m.rotation.y = r.heading; m.castShadow = m.receiveShadow = true; m.visible = false; m.updateMatrix(); m.matrixAutoUpdate = false; scene.add(m); return m; });
  const piyola = new T.Mesh(cup(T), gold); piyola.visible = false; scene.add(piyola); let near = -1;
  const marks = RAMPS.map((r) => ({ x: r.x, z: r.z, label: `Tramplin: ${r.name}`, colour: '#c08a1e', icon: 'ramp' }));

  // ---------- news at the edge of the picture, one after another
  const box = el('div', 'ft-news'); box.setAttribute('role', 'status'); box.hidden = true; const head = el('b'), text = el('span'); box.append(head, text); (game.hud || root).append(box); const news = []; let left = 0;
  const tell = (a, b) => { news.push([a, b]); if (news.length > 6) news.splice(1, 1); };
  const covered = () => game.menu?.open || root.classList.contains('tg-garage-on') || root.classList.contains('pl-on') || !!root.querySelector('.ms-big:not([hidden]),.ms-talk:not([hidden])');
  function toast(dt) { // about four times a second
    if (!left && !news.length) return; const quiet = covered(); if (!quiet) { if (left > 0 && (left = Math.max(0, left - dt)) === 0) box.hidden = true; if (!left && news.length) { const [a, b] = news.shift(); head.textContent = a; text.textContent = b; left = 5; } } const show = left > 0 && !quiet; if (box.hidden === show) box.hidden = !show;
  }

  // ---------- they turn and float; whoever comes close has them
  function seek(p) { const has = X().cups; near = -1; let d = 160; for (let i = 0; i < CUPS.length; i++) { const c = CUPS[i], e = Math.hypot(c[0] - p.x, c[2] - p.z); if (e < d && !has.includes(i)) { d = e; near = i; } } }
  function float(p) {
    piyola.visible = near >= 0; if (near < 0) return; const c = CUPS[near]; piyola.position.set(c[0], c[1] + 0.6 + Math.sin(clock * 1.7 + near) * 0.08, c[2]); piyola.rotation.set(0, clock * 1.4, 0.28);
    const reach = game.hero?.mode === 'move' ? 1.5 : 3.2; if (game.hero && !game.hero.alive) return; if (Math.hypot(c[0] - p.x, c[2] - p.z) > reach || Math.abs(p.y - c[1]) > 2.5 || !M()?.setExtras) return;
    const i = near; near = -1; piyola.visible = false; write((x) => { if (!x.cups.includes(i)) x.cups.push(i); }); const n = X().cups.length, all = n === CUPS.length; M().earn('piyola', CUP); if (all) M().earn('piyolalar', ALL); play('point');
    tell('Oltin piyola', all ? 'Hammasi topildi! Endi mehmonga choy quysa boʻladi.' : `${n} / ${CUPS.length} topildi`);
  }

  // ---------- a car that leaves the ground, and how far it comes
  const leap = { on: false, x: 0, z: 0, ramp: -1, t: 0 }, down = { on: false, far: 0, ramp: -1, t: 0 };
  function jumps(dt) {
    const c = game.driving ? game.car : null, f = c?.physics; if (!f || c.wrecked) { leap.on = down.on = false; return; } const p = c.position;
    if (down.on) { if (c.flipped || c.object.matrixWorld.elements[5] < 0.3) { down.on = false; return; } if ((down.t += dt) < 0.8) return; down.on = false; judge(down.far, down.ramp); return; }
    if (!f.grounded) { if (!leap.on) { leap.on = true; leap.x = p.x; leap.z = p.z; leap.t = 0; leap.ramp = fromRamp(p.x, p.z); } leap.t += dt; }
    else if (leap.on) { leap.on = false; const far = Math.hypot(p.x - leap.x, p.z - leap.z); if (leap.t > 0.35 && far < 40 + 100 * leap.t && (leap.ramp >= 0 || far > 8)) { down.on = true; down.far = far; down.ramp = leap.ramp; down.t = 0; } } // a car that is put back on the road has not flown
  }
  function judge(far, i) {
    const best = far > of('leap'); if (best) count('leap', far); if (i < 0) { if (best && far > 12) tell('Eng uzun sakrash', long(far)); return; }
    const goal = RAMPS[i].goal, was = X().ramps[i] || 0, first = far >= goal && was < goal; if (far > was) write((x) => { while (x.ramps.length < RAMPS.length) x.ramps.push(0); x.ramps[i] = Math.round(far * 10) / 10; }, !first);
    if (first) { M()?.earn('tramplin', JUMP); play('win'); tell('Tramplin bajarildi', `${Math.round(far)} m! ${jumped(X())} / ${RAMPS.length}`); } else if (far >= goal) tell('Sakrash', `${Math.round(far)} m, eng yaxshisi ${Math.round(Math.max(was, far))} m`); else { play('warn'); tell('Oz qoldi', `${Math.floor(far)} m. Kerak: ${goal} m, tezroq kiring`); }
  }

  // ---------- counts
  const last = { x: 0, y: 0, z: 0, on: false }, was = { alive: true, held: false, stars: 0, fined: false, heldT: 9 }, had = new WeakSet(); if (game.car) had.add(game.car);
  function measure(dt) {
    const h = game.hero, p = game.player.position; count('time', dt); const step = last.on ? Math.hypot(p.x - last.x, p.y - last.y, p.z - last.z) : 0; last.x = p.x; last.y = p.y; last.z = p.z; last.on = true;
    if (step < 130 * dt + 0.5) { // whoever is taken somewhere has not walked there
      if (game.driving) more.driven = (more.driven || 0) + step; else if (h?.mode === 'move') { if (p.y < -2 && step > 8 * dt) more.metro = (more.metro || 0) + step; else more.walked = (more.walked || 0) + step; }
      if (p.y < 1000 && p.y > 2) count('height', p.y);
    }
    if (game.driving && game.car.physics?.grounded > 1) count('speed', Math.abs(game.car.speed) * 3.6);
  }
  function police(dt) { // four times a second
    const P = game.police, h = game.hero, stars = P?.stars || 0, held = !!P?.locked, alive = h?.alive !== false; if (stars) count('stars', stars); was.heldT = held ? 0 : was.heldT + dt;
    if (held && !was.held) count('caught'); if (!alive && was.alive) count('died'); if (!stars && was.stars >= 2 && was.heldT > 2 && alive && !was.fined) count('escaped');
    was.held = held; was.alive = alive; was.stars = stars; was.fined = false; if (P?.units) for (const u of P.units) if (u.man?.write > 0) was.fined = true;
  }

  function give() { // one at a time, so that each is seen
    if (left || news.length || covered() || !M()?.setExtras) return; const x = X(), s = state(), p = PRIZES.find((q) => !x.prizes.includes(q.id) && q.now(s) >= q.goal); if (!p) return;
    write((y) => { if (!y.prizes.includes(p.id)) y.prizes.push(p.id); }); M().earn('yutuq', p.pay); play('win'); tell(`Yutuq: ${p.name}`, `${p.text}. +${som(p.pay)}`);
  }

  // ---------- the same pages for the pause menu and the telephone
  const row = (t, right) => ({ text: t, right, off: true }), share = (x) => (x.prizes.length / PRIZES.length + x.cups.length / CUPS.length + jumped(x) / RAMPS.length) / 3;
  const point = (r) => { const m = M(), at = { x: r.x - r.along[0] * 45, z: r.z - r.along[1] * 45 }; if (m?.setMark) m.setMark(at); else m?.guide?.(at); if (game.phone?.open) game.phone.say?.('Xaritada belgilandi'); else game.say(`Yoʻl koʻrsatildi: ${r.name}`, 4); };
  function page(path = []) {
    look(); const x = X(), s = state(), p = game.player.position, far = (a, b) => Math.hypot(a - p.x, b - p.z);
    if (path[0] === undefined) return { title: 'Yutuqlar', note: `Umumiy natija: ${Math.round(share(x) * 100)} %`, rows: [{ text: 'Yutuqlar', right: `${x.prizes.length} / ${PRIZES.length}`, more: true }, { text: 'Statistika', more: true }, { text: 'Oltin piyolalar', right: `${x.cups.length} / ${CUPS.length}`, more: true }, { text: 'Tramplinlar', right: `${jumped(x)} / ${RAMPS.length}`, more: true }] };
    if (path[0] === 0) return { title: 'Yutuqlar', note: `Olindi: ${x.prizes.length} / ${PRIZES.length}`, rows: PRIZES.map((q) => ({ q, has: x.prizes.includes(q.id), u: q.now(s) / q.goal })).sort((a, b) => a.has - b.has || b.u - a.u).map(({ q, has, u }) => ({ text: q.name, small: `${q.text}. ${som(q.pay)}`, right: has ? 'olindi' : `${Math.floor(Math.min(99, u * 100))} %`, off: true, has })) };
    if (path[0] === 1) { const m = Math.floor(of('time') / 60); return { title: 'Statistika', note: 'Shu saqlangan oʻyiningiz', rows: [row('Oʻyin vaqti', `${Math.floor(m / 60)} soat ${m % 60} daqiqa`), row('Topilgan pul', som(of('earned'))), row('Topshiriqlar', String(story(s))), row('Piyoda', long(of('walked'))), row('Mashinada', long(of('driven'))), row('Metroda', long(of('metro'))), row('Vertolyot va samolyotda', long(of('flown'))), row('Samolyotda uchildi', times(of('plane'))), row('Qayiqda', long(of('sailed'))), row('Suzib', long(of('swum'))), row('Eng katta tezlik', `${Math.round(of('speed'))} km/soat`), row('Eng uzun sakrash', `${Math.round(of('leap'))} m`), row('Eng baland joy', `${Math.round(of('height'))} m`), row('Olib qochilgan mashina', String(of('stolen'))), row('Tunalgan doʻkon', String(of('robbed'))), row('Eng koʻp yulduz', String(of('stars'))), row('Politsiyadan qochildi', times(of('escaped'))), row('Qoʻlga tushildi', times(of('caught'))), row('Hushdan ketildi', times(of('died'))), row('Yeyilgan somsa', `${of('eaten')} ta`)] }; }
    if (path[0] === 2) { const l = CUPS.map((c, i) => [far(c[0], c[2]), c, i]).filter((c) => !x.cups.includes(c[2])).sort((a, b) => a[0] - b[0]).slice(0, 5); // roughly: the last steps are for the player's own eyes
      return { title: 'Oltin piyolalar', note: `Topildi: ${x.cups.length} / ${CUPS.length}.${l.length ? ' Eng yaqinlari:' : ''}`, rows: l.length ? l.map(([d, c]) => ({ text: d < 60 ? 'Shu atrofda' : `${whither(c[0] - p.x, c[2] - p.z)}, ${Math.round(d / 50) * 50} m chamasi`.replace(/^./, (t) => t.toUpperCase()), small: c[1] ? 'tom ustida' : 'uylar orasida', off: true })) : [{ text: 'Hammasi topildi', off: true }] }; }
    return { title: 'Tramplinlar', note: 'Tanlangan joy xaritada belgilanadi', rows: RAMPS.map((r, i) => { const b = x.ramps[i] || 0; return { text: r.name, small: `${long(far(r.x, r.z))} narida, kerak: ${r.goal} m`, right: b >= r.goal ? `bajarildi, ${Math.round(b)} m` : b > 0 ? `${Math.floor(b)} m` : '—', has: b >= r.goal, pick: () => point(r) }; }) };
  }
  let at = 0; const tab = game.menu?.tab?.('feats', { title: 'Yutuqlar', order: 45, show: () => paint() });
  function paint() {
    const first = page([]), now = page([at]), side = el('div', 'ft-side'), list = el('div', 'ft-list'), focus = side.contains.call(tab.pane, document.activeElement) ? document.activeElement.dataset?.n : null; side.append(el('p', 'ft-all', first.note));
    first.rows.forEach((r, i) => { const b = el('button'); b.type = 'button'; b.dataset.n = i; b.setAttribute('aria-pressed', i === at); b.append(el('span', '', r.text), el('b', '', r.right || '')); b.addEventListener('click', () => { at = i; paint(); }); side.append(b); });
    list.append(el('h3', '', now.title), el('p', '', now.note)); for (const r of now.rows) { const b = el(r.pick ? 'button' : 'div', 'ft-row' + (r.has ? ' ok' : '')), t = el('span', '', r.text); if (r.pick) { b.type = 'button'; b.addEventListener('click', () => { r.pick(); game.menu.close(); }); } if (r.small) t.append(el('small', '', r.small)); b.append(t, el('b', '', r.right || '')); list.append(b); }
    tab.pane.replaceChildren(side, list); if (focus != null) side.querySelector(`[data-n="${focus}"]`)?.focus({ preventScroll: true });
  }

  let clock = 0, beat = 0, told = false; const ac = new AbortController(); addEventListener('pagehide', flush, { signal: ac.signal }); document.addEventListener('visibilitychange', () => { if (document.hidden) flush(); }, { signal: ac.signal });
  { const all = new T.Group(); all.add(new T.Mesh(plank, wood), new T.Mesh(piyola.geometry, gold)); all.position.y = -500; scene.add(all); setTimeout(() => scene.remove(all), 20000); } // their shaders are made with the others, before play
  const me = {
    count, of, page, tell, whither, credits: [],
    step(dt) {
      clock += dt; if (!told && game.phone?.add) { told = true; game.phone.add({ id: 'yutuqlar', name: 'Yutuqlar', colour: 0xc08a1e, lines: [[[10, 6], [24, 6], [23, 15], [17, 19], [11, 15], [10, 6]], [[10, 8], [5.5, 8], [6.5, 13], [11, 14.5]], [[24, 8], [28.5, 8], [27.5, 13], [23, 14.5]], [[17, 19], [17, 25]], [[11, 27], [23, 27]]], rounds: [], page }); }
      if (!game.started) return; const p = game.player.position, match = !!game.modes?.match; if (match) { last.on = leap.on = down.on = false; piyola.visible = false; near = -1; } else { float(p); jumps(dt); measure(dt); }
      if ((beat -= dt) > 0) return; const d = 0.25 - beat; beat = 0.25; for (let i = 0; i < ramps.length; i++) ramps[i].visible = Math.hypot(ramps[i].position.x - p.x, ramps[i].position.z - p.z) < 500; toast(d); if (match) return;
      seek(p); police(d); if ((keepT += d) > 20) flush(); if ((seenAt += d) > 2) { seenAt = 0; look(); give(); }
    },
    onTake(c) { if (!c || c.pedal || had.has(c)) return; had.add(c); if (!c.owned && !c.remote && !game.modes?.match && !M()?.active && c.position.distanceTo(game.player.position) < 12) count('stolen'); },
    onReset() { last.on = leap.on = down.on = false; },
    drawMini(g, x, y, k) { if (!game.modes?.match) minis(g, x, y, k, marks); }, drawMap(g, x, y) { if (!game.modes?.match) pins(g, x, y, marks); },
    dispose() { flush(); ac.abort(); for (const m of ramps) scene.remove(m); scene.remove(piyola); plank.dispose(); piyola.geometry.dispose(); wood.dispose(); gold.dispose(); tab?.remove(); box.remove(); css.remove(); sound.dispose(); if (game.feats === me) game.feats = null; },
  };
  game.feats = me; return me;
}
