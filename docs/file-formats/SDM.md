# SDM — recorded demos

`Data/Demos/*.sdm` stores a stream of client receive records. A recording
references game assets by name. For model geometry see [SMD](SMD.md).
For running and comparing playback see [DEMOS.md](../DEMOS.md).

This specification covers the **7.00** protocol in the selected x86 DLLs.
Addresses below are Ghidra virtual addresses in `ShineEng.dll` unless
qualified. Static evidence: the recorder, server writers, client readers,
dispatch tables and renderer listed below. File observations refer to
`enter-sp-2bots.sdm` only. Native implementation choices are labeled separately.

| SHA-256 | Input |
|---|---|
| `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70` | `Bin/ShineEng.dll` |
| `24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493` | `Bin/RendOGL.dll` |
| `e48337687d98544885213b2d66352febbd5b2346ac87b632ad26fc1cfc4ef794` | `demos/enter-sp-2bots.sdm` |

Decoder path: [records](#framing) → [commands](#server-commands) →
[context](#game-context-06) → [snapshots](#snapshot-1a) →
[player](#player-delta) and [object](#object-delta) deltas.
[Worked example](#worked-example) gives exact cursor positions.

## Framing

Read one little-endian `u32` at the start. Both recording paths
(`1001b2b0`, `1001b520`) write `0xffffffff`; `1001b790` reads this word.
The protocol version is in the command stream.
Then repeat `[u32 byte_count][byte_count bytes]` until EOF at a record
boundary. The count excludes its own four bytes.

| Byte count | Meaning |
|---:|---|
| 0 | Ends a receive batch. Preserve it for playback; elapsed time comes from snapshots. |
| 1, payload `02` | Stop marker written by `1001b220`. No transport header. |
| ≥10 | Ordinary message: two 32-bit words and one 16-bit word of transport header, followed by server commands. |

The [native reader](../../src/engine/demo.rs) rejects lengths above 8192
and truncated records. Preserve other short records for inspection. The
last nine bytes of a batch followed by a stop can be
`00 00 00 00  01 00 00 00  02`.

`ClientWriteDemoMessage` (`1001b020`) saves the length and receive buffer.
`ClientReceiveNetworkOrDemoMessage` (`1001b090`) returns zero for an
empty record, tries all three header reads for **every** nonempty record,
and stops playback on failed file reads. Thus the stop marker contains
the disconnect opcode, but the DLL has no dedicated short-record branch
that dispatches it. A native reader can recognize it before reading a header.
`1001adf0` polls again while in signon state 2. A record can contain
multiple snapshots; neither record counts nor empty batches measure frames.

### Ordinary payload

| Byte offset | Type | Meaning from `10003ef0` / `100040f0` |
|---:|---|---|
| 0 | u32 | Low 30 bits: outgoing packet sequence. Bit 31: reliable data included. |
| 4 | u32 | Low 30 bits: acknowledged packet sequence. Bit 31: reliable acknowledgement bit. |
| 8 | u16 | Sender's `local_connection_port`, compared as a 16-bit value on live receive. |
| 10 | bits | Commands to end of payload. Reliable bytes precede other data without a separate length here. |

The writer masks out bit 30 in both words. Demo playback consumes the
header and goes straight to the parser. Keep the **snapshot sequence**
inside `1a` separate from either transport word. There is no per-command
length prefix, fixed frame rate, file index or separate asset archive here.

### Bit and string primitives

- `uN` reads N bits, low bit first within each byte, first bit contributing
  `1 << 0` to the result. `iN` interprets the same pattern as two's
  complement. `f32` reinterprets 32 bits as IEEE-754 binary32. All can
  cross byte boundaries. See `10001070`, `10001340`, `10001440`–`100014d0`.
- `align` on a zero-based bit cursor `b`: if `b % 8 != 0`, set
  `b = 8 * (floor(b / 8) + 2)`; otherwise leave it alone. The engine
  counts a partial byte as used and then advances **one extra byte**.
  Ignore padding contents. Apply only before strings, after `1b` and at
  the end of `1a`. In particular, never align between object baselines.
- `z` means align, then read bytes through the first `00`, consuming it.
  Preserve the bytes; the stream declares no character encoding.
  `100011f0` checks length including NUL against 2047; `10001510` stops
  at NUL or 2047 content bytes. Writers should limit content to 2046 bytes.
- `F` is a delta float: a **zero** bit followed by `u13` means
  `float(u13 - 4096)` using signed subtraction; a **one** bit means
  raw `f32`. Readers can decode −4096; both writers use the short form
  for exact integers only when `0 < integer + 4096 < 8192`. They compare
  scalar storage before encoding. A changed value replaces its base.

## Server commands

`CClientParse_mfParseServerMessage` (`1001edd0`, jump table `1001f898`):
read a `u8` opcode at the current bit position. The table gives subsequent
fields in order. **Opcodes are hex.** End on buffer exhaustion; the reader's
`-1` is an out-of-data result. `00`, `0e` and values above `1d` have no
defined handler. Stop on unknown commands: there is no general skip rule.

| Op | Payload | Interpretation |
|---|---|---|
| `01` | — | No operation |
| `02` | — | Disconnect and reset |
| `03` | i32 version | Compare integer to 7 (`fild` at `1001ef55`). Context uses a float. |
| `04` | u8 font, u8 print level, z text | Select renderer font, localize `$name$` tokens, print. First `fe` truncates text with a newline. |
| `05` | z text | Console command buffer text. Treat as inert data in an inspector. |
| `06` | [context](#game-context-06) | Initial game state and precaches |
| `07` | u8 index, z style | Light style: pipe-delimited float vectors |
| `08` | u8 slot, z name | Scoreboard name |
| `09` | u8 slot, f32 start time | Scoreboard slot `+0x100`. The client subtracts this from game time and formats elapsed minutes and seconds (`1002080f`–`10020842`). |
| `0a` | i16 client/entity, u8 slot, i16 score, f32 ping | Ping in seconds; client converts `ping × 1000` to integer ms (`1001f3b6`). Matching local ID updates frags. |
| `0b` | [indexed sound](#sound-commands) | Positional sound |
| `0c` | [sound control](#sound-commands) | Dispatch control event |
| `0d` | [named sound](#sound-commands) | Register and play by name |
| `0f` | u8 slot, u8 team, i16 client/entity | Team and client mapping; scoreboard slots can exceed the human client count. |
| `10` | z pairs | Backslash-delimited alternating names/values (`1001ecc0`); empty tokens skipped. |
| `11` | u10 ID, [object delta](#object-delta) | Install one baseline relative to zero (`1001e0c0`). No list terminator inside this command. |
| `12` | u8 paused | Nonzero pauses, zero resumes; also controls CD playback. |
| `13` | u8 stage | Advance if greater: 0 disconnected, 1 prespawn, 2 spawn, 3 begin, 4 active. |
| `14` | z text | System status overlay |
| `15` | f32 duration, z text | Timed overlay |
| `16` | z text, i16 match flags | Replace center text and match state |
| `17` | — | Request `help` (`1016f524`) |
| `18` | i16 size, raw bytes[size] | Append fragment |
| `19` | i16 size, raw bytes[size] | Append fragment and complete stream |
| `1a` | [snapshot](#snapshot-1a) | Server frame; align at end |
| `1b` | align | Finish packed command run |
| `1c` | z name | Append model precache entry |
| `1d` | z name | Append sound precache entry |

`16` flags (hex, `EClientMatchFlags`): `01` scoreboard, `02` briefing,
`04` hide HUD, `08` task briefing bit, `10` win, `20` fail, `40` time
limit, `80` frag limit, `100` server load. The result UI paths compare
the entire value with `10` or `20`.

**Fragments** (`1001f5b9`, `1001f607`): keep one staging buffer across
records, including empty polls. Copy exactly the indicated byte count at
the byte cursor. On `19`, extend the **end** of the current command buffer
with all staged bytes and clear staging. Continue at the byte after the
fragment. For `18(A)` followed by `19(B), C`, parse `C` before `A || B`.
The assembled bytes have no transport header. Reject negative lengths,
truncation, unaligned raw fragments and unfinished assemblies in a strict
reader. Bound both staging and expanded message sizes.

### Game context (`06`)

Writer `ServerQueueClientInitialState` (`10053890`), reader
`ClientParseGameContextAndPrecache` (`1001d390`). Read in this order:

```text
f32 version = 7.0
i16 reset_mode
u8  max_clients                 # nonzero
u8  game_type
u32 game_mode
z   level_description
repeat z model_name until empty # consume empty terminator
repeat z sound_name until empty
i32 effect_count
repeat effect_count: z effect_name, u32 media_type
i16 variable_count
repeat variable_count: z name, z value
z fog_mode, f32 red, f32 green, f32 blue, f32 density_or_distance
```

- `reset_mode` controls memory cleanup. The server
  writes `10460aec`, set to 0 or 1 by `ClearGameMemory` (`1013c6d0`).
  `1001a1f0` conditionally passes it back to that routine, where bit 0
  controls renderer cleanup. Use **player field 5** for local entity identity.
- Game type: 0 none, 1 single, 2 deathmatch, 3 CTF, 4 team, 5 domination,
  6 assault. With a current rule task the writer sends `0x80 + task_type`;
  `0x84` therefore means task 4. Mode: 1 arcade, 2 tactical, 0 otherwise.
- Preserve list order and index 0. In the sample each list begins with
  `<default>`; model 1 is the world (`enter.slv`), followed by `*1` etc.
  The client selects the second model as its BSP and clears sound handle 0.
  `1c`/`1d` ignore empty names; before list initialization the client queues
  up to 128 names per kind and appends them after that kind's main list.
  The effect pair goes to renderer slot `+0xf4` as `(name, -1, media_type, 0)`.
- The final fields come from world entity offsets `+0x46c` through `+0x47c`.
  Renderer slot `+0x44` → `RendOGL.dll:20058670` copies RGB and the scalar
  and recognizes `Linear`, `Exp`, `Exp2` case-insensitively; other names
  disable fog. The sample has `None`, `(1,1,1)`, `1`.
- Start fresh asset, baseline and snapshot state for a new world. A typical
  signon writes `04`, `06`, optional `10`, `13 01`. `10055760` writes
  repeated packed `11` commands, `1b`, alignment and `13 03`. These groups
  can arrive fragmented.

### Sound commands

Each begins with `u8 flags`. Test the masks in the listed order. An absent
field consumes zero bits. `Q24` = `i16 whole` followed by `u8 fraction`,
decoded as `whole + fraction / 256`; e.g. `ff ff 80` gives −0.5.
`Q16` = `i16 / 64`. See `10001280`, `100012c0`, `10001570`, `100015b0`.

| Op | Mandatory after flags | Optional, in wire order (hex mask → field) |
|---|---|---|
| `0b` | i16 sound table index | `80` → i16 entity, `01` → Q24[3] origin, `02` → Q24[3] direction, `04` → Q16[3] extra vector, `08` → u8 channel, `20` → u8 volume, `40` → u8 attenuation |
| `0c` | — | `80` → i16 entity, `40` → u8 control parameter |
| `0d` | z path | `20` → u8 volume |

`1004a2d0` and `1001e1e0` agree on `0b` order; `10` affects recipient
selection and adds no bytes. Missing vectors default to zero, optional
scalars to −1 for `0b`/`0c` (`1001ebe0`). `0d` (`1001ec40`) defaults to
volume 255. Preserve unknown flag bits. The extra vector's physical
meaning and backend-specific control actions remain uncertain.

## Snapshot (`1a`)

```text
u32 sequence, f32 server_seconds, u8 distance, u8 flags
player_delta
repeat:
    u10 id
    if id == 0: break
    object_delta
u8 area_count, u8 area_mask[area_count]
align
```

`1001edd0` reads sequence; `1001e900` reads the rest via `100020d0`,
`1001e410` and `1001e380`. The server counterparts are `10054c30` and
`10054af0`. The [native decoder](../../src/engine/demo/snapshot.rs)
keeps 32 snapshots.

1. If distance is zero, use no previous frame. Otherwise subtract distance
   from sequence with 32-bit wrap; the DLL also treats a signed result
   below 1 as no base. For a positive result require an exact valid match
   at `base & 31`. The DLL logs stale references; a strict reader should
   report a missing base. The writer falls back to full frames for distances
   over 28 or expired object history. The client stores 2048 parsed objects
   in a ring and warns when the base starts more than 2016 entries back.
2. Clone the base player or zero it. Start with the base frame's **visible**
   object map, empty for a full frame. Process strictly increasing IDs 1–1023.
   For each ID, use its previous visible state, else its `11` baseline,
   else zeros. Replace or remove that ID only. Copy all omitted old entries,
   including the tail after ID 0. Baselines alone never make an object visible.
   Removing an object leaves its baseline available for re-entry.
3. Read the area count immediately after the ten zero bits. Maximum 63.
   Read the bytes literally, zero the unused tail. The client sets flag
   `08` for a full frame; for a delta it clears `08`, then sets it on any
   received byte differing from the base. Preserve raw flags separately.
4. Align, invalidate skipped sequence slots (up to 31) and store the result
   at `sequence & 31`. Retain stream order for repeated sequence/time pairs.
   For seeking, checkpoint tables, baselines, fragment state and history;
   even a full snapshot can reference earlier baseline and asset commands.

**Flags (hex):** instructions at `10054f4f`–`10054f70` emit `04` with
a base, `14` without, OR `02` on rate/overflow delay. Use `distance` for
base selection. `1000e5c0` and `1001a2a0` test **`01`** for initial
eligibility. The exported `SNAPFLAG_NOT_ACTIVE = 04` label conflicts
with these instructions and with the sample. The purpose of the always-set
`04` in this writer remains unresolved.

### Player delta

`NetworkWritePlayerStateDelta` (`10001cc0`) / `NetworkReadPlayerStateDelta`
(`100020d0`), [native reader](../../src/engine/demo/player_state.rs).
For **each** of the 52 fields in ascending order, read one change bit.
If set, read that field **immediately**; otherwise inherit. No leading
field count or combined scalar mask. Then process four arrays in order:

| Array | DLL byte offset | Wire element | Interpretation |
|---|---:|---|---|
| `aStats` | 356 | 16 bits | Signed values or bitsets by slot |
| `aPersistant` | 388 | 16 bits | Persistent player values |
| `aAmmo` | 484 | 16 bits | Indexed by ammo tag |
| `aPowerups` | 420 | i32 | Convert numerically to float |

Each array independently starts with one presence bit. Zero inherits all
16 entries. One is followed by `u16 mask`, then one value for each set bit
from slot 0 to 15. A player with no changes costs **56 bits**.

Stats: 0 health (signed), 1 pending weapon (−1 none), 2 active weapon,
4 armor, 7 owned weapon mask (`1 << weapon_id`). For weapon IDs 0–8
use ammo slots `[3,3,0,4,5,1,2,6,2]` respectively; see [WEAPONS](../WEAPONS.md).
Player field 48 is labeled `loopSound` and has the sound lookup flag,
despite the `nWeapon` label at offset 352 in the current structure.

### Object delta

`NetworkMessageWriteDeltaObject` (`10001990`) /
`NetworkMessageParseDeltaObject` (`10001600`),
[native reader](../../src/engine/demo/object_state.rs). After a `u10` ID:

```text
if u1 == 1: remove; return
if u1 == 0: emit unchanged copy of chosen base with this ID; return
selector = u5
mask = u54 if selector == 31 else preset[selector]
for i = 0..53:
    if mask & (1 << i): replace field i by its encoded value
emit state with this ID
```

Thus `1` removes, `00` copies and `01` updates (bits in **read order**).
The writer can omit unchanged visible objects; a newly visible object
identical to its baseline needs the explicit copy. Selector 31 transmits
six low bytes then six high bits, without alignment. Presets start at
`10168b98`, stride 12: two low-first mask words and a usage counter.
Below are the low 54 bits as hexadecimal numbers; indices are decimal.

```text
 0 000000000080e0    11 02000001c000e1    22 010000040080e0
 1 000000000000e0    12 0040000000c0e0    23 0000000000c000
 2 0000000000c0e0    13 0010008000c7ed    24 0040000400c0e0
 3 03000000000000    14 01000000000000    25 0300000000c0e0
 4 000000040080e0    15 00000000000060    26 000100100000e1
 5 020000000000e1    16 000000040000e0    27 0000000000c060
 6 00000000000080    17 004000000000e0    28 010000000000e0
 7 0000000400c0e0    18 0100000000c0e0    29 0100000400c0e0
 8 00000000008060    19 004000040080e0    30 2b127f9000c8e4
 9 004000000080e0    20 00000004008060
10 010000000080e0    21 000000000040e0
```

## Field tables

These are the DLL's descriptor names in **wire order**. Each descriptor
is 16 bytes: `(i32 offset, pointer to name, i32 width, u32 flags)`.
Offsets are decimal **in-memory byte offsets**, never file offsets.
Ranges expand in order, one independently coded field per component.
`+4` or `+1` gives the offset stride. Width 0 means `F`; other widths
are literal bit counts. Flag `4` selects byte storage, `1` model lookup,
`2` sound lookup. Keep wire indices in a portable decoder; resolve through
the context at use time. Flags consume no bits.

### Player (`10168d10`, `CPlayerState`, 1660 bytes)

| Index | Offset | Descriptor | Width | Flags |
|---|---|---|---|---|
| 0 | 12 | commandTime | F | 0 |
| 1 | 16 | ePM | 8 | 0 |
| 2 | 20 | bobCycle | 8 | 0 |
| 3 | 24 | pm_flags | 12 | 0 |
| 4 | 28 | pm_time | F | 0 |
| 5 | 32 | numObj | 10 | 0 |
| 6–8 | 164 +4 | origin[0..2] | F | 0 |
| 9–11 | 188 +4 | velocity[0..2] | F | 0 |
| 12 | 200 | gravity | F | 0 |
| 13 | 204 | speed | F | 0 |
| 14–16 | 208 +4 | delta_angles[0..2] | 16 | 0 |
| 17 | 248 | eventSequence | 16 | 0 |
| 18–19 | 252 +4 | events[0..1] | 8 | 0 |
| 20–21 | 260 +4 | eventParms[0..1] | 8 | 0 |
| 22 | 268 | externalEvent | 10 | 0 |
| 23 | 272 | externalEventParm | 8 | 0 |
| 24–26 | 292 +4 | viewangles[0..2] | F | 0 |
| 27 | 304 | viewheight | −8 | 0 |
| 28 | 308 | damageEvent | 8 | 0 |
| 29 | 312 | damageYaw | 8 | 0 |
| 30 | 316 | damagePitch | 8 | 0 |
| 31 | 320 | damageCount | 8 | 0 |
| 32–34 | 220 +4 | grapplePoint[0..2] | F | 0 |
| 35 | 232 | groundObjectNum | 10 | 0 |
| 36–43 | 280 +1 | ModGroupEfs[0..7] | 8 | 4 |
| 44 | 288 | ModIndex | 8 | 5 |
| 45 | 289 | ModIndex2 | 8 | 5 |
| 46 | 290 | ModEfNum | 8 | 4 |
| 47 | 291 | ModBonesEfNum | 8 | 4 |
| 48 | 352 | loopSound | 8 | 2 |
| 49 | 244 | rfFlags | 32 | 0 |
| 50 | 544 | organ_state | 16 | 0 |
| 51 | 1064 | autoswitch | 1 | 0 |

For `−8` consume **eight** bits. `10001340` returns the byte without
normal sign extension for this width. `ePM` values 0–5 are normal,
noclip, spectator, dead, freeze and intermission.

### Object (`10168838`, `CEntityNetState`, 176 bytes)

| Index | Offset | Descriptor | Width | Flags |
|---|---|---|---|---|
| 0 | 52 | eCLOBType | 8 | 0 |
| 1 | 56 | mCLOBFlags | 8 | 4 |
| 2 | 60 | tPos.trType | 3 | 0 |
| 3 | 64 | tPos.trTime | F | 0 |
| 4 | 68 | tPos.trDuration | F | 0 |
| 5–7 | 72 +4 | tPos.trBase[0..2] | F | 0 |
| 8–10 | 84 +4 | tPos.trDelta[0..2] | F | 0 |
| 11 | 100 | tAngles.trType | 3 | 0 |
| 12 | 104 | tAngles.trTime | F | 0 |
| 13 | 108 | tAngles.trDuration | F | 0 |
| 14–16 | 112 +4 | tAngles.trBase[0..2] | F | 0 |
| 17–19 | 124 +4 | tAngles.trDelta[0..2] | F | 0 |
| 20 | 44 | time | F | 0 |
| 21 | 48 | time2 | F | 0 |
| 22–24 | 4 +4 | origin2[0..2] | F | 0 |
| 25–27 | 16 +4 | angles2[0..2] | F | 0 |
| 28 | 32 | renderfx | 32 | 0 |
| 29 | 28 | clefindex | 8 | 0 |
| 30 | 155 | loopSound | 8 | 6 |
| 31 | 40 | solid | 24 | 0 |
| 32–39 | 140 +1 | ModGroupEfs[0..7] | 8 | 4 |
| 40 | 148 | ModIndex | 8 | 5 |
| 41 | 149 | ModIndex2 | 8 | 5 |
| 42 | 150 | ModEfNum | 8 | 4 |
| 43 | 151 | ModBonesEfNum | 8 | 4 |
| 44 | 153 | weapon | 8 | 4 |
| 45 | 36 | icolor | 32 | 0 |
| 46 | 168 | groundObjectNum | 10 | 0 |
| 47 | 172 | powerupBits | 16 | 0 |
| 48 | 160 | eEvent | 10 | 0 |
| 49 | 164 | eventParm | 16 | 0 |
| 50 | 96 | tPos.trGravity | F | 0 |
| 51 | 152 | spawncount | 8 | 4 |
| 52 | 156 | lightstyle | 8 | 4 |
| 53 | 154 | weapon_switch | 8 | 4 |

## Worked example

At file offset `0x19ca` in the sample, including the record length:

```text
21 00 00 00  4f 00 00 00  18 00 00 80  11 72
1a  02 00 00 00  4c 44 84 3f  01 04
00 00 00 00 00 00 00  00 04 04 00 20
```

Bit positions below start **after** the length, at `4f`. Ranges exclude
the end. Packet sequence 79 carries snapshot 2.

| Bits | Decode |
|---|---|
| 0–80 | Header: sequence 79, ack 24 with high bit set, port `0x7211` |
| 80–168 | `1a`, sequence 2, time ≈1.0333343 s, distance 1, flags `04` |
| 168–224 | 52 unchanged player fields, four unchanged arrays |
| 224–234 | ID zero: inherit all objects from snapshot 1 |
| 234–250 | Area length 1, byte `01` |
| 250–264 | Six unused bits plus a whole skipped byte (`20` here) |

For a multi-command check, the 634-byte payload at length offset `0x16cc`
has `1a` at bit 80, `16` at 928, then another `1a` at 4224. Both
snapshots have sequence 0 and time 1.0. The first player ends at 564,
the object terminator ends at 898, and the areas end at 914 before alignment.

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

### Trajectories

`ClientEvaluateTrajectory` (`1000d8b0`) evaluates a single trajectory.
With `dt = at_time - trTime` in seconds, `B = trBase`, `D = trDelta`:

| trType | Value |
|---:|---|
| 0 stationary, 1 interpolate, 2 stop | `B` (cross-snapshot interpolation is separate) |
| 3 linear | `B + D × dt` |
| 4 linear stop | `B + D × max(0, min(at_time, trTime + trDuration) - trTime)` |
| 5 sine | `B + D × sin(2π × dt / trDuration)`; require nonzero duration |
| 6 gravity | `B + D × dt`, then subtract `0.5 × trGravity × dt²` from Z |
| 7 | Unknown-kind error |

Only the position trajectory has an explicit gravity field on the wire.
The [moving brush example](#moving-map-brushes) distinguishes evaluating
one segment from interpolating two sampled transforms.

## Snapshot events

These are values inside deltas. They consume no additional command
bytes. Compare against the previous presented state when transitioning
snapshots; a compression base can be older.

- `10012b70`: a changed, nonzero player field 22 fires with parameter 23.
  Independently iterate `k = newSequence - 2, newSequence - 1` for field 17.
  Slot `j = k & 1` fires if field `18+j` differs from the previous slot
  value or `k >= oldSequence`. Use parameter `20+j`. The comparison here
  describes the DLL's integer loop; wrap at 65536 is untested.
- `10008dd0`: for entity kind ≤32, compare and remember the full field 48
  token, then dispatch changed IDs above 32 after clearing bits `0x300`.
  For kind ≥33 the **kind itself** is the event. Dispatch once while the
  remembered value is ≤32, then remember the kind. Looking only at field
  48 loses transient marks, blood and sound objects even when it is zero.
  The client evaluates position at the active snapshot's server time.
- `10008e40` clears `0x300` before switching. The debug name pointers
  start at `1016a000` for ID 32. The following IDs are **decimal**.
  Names describe the labels in this build; some switch cases do nothing.

```text
32 FirstEvent       47 PlayerGibs      62 Sound              77 FireGlauncher
33 BulletMark       48 WaterTouch      63 GlobalSound        78 FireRlauncher
34 GrenadeMark      49 WaterClear      64 Pain               79 FireRifle
35 RocketMark       50 WaterUnder      65 CreateBodyQue      80 FireHyperblaster
36 BeamMgun         51 WaterLeave      66 TeleOut            81 FireSupersonic
37 BeamBlaster      52 FallFar         67 PlayerDeath        82 CreateSonicCloud
38 BeamSonic        53 FallMedium      68 PlayerJump         83 SonicPreFire
39 BeamMgunMark     54 FallShort       69 PlayerSpawn        84 CTF_RetFlag
40 BeamBlasterMark  55 Step4           70 PlayerAttack       85 CTF_CapFlag
41 BreakableMark    56 Step8           71 PowerupRegenerate  86 PlayerGurp
42 BeamSonicMark    57 Step12          72 WeaponFire         87 PulserMark
43 TargetSpot       58 Step16          73 SupersonicExplode  88 LastEvent
44 BloodExplode     59 ItemPickup      74 FirePistol         89 (see below)
45 BloodMark        60 ItemRespawn     75 FireMachinegun
46 BloodFlow        61 JumpPad         76 FireShotgun
```

Selected dispatch semantics from `10008e40`:

| ID | Use of event parameter and related state |
|---|---|
| 53 | Fall speed = parameter × 10 |
| 59 | Item definition index for pickup sound and local selection |
| 62, 63 | Sound precache index; `lightstyle` supplies a playback argument |
| 64 | Health for remote pain sound selection |
| 65, 67 | Death animation argument for body or player |
| 69 | Entity number whose animation and effects are reset |
| 72 | Uses the actor's weapon for fire effects; 74–81 separately select recoil |
| 87 | Byte-normal lookup; uses `origin2` and event origin |
| 88, 89 | Blood-setting-dependent sprite and oil-mark branches respectively. Both occur as kinds in the sample. Despite `LastEvent` and the exported `NONE` label for 89, neither is a stream terminator. |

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
and 65 `CREATE_BODY_QUE`. The handlers pass the parameter to
`ClientStartPlayerDeathAnimation` and `ClientStartObjectDeathAnimation`
respectively. The matching parameters suggest a shared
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
An independent bit walk using the two DLL descriptor tables and mask
table reached every payload boundary and EOF with no pending fragment.
It found 73 models, 77 sounds, 9 effects, 5 variables and 47 baselines.
There were three full snapshots (`distance=0`, flags `0x14`) and 27,530
deltas (`distance=1`, flags `0x04`), each with one area byte. Selector
31 occurred 18,494 times; preset indices 13, 22 and 30 were absent.

Command counts after expanding fragments (hex opcodes, decimal counts;
the one-byte stop marker is excluded):

```text
01:3   04:54   06:1   07:1   08:19   09:228   0a:228   0b:15   0d:1
0f:19  10:89   11:47  13:3   16:4    18:19    19:2     1a:27533 1b:1
```

The other command layouts are static findings. This file does not
exercise long-distance deltas, all sound flag combinations, every game
mode or other engine versions. `14` and `15` share a top-center overlay
(`10045e50`, `10046fe0`, `10045ea0`); the former uses `scr_centertime`.
Preserve unknown field values when
round-tripping; several stat and persistent slots lack verified meanings.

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
