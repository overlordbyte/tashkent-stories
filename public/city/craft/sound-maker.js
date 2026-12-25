// A worker: works out the short sounds of water and crafts (sound.js), 0.35 s of sums on the user's computer, beside the game instead of in its pictures.
import { SHORT, short } from './sound.js';
onmessage = ({ data: rate }) => { for (let i = 0; i < SHORT; i++) { const d = short(i, rate); postMessage(d, [d.buffer]); } close(); };
