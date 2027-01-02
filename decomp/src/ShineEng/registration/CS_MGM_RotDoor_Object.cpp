#include "../class_metadata.h"
#include "../registration_targets.h"
#include "../mover_types.h"

ShineEntityFactory g_sFuncDoorRotatingFactory(CreateRegisteredFuncDoorRotating, &ServerFactories::registry,
    "func_door_rotating", Mover::RotatingDoor, 0, &CS_MGM_RotDoor_ObjectMetadata::node);

ShineClassHierarchyNode CS_MGM_RotDoor_ObjectMetadata::node("CS_MGM_RotDoor_Object", &CS_MGM_Door_ObjectMetadata::node);

DEFINE_HIERARCHY_ACCESSORS(CS_MGM_RotDoor_Object)
