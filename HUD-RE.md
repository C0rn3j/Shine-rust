# HUD and UI static analysis

Target: `Bin/ShineEng.dll`, SHA-256
`0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`.
Names describe inferred behavior, not recovered source symbols.

## Fifty-function review

The following 29 previously unnamed functions were renamed in Ghidra:

| Address | Inferred name |
|---|---|
| 1001fa20 | ClientInitializeHudResources |
| 1001fab0 | ClientInitializeHud |
| 1001fb30 | ClientHudSetField08 |
| 10020f50 | ClientDrawHudAndHandleMenus |
| 10021080 | ClientDrawDemoAndConnectionStatus |
| 10021610 | ClientDrawVelocityGraphs |
| 10021860 | ClientDrawFrameTimeGraph |
| 100219d0 | ServerDrawClientMessageGraphs |
| 10021da0 | ClientDrawCrosshair |
| 10022140 | ClientDrawTargetPlayerNames |
| 10022430 | ClientDrawStatusHud |
| 10023580 | ClientDrawFormattedLargeHudNumber |
| 100237c0 | ClientDrawFormattedSmallHudNumber |
| 100239d0 | ClientLoadWeaponHudIcons |
| 10023a70 | ClientDrawCurrentWeaponHudIcon |
| 10023b30 | ClientTranslateChatInputKey |
| 10023b70 | ClientDrawAndHandleChatInput |
| 10023e20 | ClientDrawTimedHudAndTeamIndicators |
| 10024790 | ClientDrawAndHandleTeamJoinMenu |
| 10024fd0 | NameTableGetEntryIfInRange |
| 100261f0 | ConfigWriteFormattedInteger |
| 10026240 | ConfigWriteFormattedFloat |
| 10026290 | UIChoiceSetFromInvertedConsoleVariable |
| 100262e0 | UIChoiceSetFromConsoleVariable |
| 10026330 | UIChoiceWriteConsoleVariable |
| 10026350 | UIChoiceWriteInvertedConsoleVariable |
| 10026bc0 | UIBuildLabelFromConfig |
| 10026e40 | UIBuildWrappedTextScrollbarFromConfig |
| 10027120 | UIBuildModalMessageDialog |

The remaining 21 were reviewed and commented but remain unnamed:
`1001bdc0`, `1001c770`, `1001cd60`, `1001fad0`, `1001fb40`, `10021280`,
`10022ff0`, `10025b20`, `10025e20`, `10026040`, `10026050`, `10026080`,
`100260a0`, `10026110`, `10026150`, `100261c0`, `100264b0`, `10026810`,
`10026f10`, `10027010`, and `10027660`. Several have ambiguous roles or
unreliable stack reconstruction. `100260f0` was inspected but excluded from
the 50 because its earlier analysis was already recorded in Ghidra.

Ghidra type `HudViewportRectPartial` captures the four-word viewport rectangle
constructed by `10020f50`; the width and height are consumed at offsets +8
and +12 by graph and HUD routines. The positional names are inferred.

The two formatted number renderers call `vsprintf` on fixed local buffers.
The chat handler builds `say`/`say_team` commands; empty-input backspace and
command escaping merit separate investigation. These static observations do
not establish reachability of an overflow or an exploitable vulnerability.
