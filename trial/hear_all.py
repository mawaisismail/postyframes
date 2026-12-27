import glob, json, os, statistics as st, subprocess, time, unicodedata
import numpy as np, soundfile as sf
from faster_whisper import WhisperModel
LINES = ["اطلب الآن، ولا تنتظر في الطابور.", "قهوتك جاهزة قبل أن تصل، وما زالت ساخنة.", "كل صباح نخبز خبزا طازجا ونوصله إلى باب بيتك.", "هذه السفينة الصغيرة تعبر البحر، مهما كانت الرياح قوية.", "تطبيق واحد لكل فواتيرك.", "نصلح دراجتك وأنت في العمل.", "صورك تبقى معك، على هاتفك أنت.", "تعلم لغة جديدة، خمس دقائق كل يوم.", "حمل التطبيق وابدأ اليوم.", "السعر عشرون دولارا في الشهر، دون أي التزام."]
def worker(tool): return subprocess.Popen(["uv", "run", "-q", "tools/" + tool], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
def ask(w, job):
    t = time.time(); w.stdin.write(json.dumps(job) + "\n"); w.stdin.flush()
    return time.time() - t, json.loads(w.stdout.readline() or '{"error":"stopped"}')
def bare(s):
    s = "".join(c for c in unicodedata.normalize("NFKD", s) if unicodedata.category(c)[0] in "LN" and c != "ـ")
    return s.replace("ى", "ي").replace("ة", "ه")
def far(a, b):
    p = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        q = [i]
        for j, y in enumerate(b, 1): q.append(min(p[j] + 1, q[-1] + 1, p[j-1] + (x != y)))
        p = q
    return p[-1] / len(a)
def pitch(x, r):
    out, n = [], int(r * .04)
    top = np.sqrt((x ** 2).mean())
    for i in range(0, len(x) - 2 * n, n):
        a = x[i:i + 2 * n]; a = a - a.mean()
        if np.sqrt((a ** 2).mean()) < top: continue
        c = np.correlate(a, a, "full")[len(a) - 1:]; lo, hi = int(r / 350), int(r / 65); k = lo + int(np.argmax(c[lo:hi]))
        if c[k] > .5 * c[0]: out.append(r / k)
    return round(st.median(out)) if out else 0
speak, hear = worker("speak.py"), worker("hear.py")
ask(speak, {"get": 1}); ask(hear, {"get": 1})
big = WhisperModel("large-v3-turbo", device="cpu", compute_type="int8")
sound = lambda f: np.frombuffer(subprocess.run(["ffmpeg", "-v", "error", "-i", f, "-f", "f32le", "-ac", "1", "-ar", "16000", "-"], capture_output=True).stdout, np.float32)
log = []
for f in sorted(glob.glob("out/ar-*.bin")) + ["assets/voices/en-woman.bin", "assets/voices/en-man.bin"]:
    name = os.path.basename(f)[:-4]; shape = np.frombuffer(open(f, "rb").read(), "<f4").tolist()
    for variety in ("ar-MSA", None):
        e, eb, hz, secs = [], [], [], 0
        for k, text in enumerate(LINES):
            wav, js = f"out/say-{name}-{variety}-{k}.wav", "out/t.json"
            _, a = ask(speak, {"voice": shape, "lang": "ar", "variety": variety, "text": text, "take": 0, "pace": 1.0, "wav": wav})
            if "error" in a: print(name, k, a); continue
            _, b = ask(hear, {"sound": wav, "json": js, "media": "wav", "text": text, "language": "ar", "check": True})
            if "error" in b: print(name, k, b); continue
            got = json.load(open(js)); x = sound(wav); secs += len(x) / 16000
            said = " ".join(p.text.strip() for p in big.transcribe(x, language="ar")[0])
            e.append(far(bare(text), bare(said))); eb.append(far(bare(text), bare(got["heard"]))); hz.append(pitch(x, 16000))
            log.append([name, variety, text, got["heard"], said])
            if e[-1] > .1: print("    far off:", name, variety, "|", text, "|", said)
        print(f"| {name} | {variety} | {secs:.1f} s | strong {100 * st.mean(e):.1f}% worst {100 * max(e):.0f}% | base {100 * st.mean(eb):.1f}% worst {100 * max(eb):.0f}% | pitch {st.median(hz)} Hz |", flush=True)
json.dump(log, open("out/heard.json", "w"), ensure_ascii=False, indent=0)
