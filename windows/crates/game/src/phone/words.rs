//! What is said and written in the telephone and in the jobs. Kitchens and customers of the courier are those of the browser game (`courier/job.js`).

/// Somebody who calls a taxi. `{}` in `hi` is the place they want to go to
pub struct Fare { pub who: &'static str, pub name: &'static str, pub hi: &'static str, pub talk: [&'static str; 2], pub good: &'static str, pub bad: &'static str }
pub const FARES: [Fare; 10] = [
    Fare { who: "m20", name: "Alisher", hi: "Assalomu alaykum! {}ga, iltimos. Majlisim boshlanib bo‘lgan, lekin mensiz ham zerikarli.", talk: ["Navigator «to‘g‘riga» deydi. Hayotda esa hech kim to‘g‘riga yurmaydi.", "Boshlig‘im qo‘ng‘iroq qilsa, tirbandlikdamiz deng. Yo‘l bo‘sh bo‘lsa ham."], good: "Rahmat, uka! Majlisga yetib keldim, endi undan chiqish yo‘lini topsam bo‘ldi.", bad: "Yetib keldik, lekin kostyumim mendan bir bekat keyin keladi." },
    Fare { who: "f15", name: "Barno opa", hi: "Assalomu alaykum, bolam. {}ga. Shoshmang, men yoshligimda shoshib bo‘lganman.", talk: ["Oynani sal yoping, shamollab qolasiz. Men emas, siz.", "Uylanganmisiz? Shunchaki so‘rayapman. Qo‘shnimning qizi bor, shunchaki."], good: "Qo‘lingiz dard ko‘rmasin! Onangizga salom ayting, yaxshi tarbiya beribdilar.", bad: "Voy, yuragim! Bolam, keyingi safar piyoda boraman, asabim butun qoladi." },
    Fare { who: "m1", name: "G‘ofur ota", hi: "Vaalaykum assalom, bolam. {}ga eltib qo‘ying, puli mendan, duosi ham mendan.", talk: ["Bu yerlar ilgari bog‘ edi. Keyin uy bo‘ldi, keyin buzildi. Endi kafe.", "Tormozni sekin bosing, bolam. Mashina ham charchaydi."], good: "Umringizdan baraka toping. Besh yulduz qanday qo‘yiladi, nevaramdan so‘rayman.", bad: "Omon yetdik, shukr. Yo‘l bo‘yi faqat shuni so‘radim." },
    Fare { who: "f9", name: "Sevara", hi: "Salom! {}ga. Imtihonga kechikyapman, hech bo‘lmasa chiroyli kechikay.", talk: ["Javoblarni yo‘lda o‘qiyman. Silliq burilsangiz, uchinchi savolga ham yetaman.", "Domla «kechikkan kirmasin» degan. O‘zi ham hali kelmabdi."], good: "Zo‘r haydaysiz! Imtihondan o‘tsam, sizning ham hissangiz bor.", bad: "Yodlaganlarimning hammasi orqa o‘rindiqqa to‘kilib qoldi." },
    Fare { who: "m13", name: "Ulug‘bek aka", hi: "Assalomu alaykum. {}ga. Mashinam ustada, uch kundan beri «ertaga tayyor».", talk: ["Usta har kuni «kechga tayyor» deydi. Qaysi kechga, aytmaydi.", "Sizniki yaxshi yurarkan. Ustangiz kim? Yo‘q, aytmang, unga ham navbat bo‘lib ketadi."], good: "Rahmat! Shunaqa haydovchi bo‘lsa, mashinam ustada tursa ham mayli.", bad: "Endi ustaga birga boramiz shekilli." },
    Fare { who: "f17", name: "Doktor Laylo", hi: "Assalomu alaykum. {}ga, navbatchilikka. Tinch haydasangiz, ishim ko‘paymaydi.", talk: ["Kamaringizni taqib oling. Bu maslahat bepul, qolganlari navbat bilan.", "Bemorlarim «internetda o‘qidim» deydi. Internet qayerda o‘qigan ekan?"], good: "Qon bosimim joyida, demak yaxshi haydovchisiz.", bad: "Qon bosimingizni o‘lchatib turing. Meniki allaqachon ko‘tarildi." },
    Fare { who: "m25", name: "Shoxrux", hi: "Salom! {}ga. To‘yga kechikyapman, hali ikkinchi qo‘shiq bo‘lsa kerak.", talk: ["To‘yonani uyda qoldiribman. Mayli, o‘zim sovg‘aman.", "«Besh daqiqa o‘tirib ketaman» dedim. Bunga hech kim ishonmadi."], good: "Rahmat! Siz ham yuring, osh hammaga yetadi.", bad: "To‘yda raqsga tushmasam ham bo‘ladi, shu yerda tushib bo‘ldim." },
    Fare { who: "f12", name: "Gulnora opa", hi: "Assalomu alaykum. {}ga. Sumkamda tuxum bor, o‘ttizta. Sanab olganman.", talk: ["Har chuqurda bittasi bilan xayrlashyapman.", "Bozorda «sizga arzon» deyishdi. Hammaga shunday deyisharkan."], good: "Tuxumlar butun! Siz haydovchi emas, zargarsiz.", bad: "Mayli, uydagilarga quymoq qilib beraman." },
    Fare { who: "m28", name: "Kapitan Nodir", hi: "Assalomu alaykum. {}ga. Osmonda men kapitanman, bu yerda siz.", talk: ["Chapda bulut, o‘ngda tirbandlik. Kamarni yechmang.", "Samolyotda signal yo‘q. Osmon shuning uchun tinch bo‘lsa kerak."], good: "Yumshoq qo‘nish! Bunday paytda yo‘lovchilar qarsak chaladi.", bad: "Bu qo‘nish emas, silkinish bo‘ldi, kapitan." },
    Fare { who: "m9", name: "Artur", hi: "Salom! {}ga, marhamat. Men o‘zbekcha o‘rganyapman: «boraversin» degani «to‘xtang» deganimi?", talk: ["Bir piyola choyga kirdim, uch soatdan keyin chiqdim. Ajoyib shahar.", "Menga «yo‘q, rahmat» deyishni o‘rgatishdi. Mehmonda ishlamadi."], good: "Katta rahmat! Boraversin!", bad: "Endi bilib oldim: «sekinroq» degan so‘z ham bor ekan." },
];
pub const JOLTS: [&str; 4] = ["Voy! Sekinroq, iltimos.", "Yo‘l qochib ketmaydi, shoshmang.", "Choyim ham, ko‘nglim ham chayqalib ketdi.", "Tormozni avval o‘ylab, keyin bosing."];
pub const CRASHES: [&str; 3] = ["Hammasi joyida... Tirikmiz-ku.", "Bamper bampersiz qoldi shekilli.", "Bu yerda ustun borligini men ham bilmasdim."];

/// Where a courier fetches something. `from`: the same with «dan»
pub struct Shop { pub from: &'static str, pub what: &'static str, pub cargo: &'static str, pub who: &'static str, pub name: &'static str, pub line: &'static str, pub spill: &'static str, pub lost: &'static str }
pub const SHOPS: [Shop; 7] = [
    Shop { from: "Osh markazi №0 oshxonasidan", what: "ikki kosa to‘y oshi", cargo: "Taom", who: "m2", name: "Oshpaz", line: "Qozonning tagidan suzdim, qazisi ko‘proq. Hech kimga aytmang.", spill: "Sekinroq, osh laganidan qochyapti", lost: "Osh qutiga sochilib ketdi. Mijoz uni qoshiqsiz ham yeya olmadi." },
    Shop { from: "Somsa Boss oshxonasidan", what: "o‘n ikkita tandir somsa", cargo: "Taom", who: "m14", name: "Oshpaz", line: "O‘n ikkita. Yo‘lda bittasi «yo‘qolsa», mijoz sanab oladi.", spill: "Sekinroq, somsalar urishyapti", lost: "Somsalar ezilib, bitta katta somsa bo‘lib qoldi." },
    Shop { from: "Lag‘mon Lab oshxonasidan", what: "uyg‘ur lag‘mon", cargo: "Taom", who: "f18", name: "Oshpaz", line: "Lag‘mon alohida, sho‘rvasi alohida. Yo‘lda o‘zi aralashib ketmasin.", spill: "Sekinroq, sho‘rva chayqalyapti", lost: "Sho‘rva to‘kildi. Endi bu quruq lag‘mon." },
    Shop { from: "Shashlik Ota oshxonasidan", what: "olti six qiyma", cargo: "Taom", who: "m21", name: "Oshpaz", line: "Olti six. Piyoz ko‘p, lift ishlamasa ham xafa bo‘lishmaydi.", spill: "Sekinroq, sixlar sakrayapti", lost: "Shashlik sixsiz qoldi, mijoz esa oshsiz." },
    Shop { from: "Norin ekspress oshxonasidan", what: "bir kilo norin", cargo: "Taom", who: "f1", name: "Oshpaz", line: "Qo‘lda kesilgan. Uch soat kesdim, uch daqiqada yetkazing.", spill: "Sekinroq, norin chigallashyapti", lost: "Norin shunday chigallashdiki, uchini topib bo‘lmadi." },
    Shop { from: "Gulbahor gul do‘konidan", what: "bir quchoq atirgul", cargo: "Gullar", who: "f13", name: "Gulchi", line: "Suvdan endi oldim, so‘lib qolmasin. Hidlasangiz bo‘ladi, faqat hammasini emas.", spill: "Sekinroq, gullar egilyapti", lost: "Atirguldan faqat tikani qoldi." },
    Shop { from: "Varaq kitob do‘konidan", what: "bir quti kitob", cargo: "Kitoblar", who: "m23", name: "Kitobchi", line: "Ichida detektiv ham bor. O‘qib qo‘ysangiz, oxirini mijozga aytmang.", spill: "Sekinroq, kitoblar sochilyapti", lost: "Varaqlar shamolda uchdi. Detektivning oxirini endi hech kim bilmaydi." },
];
/// Who waits for it. `food`: only when it can be eaten
pub struct Client { pub who: &'static str, pub name: &'static str, pub line: &'static str, pub food: bool }
pub const CLIENTS: [Client; 8] = [
    Client { who: "m6", name: "Dasturchi", line: "Rahmat! Uch kundan beri birinchi marta quyoshni ko‘ryapman.", food: false },
    Client { who: "f9", name: "Talaba qiz", line: "Yotoqxonada yetti kishimiz, bittasiga buyurtma qilgandik. Rahmat!", food: true },
    Client { who: "f10", name: "Kelinchak", line: "Sekin! Qaynonam «o‘zing pishirdingmi» desa, ha deyman.", food: true },
    Client { who: "m4", name: "Qo‘riqchi", line: "Beshinchi qavatga chiqmang, lift yo‘q. Mana, o‘zim tushdim.", food: false },
    Client { who: "m1", name: "Nuroniy ota", line: "Bu ilovani nevaram o‘rnatdi. Endi o‘tin yorgani ham chaqirsa bo‘ladimi?", food: false },
    Client { who: "f15", name: "Xola", line: "Voy bolam, ozibsiz! Mana, yarmini o‘zingiz yeb keting.", food: true },
    Client { who: "f16", name: "Munira opa", line: "Tug‘ilgan kunimga o‘zimdan o‘zimga. Hammasi joyida ekan, rahmat!", food: false },
    Client { who: "m22", name: "Sanjar", line: "Ayni vaqtida! Mehmonlar eshikda, men esa oynada edim.", food: false },
];

/// The taxi that the player takes, when it has arrived
pub const DRIVERS: [&str; 5] = ["Yetib keldik. Yulduz qo‘ysangiz, beshtadan kam bo‘lmasin.", "Qisqa yo‘ldan keldim. Shuning uchun uzoqroq bo‘ldi.", "Xayr, sog‘ bo‘ling! Eshikni sekin yoping, u ham charchagan.", "Shu yer. Navigator boshqa narsa deyapti, lekin men tug‘ilganman bu yerda.", "Yetdik! Yo‘lda uxlab qoldingiz, uyg‘otgani ko‘nglim bo‘lmadi."];
/// No money for it. `{}`: how much there is
pub const POOR: [&str; 4] = ["Hisobingizda {}. Bu pulga faqat eshigini ochib-yopib beramiz.", "Hisobda {}. Haydovchi «duo bilan ham yuraman» demadi.", "Hisobda {}. Piyoda yurish sog‘liqqa foydali, bepul ham.", "Hisobda {}. Shu narxga yo‘lni og‘zaki tushuntirib bera olamiz."];

/// A message: a name of its own, when it may come, who writes, what. When: "" always; the name of a mission that was done; "taksi", "kuryer" after such a job; "boy": with a million; "yomgir", "tun", "surat"
pub const LETTERS: [[&str; 4]; 20] = [
    ["salom", "", "Jasur", "Yangi raqaming shu ekan-da. Saqlab qo‘ydim: «Qarz bermaydigan do‘stim»."],
    ["ish", "", "Dispetcher", "Shaharga haydovchi ham, kuryer ham kerak. Telefondagi «Ish»ga kiring. Bo‘sh turgan mashina zanglaydi."],
    ["ona", "", "Onam", "Ovqat yedingmi? Javob yozmasang ham bo‘ladi, baribir qo‘ng‘iroq qilaman."],
    ["non", "issiq-non", "Karim aka", "Bugungi non kechagidan ham issiq. Yo‘lingiz tushsa kiring, bittasini choy bilan ushlab turibman."],
    ["osh", "nahorgi-osh", "To‘lqin ota", "Bolam, juma kuni yana osh bor. Bu safar o‘zim uyg‘otaman: soat to‘rtda."],
    ["poyezd", "poyezdga-ulgur", "Dilnoza", "Poyezdga ulgurdim! Endi poyezdning o‘zi kechikyapti. Shuncha shoshganimiz qoldi."],
    ["tort", "toy-torti", "Zuhra opa", "Tort yetib bordi, kelin-kuyov tepasida tik turibdi. Beshik to‘yiga ham sizni chaqiraman."],
    ["poyga", "tungi-poyga", "Sardor", "Kecha yutganing tasodif edi. Revansh! Faqat avval benzinga qarz berib tur."],
    ["ogri", "ogrini-quv", "Jamshid", "Telefonlar joyida, rahmat. Bittasini senga arzon beraman, faqat ichida o‘g‘rining selfisi bor."],
    ["sir", "yashirin-kuzatuv", "Rustam", "Bu xabarni o‘qib bo‘lgach, yo‘q qiling. Telefonni emas, xabarni."],
    ["mahalla", "", "Mahalla guruhi", "Kimning mashinasi darvozam oldida turibdi? Oq rangda. Yigirma kishi «meniki emas» deb yozdi, mashina esa hamon turibdi."],
    ["taksi", "taksi", "Barno opa", "Bolam, raqamingizni dispetcherdan oldim. Qo‘shnimning qizi haqida gaplashgan edik-ku?"],
    ["kuryer", "kuryer", "Somsa Boss", "Mijoz «o‘n bitta somsa keldi» deyapti. O‘n ikkinchisi haqida hech narsa bilmaysiz, to‘g‘rimi?"],
    ["bank", "", "Bank", "Hurmatli mijoz! Hisobingizda pul bor. Qancha ekanini «Bank» ilovasida, o‘tirib oling-da, keyin ko‘ring."],
    ["yomgir", "yomgir", "Onam", "Yomg‘ir yog‘yapti, soyabon oldingmi? Olmagansan. Bu yerda turibdi, ko‘rib turibman."],
    ["tun", "tun", "Onam", "Soat necha bo‘ldi? Men uxlab qoldim, lekin uyg‘oqman."],
    ["boy", "boy", "Jasur", "Eshitdim, pulli bo‘libsan. Men seni boshidan hurmat qilardim, bilib qo‘y."],
    ["surat", "surat", "Nilufar", "Suratlaringni ko‘rdim. Shahar juda chiroyli chiqibdi. Sen ham orqada halaqit bermabsan."],
    ["choyxona", "", "Jasur", "Kechqurun choyxonaga kel. Hisobni kim to‘lashini o‘sha yerda hal qilamiz: sen."],
    ["usta", "", "Usta Komil", "Mashinangiz ertaga tayyor. Mashina qoldirmaganingizni bilaman, shunchaki odat."],
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::people::looks::WHO;
    #[test]
    fn everybody_exists_and_the_font_has_the_letters() {
        for id in FARES.iter().map(|f| f.who).chain(SHOPS.iter().map(|s| s.who)).chain(CLIENTS.iter().map(|c| c.who)) { assert!(WHO.iter().any(|w| w.id == id), "{id}"); }
        assert!(FARES.iter().all(|f| f.hi.contains("{}")) && POOR.iter().all(|p| p.contains("{}")));
        assert!(!include_str!("words.rs").contains(['\u{2bb}', '\u{2bc}'].map(|c| c).as_slice()));
        let mut ids: Vec<_> = LETTERS.iter().map(|l| l[0]).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), LETTERS.len());
    }
}
