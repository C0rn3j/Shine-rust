#!/usr/bin/env python3
"""Build ShineEng and check function, relocation, and whole-file parity."""

import argparse
import subprocess
import sys
from pathlib import Path

SCRIPT_DIR = Path(__file__).resolve().parent


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", required=True, choices=["ShineEng"])
    parser.add_argument("--force", action="store_true", help="Rebuild all units")
    args = parser.parse_args(argv)

    build = ["build.py", "--target", args.target]
    if args.force:
        build.append("--force")
    steps = [
        build,
        ["diff_func.py", "--target", args.target, "--only-diffs"],
        ["verify_shineeng.py"],
        ["link_shineeng.py"],
    ]
    for script, *options in steps:
        print("+", script, *options, flush=True)
        result = subprocess.run([sys.executable, str(SCRIPT_DIR / script), *options])
        if result.returncode:
            return result.returncode
    return 0


if __name__ == "__main__":
    sys.exit(main())
