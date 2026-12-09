#!/usr/bin/env python3
"""Exercise the synthetic renderer factory stop in a disposable Wine directory."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import argparse
import re

parser = argparse.ArgumentParser()
parser.add_argument("--visible", action="store_true", help="show and present the isolated windowed diagnostic")
parser.add_argument("--t00", type=Path, help="explicit T00.stx to upload and draw in the visible diagnostic")
parser.add_argument("--engine-assets", action="store_true", help="draw WHITE loaded through the synthetic engine texture-directory input")
args = parser.parse_args()
if args.t00 and not args.visible:
    parser.error("--t00 requires --visible")
if args.engine_assets and (not args.visible or args.t00):
    parser.error("--engine-assets requires --visible and cannot be combined with --t00")
root = Path(__file__).resolve().parents[1]
exe = root / "target/i686-pc-windows-gnu/release/Shine.exe"
with tempfile.TemporaryDirectory(prefix="shine-renderer-trap-", dir="/tmp/opencode") as tmp:
    bin_dir = Path(tmp) / "Bin"
    bin_dir.mkdir()
    shutil.copy2(exe, bin_dir / "Shine.exe")
    for source in (root.parent / "Bin", root.parent / "NMG/HTT/Bin"):
        present = {p.name.lower() for p in bin_dir.iterdir()}
        for dll in source.glob("*.dll"):
            if dll.name.lower() not in present and dll.name.lower() != "rendogl.dll":
                shutil.copy2(dll, bin_dir / dll.name)
    env = {k: v for k, v in os.environ.items() if not k.startswith("SHINE_")}
    env.update(WINEPREFIX="/tmp/opencode/shine-oracle-wine", WINEDEBUG="-all",
               SHINE_RUST_RENDERER="1", SHINE_RUST_RENDERER_TRAP="1",
               SHINE_TEST_RUST_RENDERER_TRAP="1")
    textures = bin_dir / "textures"
    textures.mkdir()
    for name in ("T00.stx", "Lens.stx"):
        shutil.copy2(root.parent / "NMG/HTT/Data/Textures" / name, textures / name)
    missing_lens = bin_dir / "missing-lens"
    missing_lens.mkdir()
    shutil.copy2(textures / "T00.stx", missing_lens / "T00.stx")
    invalid_assets = bin_dir / "invalid-assets"
    invalid_assets.mkdir()
    (invalid_assets / "T00.stx").write_bytes(b"not an archive")
    for case in ("success", "unsafe_return", "initialized_getter", "texture_trap", "effector_trap", "cursor_trap", "slot_27", "slot_64", "assets", "missing_assets", "missing_lens", "invalid_assets", "missing_export", "missing_cvar", "duplicate_filter", "bad_filter", "window", "engine_window"):
        logfile = bin_dir / "shine-rust.log"
        if logfile.exists():
            logfile.unlink()
        env.pop("SHINE_TEST_RUST_RENDERER_MISSING_EXPORT", None)
        env.pop("SHINE_TEST_RUST_RENDERER_MISSING_CVAR", None)
        env.pop("SHINE_TEST_RUST_RENDERER_WINDOW", None)
        env.pop("SHINE_TEST_RUST_RENDERER_ENGINE_WINDOW", None)
        env.pop("SHINE_TEST_RUST_RENDERER_DUPLICATE_FILTER", None)
        env.pop("SHINE_TEST_RUST_RENDERER_BAD_FILTER", None)
        env.pop("SHINE_TEST_RUST_RENDERER_VISIBLE", None)
        env.pop("SHINE_TEST_RUST_RENDERER_T00", None)
        env.pop("SHINE_TEST_RUST_RENDERER_ASSET_DIRECTORY", None)
        # Most cases exercise the explicit diagnostic-stop opt-out. The
        # unsafe_return case checks that an unset switch now enables return.
        env["SHINE_RUST_RENDERER_UNSAFE_RETURN"] = "0"
        env.pop("SHINE_TEST_RUST_RENDERER_RETURN", None)
        env.pop("SHINE_TEST_RUST_RENDERER_MISSING_SLOT", None)
        env.pop("SHINE_TEST_RUST_RENDERER_INITIALIZED_GETTER", None)
        env.pop("SHINE_TEST_RUST_RENDERER_TEXTURE_TRAP", None)
        env.pop("SHINE_TEST_RUST_RENDERER_EFFECTOR_TRAP", None)
        if case in ("unsafe_return", "initialized_getter", "texture_trap", "effector_trap", "cursor_trap") or case.startswith("slot_"):
            if case == "unsafe_return":
                env.pop("SHINE_RUST_RENDERER_UNSAFE_RETURN")
            else:
                env["SHINE_RUST_RENDERER_UNSAFE_RETURN"] = "1"
            env["SHINE_TEST_RUST_RENDERER_RETURN"] = "1"
            if case == "initialized_getter":
                env["SHINE_TEST_RUST_RENDERER_INITIALIZED_GETTER"] = "1"
            if case == "texture_trap":
                env["SHINE_TEST_RUST_RENDERER_TEXTURE_TRAP"] = "1"
            if case == "effector_trap":
                env["SHINE_TEST_RUST_RENDERER_EFFECTOR_TRAP"] = "1"
            if case == "cursor_trap":
                env["SHINE_TEST_RUST_RENDERER_EFFECTOR_TRAP"] = "cursor"
            if case.startswith("slot_"):
                env["SHINE_TEST_RUST_RENDERER_MISSING_SLOT"] = case.removeprefix("slot_")
        if case == "missing_export":
            env["SHINE_TEST_RUST_RENDERER_MISSING_EXPORT"] = "1"
        if case == "missing_cvar":
            env["SHINE_TEST_RUST_RENDERER_MISSING_CVAR"] = "1"
        if case == "duplicate_filter":
            env["SHINE_TEST_RUST_RENDERER_DUPLICATE_FILTER"] = "1"
        if case == "bad_filter":
            env["SHINE_TEST_RUST_RENDERER_BAD_FILTER"] = "1"
        if case in ("assets", "missing_assets", "missing_lens", "invalid_assets"):
            directory = {"assets": textures, "missing_assets": bin_dir / "missing-textures",
                         "missing_lens": missing_lens, "invalid_assets": invalid_assets}[case]
            env["SHINE_TEST_RUST_RENDERER_ASSET_DIRECTORY"] = "Z:" + str(directory).replace("/", "\\")
        if case in ("window", "engine_window"):
            env["SHINE_TEST_RUST_RENDERER_WINDOW"] = "1"
        if case == "window" and args.visible:
            env["SHINE_TEST_RUST_RENDERER_VISIBLE"] = "1"
            if args.engine_assets:
                env["SHINE_TEST_RUST_RENDERER_ASSET_DIRECTORY"] = "Z:" + str(textures).replace("/", "\\")
            if args.t00:
                # The disposable Wine prefix maps the Unix root to Z:.
                env["SHINE_TEST_RUST_RENDERER_T00"] = "Z:" + str(args.t00.resolve()).replace("/", "\\")
        if case == "engine_window":
            env["SHINE_TEST_RUST_RENDERER_ENGINE_WINDOW"] = "1"
        run = subprocess.run(["wine", str(bin_dir / "Shine.exe")], cwd=bin_dir,
                             env=env, timeout=120, capture_output=True)
        log = logfile.read_text(errors="replace") if logfile.exists() else ""
        expected = ["renderer trap synthetic test: invoking loader",
                    "experimental factory published placeholder registries"]
        if case in ("unsafe_return", "initialized_getter", "texture_trap", "effector_trap", "cursor_trap") or case.startswith("slot_"):
            expected += ["synthetic-only initializer return without a window",
                         "UNSAFE returning incomplete renderer object to engine",
                         "synthetic test: unsafe object and registry output returned",
                         "empty effector registry header and table verified"]
            if case.startswith("slot_"):
                expected.append(f"unimplemented virtual method slot +0x{int(case[5:]) * 4:03x}; aborting before returning to engine")
            if case == "initialized_getter":
                expected.append("synthetic test: initialized getter reads object field")
                expected.append("synthetic test: factory value getter returns 4")
            if case == "texture_trap":
                expected.append('texture load +0x0ac name="T00/white" second_arg=0x1234 failed: null texture directory; aborting')
            if case == "effector_trap":
                expected.append('unimplemented effector slot +0x0f4 name="Interface" name_status=terminated selector=-1 media_type=6 flags=0x1234')
            if case == "cursor_trap":
                expected.append("Cursor preparation failed: null texture directory")
                expected.append('unimplemented effector slot +0x0f4 name="Cursor" name_status=terminated selector=-1 media_type=6 flags=0x0')
        elif case == "missing_export":
            expected.append("driver probe failed: missing driver export shine_test_missing_gl_export; libraries released")
        elif case == "missing_cvar":
            expected.append("video settings failed: missing cvar vid_height")
        elif case == "duplicate_filter":
            expected.append("texture filter registration failed: gl_TextureFilter already registered")
        elif case == "bad_filter":
            expected.append("texture filter registration failed: unsupported gl_TextureFilter invalid")
        elif case == "missing_assets":
            expected.append("startup texture sources failed: T00.stx: open failed:")
        elif case == "missing_lens":
            expected.append("startup texture sources failed: Lens.stx: open failed:")
        elif case == "invalid_assets":
            expected.append("startup texture sources failed: T00.stx: InvalidHeader")
        elif case == "assets":
            expected += ["startup texture sources loaded from engine directory: notex=64x64 white=64x64 dot_r=64x64",
                         "UNIMPLEMENTED window/context creation"]
        elif case in ("window", "engine_window"):
            expected += ["video settings 800x600", "registered gl_TextureFilter=GL_LINEAR_MIPMAP_NEAREST"]
            if case == "window" and args.visible:
                expected += ["diagnostic fog-textured quad drawn; center/corner pixels verified",
                             "synthetic Cursor GL blend and quad readback verified",
                             "nested WGL context restored previous context and DC",
                             "Rust renderer: diagnostic presented ",
                             "temporary WGL context created; GL_RENDERER="]
                if args.t00:
                    expected.append("explicit T00 WHITE source uploaded, texture readback matched and quad verified")
                if args.engine_assets:
                    expected.append("engine-directory T00 WHITE source uploaded, texture readback matched and quad verified")
                    expected.append("engine-directory T00 NOTEX source drawn; sampled source color and corner verified")
                    expected.append("experimental registry texture upload readback verified")
                frames = re.search(r"diagnostic presented (\d+) frames", log)
                if frames is None or int(frames.group(1)) < 2:
                    raise SystemExit(f"fewer than two frames presented:\n{log}\n{run.stderr!r}")
                print("Presented diagnostic frames:", frames.group(1))
            if not any(item in log for item in (
                "temporary WGL context created; GL_RENDERER=",
                "temporary WGL context failed:",
            )):
                raise SystemExit(f"graphical probe produced no result:\n{log}\n{run.stderr!r}")
            print("Graphical probe:", next(line for line in log.splitlines() if "temporary WGL context " in line))
            if "temporary WGL context created; GL_RENDERER=" in log and "core GL state and configured texture parameters verified" not in log:
                raise SystemExit(f"graphics succeeded without initial state:\n{log}")
            if "temporary WGL context created; GL_RENDERER=" in log and "256x32 fog pixels uploaded" not in log:
                raise SystemExit(f"graphics succeeded without fog upload:\n{log}")
            if "temporary WGL context created; GL_RENDERER=" in log and "diagnostic texture uploaded 6 verified box mip levels" not in log:
                raise SystemExit(f"graphics succeeded without verified box mip levels:\n{log}")
            if "temporary WGL context created; GL_RENDERER=" in log and "diagnostic texture deleted before context teardown" not in log:
                raise SystemExit(f"graphics succeeded without texture cleanup:\n{log}")
            if "temporary WGL context created; GL_RENDERER=" in log and "diagnostic fog-textured quad drawn; center/corner pixels verified" not in log:
                raise SystemExit(f"graphics succeeded without quad readback:\n{log}")
            if "temporary HWND published to engine output" in log and "previous engine HWND restored" not in log:
                raise SystemExit(f"published HWND not restored:\n{log}")
        else:
            expected += ["context-creation exports resolved and libraries released",
                         "video settings 800x600 fullscreen=0 position=20,30 color=32 depth=24 alpha=8 stencil=8",
                         "registered gl_TextureFilter=GL_LINEAR_MIPMAP_NEAREST",
                         "UNIMPLEMENTED window/context creation"]
        expected_status = 0 if case in ("unsafe_return", "initialized_getter") else 1
        status_ok = run.returncode != 0 if case.startswith("slot_") or case in ("texture_trap", "effector_trap", "cursor_trap") else run.returncode == expected_status
        if not status_ok or any(item not in log for item in expected):
            raise SystemExit(f"renderer trap test failed ({case}): {run.returncode}\n{log}\n{run.stderr!r}")
    print("PASS: driver probe, synthetic video settings, and failure stops without RendOGL.dll")
