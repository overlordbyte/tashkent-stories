// Sounds of the metro, made by code: wheels, motors, brakes, doors, the chime, the hum of a hall under the ground.
// Spoken announcements: put recordings next to this file and name them in voice.json, for example
// { "doors": "voice/eshiklar.mp3", "next": "voice/keyingi.mp3", "stations": { "Paxtakor": "voice/paxtakor.mp3" } }. An empty {} means text only.
export function createSound(game, voices = {}, url = (f) => f) {
  let s = null; const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
  function start(c) {
    const out = c.createGain(), wet = c.createConvolver(), wg = c.createGain(); out.gain.value = 0; out.connect(c.destination); const n = c.sampleRate * 1.9, ir = c.createBuffer(2, n, c.sampleRate); for (let k = 0; k < 2; k++) { const d = ir.getChannelData(k); for (let i = 0; i < n; i++) d[i] = (Math.random() * 2 - 1) * Math.pow(1 - i / n, 2.6) * (i < 900 ? i / 900 : 1); } wet.buffer = ir; wg.gain.value = 0; wet.connect(wg).connect(out);
    const bus = c.createGain(); bus.connect(out); bus.connect(wet); const buf = c.createBuffer(1, c.sampleRate * 4, c.sampleRate), d = buf.getChannelData(0); let b = 0; for (let i = 0; i < d.length; i++) { const w = Math.random() * 2 - 1; b = b * 0.97 + w * 0.03; d[i] = w * 0.35 + b * 5; }
    const bed = (type, f, q) => { const a = c.createBufferSource(), e = c.createBiquadFilter(), g = c.createGain(); a.buffer = buf; a.loop = true; e.type = type; e.frequency.value = f; e.Q.value = q; g.gain.value = 0; a.connect(e).connect(g).connect(bus); a.start(0, Math.random() * 3); return { g: g.gain, f: e.frequency }; };
    const tone = (type, f) => { const o = c.createOscillator(), e = c.createBiquadFilter(), g = c.createGain(); o.type = type; o.frequency.value = f; e.type = 'lowpass'; e.frequency.value = 1400; g.gain.value = 0; o.connect(e).connect(g).connect(bus); o.start(); return { g: g.gain, f: o.frequency }; };
    return { c, out, wg: wg.gain, bus, buf, roll: bed('lowpass', 260, 0.5), hiss: bed('bandpass', 1500, 0.7), brake: bed('bandpass', 2900, 14), air: bed('lowpass', 140, 0.4), motor: tone('sawtooth', 80), whine: tone('triangle', 400), joint: 0 };
  }
  const hit = (f0, f1, len, vol, type = 'sine', at = 0) => { if (!s) return; const c = s.c, t = c.currentTime + at, o = c.createOscillator(), g = c.createGain(); o.type = type; o.frequency.setValueAtTime(f0, t); o.frequency.exponentialRampToValueAtTime(f1, t + len); g.gain.setValueAtTime(0.0001, t); g.gain.linearRampToValueAtTime(vol, t + 0.012); g.gain.exponentialRampToValueAtTime(0.0001, t + len); o.connect(g).connect(s.bus); o.start(t); o.stop(t + len + 0.03); };
  const puff = (f, len, vol, at = 0) => { if (!s) return; const c = s.c, t = c.currentTime + at, a = c.createBufferSource(), e = c.createBiquadFilter(), g = c.createGain(); a.buffer = s.buf; a.loop = true; e.type = 'bandpass'; e.frequency.value = f; e.Q.value = 0.8; g.gain.setValueAtTime(0.0001, t); g.gain.linearRampToValueAtTime(vol, t + 0.05); g.gain.exponentialRampToValueAtTime(0.0001, t + len); a.connect(e).connect(g).connect(s.bus); a.start(t, Math.random() * 3); a.stop(t + len + 0.03); };
  const clips = new Map(); let line = 0;
  const clip = (f) => { if (!clips.has(f)) clips.set(f, fetch(url(f)).then((r) => { if (!r.ok) throw new Error(f); return r.arrayBuffer(); }).then((b) => s.c.decodeAudioData(b)).catch((e) => { console.warn('metro voice', e); return null; })); return clips.get(f); };
  return {
    /** "Ehtiyot boʻling, eshiklar yopiladi. Keyingi bekat: ..." when there are recordings of it */
    async announce(station) { const f = [voices.doors, voices.stations?.[station] && voices.next, voices.stations?.[station]].filter(Boolean); if (!s || !f.length) return; const me = ++line, list = await Promise.all(f.map(clip)); if (!s || me !== line) return; let t = s.c.currentTime + 0.9; for (const b of list) if (b) { const a = s.c.createBufferSource(); a.buffer = b; a.connect(s.bus); a.start(t); t += b.duration + 0.12; } },
    chime(v = 1) { for (const [i, f] of [659, 523, 784].entries()) hit(f, f * 0.998, 0.75, 0.05 * v, 'sine', i * 0.24); }, doors(v = 1, open = true) { puff(open ? 2400 : 1700, 0.5, 0.12 * v); hit(110, 55, 0.14, 0.16 * v, 'triangle', open ? 0.75 : 0.95); }, gate() { hit(1320, 1318, 0.12, 0.06); hit(1760, 1757, 0.16, 0.05, 'sine', 0.1); },
    /** near: loudness 0..1 of the closest train, v its speed, acc; inside: the player is in it; under: below ground */
    step(dt, { near, v, acc, inside, under, on }) {
      const c = game.audio; if (!s) { if (!on || !c || c.state !== 'running') return; s = start(c); } const t = s.c.currentTime, k = clamp(v / 28, 0, 1), q = (p, x) => p.setTargetAtTime(x, t, 0.12); q(s.out.gain, game.quiet || !on ? 0 : 1); q(s.wg, under ? (inside ? 0.12 : 0.5) : 0.03);
      q(s.air.g, under ? 0.1 : 0); q(s.roll.g, near * k * (inside ? 0.5 : 0.75)); q(s.roll.f, 130 + k * 330); q(s.hiss.g, near * k * k * (inside ? 0.05 : 0.14)); q(s.brake.g, near * (acc < 0 && v > 0.4 && v < 7 ? 0.05 * (1 - v / 7) : 0)); const pull = acc > 0 ? 1 : acc < 0 ? 0.6 : 0.16; q(s.motor.g, near * pull * clamp(v / 2, 0, 1) * 0.028); q(s.motor.f, 55 + v * 17); q(s.whine.g, near * pull * clamp(v / 3, 0, 1) * 0.014); q(s.whine.f, 210 + v * 62);
      if (near > 0.05 && v > 2) { s.joint += v * dt; if (s.joint > 25) { s.joint %= 25; for (const a of [0, 2.1 / v, 6.5 / v]) hit(95, 48, 0.09, 0.13 * near * (0.4 + k), 'sine', a); } }
    },
    dispose() { s?.out.disconnect(); s = null; },
  };
}
