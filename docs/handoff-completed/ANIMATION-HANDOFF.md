# SMD animation handoff

## Scope and evidence

This handoff covers the experimental Rust-owned SMD model and animation
bridge, not a complete replacement for the renderer. The Ghidra program
`/RendOGL.dll` identifies `Bin/RendOGL.dll` with SHA-256
`24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493`;
the file hash matched. Ghidra remains authoritative for static analysis.
Relevant functions include `StartSmdAnimationActionWithFrameRanges`
(`0x2001b430`), `UpdateSmdActionsWithoutEventTimingWrite` (`0x2001b5d0`),
`UpdateSmdActionsWithEventTiming` (`0x2001b560`),
`OpenSmdAnimationAction` (`0x2001f4d0`), and
`SaveSmdActionSlotState` (`0x2001fd00`).

## Current implementation

* Native bots prefer each player's compiled SMA and fall back to the bounded
  `FileAnim` SMS named by the player's descriptor when no usable SMA exists.
  The extracted Fatman has no Fatman SMA and names `PlayerAnim.sms`; portable
  tests now evaluate idle, running and death poses for Fatman and four other
  SMS-only players as well as SMA-backed LR 300. In-game poses remain unverified.
* Native bots attach the prepared `models/hands/pistol.smd` mesh to the
  animated `Weapon` alias from each player's descriptor and alias SMS. Body and
  attachment use the same pose matrices; unknown aliases or unsupported meshes
  omit the weapon. Known muzzle-flash faces remain hidden. Only pistol bots are
  supported, material selection is approximate, and placement and rendering
  have not been verified in game.
* Native bots now use `death_abdomen_hit` frames 0–61 as an approximate
  death animation and hold the final pose until respawn. Static
  `ClientStartPlayerDeathAnimation` (`ShineEng.dll` `0x10011540`) indexes the
  death table at `0x1016d528`; native combat does not reproduce that selection
  or callback-driven timing. Missing or unsupported death poses hide the bot
  instead of displaying an upright corpse. This has not been verified in game.
* `src/renderer/formats/sma.rs` parses bounded action tracks and events,
  samples poses, and supplies an approximate bounded forward/reverse clock.
  `src/renderer/formats/skeleton.rs` provides rigid pose previews.
* `src/win32_bridge/mod.rs` contains the experimental Rust-owned model vtable
  and bounded weapon/player action handling. The normal renderer is not
  replaced by these vtable functions. See `README.md` for renderer selection
  and environment switches.
* Slot `+0x14` does not write owner event timing; `+0x18` does. The original
  mode is global; the bridge passes it locally, so reentrant behavior differs.
* Static `GetSmdBoneGroupIndex` (`0x2001c380`, vtable `+0x48`) returns a
  signed group index from bone `+0x146`; finalization assigns groups in order
  so later membership wins. `ClientResetTorsoAndWaistBoneOverrides` and
  `ClientUpdateWaistAndTorsoAim` use this lookup to fill 20-byte entity records
  beginning at `+0x2b0`. `UpdateAndQueueSmdModel` adds the three floats in
  each record to the selected positive bone's animated Euler rotation before
  building the hierarchy. The bridge now parses bounded multiline FileAlias
  groups (at most eleven), exposes the group lookup, and applies finite,
  in-range rotation records after supported animation layers. An invalid
  record causes the bridge to ignore the whole rotation batch; the original
  does not have this safety policy. When animation evaluation fails, the
  experimental player path now applies the animated-bind hierarchy delta to
  the static preview matrices and uses the result for both body and attachment.
  This is a bridge approximation, not an established DLL fallback; unsupported
  bind components or invalid matrices retain the prior static preview. The SMS
  subset, ABI, runtime input and appearance are not verified. Portable tests
  bind all ten extracted player descriptors and show waist rotation changing
  the wrist matrix, including static fallback for Ron and KC-301F; they do not
  prove in-game aim.
* The SMD model vtable `+0x5c` no longer always returns -1: player model
  descriptors can load bounded simple named aliases from their `FileAlias` SMS
  and resolve them to unambiguous bone indices. Static inspection of
  `ClientUpdateWeaponAttachmentState` (`ShineEng.dll` `0x1000fde0`) shows it
  requests `Weapon`; the extracted Ron alias maps that to `R_wrist`, verified
  against the extracted SMD in a portable test. This fixes a missing lookup,
  now has a bounded attachment preview: for a supported player pose,
  entity flag `0x1000` selects the model at `+0x3b3` and bone at `+0x3b2`.
  The bridge draws a loaded rigid `models/hands/` mesh using the same parent
  bone matrix used for the body, and preloads its selected preview material.
  When animation falls back to the supported rigid bind pose, the attachment
  uses a matrix converted from the same static hierarchy as the body's vertices.
  Invalid indices and unsupported meshes skip the attachment. Known shipped
  flash-bone faces are omitted when `0x4000` is clear and included when set;
  their materials and effect are not reproduced. Whole-mesh materials and
  attachment coordinates are approximate.
  Player firing and other upper-body actions remain incomplete; the attachment
  and Win32 rendering have not been verified in game.
* Updates recompute the aggregate slot flags and active count from the four
  published slots, then clear transient flag `0x80000000` in occupied slots.
  They do not implement the original track-state serialization.
* Flag `4` with secondary start `-1` now uses the primary range for looping.
  The bridge accepts bounded 16-bit frames and rejects other negative values;
  the original handles signed values. The bridge applies the upper clamp when
  bone-zero binding is unambiguous and its track is nonempty; otherwise it
  retains the prior unclamped behavior. It also publishes
  the resolved secondary values at slot offsets `+0x18` and `+0x1c`; disabled
  loops retain the supplied secondary values subject to that bounded clamp.
  When a loop starts, its range is also published as the new primary range.
* Starting a slot clears the completion bit and sets the direction bit for
  descending primary ranges, comparing clamped frames where available.
* For supported weapon and player actions, incoming flag bit 0 rejects a
  matching active action ID in any published slot. The DLL resets action
  parameters and clears an action flag before this check; the bridge does not
  model those side effects.
* Vtable slot `+0x1c` clears selected slots by bitmask. For mask `-1`, it
  clears every ID and only the active flag; otherwise it clears both ID and
  all flags only for selected nonempty slots. The bridge drops matching clocks.
  The DLL's model availability checks and internal pointer writes are absent.
* For first-person weapon actions without blend flags, starting an action now
  clears a reused slot's blend mode, matching the unblended branch of
  `OpenSmdAnimationAction` (`0x2001f4d0`). Otherwise a stale mode could cause
  the single-slot gun renderer to reject an otherwise supported pose. Blended
   weapon selection remains incomplete. For explicit weapon slots, flags
   `0x10`, `0x20`, `0x40`, and `0x80` publish modes 5, 1, 7, and 6 respectively,
   matching `OpenSmdAnimationAction`. For these blend flags and no duplicate-reuse
  bit, an automatic weapon start selects the first inactive slot, uses base
  mode for slot 1, and fails if all four are active. Other automatic selection
  cases retain prior bridge behavior.
* The extracted `models/elektra/elektra.txt` names `Elektra`, and that folder
  has `elektra.sms` but no `.sma`. The bridge now falls back to a same-basename
  sibling SMS for first-person weapons when SMA actions are unavailable. A
  shipped-asset test parses and samples changing Elektra rigid poses. Loading
  through the Windows bridge and in-game appearance are not verified; other
  descriptor paths and unsupported SMS constructs remain rejected.
* A portable asset-to-pose regression now covers all eight extracted
  SMA-backed first-person guns using their actual single action names,
  synthesized published slots, interpolated timing and rigid source vertices.
  Their sampled poses are finite and change, including the grenade launcher
  action named `GrenadeLauncher` rather than its `glauncher` model basename.
  This does not execute engine submission, callbacks or the renderer.
* `BindSmdActionSlotsAndApplyTracks` (`0x2001fdd0`) applies occupied slots
  in order, and `BlendSmdBoneKeyFrames` (`0x2001ddf0`) forces the first
  applied slot to base mode. The gun preview therefore no longer rejects a
  single slot merely because its blend mode or blend flags are nonzero.
  Multiple weapon slots now use the bounded rigid layer evaluator for
  later modes 0, 1, 5, 6 and 7, in slot order; other modes and zero-length mode-7
  ranges still fall back to the static pose. Portable tests exercise those
  modes with extracted gun assets, but no observed game call sequence is
  claimed. Slot selection, clock behavior, per-bone visibility and in-game
  appearance are not verified.
  Mode 5 uses the number of earlier occupied slots as its divisor: rotation
  moves toward the wrapped sampled rotation, non-root translation divides the
  sum of old and sampled translation, and root translation is unchanged.
  These formulas follow static `BlendSmdBoneKeyFrames` analysis; floating-point
  and original runtime equivalence are unverified.
  Mode 6 blends toward the action's primary first frame using
  `frame_duration * 30.30303 * (scene_time - start_time)`. Below 1 it
  preserves root translation; at or above 1 it copies the target, including
  root translation. Nonfinite timing and out-of-range first frames fall back.
  Bounded weapon mode-6 starts now clear every earlier slot's published duration.
  Automatic slot 1 uses base mode and does not clear anything; explicit slot 1
  publishes mode 6. During a same-state update, mode-6 starts are allowed only
  for slot 1, which has no earlier durations to clear; slot replacement uses
  the existing generation and mutation guards. Automatic starts with
  duplicate-reuse flag 2 remain rejected. These are bridge restrictions, not
  established DLL behavior.
  The bounded clock accepts a zero published duration:
  after initial dispatch it holds at an intermediate key, but still completes
  when the next key is the non-looping terminal key. This follows the static
  forward/reverse branches; zero-duration loops and callback behavior remain
  unverified. Single-frame modes 6/7 hold completion until the DLL's transition
  factor reaches 1, then finish without re-entering the loop range even if the
  loop flag is set. Those transitions and non-looping single-frame actions
  dispatch their frame events on each update, including
  the initial duplicate when the initial marker is clear; the marker is set
  between those batches. Each callback uses the existing replacement and slot
  mutation guards. For slot 1, an ordinary single-frame loop with positive
  duration and a secondary range consistent with the direction flag now
  dispatches the current frame before reinitializing the range, then dispatches
  the loop-entry frame after publishing the new range and start time. Re-entry
  uses the same callback mutation guards. Other looping single-frame cases,
  root movement callbacks and original track-state effects remain incomplete.
  Other callback-triggered mode-6 starts, original loop timing and runtime
  equivalence remain unverified.
* Completion callbacks compare all 64 published slot bytes before and after
  invocation and mark changed slots with `0x80000000`. The bridge now defers
  completion dispatch until after stepping slots and rechecks the ID, active,
  completed, and mutation flags; it also avoids dispatching for a replacement
  tracked by the bridge. Full DLL eligibility, event-callback timing,
  callback ABI and reentrant behavior are not verified.
  As a conservative bridge policy, deferred pose saves also compare the
  queued slot bytes against the current slot, ignoring only the completion bit
  set by the updater. This prevents a callback editing another slot from
  having those edits immediately overwritten, even if its ID and generation
  are unchanged. This is not established DLL behavior and does not reconcile
  a directly edited slot with its existing bridge clock on later updates.
  The selected DLL stores the event-table and completion pointers at slot
  offsets `0x34` and `0x38`, and reads the completion pointer during the
  completion pass. The bridge now publishes both pointers and reads the
  current completion pointer at dispatch. A crash capture showed a slot
  registered with `0x10010fd0` later containing `0x40400000`, which the
  bridge tried to call. As a safety policy, dispatch now requires the current
  nonzero pointer to match the action's registered pointer; changed pointers
  are skipped and logged. Slot reuse or the writer has not been identified.
  This intentionally does not model callback replacement. Event entries are still parsed and
  cached at action start; changing the published event pointer is not modeled.
  The bridge's ID and generation checks remain more conservative than the DLL.
* The observed two-slot `running_legs` transition now uses a bounded mode-7
  layered rigid pose instead of replacing the whole base pose. Zero current
  keys leave the underlying bone pose intact. This is based on static DLL
  analysis, not a visual or runtime comparison; other layers remain limited.
* Static `ShineEng.dll` analysis links `ClientStartStandingWeaponAnimation`
  (`0x10010a20`) to the table at `0x1016cea0`: the pistol entry starts
  `staying_pistol` at 0..5 with flags `0x21`, slot 2, no events and a
  completion callback. `OpenSmdAnimationAction` maps `0x20` to mode 1;
  `BlendSmdBoneKeyFrames` adds rotations and non-root translations. The bridge
  now accepts the eight standing weapon action names with this bounded shape
  and renders that layer alongside the base and supported running transition.
  Callback ordering, timing, visibility and visual results remain unverified.
* The selected ShineEng running-weapon tables at `0x1016cfe0` and `0x1016d120`
  describe eight slot-2 upper-body actions with no frame events. The transition
  uses flags `0x41`, frames 0..20 for the pistol and 20..30 for the others;
  its completion callback `ClientStartRunningWeaponAnimationReset` clears the
  slot and starts flags `0x21`, frames 0..20 or 0..30 respectively. The engine
  scales transition duration by 0.5 and repeat duration by 0.75. The bridge
  now accepts these exact shapes and renders their mode-7 and mode-1 layers.
  Portable tests sample all eight actions with the extracted Ron model.
  Callback replacement, actual engine calls, timing and appearance have not
  been verified in game; firing remains opt-in.
* Slot updates now clear IDs of inactive nonzero-blend slots before stepping,
  as in `UpdateSmdAnimationActionSlots` (`0x2001f2f0`), and read the published
  frame duration for subsequent clock increments without rewriting an already
  scheduled interval. Static `ClientStartWeaponFireAnimation` (`0x10010dc0`)
  multiplies that duration by 0.8 after starting the firing action. Its
  two phases are enabled by default; `SHINE_EXPERIMENT_PLAYER_FIRE=0` disables them.
  The selected tables at `0x1016d260` and `0x1016d3c8` use slot 4 mode 7
  for transition and slot 2 mode 1 for reset; eight exact name/frame shapes
  are accepted. The shared reset event covers frames 0 through 26, with no
  movement callback. Both phases require a completion callback. The entry
  and reset switches select sonic using different case values (7 and 8).
  Timing, callback ABI, actual slot replacement and appearance remain
  unverified; this opt-in can still produce broken poses.
* Static `BindSmdActionSlotsAndApplyPose` (`0x2001fe30`) applies valid nonzero
  slots in index order without checking the active bit. Consequently the
  player preview now accepts an inactive mode-7 `running_legs` layer until
  the next update clears its ID, including alongside a firing layer. This
  preserves a transient terminal layer; it does not establish whether the
  original game actually renders between those updates or prove callback order.
* `ClientStartPlayerDeathAnimation` (`ShineEng.dll` `0x10011540`) clears
  the animation slots, then selects one of six slot-1 actions from table
  `0x1016d528` with flags `0x4001`: `death_head_hit` and
  `death_abdomen_hit` end at 61, `back_death1`, `blow_jump_back` and
  `blow_jump_front2` at 41, and `twist_death4` at 34. The object-death
  table at `0x1016d600` starts those same actions at their final frame.
  Both use a shared 0..20 event callback and a completion callback. The
  bridge accepts those exact shapes by default; `SHINE_EXPERIMENT_PLAYER_DEATH=0` disables them;
  portable tests sample beginning, middle and final poses on Ron. Original
  callback timing, camera effects, corpse lifecycle, respawn and appearance
  remain unverified; this is not complete death-animation parity.
  The event table points to the newly recovered cdecl function
  `HandleClientFiringFrameEvent` (`ShineEng.dll` `0x10010fa0`); it may call
  `ClientSelectWeaponAnimationForMovement`, which can replace the active slot.
  The original `DispatchSmdActionFrameEvents` snapshots the slot and stops
  when a callback changes it. The bridge now snapshots and marks the slot,
  stops stale dispatch and preserves any replacement bridge clock. If the
  callback edits the slot without replacing its bridge clock, the old clock is
  discarded rather than risk overwriting the edit; this may freeze that action.
  The bridge now dispatches each crossed frame before advancing the next, with
  a preflight catch-up bound. Its clock, interpolation, callback
  ABI and direct-edit handling remain approximate; frame-exact DLL equivalence
  and firing reentrancy are not established.
  Static inspection of forward and reverse terminal branches (`0x2001ee92`
  and the corresponding reverse path) also shows that a non-looping,
  multi-frame action clears active flag 8 before its terminal event. The bridge
  now follows that ordering for its bounded clock. For this path it also retains
  the penultimate/terminal pair and pre-terminal track times when publishing
  the final pose. Intermediate clock steps are now kept private and published
  after completion callbacks; terminal frame indices are written before the
  terminal callback, as in the DLL. The deferred save checks slot ID, mutation
  flag, and bridge generation to avoid overwriting replacements. A conservative
  per-thread guard rejects a nested update of the same state and returns its
  published active count, preventing that update from invalidating pending
  saves. It does not defer the nested request; updates to other states and
  callback replacements remain allowed. This is a bridge safety policy, not
  established DLL behavior. Full original track serialization and reentrant
  behavior remain unverified. Single-frame looping and root-track side effects
  remain incomplete.
* Each bridge update checks the `0x40000000` initial-dispatch flag and sets it
  only after successful current-frame event dispatch, as in
  `AdvanceSmdActionForward` / `Reverse`. If it is cleared after the initial
  update, the current-frame batch precedes crossed-frame events, including
  the terminal event. A callback replacement is not marked by the old action.
  Exact loop re-entry dispatch and root-track side effects remain incomplete.

The two earlier milestones are commits `bd60760` and `1b921d0`. See
`docs/OPENGL-STRUCT-RE.md` and `progress/opengl.json` for detailed findings,
deployment, and limits.

## Verification and limitations

Latest run: 394 library tests, the native launch test, and 11 progress-report
tests passed. Release builds succeeded for Linux `ShineNative`, 32-bit Windows
`Shine`, and 64-bit Windows `ShineNative`. These builds produce existing
Rust 2024 unsafe-operation warnings. Layer tests include synthetic poses and
the shipped `kc_301f.smd` / `PlayerAnim.sms` assets; they do not exercise the
Windows vtable, a DLL oracle, or an in-game scene. No new
runtime behavior or visual parity is claimed.

The action clock and loop timing remain approximate. Complete action frame
clamping, general automatic slot selection, other duplicate handling, blended
general multi-slot poses, default-on firing and other upper-body actions, movement callbacks, weighted joints, per-bone visibility,
and callback/reentrant equivalence remain incomplete. Slot-state saving does
not serialize original track state.
The experimental player path accepts only narrow action shapes, and animation
rendering falls back when unsupported. Do not infer that shooting, weapon
switching, or player animation is fully fixed from these changes.

## Suggested next steps

1. Compare action start, frame boundaries, loops, and completion against the
   selected DLL in a disposable staged copy; record exact inputs and results.
2. Verify callback ABI, owner timing and reentrant slot replacement before
   extending callback support. Do not call unvalidated pointers from tests.
3. Implement and independently test original slot selection, remaining frame
   clamping cases, and track-state save, including error paths. The clamp limit is the runtime
   track at bone index zero's key count at `+0x1c`, including the loader's
   terminal record; it is not necessarily the maximum frame across tracks.
4. Recover and test multi-action blend modes and weighted skinning before
   claiming character or first-person weapon rendering parity.
5. Update Ghidra annotations and `progress/opengl.json` alongside each bounded
   implementation; preserve the selected baseline and original binaries.
