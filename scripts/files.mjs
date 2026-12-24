// Writes public/city/files.json: every file of the game with its size and a short fingerprint.
// The page shows real progress with it, and public/sw.js keeps files on the player's disk until their fingerprint changes.
// next.config.mjs runs this at every build, so nobody has to remember it.
import { createHash } from 'node:crypto';
import { readdir, readFile, writeFile } from 'node:fs/promises';
import { join, relative } from 'node:path';

export async function listFiles() {
  const ROOT = join(process.cwd(), 'public/city');
  const names = (await readdir(ROOT, { recursive: true, withFileTypes: true })).filter((e) => e.isFile()).map((e) => relative(ROOT, join(e.parentPath, e.name)).replaceAll('\\', '/')).filter((n) => n !== 'files.json' && !/\.(md|txt)$/.test(n)).sort();
  const files = {};
  for (const n of names) { const b = await readFile(join(ROOT, n)); files[n] = [createHash('sha256').update(b).digest('base64url').slice(0, 10), b.length]; }
  const text = JSON.stringify({ files }), at = join(ROOT, 'files.json');
  if ((await readFile(at, 'utf8').catch(() => '')) !== text) await writeFile(at, text);
  return names.length;
}
