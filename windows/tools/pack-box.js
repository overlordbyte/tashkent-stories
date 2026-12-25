// What the pages of pack.mjs, pack-people.mjs and pack-metro.mjs send back.
export const send = (name, bytes) => fetch('/?name=' + encodeURIComponent(name), { method: 'POST', body: bytes });

/** A list of number arrays behind a JSON header: [u32 header length][header][arrays, each starting at a multiple of 4] */
export function box(head, arrays) {
  let at = 0; const where = arrays.map((a) => { const o = at; at += (a.byteLength + 3) & ~3; return [o, a.byteLength]; });
  let h = new TextEncoder().encode(JSON.stringify({ ...head, arrays: where })); const pad = (4 - (h.length % 4)) % 4; if (pad) { const p = new Uint8Array(h.length + pad).fill(32); p.set(h); h = p; }
  const out = new Uint8Array(4 + h.length + at); new DataView(out.buffer).setUint32(0, h.length, true); out.set(h, 4);
  arrays.forEach((a, i) => out.set(new Uint8Array(a.buffer, a.byteOffset, a.byteLength), 4 + h.length + where[i][0])); return out;
}

// Numbers that hardly change from one point to the next pack far smaller: differences, small numbers first, equal bytes side by side.
const planes = (u) => { const n = u.length, b = new Uint8Array(n * 4); for (let i = 0; i < n; i++) for (let k = 0; k < 4; k++) b[k * n + i] = u[i] >>> (k * 8); return b; };
export const packPlaces = (P) => { const u = new Uint32Array(P.length), was = [0, 0, 0]; for (let i = 0; i < P.length; i++) { const v = Math.round(P[i] * 4000), d = v - was[i % 3]; was[i % 3] = v; u[i] = (d << 1) ^ (d >> 31); } return planes(u); }; // quarter millimetres
export const packIndex = (ix) => { const u = new Uint32Array(ix.length); let top = 0; for (let i = 0; i < ix.length; i++) { u[i] = top - ix[i]; if (ix[i] === top) top++; } return planes(u); };
// The city keeps places coarser: 2 mm along the ground; `fine` upwards in millimetres, a quarter where thin layers lie on each other. All x, then all y, then all z.
export const packTown = (P, fine) => {
  const n = P.length / 3, u = new Uint32Array(P.length), out = new Uint8Array(4 + n * 12), up = Math.round(1000 / fine); new DataView(out.buffer).setUint32(0, up, true);
  for (let c = 0; c < 3; c++) { const k = c === 1 ? up : 500; for (let i = 0, was = 0; i < n; i++) { const v = Math.round(P[i * 3 + c] * k), d = v - was; was = v; u[c * n + i] = (d << 1) ^ (d >> 31); } out.set(planes(u.subarray(c * n, (c + 1) * n)), 4 + c * n * 4); }
  return out;
};
