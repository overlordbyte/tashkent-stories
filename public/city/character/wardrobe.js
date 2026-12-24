// Choosing who you are: the "Personaj" tab of the pause menu with all 51 people of roster.js. A plugin for plugins.json.
// Kept in this browser; game.wardrobe is for whoever saves it in the account or shows it to other players:
//   wardrobe.value -> { look: 'm7', hat: true }   wardrobe.set({ look, hat })   wardrobe.onChange((value, byPlayer) => ...) -> stop()
import { PEOPLE, known, wearOf, who } from './roster.js';
const KEY = 'toshkent-personaj', COLS = 10, ROWS = 6;
const CSS = `
.wd{display:grid;grid-template-columns:minmax(200px,250px) minmax(0,1fr);gap:20px 32px;align-items:start}
.wd-now{position:sticky;top:0;display:grid;gap:2px}.wd-now h3{margin:12px 0 2px;font-size:28px;color:#fff}.wd-now p{margin:0 0 14px;font-size:16px}
.wd-pic{display:block;aspect-ratio:144/176;background-image:var(--looks);background-size:${COLS * 100}% ${ROWS * 100}%;background-position:var(--x) var(--y)}
.wd-now .wd-pic{width:100%;max-width:216px;background-color:rgba(255,255,255,.07);border-bottom:4px solid #ffc65c}
.wd-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(104px,1fr));gap:6px}
.tg .tg-pane .wd-grid button{display:grid;padding:0 0 7px;text-align:center;font-size:16px;overflow:hidden}
.tg .tg-pane .wd-grid button[aria-pressed=true]{background:#f3f1ea;color:#11141a;box-shadow:inset 0 -4px #ffc65c}
.wd-grid span:last-child{padding:5px 4px 0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
@media(max-width:760px){.wd{grid-template-columns:minmax(0,1fr)}.wd-now{position:static;grid-template-columns:84px minmax(0,1fr);gap:2px 14px;align-items:start}.wd-now .wd-pic{grid-row:1/span 4}.wd-now h3{margin-top:0}.wd-grid{grid-template-columns:repeat(auto-fill,minmax(82px,1fr))}}`;

export async function create({ game, base }) {
  const heard = new Set(); let now = { look: 'person', hat: true }, shown = 'all', gone = false;
  try { const s = JSON.parse(localStorage.getItem(KEY)); if (s && known(s.look)) now = { look: s.look, hat: s.hat !== false }; } catch { /* nothing kept, or storage is off */ }

  // the clothes go on the next time the hero stands on their own feet; in a car that is after getting out
  let on = 'person|true', tried = 0;
  const wearing = () => `${now.look}|${now.hat}`;
  function dress() { const h = game.hero, k = wearing(); if (!h?.change || on === k) return; on = k; tried++; h.change(now.look, { wear: wearOf(now.look, now.hat) }).catch((e) => { console.warn('wardrobe', e); if (on === k && tried < 4) setTimeout(() => { on = ''; }, 3000); }); }
  function set(v, byPlayer = false) { const n = { look: known(v?.look) ? v.look : now.look, hat: v?.hat === undefined ? now.hat : !!v.hat }; if (n.look === now.look && n.hat === now.hat) return; now = n; tried = 0; try { localStorage.setItem(KEY, JSON.stringify(now)); } catch { /* storage is off */ } dress(); paint(); for (const f of heard) try { f({ ...now }, byPlayer); } catch (e) { console.warn('wardrobe', e); } }

  // ---------- the tab
  const css = document.createElement('style'); css.textContent = CSS; document.head.append(css);
  const make = (tag, cls, ...kids) => { const e = document.createElement(tag); if (cls) e.className = cls; e.append(...kids); return e; }, order = PEOPLE.map((p) => p.id);
  const pose = (e, id) => { const i = order.indexOf(id); e.style.setProperty('--x', `${(i % COLS) / (COLS - 1) * 100}%`); e.style.setProperty('--y', `${Math.floor(i / COLS) / (ROWS - 1) * 100}%`); return e; };
  const pic = make('span', 'wd-pic'), name = make('h3'), about = make('p'), side = make('div', 'wd-now', pic, name, about), grid = make('div', 'wd-grid'), root = make('div', 'wd', side, grid), rows = [];
  root.style.setProperty('--looks', `url("${new URL(base + 'people/looks.webp', document.baseURI).href}")`);
  const cards = PEOPLE.map((p) => { const b = make('button', '', pose(make('span', 'wd-pic'), p.id), make('span', '', p.name)); b.type = 'button'; b.dataset.look = p.id; b.title = p.about; b.addEventListener('click', () => set({ look: p.id }, true)); return b; });
  function paint() { const p = who(now.look); pose(pic, p.id); name.textContent = p.name; about.textContent = `${p.about}, ${p.age} yosh`; cards.forEach((b, i) => { b.setAttribute('aria-pressed', PEOPLE[i].id === p.id); b.hidden = shown !== 'all' && PEOPLE[i].sex !== shown; }); for (const r of rows) r.paint(); if (hatRow) hatRow.button.disabled = p.hat; }
  let hatRow = null, tab = null;
  if (game.menu) {
    const SEX = ['all', 'm', 'f'];
    rows.push(hatRow = game.menu.row(side, { id: 'wd-hat', label: 'Doʻppi', value: () => (who(now.look).hat ? 'Oʻzida bor' : now.hat ? 'Bor' : 'Yoʻq'), turn: () => set({ hat: !now.hat }, true) }));
    rows.push(game.menu.row(side, { id: 'wd-sex', label: 'Koʻrsatish', value: () => ({ all: 'Hammasi', m: 'Erkaklar', f: 'Ayollar' })[shown], turn(by) { shown = SEX[(SEX.indexOf(shown) + by + 3) % 3]; paint(); } }));
    tab = game.menu.tab('looks', { title: 'Personaj', order: 20, show() { if (!grid.firstChild) grid.append(...cards); paint(); } }); tab.pane.append(root);
  }

  const me = { get value() { return { ...now }; }, set, PEOPLE, onChange(f) { heard.add(f); return () => heard.delete(f); } };
  game.wardrobe = me; dress();
  return { step() { if (on !== wearing()) dress(); }, dispose() { if (gone) return; gone = true; tab?.remove(); css.remove(); if (game.wardrobe === me) delete game.wardrobe; } };
}
