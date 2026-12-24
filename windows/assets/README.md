# Windows versiyasining oʻz fayllari

| Fayl | Nima |
|---|---|
| `city.pak` | Shahar, mashina va teksturalar, bitta faylda. Repoda yoʻq: `node windows/tools/pack.mjs` yaratadi |
| `people.pak`, `arms.pak` | Odamlar va qurollar (model, tekstura), shu buyruq yaratadi |
| `metro.pak` | Metro: 31 bekat, poyezdlar, liniyalar va sxema. Repoda yoʻq, uni ham `pack.mjs` yaratadi |
| `Oswald.ttf`, `Unbounded.ttf` | Metro yozuvlari shriftlari ([Oswald](https://fonts.google.com/specimen/Oswald), [Unbounded](https://fonts.google.com/specimen/Unbounded)), SIL OFL 1.1, matnlari `Oswald-OFL.txt` va `Unbounded-OFL.txt` |
| `GolosText.ttf` | Shrift, SIL OFL 1.1, matni `GolosText-OFL.txt` |
| `plates.jpg` | Raqam belgisi va harflari, brauzerdagi `traffic/plates.js` chizgan |
| `icon.ico` | Dastur belgisi |
| `garage/*.webp` | Garajning poli, devori, eshigi va yozuvlari, saytdagi `garage/room.js` chizgan, `node windows/tools/garage.mjs` yaratadi |

Mashinalar va xaritaning asli `public/city/` da. Repo ochiq: har bir yangi modelning litsenziyasi `CREDITS.md` ga yozilishi kerak.
