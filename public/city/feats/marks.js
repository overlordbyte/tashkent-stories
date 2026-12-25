// Small round marks with a picture for the maps, drawn from lines. Used by feats/ and places/.
export const ICONS = {
  shop: (g) => { g.moveTo(-5.5, 3); g.lineTo(0, -1); g.lineTo(5.5, 3); g.closePath(); g.moveTo(0, -1); g.lineTo(0, -2.6); g.arc(-1.3, -3.4, 1.6, 0.4, -2.6, true); }, // a hanger
  barber: (g) => { g.moveTo(-3.5, -5); g.lineTo(2.2, 3); g.moveTo(3.5, -5); g.lineTo(-2.2, 3); g.moveTo(-1.3, 4); g.arc(-3, 4, 1.7, 0, 7); g.moveTo(4.7, 4); g.arc(3, 4, 1.7, 0, 7); },
  food: (g) => { g.moveTo(-5, 0.5); g.lineTo(5, 0.5); g.arc(0, 0.5, 5, 0, Math.PI); g.moveTo(-2, -2); g.lineTo(-2, -4.5); g.moveTo(1.5, -2); g.lineTo(1.5, -4.5); }, // a steaming bowl
  home: (g) => { g.moveTo(-5.5, 0); g.lineTo(0, -5); g.lineTo(5.5, 0); g.moveTo(-3.8, -1); g.lineTo(-3.8, 4.5); g.lineTo(3.8, 4.5); g.lineTo(3.8, -1); },
  firm: (g) => { g.rect(-5, -2, 10, 6.5); g.moveTo(-2, -2); g.lineTo(-2, -4.5); g.lineTo(2, -4.5); g.lineTo(2, -2); }, // a case
  bank: (g) => { g.moveTo(-5.5, -1.5); g.lineTo(0, -5.5); g.lineTo(5.5, -1.5); g.closePath(); for (const x of [-3.5, 0, 3.5]) { g.moveTo(x, -1); g.lineTo(x, 3.2); } g.moveTo(-5.5, 4.4); g.lineTo(5.5, 4.4); }, // columns under a gable
  ramp: (g) => { g.moveTo(-5.5, 4); g.lineTo(5, 4); g.lineTo(5, -3.5); g.closePath(); },
  goal: (g) => { g.moveTo(-5.5, 4); g.lineTo(-5.5, -3.5); g.lineTo(5.5, -3.5); g.lineTo(5.5, 4); g.moveTo(1.9, 2.4); g.arc(0, 2.4, 1.9, 0, 7); }, // balls/: a gate with a ball, a basketball
  hoop: (g) => { g.moveTo(5.3, 0); g.arc(0, 0, 5.3, 0, 7); g.moveTo(-5.3, 0); g.lineTo(5.3, 0); g.moveTo(0, -5.3); g.lineTo(0, 5.3); },
};
export function pin(g, x, y, r, colour, icon) {
  g.beginPath(); g.arc(x, y, r, 0, 7); g.fillStyle = colour; g.fill(); g.lineWidth = r * 0.18; g.strokeStyle = '#fff'; g.stroke();
  g.save(); g.translate(x, y); g.scale(r / 9, r / 9); g.beginPath(); ICONS[icon](g); g.lineWidth = 1.5; g.lineJoin = g.lineCap = 'round'; g.strokeStyle = '#fff'; g.stroke(); g.restore();
}
/** All marks of one kind of thing on the big map: { x, z, label, colour, icon }. Names only where the map is near enough and there is room. */
export function pins(g, X, Y, list) {
  const s = Math.abs(X(1000) - X(0)) / 1000, r = s < 0.03 ? 5 : s < 0.08 ? 7 : 10, put = [];
  for (const m of list) pin(g, X(m.x), Y(m.z), r, m.colour, m.icon); if (s < 0.14) return;
  g.font = '600 13px "Golos Text", sans-serif'; g.textAlign = 'center'; g.lineWidth = 4; g.lineJoin = 'round'; g.strokeStyle = 'rgba(8,11,16,.9)'; g.fillStyle = '#fff';
  for (const m of list) { const x = X(m.x), y = Y(m.z) + r + 14, w = g.measureText(m.label).width / 2 + 3, b = [x - w, y - 12, x + w, y + 4]; if (put.some((q) => q[0] < b[2] && q[2] > b[0] && q[1] < b[3] && q[3] > b[1])) continue; put.push(b); g.strokeText(m.label, x, y); g.fillText(m.label, x, y); }
}
/** On the small map only what is close enough to be on it */
export function minis(g, X, Y, k, list) { for (const m of list) { const x = X(m.x), y = Y(m.z); if (x * x + y * y < 14400 / (k * k) * 4) pin(g, x, y, 11 / k, m.colour, m.icon); } }
