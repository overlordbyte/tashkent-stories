"""Instruments and mixing desk for the songs of "Doʻppi FM". Everything is played by code; plucked strings, drums and jingles start from the
CC0 recordings of the Versilian Community Sample Library (folder given by VCSL)."""
import os, re, glob, functools
import numpy as np, soundfile as sf
from scipy.signal import sosfilt, butter, fftconvolve, lfilter
SR = 44100
SMP = os.environ.get('VCSL', os.path.expanduser('~/w/smp'))
NAMES = {n: i for i, n in enumerate(['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'])}
rng = np.random.default_rng(7)
hz = lambda m: 440.0 * 2 ** ((m - 69) / 12)
def filt(x, kind, f, order=2): return sosfilt(butter(order, np.clip(f, 20, 20000) if np.isscalar(f) else f, kind, fs=SR, output='sos'), x, axis=0)
def peak(x, f, q, db):
    A, w = 10 ** (db / 40), 2 * np.pi * f / SR; a = np.sin(w) / (2 * q); c = np.cos(w)
    return lfilter(np.array([1 + a * A, -2 * c, 1 - a * A]) / (1 + a / A), np.array([1 + a / A, -2 * c, 1 - a / A]) / (1 + a / A), x, axis=0)
def fade(x, a=0.002, r=0.01):
    n, m = min(int(a * SR), len(x)), min(int(r * SR), len(x)); x = x.copy()
    if n: x[:n] *= np.linspace(0, 1, n)
    if m: x[-m:] *= np.linspace(1, 0, m)
    return x

@functools.lru_cache(None)
def wav(name):
    x, sr = sf.read(f'{SMP}/{name}.wav'); x = x.mean(1) if x.ndim > 1 else x
    x = x[max(0, int(np.argmax(np.abs(x) > np.abs(x).max() * 0.06)) - int(sr * 0.001)):]
    if sr != SR: x = np.interp(np.arange(0, len(x) - 1, sr / SR), np.arange(len(x)), x)
    return x / np.abs(x).max()
def bend(x, r): return np.interp(np.arange(0, len(x) - 1, r), np.arange(len(x)), x)

@functools.lru_cache(None)
def table(pattern):
    """sounding midi number -> file, for one set of pitched recordings (names stand an octave low)"""
    out = {}
    for f in glob.glob(SMP + '/*.wav'):
        b = os.path.basename(f)[:-4]
        if re.search(pattern, b):
            m = re.search(r'_([A-G]#?)(\d)(_|$)', b); out[NAMES[m[1]] + 12 * (int(m[2]) + 2)] = b
    return out
@functools.lru_cache(None)
def note(pattern, midi, sec):
    t = table(pattern); k = min(t, key=lambda q: abs(q - midi) + (0.1 if q > midi else 0))
    x = bend(wav(t[k])[:int(SR * (sec + 0.3) * 2 ** ((midi - k) / 12)) + 9], 2 ** ((midi - k) / 12))[:int(sec * SR)]
    return x / (np.sqrt(np.mean(x[:int(0.3 * SR)] ** 2)) + 1e-9) * 0.16

# ---------- plucked strings
@functools.lru_cache(None)
def silk(midi, layer, sec=1.6):
    """one string of a dutor"""
    x = note(f'Strumstick_Finger_.*_vl{layer}_', midi, sec); x = filt(filt(x, 'high', 100), 'low', 5200 + 1500 * layer)
    return fade(peak(x, 620, 1.0, 3.5) * np.exp(-np.arange(len(x)) / SR * 1.3), 0.0005, 0.08)
@functools.lru_cache(None)
def tap(n):
    r = np.random.default_rng(n); x = r.normal(size=int(0.05 * SR)) * np.exp(-np.arange(int(0.05 * SR)) / SR * 130)
    return peak(filt(x, 'band', [260, 2600]), 520, 2, 8) * 0.05
@functools.lru_cache(None)
def steel(midi, var=0):
    """a pair of steel strings on a skin, as on the rubob"""
    r = np.random.default_rng(midi * 17 + var); out = 0
    for cents in (-3.5, 3.0):
        f = hz(midi + cents / 100); os_ = 2; n = int(SR * os_ / f - 0.5); sec = 1.5
        e = r.uniform(-1, 1, n); e = np.convolve(np.r_[e, e[:8]], np.ones(5) / 5, 'same')[:n]; e -= np.roll(e, int(n * 0.13)); e -= e.mean()
        g = 0.5 ** (1 / (f * 0.34)); per = [e]
        for _ in range(int(sec * f) + 2): a = per[-1]; per.append(g * (0.74 * a + 0.26 * np.roll(a, 1)))   # each turn of the string loses its highs
        y = np.concatenate(per); out = out + np.interp(np.arange(int(sec * SR)) * os_ * (n + 0.26) * f / (SR * os_), np.arange(len(y)), y)
    x = filt(out, 'high', 150); x = peak(peak(peak(x, 380, 1.5, 5), 900, 1.4, 4), 2600, 1.2, 4)
    k = r.normal(size=len(x)) * np.exp(-np.arange(len(x)) / SR * 300); x = x / np.sqrt(np.mean(x[:int(.25 * SR)] ** 2)) * 0.15 + filt(k, 'band', [900, 5000]) * 0.06
    return fade(filt(x, 'low', 8500), 0.0004, 0.05)
def chang(midi, sec=2.2): return fade(filt(note('BowedPsaltery_.*_Pluck', midi, sec), 'high', 180), 0.0005, 0.2) * 0.8

# ---------- singing instruments: one line, sliding from note to note
FORM = {  # frequency -> loudness of the overtones there
    'surnay': ([200, 500, 900, 1300, 2000, 3000, 4200, 6000, 9000, 14000], [-20, -9, -1, 0, -3, -2, -9, -19, -32, -55]),
    'nay': ([200, 400, 700, 1100, 1800, 2600, 4000, 6500, 12000], [0, 0, -2, -8, -17, -24, -34, -48, -70]),
    'gijjak': ([150, 290, 460, 700, 1100, 1700, 2500, 3400, 5000, 8000, 14000], [-9, -1, 0, -6, -3, -9, -7, -13, -21, -34, -60]),
    'karnay': ([60, 130, 260, 420, 700, 1100, 1800, 3000, 6000], [-6, -2, 0, -1, -4, -9, -17, -30, -60])}
HOW = {  # slide s, vibrato Hz, depth in half tones, attack, release, noise, number of overtones
    'surnay': (0.030, 6.1, 0.34, 0.018, 0.05, 0.010, 26), 'nay': (0.042, 5.0, 0.26, 0.055, 0.09, 0.045, 12),
    'gijjak': (0.050, 5.6, 0.30, 0.060, 0.12, 0.022, 30), 'karnay': (0.075, 4.6, 0.10, 0.060, 0.16, 0.012, 24)}
CR = 441  # control steps a second
def sing(kind, notes, total):
    """notes: (start s, length s, midi, loudness 0..1). Returns one long line."""
    slide, vf, vd, att, rel, breath, nh = HOW[kind]; n = int(total * CR) + 2; t = np.arange(n) / CR
    pit, amp, vib = np.full(n, np.nan), np.zeros(n), np.zeros(n); last = None
    for i, (a, d, m, v) in enumerate(notes):
        nxt = notes[i + 1][0] if i + 1 < len(notes) else 1e9; joined = nxt - (a + d) < 0.03; from_ = last is not None and a - last[0] < 0.05
        i0, i1 = int(a * CR), min(n, int((a + d) * CR)); L = i1 - i0
        if L < 2: continue
        p = np.full(L, float(m)); g = int(0.055 * CR)
        if d > 0.30 and from_ and last[1] != m and L > 3 * g: p[:g] = m + (2 if last[1] > m else -1)               # a quick neighbour before a long note
        elif not from_ and kind != 'karnay': k = min(L, int(0.07 * CR)); p[:k] = m - (0.9 if kind != 'nay' else 0.5) * np.linspace(1, 0, k) ** 1.5
        elif kind == 'karnay': k = min(L, int(0.16 * CR)); p[:k] = m - 1.6 * np.linspace(1, 0, k) ** 2
        if d > 0.55 and not joined and kind != 'karnay': q = int(0.12 * CR); p[-q:] -= 0.45 * np.linspace(0, 1, q) ** 2     # lets go downwards
        pit[i0:i1] = p; u = np.arange(L) / CR; vib[i0:i1] = np.clip((u - 0.16) / 0.35, 0, 1)
        e = v * (0.90 + 0.10 * np.sin(np.pi * np.clip(u / d, 0, 1))); 
        if from_: e *= 1 - 0.30 * np.exp(-u / 0.020)       # tongue
        else: e *= 1 - np.exp(-u / (att / 2.2))
        amp[i0:i1] = e
        if not joined: q = min(int(rel * CR), n - i1); amp[i1:i1 + q] = e[-1] * np.linspace(1, 0, q) ** 1.6; pit[i1:i1 + q] = p[-1]; vib[i1:i1 + q] = vib[i1 - 1]
        last = (a + d, m)
    ok = np.where(~np.isnan(pit))[0]; pit = np.interp(np.arange(n), ok, pit[ok])
    k = max(1, int(slide * CR)); w = np.hanning(k + 2)[1:-1]; pit = np.convolve(np.pad(pit, k, 'edge'), w / w.sum(), 'same')[k:-k]
    wob = np.convolve(rng.normal(size=n), np.ones(60) / 60, 'same') * 0.25
    pit = pit + vib * vd * np.sin(2 * np.pi * np.cumsum(vf * (1 + 0.06 * wob)) / CR) + wob * 0.10; amp = amp * (1 + vib * 0.10 * np.sin(2 * np.pi * vf * t + 1) + wob * 0.12)
    N = int(total * SR); x = np.zeros(N); s = np.arange(N) / SR; f = np.interp(s, t, hz(pit)); A = np.interp(s, t, np.convolve(amp, np.ones(5) / 5, 'same'))
    ph = 2 * np.pi * np.cumsum(f) / SR; fx, db = FORM[kind]; lf = np.log(np.array(fx, float)); on = A > 1e-4; fo, Ao, po = f[on], A[on], ph[on]; y = np.zeros(on.sum()); lo = np.log(fo)
    dark = 26 if kind == 'karnay' else 9        # softer is duller
    for h in range(1, nh + 1):
        ff = lo + np.log(h); a = 10 ** (np.interp(ff, lf, db) / 20) * (fo * h < 17000); tilt = np.clip(1 - Ao, 0, 1) * dark * np.clip((ff - np.log(500)) / 2.2, 0, 1.5)
        y += np.sin(h * po + h * h * 0.7) * a * 10 ** (-tilt / 20)
    nz = rng.normal(size=N)[on]
    air = filt(nz, 'band', [1400, 7000] if kind != 'nay' else [600, 3600]); y = y * 0.12 + air * breath * (1 + 0.5 * np.sin(po))
    x[on] = y * Ao; return x * {'surnay': 0.85, 'nay': 1.7, 'gijjak': 1.0, 'karnay': 1.25}[kind]

@functools.lru_cache(None)
def reed(midi, sec):
    """garmon: two free reeds a little apart, and one an octave above"""
    n = int(sec * SR); P = 'Special20_Vib_'; out = np.zeros(n)
    for m, c, g in ((midi, -5, 0.7), (midi, 6, 0.7), (midi + 12 if midi < 82 else midi, 1, 0.35)):
        t = table(P); k = min(t, key=lambda q: abs(q - m)); r = 2 ** ((m - k + c / 100) / 12); y = bend(wav(t[k]), r)[int(0.02 * SR):]; y = y[:n]; out[:len(y)] += y / np.sqrt(np.mean(y[2000:20000] ** 2) + 1e-9) * g * 0.10
    return filt(filt(out, 'low', 6500), 'high', 160)

# ---------- drums
def lay(*parts):
    n = max(len(p) + int(d * SR) for p, d, _ in parts); o = np.zeros(n)
    for p, d, g in parts: i = int(d * SR); o[i:i + len(p)] += p * g
    return o
def cut(x, sec): return fade(x[:int(sec * SR)], 0, sec * 0.5)
@functools.lru_cache(None)
def doira(kind, v=0):
    j = lambda f, s, r=1.0: cut(filt(bend(wav(f), r), 'high', 3200), s)
    if kind == 'D': return lay((cut(bend(wav(f'HDrumL_Hit_v3_rr{v % 2 + 1}_Sum'), 1.04), 0.55), 0, 0.80), (cut(filt(bend(wav(f'Darbuka_1_hit_vl2_rr{v % 2 + 1}'), 0.80), 'low', 1800), 0.4), 0, 0.42), (j('Tamb1_Hit_v2_rr1_Mid', 0.22), 0.004, 0.10))
    if kind == 'k': return lay((cut(bend(wav(f'Darbuka_2_hit_vl2_rr{v % 2 + 1}'), 1.12), 0.18), 0, 0.62), (cut(bend(wav(f'HDrumS_HitMuted_v3_rr{v % 2 + 1}_Sum'), 1.25), 0.2), 0, 0.35), (j('Tamb2_Hit_v2_rr2_Mid' if v % 2 else 'Tamb1_Hit_v2_rr1_Mid', 0.20, 1.03), 0.003, 0.26))
    return lay((cut(bend(wav(f'Darbuka_3_hit_vl{1 + v % 2}_rr{v % 2 + 1}'), 1.05), 0.10), 0, 0.42), (j('Tamb1_Hit_v1_rr1_Mid', 0.12, 1.06), 0.002, 0.18))
@functools.lru_cache(None)
def kick(f1=47, d=0.32, click=0.35):
    t = np.arange(int(d * 1.6 * SR)) / SR; p = 2 * np.pi * np.cumsum(f1 + 150 * np.exp(-t / 0.018) + 30 * np.exp(-t / 0.07)) / SR
    return fade(np.tanh(np.sin(p) * np.exp(-t / d * 2.2) * 1.8) * 0.8 + filt(np.random.default_rng(1).normal(size=len(t)) * np.exp(-t * 420), 'high', 1500) * click * 0.5, 0.0005, 0.05)
@functools.lru_cache(None)
def clap(v=0): return lay(*[(cut(wav(f'Clap_rr{(v + i) % 6 + 1}'), 0.22), i * 0.007, 0.34) for i in range(3)])
@functools.lru_cache(None)
def snare(v=0):
    t = np.arange(int(0.2 * SR)) / SR; r = np.random.default_rng(3 + v); return filt(r.normal(size=len(t)) * np.exp(-t * 26), 'high', 1300) * 0.28 + np.sin(2 * np.pi * (185 * t + 1.2 * (1 - np.exp(-t * 60)))) * np.exp(-t * 28) * 0.5
@functools.lru_cache(None)
def hat(d=0.04, v=0): r = np.random.default_rng(40 + v); t = np.arange(int(d * 5 * SR)) / SR; return filt(r.normal(size=len(t)) * np.exp(-t / d), 'high', 7200, 4) * 0.30
@functools.lru_cache(None)
def shaker(v=0): return cut(filt(wav(f'Mid_ShakerHighFaster_Up_rr{v % 2 + 1}'), 'high', 2500), 0.12) * 0.5

# ---------- electronics
def bass(notes, total, grit=1.8, glide=0.03, cutoff=900):
    """one line of deep bass; saturated, so that small loudspeakers show it too. notes: (start, length, midi, loudness)"""
    N = int(total * SR); f, A = np.zeros(N), np.zeros(N); lastf = None
    for a, d, m, v in notes:
        i, j = int(a * SR), min(N, int((a + d) * SR)); L = j - i
        if L < 50: continue
        t = np.arange(L) / SR; tgt = hz(m); s = lastf if lastf else tgt; f[i:j] = tgt * (s / tgt) ** np.exp(-t / glide); A[i:j] = v * np.clip(t / 0.004, 0, 1) * np.clip((d - t) / 0.02, 0, 1) * (0.55 + 0.45 * np.exp(-t / 0.35)); lastf = tgt
    ph = 2 * np.pi * np.cumsum(f) / SR; y = np.sin(ph) + 0.28 * np.sin(2 * ph) + 0.10 * np.sin(3 * ph)
    return filt(np.tanh(y * A * grit) / np.tanh(grit), 'low', cutoff) * 0.5
def pad(chords, total, bright=1100, voices=5, width=0.10, seed=3):
    """chords: (start, length, [midi], loudness)"""
    N = int(total * SR); out = np.zeros((N, 2)); r = np.random.default_rng(seed)
    for a, d, ms, v in chords:
        i = int(a * SR); L = min(N - i, int((d + 0.5) * SR))
        if L <= 0: continue
        t = np.arange(L) / SR; e = np.clip(t / 0.25, 0, 1) * np.clip((d + 0.5 - t) / 0.6, 0, 1) * v
        for m in ms:
            for q in range(voices): p = (hz(m + (q - voices // 2) * width / 2) * t + r.random()) % 1; s = (2 * p - 1) * e; w = 0.5 + 0.42 * np.sin(q * 2.4); out[i:i + L, 0] += s * (1 - w); out[i:i + L, 1] += s * w
    return filt(filt(out, 'low', bright), 'high', 170) * 0.055
@functools.lru_cache(None)
def keys(midi, sec=2.0):
    """soft electric piano"""
    t = np.arange(int(sec * SR)) / SR; f = hz(midi); m = 1.3 * np.exp(-t * 2.2) * np.sin(2 * np.pi * f * t); b = 0.35 * np.exp(-t * 14) * np.sin(2 * np.pi * 14 * f * t)
    return fade(np.sin(2 * np.pi * f * t + m + b) * np.exp(-t * 1.7) * 0.16, 0.003, 0.2)
@functools.lru_cache(None)
def stab(midi, sec=0.35, bright=3000):
    t = np.arange(int(sec * SR)) / SR; s = sum(2 * ((hz(midi + c) * t + c * 3) % 1) - 1 for c in (-0.08, 0.0, 0.08)); return fade(filt(s, 'low', bright) * np.exp(-t * 9) * 0.07, 0.002, 0.05)

# ---------- desk
@functools.lru_cache(None)
def room(sec, bright):
    r = np.random.default_rng(11); n = int(sec * 1.4 * SR); t = np.arange(n) / SR; x = r.normal(size=(n, 2)) * np.exp(-6.9 * t / sec)[:, None]; x *= np.clip(t / 0.012, 0, 1)[:, None]
    x = filt(filt(x, 'low', bright), 'high', 220); return x / np.sqrt((x ** 2).sum(0))
class Desk:
    def __init__(s, total): s.total, s.N, s.t = total, int(total * SR), {}; s.kicks = []
    def track(s, name): return s.t.setdefault(name, np.zeros((s.N, 2)))
    def hit(s, name, at, x, g=1.0, pan=0.0):
        i = int(round(at * SR)); b = s.track(name)
        if i < 0 or i >= s.N: return
        x = x[:s.N - i]; b[i:i + len(x), 0] += x * g * np.cos((pan + 1) * np.pi / 4) * 1.414; b[i:i + len(x), 1] += x * g * np.sin((pan + 1) * np.pi / 4) * 1.414
    def line(s, name, x, pan=0.0):
        b = s.track(name); x = x[:s.N]
        if x.ndim == 2: b[:len(x)] += x
        else: b[:len(x), 0] += x * np.cos((pan + 1) * np.pi / 4) * 1.414; b[:len(x), 1] += x * np.sin((pan + 1) * np.pi / 4) * 1.414
    def duck(s, depth, rel=0.16):
        e = np.ones(s.N); t = np.arange(int(rel * 2.5 * SR)) / SR; c = 1 - depth * np.exp(-(t / rel) ** 2 * 2)
        for k in s.kicks: i = int(k * SR); L = min(len(c), s.N - i); e[i:i + L] = np.minimum(e[i:i + L], c[:L])
        return e[:, None]
    def mix(s, sets, verb=(1.7, 6000), echo=None):
        """sets: track -> dict(db level by loudness, verb, echo, duck, low, high). A track's level is measured where it plays, so numbers are comparable"""
        dry, wet, ech = np.zeros((s.N, 2)), np.zeros((s.N, 2)), np.zeros((s.N, 2)); rep = {}
        for k, x in s.t.items():
            q = sets[k]
            if q.get('high'): x = filt(x, 'high', q['high'])
            if q.get('low'): x = filt(x, 'low', q['low'])
            w = SR // 5; e = (x[:len(x) // w * w] ** 2).reshape(-1, w * 2).mean(1); act = e[e > e.max() * 0.02]; x = x * 10 ** (q['db'] / 20) / np.sqrt(act.mean() + 1e-12); rep[k] = act.size * 0.2
            if q.get('duck'): x = x * s.duck(q['duck'])
            dry += x; wet += x * q.get('verb', 0); ech += x * q.get('echo', 0)
        if echo:
            d = int(echo * SR); o = np.zeros_like(ech); y = filt(filt(ech, 'high', 350), 'low', 3800)
            for i in range(1, 6): 
                z = y if i % 2 else y[:, ::-1]; o[d * i:] += z[:s.N - d * i] * 0.52 ** (i - 1)
            dry += o * 0.5; wet += o * 0.2
        h = room(*verb); r = np.stack([fftconvolve(wet[:, c], h[:, c])[:s.N] for c in (0, 1)], 1); return filt(dry + r, 'high', 32), rep
def master(x, end=3.0):
    """gentle glue, then a limiter that looks ahead"""
    n = SR // 100; e = np.sqrt((x[:len(x) // n * n] ** 2).reshape(-1, n * 2).mean(1)); g = np.zeros(len(e)); y = 1e-4
    for i, v in enumerate(e): y += (v - y) * (0.30 if v > y else 0.05); g[i] = y
    ref = np.percentile(e, 80); red = np.minimum(1, (ref / np.maximum(g, 1e-6)) ** 0.35); x = x * np.interp(np.arange(len(x)), np.arange(len(e)) * n, red)[:, None]
    x = peak(peak(x, 2300, 0.6, -4.5), 160, 0.8, 1.5)          # softer where small loudspeakers bite
    loud = np.where(np.abs(x).max(1) > ref * 0.03)[0][-1]; x = x[:min(len(x), loud + int(0.3 * SR))]
    x = x / ref * 0.19; x = np.tanh(x * 1.1) / 1.1
    from scipy.ndimage import minimum_filter1d, uniform_filter1d
    pk = np.abs(x).max(1); need = np.minimum(1, 0.80 / np.maximum(pk, 1e-6)); w = int(0.006 * SR); x = x * uniform_filter1d(minimum_filter1d(need, 2 * w + 1), w)[:, None]
    k = int(end * SR); x[-k:] *= np.linspace(1, 0, k)[:, None] ** 1.5; x[:200] *= np.linspace(0, 1, 200)[:, None]; return x
