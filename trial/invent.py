import sys, time, os, resource
import numpy as np, soundfile as sf, torch
from huggingface_hub import snapshot_download
from voxcpm import VoxCPM
os.makedirs("out", exist_ok=True)
where = snapshot_download("openbmb/VoxCPM2", revision="7936080b41163874f38610f46f438e2c0757f9fd")
t = time.time()
m = VoxCPM(where, zipenhancer_model_path=None, enable_denoiser=False, optimize=False, device="cpu")
print("loaded in", round(time.time() - t), "s", flush=True)
WHO = {
 "woman": "(An invented Arabic woman, about thirty five, warm clear low voice, calm narrator, Modern Standard Arabic, studio recording, medium pace)",
 "man": "(An invented Arabic man, about forty, warm deep clear voice, calm narrator, Modern Standard Arabic, studio recording, medium pace)",
}
TEXT = "في الصباح الباكر تفتح المدينة أبوابها، ويخرج الناس إلى أعمالهم. نشرب القهوة معا، ثم نبدأ يوما جديدا مليئا بالأفكار الجميلة والعمل المفيد."
for who, what in WHO.items():
    for seed in (11, 22, 33):
        t = time.time(); torch.manual_seed(seed); np.random.seed(seed)
        x = m.generate(text=what + TEXT, cfg_value=2.0, inference_timesteps=10, max_len=160)
        sf.write(f"out/design-{who}-{seed}.wav", x, m.tts_model.sample_rate)
        print(who, seed, "sound", round(len(x) / m.tts_model.sample_rate, 1), "s made in", round(time.time() - t), "s; peak memory MB", resource.getrusage(resource.RUSAGE_SELF).ru_maxrss // 1024, flush=True)
