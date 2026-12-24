// The trains of Tashkent: 0 - the white and blue 81-765 "Toshkent", 1 - the older 81-717 in green and blue.
// Shapes are made once for each kind and shared by all trains; what is painted on them (stripes, door seams, posters, floor) comes from one drawn picture per kind.
import { CAR, DOORS, DOOR, RAIL } from './track.js';
const BODY = CAR - 0.5, L = BODY / 2, CAB = 8.0, TAU = Math.PI * 2, FLOOR = 1.1, WALL = 0.085;
const wx = (y) => (y < 1.1 ? 1.3 + (y - 0.72) * 0.13 : y < 2 ? 1.35 : 1.35 - (y - 2) ** 2 * 0.055); // half width of the body at a height
const ROOF = [[1.283, 3.1], [1.235, 3.24], [1.13, 3.37], [0.96, 3.48], [0.7, 3.57], [0.36, 3.635], [0, 3.66]];
const ORANGE = '#ee5414';

const KINDS = [
  { y0: 1.84, y1: 2.8, win: [[-4.6, 0.99], [0, 0.99], [4.6, 0.99], [-8.72, 0.4], [8.72, 0.4]], leaf: [1.62, 2.74], roofEdge: '#1785cf', roof: '#c9ced0', frame: '#15181b', wall: '#eef0f0', ceil: '#f4f4f1', seat: '#1f4684', seatBase: '#aab0b4', rail: ORANGE, under: '#23272c', door: ORANGE, bulge: 0.42 },
  { y0: 1.92, y1: 2.74, win: [[-4.6, 0.98], [0, 0.98], [4.6, 0.98], [-8.72, 0.38], [8.72, 0.38]], leaf: [1.9, 2.72], roofEdge: '#3c8f3a', roof: '#7f8784', frame: '#1c1f1f', wall: '#a8d2c9', ceil: '#dcdcd2', seat: '#3a2620', seatBase: '#93bfb6', rail: '#c9cdd0', under: '#23272c', door: '#8f9694', bulge: 0.14 },
];

/** where people can sit, in the frame of a car: side, from, to (along) */
export const SEATS = [[DOORS[0] + 0.95, DOORS[1] - 0.95], [DOORS[1] + 0.95, DOORS[2] - 0.95], [DOORS[2] + 0.95, DOORS[3] - 0.95]];

export function createTrains({ THREE: T, B, scene, low }) {
  const { Buf, rgb, mul, M } = B, DARK = rgb('#23272c'), steel = [0.72, 0.74, 0.76], ONE = [1, 1, 1];

  // ---------- the drawn picture: outside strip (0.6 to 3.2 m), inside strip (1.1 to 3.3 m), floor (2.6 m wide); all as long as the car
  const PPM = low ? 60 : 110, AW = Math.round(BODY * PPM), OUT = [0.6, 3.2], INS = [1.1, 3.3], FLW = 2.6, AH = Math.round((2.6 + 2.2 + FLW) * PPM), SPOT = [3 / AW, 1 - 3 / AH];
  const uvOut = (u, y) => [(u + L) / BODY, 1 - (OUT[1] - y) * PPM / AH], uvIns = (u, y) => [(u + L) / BODY, 1 - (2.6 + INS[1] - y) * PPM / AH], uvFl = (z, x) => [(z + L) / BODY, 1 - (4.8 + x + FLW / 2) * PPM / AH];
  const canvas = (w, h) => { const c = document.createElement('canvas'); c.width = w; c.height = h; return [c, c.getContext('2d')]; };
  const tex = (c) => { const t = new T.CanvasTexture(c); t.colorSpace = T.SRGBColorSpace; t.anisotropy = low ? 2 : 8; t.wrapS = T.RepeatWrapping; return t; };
  let seed = 5; const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;

  function atlas(kind) {
    const K = KINDS[kind], [c, g] = canvas(AW, AH), P = PPM;
    const band = (top, X = (u) => (u + L) * P, Y0 = 0) => { const Y = (y) => (Y0 + top - y) * P; return {
      rect: (u0, u1, y0, y1, col) => { g.fillStyle = col; g.fillRect(X(u0), Y(y1), (u1 - u0) * P, (y1 - y0) * P); },
      round: (u0, u1, y0, y1, r, col, line) => { g.beginPath(); g.roundRect(X(u0), Y(y1), (u1 - u0) * P, (y1 - y0) * P, r * P); if (col) { g.fillStyle = col; g.fill(); } if (line) { g.strokeStyle = line[0]; g.lineWidth = line[1] * P; g.stroke(); } },
      line: (pts, w, col) => { g.beginPath(); pts.forEach(([u, y], i) => g[i ? 'lineTo' : 'moveTo'](X(u), Y(y))); g.strokeStyle = col; g.lineWidth = w * P; g.stroke(); },
      text: (s, u, y, h, col, font = '600') => { g.font = `${font} ${h * P}px "Oswald","Golos Text",sans-serif`; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillStyle = col; g.fillText(s, X(u), Y(y)); } }; };
    const o = band(OUT[1]), n = band(INS[1], undefined, 2.6), doors = [], wins = K.win; for (const d of DOORS) doors.push([d - DOOR, d], [d, d + DOOR]);
    // outside
    if (kind === 0) {
      o.rect(-L, L, 0.6, 3.2, '#e9edef'); o.rect(-L, L, 0.6, 0.88, '#5f6d88'); o.rect(-L, L, 2.98, 3.2, K.roofEdge); o.rect(-L, L, 0.88, 0.9, '#c3cad0');
      for (const [a, b, col] of [[1.2, 1.275, '#1f9b48'], [1.275, 1.29, '#cf3034'], [1.29, 1.36, '#f7f8f8'], [1.36, 1.375, '#cf3034'], [1.375, 1.45, '#1c86cf']]) o.rect(-L, L, a, b, col);
      for (const [w, h] of wins) { o.round(w - h - 0.07, w + h + 0.07, K.y0 - 0.07, K.y1 + 0.07, 0.13, '#0f1214'); }
      for (const u of [-9.05, -7.75, -3.35, -1.25, 1.25, 3.35, 7.75, 9.05]) o.line([[u, 0.9], [u, 2.97]], 0.012, 'rgba(70,80,92,.45)');
      for (const u of [-4.6, 4.6]) o.text('7650' + (u < 0 ? '14' : '35'), u, 1.63, 0.11, '#33465e');
    } else {
      o.rect(-L, L, 0.6, 1.8, '#2b84b2'); o.rect(-L, L, 1.8, 3.2, '#3f9b3b'); // two colours, ribs pressed into the sheet below the windows
      for (let y = 0.8; y < 1.76; y += 0.115) { o.rect(-L, L, y, y + 0.02, 'rgba(255,255,255,.3)'); o.rect(-L, L, y - 0.03, y, 'rgba(0,20,40,.35)'); } o.rect(-L, L, 1.76, 1.92, '#c9b98f'); o.rect(-L, L, 1.8, 1.82, '#5b4a35'); o.rect(-L, L, 1.87, 1.885, '#5b4a35');
      for (const [w, h] of wins) { o.round(w - h - 0.08, w + h + 0.08, K.y0 - 0.06, K.y1 + 0.08, 0.17, '#0e1010', ['#7d8a85', 0.02]); }
      for (const u of [-3.3, 3.3, -1.32, 1.32]) o.line([[u, 1.92], [u, 3.1]], 0.01, 'rgba(0,30,10,.4)'); o.text('0' + 387, 2.3 + 0.95, 1.5, 0.14, '#e8eef0'); 
    }
    for (const [a, b] of doors) { const m = (a + b) / 2, h = (b - a) / 2; if (kind === 0) { o.rect(a, b, 1.1, 2.97, '#dfe4e7'); for (const [p, q, col] of [[1.2, 1.275, '#1f9b48'], [1.275, 1.29, '#cf3034'], [1.36, 1.375, '#cf3034'], [1.375, 1.45, '#1c86cf']]) o.rect(a, b, p, q, col); } else { o.rect(a, b, 1.1, 2.97, '#4aa745'); o.rect(a, b, 1.1, 1.3, '#2b84b2'); const c0 = DOORS.reduce((x, d) => (Math.abs(d - m) < Math.abs(x - m) ? d : x)); o.line([[m + (m > c0 ? 1 : -1) * h, 1.8], [c0, 1.32]], 0.07, '#c9d8b8'); }
      o.round(a + 0.12, b - 0.12, K.leaf[0] - 0.05, K.leaf[1] + 0.05, 0.12, '#0f1214'); o.line([[a, 1.1], [a, 2.97], [b, 2.97], [b, 1.1]], 0.025, '#1b1f22'); }
    // inside
    const gr = g.createLinearGradient(0, 2.6 * P, 0, 4.8 * P); gr.addColorStop(0, '#ffffff'); gr.addColorStop(0.55, '#f3f3f1'); gr.addColorStop(1, '#b9bbbb'); n.rect(-L, L, 1.1, 3.3, K.wall); g.globalCompositeOperation = 'multiply'; g.fillStyle = gr; g.fillRect(0, 2.6 * P, AW, 2.2 * P); g.globalCompositeOperation = 'source-over';
    for (const [w, h] of wins) { n.round(w - h - 0.1, w + h + 0.1, K.y0 - 0.1, K.y1 + 0.1, 0.17, kind ? '#8fb8b0' : '#cfd4d6'); n.round(w - h - 0.05, w + h + 0.05, K.y0 - 0.05, K.y1 + 0.05, 0.13, '#181b1d'); }
    for (const d of DOORS) { n.round(d - DOOR - 0.09, d + DOOR + 0.09, 1.0, 3.05, 0.1, kind ? '#7f8a88' : '#c3c9cc'); }
    for (const [a, b] of doors) { const m = (a + b) / 2; n.rect(a, b, 1.1, 2.97, K.door); n.rect(a, b, 1.1, 1.3, kind ? '#6d7472' : '#c9430c'); n.round(a + 0.1, b - 0.1, K.leaf[0] - 0.06, K.leaf[1] + 0.06, 0.13, '#15181a'); n.line([[a, 1.1], [a, 2.97], [b, 2.97], [b, 1.1]], 0.022, '#33261f'); if (kind) { n.text('SUYANMANG', m, 1.76, 0.07, '#f2f2ec'); } else n.round(m - 0.1, m + 0.1, 1.42, 1.5, 0.02, '#f4f4f0'); }
    // posters and small things between a window and a door; drawn here, no real brands
    const ad = [['#1d6fb8', '#fff', 'METRO', 'Toza va xavfsiz'], ['#c83a2c', '#fff', 'PLOV', 'Har kuni issiq'], ['#1f8a5a', '#fff', 'CHOY', 'Bir piyola suhbat'], ['#e0a521', '#2a1c08', 'BOZOR', 'Chorsu, 1-qator'], ['#5a3a86', '#fff', 'KITOB', 'Yoʻlda oʻqing'], ['#0f7f8c', '#fff', 'OGOHLIK', 'Davr talabi']]; let q = 0;
    for (const u of [-3.44, -1.3 + 0.02, 1.28, 3.44, -5.88, 5.88]) if (kind) { const a = ad[q++ % ad.length], w = 0.12; n.rect(u - w, u + w, 2.05, 2.62, '#51564f'); n.rect(u - w + 0.015, u + w - 0.015, 2.065, 2.605, a[0]); n.text(a[2], u, 2.4, 0.07, a[1]); n.rect(u - 0.07, u + 0.07, 2.12, 2.28, 'rgba(255,255,255,.75)'); } else { n.round(u - 0.07, u + 0.07, 2.3, 2.46, 0.02, '#dcdcd4', ['#9b9d9a', 0.008]); for (let i = 0; i < 4; i++) n.line([[u - 0.045, 2.34 + i * 0.026], [u + 0.045, 2.34 + i * 0.026]], 0.008, '#77797a'); }
    for (const w of [-4.6, 0, 4.6]) for (const d of [-0.62, 0.62]) { const a = ad[q++ % ad.length]; n.rect(w + d - 0.5, w + d + 0.5, 2.92, 3.08, a[0]); n.text(a[2] + '  ·  ' + a[3], w + d, 2.995, 0.085, a[1]); }
    for (const s of [-1, 1]) n.round(s * 7.95 - 0.09, s * 7.95 + 0.09, 1.62, 2.2, 0.05, '#c8231c'); // fire extinguisher
    // floor: linoleum with grains, joints, studs
    const F0 = 4.8 * P; g.fillStyle = kind ? '#6a5f55' : '#8a9291'; g.fillRect(0, F0, AW, AH - F0); for (let i = 0; i < (low ? 5000 : 26000); i++) { const v = rnd(); g.fillStyle = kind ? (v < 0.5 ? 'rgba(30,22,16,.35)' : 'rgba(190,170,150,.2)') : v < 0.4 ? 'rgba(40,46,48,.5)' : v < 0.8 ? 'rgba(225,232,232,.45)' : 'rgba(60,110,150,.4)'; const s = 1 + rnd() * (low ? 1 : 1.6); g.fillRect(rnd() * AW, F0 + rnd() * (AH - F0), s, s); }
    g.strokeStyle = 'rgba(20,20,20,.45)'; g.lineWidth = 0.012 * P; for (const x of [-0.78, 0.78]) { g.beginPath(); g.moveTo(0, F0 + (x + 1.3) * P); g.lineTo(AW, F0 + (x + 1.3) * P); g.stroke(); } for (const d of [-4.6, 0, 4.6]) { g.beginPath(); g.moveTo((d + L) * P, F0); g.lineTo((d + L) * P, AH); g.stroke(); }
    for (const d of DOORS) for (const x of [-1.27, 1.01]) { g.fillStyle = kind ? '#4d4a46' : '#d3a727'; g.fillRect((d - DOOR + L) * P, F0 + (x + 1.3) * P, 2 * DOOR * P, 0.26 * P); g.fillStyle = 'rgba(0,0,0,.3)'; for (let i = 0; i < 8; i++) g.fillRect((d - DOOR + L) * P, F0 + (x + 1.3 + i * 0.033) * P, 2 * DOOR * P, 0.008 * P); }
    g.fillStyle = '#fff'; g.fillRect(0, 0, 7, 7); return tex(c);
  }

  // ---------- the picture of the front, 2.8 m wide, from 0.5 to 3.7 m
  const FP = low ? 90 : 200;
  function front(kind) {
    const [c, g] = canvas(2.8 * FP, 3.2 * FP), X = (x) => (x + 1.4) * FP, Y = (y) => (3.7 - y) * FP, poly = (pts, col) => { g.beginPath(); pts.forEach(([x, y], i) => g[i ? 'lineTo' : 'moveTo'](X(x), Y(y))); g.closePath(); g.fillStyle = col; g.fill(); }, box = (x0, x1, y0, y1, r, col, line) => { g.beginPath(); g.roundRect(X(x0), Y(y1), (x1 - x0) * FP, (y1 - y0) * FP, r * FP); if (col) { g.fillStyle = col; g.fill(); } if (line) { g.strokeStyle = line; g.lineWidth = 0.014 * FP; g.stroke(); } }, disc = (x, y, r, col) => { g.beginPath(); g.arc(X(x), Y(y), r * FP, 0, 7); g.fillStyle = col; g.fill(); };
    const pane = (x0, x1, y0, y1, r) => { const q = g.createLinearGradient(X(x0), Y(y1), X(x1), Y(y0)); q.addColorStop(0, '#5d6c75'); q.addColorStop(0.42, '#2b363d'); q.addColorStop(0.46, '#46545c'); q.addColorStop(1, '#1a2125'); box(x0, x1, y0, y1, r, q, '#050607'); };
    if (kind === 0) {
      g.fillStyle = '#1785cf'; g.fillRect(0, 0, c.width, c.height); poly([[-1.4, 0.5], [1.4, 0.5], [1.4, 0.98], [1.15, 0.86], [-1.15, 0.86], [-1.4, 0.98]], '#e6eaec'); g.fillStyle = '#5f6d88'; g.fillRect(0, Y(0.62), c.width, FP);
      poly([[-0.98, 1.0], [0.98, 1.0], [1.12, 1.2], [1.2, 1.9], [1.17, 2.6], [1.08, 3.16], [0.92, 3.42], [0.5, 3.7], [-0.5, 3.7], [-0.92, 3.42], [-1.08, 3.16], [-1.17, 2.6], [-1.2, 1.9], [-1.12, 1.2]], '#191e21');
      pane(-0.86, -0.18, 1.84, 3.2, 0.03); pane(-0.14, 0.88, 1.84, 3.2, 0.03); box(-0.86, -0.18, 1.04, 1.8, 0.02, '#20272b', '#050607'); box(-0.14, 0.88, 1.04, 1.8, 0.02, '#20272b', '#050607'); box(-0.02, 0.78, 2.9, 3.14, 0.02, '#07090a');
      for (const s of [-1, 1]) { for (const [y, w] of [[1.86, 0.062], [1.66, 0.062]]) { disc(s * 1.03, y, w + 0.02, '#4d565b'); disc(s * 1.03, y, w, '#e9f0f2'); disc(s * 1.03, y, w * 0.6, '#aab6bb'); } const l = (y0, y1, col, w = 0.03) => poly([[s * 0.99, y0], [s * (0.99 + w), y0 - 0.02], [s * (1.03 + w), y1], [s * 1.03, y1 + 0.02]], col); l(2.05, 2.28, '#e4eaec'); l(2.3, 2.48, '#ff2a1c', 0.05); l(2.54, 2.7, '#dfe6e8'); l(2.76, 2.9, '#dfe6e8'); l(2.96, 3.06, '#dfe6e8'); l(1.12, 1.24, '#dfe6e8'); l(1.26, 1.44, '#ff2a1c', 0.05); l(1.46, 1.54, '#dfe6e8'); }
      g.strokeStyle = '#0a0c0d'; g.lineWidth = 0.02 * FP; g.beginPath(); g.moveTo(X(0.36), Y(1.86)); g.lineTo(X(0.72), Y(2.5)); g.stroke(); // wiper
      disc(0.12, 1.42, 0.115, '#1c2328'); g.strokeStyle = '#e9f3ff'; g.lineWidth = 0.014 * FP; g.beginPath(); g.arc(X(0.12), Y(1.42), 0.1 * FP, 0, 7); g.stroke(); g.fillStyle = '#e9f3ff'; g.font = `800 ${0.12 * FP}px "Unbounded",sans-serif`; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillText('M', X(0.12), Y(1.415)); g.fillStyle = '#ff9a1c'; g.font = `600 ${0.17 * FP}px "Oswald",sans-serif`; g.fillText('035', X(0.58), Y(1.4));
    } else {
      g.fillStyle = '#3f9b3b'; g.fillRect(0, 0, c.width, c.height); g.fillStyle = '#2b84b2'; g.fillRect(0, Y(1.78), c.width, 2 * FP); g.fillStyle = '#c9b98f'; g.fillRect(0, Y(1.86), c.width, 0.1 * FP); box(-1.2, 1.2, 1.94, 3.34, 0.14, '#15191a');
      pane(-1.1, -0.4, 2.02, 2.9, 0.08); pane(0.4, 1.1, 2.02, 2.9, 0.08); box(-0.33, 0.33, 0.8, 3.0, 0.06, '#1d2523', '#0a0c0c'); pane(-0.25, 0.25, 2.05, 2.88, 0.07); box(-0.6, 0.6, 3.05, 3.27, 0.03, '#07090a'); box(-0.31, 0.31, 0.84, 1.78, 0.04, '#2b84b2'); box(-0.31, 0.31, 1.86, 2.0, 0.02, '#3f9b3b'); poly([[-0.3, 1.78], [0, 1.4], [0.3, 1.78], [0.18, 1.78], [0, 1.55], [-0.18, 1.78]], '#d6e0c4');
      for (const s of [-1, 1]) for (const x of [0.66, 0.94]) { disc(s * x, 1.32, 0.125, '#39444a'); disc(s * x, 1.32, 0.1, '#e8eef0'); disc(s * x, 1.32, 0.06, '#b4c0c4'); } g.fillStyle = '#e8eef0'; g.font = `700 ${0.13 * FP}px "Oswald",sans-serif`; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillText('0387', X(0.8), Y(1.62)); disc(0, 1.16, 0.1, '#d8262f'); g.fillStyle = '#fff'; g.font = `800 ${0.11 * FP}px "Unbounded",sans-serif`; g.fillText('M', 0 + X(0), Y(1.155)); g.fillStyle = '#23272c'; g.fillRect(0, Y(0.74), c.width, FP);
    }
    return tex(c);
  }

  // ---------- materials. Texture coordinates moved by +2 mark parts with a treatment of their own: door leaves seen from inside are lit, rails vanish right in front of the camera
  const fix = (m, f) => { m.onBeforeCompile = f; return m; }, LIT = 'totalEmissiveRadiance += diffuseColor.rgb * ';
  const looks = KINDS.map((K, kind) => { const map = atlas(kind), nose = front(kind); return { map, nose,
    paint: fix(new T.MeshStandardMaterial({ map, vertexColors: true, roughness: kind ? 0.42 : 0.24, metalness: 0.05, side: T.DoubleSide }), (s) => { s.fragmentShader = s.fragmentShader.replace('#include <emissivemap_fragment>', `#include <emissivemap_fragment>\nif (vMapUv.x > 1.5) ${LIT}.44;`); }),
    inner: fix(new T.MeshStandardMaterial({ map, vertexColors: true, roughness: 0.5, side: T.DoubleSide }), (s) => { s.fragmentShader = s.fragmentShader.replace('#include <clipping_planes_fragment>', '#include <clipping_planes_fragment>\nif (vMapUv.x > 1.5 && dot(vViewPosition, vViewPosition) < .72) discard;').replace('#include <emissivemap_fragment>', `#include <emissivemap_fragment>\n${LIT}.42;`); }),
    face: new T.MeshStandardMaterial({ map: nose, roughness: 0.14, metalness: 0.1 }) }; });
  const glass = new T.MeshStandardMaterial({ color: '#8fa3ab', transparent: true, opacity: 0.24, roughness: 0.04, metalness: 0.3, depthWrite: false, side: T.DoubleSide });
  const lampW = new T.MeshBasicMaterial({ color: new T.Color(5, 4.8, 4.2) }), lampR = new T.MeshBasicMaterial({ color: new T.Color(4, 0.15, 0.08) });

  // ---------- shapes
  class Skin extends Buf { // remembers which corners carry the picture; everything else gets the white spot and keeps its plain colour
    constructor() { super(); this.pic = new Map(); this.mark = false; }
    pt(...a) { const i = super.pt(...a); if (this.mark) this.pic.set(i, null); return i; }
    tq(a, b, c, d, col, uv, k = null, add = 0) { const o = this.v; this.quad(a, b, c, d, col, k); uv.forEach((w, i) => this.pic.set(o + i, [w[0] + add, w[1]])); }
    rails(f) { this.mark = true; f(); this.mark = false; }
    geometry(mat) { for (let i = 0; i < this.v; i++) { const w = this.pic.get(i); this.u[i * 2] = w ? w[0] : SPOT[0] + (this.pic.has(i) ? 2 : 0); this.u[i * 2 + 1] = w ? w[1] : SPOT[1]; } const m = this.mesh(mat); return m ? m.geometry : null; }
    /** a strip along the car with a round section: pairs of x and y, smooth normals */
    along(prof, z0, z1, cols, k) { const n = prof.length, N = prof.map((_, i) => { const a = prof[Math.max(0, i - 1)], b = prof[Math.min(n - 1, i + 1)], dx = b[0] - a[0], dy = b[1] - a[1], l = Math.hypot(dx, dy) || 1; return [dy / l * k, -dx / l * k]; }), o = this.v; prof.forEach(([x, y], i) => { for (const z of [z0, z1]) this.pt(x, y, z, N[i][0], N[i][1], 0, Array.isArray(cols[0]) ? cols[i] : cols); }); for (let i = 0; i < n - 1; i++) { const q = o + i * 2; if (k > 0) this.i.push(q, q + 2, q + 3, q, q + 3, q + 1); else this.i.push(q, q + 3, q + 2, q, q + 1, q + 3); } }
  }

  function wheels(out) {
    const dark = mul(DARK, 0.8), tone = [0.25, 0.24, 0.23];
    for (const z of [-6.3, 6.3]) { out.box(-1.0, 1.0, 0.42, 0.62, z - 0.35, z + 0.35, dark); for (const k of [-1, 1]) { out.box(k * 0.98, k * 1.12, 0.36, 0.56, z - 1.5, z + 1.5, dark); for (const o of [-0.5, 0.5]) out.box(k * 0.9, k * 1.2, 0.5, 0.74, z + o - 0.16, z + o + 0.16, mul(DARK, 1.3)); for (const o of [-1.05, 1.05]) { out.box(k * 0.96, k * 1.18, 0.32, 0.54, z + o - 0.17, z + o + 0.17, mul(DARK, 1.5)); const c = [k * 0.76, 0.42, z + o], n = 16, i0 = out.v; for (let i = 0; i <= n; i++) { const a = (i / n) * TAU, y = Math.cos(a) * 0.42, w = Math.sin(a) * 0.42; for (const s of [-0.065, 0.065]) out.pt(c[0] + s, c[1] + y, c[2] + w, 0, Math.cos(a), Math.sin(a), tone); } for (let i = 0; i < n; i++) { const q = i0 + i * 2; out.i.push(q, q + 1, q + 3, q, q + 3, q + 2); } for (const s of [0, 1]) { const m = out.pt(c[0] + (s ? 0.065 : -0.065), c[1], c[2], s ? 1 : -1, 0, 0, mul(tone, 0.8)); for (let i = 0; i < n; i++) out.i.push(m, i0 + i * 2 + s, i0 + (i + 1) * 2 + s); } } } }
    for (const [a, b, w] of [[-4.3, -3.0, 1.12], [-2.8, -1.2, 1.05], [-0.8, 0.5, 1.15], [0.8, 2.0, 1.0], [2.3, 4.3, 1.12]]) out.box(-w, w, 0.34, 0.72, a, b, mul(DARK, 0.7), 't'); out.quad([-1.3, 0.72, L], [1.3, 0.72, L], [1.3, 0.72, -L], [-1.3, 0.72, -L], mul(DARK, 0.6));
  }

  function shapes(kind, cab) { // cab: driver's cabin at +z
    const K = KINDS[kind], out = new Skin(), ins = new Skin(), gl = new Buf(), glow = new Buf(), face = new Skin(), frame = rgb(K.frame), white = rgb(K.wall), ceil = rgb(K.ceil), rail = rgb(K.rail), rows = [0.72, 1.1, K.y0, K.y1, 2.95, 3.1], cuts = [-L, L];
    for (const d of DOORS) cuts.push(d - DOOR, d + DOOR); for (const [c, h] of K.win) cuts.push(c - h, c + h); cuts.sort((a, b) => a - b); const of = (z) => (DOORS.some((d) => Math.abs(z - d) < DOOR) ? 'door' : K.win.some(([c, h]) => Math.abs(z - c) < h) ? 'win' : '');
    for (const k of [-1, 1]) {
      const uo = (z, y) => uvOut(-z * k, y), ui = (z, y) => uvIns(z * k, y);
      for (let i = 1; i < cuts.length; i++) { const a = cuts[i - 1], b = cuts[i], kd = of((a + b) / 2); if (b - a < 1e-6) continue;
        for (let r = 1; r < rows.length; r++) { const y0 = rows[r - 1], y1 = rows[r], x0 = wx(y0) * k, x1 = wx(y1) * k, i0 = x0 - k * WALL, i1 = x1 - k * WALL; if (kd === 'door' && r > 1 && r < 5) continue;
          if (kd === 'win' && r === 3) { gl.quad([x0 * 0.985, y0, a], [x0 * 0.985, y0, b], [x1 * 0.985, y1, b], [x1 * 0.985, y1, a], ONE); for (const z of [a, b]) out.quad([x0, y0, z], [x1, y1, z], [i1, y1, z], [i0, y0, z], frame); out.quad([x0, y0, a], [x0, y0, b], [i0, y0, b], [i0, y0, a], frame); out.quad([x1, y1, a], [x1, y1, b], [i1, y1, b], [i1, y1, a], frame);
            const yt = y1 - (y1 - y0) * 0.3, X = wx(yt) * k; out.box(X - k * 0.07, X - k * 0.012, yt - 0.02, yt + 0.02, a, b, frame); // the pane that tips open
            for (const [z, s] of [[a, 1], [b, -1]]) for (const [y, t] of [[y0, 1], [y1, -1]]) { const x = wx(y) * k; for (const o of [0.004, WALL - 0.004]) out.quad([x - k * o, y, z], [x - k * o, y, z + s * 0.13], [x - k * o, y + t * 0.04, z + s * 0.04], [x - k * o, y + t * 0.13, z], frame); } continue; }
          out.tq([x0, y0, a], [x0, y0, b], [x1, y1, b], [x1, y1, a], ONE, [uo(a, y0), uo(b, y0), uo(b, y1), uo(a, y1)]); if (r > 1) ins.tq([i0, y0, a], [i0, y0, b], [i1, y1, b], [i1, y1, a], ONE, [ui(a, y0), ui(b, y0), ui(b, y1), ui(a, y1)]); }
        if (kd === 'door') { for (const z of [a, b]) out.quad([wx(1.1) * k, 1.1, z], [wx(2.95) * k, 2.95, z], [(wx(2.95) - WALL) * k, 2.95, z], [(wx(1.1) - WALL) * k, 1.1, z], frame); out.quad([wx(2.95) * k, 2.95, a], [wx(2.95) * k, 2.95, b], [(wx(2.95) - WALL) * k, 2.95, b], [(wx(2.95) - WALL) * k, 2.95, a], frame); out.box(k * 1.34, k * 1.42, 1.0, 1.06, a, b, mul(steel, 0.45)); } }
      // roof: coloured edge, then grey sheet with ribs
      const edge = rgb(K.roofEdge), rc = rgb(K.roof); out.along(ROOF.slice(0, 3).map(([x, y]) => [x * k, y]), -L, L, edge, k); out.along(ROOF.slice(2).map(([x, y]) => [x * k, y]), -L, L, rc, k); for (const x of [0.12, 0.34, 0.56, 0.78, 0.98]) { const i = ROOF.findIndex((p) => p[0] < x), p = ROOF[i - 1], q = ROOF[i], y = p[1] + ((q[1] - p[1]) * (x - p[0])) / (q[0] - p[0]); out.box(k * x - 0.03, k * x + 0.03, y - 0.02, y + 0.035, -L + 0.1, L - 0.1, mul(rc, 1.08), 'ufb'); }
      // ceiling: curved at the edge, air slots, lamps
      ins.along([[(1.283 - WALL) * k, 3.1], [1.08 * k, 3.19], [0.9 * k, 3.245], [0.6 * k, 3.265], [0, 3.28]], -L, L, [0.86, 0.93, 1, 1, 0.97].map((v) => mul(ceil, v)), -k); for (const o of kind ? [0.62] : [0.4, 0.46]) ins.box(k * o - 0.012, k * o + 0.012, 3.255, 3.275, -L + 0.6, L - (cab ? 2 : 0.6), rgb('#4a4e50'), 't');
      // seats: a moulded section carried along the wall, cut into places
      const seats = [[DOORS[0] + 0.86, DOORS[1] - 0.86], [DOORS[1] + 0.86, DOORS[2] - 0.86], [DOORS[2] + 0.86, DOORS[3] - 0.86], [-L + 0.15, DOORS[0] - 0.86]]; if (!cab) seats.push([DOORS[3] + 0.86, L - 0.15]);
      const sc = rgb(K.seat), X = (o) => (1.262 - o) * k, sec = kind ? [[0.02, 2.06], [0.09, 2.05], [0.13, 1.98], [0.15, 1.66], [0.2, 1.585], [0.4, 1.58], [0.47, 1.55], [0.48, 1.47], [0.4, 1.42]] : [[0.02, 2.0], [0.06, 1.99], [0.085, 1.92], [0.11, 1.68], [0.17, 1.57], [0.28, 1.555], [0.41, 1.575], [0.47, 1.55], [0.475, 1.51], [0.42, 1.48]];
      for (const [a, b] of seats) { const n = Math.max(1, Math.round((b - a) / 0.52)), w = (b - a) / n;
        for (let i = 0; i < n; i++) { const z0 = a + w * i + 0.008, z1 = a + w * (i + 1) - 0.008, shade = sec.map((_, j) => mul(sc, [0.9, 1, 1.05, 0.95, 0.8, 0.95, 1.1, 1, 0.7, 0.5][j] * (kind ? 1.25 : 1.15))); ins.along(sec.map(([o, y]) => [X(o), y]), z0, z1, shade, -k); }
        ins.box(X(0), X(0.1), 1.45, 2.0, a, b, mul(sc, 0.5), k > 0 ? 'r' : 'l'); // dark joints between the places
        if (kind) ins.quad(...(k > 0 ? [[X(0.42), 1.44, b], [X(0.42), 1.44, a], [X(0.3), 1.1, a], [X(0.3), 1.1, b]] : [[X(0.42), 1.44, a], [X(0.42), 1.44, b], [X(0.3), 1.1, b], [X(0.3), 1.1, a]]), rgb(K.seatBase), [0.75, 0.75, 0.45, 0.45]); else { ins.box(X(0), X(0.44), 1.43, 1.49, a, b, rgb(K.seatBase)); ins.box(X(0), X(0.12), 1.1, 1.43, a, b, mul(white, 0.55)); for (let z = a + 0.25; z < b; z += 0.95) ins.box(X(0.1), X(0.36), 1.3, 1.43, z - 0.025, z + 0.025, mul(steel, 0.5)); }
        for (const [z, s] of [[a, 1], [b, -1]]) { if (Math.abs(z) > L - 0.3) continue;
          if (kind) { ins.box(X(0), X(0.46), 1.12, 1.95, z - 0.02, z + 0.02, mul(white, 0.85)); ins.rails(() => B.rail(ins, [[X(0.02), 2.3, z], [X(0.3), 2.3, z], [X(0.44), 2.2, z], [X(0.5), 1.95, z], [X(0.5), 1.12, z]], 0.018, rail)); }
          else { ins.box(X(0), X(0.4), 1.5, 1.98, z - 0.012, z + 0.012, mul(sc, 0.9)); ins.rails(() => B.rail(ins, [[k * 0.72, 3.02, z], [k * 0.64, 2.86, z], [k * 0.595, 2.6, z], [k * 0.585, 2.3, z], [k * 0.62, 2.0, z], [k * 0.7, 1.74, z], [k * 0.79, 1.56, z], [k * 0.9, 1.5, z]], 0.018, rail)); } } }
      // rails under the ceiling with their brackets
      const z0 = -L + 0.35, z1 = cab ? CAB - 0.25 : L - 0.35, rx = kind ? 0.7 : 0.72, ry = kind ? 2.98 : 3.02; ins.rails(() => { B.rail(ins, [[k * rx, ry, z0], [k * rx, ry, z1]], kind ? 0.016 : 0.02, rail); for (let z = z0 + 0.3; z < z1; z += 1.15) { if (kind) B.rail(ins, [[k * rx, ry, z], [k * (rx - 0.08), 3.1, z], [k * (rx - 0.2), 3.26, z]], 0.012, rail); else { B.rail(ins, [[k * rx, ry, z], [k * (rx - 0.07), 3.12, z + 0.05], [k * (rx - 0.12), 3.255, z + 0.05]], 0.014, rail); if (!low) B.rail(ins, [[k * rx, ry, z + 0.3], [k * (rx - 0.16), 2.99, z + 0.36], [k * (rx - 0.17), 2.99, z + 0.22], [k * (rx - 0.17), 2.99, z + 0.5]], 0.014, rail); } } });
      if (!kind) for (const d of DOORS) if (!cab || d < 7) out.box(k * 1.352, k * 1.362, 2.99, 3.05, d - 0.3, d + 0.3, [0.2, 0.9, 0.35], k > 0 ? 'l' : 'r'); // lamp over a door
    }
    if (kind) for (let z = -L + 1.2; z < (cab ? CAB - 0.8 : L - 1); z += 2.3) glow.box(-0.16, 0.16, 3.2, 3.262, z - 0.5, z + 0.5, [3.7, 3.7, 3.3], 't'); else glow.box(-0.055, 0.055, 3.245, 3.27, -L + 0.4, cab ? CAB - 0.4 : L - 0.4, [4.6, 4.7, 4.8], 't');
    // air conditioning on the roof
    if (!kind) for (const z of [-5.4, 4.2]) { out.box(-0.72, 0.72, 3.54, 3.8, z - 1.5, z + 1.5, mul(rgb(K.roof), 0.95), 'u'); for (const o of [-0.7, 0.7]) out.box(-0.45, 0.45, 3.8, 3.81, z + o - 0.45, z + o + 0.45, rgb('#3a4044'), 'u'); }
    for (const [a, b, ka, kb] of [[-1.262, -0.75, 0.42, 0.88], [-0.75, 0.75, 0.88, 0.88], [0.75, 1.262, 0.88, 0.42]]) ins.tq([a, FLOOR, L], [b, FLOOR, L], [b, FLOOR, -L], [a, FLOOR, -L], ONE, [uvFl(L, a), uvFl(L, b), uvFl(-L, b), uvFl(-L, a)], [ka, kb, kb, ka]); // darker under the seats
    // ends
    const endFace = (z, c, buf, x = 1) => { const pts = [...[0.72, 1.1, 1.95, 2.72, 3.1].map((y) => [wx(y) * x, y]), ...ROOF.slice(1)]; for (let i = 1; i < pts.length; i++) buf.quad([-pts[i - 1][0], pts[i - 1][1], z], [pts[i - 1][0], pts[i - 1][1], z], [pts[i][0], pts[i][1], z], [-pts[i][0], pts[i][1], z], c); };
    const endDoor = (z, s) => { const c = kind ? mul(rgb('#8f9694'), 1.1) : rgb('#d9dddf'); ins.box(-0.4, 0.4, 1.1, 2.95, z, z - s * 0.02, mul(c, 0.7)); ins.box(-0.36, 0.36, 1.12, 2.91, z - s * 0.02, z - s * 0.03, c); ins.box(-0.26, 0.26, 1.95, 2.75, z - s * 0.03, z - s * 0.036, rgb('#0e1113')); ins.box(0.22, 0.3, 1.78, 1.82, z - s * 0.03, z - s * 0.07, steel); for (const x of [-0.86, 0.86]) ins.box(x - 0.24, x + 0.24, 1.95, 2.7, z, z - s * 0.012, rgb('#0e1113')); };
    for (const k of [-1, 1]) { if (k > 0 && cab) continue; endFace(k * L, mul(rgb(kind ? '#2f6f86' : '#cfd5d8'), 0.22), out); out.box(-0.45, 0.45, 1.05, 3.0, k * L, k * (L + 0.03), DARK); endFace(k * (L - 0.06), mul(white, 0.92), ins, 0.95); endDoor(k * (L - 0.062), k); out.box(-0.14, 0.14, 0.5, 0.7, k * L, k * (L + 0.24), DARK); }
    if (cab) { endFace(CAB, mul(white, 0.92), ins, 0.95); endDoor(CAB - 0.002, 1); endFace(L - 0.03, rgb('#1a1f22'), ins, 0.98); ins.box(-1.2, 1.2, 1.1, 1.85, L - 0.5, L - 0.05, rgb('#3a4348')); ins.box(-0.3, 0.3, 1.45, 2.3, L - 1.1, L - 0.98, rgb('#22272b'));
      // the front: one rounded sheet with the picture on it
      const ys = [0.62, 0.9, 1.25, 1.7, 2.2, 2.7, 3.1, ...ROOF.slice(1).map((p) => p[1])], D = K.bulge, hw = (y) => (y <= 3.1 ? wx(y) : ROOF.reduce((b, p, i) => (i && y <= p[1] + 1e-6 && y > ROOF[i - 1][1] ? p[0] + ((ROOF[i - 1][0] - p[0]) * (p[1] - y)) / (p[1] - ROOF[i - 1][1]) : b), 0)), lean = (y) => 1 - (kind ? 0.5 : 0.62) * Math.min(1, Math.max(0, (y - 1.5) / 2.1)) ** 1.4 - (y < 0.95 ? (0.95 - y) * 0.7 : 0), P = (u, y) => [hw(y) * u, y, L + D * lean(y) * (1 - Math.abs(u) ** 3.4)], U = 14, o = face.v;
      ys.forEach((y) => { for (let i = 0; i <= U; i++) { let u = (i / U) * 2 - 1; u = Math.sign(u) * Math.abs(u) ** 0.8; const e = 0.012, p = P(u, y), a = P(Math.min(1, u + e), y), b = P(Math.max(-1, u - e), y), c = P(u, Math.min(3.64, y + e)), d = P(u, Math.min(3.62, y - e)), s = [a[0] - b[0], a[1] - b[1], a[2] - b[2]], t = [c[0] - d[0], c[1] - d[1], c[2] - d[2]], n = [s[1] * t[2] - s[2] * t[1], s[2] * t[0] - s[0] * t[2], s[0] * t[1] - s[1] * t[0]], l = Math.hypot(...n) || 1; const q = face.pt(...p, n[0] / l, n[1] / l, l < 1e-6 ? 1 : n[2] / l, ONE); face.pic.set(q, [(p[0] + 1.4) / 2.8, (p[1] - 0.5) / 3.2]); } });
      for (let j = 0; j < ys.length - 1; j++) for (let i = 0; i < U; i++) { const q = o + j * (U + 1) + i; face.i.push(q, q + 1, q + U + 2, q, q + U + 2, q + U + 1); }
      out.box(-0.17, 0.17, 0.42, 0.68, L - 0.3, L + D + 0.12, mul(DARK, 1.2)); out.box(-0.26, 0.26, 0.4, 0.7, L + D + 0.12, L + D + 0.2, mul(steel, 0.35)); out.box(-0.95, 0.95, 0.4, 0.66, L - 0.7, L + 0.05, mul(DARK, 0.8));
      if (!kind) for (const k of [-1, 1]) { const x = (y) => (wx(y) + 0.004) * k, strip = (pts, w, c) => { for (let i = 1; i < pts.length; i++) { const [za, ya] = pts[i - 1], [zb, yb] = pts[i]; out.quad([x(ya), ya, za], [x(yb), yb, zb], [x(yb + w), yb + w, zb], [x(ya + w), ya + w, za], c); } }; for (const [y0, y1] of [[0.9, 2], [2, 3.1]]) out.quad([x(y0), y0, L - 0.3 + (y0 < 1 ? 0.12 : 0)], [x(y0), y0, L + 0.001], [x(y1), y1, L + 0.001], [x(y1), y1, L - (y1 > 3 ? 0.42 : 0.3)], rgb(K.roofEdge)); // blue frame of the nose going round the corner
        out.quad([x(1.1), 1.1, 7.7], [x(1.1), 1.1, 9.1], [x(1.5), 1.5, 9.1], [x(1.5), 1.5, 7.7], rgb('#e9edef')); strip([[7.7, 1.2], [8.1, 1.17], [8.5, 1.07], [8.85, 0.9], [9.1, 0.74]], 0.07, rgb('#1f9b48')); strip([[7.7, 1.38], [8.1, 1.36], [8.55, 1.26], [8.9, 1.08], [9.12, 0.9]], 0.06, rgb('#1c86cf')); out.box(k * 1.36, k * 1.6, 2.3, 2.62, L - 0.32, L - 0.16, rgb('#dfe4e6')); } }
    wheels(out);
    // door leaves: [side][0 slides to -z, 1 to +z]; the pane is an opening, so the platform is seen through it
    const [w0, w1] = K.leaf, leaves = [-1, 1].map((k) => [-1, 1].map((d) => { const b = new Skin(); for (const c of DOORS) { const z0 = c + (d > 0 ? 0 : -DOOR), z1 = c + (d > 0 ? DOOR : 0), m = 0.13, X = (y, o) => (wx(y) - 0.05 + o) * k;
      for (const o of [0.02, -0.02]) { const inside = o < 0, uv = (z, y) => (inside ? uvIns(z * k, y) : uvOut(-z * k, y)), part = (a, e, y0, y1) => b.tq([X(y0, o), y0, a], [X(y0, o), y0, e], [X(y1, o), y1, e], [X(y1, o), y1, a], ONE, [uv(a, y0), uv(e, y0), uv(e, y1), uv(a, y1)], null, inside ? 2 : 0); part(z0, z1, 1.1, w0); part(z0, z0 + m, w0, w1); part(z1 - m, z1, w0, w1); part(z0, z1, w1, 2.95); }
      const rim = (p, q) => b.quad([X(p[1], 0.02), p[1], p[0]], [X(q[1], 0.02), q[1], q[0]], [X(q[1], -0.02), q[1], q[0]], [X(p[1], -0.02), p[1], p[0]], frame), A = z0 + m, E = z1 - m; rim([A, w0], [E, w0]); rim([E, w0], [E, w1]); rim([E, w1], [A, w1]); rim([A, w1], [A, w0]); const e = d > 0 ? z0 : z1; rim([e, 1.1], [e, 2.95]);
      if (!kind) b.box(X(1.8, 0.022), X(1.8, 0.03), 1.12, 2.9, d > 0 ? z1 - 0.045 : z0 + 0.02, d > 0 ? z1 - 0.02 : z0 + 0.045, [0.15, 1.1, 0.4]); } return b; }));
    const geo = (b, m) => (b.geometry ? b.geometry(m) : b.mesh(m)?.geometry) || new T.BufferGeometry(), k = looks[kind];
    return { out: geo(out, k.paint), ins: geo(ins, k.inner), gl: geo(gl, glass), glow: geo(glow, M.glow), face: cab ? geo(face, k.face) : null, leaves: leaves.map((s) => s.map((b) => geo(b, k.paint))) };
  }
  const S = KINDS.map((_, kind) => [shapes(kind, false), shapes(kind, true)]), glowG = new T.PlaneGeometry(1.6, 1.6);
  const LAMPS = [{ r: 0.062, at: [[-1.03, 1.86], [-1.03, 1.66], [1.03, 1.66], [1.03, 1.86]] }, { r: 0.1, at: [[-0.94, 1.32], [-0.66, 1.32], [0.66, 1.32], [0.94, 1.32]] }], lampG = LAMPS.map((q) => new T.CircleGeometry(q.r, 14));
  const noseZ = (kind, x, y) => L + KINDS[kind].bulge * (1 - (kind ? 0.5 : 0.62) * Math.max(0, (y - 1.5) / 2.1) ** 1.4) * (1 - Math.abs(x / wx(y)) ** 3.4);
  const halo = (() => { const [c, g] = canvas(64, 64), r = g.createRadialGradient(32, 32, 0, 32, 32, 32); r.addColorStop(0, 'rgba(255,244,214,.9)'); r.addColorStop(0.3, 'rgba(255,240,200,.25)'); r.addColorStop(1, 'rgba(255,240,200,0)'); g.fillStyle = r; g.fillRect(0, 0, 64, 64); return new T.MeshBasicMaterial({ map: new T.CanvasTexture(c), transparent: true, depthWrite: false, blending: T.AdditiveBlending, fog: false }); })();

  // ---------- running lamps: the board at both ends of a car (one picture, set for the train the player is in) and the last station over the windscreen
  const ledDraw = (g, text, w, h, size) => { g.fillStyle = '#0a0806'; g.fillRect(0, 0, w, h); g.fillStyle = '#ff9d2e'; g.textAlign = 'center'; g.textBaseline = 'middle'; let f = size; do g.font = `600 ${f}px "Oswald",sans-serif`; while (g.measureText(text).width > w * 0.96 && (f -= 2) > 18); g.fillText(text, w / 2, h * 0.53); g.fillStyle = 'rgba(10,8,6,.5)'; for (let y = 0; y < h; y += 4) g.fillRect(0, y, w, 1); };
  const [ledC, ledG] = canvas(1024, 96), ledT = new T.CanvasTexture(ledC), ledM = new T.MeshBasicMaterial({ map: ledT, color: new T.Color(1.6, 1.6, 1.6) }), ledQ = new T.PlaneGeometry(1.9, 0.178); ledT.colorSpace = T.SRGBColorSpace; let ledS = null;
  function led(text) { if (text === ledS) return; ledS = text; ledDraw(ledG, text, 1024, 96, 62); ledT.needsUpdate = true; }
  const dests = new Map(), destG = [new T.PlaneGeometry(0.76, 0.21), new T.PlaneGeometry(1.14, 0.19)], none = new T.MeshBasicMaterial({ color: '#070606' });
  function dest(l, dir) { const key = l.li + '_' + dir; let m = dests.get(key); if (!m) { const [c, g] = canvas(384, 96); ledDraw(g, l.st[dir > 0 ? l.st.length - 1 : 0].name.toUpperCase(), 384, 96, 66); const t = new T.CanvasTexture(c); t.colorSpace = T.SRGBColorSpace; dests.set(key, (m = new T.MeshBasicMaterial({ map: t, color: new T.Color(1.7, 1.7, 1.7) }))); } return m; }

  /** plans: pictures over the doors, one for each line */
  function make() {
    const g = new T.Group(), cars = []; g.name = 'metro-train'; g.userData.metro = true;
    for (let i = 0; i < 4; i++) { const head = i === 0 || i === 3, s = S[0][head ? 1 : 0], k = looks[0], o = new T.Group(), mesh = (geo, mat, sh) => { const m = new T.Mesh(geo, mat); m.castShadow = m.receiveShadow = !!sh && !low; o.add(m); return m; }, turn = i === 0 ? -1 : 1; // the first car looks backwards
      const c = { group: o, turn, out: mesh(s.out, k.paint, true), ins: mesh(s.ins, k.inner), gl: mesh(s.gl, glass), glow: mesh(s.glow, M.glow), face: head ? mesh(s.face, k.face, true) : null, leaves: s.leaves.map((a) => a.map((l) => mesh(l, k.paint))), lamps: [], plans: [], leds: [], cab: head ? turn : 0, x: 0, z: 0, S: 0, C: 1, floor: 0, lz: 0, door: 0 };
      for (const x of [-1.21, 1.21]) for (const z of [-2.3, 2.3]) { const p = new T.Mesh(planG, M.glow); p.position.set(x, 3.0, z); p.rotation.y = x > 0 ? -Math.PI / 2 : Math.PI / 2; o.add(p); c.plans.push(p); }
      for (const e of [-1, 1]) { const m = new T.Mesh(ledQ, ledM); m.position.set(0, 3.06, e > 0 && head ? CAB - 0.05 : e * (L - 0.12)); m.rotation.y = e > 0 ? Math.PI : 0; o.add(m); c.leds.push(m); }
      if (head) { for (let j = 0; j < 4; j++) { const l = new T.Mesh(lampG[0], lampW), h = new T.Mesh(glowG, halo); o.add(l, h); c.lamps.push([l, h]); } c.dest = new T.Mesh(destG[0], none); o.add(c.dest); } g.add(o); cars.push(c); }
    scene.add(g); g.visible = false; const t = { group: g, cars, key: null, line: -1, kind: -1, open: 0, side: 1, L: null, x: 0, st: null };
    const dress = (kind) => { t.kind = kind; for (const c of cars) { const s = S[kind][c.cab ? 1 : 0], k = looks[kind]; c.out.geometry = s.out; c.ins.geometry = s.ins; c.gl.geometry = s.gl; c.glow.geometry = s.glow; c.out.material = k.paint; c.ins.material = k.inner; c.leaves.forEach((a, i) => a.forEach((l, j) => { l.geometry = s.leaves[i][j]; l.material = k.paint; })); if (!c.cab) continue; c.face.geometry = s.face; c.face.material = k.face;
      c.lamps.forEach(([l, h], j) => { const [x, y] = LAMPS[kind].at[j], z = noseZ(kind, x, y), a = Math.atan2(noseZ(kind, x - 0.02, y) - noseZ(kind, x + 0.02, y), 0.04); l.geometry = lampG[kind]; l.position.set(x + Math.sin(a) * 0.012, y, z + Math.cos(a) * 0.012); l.rotation.y = a; h.position.set(x, y, z + 0.09); h.scale.setScalar(kind ? 0.8 : 0.5); }); const [x, y] = kind ? [0, 3.16] : [0.38, 3.02], z = noseZ(kind, x, y), up = Math.atan2(noseZ(kind, x, y - 0.05) - noseZ(kind, x, y + 0.05), 0.1), a = Math.atan2(noseZ(kind, x - 0.2, y) - noseZ(kind, x + 0.2, y), 0.4); c.dest.geometry = destG[kind]; c.dest.position.set(x, y, z + 0.022); c.dest.rotation.set(-up, a, 0, 'YXZ'); } };
    t.place = (l, tr, plan, eye) => { // puts the cars on their track
      const kind = l.li === 3 || tr.i % 3 !== 1 ? 0 : 1; if (kind !== t.kind) dress(kind);
      t.tr = tr; if (t.line !== l.li) { t.line = l.li; for (const c of cars) for (const p of c.plans) p.material = plan; } const a = t.a ||= {}, b = t.b ||= {};
      cars.forEach((c, i) => { const s = tr.s + (i - 1.5) * CAR; l.on(tr, s - 6.3, a); l.on(tr, s + 6.3, b); c.x = (a.x + b.x) / 2; c.z = (a.z + b.z) / 2; const y = (a.y + b.y) / 2, h = Math.atan2(b.x - a.x, b.z - a.z), p = Math.atan2(b.y - a.y, 12.6); c.h = h; c.S = Math.sin(h); c.C = Math.cos(h); c.floor = y + RAIL; c.t = t; c.group.position.set(c.x, y, c.z); c.group.rotation.set(-p * c.turn, h + (c.turn < 0 ? Math.PI : 0), 0, 'YXZ');
        const dir = tr.dir, front = c.turn === dir, d = Math.hypot(c.x - eye.x, c.z - eye.z), nearBy = d < 130; c.ins.visible = c.gl.visible = c.glow.visible = nearBy; c.plans.forEach((q) => (q.visible = d < 22)); c.leds.forEach((q) => (q.visible = d < 22)); for (const [q, o] of c.lamps) { q.material = front ? lampW : lampR; o.visible = front; } if (c.dest) c.dest.material = front ? dest(l, dir) : none;
        // local x is to the left of +s; the platform of a right-hand track lies to the left
        c.door = tr.st >= 0 ? tr.side : 0; const open = tr.open * 0.62; for (const k of [0, 1]) for (const e of [0, 1]) { const side = (k ? 1 : -1) * c.turn; c.leaves[k][e].position.z = side === c.door ? (e ? open : -open) : 0; } });
      g.visible = true; };
    t.hide = () => { g.visible = false; t.key = null; t.tr = null; }; t.dispose = () => scene.remove(g); return t;
  }
  const planG = new T.PlaneGeometry(1.24, 0.182);
  return { make, led, dispose() { ledT.dispose(); ledM.dispose(); ledQ.dispose(); none.dispose(); for (const m of dests.values()) { m.map.dispose(); m.dispose(); } for (const s of S.flat()) { for (const k of ['out', 'ins', 'gl', 'glow', 'face']) s[k]?.dispose(); s.leaves.flat().forEach((l) => l.dispose()); } for (const k of looks) { k.map.dispose(); k.nose.dispose(); k.paint.dispose(); k.inner.dispose(); k.face.dispose(); } for (const m of [glass, lampW, lampR, halo]) m.dispose(); halo.map.dispose(); for (const q of [...lampG, ...destG, glowG, planG]) q.dispose(); } };
}
