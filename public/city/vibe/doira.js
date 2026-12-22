// "Doira FM": music in the manner of Tashkent street weddings, played by code: doira, dutor-like strings and a bass.
// Nothing is downloaded and it never repeats exactly. start(ctx, out) returns { stop() }.
const USUL = [ // 16 steps: D deep middle stroke, k edge stroke, . finger roll, - rest
  ['D-k-D.kkD-k-D.k-', 116], ['D.kD.kD-k.D.k-k-', 126], ['D--kD-k-D--kDk.k', 104],
];
const SCALE = [0, 1, 4, 5, 7, 8, 11, 12, 13, 16]; // hijaz, the mood of many wedding tunes
const PHRASES = [[4, , 5, , 4, , 3, 2, 3, , 4, , 2, , 1, ], [0, , 2, 3, 4, , , 5, 4, 3, 2, , 1, , 0, ], [7, , 6, 5, 6, , 4, , 5, 4, 3, , 4, , , ], [4, 4, , 5, 7, , 5, 4, 3, , 2, 3, 1, , 0, ], [0, , , 1, 2, , 3, , 4, , 3, 2, 1, , , ]];

export function startDoira(ctx, out) {
  const sr = ctx.sampleRate, buf = (sec, f) => { const b = ctx.createBuffer(1, sec * sr, sr), d = b.getChannelData(0); f(d); return b; };
  const deep = buf(0.55, (d) => { let p = 0; for (let i = 0; i < d.length; i++) { const t = i / sr; p += (2 * Math.PI * (78 + 70 * Math.exp(-t * 38))) / sr; d[i] = Math.sin(p) * Math.exp(-t * 9) * 0.95 + (Math.random() * 2 - 1) * Math.exp(-t * 160) * 0.5; } });
  // the edge stroke, with the small iron rings inside the frame
  const ring = (d, len, vol) => { const f = [2310, 3170, 4120, 5230, 6480]; for (let i = 0; i < d.length; i++) { const t = i / sr; let s = 0; for (const q of f) s += Math.sin(2 * Math.PI * q * t + q); d[i] = (Math.sin(2 * Math.PI * 410 * t) * Math.exp(-t * 48) * 0.55 + (Math.random() * 2 - 1) * Math.exp(-t * 85) * 0.6 + s * 0.045 * Math.exp(-t * len)) * vol; } };
  const edge = buf(0.3, (d) => ring(d, 22, 0.9)), roll = buf(0.14, (d) => ring(d, 40, 0.42));
  const string = new Map(), pluck = (hz) => { // Karplus-Strong string, two strokes close together like on a dutor
    const k = Math.round(hz * 10); if (string.has(k)) return string.get(k);
    const b = buf(1.1, (d) => { const n = Math.round(sr / hz), r = new Float32Array(n); for (let i = 0; i < n; i++) r[i] = Math.random() * 2 - 1; let q = 0; for (let i = 0; i < d.length; i++) { const j = i % n, v = r[j]; r[j] = (v * 0.52 + q * 0.476); q = v; d[i] = v * 0.7 * Math.min(1, (d.length - i) / 2000); } }); string.set(k, b); return b; };
  const bus = ctx.createGain(); bus.gain.value = 0.62; bus.connect(out);
  const play = (b, t, v, pan = 0) => { const s = ctx.createBufferSource(), g = ctx.createGain(), p = ctx.createStereoPanner(); s.buffer = b; g.gain.value = v * (0.85 + Math.random() * 0.3); p.pan.value = pan; s.connect(g).connect(p).connect(bus); s.start(t); };
  const bass = (hz, t, len) => { const o = ctx.createOscillator(), g = ctx.createGain(), f = ctx.createBiquadFilter(); o.type = 'sawtooth'; o.frequency.value = hz; f.type = 'lowpass'; f.frequency.setValueAtTime(700, t); f.frequency.exponentialRampToValueAtTime(140, t + len); g.gain.setValueAtTime(0.0001, t); g.gain.linearRampToValueAtTime(0.34, t + 0.012); g.gain.exponentialRampToValueAtTime(0.0001, t + len); o.connect(f).connect(g).connect(bus); o.start(t); o.stop(t + len + 0.05); };
  let u = Math.floor(Math.random() * USUL.length), step = 0, next = ctx.currentTime + 0.1, phrase = null, root = 146.83, bar = 0;
  const hz = (n, oct = 0) => root * 2 ** (SCALE[n] / 12 + oct);
  const timer = setInterval(() => {
    if (ctx.state !== 'running') { next = ctx.currentTime + 0.1; return; } if (next < ctx.currentTime - 0.5) next = ctx.currentTime + 0.05; // the tab was asleep
    while (next < ctx.currentTime + 0.45) {
      const [pat, bpm] = USUL[u], s = 60 / bpm / 4, i = step % 16, c = pat[i], t = next + (i % 2 ? s * 0.12 : 0), solo = bar % 16 >= 14;
      if (i === 0) { phrase = solo || bar % 8 < 2 ? null : PHRASES[Math.floor(Math.random() * PHRASES.length)]; }
      if (c === 'D') play(deep, t, 0.95); else if (c === 'k') play(edge, t, 0.62, 0.15); else if (c === '.') { play(roll, t, 0.55, -0.15); play(roll, t + s / 2, 0.4, 0.2); }
      if (solo && i % 2) play(roll, t, 0.7, Math.random() - 0.5); if (bar >= 2 && i % 4 === 2) play(roll, t, 0.3, 0.35);
      const n = phrase?.[i]; if (n !== undefined && n !== null) { play(pluck(hz(n)), t, 0.5, -0.25); play(pluck(hz(n, 1)), t + 0.018, 0.2, 0.3); if (Math.random() < 0.25) play(pluck(hz(n)), t + s * 0.5, 0.28, -0.25); }
      if (bar >= 1 && !solo && (i === 0 || i === 6 || i === 10)) bass(root / 2 * (bar % 4 === 3 ? 2 ** (-2 / 12) : i === 10 ? 1.5 : 1), t, s * 3);
      next += s; if (++step % 16 === 0) { bar++; if (bar % 48 === 0) { u = (u + 1) % USUL.length; root = [146.83, 164.81, 130.81][u]; } }
    }
  }, 90);
  return { stop() { clearInterval(timer); bus.gain.setTargetAtTime(0, ctx.currentTime, 0.05); setTimeout(() => bus.disconnect(), 400); } };
}
