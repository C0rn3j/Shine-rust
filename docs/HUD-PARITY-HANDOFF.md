# HUD parity handoff: FPS counter and bottom-left status HUD (live game vs. OG)

Status: investigation finished, **no code changed yet** (`git status` shows only an unrelated `TODO.md` edit).
Preserve unrelated changes. Do not `git add -A`.

## Task (from user)

1. The top-left FPS counter in `ShineNative` is brighter than in OG. Fix it.
2. The bottom-left HUD (health, ammo, armor, weapon numbers) renders differently from OG in the normal game. The demo-playback path was already fixed. Unify the live game and demo paths so both use the same OG-accurate code.
3. `ShineEng` is fully decompiled in `decomp/src/ShineEng/` and most of `RendOGL` in `decomp/src/RendOGL/`. Fresh Ghidra caches are in `.cache/ghidra/{ShineEng,RendOGL}/<va>.c`. `check-cache` reported `"fresh": true` for both at the start.

## Where the code is

All HUD drawing is in `src/frontend/sdl3_window/render.rs`, in `clear_and_swap`. The helpers are in `src/frontend/sdl3_window/gl_textures/ui_draw.rs`:
`draw_iface_hud_number`, `draw_tinted_textured_rect`, `draw_tactical_body_diagram_hud`, `draw_ctf_hud_flag_icon`, `draw_domination_hud_point_icon`.

The atlas `Interface/iface` is loaded at `src/frontend/sdl3_window/mod.rs:467` through `upload_rgba_texture`. That uses `GL_LINEAR` and no gamma LUT.

## OG reference

| Item | OG function (VA) | Decomp |
|---|---|---|
| Status HUD, FPS, scores | `ClientDrawStatusHud` `0x10022430` | `decomp/src/ShineEng/hud_scoreboard.cpp` (`ScreenHud::DrawStatus`, about line 924); `.cache/ghidra/ShineEng/10022430.c` |
| Large digits | `0x10023580` | |
| Small digits | `0x100237c0` | |
| Body diagram | `0x10022ff0` | |
| Timed indicators, portrait | `0x10023e20` | |
| 2D subrect draw | `OGLRenderer::DrawTextureSubrect2D` `0x20057e00` | `decomp/src/RendOGL/renderer_2d.cpp` |
| Packed render state | `OpenGLApplyPackedRenderState` | `decomp/src/RendOGL/render_state.cpp` |

### Draw flags

Every status HUD digit and the status background is drawn with `DrawAtlas(..., flags = 0x10022)`. `DrawTextureSubrect2D` uses flags >= 4 directly as the packed render state. `OpenGLApplyPackedRenderState` decodes them as:

- `0x10022` = src blend `GL_ONE`, dst blend `GL_ONE` (additive), plus depth test disabled, with the tint passed through `glColor4fv`.
- `0x22` (CTF, Domination and body icons in `DrawTimedIndicators`) = additive too.
- `0x12` (portrait) = `GL_ONE` / `GL_ZERO`, so opaque.
- Flags `3` (weapon icon `DrawWeaponIcon`) = `0x10065` = `SRC_ALPHA` / `ONE_MINUS_SRC_ALPHA`.

### Texture

`iface` is a 256x256 RGBA atlas inside `Data/Textures/interface.stx`. Its alpha equals its RGB in the digit areas, so the atlas is effectively premultiplied and meant for additive blending. I confirmed this by extracting the pixels.

`ClientDrawFormattedLargeHudNumber` and `ClientDrawFormattedSmallHudNumber` both use `0x10022` and a +2 px advance.

### FPS counter (OG)

- It is drawn from `DrawStatus`, with tint (205/255, 50/255, 0, 0.85), `SmallNumber(2, 2, ...)`.
- `%3.0f` is used if fps > 100, else `%2.0f`.
- It is only drawn when `(int)fps != 0`.
- `fps` is recomputed every 10 frames from the RDTSC clock (`g_fpsFrames`, `g_lastFpsTime`). It is not an EMA.

## Findings

### Root cause of the live and demo mismatch

In `render.rs` the code at about line 1031 sets `glBlendFunc(GL_ONE, GL_ONE)` only `if demo.is_some()`. It restores `SRC_ALPHA / ONE_MINUS_SRC_ALPHA` at about line 1113.

In the live game the whole bottom-left block runs with `SRC_ALPHA / ONE_MINUS_SRC_ALPHA`:
- the 155x110 atlas background
- health, armor, ammo and weapon numbers

OG draws all of these additively. The commit that introduced the demo-only branch is `458d38ce` ("correct additive demo HUD rendering").

**Fix:** drop the `demo.is_some()` condition. Always use `GL_ONE, GL_ONE` for the status block, restoring the blend state afterwards.

### Root cause of the FPS counter

The FPS block (`render.rs` about lines 676-688) draws with the default `SRC_ALPHA` blend state, not `GL_ONE, GL_ONE`. It must be additive like OG, and it should use depth disabled. Put it inside the same additive block as the status HUD.

This is a hypothesis; it was not confirmed with a screenshot of the same scene.

The old OG and native screenshots in `screenshots/Enter_*` do not clearly show "native brighter". Cropped top-left areas had a higher max in OG than in native. The old native screenshots may predate the iface HUD changes. **Re-capture before and after.**

### Secondary FPS differences to fix

- A second FPS readout is drawn at `render.rs` about lines 807-812, using a bitmap font at (12, 56) whenever the `scr_drawfps` console cvar is set. OG has only one FPS display, so this is a duplicate and should be removed.
- `scr_drawfps` (console) and `game_options.show_fps` (menu) are kept in sync only through the console and dispatch paths. Check that a single flag drives the display.
- OG averages over 10 frames from a high-resolution counter and hides the display at 0. Native uses an EMA (`fps_smoothed`, `render.rs` line 31). Port the 10-frame average if wanted.

### Other live-game HUD deviations from OG

These are in the same code region. Check them when unifying:

- **Top-right scores:** the live path draws the top-right scores with the bitmap font at scale 2 (about lines 743-770). OG uses iface large digits, right-aligned from `width-12`, stepping -88 px, additive, with the colors in `DrawStatus`. The demo path already does this correctly (about lines 1034-1068). The live path should use `draw_iface_hud_number(iface, x, 7, text, true, true, color)` with the same logic.
- **Team DM (mode 4):** OG draws `frags` in the team color first, then the `DrawTeamTotals` order depends on `team` (1: blue then red, 2: red then blue). Live uses fixed own/blue/red order.
- **CTF, Domination, Assault (modes 3, 5, 6):** OG draws `DrawTeamTotals` first (the order depends on `team`), then the limit in green.
- **Top-center match timer:** OG uses font 1 with the escape `\b0/255/0|M:SS`, at cursor (width/2, 23), only when `TimeLimit != 0`. Live draws at y=16 with its own font and format.
- **Weapon slot bar:** the bottom-center weapon slots bar (about lines 1236-1262, labelled `ClientDrawStatusHud`) does not exist in OG. The bottom-left slots use `iface` small digits already.
- **Power-up timers:** the right-side powerup timer panels (about lines 1117-1135) do not exist in OG. OG draws `si_fatality`, `si_boomerang` and `si_protector` icons (64x64) at (width-64, height/2+20/95/170) with a large number at (x-20, y+16). It uses a 20 s countdown (`end - now + 1`).
- **Missing-iface fallbacks:** the `iface_tex.is_none()` fallbacks (boxes and text) are not OG. They are only needed if the atlas fails to load.
- **Armor alpha:** OG draws armor > 100 in tint (1, 82/255, 27/255, 0.85). The live path matches via `status_color`. Verify.

### Texture upload differences (possible, unverified)

OG loads `Interface/iface` through `LoadTextureFromArchiveOrImage(name, 0x4003, ...)` (`0x2007e450`). The flags are `NEAREST_FILTER | NOMIPMAPS | NO_DOWNSCALE_OR_FALLBACK`.

Native uploads it with `GL_LINEAR`. Switch the `iface` upload to `GL_NEAREST` and check that edges match OG.

`CreateOrUpdateTextureFromPixels` (`0x2007d6a0`) also applies `ApplyTextureColorLookupTables` to the texels (`gamma_table`, from `vid_gamma`, 1.8 in `Bin/Shine.ini`) when `feature_flags & 0x10` is clear (no hardware gamma). The `iface` flags do not include `TEX_FLAG_NO_GAMMA` (`0x40000`).

So OG HUD digits may be gamma-brightened at upload. Native does the gamma pass over the 3D scene only, and draws the HUD afterwards ungamma'd. This works against "native is brighter", so check it with an OG capture before touching it.

## Suggested plan

1. Capture matching OG and native frames (for example `scripts/compare-demo.py`, or screenshots at the same resolution). Look at the top-left 80x30 and bottom-left 180x120 crops, and the live game and demo paths in the same map.
2. Refactor the bottom-left and top-right HUD into one function. Both paths (live `game_session` and demo snapshot) feed it plain inputs: health, armor, ammo, owned-weapon mask, active weapon, team, frags, limits, `blink_on`, and the fps value. Always use `GL_ONE, GL_ONE`.
3. Draw the FPS counter inside the additive block, and delete the duplicate bitmap-font FPS readout.
4. Switch the live top-right scores to iface digits following `DrawStatus`.
5. Optionally make `iface` NEAREST and check the gamma-LUT question above.
6. Update `docs/HUD-RE.md`: record the `0x10022` / `0x22` / `0x12` flag decoding and the unified implementation. It currently only has the 155x110 atlas region and no blend notes.
7. Update `progress/shineeng.json` entries for `0x22430` and `0x23e20`. Tests: `cargo test --lib`, `cargo build --release --bin ShineNative`, and a `ShineNative --render-snapshot` run with the HUD. Run `python3 scripts/test-gl-parity.py` if any renderer code changes.

## Notes

- This doc is a handoff, not the final home for the findings. Fold the confirmed facts into `docs/HUD-RE.md` and delete or trim this file when the work is done (per `AGENTS.md`, keep docs to current state only).
- `docs/README.md` has not been updated for this doc. Add a link there, or delete the doc once its contents are merged.
