// Where the bots practise: small, fast copies of three situations from the game, with the game's own numbers
// (walking and turning from character.js, driving from traffic.js, punches from combat.js). No graphics, no dependencies.
// The same files train the bots beforehand (tools/train.mjs) and in the player's browser (worker.js).
//   gym.sizes            the network's shape
//   gym.run(act, R, lesson)  one exercise; act(x, out) is the bot; returns { score, ... }. lesson: a mistake made in the real game
import { forward, count } from './net.js';
const clamp = (v, a = 0, b = 1) => (v < a ? a : v > b ? b : v), wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a)), lerp = (a, b, t) => a + (b - a) * t;

// ------------------------------------------------------------------ on foot: a car is coming
/** What a walker notices, in the car's frame. `out` side is where the pavement is. */
export function seeCar(x, { px, pz, vx, vz, cx, cz, ch, cv, yaw = 0, ca = 0, kerb = 0, kerbDist = 2, courage = 0.5 }) {
  const s = Math.sin(ch), k = Math.cos(ch), dx = px - cx, dz = pz - cz, along = dx * s + dz * k, side = dx * k - dz * s, t = clamp(along / Math.max(2, cv), 0, 3), drift = 0.5 * yaw * cv * t * t; // where a bend carries the car
  x[0] = clamp(along / 20, -0.5, 2); x[1] = clamp(side / 3, -1.5, 1.5); x[2] = cv / 15; x[3] = t / 1.5 - 1; x[4] = clamp((side - drift) / 3, -1.5, 1.5); x[5] = clamp((vx * s + vz * k) / 6, -1, 1); x[6] = clamp((vx * k - vz * s) / 6, -1, 1); x[7] = clamp(ca / 8, -1, 1); x[8] = kerb * clamp(1.3 - kerbDist / 5, 0.2, 1); x[9] = courage * 2 - 1; return x;
}
/** The answer: a direction in the car's frame and stand / walk / sprint, turned into world axes. */
export function stepAside(o, ch) { const l = Math.hypot(o[0], o[1]) || 1, s = Math.sin(ch), k = Math.cos(ch), a = o[1] / l, b = o[0] / l; return { x: a * s + b * k, z: a * k - b * s, gait: o[2] < -0.4 ? 'stand' : o[2] < 0.1 ? 'walk' : 'sprint' }; }
const GAIT = { stand: 0, walk: 1.4, run: 3.05, sprint: 6 };
export const walker = {
  sizes: [10, 14, 3],
  run(act, R, lesson = null) {
    const x = new Float32Array(10), o = new Float32Array(3), dt = 1 / 30; let px = 0, pz = 0, h = R() * 6.283, sp = R() < 0.35 ? 0 : 0.7 + R() * 0.9;
    let cv = lesson ? lesson.v : 4 + R() * 19, ch = 0, cx, cz, kind = R(), yaw = 0, ca = 0; const lim = () => 7 / Math.max(6, cv);
    const from = lesson ? clamp(lesson.along * lerp(0.85, 1.2, R()), 6, 40) : cv * (0.9 + R() * 1.6); cx = -(lesson ? lesson.side + (R() - 0.5) * 0.8 : (R() - 0.5) * 4.4); cz = -from; if (lesson) { cv *= lerp(0.9, 1.12, R()); h = lesson.h + (R() - 0.5) * 0.6; sp = lesson.speed; }
    const kerb = lesson ? lesson.kerb : R() < 0.5 ? 1 : -1, kd = 0.4 + R() * 4, wall = kd + 1.2 + R() * 4, courage = R(), bend = (R() - 0.5) * 1.6, late = 0.05 + R() * 0.3, gasp = R() * 0.2;
    const mode = lesson ? lesson.mode : kind < 0.34 ? 'straight' : kind < 0.52 ? 'bend' : kind < 0.68 ? 'brake' : kind < 0.8 ? 'weave' : 'chase'; // chase: a driver who aims at people
    let gx = Math.sin(h), gz = Math.cos(h), want = sp, next = late + gasp, cost = 0, near = 9, hit = 0, T = 0;
    for (; T < 5; T += dt) {
      ca = 0; if (mode === 'bend') yaw = clamp(bend, -lim(), lim()); else if (mode === 'weave') yaw = Math.sin(T * 3 + bend * 4) * lim() * 0.8; else if (mode === 'brake' && T > 0.4 + late) ca = -6.5; else if (mode === 'chase') { const a = wrap(Math.atan2(px - cx, pz - cz) - ch); yaw = clamp(a * 3, -lim(), lim()); if (T < 1.5) ca = 1.5; }
      cv = Math.max(0, cv + ca * dt); ch += yaw * dt; cx += Math.sin(ch) * cv * dt; cz += Math.cos(ch) * cv * dt;
      if (T >= next) { next += 0.18 + R() * 0.1; seeCar(x, { px, pz, vx: Math.sin(h) * sp, vz: Math.cos(h) * sp, cx, cz, ch, cv, yaw, ca, kerb, kerbDist: Math.max(0, kd - px * kerb), courage }); act(x, o); const a = stepAside(o, ch); gx = a.x; gz = a.z; want = GAIT[a.gait]; }
      // the same body as character.js walk()
      const diff = wrap(Math.atan2(gx, gz) - h), turn = lerp(6.2, 3.1, clamp((sp - 1) / 4.5)); let w = want; if (Math.abs(diff) > 1.9 && sp > 2) w = 0; else w *= lerp(1, sp < 0.6 ? 0.25 : 0.55, clamp((Math.abs(diff) - 0.5) / 1.1)); h = wrap(h + clamp(diff * 7, -turn, turn) * dt); sp += clamp(w - sp, -lerp(4.5, 6.5, clamp((sp - 1) / 4)) * dt, lerp(4.2, 2.3, clamp((sp - 1) / 4)) * dt);
      px += Math.sin(h) * sp * dt; pz += Math.cos(h) * sp * dt; if (px * kerb > wall) px = wall * kerb; cost += sp * dt * 0.02;
      const s = Math.sin(ch), k = Math.cos(ch), dx = px - cx, dz = pz - cz, al = Math.abs(dx * s + dz * k), si = Math.abs(dx * k - dz * s), d = Math.hypot(Math.max(0, al - 2.3), Math.max(0, si - 0.88)); if (d < near) near = d;
      if (d < 0.27) { if (cv > 3.05) { hit = cv; break; } cost += dt; } if (dx * s + dz * k < -4 || cv < 0.3) break;
    }
    return { score: -(hit ? 1 + hit / 12 : 0) - cost - (hit ? 0 : 0.35 * Math.max(0, 0.8 - near)) - (hit || px * kerb > kd ? 0 : 0.06), hit: hit ? 1 : 0 };
  },
  // what people in the game did before: straight away from the car's line, always at full speed
  rule(x, o) { const m = x[1] || 0.01; o[0] = Math.abs(m) * 3 > 1.9 || x[0] * 20 > x[2] * 15 * 1.5 + 3 ? 0 : Math.sign(m); o[1] = 0; o[2] = o[0] ? 1 : -1; },
};

// ------------------------------------------------------------------ at the wheel: how hard to press which pedal
/** What a driver notices. lead: { gap, speed } or null; mood and character are part of what drives them. */
export function seeRoad(x, { speed, limit, gap = 1e9, lead = 0, accel = 0, hurry = 0.5, care = 0.5, fear = 0, anger = 0 }) {
  const on = gap < 80, close = speed - lead, ttc = on && close > 0.1 ? Math.max(0, gap) / close : 9; x[0] = speed / 15; x[1] = (limit - speed) / 8; x[2] = on ? 1 - Math.sqrt(clamp(gap, 0, 80) / 80) * 2 : -1; x[3] = on ? clamp(close / 10, -1, 2) : -0.3; x[4] = on ? lead / 15 : 1; x[5] = 1 - clamp(ttc, 0, 6) / 3; x[6] = on ? clamp((gap - 2) / Math.max(2, speed * 1.4) - 1, -1, 1.5) : 1.5; x[7] = accel / 6; x[8] = hurry * 2 - 1; x[9] = care * 2 - 1; x[10] = fear * 2 - 1; x[11] = anger * 2 - 1; return x;
}
export const pedal = (o, pull = 2) => (o[0] > 0 ? o[0] * pull : o[0] * 8.2);
export const driver = {
  sizes: [12, 14, 1],
  run(act, R, lesson = null) {
    const x = new Float32Array(12), o = new Float32Array(1), dt = 1 / 20, hurry = R(), care = R(), fear = R() < 0.7 ? 0 : R(), anger = R() < 0.7 ? 0 : R(), pull = lerp(1.3, 2.4, R()); let limit = 5 + R() * 15, v = limit * R(), a = 0, gap = 8 + R() * 60, u = limit * R(), au = 0, plan = 'cruise', planT = 1 + R() * 3, score = 0, dist = 0, crash = 0, tight = 0, want = u, keep = null, T = 0, look = 0, act0 = 0, harsh = 0;
    if (lesson) { limit = Math.max(6, lesson.limit); v = lesson.speed * lerp(0.9, 1.1, R()); gap = 1e9; planT = 0.5 + R(); }
    let told = !lesson;
    for (; T < 26; T += dt) {
      if ((planT -= dt) < 0) { // what happens in front: ordinary driving, sudden braking, somebody cutting in, a person on the road, nobody
        if (!told) { told = true; gap = Math.max(4, lesson.gap * lerp(0.85, 1.2, R())); u = lesson.lead; want = lesson.lead; plan = 'cruise'; planT = 3; au = 0; }
        else { const r = R(); planT = 1.5 + R() * 5; if (plan === 'person') { gap = keep ?? 1e9; u = want = limit * R(); keep = null; plan = 'cruise'; }
          else if (r < 0.42) { plan = 'cruise'; want = limit * (0.3 + R() * 0.9); if (gap > 90) { gap = 45 + R() * 40; u = want; } } else if (r < 0.6) { plan = 'brake'; want = 0; planT = 2 + R() * 3; } else if (r < 0.74) { plan = 'cut'; const g = 4 + R() * 10 + Math.max(0, (v - limit * 0.6) ** 2 / 14); if (g < gap) { gap = g; u = Math.max(limit * 0.45, v - R() * 3); want = u + R() * 3; } } else if (r < 0.86) { const g = (v * v) / 13 + v * 0.35 + 3 + R() * 14; if (g < gap) { plan = 'person'; keep = null; gap = g; u = want = 0; planT = 2 + R() * 3; } } else { plan = 'free'; gap = 1e9; u = want = 0; } }
      }
      au = plan === 'brake' ? -7.5 : clamp((want - u) * 1.5, -3, 2); const u0 = u; u = Math.max(0, u + au * dt); if (gap < 1e8) gap += ((u0 + u) / 2 - v) * dt;
      if ((look -= dt) <= 0) { look = 0.1; seeRoad(x, { speed: v, limit, gap, lead: u, accel: a, hurry, care, fear, anger }); act(x, o); act0 = pedal(o, pull); }
      a += (act0 - a) * Math.min(1, dt * (act0 < -3 ? 14 : 6)); v = Math.max(0, v + a * dt); dist += v * dt;
      const cap = limit * (0.86 + 0.24 * hurry + 0.1 * anger - 0.12 * fear), room = 2 + v * (0.75 + 0.9 * care + 0.7 * fear - 0.35 * anger); score += dt * ((0.7 + 0.6 * hurry) * Math.min(1, v / cap) - 1.6 * Math.max(0, v / cap - 1) * 2 - 0.018 * (1.5 - hurry * 0.7) * a * a - (0.9 + care) * clamp(1 - gap / room) - (gap < 1.2 ? 1.5 : 0));
      if (a < -5) harsh += dt; if (gap < 1.2 && v > 1) tight += dt; if (gap < 0) { crash = 1; score -= 14 + 1.5 * Math.max(0, v - u); break; }
    }
    return { score: score / 10, crash, km: dist / 1000, mean: v, tight, harsh };
  },
  rule(x, o) { // the traffic's own formula
    const v = x[0] * 15, L = v + x[1] * 8, g = 80 * ((1 - x[2]) / 2) ** 2, on = x[2] > -1, close = x[3] * 10, pull = 2, s = 1.9 + Math.max(0, v * 1.3 + (v * close) / (2 * Math.sqrt(pull * 2.4))); let a = v > L ? Math.max(-3.4, (L - v) * 2.2) : pull * (1 - (v / L) ** 4); if (on) a = Math.min(a, g < 0.5 ? -8 : pull * (1 - (s / Math.max(0.05, g)) ** 2)); o[0] = a > 0 ? a / pull : Math.max(-1, a / 8.2); },
};

// ------------------------------------------------------------------ a fist fight: footwork and timing
export const REACH = 1.3; // a fist lands when the other is this close at the moment of the blow (combat.js: reach 0.95 + 0.35)
/** me and foe: { hp, st, cool, swing, down }, d distance, dv closing speed, reach the foe's */
export function seeFoe(x, me, foe, d, dv, reach, temper) { x[0] = clamp(d / 1.5 - 1, -1, 2); x[1] = clamp(dv / 3, -1, 1); x[2] = me.hp / 50 - 1; x[3] = foe.hp / 50 - 1; x[4] = me.st / 50 - 1; x[5] = foe.st / 50 - 1; x[6] = clamp(me.cool, 0, 0.8) * 2 - 0.8; x[7] = clamp(foe.cool, 0, 0.8) * 2 - 0.8; x[8] = foe.swing ? 1 : -1; x[9] = clamp((d - reach) * 2, -1, 1.5); x[10] = foe.down ? 1 : -1; x[11] = temper * 2 - 1; return x; }
// how a person at the keyboard fights. In the game these five numbers are measured from the real player.
export const HABITS = { rush: 0.8, rate: 0.7, back: 0.15, side: 0.1, range: 1.15 };
export const anyHabits = (R) => ({ rush: 0.3 + R() * 0.7, rate: R() < 0.12 ? 0 : 0.15 + R() * 0.85, back: R() < 0.5 ? 0 : R() * 0.7, side: R() * 0.5, range: 0.95 + R() * 0.45 });
export const fighter = {
  sizes: [12, 14, 3],
  run(act, R, lesson = null) {
    const x = new Float32Array(12), o = new Float32Array(3), dt = 1 / 30, temper = R(), H = lesson ? Object.fromEntries(Object.entries(lesson.habits).map(([k, v]) => [k, v * lerp(0.85, 1.15, R())])) : anyHabits(R), bat = lesson ? lesson.bat : R() < 0.12, reach = bat ? 1.7 : REACH, body = () => ({ hp: 100, st: 60 + R() * 40, cool: R() * 0.4, swing: 0, down: 0, v: 0, push: 0 });
    const me = body(), foe = body(), delay = 0.1 + R() * 0.15, seen = []; let d = 1.2 + R() * 2.5, T = 0, look = 0, cx = 0, cw = 0, punch = false, mood = 0, moodT = 0, dealt = 0, taken = 0, idle = 0, blows = 0, landed = 0; me.hp = 55 + R() * 45;
    const strike = (a, t, r, bat, mine) => { if (d < r) { const tired = 0.6 + 0.4 * a.st / 100, high = R() < 0.55, dmg = (bat ? 34 : 11) * tired * (high ? 1.25 : 1) * (0.85 + R() * 0.3), weak = t.hp < 45 && R() < 0.45; t.hp -= dmg; t.push = bat ? 2.4 : weak ? 2.3 : 0.92 * tired; if (bat || weak) { t.down = 2.6; t.swing = 0; } if (mine) { dealt += dmg; landed++; } else taken += dmg; } };
    const swing = (a, rate) => { const len = (1 + (1 - a.st / 100) * 0.5) / rate; a.cool = len * 0.92; a.swing = len * (rate < 2 ? 0.46 : 0.36); a.st = Math.max(0, a.st - 2.5); };
    for (; T < 20; T += dt) {
      seen.push([foe.cool, foe.swing > 0, d, me.v + foe.v]); const s = seen[Math.max(0, seen.length - 1 - Math.round(delay / dt))];
      if ((look -= dt) <= 0) { look = 0.1; seeFoe(x, me, { hp: foe.hp, st: foe.st, cool: s[0], swing: s[1], down: foe.down > 0 }, d, me.v + foe.v, reach, temper); act(x, o); cx = o[0]; cw = o[1]; punch = o[2] > 0; }
      if ((moodT -= dt) <= 0) { moodT = 0.25 + R() * 0.6; mood = R() < H.back ? -1 : R() < H.rush ? 1 : 0; }
      for (const [q, w] of [[me, cx], [foe, mood > 0 ? (d > H.range ? 1 : 0) : mood]]) { q.cool -= dt; if (q.down > 0) { q.down -= dt; q.v = 0; } else { const to = w > 0 ? w * 2.7 : w * 1.8; q.v += clamp(to - q.v, -4.6 * dt, 4.2 * dt); } if (q.push > 0) { d += q.push * dt; q.push = Math.max(0, q.push - dt * 3); } q.st = clamp(q.st + (Math.abs(q.v) > 2 ? -0.75 : 3.5) * dt, 0, 100); }
      d = Math.max(0.55, d - (me.v + foe.v) * dt); if (d <= 0.56) { me.v = Math.min(me.v, 0); foe.v = Math.min(foe.v, 0); } const slip = Math.abs(cw) * 0.12; // walking round somebody makes blows miss a little more often
      if (me.swing > 0 && (me.swing -= dt) <= 0) strike(me, foe, REACH, false, true); if (foe.swing > 0 && (foe.swing -= dt) <= 0 && R() > slip) strike(foe, me, reach, bat, false);
      if (punch && me.cool <= 0 && me.down <= 0 && me.swing <= 0) { swing(me, 2.1); blows++; } if (foe.cool <= 0 && foe.down <= 0 && foe.swing <= 0 && d < reach + 0.35 && R() < H.rate * dt * 9) swing(foe, bat ? 1.2 : 2.1);
      if (d > 2) idle += dt; else if (d < 0.78) idle += dt * 0.8; /* nose to nose looks wrong and leaves no room to swing */ if (me.hp <= 0 || foe.hp <= 0) break;
    }
    return { score: (dealt * (0.75 + 0.5 * temper) - taken * (1.25 - 0.5 * temper) + (foe.hp <= 0 ? 25 : 0) - (me.hp <= 0 ? 25 : 0) - idle * (1.5 + 2 * temper) - (blows - landed) * 0.35) / 50, win: foe.hp <= 0 ? 1 : 0, lose: me.hp <= 0 ? 1 : 0, dealt, taken };
  },
  rule(x, o) { o[0] = x[0] > 0.98 / 1.5 - 1 ? 1 : 0; o[1] = 0; o[2] = x[0] < 1.2 / 1.5 - 1 && Math.random() < 0.09 ? 1 : -1; }, // brawl() in combat.js: walk up, punch about every 1.2 s
};

export const GYMS = { walker, driver, fighter };
export const actor = (gym, w) => { const hid = new Float32Array(gym.sizes[1]); return (x, o) => forward(w, gym.sizes, x, o, hid); };
/** Average over n exercises. share: how many of them repeat real mistakes. */
export function test(gym, act, n, seed, random, lessons = [], share = 0.4) { const sum = {}; for (let i = 0; i < n; i++) { const R = random(seed * 7919 + i * 104729), l = lessons.length && i < n * share ? lessons[i % lessons.length] : null, r = gym.run(act, R, l); for (const k in r) sum[k] = (sum[k] || 0) + r[k] / n; } return sum; }
export { count };
