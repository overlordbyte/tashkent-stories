// What people shout: the 75 lines chosen by Abduraxmon on 24 Dec 2026 (numbers as in the list), and the older ones without a number.
// say: situations a line belongs to. bad: swearing, never said by children and left out when it is switched off in the settings.
// fits(c): who may say it and to whom. c = { sex, age, kind, mine, target, hit, lame, close, fast, zebra, green, sun }:
//   mine, target: car models of the speaker and of the other one; hit: speed of the blow in m/s; lame: the car no longer runs;
//   close: a hair's breadth; fast: over 50 km/h; zebra: on the road by a stop line; green: green light ahead; sun: a dry day.
const man = (c) => c.sex === 'm' && c.age >= 24, elder = (c) => c.age >= 28;
export const LINES = [
  // a car nearly runs a walker over
  { n: 1, say: 'near', kid: true, t: 'Koʻzingga qarab yursang boʻlmaydimi?!' },
  { n: 2, say: 'near', t: 'Pravani sotib olganmisan?' },
  { n: 3, say: 'near', t: 'Koʻzingga qarab yur, harp!' },
  { n: 4, say: 'near', bad: true, t: 'Buvingni *#**@)(!' },
  { n: 5, say: 'near', bad: true, t: 'Blyat! Yuragim chiqib ketdi!' },
  { n: 6, say: 'near', kid: true, t: 'Zebra senga bezakmi, a?!', fits: (c) => c.zebra },
  { n: 7, say: 'near', kid: true, t: 'Tormoz degan narsani eshitganmisan?' },
  { n: 8, say: 'near', t: 'Ukajon, bu yoʻl, Need for Speed emas!', fits: (c) => c.fast && elder(c) },
  { n: 9, say: 'near', kid: true, t: 'Voy oʻlay, oyimga aytaman seni!', fits: (c) => c.age < 30 },
  { n: 10, say: 'near', t: 'Pravang Telegramdan olinganmi?' },
  { n: 11, say: 'near', kid: true, t: 'Hoy, koʻr! Men odamman, konus emasman!' },
  { n: 12, say: 'near', t: 'Shoshma, narigi dunyoga ulgurasan!', fits: (c) => c.fast },
  { n: 51, say: 'near', bad: true, t: 'Ты чё, ох#*л?! Koʻzing bormi?!' },
  { n: 52, say: 'near', bad: true, t: 'Бл*#ть, tormozni bos, tormozni!' },
  { n: 53, say: 'near', bad: true, t: 'Куда прёшь, су#*?!' },
  { n: 54, say: 'near', bad: true, t: 'Ё# твою... oyogʻimni bosding-ku!', fits: (c) => c.close },
  { n: 55, say: 'near', bad: true, t: 'Е#*ть, oʻlib qolay dedim!' },
  { n: 56, say: 'near', bad: true, t: 'Pravangni sotgan odamni ham &#^*!' },
  { n: 57, say: 'near', bad: true, t: 'Пи#*ец, bugun tugʻilgan kunim edi-ya!' },
  // drivers among themselves. honked: somebody behind sounds the horn; jam: the one in front does not move; cut: somebody pushed in; red: ran a red light
  { n: 13, say: 'honked', t: 'Signalni bosaverma, uchib ketolmayman-ku!' },
  { n: 14, say: 'cut', t: 'Povorotnik pullik emas, yoq uni!' },
  { n: 15, say: 'cut jam red', t: 'Kim senga rul berdi oʻzi?' },
  { n: 16, say: 'jam slow', t: 'Velosiped haydasang boʻlmaydimi, brat?' },
  { n: 17, say: 'cut jam', t: 'Yoʻl otangnikimi?!' },
  { n: 18, say: 'jam', t: 'Yur endi, yashildan ham yashili boʻlmaydi!', fits: (c) => c.green },
  { n: 19, say: 'cut red', t: 'Avtomaktabda dars qoldirganmisan?' },
  { n: 20, say: 'cut jam slow red', t: 'Ticoʼda yurib, oʻzini Ferrarida deb oʻylaydi!', fits: (c) => c.target === 'tico' },
  { n: 21, say: 'cut drag', t: 'Qani, chetga chiq, gaplashamiz!' },
  { n: 22, say: 'cut', bad: true, t: 'Suka, qayerga tiqilyapsan?!' },
  { n: 58, say: 'honked', bad: true, t: 'Да по#*й menga signaling!' },
  { n: 59, say: 'red', bad: true, t: 'Ты чё, е#*нутый?! Qizilda yuryapsan!' },
  { n: 60, say: 'cut', bad: true, t: 'Povorotnik qani, д#лб...б?!' },
  { n: 61, say: 'cut jam red', bad: true, t: 'Haydashingni &#^*, piyoda yur!' },
  { n: 62, say: 'cut jam slow red', bad: true, t: 'Б#*, yana shu Damaschi!', fits: (c) => c.target === 'damas' },
  { n: 63, say: 'cut jam slow', bad: true, t: 'Rulni qoʻyib, eshak min, м#дила!' },
  // the player has hit the speaker's car
  { n: 23, say: 'crash', t: 'Kreditini hali toʻlamaganman-ku!' },
  { n: 24, say: 'crash', bad: true, t: 'Bamper kecha boʻyalgandi, bla!' },
  { n: 25, say: 'crash', t: 'Ey, buni kim toʻlaydi endi?!' },
  { n: 26, say: 'crash', t: 'Qaynotamning mashinasi edi bu!', fits: man },
  { n: 27, say: 'crash police', t: 'Boʻldi, GAI chaqiraman!' },
  { n: 28, say: 'crash', t: 'Bitta zarbada Cobalt Matizga aylandi!', fits: (c) => c.mine === 'cobalt' && c.hit > 6 },
  { n: 29, say: 'crash', t: 'Xotinim meni oʻldiradi endi...', fits: man },
  { n: 30, say: 'crash settle', t: 'Kel, kelishamiz, akang ham odam.', fits: (c) => man(c) && c.kind > 0.45 },
  { n: 64, say: 'crash', bad: true, t: 'Ни х#* себе! Eshigim qani?!', fits: (c) => c.hit > 6 },
  { n: 65, say: 'crash', bad: true, t: 'Ну пи#*ец, kredit yana 4 yil bor edi!' },
  { n: 66, say: 'crash', bad: true, t: 'Ты чё наделал, с#ка?! Yangi boʻyatgandim!' },
  { n: 67, say: 'crash settle', bad: true, t: 'Х#*ня, polirovkada ketadi... yoʻq, ketmaydi.', fits: (c) => c.hit < 6 && !c.lame },
  { n: 68, say: 'crash', bad: true, t: 'За#*ись! Endi avtobusda yuraman!', fits: (c) => c.lame },
  // a quarrel face to face and fists
  { n: 31, say: 'shout fight', t: 'Kimligimni bilasanmi oʻzi?' },
  { n: 32, say: 'shout', t: 'Sen kimga gapiryapsan, a?!' },
  { n: 33, say: 'shout fight', t: 'Hozir akamlarni chaqiraman!' },
  { n: 34, say: 'shout', t: 'Qaysi mahalladansan, bola?', fits: elder },
  { n: 35, say: 'fight', t: 'Ushla, telefonimni ushlab tur!' },
  { n: 36, say: 'fight', t: 'Bir ursam, Chirchiqdan topasan oʻzingni!' },
  { n: 37, say: 'hurt', t: 'Ey, yuzga urma, ertaga toʻyim bor!', fits: (c) => c.age < 40 },
  { n: 38, say: 'giveup', t: 'Boʻldi-boʻldi, hazillashdim, aka!' },
  { n: 69, say: 'shout leave', bad: true, t: 'Иди на х#*, boʻldimi?!' },
  { n: 70, say: 'shout', bad: true, t: 'Slysh, ты кто такой, бл#?!' },
  { n: 71, say: 'fight', bad: true, t: 'Hozir seni *#**@)( qilaman!' },
  { n: 72, say: 'leave', bad: true, t: 'Пошёл ты... choyxonada gaplashamiz!' },
  // the player drives away in the speaker's car
  { n: 39, say: 'thief', t: 'Ey! Ichida somsam qoldi!' },
  { n: 40, say: 'thief', t: 'Benzini yoʻq, uzoqqa ketolmaysan!' },
  { n: 41, say: 'thief', t: 'Hech boʻlmasa bolalar oʻrindigʻini tashlab ket!' },
  { n: 42, say: 'thief', bad: true, t: 'Oʻgʻri! Ushlanglar oʻsha gʻar...ni!' },
  { n: 74, say: 'thief', bad: true, t: 'Верни тачку, г#ндон! Ichida osh bor edi!' },
  // gun: a gun is shown to the speaker; shots: shots are heard
  { n: 43, say: 'gun shots', kid: true, t: 'Voy onajon, qochdik!' },
  { n: 44, say: 'gun shots', t: 'Men hech narsa koʻrmadim, aka!' },
  { n: 45, say: 'gun', t: 'Ol, hamyonni ol, faqat pasportni qaytar!' },
  { n: 46, say: 'gun shots', t: 'Non olishga chiqqandim-a, shunchaki non!' },
  { n: 73, say: 'gun shots', bad: true, t: 'Ё#аный в рот, qochdik!' },
  { n: 75, say: 'gun shots', bad: true, t: 'Да ну на х#*, men uyga ketdim!' },
  // the ordinary street. stare: the player stands and looks; way: stands in the way; jog: runs past; ask: just there
  { n: 47, say: 'stare', kid: true, t: 'Nimaga qarayapsan, kinomi bu?' },
  { n: 48, say: 'way', t: 'Choyxonaga kech qoldim, yoʻl ber!', fits: man },
  { n: 49, say: 'jog', t: 'Bu issiqda faqat jinnilar yuguradi.', fits: (c) => c.sun },
  { n: 50, say: 'ask', t: 'Aka, 5 ming bormi? Ertaga beraman, rost.' },
  // older lines, for situations the list does not cover
  { say: 'near', kid: true, t: 'Voy!', w: 0.2 }, { say: 'near', kid: true, t: 'Sal qoldi-ya!', w: 0.2 },
  { say: 'drag', t: 'Chiq bu yoqqa!' }, { say: 'drag', t: 'Tush, gaplashamiz!' }, { say: 'fight', t: 'Oʻzing qidirding!', w: 0.4 },
  { say: 'again', t: 'Yana senmi?!' }, { say: 'again', t: 'Seni eslab qolganman!' }, { say: 'again', t: 'Oʻtgan safar yetmadimi?' },
  { say: 'flee', kid: true, t: 'Voy, yordam beringlar!' }, { say: 'flee', kid: true, t: 'Tegmang menga!' }, { say: 'flee', kid: true, t: 'Qochinglar!' },
  { say: 'giveup', t: 'Yetar, taslimman!', w: 0.6 }, { say: 'hurt', t: 'Voy, tishim!', w: 0.4 }, { say: 'won', t: 'Endi bilib qoʻy!' }, { say: 'won', t: 'Boshqa qilma!' },
  { say: 'leave', t: 'Mayli, bu safar kechirdim.', w: 0.6 }, { say: 'leave', t: 'Vaqtim yoʻq sen bilan.', w: 0.6 }, { say: 'settle', t: 'Mayli, bu safar kechirdim.', w: 0.6 },
  { say: 'police', t: 'Politsiyaga qoʻngʻiroq qilyapman!' }, { say: 'police', t: 'Raqamingizni yozib oldim!' },
  { say: 'sorry', t: 'Uzr, men aybdorman!' }, { say: 'sorry', t: 'Kechirasiz, koʻrmay qoldim!' }, { say: 'fire', kid: true, t: 'Yonyapti! Qochinglar!' },
  { say: 'hello', kid: true, t: 'Assalomu alaykum!' }, { say: 'hello', t: 'Yaxshimisiz?' }, { say: 'hello', kid: true, t: 'Salom, qalaysiz?' }, { say: 'hello', t: 'Hormang!' },
  { say: 'calmdown', t: 'Qoʻyinglar, uyat boʻladi!' }, { say: 'calmdown', t: 'Bas qilinglar!' },
].map((l) => ({ ...l, say: l.say.split(' ') }));

export const isChild = (p) => !!p && (p.child === true || p.age < 18);
const REST = 240; // seconds before a line may come back, while another one fits

/** pick(situation, person, context, now) -> a line of LINES, or null when nothing fits. The same line does not return soon; context.rare: rather say nothing. */
export function createLines({ swear = true, rnd = Math.random } = {}) {
  const heard = new Map(), last = new WeakMap();
  const me = { swear, heard, pick(say, p, ctx = {}, now = 0) {
    const child = isChild(p), c = { sex: p.sex, age: p.age, kind: p.traits?.kind ?? 0.5, ...ctx };
    const all = LINES.filter((l) => l.say.includes(say) && (child ? l.kid && !l.bad : !l.bad || me.swear) && (!l.fits || l.fits(c))); if (!all.length) return null;
    const ago = (l) => now - (heard.get(l) ?? -1e9); let fit = all.filter((l) => ago(l) > REST && last.get(p) !== l); if (!fit.length) { all.sort((a, b) => ago(b) - ago(a)); if (ago(all[0]) < (c.rare ? REST : 20)) return null; fit = [all[0]]; }
    const w = fit.map((l) => (l.w ?? 1) * (l.fits ? 1.5 : 1)); let r = rnd() * w.reduce((a, b) => a + b, 0), i = 0; while (i < fit.length - 1 && (r -= w[i]) > 0) i++;
    heard.set(fit[i], now); last.set(p, fit[i]); return fit[i]; } };
  return me;
}
