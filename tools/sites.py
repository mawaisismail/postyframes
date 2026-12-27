import collections, re, subprocess, sys

lines = open(sys.argv[1]).read().split("\n")
_, use, total, base = lines[0].split()
print("SITES in use", use, "tracked", total)
rows = [l.split() for l in lines[1:] if l]
base = int(base, 16)
ads = sorted({a for r in rows for a in r[2:]})
far = [a for a in ads if 0 <= int(a, 16) - base < 1 << 30]
out = subprocess.run(["addr2line", "-a", "-i", "-f", "-C", "-e", sys.argv[2]], input="\n".join(hex(int(a, 16) - base - 1) for a in far), capture_output=True, text=True).stdout.split("\n")
names, now, i = {}, None, 0
back = {int(a, 16) - base - 1: a for a in far}
while i < len(out):
    if re.fullmatch(r"0x[0-9a-f]+", out[i]):
        now = back[int(out[i], 16)]
        names[now] = []
        i += 1
        continue
    if i + 1 < len(out) and now:
        names[now].append((out[i], out[i + 1]))
    i += 2
sizes, counts = collections.Counter(), collections.Counter()
for r in rows:
    own = []
    for a in r[2:]:
        for name, at in names.get(a, []):
            m = re.search(r"/src/(\w+\.rs):(\d+)", at)
            if m and "/rustc/" not in at and ".cargo" not in at and m[1] != "room.rs":
                own.append(f"{m[1]}:{m[2]}")
    key = " < ".join(own[:5]) or "other: " + " < ".join(n[0][0][-40:] for n in [names.get(a) for a in r[2:]] if n)[:200]
    sizes[key] += int(r[0])
    counts[key] += int(r[1])
for k, v in sizes.most_common(30):
    print(f"SITES {v / 1048576:7.1f} MB {counts[k]:4} {k}")
