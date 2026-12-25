// What is sold in the places and for how much. The same words and prices as windows/crates/game/src/places/keep.rs; prices of homes, businesses and clothes are checked by the server too (extras/save.js). No three.js, no DOM.
import { HOUSES, TRADES, income, full, freshExtras } from '../extras/save.js';

// name, price, a word of the seller, colour. The number in the list is what extras.wear keeps
const OWN = 'Oʻzimniki', list = (l) => l.map(([name, price, about = '', rgb = null]) => ({ name, price, about, rgb }));
const cloth = (p) => [[OWN, 0], ['Oq', p, '', [0xe8, 0xe6, 0xe0]], ['Qora', p, '', [0x18, 0x19, 0x1c]], ['Kulrang', p, '', [0x6d, 0x70, 0x76]], ['Qizil', p, '', [0xb0, 0x1c, 0x22]], ['Olcha', p, '', [0x5e, 0x14, 0x24]], ['Yashil', p, '', [0x2a, 0x70, 0x40]], ['Havorang', p, '', [0x5b, 0x9b, 0xcf]], ['Toʻq koʻk', p, '', [0x1a, 0x2c, 0x5a]], ['Sariq', p, '', [0xe0, 0xae, 0x24]], ['Jigarrang', p, '', [0x5c, 0x3b, 0x24]]];
export const SLOTS = {
  hat: { name: 'Bosh kiyim', things: list([[OWN, 0], ['Boshyalang', 0, 'Shamol bepul'], ['Chust doʻppisi', 45_000, 'Toʻyga ham, qarz soʻrashga ham yaraydi'], ['Andijon doʻppisi', 55_000, 'Qalampir gulli, lekin achchiq emas'], ['Iroqi doʻppi', 70_000, 'Qoʻlda tikilgan, kimning qoʻli sir'], ['Kepka', 60_000, 'Teskari kiyish alohida pul emas'], ['Toʻqilgan shapka', 45_000, 'Buvim toʻqigan, ellik dona'], ['Quloqchin', 150_000, 'Qaynona gapini eshittirmaydi'], ['Moʻynali telpak', 180_000, 'Ichida bosh boʻlsa, yana issiqroq'], ['Somon shlyapa', 75_000, 'Echkidan ehtiyot qiling']]) },
  glasses: { name: 'Koʻzoynak', things: list([[OWN, 0], ['Qora koʻzoynak', 60_000, 'Qarz egasi tanimaydi'], ['Uchuvchi koʻzoynagi', 120_000, 'Samolyot alohida sotiladi'], ['Dumaloq koʻzoynak', 90_000, 'Kitob oʻqigandek koʻrinasiz'], ['Qizil gardishli', 75_000, 'Uyda yoʻqolsa, darrov topiladi']]) },
  bag: { name: 'Sumka', things: list([[OWN, 0], ['Yelka sumka', 140_000, 'Oʻn kilo semichka sigʻadi'], ['Katak bozor sumkasi', 90_000, 'Yirtilmaydi, uyalmaydi']]) },
  shirt: { name: 'Koʻylak rangi', things: list(cloth(40_000)) }, trousers: { name: 'Shim rangi', things: list(cloth(45_000)) }, shoes: { name: 'Poyabzal rangi', things: list(cloth(60_000)) },
  hair: { name: 'Soch rangi', things: list([[OWN, 0], ['Qora', 35_000, '', [0x16, 0x13, 0x12]], ['Jigarrang', 35_000, '', [0x4c, 0x2e, 0x1b]], ['Malla', 35_000, '', [0x8f, 0x4a, 0x22]], ['Tilla', 35_000, '', [0xc2, 0x98, 0x54]], ['Kumush', 35_000, '', [0xb4, 0xb4, 0xb2]], ['Koʻk', 45_000, '', [0x26, 0x5c, 0xb0]], ['Pushti', 45_000, '', [0xc8, 0x4c, 0x86]]]) },
  beard: { name: 'Soqol va moʻylov', things: list([[OWN, 0], ['Moʻylov', 25_000, 'Amakingizga oʻxshab qolasiz'], ['Echki soqol', 25_000, 'Echkidan ruxsat olingan'], ['Toʻliq soqol', 30_000, 'Non ushogʻi uchun joy bor'], ['Uch kunlik soqol', 20_000, 'Uch kun kutish shart emas']]) },
};
/** The first six are sold as things and stay, the last two are the barber's work and are paid each time */
export const SHELVES = ['hat', 'glasses', 'bag', 'shirt', 'trousers', 'shoes'], CHAIR = ['hair', 'beard'];

/** good: how much health it brings; line: what the seller says. The stall with the same number makes it best, and a fifth cheaper */
export const MENU = [
  { name: 'Somsa', about: 'Bir cheti kuygan, u bepul', price: 9_000, good: 20, line: 'Ehtiyot boʻling, issiq! Kuyib qolgani tekin, kuygan til uchun javob bermaymiz.' },
  { name: 'Osh', about: 'Bir kosa, goʻshti bilan', price: 35_000, good: 100, line: 'Goʻshti qani deysizmi? Guruchning tagida, uyalib yotibdi.' },
  { name: 'Lagʻmon', about: 'Uzunligi bir metr', price: 28_000, good: 45, line: 'Bitta xamirdan. Oxirini topsangiz, xabar bering.' },
  { name: 'Koʻk choy', about: 'Bir choynak', price: 4_000, good: 10, line: 'Choy issiq, suhbat bepul. Siyosat haqida boʻlsa, qoʻshimcha haq olamiz.' },
  { name: 'Shashlik', about: 'Ikki six, piyozi bilan', price: 18_000, good: 30, line: 'Tutuni koʻzga, goʻshti ogʻizga. Adashtirmang.' },
];
export const dish = (i, stall) => (i === stall ? (MENU[i].price * 4) / 5 : MENU[i].price);
/** A somsa for the way, how many fit in the bag, and what one brings */
export const PACKED = 10_000, BAGFUL = 5, SNACK = 25;
export const ABOUT_HOUSE = [
  'Bitta xona, bitta deraza. Suvi haftada ikki marta mehmonga keladi.',
  'Ikki xona. Qoʻshni chindan jim, chunki dachada.',
  'Uch xona. Balkonda velosiped, banka va orzular uchun joy bor.',
  'Hamma joyi oq. Ichkariga paypoq bilan kiriladi, choy koʻchada ichiladi.',
  'Hovli, tandir va tok. Tandirga qoʻshnilar navbatda turibdi.',
  'Hovuz, ayvon, oʻn ikki xona. Televizor pultini topish uchun yoʻlboshchi kerak.',
];
export const ABOUT_TRADE = [
  { what: 'Choyxona', about: 'Mijoz koʻp, hammasi bitta choynak bilan uch soat oʻtiradi.' },
  { what: 'Novvoyxona', about: 'Hidi butun koʻchani uygʻotadi. Budilnik kerak emas.' },
  { what: 'Avtomoyka', about: 'Har yuvishdan keyin yomgʻir yogʻadi. Ish toʻxtamaydi.' },
  { what: 'Gul doʻkoni', about: 'Kechikkan erlar tufayli savdo kechqurun zoʻr.' },
  { what: 'Kiyim doʻkoni', about: 'Kelin tanlaydi, kuyov toʻlaydi, qaynona qaytaradi.' },
];
/** A shop that was robbed opens again after so many seconds of play */
export const CLOSED = 900;

// ---------- questions about what is kept (x: extras)
export { HOUSES, TRADES, income, full, freshExtras };
export const has = (x, slot, i) => SLOTS[slot].things[i].price === 0 || x.has.includes(`${slot}-${i}`), wears = (x, slot) => (SLOTS[slot].things[x.wear[slot]] ? x.wear[slot] : 0);
export const owns = (x, p) => (p.kind === 'home' ? x.homes.includes(p.n) : p.kind === 'firm' && x.firms.some((f) => f.n === p.n));
export const till = (x, n) => { const f = x.firms.find((q) => q.n === n); return f ? Math.floor(Math.min(full(n), Math.max(0, f.till))) : 0; };
/** Seconds until this shop opens again */
export const shut = (x, p) => Math.min(CLOSED, Math.max(0, (x.shut[p.key] || 0) - x.clock));
