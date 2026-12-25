//! Matches with friends: which games there are, and how one of them stands. The player who opened the game over the network is the referee: only their game
//! changes a `Match`, and everybody else is told the whole of it a few times a second (net.rs), so that nothing is lost for long.

/// Something to choose before the start: its name, the values with what they are called, and which of them is taken at first
pub struct Choice { pub label: &'static str, pub values: &'static [(i32, &'static str)], pub first: u8 }
/// What the city does meanwhile
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rules { pub traffic: bool, pub people: bool, /// players can hurt each other
    pub fight: bool }
pub struct Kind {
    pub id: &'static str, pub title: &'static str, pub about: &'static str, pub min: usize, pub max: usize,
    /// Names of the two sides, or none
    pub teams: Option<[&'static str; 2]>, /// the choice that says how many friends make a squad
    pub squad: Option<usize>, pub rules: Rules, pub choices: &'static [Choice],
}

pub const RACE: u8 = 0;
pub const SAFE: u8 = 1;
pub const LAST: u8 = 2;
/// In the order of the numbers above; the words are those of the browser game
pub const KINDS: [Kind; 3] = [
    Kind { id: "poyga", title: "Poyga", about: "Shahar ko‘chalarida poyga. Yolg‘iz bo‘lsangiz, raqiblar bilan", min: 1, max: 8, teams: None, squad: None, rules: Rules { traffic: false, people: false, fight: false }, choices: &[
        Choice { label: "Trassa", values: &[(0, "Oybek halqasi, 2,9 km"), (1, "Mirobod, 4,7 km"), (2, "Eski shahar, 5,0 km"), (3, "Navoiy, 4,8 km"), (4, "Chilonzor, 6,3 km"), (5, "Yunusobod, 5,6 km"), (6, "Mirzo Ulug‘bek, 8,8 km"), (7, "Stadiondan minoragacha, 11,2 km")], first: 0 },
        Choice { label: "Davralar", values: &[(0, "Trassaga mos"), (1, "1"), (2, "2"), (3, "3"), (5, "5")], first: 0 },
        Choice { label: "Mashinalar", values: &[(0, "Istalgan"), (1, "Superkarlar"), (2, "Sport mashinalar"), (3, "Oddiy mashinalar"), (4, "Jip va pikaplar"), (5, "Avtobus va yuk"), (6, "Mototsikllar")], first: 0 },
        Choice { label: "Nitro", values: &[(1, "Bor"), (0, "Yo‘q")], first: 0 },
        Choice { label: "Raqiblar (yolg‘iz)", values: &[(0, "0"), (1, "1"), (2, "2"), (3, "3")], first: 3 }] },
    Kind { id: "seyf", title: "Seyf", about: "Ikki jamoa: qaroqchilar seyfni portlatadi, qo‘riqchilar to‘xtatadi", min: 2, max: 16, teams: Some(["Lochinlar", "Qoplonlar"]), squad: None, rules: Rules { traffic: false, people: false, fight: true }, choices: &[
        Choice { label: "Maydon", values: &[(0, "Eski shahar"), (1, "Mirobod hovlilari"), (2, "Yunusobod mavzesi")], first: 0 },
        Choice { label: "G‘alabagacha", values: &[(3, "3 raund"), (5, "5 raund"), (7, "7 raund"), (10, "10 raund")], first: 1 }] },
    Kind { id: "oxirgi", title: "Oxirgi qahramon", about: "Parashyutda tushing, qurol toping, oxirigacha tirik qoling", min: 2, max: 16, teams: None, squad: Some(1), rules: Rules { traffic: false, people: false, fight: true }, choices: &[
        Choice { label: "Hudud", values: &[(0, "Eski shahar"), (1, "Yunusobod")], first: 0 }, Choice { label: "Tarkib", values: &[(1, "Yakka"), (2, "Juftlik"), (4, "To‘rtlik")], first: 1 },
        Choice { label: "Hudud torayishi", values: &[(6, "Tez"), (10, "Oddiy")], first: 1 }] },
];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Phase { /// the friends are asked whether they take part
    #[default] Ask, /// everybody gets to their place
    Load, Play, /// the result is shown
    End }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Reply { #[default] Asked, Yes, /// on their place, may begin
    Ready, /// went away after the match had begun; the place in the list stays
    Gone }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Member { pub id: u8, pub name: String, pub team: u8, pub score: i32, pub reply: Reply }
/// A line of the result: who, what is written beside the name, and what they earned
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Row { pub id: u8, pub text: String, pub pay: u32 }

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Match {
    /// Another one for each match, never 0
    pub game: u32, pub mode: u8, pub phase: Phase, /// by the common clock, seconds: when this phase began, and when the match itself begins
    pub since: f64, pub start: f64, pub seed: u32, /// places in the lists of `Kind::choices`
    pub choices: Vec<u8>, pub members: Vec<Member>, /// whatever the mode wants everybody to know; at most `MOST_DATA` numbers
    pub data: Vec<f32>, pub title: String, pub rows: Vec<Row>,
}
pub const MOST_DATA: usize = 700;
/// The most that one match can bring somebody
pub const MOST_PAY: u32 = 100_000;
/// Seconds that friends have for saying yes, that everybody has for getting ready, from then to the start, and that the result is shown
pub const ASK: f64 = 20.0;
pub const LOAD: f64 = 20.0;
pub const COUNT: f64 = 4.0;
pub const SHOW: f64 = 12.0;

impl Match {
    pub fn kind(&self) -> &'static Kind { &KINDS[self.mode as usize] }
    /// The value of a choice
    pub fn choice(&self, n: usize) -> i32 { let c = &self.kind().choices[n]; c.values[*self.choices.get(n).unwrap_or(&c.first) as usize % c.values.len()].0 }
    pub fn member(&self, id: u8) -> Option<&Member> { self.members.iter().find(|m| m.id == id) }
    pub fn member_mut(&mut self, id: u8) -> Option<&mut Member> { self.members.iter_mut().find(|m| m.id == id) }
    /// Somebody's place in the list, the same in every game
    pub fn order(&self, id: u8) -> usize { self.members.iter().position(|m| m.id == id).unwrap_or(0) }
    pub fn name(&self, id: u8) -> &str { self.member(id).map_or("O‘yinchi", |m| &m.name) }
    pub fn team(&self, id: u8) -> u8 { self.member(id).map_or(0, |m| m.team) }
    pub fn plays(&self, id: u8) -> bool { self.member(id).is_some_and(|m| m.reply != Reply::Gone) }
    /// Those who are still there
    pub fn present(&self) -> impl Iterator<Item = &Member> { self.members.iter().filter(|m| m.reply != Reply::Gone) }
    /// Seconds that everybody has for getting ready; before a race a car is chosen as well
    pub fn load_time(&self) -> f64 { if self.mode == RACE { 35.0 } else { LOAD } }
    /// Friends of the same side
    pub fn mates(&self, a: u8, b: u8) -> bool { a == b || (self.kind().teams.is_some() || self.kind().squad.is_some()) && self.member(a).zip(self.member(b)).is_some_and(|(a, b)| a.team == b.team) }

    /// Whoever takes part gets a side: both as many as the other, or full squads one after the other
    pub fn sides(&mut self) {
        let size = self.kind().squad.map(|n| self.choice(n).max(1) as usize);
        let two = self.kind().teams.is_some();
        for (i, m) in self.members.iter_mut().enumerate() { m.team = match size { Some(n) => (i / n) as u8, None if two => (i % 2) as u8, None => 0 }; }
    }

    pub fn write(&self) -> Vec<u8> {
        let mut o = Vec::with_capacity(400);
        let text = |o: &mut Vec<u8>, s: &str| { let mut n = s.len().min(200); while !s.is_char_boundary(n) { n -= 1; } o.push(n as u8); o.extend(&s.as_bytes()[..n]); };
        o.extend(self.game.to_le_bytes());
        o.extend([self.mode, self.phase as u8]);
        for t in [self.since, self.start] { o.extend(t.to_le_bytes()); }
        o.extend(self.seed.to_le_bytes());
        o.push(self.choices.len() as u8);
        o.extend(&self.choices);
        o.push(self.members.len() as u8);
        for m in &self.members { o.extend([m.id, m.team, m.reply as u8]); o.extend(m.score.to_le_bytes()); text(&mut o, &m.name); }
        let data = &self.data[..self.data.len().min(MOST_DATA)];
        o.extend((data.len() as u16).to_le_bytes());
        for v in data { o.extend(v.to_le_bytes()); }
        text(&mut o, &self.title);
        o.push(self.rows.len() as u8);
        for r in &self.rows { o.push(r.id); o.extend(r.pay.to_le_bytes()); text(&mut o, &r.text); }
        o
    }
    pub fn read(b: &[u8]) -> Option<Match> {
        struct In<'a>(&'a [u8]);
        impl<'a> In<'a> {
            fn take(&mut self, n: usize) -> Option<&'a [u8]> { if self.0.len() < n { return None; } let (a, b) = self.0.split_at(n); self.0 = b; Some(a) }
            fn array<const N: usize>(&mut self) -> Option<[u8; N]> { self.take(N)?.try_into().ok() }
            fn u8(&mut self) -> Option<u8> { Some(self.array::<1>()?[0]) }
            fn u32(&mut self) -> Option<u32> { Some(u32::from_le_bytes(self.array()?)) }
            fn time(&mut self) -> Option<f64> { Some(f64::from_le_bytes(self.array()?)).filter(|t| t.is_finite()) }
            fn text(&mut self) -> Option<String> { let n = self.u8()? as usize; Some(std::str::from_utf8(self.take(n)?).ok()?.chars().filter(|c| !c.is_control()).collect()) }
        }
        let mut i = In(b);
        let (game, mode, phase) = (i.u32()?, i.u8()?, i.u8()?);
        if mode as usize >= KINDS.len() { return None; }
        let phase = *[Phase::Ask, Phase::Load, Phase::Play, Phase::End].get(phase as usize)?;
        let (since, start, seed, n) = (i.time()?, i.time()?, i.u32()?, i.u8()? as usize);
        let choices = i.take(n)?.to_vec();
        let n = i.u8()? as usize;
        let members = (0..n).map(|_| Some(Member { id: i.u8()?, team: i.u8()?, reply: *[Reply::Asked, Reply::Yes, Reply::Ready, Reply::Gone].get(i.u8()? as usize)?, score: i.u32()? as i32, name: i.text()? })).collect::<Option<_>>()?;
        let n = u16::from_le_bytes(i.array()?) as usize;
        if n > MOST_DATA { return None; }
        let data = (0..n).map(|_| Some(f32::from_le_bytes(i.array()?)).filter(|v| v.is_finite())).collect::<Option<_>>()?;
        let title = i.text()?;
        let n = i.u8()? as usize;
        let rows = (0..n).map(|_| Some(Row { id: i.u8()?, pay: i.u32()?.min(MOST_PAY), text: i.text()? })).collect::<Option<_>>()?;
        Some(Match { game, mode, phase, since, start, seed, choices, members, data, title, rows })
    }
}

/// The same row of numbers in every game for the same seed
#[derive(Clone, Copy, Debug)]
pub struct Dice(pub u32);
impl Dice {
    /// 0 to 1
    pub fn roll(&mut self) -> f64 { self.0 = self.0.wrapping_add(0x6d2b79f5); let mut t = self.0; t = (t ^ t >> 15).wrapping_mul(t | 1); t ^= t.wrapping_add((t ^ t >> 7).wrapping_mul(t | 61)); (t ^ t >> 14) as f64 / 4294967296.0 }
    pub fn between(&mut self, a: f64, b: f64) -> f64 { a + (b - a) * self.roll() }
    pub fn below(&mut self, n: usize) -> usize { (self.roll() * n as f64) as usize }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn full(mode: u8, players: usize) -> Match {
        let mut m = Match { game: 7, mode, phase: Phase::Play, since: 12.5, start: 16.5, seed: 99, choices: KINDS[mode as usize].choices.iter().map(|c| c.first).collect(), data: vec![1.5; MOST_DATA], title: "Durang".into(), ..Default::default() };
        m.members = (0..players).map(|i| Member { id: i as u8, name: "O‘yinchi nomi uzun".into(), score: -3, reply: Reply::Ready, team: 0 }).collect();
        m.rows = (0..players).map(|i| Row { id: i as u8, text: "3:41, 2-o‘rin".into(), pay: 5000 }).collect();
        m
    }
    #[test]
    fn a_match_travels_whole() {
        for mode in 0..KINDS.len() as u8 {
            let mut m = full(mode, 16);
            m.sides();
            let b = m.write();
            assert!(b.len() <= crate::net::MOST_GAME, "{} bytes", b.len());
            assert_eq!(Match::read(&b), Some(m));
            for n in 0..b.len() { assert!(Match::read(&b[..n]).is_none()); }
        }
    }
    #[test]
    fn sides_are_fair() {
        let mut m = full(SAFE, 7);
        m.sides();
        assert_eq!(m.members.iter().filter(|m| m.team == 0).count(), 4);
        assert!(m.mates(0, 2) && !m.mates(0, 1));
        let mut m = full(LAST, 7);
        m.sides();
        assert_eq!(m.members.iter().map(|m| m.team).collect::<Vec<_>>(), [0, 0, 1, 1, 2, 2, 3]);
        assert!(!full(RACE, 3).mates(0, 1));
    }
    #[test]
    fn choices_can_be_made() {
        for (i, k) in KINDS.iter().enumerate() { let m = full(i as u8, 1); for (n, c) in k.choices.iter().enumerate() { assert_eq!(m.choice(n), c.values[c.first as usize].0, "{} {}", k.id, c.label); } assert!(k.min <= k.max && k.max <= crate::net::MAX_PLAYERS); }
        let mut d = Dice(5);
        assert!((0..1000).all(|_| (0.0..1.0).contains(&d.roll())));
    }
}
