// The line to the real-time service (live/). Finds it, keeps the line open, and hands messages to `on`.
export async function findServer() { // null on a page without a server, such as the shared preview
  try {
    const r = await fetch(new URL('/api/live', document.baseURI)); if (!r.ok || !r.headers.get('content-type')?.includes('json')) return null;
    const { url, port } = await r.json(), ws = location.protocol === 'https:' ? 'wss' : 'ws'; if (url) return url.startsWith('/') ? `${ws}://${location.host}${url}` : url;
    return Number.isInteger(port) ? `${ws}://${location.hostname}:${port}` : null;
  } catch { return null; }
}

// The service gives a ticket in its "hi": with it a new line belongs to the same player, so the others notice nothing.
// Where long connections are cut (Vercel), "hi" also says after how many ms to change to a fresh line.
const PATIENCE = 5000; // ms without a line before the player is told
const HELD = 100; // private messages kept while there is no line
export function connect(url, on) {
  let ws = null, next = null, ticket = null, timer = 0, change = 0, tell = 0, wait = 300, ended = false, held = [];
  const off = (full) => { clearTimeout(tell); tell = 0; held = []; on({ t: 'off', full }); };
  function open() {
    clearTimeout(timer); if (ended || next) return;
    let s, hi = false; try { s = next = new WebSocket(url + (ticket ? '?chipta=' + encodeURIComponent(ticket) : '')); } catch (e) { console.warn('multiplayer', e.message); return; }
    s.onmessage = (e) => {
      const d = JSON.parse(e.data);
      if (s === next && d.t === 'hi') { const old = ws; ws = s; next = null; hi = true; wait = 300; ticket = d.ticket || null; clearTimeout(tell); tell = 0; clearTimeout(change); if (d.renew) change = setTimeout(open, d.renew); if (old) setTimeout(() => old.close(), 3000); } // what is still on its way on the old line may arrive
      if (s === ws || (d.t === 'from' && !ended && ws)) on(d); if (hi && s === ws && d.t === 'hi') for (const m of held.splice(0)) s.send(m);
    };
    s.onclose = (e) => {
      const full = e.code === 4003; if (s === next) next = null; else if (s === ws) { ws = null; clearTimeout(change); } else return; if (ended) return;
      if (!ws) { if (full) off(true); else tell ||= setTimeout(() => off(false), PATIENCE); }
      if (e.code === 4004) { ticket = null; return; } // an account is needed: again() is called after the sign-in
      clearTimeout(timer); timer = setTimeout(open, (full ? 20000 : wait) * (0.7 + Math.random() * 0.6)); if (!hi) wait = Math.min(15000, Math.max(1000, wait * 1.8));
    };
  }
  open();
  return {
    get open() { return ws?.readyState === 1; },
    send(d) { if (ws?.readyState === 1 && ws.bufferedAmount < 32768) ws.send(JSON.stringify(d)); },
    /** Like send, but waits for the next line instead of dropping the message. */
    mail(d) { const s = JSON.stringify(d); if (ws?.readyState === 1) ws.send(s); else if (held.length < HELD) held.push(s); },
    again() { const old = [ws, next]; ws = next = ticket = null; clearTimeout(change); off(false); for (const s of old) s?.close(); wait = 300; open(); }, // after signing in or out: a new name
    stop() { ended = true; for (const t of [timer, change, tell]) clearTimeout(t); const old = [ws, next]; ws = next = null; for (const s of old) s?.close(); },
  };
}
