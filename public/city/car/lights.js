// One headlight beam and one fire light for the whole scene, lent to whichever vehicle needs it closest to the camera.
// More lights would make every material in the city heavier; adding or hiding lights would recompile shaders.
const rigs = new WeakMap();
export function lightRig(THREE, scene) {
  let r = rigs.get(scene); if (r) return r;
  const beam = new THREE.SpotLight('#fff0d2', 0, 70, .5, .6, .5), fire = new THREE.PointLight('#ff7a22', 0, 14, 1.6), own = { beam: null, fire: null }, far = { beam: 0, fire: 0 }; scene.add(beam, beam.target, fire);
  const take = (k, me, on, d, light) => { if (own[k] === me) { if (on) { far[k] = d; return true; } own[k] = null; light.intensity = 0; return false; } if (!on || own[k] && d > far[k] - 3) return false; own[k] = me; far[k] = d; return true; };
  // Upright things catch far more of the beam than the road does, so whatever stands close in front (me.ahead: metres, set by traffic/plugin.js) turns the lamps down, as an eye would:
  // without it the vehicle ahead burns out to pure white with a halo.
  const MOST = 5.5, SAME = .197 /* keeps the light at 15 m as it was with a steeper falloff */; let shown = 0;
  r = {
    beam(me, on, d, object, from, to, power) { const had = own.beam === me; if (!take('beam', me, on, d, beam)) return; const want = Math.min(power * SAME, MOST * Math.sqrt(Math.max(1.2, me.ahead ?? 99))); shown = had ? shown + (want - shown) * .15 : want; beam.intensity = shown; beam.position.set(...from).applyMatrix4(object.matrixWorld); beam.target.position.set(...to).applyMatrix4(object.matrixWorld); },
    fire(me, level, d, at, up, t) { if (!take('fire', me, level > 0, d, fire)) return; fire.intensity = level * (13 + 7 * Math.sin(t * 27) * Math.sin(t * 41)); fire.position.copy(at); fire.position.y += up; },
    drop(me) { for (const [k, l] of [['beam', beam], ['fire', fire]]) if (own[k] === me) { own[k] = null; l.intensity = 0; } },
  }; rigs.set(scene, r); return r;
}
