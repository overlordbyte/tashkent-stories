'use client';
import { useCallback, useEffect, useRef, useState } from 'react';
import Account from './Account.jsx';
import Start from './Start.jsx';

// The first page is only a video. three.js, the city and everything else load after the press on "Oʻynash".
export default function Game() {
  const root = useRef(null), alive = useRef(true), [running, setRunning] = useState(null), [playing, setPlaying] = useState(false);
  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);
  useEffect(() => () => running?.stop(), [running]);
  const load = useCallback(async (onStep) => {
    const { loadGame } = await import('./load.js');
    await loadGame({ root: root.current, onStep, onGame: setRunning, alive: () => alive.current });
    setPlaying(true);
  }, []);
  return <><main style={{ height: '100%' }}><div ref={root} style={{ height: '100%' }} />{!playing && <Start load={load} />}</main><Account game={running} /></>;
}
