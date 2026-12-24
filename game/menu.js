// The pause menu: one full screen with tabs. Everything that is not needed while playing lives here, not on the picture.
// Parts of the game and plugins add a tab with menu.tab(id, { title, order, show, hide }) and draw into the element they get back.
// While it is open every key belongs to the menu; a text field inside it keeps its own typing.
const TYPING = /^(INPUT|TEXTAREA|SELECT)$/;

export function createMenu({ el, on, onOpen, onClose, info }) {
  const $ = (s) => el.querySelector(s), bar = $('.tg-tabs'), body = $('.tg-panes'), tabs = [], rows = new Set();
  let at = null, last = null;

  function select(id, focus = true) {
    const t = tabs.find((q) => q.id === id) || tabs[0]; if (!t) return;
    if (at !== t) at?.hide?.(); at = last = t;
    for (const q of tabs) { const now = q === t; q.pane.hidden = !now; q.button.setAttribute('aria-selected', now); q.button.tabIndex = now ? 0 : -1; }
    if (focus) t.button.focus({ preventScroll: true }); t.button.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    body.scrollTop = 0; for (const r of rows) r.button.isConnected ? r.paint() : rows.delete(r); t.show?.();
  }
  const step = (by) => select(tabs[(tabs.indexOf(at) + by + tabs.length) % tabs.length].id);

  const me = {
    settings: null, // the list in the settings tab: plugins add their own lines with menu.row(menu.settings, { ... })
    get open() { return !el.hidden; }, get current() { return me.open ? at?.id : null; },
    show(id) { const was = me.open; el.hidden = false; if (!was) onOpen(); $('.tg-info').textContent = info(); select(id || last?.id); },
    close() { if (!me.open) return; at?.hide?.(); at = null; el.hidden = true; onClose(); },
    /** adds a tab; returns { pane, button, title(text), remove() } */
    tab(id, { title, order = 50, show, hide }) {
      const button = document.createElement('button'), pane = document.createElement('section'), t = { id, order, show, hide, button, pane, title: (s) => { if (button.textContent !== s) button.textContent = s; }, remove() { const i = tabs.indexOf(t); if (i < 0) return; tabs.splice(i, 1); button.remove(); pane.remove(); if (last === t) last = null; if (at === t) { at = null; if (me.open) select(); } } };
      button.type = 'button'; button.id = 'tg-tab-' + id; button.textContent = title; button.setAttribute('role', 'tab'); button.setAttribute('aria-controls', 'tg-pane-' + id); button.setAttribute('aria-selected', 'false');
      pane.className = 'tg-pane'; pane.id = 'tg-pane-' + id; pane.setAttribute('role', 'tabpanel'); pane.setAttribute('aria-labelledby', button.id); pane.hidden = true;
      const next = tabs.findIndex((q) => q.order > order); tabs.splice(next < 0 ? tabs.length : next, 0, t);
      bar.insertBefore(button, tabs[tabs.indexOf(t) + 1]?.button || null); body.append(pane); on(button, 'click', () => select(id)); return t;
    },
    /** one line of settings: a click or the right arrow goes on, the left arrow goes back */
    row(parent, { id, label, value, turn }) {
      const b = document.createElement('button'), n = document.createElement('span'), v = document.createElement('b'); b.type = 'button'; b.className = 'tg-row'; if (id) b.id = id;
      const paint = () => { n.textContent = label; const s = value?.() ?? ''; if (v.textContent !== s) v.textContent = s; }; b.append(n, v); if (value) b.dataset.turn = ''; parent.append(b);
      b.turn = (by) => { turn(by); paint(); }; on(b, 'click', () => b.turn(1)); paint(); const r = { button: b, paint, remove() { rows.delete(r); b.remove(); } }; rows.add(r); return r;
    },
  };

  // Before anybody else hears it: the game and its plugins listen on the window too.
  on(window, 'keydown', (e) => {
    if (!me.open) return; const k = e.code, f = document.activeElement, typing = TYPING.test(f?.tagName) && el.contains(f); e.stopImmediatePropagation();
    if (k === 'Escape') { e.preventDefault(); if (typing) f.blur(); else if (!e.repeat) me.close(); return; }
    if (k === 'Tab') { // stays inside the menu
      const all = [...el.querySelectorAll('button,a,input,summary')].filter((q) => q.tabIndex >= 0 && !q.disabled && q.checkVisibility()), i = all.indexOf(f); if (i < 0 || (e.shiftKey ? i === 0 : i === all.length - 1)) { e.preventDefault(); all[e.shiftKey ? all.length - 1 : 0]?.focus(); } return;
    }
    if (typing || e.ctrlKey || e.metaKey || e.altKey) return;
    if (k === 'KeyM') { if (!e.repeat) me.current === 'map' ? me.close() : select('map'); } else if (k === 'KeyQ') step(-1); else if (k === 'KeyE') step(1);
    else if (k === 'ArrowLeft' || k === 'ArrowRight') { const by = k === 'ArrowLeft' ? -1 : 1; e.preventDefault(); if (f?.turn && 'turn' in f.dataset) f.turn(by); else step(by); }
    else if (k === 'ArrowUp' || k === 'ArrowDown') {
      e.preventDefault(); const all = [at.button, ...[...at.pane.querySelectorAll('button,a,input,summary')].filter((q) => !q.disabled && q.checkVisibility())], i = all.indexOf(f); all[Math.min(all.length - 1, Math.max(0, i + (k === 'ArrowUp' ? -1 : 1)))].focus();
    }
  }, { capture: true });
  return me;
}
