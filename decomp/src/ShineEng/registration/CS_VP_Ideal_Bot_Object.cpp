#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sIBotFlag2Factory(CreateBotIdealWorldInstance, &ServerFactories::registry,
    "i_bot", 41, 2, &CS_VP_Ideal_Bot_ObjectMetadata::node);
ShineEntityFactory g_sBotFlag2Factory(CreateBotObject, &ServerFactories::registry,
    "bot", 41, 2, &CS_VP_Ideal_Bot_ObjectMetadata::node);

ShineClassHierarchyNode CS_VP_Ideal_Bot_ObjectMetadata::node("CS_VP_Ideal_Bot_Object", &CS_Bot_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_VP_Ideal_Bot_Object)
