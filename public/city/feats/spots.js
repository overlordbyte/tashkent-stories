// Where the golden piyolas are hidden and the ramps stand, the same places as in the Windows game (windows/crates/game/src/feats/spots.rs). No three.js, no DOM.

/** x, height, z. The last ones are on roofs. */
export const CUPS = [
  [-163, 0, 4], [-807, 0, 293], [477, 0, 1970], [-446, 0, -450], [-2623, 0, -337], [-1655, 0, -314], [-866, 0, -1875], [-669, 0, 713], [252, 0, -1891], [-570, 0, 1129],
  [-2430, 0, 626], [-2459, 0, 836], [1070, 0, 118], [1249, 0, -271], [2246, 0, 778], [-1882, 0, 2218], [718, 0, -172], [499, 0, -697], [-154, 0, 2118], [-2414, 0, -898],
  [245, 0, 357], [529, 0, -1001], [1594, 0, -1838], [2577, 0, 876], [1103, 0, 1955], [-1328, 0, 2181], [-1024, 0, -2248], [14, 0, -332], [-466, 0, 288], [896, 0, 2105],
  [-628, 0, -573], [-2595, 0, -85], [-1273, 0, -615], [-1371, 0, -1977], [-5148, 0, -6390], [5595, 0, -4318], [-4190, 0, -537], [5733, 0, 1288], [4886, 0, 330], [-5189, 0, -2534],
  [7429, 0, -1273], [3135, 0, 2248], [-2775, 150, -150], [-2225, 119, -700], [200, 88, -475], [-1925, 75, 2475], [250, 65.9, 1575], [-775, 62.8, 0], [-1450, 56.6, -1875], [-1050, 56.6, 950],
];

/** Size of a ramp in metres. It begins flat, so that no tyre is pinched where the planks begin. */
export const LONG = 10, WIDE = 4.6, HIGH = 1.9, BEND = 1.8;
/** The middle of the lower edge, the way up, and how many metres to fly for the prize. */
export const RAMPS = [
  ['Mirzo Ulugʻbek', 1845, 1597, 0.393, 18],
  ['Oqqurgʻon', 1932, -1691, 0, 24],
  ['Moviy gumbazlar', -963, 304, 0, 28],
  ['Gʻarb', -2478, -1058, 1.178, 18],
  ['Amir Temur xiyoboni', -236, -217, 0, 24],
  ['Mirobod', -71, 2546, 0.393, 28],
  ['Oloy bozori', 656, -747, 5.498, 18],
  ['Navroʻz bogʻi', -504, -1463, 2.749, 24],
  ['Paxtakor stadioni', -1220, -465, 5.891, 28],
  ['Shimol', 2296, -2384, 0, 18],
  ['Sharqiy chekka', 2755, -1785, 4.32, 24],
  ['Ashxobod bogʻi', 1894, 767, 0.785, 28],
].map(([name, x, z, heading, goal]) => ({ name, x, z, heading, goal, along: [Math.sin(heading), Math.cos(heading)] }));

/** What city.decks wants. The sides and the back keep cars out from below; they are lower than the planks, so that nobody up there feels them. */
export function deckOf(r) {
  const [s, c] = r.along, at = (far, side) => [r.x + s * far + c * side, r.z + c * far - s * side], walls = [];
  for (let k = 0; k < LONG; k++) { const h = (k / LONG) ** BEND * HIGH - 0.9; if (h > 0.35) for (const w of [WIDE / 2, -WIDE / 2]) walls.push([...at(k, w), ...at(k + 1, w), h]); }
  walls.push([...at(LONG - 0.1, WIDE / 2), ...at(LONG - 0.1, -WIDE / 2), HIGH - 0.9]);
  return { at: at(LONG / 2, 0), along: r.along, half: [LONG / 2, WIDE / 2], high: HIGH, low: 0, bend: BEND, walls };
}
/** Did a car that left the ground here come from this ramp? */
export const fromRamp = (x, z) => RAMPS.findIndex((r) => { const dx = x - r.x, dz = z - r.z, far = dx * r.along[0] + dz * r.along[1]; return far >= LONG - 3.5 && far < LONG + 5 && Math.abs(dx * r.along[1] - dz * r.along[0]) < WIDE / 2 + 0.5; });
