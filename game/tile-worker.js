// Fetches map tiles and turns them into numbers away from the page's own thread, so driving into a new quarter costs no frame.
import { Matrix4, Quaternion, Vector2, Vector3, Color, ShapeUtils } from 'three';
import { createTiles, buffers } from './tiles.js';

let make = null;
onmessage = async ({ data: { setup, id, job } }) => {
  if (setup) {
    make = createTiles({ T: { Matrix4, Quaternion, Vector2, Vector3, Color, ShapeUtils }, ...setup, canvas(n, draw) { const c = new OffscreenCanvas(n, n); draw(c.getContext('2d', { willReadFrequently: true }), n); return c; } });
    return;
  }
  try {
    let done;
    if (job.near) done = make.dress(job.near, job.fronts);
    else { const r = await fetch(job.url); if (!r.ok) throw new Error(r.status); const g = make.build(job, await r.json()); let s; do s = g.next(); while (!s.done); done = s.value; }
    postMessage({ id, done }, buffers(done));
  } catch (e) { postMessage({ id, error: String(e?.message || e) }); }
};
