import * as shots from './oneshots.js';

const GESTURES = ['pointerup', 'touchend', 'click', 'keydown'];

// Car sound for one listener. Call start() from a click or key press; if the browser still holds the sound back,
// it is released on the next click, tap or key. state says what is going on, level() how loud the output is right now.
export class CarAudio {
  constructor({ base = './', volume = 1, cylinders = 4, voice = {}, weight = 1180 } = {}) { Object.assign(this, { base, volume, cylinders, voice }); this.deep = (1180 / weight) ** .09; // heavier bodies ring lower
    this.bank = {}; this.ready = false; this.muted = false; }

  async start() {
    if (this.ctx) return this.wake();
    const A = globalThis.AudioContext || globalThis.webkitAudioContext; if (!A) return;
    const ctx = this.ctx = new A({ latencyHint: 'interactive' }), sr = ctx.sampleRate;
    this.master = ctx.createGain(); this.master.gain.value = this.volume;
    const comp = ctx.createDynamicsCompressor(); comp.threshold.value = -16; comp.knee.value = 14; comp.ratio.value = 5; comp.attack.value = .004; comp.release.value = .22;
    this.bus = ctx.createGain(); this.air = ctx.createBiquadFilter(); this.air.type = 'lowpass'; this.air.frequency.value = 18000;
    this.verb = ctx.createConvolver(); this.send = ctx.createGain(); this.send.gain.value = .16;
    const ir = shots.street(sr), b = ctx.createBuffer(2, ir.length, sr); b.copyToChannel(ir, 0); b.copyToChannel(shots.street(sr, 77), 1); this.verb.buffer = b;
    this.bus.connect(this.air); this.air.connect(comp); this.air.connect(this.send); this.send.connect(this.verb); this.verb.connect(comp); comp.connect(this.master); this.master.connect(ctx.destination);
    this.meter = ctx.createAnalyser(); this.meter.fftSize = 2048; this.master.connect(this.meter); if (this.muted) this.master.gain.value = 0;
    this.wake = () => { if (this.ctx && this.ctx.state !== 'running') return this.ctx.resume().catch(() => {}); }; for (const g of GESTURES) addEventListener(g, this.wake, true); this.wake();
    const options = { numberOfInputs: 0, outputChannelCount: [2], processorOptions: { cylinders: this.cylinders, voice: this.voice } }, wait = new Promise((_, no) => setTimeout(() => no(new Error('worklet timed out')), 4000));
    try {
      await Promise.race([ctx.audioWorklet.addModule(this.base + 'engine-worklet.js'), wait]); if (this.ctx !== ctx) return;
      const node = this.node = new AudioWorkletNode(ctx, 'car-synth', options); this.push = (p) => node.port.postMessage(p); this.engine = 'worklet';
      node.onprocessorerror = () => { node.disconnect(); this.plain(ctx); };
    } catch (e) { if (this.ctx !== ctx) return; console.warn('car sound: main thread synth,', e.message); await this.plain(ctx); if (this.ctx !== ctx) return; }
    if (this.engine === 'worklet') this.node.connect(this.bus); this.ready = true;
    // build one-shots a few at a time so the first frames stay smooth
    const jobs = { soft: [.08, .16, .22], mid: [.42, .5, .58], hard: [.9, 1, 1] };
    const todo = [['thump', () => shots.thump(sr)], ...Object.entries(jobs).flatMap(([k, a]) => a.map((p, i) => [k, () => shots.crash(sr, p, i + 1 + p * 10)])), ['glass', () => shots.glass(sr)], ['clunk', () => shots.clunk(sr)], ['boom', () => shots.explosion(sr)]];
    for (const [k, f] of todo) { const d = f(), q = ctx.createBuffer(1, d.length, sr); q.copyToChannel(d, 0); (this.bank[k] ??= []).push(q); await new Promise((r) => setTimeout(r, 16)); }
  }

  // Browsers without a working AudioWorklet: the same synth on the main thread
  async plain(ctx) {
    const { CarSynth } = await import('./engine-worklet.js'); if (this.ctx !== ctx) return; const s = new CarSynth(ctx.sampleRate, this.cylinders, this.voice);
    this.node = ctx.createScriptProcessor(2048, 0, 2); this.node.onaudioprocess = (e) => s.render(e.outputBuffer.getChannelData(0), e.outputBuffer.getChannelData(1)); this.push = (p) => s.set(p); this.engine = 'main'; this.node.connect(this.bus);
  }

  // 'off' not started, 'loading', 'blocked' the browser waits for a click, 'muted', 'on'
  get state() { return !this.ctx ? 'off' : this.ctx.state !== 'running' ? 'blocked' : !this.ready ? 'loading' : this.muted ? 'muted' : 'on'; }
  // loudness of what is sent to the speakers, 0..1
  level() { if (!this.meter) return 0; const b = this.buf ??= new Float32Array(2048); this.meter.getFloatTimeDomainData(b); let s = 0; for (const v of b) s += v * v; const db = 10 * Math.log10(s / 2048 + 1e-9); return Math.max(0, Math.min(1, (db + 54) / 48)); }

  // name: thump, soft, mid, hard, glass, clunk, boom
  play(name, gain = 1, { rate = 1, pan = 0, delay = 0 } = {}) {
    const set = this.bank[name]; if (!set || gain < .01 || !this.ctx) return;
    const c = this.ctx, s = c.createBufferSource(), g = c.createGain(), p = c.createStereoPanner(); s.buffer = set[Math.floor(Math.random() * set.length)];
    s.playbackRate.value = rate * (.94 + Math.random() * .12); g.gain.value = gain; p.pan.value = Math.max(-1, Math.min(1, pan)); s.connect(g); g.connect(p); p.connect(this.bus); s.start(c.currentTime + delay);
  }
  crash(severity, pan = 0) { // 0..1+
    const s = Math.min(1, severity); this.play(s < .2 ? 'soft' : s < .55 ? 'mid' : 'hard', .35 + .75 * s, { pan, rate: (1.12 - .16 * s) * this.deep });
  }
  mute(on) { this.muted = on; if (this.master) this.master.gain.setTargetAtTime(on ? 0 : this.volume, this.ctx.currentTime, .03); }

  // distance: camera to car, metres; inside: 0..1
  update(params, distance = 5, inside = 0) {
    if (!this.ready) return; this.push(params); const t = this.ctx.currentTime, d = Math.max(0, distance - 5);
    this.bus.gain.setTargetAtTime(inside > .5 ? .9 : 1 / (1 + d / 9), t, .05); this.air.frequency.setTargetAtTime(Math.max(900, 18000 / (1 + d / 35)), t, .05); this.send.gain.setTargetAtTime(inside > .5 ? .05 : .16 + Math.min(.2, d / 200), t, .1);
  }
  dispose() { if (this.wake) for (const g of GESTURES) removeEventListener(g, this.wake, true); this.ctx?.close().catch(() => {}); this.ready = false; this.ctx = null; }
}
