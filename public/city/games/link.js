// A line between tabs of one browser, for building game modes without the real service: open the game twice with ?sinov.
// The real line comes from multiplayer/ as game.online and has the same shape.
export function createTabLink({ self }) { // self(): { id, name } of this player, or null while unknown
  const bus = new BroadcastChannel('toshkent-games'), players = new Map(), seen = new Map(); let h = null, tag = null, told = '', timer = 0;
  const hello = () => { const me = self(); if (!me) return; bus.postMessage({ k: 'here', from: me.id, name: me.name, tag }); for (const [id, t] of seen) if (performance.now() - t > 7000) gone(id); };
  const gone = (id) => { if (!players.delete(id)) return; seen.delete(id); h?.left(id); };
  bus.onmessage = ({ data: d }) => {
    const me = self(); if (!me || d.from === me.id) return; if (d.k === 'bye') return gone(d.from); if (d.k === 'data') { if (d.to.includes(me.id)) h?.message(d.from, d.d); return; }
    const fresh = !players.has(d.from); players.set(d.from, { id: d.from, name: d.name, tag: d.tag }); seen.set(d.from, performance.now()); if (fresh) hello(); h?.tags();
  };
  timer = setInterval(hello, 1000); addEventListener('pagehide', () => self() && bus.postMessage({ k: 'bye', from: self().id }));
  return { get me() { return self(); }, players, now: () => Date.now(), send(to, d) { if (to.length) bus.postMessage({ k: 'data', from: self().id, to, d }); }, tag(v) { const s = JSON.stringify(v); if (s === told) return; told = s; tag = v; hello(); }, listen(x) { h = x; hello(); }, close() { clearInterval(timer); bus.close(); } };
}
