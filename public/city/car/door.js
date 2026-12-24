// How the door of a car moves; the same as windows/crates/game/src/people/doors.rs. A hand leads it on the two curves, a door that was let go swings by itself.
// The latch gives first, then the weight of the door comes along and the strap stops it. Shutting begins slowly and ends fast, in the lock.
const clamp = (v) => Math.min(1, Math.max(0, v));

// 0 shut to 1 open; t: 0 to 1, from the hand at the handle until the door stands
export function open(t) { t = clamp(t); const latch = 0.035 * Math.min(1, t / 0.12), u = Math.max(0, (t - 0.1) / 0.9), swing = u < 0.45 ? 2.6 * u * u : 1 - 0.4735 * ((1 - u) / 0.55) ** 2.717; return latch + (1 - latch) * swing; }
// 1 open to 0 shut
export function shut(t) { t = clamp(t); return 1 - t * t * (0.55 + 0.45 * t); }

// d: { at, speed }, speed is not 0 while it swings by itself; to: where the hand has it
export function follow(d, to, dt, push = 15) {
  const way = to - d.at;
  if (Math.abs(way) > 0.3 || (d.speed && way * d.speed > 0)) { // let go, or thrown
    d.speed += push * Math.sign(way) * dt; const next = d.at + d.speed * dt;
    if ((to - next) * way <= 0) { d.at = to; d.speed = 0; } else d.at = next;
  } else { d.speed = 0; d.at += way * Math.min(1, dt * 45); if (Math.abs(way) < 0.002) d.at = to; }
}
