# Gameplay Modes & HUD Polish Handoff (Completed)

All items in this handoff have been reversed in `/ShineEng.dll`, annotated in Ghidra, and implemented in `ShineNative`:

1. **Target player name HUD (`ClientDrawTargetPlayerNames` `0x10022140`)**:
   - Reversed `ClientDrawTargetPlayerNames` (`0x10022140`): traces forward out to `max_player_dist + 50`, records `g_flEngine_raw_time_sec` on hit, and draws `\b255/255/255/%i|%s` at bottom-center (`y = -120`) fading out over `1.0s`.
   - Added `LoadedMap::aimed_bot_index` in `map_view.rs` and `ActiveGameSession::target_player_hint` in `sdl3_window.rs` to draw aimed-at bot names with team colors at bottom-center (`h - 120.0`) fading over `1.0s`.

2. **Domination & Assault game modes (`TeamControlPointHandleTouch` `0x1006bc80`, `ClientDrawTimedHudAndTeamIndicators` `0x10023e20`, `g_cvar_sv_DomPoints` `0x10173930`, `g_cvar_sv_DomStat` `0x10173908`)**:
   - Reversed `team_cpoint` (`0x29a`) capture, `sv_DomPoints` (`1..16`), `sv_DomStat` (2-bit-per-point owner mask), `teamplay/flagcapture.wav`, and HUD point icon rendering (`Interface/iface` `(37, 94, 29, 28)` at `(w - 40 - idx * 30, 48)`).
   - Added `DominationPoint`, `team_cpoint` parsing, and `LoadedMap::step_domination` in `map_view.rs`; added `draw_domination_hud_point_icon`, Domination team scores, and Assault team-mode HUD support in `sdl3_window.rs`.

3. **Directional damage view kick & weapon fire effects (`ClientComputeDirectionalViewResponse` `0x100118f0`, `ClientPlayWeaponFireEffects` `0x10015fb0`)**:
   - Reversed `ClientComputeDirectionalViewResponse` (`0x100118f0`) (`scale = min(1.0, 40.0 / health)`, `clamp(5.0, 10.0)`, forward/right projection over `0.5s`) and `ClientPlayWeaponFireEffects` (`0x10015fb0`).
   - Added `compute_directional_damage_kick` in `map_view.rs` and `ActiveGameSession::damage_view_kick` in `sdl3_window.rs`, applying decaying pitch kick on bot/projectile hits.
