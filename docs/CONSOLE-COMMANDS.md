# `ShineNative` Console Commands and Cvars

This document lists the console commands and client/server cvars currently implemented in `ShineNative` ([console.rs](../src/frontend/sdl3_window/console.rs)).

## General & Match Commands
- `help`: Prints available console commands and keybindings.
- `version`: Prints the `ShineNative` runtime version string.
- `status`: Prints active map, player position, health, and armor.
- `clear`: Clears the console output history.
- `quit` / `exit`: Exits `ShineNative`.
- `map <mapname>`: Loads a `.slv` map directly into a single-player match.
- `disconnect`: Leaves the current match and returns to the main menu.
- `respawn` / `spawn`: Respawns the local player at a map spawn point.
- `kill`: Suicides the local player.
- `drop [weapon]`: Drops the active weapon (or specified weapon).
- `usemedipack`: Uses a carried medipack (tactical mode).
- `writeconfig`: Saves current settings to disk.

## Cheats & Debug Commands
- `god`: Toggles god mode (invulnerability).
- `noclip`: Toggles noclip flight through world geometry.
- `give all`: Grants all weapons, full ammo, and tops up health/armor to at least `100`.

## Demo & Audio Commands
- `record <name>`: Records a `.dm2` demo of the active match.
- `stop`: Stops active demo recording or playback.
- `play <name>` / `playdemo <name>`: Plays back a `.dm2` demo.
- `timedemo <name>`: Benchmarks a `.dm2` demo as fast as possible.
- `cd play <track>` / `cd loop <track>` / `cd stop` / `cd pause` / `cd resume`: Controls CD/music track playback.

## Gameplay & Player Cvars
- `name <string>`: Sets the local player name.
- `model <name>`: Sets the local player model (e.g. `Mario`, `lr300`, `ron`, `baster`, `Gregor`).
- `cl_color <int>`: Sets the local player color index.
- `cl_crosshairetype <int>`: Sets the crosshair style index.
- `fraglimit [n]`: Gets or sets the match frag limit (`0` = unlimited).
- `timelimit [minutes]`: Gets or sets the match time limit in minutes (`0` = unlimited).
- `og_inaccuracy [0|1]`: Toggles original `ServerFireHitscanAndSpawnImpact` weapon spread (`1` = OG spread, `0` = pinpoint accuracy).

## Renderer Debug Cvars
- `r_fullbright`, `r_ambient_light_scale`, `r_direct_light_scale`, `r_smoothdlights`
- `r_draw_world` / `r_drawworld`, `r_nodraw`, `r_nocull`, `r_lockpvs`, `r_nomeshmodel`, `r_nobindtextures`
- `r_portalsrecursive`, `r_skyalways`, `r_twopartfog`, `r_wave_scale`
- `r_detail_distance`, `r_detail_nums`, `r_detail_scale`
- `r_showlines`, `r_shownormals`, `r_znear`, `r_zfar`
