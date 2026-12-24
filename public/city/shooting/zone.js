// The closing zone of "Oxirgi qahramon": where it is at a given moment follows from the seed and the start, so nothing is sent.
export const rng = (s) => () => { s = (s + 0x6d2b79f5) | 0; let t = Math.imul(s ^ (s >>> 15), s | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
// [seconds of waiting, seconds of closing, size after it compared with the size before, harm a second outside]
const PLAN = [[75, 55, 0.58, 0.8], [50, 45, 0.55, 1.6], [38, 36, 0.52, 3], [28, 30, 0.48, 5.5], [20, 26, 0.4, 9], [14, 26, 0, 14]];

/** circles: [{ from, start, end, x, z, r, x1, z1, r1, harm }], times in ms */
export function createZone({ x, z, r, seed, start, pace = 1 }) {
  const R = rng(seed ^ 0x5eed), list = []; let t = start;
  for (const [wait, close, k, harm] of PLAN) {
    const r1 = r * k, a = R() * 6.2832, d = Math.sqrt(R()) * (r - r1) * 0.85, n = { from: t, start: t + wait * 1000 * pace, x, z, r, x1: x + Math.cos(a) * d, z1: z + Math.sin(a) * d, r1, harm }; n.end = n.start + close * 1000 * pace; list.push(n); ({ x1: x, z1: z, r1: r } = n); t = n.end;
  }
  const at = (now) => { // the circle now, the next one, and what comes
    const i = Math.max(0, list.findIndex((q) => now < q.end)), q = now >= list.at(-1).end ? list.at(-1) : list[i], u = Math.min(1, Math.max(0, (now - q.start) / (q.end - q.start)));
    return { x: q.x + (q.x1 - q.x) * u, z: q.z + (q.z1 - q.z) * u, r: q.r + (q.r1 - q.r) * u, nx: q.x1, nz: q.z1, nr: q.r1, harm: q.harm, closing: u > 0, left: Math.max(0, (u > 0 ? q.end : q.start) - now) / 1000, stage: list.indexOf(q) };
  };
  return { at, list, end: t, out(now, px, pz) { const q = at(now); return Math.hypot(px - q.x, pz - q.z) - q.r; } }; // metres outside, negative inside
}
