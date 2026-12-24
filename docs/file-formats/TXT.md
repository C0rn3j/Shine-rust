# TXT — model descriptors and map rotation

Two structured Shine formats share this extension. Mission descriptions
referenced by [SCR](SCR.md) are ordinary text and use neither grammar.

## `models/<model>.txt`

An [SMD](SMD.md) sidecar can select shared animation and alias resources
using extensionless basenames. For example:

```text
FileAnim  = PlayerAnim
FileAlias = BasterAlias
```

`FileAnim` selects animation data (see [SMA](SMA.md) and [SMS](SMS.md)).
`FileAlias` selects the sibling [SMS](SMS.md) defining aliases and groups.
Either key may occur alone. In the 29 local descriptors, `FileAnim` occurs
28 times and `FileAlias` 11 times.

The [descriptor reader](../../src/renderer/formats/sms_animation.rs)
accepts up to 4096 ASCII bytes, strips `;` comments, trims both sides
of `=`, and matches keys case-insensitively. A requested key must occur
once and contain 1–64 letters, digits or underscores. Paths and file
extensions fail this check.

## `Maps/maps.txt`

The local rotation file contains repeated `Map` blocks in order. The
outer `Map` introduces a record and the inner `Map` names a level:

```text
Map
{
  Map = refinery
  GameType = DM
  Profile = Arcade
  Vars
  {
    FragLimit = 5
    TimeLimit = 10
  }
}
```

Later records omit `Vars`, `Profile` or even `GameType`. The file alone
does not establish which defaults apply when a setting is absent.
