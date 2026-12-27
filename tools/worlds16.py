import pathlib, sys

SETS = [("meadow", "day"), ("forest", "day"), ("living-room", "soft"), ("kitchen", "soft"), ("stage", "soft"), ("cafe-table", "day"), ("desk", "soft"), ("street", "day"), ("beach", "day"), ("lake", "day"), ("terrace", "night"), ("workshop", "soft")]
THINGS = ["cup", "chair", "suitcase", "kettle", "book", "gift", "bottle", "plant", "laptop", "vase", "scooter", "car", "clock", "candle", "headphones", "camera"]
to, wide, high = pathlib.Path(sys.argv[1]), *sys.argv[2].split("x")


def world(k, thing, angle):
    name, light = SETS[k % 12]
    return f'<world light="{light}" style="position: absolute; inset: 0px"><set name="{name}"/><thing name="{thing}" id="it"/><shot on="it" move="orbit" by="20" angle="{angle}" height="12" clear="top 25%"/></world>'


KINDS = {
    "same": lambda i: world(1, "chair", 10),
    "shots": lambda i: world(1, "chair", 10 + 3 * i),
    "four": lambda i: world(1 + i % 4, THINGS[i % 4], 10 + 3 * i),
    "different": lambda i: world(i, THINGS[i], 10),
}
KINDS["long"] = KINDS["different"]
for kind, make in KINDS.items():
    long = 8 if kind == "long" else 1
    scenes = "\n".join(f'<scene id="s{i}" duration="{long}s" style="padding: 0px">{make(i)}</scene>' for i in range(16))
    (to / kind).mkdir(parents=True, exist_ok=True)
    (to / kind / "film.html").write_text(f'<film width="{wide}" height="{high}" fps="12">\n{scenes}\n</film>\n')
