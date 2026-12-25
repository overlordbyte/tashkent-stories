// What a prize is given for: id, name, text, goal, so'm, and how far the player is, in the same units as the goal. The same as windows/crates/game/src/feats/prizes.rs.
// `s`: { x: extras, money, times(id): how often a job or mission was done, of(key): a count }
import { CUPS, RAMPS } from './spots.js';

export const STORY = ['issiq-non', 'nahorgi-osh', 'poyezdga-ulgur', 'toy-torti', 'tungi-poyga', 'ogrini-quv', 'yashirin-kuzatuv'];
export const story = (s) => STORY.filter((m) => s.times(m) > 0).length, jumped = (x) => RAMPS.filter((r, i) => (x.ramps[i] || 0) >= r.goal).length;

export const PRIZES = [
  ['qadam', 'Birinchi qadam', 'Bir kilometr piyoda yuring', 1000, 20_000, (s) => s.of('walked')],
  ['sayyoh', 'Sayyoh', 'Oʻn kilometr piyoda yuring', 10_000, 150_000, (s) => s.of('walked')],
  ['haydovchi', 'Haydovchi', 'Oʻn kilometr mashina haydang', 10_000, 50_000, (s) => s.of('driven')],
  ['yol', 'Yoʻl ustasi', 'Yuz kilometr mashina haydang', 100_000, 500_000, (s) => s.of('driven')],
  ['tez', 'Shamoldek', 'Soatiga 200 kilometrga yeting', 200, 200_000, (s) => s.of('speed')],
  ['metro', 'Yer osti yoʻlovchisi', 'Metroda besh kilometr yuring', 5000, 50_000, (s) => s.of('metro')],
  ['osmon', 'Osmon ustasi', 'Vertolyot yoki samolyotda oʻn kilometr uching', 10_000, 300_000, (s) => s.of('flown')],
  ['baland', 'Bulutlarga yaqin', 'Uch yuz metr balandga chiqing', 300, 150_000, (s) => s.of('height')],
  ['desant', 'Desantchi', 'Parashyutda uch yuz metr tushing', 300, 150_000, (s) => s.of('glided')],
  ['qayiq', 'Kapitan', 'Qayiqda ikki kilometr suzing', 2000, 100_000, (s) => s.of('sailed')],
  ['suv', 'Suvchi', 'Besh yuz metr suzing', 500, 100_000, (s) => s.of('swum')],
  ['vazifa', 'Ish boshlandi', 'Birinchi topshiriqni bajaring', 1, 50_000, story],
  ['hikoya', 'Hammaga yordam berdi', 'Barcha topshiriqlarni bajaring', STORY.length, 2_000_000, story],
  ['taksi', 'Yulduzli taksichi', 'Oʻnta yoʻlovchini manziliga eltib qoʻying', 10, 300_000, (s) => s.times('taksi')],
  ['kuryer', 'Issiq yetkazdi', 'Oʻnta buyurtmani yetkazing', 10, 300_000, (s) => s.times('kuryer')],
  ['million', 'Birinchi million', 'Bir million soʻm ishlab toping', 1e6, 50_000, (s) => s.of('earned')],
  ['boy', 'Boyvachcha', 'Hisobingizda ellik million soʻm boʻlsin', 5e7, 1_000_000, (s) => s.money],
  ['uy', 'Oʻz uyim', 'Uy sotib oling', 1, 200_000, (s) => s.x.homes.length],
  ['biznes', 'Tadbirkor', 'Uchta biznes sotib oling', 3, 1_000_000, (s) => s.x.firms.length],
  ['kiyim', 'Yangi libos', 'Kiyim doʻkonidan bosh kiyim oling', 1, 30_000, (s) => +(s.x.wear.hat > 1)],
  ['somsa', 'Somsaxoʻr', 'Oʻnta somsa yeng', 10, 50_000, (s) => s.of('eaten')],
  ['piyola', 'Ziyrak koʻz', 'Oʻnta oltin piyola toping', 10, 200_000, (s) => s.x.cups.length],
  ['choynak', 'Choyxona xoʻjayini', 'Barcha oltin piyolalarni toping', CUPS.length, 5_000_000, (s) => s.x.cups.length],
  ['sakrash', 'Birinchi parvoz', 'Bitta tramplinni bajaring', 1, 50_000, (s) => jumped(s.x)],
  ['kaskad', 'Kaskadyor', 'Barcha tramplinlarni bajaring', RAMPS.length, 2_000_000, (s) => jumped(s.x)],
  ['uzoq', 'Qanotsiz', 'Mashinada qirq metr sakrang', 40, 300_000, (s) => s.of('leap')],
  ['ogri', 'Birovning mashinasi', 'Mashina olib qoching', 1, 20_000, (s) => s.of('stolen')],
  ['ustasi', 'Kalit kerak emas', 'Yigirma beshta mashina olib qoching', 25, 300_000, (s) => s.of('stolen')],
  ['kassa', 'Kassani oching', 'Doʻkonni tunang', 1, 30_000, (s) => s.of('robbed')],
  ['bank', 'Yostiq ostidan', 'Bankni tunang va politsiyadan qutuling', 1, 500_000, (s) => s.times('bank')],
  ['izquvar', 'Diqqat markazida', 'Uch yulduzga yeting', 3, 50_000, (s) => s.of('stars')],
  ['besh', 'Butun shahar qidiryapti', 'Besh yulduzga yeting', 5, 300_000, (s) => s.of('stars')],
  ['qochoq', 'Tutqich bermas', 'Politsiyadan besh marta qochib qutuling', 5, 300_000, (s) => s.of('escaped')],
  ['soat', 'Shaharlik', 'Ikki soat oʻynang', 7200, 100_000, (s) => s.of('time')],
  ['kun', 'Eski tanish', 'Oʻn soat oʻynang', 36_000, 1_000_000, (s) => s.of('time')],
].map(([id, name, text, goal, pay, now]) => ({ id, name, text, goal, pay, now }));
