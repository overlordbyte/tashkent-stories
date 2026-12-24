// What tuning does to the way a car drives: a changed copy of the numbers in car/physics.js.
import { DROP } from './look.js';
export const ENGINE = [1, 1.12, 1.25, 1.4, 1.6], GRIP = [1, 1.05, 1.11, 1.18], BRAKE = [1, 1.08, 1.18, 1.3], ARMOR = [0, 0.15, 0.3, 0.45];

export function tuned(spec, { engine = 0, tyres = 0 }) {
  const k = ENGINE[engine], s = { ...spec, peakTorque: spec.peakTorque * k, tyre: { ...spec.tyre, mu: spec.tyre.mu * GRIP[tyres] }, brakeTorque: spec.brakeTorque * BRAKE[tyres], handbrakeTorque: spec.handbrakeTorque * BRAKE[tyres] };
  if (spec.converter) s.converter = spec.converter * k; if (spec.electric) s.electric = { ...spec.electric, power: spec.electric.power * k };
  if (spec.engine) s.engine = { ...spec.engine, curve: spec.engine.curve.map(([r, t]) => [r, t * k]) }; return s;
}
/** Gives a car from createCar() the levels of its owner. Safe to call again with other levels. */
export function fit(car, rec, ride = 0) {
  const p = car.physics; if (!p?.spec) return; const spec = (p.stock ??= p.spec); p.spec = tuned(spec, rec); car.armor = ARMOR[rec.armor || 0];
  if (!car.bike && p.wheels?.length === 4) for (const w of p.wheels) { w.stockRest ??= w.rest; w.rest = w.stockRest + DROP[ride]; } // the wheels move up into the body, so the body comes down
}
/** Numbers for the screen. */
export function figures(spec, rec) {
  const s = tuned(spec, rec), rho = 1.2, watt = s.electric ? s.electric.power : Math.max(...s.engine.curve.map(([r, t]) => (r * Math.PI / 30) * t)); let v = 80;
  for (let i = 0; i < 40; i++) v = Math.min(140, (watt * (s.efficiency || 0.95) * 0.9) / (0.5 * rho * (s.dragArea || 0.7) * v * v + (s.rolling || 0.012) * s.mass * 9.81)) * 0.5 + v * 0.5;
  const wheel = s.wheel?.radius || 0.3, top = s.electric ? s.electric.topRpm : s.engine.cut, gear = Math.min(...s.gears) * s.finalDrive, limit = (top * Math.PI / 30 / gear) * wheel;
  return { hp: Math.round(watt / 735.5), kmh: Math.round(Math.min(v, limit) * 3.6), grip: s.tyre?.mu || 0.9, armor: ARMOR[rec.armor || 0], perTon: watt / 735.5 / (s.mass / 1000) };
}
