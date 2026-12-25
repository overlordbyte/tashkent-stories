// Siren, synthesised: a slow wail far away, a quick yelp close by, bent by speed and dulled by distance and houses. Two voices at most.
// tone: { low, wide } in Hz, { slow, quick } seconds of one round far away and close by
export function createSiren(voices = 2, { low = 620, wide = 830, slow = 4.4, quick = 0.34 } = {}) {
  let ctx = null, out = null; const list = []; let clock = 0;
  function build(c) {
    ctx = c; const comp = c.createDynamicsCompressor(); comp.threshold.value = -20; comp.ratio.value = 6; out = c.createGain(); out.gain.value = 1; out.connect(comp); comp.connect(c.destination); list.length = 0;
    const horn = new Float32Array(257); for (let i = 0; i < 257; i++) horn[i] = Math.tanh((i / 128 - 1) * 2.6);
    for (let i = 0; i < voices; i++) {
      const o = c.createOscillator(), o2 = c.createOscillator(), mix = c.createGain(), shape = c.createWaveShaper(), body = c.createBiquadFilter(), high = c.createBiquadFilter(), far = c.createBiquadFilter(), g = c.createGain(), pan = c.createStereoPanner();
      o.type = 'sawtooth'; o2.type = 'square'; mix.gain.value = 0.42; shape.curve = horn; body.type = 'peaking'; body.frequency.value = 1500; body.Q.value = 0.9; body.gain.value = 9; high.type = 'highpass'; high.frequency.value = 420; far.type = 'lowpass'; far.frequency.value = 6000; g.gain.value = 0;
      o.connect(mix); o2.connect(mix); mix.connect(shape); shape.connect(high); high.connect(body); body.connect(far); far.connect(g); g.connect(pan); pan.connect(out); o.start(); o2.start(); list.push({ o, o2, far, g, pan, phase: i * 0.37, on: false });
    }
  }
  return {
    // cars: { position, velocity, siren, blocked }[]; camera: THREE camera
    step(dt, audio, cars, camera, quiet) {
      if (audio && audio !== ctx && audio.state === 'running') build(audio); if (!ctx || ctx.state !== 'running') return; clock += dt; const t = ctx.currentTime, e = camera.matrixWorld.elements, cx = e[12], cy = e[13], cz = e[14];
      const near = quiet ? [] : cars.filter((c) => c.siren && !c.wrecked).map((c) => ({ c, d: Math.hypot(c.position.x - cx, c.position.y - cy, c.position.z - cz) })).filter((q) => q.d < 420).sort((a, b) => a.d - b.d);
      list.forEach((v, i) => { const q = near[i]; if (!q) { if (v.on) { v.g.gain.setTargetAtTime(0, t, 0.12); v.on = false; } return; } v.on = true; const { c, d } = q, dx = (c.position.x - cx) / (d || 1), dz = (c.position.z - cz) / (d || 1);
        v.phase += dt / (d < 30 ? quick : slow); const p = v.phase % 1, w = d < 30 ? (p < 0.7 ? p / 0.7 : (1 - p) / 0.3) : 0.5 - 0.5 * Math.cos(2 * Math.PI * p ** 0.8), away = c.velocity.x * dx + c.velocity.z * dz, f = (low + wide * w) * (343 / (343 + Math.max(-60, Math.min(60, away)))) * (1 + i * 0.021);
        v.o.frequency.setTargetAtTime(f, t, 0.012); v.o2.frequency.setTargetAtTime(f * 1.004, t, 0.012); v.g.gain.setTargetAtTime((i ? 0.1 : 0.16) / (1 + d / 22) * (c.blocked ? 0.6 : 1), t, 0.06); v.far.frequency.setTargetAtTime(Math.max(900, (c.blocked ? 2600 : 7000) / (1 + d / 90)), t, 0.1); v.pan.pan.setTargetAtTime(Math.max(-0.8, Math.min(0.8, dx * e[0] + dz * e[2])), t, 0.05); });
    },
    level: () => list.filter((v) => v.on).length,
    dispose() { for (const v of list) { v.o.stop(); v.o2.stop(); } out?.disconnect(); list.length = 0; ctx = null; },
  };
}
