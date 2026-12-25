// How the balls fly and what counts, the same numbers as windows/crates/game/src/balls/rules.rs. No three.js, no DOM.
// Everything is measured from the middle of the gate, or from the foot of the hoop's post: [side, height, ahead]. Side: to the right of whoever plays; ahead: towards them.
export const G = 9.81, STEP = 1 / 240;
const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), ss = (a, b, v) => { const t = clamp((v - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); }, len = (v) => Math.hypot(v[0], v[1], v[2]);
/** Numbers that look like chance but come out the same everywhere */
export function dice(seed) { let n = seed >>> 0 || 7; return () => { n ^= n << 13; n >>>= 0; n ^= n >>> 17; n ^= n << 5; n >>>= 0; return n / 4294967296; }; }
/** The bar fills and empties while the button is held */
export const power = (t, whole) => { const u = (t / whole) % 2; return u < 1 ? u : 2 - u; };

// ---------- penalties
export const GATE = { half: 2.5, high: 2.2, deep: 1.1, post: 0.05 }, BALL = 0.11, MARK = 9, FILL = 1.1, SHOTS = 5, AIM = [3.2, 0.12, 2.9];
/** Above this much power the ball rises over what was aimed at */
export const HOT = 0.78;
/** Level 0..6: goes up with every round won. quick: seconds before he moves, dive: seconds until he is stretched out, reach: metres to the side; sees: how often he follows the ball instead of his guess; lean: how long he gives himself away */
export const keeper = (level) => { const k = clamp(level, 0, 6); return { quick: 0.16 - 0.008 * k, dive: 0.5 - 0.02 * k, reach: 2.0 + 0.07 * k, sees: 0.1 + 0.055 * k, lean: 0.62 - 0.06 * k }; };
/** The ball leaves the mark. aim: [side, height] in the plane of the gate */
export function shoot(aim, p) { const v = 11 + 15 * p, t = MARK / v, y = aim[1] + Math.max(0, p - HOT) * 8; return { p: [0, BALL, MARK], v: [aim[0] / t, (y - BALL + 0.5 * G * t * (t + STEP)) / t, -v], t: 0, spin: 0, state: 'fly', net: null }; }
/** What the keeper does with it: a side to go to, -1, 0 or 1, and how high */
export function guess(level, lean, aim, roll) { const k = keeper(level), sees = roll() < k.sees, side = sees ? (Math.abs(aim[0]) < 0.6 ? 0 : Math.sign(aim[0])) : lean; return { side, high: side ? clamp(aim[1], 0.3, 1.9) : 1.2, far: side ? Math.min(k.reach, Math.max(1.1, Math.abs(aim[0]))) : 0 }; }
/** How far his jump is, 0 to 1 */
export const leap = (level, t) => { const k = keeper(level); return ss(0, 1, (t - k.quick) / k.dive); };
/** From his middle to his hands: two points [side, height] */
export function body(g, u) { return g.side ? [[g.side * g.far * 0.42 * u, 0.95 + (g.high * 0.75 - 0.95) * u], [g.side * g.far * u, 1.25 + (g.high - 1.25) * u]] : [[0, 0.35], [0, 1.65]]; }
const HAND = 0.3;
function against(b, n, over, bounce) { const into = b.v[0] * n[0] + b.v[1] * n[1] + b.v[2] * n[2]; for (let i = 0; i < 3; i++) { b.p[i] += n[i] * over; if (into < 0) b.v[i] -= (1 + bounce) * into * n[i]; } return Math.max(0, -into); }
function ground(b, r) { if (b.p[1] >= r) return 0; b.p[1] = r; const hit = Math.max(0, -b.v[1]); b.v[1] = hit > 0.6 ? hit * 0.55 : 0; const k = hit > 0.6 ? 0.82 : 1 - 0.9 * STEP; b.v[0] *= k; b.v[2] *= k; return hit; }
/** One small step. Gives what was hit: 'post', 'net', 'save', 'ground', or null. b.state becomes goal, saved, out */
export function roll(b, g, level) {
  b.t += STEP; b.v[1] -= G * STEP; for (let i = 0; i < 3; i++) b.p[i] += b.v[i] * STEP; let what = null; const { half, high, deep, post } = GATE, p = b.p, inside = b.state === 'goal', r = BALL + post;
  if (!inside && p[2] < 0.35 && p[2] > -0.1 && b.state === 'fly' && g) { // the keeper stands a step before the line
    const [m, h] = body(g, leap(level, b.t)), dx = h[0] - m[0], dy = h[1] - m[1], u = clamp(((p[0] - m[0]) * dx + (p[1] - m[1]) * dy) / (dx * dx + dy * dy || 1), 0, 1), x = p[0] - m[0] - dx * u, y = p[1] - m[1] - dy * u, d = Math.hypot(x, y);
    if (d < HAND) { b.state = 'saved'; what = 'save'; b.v = [b.v[0] * 0.2 + (x / (d || 1)) * 3.2, Math.abs(b.v[1]) * 0.3 + 1.6, Math.abs(b.v[2]) * 0.24]; }
  }
  if (!inside && Math.abs(p[2]) < r) { // posts and the bar are round
    for (const s of [-half - post, half + post]) { const x = p[0] - s, d = Math.hypot(x, p[2]); if (d < r && p[1] < high + post) { against(b, [x / d, 0, p[2] / d], r - d, 0.6); what = 'post'; } }
    const y = p[1] - high - post, d = Math.hypot(y, p[2]); if (d < r && Math.abs(p[0]) < half + post) { against(b, [0, y / d, p[2] / d], r - d, 0.6); what = 'post'; }
  }
  if (b.state === 'fly' && p[2] < -BALL) b.state = Math.abs(p[0]) < half && p[1] < high ? 'goal' : 'out';
  if (b.state === 'fly' && (b.t > 2.6 || p[2] > MARK + 2)) b.state = 'out';
  if (b.state === 'goal') { // the net gives way and swallows the speed
    const back = deep - BALL, over = [Math.max(0, -p[2] - back), Math.max(0, Math.abs(p[0]) - half + BALL), Math.max(0, p[1] - high + BALL)], most = Math.max(...over);
    if (most > 0) { if (!b.net) what = 'net'; b.net = [p[0], p[1], p[2], most]; const k = 1 - 9 * STEP; for (let i = 0; i < 3; i++) b.v[i] *= k; b.v[2] += over[0] * 60 * STEP; b.v[0] -= Math.sign(p[0]) * over[1] * 60 * STEP; b.v[1] -= over[2] * 60 * STEP; }
    else if (b.net) b.net[3] = Math.max(0, b.net[3] - 0.9 * STEP);
    if (p[2] > -BALL && b.v[2] > 0) { p[2] = -BALL; b.v[2] = 0; }
  }
  const hit = ground(b, BALL); if (hit > 1.2 && !what) what = 'ground'; b.spin += (len([b.v[0], 0, b.v[2]]) / BALL) * STEP; return what;
}
/** The yard boy's own result: more goals than this wins */
export const recordGate = (level) => (level < 3 ? 2 : 3);

// ---------- the hoop
export const RIM = { y: 3.05, a: 1.4, r: 0.2286, tube: 0.011 }, BOARD = { a: 1.02, half: 0.6, low: 2.92, high: 3.72 }, HBALL = 0.12, HAND_HIGH = 2.15, HFILL = 1.5, MINUTE = 60;
/** Where one throws from: [side, ahead], how steep, points */
export const FROM = [{ name: 'Yaqin', at: [0, 4], tilt: 1.02, pay: 1 }, { name: 'Oʻrta', at: [-2.9, 5], tilt: 0.95, pay: 2 }, { name: 'Uzoq', at: [1.4, 8.1], tilt: 0.9, pay: 3 }];
/** How fast the ball leaves the hands */
export const speed = (p) => 4.9 + 4.4 * p;
/** So much power goes through the middle of the ring */
export function right(n) { const f = FROM[n], d = Math.hypot(f.at[0], f.at[1] - RIM.a) - 0.28, y = RIM.y - HAND_HIGH, c = Math.cos(f.tilt); return (Math.sqrt((G * d * d) / (2 * c * c * (d * Math.tan(f.tilt) - y))) - 4.9) / 4.4; }
/** Whoever is nearly right is helped a little */
export const helped = (n, p) => { const d = p - right(n); return p - d * 0.5 * (1 - ss(0.05, 0.2, Math.abs(d))); };
/** The hands are a little before the body */
export function toss(n, q) { const p = helped(n, q), f = FROM[n], dx = -f.at[0], dz = RIM.a - f.at[1], l = Math.hypot(dx, dz), v = speed(p), h = v * Math.cos(f.tilt); return { p: [f.at[0] + (dx / l) * 0.28, HAND_HIGH, f.at[1] + (dz / l) * 0.28], v: [(dx / l) * h, v * Math.sin(f.tilt) + 0.5 * G * STEP, (dz / l) * h], t: 0, spin: 0, state: 'fly', touched: false, through: -1 }; }
/** One small step. 'rim', 'board', 'hit', 'ground', or null. b.state becomes hit or out */
export function drop(b) {
  b.t += STEP; const was = b.p[1]; b.v[1] -= G * STEP; for (let i = 0; i < 3; i++) b.p[i] += b.v[i] * STEP; const p = b.p; let what = null;
  if (p[1] > BOARD.low - HBALL && p[1] < BOARD.high + HBALL && Math.abs(p[0]) < BOARD.half + HBALL) { // the nearest point of the board
    const n = [p[0] - clamp(p[0], -BOARD.half, BOARD.half), p[1] - clamp(p[1], BOARD.low, BOARD.high), p[2] - BOARD.a], d = len(n); if (d < HBALL && d > 1e-6) { if (against(b, n.map((k) => k / d), HBALL - d, 0.62) > 0.3) what = 'board'; b.touched = true; }
  }
  const x = p[0], z = p[2] - RIM.a, l = Math.hypot(x, z) || 1e-6, n = [x - (x / l) * RIM.r, p[1] - RIM.y, z - (z / l) * RIM.r], d = len(n), R = HBALL + RIM.tube; if (d < R && d > 1e-6) { if (against(b, n.map((k) => k / d), R - d, 0.5) > 0.3) what = 'rim'; b.touched = true; }
  if (b.state === 'fly' && was >= RIM.y && p[1] < RIM.y && Math.hypot(p[0], p[2] - RIM.a) < RIM.r) { b.state = 'hit'; b.through = 0; what = 'hit'; }
  if (b.through >= 0 && p[1] > RIM.y - 0.45) { b.through += STEP; const k = 1 - 7 * STEP; b.v[0] *= k; b.v[2] *= k; b.v[1] *= 1 - 3 * STEP; const o = Math.hypot(p[0], p[2] - RIM.a), most = 0.1; if (o > most) { p[0] *= most / o; p[2] = RIM.a + (p[2] - RIM.a) * (most / o); } } // the net holds it for a moment
  const hit = ground(b, HBALL); if (hit > 1.2 && !what) what = 'ground'; if (b.state === 'fly' && (hit || b.t > 4)) b.state = 'out'; b.spin += 9 * STEP; return what;
}
/** The bar of a throw fills in so many seconds: quicker with every hit in a row, so the eye has to stay on it */
export const fills = (run) => HFILL * (1 - 0.07 * Math.min(run, 6));
/** Points for the hit number `run` in a row: from the third on they count double */
export const points = (n, run) => FROM[n].pay * (run >= 3 ? 2 : 1);
export const recordHoop = (level) => 14 + 6 * clamp(level, 0, 6);

// ---------- money
export const STAKES = [0, 5_000, 10_000], DAY = 2592, MOST = 50_000;
/** What may still be staked today. b: the saved { day, put }, clock: seconds played */
export const left = (b, clock) => (b.day === Math.floor(clock / DAY) ? Math.max(0, MOST - b.put) : MOST);
