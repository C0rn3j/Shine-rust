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

## Menu initialization and UI dispatch: 50 functions

Static analysis, same target. The following 21 functions were renamed:

| Address | Inferred name |
|---|---|
| 10036a10 | UIBuildPlayerSetupWindow |
| 10036dd0 | UIBuildSettingsMenu |
| 100370c0 | UIUpdateCreditsFadeAndEntry |
| 10037390 | UIBuildCreditsWindow |
| 100378f0 | UIBuildMainMenu |
| 10037d40 | UIRefreshPlayerSetupPreviews |
| 10037d60 | UIBuildSoundOptionsWindow |
| 100383b0 | UIWriteWelcomeWindowPreference |
| 100383f0 | UIBuildWelcomeWindow |
| 10038a80 | UIInitializeMenuSystem |
| 10038da0 | UiCompositeDeletingDestructor |
| 10039180 | UIMenuDispatchPointerMove |
| 100393e0 | UIMenuDispatchPointerPress |
| 10039570 | UIMenuDispatchPointerRelease |
| 10039600 | UIMenuDrawIfActive |
| 10039650 | UIMenuDispatchCharacter |
| 100397e0 | UIMenuDispatchKey |
| 1003ab40 | UIInputToggleCharacterTranslation |
| 1003ba80 | UIDrawFormattedTextClipped |
| 1003bdc0 | UIDrawFormattedTextUnclipped |
| 1003c140 | UIComponentInvokeUpdateCallback |

The other 29 remain unnamed, with Ghidra comments describing observed behavior
and limitations: `10037060`, `10037080`, `10038260`, `10038d40`, `10039280`,
`10039ac0`, `10039ad0`, `10039b30`, `10039b50`, `1003a000`, `1003a020`,
`1003a040`, `1003a500`, `1003a5b0`, `1003a5d0`, `1003a740`, `1003a7b0`,
`1003a860`, `1003a9e0`, `1003ab00`, `1003ab20`, `1003abd0`, `1003ac90`,
`1003ada0`, `1003ade0`, `1003b220`, `1003b960`, `1003ba00`, `1003c130`.

The credits window loads three allocated string pointers per entry from
`credits.ini`, then cycles three centered labels through a timed fade.
`UICreditEntry` in Ghidra records the observed 12-byte triple; the
individual lines' meanings are not established. Zero-entry handling and
cleanup need independent review.

The logical credits entry is fully covered by three pointers: construction at
`10037390` allocates `count * 0xc` bytes and populates the pointers at offsets
0, 4 and 8; the update at `100370c0` indexes entries with the same stride and
displays all three strings. This establishes the grouped view, not whether the
original source declared a struct rather than a flat pointer array.

The two formatted text renderers parse backslash color and tab directives and
use `vsprintf`; the clipped version also tests the drawing rectangle. Their
formatting and directive copies show no visible local bounds checks. ABI
reconstruction, caller-controlled input, and practical impact remain unverified.

## UI controls and lifecycle review: 50 functions

Seven functions were renamed based on their observed operations:

| Address | Inferred name |
|---|---|
| 1003d810 | UIControlDeletingDestructor |
| 1003d830 | UIScrollbarDeletingDestructor |
| 1003d8f0 | UIScrollbarSetRangeAndResetValue |
| 1003dad0 | UIScrollbarHandlePointerMove |
| 1003ee60 | UIImageControlResolveBothDescriptors |
| 1003ee90 | UIImageControlSetFirstDescriptor |
| 1003f710 | UITextImageControlSetTintAndRefresh |

The other 43 were commented and left unnamed: `1003c190`, `1003c210`,
`1003c230`, `1003c530`, `1003d0d0`, `1003d130`, `1003d550`, `1003d870`,
`1003daa0`, `1003de40`, `1003de60`, `1003de80`, `1003e1f0`, `1003e310`,
`1003e3e0`, `1003e430`, `1003e480`, `1003e8e0`, `1003ee40`, `1003ee80`,
`1003f5a0`, `1003f5e0`, `1003f610`, `10041f90`, `10044f30`, `10045e50`,
`10047040`, `10047060`, `10047680`, `10047710`, `100485d0`, `100486d0`,
`100487d0`, `100488d0`, `100489d0`, `10048ad0`, `10048bd0`, `10048cd0`,
`10048dd0`, `10048ed0`, `10048fd0`, `100490d0`, `100491d0`. The last
13 are simple exit-callback registration wrappers with unidentified owners.

`UIScrollbarSetRangeAndResetValue` orders the supplied endpoints, refreshes
geometry, and sets the value to the lower endpoint. Pointer movement while
dragging uses a track-geometry division; degenerate cases have not been tested.
`UIImageControlSetFirstDescriptor` copies an unbounded resource-name string;
input bounds and impact are unverified.

Ghidra type `UIDualImageControlPartial` captures two existing
`UIImageDescriptorPartial` fields at +0x45c and +0x4b4. Its 0x50c size is a
minimum observed extent, not a claim about the full object or inheritance.
