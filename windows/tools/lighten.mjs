// Makes a model of a vehicle lighter: finds the largest step away from the first shape (in metres) that is needed to come down to `most` triangles, and uses it for all parts alike.
// Points where two materials meet stay where they are, so no gap opens between them. Normals count too, so that a fold in the metal stays a fold.
import { MeshoptSimplifier as simple } from './meshopt_simplifier.mjs';

const KIND = { 5120: ['readInt8', 1, 127], 5121: ['readUInt8', 1, 255], 5122: ['readInt16LE', 2, 32767], 5123: ['readUInt16LE', 2, 65535], 5125: ['readUInt32LE', 4, 1], 5126: ['readFloatLE', 4, 1] };
const WIDE = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4 };

export async function lighten(file, most) {
  await simple.ready; simple.useExperimentalFeatures = true;
  const long = file.readUInt32LE(12), j = JSON.parse(file.subarray(20, 20 + long)), data = file.subarray(28 + long);
  const look = (i) => { const a = j.accessors[i], v = j.bufferViews[a.bufferView], n = WIDE[a.type], [, size] = KIND[a.componentType]; return { a, n, size, at: (v.byteOffset || 0) + (a.byteOffset || 0), step: v.byteStride || n * size }; };
  const read = (i) => { const { a, n, size, at, step } = look(i), [how, , top] = KIND[a.componentType], out = new Float32Array(a.count * n); for (let k = 0; k < a.count; k++) for (let c = 0; c < n; c++) out[k * n + c] = data[how](at + k * step + c * size) / (a.normalized ? top : 1); return out; };
  const parts = [], shiny = j.materials.map((m) => m.name === 'paint' || m.name === 'glass');
  for (const node of j.nodes) {
    if (node.mesh == null) continue;
    const scale = node.scale || [1, 1, 1], met = new Map(), here = j.meshes[node.mesh].primitives.map((p) => ({ p, index: Uint32Array.from(read(p.indices)), places: read(p.attributes.POSITION).map((v, i) => v * scale[i % 3]), normals: read(p.attributes.NORMAL) }));
    const key = (h, i) => [0, 1, 2].map((c) => Math.round(h.places[i * 3 + c] * 5000)).join();
    here.forEach((h, n) => { for (const i of new Set(h.index)) { const k = key(h, i); met.set(k, met.has(k) && met.get(k) !== n ? -1 : n); } });
    for (const h of here) h.lock = Uint8Array.from({ length: h.places.length / 3 }, (_, i) => +(met.get(key(h, i)) === -1));
    parts.push(...here);
  }
  const all = (off) => parts.map((h) => simple.simplifyWithAttributes(h.index, h.places, 3, h.normals, 3, Array(3).fill(shiny[h.p.material] ? SHINY : REST), h.lock, 0, shiny[h.p.material] ? off / 4 : off, ['ErrorAbsolute'])[0]), sum = (l) => l.reduce((a, i) => a + i.length / 3, 0);
  let low = 0, high = 0.05, best = parts.map((h) => h.index);
  const was = sum(best);
  for (let k = 0; k < 14; k++) { const mid = (low + high) / 2, now = all(mid); if (sum(now) > most) low = mid; else { high = mid; best = now; } }
  // the file once more: pictures as they were, then every part with the points still in use
  const bytes = [], views = [], accessors = []; let at = 0;
  const put = (b, more) => { views.push({ buffer: 0, byteOffset: at, byteLength: b.length, ...more }); bytes.push(b); at += b.length; if (at % 4) { bytes.push(Buffer.alloc(4 - at % 4)); at += 4 - at % 4; } return views.length - 1; };
  for (const m of j.images || []) { const v = j.bufferViews[m.bufferView]; m.bufferView = put(data.subarray(v.byteOffset || 0, (v.byteOffset || 0) + v.byteLength)); }
  parts.forEach(({ p }, n) => {
    const used = [...new Set(best[n])], place = new Map(used.map((o, i) => [o, i])), index = Uint16Array.from(best[n], (i) => place.get(i));
    if (used.length > 65535) throw new Error('too many points in one part');
    for (const [name, i] of Object.entries(p.attributes)) {
      const { a, n: wide, size, at, step } = look(i), tight = Math.ceil(wide * size / 4) * 4, b = Buffer.alloc(used.length * tight);
      used.forEach((o, k) => data.copy(b, k * tight, at + o * step, at + o * step + wide * size));
      accessors.push({ ...a, bufferView: put(b, { byteStride: tight, target: 34962 }), byteOffset: 0, count: used.length }); p.attributes[name] = accessors.length - 1;
    }
    accessors.push({ type: 'SCALAR', componentType: 5123, count: index.length, bufferView: put(Buffer.from(index.buffer), { target: 34963 }), byteOffset: 0 }); p.indices = accessors.length - 1;
  });
  Object.assign(j, { accessors, bufferViews: views, buffers: [{ byteLength: at }] });
  let text = Buffer.from(JSON.stringify(j)); text = Buffer.concat([text, Buffer.alloc((4 - text.length % 4) % 4, ' ')]);
  const head = Buffer.alloc(20), mark = Buffer.alloc(8);
  head.write('glTF', 0, 'latin1'); head.writeUInt32LE(2, 4); head.writeUInt32LE(28 + text.length + at, 8); head.writeUInt32LE(text.length, 12); head.write('JSON', 16, 'latin1');
  mark.writeUInt32LE(at, 0); mark.write('BIN\0', 4, 'latin1');
  return { file: Buffer.concat([head, text, mark, ...bytes]), was, now: sum(best), off: high };
}
/** How much a turned normal weighs beside a moved point: more on paint and glass, where every dent shows in what they reflect; those also move only a quarter as far as seats, grilles and tyres */
const SHINY = 0.05, REST = 0.005;
