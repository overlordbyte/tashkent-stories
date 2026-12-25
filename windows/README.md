# Tashkent Stories: Windows versiyasi

Brauzersiz oʻyin: bitta `Tashkent-Stories.exe` yuklab olinadi, u oʻzini kompyuterga oʻrnatadi, boshqa fayl kerak emas. Doʻstlar bitta lokal tarmoqda (Wi-Fi yoki kabel) CS2 dagidek oʻynaydi: bittasi oʻyin ochadi, qolganlar qoʻshiladi. Brauzerdagi oʻyin bu papkadan foydalanmaydi.

**Holati: sinov.** Shahar (21 × 21 km, oʻyinchi atrofida oʻzi ochilib-yopilib turadi), piyoda yurish, koʻchadagi odamlar, 51 xil mashina, koʻcha harakati, 17 xil qurol, metro, 7 ta missiya, garaj va tyuning, politsiya, tez yordam, radio, kecha-kunduz va yomgʻir, lokal tarmoqda 16 kishigacha.

## Oʻynash
Oxirgi versiya: [Releases](https://github.com/overlordbyte/tashkent-stories/releases). Faylni ochib, «Oʻrnatish» ni bosing (administrator ruxsati kerak emas); oʻrnatmasdan oʻynasa ham boʻladi.
- **Oʻyin ochish:** tarmoqdagi doʻstlar oʻyinni roʻyxatda koʻradi. Koʻrinmasa, oʻyinni ochgan odam pauzada (Esc) chiqadigan IP manzilni aytadi. Windows birinchi marta soʻraganda xususiy tarmoqqa ruxsat bering (UDP 27115).
- **Tugmalar:** W A S D yoki strelkalar, F mashinaga oʻtirish va tushish. Piyoda: Shift tez yugurish, boʻsh joy sakrash, R mashinani chaqirish. Metroda: F oʻrindiqqa oʻtirish va turish, turniketdan oʻtgach E sxemadan bekat tanlab tez borish, M shahar xaritasi, undan Tab metro sxemasi. Mashinada: boʻsh joy qoʻl tormozi, R yoʻlga qaytish, H signal. Qurol: 1-6 yoki gʻildirak tanlash, sichqonchaning chap tugmasi otish va urish, oʻng tugmasi nishonga olish, qurol qoʻldaligida R oʻqlash. T telefon, V (yoki C) ko‘rinish, F3 kadr tezligi, F11 toʻliq ekran. Geympad ham ishlaydi.
- **Internet kerak emas.** Bor boʻlsa, oʻyin ochilganda va undan keyin har 20 daqiqada GitHubda yangi versiya bor-yoʻqligini soʻraydi. Boʻlsa, oyna chiqadi, "Yangilash" bosilsa oʻzi yuklaydi, tekshiradi, oʻrniga qoʻyadi va qayta ochiladi.
- Sozlamalar `%APPDATA%\Tashkent Stories` da. Oʻyin toʻxtab qolsa, sababi oʻsha yerdagi `xato.txt` da. Oʻyin nima qilgani `jurnal.txt` da (oldingi safargisi `jurnal-oldingi.txt` da).

## macOS
Xuddi shu koddan yigʻiladi, 11.0 va undan yangi macOS uchun; bitta `Tashkent-Stories.dmg` Apple (M1 va yangi) hamda Intel protsessorlariga mos. Windows va Mac bitta tarmoqda birga oʻynay oladi, versiyasi bir xil boʻlsa.
- **Birinchi ochish:** `.dmg` ni oching, oʻyinni Applications papkasiga suring va oʻsha yerdan oching. macOS ogohlantiradi, chunki oʻyin Apple'ning pulli hisobi bilan imzolanmagan: "Done" ni bosing, keyin System Settings → Privacy & Security, pastda "Open Anyway". Bu bir marta kerak. Lokal tarmoqqa ruxsat soʻralganda "Allow" ni bosing, aks holda doʻstlar koʻrinmaydi.
- Toʻliq ekran Cmd+F, kadr tezligi Fn+F3. Sozlamalar va jurnal `~/Library/Application Support/Tashkent Stories` da.
- Farqi kodda: `trouble.rs` (Metal), `pak.rs` (yigʻilgan fayllar dastur ichida emas, `.app` ning Resources papkasida, ikkala protsessorga bitta nusxa), `update.rs` (`.dmg` dan butun `.app` ni almashtiradi), `ui.rs` (papka va Cmd+F).
- Chiqarish: avval Windows versiyasi, yoki ikkalasi birga. Actions → "macOS versiyasini chiqarish" → "Run workflow". U Mac'da yigʻadi, testlarni oʻtkazadi, oʻyinni ochib koʻradi (`tools/mac-try.sh`) va `.dmg` ni shu raqamli Windows relizining yoniga qoʻyadi; reliz hali chiqmagan boʻlsa, 90 daqiqagacha kutadi. `tools/mac-app.sh` `.app` va `.dmg` ni yasaydi.

## Papkalar
| Papka | Nima uchun |
|---|---|
| `crates/game` | Oʻyinning oʻzi: grafika, ovoz, menyu, boshqaruv, yangilanish. Oʻyin ochgan odamning serveri ham shu faylning ichida |
| `crates/shared` | Haydash fizikasi, shahar (yer, devorlar, koʻchalar) va tarmoq; oynasiz sinaladi |
| `assets` | Faqat Windows versiyasiga kerak fayllar va yigʻilgan shahar |
| `tools` | `pack.mjs` shahar, odamlar, mashinalar, qurollar, metro politsiya va tibbiyot xodimlari formasini yettita faylga yigʻadi (`pack-cars.mjs` faqat mashinalarni, `pack-arms.mjs` faqat qurollarni, `pack-metro.mjs` faqat metroni, `pack-police.mjs` faqat politsiyani, `pack-medics.mjs` faqat tez yordamni), `cars.mjs` mashinalar fizikasini `public/city/car` dan `crates/shared/src/cars.json` ga oladi, `drive-check.mjs` uni brauzerdagi fizika bilan solishtiradi, `synth-check.mjs` dvigatel ovozini brauzerdagisi bilan solishtiradi, `release.sh` yangi versiyani chiqaradi |

## Yigʻish
[Rust](https://rustup.rs) va Node.js kerak. Repo papkasida:
```
npm install
npm install -g playwright && npx playwright install chromium
node windows/tools/pack.mjs
cd windows
cargo build --release
```
`pack.mjs` shaharni brauzerdagi oʻyin kodining oʻzi bilan chizadi va `assets/city.pak` (203 MB), `assets/people.pak` (37 MB), `assets/cars.pak` (29 MB), `assets/arms.pak` (5 MB), `assets/metro.pak` (12 MB) hamda `assets/police.pak` (1 MB) ga yozadi, ular repoga qoʻyilmaydi. Xarita, mashinalar yoki `game/` dagi shahar kodi oʻzgarsa, qayta ishga tushiring. `cargo` ni aynan `windows/` ichida ishga tushiring: Rust versiyasi shu yerda belgilangan. Linuxdan yigʻish: `cargo build --release --target x86_64-pc-windows-gnu` (mingw-w64 kerak).

`node windows/tools/pack-city.mjs 7 5` faqat shaharni yigʻadi (6 daqiqa): markazdan har tomonga 7 ta 1,5 km li katak, shundan 5 tasida balkon, quvur va doʻkon yozuvlari ham bor. Fayl kichikroq kerak boʻlsa, shu ikki sonni kamaytiring; oʻyin chegarasi faylning oʻzidan olinadi.

Testlar: `cargo test`. Sinash uchun buyruqlar `crates/game/src/main.rs` boshida, masalan `--host`, `--join 127.0.0.1`, `--window 1280x720`, `--bench`. `--eye X,Y,Z,X,Y,Z` kamerani bir joyga qoʻyadi (qayerda turadi, qayerga qaraydi), `;` bilan bir nechta joy yozilsa, har birida 6 soniya turadi. `--walk` qahramonni oʻzi yurgizadi, `--tour 5,-1,1` metroda oʻzi sayr qiladi (bekat raqami, necha bekat, oʻtirsinmi), `--tour 5,0,20` faqat peronda turadi, `--car burgut` mashinani tanlaydi (`--car jawa` mototsikl; `--walk "0:use 7:knock 15:own"` uni yiqitib, qayta koʻtaradi), `--fleet X,Z` hamma mashinani qatorga qoʻyadi. `--stars 5,3` 5 soniyadan keyin 3 yulduz beradi, `--cruise 90` mashinani shahar boʻylab oʻzi haydaydi (koʻpi bilan 90 km/soat), `--walk "2:use"` bilan birga ishlatiladi. `RUST_LOG=toshkent=debug` jurnalga koʻcha harakatini ham yozadi. Dvigatel ovozi `public/city/car/engine-worklet.js` bilan bir xil boʻlishi kerak: `node windows/tools/synth-check.mjs`.

## Yangi versiya chiqarish
1. `Cargo.toml` da `version` ni oshiring, `YANGI.md` ga nima yangiligini yozing. Tarmoq xabarlari oʻzgargan boʻlsa, `crates/shared/src/net.rs` dagi `MAGIC` ning oxirgi raqamini ham oshiring.
2. `.exe` ni yigʻing, ishga tushirib koʻring, kodni push qiling.
3. GitHubda [Actions](https://github.com/overlordbyte/tashkent-stories/actions/workflows/windows.yml) → "Run workflow". GitHub oʻyinni oʻzi yigʻadi va e'lon qiladi. Fayl toʻliq yetib borgandan keyingina versiya koʻrinadi va oʻyinlar uni taklif qila boshlaydi.

Shu ishni oʻz kompyuteringizdan ham qilsa boʻladi: `windows/tools/release.sh toshkent.exe` ([gh](https://cli.github.com) kerak).

## Ishlashi
- Rust va [Bevy](https://bevy.org) 0.20.1 (DirectX 12 yoki Vulkan).
- Har bir oʻyin oʻz mashinasini oʻzi hisoblaydi, shuning uchun boshqaruv tarmoqni kutmaydi. Holat UDP orqali soniyasiga 128 martagacha yuboriladi, oʻyin ochgan kompyuter uni darhol qolganlarga uzatadi; boshqalarning mashinasi oxirgi xabardan hozirgi paytga davom ettiriladi.
- Shahar tayyor boʻlaklardan orqa fonda yuklanadi, uzoqdagi daraxtlar yassi, soya va mayda bezaklar masofasi sifat darajasiga bogʻliq. Kadr sekinlashsa tasvir oʻlchami oʻzi kichrayadi.

## Oʻrnatish (`install.rs`)
Buyruqsiz ochilgan exe `%LOCALAPPDATA%\Programs\Tashkent Stories` ga koʻchadi, ish stoli va Pusk menyusiga yorliq, ilovalar roʻyxatiga yozuv qoʻyadi va oʻsha yerdan ochiladi. Oʻrnatilgani eskiroq boʻlsa, yangilashni taklif qiladi. `--uninstall` hammasini olib tashlaydi; saqlangan oʻyin faqat belgi qoʻyilsa oʻchadi (`SAVED` roʻyxati: `%APPDATA%` dagi papkaga yangi fayl yozsangiz, shu yerga ham qoʻshing). Sinov yigʻmasida (debug) va buyruq bilan ochilganda oʻrnatuvchi ishlamaydi.

## Videokarta xotirasi (`memory.rs`)
Vulkan da karta xotirasi toʻlsa, oʻyin davom eta olmaydi. Shuning uchun shakllar 16 MB li boʻlaklarda turadi, Windowsdan ruxsat etilgan xotira har soniyada soʻraladi va 7/8 qismi band boʻlsa, koʻrish masofasi bir pogʻona qisqaradi (uch pogʻona). Baribir yetmasa, `trouble.rs` oʻyinni saqlab, `--lighter` bilan oʻsha joydan qayta ochadi va pogʻonani `xotira.txt` ga yozadi (shu versiya uchun; oʻyinchi «Sifat» ni oʻzgartirsa oʻchadi). Sinash: `--saving 0..3`, `--memory MB` (karta shuncha deb hisoblaydi), `--full S` (S soniyadan keyin xotira xatosini beradi). `jurnal.txt` da har 30 soniyada band xotira yoziladi.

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
- **Mototsikl** (`shared/physics/bike.rs`, `people/body/saddle.rs`): fizikasi `public/city/car/bike-physics.js` niki, `node windows/tools/drive-check.mjs` solishtiradi. `Cabin::bike` bor mashina ikki gʻildirakli. Chavandozni qattiq zarba uchirib yuboradi (`Car::take_thrown`), yotgan mototsikl minishdan oldin koʻtariladi. Yoʻl chetidagi har oʻn ikkinchi joyda mototsikl turadi.
- **Velosiped** „Chigirtka 28“ (id `chigirtka`, mototsiklning fizikasi, ustiga `Bike::legs`): dvigatel oʻrnida oyoq kuchi, gazning 0–`CALM` qismi tinch, undan yuqorisi tez haydash. `Ride::pedals()` bor joyda dvigatel, yongʻin, garaj, taksi va missiya mashinasi yoʻq. Pedal burchagi `Ride::crank`, oyoqlar shunga ergashadi (`saddle.rs`), tez haydash suzishdagi nafasni sarflaydi (`Swim::tire`). Zanjir, erkin gʻildirak va qoʻngʻiroq tovushi `sound.rs` dagi `Chain`. Turadigan joylari `shared/src/velo.json` (`node scripts/velo-joylar.mjs windows/crates/shared/src/velo.json`), `traffic.rs` dagi `yard` boʻsh joy topadi. Sinash: `--velo`.
- **Koʻcha harakati** (`traffic.rs`, `shared/traffic.rs`, `shared/lanes.rs`): haydovchilar yoʻl qatori boʻylab arzon yuradi (`Passing`), tegilgan zahoti toʻliq fizikali mashinaga aylanadi va keyin yoʻliga qaytadi. Tarmoqda har bir oʻyin oʻziga yaqin koʻchalarni yuritadi, svetofor vaqti oʻyin ochgan kompyuterniki. Chetda turganlar (`Parked`) hamma oʻyinda bir xil hisoblanadi va tegilgandagina yuboriladi.
- **Odam** (`people/`): `Person` qahramonga, doʻstlarga va koʻchadagilarga umumiy (`body.rs` harakat, `fall.rs` yiqilish, `hero.rs` oʻyinchi, qolganlari koʻchadagi odamlar). Boʻlgan ishlar `Happened` xabari bilan aytiladi: qadam, eshik, yiqilish; ovoz shuni eshitadi.
- **Birovning mashinasini olish** (`people/theft.rs`): oʻyinchiga yaqin (13 m) mashinadagi chizilgan haydovchi oʻrniga haqiqiy odam oʻtiradi. Eshik oldida `Mode::Pull` (tortayotgan) va `Mode::Pulled` (tortilayotgan) boshlanadi, haydovchi rulni qoʻyib yuborgan paytda `Stolen { car, thief, driver }` xabari yuboriladi va mashina oʻgʻriniki (`Mine`, `Borrowed`) boʻladi. Keyin haydovchi yo qochadi, yo telefon qiladi, yo mashinasini qaytarib olgani keladi. `Ride::manned()`: rulda koʻchadagi haydovchi bor, `driver()`: rulda oʻyinchi yoki missiya odami bor. `Crew { look }` qoʻyilgan mashinada shu koʻrinishdagi haydovchi oʻtiradi va tushirilgach uni bu fayl boshqarmaydi, `Locked("...")` qoʻyilganini olib boʻlmaydi, matni maslahat oʻrnida chiqadi. Oʻyinchilar bir-birini tushira olmaydi, avtobuslar olinmaydi. Sinash: `--walk "10:steal"` eng yaqin toʻxtagan mashinani oladi, `--walk "1:watch"` boshqa oʻyinchining orqasida turib qaraydi.
- **Kadrdagi tartib:** tarmoq → `Driving` → `People::Think` → `arms::Control` → `People::Move` → `People::After` (`arms::Fight` shu yerda) → kamera va ovoz.
- **Tarmoq** (`lan.rs`, `shared/net.rs`): har bir oʻyin oʻz odami va mashinasini hisoblab yuboradi. Birovning boʻsh mashinasiga oʻtirgan odam uni oʻziga oladi.
- **Qurol va jang** (`arms/`): `kinds.rs` qurollar jadvali (test uni saytdagi jadval bilan solishtiradi), `hold.rs` ushlash, `control.rs` tugmalar, `mod.rs` qoidalar, `trace.rs` oʻq nimaga tekkani, `throws.rs` granata, `fx.rs` va `blood.rs` koʻrinish, `ears.rs` ovoz, `link.rs` tarmoq. Koʻchadagi yoki turgan mashinani itarish uchun `Streets::jolts` ga yoziladi, u toʻliq mashinaga aylanadi. Oʻqning zararini tekkan odamning oʻz kompyuteri hisoblaydi, qoʻshilgandan keyin 5 soniya himoya bor. Qon sozlamalarda oʻchiriladi.
- **Jangni sinash:** `--fight "2:arm,9 3:aim 4:fire 5:rest"`, yaʼni soniya:ish. Hamma ishlar `arms/control.rs` da.
- Bolalarga hech narsa zarar yetkazmaydi, ular nishon ham, haydovchi ham boʻlmaydi.

## Mashina shikastlanishi

Saytdagi `public/city/car/car.js`, `physics.js` va `effects.js` bilan bir xil ishlaydi. Qoidalar `crates/shared/src/damage.rs` da (`Wear`: sogʻliq, olov, balonlar, pachoqlar, singan oynalar), test ularni sayt raqamlari bilan solishtiradi. `crates/game/src/damage.rs` zarbalarni yigʻadi, tutun, olov va ovozni chiqaradi, `crumple.rs` kuzovni egadi.

- Zarba qanchalik qattiq boʻlsa, shikast shunchalik katta. Oddiy urilishdan mashina yonmaydi, superkarlar besh baravar chidamli (`tough`, `cars.json`).
- Kuzov faqat haqiqatan urilgan va 110 m dan yaqin mashinada, faqat oʻzgargan qismlar uchun oʻz shaklini oladi. Buni boshqa oqim hisoblaydi (taxminan 10 ms), qolgan mashinalar umumiy shaklda qoladi.
- Shikastni mashinani yurgizayotgan oʻyin hal qiladi va `WearState` paketi bilan aytadi. Boshqalar tutun, ovoz va uchqunni eski va yangi holat farqidan chiqaradi.
- Qurollar uchun bitta joy bor: `Blows` ga mashina, nuqta va kuchni yozing. Politsiya yoki missiya ham shu orqali zarar yetkazadi. `Damage::fit()` haydovchi yoʻlida davom eta olishini aytadi.
- R mashinani toʻliq tuzatadi. Zirh garajda sotiladi.
- Sinash: `--hurt "3:hit 5:pop 7:burn 12:boom 19:mend"` haydalayotgan mashinaga soniya boʻyicha zarba, teshik balon, olov, portlash va tuzatish beradi (`tired`: sogʻliq 12). `"5:ram3@60"`: 5-soniyada mashinani eng yaqin 3-turdagi ustunga 60 km/soat bilan uradi (0 qalin daraxt, 1 yosh daraxt, 2 svetofor, 3 chiroq yoki sim ustuni).
- Daraxt va ustunlar: `shared::city::City::plant/posts/fell/stand`, hisobi `shared::physics` (`Post::cost`), koʻrinishi `game/src/posts.rs`. Yangi turdagi narsa shu roʻyxatga `plant` bilan qoʻshiladi. Tarmoqqa hech narsa yuborilmaydi: har bir oʻyin boshqalarning mashinasidan oʻzi biladi.

## Mayda ovozlar

`foley.rs`: tutqich, eshik, kamar, kalit, qoʻl tormozi, uzatma, burilish chirogʻi, kiyim, qadam (asfalt, plitka, oʻt), yiqilib turish, garaj pardasi, qushlar, shamol. Motor, gʻildirak va toʻqnashuv `sound.rs` da qoladi.

- Yozuvlar bitta faylda: `assets/foley.ogg` va `foley.json` (0,37 MB, hammasi CC0, roʻyxati `assets/foley-CREDITS.txt`). Ularni `python3 tools/sounds.py MANBALAR assets` yasaydi.
- Yangi ovoz: `sounds.py` ga `put(...)`, `foley.rs` dagi `Small` va `NAMES` ga bir xil tartibda nom, keyin istalgan tizimdan `ResMut<Little>`: `say` (joyi bor), `later` (kechikib yoki boshqa balandlikda), `close` (kabina ichida).
- Eshik ovozi koʻrinib turgan eshikdan chiqadi (`Shown.opened`), kim ochgani farqsiz. Eshik harakati `people/doors.rs` da: qulf boʻshaydi, eshik ogʻirligi bilan ochiladi, yopilishda tezlashib uriladi. Qoʻldan chiqqan eshik oʻzi yopiladi.
- Motor `Engines` orqali haydovchi oʻtirgach yarim soniyada oʻt oladi, tushganda oʻchadi, tortib olingan mashinada ishlab turaveradi.
- Noutbuk dinamiki 300 Hz dan pastini deyarli chiqarmaydi: test har bir ovozning shundan yuqori qismini oʻlchaydi. `FOLEY=/tmp/foley.raw cargo test everything_can` hammasini faylga yozadi.
## Koʻpriklar va yoʻl jihozlari

- Hammasi saytning `game/tiles.js` va `game/street.js` fayllaridan `tools/pack-page.js` orqali keladi. Ular yoki `public/city/tiles` oʻzgarsa, `node tools/pack.mjs` qayta ishga tushiriladi.
- Devorlar olti sonli: ikki uch, tepasi va pasti. Shu sabab koʻprik toʻsigʻi pastdagi yoʻlni toʻsmaydi. Chiroq va simyogʻochlarda ularning turgan balandligi ham bor.
- Belgi, skameyka, chiqindi qutisi va koʻcha nomi ustunlari umumiy koʻcha shaklida chiziladi; urilganda `posts.rs` dagi `break_off` oʻsha boʻlakni kesib oladi, `Gap` keyin qaytaradi.
- Sinov: `cargo test --release bridges_can_be_driven -- --ignored --nocapture` mashinani har bir koʻtarilgan yoʻldan haydab oʻtkazadi (261 tadan 260 tasi toza; qolgani 1501, 400 yonidagi oʻtkir burilish).

## Kun, tun va ob-havo

`day.rs` shahar soatini yuritadi: kunduzi bir soat 132 soniya, kechasi tezroq (jami taxminan 45 daqiqa). Jadval saytdagi `game/look.js` bilan bir xil, buni test tekshiradi. Yomgʻir ham soatdan kelib chiqadi, shuning uchun lokal tarmoqda hammada vaqt va ob-havo bir xil, tarmoqdan hech narsa yuborilmaydi. Boshqa modullar `Res<Day>` dan soʻraydi: `hour`, `rain`, `wet` (yoʻl sekin quriydi), `lamps` (chiroqlar qanchalik yongan), `flash`, `flashes` va `near` (chaqmoq), `clock()` (09:05). `pass(soat)` vaqtni oldinga suradi, faqat yakka oʻyinda ishlaydi.

- Osmonning yorugʻligi boshqa oqimda qayta hisoblanadi (`bake`), kadrni ushlab turmaydi. Quyosh, tuman va shaderlar `apply` da yangilanadi, yer ostida metro va garajning oʻz yorugʻligi qoladi.
- `lamps.rs`: shahardagi hamma chiroqning yerga tushgan yorugʻligi bitta 1024 x 1024 rasmda (2 m/nuqta), u oʻyinchi bilan birga siljiydi. `city.wesl` va `solid.wesl` uni bir marta oʻqiydi, shuning uchun chiroqlar soni tezlikka taʼsir qilmaydi. Haqiqiy chiroq faqat eng yaqin mashinalarning faralarida: sifatga qarab 1, 3 yoki 5 ta.
- `rain.rs`: 2200 ta tomchi, bitta chizish. Hoʻl asfalt va koʻlmaklar `city.wesl` da.
- Sinash: `--hour 22` soatni, `--rain 0.9` yomgʻirni toʻxtatib qoʻyadi.
## Radio
Mashinada **Q** stansiyani almashtiradi (Shift+Q orqaga, geympadda D-pad yuqoriga), oxirgisidan keyin radio oʻchadi. Tanlangan stansiya va radio ovozi sozlamalarda saqlanadi. Mashinada Q endi qurolni olmaydi: buning uchun 1-6 yoki gʻildirak.
- `crates/game/src/radio.rs`: stansiyalar roʻyxati saytdagi `public/city/vibe/radio.js` bilan bir xil (jonli “Doira FM” dan tashqari), qoʻshiqlar `public/city/vibe/music/` dan dasturning ichiga olinadi (39 MB).
- “Doʻppi FM” kuylari shu oʻyin uchun yasalgan: `scripts/radio`. Yangi qoʻshiq oʻzgarmas bit tezligidagi MP3 boʻlishi shart, `cargo test -p toshkent radio` tekshiradi.
- Radio tarmoqqa hech narsa yubormaydi, uni faqat mashinadagi oʻyinchining oʻzi eshitadi.
- Sinash: `--radio 20,30` shu soniyalarda Q ni bosadi; nima yangragani jurnalda.

## Missiyalar

Hammasi `crates/game/src/missions/` ichida, saytdagi `public/city/missions/` bilan bir xil ishlaydi. `mod.rs` missiyalarni yuritadi, `actors.rs` missiya odamlari va oʻzi yuradigan mashinalar, `hud.rs` ekrandagi yozuvlar, `minimap.rs` kichik xarita, `marks.rs` halqa va belgilar, `save.rs` pul va bajarilgan missiyalar (`missiyalar.json`, sozlamalar yonida), `chime.rs` ohanglar. Yoʻl topish `shared/src/nav.rs` da (yoʻllar saytning `roads.bin` faylidan), mashinani oʻzi haydash `shared/src/pilot.rs` da.

- Matnlar, mukofotlar va joylar saytdan olinadi: saytda oʻzgarsa, `node windows/tools/story.mjs` ni ishga tushiring, u `story.json` ni yozadi.
- `centre.json` kichik shahar uchun: saytdagi joyi shahardan tashqarida qolgan missiya shu yerdagi joylarda oʻynaladi. Hozirgi shaharda hammasi sayt joylarida.
- Mashinalar saytdagi nomi bilan soʻraladi (`car::kind("nexia")`), yoʻq boʻlsa Cobalt chiqadi.
- Boshqa qismlar uchun: pul `missions::save::Save` da (`earn`, `spend`, keyin `write`). Suhbat paytida `Me.hold` qahramonni toʻxtatadi, `Chase.scene` kamerani oladi.
- Tarmoqda har kim oʻz missiyasini oʻynaydi, missiya odamlari va mashinalari faqat uning oʻzida koʻrinadi.
- Sinash: `--mission issiq-non` shu missiyadan boshlaydi, `--play` missiyalarni oʻzi oʻynaydi va jurnalga yozib boradi: `cargo run -- --alone --window 640x360 --quality 0 --mission ogrini-quv --play`. Nomlar: issiq-non, nahorgi-osh, poyezdga-ulgur, toy-torti, tungi-poyga, ogrini-quv, yashirin-kuzatuv.

## Katta xarita

M (yoki pauzadagi “Xarita” qatori) toʻliq ekran xaritani ochadi: koʻcha, bogʻ, suv, bino, metro, mashhur joylar, garajlar, topshiriq beruvchilar, doʻstlar, oʻz mashinangiz, soat va ob-havo. Sichqoncha bilan yoki W A S D bilan suriladi, gʻildirak kursor turgan joyga yaqinlashtiradi, chap tugma (yoki Enter) nuqta qoʻyadi va oladi, boʻsh joy oʻyinchiga qaytaradi, Tab metro sxemasiga oʻtadi. Yakka oʻyinda xarita ochiqligida vaqt toʻxtaydi, tarmoqda toʻxtamaydi. Garajda, suhbatda va oʻlganda ochilmaydi.

- Kod `crates/game/src/atlas/` ichida: `data.rs` faylni ochadi, `sheet.rs` va `atlas.wesl` chizadi (koʻchalar har kattalikda aniq, chunki rasm emas, chiziq), `names.rs` nomlarga boʻsh joy topadi, `page.rs` yozuv va belgilar, `icons.rs` belgilar, `mod.rs` tugmalar, yoʻl va nuqta.
- Nuqta `way::Way.mark` da turadi, kichik xarita va yoʻl koʻrsatkich oʻsha yerdan oladi. Shaharda u baland pushti nur, 15 m qolganda oʻzi oʻchadi. `Way.job` xaritada yashil yoʻl bilan koʻrinadi. Nuqta saqlanmaydi.
- **Belgi qoʻshish:** istalgan entityga `atlas::Pin` qoʻying, entity yoʻqolsa belgi ham yoʻqoladi. `at: None` boʻlsa belgi entityning `Transform`i bilan yuradi:
  `commands.spawn(Pin { name: "Non doʻkoni".into(), icon: Icon::Food, colour: Icon::Food.colour(), at: Some(Vec2::new(x, z)) })`
  Yangi tur kerak boʻlsa `icons.rs` dagi `Icon`, `ALL` va `draw` ga qoʻshing, izohlar roʻyxatiga oʻzi tushadi. `blip: true` boʻlgan `marks::Mark` ham oʻzi koʻrinadi. Xaritani koddan ochish: `Atlas.wish = true`.
- Ekranni yopadigan boshqa sahifa `ui::Cover` ni `tuning::Doors` dan keyin yozsin, aks holda garaj uni oʻchirib qoʻyadi.
- `atlas/city.bin` ni `node windows/tools/atlas.mjs` yozadi (`three` kerak). Shahar kattalashsa, uni qayta ishga tushiring. Videoxotirada 8 MB atrofida joy oladi.
- Sinash: `--map X,Z,KATTALIK` xarita ochiq holda boshlaydi (0.14 butun shahar, 6 eng yaqin), `--mark X,Z` nuqta bilan.

## Garaj

Mashina sotib olish, sotish va tyuning. Hammasi `crates/game/src/tuning/` ichida, narx va qoidalar saytdagi `public/city/garage/` bilan bir xil. `places.rs` garajlar joyi, `hall.rs` koʻchadagi bino va ichkari zal, `screen.rs` ekran va xaridlar, `keep.rs` oʻyinchining mashinalari (`missiyalar.json` ichidagi `garage` qismi, pul ham oʻsha faylda), `dress.rs` va `coat.wesl` boʻyoq, disk, oyna va spoyler koʻrinishi, `mod.rs` kirish, chiqish va kamera. Tyuningning tarmoqdan oʻtadigan qisqa yozuvi `shared/src/style.rs` da.

- Oʻyinchi oq Cobalt bilan boshlaydi, qolganini missiya puliga oladi. Pauzadagi “Mashinalarim” sahifasida faqat uning oʻz mashinalari turadi. Koʻchadan olingan mashinani garajda rasmiylashtirish mumkin.
- Zal shaharning 1500 m ostida quriladi, faqat ichkarida turganda bor. Garaj ochiq payt `ui::Cover` ekrandagi yozuvlarni yashiradi va qahramonni toʻxtatadi: yangi yozuv qoʻshsangiz, unga ham qarang.
- Uzunligi 7 m dan katta mashina eshik oldiga sigʻmaydi, u eng yaqin yoʻlga chiqadi.
- Zirh (`Part::Armour`) har bir zarbaning 15, 30 yoki 45 foizini oladi.
- Joylar shahar markazida tanlangan (“Markaz” saytdagi bilan bir xil). Shahar fayli oʻzgarsa, `garages_stand_on_free_ground` testi garaj devor, daraxt yoki yoʻl ustida qolmaganini tekshiradi. Yangi joyni `cargo test -p toshkent find_places -- --ignored --nocapture` topib beradi.
- `VehicleState.style` tarmoq xabarini oʻzgartirdi: 0.1.3 bilan birga oʻynab boʻlmaydi, chiqarishdan oldin `MAGIC` oshirilishi kerak.
- Zalning rasmlari saytdagi kod bilan chizilgan: `public/city/garage/room.js` oʻzgarsa, `node windows/tools/garage.mjs` ni ishga tushiring.
- Sinash: `--garage 0..7` shu garaj ichidan, `--door 0..7` uning eshigi oldida mashinada boshlaydi, `--car nexia` sinash uchun boshqa mashina beradi (u oʻyinchiniki boʻlmaydi): `cargo run -- --alone --window 1280x720 --quality 1 --door 1 --car arslon`.

## Politsiya
Qoidalari brauzerdagidek (`public/city/police/`). Har bir oʻyin oʻz oʻyinchisi atrofidagi patrullarni yuritadi, boshqalar ularni tarmoqdan oddiy mashina va odam sifatida koʻradi.
- `police/mod.rs`: `Police` resursi. Boshqa modullar uchun: `stars`, `crime(ball, eng_kami, matn)`, `clear()`, `say(matn, soniya)`, `enabled`. Shu yerda oʻyinchi nima qilgani topiladi: odamni yoki mashinani urish, qizil chiroq, oʻq uzish va hujum (`arms::Violence` xabari). Hibs paytida `Me.caught` qahramonni toʻxtatadi, `Me.hold` ga tegilmaydi. Xodimni oʻq bilan oʻldirsa boʻladi: tekkani kamida 3 yulduz, oʻlgani har safar yana bitta, oʻrniga boshqa patrul keladi. Ichida xodimi bor patrul mashinasi ham olinadi: `Stolen` xabaridan 3 yulduz, tushirilgan xodim oʻgʻrining ortidan yuguradi (`Stray`). Politsiya xodimni mashinaga oʻzi oʻtqazadi, shuning uchun `theft.rs` `Beat` mashinalariga haydovchi qoʻymaydi. Sinash: `--walk "8:rob"` patrulni oldiga chiqib toʻxtatadi va oladi.
- `police/beat.rs`: patrul, quvish, yoʻl toʻsish va tikanli lenta, jarima, hibs. Jarima `missions::save::Save` dagi puldan yechiladi; pul boʻlmasa ogohlantirish yoziladi. Hibsda ketayotgan missiya yutqaziladi.
- `police/walk.rs`: xodim mashinalarni aylanib yuradi. `people/tablet.rs`: qoʻldagi planshet va jarima varaqasi. `police/hud.rs`: yulduzlar va hibs yozuvi. `police/tour.rs`: `--cruise`.
- `shared/pursuit.rs`: quvib haydash va iz; `shared/nav.rs`: koʻchalar boʻylab yoʻl; `Car::puncture`: teshilgan balon.
- Forma, planshet va mashina bezagi brauzer kodidan `tools/pack-police.mjs` bilan olinadi. Politsiya mashinasi `cars.json` da `ppx`, xodim `looks::OFFICER`; tasodifiy odam tanlashda faqat `looks::FOLK` ishlatiladi.
- Tarmoq: `CarState` da ikki bit (chiroqlar, sirena ovozi), `PersonState.note` (oʻyinchida yulduzlar, xodimda jarima qancha yozilgani). Eski versiya bilan mos emas: `MAGIC` oshirilishi kerak.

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

## Doʻkonlar, uylar va biznes

Shaharda 23 ta joy bor: 4 kiyim doʻkoni, 3 sartaroshxona, 5 oshxona, 6 uy, 5 biznes. Hammasi bir xil ishlaydi: eshik oldida halqa, `E`, chetda narxlar paneli, kamera qahramonga old tomondan qaraydi. Strelkalar kiydirib koʻradi, `Enter` sotib oladi, `Esc` orqaga. Xaltadagi somsa `G` bilan yoki telefondagi «Xalta»dan yeyiladi. Missiya va ish vaqtida yoki yulduz boʻlsa, eshik yopiq.

- `places/spots.rs`: joylar va ularning boʻsh yerda turishini tekshiradigan test (`find_spots` yangisini qidiradi). `front.rs`: peshtaxtalar (har biri ikkita mesh, bitta rasm `assets/places.webp`, uni `tools/places.py` chizadi). `keep.rs`: narxlar va saqlanadigan narsalar. `screen.rs`: panel. `dress.rs`: kiyimni fonda tayyorlab kiydiradi. `mod.rs`: eshik, sotuvchilar, ovqatlanish, uyqu, talonchilik, telefon ilovalari.
- `people/attire.rs`: istalgan qahramonning koʻylagi, shimi, poyabzali va sochini boʻyaydi, soqol, bosh kiyim, koʻzoynak va sumka yasaydi. Bosh kiyimi modelning oʻziga yopishgan 8 kishiga bosh kiyim va soch rangi, ayollarga soqol taklif qilinmaydi.
- Saqlash: `Save.shops` (bitta maydon). Boshqa qismlar uchun: `save.shops.owns(i)`, `homes`, `wear`, `snacks`, `start()` (oʻyin uydan boshlansa, joyi).
- Biznes narxini 2 soat oʻyinda qoplaydi, kassa bir shahar kunida (43 daqiqa) toʻladi. Uyqu daromad bermaydi.
- Talonchilik: kiyim yoki ovqat sotuvchisiga qurol 3 soniya qaratilsa, 40 000 dan 150 000 soʻmgacha beradi, 2 yoki 3 yulduz, doʻkon 15 daqiqa yopiq. Sotuvchiga oʻq tegmaydi (`body.spared`), qoʻlini koʻtaradi (`body.yields`).
- Lokal tarmoqda har kim oʻzi uchun savdo qiladi; kiyim boshqalarga koʻrinmaydi, chunki xabarda boʻsh maydon yoʻq.
- Sinash: `--place 0..22` (ichida), `--place 0,buy` (oʻzi sotib oladi), `--place 7,rob` (oʻzi talaydi), `--place 0,stand` (eshik oldida). Bunda pul koʻp va hech narsa saqlanmaydi.

## Bank

«Yostiq bank» (toʻqima, bunday bank yoʻq) shaharda bitta, xaritada belgisi bor, doim ochiq. Eshigi oldida `E`: qora parda va zal. Zal shahar ostida, 1500 metr chuqurda, koddan yasalgan.

- Qurolsiz kirsangiz, oddiy mijozsiz: kassirlar `E` bilan gaplashadi. Zalda qurol oʻqtalsangiz yoki otsangiz: signal, 3 yulduz, hamma qoʻlini koʻtaradi, ikki qorovul otadi.
- Seyf eshigida `E` ni bosib turing: parma 45 soniya teshadi, bir yoki ikki marta tiqiladi (yana `E`). 95 soniyadan keyin ikki politsiyachi kiradi. Javonlarda 16 bogʻlam, har biriga bir soniya `E`; xalta ogʻirlashgani sari yugurish sekinlashadi (koʻpi bilan 20 %).
- Eshikdan chiqsangiz 4 yulduz va kutib turgan mashinalar. Pul yulduzlar oʻchganda tushadi: 1 bogʻlam 150 000, hammasi 600 000 soʻm. Oʻlim, hibs yoki doʻstlar oʻyiniga kirish: xalta ketdi. Boshlangan talondan keyin bank 30 daqiqa oʻyin vaqti yopiq (`Save.bank`). Xalta saqlanmaydi.
- Missiya yoki ish vaqtida va yulduz boʻlsa, eshik ochilmaydi. Ichkarida taksi va xarita belgisi ishlamaydi.
- `bank/`: `spot.rs` joyi va kim qayerda (`tools/bank.py` rasmi), `course.rs` talonning borishi (oʻyinsiz sinaladi), `build.rs` bino, `sound.rs` qoʻngʻiroq va parma, `mod.rs` hammasi birga. Qoidalar saytdagi `public/city/bank/` bilan bir xil. Devorlari serverda ham bor: `shared/src/vault.rs`.
- Sinash: `--bank stand` (eshik oldida), `look` (zalda), `rob` (oʻzi talaydi), `leave` (oʻzi chiqib ketadi), `die`, `caught`. Bunda hech narsa saqlanmaydi.

## Shahar ovozlari

`street.rs` shahar ovozini kod bilan yasaydi, fayl yoʻq: soatga qarab mashinalar guvillashi, kunduzi qushlar, kechasi daraxtlar yonida chigirtka, balandda shamol, yomgʻir (koʻchada, tom ostida va mashinada har xil), chaqmoqdan keyin momaqaldiroq (uzoqrogʻi kechroq va boʻgʻiqroq). Yaqin daraxtdagi qushlar `foley.rs` da. Quloqsiz tekshirish: `RADIO_WAV=/tmp cargo test -p toshkent -- --nocapture street::` balandliklar jadvalini chiqaradi va ovozlarni WAV qilib yozadi.

## Suv, qayiq va vertolyot

- **Suv qayerda**: `tools/pack-city.mjs` har plitka uchun suv nuqtalarini `wet/<plitka>` ga qatorlar qilib yozadi (yerdagi yo‘l ostida suv yo‘q), oʻyin butun 21 km shaharnikini orqa fonda oʻqib, 1 metrli toʻr yigʻadi (`shared/src/water.rs`): qirg‘oqqacha masofa, chuqurlik (qirg‘oqdan pastlab 2,7 m gacha), eng yaqin quruqlik tomoni. Soʻrash: `town.city.water.depth(x, z)`, `town.city.water_at(x, z, y)`.
- **Suv sirti**: `game/src/water.rs`, `water.wesl`: to‘lqin, osmon va chiroqlar aksi, yomg‘ir tomchilari, 16 tagacha halqa. Suvga biror narsa tushsa `Splashes` ga `(joy, kuch 0..1)` qo‘shing: halqa, tomchi va ovoz o‘zi chiqadi.
- **Suzish**: `people/swim.rs` (`Mode::Swim`). Shift tezroq, nafas 13 soniyaga yetadi; sho‘ng‘ish yo‘q. Suvda qurol yashirinadi. Ko‘chadagi odamlar suvga kirmaydi. Mashina 9 soniyacha suzib turadi, keyin cho‘kadi, F bilan chiqiladi.
- **Qayiq va vertolyot**: `shared/src/craft.rs` (harakat), `game/src/craft/`: `mod.rs` (o‘tirish, boshqaruv, kamera, tarmoq), `model.rs`, `places.rs`, `sound.rs`. Uchta maydoncha va ikkita ko‘prikcha katta xaritada ko‘rinadi, bepul. Singan vertolyot 50 soniyadan keyin joyiga qaytadi. Yangi joy: `places.rs` ga qator qo‘shing, `there_is_room` sinovi joy bo‘shligini tekshiradi.
- **Samolyot**: `craft.rs` dagi `Plane`, sonlari sayt bilan (`public/city/craft/physics.js`) bir xil. Aeroportda 2400, Tuzelda 1500 metrli yo‘lak (`places.rs`, `FIELDS`; `there_is_room` 1100 metr yugurish yo‘lini tekshiradi). 95 km/soatda, 140–240 metrda ko‘tariladi, 200 km/soatgacha uchadi, 79 km/soatdan sekinda tezlik yetmaydi, qo‘yib yuborilsa tekislanadi, shahar chetida o‘zi buriladi. Uzoqda qoldirilgani 90 soniyadan keyin joyiga qaytadi. Sinash: `--plane fly`, `land`, `stall`, `jump`, `crash`, `tour`; `1/fly` Tuzeldan.
- **Parashyut**: havoda F sakrash, bo‘sh joy ochish (`Mode::Glide`).
- **Uylar tepasi**: `city.roof_at(x, z)` tom balandligi, `city.wall_at` istalgan balandlikdagi devor. Mashhur binolarning gumbazi va minorasi rasmining uchburchaklaridan olinadi (`Dome`). `height_at` tomni faqat undan 6 metrgacha tepada turganga aytadi.
- **Tarmoq**: xabarlar o‘zgarmagan. Vertolyot, qayiq va samolyot `VehicleState` bo‘lib boradi: `model` 200, 201 va 202, `number` 60000 dan; `rpm` parrak, `steer` butunlik, `horn` ichida odam bor, `braking` singan.
- **Sinab ko‘rish**: `--swim`; `--heli auto`, `land`, `jump`, `crash`; `--boat boat`; o‘z rejangiz: `--heli "0/4:1,0,0,0 12:0,0,1,0 20:use 23:jump"` (nechanchisi / soniya: yuqori, burilish, oldinga, yonga; `view` kamerani almashtiradi).

## Tez yordam
Qoidalari brauzerdagidek (`public/city/medics/`). Koʻchada halok boʻlgan yoki ogʻir yaralangan odamga 103 mashinasi keladi. Oʻyinchining oʻzini olib ketmaydi, u xontaxtada qaytadi. Bolalar yaralanmaydi.
- `medics/mod.rs`: chaqiruv, mashinani tanlash va haydash, bemor yonida toʻxtash. `medics/crew.rs`: feldsher va shifokor nima qiladi (`Step`). `medics/props.rs`: jomadon va zambil. `people/body/care.rs`: tiz choʻkish, koʻkrakni bosish, zambilni itarish, unda yotish (`Care`, `Bed`), hushiga kelish (`Body::revive`).
- `Claimed`: tez yordam yoʻlda ekan, yotganlarni `crowd.rs` va `police/beat.rs` koʻchadan olib tashlamaydi. `Body::waits`: ogʻir yaralangan odam yordamsiz turmaydi.
- Mashinani F bilan olib ketsa boʻladi (bitta yulduz), H sirenani yoqadi va oʻchiradi. Garajdan olingan tez yordamda ham shunday.
- Har bir oʻyin oʻz oʻyinchisi atrofidagi bitta mashinani yuritadi, boshqalar uni tarmoqdan koʻradi. Tarmoq xabari oʻzgarmagan, lekin odamlar roʻyxati uzaygan.
- Forma `tools/pack-medics.mjs` bilan olinadi (`assets/medics.pak`, 1,5 MB). Sinash: `--medics 2` oʻyinchi yoniga ikki kishini yiqitadi va kamera tez yordamni koʻrsatadi; `--medics 2,steal` mashinani olib ketadi, `2,shoot` shifokorga, `2,ambush` yoʻldagi haydovchiga oʻq uzadi.
## Odamlarning aqli (`minds/`)

- Koʻchadagi har bir odam va haydovchi 180 kishidan biri: ismi, yoshi, feʼl-atvori, kayfiyati va oʻyinchini eslab qoladigan xotirasi bor. Umumiy qism `crates/shared/src/minds/` da (saytdagi bilan bir xil odamlar, gaplar va mashqlar), oʻyinga ulangan qism `crates/game/src/minds/` da.
- Mashinadan qochish, gaz va tormozni bosish, mushtlashish uchta kichik oʻrgatilgan tarmoq bilan boshqariladi. Xato (urilish, avariyaga yaqin qolish, yutqazilgan mushtlashish) fonda, bitta yadroning chorak qismida mashq qilinadi; yangi ogʻirliklar faqat natija yaxshilansa olinadi. Qizil chiroq, yoʻl berish va oxirgi tormoz qoidada qoladi.
- Oʻrganilgani va xotira oʻyinchi papkasidagi `minds.json` da saqlanadi; buzilgan yoki eski fayl oʻrniga boshlangʻich holat olinadi.
- `Passer.minded` belgisi bor odamni `crowd.rs` va `arms/` ning sodda qoidalari boshqarmaydi. Boshqa qismlar uchun xabarlar: `arms::Harm` (kim kimni urdi), `arms::Bang` (oʻq yoki portlash ovozi), `minds::Reported` (kimdir politsiya chaqirdi, hozircha hech kim oʻqimaydi).
- Gaplar odam ustida matn boʻlib chiqadi (koʻpi bilan toʻrtta, 32 m gacha), soʻkinishni sozlamalardagi “Soʻkinish” oʻchiradi. Yangi gap avval oʻyin muallifiga koʻrsatiladi. Gaplar tarmoqda yuborilmaydi, paket oʻzgarmagan.
- Bolalar soʻkinmaydi, ular bilan mushtlashilmaydi va janjallashilmaydi.
- Qayta oʻrgatish: `cargo run --release -p shared --example train walker 300`. Sinash: `--folk box|ram|hunt|tail|gun` (oʻyinchi oʻzi janjal qidiradi), jurnal uchun `RUST_LOG=toshkent=debug`.

## Yutuqlar, oltin piyolalar, tramplinlar (`feats/`)

- **Oltin piyola**: 50 ta, 42 tasi uylar orasida, 8 tasi baland tomlarda (vertolyot kerak). Har biri 25 000 soʻm, hammasi uchun yana 10 000 000. **Tramplin**: 12 ta, xaritada yulduzcha bilan; belgilangan metrga uchib, gʻildirakda qoʻnsa 100 000 soʻm. **Yutuq**: 34 ta (`prizes.rs`), har biri pul beradi. Hammasi telefondagi «Yutuqlar» ilovasida, statistika ham shu yerda.
- Joylar `spots.rs` da. Shahar oʻzgarsa `cargo test feats` joy band boʻlganini aytadi, yangi joylarni `cargo test -p toshkent feats::spots::tests::find -- --ignored --nocapture` chiqaradi.
- Tramplin fizikada `Deck` (`shared/src/city.rs`): `low` dan `high` gacha koʻtariladi, `bend` uning egriligi. Yonlari past devor, pastdan kirib boʻlmaydi. 0,25 dan 2,6 soniyagacha uchib tushganda balon yorilmaydi.
- Saqlanishi: `missiyalar.json` ichida `feats`. Yangi yutuq uchun `PRIZES` ga qator qoʻshing: `now` qayerga yetganini, `goal` qancha kerakligini aytadi.
- Sinash: `--feat cup,N` (piyola yonida), `--feat ramp,N` (mashina tramplinga oʻzi haydaydi), `--feat show` (yozuv qanday chiqadi).

## Doʻstlar bilan oʻyinlar (`games/`, `shared/src/{games,track,arena,safe,last}.rs`)

- Oʻyinni ochgan odamning nusxasi (tarmoqdagi raqami 0) **hakam**: qoidalar faqat unda ishlaydi, holatni `Match.data` ichida hammaga yuboradi. Qolganlar soʻz yuboradi (`c.tell(nima, son, joy)`), hakamning `judge` funksiyasi uni tekshirib qoʻllaydi.
- Yangi oʻyin turi: `shared/src/games.rs` dagi `KINDS` ga qator, `games/` ichida `Play` ni bajaradigan tur, `begin()` da tanlash.
- Joylar sayt bilan bitta fayldan: `public/city/racing/tracks.json`, `public/city/shooting/maps.json` va `last.json`. Binolar oʻzgarsa ular saytning `tools/` skriptlari bilan qayta yasaladi. Tekshirish: `cargo test -p toshkent the_yards_are_outside -- --ignored`.
- Raqib qayerdaligi `Games::seen(id)` orqali yashiriladi: ism, xarita va ovoz shunga qaraydi.
- Sinash: `--match TUR,tanlovlar` oʻyinni oʻzi boshlab, oʻzi oʻynaydi. `--match 0,0,1,0,0,3` poyga, `--match 1,1,0` Seyf, `--match 2,0,0,0` Oxirgi qahramon. Tarmoqda sinash uchun ikkinchi nusxani `--join 127.0.0.1` bilan oching.

## Ovozli suhbat (`voice.rs`)

- Mikrofon 16 kHz, mu-law, 20 ms boʻlaklar, soniyasiga 16 KB, faqat gapirilganda yuboriladi. Boshida oʻchiq, N yoqadi. Doʻstlar hamma joyda eshitiladi, otishmada raqib faqat 40 m gacha.
- Mikrofonsiz sinash: `--tone` ovoz oʻrniga ohang yuboradi, ikkinchi nusxa jurnaliga `hears player` yozadi.

## Choyxona (`people/table.rs`, `Floor` shared/src/city.rs da)

- Soʻri polining balandligi 0,45 m, joylar `public/city/choyxona.json` dan. Halok boʻlgan oʻyinchi eng yaqin choyxonada `Mode::Table` holatida uygʻonadi. Sinash: `--walk 1:die`.

## Hovli oʻyinlari: penalti va basketbol (`balls/`)

- **Penalti**: uchta darvoza, besh zarba. Sichqoncha yoki strelkalar nishonni suradi, bosib turilsa kuch yigʻiladi, chiziqning qizil joyida toʻp darvoza ustidan oʻtadi. Darvozabon uchishidan oldin oʻsha yonga ogʻadi, har yutuqdan keyin tezroq va aniqroq boʻladi. **Basketbol**: uchta halqa, bir daqiqa, 1/2/3 joydan otiladi (1, 2, 3 ochko), ketma-ket uchinchi aniq otishdan boshlab ikki baravar.
- Kirish bepul yoki 5 000 / 10 000 soʻm garov, yutsa ikki baravar qaytadi, bir oʻyin kunida koʻpi bilan 50 000 soʻm tikiladi. Oʻyindan chiqib ketilsa garov qaytmaydi. Missiya, ish, poyga va qidiruv paytida yopiq.
- Sonlar va fizika `rules.rs` da, joylar `spots.rs` da. Ikkalasi saytdagi `public/city/balls/rules.js` va `spots.js` bilan bir xil boʻlishi shart: `cargo test balls` va `node scripts/balls.test.mjs` bir xil oltin sonlarni tekshiradi. Yangi joy: `cargo test -p toshkent balls::spots::tests::find -- --ignored --nocapture`.
- Tana harakati `poses.rs` da (tepish, otish, darvozabon), `Body.play` orqali yurish ustiga qoʻshiladi. Tarmoqqa hech narsa yuborilmaydi: boshqalar toʻpni ham, tepishni ham koʻrmaydi. Natijalar `missiyalar.json` ichida `balls`.
- Sinash: `--balls penalty,2,win,5000` oʻzi oʻynaydi. Birinchi soʻz `penalty` yoki `hoop`, soʻng joy (1–3), qanday (`card`, `play`, `win`, `lose`), garov, `again` (yana bir marta), `armed` (qoʻlida qurol bilan), oʻrtada uzish (`leave`, `walk`, `police`, `fall`, `die`). Faqat `--balls penalty,2` boʻlsa halqa yonida turadi.
