// Mounts the map game into an element. Used by index.html and by the Next.js app.
import { createCity } from './city.js';
import { createMapNames } from './mapnames.js';
import { createCar } from './car.js';
import { NAME } from './name.js';
import { QUALITY } from './look.js';
import { createPost } from './post.js';
import { createPace, gpuInfo } from './pace.js';

const PLACES = [ // [name, lon, lat]
  ['Amir Temur xiyoboni', 69.2806, 41.3098], ['Mustaqillik maydoni', 69.2693, 41.3154], ['Tashkent City', 69.2493, 41.3112], ['Chorsu bozori', 69.2372, 41.3262],
  ['Hazrati Imom majmuasi', 69.2399, 41.3362], ['Teleminora', 69.2868, 41.3448], ['Navoiy teatri', 69.2716, 41.3085], ['Milliy bogʻ', 69.2245, 41.3065],
  ['Milliy stadion (Bunyodkor)', 69.2145, 41.2815], ['Janubiy vokzal', 69.2262, 41.2612], ['Yunusobod', 69.2885, 41.3655], ['Olimpiya stadioni', 69.4255, 41.3200],
];
const HTML = `
<canvas class="tg-view" tabindex="0" aria-label="Toshkentning 3D xaritasi"></canvas>
<div class="tg-hud" hidden>
  <div class="tg-sign"><b id="tg-street">Toshkent</b><span id="tg-dist"></span></div>
  <button class="tg-mini" id="tg-mini" aria-label="Shahar xaritasini ochish"><canvas width="360" height="260"></canvas></button>
  <div class="tg-hurt"></div>
  <div class="tg-life" id="tg-life"><span>Sogʻliq</span><i id="tg-hp"></i><span>Kuch</span><i id="tg-st"></i><span class="tg-c">Mashina</span><i class="tg-c" id="tg-cp"></i></div>
  <div class="tg-mid"><p id="tg-msg" role="status"></p><button id="tg-use" hidden></button></div>
  <div class="tg-speed"><b id="tg-kmh">0</b><span>km/soat</span></div>
  <div class="tg-tools"><button id="tg-more" aria-expanded="false">Menyu</button><h2>Pauza</h2><button id="tg-map">Xarita</button><button id="tg-time">Vaqtni oʻtkazish</button><button id="tg-cam">Kamera</button><button id="tg-fix">Yoʻlga qaytish</button><button id="tg-mute">Ovoz yoniq</button><button id="tg-q"></button></div>
  <p class="tg-keys"></p><div class="tg-land" aria-hidden="true"><b>Toshkent</b><span></span></div>
  <div class="tg-foot"><div id="tg-stick"><i></i></div><div><button data-k="run">Yugurish</button><button data-k="hand">Sakrash</button></div></div>
  <div class="tg-touch"><div><button data-k="left" aria-label="Chapga">◀</button><button data-k="right" aria-label="Oʻngga">▶</button></div><div><button data-k="down" aria-label="Tormoz">Tormoz</button><button data-k="up" aria-label="Gaz">Gaz</button></div></div>
</div>
<div class="tg-start"><h1>${NAME}</h1><p>Butun Toshkent sizniki. Koʻchasi haqiqiy, qoidasi oʻzingizniki.</p><button id="tg-go" disabled><i></i><span>Shahar yuklanmoqda</span></button><p id="tg-err" role="alert"></p></div>
<div class="tg-big" hidden role="dialog" aria-label="Shahar xaritasi"><canvas></canvas><div class="tg-list"><h2>Qayerga boramiz?</h2><div id="tg-places"></div><p>Xaritaning istalgan joyini bossangiz, mashina oʻsha yerga oʻtadi.</p></div><button id="tg-close">Yopish</button></div>
<div class="tg-credit">Xarita: © <a href="https://www.openstreetmap.org/copyright" target="_blank" rel="noopener">OpenStreetMap</a> hissadorlari, Overture Maps <details id="tg-by" hidden><summary>Modellar</summary></details></div>`;

export function startGame({ THREE, root, base = './', GLTFLoader = null, clone = null, makeCar = null }) {
  root.classList.add('tg'); root.innerHTML = HTML;
  const $ = (s) => root.querySelector(s), touch = matchMedia('(pointer: coarse)').matches, still = matchMedia('(prefers-reduced-motion: reduce)').matches;
  if (touch) root.classList.add('tg-coarse');
  const view = $('.tg-view'), ac = new AbortController(), on = (t, e, f, o) => t.addEventListener(e, f, { signal: ac.signal, ...o });
  // Quality: chosen by the player, else by the device and its graphics card; pace.js then trims the picture to what runs smoothly.
  const LEVELS = Object.keys(QUALITY), saved = (() => { try { return localStorage.getItem('toshkent-sifat'); } catch { return null; } })(), probe = document.createElement('canvas').getContext('webgl2'), gpu = probe ? gpuInfo(probe) : { name: '' };
  probe?.getExtension('WEBGL_lose_context')?.loseContext();
  const quality = QUALITY[saved] ? saved : touch || gpu.weak || gpu.soft ? 'low' : 'medium', level = QUALITY[quality];
  let renderer;
  try { renderer = new THREE.WebGLRenderer({ canvas: view, antialias: !level.post, stencil: !level.post, powerPreference: 'high-performance' }); }
  catch { $('#tg-err').textContent = 'Bu brauzerda 3D grafika (WebGL) oʻchirilgan. Boshqa brauzerda ochib koʻring.'; return { stop() {} }; }
  if (gpu.soft) $('#tg-err').textContent = 'Brauzer videokartadan foydalanmayapti, shuning uchun oʻyin sekin boʻladi. Brauzer sozlamalarida grafik tezlashtirishni (hardware acceleration) yoqing.';
  renderer.debug.checkShaderErrors = false; // asking after every shader would make the page wait for the driver
  renderer.toneMapping = THREE.ACESFilmicToneMapping; renderer.shadowMap.enabled = level.shadow > 0; renderer.shadowMap.type = THREE.PCFShadowMap;
  const scene = new THREE.Scene(), cam = new THREE.PerspectiveCamera(58, 1, 0.25, 9000);
  const city = createCity({ THREE, scene, base, quality, renderer, GLTFLoader }), post = createPost({ THREE, renderer, level: level.post, uni: city.uni });
  const dpr = devicePixelRatio || 1, cap = Math.min(Math.max(dpr, quality === 'high' ? 1.25 : 1), level.ratio), pace = createPace({ gl: renderer.getContext(), low: Math.min(0.62, cap), high: cap, start: Math.min(1, cap), apply: ({ stage }) => { size(); post.lite(stage > 0); city.ease(stage > 1); } });
  let wide = 58, zoom_ = 0;
  const size = () => { const w = root.clientWidth || 1, h = root.clientHeight || 1; renderer.setPixelRatio(pace.ratio); renderer.setSize(w, h, false); post.size(w, h, pace.ratio); cam.aspect = w / h; wide = w < h ? 72 : 58; cam.fov = wide + zoom_; cam.updateProjectionMatrix(); };
  const ro = new ResizeObserver(size); ro.observe(root); size();

  const cars = [], parked = [], plugins = [], markers = []; // cars: every car in the city; parked: those the game itself steps
  let car, hero = null, crowd = null, voice = null, quiet = false, held = false, yaw = 0, pitch = 0.16, drift = 9, focus = new THREE.Vector3(), stick = { x: 0, y: 0 }, msgT = 0, hurt = 0, seatedWas = null, mode = 'intro', camMode = 0, ti = 0, paused = false, drop = null, keysT = 0, surge = 0, slow = 0, focY = null, clockT = 1e9, lampsOn = null, dead = false, last = 0, target = null, frames = 0, warm = 0, settle = 0, roadT = 0;
  // The clock of the city, moved on by vibe/vibe.js; missions may set it with setTime('day' | 'evening' | 'night').
  const HOUR = { day: 11, evening: 17.6, night: 21.5 }, clock = { rain: 0, wet: 0, hour: 17.1,
    run(h, now = false) { clock.hour = (clock.hour + h) % 24; clockT += h; if (!now && clockT < 0.006 && Math.abs(clock.wet - city.uni.wet.value) < 0.02) return; clockT = 0; city.setClock(clock.hour, clock.rain, clock.wet, now); const n = city.uni.night.value; ti = n > 0.8 ? 2 : n > 0.2 ? 1 : 0; const l = n > 0.2 || clock.rain > 0.5; if (l !== lampsOn) { lampsOn = l; car?.lights?.(l); } } };
  const TIME = [['day'], ['evening'], ['night']], intro = { x: 0, z: 0 }, keys = {}, eye = new THREE.Vector3(), look = new THREE.Vector3(), want = new THREE.Vector3();
  const setTime = (i) => { clock.hour = HOUR[typeof i === 'string' ? i : TIME[i][0]]; clock.run(0, true); };

  // ---------- city map
  let img, span, names = null; const tiny = matchMedia('(pointer: coarse), (max-width: 620px), (max-height: 480px)');
  const DARK = { bg: '#171c22', land: '#20262d', park: '#29402f', water: '#27566c', edge: '#0d1014', road: '#8b9198', main: '#c9ced3' }, LIGHT = { bg: '#cdbf9f', land: '#e9e0cc', park: '#a9c08a', water: '#3aa0b0', edge: '#8a7f6b', road: '#fff', main: '#f2b63c' };
  const drawMap = (g, X, Y, s, big) => { // X, Y: world -> canvas
    const m = city.meta, C = big ? LIGHT : DARK, path = (f, close) => { g.beginPath(); for (let i = 0; i < f.length; i += 2) g[i ? 'lineTo' : 'moveTo'](X(f[i]), Y(f[i + 1])); if (close) g.closePath(); };
    g.fillStyle = C.land; for (const p of m.city) { path(p, 1); g.fill(); }
    g.fillStyle = C.park; for (const p of m.parks) { path(p, 1); g.fill(); }
    g.fillStyle = g.strokeStyle = C.water; for (const p of m.water) { path(p, 1); g.fill(); } g.lineWidth = Math.max(1, 14 * s); for (const p of m.canals) { path(p); g.stroke(); }
    g.lineJoin = g.lineCap = 'round';
    if (big) names?.small(g, X, Y, s, bigC.clientWidth, bigC.clientHeight);
    for (const [w, c, k] of [[26, C.edge, 0], [16, C.road, 1]]) for (const [r, p] of m.roads) { g.strokeStyle = k && r === 6 ? C.main : c; g.lineWidth = Math.max(k ? 0.8 : 1.4, w * s * (r - 2) * 0.55); path(p); g.stroke(); }
  };
  const bigC = $('.tg-big canvas'), v = { x: 2500, z: 1500, s: 0 };
  const KEYS_CAR = [['W A S D', 'haydash'], ['Boʻshliq', 'qoʻl tormozi'], ['F', 'tushish'], ['Q', 'radio'], ['H', 'signal'], ['C', 'kamera'], ['R', 'tuzatish'], ['M', 'xarita'], ['Esc', 'menyu']], KEYS_FOOT = [['W A S D', 'yurish'], ['Shift', 'tez yugurish'], ['Boʻshliq', 'sakrash'], ['F', 'mashinaga oʻtirish'], ['1-5', 'qurol'], ['C', 'kamera'], ['M', 'xarita'], ['Esc', 'menyu']];
  function paintBig() {
    const dpr = Math.min(devicePixelRatio || 1, 2), W = bigC.clientWidth, H = bigC.clientHeight; if (!W) return; bigC.width = W * dpr; bigC.height = H * dpr;
    if (!v.s) v.s = Math.min(W / 34500, H / 30500);
    const g = bigC.getContext('2d'), X = (x) => W / 2 + (x - v.x) * v.s, Y = (z) => H / 2 + (z - v.z) * v.s; g.scale(dpr, dpr); g.fillStyle = '#cdbf9f'; g.fillRect(0, 0, W, H); drawMap(g, X, Y, v.s, 1);
    const text = (t, x, y, f, c) => { g.font = f; g.textAlign = 'center'; g.lineWidth = 4; g.strokeStyle = 'rgba(255,250,238,.9)'; g.lineJoin = 'round'; g.strokeText(t, x, y); g.fillStyle = c; g.fillText(t, x, y); names?.book(t, x, y - 5, f, g); }; names?.start();
    // a label is left out where it would cover another one; the marks of missions come first, then where the player is
    const put = [], room = (t, x, y, f) => { g.font = f; const w = g.measureText(t).width / 2 + 4, r = [x - w, y - 14, x + w, y + 4]; if (put.some((q) => q[0] < r[2] && q[2] > r[0] && q[1] < r[3] && q[3] > r[1])) return false; put.push(r); return true; }, F14 = '600 14px "Golos Text", sans-serif', F13 = '600 13px "Golos Text", sans-serif', zoomed = v.s > 0.045;
    for (const m of markers) { const x = X(m.x), y = Y(m.z); if (m.label) room(m.label, x, y - 14, F14); put.push([x - 10, y - 10, x + 10, y + 10]); } { const p = me().position, x = X(p.x), y = Y(p.z); put.push([x - 11, y - 11, x + 11, y + 11]); }
    for (const [n, lo, la] of PLACES) { const [x, z] = city.lonLat(lo, la), a = X(x), b = Y(z); g.fillStyle = '#123c8c'; g.beginPath(); g.arc(a, b, 5, 0, 7); g.fill(); g.strokeStyle = '#fff'; g.lineWidth = 2; g.stroke(); if (zoomed) for (const y of [b - 11, b + 19]) if (room(n, a, y, F13)) { text(n, a, y, F13, '#123c8c'); break; } }
    for (const d of city.meta.districts) { const x = X(d[1]), y = Y(d[2]); if (room(d[0], x, y, F14)) text(d[0], x, y, F14, '#51482f'); }
    for (const m of markers) names?.book(m.label || '', X(m.x), Y(m.z) - 8, '600 14px "Golos Text", sans-serif', g);
    for (const p of plugins) p.drawMap?.(g, X, Y);
    names?.big(g, X, Y, v.s, W, H); g.textBaseline = 'alphabetic';
    for (const m of markers) { spot(g, X(m.x), Y(m.z), 9, m.color || '#f5b83d'); if (m.label) text(m.label, X(m.x), Y(m.z) - 14, '600 14px "Golos Text", sans-serif', '#14213d'); }
    if (car) { const p = me(); if (p !== car) spot(g, X(car.position.x), Y(car.position.z), 6); arrow(g, X(p.position.x), Y(p.position.z), p.heading, 11); }
  }
  const locked = () => plugins.some((p) => p.locked);
  const seated = () => !hero || !!hero.car && hero.mode !== 'toCar', driving = () => !hero || (hero.mode === 'seat' && hero.alive), me = () => (seated() ? car : hero);
  function spot(g, x, y, r, c = '#0e8f97') { g.beginPath(); g.arc(x, y, r, 0, 7); g.fillStyle = c; g.strokeStyle = '#fff'; g.lineWidth = 2.5; g.fill(); g.stroke(); }
  function arrow(g, x, y, h, r) { g.save(); g.translate(x, y); g.rotate(Math.PI - h); g.beginPath(); g.moveTo(0, -r); g.lineTo(r * 0.75, r * 0.8); g.lineTo(0, r * 0.4); g.lineTo(-r * 0.75, r * 0.8); g.closePath(); g.fillStyle = '#d8322a'; g.strokeStyle = '#fff'; g.lineWidth = 2.5; g.stroke(); g.fill(); g.restore(); }
  function makeMini() { span = { x: -14000, z: -18000, s: 0.075 }; img = document.createElement('canvas'); img.width = 36000 * span.s; img.height = 37000 * span.s; const g = img.getContext('2d'); g.fillStyle = DARK.bg; g.fillRect(0, 0, img.width, img.height); drawMap(g, (x) => (x - span.x) * span.s, (z) => (z - span.z) * span.s, span.s); }
  function mini() {
    const c = $('#tg-mini canvas'), g = c.getContext('2d'), who = me(), k = 2.1, p = who.position; g.setTransform(1, 0, 0, 1, 0, 0); g.fillStyle = DARK.bg; g.fillRect(0, 0, 360, 260);
    g.translate(180, 165); g.rotate(who.heading - Math.PI); g.scale(k, k); g.drawImage(img, -(p.x - span.x) * span.s, -(p.z - span.z) * span.s); if (names) { g.save(); g.setTransform(1, 0, 0, 1, 0, 0); names.mini(g, p, who.heading - Math.PI, span.s * k, 360, 260, 180, 165, $('#tg-street').textContent, tiny.matches); g.restore(); } for (const q of plugins) q.drawMini?.(g, (x) => (x - p.x) * span.s, (z) => (z - p.z) * span.s, k); if (who !== car) spot(g, (car.position.x - p.x) * span.s, (car.position.z - p.z) * span.s, 4); for (const m of markers) { let dx = (m.x - p.x) * span.s, dz = (m.z - p.z) * span.s; const l = Math.hypot(dx, dz), q = Math.min(1, 52 / (l || 1)); spot(g, dx * q, dz * q, 5, m.color || '#f5b83d'); } g.setTransform(1, 0, 0, 1, 0, 0); arrow(g, 180, 165, Math.PI, 15);
  }
  const map = (open) => { if (open) free(); $('.tg-big').hidden = !open; $('.tg-tools').style.visibility = open ? 'hidden' : ''; for (const k in keys) keys[k] = 0; if (open) { const p = me().position; v.s = 0.09; v.x = p.x; v.z = p.z; paintBig(); $('#tg-close').focus(); } else view.focus(); };
  let drag = null; const ptr = new Map();
  on(bigC, 'pointerdown', (e) => { bigC.setPointerCapture(e.pointerId); ptr.set(e.pointerId, [e.offsetX, e.offsetY]); drag = { x: e.offsetX, y: e.offsetY, m: ptr.size > 1 ? 99 : 0 }; });
  on(bigC, 'pointermove', (e) => { const o = ptr.get(e.pointerId); if (!o) return; const n = [e.offsetX, e.offsetY];
    if (ptr.size === 2) { const q = [...ptr].find(([k]) => k !== e.pointerId)[1], a = Math.hypot(o[0] - q[0], o[1] - q[1]), b = Math.hypot(n[0] - q[0], n[1] - q[1]); zoom(b / (a || 1), (n[0] + q[0]) / 2, (n[1] + q[1]) / 2); drag.m = 99; } else { v.x -= (n[0] - o[0]) / v.s; v.z -= (n[1] - o[1]) / v.s; drag.m += Math.abs(n[0] - o[0]) + Math.abs(n[1] - o[1]); }
    ptr.set(e.pointerId, n); paintBig(); });
  const up = (e) => { if (ptr.delete(e.pointerId) && !ptr.size && drag.m < 8 && e.type === 'pointerup') go(v.x + (e.offsetX - bigC.clientWidth / 2) / v.s, v.z + (e.offsetY - bigC.clientHeight / 2) / v.s); };
  on(bigC, 'pointerup', up); on(bigC, 'pointercancel', up);
  const zoom = (f, px, py) => { const s = Math.min(1.2, Math.max(0.008, v.s * f)), dx = px - bigC.clientWidth / 2, dy = py - bigC.clientHeight / 2; v.x += dx / v.s - dx / s; v.z += dy / v.s - dy / s; v.s = s; };
  on(bigC, 'wheel', (e) => { e.preventDefault(); zoom(Math.exp(-e.deltaY * 0.0015), e.offsetX, e.offsetY); paintBig(); }, { passive: false });
  const go = (x, z) => { if (plugins.some((p) => p.canTravel?.() === false)) return map(false); travel(x, z); }; // asked by the player, a mission may refuse
  function travel(x, z) { const p = me()?.position; target = { x, z, t: 0, far: !!p && Math.hypot(p.x - x, p.z - z) > 700 }; map(false); }
  function land(force) { // put the car on the closest real street once tiles are there
    if (!city.loaded(target.x, target.z) && !force) return false;
    const big = city.nearestRoad(target.x, target.z, 3), any = city.nearestRoad(target.x, target.z, 1), r = big && (big.dist < 220 || !any) && !target.near ? big : any; if (!r) return false;
    car.reset(r.x, r.z, r.heading); car.lights?.(!!lampsOn);
    if (hero && !seated()) { const s = Math.sin(r.heading), c = Math.cos(r.heading); hero.revive(r.x - c * 2.4 - s * 1.6, r.z + s * 2.4 - c * 1.6, r.heading); }
    yaw = r.heading; pitch = 0.16; focus.copy(car.position); if (mode === 'drive' && target.far) fall(1); target = null; eye.set(0, 0, 0); for (const p of plugins) p.onReset?.(); return true;
  }

  // ---------- input
  const KEY = { KeyW: 'up', ArrowUp: 'up', KeyS: 'down', ArrowDown: 'down', KeyA: 'left', ArrowLeft: 'left', KeyD: 'right', ArrowRight: 'right', Space: 'hand' };
  on(window, 'keydown', (e) => { if (mode !== 'drive' || /INPUT|TEXTAREA|SELECT/.test(e.target?.tagName)) return; if (drop && !e.repeat) drop.t = Math.max(drop.t, DROP * 3); if (e.code === 'Escape') return $('.tg-big').hidden ? pause(!paused) : map(false); if (paused) return; if (e.code === 'KeyM' && !e.repeat) return map($('.tg-big').hidden); if (!$('.tg-big').hidden) return;
    if (KEY[e.code]) { keys[KEY[e.code]] = 1; e.preventDefault(); } else if (e.code.startsWith('Shift')) keys.run = 1; else if (e.repeat) return; else if (e.code === 'KeyF') use(); else if (e.code === 'KeyH') keys.horn = 1; else if (e.code === 'KeyC') camMode = (camMode + 1) % 3; else if (e.code === 'KeyR') fix(); });
  on(window, 'keyup', (e) => { if (KEY[e.code]) keys[KEY[e.code]] = 0; if (e.code.startsWith('Shift')) keys.run = 0; if (e.code === 'KeyH') keys.horn = 0; }); on(window, 'blur', () => { for (const k in keys) keys[k] = 0; });
  root.querySelectorAll('[data-k]').forEach((b) => { const k = b.dataset.k; on(b, 'pointerdown', (e) => { e.preventDefault(); b.setPointerCapture(e.pointerId); keys[k] = 1; }); for (const t of ['pointerup', 'pointercancel', 'lostpointercapture']) on(b, t, () => (keys[k] = 0)); on(b, 'contextmenu', (e) => e.preventDefault()); });
  const fix = () => { const p = me().position; target = { x: p.x, z: p.z, t: 0, near: 1 }; };
  const say = (t, s = 3) => { $('#tg-msg').textContent = t; msgT = s; };
  function take(c) { c.taken = true; if (!parked.includes(c)) parked.push(c); car = c; c.camera = cam; c.start?.(); c.audio?.mute?.(quiet); c.lights?.(!!lampsOn); for (const p of plugins) p.onTake?.(c); }
  const closest = () => { let b = null, d = 1e9; for (const c of cars) if (!c.locked) { const e = c.position.distanceTo(hero.position); if (e < d && hero.canEnter(c)) { d = e; b = c; } } return b; };
  const use = () => { if (!hero || !hero.alive || locked()) return; if (hero.mode === 'seat') { if (!hero.exit()) say('Avval mashinani toʻxtating'); } else { const c = closest(); if (c) { if (c !== car) take(c); hero.enter(c); return; } } if (hero.mode === 'move') say('Mashinaga yaqinroq boring'); };
  on($('#tg-use'), 'click', () => { use(); view.focus(); });
  on($('#tg-mute'), 'click', () => { if (held) { held = false; car.start?.(); voice?.unlock(); } else quiet = !quiet; car.audio?.mute(quiet); voice?.volume(quiet ? 0 : 0.9); sound(); view.focus(); });
  const sound = () => { const t = held ? 'Ovozni yoqish' : quiet ? 'Ovoz oʻchiq' : 'Ovoz yoniq', b = $('#tg-mute'); if (b.textContent !== t) b.textContent = t; };
  $('#tg-q').textContent = 'Sifat: ' + level.name; on($('#tg-q'), 'click', () => { const n = LEVELS[(LEVELS.indexOf(quality) + 1) % LEVELS.length]; try { localStorage.setItem('toshkent-sifat', n); } catch { /* storage is off */ } say(`Sifat: ${QUALITY[n].name}. Sahifani yangilang.`, 5); });
  let turn = null; on(view, 'contextmenu', (e) => e.preventDefault());
  on(view, 'pointerdown', (e) => { turn = [e.pointerId, e.clientX, e.clientY]; view.setPointerCapture(e.pointerId); });
  on(view, 'pointermove', (e) => { if (!turn || turn[0] !== e.pointerId) return; yaw -= (e.clientX - turn[1]) * 0.0055; pitch = Math.min(1.1, Math.max(-0.12, pitch + (e.clientY - turn[2]) * 0.004)); turn = [e.pointerId, e.clientX, e.clientY]; drift = 0; });
  for (const t of ['pointerup', 'pointercancel']) on(view, t, () => (turn = null));
  const pad = $('#tg-stick'), push = (e) => { const b = pad.getBoundingClientRect(), x = ((e.clientX - b.left) / b.width) * 2 - 1, y = ((e.clientY - b.top) / b.height) * 2 - 1, l = Math.max(1, Math.hypot(x, y)); stick = { x: x / l, y: y / l }; pad.firstChild.style.transform = `translate(${stick.x * 36}px,${stick.y * 36}px)`; };
  on(pad, 'pointerdown', (e) => { e.preventDefault(); pad.setPointerCapture(e.pointerId); push(e); }); on(pad, 'pointermove', (e) => { if (pad.hasPointerCapture(e.pointerId)) push(e); });
  for (const t of ['pointerup', 'pointercancel', 'lostpointercapture']) on(pad, t, () => { stick = { x: 0, y: 0 }; pad.firstChild.style.transform = ''; });
  // Esc: the pause menu. The browser itself frees the mouse on Esc, so losing the mouse opens the menu as well.
  const grab = () => { if (touch || mode !== 'drive' || document.pointerLockElement === view || !view.requestPointerLock) return; try { view.requestPointerLock()?.catch?.(() => {}); } catch { /* the drag-look still works */ } };
  const free = () => { if (document.pointerLockElement) { let_ = true; document.exitPointerLock(); } }; let let_ = false;
  const more = (open) => { paused = open; root.classList.toggle('tg-paused', open); $('.tg-tools').classList.toggle('on', open); $('#tg-more').setAttribute('aria-expanded', open); $('#tg-more').textContent = open ? 'Davom etish' : 'Menyu'; if (open) { for (const k in keys) keys[k] = 0; free(); $('#tg-more').focus(); } };
  const pause = (open) => { more(open); if (!open) { view.focus(); grab(); } };
  on(document, 'pointerlockchange', () => { const l = document.pointerLockElement === view; root.classList.toggle('tg-lock', l); if (!l && !let_ && mode === 'drive' && $('.tg-big').hidden && !paused) more(true); let_ = false; if (l) turn = null; });
  on(window, 'resize', () => { if (!$('.tg-big').hidden) paintBig(); });
  on(view, 'click', grab); on($('#tg-more'), 'click', (e) => { e.stopPropagation(); pause(!paused); }, { capture: true });
   on($('.tg-tools'), 'click', (e) => { if (e.target.id !== 'tg-more') more(false); }, { capture: true }); // first, so that a field a button opens (chat) can take the focus
  on($('#tg-map'), 'click', () => map(true)); on($('#tg-mini'), 'click', () => map(true)); on($('#tg-close'), 'click', () => map(false));
  on($('#tg-time'), 'click', () => { clock.hour += 3; clock.run(0, true); view.focus(); }); on($('#tg-cam'), 'click', () => { camMode = (camMode + 1) % 3; view.focus(); }); on($('#tg-fix'), 'click', () => { fix(); view.focus(); });
  PLACES.forEach(([n, lo, la]) => { const b = document.createElement('button'); b.textContent = n; on(b, 'click', () => go(...city.lonLat(lo, la))); $('#tg-places').append(b); });
  on($('#tg-go'), 'click', () => { mode = 'drive'; fall(3); grab(); $('.tg-start').hidden = true; $('.tg-hud').hidden = false; car.start?.(); voice?.unlock(); view.focus(); });

  // ---------- frame
  const inside = (f, x, z) => { let r = false; for (let i = 0, j = f.length - 2; i < f.length; j = i, i += 2) if (f[i + 1] > z !== f[j + 1] > z && x < ((f[j] - f[i]) * (z - f[i + 1])) / (f[j + 1] - f[i + 1]) + f[i]) r = !r; return r; };
  function walkCam(dt) {
    const p = hero.position, doll = hero.mode === 'ragdoll' && hero.ragdoll?.p?.mid; want.copy(doll ? doll.x : p); want.y += doll ? 0.5 : 1.46; if (focus.distanceToSquared(want) > 400) focus.copy(want); focus.lerp(want, 1 - Math.exp(-dt * 10));
    drift += dt; if (drift > 2.5 && hero.speed > 1 && hero.mode === 'move') { const d = Math.atan2(Math.sin(hero.heading - yaw), Math.cos(hero.heading - yaw)); if (Math.abs(d) < 2.4) yaw += d * Math.min(1, dt * 0.9); }
    const D = [3.8, 6.8, 2.3][camMode] + Math.max(0, (hero.speed || 0) - 4) * 0.12, side = camMode === 1 ? 0 : 0.4, c = Math.cos(pitch), dx = -Math.sin(yaw) * c, dz = -Math.cos(yaw) * c, dy = Math.sin(pitch); let k = D;
    for (let s = 0.6; s <= D; s += 0.3) { const y = focus.y + dy * s - p.y; if (y < 2.5 && city.collide(focus.x + dx * s, focus.z + dz * s, 0.25, p.y > 2.5 ? 9 : Math.max(0, p.y + y - 0.3))) { k = Math.max(0.5, s - 0.3); break; } }
    const rx = -Math.cos(yaw) * side * Math.min(1, k / 1.5), rz = Math.sin(yaw) * side * Math.min(1, k / 1.5); cam.position.set(focus.x + dx * k + rx, focus.y + dy * k, focus.z + dz * k + rz); cam.position.y = Math.max(cam.position.y, city.heightAt(cam.position.x, cam.position.z, p.y + 0.5) + 0.3); look.set(focus.x + rx, focus.y, focus.z + rz); cam.lookAt(look); eye.set(0, 0, 0);
    if (!still) { const n = last * 0.001, a = 0.0011 + Math.min(7, hero.speed || 0) * 0.0006, w = 1.1 + Math.min(7, hero.speed || 0) * 0.9; cam.rotateX(Math.sin(n * w * 1.7) * a); cam.rotateY(Math.sin(n * w + 1) * a); } // held by hand
  }
  // the view widens with speed, so that speed is felt
  function widen(dt) { const sp = seated() ? Math.abs(car.speed) : 0, w = Math.min(15, Math.max(0, sp - 6) * 0.42) * (camMode === 2 ? 0.5 : 1), z = zoom_ + (w - zoom_) * (1 - Math.exp(-dt * 2.6)); if (Math.abs(z - zoom_) < 0.004) return; zoom_ = z; cam.fov = wide + z; cam.updateProjectionMatrix(); }
  function camera(dt) {
    car.inside = false; for (const p of plugins) if (p.camera?.(dt)) { eye.set(0, 0, 0); return; } widen(dt); if (!seated()) return walkCam(dt);
    carCam(dt);
  }
  const turnTo = (a, b) => Math.atan2(Math.sin(b - a), Math.cos(b - a)), ease = (u) => { u = Math.min(1, Math.max(0, u)); return u * u * (3 - 2 * u); };
  // Behind the car, but free: the mouse looks around, and after a moment the view swings back behind. In bends it lags, so the car is seen from the side.
  function carCam(dt) {
    const p = car.position, sp = Math.abs(car.speed), len = car.size?.length || 4.4, v3 = car.velocity; drift += dt; slow += (sp - slow) * (1 - Math.exp(-dt * 1.8)); surge += (Math.min(1.3, Math.max(-1, (sp - slow) * 0.24)) - surge) * (1 - Math.exp(-dt * 5));
    if (drift > 1.3) { let to = car.heading; if (v3 && car.speed > 6) to += turnTo(car.heading, Math.atan2(v3.x, v3.z)) * 0.45; yaw += turnTo(yaw, to) * (1 - Math.exp(-dt * (camMode === 2 ? 9 : 1.7 + Math.min(30, sp) * 0.15))); pitch += ((camMode === 2 ? 0.03 : 0.15) - pitch) * (1 - Math.exp(-dt * 2)); }
    const cp = Math.cos(pitch), fx = Math.sin(yaw), fz = Math.cos(yaw), amp = still ? 0 : Math.min(0.32, (car.shake || 0) * 0.22) + Math.max(0, sp - 26) * 0.0011, n = last * 0.001, jx = Math.sin(n * 47) * amp, jy = Math.sin(n * 61 + 2) * amp;
    if (camMode === 2) { const s = Math.sin(car.heading), c = Math.cos(car.heading); cam.position.set(p.x + s, p.y + 1.35 + jy * 0.4, p.z + c); cam.lookAt(p.x + s + fx * cp * 30, p.y + 1.35 - Math.sin(pitch) * 30, p.z + c + fz * cp * 30); focY = null; return; }
    const top = Math.max(1.05, (car.size?.height || 1.5) * 0.78), D = Math.max(4.1, len * (camMode ? 2.3 : 1.22) + 0.6) + surge + sp * 0.012; focY = focY === null || Math.abs(focY - p.y) > 2.5 ? p.y : focY + (p.y - focY) * (1 - Math.exp(-dt * 9)); focus.set(p.x, focY + top, p.z);
    const dy = Math.sin(pitch + (camMode ? 0.14 : 0)); let k = D; for (let s = 1.4; s <= D; s += 0.4) if (focus.y + dy * s - p.y < 2.5 && city.collide(p.x - fx * cp * s, p.z - fz * cp * s, 0.4, Math.max(0, p.y))) { k = Math.max(1.8, s - 0.5); break; }
    want.set(focus.x - fx * cp * k, focus.y + dy * k + 0.35, focus.z - fz * cp * k); want.y = Math.max(want.y, city.heightAt(want.x, want.z, p.y + 1) + 0.5); cam.position.copy(want); cam.position.y += jy; cam.lookAt(focus.x + fx * 1.5 + jx * 0.4, focus.y + 0.3, focus.z + fz * 1.5);
  }
  // Coming down from the sky in jumps, onto the hero: how the game opens, and how far journeys end.
  const DROP = 0.95, HIGH = [430, 170, 62]; let landQ = null;
  function fall(n) { if (still) return; drop = { t: DROP * (3 - n), k: -1 }; root.classList.add('tg-drop'); }
  function fallCam(dt) {
    drop.t += dt; const u = drop.t / DROP, i = Math.min(3, Math.floor(u)), p = me().position; if (i !== drop.k) { drop.k = i; voice?.whoosh?.(); if (i < 3) voice?.thud?.(5); else { $('.tg-land span').textContent = $('#tg-street').textContent; $('.tg-land').classList.add('on'); setTimeout(() => { if (!dead) $('.tg-land').classList.remove('on'); }, 4200); } }
    landQ ??= { p: new THREE.Vector3(), q: new THREE.Quaternion() }; landQ.p.copy(cam.position); landQ.q.copy(cam.quaternion); const h0 = i ? HIGH[Math.min(i, 3) - 1] * 0.94 : HIGH[0] * 1.25, h1 = i < 3 ? HIGH[i] * (1 - 0.06 * (u - i)) : 0, f = u - i, fx = Math.sin(yaw), fz = Math.cos(yaw);
    const h = i < 3 ? h0 + (h1 - h0) * ease(f / 0.28) : HIGH[2] * 0.94; cam.position.set(p.x - fx * h * 0.03, p.y + h, p.z - fz * h * 0.03); cam.up.set(fx, 0, fz); cam.lookAt(p.x, p.y, p.z); cam.up.set(0, 1, 0);
    if (i === 3) { const e = ease((drop.t - DROP * 3) / 1.15); cam.position.lerp(landQ.p, e); cam.quaternion.slerp(landQ.q, Math.min(1, e * 1.05)); if (e >= 1) { drop = null; root.classList.remove('tg-drop'); } }
  }
  function play(dt) {
    if (hero && car.physics && !car.wrecked) car.physics.engineOn = seated();
    const hold = locked() || !!drop;
    car.step(dt, driving() ? hold ? { throttle: 0, brake: 0, steer: 0, handbrake: 0 } : { throttle: keys.up ? 1 : 0, brake: keys.down ? 1 : 0, steer: (keys.left ? 1 : 0) - (keys.right ? 1 : 0), handbrake: keys.hand ? 1 : 0, horn: !!keys.horn } : { throttle: 0, brake: 0, steer: 0, handbrake: 1 });
    for (const c of parked) if (c !== car) { if (c.physics && !c.wrecked) c.physics.engineOn = false; c.step(dt, { throttle: 0, brake: 0, steer: 0, handbrake: 1 }); }
    for (const p of plugins) p.step?.(dt);
    if (!hero) return;
    let x = (keys.right ? 1 : 0) - (keys.left ? 1 : 0) + stick.x, y = (keys.up ? 1 : 0) - (keys.down ? 1 : 0) - stick.y; const l = Math.max(1, Math.hypot(x, y)), s = Math.sin(yaw), c = Math.cos(yaw); x /= l; y /= l; if (hold) x = y = 0;
    hero.step(dt, { x: s * y - c * x, z: c * y + s * x, gait: keys.run ? 'sprint' : 'run', jump: !!keys.hand && !hero.car && !hold });
    crowd?.step(dt, { center: me().position, camera: cam, cars, hero });
    hurt = Math.max(0, hurt - dt * 0.55); if (msgT > 0 && (msgT -= dt) <= 0) $('#tg-msg').textContent = '';
  }
  function status() {
    const sit = seated(), w = (id, v) => $(id).style.setProperty('--v', Math.max(0, v) / 100), hud = $('.tg-hud'), b = $('#tg-use'); w('#tg-cp', car.health ?? 100);
    if (seatedWas !== sit) { seatedWas = sit; hud.classList.toggle('tg-walk', !sit); for (const k in keys) keys[k] = 0; stick = { x: 0, y: 0 }; $('.tg-keys').innerHTML = (sit ? KEYS_CAR : KEYS_FOOT).map(([k, t]) => `<b>${k}</b><span>${t}</span>`).join(''); keysT = 8; $('.tg-keys').classList.add('on'); }
    held = !quiet && car.audio?.state === 'blocked'; sound(); if (!hero) { $('#tg-life').hidden = true; return; }
    w('#tg-hp', hero.health); w('#tg-st', hero.stamina); $('.tg-hurt').style.opacity = Math.max(hurt, hero.health < 35 ? 0.5 - hero.health / 90 : 0);
    let near; const t = !hero.alive ? '' : hero.mode === 'seat' ? (Math.abs(car.speed) < 1 ? (car.bike ? 'Mototsikldan tushish' : 'Mashinadan tushish') : '') : hero.mode === 'move' && !locked() && (near = closest()) ? (near.bike ? 'Mototsiklga oʻtirish' : 'Mashinaga oʻtirish') : ''; b.hidden = !t; if (t) b.textContent = t + (touch ? '' : ' (F)');
    if (keysT > 0 && !drop && (keysT -= 0.05) <= 0) $('.tg-keys').classList.remove('on');
    if (msgT <= 0) $('#tg-msg').textContent = sit && car.wrecked ? 'Mashina yonib boʻldi. Tuzatish: Yoʻlga qaytish' : sit && car.burning ? 'Dvigatel yonyapti, toʻxtab uzoqlashing' : sit && car.flipped && !car.bike ? 'Mashina agʻdarildi. Turgʻazish: Yoʻlga qaytish' : sit && car.flats?.some((f) => f > 0.5) ? 'Balon teshilgan' : '';
  }
  // The car and the person are separate modules with their own files; without them the map still works with a simple car.
  async function cast() {
    const load = (u) => import(/* webpackIgnore: true */ /* turbopackIgnore: true */ new URL(base + u, document.baseURI).href), o = { THREE, GLTFLoader, scene, city, camera: cam, light: quality === 'low' };
    const [a, b] = await Promise.allSettled([
      (async () => { const c = makeCar ? makeCar({ ...o, base }) : (await load('car/car.js')).createCar(o); await c.ready; return c; })(),
      (async () => { const [m, v] = await Promise.all([load('character/character.js'), load('character/sound.js')]); voice = v.createCharacterSound(); const h = m.createCharacter({ ...o, base: base + 'character/', sound: voice }); await h.ready; return h; })()]);
    if (a.status === 'rejected') console.warn('car', a.reason); if (b.status === 'rejected') console.warn('character', b.reason);
    car = a.value || createCar(o); car.lights?.(!!lampsOn); cars.push(car); parked.push(car); hero = b.value || null; if (!hero) return; hero.cars = cars;
    if (clone) load('character/crowd.js').then((m) => { crowd = m.createCrowd({ ...o, clone, base: base + 'character/', count: touch ? 7 : 16 }); }).catch((e) => console.warn('crowd', e));
    hero.onHurt = ({ amount }) => { hurt = Math.min(1, hurt + amount / 45); }; hero.onStruck = ({ kmh }) => say(`Mashina ${Math.round(kmh)} km/soat tezlikda urdi`);
  }
  // Extra modules (traffic, missions): plugins.json lists files; each exports create(game) -> { step(dt), onTake(car), onReset(), dispose() }
  const api = { THREE, GLTFLoader, clone, scene, city, camera: cam, renderer, base, root, touch, cars, markers, plugins, say, travel, setTime, clock, keys, get mode() { return mode; }, look: { get yaw() { return yaw; }, set yaw(v) { yaw = v; drift = 0; }, get pitch() { return pitch; }, set pitch(v) { pitch = Math.min(1.1, Math.max(-0.9, v)); drift = 0; } }, get hud() { return $('.tg-hud'); }, get car() { return car; }, get hero() { return hero; }, get crowd() { return crowd; }, get player() { return me(); }, get driving() { return driving(); }, get time() { return TIME[ti][0]; }, get started() { return mode === 'drive'; }, get quiet() { return quiet; }, get audio() { return voice?.context; } };
  async function extras() {
    const list = await fetch(base + 'plugins.json').then((r) => (r.ok ? r.json() : [])).catch(() => []);
    for (const u of list) try { const m = await import(/* webpackIgnore: true */ /* turbopackIgnore: true */ new URL(base + u, document.baseURI).href), p = await m.create({ ...Object.fromEntries(['THREE', 'GLTFLoader', 'clone'].map((k) => [k, api[k]])), game: api, base: base + u.replace(/[^/]*$/, '') }); plugins.push(p); credits(m.credits || p.credits || []); } catch (e) { console.warn('plugin', u, e); }
  }
  function tick(now) {
    if (dead) return; const dt = Math.min(0.05, (now - last) / 1000 || 0.016), raw = now - last; last = now;
    if (mode === 'intro') { city.update(intro.x, intro.z, warm < 3 ? 40 : 14, cam);
      const a = still ? 2.5 : 2.5 + now * 0.00004; cam.position.set(intro.x + Math.cos(a) * 400, 150, intro.z + Math.sin(a) * 400); cam.lookAt(intro.x, 40, intro.z);
      const q = city.progress(), b = $('#tg-go'); b.firstChild.style.width = q * (warm < 3 ? 90 : 100) + '%'; 
      // Nothing is drawn until the city stands: that loads faster. Then the shaders are prepared all at once, in the background.
      if (warm < 3) { if (q === 1 && !warm && ++settle > 25) { warm = 1; const t = renderer.getRenderTarget(); renderer.setRenderTarget(post.target); let job; try { job = renderer.compileAsync(scene, cam); } catch (e) { console.warn('shaders', e); } renderer.setRenderTarget(t); Promise.race([job, new Promise((ok) => setTimeout(ok, 15000))]).catch(() => {}).then(() => { warm = 3; root.classList.add('tg-seen'); }); } return; }
      if (q === 1 && b.disabled && car && land(true)) { b.disabled = false; b.lastChild.textContent = 'Haydashni boshlash'; if (!touch) b.focus(); }
    } else {
      if (target) { city.update(target.x, target.z, 20); target.t += raw; if (!land(target.t > 6000) && target?.t > 12000) target = null; }
      else { const open = !$('.tg-big').hidden; if (!open && !paused) play(dt); const p = me().position; city.update(p.x, p.z, 5, cam); }
      camera(dt); if (drop) fallCam(dt); post.rush(still || !seated() || drop ? 0 : Math.min(1, Math.max(0, (Math.abs(car.speed) - 16) / 26))); if (++frames % 3 === 0) { mini(); $('#tg-kmh').textContent = Math.round(Math.abs(car.speed) * 3.6); status(); }
      if (now - roadT > 300) { roadT = now; const p = me().position, r = city.roadAt(p.x, p.z, p.y); if (r && r.dist < r.width + 6) $('#tg-street').textContent = r.name || 'Nomsiz koʻcha'; const d = city.meta.districts.find((q) => q[3].some((f) => inside(f, p.x, p.z))); $('#tg-dist').textContent = d ? d[0] + ' tumani' : 'Shahar chekkasi'; }
      if (!document.hidden) pace.tick(raw);
    }
    hero?.updateDetail(cam); pace.begin(); post.render(scene, cam); pace.end();
  }
  const BY = [{ title: 'Chevrolet Cobalt LTZ', author: 'uzb_rx7', source: 'https://sketchfab.com/3d-models/chevrolet-cobalt-ltz-6bbacfcb4c224acda978f5ee74554b58', license: 'CC BY 4.0', licenseUrl: 'https://creativecommons.org/licenses/by/4.0/' }, { title: 'Turish va sakrash harakatlari: The data used in this project was obtained from mocap.cs.cmu.edu. The database was created with funding from NSF EIA-0196217', author: 'Carnegie Mellon University', source: 'http://mocap.cs.cmu.edu', license: 'erkin foydalanish', licenseUrl: 'http://mocap.cs.cmu.edu/faqs.php' }, { title: 'Jang harakatlari: Universal Animation Library', author: 'Quaternius', source: 'https://quaternius.com', license: 'CC0', licenseUrl: 'https://creativecommons.org/publicdomain/zero/1.0/' }, { title: 'Qahramon, odamlar va harakatlar: Rocketbox', author: 'Microsoft', source: 'https://github.com/microsoft/Microsoft-Rocketbox', license: 'MIT', licenseUrl: 'https://github.com/microsoft/Microsoft-Rocketbox/blob/master/LICENSE.md' }];
  const credits = (list) => list.filter((m) => m.author).forEach((m) => { // CC BY: title, author, source, licence, changes
    const p = document.createElement('p'), link = (t, u) => { const e = document.createElement('a'); e.textContent = t; e.href = u; e.target = '_blank'; e.rel = 'noopener'; return e; };
    p.append(link(m.title, m.source), `, muallif ${m.author}, `, link(m.license, m.licenseUrl), '. Oʻyin uchun moslashtirilgan.'); $('#tg-by').append(p); $('#tg-by').hidden = false;
  });
  city.ready.then(async () => { credits([...city.models, ...BY]); const [x, z] = city.lonLat(69.2560, 41.3118); intro.x = x; intro.z = z; makeMini(); fetch(base + 'names.json').then((r) => r.json()).then((d) => { names = createMapNames(d, PLACES.map(([n, lo, la]) => [n, ...city.lonLat(lo, la)])); }).catch((e) => console.warn('names', e)); await cast(); await extras(); const s = city.lonLat(69.2526, 41.3165); target = { x: s[0], z: s[1], t: 0 }; clock.run(0, true); renderer.setAnimationLoop(tick); })
    .catch((e) => { console.error(e); $('#tg-err').textContent = 'Xarita fayllari yuklanmadi. Internetni tekshirib, sahifani yangilang.'; });
  return { api, city, quality, gpu, pace, post, play, status, get car() { return car; }, get hero() { return hero; }, get crowd() { return crowd; }, keys, camera: cam, renderer, scene, setTime, travel, tick, stop() { dead = true; for (const p of plugins) p.dispose?.(); crowd?.dispose(); car?.dispose?.(); car?.audio?.ctx?.close(); voice?.context?.close(); renderer.setAnimationLoop(null); post.dispose(); ac.abort(); ro.disconnect(); city.dispose(); renderer.dispose(); root.innerHTML = ''; } };
}
