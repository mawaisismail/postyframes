import contextlib
import io
import os
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import near


class Near(unittest.TestCase):
    def setUp(self):
        quiet = mock.patch.dict(os.environ)
        quiet.start()
        self.addCleanup(quiet.stop)
        os.environ.pop("GITHUB_OUTPUT", None)
        self.folder = tempfile.TemporaryDirectory()
        self.root = Path(self.folder.name)
        for name, text in {
            "tests/cli.rs": "#[test]\nfn a_clip_slows() {}\nfn a_helper() {}\n#[test]\n#[cfg(unix)]\nfn a_door_shuts() {}\n",
            "tests/marks.rs": "#[test]\nfn a_ring_is_round() {}\n",
            "src/main.rs": "mod ramp;\n",
            "src/web.rs": "mod ramp;\nmod h264;\n",
            "src/ramp.rs": "#[test]\nfn a_speed_is_kept() {}\n",
            "src/h264.rs": "#[test]\nfn a_picture_is_read() {}\n",
        }.items():
            file = self.root / name
            file.parent.mkdir(exist_ok=True)
            file.write_text(text)

    def tearDown(self):
        self.folder.cleanup()

    def run_with(self, names, output, code):
        said = io.StringIO()
        with mock.patch("near.subprocess.Popen") as cargo, contextlib.redirect_stdout(said):
            cargo.return_value.stdout = iter(output.splitlines(True))
            cargo.return_value.wait.return_value = code
            return near.main(names, self.root), said.getvalue(), cargo

    def test_only_the_programs_that_hold_the_names_are_picked(self):
        tests = near.known(self.root)
        for names, programs in [(["slows"], ["--test cli"]), (["door", "a_clip"], ["--test cli"]), (["door", "ring"], ["--test cli", "--test marks"]), (["ramp"], ["--bin postyframes"]), (["picture_is_read"], ["--lib"])]:
            self.assertEqual(near.pick(names, tests), (programs, []))

    def test_a_misspelt_name_is_red_and_builds_nothing(self):
        code, said, cargo = self.run_with(["a_clip_slows", "a_clip_slwos"], "", 0)
        self.assertEqual(code, 1)
        self.assertFalse(cargo.called)
        self.assertIn("a_clip_slwos", said)
        self.assertIn("Close to it: a_clip_slows", said)
        self.assertIn("Close to it: a_clip_slows", self.run_with(["clip_slwos"], "", 0)[1])

    def test_options_are_handed_on_and_are_no_names(self):
        code, _, cargo = self.run_with(["slows", "--nocapture", "--test-threads=1"], "test a_clip_slows ... a word of its own\nok\n", 0)
        self.assertEqual(code, 0)
        self.assertEqual(cargo.call_args.args[0][-4:], ["--", "slows", "--nocapture", "--test-threads=1"])
        self.assertEqual(self.run_with(["--nocapture"], "", 0)[0], 1)

    def test_a_helper_is_no_test(self):
        self.assertEqual(self.run_with(["a_helper"], "", 0)[0], 1)

    def test_a_red_result_stays_red(self):
        code, said, _ = self.run_with(["slows"], "test a_clip_slows ... FAILED\n", 101)
        self.assertEqual(code, 101)
        self.assertIn("Test programs built: --test cli. Red.", said)

    def test_a_green_result_needs_every_name_to_have_run(self):
        self.assertEqual(self.run_with(["slows"], "test a_clip_slows ... ok\n", 0)[0], 0)
        for output in ["", "test a_clip_slows ... ignored\n", "test a_ring_is_round ... ok\n"]:
            self.assertEqual(self.run_with(["slows"], output, 0)[0], 1, output)

    def test_libraries_are_kept_only_after_a_test_has_run(self):
        told = self.root / "told"
        with mock.patch.dict(os.environ, {"GITHUB_OUTPUT": str(told)}):
            self.run_with(["slwos"], "", 0)
            self.run_with(["slows"], "", 101)
            self.assertFalse(told.exists())
            self.run_with(["slows"], "test a_clip_slows ... FAILED\n", 101)
        self.assertEqual(told.read_text(), "built=yes\n")


if __name__ == "__main__":
    unittest.main()
