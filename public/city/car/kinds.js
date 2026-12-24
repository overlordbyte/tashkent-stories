// Driving numbers of the vehicles in catalog.js, worked out from a few figures of each one: weight, power, top speed, sizes.
// `kind` says how that sort of vehicle drives (grip, body roll, ride, steering); the engine shape comes from `fuel`. Test with tools/try-catalog.mjs.
import { vehicle } from './physics.js';
import { JAWA } from './bike-physics.js';

// torque curves as [rpm / red line, share of the peak]
const FUEL = {
  petrol: { red: 6400, idle: 800, curve: [[0, .42], [.13, .66], [.3, .85], [.55, .98], [.68, 1], [.85, .93], [1, .8], [1.05, .55]] },
  sharp: { red: 7600, idle: 850, curve: [[0, .4], [.12, .6], [.35, .84], [.6, .97], [.75, 1], [.9, .95], [1, .86], [1.05, .6]] },
  turbo: { red: 6300, idle: 780, curve: [[0, .36], [.13, .58], [.27, .95], [.36, 1], [.72, 1], [.88, .88], [1, .72], [1.05, .5]] },
  old: { red: 5400, idle: 820, curve: [[0, .5], [.15, .78], [.35, .96], [.55, 1], [.75, .93], [.9, .8], [1, .66], [1.06, .45]] },
  diesel: { red: 4500, idle: 780, curve: [[0, .4], [.18, .62], [.38, .97], [.45, 1], [.62, 1], [.8, .84], [1, .6], [1.06, .35]] },
  lorry: { red: 2300, idle: 580, curve: [[0, .4], [.26, .66], [.44, 1], [.62, 1], [.78, .9], [.92, .76], [1.04, .5]] },
  race: { red: 8200, idle: 1150, curve: [[0, .4], [.12, .56], [.35, .82], [.6, .97], [.78, 1], [.92, .95], [1, .86], [1.05, .6]] },
};
// first: speed in km/h at which first gear runs out; n: gears; cg: height of the centre of mass as a share of the height; cd: air resistance as a share of width x height
const KIND = {
  sedan: { cg: .36, ride: [1.3, 1.45], roll: .075, mu: .98, first: 52, n: 6, cd: .27 },
  hetchbek: { cg: .36, ride: [1.4, 1.6], roll: .078, mu: .97, first: 48, n: 5, cd: .29 },
  universal: { cg: .36, ride: [1.3, 1.5], roll: .078, mu: .98, first: 50, n: 6, cd: .28 },
  krossover: { cg: .37, ride: [1.3, 1.45], roll: .085, mu: .96, first: 48, n: 6, cd: .31, calm: .9 },
  jip: { cg: .36, ride: [1.2, 1.35], roll: .1, mu: .92, first: 42, n: 6, cd: .42, calm: .8, travel: [-.14, .09] },
  sport: { cg: .355, ride: [1.8, 2], roll: .048, mu: 1.15, first: 70, n: 6, cd: .27, down: .6, back: 1.07 },
  kabriolet: { cg: .37, ride: [1.6, 1.75], roll: .058, mu: 1.06, first: 60, n: 6, cd: .3, back: 1.04 },
  pikap: { cg: .37, ride: [1.25, 1.55], roll: .095, mu: .92, first: 44, n: 6, cd: .38, calm: .82, travel: [-.13, .085] },
  miniven: { cg: .37, ride: [1.25, 1.45], roll: .088, mu: .93, first: 44, n: 6, cd: .3, calm: .88 },
  furgon: { cg: .34, ride: [1.25, 1.5], roll: .09, mu: .9, first: 36, n: 6, cd: .33, calm: .82 },
  avtobus: { cg: .33, ride: [1.15, 1.2], roll: .08, mu: .82, first: 17, n: 6, cd: .56, calm: .8, front: .38, lock: .75, brakeFront: .5 },
  yuk: { cg: .33, ride: [1.35, 1.6], roll: .075, mu: .82, first: 13, n: 8, cd: .7, calm: .8, front: .42, lock: .7, brakeFront: .52 },
  fura: { cg: .2, ride: [1.6, 2], roll: .028, mu: .82, first: 10, n: 10, cd: .56, front: .6, lock: .75, brakeFront: .55, back: 1.1 },
};

/** Spec for physics.js. size: { length, width, height }; axis: [half track front, rear]; more overrides what was worked out. */
export function build({ kind, fuel = 'petrol', drive = 'front', mass, kw, top, wheelbase, axis, radius, centre = 0, size, front, red, n, nm, ...more }) {
  const k = KIND[kind], strong = kw / mass > .12, heavy = mass > 5000, small = size.height < 1.6, v = top / 3.6, wheel = { radius, mass: heavy ? 180 : 14 + mass * .017 };
  const cd = k.cd * size.width * size.height * (small ? 1 : .96), power = kw * 1000;
  const cg = Math.min(k.cg * size.height, Math.min(...axis) / (k.mu * 1.36)); // low enough to slide before it tips over: nobody wants to lie on the roof after one bend
  const base = {
    mass, cgHeight: +cg.toFixed(3), frontWeight: front || k.front || (drive === 'front' ? .6 : drive === 'all' ? .54 : .51), wheelbase, halfTrack: axis[0], halfTrackRear: axis[1], bodyCentre: centre, size, wheel, ride: k.ride, roll: k.roll, mu: k.mu, dragArea: +cd.toFixed(3),
    drive, rolling: heavy ? .008 : .012, tc: heavy ? .7 : drive === 'front' ? strong || size.height > 2 ? .8 : 0 : .88, rearGrip: k.back || (drive === 'front' ? 1 : 1.05), ...(k.calm && { calm: k.calm }), ...(k.down && { downforce: k.down }), ...(k.travel && { travel: k.travel }), ...(k.lock && { steerLock: k.lock }), ...(k.brakeFront && { brakeFront: k.brakeFront }),
  };
  const spin = v / radius * 30 / Math.PI; // wheel rpm at top speed
  if (fuel === 'electric') { const finalDrive = 9.2; return vehicle({ ...base, peakTorque: nm, electric: { power, topRpm: Math.round(spin * finalDrive * 1.02) }, gears: [1], reverse: 1, finalDrive, ...more }); }
  const f = FUEL[fuel], redline = red || f.red, peak = Math.max(...f.curve.map(([r, t]) => r * t)), peakTorque = Math.round(power / (peak * redline * Math.PI / 30)), count = n || k.n;
  const last = .8, span = Math.max(1.3, top / k.first), gears = Array.from({ length: count }, (_, i) => { const u = i / (count - 1); return +(last * span ** (1 - u) ** (heavy ? 1 : .86) * 1).toFixed(3); }), finalDrive = +(redline * (heavy ? .98 : .93) / (spin * last)).toFixed(3);
  return vehicle({ ...base, peakTorque, engine: { idle: f.idle, redline, cut: Math.round(redline * 1.035), inertia: heavy ? 2.2 : .05 + .11 * peakTorque / 134, curve: f.curve.map(([r, t]) => [Math.round(r * redline), Math.round(t * peakTorque)]) }, gears, reverse: +(gears[0] * .95).toFixed(3), finalDrive, ...more });
}

/** Spec for bike-physics.js: a motorcycle for its own weight, power curve and lean. */
export const rider = (o) => ({ ...JAWA, ...o, wheel: { ...JAWA.wheel, ...o.wheel }, tyre: { ...JAWA.tyre, ...o.tyre } });
