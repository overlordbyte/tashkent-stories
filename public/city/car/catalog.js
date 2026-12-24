// Vehicles made for the game: id -> the same shape as a line of CARS in car.js.
import { JAWA } from './bike-physics.js';
export const CATALOG = {
  // step-through scooter with a belt drive, drawn in Blender for the couriers (courier/tools/scooter.py); stepThrough: the leg goes over the floor board
  chumoli: { files: ['chumoli.lod0.glb', 'chumoli.lod1.glb'], bike: true, stepThrough: true, seat: [0, .745, -.30], eye: [0, 1.43, -.26], hood: [0, 1.12, .34], grips: { L: [.302, .999, .320], R: [-.302, .999, .320] }, pegs: { L: [.125, .305, .10], R: [-.125, .305, .10] }, head: [0, .80, .435], lamp: [0, .80, .60],
    pivots: { body: [0, 0, 0], steer: [0, .80, .435], fork: [0, .80, .435], swing: [0, .30, -.20], wheelF: [0, .235, .65], wheelR: [0, .235, -.65] }, exhaust: [[-.145, .29, -.83]], cylinders: 1, voice: { tone: 1.3, rough: 1.1, horn: [520, 520] }, name: 'Chumoli 125', credit: 'Skuter „Chumoli“, oʻzimizniki',
    spec: { ...JAWA, mass: 195, ownMass: 115, cgHeight: .58, frontWeight: .42, wheelbase: 1.30, rake: .364, trail: .085, inertia: [22, 20, 10], size: { length: 1.89, width: .73, height: 1.22 }, wheel: { radius: .235, mass: 9, inertia: .24, stiffness: 120000, damping: 330, crown: .05 }, spring: [8500, 12500], bump: [480, 560], rebound: [780, 920], brakeTorque: 520, handbrakeTorque: 220, maxLean: .42, dragArea: .55, peakTorque: 12, converter: .00006,
      engine: { inertia: .012, idle: 1600, redline: 8500, cut: 9200, curve: [[0, 4], [1600, 7], [3500, 10.5], [6000, 12], [7500, 11.5], [8500, 10], [9200, 6]] }, cvt: [2.6, .82], gears: [2.6], reverse: 2.6, finalDrive: 8.6 } },
};
