// Writes crates/shared/src/cars.json: how every vehicle of the browser game drives, sounds and seats people, taken from the
// browser game's own files. The order is what computers on the network call the vehicles by, so new ones only ever go to the end.
import { writeFileSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const here = (p) => fileURLToPath(new URL(p, import.meta.url)), CITY = '../../public/city/';
const urls = {};
for (const f of ['physics', 'bike-physics', 'kinds', 'supercars', 'catalog']) { // each may need those before it
  const s = readFileSync(here(CITY + `car/${f}.js`), 'utf8').replace(/from '\.\/([\w-]+)\.js'/g, (_, n) => { if (!urls[n]) throw new Error(`${f}.js needs ${n}.js`); return `from '${urls[n]}'`; });
  urls[f] = 'data:text/javascript;base64,' + Buffer.from(s).toString('base64');
}
const P = await import(urls.physics), { JAWA, CHIGIRTKA } = await import(urls['bike-physics']), { CATALOG } = await import(urls.catalog);
// car.js holds the cars that came first; it needs a browser, so its table is read on its own
const src = readFileSync(here(CITY + 'car/car.js'), 'utf8'), table = src.slice(src.indexOf('export const CARS = {') + 20, src.indexOf('...BIKES')) + '}';
const FIRST = new Function('COBALT', 'TICO', 'NEXIA', 'CHAZOR', 'BUS', 'return ' + table)(P.COBALT, P.TICO, P.NEXIA, P.CHAZOR, P.BUS);
// the Chazor's licence forbids earning money with it, so it stays out here
const LEFT_OUT = ['chazor', 'matiz'];

// how common each one is in the street, its colours there and, for those without them in catalog.js, the places of the plates
const fleet = readFileSync(here(CITY + 'traffic/fleet.js'), 'utf8'), from = fleet.indexOf('export const TYPES = {') + 21;
const TYPES = new Function('SCOOTER', 'SCOOTER_PLATE', 'return ' + fleet.slice(from, fleet.indexOf('\n};', from) + 2))({}, {});

// where a spoiler stands: the first cars have theirs in the garage, the others in catalog.js
const look = readFileSync(here(CITY + 'garage/look.js'), 'utf8'), begin = look.indexOf('const PLACES = {') + 15, PLACES = new Function('return ' + look.slice(begin, look.indexOf('\n};', begin) + 2))();

const street = (t) => t && { share: t.share, core: !!t.core, group: t.group || 'car', most: t.most || 99, bus: !!t.bus, big: !!t.big, company: !!t.company, own: !!(t.bus || t.big || t.fixed || t.group === 'super'), paints: t.paints };

const list = Object.entries({ ...FIRST, ...CATALOG }).filter(([k, c]) => !LEFT_OUT.includes(k) && !c.bike && c.spec).map(([id, c]) => {
  const s = c.spec, z = s.size, w = s.wheel, t = s.tyre, e = s.engine, heavy = s.mass > 5000;
  const [x, y, d] = c.seat, seats = c.seats || (z.length < 6 ? [[-Math.abs(x), y, d], [Math.abs(x) * .95, y + .02, d - .8], [-Math.abs(x) * .95, y + .02, d - .8]] : []);
  return {
    id, name: c.name, type: c.type || (id === 'bus' ? 'avtobus' : 'sedan'), top: c.top || 0, price: c.price || 0, tough: c.tough || 1, paint: c.paint || null,
    seats: [c.seat, ...seats].slice(0, 4), eye: c.eye, wheel: c.wheel, steerTilt: c.steerTilt ?? .42, hood: c.hood, roof: c.type !== 'kabriolet' && id !== 'tofon' && id !== 'boron',
    plates: c.plates || TYPES[id]?.plates || null, spoiler: c.spoiler || PLACES[id]?.spoiler || null, street: street(TYPES[id]), fit: c.fit || null, axles: c.axles || [], lampY: c.lampY || .72, fire: c.fire || null, air: !!c.voice?.air,
    voice: { cylinders: c.cylinders, top: e?.redline ?? null, ...c.voice, air: undefined },
    spec: {
      mass: s.mass, cgHeight: s.cgHeight, frontWeight: s.frontWeight, peakTorque: s.peakTorque, converter: s.converter ?? 0, inertia: s.inertia, wheelbase: s.wheelbase,
      halfTrack: s.halfTrack, halfTrackRear: s.halfTrackRear || s.halfTrack, bodyCentre: s.bodyCentre || 0, length: z.length, width: z.width, height: z.height,
      wheelRadius: w.radius, wheelMass: w.mass, wheelInertia: w.inertia, tyreStiffness: w.stiffness, tyreDamping: w.damping,
      spring: s.spring, bump: s.bump, rebound: s.rebound, antiRoll: s.antiRoll, travel: s.travel,
      mu: t.mu, loadSens: t.loadSens, peakSlip: t.peakSlip, peakAngle: t.peakAngle, relaxX: t.relaxX, relaxY: t.relaxY, steerLock: s.steerLock, tyreDrop: s.tyreDrop, burstLoad: s.burstLoad,
      brakeTorque: s.brakeTorque, brakeFront: s.brakeFront, handbrakeTorque: s.handbrakeTorque, dragArea: s.dragArea, rolling: s.rolling,
      engineInertia: e?.inertia ?? 0, idle: e?.idle ?? 0, redline: e?.redline ?? 0, cut: e?.cut ?? 0, curve: e?.curve ?? [], electric: s.electric ? [s.electric.power, s.electric.topRpm] : null, cvt: s.cvt ?? null,
      gears: s.gears, reverse: s.reverse, finalDrive: s.finalDrive, efficiency: s.efficiency,
      front: s.drive === 'all' ? s.driveFront ?? .5 : s.drive === 'rear' ? 0 : 1, lsd: s.lsd || 2.2, tc: s.tc || 0, vector: s.vector ?? .3, calm: s.calm || 1, rearGrip: s.rearGrip || 1,
      downforce: s.downforce || 0, downFront: s.downFront ?? .45, sideGrip: s.sideGrip ?? (heavy ? 1.05 : 1.45), brakeGrip: s.brakeGrip ?? (heavy ? .9 : 1.45), implicit: !!s.implicit,
    },
  };
});
// the police drive a Cobalt of their own livery, with lights on its roof (garage.rs dresses it) and a stronger engine
const cobalt = list.find((c) => c.id === 'cobalt');
list.push({ ...cobalt, spec: { ...cobalt.spec, peakTorque: cobalt.spec.peakTorque * 1.3 }, id: 'ppx', name: 'PPX Cobalt', type: 'politsiya', price: 0, paint: '#ffffff', street: null });
// the motorcycle and the bicycle: bike.js needs a browser too. They keep their places after the cars; their rules are in physics/bike.rs
const bikes = readFileSync(here(CITY + 'car/bike.js'), 'utf8'), first = bikes.indexOf('export const BIKES = {') + 21, ALL = new Function('JAWA', 'CHIGIRTKA', 'return ' + bikes.slice(first, bikes.indexOf('\n};', first) + 2))(JAWA, CHIGIRTKA);
for (const id of ['jawa', 'chigirtka']) {
  const B = ALL[id], s = B.spec, z = s.size, w = s.wheel, t = s.tyre, e = s.engine;
  list.push({
    id, name: B.name, type: B.type || 'mototsikl', top: 0, price: B.pedal ? 0 : 1200000, tough: 1, paint: B.pedal ? null : '#e76930', seats: [B.seat], eye: B.eye, wheel: { x: 0, y: B.head[1], z: B.head[2], r: B.grips.L[0] }, steerTilt: s.rake, hood: B.hood, roof: false,
    plates: B.pedal ? null : { front: null, rear: [0, .7, -.8, .35] }, spoiler: null, street: null, fit: null, axles: [], lampY: B.head[1], fire: [0, .5, .05], air: false,
    voice: { cylinders: B.cylinders, twoStroke: B.voice.stroke === 2, top: e.redline, tone: B.voice.tone, rough: B.voice.rough, horn: B.voice.horn },
    spec: {
      mass: s.mass, cgHeight: s.cgHeight, frontWeight: s.frontWeight, peakTorque: s.peakTorque, converter: s.converter, inertia: s.inertia, wheelbase: s.wheelbase, halfTrack: 0, halfTrackRear: 0, bodyCentre: 0,
      length: z.length, width: z.width, height: z.height, wheelRadius: w.radius, wheelMass: w.mass, wheelInertia: w.inertia, tyreStiffness: w.stiffness, tyreDamping: w.damping,
      spring: s.spring, bump: s.bump, rebound: s.rebound, antiRoll: s.antiRoll, travel: s.travel, mu: t.mu, loadSens: t.loadSens, peakSlip: t.peakSlip, peakAngle: t.peakAngle, relaxX: t.relaxX, relaxY: t.relaxY,
      steerLock: s.steerLock, tyreDrop: s.tyreDrop, burstLoad: s.burstLoad, brakeTorque: s.brakeTorque, brakeFront: s.brakeFront, handbrakeTorque: s.handbrakeTorque, dragArea: s.dragArea, rolling: s.rolling,
      engineInertia: e.inertia, idle: e.idle, redline: e.redline, cut: e.cut, curve: e.curve, electric: null, cvt: null, gears: s.gears, reverse: s.reverse, finalDrive: s.finalDrive, efficiency: s.efficiency,
      front: 0, lsd: 1, tc: 0, vector: 0, calm: 1, rearGrip: 1, downforce: 0, downFront: .5, sideGrip: 1, brakeGrip: 1, implicit: false,
      bike: { rake: s.rake, maxLean: s.maxLean, crown: w.crown, ownMass: s.ownMass, grip: B.grips.L, peg: B.pegs.L, head: B.head, ...(s.legs && { legs: { ...s.legs, ...B.crank } }) },
    },
  });
}
writeFileSync(here('../crates/shared/src/cars.json'), '[\n' + list.map((c) => JSON.stringify(c, (_, v) => (typeof v === 'number' ? +v.toPrecision(15) : v))).join(',\n') + '\n]\n');
console.log(`${list.length} vehicles`);
