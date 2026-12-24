// "Koʻpkari": the old horse game on wheels. One uloq, one ring; whoever carries it is chased and rammed by all others.
// match.data = { until, by, u: [x, z], g: [x, z], safe }: who has it (0: nobody), where it lies, the ring, until when it cannot be taken away.
import { createField, createHud, gap } from './field.js';
const SAFE = 2500, NEAR = 5.5;

function makeUloq(T) { // a leather sack in the shape the riders carry it
  const g = new T.Group(), hide = new T.MeshStandardMaterial({ color: '#3b2a1f', roughness: 0.95 }), strap = new T.MeshStandardMaterial({ color: '#b9812f', roughness: 0.6 }), body = new T.Mesh(new T.CapsuleGeometry(0.24, 0.62, 6, 14), hide); body.rotation.z = Math.PI / 2; body.scale.y = 1.05; g.add(body);
  for (const x of [-0.34, 0.34]) for (const z of [-0.16, 0.16]) { const l = new T.Mesh(new T.CapsuleGeometry(0.055, 0.26, 4, 8), hide); l.position.set(x, -0.2, z * 1.5); l.rotation.set(z * 3, 0, x * 0.8); g.add(l); } for (const x of [-0.2, 0.2]) { const s = new T.Mesh(new T.TorusGeometry(0.25, 0.025, 6, 20), strap); s.rotation.y = Math.PI / 2; s.position.x = x; g.add(s); }
  g.traverse((o) => { if (o.isMesh) o.castShadow = true; }); return g;
}

export async function createKopkari(match, { base, place, sound }) {
  const { game, THREE } = match, field = createField(match), M = game.missions, [hx, hz] = game.city.lonLat(...place[match.options.joy] || place.milliy), home = M.kerb({ x: hx, z: hz }), order = match.players.map((p) => p.id), goalN = match.options.ochko;
  const uloq = makeUloq(THREE); let hud = null, over = false, sent = 0, was = null, ring = null, sign = null, tuneT = 0, tick = 0, aimed = '', touched = 0;
  const car = match.options.mashina === 'own' ? null : { model: match.options.mashina, color: ['#c8102e', '#1668c7', '#f2b705', '#18a558', '#f4f5f7', '#ff6a13', '#7a3cc2', '#15171c'][order.indexOf(match.me) % 8] };
  await field.start(home, order.indexOf(match.me), car); hud = createHud(match, base); game.scene.add(uloq); uloq.visible = false; const D = () => match.data;

  // ---------- the referee
  function round(from) { const u = Math.random() * 6.283, a = near(from, 220, 420, u), b = near(from, 420, 800, u + 2 + Math.random() * 2); return { by: 0, u: [a.x, a.z], g: [b.x, b.z], safe: 0 }; }
  function near(p, a, b, u) { for (let i = 0; i < 14; i++) { const w = u + (Math.random() - 0.5) * i * 0.4, d = a + Math.random() * (b - a), k = M.kerb({ x: p.x + Math.sin(w) * d, z: p.z + Math.cos(w) * d }); if (k && gap(k, p) > a * 0.6 && M.nav.route(p, k)) return { x: Math.round(k.x * 10) / 10, z: Math.round(k.z * 10) / 10 }; } return p; }
  function claim(from, d) {
    if (!match.host || over || !D()?.until) return; const q = D(), now = match.now();
    if (d.k === 'take' && !q.by) match.set({ by: from, safe: now + SAFE });
    else if (d.k === 'steal' && q.by && q.by !== from && q.by === d.of && now > q.safe) match.set({ by: from, safe: now + SAFE });
    else if (d.k === 'drop' && q.by === from) match.set({ by: 0, u: [+d.x || q.u[0], +d.z || q.u[1]] });
    else if (d.k === 'goal' && q.by === from) { match.score(from, 1); const top = Math.max(...match.players.map((p) => p.score)); if (top >= goalN) finish(); else match.set({ ...round({ x: q.g[0], z: q.g[1] }), n: (q.n || 0) + 1 }); }
  }
  function finish() { if (over || !match.host) return; over = true; const rows = [...match.players].sort((a, b) => b.score - a.score); match.end({ title: rows[0].score && rows[0].score !== rows[1]?.score ? `Chavandoz: ${rows[0].name}` : 'Durang', columns: ['Uloq'], ranking: rows.map((p) => ({ id: p.id, place: 1 + rows.filter((r) => r.score > p.score).length, cells: [p.score] })), rewards: Object.fromEntries(rows.map((p, i) => [p.id, 5000 + p.score * 9000 + (i === 0 && p.score ? 15000 : 0)])) }); }
  const tell = (d, wait = 450) => { const t = performance.now(); if (t - sent < wait) return; sent = t; if (match.host) claim(match.me, d); else match.send(d, match.hostId); };

  function changed() {
    const q = D(); if (!q?.until || !hud) return; if (was && was.by === q.by && was.g[0] === q.g[0] && was.g[1] === q.g[1]) return; const o = was; was = JSON.parse(JSON.stringify(q)); aimed = '';
    if (!o || o.g[0] !== q.g[0] || o.g[1] !== q.g[1]) { ring?.off(); ring = M.pin({ x: q.g[0], z: q.g[1], r: 8, h: 3.4, color: '#6fd08c', blip: 'Marra', sign: 5 }); if (o) { const best = field.name(o.by); hud.say(o.by === match.me ? 'Marra sizniki! Yangi uloq tashlandi' : `${best} uloqni marraga olib bordi`, o.by === match.me); sound.point(); } }
    sign?.off(); sign = M.pin({ x: q.u[0], z: q.u[1], r: q.by ? 0 : 5, color: q.by === match.me ? '#ffc65c' : '#e5484d', blip: q.by === match.me ? null : q.by ? 'Uloq: ' + field.name(q.by) : 'Uloq', sign: q.by === match.me ? 0 : 3.4, follow: q.by ? field.person(q.by) : null });
    if (o && o.by !== q.by && q.by) { hud.say(q.by === match.me ? 'Uloq sizda! Marraga haydang' : `Uloq: ${field.name(q.by)}`, q.by === match.me || (o.by === match.me ? false : null)); sound.warn(); }
  }
  const holderCar = (id) => { const g = game.plugins.find((p) => p.ghosts)?.ghosts.list.get(id); return g?.person.riding?.car || g?.car || null; };

  return {
    start() { match.freeze(false); hud.say('Uloqni oling va marraga olib boring!'); sound.start(); if (match.host) match.set({ until: Math.round(match.now() + match.options.vaqt * 60000), n: 0, ...round(home) }); },
    changed, message: claim, hostChanged() { over = false; }, playerLeft(id) { if (match.host && D()?.by === id) match.set({ by: 0 }); if (match.host && match.players.length < 2) finish(); },
    step(dt) {
      hud.step(dt); field.step(dt); const q = D(); if (!q?.until) return; changed(); const me = field.me, left = q.until - match.now(); if (match.host && left <= 0) return finish(); const h = q.by ? (q.by === match.me ? me.car || null : holderCar(q.by)) : null, p = q.by ? field.at(q.by) : { x: q.u[0], z: q.u[1] };
      uloq.visible = !!p; if (h) { uloq.position.copy(h.position); uloq.position.y += (h.size?.height || 1.45) + 0.2; uloq.rotation.y = h.heading; } else if (p) { uloq.position.set(p.x, (p.y ?? game.city.heightAt(p.x, p.z, 2) ?? 0) + (q.by ? 1.75 : 0.35), p.z); uloq.rotation.y += dt * (q.by ? 0 : 0.8); }
      if (me.ok) {
        if (!q.by) { if (gap(me, p) < NEAR && me.car) tell({ k: 'take' }); }
        else if (q.by === match.me) { if (gap(me, { x: q.g[0], z: q.g[1] }) < 9) tell({ k: 'goal' }); else if (!me.car) tell({ k: 'drop', x: me.x, z: me.z }); }
        else if (h && me.car === game.car) { const c = game.car, d = c.position.distanceTo(h.position), reach = (c.size.length + (h.size?.length || 4.4)) / 2 + 0.5, hit = d < reach && c.velocity.distanceTo(h.velocity) > 2.2; touched = hit ? performance.now() : touched; if (d < reach + 0.6 && performance.now() - touched < 500 && match.now() > q.safe) tell({ k: 'steal', of: q.by }, 250); }
      }
      if ((tuneT -= dt) < 0) { tuneT = 0.25; hud.clock(left); hud.goal(q.by === match.me ? 'Uloq sizda: marraga!' : q.by ? `Uloqni ${field.name(q.by)}dan urib oling` : 'Uloqni birinchi boʻlib oling'); hud.list([...match.players].sort((a, b) => b.score - a.score).slice(0, 8).map((r) => ({ name: r.name, text: `${r.score} / ${goalN}`, on: r.id === q.by }))); const g = q.by === match.me ? { x: q.g[0], z: q.g[1] } : p, k = q.by === match.me ? 'g' + q.n : p ? `${q.by}:${Math.round(p.x / 80)}:${Math.round(p.z / 80)}` : ''; if (g && k !== aimed) { aimed = k; M.guide({ x: g.x, z: g.z }); } if (left < 10500 && left > 0 && Math.ceil(left / 1000) !== tick) { tick = Math.ceil(left / 1000); sound.tick(); } }
    },
    down() { if (D()?.by === match.me) { sent = 0; tell({ k: 'drop', x: game.hero.position.x, z: game.hero.position.z }); } field.back(); },
    stop(why) { if (why === 'end') sound.win(); ring?.off(); sign?.off(); M.guide(null); game.scene.remove(uloq); uloq.traverse((o) => { o.geometry?.dispose(); o.material?.dispose(); }); hud?.off(); },
  };
}
