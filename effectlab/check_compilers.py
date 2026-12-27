"""Rebuild centered EffectLab sections and compare with recorded Wine results."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

from generate import DATA, ROOT, generate, pack_labels


def main():
    subprocess.run(["cargo", "build", "--locked", "--release", "--target-dir", "target",
                    "--bin", "stxtool"], cwd=ROOT, check=True)
    with tempfile.TemporaryDirectory(prefix="EffectLab sections ") as tmp:
        for section in (1, 2, 3):
            out = Path(tmp) / str(section)
            generate(out, section=section)
            pack_labels(out, json.loads((out / "shots.json").read_text()))
            textures = out / "Textures"
            textures.mkdir()
            for archive in (DATA / "Textures").iterdir():
                (textures / archive.name).symlink_to(archive)
            (textures / "labid.stx").symlink_to(out / "labid.stx")
            scripts = out / "Effectors"
            scripts.mkdir()
            for item in (DATA / "Effectors").iterdir():
                (scripts / item.name).symlink_to(item, target_is_directory=item.is_dir())
            if (out / "LabSprays.ses").exists():
                (scripts / "LabSprays.ses").symlink_to(out / "LabSprays.ses")
        subprocess.run(["cargo", "test", "--release", "--locked", "-p", "shinemap",
                        "--test", "parity", "--", "--ignored", "--exact",
                        "original_effectlab_sections"], cwd=ROOT, check=True,
                       env=dict(os.environ, SHINEMAP_EFFECTLAB=tmp))


if __name__ == "__main__":
    main()
