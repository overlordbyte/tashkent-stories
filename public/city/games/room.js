// Rooms: somebody creates a game, friends come in, the host starts a match, everybody returns to the room.
// No server logic: the host's browser keeps the room and sends it to the members; when the host goes, the member who has been
// there longest takes over. Knows nothing about the city or the screen, so it also runs in Node (tools/test-room.mjs).
//
// link = { me: { id, name } | null, players: Map(id -> { id, name, tag }), now(), send(ids, data), tag(value), listen(handlers) }
//   data arrives reliably and in order as handlers.message(from, data); a tag is a small public note everybody can read.
const LETTERS = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789', MAX = 16, LOAD = 20000, REST = 12000;
const copy = (o) => (o === undefined ? undefined : JSON.parse(JSON.stringify(o))), size = (o) => new TextEncoder().encode(JSON.stringify(o)).length;
const text = (s, n) => (typeof s === 'string' ? s.replace(/[\p{C}<>]+/gu, ' ').trim().slice(0, n) : '');

export function createRooms({ link, modes, emit = () => {}, random = Math.random }) {
  let room = null, asking = null, match = null, invited = new Set(), banned = new Set(), wantReady = null; const invites = new Map();
  const id = () => link.me?.id, mine = () => !!room && room.host === id(), self = () => room?.members.find((m) => m.id === id()) || null, others = () => room.members.map((m) => m.id).filter((i) => i !== id());
  const say = (why) => emit('trouble', { text: why });
  const code = () => Array.from({ length: 5 }, () => LETTERS[Math.floor(random() * LETTERS.length)]).join('');
  const limit = (r) => Math.min(MAX, modes.get(r.mode)?.max || 8);

  // ---------- telling others
  function show() { // the public note: the host's carries what the list of open games shows
    if (!room) return link.tag(null); const playing = room.phase === 'load' || room.phase === 'play';
    link.tag({ r: room.code, ...(playing && match ? { w: room.code } : {}), ...(mine() ? { h: 1, n: room.name, m: room.mode, o: room.open ? 1 : 0, c: room.members.length, x: limit(room), p: room.phase } : {}) });
  }
  function publish() { room.v++; link.send(others(), { g: 'room', s: room }); changed(); }
  function changed() { show(); follow(); emit('room', room); }

  // ---------- coming in and going out
  function create({ mode, options = {}, name = '', open = true } = {}) {
    const m = modes.get(mode); if (!link.me) return say('Server bilan aloqa yoʻq'), null; if (!m) return say('Bunday oʻyin yoʻq'), null; if (room) leave();
    invited = new Set(); banned = new Set(); room = { code: code(), v: 0, name: text(name, 32) || `${link.me.name} oʻyini`, host: id(), mode, options: clean(m, options), open: !!open, phase: 'lobby', members: [], round: 0, seed: 0, startAt: 0, endAt: 0, data: null, result: null };
    add(id(), link.me.name); changed(); return room;
  }
  /** Settings the mode offers; anything else is dropped, a missing one takes its first value. */
  function clean(m, given) { return Object.fromEntries((m.options || []).map((o) => { const all = o.values.map((v) => (v !== null && typeof v === 'object' ? v.value : v)); return [o.key, all.includes(given?.[o.key]) ? given[o.key] : o.default ?? all[0]]; })); }
  function add(i, name) { const m = { id: i, name, ready: false, team: null, score: 0, loaded: false }; room.members.push(m); m.team = freeTeam(m); }
  const squad = (t) => t.size?.(room.options) || MAX, inTeam = (n, but) => room.members.filter((q) => q !== but && q.team === n).length;
  /** With teams.size friends go together until a team is full; otherwise the teams are kept even. */
  function freeTeam(m) { const t = modes.get(room.mode)?.teams; if (!t) return null; const n = Array.from({ length: t.count }, (_, i) => inTeam(i, m)); if (t.size) { const i = n.findIndex((k) => k < squad(t)); if (i >= 0) return i; } return n.indexOf(Math.min(...n)); }
  function deal() { for (const q of room.members) q.team = null; for (const q of room.members) q.team = freeTeam(q); }
  function join(c) {
    c = String(c).trim().toUpperCase(); if (room?.code === c) return true; const h = [...link.players.values()].find((p) => p.tag?.r === c && p.tag.h); if (!h) return say('Bunday xona topilmadi'), false;
    if (room) leave(); asking = { code: c, host: h.id, at: link.now() }; invites.delete(c); link.send([h.id], { g: 'join', code: c }); emit('invites', [...invites.values()]); return true;
  }
  function leave() {
    if (!room) return; const was = room; if (match) finish('left');
    if (was.host === id()) { was.members = was.members.filter((m) => m.id !== id()); if (was.members.length) { was.host = was.members[0].id; was.v++; link.send(was.members.map((m) => m.id), { g: 'room', s: was }); } } else link.send([was.host], { g: 'leave' });
    room = null; changed();
  }
  function invite(i) { if (!room || !link.players.has(i)) return false; if (mine()) invited.add(i); else link.send([room.host], { g: 'guest', id: i }); link.send([i], { g: 'invite', code: room.code, name: room.name, mode: room.mode }); return true; }
  function decline(c) { invites.delete(c); emit('invites', [...invites.values()]); }

  // ---------- what the host decides
  const hostOnly = (f) => (...a) => { if (!mine()) return false; const r = f(...a); if (r !== false) publish(); return r !== false; };
  const inLobby = (f) => hostOnly((...a) => (room.phase !== 'lobby' ? false : f(...a)));
  const setMode = inLobby((mode, options = {}) => { const m = modes.get(mode); if (!m) return false; room.mode = mode; room.options = clean(m, options); for (const q of room.members) q.ready = false; deal(); });
  const setOptions = inLobby((o) => { const m = modes.get(room.mode), was = m.teams?.size?.(room.options); room.options = clean(m, { ...room.options, ...o }); if (was !== m.teams?.size?.(room.options)) deal(); });
  const setOpen = hostOnly((on) => { room.open = !!on; });
  const kick = hostOnly((i) => { if (i === id() || !room.members.some((m) => m.id === i)) return false; banned.add(i); link.send([i], { g: 'out', code: room.code }); drop(i); });
  function drop(i) { room.members = room.members.filter((m) => m.id !== i); }
  const start = inLobby((force = false) => {
    const m = modes.get(room.mode); if (room.members.length < (m.min || 1)) return say(`Kamida ${m.min} oʻyinchi kerak`), false; if (room.members.length > limit(room)) return say(`Koʻpi bilan ${limit(room)} oʻyinchi`), false;
    if (!force && room.members.some((q) => !q.ready && q.id !== id())) return say('Hamma tayyor emas'), false;
    Object.assign(room, { phase: 'load', round: room.round + 1, seed: Math.floor(random() * 2 ** 31), startAt: 0, endAt: link.now() + LOAD, data: null, result: null }); for (const q of room.members) { q.score = 0; q.loaded = false; if (m.teams && q.team === null) q.team = freeTeam(q); }
  });
  function ready(on = true) { if (!room) return; if (mine()) { self().ready = !!on; publish(); } else link.send([room.host], { g: 'ready', on: !!on }); }
  function team(n, i = id()) { if (!room) return; if (mine()) { if (setTeam(i, n)) publish(); } else if (i === id()) link.send([room.host], { g: 'team', n }); }
  function setTeam(i, n) { const t = modes.get(room.mode)?.teams, m = room.members.find((q) => q.id === i); if (!t || !m || room.phase !== 'lobby' || !Number.isInteger(n) || n < 0 || n >= t.count || inTeam(n, m) >= squad(t)) return false; m.team = n; return true; }

  // ---------- a match, the same on every member's side
  function follow() { // start or stop the mode so that it agrees with the room
    const want = room && (room.phase === 'load' || room.phase === 'play') && self() ? room.code + room.round : null;
    if (match && match.key !== want) finish(room?.phase === 'end' ? 'end' : 'left');
    if (want && !match) begin(want); else if (match) match.sync();
  }
  function begin(key) {
    const def = modes.get(room.mode), at = room, queue = []; let game = null, started = false, dead = false, was = room.host;
    const m = { key, id: room.code, mode: room.mode, options: copy(room.options), seed: room.seed, get me() { return id(); }, get host() { return at.host === id(); }, get hostId() { return at.host; },
      get players() { return at.members; }, get startAt() { return at.startAt; }, get started() { return started; }, get data() { return at.data; }, now: () => link.now(), random: stream(room.seed),
      send(d, to) { if (dead) return; const list = to === undefined ? at.members.map((q) => q.id) : [].concat(to); link.send(list.filter((i) => i !== id() && at.members.some((q) => q.id === i)), { g: 'm', k: key, d }); },
      // the host only: shared facts that a new host and late messages can rely on
      set(patch) { if (dead || !m.host) return false; const next = { ...at.data, ...patch }; if (size(next) > 4000) { console.warn('match data is over 4 KB'); return false; } at.data = next; publish(); return true; },
      score(i, points) { if (dead || !m.host) return false; const q = at.members.find((v) => v.id === i); if (!q) return false; q.score += points; publish(); return true; },
      end(result = {}) { if (dead || !m.host || at.phase !== 'play') return false; at.phase = 'end'; at.result = copy(result); at.endAt = link.now() + REST; for (const q of at.members) q.ready = false; publish(); return true; } };
    Object.assign(match = m, {
      message(from, d) { if (game) game.message?.(from, d); else queue.push([from, d]); },
      left(i) { game?.playerLeft?.(i); },
      sync() { if (at.host !== was) { was = at.host; game?.hostChanged?.(was); } game?.changed?.(); },
      tick(dt) { if (!game) return; if (!started && at.phase === 'play' && link.now() >= at.startAt) { started = true; game.start?.(); emit('go', m); } game.step?.(dt); },
      close(why) { dead = true; try { game?.stop?.(why); } catch (e) { console.warn('mode stop', e); } } });
    Object.defineProperty(m, 'play', { get: () => game }); show(); emit('match', m);
    Promise.resolve().then(() => def.create(m)).then((g) => { if (dead) return g?.stop?.('left'); game = g || {}; for (const q of queue.splice(0)) game.message?.(...q); if (m.host) { self().loaded = true; publish(); } else link.send([at.host], { g: 'loaded', k: key }); })
      .catch((e) => { console.warn('mode', def.id, e); if (dead) return; say('Oʻyin rejimi yuklanmadi'); leave(); });
  }
  function finish(why) { const m = match; match = null; m.close(why); show(); emit('over', { match: m, why, result: room?.result ?? null }); }
  /** Same numbers for everybody, as long as everybody asks in the same order. */
  function stream(seed) { let a = seed >>> 0; return () => { a = (a + 0x6d2b79f5) | 0; let t = Math.imul(a ^ (a >>> 15), 1 | a); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; }

  function step(dt) {
    const now = link.now(); if (asking && now - asking.at > 6000) { asking = null; say('Xona javob bermadi'); }
    if (room && mine()) {
      if (room.phase === 'load' && (room.members.every((m) => m.loaded) || now > room.endAt)) { // whoever could not load in time goes back out
        const slow = room.members.filter((m) => !m.loaded && m.id !== id()); for (const m of slow) { link.send([m.id], { g: 'out', code: room.code, slow: 1 }); drop(m.id); }
        if (self().loaded) { room.phase = 'play'; room.startAt = now + (modes.get(room.mode).countdown ?? 4) * 1000; publish(); } else if (now > room.endAt) { room.phase = 'lobby'; publish(); }
      } else if (room.phase === 'end' && now > room.endAt) { room.phase = 'lobby'; publish(); }
    }
    match?.tick(dt);
  }

  // ---------- messages
  const known = (from) => room?.members.some((m) => m.id === from);
  function message(from, d) {
    if (d?.g === 'm') { if (match && d.k === match.key && known(from)) match.message(from, d.d); return; }
    if (d?.g === 'room') return take(from, d.s);
    if (d?.g === 'invite') { const mode = modes.get(d.mode); if (typeof d.code !== 'string' || room?.code === d.code) return; const v = { code: d.code, name: text(d.name, 32), mode: d.mode, title: mode?.title || '', from, by: link.players.get(from)?.name || '' }; invites.set(d.code, v); if (invites.size > 5) invites.delete(invites.keys().next().value); emit('invite', v); emit('invites', [...invites.values()]); return; }
    if (d?.g === 'no') { if (asking?.host === from) { asking = null; say(d.why === 'full' ? 'Xona toʻla' : d.why === 'busy' ? 'Oʻyin ketyapti, tugashini kuting' : 'Xonaga kirib boʻlmadi'); } return; }
    if (d?.g === 'out') { if (room?.code === d.code && from === room.host) { room = null; if (match) finish('left'); changed(); say(d.slow ? 'Oʻyin sizda oʻz vaqtida yuklanmadi' : 'Sizni xonadan chiqarishdi'); } return; }
    if (!mine()) return;
    if (d?.g === 'join') {
      const no = (why) => link.send([from], { g: 'no', why }); if (d.code !== room.code || banned.has(from)) return no('closed'); if (known(from)) return void link.send([from], { g: 'room', s: room });
      if (room.members.length >= limit(room)) return no('full'); if (room.phase !== 'lobby' && room.phase !== 'end') return no('busy'); // whoever knows the code may come in; a closed room is only absent from the list
      add(from, link.players.get(from)?.name || '?'); publish(); emit('came', from); return; }
    const m = room.members.find((q) => q.id === from); if (!m) return;
    if (d.g === 'leave') { drop(from); match?.left(from); publish(); } else if (d.g === 'ready') { if (room.phase !== 'lobby') return; m.ready = !!d.on; publish(); } else if (d.g === 'team') { if (setTeam(from, d.n)) publish(); }
    else if (d.g === 'guest') invited.add(d.id); else if (d.g === 'loaded') { if (match && d.k === match.key) { m.loaded = true; publish(); } }
  }
  function take(from, s) { // the room as its host sees it
    if (!s || typeof s.code !== 'string' || !Array.isArray(s.members)) return; const inside = s.members.some((m) => m.id === id());
    if (room?.code !== s.code) { if (asking?.code !== s.code || !inside) return; asking = null; room = s; return changed(); }
    if (s.v <= room.v || !(from === room.host || (s.host === from && known(from) && !link.players.has(room.host))) || !inside) return;
    const gone = room.members.filter((m) => !s.members.some((q) => q.id === m.id)); for (const k of Object.keys(room)) delete room[k]; Object.assign(room, s); // the match keeps this object
    for (const m of gone) match?.left(m.id); changed();
  }
  function left(i) { // somebody's connection is gone for good
    for (const [c, v] of invites) if (v.from === i) invites.delete(c); if (asking?.host === i) { asking = null; say('Xona yopildi'); } if (!known(i)) return; const was = room.host; drop(i); match?.left(i);
    if (was === i) { room.host = room.members[0].id; if (mine()) { room.v += 100; publish(); } else changed(); } else if (mine()) publish(); else changed();
  }
  const handlers = { message, left, tags() { emit('list', list()); }, off() {}, me() { show(); } }; link.listen(handlers);
  const list = () => [...link.players.values()].filter((p) => p.tag?.h && p.tag.o && p.tag.r !== room?.code).map((p) => ({ code: p.tag.r, name: text(p.tag.n, 32), mode: p.tag.m, title: modes.get(p.tag.m)?.title || '', count: p.tag.c, max: p.tag.x, phase: p.tag.p, host: p.id, by: p.name }));

  return { create, join, leave, invite, decline, ready, team, setMode, setOptions, setOpen, kick, start, step, list, get room() { return room; }, get match() { return match; }, get host() { return mine(); }, get invites() { return [...invites.values()]; },
    /** Is this player in the same world as me? People in a match and people in the city do not see each other. */
    together(i) { const w = link.players.get(i)?.tag?.w || null; return w === (match ? room.code : null); } };
}
