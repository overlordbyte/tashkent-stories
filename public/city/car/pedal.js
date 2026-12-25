// What a bicycle has and a motorcycle has not: pedals that carry the feet, and the small sounds of chain, freewheel and bell, all made here.
/** Where the pedals are, in the space of the bicycle; crank: turned so far, radians. cfg: { at, arm, x } of the axle, the arms and the middle of a pedal. */
export function pedalsAt(cfg, crank, out) {
  const y = Math.sin(crank) * cfg.arm, z = Math.cos(crank) * cfg.arm; out.L.set(cfg.x, cfg.at[1] - y, cfg.at[2] + z); out.R.set(-cfg.x, cfg.at[1] + y, cfg.at[2] - z); return out;
}

const make = (ctx, sec, f) => { const b = ctx.createBuffer(1, Math.ceil(ctx.sampleRate * sec), ctx.sampleRate); f(b.getChannelData(0), ctx.sampleRate); return b; };
const ping = (o, sr, at, f, decay, amp) => { const a = Math.floor(at * sr), k = Math.exp(-1 / (decay * sr)), w = Math.PI * 2 * f / sr, n = Math.min(o.length, Math.floor(decay * 7 * sr)); let e = amp; for (let i = 0; i < n; i++) { o[(a + i) % o.length] += Math.sin(w * i) * e; e *= k; } }; // goes round the end, so a loop has no gap
/** audio: a CarAudio that is running. step({ speed, crank rate, bell }) once per picture. */
export function createPedalSounds(audio) {
  let tick = null, chain = null, bell = null, was = false;
  function start() {
    const c = audio.ctx, loop = (b) => { const s = c.createBufferSource(), g = c.createGain(); s.buffer = b; s.loop = true; g.gain.value = 0; s.connect(g); g.connect(audio.bus); s.start(); return { s, g }; };
    tick = loop(make(c, 1, (o, sr) => { for (let i = 0; i < 40; i++) { ping(o, sr, i / 40, 3900 + (i % 3) * 260, .0016, .5); ping(o, sr, i / 40 + .0007, 2300, .0025, .22); } })); // 40 pawls a second at rate 1
    chain = loop(make(c, 1, (o, sr) => { let l = 0; for (let i = 0; i < 46; i++) { ping(o, sr, i / 46 + Math.random() * .004, 1500 + Math.random() * 900, .004, .12 + .1 * Math.random()); } for (let i = 0; i < o.length; i++) { l += .3 * (Math.random() * 2 - 1 - l); o[i] += l * .06 * (1 + .6 * Math.sin(i / sr * Math.PI * 2)); } }));
    bell = make(c, 1.6, (o, sr) => { for (const [t, a] of [[0, 1], [.13, .8]]) for (const [f, d, q] of [[2140, .30, .34], [2163, .26, .2], [4310, .16, .2], [6420, .07, .12], [5480, .10, .1]]) { const at = Math.floor(t * sr); for (let i = at; i < o.length; i++) { const u = (i - at) / sr; o[i] += Math.sin(Math.PI * 2 * f * u) * q * a * Math.exp(-u / d) * Math.min(1, u * 900); } } });
  }
  return {
    step({ speed, turns, ring }) {
      if (!audio?.ready || !audio.ctx) return; if (!tick) start(); const t = audio.ctx.currentTime, rolls = speed > .7; // the freewheel is heard while the pedals rest
      tick.g.gain.setTargetAtTime(rolls && !turns ? .05 : 0, t, .04); tick.s.playbackRate.setTargetAtTime(Math.min(2.2, .15 + speed / 8), t, .05);
      chain.g.gain.setTargetAtTime(rolls && turns ? .035 + Math.min(.05, speed * .004) : 0, t, .06); chain.s.playbackRate.setTargetAtTime(Math.min(1.6, .4 + speed / 12), t, .08);
      if (ring && !was) { const s = audio.ctx.createBufferSource(), g = audio.ctx.createGain(); s.buffer = bell; g.gain.value = .3; s.connect(g); g.connect(audio.bus); s.start(); } was = !!ring;
    },
  };
}
