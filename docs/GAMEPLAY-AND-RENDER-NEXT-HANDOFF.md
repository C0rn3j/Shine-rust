# Gameplay & Render Next Handoff

Connected gameplay/UI/rendering parity items to reverse in `/ShineEng.dll` and implement in `ShineNative`:

1. **Remaining Game Options toggles (`Shell Ejection`, `Water Splashes`, `Show Shadows`, `Smoke Trails`, `Auto Switch Weapon`)**:
   - Reverse the corresponding `Shine.ini` cvars/flags in `/ShineEng.dll` and wire those remaining `GameOptionsSettings` rows (`settings_sub == Some(3)`) in `src/frontend/sdl3_window.rs` and `src/frontend/map_view.rs`.

2. **Crosshair style selection (`[Client] crosshairetype`, `UIUpdateCrosshairPreview`, `crosshairs.stx`)**:
   - Reverse `UIUpdateCrosshairPreview` (`UIBuildPlayerSetupWindow` `0x10036a10`) in `/ShineEng.dll`, load crosshair variants from `crosshairs.stx`, and allow selecting/persisting `[Client] crosshairetype` in `ShineNative`.

3. **Player & bot shadow decals (`ShadowMark.ses`, `ClientDispatchSnapshotEvent`)**:
   - Reverse how `ShadowMark.ses` (`0x40` in `ClientPrecacheGameMedia`) is projected under players/bots in `/ShineEng.dll` and implement `show_shadows` projection in `ShineNative`.
