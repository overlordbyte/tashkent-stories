// What the games of this folder share: places on the streets, the start, coming back, the panel on the screen.
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text !== undefined) e.textContent = text; return e; };
export const gap = (p, q) => Math.hypot(p.x - q.x, p.z - q.z), clock = (ms) => { const s = Math.max(0, Math.ceil(ms / 1000)); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`; };

export function createField(match) {
  const { game } = match, M = game.missions, nav = M.nav, home = {};
  const field = {
    /** A place at the kerb of a main street, a to b metres from p, in the direction u or any. The same for all who ask in the same order. */
    spot(p, a, b, u = match.random() * 6.283, clear = [], apart = 120) {
      let best = null; for (let i = 0; i < 26; i++) { const w = u + (i ? (match.random() - 0.5) * (0.5 + i * 0.12) : 0), d = a + match.random() * (b - a); if (best) continue; const k = M.kerb({ x: p.x + Math.sin(w) * d, z: p.z + Math.cos(w) * d }); if (!k || gap(k, p) < a * 0.6 || clear.some((c) => gap(c, k) < apart)) continue; const r = nav.route(p, k), q = nav.route(k, p); if (r && q && r.length < b * 3) best = { x: k.x, z: k.z, heading: k.heading, seconds: (r.length + q.length) / 11 }; }
      return best;
    },
    /** Places one behind the other along the street of k, in two rows. */
    slot(k, i) { const s = Math.sin(k.heading), c = Math.cos(k.heading), back = Math.floor(i / 2) * 8, side = (i % 2) * 3.1; return { x: k.x - s * back + c * side, z: k.z - c * back - s * side, heading: k.heading }; },
    /** Me, in my car, on my place. car: { model, color } or null for my own one. */
    async start(k, i, car = null) { home.k = k; home.i = i; match.freeze(); const c = await match.ride({ ...(car || {}), ...field.slot(k, i) }); if (!c) throw new Error('no place'); c.lights?.(game.time !== 'day'); return c; },
    again: null,
    /** Back to life, or out of a burnt car, at the start. */
    back(wait = 2.6) { if (field.again === null) field.again = wait; },
    step(dt) {
      const car = game.car, h = game.hero; if (field.again === null && car.wrecked && h.alive && (h.mode === 'move' || h.mode === 'seat')) { field.burnt = (field.burnt || 0) + dt; if (field.burnt > 5) { field.burnt = 0; field.back(0); } } else if (!car.wrecked) field.burnt = 0;
      if (field.again !== null && (field.again -= dt) <= 0) { field.again = null; let i = home.i; while (i < 40 && game.cars.some((c) => c !== game.car && gap(c.position, field.slot(home.k, i)) < 4.5)) i++; field.busy = true; Promise.resolve(match.ride(field.slot(home.k, i))).finally(() => { field.busy = false; }); }
    },
    /** Where I am and how fast, in whatever I sit. */
    get me() { const h = game.hero, car = h.riding?.car || (h.mode === 'seat' ? h.car : null); return { x: h.position.x, z: h.position.z, speed: car ? Math.abs(car.speed) : 0, ok: h.alive && field.again === null && !field.busy, car }; },
    person: (id) => (id === match.me ? game.hero : ghosts()?.list.get(id)?.person), at: (id) => (id === match.me ? game.hero.position : ghosts()?.list.get(id) || null), speed(id) { const g = ghosts()?.list.get(id), p = g?.person; if (!g) return 0; const c = p.riding?.car || (p.car ? g.car : null); return c ? Math.abs(c.speed) : p.speed || 0; },
    name: (id) => match.players.find((p) => p.id === id)?.name || 'Oʻyinchi',
  };
  const ghosts = () => game.plugins.find((p) => p.ghosts)?.ghosts;
  return field;
}

let css = null;
export function createHud(match, base) {
  const { game } = match; if (!css) { css = el('link'); css.rel = 'stylesheet'; css.href = new URL('coop.css', new URL(base, document.baseURI)).href; document.head.append(css); }
  const ui = el('div', 'cp'), top = el('section', 'cp-top'), time = el('b', 'cp-time'), goal = el('p', 'cp-goal'), list = el('ol', 'cp-list'), note = el('p', 'cp-note'); note.setAttribute('role', 'status'); top.append(time, goal); ui.append(top, list, note); game.hud.append(ui); game.root.classList.add('cp-on'); let was = '', noteT = 0;
  const put = (e, t) => { if (e.textContent !== t) e.textContent = t; };
  return {
    clock(ms) { put(time, ms === null ? '' : clock(ms)); time.classList.toggle('low', ms !== null && ms < 20000); }, goal(t) { put(goal, t); },
    /** rows: { name, text, on, done, bar } */
    list(rows) { const k = JSON.stringify(rows); if (k === was) return; was = k; list.replaceChildren(...rows.map((r) => { const e = el('li', (r.done ? 'done ' : '') + (r.on ? 'on' : '')); e.append(el('span', '', r.name), el('small', '', r.text || '')); if (r.bar !== undefined) { const b = el('i'); b.style.setProperty('--v', r.bar); e.append(b); } return e; })); },
    say(t, good = null) { note.textContent = t; note.className = 'cp-note on' + (good === null ? '' : good ? ' good' : ' bad'); noteT = 3.2; }, step(dt) { if (noteT > 0 && (noteT -= dt) <= 0) note.classList.remove('on'); },
    off() { ui.remove(); game.root.classList.remove('cp-on'); },
  };
}
