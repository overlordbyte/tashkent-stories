//! What is sold in the places and for how much, and what the player has: clothes, food in the bag, homes, businesses. All of it is the one field `shops` of the saved game.

use super::spots::{ALL, Kind};
use crate::missions::save::Save;
use crate::people::attire::{Attire, Rgb};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// ---------- clothes and the barber

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot { Hat, Glasses, Bag, Shirt, Trousers, Shoes, Hair, Beard }
use Slot::*;
/// The first six are sold as things and stay, the last two are the barber's work and are paid each time
pub const CLOTHES: [Slot; 6] = [Hat, Glasses, Bag, Shirt, Trousers, Shoes];
pub const BARBER: [Slot; 2] = [Hair, Beard];
/// `about`: a word of the seller
#[derive(Clone, Copy)]
pub struct Thing { pub name: &'static str, pub about: &'static str, pub price: u64, pub colour: Option<Rgb> }
const fn thing(name: &'static str, price: u64, about: &'static str) -> Thing { Thing { name, about, price, colour: None } }
const fn dye(name: &'static str, price: u64, c: Rgb) -> Thing { Thing { name, about: "", price, colour: Some(c) } }
const OWN: Thing = thing("O‘zimniki", 0, "");
/// The place in these lists is the number in `Attire`
const HATS: [Thing; 10] = [OWN, thing("Boshyalang", 0, "Shamol bepul"), thing("Chust do‘ppisi", 45_000, "To‘yga ham, qarz so‘rashga ham yaraydi"), thing("Andijon do‘ppisi", 55_000, "Qalampir gulli, lekin achchiq emas"), thing("Iroqi do‘ppi", 70_000, "Qo‘lda tikilgan, kimning qo‘li sir"),
    thing("Kepka", 60_000, "Teskari kiyish alohida pul emas"), thing("To‘qilgan shapka", 45_000, "Buvim to‘qigan, ellik dona"), thing("Quloqchin", 150_000, "Qaynona gapini eshittirmaydi"), thing("Mo‘ynali telpak", 180_000, "Ichida bosh bo‘lsa, yana issiqroq"), thing("Somon shlyapa", 75_000, "Echkidan ehtiyot qiling")];
const GLASSES: [Thing; 5] = [OWN, thing("Qora ko‘zoynak", 60_000, "Qarz egasi tanimaydi"), thing("Uchuvchi ko‘zoynagi", 120_000, "Samolyot alohida sotiladi"), thing("Dumaloq ko‘zoynak", 90_000, "Kitob o‘qigandek ko‘rinasiz"), thing("Qizil gardishli", 75_000, "Uyda yo‘qolsa, darrov topiladi")];
const BAGS: [Thing; 3] = [OWN, thing("Yelka sumka", 140_000, "O‘n kilo semichka sig‘adi"), thing("Katak bozor sumkasi", 90_000, "Yirtilmaydi, uyalmaydi")];
const fn cloth(p: u64) -> [Thing; 11] {
    [OWN, dye("Oq", p, [0xe8, 0xe6, 0xe0]), dye("Qora", p, [0x18, 0x19, 0x1c]), dye("Kulrang", p, [0x6d, 0x70, 0x76]), dye("Qizil", p, [0xb0, 0x1c, 0x22]), dye("Olcha", p, [0x5e, 0x14, 0x24]), dye("Yashil", p, [0x2a, 0x70, 0x40]), dye("Havorang", p, [0x5b, 0x9b, 0xcf]), dye("To‘q ko‘k", p, [0x1a, 0x2c, 0x5a]), dye("Sariq", p, [0xe0, 0xae, 0x24]), dye("Jigarrang", p, [0x5c, 0x3b, 0x24])]
}
const SHIRTS: [Thing; 11] = cloth(40_000);
const TROUSERS: [Thing; 11] = cloth(45_000);
const SHOES: [Thing; 11] = cloth(60_000);
const HAIRS: [Thing; 8] = [OWN, dye("Qora", 35_000, [0x16, 0x13, 0x12]), dye("Jigarrang", 35_000, [0x4c, 0x2e, 0x1b]), dye("Malla", 35_000, [0x8f, 0x4a, 0x22]), dye("Tilla", 35_000, [0xc2, 0x98, 0x54]), dye("Kumush", 35_000, [0xb4, 0xb4, 0xb2]), dye("Ko‘k", 45_000, [0x26, 0x5c, 0xb0]), dye("Pushti", 45_000, [0xc8, 0x4c, 0x86])];
const BEARDS: [Thing; 5] = [OWN, thing("Mo‘ylov", 25_000, "Amakingizga o‘xshab qolasiz"), thing("Echki soqol", 25_000, "Echkidan ruxsat olingan"), thing("To‘liq soqol", 30_000, "Non ushog‘i uchun joy bor"), thing("Uch kunlik soqol", 20_000, "Uch kun kutish shart emas")];

impl Slot {
    pub fn name(self) -> &'static str { ["Bosh kiyim", "Ko‘zoynak", "Sumka", "Ko‘ylak rangi", "Shim rangi", "Poyabzal rangi", "Soch rangi", "Soqol va mo‘ylov"][self as usize] }
    pub fn things(self) -> &'static [Thing] { match self { Hat => &HATS, Glasses => &GLASSES, Bag => &BAGS, Shirt => &SHIRTS, Trousers => &TROUSERS, Shoes => &SHOES, Hair => &HAIRS, Beard => &BEARDS } }
    /// Can somebody with this look have that: what `attire::suits` says
    pub fn suits(self, [head, beard]: [bool; 2]) -> bool { match self { Hat | Hair => head, Beard => beard, _ => true } }
    pub fn get(self, a: &Attire) -> usize {
        let of = |c: Option<Rgb>| c.and_then(|c| self.things().iter().position(|t| t.colour == Some(c))).unwrap_or(0);
        match self { Hat => a.hat as usize, Glasses => a.glasses as usize, Bag => a.bag as usize, Beard => a.beard as usize, Shirt => of(a.shirt), Trousers => of(a.trousers), Shoes => of(a.shoes), Hair => of(a.hair) }
    }
    pub fn set(self, a: &mut Attire, i: usize) {
        let c = self.things()[i].colour;
        match self { Hat => a.hat = i as u8, Glasses => a.glasses = i as u8, Bag => a.bag = i as u8, Beard => a.beard = i as u8, Shirt => a.shirt = c, Trousers => a.trousers = c, Shoes => a.shoes = c, Hair => a.hair = c }
    }
    fn id(self, i: usize) -> String { format!("{}-{i}", format!("{self:?}").to_lowercase()) }
}

// ---------- food

/// `good`: how much health it brings; `line`: what the seller says
pub struct Dish { pub name: &'static str, pub about: &'static str, pub price: u64, pub good: f32, pub line: &'static str }
/// The stall with the same number makes it best, and a fifth cheaper
pub const MENU: [Dish; 5] = [
    Dish { name: "Somsa", about: "Bir cheti kuygan, u bepul", price: 9_000, good: 20.0, line: "Ehtiyot bo‘ling, issiq! Kuyib qolgani tekin, kuygan til uchun javob bermaymiz." },
    Dish { name: "Osh", about: "Bir kosa, go‘shti bilan", price: 35_000, good: 100.0, line: "Go‘shti qani deysizmi? Guruchning tagida, uyalib yotibdi." },
    Dish { name: "Lag‘mon", about: "Uzunligi bir metr", price: 28_000, good: 45.0, line: "Bitta xamirdan. Oxirini topsangiz, xabar bering." },
    Dish { name: "Ko‘k choy", about: "Bir choynak", price: 4_000, good: 10.0, line: "Choy issiq, suhbat bepul. Siyosat haqida bo‘lsa, qo‘shimcha haq olamiz." },
    Dish { name: "Shashlik", about: "Ikki six, piyozi bilan", price: 18_000, good: 30.0, line: "Tutuni ko‘zga, go‘shti og‘izga. Adashtirmang." }];
pub fn dish(i: usize, stall: usize) -> u64 { if i == stall { MENU[i].price * 4 / 5 } else { MENU[i].price } }
/// A somsa for the way, how many fit in the bag, and what one brings
pub const PACKED: u64 = 10_000;
pub const BAGFUL: u8 = 5;
pub const SNACK: f32 = 25.0;

// ---------- homes and businesses, in the order of the places

pub struct House { pub price: u64, pub about: &'static str }
pub const HOUSES: [House; 6] = [
    House { price: 1_800_000, about: "Bitta xona, bitta deraza. Suvi haftada ikki marta mehmonga keladi." }, House { price: 3_500_000, about: "Ikki xona. Qo‘shni chindan jim, chunki dachada." }, House { price: 6_000_000, about: "Uch xona. Balkonda velosiped, banka va orzular uchun joy bor." },
    House { price: 10_000_000, about: "Hamma joyi oq. Ichkariga paypoq bilan kiriladi, choy ko‘chada ichiladi." }, House { price: 16_000_000, about: "Hovli, tandir va tok. Tandirga qo‘shnilar navbatda turibdi." }, House { price: 28_000_000, about: "Hovuz, ayvon, o‘n ikki xona. Televizor pultini topish uchun yo‘lboshchi kerak." }];
/// It pays back in this time
pub const BACK: f64 = 7200.0;
/// The till holds what comes in during one day of the city
const FULL: f64 = 2592.0;
pub struct Trade { pub price: u64, pub what: &'static str, pub about: &'static str }
pub const TRADES: [Trade; 5] = [
    Trade { price: 3_000_000, what: "Choyxona", about: "Mijoz ko‘p, hammasi bitta choynak bilan uch soat o‘tiradi." }, Trade { price: 1_800_000, what: "Novvoyxona", about: "Hidi butun ko‘chani uyg‘otadi. Budilnik kerak emas." }, Trade { price: 4_000_000, what: "Avtomoyka", about: "Har yuvishdan keyin yomg‘ir yog‘adi. Ish to‘xtamaydi." },
    Trade { price: 900_000, what: "Gul do‘koni", about: "Kechikkan erlar tufayli savdo kechqurun zo‘r." }, Trade { price: 6_000_000, what: "Kiyim do‘koni", about: "Kelin tanlaydi, kuyov to‘laydi, qaynona qaytaradi." }];
/// So‘m for a second of play
pub fn income(n: usize) -> f64 { TRADES[n].price as f64 / BACK }
pub fn full(n: usize) -> f64 { income(n) * FULL }

// ---------- what is kept

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Firm { pub n: u8, pub till: f64 }
/// A shop that was robbed opens again after so many seconds of play
pub const CLOSED: f64 = 900.0;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Kept { pub wear: Attire, has: Vec<String>, pub snacks: u8, /// the last one bought is the last here
    pub homes: Vec<u8>, /// the game begins at the home bought last
    pub begin: bool, pub firms: Vec<Firm>, /// seconds played, and until when the robbed shops are shut
    pub clock: f64, shut: BTreeMap<String, f64> }

fn id(i: usize) -> String { format!("{}-{}", format!("{:?}", ALL[i].kind).to_lowercase(), ALL[i].n) }
fn home(n: u8) -> Option<usize> { ALL.iter().position(|s| s.kind == Kind::Home && s.n == n as usize) }
impl Kept {
    pub fn has(&self, s: Slot, i: usize) -> bool { s.things()[i].price == 0 || self.has.contains(&s.id(i)) }
    pub fn count(&self, s: Slot) -> usize { (0..s.things().len()).filter(|i| s.things()[*i].price > 0 && self.has(s, *i)).count() }
    pub fn owns(&self, i: usize) -> bool { let s = &ALL[i]; match s.kind { Kind::Home => self.homes.contains(&(s.n as u8)), Kind::Firm => self.firms.iter().any(|f| f.n as usize == s.n), _ => false } }
    /// Where the game begins, if the player wants it to begin at home
    pub fn start(&self) -> Option<[f64; 2]> { self.homes.last().filter(|_| self.begin).and_then(|n| home(*n)).map(|i| ALL[i].pad()) }
    /// So much time was played: the tills fill
    /// Seconds played
    pub fn clock(&self) -> f64 { self.clock }
    pub fn pass(&mut self, dt: f64) { self.clock += dt; for f in self.firms.iter_mut().filter(|f| (f.n as usize) < TRADES.len()) { let n = f.n as usize; f.till = (f.till.max(0.0) + income(n) * dt).min(full(n)); } }
    pub fn till(&self, n: usize) -> u64 { self.firms.iter().find(|f| f.n as usize == n).map_or(0, |f| f.till.clamp(0.0, full(n)) as u64) }
    /// Seconds until this shop opens again
    pub fn shut(&self, i: usize) -> f64 { self.shut.get(&id(i)).map_or(0.0, |t| (t - self.clock).clamp(0.0, CLOSED)) }
}

impl Save {
    /// Takes the money, lets `then` change what is kept, and writes both at once. Says how much is missing if there is not enough
    fn buys(&mut self, n: u64, what: &str, then: impl FnOnce(&mut Kept)) -> Result<(), u64> {
        if self.money < n { return Err(n - self.money); }
        self.money -= n;
        then(&mut self.shops);
        if n > 0 { self.phone.book(what, -(n as i64)); }
        self.write();
        Ok(())
    }
    /// Puts something on, and buys it first if it is not there yet
    pub fn wear(&mut self, s: Slot, i: usize) -> Result<u64, u64> {
        let price = if self.shops.has(s, i) || s.get(&self.shops.wear) == i { 0 } else { s.things()[i].price };
        self.buys(price, if BARBER.contains(&s) { "Sartaroshxona" } else { "Kiyim do‘koni" }, |k| { if price > 0 && CLOTHES.contains(&s) { k.has.push(s.id(i)); } s.set(&mut k.wear, i); }).map(|_| price)
    }
    pub fn eat(&mut self, i: usize, stall: usize) -> Result<(), u64> { self.buys(dish(i, stall), "Ovqat", |_| {}) }
    pub fn pack(&mut self) -> Result<(), u64> { self.buys(PACKED, "Yo‘lga somsa", |k| k.snacks = (k.snacks + 1).min(BAGFUL)) }
    pub fn settle(&mut self, i: usize) -> Result<(), u64> {
        let (s, owned) = (&ALL[i], self.shops.owns(i));
        if owned { return Ok(()); }
        match s.kind {
            Kind::Home => self.buys(HOUSES[s.n].price, "Uy", |k| k.homes.push(s.n as u8)),
            Kind::Firm => self.buys(TRADES[s.n].price, TRADES[s.n].what, |k| k.firms.push(Firm { n: s.n as u8, till: 0.0 })),
            _ => Ok(()),
        }
    }
    /// Empties the till of one business
    pub fn collect(&mut self, n: usize) -> u64 {
        let sum = self.shops.till(n);
        if sum == 0 { return 0; }
        for f in self.shops.firms.iter_mut().filter(|f| f.n as usize == n) { f.till = 0.0; }
        self.money = self.money.saturating_add(sum);
        self.phone.book(TRADES[n].what, sum as i64);
        self.write();
        sum
    }
    /// The till of somebody else
    pub fn rob(&mut self, i: usize, sum: u64) {
        self.money = self.money.saturating_add(sum);
        let until = self.shops.clock + CLOSED;
        self.shops.shut.retain(|_, t| *t > until - CLOSED);
        self.shops.shut.insert(id(i), until);
        self.phone.book("Topib oldim", sum as i64);
        self.write();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rich(n: u64) -> Save { let mut s = Save::default(); s.money = n; s }
    fn first(k: Kind, n: usize) -> usize { ALL.iter().position(|s| s.kind == k && s.n == n).unwrap() }

    #[test]
    fn clothes_are_paid_once_and_the_barber_each_time() {
        let mut s = rich(100_000);
        assert_eq!(s.wear(Hat, 2), Ok(45_000));
        assert_eq!((s.wear(Hat, 1), s.wear(Hat, 2), s.money), (Ok(0), Ok(0), 55_000));
        assert_eq!((s.wear(Hair, 1), s.wear(Hair, 1), s.wear(Hair, 0)), (Ok(35_000), Ok(0), Ok(0)));
        assert_eq!(s.wear(Hair, 1), Err(15_000));
        assert_eq!((s.shops.wear.hat, s.shops.wear.hair, s.money), (2, None, 20_000));
        for l in CLOTHES.into_iter().chain(BARBER) { for i in 0..l.things().len() { let mut a = Attire::default(); l.set(&mut a, i); assert_eq!(l.get(&a), i, "{l:?}"); } }
        let sold = |l: Slot| l.things().iter().filter(|t| t.price > 0).count();
        assert!(sold(Hat) >= 6 && sold(Glasses) >= 4);
    }

    #[test]
    fn everything_is_sold_in_a_place_and_pays_back() {
        let n = |k: Kind| ALL.iter().filter(|s| s.kind == k).count();
        assert_eq!((n(Kind::Food), n(Kind::Home), n(Kind::Firm)), (MENU.len(), HOUSES.len(), TRADES.len()));
        assert!(HOUSES.windows(2).all(|w| w[0].price < w[1].price));
        for i in 0..TRADES.len() {
            let mut s = rich(TRADES[i].price);
            let at = first(Kind::Firm, i);
            s.settle(at).unwrap();
            assert!(s.money == 0 && s.shops.owns(at));
            // somebody who looks in now and then has the price back after two hours of play
            for _ in 0..8 { for _ in 0..900 { s.shops.pass(1.0); } s.collect(i); }
            assert!((s.money as f64 / TRADES[i].price as f64 - 1.0).abs() < 0.01, "{}", s.money);
            for _ in 0..9000 { s.shops.pass(1.0); }
            assert!(s.shops.till(i) as f64 <= full(i), "the till has an end");
        }
    }

    #[test]
    fn it_is_all_kept_and_a_strange_file_costs_nothing() {
        let mut s = rich(9_000_000);
        s.settle(first(Kind::Home, 0)).unwrap();
        s.settle(first(Kind::Home, 1)).unwrap();
        assert!(s.shops.start().is_none());
        s.shops.begin = true;
        assert_eq!(s.shops.start(), Some(ALL[first(Kind::Home, 1)].pad()));
        s.wear(Shirt, 3).unwrap();
        s.pack().unwrap();
        s.rob(first(Kind::Food, 2), 90_000);
        assert!(s.shops.shut(first(Kind::Food, 2)) > 800.0 && s.shops.shut(first(Kind::Food, 1)) == 0.0);
        let t: Save = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!((t.shops.clone(), t.money), (s.shops.clone(), s.money));
        s.shops.pass(CLOSED + 1.0);
        assert_eq!(s.shops.shut(first(Kind::Food, 2)), 0.0);
        let t: Save = serde_json::from_str(r#"{"money": 7, "shops": {"homes": "?"}}"#).unwrap();
        assert_eq!((t.money, t.shops), (7, Kept::default()));
        let mut t: Save = serde_json::from_str(r#"{"money": 7, "shops": {"homes": [77], "begin": true, "firms": [{"n": 50, "till": 1e9}]}}"#).unwrap();
        t.shops.pass(1.0);
        assert!(t.shops.start().is_none());
    }
}
