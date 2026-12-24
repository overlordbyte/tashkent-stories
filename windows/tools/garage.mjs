// Writes assets/garage/*.webp: floor, walls, signs and door of the garage, drawn by the browser game's own code. Run it again when public/city/garage/room.js changes.
import { mkdir, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { ROOT, draw } from './pak.mjs';

const dir = join(ROOT, 'windows/assets/garage');
await mkdir(dir, { recursive: true });
for (const [name, b] of await draw('garage-page.js')) await writeFile(join(dir, name + '.webp'), b);
