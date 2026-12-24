//! A very small neural network (one hidden layer, tanh) and the way it learns: evolution strategies.

/// Inputs, hidden cells, outputs
pub type Sizes = [usize; 3];
pub const fn count([i, h, o]: Sizes) -> usize { (i + 1) * h + (h + 1) * o }

/// `w`: hidden weights and biases, then output weights and biases
pub fn forward(w: &[f32], [ni, nh, no]: Sizes, x: &[f32], out: &mut [f32]) {
    let mut hid = [0.0f32; 32];
    let (first, second) = w.split_at((ni + 1) * nh);
    for (h, w) in hid.iter_mut().zip(first.chunks_exact(ni + 1)) { *h = (w[..ni].iter().zip(x).map(|(w, x)| w * x).sum::<f32>() + w[ni]).tanh(); }
    for (o, w) in out[..no].iter_mut().zip(second.chunks_exact(nh + 1)) { *o = (w[..nh].iter().zip(&hid).map(|(w, h)| w * h).sum::<f32>() + w[nh]).tanh(); }
}

/// mulberry32: the same seed always gives the same exercise, so two candidates are compared fairly
#[derive(Clone)]
pub struct Rand(u32);
impl Rand {
    pub fn new(seed: u32) -> Rand { Rand(seed) }
    /// 0 to 1
    pub fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let a = self.0;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f64 / 4_294_967_296.0
    }
    pub fn r(&mut self) -> f32 { self.roll() as f32 }
    pub fn between(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.r() }
    pub fn below(&mut self, n: usize) -> usize { ((self.roll() * n as f64) as usize).min(n - 1) }
    fn gauss(&mut self) -> f32 { ((-2.0 * (1.0 - self.roll()).ln()).sqrt() * (std::f64::consts::TAU * self.roll()).cos()) as f32 }
}

/// `ask` gives candidates, `tell` moves the weights towards the better ones
pub struct Learner { pub weights: Vec<f32>, m: Vec<f32>, v: Vec<f32>, noise: Vec<Vec<f32>>, rand: Rand, t: i32, pub sigma: f32, pub rate: f32, pub decay: f32 }
impl Learner {
    pub fn new(weights: &[f32], sigma: f32, rate: f32, seed: u32) -> Learner { let n = weights.len(); Learner { weights: weights.to_vec(), m: vec![0.0; n], v: vec![0.0; n], noise: Vec::new(), rand: Rand::new(seed), t: 0, sigma, rate, decay: 0.0 } }
    pub fn ask(&mut self, pairs: usize) -> Vec<Vec<f32>> {
        self.noise = (0..pairs).map(|_| (0..self.weights.len()).map(|_| self.rand.gauss()).collect()).collect();
        self.noise.iter().flat_map(|e| [1.0, -1.0].map(|s| self.weights.iter().zip(e).map(|(w, e)| w + s * self.sigma * e).collect())).collect()
    }
    /// Ranks instead of raw scores: one lucky or terrible exercise cannot drag everything along
    pub fn tell(&mut self, scores: &[f32]) {
        let mut order: Vec<usize> = (0..scores.len()).collect();
        order.sort_by(|a, b| scores[*a].total_cmp(&scores[*b]));
        let mut rank = vec![0.0; scores.len()];
        for (r, i) in order.into_iter().enumerate() { rank[i] = r as f32 / (scores.len() - 1) as f32 - 0.5; }
        self.t += 1;
        let (a, b) = (1.0 - 0.9f32.powi(self.t), 1.0 - 0.99f32.powi(self.t));
        for i in 0..self.weights.len() {
            let g = self.noise.iter().enumerate().map(|(p, e)| (rank[2 * p] - rank[2 * p + 1]) * e[i]).sum::<f32>() / (self.noise.len() as f32 * self.sigma) - self.decay * self.weights[i];
            self.m[i] = 0.9 * self.m[i] + 0.1 * g;
            self.v[i] = 0.99 * self.v[i] + 0.01 * g * g;
            self.weights[i] += (self.rate * self.m[i] / a) / ((self.v[i] / b).sqrt() + 1e-6);
        }
    }
}
