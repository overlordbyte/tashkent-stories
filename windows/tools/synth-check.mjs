// Plays the same drives with the browser's engine-worklet.js and with crates/game/src/synth.rs and compares them sample by sample.
// usage: node windows/tools/synth-check.mjs   (all voices of catalog.js; needs cargo)
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { ROOT } from './pak.mjs';

const { CarSynth, PARAMS } = await import(join(ROOT, 'public/city/car/engine-worklet.js'));

const { CATALOG } = await import(join(ROOT, 'public/city/car/catalog.js'));
const voices = new Map([['cobalt', { cylinders: 4 }], ['tico', { cylinders: 3, tone: 1.28, rough: 1.25, horn: [455, 455] }], ['jawa', { cylinders: 2, stroke: 2, tone: 1.35, rough: 1.7, horn: [440, 440] }]]);
for (const [k, c] of Object.entries(CATALOG)) if (c.cylinders !== undefined) voices.set(k, { cylinders: c.cylinders, top: c.spec?.engine?.redline, ...c.voice });
const same = new Map(); for (const [k, v] of voices) { const j = JSON.stringify(v); same.set(j, [...(same.get(j) || []), k]); }

const dir = mkdtempSync(join(tmpdir(), 'synth')), snake = (k) => k.replace(/[A-Z]/g, (c) => '_' + c.toLowerCase());
const list = [...same].map(([j, names]) => { const v = JSON.parse(j), top = v.top || 6000; return { names, v, top, drive: [ // start, idle, pull away, full power, lift off, skid, gravel, crash damage, seen from the seat
  [120, { ...PARAMS, on: 0, crank: 1, rpm: 220 }], [250, { crank: 0, on: 1, rpm: 820, load: .12 }], [250, { rpm: top * .6, load: .9, throttle: .8, speed: 9, gearHz: 216 }], [400, { rpm: top * .97, load: 1, throttle: 1, speed: 30, gearHz: 720 }],
  [250, { rpm: top * .7, load: 0, throttle: 0, speed: 26, gearHz: 620 }], [200, { skidF: .9, skidR: .6, slideF: 6, slideR: 3, horn: 1 }], [200, { skidF: 0, skidR: 0, loose: .8, horn: 0 }], [200, { loose: 0, flat: .6, wheelHz: 11, rim: .5, scrape: .6, misfire: .3, fire: .5, steam: .5, hissAir: .3 }], [200, { flat: 0, rim: 0, scrape: 0, fire: 0, steam: 0, hissAir: 0, misfire: 0, inside: 1, rpm: top * .5, load: .5, throttle: .5 }]] }; });
writeFileSync(join(dir, 'script.txt'), list.map(({ v, top, drive }) => [[v.cylinders, v.stroke || 4, v.tone || 1, v.rough || 1, ...(v.horn || [418, 522]), v.whine || 1, v.diesel || 0, v.turbo || 0, v.burble || 0, top].join(), ...drive.map(([n, o]) => n + ':' + Object.entries(o).map(([k, x]) => `${snake(k)}=${x}`).join(';'))].join(' ')).join('\n'));
execFileSync('cargo', ['test', '-p', 'toshkent', '--', '--ignored', 'play_the_script'], { cwd: join(ROOT, 'windows'), env: { ...process.env, SYNTH: dir }, stdio: ['ignore', 'ignore', 'inherit'] });

let bad = 0;
for (const [i, { names, v, top, drive }] of list.entries()) {
  const { cylinders, ...voice } = v, s = new CarSynth(48000, cylinders, { ...voice, top }), b = readFileSync(join(dir, i + '.f32')), rust = new Float32Array(b.buffer.slice(b.byteOffset, b.byteOffset + b.length)); let at = 0, sum = 0, off = 0;
  for (const [n, o] of drive) { s.set(o); for (let k = 0; k < n; k++) { const L = new Float32Array(128), R = new Float32Array(128); s.render(L, R); for (let m = 0; m < 128; m++) { sum += L[m] ** 2 + R[m] ** 2; off += (L[m] - rust[at++]) ** 2 + (R[m] - rust[at++]) ** 2; } } }
  const db = 10 * Math.log10(off / sum + 1e-30); if (!(db < -60) || at !== rust.length) bad++; // difference against the sound itself
  console.log(`${names.join(', ')}: ${cylinders} cyl ${JSON.stringify(voice)}  loudness ${Math.sqrt(sum / at).toFixed(3)}, difference ${db.toFixed(0)} dB`);
}
console.log(bad ? `${bad} voices differ` : `${list.length} voices are the same as in the browser`); process.exit(bad ? 1 : 0);
