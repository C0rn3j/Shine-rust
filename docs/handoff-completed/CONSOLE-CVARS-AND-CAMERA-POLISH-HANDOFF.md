# Console Cvars & Camera Polish Handoff

Connected singleplayer, HUD, and rendering parity items to reverse in `/ShineEng.dll` / `/RendOGL.dll` and implement in `ShineNative` (avoid implementing multiplayer features):

1. **In-Game Say / Chat Input Overlay (`ClientDrawAndHandleChatInput` `0x10023b70`)**:
   - Reverse `ClientDrawAndHandleChatInput` in `/ShineEng.dll` and wire `say <msg>` / `say_team <msg>` + in-game chat input bar in `ShineNative`.

2. **Screenshot & Console Cvar Parity (`screenshot`, `r_gamma`, `fov`, `cl_run`)**:
   - Reverse `R_ScreenShot_f` / `Cmd_Screenshot` in `/RendOGL.dll` / `/ShineEng.dll` and add `screenshot` (TGA/PNG capture), `fov <deg>`, and `r_gamma <val>` console commands in `ShineNative`.

3. **Third-Person Chase Camera & Death Camera Polish (`cg_thirdPerson` / `CalcView`)**:
   - Reverse `ClientSetupThirdPersonCamera` in `/ShineEng.dll` and wire `cg_thirdperson <0|1>` collision-clipped chase camera in `ShineNative`.
