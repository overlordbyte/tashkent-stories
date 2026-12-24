// Turns the city of the browser game into one file for the Windows game: windows/assets/city.pak
// The browser game's own code (game/tiles.js, look.js, trees.js) draws it in a headless Chrome, so both games show the same city.
// usage: npm install (in the repository), then: node windows/tools/pack.mjs [tiles from the centre, default 2]
import { createServer } from 'node:http';
import { readFile, writeFile } from 'node:fs/promises';
import { execSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { promisify } from 'node:util';
import { deflateRaw } from 'node:zlib';
import { extname, join, normalize } from 'node:path';

const ROOT = join(import.meta.dirname, '../..'), OUT = join(ROOT, 'windows/assets/city.pak'), REACH = +(process.argv[2] || 2);
const need = createRequire(join(ROOT, 'package.json')), { chromium } = (() => { try { return need('playwright'); } catch { return createRequire(join(execSync('npm root -g').toString().trim(), 'x.js'))('playwright'); } })();
const TYPES = { '.js': 'text/javascript', '.mjs': 'text/javascript', '.json': 'application/json', '.jpg': 'image/jpeg', '.html': 'text/html' };

const blobs = new Map(); // name -> bytes
const PAGE = `<!DOCTYPE html><script type="importmap">{"imports":{"three":"/node_modules/three/build/three.module.js"}}</script><script type="module" src="/windows/tools/pack-page.js"></script>`;
const server = createServer(async (q, s) => {
  const u = new URL(q.url, 'http://x');
  if (q.method === 'POST') { const parts = []; for await (const c of q) parts.push(c); blobs.set(u.searchParams.get('name'), Buffer.concat(parts)); return s.end('ok'); }
  if (u.pathname === '/') { s.setHeader('content-type', 'text/html'); return s.end(PAGE); }
  try { const f = join(ROOT, normalize(u.pathname)); const b = await readFile(f); s.setHeader('content-type', TYPES[extname(f)] || 'application/octet-stream'); s.end(b); } catch { s.statusCode = 404; s.end(); }
});
await new Promise((ok) => server.listen(0, '127.0.0.1', ok));

const browser = await chromium.launch({ args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
const page = await browser.newPage();
page.on('console', (m) => console.log('[page]', m.text()));
await page.goto(`http://127.0.0.1:${server.address().port}/`);
await page.waitForFunction('window.pack');
await page.evaluate((r) => window.pack(r), REACH);
await browser.close(); server.close();

for (const n of ['asphalt', 'paving', 'grass', 'soil', 'concrete', 'plaster', 'roof', 'bitumen']) for (const k of ['c', 'n']) blobs.set(`tex/${n}_${k}.jpg`, await readFile(join(ROOT, `public/city/tex/${n}_${k}.jpg`)));
blobs.set('tex/noise.jpg', await readFile(join(ROOT, 'public/city/tex/noise.jpg')));
for (const f of ['cobalt.lod0.glb', 'cobalt.lod1.glb', 'cobalt.lod2.glb']) blobs.set(`car/${f}`, await readFile(join(ROOT, 'public/city/car', f)));

const index = {}, data = [], small = promisify(deflateRaw); let at = 0, raw = 0;
const sorted = [...blobs].sort((a, b) => (a[0] < b[0] ? -1 : 1)), done = await Promise.all(sorted.map(([name, b]) => (name.endsWith('.jpg') ? b : small(b, { level: 6 }))));
for (const [i, [name, b]] of sorted.entries()) { const z = done[i]; index[name] = [at, z.length, b.length]; data.push(z); at += z.length; raw += b.length; }
const head = Buffer.from(JSON.stringify(index)), start = Buffer.alloc(8); start.write('TSH1', 0, 'latin1'); start.writeUInt32LE(head.length, 4);
await writeFile(OUT, Buffer.concat([start, head, ...data]));
console.log(`${OUT}: ${blobs.size} parts, ${(at / 1e6).toFixed(1)} MB (${(raw / 1e6).toFixed(1)} MB unpacked)`);
