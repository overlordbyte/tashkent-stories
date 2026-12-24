'use client';
import { useEffect, useRef, useState } from 'react';
import { AUTHOR, NAME } from '../game/name.js';
import './start.css';

const TIPS = [
  'Bir marta yuklangan shahar kompyuteringizda saqlanadi, keyingi safar tezroq ochiladi.',
  'F: mashinaga oʻtirish va tushish. Koʻchadagi mototsikllarga ham oʻtirsa boʻladi.',
  'Yulduz olsangiz, PPX oldingizga keladi. Toʻxtasangiz jarima, qochsangiz quvish.',
  'Odamlar sizni eslab qoladi. Mashinasini urgan haydovchi tushib, janjal qilishi mumkin.',
  'M: xarita. Istalgan joyni bossangiz, oʻsha yerga oʻtasiz.',
];

/** The first screen: a video of the city, a button, then the progress of loading. load(onStep) starts the game. */
export default function Start({ load }) {
  const [step, setStep] = useState(null), [error, setError] = useState(''), [moving, setMoving] = useState(false), [tip, setTip] = useState(0), video = useRef(null);
  useEffect(() => { // a still picture for people who asked for less data or less motion
    const c = navigator.connection; setMoving(!(c?.saveData || /2g/.test(c?.effectiveType ?? '') || matchMedia('(prefers-reduced-motion: reduce)').matches));
  }, []);
  useEffect(() => { if (!step) return; const t = setInterval(() => setTip((n) => (n + 1) % TIPS.length), 6000); return () => clearInterval(t); }, [!step]);
  async function play() {
    setStep([0, 'Fayllar yuklanmoqda']);
    try { await load((p, text, warning) => setStep([p, text, warning])); }
    catch (e) { console.error(e); video.current?.pause(); setError(/WebGL|3D/.test(e?.message) ? e.message : 'Oʻyin yuklanmadi. Internetni tekshirib, qayta urinib koʻring.'); }
  }
  const percent = step ? Math.floor(step[0] * 100) : 0;
  return (
    <section className="st">
      <video ref={video} className="st-video" poster="/start/toshkent-1.jpg" src={moving ? '/start/toshkent-1.mp4' : undefined} autoPlay muted loop playsInline disablePictureInPicture aria-hidden="true" tabIndex={-1} />
      <div className="st-front">
        {step && !error && <p className="st-by"><b>{AUTHOR}</b> taqdim etadi</p>}
        <h1>{NAME}</h1>
        {!step && <><p>Butun Toshkent sizniki. Koʻchasi haqiqiy, qoidasi oʻzingizniki.</p><button type="button" id="tg-play" onClick={play}>Oʻynash</button></>}
        {step && !error && (
          <div className="st-load">
            <div className="st-line"><span>{step[1]}</span><b>{percent}%</b></div>
            <div className="st-bar" role="progressbar" aria-label="Oʻyin yuklanmoqda" aria-valuenow={percent} aria-valuemin={0} aria-valuemax={100}><i style={{ transform: `scaleX(${step[0]})` }} /></div>
            {step[2] ? <p className="st-warn" role="alert">{step[2]}</p> : <p>{TIPS[tip]}</p>}
          </div>
        )}
        {error && <><p role="alert">{error}</p><button type="button" onClick={() => location.reload()}>Qayta urinish</button></>}
      </div>
    </section>
  );
}
