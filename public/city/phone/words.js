// What is said and written in the telephone and in the taxi driver's job: the words of the Windows game (windows/crates/game/src/phone/words.rs).

// Somebody who calls a taxi. {} in `hi` is the place they want to go to
export const FARES = [
  { who: 'm20', name: 'Alisher', hi: 'Assalomu alaykum! {}ga, iltimos. Majlisim boshlanib boʻlgan, lekin mensiz ham zerikarli.', talk: ['Navigator «toʻgʻriga» deydi. Hayotda esa hech kim toʻgʻriga yurmaydi.', 'Boshligʻim qoʻngʻiroq qilsa, tirbandlikdamiz deng. Yoʻl boʻsh boʻlsa ham.'], good: 'Rahmat, uka! Majlisga yetib keldim, endi undan chiqish yoʻlini topsam boʻldi.', bad: 'Yetib keldik, lekin kostyumim mendan bir bekat keyin keladi.' },
  { who: 'f15', name: 'Barno opa', hi: 'Assalomu alaykum, bolam. {}ga. Shoshmang, men yoshligimda shoshib boʻlganman.', talk: ['Oynani sal yoping, shamollab qolasiz. Men emas, siz.', 'Uylanganmisiz? Shunchaki soʻrayapman. Qoʻshnimning qizi bor, shunchaki.'], good: 'Qoʻlingiz dard koʻrmasin! Onangizga salom ayting, yaxshi tarbiya beribdilar.', bad: 'Voy, yuragim! Bolam, keyingi safar piyoda boraman, asabim butun qoladi.' },
  { who: 'm1', name: 'Gʻofur ota', hi: 'Vaalaykum assalom, bolam. {}ga eltib qoʻying, puli mendan, duosi ham mendan.', talk: ['Bu yerlar ilgari bogʻ edi. Keyin uy boʻldi, keyin buzildi. Endi kafe.', 'Tormozni sekin bosing, bolam. Mashina ham charchaydi.'], good: 'Umringizdan baraka toping. Besh yulduz qanday qoʻyiladi, nevaramdan soʻrayman.', bad: 'Omon yetdik, shukr. Yoʻl boʻyi faqat shuni soʻradim.' },
  { who: 'f9', name: 'Sevara', hi: 'Salom! {}ga. Imtihonga kechikyapman, hech boʻlmasa chiroyli kechikay.', talk: ['Javoblarni yoʻlda oʻqiyman. Silliq burilsangiz, uchinchi savolga ham yetaman.', 'Domla «kechikkan kirmasin» degan. Oʻzi ham hali kelmabdi.'], good: 'Zoʻr haydaysiz! Imtihondan oʻtsam, sizning ham hissangiz bor.', bad: 'Yodlaganlarimning hammasi orqa oʻrindiqqa toʻkilib qoldi.' },
  { who: 'm13', name: 'Ulugʻbek aka', hi: 'Assalomu alaykum. {}ga. Mashinam ustada, uch kundan beri «ertaga tayyor».', talk: ['Usta har kuni «kechga tayyor» deydi. Qaysi kechga, aytmaydi.', 'Sizniki yaxshi yurarkan. Ustangiz kim? Yoʻq, aytmang, unga ham navbat boʻlib ketadi.'], good: 'Rahmat! Shunaqa haydovchi boʻlsa, mashinam ustada tursa ham mayli.', bad: 'Endi ustaga birga boramiz shekilli.' },
  { who: 'f17', name: 'Doktor Laylo', hi: 'Assalomu alaykum. {}ga, navbatchilikka. Tinch haydasangiz, ishim koʻpaymaydi.', talk: ['Kamaringizni taqib oling. Bu maslahat bepul, qolganlari navbat bilan.', 'Bemorlarim «internetda oʻqidim» deydi. Internet qayerda oʻqigan ekan?'], good: 'Qon bosimim joyida, demak yaxshi haydovchisiz.', bad: 'Qon bosimingizni oʻlchatib turing. Meniki allaqachon koʻtarildi.' },
  { who: 'm25', name: 'Shoxrux', hi: 'Salom! {}ga. Toʻyga kechikyapman, hali ikkinchi qoʻshiq boʻlsa kerak.', talk: ['Toʻyonani uyda qoldiribman. Mayli, oʻzim sovgʻaman.', '«Besh daqiqa oʻtirib ketaman» dedim. Bunga hech kim ishonmadi.'], good: 'Rahmat! Siz ham yuring, osh hammaga yetadi.', bad: 'Toʻyda raqsga tushmasam ham boʻladi, shu yerda tushib boʻldim.' },
  { who: 'f12', name: 'Gulnora opa', hi: 'Assalomu alaykum. {}ga. Sumkamda tuxum bor, oʻttizta. Sanab olganman.', talk: ['Har chuqurda bittasi bilan xayrlashyapman.', 'Bozorda «sizga arzon» deyishdi. Hammaga shunday deyisharkan.'], good: 'Tuxumlar butun! Siz haydovchi emas, zargarsiz.', bad: 'Mayli, uydagilarga quymoq qilib beraman.' },
  { who: 'm28', name: 'Kapitan Nodir', hi: 'Assalomu alaykum. {}ga. Osmonda men kapitanman, bu yerda siz.', talk: ['Chapda bulut, oʻngda tirbandlik. Kamarni yechmang.', 'Samolyotda signal yoʻq. Osmon shuning uchun tinch boʻlsa kerak.'], good: 'Yumshoq qoʻnish! Bunday paytda yoʻlovchilar qarsak chaladi.', bad: 'Bu qoʻnish emas, silkinish boʻldi, kapitan.' },
  { who: 'm9', name: 'Artur', hi: 'Salom! {}ga, marhamat. Men oʻzbekcha oʻrganyapman: «boraversin» degani «toʻxtang» deganimi?', talk: ['Bir piyola choyga kirdim, uch soatdan keyin chiqdim. Ajoyib shahar.', 'Menga «yoʻq, rahmat» deyishni oʻrgatishdi. Mehmonda ishlamadi.'], good: 'Katta rahmat! Boraversin!', bad: 'Endi bilib oldim: «sekinroq» degan soʻz ham bor ekan.' },
];
export const JOLTS = [
  'Voy! Sekinroq, iltimos.',
  'Yoʻl qochib ketmaydi, shoshmang.',
  'Choyim ham, koʻnglim ham chayqalib ketdi.',
  'Tormozni avval oʻylab, keyin bosing.',
];
export const CRASHES = [
  'Hammasi joyida... Tirikmiz-ku.',
  'Bamper bampersiz qoldi shekilli.',
  'Bu yerda ustun borligini men ham bilmasdim.',
];
// The taxi that the player takes, when it has arrived
export const DRIVERS = [
  'Yetib keldik. Yulduz qoʻysangiz, beshtadan kam boʻlmasin.',
  'Qisqa yoʻldan keldim. Shuning uchun uzoqroq boʻldi.',
  'Xayr, sogʻ boʻling! Eshikni sekin yoping, u ham charchagan.',
  'Shu yer. Navigator boshqa narsa deyapti, lekin men tugʻilganman bu yerda.',
  'Yetdik! Yoʻlda uxlab qoldingiz, uygʻotgani koʻnglim boʻlmadi.',
];
// No money for it. {}: how much there is
export const POOR = [
  'Hisobingizda {}. Bu pulga faqat eshigini ochib-yopib beramiz.',
  'Hisobda {}. Haydovchi «duo bilan ham yuraman» demadi.',
  'Hisobda {}. Piyoda yurish sogʻliqqa foydali, bepul ham.',
  'Hisobda {}. Shu narxga yoʻlni ogʻzaki tushuntirib bera olamiz.',
];
// A message: a name of its own, when it may come, who writes, what. When: '' always; the id of a mission that was done; 'taksi', 'kuryer' after such a job; 'boy': with a million; 'yomgir', 'tun', 'surat'
export const LETTERS = [
  ['salom', '', 'Jasur', 'Yangi raqaming shu ekan-da. Saqlab qoʻydim: «Qarz bermaydigan doʻstim».'],
  ['ish', '', 'Dispetcher', 'Shaharga haydovchi ham, kuryer ham kerak. Telefondagi «Ish»ga kiring. Boʻsh turgan mashina zanglaydi.'],
  ['ona', '', 'Onam', 'Ovqat yedingmi? Javob yozmasang ham boʻladi, baribir qoʻngʻiroq qilaman.'],
  ['non', 'issiq-non', 'Karim aka', 'Bugungi non kechagidan ham issiq. Yoʻlingiz tushsa kiring, bittasini choy bilan ushlab turibman.'],
  ['osh', 'nahorgi-osh', 'Toʻlqin ota', 'Bolam, juma kuni yana osh bor. Bu safar oʻzim uygʻotaman: soat toʻrtda.'],
  ['poyezd', 'poyezdga-ulgur', 'Dilnoza', 'Poyezdga ulgurdim! Endi poyezdning oʻzi kechikyapti. Shuncha shoshganimiz qoldi.'],
  ['tort', 'toy-torti', 'Zuhra opa', 'Tort yetib bordi, kelin-kuyov tepasida tik turibdi. Beshik toʻyiga ham sizni chaqiraman.'],
  ['poyga', 'tungi-poyga', 'Sardor', 'Kecha yutganing tasodif edi. Revansh! Faqat avval benzinga qarz berib tur.'],
  ['ogri', 'ogrini-quv', 'Jamshid', 'Telefonlar joyida, rahmat. Bittasini senga arzon beraman, faqat ichida oʻgʻrining selfisi bor.'],
  ['sir', 'yashirin-kuzatuv', 'Rustam', 'Bu xabarni oʻqib boʻlgach, yoʻq qiling. Telefonni emas, xabarni.'],
  ['mahalla', '', 'Mahalla guruhi', 'Kimning mashinasi darvozam oldida turibdi? Oq rangda. Yigirma kishi «meniki emas» deb yozdi, mashina esa hamon turibdi.'],
  ['taksi', 'taksi', 'Barno opa', 'Bolam, raqamingizni dispetcherdan oldim. Qoʻshnimning qizi haqida gaplashgan edik-ku?'],
  ['kuryer', 'kuryer', 'Somsa Boss', 'Mijoz «oʻn bitta somsa keldi» deyapti. Oʻn ikkinchisi haqida hech narsa bilmaysiz, toʻgʻrimi?'],
  ['bank', '', 'Bank', 'Hurmatli mijoz! Hisobingizda pul bor. Qancha ekanini «Bank» ilovasida, oʻtirib oling-da, keyin koʻring.'],
  ['yomgir', 'yomgir', 'Onam', 'Yomgʻir yogʻyapti, soyabon oldingmi? Olmagansan. Bu yerda turibdi, koʻrib turibman.'],
  ['tun', 'tun', 'Onam', 'Soat necha boʻldi? Men uxlab qoldim, lekin uygʻoqman.'],
  ['boy', 'boy', 'Jasur', 'Eshitdim, pulli boʻlibsan. Men seni boshidan hurmat qilardim, bilib qoʻy.'],
  ['surat', 'surat', 'Nilufar', 'Suratlaringni koʻrdim. Shahar juda chiroyli chiqibdi. Sen ham orqada halaqit bermabsan.'],
  ['choyxona', '', 'Jasur', 'Kechqurun choyxonaga kel. Hisobni kim toʻlashini oʻsha yerda hal qilamiz: sen.'],
  ['usta', '', 'Usta Komil', 'Mashinangiz ertaga tayyor. Mashina qoldirmaganingizni bilaman, shunchaki odat.'],
];

// Places everybody knows: name, x, z
export const MARKETS = [
  ['Oloy bozori', 221, -810],
  ['Mirobod bozori', -404, 2233],
];
export const FAMOUS = [
  ['Amir Temur xiyoboni', 65, 139],
  ['Navoiy teatri', -704, 239],
  ['Shimoliy vokzal', 625, 2117],
  ['Mustaqillik maydoni', -813, -450],
  ['Tashkent City', -2544, -39],
  ['Paxtakor stadioni', -1624, -483],
  ['Navroʻz bogʻi', -1091, -1619],
  ['Moviy gumbazlar', -1022, 525],
  ['Minor masjidi', 272, -1748],
  ['Oybek chorrahasi', -474, 1460],
  ['Humo arenasi', -2326, 353],
  ['Magic City', -2898, 837],
  ['Bobur bogʻi', 1323, 159],
  ['Markaziy bogʻ', 1573, -146],
  ['Ashxobod bogʻi', 1847, 767],
  ['Seul bogʻi', -2274, 2373],
  ['Bolalar kutubxonasi', 842, -123],
];
