# /// script
# requires-python = ">=3.10,<3.13"
# dependencies = ["faster-whisper>=1.1,<2", "numpy"]
# [tool.uv]
# exclude-newer = "2026-12-01T00:00:00Z"
# ///
import json, os, subprocess, sys

os.environ.setdefault("HF_HUB_DISABLE_XET", "1")
job = json.load(sys.stdin)
import numpy as np
from faster_whisper import WhisperModel

raw = subprocess.run(["ffmpeg", "-v", "error", "-protocol_whitelist", "file,pipe", "-format_whitelist", job["media"], "-i", job["sound"], "-vn", "-f", "f32le", "-ac", "1", "-ar", "16000", "-"], capture_output=True).stdout
sound = np.frombuffer(raw, dtype=np.float32)

name = job.get("model") or "base"
try:
    model = WhisperModel(name, device="cpu", compute_type="int8", local_files_only=True)
except Exception:
    model = WhisperModel(name, device="cpu", compute_type="int8")
parts, info = model.transcribe(sound, language=job.get("language"), word_timestamps=True, vad_filter=True)
words = []
for w in (w for p in parts for w in p.words or [] if w.word.strip()):
    if words and not w.word.startswith(" ") and info.language not in ("zh", "ja", "th"):
        words[-1][0] += w.word.strip()
        words[-1][2] = round(w.end, 3)
    else:
        words.append([w.word.strip(), round(w.start, 3), round(w.end, 3)])
if not words:
    sys.exit("no speech was heard in this file")
json.dump({"words": words, "length": info.duration, "language": info.language}, open(job["json"], "w"), ensure_ascii=False)
