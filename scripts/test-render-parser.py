#!/usr/bin/env python3
"""Run the Windows DLL oracle without starting the game, in a disposable directory."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin-dir", type=Path, default=ROOT.parent / "Bin",
                        help="directory containing the selected original DLLs")
    parser.add_argument("--wine", default="wine")
    parser.add_argument("--prefix", type=Path,
                        default=Path(os.environ.get("XDG_CACHE_HOME", Path.home() / ".cache")) / "shine-oracle-wine",
                        help="dedicated Wine prefix (created if missing)")
    parser.add_argument("--timeout", type=int, default=120)
    parser.add_argument("--avi", type=Path, help="AVI for the optional real-stream clock comparison")
    args = parser.parse_args()
    exe = ROOT / "target/i686-pc-windows-gnu/release/Shine.exe"
    if not exe.is_file():
        parser.error(f"build the Windows release executable first: {exe}")
    if not (args.bin_dir / "ShineEng.dll").is_file():
        parser.error(f"ShineEng.dll missing from {args.bin_dir}")

    env = {k: v for k, v in os.environ.items() if not k.startswith("SHINE_")}
    args.prefix.resolve().parent.mkdir(parents=True, exist_ok=True)
    env.update(WINEPREFIX=str(args.prefix.resolve()), WINEDEBUG="-all",
               SHINE_TEST_RENDER_PARSER="1")
    if args.avi:
        if not args.avi.is_file():
            parser.error(f"AVI not found: {args.avi}")
        env["SHINE_AVI_ORACLE_PATH"] = "Z:" + str(args.avi.resolve()).replace("/", "\\")
    parent = "/tmp/opencode" if Path("/tmp/opencode").is_dir() else None
    with tempfile.TemporaryDirectory(prefix="shine-parser-", dir=parent) as tmp:
        work = Path(tmp)
        shutil.copy2(exe, work / "Shine.exe")
        for dll in args.bin_dir.iterdir():
            if dll.is_file() and dll.suffix.lower() == ".dll":
                shutil.copy2(dll, work / dll.name)
        try:
            result = subprocess.run([args.wine, str(work / "Shine.exe")],
                                    cwd=work, env=env, timeout=args.timeout,
                                    capture_output=True, text=True, errors="replace")
        except (OSError, subprocess.TimeoutExpired) as error:
            print(f"Wine test failed to run: {error}", file=sys.stderr)
            return 1
        log_path = work / "shine-rust.log"
        log = log_path.read_text(errors="replace") if log_path.exists() else ""
        print(log or "(launcher log missing)", end="\n")
        if (result.returncode != 0
                or "renderer parser comparison passed:" not in log
                or "global reset comparison passed:" not in log
                or "object field comparison passed:" not in log
                or "AVI clock comparison passed:" not in log
                or (args.avi and ("AVI start clock comparison passed:" not in log
                                  or "AVI file comparison passed:" not in log
                                  or "AVI null-frame guard test passed:" not in log))):
            print(f"Oracle failed (Wine exit {result.returncode}).", file=sys.stderr)
            if result.stdout:
                print(result.stdout, file=sys.stderr)
            if result.stderr:
                print(result.stderr, file=sys.stderr)
            return 1
        print("PASS: parser, global-reset, object-field and AVI clock comparisons passed.")
        return 0


if __name__ == "__main__":
    sys.exit(main())
