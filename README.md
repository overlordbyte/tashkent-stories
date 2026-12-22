# GTA in Taşkent

Brauzerda ishlaydigan, Toshkentning haqiqiy koʻchalari boʻylab yuriladigan ochiq dunyo oʻyini. Next.js, three.js, PostgreSQL.

Modellar va xarita mualliflari: [CREDITS.md](CREDITS.md).

# Toshkent oʻyini: ishga tushirish

## Docker bilan (oʻyin va baza birga)
Docker Desktop ochiq boʻlsin, keyin shu papkada:

    docker compose up -d --build

Oʻyin: http://localhost:3000. Toʻxtatish: `docker compose down`. Maʼlumot `baza` hajmida saqlanib qoladi, `docker compose down -v` esa uni butunlay oʻchiradi.

## Kod ustida ishlash
    docker compose up -d db
    copy .env.example .env      (Mac va Linuxda: cp)
    npm install
    npm run dev

`.env` boʻlmasa ham oʻyin ochiladi, faqat akkauntsiz.

## Baza
- `lib/migrations.js`: jadvallar. Server birinchi soʻrovda ularni oʻzi yaratadi. Oʻzgartirish uchun roʻyxat oxiriga yangisini qoʻshing, eskisini tahrirlamang.
- `players`: ism va parol (scrypt bilan yashirilgan). `sessions`: kirishlar, 30 kun. `saves`: pul, missiyalar, turgan joy.
- `app/api/`: `auth/register`, `auth/login`, `auth/logout`, `me`, `save`, `top`, `health`.
- `app/sync.js`: oʻyin holatini har 15 soniyada va missiya tugaganda saqlaydi.
- Bazani koʻrish: `docker compose exec db psql -U toshkent`
- Zaxira: `docker compose exec -T db pg_dump -U toshkent toshkent > zaxira.sql`

## Internetga chiqarishdan oldin
- `.env` da `PGPASSWORD` ni almashtiring. Baza birinchi marta yaratilgandan keyin parol oʻzi almashmaydi.
- Oʻyin oldiga HTTPS beradigan proksi qoʻying va u `X-Forwarded-Proto` yuborsin.
- Pulni brauzer hisoblaydi, server faqat shaklini tekshiradi, yaʼni uni soxtalashtirish mumkin. Koʻp kishilik oʻyindan oldin mukofotni server hisoblashi kerak.
