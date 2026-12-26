"""Collect original and native comparisons at selected bays, serially."""
import argparse
import subprocess
import sys
from pathlib import Path

from generate import generate, compile_map

DEFAULT = ["Materials12", "Flags11", "Animation08", "Water02", "Fire01", "Lighting01",
           "Mirrors01", "Mirrors09", "Atmosphere01", "Atmosphere02", "Atmosphere05", "Particles07",
           "Interactive02", "Physics02", "Gameplay02"]

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("out", type=Path)
    parser.add_argument("--gallery", action="store_true", help="Include native gallery at Flags11")
    parser.add_argument("bays", nargs="*", default=DEFAULT)
    args = parser.parse_args()
    args.out.mkdir(parents=True)
    failed = []
    for key in args.bays:
        if not key.isascii() or not key.isalnum():
            parser.error(f"Invalid bay {key}")
        lab = args.out / key
        try:
            # The engine supports one sky effector per map.
            generate(lab, start=key, only=key if key in ("Atmosphere01", "Atmosphere02") else None)
            compile_map(lab)
            with (lab / "run.log").open("w") as log:
                command = [sys.executable, Path(__file__).with_name("compare.py"), lab, lab / "captures"]
                if key == "Flags11" and args.gallery:
                    command.append("--gallery")
                subprocess.run(command, stdout=log, stderr=subprocess.STDOUT, check=True)
        except subprocess.CalledProcessError:
            failed.append(key)
    if failed:
        sys.exit(f"Failed: {failed}")
