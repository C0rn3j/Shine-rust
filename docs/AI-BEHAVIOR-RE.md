# AI / Bot Behavior Reference (`ShineEng.dll`)

Reference specification of bot AI behavior verified against `Bin/ShineEng.dll` (SHA-256 `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`).

### Eraser Bot comparison

In the [developer retrospective](https://torick.ru/quake-3-po-russki-istoriya-hired-team-trial/),
Alexander Landa describes Eraser Bot as an early design reference, followed by
experiments with learning and a hybrid approach. The following comparisons
support that influence but do not establish direct source reuse.

- **Navigation.** [Pro-Eraser `bot_MoveAI`](https://github.com/Paril/quake2-source-archive/blob/6eb7a72cd2187dc0caef151f9af5e6f4b090dd8a/sources/pro-eraser/bot_ai.c#L1057)
  consumes `PathToEnt_Node`. Its [route tables](https://github.com/Paril/quake2-source-archive/blob/6eb7a72cd2187dc0caef151f9af5e6f4b090dd8a/sources/pro-eraser/g_local.h#L1119)
  store a next hop and distance per destination. Pro-Eraser omits `p_trail.c`;
  [Ultra's related implementation](https://github.com/Paril/quake2-source-archive/blob/6eb7a72cd2187dc0caef151f9af5e6f4b090dd8a/sources/ultra/p_trail.c#L486)
  illustrates the lookup. Its provenance relative to the original release is
  uncertain. Shine's `FindBotPathToTargetList` (`0x100dbe50`) expands up to
  ten neighbor layers and scores trajectory candidates before searching for a
  path. Both engines index nodes in XY, but Shine's
  [grid](../decomp/src/ShineEng/server_waypoints.cpp) (`0x10106f50`) uses
  map-relative 296-unit cells and a separate list for moving nodes.
- **Rocket avoidance.** [RocketInformDanger](https://github.com/Paril/quake2-source-archive/blob/6eb7a72cd2187dc0caef151f9af5e6f4b090dd8a/sources/pro-eraser/g_weapon.c#L620)
  projects a rocket 0.25 seconds ahead and sets one `avoid_ent`.
  [botJumpAvoidEnt](https://github.com/Paril/quake2-source-archive/blob/6eb7a72cd2187dc0caef151f9af5e6f4b090dd8a/sources/pro-eraser/bot_nav.c#L357)
  picks a lateral direction and probes for lava or slime. Shine evaluates
  multiple actions against a chain of threats (`0x100ab380`, §6).
- **Aim.** [Pro-Eraser's rocket launcher](https://github.com/Paril/quake2-source-archive/blob/6eb7a72cd2187dc0caef151f9af5e6f4b090dd8a/sources/pro-eraser/bot_wpns.c#L832)
  clamps positive target Z velocity to zero when leading a shot. The source
  marks the change from 650 to 1000 units/s as a Pro-Eraser modification.
  Shine's predictor (`0x100af1b0`, §5) models gravity and moving ground.

## 1. Key `CIdealWorld` Control Fields

At spawn, [BotChooseRandomUnusedName](../decomp/src/ShineEng/bot_physics.cpp)
(`10067780`) selects from the first five [names](../decomp/src/ShineEng/bot_names.cpp).
It retries a duplicate up to four times, skipping the bot itself. A null
pointer ends the list before the next 14 names.

The [world constructor](../decomp/src/ShineEng/ideal_lifetime.cpp)
(`0x100c9f20`) starts the string table at index 1 with a null entry at
index 0. Both 256-entry hash tables use 511 as their empty marker. The
constructor initializes a local 32-record event heap and 64 event-list
heads. The destructor (`0x100ca3a0`) closes the logs, deletes live objects
and templates through virtual slot `+0x50`, releases the global event
channel if assigned, then deletes the string pages. The two exception
cleanup tables each cover the base object and twelve member destructors.

[`FindIdealObjectInHashBucket`](../decomp/src/ShineEng/ideal_factory.cpp)
(`100e2340`) sums the four key bytes, type and mode modulo 256. A direct
cache hit requires a name. On a miss, types 1–10 follow the type list;
other types scan the object array. Both paths skip deleted objects.
Only types 3, 5 and 8 can populate the cache, and option bit 0 prevents it.

Verified layout on `/ghidra-mcp/CIdealWorld` (size `10892` bytes):

| Offset | Field | Type | Meaning |
| --- | --- | --- | --- |
| `+0x4c8` (`1224`) | `nUsed_event_slots` | `short` | Active event-slot count; checked against `0x3e` in `AllocateIdealEventSlot` |
| `+0x550` (`1360`) | `nTrace_log_entry_count` | `int` | Trace-log entry counter printed/incremented by `WriteIdealTraceLogTimestamp` |
| `+0x556` | `nLastThinkPass` | `short` | Inclusive pass limit |
| `+0x56c` | `dwMotion_flags` | `EBotMotionFlags` | `BOT_AIRBORNE` (`8`) influences recovery and item scoring |
| `+0x57c` (`1404`) | `nOp_trace_count` | `int` | `TArray` count for `pOp_trace_buffer` (stride `0x14c`) |
| `+0x580` (`1408`) | `nOp_trace_capacity` | `int` | `TArray` capacity for `pOp_trace_buffer` |
| `+0x588` | `bot_input` | `CBotInputController` | Persistent button states and command generation |
| `+0xe8c` | `nav_path` | `CNavPathState` | Direct target or descriptor list; `nCursor` and `nCount` at world `+0x13b4` and `+0x13b6` |
| `+0x13bc` (`5052`) | `aAim_target` | `float[3]` | World-space aim target position `[x, y, z]` |
| `+0x13f4` | `dwAction_buttons` | `EBotCommandFlags` | Forced actions, including `BOT_ATTACK` (`0x1000`) |
| `+0x13f8` | `dwAllowed_buttons` | `EBotCommandFlags` | Mask applied to computed input before forced actions |
| `+0x1404` | `dwFlags` | `EBotControlFlags` | Movement and aim modes; `BOT_AIM_AT_TARGET` (`0x8000`) selects `aAim_target` |
| `+0x1408` | `flAttack_dot_threshold` | `float` | The computed attack bit requires `dot(enemyDir, aim) > attackDotThreshold` (`0x100d0a0a`). Forced actions bypass this test. |
| `+0x1a10` (`6672`) | `sEvent_slot_list_head` | `ShineIntrusiveLink` | Intrusive event-slot list sorted by expire time in `AllocateIdealEventSlot` |
| `+0x1a5c` / `+0x1a60` | `nFree_slot_indices_count` / `_capacity` | `int` | `TArray` metadata for `pFree_slot_indices` (stride 2, init `0x200`) |
| `+0x1a6c` / `+0x1a70` | `nObject_pool_array_count` / `_capacity` | `int` | `TArray` metadata for `ppObject_pool` (stride 4, init `0x200`) |
| `+0x1a78` / `+0x1a7c` | `nObject_pool_flags_count` / `_capacity` | `int` | `TArray` metadata for `pObject_pool_flags` (stride 2, init `0x200`) |
| `+0x1a88` / `+0x1a8c` | `nSecondary_pool_array_count` / `_capacity` | `int` | `TArray` metadata for `ppSecondary_pool` (stride 4, init `0x200`) |
| `+0x1a98` / `+0x1a9c` | `nSecondary_pool_flags_count` / `_capacity` | `int` | `TArray` metadata for `pSecondary_pool_flags` (stride `0x44`, init `0x50`) |
| `+0x1aa4` / `+0x1aa8` | `nSecondary_pool_aux_count` / `_capacity` | `int` | `TArray` metadata for `pSecondary_pool_aux` (stride 1, init `0x50`) |
| `+0x1c64` | `visible_waypoints` | `CVisibleWaypointsCache` | Up to 256 nodes and their hop counts |

### AI Registration & Dump Globals

The [world dump](../decomp/src/ShineEng/ideal_world_dump.cpp) (`0x100d7b30`)
writes `<netName><uniqueId>.aidump`. It traverses both subscription tables,
counts occupied cache slots and reports queued events. The headings mix
English and Windows-1251 Russian. The two flag labels `FL_JUMPRELEASED`
and `FL_ONLADDER` both test `0x100000`.

The [objective dump](../decomp/src/ShineEng/ideal_debug.cpp) (`0x100ea540`)
walks the recorded instruction count, then checks exactly four rule
slots and four circumstance slots regardless of the counts it prints.
The instruction and rule listings show up to six types each and stop
each subtype list at `255` or 16 entries.

The [chat event handler](../decomp/src/ShineEng/ai_chat.cpp) (`0x100c42a0`)
limits successful messages to three per five-second window, timed in tenths
of a second from the first message. Event 6 selects a code based on the
victim, source and team relationship. `C_BotSay` supplies the text and
optional sound. The formatter (`0x100c4090`) substitutes `%ACT` for the
target, `%OWN` for the source, `%BOT` for the speaker and `%LEV` for the
world message. It preserves unknown percent sequences.

- **AI callback registry (`0x10149ba0`):** Registers **170** script callbacks (**163 unique** `AICallback_*` functions across `CTF_*`, `DOM_*`, `ASS_*`, `C_*`, `GL_*`, `RL_*`, `OTHER_*`, `S_*`). Shared stub `0x100041f0` (`SPI_jnmInit`) is reused for 6 callbacks (`GL_Deviation_Check`, `RL_Deviation_Check`, `Debug_Proc`, `C_BotSay`, `S_FindItem`, `S_CheckCombat`).
- **Entity factory registration (`0x1014a030`):** `ECX` points to the individual `ShineEntityFactory`. The registry argument selects `0x1033ccf8` for 101 server factories and `0x10342878` for 5 extended-data factories. The 106 creators use 28 allocation sizes (`0x284` `EnemyPredict` .. `0x487c` `BotSay`).
- **Team / rule object registry:** `g_idealObjectRegistry` (`0x10342878`, `ShineDualIndexRegistry`) holds `CTF_TeamInfo`, `DOM_TeamInfo`, and `ASS_TeamInfo`.

The [registry implementation](../decomp/src/ShineEng/registry.cpp) hashes
names by summing bytes with bit 5 cleared, taking the low byte, then uses
`_stricmp` within the bucket. `RegistryFindNameAndShortTag` (`10149a20`)
matches the object tag or accepts `-1` on either side. It ignores the
procedure tag. `RegistryInsertNameAndShortTag` (`10149ab0`) rejects only
an equal name and equal object tag; `-1` has no special treatment there.
Factory registration (`10149e10`) checks both numeric fields along with
the name and also indexes by the pair for `RegistryCreateByNumericPair`.
- **`CIdealXData_*_TeamInfo` layout note:** `CIdealXData_ASS_TeamInfo` and `CIdealXData_CTF_TeamInfo` (`692` / `0x2b4` bytes each) store `char * pszTeam_name` at `+0x68` (`104`), printed with `%s` right before `nCommander_num` at `+0x70`.
- **AI dump/load `FILE *` globals:** `g_pFileIdealAssTeamInfo` (`0x103438fc`) / `In` (`0x10343900`), `g_pFileIdealBotSay` (`0x1034395c`) / `In` (`0x10343960`), `g_pFileIdealCtfTeamInfo` (`0x103439bc`), `g_pFileIdealEnemyPredict` (`0x10343a6c`) / `In` (`0x10343a70`), `g_pFileWorldEventHeap` (`0x10348404`), `g_pFileWorldEventHeapMap` (`0x1034840c`).
- **Debug source-line trackers:** `g_nAiCtfMainThinkLine` (`0x10341a2c`), `g_nAiAssMainThinkLine` (`0x10341d88`), `g_nAiOtherDeviationThinkLine` (`0x10341fc0`), `g_nAiRLauncherFireCheck3Line` (`0x103421d8`).

### Script loading (static analysis)

The [world-spawn callback](../decomp/src/ShineEng/ideal_callbacks.cpp)
(`0x100ed090`, vtable offset `+0x78`) applies the bot name and positive
channel capacity. It fills an empty player model path by lowercasing the
script value and adding `players/` and `.smd` when absent. Both tests
are substring searches. The callback ignores the skin field. It loads
an include only when neither object pool contains a live type-9 object.

[Session initialization and script loading](../decomp/src/ShineEng/ideal_script.cpp)
allocate separate arrays for 512 objects, 512 templates and 80 operations.
`0x100caac0` appends `.map` to the supplied name or the world's `aiFile`.
If the file is absent or empty, it tries `baster.map` once. The first call
to `0x100cac70` accepts templates that pass the bot skill filter. After
removing duplicate templates, the second pass constructs instances, applies
their template defaults and links them into type buckets. Both passes skip
the `origin` field. Instances ignore `skill`.

### Ideal object caches (static analysis)

The [cache templates](../decomp/src/ShineEng/ideal_cache_impl.h) cover 4, 8,
12, 16, 24, 32, 41, 48 and 56 slots. Lookup (`0x100f0720` for 12 slots)
adds the four key bytes, type and mode modulo 256, then uses a capacity-specific
table to select a chain. A zero key skips the key comparison within that chain.
An entry holds a world table index and a saved object ID. A missing object,
an ID mismatch or the deletion flag causes lookup to unlink the entry via
`UnlinkPackedBucketEntry` (`0x100f4a20`). Direct indexed reads return null
for those cases and leave the links alone.

The fifth vtable slot (`0x100f0810` for 12 slots) inserts at a rotating
cursor: it unlinks the old occupant, prepends the new entry to its chain,
then advances the cursor. The first slot (`0x100f0ec0`) replaces an explicit
index without advancing it. The smaller caches pack the chain numbers into
bitfields; the three largest use a byte per slot. The diagnostic dump counts
missing and invalid objects separately.

[`LookupIdealObjectInBucket`](../decomp/src/ShineEng/ideal_lookup.cpp)
(`0x100edf50`) sums name bytes with bit `0x20` cleared, modulo 256. With
caching enabled it checks the caller's cache first. A successful world
lookup creates a missing cache, sets its context to the caller and inserts
the result. Selectors 0–8 choose the capacities above in order; an unknown
selector uses 32. `BuildIdealOperationType5Chain` (`0x100ee4a0`) follows
the first match with repeated searches starting after the previous hit.

`UpdateIdealObjectCachedScore` (`0x100e7a30`) returns immediately if the
timestamp equals server time, even before validating the attached entity.
On a later tick it clears a stale key, then tests the requested pause,
position, view-angle and attached-position thresholds. Each angle delta
gets at most one ±360° correction. After calculation it saves the new
positions, angles and time before releasing the call guard.

### Operations and extended data (static analysis)

The [objective](../decomp/src/ShineEng/ideal_classes.h) stores a waypoint
node at `+0x90` and four entity pointers: carrier (`+0x94`), enemy (`+0x98`),
defended entity (`+0x9c`) and item (`+0xa0`). The item and enemy validators
(`0x100eaff0`, `0x100eb050`) require server bucket membership and an entity
number other than −1. Only the enemy validator also requires player state.

Two [world caches](../decomp/src/ShineEng/ideal_object.h) serve separate purposes:

- `+0x08`, 28 bytes: standing checks (`0x100de1c0`). A lookup at the same
  server time scans all four slots, including old results. The fifth and
  later writes reuse slot 3. Save files store the time and count followed
  by four node-number/result pairs.
- `+0x1c64`, `0x50c` bytes: visible waypoints (`0x100e2610`). A changed
  origin triggers a breadth-first search of up to 256 nodes and 32 hops
  if the new origin exists. With the same origin, the world restores the
  cached hop counts and stamps the nodes with the new search generation.
  The word at `+0x1c68` is cleared on initialization; its purpose is unknown.

The [walk target callback](../decomp/src/ShineEng/ai_walk_targets.cpp)
marks the starting cluster and its neighbors with the search generation
at cluster offset `+0x68` (`0x100bb702`, `0x100bb720`). The candidate test
at `0x100bb779` reads the same word.

The [object kind](../decomp/src/ShineEng/ideal_object.h) is a four-bit
index into both the live and template lists. `GetIdealObjectTypeName`
(`0x100e1220`) names IDs 1–10. The [factory](../decomp/src/ShineEng/ideal_factory.cpp)
(`0x100cb030`) allocates Instruction, Sentence, Objective, Rule and
Circumstance for 1–5, Procedure for 8 and WorldSpawn for 9. Trick (6),
Schedule (7) and Interrupt (10) have names but no allocation case.
The signed `objectType` script category and the operation's six-bit
`type` use separate numbering.

The [operation pool](../decomp/src/ShineEng/ideal_operations.cpp) has 80
slots of 68 bytes, each starting with a 64-byte operation. `0x100cd1f0`
increments the used count before testing `>= 80`, so a freshly reset pool
returns only 79 successful indices. `0x100cd6b0` restores the free indices
in ascending order and resets the pending list.

The [selection policy names](../decomp/src/ShineEng/ideal_operation_types.h)
describe behavior at `0x100cdc70`. Sentence flag 1 permits negative scores
in the initial filter; flag 2 requires the best score in the script
category. Equal scores retain the earlier candidate.

| Policy | Effect |
|---|---|
| 1 | Inactivation propagates to children. The original loop repeatedly reads the first link. |
| 2 | Compare the operation and its active children. Reactivate the winner only for a nonnegative score. |
| 3 | Direct operation; skips the group winner pass. |
| 5 | Like 2, but permits negative scores in both the initial filter and winner pass. |

The [evaluation loop](../decomp/src/ShineEng/ideal_frame.cpp) passes a
slot to `CIdealRule::Evaluate` (`0x100ebc50`), which stores its address at
rule offset `+0x74` before invoking the evaluation procedure. The selected
sentence receives its operation at `+0x6c`. Both refer to the pool.
The last word of the slot (`+0x40`) points to optional
[rule history](../decomp/src/ShineEng/ideal_trace.h). `0x100e3580`
allocates up to 1,024 entries at a stride of 20 bytes. The log reads
rule and parent names, a next pointer, then the scores before and after
the rule ran.

The [extended-data classes](../decomp/src/ShineEng/ideal_xdata.cpp) share
the base factory argument at `+0x68`. The Assault and CTF handlers select
one of 24 soldier records by sender; Domination selects by target. BotSay
tests a fallback `fopen` result but continues using the original stream.
The first prediction interval reads a previous timestamp before assigning
it. Static comparison cannot establish that timestamp's runtime value.

### Ideal object save records (static analysis)

[CIdealObject](../decomp/src/ShineEng/ideal_object.h) occupies `0x6c` bytes
before derived fields. Its [field tables](../decomp/src/ShineEng/ideal_fields.cpp)
serve two different parsers. Script loading (`0x100ed800`) temporarily stores
parameters in the parent, chain and next-think slots, packs the parameters
into bitfields, then clears those slots. Save loading uses descriptor base
3 for the shared `0x126c`-byte buffer at `0x10347080`.

The save writer (`0x100f0080`) expands flags and copies indexed floats,
named floats and storage into this buffer. On load (`0x100f0350`), the
indexed-float loop advances through the saved array without copying values
into the new allocation. Named entries are prepended in ascending saved
order. A later pass (`0x100f0260`) resolves integer references to server
entities, AI objects and waypoints. Extended data uses a separate
`<index>.xfile` (`0x100eff40`, `0x100f0010`).

The [typed field reader and writer](../decomp/src/ShineEng/serialization/ideal_fields.cpp)
at `0x100ed980` and `0x100efc30` handle the AI-specific cases. Reads retain
numeric references for the later resolution pass. Writes trim trailing empty
slots but preserve interior gaps with `-1` for object IDs and `NULL` for
string indices. The reader scans lists to end of input even when the
descriptor specifies a smaller count.

### Objective setup and event dispatch (static analysis)

[Objective setup](../decomp/src/ShineEng/ideal_callbacks.cpp) at `0x100e98e0`
creates up to six instructions, four rules and four circumstances. A named
circumstance can reuse an existing object. Each instruction can attach
four sentences (`0x100e8e70`). The counts record the last occupied index
plus one, so individual slots can still be empty.

[Instructions and rules](../decomp/src/ShineEng/ideal_events.cpp) both
have six subscription lists with 16 subtype bytes per list. Rules cap the
scan at 16; instructions rely on a `0xff` terminator. The
[bucket tables](../decomp/src/ShineEng/ideal_subscriptions.cpp) group
equal keys in a second circular list. Removing a representative promotes
another entry before unlinking it.

At `0x100e8bb0` the instruction calls its parent objective first, then
queues operations for its named sentences. The queueing code at
`0x100ec780` checks that the target still matches the server entity slot
and type. A five-bit call counter defers object deletion across callbacks.
`0x100edce0` unlinks the think node before checking its deadline. It
reinserts future work, clears a due deadline before calling the procedure,
and queues the object again if the callback scheduled another think.

The [world's event list](../decomp/src/ShineEng/ideal_world.cpp) reserves
slot zero. With 63 slots in use, `AllocateIdealEventSlot` rejects an event
whose perception score is below the tail's score. Otherwise it removes the tail
and reuses its index. This fixed list is separate from the variable-sized
[event heap](SAVEGAME-RE.md).

`ProcessIdealWorldEventsAndPerception` (`0x100cc9c0`) scans local events
first. Shared events also pass a range test scaled by the fourth skill
digit and a random test outside the inner radius. Each accepted event
precedes existing entries of equal score. The dispatch pass at `0x100ccdf0`
(`mfTreatEvents`) walks the slot array, marks the world's channel bit before
looking for subscribers, validates entity references and invokes the first
instruction before visiting the other subscribers. The loop protects the
next subscriber before releasing the current one and stops after 256 visits.

The action step at `0x100ea320` constructs an event of type 27 and subtype
zero. The callback receives the command and a borrowed buffer. The caller
clears the buffer pointer before the event destructor runs. The objective's
target checks (`0x100eaff0`, `0x100eb050`) first look up the pointer in the
server's hash buckets before reading its entity number. The enemy check
also requires a player state.

### Frame and objective lifetime (static analysis)

[`AIFindOrCreateObjective`](../decomp/src/ShineEng/ideal_frame.cpp)
(`100d2410`) reuses a case-insensitive name match in bucket 3. Mode 1
replaces the main objective on equal or higher signed priority. With no
parent, it assigns `mainObjective` before saving `prevMainGoal`, so that
link points back to the new objective. Mode 2 always replaces the main
objective and, with no parent, saves the previous one first. In either
mode a supplied parent goes into `prevGoal` and clears `prevMainGoal`
when the objective takes over.

[ThinkIdealWorldFrame](../decomp/src/ShineEng/ideal_think.cpp) (`0x100cd300`)
resets inputs and processes perception once per frame. Each pass resets the
operation pool, runs the main objective's autorun callback when present,
and handles navigation within the pass budget. A frame procedure that changes
the main objective can cause another procedure to run in the same pass.
After navigation, the frame checks objective completion, rebuilds priorities
and visits think buckets 0, 2, 3, 4 and 5, with extended data updates and
sentence execution interleaved. An unchanged objective allows an early exit
once the navigation budget has been consumed.

The [completion check](../decomp/src/ShineEng/ideal_frame.cpp) (`0x100ead00`)
passes a nonzero result to a live parent objective before marking the child
for deletion. Removing the main objective (`0x100d1b60`) invalidates the path
and tries links at `+0xac`, `+0xa8`, `+0xa4`, then bucket neighbors. A
sentence (`0x100ec880`) passes its operation's event to the procedure and
clears the operation pointer on return.

[Named procedures](../decomp/src/ShineEng/ideal_world.cpp) (`0x100d2730`)
reuse a type-8 object with a zero key and a signed sharing count below 250.
Reuse increments the count and retains the original parent. A newly allocated
procedure searches the registry, then the built-in cache and table. The
last scan recomputes name hashes. A failed lookup logs the name and destroys
the new object.

### Bot input (static analysis)

[ThinkBotObject](../decomp/src/ShineEng/bot_object.cpp) (`100f6850`) runs
the ideal world when an AI script is present. It always processes damage
and physics and schedules the next think for server time plus 0.1 seconds.
The movement callback temporarily installs the bot's hull overrides while
processing its command, then clears both overrides.

[BuildBotUserCmd](../decomp/src/ShineEng/bot_input.cpp) (`100f7d50`)
redirects turn buttons to lateral movement while strafing and uses
forward/back for pitch while mouse-look is held. It applies `cl_movespeedkey`
when the speed button is **released**, clamps all three movement axes to
signed bytes, and consumes the press edges for attack and jump.

The [bot command masks](../decomp/src/ShineEng/bot_commands.h) feed
`UpdateBotCommandButtonStates` (`0x100f7860`). Movement bits update the
same button slots as client input. The medipack bit triggers healing
directly. The controller checks each requested weapon in slot order
from pistol through Elektra (0–7). The AI can also set `0x800000` for
Supersonic (8); this dispatcher has no corresponding selection call.

### Movement call order (static analysis)

The [path controls](../decomp/src/ShineEng/ideal_path_controls.h) set
`LookAhead` and `FollowPath` separately. `Walk_Check` (`0x100bb420`),
`TakeItem_Check` (`0x100b7520`) and `DOM_CHECK_POINT_Check` (`0x10099cc0`)
also set bit 13, printed as `bLookAtTarget` by the
[world dump](../decomp/src/ShineEng/ideal_world_dump.cpp) (`0x100d7b30`).
The aim routine tests a separate bit, `AimPoint` (`0x8000`), before
using the explicit aim position.

[Descent prediction](../decomp/src/ShineEng/ideal_descent.cpp) (`0x100da9b0`)
adds time to the apex and time falling to the requested height, then projects
horizontal velocity over that interval. The arrival check (`0x100dcaa0`)
skips `MOVE_TO_NONE` and `MOVE_TO_TARG_POI`. It tests waypoint and actor
targets within 50 units of a point 18 units above the bot origin. For an
item it discounts up to 30 units of vertical separation before testing a
16-unit radius. With no main objective it goes straight to braking.

The [bot radius checks](../decomp/src/ShineEng/bot_ranges.h) test each
axis before summing squared distances. The arrival check (`0x100dcaa0`)
sums Z, Y, X for waypoint and actor targets. The moving-platform origin
check in `StepBotNavigationPath` (`0x100d2a20`) sums X, Y, Z. Both reject
distances above the limit. [Waypoint searches](../decomp/src/ShineEng/waypoint_ranges.h)
use a final `<=` test, including the XY check for waypoint links.

[Waypoint environment points](../decomp/src/ShineEng/waypoint_targets.h)
on moving objects use `origin - cargoOrigin + envPoints[index]` on each
axis. Static nodes use the stored point directly. In the environment-point
branch, [GetTargetDescriptorPosition](../decomp/src/ShineEng/bot_path.cpp)
(`0x100f6ac0`) then lowers Z by 30 and subtracts `0.25 * ladderDir`.
The [link search](../decomp/src/ShineEng/waypoint_build.cpp) (`0x10105070`)
checks candidate pairs in XY before computing the destination height on
the uncached path.

[Waypoint recovery](../decomp/src/ShineEng/ideal_bot_steering.cpp) (`0x100dff60`)
probes 30 units above the origin. If the bot has moved off its current
segment, it searches the saved path backward for a reached target. Failing
that, it stamps path nodes with their indices and tries to rejoin at the
highest-index adjacent node. An index of zero cannot serve as a rejoin
point: the code needs the preceding slot for the bot's current node.

The [jump clearance test](../decomp/src/ShineEng/ideal_jump.cpp) (`0x100e0be0`)
has a special exit when the simulation reaches the level floor before the
apex. After a successful direct trace, `0x100e0e46` leaves the low byte of
the x87 status word in `AL`. The C++ deliberately falls through on that
path, producing VC6 warning C4715.

1. `CSVPIdealBotObject::ThinkBotObject` (`0x100f6850`) checks `pszAiFile` and calls `ThinkIdealWorldFrame` (`0x100cd300`) on the embedded world at bot `+0x524`. The next think is scheduled 0.1 seconds later. The frame clears 32 marked-node slots and budgets `nLastThinkPass / 3 + 1` navigation passes for nonnegative limits.
2. `StepBotNavigationPath` (`0x100d2a20`) consumes the current path. When it needs rebuilding, `UpdateBotIdealNavigationAndCombat` (`0x100cb570`) reads the low byte of objective `+0x78` as `EMoveToType`. Check direct travel first, then compare routed alternatives. `PrepareBotPathTransitions` (`0x100d7740`) edits descriptors in place and returns zero even when it changes the path.
3. For graph search, start at `SearchWaypointPathRecursive` (`0x100d1f10`) and `SearchReachableWaypointGraph` (`0x1010d5e0`). The latter stamps targets and visited nodes with successive generations and alternates two 300-entry frontiers. Keep the separate marked generation at node `+4` distinct. `g_sBotWaypointGraph.aTrajectory` holds 256 samples of 80 bytes each, with up to ten candidate pointers per sample.
4. World virtual slot `+0x5c` calls `UpdateBotMovementAndAimControls` (`0x100ce580`). Combine `(computedButtons & dwAllowed_buttons) | dwAction_buttons`, update button edges at `0x100f7860`, then build the 16-byte `CUserCmd` at bot `+0x514` via `BuildBotUserCmd` (`0x100f7d50`). The command time is a float in seconds.
5. Bot virtual slot `+0xac` forwards through `+0xc0` to `ProcessBotClientMoveCommand` (`0x100f67e0`). It skips `MOVETYPE_NONE`. During `ServerProcessClientMoveCommand` (`0x1004d940`), `SetPlayerMovementBounds` (`0x101221a0`) consumes temporary hull overrides. The caller clears both globals after processing.

### Walk waypoint selection (static analysis)

[`AICallback_Walk_GetTargetsFild`](../decomp/src/ShineEng/ai_walk_targets.cpp)
(`0x100bb610`) starts with the visible waypoints. With fewer than ten, it
tries up to 20 random clusters, excluding the current cluster, its neighbors
and clusters without neighbors. After 20 misses it still uses the last
sample if non-null. A valid sampled point seeds a 512-node, 18-hop search.

The callback penalizes recent clusters by 500, keeps the four highest scores
and randomly selects from the leading entries above half the top score,
always allowing the first. It shifts up to eight cluster history slots
backwards and writes the selected cluster to slot zero even when the history
length is zero. The native counterpart is
[`patrol.rs`](../src/frontend/map_view/sim_bots/patrol.rs); its default path
searches for an eligible cluster after 20 misses.

## 2. Weapon Selection & Combat Sub-Objectives (`SelectBotFightingWeapon`, `0x100bbd70`)

The [combat callbacks](../decomp/src/ShineEng/ai_combat.cpp) pass the same
weapon evaluator to the selector from both the event and think paths for
each bot: `0x10082c40` for Lr300, `0x100886f0` for Ron and `0x1008dd40`
for Gregor. [Baster and Mario](../decomp/src/ShineEng/ai_decisions.cpp)
use `0x10075d60` and `0x1007c870` respectively. Each evaluator can return
a weapon and score separately for dueling, pursuit and evasion.

All five [look up the enemy's position](../decomp/src/ShineEng/bot_combat_selection.h)
using the enemy's current origin when visible. Otherwise
they start with the last sighting and let `C_EnemyPredict` override it when
extended prediction data is available. If neither source supplies a point,
the original code leaves the position uninitialized. The normalized vector
points from that position back to the bot, so a positive vertical component
means the bot is higher. When the two positions coincide, Mario replaces
the zero vector with `(0, 0, 256)` before calculating range and direction.

Each mode starts with the pistol and the same baseline rating. Weapon
comparisons use the mode biases, and the score outputs return those biases
even when a different weapon wins. The winning ratings stay local to the
evaluator. Baster and Mario replace a weapon only on a strictly higher
rating, so ties favor the earlier candidate. Neither considers Supersonic
for pursuit.

Mario schedules the next check 0.3 seconds ahead. The other four
controllers use 0.5 seconds.
They skip target selection when the main objective is a child or
grandchild of the controller. Otherwise they score nearby enemies using
the following constants:

| Bot | Penalty at health ≤ 0 | Weight at health 1–25 | Proximity radius | Skill weight |
|---|---:|---:|---:|---:|
| Baster | 200 | 8 | 400 | 19 |
| Mario | 300 | 12 | 400 | 29 |
| Lr300 | 200 | 8 | 400 | 17 |
| Ron | 250 | 18 | 300 | 25 |
| Gregor | 250 | 18 | 300 | 12 |

For positive estimated health up to 25, the bonus is `(30 - health) * weight`.
Visible living enemies get 100 extra points. Inside the proximity radius
they also get `400 - distance² / radius`, with Gregor multiplying the
distance term by 1.3. Baster and Mario compute the distance term as
`(z² + y² + x²) * 0.0025`. The skill adjustment is `skill * weight - 100`;
the controller subtracts it for entity type 41 and adds it for other types.

At combat start, Baster, Lr300, Ron and Gregor stop offering modes if
one allocation fails. Mario continues with the remaining offers. During
target selection or child completion, all five continue to the next mode.
A score of `-1000` or a missing sentence skips that mode in both paths.

[Baster and Mario](../decomp/src/ShineEng/ai_decisions.cpp) end combat
when the last sighting is more than 30 seconds old. Mario can still request
fire after losing sight of the enemy if less than `skill * 0.2` seconds
have passed. When choosing a new mode, Mario adds 5 points per second
since the timestamp in slot 2 to pursuit, capped at 200 extra points.

All five profiles [offer duel, pursuit and evasion](../decomp/src/ShineEng/bot_fighting_modes.h)
in that order. On initial target selection, only Mario checks that the
operation group was allocated before inserting it. Baster and Gregor
validate the enemy after insertion and before offering the first mode.
On child completion, all five check the group allocation. If the enemy
state is valid but reports no sighting, they suppress duel and evasion.

The [internal events](../decomp/src/ShineEng/ideal_internal_events.h)
for movement, incoming attacks, visible enemies and nearby enemies can
bring a combat check forward if it is more than 0.1 seconds away.
All five profiles also reschedule a check that is more than one
second overdue. The [generic controller](../decomp/src/ShineEng/ai_weapon_helpers.cpp)
omits that overdue check. All six reselect a weapon on the bot's own
`ItemTake` event. Mario compares the source directly with the owner,
so two null pointers also pass. The other controllers require a non-null source.

[`AICallback_EE_Main_Think`](../decomp/src/ShineEng/ideal_ee.cpp)
(`0x100a1c00`) disables combat objectives when `sv_GameType` matches
`sex` case-insensitively and `Developer` is within 0.0001 of π. It grants
weapons and ammo and picks the controller by player model. The fallback
restores `OB_Fighting_Control`. In either branch, the callback schedules
a newly created objective 0.05 seconds ahead.

`EE_WOMAN_Go_GetTargetsFild` (`0x100a2870`) keeps the destination if
the bot is already on that waypoint. Otherwise it skips isolated nodes,
type-7 points of interest and nodes with a trigger on themselves or a
neighbor. The score adds four per environment point, 800 for a clear
`coverOrDuel` field, half the height difference clamped to ±400, and
one fifth of each distance from the bot and the old destination, capped
at 500 apiece. The first highest-scoring node wins.

The [enemy-state callback](../decomp/src/ShineEng/ideal_enemy_prediction.cpp)
(`0x100a4ba0`) records visible opponents' positions and velocities. When
more than 4.5 seconds have elapsed it shifts the position history and
looks up a waypoint 30 units above the last observed position. The low
word of slot 14 holds the environment byte; the high word holds the
previous visibility state. The wrappers at `100e85b0` and `100e85d0`
pass a full stack word to `100efbb0`, which stores the low 16 bits. Both
wrappers return true in AL regardless of the storage outcome.

[Event kinds and subtypes](../decomp/src/ShineEng/ideal_event_types.h)
follow the [diagnostic names](../decomp/src/ShineEng/ideal_event_names.cpp)
at `100f83f0`. [Weapon fire](../decomp/src/ShineEng/weapon_projectiles.cpp)
uses subtypes 7 for Supersonic and 8 for Elektra. Their [inventory indices](../decomp/src/ShineEng/item_defs.cpp)
are 8 and 7 respectively. Enemy tracking converts these fire subtypes to
ownership bits `0x100` and `0x80`.

The [enemy ammo layout](../decomp/src/ShineEng/enemy_ammo.h) follows
pickup tracking. Slot 2 holds shells and bullets, slot 3 holds cells in
the low word, slot 4 holds grenades and slugs, and slot 5 holds Elektra
ammo and rockets (low word first). Supersonic fire subtracts the configured
shot size from the **slug** estimate. Elektra fire subtracts one from the
**rocket** estimate. Both clamp at zero. Enemy threat scoring also reads
the rocket word for both rockets and Elektra.

[`S_UpdateItem`](../decomp/src/ShineEng/ai_item_scoring.cpp) (`100c48a0`)
accepts a recorded target type of 55 or a live entity type of 56.
For item actions (event 29), `Born` and `Drop` set slot 1 to the current
time. `Take` records the current time in slot 0 and the item's next think
time in slot 1. `Dead` destroys the item state. `Land` and `Reserved`
have no case in this callback.

[`S_UpdateEnemy`](../decomp/src/ShineEng/ai_enemy_and_detour.cpp)
(`100c4c40`) tracks health, ammo and position from events. For pickups
(event 29) it looks up the enemy by the event source and the item by the
target. The weapon pickup path ORs the weapon bit into the float bits of
the latest health or event-time sample. It uses the linked ammo definition
to select a storage word, then reads the amount and cap from the weapon.
Both fields are zero in the [weapon definitions](../decomp/src/ShineEng/item_defs.cpp),
so this can reset a positive ammo estimate to zero. A direct ammo pickup
uses the ammo definition for all three values. Unknown ammo types reuse
a stack slot without assigning an index. The initial event filter excludes case
32, so the final switch cannot reach its deletion arm.

The [path descriptor flags](../decomp/src/ShineEng/waypoint_targets.h)
apply to a single visit to a waypoint. [Obstacle detours](../decomp/src/ShineEng/ideal_bot_obstacle.cpp)
(`100e3760`) combine `SkipPolish` and `PruneTarget` (`0x18`) on the
inserted environment points. The extra explicit points add `BrakeOnArrival`
(`0x20`): [path stepping](../decomp/src/ShineEng/ideal_bot_step.cpp)
(`100d2a20`) tightens the current and previous XY checks from 16 to 10
units. On grounded arrival it normalizes velocity in place, then rescales
only if the old speed exceeds 100. [Pruning](../decomp/src/ShineEng/bot_path.cpp)
(`100f7570`) removes up to eleven flagged entries before the cursor.

[`SlimPolish_Check`](../decomp/src/ShineEng/ai_enemy_and_detour.cpp)
(`100c0710`) looks up to four descriptors ahead for `trigger_hurt` in
the first trigger slot. It checks for a safe neighbor common to the
preceding and following nodes, then inserts the following node itself
with a random environment index.

[`SlimPolish_Think`](../decomp/src/ShineEng/ai_item_scoring.cpp)
(`100c0a20`) requires both the waypoint's hurt bit and a `trigger_hurt`
in slot zero with positive `touchDebounceTime`. A hurt trigger in a later
slot can raise the graph cost without satisfying this check. The
[item and objective scoring checks](../decomp/src/ShineEng/waypoint_hazards.h)
also inspect slot zero. [Domination free walkers](../decomp/src/ShineEng/ideal_assault_callbacks.cpp)
(`100995b0`) use a strict `> 1` threshold for that field.

The [nearby-item callback](../decomp/src/ShineEng/ideal_enemy_prediction.cpp)
(`0x100a57d0`) keeps up to 24 candidates from the distance-sorted chain.
It skips invalid attachments, items more than 20 seconds from respawn
and entries whose last recorded point is within 64 units of the bot.

The [enemy route predictor](../decomp/src/ShineEng/ideal_enemy_route.cpp)
(`0x100adea0`) keeps its current route if the observation is no newer
than the first sample, or if the interpolated position is within 64 units
of the observation. It combines velocity and three position changes,
scaling vertical motion by a quarter before normalizing. Each step
favors unvisited neighbors and blends speed halfway toward 368. A teleport
(`0x48`) makes the step instantaneous. A jump pad (`0x46`) uses distance
divided by trigger speed, with a minimum of 0.1 seconds. The predictor
saves points 31 units below the waypoint after
strictly more than 0.6 seconds of travel since the previous sample.

`C_EnemyPredict_Think` (`0x100aeb20`) schedules its next update 0.1 seconds
ahead. With at least one predicted point, the first distance calculation
reads the three floats immediately preceding `points[0]` as a position.

The [rocket event handler](../decomp/src/ShineEng/ideal_evasion.cpp)
(`0x100abfd0`) removes nearby rocket records on event 3/1, using a radius
of 192 for a zero score and 64 otherwise. Event 22/5 looks for the
shooter's projectile within 240 units. When the shot lacks a current
score, the callback estimates velocity at 1,200 units per second; a missing
enemy record can leave its direction uninitialized.

- The [weapon selector](../decomp/src/ShineEng/ai_weapon_callbacks.cpp) returns `-2` for a missing evaluator or objective. A dead bot or another active fire or `OB_Fighting*` action on the list at world offset `0x1424` yields `-1`.
- `C_Nearst_Enemy` (`0x1017a81c`) supplies the enemy when its value is positive. Otherwise the selector uses the bot itself. The caller supplies an evaluator such as `EvaluateBotFightingWeaponScores` (`0x100b9760`) to fill three `(weapon_id, score)` pairs. Equal scores favor the second candidate, then the first, then the third. Weapons 1–8 set bits 16–23 respectively in the existing action mask.
- `ScoreWeaponRangeEffectiveness` (`0x100bf0a0`) has nine distance curves. Its switch, including the jump table, occupies 464 bytes up to `0x100bf270`. The [fighting evaluator](../decomp/src/ShineEng/ai_weapon_helpers.cpp) (`0x100b9760`) tests the rifle's duel score twice, with the close-range comparison in between.
- The [rocket launcher fire check](../decomp/src/ShineEng/ideal_rlauncher_fire_check_3.cpp)
  (`0x100b40c0`) predicts a visible enemy's movement and retries a blocked
  shot halfway back toward the enemy's position. It can lower the aim by
  30 units for splash damage. Firing requires an aim dot product above
  0.75. Below skill 9, the bot records the attempt in tenths of a second
  **before** checking that angle, so a failed aim check can still trigger
  the `(9 - skill) * 0.35` second cooldown.
- `AICallback_Fighting_GetTargetsFild` (`0x100b9580`) and `AICallback_Fighting_Check` (`0x100b8f20`) map those exact 3 tactical profile scores to the 3 combat sub-objectives:
  - Profile 1 (long / high ground) → `OB_FightingDuel` (`S_NewDuel`)
  - Profile 2 (close / healthy) → `OB_FightingPros` (`S_NewPros`)
  - Profile 3 (low-HP desperation) → `OB_FightingEvas` (`S_NewEvas`)
- [CheckOrRequestBotWeapon](../decomp/src/ShineEng/ideal_actor_callbacks.cpp) (`0x100af500`) requests a switch by OR-ing `1 << (15 + weapon_id)` into `CIdealWorld::dwAction_buttons`. The combat selector (`0x100bbd70`) leaves the mask unchanged for the pistol.
  - `0`: `0x8000` (Pistol)
  - `1..8`: `0x10000` .. `0x800000` (`Machinegun`, `Shotgun`, `Grenade Launcher`, `Rifle`, `Rocket Launcher`, `Hyperblaster`, `Elektra`, `Supersonic`)

### Weapon Scoring Profiles (`EvaluateBotFightingWeaponScores`, `0x100b9760`)

Bots evaluate all owned weapons with ammo simultaneously across 3 tactical profiles:
1. **Long / high-ground profile** (`out1`): favored when `dist > 512` or `dz / dist > 0` (`+10` at `>0`, `>0.5`, `>0.7`; favors Rifle `4`, Supersonic `8`, Rocket `5`).
2. **Close / healthy profile** (`out2`): favored when `dist < 512` and `health > 50` (base = `health`; favors Shotgun `2`, Machinegun `1`, Hyperblaster `6`).
3. **Low-health desperation profile** (`out3`): favored when `health <= 50` or `health < 20` (favors Grenade `3`, Rocket `5`, Supersonic `8`).

**Original quirk**: In the Elektra scoring block (`weapon_bits & 0x80`, ammo at `+0x1f0`), all three winner assignments write weapon ID `6` (Hyperblaster) instead of `7` (Elektra).

## 3. Shared Fire Preconditions (`CheckBotWeaponFireConditions`, `0x100af3b0`)

Called by all 9 AI weapon fire callbacks:
1. Target enemy exists (`param_1[1].pTemplate_obj != NULL`) → else `"NO_ENEMY"` (status `6`).
2. Ammo count `>= 1` → else `"FIGHTING_END_NOT_AMMO"` (status `4`).
3. Objective is not `pWorld->pMain_objective` → else `"IS_MAIN"` (status `6`).
4. `C_EnemyState` exists and `nKey_id != 0` → else `"FIGHTING_END_ENEMY_REMOVED"` (status `13`).
5. Enemy alive (`C_EnemyState[6] >= 1.0`) → else `"FIGHTING_END_ENEMY_DIE"` (status `1`).
6. Not same team in team modes (`gameType > 2 && enemy.team == bot.team`) → else `"FIGHTING_END_ENEMY_IS_NOT_ENEMY"` (status `-1`).
7. No other active `OB_*_Fire` action (`IsWeaponFireActionName`, `0x100af0c0`) → else `"OTHER_FIRE"` (status `6`).

## 4. Per-Weapon AI Firing Patterns

Machinegun and Elektra share both firing routines in `ai_weapon_callbacks.cpp`.
The visible-target checks (`100af630`, `100b5f30`) use the same burst timer.
Their `_1` variants (`100afa60`, `100b6360`) fire immediately on alignment
while the enemy is visible. After losing sight, they can fire bursts at
`points[2]` for half a second. The timeout sets the reason string and then
clears the result code at the common exit.

Skill level `s` (`0..9`) is read from `GetIndexedClampedDigitFromAIString(0)`. Timestamps in object storage slots `0` and `1` are stored as integer tenths of a second (`slot * 0.1f`).

| Weapon (ID) | Callback | Ammo | Aim Offset / Lead | Align Threshold | Skill Firing Gate | Notes / OG Quirks |
| --- | --- | --- | --- | --- | --- | --- |
| **Pistol** (`0`) | `0x100b5b60` | hardcoded `100` | `z + 32`, `+(500-d)*0.046` if `d<500`, `+3` if `dz>200` | `dot > 0.75` (`41.4°`) | `s < 9`: `(9-s)*0.22s` cooldown | Falls back silently if `GetIdealObjectStorageWord1(0xe) != 0` |
| **Machinegun** (`1`) | `0x100af630` | `aAmmo[3]` | `z + 32`, `+(500-d)*0.046` if `d<500`, `+3` if `dz>200` | `dot > 0.75` | `s < 9`: **burst** `1.5 + s*0.2s`, **pause** `(9-s)*0.2s` | At `s == 9`, continuous fire while aligned |
| **Shotgun** (`2`) | `0x100b0050` | `aAmmo[0]` | `z + 32`, `+(500-d)*0.046` if `d<500`, `+8` if `dz>200` | `dot > 0.75` | `s < 9`: `(9-s)*0.20s` cooldown | OG bug: subtracts eye height `55.0` *after* normalizing `dir.z` |
| **Shotgun _1** (`2`) | `0x100b0410` | `aAmmo[0]` | `z + 32`, `+(200-d)*0.115` if `d<200`, `+6` if `dz>100` | `dot > 0.85` (`31.8°`) | `s < 9`: `(9-s)*0.20s` cooldown | Fixes eye-height normalization bug |
| **Grenade** (`3`) | `0x100b2440` | `aAmmo[4]` | `z + 32` (direct) | `dot > 0.85` | `s < 9`: `(9-s)*0.35s` cooldown | No prediction |
| **Grenade _1** (`3`) | `0x100b2720` | `aAmmo[4]` | `PredictBotProjectileTargetPos`, `v = max(w_grenade_speed*0.7, 1)`, jitter `[0.92, 1.0]` | `dot > 0.85` | `s < 9`: `(9-s)*0.35s` cooldown | Box-traces enemy hull `(-16,-16,0)..(16,16,64)` and eye-to-pred `(-1..1)` with halfway fallback |
| **Rifle** (`4`) | `0x100b07c0` | `aAmmo[5]` | `z + 32` (direct) | `dot > 0.95` (`18.2°`) | `s < 9`: `(9-s)*0.20s` cooldown | Tight sniper alignment cone |
| **Rifle _1** (`4`) | `0x100b0aa0` | `aAmmo[5]` | `z + 32`, `+(2000-d)*0.003` if `d<2000`, `+3` if `dz>200` | `dot > 0.95` | `s < 9`: `(9-s)*0.20s` cooldown | Range-compensated vertical lift |
| **Rocket** (`5`) | `0x100b2da0` | `aAmmo[1]` | enemy origin (no `+32`) | `dot > 0.85` | **`s != 0`**: `(9-s)*0.35s` cooldown | OG quirk: checks `s != 0` instead of `s < 9` (skill 0 ignores gate) |
| **Rocket _1** (`5`) | `0x100b30a0` | `aAmmo[1]` | linear lead `t = (d / g_cvar_w_missile_speed.numeric_value) * rand[0.9, 1.0]`, `z + 32 - 10` | `dot > 0.85` | `s < 9`: `(9-s)*0.35s` cooldown | Box-traces eye-to-pred with halfway fallback; fires at last-known pos for `0.6s` after losing LOS |
| **Hyperblaster** (`6`) | `0x100b0e60` | `aAmmo[2]` | `z + 40` | `dot > 0.65` (`49.5°`) | On LOS-loss branch: burst `1.5 + s*0.2s` / pause `(9-s)*0.2s` | Keeps firing at last-known pos for `0.3s` after losing LOS |
| **Elektra** (`7`) | `0x100b5f30` | `aAmmo[3]` | `z + 32`, `+(500-d)*0.046` if `d<500`, `+3` if `dz>200` | `dot > 0.75` | `s < 9`: burst `1.5 + s*0.2s`, pause `(9-s)*0.2s` | Mirrors Machinegun logic verbatim |
| **Supersonic** (`8`) | `0x100b5840` | `aAmmo[2] - w_sonic_shot_size` | origin (`+32` if `enemy.z > bot.z`) | angle error mag `< 10.0°` | **always** `(9-s)*0.35s` cooldown | Uses pitch/yaw delta magnitude instead of dot product |

## 5. Projectile Prediction, Aim Jitter & Turn Rate

- **`PredictBotProjectileTargetPos` (`0x100af1b0`)**:
  - Uses Quake III fast inverse square root (`0x5f3759df`).
  - Airborne target (`(flags & 0x200) == 0`): applies gravity drop `vel.z -= g_cvar_sv_gravity.numeric_value * t * 0.5` and lateral jitter proportional to `g_cvar_pl_maxairspeed.numeric_value * t * (rand01 - 0.5) * 0.1`.
  - Grounded target (`(flags & 0x200) != 0`): adds ground entity velocity (`ground + 0x28..0x30`) for moving platforms and lateral jitter proportional to `g_cvar_pl_maxspeed.numeric_value * t * (rand01 - 0.5) * 0.1`.
- **`BotGenerateRandomAimOffset` (`0x10066d90`)**:
  - Uniform world-space box jitter: `x ∈ [-13.0, +13.0]`, `y ∈ [-13.0, +13.0]`, `z ∈ [-29.0, +29.0]`.
- **`UpdateBotMovementAndAimControls` (`0x100ce580`)** — [matching VC6 source](../decomp/src/ShineEng/ideal_bot_aim.cpp):
  - [Objective destinations](../decomp/src/ShineEng/bot_destinations.h) (`MOVE_TO_*`) select the source of the movement target. [Movement constants](../decomp/src/ShineEng/bot_movement.h) distinguish waypoint transitions (`CHANGE_BY_*`), entity flags, bot control flags and command buttons. For example, `0x400` means partial ground on the entity and ladder descent in `controlFlags`.
  - Periodic aim jitter (when `dwFlags & 0x1` and not `0x800000`), refreshed every `*(float *)(world + 0x13fc)` seconds. **OG bug**: at `0x100d03d0`, yaw jitter overwrites pitch jitter (`+0x13e0`) instead of `+0x13e4`.
  - Skill-scaled angular tracking error for `f = 10.0 - skill` (`skill ∈ 0..9`):
    - Proportional gain error (biased toward undershooting): `delta[i] *= 1.0 + (rand01 - 0.7) * f * (0.2 * f + 1.0) * 0.008`
    - Additive wobble: `delta[i] += (rand01 - 0.5) * f * (0.1 * f + 1.0) * 0.5` (`±10.0°` at skill 0, `±3.75°` at skill 5, `±0.55°` at skill 9).
  - Pitch and yaw deltas are clamped symmetrically to the turn limit (`32.0°` per tick in the common combat branch) and converted into virtual mouse inputs (`delta * 1600.0`).
  - **Downward ledge-avoidance probing (`CIdealWorld::TraceAndSlideBotStep`, `0x100e1b20`)**:
    - Computes `probe_speed = max(pl_maxspeed, len3(vel))`, `accel_step = min(128.0 * pl_Accelerate * 0.1, probe_speed)`, blends candidate move direction `9:1` with current velocity (`(dir * accel_step * 9.0 + vel) * 0.1`), and normalizes to `probe_speed`.
    - Projects `0.15s` ahead (`0.8s` when `dwFlags & 0x400`), lifts `probe_start.z` by `+18.0`, and sweeps hull `[-16,-16,0]..[16,16,64]` downward by `sv_gravity * 0.05 + 36.0` (`76.0u` at `sv_gravity = 800`), returning `BOT_STEP_UNSUPPORTED` (`0`) only when `!start_solid && !all_solid && fraction == 1.0`.
    - Gated by `local_75` (`0x100ce580:1345-1544`): grounded (`FL_ONGROUND`), `!BOT_AIRBORNE`, `!BOT_JUMP`, `nNav_stuck_flag == 0`, `!bDirect_path`, `nCount > 0`, not on ladder (`local_6d == 0`), and `changeType` not in `{CHANGE_BY_POINT_AND_FLY, CHANGE_BY_POINT_AND_JUMP, CHANGE_BY_POINT_AND_ROCKETJUMP}`.
  - **Ladder lateral centering (`0x100ce580:1195-1208`)**:
    - While climbing airborne on a ladder (`FL_ONLADDER`), blends the lateral offset perpendicular to `ladder_dir` (clamped to `[-0.6, 0.6]`) into the `ladder_dir` hug wish — including when horizontal wish is zero inside `d_xy <= 20.0` — so bots slide laterally past ceiling lips without detaching from the ladder face.
- **`CIdealWorld::HasBotReachedPathDescriptor` (`0x100d6fd0:26-30, 102-135`)**:
  - Computes vertical error relative to waypoint center Z: `dz = (wp[2] - 30.0) - feet[2]` (clamped `>= 0.0` when `in_water`).
  - Vertical bounds: `z_up = 18.0` (flat) / `20.0` (sloped, `maxz_off - minz_off > 1.0`), `z_down = -z_up` when grounded or `-64.0` when airborne.
  - XY reach test: `r = 32.0` (`0x42000000`) at `feet`, plus 2-point velocity back-projection at `r_back = 32.0 * 0.99` evaluated at `feet - vel * 0.067` and `feet - vel * 0.033` so fast-moving bots do not overshoot waypoints between think frames.
  - **Mid-drop recovery (`AdvanceBotWaypointIndex`, `0x100de9f0:318-323`)**: when grounded on a lower floor (`|(next_wp[2] - 30.0) - feet[2]| <= 24.0`, `next_wp[2] < wp[2] - 24.0`) after dropping past a descending intermediate non-lift/non-ladder waypoint that sits `> 36.0u` overhead, the cursor advances directly to `next_wp`.

[`FindBestWaypointAlongDirection`](../decomp/src/ShineEng/waypoint_prediction.cpp)
(`10105a00`) collects nearby grid and moving waypoints, then raises the
caller's origin by 18 units in place. It projects the trajectory in 0.1 s
steps. On descent it checks primary and secondary candidates as it crosses
their heights. Fallback candidates come from 256 height buckets, highest
first. Both projections use the initial horizontal velocity; air acceleration
widens the allowed distance from the projected crossing.

## 6. Evasion Strafe Safety, Projectile Dodging & Tactical Positioning

The [bot vector helpers](../decomp/src/ShineEng/bot_vectors.h) use two
approximations. Direction-only normalization refines the `0x5f3759df`
reciprocal square-root estimate once. When the caller also needs the
length, `NormalizeAndGetLength` uses the mantissa table, scales the vector
in place by the reciprocal and returns the original approximate length.
A zero length leaves the vector untouched. The [grenade and rocket dodge
callbacks](../decomp/src/ShineEng/ideal_evasion.cpp) (`100a8380`, `100ab380`)
sometimes pass `bot->velocity` directly, so the normalization changes
the bot's velocity even before the speed adjustment.

The [Lr300 evasion callback](../decomp/src/ShineEng/ai_combat_extra.cpp)
(`10084130`) scores visible waypoints against each nearby enemy. For an
enemy within 1,024 units it subtracts `1024 - distance` from the score.
It also subtracts 450 for water and 1,000 for a ladder. Ron's fighting
rule (`1008bc90`) subtracts 250 for switching to an unseen enemy. When
the current opponent is visible, the rule triples any positive focus
penalty during the first 0.3 seconds of its timing window.

The [four distance evaluators](../decomp/src/ShineEng/ideal_deviation_distances.cpp)
(`0x100a6cc0`, `0x100a7500`, `0x100a9590`, `0x100aa230`) track separate
minima for distance to the projectile path and distance to the blast.
They start the bot 40 units above its origin and simulate up to twenty
0.1-second steps. Both grenade variants apply gravity to the projectile.
The `WithGravity` variants also update the bot's vertical velocity.

The [grenade deviation event handler](../decomp/src/ShineEng/ideal_tactical_callbacks.cpp)
associates type 22, subtype 3 events with a nearby projectile owned by
the shooter. Type 3, subtype 3 events retire matching `C_GrenadeState`
entries within 192 units when the cached score is zero, or 64 otherwise.

- **`CheckBotEvasionStrafePosClear` (`0x100bda90`)**:
  - 3-stage hull trace (`(-16,-16,0)..(16,16,64)`, mask `0x2010103`):
    1. Step up `18.0` units from bot origin.
    2. Trace `64.0` units horizontally along normalized strafe vector — must be unobstructed (`fraction >= 1.0`).
    3. Drop down `80.0` units — must hit solid floor (`fraction < 1.0`) so bots do not strafe off ledges.
  - Rejects destinations near any waypoint node marked unreachable (`*(char *)(node + 0xe) == 0`).
- **`AICallback_GL_Deviation_Think` (`0x100a8380`)** and **`AICallback_RL_Deviation_Think` (`0x100ab380`)**:
  - Static evidence: the distance routines sample 20 steps at 0.1 s with origin Z +40 and a blast time window of ±0.4 s. `ComputeProjectileDodgeDangerScore` (`0x100a6bf0`) sums squared path terms below 100 and 48 units and a squared blast term below 200. The 512-unit and 3-second checks in the collectors apply to nearby waypoint references.
  - Native `map_view/deviation.rs` predicts grenade gravity, bounce, settling and fuse expiry, and traces rockets to impact. All visible threats contribute to separate GL and RL minima. Bots compare their intended movement with stopping, strafing, retreat and jump alternatives before applying movement. The simulation shares predictions among bots.
- **`AICallback_OTHER_Deviation_Think` (`0x100ac8a0`)**:
  - The descriptor table at `0x1017bd88` contains 12-byte entries (key pointer, float default, index). The 11 weighted choices include keeping course, braking, stopping and jumping, following or reversing a path, and four view-relative jumps. Switch choices 2 and 3 use descriptor indices 10 and 9 respectively. A repeated choice gets a 0.15 multiplier, with an additional 0.5 for repeated braking.
  - Native bots accumulate visible-enemy danger using weapon, targeting and range, apply skill and gravity gates, then sample the script weights. Stored decisions persist between ticks. Landing checks use swept hulls, floor normals, damaging volumes and nearby hurt waypoints.
  - **Remaining differences:** native uses per-bot deterministic-capable RNG, current visibility and crosshair targeting, and a shared movement override. It lacks the original random table sequence, hidden projectile memory, full ideal-world event arbitration and waypoint cost scan. Prediction approximates bounces and floor height, omits future actor collisions and teleport transitions, and uses an apex trace for native feet coordinates. No paired runtime trace establishes identical decisions. The headless trace CLI supplies an empty projectile list; the SDL loop supplies live shots.
- **[Baster and Mario's duel targets](../decomp/src/ShineEng/ai_decisions.cpp)**:
  Both score visible waypoints using the same [water and ladder penalties](../decomp/src/ShineEng/bot_combat_terrain.h).
  Baster first adds positive item scores, then overwrites each visible
  node's score with −180 for the current waypoint or zero elsewhere.
  He still switches to the first eligible item on the winning node.
  Mario skips the item pass. Only Baster adds the active weapon's range
  effectiveness multiplied by 200.
- **[Gregor's fighting target selection](../decomp/src/ShineEng/ai_gregor_fighting.cpp) (`0x1008f840`)**:
  Gregor scores up to 256 waypoints within 12 hops of the bot. A second
  search from the enemy's waypoint supplies the hop bonus: `(4 - hops) * 50`
  for nodes it reaches, `-400` otherwise. He favors positions behind the
  enemy with `(1 - dot) * 200` and adds up to 250 for a side approach
  using `max(0, 1 - dot²)⁴`. If an item occupies the winning waypoint,
  the objective switches from moving to a point (1) to pursuing the item (6).
  Gregor's pursuit, duel and evasion callbacks share the same
  [pickup rules](../decomp/src/ShineEng/bot_combat_waypoints.h). They collect
  items whose respawn time has passed or equals the current time and whose
  entity has a waypoint. Each positive item score adds to its waypoint's
  total. The first eligible item at the winning waypoint becomes the target,
  even if a later item contributed more. The original code assumes at most
  24 eligible items and does not check the array bound.
- **[Ron and Gregor's evasion waypoints](../decomp/src/ShineEng/ai_combat.cpp)**:
  The first search scores distance from the enemy and adds 10 points per
  hop from the bot. Gregor adds pickup scores before the second search.
  That search starts at the enemy's waypoint and replaces hop counts on
  the nodes it reaches. Those nodes gain 5 points per enemy hop; the
  remaining candidates gain 200. Both bots reward climbing out of water,
  but only Ron subtracts 450 for water and 1,000 for a ladder.
- **`AICallback_FightingPros_GetTargetsFild` (`0x100bd5e0`)**:
  - Runs two 12-hop, 256-node BFS sweeps from the bot's and enemy's nearest reference points.
  - Scores each candidate waypoint by: inverse enemy distance `min(bot_enemy_d2 / (max(d2, 10000) + 10000), 20) * 10`, enemy reachability `(32 - enemy_hops) * 10` (or `-400`), water escape `min(z - (bot.z + 40), 256) * 1.2`, `trigger_hurt` penalty (`-450`), high ground `clamp((z - bot.z) * 0.3, -512, 512)`, enemy proximity `(1000 - d) * 0.1`, enemy `dz * 0.05`, flanking bonus `(1 - dot(enemy_forward, dir_enemy_to_v)) * 100`, and leave-current-node penalty (`-200`).
- **`AICallback_FightingPros_Think` (`0x100bde10`)**:
  - Reverses strafe side every `(10 - skill_digit_4) * 0.02 + 0.4` seconds (plus `±0.2s` jitter when skill `>= 8`) with `6.5%` chance, blends `+forward` (`> 180u`) or `-forward` (`< 100u` or `10%` random), and validates via `CheckBotEvasionStrafePosClear`.

## 7. Item Goal Scoring (`EvaluateBotItemGoalScore`, `0x100c0d20`)

[Baster and Mario](../decomp/src/ShineEng/ideal_more_decisions.cpp)
(`100790a0`, `1007f4e0`) both subtract 1,500 when an item is more than
five seconds from respawn. For a shorter wait they subtract
`100 * (respawnTime + 5 - now)`. The [Gregor scorer](../decomp/src/ShineEng/ideal_commander.cpp)
(`10090640`) returns zero for a missing owner and −2,000 when the
item or ammunition fails the need check.

Baster, Mario, Lr300, Ron and Gregor apply the same [waypoint adjustment](../decomp/src/ShineEng/bot_pickup_score.h)
after scoring a pickup. If the waypoint has the hurt-trigger bit and
trigger zero is a hurt trigger, they subtract `800 * touchDebounceTime`
and skip the revisit multiplier. Otherwise, when `C_ItemState` exists,
they multiply by `0.9 + 0.025 * age` (Mario: `0.5 + 0.02 * age`).
Age is the time in seconds since the last visit, capped at 150 with no
lower bound. The waypoint lookup assumes a valid item even though the
preceding dropped-item check accepts a null pointer.

The [medical pack rule](../decomp/src/ShineEng/bot_pickup_values.h)
starts at 1,500 when automatic healing is off and adds `(80 - health) * 15`
below 75 health. With automatic healing active, the five profiles score
−100 above their cutoff and at the cutoff itself. Below it, Mario uses
`700 + (85 - health) * 15` with a cutoff of 84; the others use
`700 + (80 - health) * 15` with a cutoff of 75. The generic scorer uses
the latter formula but applies a −300 penalty at 75 health or more.

Baster, Mario and Lr300 share [combat ammo scoring](../decomp/src/ShineEng/bot_combat_ammo.h).
When the bot has a usable weapon, weapon pickups gain the shortfall below
120 weighted rounds. Only owned weapons count: grenades weigh 7, slugs 8,
rockets 10, and HyperBlaster cells, bullets and shells 1 each. Supersonic
ownership alone does not count cells. Baster excludes the Elektra weapon
pickup from this calculation but still scores Elektra ammo.

Ammo pickups earn a bonus only for the active weapon. If no weapon is
usable, Mario adds 100 and Baster adds 100–480 depending on ammo type.
Lr300 only scores the shortfall. The extra bonus is independent of whether
the ammo count is below the target.

The [shared scorer](../decomp/src/ShineEng/ai_item_scoring.cpp) sits alongside
the usable-weapon mask and combat power estimates. The [Baster and Mario
callbacks](../decomp/src/ShineEng/ai_decisions.cpp) also use profile-specific
rules. Baster's `TakeItem` rule retains the current item's distance and
score to compare against another pickup. Mario uses the score only for
the initial priority calculation. Both comparison inputs stay at zero,
so a candidate at any finite, nonnegative distance costs 130 points.
Mario also checks for health below 40 before applying a penalty based on
`75 - health`. Baster uses 75 for both values.

The [Lr300 and Ron `TakeItem` rules](../decomp/src/ShineEng/ai_combat.cpp)
double the distance penalty within 300 units. Their first low-health
adjustment tests **entity type** 0–4, so it misses ordinary pickup
entities (type 55). The later penalty for leaving a health item checks
**spawn parameter** 0–4 instead. When the bot has no usable weapon,
leaving a weapon in the 13–28 range costs another copy of the penalty,
plus 100 for Lr300's railgun or Ron's rocket launcher.

[Baster's combat target selectors](../decomp/src/ShineEng/ai_baster_fighting.cpp)
score visible waypoints and add positive item scores. Both search up to 256
nodes within 12 hops of the enemy waypoint. Evasion (`100772a0`) gives
nodes outside that search a 200-point bonus. Pursuit (`100778b0`) deducts
400 there and favors approaches from the side or rear. When the enemy is
out of sight, pursuit can use a five-second prediction, but still writes
an uninitialized environment byte to enemy-state slot 14.

The [candidate sorters](../decomp/src/ShineEng/ideal_actor_callbacks.cpp)
reuse each entity's `chain` and store a squared distance. `100a56a0`
scales the vertical delta by 1.25 for items. `100a5a50` scales it by 2
for bots and by 1 for clients; game types 3 and above exclude teammates.
Insertion puts a new candidate before a previous one at equal distance.

| Item Type ID | Category | Scoring Rule |
| --- | --- | --- |
| `0` | Medipack | None owned: `1500` (`+ (80 - hp) * 15` if `hp < 75`). Owned: `-300` if `hp >= 75`, else `(80 - hp) * 15 + 700`. |
| `1..4` | Health | `hp < 25` → `200`; `< 50` → `100`; `< 75` → `40`; `< 100` → `105 - hp`. |
| `5..11` | Ammo | `200 - bullets`, `50 - shells`, `50 - rockets`, `54 - grenades`, `200 - cells`, `30 - slugs`, `200 - elektra`. |
| `14..25` | Weapons | Unarmed bonus (`+120`..`+220`) plus unowned value (HB `175`, Sonic `150`, Elektra `750`, MG `140`, SG `160`, GL `130`, RL `180`, Rifle `230`) or ammo deficit. MG/SG drop to `+10` if HB (`>39`), GL (`>4`), or RL (`>4`) is stocked. |
| `0x1f..0x21`, `0x24` | Powerups / Armor | `500.0`. |
| `0x22`, `0x23` | CTF Flags | `500.0` when matching opposing team flag. |

- **`AICallback_R_BaseGetItem` (`0x100c1be0`, `OB_FindItem`)**: for `S_TakeItem` (`senttype 6`), penalizes respawning items via `C_ItemState` slot `1` (`-1500.0` if `> now + 5.0`, else `-(remaining + 5.0) * 100.0`) and adds `(fP + 1.0) * EvaluateBotItemGoalScore`.
- **Per-bot `R_*_BaseGetItem` overrides (`Data/Scripts/*.map` → `.data` table at `0x1017d2e0..0x1017d600`)**: all 5 shipped bot scripts override `R_BaseGetItem` (the OG debug log still prints `Rule: R_BaseGetItem` because the map entity `"name"` stays `"R_BaseGetItem"`). Each calls `CheckEntityNeedsItemOrAmmo` (`0x100b7260`, returning `-100.0` immediately when `false`, using 95% caps for health/ammo), applies the `C_ItemState` respawn penalty, then adds `(fP + 1.0) * score` using a bot-specific scorer multiplied by `clamp(now - last_visited, 0, 150) * 0.025 + 0.9` (or `-hurt_damage * 800.0`):
  - `Baster` (`AICallback_R_Baster_BaseGetItem`, `0x100790a0`) → `ScoreBotItemGoalVariantA` (`0x100786e0`): strong GL preference (`+2120` unarmed, `+650 + clamp(unseen,0,25)*240` unowned).
  - `Mario` (`AICallback_R_Mario_BaseGetItem`, `0x1007f4e0`) → `ScoreBotItemGoalVariantB` (`0x1007ec00`): strong RL preference (`+2800` unarmed, `+200`, `+480 + clamp(unseen,0,70)*100`), SG `+800`, staleness `clamp(age, 0, 150) * 0.02 + 0.5`.
  - `Lr300` (`AICallback_R_Lr300_BaseGetItem`, `0x10085e60`) → `EvaluateBotItemPickupScore` (`0x10085450`): strong Railgun/Megahealth/Armor preference (`ammo_slugs = (40 - slugs)*4`, `mega = (270 - hp)*5`, `armor = (200 - armor)*5`).
  - `Ron` (`AICallback_R_Ron_BaseGetItem`, `0x1008b4d0`) → `ScoreBotItemGoalVariantC` (`0x1008ab50`): strong MG/HB/Powerup preference (`MG +1580`, `HB +1350`, powerup `0x1f = 2500.0`, health `*7.0`).
  - `Gregor` (`AICallback_R_Gregor_BaseGetItem`, `0x10091190`) → `ScoreBotItemGoalVariantD` (`0x10090640`): strong Sonic/HB/RL/Armor preference (`Sonic +2600`, `HB +2000`, `RL +1200`, armor `*10.0`).
- **`AICallback_FindItem_Think` (`0x100b7c90`)** / **`AICallback_FindItem_CheckChild` (`0x100b85c0`)** / **`RefreshBotVisibleWaypoints` (`0x100e2610`)**: `CIdealWorld+0x1c64` caches `nVisible_waypoint_count` (`0..=256`, 32-hop BFS from owner node; `+0x1c6c` origin node, `+0x1c70` node ptr array, `+0x2070` hop byte array). Filters `C_Nearst_Items` candidates by skipping any item whose linked `refpoint` is `> 288u` away on X/Y, `> 144u` on Z (`2*dz > 288`), or `dx^2 + dy^2 + (2*dz)^2 > 82944.0` (`288^2`), and skipping any item within `64.0u` of a recorded failed position in `C_ItemState+0x70` (8-entry ring buffer written by `AICallback_TakeItem_Check` `0x100b7520`). Initializes `flScore` (`+0x3c`) to `damage * -800.0` when the linked `refpoint` is inside a `trigger_hurt` with `damage > 10.0`, or else `byte_slot4_3 * -50.0 + min(now - last_visited, 300.0) * 2.0` (`C_ItemState` float slot `3` is zero-initialized at match start and updated by `S_TakeItem` at `0x100c47ee`; byte slot `(4, 3)` tracks consecutive nav-stuck failures). When `owner->dwFlags & 0x200` and item is within `128xy / 48z`, adds `+100.0` to `flScore` and multiplies `fP *= 5.0`. Computes `urge = nVisible_waypoint_count / 48.0` (soft-capped at `0.4` slope above `1.0` and `2.0`), then `fP = -(1.0 - urge * 0.4)` plus: reachable `+(10 - sqrt(min(hops, 64))) * 6 * urge * 0.03` (`+ clamp((item.z - (bot.z + 140)) * 0.005, 0, 2.56)`), or unreachable `+ urge * 0.7` (`+ clamp(((bot.z - 100) - item.z) * 0.006, 0, 3.072)`). `OB_FindItem` respects its `4.0s` `flNext_think_time` cooldown unconditionally (never falling through on the same tick); when a child `OB_TakeItem` or `OB_Walk` completes, `FindItem_CheckChild` (`0x100b85c0`) schedules the next think at `now + 0.2s`. Similarly, `GoKuda_Nito_Autorun` (`0x100bef70`, bound as `autorun_procedure` / `CIdealObjective+0xb8` on non-movement parent objectives `OB_Respawn`, `OB_FindItem`, `OB_EnemyTracking`, `OB_Fighting_Control`, `DOM_OB_Main`, `ASS_OB_Main`, `CTF_OB_Main`, `EE_OB_Main`) emits event `0x1b/0x03` (`Internal/NecessaryToGo_Kuda_Nito`), which `AICallback_FindItem_event_entry` (`0x100b86b0`) handles by clamping `OB_FindItem`'s next think to `<= 0.2s` (or immediate when `nNav_stuck_flag != 0` and the main objective is not a child of `OB_FindItem`).
- **`AICallback_R_TakeItem` (`0x100c23e0`, `OB_TakeItem`)**: within `1000.0u` of target item, computes `(1000.0 - dist) * EvaluateBotItemGoalScore * 0.005` (`× (100.0 - hp) * 0.1` for health when `hp < 75.0`). Unarmed bots (`aStats[7] == 0`) apply a `2×` item bonus for weapons (`13..28`) against competing combat. Penalizes competing `S_Walk` (`-200.0 - base`) and `S_TakeItem` (`-2000.0 - base`).
- **`AICallback_R_Fighting` (`0x100c26d0`, `OB_Fighting`)**: penalizes `S_Walk` by `-400.0`; boosts ammo pickups for the active weapon when low (`MG < 80`, `SG < 10 ×4`, `GL < 7 ×10`, `Rifle < 5 ×10`, `RL < 17 ×10`, `HB < 120 ×2`, `Elektra < 75 ×10`); boosts weapons by `+250.0` if unarmed or `+(120 - weighted_ammo)` if `< 120`. For target selection (`senttype 1`), applies `2.0s` anti-switch hysteresis (`-(2.0 - t) * 2600.0`), `1.5×` distance ratio, attacker priority, and human-player weighting (`digit_1 * 150 - 200`).
- **`AICallback_R_FightingPros` (`0x100c3830`, `OB_FightingPros`)**: penalizes `senttypes 1,2,3,5,9` by `-1000.0`; for `S_TakeItem`, `-1000.0` (`-300.0` if enemy not visible within `3.0s`), else adds `dot(dir(bot→item), dir(bot→enemy)) * EvaluateBotItemGoalScore` when `dist(bot, enemy) <= dist(bot, item) * 1.7`.
- **`GetEntityUsableWeaponsMask` (`0x100c0c80`)**: returns the bitmask of non-pistol owned weapons (`aStats[7] & ~1`) that currently have usable ammo (`>= 1`, and `cells > g_cvar_w_sonic_shot_size.numeric_value` for Sonic).
- **[`HasEntityActiveWeaponAmmo`](../decomp/src/ShineEng/ai_item_scoring.cpp) (`0x100c0ba0`)**
  accepts exactly one Supersonic shot's worth of cells. At that boundary
  `GetEntityUsableWeaponsMask` clears the Supersonic bit. The active check
  rejects the pistol and falls through from an empty weapon to later
  weapon slots without checking ownership.
- **`EvaluateBotCombatPower` (`0x100c1710`)** switches on the
  [active weapon index](../decomp/src/ShineEng/player_animation.cpp)
  using [ownership bits](../decomp/src/ShineEng/weapon_bits.h) as case
  labels. Of the normal indices 0–8, only 2, 4 and 8 match. A shotgun
  therefore gets a 50-point bonus if the machine gun is usable, a rifle
  gets 50 for a usable shotgun, and Supersonic gets 80 for a usable
  grenade launcher. `EvaluateEnemyThreatPower` (`0x100c11e0`) instead
  reads a stored bit. Its HyperBlaster case tests the rocket launcher bit.
- **Sentence debug output (`FormatIdealXDataShortDebugLine`, `0x100de3d0`)**: `pXData[0xf]` (`+0x3c`) holds `plus=` (accumulated float score), `pXData[7]` holds `fP=`, and `(pXData[1] >> 2) & 0x3f` holds `ExRu=` (executed rule count).

The generic evasion rule (`100c3430`) starts item scores at a penalty of
100. If the enemy is visible or the sighting is over three seconds old,
the rule skips the bonuses when the enemy is farther than 70% of the item
distance. Otherwise it subtracts 100 times the dot product of the two
directions, favoring movement away from the enemy. Baster (`1007a510`)
and Ron (`1008c740`) share a variant that rejects nonzero item subtypes,
adds a distance bonus weighted by the first operation argument, and uses
different health bonuses. For the base item rule (`100c1be0`), enemy
health below 75 triggers a deliberate fallthrough in the reconstruction:
subtype 3 receives `100 - hp` twice, subtype 2 once.

## 8. Rocket Jumping (`CheckBotCanRocketJump`, `0x100e1a30`)

Returns `true` only when all conditions hold:
- Rocket launcher owned (`aStats[7] & 0x20`), rocket ammo `>= 1` (`aAmmo[1]`), active weapon `== 5`.
- On ground (`flags & 0x200`), not ducking/frozen (`flags & 0x100400 == 0`).
- Health `>= 40.0`, arcade mode (`tactical == 0`), bot skill `>= 5`.
- `tct_self_radius_damage_factor <= 0.7`.
- `effective_hp - 15.0 >= g_cvar_w_missile_damage.numeric_value * tct_self_radius_damage_factor`, where `effective_hp = armor > 0 ? health * 3.333 : health`.

## 9. CTF AI Role & Commander Architecture

The [team callbacks](../decomp/src/ShineEng/ideal_assault_callbacks.cpp)
use separate writable parameter tables for CTF, Domination and Assault.
Their commander weights start identical. The main objective's commander
pause is 60 seconds in CTF and Assault and 600 in Domination. The CTF
priority array at `0x1017aab8` has five rows, with row zero repeating
row one. The commander rounds all five quota slots but initializes only
0, 1, 2 and 4; none of the priority rows refers to slot 3.

- **`AICallback_CTF_Main_Think` (`0x10093090`)**:
  - Active only when `GameRulesGetCurrentType() == 3` (otherwise deletes all `CTF_*` ideal objects).
  - Storage dword slot `2` selects the active role objective: `0` = `CTF_OB_Carrier`, `1` = `CTF_OB_BaseDefender`, `2` = `CTF_OB_CarrierDefender`, `4` = `CTF_OB_FlagReturn`.
  - Spawns `CTF_OB_Commander` when storage dword slot `1 != 0`.
  - When carrying the enemy flag (`CTFPlayerHasOwnTeamFlagInventory`), dispatches `CTF_S_Carrier` (`0x10097600`) to force `CTF_OB_Carrier`.
- **`AICallback_CTF_Commander_Think` (`0x10093ea0`)**:
  - Runs every `0.2s` when `slot 1 == 1`.
  - Determines team state (`1..4`) from `(GetCtfFlagCarryStatus(own), GetCtfFlagCarryStatus(enemy))`.
  - First loop over `C_MyTeam` sends `CTF_Im_Commader` (`0x13/0x0`) only to AI bots (`nEntity_type == 0x29 && nEntity_subtype == 2`).
  - Second loop counts **all** alive `nEntity_type == 0x29` teammates (**both** human players and AI bots, no `subtype == 2` filter) in `iStack_bc` and places them in the role pool `aiStack_60`. Forces enemy-flag carriers to role `0` (`0x13/0xc`), reads role ratio ceilings from `g_aCtfCommanderFloatTable` (`0x1017a9e0`, loaded by `CTF_Commander_Init` `0x100945e0`, `ceil(free_teammates * ratio)`), and assigns roles using **`g_aCtfRolePriorityTable` (`0x1017aab8`)**. When the human player stays closest to own flag stand, they occupy the `BaseDefender` slot and free AI teammates to push `Carrier` / `CarrierDefender`.

| State | Own Flag | Enemy Flag | Priority Order (`0=Carrier, 1=BaseDef, 2=CarrierDef, 4=FlagRet`) | `CARRIER_PART` | `DEFENSE_PART` | `DEFENSE_CARRIER_PART` | `FLAG_RETURN_PART` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `1` | Not carried | Not carried | `[0, 1, 2, 4]` | `0.20` | `0.20` | `0.45` | `0.15` |
| `2` | Not carried | Carried | `[1, 2, 0, 4]` | `0.10` | `0.20` | `0.65` | `0.15` |
| `3` | Carried | Not carried | `[4, 0, 1, 2]` | `0.40` | `0.10` | `0.10` | `0.40` |
| `4` | Carried | Carried | `[4, 1, 2, 0]` | `0.10` | `0.20` | `0.10` | `0.60` |

  - `CTF_Main_Init` (`0x10093850`) loads `g_aCtfMainFloatTable` (`0x1017a9b0`): `START_COMMANDER_PAUSE = 0.2`, `COMMANDER_PAUSE = 60.0`, `THINK_DELAY = 0.2`.

- **`AICallback_CTF_R_Main` (`0x10095f20`)**:
  - `S_TakeItem` (`senttype 6`): own flag at base (`spawnflags & 0x8000 == 0`) receives **`-2000.0`**; dropped own flag receives `+300.0` (`+450.0` within `512u`, `+1450.0` within `300u`). Enemy flag receives `+200.0` (`+250.0` within `512u`, `+5200.0` if own flag is carried) or `-2100.0` if this bot already carries it. While carrying the enemy flag, distracting pickups receive `-32000.0` (and abort bit `piVar1[1] |= 1`) unless own flag is also carried and the item is `< 1200u` from own flag stand (in which case `-2.0 * (clamp(dist3, 400, 1000) - 400)`).
  - `S_Walk` (`senttype 2`): `-5000.0` while carrying enemy flag (unless subtype `6`).
  - Combat (`senttype 1`): `+350.0` vs own-flag carrier, else `(400.0 - dist3) * 0.35 + 100.0` when `< 400u` from own stand; `+200.0` same / `+150.0` adjacent cluster; `-3000.0` to subtypes `2..4` while carrying enemy flag (`±450.0` adjustments on subtypes `3`/`4`).
- **`AICallback_CTF_Carrier_Check` (`0x10094650`)** / **`AICallback_CTF_R_Carrier` (`0x100967d0`)**:
  - `Carrier_Check` empty-handed emits `S_TakeItem` (`+1700.0` score) targeting the enemy flag entity. Carrying enemy flag sets `CTF_OB_Carrier` as `pMain_objective` toward own base flag stand (`spawnflags & 0x8000` ignored); if own flag is also carried, opportunistically stays on `OB_TakeItem` within `400.0u` (`+100` if no usable weapons, `+2*(100-health)` if `health < 55`).
  - `CTF_R_Carrier` (`senttype 6`): adds `carrier_slot1 * 400`. When own flag is not carried, this bot is not carrying the enemy flag, and `GetEntityUsableWeaponsMask(bot) == 0`, adds **`+4000.0`** to weapon pickups (`item_id 13..=28`). When both flags are carried and this bot carries the enemy flag, boosts non-flag items within `1200u` of own flag stand by `(900.0 - min(dist3, 900.0)) * 10.0` (`× 1.5` health `0..4`, `× 2.0` armor/powerup `29..30`). `S_Walk` (`senttype 2`): `-200.0 + carrier_slot1 * 200.0`. Combat (`senttype 1`): aborts if `OB_TakeItem` targets enemy flag; subtype `1` `-50.0` (`+150.0` if enemy targets self); subtypes `2..4` `-700.0`.
- **`AICallback_CTF_BaseDefender_Check` (`0x10094ef0`)**, **`Think` (`0x10095130`)**, **`GetTargetsFild` (`0x10095300`)**, and **`AICallback_CTF_R_BaseDefender` (`0x10096c60`)**: requires `slot 2 == 1`, priority byte `2`, flags `0x10200`. Every `2.0s`, if `pMain_objective != BaseDefender` and distance to own flag stand exceeds `450.0u` (and not already pursuing a CTF flag within `800.0u`), re-engages `BaseDefender`. `GetTargetsFild` picks a random waypoint inside the own flag stand's `refpointcluster` (`node + 0xd4`). When `OB_TakeItem` temporarily interrupts `CTF_OB_BaseDefender`, `BaseDefender` persists as the underlying main objective (`pMain_objective == obj` check at `0x10094ef0`) and resumes with its `-1200.0` `CTF_R_BaseDefender` penalty once the pickup completes; it only clears `pMain_objective` back to parent when nav-stuck/arrived within `250.0u` of own base flag stand while no item pickup is active. `CTF_R_BaseDefender` applies only while `BaseDefender` is active: `S_TakeItem` `+400.0` `< 400u` from own flag stand, `-(min(dist3, 1200.0) - 400.0) * 12.0` beyond, `+200.0` same / `+150.0` adjacent cluster; `S_Walk` `-2000.0` `> 200u`; Combat `+1000.0` vs own-flag carrier, `+dist3 * 0.35` `< 1000u`, `+200` same / `+150` adjacent cluster.
- **`AICallback_CTF_CarrierDefender_Check` (`0x10095410`)** / **`AICallback_CTF_R_CarrierDefender` (`0x10097280`)**: requires `slot 2 == 2`, escorts assigned friendly flag carrier (`+600` matching, `-300` otherwise, `+200` for teammates and flag-powerup holders).
- **`AICallback_CTF_FlagReturn_Check` (`0x10095880`)** requires `slot 2 == 4`.
  [The scoring callback](../decomp/src/ShineEng/ideal_assault_callbacks.cpp)
  (`0x10097460`) scores the assigned enemy carrier `+800` and another enemy
  `-800`. For operation type 6, the `+14000` dropped-flag bonus is unreachable:
  `0x100974eb` filters for `entityType == 55`, then `0x10097544` compares
  that same field to the [flag spawn parameter](../decomp/src/ShineEng/registration/CS_Flag_Object.cpp)
  (34 or 35). When the parent and main objective exist and their enemy
  pointers match, the operation takes the `-700` branch.

## 10. Assault AI Roles (`gameType == 6`)

- **`ProcessAssaultMainThink` (`0x1009c380`)**: active only when `GameRulesGetCurrentType() == 6` (otherwise deletes all `ASS_*` ideal objects). Storage dword slot `2` selects active role objective: `0` = `ASS_OB_Carrier`, `1` = `ASS_OB_BaseDefender`, `2` = `ASS_OB_CarrierDefender`, `4` = `ASS_OB_FlagReturn`. Spawns `ASS_OB_Commander` when slot `1 != 0`. Dispatches `ASS_S_Carrier` when carrying the target flag.
- **`EvaluateAssaultCommanderObjective` (`0x1009cd90`)**: requires parent slot `1 == 1`; resets main objective to `ASS_OB_Main` and clears pointer slots `+0x18`, `+0xa4`, `+0xa8`, `+0xac`.
- **`EvaluateAssaultFlagCarrierObjective` (`0x1009d3d0`)**: targets `g_pAssault_dropped_flag_entity` or `g_pAssault_red_flag_entity` via `S_TakeItem` (`+1700.0` score) when empty-handed. When carrying Red's flag, switches `pMain_objective` to `ASS_OB_Carrier` toward `g_pAssault_blue_flag_entity` (`4.0s` cooldown between switches).
- **`EvaluateAssaultBaseDefenderObjective` (`0x1009d950`)**: requires slot `2 == 1`, priority byte `2`, flags `0x10200`. Resets main objective back to parent when nav-stuck within `250.0u` of own team flag stand.
- **`UpdateAssaultFlagCarrierGoal` (`0x1009db40`)**: runs every `4.0s`. When `> 900.0u` from own flag and nav-stuck (`+0xe96 != 0`), resets main objective back to defend flag unless already pursuing `g_pAssault_dropped_flag_entity` within `800.0u` (`640000.0` dist²).

## 11. Domination AI Roles

The [commander](../decomp/src/ShineEng/ideal_commander.cpp) (`100983e0`)
schedules a 0.2-second update and checks parent slot 1 before issuing
orders. It runs a five-element rounding loop on uninitialized stack
values. The rounded quotas go unused. The commander first tries to reuse
an attacker, assigning role 4 if any point lies outside team control and
role 0 otherwise. Its final report counts up to four soldiers in each of
five roles. `CIdealProcedure::Invoke` supplies the third callback argument;
the commander clears its result at `10099318`.

- **`AICallback_DOM_FREE_WALKER_Think` (`0x100995b0`)**: runs every `1.5s`. Scores unowned/enemy `team_cpoint` entities via cached waypoint node (`CEntity+0x41c`): avoids `trigger_hurt` (`> 1.0` dmg → `-800 * dmg`), outnumbered bonuses (`+500` / `+1500`), neutral bonus (`+300`), proximity bonuses (`+1200` within `512u`, `+5800` within `260u`), visible waypoint distance bonus `(64 - wp_dist) * 180`, and `-1000` for last visited point (`DOM_OB_Main` slot `6`).
- **`AICallback_DOM_OWNER_DEFENDER_Think` (`0x1009a580`)**: runs every `1.0s`. Bodyguards assigned teammate (`this[1].pBucket_list_prev`): follows owner's waypoint node when `> 300u` away and captures unowned/enemy points within `500u` of owner.
- **`AICallback_DOM_ATTACK_ENEMY_POINTS_Think` (`0x1009b150`)**: runs every `1.0s`. Maintains a 3-slot ring buffer of recently visited points (slots `0..2`, cursor slot `7`) with `-350.0` penalty, and spreads attackers across points (`+250` if 0 assigned teammates, `-200` per teammate).

## 12. Waypoint Graph & `BotMaps/*_rmp.map` Format

[UpdateBotIdealNavigationAndCombat](../decomp/src/ShineEng/ideal_navigation.cpp)
(`100cb570`) selects the recursive search when `ai_fasttrace` is zero.
It compares alternatives by path descriptor count. For a usable path,
a ledge drop must save at least one descriptor, an escape at least six,
and a rocket jump at least four. The first rocket jump search runs when
the route is empty or longer than `15 - skill`; the shortcut search
uses a fixed threshold of 15.

The [recursive search](../decomp/src/ShineEng/ideal_path_search.cpp)
(`100d1f10`) stops at depth 64 or after 8,193 expansions. It can take
one lateral step at the same hop count while excluding the preceding
two nodes. A target match always reconstructs the path, even if the
best hop count stays unchanged. The alternate search (`100de0d0`)
reconstructs the first target in caller order stamped with the current
generation. `100de1c0` checks all four cached waypoint slots on a
same-time lookup, including slots left over from earlier frames.

The [graph builder](../decomp/src/ShineEng/waypoint_build.cpp) (`101004f0`)
temporarily clears solidity on selected moving entities before generating
world, ladder and pickup nodes. It records the environment node count,
then restores eligible solid type 4 objects one at a time to build their
own nodes and clusters. After restoring all saved solids it marks blocked
points, recomputes cluster centers, adds special links and rebuilds the
spatial grid.

[Object waypoint placement](../decomp/src/ShineEng/waypoint_placement.cpp)
(`101013e0`) starts 25 samples 64 units above the object's top and descends
in 31-unit steps. When a floor trace starts in solid space, `101009a0`
tries nine neighboring offsets at 14-unit spacing, descending 30 units
between attempts. Grouping checks both the hit object and the ordered
list of up to four triggers. Ladder placement (`10102820`) also uses
25 samples and reuses the outer loop index while processing groups.

`CheckWaypointLinkTraversable` (`10105070`) tests a cached endpoint pair
first when caching is enabled. It searches other pairs if the cached
indices or distances fail. The vertical difference must lie strictly
between −18 and 18; type 7 extends the upper bound to 32 at the source
and the lower bound to −32 at the destination.

[Neighbor selection](../decomp/src/ShineEng/waypoint_linking.cpp)
(`100fd5a0`) keeps up to 60 candidates on the same ground object,
within 288 units on each axis and 406.08 units overall. For two ladder
points their direction dot product must be at least 0.75. Mover linking
(`10104bb0`) looks across ground objects, with a 192-unit vertical limit
and a 268.8-unit radius.

[World placement](../decomp/src/ShineEng/waypoint_world.cpp) (`100fc7d0`)
groups 25 floor samples by height, ordered trigger lists and traversability.
The caller passes a sixth argument that is zero for the first grid cell
and one thereafter. The callee ignores it and returns with `ret 0x18`.
[Special waypoint linking](../decomp/src/ShineEng/waypoint_landing.cpp)
(`10106c10`) scores visible candidates using vertical speed, distance,
neighbor count and environment points. It divides distance by the
zero-based sample index, including at sample zero. The 256-entry check
breaks only the inner loop. Up to 30 neighbors are selected by score.

The [waypoint type](../decomp/src/ShineEng/waypoint_types.h) describes
the node itself. [Pickup placement](../decomp/src/ShineEng/waypoint_linking.cpp)
(`10104a20`) changes a newly added ordinary node (6) to a pickup (8).
[Teleport linking](../decomp/src/ShineEng/server_waypoints.cpp) (`10103530`)
keeps an existing destination's type when it can reuse the node. Only a
new destination gets type 9. Ladders use type 7.

[`UpdateWaypointSpecialTypeMask`](../decomp/src/ShineEng/waypoint_helpers.cpp)
(`1010f0d0`) combines [trigger bits](../decomp/src/ShineEng/waypoint_triggers.h)
from all attached triggers into `contents`. For each trigger it checks
the jump pad, teleport and [door proximity](../decomp/src/ShineEng/entity_movers.cpp)
(`10070080`) entity types before testing the class name `trigger_hurt`.
`ComputeWaypointNodeCost` (`1010efa0`) adds 2.5 for hurt before applying
the node type's cost. For ordinary nodes a teleport multiplies the total
by 0.1; a jump pad multiplies it by 0.2 only when there is no teleport.

The [node writer and parser](../decomp/src/ShineEng/waypoint_nodes.cpp)
(`10108740`, `1010a530`) use numbered trigger names. The writer emits each
trigger's target separately, but all four `trigger0targetname` through
`trigger3targetname` descriptors use offset `0x38`. The original table at
`10186150` contains 161 named descriptors and a sentinel.

[`ScanNearbyNavigationTargets`](../decomp/src/ShineEng/waypoint_scan.cpp)
(`101036e0`) sorts reachable candidates by descending height in 256
buckets. On descent it intersects each step with the waypoint heights.
The first pass reserves slot zero for the closest crossing within 70%
of the node radius. The wider pass uses 90% of the radius plus 32 units
and a time-dependent air acceleration allowance. It checks slot zero
even when the first pass selected nothing, and stops at ten candidates.

`PruneWaypointEnvironmentPoints` (`10107e00`) leaves fewer than three
samples alone and delegates ladders to a separate pruner. Four passes
eliminate isolated samples outside a 24-unit horizontal neighborhood.
For pairs within 18 horizontal units and more than 18 vertical units
apart, the pruner compares distance to the node, breaking close ties
by vertical separation from the origin. It compacts the survivors in order.

`CheckGroundTraceWorldAndObjects` (`10109120`) traces a 26-by-26 box
62 units down at the center and at four corners offset by 16 units.
Only the corners count starting in solid as a hit on a full-length trace.
With no center hit, the result distinguishes all corners (6), an opposing
pair (7), other support (8), and no support (9).

The [world and object passes](../decomp/src/ShineEng/waypoint_nodes.cpp)
(`10109c10`, `1010b8b0`) store the ground class in the low two bits of
each [sample byte](../decomp/src/ShineEng/waypoint_environment.h).
Trace codes 8 and 9 set `0x02` on ordinary world samples and `0x03` on
object samples. A successful world drop probe (`101098c0`) sets both low
bits and records +X, −X, +Y or −Y in the top two bits. The [ledge search](../decomp/src/ShineEng/ideal_descent.cpp)
(`100daad0`) requires both low bits, while [jump planning](../decomp/src/ShineEng/ideal_jump_transition.cpp)
(`100e0500`) accepts any bit in `0xc3`.

The [sample partition](../decomp/src/ShineEng/waypoint_helpers.cpp)
(`1010f690`) puts steering candidates (`0x04`) first and preserves order
within each group. [Obstacle handling](../decomp/src/ShineEng/ideal_bot_obstacle.cpp)
stops scanning at the first sample without that bit. The area entity
query (`10103450`) and solid check (`1010ac40`) set separate bits
(`0x10` and `0x20`, respectively).

The [reference map](../decomp/src/ShineEng/server_waypoints.cpp) occupies
`0xb14c` bytes at collision world offset `+0x424`. The spatial grid uses
296-unit cells and pads the bounds of stationary nodes by 96 units on each
side. Moving nodes have their own list. The fallback in `FindNearestWaypointInGrid`
keeps the last node below the fixed distance limit; it never lowers the limit
when it finds a closer node.

[`ReconstructReachableWaypointPath`](../decomp/src/ShineEng/waypoint_graph_extra.cpp)
(`1010e1a0`) handles zero hops by setting the count to one and populating
all 64 target slots with the same node. Each slot consumes a separate
random draw for its environment index. Longer paths follow predecessor
links in decreasing hop order and use the hop count as the slot index.
The method clears both wait timers on success.

[`ComputeWaypointEnvironmentBounds`](../decomp/src/ShineEng/waypoint_bounds.cpp)
(`1010c250`) takes half the largest projected pair distance as the radius.
Ordinary nodes project onto XY; ladders use Z and one horizontal axis.
Even for ladders the center correction moves X and Y. An empty set keeps
the node origin and zero radius. A nonempty set with no distinct projected
pair leaves the two indices at `-1`, which the original then uses to read
the midpoint.

The [door factory](../decomp/src/ShineEng/registration/CS_MGM_Door_Object.cpp)
registers `func_door` as `0x4d`; [platforms](../decomp/src/ShineEng/registration/CS_MGM_Plat_Object.cpp)
use `0x4e`. For doors, [graph search](../decomp/src/ShineEng/waypoint_graph_search.cpp)
(`1010d5e0`) checks the Z component of `moveDirection` at `+0x474`.
If it is nonzero, entry requires a bottom frame and a door that is at
the bottom or moving down. [Recursive search](../decomp/src/ShineEng/ideal_path_search.cpp)
(`100d1f10`) requires a bottom frame for every door regardless of direction.

`IsWaypointLinkAvailableAtTime` (`1010e510`, [node helpers](../decomp/src/ShineEng/waypoint_helpers.cpp))
accepts ordinary neighbors immediately. For a moving-ground link it clamps
time until arrival to zero or above and checks the target frame index when
a mover exists. A bottom frame can require waiting for a door.
The estimate divides endpoint distance by the field named
`acceleration` and uses `damage` as a delay. The comparison with remaining
travel time is strict: equality still leaves the link unavailable.

[`PrepareBotPathTransitions`](../decomp/src/ShineEng/ideal_jump_transition.cpp)
(`100d7740`) marks moving-ground entry and exit with types 5 and 6.
After a ladder it tries four cyclic samples on the next node, starting
one past a random index, and keeps the best horizontal alignment. In its
final pass, jump pads and teleports can change the current descriptor
to type 2 while writing the approach position to the preceding descriptor.
The [jump search](../decomp/src/ShineEng/ideal_jump_transition.cpp)
(`100e0500`) appends a type-7 launch, the landing and, if different,
the goal. It adds one to the path cost even when it appends three nodes.

[`FindBotEscapePath`](../decomp/src/ShineEng/ideal_descent_search.cpp)
(`100dc4b0`) adds jump speed to the owner's vertical velocity and scans
possible landings. The first sample with fall damage above
`max(0, (health - 20) / 2)` ends the scan. The distance penalty divides
by the zero-based sample index, and the duplicate check never records
a visited candidate. The follow-up search uses only the first supplied
target. A successful route starts with a type-7 jump from the owner's
current waypoint.

- **`LoadWaypointReferenceMap` (`0x100ffe40`)** loads `BotMaps/<level>_rmp.map`, calls `ParseWaypointReferenceMapEntities` (`0x10100050`), clears entity waypoint links, and calls `RebuildWaypointSpatialGrid` (`0x10106f50`).
- **`ParseWaypointReferenceMapEntities` (`0x10100050`)** dispatches `refpoint`, `refpointcluster`, and `worldspawn` case-insensitively, storing up to 30 `referenceneis` per node (`nofneis` clamped at `0x10109f90`).
- **`SearchWaypointPathRecursive` (`0x100d1f10`)** runs recursive hop-count search (max depth `0x40`, max `0x2000` expansions, randomized neighbor order via `rand()`). Node fields: hop distance `+0xde`, search generation `+0xe4`, neighbor count `+0xfd`, predecessor pointer `+0x104`, neighbor pointers `+0x120`. Also traverses secondary moving-ground links (`+0x0c`/`+0x10`, parsed from `nmgmlinks` / `mgmlink{k} "<node_id> <frame_idx>"`) and moving-ground frame links (`+0x0d`/`+0x1c`, parsed from `nmgmframes` / `mgmframe{k} "<ax> <ay> <az> <px> <py> <pz> <state> <count> <node_id_0> ..."`, up to 4 targets per frame). `ShineNative` (`bot_logic.rs::patrol_graph`) parses all three link tables.
- **`FindBotJumpPathToTarget` (`0x100e0500`)** / **`CalculateBotJumpHeightMargin` (`0x100e0b70`)** / **`CheckBotJumpArcClearance` (`0x100e0be0`)**: fallback called by `UpdateBotIdealNavigationAndCombat` (`0x100cb570:481-514`) when neither `SearchWaypointPathRecursive` nor `FindBotLedgeDropPath` produces a path. Scans visible waypoints (256-node / 32-hop BFS) excluding ladders (`poitype == 7`) where `node.z < target.z || hasabreakaway != 0`, selects edge samples with `(abEnv_point_flags & 0xc3) != 0` closest to `goal`, checks `CalculateBotJumpHeightMargin` (`> -500.0` from node origin, `> -30.0` from launch edge to `goal` or a closer neighbor of `goal`), validates two-leg hull clearance (`[-16,-16,-30]..[16,16,30]`, `0.1s` apex step, `+18.0u` retry on start-solid/blocked end), and appends `CHANGE_BY_POINT_AND_JUMP` + landing node (+ optional goal node). Implemented in `sim.rs::find_og_jump_path_to_target` and parsed into `PatrolPoint::jump_edge_points`.
- **Observed `BotMaps/*.map` trigger annotations across shipped maps**: `trigger_hurt` (`1867`), `trigger_multiple` (`191`), `trigger_jumppad` (`125`), `teleport` (`111`), `door_trigger` (`7`), `team_cpoint` (`6`), `path_corner` (`1`).
- **Observed `envpoiflags*` values across shipped maps**: `4` (walkable floor, `1.21M`), `0` (clear, `404k`), `16` / `20` (water/liquid bit `0x10`, `272k`).
- **Shipped CTF map connectivity** (directed components from `referenceneis`):
  - `af`: `597` nodes, `71` components (largest `424`; Blue base `29` ↔ Red base `532` in `38` hops)
  - `mining`: `514` nodes, `111` components (largest `314`)
  - `dl`: `600` nodes, `206` components (largest `284`)
  - `guards`: `853` nodes, `162` components (largest `507`)
  - `locust`: `881` nodes, `379` components (largest `198`)
  - `celestial`: `411` nodes, `106` components (largest `224`)
  - `scf`: `1058` nodes, `289` components (largest `628`)

## 13. `ShineNative` Parity Notes & Fixed OG Bugs

### OG Bugs Intentionally Fixed in `ShineNative` (toggleable via `SHINE_AI_LEGACY_OG_BUGS=1` / `--legacy-og-bugs`)
Normal gameplay keeps all fixes enabled by default (`false`). For OG parity testing, pass `SHINE_AI_LEGACY_OG_BUGS=1` (or `--legacy-og-bugs` on `ShineNative --ai-trace`, `scripts/compare-ai.py`, `scripts/ai-benchmark.py`, and `scripts/verify-ai.sh`), or use `bot_logic::ScopedLegacyOgBugs::enter(true)` in unit tests, to re-enable these 10 verified OG `ShineEng.dll` bugs:
- **Elektra weapon-ID typo** (`EvaluateBotFightingWeaponScores`, `0x100b9760`): Generic evaluator writes weapon ID `6` (Hyperblaster) instead of `7` (Elektra).
- **Enemy threat-power HB/Elektra bugs** (`EvaluateEnemyThreatPower`, `0x100c11e0`): case `0x40` (HB) checks RL mask bit `0x20`, and Elektra reads `ammo[5]` (RL rockets) instead of `ammo[7]`.
- **`CheckEntityNeedsItemOrAmmo` missing-`break` fallthrough** (`0x100b7260`): cases `0x0e -> 0x0f -> 0x11 -> 0x10 -> 0x12` fall through into the Shotgun ammo cap check.
- **`OTHER_Deviation_Think` bitmask-vs-index bug** (`0x100ac8a0`): compares weapon bitmask (`1 << w`) against `enemy_critical_weapon` and indices `3 | 5` (so the `1.5x` multiplier always applies).
- **`R_Lr300_TakeItem` 2× competing-item double-count** (`0x10086230`): re-adds `(cand_fp + 1.0) * cand_pickup_score` on top of `base_score`.
- **Shotgun tier-0 eye-height normalization bug** (`0x100b0050`): subtracts `55.0` from `dir.z` *after* normalizing `dir`.
- **Rocket skill-0 gate bypass** (`0x100b2da0`): checks `skill != 0` instead of `skill < 9`, bypassing the `(9 - skill) * 0.35s` cooldown at `skill == 0`.
- **CTF Pass 2 human-closest `BaseDefender` tie-breaker** (`0x10093ea0`): disabled in legacy mode so Pass 2 assigns unassigned teammates (including human `id == 0`) strictly in OG `C_MyTeam` order (Commander = highest bot `actor.id`, sorted by `FindNearestTeamItemEntity` `0x10092b10` distance from Commander with `dz * 2.0` for bots).
- **Spawn-frame `pCurrent_waypoint == NULL`** (`RespawnClientEntity` `0x10117a80` + `RefreshBotVisibleWaypoints` `0x100e2610`): OG leaves `pCurrent_waypoint` null at spawn until the first `UpdateBotIdealNavigationAndCombat` call, leaving `nVisible_waypoint_count == 0` (`fP = -1.0` / `-5.0`) on the first `OB_FindItem` think.
- **Non-OG spatial LOS corner-cutting lookahead** (`nav_helpers.rs::advance_nav_los_lookahead`): disabled under `--legacy-og-bugs` / `legacy_og_bugs_enabled()` so bots follow the waypoint graph sequence instead of chord-cutting corners (`--legacy-og-bugs` overall `mean_dPos` dropped `487.6u -> 421.3u`, `lagMean` `298.9u -> 252.6u`).
- **OG 10 Hz `BotCmd` latching & `0.5` first-press button fraction** (`CSVPIdealBotObject::OnThink` `bot_object.cpp:135-156`, `ClientInputConsumeButtonFraction` `client_commands.cpp:323`): enabled under `--legacy-og-bugs` / `legacy_og_bugs_enabled()` so movement buttons latch at `0.10s` and newly pressed buttons halve wish speed on the first 10 Hz command; re-latches immediately on target or stop-state change matching `ThinkIdealWorldFrame` (`ideal_think.cpp:89-94`).
- **OG `mfStayIfAheadHole` (`UpdateBotAimAndMovementVectors`, [ideal_bot_steering.cpp](../decomp/src/ShineEng/ideal_bot_steering.cpp)) & partial-ground `TraceAndSlideBotStep` fallback (`ideal_jump.cpp:197-214`)**: always-on 10 Hz grounded velocity guard (`90.0 u/s` cap under `FL_PARTIALGROUND`, ahead-hole `30.0` / `20..60 u/s` left/right steering) plus horizontal-slide-then-downward probe fallback when a partial-ground downward probe starts inside a solid wall.
- **OG DOM think cadence** (`AICallback_DOM_ATTACK_ENEMY_POINTS_Think` `0x1009b150` `1.0s`, `AICallback_DOM_FREE_WALKER_Think` `0x100995b0` `1.5s`): `ShineNative` only selects a new DOM control point and compares against `best_dom_score` when the DOM think timer fires. Completing `DOM_OB_Check_Point` (`AICallback_DOM_CHECK_POINT_Check`, `ideal_assault_callbacks.cpp:469`) returns to its `parentGoal` (`DOM_OB_ATTACK_ENEMY_POINTS` / `DOM_OB_FREE_WALKER`), and `autorun` only runs on the active `mainObjective` (`ideal_callbacks.cpp:74`). None of the 5 DOM role objectives bind `GoKuda_Nito_Autorun` in `Data/Scripts/*.map`, so `OB_FindItem` keeps decaying on its `4.0s` timer (`patrol.rs:420`).
- **OG `UpdateBotMovementAndAimControls` zero-wish on total step-probe rejection** ([ideal_bot_aim.cpp](../decomp/src/ShineEng/ideal_bot_aim.cpp), `switch (choice)`): when `TraceAndSlideBotStep` rejects every candidate (`choice == -1 && fallback == -1`), emits `[0.0, 0.0]` instead of falling back to unprobed 8-way steering (fixes `cross_dm_stair_climb_does_not_turn_into_railing_and_fall`).
- **OG deviation single-tick velocity nudge & `160u` drop limit** (`OTHER_Deviation_Think` `ai_other_deviation_wip.cpp:350-485`, `GL/RL_Deviation_Think` `ideal_evasion.cpp:270-335`, `EvaluateBotDeviationStepCost` `ideal_actor_callbacks.cpp:1150`): deviation only nudges `velocity` and raises `actionButtons |= 0x800` on the decision tick without holding `wish` across the `0.3s` cooldown, and rejects jumps landing more than `160u` below takeoff origin (fixes `af_ctf_baster_does_not_backpedal_via_deviation`).
- **OG `OB_Respawn` `0.35s` spawn-boot idle window** (`CSVPIdealBotObject::OnSpawn` `bot_object.cpp:132`, `AICallback_Respawn_Check` `ai_weapon_helpers.cpp:32`): enabled under `--legacy-og-bugs` / `legacy_og_bugs_enabled()` so freshly spawned bots stay idle in `OB_Respawn` for `0.35s` before first movement integrates at `t=1.40s -> 1.50s` (legacy `mean_dPos` `350.9u -> 328.1u`, snapping 7 bot-tracks to `lag = 0.0s ± 0.1s`).
- **OG `FindItem_Think` hull-center Z (`feet + 32`)** (`ai_weapon_helpers.cpp:1338`, `ai_combat.cpp:337`, `ai_decisions.cpp:340`): `objectives.rs` passes `b.feet[2] + 32.0` into `fP` scoring (default `451.4u -> 438.4u`, `dem_dom LR300` `594.5u -> 299.7u`).
- **OG `CHANGE_BY_POINT_AND_JUMP` horizontal launch redirect** ([StepBotNavigationPath](../decomp/src/ShineEng/ideal_bot_step.cpp)): redirects horizontal velocity along `normalize_xy(next_wp - jp) * 320` at jump launch (`tmm_dom LR300` default `559.1u -> 518.3u`, legacy `528.2u -> 492.1u`).
- **OG swimming `BlockedTrace` portal insertion & `poi_type == 7` ladder classification** ([ideal_bot_step.cpp](../decomp/src/ShineEng/ideal_bot_step.cpp), `ideal_bot_obstacle.cpp:62-160`, [ideal_path_transitions.cpp](../decomp/src/ShineEng/ideal_path_transitions.cpp)): enables env-portal insertion while swimming (keeping `NearDrop`/`MidpointDrop` land-only), classifies ladder waypoints via RMP `poi_type == 7` instead of `CONTENTS_LADDER` box overlap, and fixes the `Guards (CTF)` submerged pier/ladder freeze (legacy `335.8u -> 333.8u`, `lagMean` `241.5u -> 240.2u`).
- **OG `freewatersurface` (`CWaypointNode::navFlags`)** (`waypoint_nodes.cpp:97, 366, 659`, `ai_weapon_helpers.cpp:412`): parsed into `PatrolPoint::free_water_surface` and gates `AICallback_Swimming_Think` upward-swim jump (`if (!currentWaypoint || currentWaypoint->navFlags)`).
- **OG `R_BaseOrgCtrl` underwater item scoring penalty** (`ai_item_scoring.cpp:586-596`): checks `item_has_water` + `!item_free_water_surface` (instead of `has_breakaway`) and applies `-100`, `-300` (`!in_water`), `-400` (`!navFlags`), `-50` (`!same_refpoint`), and `-(dist.min(500) - 100) * 10`; per-bot overrides (`Baster`/`Mario`/`Lr300`/`Ron`/`Gregor`) remain without water penalty (`ai_decisions.cpp:1767`, `ai_combat.cpp:431, 471`).
- **OG `CHANGE_BY_POINT_AND_FLY` drop-point tracking and takeoff rules** (`StepBotNavigationPath`, `UpdateBotMovementAndAimControls`, `UpdateBotAimAndMovementVectors`, `HasBotReachedPathDescriptor`): stores `nav_fly_point`, skips step-probe / stay-ahead-hole / portal insertion / LOS lookahead on the active fly point, and blends takeoff horizontal velocity toward `next_wp` (fixes `tmm_dom LR300` falling into the `z = -709` pit).
- **OG portal-insertion previous-entry guard** (`CheckBotNavigationObstacleAndTrace`, `ideal_bot_obstacle.cpp:72`): skips re-inserting portals when `active_nav_path[cursor - 1]` is already an off-graph portal (`find_node_near(..., 16.0).is_none()`), preventing duplicate portal spam up to the 60-node cap (`dl_ctf_2v2 LR300` legacy `578.5u -> 488.9u`).
- **OG `FindItem_Think` `+3.0s` deferral while `OB_TakeItem` is active** (`ai_weapon_helpers.cpp:1244-1248`, `ai_combat.cpp:188-192`, `ai_decisions.cpp:210-214`, `ideal_weapon_decisions.cpp:192-265`): keeps pursuing an active valid pickup until `TakeItem_Check` ends it (or `DOM_S_Check_Point` preempts it) instead of switching pickups mid-run on timer expiry (`Orcstone_dm LR300` legacy `211.3u -> 69.9u`).
- **`C_EnemyState.points[0]` zero-initialized unseen-enemy ghost danger bug** (`AICallback_C_EnemyState_Init`, `ideal_actor_callbacks.cpp:624-647`, `AICallback_Lr300_FindItem_Think`, `ai_combat.cpp:249-291`, `AICallback_Mario_FindItem_Think`, `ai_decisions.cpp:265-305`): OG computes item danger `d` from `C_EnemyState.points[0]`, which starts at `(0, 0, 0)` until an enemy is first spotted. Default mode skips unseen enemies (no wallhack and no `(0, 0, 0)` ghost danger zone); `--legacy-og-bugs` emulates `[0, 0, 0]` (`enter_dm LR300` legacy `638.4u -> 206.9u`, `Cross_dm LR300` `476.5u -> 222.4u`, overall legacy `333.8u -> 300.2u`).
- **Yaw-jitter overwrite bug** (`UpdateBotMovementAndAimControls`, `0x100d03d0`): OG writes the second `rand()` call to pitch jitter (`+0x13e0`) instead of yaw jitter (`+0x13e4`). `ShineNative` applies independent pitch/yaw jitter components (not modeled in the legacy toggle).
- **Disconnected `refpoint` graph trapping**: `SearchWaypointPathRecursive` (`0x100d1f10`) searches forward from the bot's nearest `refpoint` and can get trapped in small disconnected components (71 on `af`, 206 on `dl`, 379 on `locust`). `ShineNative` runs reverse Dijkstra from `goal_idx` with a `.take(32)` same-floor start-node search (`sim.rs::domination_next_waypoint_goal_with_los`) so bots always pick the nearest *connected* same-floor start node and never stall underneath overhead pickups.

### Intentional Non-OG Behavior Patches in `ShineNative`
- **CTF Pass 2 human-closest `BaseDefender` tie-breaker** (`src/engine/ctf.rs::CtfMatch::assign_role_with_ratios`): OG `AICallback_CTF_Commander_Think` (`0x10093ea0`) iterates unassigned teammates in `C_MyTeam` order with no initial spatial preference for human player `id == 0`, relying on `CTF_TeamInfo` `slot + 0x7e` stickiness once roles are assigned. Because `ShineNative` does not run a separate `Commander` bot entity emitting `CTF_Im_Commader` orders, Pass 2 initially places a human teammate closest to own flag stand into `BaseDefender` (and defers them during `Carrier`) so both AI teammates push out when the human defends base; Pass 1 then keeps roles sticky with no radius check.
- **Default `bot_skill` = `0` (Easy)** (`src/frontend/sdl3_window/settings.rs`): `bot_skill` defaults to `0` to match observed fresh-install OG behavior (`GLRB` radio button index). Static verification of the `SingleGame` INI default inside `Shine.exe` remains unverified.
- **Navigation reverse-Dijkstra wrapper** (`src/frontend/map_view/sim.rs::domination_next_waypoint_goal_with_los`): replaces OG forward `SearchWaypointPathRecursive` (`0x100d1f10`) to avoid getting trapped in disconnected `BotMaps/*_rmp.map` islands and overhead-pickup stalls.
- **Idle `BaseDefender` isolation** (`src/frontend/map_view/sim_bots.rs`): sets `ctf_base_defender_idle` when `OB_FindItem` returns `None` so defending bots do not fall through to generic `patrol_graph` / `patrol_spawns` wandering.
- **Unreachable-component item skip (`ReverseDijkstra` mode only)** (`src/frontend/map_view/sim_bots.rs::find_best_item`): OG `AICallback_FindItem_Think` (`0x100b7c90`) still scores items outside the 256-node BFS cache via its `else` branch (which boosts lower-Z items via `clamp(((bot.z - 100) - item.z) * 0.006, 0, 3.072)` so bots can drop off isolated high ledges such as `enter` cluster 15). `ShineNative`'s default `SHINE_AI_PATHING=og` mode matches OG verbatim and does not skip them. Under `SHINE_AI_PATHING=dijkstra`, items absent from `visible_wp_cache.hops` are skipped when the BFS completes below the 256-node cap (`4..256`) so reverse Dijkstra does not route across a wall.
- **Stuck-progress & overhead-stall tracking** (`src/frontend/map_view/sim_bots.rs`): measures `moved_toward_wp` during unstuck strafing (`stuck_time >= 0.75`) so sliding sideways along a wall cannot oscillate `stuck_time` around `0.74 <-> 0.76`, advances `stuck_time` when standing directly underneath/above an unreachable `active_pickup_target` or `trace_wp` (`d_xy <= 24.0 && dz > 80.0`), gates grounded `vertical_ride` on `waypoint_on_lift` so bouncing on a static curb cannot decay `stuck_time`, hops at `stuck_time >= 0.85` only when both perpendicular strafes are blocked, and falls back to backing out (`-wish`).
- **Immediate pickup availability vs. OG `C_ItemState_Think` 5s stale-cache bug** (`0x100a55b0`, `0x100a5390`, `0x100b7520`): in OG `ShineEng.dll`, `AICallback_C_ItemState_Think` only refreshes `C_ItemState` float slot 1 (predicted respawn time) every `5.0 + jitter` seconds, so bots keep `OB_TakeItem` active on an empty pad after picking up an item until `TAKEITEM_END_ITEMRESPAWN_TOO_FAR` (`> 4.0s`) fires (e.g., `enter_dm Baster` camps the empty `weapon_grenadelauncher` pad for `4.7s` from `t=5.60..10.30`). `ShineNative` updates item availability immediately.

### Implementation Architecture Note
All five shipped bot scripts (`baster.map`, `Gregor.map`, `Lr300.map`, `mario.map`, `ron.map`) share the same 186–189 entity skeleton (`AI_Ideal_Objective`, `AI_Ideal_Rule`, `AI_Ideal_Instruction`, `AI_Ideal_Sentence`, `AI_Ideal_Circumstance`) and differentiate bots through `&*` parameter overrides on `OB_OTHER_Deviation`, `C_EnemyPredict`, and `OB_FightingPros` plus registered C++ procedure names. `ShineNative` parses the scripts, builds `InstructionEventRouter` subscriptions, extracts `BotIdealProfile` and `FightingProsParams`, and runs the equivalent behaviors directly in Rust (`bot_logic.rs`, `ctf.rs`, `sim_bots.rs`) rather than dynamically instantiating `CIdealObject` nodes per tick. **Note:** the previous statement that no behavioral parity gaps remain was written before discovering the `.data` AI callback registration table in §14 below.

## 14. Hidden AI Callback Registration Table (`0x1017d280..0x1017d9a0`)

The [built-in procedure table](../decomp/src/ShineEng/builtin_ai.cpp)
contains 152 named entries and a null terminator at `0x1017d9a0`. All 144
distinct callback addresses have function entries in the ShineEng inventory.
Each 12-byte record holds a name pointer, a callback pointer and a 16-bit
hash initialized to zero, followed by two bytes of alignment.

`ResolveIdealCallback` (`100e7210`) checks the dynamic registry,
then the cached entry for the name's eight-bit hash, then the table.
It checks both hash and case-insensitive name. If the first scan fails,
it computes hashes as it walks the table again, stopping at the first
match. `FindOrCreateNamedAIProcedure` (`100d2730`) also caches the matching
entry. Matching the table verifies the pointers independently of the
callback implementations. The resolver returns a code pointer, while
`FindOrCreateNamedAIProcedure` returns a `CIdealProcedure` instance.
`Invoke` (`0x100eb630`) clears the result and text, then calls the pointer
at `+0x78` for procedure type 1 if present. It passes the caller, an
optional argument and the procedure itself. Individual registered
functions vary in how many arguments they consume.

- **`0x1017d280..0x1017d657` — 82 per-bot AI callbacks** (`Baster`: 16, `Mario`: 17, `Lr300`: 17, `Ron`: 16, `Gregor`: 16):
  - `R_*_BaseGetItem`: `Baster` `0x100790a0`, `Mario` `0x1007f4e0`, `Lr300` `0x10085e60`, `Ron` `0x1008b4d0`, `Gregor` `0x10091190` *(all 5 created & saved in Ghidra; `Baster` and `Lr300` ported to `bot_logic.rs`)*.
  - `R_*_BaseOrgCtrl`: Lr300, Ron and Gregor share `0x1008c500`.
  - `R_*_Fighting_Control`: Baster, Lr300, Ron and Gregor share `0x1007a380`; Mario uses `0x10080850`.
- **`0x1017d658..0x1017d79b` — 27 Assault (`ASS_*`) callbacks**: `ASS_Main_Check` shares `0x1009ca20` with `EE_Main_Check`.
- **`0x1017d79c..0x1017d99f` — 43 ambient / easter-egg (`EE_*`) callbacks** (`EE_Main_*`, `EE_WOMAN_*`, `EE_MAN_*`).

The only other contiguous `(const char *, void *)` table found in `.data` is the 30-entry 8-byte entity spawn table at `0x10173148..0x10173238` (starting at `player_start`).

## 15. 322-Callback Audit Completion & Milestone 10 Verification

All **322** AI callbacks registered in `Bin/ShineEng.dll` (SHA-256 `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`) were audited against `.cache/ghidra/ShineEng/<va>.c`:

- **Phase 1 — Implemented missing callbacks (`acbfbc7`, `73021f9`):** `OriginControl`, `Landing`, `SlimPolish` (`Check`/`Think` + `trigger_hurt` detour), `Say`, `C_EnemyState`, per-bot `R_*_BaseGetItem`/`TakeItem`/`BaseOrgCtrl`/`Fighting*`/`FindItem_Think`, Assault (`ASS_*`), Domination (`DOM_*`), and `OB_Walk` / `BaseDefender` arrival / lookahead Z-band fixes.
- **Phase 2 — Behavioral & formula parity fixes:**
  - **Milestone 7 (`a43ab83`):** unified weapon selection (`select_combat_weapon_with_rules`), Supersonic ammo-slot fix (`ammo[6] > sonic_shot_size`), parallel `.max()` weapon cooldowns, Elektra interval, tier-0 burst/pause, aim-dot thresholds, Supersonic `< 10 deg` gate, projectile lead & post-LOS suppression parity, `rocket_fire_blocked_for_safety(on_ladder, los_lost)`, removed `1600u` cutoff, full `S_Respawn` reset, `slim_polish_trigger_hurt_detour` + `OB_Walk` Z-band.
  - **Milestone 8 (`d989162`):** `BotEnemyState`-driven `R_FightingPros`/`Duel`, `R_Fighting_Control` Generic `+400.0`, `R_*_Fighting` human-switch & frag-scale/hysteresis fixes, `is_bot_airborne_or_falling` for `R_Baster_BaseOrgCtrl`, `Mario_FindItem_Think` & `find_item_enemy_proximity_score`, `R_*_FightingEvas` early returns, per-bot `R_*_TakeItem`, `pickup_kind_to_og_item_id`, `Lr300` case `0x19` `+1400.0`, `enemy_unseen_time`, unneeded-item penalty, medipack/hurt checks, `TakeItem_Check` `30s` timeout, and `Walk_GetTargetsFild`/`Walk_Check` parity.
  - **Milestone 9 (`04cc052`):** `ctf_state_idx` (`0..3`), uncapped Pass 1 & stateful `ASS_Commander_Think` (`0x1009cf00`), `ctf_base_defender_enemy_score_delta`, `ctf_take_item_score_delta`, `CTF_Carrier_Check` `dist3_to_stand`, live `chasing_flag_within_800`, `DOM_OWNER_DEFENDER_*` & `dom_free_walker_point_score` parity, `deviation.rs` (`enemy_critical_dist`, `safe_landing` liquid mask, `dirs[2]`, `has_breakaway`, `choice == 3`, GL/RL projectile dodge sub-sampling), `compute_og_recursive_path_steps` OG `0x1010d8ea..0x1010d91b` `trigger_hurt` transition rule, per-tick `AICallback_SlimPolish_Check` (`0x100c0710`), and `BaseDefender` idle leash return.
- **Trivial OG no-ops (9 callbacks):** `0x100041f0` `ret` stubs.
- **All 43 Easter Egg (`EE_*`, `0x1009fcf0..0x100a4760`) callbacks implemented** in `src/engine/ee_logic.rs` and wired into `src/frontend/map_view/sim_bots.rs` / `movement.rs` (gated on `sv_GameType == "sex"` and `|Developer - PI| < 0.0001` via console commands `sv_gametype`/`developer` and `ShineNative --ai-trace --mode sex --developer <f32>`), including `EE_Main_Think`/`Init`, `EE_R_LOVE_Process`, `EE_WOMAN_*` (`Control`, `Process`, `Go`, `Wait`, `Play`, `DrinkingDeer`, `Monika`, `Skheta`, `BackSkheta`), `EE_MAN_*` (`Control`, `Process`, `Go`, `Play`, `Deer`, `Bill`, `Skheta`), `EvalTrigWeightCurve`, `GrantPlayerFullWeaponsAndAmmo`, `CheckBotPlayerWomanModelAndMarkObjectives` (preserving the `.SMD`-strip quirk on `"robo.smd"`), `Say_event_entry` `"FUCKME"` (`rand > 0.9`, parsed from `.ini`), and `LR300` gibs on `MANPROCESS_END_ORGASM` (particles/sound without killing the bot). Key parity invariants vs `ShineEng`: per-actor shrunk hull collision (`nHullRadius` `4/5/13/14`, `nHullMinZ` `-20..0` lifting `feet[2]` in `Skheta`/`BackSkheta`, never disabling actor collision), full navigation (ladders, jump paths, triggers, stuck recovery) during `Going`, per-tick `bot.anim.step` with negated `bot.aim_pitch` for `ClientUpdateWaistAndTorsoAim` (`Waist[1] = Neck[2] = -viewAngles[0] * 0.75`), OG oscillator slew rates, uniform 4-way `ChoosePlayAction`, hiding the held weapon on `ps->stats[2] = 13` (`ammo_cells`), pain voice (zero knockback under `FL_NO_KNOCKBACK = 0x40000`, `DrinkingDeer` clearing `painDebounceTime`), and unpaired/cooldown bots continuing to roam without combat.
- **`OB_Walk` `NOT_MAIN` & `S_Walk` cadence parity (`0x100bb420`, `0x100b7c90:117`, `0x1007b350:106`, `0x10081800:98`, `0x10096c60:74-91`):** taking over navigation clears `bot.patrol_target`, and starting a new `OB_Walk` requires `OB_FindItem` think cadence (`ran_find_item_think || find_item_think_timer <= 0.0`) and `dist3(bot, own_stand) <= 200.0u` when `BaseDefender` is active (keeping `nav_handled = true` so it never falls through into legacy `patrol_spawns`).
- **Preserved intentional OG bugfixes:** Elektra weapon ID `7` (not `6`), HB/Elektra threat-power slots, Shotgun eye-height fix (`0x100b0050`), RL skill-0 cooldown fix (`0x100b2da0`), yaw jitter overwrite fix (`0x100d03d0`), CTF Pass 2 human-closest `BaseDefender` tie-breaker & single-commander design, no 2× double-count on `R_Lr300_TakeItem`, clean match in `check_entity_needs_item_or_ammo`, native weapon indices in `OTHER_Deviation_Think`, real `item_dist` in `R_*_FightingPros`/`Duel`, and `NavPathMode::OgFastTrace` default (`ai_fasttrace = 1`, `ai_besttrace = 1`, matching PE `.data` `0x1017d240` / `0x10186128`).
- **Milestone 10 verification results:**
  - Unit tests (`SHINE_TEST_DATA_DIRECTORY=../NMG/HTT/Data cargo test -p shine-launcher --lib`): **748 passed, 1 failed (pre-existing `airborne_acceleration_and_gravity_are_applied_to_player` in `step_player`), 11 ignored**.
  - `cargo test -p shine-launcher --test native_launch`: **3 passed, 0 failed**.
  - `python3 scripts/ai-benchmark.py --build` (`--duration 12.0 --rng const:16383`, 9/9 scenarios, 0 errors, 22 bot-tracks): **overall `mean_dPos = 714.5u`** (vs `705.0u` baseline, `+9.5u`), `af_ctf` **`postDiv = none`** (`Baster = 303.4u`, `LR300 = 764.4u`).
  - Release `ctf_base_defender` tests: **3 passed, 0 failed** (including 3/3 debug runs of `ctf_base_defender_on_af_does_not_oscillate_for_30s`).
  - 8-map release soak (`af,Cross,enter,dem_dom,tmm_dom,blade,konst,scf`): **1 passed, 0 failed** (`12.38s`).
  - Release builds: Linux (`cargo build --release --bin ShineNative`) and Windows (`cargo build --release --bin ShineNative --target x86_64-pc-windows-gnu`) both succeeded.
