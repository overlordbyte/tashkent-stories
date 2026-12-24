// The race on the screen: garage before the start, countdown, place, lap, times, table of results.
// Names come from other players: they are only ever set as text.
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text !== undefined) e.textContent = text; return e; };
export const time = (ms) => { if (!Number.isFinite(ms)) return '–'; const t = Math.max(0, Math.round(ms)), m = Math.floor(t / 60000), s = Math.floor(t / 1000) % 60; return `${m}:${String(s).padStart(2, '0')},${String(t % 1000).padStart(3, '0').slice(0, 2)}`; };
const gap = (ms) => `${ms < 0 ? '−' : '+'}${(Math.abs(ms) / 1000).toFixed(1).replace('.', ',')}`;

export function createHud({ game, base, on }) {
  const css = el('link'); css.rel = 'stylesheet'; css.href = new URL('racing.css', new URL(base, document.baseURI)).href; document.head.append(css);
  const ui = el('div', 'rc'), ac = new AbortController(), key = (t) => (game.touch ? '' : ` (${t})`);
  const top = el('section', 'rc-top'), place = el('div', 'rc-place'), nth = el('b'), of = el('span'), facts = el('dl', 'rc-facts'), table = el('ol', 'rc-table'); place.append(nth, of); top.append(place, facts, table);
  const row = (label) => { const d = el('div'), t = el('dt', '', label), v = el('dd'); d.append(t, v); facts.append(d); return { d, v, t }; }, lap = row('Davra'), clock = row('Vaqt'), best = row('Eng yaxshi davra');
  const note = el('p', 'rc-note'), num = el('div', 'rc-num'), wrong = el('p', 'rc-wrong', 'Teskari ketyapsiz'), nitro = el('div', 'rc-nitro'), nb = el('i'); nitro.append(el('span', '', 'Nitro' + key('Shift')), nb); note.setAttribute('role', 'status'); wrong.setAttribute('role', 'alert'); wrong.hidden = true;
  const touch = el('div', 'rc-touch'), tn = el('button', '', 'Nitro'), tr = el('button', '', 'Trassaga'); for (const t of ['pointerdown', 'pointerup', 'pointercancel', 'lostpointercapture']) tn.addEventListener(t, (e) => { e.preventDefault(); on.nitro(t === 'pointerdown'); }); tr.addEventListener('click', () => on.reset()); touch.append(tn, tr); touch.hidden = !game.touch;
  const garage = el('section', 'rc-garage'); garage.setAttribute('aria-label', 'Mashina tanlash'); garage.hidden = true;
  const results = el('section', 'rc-results'); results.setAttribute('aria-label', 'Poyga natijasi'); results.hidden = true;
  const panel = el('div', 'rc-race'); panel.append(top, nitro, wrong, touch); panel.hidden = true; ui.append(panel, note, num, garage, results); game.root.append(ui); game.root.classList.add('tg-race');

  // ---------- garage
  const G = {}; {
    const head = el('header'), h = el('h2'), about = el('p'); head.append(h, about); const box = el('div', 'rc-pick'), prev = el('button', 'rc-arrow', '‹'), next = el('button', 'rc-arrow', '›'), name = el('div', 'rc-name'), nm = el('b'), ty = el('span'); prev.setAttribute('aria-label', 'Oldingi mashina'); next.setAttribute('aria-label', 'Keyingi mashina'); name.append(nm, ty); box.append(prev, name, next);
    const bars = el('div', 'rc-bars'), colors = el('div', 'rc-colors'), go = el('button', 'rc-go', 'Tayyorman'), who = el('ul', 'rc-who'), left = el('p', 'rc-left'); garage.append(head, el('div', 'rc-side')); garage.lastChild.append(box, bars, colors, go, left, who);
    prev.addEventListener('click', () => on.pick(-1)); next.addEventListener('click', () => on.pick(1)); go.addEventListener('click', () => on.ready()); Object.assign(G, { h, about, prev, next, nm, ty, bars, colors, go, who, left, rows: {}, was: '' });
  }
  function openGarage({ title, about, colors, bars }) { garage.hidden = false; G.h.textContent = title; G.about.textContent = about; G.bars.replaceChildren(); for (const k of bars) { const r = el('div'), i = el('i'); r.append(el('span', '', k), i); G.bars.append(r); G.rows[k] = i; }
    G.colors.replaceChildren(...colors.map((c, i) => { const b = el('button'); b.style.setProperty('--c', c); b.setAttribute('aria-label', `Rang ${i + 1}`); b.addEventListener('click', () => on.color(i)); return b; })); }
  function showCar({ name, type, bars, color, one, busy }) { G.nm.textContent = name; G.ty.textContent = busy ? 'Yuklanmoqda' : type; for (const [k, v] of Object.entries(bars)) G.rows[k]?.style.setProperty('--v', v); [...G.colors.children].forEach((b, i) => b.classList.toggle('on', i === color)); G.prev.disabled = G.next.disabled = one; }
  function waiting({ ready, busy, seconds, list }) { const k = JSON.stringify([ready, busy, seconds, list]); if (k === G.was) return; G.was = k; G.go.textContent = ready ? 'Tayyor. Boshqalarni kutyapmiz' : 'Tayyorman' + key('Enter'); G.go.disabled = busy; G.go.classList.toggle('on', ready); G.left.textContent = `Start ${seconds} soniyadan keyin`; G.who.replaceChildren(...list.map((p) => { const l = el('li', p.ready ? 'on' : ''); l.append(el('span', '', p.name), el('small', '', p.ready ? p.car : 'tanlayapti')); return l; })); }

  // ---------- race
  const put = (e, t) => { if (e.textContent !== t) e.textContent = t; }; let shown = '', noteT = 0, numT = 0;
  function race({ n, count, lap: l, laps, ms, best: b, nitro: v, table: rows, wrong: w }) {
    put(nth, String(n)); put(of, `/${count}`); lap.d.hidden = laps < 2; best.d.hidden = laps < 2 || !Number.isFinite(b); put(lap.v, `${l}/${laps}`); put(clock.v, time(ms)); put(best.v, time(b)); nb.style.setProperty('--v', v); nitro.hidden = v === null; wrong.hidden = !w;
    const k = JSON.stringify(rows); if (k !== shown) { shown = k; table.replaceChildren(...rows.map((r) => { const e = el('li', r.me ? 'me' : r.out ? 'out' : ''); e.append(el('i', '', String(r.n)), el('span', '', r.name), el('small', '', r.text)); return e; })); }
  }
  function say(text, good = null, s = 2.4) { note.textContent = text; note.className = 'rc-note on' + (good === null ? '' : good ? ' good' : ' bad'); noteT = s; }
  function count(t) { num.textContent = t; num.classList.remove('on'); void num.offsetWidth; num.classList.toggle('on', t !== ''); numT = t === 'Ketdik!' ? 1 : 9; }

  // ---------- results
  function finish({ title, about, rows, wait }) {
    results.hidden = false; const h = el('h2', '', title), p = el('p', '', about), t = el('table'), head = el('tr'); for (const c of ['', 'Haydovchi', 'Mashina', 'Eng yaxshi davra', 'Vaqt', 'Ochko']) head.append(el('th', '', c)); t.append(head);
    for (const r of rows) { const e = el('tr', r.me ? 'me' : ''); e.append(el('td', '', r.n ? String(r.n) : '–'), el('td', '', r.name), el('td', '', r.car), el('td', '', time(r.best)), el('td', '', r.text), el('td', '', r.points ? '+' + r.points : '')); t.append(e); } results.replaceChildren(h, p, t, el('p', 'rc-wait', wait));
  }
  return { ui, openGarage, showCar, waiting, race, say, count, finish, time, gap,
    mode(m) { garage.hidden = m !== 'garage'; game.root.classList.toggle('tg-race-menu', m === 'garage' || m === 'results'); panel.hidden = m !== 'race' && m !== 'count' && m !== 'done'; if (m !== 'results') results.hidden = true; if (m === 'results') num.classList.remove('on'); },
    step(dt) { if (noteT > 0 && (noteT -= dt) <= 0) note.classList.remove('on'); if (numT < 5 && numT > 0 && (numT -= dt) <= 0) num.classList.remove('on'); },
    dispose() { ac.abort(); ui.remove(); css.remove(); game.root.classList.remove('tg-race', 'tg-race-menu'); } };
}
