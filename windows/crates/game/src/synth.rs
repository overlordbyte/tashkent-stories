//! Sound of one car, worked out from the physics sample by sample: `engine-worklet.js` of the browser game, step for step.
//! Any number of cylinders, petrol or diesel, turbo, two-stroke, or an electric motor; exhaust, intake, tyres, wind, scraping, fire, horn.
//! The same numbers come out as in the browser (see the test), so keep the order of the dice when something changes there.

use std::f64::consts::{PI, TAU};

pub const SR: f64 = 48000.0;
/// Samples worked out at a time, as in a browser
pub const BLOCK: usize = 128;

struct Band { a: f64, b: f64, g: f64, k: f64, d: f64 }
impl Band {
    fn new(f: f64, q: f64) -> Self { let mut b = Band { a: 0.0, b: 0.0, g: 0.0, k: 0.0, d: 0.0 }; b.set(f, q); b }
    fn set(&mut self, f: f64, q: f64) { self.g = (PI * f.min(SR * 0.45) / SR).tan(); self.k = 1.0 / q; self.d = 1.0 / (1.0 + self.g * (self.g + self.k)); }
    fn run(&mut self, x: f64) -> f64 { let v3 = x - self.b; let v1 = self.d * (self.a + self.g * v3); let v2 = self.b + self.g * v1; self.a = 2.0 * v1 - self.a; self.b = 2.0 * v2 - self.b; v1 * self.k }
}
pub struct Low { c: f64, y: f64 }
impl Low {
    pub fn new(f: f64) -> Self { let mut l = Low { c: 0.0, y: 0.0 }; l.set(f); l }
    pub fn set(&mut self, f: f64) { self.c = 1.0 - (-TAU * f / SR).exp(); }
    pub fn run(&mut self, x: f64) -> f64 { self.y += self.c * (x - self.y); self.y }
}
/// Open-ended pipe: the wave travels, comes back upside down and loses its highs
struct Pipe { b: Vec<f32>, n: f64, i: usize, back: f64, lp: Low }
impl Pipe {
    fn new(seconds: f64, back: f64, damp: f64) -> Self { Pipe { b: vec![0.0; (SR * seconds).ceil() as usize + 2], n: SR * seconds, i: 0, back, lp: Low::new(damp) } }
    fn run(&mut self, x: f64) -> f64 {
        let len = self.b.len();
        let r = self.i as f64 - self.n + len as f64;
        let (j, f) = (r as usize, r.fract());
        let at = |j: usize| self.b[if j >= len { j - len } else { j }] as f64;
        let y = at(j) * (1.0 - f) + at(j + 1) * f;
        self.b[self.i] = (x + self.lp.run(y) * self.back) as f32;
        self.i = if self.i + 1 == len { 0 } else { self.i + 1 };
        y
    }
}

/// What kind of engine a vehicle has
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Voice {
    /// 0: electric
    pub cylinders: usize,
    pub two_stroke: bool,
    /// Pitch of the exhaust, and unevenness
    pub tone: f64, pub rough: f64,
    pub horn: [f64; 2],
    /// Pitch of an electric motor
    pub whine: f64,
    /// 0 to 1: clatter of the fuel; whistle and blow-off; uneven beat of a big V8
    pub diesel: f64, pub turbo: f64, pub burble: f64,
    /// Red line, rpm
    pub top: f64,
}
pub const PLAIN: Voice = Voice { cylinders: 4, two_stroke: false, tone: 1.0, rough: 1.0, horn: [418.0, 522.0], whine: 1.0, diesel: 0.0, turbo: 0.0, burble: 0.0, top: 6000.0 };

/// What the physics tells the sound
macro_rules! params { ($($(#[$m:meta])* $f:ident)*) => {
    #[derive(Clone, Copy, Default, Debug)]
    pub struct Params { $($(#[$m])* pub $f: f64,)* pub horn: f64 }
    impl Params {
        fn follow(&mut self, t: &Params, sm: f64) { $(self.$f += (t.$f - self.$f) * sm;)* self.horn += (t.horn - self.horn) * (sm * 3.0); }
        #[cfg(test)]
        fn set(&mut self, name: &str, v: f64) { match name { $(stringify!($f) => self.$f = v,)* "horn" => self.horn = v, _ => panic!("{name}") } }
    }
} }
params! { rpm load throttle on crank speed gear_hz skid_f skid_r slide_f slide_r loose roll scrape inside fire steam misfire wind flat wheel_hz rim hiss_air }

const OFF: [f64; 4] = [0.0, 0.0035, -0.003, 0.002];
const GAIN: [f64; 4] = [1.0, 0.93, 1.05, 0.96];
const HEAD: [f64; 4] = [0.0021, 0.0024, 0.0023, 0.0026];
/// Which side of a V8 with a cross-plane crank fires next
const BANK: [f64; 8] = [0.0, 1.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0];

struct Cylinder { off: f64, gain: f64, amp: f64, last: f64, header: Pipe }
struct Side { road: Band, rumble: Low, rumble2: Low, grit: Band, wind: Low, wind2: Low, whistle: Band, gust: f64, dust: Band }
struct Squeal { ph: f64, ph2: f64, jit: f64, slow: f64, env: f64, f: f64, r: [Band; 3], n: Band, rough: Low }

struct Dice(i32);
impl Dice { fn roll(&mut self) -> f64 { self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223); self.0 as f64 / 2147483648.0 } }

pub struct CarSynth {
    pub voice: Voice,
    even: f64, big: f64, p: Params, dice: Dice, ph: f64, cyl: Vec<Cylinder>, pipe1: Pipe, pipe2: Pipe,
    motor: [f64; 5], motor_low: Low,
    muff: [Band; 4], muff_low: Low, muff_low2: Low, dc: Low, hiss: Band, intake: [Band; 3], in_noise: Band, block: [Band; 4], tick: f64,
    cabin: [Band; 3], cab_low: Low, cab_low2: Low, ex_low: Low, ex_low_in: Low, ex_band: Band, ex_band_in: Band, gear_ph: f64, crank_ph: f64, pop: f64,
    sides: [Side; 2], sq: [Squeal; 2], sc: [Band; 6], sc_env: f64, fl: Low, fb: Band, pop_b: Band, stm: Band,
    horn_ph: [f64; 2], horn_b: Band, flap: Low, flutter: f64,
    spool: f64, turbo_ph: f64, blow: f64, armed: bool, rush: Band, blow_b: Band, clat: [Band; 3],
}

fn wrap(v: &mut f64, by: f64) -> f64 { *v += by; if *v > 1.0 { *v -= 1.0; } *v }
fn hum(list: &mut [Band], x: f64) -> f64 { list.iter_mut().map(|m| m.run(x)).sum() }

impl CarSynth {
    pub fn new(voice: Voice, seed: i32) -> Self {
        let Voice { cylinders: nc, tone, burble, .. } = voice;
        let more = nc.saturating_sub(4) as f64;
        let bands = |l: [(f64, f64); 4]| l.map(|(f, q)| Band::new(f, q));
        let side = |road: f64, grit: f64| Side { road: Band::new(road, 0.7), rumble: Low::new(110.0), rumble2: Low::new(160.0), grit: Band::new(grit, 1.1), wind: Low::new(500.0), wind2: Low::new(500.0), whistle: Band::new(1900.0, 3.0), gust: 0.0, dust: Band::new(700.0, 0.6) };
        CarSynth {
            voice, even: (4.0 / (nc as f64).max(4.0)).powf(0.2), big: 1.0 + 0.055 * more + 0.25 * burble, // more cylinders: about the same loudness
            p: Params::default(), dice: Dice(seed), ph: 0.0,
            cyl: (0..nc).map(|i| {
                let bank = burble * BANK[i % 8];
                Cylinder { off: i as f64 / nc as f64 + OFF[i % 4] * if i < 4 { 1.0 } else { 0.8 }, gain: GAIN[(i + (i >> 2)) % 4] * (1.0 - 0.5 * bank), amp: 1.0, last: 0.0,
                    header: Pipe::new(HEAD[i % 4] * (1.0 + 0.07 * (i >> 2) as f64 + 0.25 * bank) / tone, -0.42, 3500.0) }
            }).collect(),
            pipe1: Pipe::new(0.0061 / tone, -0.52, 1700.0), pipe2: Pipe::new(0.0113 / tone, -0.44, 1000.0),
            motor: [0.0; 5], motor_low: Low::new(1500.0),
            muff: bands([(92.0 * tone, 1.1), (205.0 * tone, 1.3), (430.0 * tone, 1.5), (880.0 * tone, 1.6)]), muff_low: Low::new(900.0), muff_low2: Low::new(1500.0), dc: Low::new(18.0), hiss: Band::new(1500.0, 0.7),
            intake: [(165.0, 1.6), (390.0, 2.2), (760.0, 2.6)].map(|(f, q)| Band::new(f, q)), in_noise: Band::new(950.0, 0.8),
            block: bands([(1050.0, 5.0), (1780.0, 6.0), (2650.0, 7.0), (4300.0, 6.0)]), tick: 0.0,
            cabin: [(62.0, 1.4), (118.0, 1.8), (196.0, 2.0)].map(|(f, q)| Band::new(f, q)), cab_low: Low::new(900.0), cab_low2: Low::new(1500.0),
            ex_low: Low::new(260.0), ex_low_in: Low::new(260.0), ex_band: Band::new(620.0, 0.55), ex_band_in: Band::new(480.0, 0.55), gear_ph: 0.0, crank_ph: 0.0, pop: 0.0,
            sides: [side(850.0, 2600.0), side(930.0, 3100.0)],
            sq: [0.0, 1.0].map(|i| Squeal { ph: 0.0, ph2: 0.0, jit: 0.0, slow: 0.0, env: 0.0, f: 640.0, r: [Band::new(760.0 + i * 90.0, 5.0), Band::new(1520.0 + i * 170.0, 6.0), Band::new(2450.0 + i * 260.0, 6.0)], n: Band::new(1150.0, 1.2), rough: Low::new(90.0) }),
            sc: std::array::from_fn(|i| Band::new([540.0, 910.0, 1370.0, 2110.0, 2890.0, 3970.0][i], 9.0 + i as f64)), sc_env: 0.0,
            fl: Low::new(220.0), fb: Band::new(420.0, 0.6), pop_b: Band::new(1700.0, 1.5), stm: Band::new(5200.0, 0.7),
            horn_ph: [0.0; 2], horn_b: Band::new(2100.0, 1.1), flap: Low::new(190.0), flutter: 0.0,
            spool: 0.0, turbo_ph: 0.0, blow: 0.0, armed: false, rush: Band::new(3000.0, 1.2), blow_b: Band::new(2300.0, 0.9), clat: [(720.0, 3.0), (1450.0, 3.5), (2900.0, 4.0)].map(|(f, q)| Band::new(f, q)),
        }
    }

    /// The engine as heard from outside and from the seat
    fn engine(&mut self, w1: f64, w2: f64, high: f64, rn: f64, load: f64) -> [f64; 2] {
        let Self { p, dice, voice, .. } = self;
        let nc = voice.cylinders;
        if nc == 0 { // electric: gear mesh and motor orders that climb with speed, inverter hiss under load, a soft hum at walking pace
            let hz = p.rpm / 60.0 * voice.whine;
            let (pull, turn) = (p.load.abs(), (p.rpm / 500.0).min(1.0) * p.on);
            let fade = |f: f64| 1.0 / (1.0 + (f / 3200.0) * (f / 3200.0));
            let m = &mut self.motor;
            let mut tone = |j: usize, f: f64| { m[j] = (m[j] + f.min(SR * 0.4) / SR) % 1.0; (TAU * m[j]).sin() };
            let (a, b, c, d) = (tone(0, hz * 9.2), tone(1, hz * 24.0), tone(2, hz * 48.1), tone(3, 7800.0 + 40.0 * w1));
            let whine = (a * 0.050 * fade(hz * 9.2) + b * 0.034 * (0.35 + pull) * fade(hz * 24.0) + c * 0.012 * pull * fade(hz * 48.0)) * turn * (0.45 + 0.75 * pull);
            let slow = (1.0 - p.speed / 8.5).clamp(0.0, 1.0) * (p.speed / 0.8).min(1.0) * p.on;
            let h = tone(4, 196.0 + p.speed * 9.0);
            let hum = (h * 0.5 + (TAU * m[4] * 2.0).sin() * 0.28 + (TAU * m[4] * 3.0).sin() * 0.12) * 0.13 * slow;
            return [whine * 2.2 + d * 0.003 * pull * turn + hum + self.motor_low.run(w2) * 0.012 * pull * turn, whine * 1.7 + hum * 0.6];
        }
        if p.rpm <= 20.0 { return [0.0; 2]; }
        self.ph += p.rpm / if voice.two_stroke { 60.0 } else { 120.0 } / SR;
        if self.ph >= 1.0 { self.ph -= 1.0; }
        let (mut col, mut suck, mut knock, mut clat) = (0.0, 0.0, 0.0, 0.0);
        for y in &mut self.cyl {
            let mut a = self.ph - y.off;
            a -= a.floor();
            if a < y.last { y.amp = y.gain * (1.0 + dice.roll() * (0.05 + 0.10 * (1.0 - p.load)) * voice.rough) * if dice.roll().abs() < p.misfire { 0.1 } else { 1.0 }; } // a new cycle, never quite equal
            y.last = a;
            let force = (0.20 + 0.80 * p.load) * y.amp * p.on + 0.05;
            let e = if a < 0.33 {
                force * (a / 0.009).min(1.0) * (-a / (0.036 + 0.02 * high)).exp() + 0.20 * force * (PI * a / 0.33).sin() + w1 * 0.10 * force * p.load * (-a / 0.08).exp()
            } else { 0.0 };
            col += y.header.run(e);
            if voice.diesel > 0.0 && a < 0.05 { clat += y.amp * (0.75 + 0.35 * p.load) * p.on * (-a / 0.0045).exp() * (1.0 + w1 * 0.9); } // the fuel goes off all at once
            let mut v = a - 0.5;
            if v < 0.0 { v += 1.0; }
            if v < 0.27 { suck -= (PI * v / 0.27).sin() * (0.25 + 0.75 * p.throttle) * y.amp; }
            if voice.two_stroke { // the port opens abruptly every turn and the expansion chamber answers: ring, ding, ding
                if a < 0.4 { let q = force * (a / 0.012).min(1.0) * (-a / 0.07).exp(); col += q * (0.62 + 0.4 * high) + w1 * 0.22 * q * p.load; }
                if p.load < 0.15 && dice.roll() > 0.99985 { y.amp *= 0.15; }
                continue;
            }
            let mut f = a - 0.74;
            if f < 0.0 { f += 1.0; }
            if f < 0.02 { knock += y.amp * (0.25 + 0.75 * p.load) * p.on * (-f / 0.004).exp(); }
        }
        if nc > 4 { col *= self.even; suck *= self.even; clat *= self.even; }
        let g1 = self.pipe1.run(col);
        let g2 = self.pipe2.run(g1 + w2 * 0.02 * p.load * high);
        let x = self.muff_low.run(g2 * 0.55 + g1 * 0.45);
        let x = x - self.dc.run(x);
        let mut ex = self.muff_low2.run(x) * 0.55 + hum(&mut self.muff, x) * 0.55;
        ex += self.hiss.run(w1 * x.abs()) * 0.5 * (0.2 + load);
        if voice.diesel == 0.0 && p.throttle < 0.06 && p.rpm > 2600.0 && p.on > 0.5 && dice.roll() > 0.99993 { self.pop = 0.5 + 0.5 * dice.roll().abs(); } // small pops in the pipe when slowing down
        self.pop *= 0.996;
        ex += self.pop * w2 * 0.12;
        ex = (ex * 1.7 * self.big).tanh() * 0.62;
        let flow = 0.15 + 0.85 * p.throttle;
        let it = hum(&mut self.intake, suck) * 0.34 * flow + self.in_noise.run(w2 * suck.abs()) * 0.16 * flow * (0.3 + high);
        self.tick += p.rpm / 60.0 * 4.0 / SR;
        if self.tick >= 1.0 { self.tick -= 1.0; knock += (0.18 + 0.1 * dice.roll().abs()) * p.on; }
        let mut me = hum(&mut self.block, knock * (1.0 + w1 * 0.5)) * (0.30 * (0.45 + 0.55 * high));
        if voice.diesel > 0.0 { me += hum(&mut self.clat, clat) * 0.9 * voice.diesel * (1.0 - 0.35 * rn.min(1.0)); }
        let g = wrap(&mut self.gear_ph, p.gear_hz / SR);
        let whine = ((TAU * g).sin() + 0.4 * (TAU * 2.0 * g).sin()) * 0.010 * (0.3 + p.load.abs()) * (p.gear_hz / 300.0).min(1.0);
        let mut eng = ex + it * 0.75 + me * 0.8 + whine;
        let o = TAU * self.ph * nc as f64;
        let ord = o.sin() * (0.5 + 0.5 * p.load) + 0.35 * (o * 2.0 + 1.0).sin() + 0.16 * (o * 3.0 + 2.0).sin() + 0.10 * (o * 0.5).sin() * (p.load + if nc == 3 { 0.8 } else { 0.0 });
        let mut cab = hum(&mut self.cabin, ord) * 0.20 + self.cab_low2.run(self.cab_low.run(ex * 0.7 + it * 0.9)) * 0.95 + me * 0.16 + whine * 0.9;
        // small speakers drop the low notes; folding them over gives the overtones that the ear completes
        let (low, low_in) = (self.ex_low.run(eng), self.ex_low_in.run(cab));
        let (fold, fold_in) = (self.ex_band.run(low.abs() * 1.6 + low.max(0.0)), self.ex_band_in.run(low_in.abs() * 1.6 + low_in.max(0.0)));
        eng += fold * 2.2 + me * 0.5 * (1.0 - high);
        cab += fold_in * 1.8;
        let quiet = 1.0 - (p.rpm / 4200.0).min(1.0);
        let gain = 1.05 + 1.35 * quiet * quiet;
        eng *= gain;
        cab *= gain * 1.05;
        if voice.turbo > 0.0 { // spins up under load, sings, and lets the pressure go when the throttle shuts
            let aim = (rn * 1.7).clamp(0.0, 1.0) * (p.load * 1.15).clamp(0.12, 1.0) * p.on;
            self.spool += (aim - self.spool) * if aim > self.spool { 1.7 } else { 1.1 } / SR;
            let t = wrap(&mut self.turbo_ph, (1500.0 + 6300.0 * self.spool * (1.0 - 0.35 * voice.diesel)) / SR);
            if p.throttle > 0.5 && self.spool > 0.45 { self.armed = true; } else if self.armed && p.throttle < 0.2 { self.armed = false; self.blow = (self.spool * 1.2).min(1.0); }
            self.blow *= 1.0 - 5.5 / SR;
            let air = ((TAU * t).sin() * 0.030 + self.rush.run(w2) * 0.10) * (self.spool * self.spool) + self.blow_b.run(w1) * self.blow * self.blow * 0.42 * (1.0 - 0.6 * voice.diesel);
            eng += air * voice.turbo;
            cab += air * voice.turbo * 0.45;
        }
        if p.crank > 0.01 { // the starter
            self.crank_ph += (430.0 + 60.0 * (TAU * self.ph * 4.0).sin()) / SR;
            let s = self.crank_ph.fract() * 2.0 - 1.0;
            let st = self.sc[1].run(s * 0.5 + w1 * 0.3) * p.crank * 0.22;
            eng += st;
            cab += st * 0.5;
        }
        [eng, cab]
    }

    pub fn render(&mut self, t: &Params, out: &mut [[f64; 2]; BLOCK]) {
        let sm = 1.0 - (-1.0 / (SR * 0.012)).exp();
        // filters follow slowly moving values once per block
        let load = self.p.load;
        self.muff_low.set(1300.0 + 2300.0 * load + self.p.rpm * 0.25);
        self.muff_low2.set(2300.0 + 3600.0 * load);
        let f = 160.0 + self.p.speed * 19.0;
        for s in &mut self.sides { s.wind.set(f); s.wind2.set(f * 1.6); }
        for (s, (base, slide)) in self.sq.iter_mut().zip([(640.0, self.p.slide_f), (710.0, self.p.slide_r)]) { s.f = base * (1.0 + 0.16 * (slide / 14.0).min(1.0)); }
        let high = ((self.p.rpm - 2500.0) / 3500.0).clamp(0.0, 1.0);
        let rn = self.p.rpm / self.voice.top;
        if self.voice.turbo > 0.0 { self.rush.set(1800.0 + 5200.0 * self.spool, 1.2); self.blow_b.set(1300.0 + 1700.0 * self.blow, 0.9); }
        for o in out.iter_mut() {
            self.p.follow(t, sm);
            let (w1, w2) = (self.dice.roll(), self.dice.roll());
            let [eng, cab] = self.engine(w1, w2, high, rn, load);
            let Self { p, dice, .. } = self;
            let ins = p.inside;
            let whole = eng * (1.0 - ins) + cab * ins;
            // ---------------- tyres
            let v = p.speed;
            let (roll, loose) = ((v / 32.0).min(1.4).powf(1.55) * p.roll, p.loose * (v / 9.0).min(1.0));
            let mut sk = 0.0;
            for (q, aim) in self.sq.iter_mut().zip([p.skid_f, p.skid_r]) {
                q.env += (aim - q.env) * if aim > q.env { 0.0012 } else { 0.0005 };
                if q.env < 0.002 { continue; }
                q.jit += (dice.roll() - q.jit) * 0.02;
                q.slow += (dice.roll() - q.slow) * 0.0009;
                let f = q.f * (1.0 + q.jit * 0.35 + q.slow * 1.4) * (0.90 + 0.16 * q.env);
                let (a, b) = (wrap(&mut q.ph, f / SR), wrap(&mut q.ph2, f * 1.013 / SR));
                // rubber sticks, then lets go: a skewed wave with a rough edge
                let saw = (if a < 0.82 { a / 0.82 } else { (1.0 - a) / 0.18 }) * 2.0 - 1.0;
                let saw2 = (if b < 0.8 { b / 0.8 } else { (1.0 - b) / 0.2 }) * 2.0 - 1.0;
                let src = (saw + 0.7 * saw2) * (1.0 + 2.2 * q.rough.run(dice.roll())) * (1.0 - p.loose);
                let y = q.r[0].run(src) * 0.55 + q.r[1].run(src) * 0.42 + q.r[2].run(src) * 0.22 + q.n.run(dice.roll()) * (0.42 + 0.6 * p.loose);
                sk += y * q.env * q.env * 0.34;
            }
            let mut flat = 0.0;
            if p.flat > 0.02 {
                self.flutter = (self.flutter + p.wheel_hz / SR) % 1.0;
                flat = p.flat * (TAU * self.flutter).sin().max(0.0).powi(6) * self.flap.run(w1) * 7.0;
            }
            // ---------------- wind, road and gravel, different in each ear
            let wa = (v / 40.0).min(1.6).powf(2.1) * p.wind;
            for (c, s) in self.sides.iter_mut().enumerate() {
                let a = if c == 0 { w1 } else { w2 };
                s.gust += (dice.roll() - s.gust) * 0.00012;
                let mut y = s.road.run(a) * roll * 0.15 + s.rumble2.run(s.rumble.run(a)) * roll * 2.0;
                if loose > 0.01 {
                    let g = if dice.roll().abs() > 1.0 - 0.02 * (v / 14.0).min(1.0) { dice.roll() * 5.0 } else { 0.0 };
                    y += (s.grit.run(g) * 0.30 + s.dust.run(a) * 0.12) * loose;
                }
                y += s.wind2.run(s.wind.run(a)) * wa * 1.5 * (1.0 + s.gust * 14.0) + s.whistle.run(a) * wa * 0.018;
                o[c] = y * (1.0 - 0.55 * ins) + if ins > 0.01 { s.rumble.y * roll * 1.2 * ins } else { 0.0 };
            }
            // ---------------- scraping
            let mut sx = 0.0;
            if p.scrape + p.rim > 0.004 {
                self.sc_env += ((if dice.roll().abs() > 0.6 { 1.0 } else { 0.25 }) - self.sc_env) * 0.004;
                let e = (w1 * 0.6 + if w2.abs() > 0.93 { w2 * 2.0 } else { 0.0 }) * (p.scrape + p.rim * (0.6 + 0.4 * (TAU * self.flutter).sin())) * self.sc_env;
                sx = (hum(&mut self.sc, e) * 1.1).tanh() * 0.6;
            }
            // ---------------- fire, steam, horn
            let mut fx = 0.0;
            if p.fire > 0.005 {
                fx = self.fl.run(w1) * 1.1 + self.fb.run(w2) * 0.22;
                let c = if dice.roll().abs() > 0.99965 { dice.roll() * 9.0 } else { 0.0 };
                fx = (fx + self.pop_b.run(c) * 0.9) * p.fire;
            }
            if p.steam + p.hiss_air > 0.005 { fx += self.stm.run(w2) * (p.steam * 0.10 + p.hiss_air * 0.5); }
            let mut hn = 0.0;
            if p.horn > 0.002 {
                for (ph, hz) in self.horn_ph.iter_mut().zip(self.voice.horn) { *ph = (*ph + hz / SR) % 1.0; hn += (4.5 * (TAU * *ph).sin() + 1.2).tanh(); }
                hn = (self.horn_b.run(hn) * 0.8 + hn * 0.10) * p.horn * 0.30 * (1.0 - 0.5 * ins);
            }
            let mono = whole * 0.62 + sk * (1.0 - 0.55 * ins) + flat + sx + fx * 0.5 + hn;
            o[0] += mono;
            o[1] += mono;
        }
        if !out[BLOCK - 1][0].is_finite() || !self.p.rpm.is_finite() { *self = CarSynth::new(self.voice, self.dice.0); out.fill([0.0; 2]); } // one broken number would silence the filters for good
    }
}

/// The siren of a patrol car, after `police/siren.js` of the browser game: a slow wail from far away, a quick yelp close by, through a horn that distorts it
pub struct Siren { sweep: f64, at: [f64; 2], f: f64, high: [Low; 2], body: Band, air: Low, /// loudness and side now
    now: [f64; 2] }
/// How it is heard: metres, how fast it moves away (m/s), loudness, side
#[derive(Clone, Copy, Debug, Default)]
pub struct Wail { /// a lower voice that goes up and down more slowly
    pub ambulance: bool, pub d: f64, pub away: f64, pub gain: f64, pub pan: f64 }
impl Siren {
    /// `n` keeps two of them from sounding as one
    pub fn new(n: u32) -> Siren { Siren { sweep: (n % 7) as f64 * 0.37, at: [0.0; 2], f: 800.0, high: [Low::new(420.0), Low::new(420.0)], body: Band::new(1500.0, 0.9), air: Low::new(7000.0), now: [0.0; 2] } }
    pub fn silent(&self) -> bool { self.now[0] < 1e-4 }
    pub fn add(&mut self, t: &Wail, out: &mut [[f32; 2]; BLOCK]) {
        let close = t.d < 30.0;
        self.sweep += BLOCK as f64 / SR / match (t.ambulance, close) { (false, true) => 0.34, (false, false) => 4.4, (true, true) => 0.9, (true, false) => 2.6 };
        let p = self.sweep.fract();
        let w = if close { if p < 0.7 { p / 0.7 } else { (1.0 - p) / 0.3 } } else { 0.5 - 0.5 * (TAU * p.powf(0.8)).cos() };
        let to = if t.ambulance { 500.0 + 640.0 * w } else { 620.0 + 830.0 * w } * 343.0 / (343.0 + t.away.clamp(-60.0, 60.0));
        self.air.set((7000.0 / (1.0 + t.d / 90.0)).max(900.0));
        // rounds the jumps of the waves, so that they do not ring falsely
        let round = |p: f64, d: f64| if p < d { let x = p / d; x + x - x * x - 1.0 } else if p > 1.0 - d { let x = (p - 1.0) / d; x * x + x + x + 1.0 } else { 0.0 };
        for o in out {
            self.f += (to - self.f) * 0.0017;
            self.now[0] += (t.gain - self.now[0]) * 0.00035;
            self.now[1] += (t.pan - self.now[1]) * 0.0004;
            let step = [self.f / SR, self.f * 1.004 / SR];
            for (a, d) in self.at.iter_mut().zip(step) { *a = (*a + d).fract(); }
            let [a, b] = self.at;
            let saw = 2.0 * a - 1.0 - round(a, step[0]);
            let square = if b < 0.5 { 1.0 } else { -1.0 } + round(b, step[1]) - round((b + 0.5).fract(), step[1]);
            let mut x = ((saw + square) * 0.42 * 2.6).tanh();
            for h in &mut self.high { x -= h.run(x); }
            x += 1.82 * self.body.run(x);
            let x = self.air.run(x) * self.now[0];
            o[0] += (x * (1.0 - self.now[1].max(0.0) * 0.7)) as f32;
            o[1] += (x * (1.0 + self.now[1].min(0.0) * 0.7)) as f32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes what the engine of `synth-check.mjs` should sound like; that script compares it with the browser's own code
    #[test]
    #[ignore = "run by windows/tools/synth-check.mjs"]
    fn play_the_script() {
        let dir = std::env::var("SYNTH").expect("folder of synth-check.mjs");
        for (i, line) in std::fs::read_to_string(format!("{dir}/script.txt")).unwrap().lines().enumerate() {
            let mut words = line.split(' ');
            let n: Vec<f64> = words.next().unwrap().split(',').map(|v| v.parse().unwrap()).collect();
            let mut s = CarSynth::new(Voice { cylinders: n[0] as usize, two_stroke: n[1] == 2.0, tone: n[2], rough: n[3], horn: [n[4], n[5]], whine: n[6], diesel: n[7], turbo: n[8], burble: n[9], top: n[10] }, 12345);
            let (mut p, mut out) = (Params::default(), Vec::new());
            for part in words {
                let (blocks, sets) = part.split_once(':').unwrap();
                for w in sets.split(';') { let (k, v) = w.split_once('=').unwrap(); p.set(k, v.parse().unwrap()); }
                for _ in 0..blocks.parse::<usize>().unwrap() { let mut o = [[0.0; 2]; BLOCK]; s.render(&p, &mut o); out.extend(o.iter().flatten().flat_map(|v| (*v as f32).to_le_bytes())); }
            }
            std::fs::write(format!("{dir}/{i}.f32"), out).unwrap();
        }
    }

    #[test]
    fn engine_is_heard_and_stays_whole() {
        for voice in [PLAIN, Voice { cylinders: 8, burble: 1.0, turbo: 0.6, ..PLAIN }, Voice { cylinders: 6, diesel: 1.0, turbo: 1.0, ..PLAIN }, Voice { cylinders: 2, two_stroke: true, ..PLAIN }] {
            let mut c = CarSynth::new(voice, 1);
            let mut run = |p: Params| { let (mut sum, mut top) = (0.0f64, 0.0f64); for _ in 0..600 { let mut o = [[0.0; 2]; BLOCK]; c.render(&p, &mut o); for v in o { assert!(v[0].is_finite()); sum += v[0] * v[0]; top = top.max(v[0].abs()); } } ((sum / (600 * BLOCK) as f64).sqrt(), top) };
            let idle = Params { rpm: 780.0, load: 0.1, on: 1.0, roll: 1.0, wind: 1.0, ..Params::default() };
            let (quiet, _) = run(idle);
            let (loud, top) = run(Params { rpm: 5200.0, load: 1.0, throttle: 1.0, speed: 25.0, skid_f: 0.8, skid_r: 0.8, horn: 1.0, ..idle });
            assert!(quiet > 0.01 && loud > quiet * 1.2 && top < 4.0, "{voice:?} {quiet} {loud} {top}");
        }
    }

    #[test]
    #[ignore = "a measurement"]
    fn cost() {
        for (n, voice) in [("4", PLAIN), ("12 turbo", Voice { cylinders: 12, turbo: 1.0, ..PLAIN }), ("6 diesel", Voice { cylinders: 6, diesel: 1.0, turbo: 1.0, ..PLAIN })] {
            let (mut c, t) = (CarSynth::new(voice, 1), std::time::Instant::now());
            for _ in 0..3750 { c.render(&Params { rpm: 5000.0, load: 1.0, throttle: 1.0, on: 1.0, speed: 30.0, roll: 1.0, wind: 1.0, ..Params::default() }, &mut [[0.0; 2]; BLOCK]); }
            println!("{n} cylinders: {:.1} % of one thread", t.elapsed().as_secs_f64() * 10.0);
        }
    }

    #[test]
    fn the_siren_goes_up_and_down() {
        for (ambulance, d, low, high) in [(false, 100.0, 600.0, 1470.0), (false, 10.0, 600.0, 1470.0), (true, 100.0, 480.0, 1160.0), (true, 10.0, 480.0, 1160.0)] {
            let mut s = Siren::new(0);
            let (mut f, mut top, mut sum) = ((f64::MAX, 0.0f64), 0.0f32, 0.0f64);
            for i in 0..375 * 6 {
                let mut o = [[0.0; 2]; BLOCK];
                s.add(&Wail { ambulance, d, away: 0.0, gain: 0.3, pan: 0.0 }, &mut o);
                if i > 375 { f = (f.0.min(s.f), f.1.max(s.f)); for v in o { assert!(v[0].is_finite()); top = top.max(v[0].abs()); sum += (v[0] * v[0]) as f64; } }
            }
            println!("{d} m: {:.0} to {:.0} Hz, peak {top:.2}, mean {:.3}", f.0, f.1, (sum / (375 * 5 * BLOCK) as f64).sqrt());
            assert!(f.0 > low && f.1 < high && f.1 > f.0 * 1.4 && top < 1.2 && top > 0.1);
        }
    }
}
