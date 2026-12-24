// Direct lines between browsers (WebRTC) for what the server should not carry: voice, and data that changes many times a second.
// The server only introduces the two sides (online.send). Of each pair the lower id makes the offer.
const ICE = [{ urls: ['stun:stun.l.google.com:19302', 'stun:stun.cloudflare.com:3478'] }];
const MOST = 15, IDLE = 6000, ASK = 4000, TRY = 15000; // lines; ms unwanted before closing; between two requests; for a line to come up
const PAUSE = [3000, 10000, 40000, 120000]; // after failures: some networks never allow a direct line

export function createPeers({ online, ice = ICE }) {
  const peers = new Map(), pauses = new Map(), hooks = { open() {}, message() {}, stream() {}, close() {} }; let wanted = new Set(), stopped = typeof RTCPeerConnection !== 'function';
  const tell = (id, d) => online.send([id], { g: 'rtc', ...d }), now = () => performance.now();
  function make(id, n) {
    const pc = new RTCPeerConnection({ iceServers: ice, bundlePolicy: 'max-bundle' }), p = { id, n, pc, fast: null, sure: null, sender: null, track: null, up: false, used: now(), born: now(), waiting: [], out: [], timer: 0, bytes: 0 };
    // two channels: "fast" may lose messages (positions), "sure" may not
    const channel = (label, i, o) => { const c = pc.createDataChannel(label, { negotiated: true, id: i, ...o }); c.binaryType = 'arraybuffer'; c.onmessage = (e) => { p.bytes += e.data.byteLength ?? e.data.length; hooks.message(id, e.data, label); }; return c; };
    p.fast = channel('fast', 0, { ordered: false, maxRetransmits: 0 }); p.sure = channel('sure', 1, { ordered: true });
    p.sure.onopen = () => { p.up = true; pauses.delete(id); hooks.open(id); };
    pc.onicecandidate = (e) => { if (!e.candidate) return; p.out.push(e.candidate.toJSON()); p.timer ||= setTimeout(() => { p.timer = 0; while (p.out.length) tell(id, { k: 'ice', n, c: p.out.splice(0, 12) }); }, 120); };
    pc.ontrack = (e) => { p.stream = e.streams[0] || new MediaStream([e.track]); hooks.stream(id, p.stream); };
    pc.onconnectionstatechange = () => { if (pc.connectionState === 'failed') close(id, true); };
    peers.set(id, p); return p;
  }
  function close(id, failed = false, quiet = false) {
    const p = peers.get(id); if (!p) return; peers.delete(id); clearTimeout(p.timer); p.pc.onconnectionstatechange = null; p.pc.close(); if (!quiet) tell(id, { k: 'bye', n: p.n });
    if (failed && !p.up) { const k = pauses.get(id)?.times ?? 0; pauses.set(id, { times: k + 1, until: now() + PAUSE[Math.min(k, PAUSE.length - 1)] }); } hooks.close(id);
  }
  async function offer(id) {
    const n = Math.random().toString(36).slice(2, 10), p = make(id, n), t = p.pc.addTransceiver('audio', { direction: 'sendrecv' }); p.sender = t.sender; aim(p);
    try { await p.pc.setLocalDescription(); tell(id, { k: 'offer', n, s: p.pc.localDescription.sdp }); } catch (e) { console.warn('peers offer', e.message); close(id, true); }
  }
  async function described(p, type, sdp) { await p.pc.setRemoteDescription({ type, sdp }); for (const c of p.waiting.splice(0)) p.pc.addIceCandidate(c).catch(() => {}); }
  async function message(from, d) {
    if (d?.g !== 'rtc' || stopped) return; const p = peers.get(from), first = online.me && online.me.id < from;
    try {
      if (d.k === 'ask') { if (first) { if (p) p.used = now(); else if (peers.size < MOST && !resting(from)) offer(from); } }
      else if (d.k === 'offer' && !first && typeof d.s === 'string') {
        if (p) close(from, false, true); if (peers.size >= MOST) return; const q = make(from, d.n); await described(q, 'offer', d.s); const t = q.pc.getTransceivers()[0]; t.direction = 'sendrecv'; q.sender = t.sender; aim(q);
        await q.pc.setLocalDescription(); tell(from, { k: 'answer', n: d.n, s: q.pc.localDescription.sdp });
      } else if (!p || p.n !== d.n) return;
      else if (d.k === 'answer') await described(p, 'answer', d.s);
      else if (d.k === 'ice' && Array.isArray(d.c)) { for (const c of d.c) if (p.pc.remoteDescription) p.pc.addIceCandidate(c).catch(() => {}); else p.waiting.push(c); }
      else if (d.k === 'bye') close(from, false, true);
    } catch (e) { console.warn('peers', d.k, e.message); close(from, true); }
  }
  const resting = (id) => (pauses.get(id)?.until ?? 0) > now();
  let mic = null, may = () => false; // the microphone's track, and who may hear it
  function aim(p) { const t = mic && may(p.id) ? mic : null; if (p.sender && p.track !== t) { p.track = t; p.sender.replaceTrack(t).catch(() => {}); } }
  const asked = new Map(), off = online.listen({ message, left: (id) => { close(id, false, true); pauses.delete(id); asked.delete(id); } });
  return {
    hooks, get works() { return !stopped; },
    /** Every half second or so: ids of the players I want a direct line to. */
    want(ids) {
      wanted = ids; const t = now(); if (stopped || !online.me) return;
      for (const id of ids) {
        const p = peers.get(id), first = online.me.id < id; if (p) p.used = t; if (!online.players.has(id)) continue;
        if (first) { if (!p && peers.size < MOST && !resting(id)) offer(id); } else if (t - (asked.get(id) ?? -1e9) > ASK) { asked.set(id, t); tell(id, { k: 'ask' }); } // also keeps a line the other side does not need itself
      }
      for (const p of [...peers.values()]) { if (!p.up && t - p.born > TRY) close(p.id, true); else if (t - p.used > IDLE) close(p.id); else aim(p); }
    },
    speak(track, allowed) { mic = track; may = allowed; for (const p of peers.values()) aim(p); },
    up: (id) => !!peers.get(id)?.up, failed: (id) => (pauses.get(id)?.times ?? 0) > 1, get ids() { return [...peers.values()].filter((p) => p.up).map((p) => p.id); },
    /** false when there is no line or it is behind; then the caller drops or takes the server */
    send(id, data, sure = false) { const p = peers.get(id), c = p && (sure ? p.sure : p.fast); if (c?.readyState !== 'open' || (!sure && c.bufferedAmount > 32768)) return false; c.send(data); return true; },
    close() { stopped = true; off(); for (const id of [...peers.keys()]) close(id, false, true); },
  };
}
