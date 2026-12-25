"""Cuts and mixes the small sounds of the game (doors, steps, clothes, clicks, birds) from recordings that are all CC0, with a few worked-out layers.
usage: python3 sounds.py SOURCES OUT   (SOURCES: the folder src beside this one; needs numpy and ffmpeg)
Writes OUT/foley.ogg, all sounds one after another, and OUT/foley.json: name -> list of [start, length] in samples at 48 kHz, one entry for each take."""
import sys, json, subprocess, numpy as np
SRC, OUT = sys.argv[1:3]
SR = 48000
rng = np.random.default_rng(7)

def load(f, a=0.0, b=None, hp=60.0, lp=20000.0):
    x = np.frombuffer(subprocess.run(["ffmpeg", "-v", "error", "-i", f"{SRC}/{f}", "-ac", "1", "-ar", str(SR), "-f", "f32le", "-"], capture_output=True, check=True).stdout, np.float32).astype(float)
    x = band(x, hp, lp)[int(a * SR):None if b is None else int(b * SR)]
    return fade(x / (abs(x).max() + 1e-9))
def band(x, lo, hi):
    n = len(x) + SR // 4; X = np.fft.rfft(x, n); f = np.maximum(np.fft.rfftfreq(n, 1 / SR), 1.0)
    return np.fft.irfft(X / np.sqrt((1 + (lo / f) ** 6) * (1 + (f / hi) ** 6)), n)[:len(x)]
def fade(x, a=0.0015, b=0.02):
    x = x.copy(); n, m = min(int(a * SR), len(x) // 4), min(int(b * SR), len(x) // 3)
    x[:n] *= np.linspace(0, 1, n); x[len(x) - m:] *= np.linspace(1, 0, m) ** 2; return x
def fast(x, r): return np.interp(np.arange(0, len(x) - 1, r), np.arange(len(x)), x)
def mix(seconds, *parts):
    o = np.zeros(int(seconds * SR))
    for at, g, x in parts:
        a = int(at * SR); n = min(len(x), len(o) - a)
        if n > 0: o[a:a + n] += x[:n] * g
    return fade(o)
def noise(seconds, lo, hi, env): n = int(seconds * SR); t = np.arange(n) / SR; x = band(rng.uniform(-1, 1, n), lo, hi); return x / (abs(x).max() + 1e-9) * env(t)
def hit(decay, lo, hi): return noise(decay * 7, lo, hi, lambda t: np.exp(-t / decay) * np.minimum(1, t * 3000))
def ring(f, decay): t = np.arange(int(decay * 7 * SR)) / SR; return np.sin(2 * np.pi * f * t + rng.uniform(0, 6)) * np.exp(-t / decay) * np.minimum(1, t * 3000)
def click(f=3000.0, d=0.004): return mix(d * 11, (0.0, 1.0, hit(d, f * 0.5, f * 1.8)), (0.0, 0.4, ring(f, d * 1.5)))
def loud(x):
    """Loudness of the loudest 50 ms as small speakers give it: only what is above 300 Hz counts"""
    y = band(x, 300, 14000); w = int(0.05 * SR); e = np.convolve(y * y, np.ones(w) / w, "same") if len(y) > w else np.array([np.mean(y * y)]); return np.sqrt(e.max())
def level(x, to=0.16, peak=0.95):
    x = x * (to / (loud(x) + 1e-9)); m = abs(x).max()
    return np.tanh(x / m * 1.4) / np.tanh(1.4) * peak if m > peak else x

bank = {}
def put(name, *takes, to=0.16): bank[name] = [level(np.asarray(t), to) for t in takes]

# ---------- the door
CAR = "carpack/"
opened, shut = load(CAR + "Car_Door_Open.ogg", 0.02, 0.30, 70), load(CAR + "Car_Door_Close.ogg", 0.055, 0.40, 45)
hood = load(CAR + "Car_Hood_Open.ogg", 0.0, 0.2, 200)
squeaks = [load(f"mech/squeakyclick{i}.wav", 0, 0.25, 250) for i in (1, 2)]
put("handle", *[mix(0.16, (0.0, 0.5, fast(load(f"clicks10/{n}.ogg", a, a + 0.06, 250), 0.72)), (0.035, 0.35, hit(0.006, 350, 1800)), (0.0, 0.18, noise(0.07, 700, 3500, lambda t: np.sin(np.pi * np.minimum(t / 0.07, 1)) ** 2))) for n, a in (("click.4", 0.05), ("click.7", 0.055), ("click.3", 0.06))], to=0.10)
# the latch jumps off its striker, the seal lets go of the frame
put("open", *[mix(0.42, (0.0, 0.9, fast(opened, r)), (0.0, 0.5, click(2300 * r)), (0.012, 0.45, hit(0.012, 300, 1600)), (0.02, 0.22, noise(0.22, 250, 1500, lambda t: np.exp(-t / 0.06)))) for r in (1.0, 0.94, 1.07)], to=0.13)
# the strap stops it
put("stop", *[mix(0.2, (0.0, 0.6, hit(0.014, 180, 900)), (0.0, 0.3, ring(410 * r, 0.018)), (0.03, 0.2, hit(0.008, 300, 1200))) for r in (1.0, 1.1)], to=0.06)
# the body booms, the latch goes over its two teeth, the window rattles in its rubber
def slam(r, hard): return mix(0.6, (0.0, 1.0, fast(shut, r)), (0.0, 0.5, sum(ring(f * r, d)[:4000] * a for f, d, a in ((176, .05, .9), (395, .03, .45), (640, .022, .3)))), (0.002, 0.45, click(2600 * r, 0.003)), (0.021, 0.4 + 0.2 * hard, click(1900 * r, 0.004)), (0.0, 0.55, hit(0.022, 250, 1500)), (0.05, 0.10 * hard, noise(0.18, 900, 3800, lambda t: np.exp(-t / 0.05) * (0.6 + 0.4 * np.sin(2 * np.pi * 37 * t)))))
put("shut", slam(1.0, 0.6), slam(0.95, 0.9), slam(1.05, 0.7), to=0.21)
# air of buses and lorries
put("air", *[mix(0.75, (0.0, 1.0, noise(0.7, 1200, 9000, lambda t: np.minimum(t * 60, 1) * np.exp(-t / d))), (0.0, 0.5, hit(0.01, 300, 2000))) for d in (0.16, 0.21)], to=0.12)

# ---------- in the cabin
keys = load("various/pickup_keys.wav", 0.01, 0.25, 500)
rows = [load(f"clicks87/click{n}.wav", 0, 0.12, 300) for n in (12, 24, 41)]
def zipper(long): return noise(long, 900, 6500, lambda t: np.sin(np.pi * np.minimum(t / long, 1)) ** 0.7 * (0.55 + 0.45 * np.sign(np.sin(2 * np.pi * (52 + 30 * t) * t)) * 0.6))
put("belt", *[mix(0.75, (0.0, 0.32, zipper(0.42)), (0.47, 0.9, click(2100 * r, 0.004)), (0.482, 0.6, fast(load("metalwood/lock_open_01.ogg", 0.045, 0.12, 400), r)), (0.484, 0.35, ring(1450 * r, 0.012))) for r in (1.0, 1.08)], to=0.10)
put("unbelt", *[mix(0.45, (0.0, 0.8, click(1800 * r, 0.004)), (0.012, 0.4, hit(0.008, 500, 3000)), (0.06, 0.22, zipper(0.3)), (0.36, 0.25, hit(0.007, 400, 2500))) for r in (1.0, 1.07)], to=0.09)
put("key", mix(0.3, (0.0, 0.35, keys), (0.1, 0.7, click(2400)), (0.16, 0.6, click(1700, 0.005))), to=0.08)
brake = load(CAR + "Car_Parking_Brake.ogg", 0.02, 0.24, 150)
put("brake", brake, fast(brake, 1.06), to=0.11)
put("unbrake", *[mix(0.2, (0.0, 0.8, click(1500 * r, 0.005)), (0.05, 0.7, hit(0.016, 250, 1500)), (0.052, 0.3, ring(520 * r, 0.014))) for r in (1.0, 1.08)], to=0.09)
# the lever and the drive train taking up the load
put("gear", *[mix(0.22, (0.0, 0.45, click(1700 * r, 0.004)), (0.03, 0.7, hit(0.012, 220, 1300)), (0.031, 0.35, ring(330 * r, 0.02)), (0.055, 0.22, click(2300 * r, 0.003))) for r in (1.0, 0.93, 1.08)], to=0.075)
put("tick", mix(0.06, (0.0, 0.8, click(2700, 0.003)), (0.0, 0.3, ring(1250, 0.006))), to=0.06)
put("tock", mix(0.06, (0.0, 0.8, click(2100, 0.003)), (0.0, 0.3, ring(980, 0.006))), to=0.05)

# ---------- clothes and steps
F = "fabric/rustling.ogg"
put("cloth", *[load(F, a, b, 250, 9000) for a, b in ((5.72, 5.92), (8.35, 8.55), (8.80, 9.03), (11.64, 11.84), (17.42, 17.68), (19.18, 19.44))], to=0.06)
put("clothes", *[load(F, a, b, 250, 9000) for a, b in ((16.62, 17.12), (20.34, 20.70), (10.38, 10.92), (25.22, 25.90))], to=0.09)
stone = [load(f"fant/Fantozzi-Stone{s}{i}.ogg", 0, 0.32, 90) for i in (1, 2, 3) for s in "LR"]
sand = [load(f"fant/Fantozzi-Sand{s}{i}.ogg", 0, 0.32, 90) for i in (1, 2, 3) for s in "LR"]
leaves = [load(f"steps/leaves0{i}.ogg", 0, None, 300) for i in (1, 2)]
def heel(f): return mix(0.12, (0.0, 0.9, hit(0.014, 60, 700)), (0.0, 0.7, ring(f, 0.016)))
# rubber soles: the hard top of the recordings of leather shoes is taken off
put("asphalt", *[mix(0.34, (0.0, 0.75, band(x, 90, 3600)), (0.0, 0.8, heel(150 + 9 * i)), (0.07, 0.16, noise(0.09, 1200, 5200, lambda t: np.sin(np.pi * np.minimum(t / 0.09, 1))))) for i, x in enumerate(stone)], to=0.10)
put("paving", *[mix(0.34, (0.0, 1.0, band(x, 90, 6500)), (0.0, 0.55, heel(190 + 11 * i))) for i, x in enumerate(stone)], to=0.10)
put("grass", *[mix(0.40, (0.0, 0.8, band(x, 200, 6000)), (0.01, 0.35, leaves[i % 2]), (0.0, 0.55, heel(95 + 4 * i))) for i, x in enumerate(sand)], to=0.085)
put("land", *[mix(0.45, (0.0, 1.0, heel(110 + 14 * i)), (0.0, 0.7, band(stone[i], 90, 4200)), (0.028, 0.65, band(stone[i + 2], 90, 4200)), (0.03, 0.4, load(F, a, b, 250, 8000))) for i, (a, b) in enumerate(((5.72, 5.92), (17.42, 17.68)))], to=0.15)
put("scuff", *[mix(0.34, (0.0, 0.8, band(fast(x, 0.82), 250, 5200)), (0.05, 0.3, noise(0.2, 700, 4200, lambda t: np.sin(np.pi * np.minimum(t / 0.2, 1)) ** 2))) for x in sand[:3]], to=0.07)

# ---------- things around
sheets = [load(f"metalwood/metal_sheet_0{i}.ogg", 0, 0.4, 150) for i in (1, 2, 3, 6)]
def shutter():
    n, o = int(1.7 * SR), np.zeros(int(1.9 * SR)); t = np.arange(n) / SR
    o[:n] += (0.10 * np.sign(np.sin(2 * np.pi * 96 * t)) + 0.16 * np.sin(2 * np.pi * 384 * t) + 0.12 * np.sin(2 * np.pi * 590 * t)) * np.minimum(1, np.minimum(t * 12, (1.7 - t) * 9)) # motor
    for k in range(26): x = fast(sheets[k % 4], rng.uniform(0.8, 1.25)) * rng.uniform(0.14, 0.3); a = int((0.08 + k * 0.061 + rng.uniform(-.008, .008)) * SR); m = min(len(x), len(o) - a); o[a:a + m] += x[:m]
    x = load("metalwood/metal_slam_01.ogg", 0.04, 0.4, 90); a = int(1.62 * SR); m = min(len(x), len(o) - a); o[a:a + m] += x[:m] * 0.7
    return fade(band(o, 90, 9000), 0.02, 0.05)
put("shutter", shutter(), to=0.14)
put("menu", mix(0.06, (0.0, 0.7, click(1900, 0.004)), (0.0, 0.4, ring(720, 0.008))), to=0.05)
B = "birds/birds-isaiah658_0.ogg"
put("bird", *[load(B, a, b, 1200) for a, b in ((1.42, 1.92), (2.08, 2.38), (3.68, 4.80), (6.05, 6.63), (8.25, 9.65), (11.43, 11.84), (14.89, 15.21), (16.26, 16.71), (19.08, 20.26), (21.55, 21.99), (24.76, 25.22), (25.34, 26.76), (26.93, 27.32), (28.69, 29.09))], to=0.07)
put("crickets", fade(load("crickets/crickets_1.mp3", 0.35, 10.9, 1500), 0.3, 0.3), to=0.05)

out, index, at = [], {}, 0
for name, takes in bank.items():
    index[name] = []
    for t in takes: index[name].append([at, len(t)]); pad = np.zeros(960); out += [t, pad]; at += len(t) + 960
x = np.concatenate(out).astype(np.float32)
subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(SR), "-ac", "1", "-i", "-", "-map_metadata", "-1", "-fflags", "+bitexact", "-c:a", "libvorbis", "-q:a", "4", f"{OUT}/foley.ogg"], input=x.tobytes(), check=True)
json.dump(index, open(f"{OUT}/foley.json", "w"), separators=(",", ":"))
print(f"{len(bank)} sounds, {sum(map(len, bank.values()))} takes, {len(x) / SR:.1f} s")
def share(x, lo): X = abs(np.fft.rfft(x)) ** 2; return X[np.fft.rfftfreq(len(x), 1 / SR) >= lo].sum() / X.sum() * 100
for n, ts in bank.items(): print(f"{n:9} {len(ts):2} takes  {min(map(len, ts)) / SR:.2f}-{max(map(len, ts)) / SR:.2f} s  peak {max(abs(t).max() for t in ts):.2f}  loud {min(map(loud, ts)):.3f}-{max(map(loud, ts)):.3f}  above 300 Hz {min(share(t, 300) for t in ts):.0f}-{max(share(t, 300) for t in ts):.0f} %")
