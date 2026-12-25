// The Tashkent metro: real lines and stations (OSM), stairs from the street, trains by a timetable, riding them on foot.
// Plugin of the map game (plugins.json: "metro/metro.js", the first one, so that what it changes for the picture is put back before others work). See README.md.
import { createLines, createSpace, layout, CAR, CARS, BOX, PLAT } from './track.js';
import { createBuilder } from './build.js';
import { createTrains, SEATS } from './train.js';
import { createSound } from './sound.js';
import { createPanel } from './panel.js';
import { createPassengers } from './people.js';

const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), ss = (a, b, v) => { const t = clamp((v - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); }, wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a));
const SEAT_X = 0.93, SEAT_Y = 0;
const L0 = 'https://creativecommons.org/publicdomain/zero/1.0/', PIECE = 120, FARE = 3000;
export const credits = [{ title: 'Marmar va granit suratlari (Marble 01, Granite Tile)', author: 'Poly Haven', source: 'https://polyhaven.com/textures', license: 'CC0', licenseUrl: L0 }];

export async function create({ THREE: T, GLTFLoader, clone, game, base }) {
  const { city, scene, camera } = game, url = (f) => new URL(f, new URL(base, document.baseURI)).href, get = (f) => fetch(url(f)).then((r) => { if (!r.ok) throw new Error(f); return r.json(); }), [net, voices] = await Promise.all([get('network.json'), get('voice.json').catch(() => ({}))]);
  const low = city.quality === city.quality && !city.quality.post, lines = createLines(net), stations = net.stations, plans = stations.map(layout), B = createBuilder({ THREE: T, uni: city.uni, low, tex: url('tex/') }), trains = createTrains({ THREE: T, B, scene, low }), sp = createSpace(city), sound = createSound(game, voices, url), panel = createPanel({ game, lines, stations, plans, go, here: () => spot?.s || null });
  const built = new Map(), pieces = new Map(), pool = Array.from({ length: 6 }, () => trains.make()), t0 = Date.now() - performance.now(); let frame = 0, dead = false, ride = null, seat = null, under = false, paid = null, trip = null, wasOpen = false, wasChime = false, look = null, room = null, spot = null, hint = 0;
  // city data hides the hole of a stairwell: the invisible depth of the ground must leave it open as well
  for (const o of scene.children) if (o.renderOrder === 11 && o.material?.colorWrite === false) Object.assign(o.material, { stencilWrite: true, stencilRef: 255, stencilFunc: T.NotEqualStencilFunc });
  const me = { credits, lines, stations, plans, sp, panel, pool, built, pieces, B, now: () => (game.online?.now ? game.online.now() : performance.now() + t0) / 1000, get ride() { return ride; }, get under() { return under; }, get locked() { return !!trip || panel.open; }, canTravel: () => !trip };
  const people = createPassengers({ THREE: T, GLTFLoader, clone, game, sp, base: new URL('../character/', new URL(base, document.baseURI)).href, low });

  // ---------- the plan of the lines, drawn once: on the walls of the halls and over the doors
  const [pc, pg] = B.canvas(1024, 670), planMat = new T.MeshBasicMaterial({ color: '#d0d0d0' }), bars = [];
  (() => { const g = pg, xs = [], zs = []; for (const l of lines) for (let i = 0; i < l.p.length; i += 2) { xs.push(l.p[i]); zs.push(l.p[i + 1]); } const x0 = Math.min(...xs), x1 = Math.max(...xs), z0 = Math.min(...zs), z1 = Math.max(...zs), k = Math.min(940 / (x1 - x0), 560 / (z1 - z0)), X = (x) => 512 + (x - (x0 + x1) / 2) * k * 1.55, Z = (z) => 360 + (z - (z0 + z1) / 2) * k; g.fillStyle = '#f7f5ee'; g.fillRect(0, 0, 1024, 670); g.fillStyle = '#123c7c'; g.fillRect(0, 0, 1024, 58); g.fillStyle = '#fff'; g.font = '700 30px "Unbounded",sans-serif'; g.textBaseline = 'middle'; g.fillText('Toshkent metrosi', 24, 31);
    g.lineJoin = g.lineCap = 'round'; for (const l of lines) { g.beginPath(); for (let i = 0; i < l.p.length; i += 12) g[i ? 'lineTo' : 'moveTo'](X(l.p[i]), Z(l.p[i + 1])); g.strokeStyle = l.color; g.lineWidth = 9; g.stroke(); } g.font = '600 12.5px "Golos Text",sans-serif'; const put = []; for (const s of stations) { const L = plans[s.i], x = X(L.x), y = Z(L.z); g.beginPath(); g.arc(x, y, 6, 0, 7); g.fillStyle = '#fff'; g.fill(); g.lineWidth = 3; g.strokeStyle = '#1d2a3a'; g.stroke(); const w = g.measureText(s.name).width; for (const [dx, dy] of [[11, 0], [-11 - w, 0], [-w / 2, -16], [-w / 2, 17], [11, 13], [-11 - w, 13], [11, -13]]) { const r = [x + dx - 1, y + dy - 7, x + dx + w + 1, y + dy + 7]; if (put.some((q) => q[0] < r[2] && q[2] > r[0] && q[1] < r[3] && q[3] > r[1])) continue; put.push(r); g.fillStyle = '#1d2a3a'; g.fillText(s.name, x + dx, y + dy); break; } } planMat.map = B.asTex(pc);
    for (const l of lines) { const [c, h] = B.canvas(1536, 224); h.fillStyle = '#f7f5ee'; h.fillRect(0, 0, 1536, 224); const n = l.st.length, W = 1420 / n; h.fillStyle = l.color; h.fillRect(58 + W / 2, 150, 1420 - W, 14); l.st.forEach((s, i) => { const x = 58 + W * (i + 0.5); h.beginPath(); h.arc(x, 157, 13, 0, 7); h.fillStyle = '#fff'; h.fill(); h.lineWidth = 6; h.strokeStyle = l.color; h.stroke(); h.save(); h.translate(x + 2, 132); h.rotate(-0.42); h.fillStyle = '#1d2a3a'; h.font = '600 20px "Golos Text",sans-serif'; h.fillText(s.name, 0, 0); h.restore(); }); bars.push(new T.MeshBasicMaterial({ map: B.asTex(c), color: '#cfcfcf' })); } })();

  // ---------- what stands around the player
  const pos = () => game.player.position, far = (x, z, p) => Math.hypot(x - p.x, z - p.z);
  let job = null; const put = (k, b) => { b.group.userData.metro = true; scene.add(b.group); built.set(k, b); };
  /** a station takes 30 to 50 ms to build: it grows by one part per picture and is shown when it is whole */
  function grow() { if (!job) return; const r = job.w.next(); if (!r.done) return; const { k } = job; job = null; if (!built.has(k)) put(k, r.value); }
  function around(p, all = false) { // one new thing per frame, the closest first
    if (job && (all || far(plans[job.k].x, plans[job.k].z, p) > 900)) job = null; // built at once below, or left behind
    const below = p.y < -2.4 && p.y > -100, /* further down is the hall of the bank */ want = []; sp.near = plans.filter((L) => far(L.x, L.z, p) < 230);
    for (const L of plans) { const d = far(L.x, L.z, p), k = L.s.i, b = built.get(k); if (d > (L.up ? 900 : 620) && b) { scene.remove(b.group); b.dispose(); built.delete(k); } else if (!b && d < (L.up ? 720 : 460)) want.push([d, () => { if (all) put(k, B.station(plans[k], planMat)); else job = { k, w: B.parts(plans[k], planMat) }; }]); if (b) { const near = d < 260; b.top.visible = !L.up ? !under || p.y > -9 : true; b.deep.visible = L.up ? !under : below || (near && p.y < 0.4 && L.exits.some((q) => far(q.mid[0], q.mid[1], p) < 9)); } }
    const keep = new Set(); for (const l of lines) for (let i = 0; i * PIECE < l.len; i++) { const m = (l.quick ||= [])[i] ||= l.mid((i + 0.5) * PIECE), d = far(m.x, m.z, p), deep = m.y < -7; if (d > (deep ? 420 : 950)) continue; const key = l.li + '_' + i; if (pieces.has(key)) { keep.add(key); const q = pieces.get(key); q.group.visible = q.under ? below && d < 420 : !under; continue; } if (deep && !below) continue; if (d < (deep ? 330 : 800)) want.push([d, () => { const q = B.piece(l, i * PIECE, Math.min(l.len, (i + 1) * PIECE)); q.group.userData.metro = true; scene.add(q.group); pieces.set(key, q); }]); }
    for (const [k, q] of pieces) if (!keep.has(k)) { const [li, i] = k.split('_').map(Number), m = lines[li].quick[i]; if (far(m.x, m.z, p) > 1100 || (q.under && !below && far(m.x, m.z, p) > 420)) { scene.remove(q.group); q.dispose(); pieces.delete(k); } }
    want.sort((a, b) => a[0] - b[0]); for (const w of all ? want : job ? [] : want.slice(0, 1)) w[1]();
    sp.walls = []; sp.pillars = []; if (!below) for (const [k, q] of pieces) { if (q.under) continue; const [li, i] = k.split('_').map(Number), m = lines[li].quick[i]; if (far(m.x, m.z, p) < 200) { sp.walls.push(...q.walls); sp.pillars.push(...q.pillars); } }
  }

  // ---------- trains
  const seen = new Map(), A = {}, Q = {}; let list = [];
  function scan(p, now) { list = []; const below = p.y < -2.4 && p.y > -100; for (const l of lines) { let hit = false; for (let i = 0; i < l.len / PIECE; i += 2) { const m = l.quick?.[i]; if (m && far(m.x, m.z, p) < 1000) { hit = true; break; } } if (!hit) continue; for (let i = 0; i < l.count; i++) { l.train(i, now, A); l.mid(A.s, Q); const d = far(Q.x, Q.z, p), deep = Q.y < -7; if (deep ? below && d < 380 : !under && d < 900) list.push([d, l, i]); } } list.sort((a, b) => a[0] - b[0]); list.length = Math.min(list.length, pool.length); if (ride && !list.some((q) => q[1].li + '_' + q[2] === ride.key)) list[Math.min(list.length, pool.length - 1)] = [0, lines[ride.li], ride.i]; }
  function run(now, eye) {
    const use = new Set(list.map(([, l, i]) => l.li + '_' + i)); for (const t of pool) if (t.key && !use.has(t.key)) { seen.delete(t.key); t.hide(); }
    sp.trains = []; for (const [, l, i] of list) { const key = l.li + '_' + i; let t = seen.get(key); if (!t) { t = pool.find((q) => !q.key); if (!t) continue; t.key = key; seen.set(key, t); } t.l = l; t.state = l.train(i, now, t.state || {}); t.place(l, t.state, bars[l.li], eye); t.open = t.state.open; t.L = t.state.st >= 0 ? plans[l.st[t.state.st].i] : null; if (t.L) { const e = t.L.s.e; t.x = -t.state.side * e; t.cars.forEach((c, j) => (c.lz = (j - (CARS - 1) / 2) * CAR * e)); } sp.trains.push(t); }
  }
  /** keeps somebody standing in a car while the train moves; k: { key, car, x, z, h } from hold() */
  const hold = (o) => { const c = sp.carAt(o.x, o.z, o.y + 0.4, 0.02); if (!c) return null; const a = o.x - c.x, b = o.z - c.z; return { key: c.t.key, li: c.t.l.li, i: c.t.state.i, car: c.t.cars.indexOf(c), x: a * c.C - b * c.S, z: a * c.S + b * c.C, y: o.y - c.floor, h: c.h }; };
  function carry(k, o) { const c = k && seen.get(k.key)?.cars[k.car]; if (!c) return 0; o.x = c.x + k.x * c.C + k.z * c.S; o.z = c.z - k.x * c.S + k.z * c.C; o.y = c.floor + k.y; return wrap(c.h - k.h); }
  /** the same for a whole person, with what the body remembers of the ground: planted feet, direction of the walk */
  const from = { x: 0, y: 0, z: 0 }; function bear(k, c) { const p = c.position; from.x = p.x; from.y = p.y; from.z = p.z; const turn = carry(k, p); if (from.x !== p.x || from.z !== p.z || turn) c.carried?.(from, p, turn); return turn; }
  me.hold = hold; me.carry = carry; me.bear = bear;
  // a free place on the long seats next to the player: { car, x, z } in the frame of the car
  const place = () => { const h = game.hero, c = sp.inside?.car; if (!c || !h || h.mode !== 'move') return null; const a = h.position.x - c.x, b = h.position.z - c.z, x = a * c.C - b * c.S, z = a * c.S + b * c.C, k = x < 0 ? -1 : 1; for (const [u, v] of SEATS) if (z > u - 0.35 && z < v + 0.35) for (const o of [0, 0.55, -0.55, 1.1, -1.1]) { const q = clamp(z + o, u, v); if (!people.taken(c, k, q)) return { c, k, z: q }; } return null; };
  function sit() { const p = place(); if (!p) return false; const { c, k, z } = p; seat = { key: c.t.key, li: c.t.l.li, i: c.t.state.i, car: c.t.cars.indexOf(c), x: k * SEAT_X, z, y: SEAT_Y, h: c.h, t: 0, k }; const h = game.hero; h.speed = 0; h.act = 'sit'; carry(seat, h.position); h.heading = wrap(c.h - k * Math.PI / 2); if (game.look) { game.look.yaw = h.heading + 2.45; game.look.pitch = 0.1; } return true; }
  function stand() { if (!seat) return; const h = game.hero; seat.x = seat.k * 0.3; seat.y = 0; carry(seat, h.position); h.act = null; ride = { ...seat }; seat = null; }
  me.useHint = () => (seat ? 'Turish' : sp.inside?.car ? (place() ? 'Oʻtirish' : '') : sp.inside ? '' : null); me.onUse = () => (seat ? (stand(), true) : sp.inside?.car ? (sit(), true) : !!sp.inside);
  Object.defineProperty(me, 'seated', { get: () => !!seat });

  // ---------- light below ground. What the city set is put back before the city works on it again.
  const hemi = scene.children.find((o) => o.isHemisphereLight), bulbs = scene.children.filter((o) => o.isPointLight), sun = city.sun, uni = city.uni, C = new T.Color(), DARK = new T.Color('#0d0e10'), LAMP = new T.Color('#ffe9cf'), WHITE = new T.Color('#fff4e2'), FOOT = new T.Color('#8a7f70');
  function undo() { if (!look) return; const s = look; look = null; hemi.intensity = s.hemi; hemi.color.copy(s.hc); hemi.groundColor.copy(s.hg); sun.intensity = s.sun; sun.color.copy(s.sc); sun.position.copy(s.sp); sun.target.position.copy(s.st); sun.shadow.intensity = s.si; scene.fog.color.copy(s.fc); scene.fog.near = s.fn; scene.fog.far = s.ff; scene.environment = s.env; scene.environmentIntensity = s.ei; game.renderer.toneMappingExposure = s.exp; uni.wet.value = s.wet; uni.sunCol.value.copy(s.suc); game.renderer.shadowMap.autoUpdate = true; bulbs.forEach((b, i) => { b.color.copy(s.b[i][0]); b.intensity = s.b[i][1]; b.position.copy(s.b[i][2]); }); for (const o of s.hid) o.visible = true; }
  function apply() {
    undo(); const y = camera.position.y, k = under ? ss(-0.7, -4.2, y) : 0; const inCar = !!sp.inside?.car; { let n = null, d = 1e9, at = null; for (const [i, b] of built) { const L = plans[i], q = Math.hypot(L.x - camera.position.x, L.z - camera.position.z); if (L.up === (k <= 0) && q < d) { d = q; n = b; at = L; } } const dusk = ss(0.15, 0.7, uni.night.value); B.light(at, n?.tone, n ? k || 0.6 + 0.3 * dusk : 0, k ? 1 : dusk); } /* underground always, above ground in the evening */ if (k <= 0 && !inCar) return; const r = game.renderer; room ??= B.lampRoom(r).texture;
    look = { hemi: hemi.intensity, hc: hemi.color.clone(), hg: hemi.groundColor.clone(), sun: sun.intensity, sc: sun.color.clone(), sp: sun.position.clone(), st: sun.target.position.clone(), si: sun.shadow.intensity, fc: scene.fog.color.clone(), fn: scene.fog.near, ff: scene.fog.far, env: scene.environment, ei: scene.environmentIntensity, exp: r.toneMappingExposure, wet: uni.wet.value, suc: uni.sunCol.value.clone(), b: bulbs.map((b) => [b.color.clone(), b.intensity, b.position.clone()]), hid: [] };
    const mix = (a, b) => a + (b - a) * k; hemi.intensity = mix(hemi.intensity, inCar ? 1.05 : low ? 2.1 : 1.7); hemi.color.lerp(WHITE, k); hemi.groundColor.lerp(FOOT, k); sun.intensity = mix(sun.intensity, 0.9); sun.color.lerp(LAMP, k); scene.fog.color.lerp(DARK, k); scene.fog.near = mix(scene.fog.near, 60); scene.fog.far = mix(scene.fog.far, 420); r.toneMappingExposure = mix(r.toneMappingExposure, 0.92); uni.sunCol.value.multiplyScalar(1 - k);
    scene.environmentIntensity *= 1 - 0.8 * Math.min(1, k * 2); // the sky fades before the reflections change over to those of the halls
    if (k > 0.5) { scene.environment = room; scene.environmentIntensity = 0.55; uni.wet.value = 0.012; sun.shadow.intensity = 0; r.shadowMap.autoUpdate = false; sun.target.position.copy(camera.position); sun.position.copy(camera.position).add(C.setRGB ? new T.Vector3(38, 120, 26) : camera.position); }
    if (inCar && k <= 0) hemi.intensity = Math.max(hemi.intensity, low ? 1.3 : 0.8); // the lamps of the car, on a bridge at night
    if ((k > 0.5 || inCar) && bulbs.length) { const p = pos(), c = sp.inside?.car, L = sp.inside?.L; bulbs.forEach((b, i) => { b.color.copy(LAMP); const o = i - (bulbs.length - 1) / 2; if (c) { const z = o * 5; b.position.set(c.x + z * c.S, c.floor + 1.95, c.z + z * c.C); b.intensity = 2.6; } else if (L) { const [, z] = L.toLocal(p.x, p.z), w = L.toWorld(0, Math.round(z / 6.4 + o) * 6.4), f = sp.find(p.x, p.z, p.y + 0.5, 3); b.position.set(w[0], (f ? f.g + f.f.h : p.y + 3) - 0.9, w[1]); b.intensity = 16; } else b.intensity = 0; }); }
    // nothing above the ground is drawn while the camera is under it
    if (under && (y < -3.4 || inCar)) for (const o of scene.children) if (o.visible && !o.isLight && !o.userData.metro && o.name !== 'combat-fx' && o.position.y > -3 && o !== camera) { o.visible = false; look.hid.push(o); }
  }

  // ---------- pick a station: the screen goes dark, and the player stands on its platform
  function go(s) { if (trip || !game.hero?.alive || game.hero.mode !== 'move') return; const here = spot?.s, mins = here ? Math.max(3, Math.round(far(plans[s.i].x, plans[s.i].z, plans[here.i]) / 620) + 2) : 8; trip = { t: 0, s, mins, done: false }; panel.dark(s.name, here && here !== s ? `${mins} daqiqalik yoʻl` : s.l.name); }
  function arrive(s) {
    const h = game.hero, L = plans[s.i], side = Math.random() < 0.5 ? -1 : 1, [x, z] = L.toWorld(side * 1.9, 8 + Math.random() * 9); ride = null; if (seat) { seat = null; h.act = null; } h.position.set(x, L.y, z); h.heading = L.h + Math.PI; h.vy = 0; h.grounded = true; if (game.look) { game.look.yaw = h.heading; game.look.pitch = 0.12; } sp.near = [L]; state(); undo(); around(h.position, true); scan(h.position, me.now()); run(me.now(), h.position); people.enter(L); game.clock?.run((trip?.mins || 0) / 60, true);
  }
  me.go = go; me.arrive = arrive;
  function travel(dt) { if (!trip) return; trip.t += dt; if (!trip.done && trip.t > 0.6) { trip.done = true; arrive(trip.s); trip.t = 0.6; } if (trip.t > 1.7) { trip = null; panel.dark(null); } }
  const act = () => { if (panel.open) return panel.close(); if (spot && !trip && game.hero?.mode === 'move') panel.show(spot.s); }; panel.onAsk = act;
  const key = (e) => { if (e.code !== 'KeyE' || e.repeat || !game.started || /INPUT|TEXTAREA|SELECT/.test(e.target?.tagName) || panel.open || game.menu?.open) return; if (spot && spot.pay) { e.preventDefault(); act(); } }; addEventListener('keydown', key);

  /** where the player is: in a train, on which floor of which station */
  function state() {
    const h = game.hero, p = h?.position; sp.inside = null; if (!p || h.car) { game.below = game.inMetro = under = false; spot = null; game.root?.classList.remove('tg-metro'); return; } const c = sp.trains.length ? sp.carAt(p.x, p.z, p.y + 0.4, 0.1) : null, q = !c && (p.y < -0.5 || p.y > 3) ? sp.find(p.x, p.z, p.y + 0.4, p.y < 0 ? 7 : 0.6) : null; if (c || (q && (p.y < 0 || q.L.up))) sp.inside = { car: c, L: q?.L || c?.t.L || null, y: p.y, f: q?.f }; under = p.y < -0.6 && (!!sp.inside || p.y < -4); if (under && p.y < -4) sp.deep = q ? q.g : p.y;
    if (c) { const l = c.t.l, st = c.t.state; spot = { s: l.st[st.st >= 0 ? st.st : st.next], car: c, pay: true }; } else if (q && q.L.floors.includes(q.f)) spot = { s: q.L.s, L: q.L, f: q.f, local: [q.a, q.c], pay: q.f.id === 'platform' || q.f.id === 'stairs' || (q.f.id === 'hall' && q.c < q.L.gate) }; else spot = null; game.below = under; game.inMetro = !!sp.inside; game.root?.classList.toggle('tg-metro', !!spot);
  }
  function gates() { // the fare is taken once on the way in
    if (!spot?.L) { if (!spot) paid = null; return; } const inTo = spot.pay; if (inTo && paid === false) { const k = game.plugins.map((p) => p.fine).find(Boolean)?.(FARE) || 0; sound.gate(); game.say(k ? `Metro chiptasi: ${k.toLocaleString('ru')} soʻm` : 'Bu safar tekin kirdingiz', 3); } paid = inTo;
  }

  me.step = (dt) => {
    undo(); if (dead || !game.hero) return; frame++; const h = game.hero, p = h.position, now = me.now(); travel(dt);
    if (frame % 12 === 1) scan(pos(), now); run(now, camera.position);
    if (seat) { seat.t += dt; if (!h.alive || h.mode !== 'move') { h.act = null; seat = null; } else if (seat.t > 0.6 && (game.keys.up || game.keys.down || game.keys.left || game.keys.right || game.keys.hand)) stand(); }
    if (seat) { const a = [p.x, p.y, p.z], turn = bear(seat, h); seat.h += turn; h.heading = wrap(h.heading + turn); h.act = 'sit'; game.carry?.(p.x - a[0], p.y - a[1], p.z - a[2], turn); }
    else if (ride && h.mode !== 'seat') { const a = [p.x, p.y, p.z], turn = bear(ride, h); h.heading = wrap(h.heading + turn); game.carry?.(p.x - a[0], p.y - a[1], p.z - a[2], turn); }
    state(); if (frame % 5 === 0 || !built.size) around(pos()); grow(); gates();
    people.step(dt, { L: spot?.L || spot?.car?.t.L || null, car: spot?.car || null, hold, carry, bear, trains: sp.trains, under, camera });
    // words and sounds
    const c = spot?.car; if (c) { const t = c.t.state, l = c.t.l, nx = l.st[t.next], end = nx.k === 0 || nx.k === l.st.length - 1, e = t.e; if (t.chime) { panel.strip(l, 'Ehtiyot boʻling, eshiklar yopiladi', `Keyingi bekat: ${nx.name}`, 0, true); trains.led('Ehtiyot boʻling, eshiklar yopiladi'); }
      else if (t.st >= 0) { const s = l.st[t.st], ch = s.change >= 0 ? stations[s.change] : null; panel.strip(l, e.last ? 'Oxirgi bekat, poyezd orqaga qaytadi' : ch ? `Bekat. ${ch.l.name}ga oʻtish: ${ch.name}` : 'Bekat', s.name, 0); trains.led(`${s.name} bekati`); }
      else { panel.strip(l, 'Keyingi bekat' + (end ? ' (oxirgi)' : ''), nx.name, 1 - t.left / e.T); trains.led(`Keyingi bekat: ${nx.name}`); }
      if (t.chime && !wasChime) { sound.chime(); sound.announce(nx.name); } wasChime = t.chime; } else if (spot?.f?.id === 'platform' && spot.L) { const l = spot.s.l; panel.strip(l, l.name, spot.s.name); wasChime = false; } else panel.strip(null);
    panel.ask(spot?.pay && !panel.open && !trip && h.alive ? 'Metro sxemasi, tez borish' : null);
    let near = 0, best = null; for (const t of sp.trains) { let d = 1e9; for (const q of t.cars) d = Math.min(d, far(q.x, q.z, p) + Math.abs(q.floor - p.y) * 1.5); const n = c?.t === t ? 1 : clamp(1 - d / (under ? 110 : 90), 0, 1) ** 2; if (n > near) { near = n; best = t; } } const st = best?.state; sound.step(dt, { near, v: st?.v || 0, acc: st?.acc || 0, inside: !!c, under, on: under || near > 0 }); const op = st ? st.open > 0.04 : false; if (best && best === me.last && op !== wasOpen && near > 0.1) sound.doors(near, op); wasOpen = op; me.last = best; if (game.vibe?.sky) game.vibe.sky.mute = under && p.y < -3;
    if (frame % 10 === 0) for (const [i, b] of built) if (far(plans[i].x, plans[i].z, p) < 110) for (const k of b.clocks) { const s = stations[i], end = s.k === (k.dir > 0 ? s.l.st.length - 1 : 0), first = s.k === 0 || s.k === s.l.st.length - 1; B.tick(k, first && !end ? -1 : s.l.wait(s.k, end ? -k.dir : k.dir, now)); } // at the end of a line trains leave from the side where they came in
    if (!hint && sp.near.some((L) => L.exits.some((q) => far(...q.top, p) < 16)) && !h.car) { hint = 1; game.say('Metro bekati. Zinadan yurib tushing yoki chiqing', 5); }
  };
  // the last word before the picture is drawn: people move after the plugins, so who stands in the train is noted here
  // Inside a car there is little room: the camera stays between the walls, whichever way the player looks.
  const eye = new T.Vector3(), aim = new T.Vector3(); let camD = 2.4;
  function inCarCam(dt) { const h = game.hero, c = sp.inside?.car, look = game.look; if (!c || !h || h.mode !== 'move' || !h.alive || !look || game.combat?.aiming) return false;
    const y = Math.max(-0.35, Math.min(0.75, look.pitch)), up = seat ? 1.18 : 1.5, cp = Math.cos(y), dx = -Math.sin(look.yaw) * cp, dz = -Math.cos(look.yaw) * cp, dy = Math.sin(y); aim.set(h.position.x, h.position.y + up, h.position.z);
    const a = aim.x - c.x, b = aim.z - c.z, lx = a * c.C - b * c.S, lz = a * c.S + b * c.C, vx = dx * c.C - dz * c.S, vz = dx * c.S + dz * c.C, to = (p, v, m) => (v > 1e-4 ? (m - p) / v : v < -1e-4 ? (-m - p) / v : 9), z1 = c.cab ? 7.8 : 9.2; let d = Math.min(2.7, to(lx, vx, 0.62), to(lz, vz, z1), dy > 1e-4 ? (2.02 - up) / dy : dy < -1e-4 ? (0.3 - up) / dy : 9); d = Math.max(0.25, d); camD = d < camD ? d : camD + (d - camD) * (1 - Math.exp(-dt * 5));
    eye.set(aim.x + dx * camD, aim.y + dy * camD, aim.z + dz * camD); camera.position.copy(eye); const n = 0.32 * Math.min(1, camD); aim.y += 0.05 * n; camera.lookAt(aim.x - dx * 2, aim.y - dy * 2, aim.z - dz * 2); if (camD < 0.7) { /* very close: look past the shoulder */ camera.position.y += 0.12; } return true; }
  // The arm of the walking camera gives way gently, so a quick turn in a corridor could carry it through the wall for a moment: bring it back on the line to the head.
  city.keepIn = (c, p) => {
    if (!sp.inside) return; const y = p.y + 1.46, ok = (u) => city.roomFor(p.x + (c.x - p.x) * u, y + (c.y - y) * u, p.z + (c.z - p.z) * u) !== false;
    if (ok(1) || !ok(0)) return; let a = 0, b = 1; for (let i = 1; i <= 10; i++) if (!ok(i / 10)) { a = (i - 1) / 10; b = i / 10; break; } for (let i = 0; i < 7; i++) { const m = (a + b) / 2; if (ok(m)) a = m; else b = m; } c.set(p.x + (c.x - p.x) * a, y + (c.y - y) * a, p.z + (c.z - p.z) * a);
  };
  me.camera = (dt) => { const h = game.hero; if (seat) carry(seat, h.position); else if (h && !h.car && h.mode !== 'seat') { ride = hold(h.position); } else ride = null; others(); const own = inCarCam(dt); apply(); return own; };
  // Other players in a moving train: their place arrives a little late, so they are drawn where they stood in the car.
  // ---------- other players in a train. Their news are a moment old, and in that moment the train went on: so their place is worked out
  // inside the car as it stood then, and shown inside the car as it stands now.
  const rel = new WeakMap(), old = {}, tail = {}, nose = {};
  function others() { for (const g of game.others || []) { const k = g.mode === 'move' && sp.trains.length ? hold(g.position) : null; if (k) { if (g.act === 'sit') k.x = Math.sign(k.x) * SEAT_X; rel.set(g, k); } else rel.delete(g); } }
  /** For the multiplayer: somebody was at x, y, z `lag` seconds ago. If that was in a train: { x, z } where that place is now, and the person was moved along; else null */
  me.rider = (c, x, y, z, lag) => {
    const r = rel.get(c); if (r && c.mode === 'move') c.heading += bear(r, c);
    for (const t of sp.trains) {
      const l = t.l, q = l.train(t.state.i, me.now() - lag, old); if (Math.hypot(t.cars[1].x - x, t.cars[1].z - z) > 120) continue;
      for (const [i, k] of t.cars.entries()) {
        const s = q.s + (i - 1.5) * CAR; l.on(q, s - 6.3, tail); l.on(q, s + 6.3, nose); if (Math.abs((tail.y + nose.y) / 2 + 1.1 - y) > 1) continue;
        const h = Math.atan2(nose.x - tail.x, nose.z - tail.z), S = Math.sin(h), C = Math.cos(h), a = x - (tail.x + nose.x) / 2, b = z - (tail.z + nose.z) / 2, u = a * C - b * S, v = a * S + b * C; if (Math.abs(u) > 1.3 || Math.abs(v) > CAR / 2) continue;
        return aboard(c, t, u, v + (i - 1.5) * CAR);
      }
    }
    const last = seats.get(c); if (last && sp.trains.includes(last.t) && last.t.state.v > 1 && performance.now() - last.seen < 9000) return aboard(c, last.t, last.u, last.v, true); // a late message, not a jump from a moving train
    seats.delete(c); if (c.act === 'sit') c.act = null; return null;
  };
  // Where the other player is in the train, u across and v along it. A message that comes late puts them metres off while the train runs: nobody moves faster in a car than they can run.
  const seats = new WeakMap(); function aboard(c, t, u, v, blind) {
    const now = performance.now(); let q = seats.get(c); if (!q || q.t !== t || now - q.at > 3000) seats.set(c, (q = { t, u, v, at: now, seen: now, off: 0 }));
    const dt = Math.min(0.1, (now - q.at) / 1000), d = v - q.v; q.at = now; if (!blind) q.seen = now; if (t.state.v < 1 || Math.abs(d) < 0.3) q.v = v; else { q.off = Math.abs(d) > 4 ? q.off + dt : 0; q.v = q.off > 4 ? v : q.v + clamp(Math.abs(d) > 4 ? 0 : d, -6 * dt, 6 * dt); } q.u = u;
    const i = clamp(Math.floor(q.v / CAR + 2), 0, t.cars.length - 1), k = t.cars[i], w = q.v - (i - 1.5) * CAR, seated = Math.abs(u) > 0.86 && t.state.open < 0.1; if (seated) c.act = 'sit'; else if (c.act === 'sit') c.act = null;
    return { x: k.x + u * k.C + w * k.S, z: k.z - u * k.S + w * k.C };
  }
  me.onReset = () => { ride = null; if (seat) { seat = null; if (game.hero) game.hero.act = null; } trip = null; panel.dark(null); panel.close(); undo(); under = false; };
  const LINE = lines.map((l) => { const a = []; for (let i = 0; i < l.n; i += 8) a.push(l.p[i * 2], l.p[i * 2 + 1]); a.push(l.p.at(-2), l.p.at(-1)); return a; }), draw = (g, X, Y, w, R) => { const p = pos(); g.lineCap = g.lineJoin = 'round'; lines.forEach((l, k) => { const a = LINE[k]; g.beginPath(); let on = false; for (let i = 0; i < a.length; i += 2) { if (R && far(a[i], a[i + 1], p) > R) { on = false; continue; } g[on ? 'lineTo' : 'moveTo'](X(a[i]), Y(a[i + 1])); on = true; } g.strokeStyle = l.color; g.lineWidth = w; g.globalAlpha = 0.85; g.stroke(); g.globalAlpha = 1; }); };
  me.drawMap = (g, X, Y) => { draw(g, X, Y, 4); for (const s of stations) { const L = plans[s.i]; g.beginPath(); g.arc(X(L.x), Y(L.z), 4, 0, 7); g.fillStyle = '#fff'; g.fill(); g.strokeStyle = s.l.color; g.lineWidth = 2.5; g.stroke(); } };
  me.drawMini = (g, X, Y, k) => { const p = pos(); if (under) draw(g, X, Y, 5 / k, 2400); for (const L of plans) for (const q of L.exits) { if (far(q.mid[0], q.mid[1], p) > 900) continue; const x = X(q.mid[0]), y = Y(q.mid[1]); g.beginPath(); g.arc(x, y, 9 / k, 0, 7); g.fillStyle = '#d8262f'; g.fill(); g.save(); g.translate(x, y); g.rotate(-(game.player.heading - Math.PI)); g.fillStyle = '#fff'; g.font = `800 ${13 / k}px "Golos Text",sans-serif`; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillText('M', 0, 0.6 / k); g.restore(); } };
  me.dispose = () => { dead = true; delete city.keepIn; undo(); removeEventListener('keydown', key); people.dispose(); for (const b of built.values()) { scene.remove(b.group); b.dispose(); } for (const q of pieces.values()) { scene.remove(q.group); q.dispose(); } for (const t of pool) t.dispose(); trains.dispose(); B.dispose(); sp.dispose(); sound.dispose(); panel.dispose(); if (game.metro === me) game.metro = null; };
  game.metro = me; return me;
}
