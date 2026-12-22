// The missions themselves: who, where, what is said, which steps. Text is Uzbek; places are [lon, lat].
// Steps are run by missions.js: talk, seat, go, race, chase, search, tail, photo. `time` = seconds allowed as a multiple of the planned drive.
export const PLACE = {
  chorsu: [69.2392, 41.3272], hastimom: [69.2394, 41.3360], xadra: [69.2446, 41.3246], city: [69.2493, 41.3115], teatr: [69.2713, 41.3090], vokzal: [69.2872, 41.2921], milliy: [69.2245, 41.3063],
  stadion: [69.2142, 41.2814], mustaqillik: [69.2700, 41.3152], minora: [69.2862, 41.3448], amir: [69.2805, 41.3099], eskijova: [69.2352, 41.3228], yunusobod: [69.2889, 41.3650], beshyogoch: [69.2405, 41.3010],
};
const ME = 'Siz';

export const MISSIONS = [
  { id: 'issiq-non', title: 'Issiq non', giver: 'Karim aka', look: 'm3', wear: ['doppi'], at: 'chorsu', where: 'Chorsu bozori', needs: [],
    talk: [['Karim aka', 'Assalomu alaykum, uka! Tandirdan endi uzdim, qoʻl kuydiradi.'], [ME, 'Vaalaykum assalom. Hidi Sergeligacha boribdi-ku!'], ['Karim aka', 'Haydovchim «besh daqiqada boraman» degandi. Kecha degandi. Uchta joy non kutyapti.'], [ME, 'Besh daqiqa bizda uzoq davom etadi. Mashinam shu yerda, manzilni ayting.'], ['Karim aka', 'Faqat nonni teskari qoʻymang, buvim koʻrsa ikkalamizni ham kechirmaydi.']],
    steps: [
      { type: 'seat', text: 'Mashinaga oʻtiring' },
      { type: 'go', to: 'hastimom', time: 1.35, text: 'Nonni **Hazrati Imom choyxonasiga** yetkazing', meet: 'm1', wear: ['doppi', 'chopon'], thanks: ['Choyxonachi', 'Hali issiq ekan, barakangizni bersin! Bir piyola choy ichib keting... ha, mayli, keyingi safar.'],
        lines: [[0.4, 'Karim aka', 'Bitta non kam chiqsa, demak siz yoʻlda yegansiz. Bilaman, hamma yeydi.']] },
      { type: 'go', to: 'xadra', time: 1.35, text: 'Nonni **Xadradagi oshxonaga** yetkazing', meet: 'f4', wear: ['atlas'], thanks: ['Oshpaz opa', 'Ayni vaqtida! Mehmonlar nonsiz oshga qoʻl urmay oʻtirishibdi.'] },
      { type: 'go', to: 'city', time: 1.3, text: 'Oxirgi nonni **Tashkent City kafesiga** yetkazing', meet: 'f2', thanks: ['Kafe egasi', 'Buni biz menyuda «artizan bread» deb yozamiz. Narxi oʻn barobar, taʼmi oʻsha.'] }],
    done: ['Karim aka', 'Uchalasi ham qoʻngʻiroq qildi, xursand. Haydovchim ham qoʻngʻiroq qildi: «yoʻldaman» deyapti.'] },

  { id: 'nahorgi-osh', title: 'Nahorgi osh', giver: 'Toʻlqin ota', look: 'm1', wear: ['doppi', 'chopon'], at: 'eskijova', where: 'Eski Joʻva', needs: ['issiq-non'],
    talk: [['Toʻlqin ota', 'Bolam, toʻxta! Milliy bogʻda nahorgi osh, mahalladan bir oʻzim qolib ketdim.'], [ME, 'Avtobusda bormaysizmi, ota?'], ['Toʻlqin ota', 'Avtobus kelguncha osh soviydi. Sovuq osh esa mehmonga hurmatsizlik!'], [ME, 'Gap yoʻq. Oʻtiring.']],
    steps: [
      { type: 'seat', text: '**Toʻlqin ota** bilan mashinaga oʻtiring', rider: true },
      { type: 'go', to: 'milliy', time: 1.2, text: 'Toʻlqin otani **Milliy bogʻdagi toʻyxonaga** osh sovimasdan yetkazing', drop: true, thanks: ['Toʻlqin ota', 'Umringdan baraka top! Karnay chalinyapti, demak osh hali qozonda.'],
        lines: [[0.1, 'Toʻlqin ota', 'Men ham yoshligimda tez haydaganman. Eshakda, lekin tez.'], [0.35, 'Toʻlqin ota', 'Uylanganmisan? Yoʻq? Oshda bir qoʻshnim bor, qizi vrach...'], [0.62, 'Toʻlqin ota', 'Hidini sezyapsanmi? Zigʻir yogʻi, devzira. Mehmon besh yuz kishi, «kichkina toʻy» deyishgan.'], [0.85, 'Toʻlqin ota', 'Keldik hisob! Kamar joyida, doʻppi joyida.']] }],
    done: ['Toʻlqin ota', 'Oshdan senga ham bir lagan olib qoʻydim. Qoʻshnimning qizi haqida ham gaplashib qoʻydim.'] },

  { id: 'poyezdga-ulgur', title: 'Poyezdga ulgur', giver: 'Dilnoza', look: 'f3', wear: ['atlas'], at: 'city', where: 'Tashkent City', needs: ['issiq-non'],
    talk: [['Dilnoza', 'Kechirasiz! Vokzalga olib borib qoʻya olasizmi? Taksi «yetib keldim» deb yozgan, oʻzi boshqa tumanda.'], [ME, 'Poyezd qachon?'], ['Dilnoza', 'Samarqandga, hozir joʻnaydi! Ertaga singlimning toʻyi. Kech qolsam, xolalarim yigirma yil gapiradi.'], [ME, 'Xolalar bilan hazillashib boʻlmaydi. Oʻtiring, kamarni taqing.']],
    steps: [
      { type: 'seat', text: '**Dilnoza** bilan mashinaga oʻtiring', rider: true },
      { type: 'go', to: 'vokzal', time: 1.1, text: 'Dilnozani **Toshkent vokzaliga** yetkazing', drop: true, thanks: ['Dilnoza', 'Ulgurdik! Rahmat, toʻyga siz ham keling. Bitta odam koʻp boʻlsa, hech kim sezmaydi!'],
        lines: [[0.12, 'Dilnoza', 'Singlim har daqiqada «qayerdasan?» deb yozyapti. Vokzaldaman dedim.'], [0.4, 'Dilnoza', 'Atlas koʻylagim tikilgan, soch turmagi yozilgan. Faqat men yoʻqman.'], [0.72, 'Dilnoza', 'Oz qoldi! Samarqandning noni yaxshiroq, lekin buni Chorsuda aytmang.']] }],
    done: null },

  { id: 'toy-torti', title: 'Toʻy torti', giver: 'Zuhra opa', look: 'f1', at: 'teatr', where: 'Navoiy teatri yonida', needs: ['issiq-non'], quietPolice: true,
    talk: [['Zuhra opa', 'Bolam, mana bu tortni koʻring. Besh qavat, bizning domdan bitta qavat past.'], [ME, 'Lifti ham bormi? Qayerga olib boray?'], ['Zuhra opa', 'Milliy bogʻ yonidagi toʻyxonaga. Sekin haydang, qattiq burilsangiz qulaydi. Yuqorida kelin-kuyov turibdi!'], [ME, 'Tuxum olib ketayotgandek haydayman.']],
    steps: [
      { type: 'seat', text: 'Tort orqa oʻrindiqda. Mashinaga oʻtiring' },
      { type: 'go', to: 'milliy', time: 1.6, cargo: 'Tort', text: 'Tortni **Milliy bogʻdagi toʻyxonaga** butun yetkazing', meet: 'm4', wear: ['iroqi'], thanks: ['Toʻyxona egasi', 'Voy, butun kelibdi! Oʻtgan safargisi lagʻmonga oʻxshab kelgandi.'],
        lines: [[0.03, 'Zuhra opa', 'Telefon qildim, bolam: tormozni ham sekin bosing!'], [0.5, 'Zuhra opa', 'Yana men. Barmoq bilan krem tatib koʻrmadingizmi? Ovozingizdan bilaman.']] }],
    done: null },

  { id: 'tungi-poyga', title: 'Tungi poyga', giver: 'Sardor', look: 'm2', at: 'stadion', where: 'Bunyodkor stadioni', needs: ['poyezdga-ulgur', 'toy-torti'], night: 2, quietPolice: true,
    talk: [['Sardor', 'Shu Cobalt senikimi? Nexiyamni koʻr: motorini oʻzim yigʻganman, oynasini amakim.'], [ME, 'Ortidagi «Sekin haydang, onam kutyapti» yozuvi-chi?'], ['Sardor', 'U onamniki, tegma. Beshyogʻochgacha poyga: hamma nuqtadan oʻtasan, birinchi kelgan pulni oladi.'], [ME, 'Kelishdik. Yutqazgan somsaga ham toʻlaydi.']],
    steps: [
      { type: 'seat', text: 'Mashinaga oʻtiring' },
      { type: 'race', via: [], to: 'beshyogoch', rival: { car: 'nexia', name: 'Sardor', look: 'm2', color: '#a81f1f' }, text: '**Sardordan** oldin marraga yeting' }],
    done: ['Sardor', 'Tan olaman, yutding. Pul halol seniki. Benzin yomon ekan, boʻlmasa koʻrarding!'] },

  { id: 'ogrini-quv', title: 'Oʻgʻrini quv', giver: 'Jamshid', look: 'm1', at: 'hastimom', where: 'Hazrati Imom', needs: ['tungi-poyga'], quietPolice: true,
    talk: [['Jamshid', 'Ushlang! Doʻkonimdan telefonlarni olib qochdi, anavi Ticoda!'], [ME, 'Ticoda? Telefonlar sigʻibdimi?'], ['Jamshid', 'Tico hamma narsani sigʻdiradi! Bir marta divan koʻchirganmiz. Tez boʻling, burchakdan chiqib ketyapti!'], [ME, 'Shu yerda kuting. Choy qoʻyib turing.']],
    steps: [
      { type: 'seat', text: 'Tez mashinaga oʻtiring', time: 25 },
      { type: 'chase', car: 'tico', color: '#d9d4c4', name: 'Tico', look: 'm4', text: '**Ticoga** yopishib haydang yoki urib toʻxtating', places: ['chorsu', 'minora', 'amir', 'city', 'beshyogoch', 'yunusobod', 'milliy'] },
      { type: 'search', text: 'Ticoga yaqinlashib **telefonlarni oling**', button: 'Telefonlarni olish' },
      { type: 'go', to: 'hastimom', text: 'Telefonlarni **Jamshidga** qaytaring', giver: true }],
    done: ['Jamshid', 'Hammasi joyida! Bu sizniki, halolingiz boʻlsin. Choy ham sovib qolmadi.'] },

  { id: 'yashirin-kuzatuv', title: 'Yashirin kuzatuv', giver: 'Rustam', look: 'm3', wear: ['doppi'], at: 'minora', where: 'Teleminora', needs: ['ogrini-quv'], night: 1, quietPolice: true,
    talk: [['Rustam', 'Jamshidning ishini eshitdim. Mahallada sir yoʻq, faqat kechroq bilinadigan gap bor.'], [ME, 'Xoʻsh, kim oladi oʻsha telefonlarni?'], ['Rustam', 'Kulrang Nexia haydaydigan odam. Hozir uchrashuvga ketyapti. Orqasidan boring, lekin sezib qolmasin.'], [ME, 'Toshkentda kulrang Nexia... Oson topiladi-da.'], ['Rustam', 'Belgilab qoʻydim. Kim bilan uchrashsa, suratga oling. Qolganini oʻzim hal qilaman.']],
    steps: [
      { type: 'seat', text: 'Mashinaga oʻtiring' },
      { type: 'tail', car: 'nexia', color: '#7d8286', name: 'Nexia', look: 'm4', via: [], to: 'amir', text: '**Nexiani** kuzating: yaqin bormang, yoʻqotib ham qoʻymang', lines: [[0.15, 'Rustam', 'Yaxshi ketyapsiz. Bir-ikki mashina masofa saqlang.'], [0.4, 'Rustam', 'Kinoda bunday paytda gazeta teshib qarashadi. Siz qilmang, rul bor.'], [0.7, 'Rustam', 'Xiyobonga ketyapti. Shoshmang.']] },
      { type: 'photo', look: 'm2', text: 'Yaqinroq borib **uchrashuvni suratga oling**', button: 'Suratga olish' }],
    done: ['Rustam', 'Surat keldi, yuzi aniq. Ramkaga solsa boʻladi! Yana qoʻngʻiroq qilaman.'] },
];
