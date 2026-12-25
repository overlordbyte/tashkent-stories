// Where bicycles wait, the same in both versions: near the start, in the parks and in a loose net of yards and streets. The games look for a free spot around each.
// node scripts/velo-joylar.mjs -> public/city/car/velo.json, a list of [x, z]; `node scripts/velo-joylar.mjs FILE` writes it for the Windows game
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
const here = (p) => fileURLToPath(new URL(p, import.meta.url)), M = JSON.parse(readFileSync(here('../public/city/meta.json')));
const inside = (f, x, z) => { let r = false; for (let i = 0, j = f.length - 2; i < f.length; j = i, i += 2) if (f[i + 1] > z !== f[j + 1] > z && x < ((f[j] - f[i]) * (z - f[i + 1])) / (f[j + 1] - f[i + 1]) + f[i]) r = !r; return r; };
const area = (p) => { let s = 0; for (let i = 0, n = p.length; i < n; i += 2) s += p[i] * p[(i + 3) % n] - p[(i + 2) % n] * p[i + 1]; return Math.abs(s) / 2; };
let seed = 28; const dice = () => { seed = (seed * 1103515245 + 12345) % 2147483648; return seed / 2147483648; };
const list = [], wet = (x, z) => M.water.some((w) => inside(w, x, z)), add = (x, z, gap) => { if (!wet(x, z) && !list.some((q) => Math.hypot(q[0] - x, q[1] - z) < gap)) list.push([Math.round(x), Math.round(z)]); };
add(30, 150, 0);
for (const p of M.parks.filter((p) => area(p) > 40000).sort((a, b) => area(b) - area(a))) { // two in a big one
  const X = p.filter((_, i) => !(i % 2)), Z = p.filter((_, i) => i % 2), lo = [Math.min(...X), Math.min(...Z)], hi = [Math.max(...X), Math.max(...Z)]; let n = area(p) > 200000 ? 2 : 1;
  for (let i = 0; i < 60 && n; i++) { const x = lo[0] + (hi[0] - lo[0]) * dice(), z = lo[1] + (hi[1] - lo[1]) * dice(), was = list.length; if (Math.hypot(x, z) < 9000 && inside(p, x, z)) { add(x, z, 350); if (list.length > was) n--; } }
}
for (let i = -7; i <= 7; i++) for (let j = -7; j <= 7; j++) { const x = (i + dice() * .7 - .35) * 900, z = (j + dice() * .7 - .35) * 900; if (M.city.some((c) => inside(c, x, z))) add(x, z, 450); }
writeFileSync(process.argv[2] || here('../public/city/car/velo.json'), JSON.stringify(list) + '\n'); console.log(list.length, 'places');
