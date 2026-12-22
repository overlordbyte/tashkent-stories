// Impact sounds built from the physics of small metal, plastic and glass parts breaking. Pure functions: (sampleRate) -> Float32Array
const TAU = Math.PI * 2;
const random = (seed) => () => { seed = (seed + 0x6D2B79F5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
const make = (sr, s) => new Float32Array(Math.ceil(sr * s));
const mode = (o, sr, at, f, decay, amp, ph = 0) => { const a = Math.floor(at * sr), n = Math.min(o.length - a, Math.floor(decay * 6 * sr)), w = TAU * f / sr, k = Math.exp(-1 / (decay * sr)); let e = amp; for (let i = 0; i < n; i++) { o[a + i] += Math.sin(w * i + ph) * e * Math.min(1, i / 12); e *= k; } };
const burst = (o, sr, r, at, decay, amp, lo, hi) => { const a = Math.floor(at * sr), n = Math.min(o.length - a, Math.floor(decay * 6 * sr)), k = Math.exp(-1 / (decay * sr)), c1 = 1 - Math.exp(-TAU * hi / sr), c2 = 1 - Math.exp(-TAU * lo / sr); let e = amp, l = 0, h = 0; for (let i = 0; i < n; i++) { l += c1 * (r() * 2 - 1 - l); h += c2 * (l - h); o[a + i] += (l - h) * e * Math.min(1, i / 8); e *= k; } };
const drop = (o, sr, at, f0, f1, decay, amp) => { const a = Math.floor(at * sr), n = Math.min(o.length - a, Math.floor(decay * 6 * sr)); let p = 0; for (let i = 0; i < n; i++) { const t = i / sr; p += TAU * (f1 + (f0 - f1) * Math.exp(-t / .035)) / sr; o[a + i] += Math.sin(p) * amp * Math.exp(-t / decay) * Math.min(1, i / 20); } };
const finish = (o, sr, drive, peak) => { let m = 1e-9, l = 0; for (let i = 0; i < o.length; i++) { l += .003 * (o[i] - l); o[i] = Math.tanh((o[i] - l * .2) * drive); m = Math.max(m, Math.abs(o[i])); } const f = Math.floor(sr * .04); for (let i = 0; i < o.length; i++) { o[i] *= peak / m; if (i > o.length - f) o[i] *= (o.length - i) / f; } return o; };

const glassInto = (o, sr, r, at, amount, amp) => {
  burst(o, sr, r, at, .012, amp * 1.6, 2500, 12000);
  for (let i = 0; i < 90 * amount; i++) { const t = at + .01 + r() ** 2.2 * 1.1, f = 2600 + r() * 7200, a = amp * (.05 + .22 * r() ** 2) * Math.exp(-(t - at) * 1.6); mode(o, sr, t, f, .006 + r() * .035, a); mode(o, sr, t, f * (1.47 + r() * .3), .004 + r() * .018, a * .5); if (r() < .3) mode(o, sr, t + .03 + r() * .09, f * 1.01, .012, a * .4); }
};

export function crash(sr, power, seed = 1) { // power 0..1
  const r = random(seed * 7919 + 11), o = make(sr, .7 + power * 1.5), long = .05 + .30 * power;
  drop(o, sr, 0, 150 - 50 * power, 58 - 16 * power, .05 + .09 * power, 1.1 + .9 * power);
  burst(o, sr, r, 0, .03 + .05 * power, 2.6, 40, 480); burst(o, sr, r, 0, .008, 1.2, 900, 7000);
  // sheet metal folding: many short buckles, dense at first
  const N = Math.floor(14 + 150 * power);
  for (let i = 0; i < N; i++) {
    const t = r() ** 1.9 * long * 1.9, a = (.10 + .42 * r() ** 2) * Math.exp(-t / long), b = 210 + 1500 * r() ** 1.7;
    burst(o, sr, r, t, .004 + .012 * r(), a * 1.5, 300, 2600 + 3000 * r());
    for (let m = 0; m < 4; m++) mode(o, sr, t, b * (1 + m * (.53 + .5 * r())), (.010 + .045 * r()) / (1 + m * .4), a * .45 / (1 + m), r() * TAU);
  }
  // panels ringing, damped by paint and foam
  for (let i = 0; i < 6 + 10 * power; i++) mode(o, sr, r() * .02, 180 + 2700 * r() ** 1.5, .03 + .12 * r() * (.4 + power), .10 + .10 * r(), r() * TAU);
  // plastic bumper cracking
  for (let i = 0; i < 3 + 9 * power; i++) burst(o, sr, r, r() * long, .003 + .004 * r(), .5 + .5 * r(), 1200, 9000);
  if (power > .45) glassInto(o, sr, r, .02, (power - .3) * 1.1, .55);
  // parts falling back on the road
  for (let i = 0; i < power * 16; i++) { const t = .35 + r() * (o.length / sr - .6), f = 500 + 3000 * r(), a = .13 * r() * power; mode(o, sr, t, f, .02 + .04 * r(), a); mode(o, sr, t, f * 1.62, .015, a * .6); burst(o, sr, r, t, .004, a * 2, 500, 5000); }
  return finish(o, sr, .9 + .8 * power, .45 + .5 * power);
}
export function glass(sr, seed = 3) { const o = make(sr, 1.6); glassInto(o, sr, random(seed * 131), 0, 1.5, 1); return finish(o, sr, .8, .7); }
export function thump(sr, seed = 5) { const o = make(sr, .32), r = random(seed); drop(o, sr, 0, 120, 62, .035, 1); burst(o, sr, r, 0, .02, 1.3, 50, 420); mode(o, sr, .004, 240, .02, .25); mode(o, sr, .006, 610, .012, .10); return finish(o, sr, .8, .7); }
export function clunk(sr, seed = 9) { const o = make(sr, .5), r = random(seed); drop(o, sr, 0, 170, 82, .045, 1); burst(o, sr, r, 0, .012, 1, 200, 2400); for (const [f, d, a] of [[310, .03, .4], [540, .02, .3], [1240, .012, .22], [2380, .008, .14]]) mode(o, sr, .001, f, d, a); burst(o, sr, r, .034, .006, .7, 900, 5200); mode(o, sr, .034, 1850, .01, .22); return finish(o, sr, .9, .6); }
export function explosion(sr, seed = 13) {
  const r = random(seed), o = make(sr, 4.2); drop(o, sr, 0, 95, 31, .55, 2.2); burst(o, sr, r, 0, .015, 4, 300, 9000); burst(o, sr, r, 0, .30, 4, 30, 700); burst(o, sr, r, .02, .75, 5, 20, 210); burst(o, sr, r, .01, .12, 2, 400, 4000);
  for (let i = 0; i < 120; i++) { const t = .1 + r() ** 1.6 * 3, a = .5 * r() ** 2 * Math.exp(-t * .8), f = 300 + 3200 * r(); mode(o, sr, t, f, .01 + .05 * r(), a * .5); burst(o, sr, r, t, .005 + .01 * r(), a, 300, 5000); }
  return finish(o, sr, 1.1, .98);
}
// Street between buildings: a few hard echoes and a short diffuse tail
export function street(sr, seed = 21) { const r = random(seed), o = make(sr, 1.3); for (let i = 0; i < 14; i++) o[Math.floor((.013 + .16 * r()) * sr)] += (r() < .5 ? -1 : 1) * .5 * r(); let l = 0; for (let i = 0; i < o.length; i++) { const t = i / sr; l += .22 * ((r() * 2 - 1) - l); if (t > .02) o[i] += l * .30 * Math.exp(-t / .22); } return o; }
