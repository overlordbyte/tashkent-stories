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
// The city keeps places coarser: 2 mm along the ground; `fine` upwards in millimetres, a quarter where thin layers lie on each other.
// Nearly everything in it is made of boxes and strips, so most points are one of the last ones again, or the fourth corner to three of them (a + b - c, but for a step or two).
// One byte for each point says which; only the rest are written as differences. pak.rs reads it.
const CORNERS = []; for (let s = 3; s <= 24; s++) for (let a = 1; a <= 8; a++) for (let b = a + 1; b <= 8; b++) { const c = s - a - b; if (c >= 1 && c <= 8 && c !== a && c !== b) CORNERS.push([a, b, c]); } // how many points back
const BACK = 80;
export const packTown = (P, fine) => {
  const n = P.length / 3, up = Math.round(1000 / fine), kind = new Uint8Array(n), off = [], rest = [[], [], []], X = new Int32Array(n), Y = new Int32Array(n), Z = new Int32Array(n); let L = 0; // X, Y, Z: points that are not again an earlier one
  next: for (let i = 0; i < n; i++) {
    const x = Math.round(P[i * 3] * 500), y = Math.round(P[i * 3 + 1] * up), z = Math.round(P[i * 3 + 2] * 500);
    for (let q = 1; q <= BACK && q <= L; q++) if (X[L - q] === x && Y[L - q] === y && Z[L - q] === z) { kind[i] = q; continue next; }
    if (L > 7) for (let m = 0; m < CORNERS.length; m++) {
      const [a, b, c] = CORNERS[m], dx = x - X[L - a] - X[L - b] + X[L - c]; if (dx > 2 || dx < -2) continue;
      const dz = z - Z[L - a] - Z[L - b] + Z[L - c]; if (dz > 2 || dz < -2) continue; const dy = y - Y[L - a] - Y[L - b] + Y[L - c]; if (dy > 2 || dy < -2) continue;
      kind[i] = 1 + BACK + m; off.push(dx * 25 + dy * 5 + dz + 62); X[L] = x; Y[L] = y; Z[L++] = z; continue next;
    }
    [x - (L ? X[L - 1] : 0), y - (L ? Y[L - 1] : 0), z - (L ? Z[L - 1] : 0)].forEach((d, c) => rest[c].push((d << 1) ^ (d >> 31))); X[L] = x; Y[L] = y; Z[L++] = z;
  }
  const out = new Uint8Array(16 + n + off.length + rest[0].length * 12); new Uint32Array(out.buffer, 0, 4).set([up, n, off.length, rest[0].length]); out.set(kind, 16); out.set(off, 16 + n);
  rest.forEach((r, c) => out.set(planes(Uint32Array.from(r)), 16 + n + off.length + c * r.length * 4)); return out;
};
