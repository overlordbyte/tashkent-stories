// Runs inside Chrome for famous-view.mjs: shows single named buildings on a plain ground, from the front and from the side.
import * as THREE from 'three';
import { createLook, QUALITY } from '/game/look.js';
import { Buf } from '/game/tiles.js';
import { createFamous } from '/game/famous.js';

let kit = null;
async function ready() {
  const q = { ...QUALITY.medium, fac: 512, tex: 256, rooms: true }, noise = await new THREE.TextureLoader().loadAsync('/public/city/tex/noise.jpg'); noise.wrapS = noise.wrapT = THREE.RepeatWrapping;
  const uni = { night: { value: 0 }, time: { value: 0 }, wet: { value: 0 }, sunDir: { value: new THREE.Vector3(0.45, 0.7, 0.5).normalize() }, sunCol: { value: new THREE.Color(3, 2.9, 2.7) } };
  const look = createLook({ THREE, base: '/public/city/', q, noise, uni }); await look.ready;
  const letters = new THREE.MeshStandardMaterial({ map: await new THREE.TextureLoader().loadAsync('/public/city/tex/letters.webp'), vertexColors: true, roughness: 0.6, alphaTest: 0.36 }); letters.map.anisotropy = 4;
  const renderer = new THREE.WebGLRenderer({ antialias: true, preserveDrawingBuffer: true }); renderer.toneMapping = THREE.ACESFilmicToneMapping; renderer.toneMappingExposure = 0.75; renderer.shadowMap.enabled = true; document.body.append(renderer.domElement);
  const scene = new THREE.Scene(); scene.background = new THREE.Color('#a9c8ee'); scene.fog = new THREE.Fog('#a9c8ee', 900, 3000); const sun = new THREE.DirectionalLight('#fff4e2', 3.2); sun.castShadow = true; sun.shadow.mapSize.set(2048, 2048); sun.shadow.bias = -0.0006; sun.shadow.normalBias = 0.3; scene.add(sun, sun.target, new THREE.HemisphereLight('#cfe0ff', '#8c8472', 1.5));
  const ground = new THREE.Mesh(new THREE.CircleGeometry(1500, 32).rotateX(-Math.PI / 2), new THREE.MeshStandardMaterial({ color: '#8f8d86', roughness: 1 })); ground.receiveShadow = true; ground.position.y = -0.02; scene.add(ground);
  const col = {}, rgb = (h) => (col[h] ||= new THREE.Color(h).toArray().map((v) => Math.round(v * 255))), V2 = (r) => r.map((p) => new THREE.Vector2(p[0], p[1]));
  const cap = (buf, rings, y, c, layer) => { const tris = THREE.ShapeUtils.triangulateShape(V2(rings[0]), rings.slice(1).map(V2)), all = rings.flat(), o = buf.v; for (const p of all) buf.add(p[0], y, p[1], 0, 1, 0, c, 0, 0, layer); for (const [a, b, d] of tris) { const A = all[a], B = all[b], C = all[d]; (B[0] - A[0]) * (C[1] - A[1]) - (B[1] - A[1]) * (C[0] - A[0]) > 0 ? buf.tri(o + a, o + d, o + b) : buf.tri(o + a, o + b, o + d); } };
  return { look, letters, renderer, scene, sun, famous: createFamous({ rgb, cap }) };
}
/** d: a building; returns the picture (front, side) and its number of triangles */
window.show = async (d, w = 960, h = 420) => {
  kit ??= await ready(); const { look, letters, renderer, scene, sun, famous } = kit, a = new Buf(), b = new Buf(); famous.building(a, b, d, 1, () => {}); for (const s of d.shops || []) famous.sign(a, b, s.e || d.e, s);
  const make = (buf, mat, uv) => { const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(buf.p, 3)); g.setAttribute('normal', new THREE.BufferAttribute(new Int8Array(buf.n), 3, true)); g.setAttribute('color', new THREE.BufferAttribute(new Uint8Array(buf.c), 3, true)); if (uv) g.setAttribute('uv', new THREE.Float32BufferAttribute(buf.t.filter((_, i) => i % 3 < 2), 2)); else g.setAttribute('tuv', new THREE.Float32BufferAttribute(buf.t, 3)); g.setIndex(buf.i); const m = new THREE.Mesh(g, mat); m.castShadow = m.receiveShadow = true; return m; };
  const M = [make(a, look.walls)]; if (b.v) M.push(make(b, letters, true)); scene.add(...M); const box = new THREE.Box3().setFromObject(M[0]), c = box.getCenter(new THREE.Vector3()), s = box.getSize(new THREE.Vector3());
  const [ex, ez, tx, tz, L] = d.e, ox = tz, oz = -tx, cam = new THREE.PerspectiveCamera(38, w / 2 / h, 0.5, 4000); renderer.setSize(w, h); renderer.setScissorTest(true);
  const R = Math.max(s.x, s.z, s.y * 1.6), sd = new THREE.Vector3(ox * 0.8 - tx * 0.5, 0.75, oz * 0.8 - tz * 0.5).normalize(); sun.position.copy(c).addScaledVector(sd, R * 2); sun.target.position.copy(c); sun.target.updateMatrixWorld(); Object.assign(sun.shadow.camera, { left: -R, right: R, top: R, bottom: -R, near: 1, far: R * 5 }); sun.shadow.camera.updateProjectionMatrix();
  const D = Math.max(Math.min(L, 90) * 1.15, s.y * 1.7, 16); [[0, 1, 0.12], [0.75, 0.95, 0.42]].forEach(([u, v, up], i) => { const far = i ? Math.max(D, R * 0.95) : D; cam.position.set(ex + ox * far * v - tx * u * far, Math.max(1.8, s.y * up + (i ? R * 0.18 : 0)), ez + oz * far * v - tz * u * far); cam.lookAt(i ? c.x : ex, i ? s.y * 0.42 : Math.min(s.y * 0.48, 40), i ? c.z : ez); renderer.setViewport(i * w / 2, 0, w / 2, h); renderer.setScissor(i * w / 2, 0, w / 2, h); renderer.render(scene, cam); });
  scene.remove(...M); for (const m of M) m.geometry.dispose(); return { jpg: renderer.domElement.toDataURL('image/jpeg', 0.85), tris: (a.i.length + b.i.length) / 3 };
};

