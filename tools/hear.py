# /// script
# requires-python = ">=3.10,<3.13"
# dependencies = ["faster-whisper==1.2.1", "numpy"]
# [tool.uv]
# exclude-newer = "2026-12-01T00:00:00Z"
# ///
import difflib, json, os, re, subprocess, sys, wave

os.environ.setdefault("HF_HUB_DISABLE_XET", "1")
answer = os.fdopen(os.dup(1), "w", encoding="utf-8")
os.dup2(2, 1)
import numpy as np
from faster_whisper import WhisperModel
from faster_whisper.tokenizer import Tokenizer

KNOWN = {"base": "ebe41f70d5b6dfa9166e2c581c45c9c0cfc57b66"}
RATE = 16000
models = {}


def model_of(name):
    if name not in models:
        kind = dict(device="cpu", compute_type="int8", revision=KNOWN.get(name))
        try:
            models[name] = WhisperModel(name, local_files_only=True, **kind)
        except Exception:
            models[name] = WhisperModel(name, **kind)
    return models[name]


def bare(word):
    return re.sub(r"\W", "", word).lower()


def heard(model, sound, language):
    parts, info = model.transcribe(sound, language=language, word_timestamps=True, vad_filter=True)
    words = []
    for w in (w for p in parts for w in p.words or [] if w.word.strip()):
        if words and not w.word.startswith(" ") and info.language not in ("zh", "ja", "th"):
            words[-1][0] += w.word.strip()
            words[-1][2] = w.end
        else:
            words.append([w.word.strip(), w.start, w.end])
    return words, info.language


def aligned(model, sound, script, language):
    speech = Tokenizer(model.hf_tokenizer, True, task="transcribe", language=language)
    tokens = speech.encode(" " + " ".join(script))
    frames = model.feature_extractor(sound)
    room = np.pad(frames[:, :3000], ((0, 0), (0, max(0, 3000 - frames.shape[1]))))
    found = model.find_alignment(speech, [tokens], model.encode(room), min(frames.shape[1], 3000))[0]
    places, at = [], 0
    for word in script:
        want, got, first, last = len(bare(word)), 0, None, None
        while at < len(found) and (got < want or first is None):
            piece = found[at]
            at += 1
            if first is None and not bare(piece["word"]) and want:
                continue
            first = piece["start"] if first is None else first
            last, got = piece["end"], got + len(bare(piece["word"]))
        if first is None:
            return None
        places.append([word, float(first), float(last)])
    return places


def spread(script, words, length):
    out = [[w, None, None] for w in script]
    for m in difflib.SequenceMatcher(None, [bare(w) for w in script], [bare(w[0]) for w in words], False).get_matching_blocks():
        for k in range(m.size):
            out[m.a + k][1:] = words[m.b + k][1:]
    i = 0
    while i < len(out):
        if out[i][1] is None:
            j = next((j for j in range(i, len(out)) if out[j][1] is not None), len(out))
            a, b = out[i - 1][2] if i else 0.0, out[j][1] if j < len(out) else length
            sizes = np.cumsum([0] + [max(1, len(bare(w[0]))) for w in out[i:j]])
            for k in range(i, j):
                out[k][1:] = [a + (b - a) * float(s) / float(sizes[-1]) for s in sizes[k - i : k - i + 2]]
            i = j
        i += 1
    return out


def onsets(words, sound):
    step = RATE // 100
    n = len(sound) // step
    if not n or not words:
        return
    power = np.sqrt(np.mean(sound[: n * step].reshape(n, step) ** 2, axis=1))
    loud = power > np.percentile(power, 95) * 0.06
    for i, w in enumerate(words):
        a, b = min(int(w[1] * 100), n - 1), min(int(w[2] * 100), n - 1)
        if not i or words[i - 1][0][-1:] in ".,;:!?…":
            quiet = [k for k in range(a, b - 5) if not loud[k : k + 8].any()]
            a = quiet[-1] + 8 if quiet else a
        w[1] = next((k / 100 for k in range(a, b) if loud[k]), w[1])


def halts(words, sound):
    step = RATE // 100
    n = len(sound) // step
    power = np.sqrt(np.mean(sound[: n * step].reshape(n, step) ** 2, axis=1))
    loud = power > np.percentile(power, 95) * 0.04
    edges = np.flatnonzero(np.diff(loud.astype(int)))
    pauses = [(int(a) + 1, int(b) + 1) for a, b in zip(edges, edges[1:]) if loud[a] and b - a >= 12]
    marks = [bool(re.search(r"[.,;:!?…–—][\"'»”’)\]]*$", w[0])) for w in words]
    marks = [m or not bare(w[0]) for m, w in zip(marks, words[1:] + words[-1:])]
    seat = lambda a, b: min(range(len(words) - 1), key=lambda i: min(abs(words[i][2] * 100 - (a + b) / 2), abs(words[i + 1][1] * 100 - (a + b) / 2)))
    seats = [(seat(a, b), a, b) for a, b in pauses] if len(words) > 1 else []
    taken = [i for i, _, _ in seats]
    out = []
    for i, a, b in seats:
        if marks[i] or words[i + 1][0][0] in "([\"«“„–—" or b - a < 20 or taken.count(i) > 1:
            continue
        if any(0 <= k < len(words) - 1 and marks[k] and k not in taken for k in (i - 1, i + 1)):
            continue
        before = next((i - k for k in range(i - 1, -1, -1) if marks[k]), i + 1)
        after = next((k - i for k in range(i + 1, len(words)) if marks[k]), len(words) - 1 - i)
        want = 8 if min(before, after) < 3 else 35
        if b - a > want + 2:
            out.append(((a + b) / 200, (b - a - want) / 100))
    return out


def mended(path, words, cuts):
    with wave.open(path) as f:
        kind, rate, size = f.getparams(), f.getframerate(), f.getsampwidth() * f.getnchannels()
        raw = f.readframes(f.getnframes())
    parts, at = [], 0
    for middle, less in cuts:
        a, b = int((middle - less / 2) * rate) * size, int((middle + less / 2) * rate) * size
        parts.append(raw[at:a])
        at = b
    with wave.open(path, "wb") as f:
        f.setparams(kind)
        f.writeframes(b"".join(parts) + raw[at:])
    gone = lambda t: sum(max(0.0, min(less, t - (middle - less / 2))) for middle, less in cuts)
    for w in words:
        w[1], w[2] = w[1] - gone(w[1]), w[2] - gone(w[2])
    return sum(less for _, less in cuts)


def work(job):
    if "get" in job:
        return model_of("base")
    raw = subprocess.run(["ffmpeg", "-v", "error", "-protocol_whitelist", "file,pipe", "-format_whitelist", job["media"], "-i", job["sound"], "-vn", "-f", "f32le", "-ac", "1", "-ar", str(RATE), "-"], capture_output=True).stdout
    sound = np.frombuffer(raw, dtype=np.float32)
    length = len(sound) / RATE
    model = model_of(job.get("model") or "base")
    script, language = (job.get("text") or "").split(), job.get("language")
    words = None
    if script and language and length < 29.5:
        words = aligned(model, sound, script, language)
    if words is None:
        words, language = heard(model, sound, language)
        if script:
            words = spread(script, words, length)
    if not words:
        raise ValueError("no speech was heard in this file")
    if script:
        onsets(words, sound)
    more = {}
    if job.get("check"):
        parts, _ = model.transcribe(sound, language=language, beam_size=1, temperature=0.0, without_timestamps=True, condition_on_previous_text=False)
        more = {"heard": " ".join(p.text.strip() for p in parts)}
        cuts = halts(words, sound)
        if cuts:
            length -= mended(job["sound"], words, cuts)
    words = [[w, round(a, 3), round(max(a, b), 3)] for w, a, b in words]
    with open(job["json"], "w", encoding="utf-8") as f:
        json.dump({"words": words, "length": length, "language": language, **more}, f, ensure_ascii=False)


for line in sys.stdin:
    try:
        work(json.loads(line))
        said = {"ok": True}
    except Exception as e:
        said = {"error": str(e) or type(e).__name__}
    print(json.dumps(said), file=answer, flush=True)
