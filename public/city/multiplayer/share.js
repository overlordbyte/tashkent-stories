// One city for everybody: each vehicle and walker is worked out by exactly one browser, the closest player's, and shown by the others.
// Everything carries a number (gid) and a count (epoch). Whoever takes something over raises the count and simply goes on with it;
// the higher count wins, with equal counts the lower player id. So nobody has to ask and wait: a car I hit is mine at that moment.
const RATE = 0.1, SLOW = 0.5; // s between two messages about something that moves, and about something that stands
const DELAY = 160, LOST = 1700, GONE = 4500; // ms: shown behind the newest news; silence after which the closest takes over; after which it goes
const SEE = 270, FAR = 60; // metres: what a neighbour is told about; a new thing appears at least this far from other players (a kind may say otherwise)
const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a)), lerp = (a, b, t) => a + (b - a) * t;

/** players(): Map id -> { x, z } of the players in my world; me(): my id. kinds are added with add(). */
export function createShare({ online, peers, me, players, position }) {
  const kinds = new Map(), relay = new Map(); let beat = 0, sweepT = 0, stats = { sent: 0, got: 0, claims: 0 };
  const now = () => performance.now(), dist = (p, q) => Math.hypot(p.x - q.x, p.z - q.z);
  const fresh = () => (Math.random() * 0xffffffff) >>> 0 || 1, newer = (e, f) => ((e - f + 0x18000) & 0xffff) - 0x8000; // counts run round at 65536
  /** Of all players, me included: is nobody closer to p? */
  const closest = (p, but = null) => { const d = dist(p, position()); for (const [id, q] of players()) if (id !== but && (dist(p, q) < d - 1 || (Math.abs(dist(p, q) - d) <= 1 && id < me()))) return false; return true; };

  // ---------- sending
  function put(id, buf) { if (peers.send(id, buf)) { stats.sent += buf.byteLength; return true; } return false; }
  function tell(k, ids, d) { for (const id of ids) if (!peers.send(id, JSON.stringify({ k, ...d }), true)) online.send([id], { g: 'share', d: { k, ...d } }); }
  const near = (p, see = SEE) => [...players()].filter(([, q]) => dist(p, q) < see + 40).map(([id]) => id);
  function state(kind, list, ox, oz) { const n = list.length, b = new ArrayBuffer(16 + n * (6 + kind.size)), v = new DataView(b); v.setUint8(0, kind.id); v.setUint8(1, n); v.setFloat64(2, now()); v.setInt16(10, Math.round(ox / 10)); v.setInt16(12, Math.round(oz / 10)); let at = 16; for (const o of list) { v.setUint32(at, o.gid); v.setUint16(at + 4, o.epoch); kind.write(v, at + 6, o, Math.round(ox / 10) * 10, Math.round(oz / 10) * 10); at += 6 + kind.size; } return b; }
  function send() {
    const t = now(), all = [...players()]; if (!all.length) return;
    for (const kind of kinds.values()) {
      const out = []; for (const o of kind.list()) { if (o.guest || o.gone === true || o.lone) continue; o.gid ||= fresh(); o.epoch ??= 1; const p = kind.at(o), still = Math.hypot(p.x - (o.toldX ?? 1e9), p.z - (o.toldZ ?? 1e9)) < 0.02 && kind.mark(o) === o.toldMark; if (still && t - o.told < SLOW * 1000) continue; o.now = t; out.push(o); }
      for (const [id, q] of all) {
        const list = out.filter((o) => dist(kind.at(o), q) < (kind.see || SEE)); if (!list.length) continue; const most = Math.floor(1100 / (6 + kind.size));
        if (peers.up(id)) { for (let i = 0; i < list.length; i += most) put(id, state(kind, list.slice(i, i + most), q.x, q.z)); }
        else if (t - (relay.get(id + ':' + kind.id) ?? 0) > 330) { relay.set(id + ':' + kind.id, t); list.sort((a, b) => dist(kind.at(a), q) - dist(kind.at(b), q)); online.send([id], { g: 'share', b: btoa(String.fromCharCode(...new Uint8Array(state(kind, list.slice(0, 16), q.x, q.z)))) }); } // no direct line: less, through the server
      }
      for (const o of out) { const p = kind.at(o); o.told = o.now; o.toldX = p.x; o.toldZ = p.z; o.toldMark = kind.mark(o); }
    }
  }

  // ---------- receiving
  function message(from, data) {
    if (!players().has(from)) return; if (typeof data === 'string') { let d; try { d = JSON.parse(data); } catch { return; } return event(from, d); }
    if (data.byteLength < 16) return; stats.got += data.byteLength; const v = new DataView(data), kind = kinds.get(v.getUint8(0)), n = v.getUint8(1), k = v.getFloat64(2), ox = v.getInt16(10) * 10, oz = v.getInt16(12) * 10; if (!kind || data.byteLength !== 16 + n * (6 + kind.size)) return;
    for (let i = 0, at = 16; i < n; i++, at += 6 + kind.size) take(kind, from, v.getUint32(at), v.getUint16(at + 4), k, kind.read(v, at + 6, ox, oz));
  }
  function take(kind, from, gid, epoch, k, s) {
    if (!s || kind.dead.get(gid) > now()) return; let o = kind.byId(gid); const t = now();
    if (o) { const e = newer(epoch, o.epoch), owner = o.guest || me(); if (from !== owner) { if (e < 0 || (e === 0 && from > owner)) return; hand(kind, o, from); } else if (e < 0) return; o.epoch = epoch; }
    else { if (dist(s, position()) > (kind.see || SEE) + 60) return; o = kind.make(s, from); if (!o) return; o.gid = gid; o.epoch = epoch; o.guest = from; o.buf = []; o.lag = Infinity; }
    if (o.buf.length && k <= o.buf.at(-1).k) return; o.lag = Math.min(o.lag + 1, t - k); o.heard = t; s.k = k; o.buf.push(s); if (o.buf.length > 12) o.buf.shift(); kind.news(o, s);
  }
  function hand(kind, o, to) { const mine = !o.guest; o.guest = to; o.buf = []; o.lag = Infinity; o.lostT = now(); if (mine) kind.lost?.(o); }
  function event(from, d) {
    if (d.k === 'gone' || d.k === 'left') { const kind = kinds.get(d.n); if (!kind || !Array.isArray(d.l)) return; for (const gid of d.l) { const o = kind.byId(gid); if (d.k === 'gone') { kind.dead.set(gid, now() + 5000); if (o && (o.guest === from || !o.guest)) kind.remove(o); } else if (o?.guest === from) o.heard = -1e9; } if (d.k === 'left') sweep(); return; }
    const kind = kinds.get(d.n), o = kind?.byId(d.id); if (o?.guest === from) kind.event?.(o, d);
  }
  const off = online.listen({ message(from, d) { if (d?.g !== 'share' || !players().has(from)) return; if (typeof d.b === 'string') { try { message(from, Uint8Array.from(atob(d.b), (c) => c.charCodeAt(0)).buffer); } catch { /* not ours */ } } else if (d.d) event(from, d.d); } });

  // ---------- who works it out
  function grab(kind, o) { if (!o.guest || now() - (o.lostT ?? -1e9) < 500) return false; o.epoch = (o.epoch + 1) & 0xffff; kind.claim(o); o.guest = null; o.told = 0; stats.claims++; return true; }
  function sweep() {
    const t = now(), here = position(), P = players();
    for (const kind of kinds.values()) { const see = kind.see || SEE;
      for (const [g, u] of kind.dead) if (u < t) kind.dead.delete(g);
      for (const o of [...kind.list()]) {
        if (!o.guest) continue; const p = kind.at(o), silent = t - o.heard, d = dist(p, here), owner = P.get(o.guest);
        if (d > see - 12 && silent > 600) { kind.remove(o); continue; } // too far away for its owner to tell me about it
        if (silent > LOST || !owner) { if (closest(p, o.guest) && d < see - 40) grab(kind, o); else if (silent > GONE || d > see + 80) kind.remove(o); continue; }
        if (d < dist(p, owner) * 0.75 - 4 && kind.ready(o) && closest(p, o.guest)) grab(kind, o); // much closer to me than to its owner
      }
      kind.tidy?.(P);
    }
  }
  /** Between two messages, a moment behind. f(a, b, u, on): from a to b by u, then on for `on` seconds. */
  function sample(o) { const t = now() - o.lag - DELAY, B = o.buf; if (!B?.length) return null; let i = B.length - 1; while (i > 0 && B[i].k > t) i--; const a = B[i], b = B[i + 1]; return b && dist(a, b) < 30 ? [a, b, clamp((t - a.k) / (b.k - a.k), 0, 1), 0] : [b || a, b || a, 0, b ? 0 : clamp((t - a.k) / 1000, 0, 0.35)]; }

  return {
    stats, sample, near, tell, message, closest, now: () => online.now(),
    add(kind) { kind.dead = new Map(); kinds.set(kind.id, kind); return kind; }, remove(kind) { kinds.delete(kind.id); }, grab,
    /** Something of mine is no longer here. taken: it does not exist any more; otherwise a neighbour may go on with it. */
    removed(kind, o, taken) { if (o.guest || !o.gid) return; const ids = near(kind.at(o), kind.see); if (ids.length) tell(taken ? 'gone' : 'left', ids, { n: kind.id, l: [o.gid] }); kind.dead.set(o.gid, now() + (taken ? 5000 : 800)); },
    /** A place where I may let something appear: closer to me than to anybody else, and not in front of them. */
    room(p, far = FAR) { const d = dist(p, position()); for (const [, q] of players()) { const e = dist(p, q); if (e < d || e < far) return false; } return true; },
    /** The page is being hidden: the neighbours go on with everything at once. */
    leave() { for (const kind of kinds.values()) { const l = kind.list().filter((o) => !o.guest && o.gid); const ids = [...players().keys()]; if (l.length && ids.length) tell('left', ids, { n: kind.id, l: l.map((o) => o.gid) }); } },
    step(dt) { if (!me()) return; if ((beat += dt) >= RATE) { beat = Math.min(beat - RATE, RATE); send(); } if ((sweepT += dt) > 0.4) { sweepT = 0; sweep(); } },
    close() { off(); },
  };
}

/** Street traffic (traffic/traffic.js). */
export function shareTraffic({ share, traffic, types, player, riders = () => null }) {
  const away = (v) => v.man && riders()?.get(v)?.c.car !== v; // a courier who left the scooter for a delivery
  const F = { rails: 1, lane: 2, stalled: 4, burning: 8, wrecked: 16, empty: 32, dwell: 64, brake: 128, left: 256, right: 512, riding: 1024, down: 2048, off: 4096 }, byGid = () => { const m = new Map(); for (const v of traffic.vehicles) if (v.gid) m.set(v.gid, v); return m; }; let map = new Map();
  const flags = (v) => (v.onRails ? F.rails : 0) | (v.onRails && v.path?.[0]?.lane ? F.lane : 0) | (v.stalled ? F.stalled : 0) | (v.burning ? F.burning : 0) | (v.wrecked ? F.wrecked : 0) | (v.empty ? F.empty : 0) | (v.dwell > 0 ? F.dwell : 0) | (v.accel < -0.7 ? F.brake : 0) | (v.blink < 0 ? F.left : 0) | (v.blink > 0 ? F.right : 0) | (v.riding ? F.riding : 0) | (v.down ? F.down : 0) | (away(v) ? F.off : 0);
  const kind = share.add({
    id: 1, size: 21, list: () => traffic.vehicles, at: (v) => v.position, mark: (v) => flags(v) * 256 + Math.round(v.health), byId(g) { let v = map.get(g); if (!v || v.gone) { map = byGid(); v = map.get(g); } return v; },
    write(d, i, v, ox, oz) { const c = parseInt(v.color.slice(1, 7), 16) || 0; d.setUint8(i, types.indexOf(v.type)); d.setUint8(i + 1, c >> 16); d.setUint16(i + 2, c & 0xffff); d.setInt16(i + 4, clamp((v.position.x - ox) * 80, -32767, 32767)); d.setInt16(i + 6, clamp((v.position.z - oz) * 80, -32767, 32767)); d.setInt16(i + 8, clamp(v.position.y * 100, -32767, 32767)); d.setInt16(i + 10, Math.round(wrap(v.heading) * 10000)); d.setInt16(i + 12, clamp(v.velocity.x * 200, -32767, 32767)); d.setInt16(i + 14, clamp(v.velocity.z * 200, -32767, 32767)); d.setUint16(i + 16, flags(v)); d.setUint8(i + 18, clamp(Math.ceil(v.health), 0, 100)); d.setUint8(i + 19, v.brand ?? 255); d.setUint8(i + 20, v.who?.n ?? 255); },
    read(d, i, ox, oz) { const type = types[d.getUint8(i)]; if (!type) return null; return { type, color: '#' + ((d.getUint8(i + 1) << 16) | d.getUint16(i + 2)).toString(16).padStart(6, '0'), x: ox + d.getInt16(i + 4) / 80, z: oz + d.getInt16(i + 6) / 80, y: d.getInt16(i + 8) / 100, heading: d.getInt16(i + 10) / 10000, vx: d.getInt16(i + 12) / 200, vz: d.getInt16(i + 14) / 200, f: d.getUint16(i + 16), health: d.getUint8(i + 18), brand: d.getUint8(i + 19) }; },
    make(s, owner) { const v = traffic.guest({ ...s, owner, speed: 0 }); if (v && s.brand !== 255) v.brand = s.brand; return v; },
    news(v, s) { const f = s.f; v.onRails = !!(f & F.rails); v.inLane = !!(f & F.lane); v.stalled = !!(f & F.stalled); v.dwell = f & F.dwell ? 1 : 0; v.blink = f & F.left ? -1 : f & F.right ? 1 : 0; v.empty = !!(f & F.empty); v.braking = !!(f & F.brake); if (v.two) { v.riding = !!(f & F.riding); if (f & F.down && !v.down) v.side0 ||= 1; v.down = !!(f & F.down); v.man = !!(f & F.off); } // a scooter on its stand, on its side, without its rider
      if (f & F.burning && !v.burning) { v.burning = true; v.burn = 0; v.fierce = 0.4; } else if (!(f & F.burning)) v.burning = false; v.wrecked = !!(f & F.wrecked); v.health = s.health; },
    /** may it change hands now without a jump? */ ready: (v) => (v.inLane && !(v.two && v.man)) || (!v.onRails && Math.abs(v.speed) < 0.3), claim: (v) => { if (v.two && v.man) { v.man = false; v.empty = true; } traffic.claim(v); }, remove: (v) => drop(v),
    event(v, d) { if (d.k === 'dent' && Array.isArray(d.p) && Array.isArray(d.d)) traffic.fleet.dent(v, d.p, d.d, clamp(+d.s || 0, 0, 1.2)); else if (d.k === 'honk') traffic.horn(v, clamp(+d.s || 0.3, 0.1, 2)); },
    tidy(P) { // two players have just met: two cars in one place, or too many
      if (!P.size) return; const L = traffic.vehicles, mine = L.filter((v) => !v.guest && v.onRails); for (const v of mine) for (const g of L) if (g.guest && g.onRails && Math.hypot(g.position.x - v.position.x, g.position.z - v.position.z) < 4 && player.me() > g.guest) { drop(v); break; }
      if (L.length > traffic.count * 1.15) { const v = mine.find((q) => !q.gone && !q.seen && [...P.values()].every((p) => Math.hypot(p.x - q.position.x, p.z - q.position.z) > 90)); if (v) drop(v); }
    },
  });
  const drop = (v) => traffic.reset([v]), o = {};
  traffic.share = {
    now: share.now, grab: (v) => share.grab(kind, v), room: (x, z) => share.room({ x, z }), removed: (v, taken) => share.removed(kind, v, taken),
    covers: (c) => c.playerId !== undefined && player.linked(c.playerId), // the driver of that car settles its crashes with traffic
    honk: (v, t) => { if (v.gid) share.tell('honk', share.near(v.position), { n: 1, id: v.gid, s: Math.round(t * 100) / 100 }); },
    dented: (v, p, d, s) => { if (v.gid) share.tell('dent', share.near(v.position), { n: 1, id: v.gid, p: p.map((q) => Math.round(q * 100) / 100), d: d.map((q) => Math.round(q * 100) / 100), s: Math.round(s * 100) / 100 }); },
    follow(v, dt) {
      const q = share.sample(v); if (!q) return; const [a, b, u, on] = q; o.vx = lerp(a.vx, b.vx, u); o.vz = lerp(a.vz, b.vz, u); let x = lerp(a.x, b.x, u) + o.vx * on, y = lerp(a.y, b.y, u), z = lerp(a.z, b.z, u) + o.vz * on, h = a.heading + wrap(b.heading - a.heading) * u;
      const dx = x - v.position.x, dz = z - v.position.z, k = Math.hypot(dx, dz) > 8 ? 1 : Math.min(1, dt * 12); o.x = v.position.x + v.velocity.x * dt * (1 - k) + (x - v.position.x) * k; o.y = v.position.y + (y - v.position.y) * k; o.z = v.position.z + v.velocity.z * dt * (1 - k) + (z - v.position.z) * k; o.heading = v.heading + wrap(h - v.heading) * k;
      o.speed = o.vx * Math.sin(h) + o.vz * Math.cos(h); o.accel = v.braking ? -1.5 : 0; traffic.show(v, o, dt);
    },
  };
  return { kind, stop() { share.remove(kind); traffic.share = null; for (const v of [...traffic.vehicles]) if (v.guest) { v.guest = null; drop(v); } } };
}

/** The people on the pavement (character/crowd.js). */
export function shareCrowd({ share, crowd, player }) {
  const WEAR = ['doppi', 'iroqi', 'chopon', 'atlas'], MODES = ['move', 'ragdoll', 'getup'], ACTS = [null, 'talk', 'talk2', 'listen', 'phone', 'text', 'wait', 'scratch', 'stretch', 'shakeLeg', 'fTalk', 'fTalk2', 'fListen', 'fPhone', 'fText', 'fWait', 'fLook', 'fHair', 'talkOpen', 'talkRelaxed', 'pointRight', 'pointLeft', 'shrug1', 'think1', 'talkExcited', 'laughLow', 'laughLoud', 'clap1', 'quarrel1', 'quarrel2', 'angry1', 'deny1', 'deny2', 'listen3', 'agree1', 'agree2', 'yawn1', 'cough2', 'look1', 'nervous1', 'dust1', 'wave1', 'fTalkOpen', 'fTalkRelaxed', 'fPointRight', 'fPointLeft', 'fShrug1', 'fThink1', 'fTalkExcited', 'fLaughLoud', 'fCheer1', 'fQuarrel1', 'fQuarrel2', 'fDeny1', 'fDeny2', 'fListen2', 'fAgree1', 'fAgree2', 'fLook2', 'fCough1', 'fNervous1', 'fWave1'];
  const all = crowd.looks || crowd.people, act = (p) => Math.max(0, ACTS.indexOf(p.c.act ?? null)), mode = (p) => Math.max(0, MODES.indexOf(p.c.mode)), wear = (p) => (p.c.wear || p.who?.wear || []).reduce((n, w) => n | (WEAR.includes(w) ? 1 << WEAR.indexOf(w) : 0), 0);
  const flags = (p) => (p.c.alive ? 1 : 0) | (p.bout || !MODES.includes(p.c.mode) ? 2 : 0) | (mode(p) << 2);
  const kind = share.add({
    id: 2, size: 14, see: 105, list: () => crowd.list.filter((p) => p.guest || (p.ok && !p.c.car)), at: (p) => (p.ok ? p.c.position : p.first || p.c.position), mark: (p) => flags(p) * 256 + act(p), byId: (g) => crowd.list.find((p) => p.gid === g),
    write(d, i, p, ox, oz) { const c = p.c, q = c.position; d.setInt16(i, clamp((q.x - ox) * 80, -32767, 32767)); d.setInt16(i + 2, clamp((q.z - oz) * 80, -32767, 32767)); d.setInt16(i + 4, clamp(q.y * 100, -32767, 32767)); d.setInt8(i + 6, Math.round(wrap(c.heading) * 40)); d.setUint8(i + 7, clamp(c.speed * 30, 0, 255)); d.setUint8(i + 8, flags(p)); d.setUint8(i + 9, clamp(Math.ceil(c.health), 0, 100)); d.setUint8(i + 10, act(p)); d.setUint8(i + 11, Math.max(0, all.indexOf(p.name))); d.setUint8(i + 12, wear(p)); d.setUint8(i + 13, clamp(((p.who?.height || c.height || 1.7) - 0.8) * 200, 0, 255)); },
    read(d, i, ox, oz) { const f = d.getUint8(i + 8), name = all[d.getUint8(i + 11)]; return name ? { x: ox + d.getInt16(i) / 80, z: oz + d.getInt16(i + 2) / 80, y: d.getInt16(i + 4) / 100, heading: d.getInt8(i + 6) / 40, speed: d.getUint8(i + 7) / 30, alive: !!(f & 1), busy: !!(f & 2), mode: MODES[f >> 2] || 'move', health: d.getUint8(i + 9), act: ACTS[d.getUint8(i + 10)] ?? null, name, wear: WEAR.filter((_, k) => d.getUint8(i + 12) & (1 << k)), height: d.getUint8(i + 13) / 200 + 0.8 } : null; },
    make(s) { const p = crowd.add({ x: s.x, z: s.z, face: s.heading }, { name: s.name, wear: s.wear, height: s.height, pace: 1 }); if (!p) return null; p.first = { x: s.x, z: s.z }; return p; },
    news(p, s) { p.busy = s.busy; if (!p.ok) p.first = { x: s.x, z: s.z }; }, ready: (p) => p.ok && !p.busy && p.c.mode === 'move',
    claim(p) { p.stop = p.c.act ? 3 + Math.random() * 8 : 0; p.flee = 0; p.pair = null; p.x = Math.sin(p.c.heading); p.z = Math.cos(p.c.heading); p.gone = 0; }, lost(p) { crowd.part(p); if (p.bout || p.who?.person) { crowd.onDrop?.(p); p.who = { ...p.who, person: null }; } }, remove: (p) => crowd.drop(p),
    tidy(P) { for (const p of crowd.list) if (p.gid && !p.guest && p.c.car) { share.removed(kind, p, true); p.gid = 0; } // sat down in a car: seen as its driver from now on
      if (P.size && crowd.list.length > crowd.count * 1.25) { const p = crowd.list.find((q) => q.ok && !q.guest && !q.bout && q.c.mode === 'move' && [...P.values()].every((o) => Math.hypot(o.x - q.c.position.x, o.z - q.c.position.z) > 25) && Math.hypot(q.c.position.x - player.at().x, q.c.position.z - player.at().z) > 25); if (p) { p.taken = true; crowd.drop(p); } } },
  });
  let hush = null, from = null;
  crowd.share = {
    grab: (p) => share.grab(kind, p), room: (x, z) => share.room({ x, z }, 24), removed: (p) => share.removed(kind, p, !!p.taken || !p.c.alive),
    cars(cars) { if (from !== cars || hush?.n !== cars.length) { from = cars; hush = cars.filter((c) => !c.guest && !(c.remote && c.playerId !== undefined && player.linked(c.playerId))); hush.n = cars.length; } return hush; }, // the others' cars knock people down in their own browsers
    follow(p, dt, cars) {
      const q = share.sample(p); if (!q) return; const [a, b, u, on] = q, c = p.c, h = a.heading + wrap(b.heading - a.heading) * u, sp = lerp(a.speed, b.speed, u), x = lerp(a.x, b.x, u) + Math.sin(h) * sp * on, z = lerp(a.z, b.z, u) + Math.cos(h) * sp * on;
      p.shown = true; if (b.alive && !c.alive) c.revive(x, z, h); if (b.mode === 'ragdoll' && c.mode === 'move' && c.alive) c.knockDown(new c.position.constructor(Math.sin(h) * sp, 0.5, Math.cos(h) * sp)); if (!b.alive && c.alive) c.hurt(1000, 'torso'); if (c.alive) c.health = Math.max(1, b.health); p.shown = false;
      c.act = b.act; const ex = x - c.position.x, ez = z - c.position.z, walk = c.mode === 'move'; if (walk && Math.hypot(ex, ez) > 4) { c.position.x = x; c.position.z = z; c.position.y = b.y; }
      const vx = Math.sin(h) * sp + ex * 1.5, vz = Math.cos(h) * sp + ez * 1.5, v = Math.hypot(vx, vz), top = sp > 3.1 ? 6 : sp > 1.9 ? 3.05 : 1.4, go = walk && v > 0.2 ? Math.min(1, v / top) / v : 0; c.cars = crowd.share.cars(cars);
      c.step(dt, { x: vx * go, z: vz * go, gait: top > 5 ? 'sprint' : top > 2 ? 'run' : 'walk', face: go ? null : h }); if (c.mode === 'move') { const k = Math.min(1, dt * 5); c.position.x += (x - c.position.x) * k; c.position.z += (z - c.position.z) * k; }
    },
  };
  return { kind, stop() { share.remove(kind); crowd.share = null; for (const p of [...crowd.list]) if (p.guest) { p.guest = null; crowd.drop(p); } } };
}

// ---------- the same hour and the same weather for everybody, worked out from the server's clock
const HOUR = 132, NIGHT = 1.7, DAY0 = 5, DAY1 = 20.2, LIGHT = (DAY1 - DAY0) * HOUR, ROUND = LIGHT + (24 - DAY1 + DAY0) * HOUR / NIGHT, SPELL = 420; // s; as in vibe/vibe.js
export function skyAt(ms) {
  const s = ms / 1000, t = s % ROUND, hour = t < LIGHT ? DAY0 + t / HOUR : (DAY1 + (t - LIGHT) * NIGHT / HOUR) % 24, n = Math.floor(s / SPELL), r = (k) => { let x = Math.imul((n * 31 + k) ^ 0x5bd1e995, 0x2545f491); x ^= x >>> 13; x = Math.imul(x, 0x5bd1e995); return ((x ^ (x >>> 15)) >>> 0) / 4294967296; };
  const at = s - n * SPELL, wet = r(1) < 0.3 && at > r(2) * 200 && at < r(2) * 200 + 110 + r(3) * 90; return { hour, rain: wet ? 0.55 + r(4) * 0.45 : 0 };
}
export function shareSky({ game, online }) {
  let on = false;
  return { step(dt, company) { // alone, everybody may choose the hour in the menu; with others it is the city's
    const sky = game.vibe?.sky; if (!company) { if (on && sky) sky.left = 200; on = false; return; } if (game.modes?.match || game.missions?.canTravel?.() === false) return; on = true; const w = skyAt(online.now()); if (sky) { sky.want = w.rain; sky.left = 1e6; }
    const d = ((w.hour - game.clock.hour + 36) % 24) - 12; if (Math.abs(d) > 0.02) game.clock.run(Math.abs(d) < 0.4 ? d * Math.min(1, dt) : Math.sign(d) * Math.min(Math.abs(d), dt * 3)); } };
}
