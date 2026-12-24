// Private messages, a common clock and a public note about each player ("tag"), for the games with friends and for voice.
// Becomes game.online; games/link.js has the same shape for tabs of one browser.
const EVERY = 600; // ms between two changes of my tag

export function createOnline({ self, line }) { // line(): the open line of net.js; self(): { id, name } or null
  const players = new Map(), handlers = new Set(); let off = Date.now() - performance.now(), best = Infinity, tag = null, marks = {}, told = '', toldT = -1e9, timer = 0, asks = [];
  const call = (f, ...a) => { for (const h of handlers) try { h[f]?.(...a); } catch (e) { console.warn('online', f, e); } };
  const ask = () => line()?.send({ t: 'time', k: performance.now() });
  function tell() { clearTimeout(timer); timer = 0; if (!self()) return; const v = tag || Object.keys(marks).length ? { ...tag, ...marks } : null, s = JSON.stringify(v); if (s === told) return; const left = toldT + EVERY - performance.now(); if (left > 0) { timer = setTimeout(tell, left); return; } told = s; toldT = performance.now(); line().send({ t: 'tag', v }); }
  const every = setInterval(() => { if (self()) { best *= 1.3; ask(); } }, 45000);
  return {
    players, get me() { return self(); }, now: () => Math.round(performance.now() + off), // ms of the server's clock, the same for everybody
    send(to, d) { if (to.length) line()?.mail({ t: 'to', to, d }); },
    tag(v) { tag = v; tell(); }, // of the room; marks are single facts beside it, such as v: the microphone is on
    mark(k, v) { if (v === undefined) delete marks[k]; else marks[k] = v; tell(); },
    /** { message(from, d), left(id), tags(), off(), me() }. Returns how to stop listening. */
    listen(h) { handlers.add(h); if (self()) h.me?.(); return () => handlers.delete(h); },
    // ---------- called by multiplayer.js
    hello(list, same) { const here = new Set(list.map((p) => p[0])); for (const id of [...players.keys()]) if (!here.has(id)) this.gone(id); for (const [id, name, t] of list) players.set(id, { id, name, tag: t ?? null }); told = tag || Object.keys(marks).length ? '' : 'null'; tell(); for (const t of asks) clearTimeout(t); asks = [0, 400, 1200, 3000].map((t) => setTimeout(ask, t)); if (!same) call('me'); call('tags'); },
    came(id, name) { if (!players.has(id)) players.set(id, { id, name, tag: null }); call('tags'); },
    gone(id) { if (players.delete(id)) call('left', id); },
    tagged(id, v) { const p = players.get(id); if (p) { p.tag = v; call('tags'); } },
    clock(d) { const t = performance.now(), trip = t - d.k; if (trip >= 0 && trip <= best) { best = trip; off = d.now + trip / 2 - t; } },
    message(from, d) { call('message', from, d); },
    lost() { for (const id of [...players.keys()]) this.gone(id); told = ''; call('off'); },
    close() { clearInterval(every); clearTimeout(timer); for (const t of asks) clearTimeout(t); },
  };
}
