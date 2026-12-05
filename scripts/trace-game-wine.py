#!/usr/bin/env python3
"""Stage an isolated game copy and collect a bounded first-use GDB trace."""
import argparse
import hashlib
import os
from pathlib import Path
import re
import select
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
ENGINE_HASH = "0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70"
OGL_HASH = "24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493"


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("game", type=Path, help="game directory containing Bin and Data")
    parser.add_argument("output", type=Path, help="new directory for trace and logs")
    parser.add_argument("--baseline-dir", type=Path,
                        help="copy selected ShineEng.dll and RendOGL.dll into staged game")
    parser.add_argument("--disable-intros", action="store_true",
                        help="rename intro AVI files only in the staged copy")
    parser.add_argument("--timeout", type=int, default=300,
                        help="maximum debugger session seconds (default: 300)")
    parser.add_argument("--manifest", type=Path, default=ROOT / "scripts/first-use-init.txt",
                        help="first-use manifest (default: curated startup entries)")
    parser.add_argument("--skip-mismatches", action="store_true",
                        help="skip and record entries with mismatched or unreadable bytes")
    parser.add_argument("--replace-console-link-check", action="store_true",
                        help="enable experimental Rust replacement for one call site")
    parser.add_argument("--original-render-parser", action="store_true",
                        help="disable the default Rust renderer parser replacement")
    args = parser.parse_args()
    game = args.game.resolve()
    output = args.output.resolve()
    exe = ROOT / "target/i686-pc-windows-gnu/release/Shine.exe"
    if not exe.is_file() or not (game / "Bin").is_dir() or not (game / "Data").is_dir():
        parser.error("build release launcher and provide game directory containing Bin and Data")
    if args.timeout <= 0:
        parser.error("--timeout must be positive")
    # Never stage our output inside the source installation.
    if output == game or game in output.parents:
        parser.error("output must be outside the source game directory")
    dlls = (args.baseline_dir or game / "Bin").resolve()
    for name, expected in [("ShineEng.dll", ENGINE_HASH), ("RendOGL.dll", OGL_HASH)]:
        if digest(dlls / name) != expected:
            parser.error(f"{dlls / name} does not match the selected baseline")
    output.mkdir(parents=False, exist_ok=False)
    env = {k: v for k, v in os.environ.items() if not k.startswith("SHINE_")}
    prefix_root = Path(os.environ.get("XDG_CACHE_HOME", Path.home() / ".cache"))
    prefix_root.mkdir(parents=True, exist_ok=True)
    env.update(WINEPREFIX=str((prefix_root / "shine-game-trace-wine").resolve()),
               WINEDEBUG="-all", SHINE_DEBUG_GAME_READY="1", SHINE_SKIP_CD_CHECK="1",
               DEBUGINFOD_URLS="")
    if args.skip_mismatches:
        env["SHINE_GDB_SKIP_MISMATCH"] = "1"
    if args.replace_console_link_check:
        env["SHINE_REPLACE_CONSOLE_LINK_CHECK"] = "1"
    if args.original_render_parser:
        env["SHINE_REPLACE_RENDER_PARSER"] = "0"
    trace = output / "first-use.txt"
    manifest = output / "manifest.txt"
    shutil.copy2(args.manifest, manifest)
    with tempfile.TemporaryDirectory(prefix="shine-game-trace-") as tmp:
        staged = Path(tmp) / "game"
        shutil.copytree(game, staged)
        bin_dir = staged / "Bin"
        shutil.copy2(exe, bin_dir / "Shine.exe")
        for name in ("ShineEng.dll", "RendOGL.dll"):
            shutil.copy2(dlls / name, bin_dir / name)
            if digest(bin_dir / name) != (ENGINE_HASH if name == "ShineEng.dll" else OGL_HASH):
                raise RuntimeError(f"staged {name} hash mismatch")
        if args.disable_intros:
            for name in ("introhtt.avi", "intronmg.avi"):
                video = staged / "Data" / "Video" / name
                if video.exists():
                    destination = video.with_name(video.name + ".disabled")
                    if destination.exists():
                        raise RuntimeError(f"cannot disable intro: {destination} already exists")
                    video.rename(destination)
        # Do not mistake a pre-existing, copied log for this process's output.
        launcher_log = bin_dir / "shine-rust.log"
        if launcher_log.exists():
            launcher_log.unlink()
        old_engine_log = bin_dir / "ShineLog.txt"
        if old_engine_log.exists():
            old_engine_log.unlink()
        server = subprocess.Popen(
            ["winedbg", "--gdb", "--no-start", str(bin_dir / "Shine.exe")],
            cwd=bin_dir, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
            text=True, bufsize=1, start_new_session=True)
        try:
            deadline = time.monotonic() + 60
            lines = []
            port = None
            while time.monotonic() < deadline and server.poll() is None:
                ready, _, _ = select.select([server.stdout], [], [], 1)
                if not ready:
                    continue
                line = server.stdout.readline()
                lines.append(line)
                match = re.search(r"target remote [^:\s]+:(\d+)", line)
                if match:
                    port = int(match.group(1))
                    break
            (output / "winedbg.txt").write_text("".join(lines))
            if port is None:
                raise RuntimeError("Wine debugger did not advertise a port")
            python = (
                "import re; "
                f"text=open({str(launcher_log)!r}).read(); "
                "assert 'game debugger-ready breakpoint' in text, 'unexpected debugger stop'; "
                "base=int(re.search(r'loaded engine=(0x[0-9a-fA-F]+)', text).group(1),16); "
                f"gdb.execute('shine-first-use %#x ' % base + {shlex.quote(str(manifest))!r} + ' ' + {shlex.quote(str(trace))!r})"
            )
            commands = ["set pagination off", "set confirm off",
                        f"target remote localhost:{port}", "continue",
                        f"source {shlex.quote(str(ROOT / 'scripts/first-use-gdb.py'))}",
                        f"python {python}", "continue"]
            argv = ["gdb", "-q", "-batch"]
            for command in commands:
                argv.extend(["-ex", command])
            print(f"Tracing staged game; output: {output}", flush=True)
            timed_out = False
            try:
                result = subprocess.run(argv, cwd=bin_dir, env=env, capture_output=True,
                                        text=True, timeout=args.timeout)
                stdout, stderr = result.stdout, result.stderr
                status = f"gdb_exit={result.returncode}\n"
            except subprocess.TimeoutExpired as exc:
                timed_out = True
                stdout = (exc.stdout or b"").decode(errors="replace") if isinstance(exc.stdout, bytes) else (exc.stdout or "")
                stderr = (exc.stderr or b"").decode(errors="replace") if isinstance(exc.stderr, bytes) else (exc.stderr or "")
                status = "timed_out=true; session may be incomplete\n"
            (output / "gdb.txt").write_text(stdout + "\n" + stderr)
        finally:
            if server.poll() is None:
                os.killpg(server.pid, signal.SIGTERM)
                try:
                    server.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    os.killpg(server.pid, signal.SIGKILL)
                    server.wait()
            if launcher_log.exists():
                shutil.copy2(launcher_log, output / "shine-rust.log")
            engine_log = bin_dir / "ShineLog.txt"
            if engine_log.exists():
                shutil.copy2(engine_log, output / "ShineLog.txt")
    if not trace.exists():
        raise RuntimeError(f"trace not installed; inspect {output / 'gdb.txt'} and launcher log")
    hits = trace.read_text().count("first-use rva=")
    log_path = output / "shine-rust.log"
    log = log_path.read_text(errors="replace") if log_path.exists() else ""
    returned = "ShineRun returned;" in log
    status += f"first_use_hits={hits}\nshine_run_returned={str(returned).lower()}\n"
    (output / "status.txt").write_text(status)
    print(f"Trace: {trace}; {hits} selected entries observed.")
    if timed_out or not returned:
        print("Game did not return normally; trace is incomplete. Inspect status and logs.", file=sys.stderr)
        return 2
    print("ShineRun returned; inspect engine log for errors and actual scenario coverage.")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError) as error:
        print(f"game trace failed: {error}", file=sys.stderr)
        sys.exit(1)
