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

### Status and targeting

- `10022430` starts with a 155×110 atlas region at `(1,144)` positioned at
  the lower left before rectangle adjustment. If stat 2 is nonnegative it
  draws nine weapon numbers, highlighting the bits set in stat 7.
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

`10023e20` clears the pickup display after two seconds. Fatality, boomerang
and protector each start a 20-second timer on activation; the displayed
number uses `end - now + 1`. Carrier indicators blink during the first half
of each second. A local red carrier sets the shared visibility flag, which
can also keep the blue indicator visible.

`10021080` centers recording or timedemo status at Y=20 and Y=30 using
font 2. Recording size uses integer division by 1024. Timedemo playback
shows frame count and average FPS from elapsed UI time.

## `ShineNative` Implementation

- [`src/frontend/sdl3_window/pickup_hud.rs`](../src/frontend/sdl3_window/pickup_hud.rs) — pickup notifications and icon cycle
- [`src/frontend/sdl3_window/render.rs`](../src/frontend/sdl3_window/render.rs) — main HUD, scoreboard, crosshair, and demo overlay drawing
- [`src/frontend/sdl3_window/chat.rs`](../src/frontend/sdl3_window/chat.rs) — in-game chat input/display
- [`src/frontend/sdl3_window/console.rs`](../src/frontend/sdl3_window/console.rs) — console overlay and autocomplete
- [`src/renderer/formats/font.rs`](../src/renderer/formats/font.rs) — `.ofs` bitmap font loader (see [OFS format](file-formats/OFS.md))

## Open Questions & Gaps

- Verify layout scaling at 640×480 through 1600×1200 and widescreen.
- Compare scoreboard tie order, ping and overflow scrolling during play.
- Compare Escape and pause menu overlays during play.
