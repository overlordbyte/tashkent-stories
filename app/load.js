// Everything between the press on "Oʻynash" and the first frame. Nothing of this runs while the first page is only looked at.

/** The worker that keeps files on the player's disk. Without it (plain http, private window) the game just downloads. */
async function keeper(files) {
  if (process.env.NODE_ENV !== 'production' || !('serviceWorker' in navigator)) return;
  await navigator.serviceWorker.register('/sw.js');
  const reg = await navigator.serviceWorker.ready;
  if (!navigator.serviceWorker.controller) await new Promise((ok) => navigator.serviceWorker.addEventListener('controllerchange', ok, { once: true }));
  await new Promise((ok) => { const c = new MessageChannel(); c.port1.onmessage = ok; reg.active.postMessage({ files }, [c.port2]); });
  navigator.storage?.persist?.().catch(() => {}); // asks the browser not to throw the city away when the disk gets full
}

/** What every game needs in its first minute; the rest comes while driving. */
const FIRST = /^[a-z]+\.json$|^tex\/|^landmarks\/|\.(js|css)$|^teleminora\.glb$|^character\/(motion|people|person)\.|^car\/(cobalt|jawa\.lod1)|^(?!car\/).*\.lod2\.glb$|^car\/(nexia|bus|kuryer[12])\.lod2|^missions\/roads|^minds\/|^traffic\/nav\/index/;

/** Downloads the first files, eight at a time. onPart(0..1) counts bytes. */
async function download(files, onPart) {
  const list = Object.entries(files).filter(([n]) => FIRST.test(n)), all = list.reduce((s, [, f]) => s + f[1], 0) || 1; let done = 0;
  await Promise.all(Array.from({ length: 8 }, async () => {
    for (let f = list.pop(); f; f = list.pop()) { try { await (await fetch('/city/' + f[0])).arrayBuffer(); } catch { /* the game asks again and says so if it is missing */ } done += f[1][1]; onPart(done / all); }
  }));
}

/** onStep(0..1, text) while loading, onGame(game) as soon as it exists. Done when the player can drive; throws when it cannot start. */
export async function loadGame({ root, onStep, onGame, alive }) {
  let a = 0, b = 0, warning = ''; const tell = () => onStep(a * 0.3 + b * 0.7, a < 1 ? 'Fayllar yuklanmoqda' : b < 0.8 ? 'Shahar qurilmoqda' : 'Yoʻllar ochilmoqda', warning);
  const code = Promise.all([import('three'), import('three/addons/loaders/GLTFLoader.js'), import('three/addons/utils/SkeletonUtils.js'), import('../game/game.js')]);
  code.catch(() => {}); // told below
  const files = await fetch('/city/files.json', { cache: 'no-cache' }).then((r) => r.json()).then((d) => d.files).catch(() => null);
  if (files) { const slow = new Promise((ok) => setTimeout(ok, 3000)); await Promise.race([keeper(files).catch((e) => console.warn('disk', e)), slow]); await download(files, (p) => { a = p; tell(); }); }
  a = 1; tell();
  const [THREE, { GLTFLoader }, { clone }, { startGame }] = await code;
  if (!alive()) return;
  await new Promise((ok, no) => {
    const game = startGame({ THREE, GLTFLoader, clone, root, base: '/city/', onLoad(p, error) { if (error) no(error); else { b = p; tell(); if (p === 1) ok(); } } });
    if (game.warning) { warning = game.warning; tell(); } // no graphics card in use: said while the player still waits
    onGame(game);
  });
}
