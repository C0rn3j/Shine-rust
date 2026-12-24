# SMA — binary model animation

All 14 local files use [SPCK v1](README.md#spck-v1) with the seven entries
below. `MAHeader` in `models/pistol/pistol.sma` reads `Model Animation\0`
followed by `f32` 1.0. The [reader](../../src/renderer/formats/sma.rs)
checks the 20-byte length and the float at `+16`.

| Entry | Stride | Fields in order |
|---|---:|---|
| `MAActions` | 40 | Name (32 bytes), track count, first track, parameter count, first parameter |
| `MABones` | 6 | Bone name index, key count, first key |
| `MABoneNames` | 32 | Bone name |
| `MAKeyFrames` | 32 | `+0` frame (`i16`), `+2` two unresolved bytes, `+4` flags (`u32`), `+8` rotation and `+20` translation (`f32[3]` each) |
| `MAParams` | 72 | Name (32 bytes), type byte at `+32`, `u32` data offset at `+36`; other bytes unparsed |
| `MAParamData` | variable | Parameter values addressed by byte offset |

Names are NUL-terminated. Counts and first indices in actions and tracks
are signed 16-bit fields. Follow an action's track range into `MABones`,
then resolve each name and slice its keys by record index. Bind tracks to
[SMD](SMD.md) bones by name. `pistol.sma` has one 40-byte action and
300 decoded bytes of tracks, giving 50 tracks.

For `FrameTime`, the reader accepts type 0 or 1 and reads a finite positive
`f32` from `MAParamData`. The text counterpart is [SMS](SMS.md).
Seven local files also contain `MAAliases` and six contain `MAAliasGroups`;
`parse_actions` does not interpret those sections.
