# 32-Bit Windows Launcher & DLL Bridge (`Shine.exe` / `src/win32_bridge/`)

> **Status: Stub.** Populate with detailed hook sites, ABI layouts, and
> verification notes as `Shine.exe` bridge work progresses. For build commands
> and environment switches, see [the root README](../README.md).

## Scope

- 32-bit Windows Rust replacement for `Shine.exe` (`--target i686-pc-windows-gnu`)
- In-memory patches with baseline DLL SHA-256 and byte guards:
  - CD-check bypass
  - OpenGL extension list buffer-overflow fix (`SHINE_FIX_GL_EXTENSIONS=0` opt-out)
  - Master-server hostname redirect (`htt.rys.rs`, `SHINE_REPLACE_MASTER_HOST=0` opt-out)
- Incremental `ShineEng.dll` / `RendOGL.dll` hooks and `thiscall` vtable bridges (`src/win32_bridge/rendogl_abi/`)
- Deterministic & trace instrumentation hooks for OG vs. `ShineNative` parity testing:
  - `deterministic.rs` (`SHINE_DETERMINISTIC`, `SHINE_FIXED_DT`, `SHINE_STARTUP_CMDS`, `SHINE_AI_TRACE_OG`)
  - `physics_trace.rs`, `projectile_trace.rs`, `demo_capture.rs`, `sound_trace.rs`, `lab_scenario.rs`
- Isolated Wine + headless Xvfb testing workflow

## `shine-rust` Implementation

- [`src/bin/shine.rs`](../src/bin/shine.rs) — 32-bit `Shine.exe` entry point
- [`src/win32_bridge/`](../src/win32_bridge/) — DLL hooks, WGL window, Windows music, bump helpers, trace harnesses, and `rendogl_abi/` vtable bridges
- [`scripts/test-default-hooks.py`](../scripts/test-default-hooks.py) — disposable Wine verification of default hook installation and opt-outs

## Open Questions & Gaps

- *TBD:* Document exact RVA/VA hook sites, preserved register/stack contracts,
  and failure fallbacks for each active hook.
- *TBD:* Missing `[Input]` section crash fix, OS-detected display resolutions
  above `1600x1200`, and unified `Shine.log` logging (see [TODO.md](../TODO.md)).
