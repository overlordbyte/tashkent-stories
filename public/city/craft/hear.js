// Crafts between players: private letters (game.online), so the server needs no change. Whoever flies one, or left it somewhere, tells those who are near; it goes along with that news without jumps.
// A letter: { g: 'craft', n: which, k: sits in it, p, q, v, s: turning, h: health, r: rotor or gas, l: load or rudder, w: wreck, d: how deep it has sunk }
const SEE = 1400, RATE = 0.14, r2 = (v) => Math.round(v * 100) / 100, r4 = (v) => Math.round(v * 1e4) / 1e4, num = (v, m = 1e5) => (Number.isFinite(v) && Math.abs(v) <= m ? v : 0), wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a));

export function createHear({ THREE: T, game, list, swim, seatOf, place, mine, lose }) {
  const q = new T.Quaternion(), e = new T.Euler(0, 0, 0, 'YXZ'), P = new T.Vector3(), Z = new T.Vector3(); let off = null, on = null, beat = 0, ids = []; const last = new Map();
  function message(from, d) {
    if (d?.g !== 'craft') return; const k = list[d.n]; if (!k || !Array.isArray(d.p) || !Array.isArray(d.q) || !Array.isArray(d.v) || d.p.length !== 3 || d.q.length !== 4 || d.v.length !== 3) return; const manned = !!d.k, me = game.online?.me?.id;
    if (k === mine()) { if (manned && from < me) lose(); else return; } // both got in at the same moment: the lower number keeps it
    if (!manned && k.own) return; k.own = false; k.guest = { id: from, t: performance.now(), manned }; k.news = { p: d.p.map((v) => num(v)), q: d.q.map((v) => num(v, 1)), v: d.v.map((v) => num(v, 90)), s: num(d.s, 9), h: num(d.h, 100), r: num(d.r, 1), l: num(d.l, 1), w: !!d.w, d: num(d.d, 3) };
  }
  function tell(k, manned) {
    const s = k.ship, n = k.pos; ids.length = 0; for (const [id, g] of ghosts() || []) { const a = g.person?.position; if (a && Math.hypot(a.x - n.x, a.z - n.z) < SEE) ids.push(id); } if (!ids.length) return;
    game.online.send(ids.slice(0, 7), { g: 'craft', n: k.n, k: manned ? 1 : 0, p: [r2(s.p[0]), r2(s.p[1]), r2(s.p[2])], q: [r4(k.q.x), r4(k.q.y), r4(k.q.z), r4(k.q.w)], v: [r2(k.vel.x), r2(k.vel.y), r2(k.vel.z)], s: r2(k.air ? s.spin[0] : s.spin), h: k.air ? Math.round(s.health) : 100, r: r2(k.air ? s.rotor : s.gas), l: r2(k.air ? s.load : s.steer), w: k.air && s.wreck ? 1 : 0, d: r2(k.sunk) });
  }
  let plug = null; const ghosts = () => (plug ||= game.plugins.find((p) => p.ghosts?.list))?.ghosts.list;
  return {
    /** Goes along with the news about it, a little ahead of them */
    follow(k, dt) {
      const n = k.news, s = k.ship; if (!n) return; const age = Math.min(0.35, (performance.now() - k.guest.t) / 1000), a = 1 - Math.exp(-dt * 8), b = 1 - Math.exp(-dt * 10); let far = 0; for (let i = 0; i < 3; i++) far += (n.p[i] - s.p[i]) ** 2;
      for (let i = 0; i < 3; i++) { const to = n.p[i] + n.v[i] * age; if (far > 144) s.p[i] = to; else { s.p[i] += n.v[i] * dt; s.p[i] += (to - s.p[i]) * a; } } e.setFromQuaternion(q.set(...n.q).normalize()); s.yaw += wrap(e.y + n.s * age - s.yaw) * b; s.pitch += wrap(e.x - s.pitch) * b; s.roll += wrap(e.z - s.roll) * b; k.sunk = n.d;
      if (k.air) { s.v[0] = n.v[0]; s.v[1] = n.v[1]; s.v[2] = n.v[2]; s.rotor = n.r; s.load = n.l; s.health = n.h; s.wreck = n.w; s.ground = Math.hypot(...n.v) < 0.1; s.wet = n.d > 0; if (k.plane) { s.gas = n.l; s.above = Math.max(0, s.p[1]); } } else { s.v[0] = n.v[0]; s.v[1] = n.v[2]; s.gas = n.r; s.steer = n.l; }
    },
    step(dt) {
      if (game.online !== on) { off?.(); on = game.online; off = on ? on.listen({ message }) : null; } if (!on) return; const G = ghosts(); if (!G?.size) return;
      for (const g of G.values()) { const c = g.person; if (!g.ok || !c) continue; if (!c.swim) swim.attach(c, false, () => { const s = g.now, a = s?.a.p, b = s?.b.p; if (!a || !b) return null; const u = s.u, m = b[5]; if (m > 0 && m < 9 && m !== 5) return null; at.x = a[0] + (b[0] - a[0]) * u; at.y = a[1] + (b[1] - a[1]) * u; at.z = a[2] + (b[2] - a[2]) * u; at.h = a[3] + wrap(b[3] - a[3]) * u; at.v = a[4] + (b[4] - a[4]) * u; return at; });
        const k = list.find((n) => n.guest?.id === g.id && n.guest.manned && performance.now() - n.guest.t < 1500), w = c.swim; if (k && c.alive && w.board) { if (c.mode !== 'craft') { if (c.mode === 'seat' || c.car) continue; w.seat = k.seat; w.grips = k.grips; w.board(); } seatOf(k); } else if (c.mode === 'craft') w.quit(P.copy(c.position), Z.set(0, 0, 0), false); }
      if ((beat += dt) < RATE) return; beat = 0; const m = mine(), t = performance.now(); for (const k of list) if (k === m) tell(k, true); else if (k.own && t - (last.get(k) || 0) > (k.vel.lengthSq() > 0.05 ? 0 : 900)) { last.set(k, t); tell(k, false); }
    },
    dispose() { off?.(); },
  };
}
const at = { x: 0, y: 0, z: 0, h: 0, v: 0 };
