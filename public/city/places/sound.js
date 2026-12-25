// Small sounds of the shops, made here: nothing is downloaded.
export function createSound(game) {
  return (kind) => {
    const A = game.audio; if (!A || game.quiet || A.state !== 'running') return; const t = A.currentTime, G = A.createGain(); G.connect(A.destination);
    const tone = (f, at, len, v, type = 'triangle') => { const o = A.createOscillator(), q = A.createGain(); o.type = type; o.frequency.value = f; q.gain.setValueAtTime(0, t + at); q.gain.linearRampToValueAtTime(v, t + at + 0.005); q.gain.exponentialRampToValueAtTime(0.0008, t + at + len); o.connect(q).connect(G); o.start(t + at); o.stop(t + at + len); };
    const hiss = (at, len, f, v) => { const n = Math.ceil(A.sampleRate * len), b = A.createBuffer(1, n, A.sampleRate), d = b.getChannelData(0); for (let i = 0; i < n; i++) d[i] = Math.random() * 2 - 1; const s = A.createBufferSource(), q = A.createBiquadFilter(), k = A.createGain(); s.buffer = b; q.type = 'bandpass'; q.frequency.value = f; q.Q.value = 0.7; k.gain.setValueAtTime(0, t + at); k.gain.linearRampToValueAtTime(v, t + at + len * 0.2); k.gain.linearRampToValueAtTime(0, t + at + len); s.connect(q).connect(k).connect(G); s.start(t + at); };
    if (kind === 'tap') tone(880, 0, 0.05, 0.05); else if (kind === 'tick') tone(1050, 0, 0.03, 0.025); else if (kind === 'no') { tone(220, 0, 0.16, 0.1); tone(175, 0.12, 0.22, 0.1); }
    else if (kind === 'cash') { tone(1320, 0, 0.12, 0.09); tone(1980, 0.09, 0.4, 0.09); hiss(0, 0.08, 5000, 0.06); } else if (kind === 'point') { tone(740, 0, 0.13, 0.1); tone(988, 0.09, 0.28, 0.1); }
    else if (kind === 'cut') for (let i = 0; i < 5; i++) { hiss(i * 0.17, 0.05, 6500, 0.12); hiss(i * 0.17 + 0.07, 0.03, 4200, 0.1); } // scissors
    else if (kind === 'bite') for (let i = 0; i < 3; i++) hiss(0.65 + i * 0.62, 0.11, 2300, 0.09); setTimeout(() => G.disconnect(), 3200);
  };
}
