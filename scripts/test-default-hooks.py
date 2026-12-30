#!/usr/bin/env python3
"""Verify default and opt-out hook installation in a disposable Wine process."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
exe = root / "target/i686-pc-windows-gnu/release/Shine.exe"
avi = root.parent / "NMG/HTT/Data/Video/intronmg.avi"
switches = ["SHINE_FOLDER_MUSIC", "SHINE_FIX_DATAGRAM_SOURCE", "SHINE_FIX_STATUS", "SHINE_FIX_FORMAT_STRINGS", "SHINE_FIX_ROTATING_BRUSH_SPEED", "SHINE_FIX_GL_EXTENSIONS", "SHINE_FIX_SPARKS_DEP", "SHINE_FIX_WATER_SOURCE", "SHINE_FIX_BUMP_GUARD", "SHINE_REPLACE_NETWORK_HELPERS", "SHINE_REPLACE_NETWORK_PORT_SCAN", "SHINE_FIX_AVI_NULL_FRAME", "SHINE_REPLACE_AVI_CLOCK",
            "SHINE_FIX_BUMP_STRIDE", "SHINE_FIX_BUMP_LAYERS", "SHINE_FIX_BUMP_STATE",
            "SHINE_FIX_BUMP_FORMAT", "SHINE_FIX_BUMP_HEIGHT", "SHINE_REPLACE_AVI_START_CLOCK", "SHINE_REPLACE_AVI_FILE",
            "SHINE_REPLACE_RENDER_PARSER", "SHINE_REPLACE_CONSOLE_LINK_CHECK",
            "SHINE_SKIP_CD_CHECK", "SHINE_REPLACE_STARTUP_OPTIONS", "SHINE_REPLACE_SIZE_BUFFER_INIT", "SHINE_REPLACE_POINTER_ARRAY_CONSTRUCT", "SHINE_REPLACE_STARTUP_CONFIG_STRING", "SHINE_REPLACE_CONFIG_SECTION", "SHINE_REPLACE_CONFIG_KEY", "SHINE_REPLACE_CONFIG_ENUM", "SHINE_REPLACE_CONFIG_INTEGER", "SHINE_REPLACE_CONFIG_FLOAT", "SHINE_REPLACE_CVAR_STRING", "SHINE_REPLACE_COMMAND_LOOKUP", "SHINE_REPLACE_CVAR_FIND", "SHINE_REPLACE_CONFIG_SECTION_ENUM", "SHINE_REPLACE_STARTUP_CLEARS", "SHINE_REPLACE_INPUT_TOKENS",
            "SHINE_REPLACE_SCRIPT_SKIP", "SHINE_REPLACE_VECTOR_RECORD", "SHINE_REPLACE_RECORD_5C"]
sites = ["0x3af5", "0x3f08", "0x1a83e", "0x556b6", "0x12da2b", "0x191e2", "0x191bb", "0x19cb0", "0x18f7a",
         "0x13e096", "0x3b1a", "0x3b36", "0x13c8e0", "0x13c93a", "0x48b1", "0x12d554",
         "0x12ca9c", "0x132194", "0x13469e", "0x13470d",
         "0x3bb8", "0x1a08f", "0x12427f", "0x4a0fa",
         "0x14de75", "0x14e30a", "0x14e602", "0x14ed8b", "0x14f00f",
         "0x13dfd8", "0x14798d", "0x127a55", "0x147a67",
         "0x14ec99", "0x14ea26", "0x14ed41", "0x14ef36", "0x14ea96", "0x14eb11",
         "0x14f0c4",
         "0x1265ce", "0x127a64", "0x13cc22", "0x147892",
         "0x144fde", "0x144ff8", "0x145019", "0x1450d7", "0x145122",
         "0x1450ba", "0x124438", "0x125c34", "0x125c00", "0x125335", "0x14e9cc",
         "0x13f57b", "0xf816e", "0x145671", "0x145564", "0x148876",
         "0x1488ed", "0x148960", "0x14808b", "0x1480c7", "0x148776",
         "0x1486ae", "0x14872b", "0x1487a6", "0x1488b4", "0x1489a4",
         "0x1489cb", "0x1489ee", "0x148a08", "0x148a2b", "0x148a4e",
         "0x263c3", "0x125bf0", "0x13ce6f",
         "0x4a10e", "0x4a161", "0x13c416", "0x13f165",
         "0x1475a0", "0x1475f2", "0x14775b", "0x1475ba", "0x14760a", "0x147773",
         "0x14f2a2", "0x14f3b6", "0x14f3d3", "0x14f23b", "0x14f256",
         "0x14f272", "0x14f4f2", "0x4e7ed", "0x4e881", "0x1c063", "0x1c06e",
         "0xfadab", "0xfad49", "0xfb3fd", "0xfae62"]
individual_optouts = {
    "SHINE_FIX_ROTATING_BRUSH_SPEED": set(),
    "SHINE_FIX_BUMP_STRIDE": set(),
    "SHINE_FIX_BUMP_LAYERS": set(),
    "SHINE_FIX_BUMP_STATE": set(),
    "SHINE_FIX_BUMP_FORMAT": set(),
    "SHINE_FIX_BUMP_HEIGHT": set(),
    "SHINE_REPLACE_NETWORK_HELPERS": {"0x3af5", "0x3f08", "0x1a83e", "0x556b6", "0x12da2b"},
    "SHINE_REPLACE_CONFIG_FLOAT": {"0x1450ba"},
    "SHINE_REPLACE_CVAR_STRING": {"0x124438"},
    "SHINE_REPLACE_COMMAND_LOOKUP": {"0x125c34"},
    "SHINE_REPLACE_CVAR_FIND": {"0x125c00", "0x125335"},
    "SHINE_REPLACE_CONFIG_SECTION_ENUM": {"0x14e9cc"},
}

with tempfile.TemporaryDirectory(prefix="shine-hooks-", dir="/tmp/opencode") as tmp:
    game = Path(tmp)
    bin_dir = game / "Bin"
    video = game / "Data/Video"
    bin_dir.mkdir()
    video.mkdir(parents=True)
    shutil.copy2(exe, bin_dir / "Shine.exe")
    shutil.copy2(avi, video / "intronmg.avi")
    for dll in (root.parent / "Bin").glob("*.dll"):
        shutil.copy2(dll, bin_dir / dll.name)
    # The selected baseline directory may omit renderer dependencies supplied
    # by the game installation. Never replace a baseline DLL with these.
    present = {p.name.lower() for p in bin_dir.glob("*.dll")}
    for dll in (root.parent / "NMG/HTT/Bin").glob("*.dll"):
        if dll.name.lower() not in present:
            shutil.copy2(dll, bin_dir / dll.name)
    for mode in ("default", "disabled", "startup-options", "sound-trace", "sound-mismatch", "base-only", *individual_optouts):
        logfile = bin_dir / "shine-rust.log"
        if logfile.exists():
            logfile.unlink()
        env = {k: v for k, v in os.environ.items() if not k.startswith("SHINE_")}
        env.update(WINEPREFIX="/tmp/opencode/shine-oracle-wine", WINEDEBUG="-all",
                   SHINE_TEST_HOOKS_ONLY="1")
        if mode == "disabled":
            env.update({switch: "0" for switch in switches})
        elif mode == "startup-options":
            env.update({switch: "0" for switch in switches})
            env["SHINE_REPLACE_STARTUP_OPTIONS"] = "1"
        elif mode == "sound-trace":
            env.update({switch: "0" for switch in switches})
            env.update(SHINE_TRACE_SOUND="1", SHINE_TEST_SOUND_TRACE="1")
        elif mode == "sound-mismatch":
            env.update({switch: "0" for switch in switches})
            env["SHINE_TRACE_SOUND"] = "1"
        elif mode == "base-only":
            env["SHINE_BUMP_BASE_ONLY"] = "1"
        elif mode in individual_optouts:
            env[mode] = "0"
        engine = bin_dir / "ShineEng.dll"
        original = engine.read_bytes() if mode == "sound-mismatch" else None
        if original is not None:
            engine.write_bytes(original[:-1] + bytes([original[-1] ^ 1]))
        try:
            run = subprocess.run(["wine", str(bin_dir / "Shine.exe")], cwd=bin_dir,
                                 env=env, timeout=120, capture_output=True)
        finally:
            if original is not None:
                engine.write_bytes(original)
        log = logfile.read_text(errors="replace") if logfile.exists() else ""
        if run.returncode or "hook installation test complete" not in log:
            raise SystemExit(f"launch failed: {run.returncode}\n{log}\n{run.stderr!r}")
        if mode != "sound-trace" and "sound trace hook installed" in log:
            raise SystemExit(f"sound trace unexpectedly enabled:\n{log}")
        stride_enabled = env.get("SHINE_FIX_BUMP_STRIDE") != "0"
        layers_enabled = env.get("SHINE_FIX_BUMP_LAYERS") != "0"
        state_enabled = env.get("SHINE_FIX_BUMP_STATE") != "0"
        if ("RendOGL bump height grid test passed" in log) != (env.get("SHINE_FIX_BUMP_HEIGHT") != "0"):
            raise SystemExit(f"{mode}: unexpected bump height result:\n{log}")
        rot_enabled = env.get("SHINE_FIX_ROTATING_BRUSH_SPEED") != "0"
        if mode not in ("startup-options", "sound-trace", "sound-mismatch"):
            for marker in ("rotating brush angle-sync fix installed: ShineEng RVA=0x71985 (0x08 -> 0x18)",
                           "rotating brush angle-sync test passed: original 0x08, patched 0x18"):
                if (marker in log) != rot_enabled:
                    raise SystemExit(f"{mode}: unexpected rotating brush fix result:\n{log}")
        if ("RendOGL diagnostic: skipped DOT3 lighting draws" in log) != (mode == "base-only"):
            raise SystemExit(f"{mode}: unexpected bump diagnostic result:\n{log}")
        if ("RendOGL bump format UV handoff passed" in log) != (env.get("SHINE_FIX_BUMP_FORMAT") != "0"):
            raise SystemExit(f"{mode}: unexpected bump format result:\n{log}")
        for marker in ("RendOGL bump state fix installed",
                       "RendOGL bump array pairing and client cleanup test passed"):
            if (marker in log) != state_enabled:
                raise SystemExit(f"{mode}: unexpected bump state test result:\n{log}")
        for marker in ("RendOGL bump layer fix installed",
                       "RendOGL UV overwrite reproduced and prevented: 2 sites x 5 layouts"):
            if (marker in log) != layers_enabled:
                raise SystemExit(f"{mode}: unexpected bump layer test result:\n{log}")
        for marker in ("RendOGL bump UV stride fix installed",
                       "RendOGL bump UV draw test passed: 5 layouts x 5 modes"):
            if (marker in log) != stride_enabled:
                raise SystemExit(f"{mode}: unexpected bump stride test result:\n{log}")
        if mode == "disabled":
            if ("call hook installed:" in log or "AVI null-frame guard installed:" in log or
                    "folder music hooks installed" in log or
                    "RendOGL extension buffer fix installed" in log or
                    "RendOGL sparks executable-page fix installed" in log or
                    "RendOGL water source null guard installed" in log or
                    "RendOGL indexed texture upgrade fix installed" in log or
                    "RendOGL procedure palette null guard installed" in log or
                    "RendOGL bump mapping null guard installed" in log or
                    "status command fix installed" in log or
                    "rotating brush angle-sync fix installed" in log or
                    "network port scanner vtable replacement installed" in log or
                    "datagram source mismatch guard installed" in log or
                    "client server-message literal format guard installed" in log):
                raise SystemExit(f"opt-out installed a hook:\n{log}")
        elif mode == "startup-options":
            if ("startup option lookup comparison passed" not in log or
                    any(f"call RVA={site} " not in log for site in
                        ["0x13e096", "0x3b1a", "0x3b36", "0x13c8e0", "0x13c93a", "0x48b1", "0x12d554",
                         "0x12ca9c", "0x132194", "0x13469e", "0x13470d"])):
                raise SystemExit(f"startup option replacement missing:\n{log}")
        elif mode == "sound-trace":
            if any(message not in log for message in (
                    "sound trace hook installed: ShineEng dispatch RVA=0x4831d",
                    'sound dispatch: index=1 name="test/trace.wav"',
                    "sound trace synthetic dispatch passed")):
                raise SystemExit(f"sound trace installation or dispatch failed:\n{log}")
        elif mode == "sound-mismatch":
            if "sound trace hook not installed: engine hash does not match" not in log:
                raise SystemExit(f"sound trace did not reject modified DLL:\n{log}")
        elif ("folder music hooks installed" not in log or
              "datagram source mismatch guard installed" not in log or
              "network port scanner vtable replacement installed" not in log or
              "status command fix installed" not in log or
              "client server-message literal format guard installed" not in log or
              "RendOGL extension buffer fix installed" not in log or
              "RendOGL sparks executable-page fix installed" not in log or
              "RendOGL water source null guard installed" not in log or
              "RendOGL indexed texture upgrade fix installed" not in log or
              "RendOGL procedure palette null guard installed" not in log or
              "RendOGL bump mapping null guard installed" not in log or
              "AVI null-frame guard installed:" not in log or
              any(f"call RVA={site} " not in log for site in sites
                  if site not in individual_optouts.get(mode, set())) or
              (mode in individual_optouts and
               any(f"call RVA={site} " in log for site in individual_optouts[mode]))):
            raise SystemExit(f"default hook missing:\n{log}")
        print("PASS:", mode)
