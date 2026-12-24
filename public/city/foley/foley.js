// The small sounds: handle, latch and slam of a car door, belt, key, handbrake, gear lever, clothes, steps on whatever is under the shoe, birds.
// Recordings, all CC0 (CREDITS.txt), cut and mixed by windows/tools/sounds.py; the Windows version plays the same file (windows/crates/game/src/foley.rs).
//
// A door sounds when the door that is seen leaves its lock and falls into it, whoever moves it. Until the file is there, or in a browser that cannot
// read it, everything sounds as before: car.js, character/sound.js and vibe.js ask here first and make their own sound when nobody answers.
const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v)), rnd = (a, b) => a + Math.random() * (b - a), SR = 48000, START = 0.5;

export async function create({ THREE: T, game, base }) {
  const { city, camera } = game, eye = new T.Vector3(), right = new T.Vector3(), at = new T.Vector3(), chest = new T.Vector3();
  let raw = null, asked = false, buf = null, takes = null, ctx = null, out = null, turn = 0, live = 0, quiet = null;
  const loading = Promise.all([fetch(base + 'foley.json').then((r) => r.json()), fetch(base + 'foley.ogg').then((r) => r.arrayBuffer())]).then(([j, b]) => { takes = j; raw = b; }).catch((e) => console.warn('small sounds', e));

  function wake() {
    const c = game.audio; if (!c || !raw || asked) return; asked = true; ctx = c;
    c.decodeAudioData(raw).then((b) => {
      out = c.createGain(); out.gain.value = 0; const lim = c.createWaveShaper(), half = c.createGain(); half.gain.value = 0.25; lim.curve = Float32Array.from({ length: 1025 }, (_, k) => Math.tanh((k / 512 - 1) * 4));
      out.connect(half).connect(lim).connect(c.destination);
      // the wall across the street
      for (const [ms, pan] of [[23, -0.8], [31, 0.8], [61, -0.5], [79, 0.5]]) { const d = c.createDelay(0.2), g = c.createGain(), p = c.createStereoPanner(); d.delayTime.value = ms / 1000; g.gain.value = 0.06; p.pan.value = pan; out.connect(d).connect(g).connect(p).connect(half); }
      buf = b; quiet = null;
    }, (e) => console.warn('small sounds cannot be read here', e?.message)); raw = null;
  }
  const on = () => !!buf && ctx.state === 'running' && !game.quiet;
  // fast: how much faster and higher than recorded; wait: seconds from now
  function play(name, gain, { fast = 1, wait = 0, pan = 0, dull = 0 } = {}) {
    if (!on() || gain < 0.02 || live > 40) return false; const list = takes[name], [from, len] = list[turn++ % list.length], t = ctx.currentTime + wait, s = ctx.createBufferSource(), g = ctx.createGain(), p = ctx.createStereoPanner();
    s.buffer = buf; s.playbackRate.value = fast * rnd(0.96, 1.04); g.gain.value = gain; p.pan.value = clamp(pan, -1, 1); let last = s; if (dull) { const f = ctx.createBiquadFilter(); f.type = 'lowpass'; f.frequency.value = dull; f.Q.value = 0.5; last = s.connect(f); }
    last.connect(g).connect(p).connect(out); live++; s.onended = () => { live--; p.disconnect(); }; s.start(t, from / SR, len / SR); me.heard[name] = (me.heard[name] || 0) + 1; return true;
  }
  function say(name, p, gain, o = {}) { const d = Math.max(0, eye.distanceTo(p) - 5); return play(name, gain / (1 + d / 9), { ...o, pan: at.copy(p).sub(eye).normalize().dot(right) * Math.min(1, d / 10) * 0.8, dull: d > 4 ? 18000 / (1 + d / 35) : 0 }); }

  // ---------- doors and engines
  const doors = new Map(), pitch = (c) => clamp((1180 / (c.mass || 1180)) ** 0.13, 0.74, 1.14), heavy = (c) => c.mass > 5500;
  function door(c) {
    if (c.door === undefined) return; const was = doors.get(c) ?? c.door, now = c.door; doors.set(c, now); if (was === now) return; const w = c.size.width / 2, h = c.heading, z = c.seat?.z ?? 0, fast = pitch(c);
    const p = chest.set(c.position.x + Math.cos(h) * w + Math.sin(h) * (z + 0.4), c.position.y + 0.8, c.position.z - Math.sin(h) * w + Math.cos(h) * (z + 0.4));
    if (was < 0.012 && now >= 0.012) { say('open', p, 0.95, { fast }); if (heavy(c)) say('air', p, 0.6, { wait: 0.05 }); }
    if (was < 0.95 && now >= 0.95) say('stop', p, 0.9, { fast });
    if (was > 0.012 && now <= 0.012) { say('shut', p, 0.9, { fast }); if (c === game.car) c.physics?.kick?.([-Math.cos(h) * 50, -12, Math.sin(h) * 50], [Math.cos(h) * w, 0.5, -Math.sin(h) * w]); } // the slam goes through the body
  }
  // the starter turns once the driver sits; getting out turns the engine off; a car that was taken while it ran runs on
  function engine(dt, hero) {
    const c = game.car; if (!c || c.bike) return; const mode = hero?.mode;
    if (!on() || !hero) { c.key = null; return; } // as it was before
    const k = (c.key ||= { on: hero.car === c && (mode === 'seat' || hero.pulling) ? 1 : 0, crank: 0, t: 0 });
    if (hero.car !== c || c.wrecked) { k.on = k.crank = k.t = 0; return; }
    if (hero.pulling) k.on = 1; else if (mode === 'exit') k.on = k.crank = k.t = 0;
    else if (mode === 'seat' && !k.on) { if (!k.t) play('key', 0.8); k.t += dt; k.crank = 1; if (k.t > START || c.electric) { k.on = 1; k.crank = k.t = 0; } }
  }

  // ---------- the hero's hands, feet and clothes
  const ground = (p) => (p.y > -1.5 && city.green?.(p.x, p.z) ? 'grass' : p.y < -1.5 ? 'paving' : (() => { const r = city.roadAt?.(p.x, p.z, p.y); return r && r.dist < r.width / 2 ? 'asphalt' : 'paving'; })());
  function step(p, v, own) { const d = eye.distanceTo(p); if (d > 40) return true; const ok = say(ground(p), p, Math.min(1.15, 0.2 + v * 0.13) * (own ? 1 : 0.8)); if (v > 2.6 && (own || d < 7)) say('cloth', p, 0.28 + v * 0.05, { wait: 0.03 }); return ok; }
  let mode = 'move', pulls = false, air = false, vy = 0, hands = null;
  const sits = (p) => { say('clothes', p, 0.85, { fast: 0.95, wait: 0.5 }); say('cloth', p, 0.9, { fast: 0.85, wait: 0.95 }); };
  function body(h) {
    const p = chest.copy(h.position).setY(h.position.y + 1.1), was = mode, pulled = pulls, now = (mode = h.mode); pulls = h.pulling; const fast = h.car ? pitch(h.car) : 1, closed = h.car && !h.car.bike;
    if (now === 'move') { if (!air && !h.grounded && h.vy > 1) { say('clothes', p, 0.7); say('scuff', p, 0.8); } if (air && h.grounded && vy < -2) { say('land', p, Math.min(1, -vy / 6)); say('clothes', p, Math.min(1, -vy / 7), { fast: 0.95 }); } air = !h.grounded; vy = h.vy; } else air = false;
    if (closed && now === 'enter' && pulled && !pulls) sits(p);
    if (was === now) return;
    if (now === 'enter' && closed) { say('handle', p, 0.9, { fast, wait: 0.06 }); if (pulls) say('clothes', p, 1, { wait: 0.45 }); else sits(p); }
    else if (was === 'enter' && now === 'seat' && closed) play('belt', 0.8, { wait: 0.62 });
    else if (was === 'seat' && now === 'exit' && closed) { play('unbelt', 0.8); say('clothes', p, 0.8, { wait: 0.3 }); say('cloth', p, 0.8, { fast: 0.9, wait: 0.72 }); }
    else if (now === 'getup') for (const [n, wait, g] of [['scuff', 0.05, 0.9], ['clothes', 0.15, 0.9], ['cloth', 0.7, 0.8], ['scuff', 0.85, 0.7], ['clothes', 1.25, 0.7]]) say(n, p, g, { fast: 0.95, wait });
    else if (now === 'ragdoll') { say('clothes', p, 0.9); say('scuff', p, 0.8, { wait: 0.1 }); }
  }
  function cabin(h) {
    const c = game.car; if (h.mode !== 'seat' || h.car !== c || !c || c.bike || c.wrecked) { hands = null; return; }
    const brake = !!game.keys.hand, gear = c.physics?.gear ?? 1, wait = c.key && !c.key.on ? 0.7 : 0; if (hands?.c !== c) hands = { c, brake: true, gear };
    if (brake !== hands.brake) { hands.brake = brake; if (heavy(c)) play('air', brake ? 0.8 : 0.6, { wait }); else play(brake ? 'brake' : 'unbrake', 0.75, { wait }); }
    if (gear !== hands.gear) { if (!c.electric) play('gear', Math.sign(gear) !== Math.sign(hands.gear) ? 0.95 : heavy(c) ? 0.8 : 0.5); hands.gear = gear; }
  }

  // ---------- people of the street: a step for every length of a step they walked
  const feet = new Map();
  function folk(dt) {
    const near = game.crowd?.list || []; for (const p of near) {
      const c = p.c; if (!c?.object.visible) continue; const q = c.position, f = feet.get(c); if (!f) { feet.set(c, { x: q.x, z: q.z, way: Math.random() }); continue; }
      const d = Math.hypot(q.x - f.x, q.z - f.z), v = d / dt; f.x = q.x; f.z = q.z; if (v > 9 || c.mode !== 'move') continue; f.way += d / (0.55 + 0.16 * v); if (f.way >= 1) { f.way %= 1; if (v > 0.35 && eye.distanceTo(q) < 22) step(q, v, false); }
    } if (feet.size > near.length + 30) { const here = new Set(near.map((p) => p.c)); for (const c of feet.keys()) if (!here.has(c)) feet.delete(c); }
  }

  const me = {
    heard: {}, get ready() { return on(); }, play, say, loading,
    bird: (pan) => play('bird', rnd(0.25, 0.6), { pan, fast: rnd(0.9, 1.12), dull: 9000 }),
    crickets: (pan) => play('crickets', 0.3, { pan, dull: 9000 }),
    step(dt) {
      wake(); if (!buf) return; if (quiet !== game.quiet) { quiet = game.quiet; out.gain.setTargetAtTime(quiet ? 0 : 0.9, ctx.currentTime, 0.05); }
      camera.getWorldPosition(eye); right.setFromMatrixColumn(camera.matrixWorld, 0); const h = game.hero; if (game.voice) game.voice.onStep = foot;
      engine(dt, h); if (!on() || !game.started) return;
      for (const c of doors.keys()) if (!game.cars.includes(c) && c !== game.car) doors.delete(c); if (game.car) door(game.car); for (const c of game.cars) if (c !== game.car && c.position.distanceToSquared(eye) < 1600) door(c);
      if (h) { body(h); cabin(h); } folk(dt);
    },
    dispose() { if (game.voice) game.voice.onStep = null; if (game.car) game.car.key = null; out?.disconnect(); delete game.foley; },
  };
  const foot = (v, drag) => { const h = game.hero; if (!h || !on()) return false; const ok = step(h.position, v, true); if (ok && drag > 0.1) say('scuff', h.position, drag, { wait: 0.05 }); return ok; };
  game.foley = me; return me;
}
