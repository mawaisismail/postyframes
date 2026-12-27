import pathlib, re, shutil, subprocess, sys
import types

here = pathlib.Path(__file__).resolve().parent
m = types.ModuleType("measured")
m.__file__ = str(here / "measure.py")
text = (here / "measure_a.py").read_text()
assert text.rstrip().endswith("\nmain()")
exec(compile(text.rstrip()[:-6], "measure_a.py", "exec"), m.__dict__)

SIZE, KINDS = sys.argv.pop(1), sys.argv.pop(1).split(",")


def films(at):
    made = {}
    subprocess.run([sys.executable, str(m.ROOT / "tools" / "worlds16.py"), str(at), SIZE], check=True)
    for kind in KINDS:
        if (at / kind).is_dir():
            made[kind] = at / kind
            continue
        made[kind] = at / kind
        if kind == "nursery":
            made[kind].mkdir()
            (made[kind] / "film.html").write_text((m.ROOT / "examples" / "nursery.html").read_text())
        else:
            shutil.copytree(m.ROOT / "templates" / kind, made[kind])
    return made


m.films = films
m.main()
