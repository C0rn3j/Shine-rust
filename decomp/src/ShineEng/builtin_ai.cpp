#include "builtin_ai.h"
#include "registration_targets.h"

struct CIdealProcedure;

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
void __cdecl AICallback_R_Mario_BaseOrgCtrl(CIdealObject*);
void __cdecl AICallback_R_Mario_Fighting_Control(CIdealObject*);
void __cdecl AICallback_R_Mario_FightingEvas(CIdealObject*);
void __cdecl AICallback_R_Mario_FightingPros(CIdealObject*);
void __cdecl AICallback_R_Mario_FightingDuel(CIdealObject*);
void __cdecl AICallback_Lr300_Fighting_Control_Think(CIdealObject*, int);
void __cdecl AICallback_Lr300_Fighting_Control_event_entry(void*, void*);
void __cdecl AICallback_Lr300_FindItem_Think(void*, int, void*);
int __cdecl AICallback_Lr300_Fighting_Check(CIdealObjective*, int, int);
void __cdecl AICallback_Lr300_Fighting_GetTargetsFild(CIdealObjective*);
int __cdecl AICallback_Lr300_Fighting_CheckChild(CIdealObjective*, CIdealObject*);
void __cdecl AICallback_Lr300_FightingEvas_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_Lr300_FightingPros_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_Lr300_FightingDuel_GetTargetsFild(CIdealObjective*, int, int);
void __cdecl AICallback_R_Lr300_BaseGetItem(CIdealObject*, int, int, int);
void __cdecl AICallback_R_Lr300_TakeItem(CIdealObject*);
void __cdecl AICallback_R_Lr300_Fighting(CIdealObject*, int);
void __cdecl AICallback_R_Lr300_BaseOrgCtrl(CIdealObject*);
void __cdecl AICallback_R_Lr300_FightingEvas(CIdealObject*);
void __cdecl AICallback_R_Lr300_FightingPros(CIdealObject*);
void __cdecl AICallback_R_Lr300_FightingDuel(CIdealObject*);
void __cdecl AICallback_Ron_Fighting_Control_Think(CIdealObject*, int);
void __cdecl AICallback_Ron_Fighting_Control_event_entry(void*, void*);
int __cdecl AICallback_Ron_Fighting_Check(CIdealObjective*, int, int);
void __cdecl AICallback_Ron_Fighting_GetTargetsFild(CIdealObjective*);
int __cdecl AICallback_Ron_Fighting_CheckChild(CIdealObjective*, CIdealObject*);
void __cdecl AICallback_Ron_FightingEvas_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_Ron_FightingPros_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_Ron_FightingDuel_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_R_Ron_BaseGetItem(CIdealObject*, int, int, int);
void __cdecl AICallback_R_Ron_TakeItem(CIdealObject*);
void __cdecl AICallback_R_Ron_Fighting(CIdealObject*, int);
void __cdecl AICallback_R_Ron_FightingEvas(CIdealObject*);
void __cdecl AICallback_R_Ron_FightingPros(CIdealObject*);
void __cdecl AICallback_R_Ron_FightingDuel(CIdealObject*);
void __cdecl AICallback_Gregor_Fighting_Control_Think(CIdealObject*, int);
void __cdecl AICallback_Gregor_Fighting_Control_event_entry(void*, void*);
int __cdecl AICallback_Gregor_Fighting_Check(CIdealObjective*, int, int);
void __cdecl AICallback_Gregor_Fighting_GetTargetsFild(CIdealObjective*);
int __cdecl AICallback_Gregor_Fighting_CheckChild(CIdealObjective*, CIdealObject*);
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
void __cdecl AICallback_ASS_Commander_Think(CIdealObjective*, int, int);
void __cdecl AICallback_ASS_Commander_Init(CIdealObject*);
void __cdecl AICallback_ASS_Carrier_Check(void*, int, void*);
void __cdecl AICallback_ASS_Carrier_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_ASS_R_Carrier(CIdealObject*);
void __cdecl AICallback_ASS_BaseDefender_Check(void*, unsigned, void*);
void __cdecl AICallback_ASS_BaseDefender_Think(void*);
void __cdecl AICallback_ASS_BaseDefender_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_ASS_R_BaseDefender(CIdealObject*);
int __cdecl AICallback_ASS_CarrierDefender_Check(CIdealObjective*, int, int);
void __cdecl AICallback_ASS_CarrierDefender_Think(CIdealObjective*);
void __cdecl AICallback_ASS_CarrierDefender_GetTargetsFild(CIdealObjective*);
void __cdecl AICallback_ASS_R_CarrierDefender(CIdealRule*);
int __cdecl AICallback_ASS_FlagReturn_Check(CIdealObjective*, int, int);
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
int __cdecl AICallback_EE_MAN_Control_CheckChild(CIdealObject*, CIdealObject*);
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
float g_aFastRandTable256[256] = {
    0.6406f, 0.4375f, 0.9219f, 0.2852f, 0.1992f, 0.7344f, 0.6953f, 0.7773f,
    0.0859f, 0.0781f, 0.3438f, 0.7227f, 0.8711f, 0.9375f, 0.1289f, 0.4297f,
    0.9648f, 0.2500f, 0.1211f, 0.6289f, 0.1641f, 0.6016f, 0.7148f, 0.6250f,
    0.8672f, 0.2617f, 0.6172f, 0.2422f, 0.1172f, 0.6758f, 0.2383f, 0.1250f,
    0.9453f, 0.0039f, 0.7695f, 0.7461f, 0.4336f, 0.1875f, 0.7734f, 0.4219f,
    0.8086f, 0.3984f, 0.9336f, 0.5898f, 0.7031f, 0.4453f, 0.1602f, 0.8164f,
    0.3945f, 0.2578f, 0.9492f, 0.7383f, 0.4922f, 0.3633f, 0.0391f, 0.4805f,
    0.8867f, 0.0195f, 0.1719f, 0.5625f, 0.4102f, 0.8633f, 0.1680f, 0.1445f,
    0.1016f, 0.5234f, 0.7578f, 0.5039f, 0.6367f, 0.9883f, 0.5117f, 0.0977f,
    0.4180f, 0.6719f, 0.8242f, 0.4883f, 0.7813f, 0.4063f, 0.8203f, 0.2305f,
    0.8984f, 0.3164f, 0.8555f, 0.2109f, 0.0430f, 0.8008f, 0.6680f, 0.4531f,
    0.3672f, 0.5000f, 0.7891f, 0.2148f, 0.5664f, 0.0078f, 0.3594f, 0.0234f,
    0.1914f, 0.9766f, 0.5430f, 0.1055f, 0.3086f, 0.6328f, 0.9805f, 0.1797f,
    0.6211f, 0.3789f, 0.0742f, 0.3008f, 0.4844f, 0.2734f, 0.7969f, 0.0820f,
    0.8047f, 0.8789f, 0.0273f, 0.5391f, 0.2773f, 0.5508f, 0.0898f, 0.7305f,
    0.4688f, 0.2930f, 0.4492f, 0.6055f, 0.0469f, 0.6641f, 0.6563f, 0.0000f,
    0.3477f, 0.6133f, 0.8750f, 0.6992f, 0.9180f, 0.3359f, 0.3516f, 0.4141f,
    0.5313f, 0.6484f, 0.5703f, 0.5547f, 0.6797f, 0.3750f, 0.2656f, 0.9609f,
    0.9297f, 0.4023f, 0.3398f, 0.8594f, 0.5781f, 0.8438f, 0.3906f, 0.5352f,
    0.2070f, 0.2461f, 0.1836f, 0.4648f, 0.4414f, 0.6602f, 0.8906f, 0.0664f,
    0.1523f, 0.1563f, 0.3047f, 0.7617f, 0.0703f, 0.3867f, 0.6875f, 0.7930f,
    0.3320f, 0.5195f, 0.2695f, 0.8281f, 0.3711f, 0.1484f, 0.7109f, 0.5586f,
    0.4961f, 0.4727f, 0.5078f, 0.2344f, 0.2969f, 0.7539f, 0.1953f, 0.5273f,
    0.6523f, 0.7852f, 0.0938f, 0.3828f, 0.9023f, 0.0625f, 0.3242f, 0.5977f,
    0.1328f, 0.0547f, 0.3555f, 0.5820f, 0.6836f, 0.2813f, 0.9258f, 0.4766f,
    0.0117f, 0.0313f, 0.3203f, 0.1133f, 0.7188f, 0.3125f, 0.5938f, 0.7422f,
    0.4570f, 0.9688f, 0.4258f, 0.1094f, 0.1758f, 0.6094f, 0.2031f, 0.1406f,
    0.4609f, 0.8828f, 0.2891f, 0.8516f, 0.5156f, 0.6445f, 0.9727f, 0.7500f,
    0.9414f, 0.9922f, 0.7656f, 0.1367f, 0.7070f, 0.8477f, 0.2539f, 0.3281f,
    0.7266f, 0.0352f, 0.0156f, 0.2188f, 0.2266f, 0.0508f, 0.8945f, 0.9102f,
    0.9063f, 0.8359f, 0.9531f, 0.8125f, 0.9570f, 0.9961f, 0.9844f, 0.6914f,
    0.9141f, 0.5469f, 0.0586f, 0.8398f, 0.8320f, 0.5742f, 0.2227f, 0.5859f,
};
}
