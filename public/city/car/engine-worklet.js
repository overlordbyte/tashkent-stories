// Real-time car sound: engine with any number of cylinders (petrol, diesel, turbo) or electric motor, exhaust, intake, tyres, wind, scraping, fire, horn.
// Everything is computed from the physics, sample by sample, so there are no loops or crossfades to hear.
// Runs as an AudioWorklet; CarSynth can also be run offline.

const TAU = Math.PI * 2;
const clamp = (v, a, b) => (v < a ? a : v > b ? b : v);

// Small differences between cylinders: firing offset, strength, header length. Later cylinders repeat them a little changed.
const OFF = [0, .0035, -.003, .002], GAIN = [1, .93, 1.05, .96], HEAD = [.0021, .0024, .0023, .0026];
const BANK = [0, 1, 1, 0, 1, 0, 0, 1]; // which side of a V8 with a cross-plane crank fires next

class Band { // two-pole band-pass (state variable)
  constructor(sr) { this.sr = sr; this.a = 0; this.b = 0; this.set(500, 1); }
  set(f, q) { this.g = Math.tan(Math.PI * Math.min(f, this.sr * .45) / this.sr); this.k = 1 / q; this.d = 1 / (1 + this.g * (this.g + this.k)); return this; }
  run(x) { const v3 = x - this.b, v1 = this.d * (this.a + this.g * v3), v2 = this.b + this.g * v1; this.a = 2 * v1 - this.a; this.b = 2 * v2 - this.b; this.low = v2; return v1 * this.k; }
}
class Low { constructor(sr, f) { this.sr = sr; this.y = 0; this.set(f); } set(f) { this.c = 1 - Math.exp(-TAU * f / this.sr); return this; } run(x) { return (this.y += this.c * (x - this.y)); } }
class Pipe { // open-ended pipe: the wave travels, reflects inverted and loses its highs
  constructor(sr, seconds, back, damp) { this.b = new Float32Array(Math.ceil(sr * seconds) + 2); this.n = sr * seconds; this.i = 0; this.back = back; this.lp = new Low(sr, damp); }
  run(x) { const N = this.b.length, r = this.i - this.n + N, j = Math.floor(r), f = r - j, y = this.b[j % N] * (1 - f) + this.b[(j + 1) % N] * f; this.b[this.i] = x + this.lp.run(y) * this.back; this.i = (this.i + 1) % N; return y; }
}

export const PARAMS = { rpm: 0, load: 0, throttle: 0, on: 0, crank: 0, speed: 0, gearHz: 0, skidF: 0, skidR: 0, slideF: 0, slideR: 0, loose: 0, roll: 1, scrape: 0, inside: 0, fire: 0, steam: 0, horn: 0, misfire: 0, wind: 1, flat: 0, wheelHz: 0, rim: 0, hissAir: 0 };

export class CarSynth {
  // voice also takes diesel 0..1 (combustion clatter), turbo 0..1 (whistle, rush of air, blow-off), burble 0..1 (the uneven beat of a big V8)
  // and top, the red line in rpm, so that the turbo knows when the engine is working hard
  // voice: stroke 2 for a two-stroke, tone (exhaust pitch), rough (unevenness), horn [Hz, Hz], whine (electric motor pitch); cylinders 0 means electric
  constructor(sr, cylinders = 4, { tone = 1, rough = 1, horn = [418, 522], whine = 1, stroke = 4, diesel = 0, turbo = 0, burble = 0, top = 6000 } = {}) {
    Object.assign(this, { diesel, turbo, burble, top }); this.even = (4 / Math.max(4, cylinders)) ** .2; this.big = 1 + .055 * Math.max(0, cylinders - 4) + .25 * burble; // more cylinders: about the same loudness
    this.sr = sr; this.nc = cylinders; this.tone = tone; this.two = stroke === 2; this.rough = rough; this.hornHz = horn; this.whine = whine; this.motor = [0, 0, 0, 0, 0]; this.motorLow = new Low(sr, 1500); this.t = { ...PARAMS }; this.p = { ...PARAMS };
    this.ph = 0; this.cyl = Array.from({ length: cylinders }, (_, i) => ({ off: i / cylinders + OFF[i % 4] * (i < 4 ? 1 : .8), gain: GAIN[(i + (i >> 2)) % 4] * (1 - .5 * burble * BANK[i % 8]), amp: 1, last: 0, fire: 0 }));
    const B = (f, q) => new Band(sr).set(f, q);
    this.header = Array.from({ length: Math.max(4, cylinders) }, (_, i) => new Pipe(sr, HEAD[i % 4] * (1 + .07 * (i >> 2) + .25 * burble * BANK[i % 8]) / tone, -.42, 3500));
    this.pipe1 = new Pipe(sr, .0061 / tone, -.52, 1700); this.pipe2 = new Pipe(sr, .0113 / tone, -.44, 1000);
    this.muff = [B(92 * tone, 1.1), B(205 * tone, 1.3), B(430 * tone, 1.5), B(880 * tone, 1.6)]; this.muffLow = new Low(sr, 900); this.muffLow2 = new Low(sr, 1500); this.dc = new Low(sr, 18);
    this.hiss = B(1500, .7);
    this.intake = [B(165, 1.6), B(390, 2.2), B(760, 2.6)]; this.inNoise = B(950, .8);
    this.block = [B(1050, 5), B(1780, 6), B(2650, 7), B(4300, 6)]; this.tick = 0;
    this.cabin = [B(62, 1.4), B(118, 1.8), B(196, 2)]; this.cabLow = new Low(sr, 900); this.cabLow2 = new Low(sr, 1500);
    this.exLow = new Low(sr, 260); this.exLowIn = new Low(sr, 260); this.exBand = B(620, .55); this.exBandIn = B(480, .55); this.gearPh = 0; this.crankPh = 0;
    const side = () => ({ road: B(850, .7), rumble: new Low(sr, 110), rumble2: new Low(sr, 160), grit: B(2600, 1.1), wind: new Low(sr, 500), wind2: new Low(sr, 500), whistle: B(1900, 3), gust: 0, dust: B(700, .6) });
    this.L = side(); this.Rr = side(); this.Rr.road.set(930, .7); this.Rr.grit.set(3100, 1.1);
    this.sq = [0, 1].map((i) => ({ ph: 0, ph2: 0, jit: 0, slow: 0, env: 0, r: [B(760 + i * 90, 5), B(1520 + i * 170, 6), B(2450 + i * 260, 6)], n: B(1150, 1.2), rough: new Low(sr, 90) }));
    this.sc = [540, 910, 1370, 2110, 2890, 3970].map((f, i) => B(f, 9 + i)); this.scEnv = 0;
    this.fl = new Low(sr, 220); this.fb = B(420, .6); this.pop = 0; this.popB = B(1700, 1.5); this.stm = B(5200, .7);
    this.hornPh = [0, 0]; this.hornB = B(2100, 1.1); this.hornEnv = 0;
    this.flap = new Low(sr, 190); this.seed = 12345; this.flutter = 0;
    this.spool = 0; this.turboPh = 0; this.blow = 0; this.armed = false; this.rush = B(3000, 1.2); this.blowB = B(2300, .9); this.clat = [B(720, 3), B(1450, 3.5), B(2900, 4)];
  }
  rnd() { this.seed = (Math.imul(this.seed, 1664525) + 1013904223) | 0; return this.seed / 2147483648; }

  heal() { const { sr, nc, t } = this, voice = { stroke: this.two ? 2 : 4, tone: this.tone, rough: this.rough, horn: this.hornHz, whine: this.whine, diesel: this.diesel, turbo: this.turbo, burble: this.burble, top: this.top }; Object.assign(this, new CarSynth(sr, nc, voice), { t }); }

  // Values from the game; anything that is not a finite number is ignored, because one NaN would silence the filters for good
  set(o) { for (const k in PARAMS) if (Number.isFinite(o[k])) this.t[k] = o[k]; }

  render(L, R) {
    const { sr, p, t } = this, n = L.length, sm = 1 - Math.exp(-1 / (sr * .012));
    // filters follow slowly moving values once per block
    const spd = p.speed, load = p.load;
    this.muffLow.set(1300 + 2300 * load + p.rpm * .25); this.muffLow2.set(2300 + 3600 * load);
    for (const s of [this.L, this.Rr]) { const f = 160 + spd * 19; s.wind.set(f); s.wind2.set(f * 1.6); }
    for (const [i, s] of this.sq.entries()) { const slide = i ? p.slideR : p.slideF; s.f = (640 + i * 70) * (1 + .16 * Math.min(1, slide / 14)); }
    const rpmHz = p.rpm / 60, high = clamp((p.rpm - 2500) / 3500, 0, 1);
    const rn = p.rpm / this.top; if (this.turbo) { this.rush.set(1800 + 5200 * this.spool, 1.2); this.blowB.set(1300 + 1700 * this.blow, .9); }
    for (let i = 0; i < n; i++) {
      for (const k in p) p[k] += (t[k] - p[k]) * (k === 'horn' ? sm * 3 : sm);
      const w1 = this.rnd(), w2 = this.rnd(), ins = p.inside, out = 1 - ins;
      // ---------------- engine
      let eng = 0, cab = 0;
      if (!this.nc) { // electric: gear mesh and motor orders that climb with speed, inverter hiss under load, a soft hum at walking pace
        const hz = p.rpm / 60 * this.whine, m = this.motor, pull = Math.abs(p.load), turn = Math.min(1, p.rpm / 500) * p.on, fade = (f) => 1 / (1 + (f / 3200) ** 2);
        const tone = (j, f) => { m[j] = (m[j] + Math.min(f, sr * .4) / sr) % 1; return Math.sin(TAU * m[j]); };
        const a = tone(0, hz * 9.2), b = tone(1, hz * 24), c = tone(2, hz * 48.1), d = tone(3, 7800 + 40 * w1);
        const whine = (a * .050 * fade(hz * 9.2) + b * .034 * (.35 + pull) * fade(hz * 24) + c * .012 * pull * fade(hz * 48)) * turn * (.45 + .75 * pull);
        const slow = clamp(1 - p.speed / 8.5, 0, 1) * Math.min(1, p.speed / .8) * p.on, hum = (tone(4, 196 + p.speed * 9) * .5 + Math.sin(TAU * m[4] * 2) * .28 + Math.sin(TAU * m[4] * 3) * .12) * .13 * slow;
        eng = whine * 2.2 + d * .003 * pull * turn + hum + this.motorLow.run(w2) * .012 * pull * turn; cab = whine * 1.7 + hum * .6;
      } else if (p.rpm > 20) {
        this.ph += p.rpm / (this.two ? 60 : 120) / sr; if (this.ph >= 1) this.ph -= 1;
        let col = 0, suck = 0, knock = 0, clat = 0; const live = p.on;
        for (let c = 0; c < this.nc; c++) {
          const y = this.cyl[c]; let a = this.ph - y.off; a -= Math.floor(a);
          if (a < y.last) { y.amp = y.gain * (1 + this.rnd() * (.05 + .10 * (1 - p.load)) * this.rough) * (Math.abs(this.rnd()) < p.misfire ? .1 : 1); } // new cycle, never quite equal
          y.last = a;
          const force = (.20 + .80 * p.load) * y.amp * live + .05;
          let e = 0;
          if (a < .33) { const rise = Math.min(1, a / .009); e = force * rise * Math.exp(-a / (.036 + .02 * high)) + .20 * force * Math.sin(Math.PI * a / .33) + w1 * .10 * force * p.load * Math.exp(-a / .08); }
          col += this.header[c].run(e);
          if (this.diesel && a < .05) clat += y.amp * (.75 + .35 * p.load) * live * Math.exp(-a / .0045) * (1 + w1 * .9); // the fuel goes off all at once
          let v = a - .5; if (v < 0) v += 1; if (v < .27) suck -= Math.sin(Math.PI * v / .27) * (.25 + .75 * p.throttle) * y.amp;
          if (this.two) { // the port opens abruptly every turn and the expansion chamber answers: ring, ding, ding
            if (a < .4) { const q = force * Math.min(1, a / .012) * Math.exp(-a / .07); col += q * (.62 + .4 * high) + w1 * .22 * q * p.load; } if (p.load < .15 && this.rnd() > .99985) y.amp *= .15; continue;
          }
          let f = a - .74; if (f < 0) f += 1; if (f < .02) knock += y.amp * (.25 + .75 * p.load) * live * Math.exp(-f / .004);
        }
        if (this.nc > 4) { col *= this.even; suck *= this.even; clat *= this.even; }
        const g1 = this.pipe1.run(col), g2 = this.pipe2.run(g1 + w2 * .02 * p.load * high);
        let x = this.muffLow.run(g2 * .55 + g1 * .45); x = x - this.dc.run(x);
        let ex = this.muffLow2.run(x) * .55; for (const m of this.muff) ex += m.run(x) * .55;
        ex += this.hiss.run(w1 * Math.abs(x)) * .5 * (.2 + load);
        // decelerating: small pops in the pipe
        if (!this.diesel && p.throttle < .06 && p.rpm > 2600 && p.on > .5 && this.rnd() > .99993) this.pop = .5 + .5 * Math.abs(this.rnd());
        this.pop *= .996; ex += this.pop * w2 * .12;
        ex = Math.tanh(ex * 1.7 * this.big) * .62;
        let it = 0; const flow = .15 + .85 * p.throttle; for (const m of this.intake) it += m.run(suck); it = it * .34 * flow + this.inNoise.run(w2 * Math.abs(suck)) * .16 * flow * (.3 + high);
        this.tick += p.rpm / 60 * 4 / sr; if (this.tick >= 1) { this.tick -= 1; knock += (.18 + .1 * Math.abs(this.rnd())) * p.on; }
        let me = 0; for (const m of this.block) me += m.run(knock * (1 + w1 * .5)); me *= .30 * (.45 + .55 * high);
        if (this.diesel) { let q = 0; for (const m of this.clat) q += m.run(clat); me += q * .9 * this.diesel * (1 - .35 * Math.min(1, rn)); }
        this.gearPh += p.gearHz / sr; if (this.gearPh > 1) this.gearPh -= 1;
        const whine = (Math.sin(TAU * this.gearPh) + .4 * Math.sin(TAU * 2 * this.gearPh)) * .010 * (.3 + Math.abs(p.load)) * Math.min(1, p.gearHz / 300);
        const o = TAU * this.ph * this.nc, ord = Math.sin(o) * (.5 + .5 * p.load) + .35 * Math.sin(o * 2 + 1) + .16 * Math.sin(o * 3 + 2) + .10 * Math.sin(o * .5) * (p.load + (this.nc === 3 ? .8 : 0));
        eng = ex * 1.0 + it * .75 + me * .8 + whine;
        let bo = 0; for (const m of this.cabin) bo += m.run(ord); 
        cab = bo * .20 + this.cabLow2.run(this.cabLow.run(ex * .7 + it * .9)) * .95 + me * .16 + whine * .9;
        // Laptop and phone speakers drop everything under about 250 Hz, where a small engine has its weight.
        // Folding the low notes over gives their overtones, and the ear puts the missing note back.
        const low = this.exLow.run(eng), lowIn = this.exLowIn.run(cab), fold = this.exBand.run(Math.abs(low) * 1.6 + Math.max(0, low)) , foldIn = this.exBandIn.run(Math.abs(lowIn) * 1.6 + Math.max(0, lowIn));
        eng += fold * 2.2 + me * .5 * (1 - high); cab += foldIn * 1.8;
        const quiet = 1 - Math.min(1, p.rpm / 4200), gain = 1.05 + 1.35 * quiet * quiet; eng *= gain; cab *= gain * 1.05;
        if (this.turbo) { // spins up under load, sings, and lets the pressure go when the throttle shuts
          const aim = clamp(rn * 1.7, 0, 1) * clamp(p.load * 1.15, .12, 1) * p.on; this.spool += (aim - this.spool) * (aim > this.spool ? 1.7 : 1.1) / sr;
          const s2 = this.spool * this.spool; this.turboPh += (1500 + 6300 * this.spool * (1 - .35 * this.diesel)) / sr; if (this.turboPh > 1) this.turboPh -= 1;
          if (p.throttle > .5 && this.spool > .45) this.armed = true; else if (this.armed && p.throttle < .2) { this.armed = false; this.blow = Math.min(1, this.spool * 1.2); }
          this.blow *= 1 - 5.5 / sr; const air = (Math.sin(TAU * this.turboPh) * .030 + this.rush.run(w2) * .10) * s2 + this.blowB.run(w1) * this.blow * this.blow * .42 * (1 - .6 * this.diesel);
          eng += air * this.turbo; cab += air * this.turbo * .45;
        }
        if (p.crank > .01) { this.crankPh += (430 + 60 * Math.sin(TAU * this.ph * 4)) / sr; const s = (this.crankPh % 1) * 2 - 1; const st = this.sc[1].run(s * .5 + w1 * .3) * p.crank * .22; eng += st; cab += st * .5; }
      }
      const E = eng * out + cab * ins; // engine or motor
      // ---------------- tyres
      const v = p.speed, vr = Math.min(1.4, v / 32), rollA = vr ** 1.55 * p.roll, looseA = p.loose * Math.min(1, v / 9);
      let sk = 0;
      for (let s = 0; s < 2; s++) {
        const q = this.sq[s], aim = s ? p.skidR : p.skidF; q.env += (aim - q.env) * (aim > q.env ? .0012 : .0005);
        if (q.env < .002) continue;
        q.jit += (this.rnd() - q.jit) * .02; q.slow += (this.rnd() - q.slow) * .0009;
        const f = q.f * (1 + q.jit * .35 + q.slow * 1.4) * (.90 + .16 * q.env);
        q.ph += f / sr; if (q.ph > 1) q.ph -= 1; q.ph2 += f * 1.013 / sr; if (q.ph2 > 1) q.ph2 -= 1;
        // rubber sticks, then lets go: a skewed wave with a rough edge
        const saw = (q.ph < .82 ? q.ph / .82 : (1 - q.ph) / .18) * 2 - 1, saw2 = (q.ph2 < .8 ? q.ph2 / .8 : (1 - q.ph2) / .2) * 2 - 1;
        const rough = 1 + 2.2 * q.rough.run(this.rnd()), src = (saw + .7 * saw2) * rough * (1 - p.loose);
        let y = q.r[0].run(src) * .55 + q.r[1].run(src) * .42 + q.r[2].run(src) * .22; y += q.n.run(this.rnd()) * (.42 + .6 * p.loose);
        sk += y * q.env * q.env * .34;
      }
      const flat = p.flat > .02 ? p.flat * Math.max(0, Math.sin(TAU * (this.flutter = (this.flutter + p.wheelHz / sr) % 1))) ** 6 * this.flap.run(w1) * 7 : 0;
      // ---------------- wind, road, gravel in stereo
      const wa = Math.min(1.6, v / 40) ** 2.1 * p.wind, S = [0, 0];
      for (let c = 0; c < 2; c++) {
        const s = c ? this.Rr : this.L, a = c ? w2 : w1; s.gust += (this.rnd() - s.gust) * .00012;
        let y = s.road.run(a) * rollA * .15 + s.rumble2.run(s.rumble.run(a)) * rollA * 2.0;
        if (looseA > .01) { const g = Math.abs(this.rnd()) > 1 - .02 * Math.min(1, v / 14) ? this.rnd() * 5 : 0; y += (s.grit.run(g) * .30 + s.dust.run(a) * .12) * looseA; }
        const wn = s.wind2.run(s.wind.run(a)); y += wn * wa * 1.5 * (1 + s.gust * 14) + s.whistle.run(a) * wa * .018;
        S[c] = y * (1 - .55 * ins) + (ins > .01 ? s.rumble.y * rollA * 1.2 * ins : 0);
      }
      // ---------------- metal scraping
      let sx = 0; if (p.scrape + p.rim > .004) { this.scEnv += ((Math.abs(this.rnd()) > .6 ? 1 : .25) - this.scEnv) * .004; const e = (w1 * .6 + (Math.abs(w2) > .93 ? w2 * 2 : 0)) * (p.scrape + p.rim * (.6 + .4 * Math.sin(TAU * this.flutter))) * this.scEnv; for (const m of this.sc) sx += m.run(e) * 1.1; sx = Math.tanh(sx) * .6; }
      // ---------------- fire, steam, horn
      let fx = 0;
      if (p.fire > .005) { fx = this.fl.run(w1) * 1.1 + this.fb.run(w2) * .22; const c = Math.abs(this.rnd()) > .99965 ? this.rnd() * 9 : 0; fx = (fx + this.popB.run(c) * .9) * p.fire; }
      if (p.steam + p.hissAir > .005) fx += this.stm.run(w2) * (p.steam * .10 + p.hissAir * .5);
      let hn = 0; if (p.horn > .002) { for (let h = 0; h < 2; h++) { this.hornPh[h] = (this.hornPh[h] + this.hornHz[h] / sr) % 1; const y = Math.sin(TAU * this.hornPh[h]); hn += Math.tanh(4.5 * y + 1.2) ; } hn = (this.hornB.run(hn) * .8 + hn * .10) * p.horn * .30 * (1 - .5 * ins); }
      const mono = E * .62 + sk * (1 - .55 * ins) + flat + sx + fx * .5 + hn;
      L[i] = mono + S[0]; R[i] = mono + S[1];
      if (mono !== mono) { L.fill(0); R.fill(0); this.heal(); return; }
    }
  }
}

if (typeof registerProcessor === 'function') {
  registerProcessor('car-synth', class extends AudioWorkletProcessor {
    constructor(o) { super(); this.s = new CarSynth(sampleRate, o.processorOptions?.cylinders ?? 4, o.processorOptions?.voice); this.port.onmessage = (e) => this.s.set(e.data); }
    process(_, o) { const c = o[0]; this.s.render(c[0], c[1] || new Float32Array(c[0].length)); return true; }
  });
}
