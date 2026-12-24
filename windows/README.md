# Tashkent Stories: Windows versiyasi

Brauzersiz oʻyin: bitta `Tashkent-Stories.exe`, oʻrnatish ham, yonida boshqa fayl ham kerak emas. Doʻstlar bitta lokal tarmoqda (Wi-Fi yoki kabel) CS2 dagidek oʻynaydi: bittasi oʻyin ochadi, qolganlar qoʻshiladi. Brauzerdagi oʻyin bu papkadan foydalanmaydi.

**Holati: sinov.** Shahar markazi (6 × 6 km), piyoda yurish, koʻchadagi odamlar, bitta mashina (Cobalt), lokal tarmoqda 16 kishigacha. Koʻcha harakati, boshqa mashinalar, missiyalar, politsiya, qurol va metro hali yoʻq.

## Oʻynash
Oxirgi versiya: [Releases](https://github.com/overlordbyte/tashkent-stories/releases). Faylni ochish kifoya.
- **Oʻyin ochish:** tarmoqdagi doʻstlar oʻyinni roʻyxatda koʻradi. Koʻrinmasa, oʻyinni ochgan odam pauzada (Esc) chiqadigan IP manzilni aytadi. Windows birinchi marta soʻraganda xususiy tarmoqqa ruxsat bering (UDP 27115).
- **Tugmalar:** W A S D yoki strelkalar, F mashinaga oʻtirish va tushish. Piyoda: Shift tez yugurish, boʻsh joy sakrash, R mashinani chaqirish. Mashinada: boʻsh joy qoʻl tormozi, R yoʻlga qaytish, H signal. C kamera, F3 kadr tezligi, F11 toʻliq ekran. Geympad ham ishlaydi.
- **Internet kerak emas.** Bor boʻlsa, oʻyin ochilganda GitHubda yangi versiya bor-yoʻqligini soʻraydi. Boʻlsa, oyna chiqadi, "Yangilash" bosilsa oʻzi yuklaydi, tekshiradi, oʻrniga qoʻyadi va qayta ochiladi.
- Sozlamalar `%APPDATA%\Tashkent Stories` da. Oʻyin toʻxtab qolsa, sababi oʻsha yerdagi `xato.txt` da. Oʻyin nima qilgani `jurnal.txt` da (oldingi safargisi `jurnal-oldingi.txt` da).

## Papkalar
| Papka | Nima uchun |
|---|---|
| `crates/game` | Oʻyinning oʻzi: grafika, ovoz, menyu, boshqaruv, yangilanish. Oʻyin ochgan odamning serveri ham shu faylning ichida |
| `crates/shared` | Haydash fizikasi, shahar (yer, devorlar, koʻchalar) va tarmoq; oynasiz sinaladi |
| `assets` | Faqat Windows versiyasiga kerak fayllar va yigʻilgan shahar |
| `tools` | `pack.mjs` shahar va odamlarni ikkita faylga yigʻadi, `synth-check.mjs` dvigatel ovozini brauzerdagisi bilan solishtiradi, `release.sh` yangi versiyani chiqaradi |

## Yigʻish
[Rust](https://rustup.rs) va Node.js kerak. Repo papkasida:
```
npm install
npm install -g playwright && npx playwright install chromium
node windows/tools/pack.mjs
cd windows
cargo build --release
```
`pack.mjs` shaharni brauzerdagi oʻyin kodining oʻzi bilan chizadi va `assets/city.pak` (77 MB) hamda `assets/people.pak` (29 MB) ga yozadi, ular repoga qoʻyilmaydi. Xarita yoki `game/` dagi shahar kodi oʻzgarsa, qayta ishga tushiring. `cargo` ni aynan `windows/` ichida ishga tushiring: Rust versiyasi shu yerda belgilangan. Linuxdan yigʻish: `cargo build --release --target x86_64-pc-windows-gnu` (mingw-w64 kerak).

Testlar: `cargo test`. Sinash uchun buyruqlar `crates/game/src/main.rs` boshida, masalan `--host`, `--join 127.0.0.1`, `--window 1280x720`, `--bench`. `--eye X,Y,Z,X,Y,Z` kamerani bir joyga qoʻyadi (qayerda turadi, qayerga qaraydi), `--walk` qahramonni oʻzi yurgizadi. Dvigatel ovozi `public/city/car/engine-worklet.js` bilan bir xil boʻlishi kerak: `node windows/tools/synth-check.mjs`.

## Yangi versiya chiqarish
1. `Cargo.toml` da `version` ni oshiring, `YANGI.md` ga nima yangiligini yozing. Tarmoq xabarlari oʻzgargan boʻlsa, `crates/shared/src/net.rs` dagi `MAGIC` ning oxirgi raqamini ham oshiring.
2. `.exe` ni yigʻing, ishga tushirib koʻring, kodni push qiling.
3. GitHubda [Actions](https://github.com/overlordbyte/tashkent-stories/actions/workflows/windows.yml) → "Run workflow". GitHub oʻyinni oʻzi yigʻadi va e'lon qiladi. Fayl toʻliq yetib borgandan keyingina versiya koʻrinadi va oʻyinlar uni taklif qila boshlaydi.

Shu ishni oʻz kompyuteringizdan ham qilsa boʻladi: `windows/tools/release.sh toshkent.exe` ([gh](https://cli.github.com) kerak).

## Ishlashi
- Rust va [Bevy](https://bevy.org) 0.20.1 (DirectX 12 yoki Vulkan).
- Har bir oʻyin oʻz mashinasini oʻzi hisoblaydi, shuning uchun boshqaruv tarmoqni kutmaydi. Holat UDP orqali soniyasiga 128 martagacha yuboriladi, oʻyin ochgan kompyuter uni darhol qolganlarga uzatadi; boshqalarning mashinasi oxirgi xabardan hozirgi paytga davom ettiriladi.
- Shahar tayyor boʻlaklardan orqa fonda yuklanadi, uzoqdagi daraxtlar yassi, soya va mayda bezaklar masofasi sifat darajasiga bogʻliq. Kadr sekinlashsa tasvir oʻlchami oʻzi kichrayadi.

## Umumiy asos: odam, mashina, tarmoq
Koʻcha harakati, politsiya, qurol va missiyalar shu qismlar ustiga quriladi.
- **Mashina** (`car.rs`): har bir mashinada `Ride` bor (turi, joyi, tezligi, kim qaysi oʻrindiqda). `Mine`: uni shu kompyuter harakatlantiradi, `Remote`: boshqasi. Turlari `KINDS` roʻyxatida, yangisi oxiriga qoʻshiladi, chunki tarmoqda tartib raqami yuboriladi; dvigatel ovozi ham shu yerda (`Voice`).
- **Odam** (`people/`): `Person` qahramonga, doʻstlarga va koʻchadagilarga umumiy (`body.rs` harakat, `fall.rs` yiqilish, `hero.rs` oʻyinchi, qolganlari koʻchadagi odamlar). Boʻlgan ishlar `Happened` xabari bilan aytiladi: qadam, eshik, yiqilish; ovoz shuni eshitadi.
- **Kadrdagi tartib:** tarmoq → `Driving` → `People::Think` → `People::Move` → `People::After` → kamera va ovoz.
- **Tarmoq** (`lan.rs`, `shared/net.rs`): har bir oʻyin oʻz odami va mashinasini hisoblab yuboradi. Birovning boʻsh mashinasiga oʻtirgan odam uni oʻziga oladi.
- Bolalarga hech narsa zarar yetkazmaydi, ular nishon ham, haydovchi ham boʻlmaydi.
