// The ground of a match: models, cover one can hide behind or jump onto, and the edge of the round maps.
export async function loadProps({ THREE: T, GLTFLoader, base }) { // one file, shared by all matches
  const g = await new GLTFLoader().loadAsync(base + 'props.glb'), by = new Map(); for (const o of [...g.scene.children]) { o.traverse((q) => { if (q.isMesh) { q.castShadow = true; q.receiveShadow = true; } }); by.set(o.name, o); }
  return { get: (n) => by.get(n)?.clone(true) || new T.Group(), source: (n) => by.get(n) };
}
const KIND = { quti: [[0.7, 0.7, 1.3]], quti2: [[0.72, 0.72, 2.3]], beton: [[1.3, 0.28, 0.95]], bochka: [[0.65, 0.35, 0.92]], seyf: [[0.65, 0.5, 1.5]] }; // half width, half depth, height

/** Puts solid things into city.collide and city.heightAt, so that people, bullets and cameras all meet them. Undone by dispose(). */
export function createPlace({ THREE: T, scene, city, props, box = null }) {
  const group = new T.Group(), solid = [], cells = new Map(), collide = city.collide, heightAt = city.heightAt, own = Object.getOwnPropertyNames(city).includes('collide'), S = 4, key = (x, z) => Math.floor(x / S) * 100003 + Math.floor(z / S); scene.add(group);
  function add(kind, x, z, rot = 0) {
    for (const [w, d, h] of KIND[kind]) { const y = heightAt(x, z, 1) || 0, o = { x, z, y, w, d, top: y + h, s: Math.sin(rot), c: Math.cos(rot) }, r = Math.hypot(w, d) + 1.2; solid.push(o); for (let a = Math.floor((x - r) / S); a <= Math.floor((x + r) / S); a++) for (let b = Math.floor((z - r) / S); b <= Math.floor((z + r) / S); b++) { const k = a * 100003 + b; if (!cells.has(k)) cells.set(k, []); cells.get(k).push(o); } }
  }
  // cover of one kind and one material is one draw call
  function build(list) { const by = new Map(); for (const [kind, x, z, rot] of list) { add(kind, x, z, rot); if (!by.has(kind)) by.set(kind, []); by.get(kind).push([x, z, rot]); }
    const M = new T.Matrix4(), R = new T.Matrix4(); for (const [kind, at] of by) { const src = props.source(kind); if (!src) continue; src.updateMatrixWorld(true); src.traverse((q) => { if (!q.isMesh) return; const m = new T.InstancedMesh(q.geometry, q.material, at.length); at.forEach(([x, z, rot], i) => { M.makeRotationY(rot).setPosition(x, heightAt(x, z, 1) || 0, z); R.copy(src.matrixWorld).invert().premultiply(M).multiply(q.matrixWorld); m.setMatrixAt(i, R); }); m.castShadow = m.receiveShadow = true; m.computeBoundingSphere(); group.add(m); }); } }
  city.collide = (x, z, r, y = 0) => {
    let hit = collide(x, z, r, y), X = hit ? hit.x : x, Z = hit ? hit.z : z; const L = cells.get(key(X, Z));
    if (L) for (const o of L) { if (o.top < y + 0.3 || y < o.y - 3) continue; const dx = X - o.x, dz = Z - o.z, a = dx * o.c - dz * o.s, b = dx * o.s + dz * o.c, qa = Math.max(-o.w, Math.min(o.w, a)), qb = Math.max(-o.d, Math.min(o.d, b)); let na = a - qa, nb = b - qb, d = Math.hypot(na, nb), out; if (d >= r) continue;
      if (d > 1e-6) { na /= d; nb /= d; out = r - d; } else { const ea = o.w - Math.abs(a), eb = o.d - Math.abs(b); if (ea < eb) { na = Math.sign(a) || 1; nb = 0; out = ea + r; } else { na = 0; nb = Math.sign(b) || 1; out = eb + r; } } // inside: the shortest way out
      const nx = na * o.c + nb * o.s, nz = -na * o.s + nb * o.c; X += nx * out; Z += nz * out; hit = { x: X, z: Z, nx, nz }; }
    if (box && y < 60) { const [x0, z0, x1, z1] = box; if (X < x0 + r) { X = x0 + r; hit = { x: X, z: Z, nx: 1, nz: 0 }; } else if (X > x1 - r) { X = x1 - r; hit = { x: X, z: Z, nx: -1, nz: 0 }; } if (Z < z0 + r) { Z = z0 + r; hit = { x: X, z: Z, nx: 0, nz: 1 }; } else if (Z > z1 - r) { Z = z1 - r; hit = { x: X, z: Z, nx: 0, nz: -1 }; } }
    return hit; };
  city.heightAt = (x, z, y = 1e9) => { let h = heightAt(x, z, y); const L = cells.get(key(x, z)); if (L && y < 1e8) for (const o of L) { if (o.top <= h || o.top > y + 0.35) continue; const dx = x - o.x, dz = z - o.z; if (Math.abs(dx * o.c - dz * o.s) < o.w && Math.abs(dx * o.s + dz * o.c) < o.d) h = o.top; } return h; };

  // the edge: a fence of light that shows when one comes close
  let fence = null; if (box) { const [x0, z0, x1, z1] = box, H = 3.2, P = []; for (const [a, b, c, d] of [[x0, z0, x1, z0], [x1, z0, x1, z1], [x1, z1, x0, z1], [x0, z1, x0, z0]]) P.push(a, 0, b, c, 0, d, c, H, d, a, 0, b, c, H, d, a, H, b);
    const geo = new T.BufferGeometry(); geo.setAttribute('position', new T.Float32BufferAttribute(P, 3)); fence = new T.Mesh(geo, new T.ShaderMaterial({ transparent: true, depthWrite: false, side: T.DoubleSide, uniforms: { eye: { value: new T.Vector3() } }, vertexShader: 'varying vec3 w;void main(){w=position;gl_Position=projectionMatrix*viewMatrix*vec4(position,1.);}', fragmentShader: 'uniform vec3 eye;varying vec3 w;void main(){float d=distance(eye.xz,w.xz),k=smoothstep(16.,3.,d);float s=step(.5,fract((w.x+w.z+w.y)*.55));gl_FragColor=vec4(1.,.36,.2,k*(.12+.3*s)*(1.-w.y/3.4));}' })); fence.frustumCulled = false; fence.renderOrder = 12; group.add(fence); }
  return { group, add, build, step(eye) { if (fence) fence.material.uniforms.eye.value.copy(eye); },
    dispose() { city.collide = collide; city.heightAt = heightAt; scene.remove(group); group.traverse((q) => { if (q.isInstancedMesh) q.dispose(); }); fence?.geometry.dispose(); fence?.material.dispose(); } };
}

/** The wall of the closing zone: a tall ring of light. */
export function createRing({ THREE: T, scene, color = '#4fd2ff' }) {
  const m = new T.Mesh(new T.CylinderGeometry(1, 1, 1, 128, 1, true).translate(0, 0.5, 0), new T.ShaderMaterial({ transparent: true, depthWrite: false, side: T.DoubleSide, uniforms: { c: { value: new T.Color(color) }, r: { value: 1 }, t: { value: 0 } }, vertexShader: 'varying vec3 w;varying vec2 u;void main(){u=uv;vec4 p=modelMatrix*vec4(position,1.);w=p.xyz;gl_Position=projectionMatrix*viewMatrix*p;}', fragmentShader: 'uniform vec3 c;uniform float r,t;varying vec3 w;varying vec2 u;void main(){float h=clamp(w.y/90.,0.,1.),a=u.x*6.2832*r;float s=.5+.5*sin(a*.7+w.y*.5-t*2.),q=smoothstep(.94,1.,sin(w.y*1.1+t*1.5));float k=(1.-h)*(1.-h)*(.2+.1*s+.16*q)+.35*smoothstep(2.5,0.,w.y);gl_FragColor=vec4(c,k);}' })); m.frustumCulled = false; m.renderOrder = 11; scene.add(m);
  return { set(x, z, r, dt) { m.visible = r > 0.05; m.position.set(x, 0, z); m.scale.set(r, 90, r); m.material.uniforms.r.value = r; m.material.uniforms.t.value += dt; }, dispose() { scene.remove(m); m.geometry.dispose(); m.material.dispose(); } };
}

/** A letter or sign that hangs over a place and shows through walls; its size on the screen stays about the same. */
export function createMark({ THREE: T, scene }, text, color) {
  const c = document.createElement('canvas'); c.width = c.height = 96; const g = c.getContext('2d'); g.translate(48, 48); g.rotate(Math.PI / 4); g.fillStyle = 'rgba(10,12,16,.62)'; g.strokeStyle = color; g.lineWidth = 5; g.beginPath(); g.roundRect(-29, -29, 58, 58, 8); g.fill(); g.stroke(); g.rotate(-Math.PI / 4); g.fillStyle = '#fff'; g.font = '600 40px "Oswald","Golos Text",sans-serif'; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillText(text, 0, 3);
  const map = new T.CanvasTexture(c); map.colorSpace = T.SRGBColorSpace; const s = new T.Sprite(new T.SpriteMaterial({ map, transparent: true, depthTest: false, depthWrite: false, toneMapped: false })); s.renderOrder = 20; scene.add(s);
  return { sprite: s, at(x, y, z, camera) { s.position.set(x, y, z); const d = s.position.distanceTo(camera.position); s.scale.setScalar(Math.max(0.4, d * 0.045)); s.material.opacity = Math.min(0.92, Math.max(0.25, (d - 3) / 12)); }, show(v) { s.visible = v; }, dispose() { scene.remove(s); map.dispose(); s.material.dispose(); } };
}
