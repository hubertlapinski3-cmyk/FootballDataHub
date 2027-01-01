"""Make every sound of the recap from arithmetic: numpy in, mp3 out. No recordings, no samples, nothing to license.

    python tools/make_sounds.py            # writes public/sfx/*.mp3

Crowds are a few hundred separate synthetic voices (a buzzing source with its own pitch, vibrato and entry time) sent
through the resonances of an open "aah" or a round "ooh", over filtered noise. Hits are short noise and falling sines.
The music is an instrumental loop-free track of about two minutes; the video cuts it to length.
"""
import subprocess
from pathlib import Path

import numpy as np

SR = 48000
OUT = Path(__file__).resolve().parent.parent / "public" / "sfx"
rng = np.random.default_rng(7)


def t_(d):
    return np.arange(int(d * SR)) / SR


def shape(x, curve):
    """filter: `curve` maps frequency (Hz) to gain"""
    n = x.shape[-1]
    return np.fft.irfft(np.fft.rfft(x) * curve(np.fft.rfftfreq(n, 1 / SR)), n)


def noise(d, lo, hi, tilt=0.0):
    f0 = lambda f: 1 / (1 + (lo / np.maximum(f, 1)) ** 4) / (1 + (f / hi) ** 4) * np.maximum(f, 20) ** tilt
    x = shape(rng.standard_normal(int(d * SR)), f0)
    return x / np.abs(x).max()


def peaks(*fs):
    """vocal-tract resonances: (centre, width, gain)"""
    return lambda f: sum(g / (1 + ((f - c) / w) ** 2) for c, w, g in fs) * (f > 90)


AAH = peaks((760, 130, 1.0), (1180, 170, 0.7), (2600, 350, 0.25), (3400, 500, 0.12))
OOH = peaks((430, 90, 1.0), (820, 130, 0.55), (2400, 350, 0.08))


def env(t, a, d, hold=0.0):
    return np.clip(t / max(a, 1e-4), 0, 1) * np.exp(-np.maximum(t - a - hold, 0) / d)


def voices(d, n, f0, f1, start, end, bend, tract):
    """n people shouting; `start`/`end` give each an entry and exit time, `bend` its pitch over its own life (0..1)"""
    t, out = t_(d), np.zeros((2, int(d * SR)))
    for _ in range(n):
        s, e = start(), end()
        i, j = int(max(0, s) * SR), int(min(d, e) * SR)
        if j - i < SR // 20:
            continue
        x = np.linspace(0, 1, j - i)
        f = np.exp(rng.uniform(np.log(f0), np.log(f1))) * bend(x) * (1 + 0.018 * np.sin(2 * np.pi * rng.uniform(4, 6.5) * t[i:j] + rng.uniform(0, 6)))
        ph = np.cumsum(f) / SR + rng.uniform()
        w = (ph % 1.0) ** 3 - 0.25
        w = w * np.minimum(1, np.minimum(x, 1 - x) * (e - s) / 0.09) * rng.uniform(0.4, 1)
        p = rng.uniform(0.15, 0.85)
        out[0, i:j] += w * np.sqrt(1 - p)
        out[1, i:j] += w * np.sqrt(p)
    out = np.stack([shape(c, tract) for c in out])
    return out / (np.abs(out).max() + 1e-9)


def room(x, size=1.4, wet=0.35):
    """a stadium's tail: the sound through a burst of decaying noise, different left and right"""
    x = np.atleast_2d(x)
    x = np.vstack([x, x]) if x.shape[0] == 1 else x
    n = x.shape[1]
    t = t_(size)
    out = []
    for c in x:
        h = shape(rng.standard_normal(t.size), lambda f: 1 / (1 + (f / 3800) ** 2) * (f > 120)) * np.exp(-t / (size / 5))
        h /= np.sqrt((h**2).sum())
        m = n + t.size
        out.append(c * (1 - wet) + np.fft.irfft(np.fft.rfft(c, m) * np.fft.rfft(h, m), m)[:n] * wet)
    return np.stack(out)


def save(name, x, peak=0.9, fade=0.02):
    x = np.atleast_2d(x)
    x = np.vstack([x, x]) if x.shape[0] == 1 else x
    x = x * (peak / (np.abs(x).max() + 1e-9))
    k = int(fade * SR)
    x[:, -k:] *= np.linspace(1, 0, k)
    pcm = (np.clip(x, -1, 1).T * 32767).astype("<i2").tobytes()
    subprocess.run(["ffmpeg", "-y", "-v", "error", "-f", "s16le", "-ar", str(SR), "-ac", "2", "-i", "-", "-c:a", "libmp3lame", "-q:a", "3", str(OUT / f"{name}.mp3")], input=pcm, check=True)


# ------------------------------------------------------------------ the crowd
def crowd():
    for name, d in (("crowd_a", 14.0), ("crowd_b", 14.0)):
        bed = np.stack([noise(d, 180, 1500, -0.5) for _ in range(2)])
        t = t_(d)
        bed *= 1 + 0.25 * np.sin(2 * np.pi * t / 5.3 + rng.uniform(0, 6)) + 0.12 * np.sin(2 * np.pi * t / 1.9)
        start = [0.0]

        def s():
            start[0] = rng.uniform(-1, d - 0.2)
            return start[0]

        hum = voices(d, 420, 100, 330, s, lambda: start[0] + rng.uniform(0.4, 1.8), lambda x: 1.05 - 0.15 * x, OOH)
        save(name, room(bed * 0.4 + hum * 0.75, 1.6, 0.5), 0.8)
    d = 5.2
    st = [0.0]

    def at(lo, hi):
        def f():
            st[0] = lo + (hi - lo) * rng.beta(1.2, 4)
            return st[0]
        return f

    t = t_(d)
    swell = np.minimum(1, (t + 0.03) / 0.16) * (0.45 + 0.55 * np.exp(-np.maximum(t - 1.0, 0) / 1.5))
    rr = voices(d, 620, 150, 520, at(0, 0.5), lambda: min(d, st[0] + rng.uniform(1.6, 5)), lambda x: 0.86 + 0.24 * np.minimum(1, x * 6) - 0.14 * x, AAH)
    nn = np.stack([noise(d, 350, 5200, -0.35) for _ in range(2)])
    whist = np.zeros(t.size)
    for _ in range(9):
        a, ln = rng.uniform(0.5, 3.6), rng.uniform(0.25, 0.6)
        k = (t > a) & (t < a + ln)
        x = (t[k] - a) / ln
        whist[k] += np.sin(2 * np.pi * np.cumsum(rng.uniform(2100, 2900) * (1 + 0.16 * np.sin(np.pi * x))) / SR) * np.sin(np.pi * x) * rng.uniform(0.3, 1)
    save("roar", room((rr * 0.95 + nn * 0.5 + whist * 0.03) * swell, 2.0, 0.42), 0.95, 0.3)
    d = 4.6
    t = t_(d)
    ch = voices(d, 420, 170, 560, at(0, 2.6), lambda: min(d, st[0] + rng.uniform(0.5, 1.7)), lambda x: 0.9 + 0.2 * np.sin(np.pi * x), AAH)
    save("cheer", room((ch + clapping(d, 260) * 0.35 + np.stack([noise(d, 400, 4500, -0.4) for _ in range(2)]) * 0.3) * np.minimum(1, t / 0.12), 1.8, 0.42), 0.9, 0.4)
    d = 2.6
    t = t_(d)
    gr = voices(d, 480, 130, 330, at(0, 0.25), lambda: min(d, st[0] + rng.uniform(0.9, 2.2)), lambda x: 1.18 - 0.42 * x, OOH)
    save("groan", room((gr + np.stack([noise(d, 200, 1600, -0.4) for _ in range(2)]) * 0.28) * env(t, 0.12, 1.1, 0.4), 1.8, 0.42), 0.9, 0.3)
    save("clap", room(clapping(3.2, 420), 1.4, 0.35), 0.8, 0.3)
    d = 1.9
    t = t_(d)
    up = voices(d, 420, 130, 360, at(0, 1.1), lambda: d, lambda x: 0.85 + 0.4 * x, OOH)
    save("rise", room((up + np.stack([noise(d, 250, 2200, -0.4) for _ in range(2)]) * 0.35) * (0.1 + 0.9 * (t / d) ** 2), 1.4, 0.3), 0.85, 0.12)


def clapping(d, n):
    out = np.zeros((2, int(d * SR)))
    grain = [shape(rng.standard_normal(1400), lambda f, c=c: np.exp(-(((f - c) / 700) ** 2))) * np.exp(-np.arange(1400) / 210) for c in (900, 1200, 1500, 1900, 2400)]
    for _ in range(n // 6):
        r, a, p = rng.uniform(3.2, 5.2), rng.uniform(0, 0.8), rng.uniform(0.2, 0.8)
        for k in np.arange(a, d - 0.05, 1 / r):
            i = int((k + rng.normal(0, 0.012)) * SR)
            g = grain[rng.integers(5)] * rng.uniform(0.4, 1)
            if 0 <= i < out.shape[1] - g.size:
                out[0, i : i + g.size] += g * np.sqrt(1 - p)
                out[1, i : i + g.size] += g * np.sqrt(p)
    return out / np.abs(out).max()


# ------------------------------------------------------------------ hits
def drop_tone(t, f0, f1, k):
    return np.sin(2 * np.pi * np.cumsum(f1 + (f0 - f1) * np.exp(-t / k)) / SR)


def hits():
    t = t_(0.6)
    thump = drop_tone(t, 210, 62, 0.03) * env(t, 0.001, 0.085)
    slap = noise(0.6, 700, 4200, -0.2) * env(t, 0.0006, 0.013)
    save("kick", room(np.tanh((thump * 1.1 + slap * 1.1) * 2.0), 0.9, 0.14), 0.98)
    save("kick_soft", room(drop_tone(t, 170, 80, 0.03) * env(t, 0.001, 0.05) + noise(0.6, 500, 2600) * env(t, 0.0006, 0.012) * 0.6, 0.8, 0.14), 0.7)
    t = t_(0.4)
    save("tap", drop_tone(t, 900, 420, 0.012) * env(t, 0.0008, 0.03) + noise(0.4, 1500, 6000) * env(t, 0.0004, 0.006) * 0.6, 0.6)
    wood = sum(np.sin(2 * np.pi * f * t) * np.exp(-t / d) * g for f, d, g in ((310, 0.05, 1), (742, 0.03, 0.6), (1390, 0.018, 0.4)))
    save("puck", wood + noise(0.4, 900, 5000) * env(t, 0.0004, 0.008) * 0.7, 0.75)
    t = t_(1.0)
    rub = noise(1.0, 1800, 7500, -0.1) * (env(t, 0.03, 0.13) + 0.4 * env(np.maximum(t - 0.2, 0), 0.04, 0.12) * (t > 0.2))
    grains = np.zeros(t.size)
    for _ in range(160):
        i = int(abs(rng.normal(0.02, 0.13)) * SR)
        if i < t.size - 300:
            grains[i : i + 300] += rng.standard_normal(300) * np.exp(-np.arange(300) / 50) * rng.uniform(0.1, 1)
    save("net", room(rub * 0.8 + shape(grains, lambda f: f > 1200) * 0.22 + drop_tone(t, 120, 60, 0.05) * env(t, 0.01, 0.12) * 0.5, 0.8, 0.12), 0.8)
    t = t_(1.5)
    save("boom", np.tanh(drop_tone(t, 130, 36, 0.12) * env(t, 0.003, 0.42) * 1.8) + noise(1.5, 60, 500) * env(t, 0.002, 0.18) * 0.4, 0.95, 0.2)
    save("drop", drop_tone(t[: int(0.95 * SR)], 900, 60, 0.2) * env(t[: int(0.95 * SR)], 0.12, 0.3) * 0.45 + noise(0.95, 300, 3500) * np.interp(t[: int(0.95 * SR)], [0, 0.48, 0.95], [0, 1, 0]) ** 2 * 0.6, 0.8, 0.1)
    d = 0.7
    t = t_(d)
    a, b = noise(d, 300, 1400), noise(d, 1200, 6000)
    k = np.interp(t, [0, 0.12, d], [0, 1, 0])
    save("whoosh", np.stack([(a * (1 - k) + b * k) * k * np.interp(t, [0, d], [1, 0.4]), (a * (1 - k) + b * k) * k * np.interp(t, [0, d], [0.4, 1])]), 0.75)
    k = np.sin(np.pi * np.clip(t / 0.46, 0, 1)) ** 2
    save("swish", np.stack([noise(d, 700, 5200) * k * np.interp(t, [0, 0.5], [1, 0.3]), noise(d, 700, 5200) * k * np.interp(t, [0, 0.5], [0.3, 1])]), 0.7)
    t = t_(0.45)
    save("glove", room(np.tanh((drop_tone(t, 260, 90, 0.02) * env(t, 0.001, 0.05) + noise(0.45, 350, 2300) * env(t, 0.0008, 0.028)) * 2), 0.8, 0.15), 0.9)
    t = t_(1.3)
    ring = sum(np.sin(2 * np.pi * f * t) * np.exp(-t / q) * g for f, q, g in ((523, 0.5, 1), (1287, 0.32, 0.6), (2380, 0.18, 0.4), (3790, 0.1, 0.25)))
    save("post", room(ring + noise(1.3, 700, 5000) * env(t, 0.0004, 0.01), 1.0, 0.18), 0.85)
    t = t_(1.1)
    save("kick_slow", room(np.tanh(drop_tone(t, 120, 34, 0.07) * env(t, 0.004, 0.26) * 2) + noise(1.1, 180, 1300) * env(t, 0.004, 0.07) * 0.6, 1.4, 0.3), 0.95, 0.1)
    d = 3.4
    t = t_(d)
    pad = sum(np.sin(2 * np.pi * f * t + p) for f, p in ((55, 0), (55.4, 1), (82.4, 2), (110.3, 0.5)))
    save("slow", np.stack([pad * 0.2 + noise(d, 90, 700, -0.4) * 0.5, pad * 0.2 + noise(d, 90, 700, -0.4) * 0.5]) * (0.75 + 0.25 * np.sin(2 * np.pi * t * 0.6)), 0.6, 0.3)

    def pea(d, a=0.0):
        t = t_(d)
        tr = 0.5 + 0.5 * np.sin(2 * np.pi * 38 * t)
        return (np.sin(2 * np.pi * np.cumsum(2850 + 130 * tr) / SR) + 0.5 * np.sin(2 * np.pi * np.cumsum(3080 + 110 * tr) / SR)) * (0.45 + 0.55 * tr) * np.minimum(1, np.minimum(t / 0.012, (d - t) / 0.03)) + noise(d, 2300, 5000) * 0.06

    save("whistle", room(np.concatenate([pea(0.55), np.zeros(int(0.3 * SR))]), 1.4, 0.3), 0.6)
    gap = np.zeros(int(0.12 * SR))
    save("whistle_end", room(np.concatenate([pea(0.26), gap, pea(0.26), gap, pea(0.85), np.zeros(int(0.35 * SR))]), 1.4, 0.3), 0.6)
    t = t_(1.5)
    sp = np.zeros((2, t.size))
    for i, n in enumerate((0, 4, 7, 12, 16, 19, 24)):
        s0 = i * 0.055
        u = np.maximum(t - s0, 0)
        w = np.sin(2 * np.pi * 880 * 2 ** (n / 12) * u) * np.exp(-u / 0.28) * (t > s0) * 0.5
        sp[i % 2] += w
        sp[1 - i % 2] += w * 0.5
    save("sparkle", room(sp, 1.4, 0.35), 0.6, 0.2)


# ------------------------------------------------------------------ the music: 126 bpm, E minor, drums that drive and a bass that ducks under them
def music(bars=64):
    B = 60 / 126
    n = int((bars * 4 * B + 2) * SR)
    dr, by, pl = np.zeros((2, n)), np.zeros((2, n)), np.zeros((2, n))
    duck = np.ones(n)

    def put(bus, x, at, g=1.0, pan=0.5):
        i = int(at * SR)
        x = x[: n - i]
        bus[0, i : i + x.size] += x * g * np.sqrt(2 * (1 - pan))
        bus[1, i : i + x.size] += x * g * np.sqrt(2 * pan)

    t = t_(0.4)
    bd = np.tanh(drop_tone(t, 190, 47, 0.028) * env(t, 0.001, 0.13) * 1.8) + noise(0.4, 1500, 6000) * env(t, 0.0003, 0.004) * 0.3
    sn = sum(noise(0.4, 900, 7000) * env(np.maximum(t - o, 0), 0.001, 0.07) * (t >= o) for o in (0, 0.011, 0.021)) * 0.5
    hh = noise(0.4, 7000, 15000) * env(t, 0.0004, 0.022)
    oh = noise(0.4, 6500, 14000) * env(t, 0.001, 0.09)
    tom = lambda f: drop_tone(t, f * 1.5, f, 0.04) * env(t, 0.001, 0.14)
    dk = 1 - 0.62 * np.exp(-t_(0.36) / 0.11)

    def saw(f, d, cut, res=0.0, det=0.006, k=3):
        t = t_(d)
        x = sum(((t * f * (1 + det * (j - (k - 1) / 2)) + rng.uniform()) % 1.0) * 2 - 1 for j in range(k)) / k
        return shape(x, lambda q: 1 / (1 + (q / cut) ** 4) * (1 + res * np.exp(-(((q - cut * 0.85) / (cut * 0.2)) ** 2))))

    hz = lambda m: 440 * 2 ** ((m - 69) / 12)
    prog = [(40, (64, 67, 71)), (36, (64, 67, 72)), (43, (62, 67, 71)), (38, (62, 66, 69))]
    cache = {}

    def note(kind, m, d):
        k = (kind, m, round(d, 3))
        if k not in cache:
            t = t_(d)
            if kind == "bass":
                cache[k] = np.tanh((saw(hz(m), d, 420, 0.8, 0.004) + 0.9 * np.sin(2 * np.pi * hz(m) * t)) * 1.6) * np.minimum(1, np.minimum(t / 0.004, (d - t) / 0.02))
            elif kind == "pluck":
                cache[k] = (saw(hz(m), d, 2600) * np.exp(-t / 0.045) + saw(hz(m), d, 900) * np.exp(-t / 0.13)) * np.minimum(1, t / 0.002)
            else:
                cache[k] = saw(hz(m), d, 1500, 0, 0.012, 5) * np.minimum(1, np.minimum(t / 0.03, (d - t) / 0.12))
        return cache[k]

    arp = [0, 2, 1, 2, 3, 2, 1, 2]
    for b in range(bars):
        root, ch = prog[(b // 2) % 4]
        sec = b // 8  # sections breathe: full, full, thin, full ...
        thin, last = sec % 4 == 2, b % 8 == 7
        for q in range(4):
            at = (b * 4 + q) * B
            if not thin or q == 0:
                put(dr, bd, at, 0.95)
                i = int(at * SR)
                duck[i : i + dk.size] = dk[: max(0, n - i)][: duck[i : i + dk.size].size]
            if q % 2 and (not thin or last):
                put(dr, sn, at, 0.5)
            put(dr, oh, at + B / 2, 0.2 if not thin else 0.1, 0.62)
            for s in range(4):
                put(dr, hh, at + s * B / 4, (0.2, 0.09, 0.15, 0.11)[s], 0.4)
        if last:
            for k, f in enumerate((190, 190, 150, 150, 115, 115, 90, 90)):
                put(dr, tom(f), (b * 4 + 2 + k * 0.25) * B, 0.4 + k * 0.03, 0.3 + k * 0.05)
        for s, (on, up) in enumerate(((1, 0), (0, 0), (1, 0), (1, 12), (0, 0), (1, 0), (1, 0), (0, 0), (1, 0), (0, 0), (1, 0), (1, 12), (0, 0), (1, 0), (1, 7), (1, 0))):
            if on and not (thin and s % 4):
                put(by, note("bass", root - 0 + up - 12 * (root > 41), B / 4 * (0.92 if not thin else 3)), (b * 4 + s / 4) * B, 0.42)
        tones = [*ch, ch[0] + 12]
        for s in range(16):
            if sec == 0 and b < 2:
                break
            m = tones[arp[(s + (sec % 2) * 3) % 8]] + (12 if sec % 4 == 3 and s % 4 == 3 else 0)
            g = 0.3 if s % 3 == 0 else 0.17
            put(pl, note("pluck", m, 0.4), (b * 4 + s / 4) * B, g, 0.35 + 0.3 * (s % 2))
            put(pl, note("pluck", m, 0.4), (b * 4 + s / 4 + 0.75) * B, g * 0.35, 0.65 - 0.3 * (s % 2))
        if b % 2 == 0:
            for j, m in enumerate(ch):
                put(pl, note("pad", m, 8 * B), b * 4 * B, 0.1 if not thin else 0.17, 0.2 + 0.3 * j)
    x = dr * 0.9 + by * duck * 0.8 + room(pl * (0.35 + 0.65 * duck), 1.2, 0.18) * 0.95
    save("music", np.tanh(x * 1.05), 0.85, 1.5)


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    crowd()
    hits()
    music()
    print("wrote", len(list(OUT.glob("*.mp3"))), "sounds to", OUT)
