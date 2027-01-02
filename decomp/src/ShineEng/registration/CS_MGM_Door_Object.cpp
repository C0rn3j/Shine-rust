#include "../class_metadata.h"
#include "../registration_targets.h"
#include "../mover_types.h"

ShineEntityFactory g_sFuncDoorFactory(CreateRegisteredFuncDoor, &ServerFactories::registry,
    "func_door", Mover::Door, 0, &CS_MGM_Door_ObjectMetadata::node);

ShineClassHierarchyNode CS_MGM_Door_ObjectMetadata::node("CS_MGM_Door_Object", &CS_MovedGeomModel_ObjectMetadata::node);

ShineNamedCallbackNode g_callback_Touch_DoorTrigger2(TouchDoorProximityTrigger, "Touch_DoorTrigger2");

DEFINE_HIERARCHY_ACCESSORS(CS_MGM_Door_Object)
