# Player Animations, Transitions, and Character Shadows (`ShineNative` & OG RE)

Reference for third-person player/bot animations, transition state machine, bone rotation overrides, SMD skinning, and character shadows in `ShineEng.dll`, `RendOGL.dll`, and `ShineNative`.

Verified baseline SHA-256 hashes:
- `Bin/ShineEng.dll`: `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`
- `Bin/RendOGL.dll`: `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`

---

## 1. Shipped Player Assets (`Data/models/players/`)

- 10 player models: `baster`, `cat`, `fatman`, `kc_301f`, `lr300`, `paul`, `rd_600m`, `rock_ray`, `ron`, `soldier`.
- Compiled `.sma` files exist for `baster`, `cat`, `lr300`, `ron`, `soldier` (plus `robo.sma`); the rest fall back to `FileAnim = PlayerAnim` (`PlayerAnim.sms`) from `<model>.txt`.
- Every player model has `bone[0] = _pelvis`, bone flags `{0, 12}`, and `57` actions (`FrameTime = 0.033s`, except `death_head_hit` at `0.02s`).
- **No `pain_*` actions exist** in `PlayerAnim.sms` or any `.sma` file.
- **Mesh topology**: All 10 player SMDs consist of rigid per-bone submeshes with `157–270` unwelded open boundary edges at bone/UV seams (`MDepends` seam vertices coincide in 3D after `skinned_vertices_from_matrices`, reducing open edges to `0–58` when welded on a `0.5u` grid — `paul` drops from `270 -> 0`, `fatman`/`soldier` from `263/215 -> 6`).

### Crucial `_pelvis` Orientation Difference Between Leg Actions

From `PlayerAnim.sms` keyframes:
- `staying_legs`: `_pelvis` rot ≈ `(-355.98°, +32.76°, -359.61°)` — pelvis is rotated **`+32.76°` sideways**.
- `walkback_legs`: `_pelvis` rot ≈ `(-355.98°, +32.76°, -0.39°)` — pelvis is **already `+32.76°` sideways**.
- `jumping_legs`: `_pelvis` rot ≈ `(-355.98°, +32.76°, -0.39°)` — pelvis is **already `+32.76°` sideways**.
- `running_legs`: `_pelvis` rot = **`(0.0°, 0.0°, 0.0°)`** — pelvis faces straight ahead.

Because `firing_*` upper-body actions were authored assuming the `+32.76°` pelvis stance, OG **only** applies `Waist.aAngles[0] = +32.76°` (`g_afWaist_fire_rotation_angles` at `0x1016d39c`) when `AF_TAG_RUNNING` is set (`running_legs`), NEVER during `walkback_legs`, `jumping_legs`, or `staying_legs`. Applying it during `walkback_legs` double-twists the torso to `65.5°`.

### Seamless Loop Seams in `PlayerAnim.sms`

- `running_legs`: `0..29` wraps seamlessly (`f29` `R_hip = +6.09°` -> `f0 = +1.34°` -> `f1 = -14.41°`). OG transitions `0..10` (`* 0.5`), then runs `10..30` looping `0..30` (`* 0.75`).
- `walkback_legs`: `0..40` wraps seamlessly (`f40` `R_hip = -4.98°` -> `f0 = -1.21°`). OG transitions `0..5`, then runs `5..43` (clamped `40`) looping `0..40` (`* 1.0`).
- `staying_legs`: `0..40` loops at `* 2.0`.
- `jumping_legs`: one-shot `5..34` (`* 0.8`), peak crouch around `f15..20`, returns to standing pose at `f34`.
- `swim_3_baked_45grade`: `0..30` loops at `* 1.0`.
- `steparoundleft3_legs` / `steparoundright3_legs`: `0..30` one-shot at `* 0.5`.

---

## 2. OG `ShineEng.dll` Client 3P Animation State Machine (`0x1000fa80..0x10011650`)

Each `CCObject` owns a 4-slot `CSmdModelAnimState` (`obj + 0x19c`) and per-group `aBone_rotation_overrides` (`obj + 0x2b0`):

| OG Slot (1-based) | Purpose | Typical Blend Mode (`RendOGL.dll` `0x2001ddf0`) |
|---|---|---|
| Slot 1 | Base lower-body loop / death | `0` (`SMD_BLEND_REPLACE`, forced on first applied slot) |
| Slot 2 | Upper-body weapon (`staying_*`, `running_*`, `firing_*` loop, `switching_*`) | `1` (`SMD_BLEND_ADDITIVE`, flag `0x20`) or `7` (`running_*` transition) |
| Slot 3 | Lower-body transition (`running_legs`, `walkback_legs`, `jumping_legs`) | `7` (`SMD_BLEND_TRANSITION_RANGE`, flag `0x40`, skips all-zero bone keys) |
| Slot 4 | Firing transition (`firing_*` intro) | `7` (`SMD_BLEND_TRANSITION_RANGE`, flag `0x40041`) |

### Key `ShineEng.dll` Functions & Descriptors

- `ClientUpdatePlayerObjectEffects` (`0x1000fa80`): computes `aVelocity` from `(render_origin - prev_origin) / dt`, updates animations, attaches weapon model (`RF_ATTACH_WEAPON_MODEL`), emits trails/footsteps/status sprite, calls `ClientProjectObjectShadowMark` (`0x1000f5d0`), zeros `render_angles[0]`, queues object.
- `ClientUpdatePlayerModelAnimation` (`0x10011650`):
  - Only starts `jumping_legs` when `CAF_JUMP_PENDING` is set (never from arbitrary knockback/step drops!).
  - Calls `ClientSelectLocomotionAnimation` (`0x10011370`):
    - If `ClientPointContents(origin + (0,0,48)) & 0x20` -> `ClientStartSwimmingAnimation` (`0x100109f0`).
    - Else if `hypot(vx, vy) > 5.0`, dispatches by move-direction octant:
      - `0` (forward): `ClientStartRunningLegAnimation` (`0x100105a0`, transition `0..10` `* 0.5` -> `0x100105f0` loop `10..30` / `0..30` `* 0.75`).
      - `4` (backward): `ClientStartWalkBackwardLegAnimation` (`0x10010770`, transition `0..5` -> `0x100107a0` loop `5..43` / `0..40`).
      - `1..3` (strafe left): `ClientStartRunningWithPositiveHipOffset` (`0x100112b0`, sets `LeftHip` & `RightHip` `aAngles[1] = +30.0`, then starts running legs).
      - `5..7` (strafe right): `ClientStartRunningWithNegativeHipOffset` (`0x100111f0`, sets `LeftHip` & `RightHip` `aAngles[1] = -30.0`, then starts running legs).
    - Stop thresholds (hysteresis via frame events):
      - `ClientCheckStopRunningLegsAnim` (`0x10010670`): returns to `staying_legs` when 3D speed `< 30.0`.
      - `ClientCheckStopWalkingLegsAnim` (`0x10010720`): returns to `staying_legs` when 3D speed `< 5.0`.
  - Calls `ClientUpdateWaistAndTorsoAim` (`0x10010270`):
    - If `|yaw_delta| < 45.0`: `Waist.aAngles[0] = Neck.aAngles[0] = -yaw_delta * 0.75`.
    - Else triggers `steparoundleft3_legs` (`0x10010470`) or `steparoundright3_legs` (`0x10010420`), `0..31` at `* 0.5`.
    - Always sets `Waist.aAngles[1] = Neck.aAngles[2] = -render_angles[0] * 0.75`.
- Upper-body weapon descriptors (`0x1016c878..0x1016d4e0`):
  - **Switching** (`slot=2`, `flags=0x21`, holster -> draw):
    - Pistol `0..9 -> 9..20`, MG `0..30 -> 30..60`, Shotgun `0..17 -> 16..35`, GLauncher `0..35 -> 35..65`, Rifle `0..35 -> 35..70`, RLauncher `0..20 -> 20..39`, Hyperblaster `0..40 -> 41..80`, Sonic `0..26 -> 26..60`.
  - **Running** (`0x10010b60` transition `slot=2`, `flags=0x41`, `* 0.5` -> `0x10010cb0` loop `slot=2`, `flags=0x21`, `* 0.75`):
    - `running_pistol2`: `0..20` transition / `0..20` loop; all other weapons: `20..30` transition / `0..30` (clamped `29`) loop.
  - **Firing** (`0x10010dc0` transition `slot=4`, `flags=0x40041`, `* 0.8` -> `0x10010fd0` loop `slot=2`, `flags=0x40021`, `* 0.8`):
    - Pistol `1 / 5`, MG `5 / 26(25)`, Shotgun `1 / 10`, GLauncher `5 / 41(40)`, Rifle `5 / 16(15)`, RLauncher `4 / 15(14)`, Hyperblaster `5 / 4(3)`, Sonic `5 / 21(20)`.
    - Note OG switch bug: `ClientStartWeaponFireAnimation` (`0x10010dc0`) and `ClientStartStandingWeaponAnimation`/`Running` use case `7` (Elektra) for `*_sonic`, while `ClientStartWeaponFireAnimationReset` (`0x10010fd0`) and weapon switching use case `8` (Supersonic). `ShineNative` maps both `7 | 8` to `*_sonic`.

### Caveat with OG Mode 7 (`SMD_BLEND_TRANSITION_RANGE`) on Upper-Body Actions

In `PlayerAnim.sms`, upper-body actions (`firing_*`, `running_*`, `staying_*`) store non-zero `_pelvis` translation `(0.4, -1.4, -2.74)` with rotation `(0, 0, 0)`. In `RendOGL.dll` `BlendSmdBoneKeyFrames` (`0x2001ddf0`), `SMD_BLEND_TRANSITION_RANGE` skips a bone only when all 6 rot/trans components are `0.0`. Thus mode 7 on an upper-body action blends `_pelvis` rotation toward `0`, which would pop back when switching to additive mode 1. In `ShineNative`, `Skeleton::crossfaded_pose_matrices` avoids this by crossfading lower-body bones (including `_pelvis`) separately from additive upper-body bones (`1..bone_count`).

---

## 3. OG vs. `ShineNative` Character Shadows

### Projected Ground Shadow (`ShadowMark.ses`)
- `CCObject::ClientProjectObjectShadowMark` (`0x1000f5d0`):
  - Checks renderer cvar `r_shadows`; if nonzero (`enhanced_shadows`), sets `cg_NoShadows = 1` and skips `ShadowMark`.
  - Traces straight down (`183u` local / `128u` other, hull `[-15,-15,0]..[15,15,2]`), draws `ShadowMark` (`Blend ZERO ONE_MINUS_SRC_COLOR`, radius `34.0`, `fade = 1.0 - fraction`) at hit Z + `1.0`.
  - In `ShineNative` (`render.rs`), third-person local player must trace from `pfeet` (not `cam_pos`, which is `50u` behind the player), and `ShadowMark` is skipped when `opts.enhanced_shadows` is enabled.

### Stencil Shadow Volumes (`enhanced_shadows` / `r_shadows`)
- `RendOGL.dll`:
  - `BuildAndRenderStencilShadowVolume` (`0x200762a0`): classifies triangles by `dot(e1 x e2, aLocal_shadow_light_dir) > 0`, extrudes `-ldir * 512.0`, runs Pass 0 (`CULL_BACK` -> `glCullFace(GL_BACK)` via `SetCullModeCached` `0x20055a10`, `GL_INCR`) and Pass 1 (`CULL_FRONT` -> `glCullFace(GL_FRONT)`, `GL_DECR`).
  - `DrawStencilShadowSilhouetteQuads` (`0x200760e0`): emits `GL_TRIANGLE_STRIP(v_a, v_a + e, v_b, v_b + e)`, whose first triangle `(a, a+e, b)` has **outward** normal `e x (b - a)`.
  - `DrawStencilShadowFullscreenOverlay` (`0x20076670`): draws fullscreen quad `RGB(0.6, 0.6, 0.6)` with `GL_DST_COLOR, GL_ZERO` where `stencil != 0`.
- **Bugs fixed in `ShineNative` (`render.rs`)**:
  1. **Inverted quad winding**: previously emitted `GL_QUADS(a, b, b+e, a+e)` (inward normal `(b - a) x e`), swapping near/far stencil passes so shadows disappeared under bots and darkened distant geometry / screen blobs. Fixed to outward `GL_QUADS(a, a+e, b+e, b)`.
  2. **Unwelded SMD bone seams**: previously matched edges by raw vertex index `(u16, u16)`, extruding ~250 internal bone/UV seam edges as open 512u curtains. Fixed in `collect_stencil_silhouette_edges` by welding vertices on a `0.5u` grid and emitting only true front/back shared silhouette edges (`front(u,v) && back(v,u)`).
  3. **Wild horizontal/upward dlight extrusion & near-plane clipping**: switched stencil shadow direction to static light-grid sampling (`dlights = &[]`, immune to muzzle-flash whips), clamped `ldir[2] >= 0.55` via `clamp_shadow_light_dir`, bounded extrusion length to `(floor_dist + 48.0).clamp(64.0, 160.0)`, and skipped Z-pass volume emission when `cam_pos` is inside the padded volume AABB.

---

## 4. `ShineNative` Implementation Map

- `src/renderer/formats/skeleton.rs`: `Skeleton::crossfaded_pose_matrices` (shortest-angle crossfading of lower-body base + additive upper-body clips + bone rotations) and `skinned_vertices_from_matrices` (`MJoints`/`MWeights`/`MDepends`).
- `src/frontend/map_view/types.rs`: `PlayerAnimState`, `PlayerAnimInput`, `LegAnimState`, `UpperAnimState`, `weapon_*_anim_spec`, `bot_move_direction_and_hip_yaw`.
- `src/frontend/map_view/sim_bots.rs`: per-tick `bot.anim.step(...)`, respawn `bot.anim.reset(...)`, facing-gated `bot.aiming = facing_dot > 0.25 || bot.fire_animation_remaining > 0.0`.
- `src/frontend/map_view/render.rs` & `render_portals.rs`: `pose_bot_model_stateful`, `step_local_player_anim` (with `model_yaw = pyaw + 90.0`), `collect_stencil_silhouette_edges`, `clamp_shadow_light_dir`, fixed `ShadowMark` & stencil volume pass.
- `src/frontend/sdl3_window/render.rs`: forwards local player `on_ground`, `crouching`, `aim_pitch`, `switch_progress` on `RenderOptions`.
- `src/frontend/map_view/tests.rs`: regression tests `player_anim_state_resists_knockback_flicker_and_crossfades_smoothly` and `stencil_shadow_edges_weld_seams_and_orient_quads_outward`.
