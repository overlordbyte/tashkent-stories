// The line to live/server.mjs. Finds the service, keeps reconnecting, and hands messages to `on`.
export async function findServer() { // null on a page without a server, such as the shared preview
  try {
    const r = await fetch(new URL('/api/live', document.baseURI)); if (!r.ok || !r.headers.get('content-type')?.includes('json')) return null;
    const { url, port } = await r.json(); if (url) return url;
    return Number.isInteger(port) ? `${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.hostname}:${port}` : null;
  } catch { return null; }
}

export function connect(url, on) {
  let ws = null, timer = 0, wait = 1000, ended = false;
  function open() {
    clearTimeout(timer); if (ended) return;
    let s; try { s = ws = new WebSocket(url); } catch (e) { console.warn('multiplayer', e.message); return; }
    s.onmessage = (e) => { if (s !== ws) return; const d = JSON.parse(e.data); if (d.t === 'hi') wait = 1000; on(d); };
    s.onclose = (e) => { if (s !== ws) return; ws = null; on({ t: 'off', full: e.code === 4003 }); if (ended) return; timer = setTimeout(open, (e.code === 4003 ? 20000 : wait) * (0.7 + Math.random() * 0.6)); wait = Math.min(15000, wait * 1.8); };
  }
  open();
  return {
    get open() { return ws?.readyState === 1; },
    send(d) { if (ws?.readyState === 1 && ws.bufferedAmount < 32768) ws.send(JSON.stringify(d)); },
    again() { const old = ws; ws = null; if (old) { on({ t: 'off' }); old.close(); } wait = 1000; open(); }, // after signing in or out: same line, new name
    stop() { ended = true; clearTimeout(timer); const old = ws; ws = null; old?.close(); },
  };
}
