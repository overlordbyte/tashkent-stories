// Shared by pack.mjs and pack-people.mjs: runs the browser game's own code in a headless Chrome and writes what it sends back into one file.
import { createServer } from 'node:http';
import { readFile, writeFile } from 'node:fs/promises';
import { execSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { promisify } from 'node:util';
import { deflateRaw } from 'node:zlib';
import { extname, join, normalize } from 'node:path';

export const ROOT = join(import.meta.dirname, '../..');
const need = createRequire(join(ROOT, 'package.json')), { chromium } = (() => { try { return need('playwright'); } catch { return createRequire(join(execSync('npm root -g').toString().trim(), 'x.js'))('playwright'); } })();
const TYPES = { '.js': 'text/javascript', '.mjs': 'text/javascript', '.json': 'application/json', '.jpg': 'image/jpeg', '.html': 'text/html' };

/** Opens a page with the script `file` of this folder, calls its window.pack(argument) and collects what it posts to /?name=... : name -> bytes */
export async function draw(file, argument) {
  const blobs = new Map(), PAGE = `<!DOCTYPE html><script type="importmap">{"imports":{"three":"/node_modules/three/build/three.module.js","three/addons/":"/node_modules/three/examples/jsm/"}}</script><script type="module" src="/windows/tools/${file}"></script>`;
  const server = createServer(async (q, s) => {
    const u = new URL(q.url, 'http://x');
    if (q.method === 'POST') { const parts = []; for await (const c of q) parts.push(c); blobs.set(u.searchParams.get('name'), Buffer.concat(parts)); return s.end('ok'); }
    if (u.pathname === '/') { s.setHeader('content-type', 'text/html'); return s.end(PAGE); }
    try { const f = join(ROOT, normalize(u.pathname)); const b = await readFile(f); s.setHeader('content-type', TYPES[extname(f)] || 'application/octet-stream'); s.end(b); } catch { s.statusCode = 404; s.end(); }
  });
  await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
  const browser = await chromium.launch({ args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
  const page = await browser.newPage();
  page.on('console', (m) => console.log('[page]', m.text())); page.on('pageerror', (e) => console.log('[page]', e.message));
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await page.waitForFunction('window.pack');
  await page.evaluate((a) => window.pack(a), argument);
  await browser.close(); server.close();
  return blobs;
}

/** Writes the blobs behind an index into one file; pictures stay as they are, the rest is made smaller */
export async function save(out, blobs) {
  const index = {}, data = [], small = promisify(deflateRaw); let at = 0, raw = 0;
  const sorted = [...blobs].sort((a, b) => (a[0] < b[0] ? -1 : 1)), done = await Promise.all(sorted.map(([name, b]) => (/\.(jpg|webp)$/.test(name) ? b : small(b, { level: 6 }))));
  for (const [i, [name, b]] of sorted.entries()) { const z = done[i]; index[name] = [at, z.length, b.length]; data.push(z); at += z.length; raw += b.length; }
  const head = Buffer.from(JSON.stringify(index)), start = Buffer.alloc(8); start.write('TSH1', 0, 'latin1'); start.writeUInt32LE(head.length, 4);
  await writeFile(out, Buffer.concat([start, head, ...data]));
  console.log(`${out}: ${blobs.size} parts, ${(at / 1e6).toFixed(1)} MB (${(raw / 1e6).toFixed(1)} MB unpacked)`);
}
