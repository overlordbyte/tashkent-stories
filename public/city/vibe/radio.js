// Car radio. Every station runs on its own clock, so switching away and back does not restart a song.
// Songs are streamed only while they are heard. Those of "Doʻppi FM" were made for this game (scripts/radio), the others are CC0 (see CREDITS.txt).
import { startDoira } from './doira.js';

export const OWN = 'Tashkent Stories';
export const STATIONS = [
  { name: 'Doʻppi FM', kind: 'zamonaviy milliy', songs: [['toyxona', 132.8, 'Toʻyga marhamat', OWN], ['tungi', 129.3, 'Tungi yoʻl', OWN], ['chorsu', 128.5, 'Chorsu bozori', OWN], ['choyxona', 128.3, 'Choyxonada', OWN], ['xorazm', 170.1, 'Xorazm shamoli', OWN], ['karvon', 99.7, 'Karvon', OWN], ['bahor', 132.3, 'Bahor keldi', OWN], ['registon', 122.1, 'Registon oqshomi', OWN]] },
  { name: 'Chorsu Beat', kind: 'hip-hop', songs: [['jam', 189.3, 'CVP701 Jam', 'omfgdude'], ['tea', 168.7, 'A cup of tea', 'TAD'], ['chill', 123.2, 'Chill lofi inspired', 'omfgdude'], ['bartender', 246.7, 'Bartender', 'TAD'], ['lofi2', 150.1, 'Lofi hip hop', 'omfgdude']] },
  { name: 'Tungi Toshkent', kind: 'sintveyv', songs: [['mdrive', 203.6, 'Midnight Drive', 'congusbongus'], ['arab', 98.4, 'Arabic / Eastern Electronic Synth', 'agent178'], ['spacecity', 116.9, 'Space City', 'MintoDog'], ['slampe', 154.4, 'Slampe', 'Fupi']] },
  { name: 'Damas Funk', kind: 'fank', songs: [['cruiser', 144.4, 'Midnight Cruiser', 'Zane Little Music'], ['wed', 176.6, 'Wednesday Night', 'Zane Little Music'], ['disco', 133.1, 'Funky Disco Beats', 'Fupi'], ['factory', 223.8, 'Rhythm Factory', 'Zane Little Music']] },
  { name: 'Doira FM', kind: 'milliy', live: true },
];

export function createRadio({ base, onShow = () => {} }) {
  let ctx = null, bus, tone, body, el = null, live = null, at = 0, on = false, muted = false, tuned = -1, title = '', gone = false, inside = 0, rest = 0; const zero = Date.now() - Math.random() * 6e5;
  const store = (v) => { try { if (v === undefined) return localStorage.getItem('toshkent-radio'); localStorage.setItem('toshkent-radio', v); } catch { return null; } };
  const old = store(), was = STATIONS.findIndex((s) => s.name === old); if (was >= 0) at = was; else if (old === '-1' || old === 'off') at = -1; // numbers are from before Doʻppi FM: those players begin with it
  function open(shared) { if (ctx || !shared) return !!ctx; ctx = shared; bus = ctx.createGain(); bus.gain.value = 0; tone = ctx.createBiquadFilter(); tone.type = 'highpass'; tone.frequency.value = 70; body = ctx.createBiquadFilter(); body.type = 'lowpass'; body.frequency.value = 9000; bus.connect(tone).connect(body).connect(ctx.destination); return true; }
  const now = (s) => { const all = s.songs.reduce((a, q) => a + q[1], 0); let t = ((Date.now() - zero) / 1000 + STATIONS.indexOf(s) * 47) % all; for (const q of s.songs) { if (t < q[1]) return [q, t]; t -= q[1]; } return [s.songs[0], 0]; };
  function silence() { live?.stop(); live = null; if (el) { el.a.pause(); el.a.removeAttribute('src'); el.a.load(); el.n.disconnect(); el = null; } tuned = -1; }
  function hiss() { // between stations
    const b = ctx.createBuffer(1, ctx.sampleRate * 0.35, ctx.sampleRate), d = b.getChannelData(0); for (let i = 0; i < d.length; i++) d[i] = (Math.random() * 2 - 1) * 0.16 * Math.sin((Math.PI * i) / d.length); const s = ctx.createBufferSource(); s.buffer = b; s.connect(bus); s.start(); }
  function tune() {
    silence(); const s = STATIONS[at]; if (!s || !ctx) return; tuned = at; hiss();
    if (s.live) { title = 'jonli ijro'; live = startDoira(ctx, bus); return; }
    const [q, t] = now(s), a = new Audio(); title = `${q[3]}: ${q[2]}`; a.crossOrigin = 'anonymous'; a.preload = 'auto'; a.src = `${base}music/${q[0]}.mp3`; const n = ctx.createMediaElementSource(a); n.connect(bus); el = { a, n };
    a.addEventListener('loadedmetadata', () => { if (el?.a === a) try { a.currentTime = Math.min(t, a.duration - 1); } catch { /* starts from the beginning */ } }, { once: true });
    a.addEventListener('ended', () => { if (el?.a === a) { tune(); show(); } }); a.play().catch(() => { if (el?.a === a) { tuned = -1; rest = Date.now() + 4000; } }); // tried again a little later
  }
  const show = () => { const s = STATIONS[at]; onShow(s ? { name: s.name, kind: s.kind, title } : { name: 'Radio oʻchiq', kind: '', title: '' }); };
  return {
    get station() { return STATIONS[at]?.name ?? null; }, get playing() { return on && tuned >= 0; }, get index() { return at; }, get element() { return el?.a || null; }, get bus() { return bus; },
    /** next station; past the last one the radio is off */
    turn(by = 1) { const n = STATIONS.length + 1; at = ((at + 1 + by + n) % n) - 1; store(STATIONS[at]?.name ?? 'off'); if (on) tune(); show(); },
    /** the station with this number, -1 for silence */
    pick(i) { if (i !== at) this.turn(i - at); },
    /** every frame: context shared with the car, seated in a car that has a radio, cabin view */
    step(shared, seated, quiet, cabin) {
      if (gone || !open(shared) || ctx.state !== 'running') return;
      if (seated !== on) { on = seated; if (on) { tune(); show(); } else setTimeout(() => { if (!on) silence(); }, 700); }
      const v = on && !quiet ? (cabin ? 0.62 : 0.44) : 0; if (v !== muted) { muted = v; bus.gain.setTargetAtTime(v, ctx.currentTime, on ? 0.25 : 0.18); } if (cabin !== inside) { inside = cabin; body.frequency.setTargetAtTime(cabin ? 16000 : 9000, ctx.currentTime, 0.1); }
      if (on && at >= 0 && tuned !== at && Date.now() > rest) tune();
    },
    dispose() { gone = true; if (ctx) silence(); bus?.disconnect(); },
  };
}
