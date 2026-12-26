"""Launch a compiled map with the Rust Win32 launcher and original game DLLs."""

import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile


def preview(game, level, port):
    game = game.resolve(strict=True)
    binary = game / "Bin" / "Shine.exe"
    maps = game / "Data" / "Maps"
    for path in (binary, binary.with_name("ShineEng.dll"), binary.with_name("RendOGL.dll")):
        if not path.is_file():
            raise FileNotFoundError(path)
    command = [str(binary)]
    if os.name != "nt":
        command.insert(0, "wine")
    if port is not None:
        command.extend(["-udpport", str(port)])

    # Keep paths, spaces and console metacharacters out of the engine command.
    # Close the temporary file before launching so Windows can reopen it.
    with level.open("rb") as source:
        if level.suffix.lower() != ".slv" or source.read(4) != b"SPCK":
            raise ValueError(f"Expected a compiled .slv archive: {level}")
        source.seek(0)
        staged = tempfile.NamedTemporaryFile(dir=maps, prefix="tb", suffix=".slv", delete=False)
        target = Path(staged.name)
        try:
            with staged:
                shutil.copyfileobj(source, staged)
            env = dict(os.environ, SHINE_STARTUP_CMDS=f"sv_GameType DM;lev {target.stem} Deathmatch")
            return subprocess.run(command, cwd=binary.parent, env=env).returncode
        finally:
            target.unlink(missing_ok=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--game", type=Path, required=True, help="Trusted test installation containing Bin and Data")
    parser.add_argument("--port", type=int, help="Optional game UDP port (1–65535)")
    parser.add_argument("level", type=Path, help="Compiled .slv to preview")
    args = parser.parse_args()
    if args.port is not None and not 1 <= args.port <= 65535:
        parser.error("--port must be between 1 and 65535")
    try:
        raise SystemExit(preview(args.game, args.level, args.port))
    except (OSError, ValueError) as error:
        parser.exit(2, f"Preview failed: {error}\n")
