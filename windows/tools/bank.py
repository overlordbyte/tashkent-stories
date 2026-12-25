"""Draws the bank that can be robbed: assets/bank.webp, the picture of everything in it, and assets/bank.json, what it is built of. python3 tools/bank.py
Both games read the same two files; they are also written to public/city/bank/ when the site stands beside this folder.
A point is [side, up, ahead], metres: side is left as one steps out of the door, ahead is towards the street, so the hall lies behind it with minus. In the file: whole centimetres."""
import json, math
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent; HERE = ROOT / "assets"
S = 2; im = Image.new("RGB", (1024 * S, 1024 * S), (90, 90, 94)); d = ImageDraw.Draw(im); RECT = {}
def face(size, name="Unbounded", w=700):
    f = ImageFont.truetype(str(HERE / f"{name}.ttf"), int(size * S)); f.set_variation_by_axes([w]); return f
def area(name, x, y, w, h, fill): RECT[name] = [x, y, w, h]; box(x, y, x + w, y + h, fill); return x, y
def box(x0, y0, x1, y1, fill=None, line=None, w=1): d.rectangle([x0 * S, y0 * S, x1 * S - 1, y1 * S - 1], fill=fill, outline=line, width=w * S)
def ring(x, y, r, fill=None, line=None, w=1): d.ellipse([(x - r) * S, (y - r) * S, (x + r) * S, (y + r) * S], fill=fill, outline=line, width=w * S)
def text(t, x, y, size, fill, name="Unbounded", w=700, wide=None, anchor="mm"):
    while wide and face(size, name, w).getlength(t) > wide * S: size -= 0.5
    d.text((x * S, y * S), t, font=face(size, name, w), fill=fill, anchor=anchor)
def shade(x, y, w, h, a, b):
    for i in range(h * S): t = i / (h * S); d.line([x * S, y * S + i, (x + w) * S - 1, y * S + i], fill=tuple(int(p + (q - p) * t) for p, q in zip(a, b)))
GREEN, GOLD, CREAM = (16, 74, 62), (232, 190, 92), (244, 238, 222)
x, y = area("sign", 0, 0, 512, 88, GREEN); box(x + 4, y + 4, x + 508, y + 84, None, GOLD, 2); text("YOSTIQ BANK", 256, 36, 46, CREAM, wide=420); text("yostiq ostidan ishonchliroq", 256, 68, 17, GOLD, "GolosText", 600)
def pillow(cx, cy, k, back=None):  # the sign of the bank: a pillow with a coin
    p = [(-46, -30), (0, -23), (46, -30), (39, 0), (46, 30), (0, 23), (-46, 30), (-39, 0)]
    d.polygon([((cx + a * k) * S, (cy + b * k) * S) for a, b in p], fill=(250, 246, 236), outline=GOLD, width=int(3 * k * S)); ring(cx, cy, 15 * k, GOLD, (170, 120, 40), max(1, int(2 * k))); text("S", cx, cy, 17 * k, (120, 80, 20))
x, y = area("badge", 512, 0, 128, 88, GREEN); pillow(576, 44, 1.1)
for i in range(3): x, y = area(f"desk{i}", 640 + i * 128, 0, 128, 44, GREEN); text(["1-KASSA", "2-KASSA", "3-KASSA"][i], x + 64, y + 15, 17, CREAM); text(["tushlikdan keyin", "bir daqiqa (jonli)", "mayda pul yo‘q"][i], x + 64, y + 34, 11.5, GOLD, "GolosText", 600)
x, y = area("board", 640, 44, 256, 44, (14, 16, 20)); text("HOZIR 003", x + 64, y + 22, 17, (255, 96, 60), "Oswald", 600); text("SIZ 417", x + 180, y + 22, 21, (110, 240, 130), "Oswald", 600)
x, y = area("staff", 896, 44, 128, 44, (150, 30, 34)); text("FAQAT XODIMLAR", x + 64, y + 16, 13, (255, 255, 250), "Oswald", 600); text("va juda jasurlar", x + 64, y + 32, 11, (255, 226, 190), "GolosText", 600)
# doors from the street and from inside
def leaves(name, x, glass, wood):
    area(name, x, 96, 144, 256, wood)
    for k in (0, 1):
        a = x + 6 + k * 68; box(a, 104, a + 64, 346, tuple(int(v * 0.8) for v in wood)); shade(a + 6, 112, 52, 176, *glass); box(a + 6, 112, a + 58, 288, None, GOLD, 2); box(a + 6, 298, a + 58, 338, wood, GOLD, 1); box(a + (54 if k == 0 else 4), 206, a + (60 if k == 0 else 10), 252, GOLD)
leaves("door", 0, ((255, 226, 168), (190, 140, 88)), (74, 44, 28)); leaves("way", 144, ((214, 236, 252), (244, 240, 226)), (74, 44, 28))
x, y = area("window", 288, 96, 96, 256, (58, 60, 62)); shade(x + 6, y + 6, 84, 244, (255, 230, 176), (196, 150, 98))
for q in (0, 1): box(x + 14 + q * 40, y + 150, x + 44 + q * 40, y + 244, (150, 106, 70))
for q in (62, 124, 186): box(x + 6, y + q, x + 90, y + q + 4, (58, 60, 62))
box(x + 46, y + 6, x + 50, y + 250, (58, 60, 62))
# posters
def poster(name, x, back, ink, lines, small):
    area(name, x, 96, 176, 256, back); box(x + 6, 102, x + 170, 346, None, ink, 2); pillow(x + 88, 146, 0.8)
    for i, t in enumerate(lines): text(t, x + 88, 200 + i * 30, 23, ink, wide=150)
    for i, t in enumerate(small): text(t, x + 88, 304 + i * 20, 13, ink, "GolosText", 600, 156)
poster("poster0", 384, (24, 92, 78), CREAM, ["OMONAT", "24 %"], ["foizini yostiq", "sanab chiqadi"]); poster("poster1", 560, (232, 190, 92), (60, 34, 14), ["KREDIT", "5 DAQIQADA", ], ["qaytarish esa", "besh yilda"]); poster("poster2", 736, (150, 40, 44), CREAM, ["JIM!", "PUL", "UXLAYAPTI"], ["bank ma’muriyati"])
x, y = area("clock", 912, 96, 112, 112, (226, 220, 204)); ring(x + 56, y + 56, 50, (252, 250, 244), (60, 50, 40), 4)
for i in range(12): a = i * math.pi / 6; ring(x + 56 + 40 * math.sin(a), y + 56 - 40 * math.cos(a), 2.4, (40, 36, 30))
d.line([(x + 56) * S, (y + 56) * S, (x + 56) * S, (y + 26) * S], fill=(30, 28, 24), width=8); d.line([(x + 56) * S, (y + 56) * S, (x + 76) * S, (y + 64) * S], fill=(30, 28, 24), width=10)
x, y = area("atm", 912, 208, 112, 144, (40, 84, 120)); box(x + 16, y + 14, x + 96, y + 66, (150, 214, 236)); text("PUL YO‘Q", x + 56, y + 32, 13, (20, 44, 70)); text("lekin salom bor", x + 56, y + 52, 9.5, (20, 44, 70), "GolosText", 600); box(x + 20, y + 76, x + 60, y + 104, (190, 194, 198)); box(x + 68, y + 78, x + 94, y + 84, (20, 20, 22)); box(x + 20, y + 116, x + 92, y + 126, (20, 20, 22))
# the face of the round door and the wall of little safes
x, y = area("round", 0, 360, 256, 256, (92, 96, 102)); ring(128, 488, 126, (176, 182, 190), (90, 94, 100), 5); ring(128, 488, 98, (150, 156, 166), (110, 114, 122), 4)
for i in range(12): a = i * math.pi / 6; ring(128 + 111 * math.sin(a), 488 + 111 * math.cos(a), 7, (214, 218, 224), (80, 84, 90), 2)
for i in range(5): a = i * math.tau / 5; d.line([128 * S, 488 * S, (128 + 58 * math.sin(a)) * S, (488 + 58 * math.cos(a)) * S], fill=(70, 74, 82), width=9 * S); ring(128 + 58 * math.sin(a), 488 + 58 * math.cos(a), 9, GOLD, (120, 84, 30), 2)
ring(128, 488, 20, (214, 218, 224), (70, 74, 82), 3)
x, y = area("safes", 256, 360, 256, 256, (96, 100, 108))
for i in range(8):
    for j in range(6): a, b = x + i * 32, y + j * 42.67; box(a + 1.5, b + 1.5, a + 30.5, b + 41, (172 - (i * 7 + j * 5) % 4 * 6,) * 2 + (182,), (120, 124, 132), 1); ring(a + 23, b + 21, 2.6, GOLD); box(a + 6, b + 8, a + 18, b + 13, (225, 222, 210))
x, y = area("marble", 512, 360, 256, 256, (226, 218, 202))
import random; R = random.Random(7); lay = Image.new("RGB", (256 * S, 256 * S), (226, 218, 202)); g = ImageDraw.Draw(lay)
for _ in range(26):
    a, b = R.randrange(512), R.randrange(512); c = R.choice([(206, 194, 172), (238, 232, 220), (198, 186, 166)]); pts = [(a, b)]
    for _ in range(9): a += R.randrange(-70, 71); b += R.randrange(12, 60); pts.append((a, b))
    g.line(pts, fill=c, width=R.randrange(2, 9))
im.paste(lay.filter(ImageFilter.GaussianBlur(3.5)), (x * S, y * S))
x, y = area("note", 768, 360, 128, 64, (96, 146, 112)); box(x + 4, y + 4, x + 124, y + 60, (134, 178, 142), (52, 96, 70), 2); ring(x + 64, y + 32, 18, (176, 208, 176), (52, 96, 70), 2); text("100 000", x + 64, y + 32, 11, (30, 66, 46))
x, y = area("band", 896, 360, 128, 64, (134, 178, 142)); box(x + 44, y, x + 84, y + 64, (240, 236, 224)); text("10 mln", x + 64, y + 32, 9, (120, 40, 40), "GolosText", 700)
x, y = area("screen", 768, 424, 128, 96, (18, 40, 52)); text("QOLDIQ", x + 64, y + 22, 13, (150, 230, 220), "Oswald", 500)
for i, w in enumerate((90, 60, 76)): box(x + 18, y + 40 + i * 14, x + 18 + w, y + 47 + i * 14, (70, 170, 160))
COLOURS = dict(white=(244, 240, 230), cream=(224, 212, 188), sand=(196, 176, 142), green=GREEN, pale=(188, 210, 194), gold=(214, 170, 78), wood=(116, 72, 44), dark=(62, 40, 28), black=(28, 28, 32), steel=(158, 164, 172), iron=(96, 100, 108), red=(150, 30, 34), leaf=(54, 112, 56), clay=(158, 88, 58), leather=(92, 48, 34), stone=(168, 162, 150), glass=(166, 200, 206), warm=(255, 240, 210), alarm=(255, 70, 50), orange=(236, 120, 30), blue=(40, 84, 140), carpet=(120, 30, 40))
for i, (n, c) in enumerate(COLOURS.items()): area(n, (i % 16) * 64, 624 + i // 16 * 64, 64, 64, c)
im = im.crop((0, 0, 1024 * S, 768 * S)).resize((1024, 768), Image.LANCZOS); NAMES = list(RECT)

# ---------- what it is built of
LAMPS = [(sx, 4.7, az) for sx in (-6.6, 0, 6.6) for az in (-2.4, -6.6, -10.4, -13.4)] + [(7, 2.9, -17)] + [(sx, 2.9, az) for sx in (4, 10) for az in (-21.8, -25.8)]
def light(p, n):  # how light a corner is: the lamps are worked out once, here
    v = 0.42
    for l in LAMPS:
        q = [l[i] - p[i] for i in range(3)]; r = math.sqrt(sum(a * a for a in q)) or 1; c = sum(a * b for a, b in zip(q, n)) / r
        if (p[2] < -15.2) != (l[2] < -15.2): continue
        v += max(0, c * 0.75 + 0.25) * 3.1 / (3 + r * r)
    v -= 0.16 * max(0, 1 - max(0, p[1]) / 0.5) * (abs(n[1]) < 0.5); return min(1.0, v)
class Part:
    def __init__(s, lit=True): s.l = {"paint": [], "glow": []}; s.lit = lit
    def quad(s, q, pic, glow=False):  # lower left, lower right, upper right, upper left, as one sees it
        u, v = ([q[1][i] - q[0][i] for i in range(3)], [q[3][i] - q[0][i] for i in range(3)]) if q[3] != q[0] else ([q[1][i] - q[0][i] for i in range(3)], [q[2][i] - q[0][i] for i in range(3)])
        n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]; k = math.sqrt(sum(a * a for a in n)) or 1; n = [a / k for a in n]
        s.l["glow" if glow else "paint"] += [round(c * 100) for p in q for c in p] + [NAMES.index(pic)] + [100 if glow or not s.lit else round(100 * light(p, n)) for p in q]
    def wall(s, a, b, y0, y1, pic, step=1.6, glow=False, tile=None):  # upright, seen with a on the left
        w = math.hypot(b[0] - a[0], b[1] - a[1]); n = max(1, round(w / step)); m = max(1, round((y1 - y0) / step)); at = lambda i: (a[0] + (b[0] - a[0]) * i / n, a[1] + (b[1] - a[1]) * i / n)
        for i in range(n):
            for j in range(m): (p, q), (r, t) = at(i), at(i + 1); u, v = y0 + (y1 - y0) * j / m, y0 + (y1 - y0) * (j + 1) / m; s.quad([[p, u, q], [r, u, t], [r, v, t], [p, v, q]], pic, glow)
    def flat(s, x0, z0, x1, z1, y, pic, step=1.6, up=True, glow=False):
        n, m = max(1, round((x1 - x0) / step)), max(1, round((z1 - z0) / step))
        for i in range(n):
            for j in range(m):
                a, b, c, e = x0 + (x1 - x0) * i / n, x0 + (x1 - x0) * (i + 1) / n, z0 + (z1 - z0) * j / m, z0 + (z1 - z0) * (j + 1) / m; p = pic if isinstance(pic, str) else pic[(i + j) % 2]
                s.quad([[a, y, e], [b, y, e], [b, y, c], [a, y, c]] if up else [[a, y, c], [b, y, c], [b, y, e], [a, y, e]], p, glow)
    def cube(s, x0, y0, z0, x1, y1, z1, pic, glow=False, skip="d", top=None, front=None):
        F = dict(f=[[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]], b=[[x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]], r=[[x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1]], l=[[x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]], u=[[x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [x0, y1, z0]], d=[[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]])
        for k, q in F.items():
            if k not in skip: s.quad(q, top if top and k == "u" else front if front and k == "f" else pic, glow)
    def turn(s, x, z, rows, pic, n=14, glow=False):  # rows: [radius, height] from below
        for (r0, y0), (r1, y1) in zip(rows, rows[1:]):
            for i in range(n): a, b = i * math.tau / n, (i + 1) * math.tau / n; P = lambda t, r, y: [x + r * math.sin(t), y, z + r * math.cos(t)]; s.quad([P(a, r0, y0), P(b, r0, y0), P(b, r1, y1), P(a, r1, y1)], pic, glow)
PARTS = {}
# the front in the street
f = PARTS["front"] = Part(False); W = 6.3
f.cube(-W, 0, -0.8, W, 6.5, 0, "cream", skip="db"); f.cube(-W - 0.1, 0, -0.8, W + 0.1, 0.5, 0.1, "stone", skip="db")
for sx in (-5.7, -3.75, -1.8, 1.8, 3.75, 5.7): f.turn(sx, 1.75, [[0.44, 0], [0.44, 0.22], [0.36, 0.3], [0.33, 2.4], [0.28, 4.75], [0.36, 4.86], [0.42, 5.0]], "white", 16); f.cube(sx - 0.44, 5.0, 1.31, sx + 0.44, 5.14, 2.19, "white")
f.cube(-W - 0.15, 5.14, -0.8, W + 0.15, 6.44, 2.2, "cream", skip="b"); f.cube(-W - 0.4, 6.44, -0.8, W + 0.4, 6.62, 2.45, "white", skip="b")
f.quad([[-W - 0.4, 6.62, 2.3], [W + 0.4, 6.62, 2.3], [0, 8.1, 2.3], [0, 8.1, 2.3]], "cream")  # the gable and its roof
f.quad([[W + 0.4, 6.62, 2.45], [W + 0.4, 6.62, -0.8], [0, 8.25, -0.8], [0, 8.25, 2.45]], "green"); f.quad([[-W - 0.4, 6.62, -0.8], [-W - 0.4, 6.62, 2.45], [0, 8.25, 2.45], [0, 8.25, -0.8]], "green")
for a, b in ((-1, 1), (1, -1)): p = [[a * (W + 0.4), 6.62, 2.45], [0, 8.1, 2.45], [0, 8.25, 2.45], [a * (W + 0.4), 6.74, 2.45]]; f.quad(p if a < 0 else [p[1], p[0], p[3], p[2]], "white")
f.quad([[-3.7, 5.2, 2.21], [3.7, 5.2, 2.21], [3.7, 6.4, 2.21], [-3.7, 6.4, 2.21]], "sign", True); f.quad([[-0.7, 6.75, 2.32], [0.7, 6.75, 2.32], [0.7, 7.65, 2.32], [-0.7, 7.65, 2.32]], "badge", True)
f.flat(-W - 0.3, 0, W + 0.3, 2.5, 0.03, "stone", 9); f.flat(-1.2, 0, 1.2, 2.5, 0.036, "carpet", 9)
f.cube(-1.25, 0, 0, 1.25, 3.5, 0.14, "wood", skip="db"); f.quad([[-1.05, 0.04, 0.15], [1.05, 0.04, 0.15], [1.05, 3.3, 0.15], [-1.05, 3.3, 0.15]], "door", True)
for sx in (-4.72, -2.78, 2.78, 4.72): f.cube(sx - 0.68, 0.9, 0, sx + 0.68, 4.3, 0.09, "dark", skip="db"); f.quad([[sx - 0.58, 1.0, 0.1], [sx + 0.58, 1.0, 0.1], [sx + 0.58, 4.2, 0.1], [sx - 0.58, 4.2, 0.1]], "window", True)
for sx in (-1.75, 1.75): f.cube(sx - 0.05, 2.5, 0, sx + 0.05, 2.56, 0.3, "black"); f.turn(sx, 0.3, [[0, 2.5], [0.13, 2.58], [0.15, 2.7], [0.1, 2.84], [0, 2.88]], "warm", 8, True)
# the hall
h = PARTS["hall"] = Part(); H, T = 5.0, 3.2
h.flat(-10, -15, 10, 0, 0, ["marble", "sand"], 1.25); h.flat(-10, -15, 10, 0, H, "white", 2.5, False); h.flat(-1.1, -9.4, 1.1, -0.2, 0.012, "carpet", 1.6)
def room(a, b, y1, low="green", up="cream"): h.wall(a, b, 0, 1.1, low, 1.6); h.wall(a, b, 1.1, 1.18, "gold", 3); h.wall(a, b, 1.18, y1, up, 1.6)
room((-10, 0), (-10, -15), H); room((10, -15), (10, 0), H); room((10, 0), (1.3, 0), H); room((-1.3, 0), (-10, 0), H); h.wall((1.3, 0), (-1.3, 0), 3.4, H, "cream"); room((-10, -15), (5.5, -15), H); room((8.5, -15), (10, -15), H); h.wall((5.5, -15), (8.5, -15), T, H, "cream")
h.quad([[1.3, 0, -0.02], [-1.3, 0, -0.02], [-1.3, 3.4, -0.02], [1.3, 3.4, -0.02]], "way", True); h.cube(-1.5, 3.4, -0.12, 1.5, 3.6, 0, "wood", skip="f")
for sx in (-1.4, 1.4): h.cube(sx - 0.1, 0, -0.12, sx + 0.1, 3.4, 0, "wood", skip="fd")
for sx in (-5.6, 5.6):
    for az in (-3.6, -7.6): h.turn(sx, az, [[0.46, 0], [0.46, 0.3], [0.34, 0.4], [0.32, 4.4], [0.46, 4.6], [0.5, 5.0]], "white", 16)
for sx in (-6.6, 0, 6.6):
    for az in (-2.4, -6.6, -10.4, -13.4): h.cube(sx - 1.0, 4.9, az - 0.32, sx + 1.0, 4.99, az + 0.32, "warm", True, "u")
for az in (-5.2, -9.2): h.cube(-10, 4.75, az - 0.12, 10, 5, az + 0.12, "cream", skip="u")
# the counter with its three windows
h.cube(-10, 0, -11.4, 4.6, 1.05, -10.7, "wood", skip="dl", top="dark"); h.cube(-10, 1.05, -11.5, 4.7, 1.13, -10.55, "marble", skip="l"); h.cube(4.6, 0, -15, 5.0, 2.4, -10.7, "wood", skip="db", top="dark")
for sx in (-10, -5.55, -1.45, 2.65, 4.62): h.cube(sx - 0.04 + 0.04 * (sx == -10), 1.13, -11.05, sx + 0.04, 2.5, -10.97, "gold")
h.cube(-10, 2.5, -11.1, 4.66, 2.95, -10.92, "green", skip="l")
for i, sx in enumerate((-7.6, -3.5, 0.6)): h.quad([[sx - 0.7, 2.5, -10.9], [sx + 0.7, 2.5, -10.9], [sx + 0.7, 2.95, -10.9], [sx - 0.7, 2.95, -10.9]], f"desk{i}", True); h.cube(sx + 0.75, 1.13, -11.45, sx + 1.25, 1.55, -11.38, "black"); h.quad([[sx + 1.23, 1.15, -11.46], [sx + 0.77, 1.15, -11.46], [sx + 0.77, 1.53, -11.46], [sx + 1.23, 1.53, -11.46]], "screen", True); h.cube(sx - 1.2, 1.13, -11.3, sx - 0.95, 1.2, -11.1, "note")
h.quad([[-4.2, 3.4, -14.97], [4.2, 3.4, -14.97], [4.2, 4.75, -14.97], [-4.2, 4.75, -14.97]], "sign", True); h.quad([[-1.4, 3.0, -10.86], [1.4, 3.0, -10.86], [1.4, 3.48, -10.86], [-1.4, 3.48, -10.86]], "board", True)
for i in range(6): h.cube(-9.4 + i * 1.5, 0, -14.9, -8.1 + i * 1.5, 1.9, -14.45, "iron", front="safes")
h.quad([[6.0, 3.3, -14.96], [8.0, 3.3, -14.96], [8.0, 3.99, -14.96], [6.0, 3.99, -14.96]], "staff", True); h.cube(5.0, 0, -10.95, 5.1, 1.0, -10.75, "wood"); h.cube(9.7, 0, -11.0, 10, 1.0, -10.8, "wood"); h.cube(9.62, 0.5, -11.9, 9.7, 0.95, -10.95, "gold")
# where one waits
h.cube(-9.9, 0, -7.4, -9.0, 0.45, -3.6, "leather"); h.cube(-9.95, 0.45, -7.4, -9.7, 0.95, -3.6, "leather"); h.cube(-8.4, 0, -6.2, -7.7, 0.4, -5.0, "dark", top="wood"); h.cube(-8.2, 0.4, -5.9, -7.9, 0.42, -5.6, "blue")
for sx, az in ((-9.3, -1.0), (9.3, -1.0), (9.4, -9.6)): h.turn(sx, az, [[0.22, 0], [0.32, 0.5], [0.3, 0.52], [0.0, 0.5]], "clay", 8); [h.turn(sx + 0.1 * math.sin(k * 2.1), az + 0.1 * math.cos(k * 2.1), [[0.03, 0.5], [0.3, 0.95 + 0.25 * k], [0.0, 1.3 + 0.28 * k]], "leaf", 6) for k in range(3)]
for i, az in enumerate((-3.4, -5.3)): h.cube(9.2, 0, az - 0.45, 10, 2.0, az + 0.45, "blue", skip="dr"); h.quad([[9.19, 0.5, az - 0.42], [9.19, 0.5, az + 0.42], [9.19, 1.75, az + 0.42], [9.19, 1.75, az - 0.42]], "atm", True)
h.cube(6.3, 0.7, -7.6, 8.3, 0.77, -6.8, "wood"); h.cube(6.35, 0, -7.55, 6.42, 0.7, -6.85, "dark"); h.cube(8.18, 0, -7.55, 8.25, 0.7, -6.85, "dark"); h.cube(7.0, 0.77, -7.3, 7.5, 1.15, -7.24, "black"); h.quad([[7.02, 0.8, -7.23], [7.48, 0.8, -7.23], [7.48, 1.13, -7.23], [7.02, 1.13, -7.23]], "screen", True)
for sx in (-5.4, -3.4, -1.5, 1.5, 3.4): h.turn(sx, -8.9, [[0.16, 0], [0.14, 0.05], [0.025, 0.07], [0.025, 0.95], [0.05, 0.97], [0, 1.02]], "gold", 8)
for a, b in ((-5.4, -3.4), (-3.4, -1.5), (1.5, 3.4)): h.cube(a, 0.8, -8.915, b, 0.88, -8.885, "carpet")
for k, (sx, z0) in enumerate(((-9.98, -9.4), (-9.98, -2.6))): h.quad([[sx, 1.5, z0 + 0.7], [sx, 1.5, z0 - 0.7], [sx, 3.5, z0 - 0.7], [sx, 3.5, z0 + 0.7]], f"poster{k}", True)
h.quad([[9.98, 1.5, -8.1], [9.98, 1.5, -6.7], [9.98, 3.5, -6.7], [9.98, 3.5, -8.1]], "poster2", True); h.quad([[0.6, 3.75, -0.03], [-0.6, 3.75, -0.03], [-0.6, 4.95, -0.03], [0.6, 4.95, -0.03]], "clock")
# the way to the vault, and the vault
h.flat(5.5, -19.6, 8.5, -15, 0, ["stone", "iron"], 1.0); h.flat(5.5, -19.6, 8.5, -15, T, "white", 2.5, False); h.wall((5.5, -15), (5.5, -19), 0, T, "stone"); h.wall((8.5, -19), (8.5, -15), 0, T, "stone"); h.cube(6.4, 3.12, -17.3, 7.6, 3.19, -16.9, "warm", True, "u")
h.wall((5.5, -19), (6, -19), 0, T, "steel"); h.wall((8, -19), (8.5, -19), 0, T, "steel"); h.wall((6, -19), (8, -19), 2.5, T, "steel"); h.wall((6, -19), (6, -19.6), 0, 2.5, "iron"); h.wall((8, -19.6), (8, -19), 0, 2.5, "iron"); h.flat(6, -19.6, 8, -19, 2.5, "iron", up=False)
h.flat(1, -28, 13, -19.6, 0, ["iron", "stone"], 1.2); h.flat(1, -28, 13, -19.6, T, "white", 2.4, False); SAFE = dict(step=2.4)
for a, b in (((1, -19.6), (1, -28)), ((13, -28), (13, -19.6)), ((1, -28), (13, -28))): h.wall(a, b, 0, T, "safes", 1.6)
h.wall((13, -19.6), (8, -19.6), 0, T, "steel"); h.wall((6, -19.6), (1, -19.6), 0, T, "steel"); h.wall((8, -19.6), (6, -19.6), 2.5, T, "steel")
for sx in (4, 10):
    for az in (-21.8, -25.8): h.cube(sx - 0.7, 3.1, az - 0.2, sx + 0.7, 3.19, az + 0.2, "warm", True, "u")
def rack(x0, z0, x1, z1):
    for y in (0.12, 1.0, 1.75): h.cube(x0, y - 0.05, z0, x1, y, z1, "steel", skip="")
    for a in (x0, x1 - 0.05):
        for b in (z0, z1 - 0.05): h.cube(a, 0, b, a + 0.05, 2.1, b + 0.05, "iron")
rack(1.05, -27.4, 1.75, -20.4); rack(12.25, -27.4, 12.95, -20.4); rack(2.6, -27.95, 11.4, -27.25)
for i in range(7): h.cube(1.15, 0.12, -27.2 + i * 0.95, 1.65, 0.5, -26.6 + i * 0.95, "wood" if i % 3 else "dark"); h.cube(12.35, 0.12, -27.2 + i * 0.95, 12.85, 0.5, -26.6 + i * 0.95, "dark" if i % 3 else "wood"); h.cube(2.9 + i * 1.2, 1.75, -27.8, 3.6 + i * 1.2, 2.0, -27.4, "green" if i % 2 else "blue")
h.cube(6.0, 0.72, -24.6, 8.0, 0.8, -23.4, "wood"); [h.cube(a, 0, b, a + 0.08, 0.72, b + 0.08, "dark") for a in (6.05, 7.87) for b in (-24.55, -23.53)]; h.cube(6.5, 0.8, -24.2, 7.0, 1.1, -23.8, "steel", front="screen"); h.cube(7.3, 0.8, -24.1, 7.55, 0.86, -23.98, "gold")
# things that move: the round door (it turns round its hinge), the drill, one bundle of money
r = PARTS["door"] = Part(False); r.cube(-2.0, 0, -0.34, 0, 2.5, 0, "steel", skip="d"); r.quad([[-2.0, 0.25, 0.012], [0, 0.25, 0.012], [0, 2.25, 0.012], [-2.0, 2.25, 0.012]], "round")
for y in (0.5, 1.9): r.cube(-0.12, y, 0, 0.08, y + 0.3, 0.1, "iron")
b = PARTS["drill"] = Part(False); b.cube(-0.16, 1.02, 0.42, 0.16, 1.34, 0.95, "orange", skip=""); b.cube(-0.1, 1.08, 0.95, 0.1, 1.28, 1.1, "black", skip=""); b.cube(-0.035, 1.145, 0.0, 0.035, 1.215, 0.42, "steel", skip=""); b.cube(-0.2, 1.34, 0.5, 0.2, 1.4, 0.88, "black", skip="")
for sx in (-0.42, 0.42): b.quad([[sx - 0.035, 0, 1.2], [sx + 0.035, 0, 1.2], [sx * 0.2 + 0.035, 1.05, 0.7], [sx * 0.2 - 0.035, 1.05, 0.7]], "black"); b.quad([[sx + 0.035, 0, 1.16], [sx - 0.035, 0, 1.16], [sx * 0.2 - 0.035, 1.05, 0.66], [sx * 0.2 + 0.035, 1.05, 0.66]], "black")
b.quad([[-0.03, 0, 0.15], [0.03, 0, 0.15], [0.03, 1.05, 0.6], [-0.03, 1.05, 0.6]], "black"); b.quad([[0.03, 0, 0.12], [-0.03, 0, 0.12], [-0.03, 1.05, 0.56], [0.03, 1.05, 0.56]], "black")
m = PARTS["bundle"] = Part(False)
for i in range(2):
    for j in range(3): x0, z0 = -0.17 + i * 0.175, -0.13 + j * 0.092; m.cube(x0, 0, z0, x0 + 0.16, 0.1 + 0.02 * ((i + j) % 2), z0 + 0.082, "band", skip="d", top="band")
# walls and things to walk round: side from, to, ahead from, to, height (0: up to the ceiling)
BOXES = [[-11, 11, 0, 1, 0], [-11, -10, -16, 1, 0], [10, 11, -16, 1, 0], [-11, 5.5, -16, -15, 0], [8.5, 11, -16, -15, 0], [4.5, 5.5, -19.6, -15, 0], [8.5, 9.5, -19.6, -15, 0], [0, 6, -19.6, -19, 0], [8, 14, -19.6, -19, 0], [0, 1, -29, -19, 0], [13, 14, -29, -19, 0], [0, 14, -29, -28, 0],
    [-10, 4.7, -11.5, -10.55, 1.13], [4.6, 5.0, -15, -10.7, 2.4], [-9.4, -0.6, -15, -14.45, 1.9], [-10, -9, -7.4, -3.6, 0.6], [-8.4, -7.7, -6.2, -5, 0.4], [9.2, 10, -5.75, -2.95, 2], [6.3, 8.3, -7.6, -6.8, 0.8], [1, 1.75, -27.4, -20.4, 2.1], [12.25, 13, -27.4, -20.4, 2.1], [2.6, 11.4, -28, -27.25, 2.1], [6, 8, -24.6, -23.4, 0.8]] + [[sx - 0.4, sx + 0.4, az - 0.4, az + 0.4, 0] for sx in (-5.6, 5.6) for az in (-3.6, -7.6)] + [[sx - 0.3, sx + 0.3, az - 0.3, az + 0.3, 0.9] for sx, az in ((-9.3, -1.0), (9.3, -1.0), (9.4, -9.6))]
BUNDLES = [[1.4, 1.0, -21.2 - i * 1.4] for i in range(5)] + [[3.6 + i * 1.4, 1.0, -27.6] for i in range(6)] + [[12.6, 1.0, -26.8 + i * 1.4] for i in range(5)]
out = {"rects": [RECT[n] for n in NAMES], "parts": {k: p.l for k, p in PARTS.items()}, "boxes": BOXES, "bundles": BUNDLES}
for to in (HERE, ROOT.parent / "public/city/bank"):
    if to.parent.exists():
        to.mkdir(exist_ok=True); im.save(to / ("bank.webp" if to == HERE else "bank.webp"), quality=88, method=6); (to / "bank.json").write_text(json.dumps(out, separators=(",", ":")))
print({k: sum(len(l) for l in p.l.values()) // 17 for k, p in PARTS.items()}, (HERE / "bank.json").stat().st_size, (HERE / "bank.webp").stat().st_size)
im.save("/tmp/bank.png")
