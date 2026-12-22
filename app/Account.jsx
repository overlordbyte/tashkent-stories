'use client';
import { useEffect, useRef, useState } from 'react';
import { call, createSync } from './sync.js';
import './account.css';

const som = new Intl.NumberFormat('ru-RU');
const nameChanged = () => window.dispatchEvent(new Event('tg-account')); // the multiplayer line reconnects under the new name

/** Sign-in, saving and the leaderboard. Shows nothing when the server has no database. */
export default function Account({ game }) {
  const [on, setOn] = useState(false), [name, setName] = useState(null), [open, setOpen] = useState(false);
  const [create, setCreate] = useState(false), [note, setNote] = useState(''), [wait, setWait] = useState(false), [top, setTop] = useState([]);
  const sync = useRef(null), panel = useRef(null), button = useRef(null);

  useEffect(() => {
    let gone = false;
    const s = (sync.current = createSync({ onSignedOut: () => { setName(null); nameChanged(); setNote('Qaytadan kiring, oʻyin saqlanmayapti.'); setOpen(true); } }));
    call('me').then((r) => {
      if (gone || !r.ok) return;
      setOn(true);
      if (r.data.name) { setName(r.data.name); s.signedIn(r.data); }
    }).catch(() => {});
    return () => { gone = true; s.stop(); };
  }, []);

  useEffect(() => { if (game) sync.current.attach(game); }, [game]);

  // During play the button sits in the game's own row of buttons.
  useEffect(() => {
    const row = on && game && document.querySelector('.tg-tools');
    if (!row) return;
    const b = document.createElement('button');
    b.type = 'button'; b.onclick = () => setOpen(true);
    row.append(b); button.current = b;
    return () => { b.remove(); button.current = null; };
  }, [on, game]);
  useEffect(() => { if (button.current) button.current.textContent = name ? `Akkaunt: ${name}` : 'Akkauntga kirish'; }, [name, on, game]);

  // The game listens for keys on the window; typing here must not drive the car.
  useEffect(() => {
    const el = panel.current;
    if (!open || !el) return;
    const keys = (e) => { e.stopPropagation(); if (e.key === 'Escape') setOpen(false); };
    el.addEventListener('keydown', keys);
    el.querySelector('input, button')?.focus();
    call('top').then((r) => r.ok && setTop(r.data.top)).catch(() => {});
    return () => el.removeEventListener('keydown', keys);
  }, [open, name]);

  async function submit(e) {
    e.preventDefault();
    const f = new FormData(e.currentTarget);
    setWait(true); setNote('');
    try {
      const r = await call(create ? 'auth/register' : 'auth/login', 'POST', { name: f.get('name'), password: f.get('password') });
      if (!r.ok) return setNote(r.data.error ?? 'Xatolik yuz berdi. Qayta urinib koʻring.');
      setName(r.data.name); setOpen(false); sync.current.signedIn(r.data); nameChanged();
    } catch { setNote('Serverga ulanib boʻlmadi. Internetni tekshiring.'); } finally { setWait(false); }
  }
  async function leave() {
    setWait(true); setNote('');
    try { if (await sync.current.signOut()) { setName(null); nameChanged(); } else setNote('Chiqib boʻlmadi. Qayta urinib koʻring.'); }
    catch { setNote('Serverga ulanib boʻlmadi. Internetni tekshiring.'); } finally { setWait(false); }
  }

  if (!on) return null;
  return (
    <div className="ac">
      <button type="button" className="ac-open" onClick={() => setOpen(true)}>{name ?? 'Kirish'}</button>
      {open && (
        <section className="ac-panel" ref={panel} role="dialog" aria-label="Akkaunt">
          {name ? (
            <>
              <h2>{name}</h2>
              <p>Pul, missiyalar va turgan joyingiz oʻzi saqlanib boradi.</p>
              <button type="button" onClick={leave} disabled={wait}>Akkauntdan chiqish</button>
            </>
          ) : (
            <form onSubmit={submit}>
              <h2>{create ? 'Akkaunt ochish' : 'Kirish'}</h2>
              <label>Ism<input name="name" autoComplete="username" required minLength={create ? 3 : undefined} maxLength={20} /></label>
              <label>Parol<input name="password" type="password" autoComplete={create ? 'new-password' : 'current-password'} required minLength={create ? 8 : undefined} maxLength={200} /></label>
              <button type="submit" disabled={wait}>{create ? 'Akkaunt ochish' : 'Kirish'}</button>
              <button type="button" className="ac-link" onClick={() => { setCreate(!create); setNote(''); }}>{create ? 'Akkauntim bor' : 'Yangi akkaunt ochish'}</button>
            </form>
          )}
          <p className="ac-note" role="alert">{note}</p>
          {top.length > 0 && (
            <>
              <h3>Eng koʻp ishlaganlar</h3>
              <ol>{top.map((t) => <li key={t.name}><span>{t.name}</span><b>{som.format(t.earned)} soʻm</b></li>)}</ol>
            </>
          )}
          <button type="button" className="ac-link" onClick={() => setOpen(false)}>Yopish</button>
        </section>
      )}
    </div>
  );
}
