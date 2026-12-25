"""Draws assets/places.webp, the picture of all shop fronts: signs, windows, doors, colours. python3 tools/places.py
Its layout is known to crates/game/src/places/front.rs: signs 512x96 in two columns, windows below, squares of colour at the bottom."""
import random
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter, ImageFont

HERE = Path(__file__).resolve().parent.parent / "assets"
W, H = 1024, 2048
im = Image.new("RGB", (W, H), (40, 40, 44)); d = ImageDraw.Draw(im); R = random.Random(4)
def face(size, name="Unbounded", w=700):
    f = ImageFont.truetype(str(HERE / f"{name}.ttf"), size); f.set_variation_by_axes([w]); return f
# back, ink, line, big, small: the order is that of spots.in
SIGNS = [
    ((122, 28, 60), (255, 236, 214), (242, 184, 75), "Kiyinib ol", "ust-bosh, bosh-oyoq"), ((24, 72, 96), (240, 250, 255), (120, 214, 220), "Bozordan arzon", "deyishadi, tekshirmaganmiz"), ((60, 38, 92), (250, 236, 255), (232, 150, 210), "Kelinposhsha didi", "erkaklarga ham bor"), ((30, 34, 40), (250, 250, 245), (245, 184, 61), "Katta o‘lcham ham bor", "osh yeganlar uchun"),
    ((180, 36, 38), (255, 255, 250), (255, 226, 190), "Qaychi aka", "sartaroshxona"), ((20, 60, 70), (255, 246, 226), (240, 200, 90), "Kal bo‘lmaysiz", "sartaroshxona, va’da emas"), ((240, 234, 220), (40, 44, 60), (190, 40, 45), "Boshingiz bizda", "soch, soqol, suhbat"),
    ((196, 74, 24), (255, 246, 214), (255, 214, 90), "Kuyib qolgan somsa", "issig‘i shu yerda"), ((28, 96, 68), (252, 250, 226), (240, 196, 70), "Osh damda", "besh daqiqa, chin so‘z"), ((166, 30, 34), (255, 240, 214), (250, 200, 80), "Cho‘zma lag‘mon", "navbatni cho‘zmaydi"), ((18, 92, 108), (240, 252, 250), (160, 226, 200), "Choy tekin emas", "lekin suhbati tekin"), ((70, 36, 24), (255, 226, 180), (240, 120, 40), "Tutuni bizdan", "shashligi ham"),
    ((52, 74, 110), (240, 244, 250), (150, 180, 220), "3-podyezd", "lift juma kuni ishlaydi"), ((86, 92, 98), (250, 250, 250), (230, 190, 80), "7-podyezd", "domofon buzuq, chaqiring"), ((96, 60, 44), (255, 244, 226), (236, 190, 110), "1-podyezd", "oyog‘ingizni arting"), ((24, 30, 38), (248, 236, 200), (212, 168, 80), "Yevro podyezd", "konsyerj uxlayapti"), ((38, 88, 92), (250, 246, 226), (224, 178, 86), "Hovli 14", "it bor, lekin mehribon"), ((74, 90, 44), (252, 250, 226), (236, 200, 96), "Dala hovli", "gilos pishganda keling"),
    ((26, 94, 84), (252, 248, 224), (238, 190, 72), "Sabr choyxonasi", "shoshgan ichmaydi"), ((150, 84, 30), (255, 246, 220), (255, 206, 110), "Tandir aka", "novvoyxona, tongdan"), ((16, 84, 150), (244, 252, 255), (110, 210, 250), "Yaltir-yultur", "avtomoyka, yomg‘ir kafolatsiz"), ((150, 40, 96), (255, 240, 246), (255, 190, 210), "Kechir, jonim", "gullar do‘koni"), ((40, 36, 84), (250, 244, 255), (236, 190, 90), "Qaynona ma’qulladi", "kiyim do‘koni"),
]
SH = 88
for i, (back, ink, line, big, small) in enumerate(SIGNS):
    x, y = i % 2 * 512, i // 2 * SH
    d.rectangle([x, y, x + 511, y + SH - 1], fill=back)
    d.rectangle([x + 5, y + 5, x + 506, y + SH - 6], outline=line, width=3)
    for cx in (x + 24, x + 487):  # an eight-pointed star on both sides
        for a in (0, 45):
            q = Image.new("L", (31, 31), 0); ImageDraw.Draw(q).rectangle([6, 6, 24, 24], fill=255); q = q.rotate(a, resample=Image.BICUBIC); im.paste(Image.new("RGB", (31, 31), line), (cx - 15, y + SH // 2 - 15), q)
    s = 42
    while face(s).getlength(big) > 418: s -= 1
    d.text((x + 256, y + 37), big, font=face(s), fill=ink, anchor="mm"); d.text((x + 256, y + 69), small, font=face(18, "GolosText", 500), fill=line, anchor="mm")
top = 12 * SH  # 1056
def shade(x0, y0, x1, y1, a, b):
    for y in range(y0, y1): t = (y - y0) / (y1 - y0); d.line([x0, y, x1 - 1, y], fill=tuple(int(p + (q - p) * t) for p, q in zip(a, b)))
def frame(x, y, w, h, c, k=6): d.rectangle([x, y, x + w - 1, y + h - 1], outline=c, width=k)
# 0: window with clothes 512x256
x, y = 0, top; shade(x, y, x + 512, y + 256, (255, 238, 206), (214, 176, 132)); d.rectangle([x, y + 214, x + 511, y + 255], fill=(120, 84, 58)); d.line([x + 14, y + 40, x + 498, y + 40], fill=(90, 90, 96), width=5)
CL = [(176, 36, 44), (32, 72, 140), (240, 240, 236), (36, 120, 92), (226, 176, 60), (60, 44, 96), (28, 30, 36), (214, 110, 140), (90, 150, 190)]
for i, c in enumerate(CL):
    cx = x + 44 + i * 53; w = 20; dk = tuple(int(v * .72) for v in c); d.line([cx, y + 40, cx, y + 54], fill=(80, 80, 84), width=2)
    if i % 3 == 1: d.polygon([(cx - 14, y + 56), (cx + 14, y + 56), (cx + 22, y + 176), (cx + 3, y + 176), (cx, y + 92), (cx - 3, y + 176), (cx - 22, y + 176)], fill=c)
    elif i % 3 == 2: d.polygon([(cx - 10, y + 56), (cx + 10, y + 56), (cx + 14, y + 96), (cx + 26, y + 184), (cx - 26, y + 184), (cx - 14, y + 96)], fill=c); [d.line([cx + k, y + 100, cx + k * 2, y + 182], fill=dk, width=2) for k in (-8, 0, 8)]
    else: d.polygon([(cx - 9, y + 54), (cx + 9, y + 54), (cx + 26, y + 74), (cx + 20, y + 92), (cx + 15, y + 86), (cx + 16, y + 146), (cx - 16, y + 146), (cx - 15, y + 86), (cx - 20, y + 92), (cx - 26, y + 74)], fill=c); d.line([cx, y + 58, cx, y + 144], fill=dk, width=2)
for i in range(7):  # caps on the shelf
    cx = x + 50 + i * 68; d.pieslice([cx - 19, y + 190, cx + 19, y + 232], 180, 360, fill=[(18, 20, 24), (110, 18, 40), (20, 50, 46)][i % 3]); d.line([cx - 18, y + 209, cx + 18, y + 209], fill=(236, 230, 214), width=3); [d.ellipse([cx - 13 + k * 9, y + 198, cx - 8 + k * 9, y + 204], fill=(236, 230, 214)) for k in range(3)]
frame(x, y, 512, 256, (34, 36, 42), 8); d.rectangle([x + 253, y, x + 259, y + 255], fill=(34, 36, 42))
# 1: barber's window 512x256
x, y = 512, top; shade(x, y, x + 512, y + 256, (226, 240, 244), (164, 196, 204)); 
for i in range(2):
    cx = x + 130 + i * 250; d.ellipse([cx - 56, y + 22, cx + 56, y + 142], fill=(200, 160, 90)); d.ellipse([cx - 49, y + 29, cx + 49, y + 135], fill=(236, 246, 250)); d.polygon([(cx - 30, y + 118), (cx + 16, y + 40), (cx + 30, y + 52), (cx - 12, y + 130)], fill=(250, 254, 255))
    d.rounded_rectangle([cx - 34, y + 128, cx + 34, y + 200], 10, fill=(150, 30, 36)); d.rounded_rectangle([cx - 46, y + 186, cx + 46, y + 212], 8, fill=(122, 22, 28)); d.rectangle([cx - 6, y + 212, cx + 6, y + 246], fill=(150, 154, 160)); d.ellipse([cx - 32, y + 238, cx + 32, y + 252], fill=(110, 114, 120))
for i in range(9): d.rounded_rectangle([x + 222 + i % 3 * 24, y + 96 + i // 3 * 44, x + 238 + i % 3 * 24, y + 124 + i // 3 * 44], 3, fill=[(40, 120, 180), (230, 190, 70), (200, 60, 60), (60, 150, 110)][i % 4])
frame(x, y, 512, 256, (240, 240, 236), 9)
# 2: lit room behind a door with glass 192x320; 3: steel door of a block 192x320; 4: gate of a yard 384x320; 5: tiles 256x320
y = top + 256; x = 0; shade(x, y, x + 192, y + 320, (255, 232, 190), (196, 150, 104)); d.rectangle([x + 22, y + 176, x + 170, y + 302], fill=(92, 62, 44)); frame(x, y, 192, 320, (46, 48, 54), 14); d.rectangle([x, y + 158, x + 191, y + 172], fill=(46, 48, 54)); d.rounded_rectangle([x + 152, y + 146, x + 162, y + 210], 4, fill=(214, 216, 220)); d.rounded_rectangle([x + 46, y + 40, x + 146, y + 76], 5, fill=(28, 110, 78)); d.text((x + 96, y + 58), "OCHIQ", font=face(20), fill=(255, 255, 255), anchor="mm")
x = 192; shade(x, y, x + 192, y + 320, (98, 66, 50), (74, 48, 38)); frame(x, y, 192, 320, (46, 36, 32), 10)
for a, b in ((26, 120), (140, 292)): d.rectangle([x + 28, y + a, x + 164, y + b], outline=(124, 88, 68), width=4)
d.rounded_rectangle([x + 150, y + 122, x + 176, y + 176], 3, fill=(170, 174, 180)); [d.ellipse([x + 155 + k % 3 * 6, y + 130 + k // 3 * 8, x + 159 + k % 3 * 6, y + 134 + k // 3 * 8], fill=(40, 42, 46)) for k in range(12)]; d.rectangle([x + 60, y + 46, x + 132, y + 92], fill=(232, 226, 206)); d.text((x + 96, y + 60), "Eshikni", font=face(13, "GolosText", 600), fill=(60, 40, 40), anchor="mm"); d.text((x + 96, y + 77), "sekin yoping!", font=face(11, "GolosText", 600), fill=(150, 30, 30), anchor="mm")
x = 384; shade(x, y, x + 384, y + 320, (30, 104, 96), (18, 74, 70))
for k in range(2):
    gx = x + k * 192; d.rectangle([gx + 5, y + 5, gx + 186, y + 314], outline=(212, 172, 88), width=4)
    for r in range(2):
        cy = y + 84 + r * 152
        for a in range(0, 90, 22):
            q = Image.new("L", (121, 121), 0); ImageDraw.Draw(q).rectangle([22, 22, 98, 98], outline=255, width=3); q = q.rotate(a, resample=Image.BICUBIC); im.paste(Image.new("RGB", (121, 121), (212, 172, 88)), (gx + 35, cy - 60), q)
        d.ellipse([gx + 84, cy - 12, gx + 108, cy + 12], fill=(212, 172, 88))
d.rectangle([x + 189, y, x + 194, y + 319], fill=(12, 40, 40)); [d.ellipse([x + 170 + k * 34, y + 150, x + 180 + k * 34, y + 172], outline=(236, 206, 120), width=4) for k in range(2)]
x = 768
for i in range(8):
    for j in range(10):
        c = [(40, 128, 140), (236, 228, 206), (28, 84, 120), (210, 160, 74)][(i * 3 + j * 5 + (i ^ j)) % 4]; a, b = x + i * 32, y + j * 32; d.rectangle([a, b, a + 31, b + 31], fill=(224, 218, 200)); d.polygon([(a + 16, b + 2), (a + 29, b + 16), (a + 16, b + 29), (a + 2, b + 16)], fill=c)
# 6: food on the counter 512x160; 7: window of a teahouse 512x160 -> below; flowers and cars
y = top + 576; x = 0; shade(x, y, x + 512, y + 160, (70, 44, 30), (50, 30, 22)); 
for i in range(9): cx = x + 34 + i * 26; d.polygon([(cx - 13, y + 62 + i % 2 * 26), (cx + 13, y + 62 + i % 2 * 26), (cx, y + 38 + i % 2 * 26)], fill=(206, 134, 54)); d.line([cx - 7, y + 58 + i % 2 * 26, cx + 6, y + 58 + i % 2 * 26], fill=(150, 84, 30), width=3)
d.ellipse([x + 270, y + 26, x + 390, y + 116], fill=(40, 40, 44)); d.ellipse([x + 280, y + 30, x + 380, y + 88], fill=(232, 176, 84)); [d.ellipse([a, b, a + 7, b + 4], fill=R.choice([(200, 90, 30), (250, 220, 150), (120, 60, 34)])) for a, b in ((x + R.randint(290, 364), y + R.randint(38, 76)) for _ in range(70))]
for i in range(6): a = x + 402 + i * 17; d.line([a, y + 30, a, y + 128], fill=(190, 194, 200), width=2); [d.rounded_rectangle([a - 6, y + 40 + k * 16, a + 6, y + 53 + k * 16], 3, fill=(126, 62, 34) if k % 2 == 0 else (224, 200, 150)) for k in range(5)]
d.rectangle([x, y + 132, x + 511, y + 159], fill=(120, 80, 48))
x = 512; shade(x, y, x + 512, y + 160, (255, 226, 176), (206, 150, 96)); d.rectangle([x, y + 120, x + 511, y + 159], fill=(96, 60, 42))
for i in range(5): cx = x + 60 + i * 98; d.ellipse([cx - 25, y + 78, cx + 21, y + 122], fill=(245, 245, 240)); d.ellipse([cx - 25, y + 90, cx + 21, y + 110], fill=(30, 70, 150)); d.line([cx + 19, y + 100, cx + 36, y + 84], fill=(245, 245, 240), width=6); d.rectangle([cx - 8, y + 70, cx + 4, y + 80], fill=(30, 70, 150))
for i in range(6): d.ellipse([x + 20 + i * 84, y + 14, x + 76 + i * 84, y + 56], fill=(210, 146, 66)); d.ellipse([x + 34 + i * 84, y + 24, x + 62 + i * 84, y + 46], fill=(176, 108, 44))
frame(x, y, 512, 160, (70, 44, 32), 8)
y += 160; x = 0; shade(x, y, x + 512, y + 160, (214, 236, 226), (150, 190, 170))
for i in range(64):
    cx, cy = x + R.randint(20, 490), y + R.randint(24, 110); c = R.choice([(214, 40, 60), (250, 210, 70), (240, 240, 246), (220, 110, 170), (150, 80, 180)]); d.line([cx, cy, cx, y + 140], fill=(40, 110, 60), width=2); [d.ellipse([cx + a - 6, cy + b - 6, cx + a + 6, cy + b + 6], fill=c) for a, b in ((-5, 0), (5, 0), (0, -5), (0, 5))]; d.ellipse([cx - 3, cy - 3, cx + 3, cy + 3], fill=(250, 230, 120))
for i in range(6): d.polygon([(x + 16 + i * 84, y + 118), (x + 78 + i * 84, y + 118), (x + 68 + i * 84, y + 156), (x + 26 + i * 84, y + 156)], fill=(90, 98, 106))
frame(x, y, 512, 160, (240, 240, 240), 7)
x = 512; shade(x, y, x + 512, y + 160, (120, 196, 234), (52, 120, 176))
for i in range(120): r = R.randint(3, 15); a, b = x + R.randint(10, 500), y + R.randint(60, 156); d.ellipse([a - r, b - r, a + r, b + r], fill=(236, 248, 255), outline=(180, 220, 240))
d.polygon([(x + 110, y + 104), (x + 124, y + 72), (x + 186, y + 66), (x + 220, y + 34), (x + 318, y + 34), (x + 356, y + 68), (x + 408, y + 76), (x + 414, y + 104)], fill=(196, 34, 40)); d.polygon([(x + 200, y + 66), (x + 228, y + 42), (x + 266, y + 42), (x + 266, y + 66)], fill=(200, 230, 244)); d.polygon([(x + 274, y + 66), (x + 274, y + 42), (x + 312, y + 42), (x + 338, y + 66)], fill=(200, 230, 244)); [d.ellipse([a - 20, y + 86, a + 20, y + 126], fill=(24, 26, 30)) for a in (x + 178, x + 350)]
frame(x, y, 512, 160, (240, 246, 250), 7)
im = im.filter(ImageFilter.UnsharpMask(1, 40, 2)); d = ImageDraw.Draw(im)
# stripes of the awnings and squares of plain colour, 64 wide
y = H - 96
for i in range(8): d.rectangle([i * 32, y, i * 32 + 31, y + 95], fill=(238, 232, 218) if i % 2 else (184, 38, 40))
for i in range(8): d.rectangle([256 + i * 32, y, 287 + i * 32, y + 95], fill=(238, 232, 218) if i % 2 else (30, 104, 92))
PLAIN = [(214, 206, 190), (62, 66, 72), (124, 84, 54), (176, 170, 160), (30, 32, 36), (255, 232, 190), (150, 72, 52), (88, 92, 96)]
for i, c in enumerate(PLAIN):
    for a in range(64):
        for b in range(96): k = R.uniform(.94, 1.05); im.putpixel((512 + i * 64 + a, y + b), tuple(min(255, int(v * k)) for v in c))
im.save(HERE / "places.webp", quality=88, method=6)
print((HERE / "places.webp").stat().st_size)
