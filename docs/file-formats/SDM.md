# SDM — recorded demos

`Data/Demos/*.sdm` stores a stream of client receive records. A recording
references game assets by name. For model geometry see [SMD](SMD.md).

## Framing

Read one little-endian `u32` at the start. The recorder writes `0xffffffff`;
the reader preserves this word and does not infer a version from it.
Then repeat `[u32 byte_count][byte_count bytes]` until EOF at a record
boundary. The count excludes its own four bytes.

| Byte count | Meaning |
|---:|---|
| 0 | Ends a receive batch. Preserve it for playback; elapsed time comes from snapshots. |
| 1, payload `02` | Disconnect written when recording stops. No transport header. |
| ≥10 | Ordinary message: two 32-bit words and one 16-bit word of transport header, followed by server commands. |

The [native reader](../../src/engine/demo.rs) rejects lengths above 8192
and truncated records. Preserve other short records for inspection. The
last nine bytes of a batch followed by a stop can be
`00 00 00 00  01 00 00 00  02`.

## Server commands

Read bits least significant first. Commands begin with an 8-bit opcode;
their fields determine where the next opcode starts. Strings end in NUL.
For unaligned strings and opcode `0x1b`, the reader skips the remainder of
the current byte **and another byte**. Selected commands:

- `0x06` game context: `f32` version, `i16` client number, `u8` max clients,
  `u8` game type, `u32` game mode, level description string. Model and sound
  name lists each end with an empty string. Next come an `i32` effect count
  and `(name, u32)` pairs, an `i16` variable count and `(name, value)` string
  pairs, then a string, `f32[3]` and `f32`.
- `0x18` and `0x19`: `i16` byte length followed by fragment bytes.
  Accumulate fragments across messages. On `0x19`, append the assembled
  commands **after** any remaining commands in the current message.
- `0x1a` [snapshot](../../src/engine/demo/snapshot.rs): `u32` sequence,
  `f32` server time, `u8` backward distance to base (zero for no base),
  `u8` flags, [player delta](../../src/engine/demo/player_state.rs), then
  increasing 10-bit object IDs with [object deltas](../../src/engine/demo/object_state.rs).
  ID zero ends the objects. A byte count and that many area bytes follow.
  Retain earlier snapshots to resolve deltas.

## Sampling a snapshot

The following indices refer to decoded field tables, starting at zero.
Float fields retain IEEE-754 bits in the decoder. Player fields 6–8 give
origin, 24–26 give view angles in degrees, and 27 gives view height (the
reader retains the unsigned byte). Add height to Z for the native eye
position. Player field 5 identifies the local entity. Object fields 5–7
and 14–16 give base position and angles; 40 is the primary model index.
Field 48 is a separate 10-bit event ID. In the sample, type 2 objects
reference models 49 (`players/ron.smd`) and 50 (`players/baster.smd`).
The same type has event IDs up to 840, well beyond the 73 model entries.
Field 44 is the weapon byte. Field 51 maps to byte 152, named
`bSpawn_count` in the current `CEntityNetState` layout. Native playback
uses a change of this byte to break motion interpolation and reset the
actor's animation, even if the entity number and model stay the same.
Animation clips come from the player model's [SMA](SMA.md) or
[SMS](SMS.md) assets. The locomotion choice is inferred from motion.

For native playback, consume all snapshots through the clock time `t`,
including ties. Between the latest due time `a` and the next time `b`,
sample motion at `(t - a) / (b - a)`. Keep the current object list and
stats until `b`. For example, at 10.25 s between 10.0 and 10.5 s, yaw
350° → 10° passes through 360°. Empty records add no time. These sampling
rules are native playback choices; the file stores no interpolation factor.

## Death and body snapshots

Player field 1 is `nPm_type` (`EPlayerMoveType`). At 54.391254 s in
`enter-sp-2bots.sdm` it changes to `PM_DEAD` (3), with health -1 and
external event `0x143`. At 56.391373 s it returns to `PM_NORMAL` (0)
with health 100. Camera-only native recordings can have zero health.

Object field 28 includes `RF_DEAD_ENTITY` (`0x20000`). For actor 462:

| Server seconds | Object | Kind | Model | Spawn | Event | Parameter |
|---:|---:|---:|---:|---:|---:|---:|
| 37.52465 | 462 | 2 | 50 | 1 | `0x243` | 2 |
| 37.841312 | 462 | 2 | 50 | 1 | `0x320` | 22 |
| 39.541294 | 457 | 0 | 50 | 1 | `0x041` | 2 |
| 45.374657 | 462 | 2 | 50 | 2 | `0x020` | 20 |

The first three rows have the dead flag. The last row shows the live
actor again. `EClientSnapshotEvent` names low byte 67 `PLAYER_DEATH`
and 65 `CREATE_BODY_QUE`. The matching parameters suggest a shared
`EPlayerDeathAnimType` index (2 = back fall). Native playback uses
parameters 0–5 from those events only. The event-to-animation mapping
and the choice to hold a body's final frame need original-client comparison.

## Weapon-fire events

The local player uses player field 22 (`nExternal_event`, 10 bits), with
field 23 holding its byte parameter. This is separate from the event
sequence and two slots in fields 17–21. Type 2 actors use object field
48 (`eEvent`, 10 bits) and field 49 (`eventParm`, 16 bits).

Compare the **full ten-bit value** against that actor's previous value
before interpreting the low byte. Low byte `0x48` is `SNAP_EVENT_WEAPON_FIRE`
in the exported `EClientSnapshotEvent` enum. In the sample, local tokens
`0x148` at 2.5018647 s and `0x248` at 2.5518672 s both represent fire.
Keeping the same token across deltas does not trigger a new shot. Check
every delivered snapshot even when drawing only once per several updates.

The sample has 372 transitions to local fire: 245 with `stats[2]` = 0,
114 with 1, 11 with 2 and 2 with 3. Player field 48 and the external event
parameter are zero on all these transitions. Playback selects the local
weapon from `stats[2]` and the remote weapon from object field 44.
These counts describe the file; they do not establish original animation
timing or the number of projectiles spawned.

## Moving map brushes

In `enter-sp-2bots.sdm`, type 8 objects reference inline SLV models.
Resolve field 40 through the model table, then parse `*N` as SLV submodel
`N`. For example, object 205 uses model index 14, named `*13`.

The [native evaluator](../../src/engine/demo/snapshot.rs) reads the following
trajectory fields (zero-based wire indices):

| Component | Kind | Start (s) | Duration (s) | Base vector | Rate per second |
|---|---:|---:|---:|---:|---:|
| Position | 2 | 3 | 4 | 5–7 | 8–10 |
| Angles | 11 | 12 | 13 | 14–16 | 17–19 |

For position kind 4, the observed door and lift segments follow
`base + rate × clamp(client_time - start, 0, duration)`. The base can
remain constant across several snapshots during motion. Object 205 has
a segment starting at 36.441334 s with duration 0.91 s and vertical speed
200 units/s. At frame 740 its position kind is 0 and base Z is 182.
The continuous rotators in this sample carry changing angle bases with
angle kind 3. Native playback interpolates those sampled angles. It applies
the same bounded segment formula to angle kind 4; rotating doors are
untested against the original client.

## Check a recording

From the repository root with the local sample available:

```sh
cargo run --release --bin ShineNative -- --inspect-demo demos/enter-sp-2bots.sdm
```

The 2,412,970-byte sample contains 27,609 nonempty records and 27,569 empty
ones. The largest payload is 634 bytes. It ends in `01 00 00 00 02`.
The inspector uses the playback event tracker to count changes, grouped by
weapon. The sample gives the following counts:

| Stream | Pistol (0) | Machine gun (1) | Shotgun (2) | Grenade launcher (3) |
|---|---:|---:|---:|---:|
| Local player | 245 | 114 | 11 | 2 |
| Object 462 | 87 | 346 | 10 | 3 |
| Object 465 | 21 | 439 | 4 | 9 |

Object counts include a fire token present when the actor first appears or
returns after being absent. A retained token can therefore be counted again
after a visibility gap. Counts accumulate across all contexts in the file.
If command decoding fails, the inspector prints partial statistics and exits
with a nonzero status. Check the exit status before using the counts.
See [demo playback, recording and screenshot comparison](../DEMOS.md).
The [research notes](../DEMOS-HANDOFF.md) include additional DLL observations.
