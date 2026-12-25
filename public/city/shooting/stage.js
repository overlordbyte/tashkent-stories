// What both modes change in the city around them, and the closer small map with the houses on it.
export function createStage({ game }) {
  const kids = game.crowd?.kids, count = kids?.count; if (kids) kids.count = 0; game.vibe?.rain?.(0); // dry, so that everybody sees equally far
  const m = game.missions, was = m && [m.drawMini, m.drawMap], marks = game.markers.splice(0); if (m) m.drawMini = m.drawMap = undefined; // the way to the next mission waits, too
  const hero = game.hero, before = hero?.steady; if (hero) hero.steady = true; // a sprint into a wall or a safe neither hurts nor knocks down
  return { dispose() { if (hero) hero.steady = before; if (kids) kids.count = count; if (m) [m.drawMini, m.drawMap] = was; game.markers.push(...marks); } };
}

/** A plan of the ground: `solid(x, z)` is asked once for every cell of `size` metres. With `from` ([x, z] places on open ground) whatever cannot be reached from there, the inside of the houses, is solid too. */
export function createPlan({ x0, z0, x1, z1, size, solid, from = null, alpha = 1 }) {
  const c = document.createElement('canvas'), w = (c.width = Math.ceil((x1 - x0) / size)), h = (c.height = Math.ceil((z1 - z0) / size)), g = c.getContext('2d'), d = g.createImageData(w, h);
  const full = new Uint8Array(w * h); for (let j = 0, k = 0; j < h; j++) for (let i = 0; i < w; i++, k++) full[k] = solid(x0 + (i + 0.5) * size, z0 + (j + 0.5) * size) ? 1 : 0;
  if (from) { const seen = new Uint8Array(w * h), todo = from.map(([x, z]) => Math.floor((z - z0) / size) * w + Math.floor((x - x0) / size)).filter((k) => k >= 0 && k < w * h); while (todo.length) { const k = todo.pop(); if (seen[k] || full[k]) continue; seen[k] = 1; const i = k % w; if (i) todo.push(k - 1); if (i < w - 1) todo.push(k + 1); if (k >= w) todo.push(k - w); if (k < w * (h - 1)) todo.push(k + w); } for (let k = 0; k < full.length; k++) full[k] = seen[k] ? 0 : 1; }
  for (let k = 0; k < full.length; k++) d.data.set(full[k] ? [112, 124, 144, 255] : [38, 44, 54, 255], k * 4);
  g.putImageData(d, 0, 0);
  return { draw(q, X, Y) { q.save(); q.globalAlpha = alpha; if (alpha === 1) { q.fillStyle = '#1b2129'; q.fillRect(X(x0 - 900), Y(z0 - 900), X(1800) - X(0), Y(1800) - Y(0)); } q.drawImage(c, X(x0), Y(z0), X(x0 + w * size) - X(x0), Y(z0 + h * size) - Y(z0)); q.restore(); } };
}
