#include "../class_metadata.h"
#include "../registration_targets.h"
#include "../waypoint_triggers.h"

ShineEntityFactory g_sTriggerJumppadFactory(CreateRegisteredTriggerJumppad, &ServerFactories::registry,
    "trigger_jumppad", ENT_JUMP_PAD, 0, &CS_JumpPad_Trigger_ObjectMetadata::node);

ShineClassHierarchyNode CS_JumpPad_Trigger_ObjectMetadata::node("CS_JumpPad_Trigger_Object", &CS_Trigger_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_JumpPad_Trigger_Object)
