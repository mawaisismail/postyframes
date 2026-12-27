import glob, os, numpy as np
from huggingface_hub import snapshot_download
from pokka import PokkaTTS
d = snapshot_download("bgub/pokka", revision="b446ce463298e0b45565b8885c6ab5d74b5e141e", allow_patterns=["pokka-q8/*"])
m = PokkaTTS.from_pretrained(os.path.join(d, "pokka-q8"), backend="cpu")
for f in sorted(glob.glob("out/design-*.wav")):
    v = np.asarray(m.encode_voice(f, max_seconds=10.0), dtype="<f4").reshape(-1, 32)
    open(f.replace("design", "ar").replace(".wav", ".bin"), "wb").write(v.tobytes()); print(f, v.shape)
