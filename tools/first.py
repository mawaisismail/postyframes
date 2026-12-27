#!/usr/bin/env python3
import argparse
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import time

WISH = "Make a 15 second video for my coffee shop Harbor in Lisbon. We roast our own beans and open at 7. Come by for a free espresso this Saturday.\n"
INSTALL = "https://raw.githubusercontent.com/xhusnain/postyframes/main/install.sh"
WINDOWS = os.name == "nt"
CURES = [r"postyframes codec get"]


def size(folder):
    total = 0
    for where, _, names in os.walk(folder):
        for name in names:
            try:
                total += os.lstat(os.path.join(where, name)).st_size
            except OSError:
                pass
    return total


def fresh(home):
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith(("PF_", "NPM_CONFIG_"))}
    env.update(HOME=home, USERPROFILE=home, npm_config_cache=os.path.join(home, ".npm"), npm_config_update_notifier="false")
    if WINDOWS:
        env.update(LOCALAPPDATA=os.path.join(home, "local"), APPDATA=os.path.join(home, "roaming"))
        for name in ("LOCALAPPDATA", "APPDATA"):
            os.makedirs(env[name], exist_ok=True)
    return env


def playable(path):
    if not os.path.isfile(path) or os.path.getsize(path) < 10000:
        return False
    with open(path, "rb") as f:
        data = f.read()
    return data[4:8] == b"ftyp" and b"moov" in data and b"mdat" in data


def words(text):
    return len(text.split())


class Walk:
    def __init__(self, way, limit):
        self.root = tempfile.mkdtemp(prefix="first-film-")
        self.home = os.path.join(self.root, "home")
        self.work = os.path.join(self.root, "work")
        os.makedirs(self.home)
        os.makedirs(self.work)
        self.env = fresh(self.home)
        self.way = way
        self.limit = limit
        self.steps = []
        npx = shutil.which("npx") or "npx"
        self.program = [npx, "-y", "postyframes"] if way == "npx" else [os.path.join(self.home, ".postyframes", "bin", "postyframes")]

    def run(self, name, command, shell=False):
        before = size(self.root)
        begin = time.monotonic()
        try:
            done = subprocess.run(command, shell=shell, cwd=self.work, env=self.env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=self.limit)
            code, said = done.returncode, done.stdout.decode("utf-8", "replace")
        except subprocess.TimeoutExpired as error:
            code, said = None, (error.stdout or b"").decode("utf-8", "replace") + f"\nstopped after {self.limit} s"
        except OSError as error:
            code, said = 127, str(error)
        if shell and code == 0 and not os.path.isfile(self.program[0]):
            code = 1
        step = {"step": name, "seconds": round(time.monotonic() - begin, 2), "exit": code, "mb": round((size(self.root) - before) / 1e6, 1), "words": words(said)}
        if code != 0:
            step["said"] = said.replace(self.root, "~").strip()[-900:]
        self.steps.append(step)
        return code == 0, said

    def tell(self, name, *args):
        return self.run(name, self.program + list(args))

    def go(self):
        if self.way == "curl":
            ok, _ = self.run("install", f"curl -fsSL {INSTALL} | sh", shell=True)
            if not ok:
                return False
        ok, said = self.tell("version", "version")
        if not ok:
            return False
        self.version = said.split()[-1]
        self.tell("guide", "guide")
        with open(os.path.join(self.work, "brief.md"), "w", encoding="utf-8") as f:
            f.write(WISH)
        for name, args in [("start", ["start", "brief.md", "-o", "film.html"]), ("check", ["check", "film.html"])]:
            if not self.tell(name, *args)[0]:
                return False
        film = os.path.join(self.work, "film.mp4")
        ok, said = self.tell("render", "render", "film.html", "-o", "film.mp4")
        cure = next((c for c in CURES if re.search(c, said)), None)
        if not ok and cure:
            self.tell("cure: " + cure, *cure.split()[1:])
            self.tell("render again", "render", "film.html", "-o", "film.mp4")
        return playable(film)


def main():
    parser = argparse.ArgumentParser(description="From nothing to the first film: follows the README in an empty home folder and measures each step. It downloads the released program.")
    parser.add_argument("--way", choices=["npx", "curl"], default="npx")
    parser.add_argument("--limit", type=float, default=300, help="seconds for one step")
    parser.add_argument("--json")
    a = parser.parse_args()
    if a.way == "curl" and WINDOWS:
        sys.exit("install.sh is for macOS and Linux. On Windows use --way npx")
    walk = Walk(a.way, a.limit)
    try:
        film = walk.go()
    finally:
        shutil.rmtree(walk.root, ignore_errors=True)
    total = round(sum(s["seconds"] for s in walk.steps), 1)
    out = {"system": f"{platform.system()} {platform.machine()}", "way": a.way, "version": getattr(walk, "version", None), "ffmpeg": bool(shutil.which("ffmpeg")), "film": film, "seconds": total, "steps": walk.steps}
    print(f"{out['system']}, {a.way}, version {out['version']}, ffmpeg {'here' if out['ffmpeg'] else 'missing'}")
    print(f"{'step':<34}{'seconds':>9}{'new MB':>9}{'words':>8}  exit")
    for s in walk.steps:
        print(f"{s['step']:<34}{s['seconds']:>9.2f}{s['mb']:>9.1f}{s['words']:>8}  {s['exit']}")
    print(f"{'a film that can be played' if film else 'NO FILM'} after {total} s")
    for s in walk.steps:
        if "said" in s:
            print(f"\nstopped at {s['step']}:\n{s['said']}")
    if a.json:
        with open(a.json, "w", encoding="utf-8") as f:
            json.dump(out, f, indent=1)
    sys.exit(0 if film else 1)


if __name__ == "__main__":
    main()
