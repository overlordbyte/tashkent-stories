// All sounds are synthesised, so there is nothing to download: steps, breath, cloth, body impacts, heartbeat.
// Laptop and phone speakers play little below 300 Hz, so every sound also carries its weight above that.
export function createCharacterSound(ctx = null) {
  let ac = ctx, out, noise, breath; const rnd = (a, b) => a + Math.random() * (b - a);
  function init() { ac ||= new (window.AudioContext || window.webkitAudioContext)(); out = ac.createGain(); out.gain.value = 0.9; const half = ac.createGain(), lim = ac.createWaveShaper(); half.gain.value = 0.25; lim.curve = Float32Array.from({ length: 1025 }, (_, k) => Math.tanh((k / 512 - 1) * 4)); // unity when quiet, rounds off peaks
    out.connect(half).connect(lim).connect(ac.destination);
    noise = ac.createBuffer(1, ac.sampleRate * 2, ac.sampleRate); const d = noise.getChannelData(0); for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
    // breath: noise through three throat-like resonances
    const src = ac.createBufferSource(); src.buffer = noise; src.loop = true; const g = ac.createGain(); g.gain.value = 0; breath = { g, f: [] };
    for (const [f, q, a] of [[620, 3, 1], [1500, 4, 0.55], [3100, 3, 0.22]]) { const b = ac.createBiquadFilter(); b.type = 'bandpass'; b.frequency.value = f; b.Q.value = q; const k = ac.createGain(); k.gain.value = a; src.connect(b).connect(k).connect(g); breath.f.push([b, f]); }
    g.connect(out); src.start(); }
  const burst = (type, f0, f1, q, vol, att, dec, when = 0) => { const t = ac.currentTime + when, s = ac.createBufferSource(); s.buffer = noise; const b = ac.createBiquadFilter(); b.type = type; b.Q.value = q; b.frequency.setValueAtTime(f0, t); b.frequency.exponentialRampToValueAtTime(f1, t + att + dec);
    const g = ac.createGain(); g.gain.setValueAtTime(0.0001, t); g.gain.linearRampToValueAtTime(vol, t + att); g.gain.exponentialRampToValueAtTime(0.0001, t + att + dec); s.connect(b).connect(g).connect(out); s.start(t, Math.random() * 1.5, att + dec + 0.05); };
  const thump = (f0, f1, vol, dec, when = 0) => { const t = ac.currentTime + when, o = ac.createOscillator(), g = ac.createGain(); o.frequency.setValueAtTime(f0, t); o.frequency.exponentialRampToValueAtTime(f1, t + dec); g.gain.setValueAtTime(0.0001, t); g.gain.linearRampToValueAtTime(vol, t + 0.004); g.gain.exponentialRampToValueAtTime(0.0001, t + dec); o.connect(g).connect(out); o.start(t); o.stop(t + dec + 0.02); };
  const on = () => ac && ac.state === 'running';
  return {
    unlock() { if (!ac || !out) init(); if (ac.state !== 'running') ac.resume(); }, get context() { return ac; },
    volume(v) { if (out) out.gain.value = v; },
    onStep: null, step(speed, drag = 0) { if (!on() || this.onStep?.(speed, drag)) return; const v = Math.min(1, 0.16 + speed * 0.12); thump(rnd(105, 130), 48, v * 0.42, 0.07); burst('lowpass', rnd(1500, 1900), 420, 0.7, v * 1.0, 0.002, 0.06); burst('bandpass', rnd(620, 820), 430, 1.1, v * 1.5, 0.002, 0.05); burst('bandpass', rnd(2300, 3400), 1500, 0.8, v * 0.42, 0.004, rnd(0.03, 0.05), 0.012);
      const roll = Math.max(0.03, 0.13 - speed * 0.02); burst('lowpass', rnd(1100, 1500), 380, 0.7, v * 0.55, 0.004, 0.05, roll); if (drag > 0.1) burst('bandpass', 1800, 900, 0.6, 0.4 * drag, 0.06, 0.28); },
    thud(v) { if (!on()) return; const a = Math.min(1, v / 9); thump(rnd(85, 105), 34, a * 0.95, 0.17); burst('lowpass', 1900, 260, 0.7, a * 1.2, 0.002, 0.14); burst('bandpass', rnd(520, 680), 360, 1, a * 1.5, 0.002, 0.11); burst('bandpass', rnd(1400, 2200), 600, 0.7, a * 0.5, 0.01, 0.16, 0.02); },
    slide(v) { if (!on()) return; burst('bandpass', rnd(1100, 1700), 800, 0.6, Math.min(0.55, v * 0.07), 0.03, 0.14); },
    whoosh() { if (on()) burst('bandpass', 500, 1300, 0.8, 0.38, 0.08, 0.16); },
    heart() { if (!on()) return; thump(62, 38, 0.6, 0.12); thump(54, 34, 0.42, 0.14, 0.2); burst('bandpass', 420, 330, 1.6, 0.75, 0.006, 0.09); burst('bandpass', 380, 310, 1.6, 0.5, 0.006, 0.1, 0.2); },
    // phase 0..1 of one breath, effort 0..1
    breathe(phase, effort, pain = 0) { if (!on()) return; const inh = phase < 0.42, u = inh ? phase / 0.42 : (phase - 0.42) / 0.58, env = Math.pow(Math.sin(Math.PI * Math.min(1, u * (inh ? 1 : 1.25))), 1.4) || 0;
      const t = ac.currentTime; breath.g.gain.setTargetAtTime(Math.max(0, env) * (0.012 + 0.6 * effort * effort + 0.12 * pain) * (inh ? 0.75 : 1), t, 0.02); breath.f.forEach(([b, f]) => b.frequency.setTargetAtTime(f * (inh ? 1.25 : 0.92), t, 0.05)); },
    silence() { if (breath) breath.g.gain.setTargetAtTime(0, ac.currentTime, 0.05); },
  };
}
