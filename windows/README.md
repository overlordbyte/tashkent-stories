# GTA in Taşkent: Windows versiyasi

**Holati: papkalar tayyor, birinchi sinov (bitta tuman, bitta mashina, lokal tarmoq) yozilyapti.** Brauzerdagi oʻyin bu papkadan foydalanmaydi.

Maqsad: brauzersiz, kompyuterga oʻrnatiladigan oʻyin. Doʻstlar bitta lokal tarmoqda (Wi-Fi yoki kabel) CS2 dagidek oʻynaydi: bittasi oʻyin ochadi, qolganlar qoʻshiladi.

## Papkalar
| Papka | Nima uchun |
|---|---|
| `crates/client` | Oʻyinning oʻzi, `toshkent.exe`: grafika, ovoz, boshqaruv |
| `crates/host` | Oynasiz server, `toshkent-host.exe`: alohida kompyuterda oʻyin ochib qoʻyish uchun |
| `crates/shared` | Ikkalasiga umumiy: tarmoq xabarlari, haydash fizikasi, qoidalar |
| `assets` | Faqat Windows versiyasiga kerak fayllar; modellar va xarita `public/city/` dan olinadi |
| `installer` | `.exe` oʻrnatuvchi |

## Lokal tarmoqda oʻynash (reja)
1. Bir oʻyinchi "Oʻyin ochish" ni bosadi. Server uning oʻyini ichida ishlaydi, oʻzi ham oʻynaydi.
2. Doʻstlarda oʻyin roʻyxatda oʻzi chiqadi (kompyuter lokal tarmoqqa UDP orqali eʼlon beradi). Chiqmasa, IP manzil yoziladi.
3. Internet, akkaunt va baza kerak emas. Pul va missiyalar oʻyin ochgan kompyuterda saqlanadi.
4. Oʻyin holatini server hal qiladi: oʻyinchilar tugmalarni yuboradi, server natijani qaytaradi.

## Dvijok (taklif)
Rust va [Bevy](https://bevy.org) 0.20. Oʻyinni yozish boshlanganda qoʻshiladi. Bevy yangi versiyalarida kod oʻzgarishi mumkin, shuning uchun versiya qatʼiy belgilanadi.

## Bosqichlar
1. Sinov: bitta tuman, bitta mashina, haydash. Tezligi va koʻrinishi brauzerdagi oʻyin bilan solishtiriladi, davom etish shunda hal qilinadi.
2. Lokal tarmoq: ikki kompyuter bir shaharda.
3. Butun shahar, piyodalar, koʻcha harakati.
4. Missiyalar, politsiya, qurol, metro.
5. Oʻrnatuvchi.

## Yigʻish
[Rust](https://rustup.rs) oʻrnatilgan boʻlsa, shu papkada `cargo build --release`. Hozircha chiqadigan dasturlar faqat "hali yozilmagan" deb yozadi.
