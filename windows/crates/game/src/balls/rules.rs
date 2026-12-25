//! How the balls fly and what counts, the same numbers as public/city/balls/rules.js of the browser game.
//! Everything is measured from the middle of the gate, or from the foot of the hoop's post: [side, height, ahead]. Side: to the right of whoever plays; ahead: towards them.

pub const G: f64 = 9.81;
pub const STEP: f64 = 1.0 / 240.0;
pub fn ss(a: f64, b: f64, v: f64) -> f64 { let t = ((v - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn len(v: [f64; 3]) -> f64 { v[0].hypot(v[1]).hypot(v[2]) }
fn sign(v: f64) -> f64 { if v > 0.0 { 1.0 } else if v < 0.0 { -1.0 } else { 0.0 } }

/// Numbers that look like chance but come out the same everywhere
#[derive(Clone, Copy, Debug)]
pub struct Dice(pub u32);
impl Dice { pub fn roll(&mut self) -> f64 { if self.0 == 0 { self.0 = 7; } let n = &mut self.0; *n ^= *n << 13; *n ^= *n >> 17; *n ^= *n << 5; *n as f64 / 4294967296.0 } }
/// The bar fills and empties while the button is held
pub fn power(t: f64, whole: f64) -> f64 { let u = (t / whole) % 2.0; if u < 1.0 { u } else { 2.0 - u } }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State { Fly, Goal, Saved, Hit, Out }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Touch { Post, Net, Save, Ground, Rim, Board, Hit }
#[derive(Clone, Copy, Debug)]
pub struct Ball { pub p: [f64; 3], pub v: [f64; 3], pub t: f64, pub state: State, /// where it lies in the net of the gate, and how deep
    pub net: Option<[f64; 4]>, /// seconds since it went through the ring
    pub through: Option<f64> }

// ---------- penalties
pub const HALF: f64 = 2.5;
pub const HIGH: f64 = 2.2;
pub const DEEP: f64 = 1.1;
pub const POST: f64 = 0.05;
pub const BALL: f64 = 0.11;
pub const MARK: f64 = 9.0;
pub const FILL: f64 = 1.1;
pub const SHOTS: usize = 5;
pub const AIM: [f64; 3] = [3.2, 0.12, 2.9];
/// Above this much power the ball rises over what was aimed at
pub const HOT: f64 = 0.78;

/// Level 0..6: goes up with every round won
#[derive(Clone, Copy, Debug)]
pub struct Keeper { /// seconds before he moves
    pub quick: f64, /// until he is stretched out
    pub dive: f64, /// metres to the side
    pub reach: f64, /// how often he follows the ball instead of his guess
    pub sees: f64, /// how long he gives himself away
    pub lean: f64 }
pub fn keeper(level: u8) -> Keeper { let k = level.min(6) as f64; Keeper { quick: 0.16 - 0.008 * k, dive: 0.5 - 0.02 * k, reach: 2.0 + 0.07 * k, sees: 0.1 + 0.055 * k, lean: 0.62 - 0.06 * k } }

/// The ball leaves the mark. aim: [side, height] in the plane of the gate
pub fn shoot(aim: [f64; 2], p: f64) -> Ball {
    let v = 11.0 + 15.0 * p;
    let t = MARK / v;
    let y = aim[1] + (p - HOT).max(0.0) * 8.0;
    Ball { p: [0.0, BALL, MARK], v: [aim[0] / t, (y - BALL + 0.5 * G * t * (t + STEP)) / t, -v], t: 0.0, state: State::Fly, net: None, through: None }
}
/// What the keeper does with it: a side to go to, -1, 0 or 1, how high and how far
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guess { pub side: f64, pub high: f64, pub far: f64 }
pub fn guess(level: u8, lean: f64, aim: [f64; 2], dice: &mut Dice) -> Guess {
    let k = keeper(level);
    let side = if dice.roll() < k.sees { if aim[0].abs() < 0.6 { 0.0 } else { sign(aim[0]) } } else { lean };
    if side == 0.0 { Guess { side, high: 1.2, far: 0.0 } } else { Guess { side, high: aim[1].clamp(0.3, 1.9), far: aim[0].abs().max(1.1).min(k.reach) } }
}
/// How far his jump is, 0 to 1
pub fn leap(level: u8, t: f64) -> f64 { let k = keeper(level); ss(0.0, 1.0, (t - k.quick) / k.dive) }
/// From his middle to his hands: two points [side, height]
pub fn body(g: Guess, u: f64) -> [[f64; 2]; 2] { if g.side != 0.0 { [[g.side * g.far * 0.42 * u, 0.95 + (g.high * 0.75 - 0.95) * u], [g.side * g.far * u, 1.25 + (g.high - 1.25) * u]] } else { [[0.0, 0.35], [0.0, 1.65]] } }
const HAND: f64 = 0.3;

impl Ball {
    fn against(&mut self, n: [f64; 3], over: f64, bounce: f64) -> f64 {
        let into = self.v[0] * n[0] + self.v[1] * n[1] + self.v[2] * n[2];
        for i in 0..3 { self.p[i] += n[i] * over; if into < 0.0 { self.v[i] -= (1.0 + bounce) * into * n[i]; } }
        (-into).max(0.0)
    }
    fn ground(&mut self, r: f64) -> f64 {
        if self.p[1] >= r { return 0.0; }
        self.p[1] = r;
        let hit = (-self.v[1]).max(0.0);
        self.v[1] = if hit > 0.6 { hit * 0.55 } else { 0.0 };
        let k = if hit > 0.6 { 0.82 } else { 1.0 - 0.9 * STEP };
        self.v[0] *= k;
        self.v[2] *= k;
        hit
    }
    fn fall(&mut self) { self.t += STEP; self.v[1] -= G * STEP; for i in 0..3 { self.p[i] += self.v[i] * STEP; } }
    pub fn speed(&self) -> f64 { len(self.v) }

    /// One small step of a shot at the gate, and what was hit
    pub fn roll(&mut self, g: Option<Guess>, level: u8) -> Option<Touch> {
        self.fall();
        let mut what = None;
        let inside = self.state == State::Goal;
        let r = BALL + POST;
        if !inside && self.p[2] < 0.35 && self.p[2] > -0.1 && self.state == State::Fly && let Some(g) = g { // the keeper stands a step before the line
            let [m, h] = body(g, leap(level, self.t));
            let (dx, dy) = (h[0] - m[0], h[1] - m[1]);
            let u = (((self.p[0] - m[0]) * dx + (self.p[1] - m[1]) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
            let (x, y) = (self.p[0] - m[0] - dx * u, self.p[1] - m[1] - dy * u);
            let d = x.hypot(y);
            if d < HAND { self.state = State::Saved; what = Some(Touch::Save); self.v = [self.v[0] * 0.2 + x / d.max(1e-9) * 3.2, self.v[1].abs() * 0.3 + 1.6, self.v[2].abs() * 0.24]; }
        }
        if !inside && self.p[2].abs() < r { // posts and the bar are round
            for s in [-HALF - POST, HALF + POST] { let x = self.p[0] - s; let d = x.hypot(self.p[2]); if d < r && self.p[1] < HIGH + POST { self.against([x / d, 0.0, self.p[2] / d], r - d, 0.6); what = Some(Touch::Post); } }
            let y = self.p[1] - HIGH - POST;
            let d = y.hypot(self.p[2]);
            if d < r && self.p[0].abs() < HALF + POST { self.against([0.0, y / d, self.p[2] / d], r - d, 0.6); what = Some(Touch::Post); }
        }
        if self.state == State::Fly && self.p[2] < -BALL { self.state = if self.p[0].abs() < HALF && self.p[1] < HIGH { State::Goal } else { State::Out }; }
        if self.state == State::Fly && (self.t > 2.6 || self.p[2] > MARK + 2.0) { self.state = State::Out; }
        if self.state == State::Goal { // the net gives way and swallows the speed
            let over = [(-self.p[2] - DEEP + BALL).max(0.0), (self.p[0].abs() - HALF + BALL).max(0.0), (self.p[1] - HIGH + BALL).max(0.0)];
            let most = over[0].max(over[1]).max(over[2]);
            if most > 0.0 {
                if self.net.is_none() { what = Some(Touch::Net); }
                self.net = Some([self.p[0], self.p[1], self.p[2], most]);
                for v in &mut self.v { *v *= 1.0 - 9.0 * STEP; }
                self.v[2] += over[0] * 60.0 * STEP;
                self.v[0] -= sign(self.p[0]) * over[1] * 60.0 * STEP;
                self.v[1] -= over[2] * 60.0 * STEP;
            } else if let Some(n) = &mut self.net { n[3] = (n[3] - 0.9 * STEP).max(0.0); }
            if self.p[2] > -BALL && self.v[2] > 0.0 { self.p[2] = -BALL; self.v[2] = 0.0; }
        }
        let hit = self.ground(BALL);
        what.or((hit > 1.2).then_some(Touch::Ground))
    }

    /// One small step of a throw at the hoop
    pub fn drop(&mut self) -> Option<Touch> {
        let was = self.p[1];
        self.fall();
        let mut what = None;
        let p = self.p;
        if p[1] > BOARD_LOW - HBALL && p[1] < BOARD_HIGH + HBALL && p[0].abs() < BOARD_HALF + HBALL { // the nearest point of the board
            let n = [p[0] - p[0].clamp(-BOARD_HALF, BOARD_HALF), p[1] - p[1].clamp(BOARD_LOW, BOARD_HIGH), p[2] - BOARD];
            let d = len(n);
            if d < HBALL && d > 1e-6 && self.against(n.map(|k| k / d), HBALL - d, 0.62) > 0.3 { what = Some(Touch::Board); }
        }
        let p = self.p;
        let (x, z) = (p[0], p[2] - RIM_A);
        let l = x.hypot(z).max(1e-6);
        let n = [x - x / l * RIM, p[1] - RIM_Y, z - z / l * RIM];
        let (d, r) = (len(n), HBALL + TUBE);
        if d < r && d > 1e-6 && self.against(n.map(|k| k / d), r - d, 0.5) > 0.3 { what = Some(Touch::Rim); }
        if self.state == State::Fly && was >= RIM_Y && self.p[1] < RIM_Y && self.p[0].hypot(self.p[2] - RIM_A) < RIM { self.state = State::Hit; self.through = Some(0.0); what = Some(Touch::Hit); }
        if let Some(t) = &mut self.through && self.p[1] > RIM_Y - 0.45 { // the net holds it for a moment
            *t += STEP;
            self.v[0] *= 1.0 - 7.0 * STEP;
            self.v[2] *= 1.0 - 7.0 * STEP;
            self.v[1] *= 1.0 - 3.0 * STEP;
            let o = self.p[0].hypot(self.p[2] - RIM_A);
            if o > 0.1 { self.p[0] *= 0.1 / o; self.p[2] = RIM_A + (self.p[2] - RIM_A) * (0.1 / o); }
        }
        let hit = self.ground(HBALL);
        if hit > 1.2 && what.is_none() { what = Some(Touch::Ground); }
        if self.state == State::Fly && (hit > 0.0 || self.t > 4.0) { self.state = State::Out; }
        what
    }
}
/// The yard boy's own result: more goals than this wins
pub fn record_gate(level: u8) -> u32 { if level < 3 { 2 } else { 3 } }

// ---------- the hoop
pub const RIM_Y: f64 = 3.05;
pub const RIM_A: f64 = 1.4;
pub const RIM: f64 = 0.2286;
pub const TUBE: f64 = 0.011;
pub const BOARD: f64 = 1.02;
pub const BOARD_HALF: f64 = 0.6;
pub const BOARD_LOW: f64 = 2.92;
pub const BOARD_HIGH: f64 = 3.72;
pub const HBALL: f64 = 0.12;
const HAND_HIGH: f64 = 2.15;
pub const HFILL: f64 = 1.5;
/// The bar of a throw fills in so many seconds: quicker with every hit in a row, so the eye has to stay on it
pub fn fills(run: u32) -> f64 { HFILL * (1.0 - 0.07 * run.min(6) as f64) }
pub const MINUTE: f64 = 60.0;
/// Where one throws from: [side, ahead], how steep, points
pub struct From { pub name: &'static str, pub at: [f64; 2], tilt: f64, pub pay: u32 }
pub const FROM: [From; 3] = [From { name: "Yaqin", at: [0.0, 4.0], tilt: 1.02, pay: 1 }, From { name: "O‘rta", at: [-2.9, 5.0], tilt: 0.95, pay: 2 }, From { name: "Uzoq", at: [1.4, 8.1], tilt: 0.9, pay: 3 }];
/// So much power goes through the middle of the ring
pub fn right(n: usize) -> f64 {
    let f = &FROM[n];
    let (d, y, c) = (f.at[0].hypot(f.at[1] - RIM_A) - 0.28, RIM_Y - HAND_HIGH, f.tilt.cos());
    ((G * d * d / (2.0 * c * c * (d * f.tilt.tan() - y))).sqrt() - 4.9) / 4.4
}
/// Whoever is nearly right is helped a little
fn helped(n: usize, p: f64) -> f64 { let d = p - right(n); p - d * 0.5 * (1.0 - ss(0.05, 0.2, d.abs())) }
/// The hands are a little before the body
pub fn toss(n: usize, q: f64) -> Ball {
    let f = &FROM[n];
    let (dx, dz) = (-f.at[0], RIM_A - f.at[1]);
    let (l, v) = (dx.hypot(dz), 4.9 + 4.4 * helped(n, q));
    let h = v * f.tilt.cos();
    Ball { p: [f.at[0] + dx / l * 0.28, HAND_HIGH, f.at[1] + dz / l * 0.28], v: [dx / l * h, v * f.tilt.sin() + 0.5 * G * STEP, dz / l * h], t: 0.0, state: State::Fly, net: None, through: None }
}
/// Points for the hit number `run` in a row: from the third on they count double
pub fn points(n: usize, run: u32) -> u32 { FROM[n].pay * if run >= 3 { 2 } else { 1 } }
pub fn record_hoop(level: u8) -> u32 { 14 + 6 * level.min(6) as u32 }

// ---------- money
pub const STAKES: [u64; 3] = [0, 5_000, 10_000];
pub const DAY: f64 = 2592.0;
pub const MOST: u64 = 50_000;

#[cfg(test)]
mod tests {
    use super::*;

    fn throw(n: usize, p: f64) -> (State, Vec<Touch>, f64) { let mut b = toss(n, p); let mut l = Vec::new(); while b.state == State::Fly { l.extend(b.drop()); } (b.state, l, b.t) }
    fn kick(aim: [f64; 2], p: f64, g: Option<Guess>) -> (Ball, Vec<Touch>) { let mut b = shoot(aim, p); let mut l = Vec::new(); while b.state == State::Fly { l.extend(b.roll(g, 0)); } for _ in 0..240 { l.extend(b.roll(g, 0)); } (b, l) }

    #[test]
    fn throws_fly_as_in_the_browser() {
        for n in 0..3 {
            let r = right(n);
            assert_eq!(throw(n, r).1, [Touch::Hit], "clean from {}", FROM[n].name);
            assert!((-1..=5).all(|k| throw(n, r + k as f64 * 0.006).0 == State::Hit), "a little wrong is still right from {}", FROM[n].name);
            assert!(throw(n, r - 0.16).0 == State::Out && throw(n, (r + 0.3).min(1.0)).0 != State::Fly);
        }
        // the same three numbers are in the test of the browser game (scripts/balls.test.mjs)
        assert!((0..3).all(|n| (right(n) - RIGHT[n]).abs() < 1e-6));
        let b = { let mut b = toss(2, 0.8); for _ in 0..260 { b.drop(); } b };
        assert!(b.p.iter().zip(THROWN).all(|(a, b)| (a - b).abs() < 1e-6), "{:?}", b.p);
    }
    const RIGHT: [f64; 3] = [0.201768981, 0.538637756, 0.844102400];
    const THROWN: [f64; 3] = [0.169612670, 3.621020515, 2.211717780];
    const KICKED: [f64; 3] = [2.033920271, 0.164898634, -0.140460538];
    const PARRIED: [f64; 3] = [4.540241835, 0.390979147, 4.113520000];

    #[test]
    fn shots_go_where_they_are_aimed() {
        let (b, l) = kick([1.5, 1.0], 0.6, None);
        assert!(b.state == State::Goal && l[0] == Touch::Net && b.p[2] < -BALL + 1e-9 && b.p[2] > -DEEP - 0.6, "{b:?} {l:?}");
        assert!(b.p.iter().zip(KICKED).all(|(a, b)| (a - b).abs() < 1e-6), "{:?}", b.p);
        assert_eq!(kick([3.0, 1.0], 0.6, None).0.state, State::Out);
        assert_eq!(kick([1.0, 1.0], 1.0, None).0.state, State::Out, "too much power goes over");
        assert_eq!(kick([2.55, 1.0], 0.6, None).1[0], Touch::Post);
        let g = Guess { side: 1.0, high: 1.0, far: 1.2 };
        let (b, l) = kick([1.2, 1.0], 0.4, Some(g));
        assert!(b.state == State::Saved && l[0] == Touch::Save);
        assert!(b.p.iter().zip(PARRIED).all(|(a, b)| (a - b).abs() < 1e-6), "{:?}", b.p);
        assert_eq!(kick([-1.2, 1.0], 0.4, Some(g)).0.state, State::Goal, "the other side is free");
    }
    #[test]
    fn the_keeper_gets_better() {
        let goals = |level: u8| { let mut n = 0; for s in 1..=300u32 { let mut d = Dice(s * 7919); let lean = (s % 3) as f64 - 1.0; let aim = [[-1.9, 0.5], [1.7, 1.4], [0.9, 0.3]][s as usize % 3]; let aim = if s % 2 == 0 { aim } else { [-aim[0], aim[1]] }; let g = guess(level, lean, aim, &mut d); let mut b = shoot(aim, 0.6); while b.state == State::Fly { b.roll(Some(g), level); } n += (b.state == State::Goal) as u32; } n };
        let (a, b, c) = (goals(0), goals(3), goals(6));
        assert!(a > b && b > c && c > 90, "{a} {b} {c}");
    }
    #[test]
    fn hits_in_a_row_count_double() { assert_eq!([points(2, 1), points(2, 2), points(2, 3), points(0, 9)], [3, 3, 6, 2]); assert_eq!([power(0.55, 1.1), power(1.65, 1.1)].map(|p| (p * 100.0).round()), [50.0, 50.0]); }
}
