# In-Game HUD, Scoreboard & Overlays (`ShineEng.dll` & `ShineNative`)

> **Status: Stub.** Populate with verified Ghidra findings from `/ShineEng.dll`
> and `/RendOGL.dll` as HUD/scoreboard RE and parity work progresses.

## Scope

- Status bar (health, armor, active weapon, ammo counters, powerup timers)
- Crosshair rendering and hit/target feedback
- Pickup notifications and 2-second HUD icon cycle
- Scoreboard (`Tab` overlay: frags, deaths, ping, team/CTF/Domination/Assault standings, overflow scrolling)
- Kill feed, center prints, in-game chat (`say` / `say_team`), and console overlay
- Demo recording overlay (`DemoRec` / `DemoSize`) and FPS/timer readouts
- Bitmap font rendering (`.ofs` metrics + single-byte codepage CP1250/CP1251/CP1252)

## Original Engine (`ShineEng.dll` / `RendOGL.dll`)

- *TBD:* Document `CClientGame` HUD draw entrypoints, layout coordinates,
  atlas/texture names, and scoreboard/network field mappings (see also
  [NETWORK-RE.md](NETWORK-RE.md) for network status/score fields).

## `ShineNative` Implementation

- [`src/frontend/sdl3_window/pickup_hud.rs`](../src/frontend/sdl3_window/pickup_hud.rs) — pickup notifications and icon cycle
- [`src/frontend/sdl3_window/render.rs`](../src/frontend/sdl3_window/render.rs) — main HUD, scoreboard, crosshair, and demo overlay drawing
- [`src/frontend/sdl3_window/chat.rs`](../src/frontend/sdl3_window/chat.rs) — in-game chat input/display
- [`src/frontend/sdl3_window/console.rs`](../src/frontend/sdl3_window/console.rs) — console overlay and autocomplete
- [`src/renderer/formats/font.rs`](../src/renderer/formats/font.rs) — `.ofs` bitmap font loader (see [OFS format](file-formats/OFS.md))

## Open Questions & Gaps

- *TBD:* Exact original HUD layout scaling across resolutions (`640x480`..`1600x1200` and widescreen).
- *TBD:* Scoreboard sorting, ping display, and scrollable overflow parity.
- *TBD:* Escape/pause menu overlay parity.
