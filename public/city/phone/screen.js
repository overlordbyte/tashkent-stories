// How the telephone looks: a case at the lower right with a dark atlas behind the apps. Built when it opens, changed only when its page changes; closed it costs nothing.
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text !== undefined) e.textContent = text; return e; };
const NS = 'http://www.w3.org/2000/svg';

/** White lines on a square of 34: `lines` are lists of points, `rounds` are [x, y, radius] */
export function icon(lines = [], rounds = []) {
  const s = document.createElementNS(NS, 'svg'); s.setAttribute('viewBox', '0 0 34 34'); s.setAttribute('aria-hidden', 'true');
  for (const l of lines) { const p = document.createElementNS(NS, 'path'); p.setAttribute('d', 'M' + l.map((q) => q.join(' ')).join('L')); s.append(p); }
  for (const [x, y, r] of rounds) { const c = document.createElementNS(NS, 'circle'); c.setAttribute('cx', x); c.setAttribute('cy', y); c.setAttribute('r', r); s.append(c); }
  return s;
}
/** Atlas, the silk with flowing lozenges, very dark so that everything on it can be read. Drawn once, when the telephone is first opened */
function cloth() {
  const W = 154, H = 295, c = el('canvas'); c.width = W; c.height = H; const g = c.getContext('2d'), im = g.createImageData(W, H), cl = (v) => Math.min(1, Math.max(0, v)), base = [0.045, 0.085, 0.105], to = [[0.09, 0.31, 0.31], [0.36, 0.22, 0.09], [0.34, 0.1, 0.1]];
  for (let j = 0; j < H; j++) for (let i = 0; i < W; i++) {
    const u = ((i + 0.5) / W) * 3, x = (u % 1) - 0.5, y = (((j + 0.5) / H) * 5 + (Math.floor(u) % 2 ? 0.5 : 0)) % 1 - 0.5, run = (Math.sin(i * 1.7) + Math.cos(i * 3.1)) * 0.035, d = Math.abs(x) * 1.15 + Math.abs(y + run); // threads dyed before weaving: the edges run
    const k = (lo, hi) => cl((d - lo) / 0.035) * cl((hi - d) / 0.035), w = [k(0.36, 0.52), k(0.2, 0.3), k(-1, 0.1)], calm = Math.min(1, (0.12 + Math.min(0.5, Math.max(0, (j - 96) / 30))) * Math.min(1, Math.max(0.2, (285 - j) / 24)) * 1.5), n = (j * W + i) * 4;
    for (let q = 0; q < 3; q++) im.data[n + q] = 255 * (base[q] + calm * to.reduce((s, t, m) => s + (t[q] - base[q]) * w[m], 0)); im.data[n + 3] = 255;
  }
  g.putImageData(im, 0, 0); return `url(${c.toDataURL()})`;
}

export function createScreen({ game, base, on, pick, back, close, toggle }) {
  const css = el('link'); css.rel = 'stylesheet'; css.href = new URL('phone.css', new URL(base, document.baseURI)).href; document.head.append(css);
  const box = el('div', 'ph'), glass = el('div', 'ph-glass'), top = el('div', 'ph-top'), clock = el('b'), sky = el('span'), body = el('div', 'ph-body'), said = el('p', 'ph-said'), foot = el('div', 'ph-foot'), hint = el('span'), dark = el('div', 'ph-dark');
  box.setAttribute('role', 'dialog'); box.setAttribute('aria-label', 'Telefon'); box.inert = true; said.hidden = true; said.setAttribute('role', 'status');
  const bb = el('button', '', 'Orqaga'), bc = el('button', '', 'Yopish'); for (const b of [bb, bc]) b.type = 'button'; bb.onclick = back; bc.onclick = close; foot.append(...(game.touch ? [bb, bc] : [hint]));
  top.append(clock, sky); glass.append(top, body, said, foot); box.append(glass); game.root.append(box, dark);
  const toast = el('div', 'ph-toast'), who = el('b'), text = el('p'), key = el('small', '', game.touch ? 'Oʻqish uchun bosing' : 'T: telefon'); toast.append(who, text, key); toast.hidden = true; toast.setAttribute('role', 'status'); toast.onclick = () => toggle(true); game.root.append(toast);
  // fingers have no T: a small button beside the menu
  const tap = game.touch ? el('button', 'ph-key') : null, dot = el('em'); if (tap) { tap.type = 'button'; tap.setAttribute('aria-label', 'Telefon'); tap.append(icon([[[11, 4], [23, 4], [23, 30], [11, 30], [11, 4]], [[15, 26.5], [19, 26.5]]]), dot); dot.hidden = true; tap.onclick = () => toggle(); game.hud.append(tap); }
  let list = null, big = null, items = [], shape = '', drawn = false, words = '';

  const set = (e, t) => { if (e.textContent !== t) e.textContent = t; };
  function row(r, i) {
    const b = el('button', 'ph-row' + (r.off ? ' off' : '')); b.type = 'button'; b.tabIndex = -1; if (r.picture) { const p = el('img'); p.src = r.picture; p.alt = r.text; b.append(p); }
    const l = el('span', 'ph-line'); l.append(el('b', '', r.text)); const right = r.right || (r.more ? '›' : ''); if (right) l.append(el('em', '', right)); b.append(l); if (r.small) b.append(el('small', '', r.small)); b.onclick = () => pick(i); return b;
  }
  return {
    box, dark,
    show(open) { if (open && !drawn) { drawn = true; glass.style.backgroundImage = cloth(); } box.classList.toggle('on', open); box.inert = !open; if (!open && box.contains(document.activeElement)) game.root.querySelector('.tg-view')?.focus(); },
    drive(v) { box.classList.toggle('drive', v); },
    /** the table of apps */
    home(apps, time, hello) {
      const s = 'home ' + apps.map((a) => a.id + a.n).join(); set(clock, time); if (s === shape) { set(big, time); return; } shape = s; items = []; big = el('div', 'ph-big', time); const g = el('div', 'ph-apps'); list = el('div', 'ph-list ph-home');
      apps.forEach((a, i) => { const b = el('button', 'ph-app'), ic = el('i'); b.type = 'button'; b.tabIndex = -1; ic.style.background = typeof a.colour === 'number' ? '#' + a.colour.toString(16).padStart(6, '0') : a.colour; ic.append(icon(a.lines, a.rounds)); if (a.n > 0) ic.append(el('u', '', a.n)); b.append(ic, el('span', '', a.name)); b.onclick = () => pick(i); items.push(b); g.append(b); });
      list.append(big, el('p', 'ph-hello', hello), g); body.replaceChildren(list); if (hint) set(hint, 'Strelkalar, Enter    T: yopish');
    },
    page(p, time, fresh) {
      const s = JSON.stringify([p.title, p.note, p.rows.map((r) => [r.text, r.small, r.right, r.more, r.off, r.picture])]); set(clock, time); if (s === shape) return; const y = fresh || !list ? 0 : list.scrollTop; shape = s; items = p.rows.map(row); list = el('div', 'ph-list'); list.append(...items);
      const h = el('header'); h.append(el('h2', '', p.title)); if (p.note) h.append(el('p', '', p.note)); body.replaceChildren(h, list); list.scrollTop = y; set(hint, 'Enter: tanlash    Backspace: orqaga');
    },
    /** the chosen one is lit, and the list moves so far that it can be seen */
    at(i, move) { items.forEach((b, n) => b.classList.toggle('at', n === i && !game.touch)); const b = items[i]; if (!move || !b || !list) return; const a = list.getBoundingClientRect(), q = b.getBoundingClientRect(); if (q.bottom > a.bottom) list.scrollTop += q.bottom - a.bottom + 4; else if (q.top < a.top) list.scrollTop -= a.top - q.top + 4; },
    again() { shape = ''; }, sky(t) { set(sky, t); },
    said(t) { if (t === words) return; words = t; said.hidden = !t; said.textContent = t; },
    toast(m) { toast.hidden = !m; if (m) { who.textContent = m[0]; text.textContent = m[1]; } },
    dot(n) { if (!tap) return; dot.hidden = !n; if (n) set(dot, String(n)); }, able(v) { if (tap) tap.hidden = !v; },
    dispose() { css.remove(); box.remove(); dark.remove(); toast.remove(); tap?.remove(); },
  };
}
