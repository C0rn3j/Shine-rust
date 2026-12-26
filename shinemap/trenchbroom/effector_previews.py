"""Build a TrenchBroom-only ZIP of static SES previews from unpacked PNGs."""
import argparse
from pathlib import Path
import re
import subprocess
from zipfile import ZipFile


def build(compiler, data, version, output):
    root = data / "Textures"
    if not root.is_dir():
        raise FileNotFoundError(root)
    images = subprocess.check_output([
        compiler, "--format", str(version), "--list-effector-images", data / "Effectors"
    ])
    # Never use an SES path to open a file. Only index existing previews.
    previews = {}
    for path in root.rglob("*"):
        if path.suffix.lower() not in (".png", ".tga") or path.is_symlink() or not path.is_file():
            continue
        key = path.relative_to(root).with_suffix("").as_posix().lower()
        if key in previews:
            raise ValueError(f"Ambiguous preview: {previews[key]} and {path}")
        previews[key] = path
    aliases = {}
    missing = 0
    for line in images.splitlines():
        name, image = line.replace(b"\\", b"/").split(b"\t")
        if not all(re.fullmatch(rb"[a-z0-9_-][a-z0-9_.-]*", part) for part in name.split(b"/")):
            print(f"Skipping unsupported effector name: {name!r}")
            continue
        name = name.decode("ascii")
        if name in previews or name in aliases:
            continue
        image = image.split(b".", 1)[0].decode("utf-8", errors="replace")
        if image not in previews:
            missing += 1
            continue
        aliases[name] = previews[image]
    if not aliases:
        raise ValueError(f"No new aliases; {missing} missing source images")
    stream = output.open("xb")
    try:
        with stream, ZipFile(stream, "w") as archive:
            for name, path in aliases.items():
                archive.write(path, f"Textures/{name}{path.suffix.lower()}")
    except BaseException:
        output.unlink(missing_ok=True)
        raise
    print(f"Wrote {len(aliases)} previews to {output}; {missing} missing source images")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler", type=Path)
    parser.add_argument("data", type=Path, help="Project Data directory containing Effectors and Textures")
    parser.add_argument("--format", type=int, choices=[50, 51], default=50)
    args = parser.parse_args()
    try:
        build(args.compiler.resolve(strict=True), args.data, args.format, args.data / "ShinePreviews.zip")
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"Preview generation failed: {error}\n")
