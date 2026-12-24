// Things on the ground, kept small: which numbers are taken is a row of bits, written as hex. What a drop holds travels once, with the message.
export const bit = (s, n) => !!(parseInt(s[n >> 2] || '0', 16) & (1 << (n & 3)));
export function setBit(s, n) { const i = n >> 2; s = s.padEnd(i + 1, '0'); return s.slice(0, i) + (parseInt(s[i], 16) | (1 << (n & 3))).toString(16) + s.slice(i + 1); }
/** Gives numbers to what somebody drops: d.n is the number of the first thing in d.drop. */
export function addDrops(s, d) {
  if (!Array.isArray(d.drop) || !d.at) return false; d.drop = d.drop.slice(0, 8).filter((q) => q && typeof q.id === 'string' && q.id.length < 20); if (!d.drop.length || s.dn > 1500) return false; d.n = s.dn; s.dn += d.drop.length; return true;
}
export function takeDrop(s, n) { if (!Number.isInteger(n) || n < (s.d0 || 0) || n >= s.dn || bit(s.dg, n)) return false; s.dg = setBit(s.dg, n); return true; }
