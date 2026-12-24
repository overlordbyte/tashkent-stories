// Pictures of single named buildings, to compare them with photographs. usage: node windows/tools/famous-view.mjs <buildings.json> <out folder> [name ...]
// buildings.json: { name: building as in the tiles }
import { createServer } from 'node:http';
import { readFile, writeFile, mkdir } from 'node:fs/promises';
import { execSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { extname, join, normalize } from 'node:path';
const ROOT = join(import.meta.dirname, '../..'), { chromium } = createRequire(join(execSync('npm root -g').toString().trim(), 'x.js'))('playwright'), TYPES = { '.js': 'text/javascript', '.json': 'application/json', '.jpg': 'image/jpeg' };
const [file, out, ...names] = process.argv.slice(2), all = JSON.parse(await readFile(file, 'utf8'));
const PAGE = '<!DOCTYPE html><body style="margin:0"><script type="importmap">{"imports":{"three":"/node_modules/three/build/three.module.js","three/addons/":"/node_modules/three/examples/jsm/"}}</script><script type="module" src="/windows/tools/famous-view.js"></script>';
const server = createServer(async (q, s) => { const u = new URL(q.url, 'http://x'); if (u.pathname === '/') { s.setHeader('content-type', 'text/html'); return s.end(PAGE); } try { const b = await readFile(join(ROOT, normalize(u.pathname))); s.setHeader('content-type', TYPES[extname(u.pathname)] || 'application/octet-stream'); s.end(b); } catch { s.statusCode = 404; s.end(); } });
await new Promise((ok) => server.listen(0, '127.0.0.1', ok)); await mkdir(out, { recursive: true });
const b = await chromium.launch({ args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] }), p = await b.newPage(); p.on('pageerror', (e) => console.log(e.message)); p.on('console', (m) => ['error'].includes(m.type()) && console.log(m.text().slice(0, 400)));
await p.goto(`http://127.0.0.1:${server.address().port}/`); await p.waitForFunction('window.show');
for (const n of names.length ? names : Object.keys(all)) { if (!all[n]) { console.log(n, 'not in the file'); continue; } const r = await p.evaluate((d) => window.show(d), all[n]); await writeFile(join(out, `${n}.jpg`), Buffer.from(r.jpg.split(',')[1], 'base64')); console.log(n, r.tris, 'triangles'); }
await b.close(); server.close();
