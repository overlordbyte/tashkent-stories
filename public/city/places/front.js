// What is seen of the places in the street: a front with a sign and a window, a stall, a porch, a gate. The same as windows/crates/game/src/places/front.rs; all of them are drawn from one picture, front.webp, our own drawing (tools/places.py there).
import { SIZE } from './spots.js';
// parts of the picture: x, y, width, height
const CLOTHES = [0, 1056, 512, 256], CHAIRS = [512, 1056, 512, 256], DOOR = [0, 1312, 192, 320], STEEL = [192, 1312, 192, 320], GATE = [384, 1312, 384, 320], TILES = [768, 1312, 256, 320], FOOD = [0, 1632, 512, 160], BREAD = [512, 1632, 512, 160], FLOWERS = [0, 1792, 512, 160], WASH = [512, 1792, 512, 160], STRIPES = [[0, 1952, 256, 96], [256, 1952, 256, 96]];
const [CREAM, DARK, WOOD, STONE, BLACK, LAMP, BRICK] = [0, 1, 2, 3, 4, 5, 6].map((i) => [520 + i * 64, 1960, 48, 80]), sign = (i) => [(i % 2) * 512, (i >> 1) * 88, 512, 88];

class Pile {
  p = []; n = []; uv = []; ix = [];
  /** Lower left, lower right, upper right, upper left, as one sees it */
  quad(q, [x, y, w, h]) {
    const [a, b, , d] = q, u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]], v = [d[0] - a[0], d[1] - a[1], d[2] - a[2]], n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]], l = Math.hypot(...n) || 1, k = this.p.length / 3;
    [[x + 1, y + h - 1], [x + w - 1, y + h - 1], [x + w - 1, y + 1], [x + 1, y + 1]].forEach((t, i) => { this.p.push(...q[i]); this.n.push(n[0] / l, n[1] / l, n[2] / l); this.uv.push(t[0] / 1024, t[1] / 2048); }); this.ix.push(k, k + 1, k + 2, k, k + 2, k + 3);
  }
  face(a, b, z, p) { this.quad([[a[0], a[1], z], [b[0], a[1], z], [b[0], b[1], z], [a[0], b[1], z]], p); }
  cube([x, y, z], [u, v, w], p) { const c = (i) => [i & 1 ? u : x, i & 2 ? v : y, i & 4 ? w : z]; for (const q of [[4, 5, 7, 6], [1, 0, 2, 3], [5, 1, 3, 7], [0, 4, 6, 2], [6, 7, 3, 2], [0, 1, 5, 4]]) this.quad(q.map(c), p); }
  /** A slanting roof of cloth, seen from above and from below */
  cloth(x, high, low, p) { const q = [[x[0], low[0], low[1]], [x[1], low[0], low[1]], [x[1], high[0], high[1]], [x[0], high[0], high[1]]]; this.quad(q, p); this.quad([q[1], q[0], q[3], q[2]], p); this.face([x[0], low[0] - 0.16], [x[1], low[0]], low[1], p); }
  geometry(T) { const g = new T.BufferGeometry(); g.setAttribute('position', new T.Float32BufferAttribute(this.p, 3)); g.setAttribute('normal', new T.Float32BufferAttribute(this.n, 3)); g.setAttribute('uv', new T.Float32BufferAttribute(this.uv, 2)); g.setIndex(this.ix); g.computeBoundingSphere(); return g; }
}

/** a: what the light falls on, g: what is lit from inside */
function build(s) {
  const a = new Pile(), g = new Pile(), [w, d, h] = SIZE[s.kind], x = w / 2, name = (wide, y, z) => g.face([-wide / 2, y], [wide / 2, y + (wide * 88) / 512], z, sign(s.i));
  if (s.kind === 'food') {
    for (const [px, pz] of [[-x + 0.05, -0.05], [x - 0.05, -0.05], [-x + 0.05, -d + 0.05], [x - 0.05, -d + 0.05]]) a.cube([px - 0.045, 0, pz - 0.045], [px + 0.045, 2.35, pz + 0.045], DARK);
    a.cube([-x + 0.05, 0, -d], [x - 0.05, 2.3, -d + 0.06], WOOD); a.face([-x + 0.1, 1.05], [x - 0.1, 2.25], -d + 0.07, TILES);
    a.cube([-x, 0, -0.62], [x, 0.98, -0.04], s.n % 2 ? WOOD : BRICK); a.cube([-x - 0.05, 0.98, -0.68], [x + 0.05, 1.03, 0.03], CREAM); g.face([-x + 0.1, 0.12], [x - 0.1, 0.92], -0.03, FOOD); // the counter with what there is to eat
    for (let k = 0; k < 6; k++) { const px = -x + 0.35 + k * 0.24; a.cube([px, 1.03, -0.4], [px + 0.15, 1.1, -0.25], [215, 1690, 6, 6]); } a.cube([0.95, 1.03, -0.55], [1.5, 1.22, -0.15], BLACK); a.cube([1, 1.22, -0.5], [1.45, 1.25, -0.2], [290, 1672, 70, 30]); // somsa and the pot
    a.cloth([-x - 0.15, x + 0.15], [2.78, -d - 0.1], [2.38, 0.75], STRIPES[s.n % 2]); a.cube([-x + 0.1, 2.4, 0], [x - 0.1, 3.02, 0.06], DARK); name(w - 0.3, 2.43, 0.07); for (const px of [-1, 0, 1]) g.cube([px - 0.06, 2.18, -0.5], [px + 0.06, 2.3, -0.38], LAMP);
  } else if (s.kind === 'home' && s.n >= 4) { // a gate under a small roof
    a.cube([-x, 0, -d], [x, 2.75, 0], CREAM); for (const px of [-x + 0.3, x - 0.3]) { a.cube([px - 0.3, 0, -0.1], [px + 0.3, 2.85, 0.16], BRICK); a.face([px - 0.24, 0.5], [px + 0.24, 2.6], 0.17, TILES); g.cube([px - 0.09, 2.86, -0.02], [px + 0.09, 3.08, 0.12], LAMP); }
    a.face([-1.55, 0.02], [1.55, 2.6], 0.02, GATE); a.cloth([-x - 0.1, x + 0.1], [3.4, -d], [2.78, 0.5], BRICK); a.cube([-1.75, 2.6, 0], [1.75, 2.74, 0.12], WOOD); name(3, 2.76, 0.53);
  } else if (s.kind === 'home') { // the porch of a block of flats
    a.cube([-x, 0, -d], [x, h - 0.5, 0], [STONE, CREAM, BRICK, DARK][s.n % 4]); a.cube([-x - 0.2, h - 0.5, -d], [x + 0.2, h - 0.32, 1.15], STONE); for (const px of [-x, x - 0.16]) a.cube([px, 0, 0.9], [px + 0.16, h - 0.5, 1.06], STONE);
    a.face([-0.1, 0.02], [1.35, 2.35], 0.02, STEEL); a.cube([-0.22, 0, 0], [-0.1, 2.47, 0.07], DARK); a.cube([1.35, 0, 0], [1.47, 2.47, 0.07], DARK); a.cube([-0.1, 2.35, 0], [1.35, 2.47, 0.07], DARK); a.face([-x + 0.25, 0.15], [-0.45, 2.45], 0.015, TILES);
    a.cube([-x + 0.3, 0.42, 0.15], [-0.6, 0.48, 0.5], WOOD); for (const px of [-x + 0.4, -0.8]) a.cube([px, 0, 0.2], [px + 0.07, 0.42, 0.45], DARK); // where the neighbours sit
    g.cube([0.45, h - 0.58, 0.35], [0.85, h - 0.5, 0.6], LAMP); name(3.6, h - 0.3, 1.16); a.cube([-1.9, h - 0.32, 1.08], [1.9, h + 0.34, 1.15], DARK);
  } else {
    const n = s.n, barber = s.kind === 'barber', [back, window, cloth] = barber ? [CREAM, CHAIRS, -1] : s.kind === 'clothes' ? [[STONE, BRICK, CREAM, DARK][n % 4], CLOTHES, n % 2] : [[WOOD, BREAD, 0], [WOOD, BREAD, 1], [STONE, WASH, -1], [CREAM, FLOWERS, 1], [DARK, CLOTHES, 0]][n], edge = barber ? 0.75 : 1.35, out = s.kind === 'firm' && n === 2 ? 1.5 : 0.1; // there is a balcony above the car wash
    a.cube([-x, 0, -d], [x, h, 0], back); a.cube([-x - 0.06, 0, -d], [x + 0.06, 0.32, 0.08], DARK); a.cube([-x - 0.12, h - 0.06, -d], [x + 0.12, h + 0.08, 0.16], DARK); g.face([-x + 0.25, 0.42], [edge - 0.15, 2.5], 0.02, window);
    for (const [y0, y1] of [[0.34, 0.44], [2.48, 2.58]]) a.cube([-x + 0.17, y0, 0], [edge - 0.07, y1, 0.1], DARK); for (const px of [-x + 0.17, edge - 0.17]) a.cube([px, 0.44, 0], [px + 0.1, 2.48, 0.1], DARK);
    g.face([edge + 0.2, 0.05], [edge + 1.45, 2.45], 0.03, DOOR); a.cube([edge + 0.05, 0, 0.5], [edge + 1.6, 0.05, 1], DARK); /* a mat */ a.cube([-2.5, h - 1, 0], [2.5, h - 0.1, out], DARK); name(4.8, h - 0.96, out + 0.01); if (cloth >= 0) a.cloth([-x + 0.1, edge], [2.68, 0.02], [2.4, 0.75], STRIPES[cloth]);
    for (let k = 0; k < 3; k++) { const px = -1.6 + k * 1.6; a.cube([px - 0.02, h + 0.02, 0], [px + 0.02, h + 0.06, 0.5], DARK); g.cube([px - 0.1, h - 0.04, 0.42], [px + 0.1, h + 0.03, 0.56], LAMP); }
    if (barber) { a.cube([-x + 0.02, 1.2, 0.1], [-x + 0.18, 1.28, 0.3], DARK); g.face([-x + 0.02, 1.28], [-x + 0.18, 2.1], 0.31, [0, 1952, 60, 96]); a.cube([-x + 0.02, 1.28, 0.1], [-x + 0.18, 2.1, 0.3], CREAM); a.cube([-x + 0.02, 2.1, 0.1], [-x + 0.18, 2.18, 0.3], DARK); } // the post of barbers
  }
  return [a, g];
}

/** Pillars for city.collide: [dx, dz, radius] */
export function solidOf(kind) { const [w, d] = SIZE[kind], r = Math.min(d / 2, 0.5), l = [], n = Math.ceil((w - 2 * r) / (r * 1.2)); for (let i = 0; i <= n; i++) { const x = -w / 2 + r + ((w - 2 * r) * i) / n; l.push([x, -r, r]); if (kind === 'food') l.push([x, -d + r, r]); } return l; }

export async function createFronts({ THREE: T, here, uni }) {
  const map = await new T.TextureLoader().loadAsync(new URL('front.webp', here).href); map.flipY = false; map.colorSpace = T.SRGBColorSpace; map.anisotropy = 4; map.needsUpdate = true;
  const paint = new T.MeshStandardMaterial({ map, roughness: 0.8 }), glow = new T.MeshStandardMaterial({ map, roughness: 0.6, emissive: '#fff', emissiveMap: map, emissiveIntensity: 0.12 });
  return { paint, glow, make(s, y) { const o = new T.Group(); build(s).forEach((p, i) => { const m = new T.Mesh(p.geometry(T), i ? glow : paint); m.receiveShadow = true; m.castShadow = !i; o.add(m); }); o.position.set(s.x, y, s.z); o.rotation.y = s.heading; o.updateMatrixWorld(true); o.traverse((q) => { q.matrixAutoUpdate = false; }); return o; },
    /** Windows and signs are lit when it gets dark */
    light() { const v = 0.12 + 0.75 * (uni?.night?.value || 0); if (Math.abs(glow.emissiveIntensity - v) > 0.01) glow.emissiveIntensity = v; },
    drop(o) { for (const m of o.children) m.geometry.dispose(); }, dispose() { map.dispose(); paint.dispose(); glow.dispose(); } };
}
