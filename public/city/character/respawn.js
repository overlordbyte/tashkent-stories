// Death and coming back: the picture turns grey, the screen goes dark, and the player wakes up healthy at a xontaxta
// in the nearest choyxona, with green tea and osh. They stand up when a movement key is pressed.
// A plugin of game.js; must be FIRST in plugins.json: "character/respawn.js". Needs city.choyxona = [{ x, z, heading, name }].
// Money and finished missions are not touched. Police clears its stars and a mission fails by itself when hero.alive turns false.
const ss = (a, b, v) => { const t = Math.min(1, Math.max(0, (v - a) / (b - a))); return t * t * (3 - 2 * t); }, wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a));
const CSS = `.tq{position:absolute;inset:0;display:grid;place-content:center;text-align:center;pointer-events:none;background:#07090d00;color:#fff;transition:background .9s}.tq.dark{background:#07090d}
.tq b{font:700 clamp(30px,6vw,76px)/1.05 "Unbounded",sans-serif;letter-spacing:-.02em;text-shadow:0 4px 26px rgba(0,0,0,.75);opacity:0;transform:scale(1.12);transition:opacity .8s,transform 2.6s}.tq.on b{opacity:1;transform:none}
.tq-low{position:absolute;left:0;right:0;bottom:16%;text-align:center;pointer-events:none;opacity:0;transition:opacity .8s;text-shadow:0 1px 8px rgba(0,0,0,.9);font-size:19px;padding:0 16px}.tq-low.on{opacity:1}.tq-low strong{display:block;font-size:26px;margin-bottom:4px}
.tg-view{transition:filter 1.6s}.tg-view.tq-grey{filter:grayscale(.92) contrast(1.08) brightness(.82)}@media(prefers-reduced-motion:reduce){.tq b{transform:none;transition:opacity .8s}}`;

export async function create({ THREE: T, game }) {
  const { city, camera, hud } = game, V = () => new T.Vector3(), css = document.createElement('style'); css.textContent = CSS; document.head.append(css);
  const panel = document.createElement('div'); panel.className = 'tq'; panel.innerHTML = '<b>Halok boʻldingiz</b>'; const low = document.createElement('div'); low.className = 'tq-low'; low.setAttribute('role', 'status'); low.innerHTML = '<strong></strong><span></span>'; hud.append(panel, low); const view = game.root.querySelector('.tg-view');
  let phase = null, t = 0, spot = null, angle = 0, ours = false, bound = null, from = null; const at = V(), eye = V(), aim = V(), e0 = V(), a0 = V();
  const ground = (p) => city.heightAt?.(p.x, p.z, 0) ?? 0;
  const nearest = (p) => { let b = null, s = Infinity; for (const c of city.choyxona || []) { const d = Math.hypot(c.x - p.x, c.z - p.z); if (d < s) { s = d; b = c; } } return b; };
  const set = (p) => { phase = p; t = 0; };
  const clean = () => { panel.classList.remove('on', 'dark'); low.classList.remove('on'); view.classList.remove('tq-grey'); };
  function died() { if (phase === 'dying' || phase === 'dark' || game.plugins?.some((p) => p.onDown?.())) return; /* a match brings its players back itself */ low.classList.remove('on'); set('dying'); const p = game.player.position; angle = Math.atan2(camera.position.x - p.x, camera.position.z - p.z); view.classList.add('tq-grey'); }
  function wake() { // the street around the choyxona is there
    const h = game.hero, s = spot; for (const k in game.keys) game.keys[k] = 0;
    if (!s) { h.revive(h.position.x, h.position.z, h.heading); set('up'); clean(); return; }
    const y = ground(s) + 0.45, r = 0.8; h.sit({ x: s.x - Math.sin(s.heading) * r, z: s.z - Math.cos(s.heading) * r, y, heading: s.heading, reach: r }); set('table'); clean(); low.firstChild.textContent = s.name || 'Choyxona'; low.lastChild.textContent = game.touch ? 'Osh bilan choy tayyor. Turish uchun yuring' : 'Osh bilan choy tayyor. Turish uchun W A S D ni bosing'; low.classList.add('on'); }
  // where game.js holds its camera behind somebody on foot
  function behind(h) { const k = game.look, cp = Math.cos(k.pitch); aim.copy(h.position); aim.y += 1.42; eye.set(aim.x - Math.sin(k.yaw) * cp * 4.2, aim.y + Math.sin(k.pitch) * 4.2, aim.z - Math.cos(k.yaw) * cp * 4.2); }
  const me = {
    get locked() { return phase === 'dying' || phase === 'dark'; }, canTravel() { return phase !== 'dying' && phase !== 'dark'; }, get phase() { return phase; },
    onReset() { if (phase === 'dark' && ours) set('ready'); else if (phase && phase !== 'dying') { phase = null; clean(); } },
    // called every frame, also while the map loads
    camera(dt) {
      const h = game.hero; if (!h) return false; if (bound !== h) { bound = h; h.onDeath = died; } if (!phase) return false; t += dt;
      if (phase === 'dying') {
        if (h.alive) { phase = null; clean(); return false; } if (t > 1.1) panel.classList.add('on'); const doll = h.mode === 'ragdoll' && h.ragdoll?.p?.mid, r = 3.4 + t * 0.55; at.copy(doll ? doll.x : h.position); at.y += doll ? 0.1 : 0.9; angle += dt * 0.12;
        let k = r; for (let s = 1; s < r; s += 0.4) if (city.collide(at.x + Math.sin(angle) * s, at.z + Math.cos(angle) * s, 0.3, game.bank?.inside ? at.y : ground(at) + 1)) { k = Math.max(0.8, s - 0.4); break; } camera.position.set(at.x + Math.sin(angle) * k, at.y + 1.1 + t * 0.4, at.z + Math.cos(angle) * k); if (at.y < 0 && !game.inMetro) camera.position.y = Math.max(camera.position.y, city.topAt(camera.position.x, camera.position.z, 0) + 0.5 + t * 0.2); /* over the water */ camera.lookAt(at);
        if (t > 3.8) panel.classList.add('dark'); if (t > 4.9) { spot = nearest(h.position); set('dark'); if (spot) { ours = true; game.travel(spot.x, spot.z); } else wake(); } return true; }
      if (phase === 'dark') { if (t > 20) { spot = null; wake(); } return true; }
      if (phase === 'ready') { ours = false; if (h.mode !== 'sit') wake(); return true; }
      if (h.mode === 'sit') { // from the other side of the table, drifting slowly
        const H = h.heading, a = H + 0.62 + Math.sin(t * 0.13) * 0.4, r = 2.35 + 0.5 * ss(6, 0, t); aim.copy(h.position).add(at.set(Math.sin(H) * 0.35, 0.62, Math.cos(H) * 0.35)); eye.set(aim.x + Math.sin(a) * r, aim.y + 0.62, aim.z + Math.cos(a) * r); camera.position.copy(eye); camera.lookAt(aim); from = null; if (h.position.y < -5) phase = null; return true; }
      if (h.mode === 'getup' || (phase === 'table' && h.mode === 'move')) { if (!from) { from = { t: 0 }; e0.copy(camera.position); a0.copy(aim); game.look.yaw = h.heading + Math.PI; game.look.pitch = 0.16; low.classList.remove('on'); }
        from.t += dt; const u = ss(0, 2.2, from.t); behind(h); eye.lerpVectors(e0, eye, u); aim.lerpVectors(a0, aim, u); camera.position.copy(eye); camera.lookAt(aim); if (u >= 1) { phase = null; clean(); return false; } return true; }
      phase = null; clean(); return false;
    },
    dispose() { css.remove(); panel.remove(); low.remove(); view.classList.remove('tq-grey'); } };
  return me;
}
