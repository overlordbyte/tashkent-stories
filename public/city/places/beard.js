// How thick a beard is at a point of the picture of the face, 0 to 1. Used by dye.js (the colour) and attire.js (the shape).
const ss = (a, b, v) => { const t = Math.min(1, Math.max(0, (v - a) / (b - a))); return t * t * (3 - 2 * t); };
/** Always the same chance for the same place */
export function chance(x, y) { let h = (Math.imul(x, 0x9e3779b1) ^ Math.imul(y, 0x85ebca77)) >>> 0; h = Math.imul(h ^ (h >>> 15), 0x2c1b3c6d) >>> 0; h = (h ^ (h >>> 13)) >>> 0; return (h & 0xffff) / 65535; }
export function beard(kind, u, v) {
  const d = Math.abs(u - 0.5), lips = 1 - ss(0.75, 1.15, Math.hypot(d / 0.042, (v - 0.402) / 0.013)), line = (y, half) => 1 - ss(half * 0.6, half * 1.15, Math.abs(v - y));
  const lash = line(0.3815 + Math.max(0, d - 0.028) * 0.55, 0.012) * (1 - ss(0.052, 0.07, d)) * (0.75 + 0.25 * ss(0, 0.006, d)); if (kind === 1) return lash * (1 - lips);
  const chin = (1 - ss(0.028, 0.046, d)) * ss(0.418, 0.428, v) * (1 - ss(0.478, 0.505, v)), ring = (1 - ss(0.008, 0.015, Math.abs(d - 0.054))) * ss(0.385, 0.395, v) * (1 - ss(0.44, 0.46, v)); if (kind === 2) return Math.max(lash, chin, ring) * (1 - lips);
  const high = 0.418 - 0.125 * (Math.max(0, d - 0.035) / 0.15) ** 1.5, low = 0.528 - d * 0.2 - 2.3 * d * d, full = Math.max(ring, ss(high - 0.016, high + 0.016, v) * (1 - ss(low - 0.025, low + 0.02, v)) * (1 - ss(0.185, 0.2, d)));
  return Math.max(lash, full) * (kind === 4 ? 0.45 : 1) * (1 - lips);
}
