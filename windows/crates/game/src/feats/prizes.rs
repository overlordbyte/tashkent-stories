//! What a prize is given for. `now` says how far the player is, in the same units as `goal`.

use super::spots::{CUPS, RAMPS};
use crate::missions::save::Save;

pub struct Prize { pub id: &'static str, pub name: &'static str, pub text: &'static str, pub goal: f64, pub pay: u64, pub now: fn(&Save) -> f64 }
/// The missions of the story; `done` in the saved game also counts jobs and finds
const STORY: [&str; 7] = ["issiq-non", "nahorgi-osh", "poyezdga-ulgur", "toy-torti", "tungi-poyga", "ogrini-quv", "yashirin-kuzatuv"];
pub fn story(s: &Save) -> usize { STORY.iter().filter(|m| s.done.get(**m).is_some_and(|d| d.times > 0)).count() }
fn times(s: &Save, id: &str) -> f64 { s.done.get(id).map_or(0.0, |d| d.times as f64) }

const fn p(id: &'static str, name: &'static str, text: &'static str, goal: f64, pay: u64, now: fn(&Save) -> f64) -> Prize { Prize { id, name, text, goal, pay, now } }
pub const PRIZES: [Prize; 35] = [
    p("qadam", "Birinchi qadam", "Bir kilometr piyoda yuring", 1000.0, 20_000, |s| s.feats.walked),
    p("sayyoh", "Sayyoh", "O‘n kilometr piyoda yuring", 10_000.0, 150_000, |s| s.feats.walked),
    p("haydovchi", "Haydovchi", "O‘n kilometr mashina haydang", 10_000.0, 50_000, |s| s.feats.driven),
    p("yol", "Yo‘l ustasi", "Yuz kilometr mashina haydang", 100_000.0, 500_000, |s| s.feats.driven),
    p("tez", "Shamoldek", "Soatiga 200 kilometrga yeting", 200.0, 200_000, |s| s.feats.speed as f64),
    p("metro", "Yer osti yo‘lovchisi", "Metroda besh kilometr yuring", 5000.0, 50_000, |s| s.feats.metro),
    p("osmon", "Osmon ustasi", "Vertolyot yoki samolyotda o‘n kilometr uching", 10_000.0, 300_000, |s| s.feats.flown),
    p("baland", "Bulutlarga yaqin", "Uch yuz metr balandga chiqing", 300.0, 150_000, |s| s.feats.height as f64),
    p("desant", "Desantchi", "Parashyutda uch yuz metr tushing", 300.0, 150_000, |s| s.feats.glided),
    p("qayiq", "Kapitan", "Qayiqda ikki kilometr suzing", 2000.0, 100_000, |s| s.feats.sailed),
    p("suv", "Suvchi", "Besh yuz metr suzing", 500.0, 100_000, |s| s.feats.swum),
    p("vazifa", "Ish boshlandi", "Birinchi topshiriqni bajaring", 1.0, 50_000, |s| story(s) as f64),
    p("hikoya", "Hammaga yordam berdi", "Barcha topshiriqlarni bajaring", STORY.len() as f64, 2_000_000, |s| story(s) as f64),
    p("taksi", "Yulduzli taksichi", "O‘nta yo‘lovchini manziliga eltib qo‘ying", 10.0, 300_000, |s| times(s, "taksi")),
    p("kuryer", "Issiq yetkazdi", "O‘nta buyurtmani yetkazing", 10.0, 300_000, |s| times(s, "kuryer")),
    p("million", "Birinchi million", "Bir million so‘m ishlab toping", 1e6, 50_000, |s| s.feats.earned as f64),
    p("boy", "Boyvachcha", "Hisobingizda ellik million so‘m bo‘lsin", 5e7, 1_000_000, |s| s.money as f64),
    p("uy", "O‘z uyim", "Uy sotib oling", 1.0, 200_000, |s| s.shops.homes.len() as f64),
    p("biznes", "Tadbirkor", "Uchta biznes sotib oling", 3.0, 1_000_000, |s| s.shops.firms.len() as f64),
    p("kiyim", "Yangi libos", "Kiyim do‘konidan bosh kiyim oling", 1.0, 30_000, |s| (s.shops.wear.hat > 1) as u8 as f64),
    p("somsa", "Somsaxo‘r", "O‘nta somsa yeng", 10.0, 50_000, |s| s.feats.eaten as f64),
    p("piyola", "Ziyrak ko‘z", "O‘nta oltin piyola toping", 10.0, 200_000, |s| s.feats.cups.len() as f64),
    p("choynak", "Choyxona xo‘jayini", "Barcha oltin piyolalarni toping", CUPS.len() as f64, 5_000_000, |s| s.feats.cups.len() as f64),
    p("sakrash", "Birinchi parvoz", "Bitta tramplinni bajaring", 1.0, 50_000, |s| s.feats.jumped() as f64),
    p("kaskad", "Kaskadyor", "Barcha tramplinlarni bajaring", RAMPS.len() as f64, 2_000_000, |s| s.feats.jumped() as f64),
    p("uzoq", "Qanotsiz", "Mashinada qirq metr sakrang", 40.0, 300_000, |s| s.feats.leap as f64),
    p("ogri", "Birovning mashinasi", "Mashina olib qoching", 1.0, 20_000, |s| s.feats.stolen as f64),
    p("ustasi", "Kalit kerak emas", "Yigirma beshta mashina olib qoching", 25.0, 300_000, |s| s.feats.stolen as f64),
    p("kassa", "Kassani oching", "Do‘konni tunang", 1.0, 30_000, |s| s.feats.robbed as f64),
    p("bank", "Yostiq ostidan", "Bankni tunang va politsiyadan qutuling", 1.0, 500_000, |s| times(s, "bank")),
    p("izquvar", "Diqqat markazida", "Uch yulduzga yeting", 3.0, 50_000, |s| s.feats.stars as f64),
    p("besh", "Butun shahar qidiryapti", "Besh yulduzga yeting", 5.0, 300_000, |s| s.feats.stars as f64),
    p("qochoq", "Tutqich bermas", "Politsiyadan besh marta qochib qutuling", 5.0, 300_000, |s| s.feats.escaped as f64),
    p("soat", "Shaharlik", "Ikki soat o‘ynang", 7200.0, 100_000, |s| s.feats.time),
    p("kun", "Eski tanish", "O‘n soat o‘ynang", 36_000.0, 1_000_000, |s| s.feats.time),
];
