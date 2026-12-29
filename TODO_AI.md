# TODO_AI: ShineNative vs. OG `ShineEng.dll` AI Callback Audit

Generated against `ShineEng.dll` (SHA-256 `0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70`), `progress/ShineEng.csv` (**302** `AICallback_*` functions), and `src/` (`bot_logic.rs`, `sim_bots.rs`, `deviation.rs`, `ctf.rs`).

> Note: For the broader engine/renderer TODO list, see [TODO.md](TODO.md). For deterministic OG vs. `ShineNative` debugging, see [docs/AI-DEBUGGING.md](docs/AI-DEBUGGING.md).

## Summary

- **Total `AICallback_*` functions in `ShineEng.dll`:** 302
- **Implemented / wired (`[x]`):** 117
- **Partially implemented / behavior-mapped (`[~]`):** 2
- **Not yet implemented / missing (`[ ]`):** 183
- **`bot_logic.rs` live wiring:** All 33 runtime `pub fn` helpers (including every `*_for_persona` rule scorer, `deviation_danger`, `select_fighting_pros_waypoint`, `origin_control_separation_velocity`, `slim_polish_trigger_hurt_detour`, `ctf_take_item_score_delta`, `dom_*`) are wired into `src/frontend/map_view/`.

### Quick Overview by Category

| Category | Total | Done (`[x]`) | Partial (`[~]`) | Missing (`[ ]`) |
|---|---:|---:|---:|---:|
| Weapon Fire Checks | 19 | 19 | 0 | 0 |
| Deviation (Dodging) | 7 | 2 | 2 | 3 |
| Generic: Circumstances (C_*) | 18 | 4 | 0 | 14 |
| Generic: Objectives (Think/Check/GetTargetsFild) | 43 | 12 | 0 | 31 |
| Generic: Rules (R_*) | 9 | 9 | 0 | 0 |
| Generic: Signals/Events (S_*) | 11 | 5 | 0 | 6 |
| Per-Bot: Baster | 16 | 8 | 0 | 8 |
| Per-Bot: Mario | 17 | 9 | 0 | 8 |
| Per-Bot: Lr300 | 16 | 8 | 0 | 8 |
| Per-Bot: Ron | 14 | 6 | 0 | 8 |
| Per-Bot: Gregor | 14 | 6 | 0 | 8 |
| Mode: CTF | 26 | 16 | 0 | 10 |
| Mode: Domination | 24 | 10 | 0 | 14 |
| Mode: Assault | 27 | 3 | 0 | 24 |
| Bot Chat (Say) | 2 | 0 | 0 | 2 |
| Easter Egg (EE) | 39 | 0 | 0 | 39 |

## Prioritized Action Plan

1. **Weapon Fire Checks:** Port the 10 missing fire-check callbacks (`SHOTGUN`, `RIFLE`, `HYPERBLASTER_1/2`, `RLAUNCHER_2/3`, `SUPERSONIC`, `PISTOL`) so bots stop using wrong firing gates/ranges.
2. **Core Combat & State Signals:** Port `EnemyTracking_*`, `Fighting_Check`/`GetTargetsFild`, `S_CheckAttack`, `S_BeginNewFighting`, `S_NewLowFighting`, `S_UpdateItem`/`S_UpdateEnemy`, `S_Landing`, `S_UseMedipack`, `R_Landing`, `Respawn_Check`, `GetItems_Check`, `TakeItem_Think`/`TakeNearItem_Think`, `FindItem_CheckChild`, `Polish1C_Check`, `SlimPolish_Think`.
3. **Per-Bot Combat Objectives:** Port/verify per-bot `*_Fighting_Check`, `*_Fighting_CheckChild`, `*_Fighting_Control_Think`, `*_Fighting_Control_event_entry`, and `*_Fighting*_GetTargetsFild` across `Baster`, `Mario`, `Lr300`, `Ron`, `Gregor`.
4. **CTF & Domination Gaps:** Port `CTF_R_CarrierDefender`, `CTF_Main_*`, missing `CTF_*_GetTargetsFild`/`_Check`, `DOM_R_OtherAttacker`, `DOM_Main_*`, `DOM_CHECK_POINT_Check`, `DOM_POINTS_DEFENDER_*`, `DOM_OTHER_ATTACKER_Check`.
5. **Deviation Event Hooks:** Wire `GL_Deviation_EventEntry`, `RL_Deviation_EventEntry`, `OTHER_Deviation_EventEntry` and verify exact parity of `GL_`/`RL_Deviation_Think`.
6. **Assault (`ASS_*`), Bot Chat (`Say_*`), Easter Egg (`EE_*`):** Lower priority — Assault mode, bot chat, and easter egg scene.

## Full Callback Checklist (302 `AICallback_*`)

### Weapon Fire Checks (19 done, 0 partial, 0 missing)

- [x] `0x100af630` `MACHINEGUN_Fire_Check` — `mv/sim_bots.rs, mv/tests.rs`
- [x] `0x100afa60` `MACHINEGUN_Fire_Check_1` — `mv/sim_bots.rs, mv/tests.rs`
- [x] `0x100b0050` `SHOTGUN_Fire_Check` — `mv/sim_bots.rs::bot_weapon_fire_cooldown`
- [x] `0x100b0410` `SHOTGUN_Fire_Check_1` — `mv/sim_bots.rs::bot_weapon_aim_dot_threshold`
- [x] `0x100b07c0` `RIFLE_Fire_Check` — `mv/sim_bots.rs::bot_weapon_fire_cooldown`
- [x] `0x100b0aa0` `RIFLE_Fire_Check_1` — `mv/sim_bots.rs::bot_weapon_aim_dot_threshold`
- [x] `0x100b0e60` `HYPERBLASTER_Fire_Check` — `mv/sim_bots.rs`
- [x] `0x100b1370` `HYPERBLASTER_Fire_Check_1` — `mv/sim_bots.rs::resolve_projectile_lead_aim_point`
- [x] `0x100b1b40` `HYPERBLASTER_Fire_Check_2` — `mv/sim_bots.rs::resolve_projectile_lead_aim_point`
- [x] `0x100b2440` `GLAUNCHER_Fire_Check` — `mv/sim_bots.rs`
- [x] `0x100b2720` `GLAUNCHER_Fire_Check_1` — `mv/sim_bots.rs`
- [x] `0x100b2da0` `RLAUNCHER_Fire_Check` — `mv/sim_bots.rs, mv/types.rs`
- [x] `0x100b30a0` `RLAUNCHER_Fire_Check_1` — `mv/sim_bots.rs, mv/types.rs`
- [x] `0x100b3840` `RLAUNCHER_Fire_Check_2` — `mv/sim_bots.rs::resolve_projectile_lead_aim_point` (target move clamp + lead LOS fallback)
- [x] `0x100b40c0` `RLAUNCHER_Fire_Check_3` — `mv/sim_bots.rs::rocket_fire_blocked_for_safety` (ladder + 120u self-splash wall gate)
- [x] `0x100b5840` `SUPERSONIC_Fire_Check` — `mv/sim_bots.rs::bot_weapon_fire_cooldown`
- [x] `0x100b5b60` `PISTOL_Fire_Check` — `mv/sim_bots.rs::bot_weapon_fire_cooldown`
- [x] `0x100b5f30` `ELEKTRA_Fire_Check` — `mv/sim_bots.rs, mv/tests.rs`
- [x] `0x100b6360` `ELEKTRA_Fire_Check_1` — `mv/sim_bots.rs, mv/tests.rs`

### Deviation (Dodging) (2 done, 2 partial, 3 missing)

- [ ] *(partial)* `0x100a8380` `GL_Deviation_Think` — `mv/deviation.rs (trajectory/fuse/danger scoring)`
- [ ] `0x100a8f20` `GL_Deviation_EventEntry`
- [ ] *(partial)* `0x100ab380` `RL_Deviation_Think` — `mv/deviation.rs (trajectory/fuse/danger scoring)`
- [ ] `0x100abfd0` `RL_Deviation_EventEntry`
- [x] `0x100ac540` `OTHER_Deviation_Init` — `eng/bot_logic.rs`
- [x] `0x100ac8a0` `OTHER_Deviation_Think` — `eng/bot_logic.rs`
- [ ] `0x100add90` `OTHER_Deviation_EventEntry`

### Generic: Circumstances (C_*) (4 done, 0 partial, 14 missing)

- [ ] `0x10092d90` `C_MyTeam`
- [x] `0x100a4ba0` `C_EnemyState` — `eng/bot_logic.rs`
- [ ] `0x100a50e0` `C_EnemyState_Think`
- [ ] `0x100a5210` `C_EnemyState_Init`
- [x] `0x100a5390` `C_ItemState` — `mv/sim_bots.rs, mv/types.rs, eng/bot_logic.rs`
- [ ] `0x100a55b0` `C_ItemState_Think`
- [x] `0x100a57d0` `C_NearstItems` — `mv/sim_bots.rs`
- [ ] `0x100a5cd0` `C_NearstEnemy`
- [ ] `0x100a5dc0` `C_RocketState`
- [ ] `0x100a6290` `C_RocketState_Think`
- [ ] `0x100a6550` `C_RocketState_Init`
- [ ] `0x100a67a0` `C_GrenadeState`
- [ ] `0x100a6a40` `C_GrenadeState_Think`
- [ ] `0x100a6b80` `C_GrenadeState_Init`
- [x] `0x100adea0` `C_EnemyPredict` — `eng/bot_logic.rs`
- [ ] `0x100aeb20` `C_EnemyPredict_Think`
- [ ] `0x100af010` `C_EnemyPredict_Init`
- [ ] `0x100c4530` `C_BotSay_Init`

### Generic: Objectives (Think/Check/GetTargetsFild) (12 done, 0 partial, 31 missing)

- [x] `0x100b69a0` `Respawn_Check` — `mv/sim_bots.rs`
- [ ] `0x100b6ab0` `GetItems_Check`
- [ ] `0x100b6c60` `TakeNearItem_Think`
- [x] `0x100b7520` `TakeItem_Check` — `mv/sim_bots.rs`
- [ ] `0x100b7b80` `TakeItem_Think`
- [x] `0x100b7c90` `FindItem_Think` — `mv/sim_bots.rs, mv/types.rs, eng/bot_logic.rs`
- [x] `0x100b8560` `FindItem_GetTargetsFild` — `mv/sim_bots.rs`
- [x] `0x100b85c0` `FindItem_CheckChild` — `mv/sim_bots.rs` (0.2s re-think on child `OB_TakeItem` end)
- [x] `0x100b86b0` `FindItem_event_entry` — `mv/sim_bots.rs, mv/types.rs`
- [ ] `0x100b8af0` `EnemyTracking_Check`
- [ ] `0x100b8df0` `EnemyTracking_Think`
- [ ] `0x100b8f20` `Fighting_Check`
- [ ] `0x100b9580` `Fighting_GetTargetsFild`
- [ ] `0x100ba3c0` `Fighting_CheckChild`
- [ ] `0x100ba7a0` `Fighting_Event_Entry`
- [ ] `0x100ba8f0` `OriginControl_Check`
- [ ] `0x100baa90` `OriginControl_Think`
- [x] `0x100bada0` `OriginControl_event_entry` — `mv/sim_bots.rs, eng/bot_logic.rs`
- [ ] `0x100bafe0` `Landing_Check`
- [ ] `0x100bb0f0` `Landing_GetTargetsFild`
- [x] `0x100bb420` `Walk_Check` — `mv/sim_bots.rs`
- [x] `0x100bb610` `Walk_GetTargetsFild` — `mv/sim_bots.rs, mv/types.rs`
- [ ] `0x100bbd20` `Fighting_Control_Check`
- [ ] `0x100bbfc0` `Fighting_Control_Think`
- [ ] `0x100bc280` `Fighting_Control_event_entry`
- [ ] `0x100bc3d0` `FightingEvas_Check`
- [ ] `0x100bc760` `FightingEvas_GetTargetsFild`
- [x] `0x100bcc60` `FightingEvas_Think` — `mv/sim_bots.rs`
- [ ] `0x100bd240` `FightingPros_Check`
- [x] `0x100bd5e0` `FightingPros_GetTargetsFild` — `mv/sim_bots.rs, eng/bot_logic.rs`
- [ ] `0x100bde10` `FightingPros_Think`
- [ ] `0x100be3f0` `FightingDuel_Check`
- [ ] `0x100be8f0` `FightingDuel_GetTargetsFild`
- [ ] `0x100bee90` `LowFighting_CheckChild`
- [ ] `0x100bef70` `GoKuda_Nito_Autorun`
- [ ] `0x100bf090` `GoKuda_Nito_Autorun_Init`
- [ ] `0x100bf2c0` `Swimming_Think`
- [ ] `0x100bf4f0` `Polish_Init`
- [ ] `0x100bf560` `Polish1A_Check`
- [ ] `0x100bfd50` `Polish1B_Check`
- [ ] `0x100c0510` `Polish1C_Check`
- [x] `0x100c0710` `SlimPolish_Check` — `eng/bot_logic.rs`
- [ ] `0x100c0a20` `SlimPolish_Think`

### Generic: Rules (R_*) (9 done, 0 partial, 0 missing)

- [x] `0x100c1be0` `R_BaseGetItem` — `mv/sim_bots.rs, eng/bot_logic.rs`
- [x] `0x100c23e0` `R_TakeItem` — `eng/bot_logic.rs`
- [x] `0x100c26d0` `R_Fighting` — `mv/sim_bots.rs, mv/types.rs, eng/bot_logic.rs`
- [x] `0x100c2e60` `R_BaseOrgCtrl` — `eng/bot_logic.rs`
- [x] `0x100c3170` `R_Fighting_Control` — `eng/bot_logic.rs`
- [x] `0x100c3370` `R_Landing` — `eng/bot_logic.rs::r_landing_score_delta, mv/sim_bots.rs`
- [x] `0x100c3430` `R_FightingEvas` — `eng/bot_logic.rs`
- [x] `0x100c3830` `R_FightingPros` — `eng/bot_logic.rs`
- [x] `0x100c3b10` `R_FightingDuel` — `eng/bot_logic.rs`

### Generic: Signals/Events (S_*) (5 done, 0 partial, 6 missing)

- [x] `0x100c45b0` `S_Respawn` — `mv/sim_bots.rs`
- [x] `0x100c46a0` `S_TakeItem` — `mv/sim_bots.rs, eng/bot_logic.rs`
- [ ] `0x100c48a0` `S_UpdateItem`
- [ ] `0x100c4c40` `S_UpdateEnemy`
- [ ] `0x100c56c0` `S_CheckAttack`
- [ ] `0x100c5b50` `S_Landing`
- [x] `0x100c5be0` `S_Walk` — `mv/sim_bots.rs, mv/types.rs`
- [ ] `0x100c5c90` `S_BeginNewFighting`
- [x] `0x100c5dc0` `S_DuringSooting` — `mv/sim_bots.rs, eng/bot_logic.rs`
- [ ] `0x100c5f90` `S_NewLowFighting`
- [x] `0x100c6270` `S_UseMedipack` — `mv/sim_bots.rs` (auto-use medipack when hp < 70 or bleeding in tactical mode)

### Per-Bot: Baster (8 done, 0 partial, 8 missing)

- [ ] `0x10075120` `Baster_Fighting_Control_Think`
- [ ] `0x10075490` `Baster_Fighting_Control_event_entry`
- [ ] `0x100755b0` `Baster_Fighting_Check`
- [ ] `0x10075bd0` `Baster_Fighting_GetTargetsFild`
- [ ] `0x10076f70` `Baster_Fighting_CheckChild`
- [ ] `0x100772a0` `Baster_FightingEvas_GetTargetsFild`
- [ ] `0x100778b0` `Baster_FightingPros_GetTargetsFild`
- [ ] `0x10077fc0` `Baster_FightingDuel_GetTargetsFild`
- [x] `0x100790a0` `R_Baster_BaseGetItem` — `eng/bot_logic.rs`
- [x] `0x10079460` `R_Baster_TakeItem` — `eng/bot_logic.rs::take_item_score_delta_for_persona`
- [x] `0x10079850` `R_Baster_Fighting` — `eng/bot_logic.rs::fighting_enemy_score_delta_for_persona + fighting_item_score_delta_for_persona`
- [x] `0x1007a100` `R_Baster_BaseOrgCtrl` — `eng/bot_logic.rs::base_org_ctrl_item_score_delta_for_persona`
- [x] `0x1007a380` `R_Baster_Fighting_Control` — `eng/bot_logic.rs::fighting_control_enemy_score_delta_for_persona`
- [x] `0x1007a510` `R_Baster_FightingEvas` — `eng/bot_logic.rs::fighting_evas_item_score_delta_for_persona`
- [x] `0x1007a900` `R_Baster_FightingPros` — `eng/bot_logic.rs::fighting_pros_item_score_delta_for_persona`
- [x] `0x1007abe0` `R_Baster_FightingDuel` — `eng/bot_logic.rs::fighting_duel_item_score_delta_for_persona`

### Per-Bot: Mario (9 done, 0 partial, 8 missing)

- [ ] `0x1007aec0` `Mario_Fighting_Control_Think`
- [ ] `0x1007b240` `Mario_Fighting_Control_event_entry`
- [x] `0x1007b350` `Mario_FindItem_Think` — `eng/bot_logic.rs`
- [ ] `0x1007bf20` `Mario_Fighting_Check`
- [ ] `0x1007c6e0` `Mario_Fighting_GetTargetsFild`
- [ ] `0x1007dab0` `Mario_Fighting_CheckChild`
- [ ] `0x1007dde0` `Mario_FightingEvas_GetTargetsFild`
- [ ] `0x1007e2b0` `Mario_FightingPros_GetTargetsFild`
- [ ] `0x1007e710` `Mario_FightingDuel_GetTargetsFild`
- [x] `0x1007f4e0` `R_Mario_BaseGetItem` — `eng/bot_logic.rs`
- [x] `0x1007f990` `R_Mario_TakeItem` — `eng/bot_logic.rs::take_item_score_delta_for_persona`
- [x] `0x1007fd30` `R_Mario_Fighting` — `eng/bot_logic.rs::fighting_enemy_score_delta_for_persona + fighting_item_score_delta_for_persona`
- [x] `0x10080620` `R_Mario_BaseOrgCtrl` — `eng/bot_logic.rs::base_org_ctrl_item_score_delta_for_persona`
- [x] `0x10080850` `R_Mario_Fighting_Control` — `eng/bot_logic.rs::fighting_control_enemy_score_delta_for_persona`
- [x] `0x100809e0` `R_Mario_FightingEvas` — `eng/bot_logic.rs::fighting_evas_item_score_delta_for_persona`
- [x] `0x10080dc0` `R_Mario_FightingPros` — `eng/bot_logic.rs::fighting_pros_item_score_delta_for_persona`
- [x] `0x100810c0` `R_Mario_FightingDuel` — `eng/bot_logic.rs::fighting_duel_item_score_delta_for_persona`

### Per-Bot: Lr300 (8 done, 0 partial, 8 missing)

- [ ] `0x10081360` `Lr300_Fighting_Control_Think`
- [ ] `0x100816e0` `Lr300_Fighting_Control_event_entry`
- [x] `0x10081800` `Lr300_FindItem_Think` — `eng/bot_logic.rs`
- [ ] `0x10082310` `Lr300_Fighting_Check`
- [ ] `0x10082ab0` `Lr300_Fighting_GetTargetsFild`
- [ ] `0x10083e00` `Lr300_Fighting_CheckChild`
- [ ] `0x10084130` `Lr300_FightingEvas_GetTargetsFild`
- [ ] `0x10084930` `Lr300_FightingPros_GetTargetsFild`
- [ ] `0x10084e90` `Lr300_FightingDuel_GetTargetsFild`
- [x] `0x10085e60` `R_Lr300_BaseGetItem` — `eng/bot_logic.rs`
- [x] `0x10086230` `R_Lr300_TakeItem` — `eng/bot_logic.rs::take_item_score_delta_for_persona`
- [x] `0x100866c0` `R_Lr300_Fighting` — `eng/bot_logic.rs::fighting_enemy_score_delta_for_persona + fighting_item_score_delta_for_persona`
- [x] `0x10087110` `R_Lr300_FightingEvas` — `eng/bot_logic.rs::fighting_evas_item_score_delta_for_persona`
- [x] `0x10087500` `R_Lr300_FightingPros` — `eng/bot_logic.rs::fighting_pros_item_score_delta_for_persona`
- [x] `0x100877e0` `R_Lr300_FightingDuel` — `eng/bot_logic.rs::fighting_duel_item_score_delta_for_persona`
- [x] `0x1008c500` `R_Lr300_BaseOrgCtrl` — `eng/bot_logic.rs::base_org_ctrl_item_score_delta_for_persona (COMDAT 0x1008c500)`

### Per-Bot: Ron (6 done, 0 partial, 8 missing)

- [ ] `0x10087ac0` `Ron_Fighting_Control_Think`
- [ ] `0x10087e30` `Ron_Fighting_Control_event_entry`
- [ ] `0x10087f50` `Ron_Fighting_Check`
- [ ] `0x10088560` `Ron_Fighting_GetTargetsFild`
- [ ] `0x10089830` `Ron_Fighting_CheckChild`
- [ ] `0x10089b60` `Ron_FightingEvas_GetTargetsFild`
- [ ] `0x1008a030` `Ron_FightingPros_GetTargetsFild`
- [ ] `0x1008a590` `Ron_FightingDuel_GetTargetsFild`
- [x] `0x1008b4d0` `R_Ron_BaseGetItem` — `eng/bot_logic.rs`
- [x] `0x1008b8b0` `R_Ron_TakeItem` — `eng/bot_logic.rs::take_item_score_delta_for_persona`
- [x] `0x1008bc90` `R_Ron_Fighting` — `eng/bot_logic.rs::fighting_enemy_score_delta_for_persona + fighting_item_score_delta_for_persona`
- [x] `0x1008c740` `R_Ron_FightingEvas` — `eng/bot_logic.rs::fighting_evas_item_score_delta_for_persona`
- [x] `0x1008cb30` `R_Ron_FightingPros` — `eng/bot_logic.rs::fighting_pros_item_score_delta_for_persona`
- [x] `0x1008ce10` `R_Ron_FightingDuel` — `eng/bot_logic.rs::fighting_duel_item_score_delta_for_persona`

### Per-Bot: Gregor (6 done, 0 partial, 8 missing)

- [ ] `0x1008d0f0` `Gregor_Fighting_Control_Think`
- [ ] `0x1008d470` `Gregor_Fighting_Control_event_entry`
- [ ] `0x1008d590` `Gregor_Fighting_Check`
- [ ] `0x1008dbb0` `Gregor_Fighting_GetTargetsFild`
- [ ] `0x1008ef10` `Gregor_Fighting_CheckChild`
- [ ] `0x1008f240` `Gregor_FightingEvas_GetTargetsFild`
- [ ] `0x1008f840` `Gregor_FightingPros_GetTargetsFild`
- [ ] `0x1008ff10` `Gregor_FightingDuel_GetTargetsFild`
- [x] `0x10091190` `R_Gregor_BaseGetItem` — `eng/bot_logic.rs`
- [x] `0x10091550` `R_Gregor_TakeItem` — `eng/bot_logic.rs::take_item_score_delta_for_persona`
- [x] `0x10091900` `R_Gregor_Fighting` — `eng/bot_logic.rs::fighting_enemy_score_delta_for_persona + fighting_item_score_delta_for_persona`
- [x] `0x10092160` `R_Gregor_FightingEvas` — `eng/bot_logic.rs::fighting_evas_item_score_delta_for_persona`
- [x] `0x10092550` `R_Gregor_FightingPros` — `eng/bot_logic.rs::fighting_pros_item_score_delta_for_persona`
- [x] `0x10092830` `R_Gregor_FightingDuel` — `eng/bot_logic.rs::fighting_duel_item_score_delta_for_persona`

### Mode: CTF (16 done, 0 partial, 10 missing)

- [ ] `0x10092ed0` `CTF_C_TeamState_Init`
- [ ] `0x10093090` `CTF_Main_Think`
- [ ] `0x10093850` `CTF_Main_Init`
- [ ] `0x10093940` `CTF_Main_event_entry`
- [ ] `0x10093ce0` `CTF_Commander_Check`
- [x] `0x10093ea0` `CTF_Commander_Think` — `mv/sim_bots.rs, eng/ctf.rs`
- [x] `0x100945e0` `CTF_Commander_Init` — `eng/ctf.rs`
- [x] `0x10094650` `CTF_Carrier_Check` — `mv/sim_bots.rs`
- [ ] `0x10094c80` `CTF_Carrier_GetTargetsFild`
- [ ] `0x10094e20` `CTF_BaseDefender_Init`
- [x] `0x10094ef0` `CTF_BaseDefender_Check` — `mv/sim_bots.rs`
- [ ] `0x10095130` `CTF_BaseDefender_Think`
- [ ] `0x10095300` `CTF_BaseDefender_GetTargetsFild`
- [x] `0x10095410` `CTF_CarrierDefender_Check` — `mv/sim_bots.rs`
- [x] `0x100954e0` `CTF_CarrierDefender_Think` — `mv/sim_bots.rs`
- [x] `0x10095670` `CTF_CarrierDefender_GetTargetsFild` — `mv/sim_bots.rs` (1.0s refresh snapped to nearest refpoint)
- [x] `0x10095880` `CTF_FlagReturn_Check` — `mv/sim_bots.rs`
- [x] `0x10095950` `CTF_FlagReturn_Think` — `mv/sim_bots.rs`
- [x] `0x10095c40` `CTF_FlagReturn_GetTargetsFild` — `mv/sim_bots.rs` (1.0s refresh snapped to nearest refpoint)
- [x] `0x10095f20` `CTF_R_Main` — `eng/bot_logic.rs`
- [x] `0x100967d0` `CTF_R_Carrier` — `mv/sim_bots.rs, eng/bot_logic.rs`
- [x] `0x10096c60` `CTF_R_BaseDefender` — `mv/sim_bots.rs, eng/bot_logic.rs::ctf_base_defender_enemy_score_delta`
- [x] `0x10097280` `CTF_R_CarrierDefender` — `eng/bot_logic.rs::ctf_carrier_defender_enemy_score_delta, mv/sim_bots.rs`
- [x] `0x10097460` `CTF_R_FlagReturn` — `eng/bot_logic.rs`
- [x] `0x10097600` `CTF_S_Carrier` — `eng/ctf.rs`
- [ ] `0x10097740` `CTF_S_UpdateSoldier`

### Mode: Domination (10 done, 0 partial, 14 missing)

- [ ] `0x10097830` `DOM_C_TeamState_Init`
- [ ] `0x100978b0` `DOM_Main_Think`
- [ ] `0x10097f10` `DOM_Main_Init`
- [ ] `0x10098220` `DOM_Commander_Check`
- [x] `0x100983e0` `DOM_Commander_Think` — `mv/sim_bots.rs`
- [ ] `0x100993e0` `DOM_Commander_Init`
- [ ] `0x10099450` `DOM_FREE_WALKER_Check`
- [x] `0x100995b0` `DOM_FREE_WALKER_Think` — `mv/sim_bots.rs, eng/bot_logic.rs`
- [ ] `0x10099cc0` `DOM_CHECK_POINT_Check`
- [ ] `0x10099f60` `DOM_POINTS_DEFENDER_Check`
- [ ] `0x1009a0c0` `DOM_POINTS_DEFENDER_Think`
- [ ] `0x1009a370` `DOM_POINTS_DEFENDER_GetTargetsFild`
- [ ] `0x1009a4b0` `DOM_OWNER_DEFENDER_Check`
- [x] `0x1009a580` `DOM_OWNER_DEFENDER_Think` — `mv/sim_bots.rs`
- [x] `0x1009ae50` `DOM_OWNER_DEFENDER_GetTargetsFild` — `mv/sim_bots.rs`
- [ ] `0x1009af10` `DOM_OTHER_ATTACKER_Check`
- [ ] `0x1009b010` `DOM_ATTACK_ENEMY_POINTS_Check`
- [x] `0x1009b150` `DOM_ATTACK_ENEMY_POINTS_Think` — `mv/types.rs`
- [x] `0x1009b8d0` `DOM_R_PointsDefender` — `eng/bot_logic.rs`
- [x] `0x1009be30` `DOM_R_CHECK_POINT` — `mv/sim_bots.rs, eng/bot_logic.rs`
- [x] `0x1009bee0` `DOM_R_OWNER_DEFENDER` — `mv/sim_bots.rs, eng/bot_logic.rs`
- [x] `0x1009c080` `DOM_R_OtherAttacker` — `eng/bot_logic.rs::dom_other_attacker_score_delta, mv/sim_bots.rs`
- [x] `0x1009c1f0` `DOM_S_Check_Point` — `mv/sim_bots.rs, eng/bot_logic.rs`
- [ ] `0x1009c290` `DOM_S_UpdateSoldier`

### Mode: Assault (3 done, 0 partial, 24 missing)

- [ ] `0x1009c2f0` `ASS_C_TeamState`
- [ ] `0x1009c300` `ASS_C_TeamState_Init`
- [ ] `0x1009c380` `ASS_Main_Think`
- [ ] `0x1009c9d0` `ASS_Main_Init`
- [ ] `0x1009ca20` `ASS_Main_Check`
- [ ] `0x1009ca50` `ASS_Main_event_entry`
- [ ] `0x1009cd90` `ASS_Commander_Check`
- [ ] `0x1009cf00` `ASS_Commander_Think`
- [ ] `0x1009d3b0` `ASS_Commander_Init`
- [ ] `0x1009d3d0` `ASS_Carrier_Check`
- [ ] `0x1009d860` `ASS_Carrier_GetTargetsFild`
- [ ] `0x1009d950` `ASS_BaseDefender_Check`
- [ ] `0x1009db40` `ASS_BaseDefender_Think`
- [ ] `0x1009dd70` `ASS_BaseDefender_GetTargetsFild`
- [ ] `0x1009df20` `ASS_CarrierDefender_Check`
- [ ] `0x1009dfb0` `ASS_CarrierDefender_Think`
- [ ] `0x1009e270` `ASS_CarrierDefender_GetTargetsFild`
- [ ] `0x1009e430` `ASS_FlagReturn_Check`
- [ ] `0x1009e4b0` `ASS_FlagReturn_Think`
- [ ] `0x1009e770` `ASS_FlagReturn_GetTargetsFild`
- [ ] `0x1009e850` `ASS_R_Main`
- [x] `0x1009ef50` `ASS_R_Carrier` — `eng/bot_logic.rs::ass_carrier_score_delta`
- [ ] `0x1009f040` `ASS_R_BaseDefender`
- [x] `0x1009f6d0` `ASS_R_CarrierDefender` — `eng/bot_logic.rs::ass_carrier_defender_enemy_score_delta`
- [x] `0x1009f860` `ASS_R_FlagReturn` — `eng/bot_logic.rs::ass_flag_return_score_delta`
- [ ] `0x1009fba0` `ASS_S_Carrier`
- [ ] `0x1009fc90` `ASS_S_UpdateSoldier`

### Bot Chat (Say) (0 done, 0 partial, 2 missing)

- [ ] `0x100c3e10` `Say_Init`
- [ ] `0x100c42a0` `Say_event_entry`

### Easter Egg (EE) (0 done, 0 partial, 39 missing)

- [ ] `0x1009fcf0` `EE_MAN_Control_Think`
- [ ] `0x1009fdf0` `EE_MAN_Control_EventEntry`
- [ ] `0x1009ff90` `EE_MAN_Control_CheckChild`
- [ ] `0x100a0090` `EE_MAN_Process_EventEntry`
- [ ] `0x100a03e0` `EE_MAN_Process_Check`
- [ ] `0x100a0560` `EE_MAN_Go_Think`
- [ ] `0x100a05d0` `EE_MAN_Go_Check`
- [ ] `0x100a0680` `EE_MAN_Go_GetTargetsFild`
- [ ] `0x100a06d0` `EE_MAN_Play_Check`
- [ ] `0x100a07b0` `EE_MAN_Deer_Check`
- [ ] `0x100a0920` `EE_MAN_Deer_Think`
- [ ] `0x100a0d70` `EE_MAN_Bill_Check`
- [ ] `0x100a0ed0` `EE_MAN_Bill_Think`
- [ ] `0x100a1320` `EE_MAN_Skheta_Check`
- [ ] `0x100a14a0` `EE_MAN_Skheta_Think`
- [ ] `0x100a1c00` `EE_Main_Think`
- [ ] `0x100a1db0` `EE_Main_Init`
- [ ] `0x100a1dd0` `EE_R_LOVE_Process`
- [ ] `0x100a1e20` `EE_WOMAN_Control_Think`
- [ ] `0x100a1f40` `EE_WOMAN_Control_CheckChild`
- [ ] `0x100a1fa0` `EE_WOMAN_Process_Think`
- [ ] `0x100a23d0` `EE_WOMAN_Process_EventEntry`
- [ ] `0x100a26b0` `EE_WOMAN_Process_CheckChild`
- [ ] `0x100a2750` `EE_WOMAN_Process_Check`
- [ ] `0x100a27b0` `EE_WOMAN_Go_Check`
- [ ] `0x100a2870` `EE_WOMAN_Go_GetTargetsFild`
- [ ] `0x100a2b20` `EE_WOMAN_Wait_Check`
- [ ] `0x100a2d80` `EE_WOMAN_Play_Init`
- [ ] `0x100a2dc0` `EE_WOMAN_Play_Check`
- [ ] `0x100a2ef0` `EE_WOMAN_Play_CheckChild`
- [ ] `0x100a2f50` `EE_WOMAN_Play_Think`
- [ ] `0x100a3030` `EE_WOMAN_DrinkingDeer_Check`
- [ ] `0x100a3280` `EE_WOMAN_DrinkingDeer_Think`
- [ ] `0x100a36a0` `EE_WOMAN_Monika_Check`
- [ ] `0x100a3900` `EE_WOMAN_Monika_Think`
- [ ] `0x100a3bb0` `EE_WOMAN_Skheta_Check`
- [ ] `0x100a3fd0` `EE_WOMAN_Skheta_Think`
- [ ] `0x100a43b0` `EE_WOMAN_BackSkheta_Check`
- [ ] `0x100a4760` `EE_WOMAN_BackSkheta_Think`


---

# TODO_AI: Native Engine & Renderer Parity Checklist

Current checklist for `ShineNative` (64-bit Linux) and `ShineNative.exe` (64-bit Windows) parity with the original C++ `Shine.exe` + `ShineEng.dll` + `RendOGL.dll` + `Bass.dll`.

> Updated against the live `src/` tree (HEAD `225d8639`). For active top-level items see [TODO.md](./TODO.md), and for detailed bot AI notes see [AI-BEHAVIOR-RE.md](docs/AI-BEHAVIOR-RE.md).

---

## Current Baseline (Implemented)

- [x] Startup & initialization: command-line parsing (`startup.rs`), `Profiles.ini` / `Shine.ini` / `Strings.ini` loading, command & cvar registration (`runtime.rs`).
- [x] Windowing & GL context: SDL3 + OpenGL window creation, fullscreen/windowed resolution, event loop & input translation (`sdl3_window/`).
- [x] Intro movies: RIFF/AVI Cinepak (`cvid`) + PCM decoder (`avi.rs`), SDL3 audio + OpenGL playback, `ESC` skip, `[Player] Intro_played` update.
- [x] Localization & codepage: language selection (`Game Options`), `Strings.ini` / `Interface.ini` / `credits.ini` / `Scripts` localization, `Data/Localization/<Language>/` pack overrides, raw single-byte codepage preservation (CP1250/CP1251/CP1252) for `.fnt` bitmap fonts.
- [x] Menus & sub-windows: `Interface.ini` `[MainWnd]` layout, animated sky/clouds + fog background, rotating 3D `DeskLogo.smd` with fire effector, `[SGWnd]` Single Player mission browser (`SingleRules.scr`), `[AboutWnd]` credits (`credits.ini`), `[MGWnd]` multiplayer UI panels, console overlay with tab completion (`console.rs`), in-game chat (`chat.rs`).
- [x] Console dispatch & screenshots: command dispatch (`console/dispatch.rs`, including `playdemo`, `screenshot`, `say`, `say_team`), `screenshot.rs` saving.
- [x] World & effector rendering: `.slv` geometry/collision/runtime/lightmaps, two-pass lightmapping, frustum/portal culling (`render_surfaces.rs`, `render_portals.rs`), BSP fog grids & quantized fog colors, animated sky/clouds, dynamic lights, water/grate detail UVs, chrome composition, `Ultra` world detail preset (`world_detail = 3`), `Sequence(..., Random)` parsing (`shader_effects.rs`).
- [x] Demos & audio: demo playback (`playdemo` / `map_demo.rs`, recorded camera roll, projection, pickup events, and particle randomness), OGG Vorbis menu/map music playback via SDL3 audio stream (`music.rs`), `.wav` SFX playback with approximate distance attenuation.
- [x] Asset parsers: `.slv`, `.smd`, `.sma`, `.sms`, `.eff` effectors, `.fnt` fonts, `.zip` resource archives, OGG music reader, UDP/packet codec primitives (`engine/network.rs`).

---

## 1. Engine Core, Console & Configuration

- [x] **Command execution loop**: queued command dispatch in `frontend/sdl3_window/console/dispatch.rs` (`playdemo`, `screenshot`, `say`/`say_team`, etc.).
- [x] **Tab completion & chat**: `frontend/sdl3_window/console.rs`, `frontend/sdl3_window/input.rs`, `frontend/sdl3_window/chat.rs`.
- [ ] **Remaining console parity**: command history (`Up`/`Down`), `cmdlist` / `cvarlist` commands, remaining unimplemented cvars (see [CONSOLE-COMMANDS.md](docs/CONSOLE-COMMANDS.md)).
- [ ] **Full config persistence**: `settings/options.rs` saves Display/Audio/Controls settings, but full `Shine.ini` / `Profiles.ini` round-trip parity (all keys, fullscreen/resolution persistence) remains incomplete.
- [ ] **Dedicated server mode (`-dedicated`)**: headless main loop without SDL3/OpenGL window, stdin/stdout console commands, server tick loop.
- [ ] **Save/Load (`savegame` / `loadgame`)**: original `save`/`load` are no-ops; `ServerWriteSaveGameFiles` (`0x10058410`) / `ServerLoadSaveGameFiles` (`0x10058730`) round-trip and slot format still need research & implementation.

---

## 2. Frontend Menus (`Interface.ini`) & HUD

- [x] **Single Player (`[SGWnd]`)**: wired to load `.slv` maps with `SingleRules.scr` roster/rules (`map_demo.rs`, `settings/loaders.rs`).
- [x] **About (`[AboutWnd]`)**: renders `credits.ini` (`render/sub_windows.rs`, `settings/loaders.rs`).
- [x] **Demo playback (`[DMWnd]`)**: working demo playback from `Data/Demos/`.
- [ ] **Multiplayer (`[MGWnd]`)**:
  - [x] UI panels present (`render/sub_windows.rs`, `settings/loaders.rs`, `input/menu_actions.rs`).
  - [ ] End-to-end listen/dedicated host server loop and live server browser (LAN UDP broadcast + Master Server query, ping, join/connect).
- [ ] **Settings (`[SetWnd]`)**:
  - [ ] Display tab: VSync, filtering, static lightmaps, FOV, approximate brightness, and `Ultra` world detail work; enumerated OS display modes, true gamma ramp, and fullscreen/resolution persistence remain unimplemented.
  - [ ] Audio tab: music & effects volume/mute work on live SDL streams; device selection and full sound engine parity remain unimplemented.
  - [ ] Controls tab: sensitivity, invert Y, captured/drag look, and core movement bindings work; remaining actions, mouse buttons, and raw-input selection remain unimplemented.
  - [ ] Player / Profile tab: full create/switch/delete profile parity.
- [ ] **In-game HUD**:
  - [x] Health, armor, crosshair, pickup notifications & 2-second HUD icon cycle (`sim/combat.rs`, mipmapped simple-item textures), hold-`Tab` frag scoreboard & CTF capture/flag preview.
  - [ ] Original scoring/ping parity, scrollable scoreboard overflow, and full escape/pause menu parity.

---

## 3. 3D World, Models & Effector Rendering (`RendOGL` Parity)

- [x] **World (`.slv`) rendering**: lightmapped geometry, frustum/portal culling, BSP fog grids, sky/clouds, dynamic lights, rotating `func_rotating` models with linked `trigger_multiple` toggles & pose-following collision.
- [x] **First-person & bot viewmodels/animations**: weapon pickup holster switch (`WeaponSwitchState::Holster`), bot standing/running weapon lowering animations, pistol attachment, shared chrome filtering, rigid shadows.
- [x] **Screenshots**: `frontend/sdl3_window/screenshot.rs`.
- [x] **Effector sequence `Random` keyword**: accepted inside `Sequence(...)` blocks in `shader_effects.rs`.
- [ ] **Remaining visual parity**:
  - [ ] Rotating brushes: bots, full swept pushing/crushing, mirror reflections, and exact trigger timing.
  - [ ] Bump mapping (DOT3 in `RendOGL`; `BumpEval`/`BumpScale`/`BumpOffset` are unused in shipped scripts).
  - [ ] Particle/weapon polish: subtle pistol casing smoke, grenade launcher smoke trail & explosion body, Elektra beam parity, Archaic Future acid color/ripple strength, pool waterline pixels.
  - [ ] True hardware/shader gamma ramp support.

---

## 4. Gameplay Simulation, Physics & Bot AI

- [x] **Bot AI entity & event foundations**:
  - [x] Parses `Scripts/*.map` entity records and single-player roster arguments.
  - [x] Instruction object bounded event type/subtype subscription slots + standalone exact-pair router (not yet wired to live gameplay callbacks).
  - [x] `src/frontend/map_view/deviation.rs`: GL (`100a8380`), RL (`100ab380`), and `OTHER` (`100ac8a0`) deviation callbacks implemented (trajectory/impact/fuse prediction, threat scoring, weighted choices, hazard checks).
- [x] **Grenade flight & bounce parity**: free flight, static bounces, settling, and fuse timing matched in projectile comparison suite.
- [ ] **Remaining gameplay & AI parity**:
  - [ ] Extend projectile comparisons to firing offsets, moving platforms, actor hits, damage, and knockback.
  - [ ] Wire live AI instruction callbacks (`S_Respawn` `0x100c45b0` deadline + attack-bit hold, etc.) and compare live deviation decisions, projectile memory, waypoint costs, and RNG order against `ShineEng.dll` (see [AI-BEHAVIOR-RE.md](docs/AI-BEHAVIOR-RE.md)).
  - [ ] Complete CTF rules, timing, flag models, and full bot navigation parity; evaluate Dijkstra pathing once OG AI parity is complete.
  - [ ] Bot shotgun reload sound/cadence mismatch (currently spam-fires without reload).

---

## 5. Networking & Multiplayer

- [x] **Packet codec primitives**: `src/engine/network.rs`.
- [ ] **UDP transport & protocol parity**: non-blocking client/server socket loop (`27960`), handshake/challenge, reliable command + unreliable snapshot channels, delta compression.
- [ ] **Prediction & interpolation**: client-side movement prediction + reconciliation, snapshot interpolation, lag compensation/ping display.
- [ ] **Master server & LAN**: LAN UDP broadcast discovery, master server heartbeat & server browser query.

---

## 6. Audio & Music (`Bass.dll` Parity)

- [x] **Music playback (`music.rs`)**: OGG Vorbis menu & map tracks via SDL3 audio stream with looping, track switching, and `Shine.ini` volume control.
- [ ] **3D / 2D SFX engine**: `.wav` SFX with approximate distance attenuation exist; stereo panning, missing ambient sounds, and in-game attenuation verification remain incomplete.
- [ ] **Menu & UI sounds**: button hover/click, console open/close, chat beep.

---

## 7. Demos, Video & Packaging

- [x] **Demo playback (`.dem`)**: complete/near-complete playback parity with recorded camera roll, projection, pickup events, and particle randomness.
- [ ] **Demo recording (`.dem`)**: finish recording parity (`frontend/sdl3_window/map_demo.rs`) with pause/seek/speed controls.
- [ ] **Windows `ShineNative.exe` polish**:
  - [ ] Attach app icon (`icon.rc`) and optional `-mwindows` subsystem once console diagnostics are no longer required.
  - [ ] Bundle/document 64-bit `SDL3.dll` alongside `ShineNative.exe` (and `libSDL3.so` on Linux).
- [ ] **Web / mobile**: touch controls for mobile web builds.

## Connected Items Still Partial or Unimplemented
1. **Map 3 Waterline Boundary Pixels (`loader.rs`, `render.rs`)**
   - Inspect Map 3 (`G_COD` / `Refinery` / `Mining`) water/air boundary surfaces and texture clamp/wrap or mipmap settings to fix the brown pixels where the water level meets the air.
