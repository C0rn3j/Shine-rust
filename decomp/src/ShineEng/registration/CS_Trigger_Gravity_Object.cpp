#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sTriggerGravityFactory(CreateRegisteredTriggerGravity, &ServerFactories::registry,
    "trigger_gravity", 74, 0, &CS_Trigger_Gravity_ObjectMetadata::node);

ShineClassHierarchyNode CS_Trigger_Gravity_ObjectMetadata::node("CS_Trigger_Gravity_Object", &CS_Trigger_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_Trigger_Gravity_Object)
