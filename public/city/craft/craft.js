// Boats, helicopters and planes: three pads with a helicopter each, two jetties with a motor boat, two runways with a propeller plane (craft/mod.rs of the Windows game). F gets in and out, anybody may take them, they cost nothing.
// How they move is physics.js, how they look model.js, where they wait places.js, what is heard sound.js; swimming, falling and the parachute are swim.js; splashes and cars in the water splash.js; the others hear.js.
// What is left in the air falls; what is broken stands at its place again after a while, and a plane that was left far away too. A plugin of game.js, before multiplayer/.
import { Heli, Plane, Boat, TREE } from './physics.js';
import { createModels, ROTOR, TAIL, SEAT, STICK, LEVER, HELM, WHEEL, SCREW, PROP, CHAIR, YOKE, GAS } from './model.js';
import { PADS, PIERS, FIELDS } from './places.js';
import { createSound } from './sound.js';
import { createSplashes, FLOATS } from './splash.js';
import { createSwim } from './swim.js';
import { createAir } from './air.js';
import { createHear } from './hear.js';

const FAR = 1300, NEAR = 700, BACK = 50, LEFT = 90, TAU = Math.PI * 2; // metres they are drawn, and pads and jetties; seconds until a broken one is back, and a plane that nobody sits in or sees
const clamp = (v, a, b) => (v < a ? a : v > b ? b : v), wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a)), R = (a, b) => a + (b - a) * Math.random();
const KEY = { KeyW: 'w', KeyS: 's', KeyA: 'a', KeyD: 'd', ArrowUp: 'n', Numpad8: 'n', ArrowDown: 'u', Numpad2: 'u', Numpad5: 'u', ArrowLeft: 'l', Numpad4: 'l', ArrowRight: 'r', Numpad6: 'r' };
const MUTE = /^(Digit|Key[RQEXZGBH]$|Space$)/; // keys of walking and weapons that mean nothing in here
const keyed = (s) => s.split(' &nbsp; ').map((p) => `<span>${p.replace(/\[(.+?)\]/g, '<b>$1</b>')}</span>`).join(' ');

export async function create({ THREE: T, game, base }) {
  const { scene, city, root, camera: cam } = game, touch = game.touch, V = (a = 0, b = 0, c = 0) => new T.Vector3(a, b, c), css = document.createElement('link'); css.rel = 'stylesheet'; css.href = new URL('craft.css', new URL(base, document.baseURI)).href; document.head.append(css);
  const here = new URL(base, document.baseURI).href, sound = createSound({ game, base: here, T }), sea = createSplashes({ THREE: T, game, sound }), swim = createSwim({ THREE: T, game }), sky = createAir({ city }), { fx } = sea;
  const t0 = V(), t1 = V(), t2 = V(), focus = V(), back = V(), nose = V(), q0 = new T.Quaternion(), eul = new T.Euler(0, 0, 0, 'YXZ');

  // ---------- making them: the same shapes for all of a kind
  const std = (o) => new T.MeshStandardMaterial({ vertexColors: true, side: T.DoubleSide, metalness: 0, ...o }), MAT = { paint: std({ roughness: 0.28 }), dull: std({ roughness: 0.75 }), glass: std({ roughness: 0.06, transparent: true, depthWrite: false }), blur: std({ roughness: 0.9, transparent: true, depthWrite: false }), glow: new T.MeshBasicMaterial({ vertexColors: true, toneMapped: false }), burnt: std({ vertexColors: false, color: new T.Color(0.05, 0.045, 0.04), roughness: 0.95 }), ground: std({ roughness: 0.9, side: T.FrontSide }), cloth: std({ roughness: 0.85 }) };
  MAT.glass.vertexColors = MAT.blur.vertexColors = true; const cab = { value: 0 }; MAT.dull.onBeforeCompile = (s) => { s.uniforms.uCab = cab; s.fragmentShader = s.fragmentShader.replace('#include <common>', '#include <common>\nuniform float uCab;').replace('#include <emissivemap_fragment>', '#include <emissivemap_fragment>\ntotalEmissiveRadiance += diffuseColor.rgb * uCab;'); }; MAT.dull.customProgramCacheKey = () => 'craft-dull'; /* daylight that comes in through the windows, only for whoever looks out of the cockpit */ const pad = std({ roughness: 0.9, side: T.FrontSide, depthWrite: false, transparent: false, stencilWrite: true, stencilRef: 9, stencilFunc: T.GreaterEqualStencilFunc, stencilZPass: T.ReplaceStencilOp }), M = createModels(T), geos = [];
  const mesh = (clay, mat, shadow = false) => { const g = clay.isBufferGeometry ? clay : clay.mesh(); geos.push(g); const m = new T.Mesh(g, mat); m.castShadow = shadow; m.receiveShadow = mat !== MAT.glow && mat !== MAT.paint && mat !== MAT.cloth; return m; }; // thin sheets would throw a crawling pattern on themselves
  const LOOKS = { paint: MAT.paint, dull: MAT.dull, glass: MAT.glass, lamps: MAT.glow, blink: MAT.glow, spin: MAT.dull, tail: MAT.dull, disc: MAT.blur, blur: MAT.blur }, kinds = [M.heli(), M.boat(), M.plane()].map((p) => Object.fromEntries(M.NAMES.filter((n) => p[n]?.count !== 0).map((n) => [n, p[n].mesh()]).filter(([, g]) => g.attributes.position.count > 0)));
  const list = [], homes = [...PADS.map((p) => [0, p]), ...PIERS.map((p) => [1, p.berth]), ...FIELDS.map((p) => [2, p.stand])]; // others know them by their numbers: new ones at the end
  for (const [sort, h] of homes) {
    const g = new T.Group(), parts = {}, heli = sort === 0, plane = sort === 2, kind = kinds[sort]; for (const n in kind) { const m = parts[n] = mesh(kind[n], LOOKS[n], n === 'paint' || n === 'dull' || n === 'spin'); if (n === 'spin' || n === 'disc') m.position.set(...ROTOR[1]); if (n === 'tail' || n === 'blur') m.position.set(...(plane ? PROP : TAIL)[1]); if (n === 'glass' || n === 'disc' || n === 'blur') m.renderOrder = 9; g.add(m); }
    g.name = ['heli', 'boat', 'plane'][sort]; g.visible = false; scene.add(g); const k = { n: list.length, heli, plane, air: heli || plane, home: h, idle: 0, ship: null, pos: V(), q: new T.Quaternion(), vel: V(), broken: 0, sunk: 0, smoke: 0, wake: 0, turn: [0, 0], burnt: false, group: g, parts, own: false, guest: null, news: null, seat: { p: V(), q: null }, grips: [V(), V()] }; k.seat.q = k.q; reset(k); list.push(k);
  }
  function reset(k) { const h = k.home; k.ship = new (k.heli ? Heli : k.plane ? Plane : Boat)([h.x, 0, h.z], h.heading); k.broken = k.sunk = k.smoke = k.idle = 0; k.own = false; k.guest = k.news = null; place(k); }
  function place(k) { const s = k.ship; k.pos.set(s.p[0], s.p[1] - k.sunk, s.p[2]); k.q.setFromEuler(eul.set(s.pitch, s.yaw, s.roll)); if (k.air) k.vel.set(...s.v); else k.vel.set(s.v[0], 0, s.v[1]); }
  // the pilot: floor under the feet, and what the hands hold: left first
  const seatOf = (k) => { const s = k.ship, [a, b] = k.grips; if (k.heli) { k.seat.p.set(...SEAT); a.set(...LEVER); a.y += clamp(s.v[1], -4, 4) * 0.02; b.set(...STICK); b.x -= s.roll * 0.25; b.z += s.pitch * 0.25; } else if (k.plane) { k.seat.p.set(...CHAIR); const sn = Math.sin(s.roll * 0.7), cs = Math.cos(s.roll * 0.7); a.set(YOKE[0] + 0.155 * cs + 0.06 * sn, YOKE[1] + 0.06 * cs - 0.155 * sn, YOKE[2]); b.set(...GAS); b.z += s.gas * 0.05; } else { k.seat.p.set(...HELM); const sn = Math.sin(-s.steer * 0.9), cs = Math.cos(-s.steer * 0.9); [a, b].forEach((v, i) => { const e = i ? -1 : 1; v.set(...WHEEL); v.x += e * cs * 0.17; v.y += e * sn * 0.17; v.z += e * sn * 0.4 * 0.17; }); } for (const v of [k.seat.p, a, b]) v.applyQuaternion(k.q).add(k.pos); };
  // pads and jetties: one mesh of paint on the ground, one of everything solid, one of lamps for each place
  const spots = [], m4 = new T.Matrix4(); for (const p of PADS) { const a = new M.Clay(), b = new M.Clay(), c = new M.Clay(); M.pad(a, b, c, m4.makeRotationY(p.heading)); const g = new T.Group(), top = mesh(a, pad), lamps = mesh(c, MAT.glow); top.renderOrder = 5.9; g.add(top, mesh(b, MAT.ground), lamps); g.position.set(p.x, 0, p.z); spots.push({ g, lamps }); }
  for (const p of PIERS) { const d = p.deck, a = new M.Clay(); M.jetty(a, d.long, d.wide, d.y, m4.makeRotationY(Math.atan2(-d.ax, -d.az))); const g = new T.Group(); g.add(mesh(a, MAT.ground, true)); g.position.set(d.x, 0, d.z); spots.push({ g }); city.decks.push({ at: [d.x, d.z], along: [d.ax, d.az], half: [d.long, d.wide], high: d.y, low: d.y, bend: 1 }); }
  for (const f of FIELDS) { const a = new M.Clay(), c = new M.Clay(); M.runway(a, c, f.long, f.wide, f.numbers, m4.makeRotationY(f.heading)); const g = new T.Group(), top = mesh(a, pad), lamps = mesh(c, MAT.glow); top.renderOrder = 5.9; g.add(top, lamps); g.position.set(f.x, 0, f.z); spots.push({ g, lamps, field: f }); }
  const canopy = mesh(M.canopy(), MAT.cloth, true); canopy.visible = false; for (const s of spots) { s.g.visible = false; s.g.traverse((o) => { o.updateMatrix(); }); scene.add(s.g); } scene.add(canopy);
  const black = new T.Mesh(kinds[0].paint, MAT.burnt); black.visible = false; scene.add(black); // here only so that its shader is ready before the first fire
  city.bare.push(...PADS.map((p) => ({ x: p.x, z: p.z, r: 7.5 })));
  const pins = [...PADS.map((p) => ({ x: p.x, z: p.z, color: '#2f8fd0', label: p.name, far: true })), ...PIERS.map((p) => ({ x: p.x, z: p.z, color: '#2a9d9a', label: p.name, far: true })), ...FIELDS.map((p) => ({ x: p.stand.x, z: p.stand.z, color: '#e08a1e', label: p.name, far: true }))]; game.markers.push(...pins);

  // ---------- the signs
  const ui = document.createElement('div'); ui.className = 'cf'; ui.innerHTML = '<div class="cf-box" hidden><p><b></b><span></span></p><p></p><i></i></div><p class="cf-hint" role="status" hidden></p><div class="cf-lift" hidden><button aria-label="Yuqoriga"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M12 20V5M5 12l7-7 7 7"/></svg></button><button aria-label="Pastga"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v15M5 12l7 7 7-7"/></svg></button></div>';
  root.querySelector('.tg-hud').append(ui); const box = ui.querySelector('.cf-box'), big = box.querySelector('b'), unit = box.querySelector('span'), line = box.children[1], whole = box.querySelector('i'), sign = ui.querySelector('.cf-hint'), lift = ui.querySelector('.cf-lift');
  const keys = {}, held = { up: 0, down: 0 }; let shownA = null, shownB = null, shownG = null, shownH = null, told = null;
  const hint = (t, bad = false) => { const s = t ? (bad ? '!' : '') + t : ''; if (s === told) return; told = s; sign.hidden = !t; sign.classList.toggle('bad', bad); if (t) sign.innerHTML = keyed(t); };
  function signs() {
    const h = game.hero, w = h?.swim, k = mine; box.hidden = !k; lift.hidden = !(k?.air && touch); if (k) { const s = k.ship, a = k.air ? Math.max(0, Math.round(s.above)) : -1, b = Math.round((k.air ? s.flat : Math.abs(s.speed)) * 3.6), c = k.air ? Math.ceil(s.health) : 100, g = k.plane ? Math.round(s.gas * 20) * 5 : -1;
      if (a !== shownA || b !== shownB || g !== shownG) { shownA = a; shownB = b; shownG = g; big.textContent = a < 0 ? b : a; unit.textContent = a < 0 ? 'km/soat' : 'm balandlik'; line.textContent = a < 0 ? 'Motorli qayiq' : g < 0 ? b + ' km/soat' : `${b} km/soat, gaz ${g} %`; } if (c !== shownH) { shownH = c; whole.style.setProperty('--v', clamp(c, 0, 100) / 100); whole.style.setProperty('--c', c < 20 ? '#e63326' : c < 45 ? '#f2a626' : '#59cc80'); } }
    if (!h?.alive || game.modes?.match) return hint('');
    if (k) { const s = k.ship; if (k.air && s.wet) return hint(touch ? 'Suvga tushdik! Chiqish tugmasini bosing' : 'Suvga tushdik! [F]: suzib chiqish', true); if (k.air && s.health < 20) return hint(touch ? 'Yonyapti! Tezroq qoʻning yoki sakrang' : 'Yonyapti! Tezroq qoʻning yoki [F]: sakrash', true);
      if (k.plane && s.stall) return hint(touch ? 'Tezlik yetmayapti! Gaz bering, tumshuqni tushiring' : 'Tezlik yetmayapti! [W]: gaz, tumshuqni tushiring', true); if (k.plane && s.turns) return hint('Shahar chegarasi: samolyot ortga burilyapti');
      if (k.plane) return hint(hintT <= 0 ? '' : s.ground ? (touch ? 'Oʻngdagi tugmalar: gaz, tormoz. 90 km/soatda richagni pastga torting: uchish' : '[W] [S]: gaz, tormoz &nbsp; [A] [D]: burilish &nbsp; 90 km/soatda [↓]: koʻtarilish &nbsp; [V]: kamera &nbsp; [F]: chiqish') : touch ? 'Qoʻyib yuborsangiz, oʻzi tekis uchadi. Qoʻnish: gazni kamaytiring' : '[↓] [↑]: tumshuq yuqoriga, pastga &nbsp; [A] [D]: burilish &nbsp; Qoʻnish: [S] bilan gazni kamaytiring &nbsp; [F]: sakrash');
      return hint(hintT <= 0 ? '' : k.heli ? (touch ? 'Oʻngdagi tugmalar: yuqori, past. Richag: oldinga va burilish' : '[W] [S]: yuqori, past &nbsp; [A] [D]: burilish &nbsp; Strelkalar yoki [8] [2] [4] [6]: oldinga, yonga &nbsp; [V]: kamera &nbsp; [F]: chiqish') : touch ? 'Richag: gaz va rul' : '[W] [S]: gaz, orqaga &nbsp; [A] [D]: rul &nbsp; [V]: kamera &nbsp; [F]: chiqish'); }
    if (h.mode === 'glide') return hint(w.pack ? (touch ? 'Sakrash tugmasi: parashyutni ochish!' : '[Boʻsh joy]: parashyutni ochish!') : w.chute > 0 && hintT > 0 ? (touch ? 'Richag: uchish. Endi shoshmang, manzara bepul' : '[W] [A] [S] [D]: uchish. Endi shoshmang, manzara bepul') : '', w.pack);
    if (h.mode === 'swim') return hint(w.tired ? (touch ? 'Nafas qolmadi, sekinroq suzing' : 'Nafas qolmadi, [Shift] ni qoʻyib yuboring') : w.t < 7 ? (touch ? 'Chiqish uchun qirgʻoqqa suzing' : 'Suzish: [W] [A] [S] [D], tez suzish: [Shift]. Chiqish uchun qirgʻoqqa suzing') : '');
    if (sinking > 0.4 && game.driving) return hint(touch ? 'Mashina choʻkyapti! Undan chiqing' : 'Mashina choʻkyapti! [F]: suzib chiqish', true); hint('');
  }

  // ---------- getting in and out
  let mine = null, hintT = 0, sinking = 0; const stick = { up: 0, yaw: 0, ahead: 0, side: 0 }, mouse = { on: false, x: 0, y: 0 }, view = { yaw: 0, pitch: 0.2, still: 9, kind: 0, away: 3, head: null, high: 0, wide: 0, by: 0 }, look = game.look;
  const flown = (k) => !!k.guest && performance.now() - k.guest.t < 1500, busy = () => !!game.missions?.active || !!game.modes?.match || game.inMetro || game.plugins.some((p) => p.locked);
  function near() {
    const h = game.hero; if (mine || !h?.alive || (h.mode !== 'move' && h.mode !== 'swim') || h.car || busy()) return null; let best = null, d = 1.9;
    for (const k of list) { if (k.pos.distanceToSquared(h.position) > 64 || (k.air && k.ship.wreck) || k.broken > 0 || flown(k) || k.vel.length() > 2) continue; t0.copy(h.position).sub(k.pos).applyQuaternion(q0.copy(k.q).invert()); const l = Math.hypot(Math.max(0, Math.abs(t0.x) - 0.9), Math.max(0, Math.abs(t0.y) - (k.air ? 1 : 1.6)), Math.max(0, Math.abs(t0.z) - (k.air ? 1.6 : 2.4))); if (l < d) { d = l; best = k; } } return best;
  }
  /** On firm ground or a jetty close by */
  function ashore(p, from, to) { for (let r = from; r <= to; r += 0.5) for (let n = 0; n < 16; n++) { const a = n / 16 * TAU + Math.PI, x = p.x + Math.sin(a) * r, z = p.z + Math.cos(a) * r, y = city.heightAt(x, z, p.y + 0.4); if (Math.abs(y - p.y) < 0.8 && y > -0.35 && !city.collide(x, z, 0.4, y + 0.9)) return V(x, y, z); } return null; }
  const headOf = (k) => { nose.set(0, 0, 1).applyQuaternion(k.q); return Math.atan2(nose.x, nose.z); };
  function board(k) {
    const h = game.hero, w = swim.attach(h, true); if (!w.board) return false; try { game.combat?.player?.holster?.(); } catch { /* no hands free yet */ } mine = k; k.own = true; k.guest = k.news = null; seatOf(k); w.seat = k.seat; w.grips = k.grips; w.board(); for (const n in game.keys) game.keys[n] = 0; for (const n in keys) keys[n] = 0; held.up = held.down = mouse.x = mouse.y = 0; mouse.on = false; hintT = k.plane ? 22 : 9;
    Object.assign(view, { yaw: wrap(look.yaw - headOf(k)), pitch: 0.2, still: 9, kind: Math.min(view.kind, 1), away: 3, head: null, high: k.seat.p.y + 1.5, wide: 0 }); look.pitch = 0.2; view.by = look.yaw; root.classList.add('cf-in'); game.feats?.count?.(k.heli ? 'heli' : k.plane ? 'plane' : 'boat', 1); return true;
  }
  function leave() { const k = mine; if (!k) return; mine = null; look.yaw = headOf(k) + view.yaw; look.pitch = clamp(view.pitch, -0.1, 0.6); root.classList.remove('cf-in'); for (const n in keys) keys[n] = 0; for (const n in game.keys) game.keys[n] = 0; hide(false); lens(0); }
  function getOut() {
    const k = mine, s = k.ship, w = game.hero.swim; place(k); let at, v = t2.set(0, 0, 0), pack = false; const beside = (x, y, z) => V(x, y, z).applyQuaternion(k.q).add(k.pos);
    if (k.air && s.above < 0.8 && s.flat < 3 && !s.wet) at = ashore(k.pos, 1.9, 4.5) || beside(-1.7, 0, 0.5); else if (k.air) { at = beside(-1.7, s.wet ? 0 : -0.6, 0.6); v.set(-2, 0, 0).applyQuaternion(k.q).add(k.vel); pack = !s.wet; } else at = ashore(k.pos, 1.4, 4.6) || beside(-1.6, -0.9, -0.3);
    w.quit(at, v, pack); leave(); if (pack) hintT = 14; else { look.yaw = Math.atan2(k.pos.x - at.x, k.pos.z - at.z) + 0.35; look.pitch = 0.2; }
  }

  // ---------- hands
  const typing = (e) => /INPUT|TEXTAREA|SELECT/.test(e.target?.tagName) || e.target?.isContentEditable, stop = (e) => { e.preventDefault(); e.stopImmediatePropagation(); };
  const onKey = (e) => { if (!mine || !game.started || typing(e) || game.menu.open || game.phone?.open) return; const down = e.type === 'keydown', k = KEY[e.code]; if (k) { keys[k] = down ? 1 : 0; return stop(e); } if (e.code === 'KeyV' || e.code === 'KeyC') { if (down && !e.repeat) view.kind = (view.kind + 1) % 3; return stop(e); } if (MUTE.test(e.code)) stop(e); };
  const onBlur = () => { for (const n in keys) keys[n] = 0; held.up = held.down = 0; mouse.on = false; }, onMouse = (e) => { if (e.button === 0) mouse.on = e.type === 'mousedown' && !!mine && !!document.pointerLockElement; };
  addEventListener('keydown', onKey, true); addEventListener('keyup', onKey, true); addEventListener('blur', onBlur); addEventListener('mousedown', onMouse, true); addEventListener('mouseup', onMouse, true);
  ['up', 'down'].forEach((n, i) => { const b = lift.children[i]; b.addEventListener('pointerdown', (e) => { e.preventDefault(); b.setPointerCapture(e.pointerId); held[n] = 1; }); for (const t of ['pointerup', 'pointercancel', 'lostpointercapture']) b.addEventListener(t, () => { held[n] = 0; }); b.addEventListener('contextmenu', (e) => e.preventDefault()); });
  function hands(dt) { // what the pilot asks for
    if (game.menu.open) { onBlur(); mouse.x = mouse.y = 0; } const y = look.yaw - view.by, p = look.pitch - 0.2; look.yaw = view.by; look.pitch = 0.2; let dx = -y, dy = p;
    if (mouse.on) { mouse.x += dx / 0.0025 * 0.006; mouse.y += dy / 0.0025 * 0.006; const l = Math.max(1, Math.hypot(mouse.x, mouse.y)); mouse.x /= l; mouse.y /= l; dx = dy = 0; } else { const f = Math.exp(-dt * 9); mouse.x *= f; mouse.y *= f; }
    if (Math.hypot(dx, dy) > 0.0005) view.still = 0; else view.still += dt; view.yaw -= dx; view.pitch = clamp(view.pitch + dy, -0.5, 1.3);
    const n = (a, b) => (keys[a] || 0) - (keys[b] || 0), g = game.stick || mouse; stick.up = clamp(n('w', 's') + held.up - held.down, -1, 1); stick.yaw = n('a', 'd'); stick.ahead = n('n', 'u'); stick.side = n('r', 'l');
    if (Math.hypot(mouse.x, mouse.y) > 0.04) { stick.ahead = clamp(stick.ahead - mouse.y, -1, 1); stick.side = clamp(stick.side + mouse.x, -1, 1); } if (touch && Math.hypot(g.x, g.y) > 0.12) { stick.yaw = clamp(stick.yaw - g.x, -1, 1); if (mine.air) stick.ahead = clamp(stick.ahead - g.y, -1, 1); else stick.up = clamp(stick.up - g.y, -1, 1); }
    if (game.plugins.some((q) => q.locked)) stick.up = stick.yaw = stick.ahead = stick.side = 0;
  }

  // ---------- flying
  const ear = { distance: 0, pan: 0 };
  function knocks(k, was) { const s = k.ship; if (!s.knocks.length) return; for (const { at: a, power, snag } of s.knocks) { t0.set(...a); const eye = t0.distanceTo(cam.position);
      if (!k.air) { sound.say(power > 4 ? 'crash' : 'thump', t0, Math.min(1, 0.3 + power * 0.06), 0.8); sea.splash(t0.x, t0.z, 0.3); continue; }
      if (power < 0.5) { sound.say('thump', t0, 0.4, 1.4); continue; } if (s.wet) { sea.splash(t0.x, t0.z, clamp(power / 8, 0.3, 1)); continue; } sound.say('crash', t0, 0.35 + Math.min(0.7, power / 20), snag === TREE ? 1.5 : 1);
      if (eye < 200) { t1.copy(k.pos).sub(t0).setY(0).normalize(); for (let i = clamp(power * 3, 4, 30) | 0; i > 0; i--) fx.spark(t0.x, t0.y, t0.z, was.x * 0.5 + t1.x * 3 + R(-2.5, 2.5), was.y * 0.5 + R(0, 4), was.z * 0.5 + t1.z * 3 + R(-2.5, 2.5)); } } s.knocks.length = 0; }
  function boom(k, manned) { // it breaks: fire and thunder. Never hurts a child
    const mid = V(0, 1.3, 0).add(k.pos), far = mid.distanceTo(cam.position), c = game.combat; ear.distance = far; ear.pan = sound.of(mid, 20).pan; c?.sound?.bang?.(ear, 1.25);
    if (far < 500) { c?.fx?.blast?.(mid); for (let i = 0; i < 60; i++) { const x = R(-7, 7), y = R(0, 7), z = R(-7, 7); fx.flame(mid.x + x * 0.15, mid.y + y * 0.15, mid.z + z * 0.15, x * 0.8, y * 0.8, z * 0.8, 3.2); } for (let i = 0; i < 34; i++) { const x = R(-6, 6), z = R(-6, 6); fx.fume(mid.x + x * 0.15, mid.y + 1, mid.z + z * 0.15, x, 1, z, 1); } for (let i = 0; i < 50; i++) fx.spark(mid.x, mid.y, mid.z, R(-7, 7), R(1, 8), R(-7, 7)); }
    game.crowd?.scare?.(k.pos, 60, 9); const hurt = (p, sits) => { if (!p?.alive || p.child || p.remote) return; const d = p.position.distanceTo(mid); if (d > 9 && !sits) return; const dir = p.position.clone().sub(mid).setY(0.4).normalize(); p.hurt(sits ? 1000 : 130 * (1 - d / 9), 'torso', dir); if (p.alive && p.mode === 'move' && d < 6) p.knockDown?.(dir.multiplyScalar(4)); };
    hurt(game.hero, manned); for (const p of game.crowd?.list || []) if (!p.guest) hurt(p.c, false);
  }
  function fly(dt) {
    const eye = cam.position; if (mine) hands(dt); sky.work((mine || game.player).pos?.x ?? game.player.position.x, (mine || game.player).pos?.z ?? game.player.position.z);
    for (const k of list) { const s = k.ship, manned = k === mine, other = !manned && flown(k), was = k.air && s.wreck; t2.copy(k.vel); if (other) hear.follow(k, dt);
      if (k.air) {
        if (manned) s.step(sky, dt, stick); else if (!other && (!s.ground || s.rotor > (k.plane ? 0.02 : 0) || (k.plane && s.flat > 0.01) || (s.wet && !s.wreck))) s.step(sky, dt, null); knocks(k, t2);
        if (s.wet) { k.sunk = Math.min(2.6, k.sunk + dt * (k.sunk > 0.9 ? 0.35 : 0.15)); if (k.sunk > 1.6 && !s.wreck) { s.wreck = true; k.burnt = true; } } // drowned, without a fire
        if (manned && s.wet && s.wreck) game.hero.hurt(12 * dt, 'torso', t1.set(0, 1, 0), false);
      } else if (!city.water.empty) { if (manned) s.step(city.water, dt, stick.up, stick.yaw); else if (!other && (Math.abs(s.speed) > 0.02 || k.pos.distanceToSquared(eye) < 22500)) s.step(city.water, dt, 0, 0); knocks(k, t2); }
      place(k); if (!k.air) wake(k, dt, eye);
      if (k.air && s.wreck && !was && !k.burnt) boom(k, manned);
      if (k.plane) { if (manned || other || s.wreck || !s.ground || Math.hypot(k.home.x - k.pos.x, k.home.z - k.pos.z) < 30 || k.pos.distanceTo(eye) < 300) k.idle = 0; else if ((k.idle += dt) > LEFT && Math.hypot(k.home.x - eye.x, k.home.z - eye.z) > 25) reset(k); }
      if ((k.air && s.wreck) || k.sunk > 0) { k.broken += dt; if (k.broken > BACK && !manned && (k.pos.distanceTo(eye) > 60 || k.broken > BACK * 2) && Math.hypot(k.home.x - eye.x, k.home.z - eye.z) > 25) reset(k); }
      if (k.air && s.health < 45 && k.sunk < 0.5 && k.broken < 40 && k.pos.distanceToSquared(eye) < 490000 && (k.smoke -= dt) < 0) { const hot = s.health < 20; k.smoke = hot ? 0.035 : 0.09; t0.set(0, k.plane ? 1.6 : 2.3, k.plane ? 1.9 : -1.2).applyQuaternion(k.q).add(k.pos); fx.fume(t0.x, t0.y, t0.z, k.vel.x * 0.6, k.vel.y * 0.6 + 1, k.vel.z * 0.6, hot ? 1 : 0.5); if (hot || s.wreck) fx.flame(t0.x, t0.y, t0.z, k.vel.x * 0.8, k.vel.y * 0.8 + 1.5, k.vel.z * 0.8, 1.2); }
    }
  }
  function wake(k, dt, eye) {
    const v = k.vel, l = v.length(); k.wake -= dt * (1 + l * 0.35); if (k.wake >= 0 || l <= 1.2) return; k.wake = 0.62; const s = Math.min(1, l / 14); t0.set(...SCREW).applyQuaternion(k.q).add(k.pos); sea.splash(t0.x, t0.z, 0.2 + 0.12 * s); if (l <= 5 || k.pos.distanceTo(eye) > 120) return; const at = t0.clone();
    for (const x of [0.8, -0.8]) for (let i = 0; i < 12; i++) { t0.set(x, 0.1, R(0.2, 1.8)).applyQuaternion(k.q).add(k.pos); t1.set(x * 3.6, 1.6, 1).applyQuaternion(k.q).multiplyScalar(s).addScaledVector(v, 0.5); fx.drop(t0.x, t0.y, t0.z, t1.x, t1.y, t1.z); if (i % 6 === 0) fx.steam(t0.x, 0.05, t0.z, t1.x * 0.5, t1.y * 0.5, t1.z * 0.5, 0.16 * s); }
    for (let i = 0; i < 10; i++) { t1.set(R(-1.5, 1.5), 2.6, -3).applyQuaternion(k.q).multiplyScalar(s).addScaledVector(v, 0.3); fx.drop(at.x, 0.05, at.z, t1.x, t1.y, t1.z); if (i % 5 === 0) fx.steam(at.x, 0.05, at.z, t1.x * 0.4, t1.y * 0.4, t1.z * 0.4, 0.2 * s); }
  }
  /** Nobody walks through a machine */
  function solid(p) { for (const k of list) { t0.copy(p).sub(k.pos); if (Math.hypot(t0.x, t0.z) > 5.5 || Math.abs(t0.y) > 1.5) continue; t0.applyQuaternion(q0.copy(k.q).invert()); const w = k.plane ? 0.95 : 1.15, a = k.heli ? -1.6 : k.plane ? -4.9 : -2.7, b = k.plane ? 3 : 2.5; if (Math.abs(t0.x) >= w || t0.z <= a || t0.z >= b) continue; const x = (Math.sign(t0.x) || 1) * w - t0.x, back = a - t0.z, on = b - t0.z; if (Math.abs(x) <= -back && Math.abs(x) <= on) t1.set(x, 0, 0); else if (-back < on) t1.set(0, 0, back); else t1.set(0, 0, on); t1.applyQuaternion(k.q); p.x += t1.x; p.z += t1.z; } }

  // ---------- the camera: behind the craft, further behind, or from the seat. It swings back behind the tail when the mouse rests
  let head = null; function hide(on) { const b = on ? game.hero?.rig?.write.find((w) => w.k === game.hero.rig.idx.head)?.b : null; if (b === head) return; head?.scale.setScalar(1); head = b ?? null; head?.scale.setScalar(0.0001); }
  function lens(wide) { const f = (cam.aspect < 1 ? 72 : 58) + wide; if (Math.abs(cam.fov - f) > 0.004) { cam.fov = f; cam.updateProjectionMatrix(); } }
  function camera(dt) {
    const k = mine; if (!k) return false;
    const w = view, e = (n) => 1 - Math.exp(-dt * n), p = k.pos, v = k.vel, speed = v.length(), h = headOf(k), rest = k.air ? 0.22 : 0.16, out = w.kind !== 2; w.head = w.head === null ? h : w.head + wrap(h - w.head) * (out ? e(3.2) : 1); // outside it follows a turn of the nose a little later
    if (w.still > 1.6) { w.yaw = wrap(w.yaw) * (1 - e(1.8)); w.pitch += (rest - w.pitch) * e(1.5); } w.wide += (Math.min(11, speed * 0.2) - w.wide) * e(2); lens(w.wide * (out ? 1 : 0.4)); hide(!out); look.yaw = w.by = w.head + w.yaw;
    if (!out) { cam.position.set(...(k.heli ? SEAT : k.plane ? CHAIR : HELM)); cam.position.y += k.heli ? 1.22 : k.plane ? 1.12 : 1.3; cam.position.z += k.air ? 0.12 : 0.1; cam.position.applyQuaternion(k.q).add(p); const y = clamp(w.yaw, -2.2, 2.2), a = w.pitch - rest; t0.set(Math.sin(y) * Math.cos(a), -Math.sin(a), Math.cos(y) * Math.cos(a)).applyQuaternion(k.q).add(cam.position); cam.up.set(0, 1, 0).applyQuaternion(k.q); cam.lookAt(t0); cam.up.set(0, 1, 0); w.high = p.y + 2; return true; } // the eyes of the pilot; the horizon tilts with the machine
    const up = k.air ? 2.3 : 1.5; w.high += v.y * dt + (p.y + up - w.high) * e(6); if (Math.abs(w.high - p.y - up) > 6) w.high = p.y + up; focus.set(p.x, w.high, p.z); const y = w.head + w.yaw, c = Math.cos(w.pitch); back.set(-Math.sin(y) * c, Math.sin(w.pitch), -Math.cos(y) * c);
    const want = (k.heli ? [11.5, 19] : k.plane ? [12.5, 21] : [7.2, 12])[Math.min(1, w.kind)] + speed * 0.05; let free = want; for (let d = 3; d < want; d += 0.8) { t0.copy(back).multiplyScalar(d).add(focus); if (t0.y < 60 && ((k.air && t0.y < 16 && sky.snag(t0.x, t0.y, t0.z, 2.6, TREE)) || city.roofAt(t0.x, t0.z) + 0.3 > t0.y || city.wallAt(t0.x, t0.z, 0.35, t0.y))) { free = Math.max(2.5, d - 0.6); break; } }
    w.away = free < w.away ? w.away + (free - w.away) * e(16) : w.away + (free - w.away) * e(2.5); cam.position.copy(back).multiplyScalar(w.away).add(focus); cam.position.y = Math.max(cam.position.y, city.topAt(cam.position.x, cam.position.z, cam.position.y) + 0.45); cam.lookAt(t0.set(Math.sin(h), 0, Math.cos(h)).multiplyScalar(speed * 0.03).add(focus)); return true;
  }

  // ---------- what is seen and heard
  const say = { hl: 0, hr: 0, dull: 0, rotor: 0, load: 0, bl: 0, br: 0, gas: 0, fast: 0, wind: 0, pl: 0, pr: 0, far: 0, prop: 0, work: 0 }; let clock = 0;
  function stage(dt) {
    clock += dt; const eye = cam.position, night = city.uni.night.value, dark = night > 0.3 || (game.clock?.rain || 0) > 0.6; let a = 0, b = 0, c = 0; say.pl = say.pr = say.hl = say.hr = say.bl = say.br = say.wind = 0; cab.value = mine && view.kind === 2 ? 0.1 + 0.9 * (1 - night) : 0; for (const s of spots) { let dx = eye.x - s.g.position.x, dz = eye.z - s.g.position.z; const f = s.field; if (f) { const a = Math.sin(f.heading), b = Math.cos(f.heading), u = clamp(dx * a + dz * b, -f.long / 2, f.long / 2); dx -= a * u; dz -= b * u; } const on = dx * dx + dz * dz < NEAR * NEAR * (f ? 4 : 1); if (s.g.visible !== on) s.g.visible = on; if (on && s.lamps) s.lamps.visible = night > 0.05; }
    for (const k of list) {
      const d = k.pos.distanceTo(eye), seen = d < FAR && k.sunk < 2.5, own = k === mine, P = k.parts, s = k.ship; k.group.visible = seen; if (seen) { k.group.position.copy(k.pos); k.group.quaternion.copy(k.q); } t0.copy(k.pos).y += 1; const o = sound.of(t0, k.air ? 26 : 12), pan = own ? 0 : o.pan, L = 1 - Math.max(0, pan) * 0.6, r = 1 + Math.min(0, pan) * 0.6;
      if (k.heli) { const n = s.rotor; if (n > 0 && o.near * n > a) { a = o.near * n; const g = (own && view.kind === 2 ? 0.42 : 0.62) * o.near; say.hl = g * L; say.hr = g * r; say.dull = Math.min(1, d / 260); say.rotor = n; say.load = s.load; }
        if (seen) { const ok = !s.wreck; P.lamps.visible = dark && n > 0.02 && ok; P.blink.visible = n > 0.05 && ok && (clock * 1.1 + k.n * 0.37) % 1 < 0.09; P.glass.visible = ok || k.sunk > 0; P.disc.visible = n > 0.62 && ok; P.blur.visible = n > 0.45 && ok; P.spin.visible = n < 0.8 || !ok; P.tail.visible = n < 0.5 || !ok; if (n > 0) { k.turn[0] = (k.turn[0] + dt * n * 38) % TAU; k.turn[1] = (k.turn[1] + dt * n * 90) % TAU; P.spin.rotation.y = k.turn[0]; P.disc.rotation.y = (clock * -2.3) % TAU; P.tail.rotation.x = k.turn[1]; P.blur.rotation.x = (clock * 3.1) % TAU; } }
      } else if (k.plane) { const n = s.rotor; if (n > 0.02 && o.near * n > c) { c = o.near * n; const g = (own && view.kind === 2 ? 0.4 : 0.55) * o.near * Math.min(1, n * 5); say.pl = g * L; say.pr = g * r; say.far = Math.min(1, d / 320); say.prop = n; say.work = s.load; }
        if (seen) { const ok = !s.wreck; P.lamps.visible = dark && n > 0.02 && ok; P.blink.visible = n > 0.05 && ok && (clock * 1.1 + k.n * 0.37) % 1 < 0.09; P.glass.visible = ok || k.sunk > 0; P.blur.visible = n > 0.2 && ok; P.tail.visible = n < 0.6 || !ok; if (n > 0.001) { k.turn[1] = (k.turn[1] + dt * n * 60) % TAU; P.tail.rotation.z = k.turn[1]; P.blur.rotation.z = (clock * 2.7) % TAU; } }
      } else { const on = own || flown(k); if (on && o.near > b) { b = o.near; const g = 0.5 * b; say.bl = g * L; say.br = g * r; say.gas = Math.abs(s.gas); say.fast = Math.min(1, Math.abs(s.speed) / 14); } if (seen && P.lamps) P.lamps.visible = dark && on; }
      const burnt = k.air && s.wreck; if (k.burnt !== burnt || k.skin !== (burnt && k.sunk === 0)) { k.burnt = burnt; k.skin = burnt && k.sunk === 0; P.paint.material = k.skin ? MAT.burnt : MAT.paint; P.dull.material = k.skin ? MAT.burnt : MAT.dull; } // black after the fire, new again at home
    }
    const h = game.hero, w = h?.swim; if (h?.mode === 'glide') say.wind = clamp(Math.hypot(h.vy, h.speed) / 45, 0.05, 1) * 0.8; else if (mine) say.wind = clamp(mine.vel.length() / 50 - 0.15, 0, 1) * 0.35; sound.step(dt, a > 0.01 || b > 0.01 || c > 0.005 || say.wind > 0 ? say : null);
    c = h?.mode === 'glide' && w.chute > 0 ? w.chute : 0; canopy.visible = c > 0; if (c) { const s = c * c * (3 - 2 * c); canopy.position.copy(h.position); canopy.quaternion.setFromEuler(eul.set(0, h.heading, w.bank)); canopy.scale.set(0.12 + 0.88 * s, 0.5 + 0.5 * c, 0.2 + 0.8 * s); }
  }

  const hear = createHear({ THREE: T, game, list, swim, seatOf, place, mine: () => mine, lose() { const w = game.hero.swim; w.quit(game.hero.position.clone().add(t0.set(2, 0, 0)), t1.set(0, 0, 0), false); leave(); } }); let slow = 0;
  return {
    crafts: list, get mine() { return mine; }, view, sky,
    step(dt) {
      const h = game.hero; if (!h) return; swim.attach(h, true); hintT -= dt;
      if (mine && (h.mode !== 'craft' || !h.alive)) { const k = mine; leave(); if (h.mode === 'craft') h.swim.quit(h.position.clone(), k.vel, false); } // moved by somebody else: arrested, brought elsewhere, dead (then the camera is respawn.js)
      fly(dt); if (mine) seatOf(mine); else if (h.mode === 'move' && h.grounded) solid(h.position);
      sinking = sea.cars(dt); if (sinking > 0 && h.car?.pedal && h.mode === 'seat') { h.exit(); sinking = 0; } /* nothing holds a rider on a bicycle that sinks */ if (h.car && sinking > FLOATS * 1.8 && game.driving) h.hurt(9 * dt, 'torso', t1.set(0, 1, 0), false); // no air left in the cabin
      if (h.swim.splash > 0) sea.splash(h.position.x + Math.sin(h.heading) * 0.4, h.position.z + Math.cos(h.heading) * 0.4, h.swim.splash);
      for (const p of game.crowd?.list || []) if (p.c.swim) { if (p.c.swim.splash > 0) { sea.splash(p.c.position.x, p.c.position.z, p.c.swim.splash); p.c.swim.splash = 0; } } else if (p.ok && p.c.position.y < -0.6 && !p.c.child) swim.attach(p.c);
      const far = h.mode === 'craft' && mine ? mine.vel.length() : h.mode === 'swim' ? h.speed : h.mode === 'glide' ? Math.hypot(h.speed, h.vy) : 0; if (far > 0.1) game.feats?.count?.(h.mode === 'swim' ? 'swum' : h.mode === 'glide' ? 'glided' : mine.air ? 'flown' : 'sailed', far * dt);
      hear.step(dt); sea.step(dt); if ((slow += dt) > 0.1) { slow = 0; signs(); }
      stage(dt);
    },
    camera,
    useHint() { const h = game.hero; if (mine) return mine.air && mine.ship.above > 0.8 && !mine.ship.wet ? 'Sakrash' : 'Chiqish'; if (h?.mode === 'swim' || h?.mode === 'move') { const k = near(); if (k) return k.heli ? 'Vertolyotga oʻtirish' : k.plane ? 'Samolyotga oʻtirish' : 'Qayiqqa oʻtirish'; } return h?.mode === 'glide' || h?.mode === 'swim' ? '' : null; },
    onUse() { if (mine) { getOut(); return true; } const k = near(); return k ? board(k) : ['glide', 'swim'].includes(game.hero?.mode); },
    onReset() { if (mine) leave(); }, onTake() { if (mine) leave(); },
    dispose() { for (const [t, f] of [['keydown', onKey], ['keyup', onKey], ['mousedown', onMouse], ['mouseup', onMouse]]) removeEventListener(t, f, true); removeEventListener('blur', onBlur); hear.dispose(); sound.dispose(); sea.dispose(); for (const k of list) scene.remove(k.group); for (const s of spots) scene.remove(s.g); scene.remove(canopy, black); for (const g of geos) g.dispose(); for (const m in MAT) MAT[m].dispose(); pad.dispose(); for (const p of pins) { const i = game.markers.indexOf(p); if (i >= 0) game.markers.splice(i, 1); } for (const p of PIERS) { const i = city.decks.indexOf(p.deck); if (i >= 0) city.decks.splice(i, 1); } ui.remove(); css.remove(); },
  };
}
