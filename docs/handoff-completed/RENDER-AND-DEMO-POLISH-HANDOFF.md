# Render & Demo Polish Handoff (Completed)

Implemented and verified with Ghidra annotations saved to `/ShineEng.dll`:

1. **Sun flare rendering (`RenderOptions::lens_flares`)**:
   - **Ghidra (`/RendOGL.dll`)**: Inspected `OGLSystemFlare` (`size=40`, `entry_count`, `entries`) and `OGLSystemFlareEntry` (`size=44`, `scale`, `location`, `color[4]`, `texture`, `draw_cache`).
   - **`ShineNative`**: Updated the global `SunFlares` lens-flare chain in `src/frontend/map_view.rs` to gate on `opts.lens_flares` instead of `opts.coronas`.

2. **Demo playback & timedemo (`play`, `timedemo`)**:
   - **Ghidra (`/ShineEng.dll`)**: Created `ClientTimeDemoCommand` (`0x1001bb30`) and `ClientRecordDemoCommand` (`0x1001b2b0`), decompiled `ClientTimeDemoCommand` and `ClientPlayDemoCommand` (`0x1001b790`), added plate comments, and saved `/ShineEng.dll`.
   - **`ShineNative`**: Added `demo_timedemo: Option<(Instant, u32)>`, `play <demoname>` and `timedemo <demoname>` console commands, and timedemo frame/time/fps reporting on demo completion in `src/frontend/sdl3_window.rs`.

3. **Console Game Options cvars**:
   - Exposed `cg_nomarks`, `cg_noshadows`, `cg_nosplash`, `cg_smoketrail`, `cl_autoswitch`, `cl_identitytarget`, and `cg_brasstrail` in `execute_console_line` (`src/frontend/sdl3_window.rs`), persisting `game_options.ini`.
