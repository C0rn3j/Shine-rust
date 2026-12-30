# CD audio reverse engineering

### CD audio: behavior and folder-backend handoff

Static analysis of the selected `Bin/ShineEng.dll` only. No CD, MCI device,
folder player, or runtime playback was tested. The sound effects/music backend
also has separate `s_MusVolume` and format settings; it must not be assumed
to be the CD player.

**Entry points and call sites**

The [MCI implementation](../decomp/src/ShineEng/cd_audio.cpp) indexes
the remap table before validating the mapped track number. It checks
the track type and length before deciding whether the same track is
already playing. A successful start at zero volume immediately pauses.

| Address | Observed role |
|---|---|
| `1012bfd0`, `1012c010` | Open and close the disc tray |
| `1012ca90` | Initialize MCI CD device and register `cd` command |
| `1012c050` | Query ready status and number of tracks |
| `1012c150` | Play mapped track, optionally looping |
| `1012c340`, `1012c3a0`, `1012c400` | Stop, pause, resume |
| `1012c490` | Parse `cd` console command |
| `1012c880` | Handle MCI completion notification |
| `1012c940` | Per-frame volume changes and zero-volume pause/resume |
| `1012d080` | Shutdown and restore captured CD mixer volume |
| `1001da7d` | Choose gameplay track during game-context loading |
| `1001f46d` | Server-message opcode `0x12`: pause or resume CD playback |
| `1013c87c` | Stop playback during `ClearGameMemory` |
| `10039a56` | Queue `cd play 2` on the one-time initial menu path |
| `10038e70` | Queue `cd stop` on the successful mission-result path |
| `10028350` | Sound settings slider updates `s_cdvolume` |

`MciHandlePlaybackNotification` has a direct call at `101315bb`, currently
outside any defined Ghidra function. The function-boundary issue was not
repaired; this is consistent with the window notification path, but its full
dispatcher was not reconstructed. `MciInitializeCdAudio` is called during
application initialization; `MciUpdateVolumeAndPlayback` is called from the
main frame function `1013d710`.

**State and startup.** The singleton starts at `103b19b8`.
`ShineCdAudioStatePartial` in Ghidra records the observed 0x88-byte layout:
`+00` disc valid, `+04` playing, `+08` was playing/paused, `+0c` initialized,
`+10` enabled, `+14` loop, `+18` last observed volume, `+1c` 100-byte track
remap, `+81` current mapped track, `+82` maximum track, and `+84` MCI device
ID. The bytes at `+80` and `+83` are unknown. Labels describe actual accesses,
not necessarily source field names. Init returns -1 immediately for
`-nocdaudio`; otherwise it opens `cdaudio`, sets MCI TMSF time format, creates
the identity remap for indices 0–99, sets initialized and enabled, and queries
disc readiness and track count. If the query fails it clears disc-valid and
enabled, but still registers `cd` and returns success after setup. Thus a
replacement must account for the original no-disc gating, not merely intercept
the play call. TMSF setup failure closes the device and returns -1.

**Playback.** The `__thiscall` play routine receives a track and loop flag on
the stack and returns with `ret 8`. It takes the low byte of the requested
track, reads the remap table, checks that the mapped track is between 1 and
the reported maximum, asks MCI if it is audio, then queries its length.
MCI_PLAY uses `FROM|TO|NOTIFY`, from the beginning of that track to its
reported end, with the application window as callback. If already playing the
same *mapped* track, it returns without changing its loop flag; otherwise it
stops the current playing track first. Upon success it stores the mapped
track, requested loop flag, and playing state; if the last observed volume is
zero it immediately pauses.

The MCI notification handler ignores other device IDs. Successful completion
clears playing and, when looping, calls play with the **stored mapped track**
and loop=1. Consequently a non-identity remap is applied a second time at
each loop boundary. Aborted/superseded notifications are ignored; failure logs,
stops, and invalidates the disc. Reproducing double-remapping is a compatibility
choice, not a requirement for a safe new backend.

Pause sends MCI_PAUSE, clears playing, and copies the old playing flag to
`was_playing`, even on a reported MCI error. Resume requires enabled, valid,
and `was_playing`, then issues MCI_PLAY with `NOTIFY|TO` (flags `0x9`);
although it fills `dwFrom`, FROM is not set. Thus the intended continuation is
from the device's current position until the next track boundary. Resume sets
playing but does not clear `was_playing`. Stop only acts when enabled **and
playing**; a stop while paused is therefore a no-op in this implementation.
These quirks should be explicitly decided and tested rather than inadvertently
treated as ideal player semantics.

**Automatic selection and commands.** On game-context load, if disc-valid and
maximum track > 1, the client locally chooses
`rand() % (maximum_track - 1) + 2` and requests looping playback. It is not a
track number supplied in that game-context message. The initial menu queues
one-shot `cd play 2`; successful mission completion queues `cd stop`. Server
opcode `0x12` reads one byte: nonzero pauses, zero resumes. The code at these
sites does not prove a separate server-selected CD-track protocol.

The `cd` subcommands are `on`, `off`, `reset`, `remap [#...]`, `close`,
`play #`, `loop #`, `stop`, `pause`, `resume`, `eject`, and `info` (case
insensitive). `off` stops if playing then disables; `on` enables. `reset`
enables, stops if playing, resets identity mapping and queries the disc.
`remap` without numbers prints nonidentity entries 1–99; with numbers it maps
consecutive logical indices from 1. `close` closes the physical tray; `eject`
stops, opens it, and clears disc-valid. Other commands after `close` first
require a valid disc or a successful query. Playback values pass through
`atoi` then byte conversion. `remap` writes and play's initial table lookup do
not visibly enforce the 100-entry bound: validate both in any replacement.

**Volume.** `s_CDVolume` is registered by `SoundRegisterConsoleVariablesOnce`;
its built-in default string is `1`, and the UI accesses the same variable
case-insensitively as `s_cdvolume`. The frame updater compares its numeric
value with state `+18`; transition to zero pauses and transition from zero
resumes. It initializes last volume to -2 to force an update. Separately, if a
Windows mixer CD source/volume control was found, it sets that physical mixer
control, with the assembly multiplying the float by 65535 before conversion;
it captures the original normalized value for shutdown restoration. If mixer
control is unavailable, the nonzero volume is not otherwise applied by this
MCI path, though zero still pauses. Folder playback should apply gain to its
own stream and must not alter the system CD mixer.

**Implementation boundary / decisions still needed.** A replacement needs
initialization and a virtual track catalog, command handling/remapping, direct
play calls, stop/pause/resume, completion/loop handling, per-frame cvar
updates, cleanup, and the disc-valid/max-track values read directly by the
client. Hooking MCI_PLAY alone does not satisfy these dependencies. Choose and
document a folder, supported codecs and deterministic mapping of physical
track numbers to files; none is specified by the original CD implementation.
The game's random range assumes a contiguous `2..max` catalog, so sparse files
need an explicit policy rather than silently pretending all tracks exist.
Handle missing or unreadable files gracefully, bound remapping, and decide
whether to preserve or fix the paused-stop and double-remap quirks. Verify
calling conventions, exact hook bytes, rebasing and cleanup before patching.
The checked extracted installation contained no `.ogg`, `.mp3`, `.flac`,
`.cue`, or `.iso` files; this is not proof that the original CD had no audio.

The user selected `Data/Music/track02.ogg` through `track08.ogg`; track 1
has no file. `src/music.rs` decodes Vorbis and `src/music_windows.rs` connects
the selected engine's CD-audio entry points to Windows output. Hook
installation has been tested in Wine; audible output and interactive game
behavior remain unverified. Sparse catalog selection can choose a missing
track; failure is logged. The decoder buffers the complete track in memory.
