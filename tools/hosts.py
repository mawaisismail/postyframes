import argparse, json, os, pathlib, queue, shutil, socket, subprocess, sys, tempfile, threading, time

HOSTS = {
    "Codex": dict(call=60, shell=None, quiet=None, fine=40000, fail=40000, text=40000, closed=True),
    "Gemini CLI": dict(call=600, shell=None, quiet=300, fine=40000, fail=40000, text=40000, closed=False),
    "Antigravity": dict(call=180, shell=None, quiet=None, fine=None, fail=None, text=None, closed=True),
    "Grok Build": dict(call=6000, shell=120, quiet=None, fine=20000, fail=20000, text=None, closed=True),
    "Claude Code": dict(call=None, shell=120, quiet=None, fine=30000, fail=10000, text=50000, closed=False),
    "OpenCode": dict(call=None, shell=120, quiet=None, fine=51200, fail=51200, text=None, closed=False),
    "Copilot CLI": dict(call=30, shell=None, quiet=None, fine=20480, fail=20480, text=20480, closed=False),
    "Copilot cloud agent": dict(call=None, shell=None, quiet=None, fine=None, fail=None, text=None, closed=True),
}


def sandbox(folder, temp=True):
    if sys.platform == "darwin":
        spots = [folder] + (["/private/tmp", tempfile.gettempdir()] if temp else [])
        allow = " ".join(f'(subpath "{os.path.realpath(s)}")' for s in spots)
        return ["sandbox-exec", "-p", f'(version 1)(allow default)(deny network*)(deny file-write*)(allow file-write* {allow} (literal "/dev/null"))']
    if shutil.which("bwrap"):
        return ["bwrap", "--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc", *(["--bind", "/tmp", "/tmp"] if temp else []), "--bind", folder, folder, "--unshare-net"]
    return None


def shell(program, args, folder, limit=None, before=()):
    start = time.time()
    p = subprocess.Popen([*before, program, *args], cwd=folder, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    seen, last, quiet = b"", start, 0
    lines = queue.Queue()

    def read():
        while part := os.read(p.stdout.fileno(), 65536):
            lines.put((time.time(), part))
        lines.put((time.time(), None))

    threading.Thread(target=read, daemon=True).start()
    while True:
        try:
            at, part = lines.get(timeout=0.5)
        except queue.Empty:
            at, part = time.time(), b""
        if part != b"":
            quiet, last = max(quiet, at - last), at
        if part is None:
            break
        seen += part
        if limit and time.time() - start > limit:
            p.kill()
            p.wait()
            return dict(code=None, text=seen.decode(errors="replace"), quiet=max(quiet, time.time() - last), took=limit)
    return dict(code=p.wait(), text=seen.decode(errors="replace"), quiet=quiet, took=time.time() - start)


class Mcp:
    def __init__(self, program, folder, before=(), env=None):
        self.p = subprocess.Popen([*before, program, "mcp"], cwd=folder, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env={**os.environ, **(env or {})})
        self.got, self.n, self.told = queue.Queue(), 0, 0
        threading.Thread(target=lambda: [self.got.put(json.loads(l)) for l in self.p.stdout], daemon=True).start()
        self.send("initialize", {"protocolVersion": "2025-06-18"})
        self.got.get(timeout=10)

    def send(self, method, params):
        self.n += 1
        self.p.stdin.write((json.dumps({"jsonrpc": "2.0", "id": self.n, "method": method, "params": params}) + "\n").encode())
        self.p.stdin.flush()

    def call(self, name, given, limit):
        start = time.time()
        self.send("tools/call", {"name": name, "arguments": given, "_meta": {"progressToken": f"p{self.n}"}})
        told = []
        try:
            while "result" not in (got := self.got.get(timeout=max(0.01, start + limit - time.time()))):
                told.append(got["params"]["progress"])
        except queue.Empty:
            return dict(text="", took=time.time() - start, late=True, wrong=True)
        assert told == sorted(set(told)), told
        self.told += len(told)
        got = got["result"]
        text = "\n".join(c.get("text", "") for c in got["content"])
        return dict(text=text, took=time.time() - start, late=False, wrong=got["isError"], pictures=sum(c["type"] == "image" for c in got["content"]))

    def through(self, name, given, limit):
        calls, longest = 0, 0
        while True:
            got = self.call(name, given, limit)
            calls, longest = calls + 1, max(longest, got["took"])
            if got["late"] or not got["text"].startswith("Not finished yet"):
                return dict(got, calls=calls, longest=longest)

    def close(self):
        self.p.stdin.close()
        self.p.wait()


def films(folder):
    folder.mkdir(parents=True, exist_ok=True)
    scenes = []
    for i in range(30):
        words = "".join(f'<p id="p{i}x{k}" style="position: absolute; left: {20 + k * 90}px; top: {80 + k * 24}px; color: #333a44; font-size: 14px; animation: rise {0.3 + k / 10}s {k / 5}s">Line {k} of scene {i} says far too much to be read in the time it has here</p>' for k in range(9))
        scenes.append(f'<scene id="part{i}" duration="2s" style="padding: 0px"><h1 id="t{i}" style="position: absolute; left: 0px; top: 300px; font-size: 60px; animation: rise 0.5s">Scene number {i} begins here</h1>{words}</scene>')
    (folder / "long.html").write_text('<film width="1080" height="1080" fps="30"><style>film { background: #222831; color: #fff }</style>' + "".join(scenes) + "</film>")
    (folder / "good.html").write_text('<film width="1080" height="1080" fps="30"><style>film { background: #123; color: #fff }</style>' + "".join(f'<scene id="s{i}" duration="2s"><h1 id="t{i}" style="font-size: 240px; animation: rise 0.5s">Part {i}</h1></scene>' for i in range(30)) + "</film>")
    world = '<world light="soft" style="position: absolute; inset: 0px"><set name="living-room"/><thing name="robot-dock" id="robot{i}"/><shot on="robot{i}" move="orbit" by="60" clear="top 28%"/></world><h1 style="position: absolute; left: 40px; top: 40px; font-size: 90px; animation: rise 0.5s">Part {i}</h1>'
    (folder / "deep.html").write_text('<film width="540" height="960" fps="30"><style>film { background: #ece4d8; color: #222 }</style>' + "".join(f'<scene id="w{i}" duration="10s" style="padding: 0px">{world.replace("{i}", str(i))}</scene>' for i in range(6)) + "</film>")
    return [folder / f for f in ("long.html", "good.html", "deep.html")]


def gate(names):
    door = socket.create_server(("127.0.0.1", 0))

    def pipe(a, b):
        try:
            while part := a.recv(65536):
                b.sendall(part)
        except OSError:
            pass
        for s in (a, b):
            try:
                s.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass

    def serve():
        while True:
            c, _ = door.accept()
            head = c.recv(8192).decode(errors="replace").split()
            name = head[1].split(":")[0] if len(head) > 1 else ""
            if any(name == n or n.startswith("*.") and name.endswith(n[1:]) for n in names):
                far = socket.create_connection((name, 443))
                c.sendall(b"HTTP/1.1 200 OK\r\n\r\n")
                threading.Thread(target=pipe, args=(c, far), daemon=True).start()
                threading.Thread(target=pipe, args=(far, c), daemon=True).start()
            else:
                c.sendall(b"HTTP/1.1 403 Forbidden\r\n\r\n")
                c.close()

    threading.Thread(target=serve, daemon=True).start()
    return f"http://127.0.0.1:{door.getsockname()[1]}"


TEXTS = [["guide"], ["guide", "2"], ["guide", "3d"], ["guide", "3d", "2"], ["guide", "js"], ["guide", "sound"], ["guide", "data"], ["schema"], ["schema", "3d"], ["parts"], ["things"], ["things", "3d"], ["sets"], ["scene"], ["scene", "all"], ["style"], ["style", "paper"], ["style", "bright"], ["style", "poster"], ["icons", "arrow"], ["help"]]
ASKS = ["check", "facts", "motion", "read", "glance", "hear", "look"]


def texts(program, all_films):
    for t in TEXTS:
        got = shell(program, t, all_films[0].parent)
        yield ((" ".join(t), got["code"], len(got["text"].encode())))
    for f in all_films:
        for a in ASKS:
            more = ["-o", "look.png"] if a == "look" else []
            got = shell(program, [a, f.name, *more], f.parent)
            yield ((f"{a} {f.name}", got["code"], len(got["text"].encode()), round(got["took"], 1), round(got["quiet"], 1)))


def main():
    p = argparse.ArgumentParser(description="Plays the coding agents that use PostyFrames: their time limits, output limits, closed networks and folders.")
    p.add_argument("what", choices=["texts", "mcp", "shell", "closed", "install"])
    p.add_argument("--program", default="postyframes")
    p.add_argument("--folder", required=True)
    p.add_argument("--film", action="append", default=[])
    p.add_argument("--host", action="append", default=[])
    a = p.parse_args()
    program, folder = os.path.abspath(a.program), pathlib.Path(a.folder).resolve()
    mine = films(folder)
    chosen = [pathlib.Path(f).resolve() for f in a.film] or mine
    hosts = {k: v for k, v in HOSTS.items() if not a.host or k in a.host}
    if a.what == "texts":
        for row in texts(program, chosen):
            fail = [h for h, v in hosts.items() if (v["fail"] if row[1] else v["fine"]) and row[2] > (v["fail"] if row[1] else v["fine"])]
            print(*row, "cut by " + ", ".join(fail) if fail else "fits", sep="\t", flush=True)
    if a.what == "mcp":
        for h, v in hosts.items():
            for f in chosen:
                shutil.rmtree(f.parent / ".postyframes", ignore_errors=True)
                m = Mcp(program, folder)
                for name, given in [("look", {"films": [str(f)]}), ("motion", {"film": str(f)}), ("hear", {"film": str(f)}), ("render", {"film": str(f), "out": str(folder / f"{f.stem}.mp4")})]:
                    got = m.through(name, given, v["call"] or 3600)
                    print(h, name, f.name, "TIME LIMIT" if got["late"] else "error" if got["wrong"] else "done", f"{got['calls']} calls", f"longest {got['longest']:.1f} s", f"{len(got['text'].encode())} bytes", f"{m.told} progress messages so far", sep="\t", flush=True)
                    if got["late"]:
                        break
                m.p.kill()
    if a.what == "shell":
        for h, v in hosts.items():
            for f in chosen:
                shutil.rmtree(f.parent / ".postyframes", ignore_errors=True)
                runs, quiet = 0, 0
                while runs < 40:
                    got = shell(program, ["render", str(f), "-o", str(folder / f"{f.stem}.mp4")], folder, v["shell"])
                    runs, quiet = runs + 1, max(quiet, got["quiet"])
                    if got["code"] is not None:
                        break
                print(h, "render", f.name, f"code {got['code']}", f"{runs} runs", f"longest silence {quiet:.1f} s", "STOPPED FOR SILENCE" if v["quiet"] and quiet > v["quiet"] else "", sep="\t", flush=True)
    if a.what == "install":
        script = str(pathlib.Path(__file__).resolve().parent.parent / "install.sh")
        for said, names in [("Copilot's recommended list", ["*.githubusercontent.com", "codeload.github.com"]), ("that list and github.com", ["*.githubusercontent.com", "github.com"])]:
            got = subprocess.run(["sh", script], cwd=folder, env={**os.environ, "https_proxy": gate(names), "PF_HOME": str(folder / "bin")}, capture_output=True, text=True)
            print(said, f"code {got.returncode}", (got.stderr or got.stdout).strip().splitlines()[-1], sep="\t", flush=True)
    if a.what == "closed":
        for temp in (True, False):
            box = sandbox(str(folder), temp)
            if not box:
                print("no sandbox program here (sandbox-exec or bwrap): not tested")
                return
            for f in chosen:
                for t in [["guide"], ["things"], ["check", f.name], ["facts", f.name], ["motion", f.name], ["hear", f.name], ["look", f.name, "-o", "l.png"], ["still", f.name, "--at", "1", "-o", "s.png"], ["render", f.name, "-o", f"{f.stem}.mp4", "--draft"], ["codec", "get"]]:
                    got = shell(program, t, f.parent, before=box)
                    print("temp open" if temp else "temp closed", " ".join(t), f"code {got['code']}", (got["text"].strip().splitlines() or [""])[-1][:300], sep="\t", flush=True)


if __name__ == "__main__":
    main()
