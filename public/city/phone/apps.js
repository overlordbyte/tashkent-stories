// The small apps: calling a taxi, messages, bank and waiting. Jobs and camera have files of their own. Prices, words and rules are those of the Windows game (phone/apps.rs).
import { DRIVERS, FAMOUS, LETTERS, MARKETS, POOR } from './words.js';

export const som = (n) => String(Math.round(n)).replace(/\B(?=(\d{3})+$)/g, ' ') + ' soʻm', metres = (d) => (d > 950 ? (d / 1000).toFixed(1).replace('.', ',') + ' km' : Math.max(10, Math.round(d / 10) * 10) + ' m');
export const price = (far) => Math.round((8000 + 3.2 * far) / 500) * 500;
/** Hours on the city's clock: the taxi comes, and drives */
export const hours = (far) => (5 + (far / 1000) * 3) / 60;
/** At least a quarter of an hour ahead */
export const until = (hour, to) => { const h = (((to - hour) % 24) + 24) % 24; return h < 0.25 ? h + 24 : h; };
const TIMES = [['Tonggacha', 'Soat 07:00. Non hidi koʻchaga chiqadi', 7], ['Tushgacha', 'Soat 12:00. Osh ham aynan shu paytda', 12], ['Kechgacha', 'Soat 19:30. Chiroqlar yonadi', 19.5], ['Yarim tungacha', 'Soat 00:00. Onangiz bilib qolmasin', 0]];
const GROUPS = ['', 'Bozorlar', 'Mashhur joylar', 'Metro bekatlari', 'Garajlar'], gap = (a, b) => Math.hypot(a.x - b.x, a.z - b.z);
const spots = (l) => l.map(([name, x, z]) => ({ name, x, z }));
export const stations = (game) => (game.metro ? game.metro.stations.map((s) => ({ name: `${s.name} metrosi`, x: game.metro.plans[s.i].x, z: game.metro.plans[s.i].z })) : []);

/** Whether a message may come now. `d`: { sent, done, money, rain, hour, photos } */
export const due = (l, d) => !d.sent.includes(l[0]) && { '': () => true, boy: () => d.money >= 1e6, yomgir: () => d.rain > 0.3, tun: () => d.hour < 4 || d.hour >= 23, surat: () => d.photos >= 3 }[l[1]]?.() !== false && (['', 'boy', 'yomgir', 'tun', 'surat'].includes(l[1]) || !!d.done[l[1]]);
/** Those with a reason come before those that come anyway */
export const next = (d) => { const l = LETTERS.filter((q) => due(q, d)); return l.find((q) => q[1] || q[0] === 'salom' || q[0] === 'ish') || l[0]; };

export function createApps({ game, phone, screen, edit, clock, jobs, sound, photos }) {
  const { city } = game, M = () => game.missions, dark = screen.dark; let going = null, rides = 0, poor = 0, list = null, wait = 35; const post = [];

  // ---------- away for a moment behind a dark screen: a ride in a taxi, or waiting
  function blocked(ride) {
    const h = game.hero; if (phone.barred) return phone.barred; if (jobs().on) return 'Ishdasiz. Avval «Ish» ilovasida ishni tugating.'; if (M()?.active) return 'Avval topshiriqni bitiring. Odamlar kutyapti.';
    if (game.inMetro || h.position.y < -0.5) return ride ? 'Yer ostiga taksi kirmaydi. Metro bor, oʻshanga ishoning.' : 'Metroda kutib boʻlmaydi. Navbatchi «yopamiz» deyapti.';
    if (ride && h.mode !== 'move') return 'Siz mashinada oʻtiribsiz. Taksichi sizga havas qilyapti.'; if (!['move', 'seat'].includes(h.mode) || (h.mode === 'seat' && Math.abs(game.car.speed) > 1)) return 'Avval toʻxtang.'; return null;
  }
  function call(to) {
    const at = game.hero.position, no = blocked(true); if (no) return phone.say(no); if (gap(to, at) < 60) return phone.say('Shu yerning oʻzi-ku. Haydovchi sizga qoʻl silkiyapti.');
    if (M().money < to.pay) return phone.say(POOR[++poor % POOR.length].replace('{}', som(M().money))); going = { to, pay: to.pay, hours: hours(gap(to, at) * 1.3), t: 0, moved: false }; phone.close();
  }
  /** beside a street near a place, whatever kind of street it is */
  function kerb(p) { const m = M(), a = m.nav.snap(p.x, p.z, { min: 3 }); if (a && a.d < 45) return m.kerb(p); const b = m.nav.snap(p.x, p.z); if (!b || b.d > 45) return m.kerb(p); return { x: b.x - Math.cos(b.heading) * 1.2, z: b.z + Math.sin(b.heading) * 1.2, heading: b.heading, width: 5 }; }
  function put(q) { const h = game.hero, health = h.health; h.revive(q.x, q.z, q.heading ?? h.heading); h.health = health; game.look.yaw = h.heading; game.look.pitch = 0.16; }
  function trip(dt) {
    const g = going; if (!g) return; const h = game.hero; if (!g.moved && (M().active || !h?.alive || game.modes?.match)) return end(); g.t += dt; dark.classList.add('on'); if (g.t < 0.5) return;
    if (!g.moved) {
      g.moved = true; if (g.to) { if (M().money < g.pay) return end(); edit(() => {}, g.pay); phone.book('Taksi', -g.pay); g.k = kerb(g.to); put(g.k); }
      game.clock.run(g.hours, true); return;
    }
    if (g.to) city.update(g.k.x, g.k.z, 16, game.camera); if (g.t < 1.6 || (g.to && g.t < 30 && (!city.loaded(g.k.x, g.k.z) || (city.progress() < 1 && g.t < 12)))) return; // the houses there come first
    if (g.to) { const ok = city.loaded(g.k.x, g.k.z); if (ok) put(M().stand(g.k)); for (const p of game.plugins) p.onReset?.(); sound()?.point(); M().say('Taksichi', DRIVERS[++rides % DRIVERS.length], 5); } else game.say(`Soat ${clock()}`, 4);
    end();
  }
  function end() { going = null; dark.classList.remove('on'); }

  // ---------- the pages
  const mark = () => M()?.mark, pay = (p) => price(gap(p, game.hero.position) * 1.3);
  function taxi(path) {
    if (!path.length) { list = null; const m = mark(); return { title: 'Taksi', note: `Qayerga boramiz? Hisobda ${som(M().money)}`, rows: [m ? { text: 'Belgilangan joy', small: 'Xaritadagi belgingiz', right: som(pay(m)), pick: () => { const q = mark(); if (q) call({ ...q, pay: pay(q) }); } } : { text: 'Belgilangan joy', small: 'Xaritada belgi yoʻq', off: true }, ...GROUPS.slice(1).map((text) => ({ text, more: true }))] }; }
    if (!list) { // stays as it was when it was opened, although the player walks on
      const at = game.hero.position, k = path[0]; list = (k === 1 ? spots(MARKETS) : k === 2 ? spots(FAMOUS) : k === 3 ? stations(game) : (game.garage?.sites || []).map((s) => ({ name: `${s.name} garaji`, x: s.x, z: s.z }))).map((p) => ({ ...p, far: gap(p, at), pay: pay(p) })).sort((a, b) => a.far - b.far);
    }
    return { title: GROUPS[path[0]], note: 'Haydovchi kelishilgan narxda olib boradi', rows: list.map((p) => ({ text: p.name, small: metres(p.far), right: som(p.pay), pick: () => call(p) })) };
  }
  phone.add({ id: 'taksi', name: 'Taksi', colour: 0xe0a92c, lines: [[[5, 22], [5, 17], [9, 16], [12, 10], [22, 10], [25, 16], [29, 17], [29, 22], [5, 22]], [[9, 16], [25, 16]], [[15, 6.5], [19, 6.5]]], rounds: [[10.5, 24, 2.6], [23.5, 24, 2.6]], page: taxi });

  const short = (t) => (t.length > 34 ? t.slice(0, 34) + '...' : t), kept = () => M()?.extras?.letters || [], unread = () => { let n = 0; for (const l of kept()) if (!l.read) n++; return n; };
  function letters(path) { // the newest is the last one kept and the first one shown
    const l = kept(); if (!path.length) { const n = unread(); return { title: 'Xabarlar', note: !l.length ? 'Hali hech kim yozmadi. Tinchlik ham boylik.' : n ? `Oʻqilmagan: ${n}` : 'Hammasi oʻqilgan', rows: l.map((q) => ({ text: (q.read ? '' : '• ') + q.who, small: short(q.text), right: q.at, more: true })).reverse() }; }
    const i = l.length - 1 - path[0], q = l[i]; if (!q) return { title: 'Xabarlar', rows: [] }; if (!q.read) edit((x) => { if (x.letters[i]) x.letters[i].read = true; }); return { title: q.who, note: `Soat ${q.at}`, rows: [{ text: q.text, off: true }] };
  }
  function mail(dt) {
    const h = game.hero, m = M(); if (!h?.alive || going || m.active || m.debug?.talk || game.modes?.match || game.root.classList.contains('tg-drop')) return;
    if ((wait -= dt) < 0) { wait = 170; const p = m.progress(), l = next({ sent: p.extras?.sent || [], done: p.done, money: p.money, rain: game.clock.rain, hour: game.clock.hour, photos: photos() }); if (l) { edit((x) => { x.sent.push(l[0]); }); post.push([l[2], l[3]]); } }
    if (!post.length) return; const [who, text] = post.shift(); phone.came(); edit((x) => { x.letters.push({ who: String(who).slice(0, 40), text: String(text).slice(0, 300), at: clock(), read: false }); x.letters = x.letters.slice(-30); }); phone.toast([who, text]); sound()?.phone();
  }
  const paper = (l) => l.map((e) => ({ text: e.what, right: `${e.sum < 0 ? '−' : '+'}${som(Math.abs(e.sum))}`, off: true })).reverse();
  const more = [ // after camera and jobs, so that the table has the order of the Windows game
    { id: 'xabarlar', name: 'Xabarlar', colour: 0x3f7ecb, lines: [[[5, 8], [29, 8], [29, 23], [16, 23], [10, 28], [10, 23], [5, 23], [5, 8]], [[11, 13.5], [23, 13.5]], [[11, 18], [19, 18]]], rounds: [], badge: unread, page: letters },
    { id: 'bank', name: 'Bank', colour: 0x6b57b5, lines: [[[5, 13], [17, 6], [29, 13], [5, 13]], [[9, 16.5], [9, 23.5]], [[17, 16.5], [17, 23.5]], [[25, 16.5], [25, 23.5]], [[5, 27.5], [29, 27.5]]], rounds: [], page() { const b = M().extras?.book || []; return { title: som(M().money), note: b.length ? 'Soʻnggi harakatlar' : 'Hali harakat yoʻq. Pul ham, xarajat ham.', rows: paper(b) }; } },
    { id: 'vaqt', name: 'Vaqt', colour: 0xc2573f, lines: [[[17, 9], [17, 17], [22, 20.5]]], rounds: [[17, 17, 12]], page: () => ({ title: 'Vaqt', note: `Hozir ${clock()}. Qachongacha kutamiz?`, rows: TIMES.map(([text, small, to]) => ({ text, small, pick() { const no = blocked(false); if (no) return phone.say(no); going = { to: null, hours: until(game.clock.hour, to), t: 0, moved: false }; phone.close(); } })) }) },
  ];
  return { get still() { return !!going; }, rest() { more.forEach(phone.add); }, post, step(dt) { trip(dt); mail(dt); }, dispose: end };
}
