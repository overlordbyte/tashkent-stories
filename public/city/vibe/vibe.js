// The feel of the big city around the game itself: clock and weather, rain, car radio, sounds of the street, names on the screen.
// Plugin of the map game (plugins.json: "vibe/vibe.js"). Reads game.*, changes only the clock (game.clock) and its own things.
import { createRadio, OWN, STATIONS } from './radio.js';

const L0 = 'https://creativecommons.org/publicdomain/zero/1.0/';
export const credits = STATIONS.flatMap((s) => (s.songs || []).filter((q) => q[3] !== OWN).map(([, , title, author]) => ({ title: `Radio: ${title}`, author, source: 'https://opengameart.org/', license: 'CC0', licenseUrl: L0 })));

const MIN = 2.2, NIGHT_SPEED = 1.7; // seconds for one minute of the city's clock; nights pass quicker
const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));

export async function create({ THREE: T, game, base }) {
  const { city, scene, root } = game, uni = city.uni;
  const ac = new AbortController(), on = (t, e, f, o) => t.addEventListener(e, f, { signal: ac.signal, ...o });
  const el = document.createElement('div'); el.className = 'vb'; el.innerHTML = '<div class="vb-radio" role="status"><small></small><b></b><span></span></div><time class="vb-clock"></time>'; game.hud.append(el);
  const model = document.createElement('em'); model.className = 'tg-model'; game.hud.querySelector('.tg-speed').append(model); // the vehicle's name over the speed, as long as the player sits in it
  const $ = (s) => el.querySelector(s), box = $('.vb-radio'); let radioT = 0, wasSeat = false, clockS = '';

  // ---------- weather: dry most of the time, a shower now and then; the street dries slowly
  const sky = { rain: 0, wet: 0, want: 0, left: 210 + Math.random() * 120, beat: 0, thunder: 9, flash: 0 };
  function weather(dt) {
    if ((sky.left -= dt) < 0) { const dry = sky.want > 0; sky.want = dry ? 0 : 0.55 + Math.random() * 0.45; sky.left = dry ? 260 + Math.random() * 260 : 90 + Math.random() * 80; }
    sky.rain += clamp(sky.want - sky.rain, -dt / 14, dt / 18); sky.wet = clamp(sky.wet + (sky.rain > 0.08 ? dt * sky.rain / 22 : -dt / 110));
  }

  // ---------- drops: short lines that fall in a box moving with the camera; the graphics card moves them
  const N = game.touch ? 500 : 1500, pos = new Float32Array(N * 6), end = new Float32Array(N * 2); for (let i = 0; i < N; i++) { const p = [Math.random(), Math.random(), Math.random()]; pos.set([...p, ...p], i * 6); end[i * 2 + 1] = 1; }
  const geo = new T.BufferGeometry(); geo.setAttribute('position', new T.BufferAttribute(pos, 3)); geo.setAttribute('end', new T.BufferAttribute(end, 1));
  const drops = new T.LineSegments(geo, new T.ShaderMaterial({ transparent: true, depthWrite: false, uniforms: { at: { value: new T.Vector3() }, vel: { value: new T.Vector3() }, t: { value: 0 }, amt: { value: 0 }, night: uni.night, low: { value: new T.Color() } },
    vertexShader: `attribute float end; uniform vec3 at, vel; uniform float t, amt; varying float a; void main(){ vec3 B = vec3(26., 15., 26.), f = vec3(-1.4, -13.5 - position.x * 3., .8), p = mod(position * B + f * t - at, B) - B * .5 + at; p += (f - vel) * .022 * end; vec4 m = viewMatrix * vec4(p, 1.); a = (1. - end * .8) * smoothstep(13., 5., -m.z) * smoothstep(.4, 1.6, -m.z) * step(position.z, amt) * step(.05, p.y); gl_Position = projectionMatrix * m; }`,
    fragmentShader: 'varying float a; uniform vec3 low; uniform float night; void main(){ gl_FragColor = vec4(low * .7 + mix(.32, .13, night), a * .42); }' })); drops.frustumCulled = false; drops.visible = false; drops.renderOrder = 20; scene.add(drops);

  // ---------- sounds of the city: a far roar, rain on the street and on the roof, birds by day, crickets by night, a horn or a dog somewhere
  let snd = null; const noise = (c, sec, f) => { const b = c.createBuffer(1, sec * c.sampleRate, c.sampleRate); f(b.getChannelData(0), c.sampleRate); return b; };
  function sounds(c) {
    const out = c.createGain(); out.gain.value = 0; out.connect(c.destination); const white = noise(c, 3, (d) => { for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1; });
    const bed = (type, f, q) => { const s = c.createBufferSource(), b = c.createBiquadFilter(), g = c.createGain(); s.buffer = white; s.loop = true; b.type = type; b.frequency.value = f; b.Q.value = q; g.gain.value = 0; s.connect(b).connect(g).connect(out); s.start(0, Math.random() * 2); return g.gain; };
    const roar = bed('lowpass', 210, 0.4), hum = bed('bandpass', 520, 0.6), rain = bed('highpass', 2600, 0.3), roof = bed('bandpass', 420, 0.8);
    return { c, out, white, roar, hum, rain, roof, next: 4 };
  }
  const tone = (s, f0, f1, at, len, vol, pan, type = 'sine', lp = 9000) => { const c = s.c, t = c.currentTime + at, o = c.createOscillator(), g = c.createGain(), p = c.createStereoPanner(), b = c.createBiquadFilter(); b.type = 'lowpass'; b.frequency.value = lp; o.type = type; o.frequency.setValueAtTime(f0, t); o.frequency.exponentialRampToValueAtTime(f1, t + len); g.gain.setValueAtTime(0.0001, t); g.gain.linearRampToValueAtTime(vol, t + Math.min(0.03, len / 3)); g.gain.setValueAtTime(vol, t + len * 0.6); g.gain.exponentialRampToValueAtTime(0.0001, t + len); p.pan.value = pan; o.connect(b).connect(g).connect(p).connect(s.out); o.start(t); o.stop(t + len + 0.03); };
  function boom(s, near) { const c = s.c, q = c.createBufferSource(), b = c.createBiquadFilter(), g = c.createGain(), t = c.currentTime + (1 - near) * 2.2 + 0.25; q.buffer = s.white; q.loop = true; b.type = 'lowpass'; b.frequency.setValueAtTime(260 + near * 500, t); b.frequency.exponentialRampToValueAtTime(60, t + 3.5); g.gain.setValueAtTime(0.0001, t); g.gain.exponentialRampToValueAtTime(0.5 + near * 0.6, t + 0.08); g.gain.exponentialRampToValueAtTime(0.0001, t + 4.2); q.connect(b).connect(g).connect(s.out); q.start(t); q.stop(t + 4.4); }
  function ambience(dt, seated) {
    const c = game.audio; if (!snd) { if (!c || c.state !== 'running') return; snd = sounds(c); } const s = snd, t = s.c.currentTime, night = uni.night.value, cabin = seated && game.car.cabin && !game.car.bike;
    s.out.gain.setTargetAtTime(game.quiet || sky.mute ? 0 : 1, t, 0.3); s.roar.setTargetAtTime(cabin ? 0.02 : 0.075 - night * 0.025, t, 0.4); s.hum.setTargetAtTime(cabin ? 0 : 0.012, t, 0.4); s.rain.setTargetAtTime(sky.rain * (cabin ? 0.012 : 0.07), t, 0.4); s.roof.setTargetAtTime(cabin ? sky.rain * 0.12 : 0, t, 0.4);
    if ((s.next -= dt) > 0 || game.quiet) return; s.next = 2.5 + Math.random() * 7; if (cabin) return; const pan = Math.random() * 1.6 - 0.8, r = Math.random();
    if (night < 0.4 && sky.rain < 0.1 && r < 0.6) { if (!game.foley?.bird(pan)) for (let i = 0, n = 2 + Math.random() * 5; i < n; i++) tone(s, 2600 + Math.random() * 1500, 3300 + Math.random() * 1200, i * (0.11 + Math.random() * 0.06), 0.08, 0.012, pan); }
    else if (night > 0.6 && sky.rain < 0.1 && r < 0.6) { if (!game.foley?.crickets(pan)) for (let i = 0; i < 9; i++) tone(s, 4300, 4250, i * 0.075, 0.045, 0.007, pan); }
    else if (r < 0.8) for (let i = 0, n = 1 + (Math.random() * 2 | 0); i < n; i++) for (const f of [392, 494]) tone(s, f, f * 0.995, i * 0.34, 0.22 + Math.random() * 0.2, 0.011, pan, 'sawtooth', 900); // a horn a few streets away
    else for (let i = 0, n = 2 + Math.random() * 3; i < n; i++) tone(s, 520, 270, i * 0.34, 0.12, 0.03, pan, 'sawtooth', 1100); // a dog
  }

  // ---------- radio
  const radio = createRadio({ base, onShow: ({ name, title, kind }) => { box.children[0].textContent = kind; box.children[1].textContent = name; box.children[2].textContent = title; radioT = 4; box.classList.add('on'); } });
  const tuneable = () => wasSeat && !game.car.bike;
  on(window, 'keydown', (e) => { if (!game.started || e.repeat || /INPUT|TEXTAREA|SELECT/.test(e.target?.tagName) || !tuneable()) return; if (e.code === 'KeyQ') radio.turn(e.shiftKey ? -1 : 1); });
  on(root.querySelector('.tg-view'), 'wheel', (e) => { if (!tuneable() || Math.abs(e.deltaY) < 4 || (sky.spin || 0) > 0) return; e.preventDefault(); sky.spin = 0.35; radio.turn(e.deltaY > 0 ? 1 : -1); }, { passive: false });
  const tab = game.menu?.tab('radio', { title: 'Radio', order: 40, show: stations });
  function stations() {
    const p = document.createElement('p'), rows = [...STATIONS.map((q, i) => [i, q.name, q.kind, q.live ? 'jonli doira' : [...new Set(q.songs.map((o) => o[3]))].join(', ')]), [-1, 'Radio oʻchiq', '', '']].map(([i, name, kind, by]) => {
      const r = document.createElement('button'); r.type = 'button'; r.className = 'vb-row'; r.setAttribute('aria-pressed', radio.index === i); for (const [t, v] of [['small', kind], ['b', name], ['span', by]]) if (v) { const e = document.createElement(t); e.textContent = v; r.append(e); }
      on(r, 'click', () => { radio.pick(i); for (const q of rows) q.setAttribute('aria-pressed', q === r); }); return r; });
    p.textContent = tuneable() ? 'Mashinada Q yoki sichqoncha gʻildiragi ham stansiyani almashtiradi.' : 'Radio mashinaga oʻtirganingizda yangraydi.'; const l = document.createElement('div'); l.className = 'vb-list'; l.append(...rows); tab.pane.replaceChildren(l, p);
  }

  const me = {
    credits, radio, sky,
    /** tests and missions: rain 0..1 at once */
    rain(v) { sky.want = sky.rain = v; sky.wet = v ? 1 : 0; sky.left = v ? 150 : 300; me.sky.beat = 0; },
    step(dt) {
      const hero = game.hero, car = game.car, seated = !hero || !!hero.car && hero.mode !== 'toCar'; sky.spin = Math.max(0, (sky.spin || 0) - dt); weather(dt);
      const h = city.hour; game.clock.rain = sky.rain; game.clock.wet = sky.wet; game.clock.run(dt / (MIN * 60) * (h > 20.2 || h < 5 ? NIGHT_SPEED : 1));
      // lightning
      if (sky.rain > 0.6 && (sky.thunder -= dt) < 0) { sky.thunder = 9 + Math.random() * 22; sky.flash = 1; if (snd && !game.quiet) boom(snd, Math.random()); } if (sky.flash > 0) { sky.flash -= dt * 3.2; const k = Math.max(0, sky.flash) * (Math.sin(sky.flash * 40) > -0.2 ? 1 : 0.25); scene.environmentIntensity = (sky.env ??= scene.environmentIntensity) * (1 + k * 3.5); if (sky.flash <= 0) { scene.environmentIntensity = sky.env; sky.env = undefined; } }
      const v = drops.visible = sky.rain > 0.02 && !game.below; if (v) { const u = drops.material.uniforms; u.at.value.copy(game.camera.position); u.t.value += dt; u.amt.value = sky.rain; u.low.value.copy(scene.fog.color); u.vel.value.copy(seated ? car.velocity : hero.velocity || u.vel.value.set(0, 0, 0)); }
      wasSeat = seated; const name = seated ? String((hero?.car || car).name || car.name || '') : ''; if (model.textContent !== name) model.textContent = name;
      radio.step(game.audio, seated && !car.bike && !car.wrecked, game.quiet, !!car.inside); ambience(dt, seated);
      if (radioT > 0 && (radioT -= dt) <= 0) box.classList.remove('on');
      const m = Math.floor((h * 60) / 5) * 5, s = `${String(Math.floor(m / 60) % 24).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`; if (s !== clockS) $('.vb-clock').textContent = clockS = s;
    },
    dispose() { ac.abort(); radio.dispose(); snd?.out.disconnect(); scene.remove(drops); geo.dispose(); drops.material.dispose(); el.remove(); tab?.remove(); if (game.vibe === me) game.vibe = null; },
  };
  game.vibe = me; return me;
}
