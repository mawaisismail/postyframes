import argparse, ctypes, glob, hashlib, json, math, os, pathlib, platform, re, shutil, signal, statistics, subprocess, sys, tempfile, threading, time

ROOT = pathlib.Path(__file__).resolve().parent.parent
MB = 1e6
TICK = 0.01
GOAL = 5.0
WEAK = 30
STEADY = ["together", "largest", "processor", "disk"]
WHAT = [("together", "Memory, all together", "MB"), ("largest", "Memory, largest process", "MB"), ("processor", "Processor", "s"), ("time", "Time", "s"), ("disk", "Disk", "MB")]
MEANING = {
    "darwin": f"Memory, all together: the highest sum over the program and everything it started, ffmpeg too, at one moment. Looked at every {TICK * 1000:.0f} ms, so a shorter peak can be missed. It is the 'phys_footprint' of macOS: memory for graphics and compressed memory count, program files do not. Largest process: the highest resident memory any single process had, kept by the system, nothing missed.",
    "linux": f"Memory, all together: the highest sum over the program and everything it started, ffmpeg too, at one moment. Looked at every {TICK * 1000:.0f} ms, so a shorter peak can be missed. It is anonymous, shared and swapped memory (RssAnon + RssShmem + VmSwap): program files do not count. Largest process: the highest resident memory any single process had, kept by the system, nothing missed.",
    "win32": "Memory, all together: the highest sum over the program and everything it started, ffmpeg too, at one moment. Kept by Windows itself (a job object), nothing missed. Windows counts committed memory, also what was never touched, so do not compare it with macOS or Linux. Largest process: the same for one process.",
}

WORDS = '''<film width="1080" height="1920" fps="30">
<style>
film { background: #f4efe6; color: #1c1a17; font-family: "Inter" }
h1 { position: absolute; left: 80px; top: 200px; width: 920px; margin: 0px; font-family: "Bricolage Grotesque"; font-weight: 800; font-size: 170px; line-height: 0.95 }
p { position: absolute; left: 80px; top: 1080px; width: 920px; margin: 0px; font-size: 56px; line-height: 1.35 }
</style>
<scene id="one" duration="4s"><h1 split="words" stagger="0.15s" style="animation: rise 0.6s both">The bakery opens before the sun is up</h1><p split="words" stagger="0.05s" style="animation: fade 0.4s 0.8s both">Forty loaves of rye, sixty rolls, two trays of plum cake. Everything is gone by nine, so the first customers wait outside in the dark and talk.</p></scene>
<scene id="two" duration="4s" enter="push 0.5s" style="background: #12263a; color: #f4f1de"><h1 split="letters" stagger="0.03s" style="animation: rise 0.5s both">Flour, water, salt and time</h1><p split="words" stagger="0.05s" style="animation: rise 0.4s 0.8s both">The dough rests for eighteen hours. Nobody touches it, nobody hurries it, and no two mornings give exactly the same crust.</p></scene>
<scene id="three" duration="4s" enter="wipe 0.5s" style="background: #c8421f; color: #fff6e8"><h1 style="animation: zoom 4s linear">Come early. Bring a bag.</h1><p split="words" stagger="0.05s" style="animation: fade 0.4s 0.5s both">Mill Lane 4, Tuesday to Saturday, from six in the morning until the shelves are empty.</p></scene>
<scene id="four" duration="4s" enter="push 0.5s"><h1 split="letters" stagger="0.03s" style="animation: rise 0.5s both">Monday is for the oven</h1><p split="words" stagger="0.05s" style="animation: rise 0.4s 0.8s both">It cools for one day a week. Then the bricks are swept, the door is oiled and the old thermometer is checked against a new one.</p></scene>
<scene id="five" duration="4s" enter="wipe 0.5s" style="background: #0f3d3e; color: #fdf6e3"><h1 split="words" stagger="0.15s" style="animation: rise 0.6s both">One recipe, four generations</h1><p split="words" stagger="0.05s" style="animation: fade 0.4s 0.8s both">The card is brown and hard to read by now. Everybody who works here knows it by heart, and everybody bakes it a little differently.</p></scene>
<scene id="six" duration="4s" enter="push 0.5s" style="background: #2b2d42; color: #edf2f4"><h1 split="letters" stagger="0.03s" style="animation: rise 0.5s both">See you before sunrise</h1><p split="words" stagger="0.05s" style="animation: rise 0.4s 0.8s both">The light above the door is on from five. Knock twice if you cannot wait, somebody is always awake.</p></scene>
</film>
'''

CLIP = '''<film width="1080" height="1920" fps="30">
<style>
video { position: absolute; left: 0px; top: 0px; width: 1080px; height: 1920px; object-fit: cover }
h1 { position: absolute; left: 80px; top: 1400px; width: 920px; margin: 0px; font-family: "Bricolage Grotesque"; font-weight: 800; font-size: 150px; line-height: 0.95; color: #ffffff; text-shadow: 0px 8px 30px rgba(0,0,0,0.6) }
</style>
<scene id="all" duration="8s"><video src="clip.mp4" volume="0.5"></video><h1 at="0.5s" until="4s" style="animation: rise 0.4s both">Words over a clip</h1><h1 at="4s" style="animation: rise 0.4s both">And other words</h1></scene>
</film>
'''


def shapes():
    colors = ["#e07a5f", "#f4f1de", "#81b29a", "#f2cc8f", "#3d85c6"]
    drawn = []
    for k in range(400):
        x, y, c = 30 + k % 20 * 54, 60 + k // 20 * 94, colors[k * 7 % 5]
        if k % 4 == 0:
            drawn.append(f'<circle cx="{{{x} + 16*sin(t*2 + {k % 13})}}" cy="{y}" r="{8 + k % 5 * 4}" fill="{c}"/>')
        elif k % 4 == 1:
            drawn.append(f'<rect x="{x - 18}" y="{{{y - 18} + 12*cos(t*3 + {k % 11})}}" width="36" height="36" rx="8" fill="{c}"/>')
        elif k % 4 == 2:
            drawn.append(f'<path d="M{x - 20} {y}C{x - 10} {y - 40} {x + 10} {y + 40} {x + 20} {y}" fill="none" stroke="{c}" stroke-width="6" stroke-linecap="round" opacity="{{0.6 + 0.4*sin(t*2 + {k % 7})}}"/>')
        else:
            drawn.append(f'<path d="M{x} {y - 22}L{x + 20} {y + 16}L{x - 20} {y + 16}Z" fill="{c}" stroke="#12263a" stroke-width="3"/>')
    return f'<film width="1080" height="1920" fps="30"><scene id="all" duration="16s" style="background: #12263a; padding: 0px"><svg viewBox="0 0 1080 1920" style="position: absolute; left: 0px; top: 0px; width: 1080px; height: 1920px">{"".join(drawn)}</svg></scene></film>\n'


def ffmpeg(*args):
    subprocess.run(["ffmpeg", "-v", "error", "-y", *args], check=True)


def films(at):
    made = {}
    for name in ["words", "shapes", "world", "clip", "long"]:
        made[name] = at / name
        made[name].mkdir(parents=True)
    write = lambda name, text: (made[name] / "film.html").write_bytes(text.encode())
    write("words", WORDS)
    write("shapes", shapes())
    write("world", (ROOT / "examples" / "nursery.html").read_text(encoding="utf-8").replace('width="1080" height="1920"', 'width="540" height="960"', 1))
    write("clip", CLIP)
    ffmpeg("-f", "lavfi", "-i", "testsrc2=s=1280x720:r=30:d=8", "-f", "lavfi", "-i", "sine=f=330:r=48000:d=8", "-pix_fmt", "yuv420p", "-c:v", "libx264", "-crf", "20", "-c:a", "aac", str(made["clip"] / "clip.mp4"))
    subprocess.run([sys.executable, str(ROOT / "tools" / "longfilm.py"), str(made["long"]), "--kind", "2d", "--scenes", "7"], check=True, stdout=subprocess.DEVNULL)
    ffmpeg("-f", "lavfi", "-i", "aevalsrc='0.3*sin(2*PI*(220+40*sin(t/7))*t)*(0.6+0.4*sin(t*3))|0.3*sin(2*PI*330*t)':s=48000:d=40", "-c:a", "aac", "-b:a", "128k", str(made["long"] / "sound.m4a"))
    write("long", (made["long"] / "film.html").read_text(encoding="utf-8").replace("</style>", '</style>\n<audio src="sound.m4a" volume="0.6" fade-out="1s"/>', 1))
    return made


class Mac:
    def __init__(self):
        self.lib = ctypes.CDLL("/usr/lib/libproc.dylib")
        self.pids = (ctypes.c_int * 512)()
        self.info = (ctypes.c_uint64 * 40)()

    def children(self, pid):
        n = self.lib.proc_listpids(6, pid, self.pids, ctypes.sizeof(self.pids))
        return [p for p in self.pids[:max(n, 0) // 4] if p]

    def memory(self, pid):
        return self.info[9] if self.lib.proc_pid_rusage(pid, 0, self.info) == 0 else None


class Linux:
    def children(self, pid):
        found = []
        for f in glob.glob(f"/proc/{pid}/task/*/children"):
            try:
                found += map(int, open(f).read().split())
            except OSError:
                pass
        return found

    def memory(self, pid):
        try:
            return sum(int(n) * 1024 for n in re.findall(r"^(?:RssAnon|RssShmem|VmSwap):\s+(\d+)", open(f"/proc/{pid}/status").read(), re.M))
        except OSError:
            return None


class Watch(threading.Thread):
    def __init__(self, eye, pid):
        super().__init__(daemon=True)
        self.eye, self.known, self.over = eye, {pid}, threading.Event()
        self.most, self.looks, self.gap, self.crowd = 0, 0, 0.0, 0

    def run(self):
        last = time.perf_counter()
        while not self.over.is_set():
            new = list(self.known)
            while new:
                new = [c for p in new for c in self.eye.children(p) if c not in self.known]
                self.known.update(new)
            held = {p: self.eye.memory(p) for p in self.known}
            self.known = {p for p, m in held.items() if m is not None}
            self.most = max(self.most, sum(m or 0 for m in held.values()))
            self.crowd = max(self.crowd, len(self.known))
            now = time.perf_counter()
            self.looks, self.gap, last = self.looks + 1, max(self.gap, now - last), now
            self.over.wait(TICK)


def run_unix(command, folder, env, said, limit):
    eye = Mac() if sys.platform == "darwin" else Linux()
    start = time.perf_counter()
    p = subprocess.Popen(command, cwd=folder, env=env, stdin=subprocess.DEVNULL, stdout=said, stderr=subprocess.STDOUT, start_new_session=True)
    watch = Watch(eye, p.pid)
    watch.start()

    def stop():
        try:
            os.killpg(p.pid, signal.SIGKILL)
        except OSError:
            pass

    late = threading.Timer(limit, stop)
    late.start()
    try:
        _, status, used = os.wait4(p.pid, 0)
    except BaseException:
        stop()
        raise
    finally:
        late.cancel()
        watch.over.set()
    took = time.perf_counter() - start
    p.returncode = os.WEXITSTATUS(status) if os.WIFEXITED(status) else -os.WTERMSIG(status)
    watch.join()
    return p.returncode, {"time": took, "processor": used.ru_utime + used.ru_stime, "together": watch.most, "largest": used.ru_maxrss * (1 if sys.platform == "darwin" else 1024), "looks": watch.looks, "longest_gap_ms": round(watch.gap * 1000, 1), "processes_at_once": watch.crowd}


def run_windows(command, folder, env, said, limit):
    from ctypes import wintypes as w
    kernel, nt = ctypes.WinDLL("kernel32", use_last_error=True), ctypes.WinDLL("ntdll")

    class Limits(ctypes.Structure):
        _fields_ = [("own_time", ctypes.c_int64), ("job_time", ctypes.c_int64), ("flags", w.DWORD), ("least", ctypes.c_size_t), ("most", ctypes.c_size_t), ("active", w.DWORD), ("affinity", ctypes.c_size_t), ("priority", w.DWORD), ("scheduling", w.DWORD), ("io", ctypes.c_uint64 * 6), ("process_limit", ctypes.c_size_t), ("job_limit", ctypes.c_size_t), ("process_peak", ctypes.c_size_t), ("job_peak", ctypes.c_size_t)]

    class Account(ctypes.Structure):
        _fields_ = [("user", ctypes.c_int64), ("kernel", ctypes.c_int64), ("period_user", ctypes.c_int64), ("period_kernel", ctypes.c_int64), ("faults", w.DWORD), ("total", w.DWORD), ("active", w.DWORD), ("ended", w.DWORD)]

    def sure(ok):
        if not ok:
            raise ctypes.WinError(ctypes.get_last_error())

    kernel.CreateJobObjectW.restype = w.HANDLE
    kernel.CreateJobObjectW.argtypes = [ctypes.c_void_p, w.LPCWSTR]
    kernel.AssignProcessToJobObject.argtypes = [w.HANDLE, w.HANDLE]
    kernel.SetInformationJobObject.argtypes = [w.HANDLE, ctypes.c_int, ctypes.c_void_p, w.DWORD]
    kernel.QueryInformationJobObject.argtypes = [w.HANDLE, ctypes.c_int, ctypes.c_void_p, w.DWORD, ctypes.c_void_p]
    kernel.CloseHandle.argtypes = [w.HANDLE]
    nt.NtResumeProcess.argtypes = [w.HANDLE]
    job = kernel.CreateJobObjectW(None, None)
    sure(job)
    limits, account = Limits(flags=0x2000), Account()
    p = None
    try:
        sure(kernel.SetInformationJobObject(job, 9, ctypes.byref(limits), ctypes.sizeof(limits)))
        start = time.perf_counter()
        p = subprocess.Popen(command, cwd=folder, env=env, stdin=subprocess.DEVNULL, stdout=said, stderr=subprocess.STDOUT, creationflags=0x4)
        sure(kernel.AssignProcessToJobObject(job, int(p._handle)))
        if nt.NtResumeProcess(int(p._handle)) != 0:
            raise OSError("the program could not be started inside a job object")
        try:
            p.wait(limit)
        except subprocess.TimeoutExpired:
            p.kill()
            p.wait()
        took = time.perf_counter() - start
        sure(kernel.QueryInformationJobObject(job, 9, ctypes.byref(limits), ctypes.sizeof(limits), None))
        sure(kernel.QueryInformationJobObject(job, 1, ctypes.byref(account), ctypes.sizeof(account), None))
    finally:
        if p and p.poll() is None:
            p.kill()
        kernel.CloseHandle(job)
    return p.returncode, {"time": took, "processor": (account.user + account.kernel) / 1e7, "together": limits.job_peak, "largest": limits.process_peak, "processes_in_all": account.total}


def size(folder):
    return sum(f.stat().st_size for f in folder.rglob("*") if f.is_file() and not f.is_symlink())


def once(program, label, film, work, cores, limit):
    folder = work / "run"
    shutil.copytree(film, folder)
    before = size(folder)
    (folder / "tmp").mkdir()
    env = {k: v for k, v in os.environ.items() if not k.startswith("PF_")}
    env.update(PF_CORES=str(cores), PF_STORE=str(work / "store"), PF_CHIP_DIR=str(work / f"chip-{label}"), TMPDIR=str(folder / "tmp"), TEMP=str(folder / "tmp"), TMP=str(folder / "tmp"))
    try:
        with open(work / "said.txt", "wb") as said:
            code, got = (run_windows if sys.platform == "win32" else run_unix)([str(program), "render", "film.html", "-o", "film.mp4"], folder, env, said, limit)
        text = (work / "said.txt").read_text(encoding="utf-8", errors="replace")
        if code != 0 or not (folder / "film.mp4").exists():
            sys.exit(f"The film '{film.name}' was not rendered (exit code {code}, after {got['time']:.0f} s of at most {limit}):\n{text[-1500:]}")
        got["disk"] = size(folder) - before
        got["video"] = (folder / "film.mp4").stat().st_size
        drew = re.search(r"drew (\d+) of (\d+) frames(.*)", text)
        got["frames"] = drew.group(0).strip() if drew else ""
        return got
    finally:
        shutil.rmtree(folder, ignore_errors=True)


def ask(*command):
    try:
        return subprocess.run(command, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=60).stdout.decode(errors="replace").strip()
    except (OSError, subprocess.SubprocessError):
        return ""


def read(path):
    try:
        return pathlib.Path(path).read_text(errors="replace").strip()
    except OSError:
        return ""


def power():
    source, level, watts = "unknown", None, None
    if sys.platform == "darwin":
        said = ask("pmset", "-g", "batt")
        source = "battery" if "Battery Power" in said else "mains" if "AC Power" in said else "unknown"
        level = re.search(r"(\d+)%", said)
        watts = re.search(r"Wattage = (\d+)W", ask("pmset", "-g", "ac"))
        level, watts = (int(x.group(1)) if x else None for x in (level, watts))
    elif sys.platform == "win32":
        class Status(ctypes.Structure):
            _fields_ = [("mains", ctypes.c_ubyte), ("flag", ctypes.c_ubyte), ("level", ctypes.c_ubyte), ("saver", ctypes.c_ubyte), ("left", ctypes.c_uint32), ("full", ctypes.c_uint32)]

        status = Status()
        if ctypes.windll.kernel32.GetSystemPowerStatus(ctypes.byref(status)):
            source = {0: "battery", 1: "mains"}.get(status.mains, "unknown")
            level = status.level if status.level <= 100 else None
    else:
        for d in glob.glob("/sys/class/power_supply/*"):
            if read(d + "/online") == "1":
                source = "mains"
            elif read(d + "/type") == "Battery" and read(d + "/scope") != "Device":
                level = int(read(d + "/capacity") or 0) or level
                source = "battery" if source == "unknown" and read(d + "/status") == "Discharging" else source
    return {"power": source, "charger_watts": watts, "battery_percent": level}


def computer():
    here = {"system": f"{platform.system()} {platform.release()}", "processor": platform.processor() or platform.machine(), "processors": os.cpu_count() or 1, "memory_gb": None, **power(), "load": None}
    if sys.platform == "darwin":
        here["system"] = f"macOS {platform.mac_ver()[0]} {platform.machine()}"
        here["processor"] = ask("sysctl", "-n", "machdep.cpu.brand_string") or here["processor"]
        here["memory_gb"] = round(int(ask("sysctl", "-n", "hw.memsize") or 0) / 2**30, 1)
    elif sys.platform == "win32":
        class Memory(ctypes.Structure):
            _fields_ = [("length", ctypes.c_uint32), ("used", ctypes.c_uint32), ("total", ctypes.c_uint64), ("rest", ctypes.c_uint64 * 6)]

        memory = Memory(length=64)
        if ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(memory)):
            here["memory_gb"] = round(memory.total / 2**30, 1)
        here["load"] = windows_load(here["processors"])
    else:
        name = re.search(r"^model name\s*:\s*(.+)", read("/proc/cpuinfo"), re.M)
        here["system"] = f"{here['system']} {platform.machine()}"
        here["processor"] = name.group(1) if name else here["processor"]
        total = re.search(r"^MemTotal:\s+(\d+)", read("/proc/meminfo"), re.M)
        here["memory_gb"] = round(int(total.group(1)) / 2**20, 1) if total else None
    if hasattr(os, "getloadavg"):
        here["load"] = round(os.getloadavg()[0], 1)
    return here


def windows_load(processors):
    def look():
        times = [ctypes.c_uint64() for _ in range(3)]
        ctypes.windll.kernel32.GetSystemTimes(*map(ctypes.byref, times))
        return [t.value for t in times]

    a = look()
    time.sleep(2)
    idle, kernel, user = (y - x for x, y in zip(a, look()))
    return round(processors * (1 - idle / max(kernel + user, 1)), 1)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()[:12]


def summary(runs):
    out = {}
    for key, _, unit in WHAT:
        values = [r[key] / (MB if unit == "MB" else 1) for r in runs]
        middle = statistics.median(values)
        out[key] = {"median": round(middle, 3), "spread_percent": round((max(values) - min(values)) / middle * 100, 1) if middle else 0.0, "values": [round(v, 3) for v in values]}
    return out


def number(value, unit):
    return f"{value:.1f} {unit}" if value < 100 else f"{value:.0f} {unit}"


def drawn(runs):
    way = lambda said: "the graphics chip" if "3D by the graphics chip" in said else "the processor" if "3D by the processor" in said else "a way it does not name"
    return sorted({way(r["frames"]) for r in runs})


def table(rows):
    wide = [max(len(r[i]) for r in rows) for i in range(len(rows[0]))]
    line = lambda r: "| " + " | ".join(c.ljust(n) if i < 2 else c.rjust(n) for i, (c, n) in enumerate(zip(r, wide))) + " |"
    return "\n".join([line(rows[0]), "|" + "|".join("-" * (n + 2) if i < 2 else "-" * (n + 1) + ":" for i, n in enumerate(wide)) + "|", *map(line, rows[1:])])


def main():
    p = argparse.ArgumentParser(description="Renders five fixed films and writes memory, processor seconds, disk use and time. With a second program both take turns. Example: python3 tools/measure.py target/release/postyframes")
    p.add_argument("program")
    p.add_argument("second", nargs="?", help="another version to compare with the first")
    p.add_argument("--runs", type=int, default=5, help="counted runs of each film (5). One more before them is not counted")
    p.add_argument("--cores", type=int, default=2, help="PF_CORES for every run (2). The encoders come on top")
    p.add_argument("--film", action="append", choices=["words", "shapes", "world", "clip", "long"], help="only this film, can be given more than once")
    p.add_argument("--limit", type=int, default=600, help="seconds after which one render is stopped (600)")
    p.add_argument("--json", metavar="FILE", help="also write every single run into this file")
    p.add_argument("--against", metavar="FILE", help="an earlier --json file: how far this measurement is from that one")
    a = p.parse_args()
    if sys.platform not in MEANING:
        sys.exit(f"measure.py knows macOS, Linux and Windows, not {sys.platform}.")
    if sys.platform == "linux" and not glob.glob("/proc/self/task/*/children"):
        sys.exit("This Linux does not list the children of a process (/proc/PID/task/TID/children), so ffmpeg would be missing in the memory. Nothing was measured.")
    if a.runs < 1 or a.cores < 1:
        sys.exit("--runs and --cores start at 1.")
    try:
        earlier = json.loads(pathlib.Path(a.against).read_text(encoding="utf-8")) if a.against else None
    except (OSError, ValueError) as why:
        sys.exit(f"--against cannot be read: {why}")
    if not shutil.which("ffmpeg"):
        sys.exit("ffmpeg was not found. It makes the clip and the sound, and PostyFrames uses it for the video.")
    programs = []
    for given in filter(None, [a.program, a.second]):
        path = pathlib.Path(shutil.which(given) or given).resolve()
        if not path.is_file():
            sys.exit(f"There is no program at {given}. Build it with: cargo build --release")
        programs.append(path)
    here = computer()
    warnings = []
    if here["load"] is not None and here["load"] > here["processors"] / 2:
        warnings.append(f"The computer is busy: load {here['load']} on {here['processors']} processors. Time and processor seconds can be off.")
    if here["power"] == "battery":
        warnings.append("The computer runs on battery and may slow itself down.")
    if here["charger_watts"] is not None and here["charger_watts"] < WEAK:
        warnings.append(f"The charger gives only {here['charger_watts']} W. Under load the battery can fall although it says 'charging', and the computer may slow itself down.")
    if here["processors"] < a.cores:
        warnings.append(f"PF_CORES is {a.cores}, but there are only {here['processors']} processors.")
    versions = [ask(str(x), "--version") or "unknown version" for x in programs]
    coder = ask("ffmpeg", "-version").split(" Copyright")[0].splitlines()[:1]
    labels = ["A", "B"][:len(programs)]
    more = "".join(text.format(here[key]) for key, text in [("charger_watts", ", charger {} W"), ("battery_percent", ", battery {} %")] if here[key] is not None)
    print(f"{here['system']}, {here['processor']}, {here['processors']} processors, {here['memory_gb']} GB, power: {here['power']}{more}, load at the start: {here['load']}")
    for label, path, version in zip(labels, programs, versions):
        print(f"{label}: {version}, {digest(path)}")
    print("\n".join(f"warning: {w}" for w in warnings), end="\n" if warnings else "", flush=True)
    runs = {}
    began = time.time()
    with tempfile.TemporaryDirectory(prefix="pf-measure-") as spot:
        work = pathlib.Path(spot).resolve()
        made = films(work / "films")
        names = [n for n in made if not a.film or n in a.film]
        mark = hashlib.sha256(b"".join((made[n] / "film.html").read_bytes() for n in made)).hexdigest()[:12]
        if earlier and (earlier["films"], earlier["cores"], earlier["computer"]["processor"]) != (mark, a.cores, here["processor"]):
            sys.exit(f"--against: that file was measured with other films, another --cores or on another processor. It says films {earlier['films']}, cores {earlier['cores']}, {earlier['computer']['processor']}. Here: {mark}, {a.cores}, {here['processor']}.")
        for what, then, now in [("ffmpeg", earlier.get("ffmpeg"), coder[0] if coder else None), ("system", earlier["computer"]["system"], here["system"])] if earlier else []:
            if then != now:
                warnings.append(f"--against: that file was measured with another {what} ({then}, now {now}). Memory and time can differ for that reason alone.")
                print(f"warning: {warnings[-1]}")
        print(f"Films: {mark}. {coder[0] if coder else 'ffmpeg'}. PF_CORES={a.cores}, {a.runs} runs and one before them that does not count.\n", flush=True)
        for turn in range(a.runs + 1):
            for name in names:
                order = list(zip(labels, programs))
                for label, path in order[::-1] if turn % 2 else order:
                    got = once(path, label, made[name], work, a.cores, a.limit)
                    print(f"{'warm-up' if turn == 0 else f'run {turn}'}  {name} {label}  {got['time']:.1f} s", file=sys.stderr, flush=True)
                    if turn:
                        runs.setdefault((name, label), []).append(got)
    done = {(n, l): summary(runs[n, l]) for n in names for l in labels}
    spread = lambda s: f" ({s['spread_percent']:.1f} %)" if a.runs > 1 else ""
    rows = [["Film", "Program", *(title for _, title, _ in WHAT)]]
    for name in names:
        for label in labels:
            rows.append([name, label, *(number(done[name, label][k]["median"], unit) + spread(done[name, label][k]) for k, _, unit in WHAT)])
        if len(labels) == 2:
            rows.append(["", "B to A", *(f"{(done[name, 'B'][k]['median'] / done[name, 'A'][k]['median'] - 1) * 100:+.1f} %" for k, _, _ in WHAT)])
    print(table(rows))
    after = power()
    if None not in (here["battery_percent"], after["battery_percent"]) and after["battery_percent"] < here["battery_percent"]:
        warnings.append(f"The battery fell from {here['battery_percent']} to {after['battery_percent']} % during the measurement" + (", although the computer is on mains: the charger is too weak for this load." if after["power"] == "mains" else "."))
        print(f"\nwarning: {warnings[-1]}")
    if "world" in names:
        ways = {l: drawn(runs["world", l]) for l in labels}
        print()
        for l in labels:
            print(f"The 3D film{f' of {l}' if len(labels) > 1 else ''} was drawn by {' and by '.join(ways[l])}.")
        apart = [f"The runs of {l} were not all drawn the same way: its numbers for the 3D film cannot be compared." for l in labels if len(ways[l]) > 1]
        if len(labels) == 2 and ways["A"] != ways["B"]:
            apart.append("A and B did not draw the 3D film the same way: their numbers for it cannot be compared.")
        before = {x["program"]: drawn(x["runs"]) for x in earlier["results"] if x["film"] == "world"} if earlier else {}
        apart += [f"{l} drew the 3D film by {' and by '.join(before[l])} in the earlier measurement: the numbers for it cannot be compared." for l in labels if l in before and before[l] != ways[l]]
        for w in apart:
            print(f"warning: {w}")
        warnings += apart
    if a.runs > 1:
        print(f"\nEach number is the median of {a.runs} runs, in brackets how far the highest run is from the lowest. Under {GOAL:.0f} %:")
        for key, title, _ in WHAT:
            wide = [f"{n}{' ' + l if len(labels) > 1 else ''} {s[key]['spread_percent']} %" for (n, l), s in done.items() if s[key]["spread_percent"] >= GOAL]
            print(f"  {title}: {len(done) - len(wide)} of {len(done)}" + (f". Not: {', '.join(wide)}" if wide else ""))
    if earlier:
        then = {(r["film"], r["program"]): r["summary"] for r in earlier["results"]}
        both = [k for k in done if k in then]
        change = lambda k, key: (done[k][key]["median"] / then[k][key]["median"] - 1) * 100
        print("\nFrom the earlier measurement to this one:\n")
        print(table([rows[0], *([*k, *(f"{change(k, key):+.1f} %" for key, _, _ in WHAT)] for k in both)]))
        close = lambda keys: f"{sum(abs(change(k, key)) < GOAL for k in both for key in keys)} of {len(both) * len(keys)}"
        print(f"\nUnder {GOAL:.0f} %: memory, processor and disk {close(STEADY)}, time {close(['time'])}.")
    print(f"\nThe goal: on a quiet computer, two measurements in a row (--against) differ by less than {GOAL:.0f} % in memory, disk and processor seconds, on every system. Time varies more, most of all on Windows: do not judge by time alone.")
    gaps = sorted(r["longest_gap_ms"] for v in runs.values() for r in v if "longest_gap_ms" in r)
    print(f"\n{MEANING[sys.platform]}" + (f" The longest pause between two looks was {gaps[-1]:.0f} ms, usually {statistics.median(gaps):.0f} ms in a film." if gaps else ""))
    print("Processor: seconds of all processes together, ffmpeg too. Disk: what the render leaves behind, .postyframes and the video. 1 MB is 1,000,000 bytes.")
    print(f"Took {(time.time() - began) / 60:.1f} minutes.")
    if a.json:
        kept = {"computer": here, "power_after": after, "warnings": warnings, "ffmpeg": coder[0] if coder else None, "films": mark, "cores": a.cores, "runs": a.runs, "programs": {l: {"version": v, "sha256": digest(x)} for l, x, v in zip(labels, programs, versions)}, "memory": MEANING[sys.platform], "results": [{"film": n, "program": l, "summary": s, "runs": runs[n, l]} for (n, l), s in done.items()]}
        pathlib.Path(a.json).write_text(json.dumps(kept, indent=1) + "\n", encoding="utf-8")


main()
