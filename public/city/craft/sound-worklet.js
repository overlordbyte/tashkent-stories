// What a rotor, its turbine, an outboard engine and the propeller of a plane sound like, worked out sample by sample (craft/sound.rs of the Windows game). One of each kind is heard, the nearest.
// said: hl, hr: loudness left and right; dull: 0 close by, 1 far away; rotor, gas: speed 0 to 1; load: how hard it works; bl, br, fast: the boat; pl, pr, far, prop, work: the plane as the helicopter; wind: past the ears of who falls or hangs under a parachute
const TAU = Math.PI * 2, KEYS = ['hl', 'hr', 'dull', 'rotor', 'load', 'bl', 'br', 'gas', 'fast', 'wind', 'pl', 'pr', 'far', 'prop', 'work'], N = KEYS.length, WHINE = [410, 0.05, 1240, 0.035, 2480, 0.03, 3710, 0.014];
class Hum extends AudioWorkletProcessor {
  constructor() { super(); this.n = new Float64Array(N); this.t = new Float64Array(N); this.low = new Float64Array(12); this.turn = new Float64Array(4); this.blade = this.piston = this.crank = 0; this.end = false; this.port.onmessage = ({ data }) => { if (data === 'end') this.end = true; else KEYS.forEach((k, i) => { this.t[i] = data[k] || 0; }); }; }
  soft(k, v, hz) { return (this.low[k] += (1 - Math.exp(-TAU * hz / sampleRate)) * (v - this.low[k])); }
  process(_, [out]) {
    const L = out[0], R = out[1] || L, SR = sampleRate, { n, t, turn } = this; if (this.end) return false; if (n[0] + n[1] + n[5] + n[6] + n[9] + n[10] + n[11] + t[10] + t[11] + t[0] + t[1] + t[5] + t[6] + t[9] < 2e-4) return true;
    for (let i = 0; i < L.length; i++) {
      for (let k = 0; k < N; k++) n[k] += (t[k] - n[k]) * 0.0006; let l = 0, r = 0; const [hl, hr, dull, rotor, load, bl, br, gas, fast, wind, pl, pr, far, prop, work] = n, raw = Math.random() * 2 - 1;
      if (hl + hr > 1e-4) { // three blades: each slaps the air as it comes round, harder under load
        const b = this.blade = (this.blade + 19.5 * rotor / SR) % 1, slap = Math.exp(-b * 13) * Math.min(1, b * 60), air = this.soft(0, raw, 850), deep = this.soft(1, raw, 190), thump = Math.sin(b * TAU * 3.1) * Math.exp(-b * 6);
        const chop = (thump * 0.55 + deep * slap * 6.5 + (air - deep) * (0.1 + slap * (0.9 + load))) * rotor ** 1.4 * (0.55 + 0.6 * load); let whine = 0; for (let k = 0; k < 4; k++) { turn[k] = (turn[k] + WHINE[k * 2] * (0.18 + 0.82 * rotor) * (1 + 0.012 * load) / SR) % 1; whine += Math.sin(turn[k] * TAU) * WHINE[k * 2 + 1]; }
        const v = this.soft(3, chop + (whine + (raw - this.soft(2, raw, 2600)) * 0.045) * Math.min(1, rotor * 1.6) * (1 - dull * 0.92), 9000 * (1 - dull) + 420); l += v * hl; r += v * hr; }
      if (bl + br > 1e-4) { const p = this.piston = (this.piston + (21 + 74 * gas) / SR) % 1, q = (p + 0.47) % 1, knock = Math.exp(-p * 9) * Math.min(1, p * 45) + 0.8 * Math.exp(-q * 10) * Math.min(1, q * 45);
        const tone = Math.sin(p * TAU) * 0.3 + Math.sin(p * TAU * 2 + 0.6) * 0.26 + Math.sin(p * TAU * 4 + 1.1) * 0.12 * (0.4 + gas), rough = this.soft(4, raw, 1100) * knock * 1.4;
        const v = this.soft(5, tone * (0.45 + 0.4 * knock) + rough, 700 + 2600 * gas) * (0.4 + 0.45 * gas) + (this.soft(6, raw, 1900) - this.low[4] * 0.5) * 0.5 * fast; l += v * bl; r += v * br; } // the last part: the bow in the water
      if (pl + pr > 1e-4) { // four cylinders on a short exhaust, and the two blades that go round with them
        const p = this.crank = (this.crank + (6 + 38 * prop) / SR) % 1, f = (p * 2) % 1, bang = Math.exp(-f * 7) * Math.min(1, f * 40), odd = p < 0.5 ? 1 : 0.86, blade = Math.sin(p * TAU * 2 + 0.9) + 0.5 * Math.sin(p * TAU * 4 + 0.3) + 0.22 * Math.sin(p * TAU * 6 + 2);
        const v = this.soft(9, (Math.sin(f * TAU * 2.2) * bang * 0.8 + this.soft(10, raw, 900) * bang * 1.8) * odd * (0.6 + 0.5 * work) + blade * 0.3 * prop * (0.5 + 0.6 * work) + (raw - this.soft(11, raw, 1500)) * 0.03 * prop, 5200 * (1 - far) + 380) * 0.8; l += v * pl; r += v * pr; }
      if (wind > 1e-4) { const v = (this.soft(7, raw, 1300) - this.soft(8, raw, 180) * 0.6) * 0.9 * wind; l += v; r += v * 0.93; }
      L[i] = Math.tanh(l * 0.9); R[i] = Math.tanh(r * 0.9); }
    return true;
  }
}
registerProcessor('craft-hum', Hum);
