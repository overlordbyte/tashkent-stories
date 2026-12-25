// Nothing new may stop the picture. A thing that is about to be drawn for the first time (another type of car, a passer-by) needs a shader and pictures
// on the graphics card; done at the moment of drawing that stops the game for 0.1 to 0.4 s. Here it is kept back, usually for a few frames, until both are there.

/** what the shader depends on besides the material itself */
const kind = (o) => { const a = o.geometry?.attributes || {}; return `${a.color ? 'c' + a.color.itemSize : ''}${a.tangent ? 't' : ''}${a.uv1 ? 'u' : ''}${a.uv2 ? 'v' : ''}${a.normal ? 'n' : ''}${o.geometry?.morphAttributes?.position ? 'm' : ''}${o.isSkinnedMesh ? 's' : ''}${o.isInstancedMesh ? 'i' : ''}${o.instanceColor ? 'I' : ''}${o.isPoints ? 'p' : ''}`; };

export function createReady({ renderer, scene, camera, target, patience = 4000, budget = 3 }) {
  const known = new WeakMap(), waiting = new Map(), seen = new WeakMap(); // material -> kinds that were drawn; thing -> { mask, since, k, pictures }; thing -> what it looked like when it was known
  const { properties } = renderer, me = { step, waiting, shown: 0, late: 0 };
  const knows = (m, k) => known.get(m)?.has(k), learn = (m, k) => { let s = known.get(m); if (!s) known.set(m, (s = new Set())); s.add(k); };
  const pictures = (m) => { const l = []; for (const k in m) { const t = m[k]; if (t?.isTexture && t.version > 0 && t.image && !t.isRenderTargetTexture && properties.get(t).__version !== t.version) l.push(t); } return l; };
  const show = (o, w) => { o.layers.mask = w.mask; waiting.delete(o); learn(o.material, kind(o)); me.shown++; };

  /** before drawing. all: everything there now has been prepared by the loading screen */
  function step(all = false) {
    const now = performance.now(), fresh = [];
    scene.traverseVisible((o) => {
      const m = o.material; if (!m || m.length !== undefined || m.isShaderMaterial || waiting.has(o) || !o.layers.mask) return; // lists of materials and hand-written shaders are few and made during loading
      const g = o.geometry, s = seen.get(o); if (s && s.m === m && s.g === g && s.c === !!o.instanceColor) return; // most of the time: nothing about it is new
      const k = kind(o); if (knows(m, k)) { if (s) { s.m = m; s.g = g; s.c = !!o.instanceColor; } else seen.set(o, { m, g, c: !!o.instanceColor }); return; } if (all) learn(m, k); else fresh.push(o);
    });
    if (fresh.length) {
      const before = renderer.getRenderTarget(), group = { traverse: (f) => fresh.forEach(f), traverseVisible() {} };
      renderer.setRenderTarget(target()); try { renderer.compile(group, camera, scene); } catch (e) { console.warn('ready', e); } renderer.setRenderTarget(before);
      for (const o of fresh) { const p = pictures(o.material); if (!p.length && done(o)) learn(o.material, kind(o)); else { waiting.set(o, { mask: o.layers.mask, since: now, p }); o.layers.mask = 0; } }
    }
    if (!waiting.size) return;
    let sent = false;
    for (const [o, w] of waiting) {
      const late = now - w.since > patience; if (late) me.late++;
      while (!late && w.p.length && !(sent && performance.now() - now > budget)) { const t = w.p.pop(); if (properties.get(t).__version === t.version) continue; try { renderer.initTexture(t); } catch { /* sent when it is drawn */ } sent = true; }
      if (late || (!w.p.length && done(o))) show(o, w);
    }
  }
  function done(o) { const p = properties.get(o.material).currentProgram; return !p || p.isReady(); }
  return me;
}
