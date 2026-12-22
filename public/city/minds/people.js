// The residents: everybody in the streets and behind the wheels is somebody, with a name, an age, a character, moods and a memory of the player.
// The same resident comes back later, looks the same and remembers what happened. No graphics here.
import { random } from './net.js';
const clamp = (v, a = 0, b = 1) => (v < a ? a : v > b ? b : v), lerp = (a, b, t) => a + (b - a) * t;
export const COUNT = 180, STORE = 'toshkent-odamlar';
const NAMES = {
  m: ['Akmal', 'Alisher', 'Anvar', 'Aziz', 'Bahodir', 'Baxtiyor', 'Bekzod', 'Botir', 'Davron', 'Dilshod', 'Doniyor', 'Elyor', 'Farhod', 'Farrux', 'Gʻayrat', 'Hamid', 'Hasan', 'Husan', 'Ibrohim', 'Islom', 'Jahongir', 'Jamshid', 'Jasur', 'Kamol', 'Laziz', 'Mansur', 'Mirzo', 'Murod', 'Nodir', 'Odil', 'Oybek', 'Qodir', 'Rustam', 'Sanjar', 'Sardor', 'Shavkat', 'Sherzod', 'Sobir', 'Temur', 'Ulugʻbek', 'Umid', 'Xurshid', 'Yusuf', 'Zafar', 'Ziyod'],
  f: ['Aziza', 'Barno', 'Dildora', 'Dilnoza', 'Feruza', 'Gulnora', 'Gulchehra', 'Hilola', 'Iroda', 'Kamola', 'Lola', 'Madina', 'Malika', 'Munira', 'Nafisa', 'Nargiza', 'Nigora', 'Nilufar', 'Oydin', 'Ozoda', 'Ra’no', 'Sabohat', 'Saida', 'Sevara', 'Shahlo', 'Umida', 'Xurshida', 'Yulduz', 'Zarina', 'Zulfiya'],
};
export const TRAITS = ['temper', 'courage', 'patience', 'care', 'hurry', 'kind', 'curious', 'skill'];

function born(id) { // always the same person for the same number
  const R = random(id * 2654435761 + 17), mid = () => (R() + R() + R()) / 3 * 1.5 - 0.25, sex = R() < 0.58 ? 'm' : 'f', age = Math.round(18 + 50 * R() ** 1.4), old = (age - 18) / 50;
  const t = { temper: mid() - old * 0.12 + (sex === 'm' ? 0.06 : -0.06), courage: mid() + (sex === 'm' ? 0.08 : -0.05), patience: mid() + old * 0.22 - 0.06, care: mid() + old * 0.15, hurry: mid() - old * 0.2 + 0.08, kind: mid() + 0.08, curious: mid() - old * 0.1, skill: mid() - old * 0.25 + (sex === 'm' ? 0.1 : -0.1) }; for (const k in t) t[k] = clamp(t[k]);
  const pool = sex === 'm' ? (age > 45 ? ['m1', 'm4'] : ['m1', 'm2', 'm3', 'm4']) : ['f1', 'f2', 'f3', 'f4'], look = pool[Math.floor(R() * pool.length)], r = R();
  const wear = look === 'f1' ? [] : sex === 'f' ? (r < 0.18 ? ['atlas'] : r < 0.24 ? ['atlas', 'iroqi'] : []) : age > 45 ? (r < 0.3 ? ['chopon', 'doppi'] : r < 0.75 ? ['doppi'] : []) : r < 0.25 ? ['doppi'] : [];
  return { id, sex, age, name: NAMES[sex][Math.floor(R() * NAMES[sex].length)], traits: t, look, wear, height: sex === 'f' ? 1.58 + R() * 0.14 : 1.68 + R() * 0.18, pace: lerp(0.86, 1.16, t.hurry) * (1 - old * 0.1), memory: { grudge: 0, like: 0, fear: 0, hits: 0, fights: 0, met: 0 }, mood: { anger: 0, fear: 0 }, busy: false, greeted: -1e9 };
}

export function createPeople({ store = null, rnd = Math.random } = {}) {
  const all = Array.from({ length: COUNT }, (_, i) => born(i + 1)); let dirty = false;
  try { const s = JSON.parse(store?.getItem(STORE) || 'null'); for (const [id, ...m] of s?.m || []) if (all[id - 1]) ['grudge', 'like', 'fear', 'hits', 'fights', 'met'].forEach((k, i) => { if (Number.isFinite(m[i])) all[id - 1].memory[k] = m[i]; }); } catch { /* nothing kept, or storage is off */ }
  /** Somebody who is not in the streets right now. People who know the player turn up more often. */
  function pick({ sex = null, driver = false } = {}) { let sum = 0; const w = all.map((p) => { const k = p.busy || (sex && p.sex !== sex) ? 0 : (driver && p.sex === 'f' ? 0.45 : 1) * (1 + 3 * Math.min(1, p.memory.grudge + p.memory.like)); sum += k; return k; }); let r = rnd() * sum; for (let i = 0; i < all.length; i++) if (w[i] && (r -= w[i]) <= 0) { const p = all[i]; p.busy = true; p.mood.anger = p.memory.grudge * 0.25; p.mood.fear = p.memory.fear * 0.3; return p; } return null; }
  const release = (p) => { if (p) p.busy = false; };
  /** Something the player did to this person. force 0..1 */
  function suffer(p, force) { const t = p.traits, m = p.mood, k = p.memory; m.anger = clamp(m.anger + force * (0.45 + 0.9 * t.temper) * (1.2 - 0.5 * t.patience)); m.fear = clamp(m.fear + force * (1.05 - t.courage) * 0.9); k.grudge = clamp(k.grudge + force * 0.5 * (1.3 - 0.6 * t.kind)); k.fear = clamp(k.fear + force * 0.35 * (1.1 - t.courage)); k.like = Math.max(0, k.like - force); k.hits++; dirty = true; }
  function calm(p, dt) { const m = p.mood, t = p.traits; m.anger = Math.max(0, m.anger - dt * lerp(0.012, 0.045, t.patience)); m.fear = Math.max(0, m.fear - dt * lerp(0.02, 0.06, t.courage)); }
  // old quarrels fade while the game is played: about a tenth in five minutes
  function forget(dt) { const k = Math.exp(-dt / 2800); for (const p of all) { p.memory.grudge *= k; p.memory.fear *= k; if (p.memory.grudge < 0.02) p.memory.grudge = 0; if (p.memory.fear < 0.02) p.memory.fear = 0; } }
  function save(force = false) { if (!dirty && !force) return; dirty = false; const m = all.filter((p) => p.memory.hits || p.memory.met).map((p) => [p.id, ...['grudge', 'like', 'fear'].map((k) => +p.memory[k].toFixed(2)), p.memory.hits, p.memory.fights, p.memory.met]); try { store?.setItem(STORE, JSON.stringify({ m })); } catch { /* storage is off */ } }
  return { all, pick, release, suffer, calm, forget, save, touch() { dirty = true; } };
}

// ---------------------------------------------------------------- what to do after being wronged
export const CHOICES = ['go', 'shout', 'fight', 'flee', 'police'];
const N = 7; // what the choice looks at: 1, temper, courage, anger, fear, player holds a weapon, player's strength so far
/** Starts from character and mood; the learned part W shifts it by how such choices ended before. */
export function createChooser(saved = null, rnd = Math.random) {
  const W = Object.fromEntries(CHOICES.map((c) => [c, Float32Array.from(saved?.[c]?.length === N ? saved[c] : new Array(N).fill(0))]));
  const see = (p, s) => [1, p.traits.temper, p.traits.courage, p.mood.anger, p.mood.fear, s.armed ? 1 : 0, s.strength ?? 0.5];
  const base = { go: (p, s) => 0.55 + 0.9 * p.traits.patience + 0.5 * p.traits.hurry - 1.9 * p.mood.anger, shout: (p, s) => 0.35 + 1.2 * p.mood.anger + 0.5 * p.traits.temper - 0.7 * p.mood.fear, fight: (p, s) => -0.95 + 2.1 * p.mood.anger + 1.1 * p.traits.temper + 0.9 * p.traits.courage - 1.6 * p.mood.fear - (s.armed ? 1.7 : 0) - (p.sex === 'f' ? 0.7 : 0) - (p.age > 55 ? 0.6 : 0), flee: (p, s) => -1 + 2.5 * p.mood.fear + (s.armed ? 1.4 : 0) - 0.8 * p.traits.courage, police: (p, s) => -0.7 + 1.3 * p.traits.care + 0.7 * p.mood.anger - 0.5 * p.traits.temper };
  function choose(p, s, allowed = CHOICES) { const f = see(p, s), u = allowed.map((c) => (base[c](p, s) + W[c].reduce((a, w, i) => a + w * f[i], 0)) / 0.3), top = Math.max(...u), e = u.map((v) => Math.exp(v - top)); let r = rnd() * e.reduce((a, b) => a + b, 0), i = 0; while (i < e.length - 1 && (r -= e[i]) > 0) i++; return { choice: allowed[i], f }; }
  /** How it ended for this person, -1 terrible .. 1 good. */
  function learn({ choice, f }, reward) { const w = W[choice], n = f.reduce((a, v) => a + v * v, 0); let guess = 0; for (let i = 0; i < N; i++) guess += w[i] * f[i]; const e = 0.25 * (clamp(reward, -1.5, 1) - guess) / n; for (let i = 0; i < N; i++) w[i] = clamp(w[i] + e * f[i], -1.5, 1.5); }
  return { choose, learn, W, dump: () => Object.fromEntries(CHOICES.map((c) => [c, [...W[c]].map((v) => +v.toFixed(3))])) };
}

// ---------------------------------------------------------------- what they say
const LINES = {
  shout: ['Koʻzing qayoqda?!', 'Haydashni qayerda oʻrgangansan?', 'Mashinamga nima qilding!', 'Hoy, sekinroq hayda!', 'Prava sotib olganmisan?'], shoutPolite: ['Uka, ehtiyot boʻling-da!', 'Shunaqa haydaydimi odam?', 'Yoʻlga qarang, iltimos!'],
  fight: ['Tush mashinadan!', 'Hozir koʻrsataman senga!', 'Kel bu yoqqa!', 'Oʻzing qidirding!'], drag: ['Chiq bu yoqqa!', 'Tush, gaplashamiz!'], again: ['Yana senmi?!', 'Seni eslab qolganman!', 'Oʻtgan safar yetmadimi?'],
  flee: ['Voy, yordam beringlar!', 'Tegmang menga!', 'Qochinglar!'], giveup: ['Boʻldi, boʻldi!', 'Yetar, taslimman!', 'Mayli, tegma!'], won: ['Endi bilib qoʻy!', 'Boshqa qilma!'], leave: ['Mayli, bu safar kechirdim.', 'Vaqtim yoʻq sen bilan.'],
  police: ['Politsiyaga qoʻngʻiroq qilyapman!', 'Raqamingizni yozib oldim!'], sorry: ['Uzr, men aybdorman!', 'Kechirasiz, koʻrmay qoldim!'], hello: ['Assalomu alaykum!', 'Yaxshimisiz?', 'Salom, qalaysiz?', 'Hormang!'], calmdown: ['Qoʻyinglar, uyat boʻladi!', 'Bas qilinglar!'], near: ['Ehtiyot boʻl!', 'Voy!', 'Sal qoldi-ya!'], thief: ['Mashinam! Ushlanglar!', 'Hoy, mashinamni qaytar!'], fire: ['Yonyapti! Qochinglar!'],
};
export const line = (kind, p = null, rnd = Math.random) => { const l = LINES[kind === 'shout' && p && p.traits.kind > 0.55 ? 'shoutPolite' : kind]; return l[Math.floor(rnd() * l.length)]; };
