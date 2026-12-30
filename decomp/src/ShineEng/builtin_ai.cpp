#include "builtin_ai.h"
#include "registration_targets.h"

extern "C" {
void __cdecl AICallback_Baster_Fighting_Control_Think(void*, int);
void __cdecl AICallback_Baster_Fighting_Control_event_entry(void*, void*);
int __cdecl AICallback_Baster_Fighting_Check(CIdealObjective*, int, int);
void __cdecl AICallback_Baster_Fighting_GetTargetsFild(CIdealObjective*);
int __cdecl AICallback_Baster_Fighting_CheckChild(CIdealObjective*, CIdealObject*);
void __cdecl AICallback_Baster_FightingEvas_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_Baster_FightingPros_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_Baster_FightingDuel_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_R_Baster_BaseGetItem(CIdealObject*, int, int, int);
void __cdecl AICallback_R_Baster_TakeItem(CIdealObject*);
void __cdecl AICallback_R_Baster_Fighting(CIdealObject*, int);
void __cdecl AICallback_R_Baster_BaseOrgCtrl(CIdealObject*);
void __cdecl AICallback_R_Baster_Fighting_Control(CIdealObject*);
void __cdecl AICallback_R_Baster_FightingEvas(CIdealObject*);
void __cdecl AICallback_R_Baster_FightingPros(CIdealObject*);
void __cdecl AICallback_R_Baster_FightingDuel(CIdealObject*);
void __cdecl AICallback_Mario_Fighting_Control_Think(CIdealObject*, int);
void __cdecl AICallback_Mario_Fighting_Control_event_entry(void*, void*);
void __cdecl AICallback_Mario_FindItem_Think(void*, int, void*);
int __cdecl AICallback_Mario_Fighting_Check(CIdealObjective*, int, int);
void __cdecl AICallback_Mario_Fighting_GetTargetsFild(CIdealObjective*);
int __cdecl AICallback_Mario_Fighting_CheckChild(CIdealObjective*, CIdealObject*);
void __cdecl AICallback_Mario_FightingEvas_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_Mario_FightingPros_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_Mario_FightingDuel_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_R_Mario_BaseGetItem(CIdealObject*, int, int, int);
int __cdecl AICallback_R_Mario_TakeItem(CIdealObject*);
void __cdecl AICallback_R_Mario_Fighting(CIdealObject*, int);
void __cdecl AICallback_R_Mario_BaseOrgCtrl(CIdealRule*);
void __cdecl AICallback_R_Mario_Fighting_Control(CIdealRule*);
void __cdecl AICallback_R_Mario_FightingEvas(CIdealRule*);
void __cdecl AICallback_R_Mario_FightingPros(CIdealRule*);
void __cdecl AICallback_R_Mario_FightingDuel(CIdealRule*);
void __cdecl AICallback_Lr300_Fighting_Control_Think(CIdealObject*, void*);
void __cdecl AICallback_Lr300_Fighting_Control_event_entry(CIdealObject*, IdealEventRecord*);
void __cdecl AICallback_Lr300_FindItem_Think(CIdealObjective*, void*, CIdealProcedure*);
void __cdecl AICallback_Lr300_Fighting_Check(CIdealObjective*, int, CIdealProcedure*);
void __cdecl AICallback_Lr300_Fighting_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_Lr300_Fighting_CheckChild(CIdealObjective*, IdealEventRecord*);
void __cdecl AICallback_Lr300_FightingEvas_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_Lr300_FightingPros_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_Lr300_FightingDuel_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_R_Lr300_BaseGetItem(CIdealObject*, int, int, int);
void __cdecl AICallback_R_Lr300_TakeItem(CIdealRule*);
void __cdecl AICallback_R_Lr300_Fighting(CIdealRule*);
void __cdecl AICallback_R_Lr300_BaseOrgCtrl(CIdealRule*);
void __cdecl AICallback_R_Lr300_FightingEvas(CIdealRule*);
void __cdecl AICallback_R_Lr300_FightingPros(CIdealRule*);
void __cdecl AICallback_R_Lr300_FightingDuel(CIdealRule*);
void __cdecl AICallback_Ron_Fighting_Control_Think(CIdealObject*, void*);
void __cdecl AICallback_Ron_Fighting_Control_event_entry(CIdealObject*, IdealEventRecord*);
void __cdecl AICallback_Ron_Fighting_Check(CIdealObjective*, int, CIdealProcedure*);
void __cdecl AICallback_Ron_Fighting_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_Ron_Fighting_CheckChild(CIdealObjective*, IdealEventRecord*);
void __cdecl AICallback_Ron_FightingEvas_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_Ron_FightingPros_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_Ron_FightingDuel_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_R_Ron_BaseGetItem(CIdealObject*, int, int, int);
void __cdecl AICallback_R_Ron_TakeItem(CIdealRule*);
void __cdecl AICallback_R_Ron_Fighting(CIdealObject*, int);
void __cdecl AICallback_R_Ron_FightingEvas(CIdealRule*);
void __cdecl AICallback_R_Ron_FightingPros(CIdealRule*);
void __cdecl AICallback_R_Ron_FightingDuel(CIdealRule*);
void __cdecl AICallback_Gregor_Fighting_Control_Think(CIdealObject*, void*);
void __cdecl AICallback_Gregor_Fighting_Control_event_entry(CIdealObject*, IdealEventRecord*);
void __cdecl AICallback_Gregor_Fighting_Check(CIdealObjective*, int, CIdealProcedure*);
void __cdecl AICallback_Gregor_Fighting_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_Gregor_Fighting_CheckChild(CIdealObjective*, IdealEventRecord*);
void __cdecl AICallback_Gregor_FightingEvas_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_Gregor_FightingPros_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_Gregor_FightingDuel_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_R_Gregor_BaseGetItem(CIdealObject*, int, int, int);
void __cdecl AICallback_R_Gregor_TakeItem(CIdealObject*);
void __cdecl AICallback_R_Gregor_Fighting(CIdealObject*, int);
void __cdecl AICallback_R_Gregor_FightingEvas(CIdealObject*);
void __cdecl AICallback_R_Gregor_FightingPros(CIdealObject*);
void __cdecl AICallback_R_Gregor_FightingDuel(CIdealObject*);
void __cdecl AICallback_ASS_Main_Think(void*, int);
void __cdecl AICallback_ASS_Main_Init(CIdealObject*);
void __cdecl AICallback_ASS_Main_event_entry(CIdealObject*, void*);
void __cdecl AICallback_ASS_R_Main(CIdealObject*);
void __cdecl AICallback_ASS_Commander_Check(void*, unsigned, void*);
void __cdecl AICallback_ASS_Commander_Think(CIdealObjective*, int, CIdealProcedure*);
void __cdecl AICallback_ASS_Commander_Init(CIdealObject*);
void __cdecl AICallback_ASS_Carrier_Check(void*, int, void*);
void __cdecl AICallback_ASS_Carrier_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_ASS_R_Carrier(CIdealObject*);
void __cdecl AICallback_ASS_BaseDefender_Check(void*, unsigned, void*);
void __cdecl AICallback_ASS_BaseDefender_Think(void*);
void __cdecl AICallback_ASS_BaseDefender_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_ASS_R_BaseDefender(CIdealObject*);
void __cdecl AICallback_ASS_CarrierDefender_Check(CIdealObjective*, void*, CIdealProcedure*);
void __cdecl AICallback_ASS_CarrierDefender_Think(CIdealObjective*, void*);
void __cdecl AICallback_ASS_CarrierDefender_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_ASS_R_CarrierDefender(CIdealRule*);
void __cdecl AICallback_ASS_FlagReturn_Check(CIdealObjective*, void*, CIdealProcedure*);
void __cdecl AICallback_ASS_FlagReturn_Think(CIdealObjective*, int);
void __cdecl AICallback_ASS_FlagReturn_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_ASS_R_FlagReturn(CIdealObject*);
void __cdecl AICallback_ASS_S_Carrier(CIdealObject*);
void __cdecl AICallback_ASS_S_UpdateSoldier(CIdealObject*, int);
void __cdecl AICallback_ASS_C_TeamState_Init(CIdealObject*);
void __cdecl AICallback_EE_Main_Think(CIdealObject*);
void __cdecl AICallback_EE_Main_Init(CIdealObject*);
void __cdecl AICallback_EE_R_LOVE_Process(CIdealRule*);
void __cdecl AICallback_EE_WOMAN_Control_Think(CIdealObjective*);
void __cdecl AICallback_EE_WOMAN_Control_CheckChild(CIdealObject*, IdealEventRecord*);
void __cdecl AICallback_EE_WOMAN_Process_Think(CIdealObject*);
void __cdecl AICallback_EE_WOMAN_Process_EventEntry(CIdealObjective*, int);
void __cdecl AICallback_EE_WOMAN_Process_CheckChild(CIdealObject*, IdealEventRecord*);
void __cdecl AICallback_EE_WOMAN_Process_Check(CIdealObject*, void*, CIdealProcedure*);
void __cdecl AICallback_EE_WOMAN_Go_Check(CIdealObjective*, void*, CIdealProcedure*);
void __cdecl AICallback_EE_WOMAN_Go_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_EE_WOMAN_Wait_Check(CIdealObjective*, void*, CIdealProcedure*);
void __cdecl AICallback_EE_WOMAN_Play_Init(CIdealObject*);
void __cdecl AICallback_EE_WOMAN_Play_CheckChild(CIdealObject*, IdealEventRecord*);
void __cdecl AICallback_EE_WOMAN_Play_Check(CIdealObjective*, void*, CIdealProcedure*);
void __cdecl AICallback_EE_WOMAN_Play_Think(CIdealObjective*);
int __cdecl AICallback_EE_WOMAN_DrinkingDeer_Check(CIdealObjective*, int, int);
void __cdecl AICallback_EE_WOMAN_DrinkingDeer_Think(CIdealObjective*);
int __cdecl AICallback_EE_WOMAN_Monika_Check(CIdealObjective*, int, int);
void __cdecl AICallback_EE_WOMAN_Monika_Think(CIdealObjective*);
int __cdecl AICallback_EE_WOMAN_Skheta_Check(CIdealObjective*, int, int);
void __cdecl AICallback_EE_WOMAN_Skheta_Think(CIdealObjective*, int);
int __cdecl AICallback_EE_WOMAN_BackSkheta_Check(CIdealObjective*, int, int);
void __cdecl AICallback_EE_WOMAN_BackSkheta_Think(CIdealObjective*, int);
void __cdecl AICallback_EE_MAN_Control_Think(CIdealObject*);
void __cdecl AICallback_EE_MAN_Control_EventEntry(CIdealObject*, int);
void __cdecl AICallback_EE_MAN_Control_CheckChild(CIdealObject*, IdealEventRecord*);
void __cdecl AICallback_EE_MAN_Process_EventEntry(CIdealObjective*, int);
void __cdecl AICallback_EE_MAN_Process_Check(CIdealObjective*, void*, CIdealProcedure*);
void __cdecl AICallback_EE_MAN_Go_Check(CIdealObjective*, void*, CIdealProcedure*);
void __cdecl AICallback_EE_MAN_Go_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_EE_MAN_Go_Think(CIdealObjective*);
void __cdecl AICallback_EE_MAN_Play_Check(CIdealObjective*, void*, CIdealProcedure*);
void __cdecl AICallback_EE_MAN_Deer_Check(CIdealObjective*, void*, CIdealProcedure*);
void __cdecl AICallback_EE_MAN_Deer_Think(CIdealObjective*);
void __cdecl AICallback_EE_MAN_Bill_Check(CIdealObjective*, void*, CIdealProcedure*);
void __cdecl AICallback_EE_MAN_Bill_Think(CIdealObjective*);
void __cdecl AICallback_EE_MAN_Skheta_Check(CIdealObjective*, void*, CIdealProcedure*);
void __cdecl AICallback_EE_MAN_Skheta_Think(CIdealObjective*);
}

BuiltInAIProcedureEntry g_aBuiltInAIProcedureTable[153] = {
    // Bot combat and item selection
    {"Baster_Fighting_Control_Think", (void*)AICallback_Baster_Fighting_Control_Think},
    {"Baster_Fighting_Control_event_entry", (void*)AICallback_Baster_Fighting_Control_event_entry},
    {"Baster_Fighting_Check", (void*)AICallback_Baster_Fighting_Check},
    {"Baster_Fighting_GetTargetsFild", (void*)AICallback_Baster_Fighting_GetTargetsFild},
    {"Baster_Fighting_CheckChild", (void*)AICallback_Baster_Fighting_CheckChild},
    {"Baster_FightingEvas_GetTargetsFild", (void*)AICallback_Baster_FightingEvas_GetTargetsFild},
    {"Baster_FightingPros_GetTargetsFild", (void*)AICallback_Baster_FightingPros_GetTargetsFild},
    {"Baster_FightingDuel_GetTargetsFild", (void*)AICallback_Baster_FightingDuel_GetTargetsFild},
    {"R_Baster_BaseGetItem", (void*)AICallback_R_Baster_BaseGetItem},
    {"R_Baster_TakeItem", (void*)AICallback_R_Baster_TakeItem},
    {"R_Baster_Fighting", (void*)AICallback_R_Baster_Fighting},
    {"R_Baster_BaseOrgCtrl", (void*)AICallback_R_Baster_BaseOrgCtrl},
    {"R_Baster_Fighting_Control", (void*)AICallback_R_Baster_Fighting_Control},
    {"R_Baster_FightingEvas", (void*)AICallback_R_Baster_FightingEvas},
    {"R_Baster_FightingPros", (void*)AICallback_R_Baster_FightingPros},
    {"R_Baster_FightingDuel", (void*)AICallback_R_Baster_FightingDuel},
    {"Mario_Fighting_Control_Think", (void*)AICallback_Mario_Fighting_Control_Think},
    {"Mario_Fighting_Control_event_entry", (void*)AICallback_Mario_Fighting_Control_event_entry},
    {"Mario_FindItem_Think", (void*)AICallback_Mario_FindItem_Think},
    {"Mario_Fighting_Check", (void*)AICallback_Mario_Fighting_Check},
    {"Mario_Fighting_GetTargetsFild", (void*)AICallback_Mario_Fighting_GetTargetsFild},
    {"Mario_Fighting_CheckChild", (void*)AICallback_Mario_Fighting_CheckChild},
    {"Mario_FightingEvas_GetTargetsFild", (void*)AICallback_Mario_FightingEvas_GetTargetsFild},
    {"Mario_FightingPros_GetTargetsFild", (void*)AICallback_Mario_FightingPros_GetTargetsFild},
    {"Mario_FightingDuel_GetTargetsFild", (void*)AICallback_Mario_FightingDuel_GetTargetsFild},
    {"R_Mario_BaseGetItem", (void*)AICallback_R_Mario_BaseGetItem},
    {"R_Mario_TakeItem", (void*)AICallback_R_Mario_TakeItem},
    {"R_Mario_Fighting", (void*)AICallback_R_Mario_Fighting},
    {"R_Mario_BaseOrgCtrl", (void*)AICallback_R_Mario_BaseOrgCtrl},
    {"R_Mario_Fighting_Control", (void*)AICallback_R_Mario_Fighting_Control},
    {"R_Mario_FightingEvas", (void*)AICallback_R_Mario_FightingEvas},
    {"R_Mario_FightingPros", (void*)AICallback_R_Mario_FightingPros},
    {"R_Mario_FightingDuel", (void*)AICallback_R_Mario_FightingDuel},
    {"Lr300_Fighting_Control_Think", (void*)AICallback_Lr300_Fighting_Control_Think},
    {"Lr300_Fighting_Control_event_entry", (void*)AICallback_Lr300_Fighting_Control_event_entry},
    {"Lr300_FindItem_Think", (void*)AICallback_Lr300_FindItem_Think},
    {"Lr300_Fighting_Check", (void*)AICallback_Lr300_Fighting_Check},
    {"Lr300_Fighting_GetTargetsFild", (void*)AICallback_Lr300_Fighting_GetTargetsFild},
    {"Lr300_Fighting_CheckChild", (void*)AICallback_Lr300_Fighting_CheckChild},
    {"Lr300_FightingEvas_GetTargetsFild", (void*)AICallback_Lr300_FightingEvas_GetTargetsFild},
    {"Lr300_FightingPros_GetTargetsFild", (void*)AICallback_Lr300_FightingPros_GetTargetsFild},
    {"Lr300_FightingDuel_GetTargetsFild", (void*)AICallback_Lr300_FightingDuel_GetTargetsFild},
    {"R_Lr300_BaseGetItem", (void*)AICallback_R_Lr300_BaseGetItem},
    {"R_Lr300_TakeItem", (void*)AICallback_R_Lr300_TakeItem},
    {"R_Lr300_Fighting", (void*)AICallback_R_Lr300_Fighting},
    {"R_Lr300_BaseOrgCtrl", (void*)AICallback_R_Lr300_BaseOrgCtrl},
    {"R_Lr300_Fighting_Control", (void*)AICallback_R_Baster_Fighting_Control},
    {"R_Lr300_FightingEvas", (void*)AICallback_R_Lr300_FightingEvas},
    {"R_Lr300_FightingPros", (void*)AICallback_R_Lr300_FightingPros},
    {"R_Lr300_FightingDuel", (void*)AICallback_R_Lr300_FightingDuel},
    {"Ron_Fighting_Control_Think", (void*)AICallback_Ron_Fighting_Control_Think},
    {"Ron_Fighting_Control_event_entry", (void*)AICallback_Ron_Fighting_Control_event_entry},
    {"Ron_Fighting_Check", (void*)AICallback_Ron_Fighting_Check},
    {"Ron_Fighting_GetTargetsFild", (void*)AICallback_Ron_Fighting_GetTargetsFild},
    {"Ron_Fighting_CheckChild", (void*)AICallback_Ron_Fighting_CheckChild},
    {"Ron_FightingEvas_GetTargetsFild", (void*)AICallback_Ron_FightingEvas_GetTargetsFild},
    {"Ron_FightingPros_GetTargetsFild", (void*)AICallback_Ron_FightingPros_GetTargetsFild},
    {"Ron_FightingDuel_GetTargetsFild", (void*)AICallback_Ron_FightingDuel_GetTargetsFild},
    {"R_Ron_BaseGetItem", (void*)AICallback_R_Ron_BaseGetItem},
    {"R_Ron_TakeItem", (void*)AICallback_R_Ron_TakeItem},
    {"R_Ron_Fighting", (void*)AICallback_R_Ron_Fighting},
    {"R_Ron_BaseOrgCtrl", (void*)AICallback_R_Lr300_BaseOrgCtrl},
    {"R_Ron_Fighting_Control", (void*)AICallback_R_Baster_Fighting_Control},
    {"R_Ron_FightingEvas", (void*)AICallback_R_Ron_FightingEvas},
    {"R_Ron_FightingPros", (void*)AICallback_R_Ron_FightingPros},
    {"R_Ron_FightingDuel", (void*)AICallback_R_Ron_FightingDuel},
    {"Gregor_Fighting_Control_Think", (void*)AICallback_Gregor_Fighting_Control_Think},
    {"Gregor_Fighting_Control_event_entry", (void*)AICallback_Gregor_Fighting_Control_event_entry},
    {"Gregor_Fighting_Check", (void*)AICallback_Gregor_Fighting_Check},
    {"Gregor_Fighting_GetTargetsFild", (void*)AICallback_Gregor_Fighting_GetTargetsFild},
    {"Gregor_Fighting_CheckChild", (void*)AICallback_Gregor_Fighting_CheckChild},
    {"Gregor_FightingEvas_GetTargetsFild", (void*)AICallback_Gregor_FightingEvas_GetTargetsFild},
    {"Gregor_FightingPros_GetTargetsFild", (void*)AICallback_Gregor_FightingPros_GetTargetsFild},
    {"Gregor_FightingDuel_GetTargetsFild", (void*)AICallback_Gregor_FightingDuel_GetTargetsFild},
    {"R_Gregor_BaseGetItem", (void*)AICallback_R_Gregor_BaseGetItem},
    {"R_Gregor_TakeItem", (void*)AICallback_R_Gregor_TakeItem},
    {"R_Gregor_Fighting", (void*)AICallback_R_Gregor_Fighting},
    {"R_Gregor_BaseOrgCtrl", (void*)AICallback_R_Lr300_BaseOrgCtrl},
    {"R_Gregor_Fighting_Control", (void*)AICallback_R_Baster_Fighting_Control},
    {"R_Gregor_FightingEvas", (void*)AICallback_R_Gregor_FightingEvas},
    {"R_Gregor_FightingPros", (void*)AICallback_R_Gregor_FightingPros},
    {"R_Gregor_FightingDuel", (void*)AICallback_R_Gregor_FightingDuel},
    // Assault
    {"ASS_Main_Think", (void*)AICallback_ASS_Main_Think},
    {"ASS_Main_Init", (void*)AICallback_ASS_Main_Init},
    {"ASS_Main_event_entry", (void*)AICallback_ASS_Main_event_entry},
    {"ASS_Main_Check", (void*)AICallback_ASS_Main_Check},
    {"ASS_R_Main", (void*)AICallback_ASS_R_Main},
    {"ASS_Commander_Check", (void*)AICallback_ASS_Commander_Check},
    {"ASS_Commander_Think", (void*)AICallback_ASS_Commander_Think},
    {"ASS_Commander_Init", (void*)AICallback_ASS_Commander_Init},
    {"ASS_Carrier_Check", (void*)AICallback_ASS_Carrier_Check},
    {"ASS_Carrier_GetTargetsFild", (void*)AICallback_ASS_Carrier_GetTargetsFild},
    {"ASS_R_Carrier", (void*)AICallback_ASS_R_Carrier},
    {"ASS_BaseDefender_Check", (void*)AICallback_ASS_BaseDefender_Check},
    {"ASS_BaseDefender_Think", (void*)AICallback_ASS_BaseDefender_Think},
    {"ASS_BaseDefender_GetTargetsFild", (void*)AICallback_ASS_BaseDefender_GetTargetsFild},
    {"ASS_R_BaseDefender", (void*)AICallback_ASS_R_BaseDefender},
    {"ASS_CarrierDefender_Check", (void*)AICallback_ASS_CarrierDefender_Check},
    {"ASS_CarrierDefender_Think", (void*)AICallback_ASS_CarrierDefender_Think},
    {"ASS_CarrierDefender_GetTargetsFild", (void*)AICallback_ASS_CarrierDefender_GetTargetsFild},
    {"ASS_R_CarrierDefender", (void*)AICallback_ASS_R_CarrierDefender},
    {"ASS_FlagReturn_Check", (void*)AICallback_ASS_FlagReturn_Check},
    {"ASS_FlagReturn_Think", (void*)AICallback_ASS_FlagReturn_Think},
    {"ASS_FlagReturn_GetTargetsFild", (void*)AICallback_ASS_FlagReturn_GetTargetsFild},
    {"ASS_R_FlagReturn", (void*)AICallback_ASS_R_FlagReturn},
    {"ASS_S_Carrier", (void*)AICallback_ASS_S_Carrier},
    {"ASS_S_UpdateSoldier", (void*)AICallback_ASS_S_UpdateSoldier},
    {"ASS_C_TeamState", (void*)AICallback_ASS_C_TeamState},
    {"ASS_C_TeamState_Init", (void*)AICallback_ASS_C_TeamState_Init},
    // Ambient actors
    {"EE_Main_Think", (void*)AICallback_EE_Main_Think},
    {"EE_Main_Init", (void*)AICallback_EE_Main_Init},
    {"EE_Main_event_entry", (void*)SPI_jnmInit},
    {"EE_Main_Check", (void*)AICallback_ASS_Main_Check},
    {"EE_R_LOVE_Process", (void*)AICallback_EE_R_LOVE_Process},
    {"EE_WOMAN_Control_Think", (void*)AICallback_EE_WOMAN_Control_Think},
    {"EE_WOMAN_Control_EventEntry", (void*)SPI_jnmInit},
    {"EE_WOMAN_Control_CheckChild", (void*)AICallback_EE_WOMAN_Control_CheckChild},
    {"EE_WOMAN_Process_Think", (void*)AICallback_EE_WOMAN_Process_Think},
    {"EE_WOMAN_Process_EventEntry", (void*)AICallback_EE_WOMAN_Process_EventEntry},
    {"EE_WOMAN_Process_CheckChild", (void*)AICallback_EE_WOMAN_Process_CheckChild},
    {"EE_WOMAN_Process_Check", (void*)AICallback_EE_WOMAN_Process_Check},
    {"EE_WOMAN_Go_Check", (void*)AICallback_EE_WOMAN_Go_Check},
    {"EE_WOMAN_Go_GetTargetsFild", (void*)AICallback_EE_WOMAN_Go_GetTargetsFild},
    {"EE_WOMAN_Wait_Check", (void*)AICallback_EE_WOMAN_Wait_Check},
    {"EE_WOMAN_Play_Init", (void*)AICallback_EE_WOMAN_Play_Init},
    {"EE_WOMAN_Play_CheckChild", (void*)AICallback_EE_WOMAN_Play_CheckChild},
    {"EE_WOMAN_Play_Check", (void*)AICallback_EE_WOMAN_Play_Check},
    {"EE_WOMAN_Play_Think", (void*)AICallback_EE_WOMAN_Play_Think},
    {"EE_WOMAN_DrinkingDeer_Check", (void*)AICallback_EE_WOMAN_DrinkingDeer_Check},
    {"EE_WOMAN_DrinkingDeer_Think", (void*)AICallback_EE_WOMAN_DrinkingDeer_Think},
    {"EE_WOMAN_Monika_Check", (void*)AICallback_EE_WOMAN_Monika_Check},
    {"EE_WOMAN_Monika_Think", (void*)AICallback_EE_WOMAN_Monika_Think},
    {"EE_WOMAN_Skheta_Check", (void*)AICallback_EE_WOMAN_Skheta_Check},
    {"EE_WOMAN_Skheta_Think", (void*)AICallback_EE_WOMAN_Skheta_Think},
    {"EE_WOMAN_BackSkheta_Check", (void*)AICallback_EE_WOMAN_BackSkheta_Check},
    {"EE_WOMAN_BackSkheta_Think", (void*)AICallback_EE_WOMAN_BackSkheta_Think},
    {"EE_MAN_Control_Think", (void*)AICallback_EE_MAN_Control_Think},
    {"EE_MAN_Control_EventEntry", (void*)AICallback_EE_MAN_Control_EventEntry},
    {"EE_MAN_Control_CheckChild", (void*)AICallback_EE_MAN_Control_CheckChild},
    {"EE_MAN_Process_EventEntry", (void*)AICallback_EE_MAN_Process_EventEntry},
    {"EE_MAN_Process_CheckChild", (void*)SPI_jnmInit},
    {"EE_MAN_Process_Check", (void*)AICallback_EE_MAN_Process_Check},
    {"EE_MAN_Go_Check", (void*)AICallback_EE_MAN_Go_Check},
    {"EE_MAN_Go_GetTargetsFild", (void*)AICallback_EE_MAN_Go_GetTargetsFild},
    {"EE_MAN_Go_Think", (void*)AICallback_EE_MAN_Go_Think},
    {"EE_MAN_Play_Check", (void*)AICallback_EE_MAN_Play_Check},
    {"EE_MAN_Deer_Check", (void*)AICallback_EE_MAN_Deer_Check},
    {"EE_MAN_Deer_Think", (void*)AICallback_EE_MAN_Deer_Think},
    {"EE_MAN_Bill_Check", (void*)AICallback_EE_MAN_Bill_Check},
    {"EE_MAN_Bill_Think", (void*)AICallback_EE_MAN_Bill_Think},
    {"EE_MAN_Skheta_Check", (void*)AICallback_EE_MAN_Skheta_Check},
    {"EE_MAN_Skheta_Think", (void*)AICallback_EE_MAN_Skheta_Think},
    {0, 0, 0}
};

// Sampled by advancing an unsigned byte cursor.
extern "C" {
// Both tables use the same permutation. The floating-point version rounds
// n / 256 to four decimal places, including upward rounding at ties.
#define FAST_RANDOM_VALUES(X) \
    X(164), X(112), X(236), X( 73), X( 51), X(188), X(178), X(199), \
    X( 22), X( 20), X( 88), X(185), X(223), X(240), X( 33), X(110), \
    X(247), X( 64), X( 31), X(161), X( 42), X(154), X(183), X(160), \
    X(222), X( 67), X(158), X( 62), X( 30), X(173), X( 61), X( 32), \
    X(242), X(  1), X(197), X(191), X(111), X( 48), X(198), X(108), \
    X(207), X(102), X(239), X(151), X(180), X(114), X( 41), X(209), \
    X(101), X( 66), X(243), X(189), X(126), X( 93), X( 10), X(123), \
    X(227), X(  5), X( 44), X(144), X(105), X(221), X( 43), X( 37), \
    X( 26), X(134), X(194), X(129), X(163), X(253), X(131), X( 25), \
    X(107), X(172), X(211), X(125), X(200), X(104), X(210), X( 59), \
    X(230), X( 81), X(219), X( 54), X( 11), X(205), X(171), X(116), \
    X( 94), X(128), X(202), X( 55), X(145), X(  2), X( 92), X(  6), \
    X( 49), X(250), X(139), X( 27), X( 79), X(162), X(251), X( 46), \
    X(159), X( 97), X( 19), X( 77), X(124), X( 70), X(204), X( 21), \
    X(206), X(225), X(  7), X(138), X( 71), X(141), X( 23), X(187), \
    X(120), X( 75), X(115), X(155), X( 12), X(170), X(168), X(  0), \
    X( 89), X(157), X(224), X(179), X(235), X( 86), X( 90), X(106), \
    X(136), X(166), X(146), X(142), X(174), X( 96), X( 68), X(246), \
    X(238), X(103), X( 87), X(220), X(148), X(216), X(100), X(137), \
    X( 53), X( 63), X( 47), X(119), X(113), X(169), X(228), X( 17), \
    X( 39), X( 40), X( 78), X(195), X( 18), X( 99), X(176), X(203), \
    X( 85), X(133), X( 69), X(212), X( 95), X( 38), X(182), X(143), \
    X(127), X(121), X(130), X( 60), X( 76), X(193), X( 50), X(135), \
    X(167), X(201), X( 24), X( 98), X(231), X( 16), X( 83), X(153), \
    X( 34), X( 14), X( 91), X(149), X(175), X( 72), X(237), X(122), \
    X(  3), X(  8), X( 82), X( 29), X(184), X( 80), X(152), X(190), \
    X(117), X(248), X(109), X( 28), X( 45), X(156), X( 52), X( 36), \
    X(118), X(226), X( 74), X(218), X(132), X(165), X(249), X(192), \
    X(241), X(254), X(196), X( 35), X(181), X(217), X( 65), X( 84), \
    X(186), X(  9), X(  4), X( 56), X( 58), X( 13), X(229), X(233), \
    X(232), X(214), X(244), X(208), X(245), X(255), X(252), X(177), \
    X(234), X(140), X( 15), X(215), X(213), X(147), X( 57), X(150),
#define BYTE_VALUE(n) n
#define UNIT_VALUE(n) ((float)(((n) * 10000 + 128) / 256) / 10000.0f)
unsigned char g_fastRandBytes[256] = {FAST_RANDOM_VALUES(BYTE_VALUE)};
float g_aFastRandTable256[256] = {FAST_RANDOM_VALUES(UNIT_VALUE)};
#undef UNIT_VALUE
#undef BYTE_VALUE
#undef FAST_RANDOM_VALUES
}
