# Gameplay Modes & HUD Polish Next Handoff

Connected gameplay/HUD parity items to reverse in `/ShineEng.dll` and implement in `ShineNative`:

1. **Target player name HUD (`ClientDrawTargetPlayerNames` `0x10022140`)**:
   - Reverse `ClientDrawTargetPlayerNames` (`0x10022140`) in `/ShineEng.dll` and draw aimed-at bot/player names and team colors on the `ShineNative` HUD.

2. **Domination & Assault game modes (`HandleDomMainEvent` `0x10098000`, `UpdateIdealXDataAssTeamInfoEvent` `0x100c6620`, `UpdateIdealXDataDomTeamInfoEvent` `0x100c89c0`)**:
   - Reverse Domination control-point capture/scoring and Assault objective HUD/scoring in `/ShineEng.dll` and implement them in `ShineNative`.

3. **Directional damage view kick & weapon fire effects (`ClientComputeDirectionalViewResponse`, `ClientPlayWeaponFireEffects`)**:
   - Reverse `ClientComputeDirectionalViewResponse` and `ClientPlayWeaponFireEffects` in `/ShineEng.dll` and align directional hit-kick and per-weapon 3rd-person muzzle effects in `ShineNative`.
