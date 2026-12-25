// The telephone (T): apps, messages, jobs and a camera. It lies at the lower right; the player goes on walking or driving with it. Plugin of game.js, last in plugins.json.
//   game.phone.add({ id, name, colour, lines, rounds, badge?, page(path) -> { title, note, rows: [{ text, small, right, more, off, picture, pick() }] } })
//     lines, rounds: a drawing on a square of 34 (screen.js). badge: a number or a function. A row with `more` leads one page deeper, `path` holds the numbers of the rows gone through; `pick()` runs for the others.
//     page() is asked when it opens and twice a second while it is seen.
//   .letter(who, text) a message, kept   .say(text) a short answer on its lower edge   .book(what, sum) a name for a change of money, right before or after it (the bank notices changes without one by itself)
//   .open (is it out?)   .show(id?) / .close()   .barred = 'why no taxi comes now' (whoever sets it takes it away)   .job (is the player a taxi driver now?)
import { createScreen } from './screen.js';
import { createApps } from './apps.js';
import { createJobs } from './jobs.js';
import { createCamera } from './camera.js';
import { freshExtras } from '../extras/save.js';

export const credits = [{ title: 'Telefon va belgilari', source: '', author: 'Tashkent Stories', license: 'MIT', licenseUrl: '' }];
const COLUMNS = 3, CHASED = 'Ortingizda politsiya bor. Avval undan qutuling.', MATCH = 'Doʻstlar oʻyinda kutyapti. Avval oʻyinni tugating.', BUSY = ['ragdoll', 'getup', 'sit', 'swim'];

export async function create({ THREE, game, base }) {
  const { root } = game, view = root.querySelector('.tg-view'), ac = new AbortController(), listen = (t, e, f) => t.addEventListener(e, f, { capture: true, passive: false, signal: ac.signal }), M = () => game.missions, sound = () => M()?.kit?.sound;
  const apps = []; let open = false, app = null, path = [], was = [], at = 0, page = null, beat = 0, said = '', saidT = 0, toastT = 0, last = null, swaps = 0, bar = null, still = null, lit = -1, drove = null, badge = -1, slow = 0, usable = null, snaps = 0;
  const clock = () => { const m = Math.floor(game.clock.hour * 60 + 1e-6) % 1440; return `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`; };
  const hello = () => { const h = game.clock.hour; return h < 5 ? 'Yarim tun. Shahar ham uxlasin' : h < 10 ? 'Xayrli tong, Toshkent' : h < 17 ? 'Kun ishga yarasha' : h < 21 ? 'Choy vaqti boʻldi' : 'Kech boʻldi, uyga qoʻngʻiroq qiling'; }, weather = () => (game.clock.rain > 0.3 ? 'Yomgʻir' : game.city.uni.night.value > 0.6 ? 'Ochiq tun' : game.clock.wet > 0.4 ? 'Yomgʻirdan keyin' : 'Quyoshli');
  /** Always the newest object: after signing in it is another one. A price makes it a change that the server hears of at once */
  function edit(f, cost = 0) { const m = M(); if (!m?.setExtras) return; const x = m.extras || freshExtras(); for (const k of ['sent', 'letters', 'book']) x[k] ||= []; f(x); m.setExtras(x, cost, !cost); }

  const phone = {
    get open() { return open; }, get barred() { return bar || (game.police?.stars > 0 || game.police?.locked ? CHASED : game.modes?.match ? MATCH : null); }, set barred(v) { bar = v; }, get job() { return jobs.on; }, get camera() { return camera.on; },
    add(a) { const i = apps.findIndex((q) => q.id === a.id); if (i < 0) apps.push(a); else apps[i] = a; screen.again(); },
    letter: (who, text) => { small.post.push([who, text]); }, say(t) { said = String(t); saidT = 4.5; screen.said(said); }, toast(m) { if (!open) { screen.toast(m); toastT = 6; } },
    book(what, sum) { sum = Math.round(sum); if (!sum) return; if (last !== null) last += sum; edit((x) => { x.book.push({ what: String(what).slice(0, 40), sum }); x.book = x.book.slice(-30); }); },
    came() { if (app?.id !== 'xabarlar') return; if (path.length) { path[0]++; was[0]++; } else at++; }, // the messages move down by one
    show(id) { if (!open) toggle(); const a = apps.find((q) => q.id === id); if (open && a) { said = ''; screen.said(''); enter(a); } }, close() { if (!open) return; open = false; said = ''; camera.shut(); screen.said(''); screen.show(false); hold(false); }, again: () => { screen.again(); paint(true); },
  };
  const screen = createScreen({ game, base, pick: (i) => { at = i; choose(); }, back: () => back(), close: () => phone.close(), toggle: (letters) => { if (letters === true) phone.show('xabarlar'); else toggle(); view.focus(); } });
  const jobs = createJobs({ game, phone, edit });

  const small = createApps({ game, phone, screen, edit, clock, jobs: () => jobs, sound, photos: () => Math.max(snaps, M()?.extras?.stats?.photos || 0) });
  // the table has the order of the Windows game: Taksi, Ish, Kamera, Xabarlar, Bank, Vaqt, then those of others
  { const i = apps.findIndex((a) => a.id === 'taksi'); apps.unshift(...apps.splice(i, 1)); }
  const camera = createCamera({ THREE, game, phone, sound, kept() { snaps = Math.max(snaps, M()?.extras?.stats?.photos || 0) + 1; if (game.feats?.count) game.feats.count('photos', 1); else edit((x) => { x.stats ||= {}; x.stats.photos = (x.stats.photos || 0) + 1; }); return snaps; } });
  small.rest();

  // ---------- pages
  const able = () => { const h = game.hero, m = M(); return game.started && !!h?.alive && !BUSY.includes(h.mode) && !!m?.setExtras && !m.debug?.talk && !small.still && !game.modes?.match && !root.classList.contains('tg-garage-on') && !root.classList.contains('tg-drop') && !root.querySelector('.ms-big:not([hidden])') && !game.plugins.some((p) => p !== me && p.locked); };
  function toggle() { if (open) return phone.close(); if (game.menu.open || !able()) return; open = true; app = null; path = []; was = []; at = 0; screen.toast(null); toastT = 0; screen.again(); screen.show(true); paint(true); sound()?.line(); learn(); const f = game.combat?.controls; if (f?.armed) f.pick(f.fighter.id); }
  function enter(a) { app = a; at = 0; path = []; was = []; paint(true); }
  function paint(fresh = false) {
    if (!open) return; const t = clock(); screen.sky(weather());
    if (!app) screen.home(apps.map((a) => ({ ...a, n: Number(typeof a.badge === 'function' ? a.badge() : a.badge) || 0 })), t, hello());
    else { let p; try { p = app.page([...path]); } catch (e) { console.warn('phone app', app.id, e); p = { title: app.name, note: 'Ilova javob bermayapti' }; } page = { title: p?.title || app.name, note: p?.note || '', rows: p?.rows || [] }; screen.page(page, t, fresh); }
    at = Math.min(at, Math.max(0, (app ? page.rows.length : apps.length) - 1)); screen.at(at, fresh || lit !== at); lit = at;
  }
  function step(x, y) { const n = app ? page.rows.length : apps.length; if (!n) return; if (app) at = (at + y + n) % n; else if (y) { const to = at + y * COLUMNS; if (to >= 0 && to < n) at = to; } else at = (at + x + n) % n; screen.at(at, true); lit = at; sound()?.tick(); }
  function choose() {
    if (!open) return; if (!app) { const a = apps[at]; if (a) { enter(a); sound()?.line(); } return; } const r = page.rows[at]; if (!r || r.off) return sound()?.tick(); sound()?.line();
    if (r.more) { r.pick?.(); path.push(at); was.push(at); at = 0; paint(true); } else { r.pick?.(); paint(); }
  }
  function back() { said = ''; screen.said(''); sound()?.line(); if (path.length) { path.pop(); at = was.pop() || 0; paint(true); screen.at(at, true); } else if (app) { at = Math.max(0, apps.indexOf(app)); app = null; paint(true); } else phone.close(); }

  // ---------- keys: while it is out the arrows, Enter and Backspace, the wheel and the buttons of a caught mouse are its own; everything else goes on driving
  const typing = (e) => /INPUT|TEXTAREA|SELECT/.test(e.target?.tagName), stop = (e) => { e.preventDefault(); e.stopImmediatePropagation(); };
  const KEYS = { ArrowUp: () => step(0, -1), ArrowDown: () => step(0, 1), ArrowLeft: () => step(-1, 0), ArrowRight: () => step(1, 0), Enter: choose, NumpadEnter: choose, Escape: () => back(), Backspace: () => back(), KeyT: () => toggle() };
  listen(window, 'keydown', (e) => {
    if (!game.started || game.menu.open || typing(e) || e.ctrlKey || e.metaKey || e.altKey || camera.on) return; if (e.code === 'KeyX') jobs.key(e);
    if (e.code === 'KeyT') { if (!e.repeat && (open || able())) { stop(e); toggle(); } return; } const f = open && KEYS[e.code]; if (!f) return; stop(e); if (!e.repeat || e.code.startsWith('Arrow')) f();
  });
  const caught = (e) => open && !camera.on && !game.menu.open && document.pointerLockElement === view;
  listen(window, 'mousedown', (e) => { if (!caught(e)) return; stop(e); if (e.button === 0) choose(); else if (e.button === 2) back(); });
  listen(window, 'wheel', (e) => { if (!caught(e)) return; stop(e); const d = Math.sign(e.deltaY); if (d) app ? step(0, d) : step(d, 0); });
  // Esc frees a caught mouse and the page hears nothing else of it: here it means one page back, not the pause menu
  listen(window, 'pointerlockchange', (e) => { if (document.pointerLockElement || !open || game.menu.open || !game.started || !document.hasFocus()) return; e.stopImmediatePropagation(); root.classList.remove('tg-lock'); if (camera.on) camera.shut(); else back(); });

  /** a person who stands holds it in the hand; character.js draws it for these recordings, which only the people of the street have until it is first taken out */
  let clips = null; const learn = () => { clips ||= Promise.all(['json', 'bin'].map((t) => fetch(new URL(game.base + 'character/people.' + t, document.baseURI)).then((r) => (t === 'bin' ? r.arrayBuffer() : r.json())))).then(([j, bin]) => { if (!ac.signal.aborted) game.hero?.addClips(Object.fromEntries(['text', 'fText'].map((k) => [k, j.clips[k]])), bin); }).catch((e) => console.warn('phone clips', e)); };
  function hold(on) { const h = game.hero; if (!h) return; if (!on) { if (still && h.act === still) h.act = null; still = null; return; } const clip = h.look?.[0] === 'f' ? 'fText' : 'text'; if (!h.act && h.motion?.clips?.[clip]) h.act = still = clip; }

  const me = {
    credits, phone, jobs, apps: small, eye: camera, get locked() { return small.still || camera.selfie; }, canTravel: () => !small.still,
    step(dt) {
      const m = M(); if (!m?.setExtras) return;
      if (last === null || swaps !== (m.swaps || 0)) { last = m.money; swaps = m.swaps || 0; } else if (last !== m.money) { const d = m.money - last; phone.book(d > 0 ? 'Kirim' : 'Xarajat', d); last = m.money; } // a change that nobody gave a name; another save (sign-in) is no change
      small.step(dt); jobs.step(dt); camera.step(dt); if (saidT > 0 && (saidT -= dt) <= 0) { said = ''; screen.said(''); } if (toastT > 0 && (toastT -= dt) <= 0) screen.toast(null);
      if ((slow -= dt) < 0) { slow = 0.3; const u = able(); if (u !== usable) screen.able(usable = u); if (game.touch) { let n = 0; for (const a of apps) n += Number(typeof a.badge === 'function' ? a.badge() : a.badge) || 0; if (n !== badge) screen.dot(badge = n); } }
      if (!open) return; if (!able() && !camera.on) return phone.close(); const h = game.hero; if (game.combat?.controls?.armed && !camera.on) return phone.close(); // a weapon drawn puts it away
      const d = h.mode === 'seat' || h.mode === 'ride'; if (d !== drove) screen.drive(drove = d); if (!camera.on) { hold(h.mode === 'move'); game.keys.run = 0; } if ((beat -= dt) < 0) { beat = 0.5; if (!camera.on) paint(); }
    },
    camera: (dt) => camera.camera(dt),
    dispose() { phone.close(); ac.abort(); camera.dispose(); jobs.dispose(); small.dispose(); screen.dispose(); if (game.phone === phone) game.phone = null; },
  };
  game.phone = phone; return me;
}
