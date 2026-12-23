# AI RE & Implementation Handoff

## Repo & Environment State
- **Repo**: `/home/c0rn3j/_MOUNT_AI/HTT/shine-rust` (branch `main`, HEAD **`d26433f`**).
- **Extracted data**: `../NMG/HTT/Data` (`SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data`).
- **Ghidra MCP**: `ghidra-htt`, project `Hired team trial gold`, `/ShineEng.dll` and `/RendOGL.dll` open and saved (`save_all_programs` called cleanly).
- **Release binary**: `target/release/ShineNative` built cleanly (zero warnings) at `d26433f`.
- **Strong constraint**: ALWAYS preserve authentic OG `ShineEng.dll` behavior. Default pathing MUST remain `NavPathMode::OgRecursive` (`0x100d1f10`, matching `g_nUseReachableTargetListSearch == 0` at `0x1017d250`). Do NOT switch default pathing to `ReverseDijkstra`.

## Next Steps
1. **Optional deeper RE / cleanup**:
   - Inspect `AICallback_GL_Deviation_Think` (`0x100a8380`), `AICallback_RL_Deviation_Think` (`0x100ab380`), and `AICallback_OTHER_Deviation_Think` (`0x100ac8a0`) if live testing reveals dodging differences vs OG.
   - Refresh `progress/*.csv` after any further Ghidra updates.
