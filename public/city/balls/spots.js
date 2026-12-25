// Where the yard gates and the basketball posts stand, the same as windows/crates/game/src/balls/spots.rs (found and tested there). No three.js, no DOM.
/** The painted ground: half its width, and from where to where it goes in front of the gate or the post */
export const COURT = { gate: [4.2, -1.5, 12.6], hoop: [5, -1.2, 11.2] };
export const SPOTS = [
  ['gate', 'Olmazor koʻchasi hovlisi', -2189, -601, 3.1416],
  ['gate', 'Skver ortidagi hovli', 160, -144, 2.3562],
  ['gate', 'Nukus koʻchasi hovlisi', 844, 1232, 5.4978],
  ['hoop', 'Botir Zokirov koʻchasi maydonchasi', -2045, -537, 0.7854],
  ['hoop', 'Amir Temur koʻchasi maydonchasi', -48, 144, 3.927],
  ['hoop', 'Moshtabib hovlisi', 764, 1240, 1.5708],
].map(([kind, name, x, z, heading], i) => ({ i, kind, name, x, z, heading }));
/** A point measured from it: to the right of somebody who stands before it and looks at it, and ahead of it */
export const point = (s, side, ahead) => { const a = Math.sin(s.heading), c = Math.cos(s.heading); return { x: s.x + side * c + ahead * a, z: s.z - side * a + ahead * c }; };
/** Here one asks for a game */
export const pad = (s) => (s.kind === 'gate' ? point(s, 3, 11.2) : point(s, 4, 9.8));
/** Pillars for city.collide, [dx, dz, radius]: the posts and the net of a gate, the post of a hoop */
export const solidOf = (kind) => { if (kind === 'hoop') return [[0, 0, 0.12]]; const l = []; for (const s of [-2.5, 2.5]) for (let a = 0; a > -1.2; a -= 0.22) l.push([s, a, 0.1]); for (let x = -2.3; x < 2.4; x += 0.23) l.push([x, -1.1, 0.1]); return l; };
/** Round pieces of ground without grass that cover the court */
export const bareOf = (s) => { const [w, from, to] = COURT[s.kind], l = [], r = w * 0.75; for (let a = from + r * 0.6; a < to; a += r) for (const x of [-w / 2, w / 2]) l.push({ ...point(s, x, Math.min(a, to - r * 0.6)), r: Math.hypot(w / 2, r * 0.6) + 0.1 }); return l; };
