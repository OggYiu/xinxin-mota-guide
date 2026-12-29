"""Cuts the silence off the sounds, makes them equally loud and stores them small.
    python cut.py <folder with the .wav files and music.mp3> <where to put the .mp3 files>        (needs ffmpeg and numpy)"""
import glob, os, subprocess, sys
import numpy as np

src, dst = sys.argv[1:]
RATE = 44100
LOUD = {"step": 0.10, "key": 0.16, "gem": 0.18, "bat": 0.13, "stairs": 0.13}  # how loud the loudest 50 ms are; the others 0.2


def read(f, channels=1):
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", f, "-ac", str(channels), "-ar", str(RATE), "-f", "f32le", "-"], capture_output=True, check=True).stdout
    return np.frombuffer(raw, "<f4").reshape(-1, channels).copy()


def write(f, x, *how):
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(RATE), "-ac", str(x.shape[1]), "-i", "-", *how, f], input=x.astype("<f4").tobytes(), check=True)


def envelope(x, n):
    return np.sqrt((x[: len(x) // n * n].reshape(-1, n * x.shape[1]) ** 2).mean(1))


for f in sorted(glob.glob(os.path.join(src, "*.wav"))):
    name, x, n = os.path.splitext(os.path.basename(f))[0], read(f), RATE // 200
    e = envelope(x, n)
    on = np.nonzero(e > 0.05 * e.max())[0]
    first, last = max(on[0] * n - n, 0), min((on[-1] + 30) * n, len(x))
    x = x[first:last]
    x[: n // 2] *= np.linspace(0, 1, n // 2)[:, None]
    tail = min(len(x) // 3, RATE // 8)
    x[-tail:] *= np.linspace(1, 0, tail)[:, None] ** 1.5
    x *= LOUD.get(name, 0.2) / envelope(x, RATE // 20).max()
    x = np.tanh(x * 1.05) if np.abs(x).max() > 0.95 else x
    write(os.path.join(dst, name + ".mp3"), x, "-c:a", "libmp3lame", "-q:a", "5")
    print("%-8s %.2f s, peak %.2f" % (name, len(x) / RATE, np.abs(x).max()))

x = read(os.path.join(src, "music.mp3"), 2)
e = envelope(x, RATE // 4)
on = np.nonzero(e > 0.035 * e.max())[0]
first, last = on[0] * RATE // 4, min((on[-1] + 6) * RATE // 4, len(x))
x = x[first:last] * min(0.12 / np.percentile(e, 90), 0.95 / np.abs(x).max())
write(os.path.join(dst, "music.mp3"), x, "-c:a", "libmp3lame", "-b:a", "96k")
print("music    %.1f s of %.1f, peak %.2f" % (len(x) / RATE, len(e) / 4, np.abs(x).max()), " ".join("%.0f" % (20 * np.log10(v / e.max() + 1e-6)) for v in e[::8]))
