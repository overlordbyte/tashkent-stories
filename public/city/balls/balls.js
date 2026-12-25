// Two ball games of the yards: five penalties against a keeper, and a minute of throws at a hoop. Free, or for a stake against the record of the yard's own player.
// Plugin of game.js, the same as windows/crates/game/src/balls/. rules.js: how balls fly and what counts; spots.js: where; shapes.js: what is seen; poses.js: how bodies move. Kept in game.missions.extras.balls.
//   game.balls: { open, enter(i), spots }
import { SPOTS, point, pad, solidOf, bareOf } from './spots.js';
import * as R from './rules.js';
import { court, frame, net, rope, ball } from './shapes.js';
import { createPoses, TOUCH, LEAVE, KICK } from './poses.js';
import { createSounds } from './sounds.js';
import { pins, minis } from '../feats/marks.js';
import { createActor } from '../missions/actors.js';
import { PEOPLE } from '../character/roster.js';
import { freshExtras } from '../extras/save.js';

export const credits = [{ title: 'Hovli toʻpi oʻyinlari: darvoza, savat va toʻplar', source: '', author: 'Tashkent Stories', license: 'MIT', licenseUrl: '' }];
const som = (n) => String(Math.round(n)).replace(/\B(?=(\d{3})+$)/g, '\u00a0') + ' soʻm', clamp = (v, a, b) => Math.min(b, Math.max(a, v)), ss = (a, b, v) => { const t = clamp((v - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); }, wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a)), pick = (l) => l[Math.floor(Math.random() * l.length)];
const SEEN = 260, CALL = 60, REACH = 1.4, TITLE = { gate: 'Hovli penaltisi', hoop: 'Hovli basketboli' }, BOY = { gate: 'Darvozabon', hoop: 'Hovli chempioni' };
const GOAL = ['Gol!', 'Toʻrda!', 'Darvozabon hali ham uchyapti', 'Mana bu zarba!'], SAVED = ['Ushladi!', 'Qoʻli uzun ekan', 'Darvozabon uxlamagan'], OVER = ['Osmonga!', 'Toʻp balkonga ketdi', 'Bu regbi emas'], WIDE = ['Yonidan!', 'Toʻp tarvuz sotuvchiga ketdi', 'Darvoza oʻrtada edi'], IRON = ['Toʻsin!', 'Temirga tegdi'];
const HIT = ['Savatda!', 'Shuvillab kirdi', 'Toza!', 'Savat rahmat aytdi'], RIM = ['Halqa tupurdi', 'Sal qoldi', 'Halqa: «Bugun emas»'], AIR = ['Havo olindi', 'Toʻp shamollab keldi', 'Savatni koʻryapsizmi?'];
const WON = { gate: ['Darvozabon qoʻlqopini sotuvga qoʻydi.', 'Mahalla sizni terma jamoaga chaqirmoqchi, lekin forma yoʻq.', 'Qoʻshnilar derazadan bis deyapti.'], hoop: ['Boʻyingiz qancha, deb soʻrashyapti.', 'Bolalar toʻpga imzo soʻrayapti.', 'Savat yangi toʻr soʻradi, eskisi yonib ketdi.'] };
const LOST = { gate: ['Poyabzal aybdor, aniq.', 'Darvozabon choyga taklif qildi, xafa boʻlmang.', 'Mahalla derazalari sizga rahmat aytdi: butun qoldi.'], hoop: ['Halqa kichrayib qolgan, oʻlchab koʻrish kerak.', 'Shamol, quyosh va yana shamol xalaqit berdi.', 'Toʻp dumaloq ekan, buni hisobga olmabsiz.'] };

export async function create({ THREE: T, GLTFLoader, clone, game, base }) {
  const { scene, city, root, camera: cam } = game, here = new URL(base, document.baseURI).href, chars = new URL('../character/', here).href, { createCharacter } = await import(/* webpackIgnore: true */ /* turbopackIgnore: true */ chars + 'character.js');
  const css = document.createElement('link'); css.rel = 'stylesheet'; css.href = new URL('balls.css', here).href; document.head.append(css); const sound = createSounds(game);
  let none = null; const M = () => game.missions, X = () => M()?.extras || (none ??= freshExtras()), kept = () => X().balls || freshExtras().balls, money = () => M()?.money ?? M()?.progress?.().money ?? 0;
  const write = (change, cost = 0) => { const m = M(); if (!m?.setExtras || cost > money()) return false; const x = JSON.parse(JSON.stringify(m.extras || freshExtras())); x.balls ||= freshExtras().balls; change(x.balls, x); m.setExtras(x, cost, !cost); return true; };

  // ---------- what is seen
  for (const s of SPOTS) { city.addModel({ x: s.x, z: s.z, rot: (s.heading * 180) / Math.PI, clear: 1.5, solid: solidOf(s.kind), state: 1 }); city.bare?.push(...bareOf(s)); }
  const paint = new T.MeshStandardMaterial({ vertexColors: true, roughness: 0.9 }), iron = new T.MeshStandardMaterial({ vertexColors: true, roughness: 0.45, metalness: 0.1, side: T.DoubleSide }), skin = new T.MeshStandardMaterial({ vertexColors: true, roughness: 0.55 }), cord = new T.MeshStandardMaterial({ map: rope(T), roughness: 0.9, side: T.DoubleSide, transparent: true, depthWrite: false });
  paint.polygonOffset = true; paint.polygonOffsetFactor = -2; paint.polygonOffsetUnits = -4;
  const shape = {}; for (const k of ['gate', 'hoop']) shape[k] = { court: court(T, k), frame: frame(T, k), net: net(T, k), ball: ball(T, k) };
  function build(kind) { const o = new T.Group(), q = shape[kind], a = new T.Mesh(q.court, paint), b = new T.Mesh(q.frame, iron), c = new T.Mesh(q.net.geometry, cord); a.receiveShadow = b.receiveShadow = b.castShadow = true; c.renderOrder = 1; o.add(a, b, c); return o; }
  const grounds = SPOTS.map((s) => { const o = build(s.kind); o.position.set(s.x, 0, s.z); o.rotation.y = s.heading; o.updateMatrixWorld(true); o.traverse((q) => { q.matrixAutoUpdate = false; }); o.visible = false; scene.add(o); return o; }), marks = SPOTS.map((s) => ({ x: s.x, z: s.z, label: `${TITLE[s.kind]}: ${s.name}`, colour: '#3f8f4e', icon: s.kind === 'gate' ? 'goal' : 'hoop' }));
  const toy = { gate: new T.Mesh(shape.gate.ball, skin), hoop: new T.Mesh(shape.hoop.ball, skin) }; for (const k in toy) { toy[k].castShadow = true; toy[k].visible = false; scene.add(toy[k]); }
  const ring = new T.Mesh(new T.CylinderGeometry(0.95, 0.95, 0.35, 36, 1, true), new T.MeshBasicMaterial({ color: '#ffc65c', transparent: true, opacity: 0.35, side: T.DoubleSide, depthWrite: false, fog: false })), sight = new T.Mesh(new T.RingGeometry(0.15, 0.2, 28), new T.MeshBasicMaterial({ color: '#ffc65c', transparent: true, opacity: 0.95, side: T.DoubleSide, depthTest: false, depthWrite: false, fog: false, toneMapped: false })); ring.visible = sight.visible = false; sight.renderOrder = 5; scene.add(ring, sight);
  { const all = new T.Group(); all.position.y = -500; all.add(build('gate'), new T.Mesh(shape.gate.ball, skin), new T.Mesh(ring.geometry, ring.material), new T.Mesh(sight.geometry, sight.material)); scene.add(all); setTimeout(() => scene.remove(all), 20000); } // their shaders are made with the others, before play
  /** Where a point of the game is in the city */
  const put = (o, s, p) => { const w = point(s, p[0], p[2]); return o.set(w.x, p[1], w.z); };
  /** The net gives way where the ball is: b.net for a gate, for a hoop how long ago it went through */
  let pushed = null; function bulge(kind, hit) {
    if (!hit && pushed !== kind) return; const { geometry: g, rest } = shape[kind].net, a = g.attributes.position; pushed = hit ? kind : null; if (!hit) a.array.set(rest);
    else if (kind === 'gate') { const [x, y, z, k] = hit, back = z < -R.GATE.deep * 0.75, side = Math.abs(x) > R.GATE.half - 0.25; for (let i = 0; i < rest.length; i += 3) { const d = Math.hypot(rest[i] - x, rest[i + 1] - y, rest[i + 2] - z), w = Math.min(0.55, k + 0.06) * Math.exp(-d * d * 1.6); a.array[i] = rest[i] + (side && !back ? Math.sign(x) * w : 0); a.array[i + 1] = rest[i + 1] + (!side && !back ? w : 0); a.array[i + 2] = rest[i + 2] - (back ? w : 0); } }
    else { const t = hit, k = Math.exp(-t * 4.5) * Math.sin(Math.min(1, t * 9) * 1.57); for (let i = 0; i < rest.length; i += 3) { const v = (R.RIM.y - rest[i + 1]) / 0.42, m = 1 + k * 0.5 * v * (1 - v) * 2, sw = k * Math.sin(t * 15) * 0.07 * v * v; a.array[i] = rest[i] * m + sw; a.array[i + 1] = rest[i + 1] + k * Math.cos(t * 13) * 0.09 * v; a.array[i + 2] = R.RIM.a + (rest[i + 2] - R.RIM.a) * m; } }
    a.needsUpdate = true;
  }

  // ---------- the yard's own player: only at the closest ground
  const GROWN = PEOPLE.filter((q) => q.sex === 'm' && q.age >= 20 && q.age < 45 && q.id !== 'person' && !/kiyimi|xalati|Uchuvchi|Ishchi|Oshpaz/.test(q.about)).map((q) => q.id); let man = null;
  const homeOf = (s) => (s.kind === 'gate' ? point(s, 0, 0.35) : point(s, 3.9, 2.6));
  function hire(s) { const at = homeOf(s), a = createActor({ THREE: T, GLTFLoader, clone, scene, city, createCharacter, base: chars, look: GROWN[(s.i * 11 + 4) % GROWN.length], x: at.x, z: at.z, heading: s.kind === 'gate' ? s.heading : s.heading + Math.PI / 2 }); man = { s, a, pose: { ready: 0, sway: 0, dive: null }, laid: null }; a.c.ready?.then(() => { if (man?.a === a) man.laid = createPoses(T, a.c, man.pose); }); }
  function dismiss() { man?.laid?.dispose(); man?.a.dispose(); man = null; }

  // ---------- the card and the lines while playing
  const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text !== undefined) e.textContent = text; return e; }, ui = el('section', 'bl'), card = el('div', 'bl-card'), top = el('div', 'bl-top'), shout = el('p', 'bl-say'), low = el('div', 'bl-low'), bar = el('div', 'bl-bar'), help = el('p', 'bl-help'), from = el('div', 'bl-from'), push = el('button', 'bl-hold main', 'Bosib turing'), quit = el('button', 'bl-quit', 'Ketish'); ui.hidden = true; ui.setAttribute('role', 'dialog'); shout.setAttribute('role', 'status'); for (const b of [push, quit]) b.type = 'button';
  const zone = el('u'), fill = el('i'); bar.append(zone, fill); low.append(from, bar, push, help); ui.append(top, shout, low, card, quit); root.append(ui); push.hidden = quit.hidden = !game.touch;
  R.FROM.forEach((f, i) => { const b = el('button', '', `${game.touch ? '' : `${i + 1}. `}${f.name}: ${f.pay} ochko`); b.type = 'button'; b.addEventListener('click', () => { step_(i); b.blur(); }); from.append(b); });
  const dots = el('div', 'bl-dots'), score = el('b'), time = el('b', 'bl-time'), small = el('small'); top.append(dots, score, time, small); for (let i = 0; i < R.SHOTS; i++) dots.append(el('i'));
  let shoutT = 0; const cry = (a, b = '', t = 1.5) => { shout.replaceChildren(a); if (b) shout.append(el('small', '', b)); shout.classList.add('on'); shoutT = t; };
  function paper(rows, buttons) { card.replaceChildren(...rows.map(([tag, cls, text]) => el(tag, cls, text))); const f = el('footer'); for (const [text, act, cls = '', off = false] of buttons) { const b = el('button', cls, text); b.type = 'button'; b.disabled = off; b.addEventListener('click', act); f.append(b); } card.append(f); card.hidden = false; f.querySelector('.main:not(:disabled),button:not(:disabled)')?.focus({ preventScroll: true }); }
  const record = (kind) => (kind === 'gate' ? R.recordGate(kept().gate.level) : R.recordHoop(kept().hoop.level)), unit = (kind, n) => (kind === 'gate' ? `${n} gol` : `${n} ochko`);

  // ---------- begin and end
  let open = null, near = null, close = null, clock = 0, beat = 0, sayT = 0, view0 = null; const eye = { from: new T.Vector3(), turn: new T.Quaternion(), t: 9, p: new T.Vector3(), to: new T.Vector3(), l: new T.Vector3() };
  const others = () => game.plugins.some((p) => p !== me && (p.canTravel?.() === false || p.locked)), standing = () => { const h = game.hero; return !!h?.alive && h.mode === 'move' && game.started && !game.inMetro && !game.below; };
  const why = () => (game.modes?.match ? 'Hozir doʻstlar bilan oʻyin ketyapti' : M()?.active || M()?.canTravel?.() === false ? 'Avval missiyani tugating' : game.police?.stars > 0 || game.police?.locked ? 'Politsiya tomosha qilishini xohlamaysiz' : game.phone?.job || others() ? 'Avval ishni tugating, keyin toʻp' : null);
  function enter(s) {
    if (!s || open || !standing()) return; const no = why(); if (no) { if (sayT <= 0) { game.say(no, 3.5); sayT = 1; } return sound('no'); } if (!M()?.setExtras || man?.s !== s || !man.a.ok || !man.laid) return;
    const f = game.combat?.controls, arm = f?.armed ? f.fighter.id : null; if (arm) f.pick(arm); game.phone?.close?.(); game.menu?.close(); for (const k in game.keys) game.keys[k] = 0; game.free?.(); if (document.pointerLockElement) document.exitPointerLock();
    const h = game.hero; open = { s, kind: s.kind, phase: 'choose', t: 0, arm, h, pose: { kick: null, throws: null, hold: 0, load: 0 }, stake: 0, held: null, keys: 0, away: 0, lead: { x: 0, z: 0, gait: 'run', face: null }, at: 0, ball: null, off: null, spin: 0 }; open.laid = createPoses(T, h, open.pose);
    offer(null); ring.visible = false; root.classList.add('tg-garage-on', 'pl-on'); ui.hidden = false; eye.t = 0; eye.from.copy(cam.position); eye.turn.copy(cam.quaternion); choose(); aimEye();
  }
  function choose() {
    const o = open, b = kept(), k = b[o.kind], rest = R.left(b, X().clock || 0); o.phase = 'choose'; top.hidden = low.hidden = true; ui.classList.remove('aims'); ui.setAttribute('aria-label', TITLE[o.kind]);
    paper([['h2', '', TITLE[o.kind]], ['p', '', o.kind === 'gate' ? 'Besh zarba. Darvozabon qaysi yonga ogʻsa, oʻsha yonga uchadi: qarab turing.' : 'Bir daqiqa. Uzoqdan uch ochko, ketma-ket uchinchisidan boshlab ikki baravar.'], ['p', '', `${BOY[o.kind]} natijasi: ${unit(o.kind, record(o.kind))}. Sizning eng yaxshingiz: ${k.best ? unit(o.kind, k.best) : 'hali yoʻq'}`], ['p', 'dim', `Koʻproq qilsangiz, garov ikki baravar qaytadi. Bugun yana ${som(rest)} tikish mumkin.`]],
      [...R.STAKES.map((n) => [n ? som(n) : 'Bepul', () => begin(n), n ? '' : 'main', n > rest || n > money()]), ['Ketish', () => leave()]]);
  }
  function begin(stake) {
    const o = open; if (!o || o.phase !== 'choose') return; const day = Math.floor((X().clock || 0) / R.DAY); if (stake) { if (stake > R.left(kept(), X().clock || 0) || !write((b) => { if (b.day !== day) { b.day = day; b.put = 0; } b.put += stake; }, stake)) return sound('no'); game.phone?.book?.('Toʻp garovi', -stake); sound('cash'); }
    Object.assign(o, { stake, record: record(o.kind), level: kept()[o.kind].level, shots: [], score: 0, run: 0, left: R.MINUTE, aim: [0, 1.1], phase: 'walk', t: 0, at: 0, roll: R.dice((Math.random() * 4e9) >>> 0), result: null, ball: null, held: null, flying: [] }); card.hidden = true; top.hidden = false; document.activeElement?.blur?.(); toy[o.kind].visible = true; o.pose.kick = o.pose.throws = null; o.pose.hold = 0; shout.classList.toggle('lower', o.kind === 'hoop');
    if (o.kind === 'gate') { set([0, R.BALL, R.MARK]); lay(); } else { hand(false); } ui.classList.toggle('aims', o.kind === 'gate'); tally();
  }
  /** The weapon comes back into the hand, for somebody who was knocked over once they stand again */
  let arms = null; function again(dt) { if (!arms) return; const f = game.combat?.controls; if (!game.hero.alive || !f || f.armed || (arms.t -= dt) < 0) arms = null; else if (game.hero.mode === 'move') { f.pick(arms.id, true); arms = null; } }
  /** Ends the game. why: what is said about a stake that is lost */
  function leave(why = null, quiet = false) {
    const o = open; if (!o) return; const playing = !['choose', 'end'].includes(o.phase); open = null; o.laid.dispose(); sight.visible = false; for (const k in toy) { scene.add(toy[k]); toy[k].visible = false; } bulge(o.kind, null); if (man) Object.assign(man.pose, { ready: 0, sway: 0, dive: null });
    ui.hidden = true; shout.classList.remove('on'); root.classList.remove('tg-garage-on', 'pl-on'); if (view0) { cam.fov = view0; cam.updateProjectionMatrix(); view0 = null; } if (game.look) { game.look.yaw = o.s.heading + Math.PI; game.look.pitch = 0.16; } for (const k in game.keys) game.keys[k] = 0;
    arms = o.arm && game.hero.alive ? { id: o.arm, t: 8 } : null; again(0); if (playing && !quiet) game.say(why || (o.stake ? `Oʻyin tashlab ketildi, ${som(o.stake)} hovlida qoldi` : 'Oʻyin tashlab ketildi'), 4); root.querySelector('.tg-view')?.focus();
  }
  function finish() {
    const o = open, k = o.kind, n = o.score, won = n > o.record, old = kept()[k], best = n > old.best; o.phase = 'end'; o.t = 0; o.held = null; sight.visible = false; low.hidden = true; ui.classList.remove('aims'); o.pose.hold = 0; o.lead.face = null;
    write((b) => { b[k].best = Math.max(b[k].best, n); b[k].level = clamp(b[k].level + (won ? 1 : -1), 0, 6); }); if (won && o.stake) { M().earn('toplar', o.stake * 2); sound('cash'); } if (!won && man?.a.ok && k === 'gate') man.pose.sway = 0; sound('whistle'); if (won) sound('cheer'); else sound('aw');
    paper([['h2', '', won ? 'Yutdingiz!' : 'Bu safar emas'], ['p', 'big', k === 'gate' ? `${n} / ${R.SHOTS}` : `${n} ochko`], ['p', '', `${BOY[k]} natijasi: ${unit(k, o.record)}${best ? '. Bu sizning yangi rekordingiz!' : ''}`], ...(o.stake ? [['p', won ? 'good' : 'bad', won ? `+${som(o.stake * 2)}` : `Garov ketdi: ${som(o.stake)}`]] : []), ['p', 'dim', pick((won ? WON : LOST)[k])]], [['Yana', () => choose(), 'main'], ['Ketish', () => leave()]]);
  }

  // ---------- the ball
  const place = new T.Vector3(), axis = new T.Vector3(), turn = new T.Quaternion(); let acc = 0;
  /** Shows the ball there; it rolls over the way it has gone */
  function set(p, spin = null) { const o = open, b = toy[o.kind], q = o.shown; put(place, o.s, p); if (o.off) place.addScaledVector(o.off.d, 1 - ss(0, 0.22, o.off.t)); b.position.copy(place); if (q) { const dx = p[0] - q[0], dz = p[2] - q[2], l = Math.hypot(dx, dz); if (l > 1e-4) { axis.set(dz / l, 0, -dx / l).applyAxisAngle(axis.up ||= new T.Vector3(0, 1, 0), o.s.heading); b.quaternion.premultiply(turn.setFromAxisAngle(axis, spin ?? Math.min(0.35, l / (o.kind === 'gate' ? R.BALL : R.HBALL)))); } } o.shown = [...p]; }
  /** Into the hands, or out of them */
  function hand(on) { const o = open, b = toy.hoop, lean = o.h.object.children[0]; if (on && b.parent !== lean) { lean.add(b); o.pose.prop = b; } else if (!on && b.parent !== scene) { scene.attach(b); o.pose.prop = null; b.scale.setScalar(1); } }
  const hard = (v) => clamp(v / 9, 0.15, 1);

  // ---------- the hero goes where the game wants him. True when he is there
  function go(side, ahead, face) {
    const o = open, p = o.h.position, w = point(o.s, side, ahead), dx = w.x - p.x, dz = w.z - p.z, d = Math.hypot(dx, dz), l = o.lead; if (d > 0.3) { const m = Math.min(1, 0.35 + d * 0.5); l.x = (dx / d) * m; l.z = (dz / d) * m; l.gait = d > 1.3 ? 'run' : 'walk'; l.face = null; return false; }
    l.x = l.z = 0; l.face = face; if (o.h.speed < 0.6 && d > 0.004) { const k = Math.min(1, (o.dt * 0.7) / d); p.x += dx * k; p.z += dz * k; } return d < 0.03 && Math.abs(wrap(face - o.h.heading)) < 0.07 && o.h.speed < 0.3;
  }
  const facing = (s, side, ahead, ts, ta) => { const a = point(s, side, ahead), b = point(s, ts, ta); return Math.atan2(b.x - a.x, b.z - a.z); };

  // ---------- penalties
  const STAND = [-0.13, R.MARK + 0.95];
  function lay() { const o = open; o.lean = { side: [-1, -1, -1, 0, 1, 1, 1][Math.floor(o.roll() * 7)], from: 0.12 + o.roll() * 0.4 }; o.guess = null; o.ball = null; o.off = null; o.held = null; o.shot = null; }
  function gate(dt) {
    const o = open, m = man, K = R.keeper(o.level), P = m.pose, face = o.s.heading + Math.PI; P.ready = Math.min(1, P.ready + dt * 2.5);
    if (o.phase === 'walk') { if (go(...STAND, face) || o.t > 6) { if (o.t > 6) still(...STAND, face); o.phase = 'aim'; o.t = 0; low.hidden = false; from.hidden = true; zone.className = 'hot'; zone.style.cssText = `left:${R.HOT * 100}%;right:0`; if (!o.shots.length) { cry('Boshladik!', 'Nishonni tanlang, bosib turing, qoʻyib yuboring', 2.4); sound('whistle'); } teach(); } }
    if (o.phase === 'aim') {
      go(...STAND, face); const k = game.keys, v = 2.4 * dt; o.aim[0] = clamp(o.aim[0] + ((o.keysX || 0) * v), -R.AIM[0], R.AIM[0]); o.aim[1] = clamp(o.aim[1] + ((o.keysY || 0) * v), R.AIM[1], R.AIM[2]); void k; put(sight.position, o.s, [o.aim[0], o.aim[1], 0.08]); sight.rotation.y = o.s.heading; sight.visible = true;
      let want = 0; if (o.held !== null) { o.held += dt; const t = o.held - o.lean.from; if (t > 0 && t < K.lean) want = o.lean.side; } P.sway += (want - P.sway) * (1 - Math.exp(-dt * 9)); meter(o.held === null ? 0 : R.power(o.held, R.FILL));
    }
    if (o.phase === 'kick') { o.pose.kick += dt; if (o.pose.kick >= TOUCH && !o.ball) { o.ball = R.shoot(o.aim, o.power); o.guess = R.guess(o.level, o.lean.side, o.aim, o.roll); sound('kick', 0.5 + o.power * 0.6); acc = 0; } }
    if (o.pose.kick !== null && o.phase !== 'kick' && (o.pose.kick += dt) > KICK.at(-1)[0]) o.pose.kick = null;
    if (o.ball) { const b = o.ball; if (o.back === undefined || o.phase === 'kick') { acc += dt; while (acc >= R.STEP) { acc -= R.STEP; const v = Math.hypot(...b.v), what = R.roll(b, o.guess, o.level); if (what) { sound(what, what === 'ground' ? hard(v) * 0.6 : hard(v)); if (what === 'post') o.iron = true; } } set(b.p); bulge('gate', b.net?.[3] > 0.002 || b.state === 'goal' ? b.net || null : null); }
      const u = R.leap(o.level, b.t), g = o.guess; P.sway += (0 - P.sway) * (1 - Math.exp(-dt * 8)); if (b.t > K.quick) { const over = Math.max(0, b.t - K.quick - K.dive), up = Math.max(0, over - 0.75); P.dive ||= { ...g, u: 0, down: 0, back: 0, shift: 0 }; P.dive.u = u; P.dive.down = over; P.dive.back = Math.min(1, up / 0.75); if (up > 0 && !P.dive.shift && g.side) { const by = g.side * g.far * 0.42, w = point(o.s, by, 0), c = m.a.c.position; P.dive.shift = by; c.x += w.x - o.s.x; c.z += w.z - o.s.z; } } 
      if (b.state !== 'fly' && !o.shot) { const goal = b.state === 'goal'; o.shot = b.state; o.shots.push(goal); o.score += goal ? 1 : 0; o.phase = 'after'; o.t = 0; tally(); cry(pick(goal ? GOAL : b.state === 'saved' ? SAVED : o.iron ? IRON : b.p[1] > R.GATE.high ? OVER : WIDE)); sound(goal ? 'cheer' : 'aw', goal ? 0.7 : 0.6); o.iron = false; }
    }
    if (o.phase === 'after') { low.hidden = true; if (o.t > 2.1 && P.dive?.shift && !o.home) { o.home = true; const h = homeOf(o.s); m.a.go(h.x, h.z, 'walk', null, 3); } if (o.t > (P.dive ? 2.3 : 1.5)) { P.dive = null; if (o.shots.length >= R.SHOTS || o.score > o.record + 9) { m.a.goal || finish(); } else { o.phase = 'bring'; o.t = 0; o.back = [...o.ball.p]; o.home = false; } } }
    if (o.phase === 'bring') { // the ball comes back along the ground
      const u = ss(0, 0.85, o.t), a = o.back, near_ = Math.abs(a[0]) < 6 && Math.abs(a[2]) < 14 ? a : [clamp(a[0], -4, 4), 0, -1]; set([near_[0] * (1 - u), R.BALL + Math.abs(Math.sin(u * 9)) * 0.12 * (1 - u), near_[2] + (R.MARK - near_[2]) * u]); bulge('gate', null); if (o.t > 0.85 && !m.a.goal) { delete o.back; o.back = undefined; lay(); o.phase = 'walk'; o.t = 0; }
    }
  }
  function still(side, ahead, face) { const h = open.h, w = point(open.s, side, ahead), was = h.health; h.revive(w.x, w.z, face); h.health = was; }

  // ---------- the hoop
  const faceOf = (n) => { const f = R.FROM[n].at; return facing(open.s, f[0], f[1], 0, R.RIM.a); };
  /** To another place to throw from */
  function step_(n) { const o = open; if (!o || o.kind !== 'hoop' || !['walk', 'ready', 'load'].includes(o.phase) || o.phase === 'load' || n === o.at) return; o.at = clamp(n, 0, 2); if (o.phase === 'ready') o.phase = 'walk'; spots(); }
  const spots = () => { const o = open; [...from.children].forEach((b, i) => { b.classList.toggle('on', i === o.at); b.setAttribute('aria-pressed', i === o.at); }); zone.className = ''; const r = R.right(o.at) * 100; zone.style.cssText = `left:${r - 4.5}%;width:9%`; };
  function hoop(dt) {
    const o = open, f = R.FROM[o.at], started = o.begun; if (started && o.left > 0) { const was = Math.ceil(o.left); o.left = Math.max(0, o.left - dt); const now = Math.ceil(o.left); if (now !== was) { clockLine(); if (now <= 5 && now > 0) sound('tick'); } }
    if (o.phase === 'walk') { const there = go(...f.at, faceOf(o.at)); if (there || o.t > 8) { if (!there) still(...f.at, faceOf(o.at)); if (!o.begun) { o.begun = true; o.has = true; hand(true); o.phase = 'ready'; low.hidden = false; from.hidden = false; spots(); teach(); cry('Boshladik!', 'Bosib turing, yashil joyda qoʻyib yuboring', 2.2); sound('whistle'); } else o.phase = 'ready'; } }
    if (o.phase === 'ready' || o.phase === 'load') go(...f.at, faceOf(o.at)); if (o.phase === 'load') { o.held += dt; meter(R.power(o.held, R.fills(o.run))); } else meter(0);
    o.pose.load += ((o.phase === 'load' ? 1 : 0) - o.pose.load) * (1 - Math.exp(-dt * 9)); const wants = o.has || o.pose.throws !== null || o.catch ? 1 : 0; o.pose.hold = clamp(o.pose.hold + (wants ? dt * 4 : -dt * 3), 0, 1);
    if (o.phase === 'throw') { o.pose.throws += dt; if (o.has && o.pose.throws >= LEAVE) { o.has = false; hand(false); o.ball = R.toss(o.at, o.power); const b = toy.hoop.position.clone(); o.off = { d: b.sub(put(place, o.s, o.ball.p)), t: 0 }; o.shown = null; o.from = o.at; o.iron = false; acc = 0; } if (o.pose.throws > 0.8) { o.pose.throws = null; o.phase = 'walk'; o.t = 0; } }
    if (o.off && (o.off.t += dt) > 0.3) o.off = null;
    if (o.ball) { const b = o.ball; acc += dt; while (acc >= R.STEP) { acc -= R.STEP; const v = Math.hypot(...b.v), what = R.drop(b); if (what === 'hit') { sound('net'); o.run++; const n = R.points(o.from, o.run); o.score += n; tally(); cry(pick(HIT), `+${n}${o.run >= 3 ? `, ketma-ket ${o.run} ta: ikki baravar` : ''}`, 1.1); if (o.run >= 3) sound('cheer', 0.55); } else if (what) { sound(what, what === 'ground' ? hard(v) * 0.8 : hard(v) * 1.1); if (what === 'rim') o.iron = true; } }
      if (b.state === 'out' && !b.told) { b.told = true; o.run = 0; tally(); cry(pick(o.iron ? RIM : AIR), '', 0.9); } set(b.p, -Math.min(0.3, dt * 9)); bulge('hoop', b.through >= 0 && b.through < 1.4 ? b.through + (b.net = (b.net || 0) + (b.p[1] < R.RIM.y - 0.45 ? dt : 0)) : null);
      if (b.state !== 'fly' && (b.p[1] < 0.2 || b.p[1] < 1.4 && b.state === 'hit')) { o.ball = null; if (o.left > 0) o.catch = { t: 0, a: [...b.p] }; } }
    else if (pushed === 'hoop') bulge('hoop', null);
    if (o.catch) { // passed back in a high arc into the hands
      const c = o.catch, len = 0.62; c.t += dt; const u = Math.min(1, c.t / len), w = o.laid.held(axis.at ||= new T.Vector3()), p = put(place, o.s, c.a); p.lerp(w, u); p.y += Math.sin(u * Math.PI) * 1.1; toy.hoop.position.copy(p); if (u >= 1) { o.catch = null; o.has = true; hand(true); sound('ground', 0.25); }
    }
    if (o.left <= 0 && !o.ball && o.phase !== 'throw') { if (o.phase === 'load') { o.held = null; } hand(false); o.has = false; toy.hoop.visible = false; o.catch = null; finish(); }
  }

  // ---------- holding and letting go
  function hold() { const o = open; if (!o) return; if (o.kind === 'gate' && o.phase === 'aim' && o.held === null) o.held = 0; else if (o.kind === 'hoop' && o.phase === 'ready' && o.has && o.left > 0 && o.pose.hold > 0.7) { o.phase = 'load'; o.held = 0; } }
  function loose() { const o = open; if (!o || o.held === null) return; const t = o.held; o.held = null; if (o.kind === 'gate' && o.phase === 'aim') { if (t < 0.09) return; o.power = R.power(t, R.FILL); o.phase = 'kick'; o.pose.kick = 0; o.ball = null; o.back = undefined; sight.visible = false; low.hidden = true; } else if (o.phase === 'load') { if (t < 0.09) { o.phase = 'ready'; return; } o.power = R.power(t, R.fills(o.run)); o.phase = 'throw'; o.pose.throws = 0; } }
  const meter = (p) => { fill.style.transform = `scaleX(${p.toFixed(3)})`; };
  function tally() { const o = open, g = o.kind === 'gate'; dots.hidden = !g; if (g) [...dots.children].forEach((d, i) => { d.className = o.shots[i] === undefined ? '' : o.shots[i] ? 'goal' : 'miss'; }); time.hidden = g; score.textContent = `${o.score}`; small.textContent = `${BOY[o.kind]}: ${unit(o.kind, o.record)}${o.stake ? `. Garov: ${som(o.stake)}` : ''}${!g && o.run > 1 ? `. Ketma-ket: ${o.run}` : ''}`; if (!g) clockLine(); }
  function clockLine() { const o = open, s = Math.ceil(o.left); time.textContent = s === 60 ? '1:00' : `0:${String(s).padStart(2, '0')}`; time.classList.toggle('low', s <= 10); }
  function teach() { const g = open.kind === 'gate'; help.innerHTML = game.touch ? (g ? 'Darvozaga bosib nishon tanlang' : 'Yashil joyda qoʻyib yuboring') : g ? '<b>Sichqoncha</b>nishon <b>Bosib turish</b>kuch <b>Esc</b>ketish' : '<b>Bosib turish</b>kuch <b>1 2 3</b>joy <b>Esc</b>ketish'; }

  // ---------- the camera stands behind the player and does not move, only from place to place
  function aimEye() { const o = open, e = eye; if (o.kind === 'gate') { put(e.p, o.s, [1.25, 2.15, R.MARK + 4.8]); put(e.l, o.s, [0.1, 0, 0]); } else { const f = R.FROM[o.at || 0].at, dx = f[0], dz = f[1] - R.RIM.a, l = Math.hypot(dx, dz), x = dx / l, z = dz / l; put(e.p, o.s, [f[0] + x * 3 + z * 0.95, 2.05, f[1] + z * 3 - x * 0.95]); put(e.l, o.s, [0, 2.35, R.RIM.a]); } }
  const want = new T.Quaternion(), M4 = new T.Matrix4(), UP = new T.Vector3(0, 1, 0), now = { p: new T.Vector3(), l: new T.Vector3(), on: false };
  function camera(dt) {
    if (!open) { now.on = false; return false; } aimEye(); const k = 1 - Math.exp(-dt * 4.5); if (!now.on) { now.on = true; now.p.copy(eye.p); now.l.copy(eye.l); } else { now.p.lerp(eye.p, k); now.l.lerp(eye.l, k); if (now.p.distanceToSquared(eye.p) < 1e-6) { now.p.copy(eye.p); now.l.copy(eye.l); } }
    eye.t += dt; const u = ss(0, 0.9, eye.t); want.setFromRotationMatrix(M4.lookAt(now.p, now.l, UP)); cam.position.lerpVectors(eye.from, now.p, u); cam.quaternion.slerpQuaternions(eye.turn, want, u);
    const fov = Math.max(46, (2 * Math.atan(Math.tan(0.36) / cam.aspect) * 180) / Math.PI); if (Math.abs(cam.fov - fov) > 0.01) { view0 ??= cam.fov; cam.fov = fov; cam.updateProjectionMatrix(); } return true;
  }
  const ray = new T.Raycaster(), spot = new T.Vector2(), plane = new T.Plane(), hitAt = new T.Vector3();
  function point_(e) { const o = open; if (!o || o.kind !== 'gate' || o.phase === 'end' || o.phase === 'choose') return; const b = root.getBoundingClientRect(); spot.set(((e.clientX - b.left) / b.width) * 2 - 1, 1 - ((e.clientY - b.top) / b.height) * 2); cam.updateMatrixWorld(); ray.setFromCamera(spot, cam); const a = Math.sin(o.s.heading), c = Math.cos(o.s.heading); plane.normal.set(a, 0, c); plane.constant = -(o.s.x * a + o.s.z * c); if (!ray.ray.intersectPlane(plane, hitAt)) return; const dx = hitAt.x - o.s.x, dz = hitAt.z - o.s.z; o.aim[0] = clamp(dx * c - dz * a, -R.AIM[0], R.AIM[0]); o.aim[1] = clamp(hitAt.y, R.AIM[1], R.AIM[2]); }

  // ---------- keys, mouse, fingers
  const ac = new AbortController(), listen = (t, e, f, o) => t.addEventListener(e, f, { signal: ac.signal, ...o }), WAY = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] }, down = new Set(), arrows = () => { if (!open) return; open.keysX = open.keysY = 0; for (const k of down) if (WAY[k]) { open.keysX += WAY[k][0]; open.keysY += WAY[k][1]; } };
  listen(window, 'keydown', (e) => {
    if (!open) return; e.stopImmediatePropagation(); if (e.ctrlKey || e.metaKey || e.altKey) return; const o = open, c = e.code; if (c === 'Escape') { e.preventDefault(); if (!e.repeat) leave(); return; }
    if (!card.hidden) { const all = [...card.querySelectorAll('button:not(:disabled)')], i = all.indexOf(document.activeElement), go_ = (k) => { e.preventDefault(); all[(k + all.length) % all.length]?.focus(); }; if (c === 'ArrowRight' || c === 'ArrowDown') go_(i + 1); else if (c === 'ArrowLeft' || c === 'ArrowUp') go_(i < 0 ? 0 : i - 1); else if (c === 'Tab') go_(i + (e.shiftKey ? -1 : 1)); else if (c === 'KeyX') leave(); else if ((c === 'Enter' || c === 'Space') && e.repeat) e.preventDefault(); return; }
    e.preventDefault(); if (e.repeat) return; if (c === 'KeyW' || c === 'KeyS') o.keys = c; if (c === 'Space' || c === 'Enter' || c === 'KeyE') return hold(); if (o.kind === 'hoop') { const n = /^(?:Digit|Numpad)([1-3])$/.exec(c); if (n) step_(+n[1] - 1); else if (c === 'ArrowLeft' || c === 'KeyA') step_(Math.max(0, o.at - 1)); else if (c === 'ArrowRight' || c === 'KeyD') step_(Math.min(2, o.at + 1)); } else if (WAY[c]) { down.add(c); arrows(); }
  }, { capture: true });
  listen(window, 'keyup', (e) => { if (!open) return; e.stopImmediatePropagation(); for (const k in game.keys) game.keys[k] = 0; const c = e.code; down.delete(c); arrows(); if (c === open.keys) open.keys = 0; if (c === 'Space' || c === 'Enter' || c === 'KeyE') loose(); }, { capture: true });
  listen(window, 'blur', () => { down.clear(); arrows(); if (open) { open.keys = 0; open.held = null; if (open.phase === 'load') open.phase = 'ready'; } });
  listen(ui, 'pointermove', (e) => { if (!e.target.closest?.('button')) point_(e); }); listen(ui, 'pointerdown', (e) => { if (!open || e.target.closest('button,.bl-card')) return; e.preventDefault(); point_(e); if (e.pointerType !== 'touch' && e.button === 0) { ui.setPointerCapture(e.pointerId); hold(); } }); listen(ui, 'pointerup', (e) => { if (e.pointerType !== 'touch') loose(); });
  listen(push, 'pointerdown', (e) => { e.preventDefault(); push.setPointerCapture(e.pointerId); hold(); }); for (const t of ['pointerup', 'pointercancel']) listen(push, t, () => loose()); listen(quit, 'click', () => leave()); listen(ui, 'contextmenu', (e) => e.preventDefault());

  // ---------- the ring
  function offer(s) { const m = M(); if (!m) return; if (s) { const b = kept()[s.kind], label = `${s.kind === 'gate' ? 'Penalti tepish' : 'Savatga toʻp otish'}${b.best ? `. Rekordingiz: ${unit(s.kind, b.best)}` : ''}`; if (!m.offer || (m.offer.owner === 'balls' && m.offer.label !== label)) m.offer = { owner: 'balls', label, f: () => enter(s) }; } else if (m.offer?.owner === 'balls') m.offer = null; }
  function around() { // about four times a second
    const m = game.player.position, up = m.y > -1 && !game.below, match = !!game.modes?.match; close = null; let d0 = 90; SPOTS.forEach((s, i) => { const d = Math.hypot(s.x - m.x, s.z - m.z); grounds[i].visible = d < SEEN; if (d < d0 && up) { d0 = d; close = s; } }); if (man && (man.s !== close || d0 > CALL + 15 || match)) { if (!open) dismiss(); } if (!man && close && d0 < CALL && !match && city.loaded(close.x, close.z)) hire(close);
    ring.visible = !!close && !open && !M()?.active && !match; if (ring.visible) { const p = pad(close); ring.position.set(p.x, 0.2, p.z); }
  }

  const me = {
    credits, camera, spots: SPOTS, enter: (i) => enter(SPOTS[i]), leave, get open() { return open; }, get locked() { return !!open; }, get lead() { return open?.lead; }, canTravel: () => !open, get man() { return man; }, hold, loose,
    step(dt) {
      clock += dt; if (!game.started) return; if (arms && !open) again(dt); if (sayT > 0) sayT -= dt; if (shoutT > 0 && (shoutT -= dt) <= 0) shout.classList.remove('on'); const p = game.player.position;
      if (open) { const o = open, h = o.h; o.dt = dt; o.t += dt; o.lead.x = o.lead.z = 0; if (h !== game.hero || !h.alive || h.mode !== 'move') leave(o.stake ? 'Oʻyin toʻxtadi, garov yonib ketdi' : 'Oʻyin toʻxtadi'); else if (game.police?.stars > 0 || game.police?.locked) leave('Politsiya keldi, oʻyin tugadi'); else if (game.modes?.match || game.inMetro) leave(); else if (!man?.a.ok || !man.a.c.alive || Math.hypot(p.x - o.s.x, p.z - o.s.z) > 19) leave(); else if (o.keys && (o.away += dt) > 0.7) leave(); else { if (!o.keys) o.away = 0; if (!['choose', 'end'].includes(o.phase)) (o.kind === 'gate' ? gate : hoop)(dt); else if (o.kind === 'gate' && o.pose.kick !== null && (o.pose.kick += dt) > 1.8) o.pose.kick = null; if (o.phase === 'end' && o.pose.throws !== null) o.pose.throws = null; } }
      if (man) { const a = man.a, P = man.pose; if (!open) { P.ready = Math.max(0, P.ready - dt * 2); P.sway *= Math.exp(-dt * 6); } a.c.health = 100; a.facing = P.dive ? null : open || Math.hypot(a.position.x - p.x, a.position.z - p.z) < 8 ? p : null; if (P.dive || (open?.kind === 'gate' && !a.goal)) a.facing = null; if (open?.kind === 'gate' && !a.goal && !P.dive && a.ok) a.c.heading += clamp(wrap(open.s.heading - a.c.heading), -dt * 3.5, dt * 3.5); a.step(dt, { camera: cam, cars: game.cars }); }
      if (ring.visible) ring.material.opacity = 0.24 + 0.1 * Math.sin(clock * 3); const was = near; if (close && !open && !M()?.active && !game.modes?.match && standing()) { const q = pad(close); near = Math.hypot(q.x - p.x, q.z - p.z) < REACH && Math.abs(p.y) < 2 ? close : null; } else near = null; if (near && (!was || M()?.offer?.owner !== 'balls')) offer(near); else if (!near && was) offer(null);
      if ((beat -= dt) <= 0) { beat = 0.25; around(); }
    },
    onReset() { if (open) leave(); }, drawMini(g, x, y, k) { if (!game.modes?.match) minis(g, x, y, k, marks); }, drawMap(g, x, y) { if (!game.modes?.match) pins(g, x, y, marks); },
    dispose() { if (open) leave(null, true); ac.abort(); offer(null); dismiss(); for (const o of grounds) scene.remove(o); for (const k in shape) { const q = shape[k]; q.court.dispose(); q.frame.dispose(); q.net.geometry.dispose(); q.ball.dispose(); scene.remove(toy[k]); } scene.remove(ring, sight); for (const o of [ring, sight]) { o.geometry.dispose(); o.material.dispose(); } cord.map.dispose(); for (const m of [paint, iron, skin, cord]) m.dispose(); ui.remove(); css.remove(); if (game.balls === me) game.balls = null; },
  };
  game.balls = me; return me;
}
