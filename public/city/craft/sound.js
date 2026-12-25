// The ear for water and crafts: a worklet that hums (sound-worklet.js) and short sounds that are worked out once: splashes, a knock, bending metal.
const TAU = Math.PI * 2, dice = (s) => () => ((s = (s * 16807) % 2147483647) / 2147483647);

/** Water pushed aside, which is noise that grows darker, and then many small bubbles, each a short rising tone. k: how big, 0 to 1 */
export function splash(k, seed, SR) {
  const roll = dice(seed * 31 + 7), between = (a, b) => a + (b - a) * roll(), long = 0.35 + k * 1.3, n = Math.floor(SR * (long + 0.3)), o = new Float32Array(n); let a = 0, b = 0;
  for (let i = 0; i < n; i++) { const t = i / SR, e = Math.min(1, t / (0.006 + 0.03 * k)) * (Math.exp(-t / (0.05 + 0.2 * k)) + 0.22 * Math.exp(-t / (0.3 * long))), hi = 900 + 5200 * Math.exp(-t / (0.07 + 0.16 * k)), lo = 130 + 260 * (1 - k); a += (1 - Math.exp(-TAU * hi / SR)) * (roll() * 2 - 1 - a); b += (1 - Math.exp(-TAU * lo / SR)) * (a - b); o[i] = (a - b) * e * (0.5 + 0.7 * k); }
  for (let j = 0; j < Math.floor(14 + k * 70); j++) { const at = roll() ** 1.4 * long, f = between(420, 2300) * (1.3 - 0.6 * k), d = between(0.008, 0.035), amp = between(0.02, 0.09) * (1 - at / long * 0.7), from = Math.floor((at + 0.02) * SR); let ph = 0; for (let i = 0, m = Math.min(Math.floor(d * 5 * SR), n - from); i < m; i++) { const t = i / SR; ph += TAU * f * (1 + t / d * 0.12) / SR; o[from + i] += Math.sin(ph) * amp * Math.exp(-t / d) * Math.min(1, i / 40); } }
  return level(o, 0.35 + 0.6 * k);
}
/** Metal that bends, or with `soft` only a dull knock */
export function crash(k, seed, SR, soft = false) {
  const roll = dice(seed * 53 + 11), long = soft ? 0.25 : 0.5 + k * 0.7, n = Math.floor(SR * long), o = new Float32Array(n), M = soft ? [] : Array.from({ length: 14 }, () => [180 + roll() ** 2 * 3600, 0.03 + roll() * 0.16, roll() * 0.12, roll() * TAU, roll() * long * 0.3]); let a = 0, b = 0;
  for (let i = 0; i < n; i++) { const t = i / SR; a += 0.28 * (roll() * 2 - 1 - a); b += 0.02 * (a - b); let v = Math.sin(TAU * (74 - 60 * t) * t) * Math.exp(-t / 0.06) * 0.9 + (soft ? b * 2 : a - b) * Math.exp(-t / (soft ? 0.03 : 0.05 + 0.12 * k)) * 0.8; for (const [f, d, g, p, at] of M) if (t > at) v += Math.sin(TAU * f * t + p) * g * Math.exp(-(t - at) / d); o[i] = v * Math.min(1, i / 60); }
  return level(o, soft ? 0.5 : 0.55 + 0.4 * k);
}
function level(o, to) { let top = 0.01; for (const v of o) top = Math.max(top, Math.abs(v)); const n = o.length; for (let i = 0; i < n; i++) o[i] *= to / top * Math.min(1, (n - 1 - i) / 480); return o; }

const SIZES = [[0.12, 1], [0.14, 2], [0.1, 3], [0.5, 4], [0.55, 5], [0.45, 6], [1, 7], [0.95, 8]], GROUPS = { drop: [0, 3], body: [3, 3], car: [6, 2], crash: [8, 2], thump: [10, 1] };
/** How many short sounds there are, and one of them (called in sound-maker.js) */
export const SHORT = 11, short = (i, rate) => (i < 8 ? splash(...SIZES[i], rate) : crash(i === 8 ? 0.6 : 1, i, rate, i === 10));

export function createSound({ game, base, T }) {
  const cam = game.camera, right = new T.Vector3(), q = new T.Vector3(), of = { near: 0, pan: 0 }, bufs = []; let ctx = null, maker = null, out = null, hum = null, asked = false, quiet = null, beat = 0, still = 0, live = 0;
  const me = {
    get on() { return !!ctx && ctx.state === 'running' && !game.quiet; },
    /** Loudness of something, 1 when close, and from which side */
    of(at, reach) { q.copy(at).sub(cam.position); const l = q.length(); of.near = 1 / (1 + Math.max(0, l - reach * 0.4) / reach); right.setFromMatrixColumn(cam.matrixWorld, 0); of.pan = l > 0.1 ? q.dot(right) / l * Math.min(1, l / 10) : 0; return of; },
    /** One short sound: k up to 0.25 a hand, up to 0.7 a body, more a car; or the name of a group */
    say(k, at, gain, fast = 1) { if (!me.on || live > 14) return; const [from, n] = GROUPS[typeof k === 'string' ? k : k < 0.25 ? 'drop' : k < 0.7 ? 'body' : 'car'], b = bufs[from + Math.floor(Math.random() * n)]; if (!b) return; const { near, pan } = me.of(at, 11), g = gain * near; if (g < 0.012) return;
      const s = ctx.createBufferSource(), v = ctx.createGain(), p = ctx.createStereoPanner(); s.buffer = b; s.playbackRate.value = fast; v.gain.value = g; p.pan.value = pan * 0.8; s.connect(v).connect(p).connect(out); live++; s.onended = () => { live--; p.disconnect(); }; s.start(); },
    /** Every picture: what the hum is to sound like; null: nothing is near */
    step(dt, want) {
      if (!ctx) { if (!game.audio || game.audio.state !== 'running') return; ctx = game.audio; out = ctx.createGain(); out.connect(ctx.destination); }
      if (!maker) { const rate = ctx.sampleRate; maker = new Worker(base + 'sound-maker.js', { type: 'module' }); maker.onmessage = ({ data: d }) => { const b = ctx.createBuffer(1, d.length, rate); b.copyToChannel(d, 0); bufs.push(b); }; maker.onerror = (e) => console.warn('craft sound', e.message); maker.postMessage(rate); }
      if (quiet !== (game.quiet || game.menu.open)) { quiet = game.quiet || game.menu.open; out.gain.setTargetAtTime(quiet ? 0 : 0.85, ctx.currentTime, 0.05); }
      if (want && !asked) { asked = true; ctx.audioWorklet?.addModule(new URL('sound-worklet.js', base)).then(() => { hum = new AudioWorkletNode(ctx, 'craft-hum', { numberOfInputs: 0, outputChannelCount: [2] }); }).catch((e) => console.warn('craft sound', e)); }
      if (!hum || (beat += dt) < 0.03) return; beat = 0; still = want ? 0 : still + 0.03; if (want) { if (!hum.wired) { hum.connect(out); hum.wired = true; } hum.port.postMessage(want); } else if (hum.wired && still < 0.1) hum.port.postMessage({}); else if (hum.wired && still > 2) { hum.disconnect(); hum.wired = false; }
    },
    dispose() { maker?.terminate(); hum?.port.postMessage('end'); hum?.disconnect(); out?.disconnect(); },
  };
  return me;
}
