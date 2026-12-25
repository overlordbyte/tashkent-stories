//! The residents: everybody in the streets and behind the wheels is somebody, with a name, an age, a character, moods and a memory of the player.
//! The same resident comes back later and remembers what happened. The same people live on the site.

use super::lerp;
use super::net::Rand;
use serde::{Deserialize, Serialize};

pub const COUNT: usize = 180;
const MEN: [&str; 45] = ["Akmal", "Alisher", "Anvar", "Aziz", "Bahodir", "Baxtiyor", "Bekzod", "Botir", "Davron", "Dilshod", "Doniyor", "Elyor", "Farhod", "Farrux", "G‘ayrat", "Hamid", "Hasan", "Husan", "Ibrohim", "Islom", "Jahongir", "Jamshid", "Jasur", "Kamol", "Laziz", "Mansur", "Mirzo", "Murod", "Nodir", "Odil", "Oybek", "Qodir", "Rustam", "Sanjar", "Sardor", "Shavkat", "Sherzod", "Sobir", "Temur", "Ulug‘bek", "Umid", "Xurshid", "Yusuf", "Zafar", "Ziyod"];
const WOMEN: [&str; 30] = ["Aziza", "Barno", "Dildora", "Dilnoza", "Feruza", "Gulnora", "Gulchehra", "Hilola", "Iroda", "Kamola", "Lola", "Madina", "Malika", "Munira", "Nafisa", "Nargiza", "Nigora", "Nilufar", "Oydin", "Ozoda", "Ra’no", "Sabohat", "Saida", "Sevara", "Shahlo", "Umida", "Xurshida", "Yulduz", "Zarina", "Zulfiya"];

/// Each from 0 to 1
#[derive(Clone, Copy, Debug)]
pub struct Traits { pub temper: f32, pub courage: f32, pub patience: f32, pub care: f32, pub hurry: f32, pub kind: f32, pub curious: f32, pub skill: f32 }
/// What somebody remembers of the player
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory { pub grudge: f32, pub like: f32, pub fear: f32, pub hits: u32, pub fights: u32, pub met: u32 }
#[derive(Clone, Copy, Debug, Default)]
pub struct Mood { pub anger: f32, pub fear: f32 }
#[derive(Clone, Debug)]
pub struct Resident { pub id: usize, pub woman: bool, pub age: u32, pub name: &'static str, pub traits: Traits, pub memory: Memory, pub mood: Mood, /// in the streets now
    pub busy: bool, /// how they looked when they were seen last
    pub look: Option<u8>, /// when they last spoke to the player
    pub greeted: f64 }

/// Always the same person for the same number
fn born(id: usize) -> Resident {
    let mut r = Rand::new(((id as u64 * 2_654_435_761 + 17) & 0xffff_ffff) as u32);
    let woman = r.roll() >= 0.58;
    let age = (18.0 + 50.0 * r.roll().powf(1.4)).round() as u32;
    let old = (age - 18) as f32 / 50.0;
    let man = |a: f32, b: f32| if woman { b } else { a };
    let mut mid = |k: f32| ((r.r() + r.r() + r.r()) / 3.0 * 1.5 - 0.25 + k).clamp(0.0, 1.0);
    let traits = Traits { temper: mid(man(0.06, -0.06) - old * 0.12), courage: mid(man(0.08, -0.05)), patience: mid(old * 0.22 - 0.06), care: mid(old * 0.15), hurry: mid(0.08 - old * 0.2), kind: mid(0.08), curious: mid(-old * 0.1), skill: mid(man(0.1, -0.1) - old * 0.25) };
    let names: &[&str] = if woman { &WOMEN } else { &MEN };
    (r.roll(), r.roll()); // face and clothes on the site
    Resident { id, woman, age, name: names[r.below(names.len())], traits, memory: Memory::default(), mood: Mood::default(), busy: false, look: None, greeted: -1e9 }
}

pub struct Folk { pub all: Vec<Resident>, pub rand: Rand, /// something is worth saving
    pub dirty: bool }
impl Folk {
    pub fn new(kept: &[(usize, Memory)], seed: u32) -> Folk {
        let mut all: Vec<Resident> = (1..=COUNT).map(born).collect();
        for (id, m) in kept { if let Some(p) = id.checked_sub(1).and_then(|i| all.get_mut(i)) && [m.grudge, m.like, m.fear].iter().all(|v| (0.0..=1.0).contains(v)) { p.memory = *m; } }
        Folk { all, rand: Rand::new(seed), dirty: false }
    }
    pub fn kept(&self) -> Vec<(usize, Memory)> { self.all.iter().filter(|p| p.memory.hits + p.memory.met > 0).map(|p| (p.id, p.memory)).collect() }
    /// Somebody who is not in the streets right now and who fits that look. Those who know the player turn up more often
    pub fn pick(&mut self, woman: Option<bool>, age: Option<u32>, look: Option<u8>) -> Option<usize> {
        let w: Vec<f32> = self.all.iter().map(|p| {
            if p.busy || woman.is_some_and(|w| w != p.woman) { return 0.0; }
            let near = age.map_or(1.0, |a| (-(p.age.abs_diff(a) as f32) / 6.0).exp() + 1e-4);
            near * (1.0 + 3.0 * (p.memory.grudge + p.memory.like).min(1.0)) * if look.is_some() && p.look == look { 30.0 } else if p.look.is_some() && look.is_some() { 0.1 } else { 1.0 }
        }).collect();
        let mut r = self.rand.r() * w.iter().sum::<f32>();
        let i = w.iter().position(|w| { r -= w; *w > 0.0 && r <= 0.0 }).or_else(|| w.iter().rposition(|w| *w > 0.0))?;
        let p = &mut self.all[i];
        p.busy = true;
        if look.is_some() { p.look = look; }
        p.mood = Mood { anger: p.memory.grudge * 0.25, fear: p.memory.fear * 0.3 };
        Some(i)
    }
    /// Something that the player did to this person, `force` from 0 to 1
    pub fn suffer(&mut self, i: usize, force: f32) {
        let p = &mut self.all[i];
        let (t, m, k) = (p.traits, &mut p.mood, &mut p.memory);
        let up = |v: &mut f32, by: f32| *v = (*v + by).clamp(0.0, 1.0);
        up(&mut m.anger, force * (0.45 + 0.9 * t.temper) * (1.2 - 0.5 * t.patience));
        up(&mut m.fear, force * (1.05 - t.courage) * 0.9);
        up(&mut k.grudge, force * 0.5 * (1.3 - 0.6 * t.kind));
        up(&mut k.fear, force * 0.35 * (1.1 - t.courage));
        up(&mut k.like, -force);
        k.hits += 1;
        self.dirty = true;
    }
    pub fn calm(&mut self, i: usize, dt: f32) {
        let p = &mut self.all[i];
        p.mood.anger = (p.mood.anger - dt * lerp(0.012, 0.045, p.traits.patience)).max(0.0);
        p.mood.fear = (p.mood.fear - dt * lerp(0.02, 0.06, p.traits.courage)).max(0.0);
    }
    /// Old quarrels fade while the game is played: about a tenth in five minutes
    pub fn forget(&mut self, dt: f32) {
        let k = (-dt / 2800.0).exp();
        for m in self.all.iter_mut().map(|p| &mut p.memory) { for v in [&mut m.grudge, &mut m.fear] { *v = if *v < 0.02 { 0.0 } else { *v * k }; } }
    }
}

// ---------- what to do after being wronged

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice { Go, Shout, Fight, Flee, Police }
impl Choice { pub const ALL: [Choice; 5] = [Choice::Go, Choice::Shout, Choice::Fight, Choice::Flee, Choice::Police]; }
/// What the choice looks at: 1, temper, courage, anger, fear, whether the player holds a weapon, how strong the player has been so far
type View = [f32; 7];
#[derive(Clone, Copy, Debug)]
pub struct Decision { pub choice: Choice, view: View }
/// Starts from character and mood; the learned part shifts it by how such choices ended before
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Chooser([View; 5]);
impl Chooser {
    pub fn sound(&self) -> bool { self.0.iter().flatten().all(|v| v.abs() <= 1.5) }
    pub fn choose(&self, p: &Resident, armed: bool, strength: f32, allowed: &[Choice], rand: &mut Rand) -> Decision {
        let (t, m, gun) = (&p.traits, &p.mood, armed as u8 as f32);
        let view = [1.0, t.temper, t.courage, m.anger, m.fear, gun, strength];
        let w: Vec<f32> = allowed.iter().map(|c| {
            let base = match c {
                Choice::Go => 0.55 + 0.9 * t.patience + 0.5 * t.hurry - 1.9 * m.anger,
                Choice::Shout => 0.35 + 1.2 * m.anger + 0.5 * t.temper - 0.7 * m.fear,
                Choice::Fight => -0.95 + 2.1 * m.anger + 1.1 * t.temper + 0.9 * t.courage - 1.6 * m.fear - 1.7 * gun - if p.woman { 0.7 } else { 0.0 } - if p.age > 55 { 0.6 } else { 0.0 },
                Choice::Flee => -1.0 + 2.5 * m.fear + 1.4 * gun - 0.8 * t.courage,
                Choice::Police => -0.7 + 1.3 * t.care + 0.7 * m.anger - 0.5 * t.temper,
            };
            ((base + self.0[*c as usize].iter().zip(&view).map(|(w, v)| w * v).sum::<f32>()) / 0.3).exp()
        }).collect();
        let mut r = rand.r() * w.iter().sum::<f32>();
        Decision { choice: allowed[w.iter().position(|w| { r -= w; r <= 0.0 }).unwrap_or(allowed.len() - 1)], view }
    }
    /// How it ended for this person, from -1 terrible to 1 good
    pub fn learn(&mut self, d: &Decision, reward: f32) {
        let w = &mut self.0[d.choice as usize];
        let guess: f32 = w.iter().zip(&d.view).map(|(w, v)| w * v).sum();
        let e = 0.25 * (reward.clamp(-1.5, 1.0) - guess) / d.view.iter().map(|v| v * v).sum::<f32>();
        for (w, v) in w.iter_mut().zip(&d.view) { *w = (*w + e * v).clamp(-1.5, 1.5); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn residents_differ_and_stay_the_same() {
        let (a, b) = (Folk::new(&[], 1), Folk::new(&[], 2));
        for (p, q) in a.all.iter().zip(&b.all) { assert_eq!((p.name, p.age, p.woman), (q.name, q.age, q.woman)); }
        let men = a.all.iter().filter(|p| !p.woman).count();
        println!("{men} men; the first: {} {}, {} {}, {} {}", a.all[0].name, a.all[0].age, a.all[1].name, a.all[1].age, a.all[2].name, a.all[2].age);
        assert!((80..130).contains(&men));
        let hot = a.all.iter().filter(|p| p.traits.temper > 0.7).count();
        assert!((10..100).contains(&hot));
    }
    #[test]
    fn whoever_was_hurt_comes_back_and_remembers() {
        let mut f = Folk::new(&[], 3);
        let i = f.pick(Some(false), Some(30), Some(7)).unwrap();
        f.suffer(i, 0.8);
        f.all[i].busy = false;
        let grudge = f.all[i].memory.grudge;
        assert!(grudge > 0.2);
        let again = Folk::new(&f.kept(), 4);
        assert_eq!(again.all[i].memory, f.all[i].memory);
        let back = (0..100).filter(|_| { let k = f.pick(Some(false), Some(30), Some(7)).unwrap(); f.all[k].busy = false; f.all[k].look = (k == i).then_some(7); k == i }).count();
        assert!(back > 40, "{back}");
        f.forget(3600.0);
        assert!(f.all[i].memory.grudge < grudge);
    }
    #[test]
    fn choices_follow_character_and_learn_from_how_they_end() {
        let mut f = Folk::new(&[], 5);
        let mut c = Chooser::default();
        let (hot, mild) = { let by = |g: &dyn Fn(&Resident) -> f32| f.all.iter().max_by(|a, b| g(a).total_cmp(&g(b))).unwrap().id - 1; (by(&|p| p.traits.temper + p.traits.courage), by(&|p| p.traits.patience - p.traits.temper)) };
        for i in [hot, mild] { f.suffer(i, 0.7); }
        let fights = |c: &Chooser, i: usize, armed: bool| { let mut r = Rand::new(1); (0..500).filter(|_| c.choose(&f.all[i], armed, 1.0, &Choice::ALL, &mut r).choice == Choice::Fight).count() };
        let (a, b, gun) = (fights(&c, hot, false), fights(&c, mild, false), fights(&c, hot, true));
        assert!(a > b + 100 && gun < a, "{a} {b} {gun}");
        let mut r = Rand::new(2);
        for _ in 0..40 { let d = c.choose(&f.all[hot], false, 1.0, &[Choice::Fight], &mut r); c.learn(&d, -1.0); }
        let after = fights(&c, hot, false);
        println!("fights: hot head {a}, mild one {b}, against a gun {gun}, after 40 lost fights {after} of 500");
        assert!(after < a * 2 / 3 && c.sound());
    }
}
