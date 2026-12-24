// Writes what the big map (M) needs beside the game's own data: ground, water, buildings, streets with names and the known places, as one small file: crates/game/src/atlas/city.bin
// Run it again when the tiles or the names of the browser game change, or when pack.mjs is given more tiles.
// usage: npm install (in the repository), then: node windows/tools/atlas.mjs [tiles from the centre, default 2]
import { readFile, writeFile } from 'node:fs/promises';
import { deflateRawSync } from 'node:zlib';
import { ShapeUtils, Vector2 } from 'three';

const reach = +(process.argv[2] || 2), from = new URL('../../public/city/', import.meta.url), json = async (f) => JSON.parse(await readFile(new URL(f, from), 'utf8'));
const meta = await json('meta.json'), names = await json('names.json'), have = new Set(meta.tiles.map((t) => t.join('_'))), far = reach * meta.ts;

// ---------- shapes, in decimetres from the corner of their tile
const GREEN = { 0: 0, 1: 1, 2: 0 }, PLAIN = 2, WATER = 3, HOUSE = 4, ORDER = [PLAIN, 0, 1, WATER, HOUSE]; // kinds of the ground in the tiles -> colours of the map
const tiles = [], shapes = [], rings = [], points = [], index = [], roads = [], line = [];
for (let i = -reach; i < reach; i++) for (let j = -reach; j < reach; j++) {
  const k = `${i}_${j}`; if (!have.has(k)) continue; const t = await json(`tiles/${k}.json`), list = [];
  for (const [kind, ...r] of t.a) { const c = kind === 6 ? WATER : kind in GREEN ? GREEN[kind] : kind === 4 || kind === 7 ? PLAIN : -1; if (c >= 0) list.push([c, r]); }
  for (const b of t.b) list.push([HOUSE, b.slice(3)]);
  list.sort((a, b) => ORDER.indexOf(a[0]) - ORDER.indexOf(b[0]));
  let n = 0; for (const [c, r] of list) {
    const flat = r.map((f) => { const o = []; for (let q = 0; q < f.length; q += 2) o.push(new Vector2(f[q], f[q + 1])); return o; }), tris = ShapeUtils.triangulateShape(flat[0], flat.slice(1)).flat(); if (!tris.length) continue;
    shapes.push(c, r.length, tris.length); n++; for (const f of flat) { rings.push(f.length); for (const p of f) points.push(p.x, p.y); } index.push(...tris);
  }
  for (const [rank, width, , , , p] of t.r) { roads.push(rank, Math.min(255, Math.round(width / 5)), p.length / 3); for (let q = 0; q < p.length; q += 3) line.push(Math.round(p[q]), Math.round(p[q + 1])); }
  tiles.push([i * meta.ts, j * meta.ts, n, t.r.length]);
}

// ---------- names
const tidy = (s) => s.replace(/[ʻʼ`]/g, '‘').replace(/ \([^)]*\)$/, '').replace(/\p{Lu}{4,}/gu, (w) => w[0] + w.slice(1).toLowerCase()).replace(/ Bogi$/, ' bog‘i').replace(/ bog$/, ' bog‘').replace(/ Masjidi$/, ' masjidi');
const near = (l) => { for (let q = 0; q < l.length; q += 2) if (Math.abs(l[q]) < far && Math.abs(l[q + 1]) < far) return true; return false; };
const streets = names.streets.map(([n, rank, l]) => [tidy(n), rank, l.filter(near).map((p) => p.map(Math.round))]).filter((s) => s[2].length);
// the famous buildings of landmarks.glb, by the names of their models
const FAMOUS = { chorsu: 'Chorsu bozori', hotel: '“O‘zbekiston” mehmonxonasi', museum: 'Temuriylar tarixi muzeyi', temur: 'Amir Temur haykali', chimes: 'Toshkent kurantlari', navoiy: 'Navoiy teatri', ezgulik: 'Ezgulik arkasi', globus: 'Mustaqillik monumenti', hazrati: 'Hazrati Imom majmuasi', kukeldosh: 'Ko‘kaldosh madrasasi', minor: 'Minor masjidi', forum: 'Forumlar saroyi', sirk: 'Toshkent sirki', sivilizatsiya: 'Islom sivilizatsiyasi markazi' };
const glb = await readFile(new URL('landmarks/landmarks.glb', from)), nodes = JSON.parse(glb.subarray(20, 20 + glb.readUInt32LE(12))).nodes;
const inside = ([, , x, z]) => Math.abs(x) < far - 40 && Math.abs(z) < far - 40, SKIP = /Webster|kasallik|psixiatr|tug.uruq|Pushkin maydoni/;
const places = [...nodes.filter((n) => FAMOUS[n.name]).map((n) => [FAMOUS[n.name], 'l', Math.round(n.translation[0]), Math.round(n.translation[2])]),
  ...names.places.filter(([n, k]) => 'rsbjpuk'.includes(k) && !SKIP.test(n)).map(([n, k, x, z]) => [tidy(n), k, Math.round(x), Math.round(z)])].filter(inside);

const arrays = [Uint16Array.from(shapes), Uint16Array.from(rings), Int16Array.from(points), Uint16Array.from(index), Int16Array.from(roads), Int16Array.from(line)];
if (index.some((v) => v > 65535) || points.some((v) => Math.abs(v) > 32767)) throw new Error('a shape is too large');
const head = Buffer.from(JSON.stringify({ tiles, streets, places, arrays: arrays.map((a) => a.length) })), start = Buffer.alloc(4); start.writeUInt32LE(head.length);
const out = deflateRawSync(Buffer.concat([start, head, ...arrays.map((a) => Buffer.from(a.buffer))]), { level: 9 });
await writeFile(new URL('../crates/game/src/atlas/city.bin', import.meta.url), out);
console.log(`${tiles.length} tiles, ${shapes.length / 3} shapes, ${roads.length / 3} streets, ${streets.length} names, ${places.length} places, ${(out.length / 1e6).toFixed(2)} MB`);
