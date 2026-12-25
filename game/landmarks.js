// The well-known places of Tashkent (Chorsu, Hotel Uzbekistan, the Temurids' museum ...): one file, one picture, one material for all of them.
// Drawn by pipeline/landmarks/. Their outlines to bump into are blocks of kind 9 in the tiles.
export function createLandmarks({ THREE, GLTFLoader, base, parent, uni, shadows, radius }) {
  const map = new THREE.TextureLoader().load(base + 'landmarks/landmarks.webp'); map.flipY = false; map.colorSpace = THREE.SRGBColorSpace; map.anisotropy = 8;
  // the picture's alpha says how much is glass: it mirrors the sky by day and shines at night
  const mat = new THREE.MeshStandardMaterial({ map, vertexColors: true, roughness: 0.82, metalness: 0 });
  mat.onBeforeCompile = (s) => {
    s.uniforms.night = uni.night;
    s.fragmentShader = s.fragmentShader.replace('#include <common>', '#include <common>\nuniform float night; float gGlass;')
      .replace('#include <map_fragment>', 'vec4 lmT = texture2D(map, vMapUv); gGlass = clamp((1. - lmT.a) * 2., 0., 1.); diffuseColor.rgb *= lmT.rgb;')
      .replace('#include <roughnessmap_fragment>', 'float roughnessFactor = mix(roughness, .16, gGlass);')
      .replace('#include <emissivemap_fragment>', '#include <emissivemap_fragment>\ntotalEmissiveRadiance += (1. - night) * diffuseColor.rgb * .07 + night * (diffuseColor.rgb * vec3(1., .82, .6) * .17 + vec3(1., .66, .3) * smoothstep(.55, .9, gGlass) * .7);');
  };
  mat.customProgramCacheKey = () => 'landmarks';
  /** How high a building is over every square of 1.5 m of its ground (Dome in shared/src/city.rs): its outlines to bump into are only the walls at the street. Made when somebody flies there for the first time */
  function relief(l) {
    const g = l.m.geometry, P = g.attributes.position, I = g.index, n = I ? I.count : P.count, p = new Float32Array(P.count * 3), v = new THREE.Vector3(), C = 1.5; let x0 = 1e9, z0 = 1e9, x1 = -1e9, z1 = -1e9;
    for (let i = 0; i < P.count; i++) { v.fromBufferAttribute(P, i).applyMatrix4(l.m.matrixWorld); v.toArray(p, i * 3); if (v.x < x0) x0 = v.x; if (v.x > x1) x1 = v.x; if (v.z < z0) z0 = v.z; if (v.z > z1) z1 = v.z; }
    const w = Math.floor((x1 - x0) / C) + 1, h = Math.floor((z1 - z0) / C) + 1, tops = new Float32Array(w * h);
    for (let k = 0; k < n; k += 3) { const [a, b, c] = [0, 1, 2].map((q) => (I ? I.getX(k + q) : k + q) * 3); if (Math.max(p[a + 1], p[b + 1], p[c + 1]) < 3) continue; const len = (i, j) => Math.hypot(p[i] - p[j], p[i + 2] - p[j + 2]), m = Math.max(1, Math.ceil(Math.max(len(a, b), len(b, c), len(c, a)) / 0.9));
      for (let i = 0; i <= m; i++) for (let j = 0; j <= m - i; j++) { const u = i / m, t = j / m, s = 1 - u - t, o = Math.floor((p[a + 2] * s + p[b + 2] * u + p[c + 2] * t - z0) / C) * w + Math.floor((p[a] * s + p[b] * u + p[c] * t - x0) / C), y = p[a + 1] * s + p[b + 1] * u + p[c + 1] * t; if (y > tops[o]) tops[o] = y; } }
    return { x0, z0, w, h, tops };
  }
  const list = []; let asked = false, gone = false;
  function load() {
    asked = true;
    new GLTFLoader().load(base + 'landmarks/landmarks.glb', ({ scene }) => {
      if (gone) return; scene.updateMatrixWorld(true);
      for (const m of [...scene.children]) { m.material = mat; m.castShadow = m.receiveShadow = shadows; m.matrixAutoUpdate = false; m.visible = false; m.geometry.computeBoundingSphere(); parent.add(m); m.updateMatrixWorld(true); list.push({ m, c: m.geometry.boundingSphere.center.clone().applyMatrix4(m.matrixWorld), r: m.geometry.boundingSphere.radius }); }
    }, undefined, () => { console.warn('landmarks did not load'); });
  }
  return {
    list, material: mat,
    topAt(x, z) { let top = 0; for (const l of list) { if (Math.abs(x - l.c.x) > l.r || Math.abs(z - l.c.z) > l.r) continue; const d = l.relief ||= relief(l), i = Math.floor((x - d.x0) / 1.5), j = Math.floor((z - d.z0) / 1.5); if (i >= 0 && j >= 0 && i < d.w && j < d.h) top = Math.max(top, d.tops[j * d.w + i]); } return top; },
    update(x, z) { if (!asked && GLTFLoader) load(); for (const l of list) l.m.visible = Math.hypot(l.c.x - x, l.c.z - z) - l.r < radius; }, // further away the haze hides everything
    dispose() { gone = true; for (const { m } of list) { parent.remove(m); m.geometry.dispose(); } mat.dispose(); map.dispose(); },
  };
}
