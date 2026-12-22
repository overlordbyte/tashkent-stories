// Chat lines, the chat box and the list of who is online. Text from players is only ever set as text, never as HTML.
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text) e.textContent = text; return e; };

export function createPanel({ game, base, onSay, onVisit, people }) {
  const hud = game.hud, css = el('link'); css.rel = 'stylesheet'; css.href = new URL(base + 'multiplayer.css', document.baseURI).href; document.head.append(css);
  const chat = el('div', 'mp-chat'), log = el('div', 'mp-log'), form = el('form', 'mp-form'), input = el('input'), list = el('section', 'mp-list'), tools = hud.querySelector('.tg-tools'), who = el('button', '', 'Onlayn'), talk = el('button', '', 'Yozish');
  log.setAttribute('role', 'log'); log.setAttribute('aria-label', 'Suhbat'); input.maxLength = 160; input.placeholder = 'Hammaga yozish'; input.setAttribute('aria-label', 'Hammaga xabar'); input.autocomplete = 'off'; form.hidden = list.hidden = true; list.setAttribute('aria-label', 'Oʻyindagilar'); who.type = talk.type = 'button';
  form.append(input); chat.append(log, form); hud.append(chat, list); tools.append(who, talk); let on = false, name = '';

  const back = () => hud.parentElement.querySelector('.tg-view').focus();
  const write = (open) => { form.hidden = !open; chat.classList.toggle('mp-open', open); if (open) { for (const k in game.keys) game.keys[k] = 0; input.value = ''; input.focus(); log.scrollTop = log.scrollHeight; } else back(); };
  function line(...parts) { const p = el('p'); p.append(...parts); log.append(p); while (log.children.length > 50) log.firstChild.remove(); log.scrollTop = log.scrollHeight; setTimeout(() => p.classList.add('mp-old'), 12000); return p; }
  const keys = (e) => { if (!game.started || e.repeat || e.isComposing || (e.code !== 'Enter' && e.code !== 'KeyT') || !form.hidden || !on || hud.parentElement.querySelector('.tg-big')?.hidden === false) return; if (/^(INPUT|TEXTAREA|BUTTON|A|SUMMARY)$/.test(document.activeElement?.tagName)) return; e.preventDefault(); write(true); };
  addEventListener('keydown', keys);
  for (const t of ['keydown', 'keyup']) form.addEventListener(t, (e) => { e.stopPropagation(); if (t === 'keydown' && e.key === 'Escape') write(false); }); // typing must not drive the car
  form.addEventListener('submit', (e) => { e.preventDefault(); const m = input.value.trim(); if (m) onSay(m); write(false); });
  talk.onclick = () => (on ? write(form.hidden) : note('Hozir aloqa yoʻq')); who.onclick = () => { list.hidden = !list.hidden; refresh(true); back(); };
  // The list is rebuilt only when somebody comes or goes, so a button is not replaced under the finger.
  let shown = ''; const rows = new Map();
  function refresh() {
    const all = people(); who.textContent = on ? `Onlayn: ${all.length + 1}` : 'Aloqa yoʻq'; if (list.hidden) return; const key = JSON.stringify([on, name, all.map((p) => [p.id, p.name])]);
    if (key !== shown) { shown = key; rows.clear(); list.replaceChildren(el('h2', '', 'Oʻyindagilar')); if (!on) list.append(el('p', '', 'Server bilan aloqa yoʻq. Oʻzi qayta ulanadi.')); else { list.append(el('p', '', `Siz: ${name}`)); if (!all.length) list.append(el('p', '', 'Hozircha boshqa hech kim yoʻq. Doʻstingizga oʻyin manzilini yuboring.')); }
      for (const p of all) { const r = el('div', 'mp-row'), t = el('div'), b = el('button', '', 'Yoniga borish'), far = el('span'); b.type = 'button'; t.append(el('b', '', p.name), far); b.onclick = () => { list.hidden = true; onVisit(p.id); back(); }; r.append(t, b); list.append(r); rows.set(p.id, { far, b }); } }
    const m = game.player?.position; for (const p of all) { const r = rows.get(p.id), d = p.here && m ? Math.hypot(p.x - m.x, p.z - m.z) : 0; r.b.disabled = !p.here; const t = !p.here ? 'hali kirmagan' : d < 950 ? `${Math.round(d / 10) * 10} m` : `${(d / 1000).toFixed(1).replace('.', ',')} km`; r.far.textContent = t + (p.wanted ? `, ${'★'.repeat(p.wanted)}` : ''); }
  }
  const note = (t) => line(t).classList.add('mp-note');
  return {
    refresh, note, said: (from, m, mine) => line(el('b', mine ? 'mp-me' : '', from + ': '), m),
    online(n) { on = true; name = n; note(`Onlaynsiz: ${n}`); refresh(); }, offline(full) { if (on || full) note(full ? 'Server toʻla, birozdan keyin qayta urinadi' : 'Aloqa uzildi, qayta ulanmoqda'); on = false; refresh(); },
    dispose() { removeEventListener('keydown', keys); css.remove(); chat.remove(); list.remove(); who.remove(); talk.remove(); },
  };
}
