# Network & Advanced Render Handoff (Completed — Non-Multiplayer Items)

Implemented and verified with Ghidra annotations saved to `/ShineEng.dll` (multiplayer features intentionally deferred per user instruction):

1. **Remaining Advanced Graphics rows (`Trees`, `Anisotropic Filter`, `Mip-Map Quality`, `Texture Quality`, `Texture Filtering`, `Sky Quality`)**:
   - **`ShineNative`**: Added `RenderOptions::trees` gating procedural `self.trees` rendering in `src/frontend/map_view.rs`; enabled `Trees`, `Anisotropic Filter`, `Mip-Map Quality`, `Texture Quality`, `Texture Filtering`, and `Sky Quality` in `AdvancedGraphicsSettings` UI and click handler in `src/frontend/sdl3_window.rs` (`Texture Filtering` updates `map.set_texture_filter`).

2. **Demo recording (`record` / `stop`)**:
   - **Ghidra (`/ShineEng.dll`)**: Created `ClientRecordClientDemoCommand` (`0x1001b520`), decompiled `ClientRecordDemoCommand` (`0x1001b2b0`), `ClientRecordClientDemoCommand`, `ClientStopDemoRecording` (`0x1001b220`), and `ClientWriteDemoMessage` (`0x1001b020`), added plate comments, and saved `/ShineEng.dll`.
   - **`ShineNative`**: Added `DemoRecorder` (`src/engine/demo.rs`) writing the 4-byte `0xffffffff` header, `GameContext` (`0x06`), per-frame `Snapshot` (`0x1a`) records, and `0x02` end record (with a roundtrip test through `DemoPlayer`); wired `record <demoname> [map]` and `stop` console commands and per-frame snapshot recording in `src/frontend/sdl3_window.rs`.

3. **Deferred**:
   - Multiplayer LAN/Master server browser & `connect` (`MultiWnd`) — intentionally skipped per user instruction.
