# EffectLab rendering handoff — resolved projectile and pedestal cases

Current results and remaining intentional Morph differences are maintained in
[LAB_RENDERING.md](../LAB_RENDERING.md). The instructions below describe the
original investigation and are superseded. Do not reapply the proposed fixes.

- `Projectiles02`: the shared SMD matrix and the measured trace gravity resolve
  the grenade rim on both shadow modes.
- `Projectiles05`: degree-based mark rotation and wide clipping-plane
  normalization resolve the burn mark. Removing smoke did not change it.
- `Projectiles09`: degree-based rotation and the ribbon's intermediate
  rounding resolve both pixels.
- `Physics02` and `Sprays02`: sorting opaque batches by effector registration
  and full-view queue position resolves the pedestal tie with `GL_LEQUAL`.

## Archived context

## Handoff: EffectLab Rendering Parity (`Projectiles02` WIP + Remaining Residuals)

### Current Repo State
- **HEAD:** `6d8de5cc` on `main` (earlier rendering parity commit `35cc04a9` is in history; concurrent `decomp/` work is uncommitted and must be preserved — never run `git add -A`).
- **Our only modified file:** [src/frontend/map_view/render/effects.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/render/effects.rs) (uncommitted).
- **Verified baseline before this WIP edit (`35cc04a9`, documented in [docs/LAB_RENDERING.md](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/docs/LAB_RENDERING.md)):**
  - **Standard sweep (`target/verify-final-std` replaying frozen `target/lab-full-std`):** **286/299 exact** (`0/0 · 0/0 · 0`), **13 differing** (`8` `Animation01–08` Morph `NoDeformEdges` OG UB + `5` 1–2 px residuals), **0 backend mismatches** (`Legacy == Modern` everywhere).
  - **Enhanced sweep (`target/verify-final-enh` replaying frozen `target/lab-full-enh`):** **55/57 exact** (`54/56` model bays + `Materials44`), **2 differing** (`Projectiles02` `1/0`, `Projectiles05` `1/0`), **0 backend mismatches**.
  - `check_visibility.py` (all 6 modes), `check_cutouts.py` (39/39), `scripts/test-gl-parity.py` (30/30), and `bash scripts/build-web.sh` all passed at `35cc04a9`.

---

### Active WIP: `Projectiles02` (`GrenadeFly`, std & enh — 1 px at `(312, 111)`)

#### Root Cause Found
- Both standard and enhanced `Projectiles02` had the exact same 1-pixel green LSB mismatch on `live20` at `(312, 111)` (`OG=(54, 67, 93)` vs `NAT=(54, 68, 93)`), sitting on the spinning grenade rim (`EQU.ses` `.Effector 'grenade'` has `RgbGen = Identity`, so it runs the unlit `grenade_bones` path).
- `RendOGL.dll` `OGLSmdModel::UpdateAndQueueSmdModel` (`0x2001ac40`, disassembled at `0x2001ae00..0x2001af38`, [2001ac40.c](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/.cache/ghidra/RendOGL/2001ac40.c)) multiplies separate 4×4 translation/yaw/pitch/roll matrices via `MultiplyMatrix4x4` (`0x20002780`) and spills `angle * 0x4049_0fdb * 0x3bb6_0b61` to `f32` before `fcos`/`fsin`.
- Every other SMD path (`viewmodel.rs`, `actors.rs`, `procedures.rs`, `render_portals.rs`, `water_order.rs`) already uses `view_weapon::weapon_entity_matrix` ([view_weapon.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/view_weapon.rs#L488-L497) → [smd_pose.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/shared/smd_pose.rs#L35-L116)). Only `render_projectile_models` still hand-rolled `projectile_basis` with `axis_sin_cos` (`f64` radians) and `f32` basis products, shifting 7 of 12 rotation entries by 1–2 ULPs at `pitch = -34°`, `roll = 86.49924°`.

#### What Was Changed & Current Build Status
- [effects.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/render/effects.rs#L56-L150) was edited to replace `projectile_basis` with `projectile_angles` + `projectile_world_matrix` delegating to `view_weapon::weapon_entity_matrix`, updating both `render_projectile_models` and the `rocket_glow` offset in `draw_projectiles_and_effects`, and adding unit test `projectile_matrix_tests::grenade_world_matrix_matches_weapon_entity_matrix`.
- **`cargo build --release --bin ShineNative` succeeded** (`target/release/ShineNative` is freshly built with the fix).
- **`cargo test --lib projectile` failed to compile** only because the new unit test literal at [effects.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/render/effects.rs#L105-L106) used nonexistent fields `trail_next` and `trail_last_step` (actual `Projectile` fields include `ttl`, `in_water`, `next_trail_time`, `owner_actor`, `owner_bot`).

#### Immediate Next Steps to Finish & Land `Projectiles02`
1. **Fix the test struct literal** at [effects.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/render/effects.rs#L94-L110) and run `cargo test --lib projectile`.
2. **Verify against frozen OG captures** (note: `suite.py` takes `--reference <ref> <out> <bays...>`):
   ```bash
   python3 effectlab/suite.py --reference target/lab-full-std target/verify-proj02-std Projectiles01 Projectiles02 Projectiles05 Projectiles06 Projectiles07 Projectiles08 Projectiles09 Projectiles10
   python3 effectlab/check_full_frame.py target/verify-proj02-std

   python3 effectlab/suite.py --reference target/lab-full-enh --enhanced-shadows target/verify-proj02-enh Projectiles01 Projectiles02 Projectiles05 Projectiles06
   python3 effectlab/check_full_frame.py target/verify-proj02-enh
   ```
   - Confirm `Projectiles02` hits **`0/0 · 0/0 · 0`** in **both** std and enh, and `Projectiles01`/`Projectiles06` stay `0/0 · 0/0 · 0`.
   - *(If `(312, 111)` still differs by 1 green LSB, inspect `grenade_bones` `eye_m` / `smoke 20` overlay over the grenade rim rather than guessing.)*
3. **Run validation matrix:**
   - `python3 scripts/test-gl-parity.py` (expect `30/30 shots passed, 0 failure(s)`).
   - `bash scripts/build-web.sh` (shared `render/effects.rs` code).
4. **Update [docs/LAB_RENDERING.md](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/docs/LAB_RENDERING.md)** (std `287/299` / `12` differing, enh `56/57` / `1` differing, items 10–11, checkboxes at lines ~1051 & ~1262, and remove the stale `Projectiles02` open note around line 1297), delete `target/verify-proj02-{std,enh}`, and stage/commit **only** `src/frontend/map_view/render/effects.rs` and `docs/LAB_RENDERING.md`.

---

### Remaining Non-Morph Residuals After `Projectiles02` (for Next Session)
1. **`Projectiles09` (`PulserRibbon`, std — 2 px on `live20`, 0 on `live23`):**
   - `(430, 178)` (`OG=(24, 30, 43)` vs `NAT=(24, 30, 44)`) is on the **bullet hole decal** (`pulser 18`). **Strong lead already found:** `ClientProjectSurfaceMark` ([1000ad30.c](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/.cache/ghidra/ShineEng/1000ad30.c#L90)) passes **degrees** into `RotatePointAroundAxisDegrees` ([10148c20.c](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/.cache/ghidra/ShineEng/10148c20.c#L62)), which keeps `angle * PI * (1/180)` in x87 `f64` before `fcos`/`fsin`. In [sim_effects.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/sim_effects.rs#L34-L35) and [sim_effects.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/sim_effects.rs#L932-L935), `replay_pulser` converts `degrees.to_radians()` in `f32` and `mark_axes` calls `angle.sin_cos()` in `f32` (`ds = 4.1e-8` on `pulser 18`, `deg = 182.51045°`). Switching `project_resolved_mark` / `mark_axes` to pass degrees into `axis_sin_cos` should clear `(430, 178)`.
   - `(242, 158)` (`OG=(68, 68, 227)` vs `NAT=(68, 68, 226)`) is on the blue ribbon; check `VectorToPitchYawAngles` / `AnglesToForwardRightUpVectors` constants in [10017ef0.c](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/.cache/ghidra/ShineEng/10017ef0.c) and vertex stitching in [10013c40.c](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/.cache/ghidra/ShineEng/10013c40.c) vs [effects.rs](file:///home/c0rn3j/_MOUNT_AI/HTT/shine-rust/src/frontend/map_view/render/effects.rs#L2055-L2120).
2. **`Projectiles05` (`RocketExplode`, std `1/0` at `(369, 141)`, enh `1/0` at `(386, 171)`):**
   - Both sit in the outer overlapping region of the 8 `smoke 20` puffs (`+1B` std, `+1R` enh; different RNG clouds).
3. **`Physics02` (`1/0`, `max=49`) & `Sprays02` (`1/0`, `max=3`) at identical pixel `(48, 357)`:**
   - Pedestal bottom edge passes `0.00018 px` from pixel center `(48.5, 122.5)` with `~0.265` 24-bit Z-buffer LSB depth delta; likely `GL_LEQUAL` draw-order tie or Wine 32-bit vs Linux 64-bit llvmpipe rasterization.
4. **`Animation01–08` (`MorphN01–07` `NoDeformEdges`):** Confirmed OG uninitialized vertex buffer UB — intentionally not imitated.

### Pre-existing Notes
- `SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test --lib` had 2 unrelated pre-existing failures (`enter_and_refinery_spark_client_effects_parse_and_step` and `live_player_movement_collides_with_living_bot_but_not_dead_bot`; 928 passed, 19 ignored).
- Keep `target/lab-full-std` and `target/lab-full-enh` intact as the frozen OG references; `target/verify-final-std` and `target/verify-final-enh` currently hold the `35cc04a9` verification captures.
