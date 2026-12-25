// The sounds of the robbery, made here: the bell of the alarm and the drill go on until they are stopped, the others are short. Nothing is downloaded.
export function createSound(game) {
  let bell = null, drill = null, noise = null; const on = () => { const A = game.audio; return A && !game.quiet && A.state === 'running' ? A : null; };
  const rush = (A) => { if (noise) return noise; const n = A.sampleRate, b = A.createBuffer(1, n, n), d = b.getChannelData(0); for (let i = 0; i < n; i++) d[i] = Math.random() * 2 - 1; return (noise = b); };
  const stop = (l) => { if (!l) return null; const t = l.A.currentTime; l.out.gain.cancelScheduledValues(t); l.out.gain.setTargetAtTime(0, t, 0.05); for (const s of l.src) s.stop(t + 0.4); setTimeout(() => l.out.disconnect(), 700); return null; };
  function ring(A) { // two high notes that hammer fifteen times a second, as an old school bell
    const out = A.createGain(), beat = A.createGain(), lfo = A.createOscillator(), deep = A.createGain(), src = [lfo]; lfo.type = 'square'; lfo.frequency.value = 14; deep.gain.value = 0.5; beat.gain.value = 0.5; lfo.connect(deep).connect(beat.gain); for (const [f, v] of [[1870, 0.5], [2790, 0.3], [4130, 0.12]]) { const o = A.createOscillator(), g = A.createGain(); o.type = 'triangle'; o.frequency.value = f; g.gain.value = v; o.connect(g).connect(beat); src.push(o); } beat.connect(out).connect(A.destination); for (const s of src) s.start(); return { A, out, src }; }
  function bore(A) { const out = A.createGain(), low = A.createBiquadFilter(), src = []; low.type = 'lowpass'; low.frequency.value = 2400; for (const [f, v] of [[96, 0.4], [193, 0.25]]) { const o = A.createOscillator(), g = A.createGain(); o.type = 'sawtooth'; o.frequency.value = f; g.gain.value = v; o.connect(g).connect(low); src.push(o); } const s = A.createBufferSource(), q = A.createBiquadFilter(), g = A.createGain(); s.buffer = rush(A); s.loop = true; q.type = 'bandpass'; q.frequency.value = 2900; q.Q.value = 1.4; g.gain.value = 0.7; s.connect(q).connect(g).connect(low); src.push(s); low.connect(out).connect(A.destination); for (const x of src) x.start(); return { A, out, src }; }
  return {
    /** Every frame: how loud the bell and the drill are, 0 for silent */
    loops(a, b) { const A = on(); if (!A || !a) bell = stop(bell); if (!A || !b) drill = stop(drill); if (!A) return; if (a) { bell ??= ring(A); bell.out.gain.setTargetAtTime(a * 0.05, A.currentTime, 0.08); } if (b) { drill ??= bore(A); drill.out.gain.setTargetAtTime(b * 0.13, A.currentTime, 0.06); } },
    play(kind) {
      const A = on(); if (!A) return; const t = A.currentTime, G = A.createGain(); G.connect(A.destination);
      const tone = (f, at, len, v, type = 'triangle', to = f) => { const o = A.createOscillator(), q = A.createGain(); o.type = type; o.frequency.setValueAtTime(f, t + at); if (to !== f) o.frequency.exponentialRampToValueAtTime(to, t + at + len); q.gain.setValueAtTime(0, t + at); q.gain.linearRampToValueAtTime(v, t + at + 0.005); q.gain.exponentialRampToValueAtTime(0.0008, t + at + len); o.connect(q).connect(G); o.start(t + at); o.stop(t + at + len); };
      const hiss = (at, len, f, v) => { const s = A.createBufferSource(), q = A.createBiquadFilter(), k = A.createGain(); s.buffer = rush(A); q.type = 'bandpass'; q.frequency.value = f; q.Q.value = 0.7; k.gain.setValueAtTime(0, t + at); k.gain.linearRampToValueAtTime(v, t + at + len * 0.2); k.gain.linearRampToValueAtTime(0, t + at + len); s.connect(q).connect(k).connect(G); s.start(t + at, Math.random() * 0.5, len); };
      if (kind === 'door') { hiss(0, 0.16, 900, 0.16); tone(120, 0.1, 0.18, 0.12, 'sine', 70); } else if (kind === 'no') { tone(220, 0, 0.16, 0.1); tone(175, 0.12, 0.22, 0.1); } else if (kind === 'set') { hiss(0, 0.07, 2600, 0.2); tone(300, 0.06, 0.1, 0.1, 'square', 180); }
      else if (kind === 'jam') { hiss(0, 0.3, 3600, 0.25); tone(210, 0, 0.35, 0.16, 'sawtooth', 60); } else if (kind === 'take') { hiss(0, 0.11, 3200, 0.16); tone(1180, 0.05, 0.09, 0.05); } else if (kind === 'open') { tone(70, 0, 0.9, 0.3, 'sine', 45); hiss(0.05, 0.8, 500, 0.2); tone(520, 0.1, 0.25, 0.06, 'square', 470); }
      else if (kind === 'cash') { tone(1320, 0, 0.12, 0.09); tone(1980, 0.09, 0.4, 0.09); hiss(0, 0.08, 5000, 0.06); } setTimeout(() => G.disconnect(), 1800);
    },
    dispose() { bell = stop(bell); drill = stop(drill); },
  };
}
