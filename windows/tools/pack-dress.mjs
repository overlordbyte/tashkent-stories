// Shared by pack-police.mjs and pack-medics.mjs: puts painted clothes into a person's model.
/** The model `file` with the picture `cloth` in place of its own and, where `points` has them for a primitive, other points. creases: keeps the folds of its own clothes */
export function dressed(file, cloth, points, { rough = 0.88, creases = false } = {}) {
  const n = file.readUInt32LE(12), j = JSON.parse(file.subarray(20, 20 + n)), bin = Buffer.from(file.subarray(20 + n + 8)), more = [];
  let end = bin.length;
  const put = (b) => { while (end % 4) { more.push(Buffer.alloc(1)); end++; } j.bufferViews.push({ buffer: 0, byteOffset: end, byteLength: b.length }); more.push(b); end += b.length; return j.bufferViews.length - 1; };
  const body = j.materials.findIndex((m) => m.name === 'body'), t = j.textures[j.materials[body].pbrMetallicRoughness.baseColorTexture.index], image = j.images[t.extensions?.EXT_texture_webp?.source ?? t.source], old = j.bufferViews[image.bufferView];
  if (!j.materials.some((m, i) => i !== body && m.pbrMetallicRoughness?.baseColorTexture?.index === j.materials[body].pbrMetallicRoughness.baseColorTexture.index)) bin.fill(0, old.byteOffset, old.byteOffset + old.byteLength); // nobody reads the old one any more, and zeros take no room
  image.bufferView = put(cloth); image.mimeType = 'image/webp';
  j.materials[body].pbrMetallicRoughness.roughnessFactor = rough; if (!creases) delete j.materials[body].normalTexture;
  for (const m of j.meshes) for (const [i, p] of m.primitives.entries()) { const s = points(i); if (s) { j.accessors.push({ bufferView: put(s), byteOffset: 0, componentType: 5126, count: s.length / 12, type: 'VEC3' }); p.attributes.POSITION = j.accessors.length - 1; } }
  j.buffers[0].byteLength = end;
  let h = Buffer.from(JSON.stringify(j)); h = Buffer.concat([h, Buffer.alloc((4 - (h.length % 4)) % 4, 32)]);
  const data = Buffer.concat([bin, ...more]), head = Buffer.alloc(20), chunk = Buffer.alloc(8);
  head.write('glTF', 0, 'latin1'); head.writeUInt32LE(2, 4); head.writeUInt32LE(28 + h.length + data.length, 8); head.writeUInt32LE(h.length, 12); head.write('JSON', 16, 'latin1'); chunk.writeUInt32LE(data.length, 0); chunk.write('BIN\0', 4, 'latin1');
  return Buffer.concat([head, h, chunk, data]);
}
