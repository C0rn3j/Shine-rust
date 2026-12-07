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

## Menu, browser and configuration review: 50 functions

Static analysis, same DLL identity as above. The following 32 previously
unnamed functions were renamed; these are inferred names, not original symbols:

| Address | Inferred name |
|---|---|
| 10027ce0 | UIBuildConsoleWindow |
| 10029090 | UIAppendAllocatedStringToList512 |
| 1002a890 | UIShowPrimaryControlBindingsPage |
| 1002b5b0 | UIBuildControlsSettingsWindow |
| 1002cb10 | UIRefreshSinglePlayerMissionSelection |
| 1002ccd0 | UIBuildSinglePlayerMissionWindow |
| 1002d060 | UIServerBrowserConnectLocalEntry |
| 1002d350 | UIServerBrowserRefreshLocalList |
| 1002db30 | UILoadBotDefinitions |
| 1002e1c0 | UIUpdateServerMapPreview |
| 1002e300 | UIUpdateSelectedBotPreview |
| 1002e540 | UIBuildAddBotWindow |
| 1002ef90 | UIBuildNewServerWindow |
| 1002ff70 | UIServerBrowserUpdateMasterRows |
| 10030190 | UIServerBrowserSelectLocalTab |
| 10030250 | UIServerBrowserSelectMasterTab |
| 100307f0 | UIServerBrowserConnectMasterEntry |
| 100309d0 | UIRefreshDemoFileList |
| 10030cb0 | UIBuildDemoWindow |
| 10030e80 | UIBuildMultiplayerBrowserWindow |
| 10031580 | UIBuildInGameMenuWindow |
| 10032390 | UILoadRendererOptionsIntoControls |
| 100332c0 | UIBuildRendererOptionsWindow |
| 100358a0 | UILoadGameOptionsIntoControls |
| 10035bd0 | UIApplyNetworkRatePreset |
| 10035c40 | UISelectNetworkRatePreset |
| 10035d10 | UIBuildNetworkOptionsWindow |
| 10035f70 | UIBuildGameOptionsWindow |
| 10036490 | UILoadSkinDefinitions |
| 100367b0 | UIUpdateSkinEffectorPreview |
| 10036830 | UIUpdateCrosshairPreview |
| 10036900 | UIFindConfiguredSkinIndex |

The other 18 were reviewed and commented but remain unnamed: `10027680`,
`100276d0`, `100276f0`, `10027f30`, `10028170`, `100281c0`, `10029ef0`,
`1002d4c0`, `1002ddd0`, `1002ddf0`, `1002de40`, `1002de60`, `1002e290`,
`1002e3a0`, `1002e460`, `1002f950`, `10036430`, `10036450`.
In particular, `1002d4c0` has unreliable stack reconstruction and many
decompiler-unreachable blocks.

Ghidra type `UISkinEntry` captures the observed 0x6c-byte dynamic-array stride:
`model[52]` at +0, color integer at +0x34, `effector[52]` at +0x38.
The loader uses the `Model`, `Color`, and `Effector` keys; the selected model
and color are compared with client configuration by `10036900`.

The bot loader copies at most ten entries but retains configured `TotalBots`;
the add-bot window iterates that configured count. The skin and bot loaders
copy config strings without visible local length checks. The skin preview
passes the effector string as an `sprintf` format. Array capacities, input
trust, reachability, and consequences need independent verification; none of
these observations establishes exploitability.
