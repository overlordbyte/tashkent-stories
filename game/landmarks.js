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
    update(x, z) { if (!asked && GLTFLoader) load(); for (const l of list) l.m.visible = Math.hypot(l.c.x - x, l.c.z - z) - l.r < radius; }, // further away the haze hides everything
    dispose() { gone = true; for (const { m } of list) { parent.remove(m); m.geometry.dispose(); } mat.dispose(); map.dispose(); },
  };
}
