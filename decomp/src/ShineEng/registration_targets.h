// Only addresses are taken here. Callback prototypes are inferred from the
// ShineEng inventory; shared callbacks deliberately retain a single symbol.
struct CEntity;
struct CIdealCircumstance;
struct CIdealObject;
struct CIdealObjective;
struct CIdealProcedure;
struct CIdealRule;
struct CIdealSentence;
struct CIdealXData_DOM_TeamInfo;
struct CSAirCarBirthObject;
struct CSAirCarPathCornerObject;
struct CSBaseItemObject;
struct CSBlasterSellObject;
struct CSCranPathCornerObject;
struct CSFlagObject;
struct CSLightObject;
struct CSMGMBreakableObject;
struct CSMGMDoorObject;
struct CSMGMRotDoorObject;
struct CSMedicalPackObject;
struct CSMovedGeomModelObject;
struct CSSoundEmitter;
struct CSTriggerObject;
struct CSVPIdealBotObject;
struct CSViewVoiceObject;
struct CSVolumeBuhhObject;
struct CWorldspawn;
struct DomAiEventPayload;
struct IdealEventRecord;
struct ShineCollisionPlane;
struct ShineCollisionSurface;

extern "C" {
void __cdecl SPI_jnmInit();  // 100041f0
void __cdecl AssaultFlagTouch(CEntity*, CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);  // 100065c0
void __cdecl CtfHandleDroppedFlagTouch(CEntity*, CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);  // 100071e0
CEntity* __cdecl EntityFactory_player_start(char*, int, int);  // 100484f0
CEntity* __cdecl EntityFactory_info_player_start(char*, int, int);  // 100485f0
CEntity* __cdecl EntityFactory_info_player_intermission(char*, int, int);  // 100486f0
CEntity* __cdecl EntityFactory_info_player_start2(char*, int, int);  // 100487f0
CEntity* __cdecl EntityFactory_info_player_deathmatch(char*, int, int);  // 100488f0
CEntity* __cdecl EntityFactory_info_player_team1(char*, int, int);  // 100489f0
CEntity* __cdecl EntityFactory_info_player_team2(char*, int, int);  // 10048af0
CEntity* __cdecl EntityFactory_player_start1(char*, int, int);  // 10048bf0
CEntity* __cdecl EntityFactory_player_start2(char*, int, int);  // 10048cf0
CEntity* __cdecl EntityFactory_player_start3(char*, int, int);  // 10048df0
CEntity* __cdecl EntityFactory_player_start4(char*, int, int);  // 10048ef0
CEntity* __cdecl EntityFactory_player_start5(char*, int, int);  // 10048ff0
CEntity* __cdecl EntityFactory_player_start6(char*, int, int);  // 100490f0
CEntity* __cdecl EntityFactory_player_start7(char*, int, int);  // 100491f0
CEntity* __cdecl EntityFactory_light(char*, int, int);  // 100492f0
CEntity* __cdecl EntityFactory_planet(char*, int, int);  // 100493f0
CEntity* __cdecl EntityFactory_path_corner(char*, int, int);  // 100494f0
CEntity* __cdecl EntityFactory_trigger_multiple(char*, int, int);  // 100495f0
CEntity* __cdecl EntityFactory_model(char*, int, int);  // 100496f0
CEntity* __cdecl EntityFactory_mot_model(char*, int, int);  // 100497f0
CEntity* __cdecl EntityFactory_trigger_once(char*, int, int);  // 100498f0
CEntity* __cdecl EntityFactory_trigger_relay(char*, int, int);  // 100499f0
CEntity* __cdecl EntityFactory_trigger_hurt(char*, int, int);  // 10049af0
CEntity* __cdecl EntityFactory_trigger_delay(char*, int, int);  // 10049bf0
CEntity* __cdecl EntityFactory_target_portal(char*, int, int);  // 10049cf0
CEntity* __cdecl EntityFactory_func_portal(char*, int, int);  // 10049df0
CEntity* __cdecl EntityFactory_client_effect(char*, int, int);  // 10049ef0
CEntity* __cdecl EntityFactory_map_effect(char*, int, int);  // 10049ff0
CSBlasterSellObject* __cdecl CreateBlasterSellRegisteredObject(char*, int, int);  // 1005e2d0
int* __cdecl CreateGrenadeRegisteredObject(int, int, int);  // 1005e800
int* __cdecl CreateMissileRegisteredObject(int, int, int);  // 1005f080
CSBlasterSellObject* __cdecl CreateSSonicSellRegisteredObject(char*, int, int);  // 1005f790
int* __cdecl CSBoxObjectFactory(int, int, int);  // 100600c0
int* __cdecl CreateFuncBoxRegisteredObject(int, int, int);  // 100601c0
CSVolumeBuhhObject* __cdecl VolumeBuhhObjectFactory(char*, int, int);  // 10060a20
CSBaseItemObject* __cdecl CreateRegisteredItemFatality(char*, int, int);  // 100629e0
CSBaseItemObject* __cdecl CreateRegisteredItemBoomerang(char*, int, int);  // 10062bc0
CSBaseItemObject* __cdecl CreateRegisteredItemProtector(char*, int, int);  // 10062cd0
CSBaseItemObject* __cdecl CreateRegisteredAmmoBullets(char*, int, int);  // 10063050
CSBaseItemObject* __cdecl CreateRegisteredAmmoShells(char*, int, int);  // 10063150
CSBaseItemObject* __cdecl CreateRegisteredAmmoRockets(char*, int, int);  // 10063250
CSBaseItemObject* __cdecl CreateRegisteredAmmoGrenades(char*, int, int);  // 10063350
CSBaseItemObject* __cdecl CreateRegisteredAmmoCells(char*, int, int);  // 10063450
CSBaseItemObject* __cdecl CreateRegisteredAmmoSlugs(char*, int, int);  // 10063550
CSBaseItemObject* __cdecl CreateRegisteredAmmoElektra(char*, int, int);  // 10063650
CSBaseItemObject* __cdecl CreateRegisteredItemArmorCombat(char*, int, int);  // 10063b70
CSBaseItemObject* __cdecl CreateRegisteredItemArmorBody(char*, int, int);  // 10063c70
CSFlagObject* __cdecl FlagItemObjectFactory(int, int, int);  // 10064a30
CSFlagObject* __cdecl CreateRegisteredTeamCtfRedFlag(int, int, int);  // 10064b90
CSFlagObject* __cdecl CreateRegisteredTeamCtfBlueFlag(int, int, int);  // 10064ca0
CSBaseItemObject* __cdecl CreateRegisteredItemHealthSmall(char*, int, int);  // 10065180
CSBaseItemObject* __cdecl CreateRegisteredItemHealth(char*, int, int);  // 10065280
CSBaseItemObject* __cdecl CreateRegisteredItemHealthLarge(char*, int, int);  // 10065380
CSBaseItemObject* __cdecl CreateRegisteredItemHealthMega(char*, int, int);  // 10065480
CSMedicalPackObject* __cdecl CreateRegisteredItemMedipack(char*, int, int);  // 100659a0
int* __cdecl CreateMedicalPackRegisteredItemHealthMega(int, int, int);  // 10065aa0
CSBaseItemObject* __cdecl CreateRegisteredWeaponPlasmagun(char*, int, int);  // 10065f80
CSBaseItemObject* __cdecl CreateRegisteredWeaponSupershotgun(char*, int, int);  // 10066080
CSBaseItemObject* __cdecl CreateRegisteredWeaponLaserCannon(char*, int, int);  // 10066180
CSBaseItemObject* __cdecl CreateRegisteredWeaponMachinegun(char*, int, int);  // 10066280
CSBaseItemObject* __cdecl CreateRegisteredWeaponShotgun(char*, int, int);  // 10066380
CSBaseItemObject* __cdecl CreateRegisteredWeaponGrenadelauncher(char*, int, int);  // 10066480
CSBaseItemObject* __cdecl CreateRegisteredWeaponRocketlauncher(char*, int, int);  // 10066580
CSBaseItemObject* __cdecl CreateRegisteredWeaponRailgun(char*, int, int);  // 10066680
CSBaseItemObject* __cdecl CreateRegisteredWeaponHyperblaster(char*, int, int);  // 10066780
CSBaseItemObject* __cdecl CreateRegisteredWeaponSupersonic(char*, int, int);  // 10066880
CSBaseItemObject* __cdecl CreateRegisteredWeaponElektra(char*, int, int);  // 10066980
int* __cdecl BotObjectFactory(int, int, int);  // 10066e20
int* __cdecl CreateRegisteredAcarLanding(int, int, int);  // 10068ea0
CSAirCarPathCornerObject* __cdecl CreateRegisteredAcarPathCorner(char*, int, int);  // 10069240
CSAirCarBirthObject* __cdecl CreateRegisteredAirCarBirth(char*, int, int);  // 10069630
int* __cdecl CreateRegisteredBoxStack(int, int, int);  // 10069b50
CSCranPathCornerObject* __cdecl CreateRegisteredKranPathCorner(char*, int, int);  // 1006a030
CSCranPathCornerObject* __cdecl CreateRegisteredCranPathCorner(int, int, int);  // 1006a130
CEntity* __cdecl CreateRegisteredTriggerJumppad(char*, int, int);  // 1006a950
CSMovedGeomModelObject* __cdecl CreateRegisteredTeleport(char*, int, int);  // 1006af50
CSMovedGeomModelObject* __cdecl CreateRegisteredMiscTeleporter(char*, int, int);  // 1006b050
CSMovedGeomModelObject* __cdecl CreateRegisteredTeleporter(char*, int, int);  // 1006b150
int* __cdecl CreateRegisteredMiscTeleporterDest(int, int, int);  // 1006b6d0
CSTriggerObject* __cdecl CreateRegisteredTeamCpoint(char*, int, int);  // 1006b9b0
CSMovedGeomModelObject* __cdecl CreateRegisteredTriggerPush(char*, int, int);  // 1006be10
CSMGMBreakableObject* __cdecl CreateRegisteredFuncBreakable(char*, int, int);  // 1006c510
CSMGMBreakableObject* __cdecl CreateRegisteredFuncExplosive(char*, int, int);  // 1006c610
CSMovedGeomModelObject* __cdecl CreateRegisteredFuncButton(char*, int, int);  // 1006cbc0
void __cdecl ButtonUseCallback(CSMovedGeomModelObject*, CEntity*, CEntity*);  // 1006d0b0
void __cdecl ButtonTouchCallback(CSMovedGeomModelObject*, CEntity*);  // 1006d110
void __cdecl ButtonKilledCallback(CSMovedGeomModelObject*, CEntity*, CEntity*);  // 1006d190
CSMovedGeomModelObject* __cdecl CreateRegisteredFuncCran(char*, int, int);  // 1006d590
CSMovedGeomModelObject* __cdecl CreateRegisteredFuncKran(char*, int, int);  // 1006d690
CSMGMDoorObject* __cdecl CreateRegisteredFuncDoor(char*, int, int);  // 1006f780
void __cdecl TouchDoorProximityTrigger(CEntity*, CEntity*);  // 10070010
CSMGMDoorObject* __cdecl CreateRegisteredFuncPlat(char*, int, int);  // 10070c00
CSMovedGeomModelObject* __cdecl CreateRegisteredFuncRotating(char*, int, int);  // 10071440
CSMGMRotDoorObject* __cdecl CreateRegisteredFuncDoorRotating(int, int, int);  // 10071b70
CSMovedGeomModelObject* __cdecl CreateRegisteredFuncTrain(char*, int, int);  // 100721f0
CSMovedGeomModelObject* __cdecl CreateRegisteredFuncWall(char*, int, int);  // 10072b10
void __cdecl AICallback_C_MyTeam(CIdealCircumstance*);  // 10092d90
void __cdecl AICallback_CTF_C_TeamState_Init(CIdealObject*);  // 10092ed0
void __cdecl AICallback_CTF_Main_Think(CIdealObjective*, int);  // 10093090
void __cdecl AICallback_CTF_Main_Init(CIdealObject*);  // 10093850
void __cdecl AICallback_CTF_Main_event_entry(CIdealObject*, void*);  // 10093940
void __cdecl AICallback_CTF_Commander_Check(CIdealObjective*, int, CIdealObject*);  // 10093ce0
void __cdecl AICallback_CTF_Commander_Think(CIdealObjective*, int, CIdealObject*);  // 10093ea0
void __cdecl AICallback_CTF_Commander_Init(CIdealObject*);  // 100945e0
void __cdecl AICallback_CTF_Carrier_Check(CIdealObjective*, int, CIdealObject*);  // 10094650
void __cdecl AICallback_CTF_Carrier_GetTargetsFild(CIdealObjective*);  // 10094c80
void __cdecl AICallback_CTF_BaseDefender_Init(CIdealObject*);  // 10094e20
void __cdecl AICallback_CTF_BaseDefender_Check(CIdealObjective*, int, CIdealObject*);  // 10094ef0
void __cdecl AICallback_CTF_BaseDefender_Think(CIdealObject*);  // 10095130
void __cdecl AICallback_CTF_BaseDefender_GetTargetsFild(CIdealObjective*);  // 10095300
void __cdecl AICallback_CTF_CarrierDefender_Check(CIdealObjective*, int, CIdealObject*);  // 10095410
void __cdecl AICallback_CTF_CarrierDefender_Think(CIdealObjective*);  // 100954e0
void __cdecl AICallback_CTF_CarrierDefender_GetTargetsFild(CIdealObjective*);  // 10095670
void __cdecl AICallback_CTF_FlagReturn_Check(CIdealObjective*, int, CIdealObject*);  // 10095880
void __cdecl AICallback_CTF_FlagReturn_Think(CIdealObjective*, int);  // 10095950
void __cdecl AICallback_CTF_FlagReturn_GetTargetsFild(CIdealObjective*);  // 10095c40
void __cdecl AICallback_CTF_R_Main(CIdealObject*);  // 10095f20
void __cdecl AICallback_CTF_R_Carrier(CIdealObject*);  // 100967d0
void __cdecl AICallback_CTF_R_BaseDefender(CIdealObject*);  // 10096c60
void __cdecl AICallback_CTF_R_CarrierDefender(CIdealRule*);  // 10097280
void __cdecl AICallback_CTF_R_FlagReturn(CIdealObjective*);  // 10097460
void __cdecl AICallback_CTF_S_Carrier(CIdealObject*);  // 10097600
void __cdecl AICallback_CTF_S_UpdateSoldier(CIdealObject*, int);  // 10097740
void __cdecl AICallback_DOM_C_TeamState_Init(CIdealCircumstance*);  // 10097830
void __cdecl AICallback_DOM_Main_Think(CIdealObjective*);  // 100978b0
void __cdecl AICallback_DOM_Main_Init(CIdealObjective*);  // 10097f10
void __cdecl HandleDomMainEvent(CIdealObjective*, DomAiEventPayload*);  // 10098000
void __cdecl AICallback_DOM_Commander_Check(CIdealObjective*, void*, CIdealObject*);  // 10098220
void __cdecl AICallback_DOM_Commander_Think(CIdealObjective*);  // 100983e0
void __cdecl AICallback_DOM_Commander_Init(CIdealObjective*);  // 100993e0
void __cdecl AICallback_DOM_FREE_WALKER_Check(CIdealObjective*, void*, CIdealObject*);  // 10099450
void __cdecl AICallback_DOM_FREE_WALKER_Think(CIdealObjective*, void*, CIdealProcedure*);  // 100995b0
void __cdecl AICallback_DOM_CHECK_POINT_Check(CIdealObjective*, void*, CIdealObject*);  // 10099cc0
void __cdecl AICallback_DOM_POINTS_DEFENDER_Check(CIdealObjective*, void*, CIdealObject*);  // 10099f60
void __cdecl AICallback_DOM_POINTS_DEFENDER_Think(CIdealObjective*, void*);  // 1009a0c0
void __cdecl AICallback_DOM_POINTS_DEFENDER_GetTargetsFild(CIdealObjective*);  // 1009a370
void __cdecl AICallback_DOM_OWNER_DEFENDER_Check(CIdealObjective*, void*, CIdealObject*);  // 1009a4b0
void __cdecl AICallback_DOM_OWNER_DEFENDER_Think(CIdealObjective*, void*);  // 1009a580
void __cdecl AICallback_DOM_OWNER_DEFENDER_GetTargetsFild(CIdealObjective*);  // 1009ae50
void __cdecl AICallback_DOM_OTHER_ATTACKER_Check(CIdealObjective*, void*, CIdealObject*);  // 1009af10
void __cdecl AICallback_DOM_ATTACK_ENEMY_POINTS_Check(CIdealObjective*, void*, CIdealObject*);  // 1009b010
void __cdecl AICallback_DOM_ATTACK_ENEMY_POINTS_Think(CIdealObjective*, void*, CIdealProcedure*);  // 1009b150
void __cdecl AICallback_DOM_R_PointsDefender(CIdealRule*);  // 1009b8d0
void __cdecl AICallback_DOM_R_CHECK_POINT(CIdealRule*);  // 1009be30
void __cdecl AICallback_DOM_R_OWNER_DEFENDER(CIdealRule*);  // 1009bee0
void __cdecl AICallback_DOM_R_OtherAttacker(CIdealRule*);  // 1009c080
void __cdecl AICallback_DOM_S_Check_Point(CIdealSentence*);  // 1009c1f0
void __cdecl AICallback_DOM_S_UpdateSoldier(CIdealSentence*, DomAiEventPayload*);  // 1009c290
void __cdecl AICallback_ASS_C_TeamState(CIdealCircumstance*);  // 1009c2f0
void __cdecl AICallback_ASS_Main_Check(CIdealObjective*, void*, void*);  // 1009ca20
void __cdecl AICallback_C_EnemyState(CIdealCircumstance*);  // 100a4ba0
void __cdecl AICallback_C_EnemyState_Think(CIdealObject*);  // 100a50e0
void __cdecl AICallback_C_EnemyState_Init(CIdealObject*);  // 100a5210
void __cdecl AICallback_C_ItemState(CIdealCircumstance*);  // 100a5390
void __cdecl AICallback_C_ItemState_Think(CIdealObject*);  // 100a55b0
void __cdecl AICallback_C_NearstItems(CIdealCircumstance*);  // 100a57d0
void __cdecl AICallback_C_NearstEnemy(CIdealCircumstance*);  // 100a5cd0
void __cdecl AICallback_C_RocketState(CIdealCircumstance*);  // 100a5dc0
void __cdecl AICallback_C_RocketState_Think(CIdealCircumstance*);  // 100a6290
void __cdecl AICallback_C_RocketState_Init(CIdealObject*);  // 100a6550
void __cdecl AICallback_C_GrenadeState(CIdealCircumstance*);  // 100a67a0
void __cdecl AICallback_C_GrenadeState_Think(CIdealObject*);  // 100a6a40
void __cdecl AICallback_C_GrenadeState_Init(CIdealObject*);  // 100a6b80
void __cdecl AICallback_GL_Deviation_Think(CIdealObject*);  // 100a8380
void __cdecl AICallback_GL_Deviation_EventEntry(CIdealObject*, void*);  // 100a8f20
void __cdecl AICallback_RL_Deviation_Think(CIdealObject*);  // 100ab380
void __cdecl AICallback_RL_Deviation_EventEntry(CIdealObject*, void*);  // 100abfd0
void __cdecl AICallback_OTHER_Deviation_Init(CIdealObject*);  // 100ac540
void __cdecl AICallback_OTHER_Deviation_Think(CIdealObject*);  // 100ac8a0
void __cdecl AICallback_OTHER_Deviation_EventEntry(CIdealObject*, void*);  // 100add90
void __cdecl AICallback_C_EnemyPredict(CIdealCircumstance*);  // 100adea0
void __cdecl AICallback_C_EnemyPredict_Think(CIdealCircumstance*);  // 100aeb20
void __cdecl AICallback_C_EnemyPredict_Init(CIdealObject*);  // 100af010
void __cdecl AICallback_MACHINEGUN_Fire_Check(CIdealObjective*, void*, void*);  // 100af630
void __cdecl AICallback_MACHINEGUN_Fire_Check_1(CIdealObjective*, void*, void*);  // 100afa60
void __cdecl AICallback_SHOTGUN_Fire_Check(CIdealObjective*, void*, void*);  // 100b0050
void __cdecl AICallback_SHOTGUN_Fire_Check_1(CIdealObjective*, void*, void*);  // 100b0410
void __cdecl AICallback_RIFLE_Fire_Check(CIdealObjective*, void*, void*);  // 100b07c0
void __cdecl AICallback_RIFLE_Fire_Check_1(CIdealObjective*, void*, void*);  // 100b0aa0
void __cdecl AICallback_HYPERBLASTER_Fire_Check(CIdealObjective*, void*, void*);  // 100b0e60
void __cdecl AICallback_HYPERBLASTER_Fire_Check_1(CIdealObjective*, void*, void*);  // 100b1370
void __cdecl AICallback_HYPERBLASTER_Fire_Check_2(CIdealObjective*, void*, void*);  // 100b1b40
void __cdecl AICallback_GLAUNCHER_Fire_Check(CIdealObjective*, void*, void*);  // 100b2440
void __cdecl AICallback_GLAUNCHER_Fire_Check_1(CIdealObjective*, void*, void*);  // 100b2720
void __cdecl AICallback_RLAUNCHER_Fire_Check(CIdealObjective*, void*, void*);  // 100b2da0
void __cdecl AICallback_RLAUNCHER_Fire_Check_1(CIdealObjective*, void*, void*);  // 100b30a0
void __cdecl AICallback_RLAUNCHER_Fire_Check_2(CIdealObjective*, void*, void*);  // 100b3840
void __cdecl AICallback_RLAUNCHER_Fire_Check_3(CIdealObjective*, void*, void*);  // 100b40c0
void __cdecl AICallback_SUPERSONIC_Fire_Check(CIdealObjective*, void*, void*);  // 100b5840
void __cdecl AICallback_PISTOL_Fire_Check(CIdealObjective*, void*, void*);  // 100b5b60
void __cdecl AICallback_ELEKTRA_Fire_Check(CIdealObjective*, void*, void*);  // 100b5f30
void __cdecl AICallback_ELEKTRA_Fire_Check_1(CIdealObjective*, void*, void*);  // 100b6360
void __cdecl AICallback_Respawn_Check(CIdealObjective*, int, CIdealObject*);  // 100b69a0
void __cdecl AICallback_GetItems_Check(CIdealObjective*, int, CIdealObject*);  // 100b6ab0
void __cdecl AICallback_TakeNearItem_Think(CIdealObject*);  // 100b6c60
void __cdecl AICallback_TakeItem_Check(CIdealObjective*, int, CIdealObject*);  // 100b7520
void __cdecl AICallback_TakeItem_Think(CIdealObjective*);  // 100b7b80
void __cdecl AICallback_FindItem_Think(CIdealObjective*, int, int);  // 100b7c90
void __cdecl AICallback_FindItem_GetTargetsFild(CIdealObjective*);  // 100b8560
void __cdecl AICallback_FindItem_CheckChild(CIdealObject*, CIdealObject*);  // 100b85c0
void __cdecl AICallback_FindItem_event_entry(CIdealObject*, int);  // 100b86b0
void __cdecl AICallback_EnemyTracking_Check(CIdealObject*, void*, void*);  // 100b8af0
void __cdecl AICallback_EnemyTracking_Think(CIdealObject*, void*, void*);  // 100b8df0
void __cdecl AICallback_Fighting_Check(CIdealObjective*, int, CIdealObject*);  // 100b8f20
void __cdecl AICallback_Fighting_GetTargetsFild(CIdealObjective*);  // 100b9580
void __cdecl AICallback_Fighting_CheckChild(CIdealObjective*, void*, void*);  // 100ba3c0
void __cdecl AICallback_Fighting_Event_Entry(CIdealObjective*, void*, void*);  // 100ba7a0
void __cdecl AICallback_OriginControl_Check(CIdealObject*, void*, CIdealObject*);  // 100ba8f0
void __cdecl AICallback_OriginControl_Think(CIdealObject*, int, CIdealObject*);  // 100baa90
void __cdecl AICallback_OriginControl_event_entry(CIdealObject*, IdealEventRecord*);  // 100bada0
void __cdecl AICallback_Landing_Check(CIdealObjective*, void*, CIdealObject*);  // 100bafe0
void __cdecl AICallback_Landing_GetTargetsFild(CIdealObjective*);  // 100bb0f0
void __cdecl AICallback_Walk_Check(CIdealObjective*, int, CIdealObject*);  // 100bb420
void __cdecl AICallback_Walk_GetTargetsFild(CIdealObjective*);  // 100bb610
void __cdecl AICallback_Fighting_Control_Check(CIdealObject*, void*, void*);  // 100bbd20
void __cdecl AICallback_Fighting_Control_Think(CIdealObject*, void*, CIdealObject*);  // 100bbfc0
void __cdecl AICallback_Fighting_Control_event_entry(CIdealObject*, void*);  // 100bc280
void __cdecl AICallback_FightingEvas_Check(CIdealObjective*, void*, CIdealObject*);  // 100bc3d0
void __cdecl AICallback_FightingEvas_GetTargetsFild(CIdealObjective*);  // 100bc760
void __cdecl AICallback_FightingEvas_Think(CIdealObjective*);  // 100bcc60
void __cdecl AICallback_FightingPros_Check(CIdealObjective*, void*, CIdealObject*);  // 100bd240
void __cdecl AICallback_FightingPros_GetTargetsFild(CIdealObjective*);  // 100bd5e0
void __cdecl AICallback_FightingPros_Think(CIdealObjective*);  // 100bde10
void __cdecl AICallback_FightingDuel_Check(CIdealObjective*, void*, CIdealObject*);  // 100be3f0
void __cdecl AICallback_FightingDuel_GetTargetsFild(CIdealObjective*);  // 100be8f0
void __cdecl AICallback_LowFighting_CheckChild(CIdealObject*, void*, void*);  // 100bee90
void __cdecl AICallback_GoKuda_Nito_Autorun(CIdealObject*, void*, CIdealObject*);  // 100bef70
void __cdecl AICallback_GoKuda_Nito_Autorun_Init(CIdealObject*);  // 100bf090
void __cdecl AICallback_Swimming_Think(CIdealObject*);  // 100bf2c0
void __cdecl AICallback_Polish_Init(CIdealObject*);  // 100bf4f0
void __cdecl AICallback_Polish1A_Check(CIdealObject*, void*, CIdealObject*);  // 100bf560
void __cdecl AICallback_Polish1B_Check(CIdealObject*, void*, CIdealObject*);  // 100bfd50
void __cdecl AICallback_Polish1C_Check(CIdealObject*, void*, CIdealObject*);  // 100c0510
void __cdecl AICallback_SlimPolish_Check(CIdealObject*, void*, CIdealObject*);  // 100c0710
void __cdecl AICallback_SlimPolish_Think(CIdealObject*);  // 100c0a20
void __cdecl AICallback_R_BaseGetItem(CIdealObject*);  // 100c1be0
void __cdecl AICallback_R_TakeItem(CIdealObject*);  // 100c23e0
void __cdecl AICallback_R_Fighting(CIdealObjective*);  // 100c26d0
void __cdecl AICallback_R_BaseOrgCtrl(CIdealRule*);  // 100c2e60
void __cdecl AICallback_R_Fighting_Control(CIdealObject*);  // 100c3170
void __cdecl AICallback_R_Landing(CIdealRule*);  // 100c3370
void __cdecl AICallback_R_FightingEvas(CIdealRule*);  // 100c3430
void __cdecl AICallback_R_FightingPros(CIdealRule*);  // 100c3830
void __cdecl AICallback_R_FightingDuel(CIdealRule*);  // 100c3b10
void __cdecl AICallback_Say_Init(CIdealObject*);  // 100c3e10
void __cdecl AICallback_Say_event_entry(CIdealObject*, void*);  // 100c42a0
void __cdecl AICallback_C_BotSay_Init(CIdealObject*);  // 100c4530
void __cdecl AICallback_S_Respawn(CIdealObject*, void*);  // 100c45b0
void __cdecl AICallback_S_TakeItem(CIdealObject*);  // 100c46a0
void __cdecl AICallback_S_UpdateItem(CIdealObject*, void*);  // 100c48a0
void __cdecl AICallback_S_UpdateEnemy(CIdealObject*, void*);  // 100c4c40
void __cdecl AICallback_S_CheckAttack(CIdealObject*, int);  // 100c56c0
void __cdecl AICallback_S_Landing(CIdealSentence*);  // 100c5b50
void __cdecl AICallback_S_Walk(CIdealSentence*);  // 100c5be0
void __cdecl AICallback_S_BeginNewFighting(CIdealObject*, void*);  // 100c5c90
void __cdecl AICallback_S_DuringSooting(CIdealObject*);  // 100c5dc0
void __cdecl AICallback_S_NewLowFighting(CIdealObject*);  // 100c5f90
void __cdecl AICallback_S_UseMedipack(CIdealObject*);  // 100c6270
int __cdecl CreateRegisteredIdealXDataASSTeamInfo(unsigned int);  // 100c63d0
int __cdecl CreateRegisteredIdealXDataBotSay(unsigned int);  // 100c7060
int __cdecl CreateRegisteredIdealXDataCTFTeamInfo(unsigned int);  // 100c7c60
CIdealXData_DOM_TeamInfo* __cdecl CreateRegisteredIdealXDataDOMTeamInfo(unsigned int);  // 100c8720
int __cdecl CreateRegisteredIdealXDataEnemyPredict(unsigned int);  // 100c94d0
CSVPIdealBotObject* __cdecl CreateBotIdealWorldInstance(char*, int, int);  // 100f6080
CSVPIdealBotObject* __cdecl CreateBotObject(char*, int, int);  // 100f6180
int* __cdecl CreateRegisteredTorch(int, int, int);  // 10110c70
CEntity* __cdecl CreateRegisteredLightTorch(char*, int, int);  // 10110d70
CWorldspawn* __cdecl CreateRegisteredWorldspawn(char*, int, int);  // 101111a0
void __cdecl CommitPlayerEntityRespawnState(CEntity*);  // 10116cb0
void __cdecl PlayerDie(CEntity*, CEntity*, CEntity*);  // 10116d40
void __cdecl CorpseTouch(CEntity*, CEntity*, ShineCollisionPlane*, ShineCollisionSurface*);  // 10117160
void __cdecl CorpseThink(CEntity*);  // 10117240
void __cdecl SpawnPlayerCorpseAndResetModel(CEntity*, CEntity*, CEntity*);  // 10117560
void __cdecl PlayerThink(CEntity*);  // 10118760
void __cdecl PathCornerCallback_10119ec0(int, int);  // 10119ec0
void __cdecl EnableTriggerTouchAndModel(CEntity*);  // 1011a010
void __cdecl ClearEntityNextThinkTime(CEntity*);  // 1011a090
void __cdecl MarkEntityState39cActive(CEntity*);  // 1011a0f0
void __cdecl ActivateTriggerRelayOrMessage(CEntity*);  // 1011a160
void __cdecl UseTriggerRelayOrMessage(CEntity*, CEntity*, CEntity*);  // 1011a290
void __cdecl TouchTriggerMultipleByPlayer(CEntity*, CEntity*);  // 1011a300
void __cdecl EnableTriggerRelayThink(CEntity*);  // 1011a3f0
void __cdecl UseTriggerTargetEntities(CEntity*, CEntity*, CEntity*);  // 1011a520
void __cdecl ToggleEntitySolidVisibility(CEntity*);  // 1011a5a0
void __cdecl TouchTriggerHurtEntity(CEntity*, CEntity*);  // 1011a630
void __cdecl FireTriggerRelayTargets(CEntity*);  // 1011a780
void __cdecl DelayTriggerUse(int);  // 1011a800
void __cdecl HandleLightThink(CEntity*);  // 1011e0b0
void __cdecl ToggleTargetIndexedStringState(CEntity*);  // 1011e160
void __cdecl ResolveTargetPortalDestination(CEntity*);  // 1011e430
CSLightObject* __cdecl CreateRegisteredServerLight(char*, int, int);  // 1014acb0
CSSoundEmitter* __cdecl CreateRegisteredTargetSpeaker(char*, int, int);  // 1014b1b0
CSMovedGeomModelObject* __cdecl CreateRegisteredTriggerGravity(char*, int, int);  // 1014b7e0
CSViewVoiceObject* __cdecl CreateRegisteredViewvoice(char*, int, int);  // 1014bc00
}
