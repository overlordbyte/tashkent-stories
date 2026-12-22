'use client';
import { useEffect, useRef, useState } from 'react';
import Account from './Account.jsx';

// The 3D scene runs on the player's GPU, so three.js loads only in the browser.
export default function Game() {
  const root = useRef(null), [running, setRunning] = useState(null);
  useEffect(() => {
    let game, gone = false;
    Promise.all([import('three'), import('three/addons/loaders/GLTFLoader.js'), import('three/addons/utils/SkeletonUtils.js'), import('../game/game.js')]).then(([THREE, { GLTFLoader }, { clone }, { startGame }]) => {
      if (gone) return;
      game = startGame({ THREE, GLTFLoader, clone, root: root.current, base: '/city/' });
      setRunning(game);
    });
    return () => { gone = true; setRunning(null); game?.stop(); };
  }, []);
  return <><main ref={root} style={{ height: '100%' }} /><Account game={running} /></>;
}
