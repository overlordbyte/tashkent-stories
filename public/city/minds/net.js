// A very small neural network (one hidden layer, tanh) and the way it learns: evolution strategies.
// Weights are one flat Float32Array: hidden weights and biases, then output weights and biases.
export const count = ([i, h, o]) => (i + 1) * h + (h + 1) * o;

export function forward(w, [ni, nh, no], x, out, hid = new Float32Array(nh)) {
  let k = 0;
  for (let j = 0; j < nh; j++) { let s = 0; for (let i = 0; i < ni; i++) s += w[k++] * x[i]; hid[j] = Math.tanh(s + w[k++]); }
  for (let j = 0; j < no; j++) { let s = 0; for (let i = 0; i < nh; i++) s += w[k++] * hid[i]; out[j] = Math.tanh(s + w[k++]); }
  return out;
}

// mulberry32: the same seed always gives the same exercise, so two candidates are compared fairly
export function random(seed) { let a = seed >>> 0; return () => { a = (a + 0x6d2b79f5) | 0; let t = Math.imul(a ^ (a >>> 15), 1 | a); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; }
export const gauss = (R) => Math.sqrt(-2 * Math.log(1 - R())) * Math.cos(6.283185307 * R());

/** Learner. ask() gives candidates, tell(scores) moves the weights towards the better ones. */
export function createLearner(weights, { pairs = 24, sigma = 0.08, rate = 0.03, seed = 1, decay = 0.0005 } = {}) {
  const n = weights.length, w = Float32Array.from(weights), m = new Float32Array(n), v = new Float32Array(n), R = random(seed); let noise = [], t = 0;
  return {
    weights: w, set sigma(s) { sigma = s; }, set rate(r) { rate = r; },
    ask() { noise = []; const all = []; for (let p = 0; p < pairs; p++) { const e = new Float32Array(n), a = new Float32Array(n), b = new Float32Array(n); for (let i = 0; i < n; i++) { e[i] = gauss(R); a[i] = w[i] + sigma * e[i]; b[i] = w[i] - sigma * e[i]; } noise.push(e); all.push(a, b); } return all; },
    tell(scores) { // ranks instead of raw scores: one lucky or terrible exercise cannot drag everything along
      const order = scores.map((s, i) => [s, i]).sort((a, b) => a[0] - b[0]), rank = []; order.forEach(([, i], r) => (rank[i] = r / (scores.length - 1) - 0.5)); t++;
      for (let i = 0; i < n; i++) { let g = 0; for (let p = 0; p < pairs; p++) g += (rank[2 * p] - rank[2 * p + 1]) * noise[p][i]; g = g / (pairs * sigma) - decay * w[i]; m[i] = 0.9 * m[i] + 0.1 * g; v[i] = 0.99 * v[i] + 0.01 * g * g; w[i] += (rate * m[i] / (1 - 0.9 ** t)) / (Math.sqrt(v[i] / (1 - 0.99 ** t)) + 1e-6); }
    },
  };
}
