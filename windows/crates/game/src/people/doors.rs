//! How the door of a car moves. A hand leads it open and shut on the curves below; a door that was let go swings by itself.
//! The latch gives first, then the weight of the door comes along and the strap stops it. Shutting begins slowly and ends fast, in the lock.

/// 0 shut to 1 open; `t`: 0 to 1, from the hand at the handle until the door stands
pub fn open(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let latch = 0.035 * (t / 0.12).min(1.0);
    let u = ((t - 0.10) / 0.90).max(0.0);
    let swing = if u < 0.45 { 2.6 * u * u } else { 1.0 - 0.4735 * ((1.0 - u) / 0.55).powf(2.717) }; // gathers speed, then runs into the strap
    latch + (1.0 - latch) * swing
}
/// 1 open to 0 shut: pulled along, faster and faster, and stopped by the lock
pub fn shut(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); 1.0 - t * t * (0.55 + 0.45 * t) }

/// Turns a door that nobody holds any more: radians for the whole way are not needed, everything is in shares of it
const PUSH: f32 = 15.0;

/// The door that is seen: `at` is where it stands, `speed` is not 0 while it swings by itself, `to` is where the hand has it
pub fn follow(at: &mut f32, speed: &mut f32, to: f32, dt: f32) {
    let way = to - *at;
    if way.abs() > 0.3 || *speed != 0.0 && way * *speed > 0.0 { // let go, or thrown
        *speed += PUSH * way.signum() * dt;
        let next = *at + *speed * dt;
        if (to - next) * way <= 0.0 { (*at, *speed) = (to, 0.0); } else { *at = next; }
    } else {
        *speed = 0.0;
        *at += way * (dt * 45.0).min(1.0);
        if way.abs() < 0.002 { *at = to; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doors_have_weight() {
        for f in [open, |t| 1.0 - shut(t)] {
            assert!(f(0.0).abs() < 1e-3 && (f(1.0) - 1.0).abs() < 1e-3);
            for i in 0..200 { let (a, b) = (f(i as f32 / 200.0), f((i + 1) as f32 / 200.0)); assert!(b >= a && b - a < 0.02, "a jump at {i}: {a} {b}"); }
        }
        let speed = |t: f32| (shut(t) - shut(t + 0.01)) / 0.01;
        assert!(speed(0.98) > 3.0 * speed(0.1), "it is fastest in the lock");
        // let go wide open: it swings shut by itself, not at once and not for ever, and does not come back
        for fps in [20.0, 60.0, 144.0] {
            let (mut at, mut speed, mut t) = (1.0, 0.0, 0.0);
            while at > 0.0 { follow(&mut at, &mut speed, 0.0, 1.0 / fps); t += 1.0 / fps; assert!(t < 1.0 && at >= 0.0); }
            assert!((0.25..0.5).contains(&t) && speed == 0.0, "{fps}: {t}");
        }
        // in a hand it is never far behind
        let (mut at, mut speed) = (0.0, 0.0);
        for i in 0..=17 { let to = open(i as f32 / 17.0); follow(&mut at, &mut speed, to, 1.0 / 60.0); assert!((to - at).abs() < 0.12, "{i}: {to} {at}"); }
    }
}
