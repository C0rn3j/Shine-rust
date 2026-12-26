"""Exercise preview staging without running Wine or the game."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from preview import preview


class PreviewTest(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory(prefix="Shine preview ")
        self.addCleanup(directory.cleanup)
        self.game = Path(directory.name).resolve()
        self.maps = self.game / "Data/Maps"
        self.maps.mkdir(parents=True)
        self.bin = self.game / "Bin"
        self.bin.mkdir()
        for name in ("Shine.exe", "ShineEng.dll", "RendOGL.dll"):
            (self.bin / name).touch()
        self.level = self.maps / "room; with spaces.slv"
        self.level.write_bytes(b"SPCKtest")

    def test_launch(self):
        def launch(command, cwd, env):
            self.assertEqual(cwd, self.bin)
            self.assertEqual(command[-3:], [str(self.bin / "Shine.exe"), "-udpport", "32803"])
            if os.name != "nt":
                self.assertEqual(command[0], "wine")
            staged, = set(self.maps.iterdir()) - {self.level}
            self.assertEqual(staged.read_bytes(), self.level.read_bytes())
            self.assertRegex(staged.name, r"^tb[a-z0-9_]+\.slv$")
            self.assertEqual(env["SHINE_STARTUP_CMDS"], f"sv_GameType DM;lev {staged.stem} Deathmatch")
            return subprocess.CompletedProcess(command, 1)

        with patch("preview.subprocess.run", launch):
            self.assertEqual(preview(self.game, self.level, 32803), 1)
        self.assertEqual(list(self.maps.iterdir()), [self.level])
        self.assertEqual(self.level.read_bytes(), b"SPCKtest")

    def test_launch_failure(self):
        with patch("preview.subprocess.run", side_effect=OSError("cannot start")):
            with self.assertRaisesRegex(OSError, "cannot start"):
                preview(self.game, self.level, None)
        self.assertEqual(list(self.maps.iterdir()), [self.level])

    def test_invalid_input(self):
        self.level.write_bytes(b"invalid")
        with patch("preview.subprocess.run") as launch:
            with self.assertRaises(ValueError):
                preview(self.game, self.level, None)
            launch.assert_not_called()
        self.assertEqual(list(self.maps.iterdir()), [self.level])


if __name__ == "__main__":
    unittest.main()
