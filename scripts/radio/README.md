# Doʻppi FM kuylari

Sakkizta kuy shu yerdagi kod bilan yasaladi: `songs.py` da ohanglar, usullar va aranjirovka, `eng.py` da cholgʻular (doira, dutor, rubob, chang, garmon, nay, gʻijjak, surnay, karnay, bas) va pult. Ohanglar oʻzimizniki. Cholgʻu yozuvlarining bir qismi [VCSL](https://github.com/sgossner/VCSL) dan, CC0.

```
pip install numpy scipy soundfile
python samples.py yozuvlar
VCSL=yozuvlar OUT=chiqdi python songs.py toyxona     # nomsiz: hammasi
python check.py chiqdi/toyxona.wav                   # balandligi va tovush muvozanati, ffmpeg kerak
ffmpeg -i chiqdi/toyxona.wav -c:a libmp3lame -b:a 112k toyxona.mp3
```

Boshqa qoʻshiqlar bilan bir xil yangrashi uchun -15,8 LUFS ga keltiriladi. MP3 ning bit tezligi oʻzgarmas (CBR) boʻlishi shart: Windows versiyasi qoʻshiqni oʻrtasidan shunga qarab boshlaydi.
Yangi kuy: faylni `public/city/vibe/music/` ga qoʻying, `public/city/vibe/radio.js` va `windows/crates/game/src/radio.rs` dagi roʻyxatlarga yozing, muallif va litsenziyasini `CREDITS.md` ga kiriting.
