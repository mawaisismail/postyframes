# /// script
# requires-python = ">=3.10,<3.13"
# dependencies = ["kokoro==0.9.4", "soundfile", "numpy", "pip"]
# [tool.uv]
# exclude-newer = "2026-12-01T00:00:00Z"
# ///
import atexit, json, os, re, shutil, sys, tempfile

os.environ.setdefault("HF_HUB_DISABLE_XET", "1")
answer = os.fdopen(os.dup(1), "w", encoding="utf-8")
os.dup2(2, 1)
import numpy as np
import soundfile as sf
import espeakng_loader
from huggingface_hub import hf_hub_download


def near():
    far = espeakng_loader.get_data_path()
    if len(os.fsencode(far)) < 110:
        return
    place = tempfile.mkdtemp(prefix="pf", dir=os.environ.get("PF_SHORT") or None)
    atexit.register(shutil.rmtree, place, True)
    short = os.path.join(place, "d")
    shutil.copytree(far, short, ignore=lambda _, names: [n for n in names if n.endswith("_dict") and n != "en_dict"])
    espeakng_loader.get_data_path = lambda: short


near()
from kokoro import KModel, KPipeline

if os.environ.get("HF_HUB_OFFLINE"):
    import spacy.cli

    def closed(name, *_, **__):
        raise RuntimeError(f"the language model {name} is not here, and offline mode fetches nothing")

    spacy.cli.download = closed

HOME = "hexgrad/Kokoro-82M"
KNOWN = "f3ff3571791e39611d31c381e3a41a3af07b4987"
kept = {}


def piece(name):
    try:
        return hf_hub_download(HOME, name, revision=KNOWN, local_files_only=True)
    except Exception:
        return hf_hub_download(HOME, name, revision=KNOWN)


def pipe_of(speaker):
    accent = "b" if speaker.startswith("b") else "a"
    if "model" not in kept:
        kept["model"] = KModel(repo_id=HOME, config=piece("config.json"), model=piece("kokoro-v1_0.pth")).eval()
    if accent not in kept:
        kept[accent] = KPipeline(lang_code=accent, repo_id=HOME, model=kept["model"])
    return kept[accent]


def work(job):
    if "get" in job:
        for speaker in job["get"]:
            piece(f"voices/{speaker}.pt")
            pipe_of(speaker)
        return
    parts, words, at = [], [], 0.0
    for r in pipe_of(job["speaker"])(job["text"], voice=piece(f"voices/{job['speaker']}.pt"), speed=job.get("speed", 1.0)):
        a = r.audio.numpy()
        for t in r.tokens or []:
            if t.start_ts is not None and re.search(r"\w", t.text):
                words.append([t.text, round(at + t.start_ts, 3), round(at + (t.end_ts or t.start_ts), 3)])
        parts.append(a)
        at += len(a) / 24000
    if not parts:
        raise ValueError("the voice had nothing to say")
    sf.write(job["wav"], np.concatenate(parts), 24000)
    with open(job["json"], "w", encoding="utf-8") as f:
        json.dump({"words": words, "length": at}, f, ensure_ascii=False)


for line in sys.stdin:
    try:
        work(json.loads(line))
        said = {"ok": True}
    except Exception as e:
        said = {"error": str(e) or type(e).__name__}
    print(json.dumps(said), file=answer, flush=True)
