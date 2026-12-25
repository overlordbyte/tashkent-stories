// "Seyf": two teams, raiders blow a safe open with a charge, guards stop them. The rules are in rounds.js; this file is what one player sees and does.
import * as R from './rounds.js';
import { createReferee } from './referee.js';
import { createPlace, createMark } from './place.js';
import { createFight, createTones } from './fight.js';
import { createHud, createShop, clockText, COLOR } from './hud.js';
import { createPlan, createStage } from './stage.js';
const WHY = { boom: 'Seyf ochildi', defuse: 'Zaryad zararsizlantirildi', time: 'Vaqt tugadi', wiped: 'Raqiblar qolmadi' }, REACH = 2.7;

export async function createSeyf(match, { T, game, base, props, maps }) {
  const map = maps.find((m) => m.id === match.options.map) || maps[match.seed % maps.length], hero = game.hero, combat = game.combat, cam = game.camera, tones = createTones(game);
  const hud = createHud({ game, base }), shop = createShop({ hud, combat, gear: R.GEAR, me: () => (ref.self ? { ...ref.self, side: side() } : null), buy: (id) => ref.say({ k: 'buy', id }) });
  const ref = createReferee({ match, rules: R, shop: combat.WEAPONS, make: (players) => R.create({ players, target: match.options.target, map: map.id, now: match.now() }), onEvent, whereIs: (id) => { const p = fight.person(ref.index(id))?.position; return p ? fight.spot(p) : null; } });
  const fight = createFight({ THREE: T, game, match, ref, hud, props, drop: bagged }), side = (i = ref.mine) => (ref.s ? R.side(ref.s, String(i)) : null);
  const start = (team, raid) => { const mates = match.players.filter((p) => p.team === team), n = Math.max(0, mates.findIndex((p) => p.id === match.me)), L = map.starts[team === raid ? 0 : 1], [x, z] = L[n % L.length], c = map.box; return { x, z, heading: Math.atan2((c[0] + c[2]) / 2 - x, (c[1] + c[3]) / 2 - z) }; };
  const myTeam = match.players.find((p) => p.id === match.me)?.team ?? 0; match.freeze(); await match.place(start(myTeam, 0));
  const stage = createStage({ game }), [bx0, bz0, bx1, bz1] = map.box, makePlan = () => createPlan({ x0: bx0, z0: bz0, x1: bx1, z1: bz1, size: 1, solid: (x, z) => !!game.city.collide(x, z, 0.75, 0), from: map.starts.flat() });
  const place = createPlace({ THREE: T, scene: game.scene, city: game.city, props, box: map.box }); place.build(map.cover);
  const safes = map.safes.map(([x, z], i) => { const o = props.get('seyf'), rot = Math.atan2((map.box[0] + map.box[2]) / 2 - x, (map.box[1] + map.box[3]) / 2 - z); o.position.set(x, game.city.heightAt(x, z, 1) || 0, z); o.rotation.y = rot; place.group.add(o); place.add('seyf', x, z, rot); return { o, x, z, rot, door: o.getObjectByName('seyf_eshik'), open: 0, mark: createMark({ THREE: T, scene: game.scene }, 'AB'[i], '#ffc65c') }; });
  const charge = props.get('zaryad'), lamp = []; charge.traverse((q) => { if (q.material?.name === 'chiroq') { q.material = q.material.clone(); lamp.push(q.material); } }); charge.visible = false; game.scene.add(charge);
  fight.park(); await hero.ready; game.clock.hour = 15; game.clock.run(0, true);

  let round = 0, phase = '', hold = null, holding = false, beepT = 0, dmgSent = 0, tab = false, home = null, lastAlive = true, wreck = null, told = false;
  let over = false; const ac = new AbortController(), on = (t, e, f, o) => t.addEventListener(e, f, { signal: ac.signal, ...o }), typing = (e) => /INPUT|TEXTAREA|SELECT/.test(e.target?.tagName) || game.menu?.open;
  on(window, 'keydown', (e) => { if (typing(e)) return; if (e.code === 'KeyB' && !e.repeat) return void store(); if (e.code === 'Tab') { e.preventDefault(); tab = true; } if (e.code === 'KeyF') holding = true; if (shop.open && !e.repeat && shop.key(e.code)) e.stopImmediatePropagation(); }, { capture: true });
  on(window, 'keyup', (e) => { if (e.code === 'Tab') tab = false; if (e.code === 'KeyF') holding = false; }); on(window, 'blur', () => { tab = holding = false; }); on(game.root.querySelector('.tg-view'), 'mousedown', () => { if (fight.watching !== null) fight.next(); });
  if (game.touch) { hud.button('Xarid', store); hud.button('Hisob', () => { tab = !tab; }); const b = hud.button('Ushlab turing', () => {}); b.addEventListener('pointerdown', () => { holding = true; }); for (const t of ['pointerup', 'pointercancel']) b.addEventListener(t, () => { holding = false; }); }
  const canBuy = () => { const s = ref.s; return !!s && hero.alive && (s.phase === 'buy' || (s.phase === 'live' && match.now() < s.until - (R.TIME.live - 15) * 1000)) && home && Math.hypot(hero.position.x - home.x, hero.position.z - home.z) < 14; };
  function store() { if (shop.open) return shop.toggle(false); if (!canBuy()) { hud.say('Xarid yopiq', 'Faqat raund boshida, oʻz joyingizda', 1.6); return tones.no(); } shop.toggle(true); }
  function bagged() { const f = combat.player, L = Object.entries(f.bag).filter(([id]) => R.groupOf(combat.WEAPONS[id]) === 'main' || (id !== 'pistol' && R.groupOf(combat.WEAPONS[id]) === 'pistol')).map(([id, g]) => ({ id, mag: g.mag, spare: g.spare })); return L.slice(0, 2); }
  const has = () => ref.say({ k: 'has', l: Object.keys(combat.player.bag).filter((id) => id !== 'fists').slice(0, 8), vest: Math.round(hero.armor || 0), helmet: !!hero.helmet });
  const label = (i) => (i >= 0 && ref.s?.p[i] ? [ref.names[i], 'c' + (side(i) === R.RAID ? 0 : 1)] : null), color = (i) => COLOR[side(i) === R.RAID ? 0 : 1];

  async function fresh(s) { // a new round
    round = s.round; const p = s.p[ref.mine]; fight.clear(); fight.alive(); hold = null; dmgSent = 0; lastAlive = true; wreck = null; home = start(p.team, s.raid); shop.toggle(false); for (const q of safes) { q.open = 0; q.door && (q.door.rotation.y = 0); } combat.freeze = true;
    match.freeze(false); if (s.round > 1 || !told) { hero.revive(home.x, home.z, home.heading); game.look.yaw = home.heading; game.look.pitch = 0.12; } combat.loadout(p.has); hero.armor = p.vest; hero.helmet = p.helmet; const best = ['main', 'pistol'].map((g) => p.has.find((id) => R.groupOf(combat.WEAPONS[id]) === g)).find(Boolean); if (best) fight.draw(best);
    const me = side(), last = s.score.some((n) => n === s.target - 1); hud.say(s.round === s.target ? 'Tomonlar almashdi' : `${s.round}-raund${last ? ', hal qiluvchi' : ''}`, me === R.RAID ? (s.charge?.by === String(ref.mine) ? 'Zaryad sizda. A yoki B seyfga olib boring' : 'A yoki B seyfni portlatib oching') : 'Ikkala seyfni qoʻriqlang', 4.5); tones.go(); told = true; }

  function onEvent(d, who) {
    const s = ref.s; if (!s) return;
    if (d.k === 'dead') { const w = combat.WEAPONS[d.w]?.name || (d.w === 'zaryad' ? 'portlash' : 'yiqildi'); hud.feed(d.by >= 0 && +d.by !== who ? label(+d.by) : null, `${w}${d.r === 'head' && d.by >= 0 ? ', boshiga' : ''}`, label(who), +d.by === ref.mine || who === ref.mine); if (Number.isInteger(d.n)) d.drop.forEach((q, i) => fight.lay(d.n + i, q, d.at[0] + Math.cos(i * 2.4) * 0.6, d.at[1], d.at[2] + Math.sin(i * 2.4) * 0.6)); }
    else if (d.k === 'buy' && who === ref.mine) { tones.buy(); const f = combat.player, w = combat.WEAPONS[d.id], g = w && R.groupOf(w); if (!w) { const p = s.p[who]; if (d.id !== 'kit') { hero.armor = 100; hero.helmet = p.helmet; } } else { if (g !== 'thrown') for (const id of Object.keys(f.bag)) if (id !== d.id && R.groupOf(combat.WEAPONS[id]) === g) f.take(id); f.give(d.id, null, g === 'thrown' ? 1 : null); if (g !== 'thrown') fight.draw(d.id); } shop.paint(); }
    else if (d.k === 'no' && d.of === 'buy') tones.no();
    else if (d.k === 'grab') { const q = fight.lift(d.n); if (q && who === ref.mine) { tones.take(); const f = combat.player, g = R.groupOf(combat.WEAPONS[q.item.id]); for (const id of Object.keys(f.bag)) if (R.groupOf(combat.WEAPONS[id]) === g) f.take(id); f.give(q.item.id, q.item.spare, q.item.mag); fight.draw(q.item.id); has(); } }
    else if (d.k === 'pick' && side() === R.RAID) hud.say(who === ref.mine ? 'Zaryad sizda' : `Zaryad: ${ref.names[who]}`, '', 2);
    else if (d.k === 'plant') { hud.say('Zaryad oʻrnatildi', `${'AB'[d.safe]} seyf, ${R.TIME.fuse} soniya`, 3); tones.warn(); }
  }
  function boom(q) { // the safe goes up: heard and seen by all, felt by whoever stands close
    const p = new T.Vector3(q.x + Math.sin(q.rot) * 0.8, (q.o.position.y || 0) + 0.5, q.z + Math.cos(q.rot) * 0.8), spec = combat.WEAPONS.frag; for (let i = 0; i < 3; i++) combat.throws?.launch({ by: null, weapon: 'frag', spec, origin: [p.x + (i - 1) * 0.9, p.y + i * 0.4, p.z], velocity: [0, 1, 0], fuse: 0.02 + i * 0.07, ghost: true }); wreck = { q, t: 0 }; const d = Math.hypot(hero.position.x - p.x, hero.position.z - p.z); if (d < 15 && hero.alive) fight.harm(150 * (1 - d / 15) ** 1.2, 'zaryad'); }

  function work(dt, s) { // F held next to the charge or a safe
    const mine = String(ref.mine), sd = side(), p = hero.position, c = s.charge; let job = null, still = hero.mode === 'move' && hero.alive;
    if (still && c && sd === R.RAID && s.phase === 'live' && c.by === mine) { const i = safes.findIndex((q) => Math.hypot(q.x - p.x, q.z - p.z) < REACH); if (i >= 0) job = { id: 'plant' + i, text: 'Zaryad oʻrnatish: ushlab turing', len: R.TIME.plant, done: () => { const q = safes[i]; ref.say({ k: 'plant', safe: i, at: [q.x + Math.sin(q.rot) * 0.78, q.o.position.y + 0.02, q.z + Math.cos(q.rot) * 0.78] }); } }; }
    else if (still && c?.at && sd === R.GUARD && s.phase === 'planted' && Math.hypot(c.at[0] - p.x, c.at[2] - p.z) < REACH) job = { id: 'defuse', text: ref.self.kit ? 'Ajratgich bilan zararsizlantirish' : 'Zararsizlantirish: ushlab turing', len: ref.self.kit ? R.TIME.defuseKit : R.TIME.defuse, done: () => ref.say({ k: 'defuse' }) };
    if (!job) { hold = null; const q = still && s.phase !== 'buy' ? fight.nearest(p) : null; hud.act(q ? `${fight.name(q.item.id)}ni olish` : ''); near = q; return; } near = null;
    if (!holding) { hold = null; hud.act(job.text, 'F'); return; } if (hold?.id !== job.id) hold = { id: job.id, t: 0, x: p.x, z: p.z, hp: hero.health }; if (Math.hypot(p.x - hold.x, p.z - hold.z) > 0.35) { hold = { id: job.id, t: 0, x: p.x, z: p.z }; }
    if (hold.done) return; const was = Math.floor(hold.t * 3); hold.t += dt; if (Math.floor(hold.t * 3) !== was) tones.tick(); hud.act(job.text, 'F', hold.t / job.len); if (hold.t >= job.len) { hold.done = true; job.done(); } }
  let near = null;

  function showCharge(dt, s) {
    const c = s.charge; charge.visible = false; if (!c || s.phase === 'end') return; let p = null; if (c.by !== null && c.by !== undefined) { const q = fight.person(+c.by); if (q && q.alive) { p = q.position; charge.position.set(p.x - Math.sin(q.heading) * 0.24, p.y + 1.2, p.z - Math.cos(q.heading) * 0.24); charge.rotation.set(Math.PI / 2, 0, 0); charge.rotation.order = 'YXZ'; charge.rotation.y = q.heading; } } else if (c.at) { p = c.at; charge.position.set(...c.at); charge.rotation.set(0, c.safe !== null ? safes[c.safe].rot : 0, 0); } if (!p) return; charge.visible = !(wreck && s.last?.why === 'boom');
    if (s.phase === 'planted') { const left = (c.boom - match.now()) / 1000, gap = Math.max(0.12, Math.min(1, left / R.TIME.fuse * 1.1)); if ((beepT -= dt) <= 0) { beepT = gap; tones.beep(charge.position.distanceTo(cam.position)); } for (const m of lamp) m.emissiveIntensity = beepT > gap * 0.6 ? 5 : 0.2; } else for (const m of lamp) m.emissiveIntensity = 0.6;
    if (c.by === null && c.safe === null && c.at && side() === R.RAID && hero.alive && hero.mode === 'move' && s.phase === 'live' && Math.hypot(c.at[0] - hero.position.x, c.at[2] - hero.position.z) < 1.4 && performance.now() - dmgSent > 700) { dmgSent = performance.now(); ref.say({ k: 'pick' }); } }

  function table(s) { if (!tab && s.phase !== 'end') return hud.table(null); const order = myTeam === 0 ? [0, 1] : [1, 0]; hud.table(order.map((t) => ({ title: `${R.teamName(t)} (${R.SIDES[t === s.raid ? 0 : 1]}): ${s.score[t]}`, color: COLOR[t === s.raid ? 0 : 1], head: ['Oʻyinchi', 'Yiqitdi', 'Yordam', 'Yiqildi', 'Zarar', 'Yulduz', ...(t === myTeam ? ['Pul'] : [])], rows: Object.entries(s.p).filter(([, p]) => p.team === t).sort(([, a], [, b]) => b.k - a.k || b.dmg - a.dmg).map(([i, p]) => ({ cells: [ref.names[i] + (p.here ? '' : ' (chiqib ketdi)'), p.k, p.a, p.d, p.dmg, p.mvp, ...(t === myTeam ? [p.money] : [])], me: +i === ref.mine, off: !p.alive })) }))); }

  function step(dt) {
    ref.step(); if (over) return; // the host's own step may have ended the match
    const s = ref.s; hud.step(dt); if (!s) return; if (s.round !== round) fresh(s); const now = match.now(), left = (s.until - now) / 1000, me = ref.self;
    if (s.phase !== phase) { const was = phase; phase = s.phase; if (phase !== 'buy') combat.freeze = false; if (phase === 'live' && was === 'buy') { tones.go(); }
      if (phase === 'over') { shop.toggle(false); const l = s.last; hud.say(`${R.SIDES[l.side]} raundni yutdi`, `${WHY[l.why]}${l.mvp !== null ? `. Raund yulduzi: ${ref.names[l.mvp]}` : ''}`, 5); (l.team === myTeam ? tones.win : tones.lose)(); if (l.why === 'boom') boom(safes[s.charge.safe]); const from = fight.ledger(); if (from) ref.say({ k: 'dmg', from }); if (hero.alive) has(); }
      if (phase === 'end') hud.say(`${R.teamName(s.winner)} gʻolib`, `${s.score[0]} : ${s.score[1]}`, 12); }
    if (phase === 'buy' && home && hero.alive) { const dx = hero.position.x - home.x, dz = hero.position.z - home.z, d = Math.hypot(dx, dz); if (d > 7) { hero.position.x = home.x + dx / d * 7; hero.position.z = home.z + dz / d * 7; } }
    if (shop.open && !canBuy()) shop.toggle(false); if (shop.open) shop.paint(); if (wreck) { wreck.t += dt; if (wreck.q.door) wreck.q.door.rotation.y = -1.83 * Math.min(1, wreck.t * 5); }
    fight.step(dt, cam.position); place.step(cam.position); work(dt, s); showCharge(dt, s); safes.forEach((q, i) => q.mark.at(q.x, q.o.position.y + 2.5, q.z, cam)); table(s);
    const men = (sd) => Object.keys(s.p).filter((i) => side(i) === sd && s.p[i].here).map((i) => s.p[i].alive), t = s.raid; hud.top({ a: { score: s.score[t], men: men(R.RAID) }, b: { score: s.score[1 - t], men: men(R.GUARD) }, time: phase === 'planted' ? 'ZARYAD' : clockText(left), hot: phase === 'planted' || (phase === 'live' && left < 15), note: { buy: 'Tayyorgarlik', live: `${s.round}-raund`, planted: `${'AB'[s.charge?.safe ?? 0]} seyfda`, over: 'Raund tugadi', end: 'Oʻyin tugadi' }[phase] });
    if (me) { hud.info(`${me.money} soʻm`, [...(canBuy() && !shop.open ? [['Xarid', game.touch ? '' : 'B']] : []), ...(s.charge?.by === String(ref.mine) ? [['Zaryad sizda']] : [])]); hud.gear(hero.alive ? [...(hero.armor > 0 ? [['Zirh', Math.round(hero.armor)]] : []), ...(hero.helmet ? [['Dubulgʻa', 'bor']] : []), ...(me.kit ? [['Ajratgich', 'bor']] : [])] : []); }
  }
  const dot = (g, x, y, r, c, t, turn = 0) => { g.save(); g.translate(x, y); g.rotate(turn); x = y = 0; g.beginPath(); g.arc(x, y, r, 0, 7); g.fillStyle = c; g.strokeStyle = '#101318'; g.lineWidth = r * 0.3; g.fill(); g.stroke(); if (t) { g.fillStyle = '#101318'; g.font = `600 ${r * 1.5}px "Oswald",sans-serif`; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillText(t, x, y + r * 0.08); } g.restore(); };
  let plan = null, whole = false; // a player from the other end of the city arrives before the houses here are built: the plan is drawn once more when they stand
  const built = () => { for (let i = 0; i < 9; i++) if (!game.city.loaded(bx0 + (bx1 - bx0) * (i % 3) / 2, bz0 + (bz1 - bz0) * ((i / 3) | 0) / 2)) return false; return true; };
  const draw = (g, X, Y, r, turn = 0) => { const s = ref.s; if (!s) return; if (!whole) { whole = built(); if (whole || !plan) plan = makePlan(); } plan.draw(g, X, Y); const b = map.box; g.strokeStyle = '#ff6a4d'; g.lineWidth = r * 0.3; g.strokeRect(X(b[0]), Y(b[1]), X(b[2]) - X(b[0]), Y(b[3]) - Y(b[1])); safes.forEach((q, i) => dot(g, X(q.x), Y(q.z), r, '#ffc65c', 'AB'[i], turn)); const c = s.charge; if (c && !(c.by !== null && +c.by === ref.mine) && (side() === R.RAID || s.phase === 'planted')) { const p = c.by !== null && c.by !== undefined ? fight.person(+c.by)?.position : c.at && { x: c.at[0], z: c.at[2] }; if (p) dot(g, X(p.x), Y(p.z), r * 0.7, '#ff4b3a'); } };
  return {
    start() { ref.begin(); }, step, message: ref.message, playerLeft: (id) => { ref.left(id); hud.feed(null, 'oʻyindan chiqdi', label(ref.index(id))); }, hostChanged: ref.host, hurt: fight.hurt, down: fight.down,
    allowed: (a, b) => { const s = ref.s; if (!s || s.phase === 'buy' || s.phase === 'end') return false; const x = fight.team(ref.index(a)), y = fight.team(ref.index(b)); return x !== null && x !== y; }, shows: (id) => fight.friend(ref.index(id)),
    camera: fight.camera, get locked() { return shop.open; }, onUse() { if (near) { ref.say({ k: 'grab', n: near.n }); return true; } return !!ref.s; }, useHint: () => '', miniZoom: 9, drawMini: (g, X, Y, k) => draw(g, X, Y, 11 / k, Math.PI - (game.player?.heading ?? hero.heading)), drawMap: (g, X, Y) => draw(g, X, Y, 9), ref, fight, shop, map,
    stop() { over = true; ac.abort(); fight.dispose(); place.dispose(); stage.dispose(); for (const q of safes) q.mark.dispose(); game.scene.remove(charge); for (const m of lamp) m.dispose(); hud.dispose(); },
  };
}
