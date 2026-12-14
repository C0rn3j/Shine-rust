# Point and flag audio handoff

## Scope and implementation

`ShineNative`'s CTF preview now emits ordered audio events as flag actions
occur, including bot actions: a shared flag-taken sound, local-team or
opposing-team capture and touch/timeout-return announcements, and delayed blue lead,
red lead and tie announcements. The SDL effects player applies its existing
effects volume/mute settings; the pickup cue uses gain 0.8. The local player
is currently always blue in this preview. Audio is based on the preview's
existing approximate CTF simulation, not an original-DLL hook.

The score transition timer starts when a different leader/tie is observed,
is cancelled if the score returns to the last announced state, and waits
approximately two seconds before playing. This is an approximation of the
original game-type-3 logic, not a runtime-verified timing reproduction.
Team Deathmatch now announces lead/tie transitions immediately. CTF and Team
Deathmatch also play a two-second-delayed, once-per-team one-from-limit
warning if a positive score limit is configured. A pending warning is cancelled
if the score leaves the threshold. Deathmatch has a separate delayed local
player warning and an immediate, once-only bot warning. Other modes are not
covered. Preview scores and match-end timing remain approximate.

## Static evidence

Ghidra `/ShineEng.dll` is the project copy of `Bin/ShineEng.dll`, SHA-256
`0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`.
Its recorded executable path and SHA-256 were checked against that file.
No original runtime observation was performed.

* `CtfHandleFlagPickupOrCaptureAlternate` at `0x10006cb0` calls
  `ServerCreateGlobalSoundEvent` with `teamplay/flagtake.wav` and 0.8 for a
  flag pickup, and emits snapshot event `0x55` with the capturing team.
* `ClientDispatchSnapshotEvent` at `0x10008e40` chooses local-team media
  `0x5a`/`0x5d` for return/capture events `0x54`/`0x55`, or the
  corresponding blue/red media for the other team.
  `ClientPrecacheGameMedia` at `0x1000b770` maps these to
  `coment/weretflag.wav`, `blueretflag.wav`, `redretflag.wav`,
  `wecapflag.wav`, `bluecap.wav`, and `redcap.wav`.
* `GameRulesUpdateMatchStateAndLimits` at `0x100516a0` selects
  `coment/blueleads.wav`, `redleads.wav`, and `nowin.wav` on team score
  transitions. Game type 3 uses two-second timers; game type 4 uses
  immediate transitions. It also references `coment/1flag.wav` near the
  capture limit. Ghidra comments record these observations.
  Its Deathmatch branch uses separate once-only flags for clients and bots:
  the client branch starts a two-second deadline and the bot branch plays
  immediately when the frag limit minus score is less than two. The deadline
  is compared strictly against a separate global clock; their relationship
  has not been runtime verified. The native preview models one local client.
* `CtfSpawnDroppedFlag` at `0x10007820` assigns `CtfReturnDroppedFlag`
  (`0x10007600`) as a timed callback, normally after 30 seconds; that callback
  emits event `0x54`. There is a special one-second case when owner health
  is nonpositive and `DAT_10348b48 == 0x17`. The native preview does not model
  that special case.
* The supplied `NMG/HTT/Data/Sounds/coment` contains neither
  `blueretflag.wav` nor `redretflag.wav`, although it contains
  `blueret.wav` and `redret.wav`. Whether the latter are appropriate
  replacements is unverified, so no substitution is made and missing clips
  remain silent.

## Verification and next steps

Unit tests exercise simultaneous pickups, capture, touch and timed return, cue
selection, lead/tie transitions, warning timers, and interrupted score changes.
The Deathmatch warning test covers bot/client timing and once-only state. With
`SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data`, `cargo test --lib` passed
444 tests; `cargo test --test native_launch` passed its one test;
`python3 scripts/test-progress-report.py` passed 13 tests. Release builds
passed for Linux `ShineNative`, Windows i686 `Shine`, and Windows x86_64
`ShineNative`. Existing Rust 2024 unsafe-operation warnings remain.

No staged interactive listening or DLL-oracle comparison was performed.
Next, validate audio and event ordering in a staged game copy, establish
whether alternate return assets are legitimate, investigate the special
one-second timeout case and exact score-warning clock behavior, and extend
cues to other native modes. The preview immediately ends a limited match,
which can prevent pending announcements from playing. CTF collision, scoring
and match-end timing remain preview approximations.
