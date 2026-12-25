// Where the bank stands and what lies where behind its door. The same as windows/crates/game/src/bank/spot.rs. No three.js, no DOM.
// A place inside is [side, ahead] from the door: side is left as one steps out, ahead is towards the street, so the hall has minus.
export const BANK = { name: 'Yostiq bank', x: 608.86, z: -389.32, heading: 0.535, key: 'bank' };
/** The ring is so far in front of the door; columns: how far from the middle, how far before the wall, how thick */
export const PAD = 3.6, SIZE = [12.6, 0.8], COLUMNS = [[-5.7, -3.75, -1.8, 1.8, 3.75, 5.7], 1.75, 0.34];
/** The hall lies so deep below the city, right under the houses behind the bank: far below any metro */
export const DEEP = -160, HIGH = 5;

const S = Math.sin(BANK.heading), C = Math.cos(BANK.heading);
export const point = (side, ahead) => ({ x: BANK.x + side * C + ahead * S, z: BANK.z - side * S + ahead * C });
export const local = (x, z) => { const a = x - BANK.x, b = z - BANK.z; return [a * C - b * S, a * S + b * C]; };
export const reach = (m) => { const [x, a] = local(m.x, m.z); return Math.hypot(x, a - Math.min(PAD, Math.max(0, a))); };

export const DOOR = [0, -1.7], VAULT = [7, -17.9], JAM = [0, 0.75];
/** Who is in the hall: model, side, ahead, where they look (0: to the street, PI: to the vault) */
export const CLERKS = [['f16', -7.6, -12.3, 0], ['f5', -3.5, -12.3, 0], ['f15', 0.6, -12.3, 0]];
export const GUARDS = [['m19', -2.4, -1.5, 2.9], ['m20', 5.2, -12.4, 0.5]];
export const GUESTS = [['m2', -7.5, -9.7, Math.PI], ['f1', -3.4, -9.75, Math.PI], ['m13', 0.7, -9.7, Math.PI], ['f7', -8.7, -8.2, 0.6], ['m5', 7.3, -6.1, Math.PI]];
/** Two officers come in by the door */
export const ENTRY = [[-0.7, -1.2], [0.7, -1.2]];
/** Somebody who walks from one part to another goes through these, in the order of `ahead` */
export const WAY = [[2.4, -9.6], [6.6, -11.2], [7, -14.6], [7, -18.6], [7, -20.4]];
