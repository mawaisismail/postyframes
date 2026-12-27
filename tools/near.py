"""Build only the test programs that hold the wanted tests, run them, and say so when a name ran nothing.

python3 tools/near.py ramp a_clip_slows
"""
import difflib
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TEST = re.compile(r"#\[test\](?:\s*#\[[^\n]*\])*\s*(?:pub )?fn (\w+)")
RAN = re.compile(r"^test (\S+)(?: - should panic)? \.\.\. (?!ignored)", re.M)


def modules(file):
    return set(re.findall(r"^(?:pub )?mod (\w+)", file.read_text(), re.M)) if file.exists() else set()


def known(root):
    found = []
    web = modules(root / "src/web.rs") - modules(root / "src/main.rs")
    for file in sorted((root / "tests").glob("*.rs")):
        found += [(f"--test {file.stem}", name) for name in TEST.findall(file.read_text())]
    for file in sorted((root / "src").rglob("*.rs")):
        parts = file.relative_to(root / "src").with_suffix("").parts
        program = "--lib" if parts[0] in web | {"web"} else "--bin postyframes"
        found += [(program, "::".join([*parts, "tests", name])) for name in TEST.findall(file.read_text())]
    return found


def pick(names, tests):
    programs, missing = [], []
    for name in names:
        hits = [program for program, path in tests if name in path]
        if not hits:
            missing.append(name)
        programs += hits
    return list(dict.fromkeys(programs)), missing


def close(name, tests):
    short = {path.split("::")[-1] for _, path in tests}
    long = name.count("_") + 1
    likeness = {}
    for whole in short:
        words = whole.split("_")
        pieces = ["_".join(words[i:i + long]) for i in range(max(1, len(words) - long + 1))]
        likeness[whole] = max(difflib.SequenceMatcher(None, piece, name).ratio() for piece in pieces)
    return [w for w in sorted(short, key=lambda w: (-likeness[w], w)) if likeness[w] > 0.6][:3]


def unrun(names, output):
    ran = RAN.findall(output)
    return [name for name in names if not any(name in path for path in ran)]


def main(words, root=ROOT):
    names = [w for w in words if not w.startswith("--")]
    options = [w for w in words if w.startswith("--")]
    tests = known(root)
    programs, missing = pick(names, tests)
    for name in missing:
        print(f"No test has \"{name}\" in its name. Close to it: {', '.join(close(name, tests)) or 'nothing'}")
    if missing or not names:
        print("Nothing was built.")
        return 1
    print(f"Test programs built: {', '.join(programs)}", flush=True)
    args = [part for program in programs for part in program.split()]
    run = subprocess.Popen(["cargo", "test", "--release", "--locked", "--no-fail-fast", *args, "--", *names, *options], cwd=root, stdout=subprocess.PIPE, text=True, errors="replace")
    output = []
    for line in run.stdout:
        print(line, end="", flush=True)
        output.append(line)
    code = run.wait()
    if RAN.search("".join(output)) and os.environ.get("GITHUB_OUTPUT"):
        with open(os.environ["GITHUB_OUTPUT"], "a") as told:
            told.write("built=yes\n")
    idle = unrun(names, "".join(output))
    for name in idle:
        print(f"No test with \"{name}\" in its name ran.")
    print(f"Test programs built: {', '.join(programs)}. {'Red' if code or idle else 'Green'}.")
    return code or (1 if idle else 0)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
