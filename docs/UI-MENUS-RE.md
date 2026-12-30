# Frontend Menus & UI Windows (`Shine.exe` / `ShineEng.dll` & `ShineNative`)

## Scope

- `Interface.ini` window definitions (`[MainWnd]`, `[SGWnd]`, `[MGWnd]`, `[SetWnd]`, `[DMWnd]`, `[AboutWnd]`, welcome dialog)
- UI effector scripts (`Effectors/RudyBear/Menus.ses`, see [SES format](file-formats/SES.md))
- Menu backdrop: animated sky/clouds, fog, and rotating 3D `DeskLogo.smd` with fire effector
- Settings tabs: Display, Audio, Controls, Player/Profiles (`Profiles.ini`, `Shine.ini` / `Shine.toml`)
- Localization integration (`Strings.ini`, `Interface.ini`, `credits.ini`; see [LOCALIZATION-PACKS.md](LOCALIZATION-PACKS.md))

## Original Engine (`Shine.exe` / `ShineEng.dll`)

The following describes the compiled window routines in
[`ui_control.cpp`](../decomp/src/ShineEng/ui_control.cpp). These are static
findings; the behavior of individual menus depends on their child controls.

### Menu input routing

The [menu dispatcher](../decomp/src/ShineEng/ui_dispatch.cpp) routes console
state 3 to the second container and other states to the first. Movement
(`0x10039180`) scales and clamps the stored cursor position. Only movement
with **both** deltas nonzero updates the activity timer and closes the
message window. Button events use the stored coordinates for dispatch;
presses `0x407` and `0x408` also use the supplied coordinates for the mark.
Key and character dispatch skip input when the server state equals 1.

`UiSetMenuState` (`0x10039870`) falls back to the main menu if the client
isn't in state 2 when the in-game menu is requested. The first visit to the
main menu checks `Player/WelcomeWin` and queues `cd play 2`. Drawing
(`0x10039600`) requires key destination 3 and guards against reentry.

### Credits and main menu

[UIBuildMainMenu](../decomp/src/ShineEng/ui_credits.cpp) (`0x100378f0`)
connects `MBUsers` to the credits window. `UIBuildCreditsWindow`
(`0x10037390`) reads `Total/Nums` from `credits.ini`, then `Name`, `J1`
and `J2` from each numbered section starting at zero. The name label's
draw callback (`0x100370c0`) updates all three labels together. Each
draw more than 100 ms after the last update advances one fade step.
It visits steps 0 through 20 in each direction and recenters the next
entry after the fade-out. Opening the window resets the entry index
but preserves the fade phase.

### Multiplayer browser

The [master-list tab](../decomp/src/ShineEng/ui_server_browser.cpp)
(`10030250`) clears the previous selection and starts a network query.
While tab 2 is visible, `1002ff70` waits until more than one second has
elapsed, appends new entries with nonzero player capacity and updates
the ping column. Its cursor advances by the full network entry count,
including entries it skipped.

The details callback (`100303a0`) uses `NoMap` when preview lookup returns
bit `0x10000`. For Domination and Assault it tests the tactical field
against 5 and 6 respectively to select the arcade label. The corresponding
local-list tests both compare against zero.

### Screen layers and client assets

[ClientRenderFrameLayers](../decomp/src/ShineEng/screen_updates.cpp)
(`100466a0`) draws the world, interface, console and menu in that order
when their layer bits are enabled. A loading screen suppresses passes
without the world bit. After drawing the world, AVI capture takes precedence
over the three precache steps: show a message, precache, clear the message.
The final overlay selects timed text or the pause indicator.

[MaterialFindOrCreateByName](../decomp/src/ShineEng/client_assets.cpp)
(`10025e60`) compares names case-insensitively. A miss with fallback
enabled returns entry zero. Otherwise the new material starts with
friction 1 and several zero sound indices; the constructor leaves the
right-foot sound index untouched.

### Child ownership and input

The [modal dialog builder](../decomp/src/ShineEng/client_modal.cpp)
(`0x10027120`) clears the modal flag before checking for an existing dialog.
If one exists it returns false. Otherwise it centers a frame, adds the
message and OK button, optionally adds Cancel, and assigns the destruction
callback at `0x10027110`. The caller passes the four color floats by value
and controls Escape handling separately from the Cancel button.

`UpdateUIElementPulseSine` (`0x10039b50`) takes the sine of elapsed
counter time in seconds. Once the interval exceeds `3.14`, it reads
the counter again to set the start time and outputs zero for that call.

`UIWindowAddChild` (`0x10039cf0`) returns the existing index for a duplicate.
For a new child it sets the parent and slot, calls the attachment callback,
clears the focus index and sends Tab. The 300-slot free search (`0x10039bf0`)
returns `-1` for index 299 but returns 300 if the scan runs to completion.
Detach (`0x10039d80`) invokes the child's detach callback; delete
(`0x10039db0`) invokes its deleting destructor. Both clear the occupied slot
and decrement the count.

Pointer movement (`0x1003a090`) checks the active flag, updates the previous
hover target, then visits visible hits in child order. Press (`0x1003a1a0`)
reaches **every** visible hit and can transfer focus repeatedly. Release
(`0x1003a290`) stops at the first visible hit. Hit tests use coordinates
relative to the child area; event coordinates also subtract the child's origin.

`UIWindowHandleKeyAndFocus` (`0x1003a8e0`) tries at most `childCount - 1`
children on Tab, even with no previous focus. A focused child that captures
keys suppresses Tab navigation and Escape dismissal. Other key delivery to
the focused child passes zero for the flags argument.

### Scrollbar input

The [wrapped text list](../decomp/src/ShineEng/ui_wrapped.cpp) keeps
source strings separate from displayed lines. Appending a 2,001st source
string (`100456b0`) discards the oldest 1,000 and rebuilds the lines if
the parent has a container. `UpdateRange` (`100457e0`) sets the page step
to the number of visible rows and selects the last page on overflow.
When all lines fit, it dims the scrollbar and starts at row zero.

[`WrapText`](../decomp/src/ShineEng/ui_control_extra.cpp) (`10045250`)
returns pointers into a shared buffer overwritten by the next call.
It measures `\t` followed by a positive decimal number as an absolute tab
position and skips `\b` and `\c` formatting up to `|`. On overflow it
breaks at the last space. With no space it copies up to the overflowing
character and resumes **after** it, dropping that character.

The [scrollbar](../decomp/src/ShineEng/ui_label.cpp) starts dragging when
the pointer lands inside the thumb (`0x1003dbb0`). A track click moves one
unit for button 1 or one page for other buttons. `SetValue` (`0x1003d940`)
ignores unchanged and out-of-range values. For an accepted change it moves
the thumb before invoking the callback. The position calculation
(`0x1003d990`) scales the absolute value by the available travel divided
by `maximum - minimum`, so a nonzero minimum shifts the thumb.

### Multi-column lists

The [list controls](../decomp/src/ShineEng/ui_lists.cpp) use three different
terminators. `AddColumns` reads horizontal positions through `-1`. `Append`
copies cell strings until a null pointer and creates a separate color palette
for each row. When attached, appending resets the first visible row to zero.
`SetLastRowColors` (`0x100445a0`) consumes normal, hover and pressed colors
for each column. It reads a full final triplet and stops when the normal
color's alpha is `-1`. `SetCell` ignores null and empty replacements.

## `ShineNative` Implementation

- [`src/frontend/sdl3_window/settings/`](../src/frontend/sdl3_window/settings/) — `Interface.ini` / `SingleRules.scr` / `credits.ini` loaders, options persistence, and controls layout
- [`src/frontend/sdl3_window/render/sub_windows.rs`](../src/frontend/sdl3_window/render/sub_windows.rs) — sub-window rendering
- [`src/frontend/sdl3_window/input/menu_actions.rs`](../src/frontend/sdl3_window/input/menu_actions.rs) — menu click/key dispatch
- [`src/frontend/sdl3_window/config_toml.rs`](../src/frontend/sdl3_window/config_toml.rs) — `Shine.toml` native configuration
- **Settings persistence:** `ShineNative` saves display, audio, and controls preferences (`display.ini`, `audio.ini`, `controls.ini`) under `$XDG_DATA_HOME/ShineNative/` (fallback `~/.local/share/ShineNative/`) on Linux and `%LOCALAPPDATA%/ShineNative/` on Windows without modifying the game installation's original profile INIs.

## Open Questions & Gaps

- Verify the `WelcomeWin` / `Intro_played` flow against [startup](STARTUP-RE.md).
- Compare enumerated display modes and fullscreen/resolution persistence.
- Check player profile create/switch/delete behavior (`Profiles.ini`).
- Trace live LAN/master queries from the multiplayer browser (`[MGWnd]`).
