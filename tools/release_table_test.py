import copy
import json
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
FILMS = ["words", "shapes", "world", "clip", "long"]


def measured(*versions, system="Linux 6.17.0-1010-azure x86_64"):
    labels = "AB"[:len(versions)]
    summary = {k: {"median": v} for k, v in {"together": 400.0, "largest": 200.0, "processor": 20.0, "time": 8.0, "disk": 6.0}.items()}
    return {
        "computer": {"system": system, "processor": "A processor", "processors": 4, "memory_gb": 15.6, "power": "mains", "load": 0.5},
        "warnings": [], "ffmpeg": "ffmpeg version 6.1", "films": "abc", "cores": 2, "runs": 5,
        "programs": {l: {"version": f"postyframes {v}"} for l, v in zip(labels, versions)},
        "results": [{"film": f, "program": l, "summary": copy.deepcopy(summary), "runs": [{"frames": "3D by the processor"}]} for f in FILMS for l in labels],
    }


def number(kept, film, label, key, value):
    next(r for r in kept["results"] if (r["film"], r["program"]) == (film, label))["summary"][key]["median"] = value


class ReleaseTable(unittest.TestCase):
    def table(self, *files):
        with tempfile.TemporaryDirectory() as folder:
            paths = []
            for i, kept in enumerate(files):
                paths.append(os.path.join(folder, f"{i}.json"))
                with open(paths[-1], "w", encoding="utf-8") as f:
                    f.write(kept if isinstance(kept, str) else json.dumps(kept))
            done = subprocess.run([sys.executable, "-B", os.path.join(HERE, "release_table.py"), *paths], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        return done.returncode, done.stdout.decode("utf-8"), done.stderr.decode("utf-8", "replace")

    def refused(self, words, *files):
        code, out, said = self.table(*files)
        self.assertEqual((code, out), (1, ""), said)
        self.assertIn(words, said)
        self.assertNotIn("Traceback", said)

    def test_worse_and_better_stand_out_alike_and_small_changes_are_the_same(self):
        kept = measured("0.9.35", "0.9.37")
        number(kept, "words", "B", "together", 500.0)
        number(kept, "words", "B", "time", 6.0)
        number(kept, "clip", "B", "processor", 20.9)
        number(kept, "long", "B", "disk", 6.12)
        code, out, said = self.table(kept)
        self.assertEqual(code, 0, said)
        self.assertIn("| Only words | 400 → 500 MB, **+25.0 %, worse** | 20.0 → 20.0 s, same | 6.00 → 6.00 MB, same | 8.00 → 6.00 s, **-25.0 %, better** |", out)
        self.assertIn("20.0 → 20.9 s, same", out)
        self.assertIn("6.00 → 6.12 MB, **+2.0 %, worse**", out)
        self.assertIn("memory 5 %; processor 5 %; disk 1 %; time 5 %", out)
        self.assertNotIn("Note:", out)
        self.assertEqual(sum(l.startswith("|") for l in out.splitlines()), 7)

    def test_two_files_give_the_same_table_as_one(self):
        old, new = measured("0.9.35"), measured("0.9.37")
        self.assertEqual(self.table(old, new), self.table(measured("0.9.35", "0.9.37")))

    def test_time_on_windows_has_a_wider_limit(self):
        kept = measured("0.9.35", "0.9.37", system="Windows 2025")
        number(kept, "words", "B", "time", 8.6)
        self.assertIn("8.00 → 8.60 s, same", self.table(kept)[1])

    def test_what_cannot_be_compared_gets_no_table(self):
        self.refused("Both measurements are of version 0.9.37", measured("0.9.37", "0.9.37"))
        self.refused("Give the older one first", measured("0.9.37"), measured("0.9.35"))
        self.refused("0.9.10, then 0.9.9", measured("0.9.10", "0.9.9"))
        self.refused("does not say which version", measured("version", "0.9.37"))
        for key, value in [("processor", "Another"), ("processors", 8), ("memory_gb", 7.8), ("system", "macOS 27.2 arm64")]:
            other = measured("0.9.37")
            other["computer"][key] = value
            self.refused("Measure both versions on one computer", measured("0.9.35"), other)
        other = measured("0.9.37")
        other["films"] = "def"
        self.refused("films: abc, then def", measured("0.9.35"), other)

    def test_a_missing_film_or_number_is_named(self):
        kept = measured("0.9.35", "0.9.37")
        kept["results"] = [r for r in kept["results"] if (r["film"], r["program"]) != ("clip", "B")]
        self.refused("Memory of the film 'clip' in 0.9.37", kept)
        kept = measured("0.9.35", "0.9.37")
        number(kept, "long", "A", "disk", None)
        self.refused("missing: Disk of the film 'long' in 0.9.35.", kept)

    def test_files_that_do_not_fit_are_refused(self):
        self.refused("is not a file that tools/measure.py wrote", "{}")
        self.refused("is not a file that tools/measure.py wrote", "no json")
        self.refused("Give a second file", measured("0.9.37"))
        self.refused("holds 2 programs", measured("0.9.35", "0.9.36"), measured("0.9.37"))

    def test_another_way_of_drawing_and_a_busy_computer_are_said(self):
        kept = measured("0.9.35", "0.9.37")
        kept["results"][5]["runs"][0]["frames"] = "3D by the graphics chip"
        kept["warnings"] = ["The computer is busy."]
        kept["computer"]["load"] = 3.0
        number(kept, "words", "B", "time", 6.0)
        kept["runs"] = 3
        out = self.table(kept)[1]
        self.assertEqual(out.count("not comparable"), 4)
        self.assertEqual(out.count("s, not judged"), 8)
        self.assertNotIn("better**", out)
        for note in ["The 3D world was not drawn the same way: by processor in v0.9.35, by graphics chip in v0.9.37.", "here are fewer", "The computer is busy."]:
            self.assertIn(note, out)


if __name__ == "__main__":
    unittest.main()
