"""Exercise native SDM playback in a disposable Linux SDL3/OpenGL stage."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[1]
TEST = "frontend::sdl3_window::tests::staged::staged_demo_playback"


def main():
    data = Path(os.environ.get("SHINE_TEST_DATA_DIRECTORY", ROOT.parent / "NMG/HTT/Data")).resolve()
    build = subprocess.run(
        ["cargo", "test", "-p", "shine-launcher", "--lib", "--no-run", "--message-format=json-render-diagnostics"],
        cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True,
    )
    (binary,) = [
        item["executable"] for item in map(json.loads, build.stdout.splitlines())
        if item.get("executable") and item["profile"]["test"]
    ]
    with tempfile.TemporaryDirectory(prefix="shine-demo-") as tmp:
        stage = Path(tmp).resolve()
        for folder in ("Maps", "models", "Textures", "Scripts", "Sounds", "System", "Effectors", "BotMaps"):
            shutil.copytree(data / folder, stage / "Data" / folder)
        demos = stage / "Data/Demos"
        demos.mkdir()
        shutil.copyfile(ROOT / "demos/enter-sp-2bots.sdm", demos / "enter-sp-2bots.sdm")
        config = stage / "local/ShineNative/Shine.toml"
        config.parent.mkdir(parents=True, exist_ok=True)
        config.write_text("[game_options]\nsmoke_trails = true\n")
        env = dict(os.environ, HOME=str(stage), XDG_CONFIG_HOME=str(stage / "config"),
                   XDG_DATA_HOME=str(stage / "local"), XDG_CACHE_HOME=str(stage / "cache"),
                   SDL_VIDEO_DRIVER="x11", SDL_AUDIO_DRIVER="dummy", LIBGL_ALWAYS_SOFTWARE="1",
                   SHINE_LEGACY="1")
        env.pop("WAYLAND_DISPLAY", None)
        for backend in ("legacy", "modern"):
            result = subprocess.run(
                ["xvfb-run", "-a", "-s", "-screen 0 1024x768x24 -nolisten tcp",
                 "timeout", "-k", "5", "90", binary, "--exact", TEST, "--ignored", "--nocapture"],
                cwd=stage, env=dict(env, SHINE_GL_BACKEND=backend), stdout=subprocess.PIPE, text=True,
            )
            print(result.stdout, flush=True)
            result.check_returncode()
            if "1 passed" not in result.stdout:
                raise RuntimeError(f"{backend}: expected {TEST} to run")
            for name in ("broken.sdm", "single.sdm", "motion.sdm"):
                (demos / name).unlink()


if __name__ == "__main__":
    main()
