// Keeps the running game and the player's save on the server in step.
import { cleanProgress, earned, emptyProgress } from '../lib/progress.js';

const OWNER = 'toshkent-egasi'; // whose progress this browser holds
const owner = {
  get() { try { return localStorage.getItem(OWNER); } catch { return null; } },
  set(name) { try { name ? localStorage.setItem(OWNER, name) : localStorage.removeItem(OWNER); } catch { /* storage is off */ } },
};

export async function call(path, method = 'GET', data, keepalive = false) {
  const r = await fetch('/api/' + path, { method, keepalive, headers: data ? { 'Content-Type': 'application/json' } : undefined, body: data && JSON.stringify(data) });
  return { status: r.status, ok: r.ok, data: await r.json().catch(() => ({})) };
}

export function createSync({ onSignedOut }) {
  let game = null, missions = null, wardrobe = null, look = null, dressing = null, unhear = null, name = null, last = null, rev = 0, pending = null, travelTo = null, sent = '', busy = null, soon = 0;

  const started = () => !!game && game.api.mode !== 'intro';
  const progress = () => (missions ? cleanProgress(missions.progress()) : null);
  const place = () => {
    if (!started() || travelTo) return null;
    const p = (!game.hero || game.hero.car ? game.car : game.hero)?.position;
    return p && Number.isFinite(p.x) && Number.isFinite(p.z) ? { x: Math.round(p.x), z: Math.round(p.z) } : null;
  };

  /** Keeps whichever progress has earned more, or bought later when both earned the same. Progress left here by another player is never taken over. */
  function merge(theirs) {
    if (!missions) return;
    const mine = progress(), held = owner.get(), foreign = held !== null && held !== name;
    const ahead = earned(theirs) - earned(mine) || (theirs?.garage?.n ?? 0) + (theirs?.extras?.n ?? 0) - (mine?.garage?.n ?? 0) - (mine?.extras?.n ?? 0);
    if (foreign || (theirs && ahead >= 0)) missions.restore(theirs ?? emptyProgress());
    owner.set(name);
    pending = null;
  }

  // `look`: a choice of character that the server does not have yet. `dressing`: after a sign-in, until the wardrobe has the saved look on.
  const soonSave = () => { clearTimeout(soon); soon = setTimeout(save, 1000); };

  function tick() {
    if (!missions && game?.api?.missions?.progress) {
      missions = game.api.missions;
      const before = missions.onChange;
      missions.onChange = (p) => { before?.(p); soonSave(); };
      if (name && pending) merge(pending.missions);
    }
    if (!wardrobe && game?.api?.wardrobe) {
      wardrobe = game.api.wardrobe;
      unhear = wardrobe.onChange((value, byPlayer) => { if (byPlayer && name) { look = value; soonSave(); } });
    }
    if (wardrobe && dressing) {
      if (dressing.look) wardrobe.set(dressing.look); else look = wardrobe.value; // nothing saved yet: keep what was chosen in this browser
      dressing = null;
    }
    if (travelTo && game) { const p = travelTo; travelTo = null; game.travel(p.x, p.z); } // before the start this only sets which part of the city is loaded
  }

  async function send(keepalive) {
    const state = { missions: progress(), place: place() }, key = JSON.stringify(state), wear = look;
    if (!wear && (key === sent || (!state.missions && !state.place))) return;
    const who = name, r = await call('save', 'PUT', { rev, ...state, look: wear }, keepalive);
    if (who !== name) return;
    if (r.ok) { rev = r.data.rev; sent = key; if (look === wear) look = null; }
    else if (r.status === 409) { rev = r.data.save.rev; sent = ''; merge(r.data.save.missions); }
    else if (r.status === 401) { name = null; onSignedOut(); }
  }
  async function save(keepalive = false) {
    if (!name || busy) return busy;
    busy = send(keepalive).catch(() => {}).finally(() => { busy = null; }); // offline: the next round tries again
    return busy;
  }

  const ticker = setInterval(tick, 500), saver = setInterval(save, 15000), leave = () => save(true);
  window.addEventListener('pagehide', leave);
  return {
    attach(g) { game = g; tick(); },
    signedIn(player) {
      name = player.name; rev = player.save.rev; sent = ''; pending = player.save;
      if (name !== last) travelTo = player.save.place; // signing in again during play leaves the player where they are
      last = name; look = null; dressing = { look: player.save.look };
      if (missions) merge(player.save.missions);
      tick(); save();
    },
    async signOut() {
      await busy; await save();
      const r = await call('auth/logout', 'POST');
      if (!r.ok) return false;
      name = null; clearTimeout(soon); missions?.restore(emptyProgress()); owner.set(null);
      return true;
    },
    stop() { unhear?.(); clearInterval(ticker); clearInterval(saver); clearTimeout(soon); window.removeEventListener('pagehide', leave); },
  };
}
