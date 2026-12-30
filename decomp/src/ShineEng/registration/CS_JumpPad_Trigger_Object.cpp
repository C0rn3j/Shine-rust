#include "../class_metadata.h"
#include "../registration_targets.h"

ShineEntityFactory g_sTriggerJumppadFactory(CreateRegisteredTriggerJumppad, &ServerFactories::registry,
    "trigger_jumppad", 70, 0, &CS_JumpPad_Trigger_ObjectMetadata::node);

ShineClassHierarchyNode CS_JumpPad_Trigger_ObjectMetadata::node("CS_JumpPad_Trigger_Object", &CS_Trigger_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_JumpPad_Trigger_Object)
