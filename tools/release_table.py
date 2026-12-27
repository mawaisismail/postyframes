import argparse, json, math, pathlib, re, sys

FILMS = [("words", "Only words"), ("shapes", "Many shapes"), ("world", "3D world"), ("clip", "Video clip"), ("long", "Long, with sound")]
WHAT = [("together", "Memory", "MB"), ("processor", "Processor", "s"), ("disk", "Disk", "MB"), ("time", "Time", "s")]
RUNS = 5


def limits(system):
    return {"together": 7, "processor": 5, "disk": 1, "time": 10 if system.startswith("Windows") else 5}


def load(path):
    try:
        kept = json.loads(pathlib.Path(path).read_text(encoding="utf-8"))
        here = kept["computer"]
        alike = {"films": kept["films"], "PF_CORES": kept["cores"], "system": re.sub(r"[\d.]\S*", "", here["system"]).strip(), "processor": here["processor"], "processors": here["processors"], "memory in GB": here["memory_gb"] and round(here["memory_gb"])}
        found = []
        for label, program in kept["programs"].items():
            films = {r["film"]: r for r in kept["results"] if r["program"] == label}
            found.append({"file": path, "version": program["version"].split()[-1], "films": films, "alike": alike, "computer": here, "ffmpeg": kept["ffmpeg"], "runs": kept["runs"], "warnings": kept["warnings"]})
        return found
    except (OSError, ValueError, KeyError, TypeError, AttributeError, IndexError) as why:
        sys.exit(f"{path} is not a file that tools/measure.py wrote with --json ({type(why).__name__}: {why}).")


def median(side, film, key):
    try:
        value = side["films"][film]["summary"][key]["median"]
    except (KeyError, TypeError):
        return None
    return value if type(value) in (int, float) and math.isfinite(value) and value > 0 else None


def drawn(side):
    said = [r.get("frames", "") for r in side["films"]["world"].get("runs", [])]
    return {next((w for w in ("graphics chip", "processor") if f"3D by the {w}" in s), "a way it does not name") for s in said}


def version(side):
    if not re.fullmatch(r"\d+(\.\d+)+", side["version"]):
        sys.exit(f"{side['file']} does not say which version was measured, only \"{side['version']}\".")
    return tuple(map(int, side["version"].split(".")))


def restless(side):
    here = side["computer"]
    return here["power"] == "battery" or (here["load"] or 0) > here["processors"] / 2


def number(value):
    return f"{value:.0f}" if value >= 100 else f"{value:.1f}" if value >= 10 else f"{value:.2f}"


def cell(old, new, unit, limit, doubt):
    change = (new / old - 1) * 100
    said = doubt or ("same" if abs(change) < limit else f"**{change:+.1f} %, {'worse' if change > 0 else 'better'}**")
    return f"{number(old)} → {number(new)} {unit}, {said}"


def text(old, new):
    before, after = version(old), version(new)
    if before == after:
        sys.exit(f"Both measurements are of version {old['version']}. A release is compared with the one before it.")
    if before > after:
        sys.exit(f"The first measurement is of the newer version ({old['version']}, then {new['version']}). Give the older one first.")
    apart = [f"{k}: {v}, then {new['alike'][k]}" for k, v in old["alike"].items() if v != new["alike"][k]]
    if apart:
        sys.exit("The two measurements cannot be compared. Different are " + "; ".join(apart) + ". Measure both versions on one computer.")
    missing = [f"{title} of the film '{film}' in {side['version']}" for side in (old, new) for film, _ in FILMS for key, title, _ in WHAT if median(side, film, key) is None]
    if missing:
        sys.exit("No table, because these numbers are missing: " + "; ".join(missing) + ".")
    here = new["computer"]
    limit = limits(here["system"])
    ways = drawn(old), drawn(new)
    unlike = ways[0] != ways[1] or len(ways[0]) > 1
    busy = restless(old) or restless(new)
    lines = [f"Five fixed films, v{old['version']} → v{new['version']}. Lower is better.", "", "| Film | " + " | ".join(title for _, title, _ in WHAT) + " |", "|---|" + "---|" * len(WHAT)]
    for film, name in FILMS:
        doubt = lambda key: "not comparable" if film == "world" and unlike else "not judged" if busy and key in ("processor", "time") else ""
        shown = [cell(median(old, film, key), median(new, film, key), unit, limit[key], doubt(key)) for key, _, unit in WHAT]
        lines.append(f"| {name} | " + " | ".join(shown) + " |")
    same = "; ".join(f"{title.lower()} {limit[key]} %" for key, title, _ in WHAT)
    lines += ["", f"\"same\" is a change below what two measurements of one version can differ by: {same}. Medians of {' and '.join(str(n) for n in sorted({old['runs'], new['runs']}))} runs on {here['system']}, {here['processor']}, {here['processors']} processors. Memory is the peak of all processes together, ffmpeg too; processor is their seconds added up; disk is what a render leaves behind."]
    notes = []
    if unlike:
        notes.append(f"The 3D world was not drawn the same way: by {' and '.join(sorted(ways[0]))} in v{old['version']}, by {' and '.join(sorted(ways[1]))} in v{new['version']}.")
    if busy:
        notes.append("Processor and time are not judged: the computer was busy or on battery, and there one version alone can differ by more than 20 %. Measure again on a quiet one.")
    if min(old["runs"], new["runs"]) < RUNS:
        notes.append(f"The limits for \"same\" were found with {RUNS} runs, here are fewer.")
    for key, a, b in [("ffmpeg", old["ffmpeg"], new["ffmpeg"]), ("system", old["computer"]["system"], here["system"])]:
        if a != b:
            notes.append(f"Another {key}: {a}, then {b}. That alone can change the numbers.")
    notes += dict.fromkeys(w for side in (old, new) for w in side["warnings"])
    return "\n".join(lines + [line for n in notes for line in ("", f"Note: {n}")])


def main():
    p = argparse.ArgumentParser(description="Writes the table for a release text from what tools/measure.py --json wrote: one file with both versions, or one file for each. Example: python3 tools/release_table.py measured.json")
    p.add_argument("old", help="the older version, or one file that holds both")
    p.add_argument("new", nargs="?", help="the newer version")
    a = p.parse_args()
    sides = load(a.old)
    if a.new:
        more = load(a.new)
        for path, found in ((a.old, sides), (a.new, more)):
            if len(found) != 1:
                sys.exit(f"{path} holds {len(found)} programs. Give that file alone, or two files with one program each.")
        sides += more
    if len(sides) != 2:
        sys.exit(f"{a.old} holds {len(sides)} program, a table needs two versions. Give a second file.")
    sys.stdout.reconfigure(encoding="utf-8")
    print(text(*sides))


if __name__ == "__main__":
    main()
