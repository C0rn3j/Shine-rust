#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sTriggerPushFactory(CreateRegisteredTriggerPush, &ServerFactories::registry,
    "trigger_push", 73, 0, &CS_Trigger_Push_ObjectMetadata::node);

ShineClassHierarchyNode CS_Trigger_Push_ObjectMetadata::node("CS_Trigger_Push_Object", &CS_Trigger_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_Trigger_Push_Object)
