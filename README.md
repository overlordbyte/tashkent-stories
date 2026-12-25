# Tashkent Stories

Brauzerda ishlaydigan, Toshkentning haqiqiy koʻchalari boʻylab yuriladigan ochiq dunyo oʻyini. Next.js, three.js, PostgreSQL.

Modellar va xarita mualliflari: [CREDITS.md](CREDITS.md).

# Toshkent oʻyini: ishga tushirish

## Docker bilan (oʻyin va baza birga)
Docker Desktop ochiq boʻlsin, keyin shu papkada:

    docker compose up -d --build

Oʻyin: http://localhost:3000. Birga oʻynash xizmati 3001-portda, uni ochish shart emas. Toʻxtatish: `docker compose down`. Maʼlumot `baza` hajmida saqlanib qoladi, `docker compose down -v` esa uni butunlay oʻchiradi.

### `npm ci` da sertifikat xatosi chiqsa
`UNABLE_TO_VERIFY_LEAF_SIGNATURE` yoki `SELF_SIGNED_CERT_IN_CHAIN`: ofis tarmogʻi yoki antivirus HTTPS ni oʻz sertifikati bilan qayta imzolayapti. Windows unga ishonadi, Docker ichidagi Linux esa uni bilmaydi. PowerShell da shu papkada Windows sertifikatlarini `certs/` ga chiqaring va qayta yigʻing:

    $root = Get-ChildItem Cert:\LocalMachine\Root, Cert:\CurrentUser\Root
    $mid = Get-ChildItem Cert:\LocalMachine\CA, Cert:\CurrentUser\CA | Where-Object { $_.Subject -ne $_.Issuer }
    @($root) + @($mid) | Sort-Object Thumbprint -Unique | ForEach-Object { '-----BEGIN CERTIFICATE-----'; [Convert]::ToBase64String($_.RawData, 'InsertLineBreaks'); '-----END CERTIFICATE-----' } | Set-Content -Encoding ascii certs\windows.pem
    docker compose up -d --build

Mac yoki Linuxda kerakli sertifikatni `certs/` ga `.pem` qilib qoʻying. Bu fayllar git ga tushmaydi va tayyor obrazga kirmaydi.

## Kod ustida ishlash
    docker compose up -d db
    copy .env.example .env      (Mac va Linuxda: cp)
    npm install
    npm run dev
    npm run live      (ikkinchi terminalda: birga oʻynash)

Oʻynash uchun akkaunt kerak, yaʼni baza ishlab turishi shart. Bazasiz sinash uchun: `GUESTS=1` (faqat oʻz kompyuteringizda, internetdagi serverda hech qachon).

## Baza
- `lib/migrations.js`: jadvallar. Server birinchi soʻrovda ularni oʻzi yaratadi. Oʻzgartirish uchun roʻyxat oxiriga yangisini qoʻshing, eskisini tahrirlamang.
- `players`: ism, parol (scrypt bilan yashirilgan) va tiklash kodining izi. `login_fails`: notoʻgʻri urinishlar, 10 tadan keyin 10 daqiqa kutiladi. `sessions`: kirishlar, 30 kun. `saves`: pul, missiyalar, garaj, tanlangan personaj, turgan joy.
- `app/api/`: `auth/register`, `auth/login`, `auth/logout`, `auth/reset`, `auth/code`, `me`, `save`, `top`, `health`.
- `app/sync.js`: oʻyin holatini har 15 soniyada va missiya tugaganda saqlaydi.
- Parol unutilsa: roʻyxatdan oʻtganda bir marta koʻrsatiladigan tiklash kodi bilan yangilanadi (`auth/reset`). Email soʻralmaydi.
- Bazani koʻrish: `docker compose exec db psql -U toshkent`
- Zaxira: `docker compose exec -T db pg_dump -U toshkent toshkent > zaxira.sql`

## Birga oʻynash
- `live/city.mjs`: birga oʻynash qoidalari. Uni Dockerda `live/server.mjs`, Vercelda `app/api/ws` ishga tushiradi. `live/bus.mjs`: Vercelda bir nechta nusxa ishlasa, ularni PostgreSQL (LISTEN/NOTIFY) orqali bogʻlaydi. Oʻyinchilar joyi, mashinasi va suhbat shu orqali oʻtadi, bazaga hech narsa yozilmaydi. Ism akkauntdan olinadi, akkauntsiz oʻyinchi kiritilmaydi.
- `public/city/multiplayer/`: oʻyin tomoni. `app/api/live` brauzerga xizmat manzilini aytadi.
- Bitta kompyuterda sinash: http://localhost:3000 ni ikkita oynada oching.
- Bir xil Wi-Fi dagi doʻstingiz bilan: u brauzerida `http://KOMPYUTERINGIZ-IP:3000` ni ochadi (Windowsda IP: `ipconfig`). Brandmauer 3000 va 3001 portlarga ruxsat bersin.
- Hozircha har bir oʻyinchining koʻchasidagi begona mashinalar va piyodalar oʻziniki, boshqalarga koʻrinmaydi.

## Shahar hayoti: telefon, doʻkonlar, suv va osmon

Qoidalari, narxlari va joylari Windows versiyasiniki bilan bir xil (`windows/README.md`). Har biri `public/city/` ichida alohida plagin:

- `phone/`: telefon (T): taksi chaqirish, taksi haydovchisi yoki kuryer boʻlish, kamera, xabarlar, bank. Boshqa plagin oʻz sahifasini `game.phone.add` bilan qoʻshadi.
- `places/`: kiyim doʻkoni, sartaroshxona, oshxona, uy va biznes. Eshik oldida E. Somsa xaltadan B bilan yeyiladi. Sotuvchiga qurol oʻqtalsangiz, kassani beradi va politsiya chaqiriladi.
- `craft/`: suzish, qayiq (Anhor va koʻl), vertolyot (uchta maydoncha), samolyot (aeroport va Tuzelda, yoʻlagi bilan) va parashyut (havoda boʻsh joy). Samolyot: W va S gaz va tormoz, 90 km/soatda pastga strelka bilan koʻtariladi, tugmalar qoʻyib yuborilsa oʻzi tekis uchadi; 80 km/soatdan sekinlashsa pastga choʻkadi. Harakat sonlari `physics.js` va Windows dagi `craft.rs` da bir xil, birini oʻzgartirsangiz ikkinchisini ham. Mashhur binolarning gumbaz va minoralari uchuvchiga qattiq (`city.roofAt`, `wallAt`).
- `feats/`: 50 ta oltin piyola, 12 ta tramplin, 34 ta yutuq va statistika.
- `car/`: „Chigirtka 28“ velosipedi (modeli `scripts/velosiped.mjs`, joylari `scripts/velo-joylar.mjs` → `car/velo.json`, hovli va bogʻlarda 243 ta). F minish, W pedal (25 km/soat), Shift tez haydash (42 km/soat, kuch tugaydi), boʻsh joy keskin tormoz, H qoʻngʻiroq. Dvigateli, yoqilgʻisi, radiosi yoʻq; missiya, taksi va garaj uni mashina deb olmaydi.
- `balls/`: hovli toʻp oʻyinlari. Uchta hovlida darvoza (besh penalti, darvozabon qaysi yonga ogʻishini oldindan sezdiradi), uchtasida basketbol savati (bir daqiqa, uchta joydan, uchinchi ketma-ket tushishdan boshlab ochko ikki baravar). Kirish bepul yoki 5 000/10 000 soʻm garov: hovli oʻyinchisidan koʻp qilsangiz ikki baravar qaytadi, bir oʻyin kunida jami 50 000 soʻmgacha tikiladi. Raqamlar `rules.js` da, Windowsdagi `balls/rules.rs` bilan bir xil: `node scripts/balls.test.mjs`.
- `bank/`: «Yostiq bank» (toʻqima bank): eshigida E, ichida zal, kassirlar va seyf. Qurol oʻqtalsangiz, signal chalinadi, 3 yulduz: seyf eshigiga E ni bosib turib parma oʻrnating (45 soniya, tiqilib qolsa yana E), bogʻlamlarni xaltaga soling, eshikdan chiqib politsiyadan qutuling. Pul (150 000 dan 600 000 soʻmgacha) yulduzlar oʻchgandagina tushadi, qoʻlga tushsangiz yoki oʻlsangiz xalta ketdi. Keyin bank 30 daqiqa oʻyin vaqti yopiq. `course.js` borishi, `spot.js` joyi, `build.js` binosi. Sinovi: `node --experimental-default-type=module scripts/bank.test.mjs`.
- `craft/`: suzish, qayiq (Anhor va koʻl), vertolyot (uchta maydoncha) va parashyut (havoda boʻsh joy).
- `feats/`: 50 ta oltin piyola, 12 ta tramplin, 35 ta yutuq va statistika.
- `extras/save.js`: shu qismlarning saqlanadigan holati va narxlari. Server uni `lib/progress.js` da tekshiradi, pul `missions/rewards.json` dagidan ortiq boʻla olmaydi.

Xaritadagi joylar roʻyxati endi odamni koʻchirmaydi, belgi qoʻyadi: u yerga haydab yoki taksida boriladi.

## Vercelga chiqarish
Uchala qism (sayt, baza, birga oʻynash) Vercelda ishlaydi, boshqa server kerak emas.

1. vercel.com da shu repodan yangi loyiha oching. Sozlamalarni oʻzgartirish shart emas: `vercel.json` bor, hudud Frankfurt.
2. Loyihada Storage boʻlimidan Neon (Postgres) qoʻshing, hududi Frankfurt, va loyihaga ulang. U `DATABASE_URL` va `DATABASE_URL_UNPOOLED` ni oʻzi yozadi.
3. Loyihani qayta deploy qiling (Redeploy): oʻzgaruvchilar faqat yangi deployda koʻrinadi. Jadvallar birinchi soʻrovda oʻzi yaratiladi.

Shundan keyin `main` ga har push yangi versiyani chiqaradi.

- Baza ulanmaguncha oʻyin boshlanmaydi: kirish oynasi "Server bilan aloqa yoʻq" deb turadi.
- Bepul tarifda ulanish 5 daqiqada uziladi, shuning uchun brauzer undan oldin yangisiga oʻtadi, oʻyinchi buni sezmaydi.
- Bepul tarifda oyiga 360 GB-soat xotira bor. Kamida bitta oʻyinchi onlayn turgan har soat 2 GB-soat oladi, yaʼni oyiga taxminan 180 soat.
- Bepul (Hobby) tarif faqat notijorat loyihalar uchun.

## Oʻz serveringizda internetga chiqarishdan oldin
- Birga oʻynash uchun proksi `/live` ni 3001-portga WebSocket sifatida uzatsin (Host oʻzgarmasin), `.env` da `LIVE_URL=wss://SAYT/live` va `TRUST_PROXY=1` boʻlsin. Oʻyin sahifasi xizmatdan boshqa domenda boʻlsa, `LIVE_ORIGINS=https://SAYT` ham kerak.
- `.env` da `PGPASSWORD` ni almashtiring. Baza birinchi marta yaratilgandan keyin parol oʻzi almashmaydi.
- Oʻyin oldiga HTTPS beradigan proksi qoʻying va u `X-Forwarded-Proto` yuborsin.
- Mukofotni brauzer hisoblaydi. Server (`lib/rewards.js`) missiya toʻlaydiganidan ortigʻini kesadi, lekin missiya haqiqatan bajarilganini tekshirmaydi, yaʼni soxtalashtirish hali mumkin.
