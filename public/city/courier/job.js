// The courier job: scooters with a delivery box stand at a few places in the city. Sit on one, take an order, fetch the food, bring it warm and whole.
// Steps, clock, route line and money come from missions/ (missions.work); one delivery pays at most the line "kuryer" in missions/rewards.json.
import { BRANDS } from './outfit.js';
const HUBS = ['chorsu', 'teatr', 'city', 'yunusobod', 'beshyogoch'], NEAR = 160, FAR = 260, pick = (a) => a[Math.floor(Math.random() * a.length)], rnd = (a, b) => a + Math.random() * (b - a), som = (n) => String(n).replace(/\B(?=(\d{3})+$)/g, ' ') + ' soʻm';
const KITCHENS = [
  { name: 'Osh markazi №0', food: 'ikki kosa toʻy oshi', cook: 'm1', wear: ['doppi', 'chopon'], line: 'Qozonning tagidan suzdim, qazisi koʻproq. Hech kimga aytmang.', spill: 'Sekinroq, osh laganidan qochyapti', lost: 'Osh qutiga sochilib ketdi. Mijoz uni qoshiqsiz ham yeya olmadi.' },
  { name: 'Somsa Boss', food: 'oʻn ikkita tandir somsa', cook: 'm3', wear: ['doppi'], line: 'Oʻn ikkita. Yoʻlda bittasi «yoʻqolsa», mijoz sanab oladi.', spill: 'Sekinroq, somsalar urishyapti', lost: 'Somsalar ezilib, bitta katta somsa boʻlib qoldi.' },
  { name: 'Lagʻmon Lab', food: 'uygʻur lagʻmon', cook: 'f4', wear: ['atlas'], line: 'Lagʻmon alohida, shoʻrvasi alohida. Yoʻlda oʻzi aralashib ketmasin.', spill: 'Sekinroq, shoʻrva chayqalyapti', lost: 'Shoʻrva toʻkildi. Endi bu quruq lagʻmon.' },
  { name: 'Shashlik Ota', food: 'olti six qiyma', cook: 'm4', wear: [], line: 'Olti six. Piyoz koʻp, lift ishlamasa ham xafa boʻlishmaydi.', spill: 'Sekinroq, sixlar sakrayapti', lost: 'Shashlik sixsiz qoldi, mijoz esa oshsiz.' },
  { name: 'Norin ekspress', food: 'bir kilo norin', cook: 'f1', wear: [], line: 'Qoʻlda kesilgan. Uch soat kesdim, uch daqiqada yetkazing.', spill: 'Sekinroq, norin chigallashyapti', lost: 'Norin shunday chigallashdiki, uchini topib boʻlmadi.' },
];
const CLIENTS = [
  { who: 'm2', name: 'Dasturchi', line: 'Rahmat! Uch kundan beri birinchi marta quyoshni koʻryapman.' }, { who: 'f2', name: 'Talaba qiz', line: 'Yotoqxonada yetti kishimiz, bittasiga buyurtma qilgandik. Rahmat!' }, { who: 'f3', name: 'Kelinchak', line: 'Sekin! Qaynonam «oʻzing pishirdingmi» desa, ha deyman.' },
  { who: 'm3', name: 'Qoʻriqchi', line: 'Beshinchi qavatga chiqmang, lift yoʻq. Mana, oʻzim tushdim.' }, { who: 'm1', wear: ['doppi'], name: 'Nuroniy ota', line: 'Bu ilovani nevaram oʻrnatdi. Endi oʻtin yorgani ham chaqirsa boʻladimi?' }, { who: 'f4', wear: ['atlas'], name: 'Xola', line: 'Voy bolam, ozibsan! Mana, yarmini oʻzing yeb ket.' },
];

export async function createJob({ THREE: T, GLTFLoader, game, base }) {
  const { createCar } = await import(/* webpackIgnore: true */ /* turbopackIgnore: true */ new URL((game.base || './') + 'car/car.js', document.baseURI).href), carBase = new URL((game.base || './') + 'car/', document.baseURI).href, city = game.city, boxes = {}, made = []; let gone = false, wait = 0, hubs = null, blip = null, again = 0, order = null, told = false;
  const box = (n) => (boxes[n] ||= new GLTFLoader().loadAsync(new URL(`box${n}.glb`, new URL(base, document.baseURI)).href).then((g) => g.scene));
  function spot(p) { // a clear place just outside the kerb
    const r = city.nearestRoad(p.x, p.z, 3) || city.nearestRoad(p.x, p.z, 1); if (!r || r.dist > 220) return null; const s = Math.sin(r.heading), k = Math.cos(r.heading);
    for (const ahead of [0, 5, 10, -6, -12, 16, 22]) for (const side of [-1, 1]) for (let off = 2; off < 16; off += 0.5) { const x = r.x + s * ahead + k * off * side, z = r.z + k * ahead - s * off * side, y = city.heightAt(x, z, 1), q = city.roadAt(x, z, y); if (q && q.dist < q.width / 2 + 0.8) continue; if (Math.abs(y) > 1.5 || city.collide(x, z, 1.1, y)) break; if (game.cars.some((o) => Math.hypot(o.position.x - x, o.position.z - z) < 3)) continue; return { x, z, y, heading: r.heading + side * 0.35 }; } return null;
  }
  function bring(h) {
    const at = spot(h); if (!at) return; h.free = false; const brand = h.brand, b = (h.bike = createCar({ THREE: T, scene: game.scene, city, GLTFLoader, carBase, model: 'chumoli', camera: game.camera, light: true, color: '#ffffff' })); b.object.visible = false; b.stepThrough = true; b.brand = brand; b.courier = true; made.push(b);
    Promise.all([b.ready, box(brand)]).then(([, g]) => { b.box = g.clone(); b.box.traverse((o) => { if (o.isMesh) o.castShadow = o.receiveShadow = true; }); if (gone || h.bike !== b) return; b.object.add(b.box); b.rider = false; b.reset(at.x, at.z, at.heading, at.y + 1); b.object.visible = true; b.parkedAt = at; h.x = at.x; h.z = at.z; game.cars.push(b); }).catch((e) => { console.warn('courier scooter', e.message); h.bike = null; });
  }
  function drop(h) { const b = h.bike; h.bike = null; h.free = true; if (!b) return; let i = game.cars.indexOf(b); if (i >= 0) game.cars.splice(i, 1); i = made.indexOf(b); if (i >= 0) made.splice(i, 1); b.dispose(); }

  // ---------- orders
  const M = () => game.plugins.find((p) => p.work && p.nav), mine = () => { const c = game.hero?.car; return game.hero?.mode === 'seat' && c?.courier && !c.wrecked ? c : null; };
  function place(from, a, b) { const nav = M().nav; let best = null; for (let i = 0; i < 24; i++) { const u = rnd(0, 6.283), d = rnd(a, b), k = M().kerb({ x: from.x + Math.sin(u) * d, z: from.z + Math.cos(u) * d }); if (!k || Math.hypot(k.x - from.x, k.z - from.z) < a * 0.8) continue; const r = nav.route(from, k); if (!r || r.length > b * 2.2) continue; if (!best || r.length < best.r.length) best = { k, r }; if (i > 5 && best) break; } return best; }
  function start() {
    const bike = mine(), m = M(); if (!bike || !m) return; const p = bike.position, A = place({ x: p.x, z: p.z, heading: bike.heading }, 250, 650), B = A && place({ x: A.k.x, z: A.k.z, heading: A.k.heading }, 500, 1300); if (!B) { game.say('Hozir buyurtma yoʻq, biroz yurib koʻring', 4); return; }
    const K = pick(KITCHENS.filter((k) => k !== order?.K)), C = pick(CLIENTS.filter((c) => c !== order?.C && c.who !== K.cook)), far = B.r.length; order = { K, C, far }; again = 0; bike.fare = null;
    const work = { id: 'kuryer', title: `${BRANDS[bike.brand].name}: buyurtma`, back: 'Skuterga qayting', mount: (c) => !!c?.courier, steps: [
      { type: 'go', to: { x: A.k.x, z: A.k.z }, text: `**${K.name}** oshxonasidan ${K.food} oling`, meet: K.cook, wear: K.wear, thanks: ['Oshpaz', K.line] },
      { type: 'go', to: { x: B.k.x, z: B.k.z }, time: 1.55, cargo: 'Taom', gentle: 6.5, warn: K.spill, spoilt: K.lost, text: `**${C.name}** kutyapti, taom sovimasin`, meet: C.who, wear: C.wear, thanks: [C.name, C.line] }],
      pay: (run) => { const whole = Math.max(0, run.cargo) / 100, road = 14000 + far * 21, tip = whole * 12000 + Math.min(18000, Math.max(0, run.left || 0) * 300); order.tip = Math.round(tip / 500) * 500; return Math.round((road * (0.55 + 0.45 * whole) + tip) / 500) * 500; },
      job: { won: (pay) => { again = 1; m.idle(); setTimeout(() => !gone && m.say('Dispetcher', order.tip > 15000 ? `${som(pay)}, choychaqasi zoʻr! Mijoz besh yulduz qoʻydi, oltinchisini topolmadi.` : order.tip > 6000 ? `${som(pay)} hisobingizda. Yana buyurtma bor.` : `${som(pay)}. Mijoz «sovuq ekan» deb yozdi, lekin hammasini yedi.`, 7), 5200); }, lost: (why) => { again = 1; m.idle(); m.say('Dispetcher', /^Missiyani/.test(why) ? 'Buyurtma bekor. Mayli, taomni oʻzimiz yeymiz.' : `${why} Mayli, boʻladi. Keyingi buyurtmaga ehtiyot boʻling.`, 7); } } };
    if (!m.work(work)) return; if (!told) { told = true; setTimeout(() => !gone && m.say('Dispetcher', 'Xush kelibsiz! Qoida bitta: taomni yemang. Ikkinchisi: hidlasa boʻladi.', 6), 1200); }
  }

  return {
    get hubs() { return hubs; }, bikes: made, start,
    step(dt) {
      const m = M(); if (!m || !game.player) return; hubs ||= HUBS.map((n, i) => { const k = m.kerb(n); return { n, x: k.x, z: k.z, ox: k.x, oz: k.z, bike: null, free: true, brand: 1 + (i % 2) }; }); const me = game.player.position, match = !!game.modes?.match;
      for (const b of made) if (b.box && b.box.parent !== b.object) b.object.add(b.box); // the finer model replaces everything on it
      for (const h of hubs) { const b = h.bike; if (!b) continue; if (b.taken) { h.bike = null; continue; } if (b.parkedAt) { const d = b.position.distanceTo(me); if (d < 12) b.full?.(); if (d < 70 || Math.abs(b.speed) > 0.1 || b.down) b.step(dt, { handbrake: 1 }); if (d > FAR || match) drop(h); } }
      const on = !match && !m.active && mine(); if (on) { if (m.offer?.owner !== 'kuryer' || m.offer.again !== again) m.offer = { owner: 'kuryer', again, label: again ? 'Yana buyurtma olish' : 'Buyurtma olish', f: start }; } else if (m.offer?.owner === 'kuryer') m.offer = null;
      if ((wait -= dt) > 0) return; wait = 0.5; if (match) { if (blip) { const i = game.markers.indexOf(blip); if (i >= 0) game.markers.splice(i, 1); blip = null; } return; }
      let best = null, bd = 1e9; for (const h of hubs) { const d = Math.hypot(h.x - me.x, h.z - me.z); if (d > FAR && !h.bike) h.free = true; else if (d < NEAR && h.free && city.loaded?.(h.x, h.z) !== false) bring(h); if (d < bd && (h.bike || h.free)) { bd = d; best = h; } }
      for (let i = made.length - 1; i >= 0; i--) if (made[i].taken && !game.cars.includes(made[i]) && made[i] !== game.car) made.splice(i, 1);
      const show = best && !mine() && !m.active; if (show && !blip) { blip = { x: 0, z: 0, color: '#b77be6', label: 'Kuryerlik ishi' }; game.markers.push(blip); } if (blip && show) { blip.x = best.x; blip.z = best.z; } else if (blip) { const i = game.markers.indexOf(blip); if (i >= 0) game.markers.splice(i, 1); blip = null; }
    },
    onTake(c) { if (c?.courier && !M()?.active) game.say('Kuryer skuteri: „Buyurtma olish“ni bosing', 5); },
    onReset() {}, dispose() { gone = true; if (hubs) hubs.forEach(drop); if (blip) { const i = game.markers.indexOf(blip); if (i >= 0) game.markers.splice(i, 1); } const m = M(); if (m?.offer?.owner === 'kuryer') m.offer = null; },
  };
}
