// Everybody there is a model for. 51 grown-ups a player can be (all the same height, on the same skeleton) and four children for the street.
// [id, name, m/f, age, what they wear, hat]   hat: has their own headgear, so no doppi. Files: people/<id>.lod0|1|2.glb, the first one, the player until they choose, is person.*.
const LIST = [
  ['person', 'Abduraxmon', 'm', 23, 'Och jigarrang kurtka'], ['m31', 'Sardor', 'm', 22, 'Futbolka va shorti'], ['m1', 'Gʻofur ota', 'm', 62, 'Pidjak'], ['m2', 'Toʻlqin', 'm', 52, 'Nimcha'], ['m3', 'Jasur', 'm', 30, 'Kulrang kurtka'], ['m4', 'Rustam', 'm', 44, 'Koʻylak va shim'],
  ['m5', 'Otabek', 'm', 27, 'Sviter'], ['m6', 'Marlon', 'm', 25, 'Kapyushonli kurtka'], ['m7', 'Temur', 'm', 24, 'Qizil koʻylak'], ['m8', 'Bekzod', 'm', 26, 'Havorang koʻylak'], ['m9', 'Artur', 'm', 28, 'Qora futbolka'],
  ['m10', 'Javohir', 'm', 21, 'Sport kurtka'], ['m11', 'Sherzod', 'm', 33, 'Qora koʻylak va jinsi'], ['m12', 'Devid', 'm', 29, 'Jinsi kurtka'], ['m13', 'Ulugʻbek', 'm', 48, 'Rombli jilet'], ['m14', 'Karim', 'm', 31, 'Oq uzun koʻylak va doʻppi', 1],
  ['m15', 'Denis', 'm', 23, 'Koʻk futbolka'], ['m16', 'Aziz', 'm', 24, 'Kepka va xudi', 1], ['m17', 'Kris', 'm', 26, 'Kapyushon', 1], ['m18', 'Farruh', 'm', 35, 'Jigarrang xudi'], ['m19', 'Diyor', 'm', 32, 'Qora kostyum'],
  ['m20', 'Alisher', 'm', 30, 'Koʻk kostyum'], ['m21', 'Botir', 'm', 55, 'Jilet va shim'], ['m22', 'Sanjar', 'm', 28, 'Oq koʻylak'], ['m23', 'Hamid', 'm', 50, 'Galstuk va jinsi'], ['m24', 'Usta Komil', 'm', 38, 'Ishchi kombinezon', 1],
  ['m25', 'Shoxrux', 'm', 34, 'Qizil katakli koʻylak', 1], ['m26', 'Bogʻbon Vali', 'm', 45, 'Bogʻbon kiyimi'], ['m27', 'Doktor Anvar', 'm', 47, 'Shifokor xalati'], ['m28', 'Kapitan Nodir', 'm', 42, 'Uchuvchi formasi', 1], ['m29', 'Islom', 'm', 25, 'Sport kiyimi'], ['m30', 'Mirzo', 'm', 40, 'Jinsi koʻylak va kepka', 1],
  ['f1', 'Zuhra opa', 'f', 46, 'Oq roʻmol', 1], ['f2', 'Nilufar', 'f', 27, 'Jigarrang kamzul'], ['f3', 'Madina', 'f', 34, 'Uzun kardigan'], ['f4', 'Karina', 'f', 29, 'Kulrang jilet'], ['f5', 'Yulduz', 'f', 24, 'Pushti koʻylak'],
  ['f6', 'Shahnoza', 'f', 38, 'Sviter va yubka'], ['f7', 'Olga', 'f', 33, 'Charm kurtka'], ['f8', 'Lola', 'f', 26, 'Pushti kamzul'], ['f9', 'Sevara', 'f', 22, 'Futbolka va jinsi'], ['f10', 'Dilnoza', 'f', 31, 'Jigarrang koʻylak'],
  ['f11', 'Kamola', 'f', 21, 'Xudi va shorti'], ['f12', 'Gulnora', 'f', 36, 'Trikotaj kamzul'], ['f13', 'Feruza', 'f', 30, 'Koʻk bluzka'], ['f14', 'Anna', 'f', 25, 'Yashil futbolka'], ['f15', 'Barno opa', 'f', 53, 'Qizgʻish kostyum'],
  ['f16', 'Munira', 'f', 43, 'Kostyum va yubka'], ['f17', 'Doktor Laylo', 'f', 32, 'Shifokor xalati'], ['f18', 'Oshpaz Nargiza', 'f', 37, 'Oshpaz kiyimi', 1], ['f19', 'Zarina', 'f', 28, 'Sport kiyimi']];

/** Everybody a player can choose. */
export const PEOPLE = LIST.map(([id, name, sex, age, about, hat]) => ({ id, name, sex, age, about, hat: !!hat }));
/** Children: only in the street, never to choose, never to hurt. height in metres. */
export const KIDS = [{ id: 'k1', sex: 'f', height: 1.36 }, { id: 'k2', sex: 'f', height: 1.3 }, { id: 'k3', sex: 'm', height: 1.4 }, { id: 'k4', sex: 'm', height: 1.26 }];
/** All players are this tall, so that one set of hit areas fits everybody. */
export const HEIGHT = 1.78;
// 'person' stands for "nobody chosen" everywhere (saved games, other players), so he is never in the street.
const by = new Map(PEOPLE.map((p) => [p.id, p]));
export const known = (id) => by.has(id), who = (id) => by.get(id) || by.get('person');
export const gaitOf = (id) => (who(id).sex === 'f' ? 'f' : '');
/** What somebody wears on top: men without a hat of their own a doppi. */
export const wearOf = (id, hat = true) => { const p = who(id); return !hat || p.hat ? [] : p.sex === 'f' ? ['iroqi'] : [id === 'person' ? 'andijon' : 'doppi']; };
const path = (id) => (id === 'person' ? 'person' : `people/${known(id) || /^k\d$/.test(id) ? id : 'm1'}`);
export const lodsOf = (id) => [[0, 0], [1, 14], [2, 45]].map(([n, distance]) => ({ url: `${path(id)}.lod${n}.glb`, distance }));
/** The two light ones, for people who are not the player. */
export const farLods = (id, far = 16) => [{ url: `${path(id)}.lod1.glb`, distance: 0 }, { url: `${path(id)}.lod2.glb`, distance: far }];
