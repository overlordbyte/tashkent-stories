// The screens for playing with friends: a tab in the pause menu (open games, a new one, the room), and on the play screen
// the invitation, the count, the table and the voice marks. All facts come from game.modes and game.voiceChat; nothing is decided here.
// Plugin of game.js: "games/screens.js", after games/games.js. Names come from players, so they are only ever set as text.
const el = (tag, cls, text, ...kids) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text !== undefined && text !== null) e.textContent = text; e.append(...kids); return e; };
const MIC = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><rect x="9" y="3" width="6" height="11" rx="3" fill="currentColor"/><path d="M5 11a7 7 0 0 0 14 0M12 18v3"/></svg>';
const PHASE = { lobby: 'Yigʻilmoqda', load: 'Boshlanmoqda', play: 'Oʻyin ketyapti', end: 'Tugadi' };

export async function create({ game, base }) {
  const M = game.modes; if (!M) return { step() {} }; M.screens = true;
  const css = el('link'), ac = new AbortController(), offs = []; css.rel = 'stylesheet'; css.href = new URL(base + 'screens.css', document.baseURI).href; document.head.append(css);
  const button = (text, f, cls = '') => { const b = el('button', cls, text); b.type = 'button'; b.addEventListener('click', f); return b; };
  const modeOf = (id) => M.modes.find((m) => m.id === id), online = () => M.rooms && M.online;

  // ---------- the tab
  let picked = null, options = {}, open = true, dirty = false, said = '', copied = false;
  let tab = null; // appears with the first mode: without one there is nothing to open
  const need = () => { if (!tab && M.modes.length) tab = game.menu.tab('friends', { title: 'Doʻstlar bilan', order: 15, show: () => { said = ''; copied = false; paint(true); } }); return !!tab; };
  const value = (o, v) => { const q = o.values.find((q) => (q !== null && typeof q === 'object' ? q.value : q) === v); return q !== null && typeof q === 'object' ? q.label : v === true ? 'Ha' : v === false ? 'Yoʻq' : String(v); };
  const plain = (o) => o.values.map((q) => (q !== null && typeof q === 'object' ? q.value : q));
  const start = (o) => o.default ?? plain(o)[0];
  const row = (box, id, label, get, turn) => (turn ? game.menu.row(box, { id, label, value: get, turn }) : box.append(el('div', 'tg-row', undefined, el('span', '', label), el('b', '', get()))));
  function optionRows(box, mode, now, set) { for (const o of mode.options) row(box, 'gs-o-' + o.key, o.label, () => value(o, now()[o.key] ?? start(o)), set && ((by) => { const all = plain(o), i = all.indexOf(now()[o.key] ?? start(o)); set(o.key, all[(i + by + all.length) % all.length]); })); }

  function outside(left, right) { // not in a room: make one, or go into one
    const mode = modeOf(picked) || M.modes[0]; picked = mode?.id;
    left.append(el('h3', '', 'Yangi oʻyin ochish')); if (!mode) left.append(el('p', '', 'Oʻyin turlari hali yuklanmadi.'));
    else {
      const list = el('div', 'gs-modes'); for (const m of M.modes) { const b = button('', () => { picked = m.id; options = {}; paint(true); }, 'gs-mode'); b.id = 'gs-m-' + m.id; b.setAttribute('aria-pressed', m === mode); b.append(el('b', '', m.title), el('span', '', m.about || ''), el('small', '', m.min === m.max ? `${m.max} kishi` : `${m.min}-${m.max} kishi`)); list.append(b); }
      const set = el('div', 'tg-set'); optionRows(set, mode, () => options, (k, v) => { options[k] = v; }); row(set, 'gs-open', 'Kimlar kira oladi', () => (open ? 'Hamma' : 'Faqat taklif bilan'), () => { open = !open; });
      const go = button('Oʻyinni ochish', () => { M.rooms.create({ mode: mode.id, options: { ...options }, open }); }, 'gs-main'); go.id = 'gs-create'; left.append(list, set, go);
    }
    const inv = M.rooms.invites; if (inv.length) { right.append(el('h3', '', 'Sizni taklif qilishdi')); for (const v of inv) right.append(line(`${v.title || 'Oʻyin'}: ${v.name}`, `${v.by} taklif qildi`, button('Kirish', () => M.rooms.join(v.code)))); }
    right.append(el('h3', '', 'Ochiq oʻyinlar')); const all = M.rooms.list(); if (!all.length) right.append(el('p', '', 'Hozircha ochiq oʻyin yoʻq. Birinchisini siz oching.'));
    for (const q of all) { const b = button('Kirish', () => M.rooms.join(q.code)); b.disabled = q.phase === 'load' || q.phase === 'play' || q.count >= q.max; right.append(line(`${q.title || q.mode}: ${q.name}`, `${q.count} / ${q.max} kishi, ${q.count >= q.max ? 'toʻla' : (PHASE[q.phase] || '').toLowerCase()}`, b)); }
    const f = el('form', 'gs-code'), i = el('input'); i.placeholder = 'Xona kodi'; i.setAttribute('aria-label', 'Xona kodi'); i.maxLength = 8; i.autocomplete = 'off'; const s = el('button', '', 'Kod bilan kirish'); s.type = 'submit'; f.append(i, s); f.addEventListener('submit', (e) => { e.preventDefault(); if (i.value.trim()) M.rooms.join(i.value); }); right.append(f);
  }
  const line = (title, sub, ...b) => el('div', 'gs-line', undefined, el('div', '', undefined, el('b', '', title), el('span', '', sub)), ...b);

  function inside(left, right, r) { // in a room: who is here, what is played, start
    const R = M.rooms, mode = modeOf(r.mode), my = game.online?.me?.id ?? r.members.find((m) => m.id === M.match?.me)?.id, host = R.host, me = r.members.find((m) => (my !== undefined ? m.id === my : false)), lobby = r.phase === 'lobby', max = Math.min(16, mode?.max || 8);
    left.append(el('h3', '', r.name)); const set = el('div', 'tg-set'), change = host && lobby;
    row(set, 'gs-mode', 'Oʻyin', () => modeOf(r.mode)?.title || r.mode, change && M.modes.length > 1 ? (by) => { const all = M.modes.map((m) => m.id); R.setMode(all[(all.indexOf(r.mode) + by + all.length) % all.length]); } : null);
    if (mode) optionRows(set, mode, () => r.options, change ? (k, v) => R.setOptions({ [k]: v }) : null);
    row(set, 'gs-open', 'Kimlar kira oladi', () => (r.open ? 'Hamma' : 'Faqat taklif bilan'), host ? () => R.setOpen(!r.open) : null); row(set, '', 'Xona kodi', () => r.code); left.append(set);
    const acts = el('div', 'gs-acts');
    if (lobby && host) { const b = button('Boshlash', () => { const wait = r.members.some((m) => !m.ready && m.id !== r.host); if (wait && !b.sure) { b.sure = 1; b.textContent = 'Hamma tayyor emas. Baribir boshlash'; return; } R.start(wait); }, 'gs-main'); b.id = 'gs-start'; acts.append(b); }
    else if (lobby && me) { const b = button(me.ready ? 'Tayyor emasman' : 'Tayyorman', () => R.ready(!me.ready), me.ready ? '' : 'gs-main'); b.id = 'gs-ready'; acts.append(b); } else if (!lobby) acts.append(el('p', '', PHASE[r.phase]));
    const link = button(copied ? 'Havola nusxalandi' : 'Havolani nusxalash', async () => { try { await navigator.clipboard.writeText(M.address()); copied = true; link.textContent = 'Havola nusxalandi'; } catch { said = M.address(); paint(true); } }); link.id = 'gs-link'; const out = button('Xonadan chiqish', () => R.leave()); out.id = 'gs-leave'; acts.append(link, out); left.append(acts, el('p', 'gs-hint', 'Havolani doʻstingizga yuboring, u ochsa toʻgʻri shu xonaga kiradi.'));

    right.append(el('h3', '', `Oʻyinchilar ${r.members.length} / ${max}`)); const T = mode?.teams, groups = T ? Array.from({ length: T.count }, (_, i) => i) : [null];
    for (const g of groups) {
      const box = el('div', 'gs-team'); if (g !== null) { const h = el('div', 'gs-line gs-head t' + g, undefined, el('b', '', T.names?.[g] || `${g + 1}-jamoa`)); if (lobby && me && me.team !== g) { const b = button('Shu jamoaga oʻtish', () => R.team(g)); b.id = 'gs-t-' + g; h.append(b); } box.append(h); }
      for (const m of r.members) if (g === null || m.team === g) {
        const l = line(m.name + (m === me ? ' (siz)' : ''), m.id === r.host ? 'xona egasi' : lobby ? (m.ready ? 'tayyor' : 'kutilmoqda') : `${m.score} ochko`); if (m.ready || m.id === r.host) l.classList.add('ok'); const v = voiceButton(m, me); if (v) l.append(v); if (host && m !== me && m.id !== r.host) { const k = button('Chiqarish', () => R.kick(m.id)); k.id = 'gs-k-' + m.id; l.append(k); } box.append(l); } right.append(box);
    }
    const free = [...(game.online?.players?.values?.() || [])].filter((p) => !r.members.some((m) => m.id === p.id)); if (r.members.length < max) { right.append(el('h3', '', 'Taklif qilish')); if (!free.length) right.append(el('p', '', 'Onlayn boshqa oʻyinchi yoʻq. Havolani yuboring.')); }
    if (r.members.length < max) for (const p of free.slice(0, 40)) { const sent = invited.has(r.code + p.id), b = button(sent ? 'Yuborildi' : 'Taklif qilish', () => { R.invite(p.id); invited.add(r.code + p.id); b.textContent = 'Yuborildi'; b.disabled = true; }); b.id = 'gs-i-' + p.id; b.disabled = sent; right.append(line(p.name, p.tag?.r ? 'boshqa xonada' : 'shaharda', b)); }
  }
  const invited = new Set();
  function voiceButton(m, me) { const v = game.voiceChat; if (!v || m === me || !v.hasMic?.(m.id)) return null; const b = button(v.muted(m.id) ? 'Ovozini yoqish' : 'Ovozini oʻchirish', () => { v.mute(m.id, !v.muted(m.id)); paint(true); }); b.id = 'gs-v-' + m.id; return b; }

  let was = ''; function paint(force = false) {
    if (!need()) return; const r = M.room; tab.title(r ? `Xona ${r.members.length}` : 'Doʻstlar bilan'); pill(); if (game.menu.current !== 'friends') return;
    const v = game.voiceChat, key = JSON.stringify([online(), r && { ...r, v: 0, data: 0 }, M.rooms?.list(), M.rooms?.invites, M.modes.map((m) => m.id), r && [...(game.online?.players?.values?.() || [])].map((p) => [p.id, p.name, p.tag?.r]), r && v?.people?.map((p) => [p.id, p.muted])]); if (!force && key === was) return; was = key;
    const typing = document.activeElement; if (!force && typing?.tagName === 'INPUT' && tab.pane.contains(typing)) { dirty = true; return; } dirty = false; // not under the player's fingers
    const id = tab.pane.contains(typing) ? typing.id : null, top = tab.pane.parentElement.scrollTop, left = el('div', 'gs-left'), right = el('div', 'gs-right');
    if (!online()) left.append(el('h3', '', 'Aloqa yoʻq'), el('p', '', 'Server bilan aloqa yoʻq. Oʻzi qayta ulanadi.')); else if (r) inside(left, right, r); else outside(left, right);
    if (said) left.append(el('p', 'gs-said', said)); tab.pane.replaceChildren(left, right); tab.pane.parentElement.scrollTop = top; if (id) document.getElementById(id)?.focus({ preventScroll: true });
  }

  // ---------- on the play screen
  const hud = el('div', 'gs'), card = el('button', 'gs-card'), note = el('button', 'gs-pill'), count = el('div', 'gs-count'), table = el('div', 'gs-table'), scores = el('div', 'mp-board gs-scores'), voice = el('div', 'gs-voice'); card.type = note.type = 'button'; count.setAttribute('aria-live', 'assertive'); table.setAttribute('role', 'status');
  card.hidden = note.hidden = count.hidden = table.hidden = scores.hidden = voice.hidden = true; hud.append(card, note, count, table, scores, voice); game.hud.append(hud);

  let asked = null, askT = 0; const key = (k) => (game.touch ? [] : [el('kbd', '', k)]);
  function invite(v) { asked = v; askT = 20; card.replaceChildren(el('b', '', `${v.by} sizni oʻyinga chaqiryapti`), el('span', '', [v.title, v.name].filter(Boolean).join(': ')), el('em', '', undefined, ...key('Y'), game.touch ? 'Kirish uchun bosing' : 'qoʻshilish')); card.hidden = false; }
  const accept = () => { if (!asked) return; const c = asked.code; asked = null; card.hidden = true; M.rooms.join(c); game.menu.show('friends'); };
  card.addEventListener('click', accept); note.addEventListener('click', () => game.menu.show('friends'));
  function pill() { const r = M.room, show = r && r.phase === 'lobby' && !M.match && table.hidden; note.hidden = !show; if (show) note.replaceChildren(el('b', '', modeOf(r.mode)?.title || 'Xona'), `${r.members.length} kishi, ${r.members.filter((m) => m.ready || m.id === r.host).length} tayyor`, ...(game.touch ? [] : [el('kbd', '', 'Esc')])); }

  let tick = null, endT = 0; const beep = (f, len) => { const c = game.audio; if (!c || c.state !== 'running' || game.quiet) return; const o = c.createOscillator(), g = c.createGain(), t = c.currentTime; o.type = 'square'; o.frequency.value = f; g.gain.setValueAtTime(0.05, t); g.gain.exponentialRampToValueAtTime(0.0001, t + len); o.connect(g).connect(c.destination); o.start(t); o.stop(t + len); };
  const word = (t) => { if (t === tick) return; tick = t; count.hidden = !t; count.textContent = t || ''; count.classList.remove('on'); if (t) { void count.offsetWidth; count.classList.add('on'); } };
  let goT = 0; function counting(dt) {
    const m = M.match, def = m && modeOf(m.mode); if (goT > 0) { if ((goT -= dt) <= 0) word(null); return; } if (!m || m.started || (def?.countdown ?? 4) === 0) { if (tick) word(null); return; }
    if (!m.startAt) return word('Yuklanmoqda'); const n = Math.ceil((m.startAt - m.now()) / 1000); if (n > 0 && String(n) !== tick) { word(String(n)); beep(440, 0.12); }
  }
  function result(r, m) {
    const cols = r.columns || [], many = Math.max(cols.length, ...(r.ranking || []).map((q) => q.cells?.length || 0)), names = new Map((m?.players || M.room?.members || []).map((p) => [p.id, p])), t = el('table'), head = el('tr'), T = modeOf(m?.mode)?.teams, my = game.online?.me?.id ?? m?.me;
    table.replaceChildren(el('h2', '', r.title || 'Natijalar')); if (r.teams?.length) { const box = el('div', 'gs-sum'); r.teams.forEach((q, i) => box.append(el('div', 't' + i, undefined, el('span', '', q.name || T?.names?.[i] || ''), el('b', '', String(q.score ?? ''))))); table.append(box); }
    if (cols.length) { head.append(el('th', '', ''), el('th', '', 'Oʻyinchi'), ...cols.map((c) => el('th', '', c)), el('th', '', '')); t.append(head); }
    for (const q of (r.ranking || []).slice(0, 16)) { const p = names.get(q.id), tr = el('tr', q.id === my ? 'me' : ''); tr.append(el('td', '', q.place ? String(q.place) : ''), el('td', '', p?.name || q.name || '?')); for (let i = 0; i < many; i++) tr.append(el('td', '', String(q.cells?.[i] ?? ''))); tr.append(el('td', '', q.text ?? (q.score !== undefined ? String(q.score) : ''))); t.append(tr); }
    table.append(t); table.hidden = false; endT = 11; pill();
  }
  function paintScores() { const m = M.match; if (!m) { scores.hidden = true; return; } const T = modeOf(m.mode)?.teams, my = game.online?.me?.id ?? m.me; scores.replaceChildren(el('h3', '', modeOf(m.mode)?.title || 'Oʻyin'), ...[...m.players].sort((a, b) => b.score - a.score).map((p) => el('p', (p.id === my ? 'mp-me ' : '') + (T ? 't' + p.team : ''), undefined, el('b', '', p.name), el('span', '', String(p.score))))); }

  // voice: a sign while my microphone is on, and who is speaking
  let heard = ''; function paintVoice() {
    const v = game.voiceChat; if (!v) return; const my = game.online?.me?.id, names = [...(v.live && v.speaking?.(my) ? [game.online?.me?.name] : []), ...v.people.filter((p) => p.speaking && !p.muted).map((p) => p.name)].slice(0, 5), k = JSON.stringify([!!v.live, names]); if (k === heard) return; heard = k; voice.hidden = !v.live && !names.length;
    const own = el('div', 'gs-mic' + (names.length && names[0] === game.online?.me?.name ? ' on' : '')); own.innerHTML = MIC; own.title = 'Mikrofon yoniq'; voice.replaceChildren(...(v.live ? [own] : []), ...names.map((n) => { const p = el('p'); p.innerHTML = MIC; p.append(n); return p; }));
  }

  addEventListener('keydown', (e) => {
    if (!game.started || e.repeat || /INPUT|TEXTAREA|SELECT/.test(e.target?.tagName) || game.menu.open) return;
    if (e.code === 'KeyY' && asked) { e.stopImmediatePropagation(); accept(); } else if (e.code === 'KeyZ' && M.match) { e.stopImmediatePropagation(); scores.hidden = !scores.hidden; paintScores(); }
  }, { signal: ac.signal, capture: true });

  offs.push(M.on('online', () => paint()), M.on('modes', () => paint()), M.on('list', () => paint()), M.on('room', () => { paint(); if (!scores.hidden) paintScores(); }), M.on('invite', (v) => { if (!M.match) invite(v); }), M.on('invites', (all) => { if (asked && !all.some((v) => v.code === asked.code)) { asked = null; card.hidden = true; } paint(); }),
    M.on('match', () => { game.root.classList.add('gs-match'); said = ''; table.hidden = card.hidden = true; asked = null; goT = 0; if (game.menu.current === 'friends') game.menu.close(); pill(); }), M.on('go', (m) => { if ((modeOf(m.mode)?.countdown ?? 4) !== 0) { word('Ketdik!'); goT = 0.9; beep(880, 0.4); } }),
    M.on('over', ({ why, result: r, match }) => { game.root.classList.remove('gs-match'); word(null); goT = 0; scores.hidden = true; if (why === 'end' && r) result(r, match); paint(); }),
    M.on('trouble', ({ text }) => { if (game.menu.open) { said = text; paint(true); } else game.say(text, 4); }));

  // voice settings, once the voice is there
  const rows = []; function voiceRows() {
    const v = game.voiceChat, box = game.menu.settings; if (rows.length || !v || !box) return;
    rows.push(game.menu.row(box, { id: 'gs-micro', label: 'Mikrofon (N)', value: () => (v.live ? 'Yoniq' : 'Oʻchiq'), turn: () => v.toggle() }), game.menu.row(box, { id: 'gs-near', label: 'Ovozli suhbat', value: () => (v.nearby === false ? 'Faqat xonadagilar' : 'Yaqindagi hamma'), turn() { v.nearby = v.nearby === false; } }),
      game.menu.row(box, { id: 'gs-vol', label: 'Suhbat balandligi', value: () => `${Math.round(v.volume * 100)}%`, turn(by) { const n = Math.round(v.volume * 4) + by; v.volume = (n > 6 ? 0 : n < 0 ? 6 : n) / 4; } })); offs.push(v.onChange(() => { rows[0].paint(); was = ''; paint(); }));
  }

  need(); let beat = 0;
  const me = {
    step(dt) { counting(dt); if (askT > 0 && (askT -= dt) <= 0) { asked = null; card.hidden = true; } if (endT > 0 && (endT -= dt) <= 0) { table.hidden = true; pill(); } if ((beat -= dt) < 0) { beat = 0.2; paintVoice(); voiceRows(); } },
    dispose() { clearInterval(slow); ac.abort(); offs.forEach((f) => f?.()); rows.forEach((r) => r.remove()); game.root.classList.remove('gs-match'); tab?.remove(); hud.remove(); css.remove(); M.screens = false; },
  };
  const slow = setInterval(() => { if (game.menu.current === 'friends') { if (dirty) was = ''; paint(); } }, 700); // the world may stand still behind the menu
  return me;
}
