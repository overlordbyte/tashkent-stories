// Where the places stand: middle of the front, and which way it looks. The same as windows/crates/game/src/places/spots.rs. Fronts lean on a wall of a real house, stalls stand free beside the pavement. Two homes (1 and 5) are a few steps away from there: on the site a neighbour's house stands before that door. No three.js, no DOM.

/** Of the building: width, depth, height */
export const SIZE = { clothes: [7, 0.8, 3.7], barber: [5, 0.8, 3.5], food: [3.6, 2, 2.75], home: [4.6, 1.2, 3.4], firm: [7, 0.8, 3.7] };
/** The player stands so far in front of the door */
export const PAD = 1.9;

// kind, number among its own kind, name, x, z, heading; in the order of the signs in front.webp
export const ALL = [
  ['clothes', 0, 'Kiyinib ol', 133.77, 209.42, 2.225], ['clothes', 1, 'Bozordan arzon', -1291.02, -1007.94, 3.058], ['clothes', 2, 'Kelinposhsha didi', 268.9, -1464.78, -2.081], ['clothes', 3, 'Katta oʻlcham ham bor', -607.59, 1788.56, -0.05],
  ['barber', 0, 'Qaychi aka', -331.77, 272.73, -1.889], ['barber', 1, 'Kal boʻlmaysiz', 1107.17, -886.64, 1.204], ['barber', 2, 'Boshingiz bizda', -684.02, 1526.79, -2.418],
  ['food', 0, 'Kuyib qolgan somsa', 136.55, -45.57, 1.808], ['food', 1, 'Osh damda', -598.9, 805.44, -0.3], ['food', 2, 'Choʻzma lagʻmon', 313.2, -992.38, 3], ['food', 3, 'Choy tekin emas', 881.02, 1879.39, -2.397], ['food', 4, 'Tutuni bizdan', -2171.73, 287.35, 2.176],
  ['home', 0, 'Panel uydagi kvartira', 751.84, 738.71, 0.938], ['home', 1, 'Qoʻshnisi jim kvartira', -1776.77, 935.49, -1.222], ['home', 2, 'Balkonli kvartira', -944.25, 2442.68, 0.605], ['home', 3, 'Yevroremontli kvartira', 634.23, -446.09, 2.285], ['home', 4, 'Tandirli hovli', -2383.57, 1500.31, 1.796], ['home', 5, 'Dala hovli', 1699.28, -1308.36, -0.175],
  ['firm', 0, 'Sabr choyxonasi', 860.67, 1128.04, -0.946], ['firm', 1, 'Tandir aka', -1110.52, 1897.64, -2.568], ['firm', 2, 'Yaltir-yultur', 693.88, -1989.18, -0.15], ['firm', 3, 'Kechir, jonim', -2303.84, -335.98, 3.054], ['firm', 4, 'Qaynona maʼqulladi', -772.63, -67.68, -1.921],
].map(([kind, n, name, x, z, heading], i) => ({ i, kind, n, name, x, z, heading, key: kind + '-' + n }));

/** A point measured from the front: to the left as one steps out, and ahead */
export const point = (p, side, ahead) => { const s = Math.sin(p.heading), c = Math.cos(p.heading); return { x: p.x + side * c + ahead * s, z: p.z - side * s + ahead * c }; };
/** How far somebody is from the way between the ring and the door: right at the door counts as well */
export const reach = (p, m) => { const s = Math.sin(p.heading), c = Math.cos(p.heading), x = m.x - p.x, z = m.z - p.z, ahead = x * s + z * c; return Math.hypot(x * c - z * s, ahead - Math.min(PAD, Math.max(0, ahead))); };
export const pad = (p) => point(p, 0, PAD), seller = (p) => (p.kind === 'food' ? point(p, -0.6, -1.1) : point(p, 1.5, 0.75));
