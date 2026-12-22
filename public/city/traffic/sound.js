// Quiet engine and tyre noise for the few nearest vehicles, and horns. Everything is synthesised.
export function createTrafficSound({ voices = 5 } = {}) {
  let ctx = null, out = null, V = [], muted = false, noise = null;
  function start(shared) {
    if (ctx) return; try { ctx = shared || new (window.AudioContext || window.webkitAudioContext)(); } catch { return; } out = ctx.createGain(); out.gain.value = muted ? 0 : 0.8; out.connect(ctx.destination);
    noise = ctx.createBuffer(1, ctx.sampleRate * 2, ctx.sampleRate); const d = noise.getChannelData(0); let b = 0; for (let i = 0; i < d.length; i++) { b = b * 0.93 + (Math.random() * 2 - 1) * 0.2; d[i] = b; }
    for (let i = 0; i < voices; i++) { const g = ctx.createGain(), pan = ctx.createStereoPanner(), n = ctx.createBufferSource(), nf = ctx.createBiquadFilter(), ng = ctx.createGain(), o = ctx.createOscillator(), of = ctx.createBiquadFilter(), og = ctx.createGain(); n.buffer = noise; n.loop = true; nf.type = 'bandpass'; nf.Q.value = 0.6; o.type = 'sawtooth'; of.type = 'lowpass'; g.gain.value = 0; n.connect(nf).connect(ng).connect(g); o.connect(of).connect(og).connect(g); g.connect(pan).connect(out); n.start(0, i * 0.37); o.start(); V.push({ g, pan, nf, ng, o, of, og, v: null }); }
  }
  function step(list, camera) { // list: vehicles, nearest first
    if (!ctx || ctx.state !== 'running') return; const e = camera.matrixWorld.elements, t = ctx.currentTime, k = 0.06, want = list.slice(0, voices).filter((v) => v.eyeDist < 70); for (const q of V) if (q.v && !want.includes(q.v)) q.v = null;
    for (const v of want) if (!V.some((q) => q.v === v)) { const q = V.find((o) => !o.v); if (q) q.v = v; }
    for (const q of V) { const v = q.v; if (!v) { q.g.gain.setTargetAtTime(0, t, 0.08); continue; }
      const d = Math.max(3, v.eyeDist), s = Math.abs(v.speed), dx = v.position.x - e[12], dz = v.position.z - e[14], side = (dx * e[0] + dz * e[2]) / d, gear = s < 5 ? s / 5 : s < 11 ? (s - 2) / 9 : (s - 5) / 15, rpm = 800 + 2300 * Math.min(1, gear) + (v.accel > 0.3 ? 500 : 0);
      q.g.gain.setTargetAtTime(Math.min(0.5, 3 / d) * Math.max(0, 1 - d / 75), t, k); q.pan.pan.setTargetAtTime(Math.max(-0.8, Math.min(0.8, side)), t, k); q.o.frequency.setTargetAtTime((rpm / 60) * (v.type === 'tico' ? 1.5 : 2), t, k); q.of.frequency.setTargetAtTime(v.bus ? 420 : 300 + rpm * 0.15, t, k); q.og.gain.setTargetAtTime(v.stalled ? 0 : v.bus ? 0.05 : 0.2 + (v.accel > 0.3 ? 0.12 : 0), t, k); q.nf.frequency.setTargetAtTime(350 + s * 45, t, k); q.ng.gain.setTargetAtTime(Math.min(0.9, s / 14), t, k); }
  }
  function horn(v, time = 0.4) { if (!ctx || ctx.state !== 'running' || muted) return; const d = Math.max(4, v.eyeDist || 30); if (d > 110) return; const t = ctx.currentTime, g = ctx.createGain(), f = ctx.createBiquadFilter(), base = v.bus ? 300 : v.type === 'tico' ? 455 : 405; f.type = 'lowpass'; f.frequency.value = 2200; g.gain.setValueAtTime(0, t); g.gain.linearRampToValueAtTime(Math.min(0.22, 1.6 / d), t + 0.02); g.gain.setValueAtTime(Math.min(0.22, 1.6 / d), t + time); g.gain.linearRampToValueAtTime(0, t + time + 0.05); for (const h of [base, base * 1.25]) { const o = ctx.createOscillator(); o.type = 'square'; o.frequency.value = h; o.connect(f); o.start(t); o.stop(t + time + 0.1); } f.connect(g).connect(out); }
  return { start, step, horn, mute(on) { muted = on; if (out) out.gain.setTargetAtTime(on ? 0 : 0.8, ctx.currentTime, 0.05); }, dispose() { for (const q of V) { q.o.stop(); q.g.disconnect(); q.pan.disconnect(); } out?.disconnect(); V = []; ctx = null; }, get on() { return !!ctx; } };
}
