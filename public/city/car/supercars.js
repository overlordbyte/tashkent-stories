// Driving numbers of the eight supercars in catalog.js. Use: spec: supercar('burgut', { wheelbase, halfTrack, size, bodyCentre, wheel }).
// Give only the sizes measured on the model; speed, engine and grip are set here and tuned together (tools/try-supercars.mjs).
import { vehicle } from './physics.js';

export const TOUGH = 5; // the player asked for five times tougher supercars: put `tough: TOUGH` in the catalogue entry

// kw at the flywheel, top in km/h (what the gearing is made for), shape of the torque curve as [rpm / red line, share of the peak]
const NATURAL = [[0, .4], [.12, .6], [.35, .84], [.6, .97], [.75, 1], [.9, .95], [1, .86], [1.05, .6]], BLOWN = [[0, .35], [.12, .55], [.3, .95], [.45, 1], [.75, 1], [.9, .9], [1, .8], [1.05, .5]];
const CARS = {
  burgut: { mass: 1430, kw: 560, redline: 8800, curve: NATURAL, drive: 'rear', front: .43, drag: .60, down: 1.0, mu: 1.32, top: 385 },
  humo: { mass: 1550, kw: 760, redline: 8500, curve: NATURAL, drive: 'all', front: .43, drag: .60, down: 1.2, mu: 1.36, top: 425 },
  semurg: { mass: 1900, kw: 1250, redline: 6900, curve: BLOWN, drive: 'all', front: .45, drag: .62, down: 1.4, mu: 1.36, top: 480 },
  yashin: { mass: 1980, kw: 1150, electric: true, drive: 'all', front: .48, drag: .60, down: 1.2, mu: 1.34, top: 435 },
  alp: { mass: 1480, kw: 480, redline: 9000, curve: NATURAL, drive: 'rear', front: .40, drag: .60, down: 1.0, mu: 1.32, top: 365 },
  ajdar: { mass: 1260, kw: 500, redline: 9200, curve: NATURAL, drive: 'rear', front: .42, drag: .72, down: 2.6, mu: 1.45, top: 350 },
  tofon: { mass: 1390, kw: 530, redline: 8600, curve: NATURAL, drive: 'rear', front: .43, drag: .62, down: .9, mu: 1.32, top: 375 },
};

export function supercar(id, dims = {}) {
  const c = CARS[id], wheel = { radius: .35, mass: 42, ...dims.wheel }, base = {
    mass: c.mass, cgHeight: .44, frontWeight: c.front, wheelbase: 2.68, halfTrack: .83, size: { length: 4.6, width: 2.0, height: 1.2 }, ride: [2.3, 2.5], roll: .035, mu: c.mu, dragArea: c.drag,
    drive: c.drive, driveFront: .38, tc: .85, vector: 1, rearGrip: c.drive === 'rear' ? 1.12 : 1.06, lsd: 4, downforce: c.down, downFront: .42, brakeFront: .72, ...dims, wheel,
  };
  base.brakeTorque = c.mass * 9.81 * 2.1 * wheel.radius; const spin = c.top / 3.6 / wheel.radius * 30 / Math.PI; // wheel rpm at top speed
  if (c.electric) { const finalDrive = 8.2; return vehicle({ ...base, peakTorque: 1350, electric: { power: c.kw * 1000, topRpm: spin * finalDrive * 1.03 }, gears: [1], reverse: 1, finalDrive }); }
  const best = Math.max(...c.curve.map(([r, t]) => r * t)), peakTorque = c.kw * 1000 / (best * c.redline * Math.PI / 30), gears = [3.1, 2.18, 1.64, 1.29, 1.05, .87, .73];
  return vehicle({ ...base, peakTorque, engine: { idle: 900, redline: c.redline, cut: c.redline * 1.03, inertia: .11 * peakTorque / 600 + .03, curve: c.curve.map(([r, t]) => [r * c.redline, t * peakTorque]) }, gears, reverse: 2.9, finalDrive: c.redline * .97 / (spin * gears[6]) });
}
export const SUPERCARS = Object.keys(CARS);
