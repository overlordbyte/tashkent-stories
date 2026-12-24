'use client';
import { useEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { call, createSync } from './sync.js';
import Gate, { Code } from './Gate.jsx';
import './account.css';

const som = new Intl.NumberFormat('ru-RU');
const nameChanged = () => window.dispatchEvent(new Event('tg-account')); // the multiplayer line reconnects under the new name

/** The sign-in gate over everything, saving, and the "Akkaunt" tab of the pause menu. */
export default function Account({ game }) {
  const [gate, setGate] = useState('checking'), [name, setName] = useState(null), [code, setCode] = useState(null);
  const [note, setNote] = useState(''), [wait, setWait] = useState(false), [top, setTop] = useState([]);
  const [tab, setTab] = useState(null), [shown, setShown] = useState(false); // its place in the pause menu, and whether that is in view
  const sync = useRef(null), closed = useRef(true);
  const on = !!name; // guests exist only with GUESTS=1, and have no tab
  closed.current = !!gate;

  const enter = (player) => { setName(player.name); setNote(''); setGate(null); sync.current.signedIn(player); };
  const check = () => call('me').then((r) => {
    if (r.ok && r.data.name) enter(r.data);
    else setGate(!r.ok ? 'offline' : r.data.guests ? null : 'form');
  }).catch(() => setGate('offline'));

  useEffect(() => {
    // Behind the gate the game hears no keys. This listener is there before the game's own, so it comes first.
    const keys = (e) => { if (closed.current) e.stopImmediatePropagation(); };
    window.addEventListener('keydown', keys, true);
    const s = (sync.current = createSync({ onSignedOut: () => { setName(null); nameChanged(); setNote('Kirish muddati tugadi. Oʻyin saqlanib borishi uchun qaytadan kiring.'); setGate('form'); } }));
    check();
    return () => { s.stop(); window.removeEventListener('keydown', keys, true); };
  }, []);
  useEffect(() => {
    if (gate !== 'offline') return;
    const t = setInterval(check, 10000);
    return () => clearInterval(t);
  }, [gate]);

  useEffect(() => { if (game) sync.current.attach(game); }, [game]);

  // During play all of this is a tab of the pause menu.
  useEffect(() => {
    if (!on || !game?.api?.menu) return;
    const t = game.api.menu.tab('account', { title: 'Akkaunt', order: 60, show: () => setShown(true), hide: () => { setShown(false); setCode(null); setNote(''); } });
    setTab(t);
    return () => { setTab(null); setShown(false); t.remove(); };
  }, [on, game]);
  useEffect(() => { if (shown) call('top').then((r) => r.ok && setTop(r.data.top)).catch(() => {}); }, [shown, name]);

  async function renew(e) {
    e.preventDefault();
    setWait(true); setNote('');
    try {
      const r = await call('auth/code', 'POST', { password: new FormData(e.currentTarget).get('password') });
      if (r.ok) setCode(r.data.code); else setNote(r.data.error ?? 'Xatolik yuz berdi. Qayta urinib koʻring.');
    } catch { setNote('Serverga ulanib boʻlmadi. Internetni tekshiring.'); } finally { setWait(false); }
  }
  async function leave() {
    setWait(true); setNote('');
    try { if (await sync.current.signOut()) { setName(null); setGate('form'); nameChanged(); } else setNote('Chiqib boʻlmadi. Qayta urinib koʻring.'); }
    catch { setNote('Serverga ulanib boʻlmadi. Internetni tekshiring.'); } finally { setWait(false); }
  }

  if (gate) return <Gate state={gate} notice={note} onRetry={check} onSignedIn={(player) => { enter(player); nameChanged(); }} />;
  if (!on || !tab || !shown) return null;
  return createPortal(
    <div className="ac ac-tab">
      <div className="ac-main">
        {code ? <Code code={code} onDone={() => setCode(null)} /> : (
          <>
            <h2>{name}</h2>
            <p>Pul, missiyalar va turgan joyingiz oʻzi saqlanib boradi.</p>
            <button type="button" onClick={leave} disabled={wait}>Akkauntdan chiqish</button>
            <details>
              <summary>Yangi tiklash kodi olish</summary>
              <form onSubmit={renew}>
                <label>Parolingiz<input name="password" type="password" autoComplete="current-password" required maxLength={200} /></label>
                <button type="submit" disabled={wait}>Kod olish</button>
              </form>
            </details>
          </>
        )}
        <p className="ac-note" role="alert">{note}</p>
      </div>
      {top.length > 0 && (
        <div className="ac-top">
          <h3>Eng koʻp ishlaganlar</h3>
          <ol>{top.map((t) => <li key={t.name} className={t.name === name ? 'ac-me' : undefined}><span>{t.name}</span><b>{som.format(t.earned)} soʻm</b></li>)}</ol>
        </div>
      )}
    </div>, tab.pane);
}
