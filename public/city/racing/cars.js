// Which cars may race, sorted into classes, with the numbers for the bars in the garage.
export const CLASSES = [
  { value: 'any', label: 'Istalgan mashina' }, { value: 'super', label: 'Superkarlar', types: ['superkar'] }, { value: 'sport', label: 'Sport mashinalar', types: ['sport', 'kabriolet'] }, { value: 'city', label: 'Oddiy mashinalar', types: ['sedan', 'hetchbek', 'universal'] },
  { value: 'jeep', label: 'Jip va pikaplar', types: ['jip', 'krossover', 'pikap'] }, { value: 'big', label: 'Avtobus va yuk mashinalari', types: ['avtobus', 'yuk', 'fura', 'furgon', 'miniven'] }, { value: 'moto', label: 'Mototsikllar', types: ['motosikl'] },
];
const OLD = { cobalt: ['sedan', 170], nexia: ['sedan', 173], tico: ['hetchbek', 142], bus: ['avtobus', 84], jawa: ['motosikl', 117] }; // the Chazor stays out: its licence is non-commercial
export const COLORS = ['#c8102e', '#f2b705', '#f4f5f7', '#15171c', '#1668c7', '#18a558', '#ff6a13', '#7a3cc2', '#8d949c'];
const clamp = (v) => Math.min(1, Math.max(0.05, v));

export async function loadCars(root) {
  const get = (f) => import(/* webpackIgnore: true */ /* turbopackIgnore: true */ root + 'car/' + f), [{ CARS }, extra] = await Promise.all([get('car.js'), get('catalog.js').catch(() => ({}))]), list = [];
  for (const [id, c] of Object.entries(CARS)) {
    if (c.pedal) continue; const q = extra.CATALOG?.[id], o = OLD[id]; if (!(q ? q.done : o)) continue; const S = c.spec, e = S.engine, watts = e ? Math.max(...e.curve.map(([r, n]) => r * n * 0.10472)) : S.electric?.power || 6e4;
    const top = q?.top || o[1], perTon = watts / S.mass; // W/kg, about m/s2 at 1 m/s
    list.push({ id, name: q?.name || c.name, type: q?.type || o[0], top, bike: !!c.bike, bars: { Tezlik: clamp(top / 400), Tezlanish: clamp(Math.sqrt(perTon / 560)), Tutish: clamp(((S.tyre?.mu ?? S.mu ?? 0.95) - 0.7) / 0.75), Vazn: clamp(Math.sqrt(S.mass / 17000)) }, rank: perTon });
  }
  list.sort((a, b) => b.rank - a.rank);
  const of = (cls) => { const t = CLASSES.find((c) => c.value === cls)?.types; return t ? list.filter((c) => t.includes(c.type)) : list; };
  const NAMES = { sedan: 'Sedan', hetchbek: 'Hetchbek', universal: 'Universal', krossover: 'Krossover', jip: 'Jip', sport: 'Sport kupe', superkar: 'Superkar', kabriolet: 'Kabriolet', pikap: 'Pikap', miniven: 'Miniven', furgon: 'Furgon', avtobus: 'Avtobus', yuk: 'Yuk mashinasi', fura: 'Fura', motosikl: 'Mototsikl' };
  return { list, of, label: (t) => NAMES[t] || '', classes: CLASSES.filter((c) => of(c.value).length), get: (id) => list.find((c) => c.id === id) };
}
