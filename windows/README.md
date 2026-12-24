# Tashkent Stories: Windows versiyasi

Brauzersiz oʻyin: bitta `Tashkent-Stories.exe`, oʻrnatish ham, yonida boshqa fayl ham kerak emas. Doʻstlar bitta lokal tarmoqda (Wi-Fi yoki kabel) CS2 dagidek oʻynaydi: bittasi oʻyin ochadi, qolganlar qoʻshiladi. Brauzerdagi oʻyin bu papkadan foydalanmaydi.

**Holati: birinchi sinov.** Shahar markazi (6 × 6 km), bitta mashina (Cobalt), haydash, lokal tarmoqda 16 kishigacha. Piyodalar, koʻcha harakati, missiyalar, politsiya, qurol va metro hali yoʻq.

## Oʻynash
Oxirgi versiya: [Releases](https://github.com/overlordbyte/tashkent-stories/releases). Faylni ochish kifoya.
- **Oʻyin ochish:** tarmoqdagi doʻstlar oʻyinni roʻyxatda koʻradi. Koʻrinmasa, oʻyinni ochgan odam pauzada (Esc) chiqadigan IP manzilni aytadi. Windows birinchi marta soʻraganda xususiy tarmoqqa ruxsat bering (UDP 27115).
- **Tugmalar:** W A S D yoki strelkalar, boʻsh joy qoʻl tormozi, C kamera, R yoʻlga qaytish, H signal, F3 tezlik koʻrsatkichi, F11 toʻliq ekran. Geympad ham ishlaydi.
- **Internet kerak emas.** Bor boʻlsa, oʻyin ochilganda GitHubda yangi versiya bor-yoʻqligini soʻraydi. Boʻlsa, oyna chiqadi, "Yangilash" bosilsa oʻzi yuklaydi, tekshiradi, oʻrniga qoʻyadi va qayta ochiladi.
- Sozlamalar `%APPDATA%\Tashkent Stories` da. Oʻyin toʻxtab qolsa, sababi oʻsha yerdagi `xato.txt` da. Oʻyin nima qilgani `jurnal.txt` da (oldingi safargisi `jurnal-oldingi.txt` da).

## Papkalar
| Papka | Nima uchun |
|---|---|
| `crates/game` | Oʻyinning oʻzi: grafika, ovoz, menyu, boshqaruv, yangilanish. Oʻyin ochgan odamning serveri ham shu faylning ichida |
| `crates/shared` | Haydash fizikasi, shahar (yer, devorlar, koʻchalar) va tarmoq; oynasiz sinaladi |
| `assets` | Faqat Windows versiyasiga kerak fayllar va yigʻilgan shahar |
| `tools` | `pack.mjs` shaharni bitta faylga yigʻadi, `release.sh` yangi versiyani chiqaradi |

## Yigʻish
[Rust](https://rustup.rs) va Node.js kerak. Repo papkasida:
```
npm install
npm install -g playwright && npx playwright install chromium
node windows/tools/pack.mjs
cd windows
cargo build --release
```
`pack.mjs` shaharni brauzerdagi oʻyin kodining oʻzi bilan chizadi va `assets/city.pak` ga yozadi (48 MB, repoga qoʻyilmaydi). Xarita yoki `game/tiles.js` oʻzgarsa, qayta ishga tushiring. `cargo` ni aynan `windows/` ichida ishga tushiring: Rust versiyasi shu yerda belgilangan. Linuxdan yigʻish: `cargo build --release --target x86_64-pc-windows-gnu` (mingw-w64 kerak).

Testlar: `cargo test`. Sinash uchun buyruqlar `crates/game/src/main.rs` boshida, masalan `--host`, `--join 127.0.0.1`, `--window 1280x720`, `--bench`.

## Yangi versiya chiqarish
1. `Cargo.toml` da `version` ni oshiring, `YANGI.md` ga nima yangiligini yozing. Tarmoq xabarlari oʻzgargan boʻlsa, `crates/shared/src/net.rs` dagi `MAGIC` ning oxirgi raqamini ham oshiring.
2. `.exe` ni yigʻing, ishga tushirib koʻring, kodni push qiling.
3. GitHubda [Actions](https://github.com/overlordbyte/tashkent-stories/actions/workflows/windows.yml) → "Run workflow". GitHub oʻyinni oʻzi yigʻadi va e'lon qiladi. Fayl toʻliq yetib borgandan keyingina versiya koʻrinadi va oʻyinlar uni taklif qila boshlaydi.

Shu ishni oʻz kompyuteringizdan ham qilsa boʻladi: `windows/tools/release.sh toshkent.exe` ([gh](https://cli.github.com) kerak).

## Ishlashi
- Rust va [Bevy](https://bevy.org) 0.20.1 (DirectX 12 yoki Vulkan).
- Har bir oʻyin oʻz mashinasini oʻzi hisoblaydi, shuning uchun boshqaruv tarmoqni kutmaydi. Holat UDP orqali soniyasiga 128 martagacha yuboriladi, oʻyin ochgan kompyuter uni darhol qolganlarga uzatadi; boshqalarning mashinasi oxirgi xabardan hozirgi paytga davom ettiriladi.
- Shahar tayyor boʻlaklardan orqa fonda yuklanadi, uzoqdagi daraxtlar yassi, soya va mayda bezaklar masofasi sifat darajasiga bogʻliq. Kadr sekinlashsa tasvir oʻlchami oʻzi kichrayadi.
