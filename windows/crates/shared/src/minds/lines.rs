//! What people say: the 75 lines that the author of the game chose on 24 Dec 2026 (`n` is the number in that list), and a few plain ones for what the list
//! does not cover. New ones go to the author first. The same table as lines.js of the browser game.

use super::net::Rand;
use std::collections::HashMap;

/// What a line is said about
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Say { Near, Honked, Cut, Jam, Red, Slow, Drag, Crash, Police, Settle, Shout, Fight, Hurt, Giveup, Leave, Thief, Gun, Shots, Stare, Way, Jog, Ask, Again, Flee, Won, Sorry, Fire, Hello, Calmdown }
use Say::*;

/// Who speaks to whom, and about what
#[derive(Clone, Copy, Debug)]
pub struct Context<'a> { pub woman: bool, pub age: u32, pub kind: f32, /// models of the speaker's car and of the other one
    pub mine: &'a str, pub target: &'a str, /// speed of the blow, m/s
    pub hit: f32, /// the car no longer runs
    pub lame: bool, /// a hair's breadth
    pub close: bool, /// over 50 km/h
    pub fast: bool, /// on the road by a stop line
    pub zebra: bool, /// green light ahead
    pub green: bool, /// a dry day
    pub sun: bool, /// rather says nothing than something heard not long ago
    pub rare: bool }
impl Default for Context<'_> { fn default() -> Self { Context { woman: false, age: 30, kind: 0.5, mine: "", target: "", hit: 0.0, lame: false, close: false, fast: false, zebra: false, green: false, sun: true, rare: false } } }

pub struct Line { pub n: u8, say: &'static [Say], /// swearing: never by children, and only while it is switched on
    pub bad: bool, /// a child may say it
    pub kid: bool, w: f32, fits: Option<fn(&Context) -> bool>, pub t: &'static str }
fn man(c: &Context) -> bool { !c.woman && c.age >= 24 }
fn elder(c: &Context) -> bool { c.age >= 28 }

pub static LINES: &[Line] = &[
    Line { n: 1, say: &[Near], bad: false, kid: true, w: 1.0, fits: None, t: "Ko‘zingga qarab yursang bo‘lmaydimi?!" },
    Line { n: 2, say: &[Near], bad: false, kid: false, w: 1.0, fits: None, t: "Pravani sotib olganmisan?" },
    Line { n: 3, say: &[Near], bad: false, kid: false, w: 1.0, fits: None, t: "Ko‘zingga qarab yur, harp!" },
    Line { n: 4, say: &[Near], bad: true, kid: false, w: 1.0, fits: None, t: "Buvingni *#**@)(!" },
    Line { n: 5, say: &[Near], bad: true, kid: false, w: 1.0, fits: None, t: "Blyat! Yuragim chiqib ketdi!" },
    Line { n: 6, say: &[Near], bad: false, kid: true, w: 1.0, fits: Some(|c| c.zebra), t: "Zebra senga bezakmi, a?!" },
    Line { n: 7, say: &[Near], bad: false, kid: true, w: 1.0, fits: None, t: "Tormoz degan narsani eshitganmisan?" },
    Line { n: 8, say: &[Near], bad: false, kid: false, w: 1.0, fits: Some(|c| c.fast && elder(c)), t: "Ukajon, bu yo‘l, Need for Speed emas!" },
    Line { n: 9, say: &[Near], bad: false, kid: true, w: 1.0, fits: Some(|c| c.age < 30), t: "Voy o‘lay, oyimga aytaman seni!" },
    Line { n: 10, say: &[Near], bad: false, kid: false, w: 1.0, fits: None, t: "Pravang Telegramdan olinganmi?" },
    Line { n: 11, say: &[Near], bad: false, kid: true, w: 1.0, fits: None, t: "Hoy, ko‘r! Men odamman, konus emasman!" },
    Line { n: 12, say: &[Near], bad: false, kid: false, w: 1.0, fits: Some(|c| c.fast), t: "Shoshma, narigi dunyoga ulgurasan!" },
    Line { n: 51, say: &[Near], bad: true, kid: false, w: 1.0, fits: None, t: "Ты чё, ох#*л?! Ko‘zing bormi?!" },
    Line { n: 52, say: &[Near], bad: true, kid: false, w: 1.0, fits: None, t: "Бл*#ть, tormozni bos, tormozni!" },
    Line { n: 53, say: &[Near], bad: true, kid: false, w: 1.0, fits: None, t: "Куда прёшь, су#*?!" },
    Line { n: 54, say: &[Near], bad: true, kid: false, w: 1.0, fits: Some(|c| c.close), t: "Ё# твою... oyog‘imni bosding-ku!" },
    Line { n: 55, say: &[Near], bad: true, kid: false, w: 1.0, fits: None, t: "Е#*ть, o‘lib qolay dedim!" },
    Line { n: 56, say: &[Near], bad: true, kid: false, w: 1.0, fits: None, t: "Pravangni sotgan odamni ham &#^*!" },
    Line { n: 57, say: &[Near], bad: true, kid: false, w: 1.0, fits: None, t: "Пи#*ец, bugun tug‘ilgan kunim edi-ya!" },
    Line { n: 13, say: &[Honked], bad: false, kid: false, w: 1.0, fits: None, t: "Signalni bosaverma, uchib ketolmayman-ku!" },
    Line { n: 14, say: &[Cut], bad: false, kid: false, w: 1.0, fits: None, t: "Povorotnik pullik emas, yoq uni!" },
    Line { n: 15, say: &[Cut, Jam, Red], bad: false, kid: false, w: 1.0, fits: None, t: "Kim senga rul berdi o‘zi?" },
    Line { n: 16, say: &[Jam, Slow], bad: false, kid: false, w: 1.0, fits: None, t: "Velosiped haydasang bo‘lmaydimi, brat?" },
    Line { n: 17, say: &[Cut, Jam], bad: false, kid: false, w: 1.0, fits: None, t: "Yo‘l otangnikimi?!" },
    Line { n: 18, say: &[Jam], bad: false, kid: false, w: 1.0, fits: Some(|c| c.green), t: "Yur endi, yashildan ham yashili bo‘lmaydi!" },
    Line { n: 19, say: &[Cut, Red], bad: false, kid: false, w: 1.0, fits: None, t: "Avtomaktabda dars qoldirganmisan?" },
    Line { n: 20, say: &[Cut, Jam, Slow, Red], bad: false, kid: false, w: 1.0, fits: Some(|c| c.target == "tico"), t: "Tico‘da yurib, o‘zini Ferrarida deb o‘ylaydi!" },
    Line { n: 21, say: &[Cut, Drag], bad: false, kid: false, w: 1.0, fits: None, t: "Qani, chetga chiq, gaplashamiz!" },
    Line { n: 22, say: &[Cut], bad: true, kid: false, w: 1.0, fits: None, t: "Suka, qayerga tiqilyapsan?!" },
    Line { n: 58, say: &[Honked], bad: true, kid: false, w: 1.0, fits: None, t: "Да по#*й menga signaling!" },
    Line { n: 59, say: &[Red], bad: true, kid: false, w: 1.0, fits: None, t: "Ты чё, е#*нутый?! Qizilda yuryapsan!" },
    Line { n: 60, say: &[Cut], bad: true, kid: false, w: 1.0, fits: None, t: "Povorotnik qani, д#лб...б?!" },
    Line { n: 61, say: &[Cut, Jam, Red], bad: true, kid: false, w: 1.0, fits: None, t: "Haydashingni &#^*, piyoda yur!" },
    Line { n: 62, say: &[Cut, Jam, Slow, Red], bad: true, kid: false, w: 1.0, fits: Some(|c| c.target == "damas"), t: "Б#*, yana shu Damaschi!" },
    Line { n: 63, say: &[Cut, Jam, Slow], bad: true, kid: false, w: 1.0, fits: None, t: "Rulni qo‘yib, eshak min, м#дила!" },
    Line { n: 23, say: &[Crash], bad: false, kid: false, w: 1.0, fits: None, t: "Kreditini hali to‘lamaganman-ku!" },
    Line { n: 24, say: &[Crash], bad: true, kid: false, w: 1.0, fits: None, t: "Bamper kecha bo‘yalgandi, bla!" },
    Line { n: 25, say: &[Crash], bad: false, kid: false, w: 1.0, fits: None, t: "Ey, buni kim to‘laydi endi?!" },
    Line { n: 26, say: &[Crash], bad: false, kid: false, w: 1.0, fits: Some(man), t: "Qaynotamning mashinasi edi bu!" },
    Line { n: 27, say: &[Crash, Police], bad: false, kid: false, w: 1.0, fits: None, t: "Bo‘ldi, GAI chaqiraman!" },
    Line { n: 28, say: &[Crash], bad: false, kid: false, w: 1.0, fits: Some(|c| c.mine == "cobalt" && c.hit > 6.0), t: "Bitta zarbada Cobalt Matizga aylandi!" },
    Line { n: 29, say: &[Crash], bad: false, kid: false, w: 1.0, fits: Some(man), t: "Xotinim meni o‘ldiradi endi..." },
    Line { n: 30, say: &[Crash, Settle], bad: false, kid: false, w: 1.0, fits: Some(|c| man(c) && c.kind > 0.45), t: "Kel, kelishamiz, akang ham odam." },
    Line { n: 64, say: &[Crash], bad: true, kid: false, w: 1.0, fits: Some(|c| c.hit > 6.0), t: "Ни х#* себе! Eshigim qani?!" },
    Line { n: 65, say: &[Crash], bad: true, kid: false, w: 1.0, fits: None, t: "Ну пи#*ец, kredit yana 4 yil bor edi!" },
    Line { n: 66, say: &[Crash], bad: true, kid: false, w: 1.0, fits: None, t: "Ты чё наделал, с#ка?! Yangi bo‘yatgandim!" },
    Line { n: 67, say: &[Crash, Settle], bad: true, kid: false, w: 1.0, fits: Some(|c| c.hit < 6.0 && !c.lame), t: "Х#*ня, polirovkada ketadi... yo‘q, ketmaydi." },
    Line { n: 68, say: &[Crash], bad: true, kid: false, w: 1.0, fits: Some(|c| c.lame), t: "За#*ись! Endi avtobusda yuraman!" },
    Line { n: 31, say: &[Shout, Fight], bad: false, kid: false, w: 1.0, fits: None, t: "Kimligimni bilasanmi o‘zi?" },
    Line { n: 32, say: &[Shout], bad: false, kid: false, w: 1.0, fits: None, t: "Sen kimga gapiryapsan, a?!" },
    Line { n: 33, say: &[Shout, Fight], bad: false, kid: false, w: 1.0, fits: None, t: "Hozir akamlarni chaqiraman!" },
    Line { n: 34, say: &[Shout], bad: false, kid: false, w: 1.0, fits: Some(elder), t: "Qaysi mahalladansan, bola?" },
    Line { n: 35, say: &[Fight], bad: false, kid: false, w: 1.0, fits: None, t: "Ushla, telefonimni ushlab tur!" },
    Line { n: 36, say: &[Fight], bad: false, kid: false, w: 1.0, fits: None, t: "Bir ursam, Chirchiqdan topasan o‘zingni!" },
    Line { n: 37, say: &[Hurt], bad: false, kid: false, w: 1.0, fits: Some(|c| c.age < 40), t: "Ey, yuzga urma, ertaga to‘yim bor!" },
    Line { n: 38, say: &[Giveup], bad: false, kid: false, w: 1.0, fits: None, t: "Bo‘ldi-bo‘ldi, hazillashdim, aka!" },
    Line { n: 69, say: &[Shout, Leave], bad: true, kid: false, w: 1.0, fits: None, t: "Иди на х#*, bo‘ldimi?!" },
    Line { n: 70, say: &[Shout], bad: true, kid: false, w: 1.0, fits: None, t: "Slysh, ты кто такой, бл#?!" },
    Line { n: 71, say: &[Fight], bad: true, kid: false, w: 1.0, fits: None, t: "Hozir seni *#**@)( qilaman!" },
    Line { n: 72, say: &[Leave], bad: true, kid: false, w: 1.0, fits: None, t: "Пошёл ты... choyxonada gaplashamiz!" },
    Line { n: 39, say: &[Thief], bad: false, kid: false, w: 1.0, fits: None, t: "Ey! Ichida somsam qoldi!" },
    Line { n: 40, say: &[Thief], bad: false, kid: false, w: 1.0, fits: None, t: "Benzini yo‘q, uzoqqa ketolmaysan!" },
    Line { n: 41, say: &[Thief], bad: false, kid: false, w: 1.0, fits: None, t: "Hech bo‘lmasa bolalar o‘rindig‘ini tashlab ket!" },
    Line { n: 42, say: &[Thief], bad: true, kid: false, w: 1.0, fits: None, t: "O‘g‘ri! Ushlanglar o‘sha g‘ar...ni!" },
    Line { n: 74, say: &[Thief], bad: true, kid: false, w: 1.0, fits: None, t: "Верни тачку, г#ндон! Ichida osh bor edi!" },
    Line { n: 43, say: &[Gun, Shots], bad: false, kid: true, w: 1.0, fits: None, t: "Voy onajon, qochdik!" },
    Line { n: 44, say: &[Gun, Shots], bad: false, kid: false, w: 1.0, fits: None, t: "Men hech narsa ko‘rmadim, aka!" },
    Line { n: 45, say: &[Gun], bad: false, kid: false, w: 1.0, fits: None, t: "Ol, hamyonni ol, faqat pasportni qaytar!" },
    Line { n: 46, say: &[Gun, Shots], bad: false, kid: false, w: 1.0, fits: None, t: "Non olishga chiqqandim-a, shunchaki non!" },
    Line { n: 73, say: &[Gun, Shots], bad: true, kid: false, w: 1.0, fits: None, t: "Ё#аный в рот, qochdik!" },
    Line { n: 75, say: &[Gun, Shots], bad: true, kid: false, w: 1.0, fits: None, t: "Да ну на х#*, men uyga ketdim!" },
    Line { n: 47, say: &[Stare], bad: false, kid: true, w: 1.0, fits: None, t: "Nimaga qarayapsan, kinomi bu?" },
    Line { n: 48, say: &[Way], bad: false, kid: false, w: 1.0, fits: Some(man), t: "Choyxonaga kech qoldim, yo‘l ber!" },
    Line { n: 49, say: &[Jog], bad: false, kid: false, w: 1.0, fits: Some(|c| c.sun), t: "Bu issiqda faqat jinnilar yuguradi." },
    Line { n: 50, say: &[Ask], bad: false, kid: false, w: 1.0, fits: None, t: "Aka, 5 ming bormi? Ertaga beraman, rost." },
    Line { n: 0, say: &[Near], bad: false, kid: true, w: 0.2, fits: None, t: "Voy!" },
    Line { n: 0, say: &[Near], bad: false, kid: true, w: 0.2, fits: None, t: "Sal qoldi-ya!" },
    Line { n: 0, say: &[Drag], bad: false, kid: false, w: 1.0, fits: None, t: "Chiq bu yoqqa!" },
    Line { n: 0, say: &[Drag], bad: false, kid: false, w: 1.0, fits: None, t: "Tush, gaplashamiz!" },
    Line { n: 0, say: &[Fight], bad: false, kid: false, w: 0.4, fits: None, t: "O‘zing qidirding!" },
    Line { n: 0, say: &[Again], bad: false, kid: false, w: 1.0, fits: None, t: "Yana senmi?!" },
    Line { n: 0, say: &[Again], bad: false, kid: false, w: 1.0, fits: None, t: "Seni eslab qolganman!" },
    Line { n: 0, say: &[Again], bad: false, kid: false, w: 1.0, fits: None, t: "O‘tgan safar yetmadimi?" },
    Line { n: 0, say: &[Flee], bad: false, kid: true, w: 1.0, fits: None, t: "Voy, yordam beringlar!" },
    Line { n: 0, say: &[Flee], bad: false, kid: true, w: 1.0, fits: None, t: "Tegmang menga!" },
    Line { n: 0, say: &[Flee], bad: false, kid: true, w: 1.0, fits: None, t: "Qochinglar!" },
    Line { n: 0, say: &[Giveup], bad: false, kid: false, w: 0.6, fits: None, t: "Yetar, taslimman!" },
    Line { n: 0, say: &[Hurt], bad: false, kid: false, w: 0.4, fits: None, t: "Voy, tishim!" },
    Line { n: 0, say: &[Won], bad: false, kid: false, w: 1.0, fits: None, t: "Endi bilib qo‘y!" },
    Line { n: 0, say: &[Won], bad: false, kid: false, w: 1.0, fits: None, t: "Boshqa qilma!" },
    Line { n: 0, say: &[Leave], bad: false, kid: false, w: 0.6, fits: None, t: "Mayli, bu safar kechirdim." },
    Line { n: 0, say: &[Leave], bad: false, kid: false, w: 0.6, fits: None, t: "Vaqtim yo‘q sen bilan." },
    Line { n: 0, say: &[Settle], bad: false, kid: false, w: 0.6, fits: None, t: "Mayli, bu safar kechirdim." },
    Line { n: 0, say: &[Police], bad: false, kid: false, w: 1.0, fits: None, t: "Politsiyaga qo‘ng‘iroq qilyapman!" },
    Line { n: 0, say: &[Police], bad: false, kid: false, w: 1.0, fits: None, t: "Raqamingizni yozib oldim!" },
    Line { n: 0, say: &[Sorry], bad: false, kid: false, w: 1.0, fits: None, t: "Uzr, men aybdorman!" },
    Line { n: 0, say: &[Sorry], bad: false, kid: false, w: 1.0, fits: None, t: "Kechirasiz, ko‘rmay qoldim!" },
    Line { n: 0, say: &[Fire], bad: false, kid: true, w: 1.0, fits: None, t: "Yonyapti! Qochinglar!" },
    Line { n: 0, say: &[Hello], bad: false, kid: true, w: 1.0, fits: None, t: "Assalomu alaykum!" },
    Line { n: 0, say: &[Hello], bad: false, kid: false, w: 1.0, fits: None, t: "Yaxshimisiz?" },
    Line { n: 0, say: &[Hello], bad: false, kid: true, w: 1.0, fits: None, t: "Salom, qalaysiz?" },
    Line { n: 0, say: &[Hello], bad: false, kid: false, w: 1.0, fits: None, t: "Hormang!" },
    Line { n: 0, say: &[Calmdown], bad: false, kid: false, w: 1.0, fits: None, t: "Qo‘yinglar, uyat bo‘ladi!" },
    Line { n: 0, say: &[Calmdown], bad: false, kid: false, w: 1.0, fits: None, t: "Bas qilinglar!" },
];

/// Seconds before a line may come back while another one fits
const REST: f64 = 240.0;
/// Remembers what was heard, so that the same line does not return soon
#[derive(Default)]
pub struct Tongue { heard: HashMap<usize, f64>, last: HashMap<usize, usize> }
impl Tongue {
    /// The place of a line in `LINES`, or None when nothing fits. `who`: the speaker's number
    pub fn pick(&mut self, say: Say, who: usize, c: &Context, swear: bool, now: f64, r: &mut Rand) -> Option<usize> {
        let child = c.age < 18;
        let all: Vec<usize> = (0..LINES.len()).filter(|i| { let l = &LINES[*i]; l.say.contains(&say) && if child { l.kid && !l.bad } else { !l.bad || swear } && l.fits.is_none_or(|f| f(c)) }).collect();
        let ago = |i: &usize| now - self.heard.get(i).copied().unwrap_or(-1e9);
        let mut fit: Vec<usize> = all.iter().copied().filter(|i| ago(i) > REST && self.last.get(&who) != Some(i)).collect();
        if fit.is_empty() { fit.extend(all.iter().copied().max_by(|a, b| ago(a).total_cmp(&ago(b))).filter(|i| ago(i) >= if c.rare { REST } else { 20.0 })); }
        let w = |i: &usize| LINES[*i].w * if LINES[*i].fits.is_some() { 1.5 } else { 1.0 };
        let mut k = r.r() * fit.iter().map(w).sum::<f32>();
        let i = fit.iter().copied().find(|i| { k -= w(i); k <= 0.0 }).or(fit.last().copied())?;
        self.heard.insert(i, now);
        self.last.insert(who, i);
        Some(i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: &[Say] = &[Near, Honked, Cut, Jam, Red, Slow, Drag, Crash, Police, Settle, Shout, Fight, Hurt, Giveup, Leave, Thief, Gun, Shots, Stare, Way, Jog, Ask, Again, Flee, Won, Sorry, Fire, Hello, Calmdown];

    #[test]
    fn every_situation_has_a_clean_line_and_children_never_swear() {
        assert_eq!((1..=75).filter(|n| LINES.iter().filter(|l| l.n == *n).count() == 1).count(), 75);
        let mut r = Rand::new(4);
        for say in ALL {
            for (age, swear) in [(9, true), (40, false), (40, true)] {
                let mut t = Tongue::default();
                for k in 0..200 {
                    let i = t.pick(*say, k % 7, &Context { age, hit: 8.0, green: true, fast: true, ..Default::default() }, swear, k as f64 * 30.0, &mut r);
                    if age > 18 { assert!(i.is_some(), "{say:?}"); }
                    if let Some(l) = i.map(|i| &LINES[i]) { assert!(!l.bad || swear && age > 18, "{}", l.t); assert!(age > 18 || l.kid); }
                }
            }
        }
    }
}
