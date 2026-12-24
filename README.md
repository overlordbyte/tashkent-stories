# GTA in Taşkent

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

`.env` boʻlmasa ham oʻyin ochiladi, faqat akkauntsiz.

## Baza
- `lib/migrations.js`: jadvallar. Server birinchi soʻrovda ularni oʻzi yaratadi. Oʻzgartirish uchun roʻyxat oxiriga yangisini qoʻshing, eskisini tahrirlamang.
- `players`: ism va parol (scrypt bilan yashirilgan). `sessions`: kirishlar, 30 kun. `saves`: pul, missiyalar, turgan joy.
- `app/api/`: `auth/register`, `auth/login`, `auth/logout`, `me`, `save`, `top`, `health`.
- `app/sync.js`: oʻyin holatini har 15 soniyada va missiya tugaganda saqlaydi.
- Bazani koʻrish: `docker compose exec db psql -U toshkent`
- Zaxira: `docker compose exec -T db pg_dump -U toshkent toshkent > zaxira.sql`

## Birga oʻynash
- `live/city.mjs`: birga oʻynash qoidalari. Uni Dockerda `live/server.mjs`, Vercelda `app/api/ws` ishga tushiradi. `live/bus.mjs`: Vercelda bir nechta nusxa ishlasa, ularni PostgreSQL (LISTEN/NOTIFY) orqali bogʻlaydi. Oʻyinchilar joyi, mashinasi va suhbat shu orqali oʻtadi, bazaga hech narsa yozilmaydi. Ism akkauntdan olinadi, akkauntsiz oʻyinchi "Mehmon 123" boʻladi.
- `public/city/multiplayer/`: oʻyin tomoni. `app/api/live` brauzerga xizmat manzilini aytadi.
- Bitta kompyuterda sinash: http://localhost:3000 ni ikkita oynada oching.
- Bir xil Wi-Fi dagi doʻstingiz bilan: u brauzerida `http://KOMPYUTERINGIZ-IP:3000` ni ochadi (Windowsda IP: `ipconfig`). Brandmauer 3000 va 3001 portlarga ruxsat bersin.
- Hozircha har bir oʻyinchining koʻchasidagi begona mashinalar va piyodalar oʻziniki, boshqalarga koʻrinmaydi.

## Vercelga chiqarish
Uchala qism (sayt, baza, birga oʻynash) Vercelda ishlaydi, boshqa server kerak emas.

1. vercel.com da shu repodan yangi loyiha oching. Sozlamalarni oʻzgartirish shart emas: `vercel.json` bor, hudud Frankfurt.
2. Loyihada Storage boʻlimidan Neon (Postgres) qoʻshing, hududi Frankfurt, va loyihaga ulang. U `DATABASE_URL` va `DATABASE_URL_UNPOOLED` ni oʻzi yozadi.
3. Loyihani qayta deploy qiling (Redeploy): oʻzgaruvchilar faqat yangi deployda koʻrinadi. Jadvallar birinchi soʻrovda oʻzi yaratiladi.

Shundan keyin `main` ga har push yangi versiyani chiqaradi.

- Bazasiz ham ochiladi, lekin akkauntsiz, va oʻyinchilar bir-birini har doim ham koʻrmaydi.
- Bepul tarifda ulanish 5 daqiqada uziladi, shuning uchun brauzer undan oldin yangisiga oʻtadi, oʻyinchi buni sezmaydi.
- Bepul tarifda oyiga 360 GB-soat xotira bor. Kamida bitta oʻyinchi onlayn turgan har soat 2 GB-soat oladi, yaʼni oyiga taxminan 180 soat.
- Bepul (Hobby) tarif faqat notijorat loyihalar uchun.

## Oʻz serveringizda internetga chiqarishdan oldin
- Birga oʻynash uchun proksi `/live` ni 3001-portga WebSocket sifatida uzatsin (Host oʻzgarmasin), `.env` da `LIVE_URL=wss://SAYT/live` va `TRUST_PROXY=1` boʻlsin. Oʻyin sahifasi xizmatdan boshqa domenda boʻlsa, `LIVE_ORIGINS=https://SAYT` ham kerak.
- `.env` da `PGPASSWORD` ni almashtiring. Baza birinchi marta yaratilgandan keyin parol oʻzi almashmaydi.
- Oʻyin oldiga HTTPS beradigan proksi qoʻying va u `X-Forwarded-Proto` yuborsin.
- Mukofotni brauzer hisoblaydi. Server (`lib/rewards.js`) missiya toʻlaydiganidan ortigʻini kesadi, lekin missiya haqiqatan bajarilganini tekshirmaydi, yaʼni soxtalashtirish hali mumkin.
