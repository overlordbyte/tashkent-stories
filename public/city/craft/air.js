// What a helicopter meets: ground, roofs and water from the city, and the thin things that nobody on the ground bumps into: crowns of trees, lamp posts, wires (Aloft and Sky in shared/src/craft.rs).
import { TREE, POST, WIRE, onTree, onPost, onWire } from './physics.js';
const CELL = 20, NONE = [], key = (x, z) => Math.floor(x / CELL) * 100003 + Math.floor(z / CELL);

export function createAir({ city }) {
  const { SHAPE, kind } = city.trees, books = new Map(), at = [0, 0, 0], hit = { what: '', at }, out = [0, 0], w6 = new Array(6); let job = null, W = null;
  /** The thin things of one tile, by squares of 20 m; made a little at a time */
  function* list(t, b) {
    const put = (m, x, z, v) => { const k = key(x, z), l = m.get(k); if (l) l.push(...v); else m.set(k, v); }; let n = 0;
    for (const o of t.trees) for (let e = 0; e < o.pts.length; e += 3) { const s = o.pts[e + 2], S = SHAPE[kind(s)], k = 0.72 + ((s * 104729) % 89) / 89 * 0.55, x = o.pts[e] + o.X, z = o.pts[e + 1] + o.Z; put(b.trees, x, z, [x, z, S.r * k * 1.15, S.h * k * (0.92 + ((s * 31) % 17) / 100)]); if (++n % 60 === 0) yield; }
    for (const l of t.lamps || []) put(b.posts, l[0], l[1], [l[0], l[1]]); yield;
    for (const p of t.wires || []) for (let i = 0; i + 5 < p.length; i += 6) { const a = [p[i] + t.X, p[i + 1], p[i + 2] + t.Z, p[i + 3] + t.X, p[i + 4], p[i + 5] + t.Z]; put(b.wires, (a[0] + a[3]) / 2, (a[2] + a[5]) / 2, a); if (++n % 60 === 0) yield; }
  }
  /** A part of a millisecond of work for the tiles around x, z */
  function work(x, z) {
    if (!job) { const TS = city.meta?.ts; if (!TS) return; for (const [k] of books) if (!city.tiles.has(k) || city.tiles.get(k) !== books.get(k).t) books.delete(k); for (const [k, t] of city.tiles) if (t.done && !books.has(k) && x > t.X - 250 && x < t.X + TS + 250 && z > t.Z - 250 && z < t.Z + TS + 250) { const b = { t, trees: new Map(), posts: new Map(), wires: new Map() }; books.set(k, b); job = list(t, b); break; } if (!job) return; }
    const t0 = performance.now(); while (performance.now() - t0 < 0.4) if (job.next().done) { job = null; break; }
  }
  /** What a ball touches; only: the only kind asked for */
  function snag(x, y, z, r, only = null) {
    if (y > 24) return null; const ci = Math.floor(x / CELL), cj = Math.floor(z / CELL), TS = city.meta.ts;
    for (const { t, trees, posts, wires } of books.values()) { if (x < t.X - 40 || x > t.X + TS + 40 || z < t.Z - 40 || z > t.Z + TS + 40) continue;
      for (let i = ci - 1; i <= ci + 1; i++) for (let j = cj - 1; j <= cj + 1; j++) { const k = i * 100003 + j;
        if (!only) { const l = wires.get(k) || NONE; for (let n = 0; n < l.length; n += 6) { for (let q = 0; q < 6; q++) w6[q] = l[n + q]; if (onWire(w6, x, y, z, r, at)) { hit.what = WIRE; return hit; } }
          const p = posts.get(k) || NONE; for (let n = 0; n < p.length; n += 2) if (onPost(p[n], p[n + 1], x, y, z, r, at)) { hit.what = POST; return hit; } }
        const l = trees.get(k) || NONE; for (let n = 0; n < l.length; n += 4) if (onTree(l[n], l[n + 1], l[n + 2], l[n + 3], x, y, z, r, at)) { hit.what = TREE; return hit; } } }
    return null;
  }
  const over = (v, lo, hi, rim) => Math.max(0, lo + rim - v) - Math.max(0, v - hi + rim);
  let ends = null; function limits() { const m = city.meta; if (ends || !m) return ends; const i = m.tiles.map((t) => t[0]), j = m.tiles.map((t) => t[1]), S = m.ts; return ends = [Math.min(...i) * S, (Math.max(...i) + 1) * S, Math.min(...j) * S, (Math.max(...j) + 1) * S]; } // west, east, north, south end of the city
  return W = {
    wet: false, work, snag,
    floor(x, z, y) { const h = city.heightAt(x, z, y); let r = y > 1 ? city.roofAt(x, z) : 0; if (r > y + 0.6) r = 0; W.wet = Math.max(h, r) <= 0 && city.water.depth(x, z) > 0.5; return W.wet ? 0 : Math.max(h, r, 0); },
    wall: (x, z, r, y) => city.wallAt(x, z, r, y),
    edge(x, z) { const l = limits(); if (!l) return null; out[0] = over(x, l[0], l[1], 130); out[1] = over(z, l[2], l[3], 130); return out; },
  };
}
