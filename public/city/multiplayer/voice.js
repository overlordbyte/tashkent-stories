// Voice between players: friends of my room hear me anywhere, others only close by. The microphone is off until the player turns it on.
// Becomes game.voiceChat. The sound goes straight from browser to browser (peers.js), never through the server.
const NEAR = 40, HEAR = 3; // metres: silent beyond, full volume within
const LOUD = 0.02; // level from which somebody counts as speaking

export function createVoice({ game, peers, online, place, together }) { // place(id): { x, z } or null
  const from = new Map(), hooks = new Set(), KEY = 'tg-ovoz'; // id -> sound chain
  let saved = {}; try { saved = JSON.parse(localStorage.getItem(KEY)) || {}; } catch { /* private window */ }
  let muted = new Set(saved.muted || []), nearby = saved.nearby !== false, volume = saved.volume ?? 1, stream = null, ctx = null, mine = null, asking = false, beat = 0;
  const save = () => { try { localStorage.setItem(KEY, JSON.stringify({ muted: [...muted], nearby, volume })); } catch { /* full or private */ } }, changed = () => { for (const f of hooks) try { f(); } catch (e) { console.warn('voice', e); } };
  const name = (id) => online.players.get(id)?.name, dist = (id) => { const p = place(id), me = game.player?.position; return p && me ? Math.hypot(p.x - me.x, p.z - me.z) : Infinity; };
  function friend(id) { const r = game.modes?.room; if (!r?.members.some((m) => m.id === id)) return false; const m = game.modes.match; if (!m) return true; const team = (i) => m.players.find((p) => p.id === i)?.team ?? null; return team(id) === team(online.me?.id); }
  const close = (id, r) => nearby && together(id) && dist(id) < r;
  const context = () => { ctx ??= new AudioContext({ latencyHint: 'interactive' }); if (ctx.state === 'suspended') ctx.resume().catch(() => {}); return ctx; };
  const meter = (node) => { const a = ctx.createAnalyser(); a.fftSize = 512; node.connect(a); const buf = new Float32Array(512); let last = -1e9; return () => { a.getFloatTimeDomainData(buf); let s = 0; for (const v of buf) s += v * v; const t = performance.now(); if (Math.sqrt(s / 512) > LOUD) last = t; return t - last < 350; }; };

  peers.hooks.stream = (id, s) => {
    drop(id); context(); const el = new Audio(); el.muted = true; el.srcObject = s; el.play().catch(() => {}); // without an element Chrome gives no sound to the graph
    const src = ctx.createMediaStreamSource(s), gain = ctx.createGain(), pan = ctx.createStereoPanner(); gain.gain.value = 0; src.connect(gain).connect(pan).connect(ctx.destination); from.set(id, { el, src, gain, pan, talks: meter(src), speaking: false });
  };
  const drop = (id) => { const f = from.get(id); if (!f) return; from.delete(id); f.src.disconnect(); f.pan.disconnect(); f.el.srcObject = null; }; peers.hooks.close = (id) => { drop(id); changed(); };

  async function on() {
    if (stream || asking) return !!stream; if (!peers.works || !navigator.mediaDevices?.getUserMedia) { game.say('Bu brauzerda yoki http manzilda mikrofon ishlamaydi', 4); return false; }
    asking = true; let s; try { s = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true } }); }
    catch (e) { game.say(e.name === 'NotAllowedError' ? 'Mikrofonga ruxsat berilmadi' : 'Mikrofon topilmadi', 4); return false; } finally { asking = false; }
    stream = s; const track = s.getAudioTracks()[0]; track.contentHint = 'speech'; track.onended = off; context(); const src = ctx.createMediaStreamSource(s); mine = { src, talks: meter(src), speaking: false };
    peers.speak(track, (id) => friend(id) || close(id, NEAR + 10)); online.mark('v', 1); changed(); return true;
  }
  function off() { if (!stream) return; for (const t of stream.getTracks()) { t.onended = null; t.stop(); } stream = null; mine?.src.disconnect(); mine = null; peers.speak(null, () => false); online.mark('v'); changed(); }

  const v = {
    /** Microphone. on() asks the browser for permission the first time; resolves true when it is on. */
    on, off, toggle: () => (stream ? (off(), Promise.resolve(false)) : on()), get live() { return !!stream; },
    speaking: (id) => (id === online.me?.id ? !!mine?.speaking : !!from.get(id)?.speaking), hasMic: (id) => !!online.players.get(id)?.tag?.v,
    muted: (id) => muted.has(name(id)), mute(id, yes = true) { const n = name(id); if (!n) return; if (yes) muted.add(n); else muted.delete(n); save(); changed(); },
    /** true: people close by hear me and I hear them; false: only friends of my room */
    get nearby() { return nearby; }, set nearby(b) { nearby = !!b; save(); changed(); }, get volume() { return volume; }, set volume(n) { volume = Math.min(1.5, Math.max(0, +n || 0)); save(); },
    /** Players I could hear now: [{ id, name, friend, speaking, muted, broken }]. broken: no direct line is possible between the two networks. */
    get people() { return [...online.players.values()].filter((p) => p.tag?.v && (friend(p.id) || close(p.id, NEAR))).map((p) => ({ id: p.id, name: p.name, friend: friend(p.id), speaking: v.speaking(p.id), muted: muted.has(p.name), broken: peers.failed(p.id) })); },
    onChange(f) { hooks.add(f); return () => hooks.delete(f); },
    // ---------- for multiplayer.js
    wants() { const s = new Set(); for (const p of online.players.values()) if ((stream || (p.tag?.v && !muted.has(p.name))) && (friend(p.id) || close(p.id, NEAR + 20))) s.add(p.id); return s; },
    step(dt) {
      if ((beat += dt) < 0.1) return; beat = 0; let news = false; const me = game.player?.position, yaw = game.look?.yaw ?? 0; if (!me) return;
      if (mine) { const t = mine.talks(); news ||= t !== mine.speaking; mine.speaking = t; }
      for (const [id, f] of from) {
        const pal = friend(id), d = dist(id), near = close(id, NEAR); let g = 0, side = 0; if (!muted.has(name(id))) { if (near) g = Math.min(1, (HEAR + 2) / (d + 2)) * Math.min(1, (NEAR - d) / 8); if (pal) g = Math.max(g, 0.85); }
        if (near && d > 1) { const p = place(id); side = ((p.z - me.z) * Math.sin(yaw) - (p.x - me.x) * Math.cos(yaw)) / d * Math.min(1, d / 6) * 0.7; } // the camera looks along (sin yaw, cos yaw); its right is (-cos, sin)
        f.gain.gain.setTargetAtTime(g * volume, ctx.currentTime, 0.08); f.pan.pan.setTargetAtTime(side, ctx.currentTime, 0.08); const t = g > 0 && f.talks(); news ||= t !== f.speaking; f.speaking = t; f.now = g;
      }
      if (news) changed();
    },
    close() { off(); for (const id of [...from.keys()]) drop(id); ctx?.close().catch(() => {}); }, get chains() { return from; },
  };
  return v;
}
