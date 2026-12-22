// Short mission sounds, synthesised, so nothing is downloaded.
export function createMissionSound(context) {
  let own = null; const get = () => { const c = context(); if (c) return c; try { own ||= new (window.AudioContext || window.webkitAudioContext)(); } catch { return null; } return own; };
  let quiet = false; const note = (f, at, len, vol = 0.12, type = 'triangle', to = f) => { const c = get(); if (!c || quiet || c.state !== 'running') return; const t = c.currentTime + at, o = c.createOscillator(), g = c.createGain(); o.type = type; o.frequency.setValueAtTime(f, t); if (to !== f) o.frequency.exponentialRampToValueAtTime(to, t + len); g.gain.setValueAtTime(0.0001, t); g.gain.linearRampToValueAtTime(vol, t + 0.012); g.gain.exponentialRampToValueAtTime(0.0001, t + len); o.connect(g).connect(c.destination); o.start(t); o.stop(t + len + 0.03); };
  const hiss = (at, len, f, vol) => { const c = get(); if (!c || quiet || c.state !== 'running') return; const b = c.createBuffer(1, c.sampleRate * len, c.sampleRate), d = b.getChannelData(0); for (let i = 0; i < d.length; i++) d[i] = (Math.random() * 2 - 1) * (1 - i / d.length) ** 3; const s = c.createBufferSource(), q = c.createBiquadFilter(), g = c.createGain(); q.type = 'bandpass'; q.frequency.value = f; g.gain.value = vol; s.buffer = b; s.connect(q).connect(g).connect(c.destination); s.start(c.currentTime + at); };
  return {
    set quiet(v) { quiet = v; },
    line() { note(520, 0, 0.07, 0.05, 'sine'); }, start() { [392, 523, 659].forEach((f, i) => note(f, i * 0.11, 0.3)); }, point() { note(740, 0, 0.13, 0.12); note(988, 0.09, 0.28, 0.12); },
    // a rising phrase in the hijaz mode, with a doira-like beat under it
    win() { [294, 311, 370, 392, 440, 587].forEach((f, i) => { note(f, i * 0.13, i === 5 ? 1.3 : 0.32, 0.13); note(f * 2, i * 0.13, i === 5 ? 1.0 : 0.22, 0.04, 'sine'); }); [0, 0.26, 0.39, 0.65].forEach((t, i) => { note(i % 2 ? 190 : 110, t, 0.16, 0.22, 'sine', 60); }); [294, 370, 440].forEach((f) => note(f, 0.78, 1.5, 0.05)); },
    fail() { [392, 370, 311, 294].forEach((f, i) => note(f / 2, i * 0.2, i === 3 ? 1.1 : 0.3, 0.16)); }, tick() { note(1050, 0, 0.05, 0.07, 'square'); }, count() { note(440, 0, 0.18, 0.15, 'square'); }, go() { note(880, 0, 0.5, 0.15, 'square'); }, warn() { note(330, 0, 0.12, 0.12, 'square'); note(330, 0.18, 0.12, 0.12, 'square'); },
    phone() { for (let i = 0; i < 2; i++) for (let j = 0; j < 4; j++) note(j % 2 ? 1175 : 988, i * 0.75 + j * 0.09, 0.09, 0.06, 'sine'); }, shutter() { hiss(0, 0.04, 3500, 0.5); hiss(0.07, 0.06, 2200, 0.4); }, dispose() { own?.close(); },
  };
}
