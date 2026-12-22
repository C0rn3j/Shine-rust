# Unused and Missing Audio Audit

Audit of `NMG/HTT/Data/Sounds/` (205 `.wav` files: 26 `ambient/` + 179 non-ambient) against:
- `Bin/ShineEng.dll` (Ghidra static analysis: strings, precache tables, and callers)
- All 31 shipped `Data/Maps/*.slv` `SObjects` lumps (`target_speaker` entities)
- `Data/Effectors/basic/Materials.ses`
- `shine-rust/src/` (`ShineNative`, excluding test files)

## 1. Shipped `.wav` files unused by `ShineEng.dll` (23 files)

None of the following files are actively triggered by `ShineEng.dll` or any shipped map entity:

| Path | `ShineEng.dll` status | Notes |
| --- | --- | --- |
| `coment/1min.wav` | Precached only (`PrecacheWorldspawnResources`, `0x101121a8`) | Never passed to `ServerCreateGlobalSoundEvent` in `GameRulesUpdateMatchStateAndLimits`. |
| `elevator/big_end.wav` | Precached only (`0x10112121`) | Not referenced by any entity in the 31 shipped `.slv` maps. |
| `elevator/big_go.wav` | Precached only (`0x1011213f`) | Not referenced by any entity in the 31 shipped `.slv` maps. |
| `elevator/big_start.wav` | Precached only (`0x10112130`) | Not referenced by any entity in the 31 shipped `.slv` maps. |
| `elevator/slow_platf_end.wav` | Unreferenced | Not in `ShineEng.dll` or any shipped `.slv` map. |
| `elevator/slow_platf_go.wav` | Unreferenced | Not in `ShineEng.dll` or any shipped `.slv` map. |
| `elevator/slow_platf_start.wav` | Unreferenced | Not in `ShineEng.dll` or any shipped `.slv` map. |
| `misc/gib_sound_2.wav` | Unreferenced | Media `0x21` (`0x1016aec0`) only registers `Misc/gib_sound.wav`. |
| `misc/jumppad.wav` | Unreferenced | OG uses `misc/jumppad_1.wav` (media `0x35`). |
| `misc/portal.wav` | Unreferenced | Not referenced in `ShineEng.dll` or shipped maps. |
| `player/baster/death4.wav` | Unreferenced | Media `0x3b` (`0x1016b2f0`) only lists `death1.wav`, `death2.wav`, `death3.wav`. |
| `player/default/death4.wav` | Unreferenced | Same as above. |
| `player/ron/death4.wav` | Unreferenced | Same as above. |
| `player/mud_jump_1.wav` | Unreferenced | `Materials.ses` uses `player/mud_jump.wav`. |
| `player/sand_jump_1.wav` | Unreferenced | `Materials.ses` and media `0x2d` use `player/sand_jump.wav`. |
| `player/sand_jump_2.wav` | Unreferenced | Same as above. |
| `teamplay/flagreturn.wav` | Precached only (`0x101120c7`) | Flag return uses `coment/{we,blue,red}retflag.wav` (media `0x5a..0x5c`). |
| `weapon/elektra/elektra_expl1.wav` | Unreferenced | Not referenced in `ShineEng.dll`. |
| `weapon/elektra/elektra_expl2.wav` | Unreferenced | Not referenced in `ShineEng.dll`. |
| `weapon/elektra/elektra_expl3.wav` | Unreferenced | Not referenced in `ShineEng.dll`. |
| `weapon/hyperblaster/start_2.wav` | Unreferenced | Only `weapon/hyperblaster/start_1.wav` is referenced. |
| `weapon/rifle/reload.wav` | Unreferenced | Not referenced in `ShineEng.dll`. |
| `weapon/supersonic/hum.wav` | Precached only (`0x10111ca4`) | Not actively played in `ShineEng.dll`. |

## 2. Ambient `.wav` files on disk (26 files — all used)

- 23 of the 26 `ambient/*.wav` files are referenced by `target_speaker` entities across the 31 shipped `.slv` maps (298 `target_speaker` entities total: 293 `spawnflags=1` looping, 4 `spawnflags=0`, 1 `spawnflags=5` global looping).
- The remaining 3 (`ambient/dsthund1.wav`, `ambient/dsthund2.wav`, `ambient/dsthund3.wav`) are triggered by sky lightning via `ClientUpdateScheduledThunderSounds` (`0x10008860`, media `0x23`).

## 3. Referenced by `ShineEng.dll` or shipped maps, but missing from `NMG/HTT/Data/Sounds/`

### Map `target_speaker` references missing on disk
- `ambient/bubles2.wav` (1 entity)
- `ambient/church_bell13.wav` (1 entity, `Cross.slv`)
- `ambient/elektro1.wav` (3 entities, `esut.slv`)
- `ambient/strange4.wav` (1 entity, `Cross.slv`)
- `ambient/strange5.wav` (1 entity, `Cross.slv`)

### `ShineEng.dll` string references missing on disk
- `Ambient/torch.wav` (`SpawnDecorTorch`, `0x10110f50`) — no `torch` or `light_torch` entity exists in any of the 31 shipped `.slv` maps; maps instead use 69 `target_speaker` entities pointing to `ambient/torch1.wav`.
- `Player/StepSlosh.wav` (media `0x25`)
- `player/pain_1.wav`..`player/pain_8.wav` at top-level `Data/Sounds/player/` (media `0x2e`/`0x2f`; only per-model `pain_1.wav` and `pain_2.wav` exist)
- `player/gasp.wav` (media `0x34`)
- `player/water_un.wav` (media `0x33`)
- `player/new/metal_walk_r.wav`, `player/uhg.wav`, `player/jump.wav`
- `misc/h2ohit1.wav`
- `weapon/rl/rl_3.wav`
- `taunts/taunt1.wav`..`taunts/taunt5.wav`
- `Music/MyMus.wav`
