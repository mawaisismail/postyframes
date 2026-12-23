import argparse, os, random, subprocess

p = argparse.ArgumentParser(description="Writes a long film from made-up data, to measure render speed. Example: python3 tools/longfilm.py tmp/long --scenes 15 --kind mixed")
p.add_argument("dir")
p.add_argument("--scenes", type=int, default=15)
p.add_argument("--kind", choices=["2d", "mixed"], default="mixed")
p.add_argument("--fps", type=int, default=30)
p.add_argument("--each", type=float, default=4.5)
p.add_argument("--name", default="film.html")
a = p.parse_args()
os.makedirs(a.dir, exist_ok=True)
rnd = random.Random(7)


def ffmpeg(name, args):
    out = os.path.join(a.dir, name)
    if not os.path.exists(out):
        subprocess.run(["ffmpeg", "-v", "error", "-y", *args, out], check=True)


for i in range(3):
    ffmpeg(f"photo{i}.jpg", ["-f", "lavfi", "-i", f"mandelbrot=s=2400x1350:start_scale={0.02 / (i + 1)}:start_x={-0.743 - i * 0.004}:start_y=0.131:maxiter=300", "-frames:v", "1", "-q:v", "2"])
ffmpeg("clip.mp4", ["-f", "lavfi", "-i", "mandelbrot=s=1280x720:r=30:start_scale=0.4:end_scale=0.05:end_pts=150", "-t", "5", "-pix_fmt", "yuv420p", "-c:v", "libx264", "-crf", "20"])

COLORS = [("#12263a", "#f4f1de", "#e07a5f"), ("#f4efe6", "#1c1a17", "#c8421f"), ("#0f3d3e", "#fdf6e3", "#ffb627"), ("#2b2d42", "#edf2f4", "#ef8354"), ("#fdf0d5", "#003049", "#c1121f")]
WORDS = "Orders Refunds Visits Trials Returns Bookings Reviews Repairs Tickets Uploads".split()
TOWNS = "Lisbon Oslo Turin Ghent Porto Malmo Graz Bern Leeds Nantes".split()
THINGS = ["scooter", "desk-lamp", "camera", "guitar"]
SETS = ["living-room", "stage", "desk", "terrace"]


def title(i):
    return f'''<div class="glow" style="background: radial-gradient(circle at 70% 30%, var(--accent), transparent 60%); animation: drift 6s infinite"></div>
<p class="kick" at="0.2s">Chapter {i + 1}</p>
<h1 class="big" split="words" stagger="0.12s" style="animation: rise 0.7s both">{rnd.choice(WORDS)} in {rnd.choice(TOWNS)} grew {rnd.randint(12, 88)} percent</h1>
<p class="sub" at="1.4s">Numbers from the week of {rnd.randint(1, 28)} March, counted twice.</p>'''


def chart(i):
    rows = "".join(f'<div class="row" style="top: {330 + k * 118}px"><p class="lab">{t}</p><div class="bar" style="width: {rnd.randint(300, 1150)}px; animation: stretch 0.9s {0.2 + k * 0.15:.2f}s soft both; transform-origin: 0% 50%"></div></div>' for k, t in enumerate(rnd.sample(TOWNS, 5)))
    return f'<h1 class="head">{rnd.choice(WORDS)} by town</h1><div class="card"></div>{rows}'


def photo(i):
    return f'''<img src="photo{i % 3}.jpg" style="position: absolute; left: 0px; top: 0px; width: 1920px; height: 1080px; object-fit: cover; animation: zoom {a.each}s linear"/>
<div class="shade"></div><h1 class="low" at="0.4s">What {rnd.choice(TOWNS)} looks like from above</h1>'''


def footage(i):
    return f'''<div class="glow" style="background: linear-gradient(135deg, var(--accent), transparent 70%)"></div>
<video src="clip.mp4" loop style="position: absolute; left: 90px; top: 160px; width: 1180px; height: 760px; object-fit: cover; border-radius: 36px; box-shadow: 0px 40px 90px rgba(0,0,0,0.45)"></video>
<h1 class="side" at="0.3s">{rnd.choice(WORDS)} on film</h1><p class="sidenote" at="1s">Recorded in {rnd.choice(TOWNS)}, shown at normal speed.</p>'''


def world(i):
    return f'''<world light="{'day' if i % 2 else 'soft'}" fov="34" style="position: absolute; inset: 0px"><set name="{SETS[i // 5 % len(SETS)]}"/><thing name="{THINGS[i // 5 % len(THINGS)]}" id="it"/>
<shot on="it" move="orbit" by="30" angle="12" height="12" fill="0.75" clear="top 30%"/></world><h1 class="head">The {THINGS[i // 5 % len(THINGS)]}, up close</h1>'''


def draw(i):
    dots = "".join(f'<circle cx="{{{120 + k * 90} + 14*sin(t*2 + {k})}}" cy="{{{300 - 9 * k} - 40*sin(t*1.6 + {k * 0.6})}}" r="{14 + k % 4 * 5}" fill="currentColor" opacity="{{ramp(t, {k * 0.1:.1f}, {k * 0.1 + 0.6:.1f})}}"/>' for k in range(18))
    return f'''<h1 class="head">{rnd.choice(WORDS)}, week by week</h1><svg viewBox="0 0 1800 560" style="position: absolute; left: 60px; top: 340px; width: 1800px">
<path d="M60 480C300 460 420 300 640 330S980 120 1200 180S1560 60 1740 40" fill="none" stroke="currentColor" stroke-width="10" stroke-linecap="round" style="animation: draw 2.4s soft both"/>{dots}</svg>'''


plan = [title, chart, photo, footage, world if a.kind == "mixed" else draw]
enters = ["fade 0.5s", "push 0.6s", "wipe 0.5s", "cut", "slide 0.6s"]
out = [f'<film width="1920" height="1080" fps="{a.fps}">', '''<style>
film { font-family: "Bricolage Grotesque" }
p, h1 { margin: 0px }
.glow { position: absolute; inset: 0px; opacity: 0.5 }
.kick { position: absolute; left: 120px; top: 190px; font-size: 52px; font-weight: 700; color: var(--accent) }
.big { position: absolute; left: 120px; top: 290px; width: 1500px; font-size: 150px; line-height: 1; font-weight: 800 }
.sub { position: absolute; left: 120px; top: 860px; font-size: 54px }
.head { position: absolute; left: 120px; top: 90px; width: 1680px; font-size: 110px; line-height: 1; font-weight: 800 }
.card { position: absolute; left: 80px; top: 280px; width: 1760px; height: 680px; border-radius: 40px; background: rgba(255,255,255,0.12); box-shadow: 0px 30px 80px rgba(0,0,0,0.3) }
.row { position: absolute; left: 140px; width: 1600px; height: 90px }
.lab { position: absolute; left: 0px; top: 12px; font-size: 50px; font-weight: 700 }
.bar { position: absolute; left: 300px; top: 6px; height: 74px; border-radius: 16px; background: var(--accent) }
.shade { position: absolute; left: 0px; top: 620px; width: 1920px; height: 460px; background: linear-gradient(0deg, rgba(0,0,0,0.8), transparent) }
.low { position: absolute; left: 120px; top: 800px; width: 1680px; font-size: 110px; line-height: 1; font-weight: 800; color: #ffffff }
.side { position: absolute; left: 1340px; top: 260px; width: 500px; font-size: 100px; line-height: 1; font-weight: 800 }
.sidenote { position: absolute; left: 1340px; top: 700px; width: 480px; font-size: 48px }
</style>''']
for i in range(a.scenes):
    bg, ink, accent = COLORS[i % len(COLORS)] if i % 5 else COLORS[i // 5 % len(COLORS)]
    enter = "" if i == 0 else f' enter="{enters[i % len(enters)]}"'
    out.append(f'<scene id="s{i}" duration="{a.each}s"{enter} style="background: {bg}; color: {ink}; --accent: {accent}">\n{plan[i % len(plan)](i)}\n</scene>')
out.append("</film>\n")
open(os.path.join(a.dir, a.name), "w").write("\n".join(out))
print(os.path.join(a.dir, a.name))
