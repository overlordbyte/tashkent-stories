// Reads the recordings of walking, running and jumping and makes the book of movement (matching.js), beside the game so that no picture waits for it.
import { makeBook, unpack } from './matching.js';
import { smooth } from './rig.js';
export async function read(base) {
  const get = (f) => fetch(new URL(f, base)).then((r) => { if (!r.ok) throw new Error(f + ' ' + r.status); return r; }), json = (f) => get(f).then((r) => r.json()), bin = (f) => get(f).then((r) => r.arrayBuffer());
  const pack = (f) => get(f).then((r) => new Response(r.body.pipeThrough(new DecompressionStream('gzip'))).arrayBuffer());
  const [a, ab, b, bb, moves] = await Promise.all([json('motion.json'), bin('motion.bin'), json('people.json'), bin('people.bin'), pack('moves.pack')]), N = a.names.length, { clips } = unpack(moves);
  const all = { ...clips }; for (const [j, d] of [[a.clips, ab], [b.clips, bb]]) for (const [k, c] of Object.entries(j)) { const h = new Float32Array(d, c.o, c.n * 3); all[k] = { fps: a.fps, ...c, h: c.strides ? smooth(h, c.n) : h, q: new Int16Array(d, c.o + c.n * 12, c.n * N * 4) }; }
  const book = makeBook(a, all); return { book, clips };
}
if (typeof WorkerGlobalScope !== 'undefined') onmessage = async ({ data }) => { try { const r = await read(data), seen = new Set(), find = (o) => { if (ArrayBuffer.isView(o)) seen.add(o.buffer); else if (o && typeof o === 'object') Object.values(o).forEach(find); }; find(r); postMessage(r, [...seen]); } catch (e) { postMessage({ error: String(e?.stack || e) }); } };
