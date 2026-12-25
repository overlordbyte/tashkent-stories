// Drives every vehicle of cars.json in the browser game's own physics.js and in the Windows game's, with the same keys, and compares where they are.
// usage: node windows/tools/drive-check.mjs   (runs cargo by itself)
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const here = (p) => fileURLToPath(new URL(p, import.meta.url));
const text = (s) => 'data:text/javascript;base64,' + Buffer.from(s).toString('base64'), first = text(readFileSync(process.env.PHYSICS || here('../../public/city/car/physics.js')));
const P = await import(first), B = await import(text(readFileSync(here('../../public/city/car/bike-physics.js'), 'utf8').replace("'./physics.js'", `'${first}'`)));
const list = JSON.parse(readFileSync(here('../crates/shared/src/cars.json')));
// Uneven ground with grass on one side. --rough adds a kerb and a wall: every knock there multiplies the last digits, in which two
// languages' sines always differ, so after some seconds the ways part although the rules are the same; that run is only to be looked at.
const rough = process.argv.includes('--rough');
const world = {
  heightAt: (x, z) => .4 * Math.sin(z / 37) * Math.cos(x / 29) + (rough && x > 14 ? .14 : 0),
  surfaceAt: (x) => (x > 14 ? 'grass' : 'asphalt'),
  collide: (x, z, r) => (rough && z + r > 900 ? { x, z: 900 - r, nx: 0, nz: -1 } : null),
};
// from second: throttle, brake, steer, handbrake
const PLAN = [[0, 1, 0, 0, 0], [12, 1, 0, .5, 0], [13, 1, 0, -.5, 0], [14, 0, 1, 0, 0], [19, 1, 0, 1, 0], [23, 1, 0, 1, 1], [23.5, 1, 0, 1, 0], [25, 1, 0, -1, 0], [26, .6, 0, 0, 0], [27, 0, 1, 0, 0], [32, 0, 1, .4, 0], [36, 1, 0, 0, 0], [58, 0, 0, 0, 0]];
const SECONDS = 60, back = (s) => { // cars.json as physics.js wants it
  const e = s.electric;
  return { ...s, size: { length: s.length, width: s.width, height: s.height }, wheel: { radius: s.wheelRadius, mass: s.wheelMass, inertia: s.wheelInertia, stiffness: s.tyreStiffness, damping: s.tyreDamping }, tyre: s, tyreDrop: 0, burstLoad: 1e12,
    drive: s.front === 1 ? 'front' : s.front === 0 ? 'rear' : 'all', driveFront: s.front, electric: e && { power: e[0], topRpm: e[1] }, engine: e ? undefined : { inertia: s.engineInertia, idle: s.idle, redline: s.redline, cut: s.cut, curve: s.curve } };
};
const js = list.map((c) => {
  const car = c.spec.bike ? new B.BikePhysics(world, c.spec.bike.legs ? B.CHIGIRTKA : B.JAWA) : new P.CarPhysics(world, back(c.spec)), out = []; car.reset(0, 0, .02);
  for (let i = 0; i < SECONDS * 60; i++) { const [, throttle, brake, steer, handbrake] = PLAN.findLast(([t]) => i / 60 >= t); car.step(1 / 60, { throttle, brake, steer, handbrake }); if (i % 30 === 29) out.push([...car.origin(), car.speed, car.heading, car.rpm]); }
  return out;
});
writeFileSync('/tmp/drive-plan.json', JSON.stringify({ plan: PLAN, seconds: SECONDS, rough }));
execFileSync('cargo', ['test', '-q', '-p', 'shared', 'drive_trace', '--', '--ignored'], { cwd: here('..'), stdio: 'inherit' });
const rust = JSON.parse(readFileSync('/tmp/drive-trace.json'));
let bad = 0;
list.forEach((c, k) => {
  if (process.argv.includes(c.id)) js[k].forEach((a, i) => console.log((i + 1) / 2, a.map((v) => v.toFixed(3)).join(' '), '|', rust[k][i].map((v) => v?.toFixed(3)).join(' ')));
  let far = 0, when = 0, top = 0, part = 0; js[k].forEach((a, i) => { const b = rust[k][i], d = Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]); if (d > .001 && !part) part = (i + 1) / 2; if (d > far) { far = d; when = (i + 1) / 2; } top = Math.max(top, a[3]); });
  if ((part && part < 15) || !(far < 40) || !Number.isFinite(top)) bad++; console.log(c.id.padEnd(12), `apart ${far.toExponential(1)} m at ${when} s${part ? `, over 1 mm from ${part} s` : ''}, fastest ${(top * 3.6).toFixed(0)} km/h`);
});
console.log(bad ? `${bad} differ` : 'all the same'); process.exitCode = bad ? 1 : 0;
