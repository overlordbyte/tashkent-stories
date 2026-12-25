// Shapes from slabs, tubes and quads with a colour of their own, all in one mesh. Colours are linear.
export function createClay(T) {
  const p = [], n = [], c = [], idx = [], a = new T.Vector3(), b = new T.Vector3(), q = new T.Quaternion(), e = new T.Vector3(), up = new T.Vector3(0, 1, 0);
  const corner = (x, y, z, nx, ny, nz, col) => { p.push(x, y, z); n.push(nx, ny, nz); c.push(...col); return p.length / 3 - 1; };
  const me = {
    corner, tri: (...i) => idx.push(...i),
    /** four corners around, seen from the side where they go against the clock */
    quad(l, col) { a.set(l[1][0] - l[0][0], l[1][1] - l[0][1], l[1][2] - l[0][2]); b.set(l[3][0] - l[0][0], l[3][1] - l[0][1], l[3][2] - l[0][2]); a.cross(b).normalize(); const [i, j, k, m] = l.map((v) => corner(...v, a.x, a.y, a.z, col)); idx.push(i, j, k, i, k, m); },
    /** a box: its middle, half of its size, how it is turned about x */
    slab([x, y, z], [w, h, d], col, tilt = 0) {
      const s = Math.sin(tilt), k = Math.cos(tilt), at = (u, v, t) => [x + u * w, y + v * h * k - t * d * s, z + v * h * s + t * d * k];
      for (const [f, l] of [[0, [[1, -1, 1], [1, -1, -1], [1, 1, -1], [1, 1, 1]]], [1, [[-1, -1, -1], [-1, -1, 1], [-1, 1, 1], [-1, 1, -1]]], [2, [[-1, 1, 1], [1, 1, 1], [1, 1, -1], [-1, 1, -1]]], [3, [[-1, -1, -1], [1, -1, -1], [1, -1, 1], [-1, -1, 1]]], [4, [[-1, -1, 1], [1, -1, 1], [1, 1, 1], [-1, 1, 1]]], [5, [[1, -1, -1], [-1, -1, -1], [-1, 1, -1], [1, 1, -1]]]]) { void f; me.quad(l.map((v) => at(...v)), col); }
    },
    /** a round bar along some points */
    tube(line, r, col, sides = 8) {
      for (let i = 0; i + 1 < line.length; i++) {
        a.set(...line[i]); b.set(...line[i + 1]); e.copy(b).sub(a).normalize(); q.setFromUnitVectors(up, e); const first = p.length / 3;
        for (let k = 0; k <= sides; k++) { const u = (k / sides) * Math.PI * 2; e.set(Math.cos(u), 0, Math.sin(u)).applyQuaternion(q); corner(a.x + e.x * r, a.y + e.y * r, a.z + e.z * r, e.x, e.y, e.z, col); corner(b.x + e.x * r, b.y + e.y * r, b.z + e.z * r, e.x, e.y, e.z, col); }
        for (let k = 0; k < sides; k++) { const o = first + k * 2; idx.push(o, o + 1, o + 2, o + 1, o + 3, o + 2); }
      }
    },
    geometry() { const g = new T.BufferGeometry(); g.setAttribute('position', new T.Float32BufferAttribute(p, 3)); g.setAttribute('normal', new T.Float32BufferAttribute(n, 3)); g.setAttribute('color', new T.Float32BufferAttribute(c, 3)); g.setIndex(idx); g.computeBoundingSphere(); return g; },
  };
  return me;
}
