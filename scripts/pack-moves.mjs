// Makes the light files of recorded movement that the browser loads: public/city/character/moves.pack (walking, running, jumping, getting up)
// and acts.pack (gestures). The raw recordings are written by windows/tools/moves.mjs and acts.mjs.
//   node scripts/pack-moves.mjs [folder of moves.json/.bin, jumps.json/.bin, acts.json/.bin]
// Inside, gzipped: length of the list, the list (JSON), then for every recording its joints. A joint that hardly moves is stored once; of the others
// the three smaller numbers of the quaternion are kept in steps of 1/8192, as second differences, all low bytes first. unpack() in matching.js reads it.
import fs from 'fs'; import path from 'path'; import zlib from 'zlib'; import { fileURLToPath } from 'url'; import { unpack } from '../public/city/character/matching.js';
const here = path.dirname(fileURLToPath(import.meta.url)), out = path.join(here, '../public/city/character'), from = process.argv[2] || out;
const { names } = JSON.parse(fs.readFileSync(path.join(out, 'motion.json'))), N = names.length;
const UNUSED = /^(roll|stairs|climb|over|getup|stumble)$/, UPS = ['upBack2', 'upSide2', 'upProne3'];
const crowd = fs.readFileSync(path.join(out, 'crowd.js'), 'utf8'), hero = fs.readFileSync(path.join(out, 'character.js'), 'utf8');
const used = { moves: (k, c) => UPS.includes(k) || (!c.cyclic && c.contacts && !c.tags.some((t) => UNUSED.test(t))), jumps: (k, c) => UPS.includes(k) || (c.takeoff !== undefined && !(c.first === 'both' && c.tags.includes('run')) && !c.tags.includes('small') && !(c.tags.includes('stop') && !c.tags.includes('drop'))), acts: (k) => crowd.includes(`'${k}'`) || hero.includes(`'${k}'`) };

function pack(sets, file) {
  const list = [], parts = [], check = [];
  for (const [set, wants] of sets) {
    const json = JSON.parse(fs.readFileSync(path.join(from, set + '.json'))), bin = fs.readFileSync(path.join(from, set + '.bin')), raw = bin.buffer.slice(bin.byteOffset, bin.byteOffset + bin.length);
    for (const [name, c] of Object.entries(json.clips)) {
      if (!wants(name, c)) continue; const { n } = c, h = new Float32Array(raw, c.o, n * 3), q = new Int16Array(raw, c.o + n * 12, n * N * 4), streams = []; let kinds = '';
      for (let k = 0; k < N; k++) {
        const at = (i) => q.subarray((i * N + k) * 4, (i * N + k) * 4 + 4); const v = []; let last = null;
        for (let i = 0; i < n; i++) { let a = [...at(i)].map((x) => x / 32767); const l = Math.hypot(...a); a = a.map((x) => x / l); if (last && a[0] * last[0] + a[1] * last[1] + a[2] * last[2] + a[3] * last[3] < 0) a = a.map((x) => -x); v.push(last = a); }
        const wide = Math.max(...[0, 1, 2, 3].map((e) => { let lo = 9, hi = -9; for (const a of v) { lo = Math.min(lo, a[e]); hi = Math.max(hi, a[e]); } return hi - lo; }));
        if (wide < 0.003) { kinds += 'c'; streams.push({ still: v[n >> 1].map((x) => Math.round(x * 32767)) }); continue; }
        const least = [0, 1, 2, 3].map((e) => { let m = 9; for (const a of v) m = Math.min(m, Math.sign(a[e]) === Math.sign(v[0][e]) ? Math.abs(a[e]) : 0); return m; }), big = Math.max(...least), d = big > 0.3 ? least.indexOf(big) : 4; kinds += d;
        for (let e = 0; e < 4; e++) if (e !== d) streams.push({ line: v.map((a) => Math.round(a[e] * (d < 4 ? Math.sign(v[0][d]) : 1) * 8192)) });
      }
      for (let e = 0; e < 3; e++) streams.push({ line: Array.from({ length: n }, (_, i) => Math.round(h[i * 3 + e] * 4096)) });
      const still = streams.flatMap((s) => s.still || []), lines = streams.filter((s) => s.line).map((s) => s.line.map((x, i, a) => { const d = x - 2 * (a[i - 1] || 0) + (a[i - 2] || 0), z = d < 0 ? -2 * d - 1 : 2 * d; if (z > 65535) throw new Error(name + ': too far apart'); return z; }));
      const { o, src, dist, rise, top, apex, dur, ...rest } = c; list.push({ name, set, ...rest, dur: (n - 1) / json.fps, kinds }); parts.push([still, lines]); check.push([name, h, q, n]);
    }
  }
  const all = parts.flatMap((p) => p[1]), size = all.reduce((s, l) => s + l.length, 0), still = parts.flatMap((p) => p[0]), body = Buffer.alloc(still.length * 2 + size * 2); let at = 0;
  for (const x of still) at = body.writeInt16LE(x, at); for (const s of [0, 8]) for (const l of all) for (const x of l) body[at++] = (x >> s) & 255;
  const head = Buffer.from(JSON.stringify({ fps: 30, joints: N, still: still.length, list })), n = Buffer.alloc(4); n.writeUInt32LE(head.length); const whole = Buffer.concat([n, head, body]), z = zlib.gzipSync(whole, { level: 9 });
  fs.writeFileSync(path.join(out, file), z);
  const { clips } = unpack(whole.buffer.slice(whole.byteOffset, whole.byteOffset + whole.length)); let worst = 0, off = 0;
  for (const [name, h, q, n] of check) { const c = clips[name]; for (let i = 0; i < n * N; i++) { let d = 0, a = 0, b = 0; for (let e = 0; e < 4; e++) { const x = q[i * 4 + e], y = c.q[i * 4 + e]; d += x * y; a += x * x; b += y * y; } worst = Math.max(worst, 2 * Math.acos(Math.min(1, Math.abs(d) / Math.sqrt(a * b)))); } for (let i = 0; i < n * 3; i++) off = Math.max(off, Math.abs(h[i] - c.h[i])); }
  console.log(file, list.length, 'recordings', (z.length / 1e6).toFixed(2), 'MB', 'worst', (worst * 57.3).toFixed(2), 'deg', (off * 1000).toFixed(2), 'mm');
}
pack([['moves', used.moves], ['jumps', used.jumps]], 'moves.pack'); pack([['acts', used.acts]], 'acts.pack');
