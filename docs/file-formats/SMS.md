# SMS — model scripts

`models/**/*.sms` includes action scripts and alias scripts. A model's
[TXT descriptor](TXT.md) can name separate files for these roles.
The [Rust readers](../../src/renderer/formats/sms_animation.rs) handle
subsets of the two dialects. `;` starts a line comment.

## Actions

Minimal example based on `models/rlauncher/rlauncher.sms`:

```text
.StartScript
Version (1.00)
.Action 'rlauncher'
(
  Input ( Var 'FrameTime' ( 0.033 V0 ) )
  Bone '_r_shoulder'
  (
    Keyframe '0' ( Trans (0 0 0) Rot (0 0 0) )
    Keyframe '1' ( Rot (0.676161 -0.402960 0.461143) )
  )
)
.EndScript
```

An action declares a positive frame interval in seconds and named bone
tracks. Key numbers are frame indices. `Rot` and `Trans` each take three
numbers. A missing component inherits the last vector for that component
on the **same track**, initially `(0,0,0)`. The action reader accepts
ASCII, up to 256 actions, 128 tracks per action and 200,000 keys total.
See [SMA](SMA.md) for the binary representation of tracks.

## Aliases and groups

`Alias 'name' = bone` maps a logical name to an [SMD](SMD.md) bone.
An `Aliases` block may also contain groups, as in `models/Cartridge.sms`:

```text
Aliases
(
  Group
  {
    Alias = Body
    Bone = _Joint1
    Bone = Body
  }
)
```

Keep the line breaks around group braces for the native parser. Groups
are numbered in file order. The reader accepts up to eleven and assigns a
bone to the last group listing it. It compares bone names case-insensitively
up to the first `+` or `-` in the model name and requires a unique match.
