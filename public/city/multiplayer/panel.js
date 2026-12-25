// Chat lines, the chat box, the list of who is online in the pause menu, and the quick list on Z.
// Text from players is only ever set as text, never as HTML.
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text) e.textContent = text; return e; };

export function createPanel({ game, base, onSay, onVisit, people }) {
  const hud = game.hud, view = hud.parentElement.querySelector('.tg-view'), css = el('link'); css.rel = 'stylesheet'; css.href = new URL(base + 'multiplayer.css', document.baseURI).href; document.head.append(css);
  const chat = el('div', 'mp-chat'), log = el('div', 'mp-log'), form = el('form', 'mp-form'), input = el('input'), board = el('div', 'mp-board'); let on = false, name = '';
  log.setAttribute('role', 'log'); log.setAttribute('aria-label', 'Suhbat'); input.maxLength = 160; input.placeholder = 'Hammaga yozish'; input.setAttribute('aria-label', 'Hammaga xabar'); input.autocomplete = 'off'; form.hidden = board.hidden = true;
  form.append(input); chat.append(log, form); hud.append(chat, board);

  // ---------- chat: Enter (T is the telephone, phone/)
  const back = () => view.focus();
  const write = (open) => { form.hidden = !open; chat.classList.toggle('mp-open', open); if (open) { for (const k in game.keys) game.keys[k] = 0; input.value = ''; input.focus(); log.scrollTop = log.scrollHeight; } else back(); };
  function line(...parts) { const p = el('p'); p.append(...parts); log.append(p); while (log.children.length > 50) log.firstChild.remove(); log.scrollTop = log.scrollHeight; setTimeout(() => p.classList.add('mp-old'), 12000); return p; }
  const note = (t) => line(t).classList.add('mp-note');
  const keys = (e) => {
    if (!game.started || e.repeat || e.isComposing || !form.hidden || !on || game.menu.open || /^(INPUT|TEXTAREA|BUTTON|A|SUMMARY)$/.test(document.activeElement?.tagName)) return;
    if (e.code === 'Enter') { e.preventDefault(); write(true); } else if (e.code === 'KeyZ') quick();
  };
  addEventListener('keydown', keys);
  for (const t of ['keydown', 'keyup']) form.addEventListener(t, (e) => { e.stopPropagation(); if (t === 'keydown' && e.key === 'Escape') write(false); }); // typing must not drive the car
  form.addEventListener('submit', (e) => { e.preventDefault(); const m = input.value.trim(); if (m) onSay(m); write(false); });

  // ---------- who is here: how far, and how badly the police want them
  const away = (p) => { const m = game.player?.position; if (!p.here || !m) return 'hali kirmagan'; const d = Math.hypot(p.x - m.x, p.z - m.z); return d < 950 ? `${Math.round(d / 10) * 10} m` : `${(d / 1000).toFixed(1).replace('.', ',')} km`; }, stars = (p) => '★'.repeat(p.wanted || 0);
  const near = () => { const m = game.player?.position, far = (p) => (p.here && m ? Math.hypot(p.x - m.x, p.z - m.z) : 1e9); return people().sort((a, b) => far(a) - far(b)); };
  let boardT = 0; function quick() { board.hidden = !board.hidden; clearTimeout(boardT); if (!board.hidden) { paintBoard(); boardT = setTimeout(() => (board.hidden = true), 8000); } }
  function paintBoard() { const all = near(), row = (a, b, c, cls) => { const r = el('p', cls); r.append(el('b', '', a), el('em', '', b), el('span', '', c)); return r; }; board.replaceChildren(el('h3', '', `Onlayn: ${all.length + 1}`), row(name, '★'.repeat(game.police?.wanted || 0), 'siz', 'mp-me'), ...all.slice(0, 12).map((p) => row(p.name, stars(p), away(p)))); if (all.length > 12) board.append(el('p', '', `va yana ${all.length - 12} kishi`)); }

  // The list is rebuilt only when somebody comes or goes, so a button is not replaced under the finger.
  let shown = ''; const rows = new Map(), tab = game.menu.tab('online', { title: 'Onlayn', order: 30, show: () => refresh() }), side = el('div', 'mp-side'), list = el('div', 'mp-list'), me = el('h3'), about = el('p'), talk = el('button', '', 'Hammaga yozish');
  list.setAttribute('aria-label', 'Oʻyindagilar'); talk.type = 'button'; talk.onclick = () => { game.menu.close(); write(true); }; side.append(me, about, talk); tab.pane.append(side, list);
  function refresh() {
    const all = people(); tab.title(on ? `Onlayn ${all.length + 1}` : 'Onlayn'); if (!board.hidden) paintBoard(); if (game.menu.current !== 'online') return; talk.disabled = !on; const key = JSON.stringify([on, name, all.map((p) => [p.id, p.name])]);
    if (key !== shown) {
      shown = key; rows.clear(); list.replaceChildren(); me.textContent = on ? name : 'Aloqa yoʻq'; about.textContent = !on ? 'Server bilan aloqa yoʻq. Oʻzi qayta ulanadi.' : all.length ? `Shaharda siz bilan birga ${all.length + 1} kishi.` : 'Hozircha boshqa hech kim yoʻq. Doʻstingizga oʻyin manzilini yuboring.';
      for (const p of all) { const r = el('div', 'mp-row'), t = el('div'), b = el('button', '', 'Yoniga borish'), far = el('span'); b.type = 'button'; t.append(el('b', '', p.name), far); b.onclick = () => { game.menu.close(); onVisit(p.id); }; const mute = el('button'); mute.type = 'button'; mute.hidden = true; mute.onclick = () => { const v = game.voiceChat; v.mute(p.id, !v.muted(p.id)); refresh(); }; r.append(t, mute, b); list.append(r); rows.set(p.id, { far, b, mute }); }
    }
    for (const p of all) { const r = rows.get(p.id); r.b.disabled = !p.here; r.far.textContent = [away(p), stars(p)].filter(Boolean).join('  '); const v = game.voiceChat; r.mute.hidden = !v?.hasMic?.(p.id); r.mute.textContent = v?.muted?.(p.id) ? 'Ovozini yoqish' : 'Ovozini oʻchirish'; }
  }
  return {
    refresh, note, said: (from, m, mine) => line(el('b', mine ? 'mp-me' : '', from + ': '), m),
    online(n) { on = true; name = n; note(`Onlaynsiz: ${n}`); refresh(); }, offline(full) { if (on || full) note(full ? 'Server toʻla, birozdan keyin qayta urinadi' : 'Aloqa uzildi, qayta ulanmoqda'); on = false; board.hidden = true; refresh(); },
    dispose() { removeEventListener('keydown', keys); clearTimeout(boardT); css.remove(); chat.remove(); board.remove(); tab.remove(); },
  };
}
