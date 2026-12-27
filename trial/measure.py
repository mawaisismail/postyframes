import json, os, re, subprocess, sys, time, unicodedata, statistics as st
import numpy as np
import soundfile as sf
from faster_whisper import WhisperModel

LINES = {
 "en": ["Order ahead, and skip the line.", "Your coffee is ready before you arrive, and it is still hot."],
 "de": ["Bestell voraus und spar dir die Schlange.", "Dein Kaffee ist fertig, bevor du kommst, und er ist noch heiß."],
 "hi": ["आज ही ऑर्डर करें, और लाइन में लगने से बचें।", "आपकी कॉफ़ी आपके आने से पहले तैयार है, और वह अभी भी गरम है।", "हर सुबह हम ताज़ी रोटी बनाते हैं और उसे आपके घर तक पहुँचाते हैं।", "यह छोटा सा जहाज़ समुद्र के पार जाता है, चाहे हवा कितनी भी तेज़ हो।"],
 "ur": ["آج ہی آرڈر کریں، اور قطار میں لگنے سے بچیں۔", "آپ کی کافی آپ کے آنے سے پہلے تیار ہے، اور وہ اب بھی گرم ہے۔", "ہر صبح ہم تازہ روٹی بناتے ہیں اور اسے آپ کے گھر تک پہنچاتے ہیں۔", "یہ چھوٹا سا جہاز سمندر کے پار جاتا ہے، چاہے ہوا کتنی ہی تیز ہو۔"],
 "ar": ["اطلب الآن، ولا تنتظر في الطابور.", "قهوتك جاهزة قبل أن تصل، وما زالت ساخنة.", "كل صباح نخبز خبزا طازجا ونوصله إلى باب بيتك.", "هذه السفينة الصغيرة تعبر البحر، مهما كانت الرياح قوية."],
 "tr": ["Şimdi sipariş ver, sırada bekleme.", "Kahven sen gelmeden hazır ve hâlâ sıcak."],
 "ru": ["Закажите заранее и не стойте в очереди.", "Ваш кофе готов ещё до того, как вы придёте."],
 "ko": ["미리 주문하고 줄을 서지 마세요.", "커피는 도착하기 전에 준비되고 아직 따뜻합니다."],
 "zh": ["提前下单，不用排队。", "你到之前，咖啡已经准备好了，而且还是热的。"],
}
MEDIA = "wav"
os.makedirs("out", exist_ok=True)
def worker(tool):
    return subprocess.Popen(["uv", "run", "-q", "tools/" + tool], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
def ask(w, job):
    t = time.time(); w.stdin.write(json.dumps(job) + "\n"); w.stdin.flush()
    a = json.loads(w.stdout.readline() or '{"error":"stopped"}'); return time.time() - t, a
def bare(s):
    return "".join(c for c in unicodedata.normalize("NFKC", s).lower() if unicodedata.category(c)[0] in "LN" or unicodedata.category(c) == "Mc")
def far(a, b):
    p = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        q = [i]
        for j, y in enumerate(b, 1): q.append(min(p[j] + 1, q[-1] + 1, p[j-1] + (x != y)))
        p = q
    return p[-1] / max(1, len(a))
speak, hear = worker("speak.py"), worker("hear.py")
print("load speak", ask(speak, {"get": 1}), flush=True); print("load hear", ask(hear, {"get": 1}), flush=True)
big = WhisperModel("large-v3-turbo", device="cpu", compute_type="int8")
print("| lang | speaker | s sound | s to speak | times real time | s to find words | error, base | error, large-v3-turbo | word starts apart, median ms | worst ms |\n|---|---|---|---|---|---|---|---|---|---|", flush=True)
for lang, lines in LINES.items():
    for who in ("en-woman", "en-man", "it-woman") if lang in ("hi", "ur", "ar") else ("en-woman",):
        shape = np.frombuffer(open(f"assets/voices/{who}.bin", "rb").read(), "<f4").tolist()
        T = dict(sound=0, speak=0, hear=0); small, large, gaps, bad = [], [], [], []
        for k, text in enumerate(lines):
            wav, js = f"out/{lang}-{who}-{k}.wav", f"out/{lang}-{who}-{k}.json"
            s, a = ask(speak, {"voice": shape, "lang": lang, "variety": None, "text": text, "take": 0, "pace": 1.0, "wav": wav})
            if "error" in a: bad.append(a["error"]); continue
            T["sound"] += sf.info(wav).duration; T["speak"] += s
            h, a = ask(hear, {"sound": wav, "json": js, "media": MEDIA, "text": text, "language": lang, "check": True})
            if "error" in a: bad.append(a["error"]); continue
            T["hear"] += h; got = json.load(open(js))
            parts, _ = big.transcribe(np.frombuffer(subprocess.run(['ffmpeg','-v','error','-i',wav,'-f','f32le','-ac','1','-ar','16000','-'],capture_output=True).stdout,np.float32), language=lang, word_timestamps=True); words = [w for p in parts for w in p.words]
            said = "".join(w.word for w in words)
            small.append(far(bare(text), bare(got["heard"]))); large.append(far(bare(text), bare(said)))
            ref = [w for w in words if bare(w.word)]
            if len(ref) == len(got["words"]): gaps += [abs(a[1] - b.start) * 1000 for a, b in zip(got["words"], ref)]
            print("   ", lang, who, k, "|", text, "|", said, flush=True)
        f = lambda x: f"{100 * st.mean(x):.1f}%" if x else "-"
        print(f"| {lang} | {who} | {T['sound']:.1f} | {T['speak']:.1f} | {T['sound'] / max(.01, T['speak']):.1f} | {T['hear']:.1f} | {f(small)} | {f(large)} | {st.median(gaps) if gaps else -1:.0f} | {max(gaps, default=-1):.0f} | {bad or ''}", flush=True)
