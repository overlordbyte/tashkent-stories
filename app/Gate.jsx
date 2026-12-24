'use client';
import { useEffect, useRef, useState } from 'react';
import { call } from './sync.js';
import './gate.css';

const LOST = 'Serverga ulanib boʻlmadi. Internetni tekshiring.';
const FORMS = {
  login: { title: 'Kirish', path: 'auth/login', send: 'Kirish' },
  register: { title: 'Akkaunt ochish', path: 'auth/register', send: 'Akkaunt ochish' },
  reset: { title: 'Parolni tiklash', path: 'auth/reset', send: 'Parolni yangilash' },
};

/** The recovery code, shown once. */
export function Code({ code, onDone }) {
  const [copied, setCopied] = useState(false);
  const copy = async () => { try { await navigator.clipboard.writeText(code); setCopied(true); } catch { setCopied(false); } }; // no clipboard over plain http: the text can be selected
  return (
    <div className="gt-code">
      <h2>Tiklash kodingiz</h2>
      <p>Parolni unutsangiz, faqat shu kod bilan tiklay olasiz. Uni yozib oling yoki saqlab qoʻying: u boshqa koʻrsatilmaydi.</p>
      <output>{code}</output>
      <button type="button" onClick={copy}>{copied ? 'Nusxa olindi' : 'Nusxa olish'}</button>
      <button type="button" className="gt-main" onClick={onDone}>Saqlab qoʻydim</button>
    </div>
  );
}

/** Covers the game until the player is signed in. state: 'checking' | 'offline' | 'form' */
export default function Gate({ state, notice, onRetry, onSignedIn }) {
  const [form, setForm] = useState('login'), [note, setNote] = useState(''), [wait, setWait] = useState(false), [done, setDone] = useState(null);
  const box = useRef(null), f = FORMS[form];

  // What is underneath gets neither clicks nor the focus; Account.jsx keeps the keys away.
  useEffect(() => {
    const game = document.querySelector('main');
    if (game) game.inert = true;
    document.exitPointerLock?.();
    return () => { if (game) game.inert = false; };
  }, []);
  useEffect(() => { box.current?.querySelector('input, .gt-main')?.focus(); }, [state, form, done]);

  async function submit(e) {
    e.preventDefault();
    setWait(true); setNote('');
    try {
      const r = await call(f.path, 'POST', Object.fromEntries(new FormData(e.currentTarget)));
      if (!r.ok) setNote(r.data.error ?? 'Xatolik yuz berdi. Qayta urinib koʻring.');
      else if (r.data.code) setDone(r.data);
      else onSignedIn(r.data);
    } catch { setNote(LOST); } finally { setWait(false); }
  }
  const go = (to) => () => { setForm(to); setNote(''); };

  return (
    <div className={`gt${state === 'checking' ? ' gt-quiet' : ''}`} role="dialog" aria-modal="true" aria-label="Oʻyinga kirish">
      <div className="gt-box" ref={box}>
        {state === 'checking' ? <p role="status">Yuklanmoqda</p> : state === 'offline' ? (
          <>
            <h2>Server bilan aloqa yoʻq</h2>
            <p>Oʻynash uchun akkauntga kirish kerak, lekin server hozir javob bermayapti. Oʻzi ham qayta urinib turadi.</p>
            <button type="button" className="gt-main" onClick={onRetry}>Qayta urinish</button>
          </>
        ) : done ? <Code code={done.code} onDone={() => onSignedIn(done)} /> : (
          <>
            {form !== 'reset' && (
              <div className="gt-tabs">
                {['login', 'register'].map((k) => <button key={k} type="button" aria-pressed={form === k} onClick={go(k)}>{FORMS[k].title}</button>)}
              </div>
            )}
            {form === 'reset' && <h2>{f.title}</h2>}
            {notice && form === 'login' && <p>{notice}</p>}
            <form key={form} onSubmit={submit}>
              <label>Ism<input name="name" autoComplete="username" autoCapitalize="none" spellCheck={false} required minLength={form === 'register' ? 3 : undefined} maxLength={form === 'register' ? 20 : 100} /></label>
              {form === 'reset' && <label>Tiklash kodi<input name="code" autoComplete="off" autoCapitalize="characters" spellCheck={false} placeholder="XXXX-XXXX-XXXX-XXXX" required maxLength={100} /></label>}
              <label>{form === 'reset' ? 'Yangi parol' : 'Parol'}<input name="password" type="password" autoComplete={form === 'login' ? 'current-password' : 'new-password'} required minLength={form === 'login' ? undefined : 8} maxLength={200} aria-describedby={form === 'login' ? undefined : 'gt-rule'} /></label>
              {form !== 'login' && <small id="gt-rule">Parol kamida 8 belgi</small>}
              <p className="gt-note" role="alert">{note}</p>
              <button type="submit" className="gt-main" disabled={wait}>{wait ? 'Kuting' : f.send}</button>
            </form>
            {form === 'login' && <button type="button" className="gt-link" onClick={go('reset')}>Parolni unutdim</button>}
            {form === 'reset' && <button type="button" className="gt-link" onClick={go('login')}>Kirishga qaytish</button>}
          </>
        )}
      </div>
    </div>
  );
}
