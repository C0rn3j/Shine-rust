# In-Game HUD, Scoreboard & Overlays (`ShineEng.dll` & `ShineNative`)

## Scope

- Status bar (health, armor, active weapon, ammo counters, powerup timers)
- Crosshair rendering and hit/target feedback
- Pickup notifications and 2-second HUD icon cycle
- Scoreboard (`Tab` overlay: frags, deaths, ping, team/CTF/Domination/Assault standings, overflow scrolling)
- Kill feed, center prints, in-game chat (`say` / `say_team`), and console overlay
- Demo recording overlay (`DemoRec` / `DemoSize`) and FPS/timer readouts
- Bitmap font rendering (`.ofs` metrics + single-byte codepage CP1250/CP1251/CP1252)

## Original engine (`ShineEng.dll`, static analysis)

### Draw order and scoreboard

[`ClientDrawHudAndHandleMenus`](../decomp/src/ShineEng/hud_scoreboard.cpp)
(`10020f50`) processes queued keys, reads the video dimensions, then draws
center status and the scoreboard. If predicted movement type is 5 and match
flag 4 is set, it returns here. Otherwise it draws status, target names,
crosshair, telemetry graphs, chat, join/command/taunt menus, timed indicators,
weapon icon and demo status, then clears the last key.

[`ScreenHud::DrawScoreboard`](../decomp/src/ShineEng/client_hud_menus.cpp)
(`1001fc90`) skips unnamed slots. Outside demo playback it requests
`getscore` after more than 0.4 seconds for a missing reply, skipping that
row for the draw. After more than one second it refreshes a received
score and keeps the current row visible. The pulse resets while slot
zero has no reply, then advances by 0.005 per draw.

`CompareScoreboardEntries` (`10020f20`) sorts by descending score and returns
zero on ties. The comparator supplies no secondary ordering. See
[network status and scores](NETWORK-RE.md) for the corresponding server state.

### Status, blend states, and targeting

- `Interface/iface` is loaded via `LoadTextureFromArchiveOrImage(name, 0x4003, ...)`
  (`0x2007e450`), selecting `GL_NEAREST`, no mipmaps, and no downscale/fallback.
  It is a 256×256 RGBA atlas in `Data/Textures/interface.stx` whose alpha equals
  its RGB in digit regions (premultiplied / additive).
- `OGLRenderer::DrawTextureSubrect2D` (`0x20057e00`) forwards flags `>= 4`
  directly to `OpenGLApplyPackedRenderState`:
  - `0x10022` / `0x22`: `GL_ONE, GL_ONE` (additive), depth test disabled for `0x10022`.
  - `0x12`: `GL_ONE, GL_ZERO` (opaque, used for the player portrait).
  - `3`: maps to `0x10065` (`GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA`, used by `DrawWeaponIcon`).
- `10022430` (`ScreenHud::DrawStatus`) draws the entire status HUD with `0x10022`:
  - 155×110 atlas region at `(1, 144)` drawn at `(0, height - 110)` before rectangle adjustment.
  - When stat 2 (active weapon) is nonnegative, draws weapon numbers `1..=9` (`SmallNumber`
    `0x100237c0`) at `x = 10 + i*16, y = height - 22` (owned `(205/255, 50/255, 0, 0.85)`,
    unowned `(50/255, 13/255, 0, 0.2)`) and ammo (`SmallNumber`) at `(20, height - 57)`
    (blinking red `< 10`).
  - Health (`LargeNumber` `0x10023580`) at `(7, height - 95)` and armor at `(83, height - 60)`:
    `> 100` uses `(1, 82/255, 27/255, 0.85)`, `25..=100` uses `(205/255, 50/255, 0, 0.85)`,
    and `< 25` blinks every 0.3 s (armor hidden when `<= 0`).
  - Top-center countdown uses font 1 at `(width/2, 23)` with `\b0/255/0|M:SS`
    only when `TimeLimit != 0` and remaining seconds `> 0`. By default
    `ShineNative` / `ShineWeb` always show the top-center match clock (counting
    up from `0:00` when `TimeLimit` is unset/zero and clamping at `0:00` after
    expiry); `--legacy` (`SHINE_LEGACY=1` or `?legacy` in `ShineWeb`) restores
    exact OG visibility.
  - Top-right scores use `LargeNumber` right-aligned from `width - 12`, `y = 7`, stepping
    `-88` px per slot:
    - DM (`2`): own frags (amber), leader frags / `sv_DomPoints` (amber), `FragLimit` (green).
    - TDM (`4`): own frags (team color), `DrawTeamTotals` (team 1: blue then red;
      team 2: red then blue), `FragLimit` (green).
    - CTF (`3`), Domination (`5`), Assault (`6`): `DrawTeamTotals`, then limit in green.
  - Top-left FPS (`scr_drawfps`): recomputed every 10 frames from the high-resolution
    clock (`g_fpsFrames = 1`, `g_lastFpsTime = -1`), hidden when `(int)fps == 0`,
    formatted `%3.0f` if `> 100` else `%2.0f`, drawn with `SmallNumber(2, 2)` in amber.
  - Calls `DrawBody` (`0x10022ff0`) with `0x10022` for tactical body diagram and medipack icon.
- `10022140` finds the greatest distance from the local object to another
  named player or bot with an object. For nonzero range it traces from the
  eye along the view direction for that distance plus 50 units. A matching
  hit refreshes the scoreboard entry's timestamp. The name fades over one
  second, using the UI clock.
- `10021da0` uses size 32 when the configured crosshair size is nonpositive.
  Its firing intervals for weapon IDs 2, 3, 4, 5 and 8 are respectively
  1.5, 0.8, `w_rifle_delay`, 0.5 and 2.8 seconds. Weapon 4 draws a green
  ring at 75% opacity outside that interval.
- `10023a70` draws the 85×64 weapon icon at the bottom right only when
  `v_DrawGun` is zero. `100239d0` lazily loads nine images under `iweapon\`.

### Timers and demo overlays

`10023e20` (`ScreenHud::DrawTimedIndicators`) clears the pickup display after
two seconds. Fatality, boomerang and protector each start a 20-second timer on
activation and draw 64×64 `si_fatality`, `si_boomerang`, and `si_protector`
icons (additive `Blend 'ONE ONE'`) at `(width - 64, height/2 + 20/95/170)` with
a white additive `LargeNumber` (`end - now + 1`) at `(x - 20, y + 16)`. CTF flag
and Domination point icons draw at `y = 48` with `0x22` (`GL_ONE, GL_ONE`);
carrier indicators blink during the first half of each second. A local red
carrier sets the shared visibility flag, which can also keep the blue indicator
visible. The 64×64 player portrait draws opaque (`0x12`, `GL_ONE, GL_ZERO`) at
`(width/2 - 98, height - 70)`, followed in team modes by the additive `0x22`
68×68 atlas frame at `(66, 70)`.

`10021080` centers recording or timedemo status at Y=20 and Y=30 using
font 2. Recording size uses integer division by 1024. Timedemo playback
shows frame count and average FPS from elapsed UI time.

### Note on texture gamma

`CreateOrUpdateTextureFromPixels` (`0x2007d6a0`) applies
`ApplyTextureColorLookupTables` (`gamma_table` from `vid_gamma`) when
`feature_flags & 0x10` (hardware gamma) is clear; `Interface/iface` flags do
not include `TEX_FLAG_NO_GAMMA` (`0x40000`). `ShineNative` runs its gamma pass
over the 3D scene only and draws the HUD afterwards without a CPU gamma LUT.

## `ShineNative` Implementation

- [`src/frontend/sdl3_window/mod.rs`](../src/frontend/sdl3_window/mod.rs) — uploads `Interface/iface` with `GL_NEAREST`, stores unified 10-frame FPS state (`hud_fps`, `fps_frames`, `fps_last_time`)
- [`src/frontend/sdl3_window/gl_textures/ui_draw.rs`](../src/frontend/sdl3_window/gl_textures/ui_draw.rs) — `draw_iface_hud_number` (integer-truncated cursor), `draw_tactical_body_diagram_hud`, `draw_ctf_hud_flag_icon`, `draw_domination_hud_point_icon`
- [`src/frontend/sdl3_window/pickup_hud.rs`](../src/frontend/sdl3_window/pickup_hud.rs) — pickup notifications and icon cycle
- [`src/frontend/sdl3_window/render.rs`](../src/frontend/sdl3_window/render.rs) — unified live+demo `draw_status_hud`, `status_hud_score_slots`, `step_hud_fps`, `format_hud_fps`, timed indicators, opaque portrait + additive team frame, `v_DrawGun == 0` weapon icon, scoreboard, crosshair, and demo overlay drawing
- [`src/frontend/sdl3_window/chat.rs`](../src/frontend/sdl3_window/chat.rs) — in-game chat input/display
- [`src/frontend/sdl3_window/console.rs`](../src/frontend/sdl3_window/console.rs) — console overlay, autocomplete, and `scr_drawfps` synced directly to `game_options.show_fps`
- [`src/renderer/formats/font.rs`](../src/renderer/formats/font.rs) — `.ofs` bitmap font loader (see [OFS format](file-formats/OFS.md))

## Open Questions & Gaps

- Verify whether OG applies software gamma LUT to `Interface/iface` on setups without hardware gamma and compare against `ShineNative` captures.
- Verify layout scaling at 640×480 through 1600×1200 and widescreen.
- Compare scoreboard tie order, ping and overflow scrolling during play.
- Compare Escape and pause menu overlays during play.
