# Hired Team: Trial Gold — Localization Pack Architecture & Asset Inventory

## Original Engine Behavior (`ShineEng.dll`)
In the original `ShineEng.dll` binary, `[Engine] Language` in `Shine.ini` (default `English`) **only** selects the INI section inside `Bin/Strings.ini` (`LocalizationLoadFile` `0x101279f0`, `LoadUILocalizationLanguageConfig` `0x1003ac90`, `UIUpdateLocalizedStringAndSave` `0x100292c0`).

There is **no** per-language pathing for audio, video, or mission scripts in `ShineEng.dll`:
- Announcer lines (`coment/*.wav`), character voice grunts (`player/<char>/*.wav`), and teamplay cues (`teamplay/*.wav`) are hardcoded relative paths.
- Localized releases (Russian original, English, Czech) replaced files in-place across `Bin/` and `Data/`.
- In the Czech release (`NMG/HTT`), `Bin/Strings.ini` even keeps the `[English]` section header while containing Czech CP1250 strings, and `Data/Scripts/` contains leftover `rus_*.txt` briefing files alongside Czech `*.txt` briefings.

## Proposed `ShineNative` Localization Pack Directory
`ShineNative` adds `resolve_localized_data_subpath` and `LocalizationTable::load` in `src/frontend/sdl3_window/settings.rs` to check a clean per-language override tree before falling back to the base `Bin/` and `Data/` files:

```text
Data/
  Localization/
    <Language>/              # e.g. English, Czech, Russian (matches [Engine] Language)
      Strings.ini            # Localized UI/HUD/weapon/taunt strings (CP1250/CP1251/CP1252)
      Interface.ini          # Localized main/setup window titles and button labels
      credits.ini            # Localized credits text
      Scripts/
        *.txt                # Localized mission briefings & winMission1.txt / winMission2.txt
      Sounds/
        coment/              # Localized announcer voiceover (15 files)
        player/<char>/       # Optional localized character voiceover (baster, cat, default, lr300, ron)
      Video/
        introhtt.avi         # Localized intro/outro cutscenes (if dubbed/subtitled)
        outrohtt.avi
```

## Complete Asset Inventory Required for a Language Pack

### 1. Text / INI Files (`Bin/` or `Data/Localization/<Language>/`)
- **`Strings.ini`** (285 lines, single-byte codepage matching the bitmap font atlas `interface/font_menu`):
  - Main menu & setup (`Desktop`, `Setup`, `Single`, `Multi`, `Quit`, `Prof`, `Ok`, `Cancel`, `Yes`, `No`, `Warn`, `Controls`, `SoundSet`, `Dispset`, `GameOpt`, `SysInfo`, `PlSet`, etc.)
  - Modes & rules (`DA`, `DT`, `TDA`, `TDT`, `CTFA`, `CTFT`, `DOMA`, `DOMT`, `ASSA`, `ASST`, `GameType_*`, `GameMode_*`)
  - Weapons, ammo, armor, pickups (`MG`, `GL`, `SH`, `SN`, `RL`, `HB`, `SS`, `PLS`, `LKTR`, `MGB`, `SHS`, `GLG`, `RLR`, `HBC`, `SNB`, `KA`, `TA`, `HN`..`HMP`, `FTLT`, `BMRG`, `PRTR`)
  - Frag/death messages (`MOD1`..`MOD21`, `NMOD1`..`NMOD4`, `NMODC1`..`NMODC9`, `Youkill`, `YKLd`)
  - Scoreboard & HUD (`SB_Score`, `SB_Ping`, `SB_Time`, `SB_Name`, `SB_AI`, `SB_Status`, `SB_Deuce`, `SB_Lead`, `SB_Red`, `SB_Blue`, `1flag`, `1frag`, `1min`, `TimeLimitHit`, `FragLimitHit`, `Ready`, `NotReady`, `IAmBot`, `IAmHuman`, `ServLoad`, `BlueTeamWins`, `RedTeamWins`, `HeWins`, `CTF_*`)
  - Loading/precache status (`Initialization`, `RenderSubsystem`, `SoundSubsystemInit`, `CDAudioInit`, `InterfaceInit`, `MenuInit`, `Precache*`)
  - Team join (`JM_PleaseSelect`, `JM_Join1`, `JM_Join2`, `JM_Red`, `JM_Blue`, `JM_NeverMind`)
  - Bot radio commands (`COM_Select_Bot`, `COM_Select_Command`, `COM_ESC_To_Cancel`, `COM_Cancel`, `COM_Everyone`, `CTF_COM_*`, `DOM_COM_*`, `ASS_COM_*`)
  - Taunts (`TAU_STR1`..`TAU_STR5`)
- **`Interface.ini`**: Window titles (`MainWnd`, `SWindow`, `SetWnd`, `SGWnd`, `MGWnd`, `DMWnd`, `AboutWnd`) and button/slider labels.
- **`credits.ini`**: Credits screen text.
- **`Data/Scripts/*.txt`**: Single-player mission briefings (`trial.txt`, `enter.txt`, `BlackCross.txt`, `BladeRun.txt`, `Celestial.txt`, `Dem.txt`, `Guards.txt`, `Halls.txt`, `Kraft.txt`, `leonova.txt`, `Locust.txt`, `Mining.txt`, `OrcStone.txt`, `prayer.txt`, `refinery.txt`, `Requiem.txt`, `Ruiner.txt`, `run_ctf.txt`, `Site667.txt`, `Summoning.txt`, `winMission1.txt`, `winMission2.txt`).

### 2. Audio Files (`Data/Sounds/` or `Data/Localization/<Language>/Sounds/`)
- **Announcer (`Sounds/coment/*.wav` — 15 files)**:
  `1flag.wav`, `1frag.wav`, `1min.wav`, `bluecap.wav`, `blueleads.wav`, `blueret.wav`, `fight.wav`, `gamebegin.wav`, `nowin.wav`, `redcap.wav`, `redleads.wav`, `redret.wav`, `start.wav`, `wecapflag.wav`, `weretflag.wav`.
- **Taunts (`Sounds/taunts/taunt1.wav`..`taunt5.wav` — 5 files, optional)**:
  Precached by `PrecacheWorldspawnResources` (`0x10111f9b`) if present.
- **Character voice grunts (`Sounds/player/{baster,cat,default,lr300,ron}/*.wav`)**:
  `death1..4.wav`, `drown.wav`, `gurp1..2.wav`, `jump.wav`, `pain100.wav`, `pain75.wav`, `pain50.wav`, `pain25.wav`, `pain_1.wav`, `pain_2.wav` (non-verbal in most releases, optional per-language dubbing).

### 3. Video Files (`Data/Video/` or `Data/Localization/<Language>/Video/`)
- `introhtt.avi`, `outrohtt.avi` (dubbed/subtitled cutscenes if applicable).

### 4. Font Atlas Note
- The shipped `Data/Textures/interface.stx` (`interface/font_menu`, `interface/font_large`, `interface/stfont1`, `interface/stfont2`) + `Data/System/font_*.ofs` are single-byte 223-glyph atlases (`0x21..0xFF`). A Russian (CP1251) or Western European (CP1252) pack also needs matching `font_*.ofs` + `interface.stx` font sheets if its codepage differs from the Czech CP1250 release.
