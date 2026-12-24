# SCR — game rules and campaign tasks

`Scripts/` contains `SingleRules.scr`, `DMRules.scr`, `TeamRules.scr` and
`CTFRules.scr`. The [engine rule table](../../src/engine/runtime.rs)
also selects `CTFRules.scr` for Domination and Assault. Files run from
`.StartScript` to `.EndScript`. Named blocks use single quotes.

| Block | Delimiters | Contents |
|---|---|---|
| `.ModGame 'Arcade'` or `'Tactical'` | `( … )` | Numeric assignments for damage, kick, spread, pickups and other gameplay settings |
| `.Profile 'name'` | `( … )` | `ModGame = name` and optional `Vars ( … )` with limits |
| `.Task 'name'` | `{ … }` | Mission map, profile, mode, text references and bot lists in `SingleRules.scr` |

For example, the following abridged mission selects the Arcade settings
through its profile:

```text
.Profile 'Mission1'
(
  ModGame = Arcade
  Vars (FragLimit = 10)
)
.Task 'Mission1'
{
  Map = Enter
  TaskType = Team
  Profile = Mission1
  Description = Enter.txt
  DescMap 'Entering to Trial'
  BotEasy 'Mario t=1 s=9 m=lr300 n=Instructor c=1'
}
```

Resolve `Map` under `Maps/` as [SLV](SLV.md). Preserve repeated `BotEasy`,
`BotMedium` and `BotHard` lines: each adds a bot at that difficulty. The
first token identifies a [bot script](MAP.md); `t`, `s`, `m` and `n`
specify team, skill, model and name. The sample also carries `c`, apparently
a color selection. `DescHistoric` and `WinText`
also name text resources.

See the native [mission and profile parser](../../src/frontend/sdl3_window/settings.rs)
and [weapon rule assignments](../../src/frontend/map_view/weapon_rules.rs).
