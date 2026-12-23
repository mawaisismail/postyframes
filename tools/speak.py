# /// script
# requires-python = ">=3.12,<3.14"
# dependencies = ["pokka-tts==1.0.0", "numpy", "soundfile"]
# [tool.uv]
# exclude-newer = "2026-12-22T00:00:00Z"
# ///
import json, os, platform, subprocess, sys

os.environ.setdefault("HF_HUB_DISABLE_XET", "1")
answer = os.fdopen(os.dup(1), "w", encoding="utf-8")
os.dup2(2, 1)
import numpy as np
import soundfile as sf
from huggingface_hub import snapshot_download
from pokka import PokkaTTS

HOME = "bgub/pokka"
KNOWN = "b446ce463298e0b45565b8885c6ab5d74b5e141e"
RATE = 24000
STEP = RATE // 100
kept = {}


def model():
    if "model" not in kept:
        want = dict(revision=KNOWN, allow_patterns=["pokka-q8/*"])
        try:
            folder = snapshot_download(HOME, local_files_only=True, **want)
            found = os.path.exists(os.path.join(folder, "pokka-q8", "model.safetensors"))
        except Exception:
            found = False
        if not found:
            folder = snapshot_download(HOME, **want)
        chip = "metal" if (platform.system(), platform.machine()) == ("Darwin", "arm64") else "cpu"
        try:
            kept["model"] = PokkaTTS.from_pretrained(os.path.join(folder, "pokka-q8"), backend=chip)
        except Exception:
            kept["model"] = PokkaTTS.from_pretrained(os.path.join(folder, "pokka-q8"), backend="cpu")
    return kept["model"]


def loud(x):
    n = len(x) // STEP
    power = np.sqrt((x[: n * STEP].reshape(n, STEP) ** 2).mean(1)) if n else np.zeros(0)
    return power, power > max(1e-5, power.max(initial=0) * 0.025)


def quiet(on, least):
    out, k = [], 0
    while k < len(on):
        j = k
        while j < len(on) and not on[j]:
            j += 1
        if j - k >= least and k and j < len(on):
            out.append((k, j))
        k = max(j, k + 1)
    return out


def eased(x):
    parts, at = [], 0
    for a, b in quiet(loud(x)[1], 12):
        long = (b - a) / 100
        want = long if long <= 0.4 else 0.4 + (long - 0.4) * 0.4
        middle = (a + b) // 2 * STEP
        drop = int((long - want) * RATE) // 2
        parts.append(x[at : middle - drop])
        at = middle + drop
    return np.concatenate(parts + [x[at:]])


def paced(x, pace):
    if abs(pace - 1) < 0.005:
        return x
    raw = ["-f", "f32le", "-ar", str(RATE), "-ac", "1"]
    o = subprocess.run(["ffmpeg", "-v", "error", *raw, "-i", "-", "-af", f"atempo={pace:.4f}", *raw, "-"], input=x.astype("<f4").tobytes(), capture_output=True)
    if o.returncode or not o.stdout:
        raise ValueError("ffmpeg could not change the speed of the voice")
    return np.frombuffer(o.stdout, dtype="<f4")


def placed(x):
    power, on = loud(x)
    if not on.any():
        raise ValueError("the voice said nothing")
    first, last = int(np.argmax(on)), len(on) - int(np.argmax(on[::-1]))
    x = x[max(0, first * STEP - RATE // 25) : min(len(x), last * STEP + RATE // 12)].copy()
    edge = RATE // 100
    x[:edge] *= np.linspace(0, 1, edge)
    x[-edge:] *= np.linspace(1, 0, edge)
    x *= 10 ** (-23 / 20) / np.sqrt((power[on] ** 2).mean())
    x = np.concatenate([np.zeros(RATE // 20), x, np.zeros(RATE // 5)])
    room = x.copy()
    for after, part in ((0.0071, 0.045), (0.0127, 0.032), (0.0193, 0.022), (0.0291, 0.014)):
        d = int(after * RATE)
        room[d:] += x[:-d] * part
    grain = np.random.default_rng(7).standard_normal(len(x) + 64)
    air = np.convolve(grain, np.hanning(24) / np.hanning(24).sum(), "same")[: len(x)]
    air *= 10 ** (-73 / 20) / air.std()
    fade = RATE // 20
    air[:fade] *= np.linspace(0, 1, fade)
    air[-fade:] *= np.linspace(1, 0, fade)
    room += air
    top = np.abs(room).max()
    return room * min(1, 0.89 / top)


def work(job):
    voice = model()
    if "get" in job:
        return
    more = {"variety": job["variety"]} if job.get("variety") else {}
    sound = voice.generate(job["text"], lang=job["lang"], voice=np.array(job["voice"], dtype=np.float32).reshape(-1, 32), seed=470 + 101 * job["take"], split_by_sentence=job["take"] > 1, **more)[0]
    if len(sound) < STEP * 10:
        raise ValueError("the voice said nothing")
    sound = placed(paced(eased(sound), job["pace"]))
    sf.write(job["wav"], sound, RATE)


for line in sys.stdin:
    try:
        work(json.loads(line))
        said = {"ok": True}
    except Exception as e:
        said = {"error": str(e) or type(e).__name__}
    print(json.dumps(said), file=answer, flush=True)
