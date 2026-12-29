# Frontend Menus & UI Windows (`Shine.exe` / `ShineEng.dll` & `ShineNative`)

> **Status: Stub.** Populate with verified Ghidra findings and `Interface.ini`
> layout details as UI parity work progresses.

## Scope

- `Interface.ini` window definitions (`[MainWnd]`, `[SGWnd]`, `[MGWnd]`, `[SetWnd]`, `[DMWnd]`, `[AboutWnd]`, welcome dialog)
- UI effector scripts (`Effectors/RudyBear/Menus.ses`, see [SES format](file-formats/SES.md))
- Menu backdrop: animated sky/clouds, fog, and rotating 3D `DeskLogo.smd` with fire effector
- Settings tabs: Display, Audio, Controls, Player/Profiles (`Profiles.ini`, `Shine.ini` / `Shine.toml`)
- Localization integration (`Strings.ini`, `Interface.ini`, `credits.ini`; see [LOCALIZATION-PACKS.md](LOCALIZATION-PACKS.md))

## Original Engine (`Shine.exe` / `ShineEng.dll`)

- *TBD:* Document original UI window classes, widget hierarchy, focus/input
  routing, resolution mode enumeration, and `WelcomeWin` / `Intro_played` flow
  (see [STARTUP-RE.md](STARTUP-RE.md) for startup sequence).

## `ShineNative` Implementation

- [`src/frontend/sdl3_window/settings/`](../src/frontend/sdl3_window/settings/) — `Interface.ini` / `SingleRules.scr` / `credits.ini` loaders, options persistence, and controls layout
- [`src/frontend/sdl3_window/render/sub_windows.rs`](../src/frontend/sdl3_window/render/sub_windows.rs) — sub-window rendering
- [`src/frontend/sdl3_window/input/menu_actions.rs`](../src/frontend/sdl3_window/input/menu_actions.rs) — menu click/key dispatch
- [`src/frontend/sdl3_window/config_toml.rs`](../src/frontend/sdl3_window/config_toml.rs) — `Shine.toml` native configuration
- **Settings persistence:** `ShineNative` saves display, audio, and controls preferences (`display.ini`, `audio.ini`, `controls.ini`) under `$XDG_DATA_HOME/ShineNative/` (fallback `~/.local/share/ShineNative/`) on Linux and `%LOCALAPPDATA%/ShineNative/` on Windows without modifying the game installation's original profile INIs.

## Open Questions & Gaps

- *TBD:* Enumerated OS display modes and fullscreen/resolution persistence parity.
- *TBD:* Player profile create/switch/delete parity (`Profiles.ini`).
- *TBD:* Multiplayer server browser (`[MGWnd]`) live LAN/master query wiring.
