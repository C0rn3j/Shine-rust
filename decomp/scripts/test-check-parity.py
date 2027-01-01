#!/usr/bin/env python3
"""Unit tests for the ShineEng parity wrapper."""

import os
import subprocess
import sys
import unittest
from contextlib import redirect_stderr
from io import StringIO
from pathlib import Path
from unittest.mock import call, patch

import check_parity

SCRIPT_DIR = Path(__file__).resolve().parent
TARGET = ["--target", "ShineEng"]


@patch("sys.stdout", new=StringIO())
class CheckParityTests(unittest.TestCase):
    @patch.dict(os.environ, DECOMP_BUILD_DIR="custom build")
    def test_commands_and_inherited_build_directory(self):
        def command(script, *options):
            return call([sys.executable, str(SCRIPT_DIR / script), *options])

        for force in ([], ["--force"]):
            with self.subTest(force=force), patch("subprocess.run") as run:
                run.return_value.returncode = 0
                self.assertEqual(check_parity.main(TARGET + force), 0)
                self.assertEqual(run.call_args_list, [
                    command("build.py", *TARGET, *force),
                    command("diff_func.py", *TARGET, "--only-diffs"),
                    command("verify_shineeng.py"),
                    command("link_shineeng.py"),
                ])
                self.assertEqual(os.environ["DECOMP_BUILD_DIR"], "custom build")

    def test_stops_at_first_failure_and_returns_its_status(self):
        for step in range(4):
            with self.subTest(step=step), patch("subprocess.run") as run:
                run.side_effect = [subprocess.CompletedProcess([], code) for code in [0] * step + [7]]
                self.assertEqual(check_parity.main(TARGET), 7)
                self.assertEqual(run.call_count, step + 1)

    @patch("subprocess.run")
    def test_requires_shineeng_target(self, run):
        for args in ([], ["--target", "RendOGL"]):
            with self.subTest(args=args), redirect_stderr(StringIO()), self.assertRaises(SystemExit) as error:
                check_parity.main(args)
            self.assertEqual(error.exception.code, 2)
        run.assert_not_called()


if __name__ == "__main__":
    unittest.main()
