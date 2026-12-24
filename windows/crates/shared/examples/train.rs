//! Trains the three networks further, or from nothing: cargo run --release -p shared --example train -- walker 400 [fresh] writes them into src/minds/brains.json
use shared::minds::gyms::{Actor, Score, Skill, test};
use shared::minds::net::{Learner, Rand, count};
use shared::minds::school::Brains;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let skill = Skill::ALL.into_iter().find(|s| format!("{s:?}").to_lowercase() == args[0]).expect("walker, driver or fighter");
    let rounds: u32 = args[1].parse().unwrap();
    let fresh = args.get(2).is_some_and(|a| a == "fresh");
    let brains = Brains::default();
    let mut r = Rand::new(977);
    let start: Vec<f32> = if fresh { (0..count(skill.sizes())).map(|_| r.between(-0.6, 0.6)).collect() } else { brains.of(skill).clone() };
    let show = |n: &str, s: Score| println!("{skill:?} {n}: score {:.4}, goes wrong {:.2} %, good {:.3}", s.score, s.fail * 100.0, s.good);
    let check = |a: Actor| test(skill, a, 12000, 4242, &[], 0.0);
    show("rule", check(Actor::Rule));
    let first = check(Actor::Net(&start));
    show("start", first);
    let mut best = (first.score, start.clone());
    let mut l = Learner::new(&start, 0.1, 0.03, 5);
    l.decay = 0.0005;
    for g in 1..=rounds {
        let q = g as f32 / rounds as f32;
        l.sigma = if fresh { 0.12 - 0.08 * q } else { 0.06 - 0.03 * q };
        l.rate = if fresh { 0.05 } else { 0.02 } * (1.0 - 0.85 * q);
        let all = l.ask(48);
        let scores: Vec<f32> = std::thread::scope(|s| {
            let parts: Vec<_> = all.chunks(all.len().div_ceil(4)).map(|c| s.spawn(move || c.iter().map(|w| test(skill, Actor::Net(w), 160, 1000 + g, &[], 0.0).score).collect::<Vec<_>>())).collect();
            parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
        });
        l.tell(&scores);
        if g % 50 == 0 || g == rounds { let s = check(Actor::Net(&l.weights)); show(&g.to_string(), s); if s.score > best.0 { best = (s.score, l.weights.clone()); } }
    }
    // others may be trained at the same time: only this one is replaced
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/minds/brains.json");
    let mut all: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    all[&args[0]] = best.1.iter().map(|v| serde_json::json!((*v as f64 * 1e4).round() / 1e4)).collect();
    std::fs::write(path, serde_json::to_string(&all).unwrap()).unwrap();
}
