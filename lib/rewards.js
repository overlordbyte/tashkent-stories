// The pay table of the missions, the same file the game itself uses.
import { REWARDS } from '../public/city/missions/rewards.js';
import { worth } from '../public/city/garage/save.js';
import { worthExtras } from '../public/city/extras/save.js';

/** Lowers sums that the finished missions could not have paid. Money may be less than earned (fines), never more than what is left after the cars, homes, businesses and clothes. */
export function capProgress(p) {
  const done = {};
  let total = 0;
  for (const [id, d] of Object.entries(p.done)) {
    const pay = Object.hasOwn(REWARDS, id) ? REWARDS[id] : null;
    const most = pay && d.times > 0 ? pay.first + (d.times - 1) * pay.repeat : 0;
    done[id] = { ...d, paid: Math.min(d.paid, most) };
    total += done[id].paid;
  }
  return { ...p, done, money: Math.max(0, Math.min(p.money, total - worth(p.garage) - worthExtras(p.extras))) };
}
