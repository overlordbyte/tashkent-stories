// The pictures of the garage, drawn by the browser game's own code (public/city/garage/room.js), for tools/garage.mjs
import * as THREE from 'three';
import { createHall, createFront } from '/public/city/garage/room.js';

window.pack = async () => {
  // the lettering of the site comes from the network; here it is the game's own face
  for (const name of ['Unbounded', 'Oswald']) { const f = new FontFace(name, 'url(/windows/assets/GolosText.ttf)', { weight: '400 900' }); document.fonts.add(await f.load()); }
  const NAMES = { floor: [1024, 1024], bay: [512, 1024], panel: [512, 512], frieze: [2048, 256], name: [1024, 256], brick: [512, 512], door: [256, 256], board: [1024, 160] };
  const seen = new Set(), hall = createHall({ THREE }), front = createFront({ THREE });
  for (const root of [hall.group, front.make()]) {
    const all = []; root.traverse((o) => { if (o.isMesh) for (const m of [o.material].flat()) if (m.map) all.push(m.map.image); });
    for (const c of all) {
      const k = Object.keys(NAMES).find((n) => !seen.has(n) && NAMES[n][0] === c.width && NAMES[n][1] === c.height); if (!k || c.done) continue;
      c.done = true; seen.add(k); const b = await new Promise((ok) => c.toBlob(ok, 'image/webp', 0.86)); await fetch('/?name=' + k, { method: 'POST', body: b }); console.log(k, b.size);
    }
  }
};
