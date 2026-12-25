import json
import os
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PART = "cutout" in sys.argv[1:]
PLACE = ROOT / "cutout" if PART else ROOT
OUT = PLACE / "THIRD-PARTY.txt" if PART else ROOT / "licenses/THIRD-PARTY.txt"
OWN = "postyframes-cutout" if PART else "postyframes"
KEPT = ROOT / "tools/licences"
TARGETS = {
    "aarch64-apple-darwin": "macOS Apple",
    "x86_64-apple-darwin": "macOS Intel",
    "x86_64-unknown-linux-gnu": "Linux",
    "x86_64-pc-windows-msvc": "Windows",
    "wasm32-unknown-unknown": "browser",
}
if PART:
    del TARGETS["wasm32-unknown-unknown"]
PERMISSIVE = {"MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "0BSD", "ISC", "Zlib", "Unlicense", "Unicode-3.0"}
SOURCE_OFFERED = {"MPL-2.0"}
KEPT_TEXT = {
    "block2": "objc2.txt",
    "objc2": "objc2.txt",
    "objc2-encode": "objc2.txt",
    "objc2-foundation": "objc2.txt",
    "openh264": "openh264.txt",
    "openh264-sys2": "openh264.txt",
    "rquickjs-core": "rquickjs.txt",
    "rquickjs-sys": "rquickjs.txt",
    "taffy": "taffy.txt",
}
INSIDE = {"openh264-sys2": {"upstream/LICENSE"}, "rquickjs-sys": {"quickjs/LICENSE"}}
NOT_SHIPPED = {"openh264-sys2": {"tests/reference/BINARY_LICENSE.txt"}, "rquickjs-sys": {"vendor/wasi-libc/NOTICE.md"}}
NAMED = re.compile(r"licen[sc]e|copying|copyright|notice|(^|/)ofl", re.I)
CODE = (".rs", ".snap", ".toml", ".json", ".py")
LINE = "=" * 78


def cargo(*words):
    return subprocess.run(["cargo", *words], cwd=PLACE, stdout=subprocess.PIPE, encoding="utf-8", check=True).stdout


def read(path):
    text = path.read_bytes().decode("utf-8", "replace").replace("\r\n", "\n").lstrip("\ufeff")
    return "\n".join(line.rstrip() for line in text.split("\n")).strip("\n")


def shipped():
    known = {(p["name"], p["version"]): p for p in json.loads(cargo("metadata", "--format-version", "1", "--locked"))["packages"]}
    found = defaultdict(set)
    for target, system in TARGETS.items():
        tree = cargo("tree", "--locked", "-e", "normal,no-proc-macro", "--target", target, "--prefix", "none", "-f", "{p}")
        for words in map(str.split, tree.splitlines()):
            if words and words[0] != OWN:
                found[words[0], words[1][1:]].add(system)
    return [(known[key], found[key]) for key in sorted(found)]


def choices(licence):
    parts = licence.replace("/", " OR ").replace("(", "").replace(")", "").split(" AND ")
    return [set(part.strip().split(" OR ")) for part in parts]


def texts(crate, faults):
    name = crate["name"]
    folder = Path(crate["manifest_path"]).parent
    files = {p.relative_to(folder).as_posix() for p in folder.rglob("*") if p.is_file() and not p.name.endswith(CODE)}
    files = {f for f in files if NAMED.search(f)}
    nested = {f for f in files if "/" in f}
    unknown = nested - INSIDE.get(name, set()) - NOT_SHIPPED.get(name, set())
    if unknown:
        faults.append(f"{name}: say in INSIDE or NOT_SHIPPED what these are: {', '.join(sorted(unknown))}")
    found = [read(folder / f) for f in sorted(files - NOT_SHIPPED.get(name, set()))]
    if files - nested:
        return found, ""
    if name in KEPT_TEXT:
        return [read(KEPT / KEPT_TEXT[name]), *found], ""
    ids = choices(crate["license"])
    if len(ids) == 1 and "Apache-2.0" in ids[0]:
        return [read(ROOT / "LICENSE"), *found], "used under Apache-2.0"
    if ids == [{"MPL-2.0"}]:
        return found, "MPL-2.0"
    faults.append(f"{name}: {crate['license']}, and no text. Put the text of its repository into tools/licences")
    return found, ""


def make():
    faults, rows, groups, order = [], [], {}, []
    public = None
    crates = shipped()

    def add(text, owner):
        key = " ".join(text.split()).lower()
        if key not in groups:
            groups[key] = (text, [])
            order.append(key)
        if owner not in groups[key][1]:
            groups[key][1].append(owner)

    waiting = []
    for crate, systems in crates:
        label = f"{crate['name']} {crate['version']}"
        licence = crate["license"] or ""
        for part in choices(licence):
            if not part & (PERMISSIVE | SOURCE_OFFERED):
                faults.append(f"{label}: the licence {licence or 'is not named'} is not on the list")
        found, note = texts(crate, faults)
        if note == "MPL-2.0":
            waiting.append(label)
        for text in found:
            add(text, label)
            if text.startswith("Mozilla Public License Version 2.0"):
                public = text
        where = "all" if len(systems) == len(TARGETS) else ", ".join(s for s in TARGETS.values() if s in systems)
        extra = f"; {note}" if note.startswith("used") else ""
        rows.append((label, f"{licence}{extra}", where, any(part <= SOURCE_OFFERED for part in choices(licence))))
    for label in waiting:
        if public:
            add(public, label)
        else:
            faults.append(f"{label}: no text of the MPL-2.0 found")
    if faults:
        sys.exit("The licences need a look:\n" + "\n".join(faults))

    add(read(KEPT / "rust.txt"), "The Rust standard library")
    add(read(ROOT / "LICENSE"), "The Rust standard library")
    if not PART:
        add(read(ROOT / "assets/icons/LICENSE-lucide.txt"), "Lucide icons")
        for font in sorted((ROOT / "assets/fonts").glob("*-OFL.txt")):
            add(read(font), f"The font {font.name.removesuffix('-OFL.txt')}")

    offers = [f"  https://crates.io/api/v1/crates/{label.replace(' ', '/')}/download" for label, _, _, offered in rows if offered]
    out = [
        "Works of others in " + ("postyframes-cutout" if PART else "PostyFrames"),
        "",
        ("This program" if PART else "PostyFrames itself") + " is under the Apache License 2.0, see LICENSE.",
        "This file is made by tools/licences.py from Cargo.lock. Do not edit it.",
        "The model is not in it and has its own licence." if PART else "\"browser\" is postyframes.wasm, the other systems are the program.",
        "",
        "The Rust standard library (MIT OR Apache-2.0, its Unicode tables Unicode-3.0) is in",
        "all of them. The notices of everything in it are in COPYRIGHT-library.html of each",
        "Rust release.",
        "",
        *(["Source code of the libraries under the Mozilla Public License 2.0, used unchanged:", *offers, ""] if offers else []),
        LINE,
        "Rust libraries: name and version | licence | where",
        LINE,
        "",
        *(f"{label} | {licence} | {where}" for label, licence, where, _ in rows),
    ]
    for key in order:
        text, owners = groups[key]
        out += ["", LINE, *owners, LINE, "", text]
    return "\n".join(out) + "\n", rows


def main():
    text, rows = make()
    if "--check" in sys.argv[1:]:
        if not OUT.exists() or OUT.read_bytes() != text.encode():
            sys.exit(f"{OUT.relative_to(ROOT)} does not fit Cargo.lock. Run: python3 tools/licences.py{' cutout' * PART}")
        print(f"{OUT.relative_to(ROOT)} fits: {len(rows)} libraries")
    else:
        OUT.write_bytes(text.encode())
        print(f"{len(rows)} libraries, {len(text) // 1000} kB: {os.path.relpath(OUT)}")


main()
