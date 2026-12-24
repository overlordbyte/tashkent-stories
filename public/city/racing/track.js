// A race track: the middle line of real streets, made by tools/tracks.mjs. Distances are metres from the start line.
//   const t = createTrack(json, laps);   t.at(s) -> { x, z, heading, width, name }   t.locate(x, z, near) -> { s, off }
//   A circuit counts on over the laps: s runs from 0 to t.total. Behind the start line s is negative.
const wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a)), clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const EVERY = 420; // about so many metres between two checkpoints

export async function loadTracks(url) { const r = await fetch(url); if (!r.ok) throw new Error('tracks ' + r.status); return r.json(); }

export function createTrack(def, laps = 1) {
  const P = [], n = def.pts.length / 2; let x = 0, z = 0; for (let i = 0; i < n; i++) { x += def.pts[i * 2]; z += def.pts[i * 2 + 1]; P.push({ x: x / 10, z: z / 10, width: 8, name: '' }); }
  { let i = 0; for (const [k, w, m] of def.runs) for (let j = 0; j < k; j++, i++) { P[i].width = w / 10; P[i].name = def.names[m] || ''; } }
  const loop = def.loop, S = [0], M = loop ? n : n - 1; for (let i = 1; i <= M; i++) { const a = P[i - 1], b = P[i % n]; S.push(S[i - 1] + Math.hypot(b.x - a.x, b.z - a.z)); }
  const zero = S[def.lead || 0], lap = loop ? S[M] : S[M] - zero; laps = loop ? laps : 1; const total = lap * laps;
  const seat = (s) => { s += zero; return loop ? ((s % lap) + lap) % lap : clamp(s, 0, S[M]); }; // place on the line itself
  const index = (d) => { let a = 1, b = M; while (a < b) { const m = (a + b) >> 1; if (S[m] < d) a = m + 1; else b = m; } return a; };
  function at(s, side = 0) { // side: metres to the right
    const d = seat(s), i = index(d), a = P[i - 1], b = P[i % n], l = S[i] - S[i - 1] || 1, u = (d - S[i - 1]) / l, tx = (b.x - a.x) / l, tz = (b.z - a.z) / l;
    return { x: a.x + tx * l * u - tz * side, z: a.z + tz * l * u + tx * side, heading: Math.atan2(tx, tz), width: a.width, name: a.name };
  }
  /** The closest place on the track, looked for only around `near`, so that a street used twice is not confused. */
  function locate(x, z, near, back = 90, ahead = 160) {
    let best = null, bd = 1e9; for (let s = near - back; s < near + ahead; s += 6) { if (!loop && (s + zero < -6 || s + zero > S[M])) continue; const a = at(s), b = at(s + 6), dx = b.x - a.x, dz = b.z - a.z, q = dx * dx + dz * dz || 1, u = clamp(((x - a.x) * dx + (z - a.z) * dz) / q, 0, 1), d = Math.hypot(a.x + dx * u - x, a.z + dz * u - z); if (d < bd - 0.01) { bd = d; best = s + u * 6; } }
    return best === null ? { s: near, off: 1e9 } : { s: best, off: bd };
  }
  const bend = (s, l = 12) => wrap(at(s + l).heading - at(s - l).heading); // + = left

  // corners: places where the direction changes by more than 35 degrees within a short way
  const corners = []; for (let s = 0; s < lap; s += 6) { const a = bend(s, 21); if (Math.abs(a) < 0.6) continue; const c = corners.at(-1); if (c && s - c.end < 24 && Math.sign(a) === Math.sign(c.angle)) { c.end = s; if (Math.abs(a) > Math.abs(c.angle)) { c.angle = a; c.s = s; } } else corners.push({ s, start: s, end: s, angle: a }); }
  // checkpoints: evenly spread, but never inside a corner; the last one of a lap is the line
  const gates = [], count = Math.max(3, Math.round(lap / EVERY)); for (let i = 1; i <= count; i++) { let s = (lap * i) / count; if (i < count) { const c = corners.find((q) => s > q.start - 35 && s < q.end + 35); if (c) s = c.end + 45; if (s > lap - 120 || s < (gates.at(-1) ?? 0) + 120) continue; } gates.push(i === count ? lap : s); }

  return { def, id: def.id, name: def.name, loop, lap, laps, total, points: P, at, locate, bend, corners, gates, all: gates.length * laps,
    /** Distance of checkpoint k, counted over all laps from 0. */
    gate: (k) => Math.floor(k / gates.length) * lap + gates[k % gates.length],
    /** Place on the starting grid: two columns, `k` = 0 is the front. */
    slot(k) { const w = at(-8).width, side = Math.min(2.7, w / 4); return { ...at(-9 - Math.floor(k / 2) * 9 - (k % 2) * 4, k % 2 ? side : -side), s: -9 - Math.floor(k / 2) * 9 - (k % 2) * 4 }; },
    /** The whole race as one road, in the shape that missions/driver.js drives along. */
    road(from) { return { length: total - from + 60, at: (d) => ({ ...at(Math.min(loop ? 1e9 : total + 40, from + d)), oneway: true }), locate(x, z, s = 0) { const q = locate(x, z, from + s, 60, 160); return { s: q.s - from, off: q.off, left: total - q.s }; } }; },
  };
}
