// Work: driving a taxi. A passenger waits at the kerb, gets in, tells what they think of the driving, pays and leaves a tip. The rules and pay are those of the Windows game (phone/jobs.rs).
// Steps, ring, route and money come from missions/ (missions.work with steps of our own); one ride pays at most the line "taksi" in missions/rewards.json. The courier's job is courier/job.js.
import { CRASHES, FAMOUS, FARES, JOLTS, MARKETS } from './words.js';
import { metres, som, stations } from './apps.js';

const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), rnd = (a, b) => a + Math.random() * (b - a), pick = (l) => l[Math.floor(Math.random() * l.length)], gap = (a, b) => Math.hypot(a.x - b.x, a.z - b.z), five = (v) => Math.max(0, Math.round(v / 500) * 500);
/** A ride: the whole pay, and the tip in it. left: share of the time that was left */
export function fare(far, mood, left, streak) { const road = Math.max(24000, 12000 + far * 17), tip = mood * mood * 14000 + mood * clamp(left, 0, 1) * 8000; return [five(clamp(road * (1 + 0.06 * Math.min(8, streak)) + tip, 25000, 120000)), five(tip)]; }
const MORE = [['Chorsu bozori', 69.2372, 41.3262], ['Hazrati Imom majmuasi', 69.2399, 41.3362], ['Teleminora', 69.2868, 41.3448], ['Milliy bogʻ', 69.2245, 41.3065], ['Milliy stadion', 69.2145, 41.2815], ['Janubiy vokzal', 69.2262, 41.2612], ['Olimpiya stadioni', 69.4255, 41.32]]; // the site's own names on the map: the city is wider here
const QUIT = 'Missiyani toʻxtatdingiz.', CANCEL = 'Buyurtma bekor. Yoʻlovchi piyoda ketdi, sogʻliqqa foydali.';

export function createJobs({ game, phone, edit }) {
  const { city } = game, M = () => game.missions, me = { on: false }, touch = game.touch; let leg = 'seek', t = 0, order = null, streak = 0, count = 0, sum = 0, idle = 0, tries = 0, recent = [], shown = '', ending = false, known = null, lucky = null;
  const seated = () => game.hero?.mode === 'seat' && game.car && !game.car.wrecked, ready = () => seated() && game.hero.seatsOf(game.car).length > 0;
  const total = () => (count ? `Bajarildi: ${count} ta buyurtma, topildi: ${som(sum)}.` : 'Bugun hali hech narsa topilmadi, lekin tajriba oshdi.'), to = (l) => { leg = l; t = 0; };
  const goal = (title, text) => { if (shown === text) return; shown = text; M().kit.show(title, text); }, offer = (o) => { const m = M(); if (o) m.offer = o; else if (m?.offer?.owner === 'taksi') m.offer = null; };
  const tip = (s, secs = 6) => game.say(s, secs);

  function begin() { Object.assign(me, { on: true }); streak = count = sum = idle = tries = 0; order = null; ending = false; shown = ''; to('seek'); M().guide(null); if (!M().extras?.sent?.includes('ish')) edit((x) => { x.sent.push('ish'); }); /* no need to be told of it any more */ M().kit.sound.start(); M().say('Dispetcher', 'Xush kelibsiz! Qoida bitta: yoʻlovchi doim haq. Ikkinchisi: siyosat haqida gaplashmang.', 6); }
  function finish(text, back = true) { me.on = false; offer(null); order = null; const m = M(); if (back && !m.active) { m.kit.show('', ''); if (!game.modes?.match) m.idle(); } if (text) tip(text); }
  function stop() { if (M().active?.id === 'taksi') { ending = true; M().kit.lose(QUIT); } else finish(total()); }
  function reject(said) { offer(null); order = null; streak = 0; to('seek'); if (said) M().say('Dispetcher', said, 6); }

  // ---------- an order whose ends can be reached: one try in a picture, so nothing stands still for it
  function find() {
    const m = M(), c = game.car, p = c.position; known ||= [...MARKETS, ...FAMOUS, ...MORE.map(([n, lo, la]) => [n, ...city.lonLat(lo, la)])].map(([name, x, z]) => ({ name, x, z })); lucky ||= stations(game);
    const a = rnd(0, 6.283), d = rnd(160, 480), k = m.kerb({ x: p.x + Math.sin(a) * d, z: p.z + Math.cos(a) * d }), far = gap(k, p); if (far < 112 || far > 624) return null;
    const there = m.nav.route({ x: p.x, z: p.z, heading: c.heading }, k); if (!there || there.length > far * 2.6 + 250) return null;
    const near = (l) => l.filter((q) => { const e = gap(q, k); return e > 700 && e < 2600; }); let l = near(known); if (!l.length) l = near(lucky); if (!l.length) l = [...known, ...lucky].filter((q) => gap(q, k) > 700).sort((x, y) => gap(x, k) - gap(y, k)).slice(0, 1); const q = pick(l); if (!q) return null; // passengers go to places everybody knows
    const e = m.kerb(q), wide = gap(e, k); if (wide < 490) return null; const w = m.nav.route({ x: k.x, z: k.z, heading: k.heading }, e); if (!w || w.length > wide * 2.2 + 300) return null;
    const f = pick(FARES.filter((o) => !recent.includes(o))); recent = [f, recent[0]]; return { f, from: k, to: e, name: q.name, far: w.length, par: w.seconds * 1.3 + 15 };
  }

  // ---------- the two steps of a ride, run by missions.js
  const near = (p, r) => gap(p, game.player.position) < r, down = (a) => !a.c.alive || a.c.mode === 'ragdoll';
  const fetch_ = { text: '', start(s, st, run) { const k = order.from; st.left = 150; run.bits.push(M().kit.mark({ x: k.x, z: k.z, r: 4.2, blip: '' })); M().guide({ x: k.x, z: k.z }); run.left = null; },
    step(dt, s, st, run) {
      const kit = M().kit, k = order.from, c = game.car, a = order.a; st.left -= dt; kit.clock(st.left < 45 ? st.left : null, st.left < 15); if (st.left <= 0) return kit.lose('Yoʻlovchi kutib charchadi. Endi u ham haydovchi boʻlmoqchi.');
      if (!a) { if (near(k, 130) && city.loaded(k.x, k.z)) { order.a = kit.actor({ look: order.f.who, ...M().stand(k) }); run.people.push(order.a); } return; } if (!a.ok) return;
      if (a.riding) { if (seated()) kit.advance(); return; } if (down(a)) return kit.lose('Yoʻlovchi fikridan qaytdi. Negaligini oʻzingiz koʻrdingiz.');
      if (ready() && Math.abs(c.speed) < 1.5 && gap(a.position, c.position) < 14) { if (!st.b) { st.b = true; a.facing = null; a.board(c); } }
      else { if (st.b) { a.goal = null; st.b = false; } a.facing = game.player.position; if (near(k, 9) && !st.told && Math.abs(c.speed || 0) < 1.5) { st.told = true; tip(!seated() ? 'Mashinaga oʻtiring, yoʻlovchi mashinani kutyapti' : 'Bu mashinada yoʻlovchiga joy yoʻq', 4); } }
    } };
  const carry = { text: '', start(s, st, run) { const k = order.to, o = order; run.bits.push(M().kit.mark({ x: k.x, z: k.z, r: 4.2, color: '#6fd0d6', blip: '' })); M().guide({ x: k.x, z: k.z }); Object.assign(st, { car: game.car, left: o.par, mood: 1, push: 0, warned: 0, said: 0, away: 0, t: 0, v: null, h: game.car.health, on: true }); M().kit.sound.point(); M().say(o.f.name, o.f.hi.replace('{}', o.name), 6); },
    step(dt, s, st) {
      const m = M(), kit = m.kit, o = order, a = o.a, f = o.f, c = st.car, on = seated() && game.car === c; st.t += dt; if (down(a)) return kit.lose('Yoʻlovchi doktorga ketdi. Haydovchini emas, doktorni maqtadi.');
      if (on !== st.on) { st.on = on; kit.show('Taksi', on ? s.text : `**${f.name}** mashinada qoldi. Qaytib oʻtiring`); }
      if (!on) { st.away += dt; st.v = null; kit.count(String(Math.max(0, Math.ceil(40 - st.away)))); if (st.away > 40) { o.voice = f.name; return kit.lose('Haydovchisiz mashina yaxshi, lekin yurmas ekan. Men tushdim.'); } } else { st.away = 0; kit.count(''); }
      const was = st.left; st.left = Math.max(0, st.left - dt); if (st.left < 10 && Math.ceil(was) !== Math.ceil(st.left)) kit.sound.tick(); kit.clock(st.left + (st.left > 0 ? 0.99 : 0), st.left < 15);
      if (on) { // every hard push counts, a crash far more
        const v = c.velocity; let j = st.v ? Math.hypot(v.x - st.v[0], v.z - st.v[1]) / Math.max(dt, 1e-3) : 0; if (st.v) { st.v[0] = v.x; st.v[1] = v.z; } else st.v = [v.x, v.z]; if (j < 60) st.push += (j - st.push) * Math.min(1, dt * 7); const over = st.push - 7, hit = Math.max(0, st.h - c.health) * 0.018; st.h = c.health;
        if (over > 0) st.mood -= over * dt * 0.022; st.mood = Math.max(0, st.mood - hit); if ((hit > 0.03 || over > 1.4) && st.t > st.warned) { st.warned = st.t + 7; m.say(f.name, pick(hit > 0.03 ? CRASHES : JOLTS), 3.5); }
        // a little talk, when there was no reason to complain
        const part = 1 - gap(c.position, o.to) / Math.max(1, gap(o.from, o.to)); if (st.said < 2 && st.t > st.warned && part > [0.25, 0.6][st.said] && st.t > 9 + 9 * st.said) m.say(f.name, f.talk[st.said++], 6);
      }
      kit.bar('Kayfiyat', st.mood); if (!on || gap(c.position, o.to) >= 7 || Math.abs(c.speed) >= 1) return;
      [o.pay, o.tip] = fare(o.far, st.mood, st.left / o.par, streak); o.good = st.mood > 0.45; const q = m.stand(o.to); a.leave(c); a.go(q.x, q.z, 'walk', null, 25); kit.advance();
    } };

  function accept() {
    const o = order, m = M(); offer(null); fetch_.text = `**${o.f.name}** sizni kutyapti, yoniga borib toʻxtang`; carry.text = `**${o.f.name}** manzili: **${o.name}**`; const going = m.work({ id: 'taksi', title: 'Taksi', name: 'Taksi haydovchisi', steps: [fetch_, carry], pay: () => o.pay, job: {
      won(pay) { count++; streak++; sum += pay; shown = ''; to('seek'); m.say(o.f.name, o.good ? o.f.good : o.f.bad, 6); if (o.tip >= 15000) tip(`Choychaqa: ${som(o.tip)}`, 4); order = null; },
      lost(why) { shown = ''; streak = 0; order = null; if (ending) return finish(total()); if (/^Halok/.test(why)) return finish(`Ish toʻxtadi, avval sogʻayib oling. ${total()}`); if (/^Politsiya/.test(why) || game.police?.locked) return finish(`Ish toʻxtadi, hozir politsiya bilan suhbat. ${total()}`); if (game.modes?.match || /^Doʻstlar/.test(why)) return finish('', false); to('seek'); m.say(o.voice || 'Dispetcher', why === QUIT ? CANCEL : why, 6); } } });
    if (going) { me.riding = o; to('run'); } else reject();
  }

  me.step = (dt) => {
    if (me.riding && M().active?.id !== 'taksi') { const a = me.riding.a, c = game.car; me.riding = null; if (a?.riding) a.leave(c); } // whoever still sits there when it is over gets out
    if (!me.on) return; const m = M(), a = m.active; t += dt;
    if (a && a.id !== 'taksi') return finish(`Topshiriq muhimroq. ${total()}`, false); if (game.modes?.match) return finish('', false); if (leg === 'run') return; if (game.police?.locked) return finish(`Ish toʻxtadi, hozir politsiya bilan suhbat. ${total()}`); if (!game.hero?.alive) return finish(`Ish toʻxtadi, avval sogʻayib oling. ${total()}`);
    if (m.debug.talk) { shown = ''; return; }
    if (leg === 'offer') {
      goal('Yangi buyurtma', `**${order.f.name}** ${metres(order.near)} narida, manzil: **${order.name}**. Taxminan ${som(fare(order.far, 0.8, 0.3, streak)[0])}`); offer({ owner: 'taksi', label: touch ? 'Qabul qilish' : 'Qabul qilish<b style="margin-left:14px">X</b>rad etish', f: accept });
      if (t > 15) { tip('Buyurtmani boshqasi oldi. Shahar uxlamaydi.', 3); offer(null); order = null; to('seek'); } return;
    }
    const ok = ready(); idle = ok ? 0 : idle + dt; if (idle > 180) return finish(`Navbat tugadi. ${total()}`); const end = touch ? 'Tugatish: telefonda «Ish»' : 'X: ishni tugatish'; goal('Taksi', ok ? `Buyurtma kutilmoqda. ${end}` : `Mashinaga oʻtiring, chaqiruvlar oʻsha yerda keladi. ${end}`);
    if (!ok || t < 4) return; if (++tries > 12) { tries = 0; t = 2; return; } order = find(); if (order) { tries = 0; order.near = gap(order.from, game.car.position); m.kit.sound.phone(); to('offer'); }
  };
  me.key = (e) => { if (!me.on || e.code !== 'KeyX' || e.repeat || leg === 'run' || M().debug.talk || game.root.querySelector('.ms-big:not([hidden])')) return; if (leg === 'offer') { offer(null); order = null; to('seek'); } else stop(); };

  // ---------- the app
  function courier() {
    const m = M(), c = game.couriers?.job; if (!c) return phone.say('Hozir kuryerlik ishi yoʻq'); if (m.active) return phone.say('Avval topshiriqni bitiring. Ikki ish birga yurmaydi.'); if (game.inMetro) return phone.say('Yer ostida buyurtma yoʻq. Aloqa ham zoʻrgʻa yetyapti.');
    if (seated() && game.car.courier) { phone.close(); return c.start(); } const p = game.player.position, h = [...(c.hubs || [])].filter((q) => q.bike || q.free).sort((x, y) => gap(x, p) - gap(y, p))[0]; if (!h) return phone.say('Hozir boʻsh skuter yoʻq'); m.setMark({ x: h.x, z: h.z }); phone.close(); tip('Kuryer skuteri xaritada belgilandi. Unga oʻtirib, buyurtma oling.', 6);
  }
  function taxi() {
    if (M().active) return phone.say('Avval topshiriqni bitiring. Ikki ish birga yurmaydi.'); if (phone.barred) return phone.say(phone.barred); if (game.inMetro) return phone.say('Yer ostida buyurtma yoʻq. Aloqa ham zoʻrgʻa yetyapti.');
    if (!seated()) return phone.say('Mashinasiz taksi, bu shunchaki piyoda odam. Avval rulga oʻtiring.'); if (!ready()) return phone.say('Bu mashinada yoʻlovchi joyi yoʻq. Tomida oʻtirishga hech kim rozi emas.'); phone.close(); begin();
  }
  phone.add({ id: 'ish', name: 'Ish', colour: 0x2f8f83, lines: [[[6, 12], [28, 12], [28, 27], [6, 27], [6, 12]], [[13, 12], [13, 8], [21, 8], [21, 12]], [[6, 18], [28, 18]]], rounds: [[17, 18, 1.6]],
    page: () => (!me.on ? { title: 'Ish', note: 'Bugun kim boʻlamiz?', rows: [{ text: 'Taksi haydovchisi', small: 'Yoʻlovchilarni manziliga eltasiz. Yumshoq haydasangiz, choychaqa ham bor', right: '25-120 ming', pick: taxi }, { text: 'Kuryer', small: 'Issiq taomni skuterda yetkazasiz. Skuter qayerdaligini xarita koʻrsatadi', right: '10-90 ming', pick: courier }] }
      : { title: 'Taksi haydovchisi', note: `Bajarildi: ${count}, topildi: ${som(sum)}. Ketma-ket: ${streak}`, rows: [{ text: 'Ishni tugatish', small: 'Pul hisobingizda qoladi', pick() { phone.close(); stop(); } }, ...(order ? [{ text: 'Boshqa buyurtma', small: 'Bundan voz kechasiz, ketma-ketlik bonusi yoʻqoladi', pick() { phone.close(); if (leg === 'run') M().kit.lose(QUIT); else reject(CANCEL); } }] : [])] }) });
  me.debug = { find, get order() { return order; }, get leg() { return leg; }, accept }; me.dispose = () => offer(null); return me;
}
