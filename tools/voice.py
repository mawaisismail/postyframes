# /// script
# requires-python = ">=3.10,<3.13"
# dependencies = ["kokoro==0.9.4", "soundfile", "numpy", "pip"]
# [tool.uv]
# exclude-newer = "2026-12-01T00:00:00Z"
# ///
import glob, json, os, re, sys

os.environ.setdefault("HF_HUB_DISABLE_XET", "1")
job = json.load(sys.stdin)
home = os.environ.get("HF_HUB_CACHE") or os.path.join(os.environ.get("HF_HOME") or os.path.expanduser("~/.cache/huggingface"), "hub")
for kept in glob.glob(os.path.join(home, "models--hexgrad--Kokoro-82M", "snapshots", "*")):
    if all(os.path.exists(os.path.join(kept, f)) for f in ("config.json", "kokoro-v1_0.pth", f"voices/{job['speaker']}.pt")):
        os.environ.setdefault("HF_HUB_OFFLINE", "1")
import numpy as np
import soundfile as sf
from kokoro import KPipeline

pipe = KPipeline(lang_code="b" if job["speaker"].startswith("b") else "a", repo_id="hexgrad/Kokoro-82M")
for item in job["lines"]:
    parts, words, at = [], [], 0.0
    for r in pipe(item["text"], voice=job["speaker"], speed=item.get("speed", 1.0)):
        a = r.audio.numpy()
        for t in r.tokens or []:
            if t.start_ts is not None and re.search(r"\w", t.text):
                words.append([t.text, round(at + t.start_ts, 3), round(at + (t.end_ts or t.start_ts), 3)])
        parts.append(a)
        at += len(a) / 24000
    if not parts:
        sys.exit("the voice had nothing to say")
    sf.write(item["wav"], np.concatenate(parts), 24000)
    json.dump({"words": words, "length": at}, open(item["json"], "w"))
