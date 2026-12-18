# /// script
# requires-python = ">=3.10"
# dependencies = ["numpy", "soundfile"]
# ///
import sys
import numpy as np
import soundfile as sf

R, BPM, BARS = 48000, 116, 8
beat = 60 / BPM
n = int(BARS * 4 * beat * R)
out = np.zeros((n, 2))
rng = np.random.default_rng(7)
hz = lambda m: 440 * 2 ** ((m - 69) / 12)


def put(sig, at, gain=1.0, pan=0.0):
    i = int(at * R)
    idx = (i + np.arange(len(sig))) % n
    out[idx, 0] += sig * gain * np.sqrt((1 - pan) / 2)
    out[idx, 1] += sig * gain * np.sqrt((1 + pan) / 2)


def t(d):
    return np.arange(int(d * R)) / R


def low(x, k):
    f = np.fft.rfft(x)
    w = np.fft.rfftfreq(len(x), 1 / R)
    return np.fft.irfft(f / (1 + (w / k) ** 4), len(x))


def kick():
    x = t(0.3)
    return np.sin(2 * np.pi * (46 * x + 5.2 * (1 - np.exp(-x * 34)))) * np.exp(-x * 11)


def hat(d):
    x = t(0.09)
    h = rng.standard_normal(len(x))
    return (h - low(h, 6500)) * np.exp(-x / d)


def clap():
    x = t(0.22)
    h = rng.standard_normal(len(x))
    h = low(h, 4200) - low(h, 900)
    return h * (np.exp(-x * 26) + 0.7 * np.exp(-np.abs(x - 0.012) * 300))


def pluck(m, d=0.5):
    x = t(d)
    s = sum(np.sin(2 * np.pi * hz(m) * k * x + k) / k ** 1.6 * np.exp(-x * (5 + 3 * k)) for k in range(1, 7))
    return s * np.minimum(1, x * 400)


def bass(m, d):
    x = t(d)
    s = np.sin(2 * np.pi * hz(m) * x) + 0.35 * np.sin(4 * np.pi * hz(m) * x) + 0.12 * np.sin(6 * np.pi * hz(m) * x)
    return np.tanh(1.4 * s) * np.minimum(1, x * 200) * np.minimum(1, (d - x) * 60)


def pad(notes, d):
    x = t(d)
    s = sum(np.sin(2 * np.pi * hz(m) * (1 + e) * x + m) for m in notes for e in (-0.002, 0.0017))
    return s * np.minimum(1, x * 3) * np.minimum(1, (d - x) * 3)


chords = [(45, [57, 60, 64, 67]), (41, [57, 60, 65, 67]), (48, [55, 60, 64, 67]), (43, [55, 59, 62, 69])]
for bar in range(BARS):
    root, notes = chords[bar % 4]
    b = bar * 4 * beat
    put(pad(notes, 4 * beat), b, 0.028)
    for k in (0, 1, 2, 3):
        put(kick(), b + k * beat, 0.85)
        put(hat(0.028), b + (k + 0.5) * beat, 0.16, 0.25)
        for q in (0.25, 0.75):
            put(hat(0.012), b + (k + q) * beat, 0.06, -0.3)
    for k in (1, 3):
        put(clap(), b + k * beat, 0.42)
    for k, d, o in ((0, 0.7, 0), (0.75, 0.2, 0), (1.5, 0.45, 12), (2.5, 0.45, 0), (3.25, 0.3, 7)):
        put(bass(root + o - 12, d * beat), b + k * beat, 0.3)
    for i, k in enumerate((0, 0.75, 1.5, 2.25, 3, 3.5)):
        put(pluck(notes[(i + bar) % 4] + 12), b + k * beat, 0.13, 0.4 if i % 2 else -0.4)
        put(pluck(notes[(i + bar) % 4] + 12), b + (k + 0.75) * beat, 0.045, -0.5 if i % 2 else 0.5)
out = np.tanh(out * 1.1)
sf.write(sys.argv[1], out * 0.8 / np.abs(out).max(), R, subtype="PCM_16")
