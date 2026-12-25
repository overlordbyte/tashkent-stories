# Tashkent Stories: Windows versiyasi

Brauzersiz oʻyin: bitta `Tashkent-Stories.exe`, oʻrnatish ham, yonida boshqa fayl ham kerak emas. Doʻstlar bitta lokal tarmoqda (Wi-Fi yoki kabel) CS2 dagidek oʻynaydi: bittasi oʻyin ochadi, qolganlar qoʻshiladi. Brauzerdagi oʻyin bu papkadan foydalanmaydi.

**Holati: sinov.** Shahar markazi (6 × 6 km), piyoda yurish, koʻchadagi odamlar, 51 xil mashina, koʻcha harakati, 17 xil qurol, metro, 7 ta missiya, garaj va tyuning, lokal tarmoqda 16 kishigacha. Politsiya hali yoʻq.

## Oʻynash
Oxirgi versiya: [Releases](https://github.com/overlordbyte/tashkent-stories/releases). Faylni ochish kifoya.
- **Oʻyin ochish:** tarmoqdagi doʻstlar oʻyinni roʻyxatda koʻradi. Koʻrinmasa, oʻyinni ochgan odam pauzada (Esc) chiqadigan IP manzilni aytadi. Windows birinchi marta soʻraganda xususiy tarmoqqa ruxsat bering (UDP 27115).
- **Tugmalar:** W A S D yoki strelkalar, F mashinaga oʻtirish va tushish. Piyoda: Shift tez yugurish, boʻsh joy sakrash, R mashinani chaqirish. Metroda: F oʻrindiqqa oʻtirish va turish, turniketdan oʻtgach E sxemadan bekat tanlab tez borish, M sxemani istalgan joyda koʻrish. Mashinada: boʻsh joy qoʻl tormozi, R yoʻlga qaytish, H signal. Qurol: 1-6 yoki gʻildirak tanlash, sichqonchaning chap tugmasi otish va urish, oʻng tugmasi nishonga olish, qurol qoʻldaligida R oʻqlash. T telefon, C kamera, F3 kadr tezligi, F11 toʻliq ekran. Geympad ham ishlaydi.
- **Internet kerak emas.** Bor boʻlsa, oʻyin ochilganda GitHubda yangi versiya bor-yoʻqligini soʻraydi. Boʻlsa, oyna chiqadi, "Yangilash" bosilsa oʻzi yuklaydi, tekshiradi, oʻrniga qoʻyadi va qayta ochiladi.
- Sozlamalar `%APPDATA%\Tashkent Stories` da. Oʻyin toʻxtab qolsa, sababi oʻsha yerdagi `xato.txt` da. Oʻyin nima qilgani `jurnal.txt` da (oldingi safargisi `jurnal-oldingi.txt` da).

## Papkalar
| Papka | Nima uchun |
|---|---|
| `crates/game` | Oʻyinning oʻzi: grafika, ovoz, menyu, boshqaruv, yangilanish. Oʻyin ochgan odamning serveri ham shu faylning ichida |
| `crates/shared` | Haydash fizikasi, shahar (yer, devorlar, koʻchalar) va tarmoq; oynasiz sinaladi |
| `assets` | Faqat Windows versiyasiga kerak fayllar va yigʻilgan shahar |
| `tools` | `pack.mjs` shahar, odamlar, mashinalar, qurollar va metroni beshta faylga yigʻadi (`pack-cars.mjs` faqat mashinalarni, `pack-arms.mjs` faqat qurollarni, `pack-metro.mjs` faqat metroni), `cars.mjs` mashinalar fizikasini `public/city/car` dan `crates/shared/src/cars.json` ga oladi, `drive-check.mjs` uni brauzerdagi fizika bilan solishtiradi, `synth-check.mjs` dvigatel ovozini brauzerdagisi bilan solishtiradi, `release.sh` yangi versiyani chiqaradi |

## Yigʻish
[Rust](https://rustup.rs) va Node.js kerak. Repo papkasida:
```
npm install
npm install -g playwright && npx playwright install chromium
node windows/tools/pack.mjs
cd windows
cargo build --release
```
`pack.mjs` shaharni brauzerdagi oʻyin kodining oʻzi bilan chizadi va `assets/city.pak` (77 MB), `assets/people.pak` (29 MB), `assets/cars.pak` (29 MB), `assets/arms.pak` (5 MB) hamda `assets/metro.pak` (12 MB) ga yozadi, ular repoga qoʻyilmaydi. Xarita, mashinalar yoki `game/` dagi shahar kodi oʻzgarsa, qayta ishga tushiring. `cargo` ni aynan `windows/` ichida ishga tushiring: Rust versiyasi shu yerda belgilangan. Linuxdan yigʻish: `cargo build --release --target x86_64-pc-windows-gnu` (mingw-w64 kerak).

Testlar: `cargo test`. Sinash uchun buyruqlar `crates/game/src/main.rs` boshida, masalan `--host`, `--join 127.0.0.1`, `--window 1280x720`, `--bench`. `--eye X,Y,Z,X,Y,Z` kamerani bir joyga qoʻyadi (qayerda turadi, qayerga qaraydi), `;` bilan bir nechta joy yozilsa, har birida 6 soniya turadi. `--walk` qahramonni oʻzi yurgizadi, `--tour 5,-1,1` metroda oʻzi sayr qiladi (bekat raqami, necha bekat, oʻtirsinmi), `--tour 5,0,20` faqat peronda turadi, `--car burgut` mashinani tanlaydi, `--fleet X,Z` hamma mashinani qatorga qoʻyadi. `RUST_LOG=toshkent=debug` jurnalga koʻcha harakatini ham yozadi. Dvigatel ovozi `public/city/car/engine-worklet.js` bilan bir xil boʻlishi kerak: `node windows/tools/synth-check.mjs`.

## Yangi versiya chiqarish
1. `Cargo.toml` da `version` ni oshiring, `YANGI.md` ga nima yangiligini yozing. Tarmoq xabarlari oʻzgargan boʻlsa, `crates/shared/src/net.rs` dagi `MAGIC` ning oxirgi raqamini ham oshiring.
2. `.exe` ni yigʻing, ishga tushirib koʻring, kodni push qiling.
3. GitHubda [Actions](https://github.com/overlordbyte/tashkent-stories/actions/workflows/windows.yml) → "Run workflow". GitHub oʻyinni oʻzi yigʻadi va e'lon qiladi. Fayl toʻliq yetib borgandan keyingina versiya koʻrinadi va oʻyinlar uni taklif qila boshlaydi.

Shu ishni oʻz kompyuteringizdan ham qilsa boʻladi: `windows/tools/release.sh toshkent.exe` ([gh](https://cli.github.com) kerak).

## Ishlashi
- Rust va [Bevy](https://bevy.org) 0.20.1 (DirectX 12 yoki Vulkan).
- Har bir oʻyin oʻz mashinasini oʻzi hisoblaydi, shuning uchun boshqaruv tarmoqni kutmaydi. Holat UDP orqali soniyasiga 128 martagacha yuboriladi, oʻyin ochgan kompyuter uni darhol qolganlarga uzatadi; boshqalarning mashinasi oxirgi xabardan hozirgi paytga davom ettiriladi.
- Shahar tayyor boʻlaklardan orqa fonda yuklanadi, uzoqdagi daraxtlar yassi, soya va mayda bezaklar masofasi sifat darajasiga bogʻliq. Kadr sekinlashsa tasvir oʻlchami oʻzi kichrayadi.

## Metro
Saytdagi metroning oʻzi: bekat va poyezdlar `public/city/metro/` dagi kod bilan chiziladi va `metro.pak` ga yigʻiladi. Saytdagi metro oʻzgarsa, `pack.mjs` ni qayta ishga tushiring.
- `shared/metro.rs`: jadval, poyezdlar joyi, pol, devor va eshiklar; oynasiz hisoblanadi. Jadval umumiy soatdan chiqadi va test uni sayt bilan solishtiradi, shuning uchun poyezdlar tarmoqda yuborilmaydi: svetoforlar kabi oʻyin ochgan odamning soatiga qarab yuradi (`Net::clock`).
- `game/metro/`: `stage.rs` koʻrinish va yorugʻlik, `riders.rs` yoʻlovchilar (har kompyuterda oʻziniki), `screen.rs` yozuv va sxema, `sound.rs` ovozlar, `holes.rs` koʻchadagi zinalar uchun oʻyiq, `tour.rs` sinash uchun sayr.
- Vagondagi odamning joyi vagonga nisbatan saqlanadi (`Aboard`) va tarmoqda ham shunday yuboriladi (`RIDE`), aks holda doʻstlar tez poyezdda surilib koʻrinadi.
- Pastda kamera faqat metroni chizadi (`RenderLayers` 1), shahar chizilmaydi. Pastda ham koʻrinishi kerak narsaga ikkala qatlam beriladi.
- Bekat eʼloni hozircha yozuv bilan, ovoz keyin qoʻshiladi.

## Umumiy asos: odam, mashina, tarmoq
Koʻcha harakati, qurol, metro va missiyalar shu qismlar ustiga qurilgan, politsiya ham shunday quriladi.
- **Mashina** (`car.rs`): har bir mashinada `Ride` bor (turi, joyi, tezligi, kim qaysi oʻrindiqda). `Mine`: uni shu kompyuter harakatlantiradi, `Remote`: boshqasi. `Robot(Controls)` qoʻyilgan `Mine` ni kod haydaydi. Turlari `cars.json` dan (`car::kind("nexia")`), tarmoqda tartib raqami yuboriladi. Koʻrinishi `garage.rs` da, raqam belgisi `plate.rs` da.
- **Koʻcha harakati** (`traffic.rs`, `shared/traffic.rs`, `shared/lanes.rs`): haydovchilar yoʻl qatori boʻylab arzon yuradi (`Passing`), tegilgan zahoti toʻliq fizikali mashinaga aylanadi va keyin yoʻliga qaytadi. Tarmoqda har bir oʻyin oʻziga yaqin koʻchalarni yuritadi, svetofor vaqti oʻyin ochgan kompyuterniki. Chetda turganlar (`Parked`) hamma oʻyinda bir xil hisoblanadi va tegilgandagina yuboriladi.
- **Odam** (`people/`): `Person` qahramonga, doʻstlarga va koʻchadagilarga umumiy (`body.rs` harakat, `fall.rs` yiqilish, `hero.rs` oʻyinchi, qolganlari koʻchadagi odamlar). Boʻlgan ishlar `Happened` xabari bilan aytiladi: qadam, eshik, yiqilish; ovoz shuni eshitadi.
- **Kadrdagi tartib:** tarmoq → `Driving` → `People::Think` → `arms::Control` → `People::Move` → `People::After` (`arms::Fight` shu yerda) → kamera va ovoz.
- **Tarmoq** (`lan.rs`, `shared/net.rs`): har bir oʻyin oʻz odami va mashinasini hisoblab yuboradi. Birovning boʻsh mashinasiga oʻtirgan odam uni oʻziga oladi.
- **Qurol va jang** (`arms/`): `kinds.rs` qurollar jadvali (test uni saytdagi jadval bilan solishtiradi), `hold.rs` ushlash, `control.rs` tugmalar, `mod.rs` qoidalar, `trace.rs` oʻq nimaga tekkani, `throws.rs` granata, `fx.rs` va `blood.rs` koʻrinish, `ears.rs` ovoz, `link.rs` tarmoq. Koʻchadagi yoki turgan mashinani itarish uchun `Streets::jolts` ga yoziladi, u toʻliq mashinaga aylanadi. Oʻqning zararini tekkan odamning oʻz kompyuteri hisoblaydi, qoʻshilgandan keyin 5 soniya himoya bor. Qon sozlamalarda oʻchiriladi.
- **Jangni sinash:** `--fight "2:arm,9 3:aim 4:fire 5:rest"`, yaʼni soniya:ish. Hamma ishlar `arms/control.rs` da.
- Bolalarga hech narsa zarar yetkazmaydi, ular nishon ham, haydovchi ham boʻlmaydi.

## Kun, tun va ob-havo

`day.rs` shahar soatini yuritadi: kunduzi bir soat 132 soniya, kechasi tezroq (jami taxminan 45 daqiqa). Jadval saytdagi `game/look.js` bilan bir xil, buni test tekshiradi. Yomgʻir ham soatdan kelib chiqadi, shuning uchun lokal tarmoqda hammada vaqt va ob-havo bir xil, tarmoqdan hech narsa yuborilmaydi. Boshqa modullar `Res<Day>` dan soʻraydi: `hour`, `rain`, `wet` (yoʻl sekin quriydi), `lamps` (chiroqlar qanchalik yongan), `flash`, `flashes` va `near` (chaqmoq), `clock()` (09:05). `pass(soat)` vaqtni oldinga suradi, faqat yakka oʻyinda ishlaydi.

- Osmonning yorugʻligi boshqa oqimda qayta hisoblanadi (`bake`), kadrni ushlab turmaydi. Quyosh, tuman va shaderlar `apply` da yangilanadi, yer ostida metro va garajning oʻz yorugʻligi qoladi.
- `lamps.rs`: shahardagi hamma chiroqning yerga tushgan yorugʻligi bitta 1024 x 1024 rasmda (2 m/nuqta), u oʻyinchi bilan birga siljiydi. `city.wesl` va `solid.wesl` uni bir marta oʻqiydi, shuning uchun chiroqlar soni tezlikka taʼsir qilmaydi. Haqiqiy chiroq faqat eng yaqin mashinalarning faralarida: sifatga qarab 1, 3 yoki 5 ta.
- `rain.rs`: 2200 ta tomchi, bitta chizish. Hoʻl asfalt va koʻlmaklar `city.wesl` da.
- Sinash: `--hour 22` soatni, `--rain 0.9` yomgʻirni toʻxtatib qoʻyadi.

## Missiyalar

Hammasi `crates/game/src/missions/` ichida, saytdagi `public/city/missions/` bilan bir xil ishlaydi. `mod.rs` missiyalarni yuritadi, `actors.rs` missiya odamlari va oʻzi yuradigan mashinalar, `hud.rs` ekrandagi yozuvlar, `minimap.rs` kichik xarita, `marks.rs` halqa va belgilar, `save.rs` pul va bajarilgan missiyalar (`missiyalar.json`, sozlamalar yonida), `chime.rs` ohanglar. Yoʻl topish `shared/src/nav.rs` da (yoʻllar saytning `roads.bin` faylidan), mashinani oʻzi haydash `shared/src/pilot.rs` da.

- Matnlar, mukofotlar va joylar saytdan olinadi: saytda oʻzgarsa, `node windows/tools/story.mjs` ni ishga tushiring, u `story.json` ni yozadi.
- `centre.json` 6 × 6 km markaz uchun: saytdagi joyi shahardan tashqarida qolgan missiya shu yerdagi joylarda oʻynaladi. Shahar kattalashsa, sayt joylari oʻzi qaytadi.
- Mashinalar saytdagi nomi bilan soʻraladi (`car::kind("nexia")`), yoʻq boʻlsa Cobalt chiqadi.
- Boshqa qismlar uchun: pul `missions::save::Save` da (`earn`, `spend`, keyin `write`). Suhbat paytida `Me.hold` qahramonni toʻxtatadi, `Chase.scene` kamerani oladi.
- Tarmoqda har kim oʻz missiyasini oʻynaydi, missiya odamlari va mashinalari faqat uning oʻzida koʻrinadi.
- Sinash: `--mission issiq-non` shu missiyadan boshlaydi, `--play` missiyalarni oʻzi oʻynaydi va jurnalga yozib boradi: `cargo run -- --alone --window 640x360 --quality 0 --mission ogrini-quv --play`. Nomlar: issiq-non, nahorgi-osh, poyezdga-ulgur, toy-torti, tungi-poyga, ogrini-quv, yashirin-kuzatuv.

## Garaj

Mashina sotib olish, sotish va tyuning. Hammasi `crates/game/src/tuning/` ichida, narx va qoidalar saytdagi `public/city/garage/` bilan bir xil. `places.rs` garajlar joyi, `hall.rs` koʻchadagi bino va ichkari zal, `screen.rs` ekran va xaridlar, `keep.rs` oʻyinchining mashinalari (`missiyalar.json` ichidagi `garage` qismi, pul ham oʻsha faylda), `dress.rs` va `coat.wesl` boʻyoq, disk, oyna va spoyler koʻrinishi, `mod.rs` kirish, chiqish va kamera. Tyuningning tarmoqdan oʻtadigan qisqa yozuvi `shared/src/style.rs` da.

- Oʻyinchi oq Cobalt bilan boshlaydi, qolganini missiya puliga oladi. Pauzadagi “Mashinalarim” sahifasida faqat uning oʻz mashinalari turadi. Koʻchadan olingan mashinani garajda rasmiylashtirish mumkin.
- Zal shaharning 1500 m ostida quriladi, faqat ichkarida turganda bor. Garaj ochiq payt `ui::Cover` ekrandagi yozuvlarni yashiradi va qahramonni toʻxtatadi: yangi yozuv qoʻshsangiz, unga ham qarang.
- Uzunligi 7 m dan katta mashina eshik oldiga sigʻmaydi, u eng yaqin yoʻlga chiqadi.
- Saytdagi zirh bu yerda sotilmaydi, chunki mashinalar hali shikast olmaydi. Shikast qoʻshilganda `screen.rs` ga qoʻshiladi, saqlash faylida joyi (`armor`) bor.
- Joylar 6 × 6 km markaz uchun tanlangan (“Markaz” saytdagi bilan bir xil). Shahar fayli oʻzgarsa, `garages_stand_on_free_ground` testi garaj devor, daraxt yoki yoʻl ustida qolmaganini tekshiradi. Yangi joyni `cargo test -p toshkent find_places -- --ignored --nocapture` topib beradi.
- `VehicleState.style` tarmoq xabarini oʻzgartirdi: 0.1.3 bilan birga oʻynab boʻlmaydi, chiqarishdan oldin `MAGIC` oshirilishi kerak.
- Zalning rasmlari saytdagi kod bilan chizilgan: `public/city/garage/room.js` oʻzgarsa, `node windows/tools/garage.mjs` ni ishga tushiring.
- Sinash: `--garage 0..7` shu garaj ichidan, `--door 0..7` uning eshigi oldida mashinada boshlaydi, `--car nexia` sinash uchun boshqa mashina beradi (u oʻyinchiniki boʻlmaydi): `cargo run -- --alone --window 1280x720 --quality 1 --door 1 --car arslon`.

## Telefon

`T` ochadi va yopadi (tepa strelka band, u yurgizadi), geympadda koʻchada krestovinaning tepasi. Hammasi `crates/game/src/phone/` ichida: `mod.rs` tugmalar, sahifalar, qoʻldagi telefon va boshqa qismlar uchun API, `screen.rs` koʻrinishi, `apps.rs` taksi, xabarlar, bank va vaqt, `jobs.rs` ish (taksi haydovchisi va kuryer), `camera.rs` kamera va suratlar, `words.rs` hamma gaplar. Kuryerning oshxonalari, mijozlari va haqi saytdagi `public/city/courier/job.js` dan.

- **Yangi ilova:** `phone.add(App { .. })`, keyin oʻz tizimingizni `phone::Apps` toʻplamiga qoʻying. `phone.asks("id")` boʻlsa sahifani toʻldiring (`phone.page(Page { title, note, rows })`), `phone.picked("id")` tanlangan qatorni beradi. `Row::new("..").more()` ichki sahifaga oʻtkazadi, qayerdaligi `phone.path()` da. Toʻliq misol `mod.rs` boshida.
- **Xabar:** `phone.letter("Kim", "Matn")`. Bannerda chiqadi va saqlanadi. Oʻzi keladigan xabarlar `words.rs` dagi `LETTERS` da: nomi, qachon kelishi, kimdan, matni.
- **Bank:** puldagi har qanday oʻzgarishni oʻzi yozadi. Nomi ham chiqsin desangiz, toʻlovdan keyin darrov `save.phone.book("Uy ijarasi", -50_000)`.
- **Taqiq:** `phone.barred = Some("sababi")` turganda taksi kelmaydi va vaqtni oʻtkazib boʻlmaydi (masalan, militsiya quvayotganda). Kim qoʻysa, oʻzi olib tashlaydi.
- Ish paytida yoʻlni `way::Way.job` koʻrsatadi. Missiya boshlansa yoki oʻyinchi halok boʻlsa, ish oʻzi tugaydi. Yoʻlovchi va mijozlar faqat oʻyinchining oʻzida koʻrinadi, tarmoqqa hech narsa qoʻshilmagan. Haqi 25 000 dan 120 000 soʻmgacha (`fare` va `delivery`).
- Suratlar oʻyinchining rasmlar papkasida, `Tashkent Stories` ichida, PNG. Oʻlchami shahar chizilayotgan oʻlchamda (sozlamadagi tiniqlikka bogʻliq). Saqlash boshqa oqimda.
- Hammasi `missiyalar.json` dagi `phone` qismida saqlanadi. U buzilsa, pul va garajga zarar yetmaydi.
- Sinash: `--job taxi` yoki `--job courier` ishni oʻzi bajaradi, yarim yoʻlda nima boʻlishini vergul bilan ayting, har buyurtmaga bittadan: `taxi,cancel,leave,end` yoki `courier,die`. `courier,foot` piyoda. `--phone "3:t 5:down 6:enter 8:look,1.5,0.1"` tugmalarni oʻzi bosadi (soniya va tugma: t, e, x, f, q, strelkalar, enter, back, esc, click, second, wheel,1, at,X,Z, look, die, note).
