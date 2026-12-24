// Everything written on the screen during a match. Names come from players: only ever set as text.
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text !== undefined) e.textContent = text; return e; };
export const COLOR = ['#ffb14a', '#6db7ff'];
export const clockText = (s) => { s = Math.max(0, Math.ceil(s)); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`; };

export function createHud({ game, base }) {
  const css = el('link'); css.rel = 'stylesheet'; css.href = base + 'shooting.css'; document.head.append(css); const root = el('div', 'sh'); root.style.setProperty('--a', COLOR[0]); root.style.setProperty('--b', COLOR[1]); game.hud.append(root); game.root.classList.add('sh-on');
  const top = el('div', 'sh-top'), feed = el('div', 'sh-feed'), big = el('div', 'sh-big'), info = el('div', 'sh-info'), act = el('div', 'sh-act'), watch = el('div', 'sh-watch'), gear = el('div', 'sh-gear'), table = el('div', 'sh-table'), touch = el('div', 'sh-touch'); big.setAttribute('role', 'status'); big.append(el('b'), el('span')); act.append(el('div'), el('i')); for (const e of [act, watch, table]) e.hidden = true; root.append(top, feed, big, info, act, watch, gear, table, touch);
  let bigT = 0, lines = [], was = {}; const once = (k, v, f) => { const s = JSON.stringify(v); if (was[k] === s) return; was[k] = s; f(v); };
  const men = (list, c) => { const d = el('div', 'sh-men'); d.style.setProperty('--c', c); for (const on of list) d.append(el('i', on ? '' : 'off')); return d; };
  return {
    root,
    /** { a, b: { score, men: [alive...] }, time, hot, note } or, without teams, { left, right, time, note } */
    top(v) { once('top', v, () => { top.replaceChildren(); const t = el('div', 'sh-t' + (v.hot ? ' hot' : '')); t.append(el('b', '', v.time), el('small', '', v.note || '')); if (v.a) { const a = el('div', 'sh-a'), b = el('div', 'sh-b'); a.append(men(v.a.men, COLOR[0]), el('b', '', v.a.score)); b.append(el('b', '', v.b.score), men(v.b.men, COLOR[1])); top.append(a, t, b); } else { const a = el('div'), b = el('div'); a.append(el('b', '', v.left[0]), el('span', '', v.left[1])); b.append(el('b', '', v.right[0]), el('span', '', v.right[1])); top.append(a, t, b); } }); },
    feed(a, how, b, mine) { const p = el('p', mine ? 'me' : ''); if (a) p.append(el('span', a[1], a[0])); p.append(el('em', '', how)); if (b) p.append(el('span', b[1], b[0])); feed.append(p); lines.push([p, 7]); if (lines.length > 6) lines.shift()[0].remove(); },
    say(title, sub = '', s = 3) { big.firstChild.textContent = title; big.lastChild.textContent = sub; big.classList.add('on'); bigT = s; },
    info(money, rows) { once('info', [money, rows], () => { info.replaceChildren(); if (money !== null) info.append(el('strong', '', money)); for (const r of rows) { const s = el('span'); if (r[1]) s.append(el('kbd', '', r[1])); s.append(r[0]); info.append(s); } }); },
    act(text, key = 'F', v = null) { once('act', [text, key, v === null ? null : Math.round(v * 50)], () => { act.hidden = !text; if (!text) return; const d = act.firstChild; d.replaceChildren(); if (key && !game.touch) d.append(el('kbd', '', key)); d.append(text); act.lastChild.style.display = v === null ? 'none' : ''; act.lastChild.style.setProperty('--v', v ?? 0); }); },
    gear(list) { once('gear', list, () => { gear.replaceChildren(...list.map(([n, v]) => { const s = el('span', '', n + ' '); s.append(el('b', '', v)); return s; })); }); },
    watching(name, mate) { watch.hidden = name === null || name === undefined; if (!watch.hidden) { watch.replaceChildren(el('b', '', name), el('small', '', `${mate ? 'Sherigingizni' : 'Raqibni'} kuzatyapsiz. ${game.touch ? '' : 'Sichqoncha tugmasi: keyingisi'}`)); } },
    /** blocks: [{ title, color, head: [...], rows: [{ cells, me, off }] }] */
    table(blocks) { table.hidden = !blocks; if (!blocks) return; once('table', blocks, () => { table.replaceChildren(); for (const b of blocks) { const h = el('h2', '', b.title); if (b.color) h.style.color = b.color; const t = el('table'), tr = el('tr'); for (const c of b.head) tr.append(el('th', '', c)); t.append(tr); for (const r of b.rows) { const q = el('tr', `${r.me ? 'me' : ''} ${r.off ? 'off' : ''}`); for (const c of r.cells) q.append(el('td', '', c)); t.append(q); } table.append(h, t); } }); },
    button(text, f) { const b = el('button', '', text); b.type = 'button'; b.addEventListener('click', f); touch.append(b); return b; },
    step(dt) { if (bigT > 0 && (bigT -= dt) <= 0) big.classList.remove('on'); lines = lines.filter((l) => { l[1] -= dt; if (l[1] < 0.5) l[0].classList.add('old'); if (l[1] <= 0) l[0].remove(); return l[1] > 0; }); },
    dispose() { root.remove(); css.remove(); game.root.classList.remove('sh-on'); },
  };
}

/** The shop before a round. Works with number keys (the mouse belongs to the view) and with a finger. */
export function createShop({ hud, combat, gear, buy, me }) {
  const CATS = [['Toʻpponchalar', (w) => w.slot === 2], ['Avtomat va miltiqlar', (w) => w.slot === 3], ['Avtomatlar', (w) => w.slot === 4], ['Uzoq masofa', (w) => w.slot === 5], ['Granatalar', (w) => w.slot === 6], ['Himoya', null]], box = el('div', 'sh-buy'); box.hidden = true; box.setAttribute('role', 'dialog'); box.setAttribute('aria-label', 'Qurol xaridi'); hud.root.append(box); let cat = -1, was = '';
  const list = () => { const p = me(); if (!p) return []; return cat === 5 ? Object.entries(gear).filter(([, g]) => g.side === undefined || g.side === p.side).map(([id, g]) => ({ id, name: g.name, price: id === 'helmet' && p.vest >= 100 && !p.helmet ? 350 : g.price, have: id === 'kit' ? p.kit : id === 'vest' ? p.vest >= 100 : p.helmet && p.vest >= 100 })) : Object.entries(combat.WEAPONS).filter(([, w]) => w.price && CATS[cat][1](w)).map(([id, w]) => ({ id, name: w.name, price: w.price, have: p.has.includes(id) })); };
  function paint() { const p = me(); if (box.hidden || !p) return; const L = cat < 0 ? null : list(), s = JSON.stringify([cat, p.money, L]); if (s === was) return; was = s; const h = el('header'); h.append(el('h2', '', cat < 0 ? 'Xarid' : CATS[cat][0]), el('b', '', `${p.money} soʻm`)); const g = el('div', 'sh-cats');
    const add = (i, name, price, off, have, f) => { const b = el('button', have ? 'have' : ''); b.type = 'button'; b.disabled = off; b.append(el('kbd', '', i), el('span', '', name)); if (price) b.append(el('em', '', price)); b.addEventListener('click', f); g.append(b); };
    if (cat < 0) CATS.forEach(([n], i) => add(i + 1, n, '', false, false, () => { cat = i; paint(); })); else L.forEach((q, i) => add(i + 1, q.name, q.price, q.have || q.price > p.money, q.have, () => pick(i))); box.replaceChildren(h, g, el('footer', '', cat < 0 ? 'Raqamni bosing. B: yopish' : '0: orqaga. B: yopish')); }
  const pick = (i) => { const q = list()[i]; if (q && !q.have && q.price <= me().money) buy(q.id); };
  return { get open() { return !box.hidden; }, toggle(v = box.hidden) { box.hidden = !v; cat = -1; was = ''; paint(); }, paint,
    key(code) { const n = /^(?:Digit|Numpad)(\d)$/.exec(code)?.[1]; if (n === undefined) { if (code === 'Backspace') { cat = -1; paint(); return true; } return false; } if (n === '0') { if (cat < 0) box.hidden = true; cat = -1; } else if (cat < 0) { if (CATS[n - 1]) cat = n - 1; } else pick(n - 1); paint(); return true; } };
}
