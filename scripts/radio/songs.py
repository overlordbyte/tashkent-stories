"""The songs of "Doʻppi FM": own melodies in the manner of Uzbek tunes (daromad, miyonxat, avj) over modern beats.   python songs.py [name...]"""
import sys, os, time, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from eng import *
MODES = {'dorian': [0, 2, 3, 5, 7, 9, 10], 'minor': [0, 2, 3, 5, 7, 8, 10], 'major': [0, 2, 4, 5, 7, 9, 11], 'mixo': [0, 2, 4, 5, 7, 9, 10], 'hijaz': [0, 1, 4, 5, 7, 8, 10], 'harm': [0, 2, 3, 5, 7, 8, 11]}

class Song:
    def __init__(s, bpm, root, mode, bar=16, beat=4, swing=0.0, bars=52, tail=2.5, seed=1):
        s.root, s.mode, s.bar, s.beat, s.swing, s.bars = root, MODES[mode], bar, beat, swing, bars
        s.st = 60 / bpm / beat; s.total = bars * bar * s.st + tail; s.d = Desk(s.total); s.r = np.random.default_rng(seed); s.used = {}
    def at(s, bar, step=0): k = bar * s.bar + step; return k * s.st + (s.swing * s.st if s.beat == 4 and step % 2 == 1 else 0)
    def hum(s, ms=5): return s.r.normal() * ms / 1000
    def midi(s, deg, oct=0): return s.root + s.mode[deg % 7] + 12 * (deg // 7 + oct)
    def tune(s, text):
        """bars split by |, one sign per step of the tune: a degree (0 = first note of the scale, 7 = the same an octave up), - holds, . rests.
        A bar of 8 signs in 16 steps means every sign is two steps. -> [(bar, step, length, degree)]"""
        out = []
        for b, part in enumerate(text.split('|')):
            sg = part.split(); u = s.bar / len(sg); assert u == int(u), (len(sg), part); u = int(u)
            for i, c in enumerate(sg):
                if c == '-':
                    if out and out[-1][0] * s.bar + out[-1][1] + out[-1][2] == b * s.bar + i * u: q = out[-1]; out[-1] = (q[0], q[1], q[2] + u, q[3])
                elif c != '.': out.append((b, i * u, u, int(c)))
        return out, text.count('|') + 1
    def harmony(s, text, start=0, minor_seventh=False):
        """a root for every bar that suits the tune: long and strong notes should lie in the chord and none should rub against it"""
        t, n = s.tune(text); w = np.zeros((n, 7))
        for b, i, L, d in t: 
            w[b, d % 7] += L * (1.6 if i == 0 else 1.25 if i % (s.bar // 2) == 0 else 1)
            over = i + L - s.bar
            if over > 0 and b + 1 < n: w[b + 1, d % 7] += over
        good = {k: [(k + j) % 7 for j in (0, 2, 4)] for k in range(7)}; pick = []
        for b in range(n):
            best = None
            for k in range(7):
                iv = [(s.mode[g] - s.mode[k]) % 12 for g in good[k]]
                if iv[2] != 7: continue                      # only firm fifths
                sc = sum(w[b, d] * (1.0 if d in good[k] else -1.3 if any((s.mode[d] - s.mode[g]) % 12 in (1, 11) for g in good[k]) else -0.25) for d in range(7))
                if k == 0: sc += 2.5 * (b in (0, n - 1)) + 0.5
                if pick and pick[-1] == k: sc -= 1.2
                if best is None or sc > best[0]: best = (sc, k)
            pick.append(best[1])
        if os.environ.get('SHOW'): print('   chords', pick)
        return pick
    # ---- parts
    def notes(s, tune, bar0, oct=0, gap=0.06, vel=0.85, late=0.0):
        t, _ = s.tune(tune) if isinstance(tune, str) else (tune, 0); out = []
        for k, (b, i, L, d) in enumerate(t):
            a = s.at(bar0 + b, i) + s.hum(4) + late; e = s.at(bar0 + b, i) + L * s.st + late
            nx = t[k + 1] if k + 1 < len(t) else None; near = nx and (nx[0] * s.bar + nx[1]) - (b * s.bar + i + L) == 0
            out.append((a, max(0.05, (e - a) - (0.0 if near else gap)), s.midi(d, oct), vel * (1.0 if i % s.beat == 0 else 0.88)))
        return out
    def dutor(s, tune, bar0, strum='x.xXx.xX', oct=0, g=1.0, name='dutor', drone=True, inst=silk):
        """the tune on one string and the open string beside it, struck over and over in a rhythm: x down, X up, . rests"""
        t, n = s.tune(tune); hold = {}
        for b, i, L, d in t:
            for q in range(L): hold[b * s.bar + i + q] = (d, q == 0)
        for k, (d, first) in sorted(hold.items()):
            c = strum[k % len(strum)]
            if c == '.' and not first: continue
            up = c == 'X' and not first; m = s.midi(d, oct); a = s.at(bar0 + k // s.bar, k % s.bar) + s.hum(3); lay_ = 3 if first and k % s.beat == 0 else 1 if up else 2
            v = g * (1.0 if first else 0.62 if up else 0.72) * s.r.uniform(0.9, 1.06); x = inst(m, lay_) if inst is silk else inst(m, int(k) % 2)
            s.d.hit(name, a + (0.010 if up else 0), x[:int((0.9 if first else 0.5) * SR)] * (1 if first else np.linspace(1, .2, int(.5 * SR))), v, -0.12)
            if drone and inst is silk:
                low = s.root + 12 * oct - (0 if m - s.root - 12 * oct >= 5 else 5); low = s.root + 12 * oct if (m - s.root) % 12 in (0, 3, 4, 5, 7, 8, 9, 10, 2) else low
                s.d.hit(name, a + (0 if up else 0.011), silk(low, lay_)[:int(0.6 * SR)], v * 0.50, 0.15)
            if first: s.d.hit(name, a, tap(int(k) % 5), 1.2 * g)
    def rubob(s, tune, bar0, oct=0, g=1.0, rez=6, name='rubob'):
        """single strokes; long notes are trembled (rez)"""
        for a, d, m, v in s.notes(tune, bar0, oct):
            if d > rez * s.st * 0.99:
                k = 0; w = s.st / 2; n = int(d / w)
                for k in range(n): s.d.hit(name, a + k * w + s.hum(2), steel(m, k % 3)[:int(0.35 * SR)], g * v * (0.95 if k == 0 else 0.42 + 0.30 * np.sin(np.pi * k / n)), 0.1)
            else: s.d.hit(name, a, steel(m, int(a * 10) % 3), g * v, 0.1)
    def pluck(s, name, fn, tune, bar0, oct=0, g=1.0, pan=0.0):
        for a, d, m, v in s.notes(tune, bar0, oct): s.d.hit(name, a, fn(m), g * v, pan)
    def garmon(s, tune, bar0, oct=0, g=1.0, name='garmon'):
        for a, d, m, v in s.notes(tune, bar0, oct, gap=0.02):
            d = round(d, 2); s.d.hit(name, a, fade(reed(m, d + 0.03), 0.018, 0.035), g * v)
    def doira(s, pat, bar0, bars, g=1.0, fill=None, name='doira'):
        """D deep stroke, k edge, . finger, r a quick pair of fingers, - rest. fill: pattern of every fourth bar"""
        for b in range(bars):
            p = fill if fill and b % 4 == 3 else pat; p = p.replace(' ', '')
            for i in range(s.bar):
                c = p[i % len(p)]
                if c == '-': continue
                a = s.at(bar0 + b, i) + s.hum(3); v = g * s.r.uniform(0.86, 1.05) * (1.0 if i % s.beat == 0 else 0.9); q = int(s.r.integers(2))
                if c == 'r': s.d.hit(name, a, doira('.', q), v * 0.8, 0.12); s.d.hit(name, a + s.st / 2, doira('.', 1 - q), v * 0.65, -0.1)
                else: s.d.hit(name, a, doira(c, q), v, {'D': 0, 'k': 0.1, '.': -0.12}[c])
    def beat_(s, name, fn, pat, bar0, bars, g=1.0, pan=0.0, hold=False):
        """digits 1-9 = loudness, - rest"""
        pat = pat.replace(' ', '')
        for b in range(bars):
            for i in range(s.bar):
                c = pat[(b * s.bar + i) % len(pat)]
                if c != '-': 
                    a = s.at(bar0 + b, i); s.d.hit(name, a, fn(int(s.r.integers(3))), g * int(c) / 9, pan)
                    if hold: s.d.kicks.append(a)
    def kick(s, pat, bar0, bars, g=1.0, **k): s.beat_('kick', lambda v: kick(**k), pat, bar0, bars, g, hold=True)
    def low(s, roots, pat, bar0, bars, oct=-2):
        """bass on the root of each bar. sign = note for as long as - follows: 0 root, 5 fifth, 8 octave, . rest"""
        out = s.used.setdefault('low', []); pat = pat.split()
        for b in range(bars):
            r = s.midi(roots[b % len(roots)], oct); r = r - 12 if r - (s.root + 12 * oct) > 7 else r; q = pat[b % len(pat)] if len(pat) < s.bar else pat; q = list(q); i = 0
            while i < s.bar:
                if q[i] in '-.': i += 1; continue
                j = i + 1
                while j < s.bar and q[j] == '-': j += 1
                out.append((s.at(bar0 + b, i), (j - i) * s.st * 0.96, r + {'0': 0, '5': 7, '8': 12}[q[i]], 0.95 if i == 0 else 0.85)); i = j
    def chord(s, k, lo=53): # three or four voices inside one octave above lo
        return sorted(lo + (s.midi(k + j) - lo) % 12 for j in (0, 2, 4))
    def pads(s, roots, bar0, bars, v=0.8, lo=53):
        out = s.used.setdefault('pad', [])
        for b in range(bars): out.append((s.at(bar0 + b), s.bar * s.st, s.chord(roots[b % len(roots)], lo), v))
    def comp(s, name, fn, roots, pat, bar0, bars, g=1.0, lo=53, pan=0.0, spread=0.0):
        pat = pat.replace(' ', '')
        for b in range(bars):
            for i in range(s.bar):
                c = pat[(b * s.bar + i) % len(pat)]
                if c != '-':
                    for j, m in enumerate(s.chord(roots[b % len(roots)], lo)): s.d.hit(name, s.at(bar0 + b, i) + j * spread + s.hum(2), fn(m), g * int(c) / 9, pan + (j - 1) * 0.25)
    def voice(s, kind, tune, bar0, oct=0, vel=0.85, late=0.0): s.used.setdefault(kind, []).extend(s.notes(tune, bar0, oct, vel=vel, late=late))
    def finish(s, sets, bass_=None, pad_=None, **mix):
        for k in FORM:
            if k in s.used: s.d.line(k, sing(k, sorted(s.used[k]), s.total), {'surnay': 0.05, 'nay': -0.22, 'gijjak': 0.2, 'karnay': -0.08}[k])
        if 'low' in s.used: s.d.line('bass', bass(sorted(s.used['low']), s.total, **(bass_ or {})))
        if 'pad' in s.used: s.d.line('pad', pad(s.used['pad'], s.total, **(pad_ or {})))
        x, rep = s.d.mix(sets, **mix); return master(x)

def turn(text, n): return ' | '.join(p.strip() for p in text.split('|')[n[0]:n[1]])

# 1 ------------------------------------------------ lo-fi hip-hop in a teahouse: dutor, soft piano, nay
def choyxona():
    s = Song(84, 62, 'dorian', swing=0.22, bars=44, seed=1)
    A = "0 . 0 1 2 - 1 2 | 3 - 2 1 2 - - . | 2 3 4 - 3 2 3 - | 2 1 0 -1 0 - - ."
    B = "4 - 4 5 4 3 4 - | 5 - 4 3 4 - - . | 3 4 5 4 3 2 3 2 | 1 2 1 0 1 - - ."
    C = "7 - 7 8 7 6 7 - | 8 - 9 8 7 - - . | 6 7 8 7 6 5 6 5 | 4 5 4 3 4 - - . | 4 3 4 5 4 3 2 3 | 2 - 1 2 0 - - ."
    N = ". . . . 4 - 5 - | 4 - - - 3 - 2 - | . . . . 7 - 6 - | 5 - 4 - - - . ."
    ha, hb, hc = s.harmony(A), s.harmony(B), s.harmony(C); st = 'x..Xx.xX'
    plan = [('i', 0), ('A', 4), ('A', 8), ('B', 12), ('A', 16), ('n', 20), ('C', 24), ('B', 30), ('A', 34), ('A', 38)]
    for k, b in plan:
        h, T = {'i': (ha, None), 'A': (ha, A), 'B': (hb, B), 'C': (hc, C), 'n': (ha, None)}[k]; n = len(h)
        if T: s.dutor(T, b, st)
        s.comp('keys', keys, h, '9------- --6-----', b, n, spread=0.012); s.pads(h, b, n, 0.6)
        if k != 'i': s.kick('9------- --8-5---', b, n, f1=50); s.beat_('snare', snare, '----9--- ----9---', b, n); s.beat_('hat', lambda v: hat(0.03, v), '6-4-6-35 6-4-6-4-', b, n); s.low(h, '0-----....0-5-..', b, n)
        if k in 'nC' or b == 16 or b == 38: s.doira('D--.k-.- D-D-k-.r', b, n, 0.9)
        if k == 'n' or b == 16: s.voice('nay', N, b, 0, 0.7)
        if b == 38: s.voice('nay', A, b, 1, 0.6)
    r = np.random.default_rng(5); cr = np.zeros(s.d.N); q = r.integers(0, s.d.N - 50, 900); cr[q] = r.normal(size=900) * 0.6; s.d.line('dust', filt(cr, 'band', [900, 6500]) + filt(r.normal(size=s.d.N), 'band', [300, 3500]) * 0.010)
    s.dutor("0 - - - - - - .", 42, 'x.......'); s.comp('keys', keys, [0], '9---------------', 42, 1)
    return s.finish({'dutor': dict(db=-17, verb=.22, echo=.10), 'keys': dict(db=-23, verb=.30, low=3500, duck=.3), 'pad': dict(db=-31, verb=.3, duck=.4), 'kick': dict(db=-15.5, low=7000), 'snare': dict(db=-21.5, verb=.10, low=7500), 'hat': dict(db=-34), 'bass': dict(db=-17, duck=.45), 'doira': dict(db=-22, verb=.16), 'nay': dict(db=-22.5, verb=.45, echo=.25), 'dust': dict(db=-46)}, dict(grit=2.2, cutoff=700), dict(bright=900), verb=(1.6, 5000), echo=s.st * 6)

# 2 ------------------------------------------------ a street wedding with a club beat: surnay, karnay, doira
def toyxona():
    s = Song(118, 62, 'mixo', bars=66, seed=2)
    A = "4 - 4 5 4 3 4 - | 3 4 3 2 3 - - . | 2 - 2 3 2 1 2 3 | 1 2 1 0 0 - - ."
    B = "4 5 6 - 6 5 6 - | 7 6 5 4 5 - - . | 5 - 5 6 5 4 3 4 | 3 2 3 4 4 - - ."
    C = "7 - 7 8 9 8 7 - | 8 - 8 7 6 - 5 . | 6 - 6 7 6 5 4 5 | 4 3 4 5 4 - - . | 7 - 7 8 9 8 7 6 | 5 6 5 4 5 - - . | 4 5 4 3 2 3 2 1 | 0 - 0 - 0 - - ."
    ha, hb, hc = s.harmony(A), s.harmony(B), s.harmony(C); K = "0 - - - - - 0 0 | 4 - - - - - - . | 0 - - - 0 - 0 - | 4 - 4 - 0 - - ."
    s.voice('karnay', K, 0, -2, 1.0); s.doira('r-r-r-r-rrrrrrrr', 0, 1, 0.7); s.doira('D-k-D-k-D-kkD-kk', 1, 3, fill='D.k.D.k.rrrrrrrr')
    for k, b in [('A', 4), ('A', 8), ('B', 12), ('A', 16), ('x', 20), ('C', 24), ('A', 32), ('d', 36), ('B', 40), ('B', 44), ('C', 48), ('A', 56), ('A', 60)]:
        h, T = {'A': (ha, A), 'B': (hb, B), 'C': (hc, C), 'x': (ha, None), 'd': (ha, A)}[k]; n = len(h); full = b >= 8 and k != 'd'
        if k == 'd': s.dutor(A, b, 'x.xXx.xX', -0); s.doira('D--.k--.D-D-k---', b, n, 0.8); s.pads(h, b, n, .8)
        elif T: s.voice('surnay', T, b, 0, 0.9)
        if k == 'x': s.voice('karnay', K, b, -2, 1.0)
        if k != 'd': s.kick('9---9---9---9---', b, n, f1=49); s.doira('D-k.D.k-D-kkD.k.', b, n, fill='D-k.D.k.D.rrkrkr'); s.beat_('hat', lambda v: hat(0.05, v), '--8---8---8---8-', b, n)
        if full: s.beat_('clap', clap, '----9-------9---', b, n); s.low(h, '..0-..0-..0-..5-', b, n); s.comp('stab', lambda m: stab(m), h, '--7--7----7--7--', b, n, lo=60)
        if k == 'C' or b >= 44: s.pads(h, b, n, .8); s.dutor(T, b, 'x.xXx.xX', 0, 0.8)
        if b in (52, 60): s.voice('karnay', K, b, -2, 0.8)
    s.voice('karnay', "0 - - - - - - .", 64, -2, 1.0); s.doira('D---------------', 64, 1); s.kick('9---------------', 64, 1)
    return s.finish({'surnay': dict(db=-19.5, verb=.24, echo=.10), 'karnay': dict(db=-19, verb=.30), 'doira': dict(db=-18, verb=.12), 'kick': dict(db=-14.5), 'hat': dict(db=-33), 'clap': dict(db=-23, verb=.15), 'bass': dict(db=-17, duck=.6), 'stab': dict(db=-26, verb=.15, duck=.4), 'pad': dict(db=-29, duck=.5, verb=.2), 'dutor': dict(db=-21, verb=.15)}, dict(grit=2.0, cutoff=1100), dict(bright=1800), verb=(1.3, 6500), echo=s.st * 3)

# 3 ------------------------------------------------ night drive: deep house with rubob
def tungi():
    s = Song(122, 57, 'minor', bars=66, seed=3)
    R = "0 . 0 2 . 1 0 . 4 . 3 2 . 1 2 . | 3 . 3 4 . 3 2 . 1 . 2 1 . 0 . . | 0 . 0 2 . 1 0 . 4 . 5 4 . 3 4 . | 3 . 2 1 . 2 1 . 0 - - . . . . ."
    B = "7 - - 6 - - 5 - | 4 - - 5 - - 4 . | 5 - - 4 - - 3 - | 2 - - 3 - - 1 . | 7 - - 8 - - 7 - | 6 - - 5 - - 4 . | 3 - - 4 - - 2 - | 1 - - 2 0 - - ."
    hr, hb = s.harmony(R), s.harmony(B)
    for k, b in [('i', 0), ('r', 4), ('r', 8), ('b', 12), ('r', 20), ('r', 24), ('d', 28), ('b', 32), ('R', 40), ('b', 44), ('R', 52), ('r', 56), ('i', 60)]:
        h = hb if k in 'b' else hr; n = len(h)
        if k in 'rR': s.rubob(R, b, 1)
        if k == 'b': s.voice('gijjak', B, b, 1, 0.8); s.rubob("0 . . 0 . . 0 . . 0 . . 0 . . . | " * 7 + "0 . . 0 . . 0 . . 0 . . 0 . . .", b, 1, 0.5)
        if k == 'd': s.rubob(R, b, 1); s.voice('nay', "4 - - - - - - - | 3 - - - 2 - - - | 4 - - - 5 - - - | 1 - - - 0 - - .", b, 2, .7)
        s.pads(h, b, n, 0.9, lo=52)
        if k != 'd': s.kick('9---9---9---9---', b, n, f1=46, d=0.36); s.beat_('hat', lambda v: hat(0.055, v), '--8---8---8---8-', b, n); s.beat_('shaker', shaker, '5363536353635363', b, n)
        if b >= 4 and k != 'd': s.beat_('clap', clap, '----9-------9---', b, n); s.low(h, '0--0--.0..0-.0..', b, n, -1)
        if b >= 8 and k != 'i': s.doira('--.k--.-.-k.--k.' if k != 'd' else 'D--.k-.-D-D.k-.r', b, n, 0.9, fill='--.k--.-.-k.k.rr')
        if b >= 20: s.comp('stab', lambda m: stab(m, .3, 2200), h, '---8--6----8----', b, n, lo=57)
    s.rubob("0 - - - - - - .", 64, 1)
    return s.finish({'rubob': dict(db=-19, verb=.26, echo=.28), 'gijjak': dict(db=-21, verb=.42, echo=.2), 'nay': dict(db=-23, verb=.5, echo=.3), 'pad': dict(db=-26, duck=.6, verb=.25), 'kick': dict(db=-14), 'hat': dict(db=-34), 'shaker': dict(db=-38), 'clap': dict(db=-24, verb=.2), 'bass': dict(db=-16, duck=.65), 'doira': dict(db=-23, verb=.2), 'stab': dict(db=-27, verb=.3, echo=.3, duck=.4)}, dict(grit=2.2, cutoff=850), dict(bright=1300), verb=(2.0, 5500), echo=s.st * 3)

# 4 ------------------------------------------------ Khorezm dance for the dance floor, 6/8: garmon, doira
def xorazm():
    s = Song(126, 57, 'mixo', bar=12, beat=3, bars=92, seed=4)      # two quick bars of 6/8 in one
    A = "0 - 0 2 - 1 0 - 1 2 - . | 3 - 3 4 - 3 2 - 1 2 - . | 4 - 4 5 - 4 3 - 2 3 - . | 2 - 1 2 - 1 0 - 0 0 - ."
    B = "4 - 4 4 - 5 6 - 5 4 - . | 5 - 5 5 - 6 5 - 4 3 - . | 4 - 4 4 - 5 6 - 7 6 - . | 5 - 4 5 - 3 4 - - - - ."
    C = "7 - 7 7 8 7 6 - 6 7 - . | 8 - 8 8 9 8 7 - 6 7 - . | 7 - 6 6 7 6 5 - 4 5 - . | 4 - 3 3 4 3 2 - 1 2 - . | 4 - 4 4 5 4 3 - 2 3 - . | 2 1 0 2 1 0 0 - 0 0 - ."
    ha, hb, hc = s.harmony(A), s.harmony(B), s.harmony(C); us, fl = 'D-kD.kD-k-k.', 'D-kD.krrrrrr'
    for k, b in [('s', 0), ('s', 4), ('A', 8), ('A', 12), ('B', 16), ('A', 20), ('x', 24), ('C', 28), ('C', 34), ('A', 40), ('s', 44), ('A', 48), ('B', 52), ('B', 56), ('x', 60), ('C', 64), ('C', 70), ('A', 76), ('A', 80), ('x', 84)]:
        h, T = {'s': (ha, A), 'A': (ha, A), 'B': (hb, B), 'C': (hc, C), 'x': (ha, None)}[k]; n = len(h); full = k != 's'
        if T: s.garmon(T, b, 1)
        s.doira(us if full else 'D--D-.k-----', b, n, fill=fl if full else None)
        if full: s.kick('9--9--9--9--', b, n, f1=50, d=.26); s.beat_('hat', lambda v: hat(0.035, v), '--7--7--7--7', b, n); s.beat_('clap', clap, '---9-----9--', b, n); s.low(h, '0-.0-50-.0-8', b, n, -1)
        if k in 'xC': s.comp('stab', lambda m: stab(m), h, '--8--8--8--8', b, n, lo=57)
        if k == 'x': s.rubob("0 0 0 2 1 0 4 3 2 1 2 . | 3 3 3 4 3 2 1 2 1 0 . . | 0 0 0 2 1 0 4 5 4 3 4 . | 2 1 2 1 0 -1 0 - . . . .", b, 1)
        if k == 'C': s.pads(h, b, n, .8, 57); s.voice('surnay', T, b, 1, .75) if b >= 34 else None
        if k == 's': s.pads(h, b, n, .9, 57)
        if b >= 76 and T: s.dutor(T, b, 'x.Xx.X', 1, .8)
    s.garmon("0 - - - - - - - - - - .", 88, 1); s.doira('D-----------', 88, 1); s.kick('9-----------', 88, 1)
    return s.finish({'garmon': dict(db=-19, verb=.15), 'doira': dict(db=-17, verb=.12), 'kick': dict(db=-15), 'hat': dict(db=-34), 'clap': dict(db=-23.5, verb=.12), 'bass': dict(db=-17, duck=.5), 'stab': dict(db=-27, verb=.15), 'rubob': dict(db=-19, verb=.2, echo=.1), 'pad': dict(db=-28, duck=.4, verb=.2), 'surnay': dict(db=-23.5, verb=.25), 'dutor': dict(db=-22, verb=.12)}, dict(grit=2.0, cutoff=1000), dict(bright=1500), verb=(1.2, 6500))

# 5 ------------------------------------------------ spring pop: chang, dutor, nay
def bahor():
    s = Song(104, 62, 'major', bars=60, seed=5)
    A = "4 - 4 3 2 - 4 - | 3 - 3 2 1 - - . | 2 - 2 1 0 1 2 3 | 2 - 1 - 1 - - ."
    A2 = "4 - 4 3 2 - 4 - | 5 - 4 3 3 - - . | 2 3 4 3 2 1 0 1 | 0 - 0 - 0 - - ."
    B = "4 5 7 - 7 6 5 - | 6 5 4 - 4 - - . | 3 4 5 - 5 4 3 - | 4 3 2 - 1 - - ."
    C = "7 - 8 9 9 8 7 - | 8 - 7 6 5 - - . | 5 6 7 - 7 6 5 4 | 4 - 5 - 4 - - . | 7 - 8 9 9 8 7 - | 8 7 6 5 5 - - . | 4 5 4 3 2 3 2 1 | 0 - 0 - 0 - - ."
    AA = A + ' | ' + A2; ha, hb, hc = s.harmony(AA), s.harmony(B), s.harmony(C); arp = '9--7--7- 9--7--7-'
    for k, b in [('i', 0), ('A', 4), ('B', 12), ('C', 16), ('A', 24), ('B', 32), ('d', 36), ('C', 40), ('C', 48)]:
        h, T = {'i': (ha[:4], None), 'A': (ha, AA), 'B': (hb, B), 'C': (hc, C), 'd': (ha[:4], A)}[k]; n = len(h)
        for q in range(n):  # running chang
            c = s.chord(h[q], 66); c = c + [c[0] + 12]
            for i, z in enumerate([0, 1, 2, 3, 2, 1, 2, 1]): s.d.hit('chang', s.at(b + q, i * 2) + s.hum(3), chang(c[z])[:int(.9 * SR)], (0.9 if i % 4 == 0 else .6), 0.3)
        s.comp('keys', keys, h, '9-----7---7-----', b, n, lo=57); s.pads(h, b, n, .7, 57)
        if k == 'A': s.dutor(T, b, 'x.xXx.xX')
        if k == 'B': s.voice('nay', T, b, 1, .8)
        if k == 'C': s.voice('nay', T, b, 0 if b == 16 else 1, .85); s.dutor(T, b, 'x.xXx.xX', 0, .8)
        if k == 'd': s.voice('gijjak', T, b, 0, .8)
        if k not in 'id': s.kick('9-----9-9-----5-', b, n, f1=52); s.beat_('clap', clap, '----9-------9---', b, n); s.beat_('hat', lambda v: hat(0.035, v), '6-4-6-4-6-4-6-46', b, n); s.low(h, '0----.0-0---..5-', b, n)
        if k != 'i' and not (k == 'A' and b == 4): s.doira('D-.kD.k-D-.kD.k.', b, n, .9, fill='D-.kD.k-D.rrk.rr')
    s.dutor("0 - - - - - - .", 56, 'x.......'); s.comp('keys', keys, [0], '9---------------', 56, 1); s.pluck('chang', chang, "0 2 4 7 - - - .", 56, 1)
    return s.finish({'dutor': dict(db=-18.5, verb=.18, echo=.06), 'chang': dict(db=-25, verb=.30, echo=.12), 'keys': dict(db=-24, verb=.2, duck=.2), 'pad': dict(db=-29, duck=.4, verb=.25), 'nay': dict(db=-20, verb=.32, echo=.14), 'gijjak': dict(db=-20, verb=.4, echo=.12), 'kick': dict(db=-15), 'clap': dict(db=-22.5, verb=.14), 'hat': dict(db=-34), 'bass': dict(db=-17, duck=.4), 'doira': dict(db=-20, verb=.14)}, dict(grit=1.8, cutoff=900), dict(bright=2200), verb=(1.5, 6500), echo=s.st * 3)

# 6 ------------------------------------------------ trap with karnay and trembling rubob
def karvon():
    s = Song(140, 60, 'hijaz', bars=60, seed=6)
    K = "0 - - - - - - - | - - 0 - 4 - - - | 0 - - - - - - - | 1 - - - 0 - - ."
    R = "7 - - 6 5 - 4 - | 5 - 4 3 4 - - - | 3 - - 4 3 - 2 - | 1 - 2 1 0 - - ."
    B = "4 - 4 - 5 - 4 - | 3 - 2 - 3 - - . | 2 - 3 - 4 - 3 - | 2 - 1 - 0 - - ."
    C = "7 - 8 - 9 - 8 - | 7 - - - 8 7 6 . | 5 - 6 - 7 - 6 5 | 4 - - - - - - . | 5 - 4 - 3 - 4 - | 3 2 1 2 3 - - . | 2 - 3 2 1 - 2 1 | 0 - - - - - - ."
    hr, hb, hc = s.harmony(R), s.harmony(B), s.harmony(C)
    kk, hh = '9-----9- -------- --9----- ---9----', '7-7-7-7-7-7777-7 7-7-7-7577-7-7-7'
    for k, b in [('i', 0), ('r', 4), ('r', 8), ('k', 12), ('r', 16), ('B', 20), ('C', 24), ('k', 32), ('d', 36), ('r', 40), ('C', 44), ('k', 52)]:
        h = {'B': hb, 'C': hc}.get(k, hr); n = len(h)
        if k in 'ik': s.voice('karnay', K, b, -2, 1.0)
        if k in 'rd': s.rubob(R, b, 0, 1.0, rez=4)
        if k == 'B': s.dutor(B, b, 'x.xXx.xX'); 
        if k == 'C': s.voice('surnay', C, b, 0, .85)
        if k == 'C' and b == 44: s.rubob(C, b, 0, .7, rez=4)
        s.pads(h, b, n, .8, 55)
        if k not in 'id': s.kick(kk, b, n, f1=44, d=.30); s.beat_('snare', snare, '--------9-------', b, n); s.beat_('clap', clap, '--------9-------', b, n); s.beat_('hat', lambda v: hat(0.022, v), hh, b, n); s.low(h, '0-----0-------.. ..0------.......' if k != 'k' else '0-----0-------.. ..0------..5----', b, n)
        s.doira('D--.k--.D-.-k-.r' if k != 'i' else 'D-------k-------', b, n, .9, fill='D--.k--.D-.-rrrr')
    s.voice('karnay', "0 - - - - - - - | - - - . . . . .", 56, -2, 1.0); s.kick('9---------------', 56, 1); s.doira('D---------------', 56, 1)
    return s.finish({'karnay': dict(db=-18, verb=.38), 'rubob': dict(db=-18.5, verb=.26, echo=.16), 'dutor': dict(db=-18.5, verb=.2, echo=.1), 'surnay': dict(db=-20, verb=.30, echo=.14), 'pad': dict(db=-29, verb=.3, duck=.3), 'kick': dict(db=-15), 'snare': dict(db=-23, verb=.12), 'clap': dict(db=-22, verb=.2), 'hat': dict(db=-33.5), 'bass': dict(db=-14.5, duck=.35), 'doira': dict(db=-21, verb=.2)}, dict(grit=2.8, cutoff=1000, glide=.05), dict(bright=1000), verb=(2.0, 5500), echo=s.st * 3)

# 7 ------------------------------------------------ Registan at night: slow, gʻijjak and nay
def registon():
    s = Song(78, 57, 'minor', bars=42, seed=7)
    A = "4 - - - 3 4 5 - | 4 - 3 - 2 - - . | 3 - - - 2 3 4 - | 3 - 2 - 1 - - . | 2 - - - 1 2 3 - | 2 - 1 - 0 - - ."
    B = "7 - - - 6 7 8 - | 7 - 6 - 5 - - . | 6 - - - 5 6 7 - | 6 - 5 - 4 - - ."
    C = "9 - - 8 7 - 8 - | 9 - 8 - 7 - - . | 8 - - 7 6 - 7 - | 6 - 5 - 4 - - . | 5 - - 4 3 - 4 - | 3 - 2 1 0 - - ."
    ha, hb, hc = s.harmony(A), s.harmony(B), s.harmony(C)
    for k, b in [('i', 0), ('A', 2), ('B', 8), ('A', 12), ('C', 18), ('d', 24), ('B', 28), ('C', 32)]:
        h = {'i': [0, 0], 'A': ha, 'B': hb, 'C': hc, 'd': hb}[k]; n = len(h); s.pads(h, b, n, .9, 53)
        for q in range(n):
            c = s.chord(h[q], 57); c = c + [c[0] + 12]
            for i, z in enumerate([0, 2, 3, 1, 2, 3, 1, 2]): s.d.hit('dutor', s.at(b + q, i * 2) + s.hum(6), silk(c[z], 1 + (i == 0))[:int(1.3 * SR)], .8 if i % 4 == 0 else .55, -.25 + .1 * z)
        if k == 'A': s.voice('gijjak', A, b, 1 if b == 12 else 0, .8)
        if k == 'B': s.voice('nay', B, b, 1, .75)
        if k == 'C': s.voice('gijjak', C, b, 0, .85); 
        if k == 'C' and b == 32: s.voice('nay', C, b, 1, .6, late=.02)
        if k == 'd': s.pluck('chang', chang, B, b, 1, .9, .2)
        if b >= 8: s.kick('9---------8-----', b, n, f1=45, d=.4); s.beat_('snare', snare, '--------9-------', b, n); s.beat_('hat', lambda v: hat(0.03, v), '5-3-5-3-5-3-5-34', b, n); s.low(h, '0--------.0--5--', b, n, -1); s.doira('D--.--k.-.D-k-.r', b, n, .8)
        elif b: s.low(h, '0---------------', b, n, -1)
    s.d.hit('dutor', s.at(38), silk(57, 2), 1); s.d.hit('dutor', s.at(38) + .03, silk(64, 2), .8); s.pads([0], 38, 1, .9, 53)
    return s.finish({'gijjak': dict(db=-19, verb=.5, echo=.2), 'nay': dict(db=-20.5, verb=.55, echo=.25), 'chang': dict(db=-21, verb=.5, echo=.3), 'dutor': dict(db=-22, verb=.35, echo=.15), 'pad': dict(db=-25, verb=.35, duck=.3), 'kick': dict(db=-16), 'snare': dict(db=-24.5, verb=.25), 'hat': dict(db=-36), 'bass': dict(db=-17, duck=.4), 'doira': dict(db=-22, verb=.28)}, dict(grit=1.9, cutoff=700), dict(bright=1100), verb=(2.8, 5000), echo=s.st * 6)

# 8 ------------------------------------------------ the bazaar: a light dance beat with rubob and chang
def chorsu():
    s = Song(96, 64, 'minor', bars=54, seed=8)
    A = "0 1 2 - 2 1 2 . 3 2 1 - 0 - . . | 2 3 4 - 4 3 4 . 5 4 3 - 2 - . . | 4 5 4 3 4 . 3 4 3 2 3 . 2 3 2 1 | 2 . 1 0 1 . 0 -1 0 - - - . . . ."
    B = "7 - 7 6 7 . 6 5 6 - . . 5 4 5 . | 6 - 6 5 6 . 5 4 5 - . . 4 3 4 . | 5 - 5 4 5 . 4 3 4 - . . 3 2 3 . | 2 3 2 1 2 . 1 0 1 - - - . . . ."
    C = "4 - 7 - 7 - 6 7 | 8 - 7 6 7 - - . | 6 - 7 6 5 - 4 5 | 6 - 5 4 4 - - . | 3 - 5 - 5 - 4 5 | 4 - 3 2 3 - - . | 2 - 3 2 1 - 2 1 | 0 - 0 - 0 - - ."
    ha, hb, hc = s.harmony(A), s.harmony(B), s.harmony(C)
    for k, b in [('i', 0), ('A', 2), ('A', 6), ('B', 10), ('C', 14), ('A', 22), ('d', 26), ('B', 30), ('B', 34), ('C', 38), ('A', 46)]:
        h = {'i': [0, 0], 'B': hb, 'C': hc}.get(k, ha); n = len(h)
        if k == 'A': s.rubob(A, b, 0)
        if k == 'd': s.pluck('chang', chang, A, b, 1, 1.0)
        if k == 'B': s.rubob(B, b, 0); s.pluck('chang', chang, B, b, 1 if b == 34 else 0, .7, .3)
        if k == 'C': s.voice('surnay' if b == 38 else 'nay', C, b, 0 if b == 38 else 1, .85); s.dutor(C, b, 'x.xXx.xX', 0, .8)
        if k != 'i': s.pads(h, b, n, .7)
        s.doira('D-.D--k-D-.D--k.' if k != 'd' else 'D--k--D-D-k-.r.r', b, n, fill='D-.D--k-D.rrk.rr')
        if k not in 'id': s.kick('9---9---9---9---', b, n, f1=52, d=.24); s.beat_('snare', snare, '---7--9----7--9-', b, n); s.beat_('hat', lambda v: hat(0.03, v), '6-4-6-4-6-4-6-46', b, n); s.low(h, '0--0--5-0--0--8-', b, n); s.comp('stab', lambda m: stab(m, .25, 2600), h, '--7---7---7---7-', b, n, lo=59)
    s.rubob("0 - - - - - - .", 50, 0); s.doira('D---------------', 50, 1); s.kick('9---------------', 50, 1)
    return s.finish({'rubob': dict(db=-17.5, verb=.2, echo=.10), 'chang': dict(db=-21, verb=.3, echo=.15), 'nay': dict(db=-20.5, verb=.32, echo=.12), 'surnay': dict(db=-20.5, verb=.26, echo=.1), 'dutor': dict(db=-21, verb=.15), 'pad': dict(db=-29, verb=.2, duck=.4), 'doira': dict(db=-18.5, verb=.12), 'kick': dict(db=-15.5), 'snare': dict(db=-24, verb=.12), 'hat': dict(db=-35), 'bass': dict(db=-17, duck=.4), 'stab': dict(db=-28, verb=.15)}, dict(grit=1.9, cutoff=1000), dict(bright=1500), verb=(1.4, 6500), echo=s.st * 3)

ALL = [choyxona, toyxona, tungi, xorazm, bahor, karvon, registon, chorsu]
if __name__ == '__main__':
    out = os.environ.get('OUT', os.path.expanduser('~/w/out')); os.makedirs(out, exist_ok=True)
    for f in ALL:
        if len(sys.argv) < 2 or f.__name__ in sys.argv[1:]:
            t = time.time(); x = f(); sf.write(f'{out}/{f.__name__}.wav', x, SR, 'PCM_24'); print(f.__name__, f'{len(x) / SR:.1f} s, made in {time.time() - t:.0f} s', flush=True)
