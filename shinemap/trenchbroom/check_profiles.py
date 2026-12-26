"""Exercise the shipped TrenchBroom tool commands on a release build."""
import json
from pathlib import Path
import shlex
import struct
import subprocess
import sys
import tempfile
from zipfile import ZipFile


def check_effector_previews(executable, project):
    from effector_previews import build

    data = project / "Data"
    scripts = data / "Effectors"
    scripts.mkdir()
    (scripts / "a.ses").write_text("""\
.StartScript
Version (1.00)
.Effector 'Demo/Wall' ( Layer '0' ( Map = $lightmap ) Layer '1' ( Map = city/Tile.tga ) )
.Effector 'Panel' ( ShineMap ( MapTexture = city/Panel ) Layer '0' ( Map = city/Tile ) )
.Effector 'Trim' ( ShineMap ( MapTexture (city/Panel) ) Layer '0' ( Map = city/Tile ) )
.Effector '../outside' ( Layer '0' ( Map = city/Tile ) )
.Effector 'City/Tile' ( Layer '0' ( Map = city/Panel ) )
.Effector 'Missing' ( Layer '0' ( Map = city/Absent ) )
.EndScript
""")
    (scripts / "Z.ses").write_text(".Effector 'demo/wall' ( Layer '0' ( Map = city/Panel ) )")
    images = data / "Textures/City"
    images.mkdir()
    (images / "Tile.PNG").write_bytes(b"wall")
    (images / "Panel.png").write_bytes(b"panel")
    for version in (50, 51):
        output = data / f"Previews{version}.zip"
        build(executable, data, version, output)
        with ZipFile(output) as archive:
            assert archive.namelist() == [
                "Textures/demo/wall.png", "Textures/panel.png", "Textures/trim.png"
            ]
            assert archive.read("Textures/demo/wall.png") == b"wall"
            assert archive.read("Textures/panel.png") == b"panel"
            assert archive.read("Textures/trim.png") == b"panel"
        try:
            build(executable, data, version, output)
        except FileExistsError:
            pass
        else:
            raise AssertionError("Replaced an existing preview archive")


def check_leak_trail(executable, project, room, args, version):
    source = project / "Flood test-compile.map"
    trail = project / f"Flood test-{version}.lin"
    command = [executable, "--format", version[1:], "--textures",
               args[args.index("--textures") + 1], "--legacy-bugs",
               "--check-leaks", source.name, trail.name]
    source.write_bytes(room)
    subprocess.run(command, cwd=project, check=True)
    assert not trail.exists()
    # Remove the west wall. The outside flood reaches the light first.
    source.write_bytes(room[:room.index(b"// brush 0")] + room[room.index(b"// brush 1"):])
    result = subprocess.run(command, cwd=project, stderr=subprocess.PIPE)
    assert result.returncode == 1 and b"leak from entity 2" in result.stderr, result.stderr
    points = [tuple(map(float, line.split())) for line in trail.read_bytes().splitlines()]
    assert points == [(-4, 80, 168), (0, 80, 80), (80, 80, 120)], points
    trail.unlink()


def check_checkpoint(executable, project, room, args, version):
    # The stock room has no portals. Add a short floor-to-ceiling divider.
    divider = b"""{
( 64 0 0 ) ( 64 1 0 ) ( 64 0 1 ) a_city_1/Vil1 0 0 0 1 1
( 0 16 0 ) ( 0 16 1 ) ( 1 16 0 ) a_city_1/Vil1 0 0 0 1 1
( 0 0 16 ) ( 1 0 16 ) ( 0 1 16 ) a_city_1/Vil1 0 0 0 1 1
( 0 0 144 ) ( 0 1 144 ) ( 1 0 144 ) a_city_1/Vil1 0 0 0 1 1
( 0 56 0 ) ( 1 56 0 ) ( 0 56 1 ) a_city_1/Vil1 0 0 0 1 1
( 80 0 0 ) ( 80 0 1 ) ( 80 1 0 ) a_city_1/Vil1 0 0 0 1 1
}
"""
    divided = room.replace(b"// brush 0", divider + b"// brush 0", 1)
    source = project / "Divided room.map"
    source.write_bytes(divided)
    checkpoint = project / f"Divided room-{version}.vis"
    trial = args.copy()
    trial[-1] = source.name
    output = trial.index("--output") + 1
    trial[output] = "Initial.slv"
    command = [executable, "--vis-checkpoint", checkpoint]
    subprocess.run([*command, *trial], cwd=project, check=True)
    saved = checkpoint.read_bytes()
    source.write_bytes(divided.replace(b'"light" "300"', b'"light" "80"'))
    trial[output] = "Resumed.slv"
    run = subprocess.run([*command, *trial], cwd=project, check=True, stderr=subprocess.PIPE)
    assert b"reused " in run.stderr and b"reused 0/" not in run.stderr, run.stderr
    assert checkpoint.read_bytes() == saved
    trial[output] = "Fresh.slv"
    subprocess.run([executable, *trial], cwd=project, check=True)
    initial, resumed, fresh = [project / name for name in ("Initial.slv", "Resumed.slv", "Fresh.slv")]
    assert initial.read_bytes() != resumed.read_bytes() == fresh.read_bytes()
    for path in (initial, resumed, fresh):
        path.unlink()


def check(executable, project):
    source = Path(__file__).resolve().parent
    config = source / "Shine/CompilationProfiles.cfg"
    profiles = json.loads(config.read_text(encoding="utf-8"))["profiles"]
    (project / "Data/Textures").mkdir(parents=True)
    # Minimal SPCK v1 with uncompressed STX dimension headers. No game assets.
    materials = [b"Vil1", b"Vil2", b"POL1a", b"SR1"]
    archive = bytearray(struct.pack("<4s4I", b"SPCK", 1, 0, len(materials), 20))
    for i, material in enumerate(materials):
        following = len(archive) + 88 + 108 if i + 1 < len(materials) else -1
        archive.extend(struct.pack("<64s6i", material, 108, 108, following, -1, 0, 0))
        archive.extend(struct.pack("<32xII68x", 64, 64))
    (project / "Data/Textures/a_city_1.stx").write_bytes(archive)
    name = "Test room"
    tested = set()
    room = (source / "room.map").read_bytes()
    assert room.count(b'"light" "300"') == 1
    edited = room.replace(b'"light" "300"', b'"light" "80"')
    bases = {}
    updates = {}
    for profile in profiles:
        _, version, action = profile["name"].split()
        export, tool = profile["tasks"]
        assert export["type"] == "export" and export["stripTbProperties"]
        assert tool["tool"] == "${shinemap}" and tool["treatNonZeroResultCodeAsError"]
        # room.map is already exported. Use spaces in both substitutions
        # before tokenization to catch lost quotes in the profile.
        target = export["target"].replace("${MAP_BASE_NAME}", name)
        volume = action in ("Volume", "VolumeRelight")
        updating = action in ("Objects", "Relight", "VolumeRelight")
        (project / target).write_bytes(edited if updating else room)
        args = shlex.split(tool["parameters"].replace(
            "${GAME_DIR_PATH}", project.as_posix()
        ).replace("${MAP_BASE_NAME}", name))
        suffix = version + ("-volume" if volume else "")
        base = project / f"{name}-{suffix}.slv"
        out = project / args[args.index("--output") + 1]
        if volume:
            assert args[args.index("+light") + 1:-1] == ["-vol", "-radiosity", "1", "-x87"]
        if not updating:
            assert out == base and args[args.index("--format") + 1] == version[1:]
            assert ("-fast" in args) == (action == "FastVis")
        else:
            assert project / args[args.index("--from") + 1] == base and out != base
            assert "-onlyobjs" in args and ("+light" in args) == (action != "Objects")
        subprocess.run([executable, *args], cwd=project, check=True)
        data = out.read_bytes()
        assert data.startswith(b"SPCK")
        if action in ("FullVis", "Volume"):
            bases[suffix] = data
        if action == "FullVis":
            check_leak_trail(executable, project, room, args, version)
            check_checkpoint(executable, project, room, args, version)
        if updating:
            assert base.read_bytes() == bases[suffix] != data
            properties = project / f"{version}-{action}.map"
            subprocess.run([executable, "--export-objects", out, properties],
                           cwd=project, check=True)
            assert b'"light" "80"' in properties.read_bytes()
            updates[version, action] = out
        if action == "FastVis":
            out.unlink()  # FullVis deliberately uses the same base name.
        tested.add((version, action))
    expected = {(v, a) for v in ("v50", "v51")
                for a in ("FastVis", "FullVis", "Objects", "Relight")}
    assert tested == expected | {("v51", "Volume"), ("v51", "VolumeRelight")}
    assert bases["v51-volume"] != bases["v51"]
    # Recompile the edited room with exact VIS and the same volume settings.
    rebuilt = project / "volume-rebuilt.slv"
    edited_map = project / "volume-edited.map"
    edited_map.write_bytes(edited)
    subprocess.run([executable, "--format", "51", "--textures", project / "Data/Textures",
                    "--output", rebuilt, "+bsp", "+vis", "+light", "-vol", "-radiosity",
                    "1", "-x87", edited_map], cwd=project, check=True)
    assert rebuilt.read_bytes() == updates["v51", "VolumeRelight"].read_bytes()
    for version in ("v50", "v51"):
        # The combined edit and bake must equal a separate LIGHT pass.
        objects = updates[version, "Objects"]
        relit = updates[version, "Relight"].read_bytes()
        separate = project / f"{version}-separate.slv"
        subprocess.run([executable, "--textures", project / "Data/Textures",
                        "--output", separate, "+light", objects],
                       cwd=project, check=True)
        assert relit != objects.read_bytes()
        assert relit == separate.read_bytes()
    print(f"Passed {len(tested)} TrenchBroom profile commands")
    check_effector_previews(executable, project)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="Shine project ") as directory:
        check(Path(sys.argv[1]).resolve(strict=True), Path(directory))
