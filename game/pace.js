// Keeps the game smooth: measures how long the graphics card and the frames take, and trades picture size for speed, both ways.
// Size changes first (the menus stay sharp, they are not part of the 3D picture); extras are switched off only when that is not enough.

/** What the browser draws with: { name, soft: no graphics card in use, weak: built into the processor or a phone } */
export function gpuInfo(gl) {
  const e = gl.getExtension('WEBGL_debug_renderer_info'), name = String(gl.getParameter(e ? e.UNMASKED_RENDERER_WEBGL : gl.RENDERER));
  return { name, soft: /swiftshader|llvmpipe|software|basic render/i.test(name), weak: /intel(?!.*\barc\b)|mali|adreno|powervr|videocore|radeon(\(tm\))? (vega \d+ )?graphics/i.test(name) };
}

// The timer also counts the time the card waits for the page to send its work. So a long time is the card's fault only when it is clearly longer
// than the sending, and a smaller picture has to make it shorter: if it does not, the old size comes back and stays for a while.
/** apply({ ratio, stage }): ratio = pixels per screen point, stage 0 full picture, 1 edges smoothed from 2 samples instead of 4 (a card short of memory gains most), 2 also without contact shadows, 3 also without shadows of far things */
export function createPace({ gl, start, low, high, apply, target = 1000 / 60 }) {
  const ext = gl.getExtension('EXT_disjoint_timer_query_webgl2'), queries = [], me = { ratio: start, stage: 0, gpu: 0, frame: 0, send: 0, begin, end, tick, log: [] };
  let n = 0, open = null, times = [], gpus = [], rest = 30, ceiling = high, fine = low + (high - low) * 0.4, ceilT = 0, span = 0, easy = 0, hard = 0, sends = [], sent = 0, trial = null, hold = 0, wait = 12;
  function begin() { sent = performance.now(); if (!ext || open || queries.length > 3 || n % 4) return; open = gl.createQuery(); gl.beginQuery(ext.TIME_ELAPSED_EXT, open); }
  function end() { sends.push(performance.now() - sent); if (!open) return; gl.endQuery(ext.TIME_ELAPSED_EXT); queries.push(open); open = null; }
  function collect() {
    if (!queries.length || !gl.getQueryParameter(queries[0], gl.QUERY_RESULT_AVAILABLE)) return; const q = queries.shift();
    if (!gl.getParameter(ext.GPU_DISJOINT_EXT)) { const ms = gl.getQueryParameter(q, gl.QUERY_RESULT) / 1e6; if (ms > 0 && ms < 1000) gpus.push(ms); } gl.deleteQuery(q);
  }
  const mid = (a) => [...a].sort((x, y) => x - y)[a.length >> 1];
  function set(ratio, stage = me.stage) { ratio = Math.min(ceiling, Math.max(low, ratio)); if (Math.abs(ratio - me.ratio) < 0.03 && stage === me.stage) return; me.ratio = ratio; me.stage = stage; me.log.push([Math.round(performance.now()), +ratio.toFixed(2), stage]); if (me.log.length > 40) me.log.shift(); apply(me); rest = 20; span = 0; times = []; gpus = []; sends = []; easy = hard = 0; }
  /** once per frame with the time since the last one in ms */
  function tick(raw) {
    n++; collect(); if (raw > 1500 || raw <= 0) return; if (rest > 0) { rest -= raw > 80 ? 6 : 1; gpus = []; sends = []; return; } times.push(raw); span += raw; if (times.length < 45 && (span < 2500 || times.length < 5)) return; span = 0;
    const f = (me.frame = mid(times)), g = (me.gpu = gpus.length > 3 ? mid(gpus) : 0), c = (me.send = sends.length ? mid(sends) : 0); times = []; gpus = []; sends = []; if (hold > 0) hold--; if (ceilT > 0 && --ceilT === 0) ceiling = high;
    const slow = f > target * 1.25, load = g || f; // with a timer we know whose fault a slow frame is; without one the frame time has to do
    if (trial && g) { const [was, ratio, stage] = trial; trial = null; if (g > target * 0.84 && g > was * 0.93) { hold = wait; wait = Math.min(120, wait * 2); ceiling = Math.max(ceiling, ratio); set(ratio, stage); return; } wait = 12; }
    if (g ? g > target * 0.84 && g > c * 1.25 + 1 && !hold : slow) { easy = 0; if (++hard < 2 && load < target * 1.6) return;
      if (g) trial = [g, me.ratio, me.stage];
      if (me.ratio > low + 0.02) { ceiling = Math.max(low, me.ratio * 0.96); ceilT = g ? 40 : 200; const r = me.ratio * Math.max(0.72, Math.min(0.94, Math.sqrt((target * 0.68) / load))); set(r, r < fine ? Math.max(1, me.stage) : me.stage); } else if (me.stage < 3) set(me.ratio, me.stage + 1); else trial = null;
    } else { hard = 0; const idle = g && g < target * 0.84 && g < c * 1.15 + 0.5, room = g ? g < target * 0.55 || idle : f < target * 1.08; if (!room || (slow && !idle)) { easy = 0; return; } if (++easy < (g ? 4 : 10)) return; easy = 0; if (g && (me.stage > 1 || (me.stage && me.ratio > ceiling - 0.03))) set(me.ratio, me.stage - 1); else set(me.ratio * (g ? 1.12 : 1.06)); }
  }
  return me;
}
