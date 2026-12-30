#ifndef SHINE_DECOMP_CLASS_METADATA_H
#define SHINE_DECOMP_CLASS_METADATA_H

#include "registry.h"

struct ServerFactories {
    static ShineDualIndexRegistry registry;
};
struct CIdealExtendedDataMetadata {
    static ShineDualIndexRegistry registry;
    static ShineClassHierarchyNode node;
    static ShineClassHierarchyNode* GetNode();
    void PrintHierarchy(_iobuf* file);
};
struct CIdeal_AI_WorldMetadata {
    static ShineAiCallbackRegistry registry;
    static ShineClassHierarchyNode node;
    static ShineClassHierarchyNode* GetNode();
    void PrintHierarchy(_iobuf* file);
};

#define DECLARE_METADATA(type) \
    struct type##Metadata { static ShineClassHierarchyNode node; }
#define DECLARE_PRINTABLE_METADATA(type) \
    struct type##Metadata { \
        static ShineClassHierarchyNode node; \
        static ShineClassHierarchyNode* GetNode(); \
        void PrintHierarchy(_iobuf* file); \
    }
DECLARE_PRINTABLE_METADATA(CServer);
DECLARE_PRINTABLE_METADATA(CSObject);
DECLARE_PRINTABLE_METADATA(CS_Base_Sell_Object);
DECLARE_PRINTABLE_METADATA(CS_Blaster_Sell_Object);
DECLARE_PRINTABLE_METADATA(CS_Grenade_Object);
DECLARE_METADATA(CS_Mine_Object);
DECLARE_PRINTABLE_METADATA(CS_Missile_Object);
DECLARE_METADATA(CS_Plasma_Sell_Object);
DECLARE_METADATA(CS_Shell_Object);
DECLARE_PRINTABLE_METADATA(CS_SSonic_Sell_Object);
DECLARE_METADATA(CS_BodyQue_Object);
DECLARE_METADATA(CS_BornEgg_Object);
DECLARE_METADATA(CS_Debris_Object);
DECLARE_METADATA(CS_Gib_Object);
DECLARE_METADATA(CS_Piece_Object);
DECLARE_METADATA(CS_Spark_Object);
DECLARE_METADATA(CS_Particle_Object);
DECLARE_METADATA(CS_Volume_Object);
DECLARE_METADATA(CS_AirCar_Object);
DECLARE_METADATA(CS_Car_Object);
DECLARE_PRINTABLE_METADATA(CS_AnyThing_Object);
DECLARE_PRINTABLE_METADATA(CS_Box_Object);
DECLARE_METADATA(CS_ItemBox_Object);
DECLARE_PRINTABLE_METADATA(CS_Buhh_Object);
DECLARE_PRINTABLE_METADATA(CS_VolumeBuhh_Object);
DECLARE_PRINTABLE_METADATA(CS_PowerupItem_Object);
DECLARE_PRINTABLE_METADATA(CS_AmmoItem_Object);
DECLARE_PRINTABLE_METADATA(CS_ArmorItem_Object);
DECLARE_PRINTABLE_METADATA(CS_BaseItem_Object);
DECLARE_METADATA(CS_DraggedItem_Object);
DECLARE_PRINTABLE_METADATA(CS_Flag_Object);
DECLARE_PRINTABLE_METADATA(CS_HealthItem_Object);
DECLARE_PRINTABLE_METADATA(CS_MedicalPack_Object);
DECLARE_PRINTABLE_METADATA(CS_WeaponItem_Object);
DECLARE_PRINTABLE_METADATA(CS_Bot_Object);
DECLARE_PRINTABLE_METADATA(CS_Entity_Object);
DECLARE_METADATA(CS_Humans_Object);
DECLARE_METADATA(CS_VP_Bot_Object);
DECLARE_PRINTABLE_METADATA(CS_Moved_Object);
DECLARE_PRINTABLE_METADATA(CS_AirCar_Landing_Object);
DECLARE_PRINTABLE_METADATA(CS_AirCar_Path_Corner_Object);
DECLARE_PRINTABLE_METADATA(CS_AirCarBirth_Object);
DECLARE_PRINTABLE_METADATA(CS_BoxStack_Object);
DECLARE_PRINTABLE_METADATA(CS_Cran_Path_Corner_Object);
DECLARE_METADATA(CS_EnvironmentPointsMarker_Object);
DECLARE_PRINTABLE_METADATA(CS_Path_Corner_Object);
DECLARE_METADATA(CS_Player_Start_Object);
DECLARE_METADATA(CS_ReferenceDebugMarker_Object);
DECLARE_PRINTABLE_METADATA(CS_Service_Object);
DECLARE_METADATA(CS_SmokeTracer_Object);
DECLARE_PRINTABLE_METADATA(CS_JumpPad_Trigger_Object);
DECLARE_PRINTABLE_METADATA(CS_Teleport_Trigger_Object);
DECLARE_PRINTABLE_METADATA(CS_Teleporter_Dest_Object);
DECLARE_PRINTABLE_METADATA(CS_Trigger_Object);
DECLARE_PRINTABLE_METADATA(CS_Trigger_Push_Object);
DECLARE_METADATA(CS_TriggerMultiple_Object);
DECLARE_PRINTABLE_METADATA(CS_MGM_Breakable_Object);
DECLARE_PRINTABLE_METADATA(CS_MGM_Button_Object);
DECLARE_PRINTABLE_METADATA(CS_MGM_Cran_Object);
DECLARE_PRINTABLE_METADATA(CS_MGM_Door_Object);
DECLARE_METADATA(CS_MGM_Floor_Object);
DECLARE_PRINTABLE_METADATA(CS_MGM_Plat_Object);
DECLARE_METADATA(CS_MGM_RealLift_Object);
DECLARE_PRINTABLE_METADATA(CS_MGM_Rotate_Object);
DECLARE_PRINTABLE_METADATA(CS_MGM_RotDoor_Object);
DECLARE_PRINTABLE_METADATA(CS_MGM_Train_Object);
DECLARE_PRINTABLE_METADATA(CS_MGM_Wall_Object);
DECLARE_PRINTABLE_METADATA(CS_MovedGeomModel_Object);
DECLARE_PRINTABLE_METADATA(CIdealXData_ASS_TeamInfo);
DECLARE_PRINTABLE_METADATA(CIdealXData_BotSay);
DECLARE_PRINTABLE_METADATA(CIdealXData_CTF_TeamInfo);
DECLARE_PRINTABLE_METADATA(CIdealXData_DOM_TeamInfo);
DECLARE_PRINTABLE_METADATA(CIdealXData_EnemyPredict);
DECLARE_PRINTABLE_METADATA(CIdeal_Circumstance_Object);
DECLARE_PRINTABLE_METADATA(CIdeal_Instruction_Object);
DECLARE_METADATA(CIdeal_Interrupt_Object);
DECLARE_PRINTABLE_METADATA(CIdeal_Objective_Object);
DECLARE_PRINTABLE_METADATA(CIdeal_Procedure_Object);
DECLARE_PRINTABLE_METADATA(CIdeal_Rule_Object);
DECLARE_PRINTABLE_METADATA(CIdeal_Sentence_Object);
DECLARE_PRINTABLE_METADATA(CIdeal_WorldSpawn_Object);
DECLARE_PRINTABLE_METADATA(CIdealObject);
DECLARE_PRINTABLE_METADATA(CS_VP_Ideal_Bot_Object);
DECLARE_PRINTABLE_METADATA(CWorld_Event);
DECLARE_PRINTABLE_METADATA(CWorld_Event_Heap);
DECLARE_PRINTABLE_METADATA(CReferenceMapPoint);
DECLARE_PRINTABLE_METADATA(CReferenceMapPointCluster);
DECLARE_METADATA(CS_Sleeve_Object);
DECLARE_METADATA(CS_Temp_Object);
DECLARE_PRINTABLE_METADATA(CS_Torch_Object);
DECLARE_PRINTABLE_METADATA(CS_WorldSpawn_Object);
DECLARE_PRINTABLE_METADATA(CShineObject);
DECLARE_PRINTABLE_METADATA(CS_Light_Object);
DECLARE_METADATA(CS_LightStyle_Object);
DECLARE_METADATA(CS_ShockWave_Object);
DECLARE_PRINTABLE_METADATA(CS_Target_Speaker_Object);
DECLARE_PRINTABLE_METADATA(CS_Trigger_Gravity_Object);
DECLARE_PRINTABLE_METADATA(CS_ViewVoice_Object);
#undef DECLARE_METADATA

#undef DECLARE_PRINTABLE_METADATA

extern "C" char g_szEmptyString[];

// Each class static gets a guarded exit callback. VC6 shares guard bits
// within a translation unit, including the two registry/node pairs above.
#define DEFINE_HIERARCHY_ACCESSORS(type) \
    ShineClassHierarchyNode* type##Metadata::GetNode() { return &node; } \
    void type##Metadata::PrintHierarchy(_iobuf* file) { node.PrintTree(file, g_szEmptyString); }

#endif
