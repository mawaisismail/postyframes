import os
import sys
import tempfile
import unittest

import first

FAKE = """import os
import sys

step = sys.argv[1]
if step == "version":
    print("postyframes 9.9.9")
if step == os.environ.get("FAKE_STOPS"):
    print("the film cannot be made here")
    sys.exit(1)
if step == "render":
    if not os.path.isfile("cured"):
        print("No encoder. Run `postyframes codec get`.")
        sys.exit(1)
    with open("film.mp4", "wb") as f:
        f.write(b"\\0\\0\\0\\x18ftypisom" + b"moov" + b"mdat" + bytes(20000))
if step == "codec":
    open("cured", "w").close()
"""


class First(unittest.TestCase):
    def walk(self, stops=None):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        fake = os.path.join(folder.name, "fake.py")
        with open(fake, "w", encoding="utf-8") as f:
            f.write(FAKE)
        walk = first.Walk("npx", 60)
        self.addCleanup(first.shutil.rmtree, walk.root, True)
        walk.program = [sys.executable, fake]
        if stops:
            walk.env["FAKE_STOPS"] = stops
        return walk, walk.go()

    def test_the_cure_that_the_program_names_is_taken_and_the_film_can_be_played(self):
        walk, film = self.walk()
        self.assertTrue(film)
        self.assertEqual(walk.version, "9.9.9")
        self.assertEqual([s["step"] for s in walk.steps], ["version", "guide", "start", "check", "render", "cure: postyframes codec get", "render again"])

    def test_a_step_that_stops_ends_the_walk_and_shows_what_was_said(self):
        walk, film = self.walk("check")
        self.assertFalse(film)
        self.assertEqual(walk.steps[-1]["step"], "check")
        self.assertIn("the film cannot be made here", walk.steps[-1]["said"])


if __name__ == "__main__":
    unittest.main()
