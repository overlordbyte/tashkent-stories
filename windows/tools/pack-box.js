// What the pages of pack.mjs and pack-people.mjs send back.
export const send = (name, bytes) => fetch('/?name=' + encodeURIComponent(name), { method: 'POST', body: bytes });

/** A list of number arrays behind a JSON header: [u32 header length][header][arrays, each starting at a multiple of 4] */
export function box(head, arrays) {
  let at = 0; const where = arrays.map((a) => { const o = at; at += (a.byteLength + 3) & ~3; return [o, a.byteLength]; });
  let h = new TextEncoder().encode(JSON.stringify({ ...head, arrays: where })); const pad = (4 - (h.length % 4)) % 4; if (pad) { const p = new Uint8Array(h.length + pad).fill(32); p.set(h); h = p; }
  const out = new Uint8Array(4 + h.length + at); new DataView(out.buffer).setUint32(0, h.length, true); out.set(h, 4);
  arrays.forEach((a, i) => out.set(new Uint8Array(a.buffer, a.byteOffset, a.byteLength), 4 + h.length + where[i][0])); return out;
}
